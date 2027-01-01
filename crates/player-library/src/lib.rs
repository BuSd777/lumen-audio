pub mod convert;
pub mod cue;
pub mod import;
pub mod loudness;
pub mod lyrics;
pub mod rules;
pub mod tags;
pub mod watch;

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
    #[serde(default)]
    pub genre: String,
    #[serde(default)]
    pub bitrate: u32,
    #[serde(default)]
    pub rating: u8,
    #[serde(default)]
    pub play_count: u64,
    #[serde(default)]
    pub skip_count: u64,
    #[serde(default)]
    pub added_at: i64,
    #[serde(default)]
    pub last_played: Option<i64>,
    #[serde(default)]
    pub cue: Option<cue::CueSource>,
}
impl Track {
    pub fn queued(&self) -> QueueTrack {
        QueueTrack {
            id: self.id,
            path: self
                .cue
                .as_ref()
                .map_or_else(|| PathBuf::from(&self.path), |c| c.image.clone()),
            replay_gain: self.replay_gain,
            region: self
                .cue
                .as_ref()
                .map(|c| player_audio::region::AudioRegion {
                    start_cd: c.track.index01,
                    end_cd: c.end_cd,
                    pregap_cd: c.track.pregap,
                    postgap_cd: c.track.postgap,
                }),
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
    pub rules: Option<rules::SmartDefinition>,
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
            CREATE TABLE IF NOT EXISTS track_stats(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, rating INTEGER NOT NULL DEFAULT 0 CHECK(rating BETWEEN 0 AND 5), play_count INTEGER NOT NULL DEFAULT 0, skip_count INTEGER NOT NULL DEFAULT 0, added_at INTEGER NOT NULL DEFAULT (unixepoch()), last_played INTEGER);
            INSERT OR IGNORE INTO track_stats(track_id) SELECT id FROM tracks;
            CREATE TABLE IF NOT EXISTS smart_playlists(playlist_id INTEGER PRIMARY KEY REFERENCES playlists(id) ON DELETE CASCADE, definition TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS file_identity(track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, identity TEXT NOT NULL);
            CREATE INDEX IF NOT EXISTS identity_lookup ON file_identity(identity);
            CREATE INDEX IF NOT EXISTS track_genre ON tracks(json_extract(metadata,'$.genre'));
            CREATE INDEX IF NOT EXISTS track_album ON tracks(json_extract(metadata,'$.album'));
            UPDATE tracks SET modified=-1 WHERE json_type(metadata,'$.genre') IS NULL OR json_type(metadata,'$.bitrate') IS NULL;
            PRAGMA user_version=2;")?;
        connection.create_scalar_function(
            "unicode_lower",
            1,
            rusqlite::functions::FunctionFlags::SQLITE_UTF8
                | rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC,
            |ctx| Ok(ctx.get::<String>(0)?.to_lowercase()),
        )?;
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
        let mut images = HashSet::new();
        for entry in WalkDir::new(&root)
            .follow_links(false)
            .into_iter()
            .filter_map(std::result::Result::ok)
        {
            let path = entry.path();
            if entry.file_type().is_file() && cue::is_cue(path) {
                match cue::index_sheet(&tx, &self.cache, path, &mut report) {
                    Ok((virtual_paths, image_paths)) => {
                        seen.extend(virtual_paths);
                        images.extend(image_paths);
                    }
                    Err(e) => report.errors.push(format!("{}: {e:#}", path.display())),
                }
            }
        }
        for entry in WalkDir::new(&root).follow_links(false) {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    report.errors.push(e.to_string());
                    continue;
                }
            };
            let path = entry.path();
            if !entry.file_type().is_file() || !is_audio(path) || images.contains(path) {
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
                    path.is_file() && (is_audio(&path) || cue::is_cue(&path)),
                    "Unsupported local audio file"
                );
                if seen.insert(path.clone()) {
                    if cue::is_cue(&path) {
                        cue::index_sheet(&tx, &self.cache, &path, &mut report)?;
                    } else {
                        index_file(&tx, &self.cache, &path, &path.metadata()?, &mut report)?;
                    }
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
        let mut stmt=self.connection.prepare("SELECT t.id,t.metadata,t.favorite,s.rating,s.play_count,s.skip_count,s.added_at,s.last_played FROM tracks t JOIN track_stats s ON s.track_id=t.id WHERE search_text LIKE ?1 ESCAPE '!' ORDER BY search_text,t.id")?;
        let mut result = vec![];
        for row in stmt.query_map([format!("%{escaped}%")], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, bool>(2)?,
                r.get::<_, u8>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, Option<i64>>(7)?,
            ))
        })? {
            let (id, json, favorite, rating, play_count, skip_count, added_at, last_played) = row?;
            let mut track: Track = serde_json::from_str(&json)?;
            track.id = id;
            track.favorite = favorite;
            track.rating = rating;
            track.play_count = play_count.max(0) as u64;
            track.skip_count = skip_count.max(0) as u64;
            track.added_at = added_at;
            track.last_played = last_played;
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
        rows.into_iter().map(|(id,name)| {
            let definition: Option<String> = self.connection.query_row("SELECT definition FROM smart_playlists WHERE playlist_id=?1",[id],|r|r.get(0)).optional()?;
            let rules = definition.map(|s|serde_json::from_str::<rules::SmartDefinition>(&s)).transpose()?;
            let tracks = if let Some(rule) = &rules { self.smart_tracks(rule)?.iter().map(|t|t.id).collect() } else { self.connection.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id=?1 ORDER BY position")?.query_map([id],|r|r.get(0))?.collect::<rusqlite::Result<_>>()? };
            Ok(Playlist{id,name,tracks,rules})
        }).collect()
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
    let identity = file_identity(path, meta);
    // FSEvents can deliver unpaired renames. Follow a file ID only when the
    // previous path really disappeared, preserving hard links as distinct tracks.
    if let Some(key) = identity.as_ref() {
        let prior:Vec<(i64,String)>=tx.prepare("SELECT t.id,t.path FROM tracks t JOIN file_identity f ON f.track_id=t.id WHERE f.identity=?1")?.query_map([key],|r|Ok((r.get(0)?,r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        for (id, old) in prior {
            if old != path_string
                && fs::metadata(&old).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
            {
                tx.execute("UPDATE OR IGNORE tracks SET path=?1,metadata=json_set(metadata,'$.path',?1),modified=-1 WHERE id=?2",params![path_string,id])?;
                break;
            }
        }
    }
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
        if let (Some(key), Some((id, _, _))) = (identity, existing) {
            tx.execute("INSERT INTO file_identity VALUES(?1,?2) ON CONFLICT(track_id) DO UPDATE SET identity=excluded.identity",params![id,key])?;
        }
        report.unchanged += 1;
        return Ok(());
    }
    match read_track(path, cache) {
        Ok(mut track) => {
            track.id = existing.map_or(0, |(id, _, _)| id);
            let search = format!(
                "{} {} {} {} {}",
                track.title, track.artist, track.album, track.album_artist, track.genre
            )
            .to_lowercase();
            tx.execute("INSERT INTO tracks(path,modified,size,metadata,search_text) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(path) DO UPDATE SET modified=excluded.modified,size=excluded.size,metadata=excluded.metadata,search_text=excluded.search_text", params![path_string, modified, meta.len() as i64, serde_json::to_string(&track)?, search])?;
            tx.execute(
                "INSERT OR IGNORE INTO track_stats(track_id) SELECT id FROM tracks WHERE path=?1",
                [path_string.as_ref()],
            )?;
            if let Some(key) = identity {
                tx.execute("INSERT INTO file_identity(track_id,identity) SELECT id,?1 FROM tracks WHERE path=?2 ON CONFLICT(track_id) DO UPDATE SET identity=excluded.identity",params![key,path_string])?;
            }
            report.indexed += 1;
        }
        Err(e) => report.errors.push(format!("{}: {e:#}", path.display())),
    }
    Ok(())
}
fn file_identity(_path: &Path, _meta: &fs::Metadata) -> Option<String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some(format!("{}:{}", _meta.dev(), _meta.ino()))
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
        };
        let file = fs::File::open(_path).ok()?;
        let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return None;
        }
        Some(format!(
            "{}:{}:{}",
            info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
        ))
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        None
    }
}
pub fn is_audio(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "ape"
                | "tak"
                | "mpc"
                | "wma"
                | "ofr"
                | "tta"
                | "wv"
                | "flac"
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
    let file = match lofty::read_from_path(path) {
        Ok(file) => file,
        Err(metadata_error) => {
            return read_external_track(path).with_context(|| {
                format!("Metadata reader: {metadata_error}; explicit external fallback unavailable")
            });
        }
    };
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
        genre: tag
            .and_then(|t| t.genre())
            .map(|s| s.into_owned())
            .unwrap_or_default(),
        bitrate: property
            .audio_bitrate()
            .or_else(|| property.overall_bitrate())
            .unwrap_or(0),
        rating: 0,
        play_count: 0,
        skip_count: 0,
        added_at: 0,
        last_played: None,
        cue: None,
    })
}
/// A codec fallback also needs an index entry when Lofty cannot read the
/// container. Decode on the scanner worker; never invent tags or source bits.
fn read_external_track(path: &Path) -> Result<Track> {
    let mut decoder = player_audio::decoder::Decoder::open(path)?;
    ensure!(
        decoder.uses_external(),
        "External decoder is not enabled for this source"
    );
    let mut frames = 0_u64;
    while let Some(block) = decoder.next_stereo()? {
        frames += block.len() as u64;
    }
    ensure!(frames > 0, "External decoder returned empty audio");
    let duration = frames as f64 / f64::from(decoder.sample_rate);
    Ok(Track {
        id: 0,
        path: path.to_string_lossy().into_owned(),
        title: path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        artist: "Неизвестный исполнитель".into(),
        album: "Без альбома".into(),
        album_artist: "Неизвестный исполнитель".into(),
        track_number: 0,
        disc: 1,
        year: None,
        duration,
        sample_rate: 0,
        bit_depth: None,
        channels: 2,
        format: path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_uppercase(),
        artwork: None,
        accent: [91, 132, 155],
        lyrics: None,
        replay_gain: ReplayGain::default(),
        favorite: false,
        genre: String::new(),
        bitrate: (path.metadata()?.len() as f64 * 8. / duration / 1000.).round() as u32,
        rating: 0,
        play_count: 0,
        skip_count: 0,
        added_at: 0,
        last_played: None,
        cue: None,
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
