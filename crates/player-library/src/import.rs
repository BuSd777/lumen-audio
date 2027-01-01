//! User-selected, read-only imports. Never executes commands, fetches URLs, or
//! interprets the incomplete proprietary MBL layout.
use anyhow::{Result, bail, ensure};
use player_audio::dsp::DspSettings;
use quick_xml::{Reader, events::Event};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

pub fn import_eq(path: &Path) -> Result<DspSettings> {
    ensure!(
        fs::metadata(path)?.len() <= 2_000_000,
        "Settings file too large"
    );
    let text = fs::read_to_string(path)?;
    if text.trim_start().starts_with('<') {
        parse_xml(&text)
    } else {
        parse_sde(&text)
    }
}
pub fn parse_sde(text: &str) -> Result<DspSettings> {
    let mut map = HashMap::new();
    let mut section = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.eq_ignore_ascii_case("[Equalizer]");
            continue;
        }
        if section && let Some((key, value)) = line.split_once('=') {
            map.insert(key.to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let bands = map.get("bands").and_then(|v| v.parse().ok()).unwrap_or(10);
    ensure!(matches!(bands, 10 | 15), "Only 10/15 bands supported");
    let get = |key: &str| -> Option<f32> {
        map.get(key)
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
    };
    let pair = |left: &str, right: &str| {
        let l = get(left).or_else(|| get(right)).unwrap_or(0.);
        let r = get(right).unwrap_or(l);
        (l + r) * 0.5
    };
    let gains = (1..=bands)
        .map(|i| pair(&format!("left{i}"), &format!("right{i}")))
        .collect();
    let s = DspSettings {
        bands,
        gains,
        preamp_db: pair("leftpreamp", "rightpreamp"),
        ..Default::default()
    };
    s.validate()?;
    Ok(s)
}
pub fn parse_xml(text: &str) -> Result<DspSettings> {
    ensure!(
        !text.contains("<!DOCTYPE") && !text.contains("<!ENTITY"),
        "XML entities/DTD not accepted"
    );
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<String> = vec![];
    let mut gains = vec![];
    let mut preamp = 0.;
    loop {
        match reader.read_event()? {
            Event::Start(e) => stack.push(String::from_utf8_lossy(e.name().as_ref()).into_owned()),
            Event::End(_) => {
                stack.pop();
            }
            Event::Text(e) => {
                let value = e.decode()?;
                let path = stack.join(".");
                if path.contains("PlayerManualEqualiser") {
                    if stack
                        .last()
                        .is_some_and(|s| s == "float" || s == "GainDb.float")
                    {
                        gains.push(value.parse::<f32>()?);
                    }
                    if stack.last().is_some_and(|s| s == "PreAmpLevel") {
                        preamp = value.parse::<f32>()?;
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    ensure!(
        matches!(gains.len(), 10 | 15),
        "No recognized 10/15-band manual EQ in this XML; export an .sde preset"
    );
    let s = DspSettings {
        bands: gains.len(),
        gains,
        preamp_db: preamp,
        ..Default::default()
    };
    s.validate()?;
    Ok(s)
}
pub fn playlist_paths(path: &Path) -> Result<Vec<PathBuf>> {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    ensure!(
        matches!(ext.as_str(), "m3u" | "m3u8" | "pls"),
        "Export MusicBee playlists as M3U/M3U8/PLS. MBL is not imported."
    );
    ensure!(
        fs::metadata(path)?.len() <= 32_000_000,
        "Playlist too large"
    );
    let text = fs::read_to_string(path)?;
    let mut paths = vec![];
    let parent = path.parent().unwrap_or(Path::new("."));
    let mut lines: Vec<(usize, String)> = vec![];
    for (n, line) in text.trim_start_matches('﻿').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        if ext == "pls" {
            if let Some((key, value)) = line.split_once('=')
                && key.to_lowercase().starts_with("file")
            {
                lines.push((key[4..].parse().unwrap_or(n), value.to_owned()));
            }
        } else {
            lines.push((n, line.to_owned()));
        }
    }
    lines.sort_by_key(|(n, _)| *n);
    for (_, line) in lines {
        if line.contains("://") {
            bail!("Only local playlist paths are accepted: {line}");
        }
        let p = PathBuf::from(line);
        let p = if p.is_absolute() { p } else { parent.join(p) };
        if p.is_file() && crate::is_audio(&p) {
            paths.push(p.canonicalize()?);
        }
    }
    Ok(paths)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sde_import_and_bounds() {
        let s = parse_sde("[Equalizer]\nBands=10\nLeft1=4\nRight1=2\nLeftPreamp=-3").unwrap();
        assert_eq!(s.gains[0], 3.);
        assert_eq!(s.preamp_db, -3.);
        assert!(parse_sde("[Equalizer]\nBands=99").is_err());
        assert!(parse_sde("[Equalizer]\nLeft1=90").is_err());
    }
    #[test]
    fn xml_entities_rejected() {
        assert!(parse_xml("<!DOCTYPE x><ApplicationSettings/>").is_err());
    }
}
