import { invoke } from "@tauri-apps/api/core";
import type { Grid, Settings } from "../settings";

/** Dot bit for each [row][column], as in `styles/blocks.rs`. */
const BRAILLE = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
const MAX_PIXELS = 24_000_000;

const bytes = (b64: string) => Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
/** What goes before and after the size in a canvas `font` string. */
type Face = { prefix: string; family: string };
const faces = new Map<string, Promise<Face>>();

/** Loads the same font file Rust rasterises with, falling back to the installed family name. */
function loadFont(family: string, style: string): Promise<Face> {
  const key = `${family} ${style}`;
  let face = faces.get(key);
  if (!face) {
    face = (async () => {
      const name = `art ${key}`;
      try {
        const source = await invoke<ArrayBuffer>("font_bytes", { family, style });
        document.fonts.add(await new FontFace(name, source).load());
        return { prefix: "", family: `"${name}"` };
      } catch {
        const slant = style.endsWith("i") ? "italic " : "";
        return { prefix: `${slant}${parseInt(style) || 400} `, family: `"${family}", monospace` };
      }
    })();
    faces.set(key, face);
  }
  return face;
}

export class Preview {
  /** null means fit to the viewport. */
  zoom: number | null = null;
  grid: Grid | null = null;
  private layout!: Settings["layout"];
  private face: Face = { prefix: "", family: "monospace" };

  constructor(private canvas: HTMLCanvasElement, private viewport: HTMLElement, private onZoom: (z: number) => void) {
    new ResizeObserver(() => this.zoom === null && this.draw()).observe(viewport);
    viewport.addEventListener("wheel", (e) => {
      if (!e.metaKey && !e.ctrlKey) return;
      e.preventDefault();
      this.zoom = Math.min(8, Math.max(0.05, this.scale * Math.exp(-e.deltaY / 200)));
      this.draw();
    }, { passive: false });
  }

  private scale = 1;

  fit() {
    this.zoom = null;
    this.draw();
  }

  async show(grid: Grid, layout: Settings["layout"]) {
    this.face = await loadFont(layout.fontFamily, layout.fontStyle);
    this.grid = grid;
    this.layout = { ...layout };
    this.draw();
  }

  text(): string {
    if (!this.grid) return "";
    const chars = [...this.grid.chars];
    const lines = Array.from({ length: this.grid.rows }, (_, y) =>
      chars.slice(y * this.grid!.cols, (y + 1) * this.grid!.cols).join("").trimEnd());
    return lines.join("\n") + "\n";
  }

  draw() {
    const grid = this.grid;
    // Hidden behind the crop editor: there is no size to fit to.
    if (!grid || !this.viewport.clientWidth) return;
    const g = this.canvas.getContext("2d")!;
    const { fontSize, letterSpacing, lineHeight } = this.layout;
    const font = (size: number) => `${this.face.prefix}${size}px ${this.face.family}`;
    g.font = font(100);
    const cw = Math.max(1, (g.measureText("M").width / 100) * fontSize + letterSpacing);
    const ch = fontSize * lineHeight;
    const width = cw * grid.cols;
    const height = ch * grid.rows;

    const fit = Math.min((this.viewport.clientWidth - 32) / width, (this.viewport.clientHeight - 32) / height);
    this.scale = this.zoom ?? Math.max(0.01, fit);
    this.onZoom(this.scale);
    // Backing resolution follows the screen, capped so large zooms stay responsive.
    const res = Math.min(this.scale * devicePixelRatio, Math.sqrt(MAX_PIXELS / (width * height)));
    this.canvas.width = Math.ceil(width * res);
    this.canvas.height = Math.ceil(height * res);
    this.canvas.style.width = `${width * this.scale}px`;
    this.canvas.style.height = `${height * this.scale}px`;
    g.setTransform(this.canvas.width / width, 0, 0, this.canvas.height / height, 0, 0);

    const css = (r: number, gr: number, b: number) => `rgb(${r},${gr},${b})`;
    g.fillStyle = css(...grid.bg);
    g.fillRect(0, 0, width, height);
    g.font = font(fontSize);
    g.textAlign = "center";
    g.textBaseline = "alphabetic";
    const m = g.measureText("Mg");
    const ascent = m.fontBoundingBoxAscent;
    const baseline = (ch - ascent - m.fontBoundingBoxDescent) / 2 + ascent;

    const chars = [...grid.chars];
    const fg = bytes(grid.fg);
    const bold = grid.bold ? bytes(grid.bold) : null;
    g.lineJoin = "round";
    const bg = grid.cellBg ? bytes(grid.cellBg) : null;
    for (let i = 0; i < chars.length; i++) {
      const x = (i % grid.cols) * cw;
      const y = Math.floor(i / grid.cols) * ch;
      if (bg) {
        g.fillStyle = css(bg[i * 3], bg[i * 3 + 1], bg[i * 3 + 2]);
        g.fillRect(x, y, cw + 0.5, ch + 0.5);
      }
      const c = chars[i];
      if (c === " ") continue;
      g.fillStyle = css(fg[i * 3], fg[i * 3 + 1], fg[i * 3 + 2]);
      if (this.shape(g, c.codePointAt(0)!, x, y, cw, ch)) continue;
      g.fillText(c, x + cw / 2, y + baseline);
      if (!bold?.[i]) continue;
      g.strokeStyle = g.fillStyle;
      g.lineWidth = (bold[i] / 1000) * fontSize;
      g.strokeText(c, x + cw / 2, y + baseline);
    }
  }

  /** Blocks and Braille as shapes, matching `raster.rs`. */
  private shape(g: CanvasRenderingContext2D, code: number, x: number, y: number, w: number, h: number): boolean {
    const rect = (rx: number, ry: number, rw: number, rh: number) => g.fillRect(x + rx, y + ry, rw + 0.5, rh + 0.5);
    const shade = (a: number) => {
      g.globalAlpha = a;
      rect(0, 0, w, h);
      g.globalAlpha = 1;
    };
    switch (code) {
      case 0x2588: rect(0, 0, w, h); return true;
      case 0x2580: rect(0, 0, w, h / 2); return true;
      case 0x2584: rect(0, h / 2, w, h / 2); return true;
      case 0x258c: rect(0, 0, w / 2, h); return true;
      case 0x2590: rect(w / 2, 0, w / 2, h); return true;
      case 0x2591: shade(0.25); return true;
      case 0x2592: shade(0.5); return true;
      case 0x2593: shade(0.75); return true;
    }
    if (code < 0x2800 || code > 0x28ff) return false;
    const radius = Math.min(w / 4, h / 8) * 0.75;
    g.beginPath();
    BRAILLE.forEach((bits, row) => bits.forEach((bit, col) => {
      if (!(code & bit)) return;
      const cx = x + w * (0.25 + 0.5 * col);
      const cy = y + h * (0.125 + 0.25 * row);
      g.moveTo(cx + radius, cy);
      g.arc(cx, cy, radius, 0, Math.PI * 2);
    }));
    g.fill();
    return true;
  }
}
