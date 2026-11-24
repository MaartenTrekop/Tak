import { Component, Injectable, inject } from '@angular/core';

import { I18n } from '../core/i18n';
import { Icon } from '../shared/icon';
import { OutsideClose } from '../shared/outside-close';
import { PLATFORM, SHORTCUTS, ShortcutRow } from '../shared/shortcuts';

@Injectable({ providedIn: 'root' })
export class KeysDialogService {
  open(): void {
    (document.getElementById('keys-dialog') as HTMLDialogElement).showModal();
  }
}

/// All keyboard shortcuts, with the keys of this system.
@Component({
  selector: 'tak-keys-dialog',
  imports: [Icon, OutsideClose],
  host: { style: 'display: contents' },
  template: `
    <dialog id="keys-dialog" aria-labelledby="keys-title">
      <div class="dialog-head">
        <h2 id="keys-title">{{ t('Keyboard shortcuts') }}</h2>
        <button type="button" id="keys-close" class="btn icon" [attr.aria-label]="t('Close')" (click)="close()"><svg takIcon="x" [size]="14"></svg></button>
      </div>
      <div class="keys-wrap"><table id="keys-table" class="keys"><tbody>
        @for (row of rows; track $index) {
          @if (row.section) {
            <tr class="keys-section"><th scope="colgroup" colspan="2">{{ t(row.section) }}</th></tr>
          } @else {
            <tr>
              <th scope="row">{{ t(row.action!) }}</th>
              @if (row.mouse) {
                <td class="muted">{{ t(row.mouse) }}</td>
              } @else {
                <td>@for (k of keys(row); track $index) {@if ($index) {<span class="muted">{{ apart(row) ? ' / ' : mac ? '' : '+' }}</span>}<kbd class="key">{{ k }}</kbd>}</td>
              }
            </tr>
          }
        }
      </tbody></table></div>
      <p class="small muted">{{ t('On the Terminal page, keys go to lazygit or the shell, so these shortcuts do not work there.') }}</p>
    </dialog>
  `,
})
export class KeysDialog {
  protected readonly t = inject(I18n).t;
  protected readonly rows = SHORTCUTS;
  protected readonly mac = PLATFORM === 'mac';

  protected keys(row: ShortcutRow): string[] {
    return (this.mac ? row.mac : row.pc) || [];
  }

  /// Arrows are two separate keys, not a combination.
  protected apart(row: ShortcutRow): boolean {
    const keys = this.keys(row);
    return keys.length === 2 && !['Ctrl', 'Shift', 'Alt', '⌘', '⇧', '⌥'].includes(keys[0]);
  }

  protected close(): void {
    (document.getElementById('keys-dialog') as HTMLDialogElement).close();
  }
}
