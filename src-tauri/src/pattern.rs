//! User-drawn blend patterns, turned into a signed distance field (positive shows the photo).
//! Points are fractions of the picture, so a pattern survives changes of size and columns.

use crate::settings::{Blend, Shape};
use rayon::prelude::*;

/// The field is computed at this size and interpolated up: distances scale smoothly.
const FIELD_SIDE: f32 = 500.0;
const MAX_SEGMENTS: usize = 4000;
const CURVE_STEPS: usize = 8;

type P = [f64; 2];

struct Path {
    kind: Kind,
    points: Vec<P>,
    half_width: f64,
}

#[derive(PartialEq, Clone, Copy)]
enum Kind {
    Brush,
    Divider,
    Area,
}

/// Uniform Catmull–Rom through the points, as drawn by `src/ui/pattern.ts`.
fn smoothed(p: &[P], closed: bool) -> Vec<P> {
    let n = p.len();
    if n < 3 {
        return p.to_vec();
    }
    let at = |i: isize| {
        if closed {
            p[i.rem_euclid(n as isize) as usize]
        } else {
            p[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let mut out = Vec::new();
    for i in 0..if closed { n } else { n - 1 } {
        let [a, b, c, d] = [-1, 0, 1, 2].map(|o| at(i as isize + o));
        for s in 0..CURVE_STEPS {
            let t = s as f64 / CURVE_STEPS as f64;
            out.push(std::array::from_fn(|k| {
                0.5 * (2.0 * b[k]
                    + (c[k] - a[k]) * t
                    + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * t * t
                    + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * t * t * t)
            }));
        }
    }
    if !closed {
        out.push(p[n - 1]);
    }
    out
}

/// One drawn shape with its copies and mirror images, in pixels of a `w` × `h` picture.
fn expand(s: &Shape, w: f64, h: f64, out: &mut Vec<Path>) {
    let kind = match s.kind.as_str() {
        "divider" => Kind::Divider,
        "area" => Kind::Area,
        _ => Kind::Brush,
    };
    if s.points.len() < if kind == Kind::Area { 3 } else { 2 } {
        return;
    }
    let unit = w.min(h);
    let points: Vec<P> = s.points.iter().map(|q| [q[0] as f64 * w, q[1] as f64 * h]).collect();
    let mut line = if s.smooth { smoothed(&points, kind == Kind::Area) } else { points.clone() };
    if kind == Kind::Area {
        line.push(line[0]);
    }
    if kind == Kind::Divider {
        // Run both ends far off the picture so the line separates two sides.
        let far = (w + h) * 1000.0;
        let extend = |from: P, to: P| {
            let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
            let length = dx.hypot(dy).max(1e-9);
            [to[0] + dx / length * far, to[1] + dy / length * far]
        };
        let n = line.len();
        let (start, end) = (extend(line[1], line[0]), extend(line[n - 2], line[n - 1]));
        line.insert(0, start);
        line.push(end);
    }

    let count = points.len() as f64;
    let center = points.iter().fold([0.0, 0.0], |c, q| [c[0] + q[0] / count, c[1] + q[1] / count]);
    let (sin_dir, cos_dir) = (s.direction as f64).to_radians().sin_cos();
    for i in 0..s.copies.clamp(1, 40) {
        let (sin, cos) = (s.rotate as f64 * i as f64).to_radians().sin_cos();
        let shift = s.spacing as f64 * unit * i as f64;
        let copy: Vec<P> = line
            .iter()
            .map(|q| {
                let (x, y) = (q[0] - center[0], q[1] - center[1]);
                [center[0] + x * cos - y * sin + shift * cos_dir, center[1] + x * sin + y * cos + shift * sin_dir]
            })
            .collect();
        for flip_x in [false, true] {
            for flip_y in [false, true] {
                if (flip_x && !s.mirror_x) || (flip_y && !s.mirror_y) {
                    continue;
                }
                let points = copy
                    .iter()
                    .map(|q| [if flip_x { w - q[0] } else { q[0] }, if flip_y { h - q[1] } else { q[1] }])
                    .collect();
                out.push(Path { kind, points, half_width: s.width as f64 / 2000.0 * unit });
            }
        }
    }
}

fn segment_distance(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

fn crosses(p: P, q: P, a: P, b: P) -> bool {
    let side = |o: P, u: P, v: P| (u[0] - o[0]) * (v[1] - o[1]) - (u[1] - o[1]) * (v[0] - o[0]);
    (side(p, q, a) > 0.0) != (side(p, q, b) > 0.0) && (side(a, b, p) > 0.0) != (side(a, b, q) > 0.0)
}

/// Dividers alternate sides; brush lines and areas are added on top.
fn signed_distance(p: P, reference: P, paths: &[Path]) -> f64 {
    let mut filled = f64::NEG_INFINITY;
    let mut nearest_divider = f64::INFINITY;
    let mut odd = false;
    for path in paths {
        let mut distance = f64::INFINITY;
        let mut inside = false;
        for pair in path.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            distance = distance.min(segment_distance(p, a, b));
            match path.kind {
                Kind::Divider => odd ^= crosses(reference, p, a, b),
                // Even–odd rule with a ray towards +x.
                Kind::Area => {
                    if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                        inside = !inside;
                    }
                }
                Kind::Brush => {}
            }
        }
        match path.kind {
            Kind::Brush => filled = filled.max(path.half_width - distance),
            Kind::Area => filled = filled.max(if inside { distance } else { -distance }),
            Kind::Divider => nearest_divider = nearest_divider.min(distance),
        }
    }
    if nearest_divider.is_finite() {
        filled = filled.max(if odd { nearest_divider } else { -nearest_divider });
    }
    filled.max(-1e6)
}

pub struct Field {
    values: Vec<f32>,
    width: usize,
    height: usize,
    scale: f32,
}

impl Field {
    pub fn new(b: &Blend, width: u32, height: u32) -> Field {
        let scale = (FIELD_SIDE / width.max(height) as f32).min(1.0);
        let fw = ((width as f32 * scale).ceil() as usize).max(2);
        let fh = ((height as f32 * scale).ceil() as usize).max(2);
        let (w, h) = ((width as f32 * scale) as f64, (height as f32 * scale) as f64);
        let mut paths = Vec::new();
        for shape in &b.shapes {
            expand(shape, w, h, &mut paths);
        }
        let mut segments = 0;
        paths.retain(|p| {
            segments += p.points.len();
            segments <= MAX_SEGMENTS
        });
        let reference = [-7.31 * (w + h), -5.17 * (w + h)];
        let values = (0..fw * fh)
            .into_par_iter()
            .map(|i| signed_distance([(i % fw) as f64 + 0.5, (i / fw) as f64 + 0.5], reference, &paths) as f32)
            .collect();
        Field { values, width: fw, height: fh, scale }
    }

    /// Distance in full-size pixels at a full-size position.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        let fx = (x * self.scale - 0.5).clamp(0.0, (self.width - 1) as f32);
        let fy = (y * self.scale - 0.5).clamp(0.0, (self.height - 1) as f32);
        let (x0, y0) = (fx as usize, fy as usize);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let v = |x: usize, y: usize| self.values[y * self.width + x];
        let top = v(x0, y0) + (v(x1, y0) - v(x0, y0)) * tx;
        let bottom = v(x0, y1) + (v(x1, y1) - v(x0, y1)) * tx;
        (top + (bottom - top) * ty) / self.scale
    }
}
