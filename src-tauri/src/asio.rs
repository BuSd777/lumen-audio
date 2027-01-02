//! Enumerate installed drivers without loading arbitrary vendor DLLs.
use serde::Serialize;
#[derive(Debug, Serialize)]
pub struct Driver {
    pub name: String,
    pub architecture: String,
}
#[derive(Debug, Serialize)]
pub struct Diagnostics {
    pub drivers: Vec<Driver>,
    pub native_output: bool,
    pub recommendation: String,
    pub flexasio_hint: Option<String>,
}
#[cfg(any(target_os = "windows", test))]
fn flex_hint(text: &str) -> String {
    let mut hints = vec![];
    for line in text.lines().take(1000) {
        let line = line.split('#').next().unwrap_or("").trim();
        if let Some((key, value)) = line.split_once('=') {
            let value = value.trim().trim_matches(['\"', '\'']);
            match key.trim() {
                "backend"
                    if matches!(
                        value,
                        "Windows WASAPI" | "Windows DirectSound" | "MME" | "Windows WDM-KS"
                    ) =>
                {
                    hints.push(format!("Backend: {value}"))
                }
                "wasapiExclusiveMode" if matches!(value, "true" | "false") => {
                    hints.push(format!("WASAPI Exclusive: {value}"))
                }
                "bufferSizeSamples" if value.parse::<u32>().is_ok() => {
                    hints.push(format!("Buffer: {value} samples"))
                }
                _ => {}
            }
        }
    }
    if hints.is_empty() {
        "FlexASIO.toml найден. Для прямого тракта выберите WASAPI Exclusive в Lumen.".into()
    } else {
        hints.join(" · ")
    }
}
#[cfg(target_os = "windows")]
fn installed() -> (Vec<Driver>, Option<String>) {
    use windows_sys::Win32::{
        Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS},
        System::Registry::*,
    };
    let mut drivers = vec![];
    for (view, architecture) in [
        (KEY_WOW64_64KEY, "x64"),
        (KEY_WOW64_32KEY, "x86 · не подходит x64"),
    ] {
        let path: Vec<u16> = "SOFTWARE\\ASIO\0".encode_utf16().collect();
        let mut key = std::ptr::null_mut();
        // SAFETY: Terminated UTF-16 path, valid output handle and fixed-size enumeration buffer.
        if unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                path.as_ptr(),
                0,
                KEY_READ | view,
                &mut key,
            )
        } != ERROR_SUCCESS
        {
            continue;
        }
        for index in 0..256 {
            let mut name = [0_u16; 256];
            let mut len = name.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    key,
                    index,
                    name.as_mut_ptr(),
                    &mut len,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status == ERROR_SUCCESS {
                drivers.push(Driver {
                    name: String::from_utf16_lossy(&name[..len as usize]),
                    architecture: architecture.into(),
                });
            }
        }
        // SAFETY: Handle belongs to this iteration and is closed exactly once.
        unsafe {
            RegCloseKey(key);
        }
    }
    let hint = std::env::var_os("USERPROFILE")
        .map(std::path::PathBuf::from)
        .map(|p| p.join("FlexASIO.toml"))
        .filter(|p| std::fs::metadata(p).is_ok_and(|m| m.len() <= 128_000))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|text| flex_hint(&text));
    (drivers, hint)
}
#[tauri::command]
pub fn asio_diagnostics() -> Diagnostics {
    #[cfg(target_os = "windows")]
    let (drivers, flexasio_hint) = installed();
    #[cfg(not(target_os = "windows"))]
    let (drivers, flexasio_hint) = (vec![], None);
    Diagnostics { drivers, native_output: false, flexasio_hint, recommendation: "Нативный ASIO в этой сборке не подключён. Найденные драйверы показаны для диагностики. Используйте прямой WASAPI Exclusive: он обходит микшер Windows без FlexASIO.".into() }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flexasio_diagnostics_only_expose_known_audio_fields() {
        let hint = flex_hint(
            "backend = \"Windows WASAPI\"\nbufferSizeSamples = 512\n[output]\nwasapiExclusiveMode = true\ndevice = \"private device\"\npassword = \"do not expose\"",
        );
        assert!(hint.contains("Windows WASAPI") && hint.contains("512") && hint.contains("true"));
        assert!(!hint.contains("private") && !hint.contains("password"));
    }
}
