import { NgTemplateOutlet } from '@angular/common';
import { Component, effect, inject, untracked } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Nav } from '../../core/nav';
import { Store } from '../../core/store';
import { Icon } from '../../shared/icon';
import { Choice, Conflicts } from './conflicts.service';

@Component({
  selector: 'div[takConflictsPage]',
  imports: [Icon, NgTemplateOutlet],
  template: `
    @let op = store.snap()?.operation;
    @let files = cf.files();
    @let s = cf.state();
    <section class="panel col" [attr.aria-label]="t('Conflicts')">
      <div class="panel-head">
        <button type="button" id="cf-back" class="btn" (click)="nav.showPage('history')"><svg takIcon="left" [size]="14"></svg><span>{{ t('History') }}</span></button>
        <div class="col tight grow">
          <h2 id="cf-title">{{ cf.title(op) }}</h2>
          <span id="cf-text" class="small muted">{{ files.length
            ? t('Choose per block which version stays, or abort; then everything is as it was.')
            : op ? t('All conflicts are resolved. Finish to complete it.') : t('All conflicts are resolved. The changes are still under Stashes; throw them away there when you no longer need them.') }}</span>
        </div>
        <button type="button" id="cf-finish" class="btn primary" [hidden]="!op" [disabled]="store.busyNow() || files.length > 0" (click)="cf.finish()">{{ t('Finish') }}</button>
        <button type="button" id="cf-abort" class="btn" [hidden]="!op" [disabled]="store.busyNow()" (click)="cf.abort()">{{ t('Abort') }}</button>
      </div>
      <div class="cf-wrap">
        <ul id="cf-files" class="cf-files" [attr.aria-label]="t('Files with conflicts')">
          @for (f of files; track f) {
            <li><button type="button" class="cf-file" [class.selected]="f === s.file" [attr.aria-pressed]="f === s.file" (click)="cf.setFile(f)">
              <span class="warn-text" aria-hidden="true">!</span>
              <span class="mono grow">{{ f }}</span>
            </button></li>
          } @empty {
            <li class="empty">{{ t('No conflicts left.') }}</li>
          }
        </ul>
        <div id="cf-body" class="col cf-body">
          @if (s.file) {
            @if (s.error) {
              <p class="warn-text">{{ i18n.noticeText(s.error) }}</p>
            } @else if (!s.data) {
              <p class="muted">{{ t('Loading…') }}</p>
            } @else {
              @let d = s.data;
              @let names = cf.sideNames();
              <div class="preview-head"><h3 class="mono">{{ d.path }}</h3></div>
              @if (!d.segments.length) {
                <p class="muted">{{ !d.hasOurs ? t('This file was deleted on one side ({side}) and changed on the other.', { side: names.ours })
                  : !d.hasTheirs ? t('This file was deleted on one side ({side}) and changed on the other.', { side: names.theirs })
                    : t('This file cannot be merged line by line (for example a binary file). Choose a whole version.') }}</p>
                <ng-container *ngTemplateOutlet="whole" />
              } @else if (s.editing) {
                <p class="small muted">{{ t('Edit the result by hand. Remove the conflict markers before you mark it as resolved.') }}</p>
                <textarea class="mono cf-edit" rows="18" [attr.aria-label]="t('Result')" spellcheck="false" [value]="s.text" (input)="s.text = $any($event.target).value"></textarea>
                <div class="row">
                  <button type="button" class="btn primary" [disabled]="store.busyNow()" (click)="cf.resolve('resolve_text', { content: s.text })">{{ t('Mark as resolved') }}</button>
                  <button type="button" class="btn" [disabled]="store.busyNow()" (click)="cf.edit(false)">{{ t('Back to choosing') }}</button>
                </div>
              } @else {
                @let chosen = chosenCount(s.choices);
                <p class="small muted">{{ t('{n} of {m} conflicts chosen', { n: chosen, m: s.choices.length }) }}</p>
                @for (seg of conflictSegments(d.segments); track $index; let index = $index) {
                  @let choice = s.choices[index];
                  <div class="cf-block" [class.open]="!choice">
                    <div class="cf-sides">
                      <div class="cf-side" [class.kept]="choice === 'ours' || choice === 'both'"><div class="cf-label">{{ names.ours }} · {{ seg.oursLabel }}</div><pre class="mono">{{ seg.ours }}</pre></div>
                      <div class="cf-side" [class.kept]="choice === 'theirs' || choice === 'both'"><div class="cf-label">{{ names.theirs }} · {{ seg.theirsLabel }}</div><pre class="mono">{{ seg.theirs }}</pre></div>
                    </div>
                    <div class="row cf-choices">
                      <div class="segs" role="group" [attr.aria-label]="t('Conflict {n}', { n: index + 1 })">
                        @for (o of options(names); track o[0]) {
                          <button type="button" class="seg" [class.on]="choice === o[0]" [attr.aria-pressed]="choice === o[0]" (click)="cf.choose(index, o[0])">{{ o[1] }}</button>
                        }
                      </div>
                    </div>
                  </div>
                }
                <h3>{{ t('Result') }}</h3>
                <pre class="mono cf-result" tabindex="0">{{ cf.result() }}</pre>
                <div class="row">
                  <button type="button" class="btn primary" [disabled]="store.busyNow() || chosen < s.choices.length" (click)="cf.resolve('resolve_blocks', { choices: s.choices })">{{ t('Mark as resolved') }}</button>
                  <button type="button" class="btn" [disabled]="store.busyNow()" (click)="cf.edit(true)">{{ t('Edit by hand') }}</button>
                  <span class="grow"></span>
                  <ng-container *ngTemplateOutlet="whole" />
                </div>
              }
              <ng-template #whole>
                <div class="row">
                  <button type="button" class="btn" [disabled]="store.busyNow()" (click)="cf.resolve('resolve_side', { choice: 'ours' })">{{ d.hasOurs ? t('Keep {side} for the whole file', { side: names.ours }) : t('Delete the file ({side})', { side: names.ours }) }}</button>
                  <button type="button" class="btn" [disabled]="store.busyNow()" (click)="cf.resolve('resolve_side', { choice: 'theirs' })">{{ d.hasTheirs ? t('Keep {side} for the whole file', { side: names.theirs }) : t('Delete the file ({side})', { side: names.theirs }) }}</button>
                </div>
              </ng-template>
            }
          }
        </div>
      </div>
    </section>
  `,
})
export class ConflictsPage {
  protected readonly cf = inject(Conflicts);
  protected readonly store = inject(Store);
  protected readonly nav = inject(Nav);
  protected readonly i18n = inject(I18n);
  protected readonly t = this.i18n.t;

  constructor() {
    // On the page: a file is always selected (as long as there are conflicts) and loaded.
    effect(() => {
      if (this.store.page() !== 'conflicts') return;
      const files = this.cf.files();
      const s = this.cf.state();
      untracked(() => {
        if (!s.file || !files.includes(s.file)) {
          const next = files[0] || null;
          if (next !== s.file) this.cf.setFile(next);
        }
        const now = this.cf.raw;
        if (now.file && !now.data && !now.error) this.cf.load();
      });
    });
  }

  protected chosenCount(choices: Choice[]): number {
    return choices.filter(Boolean).length;
  }

  protected conflictSegments<T extends { kind: string }>(segments: T[]): T[] {
    return segments.filter((s) => s.kind === 'conflict');
  }

  protected options(names: { ours: string; theirs: string }): [Choice, string][] {
    return [['ours', names.ours], ['theirs', names.theirs], ['both', this.t('Both')]];
  }
}
