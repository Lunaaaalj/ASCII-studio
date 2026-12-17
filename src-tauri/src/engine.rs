//! Application state and the operations behind each command. Free of Tauri types, so it is testable.

use crate::{
    blend,
    color::parse_hex,
    export,
    fonts::Fonts,
    grid::Grid,
    pipeline::{Frame, Pipeline},
    preprocess, raster,
    settings::Settings,
    sources::{self, Loaded},
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::{codecs::gif::{GifEncoder, Repeat}, imageops, Delay, DynamicImage, ImageFormat, RgbaImage};
use serde::Serialize;
use std::{fs::File, io::{BufWriter, Cursor}, path::Path, sync::Arc};

fn data_url(img: &DynamicImage) -> Result<String, String> {
    let mut png = Cursor::new(Vec::new());
    img.write_to(&mut png, ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(format!("data:image/png;base64,{}", STANDARD.encode(png.into_inner())))
}

/// Accepts any plain-text file whatever its extension, and refuses binary data.
fn decode_text(bytes: &[u8]) -> Result<String, String> {
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.chunks_exact(2).map(|b| unit([b[0], b[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    let text = match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    };
    let unreadable = text.chars().filter(|&c| c == char::REPLACEMENT_CHARACTER).count();
    if text.contains('\0') || unreadable > text.chars().count() / 10 {
        return Err("That is not a plain text file".into());
    }
    Ok(text)
}

#[derive(Default)]
pub struct Engine {
    frames: Vec<Frame>,
    delays_ms: Vec<u32>,
    next_id: u64,
    text: String,
    pub pipeline: Pipeline,
    pub fonts: Fonts,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInfo {
    width: u32,
    height: u32,
    delays_ms: Vec<u32>,
    truncated: bool,
}

#[derive(Serialize)]
pub struct TextInfo {
    words: usize,
    preview: String,
}

impl Engine {
    fn frame(&mut self, image: RgbaImage) -> Frame {
        self.next_id += 1;
        Frame { id: self.next_id, image: Arc::new(image) }
    }

    pub fn set_frames(&mut self, loaded: Loaded) -> ImageInfo {
        let (width, height) = loaded.frames[0].dimensions();
        self.delays_ms = loaded.delays_ms;
        self.frames = loaded.frames.into_iter().map(|i| self.frame(i)).collect();
        ImageInfo { width, height, delays_ms: self.delays_ms.clone(), truncated: loaded.truncated }
    }

    pub fn open_image(&mut self, path: &Path) -> Result<ImageInfo, String> {
        Ok(self.set_frames(sources::load(path)?))
    }

    pub fn load_text(&mut self, path: &Path) -> Result<TextInfo, String> {
        let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
        if meta.len() > 2_000_000 {
            return Err("Text file is larger than 2 MB".into());
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        Ok(self.set_text(decode_text(&bytes)?))
    }

    pub fn set_text(&mut self, text: String) -> TextInfo {
        // Control characters (terminal escapes, byte-order marks) would corrupt the art.
        self.text = text.chars().filter(|&c| c.is_whitespace() || !(c.is_control() || c == '\u{feff}')).collect();
        let words = self.text.split_whitespace();
        TextInfo { words: words.clone().count(), preview: words.take(12).collect::<Vec<_>>().join(" ") }
    }

    fn source(&self, index: usize) -> Result<&Frame, String> {
        self.frames.get(index.min(self.frames.len().saturating_sub(1))).ok_or_else(|| "Open an image first".into())
    }

    pub fn render(&mut self, s: &Settings, index: usize) -> Result<Grid, String> {
        let frame = self.source(index)?.clone();
        Ok(self.pipeline.render(&frame, s, &self.text, &mut self.fonts))
    }

    pub fn render_all(&mut self, s: &Settings) -> Result<Vec<Grid>, String> {
        (0..self.frames.len().max(1)).map(|i| self.render(s, i)).collect()
    }

    pub fn webcam(&mut self, body: &[u8]) -> Result<Grid, String> {
        let (settings, image) = sources::parse_webcam(body)?;
        // The frame stays loaded, which is what "freeze" edits.
        let frame = self.frame(image);
        self.frames = vec![frame];
        self.delays_ms = vec![0];
        self.render(&settings, 0)
    }

    /// PNG data URL of the source after geometry, with or without the crop applied.
    pub fn source_preview(&self, s: &Settings, cropped: bool, index: usize) -> Result<String, String> {
        let frame = self.source(index)?;
        let img = if cropped {
            preprocess::geometry::apply(&frame.image, &s.geometry)
        } else {
            preprocess::geometry::orient(&frame.image, &s.geometry)
        };
        let mut img = DynamicImage::ImageRgba8(img);
        if img.width().max(img.height()) > 1200 {
            img = img.resize(1200, 1200, imageops::FilterType::Triangle);
        }
        data_url(&img)
    }

    fn blend_layer(&self, s: &Settings, index: usize, width: u32, height: u32) -> Result<RgbaImage, String> {
        let photo = preprocess::geometry::apply(&self.source(index)?.image, &s.geometry);
        Ok(blend::overlay(&photo, width, height, parse_hex(&s.color.bg), parse_hex(&s.blend.line_color), &s.blend))
    }

    /// The art as an image, with the photo bands on top when blending is on.
    fn picture(&mut self, grid: &Grid, s: &Settings, index: usize, scale: f32) -> Result<RgbaImage, String> {
        let font = self.fonts.load(&s.layout.font_family, &s.layout.font_style);
        let mut image = raster::render(grid, &font, &s.layout, scale)?;
        if s.blend.pattern != "off" {
            let layer = self.blend_layer(s, index, image.width(), image.height())?;
            blend::composite(&mut image, &layer);
        }
        Ok(image)
    }

    /// PNG data URL of just the photo bands, shaped like the art, for the live preview.
    pub fn blend_overlay(&mut self, s: &Settings, index: usize) -> Result<String, String> {
        let grid = self.render(s, index)?;
        let font = self.fonts.load(&s.layout.font_family, &s.layout.font_style);
        let (cw, ch) = raster::cell_size(&font, &s.layout, 1.0);
        let (w, h) = ((cw * grid.cols) as f32, (ch * grid.rows) as f32);
        let k = 1400.0 / w.max(h);
        let layer = self.blend_layer(s, index, (w * k).round().max(1.0) as u32, (h * k).round().max(1.0) as u32)?;
        data_url(&DynamicImage::ImageRgba8(layer))
    }

    pub fn sort_charset(&mut self, chars: &str, family: &str, style: &str) -> String {
        let font = self.fonts.load(family, style);
        let advance = crate::fonts::advance(&font);
        let px = 32.0 / advance;
        let h = (px * 1.2) as usize;
        let mut weighed: Vec<(f32, char)> = chars
            .chars()
            .filter(|c| !c.is_control())
            .map(|c| (raster::glyph_mask(&font, c, 32, h, px).iter().sum(), c))
            .collect();
        weighed.sort_by(|a, b| a.0.total_cmp(&b.0));
        weighed.into_iter().map(|(_, c)| c).collect()
    }

    /// `fps` 0 keeps the GIF's own frame delays.
    pub fn export(&mut self, format: &str, path: &Path, s: &Settings, index: usize, scale: f32, fps: f32) -> Result<(), String> {
        let scale = scale.clamp(0.25, 4.0);
        let io = |e: std::io::Error| e.to_string();
        if format == "gif" {
            let grids = self.render_all(s)?;
            let file = BufWriter::new(File::create(path).map_err(io)?);
            let mut encoder = GifEncoder::new_with_speed(file, 10);
            encoder.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
            for (i, grid) in grids.iter().enumerate() {
                let ms = if fps > 0.0 { (1000.0 / fps) as u32 } else { self.delays_ms.get(i).copied().unwrap_or(100).max(20) };
                let image = self.picture(grid, s, i, scale)?;
                encoder
                    .encode_frame(image::Frame::from_parts(image, 0, 0, Delay::from_numer_denom_ms(ms, 1)))
                    .map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        let grid = self.render(s, index)?;
        match format {
            "txt" => std::fs::write(path, export::to_txt(&grid)).map_err(io),
            "html" => std::fs::write(path, export::to_html(&grid, &s.layout)).map_err(io),
            "ansi" => std::fs::write(path, export::to_ansi(&grid, s.color.quantize)).map_err(io),
            "png" => self
                .picture(&grid, s, index, scale)?
                .save_with_format(path, ImageFormat::Png)
                .map_err(|e| e.to_string()),
            other => Err(format!("Unknown export format {other}")),
        }
    }
}
