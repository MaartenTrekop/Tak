import { Injectable } from '@angular/core';

/// Kleine voorkeuren (taal, thema, laatst geopende repository, pins) bewaart het venster zelf.
/// Zonder opslag (bijvoorbeeld als de webview die weigert) onthoudt Tak de keuzes zolang
/// het venster open is.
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
