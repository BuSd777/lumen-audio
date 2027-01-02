use anyhow::{Result, ensure};
use lofty::{
    config::{ParseOptions, ParsingMode},
    file::{AudioFile, FileType, TaggedFileExt},
    id3::v2::{Frame, Id3v2Tag, SynchronizedTextFrame, TimestampFormat},
    mpeg::{Layer, MpegFile, MpegVersion},
    tag::{ItemKey, TagType},
};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Line {
    pub at_ms: i64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<Word>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Word {
    pub at_ms: i64,
    pub text: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Lyrics {
    pub source: String,
    pub lines: Vec<Line>,
    pub plain: String,
    pub synchronized: bool,
}
fn mpeg_timing(path: &Path) -> Option<(u64, u64)> {
    let mut input = fs::File::open(path).ok()?;
    let file = MpegFile::read_from(&mut input, ParseOptions::new().read_tags(false)).ok()?;
    let p = file.properties();
    let samples = match (p.layer(), p.version()) {
        (Layer::Layer1, _) => 384,
        (Layer::Layer2, _) | (Layer::Layer3, MpegVersion::V1) => 1152,
        (Layer::Layer3, MpegVersion::V2 | MpegVersion::V2_5) => 576,
        _ => return None,
    };
    (p.sample_rate() > 0).then_some((samples, u64::from(p.sample_rate())))
}
#[path = "lyrics_lrc.rs"]
mod lrc;
pub use lrc::parse_lrc;
// Richest local source wins; ties preserve sidecar > embedded metadata > other tags.
fn lyrics_rank(lyrics: &Lyrics) -> u8 {
    if lyrics.lines.iter().any(|line| !line.words.is_empty()) {
        3
    } else if lyrics.synchronized {
        2
    } else {
        u8::from(!lyrics.plain.trim().is_empty())
    }
}
fn prefer_local(best: &mut Lyrics, candidate: Lyrics) {
    if lyrics_rank(&candidate) > lyrics_rank(best) {
        *best = candidate;
    }
}
pub fn load(path: &Path, embedded: Option<&str>) -> Result<Lyrics> {
    let mut best = Lyrics::default();
    let mut sidecar = path.with_extension("lrc");
    if !sidecar.is_file()
        && let Some(parent) = path.parent()
    {
        // Case-sensitive macOS volumes should also find TRACK.LRC.
        if let Ok(entries) = fs::read_dir(parent) {
            let wanted = sidecar
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if let Some(found) = entries
                .flatten()
                .find(|e| e.file_name().to_string_lossy().to_lowercase() == wanted)
            {
                sidecar = found.path();
            }
        }
    }
    if sidecar.is_file() {
        ensure!(fs::metadata(&sidecar)?.len() <= 2_000_000, "LRC too large");
        if let Ok(text) = fs::read_to_string(sidecar) {
            let mut lyrics = parse_lrc(&text);
            lyrics.source = "LRC".into();
            prefer_local(&mut best, lyrics);
        }
    }
    let mut lyrics = parse_lrc(embedded.unwrap_or(""));
    lyrics.source = "Теги USLT / Lyrics".into();
    prefer_local(&mut best, lyrics);
    if lyrics_rank(&best) == 3 {
        return Ok(best);
    }
    let file = match lofty::read_from_path(path) {
        Ok(file) => file,
        Err(_) if lyrics_rank(&best) > 0 => return Ok(best),
        Err(error) => return Err(error.into()),
    };
    if let Some(tag) = file.tag(TagType::Id3v2) {
        let native: Id3v2Tag = tag.clone().into();
        for f in native.iter() {
            if let Frame::Binary(b) = f
                && b.id().as_str() == "SYLT"
            {
                let Ok(sylt) =
                    SynchronizedTextFrame::parse(&b.data, ParsingMode::BestAttempt, b.flags())
                else {
                    continue;
                };
                let timing = match sylt.timestamp_format {
                    TimestampFormat::MS => Some((1, 1000)),
                    TimestampFormat::MPEG if file.file_type() == FileType::Mpeg => {
                        mpeg_timing(path)
                    }
                    _ => None,
                };
                if let Some((samples, rate)) = timing {
                    let mut lines: Vec<_> = sylt
                        .content
                        .into_iter()
                        .map(|(at, text)| Line {
                            at_ms: ((u64::from(at) * samples * 1000 + rate / 2) / rate) as i64,
                            text,
                            words: vec![],
                        })
                        .collect();
                    lines.sort_by_key(|l| l.at_ms);
                    if lines.is_empty() {
                        continue;
                    }
                    prefer_local(
                        &mut best,
                        Lyrics {
                            source: "SYLT".into(),
                            plain: lines
                                .iter()
                                .map(|l| l.text.as_str())
                                .collect::<Vec<_>>()
                                .join("\n"),
                            synchronized: true,
                            lines,
                        },
                    );
                }
            }
        }
    }
    if let Some(tag) = file.tag(TagType::VorbisComments) {
        let native: lofty::ogg::tag::VorbisComments = tag.clone().into();
        for key in ["SYNCEDLYRICS", "LYRICS", "UNSYNCEDLYRICS"] {
            for text in native.get_all(key) {
                let mut lyrics = parse_lrc(text);
                lyrics.source = format!("Vorbis {key}");
                prefer_local(&mut best, lyrics);
            }
        }
    }
    for tag in file.tags() {
        for item in tag.items() {
            let key = item.key();
            let accepted = matches!(&key, ItemKey::Lyrics | ItemKey::UnsyncLyrics);
            if accepted && let Some(text) = item.value().text() {
                let mut lyrics = parse_lrc(text);
                lyrics.source = match tag.tag_type() {
                    TagType::Id3v2 => "ID3v2 USLT",
                    TagType::VorbisComments => "Vorbis LYRICS / SYNCEDLYRICS",
                    TagType::Mp4Ilst => "MP4 ©lyr",
                    _ => "Встроенный текст",
                }
                .into();
                prefer_local(&mut best, lyrics);
            }
        }
    }
    Ok(best)
}
pub fn active_line(lines: &[Line], position_ms: i64) -> Option<usize> {
    lines
        .partition_point(|l| l.at_ms <= position_ms)
        .checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enhanced_local_text_wins_over_line_timing_and_plain_sidecars() {
        let dir = tempfile::tempdir().unwrap();
        let audio = dir.path().join("track.wav");
        let sidecar = audio.with_extension("lrc");
        let enhanced = "[00:01.00]<00:01.10>Тихий <00:01.60>свет";
        for text in ["Обычный локальный текст", "[00:01.00]Построчный текст"]
        {
            fs::write(&sidecar, text).unwrap();
            let lyrics = load(&audio, Some(enhanced)).unwrap();
            assert_eq!(lyrics.lines[0].words.len(), 2);
            assert_eq!(lyrics.source, "Теги USLT / Lyrics");
        }
        fs::write(&sidecar, enhanced).unwrap();
        let lyrics = load(&audio, Some("[00:01.00]Embedded line timing")).unwrap();
        assert_eq!(lyrics.lines[0].words[1].at_ms, 1600);
        assert_eq!(lyrics.source, "LRC");
    }
    #[test]
    fn source_priority_never_downgrades_explicit_word_timing() {
        let mut best = parse_lrc("[00:01.00]Line timed");
        prefer_local(
            &mut best,
            parse_lrc("[00:01.00]<00:01.10>Word <00:01.70>timed"),
        );
        prefer_local(&mut best, parse_lrc("[00:01.00]Other line timed"));
        prefer_local(&mut best, parse_lrc("Plain text"));
        assert_eq!(best.lines[0].words.len(), 2);
        assert_eq!(best.lines[0].words[1].at_ms, 1700);
    }
    #[test]
    fn enhanced_lrc_keeps_word_timing_offset_and_plain_text() {
        let l = parse_lrc(
            "[offset:-100]\n[00:01.00]<00:01.00>Мягкий <00:01.60>свет<00:02.00>\n[00:03.00]Обычная строка",
        );
        assert_eq!(l.lines[0].text, "Мягкий свет");
        assert_eq!(
            l.lines[0].words.iter().map(|w| w.at_ms).collect::<Vec<_>>(),
            vec![900, 1500]
        );
        assert_eq!(l.lines[0].words[0].text, "Мягкий ");
        assert!(l.lines[1].words.is_empty());
        assert!(!l.plain.contains('<'));
        assert_eq!(
            parse_lrc("[00:01.00]<oops>literal").lines[0].text,
            "<oops>literal"
        );
    }
    #[test]
    fn multiple_stamps_offset_and_seek() {
        let l =
            parse_lrc("[ar:Test]\n[00:01.25][00:04.000]First\n[00:02.500]Second\n[offset:-250]");
        assert_eq!(
            l.lines.iter().map(|l| l.at_ms).collect::<Vec<_>>(),
            vec![1000, 2250, 3750]
        );
        assert_eq!(active_line(&l.lines, 0), None);
        assert_eq!(active_line(&l.lines, 2250), Some(1));
        assert_eq!(active_line(&l.lines, 1000), Some(0));
        assert!(!parse_lrc("[99:99]bad\nplain").synchronized);
    }
}
