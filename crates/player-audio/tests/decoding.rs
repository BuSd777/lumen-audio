use player_audio::decoder::decode_file;
use std::path::Path;
fn fixture(ext: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("tone.{ext}"))
}
#[test]
fn wav_flac_are_sample_identical() {
    let (rate, wav) = decode_file(&fixture("wav")).unwrap();
    let (flac_rate, flac) = decode_file(&fixture("flac")).unwrap();
    assert_eq!(rate, 48000);
    assert_eq!(flac_rate, rate);
    assert_eq!(wav.len(), 9600);
    assert_eq!(flac, wav);
}
#[test]
fn compressed_formats_decode_finite_pcm_and_trim_delay() {
    for ext in ["mp3", "m4a", "ogg", "opus"] {
        let (rate, pcm) = decode_file(&fixture(ext)).unwrap_or_else(|e| panic!("{ext}: {e:#}"));
        println!("{ext}: rate={rate} frames={}", pcm.len());
        assert_eq!(rate, 48000);
        assert!(
            pcm.len() >= 9000 && pcm.len() <= 11000,
            "{ext}: {} frames",
            pcm.len()
        );
        assert!(pcm.iter().flatten().all(|s| s.is_finite() && s.abs() < 1.));
        let rms = (pcm.iter().map(|f| f[0] * f[0]).sum::<f32>() / pcm.len() as f32).sqrt();
        assert!(rms > 0.02, "{ext} silently decoded to zero");
        if matches!(ext, "mp3" | "m4a" | "opus") {
            assert_eq!(pcm.len(), 9600, "{ext} encoder delay/padding not removed");
        }
    }
}
