//! The single output of the engine. The preview and every exporter read this.

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;

pub type Rgb = [u8; 3];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub ch: char,
    pub fg: Rgb,
    pub bg: Option<Rgb>,
}

#[derive(Debug, Clone)]
pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Cell>,
    pub bg: Rgb,
}

/// Compact form for IPC: one string of characters plus packed RGB bytes.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GridDto {
    cols: usize,
    rows: usize,
    chars: String,
    fg: String,
    cell_bg: Option<String>,
    bg: Rgb,
}

impl Grid {
    pub fn row(&self, y: usize) -> &[Cell] {
        &self.cells[y * self.cols..(y + 1) * self.cols]
    }

    pub fn to_dto(&self) -> GridDto {
        let fg: Vec<u8> = self.cells.iter().flat_map(|c| c.fg).collect();
        let cell_bg = self.cells.iter().any(|c| c.bg.is_some()).then(|| {
            let bytes: Vec<u8> = self.cells.iter().flat_map(|c| c.bg.unwrap_or(self.bg)).collect();
            STANDARD.encode(bytes)
        });
        GridDto {
            cols: self.cols,
            rows: self.rows,
            chars: self.cells.iter().map(|c| c.ch).collect(),
            fg: STANDARD.encode(fg),
            cell_bg,
            bg: self.bg,
        }
    }
}
