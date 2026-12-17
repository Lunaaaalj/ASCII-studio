use crate::{
    color::palette_index,
    grid::{Cell, Grid, Rgb},
    settings::Layout,
};
use std::fmt::Write;

pub fn to_txt(grid: &Grid) -> String {
    let mut out = String::new();
    for y in 0..grid.rows {
        let line: String = grid.row(y).iter().map(|c| c.ch).collect();
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// Consecutive cells sharing colours and weight, so output stays small.
fn runs(row: &[Cell]) -> impl Iterator<Item = (Cell, String)> + '_ {
    row.chunk_by(|a, b| a.fg == b.fg && a.bg == b.bg && a.bold == b.bold)
        .map(|run| (run[0], run.iter().map(|c| c.ch).collect()))
}

fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn to_html(grid: &Grid, layout: &Layout) -> String {
    let mut body = String::new();
    let weight: u16 = layout.font_style.trim_end_matches('i').parse().unwrap_or(400);
    let slant = if layout.font_style.ends_with('i') { "italic" } else { "normal" };
    for y in 0..grid.rows {
        for (Cell { fg, bg, bold, .. }, text) in runs(grid.row(y)) {
            let bg = bg.map(|c| format!(";background:{}", hex(c))).unwrap_or_default();
            let bold = if bold > 0 { format!(";-webkit-text-stroke:{}em", bold as f32 / 1000.0) } else { String::new() };
            let _ = write!(body, "<span style=\"color:{}{bg}{bold}\">{}</span>", hex(fg), escape(&text));
        }
        body.push('\n');
    }
    format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>ASCII art</title></head>\n\
         <body style=\"margin:0;background:{}\">\n<pre style=\"font-family:'{}',monospace;font-size:{}px;font-weight:{weight};font-style:{slant};\
         line-height:{};letter-spacing:{}px;margin:0;padding:16px\">{body}</pre>\n</body></html>\n",
        hex(grid.bg),
        escape(&layout.font_family.replace('\'', "")),
        layout.font_size,
        layout.line_height,
        layout.letter_spacing,
    )
}

/// `palette` is 16, 256, or 0 for 24-bit colour.
pub fn to_ansi(grid: &Grid, palette: u32) -> String {
    let code = |c: Rgb, background: bool| {
        let base = if background { 48 } else { 38 };
        match palette {
            16 => {
                let i = palette_index(c, 16);
                let start = if i < 8 { 30 } else { 82 };
                format!("\x1b[{}m", start + i + if background { 10 } else { 0 })
            }
            256 => format!("\x1b[{base};5;{}m", palette_index(c, 256)),
            _ => format!("\x1b[{base};2;{};{};{}m", c[0], c[1], c[2]),
        }
    };
    let mut out = String::new();
    for y in 0..grid.rows {
        for (Cell { fg, bg, .. }, text) in runs(grid.row(y)) {
            out.push_str(&code(fg, false));
            if let Some(bg) = bg {
                out.push_str(&code(bg, true));
            }
            out.push_str(&text);
        }
        out.push_str("\x1b[0m\n");
    }
    out
}
