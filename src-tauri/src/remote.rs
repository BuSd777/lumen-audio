//! Small authenticated HTTP/JSON control surface; disabled and loopback by default.
use super::*;
use player_library::storage;
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub lan: bool,
    pub port: u16,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            lan: false,
            port: 18732,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Config {
    settings: Settings,
    token: String,
}
#[derive(Serialize)]
pub struct PublicStatus {
    pub settings: Settings,
    pub address: String,
    pub error: Option<String>,
}
struct Server {
    stop: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}
pub struct Remote {
    config: Mutex<Config>,
    server: Mutex<Option<Server>>,
    error: Mutex<Option<String>>,
}
impl Remote {
    pub fn open(data: &Path) -> Result<Self> {
        let path = data.join("remote-credentials.json");
        let config = if path.exists() {
            serde_json::from_slice(&std::fs::read(&path)?)?
        } else {
            let config = Config {
                settings: Settings::default(),
                token: storage::nonce()?,
            };
            storage::save(&path, &config)?;
            config
        };
        Ok(Self {
            config: Mutex::new(config),
            server: Mutex::new(None),
            error: Mutex::new(None),
        })
    }
    pub fn status(&self) -> PublicStatus {
        let config = self.config.lock().unwrap();
        PublicStatus {
            settings: config.settings.clone(),
            address: format!(
                "http://{}:{}/v1",
                if config.settings.lan {
                    "0.0.0.0"
                } else {
                    "127.0.0.1"
                },
                config.settings.port
            ),
            error: self.error.lock().unwrap().clone(),
        }
    }
    pub fn set_error(&self, error: &str) {
        *self.error.lock().unwrap() = Some(error.into());
    }
    pub fn stop(&self) {
        if let Some(server) = self.server.lock().unwrap().take() {
            server.stop.store(true, Ordering::Relaxed);
            let _ = server.thread.join();
        }
    }
    pub fn start(&self, app: &tauri::AppHandle) -> Result<()> {
        self.stop();
        *self.error.lock().unwrap() = None;
        let config = self.config.lock().unwrap().clone();
        if !config.settings.enabled {
            return Ok(());
        }
        ensure!(
            config.token.len() >= 32,
            "Regenerate the remote token before enabling API"
        );
        let listener = TcpListener::bind((
            if config.settings.lan {
                "0.0.0.0"
            } else {
                "127.0.0.1"
            },
            config.settings.port,
        ))
        .context("Remote API port unavailable; choose another port")?;
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let signal = stop.clone();
        let app = app.clone();
        let thread = std::thread::spawn(move || {
            while !signal.load(Ordering::Relaxed)
                && app.state::<AppState>().running.load(Ordering::Relaxed)
            {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
                        let response = match read_request(&mut stream, &config.token) {
                            Ok(request) => match dispatch(request, &app) {
                                Ok(body) => (200, body),
                                Err(_) => (
                                    400,
                                    serde_json::json!({"error":"Invalid action or unavailable playback"}),
                                ),
                            },
                            Err(code) => (
                                code,
                                serde_json::json!({"error":if code == 401 { "Bearer token required" } else { "Invalid or oversized HTTP request" }}),
                            ),
                        };
                        let _ = respond(&mut stream, response.0, &response.1);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(30))
                    }
                    Err(_) => break,
                }
            }
        });
        *self.server.lock().unwrap() = Some(Server { stop, thread });
        Ok(())
    }
}
struct Request {
    method: String,
    path: String,
    body: serde_json::Value,
}
fn read_request(stream: &mut TcpStream, token: &str) -> std::result::Result<Request, u16> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut bytes = vec![];
    let mut buf = [0u8; 1024];
    let header_end = loop {
        if Instant::now() > deadline || bytes.len() > 8192 {
            return Err(400);
        }
        let n = stream.read(&mut buf).map_err(|_| 400u16)?;
        if n == 0 {
            return Err(400);
        }
        bytes.extend_from_slice(&buf[..n]);
        if let Some(at) = bytes.windows(4).position(|b| b == b"\r\n\r\n") {
            break at + 4;
        }
    };
    if header_end > 8192 {
        return Err(400);
    }
    let header = std::str::from_utf8(&bytes[..header_end]).map_err(|_| 400u16)?;
    let mut lines = header.split("\r\n");
    let first: Vec<_> = lines.next().ok_or(400u16)?.split_whitespace().collect();
    if first.len() != 3
        || !matches!(first[0], "GET" | "POST")
        || !matches!(first[2], "HTTP/1.0" | "HTTP/1.1")
    {
        return Err(400);
    }
    let method = first[0].to_string();
    let path = first[1].to_string();
    let mut auth = None;
    let mut length = None;
    let mut json = false;
    for line in lines.filter(|s| !s.is_empty()) {
        let (key, value) = line.split_once(':').ok_or(400u16)?;
        let value = value.trim();
        match key.to_ascii_lowercase().as_str() {
            "authorization" => {
                if auth.is_some() {
                    return Err(400);
                }
                auth = Some(value);
            }
            "content-length" => {
                if length.is_some() {
                    return Err(400);
                }
                length = Some(value.parse::<usize>().map_err(|_| 400u16)?);
            }
            "content-type" => json = value.split(';').next() == Some("application/json"),
            "origin" | "transfer-encoding" => return Err(403),
            _ => {}
        }
    }
    let supplied = auth.and_then(|s| s.strip_prefix("Bearer ")).ok_or(401u16)?;
    if !token_matches(supplied, token) {
        return Err(401);
    }
    let length = length.unwrap_or(0);
    if length > 4096 || (method == "POST" && !json) {
        return Err(400);
    }
    while bytes.len() < header_end + length {
        if Instant::now() > deadline {
            return Err(400);
        }
        let n = stream.read(&mut buf).map_err(|_| 400u16)?;
        if n == 0 {
            return Err(400);
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    let body = if length == 0 {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes[header_end..header_end + length]).map_err(|_| 400u16)?
    };
    Ok(Request { method, path, body })
}
fn token_matches(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes()
        .zip(b.bytes())
        .fold(0u8, |difference, (x, y)| difference | (x ^ y))
        == 0
}
fn dispatch(request: Request, app: &tauri::AppHandle) -> Result<serde_json::Value> {
    let state = app.state::<AppState>();
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/v1/status") => {
            let s = state.engine.status();
            let queue = state.queue.lock().unwrap();
            let track = queue.get(s.index).map(|t| serde_json::json!({"id":t.id,"title":t.title,"artist":t.artist,"album":t.album,"duration":t.duration}));
            Ok(
                serde_json::json!({"playing":s.playing,"buffering":s.buffering,"position":s.position,"sample_rate":s.sample_rate,"underruns":s.underruns,"volume":state.settings.lock().unwrap().volume,"track":track}),
            )
        }
        ("GET", "/v1/queue") => Ok(
            serde_json::json!({"tracks":state.queue.lock().unwrap().iter().map(|t| serde_json::json!({"id":t.id,"title":t.title,"artist":t.artist,"duration":t.duration})).collect::<Vec<_>>()}),
        ),
        ("POST", "/v1/transport") => {
            transport_inner(
                request.body["action"].as_str().context("Missing action")?,
                app,
            )?;
            Ok(serde_json::json!({"ok":true}))
        }
        ("POST", "/v1/seek") => {
            seek(
                request.body["position"]
                    .as_f64()
                    .context("Missing position")?,
                state,
            )
            .map_err(anyhow::Error::msg)?;
            Ok(serde_json::json!({"ok":true}))
        }
        ("POST", "/v1/volume") => {
            let volume = request.body["volume"].as_f64().context("Missing volume")?;
            ensure!(
                volume.is_finite() && (0. ..=1.).contains(&volume),
                "Invalid volume"
            );
            let mut settings = state.settings.lock().unwrap().clone();
            settings.volume = volume as f32;
            set_dsp(settings, app.clone()).map_err(anyhow::Error::msg)?;
            Ok(serde_json::json!({"ok":true}))
        }
        _ => anyhow::bail!("Unknown route"),
    }
}
fn respond(stream: &mut TcpStream, code: u16, body: &serde_json::Value) -> std::io::Result<()> {
    let body = serde_json::to_vec(body)?;
    write!(
        stream,
        "HTTP/1.1 {code} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\r\n",
        if code == 200 { "OK" } else { "Error" },
        body.len()
    )?;
    stream.write_all(&body)
}
#[tauri::command]
pub async fn remote_configure(settings: Settings, app: tauri::AppHandle) -> CommandResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        if settings.port < 1024 {
            return Err("Выберите порт 1024–65535".into());
        }
        let services = app.state::<services::Services>();
        let old = services.remote.config.lock().unwrap().clone();
        services.remote.config.lock().unwrap().settings = settings;
        if let Err(e) = services.remote.start(&app) {
            *services.remote.config.lock().unwrap() = old;
            let _ = services.remote.start(&app);
            return Err(error(e));
        }
        storage::save(
            &app.state::<AppState>().data.join("remote-credentials.json"),
            &*services.remote.config.lock().unwrap(),
        )
        .map_err(error)
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub fn remote_token(services: State<services::Services>) -> String {
    services.remote.config.lock().unwrap().token.clone()
}
#[tauri::command]
pub async fn remote_rotate_token(app: tauri::AppHandle) -> CommandResult<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let services = app.state::<services::Services>();
        let token = storage::nonce().map_err(error)?;
        services.remote.config.lock().unwrap().token = token.clone();
        storage::save(
            &app.state::<AppState>().data.join("remote-credentials.json"),
            &*services.remote.config.lock().unwrap(),
        )
        .map_err(error)?;
        services.remote.start(&app).map_err(error)?;
        Ok(token)
    })
    .await
    .map_err(error)?
}
#[cfg(test)]
mod tests {
    use super::*;
    fn parse(raw: &str) -> std::result::Result<Request, u16> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let raw = raw.to_string();
        let sender = std::thread::spawn(move || {
            let mut socket = TcpStream::connect(address).unwrap();
            socket.write_all(raw.as_bytes()).unwrap();
        });
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let result = read_request(&mut socket, "fixture-token");
        sender.join().unwrap();
        result
    }
    #[test]
    fn auth_origin_and_request_bounds() {
        assert_eq!(parse("GET /v1/status HTTP/1.1\r\n\r\n").err(), Some(401));
        assert_eq!(
            parse("GET /v1/status HTTP/1.1\r\nAuthorization: Bearer wrong\r\n\r\n").err(),
            Some(401)
        );
        assert_eq!(parse("GET /v1/status HTTP/1.1\r\nAuthorization: Bearer fixture-token\r\nOrigin: http://example.invalid\r\n\r\n").err(), Some(403));
        assert!(
            parse("GET /v1/status HTTP/1.1\r\nAuthorization: Bearer fixture-token\r\n\r\n").is_ok()
        );
        assert_eq!(parse("POST /v1/volume HTTP/1.1\r\nAuthorization: Bearer fixture-token\r\nContent-Type: application/json\r\nContent-Length: 9000\r\n\r\n").err(), Some(400));
    }
}
