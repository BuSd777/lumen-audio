//! Read-only reports. Hash equality means identical bytes, never an invitation to delete.
use crate::{Track, storage};
use serde::Serialize;
use std::collections::BTreeMap;
#[derive(Serialize)]
pub struct Group {
    pub basis: String,
    pub tracks: Vec<Track>,
}
#[derive(Default, Serialize)]
pub struct Report {
    pub groups: Vec<Group>,
    pub errors: Vec<String>,
    pub hashed: usize,
}
pub fn find(tracks: &[Track], by_hash: bool) -> Report {
    let mut result = Report::default();
    let mut metadata = BTreeMap::<(String, String), Vec<Track>>::new();
    let mut sizes = BTreeMap::<u64, Vec<Track>>::new();
    for t in tracks {
        metadata
            .entry((normalize(&t.title), normalize(&t.artist)))
            .or_default()
            .push(t.clone());
        if by_hash && t.cue.is_none() {
            match std::fs::metadata(&t.path) {
                Ok(m) => sizes.entry(m.len()).or_default().push(t.clone()),
                Err(_) => result.errors.push(format!("{}: файл недоступен", t.path)),
            }
        }
    }
    for mut group in metadata.into_values() {
        group.sort_by(|a, b| a.duration.total_cmp(&b.duration));
        let mut cluster: Vec<Track> = vec![];
        for t in group {
            if cluster
                .first()
                .is_some_and(|first| (t.duration - first.duration).abs() > 1.)
            {
                if cluster.len() > 1 {
                    result.groups.push(Group {
                        basis: "Метаданные · длительность ±1 с".into(),
                        tracks: cluster,
                    });
                }
                cluster = vec![];
            }
            cluster.push(t);
        }
        if cluster.len() > 1 {
            result.groups.push(Group {
                basis: "Метаданные · длительность ±1 с".into(),
                tracks: cluster,
            });
        }
    }
    for group in sizes.into_values().filter(|g| g.len() > 1) {
        let mut hashes = BTreeMap::<String, Vec<Track>>::new();
        for t in group {
            match storage::hash(std::path::Path::new(&t.path)) {
                Ok(hash) => {
                    result.hashed += 1;
                    hashes.entry(hash).or_default().push(t);
                }
                Err(_) => result
                    .errors
                    .push(format!("{}: не удалось прочитать файл целиком", t.path)),
            }
        }
        for (hash, group) in hashes.into_iter().filter(|(_, g)| g.len() > 1) {
            result.groups.push(Group {
                basis: format!("Идентичные байты · SHA-256 {hash}"),
                tracks: group,
            });
        }
    }
    result
}
fn normalize(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
