import { Component, computed, inject } from '@angular/core';

import { I18n } from '../core/i18n';
import { Store } from '../core/store';
import { Pipelines } from '../pages/pipelines/pipelines.service';
import { providerName, when } from '../shared/format';
import { ActivityView } from '../shared/activity';
import { Icon } from '../shared/icon';
import { OutsideClose } from '../shared/outside-close';
import { CloneService, RemoteRepo } from './clone.service';

@Component({
  selector: 'tak-clone-dialog',
  imports: [Icon, OutsideClose, ActivityView],
  host: { style: 'display: contents' },
  template: `
    @let cl = clone.state();
    @let account = clone.account();
    <dialog id="clone-dialog" aria-labelledby="clone-title">
      <div class="dialog-head">
        <h2 id="clone-title">{{ t('Clone a repository') }}</h2>
        <button type="button" id="clone-close" class="btn icon" [attr.aria-label]="t('Close')" (click)="close()"><svg takIcon="x" [size]="14"></svg></button>
      </div>
      <div class="fields">
        <div class="field"><label for="c-account">{{ t('Account') }}</label>
          <select id="c-account" [disabled]="!cl.accounts.length" (change)="clone.setAccount($any($event.target).value)">
            @for (a of cl.accounts; track a.id) {<option [value]="a.id" [selected]="a.id === cl.account">{{ a.id }} · {{ provider(a.provider) }}</option>}
          </select></div>
        <div class="field"><label for="c-search">{{ t('Search') }}</label><input id="c-search" type="text" autocomplete="off" spellcheck="false" [placeholder]="t('Name or description')" [value]="cl.query" [disabled]="!searchable()" (input)="setQuery($event)"></div>
      </div>
      <div id="clone-body" class="col">
        @if (!cl.accounts.length) {
          <p class="muted">{{ t('Add an account first via "Manage accounts".') }}</p>
        } @else if (account && account.provider !== 'github') {
          <p class="muted">{{ t('Listing repositories works for GitHub accounts. For {provider}, clone with git in the terminal for now.', { provider: provider(account.provider) }) }}</p>
        } @else if (cl.loading) {
          <p class="muted">{{ t('Loading repositories…') }}</p>
        } @else if (cl.error) {
          <p class="warn-text">{{ i18n.noticeText(cl.error) }}</p>
        } @else if (!cl.hasToken) {
          <div class="col">
            <p class="muted">{{ t('To list the repositories of {account}, Tak needs a GitHub token for it. It is the same token as for Pipelines; Tak keeps it in the secret store of this computer.', { account: account?.id }) }}</p>
            <p class="small muted">{{ t('Give it at least read access to Metadata. For Pipelines too: Actions read and write, Contents read.') }}</p>
            <form id="c-token-form" class="row" (submit)="saveToken($event, token)">
              <label for="c-token" class="sr">{{ t('GitHub token') }}</label>
              <input #token id="c-token" type="password" class="mono grow" autocomplete="off" spellcheck="false" placeholder="github_pat_…">
              <button type="submit" class="btn primary" [disabled]="store.busyNow()">{{ t('Save token') }}</button>
              <button type="button" class="link" (click)="pipelines.openGithub('https://github.com/settings/personal-access-tokens/new')">{{ t('Open GitHub') }}</button>
            </form>
          </div>
        } @else {
          @let hits = clone.matches();
          <div class="col">
            <span class="small muted" role="status">{{ t('{n} of {m} repositories', { n: hits.length, m: cl.repos?.length }) }}</span>
            <div class="menu-list clone-list" role="listbox" [attr.aria-label]="t('Repositories')">
              @for (r of hits.slice(0, 200); track r.fullName) {
                @let on = r.fullName === cl.selected;
                <button type="button" role="option" class="item" [class.current]="on" [attr.aria-selected]="on" (click)="clone.pick(r)">
                  <span class="col">
                    <span class="mono strong">{{ r.fullName }}</span>
                    @if (r.description) {<span class="small">{{ r.description }}</span>}
                    <span class="small muted">{{ repoMeta(r) }}</span>
                  </span>
                  @if (on) {<svg takIcon="check"></svg>}
                </button>
              } @empty {
                <div class="empty">{{ t('No repository matches.') }}</div>
              }
            </div>
          </div>
        }
      </div>
      <div class="fields">
        <div class="field wide">
          <span class="small strong">{{ t('Folder') }}</span>
          <div class="row"><span id="c-parent" class="mono grow" [class.muted]="!cl.parent">{{ cl.parent || t('No folder chosen') }}</span><button type="button" id="c-folder" class="btn" (click)="clone.chooseFolder()">{{ t('Choose folder…') }}</button></div>
        </div>
        <div class="field"><label for="c-name">{{ t('Folder name') }}</label><input id="c-name" type="text" class="mono" autocomplete="off" spellcheck="false" [value]="cl.name" (input)="setName($event)"></div>
      </div>
      <span id="c-target" class="small muted">{{ target() ? t('Clones into {path}', { path: target() }) : '' }}</span>
      <span id="c-how" class="small muted">{{ how() }}</span>
      <tak-activity mode="inline" />
      <div class="row">
        <button type="button" id="clone-go" class="btn primary" [disabled]="store.busyNow() || !searchable() || !cl.selected || !cl.parent || !cl.name.trim()" (click)="clone.go()">{{ t('Clone') }}</button>
        <span id="clone-note" class="small" role="status"></span>
      </div>
    </dialog>
  `,
})
export class CloneDialog {
  protected readonly clone = inject(CloneService);
  protected readonly store = inject(Store);
  protected readonly i18n = inject(I18n);
  protected readonly pipelines = inject(Pipelines);
  protected readonly t = this.i18n.t;

  protected readonly searchable = computed(() => {
    const account = this.clone.account();
    return !!account && account.provider === 'github' && this.clone.state().hasToken;
  });

  protected readonly target = computed(() => {
    const cl = this.clone.state();
    return cl.parent && cl.name ? `${cl.parent.replace(/[\\/]+$/, '')}${cl.parent.includes('\\') ? '\\' : '/'}${cl.name}` : '';
  });

  protected readonly how = computed(() => {
    const account = this.clone.account();
    if (!account || account.provider !== 'github') return '';
    return account.sshKey ? this.t('Over SSH with the key of {account}.', { account: account.id }) : this.t('Over HTTPS with the credential manager of Git.');
  });

  protected provider(p: string): string {
    return providerName(p, this.t);
  }

  protected repoMeta(r: RemoteRepo): string {
    const t = this.t;
    return [r.private ? t('private') : t('public'), r.fork ? t('fork') : null, r.archived ? t('archived') : null, r.pushedAt ? when(Date.parse(r.pushedAt) / 1000, this.i18n.lang()) : null].filter(Boolean).join(' · ');
  }

  protected close(): void {
    (document.getElementById('clone-dialog') as HTMLDialogElement).close();
  }

  protected setQuery(event: Event): void {
    this.clone.patch({ query: (event.target as HTMLInputElement).value });
  }

  protected setName(event: Event): void {
    this.clone.patch({ name: (event.target as HTMLInputElement).value, nameTouched: true });
  }

  protected async saveToken(event: Event, input: HTMLInputElement): Promise<void> {
    event.preventDefault();
    const token = input.value;
    input.value = '';
    await this.clone.saveToken(token);
  }
}
