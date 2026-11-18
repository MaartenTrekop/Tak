import { Injectable, inject } from '@angular/core';

import { Inspect } from '../pages/inspect/inspect.service';
import { Pipelines } from '../pages/pipelines/pipelines.service';
import { Preview } from '../pages/history/preview.service';
import { RulesService } from '../pages/rules/rules.service';
import { Terminals } from '../pages/terminal/terminals.service';
import { baseName } from '../shared/format';
import { I18n } from './i18n';
import { lazy } from './lazy';
import { Nav } from './nav';
import { Prefs } from './prefs';
import { Store } from './store';
import { Tauri } from './tauri';
import { Account, Snapshot } from './types';
import { Ui } from './ui';

const WS_PAGES = ['history', 'rules', 'pipelines'];
const wsKey = (id: string) => `tak.ws.${id}`;

export interface Ws {
  recent: string[];
  repo: string | null;
  page: string;
  branch: string | null;
  folder: string | null;
}

export interface OpenOptions {
  account?: string;
  restore?: Ws;
}

/// Openen en verversen van een repository, en de werkplek per account: elk account onthoudt
/// zijn eigen lijst met repositories, de laatst geopende repository, de pagina en de
/// geselecteerde branch. Wisselen van account zet die stand terug.
@Injectable({ providedIn: 'root' })
export class Workspace {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly prefs = inject(Prefs);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly nav = lazy(Nav);
  private readonly preview = lazy(Preview);
  private readonly rules = lazy(RulesService);
  private readonly pipelines = lazy(Pipelines);
  private readonly terminals = lazy(Terminals);
  private readonly inspect = lazy(Inspect);

  // ---------- Verversen ----------

  applySnapshot(snap: Snapshot): void {
    const s = this.store;
    s.snap.set(snap);
    const names = snap.branches.map((b) => b.name);
    const selected = s.selected();
    if (!selected || !names.includes(selected)) s.selected.set(snap.branch);
    const paths = snap.changes.map((c) => c.path);
    const file = s.file();
    if (!file || !paths.includes(file)) s.file.set(paths[0] || null);
    this.preview().load();
  }

  async refresh(): Promise<void> {
    const repo = this.store.repo();
    if (!repo) return;
    this.applySnapshot(await this.tauri.invoke<Snapshot>('snapshot', { path: repo }));
  }

  /// Ververst zonder melding, bijvoorbeeld nadat er in de terminal iets is gedaan.
  async quietRefresh(): Promise<void> {
    if (!this.store.repo() || this.store.busy()) return;
    try {
      await this.refresh();
    } catch {
      // Een mislukte stille verversing is geen melding waard; de volgende actie meldt het wel.
    }
  }

  // ---------- Openen ----------

  async openRepo(path: string, opts: OpenOptions = {}): Promise<void> {
    const s = this.store;
    const t = this.i18n.t;
    this.ui.closeMenu();
    let linkedTo: string | null = null;
    let switchedTo: string | null = null;
    await this.ui.act(t('Opening repository'), async () => {
      // Een repository hoort altijd bij een account; Rust koppelt hem zo nodig bij het openen.
      const opened = await this.tauri.invoke<{ snapshot: Snapshot; linked: string | null }>('open_repo', {
        path, requested: opts.account || null, active: s.account() || null,
      });
      const snap = opened.snapshot;
      linkedTo = opened.linked;
      const accounts = s.accounts();
      if (accounts.length) {
        const owner = accounts.some((a) => a.id === snap.accountId) ? snap.accountId : linkedTo || s.account();
        if (owner !== s.account()) {
          this.wsSave();
          s.account.set(owner);
          this.prefs.set('tak.account', owner);
          s.recent.set(this.wsLoad(owner!).recent);
          switchedTo = owner;
        }
        this.wsForgetElsewhere(snap.root);
      }
      if (s.repo() !== snap.root) {
        this.terminals().closeAll();
        s.results.set(this.prefs.get(`tak.results.${snap.root}`, {}));
        s.ruleSel.set(null);
        if (['terminal', 'commit', 'file'].includes(s.page())) s.page.set('history');
        this.pipelines().reset();
        this.inspect().reset();
        this.nav().reset();
      }
      s.repo.set(snap.root);
      s.selected.set(snap.branch);
      s.pins.set(this.prefs.get(`tak.pins.${snap.root}`, []));
      // Oudere versies bewaarden een groep zonder sectie; die hoorde bij lokaal.
      s.pinDirs.set(this.prefs.get<string[]>(`tak.pinDirs.${snap.root}`, []).map((k) => (k.includes('|') ? k : `local|${k}`)));
      s.recent.set([snap.root, ...s.recent().filter((p) => p !== snap.root)].slice(0, 8));
      this.prefs.set('tak.repo', snap.root);
      const restore = opts.restore;
      if (restore && restore.branch && snap.branches.some((b) => b.name === restore.branch)) s.selected.set(restore.branch);
      if (restore && restore.page === 'rules' && s.feat('rules')) s.page.set('rules');
      this.applySnapshot(snap);
      this.nav().start();
      this.wsSave();
      await this.rules().load();
      this.pipelines().checkQuietly();
      if (linkedTo) this.ui.note(t('{name} is now linked to account {id}.', { name: snap.name, id: linkedTo }), 'info');
      else if (switchedTo && !opts.restore) this.ui.note(t('{name} belongs to account {id}; switched to it.', { name: snap.name, id: switchedTo }), 'info');
    });
    if (opts.restore && opts.restore.page === 'pipelines' && s.snap() && s.feat('pipelines')) this.pipelines().show();
  }

  async pickRepo(): Promise<void> {
    this.ui.closeMenu();
    let path: string | null = null;
    try {
      path = await this.tauri.invoke<string | null>('pick_folder');
    } catch (e) {
      this.ui.note(this.i18n.noticeText(e), 'error');
    }
    if (path) await this.openRepo(path);
  }

  // ---------- Werkplekken ----------

  wsLoad(id: string): Ws {
    const w = this.prefs.get<Partial<Ws> | null>(wsKey(id), null) || {};
    return {
      recent: Array.isArray(w.recent) ? w.recent : [], repo: w.repo || null,
      page: WS_PAGES.includes(w.page as string) ? (w.page as string) : 'history', branch: w.branch || null, folder: w.folder || null,
    };
  }

  wsSet(id: string, ws: Ws): void {
    this.prefs.set(wsKey(id), ws);
  }

  wsSave(): void {
    const s = this.store;
    const account = s.account();
    if (!account) {
      this.prefs.set('tak.recent', s.recent());
      this.prefs.set('tak.repo', s.repo());
      return;
    }
    const page = WS_PAGES.includes(s.page()) ? s.page() : 'history';
    this.wsSet(account, { ...this.wsLoad(account), recent: s.recent(), repo: s.repo(), page, branch: s.selected() });
  }

  /// Een repository staat maar in de lijst van één account.
  wsForgetElsewhere(path: string): void {
    for (const a of this.store.accounts()) {
      if (a.id === this.store.account()) continue;
      const w = this.wsLoad(a.id);
      if (!w.recent.includes(path) && w.repo !== path) continue;
      const recent = w.recent.filter((p) => p !== path);
      this.wsSet(a.id, { ...w, recent, repo: w.repo === path ? recent[0] || null : w.repo });
    }
  }

  /// Leest de accounts. De eerste keer worden de eerder geopende repositories over de
  /// accounts verdeeld: naar het gekoppelde account, anders naar het account dat bij de
  /// remote past, anders naar het eerste account.
  async loadAccounts(): Promise<void> {
    const s = this.store;
    try {
      s.accounts.set(await this.tauri.invoke<Account[]>('list_accounts'));
    } catch {
      s.accounts.set([]);
    }
    const accounts = s.accounts();
    if (!accounts.length) {
      s.account.set(null);
      s.recent.set(this.prefs.get('tak.recent', []));
      return;
    }
    if (!this.prefs.get('tak.wsMigrated', false)) {
      const lists: Record<string, string[]> = {};
      const last = this.prefs.get<string | null>('tak.repo', null);
      let lastAccount: string | null = null;
      for (const path of this.prefs.get<string[]>('tak.recent', [])) {
        let info: { root: string; accountId: string | null; suggested: string[] };
        try {
          info = await this.tauri.invoke('repo_account', { path });
        } catch {
          continue;
        }
        const known = (id: string | null | false) => !!id && accounts.some((a) => a.id === id);
        const id = known(info.accountId) ? info.accountId! : known(info.suggested.length === 1 && info.suggested[0]) ? info.suggested[0] : accounts[0].id;
        (lists[id] = lists[id] || []).push(info.root);
        if (path === last) lastAccount = id;
      }
      for (const a of accounts) {
        const w = this.wsLoad(a.id);
        const extra = (lists[a.id] || []).filter((p) => !w.recent.includes(p));
        const recent = [...w.recent, ...extra].slice(0, 8);
        this.wsSet(a.id, { ...w, recent, repo: w.repo || (lastAccount === a.id ? last : recent[0] || null) });
      }
      this.prefs.set('tak.wsMigrated', true);
      if (!s.account()) s.account.set(lastAccount || accounts[0].id);
    }
    if (!accounts.some((a) => a.id === s.account())) s.account.set(accounts[0].id);
    this.prefs.set('tak.account', s.account());
    s.recent.set(this.wsLoad(s.account()!).recent);
  }

  /// Naar de werkplek van een ander account: de repository en pagina waar je daar was.
  async switchAccount(id: string): Promise<void> {
    const s = this.store;
    this.ui.closeMenu();
    if (id === s.account() || s.busy()) return;
    this.wsSave();
    this.terminals().closeAll();
    s.account.set(id);
    this.prefs.set('tak.account', id);
    const w = this.wsLoad(id);
    s.recent.set(w.recent);
    s.repo.set(null);
    s.snap.set(null);
    s.page.set('history');
    this.pipelines().reset();
    this.inspect().reset();
    this.nav().reset();
    if (w.repo) await this.openRepo(w.repo, { restore: w });
    if (!s.snap()) this.ui.note(this.i18n.t('Switched to account {id}.', { id }), 'ok');
  }

  /// Zet de geopende repository bij een ander account; je blijft erin.
  moveRepo(id: string): Promise<void> {
    const s = this.store;
    const t = this.i18n.t;
    this.ui.closeMenu();
    const path = s.repo()!;
    const from = s.account();
    return this.ui.act(t('Moving repository'), async () => {
      const warnings = await this.tauri.invoke<unknown[]>('use_account', { path, id });
      if (from) {
        const w = this.wsLoad(from);
        const recent = w.recent.filter((p) => p !== path);
        this.wsSet(from, { ...w, recent, repo: recent[0] || null, page: 'history' });
      }
      s.account.set(id);
      this.prefs.set('tak.account', id);
      s.recent.set([path, ...this.wsLoad(id).recent.filter((p) => p !== path)].slice(0, 8));
      this.wsSave();
      await this.refresh();
      const snap = s.snap();
      const name = snap ? snap.name : baseName(path);
      if (warnings.length) this.ui.note(t('{name} now belongs to account {id}. Note: {warnings}', { name, id, warnings: warnings.map(this.i18n.noticeText).join(' ') }), 'info');
      else this.ui.note(t('{name} now belongs to account {id}.', { name, id }), 'ok');
    });
  }
}
