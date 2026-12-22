use super::{
    LyricsProvider, Payload, Query,
    lrc::{self, Source},
};
use anyhow::{Result, bail, ensure};
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use std::time::{Duration, Instant};

pub struct Lrclib {
    client: Client,
    next: Instant,
    cooldown: Option<Instant>,
    base: String,
    incomplete: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Record {
    track_name: String,
    artist_name: String,
    duration: f64,
    instrumental: bool,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

pub fn stripped(s: &str) -> &str {
    strip_suffixes(s, false)
}
fn strip_suffixes(s: &str, identity: bool) -> &str {
    let mut s = s.trim();
    while let Some((i, sep)) = s.rmatch_indices(['(', '[', '-', '–', '—']).next() {
        if matches!(sep, "-" | "–" | "—") && !s[..i].ends_with(' ') {
            break;
        }
        let suffix = s[i + sep.len()..]
            .trim()
            .trim_end_matches([')', ']'])
            .to_lowercase();
        if identity
            && !matches!(
                suffix.as_str(),
                "official video"
                    | "official visualizer"
                    | "official lyric video"
                    | "official music visualizer"
                    | "official music video"
                    | "official audio"
                    | "lyrics"
                    | "lyric video"
                    | "visualizer"
                    | "hd"
                    | "4k"
            )
        {
            break;
        }
        if ![
            "feat.",
            "feat ",
            "ft.",
            "ft ",
            "featuring ",
            "remaster",
            "live",
            "explicit",
            "radio edit",
            "official video",
            "official visualizer",
            "official lyric video",
            "official music visualizer",
            "official music video",
            "official audio",
            "lyrics",
            "lyric video",
            "visualizer",
            "audio",
            "video",
            "hd",
            "4k",
            "deluxe",
            "single version",
            "album version",
            "mono",
            "stereo",
        ]
        .iter()
        .any(|key| {
            suffix.strip_prefix(key).is_some_and(|rest| {
                key.ends_with([' ', '.'])
                    || rest.is_empty()
                    || rest.starts_with(|c: char| !c.is_alphanumeric())
                    || (*key == "remaster" && (rest == "ed" || rest.starts_with("ed ")))
            })
        }) && !suffix
            .split_whitespace()
            .any(|w| matches!(w, "remaster" | "remastered"))
        {
            break;
        }
        if s[..i].trim().is_empty() {
            break;
        }
        s = s[..i].trim_end();
    }
    s
}
pub(super) fn normalized(s: &str) -> String {
    stripped(s)
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
pub fn key(q: &Query) -> String {
    // Search may ignore versions. Cache and offset identity must not.
    let part = |v: &str| {
        strip_suffixes(v, true)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
            .replace('%', "%25")
            .replace('|', "%7c")
    };
    format!(
        "v2|{}|{}|{:.0}",
        part(&q.artist),
        part(&q.title),
        q.duration
    )
}

fn similarity(a: &str, b: &str) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.;
    }
    if a == b {
        return 1.;
    }
    let a: Vec<_> = a.chars().take(256).collect();
    let b: Vec<_> = b.chars().take(256).collect();
    let mut row: Vec<_> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let old = row[j + 1];
            row[j + 1] = (old + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(x != y));
            diagonal = old;
        }
    }
    1. - row[b.len()] as f64 / a.len().max(b.len()) as f64
}
fn best(q: &Query, records: Vec<Record>) -> Option<Payload> {
    let title = normalized(&q.title);
    let artist = normalized(&q.artist);
    records
        .into_iter()
        .filter_map(|r| {
            let diff = if q.duration > 0. {
                (r.duration - q.duration).abs()
            } else {
                0.
            };
            if diff > 3. {
                return None;
            }
            let ts = similarity(&title, &normalized(&r.track_name));
            let ars = similarity(&artist, &normalized(&r.artist_name));
            if ts < 0.72 || ars < 0.64 {
                return None;
            }
            let duration = if q.duration > 0. {
                q.duration
            } else {
                r.duration
            };
            let payload = if r.instrumental {
                Payload::Instrumental
            } else if let Some(text) = r.synced_lyrics
                && lrc::parse(&text, duration, Source::Lrclib).is_some()
            {
                Payload::Synced(text)
            } else {
                Payload::Plain(r.plain_lyrics.filter(|s| !s.trim().is_empty())?, duration)
            };
            let score = ts * 2. + ars - diff * 0.04;
            Some((!matches!(payload, Payload::Plain(..)), score, payload))
        })
        .max_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)))
        .map(|v| v.2)
}

impl Lrclib {
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .user_agent(concat!(
                "Glyphwave/",
                env!("CARGO_PKG_VERSION"),
                " (Windows desktop synced lyrics)"
            ))
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(6))
            .build()?;
        Ok(Self {
            client,
            next: Instant::now(),
            cooldown: None,
            incomplete: false,
            base: "https://lrclib.net/api".into(),
        })
    }
    async fn request(&mut self, path: &str, params: &[(&str, &str)]) -> Result<Vec<Record>> {
        if self.cooldown.is_some_and(|end| end > Instant::now()) {
            bail!("Provider cooling down");
        }
        tokio::time::sleep_until(self.next.into()).await;
        self.next = Instant::now() + Duration::from_millis(800);
        let mut response = self
            .client
            .get(format!("{}/{path}", self.base))
            .query(params)
            .send()
            .await?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(Vec::new());
        }
        if !response.status().is_success() {
            let seconds = response
                .headers()
                .get("retry-after")
                .and_then(|s| s.to_str().ok()?.parse::<u32>().ok())
                .unwrap_or(if response.status() == StatusCode::TOO_MANY_REQUESTS {
                    60
                } else {
                    5
                });
            self.cooldown = Some(Instant::now() + Duration::from_secs(u64::from(seconds.max(1))));
            bail!("Lyrics service returned {}", response.status());
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(bytes.len() + chunk.len() <= 4_000_000, "Response too large");
            bytes.extend_from_slice(&chunk);
        }
        Ok(if path == "get" {
            vec![serde_json::from_slice(&bytes)?]
        } else {
            serde_json::from_slice(&bytes)?
        })
    }
    async fn lookup(&mut self, q: &Query) -> Result<Option<Payload>> {
        let mut fallback = None;
        let title = stripped(&q.title);
        let artist = stripped(&q.artist);
        let seconds = format!("{:.0}", q.duration);
        for (i, (name, by)) in [(q.title.as_str(), q.artist.as_str()), (title, artist)]
            .into_iter()
            .enumerate()
        {
            if i == 1 && name == q.title && by == q.artist {
                break;
            }
            let mut params = vec![("track_name", name), ("artist_name", by)];
            if !q.album.is_empty() {
                params.push(("album_name", &q.album));
            }
            if q.duration > 0. {
                params.push(("duration", &seconds));
            }
            match self.request("get", &params).await {
                Ok(rows) => match best(q, rows) {
                    Some(p @ Payload::Plain(..)) => fallback = Some(p),
                    Some(p) => return Ok(Some(p)),
                    None => {}
                },
                Err(_) if fallback.is_some() => {
                    self.incomplete = true;
                    return Ok(fallback);
                }
                Err(e) => return Err(e),
            }
        }
        match self
            .request("search", &[("track_name", title), ("artist_name", artist)])
            .await
        {
            Ok(rows) => Ok(best(q, rows).or(fallback)),
            Err(_) if fallback.is_some() => {
                self.incomplete = true;
                Ok(fallback)
            }
            Err(e) => Err(e),
        }
    }
}
impl LyricsProvider for Lrclib {
    fn incomplete(&self) -> bool {
        self.incomplete
    }
    async fn fetch(&mut self, q: &Query) -> Result<Option<Payload>> {
        self.incomplete = false;
        let result = self.lookup(q).await;
        if result.is_err() && self.cooldown.is_none_or(|end| end <= Instant::now()) {
            self.cooldown = Some(Instant::now() + Duration::from_secs(5));
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn query(title: &str, artist: &str, duration: f64) -> Query {
        Query {
            title: title.into(),
            artist: artist.into(),
            album: String::new(),
            duration,
        }
    }
    #[test]
    fn normalize_and_rank() {
        for suffix in [
            " (feat. Someone)",
            " - Remastered 2011",
            " (Live)",
            " [Explicit]",
            " (Official Video) [HD]",
        ] {
            assert_eq!(stripped(&format!("Title{suffix}")), "Title");
        }
        let q = query("Title", "Singer", 200.);
        let item = |title: &str, duration: f64| Record {
            track_name: title.into(),
            artist_name: "Singer".into(),
            duration,
            synced_lyrics: Some(format!("[00:00]{duration}")),
            ..Default::default()
        };
        assert!(best(&q, vec![item("Title", 203.1), item("Different", 200.)]).is_none());
        let p = best(&q, vec![item("Title", 202.), item("Title", 199.)]);
        assert!(matches!(p,Some(Payload::Synced(s)) if s.ends_with("199")));
    }
    #[tokio::test]
    #[ignore = "Makes live LRCLIB requests for a fixed ten-track sample"]
    async fn ten_tracks() {
        let mut api = Lrclib::new().unwrap();
        let mut hits = 0;
        for (title, artist, seconds) in [
            ("Blinding Lights", "The Weeknd", 200.),
            ("Shape of You", "Ed Sheeran", 234.),
            ("Rolling in the Deep", "Adele", 228.),
            ("Yellow", "Coldplay", 267.),
            ("Billie Jean", "Michael Jackson", 294.),
            ("bad guy", "Billie Eilish", 194.),
            ("Bohemian Rhapsody", "Queen", 354.),
            ("As It Was", "Harry Styles", 167.),
            ("Smells Like Teen Spirit", "Nirvana", 301.),
            ("Shake It Off", "Taylor Swift", 219.),
        ] {
            let q = query(title, artist, seconds);
            match api.fetch(&q).await {
                Ok(Some(Payload::Synced(s))) => {
                    let parsed = lrc::parse(&s, seconds, Source::Lrclib).unwrap();
                    println!("{title} | {} lines", parsed.lines.len());
                    hits += 1;
                }
                Ok(_) => println!("{title} | no sync"),
                Err(e) => println!("{title} | {e:#}"),
            }
        }
        assert!(hits >= 8, "{hits} synced matches");
    }

    #[tokio::test]
    async fn retries_stripped_title_and_prefers_synced_search_to_plain() {
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
        };
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = Lrclib::new().unwrap();
        client.base = format!("http://{}", server.local_addr().unwrap());
        let task = std::thread::spawn(move || {
            let mut paths = Vec::new();
            for (status, body) in [
                ("404 Not Found", "{}"),
                (
                    "200 OK",
                    r#"{"trackName":"Signal","artistName":"Studio","duration":180,"plainLyrics":"demo"}"#,
                ),
                (
                    "200 OK",
                    r#"[{"trackName":"Signal","artistName":"Studio","duration":181,"syncedLyrics":"[00:00]demo"}]"#,
                ),
            ] {
                let (mut stream, _) = server.accept().unwrap();
                let mut input = BufReader::new(&stream).lines();
                paths.push(input.next().unwrap().unwrap());
                for line in input {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
            paths
        });
        let payload = client
            .fetch(&query("Signal (Live)", "Studio", 180.))
            .await
            .unwrap();
        assert!(matches!(payload, Some(Payload::Synced(_))));

        let paths = task.join().unwrap();
        assert!(paths[0].starts_with("GET /get?") && paths[0].contains("Live"));
        assert!(paths[1].starts_with("GET /get?") && !paths[1].contains("Live"));
        assert!(paths[2].starts_with("GET /search?") && !paths[2].contains("duration"));
    }
}

#[cfg(test)]
mod qa_regression {
    use super::*;
    #[test]
    fn qa_separate_recordings() {
        let q = |name: &str| Query {
            title: name.into(),
            artist: "Studio".into(),
            duration: 180.,
            album: String::new(),
        };
        for (a, b) in [
            ("Signal", "Signal (Live)"),
            ("☀", "☂"),
            ("Signal", "Signal (Liverpool)"),
        ] {
            println!("{} = {} -> {}", a, b, key(&q(a)));
            assert_ne!(key(&q(a)), key(&q(b)));
        }
    }
    #[tokio::test]
    async fn qa_partial_search_cache() {
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
        };
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut provider = Lrclib::new().unwrap();
        provider.client = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        provider.base = format!("http://{}", server.local_addr().unwrap());
        let task = std::thread::spawn(move || {
            server.set_nonblocking(true).unwrap();
            let deadline = Instant::now() + Duration::from_secs(8);
            for (status, body) in [
                (
                    "200 OK",
                    r#"{"trackName":"Signal","artistName":"Studio","duration":180,"plainLyrics":"first line"}"#,
                ),
                ("503 Service Unavailable", "{}"),
            ] {
                let (mut stream, _) = loop {
                    match server.accept() {
                        Ok(pair) => break pair,
                        Err(e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                && Instant::now() < deadline =>
                        {
                            std::thread::sleep(Duration::from_millis(10))
                        }
                        Err(e) => panic!("missing fixture request: {e}"),
                    }
                };
                // Windows can inherit nonblocking mode from the listener.
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                for line in BufReader::new(&stream).lines() {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        let q = Query {
            title: "Signal".into(),
            artist: "Studio".into(),
            duration: 180.,
            album: String::new(),
        };
        let cache = crate::lyrics::cache::Cache(
            std::env::temp_dir().join(uuid::Uuid::new_v4().to_string()),
        );
        let view =
            crate::lyrics::lookup(&q, key(&q), Some(&cache), Some(&mut provider), false).await;
        task.join().unwrap();
        let hit = cache.read(&key(&q));
        if let Ok(files) = std::fs::read_dir(&cache.0) {
            for f in files.flatten() {
                std::fs::remove_file(f.path()).unwrap();
            }
            std::fs::remove_dir(&cache.0).unwrap();
        }
        assert!(matches!(view, crate::lyrics::View::Ready(_)));
        assert!(hit.is_none(), "temporary search failure was cached");
    }
}
