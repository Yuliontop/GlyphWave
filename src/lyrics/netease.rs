//! Optional, unofficial NetEase Cloud Music endpoints. A failed request is
//! transient, so it must never replace cached primary lyrics with a miss.
use super::{
    LyricsProvider, Payload, Query,
    lrc::{self, Source},
    lrclib,
};
use anyhow::{Result, ensure};
use reqwest::Client;
use serde::Deserialize;
use std::time::{Duration, Instant};

#[derive(Deserialize)]
struct Artist {
    name: String,
}
#[derive(Deserialize)]
struct Song {
    id: u64,
    name: String,
    artists: Vec<Artist>,
    duration: u64,
}
#[derive(Deserialize)]
struct Results {
    #[serde(default)]
    songs: Vec<Song>,
}
#[derive(Deserialize)]
struct Search {
    code: i32,
    result: Option<Results>,
}
#[derive(Deserialize)]
struct Sheet {
    lyric: Option<String>,
}
#[derive(Deserialize)]
struct Response {
    code: i32,
    lrc: Option<Sheet>,
    tlyric: Option<Sheet>,
}

fn candidates(q: &Query, songs: Vec<Song>) -> Vec<(u64, bool)> {
    let title = lrclib::normalized(&q.title);
    let artist = lrclib::normalized(&q.artist);
    if title.is_empty() || artist.is_empty() {
        return vec![];
    }
    let mut hits = Vec::new();
    for s in songs {
        if lrclib::normalized(&s.name) != title
            || !s
                .artists
                .iter()
                .any(|a| lrclib::normalized(&a.name) == artist)
        {
            continue;
        }
        let delta = q.duration - s.duration as f64 / 1000.;
        // A longer video may have a spoken intro. Only offer text for manual
        // reading when this is an exact song match with a different runtime.
        if q.duration > 0. && !(-3.0..=120.).contains(&delta) {
            continue;
        }
        hits.push((s.id, q.duration <= 0. || delta.abs() <= 3., delta.abs()));
    }
    hits.sort_by(|a, b| a.2.total_cmp(&b.2));
    hits.into_iter()
        .map(|(id, sync, _)| (id, sync))
        .take(2)
        .collect()
}

fn interpret(text: String, q: &Query, aligned: bool) -> Option<Payload> {
    if text.trim().is_empty() {
        return None;
    }
    let parsed = lrc::parse(&text, 0., Source::Netease);
    let Some(l) = parsed else {
        if text.contains('[') || text.lines().count() < 2 {
            return None;
        }
        return Some(Payload::Plain(text, q.duration.max(1.)));
    };
    if aligned {
        return Some(Payload::Synced(text));
    }
    let plain = l
        .lines
        .into_iter()
        .map(|line| {
            line.words
                .into_iter()
                .map(|w| w.text)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n");
    Some(Payload::Plain(plain, q.duration.max(1.)))
}

pub struct Netease {
    client: Client,
    next: Instant,
    cooldown: Option<Instant>,
}
impl Netease {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: Client::builder()
                .user_agent(concat!(
                    "Glyphwave/",
                    env!("CARGO_PKG_VERSION"),
                    " (Windows desktop synced lyrics)"
                ))
                .connect_timeout(Duration::from_secs(3))
                .timeout(Duration::from_secs(6))
                .build()?,
            next: Instant::now(),
            cooldown: None,
        })
    }
    async fn request<T: serde::de::DeserializeOwned>(
        &mut self,
        path: &str,
        params: &[(&str, &str)],
    ) -> Result<T> {
        tokio::time::sleep_until(self.next.into()).await;
        self.next = Instant::now() + Duration::from_millis(850);
        let mut r = self
            .client
            .get(format!("https://music.163.com/api/{path}"))
            .header("Referer", "https://music.163.com/")
            .query(params)
            .send()
            .await?;
        if !r.status().is_success() {
            let wait = r
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok()?.parse::<u32>().ok())
                .unwrap_or(60);
            self.cooldown = Some(Instant::now() + Duration::from_secs(wait.max(5).into()));
            anyhow::bail!("Secondary lyrics provider unavailable");
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = r.chunk().await? {
            ensure!(bytes.len() + chunk.len() <= 2_000_000, "Response too large");
            bytes.extend_from_slice(&chunk);
        }
        Ok(serde_json::from_slice(&bytes)?)
    }
    async fn lookup(&mut self, q: &Query) -> Result<Option<Payload>> {
        let search = format!(
            "{} {}",
            lrclib::stripped(&q.artist),
            lrclib::stripped(&q.title)
        );
        let result: Search = self
            .request(
                "search/get",
                &[
                    ("s", &search),
                    ("type", "1"),
                    ("limit", "10"),
                    ("offset", "0"),
                ],
            )
            .await?;
        ensure!(result.code == 200, "Search unavailable");
        let results = result
            .result
            .ok_or_else(|| anyhow::anyhow!("No results object"))?;
        let mut fallback = None;
        for (id, aligned) in candidates(q, results.songs) {
            let id = id.to_string();
            let r: Response = self
                .request(
                    "song/lyric",
                    &[("id", &id), ("lv", "1"), ("kv", "1"), ("tv", "-1")],
                )
                .await?;
            ensure!(r.code == 200, "Lyric response unavailable");
            if let Some(text) = r.lrc.and_then(|s| s.lyric)
                && let Some(p) = interpret(text, q, aligned)
            {
                if let Payload::Synced(text) = p {
                    return Ok(Some(
                        match r
                            .tlyric
                            .and_then(|s| s.lyric)
                            .filter(|s| !s.trim().is_empty())
                        {
                            Some(translation) => Payload::Translated(text, translation),
                            None => Payload::Synced(text),
                        },
                    ));
                }
                fallback = Some(p);
            }
        }
        Ok(fallback)
    }
}
impl LyricsProvider for Netease {
    async fn fetch(&mut self, q: &Query) -> Result<Option<Payload>> {
        ensure!(
            self.cooldown.is_none_or(|t| t <= Instant::now()),
            "Provider cooling down"
        );
        self.cooldown = None;
        let result = self.lookup(q).await;
        if result.is_err() && self.cooldown.is_none() {
            self.cooldown = Some(Instant::now() + Duration::from_secs(20));
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_wrong_artist_and_keeps_longer_cuts_manual() {
        let q = Query {
            artist: "Studio".into(),
            title: "Signal".into(),
            duration: 180.,
            album: String::new(),
        };
        let s = |id, artist: &str, duration| Song {
            id,
            name: "Signal".into(),
            artists: vec![Artist {
                name: artist.into(),
            }],
            duration,
        };
        assert_eq!(
            candidates(
                &q,
                vec![
                    s(1, "Studio", 170000),
                    s(2, "Other", 180000),
                    s(3, "Studio", 179500)
                ]
            ),
            [(3, true), (1, false)]
        );
        let text = "[00:02]hello\n[00:03]again";
        assert!(
            matches!(interpret(text.into(),&q,false),Some(Payload::Plain(s,..)) if s=="hello\nagain")
        );
        assert!(matches!(
            interpret(text.into(), &q, true),
            Some(Payload::Synced(_))
        ));
        assert!(interpret(String::new(), &q, true).is_none());
    }

    #[tokio::test]
    #[ignore = "Requests a song from the live experimental provider"]
    async fn live_secondary() {
        let q = Query {
            artist: std::env::var("GW_TEST_ARTIST").unwrap(),
            title: std::env::var("GW_TEST_TITLE").unwrap(),
            duration: std::env::var("GW_TEST_SECONDS").unwrap().parse().unwrap(),
            album: String::new(),
        };
        let hit = Netease::new().unwrap().fetch(&q).await.unwrap();
        assert!(matches!(
            hit,
            Some(Payload::Synced(_) | Payload::Translated(..))
        ));
    }
}
