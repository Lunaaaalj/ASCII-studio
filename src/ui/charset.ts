import { invoke } from "@tauri-apps/api/core";
import type { Store } from "../history";
import { RAMPS } from "../presets";
import { el, select } from "./dom";

/** Editable ramp with presets, reverse, density auto-sort and a preview strip (light → dense). */
export function charsetEditor(store: Store): HTMLElement {
  const current = () => store.settings.style.charset;
  const input = el("input", { type: "text", value: current(), spellcheck: false, ariaLabel: "Characters, lightest first" });
  input.style.fontFamily = "Menlo, monospace";
  const strip = el("canvas", { className: "strip", width: 520, height: 40 });
  const draw = () => {
    const g = strip.getContext("2d")!;
    const chars = [...current()];
    g.fillStyle = "#000";
    g.fillRect(0, 0, strip.width, strip.height);
    g.fillStyle = "#fff";
    const step = strip.width / Math.max(chars.length, 1);
    g.font = `${Math.min(28, step * 1.6)}px Menlo, monospace`;
    g.textAlign = "center";
    g.textBaseline = "middle";
    chars.forEach((c, i) => g.fillText(c, (i + 0.5) * step, strip.height / 2));
  };
  const apply = (value: string) => {
    input.value = value;
    store.change("style.charset", value);
    draw();
  };
  input.oninput = () => {
    store.set("style.charset", input.value);
    draw();
  };
  input.onchange = () => store.commit();

  const presets = select(
    [["", "Preset…"], ...Object.entries(RAMPS).map(([name, v]) => [v, name] as [string, string])],
    "",
    (v) => v && apply(v),
  );
  const reverse = el("button", { onclick: () => apply([...current()].reverse().join("")) }, "Reverse");
  const sort = el("button", {
    title: "Order by how much ink each glyph has in the current font",
    onclick: async () => apply(await invoke<string>("sort_charset", { chars: current(), family: store.settings.layout.fontFamily, style: store.settings.layout.fontStyle })),
  }, "Auto-sort");
  draw();
  return el("div", { className: "section-inner" }, input, strip, el("div", { className: "buttons" }, presets, reverse, sort,
    el("button", { onclick: () => { store.reset("style.charset"); apply(current()); }, title: "Reset characters" }, "↺")));
}
