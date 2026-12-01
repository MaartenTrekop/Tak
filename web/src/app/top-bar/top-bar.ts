import { Component, computed, inject } from '@angular/core';

import { Activity } from '../core/activity';
import { Found } from '../core/found';
import { I18n } from '../core/i18n';
import { Store } from '../core/store';
import { Ui } from '../core/ui';
import { Work } from '../core/work';
import { Workspace } from '../core/workspace';
import { Account } from '../core/types';
import { AccountsDialogService } from '../dialogs/accounts-dialog';
import { KeysDialogService } from '../dialogs/keys-dialog';
import { baseName, providerName } from '../shared/format';
import { ActivityView } from '../shared/activity';
import { Icon } from '../shared/icon';
import { keyText } from '../shared/shortcuts';
import { Manage } from '../dialogs/manage.service';

@Component({
  selector: 'header[takTopBar]',
  imports: [Icon, ActivityView],
  host: { class: 'bar' },
  template: `
    @let snap = store.snap();
    <h1 class="sr">Tak</h1>
    <div class="bar-left">
      <div class="logo">
        <svg [takIcon]="['c:6,5,2.5', 'c:6,19,2.5', 'c:18,9,2.5', 'M6 7.5v9', 'M18 11.5c0 4-6 3-12 5']" [size]="22"></svg>
        <span>Tak</span>
      </div>
      <span id="busy" class="sr" role="status" aria-live="polite">{{ busyText() }}</span>
      <tak-activity mode="bar" />
    </div>

    <!-- In the middle: which repository is open, with fetch next to it. -->
    <div class="bar-mid">
      <div class="menu-wrap">
        <button type="button" id="repo-btn" class="btn" [attr.aria-expanded]="store.menu() === 'repo'" aria-controls="repo-menu" (click)="openRepoMenu()">
          <span id="repo-name" class="strong">{{ snap ? snap.name : t('No repository') }}</span>
          <span id="repo-branch" class="mono muted">{{ snap ? snap.branch || t('detached HEAD') : '' }}</span>
          <svg takIcon="down" [size]="14"></svg>
        </button>
      </div>
      <!-- Fetch, pull and push together: they keep the branch in step with origin. -->
      <div class="sync" role="group" [attr.aria-label]="t('Sync with origin')">
        <button type="button" id="fetch-btn" class="btn icon" [attr.aria-label]="t('Fetch all')" [disabled]="!snap || !snap.hasRemote || store.busyNow()" [title]="fetchTitle()" (click)="work.fetchAll()">
          <svg [takIcon]="['M12 4v12', 'M7 11l5 5 5-5', 'M5 20h14']"></svg>
        </button>
        @let behind = snap?.upstream ? snap.behind : 0;
        @let ahead = snap?.upstream ? snap.ahead : 0;
        <button type="button" id="pull-btn" class="btn" [disabled]="!snap || store.busyNow() || !snap.upstream" [attr.aria-label]="behind ? t('Pull: {n} new on origin', { n: behind }) : t('Pull')" [title]="snap?.upstream ? t('Pull') + ' (' + keyText('pull') + ')' : t('This branch has no upstream')" (click)="work.pull()">
          <svg [takIcon]="['M12 5v14', 'M6 13l6 6 6-6']" [size]="15"></svg>
          <span class="sync-label">{{ t('Pull') }}</span>
          @if (behind) {<span id="pull-count" class="sync-count due" aria-hidden="true">{{ behind }}</span>}
        </button>
        <button type="button" id="push-btn" class="btn" [disabled]="!snap || store.busyNow() || !snap.branch || !snap.hasRemote" [attr.aria-label]="ahead ? t('Push: {n} not on origin yet', { n: ahead }) : t('Push')" [title]="t('Push')" (click)="manage.smartPush()">
          <svg [takIcon]="['M12 19V5', 'M6 11l6-6 6 6']" [size]="15"></svg>
          <span class="sync-label">{{ t('Push') }}</span>
          @if (ahead) {<span id="push-count" class="sync-count" aria-hidden="true">{{ ahead }}</span>}
        </button>
      </div>
      <button type="button" id="vscode-btn" class="btn icon" [attr.aria-label]="t('Open in VS Code')" [disabled]="!snap" [title]="t('Open in VS Code') + ' (' + keyText('vscode') + ')'" (click)="work.openInVsCode()">
        <svg [takIcon]="['M8 7l-5 5 5 5', 'M16 7l5 5-5 5', 'M14 4l-4 16']"></svg>
      </button>
    </div>

    <div class="bar-right">
      <button type="button" id="theme-btn" class="btn icon" [attr.aria-label]="themeLabel()" [title]="themeLabel()" (click)="work.setTheme(!store.light())"><svg [takIcon]="store.light() ? 'moon' : 'sun'"></svg></button>
      <button type="button" id="keys-btn" class="btn icon strong" aria-haspopup="dialog" [attr.aria-label]="t('Keyboard shortcuts')" [title]="t('Keyboard shortcuts')" (click)="keys.open()">?</button>
      <button type="button" id="settings-btn" class="btn icon" [attr.aria-label]="t('Settings')" [title]="t('Settings')" (click)="openSettings()">
        <svg [takIcon]="['M4 7h10', 'M18 7h2', 'c:16,7,2', 'M4 17h2', 'M10 17h10', 'c:8,17,2']"></svg>
      </button>
      <div class="menu-wrap">
        <button type="button" id="acc-btn" class="btn" [attr.aria-expanded]="store.menu() === 'acc'" aria-controls="acc-menu" (click)="ui.openMenu('acc')">
          <span id="acc-dot" class="dot" [class]="'dot' + (account() ? ' ' + account()!.provider : '')" aria-hidden="true"></span>
          <span id="acc-label">{{ account() ? account()!.id + ' · ' + provider(account()!.provider) : t('No account') }}</span>
          <svg takIcon="down" [size]="14"></svg>
        </button>
        <div id="acc-menu" class="menu right in" [hidden]="store.menu() !== 'acc'">
          <div class="menu-title">{{ t('Switch account') }}</div>
          <div class="menu-note muted small">{{ t('Each account has its own repositories. Switching opens where you left off.') }}</div>
          <div id="acc-list" class="menu-list" role="group" [attr.aria-label]="t('Accounts')">
            @for (a of store.accounts(); track a.id) {
              @let current = a.id === store.account();
              <button type="button" role="menuitemradio" class="item" [class.current]="current" [attr.aria-checked]="current" [disabled]="store.busyNow()" (click)="workspace.switchAccount(a.id)">
                <span [attr.class]="'dot ' + (a.provider)" aria-hidden="true"></span>
                <span class="col">
                  <span [class.strong]="current">{{ a.id }} · {{ provider(a.provider) }}</span>
                  <span class="small muted">{{ accountLine(a, current) }}</span>
                </span>
                @if (current) {<svg takIcon="check"></svg>}
              </button>
            } @empty {
              <div class="empty">{{ t('No accounts yet. Add one via "Manage accounts".') }}</div>
            }
          </div>
          <div id="acc-identity" class="menu-note muted" [hidden]="!snap">{{ identity() }}</div>
          <div id="acc-move" [hidden]="!others().length">
            @if (others().length && snap) {
              <div id="acc-move-title" class="menu-title">{{ t('Move {name} to another account', { name: snap.name }) }}</div>
              <div id="acc-move-list" class="menu-list">
                @for (a of others(); track a.id) {
                  <button type="button" class="item" [disabled]="store.busyNow()" (click)="workspace.moveRepo(a.id)">
                    <span [attr.class]="'dot ' + (a.provider)" aria-hidden="true"></span>
                    <span>{{ a.id }} · {{ provider(a.provider) }}{{ snap.suggested.includes(a.id) ? ' · ' + t('matches the remote') : '' }}</span>
                  </button>
                }
              </div>
            }
          </div>
          <div class="menu-foot">
            <button type="button" id="acc-manage" class="btn grow" (click)="accounts.open()">{{ t('Manage accounts…') }}</button>
          </div>
        </div>
      </div>
    </div>
  `,
})
export class TopBar {
  protected readonly store = inject(Store);
  protected readonly ui = inject(Ui);
  protected readonly work = inject(Work);
  protected readonly manage = inject(Manage);
  protected readonly workspace = inject(Workspace);
  protected readonly keys = inject(KeysDialogService);
  protected readonly accounts = inject(AccountsDialogService);
  private readonly found = inject(Found);
  private readonly i18n = inject(I18n);
  protected readonly t = this.i18n.t;
  protected readonly keyText = keyText;

  private readonly activity = inject(Activity);

  protected readonly account = this.store.currentAccount;
  /// For screen readers: the action and its step, without the percentages that change all the time.
  protected readonly busyText = computed(() => {
    const busy = this.store.busy();
    if (!busy) return '';
    const step = this.activity.step();
    return step ? `${busy}… ${step}` : `${busy}…`;
  });
  protected readonly others = computed(() => (this.store.snap() ? this.store.accounts().filter((a) => a.id !== this.store.account()) : []));

  protected provider(p: string): string {
    return providerName(p, this.t);
  }

  protected themeLabel(): string {
    return this.t(this.store.light() ? 'Switch to dark mode' : 'Switch to light mode');
  }

  protected fetchTitle(): string {
    const snap = this.store.snap();
    return snap && !snap.hasRemote ? this.t('This repository has no remote') : `${this.t('Fetch all')} (${keyText('fetch')})`;
  }

  protected identity(): string {
    const snap = this.store.snap();
    if (!snap) return '';
    return snap.identityName || snap.identityEmail
      ? this.t('Commits are made as {name} <{email}>', { name: snap.identityName || this.t('(no name)'), email: snap.identityEmail || this.t('no email') })
      : this.t('No name or email is set for commits.');
  }

  protected accountLine(a: Account, current: boolean): string {
    const snap = this.store.snap();
    const w = current ? null : this.workspace.wsLoad(a.id);
    const where = current ? (snap ? snap.name : '') : w!.repo ? baseName(w!.repo) : this.t('no repository open');
    return [`${a.name} <${a.email}>`, where].filter(Boolean).join(' · ');
  }

  protected openRepoMenu(): void {
    this.ui.openMenu('repo');
    if (this.store.menu() === 'repo') this.found.load();
  }

  protected openSettings(): void {
    (document.getElementById('settings-dialog') as HTMLDialogElement).showModal();
  }
}
