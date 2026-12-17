import type { Store } from "../history";
import { el } from "./dom";

type Point = [number, number];
const W = 260;
const H = 170;

/** Fritsch–Carlson interpolation, matching `preprocess/tone.rs`. */
export function curveAt(p: Point[], x: number): number {
  const n = p.length;
  if (x <= p[0][0]) return p[0][1];
  if (x >= p[n - 1][0]) return p[n - 1][1];
  const d = p.slice(1).map((q, i) => (q[1] - p[i][1]) / (q[0] - p[i][0]));
  const m = p.map((_, i) => (i === 0 ? d[0] : i === n - 1 ? d[n - 2] : d[i - 1] * d[i] <= 0 ? 0 : (d[i - 1] + d[i]) / 2));
  d.forEach((slope, i) => {
    if (slope === 0) {
      m[i] = m[i + 1] = 0;
      return;
    }
    const s = (m[i] / slope) ** 2 + (m[i + 1] / slope) ** 2;
    if (s > 9) {
      const k = 3 / Math.sqrt(s);
      m[i] *= k;
      m[i + 1] *= k;
    }
  });
  let i = n - 2;
  while (p[i][0] > x) i--;
  const h = p[i + 1][0] - p[i][0];
  const t = (x - p[i][0]) / h;
  const y =
    (2 * t ** 3 - 3 * t ** 2 + 1) * p[i][1] + (t ** 3 - 2 * t ** 2 + t) * h * m[i] +
    (-2 * t ** 3 + 3 * t ** 2) * p[i + 1][1] + (t ** 3 - t ** 2) * h * m[i + 1];
  return Math.min(1, Math.max(0, y));
}

/** Click to add a point, drag to move it, double-click to remove it. */
export function curveEditor(store: Store): HTMLElement {
  const canvas = el("canvas", { className: "curve", width: W, height: H, title: "Click to add, drag to move, double-click to remove" });
  const points = () => store.settings.tone.curve;

  const draw = () => {
    const g = canvas.getContext("2d")!;
    g.clearRect(0, 0, W, H);
    g.strokeStyle = "#2a2f39";
    g.beginPath();
    for (let i = 1; i < 4; i++) {
      g.moveTo((W * i) / 4, 0); g.lineTo((W * i) / 4, H);
      g.moveTo(0, (H * i) / 4); g.lineTo(W, (H * i) / 4);
    }
    g.stroke();
    g.strokeStyle = g.fillStyle = "#5cc8a8";
    g.lineWidth = 2;
    g.beginPath();
    for (let x = 0; x <= W; x += 2) g.lineTo(x, H - curveAt(points(), x / W) * H);
    g.stroke();
    for (const [x, y] of points()) {
      g.beginPath();
      g.arc(x * W, H - y * H, 4, 0, Math.PI * 2);
      g.fill();
    }
  };

  const at = (e: MouseEvent): Point => {
    const r = canvas.getBoundingClientRect();
    const clamp = (v: number) => Math.min(1, Math.max(0, v));
    return [clamp((e.clientX - r.left) / r.width), clamp(1 - (e.clientY - r.top) / r.height)];
  };
  const hit = ([x, y]: Point) => points().findIndex(([px, py]) => Math.hypot((px - x) * W, (py - y) * H) < 9);

  let dragging = -1;
  canvas.onpointerdown = (e) => {
    const p = at(e);
    dragging = hit(p);
    if (dragging < 0) {
      const next = [...points(), p].sort((a, b) => a[0] - b[0]);
      dragging = next.indexOf(p);
      store.set("tone.curve", next);
    }
    canvas.setPointerCapture(e.pointerId);
    draw();
  };
  canvas.onpointermove = (e) => {
    if (dragging < 0) return;
    const next = points().map((q) => [...q] as Point);
    let [x, y] = at(e);
    const last = next.length - 1;
    // End points keep their x; inner points cannot pass their neighbours.
    if (dragging === 0 || dragging === last) x = next[dragging][0];
    else x = Math.min(next[dragging + 1][0] - 0.01, Math.max(next[dragging - 1][0] + 0.01, x));
    next[dragging] = [x, y];
    store.set("tone.curve", next);
    draw();
  };
  canvas.onpointerup = canvas.onpointercancel = () => {
    dragging = -1;
    store.commit();
  };
  canvas.ondblclick = (e) => {
    const i = hit(at(e));
    if (i > 0 && i < points().length - 1) {
      store.change("tone.curve", points().filter((_, k) => k !== i));
      draw();
    }
  };
  draw();
  return canvas;
}
