import { Injectable, inject } from '@angular/core';

import { I18n } from '../core/i18n';
import { lazy } from '../core/lazy';
import { Nav } from '../core/nav';
import { Render } from '../core/render';
import { Store } from '../core/store';
import { Tauri } from '../core/tauri';
import { Branch, Change, Commit, Stash } from '../core/types';
import { CtxItem, Ui } from '../core/ui';
import { Work } from '../core/work';
import { Workspace } from '../core/workspace';
import { Cleanup } from '../pages/cleanup/cleanup.service';
import { Conflicts } from '../pages/conflicts/conflicts.service';
import { Inspect } from '../pages/inspect/inspect.service';
import { Pipelines } from '../pages/pipelines/pipelines.service';
import { Terminals } from '../pages/terminal/terminals.service';
import { baseName, shortName } from '../shared/format';
import { Block, Check, DialogForm, Dialogs } from './dialogs.service';

type CommitRef = Pick<Commit, 'id' | 'shortId' | 'subject'>;

export interface Outcome {
  conflicts: string[];
}

/// "On main: message" or "WIP on main: a41c9e2 subject" → the message.
export function stashLabel(s: { message: string }): string {
  const m = /^(?:WIP on|On) [^:]+: (.*)$/.exec(s.message);
  return m ? m[1] : s.message;
}

/// Actions that change the repository, each with a dialog that first shows what will happen:
/// branches, merge and rebase, remotes, stash and discard, force push, cherry-pick,
/// revert, reset and removing a repository.
@Injectable({ providedIn: 'root' })
export class Manage {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly render = inject(Render);
  private readonly dialogs = inject(Dialogs);
  private readonly workspace = inject(Workspace);
  private readonly work = inject(Work);
  private readonly nav = lazy(Nav);
  private readonly conflicts = lazy(Conflicts);
  private readonly cleanup = lazy(Cleanup);
  private readonly inspect = lazy(Inspect);
  private readonly pipelines = lazy(Pipelines);
  private readonly terminals = lazy(Terminals);

  private get t() {
    return this.i18n.t;
  }

  private currentBranch(): string | null {
    return this.store.snap()?.branch || null;
  }

  private refresh(): Promise<void> {
    return this.workspace.refresh();
  }

  // ---------- Branches ----------

  /// A folder already used for branches, such as 'feature/' or 'feature/team-a/', as a
  /// completion for what you type. Only the part you are typing now is completed; then the next
  /// folder. With several options the folder with the most branches wins.
  readonly folderSuggestion = (typed: string): string | null => {
    const snap = this.store.snap();
    if (!typed || !snap) return null;
    const names = new Set(snap.branches.filter((b) => !b.name.endsWith('/HEAD')).map(shortName));
    const counts = new Map<string, number>();
    for (const name of names) {
      const parts = name.split('/');
      for (let i = 1; i < parts.length; i++) {
        const prefix = `${parts.slice(0, i).join('/')}/`;
        counts.set(prefix, (counts.get(prefix) || 0) + 1);
      }
    }
    const depth = typed.split('/').length;
    const lower = typed.toLowerCase();
    let best: { prefix: string; n: number } | null = null;
    for (const [prefix, n] of counts) {
      if (prefix.split('/').length - 1 !== depth || prefix.length <= typed.length || !prefix.toLowerCase().startsWith(lower)) continue;
      if (!best || n > best.n || (n === best.n && prefix < best.prefix)) best = { prefix, n };
    }
    return best ? best.prefix : null;
  };

  private startOptions(extra: { value: string; label: string } | null) {
    const t = this.t;
    const snap = this.store.snap()!;
    const opts: { value: string; label: string }[] = [];
    if (extra) opts.push(extra);
    if (snap.branch) opts.push({ value: snap.branch, label: t('{name} (current)', { name: snap.branch }) });
    for (const b of snap.branches) if (b.name !== snap.branch) opts.push({ value: b.name, label: b.name });
    return opts;
  }

  /// New branch, from the current branch, another branch or a commit.
  newBranch(start?: string, startLabel?: string): void {
    const snap = this.store.snap();
    if (!snap) return;
    const t = this.t;
    const d = this.dialogs;
    const extra = start && !snap.branches.some((b) => b.name === start) ? { value: start, label: startLabel || start } : null;
    const options = this.startOptions(extra);
    const form = { name: '', start: start || (options[0] && options[0].value) || 'HEAD', checkout: true, publish: false };
    d.open(t('New branch'), (f) => ({
      body: [
        { k: 'text', label: t('Name'), key: 'name', mono: true, placeholder: 'feature/team/topic', noSpaces: true, suggest: this.folderSuggestion,
          hint: t('Start with feature/, bugfix/ or release/ and your team, so it lands in the right group.') },
        { k: 'select', id: 'dlg-start', label: t('Start from'), key: 'start', options },
        { k: 'tick', label: t('Check it out right away'), key: 'checkout' },
        { k: 'tick', label: t('Push it and set the upstream'), key: 'publish', hint: t('Puts the branch on the remote so others can see it.'), disabled: !this.store.snap()?.hasRemote },
      ],
      buttons: [
        d.button(t('Create branch'), () => this.createBranch(f), 'primary', !String(f['name']).trim()),
        d.cancel(),
      ],
    }), form);
  }

  private async createBranch(f: DialogForm): Promise<void> {
    const t = this.t;
    const name = String(f['name']).trim();
    let upstream: string | null = null;
    const ok = await this.dialogs.run(t('Creating branch'), async () => {
      upstream = await this.tauri.invoke('branch_create', { path: this.store.repo(), name, start: f['start'], checkout: !!f['checkout'], publish: !!f['publish'] });
      if (f['checkout']) this.store.selected.set(name);
      await this.refresh();
    });
    if (ok) this.ui.note(upstream ? t('Branch {name} created and pushed to {upstream}.', { name, upstream }) : t('Branch {name} created.', { name }), 'ok');
  }

  renameBranch(b: Branch): void {
    const t = this.t;
    const d = this.dialogs;
    d.open(t('Rename branch'), (f) => ({
      body: [
        { k: 'text', label: t('New name'), key: 'name', mono: true, noSpaces: true, suggest: this.folderSuggestion },
        b.ownRemote ? { k: 'tick', label: t('Rename it on the remote too'), key: 'remote',
          hint: t('Pushes the new name, deletes {upstream} and sets the upstream. Others who have the old name checked out need to fetch again.', { upstream: b.upstream! }) }
          : b.upstream ? d.p(t('{upstream} stays as it is. The next push puts the branch on the remote under its new name.', { upstream: b.upstream }), 'small muted') : null,
      ],
      buttons: [
        d.button(t('Rename'), async () => {
          const name = String(f['name']).trim();
          const ok = await d.run(t('Renaming'), async () => {
            await this.tauri.invoke('branch_rename', { path: this.store.repo(), old: b.name, new: name, onRemote: !!f['remote'] });
            if (this.store.selected() === b.name) this.store.selected.set(name);
            await this.refresh();
          });
          if (ok) this.ui.note(t('{old} is now called {name}.', { old: b.name, name }), 'ok');
        }, 'primary', !String(f['name']).trim() || String(f['name']).trim() === b.name),
        d.cancel(),
      ],
    }), { name: b.name, remote: !!b.ownRemote });
  }

  async deleteBranch(b: Branch): Promise<void> {
    const t = this.t;
    const d = this.dialogs;
    const form: DialogForm = { remote: false, check: null };
    d.open(t('Delete branch'), (f) => {
      const c = f['check'];
      const items: Check[] = [];
      if (!c) items.push(['wait', t('Checking what exists only on this branch…')]);
      else if (c.error) items.push(['bad', this.i18n.noticeText(c.error)]);
      else {
        items.push(c.onlyHere.length
          ? ['warn', t(c.onlyHere.length === 1 ? '1 commit exists only on this branch' : '{n} commits exist only on this branch', { n: c.onlyHere.length }),
            t('They are not merged into another branch and not pushed.'), c.onlyHere]
          : ['ok', t('Every commit is also on another branch or remote')]);
      }
      return {
        body: [
          d.p(t('{name} will be deleted.', { name: b.name })),
          { k: 'checks', items },
          c && c.upstream ? { k: 'tick', label: t('Delete it on the remote too'), key: 'remote', hint: c.upstream } : null,
          d.p(t('Right after deleting, you can undo it from the message that appears.'), 'small muted'),
        ],
        buttons: [
          d.button(c && c.onlyHere?.length ? t('Delete anyway') : t('Delete'), async () => {
            let tip: string | null = null;
            const ok = await d.run(t('Deleting'), async () => {
              tip = await this.tauri.invoke('branch_delete', { path: this.store.repo(), name: b.name, onRemote: !!f['remote'] });
              this.store.pins.set(this.store.pins().filter((p) => p !== b.name));
              await this.refresh();
            });
            if (ok) {
              this.ui.noteAction(t('Branch {name} deleted.', { name: b.name }), t('Undo'), () => this.ui.act(t('Restoring'), async () => {
                await this.tauri.invoke('branch_create', { path: this.store.repo(), name: b.name, start: tip, checkout: false, publish: false });
                await this.refresh();
                this.ui.note(t('Branch {name} is back.', { name: b.name }), 'ok');
              }));
            }
          }, 'danger', !c || !!c.error),
          d.cancel(),
        ],
      };
    }, form);
    try {
      form['check'] = await this.tauri.invoke('branch_delete_check', { path: this.store.repo(), name: b.name });
    } catch (e) {
      form['check'] = { error: e };
    }
    d.draw();
  }

  deleteRemoteBranch(b: Branch): void {
    const t = this.t;
    const d = this.dialogs;
    d.open(t('Delete on the remote'), () => ({
      body: [d.p(t('{name} will be deleted on the remote. Everyone who fetches loses it; local branches stay.', { name: b.name }))],
      buttons: [
        d.button(t('Delete on the remote'), async () => {
          const ok = await d.run(t('Deleting'), async () => {
            await this.tauri.invoke('remote_branch_delete', { path: this.store.repo(), name: b.name });
            await this.tauri.invoke('fetch', { path: this.store.repo() });
            await this.refresh();
          });
          if (ok) this.ui.note(t('{name} was deleted on the remote.', { name: b.name }), 'ok');
        }, 'danger'),
        d.cancel(),
      ],
    }));
  }

  // ---------- Merge and rebase ----------

  async mergeOrRebase(other: string, mode?: 'merge' | 'rebase'): Promise<void> {
    const t = this.t;
    const d = this.dialogs;
    const cur = this.currentBranch();
    if (!cur) {
      this.ui.note(t('HEAD is detached. Switch to a branch first.'), 'error');
      return;
    }
    const form: DialogForm = { mode: mode || 'merge', check: null };
    d.open(t('Merge or rebase'), (f) => {
      const c = f['check'];
      const rebasing = f['mode'] === 'rebase';
      const items: Check[] = [];
      if (!c) items.push(['wait', t('Checking…')]);
      else if (c.error) items.push(['bad', this.i18n.noticeText(c.error)]);
      else {
        items.push(c.dirty ? ['bad', t('You have local changes'), t('Commit or stash them first.')] : ['ok', t('The working tree is clean')]);
        items.push(c.incoming ? ['ok', t(c.incoming === 1 ? '1 new commit from {other}' : '{n} new commits from {other}', { n: c.incoming, other })]
          : ['ok', t('{other} has nothing new for {cur}', { other, cur })]);
        if (c.conflicts.length) items.push(['warn', t(c.conflicts.length === 1 ? 'A conflict is expected in 1 file' : 'Conflicts are expected in {n} files', { n: c.conflicts.length }), c.conflicts.join(', ') + ' — ' + t('you resolve them in Tak.')]);
        else if (c.incoming) items.push(['ok', t('No conflicts expected')]);
        if (rebasing && c.outgoingPushed) items.push(['warn', t(c.outgoingPushed === 1 ? '1 of your commits is already pushed' : '{n} of your commits are already pushed', { n: c.outgoingPushed }), t('Rebasing rewrites them; the next push needs a force push, which Tak asks you to confirm.')]);
        if (!rebasing && c.fastForward && c.incoming) items.push(['ok', t('{cur} only moves forward; no merge commit is needed', { cur })]);
      }
      const blocked = !c || !!c.error || c.dirty || !c.incoming;
      return {
        body: [
          { k: 'segs', aria: t('How'), items: (['merge', 'rebase'] as const).map((m) => ({ label: m === 'merge' ? t('Merge') : t('Rebase'), on: f['mode'] === m, run: () => { f['mode'] = m; } })) },
          d.p(rebasing ? t('Replay the commits of {cur} on top of {other}.', { cur, other }) : t('Merge {other} into {cur}.', { cur, other })),
          { k: 'checks', items },
        ],
        buttons: [
          d.button(rebasing ? t('Rebase') : t('Merge'), async () => {
            let outcome: Outcome | null = null;
            const ok = await d.run(rebasing ? t('Rebasing') : t('Merging'), async () => {
              outcome = await this.tauri.invoke(rebasing ? 'rebase' : 'merge', { path: this.store.repo(), [rebasing ? 'onto' : 'other']: other });
              await this.refresh();
            });
            if (ok) this.afterOutcome(outcome, rebasing ? t('{cur} is rebased onto {other}.', { cur, other }) : t('{other} is merged into {cur}.', { cur, other }));
          }, 'primary', blocked),
          d.cancel(),
        ],
      };
    }, form);
    try {
      form['check'] = await this.tauri.invoke('merge_check', { path: this.store.repo(), other });
    } catch (e) {
      form['check'] = { error: e };
    }
    d.draw();
  }

  // ---------- Update one branch with another (also by dragging) ----------

  /// The branch you would usually update with: main, master or develop, locally or on the remote.
  private defaultBase(target: string): string | null {
    const names = (this.store.snap()?.branches || []).map((b) => b.name).filter((n) => n !== target && !n.endsWith('/HEAD'));
    for (const want of ['main', 'master', 'develop']) {
      const hit = names.find((n) => n === want) || names.find((n) => n.endsWith(`/${want}`));
      if (hit) return hit;
    }
    return names[0] || null;
  }

  /// Brings `target` up to date with `source`, for example after dragging main onto a branch.
  /// The branch does not have to be checked out. Tak first shows what will happen; with
  /// expected conflicts nothing changes and you can choose to merge and resolve them.
  updateBranch(target: string, source?: string): void {
    const t = this.t;
    const d = this.dialogs;
    const snap = this.store.snap();
    const base = source || this.defaultBase(target);
    if (!snap || !base) return;
    const isCurrent = snap.branch === target;
    const options = snap.branches.filter((b) => b.name !== target && !b.name.endsWith('/HEAD')).map((b) => ({ value: b.name, label: b.name }));
    const form: DialogForm = { source: base, check: null };
    const load = async (from: string) => {
      form['check'] = null;
      d.draw();
      let check: unknown;
      try {
        check = { source: from, ...(await this.tauri.invoke('branch_update', { path: this.store.repo(), name: target, base: from, apply: false })) };
      } catch (e) {
        check = { source: from, error: e };
      }
      // Only the answer for the branch that is chosen now counts.
      if (form['source'] === from) {
        form['check'] = check;
        d.draw();
      }
    };
    d.open(t('Update {name}', { name: target }), (f) => {
      const c = f['check'];
      const from = String(f['source']);
      const n = c?.count || 0;
      const items: Check[] = [];
      if (!c) items.push(['wait', t('Checking…')]);
      else if (c.error) items.push(['bad', this.i18n.noticeText(c.error)]);
      else if (c.code === 'up_to_date') items.push(['ok', t('{name} already has everything from {other}', { name: target, other: from })]);
      else if (c.code === 'would_fast_forward') {
        items.push(['ok', t(n === 1 ? '1 new commit from {other}' : '{n} new commits from {other}', { n, other: from })]);
        items.push(['ok', t('{cur} only moves forward; no merge commit is needed', { cur: target })]);
      } else if (c.code === 'would_merge') {
        items.push(['ok', t(n === 1 ? '1 new commit from {other}' : '{n} new commits from {other}', { n, other: from })]);
        items.push(['ok', t('No conflicts expected')]);
        items.push(['ok', t('A merge commit is added to {name}', { name: target })]);
      } else if (c.code === 'in_worktree') {
        items.push(['bad', t('{name} is open in another folder', { name: target }), c.files.join(', ') + ' — ' + t('update it there.')]);
      } else if (c.code === 'conflict') {
        items.push(['warn', t(c.files.length === 1 ? 'A conflict is expected in 1 file' : 'Conflicts are expected in {n} files', { n: c.files.length }), c.files.join(', ')]);
      }
      if (c && !c.error && c.code !== 'conflict' && c.code !== 'in_worktree' && !isCurrent) items.push(['ok', t('{name} is not checked out; your working tree stays as it is', { name: target })]);
      const ready = !!c && !c.error && (c.code === 'would_fast_forward' || c.code === 'would_merge');
      return {
        body: [
          d.p(t('Bring {name} up to date with the changes from another branch.', { name: target })),
          { k: 'select', id: 'dlg-source', label: t('Update with'), key: 'source', options, change: (v) => load(v) },
          { k: 'checks', items },
          c && c.code === 'conflict' ? d.p(isCurrent
            ? t('Merging stops on the conflicts so you can resolve them in Tak.')
            : t('To resolve them, Tak checks out {name} and merges there.', { name: target }), 'small muted') : null,
        ],
        buttons: [
          c && c.code === 'conflict'
            ? d.button(isCurrent ? t('Merge and resolve…') : t('Check out and merge…'), () => this.mergeWithConflicts(target, from, isCurrent), 'primary')
            : d.button(t('Update'), () => this.applyUpdate(target, from), 'primary', !ready),
          isCurrent && ready ? d.button(t('Rebase instead…'), () => this.mergeOrRebase(from, 'rebase')) : null,
          d.cancel(),
        ],
      };
    }, form);
    load(base);
  }

  private async applyUpdate(target: string, source: string): Promise<void> {
    const t = this.t;
    let step: { code: string; count: number; files: string[] } | null = null;
    const ok = await this.dialogs.run(t('Updating {name} with {base}', { name: target, base: source }), async () => {
      step = await this.tauri.invoke('branch_update', { path: this.store.repo(), name: target, base: source, apply: true });
      await this.refresh();
    });
    if (!ok || !step) return;
    const s = step as { code: string; count: number; files: string[] };
    const commits = this.i18n.plural(s.count, 'commit', 'commits');
    if (s.code === 'fast_forwarded') this.ui.note(t('{name} moved forward by {commits} from {other}.', { name: target, commits, other: source }), 'ok');
    else if (s.code === 'merged') this.ui.note(t('{other} is merged into {cur}.', { cur: target, other: source }), 'ok');
    else if (s.code === 'up_to_date') this.ui.note(t('{name} already has everything from {other}', { name: target, other: source }), 'ok');
    else if (s.code === 'dirty_worktree') this.ui.note(t('Nothing changed: {name} is checked out and has local changes. Commit or stash them first.', { name: target }), 'error');
    else if (s.code === 'in_worktree') this.ui.note(t('Nothing changed: {name} is open in {folder}. Update it there.', { name: target, folder: s.files.join(', ') }), 'error');
    else if (s.code === 'conflict') this.ui.note(t('Nothing changed: conflicts are expected in {files}.', { files: s.files.join(', ') }), 'error');
  }

  /// With conflicts: check the branch out if needed and merge there, so the conflicts page takes over.
  private async mergeWithConflicts(target: string, source: string, isCurrent: boolean): Promise<void> {
    if (!isCurrent) {
      this.dialogs.close();
      await this.work.switchBranch(target);
      if (this.store.snap()?.branch !== target) return;
    }
    await this.mergeOrRebase(source, 'merge');
  }

  /// After an action that can cause conflicts: done, or to the conflicts page.
  afterOutcome(outcome: Outcome | null, doneText?: string): void {
    const t = this.t;
    if (outcome && outcome.conflicts && outcome.conflicts.length) {
      this.conflicts().setFile(outcome.conflicts[0]);
      this.nav().showPage('conflicts');
      this.ui.note(t(outcome.conflicts.length === 1 ? 'Stopped on a conflict in 1 file. Resolve it here.' : 'Stopped on conflicts in {n} files. Resolve them here.', { n: outcome.conflicts.length }), 'info');
    } else if (doneText) {
      this.ui.note(doneText, 'ok');
    }
  }

  // ---------- Menu per branch ----------

  branchMenuItems(b: Branch): CtxItem[] {
    const t = this.t;
    const cur = this.currentBranch();
    const isCurrent = !b.remote && b.name === cur;
    const short = b.remote ? b.name.slice(b.name.indexOf('/') + 1) : b.name;
    const items: CtxItem[] = [];
    if (!isCurrent) items.push([t('Check out'), () => this.work.switchBranch(b.name)]);
    items.push([t('New branch from here…'), () => this.newBranch(b.name)]);
    if (!b.remote) items.push([t('Update with…'), () => this.updateBranch(b.name)]);
    const pr = b.remote ? null : this.work.prAction(b.name);
    if (pr) items.push([pr.label, pr.run]);
    if (!isCurrent && cur) {
      items.push(null);
      items.push([t('Merge into {cur}…', { cur }), () => this.mergeOrRebase(b.name, 'merge')]);
      items.push([t('Rebase {cur} onto {other}…', { cur, other: short }), () => this.mergeOrRebase(b.name, 'rebase')]);
    }
    items.push(null);
    if (isCurrent) items.push([t('Clean up commits…'), () => this.cleanup().open()]);
    if (!b.remote) items.push([t('Rename…'), () => this.renameBranch(b)]);
    if (!b.remote && !b.upstream && this.store.snap()!.hasRemote) {
      items.push([t('Push to the remote'), () => this.ui.act(t('Pushing'), async () => {
        const upstream = await this.tauri.invoke('branch_publish', { path: this.store.repo(), name: b.name });
        await this.refresh();
        this.ui.note(t('Branch {name} is pushed to {upstream}.', { name: b.name, upstream }), 'ok');
      })]);
    }
    if (!b.remote && !isCurrent) items.push([t('Delete…'), () => this.deleteBranch(b), 'danger']);
    if (b.remote) items.push([t('Delete on the remote…'), () => this.deleteRemoteBranch(b), 'danger']);
    return items;
  }

  openBranchMenu(b: Branch): void {
    const open = this.store.branchMenu() !== b.name;
    this.store.branchMenu.set(open ? b.name : null);
    this.store.menu.set(open ? 'branch' : null);
    this.render.focus(() => document.querySelector<HTMLElement>('.branch-menu button'));
  }

  // ---------- Remotes ----------

  async openRemotes(): Promise<void> {
    this.ui.closeMenu();
    const t = this.t;
    const d = this.dialogs;
    const form: DialogForm = { list: null, name: '', url: '', editing: null, editUrl: '', renaming: null, newName: '', removing: null };
    const load = async () => {
      try {
        form['list'] = await this.tauri.invoke('remotes_list', { path: this.store.repo() });
      } catch (e) {
        form['list'] = [];
        d.note.set(this.i18n.noticeText(e));
      }
      d.draw();
    };
    const remoteDo = async (label: string, command: string, args: Record<string, unknown>, after: () => void, fetchAfter = false) => {
      d.note.set('');
      await this.ui.act(label, async () => {
        try {
          await this.tauri.invoke(command, { path: this.store.repo(), ...args });
        } catch (e) {
          d.note.set(this.i18n.noticeText(e));
          return;
        }
        after();
        if (fetchAfter) {
          try {
            const failed = await this.tauri.invoke<string[]>('fetch', { path: this.store.repo() });
            if (failed?.length) d.note.set(t('Fetched, but {names} could not be reached. Check its address under Remotes.', { names: failed.join(', ') }));
          } catch (e) {
            d.note.set(t('Added, but fetching failed: {error}', { error: this.i18n.noticeText(e) }));
          }
        }
        await this.refresh();
        await load();
      });
      d.draw();
    };
    d.open(t('Remotes'), (f) => {
      const rows: Block[] = ((f['list'] || []) as { name: string; url: string }[]).map((r) => {
        if (f['editing'] === r.name) {
          return { k: 'box', tag: 'li', cls: 'remote-row', kids: [
            { k: 'name', text: r.name },
            { k: 'input', cls: 'mono grow', value: f['editUrl'], aria: t('New address for {name}', { name: r.name }), set: (v) => { f['editUrl'] = v; } },
            { k: 'button', btn: d.button(t('Save'), () => remoteDo(t('Saving'), 'remote_set_url', { name: r.name, url: f['editUrl'] }, () => { f['editing'] = null; }), 'primary') },
            { k: 'button', btn: d.button(t('Cancel'), () => { f['editing'] = null; d.draw(); }) },
          ] };
        }
        if (f['renaming'] === r.name) {
          return { k: 'box', tag: 'li', cls: 'remote-row', kids: [
            { k: 'input', cls: 'grow', value: f['newName'], aria: t('New name for {name}', { name: r.name }), set: (v) => { f['newName'] = v; } },
            { k: 'button', btn: d.button(t('Rename'), () => remoteDo(t('Renaming'), 'remote_rename', { old: r.name, new: f['newName'] }, () => { f['renaming'] = null; }), 'primary') },
            { k: 'button', btn: d.button(t('Cancel'), () => { f['renaming'] = null; d.draw(); }) },
          ] };
        }
        return { k: 'box', tag: 'li', cls: 'remote-row', kids: [
          { k: 'name', text: r.name, detail: r.url },
          { k: 'button', btn: d.button(t('Change'), () => { f['editing'] = r.name; f['editUrl'] = r.url; d.draw(); }) },
          { k: 'button', btn: d.button(t('Rename'), () => { f['renaming'] = r.name; f['newName'] = r.name; d.draw(); }) },
          { k: 'button', btn: f['removing'] === r.name
            ? d.button(t('Remove? Click again'), () => remoteDo(t('Removing'), 'remote_remove', { name: r.name }, () => { f['removing'] = null; }), 'danger')
            : d.button(t('Remove'), () => { f['removing'] = r.name; d.draw(); }, 'warn-btn') },
        ] };
      });
      return {
        body: [
          f['list'] === null ? d.p(t('Loading…')) : f['list'].length ? { k: 'box', tag: 'ul', cls: 'remote-list', kids: rows } : d.p(t('This repository has no remotes yet.')),
          { k: 'h3', text: t('Add a remote') },
          { k: 'box', tag: 'div', cls: 'fields', kids: [
            { k: 'text', label: t('Name'), key: 'name', placeholder: 'upstream' },
            { k: 'text', label: t('Address'), key: 'url', mono: true, placeholder: 'https://… or git@…' },
          ] },
          d.p(t('Only https and ssh addresses. After adding, Tak fetches its branches.'), 'small muted'),
        ],
        buttons: [
          d.button(t('Add'), () => remoteDo(t('Adding remote'), 'remote_add', { name: f['name'], url: f['url'] }, () => { f['name'] = ''; f['url'] = ''; }, true), 'primary'),
          d.button(t('Close'), () => d.close()),
        ],
      };
    }, form);
    await load();
  }

  // ---------- Stash and discard ----------

  stashDialog(): void {
    const snap = this.store.snap();
    if (!snap || !snap.changes.length) return;
    const t = this.t;
    const d = this.dialogs;
    const staged = this.store.stagedCount();
    d.open(t('Put changes aside'), (f) => ({
      body: [
        { k: 'text', label: t('Description'), key: 'message', placeholder: t('What were you working on?') },
        staged ? { k: 'box', tag: 'div', cls: 'col tight', role: 'radiogroup', aria: t('What to put aside'), kids: [
          { k: 'radio', name: 'stash-what', key: 'what', value: 'all', label: t('All changes') },
          { k: 'radio', name: 'stash-what', key: 'what', value: 'staged', label: t('Only staged changes'), hint: t('{n} staged; everything else stays where it is.', { n: this.i18n.plural(staged, 'file', 'files') }) },
        ] } : null,
        f['what'] === 'staged' ? null : { k: 'tick', label: t('Include new files'), key: 'untracked' },
        f['what'] === 'staged' ? null : { k: 'tick', label: t('Keep staged changes staged'), key: 'keep', hint: t('The staged changes stay in place and are also saved.') },
        d.p(f['what'] === 'staged'
          ? t('Only the staged changes are put aside. Bring them back from Stashes in the sidebar.')
          : t('Your working tree is clean afterwards, so you can switch branches. Bring the changes back from Stashes in the sidebar.'), 'small muted'),
      ],
      buttons: [
        d.button(t('Put aside'), async () => {
          const ok = await d.run(t('Putting aside'), async () => {
            await this.tauri.invoke('stash_push', { path: this.store.repo(), message: f['message'] || '', includeUntracked: !!f['untracked'], keepIndex: !!f['keep'], stagedOnly: f['what'] === 'staged' });
            await this.refresh();
          });
          if (ok) this.ui.note(t('Your changes are put aside.'), 'ok');
        }, 'primary'),
        d.cancel(),
      ],
    }), { message: '', untracked: true, keep: false, what: 'all' });
  }

  discardDialog(changes: Change[] | null): void {
    const t = this.t;
    const d = this.dialogs;
    const all = changes === null;
    const list = all ? this.store.snap()!.changes : changes;
    if (!list.length) return;
    const conflicted = list.some((c) => c.conflicted);
    d.open(all ? t('Discard all changes') : t('Discard changes'), () => ({
      body: [
        d.p(t('These files go back to how they are in the last commit.')),
        { k: 'files', items: list.slice(0, 12).map((c) => ({ text: c.path, note: c.unstaged === 'untracked' && !c.staged ? ` (${t('new, will be removed')})` : undefined })),
          more: list.length > 12 ? t('and {n} more', { n: list.length - 12 }) : undefined },
        { k: 'checks', items: [conflicted ? ['bad', t('A file has a conflict'), t('Resolve it first.')] : ['ok', t('Safety net'), t('Tak puts a copy under Stashes first, so you can bring it back if you change your mind.')]] },
      ],
      buttons: [
        d.button(t('Discard'), async () => {
          const ok = await d.run(t('Discarding'), async () => {
            if (all) await this.tauri.invoke('discard_all', { path: this.store.repo() });
            else await this.tauri.invoke('discard', { path: this.store.repo(), files: list.flatMap((c) => (c.originalPath ? [c.path, c.originalPath] : [c.path])) });
            await this.refresh();
          });
          if (ok) this.ui.note(t('Discarded. A copy is under Stashes.'), 'ok');
        }, 'danger', conflicted),
        d.cancel(),
      ],
    }));
  }

  stashPop(s: Stash): Promise<void> {
    const t = this.t;
    return this.ui.act(t('Bringing changes back'), async () => {
      const outcome = await this.tauri.invoke<Outcome>('stash_pop', { path: this.store.repo(), index: s.index, id: s.id });
      await this.refresh();
      if (outcome.conflicts.length) this.afterOutcome(outcome);
      else this.ui.note(t('Your changes are back.'), 'ok');
    });
  }

  /// Keeps the local changes of a file out of every commit, for example a settings
  /// file changed to debug. The file stays in the repository as it is.
  keepLocal(file: string): Promise<void> {
    const t = this.t;
    return this.ui.act(t('Keeping local'), async () => {
      await this.tauri.invoke('keep_local', { path: this.store.repo(), file });
      await this.refresh();
      this.ui.note(t('{path} is kept local: its changes are never committed or pushed.', { path: file }), 'ok');
    });
  }

  /// Lets a kept file take part in commits again; its changes show up as changes.
  stopKeeping(file: string): Promise<void> {
    const t = this.t;
    return this.ui.act(t('Updating'), async () => {
      await this.tauri.invoke('stop_keeping_local', { path: this.store.repo(), file });
      await this.refresh();
      this.ui.note(t('{path} can be committed again.', { path: file }), 'ok');
    });
  }

  /// Shows the saved local version of a kept file in the file manager.
  showKeptCopy(file: string): Promise<void> {
    return this.ui.act(this.t('Opening'), () => this.tauri.invoke('kept_copy_show', { path: this.store.repo(), file }));
  }

  dropKeptCopy(file: string): void {
    const t = this.t;
    const d = this.dialogs;
    d.open(t('Throw away'), () => ({
      body: [d.p(t('Your local version of {path} is thrown away. This cannot be undone.', { path: file }))],
      buttons: [
        d.button(t('Throw away'), async () => {
          await d.run(t('Throwing away'), async () => {
            await this.tauri.invoke('kept_copy_drop', { path: this.store.repo(), file });
            await this.refresh();
          });
        }, 'danger'),
        d.cancel(),
      ],
    }));
  }

  stashDrop(s: Stash): void {
    const t = this.t;
    const d = this.dialogs;
    d.open(t('Throw away'), () => ({
      body: [d.p(t('“{name}” is removed from Stashes. This cannot be undone.', { name: stashLabel(s) }))],
      buttons: [
        d.button(t('Throw away'), async () => {
          const ok = await d.run(t('Throwing away'), async () => {
            await this.tauri.invoke('stash_drop', { path: this.store.repo(), index: s.index, id: s.id });
            await this.refresh();
          });
          if (ok) this.ui.note(t('Thrown away.'), 'ok');
        }, 'danger'),
        d.cancel(),
      ],
    }));
  }

  // ---------- Push, with force if needed ----------

  async smartPush(): Promise<void> {
    if (!this.store.snap()) return;
    const t = this.t;
    const d = this.dialogs;
    let ps: { needsForce: boolean; overwritten: CommitRef[]; expected: string; upstream?: string | null; publishAs?: string | null };
    try {
      ps = await this.tauri.invoke('push_state', { path: this.store.repo() });
    } catch (e) {
      this.ui.note(this.i18n.noticeText(e), 'error');
      return;
    }
    if (ps.publishAs) {
      this.publishDialog(ps.upstream!, ps.publishAs);
      return;
    }
    if (!ps.needsForce) {
      await this.work.push();
      return;
    }
    d.open(t('Force push'), () => ({
      body: [
        d.p(t('{branch} and {upstream} have gone apart, for example after an amend, rebase or reset. A normal push is not possible.', { branch: this.currentBranch(), upstream: ps.upstream || t('its remote') })),
        { k: 'checks', items: [
          ['warn', t(ps.overwritten.length === 1 ? '1 commit on {upstream} will be replaced' : '{n} commits on {upstream} will be replaced', { n: ps.overwritten.length, upstream: ps.upstream || t('the remote') }), t('They disappear from the remote branch.'), ps.overwritten],
          ['ok', t('Safe against other people’s work'), t('Tak pushes with a lease: if someone else pushed in the meantime, nothing is overwritten and you get a message.')],
        ] },
      ],
      buttons: [
        d.button(t('Force push'), async () => {
          const ok = await d.run(t('Pushing'), async () => {
            await this.tauri.invoke('push_force', { path: this.store.repo(), expected: ps.expected });
            await this.refresh();
          });
          if (ok) this.work.pushedNote(t('Pushed with force.'));
        }, 'danger'),
        d.cancel(),
      ],
    }));
  }

  /// The branch follows a remote branch with another name, for example origin/main after
  /// `git switch -c topic origin/main`, or its old name after a rename. Tak never pushes
  /// there, but offers to publish the branch under its own name.
  private publishDialog(upstream: string, publishAs: string): void {
    const t = this.t;
    const d = this.dialogs;
    const branch = this.currentBranch();
    d.open(t('Push under its own name'), () => ({
      body: [
        d.p(t('{branch} follows {upstream}, which has another name. Tak does not push there, so your commits cannot end up on the wrong branch.', { branch, upstream })),
        { k: 'checks', items: [
          ['ok', t('Pushes to {name}', { name: publishAs }), t('From now on that is the upstream of this branch.')],
          ['ok', t('{upstream} stays as it is', { upstream })],
        ] },
      ],
      buttons: [
        d.button(t('Push as {name}', { name: publishAs }), async () => {
          let to = publishAs;
          const ok = await d.run(t('Pushing'), async () => {
            to = await this.tauri.invoke('branch_publish', { path: this.store.repo(), name: branch });
            await this.refresh();
          });
          if (ok) this.work.pushedNote(t('Pushed. The upstream is now {upstream}.', { upstream: to }));
        }, 'primary'),
        d.cancel(),
      ],
    }));
  }

  // ---------- Commit actions: cherry-pick, revert, reset ----------

  async pickDialog(commit: CommitRef, revert: boolean): Promise<void> {
    const t = this.t;
    const d = this.dialogs;
    const cur = this.currentBranch() || 'HEAD';
    const form: DialogForm = { check: null };
    d.open(revert ? t('Revert') : t('Cherry-pick'), (f) => {
      const c = f['check'];
      const items: Check[] = [];
      if (!c) items.push(['wait', t('Checking…')]);
      else if (c.error) items.push(['bad', this.i18n.noticeText(c.error)]);
      else items.push(c.length ? ['warn', t(c.length === 1 ? 'A conflict is expected in 1 file' : 'Conflicts are expected in {n} files', { n: c.length }), c.join(', ') + ' — ' + t('you resolve them in Tak.')] : ['ok', t('Applies without conflicts')]);
      return {
        body: [
          d.p(`${commit.shortId} “${commit.subject}”`),
          d.p(revert ? t('Makes a new commit on {cur} that undoes this change. The history stays intact.', { cur }) : t('Takes over this change as a new commit on {cur}.', { cur })),
          { k: 'checks', items },
        ],
        buttons: [
          d.button(revert ? t('Revert') : t('Cherry-pick'), async () => {
            let outcome: Outcome | null = null;
            const ok = await d.run(revert ? t('Reverting') : t('Cherry-picking'), async () => {
              outcome = await this.tauri.invoke(revert ? 'revert' : 'cherry_pick', { path: this.store.repo(), id: commit.id });
              await this.refresh();
            });
            if (ok) this.afterOutcome(outcome, revert ? t('{id} is reverted.', { id: commit.shortId }) : t('{id} is cherry-picked onto {cur}.', { id: commit.shortId, cur }));
          }, 'primary', !c || !!c.error),
          d.cancel(),
        ],
      };
    }, form);
    try {
      form['check'] = await this.tauri.invoke('pick_check', { path: this.store.repo(), id: commit.id, revert });
    } catch (e) {
      form['check'] = { error: e };
    }
    d.draw();
  }

  async resetDialog(commit: CommitRef): Promise<void> {
    const t = this.t;
    const d = this.dialogs;
    const cur = this.currentBranch() || 'HEAD';
    const form: DialogForm = { mode: 'mixed', check: null };
    d.open(t('Reset to here'), (f) => {
      const c = f['check'];
      const items: Check[] = [];
      if (!c) items.push(['wait', t('Checking…')]);
      else if (c.error) items.push(['bad', this.i18n.noticeText(c.error)]);
      else {
        items.push(c.removed.length ? ['warn', t(c.removed.length === 1 ? '1 commit leaves {cur}' : '{n} commits leave {cur}', { n: c.removed.length, cur }), '', c.removed] : ['ok', t('No commits leave {cur}', { cur })]);
        if (c.pushed) items.push(['warn', t(c.pushed === 1 ? '1 of them is already pushed' : '{n} of them are already pushed', { n: c.pushed }), t('The next push then needs a force push, which Tak asks you to confirm.')]);
        if (f['mode'] === 'hard' && c.dirty) items.push(['ok', t('Your local changes are saved first'), t('They go under Stashes.')]);
      }
      return {
        body: [
          d.p(t('Move {cur} to {id} “{subject}”.', { cur, id: commit.shortId, subject: commit.subject })),
          { k: 'radio', name: 'reset', key: 'mode', value: 'soft', label: t('Soft'), hint: t('The commits disappear; their changes stay staged.') },
          { k: 'radio', name: 'reset', key: 'mode', value: 'mixed', label: t('Mixed'), hint: t('The commits disappear; their changes stay in your working tree.') },
          { k: 'radio', name: 'reset', key: 'mode', value: 'hard', label: t('Hard'), hint: t('The commits and your local changes disappear. Tak saves your local changes under Stashes first.'), danger: true },
          { k: 'checks', items },
        ],
        buttons: [
          d.button(t('Reset'), async () => {
            const ok = await d.run(t('Resetting'), async () => {
              await this.tauri.invoke('reset', { path: this.store.repo(), target: commit.id, mode: f['mode'] });
              await this.refresh();
            });
            if (ok) {
              this.ui.note(t('{cur} is now at {id}.', { cur, id: commit.shortId }), 'ok');
              this.nav().showPage('history');
            }
          }, f['mode'] === 'hard' ? 'danger' : 'primary', !c || !!c.error),
          d.cancel(),
        ],
      };
    }, form);
    try {
      form['check'] = await this.tauri.invoke('reset_check', { path: this.store.repo(), target: commit.id });
    } catch (e) {
      form['check'] = { error: e };
    }
    d.draw();
  }

  // ---------- Context menus ----------

  commitCtxItems(c: Commit): CtxItem[] {
    const t = this.t;
    const branch = this.store.snap()!.branch;
    const commit = { id: c.id, shortId: c.shortId, subject: c.subject };
    return [
      [t('Open commit details'), () => this.inspect().openCommit(c.id)],
      [t('Copy commit id'), () => this.ui.copyText(c.id)],
      null,
      [t('Branch from here…'), () => this.newBranch(c.id, t('commit {id}', { id: c.shortId }))],
      [t('Cherry-pick…'), () => this.pickDialog(commit, false), '', !branch],
      [t('Revert…'), () => this.pickDialog(commit, true), '', !branch],
      [t('Reset to here…'), () => this.resetDialog(commit), '', !branch],
      null,
      [t('Clean up from here…'), () => this.cleanup().open(c.id), '', !branch],
      [t('Fixup for this commit'), () => this.cleanup().fixupFor(commit), '', !branch || !this.store.stagedCount()],
    ];
  }

  fileCtxItems(change: Change): CtxItem[] {
    const t = this.t;
    const fully = !!change.staged && !change.unstaged;
    const isNew = change.unstaged === 'untracked' || change.staged === 'added';
    if (change.conflicted) {
      return [[t('Resolve conflict…'), () => { this.conflicts().setFile(change.path); this.nav().showPage('conflicts'); }]];
    }
    return [
      [fully ? t('Unstage') : t('Stage'), () => this.work.toggleFile(change)],
      [t('Discard changes…'), () => this.discardDialog([change]), 'danger'],
      null,
      [t('Keep local, never commit'), () => this.keepLocal(change.path), '', isNew || !!change.staged || change.unstaged === 'deleted'],
      isNew ? null : [t('History and blame'), () => this.inspect().openFile(change.path, 'history')],
      [t('Copy path'), () => this.ui.copyText(change.path)],
    ];
  }

  stashCtxItems(s: Stash): CtxItem[] {
    const t = this.t;
    return [
      [t('See what is in it'), () => this.inspect().openCommit(s.id, { stash: true })],
      [t('Bring back'), () => this.stashPop(s)],
      null,
      [t('Throw away…'), () => this.stashDrop(s), 'danger'],
    ];
  }

  repoCtxItems(path: string): CtxItem[] {
    const t = this.t;
    return [
      [t('Open'), () => this.workspace.openRepo(path), '', path === this.store.repo()],
      [t('Copy path'), () => this.ui.copyText(path)],
      null,
      [t('Remove…'), () => this.removeRepo(path), 'danger'],
    ];
  }

  // ---------- Remove repository ----------

  async removeRepo(path: string): Promise<void> {
    this.ui.closeMenu();
    const t = this.t;
    const d = this.dialogs;
    const isOpen = path === this.store.repo();
    const form: DialogForm = { mode: 'list', check: null };
    d.open(t('Remove repository'), (f) => {
      const c = f['check'];
      const items: Check[] = [];
      if (!c) items.push(['wait', t('Checking what exists only in this folder…')]);
      else if (c.error) items.push(['warn', t('The folder could not be checked'), this.i18n.noticeText(c.error)]);
      else {
        items.push(c.changes ? ['warn', t(c.changes === 1 ? '1 file has local changes' : '{n} files have local changes', { n: c.changes })] : ['ok', t('No local changes')]);
        if (c.unpushed.length) {
          for (const u of c.unpushed) items.push(['warn', t(u.count === 1 ? '1 commit on {branch} is not pushed' : '{n} commits on {branch} are not pushed', { n: u.count, branch: u.branch })]);
        } else items.push(['ok', t('Every commit is pushed')]);
        if (c.stashes) items.push(['warn', t(c.stashes === 1 ? '1 stash' : '{n} stashes', { n: c.stashes })]);
      }
      const trash = f['mode'] === 'trash';
      return {
        body: [
          d.p(`${baseName(path)} · ${path}`, 'mono small'),
          { k: 'radio', name: 'rm', key: 'mode', value: 'list', label: t('Remove from the list only'), hint: t('The folder stays. You can open it again later.') },
          { k: 'radio', name: 'rm', key: 'mode', value: 'trash', label: t('Move the folder to the Recycle Bin'), hint: t('Removes it from the list and puts the whole folder in the Recycle Bin.'), danger: true },
          trash ? { k: 'checks', items } : null,
          trash && c && !c.error && (c.changes || c.unpushed.length || c.stashes) ? d.p(t('Whatever is not pushed then only exists in the Recycle Bin.'), 'small warn-text') : null,
        ],
        buttons: [
          d.button(trash ? t('Move to the Recycle Bin') : t('Remove from the list'), async () => {
            const ok = await d.run(t('Removing'), async () => {
              if (trash) {
                if (isOpen) this.terminals().closeAll();
                await this.tauri.invoke('repo_trash', { path });
              }
              this.forgetRepo(path);
            });
            if (ok) this.ui.note(trash ? t('{name} is in the Recycle Bin.', { name: baseName(path) }) : t('{name} is removed from the list.', { name: baseName(path) }), 'ok');
          }, trash ? 'danger' : 'primary', trash && !c),
          d.cancel(),
        ],
      };
    }, form);
    try {
      form['check'] = await this.tauri.invoke('repo_remove_check', { path });
    } catch (e) {
      form['check'] = { error: e };
    }
    d.draw();
  }

  private forgetRepo(path: string): void {
    const s = this.store;
    s.recent.set(s.recent().filter((r) => r !== path));
    if (path === s.repo()) {
      this.terminals().closeAll();
      s.repo.set(null);
      s.snap.set(null);
      s.page.set('history');
      this.pipelines().reset();
      this.inspect().reset();
      this.nav().reset();
    }
    this.workspace.wsSave();
  }
}
