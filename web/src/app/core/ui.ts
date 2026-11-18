import { Injectable, inject, signal } from '@angular/core';

import { I18n } from './i18n';
import { Render } from './render';
import { MenuName, Store } from './store';

export type NoteKind = 'info' | 'ok' | 'error';

export interface Toast {
  text: string;
  kind: NoteKind;
  action?: { label: string; run: () => void } | null;
}

/// Eén regel in het rechtermuismenu: tekst, actie, extra klasse en of hij uit staat.
/// `null` is een scheidingslijn.
export type CtxItem = [string, () => void, string?, boolean?] | null;

export interface CtxMenu {
  items: Exclude<CtxItem, null>[] | CtxItem[];
  x: number;
  y: number;
  origin: HTMLElement | null;
}

/// Meldingen, de actie die loopt en de menu's.
@Injectable({ providedIn: 'root' })
export class Ui {
  private readonly store = inject(Store);
  private readonly i18n = inject(I18n);
  private readonly render = inject(Render);

  readonly toast = signal<Toast | null>(null);
  readonly ctx = signal<CtxMenu | null>(null);
  private toastTimer: ReturnType<typeof setTimeout> | undefined;

  note(text: string, kind: NoteKind = 'info', action: Toast['action'] = null): void {
    clearTimeout(this.toastTimer);
    this.toast.set({ text, kind, action });
    // Een fout blijft staan tot je hem sluit; de rest verdwijnt vanzelf.
    if (kind !== 'error') this.toastTimer = setTimeout(() => this.hideNote(), 6000);
  }

  /// Een melding met een knop, bijvoorbeeld "Ongedaan maken".
  noteAction(text: string, label: string, fn: () => void): void {
    this.note(text, 'ok', { label, run: () => { this.hideNote(); fn(); } });
  }

  hideNote(): void {
    clearTimeout(this.toastTimer);
    this.toast.set(null);
  }

  /// Voert één actie tegelijk uit, toont wat er loopt en meldt fouten.
  async act(label: string, fn: () => Promise<unknown> | unknown): Promise<void> {
    if (this.store.busy()) return;
    this.store.busy.set(label);
    try {
      await fn();
    } catch (e) {
      this.note(this.i18n.noticeText(e), 'error');
    } finally {
      this.store.busy.set(null);
    }
  }

  openMenu(name: MenuName): void {
    this.store.menu.set(this.store.menu() === name ? null : name);
  }

  /// Sluit het open menu en zet de focus terug op de knop die het opende.
  closeMenu(): void {
    const menu = this.store.menu();
    if (!menu) return;
    if (menu === 'ctx') {
      const origin = this.ctx()?.origin;
      this.store.menu.set(null);
      this.ctx.set(null);
      if (origin && origin.isConnected) origin.focus();
      return;
    }
    if (menu === 'branch') {
      const name = this.store.branchMenu();
      this.store.menu.set(null);
      this.store.branchMenu.set(null);
      queueMicrotask(() => {
        const back = [...document.querySelectorAll<HTMLElement>('.branch-more')].find((b) => b.dataset['branch'] === name);
        if (back) back.focus();
      });
      return;
    }
    const button = document.getElementById(menu === 'repo' ? 'repo-btn' : 'acc-btn');
    this.store.menu.set(null);
    button?.focus();
  }

  /// Opent het rechtermuismenu bij de muis, of bij het element met de focus (menutoets of Shift+F10).
  openCtx(event: MouseEvent, items: () => CtxItem[]): void {
    if (this.store.busy()) return;
    event.preventDefault();
    event.stopPropagation();
    const list = items().filter((it, i, all) => it || (i > 0 && all[i - 1] && i < all.length - 1));
    if (!list.length) return;
    if (this.store.menu()) this.closeMenu();
    const origin = event.currentTarget as HTMLElement | null;
    let x = event.clientX;
    let y = event.clientY;
    if (!x && !y && origin && origin.getBoundingClientRect) {
      const r = origin.getBoundingClientRect();
      x = r.left + 16;
      y = r.bottom;
    }
    this.ctx.set({ items: list, x, y, origin });
    this.store.menu.set('ctx');
    this.render.now();
    // Binnen het venster houden, en de focus op het eerste item.
    const menu = document.getElementById('ctx-menu');
    if (!menu) return;
    const w = menu.offsetWidth || 260;
    const hgt = menu.offsetHeight || 200;
    menu.style.left = `${Math.max(8, Math.min(x, window.innerWidth - w - 8))}px`;
    menu.style.top = `${Math.max(8, Math.min(y, window.innerHeight - hgt - 8))}px`;
    const first = menu.querySelector<HTMLElement>('button:not(:disabled)');
    if (first) first.focus();
  }

  async copyText(text: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(text);
      this.note(this.i18n.t('Copied.'), 'ok');
    } catch {
      this.note(this.i18n.t('Could not copy.'), 'error');
    }
  }
}
