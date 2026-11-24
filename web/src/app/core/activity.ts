import { Injectable, computed, effect, inject, signal } from '@angular/core';

import { I18n } from './i18n';
import { Store } from './store';
import { Tauri } from './tauri';

/// What the Rust side reports while a slow action runs (see app/src/progress.rs).
interface ProgressEvent {
  step: string | null;
  args: Record<string, string>;
  phase: string | null;
  percent: number | null;
}

/// After this many milliseconds the indicator also shows how long the action has been running.
const SHOW_TIME_AFTER = 3000;

/// The action in progress: its name (Store.busy), the step it is at, how far git is
/// with sending or receiving, and how long it has been running.
@Injectable({ providedIn: 'root' })
export class Activity {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly i18n = inject(I18n);

  private readonly stepEvent = signal<{ key: string; args: Record<string, string> } | null>(null);
  readonly phase = signal<string | null>(null);
  readonly percent = signal<number | null>(null);
  private readonly since = signal(0);
  private readonly now = signal(0);
  private timer: ReturnType<typeof setInterval> | undefined;

  /// The step, translated, such as "Pushing feature/x to origin".
  readonly step = computed(() => {
    const s = this.stepEvent();
    return s ? this.i18n.t(s.key, s.args) : null;
  });

  /// "Writing objects 45%", translated.
  readonly transfer = computed(() => {
    const phase = this.phase();
    if (!phase) return null;
    const p = this.percent();
    return p === null ? this.i18n.t(phase) : `${this.i18n.t(phase)} ${p}%`;
  });

  /// Seconds the action has been running, once that is worth showing.
  readonly seconds = computed(() => {
    const ms = this.now() - this.since();
    return this.store.busy() && ms >= SHOW_TIME_AFTER ? Math.floor(ms / 1000) : null;
  });

  constructor() {
    this.tauri.listen<ProgressEvent>('git-progress', (event) => this.receive(event.payload)).catch(() => {});
    // A new action starts with a clean slate; when it ends the indicator disappears.
    effect(() => {
      const busy = this.store.busy();
      this.stepEvent.set(null);
      this.phase.set(null);
      this.percent.set(null);
      clearInterval(this.timer);
      if (!busy) return;
      const start = Date.now();
      this.since.set(start);
      this.now.set(start);
      this.timer = setInterval(() => this.now.set(Date.now()), 1000);
    });
  }

  private receive(p: ProgressEvent): void {
    if (!this.store.busy()) return;
    if (p.step) {
      this.stepEvent.set({ key: p.step, args: p.args || {} });
      // A new step: the percentage of the previous one no longer applies.
      this.phase.set(null);
      this.percent.set(null);
    }
    if (p.phase) {
      this.phase.set(p.phase);
      this.percent.set(typeof p.percent === 'number' ? p.percent : null);
    }
  }
}
