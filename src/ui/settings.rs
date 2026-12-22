mod images;
use super::widgets::{CLEAR, DIM, MINT, WHITE};
use crate::{
    config::{Motion, Settings, Style, Theme},
    render::grid::{Cell, Color, Grid, GridLayer},
    scenes::{Backdrop, Point, Rect, Scene as _, SceneCtx},
};
use winit::keyboard::KeyCode;

const BASE: Color = [7, 12, 25, 255];
const CARD: Color = [14, 24, 43, 255];
const ACTIVE: Color = [19, 47, 60, 255];
const RULE: Color = [42, 63, 91, 255];
const LILAC: Color = [192, 166, 255, 255];
const GOLD: Color = [255, 193, 125, 255];

type Sources = [(String, String)];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Group(usize),
    Fps,
    Sync,
    Font,
    Palette,
    Accent,
    Glow,
    Scan,
    Stats,
    Scene,
    Speed,
    Album,
    Import,
    Manage,
    AlbumStyle,
    Lyrics,
    Size,
    Halo,
    Offset,
    Translation,
    Primary,
    Backup,
    Order,
    Player,
    #[cfg(feature = "spotify")]
    ClientId,
    #[cfg(feature = "spotify")]
    Spotify,
    Hide,
    Flashes,
    Reduced,
    Contrast,
    Version,
    Credits,
    Fonts,
}
use Item::*;
const GROUPS: [&str; 6] = [
    "Display",
    "Background",
    "Lyrics",
    "Playback",
    "Accessibility",
    "About",
];
const ITEMS: &[Item] = &[
    Group(0),
    Fps,
    Sync,
    Font,
    Palette,
    Accent,
    Glow,
    Scan,
    Stats,
    Group(1),
    Scene,
    Speed,
    Album,
    Import,
    Manage,
    AlbumStyle,
    Group(2),
    Lyrics,
    Size,
    Halo,
    Offset,
    Translation,
    Primary,
    Backup,
    Order,
    Group(3),
    Player,
    #[cfg(feature = "spotify")]
    ClientId,
    #[cfg(feature = "spotify")]
    Spotify,
    Hide,
    Group(4),
    Flashes,
    Reduced,
    Contrast,
    Group(5),
    Version,
    Credits,
    Fonts,
];
fn step<T: Copy + PartialEq>(list: &[T], value: T, dir: i32) -> T {
    let i = list.iter().position(|&x| x == value).unwrap_or(0);
    list[(i as i32 + dir).rem_euclid(list.len() as i32) as usize]
}
fn source_name<'a>(s: &'a Settings, sources: &'a Sources) -> &'a str {
    if s.source.is_empty() {
        "Auto"
    } else {
        sources
            .iter()
            .find(|p| p.0 == s.source)
            .map_or("Pinned (idle)", |p| p.1.as_str())
    }
}
#[cfg(feature = "spotify")]
fn client_id(s: &Settings) -> String {
    if !s.spotify_client_id.is_empty() {
        return s.spotify_client_id.clone();
    }
    std::env::var("GLYPHWAVE_SPOTIFY_CLIENT_ID")
        .unwrap_or_default()
        .trim()
        .to_owned()
}
#[cfg(feature = "spotify")]
fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
#[cfg(feature = "spotify")]
fn spotify_blocked(s: &Settings) -> Option<&'static str> {
    if std::env::args_os().any(|v| v == "--mock" || v == "--offline") {
        Some("Offline")
    } else if !s.source.is_empty() {
        Some("Use Auto first")
    } else {
        None
    }
}
impl Item {
    fn is_client_id(self) -> bool {
        #[cfg(feature = "spotify")]
        {
            self == ClientId
        }
        #[cfg(not(feature = "spotify"))]
        {
            false
        }
    }
    fn label(self) -> &'static str {
        match self {
            Group(i) => GROUPS[i],
            Fps => "Frame rate",
            Sync => "VSync",
            Font => "Font size",
            Palette => "Color theme",
            Accent => "Custom accent",
            Glow => "Glow",
            Scan => "Scanlines",
            Stats => "Show FPS",
            Scene => "Scene",
            Speed => "Motion amount",
            Album => "Album art",
            AlbumStyle => "Album art style",
            Import => "Import image",
            Manage => "Manage images",
            Lyrics => "Style",
            Size => "Text size",
            Halo => "Readability halo",
            Offset => "Global offset",
            Translation => "Translations",
            Primary => "LRCLIB",
            Backup => "NetEase (experimental)",
            Order => "Provider order",
            Player => "Playback source",
            #[cfg(feature = "spotify")]
            ClientId => "Spotify client ID",
            #[cfg(feature = "spotify")]
            Spotify => "Connect Spotify",
            Hide => "Auto-hide dock",
            Flashes => "Reduce flashing",
            Reduced => "Reduce motion",
            Contrast => "High contrast",
            Version => "GlyphWave",
            Credits => "Lyrics credits",
            Fonts => "Typeface",
        }
    }
    fn hint(self) -> &'static str {
        match self {
            Fps => {
                "Cycle presets with the arrows. Press Enter or click the value to type a custom rate from 10 to 1000 FPS. VSync can limit the actual rate."
            }
            Sync => {
                "Match the display refresh cycle to prevent tearing. Turn this off to use higher frame rates."
            }
            Font => {
                "Smaller type fits more cells in the window. Use the arrow keys to adjust one pixel at a time."
            }
            Palette => "Choose a phosphor color or use Full Color for the original scene palettes.",
            Accent => {
                "Type six hexadecimal digits and press Enter. Dark accents are lightened for readability. Esc cancels."
            }
            Glow => "Add a soft glow around bright glyphs.",
            Scan => "Add faint horizontal lines across the display.",
            Stats => {
                "Show the frame rate, frame time and grid dimensions at the top of the window."
            }
            Scene => {
                "Click the arrows to preview each background. Move the pointer across the preview to interact."
            }
            Speed => "Scale the background movement independently of your lyric style.",
            Album => {
                "Show the current cover. Without artwork, Midnight Ridge plays until the next cover arrives."
            }
            Import => {
                "Choose a PNG, JPEG, BMP, GIF or WebP. You can also drop a file into the window."
            }
            Manage => {
                "Archive keeps copies on disk. Press T in My images to restore or permanently delete them. Original files stay untouched."
            }
            AlbumStyle => {
                "Adjust how album covers look. Save to apply these settings to every track."
            }
            Lyrics => {
                "Calm keeps the text simple. Cinematic accents held words. Wild adds glitches on written stutters. The background follows the style."
            }
            Size => {
                "Choose the size of the lyric column. Auto fits the window. Small windows cap the scale to keep words readable."
            }
            Halo => "Dim the scene around lyrics. Higher values make the words easier to read.",
            Offset => {
                "Positive values show lyrics earlier. Negative values delay them. Per-song adjustments with [ and ] still apply."
            }
            Translation => {
                "Display a second line when NetEase supplies a matching timed translation."
            }
            Primary => {
                "Search LRCLIB for lyrics using track metadata. Disabled providers are skipped, including cached results."
            }
            Backup => {
                "Uses unofficial NetEase endpoints. May stop working. Sends artist and title when queried. Keep LRCLIB first to share only missing or untimed results."
            }
            Order => {
                "The first enabled source with timed lyrics wins. Putting NetEase first shares each lookup with that service when enabled."
            }
            Player => {
                "Auto follows your system player. Pin an app to follow only that source. A closed pinned app stays selected until you change it."
            }
            #[cfg(feature = "spotify")]
            ClientId => {
                "Enter the 32 hexadecimal digits from your Spotify app or set GLYPHWAVE_SPOTIFY_CLIENT_ID. Register http://127.0.0.1:43829/callback as the redirect. Never enter a secret."
            }
            #[cfg(feature = "spotify")]
            Spotify => {
                "Optional browser sign-in for playback sync and control. Choose Auto first. Press Enter to connect, cancel or disconnect. Sign-in lasts until you quit or change source."
            }
            Hide => {
                "Hide playback controls after four seconds. Move the pointer to bring them back."
            }
            Flashes => {
                "On by default. Softens the stutter effect, limits bright accents, disables lightning and pauses imported animations."
            }
            Reduced => {
                "Run the scene at 30% speed, stop animated scrolling and disable decorative text motion."
            }
            Contrast => "Brighten surrounding lines and darken the scene behind lyrics.",
            Version => {
                "An ASCII lyric player for Windows, Linux and macOS. Reads the current media session without recording audio."
            }
            Credits => {
                "Lyrics and timing from LRCLIB and optionally NetEase Cloud Music. Rights remain with the respective owners."
            }
            Fonts => {
                "JetBrains Mono by JetBrains. SIL Open Font License 1.1. GlyphWave Mini and Compact are original project fonts."
            }
            Group(_) => "",
        }
    }
    fn toggle(self, s: &mut Settings) -> Option<&mut bool> {
        Some(match self {
            Sync => &mut s.vsync,
            Glow => &mut s.glow,
            Scan => &mut s.scanlines,
            Stats => &mut s.show_fps,
            Album => &mut s.album_art,
            Translation => &mut s.translations,
            Primary => &mut s.lrclib_enabled,
            Backup => &mut s.netease_enabled,
            Order => &mut s.netease_first,
            Hide => &mut s.auto_hide_dock,
            Flashes => &mut s.reduce_flashing,
            Reduced => &mut s.reduce_motion,
            Contrast => &mut s.high_contrast,
            _ => return None,
        })
    }
    fn value(self, s: &Settings, src: &Sources) -> String {
        let on = |x| if x { "[ ON ]" } else { "[ OFF ]" };
        match self {
            Fps if s.fps == 0 => "Uncapped".into(),
            Fps => format!(
                "{}{} FPS",
                if [30, 60, 120, 240, 360].contains(&s.fps) {
                    ""
                } else {
                    "Custom "
                },
                s.fps
            ),
            Sync => on(s.vsync).into(),
            Font => format!("{} px", s.font_size),
            Palette => s.theme.label().into(),
            Accent => format!("#{:02X}{:02X}{:02X}", s.accent[0], s.accent[1], s.accent[2]),
            Glow => on(s.glow).into(),
            Scan => on(s.scanlines).into(),
            Stats => on(s.show_fps).into(),
            Scene => s.scene.label().into(),
            Speed => s.motion.label().into(),
            Album => on(s.album_art).into(),
            Import => "Choose file →".into(),
            Manage => "Open →".into(),
            AlbumStyle => "Edit →".into(),
            Lyrics => s.lyric_style.label().into(),
            Size => ["Auto", "Small", "Medium", "Large"][s.text_size as usize].into(),
            Halo => format!("{}%", s.halo),
            Offset => format!("{:+} ms", s.lyric_offset_ms),
            Translation => on(s.translations).into(),
            Primary => on(s.lrclib_enabled).into(),
            Backup => on(s.netease_enabled).into(),
            Order => if s.netease_first {
                "NetEase → LRCLIB"
            } else {
                "LRCLIB → NetEase"
            }
            .into(),
            Player => source_name(s, src).into(),
            #[cfg(feature = "spotify")]
            ClientId => if client_id(s).is_empty() {
                "Enter ID →"
            } else {
                "Configured"
            }
            .into(),
            #[cfg(feature = "spotify")]
            Spotify => "Connect →".into(),
            Hide => on(s.auto_hide_dock).into(),
            Flashes => on(s.reduce_flashing).into(),
            Reduced => on(s.reduce_motion).into(),
            Contrast => on(s.high_contrast).into(),
            Version => format!("v{}", env!("CARGO_PKG_VERSION")),
            Credits => "LRCLIB · NetEase".into(),
            Fonts => "JetBrains Mono".into(),
            Group(_) => String::new(),
        }
    }
    fn adjustable(self) -> bool {
        matches!(
            self,
            Fps | Font | Palette | Scene | Speed | Lyrics | Size | Halo | Offset | Order | Player
        )
    }
    fn adjust(self, s: &mut Settings, dir: i32, src: &Sources) {
        if let Some(on) = self.toggle(s) {
            *on = !*on;
            return;
        }
        match self {
            Fps => {
                let mut choices = vec![30, 60, 120, 240, 360, 0];
                if !choices.contains(&s.custom_fps) {
                    choices.push(s.custom_fps)
                }
                s.fps = step(&choices, s.fps, dir)
            }
            Font => s.font_size = (s.font_size as i32 + dir).clamp(8, 64) as u32,
            Palette => s.theme = step(&Theme::ALL, s.theme, dir),
            Scene => s.scene = s.scene.next(dir < 0),
            Speed => {
                s.motion = step(
                    &[Motion::Subtle, Motion::Normal, Motion::Lively],
                    s.motion,
                    dir,
                )
            }
            Lyrics => s.lyric_style = step(&Style::ALL, s.lyric_style, dir),
            Size => s.text_size = (s.text_size + dir as i8).rem_euclid(4),
            Halo => s.halo = (s.halo as i32 + dir * 5).clamp(0, 100) as u8,
            Offset => s.lyric_offset_ms = (s.lyric_offset_ms + dir * 50).clamp(-2000, 2000),
            Player => {
                let idx = src
                    .iter()
                    .position(|p| p.0 == s.source)
                    .map_or(0, |i| i + 1);
                let i = (idx as i32 + dir).rem_euclid(src.len() as i32 + 1) as usize;
                s.source = if i == 0 {
                    String::new()
                } else {
                    src[i - 1].0.clone()
                };
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
enum Target {
    Group(usize),
    Row(usize, i32),
    Source(usize),
    Page(i32),
}
struct SourcesMenu {
    choices: Vec<(String, String)>,
    index: usize,
}
pub struct Panel {
    #[cfg(feature = "spotify")]
    pub spotify_change: Option<String>,
    #[cfg(feature = "spotify")]
    pub spotify_status: &'static str,
    selected: usize,
    top: usize,
    visible: usize,
    hits: Vec<(Rect, Target)>,
    editing: Option<String>,
    invalid: bool,
    help: bool,
    dropdown: Option<SourcesMenu>,
    pub images: images::Studio,
    preview: Backdrop,
    thumbnail: Option<GridLayer>,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            selected: 1,
            #[cfg(feature = "spotify")]
            spotify_change: None,
            #[cfg(feature = "spotify")]
            spotify_status: "",
            top: 0,
            visible: 10,
            hits: vec![],
            editing: None,
            invalid: false,
            help: false,
            dropdown: None,
            images: images::Studio::new(),
            preview: Default::default(),
            thumbnail: None,
        }
    }
}
impl Panel {
    fn group(&self) -> usize {
        ITEMS[..=self.selected]
            .iter()
            .rev()
            .find_map(|i| if let Group(n) = i { Some(*n) } else { None })
            .unwrap_or(0)
    }
    fn jump(&mut self, g: usize) {
        self.top = ITEMS.iter().position(|i| *i == Group(g)).unwrap_or(0);
        self.selected = self.top + 1;
        self.cancel();
    }
    pub fn cancel(&mut self) {
        self.help = false;
        self.editing = None;
        self.dropdown = None;
        self.invalid = false;
    }
    fn follow(&mut self) {
        self.top = self.top.min(self.selected);
        if self.selected >= self.top + self.visible {
            self.top = self.selected + 1 - self.visible;
        }
        if self.top == self.selected
            && matches!(ITEMS[self.selected - 1], Group(_))
            && self.visible > 1
        {
            self.top -= 1
        }
    }
    pub fn import(&mut self, path: std::path::PathBuf) {
        if !self.images.open() {
            self.jump(1);
            self.images.import(path);
        }
    }
    pub fn scroll(&mut self, dir: i32) {
        if self.images.open() {
            self.images.scroll(dir);
            return;
        }
        if dir == 0 {
            return;
        }
        if let Some(d) = &mut self.dropdown {
            d.index = (d.index as i32 + dir).rem_euclid(d.choices.len() as i32) as usize;
            return;
        }
        self.cancel();
        let mut i = self.selected as i32 + dir;
        while (1..ITEMS.len() as i32).contains(&i) {
            if !matches!(ITEMS[i as usize], Group(_)) {
                self.selected = i as usize;
                break;
            }
            i += dir;
        }
        self.follow();
    }
    fn change(&mut self, s: &mut Settings, dir: i32, src: &Sources) {
        let item = ITEMS[self.selected];
        match item {
            Scene => return self.images.cycle(s, dir < 0),
            Import => return self.images.pick(),
            Manage => return self.images.library(s),
            AlbumStyle => return self.images.album(s),
            _ => {}
        }
        if dir == 0 {
            match item {
                #[cfg(feature = "spotify")]
                ClientId => {
                    self.editing = Some(String::new());
                    return;
                }
                #[cfg(feature = "spotify")]
                Spotify => {
                    if spotify_blocked(s).is_some() {
                        return;
                    }
                    if matches!(
                        self.spotify_status,
                        "" | "Retry sign-in" | "Access denied" | "Unavailable"
                    ) {
                        let id = client_id(s);
                        if !valid_id(&id) {
                            self.selected = ITEMS.iter().position(|v| *v == ClientId).unwrap();
                            self.follow();
                            self.editing = Some(String::new());
                            return;
                        }
                        self.spotify_change = Some(id);
                    } else {
                        self.spotify_change = Some(String::new())
                    }
                    return;
                }
                Fps | Accent => {
                    self.editing = Some(String::new());
                    return;
                }
                Player => {
                    let mut choices = vec![(String::new(), "Auto".to_owned())];
                    choices.extend_from_slice(src);
                    if !s.source.is_empty() && !src.iter().any(|v| v.0 == s.source) {
                        choices.push((s.source.clone(), "Pinned (idle)".into()))
                    }
                    let index = choices.iter().position(|v| v.0 == s.source).unwrap_or(0);
                    self.dropdown = Some(SourcesMenu { choices, index });
                    return;
                }
                _ => {}
            }
        }
        item.adjust(s, if dir == 0 { 1 } else { dir }, src);
    }
    fn input(&mut self, key: KeyCode, s: &mut Settings) {
        use KeyCode::*;
        let item = ITEMS[self.selected];
        let Some(v) = &mut self.editing else { return };
        self.invalid = false;
        match key {
            Escape => self.cancel(),
            Backspace => {
                v.pop();
            }
            Enter | NumpadEnter => {
                #[cfg(feature = "spotify")]
                if item == ClientId {
                    if !v.is_empty() && !valid_id(v) {
                        self.invalid = true;
                        return;
                    }
                    s.spotify_client_id = v.to_ascii_lowercase();
                    if !self.spotify_status.is_empty() {
                        self.spotify_change = Some(String::new())
                    }
                    self.cancel();
                    return;
                }
                if item == Fps
                    && let Ok(fps @ 10..=1000) = v.parse::<u32>()
                {
                    s.fps = fps;
                    s.custom_fps = fps
                } else if item == Accent
                    && v.len() == 6
                    && let Ok(rgb) = u32::from_str_radix(v, 16)
                {
                    s.accent = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
                    s.theme = Theme::Custom
                } else {
                    self.invalid = true;
                    return;
                }
                self.cancel();
            }
            _ => {
                let digits = [
                    Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
                    KeyA, KeyB, KeyC, KeyD, KeyE, KeyF,
                ];
                let pad = [
                    Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7,
                    Numpad8, Numpad9,
                ];
                if let Some(i) = digits
                    .iter()
                    .position(|k| *k == key)
                    .or_else(|| pad.iter().position(|k| *k == key))
                    && (item == Accent && v.len() < 6
                        || item == Fps && i < 10 && v.len() < 4
                        || item.is_client_id() && v.len() < 32)
                {
                    v.push(b"0123456789ABCDEF"[i] as char)
                }
            }
        }
    }
    pub fn key(&mut self, key: KeyCode, shift: bool, s: &mut Settings, src: &Sources) -> bool {
        if self.images.open() {
            self.images.key(key, s);
            return true;
        }
        use KeyCode::*;
        if self.help {
            self.cancel();
            return true;
        }
        if self.editing.is_some() {
            self.input(key, s);
            return true;
        }
        if let Some(menu) = &self.dropdown {
            match key {
                Escape => self.cancel(),
                ArrowUp | ArrowLeft => self.scroll(-1),
                ArrowDown | ArrowRight => self.scroll(1),
                Enter | NumpadEnter | Space => {
                    s.source = menu.choices[menu.index].0.clone();
                    self.cancel()
                }
                _ => {}
            }
            return true;
        }
        match key {
            Escape => return false,
            KeyI => self.help = true,
            ArrowUp => self.scroll(-1),
            ArrowDown => self.scroll(1),
            Home => self.jump(0),
            End => self.jump(5),
            PageDown | PageUp | Tab => {
                let back = key == PageUp || key == Tab && shift;
                self.jump((self.group() + if back { 5 } else { 1 }) % 6);
            }
            ArrowLeft | Minus => self.change(s, -1, src),
            ArrowRight | Equal => self.change(s, 1, src),
            Enter | NumpadEnter | Space => self.change(s, 0, src),
            KeyN => {
                self.selected = ITEMS.iter().position(|v| *v == Backup).unwrap();
                self.follow();
                s.netease_enabled = !s.netease_enabled
            }
            _ => {}
        }
        true
    }
    fn hit(&self, at: Point) -> Option<Target> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains(at))
            .map(|p| p.1)
    }
    pub fn hover(&self, at: Point) -> bool {
        if self.images.open() {
            return self.images.hover(at);
        }
        self.hit(at).is_some()
    }
    pub fn click(&mut self, at: Point, s: &mut Settings, src: &Sources) {
        if self.images.open() {
            self.images.click(at, s);
            return;
        }
        if self.help {
            self.cancel();
            return;
        }
        let target = self.hit(at);
        if let Some(d) = &self.dropdown {
            if let Some(Target::Source(i)) = target
                && let Some((id, _)) = d.choices.get(i)
            {
                s.source = id.clone()
            }
            self.cancel();
            return;
        }
        self.cancel();
        match target {
            Some(Target::Group(i)) => self.jump(i),
            Some(Target::Page(d)) => self.scroll(d),
            Some(Target::Row(i, dir)) => {
                if ITEMS[i] == Scene && self.group() != 1 {
                    self.jump(1)
                }
                self.selected = i;
                self.change(s, dir, src)
            }
            _ => {}
        }
    }

    pub fn draw(
        &mut self,
        ui: &mut GridLayer,
        s: &Settings,
        src: &Sources,
        ctx: &mut SceneCtx<'_>,
        status: &str,
    ) {
        self.hits.clear();
        if self.images.open() {
            self.images.draw(ui, s, ctx);
            return;
        }
        let (w, h) = (ui.cols, ui.rows);
        let cursor = ctx.cursor;
        let item = ITEMS[self.selected];
        let group = self.group();
        let back = super::back(w);
        if h < 9 || w < 30 {
            text(ui, 0, 0, w, "Esc Back  |  Settings", MINT);
            text(ui, 0, h / 2, w, item.label(), WHITE);
            let value = self.editing.clone().unwrap_or_else(|| item.value(s, src));
            text(ui, 0, h / 2 + 1, w, &value, MINT);
            return;
        }
        let pad = (w / 36).clamp(1, 6);
        let rail = if w >= 110 && h >= 27 { 23 } else { 0 };
        let wide = w >= 86 && h >= 22;
        let side = if wide { (w / 3).min(57) } else { 0 };
        let preview_only = !wide && group == 1 && w >= 54 && h >= 16;
        let x = pad + rail;
        let right = w - pad;
        let end = right - side - if wide { 4 } else { 0 };
        let width = end - x;
        let head = if h >= 17 { 6 } else { 4 };
        let foot = if h >= 17 { 4 } else { 2 };
        let stride = if h >= 38 {
            3
        } else if h >= 24 {
            2
        } else {
            1
        };
        let preview_h = if preview_only { (h / 3).min(8) } else { 0 };
        let y0 = head + preview_h;
        self.visible = ((h - y0 - foot) / stride).max(1);
        self.follow();
        let muted = if cursor.is_some_and(|p| back.0.contains(p)) {
            MINT
        } else {
            DIM
        };
        ui.text(back.0.x, back.0.y + 1, back.1, muted, CLEAR);
        if w >= 57 {
            ui.text(
                x.max(20),
                2,
                if w >= 91 {
                    "G L Y P H W A V E    /    SETTINGS"
                } else {
                    "SETTINGS"
                },
                WHITE,
                CLEAR,
            );
        }
        let saved = format!("●  {status}");
        text(
            ui,
            right.saturating_sub(saved.chars().count()),
            2,
            14,
            &saved,
            if status == "Save failed" { GOLD } else { MINT },
        );
        if head > 4 {
            rule(ui, pad, 4, w - pad * 2)
        }
        if rail > 0 {
            for (i, label) in GROUPS.iter().enumerate() {
                let y = head + 1 + i * 3;
                let r = Rect {
                    x: pad,
                    y: y - 1,
                    width: rail - 4,
                    height: 3,
                };
                self.hits.push((r, Target::Group(i)));
                let active = i == group;
                let hover = cursor.is_some_and(|p| r.contains(p));
                if active || hover {
                    fill(ui, r, if active { ACTIVE } else { CARD })
                }
                let color = if active {
                    MINT
                } else if hover {
                    WHITE
                } else {
                    DIM
                };
                if active {
                    ui.text(pad, y, "▌", MINT, ACTIVE)
                }
                ui.text(
                    pad + 2,
                    y,
                    label,
                    color,
                    if active {
                        ACTIVE
                    } else if hover {
                        CARD
                    } else {
                        CLEAR
                    },
                );
            }
            if h > 35 {
                text(
                    ui,
                    pad + 2,
                    h - 7,
                    18,
                    &format!("v{}", env!("CARGO_PKG_VERSION")),
                    DIM,
                );
            }
        }
        let hovered = cursor.map(|p| (p.0 as usize, p.1 as usize));
        for (j, &it) in ITEMS.iter().skip(self.top).take(self.visible).enumerate() {
            let i = self.top + j;
            let y = y0 + j * stride;
            let line = y + stride / 2;
            if let Group(g) = it {
                let label = format!("{:02}  {}", g + 1, it.label().to_uppercase());
                text(ui, x + 1, line, width - 2, &label, MINT);
                let start = x + label.len() + 4;
                if start < end {
                    rule(ui, start, line, end - start - 1)
                }
                continue;
            }
            let active = i == self.selected;
            let r = Rect {
                x,
                y,
                width,
                height: stride,
            };
            let hover = cursor.is_some_and(|p| r.contains(p));
            let bg = if active {
                ACTIVE
            } else if hover {
                CARD
            } else {
                BASE
            };
            if active || hover {
                fill(ui, r, bg)
            }
            let fg = WHITE;
            if active {
                ui.text(x, line, "▌", MINT, bg)
            }
            let edit = self.editing.as_ref().filter(|_| active);
            let v = if let Some(buf) = edit {
                format!("{}{}▌", if it == Accent { "#" } else { "" }, buf)
            } else {
                match it {
                    #[cfg(feature = "spotify")]
                    Spotify => spotify_blocked(s)
                        .unwrap_or(if self.spotify_status.is_empty() {
                            "Connect →"
                        } else {
                            self.spotify_status
                        })
                        .into(),
                    Scene => self.images.label(s).into(),
                    Manage => format!("{} saved →", self.images.count()),
                    _ => it.value(s, src),
                }
            };
            let available = width.saturating_sub(10).min(18).min(width / 2);
            let v = if it.is_client_id() && edit.is_some() {
                let len = width.saturating_sub(15).clamp(5, 33);
                v.chars()
                    .skip(v.chars().count().saturating_sub(len))
                    .collect()
            } else {
                short(&v, available)
            };
            let right_edge = end - 3;
            let left_arrow = right_edge - available - 2;
            let arrows = it.adjustable() && edit.is_none();
            let start = if arrows {
                right_edge - (available + v.chars().count()) / 2
            } else {
                right_edge - v.chars().count()
            };
            let label = short(
                it.label(),
                (if arrows { left_arrow } else { start }).saturating_sub(x + 3),
            );
            ui.text(x + 2, line, &label, fg, bg);
            let value_color = if active && self.invalid {
                GOLD
            } else if v == "[ OFF ]" {
                DIM
            } else if v == "[ ON ]" || active {
                MINT
            } else {
                LILAC
            };
            ui.text(start, line, &v, value_color, bg);
            if it == Accent && start > x + it.label().len() + 6 {
                let [r, g, b] = s.accent;
                ui.text(start - 3, line, "██", [r, g, b, 255], bg);
            }
            self.hits.push((r, Target::Row(i, 0)));
            if arrows {
                for (sx, d, ch) in [(left_arrow, -1, "←"), (end - 2, 1, "→")] {
                    let ar = Rect {
                        x: sx - 1,
                        y,
                        width: 3,
                        height: stride,
                    };
                    self.hits.push((ar, Target::Row(i, d)));
                    let hot = hovered.is_some_and(|(a, b)| ar.contains((a as f32, b as f32)));
                    ui.text(sx, line, ch, if hot { MINT } else { DIM }, bg)
                }
            }
        }
        if self.visible < ITEMS.len() {
            let steps = self.visible * stride;
            let thumb = (steps * self.visible / ITEMS.len()).max(1);
            let pos = ((steps - thumb) * self.top / (ITEMS.len() - self.visible).max(1))
                .min(steps - thumb);
            for j in 0..steps {
                ui.text(
                    end,
                    y0 + j,
                    "│",
                    if j >= pos && j < pos + thumb {
                        MINT
                    } else {
                        RULE
                    },
                    CLEAR,
                );
                self.hits.push((
                    Rect {
                        x: end,
                        y: y0 + j,
                        width: 2,
                        height: 1,
                    },
                    Target::Page(if j < pos { -1 } else { 1 }),
                ));
            }
        }
        if wide || preview_only {
            let px = if wide { right - side } else { x };
            let pw = if wide { side } else { width };
            let ph = if wide {
                (h / 3).clamp(6, 20)
            } else {
                preview_h - 1
            };
            let py = if wide { head + 3 } else { head };
            if wide {
                text(ui, px, head + 1, pw, "LIVE PREVIEW", MINT);
                let motion = s.motion.label();
                text(
                    ui,
                    right - motion.len(),
                    head + 1,
                    motion.len(),
                    motion,
                    DIM,
                )
            }
            self.preview.configure(s);
            if self
                .thumbnail
                .as_ref()
                .is_none_or(|g| (g.cols, g.rows) != (pw, ph))
            {
                self.thumbnail = Some(Grid::new(pw, ph).background)
            }
            let tile = self.thumbnail.as_mut().unwrap();
            ctx.cols = pw as u16;
            ctx.rows = ph as u16;
            let rect = Rect {
                x: px,
                y: py,
                width: pw,
                height: ph,
            };
            ctx.cursor = cursor
                .filter(|&p| rect.contains(p))
                .map(|(a, b)| (a - px as f32, b - py as f32));
            if !self.images.active(tile, ctx, s) {
                self.preview.update(ctx);
                self.preview.draw(tile);
            }
            for j in 0..ph {
                let dest = (py + j) * w + px;
                ui.cells[dest..dest + pw].copy_from_slice(&tile.cells[j * pw..(j + 1) * pw]);
            }
            let scene = ITEMS.iter().position(|it| *it == Scene).unwrap();
            self.hits.push((rect, Target::Row(scene, 1)));
            if wide {
                let y = py + ph;
                text(
                    ui,
                    px,
                    y,
                    pw,
                    &format!("←  {:14}  →", short(self.images.label(s), 14)),
                    MINT,
                );
                self.hits.push((
                    Rect {
                        x: px,
                        y,
                        width: 3,
                        height: 1,
                    },
                    Target::Row(scene, -1),
                ));
                self.hits.push((
                    Rect {
                        x: px + 3,
                        y,
                        width: 18,
                        height: 1,
                    },
                    Target::Row(scene, 1),
                ));
                let style = s.lyric_style.label();
                if pw > style.len() + 22 {
                    text(ui, right - style.len(), y, style.len(), style, LILAC)
                }
                if y + 4 < h - foot {
                    rule(ui, px, y + 2, pw);
                    text(ui, px, y + 4, pw, item.label(), WHITE);
                    wrap(
                        ui,
                        Rect {
                            x: px,
                            y: y + 6,
                            width: pw,
                            height: (h - foot).saturating_sub(y + 6),
                        },
                        item.hint(),
                    );
                }
            }
        }
        if group == 5 && self.top == ITEMS.len() - 4 && y0 + stride * 4 + 6 < h - foot {
            let mut line = y0 + stride * 4;
            rule(ui, x + 2, line, width - 5);
            for entry in [Version, Credits, Fonts] {
                line += 2;
                if line >= h - foot {
                    break;
                }
                line += wrap(
                    ui,
                    Rect {
                        x: x + 2,
                        y: line,
                        width: width - 5,
                        height: h - foot - line,
                    },
                    entry.hint(),
                );
            }
        }
        if foot >= 4 {
            rule(ui, pad, h - 4, w - pad * 2)
        }
        let hint = if self.invalid {
            if item.is_client_id() {
                "Use a 32-digit hexadecimal Spotify client ID"
            } else if item == Accent {
                "Use 6 digits, e.g. 64F6CF"
            } else {
                "Enter 10 to 1000 FPS"
            }
        } else if self.editing.is_some() {
            if item.is_client_id() {
                "Client ID   Enter save   Esc cancel   Blank clears"
            } else if item == Accent {
                "RRGGBB   Enter save   Esc cancel"
            } else {
                "Custom FPS   10 - 1000   Enter save   Esc cancel"
            }
        } else if w > 95 {
            "↑ ↓  Browse     ← →  Change     Enter  Select     Tab  Section     I  Info     Esc  Back"
        } else {
            "↑ ↓ Move   ← → Edit   Tab Next   I Info   Esc Back"
        };
        if !wide && foot >= 4 {
            text(
                ui,
                pad,
                h - 3,
                w - 2 * pad,
                &short(item.hint(), w - pad * 2),
                DIM,
            )
        }
        text(
            ui,
            pad,
            h - 2,
            w - pad * 2,
            hint,
            if self.invalid { GOLD } else { DIM },
        );
        if self.help {
            let width = (w - 4).min(62);
            let height = (h - 2).min(13);
            let x = (w - width) / 2;
            let y = (h - height) / 2;
            fill(
                ui,
                Rect {
                    x,
                    y,
                    width,
                    height,
                },
                BASE,
            );
            rule(ui, x, y, width);
            text(ui, x + 1, y + 1, width - 2, item.label(), MINT);
            wrap(
                ui,
                Rect {
                    x: x + 1,
                    y: y + 3,
                    width: width - 2,
                    height: height - 4,
                },
                item.hint(),
            );
            text(
                ui,
                x + 1,
                y + height - 1,
                width - 2,
                "[ Esc ]  Close",
                WHITE,
            );
        } else if let Some(menu) = &self.dropdown {
            let n = menu.choices.len().min(h - 6).min(12);
            let width = width.clamp(24, 57);
            let x = (w - width) / 2;
            let y = (h - n - 4) / 2;
            fill(
                ui,
                Rect {
                    x,
                    y,
                    width,
                    height: n + 4,
                },
                CARD,
            );
            text_bg(ui, x + 2, y + 1, width - 4, "PLAYBACK SOURCE", MINT, CARD);
            let first = menu.index.saturating_sub(n - 1);
            for (j, (_, name)) in menu.choices.iter().enumerate().skip(first).take(n) {
                let r = Rect {
                    x: x + 1,
                    y: y + 3 + j - first,
                    width: width - 2,
                    height: 1,
                };
                let bg = if j == menu.index || cursor.is_some_and(|p| r.contains(p)) {
                    ACTIVE
                } else {
                    CARD
                };
                fill(ui, r, bg);
                text_bg(ui, r.x + 1, r.y, width - 4, name, WHITE, bg);
                self.hits.push((r, Target::Source(j)))
            }
        }
    }
}
fn short(s: &str, width: usize) -> String {
    if s.chars().count() <= width {
        return s.to_owned();
    }
    if width <= 2 {
        return s.chars().take(width).collect();
    }
    s.chars().take(width - 2).chain(['.', '.']).collect()
}
fn fill(ui: &mut GridLayer, r: Rect, color: Color) {
    let w = ui.cols;
    for j in r.y..(r.y + r.height).min(ui.rows) {
        let start = j * w + r.x.min(w);
        ui.cells[start..j * w + (r.x + r.width).min(w)].fill(Cell::new(' ', WHITE, color))
    }
}
fn text(ui: &mut GridLayer, x: usize, y: usize, w: usize, s: &str, color: Color) {
    text_bg(ui, x, y, w, s, color, CLEAR)
}
fn text_bg(ui: &mut GridLayer, x: usize, y: usize, w: usize, s: &str, color: Color, bg: Color) {
    ui.text(x, y, &short(s, w), color, bg)
}
fn wrap(ui: &mut GridLayer, r: Rect, s: &str) -> usize {
    let mut x = 0;
    let mut y = 0;
    for word in s.split_whitespace() {
        if x + word.len() > r.width {
            x = 0;
            y += 1
        }
        if y >= r.height {
            break;
        }
        ui.text(r.x + x, r.y + y, word, DIM, CLEAR);
        x += word.len() + 1;
    }
    y + 1
}
fn rule(ui: &mut GridLayer, x: usize, y: usize, width: usize) {
    ui.text(x, y, &"─".repeat(width), RULE, CLEAR)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::Kind;
    use KeyCode::*;
    fn press(p: &mut Panel, s: &mut Settings, keys: &[KeyCode]) {
        for &k in keys {
            assert!(p.key(k, false, s, &[]));
        }
    }
    fn draw(panel: &mut Panel, s: &Settings, w: usize, h: usize) {
        let mut ui = Grid::new(w, h).ui;
        panel.draw(
            &mut ui,
            s,
            &[],
            &mut SceneCtx {
                cols: w as u16,
                rows: h as u16,
                dt: 0.02,
                t: 1.,
                cursor: None,
                cursor_velocity: (0., 0.),
                song_time: None,
                intensity: 0.5,
                reduce_motion: false,
                reduce_flashing: true,
                style: s.lyric_style,
                rng: &mut rand_pcg::Pcg32::new(3, 1),
            },
            "Saved",
        );
        assert!(ui.cells.iter().any(|c| c.glyph != 0));
    }
    #[test]
    fn settings_fit_resize_and_all_section_shortcuts() {
        let mut p = Panel::default();
        let s = Settings::default();
        for (w, h) in [
            (24, 8),
            (30, 9),
            (54, 16),
            (60, 17),
            (60, 20),
            (86, 22),
            (110, 27),
            (123, 38),
            (150, 45),
            (400, 120),
        ] {
            for group in 0..GROUPS.len() {
                p.jump(group);
                draw(&mut p, &s, w, h);
                assert_eq!(p.group(), group);
                p.help = true;
                draw(&mut p, &s, w, h);
            }
        }
    }
    #[test]
    fn fps_hex_and_source_inputs_are_transactional() {
        let mut p = Panel::default();
        let mut s = Settings::default();
        press(&mut p, &mut s, &[Enter, Digit9, Enter]);
        assert!(p.invalid);
        assert_eq!(s.fps, 60);
        press(
            &mut p,
            &mut s,
            &[Escape, Enter, Digit1, Digit6, Digit5, Enter],
        );
        assert_eq!((s.custom_fps, s.fps), (165, 165));
        press(
            &mut p,
            &mut s,
            &[
                ArrowDown, ArrowDown, ArrowDown, ArrowDown, Enter, KeyA, KeyB, Digit0, Digit1,
                KeyF, Digit7, Enter,
            ],
        );
        assert_eq!(s.accent, [171, 1, 247]);
        assert_eq!(s.theme, Theme::Custom);
        p.jump(3);
        let apps = [("test-id".into(), "Player".into())];
        for k in [Enter, ArrowDown, Enter] {
            p.key(k, false, &mut s, &apps);
        }
        assert_eq!(s.source, "test-id");
        press(&mut p, &mut s, &[Enter, ArrowUp, Enter]);
        assert!(s.source.is_empty());
    }
    #[test]
    #[cfg(feature = "spotify")]
    fn spotify_needs_explicit_connect_and_respects_pin() {
        let mut p = Panel::default();
        let mut s = Settings::default();
        p.jump(3);
        press(&mut p, &mut s, &[ArrowDown, Enter, Digit1, Enter]);
        assert!(p.invalid);
        press(&mut p, &mut s, &[Backspace]);
        press(&mut p, &mut s, &[KeyA; 32]);
        press(&mut p, &mut s, &[Enter, ArrowDown]);
        assert_eq!(s.spotify_client_id, "a".repeat(32));
        assert!(p.spotify_change.is_none());
        s.source = "pinned".into();
        press(&mut p, &mut s, &[Enter]);
        assert!(p.spotify_change.is_none());
        s.source.clear();
        press(&mut p, &mut s, &[Enter]);
        assert_eq!(p.spotify_change.take(), Some(s.spotify_client_id.clone()));
        p.spotify_status = "Connected";
        press(&mut p, &mut s, &[Enter]);
        assert_eq!(p.spotify_change, Some(String::new()));
    }
    #[test]
    fn click_preview_and_reverse_preserve_other_values() {
        let mut p = Panel::default();
        let mut s = Settings::default();
        draw(&mut p, &s, 150, 45);
        p.click((115., 12.), &mut s, &[]);
        assert_eq!(s.scene, Kind::Watcher);
        assert_eq!(p.group(), 1);
        press(&mut p, &mut s, &[ArrowLeft]);
        assert_eq!(s, Settings::default());
        press(&mut p, &mut s, &[Tab, ArrowRight, ArrowDown, ArrowRight]);
        assert_eq!(s.lyric_style, Style::Wild);
        assert_eq!(s.text_size, 1);
        press(&mut p, &mut s, &[KeyI, Escape]);
        assert!(!p.key(Escape, false, &mut s, &[]));
    }
}
