import { Component, ElementRef, OnDestroy, afterNextRender, inject, viewChild } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Store } from '../../core/store';
import { Workspace } from '../../core/workspace';
import { Terminals } from './terminals.service';

@Component({
  selector: 'div[takTerminalPage]',
  template: `
    @let visible = store.page() === 'terminal';
    @let tab = store.termTab();
    <section class="terminal" id="terminal" [attr.aria-label]="t('Terminal')">
      <div class="term-bar">
        <button type="button" id="tab-lazygit" class="tab mono" [class.on]="visible && tab === 'lazygit'" [attr.aria-pressed]="visible && tab === 'lazygit'" (click)="terminals.show('lazygit')">lazygit</button>
        <button type="button" id="tab-shell" class="tab mono" [class.on]="visible && tab === 'shell'" [attr.aria-pressed]="visible && tab === 'shell'" (click)="terminals.show('shell')">shell</button>
        <span id="term-note" class="small muted grow">{{ store.snap() ? t('Runs in {folder}', { folder: store.snap()!.name }) : '' }}</span>
      </div>
      <div #body id="term-body" class="term-body" (focusout)="left()">
        <div id="term-lazygit" class="term-view" [hidden]="tab !== 'lazygit'"></div>
        <div id="term-shell" class="term-view" [hidden]="tab !== 'shell'"></div>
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

  /// De focus verlaat de terminal: wat daar gedaan is, moet in de rest van het scherm te zien zijn.
  protected left(): void {
    setTimeout(() => this.workspace.quietRefresh(), 300);
  }

  ngOnDestroy(): void {
    this.observer?.disconnect();
  }
}
