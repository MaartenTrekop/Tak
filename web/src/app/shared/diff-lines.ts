import { Component, inject, input } from '@angular/core';

import { I18n } from '../core/i18n';
import { Diff } from '../core/types';

const MARK: Record<string, string> = { added: '+', removed: '−', hunk: '', context: '' };

/// The lines of a diff; shared by all previews. Sits on the element that contains the
/// lines: `<div class="preview mono" [takDiff]="diff">`.
@Component({
  selector: '[takDiff]',
  template: `
    @let diff = takDiff();
    @if (diff) {
      @if (diff.error) {
        <div class="empty muted">{{ diff.error }}</div>
      } @else if (diff.binary) {
        <div class="empty muted">{{ t('Binary file; there is no preview.') }}</div>
      } @else if (!diff.lines.length) {
        <div class="empty muted">{{ emptyText() || t('No changes to show.') }}</div>
      } @else {
        @for (line of diff.lines; track $index) {
          <div [attr.class]="'dl ' + (line.kind)"><span class="mark">{{ mark(line.kind) }}</span><span>{{ line.text }}</span></div>
        }
        @if (diff.truncated) {<div class="empty muted">{{ t('The preview is shortened.') }}</div>}
      }
    }
  `,
})
export class DiffLines {
  readonly takDiff = input<Diff | null | undefined>(null);
  readonly emptyText = input<string | null>(null);
  protected readonly t = inject(I18n).t;

  protected mark(kind: string): string {
    return MARK[kind] ?? '';
  }
}
