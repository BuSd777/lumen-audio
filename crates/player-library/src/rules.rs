//! Parameterized, bounded rule trees shared by smart playlists and Auto-DJ.
use crate::{Library, Track};
use anyhow::{Result, ensure};
use rusqlite::{params, params_from_iter, types::Value};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Title,
    Genre,
    Artist,
    Album,
    Year,
    Format,
    Bitrate,
    Rating,
    PlayCount,
    SkipCount,
    AddedAt,
    LastPlayed,
    Duration,
}
impl Field {
    fn sql(&self) -> (&'static str, bool) {
        match self {
            Self::Title => ("json_extract(t.metadata,'$.title')", true),
            Self::Genre => ("coalesce(json_extract(t.metadata,'$.genre'),'')", true),
            Self::Artist => ("json_extract(t.metadata,'$.artist')", true),
            Self::Album => ("json_extract(t.metadata,'$.album')", true),
            Self::Format => ("json_extract(t.metadata,'$.format')", true),
            Self::Year => ("json_extract(t.metadata,'$.year')", false),
            Self::Bitrate => ("coalesce(json_extract(t.metadata,'$.bitrate'),0)", false),
            Self::Rating => ("s.rating", false),
            Self::PlayCount => ("s.play_count", false),
            Self::SkipCount => ("s.skip_count", false),
            Self::AddedAt => ("s.added_at", false),
            Self::LastPlayed => ("s.last_played", false),
            Self::Duration => ("json_extract(t.metadata,'$.duration')", false),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operator {
    Eq,
    Ne,
    Contains,
    Gt,
    Ge,
    Lt,
    Le,
    Missing,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Rule {
    All {
        rules: Vec<Rule>,
    },
    Any {
        rules: Vec<Rule>,
    },
    Compare {
        field: Field,
        op: Operator,
        value: serde_json::Value,
    },
}
impl Default for Rule {
    fn default() -> Self {
        Self::All { rules: vec![] }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartDefinition {
    pub rule: Rule,
    #[serde(default = "default_limit")]
    pub limit: usize,
}
fn default_limit() -> usize {
    10000
}
impl Default for SmartDefinition {
    fn default() -> Self {
        Self {
            rule: Rule::default(),
            limit: default_limit(),
        }
    }
}
impl Rule {
    fn compile(&self, values: &mut Vec<Value>, depth: usize, nodes: &mut usize) -> Result<String> {
        *nodes += 1;
        ensure!(
            depth <= 8 && *nodes <= 128,
            "Too many nested playlist rules"
        );
        match self {
            Self::All { rules } | Self::Any { rules } => {
                let all = matches!(self, Self::All { .. });
                if rules.is_empty() {
                    return Ok(if all { "1" } else { "0" }.into());
                }
                let parts: Vec<_> = rules
                    .iter()
                    .map(|r| r.compile(values, depth + 1, nodes))
                    .collect::<Result<_>>()?;
                Ok(format!(
                    "({})",
                    parts.join(if all { " AND " } else { " OR " })
                ))
            }
            Self::Compare { field, op, value } => {
                let (column, text) = field.sql();
                if matches!(op, Operator::Missing) {
                    return Ok(format!("({column} IS NULL OR CAST({column} AS TEXT)='')"));
                }
                let column = if text {
                    format!("unicode_lower({column})")
                } else {
                    column.into()
                };
                if text {
                    let v = value
                        .as_str()
                        .ok_or_else(|| anyhow::anyhow!("Text rule needs a string"))?;
                    ensure!(v.len() <= 4096, "Rule text too long");
                    let v = v.to_lowercase();
                    values.push(Value::Text(if matches!(op, Operator::Contains) {
                        format!(
                            "%{}%",
                            v.replace('!', "!!").replace('%', "!%").replace('_', "!_")
                        )
                    } else {
                        v
                    }));
                } else {
                    ensure!(
                        !matches!(op, Operator::Contains),
                        "Contains needs a text field"
                    );
                    values.push(Value::Real(
                        value
                            .as_f64()
                            .filter(|v| v.is_finite())
                            .ok_or_else(|| anyhow::anyhow!("Numeric rule needs a finite number"))?,
                    ));
                }
                let operator = match op {
                    Operator::Eq => "=",
                    Operator::Ne => "!=",
                    Operator::Contains => "LIKE",
                    Operator::Gt => ">",
                    Operator::Ge => ">=",
                    Operator::Lt => "<",
                    Operator::Le => "<=",
                    Operator::Missing => unreachable!(),
                };
                Ok(format!(
                    "{column} {operator} ?{}{}",
                    values.len(),
                    if matches!(op, Operator::Contains) {
                        " ESCAPE '!'"
                    } else {
                        ""
                    }
                ))
            }
        }
    }
}
impl Library {
    pub fn smart_tracks(&self, definition: &SmartDefinition) -> Result<Vec<Track>> {
        ensure!(
            (1..=100_000).contains(&definition.limit),
            "Playlist limit must be 1–100000"
        );
        let mut values = vec![];
        let sql = definition.rule.compile(&mut values, 0, &mut 0)?;
        let ids: HashSet<i64> = self.connection.prepare(&format!("SELECT t.id FROM tracks t JOIN track_stats s ON s.track_id=t.id WHERE {sql} ORDER BY s.added_at DESC,t.id LIMIT {}",definition.limit))?.query_map(params_from_iter(values),|r|r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(self
            .tracks("")?
            .into_iter()
            .filter(|t| ids.contains(&t.id))
            .collect())
    }
    pub fn save_smart_playlist(&mut self, name: &str, definition: &SmartDefinition) -> Result<i64> {
        self.smart_tracks(definition)?;
        ensure!(!name.trim().is_empty(), "Playlist needs a name");
        let tx = self.connection.transaction()?;
        tx.execute("INSERT INTO playlists(name) VALUES(?1)", [name.trim()])?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO smart_playlists VALUES(?1,?2)",
            params![id, serde_json::to_string(definition)?],
        )?;
        tx.commit()?;
        Ok(id)
    }
    pub fn rate(&self, id: i64, rating: u8) -> Result<()> {
        ensure!(rating <= 5, "Rating must be 0–5");
        ensure!(
            self.connection.execute(
                "UPDATE track_stats SET rating=?1 WHERE track_id=?2",
                params![rating, id]
            )? == 1,
            "Unknown track"
        );
        Ok(())
    }
    pub fn record_play(&self, id: i64, skipped: bool) -> Result<()> {
        self.connection.execute(if skipped { "UPDATE track_stats SET skip_count=skip_count+1 WHERE track_id=?1" } else { "UPDATE track_stats SET play_count=play_count+1,last_played=unixepoch() WHERE track_id=?1" },[id])?;
        Ok(())
    }
    /// Probable duplicates by normalized title/artist and duration rounded to a second.
    /// This deliberately does not claim content identity.
    pub fn duplicates(&self) -> Result<Vec<Vec<Track>>> {
        let mut groups = std::collections::BTreeMap::<_, Vec<Track>>::new();
        for t in self.tracks("")? {
            groups
                .entry((
                    t.title.trim().to_lowercase(),
                    t.artist.trim().to_lowercase(),
                    t.duration.round() as u64,
                ))
                .or_default()
                .push(t);
        }
        Ok(groups.into_values().filter(|g| g.len() > 1).collect())
    }
    pub fn auto_dj(
        &self,
        definition: &SmartDefinition,
        excluded: &[i64],
        count: usize,
    ) -> Result<Vec<Track>> {
        ensure!((1..=100).contains(&count), "Auto-DJ batch must be 1–100");
        let mut tracks = self.smart_tracks(definition)?;
        tracks.retain(|t| !excluded.contains(&t.id));
        let random: Vec<i64> = self
            .connection
            .prepare("SELECT id FROM tracks ORDER BY random()")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let order: std::collections::HashMap<_, _> = random
            .into_iter()
            .enumerate()
            .map(|(n, id)| (id, n))
            .collect();
        tracks.sort_by_key(|t| order.get(&t.id).copied().unwrap_or(usize::MAX));
        tracks.truncate(count);
        Ok(tracks)
    }
}
