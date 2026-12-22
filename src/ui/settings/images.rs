use super::{
    ACTIVE, BASE, CARD, CLEAR, DIM, GOLD, LILAC, MINT, RULE, WHITE, fill, rule, short, text,
};
use crate::{
    config::Settings,
    media::Media,
    render::grid::{Grid, GridLayer},
    scenes::{
        Kind, Point, Rect, SceneCtx,
        imported::{Entry, Event, Input, Player, Recipe, catalog},
    },
};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
};
use winit::{keyboard::KeyCode, window::Window};

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Fit,
    Ramp,
    Color,
    Brightness,
    Contrast,
    Gamma,
    Saturation,
    Invert,
    Edges,
    Dither,
    Shimmer,
    Breath,
    Depth,
    Weather,
    Amount,
    Sparkle,
    Wind,
    Glitch,
}
use Field::*;
const FIELDS: [Field; 18] = [
    Fit, Ramp, Color, Brightness, Contrast, Gamma, Saturation, Invert, Edges, Dither, Shimmer,
    Breath, Depth, Weather, Amount, Sparkle, Wind, Glitch,
];
impl Field {
    fn label(self) -> &'static str {
        match self {
            Fit => "Framing",
            Ramp => "Character ramp",
            Color => "Color",
            Brightness => "Brightness",
            Contrast => "Contrast",
            Gamma => "Gamma",
            Saturation => "Saturation",
            Invert => "Invert",
            Edges => "Edge detail",
            Dither => "Dithering",
            Shimmer => "Shimmer",
            Breath => "Breathing",
            Depth => "Parallax",
            Weather => "Sky weather",
            Amount => "Weather mix",
            Sparkle => "Sparkle",
            Wind => "Wind sway",
            Glitch => "Glitch pulse",
        }
    }
    fn slider(self, r: &mut Recipe) -> Option<(&mut i16, i16, i16)> {
        Some(match self {
            Brightness => (&mut r.tone.brightness, -100, 100),
            Contrast => (&mut r.tone.contrast, 0, 200),
            Gamma => (&mut r.tone.gamma, 25, 250),
            Saturation => (&mut r.tone.saturation, 0, 200),
            Shimmer => (&mut r.shimmer, 0, 100),
            Breath => (&mut r.breath, 0, 100),
            Depth => (&mut r.depth, 0, 100),
            Amount => (&mut r.amount, 0, 100),
            Sparkle => (&mut r.sparkle, 0, 100),
            Wind => (&mut r.wind, 0, 100),
            Glitch => (&mut r.glitch, 0, 100),
            _ => return None,
        })
    }
    fn value(self, mut r: Recipe) -> String {
        if let Some((v, _, _)) = self.slider(&mut r) {
            return if self == Gamma {
                format!("{:.2}", *v as f32 / 100.)
            } else if *v == 0 && FIELDS[10..].contains(&self) {
                "Off".into()
            } else {
                format!("{v}%")
            };
        }
        let on = |v| if v { "On" } else { "Off" };
        let t = r.tone;
        match self {
            Fit => ["Fill", "Fit", "Fit right"][t.framing as usize % 3],
            Ramp => ["Classic", "Dense", "Blocks", "Minimal"][t.ramp as usize % 4],
            Color => {
                if t.mono {
                    "Theme"
                } else {
                    "Original"
                }
            }
            Invert => on(t.invert),
            Edges => on(t.edges),
            Dither => on(t.dither),
            Weather => [
                "Off",
                "Stars",
                "Meteors",
                "Snow",
                "Rain",
                "Clouds",
                "Fireflies",
            ][r.weather as usize % 7],
            _ => unreachable!(),
        }
        .into()
    }
    fn adjust(self, r: &mut Recipe, d: i16, fraction: Option<f32>) {
        if let Some((v, min, max)) = self.slider(r) {
            *v = if let Some(f) = fraction {
                min + ((max - min) as f32 * f / 5.).round() as i16 * 5
            } else {
                v.saturating_add(5 * d).clamp(min, max)
            };
            return;
        }
        let t = &mut r.tone;
        match self {
            Fit => t.framing = (t.framing as i16 + d).rem_euclid(3) as u8,
            Ramp => t.ramp = (t.ramp as i16 + d).rem_euclid(4) as u8,
            Color => t.mono = !t.mono,
            Invert => t.invert = !t.invert,
            Edges => t.edges = !t.edges,
            Dither => t.dither = !t.dither,
            Weather => {
                r.weather = (r.weather as i16 + d).rem_euclid(7) as u8;
                if r.weather != 0 && r.amount == 0 {
                    r.amount = 50
                }
            }
            _ => unreachable!(),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Default)]
enum Page {
    #[default]
    Closed,
    Pick,
    Library,
    Edit,
    Confirm,
}
#[derive(Clone, Copy)]
enum Hit {
    Key(KeyCode),
    Row(usize, i16),
    Slider(usize),
}
#[derive(Default)]
pub struct Studio {
    pub player: Player,
    entries: Vec<Entry>,
    archived: Vec<Entry>,
    archive: bool,
    page: Page,
    picker: Option<mpsc::Receiver<Option<PathBuf>>>,
    draft: Option<(Entry, Input)>,
    index: usize,
    row: usize,
    cover: Option<(u64, String, Input)>,
    hits: Vec<(Rect, Hit)>,
    drag: Option<(usize, Rect)>,
    busy: bool,
    warning: Option<String>,
    tile: Option<GridLayer>,
}
impl Studio {
    pub fn new() -> Self {
        Self {
            entries: catalog(false),
            archived: catalog(true),
            ..Self::default()
        }
    }
    pub fn open(&self) -> bool {
        self.page != Page::Closed
    }
    pub fn count(&self) -> usize {
        self.entries.len()
    }
    fn go(&mut self, page: Page) {
        self.page = page;
        self.hits.clear();
        self.drag = None;
        self.warning = None;
        self.row = 0;
        if !matches!(page, Page::Library | Page::Confirm) {
            self.archive = false;
        }
        if page != Page::Edit {
            self.draft = None
        }
    }
    pub fn pick(&mut self) {
        self.go(Page::Pick)
    }
    pub fn import(&mut self, path: PathBuf) {
        if self.busy || self.picker.is_some() {
            return;
        }
        self.go(Page::Edit);
        self.draft = Some((Entry::new(&path), Input::File(path)));
    }
    fn items(&self) -> &[Entry] {
        if self.archive {
            &self.archived
        } else {
            &self.entries
        }
    }
    pub fn library(&mut self, s: &Settings) {
        self.archive = false;
        self.go(Page::Library);
        self.index = self
            .entries
            .iter()
            .position(|e| e.id == s.imported)
            .unwrap_or(0)
    }
    pub fn album(&mut self, s: &Settings) {
        self.go(Page::Edit);
        self.draft = Some((
            Entry {
                name: "Album art".into(),
                id: String::new(),
                recipe: s.album_effects,
            },
            Input::Saved,
        ));
    }
    fn is_album(&self) -> bool {
        self.draft.as_ref().is_some_and(|v| v.0.id.is_empty())
    }
    pub fn poll(&mut self, t: f64, s: &mut Settings, m: Option<&Media>, window: &Arc<Window>) {
        if self.page == Page::Pick && self.picker.is_none() {
            let (tx, rx) = mpsc::channel();
            // Winit only exposes the parent handle on the event loop thread.
            let dialog = rfd::FileDialog::new()
                .set_parent(window.as_ref())
                .set_title("Import a background")
                .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif", "bmp"]);
            std::thread::spawn(move || {
                let _ = tx.send(dialog.pick_file());
            });
            self.picker = Some(rx)
        }
        if let Some(rx) = &self.picker {
            match rx.try_recv() {
                Ok(Some(path)) => {
                    self.picker = None;
                    self.import(path)
                }
                Err(mpsc::TryRecvError::Empty) => {}
                _ => {
                    self.picker = None;
                    self.go(Page::Closed)
                }
            }
        }
        if let Some(event) = self.player.poll(t) {
            self.busy = false;
            match event {
                Event::Saved(e) => {
                    s.album_art = false;
                    s.imported = e.id.clone();
                    self.entries.retain(|a| a.id != e.id);
                    self.entries.push(e);
                    self.entries
                        .sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
                    self.go(Page::Closed)
                }
                Event::Moved(id, new_id) => {
                    if s.imported == id {
                        s.imported.clear();
                    }
                    let (from, to) = if self.archive {
                        (&mut self.archived, &mut self.entries)
                    } else {
                        (&mut self.entries, &mut self.archived)
                    };
                    if let Some(i) = from.iter().position(|v| v.id == id) {
                        let mut entry = from.remove(i);
                        if let Some(key) = new_id {
                            entry.id = key;
                            to.push(entry);
                            to.sort_by(|a, b| a.name.cmp(&b.name));
                        }
                    }
                    self.index = self.index.min(from.len().saturating_sub(1));
                    self.player.clear();
                    self.go(Page::Library)
                }
                Event::Failed(e) => self.warning = Some(e),
            }
        }
        if s.album_art || self.is_album() {
            if let Some((generation, data)) = m.and_then(Media::cover) {
                if self.cover.as_ref().is_none_or(|v| {
                    v.0 != generation
                        || !matches!(&v.2,Input::Cover(prev) if Arc::ptr_eq(prev,&data))
                }) {
                    self.cover = Some((
                        generation,
                        uuid::Uuid::new_v4().to_string(),
                        Input::Cover(data),
                    ))
                }
            } else {
                self.cover = None
            }
        } else {
            self.cover = None
        }
    }
    pub fn cycle(&self, s: &mut Settings, back: bool) {
        let n = Kind::ALL.len();
        let all = n + self.entries.len() + 1;
        let current = if s.album_art {
            all - 1
        } else {
            self.entries
                .iter()
                .position(|e| e.id == s.imported)
                .map_or(s.scene as usize, |i| n + i)
        };
        let next = (current + if back { all - 1 } else { 1 }) % all;
        s.album_art = next == all - 1;
        if let Some(k) = Kind::ALL.get(next) {
            s.scene = *k;
            s.imported.clear()
        } else if !s.album_art {
            s.imported = self.entries[next - n].id.clone()
        }
    }
    pub fn label<'a>(&'a self, s: &Settings) -> &'a str {
        if s.album_art {
            "Album art"
        } else {
            self.entries
                .iter()
                .find(|e| e.id == s.imported)
                .map_or(s.scene.label(), |e| e.name.as_str())
        }
    }
    pub fn stage_name(&self, s: &Settings) -> &'static str {
        if s.album_art {
            if self
                .cover
                .as_ref()
                .is_some_and(|(_, id, _)| self.player.ready(id))
            {
                "Album art"
            } else {
                Kind::Ridge.label()
            }
        } else if !s.imported.is_empty() {
            if self.player.ready(&s.imported) {
                "Imported"
            } else {
                Kind::Ridge.label()
            }
        } else {
            s.scene.label()
        }
    }
    pub fn active(&mut self, out: &mut GridLayer, c: &SceneCtx<'_>, s: &Settings) -> bool {
        if s.album_art {
            if let Some((_, id, input)) = &self.cover {
                return self.player.draw(out, c, id, input, s.album_effects, s);
            }
        } else if let Some(entry) = self.entries.iter().find(|e| e.id == s.imported) {
            return self
                .player
                .draw(out, c, &entry.id, &Input::Saved, entry.recipe, s);
        }
        self.player.clear();
        false
    }
    pub fn scroll(&mut self, dir: i32) {
        if self.busy {
            return;
        }
        match self.page {
            Page::Library => {
                self.index = (self.index as i32 + dir)
                    .clamp(0, self.items().len().saturating_sub(1) as i32)
                    as usize
            }
            Page::Edit => {
                self.row = (self.row as i32 + dir).clamp(0, FIELDS.len() as i32 - 1) as usize
            }
            _ => {}
        }
    }
    pub fn key(&mut self, key: KeyCode, s: &mut Settings) {
        use KeyCode::*;
        if self.busy {
            return;
        }
        match (self.page, key) {
            (Page::Pick, _) => {}
            (Page::Confirm, Enter | NumpadEnter | KeyY) => {
                let id = self.items()[self.index].id.clone();
                if self.archive {
                    self.player.purge(id)
                } else {
                    self.player.relocate(id, true)
                }
                self.busy = true
            }
            (Page::Confirm, Escape | KeyN) => self.go(Page::Library),
            (Page::Confirm, _) => {}
            (Page::Library, KeyT) | (Page::Library, Escape) if self.archive || key == KeyT => {
                self.archive = !self.archive;
                self.index = 0;
                self.go(Page::Library)
            }
            (_, Escape) => {
                if self
                    .draft
                    .as_ref()
                    .is_some_and(|(e, i)| !e.id.is_empty() && matches!(i, Input::Saved))
                {
                    self.go(Page::Library)
                } else {
                    self.go(Page::Closed)
                }
            }
            (_, ArrowUp) => self.scroll(-1),
            (_, ArrowDown | Tab) => self.scroll(1),
            (_, Home) => self.scroll(-100000),
            (_, End) => self.scroll(100000),
            (Page::Library, _) if self.archive && self.archived.is_empty() => {}
            (Page::Library, KeyR) if self.archive => {
                self.player
                    .relocate(self.archived[self.index].id.clone(), false);
                self.busy = true;
            }
            (Page::Library, Delete) if self.archive => self.go(Page::Confirm),
            (Page::Library, _) if self.archive => {}
            (Page::Library, KeyI) => self.pick(),
            (Page::Library, _) if self.entries.is_empty() => {}
            (Page::Library, KeyE) => {
                self.go(Page::Edit);
                self.draft = Some((self.entries[self.index].clone(), Input::Saved));
            }
            (Page::Library, Delete) => self.go(Page::Confirm),
            (Page::Library, Enter | NumpadEnter | Space)
                if self.player.ready(&self.entries[self.index].id) =>
            {
                s.imported = self.entries[self.index].id.clone();
                s.album_art = false;
                self.go(Page::Closed)
            }
            (Page::Edit, KeyS) => {
                let (e, input) = self.draft.as_ref().unwrap();
                if e.id.is_empty() {
                    s.album_effects = e.recipe;
                    s.album_art = true;
                    self.go(Page::Closed)
                } else if self.player.ready(&e.id) {
                    self.busy = true;
                    self.player.save(e.clone(), matches!(input, Input::File(_)))
                }
            }
            (Page::Edit, KeyR) => {
                let e = &mut self.draft.as_mut().unwrap().0;
                e.recipe = if e.id.is_empty() {
                    Recipe::album()
                } else {
                    Recipe::default()
                }
            }
            (Page::Edit, ArrowLeft | Minus | ArrowRight | Equal | Space | Enter | NumpadEnter) => {
                let d = if matches!(key, Minus | ArrowLeft) {
                    -1
                } else {
                    1
                };
                FIELDS[self.row].adjust(&mut self.draft.as_mut().unwrap().0.recipe, d, None);
            }
            _ => {}
        }
    }
    pub fn hover(&self, p: Point) -> bool {
        self.hits.iter().any(|(r, _)| r.contains(p))
    }
    pub fn drag(&mut self, p: Point) {
        if let Some((i, r)) = self.drag
            && let Some((e, _)) = &mut self.draft
        {
            let f = ((p.0 - r.x as f32 - 0.5) / (r.width - 1) as f32).clamp(0., 1.);
            FIELDS[i].adjust(&mut e.recipe, 1, Some(f));
        }
    }
    pub fn release(&mut self) {
        self.drag = None
    }
    pub fn click(&mut self, p: Point, s: &mut Settings) {
        if self.busy {
            return;
        }
        if let Some((r, hit)) = self.hits.iter().rev().find(|(r, _)| r.contains(p)).copied() {
            match hit {
                Hit::Key(k) => self.key(k, s),
                Hit::Row(i, dir) => {
                    if self.page == Page::Edit {
                        self.row = i;
                        if dir != 0 {
                            FIELDS[i].adjust(&mut self.draft.as_mut().unwrap().0.recipe, dir, None)
                        }
                    } else {
                        self.index = i
                    }
                }
                Hit::Slider(i) => {
                    self.row = i;
                    self.drag = Some((i, r));
                    self.drag(p)
                }
            }
        }
    }
}
impl Studio {
    pub fn draw(&mut self, ui: &mut GridLayer, s: &Settings, c: &mut SceneCtx<'_>) {
        use KeyCode::*;
        self.hits.clear();
        let (w, h) = (ui.cols, ui.rows);
        if w < 32 || h < 11 {
            text(ui, 0, 0, w, "[ Esc ] Back", MINT);
            text(ui, 0, h / 2, w, "Enlarge to preview", WHITE);
            return;
        }
        let edit = self.page == Page::Edit;
        let confirm = self.page == Page::Confirm;
        let cursor = c.cursor;
        let pad = if w >= 100 { 4 } else { 1 };
        let wide = w >= 80;
        let top = if h >= 24 { 6 } else { 3 };
        let bottom = h - if h >= 24 { 5 } else { 3 };
        let panel = if wide {
            (w * 36 / 100).clamp(36, 58)
        } else {
            w - 2 * pad
        };
        let px = if wide { panel + 2 * pad } else { pad };
        let pw = w - px - pad;
        let ph = if wide {
            (bottom - top - 1).min((pw * ui.rows / ui.cols).max(6))
        } else {
            ((bottom - top) / 2).max(2)
        };
        let py = if wide {
            top + 1 + (bottom - top - ph - 1) / 2
        } else {
            top
        };
        let heading = match self.page {
            Page::Pick => "CHOOSE AN IMAGE",
            Page::Edit if self.is_album() => "ALBUM ART",
            Page::Edit => "IMAGE STUDIO",
            Page::Confirm if self.archive => "DELETE FOREVER?",
            Page::Confirm => "ARCHIVE COPY?",
            Page::Library if self.archive => "ARCHIVE",
            _ => "MY IMAGES",
        };
        let hy = if top > 3 { 2 } else { 1 };
        let back = if confirm {
            "[ Esc ] Keep"
        } else {
            "[ Esc ] Back"
        };
        ui.text(pad, hy, back, if confirm { MINT } else { DIM }, CLEAR);
        self.hits.push((
            Rect {
                x: pad,
                y: hy - 1,
                width: back.len(),
                height: 3,
            },
            Hit::Key(Escape),
        ));
        ui.text(pad + 15, hy, heading, WHITE, CLEAR);
        if top > 3 {
            rule(ui, pad, 4, w - 2 * pad)
        }
        if self.page == Page::Pick {
            text(
                ui,
                pad,
                top,
                w - 2 * pad,
                "Choose PNG, JPEG, WebP, GIF or BMP in the file picker.",
                MINT,
            );
            return;
        }
        let current = if let Some((entry, input)) = &self.draft {
            Some((entry, input))
        } else {
            (if self.archive {
                &self.archived
            } else {
                &self.entries
            })
            .get(self.index)
            .map(|e| (e, &Input::Saved))
        };
        let mut name = String::new();
        let mut status = String::new();
        let mut ready = false;
        if let Some((e, input)) = current {
            name = e.name.clone();
            if self
                .tile
                .as_ref()
                .is_none_or(|g| (g.cols, g.rows) != (pw, ph))
            {
                self.tile = Some(Grid::new(pw, ph).background)
            }
            let tile = self.tile.as_mut().unwrap();
            let rect = Rect {
                x: px,
                y: py,
                width: pw,
                height: ph,
            };
            c.cursor = cursor
                .filter(|&p| rect.contains(p))
                .map(|(x, y)| (x - px as f32, y - py as f32));
            ready = if e.id.is_empty() {
                if let Some((_, id, source)) = &self.cover {
                    self.player.draw(tile, c, id, source, e.recipe, s)
                } else {
                    self.player.clear();
                    false
                }
            } else {
                self.player.draw(tile, c, &e.id, input, e.recipe, s)
            };
            if ready {
                for j in 0..ph {
                    let dest = (py + j) * w + px;
                    ui.cells[dest..dest + pw].copy_from_slice(&tile.cells[j * pw..(j + 1) * pw])
                }
                let n = self.player.count();
                status = if n > 1 {
                    if s.reduce_flashing || s.reduce_motion {
                        "Paused".into()
                    } else {
                        format!("{n} frames")
                    }
                } else {
                    "Still".into()
                };
                status.push_str(&format!("  ·  {pw} x {ph}"));
            } else {
                fill(ui, rect, CARD);
                let message = if e.id.is_empty() && self.cover.is_none() {
                    "No cover yet · Midnight Ridge will play"
                } else {
                    self.player
                        .error
                        .as_deref()
                        .unwrap_or("Building preview...")
                };
                text(ui, px + 1, py + ph / 2, pw - 2, message, GOLD)
            }
        } else {
            self.player.clear();
            text(
                ui,
                px,
                py + ph / 2,
                pw,
                if self.archive {
                    "Archive is empty."
                } else {
                    "Import an image to start your library."
                },
                DIM,
            )
        }
        if wide {
            text(ui, px, top, pw.saturating_sub(22), &name, MINT);
            let len = status.chars().count();
            text(ui, w - pad - len, top, len, &status, LILAC);
            if py > top + 2 {
                rule(ui, px, py - 1, pw);
                rule(ui, px, py + ph, pw)
            }
        }
        if w >= 70 {
            let note = if self.busy {
                "Saving..."
            } else if confirm {
                "Your original file stays on disk"
            } else if s.reduce_motion {
                "Reduce motion · Static preview"
            } else if s.reduce_flashing && self.player.count() > 1 {
                "Reduce flashing · Paused"
            } else if edit {
                "LIVE PREVIEW"
            } else {
                "LOCAL LIBRARY"
            };
            text(
                ui,
                w - pad - note.chars().count(),
                hy,
                34,
                note,
                if confirm { GOLD } else { MINT },
            )
        }
        let y0 = if wide { top } else { py + ph + 1 };
        let room = bottom.saturating_sub(y0).max(1);
        let total = if edit {
            FIELDS.len()
        } else {
            self.items().len()
        };
        let active = if edit { self.row } else { self.index };
        let grouped = edit && room >= 24;
        let stride = if room >= 42 {
            2
        } else if edit {
            1
        } else {
            (room / total.max(1)).clamp(1, 3)
        };
        let shown = room / stride;
        let start = (active + 1).saturating_sub(shown);
        let end = pad + panel;
        if grouped {
            for (y, label) in [
                (y0, "01  IMAGE"),
                (y0 + 10 * stride + 4, "02  LIVING EFFECTS"),
            ] {
                ui.text(pad + 1, y, label, MINT, CLEAR);
                rule(ui, pad + label.len() + 3, y, panel - label.len() - 4);
            }
            if room >= 18 * stride + 12 {
                let info = match FIELDS[self.row] {
                    Fit => {
                        "Fill crops the edges. Fit keeps the full image. Fit right leaves more room for lyrics."
                    }
                    Ramp => "Change the characters used to draw shadows, midtones and highlights.",
                    Color => {
                        "Original samples the image colors. Theme uses a single tint from your palette."
                    }
                    Brightness => {
                        "Lighten or darken the whole image before choosing each character."
                    }
                    Contrast => {
                        "Separate light and dark areas. Lower values soften the transitions."
                    }
                    Gamma => {
                        "Raise gamma to bring out detail in shadows without washing out the highlights."
                    }
                    Saturation => {
                        "Adjust color intensity in Original mode. Zero gives a grayscale image."
                    }
                    Invert => "Use dense characters for the darkest parts of a light image.",
                    Edges => "Trace strong outlines with directional characters.",
                    Dither => "Use a mix of nearby characters to show finer shades between tones.",
                    Shimmer => "Gently vary the characters in smooth areas of the image.",
                    Breath => "Let the image brighten and fade in a slow cycle.",
                    Depth => {
                        "Move your pointer over the preview. Bright details shift more than shadows."
                    }
                    Weather | Amount => {
                        "Weather appears in smooth areas connected to the top edge of the image."
                    }
                    Sparkle => "Add a brief glint to the brightest highlights.",
                    Wind => "Sway textured areas near the top of the image.",
                    Glitch => {
                        "Shift a few rows during intense lyric moments on the listening screen."
                    }
                };
                let y = y0 + 18 * stride + 8;
                ui.text(pad + 1, y, FIELDS[self.row].label(), WHITE, CLEAR);
                super::wrap(
                    ui,
                    Rect {
                        x: pad + 1,
                        y: y + 2,
                        width: panel - 2,
                        height: bottom - y - 1,
                    },
                    info,
                );
            }
        }
        for (j, i) in (start..total).take(shown).enumerate() {
            let y = y0
                + j * stride
                + if !grouped {
                    0
                } else if i < 10 {
                    2
                } else {
                    6
                };
            let line = y + stride / 2;
            let rect = Rect {
                x: pad,
                y,
                width: panel,
                height: stride,
            };
            let hot = cursor.is_some_and(|p| rect.contains(p));
            let bg = if i == active {
                ACTIVE
            } else if hot {
                CARD
            } else {
                BASE
            };
            if hot || i == active {
                fill(ui, rect, bg)
            }
            if i == active {
                ui.text(pad, line, "▌", MINT, bg)
            }
            if let Some((entry, _)) = &self.draft {
                let field = FIELDS[i];
                let mut r = entry.recipe;
                let label = field.label();
                let v = field.value(r);
                let ink = if i == active {
                    MINT
                } else if i >= 10 {
                    LILAC
                } else {
                    WHITE
                };
                ui.text(pad + 2, line, &short(label, panel - 18), ink, bg);
                ui.text(end - 4 - v.chars().count(), line, &v, ink, bg);
                ui.text(end - 15, line, "←", DIM, bg);
                ui.text(end - 2, line, "→", DIM, bg);
                let slider = field.slider(&mut r);
                self.hits
                    .push((rect, Hit::Row(i, if slider.is_some() { 0 } else { 1 })));
                self.hits.push((
                    Rect {
                        x: end - 16,
                        width: 3,
                        ..rect
                    },
                    Hit::Row(i, -1),
                ));
                self.hits.push((
                    Rect {
                        x: end - 3,
                        width: 3,
                        ..rect
                    },
                    Hit::Row(i, 1),
                ));
                if let Some((val, lo, hi)) = slider
                    && panel >= 38
                {
                    let size = panel - 34;
                    let pos = ((f32::from((*val).clamp(lo, hi) - lo) / f32::from(hi - lo))
                        * (size - 1) as f32)
                        .round() as usize;
                    let x = pad + 17;
                    ui.text(x, line, &"─".repeat(size), RULE, bg);
                    ui.text(x, line, &"─".repeat(pos), ink, bg);
                    ui.text(x + pos, line, "●", ink, bg);
                    self.hits.push((
                        Rect {
                            x,
                            width: size,
                            ..rect
                        },
                        Hit::Slider(i),
                    ));
                }
            } else {
                let e = &self.items()[i];
                ui.text(pad + 2, line, &short(&e.name, panel - 12), WHITE, bg);
                if !s.album_art && s.imported == e.id {
                    ui.text(end - 8, line, "Active", MINT, bg)
                }
                if !confirm {
                    self.hits.push((rect, Hit::Row(i, 0)))
                }
            }
        }
        if total > shown {
            let thumb = y0 + active * (room - 1) / (total - 1);
            ui.text(end, thumb, "▌", MINT, CLEAR)
        }
        if h >= 24 {
            rule(ui, pad, bottom + 1, w - 2 * pad)
        }
        let by = h - if h >= 24 { 3 } else { 2 };
        let mut actions = vec![];
        if confirm {
            actions.push((
                if self.archive {
                    "[ Y ] Delete forever"
                } else {
                    "[ Y ] Archive on disk"
                },
                KeyY,
                GOLD,
            ))
        } else if self.archive && !edit {
            if total > 0 {
                actions.push(("[ R ] Restore", KeyR, MINT));
                actions.push(("[ Del ] Delete", Delete, GOLD));
            }
            actions.push(("[ T ] My images", KeyT, LILAC));
        } else if edit {
            actions.push((
                "[ S ] Save & use",
                KeyS,
                if ready || self.is_album() { MINT } else { DIM },
            ));
            actions.push(("[ R ] Reset", KeyR, LILAC));
        } else {
            if total > 0 {
                actions.push(("[ Enter ] Use", Enter, MINT));
                actions.push(("[ E ] Edit", KeyE, LILAC));
                actions.push(("[ Del ] Archive", Delete, GOLD));
            }
            actions.push(("[ I ] Import", KeyI, MINT));
            actions.push(("[ T ] Archive", KeyT, LILAC));
        }
        let mut x = pad;
        let mut y = by;
        for (label, k, ink) in actions {
            if x + label.len() > w - pad {
                x = pad;
                y += 1
            }
            let rect = Rect {
                x,
                y,
                width: label.len(),
                height: 1,
            };
            let hot = cursor.is_some_and(|p| rect.contains(p));
            ui.text(
                x,
                y,
                label,
                if hot { BASE } else { ink },
                if hot { ink } else { CLEAR },
            );
            self.hits.push((rect, Hit::Key(k)));
            x += label.len() + 3;
        }
        let hint = if let Some(e) = &self.warning {
            e.as_str()
        } else if !wide {
            ""
        } else if confirm {
            if self.archive {
                "Permanently delete the app copy?"
            } else {
                "Keeps a copy on disk. T opens Archive."
            }
        } else if !edit {
            if self.archive {
                "Saved on disk"
            } else {
                "↑ ↓  Browse"
            }
        } else if self.row >= 10 && s.reduce_motion {
            "Turn off Reduce motion to preview effects"
        } else if matches!(FIELDS[self.row], Sparkle | Glitch) && s.reduce_flashing {
            "Disabled by Reduce flashing"
        } else if self.row >= 10 {
            "Living effects  ·  Set to zero to turn off"
        } else {
            "↑ ↓  Select    ← →  Adjust"
        };
        let right = w - pad;
        if self.warning.is_some() && !wide {
            text(ui, pad, by - 1, w - pad * 2, hint, GOLD)
        } else if x < right {
            text(
                ui,
                x.max(right.saturating_sub(hint.chars().count())),
                by,
                right - x,
                hint,
                if self.warning.is_some() { GOLD } else { DIM },
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;
    #[test]
    fn cycle_includes_imports_and_album_with_fallback() {
        let entry = Entry::new(std::path::Path::new("test.gif"));
        let studio = Studio {
            entries: vec![entry.clone()],
            ..Default::default()
        };
        let mut s = Settings {
            scene: Kind::Waves,
            ..Default::default()
        };
        studio.cycle(&mut s, false);
        assert_eq!(s.imported, entry.id);
        studio.cycle(&mut s, false);
        assert!(s.album_art);
        assert_eq!(studio.stage_name(&s), Kind::Ridge.label());
        studio.cycle(&mut s, true);
        assert_eq!(studio.label(&s), "test");
        studio.cycle(&mut s, true);
        assert_eq!(s.scene, Kind::Waves);
        assert!(s.imported.is_empty());
    }
    #[test]
    fn edits_and_removal_require_confirmation() {
        let mut studio = Studio::default();
        let mut s = Settings::default();
        studio.album(&s);
        studio.key(ArrowLeft, &mut s);
        studio.key(Escape, &mut s);
        assert_eq!(s, Settings::default());
        studio.album(&s);
        studio.key(ArrowLeft, &mut s);
        studio.key(KeyS, &mut s);
        assert!(s.album_art);
        assert_eq!(s.album_effects.tone.framing, 1);
        studio
            .entries
            .push(Entry::new(std::path::Path::new("test.png")));
        studio.library(&s);
        studio.key(Delete, &mut s);
        studio.key(Escape, &mut s);
        assert_eq!(studio.count(), 1);
        assert!(!studio.busy);
    }
}
