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

export interface RemoteRepo {
  fullName: string;
  name: string;
  description: string;
  private: boolean;
  fork: boolean;
  archived: boolean;
  pushedAt: string;
}

interface CloneState {
  accounts: Account[];
  account: string | null;
  hasToken: boolean;
  repos: RemoteRepo[] | null;
  error: unknown;
  loading: boolean;
  query: string;
  selected: string | null;
  name: string;
  nameTouched: boolean;
  parent: string | null;
}

/// Een repository van een account klonen. Voor GitHub haalt Tak de lijst op met het
/// token van dat account (hetzelfde token als voor Pipelines). Klonen gaat via SSH als
/// het account een sleutel heeft, anders via HTTPS; de kloon wordt meteen aan het account
/// gekoppeld.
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
      accounts: [], account: null, hasToken: false, repos: null, error: null, loading: false,
      query: '', selected: null, name: '', nameTouched: false, parent: null,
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
    const github = cl.accounts.filter((a) => a.provider === 'github');
    const pick = cl.accounts.find((a) => a.id === linked && a.provider === 'github') || github[0] || cl.accounts[0] || null;
    cl.account = pick ? pick.id : null;
    Object.assign(cl, { query: '', selected: null, name: '', nameTouched: false });
    const folder = this.found.repoFolder();
    if (folder) cl.parent = folder;
    this.touch();
    this.dialog()?.showModal();
    await this.loadAccount();
  }

  setAccount(id: string): void {
    this.raw.account = id;
    this.loadAccount();
  }

  async loadAccount(): Promise<void> {
    const cl = this.raw;
    this.patch({ repos: null, error: null, hasToken: false, selected: cl.nameTouched ? cl.selected : null });
    const account = cl.accounts.find((a) => a.id === cl.account);
    if (!account || account.provider !== 'github') return;
    this.patch({ loading: true });
    try {
      cl.hasToken = await this.tauri.invoke<boolean>('account_has_token', { account: account.id });
      if (cl.hasToken) cl.repos = await this.tauri.invoke<RemoteRepo[]>('account_repos', { account: account.id });
    } catch (e) {
      cl.error = e;
    }
    this.patch({ loading: false });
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
    cl.selected = repo.fullName;
    if (!cl.nameTouched) cl.name = repo.name;
    this.touch();
  }

  async chooseFolder(): Promise<void> {
    const folder = await this.tauri.invoke<string | null>('pick_folder');
    if (!folder) return;
    this.prefs.set('tak.cloneParent', folder);
    this.patch({ parent: folder });
  }

  async go(): Promise<void> {
    const cl = this.raw;
    const account = cl.account;
    const fullName = cl.selected;
    const name = cl.name.trim();
    if (!account || !fullName || !cl.parent || !name) return;
    const t = this.i18n.t;
    let result: { path: string; warnings: unknown[] } | null = null;
    await this.ui.act(t('Cloning {name}', { name: fullName }), async () => {
      result = await this.tauri.invoke('clone_repo', { account, fullName, parent: cl.parent, name });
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
