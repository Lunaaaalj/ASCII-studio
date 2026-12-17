import { clone, defaults, merge, type Settings } from "./settings";

type Look = {
  style?: Partial<Settings["style"]>; tone?: Partial<Settings["tone"]>; color?: Partial<Settings["color"]>;
  calligram?: Partial<Settings["calligram"]>; layout?: Partial<Settings["layout"]>;
};

export const RAMPS: Record<string, string> = {
  Standard: " .:-=+*#%@",
  "Detailed (70)": " .'`^\",:;Il!i><~+_-?][}{1)(|\\/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$",
  Blocks: " ░▒▓█",
  Binary: " 01",
  Dots: " ·•●",
  Minimal: " .#",
};

export const THEMES: Record<string, { fg: string; bg: string }> = {
  "Terminal green": { fg: "#4cf08a", bg: "#0a0f0a" },
  "Amber CRT": { fg: "#ffb000", bg: "#140d00" },
  "Paper": { fg: "#1a1a1a", bg: "#f6f1e3" },
  "White on black": { fg: "#f2f2f2", bg: "#000000" },
  "Solarized": { fg: "#93a1a1", bg: "#002b36" },
  "Blueprint": { fg: "#dbe9ff", bg: "#123a73" },
  "Graphite": { fg: "#dedede", bg: "#0f0f0f" },
};

export const GRADIENTS: Record<string, string[]> = {
  Viridis: ["#440154", "#3b528b", "#21918c", "#5ec962", "#fde725"],
  Magma: ["#000004", "#51127c", "#b73779", "#fc8961", "#fcfdbf"],
  Sunset: ["#2d1b69", "#a23b72", "#f18f01", "#ffe66d"],
  Ice: ["#0b1d3a", "#1f6f8b", "#99e1d9", "#ffffff"],
  Neon: ["#ff00c8", "#7a5cff", "#00e5ff"],
};

export const LOOKS: Record<string, Look> = {
  Matrix: { style: { mode: "ramp", charset: " .:=01", dither: "none" }, tone: { contrast: 1.4, gamma: 0.8 }, color: { mode: "theme", ...THEMES["Terminal green"] } },
  Newspaper: { style: { mode: "braille", dither: "bayer4" }, tone: { autoLevel: true }, color: { mode: "theme", ...THEMES.Paper } },
  Neon: { style: { mode: "edges", edgesOnly: true, edgeThreshold: 0.18 }, color: { mode: "gradient", stops: GRADIENTS.Neon, bg: "#07040f" } },
  Blueprint: { style: { mode: "edges", edgesOnly: true }, color: { mode: "theme", ...THEMES.Blueprint } },
  Typewriter: { style: { mode: "match", matchSet: "ascii" }, color: { mode: "theme", ...THEMES.Paper } },
  "Full color": { style: { mode: "halfblock" }, color: { mode: "source", bg: "#000000", satBoost: 1.2 } },
  // The pictures on the blog: a page of text where tone is how bold and how faint each letter is.
  Graphite: {
    style: { mode: "calligram" },
    calligram: { keepWords: false, separator: "·", continuous: true, fade: 1, bold: 0.075, tolerance: 0.1 },
    tone: { autoLevel: true, contrast: 1.5 },
    color: { mode: "theme", ...THEMES.Graphite },
    layout: { fontFamily: "Xanh Mono", fontStyle: "400", letterSpacing: 1, lineHeight: 1.1 },
  },
};

/**
 * A look replaces style, tone and colour. Geometry and filters are left alone, and so are the
 * calligram and layout settings unless the look names them. A font that is not installed is skipped.
 */
export function applyLook(s: Settings, look: Look, fonts: string[]): Settings {
  const layout = merge(s.layout, { ...s.layout, ...look.layout });
  if (!fonts.includes(layout.fontFamily)) Object.assign(layout, { fontFamily: s.layout.fontFamily, fontStyle: s.layout.fontStyle });
  return {
    ...clone(s),
    layout,
    calligram: look.calligram ? merge(defaults.calligram, look.calligram) : clone(s.calligram),
    style: merge(clone(defaults.style), { ...defaults.style, ...look.style }),
    tone: merge(clone(defaults.tone), { ...defaults.tone, ...look.tone }),
    color: merge(clone(defaults.color), { ...defaults.color, ...look.color }),
  };
}

export function randomLook(): Look {
  const pick = <T>(list: T[]) => list[Math.floor(Math.random() * list.length)];
  const between = (lo: number, hi: number) => Math.round((lo + Math.random() * (hi - lo)) * 100) / 100;
  const color: Look["color"] = pick([
    { mode: "theme", ...pick(Object.values(THEMES)) },
    { mode: "gradient", stops: pick(Object.values(GRADIENTS)), bg: "#08080c" },
    { mode: "source", bg: pick(["#000000", "#f6f1e3"]), satBoost: between(0.8, 1.8) },
  ]);
  return {
    style: {
      mode: pick(["ramp", "braille", "halfblock", "edges", "match"]),
      charset: pick(Object.values(RAMPS)),
      dither: pick(["none", "none", "floyd", "atkinson", "bayer4"]),
      edgesOnly: Math.random() < 0.3,
    },
    tone: { contrast: between(0.9, 1.6), gamma: between(0.8, 1.3), autoLevel: true },
    color,
  };
}

const KEY = "ascii-studio.presets";

export function userPresets(): Record<string, Settings> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}");
  } catch {
    return {};
  }
}

export function saveUserPreset(name: string, s: Settings | null) {
  const all = userPresets();
  if (s) all[name] = s;
  else delete all[name];
  localStorage.setItem(KEY, JSON.stringify(all));
}
