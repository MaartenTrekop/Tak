import { ApplicationRef, Injectable, inject } from '@angular/core';

/// Re-renders the UI right away, instead of at the next opportunity. Needed when code
/// does something with the UI right after, such as focusing a field that just became visible.
@Injectable({ providedIn: 'root' })
export class Render {
  private readonly appRef = inject(ApplicationRef);
  private ticking = false;

  now(): void {
    if (this.ticking) return;
    this.ticking = true;
    try {
      this.appRef.tick();
    } catch {
      // Already rendering (for example a focus event during rendering): then it works out by itself.
    } finally {
      this.ticking = false;
    }
  }

  /// Sets the focus as soon as the element exists and is visible.
  focus(target: string | HTMLElement | (() => HTMLElement | null) | null | undefined, select = false): void {
    this.now();
    const el = typeof target === 'string' ? document.getElementById(target) : typeof target === 'function' ? target() : target;
    if (!el) return;
    el.focus();
    if (select && el instanceof HTMLInputElement) el.select();
  }
}
