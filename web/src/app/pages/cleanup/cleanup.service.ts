import { Injectable, inject } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Versioned, lazy } from '../../core/lazy';
import { Nav } from '../../core/nav';
import { Render } from '../../core/render';
import { Store } from '../../core/store';
import { Tauri } from '../../core/tauri';
import { Commit } from '../../core/types';
import { Ui } from '../../core/ui';
import { Workspace } from '../../core/workspace';
import { Manage } from '../../dialogs/manage.service';

export type RbAction = 'pick' | 'reword' | 'squash' | 'fixup' | 'drop';

export const RB_ACTIONS: [RbAction, string, string][] = [
  ['pick', 'Keep', 'The commit stays as it is'],
  ['reword', 'Edit message', 'Only the message changes'],
  ['squash', 'Squash', 'Adds the change and the message to the commit below'],
  ['fixup', 'Fixup', 'Adds the change to the commit below; this message is dropped'],
  ['drop', 'Drop', 'The commit and its change disappear'],
];

export interface RbCommit {
  id: string;
  shortId: string;
  subject: string;
  message: string;
  author: string;
  time: number;
  pushed: boolean;
  fixupOf: string | null;
  squash: boolean;
}

export interface RbInfo {
  branch: string;
  base: string;
  tip: string;
  dirty: boolean;
  commits: RbCommit[]; // nieuwste eerst
}

export interface RbRow {
  id: string;
  action: RbAction;
  message: string | null;
}

export interface RbPreview {
  result: { subject: string; message: string; ids: string[] }[];
  conflictAt: string | null;
  conflictFiles: string[];
  sameFiles: boolean;
  changed: boolean;
  rewritesPushed: boolean;
}

interface RbState {
  info: RbInfo | null;
  plan: RbRow[];
  preview: RbPreview | null;
  error: unknown;
  loading: boolean;
  groupMsg: Record<string, string>;
  drag: number | null;
}

export function subjectLine(message: string | null | undefined): string {
  return (message || '').split('\n')[0];
}

/// Commits opschonen (interactieve rebase). Het plan staat nieuwste eerst, zoals de historie.
/// Naar git gaat het van oud naar nieuw. Elke wijziging in het plan speelt Tak (kort daarna)
/// na; pas "Herschrijven" verandert iets.
@Injectable({ providedIn: 'root' })
export class Cleanup extends Versioned<RbState> {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly render = inject(Render);
  private readonly workspace = inject(Workspace);
  private readonly nav = lazy(Nav);
  private readonly manage = lazy(Manage);
  private timer: ReturnType<typeof setTimeout> | undefined;
  private seq = 0;

  constructor() {
    super({ info: null, plan: [], preview: null, error: null, loading: false, groupMsg: {}, drag: null });
  }

  commit = (id: string): RbCommit | undefined => this.state().info?.commits.find((c) => c.id === id);

  /// Zet fixup!- en squash!-commits direct boven hun commit, met de juiste keuze.
  private initialPlan(info: RbInfo): RbRow[] {
    const oldest = [...info.commits].reverse();
    const ids = new Set(oldest.map((c) => c.id));
    const rows: (RbRow & { after?: string })[] = oldest.filter((c) => !(c.fixupOf && ids.has(c.fixupOf))).map((c) => ({ id: c.id, action: 'pick', message: null }));
    for (const c of oldest) {
      if (!(c.fixupOf && ids.has(c.fixupOf))) continue;
      let at = rows.findIndex((r) => r.id === c.fixupOf);
      while (at + 1 < rows.length && rows[at + 1].after === c.fixupOf) at++;
      rows.splice(at + 1, 0, { id: c.id, action: c.squash ? 'squash' : 'fixup', message: null, after: c.fixupOf! });
    }
    return rows.map(({ id, action, message }) => ({ id, action, message })).reverse();
  }

  /// Samenvoegen kan alleen als er een commit onder staat die blijft.
  private normalize(): void {
    let kept = false;
    const plan = this.raw.plan;
    for (let i = plan.length - 1; i >= 0; i--) {
      const r = plan[i];
      if (!kept && (r.action === 'squash' || r.action === 'fixup')) r.action = 'pick';
      if (r.action !== 'drop') kept = true;
    }
  }

  private steps(): RbRow[] {
    const rb = this.raw;
    // Groepen van oud naar nieuw: het bericht van een groep hoort bij de eerste commit.
    const steps = [...rb.plan].reverse().map((r) => ({
      id: r.id, action: r.action,
      message: r.action === 'reword' ? r.message ?? rb.info!.commits.find((c) => c.id === r.id)!.message : null,
    }));
    let head: RbRow | null = null;
    for (const s of steps) {
      if (s.action === 'pick' || s.action === 'reword') head = s;
      else if ((s.action === 'squash' || s.action === 'fixup') && head && rb.groupMsg[head.id] != null) head.message = rb.groupMsg[head.id];
    }
    return steps;
  }

  async open(from?: string): Promise<void> {
    const t = this.i18n.t;
    const snap = this.store.snap();
    if (!snap) return;
    if (!snap.branch) {
      this.ui.note(t('HEAD is detached. Switch to a branch first.'), 'error');
      return;
    }
    let start = from;
    if (!start) {
      try {
        start = await this.tauri.invoke<string>('cleanup_default', { path: this.store.repo() });
      } catch (e) {
        this.ui.note(this.i18n.noticeText(e), 'error');
        return;
      }
      if (!start) {
        this.ui.note(t('There is nothing to clean up: every commit on this branch is already on its upstream or main.'), 'info');
        return;
      }
    }
    let info: RbInfo;
    try {
      info = await this.tauri.invoke<RbInfo>('cleanup_info', { path: this.store.repo(), from: start });
    } catch (e) {
      this.ui.note(this.i18n.noticeText(e), 'error');
      return;
    }
    this.patch({ info, plan: this.initialPlan(info), groupMsg: {}, preview: null, error: null });
    this.nav().showPage('cleanup');
    this.schedule(0);
  }

  cancel(): void {
    this.patch({ info: null });
    this.nav().showPage('history');
  }

  resetPlan(): void {
    this.raw.plan = this.raw.info!.commits.map((c) => ({ id: c.id, action: 'pick' as RbAction, message: null }));
    this.raw.groupMsg = {};
    this.changed();
  }

  changed(): void {
    this.normalize();
    this.raw.preview = null;
    this.touch();
    this.schedule(250);
  }

  schedule(ms: number): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.runPreview(), ms);
  }

  private async runPreview(): Promise<void> {
    const rb = this.raw;
    if (!rb.info) return;
    const seq = ++this.seq;
    this.patch({ loading: true });
    try {
      const preview = await this.tauri.invoke<RbPreview>('cleanup_preview', { path: this.store.repo(), base: rb.info.base, tip: rb.info.tip, steps: this.steps() });
      if (seq !== this.seq) return;
      rb.preview = preview;
      rb.error = null;
    } catch (e) {
      if (seq !== this.seq) return;
      rb.preview = null;
      rb.error = e;
    }
    this.patch({ loading: false });
  }

  setAction(r: RbRow, action: RbAction): void {
    r.action = action;
    if (action === 'reword' && r.message == null) r.message = this.commit(r.id)!.message;
    this.changed();
  }

  setMessage(r: RbRow, message: string): void {
    r.message = message;
    this.raw.preview = null;
    this.touch();
    this.schedule(400);
  }

  setGroupMessage(head: string, message: string): void {
    this.raw.groupMsg[head] = message;
    this.schedule(600);
  }

  move(i: number, d: number): void {
    const plan = this.raw.plan;
    const j = i + d;
    if (j < 0 || j >= plan.length) return;
    const [r] = plan.splice(i, 1);
    plan.splice(j, 0, r);
    this.changed();
    this.render.focus(() => document.getElementById('rb-list')?.children[j]?.querySelector<HTMLElement>('.rb-handle') || null);
  }

  drop(from: number | null, to: number): void {
    this.raw.drag = null;
    if (from === null || from === to) {
      this.touch();
      return;
    }
    const [m] = this.raw.plan.splice(from, 1);
    this.raw.plan.splice(to, 0, m);
    this.changed();
  }

  /// Van oud naar nieuw: welke commit gaat waarin op.
  groups = (): Record<string, string> => {
    const into: Record<string, string> = {};
    let head: string | null = null;
    for (const r of [...this.state().plan].reverse()) {
      if (r.action === 'drop') continue;
      if ((r.action === 'squash' || r.action === 'fixup') && head) into[r.id] = head;
      else head = r.id;
    }
    return into;
  };

  async apply(): Promise<void> {
    const t = this.i18n.t;
    const rb = this.raw;
    const info = rb.info!;
    const before = info.commits.length;
    const after = rb.preview ? rb.preview.result.length : 0;
    let res: { conflicts: string[]; oldTip: string; newTip: string } | null = null;
    await this.ui.act(t('Rewriting'), async () => {
      res = await this.tauri.invoke('cleanup_apply', { path: this.store.repo(), base: info.base, tip: info.tip, steps: this.steps() });
      this.patch({ info: null });
      await this.workspace.refresh();
    });
    if (!res) return;
    const done = res as { conflicts: string[]; oldTip: string; newTip: string };
    if (done.conflicts.length) {
      this.manage().afterOutcome({ conflicts: done.conflicts });
      return;
    }
    this.nav().showPage('history');
    const { oldTip, newTip } = done;
    this.ui.noteAction(t('Commits cleaned up: {n} → {m}.', { n: before, m: after }), t('Undo'), () => this.ui.act(t('Restoring'), async () => {
      await this.tauri.invoke('cleanup_undo', { path: this.store.repo(), oldTip, newTip });
      await this.workspace.refresh();
      this.ui.note(t('Everything is back as it was.'), 'ok');
    }));
  }

  /// Gestagede wijzigingen als fixup voor een oudere commit committen.
  fixupFor(c: Pick<Commit, 'id' | 'shortId'>): Promise<void> {
    const t = this.i18n.t;
    return this.ui.act(t('Committing'), async () => {
      const id = await this.tauri.invoke<string>('commit_fixup', { path: this.store.repo(), id: c.id });
      await this.workspace.refresh();
      this.ui.note(t('Fixup commit {id} made for {target}. Clean up commits to fold it in.', { id, target: c.shortId }), 'ok');
    });
  }
}
