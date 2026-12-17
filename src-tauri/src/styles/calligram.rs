//! Fills the image's shape with words from a text, in reading order.

use super::{Tile, Toned};
use crate::settings::Calligram;

pub fn render(t: &Toned, c: &Calligram, text: &str) -> Vec<Tile> {
    let base = t.tiles(std::iter::repeat(' ').take(t.cols * t.rows));
    let backdrop = backdrop(t.cols, t.rows, &base, c);
    let mask = mask(t.cols, t.rows, &base, c, backdrop);
    let words: Vec<Vec<char>> = text.split_whitespace().map(|w| w.chars().collect()).collect();
    let chars = if c.continuous { behind(&mask, &words, c) } else { flow(&mask, t.cols, &words, c) };
    base.into_iter()
        .zip(chars)
        .map(|(tile, ch)| {
            let v = strength(&tile, c, backdrop);
            Tile { ch: apply_case(ch, &c.case, tile.ink), fade: c.fade * (1.0 - opacity(v)), bold: outline(v, c.bold), ..tile }
        })
        .collect()
}

/// How strongly a cell belongs to the picture, 0..1. Where a backdrop was found, that is how
/// far the cell stands out from it, so dark and light subjects both work on any background.
fn strength(t: &Tile, c: &Calligram, backdrop: Option<f32>) -> f32 {
    let Some(backdrop) = backdrop.filter(|_| !c.invert) else { return t.ink };
    let room = backdrop.max(1.0 - backdrop) - c.tolerance;
    (((t.luma - backdrop).abs() - c.tolerance) / room.max(0.05)).clamp(0.0, 1.0)
}

/// Slightly above linear near zero, so faint marks stay readable.
fn opacity(v: f32) -> f32 {
    (0.16 * (v * 8.0).min(1.0) + 0.95 * v).min(1.0)
}

/// Outline for a cell, in thousandths of an em. Few steps, so renderers can reuse glyphs.
fn outline(v: f32, max: f32) -> u8 {
    const STEPS: [f32; 8] = [0.0, 0.0, 0.13, 0.27, 0.4, 0.6, 0.8, 1.0];
    (STEPS[((v * 8.0) as usize).min(7)] * max * 1000.0).round().clamp(0.0, 255.0) as u8
}

/// Brightness the shape is compared with. Only "auto" looks for one, and only in opaque pictures.
fn backdrop(cols: usize, rows: usize, tiles: &[Tile], c: &Calligram) -> Option<f32> {
    let opaque = tiles.iter().all(|t| t.alpha >= 0.99);
    (c.source == "auto" && opaque).then(|| border_luma(cols, rows, tiles))
}

fn mask(cols: usize, rows: usize, tiles: &[Tile], c: &Calligram, backdrop: Option<f32>) -> Vec<bool> {
    let by_alpha = c.source == "alpha" || c.source == "auto";
    let mut mask: Vec<bool> = tiles
        .iter()
        .map(|t| {
            if let Some(backdrop) = backdrop {
                ((t.luma - backdrop).abs() > c.tolerance) != c.invert
            } else if by_alpha {
                (t.alpha > c.threshold) != c.invert
            } else {
                t.alpha >= 0.5 && (t.luma < c.threshold) != c.invert
            }
        })
        .collect();
    for _ in 0..c.grow.unsigned_abs() {
        mask = morph(&mask, cols, rows, c.grow > 0);
    }
    if c.outline {
        let mut inner = mask.clone();
        for _ in 0..c.outline_width.max(1) {
            inner = morph(&inner, cols, rows, false);
        }
        mask = mask.iter().zip(inner).map(|(&m, i)| m && !i).collect();
    }
    mask
}

/// Median brightness of the outermost cells: what the picture sits on.
fn border_luma(cols: usize, rows: usize, tiles: &[Tile]) -> f32 {
    let mut edge: Vec<f32> = tiles
        .iter()
        .enumerate()
        .filter(|(i, _)| i % cols == 0 || i % cols == cols - 1 || i / cols == 0 || i / cols == rows - 1)
        .map(|(_, t)| t.luma)
        .collect();
    edge.sort_by(f32::total_cmp);
    edge.get(edge.len() / 2).copied().unwrap_or(0.0)
}

/// One step of 4-neighbour dilation or erosion. Off-grid counts as outside.
fn morph(mask: &[bool], cols: usize, rows: usize, dilate: bool) -> Vec<bool> {
    (0..mask.len())
        .map(|i| {
            let (x, y) = (i % cols, i / cols);
            let near = [
                Some(mask[i]),
                (x > 0).then(|| mask[i - 1]),
                (x + 1 < cols).then(|| mask[i + 1]),
                (y > 0).then(|| mask[i - cols]),
                (y + 1 < rows).then(|| mask[i + cols]),
            ]
            .map(|v| v.unwrap_or(false));
            if dilate {
                near.contains(&true)
            } else {
                !near.contains(&false)
            }
        })
        .collect()
}

/// Horizontal runs of inside cells as (start index, length).
fn runs(mask: &[bool], cols: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (row, line) in mask.chunks(cols).enumerate() {
        let mut x = 0;
        while x < cols {
            let start = x;
            while x < cols && line[x] {
                x += 1;
            }
            if x > start {
                out.push((row * cols + start, x - start));
            }
            x += 1;
        }
    }
    out
}

/// Every cell takes the next letter, seen or not, so the text continues across gaps.
fn behind(mask: &[bool], words: &[Vec<char>], c: &Calligram) -> Vec<char> {
    let sep = c.separator.chars().next().unwrap_or(' ');
    let text: Vec<char> = words.iter().flat_map(|w| w.iter().copied().chain([sep])).collect();
    let letter = |i: usize| if c.repeat && !text.is_empty() { text[i % text.len()] } else { text.get(i).copied().unwrap_or(' ') };
    mask.iter().enumerate().map(|(i, &inside)| if inside { letter(i) } else { ' ' }).collect()
}

fn flow(mask: &[bool], cols: usize, words: &[Vec<char>], c: &Calligram) -> Vec<char> {
    let mut out = vec![' '; mask.len()];
    if words.is_empty() {
        return out;
    }
    let sep = c.separator.chars().next().unwrap_or(' ');
    let runs = runs(mask, cols);
    let longest = runs.iter().map(|r| r.1).max().unwrap_or(0);
    // `word` counts up forever; `offset` is how much of it is already placed.
    let (mut word, mut offset) = (0usize, 0usize);
    let exhausted = |word: usize| !c.repeat && word >= words.len();

    for (start, len) in runs {
        let mut pos = 0;
        while pos < len && !exhausted(word) {
            let current = &words[word % words.len()];
            if c.keep_words {
                let gap = usize::from(pos > 0);
                let rest = &current[offset..];
                let fits = rest.len() + gap <= len - pos;
                // A word longer than every run would otherwise block the text forever.
                let split = !fits && pos == 0 && current.len() > longest;
                if !fits && !split {
                    out[start + pos..start + len].fill(sep);
                    break;
                }
                if gap == 1 {
                    out[start + pos] = sep;
                    pos += 1;
                }
                let n = rest.len().min(len - pos);
                out[start + pos..start + pos + n].copy_from_slice(&rest[..n]);
                pos += n;
                offset += n;
                if offset == current.len() {
                    word += 1;
                    offset = 0;
                }
            } else if offset == current.len() {
                if pos > 0 {
                    out[start + pos] = sep;
                    pos += 1;
                }
                word += 1;
                offset = 0;
            } else {
                out[start + pos] = current[offset];
                pos += 1;
                offset += 1;
            }
        }
    }
    out
}

fn apply_case(ch: char, mode: &str, ink: f32) -> char {
    let upper = match mode {
        "upper" => true,
        "lower" => false,
        "density" => ink > 0.5,
        _ => return ch,
    };
    let mapped = if upper { ch.to_uppercase().next() } else { ch.to_lowercase().next() };
    mapped.unwrap_or(ch)
}
