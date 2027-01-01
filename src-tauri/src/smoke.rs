//! Debug-only integration harness for the application's own WebViews.
use super::*;
fn require_smoke() -> CommandResult<()> {
    if cfg!(debug_assertions) && std::env::var_os("LUMEN_SMOKE_TEST").is_some() {
        Ok(())
    } else {
        Err("Debug smoke mode only".into())
    }
}
#[tauri::command]
pub async fn smoke_capture(name: String, window: tauri::WebviewWindow) -> CommandResult<String> {
    require_smoke()?;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Invalid capture name".into());
    }
    let dir = window.state::<AppState>().data.join("captures");
    std::fs::create_dir_all(&dir).map_err(error)?;
    let path = dir.join(format!("{name}.png"));
    #[cfg(target_os = "macos")]
    {
        use objc2::{AnyThread, MainThreadMarker};
        use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
        use objc2_foundation::{NSDictionary, NSError};
        use objc2_web_kit::{WKSnapshotConfiguration, WKWebView};
        let (tx, rx) = std::sync::mpsc::channel();
        let output = path.clone();
        window
            .with_webview(move |platform| {
                // Tauri provides the WKWebView on its owning main thread; the callback owns
                // no borrowed Rust references and is retained by WebKit until completion.
                let result = (|| -> Result<()> {
                    let mtm = MainThreadMarker::new().context("Snapshot requires main thread")?;
                    let webview = unsafe { &*platform.inner().cast::<WKWebView>() };
                    let config = unsafe { WKSnapshotConfiguration::new(mtm) };
                    let finished = tx.clone();
                    let block =
                        block2::RcBlock::new(move |image: *mut NSImage, err: *mut NSError| {
                            let result = (|| -> Result<()> {
                                ensure!(err.is_null(), "WebKit snapshot failed");
                                // Both pointers are valid only for this callback. TIFF and PNG are retained.
                                let image =
                                    unsafe { image.as_ref() }.context("No snapshot image")?;
                                let tiff = image
                                    .TIFFRepresentation()
                                    .context("No TIFF representation")?;
                                let bitmap = NSBitmapImageRep::initWithData(
                                    NSBitmapImageRep::alloc(),
                                    &tiff,
                                )
                                .context("No bitmap")?;
                                let png = unsafe {
                                    bitmap.representationUsingType_properties(
                                        NSBitmapImageFileType::PNG,
                                        &NSDictionary::new(),
                                    )
                                }
                                .context("No PNG")?;
                                std::fs::write(&output, png.to_vec())?;
                                Ok(())
                            })()
                            .map_err(error);
                            let _ = finished.send(result);
                        });
                    unsafe {
                        webview
                            .takeSnapshotWithConfiguration_completionHandler(Some(&config), &block)
                    };
                    Ok(())
                })();
                if let Err(e) = result {
                    let _ = tx.send(Err(error(e)));
                }
            })
            .map_err(error)?;
        tauri::async_runtime::spawn_blocking(move || {
            rx.recv_timeout(Duration::from_secs(15)).map_err(error)?
        })
        .await
        .map_err(error)??;
        Ok(path.to_string_lossy().into_owned())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Err("Native snapshot harness currently runs on macOS".into())
    }
}
#[tauri::command]
pub fn smoke_report(report: serde_json::Value, app: tauri::AppHandle) -> CommandResult<()> {
    require_smoke()?;
    std::fs::write(
        app.state::<AppState>().data.join("smoke-report.json"),
        serde_json::to_vec_pretty(&report).map_err(error)?,
    )
    .map_err(error)?;
    Ok(())
}

#[tauri::command]
pub async fn smoke_capture_window(
    name: String,
    label: String,
    app: tauri::AppHandle,
) -> CommandResult<String> {
    let window = app.get_webview_window(&label).ok_or("Window not found")?;
    smoke_capture(name, window).await
}

#[tauri::command]
pub fn smoke_resize(width: u32, height: u32, window: tauri::WebviewWindow) -> CommandResult<()> {
    require_smoke()?;
    if !(860..=1600).contains(&width) || !(640..=1100).contains(&height) {
        return Err("Invalid smoke size".into());
    }
    window
        .set_size(tauri::LogicalSize::new(width, height))
        .map_err(error)
}

#[tauri::command]
pub async fn smoke_window_number(window: tauri::WebviewWindow) -> CommandResult<i64> {
    require_smoke()?;
    #[cfg(target_os = "macos")]
    {
        // This queries only our own Tauri window, never other applications.
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = window.clone();
        window
            .run_on_main_thread(move || {
                let result = handle.ns_window().map_err(error).map(|pointer| {
                    let native = unsafe { &*pointer.cast::<objc2_app_kit::NSWindow>() };
                    native.windowNumber() as i64
                });
                let _ = tx.send(result);
            })
            .map_err(error)?;
        tauri::async_runtime::spawn_blocking(move || {
            rx.recv_timeout(Duration::from_secs(5)).map_err(error)?
        })
        .await
        .map_err(error)?
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
        Err("macOS window number only".into())
    }
}
