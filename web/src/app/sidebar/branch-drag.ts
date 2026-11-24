import { Injectable, inject, signal } from '@angular/core';

import { Store } from '../core/store';
import { Manage } from '../dialogs/manage.service';

/// The mouse has to move this far before a press becomes a drag; a normal click stays a click.
const THRESHOLD = 6;

export interface DragState {
  source: string;
  x: number;
  y: number;
  /// The local branch under the mouse that would be updated, or null.
  target: string | null;
}

/// Dragging one branch onto another: drop main on feature/x and Tak offers to bring
/// feature/x up to date with main. Built on pointer events instead of HTML drag and drop,
/// because the webview on Windows takes over HTML drag and drop for dropping files.
@Injectable({ providedIn: 'root' })
export class BranchDrag {
  private readonly store = inject(Store);
  private readonly manage = inject(Manage);

  readonly state = signal<DragState | null>(null);
  private press: { source: string; x: number; y: number; id: number } | null = null;
  /// The click that follows a drop must not also select the branch under the mouse.
  private swallowClick = false;

  private readonly move = (e: PointerEvent) => this.onMove(e);
  private readonly up = (e: PointerEvent) => this.onUp(e);
  private readonly key = (e: KeyboardEvent) => {
    if (e.key === 'Escape' && this.state()) {
      e.preventDefault();
      e.stopPropagation();
      this.stop();
    }
  };
  private readonly click = (e: MouseEvent) => {
    if (!this.swallowClick) return;
    this.swallowClick = false;
    e.preventDefault();
    e.stopPropagation();
  };

  constructor() {
    window.addEventListener('click', this.click, true);
  }

  /// A press on a branch row: maybe the start of a drag.
  down(event: PointerEvent, source: string): void {
    if (event.button !== 0 || this.store.busy()) return;
    this.press = { source, x: event.clientX, y: event.clientY, id: event.pointerId };
    window.addEventListener('pointermove', this.move);
    window.addEventListener('pointerup', this.up);
    window.addEventListener('pointercancel', this.up);
    window.addEventListener('keydown', this.key, true);
  }

  /// Whether this branch would accept what is being dragged now.
  isTarget = (name: string): boolean => this.state()?.target === name;

  private onMove(e: PointerEvent): void {
    const p = this.press;
    if (!p || e.pointerId !== p.id) return;
    if (!this.state() && Math.hypot(e.clientX - p.x, e.clientY - p.y) < THRESHOLD) return;
    e.preventDefault();
    document.documentElement.classList.add('tak-dragging');
    this.state.set({ source: p.source, x: e.clientX, y: e.clientY, target: this.targetAt(e.clientX, e.clientY, p.source) });
  }

  private onUp(e: PointerEvent): void {
    const s = this.state();
    this.stop();
    if (!s) return;
    this.swallowClick = true;
    // A click event only follows when the press and release are on the same element; clear the flag anyway.
    setTimeout(() => { this.swallowClick = false; }, 0);
    const target = this.targetAt(e.clientX, e.clientY, s.source);
    if (target) this.manage.updateBranch(target, s.source);
  }

  private stop(): void {
    this.press = null;
    this.state.set(null);
    document.documentElement.classList.remove('tak-dragging');
    window.removeEventListener('pointermove', this.move);
    window.removeEventListener('pointerup', this.up);
    window.removeEventListener('pointercancel', this.up);
    window.removeEventListener('keydown', this.key, true);
  }

  /// The local branch under the mouse, if dropping there makes sense.
  private targetAt(x: number, y: number, source: string): string | null {
    const el = document.elementFromPoint(x, y)?.closest<HTMLElement>('.branch[data-name]');
    const name = el?.dataset['name'];
    if (!name || name === source) return null;
    const branch = this.store.snap()?.branches.find((b) => b.name === name);
    return branch && !branch.remote ? name : null;
  }
}
