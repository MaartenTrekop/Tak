import { Component, ElementRef, Injectable, computed, effect, inject, signal, viewChild } from '@angular/core';

import { I18n } from '../core/i18n';
import { Nav } from '../core/nav';
import { Store } from '../core/store';
import { Work } from '../core/work';
import { shortName, when } from '../shared/format';
import { Icon } from '../shared/icon';
import { OutsideClose } from '../shared/outside-close';

/// Een remote branch zoeken en uitchecken.
@Injectable({ providedIn: 'root' })
export class FindService {
  private readonly store = inject(Store);
  readonly query = signal('');
  readonly index = signal(0);

  open(): void {
    if (!this.store.snap()) return;
    this.query.set('');
    this.index.set(0);
    (document.getElementById('find-dialog') as HTMLDialogElement).showModal();
    const input = document.getElementById('find-input') as HTMLInputElement;
    input.value = '';
    input.focus();
  }
}

@Component({
  selector: 'tak-find-dialog',
  imports: [Icon, OutsideClose],
  host: { style: 'display: contents' },
  template: `
    <dialog #dialog id="find-dialog" aria-labelledby="find-title">
      <div class="dialog-head">
        <h2 id="find-title">{{ t('Find a remote branch') }}</h2>
        <button type="button" id="find-close" class="btn icon" [attr.aria-label]="t('Close')" (click)="dialog.close()"><svg takIcon="x" [size]="14"></svg></button>
      </div>
      <div class="row">
        <input #input id="find-input" type="text" class="mono grow" autocomplete="off" spellcheck="false" role="combobox" aria-expanded="true" aria-controls="find-list"
          [attr.aria-label]="t('Search')" [placeholder]="t('Part of the name, for example a team or ticket')" [value]="find.query()"
          (input)="setQuery($any($event.target).value)" (keydown)="key($event)">
        <button type="button" id="find-fetch" class="btn" [disabled]="store.busyNow()" (click)="work.fetchAll()">{{ t('Fetch all') }}</button>
      </div>
      <span id="find-count" class="small muted" role="status">{{ matches().all.length ? t('{n} of {m} remote branches', { n: matches().hits.length, m: matches().all.length }) : '' }}</span>
      <div #list id="find-list" class="menu-list find-list" role="listbox" [attr.aria-label]="t('Find a remote branch')">
        @for (b of matches().shown; track b.name; let i = $index) {
          <button type="button" class="item" [class.current]="i === index()" role="option" [attr.aria-selected]="i === index()" (click)="checkout(b.name)">
            <span class="col">
              <span class="mono name">{{ b.name }}</span>
              <span class="small muted">{{ when(b.time, i18n.lang()) }} · {{ t(locals().has(short(b)) ? 'Already local; Tak switches to it' : 'Checks out as a new local branch') }}</span>
            </span>
          </button>
        } @empty {
          <div class="empty">{{ matches().all.length ? t('No remote branch matches.') : t('This repository has no remote branches yet. Fetch first.') }}</div>
        }
      </div>
      <p class="small muted">{{ t('Enter checks out the highlighted branch. Fetch to see branches that were pushed recently.') }}</p>
    </dialog>
  `,
})
export class FindDialog {
  protected readonly find = inject(FindService);
  protected readonly store = inject(Store);
  protected readonly work = inject(Work);
  private readonly nav = inject(Nav);
  protected readonly i18n = inject(I18n);
  protected readonly t = this.i18n.t;
  protected readonly when = when;
  protected readonly short = shortName;

  private readonly dialog = viewChild.required<ElementRef<HTMLDialogElement>>('dialog');
  private readonly list = viewChild.required<ElementRef<HTMLElement>>('list');

  protected readonly matches = computed(() => {
    const snap = this.store.snap();
    const all = snap ? snap.branches.filter((b) => b.remote) : [];
    const words = this.find.query().toLowerCase().split(/\s+/).filter(Boolean);
    const hits = all.filter((b) => words.every((w) => b.name.toLowerCase().includes(w)));
    hits.sort((a, b) => b.time - a.time || a.name.localeCompare(b.name));
    return { all, hits, shown: hits.slice(0, 50) };
  });

  protected readonly index = computed(() => Math.max(0, Math.min(this.find.index(), this.matches().shown.length - 1)));
  protected readonly locals = computed(() => new Set((this.store.snap()?.branches || []).filter((b) => !b.remote).map((b) => b.name)));

  constructor() {
    // De gekozen branch blijft in beeld.
    effect(() => {
      this.index();
      queueMicrotask(() => {
        const current = this.list().nativeElement.querySelector('.current') as HTMLElement | null;
        if (current && current.scrollIntoView) current.scrollIntoView({ block: 'nearest' });
      });
    });
  }

  protected setQuery(query: string): void {
    this.find.query.set(query);
    this.find.index.set(0);
  }

  protected checkout(name: string): void {
    this.dialog().nativeElement.close();
    if (this.store.page() !== 'history') this.nav.showPage('history');
    this.work.switchBranch(name);
  }

  protected key(event: KeyboardEvent): void {
    const { shown } = this.matches();
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      this.find.index.set(this.index() + (event.key === 'ArrowDown' ? 1 : -1));
    } else if (event.key === 'Enter' && shown[this.index()]) {
      event.preventDefault();
      this.checkout(shown[this.index()].name);
    }
  }
}
