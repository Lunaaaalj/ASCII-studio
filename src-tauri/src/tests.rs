use crate::{
    dither,
    engine::Engine,
    export,
    preprocess::{geometry, tone},
    settings::{Geometry, Settings, Tone},
    sources::{self, Loaded},
};
use image::{codecs::gif::GifEncoder, Rgba, RgbaImage};

fn engine_with(img: RgbaImage) -> Engine {
    let mut e = Engine::default();
    e.set_frames(Loaded { frames: vec![img], delays_ms: vec![0], truncated: false });
    e
}

fn grey(v: u8) -> Rgba<u8> {
    Rgba([v, v, v, 255])
}

fn settings(mode: &str, columns: u32) -> Settings {
    let mut s = Settings::default();
    s.style.mode = mode.into();
    s.layout.columns = columns;
    s.layout.aspect = 0.5;
    s
}

fn chars(e: &mut Engine, s: &Settings) -> Vec<Vec<char>> {
    let g = e.render(s, 0).unwrap();
    (0..g.rows).map(|y| g.row(y).iter().map(|c| c.ch).collect()).collect()
}

#[test]
fn ramp_follows_brightness_and_flips_on_light_background() {
    let img = RgbaImage::from_fn(200, 40, |x, _| grey((x * 255 / 199) as u8));
    let mut e = engine_with(img);
    let mut s = settings("ramp", 40);
    let level = |c: char| s.style.charset.chars().position(|r| r == c).unwrap();
    let row: Vec<usize> = chars(&mut e, &s)[0].iter().map(|&c| level(c)).collect();
    assert!(row.windows(2).all(|w| w[0] <= w[1]), "{row:?}");
    assert_eq!((row[0], row[39]), (0, 9));
    s.color.bg = "#ffffff".into();
    assert_eq!(chars(&mut e, &s)[0][0], '@', "dark pixels get ink on paper");
}

#[test]
fn braille_sets_the_right_dots() {
    // One 2x4 cell per 8x16 block; light only the top-left and bottom-right dots.
    let img = RgbaImage::from_fn(64, 128, |x, y| {
        let (dx, dy) = ((x % 8) / 4, (y % 16) / 4);
        grey(if (dx, dy) == (0, 0) || (dx, dy) == (1, 3) { 255 } else { 0 })
    });
    let out = chars(&mut engine_with(img), &settings("braille", 8));
    assert_eq!(out[1][3], char::from_u32(0x2800 | 0x01 | 0x80).unwrap());
}

#[test]
fn edges_follow_direction() {
    let bar = RgbaImage::from_fn(200, 200, |x, _| grey(if (80..120).contains(&x) { 255 } else { 0 }));
    let mut s = settings("edges", 40);
    s.style.edges_only = true;
    let out = chars(&mut engine_with(bar), &s);
    let row = &out[out.len() / 2];
    assert!(row.contains(&'|') && !row.contains(&'-'), "{row:?}");

    let below_diagonal = RgbaImage::from_fn(200, 200, |x, y| grey(if y > x { 255 } else { 0 }));
    let all: String = chars(&mut engine_with(below_diagonal), &s).concat().iter().collect();
    assert!(all.contains('\\') && !all.contains('/'), "{all}");
}

#[test]
fn calligram_fills_only_the_shape_in_reading_order() {
    let circle = RgbaImage::from_fn(200, 200, |x, y| {
        let d = ((x as f32 - 100.0).powi(2) + (y as f32 - 100.0).powi(2)).sqrt();
        grey(if d < 90.0 { 0 } else { 255 })
    });
    let mut e = engine_with(circle);
    e.set_text("alpha beta gamma delta".into());
    let out = chars(&mut e, &settings("calligram", 40));
    assert_eq!((out[0][0], out[out.len() - 1][39]), (' ', ' '));
    let text: String = out.concat().iter().collect();
    let words: Vec<&str> = text.split_whitespace().collect();
    assert!(words.len() > 8);
    for (i, w) in words.iter().enumerate() {
        assert_eq!(*w, ["alpha", "beta", "gamma", "delta"][i % 4], "{words:?}");
    }
}

#[test]
fn every_style_renders_and_exports() {
    let img = RgbaImage::from_fn(120, 80, |x, y| Rgba([(x * 2) as u8, (y * 3) as u8, 128, if x < 10 { 0 } else { 255 }]));
    let mut e = engine_with(img);
    e.set_text("some words <&> here".into());
    let dir = std::env::temp_dir().join(format!("ascii-studio-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for mode in ["ramp", "braille", "halfblock", "edges", "match", "calligram"] {
        let mut s = settings(mode, 30);
        s.color.mode = "source".into();
        let grid = e.render(&s, 0).unwrap();
        assert_eq!(grid.cells.len(), grid.cols * grid.rows);
        for format in ["txt", "html", "ansi", "png", "gif"] {
            let path = dir.join(format!("{mode}.{format}"));
            e.export(format, &path, &s, 0, 1.0, 0.0).unwrap();
            assert!(std::fs::metadata(path).unwrap().len() > 0);
        }
        let txt = export::to_txt(&grid);
        assert_eq!(txt.lines().count(), grid.rows);
        let [r, g, b] = grid.cells[5].fg;
        assert!(export::to_ansi(&grid, 0).contains(&format!("38;2;{r};{g};{b}m")));
        let html = export::to_html(&grid, &s.layout);
        assert_eq!(html.matches("<span").count(), html.matches("</span>").count());
        assert!(!html.contains("<&>"));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn tone_changes_reuse_earlier_stages() {
    let mut e = engine_with(RgbaImage::from_pixel(50, 50, grey(90)));
    let mut s = settings("ramp", 20);
    e.render(&s, 0).unwrap();
    s.tone.exposure = 1.0;
    e.render(&s, 0).unwrap();
    s.color.fg = "#ff0000".into();
    e.render(&s, 0).unwrap();
    let r = &e.pipeline.runs;
    assert_eq!((r.geometry, r.color, r.filter, r.sample, r.style), (1, 1, 1, 1, 2));
    s.geometry.flip_h = true;
    e.render(&s, 0).unwrap();
    assert_eq!(e.pipeline.runs.geometry, 2);
    assert_eq!(e.pipeline.runs.sample, 2);
}

#[test]
fn geometry_round_trips() {
    let img = RgbaImage::from_fn(7, 4, |x, y| grey((x + y * 7) as u8 * 9));
    let quarter = Geometry { rotate: 90.0, ..Default::default() };
    let mut turned = img.clone();
    for _ in 0..4 {
        turned = geometry::apply(&turned, &quarter);
    }
    assert_eq!(turned, img);
    let flip = Geometry { flip_h: true, ..Default::default() };
    assert_eq!(geometry::apply(&geometry::apply(&img, &flip), &flip), img);
    let odd = geometry::apply(&img, &Geometry { rotate: 30.0, ..Default::default() });
    assert!(odd.width() > 7 && odd.get_pixel(0, 0).0[3] == 0);
}

#[test]
fn default_tone_is_identity_and_curve_passes_through_points() {
    let identity = tone::Lut::new(&Tone::default(), (0.0, 1.0));
    for i in 0..=20 {
        let v = i as f32 / 20.0;
        assert!((identity.apply(v) - v).abs() < 0.002);
    }
    let lut = tone::Lut::new(&Tone { curve: vec![[0.0, 0.0], [0.5, 0.8], [1.0, 1.0]], ..Default::default() }, (0.0, 1.0));
    assert!((lut.apply(0.5) - 0.8).abs() < 0.01);
}

#[test]
fn dithering_preserves_average_brightness() {
    let flat = vec![0.3; 64 * 64];
    for method in ["floyd", "atkinson", "bayer4", "bayer8"] {
        let mean = dither::quantize(&flat, 64, 2, method, 1.0).iter().sum::<usize>() as f32 / flat.len() as f32;
        // Atkinson deliberately discards a quarter of the error.
        let tolerance = if method == "atkinson" { 0.1 } else { 0.03 };
        assert!((mean - 0.3).abs() < tolerance, "{method}: {mean}");
    }
}

#[test]
fn gif_frames_are_all_decoded() {
    let path = std::env::temp_dir().join(format!("ascii-studio-{}.gif", std::process::id()));
    {
        let mut encoder = GifEncoder::new(std::fs::File::create(&path).unwrap());
        for v in [0, 128, 255] {
            encoder.encode_frame(image::Frame::new(RgbaImage::from_pixel(8, 8, grey(v)))).unwrap();
        }
    }
    let loaded = sources::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(loaded.frames.len(), 3);
    assert!(!loaded.truncated);
}

#[test]
fn webcam_frames_parse_and_reject_bad_sizes() {
    let json = serde_json::to_vec(&Settings::default()).unwrap();
    let mut body = (json.len() as u32).to_le_bytes().to_vec();
    body.extend(&json);
    body.extend([2u32.to_le_bytes(), 2u32.to_le_bytes()].concat());
    body.extend([255u8; 16]);
    assert!(sources::parse_webcam(&body).is_ok());
    assert!(sources::parse_webcam(&body[..body.len() - 1]).is_err());
    assert!(sources::parse_webcam(&[1]).is_err());
}

#[test]
fn calligram_detects_the_shape_on_light_and_dark_backdrops() {
    let shape = |backdrop: u8, figure: u8| {
        let img = RgbaImage::from_fn(200, 200, |x, y| {
            grey(if (60..140).contains(&x) && (60..140).contains(&y) { figure } else { backdrop })
        });
        let mut e = engine_with(img);
        e.set_text("word".into());
        let out = chars(&mut e, &settings("calligram", 40));
        out.concat().iter().map(|&c| c != ' ').collect::<Vec<bool>>()
    };
    let light_on_dark = shape(5, 220);
    assert_eq!(light_on_dark, shape(250, 20));
    assert!(light_on_dark[light_on_dark.len() / 2 + 20] && !light_on_dark[0]);
}

#[test]
fn calligram_text_continues_behind_gaps() {
    // Two bars with a gap between them.
    let img = RgbaImage::from_fn(200, 100, |x, _| grey(if x % 100 >= 25 && x % 100 < 75 { 0 } else { 255 }));
    let mut e = engine_with(img);
    e.set_text("abcdefghij klmnopqrs".into());
    let mut s = settings("calligram", 40);
    s.calligram.continuous = true;
    s.calligram.separator = "-".into();
    let text: Vec<char> = "abcdefghij-klmnopqrs-".chars().collect();
    let out = chars(&mut e, &s).concat();
    assert!(out.contains(&' ') && out.iter().any(|&c| c != ' '));
    for (i, &c) in out.iter().enumerate() {
        assert!(c == ' ' || c == text[i % text.len()], "cell {i}: {c}");
    }
}

#[test]
fn calligram_tone_sets_fade_and_weight_on_any_backdrop() {
    // A strong bar and a weak one, on paper and on black.
    for (backdrop, weak, strong) in [(255, 170, 0), (0, 85, 255)] {
        let img = RgbaImage::from_fn(200, 100, |x, _| {
            grey(if (50..90).contains(&x) { weak } else if (110..150).contains(&x) { strong } else { backdrop })
        });
        let mut e = engine_with(img);
        e.set_text("word".into());
        let mut s = settings("calligram", 40);
        s.calligram.continuous = true;
        (s.color.fg, s.color.bg) = ("#ffffff".into(), "#000000".into());
        let plain = e.render(&s, 0).unwrap();
        assert!(!plain.has_bold() && plain.row(5)[14].fg == [255; 3], "off by default");
        (s.calligram.fade, s.calligram.bold) = (1.0, 0.075);
        let grid = e.render(&s, 0).unwrap();
        let (weak, strong) = (grid.row(5)[14], grid.row(5)[26]);
        assert!(weak.fg[0] > 30 && weak.fg[0] < 150, "{weak:?}");
        assert_eq!((strong.fg, strong.bold), ([255; 3], 75));
        assert!(weak.bold < strong.bold);
        assert!(export::to_html(&grid, &s.layout).contains("-webkit-text-stroke:0.075em"));
    }
}

#[test]
fn characters_that_match_the_background_are_blanked() {
    let img = RgbaImage::from_fn(80, 40, |x, _| grey(if x < 40 { 4 } else { 200 }));
    let mut s = settings("ramp", 20);
    s.style.charset = "##".into();
    s.color.mode = "source".into();
    s.color.bg = "#000000".into();
    let mut e = engine_with(img);
    let row = chars(&mut e, &s)[0].clone();
    assert_eq!((row[0], row[19]), (' ', '#'));
    s.color.hide_faint = 0;
    assert_eq!(chars(&mut e, &s)[0][0], '#');
}

#[test]
fn text_files_are_judged_by_content_not_extension() {
    let path = std::env::temp_dir().join(format!("ascii-studio-text-{}", std::process::id()));
    let mut e = Engine::default();
    let mut load = |bytes: &[u8]| {
        std::fs::write(&path, bytes).unwrap();
        e.load_text(&path).map(|_| ())
    };
    assert!(load(b"fn main() {\n\tprintln!(\"<hi>\");\n}\n").is_ok());
    assert!(load(&[0xFF, 0xFE, b'h', 0, b'i', 0]).is_ok());
    assert!(load(&[0x89, b'P', b'N', b'G', 0, 0, 0, 13]).is_err());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn bundled_font_offers_weights_and_italics() {
    let mut fonts = crate::fonts::Fonts::default();
    let styles = fonts.styles(crate::fonts::BUNDLED);
    assert_eq!(styles.len(), 16);
    assert!(styles.iter().any(|s| s.id == "700i" && s.label == "Bold italic"));
    let mut ink = |style: &str| {
        let font = fonts.load(crate::fonts::BUNDLED, style);
        crate::raster::glyph_mask(&font, 'H', 40, 60, 48.0).iter().sum::<f32>()
    };
    assert!(ink("700") > ink("400") && ink("400") > ink("100"));
}

#[test]
fn blend_alternates_photo_and_art_in_every_pattern() {
    let mut s = settings("ramp", 40);
    for pattern in ["lines", "waves", "circles", "spiral", "rays"] {
        s.blend.pattern = pattern.into();
        let photo = RgbaImage::from_pixel(10, 10, grey(200));
        let share = |b: &crate::settings::Blend| {
            let layer = crate::blend::overlay(&photo, 300, 300, [0; 3], [255; 3], b);
            layer.pixels().map(|p| p.0[3] as f32 / 255.0).sum::<f32>() / 90_000.0
        };
        assert!((share(&s.blend) - 0.5).abs() < 0.08, "{pattern}: {}", share(&s.blend));
        let mut none = s.blend.clone();
        none.ratio = 0.0;
        assert_eq!(share(&none), 0.0);
    }

    // The exported PNG holds both untouched photo pixels and untouched background.
    let mut e = engine_with(RgbaImage::from_pixel(100, 100, Rgba([200, 10, 10, 255])));
    s.style.charset = " ".into();
    s.blend.pattern = "lines".into();
    let path = std::env::temp_dir().join(format!("ascii-studio-blend-{}.png", std::process::id()));
    e.export("png", &path, &s, 0, 1.0, 0.0).unwrap();
    let out = image::open(&path).unwrap().to_rgba8();
    std::fs::remove_file(path).unwrap();
    assert!(out.pixels().any(|p| p.0 == [200, 10, 10, 255]));
    assert!(out.pixels().any(|p| p.0 == [10, 15, 10, 255]));
    assert!(e.blend_overlay(&s, 0).unwrap().starts_with("data:image/png"));
}

/// Writes sample pictures for looking at: `BLEND_SAMPLES=dir cargo test blend_samples`.
#[test]
fn blend_samples() {
    let Ok(dir) = std::env::var("BLEND_SAMPLES") else { return };
    let img = RgbaImage::from_fn(400, 400, |x, y| {
        let (dx, dy) = (x as f32 - 200.0, y as f32 - 200.0);
        if dx.hypot(dy) > 160.0 {
            return grey(0);
        }
        let l = (1.0 - (dx + 60.0).hypot(dy + 60.0) / 300.0).max(0.0);
        Rgba([(255.0 * l) as u8, (170.0 * l) as u8 + 40, (90.0 * l) as u8 + 60, 255])
    });
    let mut e = engine_with(img);
    let mut s = settings("ramp", 80);
    s.color.bg = "#000000".into();
    for pattern in ["waves", "circles", "spiral", "rays"] {
        s.blend.pattern = pattern.into();
        s.blend.arms = if pattern == "rays" { 12 } else { 2 };
        s.blend.line_width = 4.0;
        e.export("png", &std::path::Path::new(&dir).join(format!("{pattern}.png")), &s, 0, 1.0, 0.0).unwrap();
    }
}

#[test]
fn drawn_patterns_show_the_photo_where_expected() {
    use crate::settings::{Blend, Shape};
    let photo = RgbaImage::from_pixel(10, 10, grey(200));
    let render = |shape: Shape| {
        let b = Blend { pattern: "custom".into(), shapes: vec![shape], ..Default::default() };
        let layer = crate::blend::overlay(&photo, 200, 200, [0; 3], [255; 3], &b);
        move |x: u32, y: u32| layer.get_pixel(x, y).0[3] > 127
    };
    let line = |kind: &str| Shape { kind: kind.into(), points: vec![[0.25, 0.3], [0.25, 0.7]], ..Default::default() };

    let brush = render(line("brush"));
    assert!(brush(50, 100) && !brush(70, 100) && !brush(50, 10));

    // A divider splits the whole picture, past the ends of the drawn line.
    let divider = render(line("divider"));
    assert!(divider(10, 5) != divider(190, 5));
    assert_eq!(divider(10, 195), divider(10, 5));

    let square = vec![[0.1, 0.1], [0.4, 0.1], [0.4, 0.4], [0.1, 0.4]];
    let area = Shape { kind: "area".into(), points: square, smooth: false, ..Default::default() };
    let inside = render(area.clone());
    assert!(inside(50, 50) && !inside(150, 50));

    let mirrored = render(Shape { mirror_x: true, mirror_y: true, ..area.clone() });
    assert!([(50, 50), (150, 50), (50, 150), (150, 150)].iter().all(|&(x, y)| mirrored(x, y)));
    assert!(!mirrored(100, 100));

    let copied = render(Shape { copies: 3, spacing: 0.4, ..line("brush") });
    assert!(copied(50, 100) && copied(130, 100) && !copied(90, 100));

    // Too few points draws nothing instead of failing.
    assert!(!render(Shape { points: vec![[0.5, 0.5]], ..Default::default() })(100, 100));
}
