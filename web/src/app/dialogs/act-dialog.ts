import { NgTemplateOutlet } from '@angular/common';
import { Component, inject } from '@angular/core';

import { I18n } from '../core/i18n';
import { Store } from '../core/store';
import { ActivityView } from '../shared/activity';
import { Icon, IconName } from '../shared/icon';
import { OutsideClose } from '../shared/outside-close';
import { Block, Btn, CheckKind, Dialogs } from './dialogs.service';

const CHECK_ICON: Record<CheckKind, IconName> = { ok: 'check', warn: 'warn', bad: 'x', wait: 'info' };

@Component({
  selector: 'tak-act-dialog',
  imports: [Icon, OutsideClose, NgTemplateOutlet, ActivityView],
  host: { style: 'display: contents' },
  template: `
    <dialog id="act-dialog" aria-labelledby="act-title" (close)="dialogs.closed()">
      <div class="dialog-head">
        <h2 id="act-title">{{ dialogs.title() }}</h2>
        <button type="button" id="act-close" class="btn icon" [attr.aria-label]="t('Close')" (click)="dialogs.close()"><svg takIcon="x" [size]="14"></svg></button>
      </div>
      @let view = dialogs.view();
      <div id="act-body" class="col">
        @for (b of view?.body || []; track $index) {
          @if (b) {<ng-container *ngTemplateOutlet="block; context: { $implicit: b }" />}
        }
      </div>
      <div id="act-note" class="small warn-text" role="alert" [textContent]="dialogs.note()"></div>
      <tak-activity mode="inline" />
      <div id="act-buttons" class="row">
        @for (btn of view?.buttons || []; track $index) {
          @if (btn) {<ng-container *ngTemplateOutlet="button; context: { $implicit: btn }" />}
        }
      </div>
    </dialog>

    <ng-template #button let-btn>
      <button type="button" [class]="('btn ' + (btn.kind || '')).trim()" [disabled]="btn.disabled || store.busyNow()" (click)="btn.run()">{{ btn.label }}</button>
    </ng-template>

    <ng-template #block let-b>
      @switch (b.k) {
        @case ('p') {<p [class]="b.cls">{{ b.text }}</p>}
        @case ('h3') {<h3>{{ b.text }}</h3>}
        @case ('text') {
          <div class="field">
            <label [for]="'dlg-' + b.key" class="small strong">{{ b.label }}</label>
            <input [id]="'dlg-' + b.key" type="text" [class.mono]="b.mono" [value]="form()[b.key] || ''" autocomplete="off" spellcheck="false" [attr.placeholder]="b.placeholder || null"
              [attr.aria-describedby]="b.suggest ? 'dlg-' + b.key + '-suggest' : null" (input)="typed(b, $event)" (keydown)="complete(b, $event)">
            @if (b.suggest) {<span [id]="'dlg-' + b.key + '-suggest'" class="small muted" aria-live="polite" [textContent]="suggestText(b)"></span>}
            @if (b.hint) {<span class="small muted">{{ b.hint }}</span>}
          </div>
        }
        @case ('tick') {
          <label class="check top">
            <input type="checkbox" [checked]="!!form()[b.key]" [disabled]="!!b.disabled" (change)="set(b.key, $any($event.target).checked)">
            <span class="col tight"><span>{{ b.label }}</span>@if (b.hint) {<span class="small muted">{{ b.hint }}</span>}</span>
          </label>
        }
        @case ('radio') {
          @let on = form()[b.key] === b.value;
          <label class="radio-card" [class.on]="on" [class.danger]="b.danger">
            <input type="radio" [name]="b.name" [checked]="on" (change)="set(b.key, b.value)">
            <span class="col tight"><span class="strong">{{ b.label }}</span>@if (b.hint) {<span class="small muted">{{ b.hint }}</span>}</span>
          </label>
        }
        @case ('select') {
          <div class="field">
            <label [for]="b.id" class="small strong">{{ b.label }}</label>
            <select [id]="b.id" (change)="setQuiet(b.key, $any($event.target).value); b.change?.($any($event.target).value)">
              @for (o of b.options; track $index) {<option [value]="o.value" [selected]="o.value === form()[b.key]">{{ o.label }}</option>}
            </select>
          </div>
        }
        @case ('checks') {
          <ul class="checks">
            @for (c of b.items; track $index) {
              @if (c) {
                <li [class]="c[0]">
                  <span class="check-icon" aria-hidden="true"><svg [takIcon]="checkIcon(c[0])"></svg></span>
                  <span class="col tight">
                    <span>{{ c[1] }}</span>
                    @if (c[2]) {<span class="small muted">{{ c[2] }}</span>}
                    @if (c[3]) {<ng-container *ngTemplateOutlet="commits; context: { $implicit: c[3] }" />}
                  </span>
                </li>
              }
            }
          </ul>
        }
        @case ('files') {
          <ul class="file-lines small mono">
            @for (f of b.items; track $index) {<li>{{ f.text }}@if (f.note) {<span class="muted">{{ f.note }}</span>}</li>}
            @if (b.more) {<li class="muted">{{ b.more }}</li>}
          </ul>
        }
        @case ('segs') {
          <div class="segs" role="group" [attr.aria-label]="b.aria">
            @for (s of b.items; track $index) {<button type="button" class="seg" [class.on]="s.on" [attr.aria-pressed]="s.on" (click)="s.run(); dialogs.draw()">{{ s.label }}</button>}
          </div>
        }
        @case ('input') {<input type="text" [class]="b.cls || ''" [value]="b.value" [attr.aria-label]="b.aria" (input)="b.set($any($event.target).value)">}
        @case ('button') {<ng-container *ngTemplateOutlet="button; context: { $implicit: b.btn }" />}
        @case ('name') {<span class="col tight grow"><span class="strong">{{ b.text }}</span><span class="mono small muted">{{ b.detail }}</span></span>}
        @case ('box') {
          @switch (b.tag) {
            @case ('ul') {<ul [class]="b.cls || ''" [attr.role]="b.role || null" [attr.aria-label]="b.aria || null">@for (k of b.kids; track $index) {@if (k) {<ng-container *ngTemplateOutlet="block; context: { $implicit: k }" />}}</ul>}
            @case ('li') {<li [class]="b.cls || ''">@for (k of b.kids; track $index) {@if (k) {<ng-container *ngTemplateOutlet="block; context: { $implicit: k }" />}}</li>}
            @default {<div [class]="b.cls || ''" [attr.role]="b.role || null" [attr.aria-label]="b.aria || null">@for (k of b.kids; track $index) {@if (k) {<ng-container *ngTemplateOutlet="block; context: { $implicit: k }" />}}</div>}
          }
        }
      }
    </ng-template>

    <ng-template #commits let-list>
      <ul class="commit-lines small">
        @for (c of list.slice(0, 5); track $index) {<li><span class="mono">{{ c.shortId }}</span> {{ c.subject }}</li>}
        @if (list.length > 5) {<li class="muted">{{ t('and {n} more', { n: list.length - 5 }) }}</li>}
      </ul>
    </ng-template>
  `,
})
export class ActDialog {
  protected readonly dialogs = inject(Dialogs);
  protected readonly store = inject(Store);
  protected readonly t = inject(I18n).t;

  protected form(): Record<string, any> {
    return this.dialogs.form;
  }

  protected checkIcon(kind: CheckKind): IconName {
    return CHECK_ICON[kind];
  }

  /// Input that changes the content (checkboxes, choices, a name that enables a button).
  protected set(key: string, value: unknown): void {
    this.dialogs.form[key] = value;
    this.dialogs.draw();
  }

  protected typed(b: Extract<Block, { k: 'text' }>, event: Event): void {
    const el = event.target as HTMLInputElement;
    if (b.noSpaces && /\s/.test(el.value)) {
      const caret = el.selectionStart;
      el.value = el.value.replace(/\s/g, '-');
      if (caret != null) el.setSelectionRange(caret, caret);
    }
    this.set(b.key, el.value);
  }

  protected suggestText(b: Extract<Block, { k: 'text' }>): string {
    const next = b.suggest && b.suggest(this.dialogs.form[b.key] || '');
    return next ? this.t('Press Tab for {folder}', { folder: next }) : '';
  }

  /// Tab accepts the suggestion; without a suggestion Tab just moves to the next field.
  protected complete(b: Extract<Block, { k: 'text' }>, event: KeyboardEvent): void {
    if (!b.suggest || event.key !== 'Tab' || event.shiftKey || event.altKey || event.ctrlKey || event.metaKey) return;
    const el = event.target as HTMLInputElement;
    const next = b.suggest(el.value);
    if (!next) return;
    event.preventDefault();
    el.value = next;
    el.setSelectionRange(next.length, next.length);
    this.set(b.key, next);
  }

  /// Input that changes nothing else.
  protected setQuiet(key: string, value: unknown): void {
    this.dialogs.form[key] = value;
  }

  protected isBlock(b: Block | Btn): b is Block {
    return 'k' in b;
  }
}
