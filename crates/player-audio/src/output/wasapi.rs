//! Independent WASAPI exclusive renderer. COM interfaces stay on their owning
//! MTA thread. Negotiation completes before ownership of the audio ring moves.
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
use windows::{
    Win32::{Media::Audio::*, System::Com::*},
    core::PCWSTR,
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
                    // Initialize and release COM on this thread; no interface crosses apartments.
                    unsafe {
                        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
                    }
                    struct Com;
                    impl Drop for Com {
                        fn drop(&mut self) {
                            unsafe {
                                CoUninitialize();
                            }
                        }
                    }
                    let _com = Com;
                    let enumerator: IMMDeviceEnumerator =
                        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
                    let device = if let Some(id) = id {
                        let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
                        unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr()))? }
                    } else {
                        unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)? }
                    };
                    let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None)? };
                    let mut chosen = None;
                    for (tag, bits) in [(3_u16, 32_u16), (1, 32), (1, 16)] {
                        let bytes = bits / 8 * 2;
                        let format = WAVEFORMATEX {
                            wFormatTag: tag,
                            nChannels: 2,
                            nSamplesPerSec: rate,
                            nAvgBytesPerSec: rate * u32::from(bytes),
                            nBlockAlign: bytes,
                            wBitsPerSample: bits,
                            cbSize: 0,
                        };
                        if unsafe {
                            client.IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE, &format, None)
                        }
                        .is_ok()
                        {
                            chosen = Some(format);
                            break;
                        }
                    }
                    let format = chosen
                        .context("Device rejected stereo PCM/float at the source sample rate")?;
                    let mut default_period = 0;
                    let mut min_period = 0;
                    unsafe {
                        client.GetDevicePeriod(Some(&mut default_period), Some(&mut min_period))?;
                    }
                    let period = default_period.max(min_period).max(10_000);
                    let buffer = ((1_000_000 + period - 1) / period) * period;
                    unsafe {
                        client.Initialize(
                            AUDCLNT_SHAREMODE_EXCLUSIVE,
                            0,
                            buffer,
                            period,
                            &format,
                            None,
                        )?;
                    }
                    let frames = unsafe { client.GetBufferSize()? };
                    ensure!(
                        frames > 0 && frames <= rate * 2,
                        "Invalid WASAPI buffer size"
                    );
                    let render: IAudioRenderClient = unsafe { client.GetService()? };
                    let bit_depth = format.wBitsPerSample;
                    let description = format!(
                        "WASAPI · Exclusive · {}{}",
                        if format.wFormatTag == 3 {
                            "float"
                        } else {
                            "PCM"
                        },
                        bit_depth
                    );
                    // Prove that the hardware stream starts before reporting
                    // negotiation success. Until then the caller still owns
                    // both rings, so a Start failure can fall back to Shared.
                    unsafe {
                        let p = render.GetBuffer(frames)?;
                        std::ptr::write_bytes(p, 0, frames as usize * format.nBlockAlign as usize);
                        render.ReleaseBuffer(frames, 0)?;
                        client.Start()?;
                    }
                    struct Started(IAudioClient);
                    impl Drop for Started {
                        fn drop(&mut self) {
                            let _ = unsafe { self.0.Stop() };
                        }
                    }
                    let _started = Started(client.clone());
                    let _ = ready_tx.send(Ok(description));
                    let mut callback = rx
                        .recv_timeout(Duration::from_secs(10))
                        .context("No audio renderer attached")?;
                    let mut pcm = vec![0_f32; frames as usize * 2];
                    while active.load(Ordering::Acquire) {
                        let padding = unsafe { client.GetCurrentPadding()? };
                        let available = frames.saturating_sub(padding);
                        if available > 0 {
                            let samples = available as usize * 2;
                            callback(&mut pcm[..samples]);
                            // GetBuffer returns an aligned interleaved buffer of the negotiated format.
                            unsafe {
                                let output = render.GetBuffer(available)?;
                                if format.wFormatTag == 3 {
                                    std::ptr::copy_nonoverlapping(
                                        pcm.as_ptr(),
                                        output.cast::<f32>(),
                                        samples,
                                    );
                                } else if format.wBitsPerSample == 32 {
                                    for (i, v) in pcm[..samples].iter().enumerate() {
                                        *output.cast::<i32>().add(i) =
                                            cpal::Sample::to_sample::<i32>(*v);
                                    }
                                } else {
                                    for (i, v) in pcm[..samples].iter().enumerate() {
                                        *output.cast::<i16>().add(i) =
                                            cpal::Sample::to_sample::<i16>(*v);
                                    }
                                }
                                render.ReleaseBuffer(available, 0)?;
                            }
                        }
                        thread::sleep(Duration::from_millis(2));
                    }
                    Ok(())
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
            .map_err(|_| anyhow::anyhow!("WASAPI render thread stopped"))
    }
}
impl Drop for ExclusiveStream {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
