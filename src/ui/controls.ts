import type { Store } from "../history";
import { applyLook, GRADIENTS, LOOKS, randomLook, saveUserPreset, THEMES, userPresets } from "../presets";
import { BUNDLED_FONT, clone, getPath, merge, defaults, type Settings } from "../settings";
import { charsetEditor } from "./charset";
import { curveEditor } from "./curve";
import { el, select } from "./dom";

type When = (s: Settings) => boolean;
type Control = { label?: string; show?: When } & (
  | { kind: "slider"; path: string; min: number; max: number; step: number; zero?: string }
  | { kind: "toggle"; path: string }
  | { kind: "select"; path: string; options: [string, string][] | (() => [string, string][]) }
  | { kind: "color"; path: string }
  | { kind: "text"; path: string; maxLength?: number }
  | { kind: "custom"; build: (ui: Ui) => Node }
);
type Section = { title: string; open?: boolean; show?: When; controls: Control[] };

export interface Ui {
  store: Store;
  fonts: string[];
  /** Weights and italics of the current font family, as [id, label]. */
  fontStyles: [string, string][];
  patternPanel: () => Node;
  textInfo: string;
  rebuild: () => void;
}

const slider = (label: string, path: string, min: number, max: number, step: number, extra: { show?: When; zero?: string } = {}): Control =>
  ({ kind: "slider", label, path, min, max, step, ...extra });
const toggle = (label: string, path: string, show?: When): Control => ({ kind: "toggle", label, path, show });
const choice = (label: string, path: string, options: [string, string][] | (() => [string, string][]), show?: When): Control =>
  ({ kind: "select", label, path, options, show });

const mode = (...names: string[]): When => (s) => names.includes(s.style.mode);
const colorMode = (name: string): When => (s) => s.color.mode === name;
/** Shown while blending, optionally only for some patterns. */
const blend = (...patterns: string[]): When => (s) =>
  s.blend.pattern !== "off" && (patterns.length === 0 || patterns.includes(s.blend.pattern));

function sections(ui: Ui): Section[] {
  const { store } = ui;
  return [
    { title: "Looks", controls: [{ kind: "custom", build: looks }] },
    {
      title: "Style", open: true, controls: [
        choice("Style", "style.mode", [["ramp", "Density ramp"], ["braille", "Braille"], ["halfblock", "Half blocks"], ["edges", "Edges / line art"], ["match", "Font matched"], ["calligram", "Calligram"]]),
        { kind: "custom", show: mode("ramp", "edges"), build: () => charsetEditor(store) },
        choice("Glyph set", "style.matchSet", [["ascii", "ASCII"], ["extended", "Extended"], ["custom", "Custom"]], mode("match")),
        { kind: "custom", show: (s) => s.style.mode === "match" && s.style.matchSet === "custom", build: () => charsetEditor(store) },
        slider("Structure", "style.matchStructure", 0, 1, 0.05, { show: mode("match") }),
        choice("Dither", "style.dither", [["none", "None"], ["floyd", "Floyd–Steinberg"], ["atkinson", "Atkinson"], ["bayer4", "Bayer 4×4"], ["bayer8", "Bayer 8×8"]], mode("ramp", "braille")),
        slider("Dither amount", "style.ditherStrength", 0, 1, 0.05, { show: (s) => ["ramp", "braille"].includes(s.style.mode) && s.style.dither !== "none" }),
        slider("Threshold", "style.brailleThreshold", 0.05, 0.95, 0.01, { show: mode("braille") }),
        slider("Edge threshold", "style.edgeThreshold", 0.02, 1, 0.01, { show: mode("edges") }),
        slider("Edge smoothing", "style.edgeBlur", 0, 3, 0.1, { show: mode("edges") }),
        toggle("Edges only", "style.edgesOnly", mode("edges")),
      ],
    },
    {
      title: "Calligram", open: true, show: mode("calligram"), controls: [
        { kind: "custom", build: () => el("p", { className: "note" }, ui.textInfo) },
        choice("Shape from", "calligram.source", [["auto", "Auto detect"], ["alpha", "Transparency"], ["luma", "Dark areas"]]),
        slider("Tolerance", "calligram.tolerance", 0, 0.8, 0.01, { show: (s) => s.calligram.source === "auto" }),
        slider("Threshold", "calligram.threshold", 0, 1, 0.01, { show: (s) => s.calligram.source !== "auto" }),
        toggle("Invert shape", "calligram.invert"),
        slider("Grow / shrink", "calligram.grow", -6, 6, 1),
        toggle("Outline only", "calligram.outline"),
        slider("Outline width", "calligram.outlineWidth", 1, 8, 1, { show: (s) => s.calligram.outline }),
        toggle("Text behind gaps", "calligram.continuous"),
        toggle("Keep words", "calligram.keepWords", (s) => !s.calligram.continuous),
        slider("Fade by tone", "calligram.fade", 0, 1, 0.05, { zero: "off" }),
        slider("Bold by tone", "calligram.bold", 0, 0.15, 0.005, { zero: "off" }),
        choice("Case", "calligram.case", [["asis", "As written"], ["upper", "UPPER"], ["lower", "lower"], ["density", "By darkness"]]),
        toggle("Repeat text", "calligram.repeat"),
        { kind: "text", label: "Separator", path: "calligram.separator", maxLength: 1 },
      ],
    },
    {
      title: "Blend photo + ASCII", open: true, controls: [
        choice("Pattern", "blend.pattern", [["off", "Off"], ["lines", "Lines"], ["waves", "Waves"], ["circles", "Circles"], ["spiral", "Spiral"], ["rays", "Rays"], ["custom", "My own pattern"]]),
        { kind: "custom", show: blend("custom"), build: () => ui.patternPanel() },
        slider("Band size", "blend.size", 0.02, 0.6, 0.01, { show: blend("lines", "waves", "circles", "spiral") }),
        slider("Arms / rays", "blend.arms", 1, 32, 1, { show: blend("spiral", "rays") }),
        slider("Photo share", "blend.ratio", 0, 1, 0.01, { show: blend("lines", "waves", "circles", "spiral", "rays") }),
        slider("Angle", "blend.angle", 0, 180, 1, { show: blend("lines", "waves", "rays", "spiral") }),
        slider("Shift", "blend.phase", 0, 1, 0.01, { show: blend("lines", "waves", "circles", "spiral", "rays") }),
        slider("Wave height", "blend.amplitude", 0, 2, 0.05, { show: blend("waves") }),
        slider("Wave length", "blend.wavelength", 0.05, 2, 0.01, { show: blend("waves") }),
        slider("Center X", "blend.centerX", 0, 1, 0.01, { show: blend("circles", "spiral", "rays") }),
        slider("Center Y", "blend.centerY", 0, 1, 0.01, { show: blend("circles", "spiral", "rays") }),
        slider("Soft edges", "blend.softness", 0, 0.5, 0.01, { show: blend() }),
        slider("Outline", "blend.lineWidth", 0, 20, 0.5, { show: blend(), zero: "off" }),
        { kind: "color", label: "Outline color", path: "blend.lineColor", show: blend() },
        toggle("Swap sides", "blend.swap", blend()),
      ],
    },
    {
      title: "Size & font", open: true, controls: [
        slider("Columns", "layout.columns", 20, 400, 1),
        choice("Font", "layout.fontFamily", () => ui.fonts.map((f) => [f, f === BUNDLED_FONT ? `${f} (bundled)` : f])),
        choice("Font style", "layout.fontStyle", () => ui.fontStyles),
        slider("Font size", "layout.fontSize", 6, 32, 1),
        slider("Letter spacing", "layout.letterSpacing", -2, 10, 0.5),
        slider("Line height", "layout.lineHeight", 0.8, 2, 0.05),
        slider("Cell aspect", "layout.aspect", 0, 1.5, 0.01, { zero: "auto" }),
      ],
    },
    {
      title: "Tone", open: true, controls: [
        toggle("Auto level", "tone.autoLevel"),
        toggle("Invert", "tone.invert"),
        slider("Exposure", "tone.exposure", -3, 3, 0.05),
        slider("Brightness", "tone.brightness", -1, 1, 0.01),
        slider("Contrast", "tone.contrast", 0, 3, 0.05),
        slider("Gamma", "tone.gamma", 0.2, 3, 0.05),
        slider("Shadows", "tone.shadows", -1, 1, 0.05),
        slider("Highlights", "tone.highlights", -1, 1, 0.05),
        slider("Black point", "tone.black", 0, 0.9, 0.01),
        slider("Midpoint", "tone.mid", 0.2, 3, 0.05),
        slider("White point", "tone.white", 0.1, 1, 0.01),
        { kind: "custom", label: "Curve", build: () => el("div", {}, curveEditor(store), el("button", { onclick: () => { store.reset("tone.curve"); ui.rebuild(); } }, "Reset curve")) },
      ],
    },
    {
      title: "Color", open: true, controls: [
        choice("Mode", "color.mode", [["theme", "Two-tone"], ["source", "Source colors"], ["gradient", "Gradient"]]),
        { kind: "custom", show: colorMode("theme"), build: () => palette(ui, "Theme", THEMES, (t) => ({ ...store.settings.color, ...t })) },
        { kind: "color", label: "Text", path: "color.fg", show: colorMode("theme") },
        { kind: "custom", show: colorMode("gradient"), build: () => palette(ui, "Gradient", GRADIENTS, (stops) => ({ ...store.settings.color, stops: [...stops] })) },
        { kind: "custom", show: colorMode("gradient"), build: stopsEditor },
        slider("Saturation", "color.satBoost", 0, 3, 0.05, { show: colorMode("source") }),
        { kind: "color", label: "Background", path: "color.bg" },
        slider("Hide faint", "color.hideFaint", 0, 64, 1, { zero: "off" }),
        { kind: "custom", build: () => quantize(ui) },
      ],
    },
    {
      title: "Geometry", controls: [
        slider("Rotate", "geometry.rotate", -180, 180, 1),
        { kind: "custom", build: () => el("div", { className: "buttons" },
          ...([["⟲ 90°", -90], ["⟳ 90°", 90]] as const).map(([label, by]) => el("button", { onclick: () => {
            const turned = ((store.settings.geometry.rotate + by + 540) % 360) - 180;
            store.change("geometry.rotate", turned);
            ui.rebuild();
          } }, label)),
          el("button", { onclick: () => { store.reset("geometry.crop"); } }, "Clear crop")) },
        toggle("Flip horizontal", "geometry.flipH"),
        toggle("Flip vertical", "geometry.flipV"),
      ],
    },
    {
      title: "Image filters", controls: [
        slider("Saturation", "adjust.saturation", 0, 3, 0.05),
        slider("Hue", "adjust.hue", -180, 180, 1),
        slider("Posterize", "adjust.posterize", 0, 32, 1, { zero: "off" }),
        choice("Luma from", "adjust.luma", [["perceptual", "Perceptual"], ["average", "Average"], ["r", "Red"], ["g", "Green"], ["b", "Blue"]]),
        slider("Denoise", "filter.denoise", 0, 3, 1),
        slider("Blur", "filter.blur", 0, 10, 0.1),
        slider("Sharpen", "filter.sharpenAmount", 0, 4, 0.1),
        slider("Sharpen radius", "filter.sharpenRadius", 0.5, 10, 0.5),
      ],
    },
  ];
}

function palette<T>(ui: Ui, label: string, items: Record<string, T>, apply: (item: T) => Settings["color"]) {
  const pick = select([["", "Choose…"], ...Object.keys(items).map((k) => [k, k] as [string, string])], "", (name) => {
    if (!name) return;
    ui.store.change("color", apply(items[name]));
    ui.rebuild();
  });
  return el("div", { className: "row" }, el("label", {}, label), pick);
}

function stopsEditor(ui: Ui) {
  const { store } = ui;
  const stops = store.settings.color.stops;
  const inputs = stops.map((value, i) => el("input", {
    type: "color", value, ariaLabel: `Gradient stop ${i + 1}`,
    oninput: (e: Event) => store.set(`color.stops.${i}`, (e.target as HTMLInputElement).value),
    onchange: () => store.commit(),
  }));
  const resize = (next: string[]) => { store.change("color.stops", next); ui.rebuild(); };
  return el("div", { className: "buttons" }, ...inputs,
    el("button", { onclick: () => resize([...stops, "#ffffff"]), disabled: stops.length >= 8 }, "+"),
    el("button", { onclick: () => resize(stops.slice(0, -1)), disabled: stops.length <= 2 }, "−"),
    el("button", { onclick: () => { store.reset("color.stops"); ui.rebuild(); }, title: "Reset gradient" }, "↺"));
}

function quantize(ui: Ui) {
  const pick = select([["0", "True color"], ["256", "256 colors"], ["16", "16 colors"]], String(ui.store.settings.color.quantize),
    (v) => ui.store.change("color.quantize", Number(v)));
  return el("div", { className: "row" }, el("label", {}, "Palette"), pick);
}

function looks(ui: Ui) {
  const { store } = ui;
  const use = (next: Settings) => { store.replace(next); ui.rebuild(); };
  const builtIn = Object.entries(LOOKS).map(([name, look]) => el("button", { onclick: () => use(applyLook(store.settings, look, ui.fonts)) }, name));
  const saved = userPresets();
  const name = el("input", { type: "text", placeholder: "Preset name", ariaLabel: "Preset name" });
  const list = select([["", "My presets…"], ...Object.keys(saved).map((k) => [k, k] as [string, string])], "", (k) => {
    if (!k) return;
    name.value = k;
    store.replace(merge(defaults, saved[k]));
    ui.rebuild();
    ui.store.commit();
  });
  return el("div", { className: "section" },
    el("div", { className: "buttons" }, ...builtIn),
    el("div", { className: "buttons" },
      el("button", { onclick: () => use(applyLook(store.settings, randomLook(), ui.fonts)) }, "Randomize"),
      el("button", { onclick: () => use(clone(defaults)) }, "Reset all")),
    el("div", { className: "buttons" }, list, name,
      el("button", { onclick: () => { const n = name.value.trim(); if (n) { saveUserPreset(n, store.settings); ui.rebuild(); } } }, "Save"),
      el("button", { onclick: () => { saveUserPreset(name.value.trim(), null); ui.rebuild(); } }, "Delete")));
}

/** Builds the sidebar and returns a function that syncs it with the settings. */
export function buildSidebar(root: HTMLElement, ui: Ui): () => void {
  const { store } = ui;
  const open = new Map<string, boolean>();
  root.querySelectorAll("details").forEach((d) => open.set(d.dataset.title!, d.open));
  const scroll = root.scrollTop;
  const updaters: (() => void)[] = [];

  const build = (c: Control): HTMLElement => {
    if (c.kind === "custom") {
      const node = c.build(ui);
      return el("div", {}, ...(c.label ? [el("p", { className: "note" }, c.label)] : []), node);
    }
    const value = () => getPath(store.settings, c.path);
    let input: HTMLInputElement | HTMLSelectElement;
    const output = el("output");
    let sync: () => void;
    if (c.kind === "select") {
      const options = typeof c.options === "function" ? c.options() : c.options;
      input = select(options, value(), (v) => store.change(c.path, v));
      sync = () => {
        input.value = value();
        // A font without the chosen weight shows Regular; the setting is kept for other fonts.
        const select = input as HTMLSelectElement;
        if (select.selectedIndex < 0) select.value = "400";
        if (select.selectedIndex < 0) select.selectedIndex = 0;
      };
    } else if (c.kind === "toggle") {
      const box = el("input", { type: "checkbox" });
      box.onchange = () => store.change(c.path, box.checked);
      input = box;
      sync = () => { box.checked = value(); };
    } else {
      const field = el("input", { type: c.kind === "slider" ? "range" : c.kind });
      if (c.kind === "slider") Object.assign(field, { min: String(c.min), max: String(c.max), step: String(c.step) });
      if (c.kind === "text") field.maxLength = c.maxLength ?? 1000;
      field.oninput = () => store.set(c.path, c.kind === "slider" ? Number(field.value) : field.value);
      field.onchange = () => store.commit();
      input = field;
      sync = () => {
        const v = value();
        if (field.value !== String(v)) field.value = String(v);
        if (c.kind === "slider") output.textContent = v === 0 && c.zero ? c.zero : String(Math.round(v * 1000) / 1000);
      };
    }
    input.id = `c-${c.path}`;
    updaters.push(sync);
    const reset = el("button", { className: "reset", title: `Reset ${c.label}`, onclick: () => store.reset(c.path) }, "↺");
    const row = el("div", { className: "row" }, el("label", { htmlFor: input.id }, c.label ?? ""), input);
    if (c.kind === "slider") row.append(output);
    reset.style.gridColumn = "4";
    row.append(reset);
    return row;
  };

  root.replaceChildren(...sections(ui).map((section) => {
    const details = el("details", { open: open.get(section.title) ?? section.open ?? false }, el("summary", {}, section.title));
    details.dataset.title = section.title;
    const body = el("div", { className: "section" });
    for (const c of section.controls) {
      const node = build(c);
      body.append(node);
      if (c.show) updaters.push(() => { node.hidden = !c.show!(store.settings); });
    }
    details.append(body);
    if (section.show) updaters.push(() => { details.hidden = !section.show!(store.settings); });
    return details;
  }));
  root.scrollTop = scroll;

  const update = () => updaters.forEach((fn) => fn());
  update();
  return update;
}
