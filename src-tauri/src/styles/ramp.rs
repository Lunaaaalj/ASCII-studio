use super::{Tile, Toned};
use crate::{dither, settings::StyleSettings};

pub fn chars(t: &Toned, s: &StyleSettings) -> Vec<char> {
    let mut set: Vec<char> = s.charset.chars().filter(|c| !c.is_control()).collect();
    if set.is_empty() {
        set = vec![' ', '#'];
    }
    let ink: Vec<f32> = (0..t.cols * t.rows).map(|i| t.cell(i % t.cols, i / t.cols).ink).collect();
    dither::quantize(&ink, t.cols, set.len(), &s.dither, s.dither_strength)
        .into_iter()
        .map(|level| set[level])
        .collect()
}

pub fn render(t: &Toned, s: &StyleSettings) -> Vec<Tile> {
    t.tiles(chars(t, s))
}
