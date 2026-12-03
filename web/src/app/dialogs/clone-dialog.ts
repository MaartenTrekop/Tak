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
        @if (cl.mode === 'list') {
          <div class="field"><label for="c-search">{{ t('Search') }}</label><input id="c-search" type="text" autocomplete="off" spellcheck="false" [placeholder]="t('Name or description')" [value]="cl.query" [disabled]="!searchable()" (input)="setQuery($event)"></div>
        }
      </div>
      @if (cl.accounts.length) {
        <div class="segs" role="tablist" [attr.aria-label]="t('Clone from')">
          <button type="button" id="c-mode-list" role="tab" class="seg" [class.on]="cl.mode === 'list'" [attr.aria-selected]="cl.mode === 'list'" (click)="clone.setMode('list')">{{ t('From the account') }}</button>
          <button type="button" id="c-mode-url" role="tab" class="seg" [class.on]="cl.mode === 'url'" [attr.aria-selected]="cl.mode === 'url'" (click)="clone.setMode('url')">{{ t('From an address') }}</button>
        </div>
      }
      <div id="clone-body" class="col">
        @if (!cl.accounts.length) {
          <p class="muted">{{ t('Add an account first via "Manage accounts".') }}</p>
        } @else if (cl.mode === 'url') {
          <div class="field wide"><label for="c-url">{{ t('Address') }}</label>
            <input id="c-url" type="text" class="mono" autocomplete="off" spellcheck="false" placeholder="https://dev.azure.com/org/project/_git/repo" [value]="cl.url" (input)="setUrl($event)"></div>
          <p class="small muted">{{ t('An https or ssh address, as shown by the Clone button on GitHub, Azure DevOps or another server. The clone is linked to the account above.') }}</p>
        } @else if (account && account.provider !== 'github' && account.provider !== 'azure') {
          <p class="muted">{{ t('Tak can list the repositories of GitHub and Azure DevOps accounts. For {provider}, clone from an address.', { provider: provider(account.provider) }) }}</p>
        } @else if (cl.loading) {
          <p class="muted">{{ t('Loading repositories…') }}</p>
        } @else {
          @if (account?.provider === 'azure' && cl.organization) {
            <div class="row small"><span class="muted grow">{{ t('Organization {organization}', { organization: cl.organization }) }}</span><button type="button" id="c-az-forget" class="link" [disabled]="store.busyNow()" (click)="clone.forgetAzure()">{{ t('Remove token') }}</button></div>
          }
          @if (cl.error) {
            <p class="warn-text">{{ i18n.noticeText(cl.error) }}</p>
          } @else if (!cl.hasToken && account?.provider === 'azure') {
            <div class="col">
              <p class="muted">{{ t('To list the repositories of {account}, Tak needs the Azure DevOps organization and a personal access token. Tak keeps the token in the secret store of this computer and also uses it to clone over HTTPS.', { account: account?.id }) }}</p>
              <p class="small muted">{{ t('Create the token in Azure DevOps under User settings → Personal access tokens, with the scope Code: Read.') }}</p>
              <form id="c-az-form" class="col" (submit)="saveAzure($event, org, aztoken)">
                <label for="c-az-org" class="sr">{{ t('Organization') }}</label>
                <input #org id="c-az-org" type="text" class="mono" autocomplete="off" spellcheck="false" [placeholder]="t('Organization, or https://dev.azure.com/organization')">
                <div class="row">
                  <label for="c-az-token" class="sr">{{ t('Personal access token') }}</label>
                  <input #aztoken id="c-az-token" type="password" class="mono grow" autocomplete="off" spellcheck="false" [placeholder]="t('Personal access token')">
                  <button type="submit" class="btn primary" [disabled]="store.busyNow()">{{ t('Save token') }}</button>
                </div>
              </form>
            </div>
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
                @for (r of hits.slice(0, 200); track r.key) {
                  @let on = r.key === cl.selected;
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
        <button type="button" id="clone-go" class="btn primary" [disabled]="store.busyNow() || !clone.what() || !cl.parent || !cl.name.trim()" (click)="clone.go()">{{ t('Clone') }}</button>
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
    const cl = this.clone.state();
    return !!account && cl.mode === 'list' && (account.provider === 'github' || account.provider === 'azure') && cl.hasToken;
  });

  protected readonly target = computed(() => {
    const cl = this.clone.state();
    return cl.parent && cl.name ? `${cl.parent.replace(/[\\/]+$/, '')}${cl.parent.includes('\\') ? '\\' : '/'}${cl.name}` : '';
  });

  protected readonly how = computed(() => {
    const account = this.clone.account();
    const cl = this.clone.state();
    if (!account) return '';
    const ssh = this.t('Over SSH with the key of {account}.', { account: account.id });
    const token = this.t('Over HTTPS with the Azure DevOps token of {account}.', { account: account.id });
    const manager = this.t('Over HTTPS with the credential manager of Git.');
    if (cl.mode === 'url') {
      const url = cl.url.trim();
      if (!url) return '';
      if (!url.startsWith('https://')) return account.sshKey ? ssh : this.t('Over SSH.');
      return isAzureUrl(url) && account.provider === 'azure' && cl.organization ? token : manager;
    }
    if (account.provider === 'github') return account.sshKey ? ssh : manager;
    if (account.provider === 'azure') return account.sshKey ? ssh : token;
    return '';
  });

  protected provider(p: string): string {
    return providerName(p, this.t);
  }

  protected repoMeta(r: RemoteRepo): string {
    const t = this.t;
    if (r.project !== undefined) {
      return [r.defaultBranch || null, r.size ? sizeText(r.size) : null].filter(Boolean).join(' · ');
    }
    return [r.private ? t('private') : t('public'), r.fork ? t('fork') : null, r.archived ? t('archived') : null, r.pushedAt ? when(Date.parse(r.pushedAt) / 1000, this.i18n.lang()) : null].filter(Boolean).join(' · ');
  }

  protected close(): void {
    (document.getElementById('clone-dialog') as HTMLDialogElement).close();
  }

  protected setQuery(event: Event): void {
    this.clone.patch({ query: (event.target as HTMLInputElement).value });
  }

  protected setUrl(event: Event): void {
    this.clone.setUrl((event.target as HTMLInputElement).value);
  }

  protected async saveAzure(event: Event, org: HTMLInputElement, token: HTMLInputElement): Promise<void> {
    event.preventDefault();
    const value = token.value;
    token.value = '';
    await this.clone.saveAzure(org.value, value);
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

/// The same hosts as `Provider::from_url` on the Rust side.
function isAzureUrl(url: string): boolean {
  const host = (url.split('://')[1] || '').split('/')[0].split('@').pop()?.split(':')[0].toLowerCase() || '';
  return host === 'dev.azure.com' || host.endsWith('.visualstudio.com');
}

function sizeText(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
