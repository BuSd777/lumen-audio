//! Durable per-service acknowledgements: a failed send never discards a listen.
use crate::{Track, online, storage};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Credentials {
    pub lastfm_enabled: bool,
    pub lastfm_api_key: String,
    pub lastfm_secret: String,
    pub lastfm_session: String,
    pub listenbrainz_enabled: bool,
    pub listenbrainz_token: String,
}
impl Credentials {
    pub fn validate(&self) -> Result<()> {
        for s in [
            &self.lastfm_api_key,
            &self.lastfm_secret,
            &self.lastfm_session,
            &self.listenbrainz_token,
        ] {
            ensure!(
                s.len() <= 4096 && !s.contains(['\r', '\n']),
                "Invalid credential length/characters"
            );
        }
        ensure!(
            !self.lastfm_enabled
                || (!self.lastfm_api_key.is_empty()
                    && !self.lastfm_secret.is_empty()
                    && !self.lastfm_session.is_empty()),
            "Last.fm needs API key, shared secret and an authorized session key"
        );
        ensure!(
            !self.listenbrainz_enabled || !self.listenbrainz_token.is_empty(),
            "Enter a ListenBrainz user token"
        );
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Listen {
    pub id: String,
    pub artist: String,
    pub title: String,
    pub album: String,
    pub duration: f64,
    pub started_at: u64,
    pub lastfm_pending: bool,
    pub listenbrainz_pending: bool,
    pub attempts: u32,
    pub next_attempt: u64,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Queue {
    listens: Vec<Listen>,
    last_result: String,
}
#[derive(Serialize)]
pub struct Status {
    pub lastfm_enabled: bool,
    pub lastfm_configured: bool,
    pub listenbrainz_enabled: bool,
    pub listenbrainz_configured: bool,
    pub pending: usize,
    pub last_result: String,
}
pub struct Scrobbler {
    pub credentials: Credentials,
    queue: Queue,
    path: PathBuf,
}
pub struct Submission {
    listen: Listen,
    credentials: Credentials,
}
pub struct Delivery {
    pub id: String,
    pub lastfm_ok: bool,
    pub listenbrainz_ok: bool,
    pub attempted: bool,
}
pub fn eligible(duration: f64, listened: f64) -> bool {
    duration.is_finite() && duration > 30. && listened >= (duration * 0.5).min(240.)
}
impl Scrobbler {
    pub fn open(data: &Path) -> Result<Self> {
        Ok(Self {
            credentials: storage::load(&data.join("scrobble-credentials.json"))?,
            queue: storage::load(&data.join("scrobble-queue.json"))?,
            path: data.join("scrobble-queue.json"),
        })
    }
    pub fn configure(&mut self, mut next: Credentials, data: &Path) -> Result<()> {
        // Blank password fields preserve saved values; clearing is an explicit action.
        for (new, old) in [
            (&mut next.lastfm_api_key, &self.credentials.lastfm_api_key),
            (&mut next.lastfm_secret, &self.credentials.lastfm_secret),
            (&mut next.lastfm_session, &self.credentials.lastfm_session),
            (
                &mut next.listenbrainz_token,
                &self.credentials.listenbrainz_token,
            ),
        ] {
            if new.is_empty() {
                *new = old.clone();
            }
        }
        next.validate()?;
        storage::save(&data.join("scrobble-credentials.json"), &next)?;
        self.credentials = next;
        self.retry()?;
        Ok(())
    }
    pub fn forget(&mut self, data: &Path) -> Result<()> {
        storage::save(
            &data.join("scrobble-credentials.json"),
            &Credentials::default(),
        )?;
        self.credentials = Credentials::default();
        Ok(())
    }
    pub fn status(&self) -> Status {
        Status {
            lastfm_enabled: self.credentials.lastfm_enabled,
            lastfm_configured: !self.credentials.lastfm_session.is_empty(),
            listenbrainz_enabled: self.credentials.listenbrainz_enabled,
            listenbrainz_configured: !self.credentials.listenbrainz_token.is_empty(),
            pending: self.queue.listens.len(),
            last_result: self.queue.last_result.clone(),
        }
    }
    pub fn enqueue(&mut self, track: &Track, started_at: u64) -> Result<bool> {
        if !self.credentials.lastfm_enabled && !self.credentials.listenbrainz_enabled {
            return Ok(false);
        }
        ensure!(
            self.queue.listens.len() < 100000,
            "Scrobble queue full; reconnect before recording more listens"
        );
        self.queue.listens.push(Listen {
            id: storage::nonce()?,
            artist: track.artist.clone(),
            title: track.title.clone(),
            album: track.album.clone(),
            duration: track.duration,
            started_at,
            lastfm_pending: self.credentials.lastfm_enabled,
            listenbrainz_pending: self.credentials.listenbrainz_enabled,
            attempts: 0,
            next_attempt: 0,
        });
        storage::save(&self.path, &self.queue)?;
        Ok(true)
    }
    pub fn prepare(&self) -> Option<Submission> {
        self.queue
            .listens
            .iter()
            .find(|l| {
                l.next_attempt <= storage::now()
                    && ((l.lastfm_pending && self.credentials.lastfm_enabled)
                        || (l.listenbrainz_pending && self.credentials.listenbrainz_enabled))
            })
            .map(|listen| Submission {
                listen: listen.clone(),
                credentials: self.credentials.clone(),
            })
    }
    pub fn commit(&mut self, delivery: Delivery) -> Result<()> {
        if let Some(listen) = self.queue.listens.iter_mut().find(|l| l.id == delivery.id) {
            if delivery.lastfm_ok {
                listen.lastfm_pending = false;
            }
            if delivery.listenbrainz_ok {
                listen.listenbrainz_pending = false;
            }
            listen.attempts = listen.attempts.saturating_add(1);
            listen.next_attempt =
                storage::now() + (30u64.saturating_mul(1u64 << listen.attempts.min(10))).min(21600);
            self.queue.last_result = if !listen.lastfm_pending && !listen.listenbrainz_pending { "Прослушивание отправлено" } else if delivery.attempted { "Нет подтверждения сервиса. Запись сохранена; повторим автоматически. Проверьте сеть и ключи." } else { "Ожидает включения сервиса" }.into();
        }
        self.queue
            .listens
            .retain(|l| l.lastfm_pending || l.listenbrainz_pending);
        storage::save(&self.path, &self.queue)
    }
    pub fn retry(&mut self) -> Result<()> {
        for l in &mut self.queue.listens {
            l.next_attempt = 0;
        }
        storage::save(&self.path, &self.queue)
    }
}
fn lastfm_parameters(listen: &Listen, credentials: &Credentials) -> BTreeMap<String, String> {
    let mut params = BTreeMap::from([
        ("method".into(), "track.scrobble".into()),
        ("api_key".into(), credentials.lastfm_api_key.clone()),
        ("sk".into(), credentials.lastfm_session.clone()),
        ("artist[0]".into(), listen.artist.clone()),
        ("track[0]".into(), listen.title.clone()),
        ("album[0]".into(), listen.album.clone()),
        ("timestamp[0]".into(), listen.started_at.to_string()),
        ("duration[0]".into(), (listen.duration as u64).to_string()),
    ]);
    let mut signed = params
        .iter()
        .map(|(k, v)| format!("{k}{v}"))
        .collect::<String>();
    signed.push_str(&credentials.lastfm_secret);
    use md5::{Digest, Md5};
    params.insert(
        "api_sig".into(),
        format!("{:x}", Md5::digest(signed.as_bytes())),
    );
    params.insert("format".into(), "json".into());
    params
}
impl Submission {
    pub fn send(self) -> Delivery {
        self.send_to(
            "https://ws.audioscrobbler.com/2.0/",
            "https://api.listenbrainz.org/1/submit-listens",
        )
    }
    fn send_to(self, lastfm: &str, listenbrainz: &str) -> Delivery {
        let l = &self.listen;
        let c = &self.credentials;
        let mut result = Delivery {
            id: l.id.clone(),
            lastfm_ok: false,
            listenbrainz_ok: false,
            attempted: false,
        };
        let Ok(client) = online::client(12) else {
            return result;
        };
        if l.lastfm_pending && c.lastfm_enabled {
            result.attempted = true;
            result.lastfm_ok = (|| -> Result<bool> {
                let response: serde_json::Value = client
                    .post(lastfm)
                    .form(&lastfm_parameters(l, c))
                    .send()?
                    .error_for_status()?
                    .json()?;
                Ok(response.get("error").is_none()
                    && response
                        .pointer("/scrobbles/@attr/accepted")
                        .is_some_and(|v| v.as_str() == Some("1") || v.as_u64() == Some(1)))
            })()
            .unwrap_or(false);
        }
        if l.listenbrainz_pending && c.listenbrainz_enabled {
            result.attempted = true;
            result.listenbrainz_ok = (|| -> Result<bool> {
                let response: serde_json::Value = client.post(listenbrainz).header("Authorization", format!("Token {}", c.listenbrainz_token)).json(&serde_json::json!({"listen_type":"single","payload":[{"listened_at":l.started_at,"track_metadata":{"artist_name":l.artist,"track_name":l.title,"release_name":l.album,"additional_info":{"duration_ms":(l.duration*1000.) as u64,"submission_client":"Lumen Audio"}}}]})).send()?.error_for_status()?.json()?;
                Ok(response["status"] == "ok")
            })().unwrap_or(false);
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scrobble_threshold_uses_listened_time() {
        assert!(!eligible(30., 30.));
        assert!(!eligible(300., 149.));
        assert!(eligible(300., 150.));
        assert!(eligible(3600., 240.));
        assert!(!eligible(f64::NAN, 300.));
    }
    #[test]
    fn per_service_ack_survives_restart_and_retry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scrobble-queue.json");
        let listen = Listen {
            id: "fixture".into(),
            artist: "Test signals".into(),
            title: "Silence".into(),
            album: "Fixture".into(),
            duration: 120.,
            started_at: 1,
            lastfm_pending: true,
            listenbrainz_pending: true,
            attempts: 0,
            next_attempt: 0,
        };
        storage::save(
            &path,
            &Queue {
                listens: vec![listen],
                last_result: String::new(),
            },
        )
        .unwrap();
        let mut s = Scrobbler::open(dir.path()).unwrap();
        s.commit(Delivery {
            id: "fixture".into(),
            lastfm_ok: true,
            listenbrainz_ok: false,
            attempted: true,
        })
        .unwrap();
        let mut s = Scrobbler::open(dir.path()).unwrap();
        assert_eq!(s.status().pending, 1);
        assert!(!s.queue.listens[0].lastfm_pending);
        s.retry().unwrap();
        assert_eq!(s.queue.listens[0].next_attempt, 0);
        s.commit(Delivery {
            id: "fixture".into(),
            lastfm_ok: false,
            listenbrainz_ok: true,
            attempted: true,
        })
        .unwrap();
        assert_eq!(Scrobbler::open(dir.path()).unwrap().status().pending, 0);
    }
    #[test]
    fn service_http_payloads_and_acknowledgements_use_only_loopback() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
            time::Duration,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let server = std::thread::spawn(move || {
            let mut requests = vec![];
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                socket
                    .set_write_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut bytes = vec![];
                loop {
                    let mut buffer = [0u8; 4096];
                    let n = socket.read(&mut buffer).unwrap();
                    assert!(n > 0);
                    bytes.extend_from_slice(&buffer[..n]);
                    if let Some(end) = bytes.windows(4).position(|v| v == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&bytes[..end]).to_lowercase();
                        let length = headers
                            .lines()
                            .find_map(|v| {
                                v.strip_prefix("content-length:")
                                    .and_then(|v| v.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if bytes.len() >= end + 4 + length {
                            break;
                        }
                    }
                }
                let request = String::from_utf8(bytes).unwrap();
                let response = if request.starts_with("POST /lastfm ") {
                    r#"{"scrobbles":{"@attr":{"accepted":"1"}}}"#
                } else {
                    r#"{"status":"ok"}"#
                };
                write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{response}", response.len()).unwrap();
                requests.push(request);
            }
            requests
        });
        let listen = Listen {
            id: "test-id".into(),
            artist: "Test signals".into(),
            title: "Quiet test".into(),
            album: "Synthetic".into(),
            duration: 120.,
            started_at: 1,
            lastfm_pending: true,
            listenbrainz_pending: true,
            attempts: 0,
            next_attempt: 0,
        };
        let credentials = Credentials {
            lastfm_enabled: true,
            lastfm_api_key: "fixture-key".into(),
            lastfm_secret: "fixture-secret".into(),
            lastfm_session: "fixture-session".into(),
            listenbrainz_enabled: true,
            listenbrainz_token: "fixture-token".into(),
        };
        let delivery = Submission {
            listen,
            credentials,
        }
        .send_to(
            &format!("{address}/lastfm"),
            &format!("{address}/listenbrainz"),
        );
        assert!(delivery.lastfm_ok && delivery.listenbrainz_ok);
        let requests = server.join().unwrap();
        assert!(requests[0].contains("api_sig="));
        assert!(!requests[0].contains("fixture-secret"));
        assert!(
            requests[1]
                .to_lowercase()
                .contains("authorization: token fixture-token")
        );
        assert!(requests[1].contains("listened_at") && requests[1].contains("Quiet test"));
    }
}
