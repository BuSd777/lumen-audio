use super::*;
use serde::{Deserialize, Serialize};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub toggle: String,
    pub next: String,
    pub previous: String,
}
impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            toggle: "CommandOrControl+Alt+Space".into(),
            next: "CommandOrControl+Alt+ArrowRight".into(),
            previous: "CommandOrControl+Alt+ArrowLeft".into(),
        }
    }
}
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let state = app.state::<AppState>();
            let hotkeys = state.preferences.lock().unwrap().hotkeys.clone();
            for (key, action) in [
                (&hotkeys.toggle, "toggle"),
                (&hotkeys.next, "next"),
                (&hotkeys.previous, "previous"),
            ] {
                if key.parse::<Shortcut>().is_ok_and(|s| s == *shortcut) {
                    let _ = transport_inner(action, app);
                    break;
                }
            }
        })
        .build()
}
pub fn register(app: &tauri::AppHandle, keys: &Hotkeys) -> Result<()> {
    let parse = |keys: &Hotkeys| -> Result<Vec<Shortcut>> {
        let shortcuts = vec![
            keys.toggle.parse::<Shortcut>()?,
            keys.next.parse::<Shortcut>()?,
            keys.previous.parse::<Shortcut>()?,
        ];
        ensure!(
            shortcuts[0] != shortcuts[1]
                && shortcuts[0] != shortcuts[2]
                && shortcuts[1] != shortcuts[2],
            "Hotkeys must be different"
        );
        Ok(shortcuts)
    };
    let shortcuts = parse(keys)?;
    let old = app
        .state::<AppState>()
        .preferences
        .lock()
        .unwrap()
        .hotkeys
        .clone();
    app.global_shortcut().unregister_all()?;
    if let Err(e) = app.global_shortcut().register_multiple(shortcuts) {
        let _ = app.global_shortcut().unregister_all();
        if let Ok(old) = parse(&old) {
            let _ = app.global_shortcut().register_multiple(old);
        }
        return Err(e.into());
    }
    *app.state::<AppState>().hotkey_status.lock().unwrap() = "Глобальные хоткеи · включены".into();
    Ok(())
}
pub fn setup(app: &tauri::AppHandle) {
    let keys = app
        .state::<AppState>()
        .preferences
        .lock()
        .unwrap()
        .hotkeys
        .clone();
    if let Err(e) = register(app, &keys) {
        *app.state::<AppState>().hotkey_status.lock().unwrap() = format!("Хоткеи недоступны: {e}");
    }
}
