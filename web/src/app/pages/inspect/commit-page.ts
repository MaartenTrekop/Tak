import { Component, computed, inject } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Nav } from '../../core/nav';
import { Store } from '../../core/store';
import { Ui } from '../../core/ui';
import { Manage, stashLabel } from '../../dialogs/manage.service';
import { DiffLines } from '../../shared/diff-lines';
import { Icon } from '../../shared/icon';
import { Cleanup } from '../cleanup/cleanup.service';
import { CommitDetails, Inspect, STATUS_LETTER, STATUS_NAME } from './inspect.service';

@Component({
  selector: 'div[takCommitPage]',
  imports: [Icon, DiffLines],
  template: `
    @let insp = inspect.state();
    <section class="panel col" [attr.aria-label]="t('Commit details')">
      <div class="panel-head">
        <button type="button" id="cm-back" class="btn" (click)="nav.showPage('history')"><svg takIcon="left" [size]="14"></svg><span>{{ t('History') }}</span></button>
        <span class="grow"></span>
        <button type="button" id="cm-newer" class="btn icon" [attr.aria-label]="t('Newer commit')" [title]="t('Newer commit')" [hidden]="insp.isStash" [disabled]="index() <= 0" (click)="inspect.stepCommit(-1)"><svg takIcon="up"></svg></button>
        <button type="button" id="cm-older" class="btn icon" [attr.aria-label]="t('Older commit')" [title]="t('Older commit')" [hidden]="insp.isStash" [disabled]="index() < 0 || index() >= inspect.historyList().length - 1" (click)="inspect.stepCommit(1)"><svg takIcon="down"></svg></button>
      </div>
      <span id="cm-kind" class="menu-title">{{ insp.isStash ? t('Put aside') : '' }}</span>
      <div id="cm-body" class="col cm">
        @if (insp.commitError) {
          <p class="warn-text">{{ i18n.noticeText(insp.commitError) }}</p>
        } @else if (!insp.commit) {
          <p class="muted">{{ t('Loading…') }}</p>
        } @else {
          @let c = insp.commit;
          <div class="row cm-actions" role="group" [attr.aria-label]="t('Actions')">
            @if (insp.isStash) {
              @if (stash(c); as s) {
                <button type="button" class="btn primary" [disabled]="store.busyNow()" (click)="manage.stashPop(s)">{{ t('Bring back') }}</button>
                <button type="button" class="btn warn-btn" [disabled]="store.busyNow()" (click)="manage.stashDrop(s)">{{ t('Throw away') }}</button>
              }
            } @else {
              <button type="button" class="btn" [disabled]="store.busyNow()" (click)="manage.newBranch(c.id, t('commit {id}', { id: c.shortId }))"><svg takIcon="branch"></svg><span>{{ t('Branch from here') }}</span></button>
              <button type="button" class="btn" [disabled]="store.busyNow()" (click)="manage.pickDialog(c, false)">{{ t('Cherry-pick') }}</button>
              <button type="button" class="btn" [disabled]="store.busyNow()" (click)="manage.pickDialog(c, true)">{{ t('Revert') }}</button>
              <button type="button" class="btn" [disabled]="store.busyNow()" (click)="manage.resetDialog(c)">{{ t('Reset to here…') }}</button>
              <button type="button" class="btn" [disabled]="store.busyNow()" (click)="cleanup.open(c.id)">{{ t('Clean up from here…') }}</button>
            }
          </div>
          <div class="col">
            <h2 class="cm-subject">{{ insp.isStash ? label({ message: c.subject }) : c.subject }}</h2>
            @if (c.body) {<p class="cm-message">{{ c.body }}</p>}
            <div class="row">
              @if (c.isHead) {<span class="badge head">HEAD</span>}
              @for (b of c.branches || []; track $index) {<span class="badge" [class.remote]="store.isRemote(b)">{{ b }}</span>}
              @for (tag of c.tags || []; track $index) {<span class="badge tag">{{ tag }}</span>}
            </div>
          </div>
          <dl class="cm-meta">
            <dt>{{ t('Author') }}</dt><dd>{{ c.author }} &lt;{{ c.email }}&gt;</dd>
            <dt>{{ t('Date') }}</dt><dd>{{ dateText(c.time) }}</dd>
            @if (c.committer && c.committer !== c.author) {<dt>{{ t('Committed by') }}</dt><dd>{{ c.committer }} · {{ dateText(c.commitTime) }}</dd>}
            <dt>{{ t('Commit id') }}</dt>
            <dd class="row tight"><span class="mono">{{ c.id }}</span>
              <button type="button" class="btn icon ghost" [attr.aria-label]="t('Copy commit id')" [title]="t('Copy')" (click)="ui.copyText(c.id)"><svg takIcon="copy" [size]="14"></svg></button></dd>
            <dt>{{ t(c.parents.length > 1 ? 'Parents' : 'Parent') }}</dt>
            <dd class="row tight">
              @for (p of c.parents; track p) {
                <button type="button" class="link mono" [title]="t('Open parent {id}', { id: p.slice(0, 7) })" (click)="inspect.openCommit(p)">{{ p.slice(0, 7) }}</button>
              } @empty {
                <span class="muted">{{ t('none (first commit)') }}</span>
              }
            </dd>
          </dl>
          <div class="cm-body">
            <div class="col cm-files">
              <h3>{{ t(c.files.length === 1 ? '{n} file · +{a} −{d}' : '{n} files · +{a} −{d}', { n: c.files.length, a: totals(c).add, d: totals(c).del }) }}</h3>
              @if (c.parents.length > 1) {<span class="small muted">{{ t('Changes compared with the first parent: what this merge brought in.') }}</span>}
              @if (c.files.length) {
                <ul class="cm-filelist" [attr.aria-label]="t('Changed files')">
                  @for (f of c.files; track f.path) {
                    @let on = insp.cfile?.path === f.path;
                    <li class="cm-file" [class.selected]="on">
                      <button type="button" class="cm-file-main" [attr.aria-pressed]="!!on" (click)="inspect.pickCommitFile(f)">
                        <span [attr.class]="'cm-status ' + (f.status)" [title]="t(statusName[f.status])">{{ statusLetter[f.status] }}</span>
                        <span class="col grow" style="gap:0">
                          <span class="mono path">{{ f.path }}</span>
                          @if (f.oldPath) {<span class="small muted mono">{{ t('from {path}', { path: f.oldPath }) }}</span>}
                        </span>
                        @if (f.added == null) {
                          <span class="small muted">{{ t('binary') }}</span>
                        } @else {
                          <span class="small nums"><span class="plus">+{{ f.added }}</span> <span class="minus">−{{ f.removed }}</span></span>
                        }
                      </button>
                      @if (f.status !== 'deleted') {
                        <button type="button" class="btn icon ghost" [attr.aria-label]="t('History and blame of {path}', { path: f.path })" [title]="t('History and blame')" (click)="inspect.openFile(f.path, 'commit')"><svg takIcon="clock"></svg></button>
                      }
                    </li>
                  }
                </ul>
              } @else {
                <p class="muted">{{ t('This commit changes no files.') }}</p>
              }
            </div>
            <div class="col cm-diff">
              <div class="preview-head">
                <h3>{{ t('Changes') }}</h3>
                <span class="mono">{{ insp.cfile ? insp.cfile.path : '' }}</span>
                @if (insp.cfile && insp.cfile.status !== 'deleted') {
                  <button type="button" class="link small" (click)="inspect.openFile(insp.cfile.path, 'commit')">{{ t('History and blame') }}</button>
                }
              </div>
              @if (insp.cfile) {
                <div class="preview mono" tabindex="0" [attr.aria-label]="t('Changes in the selected file')" [takDiff]="insp.cdiff"></div>
              } @else {
                <div class="preview mono" tabindex="0" [attr.aria-label]="t('Changes in the selected file')"><div class="empty muted">{{ t('Select a file to see its changes.') }}</div></div>
              }
            </div>
          </div>
        }
      </div>
    </section>
  `,
})
export class CommitPage {
  protected readonly inspect = inject(Inspect);
  protected readonly store = inject(Store);
  protected readonly nav = inject(Nav);
  protected readonly ui = inject(Ui);
  protected readonly manage = inject(Manage);
  protected readonly cleanup = inject(Cleanup);
  protected readonly i18n = inject(I18n);
  protected readonly t = this.i18n.t;
  protected readonly label = stashLabel;
  protected readonly statusLetter = STATUS_LETTER;
  protected readonly statusName = STATUS_NAME;

  protected readonly index = computed(() => {
    const id = this.inspect.state().commitId;
    return this.inspect.historyList().findIndex((c) => c.id === id);
  });

  protected stash(c: CommitDetails) {
    return (this.store.snap()?.stashes || []).find((x) => x.id === c.id) || null;
  }

  protected totals(c: CommitDetails) {
    return {
      add: c.files.reduce((n, f) => n + (f.added || 0), 0),
      del: c.files.reduce((n, f) => n + (f.removed || 0), 0),
    };
  }

  protected dateText(seconds: number): string {
    const locale = this.i18n.lang() === 'nl' ? 'nl-NL' : 'en-GB';
    return new Date(seconds * 1000).toLocaleString(locale, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', hour: '2-digit', minute: '2-digit' });
  }
}
