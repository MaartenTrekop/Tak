import { Injectable, inject } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Versioned, lazy } from '../../core/lazy';
import { Nav } from '../../core/nav';
import { Store } from '../../core/store';
import { Tauri } from '../../core/tauri';
import { Ui } from '../../core/ui';
import { Work } from '../../core/work';
import { Workspace } from '../../core/workspace';

/// Refresh every 2 minutes while the page is open and the window has focus.
const PR_REFRESH_MS = 120000;

export type PrFilter = 'active' | 'completed' | 'abandoned' | 'all';
export type Vote = 'approved' | 'suggestions' | 'none' | 'waiting' | 'rejected';

export interface Reviewer {
  name: string;
  vote: Vote;
  required: boolean;
  group: boolean;
}

export interface PullRequest {
  id: number;
  title: string;
  description: string;
  project: string;
  repository: string;
  sourceBranch: string;
  targetBranch: string;
  status: 'active' | 'completed' | 'abandoned' | string;
  draft: boolean;
  mergeStatus: string;
  created: string;
  closed: string | null;
  reviewers: Reviewer[];
  url: string;
  /** The remote of the open repository that points at this repository. */
  localRemote: string | null;
}

export interface PrGroup {
  key: string;
  label: string;
  pulls: PullRequest[];
}

interface PrState {
  /** The account the page is about; null without an active account. */
  account: string | null;
  provider: string | null;
  /** The organization; null without a token, undefined while checking. */
  org: string | null | undefined;
  filter: PrFilter;
  pulls: PullRequest[];
  /** The number of active pull requests, for the menu; null when unknown. */
  active: number | null;
  selected: number | null;
  /** Projects that did not answer; their pull requests are missing from the list. */
  skipped: string[];
  error: any;
  loading: boolean;
  loaded: number;
  /** The open repository at the last load; decides which branches can be checked out. */
  repoAt: string | null;
  confirmRemove: boolean;
}

/// Tone of a pull request: the colour of its dot and its state text.
export function prTone(pr: PullRequest): 'ok' | 'bad' | 'running' | 'waiting' | 'muted' | 'merged' {
  if (pr.status === 'completed') return 'merged';
  if (pr.status === 'abandoned') return 'muted';
  if (pr.draft) return 'waiting';
  if (pr.mergeStatus === 'conflicts' || pr.reviewers.some((r) => r.vote === 'rejected' || r.vote === 'waiting')) return 'bad';
  if (pr.reviewers.some((r) => approves(r.vote)) && !pr.reviewers.some((r) => r.required && !approves(r.vote))) return 'ok';
  return 'running';
}

export const approves = (vote: Vote): boolean => vote === 'approved' || vote === 'suggestions';

/// The pull requests the user created on Azure DevOps, for the active account and across
/// every project of its organization; not tied to the open repository. The token is the
/// one from the clone dialog and stays on the Rust side.
@Injectable({ providedIn: 'root' })
export class Pulls extends Versioned<PrState> {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly nav = lazy(Nav);
  private readonly work = lazy(Work);
  private readonly workspace = lazy(Workspace);
  private timer: ReturnType<typeof setTimeout> | null = null;

  constructor() {
    super({
      account: null, provider: null, org: undefined, filter: 'active', pulls: [], skipped: [], active: null, selected: null,
      error: null, loading: false, loaded: 0, repoAt: null, confirmRemove: false,
    });
    window.addEventListener('tak:pr-tick', () => { if (this.visible()) this.load(true); });
    window.addEventListener('blur', () => this.stopTimer());
    window.addEventListener('focus', () => {
      if (!this.visible()) return;
      if (Date.now() - this.raw.loaded > PR_REFRESH_MS) this.load(true);
      else this.schedule();
    });
  }

  /// Old, or (with `repo`) loaded for another open repository.
  private stale(repo = true): boolean {
    return Date.now() - this.raw.loaded > PR_REFRESH_MS || (repo && this.raw.repoAt !== this.store.repo());
  }

  private visible(): boolean {
    return this.store.page() === 'pulls' && !document.hidden && this.store.focused;
  }

  stopTimer(): void {
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
  }

  private schedule(): void {
    this.stopTimer();
    if (!this.visible() || !this.raw.org) return;
    this.timer = setTimeout(() => window.dispatchEvent(new window.Event('tak:pr-tick')), PR_REFRESH_MS);
  }

  /// Opens the page; checks the account and loads the list if it is old.
  async show(): Promise<void> {
    if (!this.store.feat('pulls')) {
      this.nav().showPage('history');
      return;
    }
    this.nav().showPage('pulls');
    const changed = await this.loadInfo();
    if (changed || this.stale()) await this.load();
    else this.schedule();
  }

  /// Which account is active and whether it has an organization and token.
  /// Returns whether the account or organization changed since the last time.
  async loadInfo(): Promise<boolean> {
    const pr = this.raw;
    const account = this.store.currentAccount();
    const before = `${pr.account}|${pr.org}`;
    pr.account = account?.id ?? null;
    pr.provider = account?.provider ?? null;
    if (!account || account.provider !== 'azure') {
      pr.org = null;
    } else {
      try {
        const info = await this.tauri.invoke<{ organization: string | null }>('azure_info', { account: account.id });
        pr.org = info.organization;
        pr.error = null;
      } catch (e) {
        pr.org = null;
        pr.error = e;
      }
    }
    const changed = before !== `${pr.account}|${pr.org}`;
    if (changed) Object.assign(pr, { pulls: [], skipped: [], selected: null, active: null, loaded: 0 });
    this.touch();
    return changed;
  }

  /// Fetches the list. `quiet`: keep the current list on screen without a loading text.
  async load(quiet = false): Promise<void> {
    const pr = this.raw;
    if (!pr.account || !pr.org || pr.loading) return;
    pr.loading = true;
    if (!quiet) this.touch();
    const account = pr.account;
    const filter = pr.filter;
    const repo = this.store.repo();
    try {
      const { pulls, skipped } = await this.tauri.invoke<{ pulls: PullRequest[]; skipped: string[] }>('azure_pull_requests', { account, state: filter, path: repo });
      // The account or filter changed while waiting: this answer is old.
      if (pr.account !== account || pr.filter !== filter) return;
      pr.pulls = pulls;
      pr.skipped = skipped;
      pr.error = null;
      pr.loaded = Date.now();
      pr.repoAt = repo;
      if (filter === 'active') pr.active = pulls.length;
      else if (filter === 'all') pr.active = pulls.filter((p) => p.status === 'active').length;
      if (!pulls.some((p) => p.id === pr.selected)) pr.selected = pulls[0]?.id ?? null;
    } catch (e) {
      pr.error = e;
    } finally {
      pr.loading = false;
      this.touch();
      this.schedule();
    }
  }

  setFilter(filter: PrFilter): void {
    if (this.raw.filter === filter) return;
    this.patch({ filter, pulls: [], skipped: [], selected: null });
    this.load();
  }

  pick(id: number): void {
    this.patch({ selected: id });
  }

  /// Grouped per project and repository, in the order of the newest pull request in each group.
  groups(): PrGroup[] {
    const map = new Map<string, PrGroup>();
    for (const p of this.state().pulls) {
      const key = `${p.project}/${p.repository}`;
      if (!map.has(key)) map.set(key, { key, label: `${p.project} / ${p.repository}`, pulls: [] });
      map.get(key)!.pulls.push(p);
    }
    return [...map.values()];
  }

  stateText(p: PullRequest): string {
    const t = this.i18n.t;
    if (p.status === 'completed') return t('Completed');
    if (p.status === 'abandoned') return t('Abandoned');
    if (p.draft) return t('Draft');
    if (p.mergeStatus === 'conflicts') return t('Merge conflicts');
    if (p.reviewers.some((r) => r.vote === 'rejected')) return t('Rejected');
    if (p.reviewers.some((r) => r.vote === 'waiting')) return t('Waits for you');
    if (!p.reviewers.length) return t('No reviewers yet');
    const ok = p.reviewers.filter((r) => approves(r.vote)).length;
    if (!ok) return t('Waiting for review');
    return t('{ok} of {all} approved', { ok, all: p.reviewers.length });
  }

  voteText(vote: Vote): string {
    const t = this.i18n.t;
    return ({
      approved: t('Approved'), suggestions: t('Approved with suggestions'), none: t('No vote yet'),
      waiting: t('Waiting for author'), rejected: t('Rejected'),
    } as Record<Vote, string>)[vote];
  }

  mergeText(status: string): string {
    const t = this.i18n.t;
    return ({
      succeeded: t('No conflicts'), conflicts: t('Merge conflicts'), queued: t('Being checked'),
      failure: t('Merge check failed'), rejectedByPolicy: t('Blocked by a policy'),
    } as Record<string, string>)[status] || t('Not checked yet');
  }

  open(p: PullRequest): void {
    if (!p.url) return;
    this.tauri.invoke('open_azure', { url: p.url }).catch((e) => this.ui.note(this.i18n.noticeText(e), 'error'));
  }

  copyLink(p: PullRequest): void {
    if (p.url) this.ui.copyText(p.url);
  }

  /// Checks out the source branch in the open repository; fetches first if the branch
  /// is not known yet.
  async checkout(p: PullRequest): Promise<void> {
    if (!p.localRemote || !this.store.repo()) return;
    const name = `${p.localRemote}/${p.sourceBranch}`;
    if (!this.store.isRemote(name)) {
      await this.ui.act(this.i18n.t('Fetching'), async () => {
        await this.tauri.invoke('fetch', { path: this.store.repo() });
        await this.workspace().refresh();
      });
      if (!this.store.isRemote(name)) {
        this.ui.note(this.i18n.t('The branch {name} is not on the remote (anymore).', { name }), 'error');
        return;
      }
    }
    this.nav().showPage('history');
    await this.work().switchBranch(name);
  }

  async connect(organization: string, token: string): Promise<void> {
    const t = this.i18n.t;
    const account = this.raw.account;
    if (!account || !organization.trim() || !token.trim()) return;
    await this.ui.act(t('Checking the token'), async () => {
      const [org] = await this.tauri.invoke<[string, number]>('azure_connect', { account, organization, token });
      this.ui.note(t('Token saved for {account}, organization {org}.', { account, org }), 'ok');
    });
    await this.loadInfo();
    await this.load();
  }

  async removeToken(): Promise<void> {
    const pr = this.raw;
    if (!pr.confirmRemove) {
      this.patch({ confirmRemove: true });
      return;
    }
    pr.confirmRemove = false;
    const account = pr.account;
    await this.ui.act(this.i18n.t('Removing the token'), () => this.tauri.invoke('azure_disconnect', { account }));
    await this.loadInfo();
    this.ui.note(this.i18n.t('The token of {account} was removed from this computer.', { account }), 'ok');
  }

  /// A silent check for the number in the menu, for an Azure account with a token.
  /// Opening another repository does not change that number, so it only asks again when
  /// the account changed or the list is old.
  async checkQuietly(): Promise<void> {
    if (!this.store.feat('pulls')) return;
    const changed = await this.loadInfo();
    const pr = this.raw;
    if (pr.org && pr.filter === 'active' && (changed || this.stale(false))) await this.load(true);
  }
}
