use super::*;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Startup {
    #[default]
    Nothing,
    Resume,
    RestorePosition,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Session {
    ids: Vec<i64>,
    index: usize,
    position: f64,
}
pub fn save(state: &AppState) -> Result<()> {
    static IO: Mutex<()> = Mutex::new(());
    let _io = IO.lock().unwrap();
    let status = state.engine.status();
    let session = Session {
        ids: state.queue.lock().unwrap().iter().map(|t| t.id).collect(),
        index: status.index,
        position: status.position,
    };
    let temp = state.data.join("session.json.tmp");
    std::fs::write(&temp, serde_json::to_vec(&session)?)?;
    std::fs::rename(temp, state.data.join("session.json"))?;
    Ok(())
}
fn plan(
    session: &Session,
    available: &[Track],
    mode: Startup,
) -> Option<(Vec<i64>, usize, f64, bool)> {
    if mode == Startup::Nothing {
        return None;
    }
    let mut ids = vec![];
    let mut index = 0;
    for (i, id) in session.ids.iter().enumerate() {
        if available.iter().any(|t| t.id == *id) {
            if i <= session.index {
                index = ids.len();
            }
            ids.push(*id);
        }
    }
    if ids.is_empty() {
        return None;
    }
    let same_track = session.ids.get(session.index) == ids.get(index);
    let position = if mode == Startup::RestorePosition && same_track && session.position.is_finite()
    {
        session.position.max(0.)
    } else {
        0.
    };
    let duration = available
        .iter()
        .find(|t| Some(&t.id) == ids.get(index))
        .map_or(0., |t| t.duration);
    Some((
        ids,
        index,
        position.min((duration - 0.05).max(0.)),
        mode == Startup::Resume,
    ))
}
pub fn restore(app: &tauri::AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    let Ok(bytes) = std::fs::read(state.data.join("session.json")) else {
        return Ok(());
    };
    let session: Session = serde_json::from_slice(&bytes)?;
    let available = state.library.lock().unwrap().tracks("")?;
    let mode = state.preferences.lock().unwrap().startup;
    if let Some((ids, index, position, playing)) = plan(&session, &available, mode) {
        set_queue_inner(app, &ids, index, position, playing)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn available() -> (tempfile::TempDir, Vec<Track>) {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("music");
        std::fs::create_dir(&source).unwrap();
        std::fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../crates/player-audio/tests/fixtures/tone.wav"),
            source.join("test.wav"),
        )
        .unwrap();
        let mut library =
            Library::open(&root.path().join("library.db"), &root.path().join("covers")).unwrap();
        library.scan(&source).unwrap();
        let tracks = library.tracks("").unwrap();
        (root, tracks)
    }
    #[test]
    fn resume_and_restore_preserve_duplicates_and_bound_positions() {
        let (_root, tracks) = available();
        let id = tracks[0].id;
        let session = Session {
            ids: vec![id, -99, id],
            index: 2,
            position: 0.1,
        };
        let (ids, index, position, playing) =
            plan(&session, &tracks, Startup::RestorePosition).unwrap();
        assert_eq!(ids, vec![id, id]);
        assert_eq!(index, 1);
        assert_eq!(position, 0.1);
        assert!(!playing);
        let (_, _, position, playing) = plan(&session, &tracks, Startup::Resume).unwrap();
        assert_eq!(position, 0.);
        assert!(playing);
        let missing = Session {
            index: 1,
            ..session
        };
        assert_eq!(
            plan(&missing, &tracks, Startup::RestorePosition).unwrap().2,
            0.
        );
        let excessive = Session {
            ids: vec![id],
            index: 0,
            position: 100000.,
        };
        let restored = plan(&excessive, &tracks, Startup::RestorePosition).unwrap();
        assert!(restored.2 < tracks[0].duration);
        let invalid = Session {
            position: f64::NAN,
            ..excessive
        };
        assert_eq!(
            plan(&invalid, &tracks, Startup::RestorePosition).unwrap().2,
            0.
        );
    }
    #[test]
    fn no_startup_and_missing_library_never_start_audio() {
        let session = Session {
            ids: vec![9, 9, 10],
            index: 1,
            position: 25.,
        };
        assert!(plan(&session, &[], Startup::Nothing).is_none());
        assert!(plan(&session, &[], Startup::Resume).is_none());
    }
}
