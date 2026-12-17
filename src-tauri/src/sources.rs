//! Decoding stills, animated GIFs and raw webcam frames.

use crate::settings::Settings;
use image::{codecs::gif::GifDecoder, imageops, AnimationDecoder, DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use std::{fs::File, io::BufReader, path::Path};

/// Larger inputs are scaled down once on load; no style can use more detail.
const MAX_SIDE: u32 = 2000;
const MAX_FRAMES: usize = 300;

pub struct Loaded {
    pub frames: Vec<RgbaImage>,
    pub delays_ms: Vec<u32>,
    pub truncated: bool,
}

fn shrink(img: RgbaImage, max: u32) -> RgbaImage {
    if img.width().max(img.height()) <= max {
        return img;
    }
    DynamicImage::ImageRgba8(img).resize(max, max, imageops::FilterType::Triangle).to_rgba8()
}

pub fn load(path: &Path) -> Result<Loaded, String> {
    let err = |e: &dyn std::fmt::Display| format!("Could not open {}: {e}", path.display());
    let reader = ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| err(&e))?;

    if reader.format() == Some(ImageFormat::Gif) {
        let file = BufReader::new(File::open(path).map_err(|e| err(&e))?);
        let mut iter = GifDecoder::new(file).map_err(|e| err(&e))?.into_frames();
        let mut out = Loaded { frames: vec![], delays_ms: vec![], truncated: false };
        for frame in iter.by_ref().take(MAX_FRAMES) {
            let frame = frame.map_err(|e| err(&e))?;
            let (num, den) = frame.delay().numer_denom_ms();
            let delay = num / den.max(1);
            // Browsers treat near-zero delays as 100 ms.
            out.delays_ms.push(if delay < 20 { 100 } else { delay });
            out.frames.push(shrink(frame.into_buffer(), 800));
        }
        out.truncated = iter.next().is_some();
        if out.frames.is_empty() {
            return Err(err(&"the GIF has no frames"));
        }
        return Ok(out);
    }

    let mut decoder = reader.into_decoder().map_err(|e| err(&e))?;
    let orientation = decoder.orientation().map_err(|e| err(&e))?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| err(&e))?;
    img.apply_orientation(orientation);
    Ok(Loaded { frames: vec![shrink(img.to_rgba8(), MAX_SIDE)], delays_ms: vec![0], truncated: false })
}

/// Layout: u32 LE settings length, settings JSON, u32 width, u32 height, RGBA pixels.
pub fn parse_webcam(body: &[u8]) -> Result<(Settings, RgbaImage), String> {
    fn take<'a>(rest: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
        let (head, tail) = rest.split_at_checked(n).ok_or("Truncated webcam frame")?;
        *rest = tail;
        Ok(head)
    }
    let number = |rest: &mut &[u8]| take(rest, 4).map(|b| u32::from_le_bytes(b.try_into().expect("4 bytes")));
    let mut rest = body;
    let len = number(&mut rest)? as usize;
    let settings = serde_json::from_slice(take(&mut rest, len)?).map_err(|e| e.to_string())?;
    let (w, h) = (number(&mut rest)?, number(&mut rest)?);
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE || rest.len() != (w * h * 4) as usize {
        return Err("Bad webcam frame size".into());
    }
    let image = RgbaImage::from_raw(w, h, rest.to_vec()).ok_or("Bad webcam frame")?;
    Ok((settings, image))
}
