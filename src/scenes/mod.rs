mod ambient;
mod aurora;
pub use ambient::{Backdrop, Kind};
mod deep_drift;
mod ember;
pub mod imported;
mod lantern_pond;
mod menu_field;
mod night_rain;
mod ridge;
mod tidewater;
mod watcher;

use crate::render::grid::GridLayer;
use rand_pcg::Pcg32;

pub type Point = (f32, f32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Rect {
    pub fn contains(self, (x, y): Point) -> bool {
        x >= self.x as f32
            && y >= self.y as f32
            && x < (self.x + self.width) as f32
            && y < (self.y + self.height) as f32
    }
}

pub struct SceneCtx<'a> {
    pub t: f64,
    pub dt: f32,
    pub cols: u16,
    pub rows: u16,
    pub cursor: Option<Point>,
    pub cursor_velocity: Point,
    pub song_time: Option<f64>,
    pub intensity: f32,
    pub reduce_motion: bool,
    pub reduce_flashing: bool,
    pub style: crate::config::Style,
    pub rng: &'a mut Pcg32,
}

pub trait Scene {
    fn name(&self) -> &'static str;
    fn resize(&mut self, cols: u16, rows: u16);
    fn update(&mut self, ctx: &mut SceneCtx<'_>);
    fn draw(&self, layer: &mut GridLayer);
    fn pointer_moved(&mut self, _at: Point, _t: f64) {}
    fn click(&mut self, _at: Point, _t: f64) {}
    fn lyric_zones(&self) -> Vec<Rect> {
        Vec::new()
    }
}

pub struct SceneEntry {
    pub id: &'static str,
    pub create: fn() -> Box<dyn Scene>,
}

pub const REGISTRY: &[SceneEntry] = &[SceneEntry {
    id: "field",
    create: || Box::<menu_field::Field>::default(),
}];

pub fn create(id: &str) -> Option<Box<dyn Scene>> {
    REGISTRY.iter().find(|s| s.id == id).map(|s| (s.create)())
}
