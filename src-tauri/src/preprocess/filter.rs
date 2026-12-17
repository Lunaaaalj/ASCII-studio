use crate::settings::Filter;
use image::{imageops, RgbaImage};
use rayon::prelude::*;

pub fn apply(img: &RgbaImage, f: &Filter) -> RgbaImage {
    let mut out = img.clone();
    if f.denoise > 0 {
        out = median(&out, f.denoise.min(3) as i64);
    }
    if f.blur > 0.0 {
        out = imageops::fast_blur(&out, f.blur);
    }
    if f.sharpen_amount > 0.0 {
        unsharp(&mut out, f.sharpen_amount, f.sharpen_radius.max(0.5));
    }
    out
}

fn median(img: &RgbaImage, radius: i64) -> RgbaImage {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let src = img.as_raw();
    let mut data = src.clone();
    data.par_chunks_mut(w as usize * 4).enumerate().for_each(|(y, row)| {
        let mut window = Vec::with_capacity(((2 * radius + 1) * (2 * radius + 1)) as usize);
        for x in 0..w {
            for c in 0..3 {
                window.clear();
                for dy in -radius..=radius {
                    let sy = (y as i64 + dy).clamp(0, h - 1);
                    for dx in -radius..=radius {
                        let sx = (x + dx).clamp(0, w - 1);
                        window.push(src[((sy * w + sx) * 4) as usize + c]);
                    }
                }
                let mid = window.len() / 2;
                row[x as usize * 4 + c] = *window.select_nth_unstable(mid).1;
            }
        }
    });
    RgbaImage::from_raw(w as u32, h as u32, data).expect("same size as input")
}

fn unsharp(img: &mut RgbaImage, amount: f32, radius: f32) {
    let soft = imageops::fast_blur(img, radius);
    for (p, s) in img.pixels_mut().zip(soft.pixels()) {
        for c in 0..3 {
            let v = p.0[c] as f32 + (p.0[c] as f32 - s.0[c] as f32) * amount;
            p.0[c] = v.clamp(0.0, 255.0).round() as u8;
        }
    }
}
