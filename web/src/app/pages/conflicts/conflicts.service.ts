import { Injectable, inject } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Versioned, lazy } from '../../core/lazy';
import { Nav } from '../../core/nav';
import { Store } from '../../core/store';
import { Tauri } from '../../core/tauri';
import { Operation } from '../../core/types';
import { Ui } from '../../core/ui';
import { Workspace } from '../../core/workspace';
import { Dialogs } from '../../dialogs/dialogs.service';

export type Choice = 'ours' | 'theirs' | 'both' | null;

export interface Segment {
  kind: 'text' | 'conflict';
  text?: string;
  ours: string;
  theirs: string;
  oursLabel: string;
  theirsLabel: string;
}

export interface ConflictData {
  path: string;
  hasOurs: boolean;
  hasTheirs: boolean;
  segments: Segment[];
}

interface CfState {
  file: string | null;
  data: ConflictData | null;
  choices: Choice[];
  editing: boolean;
  text: string;
  error: unknown;
  loadingFor: string | null;
}

/// Conflicten oplossen: per blok een kant kiezen, het hele bestand van één kant nemen,
/// of zelf bewerken. Daarna de bewerking afronden of afbreken.
@Injectable({ providedIn: 'root' })
export class Conflicts extends Versioned<CfState> {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly dialogs = inject(Dialogs);
  private readonly workspace = inject(Workspace);
  private readonly nav = lazy(Nav);

  constructor() {
    super({ file: null, data: null, choices: [], editing: false, text: '', error: null, loadingFor: null });
  }

  setFile(file: string | null): void {
    this.patch({ file, data: null, error: null, loadingFor: null, editing: false });
  }

  files = (): string[] => {
    const snap = this.store.snap();
    if (!snap) return [];
    return snap.changes.filter((c) => c.conflicted).map((c) => c.path);
  };

  async load(): Promise<void> {
    const cf = this.raw;
    const file = cf.file;
    if (!file || cf.loadingFor === file) return;
    cf.loadingFor = file;
    try {
      const data = await this.tauri.invoke<ConflictData>('conflict_file', { path: this.store.repo(), file });
      if (cf.file !== file) return;
      cf.data = data;
      cf.choices = data.segments.filter((x) => x.kind === 'conflict').map(() => null);
    } catch (e) {
      if (cf.file !== file) return;
      cf.error = e;
    } finally {
      if (cf.loadingFor === file) cf.loadingFor = null;
    }
    this.touch();
  }

  result = (): string => {
    const cf = this.state();
    if (!cf.data) return '';
    let i = 0;
    return cf.data.segments.map((s) => {
      if (s.kind === 'text') return s.text;
      const c = cf.choices[i++];
      if (c === 'ours') return s.ours;
      if (c === 'theirs') return s.theirs;
      if (c === 'both') return s.ours + s.theirs;
      return `<<<<<<< ${s.oursLabel}\n${s.ours}=======\n${s.theirs}>>>>>>> ${s.theirsLabel}\n`;
    }).join('');
  };

  sideNames = (): { ours: string; theirs: string } => {
    const t = this.i18n.t;
    const op = this.store.snap()?.operation;
    if (op && op.kind === 'rebase') return { ours: t('Base'), theirs: t('Your commit') };
    if (op) return { ours: t('Your branch'), theirs: t('Incoming') };
    return { ours: t('Current'), theirs: t('From the stash') };
  };

  choose(index: number, choice: Choice): void {
    this.raw.choices[index] = choice;
    this.touch();
  }

  edit(on: boolean): void {
    if (on) this.raw.text = this.result();
    this.patch({ editing: on });
  }

  async resolve(command: string, args: Record<string, unknown>): Promise<void> {
    const t = this.i18n.t;
    const file = this.raw.file;
    await this.ui.act(t('Resolving'), async () => {
      await this.tauri.invoke(command, { path: this.store.repo(), file, ...args });
      this.setFile(null);
      await this.workspace.refresh();
      this.ui.note(t('{file} is resolved.', { file }), 'ok');
    });
  }

  async finish(): Promise<void> {
    const t = this.i18n.t;
    let outcome: { conflicts: string[] } | null = null;
    await this.ui.act(t('Finishing'), async () => {
      outcome = await this.tauri.invoke('op_continue', { path: this.store.repo() });
      await this.workspace.refresh();
    });
    if (!outcome) return;
    const done = outcome as { conflicts: string[] };
    if (done.conflicts.length) {
      this.setFile(done.conflicts[0]);
      this.ui.note(t('The next commit also has conflicts. Resolve them here.'), 'info');
    } else {
      this.nav().showPage('history');
      this.ui.note(t('Done.'), 'ok');
    }
  }

  abort(): void {
    const t = this.i18n.t;
    const d = this.dialogs;
    d.open(t('Abort'), () => ({
      body: [d.p(t('Everything goes back to how it was before you started. Choices you made here are lost.'))],
      buttons: [
        d.button(t('Abort'), async () => {
          const ok = await d.run(t('Aborting'), async () => {
            await this.tauri.invoke('op_abort', { path: this.store.repo() });
            await this.workspace.refresh();
          });
          if (ok) {
            this.nav().showPage('history');
            this.ui.note(t('Aborted. Everything is as it was.'), 'ok');
          }
        }, 'danger'),
        d.cancel(),
      ],
    }));
  }

  title = (op: Operation | null | undefined): string => {
    const t = this.i18n.t;
    const cur = this.store.snap()?.branch || 'HEAD';
    if (!op) return t('Conflicts after bringing changes back');
    if (op.kind === 'rebase') return op['step'] ? t('Rebasing {cur} · commit {n} of {m}', { cur, n: op['step'], m: op['steps'] }) : t('Rebasing {cur}', { cur });
    if (op.kind === 'cherrypick') return t('Cherry-pick onto {cur}', { cur });
    if (op.kind === 'revert') return t('Revert on {cur}', { cur });
    return op['message'] || t('Merging into {cur}', { cur });
  };
}
