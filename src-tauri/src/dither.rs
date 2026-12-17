/// Quantise `values` (0..1) to `levels` steps, returning a level index per value.
pub fn quantize(values: &[f32], width: usize, levels: usize, method: &str, strength: f32) -> Vec<usize> {
    let max = levels.saturating_sub(1) as f32;
    let index = |v: f32| (v * max).round().clamp(0.0, max) as usize;
    if levels < 2 {
        return vec![0; values.len()];
    }
    match method {
        "floyd" => diffuse(values, width, max, strength, &[(1, 0, 7.0), (-1, 1, 3.0), (0, 1, 5.0), (1, 1, 1.0)], 16.0),
        "atkinson" => diffuse(
            values,
            width,
            max,
            strength,
            &[(1, 0, 1.0), (2, 0, 1.0), (-1, 1, 1.0), (0, 1, 1.0), (1, 1, 1.0), (0, 2, 1.0)],
            8.0,
        ),
        "bayer4" | "bayer8" => {
            let n = if method == "bayer4" { 4 } else { 8 };
            values
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let t = (bayer(i % width, i / width, n) + 0.5) / (n * n) as f32 - 0.5;
                    index(v + t * strength / max)
                })
                .collect()
        }
        _ => values.iter().map(|&v| index(v)).collect(),
    }
}

fn diffuse(values: &[f32], width: usize, max: f32, strength: f32, kernel: &[(isize, usize, f32)], divisor: f32) -> Vec<usize> {
    let mut buf = values.to_vec();
    let height = values.len() / width.max(1);
    let mut out = vec![0; values.len()];
    for y in 0..height {
        for x in 0..width {
            let i = y * width + x;
            let level = (buf[i] * max).round().clamp(0.0, max);
            out[i] = level as usize;
            let error = (buf[i] - level / max) * strength;
            for &(dx, dy, weight) in kernel {
                let nx = x as isize + dx;
                if nx >= 0 && (nx as usize) < width && y + dy < height {
                    buf[(y + dy) * width + nx as usize] += error * weight / divisor;
                }
            }
        }
    }
    out
}

/// Value of the recursive Bayer matrix of size `n` (a power of two) at (x, y).
fn bayer(x: usize, y: usize, n: usize) -> f32 {
    let (mut v, mut size) = (0, 1);
    let (x, y) = (x % n, y % n);
    let mut bit = n / 2;
    while size < n {
        let (xb, yb) = ((x / size) & 1, (y / size) & 1);
        v += [[0, 2], [3, 1]][yb][xb] * bit * bit;
        size *= 2;
        bit /= 2;
    }
    v as f32
}
