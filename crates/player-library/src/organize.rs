//! A durable write-ahead file journal, including sidecars and interrupted jobs.
use crate::{
    Library, storage,
    tags::{FileMove, move_no_replace},
};
use anyhow::{Context, Result, bail, ensure};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Fingerprint {
    from: PathBuf,
    to: PathBuf,
    sha256: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: i64,
    pub created_at: u64,
    pub status: String,
    pub moves: Vec<FileMove>,
    fingerprints: Vec<Fingerprint>,
}
pub(crate) fn no_link_ancestors(path: &Path) -> Result<()> {
    for parent in path.ancestors() {
        match std::fs::symlink_metadata(parent) {
            Ok(m) => ensure!(
                !m.file_type().is_symlink(),
                "Path now follows a symbolic link; repeat preview"
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
impl Library {
    /// Pending journal entries pin their track IDs until explicit recovery.
    pub(crate) fn pending_organize_ids(&self) -> Result<std::collections::HashSet<i64>> {
        let exists: bool = self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='organize_journal')",
            [],
            |r| r.get(0),
        )?;
        if !exists {
            return Ok(Default::default());
        }
        Ok(self
            .organize_history()?
            .into_iter()
            .filter(|e| matches!(e.status.as_str(), "prepared" | "needs_attention"))
            .flat_map(|e| e.moves.into_iter().map(|m| m.id))
            .collect())
    }
    fn journal_schema(&self) -> Result<()> {
        self.connection.execute_batch("CREATE TABLE IF NOT EXISTS organize_journal(id INTEGER PRIMARY KEY, created_at INTEGER NOT NULL, status TEXT NOT NULL, payload TEXT NOT NULL);")?;
        Ok(())
    }
    pub fn organize_history(&self) -> Result<Vec<JournalEntry>> {
        self.journal_schema()?;
        let rows = self
            .connection
            .prepare("SELECT id,created_at,status,payload FROM organize_journal ORDER BY id DESC")?
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)? as u64,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(id, created_at, status, payload)| {
                let mut entry: JournalEntry = serde_json::from_str(&payload)?;
                entry.id = id;
                entry.created_at = created_at;
                entry.status = status;
                Ok(entry)
            })
            .collect()
    }
    pub fn organize_logged(&mut self, moves: &[FileMove]) -> Result<i64> {
        ensure!(!moves.is_empty(), "Empty organization plan");
        self.journal_schema()?;
        let mut fingerprints = vec![];
        for m in moves {
            for (from, to) in
                std::iter::once((&m.from, &m.to)).chain(m.sidecars.iter().map(|s| (&s.from, &s.to)))
            {
                no_link_ancestors(from)?;
                no_link_ancestors(to)?;
                fingerprints.push(Fingerprint {
                    from: from.clone(),
                    to: to.clone(),
                    sha256: storage::hash(from)?,
                });
            }
        }
        let entry = JournalEntry {
            id: 0,
            created_at: storage::now(),
            status: "prepared".into(),
            moves: moves.to_vec(),
            fingerprints,
        };
        self.connection.execute(
            "INSERT INTO organize_journal(created_at,status,payload) VALUES(?1,'prepared',?2)",
            params![entry.created_at as i64, serde_json::to_string(&entry)?],
        )?;
        let id = self.connection.last_insert_rowid();
        let result = self.organize_apply(moves);
        self.connection.execute(
            "UPDATE organize_journal SET status=?1 WHERE id=?2",
            params![
                if result.is_ok() {
                    "applied"
                } else {
                    "needs_attention"
                },
                id
            ],
        )?;
        result?;
        Ok(id)
    }
    pub fn organize_undo(&mut self, id: i64) -> Result<()> {
        let entry = self
            .organize_history()?
            .into_iter()
            .find(|e| e.id == id)
            .context("Journal entry not found")?;
        ensure!(entry.status != "undone", "Already undone");
        let mut inverses = vec![];
        // Verify every byte before moving anything. An edited file or occupied
        // original path refuses the entire undo, preserving both files.
        for f in &entry.fingerprints {
            no_link_ancestors(&f.from)?;
            no_link_ancestors(&f.to)?;
            let original = f.from.try_exists()?;
            let moved = f.to.try_exists()?;
            ensure!(
                original != moved,
                "Undo conflict: both/neither paths exist: {}",
                f.from.display()
            );
            let actual = if moved { &f.to } else { &f.from };
            ensure!(
                storage::hash(actual)? == f.sha256,
                "File changed since organization: {}",
                actual.display()
            );
            if moved {
                inverses.push((&f.to, &f.from));
            }
        }
        let tx = self.connection.transaction()?;
        let mut completed = vec![];
        let result = (|| -> Result<()> {
            for (from, to) in inverses.into_iter().rev() {
                move_no_replace(from, to)?;
                completed.push((from, to));
            }
            for m in &entry.moves {
                let updated = tx.execute("UPDATE tracks SET path=?1,metadata=json_set(metadata,'$.path',?1),modified=-1 WHERE id=?2 AND path IN (?1,?3)", params![m.from.to_string_lossy(), m.id, m.to.to_string_lossy()])?;
                ensure!(
                    updated == 1,
                    "Library entry changed; restore its index before Undo"
                );
            }
            tx.execute(
                "UPDATE organize_journal SET status='undone' WHERE id=?1",
                [id],
            )?;
            tx.commit()?;
            Ok(())
        })();
        if let Err(e) = result {
            let mut failures = vec![];
            for (from, to) in completed.into_iter().rev() {
                if let Err(e) = move_no_replace(to, from) {
                    failures.push(e.to_string());
                }
            }
            if !failures.is_empty() {
                bail!(
                    "Undo incomplete; journal retained: {e}; {}",
                    failures.join("; ")
                );
            }
            return Err(e);
        }
        Ok(())
    }
}
