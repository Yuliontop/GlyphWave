use anyhow::{Context, Result, ensure};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::Path};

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

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub fps: u32,
    pub vsync: bool,
    pub font_size: u32,
    pub show_fps: bool,
    pub auto_hide_dock: bool,
    pub halo: u8,
    pub reduce_flashing: bool,
    pub reduce_motion: bool,
    pub lyric_style: Style,
    pub impact_words: Vec<String>,
    pub lyric_offset_ms: i32,
    pub netease_enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            fps: 60,
            vsync: true,
            font_size: 14,
            show_fps: false,
            auto_hide_dock: false,
            halo: 60,
            reduce_flashing: true,
            reduce_motion: false,
            lyric_style: Style::Cinematic,
            impact_words: "beat drop fire burn heart love feel scream run fly die never forever \
                           light dark gone boom bass alive thunder stars night wild rise fall dream"
                .split_whitespace()
                .map(String::from)
                .collect(),
            lyric_offset_ms: 0,
            netease_enabled: false,
        }
    }
}

impl Settings {
    // This preference is written by the lyric worker. Keep unrelated settings,
    // comments and formatting intact, including in older configuration files.
    pub fn save_provider(enabled: bool) -> Result<()> {
        let dirs = ProjectDirs::from("app", "", "Glyphwave").context("No config directory")?;
        let path = dirs.config_dir().join("glyphwave.toml");
        let text = fs::read_to_string(&path)?;
        fs::write(path, Self::update_provider(&text, enabled)?)?;
        Ok(())
    }
    fn update_provider(text: &str, enabled: bool) -> Result<String> {
        let mut result = String::new();
        let mut replaced = false;
        for line in text.split_inclusive('\n') {
            if let Some((name, value)) = line.split_once('=')
                && name.trim() == "netease_enabled"
            {
                let current = value
                    .trim_start()
                    .split(['#', ' ', '\t', '\r', '\n'])
                    .next()
                    .unwrap_or_default();
                ensure!(
                    matches!(current, "true" | "false"),
                    "Invalid provider setting"
                );
                result.push_str(&line.replacen(current, &enabled.to_string(), 1));
                replaced = true;
            } else {
                result.push_str(line);
            }
        }
        if !replaced {
            result = format!("netease_enabled = {enabled}\n{result}");
        }
        let mut before: Self = toml::from_str(text)?;
        before.netease_enabled = enabled;
        ensure!(
            before == toml::from_str(&result)?,
            "Provider setting could not be updated"
        );
        Ok(result)
    }
    pub fn load() -> Result<Self> {
        let dirs = ProjectDirs::from("app", "", "Glyphwave").context("No config directory")?;
        let path = dirs.config_dir().join("glyphwave.toml");
        tracing::info!(?path, "Loading configuration");
        Self::read(&path)
    }
    fn read(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => {
                let mut settings: Self = toml::from_str(&text)?;
                ensure!(settings.version == 1, "Unknown settings version");
                settings.fps = settings.fps.clamp(10, 1000);
                settings.font_size = settings.font_size.clamp(8, 64);
                settings.halo = settings.halo.min(100);
                Ok(settings)
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let settings = Self::default();
                settings.save(path)?;
                Ok(settings)
            }
            Err(e) => Err(e.into()),
        }
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, toml::to_string_pretty(self)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provider_toggle_preserves_other_settings() {
        let original = "# My defaults\nfps = 144\nnetease_enabled = false # optional\n";
        let on = Settings::update_provider(original, true).unwrap();
        assert_eq!(on, original.replace("false", "true"));
        assert_eq!(Settings::update_provider(&on, false).unwrap(), original);
        assert!(
            Settings::update_provider("fps=120", true)
                .unwrap()
                .contains("netease_enabled = true")
        );
    }
    #[test]
    fn file_roundtrip_and_recovery() -> Result<()> {
        let path = std::env::temp_dir().join(format!("glyphwave-{}.toml", std::process::id()));
        let mut settings = Settings::read(&path)?;
        assert_eq!(settings, Settings::default());
        settings.fps = 240;
        settings.save(&path)?;
        assert_eq!(Settings::read(&path)?, settings);
        fs::write(&path, "font_size = 0")?;
        assert_eq!(
            Settings::read(&path)?,
            Settings {
                font_size: 8,
                ..Default::default()
            }
        );
        for bad in ["version = 999", "["] {
            fs::write(&path, bad)?;
            assert_eq!(
                Settings::read(&path).unwrap_or_default(),
                Settings::default()
            );
            assert_eq!(fs::read_to_string(&path)?, bad);
        }
        fs::remove_file(path)?;
        Ok(())
    }
}
