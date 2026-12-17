import type { Settings } from "../settings";
import { el, select } from "./dom";

type Rect = Settings["geometry"]["crop"];

/** Crop editor over the uncropped image. Coordinates are fractions of the image. */
export function openCrop(root: HTMLElement, url: string, initial: Rect, done: (rect: Rect | null) => void) {
  let rect = { ...initial };
  let ratio = 0; // pixel width / height; 0 is free
  const image = el("img", { src: url, draggable: false, alt: "Image to crop" });
  const box = el("div", { className: "crop-box" });
  const wrap = el("div", { className: "crop-wrap" }, image, el("div", { className: "crop-clip" }, box));

  const draw = () => Object.assign(box.style, {
    left: `${rect.x * 100}%`, top: `${rect.y * 100}%`, width: `${rect.w * 100}%`, height: `${rect.h * 100}%`,
  });
  const clamp = (v: number, max = 1) => Math.min(max, Math.max(0, v));
  const at = (e: PointerEvent) => {
    const r = image.getBoundingClientRect();
    return { x: clamp((e.clientX - r.left) / r.width), y: clamp((e.clientY - r.top) / r.height) };
  };

  /** A box from the anchor towards (x, y), keeping the locked ratio. */
  const span = (a: { x: number; y: number }, x: number, y: number): Rect => {
    let w = Math.abs(x - a.x);
    let h = Math.abs(y - a.y);
    if (ratio) {
      // Ratio converted into fraction units.
      const k = ratio / (image.naturalWidth / image.naturalHeight);
      const maxW = x < a.x ? a.x : 1 - a.x;
      const maxH = y < a.y ? a.y : 1 - a.y;
      w = Math.min(Math.max(w, h * k), maxW, maxH * k);
      h = w / k;
    }
    return { x: x < a.x ? a.x - w : a.x, y: y < a.y ? a.y - h : a.y, w, h };
  };

  let drag: { anchor: { x: number; y: number }; moving: Rect | null } | null = null;
  wrap.onpointerdown = (e) => {
    drag = { anchor: at(e), moving: e.target === box ? { ...rect } : null };
    wrap.setPointerCapture(e.pointerId);
  };
  wrap.onpointermove = (e) => {
    if (!drag) return;
    const p = at(e);
    if (drag.moving) {
      rect = { ...drag.moving, x: clamp(drag.moving.x + p.x - drag.anchor.x, 1 - drag.moving.w), y: clamp(drag.moving.y + p.y - drag.anchor.y, 1 - drag.moving.h) };
    } else {
      const next = span(drag.anchor, p.x, p.y);
      if (next.w > 0.01 && next.h > 0.01) rect = next;
    }
    draw();
  };
  wrap.onpointerup = wrap.onpointercancel = () => (drag = null);

  const lock = select([["0", "Free"], ["1", "1:1"], [String(4 / 3), "4:3"], [String(16 / 9), "16:9"], [String(3 / 4), "3:4"]], "0", (v) => {
    ratio = Number(v);
    if (!ratio) return;
    rect = span({ x: 0, y: 0 }, 1, 1);
    rect.x = (1 - rect.w) / 2;
    rect.y = (1 - rect.h) / 2;
    draw();
  });
  const close = (result: Rect | null) => {
    root.hidden = true;
    root.replaceChildren();
    done(result);
  };
  root.replaceChildren(
    el("div", { className: "crop-area" }, wrap),
    el("div", { className: "bar" }, el("span", {}, "Aspect"), lock,
      el("button", { onclick: () => { rect = { x: 0, y: 0, w: 1, h: 1 }; draw(); } }, "Full image"),
      el("span", { className: "spacer" }),
      el("button", { onclick: () => close(null) }, "Cancel"),
      el("button", { className: "primary", onclick: () => close(rect) }, "Apply crop")),
  );
  root.hidden = false;
  const area = wrap.parentElement!;
  const size = () => {
    const k = Math.min((area.clientWidth - 32) / image.naturalWidth, (area.clientHeight - 32) / image.naturalHeight);
    image.style.width = `${image.naturalWidth * k}px`;
  };
  image.decode().then(size, () => {});
  draw();
}
