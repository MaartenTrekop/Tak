import { Injectable, effect, inject, untracked } from '@angular/core';

import { I18n } from './i18n';
import { Versioned } from './lazy';
import { Prefs } from './prefs';
import { Store } from './store';
import { Tauri } from './tauri';
import { Ui } from './ui';
import { Workspace } from './workspace';

export interface FoundRepo {
  name: string;
  path: string;
}

/// The folder with repositories per account. Per account you can choose a folder where your
/// repositories already live (for example your work folder). Tak shows its contents in the
/// repository menu and on the start screen, and clones into it by default.
@Injectable({ providedIn: 'root' })
export class Found extends Versioned<{ folder: string | null; list: FoundRepo[]; error: unknown; loading: boolean; query: string }> {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly prefs = inject(Prefs);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly workspace = inject(Workspace);
  private seq = 0;

  constructor() {
    super({ folder: null, list: [], error: null, loading: false, query: '' });
    // Another account has another folder.
    effect(() => {
      this.store.account();
      this.store.accounts();
      untracked(() => {
        if (this.raw.folder !== this.repoFolder() && !this.raw.loading) this.load();
      });
    });
  }

  repoFolder(): string | null {
    const account = this.store.account();
    return account ? this.workspace.wsLoad(account).folder : this.prefs.get<string | null>('tak.folder', null);
  }

  async load(): Promise<void> {
    const folder = this.repoFolder();
    const seq = ++this.seq;
    if (!folder) {
      this.patch({ folder: null, list: [], error: null, loading: false });
      return;
    }
    if (this.raw.folder !== folder) this.raw.query = '';
    this.patch({ folder, loading: true, error: null });
    let list: FoundRepo[] = [];
    let error: unknown = null;
    try {
      list = await this.tauri.invoke<FoundRepo[]>('scan_repos', { folder });
    } catch (e) {
      error = e;
    }
    if (seq !== this.seq) return;
    this.patch({ list, error, loading: false });
  }

  async choose(): Promise<void> {
    const t = this.i18n.t;
    this.ui.closeMenu();
    let folder: string | null = null;
    try {
      folder = await this.tauri.invoke<string | null>('pick_folder');
    } catch (e) {
      this.ui.note(this.i18n.noticeText(e), 'error');
    }
    if (!folder) return;
    const account = this.store.account();
    if (account) this.workspace.wsSet(account, { ...this.workspace.wsLoad(account), folder });
    else this.prefs.set('tak.folder', folder);
    await this.load();
    this.ui.note(account
      ? t('Repositories of {id} are in {folder}.', { id: account, folder })
      : t('Tak shows the repositories in {folder}.', { folder }), 'ok');
  }
}
