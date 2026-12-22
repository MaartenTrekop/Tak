import { Injectable, inject, signal } from '@angular/core';

import { I18n } from '../../core/i18n';
import { lazy } from '../../core/lazy';
import { Store } from '../../core/store';
import { Tauri } from '../../core/tauri';
import { Change, Diff } from '../../core/types';
import { Ui } from '../../core/ui';
import { Workspace } from '../../core/workspace';
import { Dialogs } from '../../dialogs/dialogs.service';

export type View = 'unstaged' | 'staged';

/// The preview of the selected file, with staging by line or by hunk.
@Injectable({ providedIn: 'root' })
export class Preview {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly dialogs = inject(Dialogs);
  private readonly workspace = lazy(Workspace);

  readonly view = signal<View>('unstaged');
  readonly sel = signal<Set<number>>(new Set());
  private forFile: string | null = null;
  // The preview belongs to the last selected file; an answer to an earlier request no longer counts.
  private request = 0;

  private pickView(change: Change | null): View {
    if (!change) return 'unstaged';
    const view = this.view();
    if (this.forFile === change.path && ((view === 'staged' && change.staged) || (view === 'unstaged' && change.unstaged))) return view;
    return change.unstaged ? 'unstaged' : 'staged';
  }

  async load(): Promise<void> {
    const s = this.store;
    this.request += 1;
    const request = this.request;
    const file = s.file();
    if (!s.repo() || !file) {
      s.diff.set(null);
      return;
    }
    const change = s.fileChange(file);
    const view = this.pickView(change);
    if (this.forFile !== file || this.view() !== view) this.sel.set(new Set());
    this.forFile = file;
    this.view.set(view);
    let diff: Diff;
    try {
      // A file with a conflict has no separate sides to stage by line.
      diff = change && change.conflicted
        ? await this.tauri.invoke<Diff>('file_diff', { path: s.repo(), file })
        : await this.tauri.invoke<Diff>('diff_view', { path: s.repo(), file, staged: view === 'staged' });
    } catch (e) {
      diff = { error: this.i18n.noticeText(e), lines: [], added: 0, removed: 0 };
    }
    if (request !== this.request) return;
    s.diff.set(diff);
    // Lines that no longer exist cannot stay selected.
    this.sel.set(new Set([...this.sel()].filter((i) => diff.lines[i] && ['added', 'removed'].includes(diff.lines[i].kind))));
  }

  pickFile(path: string): void {
    this.store.file.set(path);
    this.store.diff.set(null);
    this.load();
  }

  setView(view: View): void {
    if (this.view() === view) return;
    this.view.set(view);
    this.sel.set(new Set());
    this.store.diff.set(null);
    this.load();
  }

  toggleLine(i: number): void {
    const sel = new Set(this.sel());
    if (sel.has(i)) sel.delete(i);
    else sel.add(i);
    this.sel.set(sel);
  }

  clearLines(): void {
    this.sel.set(new Set());
  }

  hunkLines(diff: Diff, index: number): number[] {
    const out: number[] = [];
    for (let i = index + 1; i < diff.lines.length && diff.lines[i].kind !== 'hunk'; i++) {
      if (diff.lines[i].kind === 'added' || diff.lines[i].kind === 'removed') out.push(i);
    }
    return out;
  }

  async lineAction(kind: 'stage' | 'unstage' | 'discard', lines: number[]): Promise<void> {
    const t = this.i18n.t;
    const file = this.store.file();
    const labels = { stage: t('Staging'), unstage: t('Unstaging'), discard: t('Discarding') };
    const command = { stage: 'stage_lines', unstage: 'unstage_lines', discard: 'discard_lines' }[kind];
    await this.ui.act(labels[kind], async () => {
      await this.tauri.invoke(command, { path: this.store.repo(), file, lines });
      this.sel.set(new Set());
      // Discarding also puts a copy under Stashes.
      await (kind === 'discard' ? this.workspace().refresh() : this.workspace().refreshChanges());
      if (kind === 'discard') this.ui.note(t('Discarded. A copy is under Stashes.'), 'ok');
    });
  }

  discardLinesDialog(lines: number[]): void {
    const t = this.i18n.t;
    const d = this.dialogs;
    d.open(t('Discard lines'), () => ({
      body: [
        d.p(t(lines.length === 1 ? '1 changed line in {file} goes back to how it is in the index.' : '{n} changed lines in {file} go back to how they are in the index.', { n: lines.length, file: this.store.file() })),
        { k: 'checks', items: [['ok', t('Safety net'), t('Tak puts a copy under Stashes first.')]] },
      ],
      buttons: [
        d.button(t('Discard'), async () => {
          d.close();
          await this.lineAction('discard', lines);
        }, 'danger'),
        d.cancel(),
      ],
    }));
  }
}
