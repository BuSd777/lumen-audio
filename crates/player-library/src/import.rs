//! User-selected, read-only imports. Never executes commands, fetches URLs, or
//! interprets the incomplete proprietary MBL layout.
use anyhow::{Result, bail, ensure};
use player_audio::dsp::{DspSettings, FilterKind};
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
    if path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
    {
        let s: DspSettings = serde_json::from_str(&text)?;
        s.validate()?;
        Ok(s)
    } else if text.contains("Filter ") || text.contains("Preamp:") {
        parse_autoeq(&text)
    } else if text.trim_start().starts_with('<') {
        parse_xml(&text)
    } else {
        parse_sde(&text)
    }
}
/// AutoEQ / Equalizer APO parametric peaking/shelf filters; unsupported shapes are
/// rejected instead of silently approximating a measured response.
pub fn parse_autoeq(text: &str) -> Result<DspSettings> {
    let mut gains = vec![];
    let mut frequencies = vec![];
    let mut q = vec![];
    let mut filter_types = vec![];
    let mut preamp = 0.;
    for line in text.lines().map(str::trim) {
        if let Some(value) = line.strip_prefix("Preamp:") {
            preamp = value
                .split_whitespace()
                .next()
                .ok_or_else(|| anyhow::anyhow!("Missing preamp"))?
                .parse()?;
        } else if line.starts_with("Filter ") {
            let parts: Vec<_> = line.split_whitespace().collect();
            if parts.get(2) == Some(&"OFF") {
                continue;
            }
            ensure!(parts.get(2) == Some(&"ON"), "Malformed AutoEQ filter");
            filter_types.push(match parts.get(3).copied() {
                Some("PK") => FilterKind::Peak,
                Some("LSC" | "LSQ") => FilterKind::LowShelf,
                Some("HSC" | "HSQ") => FilterKind::HighShelf,
                Some("LP" | "LPQ") => FilterKind::LowPass,
                Some("HP" | "HPQ") => FilterKind::HighPass,
                _ => bail!(
                    "Only PK, LSC/LSQ, HSC/HSQ, LP/LPQ and HP/HPQ filters with Q are supported"
                ),
            });
            let number = |key: &str| -> Result<f32> {
                Ok(parts
                    .get(
                        parts
                            .iter()
                            .position(|p| *p == key)
                            .ok_or_else(|| anyhow::anyhow!("Missing {key}"))?
                            + 1,
                    )
                    .ok_or_else(|| anyhow::anyhow!("Missing {key} value"))?
                    .parse()?)
            };
            frequencies.push(number("Fc")?);
            let pass = matches!(
                filter_types.last(),
                Some(FilterKind::LowPass | FilterKind::HighPass)
            );
            ensure!(
                !pass || !parts.contains(&"Gain") || number("Gain")? == 0.,
                "Pass filters cannot have a nonzero gain"
            );
            gains.push(if pass { 0. } else { number("Gain")? });
            q.push(number("Q")?);
        }
    }
    ensure!(
        !gains.is_empty() && gains.len() <= 30,
        "Preset requires 1–30 parametric filters"
    );
    let mut parametric = vec![];
    if gains.len() > 15 {
        for i in 15..gains.len() {
            parametric.push(player_audio::dsp::ParametricBand {
                kind: filter_types[i],
                frequency: frequencies[i],
                gain: gains[i],
                q: q[i],
                enabled: true,
            });
        }
        gains.truncate(15);
        frequencies.truncate(15);
        q.truncate(15);
        filter_types.truncate(15);
    }
    let bands = if gains.len() <= 10 { 10 } else { 15 };
    gains.resize(bands, 0.);
    frequencies.resize(bands, 1000.);
    q.resize(bands, 1.);
    filter_types.resize(bands, FilterKind::Peak);
    let s = DspSettings {
        bands,
        gains,
        frequencies,
        q,
        preamp_db: preamp,
        parametric,
        filter_types,
        ..Default::default()
    };
    s.validate()?;
    Ok(s)
}

/// Export the exact enabled filter bank, without silently flattening pass filters.
pub fn export_autoeq(settings: &DspSettings) -> Result<String> {
    settings.validate()?;
    ensure!(
        settings.enabled || settings.parametric.iter().any(|p| p.enabled),
        "Enable an EQ bank before exporting"
    );
    let mut text = format!(
        "# Lumen: graphic Q exported at 48000 Hz\nPreamp: {:.6} dB\n",
        settings.preamp_db
    );
    let mut filters = vec![];
    if settings.enabled {
        for i in 0..settings.bands {
            filters.push(player_audio::dsp::ParametricBand {
                kind: settings.filter_types.get(i).copied().unwrap_or_default(),
                frequency: settings.centers()[i],
                gain: settings.gains[i],
                q: settings.q.get(i).copied().unwrap_or(0.),
                enabled: true,
            });
        }
    }
    filters.extend(settings.parametric.iter().copied().filter(|p| p.enabled));
    for (i, p) in filters.iter().enumerate() {
        let code = match p.kind {
            FilterKind::Peak => "PK",
            FilterKind::LowShelf => "LSQ",
            FilterKind::HighShelf => "HSQ",
            FilterKind::LowPass => "LPQ",
            FilterKind::HighPass => "HPQ",
        };
        let gain = if matches!(p.kind, FilterKind::LowPass | FilterKind::HighPass) {
            String::new()
        } else {
            format!(" Gain {:.6} dB", p.gain)
        };
        let q = if p.q > 0. {
            p.q
        } else if p.kind == FilterKind::Peak {
            player_audio::dsp::graphic_q(48000., p.frequency, settings.bands)
        } else {
            std::f32::consts::FRAC_1_SQRT_2
        };
        text.push_str(&format!(
            "Filter {}: ON {} Fc {:.6} Hz{} Q {:.6}\n",
            i + 1,
            code,
            p.frequency,
            gain,
            q
        ));
    }
    Ok(text)
}

pub fn export_playlist(path: &Path, tracks: &[crate::Track]) -> Result<()> {
    use std::io::Write;
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    ensure!(
        matches!(ext.as_str(), "m3u" | "m3u8" | "pls"),
        "Choose .m3u, .m3u8 or .pls"
    );
    let mut text = if ext == "pls" {
        format!("[playlist]\nNumberOfEntries={}\n", tracks.len())
    } else {
        "#EXTM3U\n".into()
    };
    for (n, t) in tracks.iter().enumerate() {
        ensure!(
            !t.path.contains(['\r', '\n']) && !t.path.trim_start().starts_with('#'),
            "Path cannot be represented in a playlist"
        );
        let title = format!("{} - {}", t.artist, t.title).replace(['\r', '\n'], " ");
        if ext == "pls" {
            text.push_str(&format!(
                "File{}={}\nTitle{}={}\nLength{}={}\n",
                n + 1,
                t.path,
                n + 1,
                title,
                n + 1,
                t.duration.round() as u64
            ));
        } else {
            text.push_str(&format!(
                "#EXTINF:{},{}\n{}\n",
                t.duration.round() as u64,
                title,
                t.path
            ));
        }
    }
    if ext == "pls" {
        text.push_str("Version=2\n");
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    Ok(())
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
                && let Ok(position) = key[4..].parse::<usize>()
                && position > 0
            {
                lines.push((position, value.to_owned()));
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
        #[cfg(not(target_os = "windows"))]
        ensure!(
            !(line.as_bytes().get(1) == Some(&b':') || line.starts_with("\\\\")),
            "Windows paths need to be relocated on this platform"
        );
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
