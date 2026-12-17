import { $ } from "./dom";

/** Lays the source over the art: a draggable split, or the whole image while peeking. */
export class Compare {
  private image = $<HTMLImageElement>("#original");
  private handle = $("#split");
  private position = 0.5;
  enabled = false;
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

  get active() {
    return this.enabled || this.peeking;
  }

  private peek(on: boolean) {
    this.peeking = on;
    this.onChange();
    this.apply();
  }

  /** Transparent parts of the source must hide the art behind them. */
  setBackground(rgb: number[]) {
    this.image.style.background = `rgb(${rgb.join(",")})`;
  }

  setSource(url: string) {
    this.image.src = url;
  }

  apply() {
    this.image.hidden = !this.active || !this.image.src;
    this.handle.hidden = !this.enabled || this.peeking;
    this.handle.style.left = `${this.position * 100}%`;
    this.image.style.clipPath = this.peeking ? "none" : `inset(0 ${(1 - this.position) * 100}% 0 0)`;
  }
}
