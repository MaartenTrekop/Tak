import { Component, inject, input } from '@angular/core';

import { Activity } from '../core/activity';
import { I18n } from '../core/i18n';
import { Store } from '../core/store';

/// Shows what Tak is doing right now: a spinner, the action, the step it is at, how far
/// git is with sending or receiving, and after a few seconds how long it has been running.
/// `bar` sits in the top bar with a thin line along the bottom edge; `inline` sits in a
/// dialog, so the feedback is right where you clicked.
@Component({
  selector: 'tak-activity',
  host: { style: 'display: contents' },
  template: `
    @let label = store.busy();
    @let percent = activity.percent();
    @if (label) {
      <div [class]="'activity ' + mode()">
        <span class="spinner" aria-hidden="true"></span>
        <span class="activity-text">
          <!-- The step says more than the action ("Pushing feature/x to origin" instead of "Pushing"). -->
          <span class="activity-step strong" [title]="activity.step() || label">{{ activity.step() || label }}…</span>
          @if (activity.transfer(); as transfer) {<span class="muted activity-num">{{ transfer }}</span>}
          @if (activity.seconds(); as s) {<span class="muted activity-num">{{ t('{n} s', { n: s }) }}</span>}
        </span>
        <span class="activity-line" role="progressbar" [attr.aria-label]="label"
          [attr.aria-valuenow]="percent" aria-valuemin="0" aria-valuemax="100">
          <span [class.indeterminate]="percent === null" [style.width.%]="percent === null ? null : percent"></span>
        </span>
      </div>
    }
  `,
})
export class ActivityView {
  protected readonly store = inject(Store);
  protected readonly activity = inject(Activity);
  private readonly i18n = inject(I18n);
  protected readonly t = this.i18n.t;

  readonly mode = input<'bar' | 'inline'>('bar');
}
