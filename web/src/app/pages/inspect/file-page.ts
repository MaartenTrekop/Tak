import { Component, computed, inject } from '@angular/core';

import { I18n } from '../../core/i18n';
import { DiffLines } from '../../shared/diff-lines';
import { when } from '../../shared/format';
import { Icon } from '../../shared/icon';
import { BlameCommit, Inspect, blameShades } from './inspect.service';

@Component({
  selector: 'div[takFilePage]',
  imports: [Icon, DiffLines],
  template: `
    @let insp = inspect.state();
    <section class="panel col" [attr.aria-label]="t('File')">
      <div class="panel-head">
        <button type="button" id="fl-back" class="btn" (click)="inspect.backFromFile()"><svg takIcon="left" [size]="14"></svg><span id="fl-back-text">{{ insp.fileFrom === 'commit' ? t('Commit details') : t('History') }}</span></button>
        <h2 id="fl-path" class="mono grow fl-path">{{ insp.file || '' }}</h2>
        <div class="segs" role="tablist" [attr.aria-label]="t('View')">
          <button type="button" id="fl-tab-history" role="tab" class="seg" [class.on]="insp.fileTab === 'history'" [attr.aria-selected]="insp.fileTab === 'history'" (click)="inspect.setFileTab('history')">{{ t('History') }}</button>
          <button type="button" id="fl-tab-blame" role="tab" class="seg" [class.on]="insp.fileTab === 'blame'" [attr.aria-selected]="insp.fileTab === 'blame'" (click)="inspect.setFileTab('blame')">Blame</button>
        </div>
      </div>
      <div id="fl-body" class="col">
        @if (insp.fileTab === 'history') {
          @if (insp.fhistError) {
            <p class="warn-text">{{ i18n.noticeText(insp.fhistError) }}</p>
          } @else if (!insp.fhist) {
            <p class="muted">{{ t('Loading…') }}</p>
          } @else if (!insp.fhist.length) {
            <p class="muted">{{ t('No commits change this file yet.') }}</p>
          } @else {
            <div class="fl-split">
              <ol class="fl-list" [attr.aria-label]="t('Commits that changed this file')">
                @for (row of insp.fhist; track $index) {
                  @let on = insp.fsel === row;
                  <li>
                    <button type="button" class="fl-commit" [class.selected]="on" [attr.aria-pressed]="on" (click)="inspect.pickFileCommit(row)">
                      <span class="fl-title">{{ row.commit.subject }}</span>
                      <span class="small muted"><span class="mono">{{ row.commit.shortId }}</span>{{ ' · ' + row.commit.author + ' · ' + whenText(row.commit.time) }}@if (row.added != null) { · <span class="plus">+{{ row.added }}</span> <span class="minus">−{{ row.removed }}</span>}</span>
                      @if (row.path !== insp.file) {<span class="small muted mono">{{ t('as {path}', { path: row.path }) }}</span>}
                    </button>
                  </li>
                }
              </ol>
              <div class="col fl-diff">
                <div class="preview-head">
                  <h3>{{ insp.fsel ? insp.fsel.commit.subject : '' }}</h3>
                  @if (insp.fsel) {<button type="button" class="link small" (click)="inspect.openCommit(insp.fsel.commit.id)">{{ t('Open commit') }}</button>}
                </div>
                <div class="preview mono" tabindex="0" [attr.aria-label]="t('Changes in this commit')" [takDiff]="insp.fsel ? insp.fdiff : null"></div>
              </div>
            </div>
          }
        } @else if (insp.blameError) {
          <p class="warn-text">{{ i18n.noticeText(insp.blameError) }}</p>
        } @else if (!insp.blame) {
          <p class="muted">{{ t('Loading…') }}</p>
        } @else {
          @let blame = insp.blame;
          <p class="small muted">{{ t('Per line, the commit that last changed it. The stronger the bar, the more recent. Click a commit to open it.') }}</p>
          <div class="bl mono" tabindex="0" [attr.aria-label]="t('Blame of {path}', { path: insp.file })">
            @for (line of blame.lines; track $index; let i = $index) {
              @let c = byId().get(line.commit);
              @let first = i === 0 || blame.lines[i - 1].commit !== line.commit;
              <div class="bl-line" [class.start]="first && i">
                <span class="bl-age" [style.opacity]="(shades().get(line.commit) || 15) / 100" aria-hidden="true"></span>
                @if (!first) {
                  <span class="bl-who"></span>
                } @else if (c?.uncommitted) {
                  <span class="bl-who muted">{{ t('Not committed yet') }}</span>
                } @else {
                  <button type="button" class="bl-who" [title]="'' + c?.summary" (click)="inspect.openCommit(c!.id)"><span class="mono">{{ c?.shortId }}</span><span class="muted">{{ ' ' + c?.author + ' · ' + whenText(c?.time) }}</span></button>
                }
                <span class="bl-num">{{ line.line }}</span>
                <span class="bl-text">{{ line.text || ' ' }}</span>
              </div>
            }
          </div>
          @if (blame.truncated) {<p class="small muted">{{ t('Only the first lines are shown.') }}</p>}
        }
      </div>
    </section>
  `,
})
export class FilePage {
  protected readonly inspect = inject(Inspect);
  protected readonly i18n = inject(I18n);
  protected readonly t = this.i18n.t;

  protected readonly byId = computed(() => new Map<string, BlameCommit>((this.inspect.state().blame?.commits || []).map((c) => [c.id, c])));
  protected readonly shades = computed(() => blameShades(this.inspect.state().blame?.commits || []));

  protected whenText(time: number | undefined): string {
    return when(time, this.i18n.lang());
  }
}
