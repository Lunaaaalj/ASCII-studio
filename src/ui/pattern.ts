import type { Store } from "../history";
import { clone, type Settings, type Shape } from "../settings";
import { el, select } from "./dom";

type Point = [number, number];
type Tool = "move" | "points" | "freehand";

const LIBRARY = "ascii-studio.patterns";
const NS = "http://www.w3.org/2000/svg";
const COLORS = { brush: "#ffd34d", divider: "#4dd2ff", area: "#ff6fb5" };

const newShape = (kind: Shape["kind"], points: Point[], smooth: boolean): Shape => ({
  kind, points, smooth, width: 40, copies: 1, spacing: 0.15, direction: 0, rotate: 0, mirrorX: false, mirrorY: false,
});

function library(): Record<string, Shape[]> {
  try {
    return JSON.parse(localStorage.getItem(LIBRARY) ?? "{}");
  } catch {
    return {};
  }
}

/** Ramer–Douglas–Peucker: keeps a freehand stroke's shape with far fewer points. */
function simplify(points: Point[], tolerance: number): Point[] {
  if (points.length < 3) return points;
  const [a, b] = [points[0], points[points.length - 1]];
  const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
  let worst = 0;
  let index = 0;
  points.forEach((p, i) => {
    const d = length
      ? Math.abs((b[0] - a[0]) * (a[1] - p[1]) - (a[0] - p[0]) * (b[1] - a[1])) / length
      : Math.hypot(p[0] - a[0], p[1] - a[1]);
    if (d > worst) [worst, index] = [d, i];
  });
  if (worst <= tolerance) return [a, b];
  return [...simplify(points.slice(0, index + 1), tolerance).slice(0, -1), ...simplify(points.slice(index), tolerance)];
}

/** SVG path through the points; smooth ones use the same Catmull–Rom curve as `pattern.rs`. */
function pathData(p: Point[], smooth: boolean, closed: boolean): string {
  const n = p.length;
  if (!n) return "";
  if (!smooth || n < 3) return `M${p.join("L")}${closed ? "Z" : ""}`;
  const at = (i: number) => p[closed ? (i + n) % n : Math.min(n - 1, Math.max(0, i))];
  let d = `M${p[0]}`;
  for (let i = 0; i < (closed ? n : n - 1); i++) {
    const [a, b, c, e] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
    d += `C${b[0] + (c[0] - a[0]) / 6},${b[1] + (c[1] - a[1]) / 6} ${c[0] - (e[0] - b[0]) / 6},${c[1] - (e[1] - b[1]) / 6} ${c}`;
  }
  return closed ? `${d}Z` : d;
}

/** Draws and edits the custom pattern directly over the preview. */
export class PatternEditor {
  editing = false;
  private tool: Tool = "points";
  private kind: Shape["kind"] = "brush";
  private selected = -1;
  private draft: Point[] = [];
  private stroking = false;
  private drag: { shape: number; point: number; from: Point; original: Point[] } | null = null;
  private svg = document.createElementNS(NS, "svg");

  constructor(private store: Store, stage: HTMLElement, private rebuild: () => void) {
    this.svg.id = "pattern-layer";
    stage.append(this.svg);
    new ResizeObserver(() => this.draw()).observe(stage);
    this.svg.addEventListener("pointerdown", (e) => this.down(e));
    this.svg.addEventListener("pointermove", (e) => this.move(e));
    this.svg.addEventListener("pointerup", () => this.up());
    this.svg.addEventListener("pointercancel", () => this.up());
    this.svg.addEventListener("dblclick", (e) => this.doubleClick(e));
    addEventListener("keydown", (e) => {
      const typing = /^(INPUT|SELECT|TEXTAREA)$/.test(document.activeElement?.tagName ?? "");
      if (!this.editing || typing) return;
      if (e.key === "Enter" && this.draft.length) this.finish();
      else if (e.key === "Escape") this.draft.length ? (this.draft = [], this.draw()) : this.setEditing(false);
      else if ((e.key === "Delete" || e.key === "Backspace") && this.selected >= 0) this.remove();
      else return;
      e.preventDefault();
    });
  }

  private get shapes(): Shape[] {
    return this.store.settings.blend.shapes;
  }

  setEditing(on: boolean) {
    if (!on) this.finish();
    this.editing = on;
    this.rebuild();
    this.draw();
  }

  /** Call after any settings change. */
  sync(s: Settings) {
    if (this.editing && s.blend.pattern !== "custom") {
      this.editing = false;
      this.draft = [];
    }
    if (this.selected >= s.blend.shapes.length) this.selected = -1;
    this.draw();
  }

  private commit(shapes: Shape[], selected = this.selected) {
    this.selected = selected;
    this.store.change("blend.shapes", shapes);
    this.rebuild();
    this.draw();
  }

  private add(shape: Shape) {
    this.commit([...this.shapes, shape], this.shapes.length);
  }

  private remove() {
    this.commit(this.shapes.filter((_, i) => i !== this.selected), -1);
  }

  private finish() {
    const points = this.draft;
    this.draft = [];
    if (points.length >= (this.kind === "area" ? 3 : 2)) this.add(newShape(this.kind, points, true));
    else this.draw();
  }

  // --- pointer handling: positions are stored as fractions of the picture ---

  private at(e: MouseEvent): Point {
    const r = this.svg.getBoundingClientRect();
    return [(e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height];
  }

  private pixels([x, y]: Point): Point {
    const r = this.svg.getBoundingClientRect();
    return [x * r.width, y * r.height];
  }

  private near(a: Point, b: Point, within = 9) {
    const [p, q] = [this.pixels(a), this.pixels(b)];
    return Math.hypot(p[0] - q[0], p[1] - q[1]) <= within;
  }

  private down(e: PointerEvent) {
    const p = this.at(e);
    try {
      this.svg.setPointerCapture(e.pointerId);
    } catch {
      // The pointer may already be gone.
    }
    if (this.tool === "freehand") {
      this.stroking = true;
      this.draft = [p];
    } else if (this.tool === "points") {
      // Clicking the first point closes a shape; a double-click's second press adds nothing.
      if (this.kind === "area" && this.draft.length > 2 && this.near(p, this.draft[0])) return this.finish();
      if (!this.draft.length || !this.near(p, this.draft[this.draft.length - 1], 4)) this.draft.push(p);
    } else {
      const target = e.target as SVGElement;
      const shape = Number(target.dataset.shape ?? -1);
      const point = Number(target.dataset.point ?? -1);
      if (shape >= 0 && point >= 0 && e.altKey) return this.removePoint(shape, point);
      const changed = shape !== this.selected;
      this.selected = shape;
      if (shape >= 0) this.drag = { shape, point, from: p, original: clone(this.shapes[shape].points) as Point[] };
      if (changed) this.rebuild();
    }
    this.draw();
  }

  private move(e: PointerEvent) {
    const p = this.at(e);
    if (this.stroking) {
      if (!this.near(p, this.draft[this.draft.length - 1], 3)) this.draft.push(p);
      this.draw();
    } else if (this.drag) {
      const { shape, point, from, original } = this.drag;
      const [dx, dy] = [p[0] - from[0], p[1] - from[1]];
      if (!dx && !dy) return;
      const next = clone(this.shapes);
      next[shape].points = original.map(([x, y], i) => (point < 0 || i === point ? [x + dx, y + dy] : [x, y]));
      this.store.set("blend.shapes", next);
    }
  }

  private up() {
    if (this.stroking) {
      this.stroking = false;
      // Simplify in screen pixels, so the tolerance matches what the user sees.
      const px = simplify(this.draft.map((p) => this.pixels(p)), 3);
      const r = this.svg.getBoundingClientRect();
      this.draft = px.map(([x, y]) => [x / r.width, y / r.height]);
      this.finish();
    }
    if (this.drag) {
      this.drag = null;
      this.store.commit();
    }
  }

  private removePoint(shape: number, point: number) {
    const next = clone(this.shapes);
    if (next[shape].points.length <= (next[shape].kind === "area" ? 3 : 2)) return;
    next[shape].points.splice(point, 1);
    this.commit(next);
  }

  private doubleClick(e: MouseEvent) {
    if (this.tool === "points") return this.finish();
    const index = Number((e.target as SVGElement).dataset.shape ?? -1);
    if (this.tool !== "move" || index < 0 || (e.target as SVGElement).dataset.point !== undefined) return;
    // Insert a point into the nearest segment.
    const p = this.pixels(this.at(e));
    const next = clone(this.shapes);
    const points = next[index].points as Point[];
    const count = next[index].kind === "area" ? points.length : points.length - 1;
    let best = 0;
    let bestDistance = Infinity;
    for (let i = 0; i < count; i++) {
      const a = this.pixels(points[i]);
      const b = this.pixels(points[(i + 1) % points.length]);
      const d = Math.hypot(p[0] - a[0], p[1] - a[1]) + Math.hypot(p[0] - b[0], p[1] - b[1]) - Math.hypot(a[0] - b[0], a[1] - b[1]);
      if (d < bestDistance) [best, bestDistance] = [i, d];
    }
    points.splice(best + 1, 0, this.at(e));
    this.commit(next, index);
  }

  private draw() {
    this.svg.style.display = this.editing ? "" : "none";
    this.svg.style.cursor = this.tool === "move" ? "default" : "crosshair";
    if (!this.editing) return;
    const node = (tag: string, attrs: Record<string, string | number>) => {
      const n = document.createElementNS(NS, tag);
      for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, String(v));
      return n;
    };
    const nodes: Element[] = [];
    this.shapes.forEach((s, i) => {
      const d = pathData((s.points as Point[]).map((p) => this.pixels(p)), s.smooth, s.kind === "area");
      const chosen = i === this.selected;
      nodes.push(node("path", { d, class: "outline", stroke: COLORS[s.kind], "stroke-width": chosen ? 3 : 1.5 }));
      // A wide invisible stroke makes thin lines easy to grab.
      nodes.push(node("path", { d, class: "grab", "data-shape": i }));
      if (chosen && this.tool === "move") {
        (s.points as Point[]).forEach((p, k) => {
          const [cx, cy] = this.pixels(p);
          nodes.push(node("circle", { cx, cy, r: 5, fill: COLORS[s.kind], "data-shape": i, "data-point": k }));
        });
      }
    });
    if (this.draft.length) {
      const px = this.draft.map((p) => this.pixels(p));
      nodes.push(node("path", { d: pathData(px, this.tool === "points", false), class: "outline", stroke: COLORS[this.kind], "stroke-dasharray": "6 4", "stroke-width": 2 }));
      if (this.tool === "points") for (const [cx, cy] of px) nodes.push(node("circle", { cx, cy, r: 4, fill: COLORS[this.kind] }));
    }
    this.svg.replaceChildren(...nodes);
  }

  /** The sidebar controls. Rebuilt whenever the selection or tool changes. */
  panel(): Node {
    const button = (label: string, onclick: () => void, active = false) => el("button", { onclick, className: active ? "active" : "" }, label);
    const row = (label: string, ...children: Node[]) => el("div", { className: "row" }, el("label", {}, label), el("div", { className: "wide buttons" }, ...children));
    const tool = (t: Tool, label: string) => button(label, () => { this.finish(); this.tool = t; this.rebuild(); this.draw(); }, this.tool === t);
    const preset = (label: string, points: Point[], smooth: boolean) =>
      button(label, () => { this.tool = "move"; this.editing = true; this.add(newShape("area", points, smooth)); });
    const circle = Array.from({ length: 12 }, (_, i) => {
      // Keep it round on screen: the radius is a fraction of the shorter side.
      const r = this.svg.parentElement!.getBoundingClientRect();
      const radius = 0.25 * Math.min(r.width, r.height);
      return [0.5 + (radius / r.width) * Math.cos((i * Math.PI) / 6), 0.5 + (radius / r.height) * Math.sin((i * Math.PI) / 6)] as Point;
    });

    const children: Node[] = [
      button(this.editing ? "Done editing" : "Edit pattern on preview", () => this.setEditing(!this.editing), this.editing),
    ];
    if (this.editing) {
      children.push(
        row("Tool", tool("points", "Points"), tool("freehand", "Freehand"), tool("move", "Move")),
        row("Draw as", select([["brush", "Brush band"], ["divider", "Divider"], ["area", "Closed shape"]], this.kind, (v) => {
          this.draft = [];
          this.kind = v as Shape["kind"];
          this.draw();
        })),
        row("Add", preset("Circle", circle, true), preset("Rectangle", [[0.25, 0.25], [0.75, 0.25], [0.75, 0.75], [0.25, 0.75]], false)),
        el("p", { className: "note" }, {
          points: "Click to add points. Double-click or Enter finishes the line.",
          freehand: "Drag to draw a line.",
          move: "Drag a line or point. Double-click a line to add a point, ⌥-click a point to remove it.",
        }[this.tool]),
      );
    }
    const shape = this.shapes[this.selected];
    if (this.editing && shape) children.push(...this.shapeControls(shape, row));

    const saved = library();
    const name = el("input", { type: "text", placeholder: "Pattern name", ariaLabel: "Pattern name" });
    const list = select([["", "My patterns…"], ...Object.keys(saved).map((k) => [k, k] as [string, string])], "", (k) => {
      if (k) this.commit(clone(saved[k]), -1);
    });
    const store = (shapes: Shape[] | null) => {
      const key = name.value.trim() || list.value;
      if (!key) return name.focus();
      const all = library();
      if (shapes) all[key] = shapes;
      else delete all[key];
      localStorage.setItem(LIBRARY, JSON.stringify(all));
      this.rebuild();
    };
    children.push(
      el("div", { className: "buttons" }, list, name, button("Save", () => store(this.shapes)), button("Delete", () => store(null))),
      el("div", { className: "buttons" }, button(`Clear all (${this.shapes.length})`, () => this.commit([], -1))),
    );
    return el("div", { className: "section-inner" }, ...children);
  }

  private shapeControls(shape: Shape, row: (label: string, ...c: Node[]) => HTMLElement): Node[] {
    const index = this.selected;
    const set = <K extends keyof Shape>(key: K, value: Shape[K]) => {
      const next = clone(this.shapes);
      next[index][key] = value;
      this.store.set("blend.shapes", next);
    };
    const slider = (label: string, key: "width" | "copies" | "spacing" | "direction" | "rotate", min: number, max: number, step: number) => {
      const output = el("output", {}, String(shape[key]));
      const input = el("input", { type: "range", min: String(min), max: String(max), step: String(step), value: String(shape[key]), ariaLabel: label });
      input.oninput = () => { set(key, Number(input.value)); output.textContent = input.value; };
      input.onchange = () => this.store.commit();
      return el("div", { className: "row" }, el("label", {}, label), input, output);
    };
    const check = (label: string, key: "smooth" | "mirrorX" | "mirrorY") => {
      const box = el("input", { type: "checkbox", checked: shape[key] });
      box.onchange = () => { set(key, box.checked); this.store.commit(); this.draw(); };
      return el("label", { className: "check" }, box, label);
    };
    return [
      el("p", { className: "note" }, `Selected line ${index + 1} of ${this.shapes.length}`),
      row("Type", select([["brush", "Brush band"], ["divider", "Divider"], ["area", "Closed shape"]], shape.kind, (v) => {
        set("kind", v as Shape["kind"]);
        this.store.commit();
        this.draw();
      })),
      ...(shape.kind === "brush" ? [slider("Width", "width", 5, 300, 1)] : []),
      slider("Copies", "copies", 1, 40, 1),
      slider("Spacing", "spacing", -0.5, 0.5, 0.005),
      slider("Direction", "direction", 0, 360, 1),
      slider("Turn each", "rotate", -90, 90, 1),
      row("Options", check("Smooth", "smooth"), check("Mirror ↔", "mirrorX"), check("Mirror ↕", "mirrorY")),
      el("div", { className: "buttons" },
        el("button", { onclick: () => this.add({ ...clone(shape), points: shape.points.map(([x, y]) => [x + 0.04, y + 0.04] as Point) }) }, "Duplicate"),
        el("button", { onclick: () => this.remove() }, "Delete line")),
    ];
  }
}
