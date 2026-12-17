pub mod blend;
pub mod color;
pub mod dither;
pub mod engine;
pub mod export;
pub mod fonts;
pub mod grid;
pub mod pattern;
pub mod pipeline;
pub mod preprocess;
pub mod raster;
pub mod settings;
pub mod sources;
pub mod styles;
#[cfg(test)]
mod tests;

use engine::{Engine, ImageInfo, TextInfo};
use fonts::FaceStyle;
use grid::GridDto;
use settings::Settings;
use std::{path::PathBuf, sync::Mutex};
use tauri::{ipc, State};

type Shared<'a> = State<'a, Mutex<Engine>>;

/// A panic in one render must not disable the app, so ignore lock poisoning.
fn lock<'a>(state: &'a Shared<'_>) -> std::sync::MutexGuard<'a, Engine> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

// `(async)` keeps heavy work off the UI thread.
#[tauri::command(async)]
fn open_image(state: Shared, path: PathBuf) -> Result<ImageInfo, String> {
    lock(&state).open_image(&path)
}

#[tauri::command(async)]
fn load_text(state: Shared, path: PathBuf) -> Result<TextInfo, String> {
    lock(&state).load_text(&path)
}

#[tauri::command(async)]
fn set_text(state: Shared, text: String) -> TextInfo {
    lock(&state).set_text(text)
}

#[tauri::command(async)]
fn render(state: Shared, settings: Settings, frame: usize) -> Result<GridDto, String> {
    lock(&state).render(&settings, frame).map(|g| g.to_dto())
}

#[tauri::command(async)]
fn render_all(state: Shared, settings: Settings) -> Result<Vec<GridDto>, String> {
    Ok(lock(&state).render_all(&settings)?.iter().map(|g| g.to_dto()).collect())
}

#[tauri::command(async)]
fn webcam_frame(state: Shared, request: ipc::Request) -> Result<GridDto, String> {
    let ipc::InvokeBody::Raw(body) = request.body() else {
        return Err("Expected a binary frame".into());
    };
    lock(&state).webcam(body).map(|g| g.to_dto())
}

#[tauri::command(async)]
fn source_preview(state: Shared, settings: Settings, cropped: bool, frame: usize) -> Result<String, String> {
    lock(&state).source_preview(&settings, cropped, frame)
}

#[tauri::command(async)]
fn blend_overlay(state: Shared, settings: Settings, frame: usize) -> Result<String, String> {
    lock(&state).blend_overlay(&settings, frame)
}

#[tauri::command(async)]
fn list_fonts(state: Shared) -> Vec<String> {
    lock(&state).fonts.list()
}

#[tauri::command(async)]
fn font_styles(state: Shared, family: String) -> Vec<FaceStyle> {
    lock(&state).fonts.styles(&family)
}

#[tauri::command(async)]
fn font_bytes(state: Shared, family: String, style: String) -> Result<ipc::Response, String> {
    let bytes = lock(&state).fonts.file_bytes(&family, &style).ok_or("Font file unavailable")?;
    Ok(ipc::Response::new(bytes))
}

#[tauri::command(async)]
fn sort_charset(state: Shared, chars: String, family: String, style: String) -> String {
    lock(&state).sort_charset(&chars, &family, &style)
}

#[tauri::command(async)]
fn export(
    state: Shared,
    format: String,
    path: PathBuf,
    settings: Settings,
    frame: usize,
    scale: f32,
    fps: f32,
) -> Result<(), String> {
    lock(&state).export(&format, &path, &settings, frame, scale, fps)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(Engine::default()))
        .invoke_handler(tauri::generate_handler![
            open_image, load_text, set_text, render, render_all, webcam_frame, source_preview, list_fonts,
            font_styles, font_bytes, blend_overlay, sort_charset, export
        ])
        .run(tauri::generate_context!())
        .expect("error while running the application");
}
