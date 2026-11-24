import { Component, computed, inject, input } from '@angular/core';

import { Found } from '../core/found';
import { I18n } from '../core/i18n';
import { Store } from '../core/store';
import { Ui } from '../core/ui';
import { Workspace } from '../core/workspace';
import { Icon } from './icon';

/// The repositories in the account's folder, on the start screen and in the repository menu.
@Component({
  selector: 'div[takFound]',
  imports: [Icon],
  template: `
    @let f = found.state();
    <div class="found-head">
      <div class="col tight grow">
        <span class="menu-title">{{ store.account() ? t('Folder of {id}', { id: store.account() }) : t('Folder with repositories') }}</span>
        @if (f.folder) {<span class="mono small muted found-path">{{ f.folder }}</span>}
      </div>
      <button type="button" class="btn small-btn" [disabled]="store.busyNow()" (click)="found.choose()">{{ f.folder ? t('Change…') : t('Choose folder…') }}</button>
    </div>
    @if (!f.folder) {
      <div class="empty small">{{ t('Choose the folder where your repositories already are, for example your work folder.') }}</div>
    } @else if (f.loading && !f.list.length) {
      <div class="empty small">{{ t('Looking for repositories…') }}</div>
    } @else if (f.error) {
      <div class="empty small warn-text">{{ i18n.noticeText(f.error) }}</div>
    } @else if (!f.list.length) {
      <div class="empty small">{{ t('No repositories found in this folder.') }}</div>
    } @else {
      @if (f.list.length > 6) {
        <input type="search" [id]="takFound() + '-found-q'" class="found-search" [value]="f.query" autocomplete="off" spellcheck="false"
          [placeholder]="t('Search {n} repositories', { n: f.list.length })" [attr.aria-label]="t('Search the repositories in this folder')"
          (input)="search($event)">
      }
      <div class="menu-list found-list">
        @for (r of shown(); track r.path) {
          @let current = r.path === store.repo();
          <button type="button" class="item" [class.current]="current" [attr.aria-pressed]="current" [disabled]="store.busyNow()"
            (click)="open(r.path)" (contextmenu)="ctx($event, r.path, current)">
            <span class="col">
              <span [class.strong]="current">{{ r.name }}</span>
              <span class="mono muted small">{{ r.path }}</span>
            </span>
            @if (current) {<svg takIcon="check"></svg>}
          </button>
        } @empty {
          <div class="empty small">{{ t('No repository matches “{q}”.', { q: f.query }) }}</div>
        }
      </div>
    }
  `,
})
export class FoundList {
  /// 'welcome' or 'menu': the start of the id of the search field.
  readonly takFound = input.required<string>();

  protected readonly found = inject(Found);
  protected readonly store = inject(Store);
  protected readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly workspace = inject(Workspace);
  protected readonly t = this.i18n.t;

  protected readonly shown = computed(() => {
    const f = this.found.state();
    const q = f.query.trim().toLowerCase();
    return f.list.filter((r) => !q || r.name.toLowerCase().includes(q) || r.path.toLowerCase().includes(q));
  });

  protected search(event: Event): void {
    const input = event.target as HTMLInputElement;
    this.found.patch({ query: input.value });
    input.focus();
  }

  protected open(path: string): void {
    this.workspace.openRepo(path, { account: this.store.account() || undefined });
  }

  protected ctx(event: MouseEvent, path: string, current: boolean): void {
    const t = this.t;
    this.ui.openCtx(event, () => [
      [t('Open'), () => this.open(path), '', current],
      [t('Copy path'), () => this.ui.copyText(path)],
    ]);
  }
}
