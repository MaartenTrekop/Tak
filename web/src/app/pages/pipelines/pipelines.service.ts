import { Injectable, inject } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Versioned, lazy } from '../../core/lazy';
import { Nav } from '../../core/nav';
import { Store } from '../../core/store';
import { Tauri } from '../../core/tauri';
import { Ui } from '../../core/ui';

const PL_ACTIVE_MS = 30000;
const PL_IDLE_MS = 120000;
const PL_LIMITED_MS = 600000;

export const RUN_DONE_BAD = ['failure', 'timed_out', 'startup_failure', 'action_required'];

export interface PlInfo {
  repo: string | null;
  accountId: string | null;
  hasToken: boolean;
}

export interface Run {
  id: number;
  number: number;
  title: string;
  workflow: string;
  workflowId: number;
  branch: string;
  event: string;
  actor: string;
  status: string;
  conclusion: string | null;
  createdAt: string;
  startedAt: string;
  url: string;
  sha: string;
}

export interface Job {
  id: number;
  name: string;
  status: string;
  conclusion: string | null;
  startedAt: string | null;
  completedAt: string | null;
  steps: { name: string; status: string; conclusion: string | null }[];
}

export interface Log {
  lines?: { kind: string; text: string }[];
  truncated?: boolean;
  error?: unknown;
}

export interface WorkflowInput {
  name: string;
  kind: 'boolean' | 'choice' | 'number' | 'string' | string;
  required: boolean;
  description: string | null;
  default: string | null;
  options: string[];
}

export interface StartForm {
  rev: number;
  workflows: { id: number; name: string; path: string }[] | null;
  workflow: { id: number; name: string; path: string } | null;
  branch: string;
  branches: string[];
  inputs: WorkflowInput[] | null | undefined;
  values: Record<string, string>;
  loading: boolean;
  error?: unknown;
}

interface PlState {
  info: PlInfo | null;
  runs: Run[];
  scope: 'branch' | 'all';
  runId: number | null;
  jobs: Job[];
  jobsFor: number | null;
  jobsDone: boolean;
  jobId: number | null;
  logs: Record<number, Log>; // job-id -> log van een afgeronde job
  error: any;
  loading: boolean;
  loaded: number; // tijdstip van de laatste geslaagde lading
  limited: boolean; // GitHub meldde dat het tegoed op is
  form: StartForm | null;
  confirmRemove: boolean;
  failed: number; // mislukte runs op de huidige branch, voor het menu
  nextDelay: number;
}

export function runTone(item: { status: string; conclusion: string | null }): string {
  if (item.status !== 'completed') return item.status === 'in_progress' ? 'running' : 'waiting';
  if (item.conclusion === 'success') return 'ok';
  if (RUN_DONE_BAD.includes(item.conclusion || '')) return 'bad';
  return 'muted';
}

export function duration(from: string | null, to?: string | null): string {
  const a = Date.parse(from || '');
  const b = to ? Date.parse(to) : Date.now();
  if (!a || !b || b < a) return '';
  const s = Math.round((b - a) / 1000);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = String(s % 60).padStart(2, '0');
  return h ? `${h}:${String(m).padStart(2, '0')}:${sec}` : `${m}:${sec}`;
}

/// GitHub Actions van de open repository. Het token staat aan de Rust-kant in de
/// geheimenopslag van het systeem; het scherm weet alleen óf er een token is.
/// Verversen gaat rustig: alleen als de pagina open is en het venster de focus heeft,
/// elke 30 seconden zolang er iets loopt en anders elke 2 minuten.
@Injectable({ providedIn: 'root' })
export class Pipelines extends Versioned<PlState> {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly nav = lazy(Nav);
  private timer: ReturnType<typeof setTimeout> | null = null;

  constructor() {
    super({
      info: null, runs: [], scope: 'branch', runId: null, jobs: [], jobsFor: null, jobsDone: false, jobId: null, logs: {},
      error: null, loading: false, loaded: 0, limited: false, form: null, confirmRemove: false, failed: 0, nextDelay: 0,
    });
    window.addEventListener('tak:pl-tick', () => { if (this.visible()) this.load(true); });
    // Zonder focus ververst de pagina niet; terug in het venster haalt hij bij als het nodig is.
    window.addEventListener('blur', () => { this.store.focused = false; this.stopTimer(); });
    window.addEventListener('focus', () => {
      this.store.focused = true;
      if (!this.visible()) return;
      if (Date.now() - this.raw.loaded > PL_ACTIVE_MS) this.load(true);
      else this.schedule();
    });
  }

  runStateText = (run: Run): string => {
    const t = this.i18n.t;
    const tone = runTone(run);
    if (tone === 'running') return t('Running · {time}', { time: duration(run.startedAt) });
    if (tone === 'waiting') return run.status === 'queued' ? t('Queued') : t('Waiting');
    return ({
      success: t('Succeeded'), failure: t('Failed'), timed_out: t('Timed out'), cancelled: t('Cancelled'),
      skipped: t('Skipped'), startup_failure: t('Could not start'), action_required: t('Needs approval'),
    } as Record<string, string>)[run.conclusion || ''] || run.conclusion || '';
  };

  eventText = (event: string): string => {
    const t = this.i18n.t;
    return ({
      push: t('push'), pull_request: t('pull request'), workflow_dispatch: t('started by hand'),
      schedule: t('scheduled'), release: t('release'),
    } as Record<string, string>)[event] || event;
  };

  // Alleen verversen als de pagina open is en het venster de focus heeft.
  private visible(): boolean {
    return this.store.page() === 'pipelines' && !document.hidden && this.store.focused;
  }

  stopTimer(resetFailed = false): void {
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
    if (resetFailed) this.patch({ failed: 0 });
  }

  private schedule(): void {
    this.stopTimer();
    const pl = this.raw;
    if (!this.visible() || !pl.info || !pl.info.hasToken) return;
    const busy = pl.runs.some((r) => r.status !== 'completed');
    this.patch({ nextDelay: pl.limited ? PL_LIMITED_MS : busy ? PL_ACTIVE_MS : PL_IDLE_MS });
    this.timer = setTimeout(() => window.dispatchEvent(new window.Event('tak:pl-tick')), pl.nextDelay);
  }

  /// Telt de workflows waarvan de laatste run op de huidige branch mislukt is.
  private countFailed(runs: Run[]): number {
    const branch = this.store.snap()?.branch;
    const latest = new Map<number, Run>();
    for (const run of runs) {
      if (run.branch !== branch || latest.has(run.workflowId)) continue;
      latest.set(run.workflowId, run);
    }
    return [...latest.values()].filter((r) => runTone(r) === 'bad').length;
  }

  async loadInfo(): Promise<void> {
    const repo = this.store.repo();
    if (!repo) return;
    try {
      this.raw.info = await this.tauri.invoke<PlInfo>('pipelines_info', { path: repo });
    } catch (e) {
      this.raw.info = null;
      this.raw.error = e;
    }
    this.touch();
  }

  /// Haalt de runs (en van de gekozen run de jobs) op. `quiet`: geen laadtekst.
  async load(quiet = false): Promise<void> {
    const pl = this.raw;
    const repo = this.store.repo();
    if (!repo || !pl.info || !pl.info.repo || !pl.info.hasToken || pl.loading) return;
    pl.loading = true;
    if (!quiet) this.touch();
    try {
      const branch = pl.scope === 'branch' ? this.store.snap()?.branch || null : null;
      const runs = await this.tauri.invoke<Run[]>('pipelines_runs', { path: repo, branch });
      pl.runs = runs;
      pl.error = null;
      pl.limited = false;
      pl.loaded = Date.now();
      if (pl.scope === 'branch' || !branch) pl.failed = this.countFailed(runs);
      if (!runs.some((r) => r.id === pl.runId)) {
        const pick = runs.find((r) => runTone(r) === 'bad') || runs[0];
        pl.runId = pick ? pick.id : null;
        pl.jobId = null;
      }
      await this.loadJobs();
    } catch (e: any) {
      pl.error = e;
      if (e && e.code === 'gh_rate_limited') pl.limited = true;
    } finally {
      pl.loading = false;
      this.touch();
      this.schedule();
    }
  }

  private async loadJobs(): Promise<void> {
    const pl = this.raw;
    if (!pl.runId) {
      pl.jobs = [];
      return;
    }
    const run = pl.runs.find((r) => r.id === pl.runId);
    // Een afgeronde run verandert niet meer; zijn jobs hoeven niet opnieuw.
    if (pl.jobs.length && pl.jobsFor === pl.runId && run && run.status === 'completed' && pl.jobsDone) return;
    const runId = pl.runId;
    const jobs = await this.tauri.invoke<Job[]>('pipelines_jobs', { path: this.store.repo(), run: runId });
    pl.jobs = jobs;
    pl.jobsFor = runId;
    pl.jobsDone = !!run && run.status === 'completed';
    if (!jobs.some((j) => j.id === pl.jobId)) {
      const pick = jobs.find((j) => RUN_DONE_BAD.includes(j.conclusion || '')) || jobs.find((j) => j.status === 'in_progress') || jobs[0];
      pl.jobId = pick ? pick.id : null;
    }
    await this.loadLog();
  }

  private async loadLog(): Promise<void> {
    const pl = this.raw;
    const job = pl.jobs.find((j) => j.id === pl.jobId);
    if (!job || job.status !== 'completed' || pl.logs[job.id]) return;
    try {
      pl.logs[job.id] = await this.tauri.invoke<Log>('pipelines_log', { path: this.store.repo(), job: job.id });
    } catch (e) {
      pl.logs[job.id] = { error: e };
    }
  }

  async pickRun(id: number): Promise<void> {
    this.patch({ runId: id, jobId: null, jobs: [] });
    try {
      await this.loadJobs();
    } catch (e) {
      this.raw.error = e;
    }
    this.touch();
  }

  async pickJob(id: number): Promise<void> {
    this.patch({ jobId: id });
    await this.loadLog();
    this.touch();
  }

  setScope(scope: 'branch' | 'all'): void {
    this.patch({ scope, runId: null });
    this.load();
  }

  private plAct(label: string, fn: () => Promise<unknown>, done: string): Promise<void> {
    return this.ui.act(label, async () => {
      await fn();
      this.ui.note(done, 'ok');
      // GitHub verwerkt het even; daarna verschijnt het in de lijst.
      setTimeout(() => this.load(true), 4000);
    });
  }

  rerun(run: Run, failedOnly: boolean): Promise<void> {
    const t = this.i18n.t;
    return this.plAct(t('Starting again'), () => this.tauri.invoke('pipelines_rerun', { path: this.store.repo(), run: run.id, failedOnly }),
      failedOnly ? t('The failed jobs of #{n} run again.', { n: run.number }) : t('#{n} runs again.', { n: run.number }));
  }

  cancel(run: Run): Promise<void> {
    return this.plAct(this.i18n.t('Cancelling'), () => this.tauri.invoke('pipelines_cancel', { path: this.store.repo(), run: run.id }),
      this.i18n.t('#{n} is being cancelled.', { n: run.number }));
  }

  openGithub(url: string): void {
    this.tauri.invoke('open_github', { url }).catch((e) => this.ui.note(this.i18n.noticeText(e), 'error'));
  }

  async saveToken(token: string): Promise<void> {
    const t = this.i18n.t;
    const pl = this.raw;
    if (!token.trim() || !pl.info || !pl.info.accountId) return;
    const account = pl.info.accountId;
    await this.ui.act(t('Checking the token'), async () => {
      const login = await this.tauri.invoke<string>('pipelines_token_save', { account, token });
      this.ui.note(t('Token saved for {account}. GitHub knows it as {login}.', { account, login }), 'ok');
      await this.loadInfo();
    });
    this.touch();
    this.load();
  }

  async removeToken(): Promise<void> {
    const pl = this.raw;
    if (!pl.confirmRemove) {
      this.patch({ confirmRemove: true });
      return;
    }
    pl.confirmRemove = false;
    const account = pl.info!.accountId;
    await this.ui.act(this.i18n.t('Removing the token'), () => this.tauri.invoke('pipelines_token_remove', { account }));
    await this.loadInfo();
    this.patch({ runs: [], jobs: [], failed: 0 });
    this.ui.note(this.i18n.t('The token of {account} was removed from this computer.', { account }), 'ok');
  }

  // --- Workflow starten

  /// Branches die op GitHub bestaan: de remote branches zonder de naam van de remote.
  private remoteBranchNames(): string[] {
    const names = (this.store.snap()?.branches || [])
      .filter((b) => b.remote && !b.name.endsWith('/HEAD'))
      .map((b) => b.name.slice(b.name.indexOf('/') + 1));
    return [...new Set(names)].sort((a, b) => a.localeCompare(b));
  }

  async toggleForm(): Promise<void> {
    const pl = this.raw;
    if (pl.form) {
      this.patch({ form: null });
      return;
    }
    const branches = this.remoteBranchNames();
    const current = this.store.snap()?.branch || null;
    const form: StartForm = {
      rev: 0, workflows: null, workflow: null, branch: current && branches.includes(current) ? current : branches[0] || current || '',
      branches, inputs: undefined, values: {}, loading: true,
    };
    this.patch({ form });
    try {
      form.workflows = await this.tauri.invoke('pipelines_workflows', { path: this.store.repo() });
      form.workflow = form.workflows![0] || null;
      await this.loadInputs();
    } catch (e) {
      form.error = e;
    }
    form.loading = false;
    this.touch();
  }

  async loadInputs(): Promise<void> {
    const form = this.raw.form;
    if (!form || !form.workflow || !form.branch) return;
    form.inputs = undefined;
    form.error = null;
    form.rev += 1;
    this.touch();
    try {
      form.inputs = await this.tauri.invoke<WorkflowInput[] | null>('pipelines_inputs', { path: this.store.repo(), workflow: form.workflow.path, branch: form.branch });
      form.values = {};
      for (const input of form.inputs || []) {
        form.values[input.name] = input.default != null ? input.default : input.kind === 'boolean' ? 'false' : input.kind === 'choice' && input.options.length ? input.options[0] : '';
      }
    } catch (e) {
      form.error = e;
    }
    form.rev += 1;
    this.touch();
  }

  missing = (): string[] => {
    const form = this.state().form;
    if (!form || !form.inputs) return [];
    return form.inputs.filter((i) => i.required && i.kind !== 'boolean' && !String(form.values[i.name] || '').trim()).map((i) => i.name);
  };

  async dispatch(): Promise<void> {
    const pl = this.raw;
    const form = pl.form;
    if (!form || !form.workflow || !form.inputs || this.missing().length) return;
    const t = this.i18n.t;
    const name = form.workflow.name;
    const branch = form.branch;
    await this.ui.act(t('Starting {workflow}', { workflow: name }), async () => {
      await this.tauri.invoke('pipelines_dispatch', { path: this.store.repo(), workflow: form.workflow!.id, branch, inputs: { ...form.values } });
      pl.form = null;
      if (pl.scope === 'branch' && branch !== this.store.snap()?.branch) pl.scope = 'all';
      this.ui.note(t('{workflow} started on {branch}. It appears in the list in a few seconds.', { workflow: name, branch }), 'ok');
      setTimeout(() => this.load(true), 4000);
    });
    this.touch();
  }

  async show(): Promise<void> {
    if (!this.store.feat('pipelines')) {
      this.nav().showPage('history');
      return;
    }
    this.nav().showPage('pipelines');
    await this.loadInfo();
    if (Date.now() - this.raw.loaded > PL_ACTIVE_MS) await this.load();
    else this.schedule();
  }

  /// Een stille controle voor het getal in het menu: bij openen en na ophalen.
  async checkQuietly(): Promise<void> {
    if (!this.store.feat('pipelines')) return;
    await this.loadInfo();
    const info = this.raw.info;
    if (!info || !info.hasToken || !info.repo) {
      this.patch({ failed: 0 });
      return;
    }
    const scope = this.raw.scope;
    this.raw.scope = 'branch';
    await this.load(true);
    this.raw.scope = scope;
  }

  reset(): void {
    this.stopTimer();
    this.patch({ info: null, runs: [], runId: null, jobs: [], jobsFor: null, jobId: null, logs: {}, error: null, loaded: 0, form: null, confirmRemove: false, failed: 0, limited: false });
  }
}
