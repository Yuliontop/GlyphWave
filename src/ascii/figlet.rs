use anyhow::{Context, Result};
use figlet_rs::FIGlet;

pub struct Banner {
    pub width: usize,
    pub lines: Vec<String>,
}

impl Banner {
    // Each font pixel becomes either a 2x1 full block or half of a cell.
    pub fn new(font: &FIGlet, label: &str, large: bool) -> Result<Self> {
        let bitmap = font.convert(label).context("Empty FIGlet label")?.as_str();
        let rows: Vec<_> = bitmap.lines().map(str::as_bytes).collect();
        let cols = rows
            .iter()
            .map(|r| r.len())
            .max()
            .unwrap_or(1)
            .saturating_sub(1);
        let lit = |x: usize, y: usize| rows.get(y).and_then(|r| r.get(x)) == Some(&b'#');
        let mut lines = Vec::new();
        for y in (0..rows.len()).step_by(if large { 1 } else { 2 }) {
            let mut line = String::new();
            for x in 0..cols {
                let top = lit(x, y);
                if large {
                    line.push_str(if top { "██" } else { "  " });
                } else {
                    line.push(match (top, lit(x, y + 1)) {
                        (false, false) => ' ',
                        (false, true) => '▄',
                        (true, false) => '▀',
                        (true, true) => '█',
                    });
                }
            }
            lines.push(line);
        }
        Ok(Self {
            width: cols * if large { 2 } else { 1 },
            lines,
        })
    }
}

pub fn menu_font() -> Result<FIGlet> {
    FIGlet::from_content(include_str!("../../assets/figlet/glyphwave-mini.flf"))
        .map_err(anyhow::Error::msg)
}
