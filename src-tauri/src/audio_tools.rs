use super::*;
use player_library::{convert, loudness};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};

#[derive(Clone, Default, Serialize)]
pub struct ScanState {
    pub running: bool,
    pub writing: bool,
    pub done: usize,
    pub total: usize,
    pub items: Vec<loudness::PreviewItem>,
    pub report: Option<loudness::WriteReport>,
    pub error: Option<String>,
}
pub struct Tools {
    converter: convert::Queue,
    plans: Mutex<BTreeMap<u64, convert::Plan>>,
    next: AtomicU64,
    scan: Mutex<ScanState>,
    cancel: AtomicBool,
}
impl Tools {
    pub fn new() -> Self {
        Self {
            converter: convert::Queue::new(),
            plans: Mutex::new(BTreeMap::new()),
            next: AtomicU64::new(1),
            scan: Mutex::new(ScanState::default()),
            cancel: AtomicBool::new(false),
        }
    }
}
fn selected(app: &tauri::AppHandle, ids: &[i64]) -> CommandResult<Vec<Track>> {
    let all = app
        .state::<AppState>()
        .library
        .lock()
        .unwrap()
        .tracks("")
        .map_err(error)?;
    let tracks = ids
        .iter()
        .map(|id| {
            all.iter()
                .find(|t| t.id == *id)
                .cloned()
                .ok_or("Unknown track".to_owned())
        })
        .collect::<CommandResult<Vec<_>>>()?;
    if tracks.is_empty() {
        return Err("Выберите треки".into());
    }
    Ok(tracks)
}
#[tauri::command]
pub fn enable_bit_perfect(app: tauri::AppHandle) -> CommandResult<()> {
    let state = app.state::<AppState>();
    let previous = state.settings.lock().unwrap().clone();
    let mut preferences = state.preferences.lock().unwrap().clone();
    preferences.output.exclusive = true;
    preferences.output.direct = true;
    preferences.output.crossfade_seconds = 0.;
    preferences.output.target_rate = None;
    preferences.output.match_source_rate = true;
    preferences.output.resample_only_down = false;
    set_dsp(previous.without_processing(), app.clone())?;
    if let Err(e) = crate::parity::set_preferences(preferences, app.clone()) {
        let _ = set_dsp(previous, app);
        return Err(e);
    }
    Ok(())
}
#[tauri::command]
pub fn signal_path(app: tauri::AppHandle) -> player_audio::signal::SignalPath {
    let state = app.state::<AppState>();
    let status = state.engine.status();
    let queue = state.queue.lock().unwrap();
    let track = queue.get(status.index);
    let s = state.settings.lock().unwrap();
    player_audio::signal::inspect(
        track.map_or("—", |t| t.format.as_str()),
        track.and_then(|t| t.bit_depth),
        &status,
        &s,
        state.preferences.lock().unwrap().output.crossfade_seconds,
    )
}
#[tauri::command]
pub fn delete_eq_profile(name: String, state: State<AppState>) -> CommandResult<()> {
    let path = state.data.join("eq-profiles.json");
    let mut profiles = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<super::parity::EqProfile>>(&b).ok())
        .unwrap_or_default();
    profiles.retain(|p| p.name != name);
    std::fs::write(path, serde_json::to_vec_pretty(&profiles).map_err(error)?).map_err(error)
}
#[tauri::command]
pub async fn choose_ffmpeg(
    ui_locale: Option<String>,
    app: tauri::AppHandle,
) -> CommandResult<Option<PathBuf>> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title(crate::ui_text(
                ui_locale.as_deref(),
                "Choose local ffmpeg · optional external codec",
                "Выберите локальный ffmpeg · необязательный внешний кодек",
            ))
            .blocking_pick_file()
            .map(|p| p.into_path().map_err(error))
            .transpose()
    })
    .await
    .map_err(error)?
}
#[derive(Serialize)]
pub struct Preview {
    pub id: u64,
    pub plan: convert::Plan,
}
#[tauri::command]
pub async fn convert_preview(
    ui_locale: Option<String>,
    ids: Vec<i64>,
    options: convert::Options,
    destination: Option<PathBuf>,
    app: tauri::AppHandle,
) -> CommandResult<Option<Preview>> {
    tauri::async_runtime::spawn_blocking(move || {
        let tracks = selected(&app, &ids)?;
        // The native UI smoke exercises the real submit/start handlers. Keep
        // its folder selection in the backend so a WebView monkey-patch can
        // never accidentally open a picker or publish outside disposable data.
        #[cfg(debug_assertions)]
        let destination = if std::env::var_os("LUMEN_SMOKE_TEST").is_some()
            && std::env::var_os("LUMEN_AUDIO_SMOKE").is_some()
        {
            Some(app.state::<AppState>().data.join("converted"))
        } else {
            destination
        };
        let root = match destination {
            Some(p) => p,
            None => {
                let Some(p) = app
                    .dialog()
                    .file()
                    .set_title(crate::ui_text(
                        ui_locale.as_deref(),
                        "Destination for converted files",
                        "Папка для конвертированных файлов",
                    ))
                    .blocking_pick_folder()
                else {
                    return Ok(None);
                };
                p.into_path().map_err(error)?
            }
        };
        let plan = convert::preview(&tracks, &root, options).map_err(error)?;
        let tools = app.state::<Tools>();
        let id = tools.next.fetch_add(1, Relaxed);
        tools.plans.lock().unwrap().insert(id, plan.clone());
        Ok(Some(Preview { id, plan }))
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub fn convert_start(id: u64, tools: State<Tools>) -> CommandResult<u64> {
    let plan = tools
        .plans
        .lock()
        .unwrap()
        .remove(&id)
        .ok_or("Предпросмотр устарел")?;
    tools.converter.enqueue(plan).map_err(error)
}
#[tauri::command]
pub fn convert_jobs(tools: State<Tools>) -> Vec<convert::Job> {
    tools.converter.jobs()
}
#[tauri::command]
pub fn convert_cancel(id: u64, tools: State<Tools>) -> CommandResult<()> {
    tools.converter.cancel(id).map_err(error)
}
#[tauri::command]
pub fn scan_loudness(ids: Vec<i64>, app: tauri::AppHandle) -> CommandResult<()> {
    let tracks = selected(&app, &ids)?;
    let tools = app.state::<Tools>();
    {
        let mut state = tools.scan.lock().unwrap();
        if state.running || state.writing {
            return Err("Сканер уже занят".into());
        }
        *state = ScanState {
            running: true,
            total: tracks.len(),
            ..Default::default()
        };
    }
    tools.cancel.store(false, Ordering::Release);
    std::thread::Builder::new()
        .name("lumen-loudness".into())
        .spawn(move || {
            let tools = app.state::<Tools>();
            let result = loudness::scan(&tracks, &tools.cancel, |done, total| {
                let mut s = tools.scan.lock().unwrap();
                s.done = done;
                s.total = total;
            });
            let mut s = tools.scan.lock().unwrap();
            s.running = false;
            match result {
                Ok(items) => s.items = items,
                Err(e) => s.error = Some(format!("{e:#}")),
            }
        })
        .map_err(error)?;
    Ok(())
}
#[tauri::command]
pub fn loudness_status(tools: State<Tools>) -> ScanState {
    tools.scan.lock().unwrap().clone()
}
#[tauri::command]
pub fn loudness_cancel(tools: State<Tools>) {
    tools.cancel.store(true, Ordering::Release);
}
#[derive(Deserialize)]
pub struct WriteRequest {
    pub overwrite: bool,
}
#[tauri::command]
pub async fn loudness_apply(
    request: WriteRequest,
    app: tauri::AppHandle,
) -> CommandResult<loudness::WriteReport> {
    tauri::async_runtime::spawn_blocking(move || {
        let tools = app.state::<Tools>();
        let items = {
            let mut s = tools.scan.lock().unwrap();
            if s.running || s.writing || s.items.is_empty() {
                return Err("Сначала завершите анализ".into());
            }
            s.writing = true;
            s.items.clone()
        };
        let report = loudness::apply(&items, request.overwrite);
        let paths = report
            .written
            .iter()
            .map(|v| v.path.clone())
            .collect::<Vec<_>>();
        let _ = app
            .state::<AppState>()
            .library
            .lock()
            .unwrap()
            .index_files(&paths);
        {
            let mut s = tools.scan.lock().unwrap();
            s.writing = false;
            s.report = Some(report.clone());
        }
        let _ = app.emit("library-changed", ());
        Ok(report)
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn loudness_undo(app: tauri::AppHandle) -> CommandResult<loudness::WriteReport> {
    tauri::async_runtime::spawn_blocking(move || {
        let tools = app.state::<Tools>();
        let entries = {
            let mut s = tools.scan.lock().unwrap();
            if s.running || s.writing {
                return Err("Сканер занят".into());
            }
            let entries = s
                .report
                .as_ref()
                .ok_or("Нет записи для отката")?
                .written
                .clone();
            s.writing = true;
            entries
        };
        let report = loudness::undo(&entries);
        let paths = report
            .written
            .iter()
            .map(|v| v.path.clone())
            .collect::<Vec<_>>();
        let _ = app
            .state::<AppState>()
            .library
            .lock()
            .unwrap()
            .index_files(&paths);
        {
            let mut s = tools.scan.lock().unwrap();
            s.writing = false;
            let remaining = entries
                .into_iter()
                .filter(|entry| !paths.contains(&entry.path))
                .collect::<Vec<_>>();
            s.report = (!remaining.is_empty()).then_some(loudness::WriteReport {
                written: remaining,
                errors: report.errors.clone(),
            });
        }
        let _ = app.emit("library-changed", ());
        Ok(report)
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn export_autoeq(
    ui_locale: Option<String>,
    app: tauri::AppHandle,
) -> CommandResult<Option<PathBuf>> {
    tauri::async_runtime::spawn_blocking(move || {
        let text = player_library::import::export_autoeq(
            &app.state::<AppState>().settings.lock().unwrap(),
        )
        .map_err(error)?;
        let Some(path) = app
            .dialog()
            .file()
            .set_title(crate::ui_text(
                ui_locale.as_deref(),
                "Export AutoEQ",
                "Экспорт AutoEQ",
            ))
            .set_file_name("Lumen-AutoEQ.txt")
            .add_filter("AutoEQ", &["txt"])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(error)?;
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(error)?;
        file.write_all(text.as_bytes()).map_err(error)?;
        file.sync_all().map_err(error)?;
        Ok(Some(path))
    })
    .await
    .map_err(error)?
}

#[tauri::command]
pub async fn export_eq_profile(
    ui_locale: Option<String>,
    app: tauri::AppHandle,
) -> CommandResult<Option<PathBuf>> {
    tauri::async_runtime::spawn_blocking(move || {
        let settings = app.state::<AppState>().settings.lock().unwrap().clone();
        let Some(path) = app
            .dialog()
            .file()
            .set_title(crate::ui_text(
                ui_locale.as_deref(),
                "Export custom EQ / DSP profile",
                "Экспорт своего EQ / DSP профиля",
            ))
            .set_file_name("Lumen-DSP.json")
            .add_filter(
                crate::ui_text(ui_locale.as_deref(), "EQ / DSP profile", "Профиль EQ / DSP"),
                &["json"],
            )
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(error)?;
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(error)?;
        file.write_all(&serde_json::to_vec_pretty(&settings).map_err(error)?)
            .map_err(error)?;
        file.sync_all().map_err(error)?;
        Ok(Some(path))
    })
    .await
    .map_err(error)?
}
