//! CoreAudio Hog ownership and verified packed integer physical format.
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
pub(crate) struct HogGuard {
    device: u32,
    stream: u32,
    old_format: AudioStreamBasicDescription,
    old_rate: f64,
    pid: i32,
    pub format: cpal::SampleFormat,
}
impl HogGuard {
    pub fn acquire(uid: &str, rate: u32) -> Result<Self> {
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
        let candidate=formats.into_iter().find(|f| {
            let d=f.mFormat;
            d.mFormatID==u32::from_be_bytes(*b"lpcm") && d.mFormatFlags & 1==0 && d.mFormatFlags & 4!=0 && d.mFormatFlags & 8!=0 && d.mFormatFlags & (2|32)==0 && d.mChannelsPerFrame==2 && matches!(d.mBitsPerChannel,16|32) && d.mBytesPerFrame==d.mBitsPerChannel/8*2 && f.mSampleRateRange.mMinimum<=rate as f64 && f.mSampleRateRange.mMaximum>=rate as f64
        }).ok_or_else(||anyhow::anyhow!("Device exposes no supported packed 16/32-bit stereo integer physical format at {rate} Hz"))?;
        set(device, hog, &pid)?;
        let guard = Self {
            device,
            stream,
            old_format,
            old_rate,
            pid,
            format: if candidate.mFormat.mBitsPerChannel == 16 {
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
        set(stream, physical, &format)?;
        let actual = get::<AudioStreamBasicDescription>(stream, physical)?;
        ensure!(
            actual.mFormatFlags == format.mFormatFlags
                && actual.mBitsPerChannel == format.mBitsPerChannel
                && actual.mSampleRate == rate as f64,
            "Hardware rejected the integer format"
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
