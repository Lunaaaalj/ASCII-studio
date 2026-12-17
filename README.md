# ASCII Art Studio

A desktop app that turns images, GIFs and webcam video into ASCII art. Built with Tauri 2: Rust does the image processing, TypeScript draws the interface.

## Run

```sh
npm install
npm run tauri dev      # development
npm run tauri build    # app bundle in src-tauri/target/release/bundle/
cd src-tauri && cargo test
```

Requires Node and a Rust toolchain.

## Features

- **Styles:** density ramp, Braille, half blocks, edge/line art, font matched (SSIM), and calligram (the image's shape filled with words from any plain text file, including code).
- **Live controls:** crop, rotate, flip, color and filter adjustments, tone and curve, dithering, font, weight, italic and spacing. Each has a reset, with undo/redo (⌘Z, ⇧⌘Z).
- **Color:** two-tone themes, source image colors, gradients, and 16/256-color palettes.
- **Export:** text, HTML, ANSI, PNG (1×–4×) and animated GIF.
- **Blend:** alternate between the photo and the ASCII along lines, waves, circles, a spiral, rays, or your own drawn lines and shapes; included in PNG and GIF exports.
- **Also:** before/after split (hold Space to peek), built-in looks, randomize, saved presets, drag and drop.

## Layout

| Path | Contents |
| --- | --- |
| `src-tauri/src/pipeline.rs` | Cached conversion stages |
| `src-tauri/src/styles/` | One file per art style |
| `src-tauri/src/engine.rs` | What each app command does |
| `src/ui/controls.ts` | The sidebar, declared as a list of controls |

The bundled JetBrains Mono font is licensed under the SIL Open Font License (`src-tauri/fonts/OFL.txt`).
