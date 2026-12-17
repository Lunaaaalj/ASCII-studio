import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";
import { Store } from "./history";
import type { Grid } from "./settings";
import { Playback } from "./sources/gif";
import { Webcam } from "./sources/webcam";
import { Compare } from "./ui/compare";
import { buildSidebar, type Ui } from "./ui/controls";
import { openCrop } from "./ui/crop";
import { $ } from "./ui/dom";
import { PatternEditor } from "./ui/pattern";
import { Preview } from "./ui/preview";
import "./styles.css";

interface ImageInfo { width: number; height: number; delaysMs: number[]; truncated: boolean }
interface TextInfo { words: number; preview: string }

const IMAGE_TYPES = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff"];
const TEXT_KEY = "ascii-studio.text";
const SAMPLE_TEXT = "words take the shape of the things they describe and every line bends to follow the picture";

const store = new Store();
let hasImage = false;
let sourceKey = "";

function status(message: string, error = false) {
  const node = $("#status");
  node.textContent = message;
  node.classList.toggle("error", error);
}

/** Runs an action, showing any failure in the status bar. */
async function attempt(action: () => Promise<void>) {
  try {
    await action();
  } catch (e) {
    status(String(e), true);
  }
}

const preview = new Preview($<HTMLCanvasElement>("#art"), $("#viewport"), (z) => {
  $("#zoom-level").textContent = `${Math.round(z * 100)}%`;
});
const compare = new Compare(() => void refreshSource());

async function show(grid: Grid, ms?: number) {
  await preview.show(grid, store.settings.layout);
  $("#empty").hidden = true;
  const timing = ms === undefined ? "" : ` · ${Math.round(ms)} ms`;
  status(`${grid.cols} × ${grid.rows} characters${timing}`);
  compare.setBackground(grid.bg);
  compare.apply();
}

// One render in flight at a time; changes made meanwhile collapse into one more.
let busy = false;
let dirty = false;
async function render() {
  dirty = true;
  if (busy || !hasImage || webcam.running || playback.playing) return;
  busy = true;
  while (dirty) {
    dirty = false;
    const started = performance.now();
    await attempt(async () => {
      const grid = await invoke<Grid>("render", { settings: store.settings, frame: playback.frame });
      await show(grid, performance.now() - started);
      await refreshSource();
    });
  }
  busy = false;
}

/** Refetches the overlay (source or photo bands) only when what it shows has changed. */
async function refreshSource() {
  compare.blending = store.settings.blend.pattern !== "off";
  const kind = compare.wants;
  if (!kind || !hasImage) return compare.apply();
  const inputs = kind === "blend" ? store.settings : store.settings.geometry;
  const key = JSON.stringify([kind, inputs, playback.frame, webcam.running ? performance.now() : 0]);
  if (key === sourceKey) return compare.apply();
  sourceKey = key;
  const args = { settings: store.settings, frame: playback.frame };
  const url = kind === "blend"
    ? await invoke<string>("blend_overlay", args)
    : await invoke<string>("source_preview", { ...args, cropped: true });
  // A newer request may have been made while this one was loading.
  if (key !== sourceKey) return;
  compare.setSource(url, kind);
  compare.apply();
}

const playback = new Playback<Grid>($("#playback"), {
  renderAll: () => invoke<Grid[]>("render_all", { settings: store.settings }),
  show: async (grid) => {
    await show(grid);
    await attempt(refreshSource);
  },
  seek: () => void render(),
});

const webcam: Webcam = new Webcam($("#camera-bar"), {
  settings: () => store.settings,
  show: async (grid, ms) => {
    await show(grid, ms);
    await refreshSource();
  },
  stopped: () => {
    $("#webcam").classList.remove("active");
    sourceKey = "";
    void render();
  },
  error: (message) => status(message, true),
});

const ui: Ui = { store, fonts: [store.settings.layout.fontFamily], fontStyles: [["400", "Regular"]], textInfo: "", patternPanel: () => patterns.panel(), rebuild: () => (syncSidebar = buildSidebar($("#sidebar"), ui)) };
const patterns: PatternEditor = new PatternEditor(store, $("#stage"), () => {
  // The split view would cover what is being drawn.
  if (patterns.editing) {
    compare.enabled = false;
    $<HTMLInputElement>("#compare").checked = false;
    void attempt(refreshSource);
  }
  ui.rebuild();
});
let syncSidebar = buildSidebar($("#sidebar"), ui);

let styledFamily = "";
async function refreshFontStyles() {
  const family = store.settings.layout.fontFamily;
  if (family === styledFamily) return;
  styledFamily = family;
  const styles = await invoke<{ id: string; label: string }[]>("font_styles", { family });
  ui.fontStyles = styles.length ? styles.map((s) => [s.id, s.label]) : [["400", "Regular"]];
  ui.rebuild();
}

let lastSettings = JSON.stringify(store.settings);
store.subscribe(() => {
  syncSidebar();
  patterns.sync(store.settings);
  $<HTMLButtonElement>("#undo").disabled = !store.canUndo;
  $<HTMLButtonElement>("#redo").disabled = !store.canRedo;
  const now = JSON.stringify(store.settings);
  if (now === lastSettings) return;
  lastSettings = now;
  webcam.retune();
  void attempt(refreshFontStyles);
  playback.invalidate();
  void render();
});

function history(step: "undo" | "redo") {
  store[step]();
  ui.rebuild();
  patterns.sync(store.settings);
}

function setImage(info: ImageInfo) {
  webcam.stop();
  hasImage = true;
  sourceKey = "";
  // A crop belongs to the previous picture.
  store.reset("geometry.crop");
  playback.load(info.delaysMs);
  preview.fit();
  if (info.truncated) status("Only the first 300 GIF frames were loaded", true);
  void render();
}

const openImage = (path: string) => attempt(async () => {
  status("Loading…");
  setImage(await invoke<ImageInfo>("open_image", { path }));
});

function setTextInfo(info: TextInfo, name: string) {
  ui.textInfo = `${name}: ${info.words} words. “${info.preview}…”`;
  ui.rebuild();
  playback.invalidate();
  void render();
}

const openText = (path: string) => attempt(async () => {
  setTextInfo(await invoke<TextInfo>("load_text", { path }), path.split("/").pop()!);
  localStorage.setItem(TEXT_KEY, path);
});

async function pick(filters: { name: string; extensions: string[] }[], use: (path: string) => unknown) {
  const path = await open({ filters, multiple: false, directory: false });
  if (path) await use(path);
}

$("#open-image").onclick = () => attempt(() => pick([{ name: "Images", extensions: IMAGE_TYPES }], openImage));
$("#open-text").onclick = () => attempt(() => pick([], async (path) => {
  await openText(path);
  store.change("style.mode", "calligram");
}));

$("#webcam").onclick = () => {
  if (webcam.running) return webcam.stop();
  playback.load([0]);
  hasImage = true;
  $("#webcam").classList.add("active");
  status("Starting camera…");
  void webcam.start();
};

$("#undo").onclick = () => history("undo");
$("#redo").onclick = () => history("redo");
addEventListener("keydown", (e) => {
  if (!(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== "z") return;
  e.preventDefault();
  history(e.shiftKey ? "redo" : "undo");
});

$<HTMLInputElement>("#compare").onchange = (e) => {
  compare.enabled = (e.target as HTMLInputElement).checked;
  compare.apply();
  void attempt(refreshSource);
};

$("#crop").onclick = () => attempt(async () => {
  if (!hasImage) return status("Open an image first", true);
  if (!$("#crop-editor").hidden) return;
  webcam.stop();
  playback.stop();
  const url = await invoke<string>("source_preview", { settings: store.settings, cropped: false, frame: playback.frame });
  $("#viewport").hidden = true;
  openCrop($("#crop-editor"), url, store.settings.geometry.crop, (rect) => {
    $("#viewport").hidden = false;
    if (rect) store.change("geometry.crop", rect);
    preview.draw();
  });
});

$("#zoom-fit").onclick = () => preview.fit();
$("#copy").onclick = () => attempt(async () => {
  if (!preview.grid) return status("Nothing to copy yet", true);
  await navigator.clipboard.writeText(preview.text());
  status("Copied text to the clipboard");
});

$("#export").onclick = () => attempt(async () => {
  if (!hasImage) return status("Open an image first", true);
  webcam.stop();
  const format = $<HTMLSelectElement>("#export-format").value;
  const extension = format === "ansi" ? "ans" : format;
  const path = await save({ defaultPath: `ascii-art.${extension}`, filters: [{ name: format.toUpperCase(), extensions: [extension] }] });
  if (!path) return;
  status("Exporting…");
  await invoke("export", {
    format, path, settings: store.settings, frame: playback.frame,
    scale: Number($<HTMLSelectElement>("#export-scale").value), fps: playback.fps,
  });
  status(`Saved ${path}`);
});

async function start() {
  $<HTMLButtonElement>("#undo").disabled = true;
  $<HTMLButtonElement>("#redo").disabled = true;

  await getCurrentWebview().onDragDropEvent(({ payload }) => {
    document.body.classList.toggle("dropping", payload.type === "enter" || payload.type === "over");
    if (payload.type !== "drop") return;
    for (const path of payload.paths) {
      const extension = path.split(".").pop()!.toLowerCase();
      if (IMAGE_TYPES.includes(extension)) void openImage(path);
      else void openText(path);
    }
  });

  setTextInfo(await invoke<TextInfo>("set_text", { text: SAMPLE_TEXT }), "Sample text");
  const saved = localStorage.getItem(TEXT_KEY);
  // A moved or deleted file just leaves the sample text in place.
  if (saved) await invoke<TextInfo>("load_text", { path: saved }).then((i) => setTextInfo(i, saved.split("/").pop()!), () => {});

  ui.fonts = await invoke<string[]>("list_fonts");
  ui.rebuild();
  await refreshFontStyles();
}

void attempt(start);
