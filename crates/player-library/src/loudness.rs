//! Preview first; source fingerprints prevent stale plans and unsafe undo.
use crate::Track;
use anyhow::{Context, Result, ensure};
use player_audio::loudness::{LoudnessResult, Measurement};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    hash::Hasher,
    io::Read,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stamp {
    size: u64,
    modified: u128,
    hash: u64,
}
pub fn stamp(path: &Path) -> Result<Stamp> {
    let metadata = path.metadata()?;
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    let mut f = fs::File::open(path)?;
    let mut buffer = [0_u8; 65536];
    loop {
        let n = f.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.write(&buffer[..n]);
    }
    Ok(Stamp {
        size: metadata.len(),
        modified: metadata
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos(),
        hash: hash.finish(),
    })
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviewItem {
    pub id: i64,
    pub title: String,
    pub path: PathBuf,
    pub album: String,
    pub before: player_audio::dsp::ReplayGain,
    pub analysis: LoudnessResult,
    pub writable: bool,
    pub stamp: Stamp,
}
pub fn scan(
    tracks: &[Track],
    cancel: &AtomicBool,
    mut progress: impl FnMut(usize, usize),
) -> Result<Vec<PreviewItem>> {
    let mut groups = BTreeMap::<String, Vec<(usize, Measurement)>>::new();
    let mut items = vec![];
    for (n, t) in tracks.iter().enumerate() {
        let source = t.queued();
        let before = stamp(&source.path)?;
        let m = player_audio::loudness::analyze(&source.path, source.region, cancel)?;
        ensure!(
            before == stamp(&source.path)?,
            "Source changed during loudness scan"
        );
        items.push(PreviewItem {
            id: t.id,
            title: t.title.clone(),
            path: source.path,
            album: t.album.clone(),
            before: t.replay_gain,
            analysis: m.result.clone(),
            writable: t.cue.is_none(),
            stamp: before,
        });
        groups
            .entry(format!(
                "{}\0{}",
                t.album_artist.to_lowercase(),
                t.album.to_lowercase()
            ))
            .or_default()
            .push((n, m));
        progress(n + 1, tracks.len());
    }
    for group in groups.into_values() {
        let (indices, mut measurements): (Vec<_>, Vec<_>) = group.into_iter().unzip();
        player_audio::loudness::album(&mut measurements)?;
        for (i, m) in indices.into_iter().zip(measurements) {
            items[i].analysis = m.result;
        }
    }
    Ok(items)
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoEntry {
    pub path: PathBuf,
    pub backup: PathBuf,
    after: Stamp,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WriteReport {
    pub written: Vec<UndoEntry>,
    pub errors: Vec<String>,
}
pub fn apply(items: &[PreviewItem], overwrite: bool) -> WriteReport {
    let mut report = WriteReport::default();
    for item in items {
        let result = (|| -> Result<UndoEntry> {
            ensure!(
                item.writable,
                "Virtual CUE gain can be exported to split files; shared image tags are not overwritten per-track"
            );
            ensure!(
                stamp(&item.path)? == item.stamp,
                "Source changed after preview; scan again"
            );
            let backup = crate::tags::write_replaygain(&item.path, item.analysis.gain, overwrite)?;
            Ok(UndoEntry {
                path: item.path.clone(),
                backup,
                after: stamp(&item.path)?,
            })
        })();
        match result {
            Ok(v) => report.written.push(v),
            Err(e) => report.errors.push(format!("{}: {e:#}", item.title)),
        }
    }
    report
}
pub fn undo(entries: &[UndoEntry]) -> WriteReport {
    let mut report = WriteReport::default();
    for entry in entries {
        let result = (|| -> Result<UndoEntry> {
            ensure!(
                stamp(&entry.path)? == entry.after,
                "File changed after tag write; undo refused"
            );
            ensure!(entry.backup.is_file(), "Original backup is missing");
            let edited = entry.backup.with_extension("edited.bak");
            ensure!(!edited.exists(), "Undo backup collision");
            fs::rename(&entry.path, &edited)?;
            if let Err(e) = fs::rename(&entry.backup, &entry.path) {
                fs::rename(&edited, &entry.path)
                    .context("Restore tagged file after undo failure")?;
                return Err(e.into());
            }
            Ok(UndoEntry {
                path: entry.path.clone(),
                backup: edited,
                after: stamp(&entry.path)?,
            })
        })();
        match result {
            Ok(v) => report.written.push(v),
            Err(e) => report
                .errors
                .push(format!("{}: {e:#}", entry.path.display())),
        }
    }
    report
}
