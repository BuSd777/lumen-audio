//! Font imports are copied into the selected (including portable) profile.
use super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    path::Path,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserFont {
    pub id: String,
    pub name: String,
}
pub fn list(data: &Path) -> Vec<UserFont> {
    std::fs::read(data.join("fonts.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<UserFont>>(&b).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|f| safe_id(&f.id) && data.join("fonts").join(&f.id).is_file())
        .collect()
}
fn safe_id(id: &str) -> bool {
    let Some((stem, ext)) = id.split_once('.') else {
        return false;
    };
    stem.strip_prefix("font-")
        .is_some_and(|s| s.len() == 16 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        && matches!(ext, "ttf" | "otf" | "woff2")
}
pub fn valid_font(data: &Path, id: &str) -> bool {
    matches!(id, "nunito" | "manrope" | "rubik" | "golos" | "google")
        || list(data).iter().any(|f| f.id == id)
}
pub(crate) fn import(data: &Path, source: &Path) -> Result<UserFont> {
    ensure!(
        std::fs::metadata(source)?.len() <= 20_000_000,
        "Шрифт должен быть меньше 20 MB"
    );
    let bytes = std::fs::read(source)?;
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let valid = match ext.as_str() {
        "ttf" => bytes.starts_with(&[0, 1, 0, 0]) || bytes.starts_with(b"true"),
        "otf" => bytes.starts_with(b"OTTO"),
        "woff2" => bytes.starts_with(b"wOF2"),
        _ => false,
    };
    ensure!(
        valid && bytes.len() >= 12,
        "Выберите корректный .ttf, .otf или .woff2"
    );
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    let font = UserFont {
        id: format!("font-{:016x}.{ext}", hash.finish()),
        name: source
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .take(100)
            .collect(),
    };
    std::fs::create_dir_all(data.join("fonts"))?;
    let mut fonts = list(data);
    if !fonts.iter().any(|f| f.id == font.id) {
        std::fs::write(data.join("fonts").join(&font.id), bytes)?;
        fonts.push(font.clone());
        std::fs::write(data.join("fonts.json"), serde_json::to_vec_pretty(&fonts)?)?;
    }
    Ok(font)
}
#[tauri::command]
pub fn font_list(state: State<AppState>) -> Vec<UserFont> {
    list(&state.data)
}
#[tauri::command]
pub fn font_data(id: String, state: State<AppState>) -> CommandResult<tauri::ipc::Response> {
    if !safe_id(&id) || !list(&state.data).iter().any(|f| f.id == id) {
        return Err("Неизвестный шрифт".into());
    }
    Ok(tauri::ipc::Response::new(
        std::fs::read(state.data.join("fonts").join(id)).map_err(error)?,
    ))
}
#[tauri::command]
pub async fn font_import(
    ui_locale: Option<String>,
    app: tauri::AppHandle,
) -> CommandResult<Option<UserFont>> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = app
            .dialog()
            .file()
            .set_title(crate::ui_text(
                ui_locale.as_deref(),
                "Add custom font",
                "Добавить свой шрифт",
            ))
            .add_filter(
                crate::ui_text(ui_locale.as_deref(), "Fonts", "Шрифты"),
                &["ttf", "otf", "woff2"],
            )
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let source = path.into_path().map_err(error)?;
        import(&app.state::<AppState>().data, &source)
            .map(Some)
            .map_err(error)
    })
    .await
    .map_err(error)?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imported_fonts_survive_source_removal_and_reject_paths_and_fake_fonts() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Мой шрифт.ttf");
        std::fs::write(&source, b"\0\x01\0\0twelve-byte-header").unwrap();
        let data = dir.path().join("portable-data");
        let font = import(&data, &source).unwrap();
        assert_eq!(import(&data, &source).unwrap().id, font.id);
        assert_eq!(list(&data).len(), 1);
        std::fs::remove_file(source).unwrap();
        assert!(valid_font(&data, &font.id));
        assert!(!safe_id("../../preferences.json"));
        assert!(!safe_id("font-0123456789abcdef.ttf/else"));
        let fake = dir.path().join("bad.woff2");
        std::fs::write(&fake, b"not a font file").unwrap();
        assert!(import(&data, &fake).is_err());
    }
}
