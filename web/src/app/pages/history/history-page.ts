import { Component, computed, inject } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Nav } from '../../core/nav';
import { Render } from '../../core/render';
import { Store } from '../../core/store';
import { Change, Commit } from '../../core/types';
import { Ui } from '../../core/ui';
import { Work } from '../../core/work';
import { Manage } from '../../dialogs/manage.service';
import { DiffLines } from '../../shared/diff-lines';
import { KIND, branchMeta, laneColor, laneX, ticketOf, when } from '../../shared/format';
import { Icon } from '../../shared/icon';
import { keyText } from '../../shared/shortcuts';
import { Conflicts } from '../conflicts/conflicts.service';
import { Inspect } from '../inspect/inspect.service';
import { Preview } from './preview.service';

const MARK: Record<string, string> = { added: '+', removed: '−', hunk: '', context: '' };

/// Why the local version of a kept file is saved instead of in place.
const KEPT = {
  operation: 'saved; comes back when this is finished',
  nothere: 'not on this branch; your version is saved',
  blocked: 'has other changes; your version is saved',
} as const;

interface GraphRow {
  paths: { d: string; color: string }[];
  x: number;
  color: string;
  head: boolean;
}

@Component({
  selector: 'div[takHistoryPage]',
  imports: [Icon, DiffLines],
  template: `
    @let snap = store.snap();
    @if (snap) {
      @let op = snap.operation;
      @let looseConflicts = conflicts.files().length;
      @let opCount = op ? op['conflicts'].length : looseConflicts;
      <section id="op-banner" class="panel op-banner" role="status" [hidden]="!op && !looseConflicts">
        <div class="col tight grow">
          <strong id="op-title">{{ conflicts.title(op) }}</strong>
          <span id="op-text" class="small">{{ opCount ? t(opCount === 1 ? '1 file has a conflict.' : '{n} files have conflicts.', { n: opCount }) : t('All conflicts are resolved. Finish to complete it.') }}</span>
        </div>
        <button type="button" id="op-resolve" class="btn primary" [hidden]="!opCount" (click)="nav.showPage('conflicts')">{{ t('Resolve conflicts') }}</button>
        <button type="button" id="op-finish" class="btn primary" [hidden]="!!opCount || !op" (click)="conflicts.finish()">{{ t('Finish') }}</button>
        <button type="button" id="op-abort" class="btn" [hidden]="!op" (click)="conflicts.abort()">{{ t('Abort') }}</button>
      </section>

      @let changes = snap.changes;
      @let staged = store.stagedCount();
      @let conflictCount = conflictsIn(changes);
      <section class="panel changes" [class.fill]="store.histClosed()" [attr.aria-label]="t('Local changes')">
        <div class="col changes-left">
          <div class="row changes-head">
            <div class="col tight grow">
              <h2>{{ t('Local changes') }}</h2>
            </div>
            <button type="button" id="stash-btn" class="btn small-btn" [disabled]="store.busyNow() || !changes.length || conflictCount > 0" (click)="manage.stashDialog()">{{ t('Put aside…') }}</button>
            <button type="button" id="discard-all-btn" class="btn small-btn warn-btn" [disabled]="store.busyNow() || !changes.length || conflictCount > 0" (click)="manage.discardDialog(null)">{{ t('Discard all…') }}</button>
          </div>
          <div id="file-list" class="files">
            @for (change of changes; track change.path) {
              @let fully = !!change.staged && !change.unstaged;
              @let partly = !!change.staged && !!change.unstaged;
              @let selected = change.path === store.file();
              <div class="file" [class.selected]="selected">
                <label class="file-check">
                  <input type="checkbox" [attr.aria-label]="t('Stage: {path}', { path: change.path })" [checked]="fully" [indeterminate]="partly"
                    [disabled]="change.conflicted || store.busyNow()" (change)="work.toggleFile(change)">
                </label>
                <button type="button" class="file-main" [attr.aria-pressed]="selected" (click)="preview.pickFile(change.path)" (contextmenu)="ui.openCtx($event, fileItems(change))">
                  <span class="mono path">{{ change.originalPath ? change.originalPath + ' → ' + change.path : change.path }}</span>
                  <span class="kind" [class.conflict]="change.conflicted">{{ partly ? kind(change) + ' · ' + t('partly staged') : kind(change) }}</span>
                  <span class="chev" aria-hidden="true">@if (selected) {<svg takIcon="right" [size]="14"></svg>}</span>
                </button>
                @if (change.conflicted) {
                  <button type="button" class="btn tiny" (click)="resolve(change.path)">{{ t('Resolve') }}</button>
                } @else {
                  <button type="button" class="btn icon ghost file-discard" [attr.aria-label]="t('Discard changes: {path}', { path: change.path })" [title]="t('Discard changes…')" [disabled]="store.busyNow()" (click)="manage.discardDialog([change])"><svg takIcon="undo" [size]="15"></svg></button>
                }
              </div>
            } @empty {
              <div class="empty">{{ t('No local changes. New changes show up here by themselves.') }}</div>
            }
            @if (snap.kept?.length) {
              @let keptClosed = work.isClosed('kept');
              <div class="kept">
                <button type="button" id="kept-toggle" class="group-head" [attr.aria-expanded]="!keptClosed" (click)="work.toggleGroup('kept')" [title]="t('Changes in these files stay on this computer: never committed or pushed.')">
                  <svg [takIcon]="keptClosed ? 'right' : 'down'" [size]="12" [strokeWidth]="2.4"></svg>
                  <span>{{ t('Kept local') }}</span>
                  <span class="count">{{ snap.kept!.length }}</span>
                </button>
                @if (!keptClosed) {
                  @for (k of snap.kept; track k.path) {
                    <div class="file kept-file">
                      <span class="file-check" aria-hidden="true"><svg [takIcon]="['M7 11V8a5 5 0 0 1 10 0v3', 'M6 11h12v9H6z']" [size]="15"></svg></span>
                      <span class="file-main">
                        <span class="mono path">{{ k.path }}</span>
                        <span class="kind">{{ k.waiting ? t(KEPT[k.waiting]) : k.changed ? t('changed here') : t('same as the repository') }}</span>
                      </span>
                      @if (k.waiting) {
                        <button type="button" class="btn tiny" [attr.aria-label]="t('Show your version of {path}', { path: k.path })" [title]="t('Your local version is saved. Opens the folder it is in.')" [disabled]="store.busyNow()" (click)="manage.showKeptCopy(k.path)">{{ t('Show') }}</button>
                        @if (k.waiting !== 'operation') {
                          <button type="button" class="btn icon ghost file-discard" [attr.aria-label]="t('Throw away your version of {path}', { path: k.path })" [title]="t('Throw away…')" [disabled]="store.busyNow()" (click)="manage.dropKeptCopy(k.path)"><svg takIcon="trash" [size]="14"></svg></button>
                        }
                      } @else {
                        <button type="button" class="btn tiny" [attr.aria-label]="t('Commit normally again: {path}', { path: k.path })" [title]="t('Its changes show up again and can be committed.')" [disabled]="store.busyNow()" (click)="manage.stopKeeping(k.path)">{{ t('Commit normally') }}</button>
                      }
                    </div>
                  }
                }
              </div>
            }
          </div>
          @let ticket = ticketOf(snap.branch);
          <div class="msg-head">
            <label for="commit-msg" class="small strong">{{ t('Commit message') }}</label>
            <span id="ticket-hint" class="small muted" [hidden]="!(ticket && !store.commitMsg())">{{ ticket ? t('Press Tab to start with {ticket}', { ticket }) : '' }}</span>
          </div>
          <textarea id="commit-msg" rows="3" aria-describedby="ticket-hint" [placeholder]="ticket ? ticket + ' ' + t('What did you change?') : t('What did you change?')"
            [value]="store.commitMsg()" (input)="store.commitMsg.set($any($event.target).value)" (keydown)="ticketKey($event)"></textarea>
          <label class="check" id="all-row" [hidden]="!changes.length">
            <input type="checkbox" id="all-check" [checked]="allStaged()" [indeterminate]="!allStaged() && staged > 0" [disabled]="store.busyNow() || conflictCount > 0" (change)="work.toggleAll()">
            <span>{{ t('Stage all') }}</span>
          </label>
          <label class="check" id="amend-row" [hidden]="!store.feat('amend')">
            <input type="checkbox" id="amend" [checked]="!!store.amend()" [disabled]="store.busyNow() || !snap.commits.length || !!snap.operation" (change)="work.toggleAmend($any($event.target).checked)">
            <span>{{ t('Amend the last commit') }}</span>
          </label>
          <span id="amend-note" class="small warn-text" [hidden]="!(store.amend()?.pushed)">{{ t('This commit is already pushed. After amending, pushing needs a force push, which Tak asks you to confirm.') }}</span>
          <div class="row commit-row">
            <button type="button" id="commit-btn" class="btn primary" [disabled]="commitDisabled()" (click)="store.amend() ? work.amendCommit() : work.commit()">{{ commitLabel() }}</button>
            <label class="check">
              <input type="checkbox" id="push-after" [checked]="store.pushAfter()" (change)="work.setPushAfter($any($event.target).checked)">
              <span>{{ t('Push after commit') }}</span>
            </label>
          </div>
          <span id="commit-hint" class="small muted">{{ commitHint() }}</span>
        </div>
        <div class="col changes-right">
          @let file = store.file();
          @let change = store.fileChange(file);
          @let diff = store.diff();
          @let lineMode = !!change && !change.conflicted && !!diff && !diff.error && !diff.binary && !diff.truncated;
          @let view = preview.view();
          @let sel = preview.sel();
          <div class="preview-head">
            <h3>{{ t('Preview') }}</h3>
            <span id="preview-path" class="mono">{{ file || '' }}</span>
            <span id="preview-stats" class="small muted">{{ file && diff && !diff.error && !diff.binary ? '+' + diff.added + ' −' + diff.removed : '' }}</span>
            <div id="pv-view" class="segs" role="group" [attr.aria-label]="t('Which changes')" [hidden]="!change || change.conflicted">
              <button type="button" id="pv-unstaged" class="seg" [class.on]="view === 'unstaged'" [attr.aria-pressed]="view === 'unstaged'" [disabled]="!change?.unstaged" (click)="preview.setView('unstaged')">{{ t('Not staged') }}</button>
              <button type="button" id="pv-staged" class="seg" [class.on]="view === 'staged'" [attr.aria-pressed]="view === 'staged'" [disabled]="!change?.staged" (click)="preview.setView('staged')">{{ t('Staged') }}</button>
            </div>
          </div>
          <div id="pv-actions" class="row pv-actions" aria-live="polite">
            @if (lineMode && sel.size) {
              <span class="small muted">{{ t(sel.size === 1 ? '1 line chosen' : '{n} lines chosen', { n: sel.size }) }}</span>
              <button type="button" class="btn tiny primary" [disabled]="store.busyNow()" (click)="preview.lineAction(view === 'staged' ? 'unstage' : 'stage', sorted(sel))">{{ view === 'staged' ? t('Unstage lines') : t('Stage lines') }}</button>
              @if (canDiscard(change)) {
                <button type="button" class="btn tiny warn-btn" [disabled]="store.busyNow()" (click)="preview.discardLinesDialog(sorted(sel))">{{ t('Discard lines') }}</button>
              }
              <button type="button" class="link small" (click)="preview.clearLines()">{{ t('Clear') }}</button>
            }
          </div>
          @if (!file) {
            <div id="preview" class="preview mono" tabindex="0" [attr.aria-label]="t('Changes in the selected file')"><div class="empty muted">{{ t('Select a file to see its changes.') }}</div></div>
          } @else if (lineMode && diff!.lines.length) {
            <div id="preview" class="preview mono lines" tabindex="0" [attr.aria-label]="t('Changes in the selected file')">
              @for (line of diff!.lines; track $index; let i = $index) {
                @if (line.kind === 'hunk') {
                  @let lines = preview.hunkLines(diff!, i);
                  <div class="dl hunk hunk-bar">
                    <span class="grow hunk-text">{{ line.text }}</span>
                    @if (lines.length) {
                      <button type="button" class="btn tiny" [disabled]="store.busyNow()" (click)="preview.lineAction(view === 'staged' ? 'unstage' : 'stage', lines)">{{ view === 'staged' ? t('Unstage block') : t('Stage block') }}</button>
                      @if (canDiscard(change)) {
                        <button type="button" class="btn tiny warn-btn" [disabled]="store.busyNow()" (click)="preview.discardLinesDialog(lines)">{{ t('Discard block') }}</button>
                      }
                    }
                  </div>
                } @else {
                  @let isChange = line.kind === 'added' || line.kind === 'removed';
                  <div [attr.class]="'dl ' + line.kind + (sel.has(i) ? ' picked' : '')">
                    <span class="pick">@if (isChange) {<input type="checkbox" [checked]="sel.has(i)" [attr.aria-label]="t('Choose line: {text}', { text: line.text.slice(0, 60) })" (change)="preview.toggleLine(i)">}</span>
                    <span class="mark">{{ mark(line.kind) }}</span>
                    <span>{{ line.text }}</span>
                  </div>
                }
              }
            </div>
          } @else {
            <div id="preview" class="preview mono" tabindex="0" [attr.aria-label]="t('Changes in the selected file')" [takDiff]="diff"></div>
          }
        </div>
      </section>

      @let selectedBranch = selectedB();
      @let closed = store.histClosed();
      <section class="panel history" id="history" [class.closed]="closed" [attr.aria-label]="t('History')">
        <div class="panel-head">
          <div class="col tight grow">
            <h2>{{ t('History') }}</h2>
            <span id="hist-meta" class="small muted">{{ selectedBranch ? selectedBranch.name + ' · ' + meta(selectedBranch) : snap.branch ? snap.branch : t('detached HEAD') }}</span>
          </div>
          <button type="button" id="switch-btn" class="btn" [hidden]="!selectedBranch || selectedBranch.isHead" [disabled]="store.busyNow()" (click)="work.switchBranch(store.selected()!)">{{ selectedBranch ? t('Check out: {name}', { name: selectedBranch.name }) : t('Check out') }}</button>
          <button type="button" id="hist-toggle" class="btn icon" [attr.aria-expanded]="!closed" aria-controls="commit-wrap" [attr.aria-label]="toggleLabel()" [title]="toggleLabel()" (click)="store.histClosed.set(!closed)"><svg [takIcon]="closed ? 'up' : 'down'" [size]="14"></svg></button>
        </div>
        @let search = inspect.state().search;
        <div id="hist-tools" class="col tight" [hidden]="closed">
          <div class="row">
            <div class="searchbox grow">
              <svg takIcon="search"></svg>
              <input id="hist-q" type="search" autocomplete="off" spellcheck="false" [attr.aria-label]="t('Search the history')" [placeholder]="t('Search messages, authors or files')"
                [value]="search.query" (input)="inspect.setQuery($any($event.target).value)" (keydown)="searchKey($event)">
            </div>
            <select id="hist-field" [attr.aria-label]="t('Search in')" (change)="inspect.setField($any($event.target).value)">
              <option value="all" [selected]="search.field === 'all'">{{ t('Everything') }}</option>
              <option value="message" [selected]="search.field === 'message'">{{ t('Message') }}</option>
              <option value="author" [selected]="search.field === 'author'">{{ t('Author') }}</option>
              <option value="file" [selected]="search.field === 'file'">{{ t('File') }}</option>
            </select>
            <select id="hist-scope" [attr.aria-label]="t('Which branches')" (change)="inspect.setAllBranches($any($event.target).value === 'all')">
              <option value="all" [selected]="search.allBranches">{{ t('All branches') }}</option>
              <option value="head" [selected]="!search.allBranches">{{ t('Current branch only') }}</option>
            </select>
          </div>
          <div class="row">
            <span id="hist-found" class="small muted" role="status">{{ inspect.searchMeta() }}</span>
            <button type="button" id="hist-clear" class="link small" [hidden]="!search.query" (click)="inspect.clearSearch()">{{ t('Clear search') }}</button>
          </div>
        </div>
        <div id="commit-wrap" class="commit-wrap" [hidden]="closed">
          @let list = inspect.historyList();
          @let width = graphWidth(list);
          <ol id="commit-list" class="commits">
            @for (c of list; track c.id) {
              @let g = graph(c);
              <li>
                <button type="button" class="commit" [title]="t('Open commit details')" (click)="inspect.openCommit(c.id)" (contextmenu)="ui.openCtx($event, commitItems(c))">
                  <span class="graph" [style.width.px]="width">
                    <svg aria-hidden="true" [attr.width]="width" height="1">
                      @for (p of g.paths; track $index) {<svg:path [attr.d]="p.d" [attr.stroke]="p.color" stroke-width="2" fill="none" />}
                      <svg:circle [attr.cx]="g.x" cy="0" [attr.r]="g.head ? 5.5 : 4.5" [attr.fill]="g.color" stroke="var(--panel)" [attr.stroke-width]="g.head ? 0 : 1.5" />
                      @if (g.head) {<svg:circle [attr.cx]="g.x" cy="0" r="2" fill="var(--panel)" />}
                    </svg>
                  </span>
                  <span class="subject"><span>{{ c.subject }}</span>
                    @if (c.isHead) {<span class="badge head">HEAD</span>}
                    @for (b of c.branches; track $index) {<span class="badge" [class.remote]="store.isRemote(b)">{{ b }}</span>}
                    @for (tag of c.tags; track $index) {<span class="badge tag">{{ tag }}</span>}
                  </span>
                  <span class="mono id">{{ c.shortId }}</span>
                  <span class="author small" [title]="c.author">{{ c.author }}</span>
                  <span class="when small">{{ when(c.time, i18n.lang()) }}</span>
                </button>
              </li>
            } @empty {
              <li class="empty">{{ search.results ? t('No commit matches this search.') : t('This repository has no commits yet.') }}</li>
            }
          </ol>
        </div>
      </section>
    }
  `,
})
export class HistoryPage {
  protected readonly store = inject(Store);
  protected readonly nav = inject(Nav);
  protected readonly ui = inject(Ui);
  protected readonly work = inject(Work);
  protected readonly manage = inject(Manage);
  protected readonly preview = inject(Preview);
  protected readonly inspect = inject(Inspect);
  protected readonly conflicts = inject(Conflicts);
  private readonly render = inject(Render);
  protected readonly i18n = inject(I18n);
  protected readonly t = this.i18n.t;
  protected readonly when = when;
  protected readonly keyText = keyText;
  protected readonly ticketOf = ticketOf;
  protected readonly KEPT = KEPT;

  protected readonly selectedB = computed(() => this.store.snap()?.branches.find((b) => b.name === this.store.selected()) || null);

  protected readonly allStaged = computed(() => {
    const changes = this.store.snap()?.changes || [];
    return changes.length > 0 && changes.every((c) => c.staged && !c.unstaged);
  });

  protected meta(b: Parameters<typeof branchMeta>[0]): string {
    return branchMeta(b, this.t);
  }

  protected conflictsIn(changes: Change[]): number {
    return changes.filter((c) => c.conflicted).length;
  }

  protected kind(change: Change): string {
    return change.conflicted ? this.t('Conflict') : this.t(KIND[change.staged || change.unstaged || ''] || 'Modified');
  }

  protected mark(kind: string): string {
    return MARK[kind] ?? '';
  }

  protected sorted(sel: Set<number>): number[] {
    return [...sel].sort((a, b) => a - b);
  }

  protected canDiscard(change: Change | null): boolean {
    return this.preview.view() === 'unstaged' && !!change && change.unstaged !== 'untracked';
  }

  protected resolve(path: string): void {
    this.conflicts.setFile(path);
    this.nav.showPage('conflicts');
  }

  protected fileItems(change: Change) {
    return () => this.manage.fileCtxItems(change);
  }

  protected commitItems(c: Commit) {
    return () => this.manage.commitCtxItems(c);
  }

  protected commitLabel(): string {
    const push = this.store.pushAfter();
    return this.store.amend()
      ? this.t(push ? 'Amend and push' : 'Amend last commit')
      : this.t(push ? 'Commit and push' : 'Commit');
  }

  protected commitDisabled(): boolean {
    const snap = this.store.snap()!;
    const amend = this.store.amend();
    const conflicts = this.conflictsIn(snap.changes);
    return this.store.busyNow() || (!this.store.stagedCount() && !amend) || !this.store.commitMsg().trim() || conflicts > 0 || !!(amend && amend.loading);
  }

  protected commitHint(): string {
    const snap = this.store.snap()!;
    const conflicts = this.conflictsIn(snap.changes);
    if (conflicts) return this.t('Resolve {n} first.', { n: this.i18n.plural(conflicts, 'conflict', 'conflicts') });
    if (this.store.amend()) return this.store.stagedCount() ? this.t('The staged changes are added to the last commit.') : this.t('Only the message of the last commit changes.');
    return '';
  }

  protected toggleLabel(): string {
    return this.t(this.store.histClosed() ? 'Expand history' : 'Collapse history');
  }

  /// Tab in an empty commit message inserts the ticket number from the branch name.
  protected ticketKey(event: KeyboardEvent): void {
    if (event.key !== 'Tab' || event.shiftKey || event.altKey || event.ctrlKey || event.metaKey) return;
    const area = event.target as HTMLTextAreaElement;
    const ticket = ticketOf(this.store.snap()?.branch);
    if (!ticket || area.value.trim()) return;
    event.preventDefault();
    area.value = `${ticket} `;
    area.setSelectionRange(area.value.length, area.value.length);
    area.dispatchEvent(new Event('input'));
  }

  protected searchKey(event: KeyboardEvent): void {
    if (event.key === 'Escape' && this.inspect.raw.search.query) {
      event.stopPropagation();
      this.inspect.clearSearch();
    }
    if (event.key === 'Enter') this.inspect.runSearch();
  }

  protected graphWidth(commits: Commit[]): number {
    let max = 0;
    for (const c of commits) max = Math.max(max, c.lane, ...c.joins, ...c.through, ...c.parentLanes);
    return laneX(max) + 12;
  }

  /// The drawing of one row. The origin is at the middle of the row; lines run
  /// far beyond the top and bottom and are clipped by the row. This way they always
  /// connect to the rows above and below, even if a row is taller than normal.
  protected graph(commit: Commit): GraphRow {
    const far = 2000;
    const bend = 18;
    const x = laneX(commit.lane);
    const paths: { d: string; color: string }[] = [];
    for (const lane of commit.through) paths.push({ d: `M${laneX(lane)} ${-far}V${far}`, color: laneColor(lane) });
    for (const lane of commit.joins) {
      const from = laneX(lane);
      paths.push({ d: lane === commit.lane ? `M${x} ${-far}V0` : `M${from} ${-far}V${-bend}C${from} ${-bend * 0.3} ${x} ${-bend * 0.7} ${x} 0`, color: laneColor(lane) });
    }
    for (const lane of commit.parentLanes) {
      const to = laneX(lane);
      paths.push({ d: lane === commit.lane ? `M${x} 0V${far}` : `M${x} 0C${x} ${bend * 0.7} ${to} ${bend * 0.3} ${to} ${bend}V${far}`, color: laneColor(lane) });
    }
    return { paths, x, color: laneColor(commit.lane), head: commit.isHead };
  }
}
