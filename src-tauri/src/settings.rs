//! Mirror of `src/settings.ts`. Every field has a default so older presets keep loading.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub geometry: Geometry,
    pub adjust: Adjust,
    pub filter: Filter,
    pub tone: Tone,
    pub layout: Layout,
    pub style: StyleSettings,
    pub calligram: Calligram,
    pub color: ColorSettings,
    pub blend: Blend,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Default for Rect {
    fn default() -> Self {
        Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Geometry {
    /// Normalised to the image after flip and rotation.
    pub crop: Rect,
    pub rotate: f32,
    pub flip_h: bool,
    pub flip_v: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Adjust {
    pub saturation: f32,
    pub hue: f32,
    /// 0 disables posterizing.
    pub posterize: u32,
    /// perceptual | average | r | g | b
    pub luma: String,
}

impl Default for Adjust {
    fn default() -> Self {
        Adjust { saturation: 1.0, hue: 0.0, posterize: 0, luma: "perceptual".into() }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Filter {
    pub denoise: u32,
    pub blur: f32,
    pub sharpen_amount: f32,
    pub sharpen_radius: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tone {
    pub brightness: f32,
    pub exposure: f32,
    pub contrast: f32,
    pub gamma: f32,
    pub black: f32,
    pub mid: f32,
    pub white: f32,
    pub shadows: f32,
    pub highlights: f32,
    /// Control points in 0..1, sorted by x.
    pub curve: Vec<[f32; 2]>,
    pub invert: bool,
    pub auto_level: bool,
}

impl Default for Tone {
    fn default() -> Self {
        Tone {
            brightness: 0.0,
            exposure: 0.0,
            contrast: 1.0,
            gamma: 1.0,
            black: 0.0,
            mid: 1.0,
            white: 1.0,
            shadows: 0.0,
            highlights: 0.0,
            curve: vec![[0.0, 0.0], [1.0, 1.0]],
            invert: false,
            auto_level: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Layout {
    pub columns: u32,
    /// Cell width / height. 0 derives it from the font.
    pub aspect: f32,
    pub font_family: String,
    /// Weight plus "i" for italic, e.g. "700i".
    pub font_style: String,
    pub font_size: f32,
    pub letter_spacing: f32,
    pub line_height: f32,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            columns: 120,
            aspect: 0.0,
            font_family: crate::fonts::BUNDLED.into(),
            font_style: "400".into(),
            font_size: 14.0,
            letter_spacing: 0.0,
            line_height: 1.2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StyleSettings {
    /// ramp | braille | halfblock | edges | match | calligram
    pub mode: String,
    pub charset: String,
    /// none | floyd | atkinson | bayer4 | bayer8
    pub dither: String,
    pub dither_strength: f32,
    pub braille_threshold: f32,
    pub edge_threshold: f32,
    pub edge_blur: f32,
    pub edges_only: bool,
    /// ascii | extended | custom
    pub match_set: String,
    pub match_structure: f32,
}

impl Default for StyleSettings {
    fn default() -> Self {
        StyleSettings {
            mode: "ramp".into(),
            charset: " .:-=+*#%@".into(),
            dither: "none".into(),
            dither_strength: 1.0,
            braille_threshold: 0.5,
            edge_threshold: 0.25,
            edge_blur: 0.8,
            edges_only: false,
            match_set: "ascii".into(),
            match_structure: 0.7,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Calligram {
    /// auto | alpha | luma
    pub source: String,
    pub threshold: f32,
    /// How far from the backdrop's brightness counts as shape, for "auto".
    pub tolerance: f32,
    pub invert: bool,
    /// Positive grows the shape, negative shrinks it (in cells).
    pub grow: i32,
    pub outline: bool,
    pub outline_width: u32,
    pub keep_words: bool,
    /// asis | upper | lower | density
    pub case: String,
    pub repeat: bool,
    pub separator: String,
    /// Let the text run on behind the gaps, as if the shape were a window onto a page.
    pub continuous: bool,
    /// How far weak parts of the shape fade into the background, 0..1.
    pub fade: f32,
    /// Outline added to the strongest letters, in ems. Weaker ones get less.
    pub bold: f32,
}

impl Default for Calligram {
    fn default() -> Self {
        Calligram {
            source: "auto".into(),
            threshold: 0.5,
            tolerance: 0.12,
            invert: false,
            grow: 0,
            outline: false,
            outline_width: 2,
            keep_words: true,
            case: "asis".into(),
            repeat: true,
            separator: " ".into(),
            continuous: false,
            fade: 0.0,
            bold: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ColorSettings {
    /// theme | source | gradient
    pub mode: String,
    pub fg: String,
    pub bg: String,
    /// Gradient stops, evenly spaced, as #rrggbb.
    pub stops: Vec<String>,
    pub sat_boost: f32,
    /// 0 = true colour, otherwise 16 or 256.
    pub quantize: u32,
    /// Characters within this distance (0–255) of the background become spaces.
    pub hide_faint: u8,
}

impl Default for ColorSettings {
    fn default() -> Self {
        ColorSettings {
            mode: "theme".into(),
            fg: "#4cf08a".into(),
            bg: "#0a0f0a".into(),
            stops: vec!["#440154".into(), "#21918c".into(), "#fde725".into()],
            sat_boost: 1.0,
            quantize: 0,
            hide_faint: 16,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Blend {
    /// off | lines | waves | circles | spiral | rays | custom
    pub pattern: String,
    /// Band pair width as a fraction of the shorter side.
    pub size: f32,
    /// Share of each pair that shows the photo.
    pub ratio: f32,
    pub angle: f32,
    pub phase: f32,
    /// Wave height, in band widths.
    pub amplitude: f32,
    pub wavelength: f32,
    /// Arms of a spiral, or number of rays.
    pub arms: u32,
    pub center_x: f32,
    pub center_y: f32,
    pub softness: f32,
    /// Dividing line, in thousandths of the shorter side.
    pub line_width: f32,
    pub line_color: String,
    pub swap: bool,
    /// The user's own pattern, used by "custom".
    pub shapes: Vec<Shape>,
}

impl Default for Blend {
    fn default() -> Self {
        Blend {
            pattern: "off".into(),
            size: 0.14,
            ratio: 0.5,
            angle: 45.0,
            phase: 0.0,
            amplitude: 0.6,
            wavelength: 0.5,
            arms: 2,
            center_x: 0.5,
            center_y: 0.5,
            softness: 0.0,
            line_width: 0.0,
            line_color: "#ffffff".into(),
            swap: false,
            shapes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Shape {
    /// brush | divider | area
    pub kind: String,
    pub points: Vec<[f32; 2]>,
    pub smooth: bool,
    /// Brush thickness, in thousandths of the shorter side.
    pub width: f32,
    pub copies: u32,
    /// Distance between copies, as a fraction of the shorter side.
    pub spacing: f32,
    pub direction: f32,
    /// Degrees each copy turns relative to the one before.
    pub rotate: f32,
    pub mirror_x: bool,
    pub mirror_y: bool,
}

impl Default for Shape {
    fn default() -> Self {
        Shape {
            kind: "brush".into(),
            points: Vec::new(),
            smooth: true,
            width: 40.0,
            copies: 1,
            spacing: 0.15,
            direction: 0.0,
            rotate: 0.0,
            mirror_x: false,
            mirror_y: false,
        }
    }
}
