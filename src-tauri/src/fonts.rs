//! Monospace font discovery and loading. The bundled font is always available.

use fontdue::{Font, FontSettings};
use std::{collections::HashMap, sync::Arc};

pub const BUNDLED: &str = "JetBrains Mono";
const BUNDLED_BYTES: &[u8] = include_bytes!("../fonts/JetBrainsMono-Regular.ttf");

#[derive(Default)]
pub struct Fonts {
    db: Option<fontdb::Database>,
    cache: HashMap<String, Arc<Font>>,
}

impl Fonts {
    fn db(&mut self) -> &fontdb::Database {
        self.db.get_or_insert_with(|| {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            db
        })
    }

    pub fn list(&mut self) -> Vec<String> {
        let mut names: Vec<String> = self
            .db()
            .faces()
            .filter(|f| f.monospaced)
            .filter_map(|f| f.families.first().map(|(n, _)| n.clone()))
            // Names starting with "." are private system fonts.
            .filter(|n| !n.starts_with('.') && n != BUNDLED)
            .collect();
        names.sort();
        names.dedup();
        names.insert(0, BUNDLED.into());
        names
    }

    /// Falls back to the bundled font if the family cannot be loaded.
    pub fn load(&mut self, family: &str) -> Arc<Font> {
        if let Some(f) = self.cache.get(family) {
            return f.clone();
        }
        let system = (family != BUNDLED).then(|| self.load_system(family)).flatten();
        let font = Arc::new(system.unwrap_or_else(bundled));
        self.cache.insert(family.into(), font.clone());
        font
    }

    fn load_system(&mut self, family: &str) -> Option<Font> {
        let db = self.db();
        let id = db.query(&fontdb::Query { families: &[fontdb::Family::Name(family)], ..Default::default() })?;
        db.with_face_data(id, |data, index| {
            Font::from_bytes(data, FontSettings { collection_index: index, ..Default::default() }).ok()
        })?
    }

    /// Raw file for the webview's FontFace. None for collections, which it cannot load.
    pub fn file_bytes(&mut self, family: &str) -> Option<Vec<u8>> {
        if family == BUNDLED {
            return Some(BUNDLED_BYTES.to_vec());
        }
        let db = self.db();
        let id = db.query(&fontdb::Query { families: &[fontdb::Family::Name(family)], ..Default::default() })?;
        db.with_face_data(id, |data, _| (!data.starts_with(b"ttcf")).then(|| data.to_vec()))?
    }
}

pub fn bundled() -> Font {
    Font::from_bytes(BUNDLED_BYTES, FontSettings::default()).expect("bundled font is valid")
}

/// Horizontal advance as a fraction of the font size.
pub fn advance(font: &Font) -> f32 {
    font.metrics('M', 100.0).advance_width / 100.0
}
