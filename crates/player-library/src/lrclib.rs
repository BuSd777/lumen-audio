//! Bounded LRCLIB requests; callers run this off the UI and audio threads.
use crate::lyrics::{Lyrics, parse_lrc};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{io::Read, time::Duration};
pub const ENDPOINT: &str = "https://lrclib.net";
pub struct Query<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    pub duration: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    track_name: String,
    artist_name: String,
    duration: f64,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
    #[serde(default)]
    instrumental: bool,
}
fn normalized(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
fn choose(records: Vec<Record>, query: &Query<'_>) -> Option<Lyrics> {
    let mut plain = None;
    for r in records {
        if normalized(&r.track_name) != normalized(query.title)
            || normalized(&r.artist_name) != normalized(query.artist)
            || !r.duration.is_finite()
            || (r.duration - query.duration).abs() > (query.duration * 0.02).max(2.)
        {
            continue;
        }
        let mut lyrics = parse_lrc(r.synced_lyrics.as_deref().unwrap_or(""));
        lyrics.source = "LRCLIB".into();
        if lyrics.synchronized {
            return Some(lyrics);
        }
        if let Some(text) = r.plain_lyrics.filter(|s| !s.trim().is_empty()) {
            lyrics.plain = text;
            plain = Some(lyrics);
        } else if r.instrumental {
            lyrics.plain = "Инструментальный трек · LRCLIB".into();
            plain = Some(lyrics);
        }
    }
    plain
}
fn json(response: reqwest::blocking::Response) -> Result<serde_json::Value> {
    let mut bytes = vec![];
    response
        .error_for_status()?
        .take(2_000_001)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 2_000_000, "LRCLIB response too large");
    Ok(serde_json::from_slice(&bytes)?)
}
pub fn lookup(endpoint: &str, query: &Query<'_>) -> Result<Option<Lyrics>> {
    if query.title.is_empty()
        || query.artist.is_empty()
        || !query.duration.is_finite()
        || query.duration <= 0.
    {
        return Ok(None);
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .connect_timeout(Duration::from_secs(3))
        .user_agent("LumenAudio/0.1.0 (local music player)")
        .build()?;
    let response = client
        .get(format!("{endpoint}/api/get"))
        .query(&[
            ("track_name", query.title.to_owned()),
            ("artist_name", query.artist.to_owned()),
            ("album_name", query.album.to_owned()),
            ("duration", query.duration.round().to_string()),
        ])
        .send()?;
    let exact = if response.status() == reqwest::StatusCode::NOT_FOUND {
        None
    } else {
        choose(vec![serde_json::from_value(json(response)?)?], query)
    };
    if exact.as_ref().is_some_and(|l| l.synchronized) {
        return Ok(exact);
    }
    let response = client
        .get(format!("{endpoint}/api/search"))
        .query(&[("track_name", query.title), ("artist_name", query.artist)])
        .send()?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(exact);
    }
    let records = serde_json::from_value(json(response)?)?;
    Ok(choose(records, query).or(exact))
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, net::TcpListener};
    #[test]
    fn offline_http_mock_checks_query_fallback_and_identity() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", server.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            for i in 0..2 {
                let (mut stream, _) = server.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut request = [0; 4096];
                let n = stream.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..n]);
                assert!(request.starts_with(if i == 0 {
                    "GET /api/get?"
                } else {
                    "GET /api/search?"
                }));
                assert!(request.contains("track_name=Original+test"));
                let body = if i == 0 {
                    "{}"
                } else {
                    r#"[{"trackName":"Original test","artistName":"Tester","duration":30,"syncedLyrics":"[00:00.00]First test line\n[00:02.50]Second test line"},{"trackName":"Wrong","artistName":"Tester","duration":30,"syncedLyrics":"[00:00.00]Do not select"}]"#
                };
                write!(stream, "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", if i == 0 { "404 Not Found" } else { "200 OK" }, body.len()).unwrap();
            }
        });
        let result = lookup(
            &endpoint,
            &Query {
                title: "Original test",
                artist: "Tester",
                album: "Tests",
                duration: 30.,
            },
        )
        .unwrap()
        .unwrap();
        assert!(result.synchronized);
        assert_eq!(result.lines[1].at_ms, 2500);
        assert_eq!(result.source, "LRCLIB");
        thread.join().unwrap();
    }
    #[test]
    fn wrong_record_and_duration_are_rejected() {
        let query = Query {
            title: "test",
            artist: "tester",
            album: "",
            duration: 30.,
        };
        let records = serde_json::from_str(r#"[{"trackName":"test","artistName":"other","duration":30},{"trackName":"test","artistName":"tester","duration":90}]"#).unwrap();
        assert!(choose(records, &query).is_none());
    }
}
