use crate::settings::Tone;

const STEPS: usize = 1024;

/// All tone controls folded into one lookup table.
pub struct Lut(Vec<f32>);

impl Lut {
    /// `auto` is the (low, high) input range found by auto-level.
    pub fn new(t: &Tone, auto: (f32, f32)) -> Lut {
        let curve = curve_points(&t.curve);
        let tangents = monotone_tangents(&curve);
        Lut((0..STEPS)
            .map(|i| {
                let mut v = i as f32 / (STEPS - 1) as f32;
                v = ((v - auto.0) / (auto.1 - auto.0).max(1e-3)).clamp(0.0, 1.0);
                v = ((v - t.black) / (t.white - t.black).max(1e-3)).clamp(0.0, 1.0);
                v = v.powf(1.0 / t.mid.max(0.01));
                v += t.brightness;
                let c = v.clamp(0.0, 1.0);
                v += 0.5 * t.shadows * (1.0 - c) * (1.0 - c) + 0.5 * t.highlights * c * c;
                v *= 2f32.powf(t.exposure);
                v = (v - 0.5) * t.contrast + 0.5;
                v = v.clamp(0.0, 1.0).powf(1.0 / t.gamma.max(0.01));
                eval_curve(&curve, &tangents, v)
            })
            .collect())
    }

    pub fn apply(&self, v: f32) -> f32 {
        self.0[(v.clamp(0.0, 1.0) * (STEPS - 1) as f32).round() as usize]
    }
}

/// 1st and 99th percentile of the visible luma.
pub fn auto_range(luma: &[f32], alpha: &[f32]) -> (f32, f32) {
    let mut hist = [0u32; 256];
    let mut total = 0;
    for (&l, &a) in luma.iter().zip(alpha) {
        if a > 0.0 {
            hist[(l.clamp(0.0, 1.0) * 255.0) as usize] += 1;
            total += 1;
        }
    }
    let at = |target: u32| {
        let mut seen = 0;
        hist.iter().position(|&n| {
            seen += n;
            seen > target
        })
    };
    match (at(total / 100), at(total - total / 100 - 1.min(total))) {
        (Some(lo), Some(hi)) if hi > lo => (lo as f32 / 255.0, hi as f32 / 255.0),
        _ => (0.0, 1.0),
    }
}

fn curve_points(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut p = points.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]));
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-4);
    if p.len() < 2 {
        p = vec![[0.0, 0.0], [1.0, 1.0]];
    }
    p
}

/// Fritsch–Carlson tangents: a smooth curve that never overshoots its points.
/// `src/ui/curve.ts` draws with the same formula.
fn monotone_tangents(p: &[[f32; 2]]) -> Vec<f32> {
    let n = p.len();
    let d: Vec<f32> = p.windows(2).map(|w| (w[1][1] - w[0][1]) / (w[1][0] - w[0][0])).collect();
    let mut m: Vec<f32> = (0..n)
        .map(|i| {
            if i == 0 {
                d[0]
            } else if i == n - 1 {
                d[n - 2]
            } else if d[i - 1] * d[i] <= 0.0 {
                0.0
            } else {
                (d[i - 1] + d[i]) / 2.0
            }
        })
        .collect();
    for i in 0..n - 1 {
        if d[i] == 0.0 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
        } else {
            let (a, b) = (m[i] / d[i], m[i + 1] / d[i]);
            let s = a * a + b * b;
            if s > 9.0 {
                let k = 3.0 / s.sqrt();
                m[i] = k * a * d[i];
                m[i + 1] = k * b * d[i];
            }
        }
    }
    m
}

fn eval_curve(p: &[[f32; 2]], m: &[f32], x: f32) -> f32 {
    let last = p.len() - 1;
    if x <= p[0][0] {
        return p[0][1];
    }
    if x >= p[last][0] {
        return p[last][1];
    }
    let i = p.iter().rposition(|q| q[0] <= x).unwrap_or(0).min(last - 1);
    let h = p[i + 1][0] - p[i][0];
    let t = (x - p[i][0]) / h;
    let (t2, t3) = (t * t, t * t * t);
    let y = (2.0 * t3 - 3.0 * t2 + 1.0) * p[i][1]
        + (t3 - 2.0 * t2 + t) * h * m[i]
        + (-2.0 * t3 + 3.0 * t2) * p[i + 1][1]
        + (t3 - t2) * h * m[i + 1];
    y.clamp(0.0, 1.0)
}
