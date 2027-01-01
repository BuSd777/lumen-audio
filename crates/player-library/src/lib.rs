pub mod import;

use anyhow::{Context, Result, ensure};
use image::{ImageReader, codecs::jpeg::JpegEncoder};
use lofty::{
    file::{AudioFile, TaggedFileExt},
    prelude::Accessor,
    tag::ItemKey,
};
use player_audio::{dsp::ReplayGain, engine::QueueTrack};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashSet, hash_map::DefaultHasher},
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: i64,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub track_number: u32,
    pub disc: u32,
    pub year: Option<u32>,
    pub duration: f64,
    pub sample_rate: u32,
    pub bit_depth: Option<u8>,
    pub channels: u8,
    pub format: String,
    pub artwork: Option<String>,
    pub accent: [u8; 3],
    pub lyrics: Option<String>,
    pub replay_gain: ReplayGain,
    pub favorite: bool,
}
impl Track {
    pub fn queued(&self) -> QueueTrack {
        QueueTrack {
            id: self.id,
            path: PathBuf::from(&self.path),
            replay_gain: self.replay_gain,
        }
    }
}
#[derive(Debug, Default, Serialize)]
pub struct ScanReport {
    pub indexed: usize,
    pub unchanged: usize,
    pub removed: usize,
    pub errors: Vec<String>,
}
#[derive(Debug, Serialize)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub tracks: Vec<i64>,
}
pub struct Library {
    connection: Connection,
    cache: PathBuf,
}
impl Library {
    pub fn open(database: &Path, cache: &Path) -> Result<Self> {
        if let Some(parent) = database.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::create_dir_all(cache)?;
        let connection = Connection::open(database)?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS tracks(id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, modified INTEGER NOT NULL, size INTEGER NOT NULL, metadata TEXT NOT NULL, search_text TEXT NOT NULL, favorite INTEGER NOT NULL DEFAULT 0);
            CREATE INDEX IF NOT EXISTS track_search ON tracks(search_text);
            CREATE TABLE IF NOT EXISTS folders(path TEXT PRIMARY KEY);
            CREATE TABLE IF NOT EXISTS playlists(id INTEGER PRIMARY KEY, name TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS playlist_tracks(playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE, position INTEGER NOT NULL, track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE, PRIMARY KEY(playlist_id,position));
            PRAGMA user_version=1;")?;
        Ok(Self {
            connection,
            cache: cache.to_owned(),
        })
    }
    pub fn scan(&mut self, root: &Path) -> Result<ScanReport> {
        let root = root.canonicalize()?;
        ensure!(root.is_dir(), "Choose a music folder");
        let mut report = ScanReport::default();
        let mut seen = HashSet::new();
        let tx = self.connection.transaction()?;
        for entry in WalkDir::new(&root).follow_links(false) {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    report.errors.push(e.to_string());
                    continue;
                }
            };
            let path = entry.path();
            if !entry.file_type().is_file() || !is_audio(path) {
                continue;
            }
            let path_string = path.to_string_lossy().into_owned();
            seen.insert(path_string.clone());
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(e) => {
                    report.errors.push(e.to_string());
                    continue;
                }
            };
            index_file(&tx, &self.cache, path, &meta, &mut report)?;
        }
        // A partially unreadable root never causes deletion from the index.
        if report.errors.is_empty() {
            let paths: Vec<(i64, String)> = tx
                .prepare("SELECT id,path FROM tracks")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (id, path) in paths {
                if Path::new(&path).starts_with(&root) && !seen.contains(&path) {
                    tx.execute("DELETE FROM tracks WHERE id=?1", [id])?;
                    report.removed += 1;
                }
            }
        }
        tx.execute(
            "INSERT OR IGNORE INTO folders(path) VALUES(?1)",
            [root.to_string_lossy().as_ref()],
        )?;
        tx.commit()?;
        Ok(report)
    }
    /// Index only the explicitly selected playlist entries, without traversing
    /// their parent directories or registering them as watched music folders.
    pub fn index_files(&mut self, paths: &[PathBuf]) -> Result<ScanReport> {
        let tx = self.connection.transaction()?;
        let mut report = ScanReport::default();
        let mut seen = HashSet::new();
        for path in paths {
            let result = (|| -> Result<()> {
                let path = path.canonicalize()?;
                ensure!(
                    path.is_file() && is_audio(&path),
                    "Unsupported local audio file"
                );
                if seen.insert(path.clone()) {
                    index_file(&tx, &self.cache, &path, &path.metadata()?, &mut report)?;
                }
                Ok(())
            })();
            if let Err(e) = result {
                report.errors.push(format!("{}: {e:#}", path.display()));
            }
        }
        tx.commit()?;
        Ok(report)
    }
    pub fn tracks(&self, query: &str) -> Result<Vec<Track>> {
        let escaped = query
            .to_lowercase()
            .replace('!', "!!")
            .replace('%', "!%")
            .replace('_', "!_");
        let mut stmt=self.connection.prepare("SELECT id,metadata,favorite FROM tracks WHERE search_text LIKE ?1 ESCAPE '!' ORDER BY search_text,id")?;
        let mut result = vec![];
        for row in stmt.query_map([format!("%{escaped}%")], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, bool>(2)?,
            ))
        })? {
            let (id, json, favorite) = row?;
            let mut track: Track = serde_json::from_str(&json)?;
            track.id = id;
            track.favorite = favorite;
            result.push(track);
        }
        result.sort_by(|a, b| {
            a.album
                .to_lowercase()
                .cmp(&b.album.to_lowercase())
                .then(a.disc.cmp(&b.disc))
                .then(a.track_number.cmp(&b.track_number))
                .then(a.title.cmp(&b.title))
        });
        Ok(result)
    }
    pub fn folders(&self) -> Result<Vec<String>> {
        Ok(self
            .connection
            .prepare("SELECT path FROM folders ORDER BY path")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn favorite(&self, id: i64, value: bool) -> Result<()> {
        self.connection.execute(
            "UPDATE tracks SET favorite=?1 WHERE id=?2",
            params![value, id],
        )?;
        Ok(())
    }
    pub fn save_playlist(&mut self, name: &str, ids: &[i64]) -> Result<i64> {
        ensure!(!name.trim().is_empty(), "Playlist needs a name");
        let tx = self.connection.transaction()?;
        tx.execute("INSERT INTO playlists(name) VALUES(?1)", [name.trim()])?;
        let id = tx.last_insert_rowid();
        for (position, track) in ids.iter().enumerate() {
            tx.execute(
                "INSERT INTO playlist_tracks(playlist_id,position,track_id) VALUES(?1,?2,?3)",
                params![id, position as i64, track],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }
    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let rows: Vec<(i64, String)> = self
            .connection
            .prepare("SELECT id,name FROM playlists ORDER BY id")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        rows.into_iter().map(|(id,name)| { let tracks=self.connection.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id=?1 ORDER BY position")?.query_map([id],|r|r.get(0))?.collect::<rusqlite::Result<_>>()?; Ok(Playlist{id,name,tracks}) }).collect()
    }
    pub fn cover(&self, name: &str) -> Result<Vec<u8>> {
        ensure!(
            Path::new(name).file_name().and_then(|s| s.to_str()) == Some(name)
                && name.ends_with(".jpg"),
            "Invalid cover identifier"
        );
        Ok(fs::read(self.cache.join(name))?)
    }
}
fn index_file(
    tx: &rusqlite::Transaction<'_>,
    cache: &Path,
    path: &Path,
    meta: &fs::Metadata,
    report: &mut ScanReport,
) -> Result<()> {
    let path_string = path.to_string_lossy();
    let modified = meta
        .modified()?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .min(i64::MAX as u128) as i64;
    let existing: Option<(i64, i64, i64)> = tx
        .query_row(
            "SELECT id,modified,size FROM tracks WHERE path=?1",
            [path_string.as_ref()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    if existing.is_some_and(|(_, m, s)| m == modified && s == meta.len() as i64) {
        report.unchanged += 1;
        return Ok(());
    }
    match read_track(path, cache) {
        Ok(mut track) => {
            track.id = existing.map_or(0, |(id, _, _)| id);
            let search = format!(
                "{} {} {} {}",
                track.title, track.artist, track.album, track.album_artist
            )
            .to_lowercase();
            tx.execute("INSERT INTO tracks(path,modified,size,metadata,search_text) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(path) DO UPDATE SET modified=excluded.modified,size=excluded.size,metadata=excluded.metadata,search_text=excluded.search_text", params![path_string, modified, meta.len() as i64, serde_json::to_string(&track)?, search])?;
            report.indexed += 1;
        }
        Err(e) => report.errors.push(format!("{}: {e:#}", path.display())),
    }
    Ok(())
}
pub fn is_audio(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "flac"
                | "mp3"
                | "aac"
                | "m4a"
                | "mp4"
                | "ogg"
                | "oga"
                | "opus"
                | "wav"
                | "aif"
                | "aiff"
                | "alac"
        )
    })
}
fn parse_number(s: &str) -> Option<f32> {
    s.trim()
        .split_ascii_whitespace()
        .next()?
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}
fn read_track(path: &Path, cache: &Path) -> Result<Track> {
    let file = lofty::read_from_path(path)?;
    let tag = file.primary_tag().or_else(|| file.first_tag());
    let property = file.properties();
    let text = |key| tag.and_then(|t| t.get_string(key)).map(str::to_owned);
    let gain = |key| tag.and_then(|t| t.get_string(key)).and_then(parse_number);
    let title = tag
        .and_then(|t| t.title())
        .map(|s| s.into_owned())
        .unwrap_or_else(|| {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
    let artist = tag
        .and_then(|t| t.artist())
        .map(|s| s.into_owned())
        .unwrap_or_else(|| "Неизвестный исполнитель".into());
    let album = tag
        .and_then(|t| t.album())
        .map(|s| s.into_owned())
        .unwrap_or_else(|| "Без альбома".into());
    let artwork_bytes = tag
        .and_then(|t| t.pictures().first())
        .map(|p| p.data().to_vec())
        .or_else(|| {
            ["cover.jpg", "folder.jpg", "cover.png", "folder.png"]
                .iter()
                .find_map(|name| {
                    let p = path.parent()?.join(name);
                    if fs::metadata(&p).ok()?.len() > 20_000_000 {
                        return None;
                    }
                    fs::read(p).ok()
                })
        });
    let (artwork, accent) = artwork_bytes
        .and_then(|bytes| cache_cover(&bytes, cache).ok())
        .map_or((None, [91, 132, 155]), |(name, color)| (Some(name), color));
    Ok(Track {
        id: 0,
        path: path.to_string_lossy().into_owned(),
        title,
        artist: artist.clone(),
        album,
        album_artist: text(ItemKey::AlbumArtist).unwrap_or(artist),
        track_number: tag.and_then(|t| t.track()).unwrap_or(0),
        disc: tag.and_then(|t| t.disk()).unwrap_or(1),
        year: text(ItemKey::Year)
            .or_else(|| text(ItemKey::RecordingDate))
            .and_then(|s| s.get(..4)?.parse().ok()),
        duration: property.duration().as_secs_f64(),
        sample_rate: property.sample_rate().unwrap_or(0),
        bit_depth: property.bit_depth(),
        channels: property.channels().unwrap_or(2),
        format: path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_uppercase(),
        artwork,
        accent,
        lyrics: text(ItemKey::Lyrics).or_else(|| text(ItemKey::UnsyncLyrics)),
        replay_gain: ReplayGain {
            track_db: gain(ItemKey::ReplayGainTrackGain),
            album_db: gain(ItemKey::ReplayGainAlbumGain),
            track_peak: gain(ItemKey::ReplayGainTrackPeak),
            album_peak: gain(ItemKey::ReplayGainAlbumPeak),
        },
        favorite: false,
    })
}
fn cache_cover(bytes: &[u8], cache: &Path) -> Result<(String, [u8; 3])> {
    ensure!(bytes.len() <= 20_000_000, "Artwork too large");
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let picture = reader.decode()?.thumbnail(640, 640).to_rgb8();
    let tiny = image::imageops::resize(&picture, 24, 24, image::imageops::FilterType::Triangle);
    // Saturated mid-tone bucket avoids a white/black border dominating the ambience.
    let mut buckets = [(0_u64, [0_u64; 3]); 36];
    for p in tiny.pixels() {
        let max = *p.0.iter().max().unwrap() as f32;
        let min = *p.0.iter().min().unwrap() as f32;
        let weight = ((max - min).max(12.)
            * (1. - ((max + min) * 0.5 - 128.).abs() / 160.).max(0.05)) as u64;
        let hue = if max == min {
            0.
        } else if max == p[0] as f32 {
            ((p[1] as f32 - p[2] as f32) / (max - min)).rem_euclid(6.)
        } else if max == p[1] as f32 {
            (p[2] as f32 - p[0] as f32) / (max - min) + 2.
        } else {
            (p[0] as f32 - p[1] as f32) / (max - min) + 4.
        };
        let bucket = &mut buckets[((hue * 6.) as usize).min(35)];
        bucket.0 += weight;
        for i in 0..3 {
            bucket.1[i] += p[i] as u64 * weight;
        }
    }
    let (weight, sum) = buckets.iter().max_by_key(|b| b.0).context("Empty cover")?;
    let color = std::array::from_fn(|i| (sum[i] / (*weight).max(1)) as u8);
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    let name = format!("{:016x}.jpg", hash.finish());
    if !cache.join(&name).exists() {
        let mut jpeg = vec![];
        JpegEncoder::new_with_quality(&mut jpeg, 84).encode_image(&picture)?;
        fs::write(cache.join(&name), jpeg)?;
    }
    Ok((name, color))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sqlite_index_rescan_search_favorites_playlist() {
        let temp = tempfile::tempdir().unwrap();
        let music = temp.path().join("music");
        fs::create_dir(&music).unwrap();
        let path = music.join("Проверка.wav");
        let mut wav = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 1,
                sample_rate: 48000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for _ in 0..4800 {
            wav.write_sample(0_i16).unwrap();
        }
        wav.finalize().unwrap();
        let mut db =
            Library::open(&temp.path().join("library.db"), &temp.path().join("cache")).unwrap();
        fs::copy(&path, music.join("Unrelated.wav")).unwrap();
        assert_eq!(
            db.index_files(&[path.clone(), path.clone()])
                .unwrap()
                .indexed,
            1
        );
        assert_eq!(db.tracks("").unwrap().len(), 1);
        assert!(db.folders().unwrap().is_empty());
        fs::remove_file(music.join("Unrelated.wav")).unwrap();
        assert_eq!(db.scan(&music).unwrap().unchanged, 1);
        assert_eq!(db.scan(&music).unwrap().unchanged, 1);
        let tracks = db.tracks("ПРОВЕРКА").unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].sample_rate, 48000);
        assert!(db.tracks("%' OR 1=1").unwrap().is_empty());
        let id = tracks[0].id;
        db.favorite(id, true).unwrap();
        assert!(db.tracks("").unwrap()[0].favorite);
        db.save_playlist("Test", &[id, id]).unwrap();
        assert_eq!(db.playlists().unwrap()[0].tracks, vec![id, id]);
        fs::remove_file(path).unwrap();
        assert_eq!(db.scan(&music).unwrap().removed, 1);
        assert!(db.tracks("").unwrap().is_empty());
    }
}
