use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    thread,
};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    Calm,
    #[default]
    Cinematic,
    Wild,
}

impl Style {
    pub const ALL: [Self; 3] = [Self::Calm, Self::Cinematic, Self::Wild];
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % 3]
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Calm => "Calm",
            Self::Cinematic => "Cinematic",
            Self::Wild => "Wild",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    FullColor,
    MonoGreen,
    Amber,
    Ice,
    Ember,
    Custom,
}
impl Theme {
    pub const ALL: [Self; 6] = [
        Self::FullColor,
        Self::MonoGreen,
        Self::Amber,
        Self::Ice,
        Self::Ember,
        Self::Custom,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::FullColor => "Full Color",
            Self::MonoGreen => "Mono Green",
            Self::Amber => "Amber",
            Self::Ice => "Ice",
            Self::Ember => "Ember",
            Self::Custom => "Custom",
        }
    }
    pub fn tint(self, custom: [u8; 3]) -> [u8; 3] {
        match self {
            Self::FullColor => [100, 246, 207],
            Self::MonoGreen => [96, 255, 151],
            Self::Amber => [255, 194, 79],
            Self::Ice => [128, 209, 255],
            Self::Ember => [255, 112, 76],
            Self::Custom => custom,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    Subtle,
    #[default]
    Normal,
    Lively,
}
impl Motion {
    pub fn speed(self) -> f32 {
        match self {
            Self::Subtle => 0.5,
            Self::Normal => 1.,
            Self::Lively => 1.55,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Subtle => "Subtle",
            Self::Normal => "Normal",
            Self::Lively => "Lively",
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub fps: u32,
    pub custom_fps: u32,
    pub vsync: bool,
    pub font_size: u32,
    pub theme: Theme,
    pub accent: [u8; 3],
    pub glow: bool,
    pub scanlines: bool,
    pub show_fps: bool,
    pub auto_hide_dock: bool,
    pub scene: crate::scenes::Kind,
    pub motion: Motion,
    pub album_art: bool,
    pub imported: String,
    pub album_effects: crate::scenes::imported::Recipe,
    pub halo: u8,
    pub reduce_flashing: bool,
    pub welcome_seen: bool,
    pub reduce_motion: bool,
    pub high_contrast: bool,
    pub text_size: i8,
    pub lyric_style: Style,
    pub impact_words: Vec<String>,
    pub lyric_offset_ms: i32,
    pub translations: bool,
    pub lrclib_enabled: bool,
    pub netease_enabled: bool,
    pub netease_first: bool,
    pub source: String,
    #[cfg(feature = "spotify")]
    pub spotify_client_id: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            fps: 60,
            custom_fps: 144,
            vsync: true,
            font_size: 14,
            theme: Theme::FullColor,
            accent: [100, 246, 207],
            glow: false,
            scanlines: false,
            show_fps: false,
            auto_hide_dock: false,
            scene: Default::default(),
            motion: Motion::Normal,
            album_art: false,
            imported: String::new(),
            album_effects: crate::scenes::imported::Recipe::album(),
            halo: 60,
            reduce_flashing: true,
            welcome_seen: false,
            reduce_motion: false,
            high_contrast: false,
            text_size: 0,
            lyric_style: Style::Cinematic,
            impact_words: "beat drop fire burn heart love feel scream run fly die never forever \
                           light dark gone boom bass alive thunder stars night wild rise fall dream"
                .split_whitespace()
                .map(String::from)
                .collect(),
            lyric_offset_ms: 0,
            translations: false,
            lrclib_enabled: true,
            netease_enabled: false,
            netease_first: false,
            source: String::new(),
            #[cfg(feature = "spotify")]
            spotify_client_id: String::new(),
        }
    }
}
impl Settings {
    fn path() -> Result<PathBuf> {
        if let Some(path) = std::env::args_os().skip_while(|a| a != "--config").nth(1) {
            return Ok(path.into());
        }
        let dirs = ProjectDirs::from("app", "", "Glyphwave").context("No config directory")?;
        Ok(dirs.config_dir().join("glyphwave.toml"))
    }
    pub fn load() -> Result<Self> {
        let path = Self::path()?;
        tracing::info!(?path, "Loading configuration");
        Self::read(&path)
    }
    fn decode(text: &str) -> Result<Self> {
        let mut s: Self = toml::from_str(text)?;
        anyhow::ensure!(s.version == 1, "Unsupported settings version");
        if s.fps != 0 {
            s.fps = s.fps.clamp(10, 1000)
        }
        s.custom_fps = s.custom_fps.clamp(10, 1000);
        s.font_size = s.font_size.clamp(8, 64);
        s.halo = s.halo.min(100);
        s.text_size = s.text_size.clamp(0, 3);
        s.lyric_offset_ms = s.lyric_offset_ms.clamp(-2000, 2000);
        Ok(s)
    }
    fn read(path: &Path) -> Result<Self> {
        match fs::read(path) {
            Ok(bytes) => match std::str::from_utf8(&bytes)
                .ok()
                .and_then(|s| Self::decode(s).ok())
            {
                Some(s) => Ok(s),
                None => {
                    tracing::warn!("Invalid configuration, using defaults until edited");
                    Ok(Self::default())
                }
            },
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let s = Self::default();
                s.save(path, None)?;
                Self::decode(&fs::read_to_string(path)?)
            }
            Err(e) => Err(e.into()),
        }
    }
    // Preserve hand-written comments and unrecognized keys when possible.
    fn merge(&self, old: &str, previous: Option<&Self>) -> Result<String> {
        let mut table = toml::Table::try_from(self)?;
        let mut comments = String::new();
        let before = previous.map(toml::Table::try_from).transpose()?;
        if !old.is_empty() {
            for (k, v) in toml::from_str::<toml::Table>(old)? {
                // Only apply local edits. Keep unrelated edits from another
                // running instance, as well as keys from other builds.
                if before.as_ref().is_some_and(|b| b.get(&k) == table.get(&k)) {
                    table.insert(k, v);
                } else {
                    table.entry(k).or_insert(v);
                }
            }
            for comment in old.lines().filter(|s| s.trim_start().starts_with('#')) {
                comments.push_str(comment);
                comments.push('\n')
            }
        }
        Ok(comments + &toml::to_string_pretty(&table)?)
    }
    fn save(&self, path: &Path, previous: Option<&Self>) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        // Use a stable sibling, since the settings inode is replaced on save.
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_added_extension("lock"))?;
        lock.lock()?;
        let mut old = String::new();
        match fs::read(path) {
            Ok(bytes) => {
                if let Ok(text) = std::str::from_utf8(&bytes)
                    && Self::decode(text).is_ok()
                {
                    old.push_str(text)
                } else {
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_nanos();
                    let backup = path.with_extension(format!("invalid-{stamp}.toml"));
                    fs::File::create_new(backup)?.write_all(&bytes)?;
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        if previous.is_none() && !old.is_empty() {
            return Ok(());
        }
        let text = self.merge(&old, previous)?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(tmp, path)?;
        Ok(())
    }
}

// At most one in-flight save plus the newest pending snapshot. No disk
// operations or blocking channel sends on the render thread.
#[derive(Default)]
struct Writes {
    latest: Option<(u64, Settings)>,
    completed: u64,
    failed: bool,
}
pub struct Store {
    sender: Option<mpsc::SyncSender<()>>,
    state: Arc<Mutex<Writes>>,
    thread: Option<thread::JoinHandle<()>>,
    revision: u64,
}
impl Store {
    pub fn new(initial: &Settings) -> Result<Self> {
        Self::open(Settings::path()?, initial.clone())
    }
    fn open(path: PathBuf, mut previous: Settings) -> Result<Self> {
        let (sender, rx) = mpsc::sync_channel(1);
        let state = Arc::new(Mutex::new(Writes::default()));
        let shared = state.clone();
        let worker = thread::Builder::new()
            .name("settings".into())
            .spawn(move || {
                for () in rx {
                    let next = shared.lock().unwrap().latest.take();
                    let Some((revision, s)) = next else { continue };
                    let result = s.save(&path, Some(&previous));
                    if let Err(error) = &result {
                        tracing::warn!(%error,"Settings save failed");
                    } else {
                        previous = s;
                    }
                    let mut status = shared.lock().unwrap();
                    status.completed = revision;
                    status.failed = result.is_err();
                }
            })?;
        Ok(Self {
            sender: Some(sender),
            state,
            thread: Some(worker),
            revision: 0,
        })
    }
    pub fn save(&mut self, s: &Settings) {
        self.revision += 1;
        self.state.lock().unwrap().latest = Some((self.revision, s.clone()));
        if let Some(sender) = &self.sender
            && matches!(
                sender.try_send(()),
                Err(mpsc::TrySendError::Disconnected(_))
            )
        {
            self.state.lock().unwrap().failed = true;
        }
    }
    pub fn status(&self) -> &'static str {
        let state = self.state.lock().unwrap();
        if state.failed || self.thread.as_ref().is_some_and(|t| t.is_finished()) {
            "Save failed"
        } else if state.completed != self.revision {
            "Saving..."
        } else {
            "Saved"
        }
    }
}
impl Drop for Store {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn writer_drains_and_recovers_corrupt_config() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("glyphwave-settings-{}", std::process::id()));
        let path = dir.join("prefs.toml");
        let mut s = Settings::read(&path)?;
        assert_eq!(s, Settings::default());
        fs::write(
            &path,
            "# User note\nwindow_width = 12\nnetease_enabled = true\nfont_size = 1",
        )?;
        let legacy = Settings::read(&path)?;
        assert!(legacy.netease_enabled && legacy.font_size == 8);
        let mut store = Store::open(path.clone(), legacy.clone())?;
        store.save(&legacy);
        s.scene = crate::scenes::Kind::Pond;
        s.fps = 0;
        s.theme = Theme::Custom;
        s.text_size = 1;
        s.source = "Music".into();
        store.save(&s);
        drop(store);
        assert_eq!(Settings::read(&path)?, s);
        assert!(fs::read_to_string(&path)?.contains("window_width = 12"));
        for bad in ["version = 999", "[", "font_size = 'bad'"] {
            fs::write(&path, bad)?;
            assert_eq!(Settings::read(&path)?, Settings::default());
            assert_eq!(fs::read_to_string(&path)?, bad);
        }
        s.save(&path, Some(&legacy))?;
        assert_eq!(Settings::read(&path)?, s);
        assert_eq!(fs::read_dir(&dir)?.count(), 3);
        for entry in fs::read_dir(&dir)? {
            fs::remove_file(entry?.path())?;
        }
        fs::remove_dir(dir)?;
        Ok(())
    }
}

#[cfg(test)]
mod qa_regression {
    use super::*;
    #[test]
    fn slow_writer_keeps_only_last_pending_change() -> Result<()> {
        let path = std::env::temp_dir().join(format!("{}.toml", uuid::Uuid::new_v4()));
        let mut s = Settings::read(&path)?;
        let guard = fs::File::open(path.with_added_extension("lock"))?;
        guard.lock()?;
        let mut store = Store::open(path.clone(), s.clone())?;
        for fps in 30..=500 {
            s.fps = fps;
            store.save(&s);
        }
        assert_eq!(store.status(), "Saving...");
        drop(guard);
        drop(store);
        assert_eq!(Settings::read(&path)?.fps, 500);
        fs::remove_file(path.with_added_extension("lock"))?;
        fs::remove_file(path)?;
        Ok(())
    }
    #[test]
    fn qa_concurrent_saves() {
        let dir = std::env::temp_dir();

        let path = dir.join(format!("{}.toml", uuid::Uuid::new_v4()));
        let mut a = Settings::read(&path).unwrap();
        let mut b = Settings::read(&path).unwrap();
        let a_before = a.clone();
        let b_before = b.clone();
        a.reduce_motion = true;
        a.save(&path, Some(&a_before)).unwrap();
        b.fps = 120;
        b.save(&path, Some(&b_before)).unwrap();
        let s = Settings::read(&path).unwrap();
        println!(
            "after second save reduce_motion={} fps={}",
            s.reduce_motion, s.fps
        );
        std::fs::remove_file(path.with_added_extension("lock")).unwrap();
        std::fs::remove_file(path).unwrap();
        assert!(s.reduce_motion && s.fps == 120)
    }
}
