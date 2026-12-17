import { $ } from "./dom";

/** Lays the source over the art: a draggable split, or the whole image while peeking. */
export class Compare {
  private image = $<HTMLImageElement>("#original");
  private handle = $("#split");
  private position = 0.5;
  enabled = false;
  /** The image is a ready-made layer of photo bands, shown whole. */
  blending = false;
  private peeking = false;

  constructor(private onChange: () => void) {
    const stage = $("#stage");
    this.handle.onpointerdown = (e) => this.handle.setPointerCapture(e.pointerId);
    this.handle.onpointermove = (e) => {
      if (!this.handle.hasPointerCapture(e.pointerId)) return;
      const r = stage.getBoundingClientRect();
      this.position = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
      this.apply();
    };
    const typing = () => /^(INPUT|SELECT|TEXTAREA|BUTTON|SUMMARY)$/.test(document.activeElement?.tagName ?? "");
    addEventListener("keydown", (e) => {
      if (e.code !== "Space" || typing()) return;
      e.preventDefault();
      if (!this.peeking) this.peek(true);
    });
    addEventListener("keyup", (e) => e.code === "Space" && this.peeking && this.peek(false));
    addEventListener("blur", () => this.peek(false));
  }

  /** What the overlay image should hold right now. */
  get wants(): "source" | "blend" | null {
    if (this.enabled || this.peeking) return "source";
    return this.blending ? "blend" : null;
  }

  private peek(on: boolean) {
    this.peeking = on;
    this.onChange();
    this.apply();
  }

  private background = "#000";

  /** Transparent parts of the source must hide the art behind them. */
  setBackground(rgb: number[]) {
    this.background = `rgb(${rgb.join(",")})`;
  }

  /** Set once the matching image has arrived, so a stale one is never shown clipped. */
  private kind: "source" | "blend" = "source";

  setSource(url: string, kind: "source" | "blend") {
    this.kind = kind;
    this.image.src = url;
  }

  apply() {
    this.image.hidden = !this.wants || !this.image.src;
    // The blend layer is see-through between its bands; the plain source is not.
    this.image.style.background = this.kind === "blend" ? "none" : this.background;
    this.handle.hidden = !this.enabled || this.peeking;
    this.handle.style.left = `${this.position * 100}%`;
    this.image.style.clipPath = this.peeking || !this.enabled ? "none" : `inset(0 ${(1 - this.position) * 100}% 0 0)`;
  }
}
