//! Optional independent reference checks use only a locally generated test signal.
use player_audio::{
    decoder::{self, Decoder},
    encode,
};
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};
fn reference(program: &str, args: &[&str], input: &Path, output: &Path) {
    let status = Command::new(program)
        .args(["-nostdin", "-v", "error", "-n", "-i"])
        .arg(input)
        .args(args)
        .arg(output)
        .stdin(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
}
#[test]
fn alac_aiff_wavpack_and_native_encoders_interoperate_with_local_reference() {
    let ffmpeg = if Path::new("/opt/homebrew/bin/ffmpeg").exists() {
        "/opt/homebrew/bin/ffmpeg"
    } else {
        "ffmpeg"
    };
    if Command::new(ffmpeg)
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_err()
    {
        eprintln!("Optional format oracle unavailable: local ffmpeg not installed");
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let input = root.path().join("source.wav");
    let pcm: Vec<_> = (0..48137)
        .map(|i| {
            let v =
                ((std::f32::consts::TAU * 431. * i as f32 / 48000.).sin() * 2000.).round() / 32768.;
            [v, -v]
        })
        .collect();
    encode::wav(&input, 48000, 16, &pcm).unwrap();
    let expected = decoder::decode_file(&input).unwrap().1;
    for (extension, codec) in [("m4a", "alac"), ("aiff", "pcm_s16be"), ("wv", "wavpack")] {
        let output = root.path().join(format!("test.{extension}"));
        reference(ffmpeg, &["-map", "0:a:0", "-c:a", codec], &input, &output);
        let (rate, decoded) =
            decoder::decode_file(&output).unwrap_or_else(|e| panic!("{extension}: {e:#}"));
        assert_eq!(rate, 48000);
        assert_eq!(decoded, expected, "{extension}");
    }
    for ext in ["flac", "wav", "opus", "ogg"] {
        let output = root.path().join(format!("native.{ext}"));
        match ext {
            "flac" => encode::flac(&output, 48000, 24, &pcm),
            "wav" => encode::wav(&output, 48000, 24, &pcm),
            "opus" => encode::opus(&output, 48000, 128, &pcm),
            _ => encode::vorbis(&output, 48000, 192, &pcm),
        }
        .unwrap();
        let reference_pcm = root.path().join(format!("{ext}.f32"));
        reference(
            ffmpeg,
            &["-map", "0:a:0", "-f", "f32le"],
            &output,
            &reference_pcm,
        );
        assert_eq!(
            fs::metadata(&reference_pcm).unwrap().len() / 8,
            pcm.len() as u64,
            "{ext} exact frame count"
        );
        let (rate, decoded) = decoder::decode_file(&output).unwrap();
        assert_eq!(rate, 48000);
        assert_eq!(decoded.len(), pcm.len(), "native {ext} exact frame count");
    }
    let wma = root.path().join("optional.wma");
    reference(ffmpeg, &["-c:a", "wmav2"], &input, &wma);
    assert!(Decoder::open(&wma).is_err());
    decoder::set_external_decoder(Some(if ffmpeg.starts_with('/') {
        ffmpeg.into()
    } else {
        std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|p| p.join(ffmpeg))
            .find(|p| p.is_file())
            .unwrap()
    }))
    .unwrap();
    let mut external = Decoder::open(&wma).unwrap();
    assert!(external.uses_external());
    assert_eq!(external.sample_rate, 48000);
    assert!(!external.next_stereo().unwrap().unwrap().is_empty());
    drop(external);
    decoder::set_external_decoder(None).unwrap();
}
#[test]
fn truncated_flac_is_not_treated_as_a_clean_end() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("truncated.flac");
    let pcm: Vec<_> = (0..48000)
        .map(|i| [((i as f32 * 0.1).sin()) * 0.1; 2])
        .collect();
    encode::flac(&path, 48000, 24, &pcm).unwrap();
    let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(file.metadata().unwrap().len() - 100).unwrap();
    assert!(decoder::decode_file(&path).is_err());
}
