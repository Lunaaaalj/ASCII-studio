<div align="center">

<img src="app-icon.svg" width="96" alt="ASCII Art Studio icon" />

# ASCII Art Studio

**Turn images, GIFs and webcam video into ASCII art, and tune every step live.**

A desktop app built with [Tauri 2](https://tauri.app): Rust processes the image, TypeScript draws the interface.

[Styles](#six-styles) · [Blending](#blend-the-photo-with-the-ascii) · [Looks](#one-click-looks) · [Export](#export) · [Get started](#get-started)

<img src="docs/images/hero.gif" width="100%" alt="Animated hot-air balloons at sunset, alternating between the picture and colored ASCII characters in diagonal bands" />

</div>

## The app

Open or drop in a picture, then adjust it in the sidebar while the preview updates.

<img src="docs/images/app.png" width="100%" alt="ASCII Art Studio with style, blend and font controls on the left and a picture woven with ASCII on the right" />

## Six styles

Every preview below comes from this one picture, except the calligram, which uses the balloon on a transparent background.

<p align="center"><img src="docs/images/source.png" width="50%" alt="Source picture: two hot-air balloons over mountains at sunset" /></p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/style-ramp.png" alt="Density ramp preview" /><br /><b>Density ramp</b>: light and dark become sparse and dense characters. Use a built-in set or type your own.</td>
    <td width="50%"><img src="docs/images/style-halfblock.png" alt="Half blocks preview" /><br /><b>Half blocks</b>: two colored pixels per character, the closest to the original.</td>
  </tr>
  <tr>
    <td><img src="docs/images/style-braille.png" alt="Braille preview" /><br /><b>Braille</b>: eight dots per character for fine detail, shown with dithering and a gradient.</td>
    <td><img src="docs/images/style-edges.png" alt="Edges preview" /><br /><b>Edges / line art</b>: strokes that follow the outlines in the picture.</td>
  </tr>
  <tr>
    <td><img src="docs/images/style-match.png" alt="Font matched preview" /><br /><b>Font matched</b>: picks the glyph whose shape best fits each cell, using structural similarity (SSIM).</td>
    <td><img src="docs/images/style-calligram.png" alt="Calligram preview" /><br /><b>Calligram</b>: fills the subject's shape with your words, from any plain text or code file.</td>
  </tr>
</table>

## Blend the photo with the ASCII

Alternate between the picture and the characters along a pattern. Band size, angle, center, soft edges and outline are all adjustable, and the blend is kept in PNG and GIF exports.

<table>
  <tr>
    <td width="33%" align="center"><img src="docs/images/blend-lines.png" alt="Lines blend" /><br /><b>Lines</b></td>
    <td width="33%" align="center"><img src="docs/images/blend-waves.png" alt="Waves blend" /><br /><b>Waves</b></td>
    <td width="33%" align="center"><img src="docs/images/blend-circles.png" alt="Circles blend" /><br /><b>Circles</b></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/blend-spiral.png" alt="Spiral blend" /><br /><b>Spiral</b></td>
    <td align="center"><img src="docs/images/blend-rays.png" alt="Rays blend" /><br /><b>Rays</b></td>
    <td align="center"><img src="docs/images/blend-custom.png" alt="Custom zigzag blend" /><br /><b>Your own pattern</b></td>
  </tr>
</table>

For your own pattern, draw brush bands, dividers or closed shapes right on the preview, then repeat, rotate or mirror them.

## One-click looks

Start from a built-in look, press **Randomize**, or save your own settings as a preset.

<table>
  <tr>
    <td width="33%" align="center"><img src="docs/images/look-matrix.png" alt="Matrix look" /><br /><b>Matrix</b></td>
    <td width="33%" align="center"><img src="docs/images/look-newspaper.png" alt="Newspaper look" /><br /><b>Newspaper</b></td>
    <td width="33%" align="center"><img src="docs/images/look-blueprint.png" alt="Blueprint look" /><br /><b>Blueprint</b></td>
  </tr>
</table>

Also included: Neon, Typewriter, Full color and Graphite, a calligram whose letters grow bolder and fainter with the picture (it uses [Xanh Mono](https://fonts.google.com/specimen/Xanh+Mono) if you have it installed).

## Everything you can adjust

| | |
| --- | --- |
| **Sources** | Images, animated GIFs (up to 300 frames) and webcam. Camera frames never leave your computer. |
| **Color** | Two-tone themes, source colors, editable gradients, and 16- or 256-color palettes |
| **Tone** | Exposure, contrast, gamma, levels, shadows, highlights, a curve editor and auto level |
| **Dithering** | Floyd–Steinberg, Atkinson, Bayer 4×4 and 8×8 |
| **Type** | Bundled JetBrains Mono or an installed font, with weight, italic, size and spacing; 20 to 400 columns |
| **Image** | Crop, rotate, flip, hue, saturation, posterize, blur, sharpen and denoise |
| **Workflow** | Undo and redo, a reset on each control, and a draggable before/after split |

| Shortcut | Action |
| --- | --- |
| <kbd>⌘</kbd> <kbd>Z</kbd> / <kbd>⇧</kbd> <kbd>⌘</kbd> <kbd>Z</kbd> | Undo / redo |
| Hold <kbd>Space</kbd> | See the source picture |
| <kbd>⌘</kbd> + scroll | Zoom |

## Export

| Format | Good for |
| --- | --- |
| **PNG** | Sharing, at 1×, 2× or 4× |
| **Animated GIF** | Moving pictures, like the one at the top of this page |
| **HTML** | Web pages, with selectable colored text |
| **ANSI** | Color output in a terminal |
| **Plain text** | Pasting anywhere |

<details>
<summary><b>See a plain text export</b></summary>

```text
                  up and away over
             the mountains we drift
         with the evening wind, and the
       valley turns gold below us while the
     burner hums and the basket creaks up and
    away over the mountains we drift with the
   evening wind, and the valley turns gold below
  us while the burner hums and the basket creaks
 up and away over the mountains we drift with the
 evening wind, and the valley turns gold below us
 while the burner hums and the basket creaks up and
 away over the mountains we drift with the evening
 wind, and the valley turns gold below us while the
  burner hums and the basket creaks up and away
    over the mountains we drift with the evening
     wind, and the valley turns gold below us
       while the burner hums and the basket
         creaks up and away over the
            mountains we drift with the
              evening wind, and the
                valley turns gold
                  below us while
                    the burner
                     hums and



                      the
                      basket

```

</details>

## Get started

You need [Node.js](https://nodejs.org) 20.19+ or 22.12+, a [Rust toolchain](https://rustup.rs), and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system.

```sh
git clone https://github.com/Lunaaaalj/ASCII-studio.git
cd ASCII-studio
npm install
npm run tauri dev
```

To build the macOS app, run `npm run tauri build`. It is saved in `src-tauri/target/release/bundle/`. For other systems, change `bundle.targets` in `src-tauri/tauri.conf.json`.

## How it works

```mermaid
flowchart LR
    A[Image, GIF<br/>or webcam] --> B[Geometry] --> C[Color] --> D[Filters] --> E[Sample<br/>to cells] --> F[Tone<br/>and style] --> G[Character grid]
    G --> H[Live preview]
    G --> I[Export]
```

Each stage is cached, so changing the contrast does not repeat the crop or blur. The preview and every export read the same character grid.

| Path | Contents |
| --- | --- |
| `src-tauri/src/engine.rs` | What each app command does |
| `src-tauri/src/pipeline.rs` | Cached conversion stages |
| `src-tauri/src/styles/` | The art styles |
| `src-tauri/src/blend.rs`, `pattern.rs` | Photo and ASCII blending, including drawn patterns |
| `src/ui/controls.ts` | The sidebar, declared as a list of controls |
| `src/presets.ts` | Looks, themes, gradients and character sets |

Run the tests with `cd src-tauri && cargo test`.

## Credits

The bundled JetBrains Mono font is licensed under the [SIL Open Font License](src-tauri/fonts/OFL.txt).
