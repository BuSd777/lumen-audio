use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};

use anyhow::{Result, ensure};
use biquad::{Biquad, Coefficients, DirectForm1, ToHertz, Type};
use serde::{Deserialize, Serialize};

pub const EQ10: [f32; 10] = [
    31.25, 62.5, 125., 250., 500., 1000., 2000., 4000., 8000., 16000.,
];
pub const EQ15: [f32; 15] = [
    31.25, 49.2, 77.5, 122., 192.3, 302.9, 477., 751.3, 1183.3, 1863.7, 2935.3, 4623.1, 7281.4,
    11468.3, 18062.5,
];

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ReplayGainMode {
    #[default]
    Off,
    Track,
    Album,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct ReplayGain {
    pub track_db: Option<f32>,
    pub album_db: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_peak: Option<f32>,
}

impl ReplayGain {
    pub fn gain(self, mode: ReplayGainMode, preamp: f32, protect: bool) -> f32 {
        let (db, peak) = match mode {
            ReplayGainMode::Off => return 1.,
            ReplayGainMode::Track => (self.track_db, self.track_peak),
            ReplayGainMode::Album => (self.album_db, self.album_peak),
        };
        let mut gain = db_to_linear(db.filter(|v| v.is_finite()).unwrap_or(0.) + preamp);
        if protect && let Some(peak) = peak.filter(|p| p.is_finite() && *p > 0.) {
            gain = gain.min(1. / peak);
        }
        gain
    }
}

pub fn db_to_linear(db: f32) -> f32 {
    10_f32.powf(db / 20.)
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterKind {
    #[default]
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
}
impl FilterKind {
    fn from_index(i: usize) -> Self {
        match i {
            1 => Self::LowShelf,
            2 => Self::HighShelf,
            3 => Self::LowPass,
            4 => Self::HighPass,
            _ => Self::Peak,
        }
    }
}

pub const PARAMETRIC_FILTERS: usize = 15;
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct ParametricBand {
    pub kind: FilterKind,
    pub frequency: f32,
    pub gain: f32,
    pub q: f32,
    pub enabled: bool,
}
impl Default for ParametricBand {
    fn default() -> Self {
        Self {
            kind: FilterKind::Peak,
            frequency: 1000.,
            gain: 0.,
            q: 0.707,
            enabled: true,
        }
    }
}
struct AtomicBand {
    frequency: AtomicU32,
    gain: AtomicU32,
    q: AtomicU32,
    kind: AtomicUsize,
}
impl Default for AtomicBand {
    fn default() -> Self {
        Self {
            frequency: AtomicU32::new(1000_f32.to_bits()),
            gain: AtomicU32::new(0),
            q: AtomicU32::new(0.707_f32.to_bits()),
            kind: AtomicUsize::new(0),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DspSettings {
    pub enabled: bool,
    pub bands: usize,
    pub gains: Vec<f32>,
    pub frequencies: Vec<f32>,
    pub q: Vec<f32>,
    pub filter_types: Vec<FilterKind>,
    pub preamp_db: f32,
    pub replay_gain: ReplayGainMode,
    pub replay_preamp_db: f32,
    pub peak_protection: bool,
    pub volume: f32,
    pub balance: f32,
    pub crossfeed: f32,
    pub speed: f32,
    pub tempo: f32,
    pub pitch_semitones: f32,
    pub silence_trim: bool,
    pub silence_threshold_db: f32,
    pub parametric: Vec<ParametricBand>,
}
impl Default for DspSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            bands: 10,
            gains: vec![0.; 10],
            frequencies: vec![],
            q: vec![],
            filter_types: vec![],
            preamp_db: 0.,
            replay_gain: ReplayGainMode::Off,
            replay_preamp_db: 0.,
            peak_protection: true,
            volume: 0.65,
            balance: 0.,
            crossfeed: 0.,
            speed: 1.,
            tempo: 1.,
            pitch_semitones: 0.,
            silence_trim: false,
            silence_threshold_db: -80.,
            parametric: vec![],
        }
    }
}
impl DspSettings {
    /// Preserve the user's filter curves while disabling every PCM transform.
    pub fn without_processing(&self) -> Self {
        let mut clean = self.clone();
        clean.enabled = false;
        for band in &mut clean.parametric {
            band.enabled = false;
        }
        clean.preamp_db = 0.;
        clean.replay_preamp_db = 0.;
        clean.replay_gain = ReplayGainMode::Off;
        clean.peak_protection = false;
        clean.volume = 1.;
        clean.balance = 0.;
        clean.crossfeed = 0.;
        clean.speed = 1.;
        clean.tempo = 1.;
        clean.pitch_semitones = 0.;
        clean.silence_trim = false;
        clean
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(matches!(self.bands, 10 | 15), "EQ requires 10 or 15 bands");
        ensure!(
            self.filter_types.is_empty() || self.filter_types.len() == self.bands,
            "Invalid EQ filter types"
        );
        ensure!(
            self.gains.len() == self.bands
                && self.gains.iter().all(|v| v.is_finite() && v.abs() <= 18.),
            "Invalid EQ gains"
        );
        ensure!(
            self.frequencies.is_empty()
                || (self.frequencies.len() == self.bands
                    && self
                        .frequencies
                        .iter()
                        .all(|v| v.is_finite() && (20. ..=22000.).contains(v))),
            "Invalid EQ frequencies"
        );
        ensure!(
            self.q.is_empty()
                || (self.q.len() == self.bands
                    && self
                        .q
                        .iter()
                        .all(|v| v.is_finite() && (0.1..=18.).contains(v))),
            "Invalid Q"
        );
        ensure!(
            self.preamp_db.is_finite()
                && self.preamp_db.abs() <= 18.
                && self.replay_preamp_db.is_finite()
                && self.replay_preamp_db.abs() <= 18.,
            "Invalid preamp"
        );
        ensure!(
            self.volume.is_finite() && (0. ..=1.).contains(&self.volume),
            "Invalid volume"
        );
        ensure!(
            self.balance.is_finite() && (-1. ..=1.).contains(&self.balance),
            "Invalid channel balance"
        );
        ensure!(
            self.crossfeed.is_finite() && (0. ..=1.).contains(&self.crossfeed),
            "Invalid crossfeed"
        );
        ensure!(
            [self.speed, self.tempo]
                .iter()
                .all(|v| v.is_finite() && (0.5..=2.).contains(v)),
            "Speed/Tempo must be 0.5–2"
        );
        ensure!(
            self.pitch_semitones.is_finite() && self.pitch_semitones.abs() <= 12.,
            "Pitch must be within one octave"
        );
        ensure!(
            self.silence_threshold_db.is_finite()
                && (-120. ..=-30.).contains(&self.silence_threshold_db),
            "Invalid silence threshold"
        );
        ensure!(
            self.parametric.len() <= PARAMETRIC_FILTERS
                && self.parametric.iter().all(|p| p.frequency.is_finite()
                    && (20. ..=22000.).contains(&p.frequency)
                    && p.q.is_finite()
                    && (0.1..=18.).contains(&p.q)
                    && p.gain.is_finite()
                    && p.gain.abs() <= 18.),
            "Invalid parametric filter bank"
        );
        Ok(())
    }
    pub fn transparent(&self) -> bool {
        !self.enabled
            && !self.parametric.iter().any(|p| p.enabled)
            && self.replay_gain == ReplayGainMode::Off
            && self.volume == 1.
            && self.balance == 0.
            && self.crossfeed == 0.
            && self.speed == 1.
            && self.tempo == 1.
            && self.pitch_semitones == 0.
            && !self.silence_trim
            && !self.peak_protection
    }
    pub fn centers(&self) -> &[f32] {
        if self.frequencies.is_empty() {
            if self.bands == 15 { &EQ15 } else { &EQ10 }
        } else {
            &self.frequencies
        }
    }
}

pub struct SharedDsp {
    pub enabled: AtomicBool,
    pub bands: AtomicUsize,
    gains: [AtomicU32; 15],
    frequencies: [AtomicU32; 15],
    q: [AtomicU32; 15],
    kinds: [AtomicUsize; 15],
    preamp: AtomicU32,
    replay_preamp: AtomicU32,
    replay_mode: AtomicUsize,
    peak_protection: AtomicBool,
    volume: AtomicU32,
    balance: AtomicU32,
    crossfeed: AtomicU32,
    pub transparent: AtomicBool,
    parametric: [AtomicBand; PARAMETRIC_FILTERS],
    param_count: AtomicUsize,
    param_generation: AtomicUsize,
}
impl Default for SharedDsp {
    fn default() -> Self {
        let s = Self {
            enabled: AtomicBool::new(true),
            bands: AtomicUsize::new(10),
            gains: std::array::from_fn(|_| AtomicU32::new(0)),
            frequencies: std::array::from_fn(|_| AtomicU32::new(0)),
            q: std::array::from_fn(|_| AtomicU32::new(0)),
            kinds: std::array::from_fn(|_| AtomicUsize::new(0)),
            preamp: AtomicU32::new(0),
            replay_preamp: AtomicU32::new(0),
            replay_mode: AtomicUsize::new(0),
            peak_protection: AtomicBool::new(true),
            volume: AtomicU32::new(0.65_f32.to_bits()),
            balance: AtomicU32::new(0),
            crossfeed: AtomicU32::new(0),
            transparent: AtomicBool::new(false),
            parametric: std::array::from_fn(|_| AtomicBand::default()),
            param_count: AtomicUsize::new(0),
            param_generation: AtomicUsize::new(0),
        };
        s.set(&DspSettings::default()).expect("valid defaults");
        s
    }
}
impl SharedDsp {
    pub fn set(&self, s: &DspSettings) -> Result<()> {
        s.validate()?;
        for i in 0..s.bands {
            self.gains[i].store(s.gains[i].to_bits(), Relaxed);
            self.frequencies[i].store(s.centers()[i].to_bits(), Relaxed);
            self.q[i].store(s.q.get(i).copied().unwrap_or(0.).to_bits(), Relaxed);
            self.kinds[i].store(
                s.filter_types.get(i).copied().unwrap_or_default() as usize,
                Relaxed,
            );
        }
        let mut count = 0;
        for p in s.parametric.iter().filter(|p| p.enabled) {
            let atom = &self.parametric[count];
            atom.frequency.store(p.frequency.to_bits(), Relaxed);
            atom.gain.store(p.gain.to_bits(), Relaxed);
            atom.q.store(p.q.to_bits(), Relaxed);
            atom.kind.store(p.kind as usize, Relaxed);
            count += 1;
        }
        self.param_count.store(count, Relaxed);
        self.param_generation.fetch_add(1, Relaxed);
        self.bands.store(s.bands, Relaxed);
        self.enabled.store(s.enabled, Relaxed);
        self.preamp.store(s.preamp_db.to_bits(), Relaxed);
        self.replay_preamp
            .store(s.replay_preamp_db.to_bits(), Relaxed);
        self.replay_mode.store(s.replay_gain as usize, Relaxed);
        self.peak_protection.store(s.peak_protection, Relaxed);
        self.volume.store(s.volume.to_bits(), Relaxed);
        self.balance.store(s.balance.to_bits(), Relaxed);
        self.crossfeed.store(s.crossfeed.to_bits(), Relaxed);
        self.transparent.store(s.transparent(), Relaxed);
        Ok(())
    }
}

pub fn graphic_q(rate: f32, frequency: f32, bands: usize) -> f32 {
    resolved_q(rate, frequency, 0., bands)
}
fn resolved_q(rate: f32, frequency: f32, q: f32, bands: usize) -> f32 {
    let frequency = frequency.clamp(5., rate * 0.47);
    let omega = std::f32::consts::TAU * frequency / rate;
    if q > 0. {
        q
    } else {
        1. / (2.
            * ((2_f32.ln() / 2.) * if bands == 15 { 0.79 } else { 1. } * omega / omega.sin())
                .sinh())
    }
}
pub fn peaking(rate: f32, frequency: f32, gain: f32, q: f32, bands: usize) -> Coefficients<f32> {
    design_filter(rate, frequency, gain, q, bands, FilterKind::Peak)
}
fn design_filter(
    rate: f32,
    frequency: f32,
    gain: f32,
    q: f32,
    bands: usize,
    kind: FilterKind,
) -> Coefficients<f32> {
    let frequency = frequency.clamp(5., rate * 0.47);
    let q = if kind == FilterKind::Peak {
        resolved_q(rate, frequency, q, bands)
    } else if q > 0. {
        q
    } else {
        std::f32::consts::FRAC_1_SQRT_2
    };
    Coefficients::from_params(
        match kind {
            FilterKind::Peak => Type::PeakingEQ(gain),
            FilterKind::LowShelf => Type::LowShelf(gain),
            FilterKind::HighShelf => Type::HighShelf(gain),
            FilterKind::LowPass => Type::LowPass,
            FilterKind::HighPass => Type::HighPass,
        },
        rate.hz(),
        frequency.hz(),
        q.max(0.01),
    )
    .expect("bounded filter parameters")
}

fn coefficient_response(c: Coefficients<f32>, w: f32) -> f32 {
    let mag = |a: f32, b: f32, c: f32| {
        let re = a + b * w.cos() + c * (2. * w).cos();
        let im = -b * w.sin() - c * (2. * w).sin();
        (re * re + im * im).sqrt()
    };
    20. * (mag(c.b0, c.b1, c.b2) / mag(1., c.a1, c.a2))
        .max(1e-12)
        .log10()
}
pub fn response_db(s: &DspSettings, rate: f32, f: f32) -> f32 {
    if !s.enabled && !s.parametric.iter().any(|p| p.enabled) {
        return 0.;
    }
    let w = std::f32::consts::TAU * f / rate;
    let mut db = s.preamp_db;
    if s.enabled {
        for i in 0..s.bands {
            db += coefficient_response(
                design_filter(
                    rate,
                    s.centers()[i],
                    s.gains[i],
                    s.q.get(i).copied().unwrap_or(0.),
                    s.bands,
                    s.filter_types.get(i).copied().unwrap_or_default(),
                ),
                w,
            );
        }
    }
    for p in s.parametric.iter().filter(|p| p.enabled) {
        db += coefficient_response(design_filter(rate, p.frequency, p.gain, p.q, 15, p.kind), w);
    }
    db
}

pub fn soft_clip(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.;
    }
    if x.abs() <= 0.9 {
        x
    } else {
        x.signum() * (0.9 + 0.1 * ((x.abs() - 0.9) / 0.1).tanh())
    }
}

pub struct Dsp {
    rate: f32,
    filters: [[DirectForm1<f32>; 15]; 2],
    previous_filters: [[DirectForm1<f32>; 15]; 2],
    previous_count: usize,
    transition: usize,
    transition_length: usize,
    gains: [f32; 15],
    frequencies: [f32; 15],
    q: [f32; 15],
    kinds: [FilterKind; 15],
    count: usize,
    tick: usize,
    level: f32,
    target_level: f32,
    balance: f32,
    crossfeed_low: [f32; 2],
    parametric: [[DirectForm1<f32>; PARAMETRIC_FILTERS]; 2],
    old_parametric: [[DirectForm1<f32>; PARAMETRIC_FILTERS]; 2],
    param_count: usize,
    old_param_count: usize,
    param_transition: usize,
    param_generation: usize,
}
impl Dsp {
    pub fn new(rate: u32) -> Self {
        let identity = peaking(rate as f32, 1000., 0., 1., 10);
        Self {
            rate: rate as f32,
            filters: [[DirectForm1::new(identity); 15]; 2],
            previous_filters: [[DirectForm1::new(identity); 15]; 2],
            previous_count: 10,
            transition: 0,
            transition_length: (rate as f32 * 0.025).round() as usize,
            gains: [0.; 15],
            frequencies: [1000.; 15],
            q: [1.; 15],
            kinds: [FilterKind::Peak; 15],
            count: 10,
            tick: 0,
            level: 0.,
            target_level: 0.65,
            balance: 0.,
            crossfeed_low: [0.; 2],
            parametric: [[DirectForm1::new(identity); PARAMETRIC_FILTERS]; 2],
            old_parametric: [[DirectForm1::new(identity); PARAMETRIC_FILTERS]; 2],
            param_count: 0,
            old_param_count: 0,
            param_transition: 0,
            param_generation: usize::MAX,
        }
    }
    pub fn process(&mut self, input: [f32; 2], rg: ReplayGain, s: &SharedDsp) -> [f32; 2] {
        self.process_mixed(input, rg, None, s)
    }
    /// Gain belongs to each source before overlapping sources are summed.
    pub fn process_mixed(
        &mut self,
        input: [f32; 2],
        rg: ReplayGain,
        other: Option<([f32; 2], ReplayGain)>,
        s: &SharedDsp,
    ) -> [f32; 2] {
        if self.tick == 0 {
            let generation = s.param_generation.load(Relaxed);
            if generation != self.param_generation {
                self.old_parametric = self.parametric;
                self.old_param_count = self.param_count;
                self.param_transition = self.transition_length;
                self.param_count = s.param_count.load(Relaxed);
                self.param_generation = generation;
                for i in 0..self.param_count {
                    let p = &s.parametric[i];
                    let c = design_filter(
                        self.rate,
                        f32::from_bits(p.frequency.load(Relaxed)),
                        f32::from_bits(p.gain.load(Relaxed)),
                        f32::from_bits(p.q.load(Relaxed)),
                        15,
                        FilterKind::from_index(p.kind.load(Relaxed)),
                    );
                    for side in &mut self.parametric {
                        side[i] = DirectForm1::new(c);
                    }
                }
            }
            let bands = s.bands.load(Relaxed);
            let alpha = 1. - (-64. / (self.rate * 0.025)).exp();
            if self.count != bands
                || (0..bands)
                    .any(|i| self.kinds[i] != FilterKind::from_index(s.kinds[i].load(Relaxed)))
            {
                self.previous_filters = self.filters;
                self.previous_count = self.count;
                self.transition = self.transition_length;
                let identity = peaking(self.rate, 1000., 0., 1., bands);
                self.filters = [[DirectForm1::new(identity); 15]; 2];
                self.gains.fill(0.);
                for i in 0..bands {
                    self.kinds[i] = FilterKind::from_index(s.kinds[i].load(Relaxed));
                    self.frequencies[i] = f32::from_bits(s.frequencies[i].load(Relaxed));
                    self.q[i] = resolved_q(
                        self.rate,
                        self.frequencies[i],
                        f32::from_bits(s.q[i].load(Relaxed)),
                        bands,
                    );
                }
                self.count = bands;
            }
            for i in 0..bands {
                let target = if s.enabled.load(Relaxed) {
                    f32::from_bits(s.gains[i].load(Relaxed))
                } else {
                    0.
                };
                self.gains[i] += alpha * (target - self.gains[i]);
                let frequency = f32::from_bits(s.frequencies[i].load(Relaxed));
                let q = resolved_q(
                    self.rate,
                    frequency,
                    f32::from_bits(s.q[i].load(Relaxed)),
                    bands,
                );
                let q = if self.kinds[i] != FilterKind::Peak
                    && f32::from_bits(s.q[i].load(Relaxed)) == 0.
                {
                    std::f32::consts::FRAC_1_SQRT_2
                } else {
                    q
                };
                // Smooth geometry in log space: positive frequency/Q stay positive,
                // and every coefficient set is designed from stable RBJ parameters.
                self.frequencies[i] *= (alpha * (frequency / self.frequencies[i]).ln()).exp();
                self.q[i] *= (alpha * (q / self.q[i]).ln()).exp();
                let c = design_filter(
                    self.rate,
                    self.frequencies[i],
                    self.gains[i],
                    self.q[i],
                    bands,
                    self.kinds[i],
                );
                for side in &mut self.filters {
                    side[i].replace_coefficients(c);
                }
            }
            let preamp = if s.enabled.load(Relaxed) || self.param_count > 0 {
                f32::from_bits(s.preamp.load(Relaxed))
            } else {
                0.
            };
            self.target_level = f32::from_bits(s.volume.load(Relaxed)) * db_to_linear(preamp);
        }
        self.tick = (self.tick + 1) % 64;
        let mode = match s.replay_mode.load(Relaxed) {
            1 => ReplayGainMode::Track,
            2 => ReplayGainMode::Album,
            _ => ReplayGainMode::Off,
        };
        let source_gain = rg.gain(
            mode,
            f32::from_bits(s.replay_preamp.load(Relaxed)),
            s.peak_protection.load(Relaxed),
        );
        let other_gain = other
            .map(|(_, gain)| {
                gain.gain(
                    mode,
                    f32::from_bits(s.replay_preamp.load(Relaxed)),
                    s.peak_protection.load(Relaxed),
                )
            })
            .unwrap_or(0.);
        let alpha = 1. - (-1. / (self.rate * 0.010)).exp();
        self.level += alpha * (self.target_level - self.level);
        self.balance += alpha * (f32::from_bits(s.balance.load(Relaxed)) - self.balance);
        let mut output = [0.; 2];
        for channel in 0..2 {
            let mixed = input[channel] * source_gain
                + other
                    .map(|(pcm, _)| pcm[channel] * other_gain)
                    .unwrap_or(0.);
            let mut value = mixed;
            if s.enabled.load(Relaxed) {
                for f in &mut self.filters[channel][..self.count] {
                    value = f.run(value);
                }
            }
            if self.transition > 0 {
                let mut previous = mixed;
                for f in &mut self.previous_filters[channel][..self.previous_count] {
                    previous = f.run(previous);
                }
                let mix = 1. - self.transition as f32 / self.transition_length as f32;
                value = previous + (value - previous) * mix;
            }
            let dry = value;
            for filter in &mut self.parametric[channel][..self.param_count] {
                value = filter.run(value);
            }
            if self.param_transition > 0 {
                let mut previous = dry;
                for filter in &mut self.old_parametric[channel][..self.old_param_count] {
                    previous = filter.run(previous);
                }
                let mix = 1. - self.param_transition as f32 / self.transition_length as f32;
                value = previous + (value - previous) * mix;
            }
            let balance = if channel == 0 {
                1. - self.balance.max(0.)
            } else {
                1. + self.balance.min(0.)
            };
            value *= self.level * balance;
            output[channel] = if s.peak_protection.load(Relaxed) {
                soft_clip(value)
            } else {
                value
            };
        }
        let crossfeed = f32::from_bits(s.crossfeed.load(Relaxed));
        let alpha = 1. - (-std::f32::consts::TAU * 700. / self.rate).exp();
        for (state, value) in self.crossfeed_low.iter_mut().zip(output) {
            *state += alpha * (value - *state);
        }
        if crossfeed > 0. {
            output = [
                (output[0] + crossfeed * self.crossfeed_low[1]) / (1. + crossfeed),
                (output[1] + crossfeed * self.crossfeed_low[0]) / (1. + crossfeed),
            ];
        }
        self.param_transition = self.param_transition.saturating_sub(1);
        self.transition = self.transition.saturating_sub(1);
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_parametric_cascade_and_bypass() {
        let shared = SharedDsp::default();
        let mut settings = DspSettings {
            enabled: false,
            volume: 1.,
            peak_protection: false,
            parametric: vec![ParametricBand {
                frequency: 1000.,
                gain: 6.0206,
                ..Default::default()
            }],
            ..Default::default()
        };
        let amplitude = |settings: &DspSettings| {
            shared.set(settings).unwrap();
            let mut dsp = Dsp::new(48000);
            let mut energy = 0_f64;
            for i in 0..96000 {
                let x = (std::f32::consts::TAU * 1000. * i as f32 / 48000.).sin() * 0.1;
                let y = dsp.process([x; 2], ReplayGain::default(), &shared);
                assert_eq!(y[0], y[1]);
                if i >= 48000 {
                    energy += f64::from(y[0]).powi(2);
                }
            }
            (energy / 24000.).sqrt()
        };
        assert!((amplitude(&settings) - 0.2).abs() < 0.001);
        settings.enabled = true;
        settings.gains[5] = -6.0206;
        settings.q = vec![0.707; 10];
        assert!((amplitude(&settings) - 0.1).abs() < 0.001);
        settings.enabled = false;
        settings.parametric[0].enabled = false;
        assert!((amplitude(&settings) - 0.1).abs() < 0.001);
        assert!(settings.transparent());
    }
    #[test]
    fn crossfade_replaygain_is_per_source_and_balance_attenuates_only_one_channel() {
        let shared = SharedDsp::default();
        shared
            .set(&DspSettings {
                enabled: false,
                volume: 1.,
                balance: 1.,
                replay_gain: ReplayGainMode::Track,
                peak_protection: false,
                ..Default::default()
            })
            .unwrap();
        let mut dsp = Dsp::new(48000);
        let a = ReplayGain {
            track_db: Some(-6.0206),
            ..Default::default()
        };
        let b = ReplayGain {
            track_db: Some(6.0206),
            ..Default::default()
        };
        let mut output = [0.; 2];
        for _ in 0..48000 {
            output = dsp.process_mixed([0.05; 2], a, Some(([0.05; 2], b)), &shared);
        }
        assert!(output[0].abs() < 1e-5);
        assert!((output[1] - 0.125).abs() < 1e-5);
    }
    #[test]
    fn replaygain_missing_peak_invalid_tags_preamp_and_clipping() {
        let g = ReplayGain {
            track_db: Some(f32::NAN),
            album_db: Some(-6.),
            track_peak: Some(f32::INFINITY),
            album_peak: Some(2.),
        };
        assert!((g.gain(ReplayGainMode::Track, 6., true) - db_to_linear(6.)).abs() < 1e-6);
        assert!(g.gain(ReplayGainMode::Album, 12., true) <= 0.5);
        assert_eq!(
            ReplayGain {
                track_db: None,
                album_db: Some(-12.),
                ..Default::default()
            }
            .gain(ReplayGainMode::Track, 0., true),
            1.
        );
        assert!(
            DspSettings {
                balance: f32::NAN,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
    #[test]
    fn replay_gain_modes_and_peak() {
        let rg = ReplayGain {
            track_db: Some(-6.),
            album_db: Some(6.),
            album_peak: Some(0.9),
            ..Default::default()
        };
        assert!((rg.gain(ReplayGainMode::Track, 0., false) - 0.5011872).abs() < 1e-5);
        assert!((rg.gain(ReplayGainMode::Album, 0., true) - 1. / 0.9).abs() < 1e-5);
        assert_eq!(rg.gain(ReplayGainMode::Off, 18., false), 1.);
        assert_eq!(
            ReplayGain::default().gain(ReplayGainMode::Album, 0., true),
            1.
        );
    }
    #[test]
    fn eq_response_both_layouts() {
        for bands in [10, 15] {
            let mut s = DspSettings {
                bands,
                gains: vec![0.; bands],
                ..Default::default()
            };
            for f in [40., 1000., 16000.] {
                assert!(response_db(&s, 48000., f).abs() < 0.02);
            }
            s.gains[5] = 6.;
            assert!((response_db(&s, 48000., s.centers()[5]) - 6.).abs() < 0.03);
            s.gains[5] = -6.;
            assert!((response_db(&s, 48000., s.centers()[5]) + 6.).abs() < 0.03);
        }
    }
    #[test]
    fn limiter_is_transparent_below_knee_and_bounded() {
        for x in [-0.9, 0., 0.8] {
            assert_eq!(soft_clip(x), x);
        }
        for x in [-100., -1.1, 1.1, 100.] {
            assert!(soft_clip(x).abs() <= 1.);
        }
        assert_eq!(soft_clip(f32::NAN), 0.);
    }
    #[test]
    fn gain_change_is_smoothed() {
        let shared = SharedDsp::default();
        let mut dsp = Dsp::new(48000);
        for _ in 0..48000 {
            dsp.process([0.1; 2], ReplayGain::default(), &shared);
        }
        shared
            .set(&DspSettings {
                volume: 0.,
                ..Default::default()
            })
            .unwrap();
        let mut prev = 0.065;
        for _ in 0..9600 {
            let y = dsp.process([0.1; 2], ReplayGain::default(), &shared)[0];
            assert!((y - prev).abs() < 0.001);
            prev = y;
        }
        assert!(prev < 0.00001);
    }
    #[test]
    fn changing_topology_and_geometry_keeps_signal_continuous() {
        let shared = SharedDsp::default();
        let mut dsp = Dsp::new(48000);
        let mut settings = DspSettings {
            gains: vec![6.; 10],
            ..Default::default()
        };
        shared.set(&settings).unwrap();
        let tone = |i: usize| [(std::f32::consts::TAU * 997. * i as f32 / 48000.).sin() * 0.02; 2];
        let mut previous = 0.;
        for i in 0..48000 {
            previous = dsp.process(tone(i), ReplayGain::default(), &shared)[0];
        }
        settings.bands = 15;
        settings.gains = vec![-6.; 15];
        settings.frequencies = EQ15.iter().map(|f| f * 0.9).collect();
        settings.q = vec![2.; 15];
        shared.set(&settings).unwrap();
        for i in 48000..57600 {
            let current = dsp.process(tone(i), ReplayGain::default(), &shared)[0];
            assert!(current.is_finite());
            assert!((current - previous).abs() < 0.025, "topology step at {i}");
            previous = current;
        }
        settings.frequencies[6] = 1500.;
        settings.q[6] = 0.2;
        shared.set(&settings).unwrap();
        for i in 57600..67200 {
            let current = dsp.process(tone(i), ReplayGain::default(), &shared)[0];
            assert!(current.is_finite());
            assert!((current - previous).abs() < 0.025, "parameter step at {i}");
            previous = current;
        }
    }
}
