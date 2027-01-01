//! CoreAudio Hog ownership and verified packed integer/float physical format.
use anyhow::{Result, ensure};
use objc2_core_audio::*;
use objc2_core_audio_types::{AudioStreamBasicDescription, AudioValueTranslation};
use objc2_core_foundation::CFString;
use std::{
    ffi::c_void,
    mem::{MaybeUninit, size_of},
    ptr::{NonNull, null},
};

fn address(selector: u32, scope: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}
fn get<T: Copy>(id: u32, a: AudioObjectPropertyAddress) -> Result<T> {
    let mut v = MaybeUninit::<T>::uninit();
    let mut size = size_of::<T>() as u32;
    // All addresses and buffers are valid for the duration of this synchronous call.
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            NonNull::from(&a),
            0,
            null(),
            NonNull::from(&mut size),
            NonNull::from(&mut v).cast(),
        )
    };
    ensure!(
        status == 0 && size as usize == size_of::<T>(),
        "CoreAudio property read: {status}"
    );
    Ok(unsafe { v.assume_init() })
}
fn set<T>(id: u32, a: AudioObjectPropertyAddress, v: &T) -> Result<()> {
    let status = unsafe {
        AudioObjectSetPropertyData(
            id,
            NonNull::from(&a),
            0,
            null(),
            size_of::<T>() as u32,
            NonNull::from(v).cast::<c_void>(),
        )
    };
    ensure!(status == 0, "CoreAudio property write: {status}");
    Ok(())
}
fn list<T: Copy>(id: u32, a: AudioObjectPropertyAddress) -> Result<Vec<T>> {
    let mut size = 0;
    let status = unsafe {
        AudioObjectGetPropertyDataSize(id, NonNull::from(&a), 0, null(), NonNull::from(&mut size))
    };
    ensure!(
        status == 0 && size > 0 && size as usize <= 1_000_000,
        "CoreAudio property size: {status}"
    );
    let mut data = vec![MaybeUninit::<T>::uninit(); size as usize / size_of::<T>()];
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            NonNull::from(&a),
            0,
            null(),
            NonNull::from(&mut size),
            NonNull::new(data.as_mut_ptr()).unwrap().cast(),
        )
    };
    ensure!(status == 0, "CoreAudio property list: {status}");
    data.truncate(size as usize / size_of::<T>());
    Ok(data
        .into_iter()
        .map(|v| unsafe { v.assume_init() })
        .collect())
}
fn device_for_uid(uid: &str) -> Result<u32> {
    let uid = CFString::from_str(uid);
    let uid_ptr = &*uid as *const CFString;
    let mut device = 0_u32;
    let mut translation = AudioValueTranslation {
        mInputData: NonNull::from(&uid_ptr).cast(),
        mInputDataSize: size_of::<*const CFString>() as u32,
        mOutputData: NonNull::from(&mut device).cast(),
        mOutputDataSize: 4,
    };
    let a = address(
        kAudioHardwarePropertyDeviceForUID,
        kAudioObjectPropertyScopeGlobal,
    );
    let mut size = size_of::<AudioValueTranslation>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            kAudioObjectSystemObject as u32,
            NonNull::from(&a),
            0,
            null(),
            NonNull::from(&mut size),
            NonNull::from(&mut translation).cast(),
        )
    };
    ensure!(
        status == 0 && device != 0,
        "CoreAudio device UID unavailable"
    );
    Ok(device)
}

/// Complete our own nominal-rate change before CPAL installs its invalidation
/// listener. Otherwise a delayed HAL notification can pause the brand-new stream.
pub(crate) fn prepare_rate(uid: &str, rate: u32) -> Result<()> {
    use std::time::{Duration, Instant};
    let device = device_for_uid(uid)?;
    let a = address(
        kAudioDevicePropertyNominalSampleRate,
        kAudioObjectPropertyScopeGlobal,
    );
    let expected = f64::from(rate);
    if get::<f64>(device, a)? == expected {
        return Ok(());
    }
    set(device, a, &expected)?;
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut stable = Instant::now();
    loop {
        if get::<f64>(device, a)? != expected {
            stable = Instant::now();
        } else if stable.elapsed() >= Duration::from_millis(200) {
            return Ok(());
        }
        ensure!(
            Instant::now() < deadline,
            "CoreAudio sample rate did not settle at {rate} Hz"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub(crate) struct HogGuard {
    device: u32,
    stream: u32,
    old_format: AudioStreamBasicDescription,
    old_rate: f64,
    pid: i32,
    pub format: cpal::SampleFormat,
    expected: AudioStreamBasicDescription,
}
impl HogGuard {
    pub fn verify(&self) -> Result<()> {
        let actual = get::<AudioStreamBasicDescription>(
            self.stream,
            address(
                kAudioStreamPropertyPhysicalFormat,
                kAudioObjectPropertyScopeGlobal,
            ),
        )?;
        let owner = get::<i32>(
            self.device,
            address(kAudioDevicePropertyHogMode, kAudioObjectPropertyScopeGlobal),
        )?;
        ensure!(
            owner == self.pid
                && actual.mSampleRate == self.expected.mSampleRate
                && actual.mFormatFlags == self.expected.mFormatFlags
                && actual.mBitsPerChannel == self.expected.mBitsPerChannel
                && actual.mBytesPerFrame == self.expected.mBytesPerFrame,
            "CoreAudio changed the negotiated physical format after stream start"
        );
        Ok(())
    }
    pub fn acquire(uid: &str, rate: u32) -> Result<Self> {
        let device = device_for_uid(uid)?;
        let hog = address(kAudioDevicePropertyHogMode, kAudioObjectPropertyScopeGlobal);
        let owner = get::<i32>(device, hog)?;
        let pid = std::process::id() as i32;
        ensure!(
            owner == -1,
            "CoreAudio device is already owned by process {owner}"
        );
        let streams = list::<u32>(
            device,
            address(kAudioDevicePropertyStreams, kAudioObjectPropertyScopeOutput),
        )?;
        let stream = *streams
            .first()
            .ok_or_else(|| anyhow::anyhow!("No hardware output stream"))?;
        let physical = address(
            kAudioStreamPropertyPhysicalFormat,
            kAudioObjectPropertyScopeGlobal,
        );
        let old_format = get::<AudioStreamBasicDescription>(stream, physical)?;
        let old_rate = get::<f64>(
            device,
            address(
                kAudioDevicePropertyNominalSampleRate,
                kAudioObjectPropertyScopeGlobal,
            ),
        )?;
        let formats = list::<AudioStreamRangedDescription>(
            stream,
            address(
                kAudioStreamPropertyAvailablePhysicalFormats,
                kAudioObjectPropertyScopeGlobal,
            ),
        )?;
        let candidate=formats.into_iter().filter(|f| {
            let d=f.mFormat;
            d.mFormatID==u32::from_be_bytes(*b"lpcm") && d.mFormatFlags & 8!=0 && d.mFormatFlags & (2|32)==0 && d.mChannelsPerFrame==2 && matches!(d.mBitsPerChannel,16|32) && d.mBytesPerFrame==d.mBitsPerChannel/8*2 && f.mSampleRateRange.mMinimum<=rate as f64 && f.mSampleRateRange.mMaximum>=rate as f64 && ((d.mFormatFlags & 1!=0 && d.mBitsPerChannel==32) || d.mFormatFlags & 4!=0)
        }).min_by_key(|f| (u8::from(f.mFormat.mFormatFlags & 1!=0),32-f.mFormat.mBitsPerChannel))
          .ok_or_else(||anyhow::anyhow!("Device exposes no supported packed stereo integer/float physical format at {rate} Hz"))?;
        set(device, hog, &pid)?;
        let guard = Self {
            expected: {
                let mut f = candidate.mFormat;
                f.mSampleRate = rate as f64;
                f
            },
            device,
            stream,
            old_format,
            old_rate,
            pid,
            format: if candidate.mFormat.mFormatFlags & 1 != 0 {
                cpal::SampleFormat::F32
            } else if candidate.mFormat.mBitsPerChannel == 16 {
                cpal::SampleFormat::I16
            } else {
                cpal::SampleFormat::I32
            },
        };
        ensure!(
            get::<i32>(device, hog)? == pid,
            "CoreAudio did not grant Hog ownership"
        );
        let mut format = candidate.mFormat;
        format.mSampleRate = rate as f64;
        set(
            device,
            address(
                kAudioDevicePropertyNominalSampleRate,
                kAudioObjectPropertyScopeGlobal,
            ),
            &(rate as f64),
        )?;
        set(stream, physical, &format)?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(750);
        while get::<AudioStreamBasicDescription>(stream, physical)?.mSampleRate != rate as f64
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let actual = get::<AudioStreamBasicDescription>(stream, physical)?;
        ensure!(
            actual.mFormatFlags == format.mFormatFlags
                && actual.mBitsPerChannel == format.mBitsPerChannel
                && actual.mSampleRate == rate as f64
                && actual.mBytesPerFrame == format.mBytesPerFrame
                && actual.mChannelsPerFrame == format.mChannelsPerFrame,
            "Hardware rejected the negotiated physical format"
        );
        Ok(guard)
    }
}
impl Drop for HogGuard {
    fn drop(&mut self) {
        let hog = address(kAudioDevicePropertyHogMode, kAudioObjectPropertyScopeGlobal);
        if get::<i32>(self.device, hog).ok() == Some(self.pid) {
            let _ = set(
                self.stream,
                address(
                    kAudioStreamPropertyPhysicalFormat,
                    kAudioObjectPropertyScopeGlobal,
                ),
                &self.old_format,
            );
            let _ = set(
                self.device,
                address(
                    kAudioDevicePropertyNominalSampleRate,
                    kAudioObjectPropertyScopeGlobal,
                ),
                &self.old_rate,
            );
            let _ = set(self.device, hog, &-1_i32);
        }
    }
}
