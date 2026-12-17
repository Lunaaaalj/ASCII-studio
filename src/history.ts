import { clone, defaults, getPath, merge, setPath, type Settings } from "./settings";

const KEY = "ascii-studio.settings";

function restore(): Settings {
  try {
    return merge(defaults, JSON.parse(localStorage.getItem(KEY) ?? "{}"));
  } catch {
    return clone(defaults);
  }
}

/**
 * The current settings plus their undo stack. `set` is a live change; `commit` records
 * it, so a whole slider drag becomes one undo step.
 */
export class Store {
  settings = restore();
  private past: string[] = [];
  private future: string[] = [];
  private committed = JSON.stringify(this.settings);
  private listeners: (() => void)[] = [];

  subscribe(fn: () => void) {
    this.listeners.push(fn);
  }

  private emit() {
    this.listeners.forEach((fn) => fn());
  }

  set(path: string, value: unknown) {
    setPath(this.settings, path, value);
    this.emit();
  }

  commit() {
    const now = JSON.stringify(this.settings);
    if (now === this.committed) return;
    this.past.push(this.committed);
    if (this.past.length > 100) this.past.shift();
    this.future = [];
    this.committed = now;
    localStorage.setItem(KEY, now);
    this.emit();
  }

  change(path: string, value: unknown) {
    this.set(path, value);
    this.commit();
  }

  replace(next: Settings) {
    this.settings = next;
    this.emit();
    this.commit();
  }

  reset(path: string) {
    this.change(path, clone(getPath(defaults, path)));
  }

  get canUndo() {
    return this.past.length > 0;
  }

  get canRedo() {
    return this.future.length > 0;
  }

  private jump(from: string[], to: string[]) {
    const next = from.pop();
    if (next === undefined) return;
    to.push(this.committed);
    this.committed = next;
    this.settings = JSON.parse(next);
    localStorage.setItem(KEY, next);
    this.emit();
  }

  undo() {
    this.jump(this.past, this.future);
  }

  redo() {
    this.jump(this.future, this.past);
  }
}
