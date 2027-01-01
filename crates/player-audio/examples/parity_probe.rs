//! Live crossfade + optional exclusive/fallback using quiet original signals.
use anyhow::{Result, ensure};
use player_audio::{
    dsp::{DspSettings, ReplayGain, ReplayGainMode},
    engine::{Engine, QueueTrack},
    output::OutputOptions,
};
use std::{
    thread,
    time::{Duration, Instant},
};
fn wait(engine: &Engine) -> Result<()> {
    let start = Instant::now();
    while engine.status().buffering && start.elapsed() < Duration::from_secs(15) {
        thread::sleep(Duration::from_millis(20));
    }
    ensure!(
        !engine.status().buffering && engine.status().error.is_none(),
        "{:?}",
        engine.status()
    );
    Ok(())
}
fn main() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut tracks = vec![];
    for (i, rate) in [44100, 48000, 44100].into_iter().enumerate() {
        let path = tmp.path().join(format!("crossfade-{i}.wav"));
        let mut w = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 2,
                sample_rate: rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for n in 0..rate * 4 {
            let value =
                ((std::f32::consts::TAU * 997. * n as f32 / rate as f32).sin() * 100.) as i16;
            w.write_sample(value)?;
            w.write_sample(value)?;
        }
        w.finalize()?;
        tracks.push(QueueTrack {
            id: i as i64,
            path,
            replay_gain: ReplayGain {
                track_db: Some(if i == 1 { 3. } else { -3. }),
                ..Default::default()
            },
            region: None,
        });
    }
    let engine = Engine::new();
    engine.set_dsp(&DspSettings {
        volume: 0.12,
        replay_gain: ReplayGainMode::Track,
        ..Default::default()
    })?;
    engine.set_output_options(&OutputOptions {
        crossfade_seconds: 1.5,
        ..Default::default()
    })?;
    engine.load(tracks.clone(), 0, 0.)?;
    wait(&engine)?;
    engine.set_playing(true);
    let start = Instant::now();
    let mut seen = vec![];
    loop {
        thread::sleep(Duration::from_millis(20));
        let s = engine.status();
        if seen.last() != Some(&s.index) {
            seen.push(s.index);
            println!("Crossfade: {s:?}");
        }
        if !s.playing || start.elapsed() > Duration::from_secs(15) {
            break;
        }
    }
    let s = engine.status();
    ensure!(
        seen == [0, 1, 2]
            && !s.playing
            && s.stream_opens == 1
            && s.underruns == 0
            && s.error.is_none(),
        "Crossfade regression: {s:?}"
    );
    // Exclusive is opt-in and this probe keeps DSP active, so a loud hardware
    // gain or an unverified direct path is never exercised.
    engine.set_output_options(&OutputOptions {
        exclusive: true,
        ..Default::default()
    })?;
    wait(&engine)?;
    engine.load(tracks, 0, 0.)?;
    wait(&engine)?;
    engine.set_playing(true);
    thread::sleep(Duration::from_millis(800));
    let s = engine.status();
    println!("Exclusive / fallback: {s:?}");
    ensure!(s.underruns == 0 && s.error.is_none() && s.playing, "{s:?}");
    engine.set_playing(false);
    engine.shutdown();
    Ok(())
}
