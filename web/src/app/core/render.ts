import { ApplicationRef, Injectable, inject } from '@angular/core';

/// Tekent het scherm meteen bij, in plaats van bij de volgende gelegenheid. Nodig als code
/// direct daarna iets met het scherm doet, zoals de focus zetten op een veld dat net zichtbaar werd.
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
      // Al bezig met tekenen (bijvoorbeeld een focus-gebeurtenis tijdens het tekenen): dan komt het vanzelf goed.
    } finally {
      this.ticking = false;
    }
  }

  /// Zet de focus zodra het element er is en zichtbaar is.
  focus(target: string | HTMLElement | (() => HTMLElement | null) | null | undefined, select = false): void {
    this.now();
    const el = typeof target === 'string' ? document.getElementById(target) : typeof target === 'function' ? target() : target;
    if (!el) return;
    el.focus();
    if (select && el instanceof HTMLInputElement) el.select();
  }
}
