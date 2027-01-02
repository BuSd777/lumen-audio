//! Native filesystem events, coalesced off the UI/audio threads.
use crate::{Library, ScanReport, index_file, is_audio};
use anyhow::Result;
use notify::{
    Config, Event, RecommendedWatcher, RecursiveMode, Watcher,
    event::{ModifyKind, RenameMode},
};
use rusqlite::{OptionalExtension, params};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
use walkdir::WalkDir;

pub struct FolderWatcher {
    watcher: RecommendedWatcher,
    rx: Receiver<notify::Result<Event>>,
    roots: HashSet<PathBuf>,
    events: Vec<Event>,
    last_event: Instant,
    rescan: bool,
}
impl FolderWatcher {
    pub fn new() -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let watcher = RecommendedWatcher::new(
            move |event| {
                let _ = tx.send(event);
            },
            Config::default(),
        )?;
        Ok(Self {
            watcher,
            rx,
            roots: HashSet::new(),
            events: vec![],
            last_event: Instant::now(),
            rescan: false,
        })
    }
    pub fn update(&mut self, folders: &[String]) -> Vec<String> {
        let roots: HashSet<_> = folders.iter().map(PathBuf::from).collect();
        let mut errors = vec![];
        for old in self.roots.difference(&roots) {
            let _ = self.watcher.unwatch(old);
        }
        self.roots.retain(|r| roots.contains(r));
        for root in roots.difference(&self.roots).cloned().collect::<Vec<_>>() {
            match self.watcher.watch(&root, RecursiveMode::Recursive) {
                Ok(()) => {
                    self.roots.insert(root);
                    // Subscribe first, then reconcile changes made while the
                    // application was closed without losing intervening events.
                    self.rescan = true;
                }
                Err(e) => errors.push(e.to_string()),
            }
        }
        errors
    }
    pub fn poll(&mut self, lib: &mut Library) -> Result<Option<ScanReport>> {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Ok(e) => {
                    if e.need_rescan() {
                        self.rescan = true;
                    }
                    if !e.kind.is_access() {
                        if self.events.len() < 8192 {
                            self.events.push(e);
                        } else {
                            self.rescan = true;
                        }
                        self.last_event = Instant::now();
                    }
                }
                Err(_) => self.rescan = true,
            }
        }
        if !self.rescan
            && (self.events.is_empty() || self.last_event.elapsed() < Duration::from_millis(400))
        {
            return Ok(None);
        }
        if !self.events.is_empty() {
            let cue_sources:Vec<(String,String)>=lib.connection.prepare("SELECT json_extract(metadata,'$.cue.sheet'),json_extract(metadata,'$.cue.image') FROM tracks WHERE json_type(metadata,'$.cue')='object'")?.query_map([],|r|Ok((r.get(0)?,r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            if self.events.iter().flat_map(|e| &e.paths).any(|p| {
                crate::cue::is_cue(p)
                    || cue_sources
                        .iter()
                        .any(|(sheet, image)| p == Path::new(sheet) || p == Path::new(image))
            }) {
                self.rescan = true;
            }
        }
        if self.rescan {
            self.rescan = false;
            self.events.clear();
            let mut report = ScanReport::default();
            for root in &self.roots {
                match lib.scan(root) {
                    Ok(r) => merge(&mut report, r),
                    Err(e) => report.errors.push(e.to_string()),
                }
            }
            return Ok(Some(report));
        }
        let events = std::mem::take(&mut self.events);
        let mut paths = HashSet::new();
        for e in events {
            if matches!(
                e.kind,
                notify::EventKind::Modify(ModifyKind::Name(RenameMode::Both))
            ) && e.paths.len() == 2
            {
                lib.follow_rename(&e.paths[0], &e.paths[1])?;
            }
            paths.extend(
                e.paths
                    .into_iter()
                    .filter(|p| self.roots.iter().any(|r| p.starts_with(r))),
            );
        }
        Ok(Some(
            lib.sync_paths(&paths.into_iter().collect::<Vec<_>>())?,
        ))
    }
}
fn merge(report: &mut ScanReport, r: ScanReport) {
    report.indexed += r.indexed;
    report.unchanged += r.unchanged;
    report.removed += r.removed;
    report.errors.extend(r.errors);
}
impl Library {
    fn follow_rename(&mut self, from: &Path, to: &Path) -> Result<()> {
        let tracks = self.tracks("")?;
        for t in tracks {
            if let Ok(suffix) = Path::new(&t.path).strip_prefix(from) {
                let dest = if suffix.as_os_str().is_empty() {
                    to.to_owned()
                } else {
                    to.join(suffix)
                };
                // Never merge colliding tracks or trust an absent rename target.
                if dest.is_file() {
                    self.connection.execute("UPDATE OR IGNORE tracks SET path=?1,metadata=json_set(metadata,'$.path',?1),modified=-1 WHERE id=?2",params![dest.to_string_lossy(),t.id])?;
                }
            }
        }
        Ok(())
    }
    pub fn sync_paths(&mut self, paths: &[PathBuf]) -> Result<ScanReport> {
        let mut files = HashSet::new();
        let mut removed = vec![];
        let mut report = ScanReport::default();
        let tracked = self.tracks("")?;
        let pinned = self.pending_organize_ids()?;
        for path in paths {
            let cover = path.file_name().and_then(|p| p.to_str()).is_some_and(|n| {
                matches!(
                    n.to_ascii_lowercase().as_str(),
                    "cover.jpg" | "cover.png" | "folder.jpg" | "folder.png"
                )
            });
            let lyrics = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("lrc"));
            for t in &tracked {
                let audio = Path::new(&t.path);
                if (cover && audio.parent() == path.parent())
                    || (lyrics && audio.with_extension("lrc") == *path)
                {
                    self.connection
                        .execute("UPDATE tracks SET modified=-1 WHERE id=?1", [t.id])?;
                    files.insert(audio.to_owned());
                }
            }
            match path.metadata() {
                Ok(meta) if meta.is_dir() => {
                    for e in WalkDir::new(path).follow_links(false) {
                        match e {
                            Ok(e) if e.file_type().is_file() && is_audio(e.path()) => {
                                files.insert(e.path().to_owned());
                            }
                            Ok(_) => {}
                            Err(e) => report.errors.push(e.to_string()),
                        }
                    }
                }
                Ok(meta) if meta.is_file() && is_audio(path) => {
                    files.insert(path.clone());
                }
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => report.errors.push(format!("{}: {e}", path.display())),
            }
            for t in &tracked {
                if Path::new(&t.path).starts_with(path)
                    && std::fs::metadata(&t.path)
                        .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                {
                    removed.push(t.id);
                }
            }
        }
        let tx = self.connection.transaction()?;
        for path in files {
            match path.metadata() {
                Ok(meta) => index_file(&tx, &self.cache, &path, &meta, &mut report)?,
                Err(e) => report.errors.push(e.to_string()),
            }
        }
        removed.sort_unstable();
        removed.dedup();
        for id in removed {
            if pinned.contains(&id) {
                continue;
            }
            let current: Option<String> = tx
                .query_row("SELECT path FROM tracks WHERE id=?1", [id], |r| r.get(0))
                .optional()?;
            if current.is_some_and(|p| {
                std::fs::metadata(p).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
            }) {
                report.removed += tx.execute("DELETE FROM tracks WHERE id=?1", [id])?;
            }
        }
        tx.commit()?;
        Ok(report)
    }
    pub fn force_reindex(&mut self, paths: &[PathBuf]) -> Result<ScanReport> {
        for p in paths {
            self.connection.execute(
                "UPDATE tracks SET modified=-1 WHERE path=?1",
                [p.to_string_lossy().as_ref()],
            )?;
        }
        self.index_files(paths)
    }
}
