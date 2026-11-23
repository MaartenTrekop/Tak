import { Component, ElementRef, computed, inject, viewChild } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Store } from '../../core/store';
import { Ui } from '../../core/ui';
import { when } from '../../shared/format';
import { Icon } from '../../shared/icon';
import { PLATFORM } from '../../shared/shortcuts';
import { Job, Pipelines, RUN_DONE_BAD, Run, WorkflowInput, duration, runTone } from './pipelines.service';

@Component({
  selector: 'div[takPipelinesPage]',
  imports: [Icon],
  template: `
    @let pl = svc.state();
    <section class="panel col" id="pl-setup" [hidden]="!setup()">
      @if (!pl.info) {
        <p class="muted">{{ pl.error ? i18n.noticeText(pl.error) : t('Loading…') }}</p>
      } @else if (!pl.info.repo) {
        <h2>{{ t('Pipelines') }}</h2>
        <p class="muted">{{ t('Pipelines work for repositories on GitHub. The remote of this repository is somewhere else.') }}</p>
      } @else if (!pl.info.accountId) {
        <h2>{{ t('Pipelines') }}</h2>
        <p class="muted">{{ t('Link an account to this repository first. The token belongs to that account.') }}</p>
        <button type="button" class="btn primary start" (click)="ui.openMenu('acc')">{{ t('Choose account') }}</button>
      } @else if (!pl.info.hasToken) {
        <h2>{{ t('Connect {repo}', { repo: pl.info.repo }) }}</h2>
        <p class="muted">{{ t('To watch and start workflows, Tak needs a GitHub token for account {account}. Tak keeps it in {store} and never shows it again.', { account: pl.info.accountId, store: secretStore() }) }}</p>
        <ol class="steps-text small">
          <li>{{ t('Create a fine-grained token with access to {repo}.', { repo: pl.info.repo }) }} <button type="button" class="link" (click)="svc.openGithub('https://github.com/settings/personal-access-tokens/new')">{{ t('Open GitHub') }}</button></li>
          <li>{{ t('Give it these repository permissions: Actions: read and write. Contents: read.') }}</li>
          <li>{{ t('Paste it below. A classic token works too; it needs the repo scope.') }}</li>
        </ol>
        <form id="pl-token-form" class="row" (submit)="saveToken($event)">
          <label for="pl-token" class="sr">{{ t('GitHub token') }}</label>
          <input #token id="pl-token" type="password" class="mono grow" autocomplete="off" spellcheck="false" placeholder="github_pat_…">
          <button type="submit" class="btn primary" [disabled]="store.busyNow()">{{ t('Save token') }}</button>
        </form>
      }
    </section>

    <section class="panel col" id="pl-runs" [attr.aria-label]="t('Pipelines')" [hidden]="setup()" [attr.data-refresh-ms]="pl.nextDelay || null">
      @if (pl.info; as info) {
        <div class="panel-head">
          <div class="col tight grow">
            <h2 id="pl-title">{{ info.repo }}</h2>
            <span id="pl-meta" class="small muted">{{ meta() }}</span>
          </div>
          <div class="segs" role="group" [attr.aria-label]="t('Which runs')">
            <button type="button" id="pl-scope-branch" class="seg" [class.on]="pl.scope === 'branch'" [attr.aria-pressed]="pl.scope === 'branch'" (click)="svc.setScope('branch')">{{ store.snap()?.branch ? t('This branch') : t('Current branch') }}</button>
            <button type="button" id="pl-scope-all" class="seg" [class.on]="pl.scope === 'all'" [attr.aria-pressed]="pl.scope === 'all'" (click)="svc.setScope('all')">{{ t('All branches') }}</button>
          </div>
          <button type="button" id="pl-refresh" class="btn icon" [attr.aria-label]="t('Refresh')" [title]="t('Refresh')" [disabled]="pl.loading" (click)="svc.load()">
            <svg [takIcon]="['M20 12a8 8 0 1 1-2.34-5.66', 'M20 4v5h-5']"></svg>
          </button>
          <button type="button" id="pl-start" class="btn primary" [attr.aria-expanded]="!!pl.form" aria-controls="pl-form" [disabled]="store.busyNow()" (click)="svc.toggleForm()">{{ t('Start workflow') }}</button>
        </div>
        <form id="pl-form" class="form in" [hidden]="!pl.form" (submit)="dispatch($event)">
          @if (pl.form; as form) {
            @if (form.loading && !form.workflows) {
              <span class="small muted">{{ t('Loading workflows…') }}</span>
            } @else if (form.error && !form.workflows) {
              <span class="small warn-text">{{ i18n.noticeText(form.error) }}</span>
            } @else if (!form.workflows?.length) {
              <span class="small muted">{{ t('This repository has no active workflows.') }}</span>
            } @else {
              <div class="fields">
                <div class="field"><label for="pl-wf" class="small strong">{{ t('Workflow') }}</label>
                  <select id="pl-wf" (change)="pickWorkflow($event)">
                    @for (w of form.workflows; track w.id) {<option [value]="'' + w.id" [selected]="form.workflow?.id === w.id">{{ w.name }}</option>}
                  </select></div>
                <div class="field"><label for="pl-branch" class="small strong">{{ t('Branch') }}</label>
                  <select id="pl-branch" class="mono" (change)="pickBranch($event)">
                    @for (b of form.branches.length ? form.branches : [form.branch]; track b) {<option [value]="b" [selected]="b === form.branch">{{ b }}</option>}
                  </select></div>
              </div>
              @if (form.error) {
                <span class="small warn-text">{{ i18n.noticeText(form.error) }}</span>
              } @else if (form.inputs === undefined) {
                <span class="small muted">{{ t('Reading the workflow…') }}</span>
              } @else if (form.inputs === null) {
                <span class="small muted">{{ t('This workflow cannot be started by hand. Add workflow_dispatch to its triggers on this branch.') }}</span>
              } @else if (!form.inputs.length) {
                <span class="small muted">{{ t('This workflow has no input fields.') }}</span>
              } @else {
                <div class="fields">
                  @for (input of form.inputs; track input.name) {
                    <div class="field">
                      @if (input.kind === 'boolean') {
                        <label class="check"><input type="checkbox" [id]="'pl-in-' + input.name" [checked]="form.values[input.name] === 'true'" (change)="setValue(input, $event, true)"><span class="strong">{{ input.name }}</span></label>
                      } @else {
                        <label [for]="'pl-in-' + input.name" class="small strong">{{ input.name + (input.required ? ' *' : '') }}</label>
                        @if (input.kind === 'choice') {
                          <select [id]="'pl-in-' + input.name" (change)="setValue(input, $event)">
                            @for (o of input.options; track o) {<option [value]="o" [selected]="o === form.values[input.name]">{{ o }}</option>}
                          </select>
                        } @else {
                          <input [id]="'pl-in-' + input.name" [type]="input.kind === 'number' ? 'number' : 'text'" [value]="form.values[input.name] || ''" autocomplete="off" (input)="setValue(input, $event)">
                        }
                      }
                      @if (input.description) {<span class="small muted">{{ input.description }}</span>}
                    </div>
                  }
                </div>
              }
              <div class="row">
                <button type="submit" id="pl-start-submit" class="btn primary" [disabled]="store.busyNow() || !form.inputs || svc.missing().length > 0">{{ t('Start') }}</button>
                <button type="button" class="btn" (click)="svc.toggleForm()">{{ t('Cancel') }}</button>
                <span id="pl-start-hint" class="small muted">{{ svc.missing().length ? t('Fill in: {fields}', { fields: svc.missing().join(', ') }) : '' }}</span>
              </div>
            }
          }
        </form>
        <div id="pl-error">
          @if (pl.error; as e) {
            <div class="pl-error" role="alert">
              <svg takIcon="warn"></svg>
              <span class="grow">{{ i18n.noticeText(e) }}</span>
              @if (e.code === 'gh_unauthorized') {<button type="button" class="btn" (click)="replaceToken()">{{ t('Replace token') }}</button>}
              <button type="button" class="btn" (click)="svc.load()">{{ t('Try again') }}</button>
            </div>
          }
        </div>
        <div class="commit-wrap"><ol id="pl-list" class="pl-list">
          @if (pl.loading && !pl.runs.length) {
            <li class="empty">{{ t('Loading runs…') }}</li>
          } @else if (!pl.runs.length && !pl.error) {
            <li class="empty">{{ pl.scope === 'branch' ? t('No runs on this branch yet.') : t('No runs yet.') }}</li>
          } @else {
            @for (run of pl.runs; track run.id) {
              <li>
                <button type="button" class="pl-run" [class.selected]="run.id === pl.runId" [attr.aria-pressed]="run.id === pl.runId" (click)="svc.pickRun(run.id)">
                  <span [attr.class]="'pl-dot ' + (tone(run))" aria-hidden="true"></span>
                  <span class="col grow" style="gap:0">
                    <span class="pl-title">{{ run.title || run.workflow }}</span>
                    <span class="small muted">{{ runMeta(run) }}</span>
                  </span>
                  <span class="mono small muted pl-branch" [title]="run.branch">{{ run.branch }}</span>
                  <span [attr.class]="'small pl-state ' + (tone(run))">{{ svc.runStateText(run) }}</span>
                  <span class="small muted pl-when">{{ whenIso(run.createdAt) }}</span>
                </button>
              </li>
            }
          }
        </ol></div>
        <div class="row pl-foot"><button type="button" id="pl-remove" class="link small" [class.danger]="pl.confirmRemove" (click)="svc.removeToken()">{{ pl.confirmRemove ? t('Remove the token? Click again') : t('Remove token') }}</button></div>
      }
    </section>

    <section class="panel col" id="pl-run" [attr.aria-label]="t('Run')" [hidden]="setup() || !run()">
      @if (run(); as run) {
        <div class="panel-head">
          <div class="col tight grow">
            <span [attr.class]="'menu-title pl-state ' + (tone(run))">{{ svc.runStateText(run) }}</span>
            <h3>{{ run.title || run.workflow }}</h3>
            <span class="small muted">{{ runLine(run) }}</span>
          </div>
          @if (run.status !== 'completed') {
            <button type="button" class="btn" [disabled]="store.busyNow()" (click)="svc.cancel(run)">{{ t('Cancel run') }}</button>
          } @else {
            @if (bad(run)) {<button type="button" class="btn" [disabled]="store.busyNow()" (click)="svc.rerun(run, true)">{{ t('Re-run failed jobs') }}</button>}
            <button type="button" class="btn" [disabled]="store.busyNow()" (click)="svc.rerun(run, false)">{{ t('Re-run all jobs') }}</button>
          }
          <button type="button" class="btn" (click)="svc.openGithub(run.url)">{{ t('Open on GitHub') }}</button>
        </div>
        <div class="pl-body">
          <ol class="pl-jobs" [attr.aria-label]="t('Jobs')">
            @for (j of pl.jobs; track j.id) {
              <li>
                <button type="button" class="pl-job" [class.selected]="j.id === pl.jobId" [attr.aria-pressed]="j.id === pl.jobId" (click)="svc.pickJob(j.id)">
                  <span [attr.class]="'pl-dot ' + (tone(j))" aria-hidden="true"></span>
                  <span class="grow">{{ j.name }}</span>
                  <span class="small muted">{{ j.startedAt ? duration(j.startedAt, j.completedAt) : '' }}</span>
                </button>
              </li>
            }
          </ol>
          <div class="pl-detail">
            @if (job(); as job) {
              <div class="col">
                <div class="preview-head">
                  <h4>{{ job.name }}</h4>
                  <span class="small muted">{{ job.startedAt ? duration(job.startedAt, job.completedAt) : '' }}</span>
                </div>
                @if (job.status !== 'completed') {
                  <p class="small muted">{{ t('The log appears here when the job has finished. Until then, these are its steps.') }}</p>
                  <ol class="pl-steps">@for (s of job.steps; track $index) {<li><span [attr.class]="'pl-dot ' + (tone(s))" aria-hidden="true"></span><span>{{ s.name }}</span></li>}</ol>
                } @else {
                  @let log = pl.logs[job.id];
                  @if (!log) {
                    <div class="empty">{{ t('Loading the log…') }}</div>
                  } @else if (log.error) {
                    <div class="empty">{{ i18n.noticeText(log.error) }}</div>
                  } @else {
                    <div class="pl-log mono" tabindex="0" [attr.aria-label]="t('Log of {job}', { job: job.name })" [attr.data-job]="'' + job.id">
                      @if (log.truncated) {<div class="muted">{{ t('Only the last lines are shown.') }}</div>}
                      @for (l of log.lines; track $index) {<div [attr.class]="'ll ' + (l.kind)">{{ l.text || ' ' }}</div>}
                    </div>
                  }
                }
              </div>
            } @else {
              <div class="empty">{{ t('This run has no jobs yet.') }}</div>
            }
          </div>
        </div>
      }
    </section>
  `,
})
export class PipelinesPage {
  protected readonly svc = inject(Pipelines);
  protected readonly store = inject(Store);
  protected readonly i18n = inject(I18n);
  protected readonly ui = inject(Ui);
  protected readonly t = this.i18n.t;
  protected readonly duration = duration;
  protected readonly tone = runTone;

  private readonly token = viewChild<ElementRef<HTMLInputElement>>('token');

  /// Is er eerst iets in te stellen (geen GitHub, geen account, geen token)?
  protected readonly setup = computed(() => {
    const info = this.svc.state().info;
    return !info || !info.repo || !info.accountId || !info.hasToken;
  });
  protected readonly run = computed(() => {
    const pl = this.svc.state();
    return pl.runs.find((r) => r.id === pl.runId) || null;
  });
  protected readonly job = computed<Job | null>(() => {
    const pl = this.svc.state();
    return pl.jobs.find((j) => j.id === pl.jobId) || null;
  });

  protected secretStore(): string {
    const t = this.t;
    return ({ windows: t('Windows Credential Manager'), mac: t('the macOS Keychain'), linux: t('the Secret Service of your desktop') } as Record<string, string>)[PLATFORM];
  }

  protected meta(): string {
    const pl = this.svc.state();
    const updated = pl.loaded
      ? this.t('updated {time}', { time: new Date(pl.loaded).toLocaleTimeString(this.i18n.lang() === 'nl' ? 'nl-NL' : 'en-GB', { hour: '2-digit', minute: '2-digit', second: '2-digit' }) })
      : '';
    return [this.t('GitHub Actions via account {account}', { account: pl.info?.accountId }), updated].filter(Boolean).join(' · ');
  }

  protected whenIso(iso: string): string {
    return when(Date.parse(iso) / 1000, this.i18n.lang());
  }

  protected runMeta(run: Run): string {
    return [run.workflow, `#${run.number}`, this.svc.eventText(run.event), run.actor].filter(Boolean).join(' · ');
  }

  protected runLine(run: Run): string {
    return [`${run.workflow} #${run.number}`, run.branch, run.sha, this.whenIso(run.createdAt)].filter(Boolean).join(' · ');
  }

  protected bad(run: Run): boolean {
    return RUN_DONE_BAD.includes(run.conclusion || '');
  }

  protected async saveToken(event: Event): Promise<void> {
    event.preventDefault();
    const input = this.token()?.nativeElement;
    if (!input) return;
    const token = input.value;
    input.value = '';
    await this.svc.saveToken(token);
  }

  protected replaceToken(): void {
    this.svc.raw.confirmRemove = true;
    this.svc.removeToken();
  }

  protected pickWorkflow(event: Event): void {
    const form = this.svc.raw.form!;
    form.workflow = form.workflows!.find((w) => String(w.id) === (event.target as HTMLSelectElement).value) || null;
    form.rev += 1;
    this.svc.loadInputs();
  }

  protected pickBranch(event: Event): void {
    const form = this.svc.raw.form!;
    form.branch = (event.target as HTMLSelectElement).value;
    form.rev += 1;
    this.svc.loadInputs();
  }

  protected setValue(input: WorkflowInput, event: Event, check = false): void {
    const el = event.target as HTMLInputElement;
    this.svc.raw.form!.values[input.name] = check ? (el.checked ? 'true' : 'false') : el.value;
    this.svc.touch();
  }

  protected dispatch(event: Event): void {
    event.preventDefault();
    this.svc.dispatch();
  }
}
