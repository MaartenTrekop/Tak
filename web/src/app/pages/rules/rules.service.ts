import { Injectable, inject } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Prefs } from '../../core/prefs';
import { Store } from '../../core/store';
import { Tauri } from '../../core/tauri';
import { Rule, Step } from '../../core/types';
import { Ui } from '../../core/ui';
import { Workspace } from '../../core/workspace';

export const STEP_TEXT: Record<string, string> = {
  up_to_date: 'Already up to date',
  would_fast_forward: 'Would fast-forward {count} commits',
  fast_forwarded: 'Fast-forwarded {count} commits',
  diverged: 'Stopped: diverged from the upstream',
  no_upstream: 'Skipped: no upstream',
  upstream_gone: 'Skipped: the upstream is gone',
  would_merge: 'Would merge {count} commits from the base',
  merged: 'Merged {count} commits from the base',
  conflict: 'Stopped: conflict in {n} files',
  dirty_worktree: 'Stopped: the working tree has changes',
  in_worktree: 'Stopped: the branch is open in another folder',
  would_delete: 'Would delete',
  would_delete_squashed: 'Would delete: squash-merged into the base',
  deleted: 'Deleted',
  deleted_squashed: 'Deleted: was squash-merged into the base',
  not_merged: 'Kept: not merged into the base',
  is_current: 'Kept: this is the current branch',
  base_missing: 'Stopped: the base branch does not exist',
};

export type Tone = 'blocked' | 'ok' | 'idle';

export interface RuleForm {
  name: string;
  action: Rule['action'];
  pattern: string;
  base: string;
  trigger: Rule['trigger'];
}

/// The rules of a repository: save, check, run and what they did.
@Injectable({ providedIn: 'root' })
export class RulesService {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly prefs = inject(Prefs);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly workspace = inject(Workspace);

  stepText = (step: Step): string => this.i18n.t(STEP_TEXT[step.code] || step.code, { count: step.count, n: step.files.length });
  stepClass = (step: Step): Tone => (step.blocked ? 'blocked' : step.changed || step.code.startsWith('would_') ? 'ok' : 'idle');

  ruleSentence = (rule: Pick<Rule, 'trigger' | 'action' | 'pattern' | 'base'>): string => {
    const t = this.i18n.t;
    const when = t(rule.trigger === 'after-fetch' ? 'After every fetch' : 'When I run it');
    const vars = { pattern: rule.pattern || '…', base: rule.base || '…' };
    const then = rule.action === 'fast-forward' ? t('pull {pattern} from the upstream', vars)
      : rule.action === 'merge-base' ? t('merge {base} into {pattern}', vars)
        : t('delete {pattern} when merged into {base} and the upstream is gone', vars);
    return `${when}: ${then}.`;
  };

  ruleStatus = (rule: Rule): { cls: Tone; text: string } => {
    const t = this.i18n.t;
    const result = this.store.results()[rule.id];
    if (!rule.enabled) return { cls: 'idle', text: t('Paused') };
    if (!result) return { cls: 'idle', text: t('Not run yet') };
    const count = (test: (x: Step) => boolean) => this.i18n.plural(result.steps.filter(test).length, 'branch', 'branches');
    if (result.steps.some((x) => x.blocked)) return { cls: 'blocked', text: t('Stopped for {n}', { n: count((x) => x.blocked) }) };
    if (result.applied) {
      return result.steps.some((x) => x.changed) ? { cls: 'ok', text: t('Updated {n}', { n: count((x) => x.changed) }) } : { cls: 'idle', text: t('Nothing to do') };
    }
    const would = (x: Step) => x.code.startsWith('would_');
    return result.steps.some(would) ? { cls: 'ok', text: t('Check: would update {n}', { n: count(would) }) } : { cls: 'idle', text: t('Check: nothing to do') };
  };

  stopped = (): number => {
    const results = this.store.results();
    return this.store.rules().filter((r) => r.enabled && results[r.id] && results[r.id].steps.some((x) => x.blocked)).length;
  };

  private setResult(id: string, steps: Step[], applied: boolean): void {
    this.store.results.set({ ...this.store.results(), [id]: { steps, applied, at: Math.floor(Date.now() / 1000) } });
    this.prefs.set(`tak.results.${this.store.repo()}`, this.store.results());
  }

  async load(): Promise<void> {
    const repo = this.store.repo();
    if (!repo) return;
    try {
      this.store.rules.set((await this.tauri.invoke<Rule[]>('rules_list', { path: repo })) || []);
    } catch (e) {
      this.store.rules.set([]);
      this.ui.note(this.i18n.noticeText(e), 'error');
    }
  }

  run(id: string, apply: boolean): Promise<void> {
    return this.ui.act(this.i18n.t(apply ? 'Running rule' : 'Checking rule'), async () => {
      const steps = await this.tauri.invoke<Step[]>('rule_run', { path: this.store.repo(), id, apply });
      this.setResult(id, steps, apply);
      this.store.ruleSel.set(id);
      if (apply) await this.workspace.refresh();
    });
  }

  /// After a fetch, runs the rules that are waiting for it.
  async runFetchRules(): Promise<{ count: number; changed: number; blocked: number }> {
    if (!this.store.feat('rules')) return { count: 0, changed: 0, blocked: 0 };
    const due = this.store.rules().filter((r) => r.enabled && r.trigger === 'after-fetch');
    const total = { count: due.length, changed: 0, blocked: 0 };
    for (const rule of due) {
      const steps = await this.tauri.invoke<Step[]>('rule_run', { path: this.store.repo(), id: rule.id, apply: true });
      this.setResult(rule.id, steps, true);
      total.changed += steps.filter((x) => x.changed).length;
      total.blocked += steps.filter((x) => x.blocked).length;
    }
    return total;
  }

  /// Can this deleted branch come back? Not if there is a branch with that name again.
  canBringBack = (step: Step): boolean => !!step.tip && !(this.store.snap()?.branches || []).some((b) => !b.remote && b.name === step.branch);

  /// Puts a branch the rule deleted back where it was.
  bringBack(step: Step): Promise<void> {
    const t = this.i18n.t;
    return this.ui.act(t('Restoring'), async () => {
      await this.tauri.invoke('branch_create', { path: this.store.repo(), name: step.branch, start: step.tip, checkout: false, publish: false });
      await this.workspace.refresh();
      this.ui.note(t('Branch {name} is back.', { name: step.branch }), 'ok');
    });
  }

  setEnabled(rule: Rule, enabled: boolean): Promise<void> {
    return this.ui.act(this.i18n.t(enabled ? 'Resume' : 'Pause'), async () => {
      await this.tauri.invoke('rule_save', { path: this.store.repo(), rule: { ...rule, enabled } });
      await this.load();
    });
  }

  remove(rule: Rule): Promise<void> {
    return this.ui.act(this.i18n.t('Remove rule {name}', rule as unknown as Record<string, unknown>), async () => {
      await this.tauri.invoke('rule_remove', { path: this.store.repo(), id: rule.id });
      const results = { ...this.store.results() };
      delete results[rule.id];
      this.store.results.set(results);
      this.prefs.set(`tak.results.${this.store.repo()}`, results);
      if (this.store.ruleSel() === rule.id) this.store.ruleSel.set(null);
      await this.load();
    });
  }

  /// The rule from the form. The short name follows from the name; an existing one gets a sequence number.
  fromForm(form: RuleForm): Rule {
    const name = form.name.trim();
    const slug = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 36);
    let id = slug;
    for (let n = 2; id && this.store.rules().some((r) => r.id === id); n += 1) id = `${slug}-${n}`;
    return {
      id, name, action: form.action, pattern: form.pattern.trim(),
      base: form.action === 'fast-forward' ? null : form.base.trim() || null,
      trigger: form.trigger, enabled: true,
    };
  }

  /// Saves a new rule. Returns an error message, or null if it succeeded.
  async save(rule: Rule): Promise<string | null> {
    try {
      await this.tauri.invoke('rule_save', { path: this.store.repo(), rule });
      this.store.ruleForm.set(false);
      await this.load();
      this.store.ruleSel.set(rule.id);
      this.ui.note(this.i18n.t('Rule {name} was saved.', rule as unknown as Record<string, unknown>), 'ok');
      return null;
    } catch (e) {
      return this.i18n.noticeText(e);
    }
  }
}
