import { el } from "../ui/dom";

/** Frame scrubber and player. Grids are rendered once per settings change, then replayed. */
export class Playback<G> {
  frame = 0;
  fps = 0;
  private delays: number[] = [];
  private grids: G[] | null = null;
  private timer = 0;
  private generation = 0;
  playing = false;

  private button = el("button", { onclick: () => this.toggle() }, "Play");
  private scrub = el("input", { type: "range", min: "0", step: "1", ariaLabel: "Frame" });
  private label = el("span");

  constructor(private root: HTMLElement, private hooks: { renderAll: () => Promise<G[]>; show: (g: G) => unknown; seek: () => void }) {
    const fps = el("input", { type: "number", min: "0", max: "60", value: "0", title: "0 keeps the GIF timing", ariaLabel: "Frames per second" });
    fps.style.width = "60px";
    fps.onchange = () => (this.fps = Math.min(60, Math.max(0, Number(fps.value) || 0)));
    this.scrub.oninput = () => {
      this.stop();
      this.frame = Number(this.scrub.value);
      this.sync();
      this.hooks.seek();
    };
    root.replaceChildren(this.button, this.scrub, this.label, el("span", {}, "fps"), fps);
  }

  load(delays: number[]) {
    this.stop();
    this.delays = delays;
    this.frame = 0;
    this.grids = null;
    this.scrub.max = String(delays.length - 1);
    this.root.hidden = delays.length < 2;
    this.sync();
  }

  /** Call when settings change. Playback resumes with fresh frames. */
  invalidate() {
    this.grids = null;
    if (this.playing) {
      this.stop();
      this.toggle();
    }
  }

  stop() {
    this.playing = false;
    this.generation++;
    clearTimeout(this.timer);
    this.button.textContent = "Play";
  }

  async toggle() {
    if (this.playing) {
      this.stop();
      this.hooks.seek();
      return;
    }
    this.playing = true;
    this.button.textContent = "Pause";
    const generation = ++this.generation;
    this.grids ??= await this.hooks.renderAll();
    if (generation === this.generation) this.tick();
  }

  private tick() {
    if (!this.grids) return;
    this.sync();
    this.hooks.show(this.grids[this.frame]);
    const delay = this.fps > 0 ? 1000 / this.fps : this.delays[this.frame];
    this.timer = window.setTimeout(() => {
      this.frame = (this.frame + 1) % this.grids!.length;
      this.tick();
    }, delay);
  }

  private sync() {
    this.scrub.value = String(this.frame);
    this.label.textContent = `${this.frame + 1} / ${this.delays.length}`;
  }
}
