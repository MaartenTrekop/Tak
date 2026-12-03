import { Injectable, inject } from '@angular/core';

import { Found } from '../core/found';
import { I18n } from '../core/i18n';
import { Versioned } from '../core/lazy';
import { Prefs } from '../core/prefs';
import { Store } from '../core/store';
import { Tauri } from '../core/tauri';
import { Account } from '../core/types';
import { Ui } from '../core/ui';
import { Workspace } from '../core/workspace';

/// A repository in the list. GitHub fills in the first group of optional fields,
/// Azure DevOps the second.
export interface RemoteRepo {
  /// What identifies it when cloning: `owner/name` on GitHub, the id on Azure DevOps.
  key: string;
  fullName: string;
  name: string;
  description: string;
  private?: boolean;
  fork?: boolean;
  archived?: boolean;
  pushedAt?: string;
  project?: string;
  defaultBranch?: string;
  size?: number;
}

export type CloneMode = 'list' | 'url';

/// Providers for which Tak can list the repositories.
export const LISTABLE = ['github', 'azure'];

interface CloneState {
  accounts: Account[];
  account: string | null;
  mode: CloneMode;
  /// GitHub: a token is stored. Azure DevOps: an organization and token are stored.
  hasToken: boolean;
  /// Azure DevOps: the organization of the stored token.
  organization: string | null;
  url: string;
  repos: RemoteRepo[] | null;
  error: unknown;
  loading: boolean;
  query: string;
  selected: string | null;
  name: string;
  nameTouched: boolean;
  parent: string | null;
}

/// Cloning a repository of an account, picked from a list or from an address.
/// For GitHub Tak fetches the list with the token of that account (the same token as
/// for Pipelines); for Azure DevOps with an organization and personal access token.
/// Cloning goes over SSH if the account has a key, otherwise over HTTPS; the clone is
/// linked to the account right away.
@Injectable({ providedIn: 'root' })
export class CloneService extends Versioned<CloneState> {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly prefs = inject(Prefs);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly workspace = inject(Workspace);
  private readonly found = inject(Found);

  constructor() {
    super({
      accounts: [], account: null, mode: 'list', hasToken: false, organization: null, url: '',
      repos: null, error: null, loading: false, query: '', selected: null, name: '', nameTouched: false, parent: null,
    });
    this.raw.parent = this.prefs.get<string | null>('tak.cloneParent', null);
  }

  account = (): Account | null => {
    const cl = this.state();
    return cl.accounts.find((a) => a.id === cl.account) || null;
  };

  private dialog(): HTMLDialogElement | null {
    return document.getElementById('clone-dialog') as HTMLDialogElement | null;
  }

  async open(): Promise<void> {
    this.ui.closeMenu();
    const cl = this.raw;
    try {
      cl.accounts = await this.tauri.invoke<Account[]>('list_accounts');
    } catch (e) {
      this.ui.note(this.i18n.noticeText(e), 'error');
      return;
    }
    const linked = this.store.account() || this.store.snap()?.accountId;
    const of = (p: string) => cl.accounts.find((a) => a.provider === p);
    const pick = cl.accounts.find((a) => a.id === linked && LISTABLE.includes(a.provider)) || of('github') || of('azure') || cl.accounts[0] || null;
    cl.account = pick ? pick.id : null;
    Object.assign(cl, { query: '', selected: null, name: '', nameTouched: false, url: '' });
    cl.mode = pick && !LISTABLE.includes(pick.provider) ? 'url' : 'list';
    const folder = this.found.repoFolder();
    if (folder) cl.parent = folder;
    this.touch();
    this.dialog()?.showModal();
    await this.loadAccount();
  }

  setAccount(id: string): void {
    const cl = this.raw;
    cl.account = id;
    const account = cl.accounts.find((a) => a.id === id);
    if (account && !LISTABLE.includes(account.provider)) cl.mode = 'url';
    this.loadAccount();
  }

  setMode(mode: CloneMode): void {
    this.patch({ mode, selected: null });
    if (!this.raw.nameTouched) this.patch({ name: mode === 'url' ? nameFromUrl(this.raw.url) : '' });
  }

  setUrl(url: string): void {
    const cl = this.raw;
    cl.url = url;
    if (!cl.nameTouched) cl.name = nameFromUrl(url);
    this.touch();
  }

  async loadAccount(): Promise<void> {
    const cl = this.raw;
    this.patch({ repos: null, error: null, hasToken: false, organization: null, selected: null });
    const account = cl.accounts.find((a) => a.id === cl.account);
    if (!account || !LISTABLE.includes(account.provider)) return;
    this.patch({ loading: true });
    try {
      if (account.provider === 'github') {
        cl.hasToken = await this.tauri.invoke<boolean>('account_has_token', { account: account.id });
        if (cl.hasToken) {
          const repos = await this.tauri.invoke<Omit<RemoteRepo, 'key'>[]>('account_repos', { account: account.id });
          cl.repos = repos.map((r) => ({ ...r, key: r.fullName }));
        }
      } else {
        const info = await this.tauri.invoke<{ organization: string | null }>('azure_info', { account: account.id });
        cl.organization = info.organization;
        cl.hasToken = !!info.organization;
        if (cl.hasToken) {
          type AzureRepo = Omit<RemoteRepo, 'key' | 'description'> & { id: string };
          const repos = await this.tauri.invoke<AzureRepo[]>('azure_repos', { account: account.id });
          cl.repos = repos.map(({ id, ...r }) => ({ ...r, key: id, description: '' }));
        }
      }
    } catch (e) {
      cl.error = e;
    }
    this.patch({ loading: false });
  }

  async saveAzure(organization: string, token: string): Promise<void> {
    const account = this.raw.account;
    if (!organization.trim() || !token.trim() || !account) return;
    const t = this.i18n.t;
    await this.ui.act(t('Checking the token'), async () => {
      const [org, n] = await this.tauri.invoke<[string, number]>('azure_connect', { account, organization, token });
      this.ui.note(t('Token saved for {account}. It sees {n} repositories in {organization}.', { account, n, organization: org }), 'ok');
    });
    await this.loadAccount();
  }

  async forgetAzure(): Promise<void> {
    const account = this.raw.account;
    if (!account) return;
    await this.ui.act(this.i18n.t('Removing the token'), async () => {
      await this.tauri.invoke('azure_disconnect', { account });
    });
    await this.loadAccount();
  }

  async saveToken(token: string): Promise<void> {
    const account = this.raw.account;
    if (!token.trim() || !account) return;
    const t = this.i18n.t;
    await this.ui.act(t('Checking the token'), async () => {
      const login = await this.tauri.invoke<string>('pipelines_token_save', { account, token });
      this.ui.note(t('Token saved for {account}. GitHub knows it as {login}.', { account, login }), 'ok');
    });
    await this.loadAccount();
  }

  matches = (): RemoteRepo[] => {
    const cl = this.state();
    const words = cl.query.toLowerCase().split(/\s+/).filter(Boolean);
    return (cl.repos || []).filter((r) => words.every((w) => `${r.fullName} ${r.description}`.toLowerCase().includes(w)));
  };

  pick(repo: RemoteRepo): void {
    const cl = this.raw;
    cl.selected = repo.key;
    if (!cl.nameTouched) cl.name = repo.name;
    this.touch();
  }

  async chooseFolder(): Promise<void> {
    const folder = await this.tauri.invoke<string | null>('pick_folder');
    if (!folder) return;
    this.prefs.set('tak.cloneParent', folder);
    this.patch({ parent: folder });
  }

  /// What is about to be cloned, as shown to the user; empty if nothing is chosen yet.
  what = (): string => {
    const cl = this.state();
    if (cl.mode === 'url') return cl.url.trim();
    return cl.repos?.find((r) => r.key === cl.selected)?.fullName || '';
  };

  async go(): Promise<void> {
    const cl = this.raw;
    const account = cl.account;
    const provider = this.account()?.provider;
    const fullName = this.what();
    const name = cl.name.trim();
    if (!account || !fullName || !cl.parent || !name) return;
    const t = this.i18n.t;
    const parent = cl.parent;
    let result: { path: string; warnings: unknown[] } | null = null;
    await this.ui.act(t('Cloning {name}', { name: fullName }), async () => {
      if (cl.mode === 'url') {
        result = await this.tauri.invoke('clone_from_url', { account, url: fullName, parent, name });
      } else if (provider === 'azure') {
        result = await this.tauri.invoke('azure_clone', { account, id: cl.selected, parent, name });
      } else {
        result = await this.tauri.invoke('clone_repo', { account, fullName: cl.selected, parent, name });
      }
    });
    if (!result) return;
    const done = result as { path: string; warnings: unknown[] };
    this.dialog()?.close();
    await this.workspace.openRepo(done.path);
    const warnings = (done.warnings || []).map(this.i18n.noticeText).join(' ');
    this.ui.note(warnings
      ? t('{repo} is cloned and linked to {account}. Note: {warnings}', { repo: fullName, account, warnings })
      : t('{repo} is cloned and linked to {account}.', { repo: fullName, account }), warnings ? 'info' : 'ok');
  }
}

/// Default folder name for an address: its last part, without `.git`.
export function nameFromUrl(url: string): string {
  const last = url.trim().replace(/[\\/]+$/, '').split(/[/:]/).pop() || '';
  return last.replace(/\.git$/i, '');
}
