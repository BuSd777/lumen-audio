//! Live CPAL check using the repository's original engineering fixtures only.
use anyhow::{Result, ensure};
use player_audio::{
    dsp::DspSettings,
    engine::{Engine, QueueTrack},
};
use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
fn main() -> Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    println!("Devices: {:?}", player_audio::engine::devices()?);
    let engine = Engine::new();
    engine.set_dsp(&DspSettings {
        volume: 0.12,
        ..Default::default()
    })?;
    engine.load(
        ["wav", "flac", "mp3", "m4a", "ogg", "opus"]
            .iter()
            .enumerate()
            .map(|(i, ext)| QueueTrack {
                id: i as i64,
                path: root.join(format!("tone.{ext}")),
                replay_gain: Default::default(),
                region: None,
            })
            .collect(),
        0,
        0.,
    )?;
    let start = Instant::now();
    while engine.status().buffering && start.elapsed() < Duration::from_secs(10) {
        thread::sleep(Duration::from_millis(20));
    }
    ensure!(engine.status().error.is_none(), "{:?}", engine.status());
    engine.set_playing(true);
    let start = Instant::now();
    let mut peak = 0_f32;
    let mut last = usize::MAX;
    loop {
        thread::sleep(Duration::from_millis(16));
        let s = engine.status();
        if s.index != last {
            println!(
                "Track {}: position={:.4}, stream_opens={}, underruns={}",
                s.index, s.position, s.stream_opens, s.underruns
            );
            last = s.index;
        }
        peak = engine.spectrum().into_iter().fold(peak, f32::max);
        if !s.playing || start.elapsed() > Duration::from_secs(10) {
            break;
        }
    }
    let s = engine.status();
    engine.shutdown();
    println!("Final: {s:?}; FFT peak={peak:.4}");
    ensure!(s.index == 5, "Queue did not reach last format");
    ensure!(s.stream_opens == 1, "Device reopened at track boundary");
    ensure!(s.underruns == 0, "Audio underrun");
    ensure!(s.error.is_none(), "Output error");
    ensure!(peak > 0.1, "No live FFT energy");
    Ok(())
}
