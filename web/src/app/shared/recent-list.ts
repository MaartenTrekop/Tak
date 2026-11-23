import { Component, inject } from '@angular/core';

import { I18n } from '../core/i18n';
import { Store } from '../core/store';
import { Ui } from '../core/ui';
import { Workspace } from '../core/workspace';
import { Manage } from '../dialogs/manage.service';
import { baseName } from './format';
import { Icon } from './icon';

/// De recent geopende repositories van het account, met een knop om er een te verwijderen.
@Component({
  selector: 'tak-recent-items',
  imports: [Icon],
  host: { style: 'display: contents' },
  template: `
    @for (path of store.recent(); track path) {
      @let current = path === store.repo();
      <div class="recent-row">
        <button type="button" class="item grow" [class.current]="current" [attr.aria-pressed]="current" (click)="workspace.openRepo(path)" (contextmenu)="ui.openCtx($event, ctxItems(path))">
          <span class="col">
            <span [class.strong]="current">{{ name(path) }}</span>
            <span class="mono muted">{{ path }}</span>
          </span>
          @if (current) {<svg takIcon="check"></svg>}
        </button>
        <button type="button" class="btn icon ghost recent-remove" [attr.aria-label]="removeLabel(path)" [title]="removeLabel(path)" [disabled]="store.busyNow()" (click)="manage.removeRepo(path)"><svg takIcon="trash"></svg></button>
      </div>
    } @empty {
      <div class="empty">{{ t('No repositories opened yet.') }}</div>
    }
  `,
})
export class RecentItems {
  protected readonly store = inject(Store);
  protected readonly workspace = inject(Workspace);
  protected readonly manage = inject(Manage);
  protected readonly ui = inject(Ui);
  protected readonly t = inject(I18n).t;
  protected readonly name = baseName;

  protected removeLabel(path: string): string {
    return this.t('Remove {name}…', { name: baseName(path) });
  }

  protected ctxItems(path: string) {
    return () => this.manage.repoCtxItems(path);
  }
}
