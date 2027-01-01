//! Streaming WSOLA on the decode worker. Stereo channels share alignment.
//! Speed/pitch resampling is performed separately by the sinc converter.
use std::collections::VecDeque;
const HOP: usize = 512;
const SEARCH: usize = 128;
pub struct Tempo {
    factor: f64,
    buffer: VecDeque<[f32; 2]>,
    base: u64,
    next: f64,
    overlap: Option<Vec<[f32; 2]>>,
    input: u64,
    output: u64,
}
impl Tempo {
    pub fn new(factor: f64) -> Self {
        Self {
            factor,
            buffer: VecDeque::new(),
            base: 0,
            next: 0.,
            overlap: None,
            input: 0,
            output: 0,
        }
    }
    pub fn push(&mut self, pcm: &[[f32; 2]]) -> Vec<[f32; 2]> {
        self.input += pcm.len() as u64;
        if (self.factor - 1.).abs() < 1e-6 {
            self.output += pcm.len() as u64;
            return pcm.to_vec();
        }
        self.buffer.extend(pcm);
        self.process(false)
    }
    fn process(&mut self, finish: bool) -> Vec<[f32; 2]> {
        let mut out = vec![];
        let target = (self.input as f64 / self.factor).round() as u64;
        loop {
            let center = (self.next.round() as u64).saturating_sub(self.base) as usize;
            if finish && self.output >= target {
                break;
            }
            if center + SEARCH + 2 * HOP > self.buffer.len() {
                if !finish {
                    break;
                }
                self.buffer.resize(center + SEARCH + 2 * HOP, [0.; 2]);
            }
            let mut chosen = center;
            if let Some(old) = &self.overlap {
                let mut best = f64::NEG_INFINITY;
                for offset in (center.saturating_sub(SEARCH)..=center + SEARCH).step_by(8) {
                    let mut dot = 0.;
                    let mut energy = 1e-12;
                    for i in (0..HOP).step_by(8) {
                        for c in 0..2 {
                            let a = old[i][c] as f64;
                            let b = self.buffer[offset + i][c] as f64;
                            dot += a * b;
                            energy += b * b;
                        }
                    }
                    let score = dot / energy.sqrt();
                    if score > best {
                        best = score;
                        chosen = offset;
                    }
                }
            }
            for i in 0..HOP {
                let x = self.buffer[chosen + i];
                let mix = 0.5 - 0.5 * (std::f32::consts::PI * i as f32 / HOP as f32).cos();
                let value = self.overlap.as_ref().map_or(x, |old| {
                    [
                        old[i][0] * (1. - mix) + x[0] * mix,
                        old[i][1] * (1. - mix) + x[1] * mix,
                    ]
                });
                if !finish || self.output < target {
                    out.push(value);
                    self.output += 1;
                }
            }
            self.overlap = Some((0..HOP).map(|i| self.buffer[chosen + HOP + i]).collect());
            self.next += HOP as f64 * self.factor;
            let discard = (self.next.floor() as u64)
                .saturating_sub(self.base + SEARCH as u64)
                .min(self.buffer.len() as u64) as usize;
            self.buffer.drain(..discard);
            self.base += discard as u64;
        }
        out
    }
    pub fn finish(&mut self) -> Vec<[f32; 2]> {
        if (self.factor - 1.).abs() < 1e-6 {
            vec![]
        } else {
            self.process(true)
        }
    }
}
pub struct SilenceTrimmer {
    threshold: f32,
    started: bool,
    pending: usize,
    quiet_blocks: Vec<(usize, Box<[[f32; 2]]>)>,
    pub leading: u64,
}
impl SilenceTrimmer {
    pub fn new(db: f32) -> Self {
        Self {
            threshold: 10_f32.powf(db / 20.),
            started: false,
            pending: 0,
            quiet_blocks: vec![],
            leading: 0,
        }
    }
    fn hold(&mut self, pcm: &[[f32; 2]]) {
        // A threshold is only a boundary detector. Preserve quiet nonzero
        // samples if audio resumes; long runs of digital zero need no storage.
        if pcm.iter().any(|v| *v != [0.; 2]) {
            self.quiet_blocks.push((self.pending, pcm.into()));
        }
        self.pending += pcm.len();
    }
    pub fn push(&mut self, pcm: &[[f32; 2]]) -> Vec<[f32; 2]> {
        let Some(last) = pcm
            .iter()
            .rposition(|v| v[0].abs() > self.threshold || v[1].abs() > self.threshold)
        else {
            if self.started {
                self.hold(pcm);
            } else {
                self.leading += pcm.len() as u64;
            }
            return vec![];
        };
        let first = if self.started {
            0
        } else {
            pcm.iter()
                .position(|v| v[0].abs() > self.threshold || v[1].abs() > self.threshold)
                .unwrap()
        };
        if !self.started {
            self.leading += first as u64;
        }
        self.started = true;
        let mut out = vec![[0.; 2]; std::mem::take(&mut self.pending)];
        for (offset, block) in self.quiet_blocks.drain(..) {
            out[offset..offset + block.len()].copy_from_slice(&block);
        }
        out.extend_from_slice(&pcm[first..=last]);
        self.hold(&pcm[last + 1..]);
        out
    }
    /// End-of-track silence is discarded; internal silence is restored above.
    pub fn finish(&mut self) {
        self.pending = 0;
        self.quiet_blocks.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tempo_lengths_pitch_and_stereo_alignment() {
        let pcm: Vec<_> = (0..48000)
            .map(|i| {
                let s = (std::f32::consts::TAU * 440. * i as f32 / 48000.).sin() * 0.1;
                [s, s]
            })
            .collect();
        for factor in [0.5, 0.8, 1., 1.4, 2.] {
            let mut t = Tempo::new(factor);
            let mut out = vec![];
            for chunk in pcm.chunks(701) {
                out.extend(t.push(chunk));
            }
            out.extend(t.finish());
            assert_eq!(out.len(), (pcm.len() as f64 / factor).round() as usize);
            assert!(out.iter().all(|v| v[0] == v[1] && v[0].is_finite()));
            let crossings = out
                .windows(2)
                .filter(|v| v[0][0] <= 0. && v[1][0] > 0.)
                .count();
            let hz = crossings as f64 * 48000. / out.len() as f64;
            assert!((hz - 440.).abs() < 20., "{factor}: {hz}");
        }
    }
    #[test]
    fn trimmer_retains_internal_silence_across_packets() {
        let mut t = SilenceTrimmer::new(-80.);
        assert!(t.push(&[[0.; 2]; 30]).is_empty());
        assert_eq!(t.push(&[[0.1; 2], [0.; 2]]), vec![[0.1; 2]]);
        assert!(t.push(&[[0.; 2]; 20]).is_empty());
        assert_eq!(t.push(&[[0.2; 2], [0.; 2]]).len(), 22);
        t.finish();
        assert_eq!(t.pending, 0);
        let quiet = [0.000_001, -0.000_002];
        let mut t = SilenceTrimmer::new(-80.);
        assert_eq!(t.push(&[[0.; 2], [0.1; 2], quiet]), [[0.1; 2]]);
        assert!(t.push(&[[0.; 2], quiet]).is_empty());
        assert_eq!(
            t.push(&[quiet, [0.2; 2], quiet]),
            [quiet, [0.; 2], quiet, quiet, [0.2; 2]]
        );
        t.finish();
        assert!(t.quiet_blocks.is_empty());
    }
}
