use super::{ramp, Tile, Toned};
use crate::settings::StyleSettings;

/// Needs a 3×6 sample per cell so line position and direction are resolved.
pub fn render(t: &Toned, s: &StyleSettings) -> Vec<Tile> {
    let (w, h) = (t.width(), t.rows * t.sy);
    let img = blur(&t.ink, w, h, s.edge_blur);
    let at = |x: i64, y: i64| img[y.clamp(0, h as i64 - 1) as usize * w + x.clamp(0, w as i64 - 1) as usize];
    let fill = (!s.edges_only).then(|| ramp::chars(t, s));

    let chars = (0..t.cols * t.rows).map(|i| {
        let (cx, cy) = (i % t.cols, i / t.cols);
        let mut bins = [0.0f32; 4];
        let mut strongest = 0.0f32;
        let (mut y_sum, mut y_weight) = (0.0, 0.0);
        for dy in 0..t.sy {
            for dx in 0..t.sx {
                let (x, y) = ((cx * t.sx + dx) as i64, (cy * t.sy + dy) as i64);
                let gx = (at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1)
                    - at(x - 1, y - 1) - 2.0 * at(x - 1, y) - at(x - 1, y + 1)) / 4.0;
                let gy = (at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1)
                    - at(x - 1, y - 1) - 2.0 * at(x, y - 1) - at(x + 1, y - 1)) / 4.0;
                let magnitude = (gx * gx + gy * gy).sqrt();
                strongest = strongest.max(magnitude);
                // Gradient angle folded to 0..180, then split into four 45° sectors.
                let angle = gy.atan2(gx).to_degrees().rem_euclid(180.0);
                let sector = ((angle + 22.5) / 45.0) as usize % 4;
                bins[sector] += magnitude;
                if sector == 2 {
                    y_sum += magnitude * (dy as f32 + 0.5) / t.sy as f32;
                    y_weight += magnitude;
                }
            }
        }
        if strongest < s.edge_threshold.max(0.01) {
            return fill.as_ref().map_or(' ', |f| f[i]);
        }
        let best = (0..4).max_by(|&a, &b| bins[a].total_cmp(&bins[b])).unwrap_or(0);
        match best {
            0 => '|',
            // The line runs across the gradient: a down-right gradient means "/".
            1 => '/',
            2 if y_sum / y_weight.max(1e-6) > 0.66 => '_',
            2 => '-',
            _ => '\\',
        }
    });
    t.tiles(chars.collect::<Vec<_>>())
}

fn blur(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma <= 0.0 {
        return src.to_vec();
    }
    let r = (sigma * 2.5).ceil() as i64;
    let kernel: Vec<f32> = (-r..=r).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp()).collect();
    let total: f32 = kernel.iter().sum();
    let pass = |input: &[f32], horizontal: bool| -> Vec<f32> {
        (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as i64, (i / w) as i64);
                kernel
                    .iter()
                    .zip(-r..=r)
                    .map(|(k, o)| {
                        let sx = if horizontal { (x + o).clamp(0, w as i64 - 1) } else { x };
                        let sy = if horizontal { y } else { (y + o).clamp(0, h as i64 - 1) };
                        k * input[sy as usize * w + sx as usize]
                    })
                    .sum::<f32>()
                    / total
            })
            .collect()
    };
    pass(&pass(src, true), false)
}
