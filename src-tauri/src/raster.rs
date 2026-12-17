//! Draws characters and whole grids to pixels. Shared by PNG/GIF export and font matching.

use crate::{grid::Grid, settings::Layout};
use fontdue::Font;
use image::{Rgba, RgbaImage};
use std::collections::HashMap;

/// Coverage mask (0..1) of one character in a `w` × `h` cell.
pub fn glyph_mask(font: &Font, ch: char, w: usize, h: usize, px: f32) -> Vec<f32> {
    if let Some(mask) = geometric_mask(ch, w, h) {
        return mask;
    }
    let mut mask = vec![0.0; w * h];
    if ch == ' ' || font.lookup_glyph_index(ch) == 0 {
        return mask;
    }
    let (m, bitmap) = font.rasterize(ch, px);
    let line = font.horizontal_line_metrics(px);
    let (ascent, descent) = line.map_or((px * 0.8, -px * 0.2), |l| (l.ascent, l.descent));
    let baseline = (h as f32 - (ascent - descent)) / 2.0 + ascent;
    let left = ((w as f32 - m.advance_width) / 2.0 + m.xmin as f32).round() as i64;
    let top = (baseline - m.height as f32 - m.ymin as f32).round() as i64;
    for gy in 0..m.height {
        for gx in 0..m.width {
            let (x, y) = (left + gx as i64, top + gy as i64);
            if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                mask[y as usize * w + x as usize] = bitmap[gy * m.width + gx] as f32 / 255.0;
            }
        }
    }
    mask
}

/// The same mask with an outline of `stroke` pixels around the character, drawn large and averaged
/// down because most outlines are thinner than a pixel.
fn bold_mask(font: &Font, ch: char, w: usize, h: usize, px: f32, stroke: f32) -> Vec<f32> {
    const K: usize = 4;
    let (bw, bh) = (w * K, h * K);
    let big = glyph_mask(font, ch, bw, bh, px * K as f32);
    let radius = stroke / 2.0 * K as f32;
    let reach = radius.ceil() as i64;
    // Coverage falls off over the last pixel, which keeps thin outlines distinct.
    let disc: Vec<(i64, i64, f32)> = (-reach..=reach)
        .flat_map(|y| (-reach..=reach).map(move |x| (x, y)))
        .map(|(x, y)| (x, y, (radius + 1.0 - ((x * x + y * y) as f32).sqrt()).clamp(0.0, 1.0)))
        .filter(|d| d.2 > 0.0)
        .collect();
    let mut mask = vec![0.0; w * h];
    for y in 0..bh {
        for x in 0..bw {
            let v = disc.iter().fold(0f32, |best, &(dx, dy, k)| {
                let (sx, sy) = (x as i64 + dx, y as i64 + dy);
                let inside = sx >= 0 && sy >= 0 && (sx as usize) < bw && (sy as usize) < bh;
                if inside { best.max(big[sy as usize * bw + sx as usize] * k) } else { best }
            });
            mask[y / K * w + x / K] += v / (K * K) as f32;
        }
    }
    mask
}

/// Block and Braille characters are drawn as shapes, so they tile exactly in any font.
/// `src/ui/preview.ts` draws the same shapes.
fn geometric_mask(ch: char, w: usize, h: usize) -> Option<Vec<f32>> {
    let code = ch as u32;
    let fill = |f: &dyn Fn(f32, f32) -> f32| {
        Some((0..w * h).map(|i| f((i % w) as f32 + 0.5, (i / w) as f32 + 0.5)).collect())
    };
    let (fw, fh) = (w as f32, h as f32);
    match ch {
        '█' => fill(&|_, _| 1.0),
        '▀' => fill(&|_, y| (y < fh / 2.0) as u8 as f32),
        '▄' => fill(&|_, y| (y >= fh / 2.0) as u8 as f32),
        '▌' => fill(&|x, _| (x < fw / 2.0) as u8 as f32),
        '▐' => fill(&|x, _| (x >= fw / 2.0) as u8 as f32),
        '░' => fill(&|_, _| 0.25),
        '▒' => fill(&|_, _| 0.5),
        '▓' => fill(&|_, _| 0.75),
        _ if (0x2800..=0x28FF).contains(&code) => {
            let radius = (fw / 4.0).min(fh / 8.0) * 0.75;
            fill(&|x, y| {
                let col = (x >= fw / 2.0) as usize;
                let row = ((y / fh * 4.0) as usize).min(3);
                if code & crate::styles::blocks::BRAILLE_BITS[row][col] == 0 {
                    return 0.0;
                }
                let dx = x - fw * (0.25 + 0.5 * col as f32);
                let dy = y - fh * (0.125 + 0.25 * row as f32);
                (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0)
            })
        }
        _ => None,
    }
}

/// Whole-pixel size of one character cell.
pub fn cell_size(font: &Font, layout: &Layout, scale: f32) -> (usize, usize) {
    let px = layout.font_size * scale;
    let w = (crate::fonts::advance(font) * px + layout.letter_spacing * scale).round() as usize;
    let h = (px * layout.line_height).round() as usize;
    (w.max(1), h.max(1))
}

pub fn render(grid: &Grid, font: &Font, layout: &Layout, scale: f32) -> Result<RgbaImage, String> {
    let px = layout.font_size * scale;
    let (cw, ch) = cell_size(font, layout, scale);
    let (width, height) = (cw * grid.cols, ch * grid.rows);
    if width * height > 120_000_000 {
        return Err(format!("{width}×{height} is too large. Lower the scale, font size or columns."));
    }
    let [r, g, b] = grid.bg;
    let mut img = RgbaImage::from_pixel(width as u32, height as u32, Rgba([r, g, b, 255]));
    let mut masks: HashMap<(char, u8), Vec<f32>> = HashMap::new();
    // Then every letter is drawn the same way, so thin and bold ones share a baseline.
    let bold = grid.has_bold();
    for (i, cell) in grid.cells.iter().enumerate() {
        let (x0, y0) = ((i % grid.cols) * cw, (i / grid.cols) * ch);
        let bg = cell.bg.unwrap_or(grid.bg);
        let mask = masks.entry((cell.ch, cell.bold)).or_insert_with(|| {
            if bold {
                bold_mask(font, cell.ch, cw, ch, px, cell.bold as f32 / 1000.0 * px)
            } else {
                glyph_mask(font, cell.ch, cw, ch, px)
            }
        });
        for y in 0..ch {
            for x in 0..cw {
                let a = mask[y * cw + x];
                if a == 0.0 && cell.bg.is_none() {
                    continue;
                }
                let c: [u8; 3] = std::array::from_fn(|k| (bg[k] as f32 + (cell.fg[k] as f32 - bg[k] as f32) * a).round() as u8);
                img.put_pixel((x0 + x) as u32, (y0 + y) as u32, Rgba([c[0], c[1], c[2], 255]));
            }
        }
    }
    Ok(img)
}
