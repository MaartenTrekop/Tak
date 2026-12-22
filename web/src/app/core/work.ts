import { Injectable, inject } from '@angular/core';

import { Manage } from '../dialogs/manage.service';
import { Pipelines } from '../pages/pipelines/pipelines.service';
import { Pulls } from '../pages/pulls/pulls.service';
import { RulesService } from '../pages/rules/rules.service';
import { Terminals } from '../pages/terminal/terminals.service';
import { I18n, Lang, Notice } from './i18n';
import { lazy } from './lazy';
import { Nav } from './nav';
import { Prefs } from './prefs';
import { FEATURE_PAGES, Feature, Store } from './store';
import { Tauri } from './tauri';
import { Change } from './types';
import { Ui } from './ui';
import { Workspace } from './workspace';

export const SIDE_MIN = 200;
export const SIDE_MAX = 640;

/// The daily work: stage, commit, fetch, pull, push and switch, plus the
/// small preferences (pins, groups, width, theme, language, extra features).
@Injectable({ providedIn: 'root' })
export class Work {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly prefs = inject(Prefs);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly workspace = inject(Workspace);
  private readonly nav = lazy(Nav);
  private readonly rules = lazy(RulesService);
  private readonly pipelines = lazy(Pipelines);
  private readonly pulls = lazy(Pulls);
  private readonly terminals = lazy(Terminals);
  private readonly manage = lazy(Manage);

  toggleFile(change: Change): Promise<void> {
    const fully = change.staged && !change.unstaged;
    const files = [change.path];
    // For a rename the old path belongs to it, otherwise the deletion stays staged.
    if (fully && change.originalPath) files.push(change.originalPath);
    return this.ui.act(this.i18n.t(fully ? 'Unstaging' : 'Staging'), async () => {
      await this.tauri.invoke(fully ? 'unstage' : 'stage', { path: this.store.repo(), files });
      await this.workspace.refreshChanges();
    });
  }

  toggleAll(): Promise<void> {
    const changes = this.store.snap()!.changes;
    const all = changes.length > 0 && changes.every((c) => c.staged && !c.unstaged);
    return this.ui.act(this.i18n.t(all ? 'Unstaging' : 'Staging'), async () => {
      await this.tauri.invoke(all ? 'unstage_all' : 'stage_all', { path: this.store.repo() });
      await this.workspace.refreshChanges();
    });
  }

  commit(): Promise<void> {
    const t = this.i18n.t;
    const message = this.store.commitMsg();
    const push = this.store.pushAfter();
    // The branch follows a remote branch with another name: ask where it should go.
    let publish = false;
    return this.ui.act(t('Committing'), async () => {
      const result = await this.tauri.invoke<{ shortId: string; pushed: boolean; pushError: unknown }>('commit', { path: this.store.repo(), message, push });
      this.store.commitMsg.set('');
      await this.workspace.refresh();
      const id = result.shortId;
      if (result.pushError && (result.pushError as Notice).code === 'other_upstream') {
        this.ui.note(t('Created commit {id}. Not pushed yet.', { id }), 'ok');
        publish = true;
      } else if (result.pushError) {
        this.ui.note(`${t('Commit {id} was created, but pushing failed:', { id })}\n${this.i18n.noticeText(result.pushError)}`, 'error');
      } else if (result.pushed) {
        this.pushedNote(t('Created commit {id} and pushed it.', { id }));
      } else {
        this.ui.note(t('Created commit {id}. Not pushed yet.', { id }), 'ok');
      }
    }).then(() => (publish ? this.manage().smartPush() : undefined));
  }

  /// Opens the root of the open repository in VS Code.
  openInVsCode(): void {
    const path = this.store.repo();
    if (!path) return;
    this.tauri.invoke('open_in_vscode', { path }).catch((e) => this.ui.note(this.i18n.noticeText(e), 'error'));
  }

  fetchAll(): Promise<void> {
    const t = this.i18n.t;
    const plural = this.i18n.plural;
    return this.ui.act(t('Fetching'), async () => {
      const failed = await this.tauri.invoke<string[]>('fetch', { path: this.store.repo() });
      this.store.lastFetch = Date.now();
      const ran = await this.rules().runFetchRules();
      await this.workspace.refresh();
      this.pipelines().checkQuietly();
      const changed = plural(ran.changed, 'branch', 'branches');
      if (failed?.length) this.ui.note(t('Fetched, but {names} could not be reached. Check its address under Remotes.', { names: failed.join(', ') }), 'error');
      else if (!ran.count) this.ui.note(t('All remotes were fetched.'), 'ok');
      else if (ran.blocked) {
        this.ui.note(t('Fetched. Rules updated {changed} and stopped for {blocked}. See Rules.', { changed, blocked: plural(ran.blocked, 'branch', 'branches') }), 'info');
      } else this.ui.note(t('Fetched. Rules updated {changed}.', { changed }), 'ok');
    });
  }

  /// Fetches in the background and runs the rules waiting for it. A failed attempt
  /// (for example without network) gives no message; the next attempt comes by itself.
  async autoFetchTick(): Promise<void> {
    const s = this.store;
    const snap = s.snap();
    if (!s.autoFetch() || !s.repo() || !snap || !snap.hasRemote || s.busy()) return;
    if (Date.now() - s.lastFetch < s.autoFetch() * 60000) return;
    const t = this.i18n.t;
    const plural = this.i18n.plural;
    s.lastFetch = Date.now();
    s.busy.set(t('Fetching'));
    try {
      await this.tauri.invoke('fetch', { path: s.repo() });
      const ran = await this.rules().runFetchRules();
      await this.workspace.refresh();
      this.pipelines().checkQuietly();
      if (ran.blocked) this.ui.note(t('After an automatic fetch, rules stopped for {blocked}. See Rules.', { blocked: plural(ran.blocked, 'branch', 'branches') }), 'info');
      else if (ran.changed) this.ui.note(t('Rules updated {changed} after an automatic fetch.', { changed: plural(ran.changed, 'branch', 'branches') }), 'ok');
    } catch {
      // Silent: see the explanation above.
    } finally {
      s.busy.set(null);
    }
  }

  pull(): Promise<void> {
    const t = this.i18n.t;
    return this.ui.act(t('Pulling'), async () => {
      const result = await this.tauri.invoke<{ outcome: string; commits: number; ahead: number; behind: number; conflicts: string[] }>('pull', { path: this.store.repo() });
      await this.workspace.refresh();
      const plural = this.i18n.plural;
      if (result.outcome === 'uptodate') this.ui.note(t('Your branch is already up to date.'), 'ok');
      else if (result.outcome === 'fastforwarded') this.ui.note(t('Pulled {n}.', { n: plural(result.commits, 'commit', 'commits') }), 'ok');
      else if (result.outcome === 'merged') {
        this.ui.note(t('Pulled {n} and merged with your {local}.', { n: plural(result.behind, 'commit', 'commits'), local: plural(result.ahead, 'local commit', 'local commits') }), 'ok');
      } else this.manage().afterOutcome({ conflicts: result.conflicts });
    });
  }

  /// After a push: the message, with a button for the pull request of this branch.
  pushedNote(text: string): void {
    const branch = this.store.snap()?.branches.find((b) => b.isHead && !b.remote);
    const action = branch && this.prAction(branch.name);
    if (action) this.ui.noteAction(text, action.label, action.run);
    else this.ui.note(text, 'ok');
  }

  /// Opening the pull request you already have for a branch, or the page to make one. Null
  /// if the branch is not on GitHub or Azure DevOps, or is the default branch.
  prAction(name: string): { label: string; run: () => void } | null {
    const t = this.i18n.t;
    const branch = this.store.snap()?.branches.find((b) => !b.remote && b.name === name);
    if (!branch?.newPr) return null;
    const open = this.pulls().openFor(name);
    if (open) return { label: t('Open pull request'), run: () => this.pulls().open(open) };
    return {
      label: t('Create pull request'),
      run: () => { this.tauri.invoke('open_new_pr', { path: this.store.repo(), branch: name }).catch((e) => this.ui.note(this.i18n.noticeText(e), 'error')); },
    };
  }

  push(): Promise<void> {
    const t = this.i18n.t;
    return this.ui.act(t('Pushing'), async () => {
      const upstream = await this.tauri.invoke<string | null>('push', { path: this.store.repo() });
      await this.workspace.refresh();
      this.pushedNote(upstream ? t('Pushed. The upstream is now {upstream}.', { upstream }) : t('Pushed.'));
    });
  }

  switchBranch(name: string): Promise<void> {
    const t = this.i18n.t;
    return this.ui.act(t('Checking out'), async () => {
      const local = await this.tauri.invoke<string>('switch_branch', { path: this.store.repo(), name });
      this.store.selected.set(local);
      await this.workspace.refresh();
      this.ui.note(t('You are now on {name}.', { name: local }), 'ok');
    });
  }

  // ---------- Amend ----------

  async toggleAmend(on: boolean): Promise<void> {
    const s = this.store;
    s.amend.set(on ? { id: '', message: '', pushed: false, loading: true } : null);
    if (!on) return;
    const repo = s.repo();
    try {
      const last = await this.tauri.invoke<{ id: string; message: string; pushed: boolean }>('last_commit', { path: repo });
      if (!s.amend() || s.repo() !== repo) return;
      s.amend.set({ ...last, loading: false });
      if (!s.commitMsg().trim()) s.commitMsg.set(last.message);
    } catch (e) {
      s.amend.set(null);
      this.ui.note(this.i18n.noticeText(e), 'error');
    }
  }

  async amendCommit(): Promise<void> {
    const s = this.store;
    const t = this.i18n.t;
    const message = s.commitMsg();
    const expected = s.amend()?.id;
    const pushAfter = s.pushAfter();
    let done = false;
    await this.ui.act(t('Amending'), async () => {
      const id = await this.tauri.invoke<string>('amend', { path: s.repo(), message, expected });
      done = true;
      s.commitMsg.set('');
      s.amend.set(null);
      await this.workspace.refresh();
      this.ui.note(t('The last commit is now {id}.', { id }), 'ok');
    });
    if (done && pushAfter && s.snap()?.upstream) await this.manage().smartPush();
  }

  setPushAfter(on: boolean): void {
    this.store.pushAfter.set(on);
    this.prefs.set('tak.pushAfter', on);
  }

  // ---------- Small preferences ----------

  togglePin(name: string): void {
    const pins = this.store.pins();
    this.store.pins.set(pins.includes(name) ? pins.filter((p) => p !== name) : [...pins, name]);
    this.prefs.set(`tak.pins.${this.store.repo()}`, this.store.pins());
  }

  togglePinDir(scope: string, dir: string): void {
    const key = `${scope}|${dir}`;
    const dirs = this.store.pinDirs();
    this.store.pinDirs.set(dirs.includes(key) ? dirs.filter((p) => p !== key) : [...dirs, key]);
    this.prefs.set(`tak.pinDirs.${this.store.repo()}`, this.store.pinDirs());
  }

  /// A group is collapsed if the user chose that; otherwise the default of that place applies.
  isClosed = (key: string, byDefault = false): boolean => {
    const collapsed = this.store.collapsed();
    return key in collapsed ? !!collapsed[key] : byDefault;
  };

  toggleGroup(key: string, byDefault = false): void {
    this.store.collapsed.set({ ...this.store.collapsed(), [key]: !this.isClosed(key, byDefault) });
    this.prefs.set('tak.collapsed', this.store.collapsed());
  }

  setSideWidth(width: number, save = true): void {
    this.store.sideWidth.set(Math.round(Math.max(SIDE_MIN, Math.min(SIDE_MAX, width))));
    if (save) this.prefs.set('tak.sideWidth', this.store.sideWidth());
  }

  setTheme(light: boolean): void {
    this.store.light.set(light);
    this.prefs.set('tak.theme', light ? 'light' : 'dark');
    this.terminals().applyTheme();
  }

  setLanguage(lang: string): void {
    this.i18n.setLang((lang === 'nl' ? 'nl' : 'en') as Lang);
  }

  setConflictView(view: 'three' | 'two'): void {
    this.store.conflictView.set(view);
    this.prefs.set('tak.conflictView', view);
  }

  setQuitWarn(on: boolean): void {
    this.store.quitWarn.set(on);
    this.prefs.set('tak.quitWarn', on);
  }

  setAutoFetch(minutes: number): void {
    this.store.autoFetch.set(minutes);
    this.prefs.set('tak.autoFetch', minutes);
    this.store.lastFetch = Date.now();
  }

  /// Switches an extra feature on or off and cleans up what belongs to it.
  setFeature(name: Feature, on: boolean): void {
    const s = this.store;
    s.features.set({ ...s.features(), [name]: on });
    this.prefs.set('tak.features', s.features());
    if (!on) {
      if (name === 'terminal') this.terminals().closeAll();
      if (name === 'pipelines') this.pipelines().stopTimer(true);
      if (name === 'pulls') this.pulls().stopTimer();
      if (name === 'amend' && s.amend()) s.amend.set(null);
      if (s.page() === FEATURE_PAGES[name]) this.nav().showPage('history');
    } else if (name === 'pipelines' && s.repo()) this.pipelines().checkQuietly();
    else if (name === 'pulls' && s.repo()) this.pulls().checkQuietly();
  }
}
