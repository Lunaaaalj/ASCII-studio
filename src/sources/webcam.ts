import { invoke } from "@tauri-apps/api/core";
import type { Grid, Settings } from "../settings";
import { el, select } from "../ui/dom";

const WIDTH = 640;

/** Sends camera frames to Rust as raw bytes, never more than one at a time. */
export class Webcam {
  private stream: MediaStream | null = null;
  private video = el("video", { muted: true, playsInline: true });
  private canvas = el("canvas");
  private mirror = true;
  private slow = false;
  private session = 0;

  constructor(private root: HTMLElement, private hooks: {
    settings: () => Settings;
    show: (g: Grid, ms: number) => Promise<unknown>;
    stopped: () => void;
    error: (message: string) => void;
  }) {}

  get running() {
    return this.stream !== null;
  }

  async start(deviceId?: string) {
    this.release();
    const session = ++this.session;
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        video: deviceId ? { deviceId: { exact: deviceId } } : true,
        audio: false,
      });
      // Stopped or restarted while the permission prompt was open.
      if (session !== this.session) return stream.getTracks().forEach((t) => t.stop());
      this.stream = stream;
      this.video.srcObject = stream;
      await this.video.play();
      await this.buildBar(stream);
      this.loop(session);
    } catch (e) {
      this.stop();
      this.hooks.error(`Camera unavailable: ${e instanceof Error ? e.message : e}`);
    }
  }

  private async buildBar(stream: MediaStream) {
    const devices = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === "videoinput");
    const current = stream.getVideoTracks()[0]?.getSettings().deviceId ?? "";
    const picker = select(devices.map((d, i) => [d.deviceId, d.label || `Camera ${i + 1}`]), current, (id) => this.start(id));
    const mirror = el("input", { type: "checkbox", checked: this.mirror, onchange: () => (this.mirror = mirror.checked) });
    this.root.replaceChildren(picker, el("label", { className: "check" }, mirror, "Mirror"),
      el("button", { className: "primary", title: "Keep the current frame and edit it", onclick: () => this.stop() }, "Freeze"));
    this.root.hidden = false;
  }

  private release() {
    this.stream?.getTracks().forEach((t) => t.stop());
    this.stream = null;
  }

  stop() {
    const wasRunning = this.running;
    this.session++;
    this.release();
    this.root.hidden = true;
    if (wasRunning) this.hooks.stopped();
  }

  private async loop(session: number) {
    while (session === this.session) {
      await new Promise(requestAnimationFrame);
      if (!this.video.videoWidth) continue;
      const started = performance.now();
      try {
        const grid = await invoke<Grid>("webcam_frame", this.packet());
        if (session !== this.session) return;
        const ms = performance.now() - started;
        this.slow ||= this.hooks.settings().style.mode === "match" && ms > 33;
        await this.hooks.show(grid, ms);
      } catch (e) {
        this.hooks.error(String(e));
        this.stop();
      }
    }
  }

  /** [u32 json length][settings json][u32 width][u32 height][rgba], see `sources.rs`. */
  private packet(): Uint8Array {
    const width = Math.min(WIDTH, this.video.videoWidth);
    const height = Math.round((this.video.videoHeight * width) / this.video.videoWidth);
    this.canvas.width = width;
    this.canvas.height = height;
    const g = this.canvas.getContext("2d", { willReadFrequently: true })!;
    if (this.mirror) g.setTransform(-1, 0, 0, 1, width, 0);
    g.drawImage(this.video, 0, 0, width, height);
    const pixels = g.getImageData(0, 0, width, height).data;

    const settings = structuredClone(this.hooks.settings());
    // Keep live video smooth.
    settings.layout.columns = Math.min(settings.layout.columns, 200);
    if (this.slow && settings.style.mode === "match") settings.style.mode = "ramp";
    const json = new TextEncoder().encode(JSON.stringify(settings));

    const out = new Uint8Array(12 + json.length + pixels.length);
    const view = new DataView(out.buffer);
    view.setUint32(0, json.length, true);
    out.set(json, 4);
    view.setUint32(4 + json.length, width, true);
    view.setUint32(8 + json.length, height, true);
    out.set(pixels, 12 + json.length);
    return out;
  }

  /** Lets font matching be tried again after the style or size changes. */
  retune() {
    this.slow = false;
  }
}
