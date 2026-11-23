import { Injectable, inject, signal } from '@angular/core';

import { I18n } from '../core/i18n';
import { Render } from '../core/render';
import { Store } from '../core/store';
import { Commit } from '../core/types';

export type CheckKind = 'ok' | 'warn' | 'bad' | 'wait';
/// Een controle: toestand, tekst, toelichting en eventueel een lijst commits eronder.
export type Check = [CheckKind, string, string?, Pick<Commit, 'shortId' | 'subject'>[]?] | null | false | undefined;

export interface Btn {
  label: string;
  run: () => unknown;
  kind?: string;
  disabled?: boolean;
}

/// Wat een actievenster kan tonen. Bewust een kleine set: tekst, invoervelden, keuzes,
/// controles en een paar lijsten.
export type Block =
  | { k: 'p'; text: string; cls?: string }
  | { k: 'h3'; text: string }
  | {
      k: 'text'; label: string; key: string; mono?: boolean; placeholder?: string; hint?: string;
      /// Spaties worden meteen een streepje (voor namen van branches).
      noSpaces?: boolean;
      /// Een aanvulling op wat er staat; Tab neemt hem over.
      suggest?: (value: string) => string | null;
    }
  | { k: 'tick'; label: string; key: string; hint?: string; disabled?: boolean }
  | { k: 'radio'; name: string; key: string; value: string; label: string; hint?: string; danger?: boolean }
  | { k: 'select'; id: string; label: string; key: string; options: { value: string; label: string }[] }
  | { k: 'checks'; items: Check[] }
  | { k: 'files'; items: { text: string; note?: string }[]; more?: string }
  | { k: 'segs'; aria: string; items: { label: string; on: boolean; run: () => void }[] }
  | { k: 'box'; tag: 'div' | 'ul' | 'li'; cls?: string; role?: string; aria?: string; kids: (Block | null | false)[] }
  | { k: 'input'; value: string; aria: string; cls?: string; set: (value: string) => void }
  | { k: 'button'; btn: Btn }
  | { k: 'name'; text: string; detail?: string };

export interface DialogView {
  body: (Block | null | false | undefined)[];
  buttons: (Btn | null | false | undefined)[];
}

export type DialogForm = Record<string, any>;

/// Eén venster voor alle acties: een titel, een inhoud die opnieuw getekend kan worden
/// (bijvoorbeeld als een controle binnen is) en knoppen. Invoer staat in `form`, zodat
/// opnieuw tekenen niets kwijtraakt.
@Injectable({ providedIn: 'root' })
export class Dialogs {
  private readonly store = inject(Store);
  private readonly i18n = inject(I18n);
  private readonly render = inject(Render);

  readonly title = signal('');
  readonly note = signal('');
  private readonly version = signal(0);
  private renderFn: ((form: DialogForm) => DialogView) | null = null;
  form: DialogForm = {};

  /// De inhoud zoals hij nu getekend moet worden.
  readonly view = (): DialogView | null => {
    this.version();
    this.store.busy(); // knoppen staan uit zolang er iets loopt
    this.i18n.lang();
    return this.renderFn ? this.renderFn(this.form) : null;
  };

  private element(): HTMLDialogElement {
    return document.getElementById('act-dialog') as HTMLDialogElement;
  }

  open(title: string, render: (form: DialogForm) => DialogView, form: DialogForm = {}): void {
    this.renderFn = render;
    this.form = form;
    this.title.set(title);
    this.note.set('');
    this.draw();
    const dialog = this.element();
    if (!dialog.hasAttribute('open')) dialog.showModal();
    this.render.now();
    const first = document.querySelector<HTMLElement>('#act-body input:not([type=checkbox]):not([type=radio]), #act-body textarea');
    if (first) first.focus();
  }

  draw(): void {
    this.version.update((n) => n + 1);
  }

  close(): void {
    const dialog = this.element();
    if (dialog.hasAttribute('open')) dialog.close();
    this.renderFn = null;
    this.draw();
  }

  /// Het venster is dicht gegaan (Esc, klik ernaast of het kruisje).
  closed(): void {
    this.renderFn = null;
    this.draw();
  }

  /// Voert de actie van een venster uit. Bij een fout blijft het venster open met de melding.
  async run(label: string, fn: () => Promise<unknown>): Promise<boolean> {
    let ok = false;
    this.note.set('');
    if (this.store.busy()) return false;
    this.store.busy.set(label);
    try {
      await fn();
      ok = true;
    } catch (e) {
      this.note.set(this.i18n.noticeText(e));
    } finally {
      this.store.busy.set(null);
    }
    if (ok) this.close();
    else this.draw();
    return ok;
  }

  // ---------- Bouwstenen ----------

  p = (text: string, cls = 'muted'): Block => ({ k: 'p', text, cls });

  button = (label: string, run: () => unknown, kind = '', disabled = false): Btn => ({ label, run, kind, disabled });

  cancel = (): Btn => this.button(this.i18n.t('Cancel'), () => this.close());
}
