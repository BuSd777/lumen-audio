//! App integration for online sources and explicit, previewed library operations.
use super::*;
use player_library::{
    online::{self, OnlineLibrary},
    scrobble::{self, Scrobbler},
    storage, sync,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
pub struct Services {
    pub online: Mutex<OnlineLibrary>,
    pub scrobbler: Mutex<Scrobbler>,
    pub remote: crate::remote::Remote,
    sync_plan: Mutex<Option<sync::SyncPlan>>,
    downloading: Mutex<HashSet<i64>>,
}
impl Services {
    pub fn open(data: &std::path::Path) -> Result<Self> {
        Ok(Self {
            online: Mutex::new(storage::load(&data.join("online-library.json"))?),
            scrobbler: Mutex::new(Scrobbler::open(data)?),
            remote: crate::remote::Remote::open(data)?,
            sync_plan: Mutex::new(None),
            downloading: Mutex::new(HashSet::new()),
        })
    }
}
fn persist_online(app: &tauri::AppHandle, online: &OnlineLibrary) -> CommandResult<()> {
    storage::save(
        &app.state::<AppState>().data.join("online-library.json"),
        online,
    )
    .map_err(error)
}
#[tauri::command]
pub fn online_library(services: State<Services>) -> OnlineLibrary {
    services.online.lock().unwrap().clone()
}
#[tauri::command]
pub async fn radio_add(name: String, address: String, app: tauri::AppHandle) -> CommandResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let address = online::url(&address).map_err(error)?;
        let is_playlist = std::path::Path::new(address.path())
            .extension()
            .is_some_and(|v| {
                ["m3u", "m3u8", "pls"]
                    .iter()
                    .any(|ext| v.eq_ignore_ascii_case(ext))
            });
        let entries = if is_playlist {
            let (text, base) = online::fetch_text(address.as_str()).map_err(error)?;
            online::parse_playlist(&text, &base).map_err(error)?
        } else {
            vec![(name, address.to_string())]
        };
        let services = app.state::<Services>();
        let mut library = services.online.lock().unwrap();
        for (name, address) in entries {
            library.add_station(&name, &address).map_err(error)?;
        }
        persist_online(&app, &library)
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn radio_import(ui_locale: Option<String>, app: tauri::AppHandle) -> CommandResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .add_filter(
                crate::ui_text(ui_locale.as_deref(), "Radio playlists", "Плейлисты радио"),
                &["m3u", "m3u8", "pls"],
            )
            .blocking_pick_file()
        else {
            return Ok(());
        };
        let path = file.into_path().map_err(error)?;
        ensure_command(
            path.metadata().map_err(error)?.len() <= 4_000_000,
            "Плейлист больше 4 MB",
        )?;
        let text = std::fs::read_to_string(&path).map_err(error)?;
        let base = reqwest_url_from_file(&path)?;
        let entries = online::parse_playlist(&text, &base).map_err(error)?;
        let services = app.state::<Services>();
        let mut library = services.online.lock().unwrap();
        for (name, address) in entries {
            library.add_station(&name, &address).map_err(error)?;
        }
        persist_online(&app, &library)
    })
    .await
    .map_err(error)?
}
fn reqwest_url_from_file(path: &std::path::Path) -> CommandResult<player_library::online::HttpUrl> {
    player_library::online::HttpUrl::from_file_path(path)
        .map_err(|_| "Некорректный путь плейлиста".into())
}
fn ensure_command(ok: bool, message: &str) -> CommandResult<()> {
    if ok { Ok(()) } else { Err(message.into()) }
}
#[tauri::command]
pub fn radio_favorite(id: i64, value: bool, app: tauri::AppHandle) -> CommandResult<()> {
    let services = app.state::<Services>();
    let mut library = services.online.lock().unwrap();
    let station = library
        .stations
        .iter_mut()
        .find(|s| s.id == id)
        .ok_or("Радиостанция не найдена")?;
    station.favorite = value;
    persist_online(&app, &library)
}
#[tauri::command]
pub fn online_remove(id: i64, app: tauri::AppHandle) -> CommandResult<()> {
    let services = app.state::<Services>();
    let mut library = services.online.lock().unwrap();
    library.stations.retain(|s| s.id != id);
    library.subscriptions.retain(|s| s.id != id);
    // Downloaded episodes and their bookmarks remain available after unsubscribe.
    persist_online(&app, &library)
}
#[tauri::command]
pub async fn podcast_subscribe(address: String, app: tauri::AppHandle) -> CommandResult<i64> {
    tauri::async_runtime::spawn_blocking(move || {
        let (text, base) = online::fetch_text(&address).map_err(error)?;
        let services = app.state::<Services>();
        let mut library = services.online.lock().unwrap();
        let id = library.merge_feed(&address, &text, &base).map_err(error)?;
        persist_online(&app, &library)?;
        Ok(id)
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn podcast_refresh(id: i64, app: tauri::AppHandle) -> CommandResult<()> {
    let address = app
        .state::<Services>()
        .online
        .lock()
        .unwrap()
        .subscriptions
        .iter()
        .find(|s| s.id == id)
        .ok_or("Подписка не найдена")?
        .url
        .clone();
    podcast_subscribe(address, app).await?;
    Ok(())
}
fn station_track(station: &online::Station) -> Track {
    Track {
        id: station.id,
        path: station.url.clone(),
        title: station.name.clone(),
        artist: "Интернет-радио".into(),
        album: "Прямой эфир".into(),
        album_artist: "Интернет-радио".into(),
        track_number: 0,
        disc: 1,
        year: None,
        duration: 0.,
        sample_rate: 0,
        bit_depth: None,
        channels: 2,
        format: "HTTP / Icecast".into(),
        artwork: None,
        accent: [91, 132, 155],
        lyrics: None,
        replay_gain: Default::default(),
        favorite: station.favorite,
        genre: String::new(),
        bitrate: 0,
        rating: 0,
        play_count: 0,
        skip_count: 0,
        added_at: 0,
        last_played: None,
        cue: None,
    }
}
#[tauri::command]
pub async fn online_play(id: i64, app: tauri::AppHandle) -> CommandResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let services = app.state::<Services>();
        let state = app.state::<AppState>();
        checkpoint(&state, &services).map_err(error)?;
        let station = services
            .online
            .lock()
            .unwrap()
            .stations
            .iter()
            .find(|s| s.id == id)
            .cloned();
        let (track, position) = if let Some(station) = station {
            (station_track(&station), 0.)
        } else {
            let episode = services
                .online
                .lock()
                .unwrap()
                .episodes
                .iter()
                .find(|e| e.id == id)
                .cloned()
                .ok_or("Эпизод не найден")?;
            let path = if let Some(path) = episode
                .downloaded
                .as_ref()
                .filter(|p| p.is_file() && p.starts_with(state.data.join("podcasts")))
            {
                path.clone()
            } else {
                ensure_command(
                    services.downloading.lock().unwrap().insert(id),
                    "Эпизод уже загружается",
                )?;
                let downloaded = online::download_episode(&episode, &state.data);
                services.downloading.lock().unwrap().remove(&id);
                downloaded.map_err(error)?
            };
            let mut track = player_library::read_track(&path, &state.data.join("cover-cache"))
                .map_err(error)?;
            let mut library = services.online.lock().unwrap();
            track.id = id;
            track.title = episode.title;
            track.artist = library
                .subscriptions
                .iter()
                .find(|s| s.id == episode.subscription)
                .map_or("Подкаст", |s| s.title.as_str())
                .to_string();
            track.album = track.artist.clone();
            track.album_artist = track.artist.clone();
            if let Some(saved) = library.episodes.iter_mut().find(|e| e.id == id) {
                saved.downloaded = Some(path);
                saved.duration = track.duration;
            }
            persist_online(&app, &library)?;
            let position = if episode.position >= track.duration - 1. {
                0.
            } else {
                episode.position.max(0.)
            };
            (track, position)
        };
        state
            .engine
            .load(vec![track.queued()], 0, position)
            .map_err(error)?;
        *state.queue.lock().unwrap() = vec![track.clone()];
        state.statistics_generation.fetch_add(1, Ordering::Relaxed);
        state.engine.set_playing(true);
        app.emit("queue-changed", vec![track]).map_err(error)?;
        Ok(())
    })
    .await
    .map_err(error)?
}
pub fn checkpoint(state: &AppState, services: &Services) -> Result<()> {
    let status = state.engine.status();
    let id = state.queue.lock().unwrap().get(status.index).map(|t| t.id);
    if let Some(id) = id.filter(|id| *id < 0) {
        let mut library = services.online.lock().unwrap();
        if library.checkpoint(id, status.position) {
            storage::save(&state.data.join("online-library.json"), &*library)?;
        }
    }
    Ok(())
}
#[derive(Serialize)]
pub struct ConnectionsStatus {
    pub scrobble: scrobble::Status,
    pub remote: crate::remote::PublicStatus,
}
#[tauri::command]
pub fn connections_status(services: State<Services>) -> ConnectionsStatus {
    ConnectionsStatus {
        scrobble: services.scrobbler.lock().unwrap().status(),
        remote: services.remote.status(),
    }
}
#[tauri::command]
pub fn scrobble_configure(
    credentials: scrobble::Credentials,
    app: tauri::AppHandle,
) -> CommandResult<()> {
    app.state::<Services>()
        .scrobbler
        .lock()
        .unwrap()
        .configure(credentials, &app.state::<AppState>().data)
        .map_err(error)
}
#[tauri::command]
pub fn scrobble_forget(app: tauri::AppHandle) -> CommandResult<()> {
    app.state::<Services>()
        .scrobbler
        .lock()
        .unwrap()
        .forget(&app.state::<AppState>().data)
        .map_err(error)
}
#[tauri::command]
pub fn scrobble_retry(services: State<Services>) -> CommandResult<()> {
    services.scrobbler.lock().unwrap().retry().map_err(error)
}
#[tauri::command]
pub async fn duplicate_report(
    by_hash: bool,
    app: tauri::AppHandle,
) -> CommandResult<player_library::duplicates::Report> {
    let tracks = app
        .state::<AppState>()
        .library
        .lock()
        .unwrap()
        .tracks("")
        .map_err(error)?;
    tauri::async_runtime::spawn_blocking(move || player_library::duplicates::find(&tracks, by_hash))
        .await
        .map_err(error)
}
#[tauri::command]
pub fn organize_history(
    state: State<AppState>,
) -> CommandResult<Vec<player_library::organize::JournalEntry>> {
    state
        .library
        .lock()
        .unwrap()
        .organize_history()
        .map_err(error)
}
#[tauri::command]
pub async fn organize_undo(id: i64, app: tauri::AppHandle) -> CommandResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        ensure_command(
            !state.engine.status().playing,
            "Поставьте воспроизведение на паузу перед Undo",
        )?;
        state
            .library
            .lock()
            .unwrap()
            .organize_undo(id)
            .map_err(error)?;
        parity::refresh_queue(&app)?;
        let _ = app.emit("library-changed", ());
        Ok(())
    })
    .await
    .map_err(error)?
}
#[derive(Deserialize)]
pub struct SyncRequest {
    pub ids: Vec<i64>,
    pub name: String,
    pub profile: String,
}
#[tauri::command]
pub async fn device_sync_preview(
    ui_locale: Option<String>,
    request: SyncRequest,
    app: tauri::AppHandle,
) -> CommandResult<Option<sync::SyncPlan>> {
    tauri::async_runtime::spawn_blocking(move || {
        let services = app.state::<Services>();
        *services.sync_plan.lock().unwrap() = None;
        let Some(folder) = app
            .dialog()
            .file()
            .set_title(crate::ui_text(
                ui_locale.as_deref(),
                "Mounted Android / removable drive · dry run",
                "Смонтированный Android / сменный диск · dry-run",
            ))
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let tracks = app
            .state::<AppState>()
            .library
            .lock()
            .unwrap()
            .tracks("")
            .map_err(error)?;
        let selected = request
            .ids
            .iter()
            .map(|id| {
                tracks
                    .iter()
                    .find(|t| t.id == *id)
                    .cloned()
                    .ok_or_else(|| "Трек больше не доступен".to_string())
            })
            .collect::<CommandResult<Vec<_>>>()?;
        let plan = sync::preview(
            &selected,
            &folder.into_path().map_err(error)?,
            &request.name,
            &request.profile,
        )
        .map_err(error)?;
        let response =
            serde_json::from_value(serde_json::to_value(&plan).map_err(error)?).map_err(error)?;
        *services.sync_plan.lock().unwrap() = Some(plan);
        Ok(Some(response))
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn device_sync_apply(
    plan_id: String,
    app: tauri::AppHandle,
) -> CommandResult<sync::SyncReport> {
    tauri::async_runtime::spawn_blocking(move || {
        let services = app.state::<Services>();
        let plan = services
            .sync_plan
            .lock()
            .unwrap()
            .take()
            .ok_or("Повторите dry-run предпросмотр")?;
        ensure_command(plan.id == plan_id, "План устарел; повторите предпросмотр")?;
        sync::apply(&plan).map_err(error)
    })
    .await
    .map_err(error)?
}
pub fn start(app: tauri::AppHandle) {
    if let Err(e) = app.state::<Services>().remote.start(&app) {
        app.state::<Services>().remote.set_error(&e.to_string());
    }
    let observer = app.clone();
    std::thread::spawn(move || {
        let mut key = None;
        let mut rendered = 0;
        let mut listened = 0.;
        let mut submitted = false;
        let mut started = 0;
        let mut tick = 0;
        while observer.state::<AppState>().running.load(Ordering::Relaxed) {
            let state = observer.state::<AppState>();
            let services = observer.state::<Services>();
            let status = state.engine.status();
            let track = state.queue.lock().unwrap().get(status.index).cloned();
            let current = track.as_ref().map(|t| {
                (
                    t.id,
                    status.index,
                    state.statistics_generation.load(Ordering::Relaxed),
                )
            });
            if current != key {
                listened = 0.;
                submitted = false;
                started = storage::now();
                key = current;
                rendered = status.rendered_frames;
            }
            let delta = status.rendered_frames.saturating_sub(rendered) as f64
                / status.sample_rate.max(1) as f64;
            rendered = status.rendered_frames;
            if status.playing && !status.buffering {
                listened += delta.min(1.);
            }
            if let Some(track) = track
                && track.id > 0
                && !submitted
                && scrobble::eligible(track.duration, listened)
            {
                match services.scrobbler.lock().unwrap().enqueue(&track, started) {
                    Ok(_) => submitted = true,
                    Err(_) => {
                        let _ = observer.emit(
                            "service-notice",
                            "Не удалось сохранить скроббл; проверьте доступность каталога данных",
                        );
                    }
                }
            }
            if tick % 8 == 0 {
                let _ = checkpoint(&state, &services);
            }
            tick += 1;
            std::thread::sleep(Duration::from_millis(500));
        }
    });
    std::thread::spawn(move || {
        while app.state::<AppState>().running.load(Ordering::Relaxed) {
            let submission = app.state::<Services>().scrobbler.lock().unwrap().prepare();
            if let Some(submission) = submission {
                let delivery = submission.send();
                let _ = app
                    .state::<Services>()
                    .scrobbler
                    .lock()
                    .unwrap()
                    .commit(delivery);
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}
