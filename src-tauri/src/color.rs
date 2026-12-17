//! Turns style tiles into coloured cells.

use crate::{
    grid::{Cell, Grid, Rgb},
    settings::ColorSettings,
    styles::Tile,
};

pub fn parse_hex(s: &str) -> Rgb {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

pub fn is_dark(c: Rgb) -> bool {
    crate::preprocess::color::luma(c.map(|v| v as f32 / 255.0), "perceptual") < 0.5
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t.clamp(0.0, 1.0)).round() as u8)
}

fn gradient(stops: &[Rgb], t: f32) -> Rgb {
    match stops.len() {
        0 => [255; 3],
        1 => stops[0],
        n => {
            let x = t.clamp(0.0, 1.0) * (n - 1) as f32;
            let i = (x as usize).min(n - 2);
            mix(stops[i], stops[i + 1], x - i as f32)
        }
    }
}

const ANSI16: [Rgb; 16] = [
    [0, 0, 0], [205, 0, 0], [0, 205, 0], [205, 205, 0], [0, 0, 238], [205, 0, 205], [0, 205, 205], [229, 229, 229],
    [127, 127, 127], [255, 0, 0], [0, 255, 0], [255, 255, 0], [92, 92, 255], [255, 0, 255], [0, 255, 255], [255, 255, 255],
];

fn xterm(index: usize) -> Rgb {
    match index {
        0..=15 => ANSI16[index],
        16..=231 => {
            let n = index - 16;
            [n / 36, n / 6 % 6, n % 6].map(|v| if v == 0 { 0 } else { 55 + 40 * v as u8 })
        }
        _ => [8 + 10 * (index - 232) as u8; 3],
    }
}

/// Nearest palette entry for a 16 or 256 colour terminal.
pub fn palette_index(c: Rgb, size: u32) -> usize {
    let range = if size == 16 { 0..16 } else { 16..256 };
    range
        .min_by_key(|&i| {
            let p = xterm(i);
            (0..3).map(|k| (p[k] as i32 - c[k] as i32).pow(2)).sum::<i32>()
        })
        .unwrap_or(0)
}

pub fn colorize(tiles: &[Tile], cols: usize, s: &ColorSettings) -> Grid {
    let bg = parse_hex(&s.bg);
    let fg = parse_hex(&s.fg);
    let stops: Vec<Rgb> = s.stops.iter().map(|h| parse_hex(h)).collect();
    let quantize = |c: Rgb| match s.quantize {
        16 | 256 => xterm(palette_index(c, s.quantize)),
        _ => c,
    };
    // `block` cells are solid areas, so tone has to live in the colour itself.
    let color = |t: &Tile, block: bool| -> Rgb {
        let c = match s.mode.as_str() {
            "source" => {
                let grey = crate::preprocess::color::luma(t.rgb, "perceptual");
                t.rgb.map(|v| ((grey + (v - grey) * s.sat_boost).clamp(0.0, 1.0) * 255.0).round() as u8)
            }
            "gradient" => gradient(&stops, t.luma),
            _ if block => {
                let lit = if is_dark(bg) { t.luma } else { 1.0 - t.luma };
                mix(bg, fg, lit)
            }
            _ => fg,
        };
        quantize(if block { mix(bg, c, t.alpha) } else { mix(c, bg, t.fade) })
    };
    let faint = |c: Rgb| (0..3).all(|k| c[k].abs_diff(bg[k]) < s.hide_faint);
    let cells = tiles
        .iter()
        .map(|t| {
            let cell = match &t.lower {
                Some(lower) => Cell { ch: t.ch, fg: color(t, true), bg: Some(color(lower, true)), bold: 0 },
                None => Cell { ch: t.ch, fg: color(t, false), bg: None, bold: t.bold },
            };
            // Removed, not just recoloured, so text and ANSI exports are clean too.
            if faint(cell.fg) && cell.bg.map_or(true, faint) {
                Cell { ch: ' ', fg: cell.fg, bg: None, bold: 0 }
            } else {
                cell
            }
        })
        .collect();
    Grid { cols, rows: tiles.len() / cols.max(1), cells, bg }
}
