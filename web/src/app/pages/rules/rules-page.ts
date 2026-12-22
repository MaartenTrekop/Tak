import { Component, ElementRef, computed, inject, signal, viewChild } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Render } from '../../core/render';
import { Store } from '../../core/store';
import { Rule } from '../../core/types';
import { when } from '../../shared/format';
import { Icon } from '../../shared/icon';
import { Terminals } from '../terminal/terminals.service';
import { RulesService, Tone } from './rules.service';

@Component({
  selector: 'div[takRulesPage]',
  imports: [Icon],
  template: `
    <section class="panel rules" [attr.aria-label]="t('Rules')">
      <div class="panel-head">
        <div class="col tight grow">
          <h2>{{ t('Rules') }}</h2>
          <span id="rules-summary" class="small muted">{{ t('{rules} · {stopped} stopped', { rules: i18n.plural(store.rules().length, 'rule', 'rules'), stopped: rules.stopped() }) }}</span>
        </div>
        <button type="button" id="rule-new" class="btn" [attr.aria-expanded]="store.ruleForm()" aria-controls="rule-form" (click)="toggleForm()">{{ t('New rule') }}</button>
      </div>
      <p class="small muted">{{ t('A rule keeps branches up to date. It never force-pushes, and it stops when there is a conflict or a branch has diverged.') }}</p>
      <form id="rule-form" class="form in" [hidden]="!store.ruleForm()" (submit)="save($event)" (input)="readForm()">
        <div class="fields">
          <div class="field"><label for="r-name">{{ t('Name') }}</label><input #name (input)="readForm()" (change)="readForm()" id="r-name" type="text" autocomplete="off" required></div>
          <div class="field"><label for="r-trigger">{{ t('When') }}</label>
            <select #trigger (input)="readForm()" (change)="readForm()" id="r-trigger"><option value="after-fetch">{{ t('after every fetch') }}</option><option value="manual">{{ t('only when I run it') }}</option></select></div>
          <div class="field"><label for="r-action">{{ t('Then') }}</label>
            <select #action (input)="readForm()" (change)="readForm()" id="r-action"><option value="fast-forward">{{ t('pull / update from the upstream') }}</option><option value="merge-base">{{ t('merge the base branch in') }}</option><option value="delete-merged">{{ t('delete when merged and the upstream is gone') }}</option></select></div>
          <div class="field"><label for="r-pattern">{{ t('Apply to branches') }}</label><input #pattern (input)="readForm()" (change)="readForm()" id="r-pattern" type="text" class="mono" value="feature/*" autocomplete="off" required></div>
          <div class="field" id="r-base-field" [hidden]="form().action === 'fast-forward'"><label for="r-base">{{ t('Base branch') }}</label><input #base (input)="readForm()" (change)="readForm()" id="r-base" type="text" class="mono" value="main" autocomplete="off"></div>
        </div>
        <div class="sentence"><span class="menu-title">{{ t('This is how the rule reads') }}</span><span id="rule-preview">{{ rules.ruleSentence(preview()) }}</span></div>
        <div id="rule-form-note" class="small" role="status">{{ formNote() }}</div>
        <div class="row">
          <button type="submit" class="btn primary">{{ t('Save rule') }}</button>
          <button type="button" id="rule-cancel" class="btn" (click)="store.ruleForm.set(false)">{{ t('Cancel') }}</button>
        </div>
      </form>
      <div id="rule-list" class="rule-list">
        @for (rule of store.rules(); track rule.id) {
          @let status = rules.ruleStatus(rule);
          @let selected = rule.id === store.ruleSel();
          <div class="rule" [class.selected]="selected">
            <button type="button" class="rule-main" [attr.aria-pressed]="selected" (click)="store.ruleSel.set(rule.id)">
              <span class="strong">{{ rule.name }}</span>
              <span class="small muted">{{ rules.ruleSentence(rule) }}</span>
              <span [attr.class]="'rule-status ' + (status.cls)"><svg [takIcon]="icon(status.cls)" [size]="15"></svg><span>{{ status.text }}</span></span>
            </button>
            <button type="button" class="btn" [disabled]="store.busyNow()" (click)="rules.run(rule.id, false)">{{ t('Check') }}</button>
            <button type="button" class="btn" [disabled]="store.busyNow() || !rule.enabled" (click)="rules.run(rule.id, true)">{{ t('Run') }}</button>
            <button type="button" class="btn" [disabled]="store.busyNow()" (click)="rules.setEnabled(rule, !rule.enabled)">{{ t(rule.enabled ? 'Pause' : 'Resume') }}</button>
            <button type="button" class="btn icon" [attr.aria-label]="removeLabel(rule)" [title]="removeLabel(rule)" [disabled]="store.busyNow()" (click)="rules.remove(rule)"><svg takIcon="trash"></svg></button>
          </div>
        } @empty {
          <div class="empty">{{ t('No rules yet. Add one with "New rule".') }}</div>
        }
      </div>
    </section>
    <section class="panel" id="rule-result" aria-live="polite" [hidden]="!result()">
      @if (result(); as result) {
        <div class="col tight">
          <span id="rule-result-kind" class="menu-title">{{ t(result.applied ? 'Result' : 'Check (nothing was changed)') }}{{ result.at ? ' · ' + t('last run {time}', { time: when(result.at, i18n.lang()) }) : '' }}</span>
          <h3 id="rule-result-title">{{ selectedRule()?.name }}</h3>
        </div>
        <div id="rule-steps" class="steps">
          @for (step of result.steps; track $index) {
            @let cls = rules.stepClass(step);
            <div [attr.class]="'stepline ' + (cls)"><svg [takIcon]="icon(cls)" [size]="15"></svg>
              <div class="col tight">
                <span class="mono">{{ step.branch }}</span>
                <span>{{ rules.stepText(step) }}</span>
                @if (step.files.length) {
                  <ul class="mono">@for (file of step.files; track $index) {<li>{{ file }}</li>}</ul>
                }
              </div>
              @if (rules.canBringBack(step)) {
                <button type="button" class="btn tiny step-back" [attr.aria-label]="t('Bring back {name}', { name: step.branch })" [disabled]="store.busyNow()" (click)="rules.bringBack(step)">{{ t('Bring back') }}</button>
              }
            </div>
          } @empty {
            <div class="empty">{{ t('No branches match this rule.') }}</div>
          }
        </div>
      }
      <button type="button" id="rule-terminal" class="btn primary start" [hidden]="!showTerminal()" (click)="terminals.show()">{{ t('Resolve in the terminal') }}</button>
    </section>
  `,
})
export class RulesPage {
  protected readonly store = inject(Store);
  protected readonly i18n = inject(I18n);
  protected readonly rules = inject(RulesService);
  protected readonly terminals = inject(Terminals);
  private readonly render = inject(Render);
  protected readonly t = this.i18n.t;
  protected readonly when = when;

  private readonly name = viewChild.required<ElementRef<HTMLInputElement>>('name');
  private readonly trigger = viewChild.required<ElementRef<HTMLSelectElement>>('trigger');
  private readonly action = viewChild.required<ElementRef<HTMLSelectElement>>('action');
  private readonly pattern = viewChild.required<ElementRef<HTMLInputElement>>('pattern');
  private readonly base = viewChild.required<ElementRef<HTMLInputElement>>('base');

  protected readonly form = signal({ name: '', action: 'fast-forward' as Rule['action'], pattern: 'feature/*', base: 'main', trigger: 'after-fetch' as Rule['trigger'] });
  protected readonly formNote = signal('');
  protected readonly preview = computed(() => this.rules.fromForm(this.form()));

  protected readonly selectedRule = computed(() => this.store.rules().find((r) => r.id === this.store.ruleSel()) || null);
  protected readonly result = computed(() => {
    const rule = this.selectedRule();
    return (rule && this.store.results()[rule.id]) || null;
  });
  protected readonly showTerminal = computed(() => {
    const result = this.result();
    return !!result && this.store.feat('terminal') && result.steps.some((x) => x.code === 'conflict');
  });

  protected toggleForm(): void {
    this.store.ruleForm.set(!this.store.ruleForm());
    if (this.store.ruleForm()) this.render.focus(this.name().nativeElement);
  }

  protected icon(cls: Tone) {
    return cls === 'blocked' ? 'warn' : cls === 'ok' ? 'okCircle' : 'info';
  }

  protected removeLabel(rule: Rule): string {
    return this.t('Remove rule {name}', { name: rule.name });
  }

  protected readForm(): void {
    this.form.set({
      name: this.name().nativeElement.value,
      action: this.action().nativeElement.value as Rule['action'],
      pattern: this.pattern().nativeElement.value,
      base: this.base().nativeElement.value,
      trigger: this.trigger().nativeElement.value as Rule['trigger'],
    });
  }

  protected async save(event: Event): Promise<void> {
    event.preventDefault();
    this.readForm();
    const error = await this.rules.save(this.rules.fromForm(this.form()));
    if (error) {
      this.formNote.set(error);
      return;
    }
    this.name().nativeElement.value = '';
    this.formNote.set('');
    this.readForm();
  }
}
