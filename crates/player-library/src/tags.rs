//! Explicit tag writes use a sibling staging copy and keep an original backup.
use crate::{Library, Track};
use anyhow::{Context, Result, bail, ensure};
use lofty::{
    config::WriteOptions,
    file::TaggedFileExt,
    picture::{Picture, PictureType},
    prelude::{Accessor, TagExt},
    tag::{ItemKey, Tag},
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TagPatch {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<u32>,
    pub track_number: Option<u32>,
    pub disc: Option<u32>,
    pub lyrics: Option<String>,
    pub cover: Option<PathBuf>,
    pub remove_cover: bool,
}
#[derive(Debug, Default, Serialize)]
pub struct EditReport {
    pub written: Vec<String>,
    pub backups: Vec<String>,
    pub errors: Vec<String>,
}
pub fn write_tags(path: &Path, patch: &TagPatch) -> Result<PathBuf> {
    ensure!(
        !patch.remove_cover || patch.cover.is_none(),
        "Choose replacement or removal of artwork"
    );
    let original = lofty::read_from_path(path)?;
    let primary = original.primary_tag_type();
    let mut tag = original
        .primary_tag()
        .or_else(|| original.first_tag())
        .cloned()
        .unwrap_or_else(|| Tag::new(primary));
    ensure!(
        original
            .file_type()
            .tag_support(tag.tag_type())
            .is_writable(),
        "Tag type is not writable for this file"
    );
    if let Some(v) = &patch.title {
        tag.set_title(v.clone());
    }
    if let Some(v) = &patch.artist {
        tag.set_artist(v.clone());
    }
    if let Some(v) = &patch.album {
        tag.set_album(v.clone());
    }
    if let Some(v) = &patch.album_artist {
        tag.insert_text(ItemKey::AlbumArtist, v.clone());
    }
    if let Some(v) = &patch.genre {
        tag.set_genre(v.clone());
    }
    if let Some(v) = patch.year {
        tag.insert_text(ItemKey::RecordingDate, v.to_string());
    }
    if let Some(v) = patch.track_number {
        tag.set_track(v);
    }
    if let Some(v) = patch.disc {
        tag.set_disk(v);
    }
    if let Some(v) = &patch.lyrics {
        tag.insert_text(
            if tag.tag_type() == lofty::tag::TagType::Id3v2 {
                ItemKey::UnsyncLyrics
            } else {
                ItemKey::Lyrics
            },
            v.clone(),
        );
    }
    if patch.remove_cover || patch.cover.is_some() {
        while !tag.pictures().is_empty() {
            tag.remove_picture(0);
        }
    }
    if let Some(p) = &patch.cover {
        ensure!(p.metadata()?.len() <= 20_000_000, "Artwork too large");
        let bytes = fs::read(p)?;
        let mut validation =
            image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(128 * 1024 * 1024);
        validation.limits(limits);
        validation.decode()?;
        let mut picture = Picture::from_reader(&mut std::io::Cursor::new(bytes))?;
        picture.set_pic_type(PictureType::CoverFront);
        tag.push_picture(picture);
    }
    write_tag_transaction(path, &tag)
}

pub fn write_replaygain(
    path: &Path,
    gain: player_audio::dsp::ReplayGain,
    overwrite: bool,
) -> Result<PathBuf> {
    let file = lofty::read_from_path(path)?;
    let mut tag = file
        .primary_tag()
        .or_else(|| file.first_tag())
        .cloned()
        .unwrap_or_else(|| Tag::new(file.primary_tag_type()));
    ensure!(
        file.file_type().tag_support(tag.tag_type()).is_writable(),
        "ReplayGain tags unsupported in this format"
    );
    let values = [
        (ItemKey::ReplayGainTrackGain, gain.track_db, true),
        (ItemKey::ReplayGainTrackPeak, gain.track_peak, false),
        (ItemKey::ReplayGainAlbumGain, gain.album_db, true),
        (ItemKey::ReplayGainAlbumPeak, gain.album_peak, false),
    ];
    ensure!(
        overwrite || values.iter().all(|(k, _, _)| tag.get_string(*k).is_none()),
        "Existing ReplayGain tags: allow overwrite explicitly"
    );
    for (key, value, db) in values {
        tag.remove_key(key);
        if let Some(v) = value {
            ensure!(v.is_finite(), "Invalid ReplayGain value");
            tag.insert_text(
                key,
                if db {
                    format!("{v:+.2} dB")
                } else {
                    format!("{v:.8}")
                },
            );
        }
    }
    write_tag_transaction(path, &tag)
}
fn write_tag_transaction(path: &Path, tag: &Tag) -> Result<PathBuf> {
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let stage = path.with_file_name(format!(
        ".lumen-{nonce}.{}",
        path.extension().unwrap_or_default().to_string_lossy()
    ));
    let backup = path.with_file_name(format!(
        "{}.lumen-{nonce}.bak",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    let result = (|| -> Result<()> {
        let mut dest = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&stage)?;
        let mut source = fs::File::open(path)?;
        std::io::copy(&mut source, &mut dest)?;
        dest.flush()?;
        drop(source);
        drop(dest);
        tag.save_to_path(&stage, WriteOptions::default())?;
        // Reparse before touching the original; preserve filesystem permissions.
        lofty::read_from_path(&stage)?;
        {
            let file = fs::OpenOptions::new().write(true).open(&stage)?;
            fs::set_permissions(&stage, path.metadata()?.permissions())?;
            file.sync_all()?;
        }
        ensure!(!backup.exists(), "Backup collision");
        fs::rename(path, &backup)?;
        if let Err(e) = fs::rename(&stage, path) {
            fs::rename(&backup, path).context("Restore original after failed tag write")?;
            return Err(e.into());
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&stage);
    }
    result?;
    Ok(backup)
}

pub fn template_path(template: &str, t: &Track) -> Result<PathBuf> {
    ensure!(
        !template.is_empty() && template.len() <= 2048 && !template.contains('\\'),
        "Use a relative template with / separators"
    );
    let mut result = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        result.push_str(before);
        let (token, tail) = after.split_once('}').context("Unclosed template token")?;
        let value = match token {
            "artist" => t.artist.clone(),
            "album_artist" => t.album_artist.clone(),
            "album" => t.album.clone(),
            "title" => t.title.clone(),
            "genre" => t.genre.clone(),
            "year" => t
                .year
                .map(|y| y.to_string())
                .unwrap_or_else(|| "Unknown".into()),
            "track" => format!("{:02}", t.track_number),
            "disc" => t.disc.to_string(),
            _ => bail!("Unknown template token: {token}"),
        };
        result.push_str(&safe_component(&value));
        rest = tail;
    }
    ensure!(!rest.contains('}'), "Unmatched template brace");
    result.push_str(rest);
    let mut path = PathBuf::new();
    for c in Path::new(&result).components() {
        match c {
            Component::Normal(s) => path.push(safe_component(&s.to_string_lossy())),
            _ => bail!("Template must stay within the selected folder"),
        }
    }
    ensure!(path.file_name().is_some(), "Empty template");
    let ext = Path::new(&t.path)
        .extension()
        .context("Missing audio extension")?;
    let mut file = path.file_name().unwrap().to_os_string();
    file.push(".");
    file.push(ext);
    path.set_file_name(file);
    Ok(path)
}
fn safe_component(s: &str) -> String {
    let v: String = s
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*{}".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(120)
        .collect();
    let v = v.trim().trim_end_matches(['.', ' ']);
    if v.is_empty() || v == "." || v == ".." {
        return "Unknown".into();
    }
    let upper = v.split('.').next().unwrap_or(v).to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    ) {
        format!("_{v}")
    } else {
        v.into()
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMove {
    pub id: i64,
    pub from: PathBuf,
    pub to: PathBuf,
    #[serde(default)]
    pub sidecars: Vec<SidecarMove>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SidecarMove {
    pub from: PathBuf,
    pub to: PathBuf,
}
pub(crate) fn move_no_replace(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to.parent().context("Invalid destination")?)?;
    // Link creation is atomic and cannot overwrite a destination, even if it
    // appears after preview. Refuse cross-volume moves rather than copy/delete.
    fs::hard_link(from, to).context("Organization requires the same filesystem")?;
    if let Err(e) = fs::remove_file(from) {
        let _ = fs::remove_file(to);
        return Err(e.into());
    }
    Ok(())
}
impl Library {
    pub fn edit_tags(&mut self, ids: &[i64], patch: &TagPatch) -> Result<EditReport> {
        ensure!(
            !ids.is_empty() && ids.len() <= 10000,
            "Choose 1–10000 tracks"
        );
        let tracks = self.tracks("")?;
        let mut report = EditReport::default();
        let mut seen = HashSet::new();
        for id in ids {
            if !seen.insert(*id) {
                continue;
            }
            let t = tracks
                .iter()
                .find(|t| t.id == *id)
                .context("Unknown track")?;
            if t.cue.is_some() {
                report.errors.push(format!(
                    "{}: CUE metadata is read-only; edit its sheet or convert this virtual track",
                    t.title
                ));
                continue;
            }
            match write_tags(Path::new(&t.path), patch) {
                Ok(backup) => {
                    report.backups.push(backup.to_string_lossy().into_owned());
                    report.written.push(t.path.clone());
                }
                Err(e) => report.errors.push(format!("{}: {e:#}", t.path)),
            }
        }
        let scan =
            self.force_reindex(&report.written.iter().map(PathBuf::from).collect::<Vec<_>>())?;
        report.errors.extend(scan.errors);
        Ok(report)
    }
    pub fn organize_preview(
        &self,
        ids: &[i64],
        root: &Path,
        template: &str,
    ) -> Result<Vec<FileMove>> {
        let root = root.canonicalize()?;
        ensure!(root.is_dir(), "Choose an existing destination folder");
        let tracks = self.tracks("")?;
        let mut dests = HashSet::new();
        let mut moves = vec![];
        for id in ids {
            let t = tracks
                .iter()
                .find(|t| t.id == *id)
                .context("Unknown track")?;
            ensure!(
                t.cue.is_none(),
                "Organize the CUE sheet/image together outside the virtual track editor"
            );
            let to = root.join(template_path(template, t)?);
            ensure!(
                dests.insert(to.clone()),
                "Template produces duplicate names"
            );
            if to == Path::new(&t.path) {
                continue;
            }
            ensure!(!to.exists(), "Destination already exists: {}", to.display());
            let mut parent = to.parent();
            while let Some(p) = parent {
                if p.exists() {
                    ensure!(
                        p.canonicalize()?.starts_with(&root),
                        "Destination follows a link outside the chosen folder"
                    );
                    break;
                }
                parent = p.parent();
            }
            let from = PathBuf::from(&t.path);
            let lyrics = from.with_extension("lrc");
            let mut sidecars = vec![];
            if lyrics.try_exists()? {
                let target = to.with_extension("lrc");
                ensure!(lyrics.is_file(), "Lyrics sidecar is not a file");
                ensure!(
                    dests.insert(target.clone()) && !target.try_exists()?,
                    "Lyrics destination collision: {}",
                    target.display()
                );
                sidecars.push(SidecarMove {
                    from: lyrics,
                    to: target,
                });
            }
            moves.push(FileMove {
                id: *id,
                from,
                to,
                sidecars,
            });
        }
        Ok(moves)
    }
    /// Recompute this preview on Apply; only destinations generated by this method are accepted.
    pub fn organize_apply(&mut self, moves: &[FileMove]) -> Result<()> {
        let tx = self.connection.transaction()?;
        let mut completed: Vec<(&Path, &Path)> = vec![];
        let result = (|| -> Result<()> {
            for m in moves {
                ensure!(!m.to.exists(), "Destination appeared after preview");
                let stored: String =
                    tx.query_row("SELECT path FROM tracks WHERE id=?1", [m.id], |r| r.get(0))?;
                ensure!(
                    Path::new(&stored) == m.from,
                    "Library changed after preview"
                );
                move_no_replace(&m.from, &m.to)?;
                completed.push((&m.from, &m.to));
                for sidecar in &m.sidecars {
                    move_no_replace(&sidecar.from, &sidecar.to)?;
                    completed.push((&sidecar.from, &sidecar.to));
                }
                tx.execute(
                    "UPDATE tracks SET path=?1,metadata=json_set(metadata,'$.path',?1),modified=-1 WHERE id=?2",
                    params![m.to.to_string_lossy(), m.id],
                )?;
            }
            // A deferred SQLite constraint can fail here, after every move.
            // Include commit in the rollback boundary as well.
            tx.commit()?;
            Ok(())
        })();
        if let Err(e) = result {
            let mut failures = vec![];
            for (from, to) in completed.into_iter().rev() {
                if let Err(rollback) = move_no_replace(to, from) {
                    failures.push(format!(
                        "{} → {}: {rollback:#}",
                        to.display(),
                        from.display()
                    ));
                }
            }
            if !failures.is_empty() {
                bail!("{e:#}; rollback needs attention: {}", failures.join("; "));
            }
            return Err(e);
        }
        self.force_reindex(&moves.iter().map(|m| m.to.clone()).collect::<Vec<_>>())?;
        Ok(())
    }
}
