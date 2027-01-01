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
pub fn smoke_beta_fixture(app: tauri::AppHandle) -> CommandResult<()> {
    require_smoke()?;
    use lofty::{
        file::TaggedFileExt,
        prelude::{Accessor, TagExt},
    };
    let state = app.state::<AppState>();
    let track = state
        .library
        .lock()
        .unwrap()
        .tracks("")
        .map_err(error)?
        .into_iter()
        .find(|t| t.album == "Afterlight")
        .ok_or("Load demo first")?;
    let root = state.data.join("beta-fixture");
    std::fs::create_dir_all(&root).map_err(error)?;
    for number in [2, 3] {
        let path = root.join(format!("Reference {number}.wav"));
        std::fs::copy(&track.path, &path).map_err(error)?;
        let file = lofty::read_from_path(&path).map_err(error)?;
        let mut tag = file.primary_tag().ok_or("No fixture tag")?.clone();
        tag.set_track(number);
        tag.set_title(format!("Reference {:02} · quiet test", number + 5));
        tag.save_to_path(path, lofty::config::WriteOptions::default())
            .map_err(error)?;
    }
    let report = state.library.lock().unwrap().scan(&root).map_err(error)?;
    if !report.errors.is_empty() {
        return Err(report.errors.join("\n"));
    }
    let _ = app.emit("library-changed", ());
    Ok(())
}
#[tauri::command]
pub fn smoke_mini_status(app: tauri::AppHandle) -> CommandResult<serde_json::Value> {
    require_smoke()?;
    Ok(
        serde_json::json!({"ready":crate::mini::is_ready(&app),"main_visible":app.get_webview_window("main").is_some_and(|w|w.is_visible().unwrap_or(false)),"mini_visible":app.get_webview_window("mini").is_some_and(|w|w.is_visible().unwrap_or(false))}),
    )
}
#[tauri::command]
pub fn smoke_audio_fixture(app: tauri::AppHandle) -> CommandResult<serde_json::Value> {
    require_smoke()?;
    let state = app.state::<AppState>();
    let root = state.data.join("cue-fixture");
    std::fs::create_dir_all(&root).map_err(error)?;
    let path = root.join("image.wav");
    let mut writer = hound::WavWriter::create(
        &path,
        hound::WavSpec {
            channels: 2,
            sample_rate: 48000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .map_err(error)?;
    for i in 0..6 * 48000 {
        let v = ((std::f32::consts::TAU * 440. * i as f32 / 48000.).sin() * 900.) as i16;
        writer.write_sample(v).map_err(error)?;
        writer.write_sample(v).map_err(error)?;
    }
    writer.finalize().map_err(error)?;
    std::fs::write(root.join("album.cue"),"PERFORMER \"Lumen test signals\"\nTITLE \"Continuous image\"\nREM GENRE Test\nREM DATE 2026\nREM DISCID 010203\nFILE image.wav WAVE\nTRACK 01 AUDIO\nTITLE \"Chapter one\"\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nTITLE \"Chapter two\"\nINDEX 00 00:01:70\nINDEX 01 00:02:00\nTRACK 03 AUDIO\nTITLE \"Chapter three\"\nINDEX 01 00:04:00\n").map_err(error)?;
    let destination = state.data.join("converted");
    std::fs::create_dir_all(&destination).map_err(error)?;
    let mut library = state.library.lock().unwrap();
    let report = library.scan(&root).map_err(error)?;
    if !report.errors.is_empty() {
        return Err(report.errors.join("\n"));
    }
    let mut tracks: Vec<_> = library
        .tracks("")
        .map_err(error)?
        .into_iter()
        .filter(|t| t.cue.is_some())
        .collect();
    tracks.sort_by_key(|t| t.track_number);
    drop(library);
    let _ = app.emit("library-changed", ());
    Ok(
        serde_json::json!({"ids":tracks.iter().map(|t|t.id).collect::<Vec<_>>(),"destination":destination}),
    )
}
#[tauri::command]
pub fn smoke_autoeq(app: tauri::AppHandle) -> CommandResult<()> {
    require_smoke()?;
    let mut settings=player_library::import::parse_autoeq("Preamp: -4 dB\nFilter 1: ON PK Fc 120 Hz Gain 2 dB Q 0.7\nFilter 2: ON HSQ Fc 7000 Hz Gain -1.5 dB Q 0.8\nFilter 3: ON HPQ Fc 20 Hz Q 0.707\n").map_err(error)?;
    settings.volume = 0.15;
    super::set_dsp(settings, app)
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
