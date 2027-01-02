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
pub fn smoke_polish_fixture(app: tauri::AppHandle) -> CommandResult<serde_json::Value> {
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
    let root = state.data.join("polish-fixture");
    std::fs::create_dir_all(&root).map_err(error)?;
    for number in 2..=16 {
        let path = root.join(format!("Reference {number:02}.wav"));
        std::fs::copy(&track.path, &path).map_err(error)?;
        let file = lofty::read_from_path(&path).map_err(error)?;
        let mut tag = file.primary_tag().ok_or("No fixture tag")?.clone();
        tag.set_track(number);
        tag.set_title(format!("Reference {number:02} · quiet test"));
        tag.save_to_path(&path, lofty::config::WriteOptions::default())
            .map_err(error)?;
        std::fs::write(path.with_extension("lrc"),"[00:00.00]<00:00.00>Тестовый <00:00.80>сигнал\n[00:05.00]<00:05.00>Мягкий <00:05.80>свет <00:06.40>обложки\n[00:10.00]Текст следует за воспроизведением\n[00:20.00]Создан локально · без музыкальных записей\n").map_err(error)?;
    }
    let report = state.library.lock().unwrap().scan(&root).map_err(error)?;
    if !report.errors.is_empty() {
        return Err(report.errors.join("\n"));
    }
    let source = state.data.join("Test imported.ttf");
    std::fs::write(
        &source,
        include_bytes!("../../frontend/fonts/NunitoSans.ttf"),
    )
    .map_err(error)?;
    let font = crate::typography::import(&state.data, &source).map_err(error)?;
    std::fs::remove_file(source).map_err(error)?;
    let _ = app.emit("library-changed", ());
    Ok(serde_json::json!({"font":font}))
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
        serde_json::json!({"ready":crate::mini::is_ready(&app),"main_visible":app.get_webview_window("main").is_some_and(|w|w.is_visible().unwrap_or(false)),"mini_visible":app.get_webview_window("mini").is_some_and(|w|w.is_visible().unwrap_or(false)),"styles":std::fs::read(app.state::<AppState>().data.join("mini-styles.json")).ok().and_then(|b|serde_json::from_slice::<serde_json::Value>(&b).ok())}),
    )
}
#[tauri::command]
pub fn smoke_mini_styles(
    styles: serde_json::Value,
    window: tauri::WebviewWindow,
) -> CommandResult<()> {
    require_smoke()?;
    if window.label() != "mini" {
        return Err("Mini probe requires Mini window".into());
    }
    std::fs::write(
        window.state::<AppState>().data.join("mini-styles.json"),
        serde_json::to_vec_pretty(&styles).map_err(error)?,
    )
    .map_err(error)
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

/// An in-process HTTP fixture serves only the app's explicit synthetic demo.
#[tauri::command]
pub fn smoke_services_fixture(app: tauri::AppHandle) -> CommandResult<serde_json::Value> {
    require_smoke()?;
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };
    let state = app.state::<AppState>();
    let track = state
        .library
        .lock()
        .unwrap()
        .tracks("")
        .map_err(error)?
        .into_iter()
        .find(|t| t.artist == "Lumen Test Signals")
        .ok_or("Load synthetic demo first")?;
    let _ = track;
    let fixture = state.data.join("http-test-signal.wav");
    let mut writer = hound::WavWriter::create(
        &fixture,
        hound::WavSpec {
            channels: 1,
            sample_rate: 48000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .map_err(error)?;
    for i in 0..48000 * 30 {
        writer
            .write_sample(((i as f32 * 0.04).sin() * 100.) as i16)
            .map_err(error)?;
    }
    writer.finalize().map_err(error)?;
    let bytes = std::fs::read(fixture).map_err(error)?;
    let listener = TcpListener::bind("127.0.0.1:0").map_err(error)?;
    listener.set_nonblocking(true).map_err(error)?;
    let address = format!(
        "http://127.0.0.1:{}",
        listener.local_addr().map_err(error)?.port()
    );
    let server_address = address.clone();
    let running = state.running.clone();
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(90);
        while running.load(Ordering::Relaxed) && Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let bytes = bytes.clone();
                    let server_address = server_address.clone();
                    std::thread::spawn(move || {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(8)));
                        let mut request = vec![];
                        while request.len() < 8192 && !request.windows(4).any(|s| s == b"\r\n\r\n")
                        {
                            let mut buffer = [0u8; 1024];
                            let n = stream.read(&mut buffer).unwrap_or(0);
                            if n == 0 {
                                return;
                            }
                            request.extend_from_slice(&buffer[..n]);
                        }
                        let request = String::from_utf8_lossy(&request);
                        let path = request
                            .lines()
                            .next()
                            .and_then(|s| s.split_whitespace().nth(1))
                            .unwrap_or("");
                        let (mime, payload) = match path {
                        "/radio.m3u" => ("audio/x-mpegurl", format!("#EXTM3U\n#EXTINF:-1,Синтетический радиоэфир\n{server_address}/stream.wav\n").into_bytes()),
                        "/rss" => ("application/rss+xml", format!("<rss><channel><title>Синтетический подкаст</title><item><guid>test-one</guid><title>Тихий тестовый эпизод</title><enclosure url='{server_address}/episode.wav' type='audio/wav'/></item></channel></rss>").into_bytes()),
                        _ => ("audio/wav", bytes.clone()),
                    };
                        let _ = write!(
                            stream,
                            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            payload.len()
                        );
                        let _ = stream.write_all(&payload);
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(25))
                }
                Err(_) => break,
            }
        }
    });
    Ok(serde_json::json!({"address":address}))
}
#[tauri::command]
pub fn smoke_remote_probe(app: tauri::AppHandle) -> CommandResult<serde_json::Value> {
    require_smoke()?;
    use std::{
        io::{Read, Write},
        net::TcpStream,
    };
    let services = app.state::<services::Services>();
    let settings = services.remote.status().settings;
    if !settings.enabled || settings.lan {
        return Err("Smoke remote must be loopback only".into());
    }
    let token = remote::remote_token(app.state::<services::Services>());
    let request = |auth: bool, method: &str, path: &str, body: &str| -> CommandResult<String> {
        let mut stream = TcpStream::connect(("127.0.0.1", settings.port)).map_err(error)?;
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .map_err(error)?;
        stream
            .set_write_timeout(Some(Duration::from_secs(3)))
            .map_err(error)?;
        let header = if auth {
            format!("Authorization: Bearer {token}\r\n")
        } else {
            String::new()
        };
        write!(stream, "{method} {path} HTTP/1.1\r\nHost: localhost\r\n{header}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).map_err(error)?;
        let mut response = String::new();
        stream.read_to_string(&mut response).map_err(error)?;
        Ok(response)
    };
    let unauthenticated = request(false, "GET", "/v1/status", "")?;
    let authorized = request(true, "GET", "/v1/status", "")?;
    let queue = request(true, "GET", "/v1/queue", "")?;
    let control = request(true, "POST", "/v1/transport", r#"{"action":"pause"}"#)?;
    Ok(
        serde_json::json!({"unauthorized_rejected":unauthenticated.starts_with("HTTP/1.1 401"),"authorized":authorized.starts_with("HTTP/1.1 200"),"no_secrets_or_paths":!authorized.contains(&token)&&!queue.contains(&token)&&!queue.contains("path")&&!queue.contains("downloaded"),"control":control.starts_with("HTTP/1.1 200")}),
    )
}
