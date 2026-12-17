//! Staged, cached conversion:
//! geometry → colour → filter → sample → style (incl. tone) → colorize.

use crate::{
    color::{is_dark, parse_hex},
    fonts::Fonts,
    grid::Grid,
    preprocess::{self, tone},
    settings::Settings,
    styles::{self, glyph_match::GlyphSet, Tile, Toned},
};
use image::{imageops, Rgba32FImage, RgbaImage};
use serde::Serialize;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

/// A decoded image. `id` must change whenever the pixels do.
#[derive(Clone)]
pub struct Frame {
    pub id: u64,
    pub image: Arc<RgbaImage>,
}

struct Stage<T>(Option<(u64, Arc<T>)>);

impl<T> Default for Stage<T> {
    fn default() -> Self {
        Stage(None)
    }
}

impl<T> Stage<T> {
    fn get(&mut self, key: u64, runs: &mut u32, make: impl FnOnce() -> T) -> Arc<T> {
        match &self.0 {
            Some((k, v)) if *k == key => v.clone(),
            _ => {
                *runs += 1;
                let v = Arc::new(make());
                self.0 = Some((key, v.clone()));
                v
            }
        }
    }
}

struct Sample {
    luma: Vec<f32>,
    rgb: Vec<[f32; 3]>,
    alpha: Vec<f32>,
}

#[derive(Default, Debug)]
pub struct Runs {
    pub geometry: u32,
    pub color: u32,
    pub filter: u32,
    pub sample: u32,
    pub style: u32,
}

#[derive(Default)]
pub struct Pipeline {
    geometry: Stage<RgbaImage>,
    color: Stage<RgbaImage>,
    filter: Stage<RgbaImage>,
    sample: Stage<Sample>,
    style: Stage<Vec<Tile>>,
    glyphs: Stage<GlyphSet>,
    glyph_runs: u32,
    pub runs: Runs,
}

fn key(previous: u64, value: &impl Serialize) -> u64 {
    let mut h = DefaultHasher::new();
    previous.hash(&mut h);
    serde_json::to_string(value).unwrap_or_default().hash(&mut h);
    h.finish()
}

impl Pipeline {
    pub fn render(&mut self, frame: &Frame, s: &Settings, text: &str, fonts: &mut Fonts) -> Grid {
        let geometry_key = key(frame.id, &s.geometry);
        let geometry = self.geometry.get(geometry_key, &mut self.runs.geometry, || {
            preprocess::geometry::apply(&frame.image, &s.geometry)
        });
        let color_key = key(geometry_key, &(s.adjust.saturation, s.adjust.hue, s.adjust.posterize));
        let colored = self
            .color
            .get(color_key, &mut self.runs.color, || preprocess::color::apply(&geometry, &s.adjust));
        let filter_key = key(color_key, &s.filter);
        let filtered = self
            .filter
            .get(filter_key, &mut self.runs.filter, || preprocess::filter::apply(&colored, &s.filter));

        let font = fonts.load(&s.layout.font_family, &s.layout.font_style);
        let aspect = if s.layout.aspect > 0.0 {
            s.layout.aspect
        } else {
            let width = crate::fonts::advance(&font) * s.layout.font_size + s.layout.letter_spacing;
            width / (s.layout.font_size * s.layout.line_height)
        }
        .clamp(0.1, 3.0);
        let cols = s.layout.columns.clamp(8, 400) as usize;
        let rows = (cols as f32 * filtered.height() as f32 / filtered.width() as f32 * aspect)
            .round()
            .clamp(1.0, 500.0) as usize;
        let (sx, sy) = match s.style.mode.as_str() {
            "braille" => (2, 4),
            "halfblock" => (1, 2),
            "edges" => (3, 6),
            "match" => (8, (8.0 / aspect).round().clamp(8.0, 24.0) as usize),
            _ => (1, 1),
        };
        let sample_key = key(filter_key, &(cols * sx, rows * sy, &s.adjust.luma));
        let sample = self.sample.get(sample_key, &mut self.runs.sample, || {
            resample(&filtered, cols * sx, rows * sy, &s.adjust.luma)
        });

        let dark_bg = is_dark(parse_hex(&s.color.bg));
        // Only the settings the active style reads, so unrelated edits stay cheap.
        let calligram = (s.style.mode == "calligram").then_some((&s.calligram, text));
        let style_key = key(sample_key, &(&s.tone, &s.style, calligram, dark_bg, &s.layout.font_family, &s.layout.font_style));
        let glyphs = (s.style.mode == "match").then(|| {
            let chars = styles::glyph_match::charset(&s.style);
            let glyph_key = key(0, &(&s.layout.font_family, &s.layout.font_style, &chars, sx, sy));
            self.glyphs
                .get(glyph_key, &mut self.glyph_runs, || styles::glyph_match::build(&font, &chars, sx, sy))
        });
        let tiles = self.style.get(style_key, &mut self.runs.style, || {
            let t = toned(&sample, s, cols, rows, sx, sy, dark_bg);
            match s.style.mode.as_str() {
                "braille" => styles::blocks::braille(&t, &s.style),
                "halfblock" => styles::blocks::half(&t),
                "edges" => styles::edges::render(&t, &s.style),
                "match" => styles::glyph_match::render(&t, glyphs.as_deref().expect("built above"), s.style.match_structure),
                "calligram" => styles::calligram::render(&t, &s.calligram, text),
                _ => styles::ramp::render(&t, &s.style),
            }
        });
        crate::color::colorize(&tiles, cols, &s.color)
    }
}

/// Alpha-weighted resize, so transparent pixels do not bleed their colour.
fn resample(img: &RgbaImage, w: usize, h: usize, luma_source: &str) -> Sample {
    let premultiplied = Rgba32FImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0.map(|v| v as f32 / 255.0);
        image::Rgba([r * a, g * a, b * a, a])
    });
    let small = imageops::resize(&premultiplied, w as u32, h as u32, imageops::FilterType::Triangle);
    let mut out = Sample { luma: Vec::with_capacity(w * h), rgb: Vec::with_capacity(w * h), alpha: Vec::with_capacity(w * h) };
    for p in small.pixels() {
        let a = p.0[3].clamp(0.0, 1.0);
        let rgb: [f32; 3] = std::array::from_fn(|k| if a > 0.0 { (p.0[k] / a).clamp(0.0, 1.0) } else { 0.0 });
        out.luma.push(preprocess::color::luma(rgb, luma_source));
        out.rgb.push(rgb);
        out.alpha.push(a);
    }
    out
}

fn toned(sample: &Sample, s: &Settings, cols: usize, rows: usize, sx: usize, sy: usize, dark_bg: bool) -> Toned {
    let auto = if s.tone.auto_level { tone::auto_range(&sample.luma, &sample.alpha) } else { (0.0, 1.0) };
    let lut = tone::Lut::new(&s.tone, auto);
    let luma: Vec<f32> = sample
        .luma
        .iter()
        .map(|&v| if s.tone.invert { 1.0 - lut.apply(v) } else { lut.apply(v) })
        .collect();
    let ink = luma
        .iter()
        .zip(&sample.alpha)
        .map(|(&l, &a)| a * if dark_bg { l } else { 1.0 - l })
        .collect();
    let rgb = sample.rgb.iter().map(|c| c.map(|v| lut.apply(v))).collect();
    Toned { cols, rows, sx, sy, ink, luma, rgb, alpha: sample.alpha.clone() }
}
