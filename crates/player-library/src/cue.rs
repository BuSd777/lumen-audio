//! Independent Red Book CUE reader. Positions remain integer CD frames (75 Hz).
use anyhow::{Context, Result, bail, ensure};
use encoding_rs::{SHIFT_JIS, WINDOWS_1251};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CueSheet {
    pub title: String,
    pub performer: String,
    pub genre: String,
    pub date: String,
    pub disc_id: String,
    pub tracks: Vec<CueTrack>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CueTrack {
    pub number: u32,
    pub file: String,
    pub title: String,
    pub performer: String,
    pub index00: Option<u64>,
    pub index01: u64,
    pub pregap: u64,
    pub postgap: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CueSource {
    pub sheet: PathBuf,
    pub image: PathBuf,
    pub track: CueTrack,
    pub end_cd: Option<u64>,
    pub disc_id: String,
}
pub fn decode_text(bytes: &[u8]) -> Result<String> {
    ensure!(bytes.len() <= 4_000_000, "CUE exceeds 4 MB");
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok(s.trim_start_matches('﻿').to_owned());
    }
    // A legacy file carries no encoding marker. Prefer well-formed Japanese
    // only when it contains kana/kanji; otherwise use the Cyrillic fallback.
    let (japanese, _, invalid) = SHIFT_JIS.decode(bytes);
    if !invalid
        && japanese
            .chars()
            .any(|c| ('぀'..='ヿ').contains(&c) || ('一'..='鿿').contains(&c))
    {
        return Ok(japanese.into_owned());
    }
    let (cyrillic, _, invalid) = WINDOWS_1251.decode(bytes);
    ensure!(!invalid, "Cannot decode CUE as UTF-8, Shift-JIS or CP1251");
    Ok(cyrillic.into_owned())
}
fn words(line: &str) -> Result<Vec<String>> {
    let mut result = vec![];
    let mut current = String::new();
    let mut quoted = false;
    for c in line.chars() {
        if c == '"' {
            quoted = !quoted;
        } else if c.is_whitespace() && !quoted {
            if !current.is_empty() {
                result.push(std::mem::take(&mut current));
            }
        } else {
            current.push(c);
        }
    }
    ensure!(!quoted, "Unclosed CUE quote");
    if !current.is_empty() {
        result.push(current);
    }
    Ok(result)
}
fn time(s: &str) -> Result<u64> {
    let p = s
        .split(':')
        .map(str::parse::<u64>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    ensure!(
        p.len() == 3 && p[1] < 60 && p[2] < 75 && p[0] < 1_000_000,
        "Invalid CUE timestamp"
    );
    Ok((p[0] * 60 + p[1]) * 75 + p[2])
}
pub fn parse(bytes: &[u8]) -> Result<CueSheet> {
    let text = decode_text(bytes)?;
    let mut sheet = CueSheet::default();
    let mut file = String::new();
    let mut indexed = vec![];
    for (line_no, line) in text.lines().enumerate() {
        let p = words(line).with_context(|| format!("CUE line {}", line_no + 1))?;
        let Some(command) = p.first() else { continue };
        let value = |i: usize| p.get(i).map(String::as_str).context("Missing CUE value");
        match command.to_ascii_uppercase().as_str() {
            "FILE" => {
                file = value(1)?.replace('\\', "/");
                let path = Path::new(&file);
                ensure!(
                    !path.is_absolute()
                        && !path
                            .components()
                            .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)))
                        && !file.contains(':')
                        && !file.is_empty(),
                    "CUE FILE must stay inside its folder"
                );
            }
            "TRACK" => {
                ensure!(
                    value(2)?.eq_ignore_ascii_case("AUDIO"),
                    "Only AUDIO CUE tracks are supported"
                );
                ensure!(!file.is_empty(), "TRACK before FILE");
                let number = value(1)?.parse::<u32>()?;
                ensure!(
                    (1..=99).contains(&number)
                        && sheet.tracks.last().is_none_or(|t| t.number < number),
                    "CUE track numbers must increase"
                );
                sheet.tracks.push(CueTrack {
                    number,
                    file: file.clone(),
                    ..Default::default()
                });
                indexed.push(false);
            }
            "TITLE" | "PERFORMER" => {
                let v = value(1)?.to_owned();
                let title = command.eq_ignore_ascii_case("TITLE");
                if let Some(t) = sheet.tracks.last_mut() {
                    if title { t.title = v } else { t.performer = v }
                } else if title {
                    sheet.title = v
                } else {
                    sheet.performer = v
                }
            }
            "INDEX" => {
                let t = sheet.tracks.last_mut().context("INDEX before TRACK")?;
                let position = time(value(2)?)?;
                match value(1)? {
                    "00" => {
                        ensure!(t.index00.is_none(), "Duplicate INDEX 00");
                        t.index00 = Some(position);
                    }
                    "01" => {
                        ensure!(!*indexed.last().unwrap(), "Duplicate INDEX 01");
                        t.index01 = position;
                        *indexed.last_mut().unwrap() = true;
                    }
                    _ => {}
                }
            }
            "PREGAP" | "POSTGAP" => {
                let t = sheet.tracks.last_mut().context("Gap before TRACK")?;
                if command.eq_ignore_ascii_case("PREGAP") {
                    t.pregap = time(value(1)?)?
                } else {
                    t.postgap = time(value(1)?)?
                }
            }
            "REM" => {
                if let Some(key) = p.get(1) {
                    let v = p.get(2..).unwrap_or_default().join(" ");
                    match key.to_ascii_uppercase().as_str() {
                        "GENRE" => sheet.genre = v,
                        "DATE" => sheet.date = v,
                        "DISCID" => sheet.disc_id = v,
                        _ => {}
                    }
                }
            }
            "CATALOG" | "ISRC" | "FLAGS" | "CDTEXTFILE" | "SONGWRITER" => {}
            _ => bail!("Unknown CUE command on line {}: {command}", line_no + 1),
        }
    }
    ensure!(
        !sheet.tracks.is_empty() && indexed.iter().all(|x| *x),
        "Every CUE track needs INDEX 01"
    );
    for (i, t) in sheet.tracks.iter().enumerate() {
        ensure!(
            t.index00.is_none_or(|v| v <= t.index01),
            "INDEX 00 follows INDEX 01"
        );
        if let Some(next) = sheet.tracks.get(i + 1).filter(|n| n.file == t.file) {
            ensure!(
                next.index01 > t.index01 && next.index00.is_none_or(|v| v >= t.index01),
                "CUE positions must increase within FILE"
            );
        }
    }
    Ok(sheet)
}
pub fn is_cue(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cue"))
}
pub(crate) fn index_sheet(
    tx: &rusqlite::Transaction<'_>,
    cache: &Path,
    path: &Path,
    report: &mut crate::ScanReport,
) -> Result<(Vec<String>, Vec<PathBuf>)> {
    let sheet = parse(&std::fs::read(path)?)?;
    let root = path
        .parent()
        .context("CUE folder missing")?
        .canonicalize()?;
    let mut virtual_paths = vec![];
    let mut images = vec![];
    let mut prepared = vec![];
    for (i, entry) in sheet.tracks.iter().enumerate() {
        let image = root.join(&entry.file).canonicalize()?;
        ensure!(
            image.starts_with(&root),
            "CUE image symlink leaves its folder"
        );
        let mut track = crate::read_track(&image, cache)?;
        let end_cd = sheet
            .tracks
            .get(i + 1)
            .filter(|n| n.file == entry.file)
            .map(|n| n.index01);
        let start = entry.index01 as f64 / 75.;
        let end = end_cd.map_or(track.duration, |p| p as f64 / 75.);
        ensure!(
            start < end && end <= track.duration + 0.03,
            "CUE track lies outside the image"
        );
        track.path = format!("{}#track={:02}", path.display(), entry.number);
        if !entry.title.is_empty() {
            track.title = entry.title.clone();
        }
        if !sheet.title.is_empty() {
            track.album = sheet.title.clone();
        }
        if !sheet.performer.is_empty() {
            track.album_artist = sheet.performer.clone();
        }
        let performer = if entry.performer.is_empty() {
            &sheet.performer
        } else {
            &entry.performer
        };
        if !performer.is_empty() {
            track.artist = performer.clone();
        }
        if !sheet.genre.is_empty() {
            track.genre = sheet.genre.clone();
        }
        if let Some(year) = sheet.date.get(..4).and_then(|s| s.parse().ok()) {
            track.year = Some(year);
        }
        track.track_number = entry.number;
        track.duration = end - start + (entry.pregap + entry.postgap) as f64 / 75.;
        track.cue = Some(CueSource {
            sheet: path.to_owned(),
            image: image.clone(),
            track: entry.clone(),
            end_cd,
            disc_id: sheet.disc_id.clone(),
        });
        virtual_paths.push(track.path.clone());
        images.push(image);
        prepared.push(track);
    }
    // Parse and validate the whole sheet before changing its index.
    for track in prepared {
        let search = format!(
            "{} {} {} {} {}",
            track.title, track.artist, track.album, track.album_artist, track.genre
        )
        .to_lowercase();
        tx.execute("INSERT INTO tracks(path,modified,size,metadata,search_text) VALUES(?1,0,0,?2,?3) ON CONFLICT(path) DO UPDATE SET metadata=excluded.metadata,search_text=excluded.search_text",rusqlite::params![track.path,serde_json::to_string(&track)?,search])?;
        tx.execute(
            "INSERT OR IGNORE INTO track_stats(track_id) SELECT id FROM tracks WHERE path=?1",
            [&track.path],
        )?;
        report.indexed += 1;
    }
    Ok((virtual_paths, images))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metadata_gaps_multi_file_and_strict_positions() {
        let s = parse(b"REM GENRE Ambient\nREM DATE 2026\nREM DISCID abc\nTITLE \"Album\"\nPERFORMER \"Artist\"\nFILE \"image one.flac\" WAVE\nTRACK 01 AUDIO\nTITLE \"First\"\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 00 00:01:00\nINDEX 01 00:02:01\nPREGAP 00:00:10\nPOSTGAP 00:00:20\nFILE \"second.wav\" WAVE\nTRACK 03 AUDIO\nINDEX 01 00:00:00").unwrap();
        assert_eq!(s.tracks[1].index01, 151);
        assert_eq!(s.tracks[1].index00, Some(75));
        assert_eq!((s.tracks[1].pregap, s.tracks[1].postgap), (10, 20));
        assert_eq!(
            (s.genre.as_str(), s.date.as_str(), s.disc_id.as_str()),
            ("Ambient", "2026", "abc")
        );
        for text in [
            "FILE ../x.wav WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00",
            "FILE x.wav WAVE\nTRACK 01 AUDIO",
            "FILE x.wav WAVE\nTRACK 01 AUDIO\nINDEX 01 00:60:00",
        ] {
            assert!(parse(text.as_bytes()).is_err());
        }
    }
    #[test]
    fn legacy_encodings() {
        let source = "TITLE \"Привет\"\nFILE x.wav WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00";
        assert_eq!(
            parse(&WINDOWS_1251.encode(source).0).unwrap().title,
            "Привет"
        );
        let source = source.replace("Привет", "こんにちは");
        assert_eq!(
            parse(&SHIFT_JIS.encode(&source).0).unwrap().title,
            "こんにちは"
        );
        assert_eq!(parse(source.as_bytes()).unwrap().title, "こんにちは");
    }
}
