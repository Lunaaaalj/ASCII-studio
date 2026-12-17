//! Each style turns a toned sample image into one `Tile` per character cell.

pub mod blocks;
pub mod calligram;
pub mod edges;
pub mod glyph_match;
pub mod ramp;

/// The image resampled to `cols*sx` × `rows*sy`, after tone mapping.
pub struct Toned {
    pub cols: usize,
    pub rows: usize,
    pub sx: usize,
    pub sy: usize,
    /// How much "ink" a pixel wants: follows brightness on dark backgrounds,
    /// darkness on light ones, and is zero where transparent.
    pub ink: Vec<f32>,
    pub luma: Vec<f32>,
    pub rgb: Vec<[f32; 3]>,
    pub alpha: Vec<f32>,
}

impl Toned {
    pub fn width(&self) -> usize {
        self.cols * self.sx
    }

    /// Averages over the pixel rows `from..to` of one cell.
    pub fn average(&self, cx: usize, cy: usize, from: usize, to: usize) -> Tile {
        let mut t = Tile::default();
        let mut weight = 0.0;
        for y in cy * self.sy + from..cy * self.sy + to {
            for x in cx * self.sx..(cx + 1) * self.sx {
                let i = y * self.width() + x;
                t.ink += self.ink[i];
                t.luma += self.luma[i];
                t.alpha += self.alpha[i];
                for k in 0..3 {
                    t.rgb[k] += self.rgb[i][k] * self.alpha[i];
                }
                weight += self.alpha[i];
            }
        }
        let n = ((to - from) * self.sx) as f32;
        t.ink /= n;
        t.luma /= n;
        t.alpha /= n;
        if weight > 0.0 {
            t.rgb = t.rgb.map(|v| v / weight);
        }
        t
    }

    pub fn cell(&self, cx: usize, cy: usize) -> Tile {
        self.average(cx, cy, 0, self.sy)
    }

    pub fn tiles(&self, chars: impl IntoIterator<Item = char>) -> Vec<Tile> {
        chars
            .into_iter()
            .enumerate()
            .map(|(i, ch)| Tile { ch, ..self.cell(i % self.cols, i / self.cols) })
            .collect()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Tile {
    pub ch: char,
    pub ink: f32,
    pub luma: f32,
    pub alpha: f32,
    pub rgb: [f32; 3],
    /// How far the colour fades into the background, 0..1.
    pub fade: f32,
    /// Outline that thickens the character, in thousandths of an em.
    pub bold: u8,
    /// Set by half blocks: the colour information of the lower half.
    pub lower: Option<Box<Tile>>,
}
