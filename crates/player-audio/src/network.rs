//! Non-seekable HTTP/Icecast source; bounded memory, connect/read timeouts.
use anyhow::{Context, Result, ensure};
use std::{
    io::{self, Read, Seek, SeekFrom},
    sync::{
        Mutex,
        mpsc::{self, Receiver},
    },
    time::Duration,
};
use symphonia::core::io::MediaSource;
enum Message {
    Header(Option<u64>, usize, String),
    Data(Vec<u8>),
    Error,
    End,
}
// Await capacity without blocking the current-thread HTTP reactor. Read
// deadlines run only while reading a chunk, never while playback is paused.
async fn send(tx: &mpsc::SyncSender<Message>, mut message: Message) -> bool {
    loop {
        match tx.try_send(message) {
            Ok(()) => return true,
            Err(mpsc::TrySendError::Disconnected(_)) => return false,
            Err(mpsc::TrySendError::Full(pending)) => message = pending,
        }
        tokio::time::sleep(Duration::from_millis(3)).await;
    }
}
pub struct NetworkSource {
    rx: Mutex<Receiver<Message>>,
    pending: io::Cursor<Vec<u8>>,
    length: Option<u64>,
    interval: usize,
    remaining: usize,
    ended: bool,
}
impl NetworkSource {
    pub fn open(address: &str) -> Result<(Self, String)> {
        let address = reqwest::Url::parse(address)?;
        ensure!(
            matches!(address.scheme(), "http" | "https")
                && address.username().is_empty()
                && address.password().is_none(),
            "Only HTTP(S) streams without embedded credentials are supported"
        );
        let (tx, rx) = mpsc::sync_channel(8);
        std::thread::Builder::new()
            .name("lumen-http-audio".into())
            .spawn(move || {
                let result = (|| -> Result<()> {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?;
                    runtime.block_on(async {
                        let client = reqwest::Client::builder()
                            .user_agent("LumenAudio/0.2")
                            .connect_timeout(Duration::from_secs(5))
                            .redirect(reqwest::redirect::Policy::limited(5))
                            .build()?;
                        let mut response = tokio::time::timeout(
                            Duration::from_secs(10),
                            client.get(address).header("Icy-MetaData", "0").send(),
                        )
                        .await??
                        .error_for_status()?;
                        let interval = response
                            .headers()
                            .get("icy-metaint")
                            .and_then(|v| v.to_str().ok())
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(0);
                        let mime = response
                            .headers()
                            .get("content-type")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_lowercase();
                        let ext = if mime.contains("mpeg") {
                            "mp3"
                        } else if mime.contains("aac") {
                            "aac"
                        } else if mime.contains("ogg") {
                            "ogg"
                        } else if mime.contains("flac") {
                            "flac"
                        } else if mime.contains("wav") {
                            "wav"
                        } else {
                            ""
                        };
                        if tx
                            .send(Message::Header(
                                response.content_length(),
                                interval,
                                ext.into(),
                            ))
                            .is_err()
                        {
                            return Ok(());
                        }
                        while let Some(bytes) =
                            tokio::time::timeout(Duration::from_secs(8), response.chunk()).await??
                        {
                            for chunk in bytes.chunks(32768) {
                                if !send(&tx, Message::Data(chunk.to_vec())).await {
                                    return Ok(());
                                }
                            }
                        }
                        let _ = send(&tx, Message::End).await;
                        Ok(())
                    })
                })();
                if result.is_err() {
                    let _ = tx.send(Message::Error);
                }
            })?;
        match rx
            .recv_timeout(Duration::from_secs(12))
            .context("Stream connection timed out")?
        {
            Message::Header(length, interval, ext) => Ok((
                Self {
                    rx: Mutex::new(rx),
                    pending: io::Cursor::new(vec![]),
                    length,
                    interval,
                    remaining: interval,
                    ended: false,
                },
                ext,
            )),
            _ => anyhow::bail!("Cannot open HTTP audio stream; check its address and network"),
        }
    }
    fn read_raw(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.ended {
            return Ok(0);
        }
        loop {
            let n = self.pending.read(out)?;
            if n > 0 || out.is_empty() {
                return Ok(n);
            }
            match self
                .rx
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(10))
            {
                Ok(Message::Data(bytes)) => self.pending = io::Cursor::new(bytes),
                Ok(Message::End) => {
                    self.ended = true;
                    return Ok(0);
                }
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "HTTP audio interrupted; retry the station",
                    ));
                }
            }
        }
    }
}
impl Read for NetworkSource {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        if self.interval == 0 {
            return self.read_raw(out);
        }
        if self.remaining == 0 {
            let mut size = [0u8];
            if self.read_raw(&mut size)? == 0 {
                return Ok(0);
            }
            let mut left = size[0] as usize * 16;
            let mut discard = [0u8; 4080];
            while left > 0 {
                let n = self.read_raw(&mut discard[..left])?;
                if n == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                left -= n;
            }
            self.remaining = self.interval;
        }
        let max = out.len().min(self.remaining);
        let n = self.read_raw(&mut out[..max])?;
        self.remaining -= n;
        Ok(n)
    }
}
impl Seek for NetworkSource {
    fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
        Err(io::ErrorKind::Unsupported.into())
    }
}
impl MediaSource for NetworkSource {
    fn is_seekable(&self) -> bool {
        false
    }
    fn byte_len(&self) -> Option<u64> {
        if self.interval == 0 {
            self.length
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icy_blocks_are_removed_and_eof_stays_eof() {
        let (tx, rx) = mpsc::sync_channel(8);
        let mut bytes = b"abcd".to_vec();
        bytes.push(1);
        bytes.extend_from_slice(&[b'x'; 16]);
        bytes.extend_from_slice(b"efgh");
        bytes.push(0);
        tx.send(Message::Data(bytes)).unwrap();
        tx.send(Message::End).unwrap();
        let mut source = NetworkSource {
            rx: Mutex::new(rx),
            pending: io::Cursor::new(vec![]),
            length: None,
            interval: 4,
            remaining: 4,
            ended: false,
        };
        let mut out = vec![];
        source.read_to_end(&mut out).unwrap();
        assert_eq!(out, b"abcdefgh");
        assert_eq!(source.read(&mut [0u8; 1]).unwrap(), 0);
    }
    #[test]
    fn http_native_decoder_reads_only_a_loopback_test_signal() {
        use std::{io::Write, net::TcpListener, path::Path};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            socket
                .set_write_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut request = [0u8; 4096];
            let _ = socket.read(&mut request).unwrap();
            let bytes = std::fs::read(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.wav"),
            )
            .unwrap();
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).unwrap();
            socket.write_all(&bytes).unwrap();
        });
        let address = format!("http://127.0.0.1:{port}/stream");
        let mut decoder = crate::decoder::Decoder::open(Path::new(&address)).unwrap();
        assert_eq!(decoder.sample_rate, 48000);
        let mut frames = 0;
        while let Some(packet) = decoder.next_stereo().unwrap() {
            frames += packet.len();
        }
        assert!(frames > 0);
        server.join().unwrap();
    }
    #[test]
    fn backpressure_does_not_block_http_reactor_or_truncate_a_large_source() {
        use std::{io::Write, net::TcpListener};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let payload = vec![42u8; 2_000_000];
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            socket
                .set_write_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut request = [0u8; 4096];
            assert!(socket.read(&mut request).unwrap() > 0);
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                payload.len()
            )
            .unwrap();
            socket.write_all(&payload).unwrap();
        });
        let (mut source, _) =
            NetworkSource::open(&format!("http://127.0.0.1:{port}/stream")).unwrap();
        // Let the bounded channel fill before the decoder consumes anything.
        std::thread::sleep(Duration::from_millis(120));
        let mut bytes = vec![];
        source.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes.len(), 2_000_000);
        assert!(bytes.iter().all(|v| *v == 42));
        server.join().unwrap();
    }
}
