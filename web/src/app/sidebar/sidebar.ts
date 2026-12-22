import { NgTemplateOutlet } from '@angular/common';
import { Component, computed, inject } from '@angular/core';

import { I18n } from '../core/i18n';
import { Nav } from '../core/nav';
import { Store } from '../core/store';
import { Branch, Stash } from '../core/types';
import { Ui } from '../core/ui';
import { Work } from '../core/work';
import { FindService } from '../dialogs/find-dialog';
import { Manage, stashLabel } from '../dialogs/manage.service';
import { Inspect } from '../pages/inspect/inspect.service';
import { Pipelines } from '../pages/pipelines/pipelines.service';
import { Pulls } from '../pages/pulls/pulls.service';
import { RulesService } from '../pages/rules/rules.service';
import { Terminals } from '../pages/terminal/terminals.service';
import { branchMeta, remoteOf, when } from '../shared/format';
import { Icon } from '../shared/icon';
import { keyText } from '../shared/shortcuts';
import { BranchDrag } from './branch-drag';
import { TreeNode, sectionKids } from './branch-tree';

interface Group {
  key: string;
  label: string;
  count: number;
  kids: TreeNode[];
}

@Component({
  selector: 'aside[takSidebar]',
  imports: [Icon, NgTemplateOutlet],
  host: { class: 'side', '[class.rail]': 'rail()', '[attr.aria-label]': "t('Branches')" },
  template: `
    @if (rail()) {
      @let failedRuns = pipelines.state().failed;
      <button type="button" id="side-toggle" class="btn icon ghost" aria-expanded="false" [attr.aria-label]="t('Expand the sidebar')" [title]="t('Expand the sidebar') + ' (' + keyText('sidebar') + ')'" (click)="work.toggleGroup('sidebar')">
        <svg [takIcon]="PANEL"></svg>
      </button>
      <span class="rail-sep" aria-hidden="true"></span>
      <nav class="rail-nav" [attr.aria-label]="t('Pages')">
        <button type="button" id="nav-history" class="nav-item rail-btn" [class.on]="on('history')" [attr.aria-current]="on('history') ? 'page' : null" [attr.aria-label]="t('History')" [title]="t('History')" (click)="nav.showPage('history')">
          <svg [takIcon]="['c:12,12,3.5', 'M12 3v5.5', 'M12 15.5V21']"></svg>
        </button>
        @if (store.feat('rules')) {
          @let stopped = rules.stopped();
          <button type="button" id="nav-rules" class="nav-item rail-btn" [class.on]="on('rules')" [attr.aria-current]="on('rules') ? 'page' : null" [attr.aria-label]="stopped ? t('Rules') + ', ' + t('{n} stopped', { n: stopped }) : t('Rules')" [title]="stopped ? t('Rules') + ', ' + t('{n} stopped', { n: stopped }) : t('Rules')" (click)="nav.showPage('rules')">
            <svg [takIcon]="['M13 3L5 13h6l-1 8 8-10h-6z']"></svg>
            @if (stopped) {<span id="nav-rules-badge" class="rail-dot" aria-hidden="true"></span>}
          </button>
        }
        @if (store.feat('terminal')) {
          <button type="button" id="nav-terminal" class="nav-item rail-btn" [class.on]="on('terminal')" [attr.aria-current]="on('terminal') ? 'page' : null" [attr.aria-label]="t('Terminal')" [title]="t('Terminal')" (click)="terminals.show()">
            <svg [takIcon]="['M5 8l4 4-4 4', 'M12 16h7']"></svg>
          </button>
        }
        @if (store.feat('pipelines')) {
          @let runLabel = failedRuns ? t('Pipelines') + ', ' + t(failedRuns === 1 ? '{n} failed run' : '{n} failed runs', { n: failedRuns }) : t('Pipelines');
          <button type="button" id="nav-pipelines" class="nav-item rail-btn" [class.on]="on('pipelines')" [attr.aria-current]="on('pipelines') ? 'page' : null" [attr.aria-label]="runLabel" [title]="runLabel" (click)="pipelines.show()">
            <svg [takIcon]="['c:12,12,9', 'M10 8.5l5 3.5-5 3.5z']"></svg>
            @if (failedRuns) {<span id="nav-pipelines-badge" class="rail-dot" aria-hidden="true"></span>}
          </button>
        }
        @if (store.feat('pulls')) {
          @let toReview = pulls.state().toReview;
          @let prLabel = toReview ? t('Pull requests') + ', ' + t('{n} to review', { n: toReview }) : t('Pull requests');
          <button type="button" id="nav-pulls" class="nav-item rail-btn" [class.on]="on('pulls')" [attr.aria-current]="on('pulls') ? 'page' : null" [attr.aria-label]="prLabel" [title]="prLabel" (click)="pulls.show()">
            <svg [takIcon]="PR_ICON"></svg>
          </button>
        }
      </nav>
      <span class="rail-sep" aria-hidden="true"></span>
      <button type="button" id="find-open" class="btn icon" [disabled]="!store.snap()" [attr.aria-label]="t('Find remote branch…')" [title]="t('Find remote branch…') + ' (' + keyText('find') + ')'" (click)="find.open()"><svg takIcon="search"></svg></button>
      <button type="button" id="branch-new" class="btn icon" [attr.aria-label]="t('New branch')" [title]="t('New branch') + ' (' + keyText('branch') + ')'" [disabled]="store.busyNow()" (click)="manage.newBranch()"><svg takIcon="plus"></svg></button>
      @if (store.snap(); as snap) {
        <span class="rail-sep" aria-hidden="true"></span>
        @for (g of railGroups(); track g.key) {
          <button type="button" [id]="'rail-' + g.key" class="btn icon ghost rail-btn" [attr.aria-label]="g.label + ': ' + g.count + ' · ' + t('Expand the sidebar')" [title]="g.title" (click)="openAt(g.key)">
            <svg [takIcon]="g.icon"></svg>
            <span class="rail-count" aria-hidden="true">{{ g.count }}</span>
          </button>
        }
      }
    } @else {
    @let navClosed = work.isClosed('pages');
    <nav class="nav" [class.compact]="navClosed" [attr.aria-label]="t('Pages')">
      <div class="nav-top">
      <h3 class="nav-head"><button type="button" id="nav-toggle" class="group-head" [attr.aria-expanded]="!navClosed" [title]="t(navClosed ? 'Expand pages' : 'Collapse pages for more room')" (click)="work.toggleGroup('pages')">
        <svg [takIcon]="navClosed ? 'right' : 'down'" [size]="12" [strokeWidth]="2.4"></svg>
        <span>{{ t('Pages') }}</span>
        @if (navClosed) {<span class="count nav-state">{{ t('collapsed') }}</span>}
      </button></h3>
      <button type="button" id="side-toggle" class="btn icon ghost" aria-expanded="true" [attr.aria-label]="t('Minimise the sidebar to icons')" [title]="t('Minimise the sidebar to icons') + ' (' + keyText('sidebar') + ')'" (click)="work.toggleGroup('sidebar')">
        <svg [takIcon]="PANEL_MIN"></svg>
      </button>
      </div>
      <div class="nav-list">
      <button type="button" id="nav-history" class="nav-item" [attr.title]="navClosed ? t('History') : null" [class.on]="on('history')" [attr.aria-current]="on('history') ? 'page' : null" (click)="nav.showPage('history')">
        <svg [takIcon]="['c:12,12,3.5', 'M12 3v5.5', 'M12 15.5V21']"></svg>
        <span class="nav-label">{{ t('History') }}</span>
      </button>
      <button type="button" id="nav-rules" class="nav-item" [attr.title]="navClosed ? t('Rules') : null" [class.on]="on('rules')" [attr.aria-current]="on('rules') ? 'page' : null" [hidden]="!store.feat('rules')" (click)="nav.showPage('rules')">
        <svg [takIcon]="['M13 3L5 13h6l-1 8 8-10h-6z']"></svg>
        <span class="nav-label">{{ t('Rules') }}</span>
        <span id="nav-rules-badge" class="pill warn" [hidden]="!rules.stopped() || !store.feat('rules')">{{ t('{n} stopped', { n: rules.stopped() }) }}</span>
      </button>
      <button type="button" id="nav-terminal" class="nav-item" [attr.title]="navClosed ? t('Terminal') : null" [class.on]="on('terminal')" [attr.aria-current]="on('terminal') ? 'page' : null" [hidden]="!store.feat('terminal')" (click)="terminals.show()">
        <svg [takIcon]="['M5 8l4 4-4 4', 'M12 16h7']"></svg>
        <span class="nav-label">{{ t('Terminal') }}</span>
      </button>
      <button type="button" id="nav-pipelines" class="nav-item" [attr.title]="navClosed ? t('Pipelines') : null" [class.on]="on('pipelines')" [attr.aria-current]="on('pipelines') ? 'page' : null" [hidden]="!store.feat('pipelines')" (click)="pipelines.show()">
        <svg [takIcon]="['c:12,12,9', 'M10 8.5l5 3.5-5 3.5z']"></svg>
        <span class="nav-label">{{ t('Pipelines') }}</span>
        @let failed = pipelines.state().failed;
        <span id="nav-pipelines-badge" class="pill warn" [hidden]="!failed || !store.feat('pipelines')" [attr.aria-label]="t(failed === 1 ? '{n} failed run' : '{n} failed runs', { n: failed })">{{ failed }}</span>
      </button>
      <button type="button" id="nav-pulls" class="nav-item" [attr.title]="navClosed ? t('Pull requests') : null" [class.on]="on('pulls')" [attr.aria-current]="on('pulls') ? 'page' : null" [hidden]="!store.feat('pulls')" (click)="pulls.show()">
        <svg [takIcon]="PR_ICON"></svg>
        <span class="nav-label">{{ t('Pull requests') }}</span>
        @let toReview = pulls.state().toReview;
        <span id="nav-pulls-badge" class="pill info" [hidden]="!toReview || !store.feat('pulls')" [attr.aria-label]="t('{n} to review', { n: toReview })">{{ toReview }}</span>
      </button>
      </div>
    </nav>
    <div class="side-tools">
      <button type="button" id="find-open" class="btn find-open grow" [disabled]="!store.snap()" [title]="t('Find remote branch…') + ' (' + keyText('find') + ')'" (click)="find.open()">
        <svg takIcon="search"></svg>
        <span class="grow">{{ t('Find remote branch…') }}</span>
        <kbd id="find-kbd" class="small muted">{{ keyText('find').replace('+', ' ') }}</kbd>
      </button>
      <button type="button" id="branch-new" class="btn icon" [attr.aria-label]="t('New branch')" [title]="t('New branch')" [disabled]="store.busyNow()" (click)="manage.newBranch()">
        <svg takIcon="plus"></svg>
      </button>
    </div>
    <div id="branch-groups" class="groups">
      @if (store.snap()) {
        @for (g of groups(); track g.key) {
          @let closed = work.isClosed(g.key);
          <section class="group">
            <h3><button type="button" class="group-head" [attr.aria-expanded]="!closed" (click)="work.toggleGroup(g.key)">
              <svg [takIcon]="closed ? 'right' : 'down'" [size]="12" [strokeWidth]="2.4"></svg>
              <span>{{ g.label }}</span>
              <span class="count">{{ g.count }}</span>
            </button></h3>
            @if (!closed) {
              @for (n of g.kids; track $index) {<ng-container *ngTemplateOutlet="node; context: { $implicit: n }" />}
              @if (!g.count) {<div class="empty small">{{ t('No branches.') }}</div>}
            }
          </section>
        }
        @let stashesClosed = work.isClosed('stashes');
        @let stashes = store.snap()?.stashes || [];
        <section class="group">
          <h3><button type="button" class="group-head" [attr.aria-expanded]="!stashesClosed" (click)="work.toggleGroup('stashes')">
            <svg [takIcon]="stashesClosed ? 'right' : 'down'" [size]="12" [strokeWidth]="2.4"></svg>
            <span>{{ t('Stashes') }}</span>
            <span class="count">{{ stashes.length }}</span>
          </button></h3>
          @if (!stashesClosed) {
            @for (s of stashes; track s.id) {
              <div class="stash">
                <button type="button" class="stash-main" [title]="t('See what is in it')" (click)="inspect.openCommit(s.id, { stash: true })" (contextmenu)="ui.openCtx($event, stashItems(s))">
                  <span class="small">{{ label(s) }}</span>
                  <span class="small muted">{{ when(s.time, i18n.lang()) }}</span>
                </button>
                <button type="button" class="btn icon ghost" [attr.aria-label]="t('Bring back: {name}', { name: label(s) })" [title]="t('Bring back and remove from the list')" [disabled]="store.busyNow()" (click)="manage.stashPop(s)"><svg takIcon="undo"></svg></button>
                <button type="button" class="btn icon ghost" [attr.aria-label]="t('Throw away: {name}', { name: label(s) })" [title]="t('Throw away')" [disabled]="store.busyNow()" (click)="manage.stashDrop(s)"><svg takIcon="trash"></svg></button>
              </div>
            } @empty {
              <div class="empty small">{{ t('Nothing put aside.') }}</div>
            }
          }
        </section>
      }
    </div>
    }

    @if (drag.state(); as ds) {
      <div class="drag-ghost" [style.left.px]="ds.x + 14" [style.top.px]="ds.y + 10" aria-hidden="true">
        <span class="mono strong">{{ ds.source }}</span>
        @if (ds.target) {
          <span>→</span><span class="mono strong">{{ ds.target }}</span>
          <span class="small muted">{{ t('Release to update {name}', { name: ds.target }) }}</span>
        } @else {
          <span class="small muted">{{ t('Drop on a local branch to update it') }}</span>
        }
      </div>
    }

    <ng-template #node let-n>
      @switch (n.kind) {
        @case ('pinned') {
          <div class="pinned-block">@for (k of n.kids; track $index) {<ng-container *ngTemplateOutlet="node; context: { $implicit: k }" />}</div>
        }
        @case ('folder') {
          <div class="folder">
            <div class="folder-row">
              <button type="button" class="folder-head" [attr.aria-expanded]="!n.closed" [attr.title]="n.pinnable ? n.path : null" (click)="work.toggleGroup(n.key, n.closedByDefault)">
                <svg [takIcon]="n.closed ? 'right' : 'down'" [size]="12" [strokeWidth]="2.4"></svg>
                <span class="mono name grow">{{ n.name }}</span>
                <span class="count small muted">{{ n.count }}</span>
              </button>
              @if (n.pinnable) {
                <button type="button" class="pin" [class.on]="n.pinned" [attr.aria-label]="t(n.pinned ? 'Unpin group: {name}' : 'Pin group: {name}', { name: n.path })" [title]="t(n.pinned ? 'Unpin group: {name}' : 'Pin group: {name}', { name: n.path })" [attr.aria-pressed]="n.pinned" (click)="work.togglePinDir(n.scope, n.path)">
                  <svg takIcon="pin" [fill]="n.pinned ? 'currentColor' : 'none'"></svg>
                </button>
              }
            </div>
            @if (!n.closed) {
              <div class="folder-kids">@for (k of n.kids; track $index) {<ng-container *ngTemplateOutlet="node; context: { $implicit: k }" />}</div>
            }
          </div>
        }
        @case ('branch') {
          @let b = n.branch;
          @let selected = b.name === store.selected();
          @let pinned = store.pins().includes(b.name);
          <div class="branch" [class.selected]="selected" [class.head]="b.isHead" [attr.data-name]="b.name"
            [class.drop-target]="drag.isTarget(b.name)" [class.drag-source]="drag.state()?.source === b.name" (dragstart)="$event.preventDefault()">
            <button type="button" class="branch-main" [attr.aria-pressed]="selected" [title]="b.name + ' · ' + t('Double-click to check out') + ' · ' + t('Drag onto another branch to update it')"
              (pointerdown)="drag.down($event, b.name)" (contextmenu)="store.selected.set(b.name); ui.openCtx($event, branchItems(b))" (click)="store.selected.set(b.name)" (dblclick)="checkout(b)">
              <span class="col grow" style="gap:0">
                <span class="mono name">{{ n.label }}</span>
                <span class="small muted">{{ branchMeta(b) }}</span>
              </span>
              <span class="chev" aria-hidden="true">@if (selected) {<svg takIcon="right" [size]="14"></svg>}</span>
            </button>
            <button type="button" class="pin" [class.on]="pinned" [attr.aria-label]="t(pinned ? 'Unpin: {name}' : 'Pin: {name}', { name: b.name })" [title]="t(pinned ? 'Unpin: {name}' : 'Pin: {name}', { name: b.name })" [attr.aria-pressed]="pinned" (click)="work.togglePin(b.name)">
              <svg takIcon="pin" [fill]="pinned ? 'currentColor' : 'none'"></svg>
            </button>
            <button type="button" class="branch-more" [class.on]="store.branchMenu() === b.name" [attr.data-branch]="b.name" aria-haspopup="menu"
              [attr.aria-expanded]="store.branchMenu() === b.name" [attr.aria-label]="t('Actions for {name}', { name: b.name })" [title]="t('Actions')" (click)="manage.openBranchMenu(b)">
              <svg takIcon="more"></svg>
            </button>
            @if (store.branchMenu() === b.name) {
              <div class="branch-menu in" role="menu" [attr.aria-label]="t('Actions for {name}', { name: b.name })">
                @for (it of menuItems(b); track $index) {
                  @if (it) {
                    <button type="button" role="menuitem" [class]="'item' + (it[2] ? ' ' + it[2] : '')" [disabled]="store.busyNow()" (click)="ui.closeMenu(); it[1]()">{{ it[0] }}</button>
                  } @else {
                    <div class="menu-sep" role="separator"></div>
                  }
                }
              </div>
            }
          </div>
        }
      }
    </ng-template>
  `,
})
export class Sidebar {
  protected readonly store = inject(Store);
  protected readonly nav = inject(Nav);
  protected readonly ui = inject(Ui);
  protected readonly work = inject(Work);
  protected readonly manage = inject(Manage);
  protected readonly inspect = inject(Inspect);
  protected readonly rules = inject(RulesService);
  protected readonly pipelines = inject(Pipelines);
  protected readonly pulls = inject(Pulls);
  protected readonly terminals = inject(Terminals);
  protected readonly find = inject(FindService);
  protected readonly drag = inject(BranchDrag);
  protected readonly i18n = inject(I18n);
  protected readonly t = this.i18n.t;
  protected readonly keyText = keyText;
  protected readonly when = when;
  protected readonly label = stashLabel;

  protected readonly PANEL = ['M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z', 'M9 4v16'];
  protected readonly PANEL_MIN = [...this.PANEL, 'M16 10l-2 2 2 2'];
  protected readonly PR_ICON = ['c:6,6,2', 'c:6,18,2', 'c:18,18,2', 'M6 8v8', 'M18 16V9a3 3 0 0 0-3-3h-4', 'M13 4l-2 2 2 2'];

  /// Minimised to a column of icons.
  protected readonly rail = (): boolean => this.work.isClosed('sidebar');

  /// The branch sections and stashes as icons with their count; a click opens the sidebar there.
  protected readonly railGroups = computed(() => {
    const snap = this.store.snap();
    if (!snap) return [];
    this.i18n.lang();
    const t = this.t;
    const local = snap.branches.filter((b) => !b.remote).length;
    const remote = snap.branches.length - local;
    const stashes = (snap.stashes || []).length;
    return [
      { key: 'local', icon: 'branch' as const, label: t('Branches · local'), count: local, title: t('Branches · local') + ' (' + local + ') · ' + (snap.branch || 'HEAD') },
      { key: 'remote', icon: <readonly string[]>['M7 18a4 4 0 0 1-.5-8 6 6 0 0 1 11.5 1.5A3.5 3.5 0 0 1 17.5 18z'], label: t('Branches · remote'), count: remote, title: t('Branches · remote') + ' (' + remote + ')' },
      { key: 'stashes', icon: 'stash' as const, label: t('Stashes'), count: stashes, title: t('Stashes') + ' (' + stashes + ')' },
    ];
  });

  /// Opens the sidebar with that section unfolded.
  protected openAt(key: string): void {
    if (this.work.isClosed(key)) this.work.toggleGroup(key);
    this.work.toggleGroup('sidebar');
  }

  protected on(page: string): boolean {
    const current = this.store.page();
    // Commit details, file and conflicts belong to the history.
    return current === page || (page === 'history' && ['commit', 'file', 'conflicts', 'cleanup'].includes(current));
  }

  protected readonly groups = computed<Group[]>(() => {
    const snap = this.store.snap();
    if (!snap) return [];
    this.i18n.lang();
    const o = { pins: this.store.pins(), pinDirs: this.store.pinDirs(), isClosed: this.work.isClosed };
    const local = snap.branches.filter((b) => !b.remote);
    const remote = snap.branches.filter((b) => b.remote);
    // With a single remote the remote name is not repeated above it.
    const remotes = [...new Set(remote.map(remoteOf))].sort();
    const remoteKids: TreeNode[] = remotes.length === 1
      ? sectionKids(remote, `remote:${remotes[0]}`, true, o)
      : remotes.map((name) => {
        const mine = remote.filter((b) => remoteOf(b) === name);
        const closed = o.isClosed(`remote:${name}`, true);
        return {
          kind: 'folder', key: `remote:${name}`, name, path: name, count: mine.length, closed, pinned: false, pinnable: false,
          scope: `remote:${name}`, closedByDefault: true, kids: closed ? [] : sectionKids(mine, `remote:${name}`, true, o),
        };
      });
    return [
      { key: 'local', label: this.t('Branches · local'), count: local.length, kids: sectionKids(local, 'local', false, o) },
      { key: 'remote', label: this.t('Branches · remote'), count: remote.length, kids: remoteKids },
    ];
  });

  protected branchMeta(b: Branch): string {
    return branchMeta(b, this.t);
  }

  protected checkout(b: Branch): void {
    if (!b.isHead) this.work.switchBranch(b.name);
  }

  protected menuItems(b: Branch) {
    return this.manage.branchMenuItems(b).filter((it, i, all) => it || (i > 0 && all[i - 1]));
  }

  protected branchItems(b: Branch) {
    return () => this.manage.branchMenuItems(b);
  }

  protected stashItems(s: Stash) {
    return () => this.manage.stashCtxItems(s);
  }
}
