//! Interleaves the photo with the ASCII render along lines and curves.
//! The preview overlay and the PNG/GIF export both come from here.

use crate::{grid::Rgb, pattern::Field, settings::Blend};
use image::{imageops, Rgba, RgbaImage};
use rayon::prelude::*;
use std::f32::consts::TAU;

/// Position across the bands: the integer part counts bands, the fraction is the place within one.
fn phase_at(b: &Blend, w: f32, h: f32, x: f32, y: f32) -> f32 {
    let unit = w.min(h);
    let period = (b.size.max(0.01) * unit).max(2.0);
    let (dx, dy) = (x - b.center_x * w, y - b.center_y * h);
    let (sin, cos) = b.angle.to_radians().sin_cos();
    let (u, v) = (dx * cos + dy * sin, -dx * sin + dy * cos);
    let turn = v.atan2(u) / TAU;
    let radius = u.hypot(v);
    let arms = b.arms.max(1) as f32;
    b.phase
        + match b.pattern.as_str() {
            "waves" => (u + b.amplitude * period * (TAU * v / (b.wavelength.max(0.02) * unit)).sin()) / period,
            "circles" => radius / period,
            // A whole number of arms keeps the spiral continuous where the angle wraps.
            "spiral" => radius / period - turn * arms,
            "rays" => turn * arms,
            _ => u / period,
        }
}

/// Signed distance in pixels to the nearest band edge; positive inside a photo band.
fn distance(b: &Blend, w: f32, h: f32, x: f32, y: f32) -> f32 {
    let t = phase_at(b, w, h, x, y);
    // Differences are wrapped so the angle's jump from +180° to -180° is not seen as an edge.
    let step = |other: f32| {
        let d = other - t;
        d - d.round()
    };
    let gradient = step(phase_at(b, w, h, x + 0.5, y)).hypot(step(phase_at(b, w, h, x, y + 0.5))) * 2.0;
    let f = t.rem_euclid(1.0);
    let ratio = b.ratio.clamp(0.0, 1.0);
    let d = if f < ratio { f.min(ratio - f) } else { -(f - ratio).min(1.0 - f) };
    d / gradient.max(1e-6)
}

/// A transparent layer of `width` × `height` holding the photo bands and dividing lines.
pub fn overlay(photo: &RgbaImage, width: u32, height: u32, bg: Rgb, line: Rgb, b: &Blend) -> RgbaImage {
    let photo = imageops::resize(photo, width, height, imageops::FilterType::Triangle);
    let (w, h) = (width as f32, height as f32);
    let unit = w.min(h);
    let field = (b.pattern == "custom").then(|| Field::new(b, width, height));
    let band = if field.is_some() { 0.14 } else { b.size };
    let soft = (b.softness * band * unit).max(1.0);
    let line_width = b.line_width / 1000.0 * unit;
    // A drawn pattern has no band share: its shapes say where the photo goes.
    let ratio = if field.is_some() { 0.5 } else { b.ratio.clamp(0.0, 1.0) };
    let mut out = RgbaImage::new(width, height);
    out.par_chunks_mut(width as usize * 4).enumerate().for_each(|(y, row)| {
        for (x, pixel) in row.chunks_mut(4).enumerate() {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = field.as_ref().map_or_else(|| distance(b, w, h, px, py), |f| f.at(px, py));
            let (coverage, stroke) = if ratio <= 0.0 || ratio >= 1.0 {
                (ratio, 0.0)
            } else {
                let inside = (if b.swap { -d } else { d } / soft + 0.5).clamp(0.0, 1.0);
                let stroke = if line_width > 0.0 { (line_width / 2.0 - d.abs() + 0.5).clamp(0.0, 1.0) } else { 0.0 };
                (inside, stroke)
            };
            let source = photo.get_pixel(x as u32, y as u32).0;
            let opacity = source[3] as f32 / 255.0;
            let under = coverage * (1.0 - stroke);
            let alpha = stroke + under;
            for k in 0..3 {
                // Transparent parts of the photo show the background colour.
                let c = bg[k] as f32 + (source[k] as f32 - bg[k] as f32) * opacity;
                pixel[k] = ((line[k] as f32 * stroke + c * under) / alpha.max(1e-6)).round() as u8;
            }
            pixel[3] = (alpha * 255.0).round() as u8;
        }
    });
    out
}

/// Lays an overlay of the same size onto the rendered art.
pub fn composite(art: &mut RgbaImage, layer: &RgbaImage) {
    for (a, l) in art.pixels_mut().zip(layer.pixels()) {
        let alpha = l.0[3] as f32 / 255.0;
        let mixed: [u8; 3] = std::array::from_fn(|k| (a.0[k] as f32 + (l.0[k] as f32 - a.0[k] as f32) * alpha).round() as u8);
        *a = Rgba([mixed[0], mixed[1], mixed[2], 255]);
    }
}
