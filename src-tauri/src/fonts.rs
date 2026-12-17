//! Monospace font discovery and loading. The bundled font is always available.

use fontdue::{Font, FontSettings};
use serde::Serialize;
use std::{collections::HashMap, sync::Arc};

pub const BUNDLED: &str = "JetBrains Mono";
const REGULAR: &[u8] = include_bytes!("../fonts/JetBrainsMono-Regular.ttf");

macro_rules! faces {
    ($($name:literal),*) => {
        [$(include_bytes!(concat!("../fonts/JetBrainsMono-", $name, ".ttf")) as &[u8]),*]
    };
}
const BUNDLED_FACES: [&[u8]; 16] = faces!(
    "Thin", "ThinItalic", "ExtraLight", "ExtraLightItalic",
    "Light", "LightItalic", "Regular", "Italic",
    "Medium", "MediumItalic", "SemiBold", "SemiBoldItalic",
    "Bold", "BoldItalic", "ExtraBold", "ExtraBoldItalic"
);

/// A face within a family, identified as its weight plus "i" for italic: "400", "700i".
#[derive(Serialize)]
pub struct FaceStyle {
    pub id: String,
    pub label: String,
}

fn label(weight: u16, italic: bool) -> String {
    let name = match weight {
        0..=150 => "Thin",
        151..=250 => "Extra light",
        251..=350 => "Light",
        351..=450 => "Regular",
        451..=550 => "Medium",
        551..=650 => "Semibold",
        651..=750 => "Bold",
        751..=850 => "Extra bold",
        _ => "Black",
    };
    if italic {
        format!("{name} italic")
    } else {
        name.into()
    }
}

#[derive(Default)]
pub struct Fonts {
    system: Option<fontdb::Database>,
    bundled: Option<fontdb::Database>,
    cache: HashMap<(String, String), Arc<Font>>,
}

impl Fonts {
    fn system(&mut self) -> &fontdb::Database {
        self.system.get_or_insert_with(|| {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            db
        })
    }

    /// The bundled faces are kept apart, so an installed copy cannot shadow them.
    fn database(&mut self, family: &str) -> &fontdb::Database {
        if family != BUNDLED {
            return self.system();
        }
        self.bundled.get_or_insert_with(|| {
            let mut db = fontdb::Database::new();
            for face in BUNDLED_FACES {
                db.load_font_data(face.to_vec());
            }
            db
        })
    }

    pub fn list(&mut self) -> Vec<String> {
        let mut names: Vec<String> = self
            .system()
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

    /// The weights and italics this family really has, lightest first.
    pub fn styles(&mut self, family: &str) -> Vec<FaceStyle> {
        let mut found: Vec<(u16, bool)> = self
            .database(family)
            .faces()
            .filter(|f| f.families.iter().any(|(n, _)| n == family) && f.stretch == fontdb::Stretch::Normal)
            .map(|f| (f.weight.0, f.style != fontdb::Style::Normal))
            .collect();
        found.sort();
        found.dedup();
        found
            .into_iter()
            .map(|(w, italic)| FaceStyle { id: format!("{w}{}", if italic { "i" } else { "" }), label: label(w, italic) })
            .collect()
    }

    /// The closest face the family has to the requested style.
    fn find(&mut self, family: &str, style: &str) -> Option<(&fontdb::Database, fontdb::ID)> {
        let weight = style.trim_end_matches('i').parse().unwrap_or(400);
        let slant = if style.ends_with('i') { fontdb::Style::Italic } else { fontdb::Style::Normal };
        let db = self.database(family);
        let id = db.query(&fontdb::Query {
            families: &[fontdb::Family::Name(family)],
            weight: fontdb::Weight(weight),
            style: slant,
            ..Default::default()
        })?;
        Some((db, id))
    }

    /// Falls back to the bundled regular face if the font cannot be loaded.
    pub fn load(&mut self, family: &str, style: &str) -> Arc<Font> {
        let key = (family.to_string(), style.to_string());
        if let Some(f) = self.cache.get(&key) {
            return f.clone();
        }
        let loaded = self.find(family, style).and_then(|(db, id)| {
            db.with_face_data(id, |data, index| {
                Font::from_bytes(data, FontSettings { collection_index: index, ..Default::default() }).ok()
            })?
        });
        let font = Arc::new(loaded.unwrap_or_else(bundled));
        self.cache.insert(key, font.clone());
        font
    }

    /// Raw file for the webview's FontFace. None for collections, which it cannot load.
    pub fn file_bytes(&mut self, family: &str, style: &str) -> Option<Vec<u8>> {
        let (db, id) = self.find(family, style)?;
        db.with_face_data(id, |data, _| (!data.starts_with(b"ttcf")).then(|| data.to_vec()))?
    }
}

pub fn bundled() -> Font {
    Font::from_bytes(REGULAR, FontSettings::default()).expect("bundled font is valid")
}

/// Horizontal advance as a fraction of the font size.
pub fn advance(font: &Font) -> f32 {
    font.metrics('M', 100.0).advance_width / 100.0
}
