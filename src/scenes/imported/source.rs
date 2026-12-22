use super::Recipe;
use anyhow::{Context, Result, ensure};
use image::{
    AnimationDecoder, ImageFormat, ImageReader, RgbaImage,
    codecs::{gif::GifDecoder, webp::WebPDecoder},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::Arc,
};
use uuid::Uuid;

const MB: usize = 1024 * 1024;
const LONG: u32 = 1600;
const LIMIT: usize = 96 * MB;
const FRAMES: usize = 600;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub recipe: Recipe,
    #[serde(skip)]
    pub id: String,
}
impl Entry {
    pub fn new(path: &Path) -> Self {
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .filter(|c| !c.is_control())
            .take(64)
            .collect();
        Self {
            name,
            id: Uuid::new_v4().to_string(),
            recipe: Recipe::default(),
        }
    }
}
pub fn root() -> Option<PathBuf> {
    if let Some(path) = std::env::args_os().skip_while(|x| x != "--config").nth(1) {
        return Some(PathBuf::from(path).with_extension("backgrounds"));
    }
    Some(
        directories::ProjectDirs::from("app", "", "Glyphwave")?
            .data_dir()
            .join("backgrounds"),
    )
}

fn read(path: &Path, max: usize) -> Result<Vec<u8>> {
    let file = fs::File::open(path)?;
    ensure!(file.metadata()?.is_file(), "Expected an image file");
    let mut data = Vec::new();
    file.take((max + 1) as u64).read_to_end(&mut data)?;
    ensure!(data.len() <= max, "File exceeds size limit");
    Ok(data)
}
pub fn catalog(archived: bool) -> Vec<Entry> {
    let mut entries = vec![];
    if let Some(root) = root()
        && let Ok(items) = fs::read_dir(root)
    {
        for item in items.flatten() {
            let id = item.file_name().to_string_lossy().into_owned();
            let Some(name) = (if archived {
                id.strip_prefix("removed-")
            } else {
                Some(id.as_str())
            }) else {
                continue;
            };
            if Uuid::try_parse(name).is_ok()
                && item.file_type().is_ok_and(|t| t.is_dir())
                && let Ok(data) = read(&item.path().join("settings.json"), 16384)
                && let Ok(mut entry) = serde_json::from_slice::<Entry>(&data)
            {
                entry.id = id;
                entries.push(entry);
            }
        }
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    entries
}

#[derive(Clone)]
pub enum Input {
    File(PathBuf),
    Saved,
    Cover(Arc<[u8]>),
}
#[derive(Default)]
pub struct Source {
    pub frames: Vec<RgbaImage>,
    pub delays: Vec<u32>,
    bytes: usize,
}
fn check_size(w: u32, h: u32) -> Result<()> {
    ensure!(
        w > 0 && h > 0 && w.max(h) <= 32768 && w as u64 * h as u64 <= 32_000_000,
        "Image exceeds 32 megapixels"
    );
    Ok(())
}
impl Source {
    fn push(&mut self, img: RgbaImage, delay: u32) -> Result<()> {
        let (w, h) = img.dimensions();
        check_size(w, h)?;
        let long = w.max(h);
        let img = if long > LONG {
            image::imageops::thumbnail(&img, (w * LONG / long).max(1), (h * LONG / long).max(1))
        } else {
            img
        };
        self.bytes += img.len();
        ensure!(
            self.bytes <= LIMIT && self.frames.len() < FRAMES,
            "Animation exceeds 600 frames or 96 MiB decoded"
        );
        self.frames.push(img);
        self.delays.push(if delay == 0 { 100 } else { delay });
        Ok(())
    }
    fn decode(data: &[u8]) -> Result<Self> {
        let format = image::guess_format(data).context("Choose PNG, JPEG, WebP, GIF or BMP")?;
        let cursor = Cursor::new(data);
        let (w, h) = ImageReader::with_format(cursor.clone(), format).into_dimensions()?;
        check_size(w, h)?;
        let mut source = Self::default();
        let animated = match format {
            ImageFormat::Gif => Some(GifDecoder::new(cursor)?.into_frames()),
            ImageFormat::WebP => {
                let decoder = WebPDecoder::new(cursor)?;
                decoder.has_animation().then(|| decoder.into_frames())
            }
            _ => None,
        };
        if let Some(frames) = animated {
            for frame in frames {
                let frame = frame?;
                let (n, d) = frame.delay().numer_denom_ms();
                source.push(frame.into_buffer(), n / d.max(1))?;
            }
        } else {
            use image::ImageDecoder;
            let mut decoder = ImageReader::with_format(Cursor::new(data), format).into_decoder()?;
            let orientation = decoder.orientation()?;
            let mut img = image::DynamicImage::from_decoder(decoder)?;
            img.apply_orientation(orientation);
            source.push(img.into_rgba8(), 100)?;
        }
        ensure!(!source.frames.is_empty(), "No image frames");
        Ok(source)
    }
    pub fn load(id: &str, input: &Input) -> Result<Self> {
        match input {
            Input::File(path) => Self::decode(&read(path, 48 * MB)?),
            Input::Cover(data) => Self::decode(data),
            Input::Saved => Self::restore(&folder(id)?),
        }
    }
    fn restore(dir: &Path) -> Result<Self> {
        let delays: Vec<u32> = serde_json::from_slice(&read(&dir.join("timing.json"), 16384)?)?;
        ensure!((1..=FRAMES).contains(&delays.len()), "Invalid timing data");
        let mut source = Source::default();
        for (i, delay) in delays.into_iter().enumerate() {
            let data = read(&dir.join(format!("{i}.png")), 16 * MB)?;
            let (w, h) =
                ImageReader::with_format(Cursor::new(&data), ImageFormat::Png).into_dimensions()?;
            ensure!(w.max(h) <= LONG, "Invalid frame size");
            source.push(
                image::load_from_memory_with_format(&data, ImageFormat::Png)?.into_rgba8(),
                delay,
            )?;
        }
        Ok(source)
    }
    // Keep composited RGBA frames, including transparency and original delays.
    // Publish the manifest last so interrupted writes never enter the gallery.
    fn save_at(&self, dir: &Path, entry: &Entry, new: bool) -> Result<()> {
        if new {
            fs::create_dir_all(dir)?;
            for (i, img) in self.frames.iter().enumerate() {
                img.save(dir.join(format!("{i}.png")))?
            }
            fs::write(dir.join("timing.json"), serde_json::to_vec(&self.delays)?)?;
        }
        let tmp = dir.join(format!("{}.tmp", Uuid::new_v4()));
        fs::write(&tmp, serde_json::to_vec_pretty(entry)?)?;
        fs::rename(tmp, dir.join("settings.json"))?;
        Ok(())
    }
    pub fn save(&self, entry: &Entry, new: bool) -> Result<()> {
        let dest = folder(&entry.id)?;
        if !new {
            return self.save_at(&dest, entry, false);
        }
        fs::create_dir_all(dest.parent().context("Missing gallery")?)?;
        let stage = dest.with_file_name(format!("pending-{}", Uuid::new_v4()));
        fs::create_dir(&stage)?;
        let result = self
            .save_at(&stage, entry, true)
            .and_then(|()| Ok(fs::rename(&stage, &dest)?));
        if result.is_err() {
            let _ = fs::remove_dir_all(&stage);
        }
        result
    }
}
fn folder(id: &str) -> Result<PathBuf> {
    Uuid::try_parse(id.strip_prefix("removed-").unwrap_or(id))?;
    Ok(root().context("No data folder")?.join(id))
}
pub fn relocate(id: &str, archive: bool) -> Result<String> {
    ensure!(
        id.starts_with("removed-") != archive,
        "Invalid image location"
    );
    let dir = folder(id)?;
    ensure!(
        fs::symlink_metadata(&dir)?.file_type().is_dir(),
        "Invalid image directory"
    );
    let prefix = if archive { "removed-" } else { "" };
    let new_id = format!("{prefix}{}", Uuid::new_v4());
    fs::rename(&dir, dir.with_file_name(&new_id))?;
    Ok(new_id)
}
pub fn purge(id: &str) -> Result<()> {
    ensure!(
        id.starts_with("removed-"),
        "Archive the image before deleting it"
    );
    purge_frames(&folder(id)?)
}
fn purge_frames(dir: &Path) -> Result<()> {
    ensure!(
        fs::symlink_metadata(dir)?.file_type().is_dir(),
        "Invalid archive directory"
    );
    let mut owned = Vec::new();
    for item in fs::read_dir(dir)? {
        let item = item?;
        let name = item.file_name();
        let name = name.to_str().context("Unknown archive file")?;
        let frame = name
            .strip_suffix(".png")
            .and_then(|v| v.parse::<usize>().ok())
            .is_some_and(|i| i < FRAMES && name == format!("{i}.png"));
        ensure!(
            item.file_type()?.is_file()
                && (frame || matches!(name, "timing.json" | "settings.json")),
            "Unexpected archive content. Nothing deleted."
        );
        owned.push(item.path());
    }
    owned.sort_by_key(|p| p.ends_with("settings.json"));
    for file in owned {
        fs::remove_file(file)?;
    }
    fs::remove_dir(dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gif_round_trip_keeps_pixels_and_timing() -> Result<()> {
        use image::{Delay, Frame, Rgba, codecs::gif::GifEncoder};
        let mut bytes = vec![];
        {
            let mut encoder = GifEncoder::new(&mut bytes);
            for (red, ms) in [(255, 40), (0, 170)] {
                encoder.encode_frame(Frame::from_parts(
                    RgbaImage::from_pixel(6, 4, Rgba([red, 45, 94, 255])),
                    0,
                    0,
                    Delay::from_numer_denom_ms(ms, 1),
                ))?;
            }
        }
        let source = Source::decode(&bytes)?;
        assert_eq!(source.delays, [40, 170]);
        let entry = Entry::new(Path::new("timing.gif"));
        let dir = std::env::temp_dir().join(&entry.id);
        source.save_at(&dir, &entry, true)?;
        let copy = Source::restore(&dir)?;
        assert_eq!(copy.delays, source.delays);
        assert_eq!(copy.frames, source.frames);
        fs::write(dir.join("unrelated.txt"), "keep")?;
        assert!(purge_frames(&dir).is_err());
        assert!(dir.join("0.png").exists());
        fs::remove_file(dir.join("unrelated.txt"))?;
        purge_frames(&dir)?;
        assert!(!dir.exists());
        assert!(purge(&entry.id).is_err());
        Ok(())
    }
    #[test]
    fn bounds_and_invalid_files() {
        assert!(Source::decode(b"broken").is_err());
        assert!(check_size(8192, 8192).is_err());
        assert!(folder("../config").is_err());
        let mut src = Source::default();
        src.push(RgbaImage::new(3200, 40), 1).unwrap();
        assert_eq!(src.frames[0].dimensions(), (1600, 20));
    }
}
