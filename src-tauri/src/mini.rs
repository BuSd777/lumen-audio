//! Window construction is never performed by a synchronous IPC handler.
use super::*;
use tauri::utils::config::{Color, WindowConfig};

// This same configuration is consumed by the builder and regression tests.
fn window_config() -> WindowConfig {
    WindowConfig {
        label: "mini".into(),
        title: "Lumen Mini".into(),
        url: WebviewUrl::App("mini.html".into()),
        width: 460.,
        height: 112.,
        resizable: false,
        decorations: false,
        transparent: true,
        shadow: false,
        background_color: Some(Color(0, 0, 0, 0)),
        no_redirection_bitmap: cfg!(target_os = "windows"),
        always_on_top: true,
        skip_taskbar: true,
        visible: false,
        ..Default::default()
    }
}
#[derive(Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Hidden,
    Opening,
    Ready,
}
#[derive(Default)]
pub struct Lifecycle {
    phase: Phase,
    generation: u64,
    booted: bool,
}
impl Lifecycle {
    fn begin(&mut self) -> Option<u64> {
        if self.phase == Phase::Opening {
            return None;
        }
        self.generation += 1;
        self.phase = Phase::Opening;
        Some(self.generation)
    }
    fn ready(&mut self) -> bool {
        if self.phase != Phase::Opening {
            return false;
        }
        self.phase = Phase::Ready;
        true
    }
    fn hide(&mut self) {
        self.phase = Phase::Hidden;
        self.generation += 1;
    }
}
pub type MiniState = Mutex<Lifecycle>;
pub fn is_ready(app: &tauri::AppHandle) -> bool {
    app.state::<MiniState>().lock().unwrap().phase == Phase::Ready
}
fn reveal(app: &tauri::AppHandle) -> CommandResult<()> {
    let mini = app
        .get_webview_window("mini")
        .ok_or("Mini window unavailable")?;
    mini.show().map_err(error)?;
    mini.set_focus().map_err(error)?;
    if let Some(main) = app.get_webview_window("main") {
        main.hide().map_err(error)?;
    }
    Ok(())
}
pub fn restore(app: &tauri::AppHandle) -> CommandResult<()> {
    app.state::<MiniState>().lock().unwrap().hide();
    if let Some(main) = app.get_webview_window("main") {
        main.show().map_err(error)?;
        main.set_focus().map_err(error)?;
    }
    if let Some(mini) = app.get_webview_window("mini") {
        mini.hide().map_err(error)?;
    }
    Ok(())
}
#[tauri::command]
pub async fn mini_player(app: tauri::AppHandle) -> CommandResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(generation) = app.state::<MiniState>().lock().unwrap().begin() else { return Ok(()); };
        // The watchdog also covers a native constructor that never completes.
        let recovery = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(8));
            let state = recovery.state::<MiniState>();
            let mut lifecycle = state.lock().unwrap();
            if lifecycle.phase == Phase::Opening && lifecycle.generation == generation {
                lifecycle.hide(); lifecycle.booted = false; drop(lifecycle);
                let _ = restore(&recovery);
                if let Some(window) = recovery.get_webview_window("mini") { let _ = window.destroy(); }
                let _ = recovery.emit("mini-error", "Mini не загрузился. Основное окно восстановлено; попробуйте открыть Mini снова.");
            }
        });
        if app.get_webview_window("mini").is_some() {
            let state = app.state::<MiniState>();
            let mut lifecycle = state.lock().unwrap();
            if !lifecycle.booted { return Ok(()); }
            lifecycle.ready(); drop(lifecycle);
            return reveal(&app);
        }
        let builder = WebviewWindowBuilder::from_config(&app, &window_config()).map_err(error)?
            .incognito(cfg!(debug_assertions) && std::env::var_os("LUMEN_SMOKE_TEST").is_some());
        #[cfg(target_os = "windows")]
        let builder = builder.data_directory(app.state::<AppState>().data.join("webview"));
        match builder.build() {
            Ok(window) => {
                // Tauri forwards this to WebView2 Controller2's
                // DefaultBackgroundColor, RGBA(0,0,0,0), before Mini is revealed.
                window.set_background_color(Some(Color(0, 0, 0, 0))).map_err(error)?;
                apply_backdrop(&window);
                let handle = app.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let app = handle.clone();
                        tauri::async_runtime::spawn_blocking(move || { let _ = restore(&app); });
                    }
                });
                Ok(())
            }
            Err(e) => { app.state::<MiniState>().lock().unwrap().hide(); Err(error(e)) }
        }
    }).await.map_err(error)?
}
#[tauri::command]
pub async fn mini_ready(window: tauri::WebviewWindow, app: tauri::AppHandle) -> CommandResult<()> {
    ensure_mini(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let ready = {
            let state = app.state::<MiniState>();
            let mut lifecycle = state.lock().unwrap();
            lifecycle.booted = true;
            lifecycle.ready()
        };
        if ready {
            reveal(&app)?;
        }
        Ok(())
    })
    .await
    .map_err(error)?
}
fn ensure_mini(window: &tauri::WebviewWindow) -> CommandResult<()> {
    if window.label() != "mini" {
        return Err("Only Mini can signal readiness".into());
    }
    Ok(())
}
#[tauri::command]
pub async fn restore_player(app: tauri::AppHandle) -> CommandResult<()> {
    tauri::async_runtime::spawn_blocking(move || restore(&app))
        .await
        .map_err(error)?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mini_window_and_webview_start_transparent_without_native_frame_or_shadow() {
        let config = window_config();
        assert!(config.transparent);
        assert!(!config.decorations);
        assert!(!config.shadow);
        let Color(r, g, b, a) = config.background_color.unwrap();
        assert_eq!((r, g, b, a), (0, 0, 0, 0));
        assert!(!config.visible, "Do not reveal an unpainted WebView");
        assert!(config.always_on_top && config.skip_taskbar);
        assert_eq!((config.width, config.height), (460., 112.));
        assert!(
            matches!(config.url, WebviewUrl::App(ref path) if path == std::path::Path::new("mini.html"))
        );
        assert_eq!(config.no_redirection_bitmap, cfg!(target_os = "windows"));
    }
    #[test]
    fn rapid_open_close_failure_and_reopen_do_not_deadlock() {
        let mut l = Lifecycle::default();
        let first = l.begin().unwrap();
        assert!(l.begin().is_none());
        l.hide();
        assert!(!l.ready());
        assert!(!l.booted);
        assert!(l.begin().unwrap() > first);
        assert!(l.ready());
        assert!(!l.ready());
        l.hide();
        assert!(l.begin().is_some());
        assert!(l.ready());
    }
}
