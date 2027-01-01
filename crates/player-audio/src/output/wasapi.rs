//! Event-driven WASAPI Exclusive. COM, event and MMCSS guards stay on one MTA.
use anyhow::{Context, Result, ensure};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};
use windows::{
    Win32::{
        Foundation::HANDLE,
        System::Threading::{
            AVRT_PRIORITY_CRITICAL, AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW,
            AvSetMmThreadPriority,
        },
    },
    core::w,
};
type Render = Box<dyn FnMut(&mut [f32]) + Send>;
pub(crate) struct ExclusiveStream {
    tx: Sender<Render>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    pub format: String,
}
impl ExclusiveStream {
    pub fn open(
        id: Option<String>,
        rate: u32,
        on_error: impl Fn(String) + Send + 'static,
    ) -> Result<Self> {
        let (tx, rx) = mpsc::channel::<Render>();
        let (ready_tx, ready_rx) = mpsc::channel();
        let running = Arc::new(AtomicBool::new(true));
        let active = running.clone();
        let thread = thread::Builder::new()
            .name("lumen-wasapi-exclusive".into())
            .spawn(move || {
                let result = (|| -> Result<()> {
                    wasapi::initialize_mta().ok()?;
                    struct Com;
                    impl Drop for Com {
                        fn drop(&mut self) {
                            wasapi::deinitialize();
                        }
                    }
                    let _com = Com;
                    let enumerator = DeviceEnumerator::new()?;
                    let device = match id {
                        Some(id) => enumerator.get_device(&id)?,
                        None => enumerator.get_default_device(&Direction::Render)?,
                    };
                    let mut client = device.get_iaudioclient()?;
                    let mut chosen = None;
                    for (store, valid, kind) in [
                        (32, 32, SampleType::Float),
                        (32, 32, SampleType::Int),
                        (32, 24, SampleType::Int),
                        (24, 24, SampleType::Int),
                        (16, 16, SampleType::Int),
                    ] {
                        let format = WaveFormat::new(store, valid, &kind, rate as usize, 2, None);
                        if let Ok(format) = client.is_supported_exclusive_with_quirks(&format) {
                            let store = usize::from(format.get_bitspersample());
                            let valid = usize::from(format.get_validbitspersample());
                            let kind = format.get_subformat()?;
                            chosen = Some((format, store, valid, kind));
                            break;
                        }
                    }
                    let (format, store, valid, kind) =
                        chosen.context("Device rejected native integer/float source format")?;
                    let (default_period, min_period) = client.get_device_period()?;
                    let period = client.calculate_aligned_period_near(
                        default_period.max(min_period).max(100_000),
                        Some(128),
                        &format,
                    )?;
                    client.initialize_client(
                        &format,
                        &Direction::Render,
                        &StreamMode::EventsExclusive { period_hns: period },
                    )?;
                    let event = client.set_get_eventhandle()?;
                    let frames = client.get_buffer_size()? as usize;
                    ensure!(
                        frames > 0 && frames <= rate as usize * 2,
                        "Invalid device buffer"
                    );
                    let render = client.get_audiorenderclient()?;
                    struct Mmcss(HANDLE);
                    impl Drop for Mmcss {
                        fn drop(&mut self) {
                            let _ = unsafe { AvRevertMmThreadCharacteristics(self.0) };
                        }
                    }
                    let mut task = 0;
                    let mmcss = Mmcss(unsafe {
                        AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task)
                    }?);
                    unsafe { AvSetMmThreadPriority(mmcss.0, AVRT_PRIORITY_CRITICAL) }?;
                    let bytes = store / 8;
                    let mut buffer = vec![0_u8; frames * 2 * bytes];
                    let mut pcm = vec![0_f32; frames * 2];
                    render.write_to_device(frames, &buffer, None)?;
                    client.start_stream()?;
                    let description = format!(
                        "WASAPI · Exclusive · {:?} {valid}/{store} bit · event · MMCSS Pro Audio",
                        kind
                    );
                    let _ = ready_tx.send(Ok(description));
                    let mut callback = rx
                        .recv_timeout(Duration::from_secs(10))
                        .context("No audio renderer attached")?;
                    let playback = (|| -> Result<()> {
                        while active.load(Ordering::Acquire) {
                            // Exclusive event mode requires exactly the negotiated buffer size.
                            event.wait_for_event(250)?;
                            callback(&mut pcm);
                            for (i, value) in pcm.iter().enumerate() {
                                let dest = &mut buffer[i * bytes..(i + 1) * bytes];
                                if matches!(kind, SampleType::Float) {
                                    dest.copy_from_slice(&value.to_le_bytes());
                                } else {
                                    let integer = cpal::Sample::to_sample::<i32>(*value);
                                    if store == 16 {
                                        dest.copy_from_slice(
                                            &cpal::Sample::to_sample::<i16>(*value).to_le_bytes(),
                                        );
                                    } else if store == 24 {
                                        dest.copy_from_slice(&integer.to_le_bytes()[1..]);
                                    } else {
                                        let integer =
                                            if valid == 24 { integer & !255 } else { integer };
                                        dest.copy_from_slice(&integer.to_le_bytes());
                                    }
                                }
                            }
                            render.write_to_device(frames, &buffer, None)?;
                        }
                        Ok(())
                    })();
                    let _ = client.stop_stream();
                    playback
                })();
                if let Err(e) = result {
                    let message = format!("{e:#}");
                    if ready_tx.send(Err(message.clone())).is_err() {
                        on_error(message);
                    }
                }
            })?;
        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(format)) => Ok(Self {
                tx,
                running,
                thread: Some(thread),
                format,
            }),
            result => {
                running.store(false, Ordering::Release);
                drop(tx);
                let _ = thread.join();
                anyhow::bail!("WASAPI exclusive negotiation: {result:?}")
            }
        }
    }
    pub fn start(&self, callback: Render) -> Result<()> {
        self.tx
            .send(callback)
            .map_err(|_| anyhow::anyhow!("WASAPI renderer stopped"))
    }
}
impl Drop for ExclusiveStream {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
