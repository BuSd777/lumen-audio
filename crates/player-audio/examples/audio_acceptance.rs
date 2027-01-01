//! Live output-rate/device negotiation. Uses only a quiet original test signal.
use anyhow::{Result, ensure};
use player_audio::{
    dsp::DspSettings,
    engine::{Engine, QueueTrack},
    output::OutputOptions,
};
use std::{
    thread,
    time::{Duration, Instant},
};
fn wait(engine: &Engine) -> Result<()> {
    let start = Instant::now();
    loop {
        let status = engine.status();
        ensure!(status.error.is_none(), "{status:?}");
        if !status.buffering && status.sample_rate > 0 {
            return Ok(());
        }
        ensure!(
            start.elapsed() < Duration::from_secs(15),
            "Output negotiation timeout: {status:?}"
        );
        thread::sleep(Duration::from_millis(10));
    }
}
fn main() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("quiet-original.wav");
    let pcm: Vec<_> = (0..48000 * 12)
        .map(|i| {
            let sample = (std::f32::consts::TAU * 997. * i as f32 / 48000.).sin() * 0.003;
            [sample, sample]
        })
        .collect();
    player_audio::encode::wav(&path, 48000, 24, &pcm)?;
    let tracks = vec![QueueTrack {
        id: 1,
        path,
        replay_gain: Default::default(),
        region: None,
    }];
    let devices = player_audio::engine::devices()?;
    ensure!(!devices.is_empty(), "No output devices");
    println!("Devices: {devices:?}");
    let args: Vec<_> = std::env::args().collect();
    let selected = args
        .iter()
        .position(|v| v == "--device")
        .map(|i| {
            args.get(i + 1)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("--device requires an exact device ID"))
        })
        .transpose()?;
    if let Some(id) = &selected {
        ensure!(devices.iter().any(|d| &d.id == id), "Unknown device: {id}");
    }
    let engine = Engine::new();
    engine.set_device(selected.clone())?;
    engine.set_dsp(&DspSettings {
        enabled: false,
        volume: 0.12,
        ..Default::default()
    })?;
    engine.load(tracks.clone(), 0, 0.)?;
    wait(&engine)?;
    for rate in [44100, 48000, 96000, 48000] {
        engine.set_output_options(&OutputOptions {
            target_rate: Some(rate),
            buffer_frames: Some(1024),
            ..Default::default()
        })?;
        wait(&engine)?;
        engine.load(tracks.clone(), 0, 0.)?;
        wait(&engine)?;
        engine.set_playing(true);
        thread::sleep(Duration::from_millis(650));
        let status = engine.status();
        println!("Rate requested {rate}: {status:?}");
        ensure!(
            status.playing && status.error.is_none() && status.underruns == 0,
            "Rate transition: {status:?}"
        );
        engine.set_playing(false);
    }
    let local_only = std::env::args().any(|arg| arg == "--local-only");
    for device in devices {
        if local_only && device.id.ends_with("-airplay") {
            println!("Network endpoint excluded by --local-only: {}", device.name);
            continue;
        }
        engine.set_device(Some(device.id))?;
        wait(&engine)?;
        engine.load(tracks.clone(), 0, 0.)?;
        wait(&engine)?;
        engine.set_playing(true);
        thread::sleep(Duration::from_millis(650));
        let status = engine.status();
        println!("Device {}: {status:?}", device.name);
        ensure!(
            status.playing && status.error.is_none() && status.underruns == 0,
            "Device switch: {status:?}"
        );
        engine.set_playing(false);
    }
    // Test Hog success or a stated Shared fallback without changing OS defaults.
    engine.set_device(selected)?;
    wait(&engine)?;
    engine.set_output_options(&OutputOptions {
        exclusive: true,
        match_source_rate: true,
        ..Default::default()
    })?;
    wait(&engine)?;
    engine.load(tracks, 0, 0.)?;
    wait(&engine)?;
    engine.set_playing(true);
    thread::sleep(Duration::from_millis(800));
    let status = engine.status();
    println!("Final Exclusive / fallback: {status:?}");
    engine.set_playing(false);
    engine.shutdown();
    ensure!(
        status.playing && status.underruns == 0 && status.error.is_none(),
        "Final output: {status:?}"
    );
    Ok(())
}
