//! Picks, for every tile, the glyph whose rendered shape is most similar (SSIM).

use super::{Tile, Toned};
use crate::settings::StyleSettings;
use fontdue::Font;
use rayon::prelude::*;

/// Glyphs are rasterised this much larger, then box filtered down.
const SUPER: usize = 4;

pub struct GlyphSet {
    glyphs: Vec<Glyph>,
    max_mean: f32,
}

struct Glyph {
    ch: char,
    pixels: Vec<f32>,
    mean: f32,
    var: f32,
}

pub fn charset(s: &StyleSettings) -> Vec<char> {
    let ascii = (' '..='~').collect::<Vec<_>>();
    let mut set = match s.match_set.as_str() {
        "extended" => [ascii, "─│┌┐└┘├┤┬┴┼╱╲╳▀▄█▌▐░▒▓".chars().collect()].concat(),
        "custom" => s.charset.chars().filter(|c| !c.is_control()).collect(),
        _ => ascii,
    };
    set.sort();
    set.dedup();
    if set.is_empty() {
        set = vec![' ', '#'];
    }
    set
}

fn stats(v: &[f32]) -> (f32, f32) {
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    let var = v.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / v.len() as f32;
    (mean, var)
}

pub fn build(font: &Font, chars: &[char], w: usize, h: usize) -> GlyphSet {
    let (bw, bh) = (w * SUPER, h * SUPER);
    let px = bw as f32 / crate::fonts::advance(font);
    let glyphs: Vec<Glyph> = chars
        .iter()
        .map(|&ch| {
            let big = crate::raster::glyph_mask(font, ch, bw, bh, px);
            let mut pixels = vec![0.0; w * h];
            for (i, v) in big.iter().enumerate() {
                pixels[(i / bw / SUPER) * w + (i % bw) / SUPER] += v / (SUPER * SUPER) as f32;
            }
            let (mean, var) = stats(&pixels);
            Glyph { ch, pixels, mean, var }
        })
        .collect();
    let max_mean = glyphs.iter().map(|g| g.mean).fold(0.01, f32::max);
    GlyphSet { glyphs, max_mean }
}

/// The sample per cell must be the same size the glyph set was built with.
pub fn render(t: &Toned, set: &GlyphSet, structure: f32) -> Vec<Tile> {
    const C1: f32 = 0.0001;
    const C2: f32 = 0.0009;
    let chars: Vec<char> = (0..t.cols * t.rows)
        .into_par_iter()
        .map(|i| {
            let (cx, cy) = (i % t.cols, i / t.cols);
            // Scale so solid ink corresponds to the densest glyph available.
            let tile: Vec<f32> = (0..t.sx * t.sy)
                .map(|p| t.ink[(cy * t.sy + p / t.sx) * t.width() + cx * t.sx + p % t.sx] * set.max_mean)
                .collect();
            let (mean, var) = stats(&tile);
            let score = |g: &Glyph| {
                let cov = tile.iter().zip(&g.pixels).map(|(a, b)| (a - mean) * (b - g.mean)).sum::<f32>()
                    / tile.len() as f32;
                let ssim = ((2.0 * mean * g.mean + C1) * (2.0 * cov + C2))
                    / ((mean * mean + g.mean * g.mean + C1) * (var + g.var + C2));
                let tone = 1.0 - (mean - g.mean).abs() / set.max_mean;
                structure * ssim + (1.0 - structure) * tone
            };
            set.glyphs
                .iter()
                .map(|g| (g.ch, score(g)))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(' ', |(ch, _)| ch)
        })
        .collect();
    t.tiles(chars)
}
