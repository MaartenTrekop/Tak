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

/// A piece of the file for the two-sided view: plain text or a conflict block.
export interface Segment {
  kind: 'text' | 'conflict';
  text?: string;
  ours: string;
  theirs: string;
  oursLabel: string;
  theirsLabel: string;
}

/// The three versions, as in KDiff3: A the common ancestor, B ours, C theirs.
export type Version = 'A' | 'B' | 'C';

/// A piece of the three-way view. Lines keep their line endings.
export interface Part {
  kind: 'same' | 'auto' | 'conflict';
  from: '' | 'ours' | 'theirs' | 'both';
  base: string[];
  ours: string[];
  theirs: string[];
}

export interface ConflictData {
  path: string;
  hasOurs: boolean;
  hasTheirs: boolean;
  /// The versions have different text encodings: only a whole version can be chosen.
  mixedEncoding?: boolean;
  segments: Segment[];
  /// Null when a side is missing (deleted) or the file is binary.
  threeWay: Part[] | null;
}

interface CfState {
  file: string | null;
  data: ConflictData | null;
  /// Per conflict the chosen versions, in the order they were clicked.
  choices: Version[][];
  /// The two-sided view: per conflict block ours, theirs or both.
  sideChoices: Choice[];
  /// The conflict the toolbar acts on.
  current: number;
  editing: boolean;
  text: string;
  error: unknown;
  loadingFor: string | null;
}

/// Resolving conflicts: pick a side per hunk, take the whole file from one side,
/// or edit it yourself. Then finish or abort the operation.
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
    super({ file: null, data: null, choices: [], sideChoices: [], current: 0, editing: false, text: '', error: null, loadingFor: null });
  }

  setFile(file: string | null): void {
    this.patch({ file, data: null, error: null, loadingFor: null, editing: false, current: 0 });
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
      cf.choices = (data.threeWay || []).filter((x) => x.kind === 'conflict').map(() => []);
      cf.sideChoices = data.segments.filter((x) => x.kind === 'conflict').map(() => null);
      cf.current = 0;
    } catch (e) {
      if (cf.file !== file) return;
      cf.error = e;
    } finally {
      if (cf.loadingFor === file) cf.loadingFor = null;
    }
    this.touch();
  }

  /// The lines of one version of a part.
  static lines(part: Part, v: Version): string[] {
    return v === 'A' ? part.base : v === 'B' ? part.ours : part.theirs;
  }

  /// The resulting file. An open conflict is written with conflict markers.
  result = (): string => {
    const cf = this.state();
    const parts = cf.data?.threeWay;
    if (!parts) return '';
    const names = this.sideNames();
    let i = 0;
    return parts.map((p) => {
      if (p.kind !== 'conflict') return (p.from === 'theirs' ? p.theirs : p.ours).join('');
      const picked = cf.choices[i++] || [];
      if (picked.length) return picked.map((v) => Conflicts.lines(p, v).join('')).join('');
      const end = (lines: string[]) => lines.join('') + (lines.length && !lines[lines.length - 1].endsWith('\n') ? '\n' : '');
      return `<<<<<<< ${names.ours}\n${end(p.ours)}||||||| ${this.i18n.t('Common ancestor')}\n${end(p.base)}=======\n${end(p.theirs)}>>>>>>> ${names.theirs}\n`;
    }).join('');
  };

  /// The resulting file in the two-sided view.
  sideResult = (): string => {
    const cf = this.state();
    if (!cf.data) return '';
    let i = 0;
    return cf.data.segments.map((s) => {
      if (s.kind === 'text') return s.text;
      const c = cf.sideChoices[i++];
      if (c === 'ours') return s.ours;
      if (c === 'theirs') return s.theirs;
      if (c === 'both') return s.ours + s.theirs;
      return `<<<<<<< ${s.oursLabel}\n${s.ours}=======\n${s.theirs}>>>>>>> ${s.theirsLabel}\n`;
    }).join('');
  };

  choose(index: number, choice: Choice): void {
    this.raw.sideChoices[index] = choice;
    this.touch();
  }

  conflictCount = (): number => this.state().choices.length;
  openCount = (): number => this.state().choices.filter((c) => !c.length).length;

  /// Turns a version on or off for the current conflict; several are kept in click order.
  toggle(v: Version, index = this.raw.current): void {
    const now = this.raw.choices[index];
    if (!now) return;
    this.raw.choices[index] = now.includes(v) ? now.filter((x) => x !== v) : [...now, v];
    this.touch();
  }

  /// Every conflict that is still open gets version `v`.
  rest(v: Version): void {
    this.raw.choices = this.raw.choices.map((c) => (c.length ? c : [v]));
    this.touch();
  }

  clearChoices(): void {
    this.raw.choices = this.raw.choices.map(() => []);
    this.touch();
  }

  goTo(index: number): void {
    const n = this.raw.choices.length;
    if (!n) return;
    this.patch({ current: ((index % n) + n) % n });
  }

  /// The next open conflict after the current one, or else the next file with conflicts.
  nextOpen(): void {
    const cf = this.raw;
    const n = cf.choices.length;
    for (let step = 1; step <= n; step++) {
      const i = (cf.current + step) % n;
      if (!cf.choices[i].length) {
        this.goTo(i);
        return;
      }
    }
    const files = this.files();
    const other = files.find((f) => f !== cf.file);
    if (other) this.setFile(other);
  }

  sideNames = (): { ours: string; theirs: string } => {
    const t = this.i18n.t;
    const op = this.store.snap()?.operation;
    if (op && op.kind === 'rebase') return { ours: t('Target branch'), theirs: t('Your commit') };
    if (op) return { ours: t('Your branch'), theirs: t('Incoming') };
    return { ours: t('Current'), theirs: t('From the stash') };
  };

  /// Whether the file itself uses Windows line endings; conflict markers do not count.
  private windowsLines(): boolean {
    const data = this.raw.data;
    const text = data?.threeWay
      ? data.threeWay.flatMap((p) => [...p.ours, ...p.theirs]).join('')
      : (data?.segments || []).map((s) => (s.text || '') + s.ours + s.theirs).join('');
    const crlf = (text.match(/\r\n/g) || []).length;
    return crlf > (text.match(/\n/g) || []).length - crlf;
  }

  /// A text field turns every line ending into \n. A file with Windows line endings gets
  /// them back, otherwise editing one line would change the whole file.
  setText(typed: string): void {
    this.raw.text = this.windowsLines() ? typed.replace(/\r?\n/g, '\r\n') : typed;
  }

  edit(on: boolean): void {
    if (on) this.raw.text = this.store.conflictView() === 'two' ? this.sideResult() : this.result();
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
