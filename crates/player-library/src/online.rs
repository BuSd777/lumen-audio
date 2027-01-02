//! User-selected HTTP sources only. No catalog scraping or implicit subscriptions.
use crate::storage;
use anyhow::{Context, Result, bail, ensure};
use quick_xml::{Reader, events::Event};
use reqwest::{Url, blocking::Client};
pub type HttpUrl = Url;
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

pub fn url(input: &str) -> Result<Url> {
    ensure!(input.len() <= 8192, "URL too long");
    let u = Url::parse(input.trim()).context("Enter a complete HTTP(S) URL")?;
    ensure!(
        matches!(u.scheme(), "http" | "https")
            && u.host_str().is_some()
            && u.username().is_empty()
            && u.password().is_none(),
        "Only HTTP(S) URLs without embedded credentials are supported"
    );
    Ok(u)
}
pub fn client(timeout: u64) -> Result<Client> {
    Ok(Client::builder()
        .user_agent("LumenAudio/0.2")
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(timeout))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()?)
}
pub fn fetch_text(input: &str) -> Result<(String, Url)> {
    let response = client(20)?
        .get(url(input)?)
        .send()
        .map_err(|e| e.without_url())?
        .error_for_status()
        .map_err(|e| e.without_url())?;
    let base = url(response.url().as_str())?;
    let mut bytes = vec![];
    response.take(4_000_001).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 4_000_000, "Feed/playlist exceeds 4 MB");
    Ok((
        String::from_utf8(bytes).context("Feed/playlist must be UTF-8")?,
        base,
    ))
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Station {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub favorite: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    pub id: i64,
    pub title: String,
    pub url: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Episode {
    pub id: i64,
    pub subscription: i64,
    pub guid: String,
    pub title: String,
    pub url: String,
    pub published: String,
    pub duration: f64,
    pub position: f64,
    pub downloaded: Option<PathBuf>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OnlineLibrary {
    pub stations: Vec<Station>,
    pub subscriptions: Vec<Subscription>,
    pub episodes: Vec<Episode>,
    next_id: i64,
}
impl OnlineLibrary {
    fn id(&mut self) -> i64 {
        self.next_id = self.next_id.min(0) - 1;
        self.next_id
    }
    pub fn add_station(&mut self, name: &str, address: &str) -> Result<i64> {
        let address = url(address)?.to_string();
        ensure!(
            !name.trim().is_empty() && name.len() <= 300,
            "Station name must be 1–300 characters"
        );
        if let Some(s) = self.stations.iter().find(|s| s.url == address) {
            return Ok(s.id);
        }
        let id = self.id();
        self.stations.push(Station {
            id,
            name: name.trim().into(),
            url: address,
            favorite: true,
        });
        Ok(id)
    }
    pub fn merge_feed(&mut self, address: &str, xml: &str, base: &Url) -> Result<i64> {
        let address = url(address)?.to_string();
        let (title, episodes) = parse_feed(xml, base)?;
        let id = if let Some(s) = self.subscriptions.iter_mut().find(|s| s.url == address) {
            s.title = title;
            s.id
        } else {
            let id = self.id();
            self.subscriptions.push(Subscription {
                id,
                title,
                url: address,
            });
            id
        };
        for mut e in episodes {
            e.subscription = id;
            if let Some(old) = self
                .episodes
                .iter_mut()
                .find(|old| old.subscription == id && old.guid == e.guid)
            {
                old.title = e.title;
                old.url = e.url;
                old.published = e.published;
                if e.duration > 0. {
                    old.duration = e.duration;
                }
            } else {
                e.id = self.id();
                self.episodes.push(e);
            }
        }
        Ok(id)
    }
    pub fn checkpoint(&mut self, id: i64, position: f64) -> bool {
        if position.is_finite()
            && let Some(e) = self.episodes.iter_mut().find(|e| e.id == id)
        {
            e.position = position.max(0.).min(if e.duration > 0. {
                e.duration
            } else {
                f64::MAX
            });
            return true;
        }
        false
    }
}
pub fn parse_playlist(text: &str, base: &Url) -> Result<Vec<(String, String)>> {
    ensure!(
        !text.contains("#EXT-X-"),
        "HLS is not supported; choose a direct Icecast/MP3/AAC/Ogg stream"
    );
    let text = text.trim_start_matches('\u{feff}');
    let mut entries = std::collections::BTreeMap::<u32, (String, String)>::new();
    let mut result = vec![];
    let mut name = String::new();
    let pls = text
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("[playlist]");
    for line in text.lines().map(str::trim).filter(|s| !s.is_empty()) {
        if pls {
            if let Some((key, value)) = line.split_once('=') {
                let key = key.to_ascii_lowercase();
                if let Some(n) = key.strip_prefix("file").and_then(|n| n.parse::<u32>().ok()) {
                    entries.entry(n).or_default().1 = value.trim().into();
                }
                if let Some(n) = key
                    .strip_prefix("title")
                    .and_then(|n| n.parse::<u32>().ok())
                {
                    entries.entry(n).or_default().0 = value.trim().into();
                }
            }
        } else if let Some(info) = line.strip_prefix("#EXTINF:") {
            name = info.split_once(',').map_or("", |(_, t)| t).trim().into();
        } else if !line.starts_with('#') {
            result.push((std::mem::take(&mut name), line.to_string()));
        }
    }
    if pls {
        result = entries.into_values().collect();
    }
    ensure!(result.len() <= 500, "Playlist exceeds 500 stations");
    let result = result
        .into_iter()
        .map(|(name, address)| {
            let address = base.join(&address)?;
            let address = url(address.as_str())?.to_string();
            Ok((
                if name.is_empty() {
                    "Радиостанция".into()
                } else {
                    name
                },
                address,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(!result.is_empty(), "No HTTP(S) streams found in playlist");
    Ok(result)
}
pub fn parse_feed(xml: &str, base: &Url) -> Result<(String, Vec<Episode>)> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().expand_empty_elements = true;
    let mut stack: Vec<String> = vec![];
    let mut current: Option<Episode> = None;
    let mut title = String::new();
    let mut episodes = vec![];
    let mut root_ok = false;
    loop {
        match reader.read_event()? {
            Event::DocType(_) => bail!("DTD is not supported"),
            Event::Start(ref e) => {
                let local = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if stack.is_empty() {
                    root_ok = matches!(local.as_str(), "rss" | "feed" | "RDF");
                }
                if matches!(local.as_str(), "item" | "entry") {
                    ensure!(current.is_none(), "Nested feed entry");
                    current = Some(Episode::default());
                }
                if matches!(local.as_str(), "enclosure" | "link")
                    && let Some(item) = current.as_mut()
                {
                    let mut address = None;
                    let mut rel = String::new();
                    for a in e.attributes() {
                        let a = a?;
                        let v = a.unescape_value()?.into_owned();
                        match a.key.as_ref() {
                            b"url" | b"href" => address = Some(v),
                            b"rel" => rel = v,
                            _ => {}
                        }
                    }
                    if (local == "enclosure" || rel == "enclosure")
                        && let Some(address) = address
                    {
                        item.url = url(base.join(&address)?.as_str())?.to_string();
                    }
                }
                ensure!(stack.len() < 128, "Feed nesting too deep");
                stack.push(local);
            }
            Event::Text(e) => {
                let value = quick_xml::escape::unescape(&e.xml_content()?)?.into_owned();
                feed_text(&stack, &mut current, &mut title, &value);
            }
            Event::GeneralRef(e) => {
                let entity = format!("&{};", e.decode()?);
                feed_text(
                    &stack,
                    &mut current,
                    &mut title,
                    &quick_xml::escape::unescape(&entity)?,
                );
            }
            Event::CData(e) => feed_text(&stack, &mut current, &mut title, &e.decode()?),
            Event::End(e) => {
                let local = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if matches!(local.as_str(), "item" | "entry")
                    && let Some(mut item) = current.take()
                    && !item.url.is_empty()
                {
                    if item.guid.is_empty() {
                        item.guid = item.url.clone();
                    }
                    item.title = item.title.trim().into();
                    if item.title.is_empty() {
                        item.title = "Эпизод".into();
                    }
                    episodes.push(item);
                    ensure!(episodes.len() <= 20000, "Feed exceeds 20000 episodes");
                }
                stack.pop();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let title = title.trim().to_string();
    ensure!(
        root_ok && stack.is_empty() && current.is_none() && !title.is_empty(),
        "Not an RSS/Atom podcast feed with a title"
    );
    Ok((title, episodes))
}
fn feed_text(stack: &[String], current: &mut Option<Episode>, title: &mut String, value: &str) {
    let key = stack.last().map(String::as_str).unwrap_or("");
    if let Some(item) = current {
        match key {
            "title" => item.title.push_str(value),
            "guid" | "id" => item.guid.push_str(value),
            "pubDate" | "published" => item.published.push_str(value.trim()),
            "duration" => {
                item.duration = value
                    .trim()
                    .split(':')
                    .try_fold(0f64, |n, v| v.parse::<f64>().ok().map(|v| n * 60. + v))
                    .filter(|v| v.is_finite() && *v >= 0.)
                    .unwrap_or(0.);
            }
            _ => {}
        }
    } else if key == "title"
        && stack
            .iter()
            .rev()
            .nth(1)
            .is_some_and(|s| matches!(s.as_str(), "channel" | "feed"))
    {
        title.push_str(value);
    }
}
pub fn download_episode(episode: &Episode, data: &Path) -> Result<PathBuf> {
    let address = url(&episode.url)?;
    let ext = Path::new(address.path())
        .extension()
        .and_then(|v| v.to_str())
        .filter(|v| {
            matches!(
                v.to_ascii_lowercase().as_str(),
                "mp3" | "m4a" | "mp4" | "aac" | "ogg" | "opus" | "flac" | "wav"
            )
        })
        .unwrap_or("mp3");
    let root = data.join("podcasts");
    std::fs::create_dir_all(&root)?;
    let path = root.join(format!("episode-{}.{}", episode.id.unsigned_abs(), ext));
    if path.is_file() {
        return Ok(path);
    }
    let stage = root.join(format!(".download-{}.{}", storage::nonce()?, ext));
    let result = (|| -> Result<()> {
        let mut response = client(120)?
            .get(address)
            .send()
            .map_err(|e| e.without_url())?
            .error_for_status()
            .map_err(|e| e.without_url())?
            .take(512 * 1024 * 1024 + 1);
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&stage)?;
        let length = std::io::copy(&mut response, &mut file)?;
        ensure!(
            length > 0 && length <= 512 * 1024 * 1024,
            "Episode must be 1 byte–512 MiB"
        );
        file.flush()?;
        file.sync_all()?;
        drop(file);
        let mut decoder = player_audio::decoder::Decoder::open(&stage)
            .context("Downloaded episode is not supported audio")?;
        ensure!(
            decoder.next_stereo()?.is_some(),
            "Downloaded episode contains no audio"
        );
        drop(decoder);
        ensure!(
            !path.exists(),
            "Download already exists; refresh the episode list"
        );
        std::fs::rename(&stage, &path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(stage);
    }
    result?;
    Ok(path)
}
