//! Live seek/device/EQ regression. Only temporary, original engineering WAVs.
use anyhow::{Result, ensure};
use player_audio::{
    dsp::DspSettings,
    engine::{Engine, QueueTrack},
};
use std::{
    thread,
    time::{Duration, Instant},
};
fn wait(engine: &Engine) -> Result<()> {
    let start = Instant::now();
    while engine.status().buffering && start.elapsed() < Duration::from_secs(10) {
        thread::sleep(Duration::from_millis(10));
    }
    ensure!(
        !engine.status().buffering && engine.status().error.is_none(),
        "{:?}",
        engine.status()
    );
    Ok(())
}
fn main() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut tracks = vec![];
    for (i, rate) in [48000, 44100, 48000].into_iter().enumerate() {
        let path = temp.path().join(format!("signal-{i}.wav"));
        let mut file = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 1,
                sample_rate: rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for n in 0..rate * 3 {
            file.write_sample(
                ((std::f32::consts::TAU * 997. * n as f32 / rate as f32).sin() * 300.) as i16,
            )?;
        }
        file.finalize()?;
        tracks.push(QueueTrack {
            id: i as i64,
            path,
            replay_gain: Default::default(),
            region: None,
        });
    }
    let engine = Engine::new();
    engine.set_dsp(&DspSettings {
        volume: 0.12,
        ..Default::default()
    })?;
    engine.load(tracks.clone(), 0, 0.)?;
    wait(&engine)?;
    engine.set_playing(true);
    for position in [0.2, 1.4, 0.7, 1.8] {
        engine.load(tracks.clone(), 0, position)?;
        wait(&engine)?;
        thread::sleep(Duration::from_millis(170));
        println!("Seek {position}: {:?}", engine.status());
    }
    engine.set_dsp(&DspSettings {
        volume: 0.12,
        bands: 15,
        gains: vec![3.; 15],
        ..Default::default()
    })?;
    thread::sleep(Duration::from_millis(100));
    engine.set_playing(false);
    engine.set_device(None)?;
    wait(&engine)?;
    engine.set_playing(true);
    thread::sleep(Duration::from_secs(5));
    let status = engine.status();
    engine.set_playing(false);
    engine.shutdown();
    println!("Final: {status:?}");
    ensure!(
        status.index >= 1,
        "Mixed-rate track transition did not happen"
    );
    ensure!(
        status.underruns == 0 && status.stream_opens == 2 && status.error.is_none(),
        "Live transport regression"
    );
    Ok(())
}
