import { Component, ElementRef, OnDestroy, afterNextRender, inject, viewChild } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Store } from '../../core/store';
import { Workspace } from '../../core/workspace';
import { Terminals } from './terminals.service';

@Component({
  selector: 'div[takTerminalPage]',
  template: `
    <section class="terminal" id="terminal" [attr.aria-label]="t('Terminal')">
      <div class="term-bar">
        <span id="term-note" class="small muted grow">{{ store.snap() ? t('Runs in {folder}', { folder: store.snap()!.name }) : '' }}</span>
      </div>
      <div #body id="term-body" class="term-body" (focusout)="left()">
        <div id="term-shell" class="term-view"></div>
      </div>
    </section>
  `,
})
export class TerminalPage implements OnDestroy {
  protected readonly store = inject(Store);
  protected readonly terminals = inject(Terminals);
  private readonly workspace = inject(Workspace);
  protected readonly t = inject(I18n).t;
  private readonly body = viewChild.required<ElementRef<HTMLElement>>('body');
  private observer: ResizeObserver | null = null;

  constructor() {
    afterNextRender(() => {
      if (window.ResizeObserver) {
        this.observer = new ResizeObserver(() => this.terminals.fit());
        this.observer.observe(this.body().nativeElement);
      }
    });
  }

  /// Focus leaves the terminal: what was done there must show up in the rest of the UI.
  protected left(): void {
    setTimeout(() => this.workspace.quietRefresh(), 300);
  }

  ngOnDestroy(): void {
    this.observer?.disconnect();
  }
}
