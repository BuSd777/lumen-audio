#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_paths;
mod asio;
mod audio_tools;
mod demo;
mod diagnostics;
mod mini;
mod parity;
mod remote;
mod services;
mod session;
mod shortcuts;
mod smoke;
mod typography;
#[cfg(target_os = "windows")]
mod windows;
use anyhow::{Context, Result, ensure};
use player_audio::{
    dsp::{DspSettings, response_db},
    engine::{Engine, PlaybackStatus},
};
use player_library::{Library, ScanReport, Track};
use serde::Serialize;
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

struct AppState {
    library: Mutex<Library>,
    engine: Engine,
    queue: Mutex<Vec<Track>>,
    settings: Mutex<DspSettings>,
    data: PathBuf,
    portable: bool,
    native_effect: Mutex<String>,
    media: Mutex<Option<MediaControls>>,
    running: Arc<AtomicBool>,
    preferences: Mutex<parity::Preferences>,
    watch_status: Mutex<String>,
    hotkey_status: Mutex<String>,
    statistics_generation: std::sync::atomic::AtomicU64,
}
type CommandResult<T> = std::result::Result<T, String>;
fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
#[derive(Serialize)]
struct Bootstrap {
    tracks: Vec<Track>,
    queue: Vec<Track>,
    folders: Vec<String>,
    playlists: Vec<player_library::Playlist>,
    settings: DspSettings,
    status: PlaybackStatus,
    devices: Vec<player_audio::engine::DeviceInfo>,
    native_effect: String,
    preferences: parity::Preferences,
    watch_status: String,
    hotkey_status: String,
    data_directory: String,
    portable: bool,
}
#[tauri::command]
fn bootstrap(state: State<AppState>) -> CommandResult<Bootstrap> {
    let library = state.library.lock().unwrap();
    Ok(Bootstrap {
        tracks: library.tracks("").map_err(error)?,
        queue: state.queue.lock().unwrap().clone(),
        folders: library.folders().map_err(error)?,
        playlists: library.playlists().map_err(error)?,
        settings: state.settings.lock().unwrap().clone(),
        status: state.engine.status(),
        devices: player_audio::engine::devices().unwrap_or_default(),
        native_effect: state.native_effect.lock().unwrap().clone(),
        preferences: state.preferences.lock().unwrap().clone(),
        watch_status: state.watch_status.lock().unwrap().clone(),
        hotkey_status: state.hotkey_status.lock().unwrap().clone(),
        data_directory: state.data.to_string_lossy().into_owned(),
        portable: state.portable,
    })
}
// Native picker captions follow the frontend preference; omitted/unknown locale defaults to English.
fn ui_text(locale: Option<&str>, english: &'static str, russian: &'static str) -> &'static str {
    if locale == Some("ru") {
        russian
    } else {
        english
    }
}
#[tauri::command]
fn get_status(state: State<AppState>) -> PlaybackStatus {
    state.engine.status()
}
#[tauri::command]
fn search_tracks(query: String, state: State<AppState>) -> CommandResult<Vec<Track>> {
    state.library.lock().unwrap().tracks(&query).map_err(error)
}
#[tauri::command]
fn cover(name: String, state: State<AppState>) -> CommandResult<tauri::ipc::Response> {
    Ok(tauri::ipc::Response::new(
        state.library.lock().unwrap().cover(&name).map_err(error)?,
    ))
}
#[tauri::command]
async fn add_folder(
    ui_locale: Option<String>,
    app: tauri::AppHandle,
) -> CommandResult<Option<ScanReport>> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = app
            .dialog()
            .file()
            .set_title(crate::ui_text(
                ui_locale.as_deref(),
                "Choose a music folder",
                "Выберите папку с музыкой",
            ))
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(error)?;
        let report = app
            .state::<AppState>()
            .library
            .lock()
            .unwrap()
            .scan(&path)
            .map_err(error)?;
        let _ = app.emit("library-changed", ());
        Ok(Some(report))
    })
    .await
    .map_err(error)?
}
#[tauri::command]
async fn rescan(app: tauri::AppHandle) -> CommandResult<ScanReport> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut lib = state.library.lock().unwrap();
        let folders = lib.folders().map_err(error)?;
        let mut report = ScanReport::default();
        for folder in folders {
            match lib.scan(std::path::Path::new(&folder)) {
                Ok(r) => {
                    report.indexed += r.indexed;
                    report.unchanged += r.unchanged;
                    report.removed += r.removed;
                    report.errors.extend(r.errors);
                }
                Err(e) => report.errors.push(format!("{folder}: {e}")),
            }
        }
        let _ = app.emit("library-changed", ());
        Ok(report)
    })
    .await
    .map_err(error)?
}
#[tauri::command]
async fn load_demo(app: tauri::AppHandle) -> CommandResult<ScanReport> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let folder = state.data.join("demo-signals");
        demo::create(&folder).map_err(error)?;
        let report = state.library.lock().unwrap().scan(&folder).map_err(error)?;
        let _ = app.emit("library-changed", ());
        Ok(report)
    })
    .await
    .map_err(error)?
}
fn set_queue_inner(
    app: &tauri::AppHandle,
    ids: &[i64],
    index: usize,
    position: f64,
    playing: bool,
) -> Result<()> {
    let state = app.state::<AppState>();
    services::checkpoint(&state, &app.state::<services::Services>())?;
    let tracks = state.library.lock().unwrap().tracks("")?;
    let queue: Vec<Track> = ids
        .iter()
        .map(|id| {
            tracks
                .iter()
                .find(|t| t.id == *id)
                .cloned()
                .context("Track no longer in library")
        })
        .collect::<Result<_>>()?;
    ensure!(index < queue.len(), "Выберите трек");
    state
        .engine
        .load(queue.iter().map(Track::queued).collect(), index, position)?;
    *state.queue.lock().unwrap() = queue.clone();
    state.engine.set_playing(playing);
    app.emit("queue-changed", &queue)?;
    Ok(())
}
#[tauri::command]
fn play_tracks(ids: Vec<i64>, index: usize, app: tauri::AppHandle) -> CommandResult<()> {
    set_queue_inner(&app, &ids, index, 0., true).map_err(error)?;
    app.state::<AppState>()
        .statistics_generation
        .fetch_add(1, Ordering::Relaxed);
    Ok(())
}
#[tauri::command]
fn edit_queue(ids: Vec<i64>, index: usize, app: tauri::AppHandle) -> CommandResult<()> {
    let s = app.state::<AppState>().engine.status();
    set_queue_inner(&app, &ids, index, s.position, s.playing).map_err(error)
}
fn transport_inner(action: &str, app: &tauri::AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    let status = state.engine.status();
    match action {
        "toggle" => state.engine.set_playing(!status.playing),
        "play" => state.engine.set_playing(true),
        "pause" => state.engine.set_playing(false),
        "next" | "previous" => {
            let queue = state.queue.lock().unwrap().clone();
            if queue.is_empty() {
                return Ok(());
            }
            if action == "next"
                && let Some(t) = queue.get(status.index)
            {
                state.library.lock().unwrap().record_play(t.id, true)?;
            }
            let index = if action == "next" {
                (status.index + 1) % queue.len()
            } else if status.position > 3. {
                status.index
            } else {
                status.index.saturating_sub(1)
            };
            state
                .engine
                .load(queue.iter().map(Track::queued).collect(), index, 0.)?;
            state.engine.set_playing(true);
            state.statistics_generation.fetch_add(1, Ordering::Relaxed);
        }
        _ => anyhow::bail!("Unknown transport action"),
    }
    Ok(())
}
#[tauri::command]
fn transport(action: String, app: tauri::AppHandle) -> CommandResult<()> {
    transport_inner(&action, &app).map_err(error)
}
#[tauri::command]
fn seek(position: f64, state: State<AppState>) -> CommandResult<()> {
    let status = state.engine.status();
    let queue = state.queue.lock().unwrap();
    let track = queue.get(status.index).ok_or("Очередь пуста")?;
    if track.duration <= 0. {
        return Err("Прямой эфир не поддерживает перемотку".into());
    }
    if !position.is_finite() {
        return Err("Invalid seek".into());
    }
    state
        .engine
        .load(
            queue.iter().map(Track::queued).collect(),
            status.index,
            position.clamp(0., (track.duration - 0.02).max(0.)),
        )
        .map_err(error)
}
#[tauri::command]
fn set_dsp(settings: DspSettings, app: tauri::AppHandle) -> CommandResult<()> {
    let state = app.state::<AppState>();
    state.engine.set_dsp(&settings).map_err(error)?;
    std::fs::write(
        state.data.join("dsp.json"),
        serde_json::to_vec_pretty(&settings).map_err(error)?,
    )
    .map_err(error)?;
    *state.settings.lock().unwrap() = settings.clone();
    let _ = app.emit("dsp-changed", &settings);
    Ok(())
}
#[tauri::command]
fn eq_response(settings: DspSettings, state: State<AppState>) -> CommandResult<Vec<f32>> {
    settings.validate().map_err(error)?;
    let rate = state.engine.status().sample_rate as f32;
    Ok((0..256)
        .map(|i| response_db(&settings, rate, 20. * 1000_f32.powf(i as f32 / 255.)))
        .collect())
}
#[tauri::command]
fn select_device(id: Option<String>, state: State<AppState>) -> CommandResult<()> {
    state.engine.set_device(id).map_err(error)?;
    Ok(())
}
#[tauri::command]
fn favorite(id: i64, value: bool, app: tauri::AppHandle) -> CommandResult<()> {
    app.state::<AppState>()
        .library
        .lock()
        .unwrap()
        .favorite(id, value)
        .map_err(error)?;
    let _ = app.emit("library-changed", ());
    Ok(())
}
#[tauri::command]
fn save_playlist(name: String, ids: Vec<i64>, app: tauri::AppHandle) -> CommandResult<i64> {
    let id = app
        .state::<AppState>()
        .library
        .lock()
        .unwrap()
        .save_playlist(&name, &ids)
        .map_err(error)?;
    let _ = app.emit("library-changed", ());
    Ok(id)
}
#[tauri::command]
async fn import_file(
    ui_locale: Option<String>,
    app: tauri::AppHandle,
) -> CommandResult<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .set_title(crate::ui_text(
                ui_locale.as_deref(),
                "Import preset or playlist",
                "Импорт пресета или плейлиста",
            ))
            .add_filter(
                "EQ / Playlist / CUE",
                &["sde", "ini", "txt", "json", "m3u", "m3u8", "pls", "cue"],
            )
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = file.into_path().map_err(error)?;
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        if matches!(ext.as_str(), "sde" | "ini" | "txt" | "json") {
            let mut settings = player_library::import::import_eq(&path).map_err(error)?;
            let state = app.state::<AppState>();
            settings.volume = state.settings.lock().unwrap().volume;
            set_dsp(settings, app.clone())?;
            Ok(Some("Пресет импортирован".into()))
        } else if ext == "cue" {
            let report = app
                .state::<AppState>()
                .library
                .lock()
                .unwrap()
                .index_files(&[path])
                .map_err(error)?;
            if !report.errors.is_empty() {
                return Err(report.errors.join("\n"));
            }
            let _ = app.emit("library-changed", ());
            Ok(Some(format!("CUE: {} виртуальных треков", report.indexed)))
        } else {
            let paths = player_library::import::playlist_paths(&path).map_err(error)?;
            let state = app.state::<AppState>();
            let mut lib = state.library.lock().unwrap();
            let report = lib.index_files(&paths).map_err(error)?;
            if !report.errors.is_empty() {
                return Err(report.errors.join("\n"));
            }
            let tracks = lib.tracks("").map_err(error)?;
            let ids: Vec<_> = paths
                .iter()
                .filter_map(|p| {
                    tracks
                        .iter()
                        .find(|t| std::path::Path::new(&t.path) == p)
                        .map(|t| t.id)
                })
                .collect();
            if ids.is_empty() {
                return Err("No indexed local tracks in playlist".into());
            }
            lib.save_playlist(
                &path.file_stem().unwrap_or_default().to_string_lossy(),
                &ids,
            )
            .map_err(error)?;
            let _ = app.emit("library-changed", ());
            Ok(Some(format!("Импортировано {} треков", ids.len())))
        }
    })
    .await
    .map_err(error)?
}
fn apply_backdrop(window: &tauri::WebviewWindow) -> String {
    // Native full-window backdrops fill the transparent margin outside the CSS
    // capsule. In particular, Acrylic/Mica and a DWM shadow restore a white
    // rectangular surface on Windows. Mini paints only its clipped CSS glass.
    if window.label() == "mini" {
        #[cfg(target_os = "windows")]
        {
            let _ = window.set_shadow(false);
            if let Ok(hwnd) = window.hwnd()
                && let Err(result) = windows::transparent_mini_frame(hwnd.0)
            {
                log::warn!("Mini DWM attributes unavailable: HRESULT {result:#010x}");
            }
        }
        return "CSS Glass · transparent Mini".into();
    }
    #[cfg(target_os = "macos")]
    {
        use window_vibrancy::{
            LiquidGlassOptions, NSGlassEffectViewStyle, NSVisualEffectMaterial,
            NSVisualEffectState, apply_liquid_glass, apply_vibrancy,
        };
        if apply_liquid_glass(
            window,
            LiquidGlassOptions::new(NSGlassEffectViewStyle::Regular).radius(20.),
        )
        .is_ok()
        {
            return "NSGlassEffectView".into();
        }
        if apply_vibrancy(
            window,
            NSVisualEffectMaterial::HudWindow,
            Some(NSVisualEffectState::Active),
            Some(20.),
        )
        .is_ok()
        {
            return "NSVisualEffectView".into();
        }
    }
    #[cfg(target_os = "windows")]
    {
        // The main window keeps its native caption controls and backdrop.
        let _ = window.set_shadow(true);
        if let Ok(hwnd) = window.hwnd()
            && let Err(result) = windows::round_corners(hwnd.0)
        {
            log::warn!("Windows rounded corners unavailable: HRESULT {result:#010x}");
        }
        if window_vibrancy::apply_acrylic(window, Some((22, 26, 38, 175))).is_ok() {
            return "Windows Acrylic".into();
        }
        if window_vibrancy::apply_mica(window, Some(true)).is_ok() {
            return "Windows Mica".into();
        }
    }
    "CSS Glass".into()
}
fn setup_media(app: &tauri::AppHandle) {
    #[cfg(target_os = "windows")]
    let hwnd = app
        .get_webview_window("main")
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as _);
    #[cfg(not(target_os = "windows"))]
    let hwnd = None;
    let Ok(mut controls) = MediaControls::new(PlatformConfig {
        dbus_name: "lumen_audio",
        display_name: "Lumen Audio",
        hwnd,
    }) else {
        return;
    };
    let handle = app.clone();
    if controls
        .attach(move |event| {
            let app = handle.clone();
            let callback_app = app.clone();
            let _ = app.run_on_main_thread(move || {
                let action = match event {
                    MediaControlEvent::Play => Some("play"),
                    MediaControlEvent::Pause | MediaControlEvent::Stop => Some("pause"),
                    MediaControlEvent::Toggle => Some("toggle"),
                    MediaControlEvent::Next => Some("next"),
                    MediaControlEvent::Previous => Some("previous"),
                    _ => None,
                };
                if let Some(action) = action {
                    let _ = transport_inner(action, &callback_app);
                } else if let MediaControlEvent::SetPosition(p) = event {
                    let _ = seek(p.0.as_secs_f64(), callback_app.state::<AppState>());
                }
            });
        })
        .is_ok()
    {
        *app.state::<AppState>().media.lock().unwrap() = Some(controls);
    }
}
fn start_events(app: tauri::AppHandle) {
    let running = app.state::<AppState>().running.clone();
    std::thread::spawn(move || {
        let mut tick = 0;
        let interval = Duration::from_nanos(1_000_000_000 / 60);
        let mut deadline = Instant::now();
        while running.load(Ordering::Relaxed) {
            let state = app.state::<AppState>();
            if state.engine.status().playing {
                let _ = app.emit("spectrum", state.engine.spectrum());
                if matches!(
                    state.preferences.lock().unwrap().appearance.spectrum_mode,
                    Some(parity::SpectrumMode::Wave | parity::SpectrumMode::Vu)
                ) {
                    let _ = app.emit("visualizer-signal", state.engine.visualizer_signal());
                }
            }
            if tick % 15 == 0 {
                let status = state.engine.status();
                let _ = app.emit("playback", &status);
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    let state = handle.state::<AppState>();
                    let queue = state.queue.lock().unwrap();
                    if let Some(track) = queue.get(status.index)
                        && let Some(media) = state.media.lock().unwrap().as_mut()
                    {
                        let _ = media.set_metadata(MediaMetadata {
                            title: Some(&track.title),
                            artist: Some(&track.artist),
                            album: Some(&track.album),
                            duration: Some(Duration::from_secs_f64(track.duration)),
                            ..Default::default()
                        });
                        let progress =
                            Some(MediaPosition(Duration::from_secs_f64(status.position)));
                        let _ = media.set_playback(if status.playing {
                            MediaPlayback::Playing { progress }
                        } else {
                            MediaPlayback::Paused { progress }
                        });
                    }
                });
            }
            if tick % 240 == 0
                && let Err(e) = session::save(&state)
            {
                log::warn!("Session save: {e}");
            }
            tick += 1;
            deadline += interval;
            let now = Instant::now();
            if now > deadline + interval {
                deadline = now;
            }
            std::thread::sleep(deadline.saturating_duration_since(now));
        }
    });
}
fn main() {
    #[cfg(target_os = "windows")]
    if let Ok(executable) = std::env::current_exe()
        && let Some(parent) = executable.parent()
        && parent.join("WebView2/msedgewebview2.exe").is_file()
    {
        // Before Tauri, Tokio, media, logger or any application threads exist.
        // WebView2 reads this process-local value when creating its environment.
        unsafe {
            std::env::set_var(
                "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
                parent.join("WebView2"),
            );
        }
    }
    let app = tauri::Builder::default()
        .manage(mini::MiniState::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(shortcuts::plugin())
        .on_page_load(|webview, payload| {
            if cfg!(debug_assertions)
                && std::env::var_os("LUMEN_POLISH_SMOKE").is_some()
                && webview.label() == "mini"
                && payload.event() == tauri::webview::PageLoadEvent::Finished
            {
                let _ = webview.eval(include_str!("../../scripts/mini_style_probe.js"));
            }
            if cfg!(debug_assertions)
                && std::env::var_os("LUMEN_SMOKE_TEST").is_some()
                && webview.label() == "main"
                && payload.event() == tauri::webview::PageLoadEvent::Finished
            {
                let script = if std::env::var_os("LUMEN_VISUAL_SMOKE").is_some() {
                    include_str!("../../scripts/visual_native_smoke.js")
                } else if std::env::var_os("LUMEN_POLISH_SMOKE").is_some() {
                    include_str!("../../scripts/polish_native_smoke.js")
                } else if std::env::var_os("LUMEN_SERVICES_SMOKE").is_some() {
                    include_str!("../../scripts/services_native_smoke.js")
                } else if std::env::var_os("LUMEN_BETA_SMOKE").is_some() {
                    include_str!("../../scripts/beta_native_smoke.js")
                } else if std::env::var_os("LUMEN_AUDIO_SMOKE").is_some() {
                    include_str!("../../scripts/audio_native_smoke.js")
                } else {
                    include_str!("../../scripts/native_smoke.js")
                };
                let _ = webview.eval(script);
            }
        })
        .invoke_handler(tauri::generate_handler![
            services::online_library,
            services::radio_add,
            services::radio_import,
            services::radio_favorite,
            services::online_remove,
            services::online_play,
            services::podcast_subscribe,
            services::podcast_refresh,
            services::connections_status,
            services::scrobble_configure,
            services::scrobble_forget,
            services::scrobble_retry,
            services::duplicate_report,
            services::organize_history,
            services::organize_undo,
            services::device_sync_preview,
            services::device_sync_apply,
            remote::remote_configure,
            remote::remote_token,
            remote::remote_rotate_token,
            audio_tools::signal_path,
            audio_tools::enable_bit_perfect,
            audio_tools::export_eq_profile,
            asio::asio_diagnostics,
            audio_tools::choose_ffmpeg,
            audio_tools::convert_preview,
            audio_tools::convert_start,
            audio_tools::convert_jobs,
            audio_tools::convert_cancel,
            audio_tools::scan_loudness,
            audio_tools::loudness_status,
            audio_tools::loudness_cancel,
            audio_tools::loudness_apply,
            audio_tools::loudness_undo,
            audio_tools::export_autoeq,
            audio_tools::delete_eq_profile,
            smoke::smoke_capture,
            smoke::smoke_report,
            smoke::smoke_capture_window,
            smoke::smoke_resize,
            smoke::smoke_window_number,
            smoke::smoke_audio_fixture,
            smoke::smoke_autoeq,
            smoke::smoke_beta_fixture,
            smoke::smoke_polish_fixture,
            smoke::smoke_services_fixture,
            smoke::smoke_remote_probe,
            smoke::smoke_mini_status,
            smoke::smoke_mini_styles,
            typography::font_list,
            typography::font_data,
            typography::font_import,
            bootstrap,
            get_status,
            search_tracks,
            cover,
            add_folder,
            rescan,
            load_demo,
            play_tracks,
            edit_queue,
            transport,
            seek,
            set_dsp,
            eq_response,
            select_device,
            favorite,
            save_playlist,
            import_file,
            mini::mini_player,
            mini::mini_ready,
            mini::restore_player,
            parity::set_preferences,
            parity::set_spectrum_mode,
            parity::set_font_preferences,
            parity::set_lyrics_offset,
            parity::smart_preview,
            parity::save_smart_playlist,
            parity::rate_track,
            parity::find_duplicates,
            parity::enqueue,
            parity::get_lyrics,
            parity::edit_tags,
            parity::choose_cover,
            parity::organize_preview,
            parity::organize_apply,
            parity::export_playlist,
            parity::save_eq_profile,
            parity::eq_profiles,
            parity::apply_eq_profile,
            parity::theater_mode
        ])
        .setup(|app| {
            let paths = app_paths::resolve(
                &std::env::current_exe()?,
                std::env::var("LUMEN_PORTABLE").ok().as_deref(),
                std::env::var_os("LUMEN_DATA_DIR").map(PathBuf::from),
                || Ok(app.path().app_data_dir()?),
            )?;
            let data = paths.data;
            diagnostics::init(&data)?;
            log::info!("Starting Lumen; portable={}", paths.portable);
            let builder = WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
                .incognito(
                    cfg!(debug_assertions) && std::env::var_os("LUMEN_SMOKE_TEST").is_some(),
                );
            #[cfg(target_os = "windows")]
            let builder = builder.data_directory(data.join("webview"));
            let window = builder.build()?;
            let library = Library::open(&data.join("library.db"), &data.join("cover-cache"))?;
            let settings = std::fs::read(data.join("dsp.json"))
                .ok()
                .and_then(|s| serde_json::from_slice::<DspSettings>(&s).ok())
                .filter(|s| s.validate().is_ok())
                .unwrap_or_default();
            let engine = Engine::new();
            engine.set_dsp(&settings)?;
            let preferences = std::fs::read(data.join("preferences.json"))
                .ok()
                .and_then(|b| serde_json::from_slice::<parity::Preferences>(&b).ok())
                .filter(|p| p.output.validate().is_ok())
                .unwrap_or_default();
            engine.set_output_options(&preferences.output)?;
            player_audio::decoder::set_external_decoder(preferences.external_decoder.clone())?;
            engine.set_device(preferences.output_device.clone())?;
            let effect = apply_backdrop(&window);
            app.manage(services::Services::open(&data)?);
            app.manage(AppState {
                library: Mutex::new(library),
                engine,
                queue: Mutex::new(vec![]),
                settings: Mutex::new(settings),
                data,
                portable: paths.portable,
                native_effect: Mutex::new(effect),
                media: Mutex::new(None),
                running: Arc::new(AtomicBool::new(true)),
                preferences: Mutex::new(preferences),
                watch_status: Mutex::new("Подключение…".into()),
                hotkey_status: Mutex::new(String::new()),
                statistics_generation: std::sync::atomic::AtomicU64::new(0),
            });
            app.manage(audio_tools::Tools::new());
            setup_media(app.handle());
            shortcuts::setup(app.handle());
            parity::start_library_services(app.handle().clone());
            if let Err(e) = session::restore(app.handle()) {
                log::warn!("Session restore: {e}");
            }
            services::start(app.handle().clone());
            start_events(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Lumen Audio could not start");
    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            let state = handle.state::<AppState>();
            if let Err(e) = session::save(&state) {
                log::warn!("Session save on exit: {e}");
            }
            let services = handle.state::<services::Services>();
            let _ = services::checkpoint(&state, &services);
            state.running.store(false, Ordering::Relaxed);
            services.remote.stop();
            state.engine.shutdown();
        }
    });
}
