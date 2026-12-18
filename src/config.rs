use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::mpsc,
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
                s.save(path)?;
                Ok(s)
            }
            Err(e) => Err(e.into()),
        }
    }
    // Preserve hand-written comments and unrecognized keys when possible.
    fn merge(&self, old: &str) -> Result<String> {
        let mut table = toml::Table::try_from(self)?;
        let mut comments = String::new();
        if !old.is_empty() {
            for (k, v) in toml::from_str::<toml::Table>(old)? {
                table.entry(k).or_insert(v);
            }
            for comment in old.lines().filter(|s| s.trim_start().starts_with('#')) {
                comments.push_str(comment);
                comments.push('\n')
            }
        }
        Ok(comments + &toml::to_string_pretty(&table)?)
    }
    fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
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
        let text = self.merge(&old)?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(tmp, path)?;
        Ok(())
    }
}

// A single writer orders edits and drains on shutdown. No file I/O on the render thread.
pub struct Store {
    sender: Option<mpsc::Sender<Settings>>,
    receipts: mpsc::Receiver<bool>,
    thread: Option<thread::JoinHandle<()>>,
    pending: usize,
    failed: bool,
}
impl Store {
    pub fn new() -> Result<Self> {
        Self::open(Settings::path()?)
    }
    fn open(path: PathBuf) -> Result<Self> {
        let (sender, rx) = mpsc::channel::<Settings>();
        let (tx, receipts) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("settings".into())
            .spawn(move || {
                for s in rx {
                    let result = s.save(&path);
                    if let Err(e) = &result {
                        tracing::warn!(%e,"Settings save failed");
                    }
                    let _ = tx.send(result.is_ok());
                }
            })?;
        Ok(Self {
            sender: Some(sender),
            thread: Some(thread),
            receipts,
            pending: 0,
            failed: false,
        })
    }
    pub fn save(&mut self, s: &Settings) {
        if self
            .sender
            .as_ref()
            .is_some_and(|tx| tx.send(s.clone()).is_ok())
        {
            self.pending += 1
        } else {
            self.failed = true
        }
    }
    pub fn status(&mut self) -> &'static str {
        for ok in self.receipts.try_iter() {
            self.failed = !ok;
            self.pending = self.pending.saturating_sub(1)
        }
        if self.failed {
            "Save failed"
        } else if self.pending > 0 {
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
        let mut store = Store::open(path.clone())?;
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
        s.save(&path)?;
        assert_eq!(Settings::read(&path)?, s);
        assert_eq!(fs::read_dir(&dir)?.count(), 2);
        for entry in fs::read_dir(&dir)? {
            fs::remove_file(entry?.path())?;
        }
        fs::remove_dir(dir)?;
        Ok(())
    }
}
