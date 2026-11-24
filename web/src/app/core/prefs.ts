import { Injectable } from '@angular/core';

/// Small preferences (language, theme, last opened repository, pins) are kept by the window itself.
/// Without storage (for example if the webview refuses it) Tak remembers the choices as long as
/// the window is open.
@Injectable({ providedIn: 'root' })
export class Prefs {
  private readonly memory = new Map<string, unknown>();

  get<T>(key: string, fallback: T): T {
    try {
      const raw = localStorage.getItem(key);
      return raw == null ? fallback : (JSON.parse(raw) as T);
    } catch {
      return this.memory.has(key) ? (this.memory.get(key) as T) : fallback;
    }
  }

  set(key: string, value: unknown): void {
    try {
      localStorage.setItem(key, JSON.stringify(value));
    } catch {
      this.memory.set(key, JSON.parse(JSON.stringify(value ?? null)));
    }
  }
}
