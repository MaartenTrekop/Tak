import { Component, computed, inject } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Store } from '../../core/store';
import { Check } from '../../dialogs/dialogs.service';
import { Icon, IconName } from '../../shared/icon';
import { Cleanup, RB_ACTIONS, RbRow, subjectLine } from './cleanup.service';

const CHECK_ICON: Record<string, IconName> = { ok: 'check', warn: 'warn', bad: 'x', wait: 'info' };

@Component({
  selector: 'div[takCleanupPage]',
  imports: [Icon],
  template: `
    @let rb = svc.state();
    @if (rb.info; as info) {
      @let pv = rb.preview;
      @let changed = !!pv?.changed;
      @let oldest = info.commits[info.commits.length - 1];
      <section class="panel rb-head" [attr.aria-label]="t('Clean up commits')">
        <div class="col tight grow">
          <h2 id="rb-title">{{ t('Clean up commits on {branch}', { branch: info.branch }) }}</h2>
          <span id="rb-sub" class="small muted">{{ sub() }}</span>
        </div>
        <button type="button" id="rb-cancel" class="btn" [disabled]="store.busyNow()" (click)="svc.cancel()">{{ t('Cancel') }}</button>
        <button type="button" id="rb-reset" class="btn" [disabled]="store.busyNow()" (click)="svc.resetPlan()">{{ t('Back to how it was') }}</button>
        <button type="button" id="rb-go" class="btn primary" [disabled]="store.busyNow() || !pv || !changed || info.dirty || rb.loading" (click)="svc.apply()">{{ changed ? t('Rewrite ({n} → {m} commits)', { n: info.commits.length, m: pv!.result.length }) : t('Rewrite') }}</button>
      </section>
      <div class="rb-wrap">
        <section class="panel col rb-plan" [attr.aria-label]="t('Commits')">
          <div class="col tight">
            <h3>{{ t('What happens to each commit') }}</h3>
            <span class="small muted">{{ t('Squash and Fixup add a commit to the commit below it (the older one). Drag a commit, use the arrows, or Alt+↑/↓ to change the order.') }}</span>
          </div>
          @let into = svc.groups();
          <ol id="rb-list" class="rb-list" [attr.aria-label]="t('Commits, newest on top')">
            @for (r of rb.plan; track r.id; let i = $index) {
              @let c = svc.commit(r.id)!;
              @let lowest = i === rb.plan.length - 1;
              @let target = into[r.id] ? svc.commit(into[r.id]) : null;
              <li [attr.class]="'rb-row ' + r.action + (over === i ? ' over' : '')" draggable="true"
                (dragstart)="dragStart($event, i, c.shortId)" (dragover)="dragOver($event, i)" (dragleave)="over = null"
                (drop)="dropAt($event, i)" (dragend)="dragEnd()">
                <div class="row rb-top">
                  <button type="button" class="rb-handle" [attr.aria-label]="t('Move {id} with Alt+Up or Alt+Down', { id: c.shortId })" [title]="t('Drag to move, or Alt+↑/↓')" (keydown)="handleKey($event, i)"><svg takIcon="grip"></svg></button>
                  <span class="mono small muted">{{ c.shortId }}</span>
                  <span class="grow rb-subject">{{ r.action === 'reword' && r.message != null ? subjectLine(r.message) : c.subject }}</span>
                  @if (c.pushed) {<span class="small muted">{{ t('pushed') }}</span>}
                  <button type="button" class="btn icon ghost rb-up" [attr.aria-label]="t('Move up: {subject}', { subject: c.subject })" [disabled]="i === 0" (click)="svc.move(i, -1)"><svg takIcon="up" [size]="14"></svg></button>
                  <button type="button" class="btn icon ghost rb-down" [attr.aria-label]="t('Move down: {subject}', { subject: c.subject })" [disabled]="lowest" (click)="svc.move(i, 1)"><svg takIcon="down" [size]="14"></svg></button>
                </div>
                <div class="segs rb-acts" role="group" [attr.aria-label]="t('What happens to {id}', { id: c.shortId })">
                  @for (a of actions; track a[0]) {
                    @let off = (a[0] === 'squash' || a[0] === 'fixup') && lowest;
                    <button type="button" class="seg" [class.on]="r.action === a[0]" [class.drop]="a[0] === 'drop'" [attr.aria-pressed]="r.action === a[0]" [disabled]="off"
                      [title]="off ? t('The lowest commit has no commit below it to join') : t(a[2])" (click)="svc.setAction(r, a[0])">{{ t(a[1]) }}</button>
                  }
                </div>
                @if (r.action === 'reword') {
                  <div class="field">
                    <span class="small muted" aria-hidden="true">{{ t('New message') }}</span>
                    <textarea class="rb-message" [rows]="rows(r.message ?? c.message)" [attr.aria-label]="t('New message')" [value]="r.message ?? c.message" (input)="svc.setMessage(r, $any($event.target).value)"></textarea>
                  </div>
                }
                @if (target) {
                  <span class="small muted">{{ r.action === 'fixup'
                    ? t('Joins {id} “{subject}”; this message is dropped.', { id: target.shortId, subject: target.subject })
                    : t('Joins {id} “{subject}”; the messages are combined.', { id: target.shortId, subject: target.subject }) }}</span>
                }
              </li>
            }
          </ol>
          <span id="rb-base" class="small muted">{{ t('The commit below {id} “{subject}” and everything older stays as it is.', { id: oldest.shortId, subject: oldest.subject }) }}</span>
        </section>
        <section class="panel col rb-side" [attr.aria-label]="t('Result')" aria-live="polite">
          <h3>{{ t('Result') }}</h3>
          <ol id="rb-result" class="rb-result" [attr.aria-label]="t('Commits after rewriting')">
            @if (!pv) {
              <li class="muted small">{{ rb.error ? i18n.noticeText(rb.error) : t('Working out the result…') }}</li>
            } @else {
              @for (r of pv.result; track $index) {
                <li class="rb-res"><span>{{ r.subject }}</span><span class="small muted">{{ r.ids.length > 1 ? t('together with {ids}', { ids: shortIds(r.ids.slice(1)).join(', ') }) : svc.commit(r.ids[0])?.shortId }}</span></li>
              }
            }
          </ol>
          <div id="rb-msg" class="col">
            @for (r of squashed(); track r.ids[0]) {
              @let label = t('Message of the combined commit ({ids})', { ids: shortIds(r.ids).join(' + ') });
              <div class="field">
                <span class="small muted" aria-hidden="true">{{ label }}</span>
                <textarea class="rb-message" [rows]="rows(rb.groupMsg[r.ids[0]] ?? r.message)" [attr.aria-label]="label" [value]="rb.groupMsg[r.ids[0]] ?? r.message" (input)="svc.setGroupMessage(r.ids[0], $any($event.target).value)"></textarea>
              </div>
            }
          </div>
          <h3>{{ t('Checks') }}</h3>
          <div id="rb-checks">
            <ul class="checks">
              @for (c of checks(); track $index) {
                @if (c) {
                  <li [class]="c[0]">
                    <span class="check-icon" aria-hidden="true"><svg [takIcon]="checkIcon[c[0]]"></svg></span>
                    <span class="col tight"><span>{{ c[1] }}</span>@if (c[2]) {<span class="small muted">{{ c[2] }}</span>}</span>
                  </li>
                }
              }
            </ul>
          </div>
        </section>
      </div>
    }
  `,
})
export class CleanupPage {
  protected readonly svc = inject(Cleanup);
  protected readonly store = inject(Store);
  protected readonly i18n = inject(I18n);
  protected readonly t = this.i18n.t;
  protected readonly actions = RB_ACTIONS;
  protected readonly subjectLine = subjectLine;
  protected readonly checkIcon = CHECK_ICON;
  protected over: number | null = null;

  protected sub(): string {
    const t = this.t;
    const info = this.svc.state().info!;
    const fixups = info.commits.filter((c) => c.fixupOf).length;
    return [
      t(info.commits.length === 1 ? '1 commit' : '{n} commits', { n: info.commits.length }),
      t('newest on top, as in the history'),
      fixups ? t('fixup commits are already placed on their commit') : null,
    ].filter(Boolean).join(' · ');
  }

  protected rows(value: string): number {
    return Math.min(6, Math.max(2, value.split('\n').length));
  }

  protected shortIds(ids: string[]): string[] {
    return ids.map((id) => this.svc.commit(id)?.shortId || '');
  }

  protected readonly squashed = computed(() => {
    const rb = this.svc.state();
    const pv = rb.preview;
    const isSquash = (id: string) => (rb.plan.find((x) => x.id === id) || ({} as RbRow)).action === 'squash';
    return pv ? pv.result.filter((r) => r.ids.slice(1).some(isSquash)) : [];
  });

  protected checks(): Check[] {
    const t = this.t;
    const rb = this.svc.state();
    const info = rb.info!;
    const pv = rb.preview;
    const items: Check[] = [info.dirty ? ['bad', t('You have local changes'), t('Commit or put them aside first.')] : ['ok', t('The working tree is clean')]];
    if (!pv) items.push(['wait', rb.error ? this.i18n.noticeText(rb.error) : t('Checking…')]);
    else {
      if (pv.conflictAt) {
        const c = this.svc.commit(pv.conflictAt)!;
        items.push(['warn', t('A conflict is expected at {id} “{subject}”', { id: c.shortId, subject: c.subject }), `${pv.conflictFiles.join(', ')} — ${t('Tak stops there and you resolve it on the Conflicts page.')}`]);
      } else items.push(['ok', t('No conflicts expected'), t('Tak played the rewrite through first without changing anything.')]);
      items.push(pv.sameFiles
        ? ['ok', t('The files end up exactly as they are now'), t('Only the commits themselves change.')]
        : ['warn', t('The files end up different from now'), t('Because commits are dropped.')]);
      items.push(pv.rewritesPushed
        ? ['warn', t('Pushed commits are rewritten'), t('The next push then needs a force push with lease, which Tak asks you to confirm.')]
        : ['ok', t('Only commits that are not pushed change')]);
      if (!pv.conflictAt) items.push(['ok', t('Can be undone'), t('Right after rewriting, Undo in the message puts the old version back.')]);
    }
    return items;
  }

  protected handleKey(e: KeyboardEvent, i: number): void {
    if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
      e.preventDefault();
      e.stopPropagation();
      this.svc.move(i, e.key === 'ArrowUp' ? -1 : 1);
    }
  }

  protected dragStart(e: DragEvent, i: number, shortId: string): void {
    this.svc.raw.drag = i;
    if (e.dataTransfer) {
      e.dataTransfer.effectAllowed = 'move';
      e.dataTransfer.setData('text/plain', shortId);
    }
  }

  protected dragOver(e: DragEvent, i: number): void {
    if (this.svc.raw.drag !== null) {
      e.preventDefault();
      this.over = i;
    }
  }

  protected dropAt(e: DragEvent, i: number): void {
    e.preventDefault();
    this.over = null;
    this.svc.drop(this.svc.raw.drag, i);
  }

  protected dragEnd(): void {
    this.svc.raw.drag = null;
    this.over = null;
    this.svc.touch();
  }
}
