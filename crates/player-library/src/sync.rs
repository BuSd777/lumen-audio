//! Folder/playlist sync for mounted storage, with ownership and content checks.
//! Never deletes files. Existing, unowned or externally modified files conflict.
use crate::{Track, organize::no_link_ancestors, storage, tags::template_path};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub source: Option<PathBuf>,
    pub relative: PathBuf,
    pub bytes: u64,
    pub sha256: String,
    pub previous_hash: Option<String>,
    pub action: String,
    #[serde(skip)]
    content: Vec<u8>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncPlan {
    pub id: String,
    pub root: PathBuf,
    pub profile: String,
    pub name: String,
    pub items: Vec<Item>,
    pub total_bytes: u64,
    pub conflicts: usize,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Manifest {
    files: BTreeMap<PathBuf, String>,
}
#[derive(Serialize)]
pub struct SyncReport {
    pub copied: usize,
    pub unchanged: usize,
    pub bytes: u64,
}
fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    storage::hex(&Sha256::digest(bytes))
}
fn safe_destination(root: &Path, relative: &Path) -> Result<PathBuf> {
    ensure!(
        relative
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_))),
        "Invalid device destination"
    );
    let to = root.join(relative);
    no_link_ancestors(&to)?;
    let ancestor = to
        .ancestors()
        .find(|p| p.exists())
        .context("Device folder missing")?;
    ensure!(
        ancestor.canonicalize()?.starts_with(root),
        "Destination escaped selected device"
    );
    Ok(to)
}
pub fn preview(tracks: &[Track], root: &Path, name: &str, profile: &str) -> Result<SyncPlan> {
    ensure!(
        matches!(profile, "pixel7a" | "poco_f1" | "folder"),
        "Unknown device profile"
    );
    ensure!(
        !tracks.is_empty() && tracks.len() <= 10000,
        "Choose 1–10000 tracks"
    );
    ensure!(
        !name.trim().is_empty()
            && name.len() <= 100
            && !name.contains(['/', '\\', ':', '\r', '\n'])
            && name.chars().all(|c| !c.is_control()),
        "Choose a simple playlist name (1–100 characters)"
    );
    let root = root.canonicalize()?;
    ensure!(root.is_dir(), "Choose a mounted device folder");
    let manifest_path = root.join("Lumen Sync/.lumen-manifest.json");
    no_link_ancestors(&manifest_path)?;
    let manifest: Manifest = storage::load(&manifest_path)?;
    let mut plan = SyncPlan {
        id: storage::nonce()?,
        root,
        name: name.into(),
        profile: profile.into(),
        items: vec![],
        total_bytes: 0,
        conflicts: 0,
    };
    let mut playlist = String::from("#EXTM3U\n");
    let mut seen = HashSet::new();
    for t in tracks {
        ensure!(
            t.cue.is_none() && t.id > 0,
            "Export CUE tracks through the converter first; radio and podcasts are not device-sync sources"
        );
        let relative = PathBuf::from("Music").join(template_path(
            "{album_artist}/{album}/{track} - {title}",
            t,
        )?);
        let portable = relative.to_string_lossy().replace('\\', "/");
        ensure!(!portable.contains(['\r', '\n']), "Newline in device path");
        playlist.push_str(&format!(
            "#EXTINF:{},{} - {}\n{}\n",
            t.duration as u64,
            t.artist.replace(['\r', '\n'], " "),
            t.title.replace(['\r', '\n'], " "),
            portable
        ));
        if !seen.insert(relative.clone()) {
            let existing = plan
                .items
                .iter()
                .find(|i| i.relative == relative)
                .context("Duplicate destination")?;
            ensure!(
                Some(Path::new(&t.path)) == existing.source.as_deref(),
                "Two different tracks produce the same device filename"
            );
            continue;
        }
        let source = PathBuf::from(&t.path);
        let sha256 = storage::hash(&source)?;
        let bytes = source.metadata()?.len();
        plan.items.push(Item {
            source: Some(source),
            relative,
            bytes,
            sha256,
            previous_hash: None,
            action: String::new(),
            content: vec![],
        });
    }
    // Playlist sits beside Music and contains only relative slash paths.
    let relative = PathBuf::from(template_playlist_name(name)?);
    plan.items.push(Item {
        source: None,
        relative,
        bytes: playlist.len() as u64,
        sha256: digest(playlist.as_bytes()),
        previous_hash: None,
        action: String::new(),
        content: playlist.into_bytes(),
    });
    for item in &mut plan.items {
        let to = safe_destination(&plan.root.join("Lumen Sync"), &item.relative);
        // The export root may not exist until Apply; validate against the selected mount.
        let to = match to {
            Ok(to) => to,
            Err(_) if !plan.root.join("Lumen Sync").exists() => safe_destination(
                &plan.root,
                &PathBuf::from("Lumen Sync").join(&item.relative),
            )?,
            Err(e) => return Err(e),
        };
        let actual = if to.exists() {
            Some(storage::hash(&to)?)
        } else {
            None
        };
        item.previous_hash = actual.clone();
        item.action = if actual.as_ref() == Some(&item.sha256) {
            "unchanged"
        } else if actual.is_none() {
            "copy"
        } else if manifest.files.get(&item.relative) == actual.as_ref() {
            "update"
        } else {
            plan.conflicts += 1;
            "conflict"
        }
        .into();
        if matches!(item.action.as_str(), "copy" | "update") {
            plan.total_bytes += item.bytes;
        }
    }
    Ok(plan)
}
fn template_playlist_name(name: &str) -> Result<String> {
    let trimmed = name.trim().trim_end_matches(['.', ' ']);
    ensure!(
        !trimmed.is_empty() && trimmed != ".." && !trimmed.contains(['<', '>', '"', '|', '?', '*']),
        "Invalid playlist filename"
    );
    Ok(format!("{trimmed}.m3u8"))
}
pub fn apply(plan: &SyncPlan) -> Result<SyncReport> {
    ensure!(
        plan.conflicts == 0,
        "Resolve device conflicts and repeat dry-run"
    );
    ensure!(
        plan.root.canonicalize()? == plan.root && plan.root.is_dir(),
        "Device changed or disconnected"
    );
    let export = plan.root.join("Lumen Sync");
    // Preflight all sources, destinations and available mounted location before writing.
    for item in &plan.items {
        let to = safe_destination(
            &plan.root,
            &PathBuf::from("Lumen Sync").join(&item.relative),
        )?;
        let actual = if to.exists() {
            Some(storage::hash(&to)?)
        } else {
            None
        };
        ensure!(
            actual == item.previous_hash,
            "Device contents changed after preview; repeat dry-run"
        );
        if let Some(source) = &item.source {
            ensure!(
                storage::hash(source)? == item.sha256,
                "Source changed after preview"
            );
        }
    }
    fs::create_dir_all(&export)?;
    let mut manifest: Manifest = storage::load(&export.join(".lumen-manifest.json"))?;
    let mut report = SyncReport {
        copied: 0,
        unchanged: 0,
        bytes: 0,
    };
    for item in &plan.items {
        if item.action == "unchanged" {
            report.unchanged += 1;
            continue;
        }
        let to = safe_destination(
            &plan.root,
            &PathBuf::from("Lumen Sync").join(&item.relative),
        )?;
        fs::create_dir_all(to.parent().context("Missing target parent")?)?;
        no_link_ancestors(&to)?;
        let stage = to.with_file_name(format!(".sync-{}.tmp", storage::nonce()?));
        let result = (|| -> Result<()> {
            let mut out = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&stage)?;
            if let Some(source) = &item.source {
                std::io::copy(&mut fs::File::open(source)?, &mut out)?;
            } else {
                out.write_all(&item.content)?;
            }
            out.sync_all()?;
            drop(out);
            ensure!(
                storage::hash(&stage)? == item.sha256,
                "Copy verification failed"
            );
            let actual = if to.exists() {
                Some(storage::hash(&to)?)
            } else {
                None
            };
            ensure!(
                actual == item.previous_hash,
                "Destination changed during sync"
            );
            if item.action == "copy" {
                // create_new works on FAT/exFAT too; never replace a racing file.
                let mut new = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&to)?;
                let copy_result = std::io::copy(&mut fs::File::open(&stage)?, &mut new)
                    .and_then(|_| new.sync_all());
                if let Err(e) = copy_result {
                    drop(new);
                    let _ = fs::remove_file(&to);
                    return Err(e.into());
                }
                drop(new);
                fs::remove_file(&stage)?;
            } else {
                fs::rename(&stage, &to)?;
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&stage);
        }
        result?;
        manifest
            .files
            .insert(item.relative.clone(), item.sha256.clone());
        storage::save(&export.join(".lumen-manifest.json"), &manifest)?;
        report.copied += 1;
        report.bytes += item.bytes;
    }
    Ok(report)
}
