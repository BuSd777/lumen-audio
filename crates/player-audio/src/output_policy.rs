//! Pure shared-output selection; enumeration order must never determine precision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SampleKind {
    F32,
    F64,
    I32,
    I24,
    I16,
    Unsupported,
}
impl From<cpal::SampleFormat> for SampleKind {
    fn from(format: cpal::SampleFormat) -> Self {
        match format {
            cpal::SampleFormat::F32 => Self::F32,
            cpal::SampleFormat::F64 => Self::F64,
            cpal::SampleFormat::I32 => Self::I32,
            cpal::SampleFormat::I24 => Self::I24,
            cpal::SampleFormat::I16 => Self::I16,
            _ => Self::Unsupported,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Candidate {
    pub kind: SampleKind,
    pub channels: u16,
    pub min_rate: u32,
    pub max_rate: u32,
}
/// Return the original candidate index and an actually supported rate.
/// Shared mode prefers the requested rate, then stereo and float precision.
/// Unsupported (including U8/U24) is never used, even as a default config.
pub(crate) fn select_shared(
    candidates: &[Candidate],
    requested: u32,
    default_rate: u32,
) -> Option<(usize, u32)> {
    candidates
        .iter()
        .enumerate()
        .filter_map(|(index, c)| {
            let format = match c.kind {
                SampleKind::F32 => 0,
                SampleKind::F64 => 1,
                SampleKind::I32 => 2,
                SampleKind::I24 => 3,
                SampleKind::I16 => 4,
                SampleKind::Unsupported => return None,
            };
            if c.channels == 0 || c.min_rate == 0 || c.max_rate < c.min_rate {
                return None;
            }
            let supports = |r| r >= c.min_rate && r <= c.max_rate;
            let rate = if supports(requested) {
                requested
            } else if supports(default_rate) {
                default_rate
            } else {
                requested.clamp(c.min_rate, c.max_rate)
            };
            let rate_rank = if rate == requested {
                0
            } else if rate == default_rate {
                1
            } else {
                2
            };
            let channels = match c.channels {
                2 => 0,
                1 => 1,
                _ => 2,
            };
            Some((
                (
                    rate_rank,
                    channels,
                    format,
                    rate.abs_diff(requested),
                    c.channels,
                    index,
                ),
                (index, rate),
            ))
        })
        .min_by_key(|(key, _)| *key)
        .map(|(_, selected)| selected)
}
/// Flattened WinAPI error text keeps the HRESULT; add a useful explanation.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn negotiation_error(message: &str) -> String {
    let reason = if message.to_ascii_lowercase().contains("0x80070002") {
        " · ERROR_FILE_NOT_FOUND: Windows не нашла запрошенный объект или ресурс; проверьте endpoint/драйвер. Если этап MMCSS — доступность задачи Pro Audio."
    } else {
        ""
    };
    format!("WASAPI Exclusive: {message}{reason}")
}
#[cfg(test)]
mod tests {
    use super::*;
    fn c(kind: SampleKind, rate: u32) -> Candidate {
        Candidate {
            kind,
            channels: 2,
            min_rate: rate,
            max_rate: rate,
        }
    }
    #[test]
    fn all_source_formats_ignore_u8_first_and_u8_default() {
        for (bits, rate) in [(16, 44100), (24, 48000), (24, 96000), (24, 192000)] {
            let mut device: Vec<_> = [
                cpal::SampleFormat::U8,
                cpal::SampleFormat::F32,
                cpal::SampleFormat::I16,
                cpal::SampleFormat::I24,
                cpal::SampleFormat::I32,
            ]
            .into_iter()
            .map(|format| {
                let range = cpal::SupportedStreamConfigRange::new(
                    2,
                    rate,
                    rate,
                    cpal::SupportedBufferSize::Unknown,
                    format,
                );
                let config = range.try_with_sample_rate(rate).unwrap();
                c(config.sample_format().into(), config.sample_rate())
            })
            .collect();
            for _ in 0..device.len() {
                let (index, actual) = select_shared(&device, rate, 44100).unwrap();
                assert_eq!(
                    (device[index].kind, actual),
                    (SampleKind::F32, rate),
                    "source {bits}/{rate}"
                );
                device.rotate_left(1);
            }
        }
    }
    #[test]
    fn cpal_converts_24_bit_pcm_without_losing_alignment_or_sign() {
        use cpal::Sample;
        assert_eq!(
            SampleKind::from(cpal::SampleFormat::U24),
            SampleKind::Unsupported
        );
        for raw in [-8_388_608, -1, 0, 1, 8_388_607] {
            let source = cpal::I24::new(raw).unwrap();
            let decoded = f32::from_sample(source);
            assert_eq!(cpal::I24::from_sample(decoded), source);
            assert_eq!(i32::from_sample(decoded), raw << 8);
            assert_eq!(decoded.to_sample::<cpal::I24>(), source);
        }
        assert_eq!(cpal::SampleFormat::I24.sample_size(), 4);
        assert_eq!(cpal::SampleFormat::I24.bits_per_sample(), 24);
    }
    #[test]
    fn integer_24_and_32_fallbacks_are_explicit_and_rate_bounded() {
        for kind in [
            SampleKind::I16,
            SampleKind::I24,
            SampleKind::I32,
            SampleKind::F64,
        ] {
            assert_eq!(
                select_shared(
                    &[c(SampleKind::Unsupported, 96000), c(kind, 48000)],
                    96000,
                    48000
                ),
                Some((1, 48000))
            );
        }
        assert_eq!(
            select_shared(
                &[c(SampleKind::I16, 96000), c(SampleKind::F32, 48000)],
                96000,
                48000
            ),
            Some((0, 96000))
        );
        assert!(select_shared(&[c(SampleKind::Unsupported, 48000)], 48000, 48000).is_none());
        let range = Candidate {
            kind: SampleKind::F32,
            channels: 2,
            min_rate: 44100,
            max_rate: 96000,
        };
        assert_eq!(select_shared(&[range], 192000, 48000), Some((0, 48000)));
        assert_eq!(select_shared(&[range], 192000, 192000), Some((0, 96000)));
    }
    #[test]
    fn stereo_beats_unused_surround_and_hresult_remains_readable() {
        let mut surround = c(SampleKind::F32, 48000);
        surround.channels = 8;
        assert_eq!(
            select_shared(&[surround, c(SampleKind::I32, 48000)], 48000, 48000),
            Some((1, 48000))
        );
        let error = negotiation_error("MMCSS Pro Audio: Windows returned an error (0x80070002)");
        assert!(error.contains("0x80070002") && error.contains("ERROR_FILE_NOT_FOUND"));
        assert!(!error.contains("Ok(Err"));
    }
}
