use super::{Tile, Toned};
use crate::{dither, settings::StyleSettings};

/// Dot bit for each [row][column] of the 2×4 Braille cell (offset from U+2800).
pub const BRAILLE_BITS: [[u32; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

/// Needs a 2×4 sample per cell.
pub fn braille(t: &Toned, s: &StyleSettings) -> Vec<Tile> {
    let shifted: Vec<f32> = t.ink.iter().map(|&v| v + 0.5 - s.braille_threshold).collect();
    let dots = dither::quantize(&shifted, t.width(), 2, &s.dither, s.dither_strength);
    let chars = (0..t.cols * t.rows).map(|i| {
        let (cx, cy) = (i % t.cols, i / t.cols);
        let mut code = 0x2800;
        for (row, bits) in BRAILLE_BITS.iter().enumerate() {
            for (col, bit) in bits.iter().enumerate() {
                let p = (cy * t.sy + row) * t.width() + cx * t.sx + col;
                if dots[p] == 1 && t.alpha[p] >= 0.5 {
                    code |= bit;
                }
            }
        }
        char::from_u32(code).expect("Braille block is contiguous")
    });
    t.tiles(chars)
}

/// Needs a 1×2 sample per cell: the glyph colour is the top, its background the bottom.
pub fn half(t: &Toned) -> Vec<Tile> {
    (0..t.cols * t.rows)
        .map(|i| {
            let (cx, cy) = (i % t.cols, i / t.cols);
            let lower = t.average(cx, cy, 1, 2);
            Tile { ch: '▀', lower: Some(Box::new(lower)), ..t.average(cx, cy, 0, 1) }
        })
        .collect()
}
