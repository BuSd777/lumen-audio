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
fn word_stamp(tag: &str) -> Option<i64> {
    let (m, s) = tag.split_once(':')?;
    let (m, s) = (m.parse::<u32>().ok()?, s.parse::<f64>().ok()?);
    (m <= 10000 && s.is_finite() && (0. ..60.).contains(&s))
        .then_some(i64::from(m) * 60000 + (s * 1000.).round() as i64)
}
fn enhanced_words(mut rest: &str, mut at: i64) -> (String, Vec<Word>) {
    let mut words = Vec::new();
    let mut text = String::new();
    let mut enhanced = false;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open + 1..].find('>') else {
            break;
        };
        let Some(stamp) = word_stamp(&rest[open + 1..open + 1 + close]) else {
            break;
        };
        if open > 0 {
            let part = &rest[..open];
            text.push_str(part);
            words.push(Word {
                at_ms: at,
                text: part.into(),
            });
        }
        at = stamp;
        rest = &rest[open + close + 2..];
        enhanced = true;
    }
    text.push_str(rest);
    if !rest.is_empty() {
        words.push(Word {
            at_ms: at,
            text: rest.into(),
        });
    }
    if !enhanced {
        words.clear();
    }
    (text, words)
}
pub fn parse_lrc(text: &str) -> Lyrics {
    let mut lines = vec![];
    let mut offset = 0;
    let mut plain = vec![];
    for line in text.trim_start_matches('\u{feff}').lines() {
        let mut rest = line.trim();
        let mut stamps = vec![];
        while let Some(s) = rest.strip_prefix('[') {
            let Some((tag, remaining)) = s.split_once(']') else {
                break;
            };
            if let Some(v) = tag.strip_prefix("offset:") {
                offset = v.parse::<i64>().unwrap_or(0).clamp(-3_600_000, 3_600_000);
            } else if let Some((m, s)) = tag.split_once(':')
                && let (Ok(m), Ok(s)) = (m.parse::<u32>(), s.parse::<f64>())
                && s.is_finite()
                && (0. ..60.).contains(&s)
                && m <= 10000
            {
                stamps.push(i64::from(m) * 60000 + (s * 1000.).round() as i64);
            }
            rest = remaining;
        }
        if stamps.is_empty() {
            if !rest.is_empty() {
                plain.push(rest);
            }
        } else {
            for at_ms in stamps {
                let (text, words) = enhanced_words(rest, at_ms);
                lines.push(Line { at_ms, text, words });
            }
        }
    }
    for l in &mut lines {
        l.at_ms = (l.at_ms + offset).max(0);
        for word in &mut l.words {
            word.at_ms = (word.at_ms + offset).max(0);
        }
    }
    lines.sort_by_key(|l| l.at_ms);
    let synchronized = !lines.is_empty();
    Lyrics {
        source: String::new(),
        plain: if synchronized {
            lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            plain.join("\n")
        },
        lines,
        synchronized,
    }
}
pub fn load(path: &Path, embedded: Option<&str>) -> Result<Lyrics> {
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
        let mut l = parse_lrc(&fs::read_to_string(sidecar)?);
        l.source = "LRC".into();
        return Ok(l);
    }
    let file = lofty::read_from_path(path)?;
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
                    return Ok(Lyrics {
                        source: "SYLT".into(),
                        plain: lines
                            .iter()
                            .map(|l| l.text.as_str())
                            .collect::<Vec<_>>()
                            .join("\n"),
                        synchronized: true,
                        lines,
                    });
                }
            }
        }
    }
    let mut fallback = Lyrics::default();
    if let Some(tag) = file.tag(TagType::VorbisComments) {
        let native: lofty::ogg::tag::VorbisComments = tag.clone().into();
        for key in ["SYNCEDLYRICS", "LYRICS", "UNSYNCEDLYRICS"] {
            for text in native.get_all(key) {
                let mut lyrics = parse_lrc(text);
                lyrics.source = format!("Vorbis {key}");
                if lyrics.synchronized {
                    return Ok(lyrics);
                }
                if fallback.plain.is_empty() {
                    fallback = lyrics;
                }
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
                if lyrics.synchronized {
                    return Ok(lyrics);
                }
                if fallback.plain.is_empty() {
                    fallback = lyrics;
                }
            }
        }
    }
    if fallback.plain.is_empty() {
        fallback = parse_lrc(embedded.unwrap_or(""));
        fallback.source = "Теги USLT / Lyrics".into();
    }
    Ok(fallback)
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
