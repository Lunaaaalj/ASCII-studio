use crate::settings::Adjust;
use image::RgbaImage;

pub fn apply(img: &RgbaImage, a: &Adjust) -> RgbaImage {
    let mut out = img.clone();
    if a.saturation == 1.0 && a.hue == 0.0 && a.posterize < 2 {
        return out;
    }
    let (sin, cos) = a.hue.to_radians().sin_cos();
    for p in out.pixels_mut() {
        let [r, g, b, _] = p.0.map(|v| v as f32 / 255.0);
        // Work in YIQ: hue is a rotation of (i, q), saturation is its length.
        let y = 0.299 * r + 0.587 * g + 0.114 * b;
        let i = 0.596 * r - 0.274 * g - 0.322 * b;
        let q = 0.211 * r - 0.523 * g + 0.312 * b;
        let (i, q) = ((i * cos - q * sin) * a.saturation, (i * sin + q * cos) * a.saturation);
        let mut rgb = [y + 0.956 * i + 0.621 * q, y - 0.272 * i - 0.647 * q, y - 1.106 * i + 1.703 * q];
        if a.posterize >= 2 {
            let n = (a.posterize - 1) as f32;
            rgb = rgb.map(|v| (v.clamp(0.0, 1.0) * n).round() / n);
        }
        for k in 0..3 {
            p.0[k] = (rgb[k].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    out
}

/// Brightness of a colour (0..1 channels) under the chosen luma source.
pub fn luma(rgb: [f32; 3], source: &str) -> f32 {
    let [r, g, b] = rgb;
    match source {
        "average" => (r + g + b) / 3.0,
        "r" => r,
        "g" => g,
        "b" => b,
        _ => 0.2126 * r + 0.7152 * g + 0.0722 * b,
    }
}
