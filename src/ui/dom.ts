type Attrs = Record<string, unknown>;

/** Small element builder: `el("button", { onclick }, "Label")`. */
export function el<K extends keyof HTMLElementTagNameMap>(tag: K, attrs: Attrs = {}, ...children: (Node | string)[]) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (key.startsWith("on") || key in node) (node as any)[key] = value;
    else node.setAttribute(key, String(value));
  }
  node.append(...children);
  return node;
}

export const $ = <T extends HTMLElement = HTMLElement>(selector: string) => document.querySelector<T>(selector)!;

export const select = (options: [string, string][], value: string, onchange: (v: string) => void) => {
  const node = el("select", {}, ...options.map(([v, label]) => el("option", { value: v }, label)));
  node.value = value;
  node.onchange = () => onchange(node.value);
  return node;
};
