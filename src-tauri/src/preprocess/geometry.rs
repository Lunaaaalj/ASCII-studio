use crate::settings::{Geometry, Rect};
use image::{imageops, Rgba, RgbaImage};

/// Flip and rotate, without cropping (the crop editor shows this).
pub fn orient(img: &RgbaImage, g: &Geometry) -> RgbaImage {
    let mut out = img.clone();
    if g.flip_h {
        imageops::flip_horizontal_in_place(&mut out);
    }
    if g.flip_v {
        imageops::flip_vertical_in_place(&mut out);
    }
    let angle = g.rotate.rem_euclid(360.0);
    // Quarter turns are lossless; only odd angles need resampling.
    match angle {
        a if a == 0.0 => out,
        a if a == 90.0 => imageops::rotate90(&out),
        a if a == 180.0 => imageops::rotate180(&out),
        a if a == 270.0 => imageops::rotate270(&out),
        a => rotate_free(&out, a),
    }
}

pub fn apply(img: &RgbaImage, g: &Geometry) -> RgbaImage {
    crop(&orient(img, g), g.crop)
}

fn crop(img: &RgbaImage, r: Rect) -> RgbaImage {
    let (w, h) = img.dimensions();
    let x = ((r.x.clamp(0.0, 1.0) * w as f32) as u32).min(w - 1);
    let y = ((r.y.clamp(0.0, 1.0) * h as f32) as u32).min(h - 1);
    let cw = ((r.w * w as f32).round() as u32).clamp(1, w - x);
    let ch = ((r.h * h as f32).round() as u32).clamp(1, h - y);
    imageops::crop_imm(img, x, y, cw, ch).to_image()
}

/// Clockwise rotation onto an expanded, transparent canvas with bilinear sampling.
fn rotate_free(img: &RgbaImage, degrees: f32) -> RgbaImage {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let (sin, cos) = degrees.to_radians().sin_cos();
    let nw = (w * cos.abs() + h * sin.abs()).round().max(1.0);
    let nh = (w * sin.abs() + h * cos.abs()).round().max(1.0);
    RgbaImage::from_fn(nw as u32, nh as u32, |x, y| {
        let dx = x as f32 + 0.5 - nw / 2.0;
        let dy = y as f32 + 0.5 - nh / 2.0;
        let sx = dx * cos + dy * sin + w / 2.0 - 0.5;
        let sy = -dx * sin + dy * cos + h / 2.0 - 0.5;
        bilinear(img, sx, sy)
    })
}

fn bilinear(img: &RgbaImage, x: f32, y: f32) -> Rgba<u8> {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let px = |dx: f32, dy: f32| -> [f32; 4] {
        let (ix, iy) = ((x0 + dx) as i64, (y0 + dy) as i64);
        if ix < 0 || iy < 0 || ix >= img.width() as i64 || iy >= img.height() as i64 {
            [0.0; 4]
        } else {
            img.get_pixel(ix as u32, iy as u32).0.map(f32::from)
        }
    };
    let (a, b, c, d) = (px(0.0, 0.0), px(1.0, 0.0), px(0.0, 1.0), px(1.0, 1.0));
    Rgba(std::array::from_fn(|i| {
        let top = a[i] + (b[i] - a[i]) * fx;
        let bottom = c[i] + (d[i] - c[i]) * fx;
        (top + (bottom - top) * fy).round() as u8
    }))
}
