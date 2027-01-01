//! A signal-path description is a report of effective state, never a mode switch.
use crate::{
    dsp::{DspSettings, ReplayGainMode},
    engine::PlaybackStatus,
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SignalStage {
    pub name: String,
    pub detail: String,
    pub changed: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct SignalPath {
    pub stages: Vec<SignalStage>,
    pub reasons: Vec<String>,
    pub direct_eligible: bool,
    /// No output capture/driver transparency certificate is available. An
    /// exclusive connection alone must never turn this into a positive claim.
    pub bit_perfect: bool,
    pub verdict: String,
}
pub fn inspect(
    codec: &str,
    bits: Option<u8>,
    status: &PlaybackStatus,
    dsp: &DspSettings,
    crossfade: f64,
) -> SignalPath {
    let mut reasons = vec![];
    if status.external_decoder {
        reasons.push(
            "Внешний декодер: float32 / 48 kHz, SRC и исходная точность не подтверждены".into(),
        );
    }
    if !status.exclusive {
        reasons.push("Вывод Shared: микшер ОС".into());
    }
    if dsp.enabled || dsp.parametric.iter().any(|p| p.enabled) {
        reasons.push("Включён EQ / параметрические фильтры".into());
    }
    if dsp.replay_gain != ReplayGainMode::Off {
        reasons.push("Включён ReplayGain".into());
    }
    if dsp.volume != 1. {
        reasons.push("Программная громкость отличается от 100%".into());
    }
    if dsp.balance != 0. || dsp.crossfeed != 0. {
        reasons.push("Баланс / Crossfeed изменяют PCM".into());
    }
    if dsp.speed != 1. || dsp.tempo != 1. || dsp.pitch_semitones != 0. {
        reasons.push("Speed / Tempo / Pitch изменяют PCM".into());
    }
    if dsp.silence_trim {
        reasons.push("Включён Silence Trimmer".into());
    }
    if dsp.peak_protection {
        reasons.push("Включена защита от клиппинга / лимитер".into());
    }
    if crossfade != 0. {
        reasons.push("Включён Crossfade".into());
    }
    if status.source_rate == 0 || status.source_rate != status.sample_rate {
        reasons.push("Частоты источника и вывода различаются / неизвестны: SRC".into());
    }
    if bits.is_none_or(|b| b > 24) {
        reasons.push("Внутренний float32: точность исходного PCM не доказана".into());
    }
    if !status.direct_active {
        reasons.push("Прямой PCM обход не активен".into());
    }
    let direct_eligible = reasons.is_empty();
    let stages = vec![
        SignalStage {
            name: "Источник".into(),
            detail: format!(
                "{codec} · {} Hz · {} bit",
                status.source_rate,
                bits.map_or("?".into(), |b| b.to_string())
            ),
            changed: false,
        },
        SignalStage {
            name: "ReplayGain 2".into(),
            detail: format!(
                "{:?} · preamp {:+.1} dB",
                dsp.replay_gain, dsp.replay_preamp_db
            ),
            changed: dsp.replay_gain != ReplayGainMode::Off,
        },
        SignalStage {
            name: "DSP / EQ / SRC".into(),
            detail: format!(
                "EQ {} · PEQ {} · preamp {:+.1} dB · volume {:.0}% · limiter {} · Speed {:.2} · Tempo {:.2} · Pitch {:+.1} st · Crossfeed {:.0}% · SRC {} → {} Hz",
                if dsp.enabled { "on" } else { "off" },
                dsp.parametric.iter().filter(|p| p.enabled).count(),
                dsp.preamp_db,
                dsp.volume * 100.,
                if dsp.peak_protection { "on" } else { "off" },
                dsp.speed,
                dsp.tempo,
                dsp.pitch_semitones,
                dsp.crossfeed * 100.,
                status.source_rate,
                status.sample_rate
            ),
            changed: !dsp.transparent()
                || status.source_rate != status.sample_rate
                || crossfade != 0.,
        },
        SignalStage {
            name: "Микшер ОС".into(),
            detail: status.backend.clone(),
            changed: !status.exclusive,
        },
        SignalStage {
            name: "Устройство вывода".into(),
            detail: format!(
                "{} · {} Hz · {}",
                status.device, status.sample_rate, status.output_format
            ),
            changed: false,
        },
    ];
    let verdict = if direct_eligible {
        "Прямой PCM · Bit-Perfect не подтверждён цифровым loopback"
    } else {
        "Обработанный тракт · Bit-Perfect недоступен"
    }
    .into();
    SignalPath {
        stages,
        reasons,
        direct_eligible,
        bit_perfect: false,
        verdict,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_processing_stage_blocks_direct_and_exclusive_is_not_a_certificate() {
        let engine = crate::engine::Engine::new();
        let mut status = engine.status();
        engine.shutdown();
        status.source_rate = 48000;
        status.sample_rate = 48000;
        status.exclusive = true;
        status.direct_active = true;
        let clean = DspSettings {
            enabled: false,
            volume: 1.,
            peak_protection: false,
            ..Default::default()
        };
        let report = inspect("WAV", Some(24), &status, &clean, 0.);
        assert!(report.direct_eligible);
        assert!(!report.bit_perfect);
        let mut variants = vec![];
        let mut s = clean.clone();
        s.enabled = true;
        variants.push(s);
        let mut s = clean.clone();
        s.parametric.push(crate::dsp::ParametricBand::default());
        variants.push(s);
        let mut s = clean.clone();
        s.replay_gain = ReplayGainMode::Track;
        variants.push(s);
        let mut s = clean.clone();
        s.volume = 0.99;
        variants.push(s);
        let mut s = clean.clone();
        s.crossfeed = 0.1;
        variants.push(s);
        let mut s = clean.clone();
        s.speed = 1.01;
        variants.push(s);
        let mut s = clean.clone();
        s.tempo = 1.01;
        variants.push(s);
        let mut s = clean.clone();
        s.pitch_semitones = 0.1;
        variants.push(s);
        let mut s = clean.clone();
        s.balance = 0.1;
        variants.push(s);
        let mut s = clean.clone();
        s.silence_trim = true;
        variants.push(s);
        let mut s = clean.clone();
        s.peak_protection = true;
        variants.push(s);
        for s in variants {
            let p = inspect("WAV", Some(24), &status, &s, 0.);
            assert!(!p.direct_eligible && !p.bit_perfect);
        }
        assert!(!inspect("WAV", Some(24), &status, &clean, 1.).direct_eligible);
        assert!(!inspect("WAV", Some(32), &status, &clean, 0.).direct_eligible);
        status.source_rate = 44100;
        assert!(!inspect("WAV", Some(24), &status, &clean, 0.).direct_eligible);
        status.source_rate = 48000;
        status.exclusive = false;
        assert!(!inspect("WAV", Some(24), &status, &clean, 0.).direct_eligible);
    }
}
