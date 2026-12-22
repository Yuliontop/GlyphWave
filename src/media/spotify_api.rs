//! Optional, session-only Spotify Web API connection. Keep the browser,
//! loopback listener and network polling off the native media path.
use super::*;
use rspotify::{AuthCodePkceSpotify, Credentials, OAuth, prelude::*, scopes};
use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    sync::oneshot,
    time::timeout,
};

const REDIRECT: &str = "http://127.0.0.1:43829/callback";
fn client(id: &str) -> AuthCodePkceSpotify {
    AuthCodePkceSpotify::new(
        Credentials::new_pkce(id),
        OAuth {
            redirect_uri: REDIRECT.into(),
            state: uuid::Uuid::new_v4().simple().to_string(),
            scopes: scopes!(
                "user-read-playback-state",
                "user-modify-playback-state",
                "user-read-currently-playing"
            ),
            ..Default::default()
        },
    )
}
async fn callback(listener: TcpListener, api: &AuthCodePkceSpotify) -> Result<String> {
    loop {
        let (mut stream, _) = listener.accept().await?;
        let mut line = String::new();
        let mut reader = BufReader::new((&mut stream).take(8192));
        if !matches!(
            timeout(Duration::from_secs(2), reader.read_line(&mut line)).await,
            Ok(Ok(_))
        ) || !line.ends_with("\r\n")
        {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(query) = parts
            .next()
            .filter(|s| *s == "GET")
            .and_then(|_| parts.next())
            .and_then(|s| s.strip_prefix("/callback?"))
        else {
            continue;
        };
        let url = format!("{REDIRECT}?{query}");
        let valid = reqwest::Url::parse(&url).ok().is_some_and(|u| {
            u.query_pairs()
                .any(|(k, v)| k == "state" && v == api.get_oauth().state)
        });
        let code = api.parse_response_code(&url);
        let message = if code.is_some() {
            "Spotify authorization received. Return to GlyphWave."
        } else {
            "Authorization not completed. Return to GlyphWave."
        };
        let _=stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{message}").as_bytes()).await;
        if valid {
            return code.context("Sign-in cancelled");
        }
    }
}
async fn authorize(id: &str) -> Result<AuthCodePkceSpotify> {
    let listener = TcpListener::bind(("127.0.0.1", 43829)).await?;
    let mut api = client(id);
    let url = api.get_authorize_url(Some(64))?;
    tokio::task::spawn_blocking(move || webbrowser::open(&url)).await??;
    let code = callback(listener, &api).await?;
    api.request_token(&code).await?;
    Ok(api)
}

fn playback(json: &Value, at: Instant, old: Option<&Report>) -> Option<Report> {
    let item = &json["item"];
    let name = item["name"].as_str()?;
    let artist = item["artists"]
        .as_array()?
        .iter()
        .filter_map(|a| a["name"].as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let duration = item["duration_ms"].as_u64()? as f64 / 1000.;
    let playing = json["is_playing"].as_bool()?;
    let state = PlaybackState {
        playing,
        position: json["progress_ms"].as_u64()? as f64 / 1000.,
        rate: 1.,
        at,
    };
    let track = TrackInfo {
        source: "Spotify API".into(),
        artist,
        title: name.into(),
        album: item["album"]["name"].as_str().unwrap_or_default().into(),
        duration,
        embedded_lrc: None,
    };
    let allowed = |key: &str| {
        json["device"]["is_restricted"] != true && json["actions"]["disallows"][key] != true
    };
    let controls = Controls {
        previous: allowed("skipping_prev"),
        next: allowed("skipping_next"),
        toggle: allowed(if playing { "pausing" } else { "resuming" }),
        seek: (duration > 0. && allowed("seeking")).then_some((0., duration)),
    };
    let url = item["album"]["images"][0]["url"]
        .as_str()
        .filter(|s| s.starts_with("https://"));
    let art = old
        .filter(|r| r.track == track && r.art.location.as_deref() == url)
        .map(|r| r.art.clone())
        .unwrap_or_else(|| {
            Arc::new(Artwork {
                location: url.map(str::to_owned),
                ..Default::default()
            })
        });
    if let Some(url) = url {
        art.load_url(url, false)
    }
    Some(Report {
        track,
        state,
        controls,
        art,
    })
}

async fn control(
    api: &AuthCodePkceSpotify,
    cmd: Command,
    playing: bool,
) -> rspotify::ClientResult<()> {
    match cmd {
        Command::PlayPause if playing => api.pause_playback(None).await,
        Command::PlayPause => api.resume_playback(None, None).await,
        Command::Next => api.next_track(None).await,
        Command::Previous => api.previous_track(None).await,
        Command::SeekTo(t) => api
            .api_put(
                &format!("me/player/seek?position_ms={}", (1000. * t).round() as u64),
                &serde_json::json!({}),
            )
            .await
            .map(|_| ()),
    }
}

type Control = (
    TrackInfo,
    Command,
    tokio::time::Instant,
    oneshot::Sender<bool>,
);
type Update = (&'static str, Option<Report>);
async fn run(
    id: String,
    tx: watch::Sender<Update>,
    mut rx: mpsc::Receiver<Control>,
    wake: Arc<Notify>,
) {
    let push = |state, report| {
        tx.send_replace((state, report));
        wake.notify_one()
    };
    let Ok(Ok(api)) = timeout(Duration::from_secs(150), authorize(&id)).await else {
        push("Retry sign-in", None);
        return;
    };
    let mut active: Option<Report> = None;
    let mut due = tokio::time::Instant::now();
    loop {
        // Dropping a superseded GET prevents a stale poll undoing a control.
        let (start, result) = tokio::select! {
            biased;
            request=rx.recv()=>{
                let Some((track,cmd,deadline,done))=request else{return};
                if done.is_closed() || tokio::time::Instant::now()>=deadline {continue}
                let Some(report)=active.as_ref().filter(|r| r.track==track && r.controls.allows(cmd))
                    else{let _=done.send(false);continue};
                let ok=matches!(tokio::time::timeout_at(deadline,control(&api,cmd,report.state.playing)).await,Ok(Ok(())));
                if ok && let Command::SeekTo(position)=cmd {
                    let mut updated=report.clone();
                    updated.state.at=Instant::now();
                    updated.state.position=position;
                    push("Connected",Some(updated));
                }
                let _=done.send(ok);
                // Reconcile immediately, including on ambiguous timeouts.
                due=tokio::time::Instant::now();
                continue;
            }
            response=async{
                tokio::time::sleep_until(due).await;
                let start=Instant::now();
                (start,timeout(Duration::from_secs(4),api.api_get("me/player",&Default::default())).await)
            }=>response,
        };
        let mut delay = Duration::from_millis(1200);
        let status = match result {
            Ok(Ok(body)) => {
                let at = start + start.elapsed() / 2;
                active = serde_json::from_str(&body)
                    .ok()
                    .and_then(|data| playback(&data, at, active.as_ref()));
                if active.is_some() {
                    "Connected"
                } else {
                    "Idle · using OS"
                }
            }
            err => {
                active = None;
                delay = Duration::from_secs(6);
                if let Ok(Err(rspotify::ClientError::Http(e))) = err
                    && let rspotify::http::HttpError::StatusCode(res) = *e
                {
                    match res.status().as_u16() {
                        401 | 403 => {
                            push("Access denied", None);
                            return;
                        }
                        429 => {
                            let wait = res
                                .headers()
                                .get("retry-after")
                                .and_then(|h| h.to_str().ok())
                                .and_then(|v| v.parse::<u32>().ok())
                                .unwrap_or(30);
                            delay = Duration::from_secs(wait.max(1).into());
                        }
                        _ => {}
                    }
                }
                "Retrying · OS"
            }
        };
        push(status, active.clone());
        due = tokio::time::Instant::now() + delay;
    }
}

pub(super) struct Link {
    task: tokio::task::JoinHandle<()>,
    commands: mpsc::Sender<Control>,
    state: watch::Receiver<Update>,
}
impl Drop for Link {
    fn drop(&mut self) {
        self.task.abort()
    }
}
impl Link {
    pub fn start(id: String, wake: Arc<Notify>) -> Self {
        let (commands, rx) = mpsc::channel(4);
        let (tx, state) = watch::channel(("Check browser", None));
        let task = tokio::spawn(run(id, tx, rx, wake));
        Self {
            task,
            commands,
            state,
        }
    }
    pub fn update(&self) -> Update {
        self.state.borrow().clone()
    }
    pub async fn send(
        &self,
        track: &TrackInfo,
        cmd: Command,
        deadline: tokio::time::Instant,
    ) -> Result<()> {
        let (done, ack) = oneshot::channel();
        self.commands
            .try_send((track.clone(), cmd, deadline, done))
            .map_err(|_| anyhow::anyhow!("Spotify unavailable"))?;
        anyhow::ensure!(
            tokio::time::timeout_at(deadline, ack).await??,
            "Spotify rejected control"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn pkce_loopback_checks_state_and_path() {
        let mut api = client(&"a".repeat(32));
        let url = api.get_authorize_url(Some(64)).unwrap();
        assert!(url.contains("code_challenge_method=S256"));
        assert!(!url.contains("client_secret"));
        let state = api.get_oauth().state.clone();
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move { callback(listener, &api).await });
        for (path, key) in [
            ("wrong", state.as_str()),
            ("callback", "invalid"),
            ("callback", state.as_str()),
        ] {
            let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
            stream
                .write_all(
                    format!("GET /{path}?code={key}&state={key} HTTP/1.1\r\n\r\n").as_bytes(),
                )
                .await
                .unwrap();
        }
        assert_eq!(
            timeout(Duration::from_secs(3), task)
                .await
                .unwrap()
                .unwrap()
                .unwrap(),
            state
        );
    }
    #[test]
    fn new_cover_url_resets_download_state() {
        let mut data = serde_json::json!({"item":{"name":"Demo","artists":[],"duration_ms":165000,"album":{"images":[{"url":"https://example.invalid/one"}]}},"is_playing":true,"progress_ms":1000});
        let first = playback(&data, Instant::now(), None).unwrap();
        let same = playback(&data, Instant::now(), Some(&first)).unwrap();
        assert!(Arc::ptr_eq(&first.art, &same.art));
        data["item"]["album"]["images"][0]["url"] = Value::from("https://example.invalid/two");
        let next = playback(&data, Instant::now(), Some(&same)).unwrap();
        assert!(!Arc::ptr_eq(&first.art, &next.art));
    }
    #[test]
    fn restrictions_and_progress() {
        let data = serde_json::json!({"item":{"name":"Demo","artists":[{"name":"Example"}],"duration_ms":165000},"is_playing":true,"progress_ms":33125,"actions":{"disallows":{"seeking":true,"skipping_prev":true}}});
        let r = playback(&data, Instant::now(), None).unwrap();
        assert_eq!(r.state.position, 33.125);
        assert_eq!(r.track.duration, 165.);
        assert!(!r.controls.previous && r.controls.next && r.controls.seek.is_none());
    }
}
