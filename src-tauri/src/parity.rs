use super::*;
use player_audio::output::OutputOptions;
use player_library::{
    rules::SmartDefinition,
    tags::{EditReport, FileMove, TagPatch},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub output: OutputOptions,
    pub external_decoder: Option<PathBuf>,
    pub auto_dj: Option<SmartDefinition>,
    pub hotkeys: crate::shortcuts::Hotkeys,
    pub appearance: Appearance,
    pub startup: crate::session::Startup,
    pub output_device: Option<String>,
    pub online_lyrics: bool,
    pub lyrics_offsets_ms: HashMap<i64, i32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: String,
    pub adaptive_cover: bool,
    pub compact_player: bool,
    pub right_panel: bool,
    pub hidden_tabs: Vec<String>,
    pub ui_font: String,
    pub lyrics_font: String,
    pub spectrum_mode: Option<SpectrumMode>,
    pub ui_font_scale: u16,
    pub lyrics_font_scale: u16,
    pub show_online_services: bool,
    pub show_lastfm: bool,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SpectrumMode {
    Bars,
    Fft,
    Wave,
    Vu,
    Curve,
    Off,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            adaptive_cover: true,
            compact_player: true,
            right_panel: false,
            hidden_tabs: vec![],
            ui_font: "nunito".into(),
            lyrics_font: "nunito".into(),
            spectrum_mode: None,
            ui_font_scale: 100,
            lyrics_font_scale: 100,
            show_online_services: false,
            show_lastfm: false,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FontPreferences {
    pub ui_font: String,
    pub lyrics_font: String,
    pub ui_font_scale: u16,
    pub lyrics_font_scale: u16,
}
fn valid_font_scale(scale: u16) -> bool {
    (85..=150).contains(&scale) && scale.is_multiple_of(5)
}
#[tauri::command]
pub fn set_font_preferences(fonts: FontPreferences, app: tauri::AppHandle) -> CommandResult<()> {
    let state = app.state::<AppState>();
    if !valid_font_scale(fonts.ui_font_scale) || !valid_font_scale(fonts.lyrics_font_scale) {
        return Err("Масштаб шрифта: 85–150%, шаг 5%".into());
    }
    if !crate::typography::valid_font(&state.data, &fonts.ui_font)
        || !crate::typography::valid_font(&state.data, &fonts.lyrics_font)
    {
        return Err("Неизвестный шрифт".into());
    }
    let preferences = {
        let mut current = state.preferences.lock().unwrap();
        let mut next = current.clone();
        next.appearance.ui_font = fonts.ui_font;
        next.appearance.lyrics_font = fonts.lyrics_font;
        next.appearance.ui_font_scale = fonts.ui_font_scale;
        next.appearance.lyrics_font_scale = fonts.lyrics_font_scale;
        player_library::storage::save(&state.data.join("preferences.json"), &next)
            .map_err(error)?;
        *current = next.clone();
        next
    };
    let _ = app.emit("preferences-changed", preferences);
    Ok(())
}
#[tauri::command]
pub fn set_lyrics_offset(id: i64, offset_ms: i32, app: tauri::AppHandle) -> CommandResult<()> {
    if !(-60_000..=60_000).contains(&offset_ms) || offset_ms % 10 != 0 {
        return Err("Сдвиг текста должен быть кратен 0.01 с и находиться в пределах ±60 с".into());
    }
    let state = app.state::<AppState>();
    let preferences = {
        let mut current = state.preferences.lock().unwrap();
        let mut next = current.clone();
        if offset_ms == 0 {
            next.lyrics_offsets_ms.remove(&id);
        } else {
            next.lyrics_offsets_ms.insert(id, offset_ms);
        }
        player_library::storage::save(&state.data.join("preferences.json"), &next)
            .map_err(error)?;
        *current = next.clone();
        next
    };
    let _ = app.emit("preferences-changed", preferences);
    Ok(())
}
#[tauri::command]
pub fn set_spectrum_mode(mode: SpectrumMode, app: tauri::AppHandle) -> CommandResult<()> {
    let state = app.state::<AppState>();
    let preferences = {
        let mut current = state.preferences.lock().unwrap();
        let mut next = current.clone();
        next.appearance.spectrum_mode = Some(mode);
        player_library::storage::save(&state.data.join("preferences.json"), &next)
            .map_err(error)?;
        *current = next.clone();
        next
    };
    let _ = app.emit("preferences-changed", preferences);
    Ok(())
}
#[tauri::command]
pub fn set_preferences(preferences: Preferences, app: tauri::AppHandle) -> CommandResult<()> {
    preferences.output.validate().map_err(error)?;
    if !valid_font_scale(preferences.appearance.ui_font_scale)
        || !valid_font_scale(preferences.appearance.lyrics_font_scale)
    {
        return Err("Масштаб шрифта: 85–150%, шаг 5%".into());
    }
    if !matches!(
        preferences.appearance.theme.as_str(),
        "dark" | "light" | "clear"
    ) {
        return Err("Unknown theme".into());
    }
    player_audio::decoder::set_external_decoder(preferences.external_decoder.clone())
        .map_err(error)?;
    if let Some(r) = &preferences.auto_dj {
        app.state::<AppState>()
            .library
            .lock()
            .unwrap()
            .smart_tracks(r)
            .map_err(error)?;
    }
    let state = app.state::<AppState>();
    if !crate::typography::valid_font(&state.data, &preferences.appearance.ui_font)
        || !crate::typography::valid_font(&state.data, &preferences.appearance.lyrics_font)
    {
        return Err("Неизвестный шрифт. Импортируйте файл в профиль.".into());
    }
    let old = state.preferences.lock().unwrap().clone();
    if old.output_device != preferences.output_device {
        state
            .engine
            .set_device(preferences.output_device.clone())
            .map_err(error)?;
    }
    if old.hotkeys != preferences.hotkeys {
        crate::shortcuts::register(&app, &preferences.hotkeys).map_err(error)?;
    }
    if old.output != preferences.output {
        state
            .engine
            .set_output_options(&preferences.output)
            .map_err(error)?;
    }
    std::fs::write(
        state.data.join("preferences.json"),
        serde_json::to_vec_pretty(&preferences).map_err(error)?,
    )
    .map_err(error)?;
    *state.preferences.lock().unwrap() = preferences.clone();
    let _ = app.emit("preferences-changed", preferences);
    Ok(())
}
#[tauri::command]
pub fn smart_preview(
    definition: SmartDefinition,
    state: State<AppState>,
) -> CommandResult<Vec<Track>> {
    state
        .library
        .lock()
        .unwrap()
        .smart_tracks(&definition)
        .map_err(error)
}
#[tauri::command]
pub fn save_smart_playlist(
    name: String,
    definition: SmartDefinition,
    app: tauri::AppHandle,
) -> CommandResult<i64> {
    let id = app
        .state::<AppState>()
        .library
        .lock()
        .unwrap()
        .save_smart_playlist(&name, &definition)
        .map_err(error)?;
    let _ = app.emit("library-changed", ());
    Ok(id)
}
#[tauri::command]
pub fn rate_track(id: i64, rating: u8, app: tauri::AppHandle) -> CommandResult<()> {
    app.state::<AppState>()
        .library
        .lock()
        .unwrap()
        .rate(id, rating)
        .map_err(error)?;
    let _ = app.emit("library-changed", ());
    Ok(())
}
#[tauri::command]
pub fn find_duplicates(state: State<AppState>) -> CommandResult<Vec<Vec<Track>>> {
    state.library.lock().unwrap().duplicates().map_err(error)
}
#[tauri::command]
pub fn enqueue(ids: Vec<i64>, next: bool, app: tauri::AppHandle) -> CommandResult<()> {
    let state = app.state::<AppState>();
    let status = state.engine.status();
    let tracks = state.library.lock().unwrap().tracks("").map_err(error)?;
    let added: Vec<_> = ids
        .iter()
        .map(|id| {
            tracks
                .iter()
                .find(|t| t.id == *id)
                .cloned()
                .ok_or_else(|| "Unknown track".to_owned())
        })
        .collect::<CommandResult<_>>()?;
    if added.is_empty() {
        return Ok(());
    }
    let mut queue = state.queue.lock().unwrap().clone();
    if queue.is_empty() {
        return set_queue_inner(&app, &ids, 0, 0., true).map_err(error);
    }
    if next {
        let position = (status.index + 1).min(queue.len());
        queue.splice(position..position, added);
        set_queue_inner(
            &app,
            &queue.iter().map(|t| t.id).collect::<Vec<_>>(),
            status.index,
            status.position,
            status.playing,
        )
        .map_err(error)
    } else {
        state
            .engine
            .append(added.iter().map(Track::queued).collect())
            .map_err(error)?;
        queue.extend(added);
        *state.queue.lock().unwrap() = queue.clone();
        let _ = app.emit("queue-changed", queue);
        Ok(())
    }
}
#[tauri::command]
pub async fn get_lyrics(
    id: i64,
    app: tauri::AppHandle,
) -> CommandResult<player_library::lyrics::Lyrics> {
    tauri::async_runtime::spawn_blocking(move || {
        let tracks = app
            .state::<AppState>()
            .library
            .lock()
            .unwrap()
            .tracks("")
            .map_err(error)?;
        let t = tracks.iter().find(|t| t.id == id).ok_or("Unknown track")?;
        let mut lyrics = player_library::lyrics::load(Path::new(&t.path), t.lyrics.as_deref())
            .unwrap_or_else(|_| {
                player_library::lyrics::parse_lrc(t.lyrics.as_deref().unwrap_or(""))
            });
        if lyrics.synchronized {
            return Ok(lyrics);
        }
        let state = app.state::<AppState>();
        if !state.preferences.lock().unwrap().online_lyrics {
            return Ok(lyrics);
        }
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        (&t.title, &t.artist, &t.album, t.duration.to_bits()).hash(&mut hash);
        let cache = state
            .data
            .join("lyrics-cache")
            .join(format!("{:016x}.json", hash.finish()));
        if let Ok(bytes) = std::fs::read(&cache)
            && bytes.len() <= 2_000_000
            && let Ok(cached) = serde_json::from_slice::<player_library::lyrics::Lyrics>(&bytes)
        {
            return Ok(cached);
        }
        match player_library::lrclib::lookup(
            player_library::lrclib::ENDPOINT,
            &player_library::lrclib::Query {
                title: &t.title,
                artist: &t.artist,
                album: &t.album,
                duration: t.duration,
            },
        ) {
            Ok(Some(found)) => {
                if found.synchronized || lyrics.plain.is_empty() {
                    lyrics = found;
                }
                if let Some(parent) = cache.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Ok(bytes) = serde_json::to_vec(&lyrics) {
                    let _ = std::fs::write(cache, bytes);
                }
            }
            Ok(None) => {}
            Err(e) => {
                log::info!("LRCLIB unavailable: {e}");
                if lyrics.plain.is_empty() {
                    lyrics.source =
                        "LRCLIB недоступен · добавьте .lrc или повторите поиск позже".into();
                }
            }
        }
        Ok(lyrics)
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn choose_cover(
    ui_locale: Option<String>,
    app: tauri::AppHandle,
) -> CommandResult<Option<PathBuf>> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title(crate::ui_text(
                ui_locale.as_deref(),
                "Album artwork",
                "Обложка альбома",
            ))
            .add_filter(
                crate::ui_text(ui_locale.as_deref(), "Image", "Изображение"),
                &["png", "jpg", "jpeg", "webp"],
            )
            .blocking_pick_file()
            .map(|p| p.into_path().map_err(error))
            .transpose()
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn edit_tags(
    ids: Vec<i64>,
    patch: TagPatch,
    app: tauri::AppHandle,
) -> CommandResult<EditReport> {
    tauri::async_runtime::spawn_blocking(move || {
        let report = app
            .state::<AppState>()
            .library
            .lock()
            .unwrap()
            .edit_tags(&ids, &patch)
            .map_err(error)?;
        refresh_queue(&app)?;
        let _ = app.emit("library-changed", ());
        Ok(report)
    })
    .await
    .map_err(error)?
}
pub(crate) fn refresh_queue(app: &tauri::AppHandle) -> CommandResult<()> {
    let state = app.state::<AppState>();
    let tracks = state.library.lock().unwrap().tracks("").map_err(error)?;
    let mut queue = state.queue.lock().unwrap();
    let mut paths_changed = false;
    for t in queue.iter_mut() {
        if let Some(new) = tracks.iter().find(|n| n.id == t.id) {
            paths_changed |= t.path != new.path;
            *t = new.clone();
        }
    }
    if paths_changed && !queue.is_empty() {
        let s = state.engine.status();
        state
            .engine
            .load(
                queue.iter().map(Track::queued).collect(),
                s.index.min(queue.len() - 1),
                s.position,
            )
            .map_err(error)?;
        state.engine.set_playing(s.playing);
    }
    let _ = app.emit("queue-changed", &*queue);
    Ok(())
}
#[derive(Serialize, Deserialize)]
pub struct OrganizePlan {
    root: PathBuf,
    template: String,
    moves: Vec<FileMove>,
}
#[tauri::command]
pub async fn organize_preview(
    ui_locale: Option<String>,
    ids: Vec<i64>,
    template: String,
    app: tauri::AppHandle,
) -> CommandResult<Option<OrganizePlan>> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(root) = app
            .dialog()
            .file()
            .set_title(crate::ui_text(
                ui_locale.as_deref(),
                "Destination for organized files",
                "Папка назначения для организации файлов",
            ))
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let root = root
            .into_path()
            .map_err(error)?
            .canonicalize()
            .map_err(error)?;
        let moves = app
            .state::<AppState>()
            .library
            .lock()
            .unwrap()
            .organize_preview(&ids, &root, &template)
            .map_err(error)?;
        Ok(Some(OrganizePlan {
            root,
            template,
            moves,
        }))
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn organize_apply(plan: OrganizePlan, app: tauri::AppHandle) -> CommandResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let status = state.engine.status();
        if status.playing
            && state
                .queue
                .lock()
                .unwrap()
                .get(status.index)
                .is_some_and(|t| plan.moves.iter().any(|m| m.id == t.id))
        {
            return Err("Остановите воспроизведение выбранного файла перед перемещением".into());
        }
        let mut lib = state.library.lock().unwrap();
        let ids: Vec<_> = plan.moves.iter().map(|m| m.id).collect();
        let expected = lib
            .organize_preview(&ids, &plan.root, &plan.template)
            .map_err(error)?;
        if serde_json::to_value(&expected).map_err(error)?
            != serde_json::to_value(&plan.moves).map_err(error)?
        {
            return Err("План изменился. Повторите предпросмотр.".into());
        }
        lib.organize_logged(&expected).map_err(error)?;
        drop(lib);
        refresh_queue(&app)?;
        let _ = app.emit("library-changed", ());
        Ok(())
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn export_playlist(
    ui_locale: Option<String>,
    ids: Vec<i64>,
    format: String,
    app: tauri::AppHandle,
) -> CommandResult<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        if !matches!(format.as_str(), "m3u" | "m3u8" | "pls") {
            return Err("Unknown playlist format".into());
        }
        let Some(file) = app
            .dialog()
            .file()
            .set_title(crate::ui_text(
                ui_locale.as_deref(),
                "Export playlist",
                "Экспорт плейлиста",
            ))
            .set_file_name(format!("Lumen playlist.{format}"))
            .add_filter(
                crate::ui_text(ui_locale.as_deref(), "Playlist", "Плейлист"),
                &[&format],
            )
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = file.into_path().map_err(error)?;
        let tracks = app
            .state::<AppState>()
            .library
            .lock()
            .unwrap()
            .tracks("")
            .map_err(error)?;
        let selected: Vec<_> = ids
            .iter()
            .map(|id| {
                tracks
                    .iter()
                    .find(|t| t.id == *id)
                    .cloned()
                    .ok_or_else(|| "Unknown track".to_owned())
            })
            .collect::<CommandResult<_>>()?;
        player_library::import::export_playlist(&path, &selected).map_err(error)?;
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(error)?
}
#[derive(Clone, Serialize, Deserialize)]
pub struct EqProfile {
    pub name: String,
    pub origin: String,
    pub settings: DspSettings,
}
fn profiles(state: &AppState) -> Vec<EqProfile> {
    let mut entries = vec![EqProfile {
        name: "realme Buds Air 8 Pro · нейтральный, без измерений".into(),
        origin:
            "Без измерений: нейтральная отправная точка. Импортируйте измеренный AutoEQ отдельно."
                .into(),
        settings: DspSettings::default(),
    }];
    if let Ok(settings) = player_library::import::parse_autoeq(include_str!(
        "../../presets/autoeq/realme-buds-air-7-pro-anc-on.txt"
    )) {
        entries.push(EqProfile {
            name: "realme Buds Air 7 Pro · ANC on · AutoEQ".into(),
            origin:
                "AutoEq / Regan Cipher, MIT. Измерения для Air 7 Pro с ANC; не профиль Air 8 Pro."
                    .into(),
            settings,
        });
    }
    entries.extend(
        std::fs::read(state.data.join("eq-profiles.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<EqProfile>>(&b).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.settings.validate().is_ok()),
    );
    entries
}
#[tauri::command]
pub fn eq_profiles(state: State<AppState>) -> Vec<EqProfile> {
    profiles(&state)
}
#[tauri::command]
pub fn save_eq_profile(name: String, state: State<AppState>) -> CommandResult<()> {
    let name = name.trim();
    if name.is_empty() || name.len() > 200 {
        return Err("Название профиля: 1–200 символов".into());
    }
    let mut p = profiles(&state);
    p.retain(|p| p.origin == "Пользовательский профиль");
    p.retain(|p| p.name != name);
    p.push(EqProfile {
        name: name.into(),
        origin: "Пользовательский профиль".into(),
        settings: state.settings.lock().unwrap().clone(),
    });
    std::fs::write(
        state.data.join("eq-profiles.json"),
        serde_json::to_vec_pretty(&p).map_err(error)?,
    )
    .map_err(error)
}
#[tauri::command]
pub fn apply_eq_profile(name: String, app: tauri::AppHandle) -> CommandResult<String> {
    let state = app.state::<AppState>();
    let profile = profiles(&state)
        .into_iter()
        .find(|p| p.name == name)
        .ok_or("Профиль не найден")?;
    let mut settings = profile.settings;
    settings.volume = state.settings.lock().unwrap().volume;
    set_dsp(settings, app.clone())?;
    Ok(profile.origin)
}
#[tauri::command]
pub fn theater_mode(enabled: bool, app: tauri::AppHandle) -> CommandResult<()> {
    let window = app.get_webview_window("main").ok_or("No main window")?;
    // Paint an opaque base before the native fullscreen transition starts.
    window
        .set_background_color(Some(tauri::window::Color(
            16,
            26,
            34,
            if enabled { 255 } else { 0 },
        )))
        .map_err(error)?;
    #[cfg(target_os = "windows")]
    if let Ok(hwnd) = window.hwnd() {
        let result = if enabled {
            crate::windows::square_corners(hwnd.0)
        } else {
            crate::windows::round_corners(hwnd.0)
        };
        if let Err(result) = result {
            log::warn!("Fullscreen DWM corners unavailable: HRESULT {result:#010x}");
        }
    }
    window.set_fullscreen(enabled).map_err(error)
}

pub fn start_library_services(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut watcher = player_library::watch::FolderWatcher::new().ok();
        let mut listened: HashMap<(i64, usize), (f64, bool)> = HashMap::new();
        let mut rendered = 0;
        let mut generation = 0;
        let mut last_key = None;
        let mut last_refill = Instant::now() - Duration::from_secs(10);
        while app.state::<AppState>().running.load(Ordering::Relaxed) {
            let state = app.state::<AppState>();
            if let Some(w) = watcher.as_mut() {
                let mut lib = state.library.lock().unwrap();
                let errors = w.update(&lib.folders().unwrap_or_default());
                *state.watch_status.lock().unwrap() = if errors.is_empty() {
                    "Watch Folders · включено".into()
                } else {
                    errors.join("; ")
                };
                let mut changed = false;
                match w.poll(&mut lib) {
                    Ok(Some(r)) => {
                        if r.indexed + r.removed > 0 {
                            changed = true;
                            let _ = app.emit("library-changed", ());
                        }
                        if !r.errors.is_empty() {
                            *state.watch_status.lock().unwrap() = r.errors.join("; ");
                        }
                    }
                    Err(e) => {
                        *state.watch_status.lock().unwrap() = e.to_string();
                    }
                    _ => {}
                }
                drop(lib);
                if changed {
                    let _ = refresh_queue(&app);
                }
            } else {
                *state.watch_status.lock().unwrap() = "Watch Folders недоступен".into();
            }
            let s = state.engine.status();
            let queue = state.queue.lock().unwrap().clone();
            let next_generation = state.statistics_generation.load(Ordering::Relaxed);
            if next_generation != generation {
                listened.clear();
                last_key = None;
                rendered = s.rendered_frames;
                generation = next_generation;
            }
            let delta = s.rendered_frames.saturating_sub(rendered) as f64 / s.sample_rate as f64;
            rendered = s.rendered_frames;
            if let Some(t) = queue.get(s.index) {
                let key = (t.id, s.index);
                if last_key != Some(key) {
                    listened.retain(|k, _| Some(*k) == last_key);
                    listened.remove(&key);
                    last_key = Some(key);
                }
                let entry = listened.entry(key).or_default();
                entry.0 += delta.min(1.);
                if !entry.1 && entry.0 >= (t.duration * 0.5).clamp(0.05, 240.) {
                    let _ = state.library.lock().unwrap().record_play(t.id, false);
                    entry.1 = true;
                    let _ = app.emit("statistics-changed", ());
                }
            }
            // Refill early, through the append command, without replacing the current stream.
            let rule = state.preferences.lock().unwrap().auto_dj.clone();
            if let Some(rule) = rule
                && s.playing
                && queue.len().saturating_sub(s.index + 1) < 3
                && last_refill.elapsed() > Duration::from_secs(3)
            {
                last_refill = Instant::now();
                let excluded: Vec<_> = queue.iter().rev().take(20).map(|t| t.id).collect();
                let added = {
                    let lib = state.library.lock().unwrap();
                    let mut added = lib.auto_dj(&rule, &excluded, 5).unwrap_or_default();
                    if added.is_empty() {
                        // A small collection may have exhausted the history
                        // window. Reuse older tracks, never current/future ones.
                        let pending: Vec<_> = queue.iter().skip(s.index).map(|t| t.id).collect();
                        added = lib.auto_dj(&rule, &pending, 5).unwrap_or_default();
                    }
                    added
                };
                if !added.is_empty() {
                    let ids = added.iter().map(|t| t.id).collect();
                    let _ = enqueue(ids, false, app.clone());
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    });
}

#[cfg(test)]
mod spectrum_preferences_tests {
    use super::*;

    #[test]
    fn old_profiles_default_and_all_spectrum_modes_roundtrip() {
        let old: Preferences = serde_json::from_str(r#"{"appearance":{"theme":"light"}}"#).unwrap();
        assert_eq!(old.appearance.theme, "light");
        assert_eq!(old.appearance.spectrum_mode, None);
        assert_eq!(old.appearance.ui_font_scale, 100);
        assert_eq!(old.appearance.lyrics_font_scale, 100);
        assert!(!old.appearance.show_online_services);
        assert!(!old.appearance.show_lastfm);
        assert!(old.lyrics_offsets_ms.is_empty());
        for mode in [
            SpectrumMode::Bars,
            SpectrumMode::Fft,
            SpectrumMode::Wave,
            SpectrumMode::Vu,
            SpectrumMode::Curve,
            SpectrumMode::Off,
        ] {
            let mut preferences = old.clone();
            preferences.appearance.spectrum_mode = Some(mode);
            preferences.appearance.ui_font_scale = 85;
            preferences.appearance.lyrics_font_scale = 150;
            preferences.lyrics_offsets_ms.insert(7, -100);
            let json = serde_json::to_vec(&preferences).unwrap();
            let restored: Preferences = serde_json::from_slice(&json).unwrap();
            assert_eq!(restored.appearance.spectrum_mode, Some(mode));
            assert_eq!(restored.appearance.theme, "light");
            assert_eq!(restored.appearance.ui_font_scale, 85);
            assert_eq!(restored.appearance.lyrics_font_scale, 150);
            assert_eq!(restored.lyrics_offsets_ms.get(&7), Some(&-100));
        }
        assert!(serde_json::from_str::<SpectrumMode>(r#""unknown""#).is_err());
    }
    #[test]
    fn font_scales_accept_only_bounded_five_percent_steps() {
        for value in [
            85, 90, 95, 100, 105, 110, 115, 120, 125, 130, 135, 140, 145, 150,
        ] {
            assert!(valid_font_scale(value));
        }
        for value in [0, 84, 86, 99, 151, u16::MAX] {
            assert!(!valid_font_scale(value));
        }
    }
}
