//! CPU budget check for native DSP/SRC, using original engineering samples.
use anyhow::{Result, ensure};
use player_audio::{
    dsp::{Dsp, DspSettings, ReplayGain, SharedDsp},
    resample::GaplessResampler,
};
use std::time::Instant;
fn main() -> Result<()> {
    let frames: Vec<_> = (0..144000)
        .map(|i| [(std::f32::consts::TAU * 997. * i as f32 / 48000.).sin() * 0.02; 2])
        .collect();
    let start = Instant::now();
    let mut converter = GaplessResampler::new(48000, 44100)?;
    let mut count = 0;
    for chunk in frames.chunks(1024) {
        count += converter.push(chunk)?.len();
    }
    count += converter.finish()?.len();
    let src = start.elapsed().as_secs_f64();
    println!(
        "SRC 48k -> 44.1k: {count} frames, 3 seconds in {src:.3}s ({:.1}x realtime)",
        3. / src
    );
    let shared = SharedDsp::default();
    shared.set(&DspSettings {
        bands: 15,
        gains: vec![3.; 15],
        ..Default::default()
    })?;
    let mut dsp = Dsp::new(48000);
    let start = Instant::now();
    for frame in frames {
        std::hint::black_box(dsp.process(frame, ReplayGain::default(), &shared));
    }
    let dsp_time = start.elapsed().as_secs_f64();
    println!(
        "15-band DSP: 3 seconds in {dsp_time:.3}s ({:.1}x realtime)",
        3. / dsp_time
    );
    ensure!(count == 132300, "SRC length");
    ensure!(
        src < 1.5 && dsp_time < 1.5,
        "Insufficient processing headroom"
    );
    Ok(())
}
