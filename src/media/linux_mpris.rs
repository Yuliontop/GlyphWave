//! Linux session-bus players. Each snapshot is fresh: Position does not
//! normally emit PropertiesChanged, so a property cache would freeze it.
use super::*;
use futures_util::{StreamExt, future::join_all};
use std::collections::HashMap;
use zbus::{
    Connection, Proxy,
    fdo::DBusProxy,
    zvariant::{OwnedObjectPath, OwnedValue},
};

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PREFIX: &str = "org.mpris.MediaPlayer2.";
type Properties = HashMap<String, OwnedValue>;
struct Session {
    id: String,
    has_position: bool,
    path: Option<OwnedObjectPath>,
    cover: String,
    report: Report,
}
fn label(id: &str) -> String {
    id.strip_prefix(PREFIX).unwrap_or(id).to_owned()
}
fn string(map: &Properties, key: &str) -> String {
    map.get(key)
        .and_then(|x| <&str>::try_from(x).ok())
        .unwrap_or_default()
        .to_owned()
}
fn parse(id: String, mut p: Properties) -> Option<Session> {
    let playing = match string(&p, "PlaybackStatus").as_str() {
        "Playing" => true,
        "Paused" => false,
        _ => return None,
    };
    let mut meta = Properties::try_from(p.remove("Metadata")?).ok()?;
    let title = string(&meta, "xesam:title");
    if title.trim().is_empty() {
        return None;
    }
    let seconds = |map: &Properties, k: &str| {
        map.get(k)
            .and_then(|v| i64::try_from(v).ok())
            .unwrap_or(0)
            .max(0) as f64
            / 1e6
    };
    let duration = seconds(&meta, "mpris:length");
    let artist = meta
        .remove("xesam:artist")
        .and_then(|v| Vec::<String>::try_from(v).ok())
        .unwrap_or_default()
        .join(", ");
    let path = meta
        .remove("mpris:trackid")
        .and_then(|v| OwnedObjectPath::try_from(v).ok())
        .filter(|v| v.as_str() != "/org/mpris/MediaPlayer2/TrackList/NoTrack");
    let can = |key: &str| {
        p.get(key)
            .and_then(|v| bool::try_from(v).ok())
            .unwrap_or(false)
    };
    let control = can("CanControl");
    let rate = p
        .get("Rate")
        .and_then(|v| f64::try_from(v).ok())
        .filter(|r| r.is_finite() && *r > 0.)
        .unwrap_or(1.);
    let track = TrackInfo {
        source: label(&id),
        title,
        artist,
        album: string(&meta, "xesam:album"),
        duration,
        embedded_lrc: None,
    };
    let state = PlaybackState {
        position: seconds(&p, "Position"),
        playing,
        rate,
        at: Instant::now(),
    };
    let controls = Controls {
        toggle: control && can(if playing { "CanPause" } else { "CanPlay" }),
        next: control && can("CanGoNext"),
        previous: control && can("CanGoPrevious"),
        seek: (control && can("CanSeek") && path.is_some() && duration > 0.)
            .then_some((0., duration)),
    };
    Some(Session {
        id,
        has_position: p.contains_key("Position"),
        path,
        cover: string(&meta, "mpris:artUrl"),
        report: Report {
            track,
            state,
            controls,
            art: Default::default(),
        },
    })
}

async fn query(bus: &Connection, id: String) -> Option<Session> {
    let proxy = Proxy::new(bus, id.as_str(), PATH, "org.freedesktop.DBus.Properties")
        .await
        .ok()?;
    let mut props: Properties = proxy.call("GetAll", &(PLAYER,)).await.ok()?;
    if !props.contains_key("Position")
        && let Ok(position) = proxy
            .call::<_, _, OwnedValue>("Get", &(PLAYER, "Position"))
            .await
    {
        props.insert("Position".into(), position);
    }
    parse(id, props)
}

struct Linux {
    bus: Connection,
    pin: String,
    sources: Vec<(String, String)>,
    current: Option<Session>,
    wake: Arc<Notify>,
    listener: Option<tokio::task::JoinHandle<()>>,
    offline: bool,
}
impl Linux {
    fn listen(&mut self, id: Option<String>) {
        if let Some(task) = self.listener.take() {
            task.abort()
        }
        let Some(id) = id else { return };
        let bus = self.bus.clone();
        let wake = self.wake.clone();
        self.listener = Some(tokio::spawn(async move {
            if let Ok(proxy) = Proxy::new(&bus, id.as_str(), PATH, PLAYER).await
                && let Ok(mut events) = proxy.receive_signal("Seeked").await
            {
                while events.next().await.is_some() {
                    wake.notify_one()
                }
            }
        }));
    }
}

impl NowPlaying for Linux {
    fn sources(&self) -> Vec<(String, String)> {
        self.sources.clone()
    }
    fn pin(&mut self, id: String) {
        self.pin = id
    }
    fn subscribe(&mut self, wake: Arc<Notify>) -> Result<()> {
        self.wake = wake;
        Ok(())
    }
    async fn snapshot(&mut self) -> Result<Option<Report>> {
        let names = DBusProxy::new(&self.bus).await?.list_names().await?;
        self.sources = names
            .iter()
            .map(|n| n.as_str())
            .filter(|n| n.starts_with(PREFIX))
            .map(|n| (n.to_owned(), label(n)))
            .collect();
        self.sources.sort();
        let requests = self
            .sources
            .iter()
            .filter(|(id, _)| self.pin.is_empty() || *id == self.pin)
            .map(|(id, _)| {
                tokio::time::timeout(Duration::from_millis(450), query(&self.bus, id.clone()))
            });
        let old = self.current.as_ref();
        let mut current = join_all(requests)
            .await
            .into_iter()
            .filter_map(|v| v.ok().flatten())
            .min_by_key(|s| (!s.report.state.playing, old.is_none_or(|v| v.id != s.id)));
        if let Some(s) = &mut current {
            if let Some(prev) =
                old.filter(|v| v.id == s.id && v.report.track == s.report.track && v.path == s.path)
            {
                if prev.cover == s.cover {
                    s.report.art = prev.report.art.clone()
                }
                if !s.has_position {
                    s.report.state.position = prev.report.state.position_at(s.report.state.at);
                }
            }
            if !s.cover.is_empty() {
                s.report.art.load_url(&s.cover, self.offline);
            }
        }
        if old.map(|s| &s.id) != current.as_ref().map(|s| &s.id) {
            self.listen(current.as_ref().map(|s| s.id.clone()));
        }
        self.current = current;
        Ok(self.current.as_ref().map(|s| s.report.clone()))
    }
    async fn command(&mut self, cmd: Command) -> Result<()> {
        let s = self.current.as_ref().context("No current player")?;
        let player = Proxy::new(&self.bus, s.id.clone(), PATH, PLAYER).await?;
        match cmd {
            Command::SeekTo(t) => {
                player
                    .call::<_, _, ()>(
                        "SetPosition",
                        &(
                            s.path.as_ref().context("Missing track id")?,
                            (t * 1e6).round() as i64,
                        ),
                    )
                    .await?;
                if let Some(active) = &mut self.current {
                    active.report.state.position = t;
                    active.report.state.at = Instant::now();
                }
            }
            Command::PlayPause => player.call::<_, _, ()>("PlayPause", &()).await?,
            Command::Next => player.call::<_, _, ()>("Next", &()).await?,
            Command::Previous => player.call::<_, _, ()>("Previous", &()).await?,
        }
        Ok(())
    }
}
pub async fn run(tx: watch::Sender<Feed>, rx: mpsc::Receiver<Request>, pin: String) -> Result<()> {
    let player = Linux {
        bus: Connection::session().await?,
        pin,
        sources: vec![],
        current: None,
        listener: None,
        wake: Default::default(),
        offline: std::env::args_os().any(|a| a == "--offline"),
    };
    watch_player(player, tx, rx).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paused_mpris_timeline() {
        use zbus::zvariant::Str;
        let fields: Properties = HashMap::from([
            ("xesam:title".into(), OwnedValue::from(Str::from("Signal"))),
            ("mpris:length".into(), OwnedValue::from(180_000_000_i64)),
        ]);
        let p = HashMap::from([
            ("Metadata".into(), OwnedValue::from(fields)),
            (
                "PlaybackStatus".into(),
                OwnedValue::from(Str::from("Paused")),
            ),
            ("Position".into(), OwnedValue::from(12_500_000_i64)),
            ("CanControl".into(), OwnedValue::from(true)),
            ("CanPlay".into(), OwnedValue::from(true)),
        ]);
        let s = parse(format!("{PREFIX}example"), p).unwrap();
        assert_eq!(s.report.state.position, 12.5);
        assert_eq!(s.report.track.duration, 180.);
        assert!(!s.report.state.playing);
        assert!(s.report.controls.toggle);
        assert!(s.report.controls.seek.is_none());
    }
}
