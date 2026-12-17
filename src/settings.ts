/** Mirrors `src-tauri/src/settings.rs`. */
export const BUNDLED_FONT = "JetBrains Mono";

export interface Shape {
  kind: "brush" | "divider" | "area";
  /** Fractions of the picture. */
  points: [number, number][];
  smooth: boolean;
  width: number;
  copies: number;
  spacing: number;
  direction: number;
  rotate: number;
  mirrorX: boolean;
  mirrorY: boolean;
}

export const defaults = {
  geometry: { crop: { x: 0, y: 0, w: 1, h: 1 }, rotate: 0, flipH: false, flipV: false },
  adjust: { saturation: 1, hue: 0, posterize: 0, luma: "perceptual" },
  filter: { denoise: 0, blur: 0, sharpenAmount: 0, sharpenRadius: 2 },
  tone: {
    brightness: 0, exposure: 0, contrast: 1, gamma: 1, black: 0, mid: 1, white: 1,
    shadows: 0, highlights: 0, curve: [[0, 0], [1, 1]] as [number, number][], invert: false, autoLevel: false,
  },
  layout: { columns: 120, aspect: 0, fontFamily: BUNDLED_FONT, fontStyle: "400", fontSize: 14, letterSpacing: 0, lineHeight: 1.2 },
  style: {
    mode: "ramp", charset: " .:-=+*#%@", dither: "none", ditherStrength: 1, brailleThreshold: 0.5,
    edgeThreshold: 0.25, edgeBlur: 0.8, edgesOnly: false, matchSet: "ascii", matchStructure: 0.7,
  },
  calligram: {
    source: "auto", threshold: 0.5, tolerance: 0.12, invert: false, grow: 0, outline: false, outlineWidth: 2,
    keepWords: true, case: "asis", repeat: true, separator: " ", continuous: false, fade: 0, bold: 0,
  },
  color: { mode: "theme", fg: "#4cf08a", bg: "#0a0f0a", stops: ["#440154", "#21918c", "#fde725"], satBoost: 1, quantize: 0, hideFaint: 16 },
  blend: {
    pattern: "off", size: 0.14, ratio: 0.5, angle: 45, phase: 0, amplitude: 0.6, wavelength: 0.5, arms: 2,
    centerX: 0.5, centerY: 0.5, softness: 0, lineWidth: 0, lineColor: "#ffffff", swap: false, shapes: [] as Shape[],
  },
};

export type Settings = typeof defaults;

export interface Grid {
  cols: number;
  rows: number;
  chars: string;
  fg: string;
  /** Outline per character in thousandths of an em, as base64 bytes. */
  bold: string | null;
  cellBg: string | null;
  bg: [number, number, number];
}

export const clone = <T>(v: T): T => structuredClone(v);

export function getPath(obj: unknown, path: string): any {
  return path.split(".").reduce((o: any, k) => o?.[k], obj);
}

export function setPath(obj: unknown, path: string, value: unknown) {
  const keys = path.split(".");
  const last = keys.pop()!;
  keys.reduce((o: any, k) => o[k], obj as any)[last] = value;
}

/** Overlay `patch` on `base`, keeping base values for anything missing or of the wrong type. */
export function merge<T>(base: T, patch: unknown): T {
  if (Array.isArray(base)) return (Array.isArray(patch) ? clone(patch) : clone(base)) as T;
  if (typeof base === "object" && base !== null) {
    const p = (typeof patch === "object" && patch !== null ? patch : {}) as Record<string, unknown>;
    return Object.fromEntries(Object.entries(base).map(([k, v]) => [k, merge(v, p[k])])) as T;
  }
  return typeof patch === typeof base ? (patch as T) : base;
}
