import { Component, ElementRef, computed, inject, viewChild } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Store } from '../../core/store';
import { Ui } from '../../core/ui';
import { when } from '../../shared/format';
import { Icon } from '../../shared/icon';
import { PLATFORM } from '../../shared/shortcuts';
import { PrFilter, PrRole, PullRequest, Pulls, prTone } from './pulls.service';

const FILTERS: [PrFilter, string][] = [['active', 'Active'], ['completed', 'Completed'], ['abandoned', 'Abandoned'], ['all', 'All']];

const ROLES: [PrRole, string][] = [['mine', 'Created by me'], ['review', 'To review']];

@Component({
  selector: 'div[takPullsPage]',
  imports: [Icon],
  template: `
    @let pr = svc.state();
    <section class="panel col" id="pr-setup" [hidden]="!setup()">
      @if (pr.org === undefined) {
        <p class="muted">{{ pr.error ? i18n.noticeText(pr.error) : t('Loading…') }}</p>
      } @else if (!pr.account) {
        <h2>{{ t('Pull requests') }}</h2>
        <p class="muted">{{ t('Choose an account first. The pull requests are those of the active account.') }}</p>
        <button type="button" class="btn primary start" (click)="ui.openMenu('acc')">{{ t('Choose account') }}</button>
      } @else if (pr.provider !== 'azure') {
        <h2>{{ t('Pull requests') }}</h2>
        <p class="muted">{{ t('Pull requests work for Azure DevOps accounts for now. Switch to an Azure DevOps account in the account menu.') }}</p>
        <button type="button" class="btn start" (click)="ui.openMenu('acc')">{{ t('Choose account') }}</button>
      } @else {
        <h2>{{ t('Connect Azure DevOps for account {account}', { account: pr.account }) }}</h2>
        <p class="muted">{{ t('To list your pull requests, Tak needs the organization and a personal access token. Tak keeps the token in {store} and never shows it again. It is the same token as in the clone dialog.', { store: secretStore() }) }}</p>
        <ol class="steps-text small">
          <li>{{ t('Create a personal access token in Azure DevOps, under User settings → Personal access tokens.') }}</li>
          <li>{{ t('Give it one scope: Code: Read.') }}</li>
          <li>{{ t('Paste it below with the name of your organization.') }}</li>
        </ol>
        <form id="pr-token-form" class="row" (submit)="connect($event)">
          <label for="pr-org" class="sr">{{ t('Organization') }}</label>
          <input #org id="pr-org" type="text" class="grow" autocomplete="off" spellcheck="false" [placeholder]="t('Organization')">
          <label for="pr-token" class="sr">{{ t('Personal access token') }}</label>
          <input #token id="pr-token" type="password" class="mono grow" autocomplete="off" spellcheck="false" [placeholder]="t('Personal access token')">
          <button type="submit" class="btn primary" [disabled]="store.busyNow()">{{ t('Save token') }}</button>
        </form>
      }
    </section>

    <section class="panel col" id="pr-list-panel" [attr.aria-label]="t('Pull requests')" [hidden]="setup()">
      <div class="panel-head">
        <div class="col tight grow">
          <h2>{{ t('Pull requests') }}</h2>
          <span id="pr-meta" class="small muted">{{ meta() }}</span>
        </div>
        <div class="segs" role="group" [attr.aria-label]="t('Whose pull requests')">
          @for (r of roles; track r[0]) {
            <button type="button" [id]="'pr-role-' + r[0]" class="seg" [class.on]="pr.role === r[0]" [attr.aria-pressed]="pr.role === r[0]" (click)="svc.setRole(r[0])">{{ t(r[1]) }}@if (r[0] === 'review' && pr.toReview) {&nbsp;<span class="count">{{ pr.toReview }}</span>}</button>
          }
        </div>
        <div class="segs" role="group" [attr.aria-label]="t('Which pull requests')">
          @for (f of filters; track f[0]) {
            <button type="button" [id]="'pr-filter-' + f[0]" class="seg" [class.on]="pr.filter === f[0]" [attr.aria-pressed]="pr.filter === f[0]" (click)="svc.setFilter(f[0])">{{ t(f[1]) }}</button>
          }
        </div>
        <button type="button" id="pr-refresh" class="btn icon" [attr.aria-label]="t('Refresh')" [title]="t('Refresh')" [disabled]="pr.loading" (click)="svc.load(false, true)">
          <svg [takIcon]="['M20 12a8 8 0 1 1-2.34-5.66', 'M20 4v5h-5']"></svg>
        </button>
      </div>
      @if (pr.error; as e) {
        <div class="pl-error" role="alert">
          <svg takIcon="warn"></svg>
          <span class="grow">{{ i18n.noticeText(e) }}</span>
          @if (e.code === 'az_unauthorized') {<button type="button" class="btn" (click)="replaceToken()">{{ t('Replace token') }}</button>}
          <button type="button" class="btn" (click)="svc.load()">{{ t('Try again') }}</button>
        </div>
      }
      @if (pr.skipped.length) {
        <div class="pl-error" id="pr-skipped" role="status">
          <svg takIcon="warn"></svg>
          <span class="grow">{{ t('No answer from {projects}. Pull requests in there are missing here.', { projects: pr.skipped.join(', ') }) }}</span>
          <button type="button" class="btn" [disabled]="pr.loading" (click)="svc.load()">{{ t('Try again') }}</button>
        </div>
      }
      <div class="commit-wrap"><div id="pr-list" class="pr-list">
        @if (pr.loading && !pr.pulls.length) {
          <p class="empty">{{ t('Loading pull requests…') }}</p>
        } @else if (!pr.pulls.length && !pr.error) {
          <p class="empty">{{ emptyText() }}</p>
        } @else {
          @for (g of svc.groups(); track g.key) {
            <h3 class="pr-group">{{ g.label }} <span class="count">{{ g.pulls.length }}</span></h3>
            <ol class="pr-rows">
              @for (p of g.pulls; track p.id) {
                <li>
                  <button type="button" class="pl-run pr-row" [class.selected]="p.id === pr.selected" [attr.aria-pressed]="p.id === pr.selected" (click)="svc.pick(p.id)">
                    <span [attr.class]="'pl-dot ' + dot(p)" aria-hidden="true"></span>
                    <span class="col grow" style="gap:0">
                      <span class="pl-title">{{ p.title }}</span>
                      <span class="small muted pr-line">!{{ p.id }} · <span class="mono">{{ p.sourceBranch }} → {{ p.targetBranch }}</span></span>
                    </span>
                    <span class="pr-votes" [attr.aria-label]="votesLabel(p)">
                      @for (r of p.reviewers.slice(0, 4); track $index) {
                        <span class="pr-av" [title]="shown(r.name) + ': ' + svc.voteText(r.vote)">{{ initials(r.name) }}<span [attr.class]="'pr-vote ' + r.vote"></span></span>
                      }
                      @if (p.reviewers.length > 4) {<span class="small muted">+{{ p.reviewers.length - 4 }}</span>}
                    </span>
                    <span [attr.class]="'small pl-state pr-state ' + rowTone(p)">{{ rowText(p) }}</span>
                    <span class="small muted pl-when">{{ whenIso(p.closed || p.created) }}</span>
                  </button>
                </li>
              }
            </ol>
          }
        }
      </div></div>
      <div class="row pl-foot"><button type="button" id="pr-remove" class="link small" [class.danger]="pr.confirmRemove" (click)="svc.removeToken()">{{ pr.confirmRemove ? t('Remove the token? Click again') : t('Remove token') }}</button></div>
    </section>

    <section class="panel col" id="pr-detail" [attr.aria-label]="t('Pull request')" [hidden]="setup() || !selected()">
      @if (selected(); as p) {
        <div class="panel-head">
          <div class="col tight grow">
            <span [attr.class]="'menu-title pl-state ' + tone(p)">{{ svc.stateText(p) }}</span>
            <h3>{{ p.title }}</h3>
            <span class="small muted">!{{ p.id }} · {{ p.project }} / {{ p.repository }} · <span class="mono">{{ p.sourceBranch }} → {{ p.targetBranch }}</span> · {{ t('opened {when}', { when: whenIso(p.created) }) }}</span>
          </div>
          @if (p.status === 'active') {
            <button type="button" id="pr-checkout" class="btn" [disabled]="!p.localRemote || store.busyNow()" [title]="p.localRemote ? '' : t('Open this repository in Tak to check out its branch.')" (click)="svc.checkout(p)">{{ t('Check out branch') }}</button>
          }
          <button type="button" class="btn" [disabled]="!p.url" (click)="svc.copyLink(p)">{{ t('Copy link') }}</button>
          <button type="button" id="pr-open" class="btn" [disabled]="!p.url" (click)="svc.open(p)">{{ t('Open in Azure DevOps') }}</button>
        </div>
        <div class="pr-body">
          <div class="col pr-side">
            <span class="small strong muted">{{ t('Reviewers') }}</span>
            @for (r of p.reviewers; track $index) {
              <div class="pr-reviewer">
                <span class="pr-av" aria-hidden="true">{{ initials(r.name) }}<span [attr.class]="'pr-vote ' + r.vote"></span></span>
                <span class="grow">{{ shown(r.name) }}@if (r.required) {<span class="small muted"> · {{ t('required') }}</span>}</span>
                <span [attr.class]="'small strong pr-vote-text ' + r.vote">{{ svc.voteText(r.vote) }}</span>
              </div>
            } @empty {
              <span class="small muted">{{ t('No reviewers yet.') }}</span>
            }
            @if (p.status === 'active') {
              <span class="small strong muted pr-sub">{{ t('Merge') }}</span>
              <div class="pr-reviewer">
                <span [attr.class]="'pl-dot ' + (p.mergeStatus === 'succeeded' ? 'ok' : p.mergeStatus === 'conflicts' || p.mergeStatus === 'failure' ? 'bad' : 'waiting')" aria-hidden="true"></span>
                <span class="grow">{{ svc.mergeText(p.mergeStatus) }}</span>
              </div>
            }
          </div>
          <div class="col pr-desc">
            <span class="small strong muted">{{ t('Description') }}</span>
            @if (p.description) {
              <p class="pr-text">{{ p.description }}</p>
            } @else {
              <span class="small muted">{{ t('No description.') }}</span>
            }
          </div>
        </div>
      }
    </section>
  `,
})
export class PullsPage {
  protected readonly svc = inject(Pulls);
  protected readonly store = inject(Store);
  protected readonly i18n = inject(I18n);
  protected readonly ui = inject(Ui);
  protected readonly t = this.i18n.t;
  protected readonly tone = prTone;
  protected readonly filters = FILTERS;
  protected readonly roles = ROLES;

  private readonly orgInput = viewChild<ElementRef<HTMLInputElement>>('org');
  private readonly tokenInput = viewChild<ElementRef<HTMLInputElement>>('token');

  protected readonly setup = computed(() => {
    const pr = this.svc.state();
    return !pr.account || pr.provider !== 'azure' || !pr.org;
  });
  protected readonly selected = computed<PullRequest | null>(() => {
    const pr = this.svc.state();
    return pr.pulls.find((p) => p.id === pr.selected) || null;
  });

  protected secretStore(): string {
    const t = this.t;
    return ({ windows: t('Windows Credential Manager'), mac: t('the macOS Keychain'), linux: t('the Secret Service of your desktop') } as Record<string, string>)[PLATFORM];
  }

  protected meta(): string {
    const pr = this.svc.state();
    const updated = pr.loaded
      ? this.t('updated {time}', { time: new Date(pr.loaded).toLocaleTimeString(this.i18n.lang() === 'nl' ? 'nl-NL' : 'en-GB', { hour: '2-digit', minute: '2-digit', second: '2-digit' }) })
      : '';
    return [this.t('Azure DevOps · organization {org} via account {account}', { org: pr.org, account: pr.account }), updated].filter(Boolean).join(' · ');
  }

  protected emptyText(): string {
    const t = this.t;
    if (this.svc.state().role === 'review') return t('No pull requests with you as a reviewer.');
    return ({
      active: t('You have no open pull requests.'), completed: t('No completed pull requests.'),
      abandoned: t('No abandoned pull requests.'), all: t('You have not created any pull requests yet.'),
    } as Record<PrFilter, string>)[this.svc.state().filter];
  }

  /// In the list to review your own vote counts; otherwise the state of the pull request.
  protected rowText(p: PullRequest): string {
    if (this.svc.state().role !== 'review' || p.status !== 'active' || p.draft || !p.myVote) return this.svc.stateText(p);
    return p.myVote === 'none' ? this.t('Waits for your vote') : this.t('You: {vote}', { vote: this.svc.voteText(p.myVote) });
  }

  protected rowTone(p: PullRequest): string {
    if (this.svc.state().role !== 'review' || p.status !== 'active' || p.draft || !p.myVote) return prTone(p);
    return p.myVote === 'none' ? 'waiting' : 'muted';
  }

  /// The dot reuses the Pipelines colours; a completed pull request is green.
  protected dot(p: PullRequest): string {
    const tone = prTone(p);
    return tone === 'merged' ? 'ok' : tone;
  }

  protected whenIso(iso: string): string {
    return when(Date.parse(iso) / 1000, this.i18n.lang());
  }

  /// Azure DevOps names teams as `[Project]\Team`; the project is already in the heading.
  protected shown(name: string): string {
    return name.replace(/^\[[^\]]*\]\\/, '');
  }

  protected initials(name: string): string {
    const words = this.shown(name).split(/[\s.\\_-]+/).filter(Boolean);
    return ((words[0]?.[0] || '') + (words.length > 1 ? words[words.length - 1][0] : '')).toUpperCase() || '?';
  }

  protected votesLabel(p: PullRequest): string {
    return p.reviewers.map((r) => `${this.shown(r.name)}: ${this.svc.voteText(r.vote)}`).join(', ');
  }

  protected async connect(event: Event): Promise<void> {
    event.preventDefault();
    const org = this.orgInput()?.nativeElement;
    const token = this.tokenInput()?.nativeElement;
    if (!org || !token) return;
    const value = token.value;
    token.value = '';
    await this.svc.connect(org.value, value);
  }

  protected replaceToken(): void {
    this.svc.raw.confirmRemove = true;
    this.svc.removeToken();
  }
}
