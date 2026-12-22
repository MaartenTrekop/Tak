import { NgTemplateOutlet } from '@angular/common';
import { Component, ElementRef, computed, effect, inject, untracked } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Nav } from '../../core/nav';
import { Store } from '../../core/store';
import { Icon } from '../../shared/icon';
import { Choice, Conflicts, Part, Version } from './conflicts.service';

interface Row {
  num: string;
  text: string;
  cls: string;
  /// Index of the conflict this row belongs to, or -1.
  ci: number;
}

interface OutRow {
  src: '' | Version;
  text: string;
  cls: string;
  ci: number;
}

const VERSIONS: Version[] = ['A', 'B', 'C'];

/// One line without its line ending, as shown on screen.
function show(line: string): string {
  return line.replace(/\r?\n$/, '');
}

@Component({
  selector: 'div[takConflictsPage]',
  imports: [Icon, NgTemplateOutlet],
  template: `
    @let op = store.snap()?.operation;
    @let files = cf.files();
    @let s = cf.state();
    <section class="panel col cf-page" [attr.aria-label]="t('Conflicts')" (keydown)="keys($event)">
      <div class="panel-head">
        <button type="button" id="cf-back" class="btn" (click)="nav.showPage('history')"><svg takIcon="left" [size]="14"></svg><span>{{ t('History') }}</span></button>
        <div class="col tight grow">
          <h2 id="cf-title">{{ cf.title(op) }}</h2>
          <span id="cf-text" class="small muted">{{ files.length
            ? (store.conflictView() === 'three' ? t('Choose A, B or C per conflict, or abort; then everything is as it was.') : t('Choose per block which version stays, or abort; then everything is as it was.'))
            : op ? t('All conflicts are resolved. Finish to complete it.') : t('All conflicts are resolved. The changes are still under Stashes; throw them away there when you no longer need them.') }}</span>
        </div>
        <button type="button" id="cf-finish" class="btn primary" [hidden]="!op" [disabled]="store.busyNow() || files.length > 0" (click)="cf.finish()">{{ t('Finish') }}</button>
        <button type="button" id="cf-abort" class="btn" [hidden]="!op" [disabled]="store.busyNow()" (click)="cf.abort()">{{ t('Abort') }}</button>
      </div>
      <div class="cf-wrap">
        <ul id="cf-files" class="cf-files" [attr.aria-label]="t('Files with conflicts')">
          @for (f of files; track f) {
            <li><button type="button" class="cf-file" [class.selected]="f === s.file" [attr.aria-pressed]="f === s.file" (click)="cf.setFile(f)">
              <span class="warn-text" aria-hidden="true">!</span>
              <span class="mono grow">{{ f }}</span>
            </button></li>
          } @empty {
            <li class="empty">{{ t('No conflicts left.') }}</li>
          }
        </ul>
        <div id="cf-body" class="col cf-body" [class.fill]="store.conflictView() === 'three' && !!s.data?.threeWay && !s.editing">
          @if (s.file) {
            @if (s.error) {
              <p class="warn-text">{{ i18n.noticeText(s.error) }}</p>
            } @else if (!s.data) {
              <p class="muted">{{ t('Loading…') }}</p>
            } @else {
              @let d = s.data;
              @let names = cf.sideNames();
              @let three = store.conflictView() === 'three';
              @if (three ? !d.threeWay : !d.segments.length) {
                <div class="preview-head"><h3 class="mono">{{ d.path }}</h3></div>
                <p class="muted">{{ !d.hasOurs ? t('This file was deleted on one side ({side}) and changed on the other.', { side: names.ours })
                  : !d.hasTheirs ? t('This file was deleted on one side ({side}) and changed on the other.', { side: names.theirs })
                    : d.mixedEncoding ? t('The versions of this file have different text encodings (UTF-8 and Windows-1252). Mixing them would damage special characters, so choose a whole version.')
                    : t('This file cannot be merged line by line (for example a binary file). Choose a whole version.') }}</p>
                <ng-container *ngTemplateOutlet="whole" />
              } @else if (s.editing) {
                <div class="preview-head"><h3 class="mono">{{ d.path }}</h3></div>
                <p class="small muted">{{ t('Edit the result by hand. Remove the conflict markers before you mark it as resolved.') }}</p>
                <textarea class="mono cf-edit" rows="24" [attr.aria-label]="t('Result')" spellcheck="false" [value]="s.text" (input)="cf.setText($any($event.target).value)"></textarea>
                <div class="row">
                  <button type="button" class="btn primary" [disabled]="store.busyNow()" (click)="cf.resolve('resolve_text', { content: s.text })">{{ t('Mark as resolved') }}</button>
                  <button type="button" class="btn" [disabled]="store.busyNow()" (click)="cf.edit(false)">{{ t('Back to choosing') }}</button>
                </div>
              } @else if (!three) {
                @let chosen = chosenCount(s.sideChoices);
                <div class="preview-head"><h3 class="mono">{{ d.path }}</h3></div>
                <p class="small muted">{{ t('{n} of {m} conflicts chosen', { n: chosen, m: s.sideChoices.length }) }}</p>
                @for (seg of conflictSegments(d.segments); track $index; let index = $index) {
                  @let choice = s.sideChoices[index];
                  <div class="cf-block" [class.open]="!choice">
                    <div class="cf-sides">
                      <div class="cf-side" [class.kept]="choice === 'ours' || choice === 'both'"><div class="cf-label">{{ names.ours }} · {{ seg.oursLabel }}</div><pre class="mono">{{ seg.ours }}</pre></div>
                      <div class="cf-side" [class.kept]="choice === 'theirs' || choice === 'both'"><div class="cf-label">{{ names.theirs }} · {{ seg.theirsLabel }}</div><pre class="mono">{{ seg.theirs }}</pre></div>
                    </div>
                    <div class="row cf-choices">
                      <div class="segs" role="group" [attr.aria-label]="t('Conflict {n}', { n: index + 1 })">
                        @for (o of options(names); track o[0]) {
                          <button type="button" class="seg" [class.on]="choice === o[0]" [attr.aria-pressed]="choice === o[0]" (click)="cf.choose(index, o[0])">{{ o[1] }}</button>
                        }
                      </div>
                    </div>
                  </div>
                }
                <h3>{{ t('Result') }}</h3>
                <pre class="mono cf-result" tabindex="0">{{ cf.sideResult() }}</pre>
                <div class="row">
                  <button type="button" class="btn primary" [disabled]="store.busyNow() || chosen < s.sideChoices.length" (click)="cf.resolve('resolve_blocks', { choices: s.sideChoices })">{{ t('Mark as resolved') }}</button>
                  <button type="button" class="btn" [disabled]="store.busyNow()" (click)="cf.edit(true)">{{ t('Edit by hand') }}</button>
                  <span class="grow"></span>
                  <ng-container *ngTemplateOutlet="whole" />
                </div>
              } @else {
                @let v = view();
                @let total = cf.conflictCount();
                @let open = cf.openCount();
                <div id="cf-toolbar" class="cf-toolbar" role="toolbar" [attr.aria-label]="t('Choose per conflict')">
                  <button type="button" id="cf-prev" class="btn icon" [disabled]="!total" [attr.aria-label]="t('Previous conflict')" [title]="t('Previous conflict') + ' (Ctrl+↑)'" (click)="go(s.current - 1)"><svg takIcon="up" [size]="14"></svg></button>
                  <button type="button" id="cf-next" class="btn icon" [disabled]="!total" [attr.aria-label]="t('Next conflict')" [title]="t('Next conflict') + ' (Ctrl+↓)'" (click)="go(s.current + 1)"><svg takIcon="down" [size]="14"></svg></button>
                  <button type="button" id="cf-next-open" class="btn" [disabled]="!open && files.length < 2" (click)="nextOpen()">{{ t('Next unresolved') }}</button>
                  <span id="cf-pos" class="small muted cf-pos">{{ total ? t('Conflict {n} of {m}', { n: s.current + 1, m: total }) : t('No conflicts in this file') }}</span>
                  <span class="cf-sep" aria-hidden="true"></span>
                  @for (p of pickers(); track p.v) {
                    <button type="button" class="btn cf-pick" [id]="'cf-pick-' + p.v" [class.on]="p.on" [attr.aria-pressed]="p.on" [disabled]="!total"
                      [attr.aria-keyshortcuts]="'Control+' + p.key"
                      [title]="t('Turn {v} on or off for this conflict. With more than one, they follow in the order you click.', { v: p.v }) + ' (Ctrl+' + p.key + ')'" (click)="cf.toggle(p.v)">
                      <span class="cf-letter" [class]="'cf-letter v' + p.v" aria-hidden="true">{{ p.v }}</span>
                      <span>{{ p.label }}{{ p.order }}</span>
                    </button>
                  }
                  <span class="cf-sep" aria-hidden="true"></span>
                  <button type="button" id="cf-rest-b" class="btn" [disabled]="!open" (click)="cf.rest('B')">{{ t('Rest from B') }}</button>
                  <button type="button" id="cf-rest-c" class="btn" [disabled]="!open" (click)="cf.rest('C')">{{ t('Rest from C') }}</button>
                  <button type="button" id="cf-clear" class="btn ghost" [disabled]="open === total" (click)="cf.clearChoices()">{{ t('Clear choices') }}</button>
                </div>
                <div class="cf-three">
                  @for (pane of v.panes; track pane.v; let pi = $index) {
                    <section class="cf-pane" [attr.aria-label]="pane.v + ': ' + pane.label">
                      <div class="cf-pane-head" [class]="'cf-pane-head v' + pane.v">
                        <span class="cf-letter" [class]="'cf-letter v' + pane.v" aria-hidden="true">{{ pane.v }}</span>
                        <span class="strong">{{ pane.label }}</span>
                      </div>
                      <div class="cf-lines mono" tabindex="0" [attr.data-pane]="pi" (scroll)="sync($event)">
                        @for (r of pane.rows; track $index) {
                          <div [class]="'cf-ln ' + r.cls" [attr.data-ci]="r.ci >= 0 ? r.ci : null" (click)="r.ci >= 0 && go(r.ci)"><span class="cf-num" aria-hidden="true">{{ r.num }}</span><span class="cf-txt">{{ r.text }}</span></div>
                        }
                      </div>
                    </section>
                  }
                  <div class="cf-overview" aria-hidden="true">
                    @for (o of v.overview; track $index) {
                      <div [class]="'cf-ov ' + o.cls" [style.flex-grow]="o.size"></div>
                    }
                  </div>
                </div>
                <section class="cf-out" [attr.aria-label]="t('Result')">
                  <div class="cf-pane-head">
                    <span class="strong">{{ t('Result') }}</span>
                    <span class="mono small muted">{{ d.path }}</span>
                    <span class="grow"></span>
                    <span class="small muted">{{ t('The letter shows where each line comes from.') }}</span>
                  </div>
                  <div id="cf-result" class="cf-lines mono" tabindex="0">
                    @for (r of v.output; track $index) {
                      <div [class]="'cf-ln ' + r.cls" [attr.data-ci]="r.ci >= 0 ? r.ci : null" (click)="r.ci >= 0 && go(r.ci)"><span [class]="'cf-src v' + r.src" aria-hidden="true">{{ r.src }}</span><span class="cf-txt">{{ r.text }}</span></div>
                    }
                  </div>
                </section>
                <div class="row cf-actions">
                  <button type="button" id="cf-resolve" class="btn primary" [disabled]="store.busyNow() || open > 0" (click)="cf.resolve('resolve_text', { content: cf.result() })">{{ t('Mark as resolved') }}</button>
                  <button type="button" id="cf-edit" class="btn" [disabled]="store.busyNow()" (click)="cf.edit(true)">{{ t('Edit by hand') }}</button>
                  <span id="cf-status" class="small" [class.warn-text]="open > 0" [class.ok-text]="!open">{{ open ? t(open === 1 ? '1 conflict open' : '{n} conflicts open', { n: open }) : t('All conflicts in this file are chosen') }}</span>
                  <span class="small muted">{{ v.autoText }}</span>
                  <span class="grow"></span>
                  <ng-container *ngTemplateOutlet="whole" />
                </div>
              }
              <ng-template #whole>
                <div class="row">
                  <button type="button" class="btn" [disabled]="store.busyNow()" (click)="cf.resolve('resolve_side', { choice: 'ours' })">{{ d.hasOurs ? t('Keep {side} for the whole file', { side: names.ours }) : t('Delete the file ({side})', { side: names.ours }) }}</button>
                  <button type="button" class="btn" [disabled]="store.busyNow()" (click)="cf.resolve('resolve_side', { choice: 'theirs' })">{{ d.hasTheirs ? t('Keep {side} for the whole file', { side: names.theirs }) : t('Delete the file ({side})', { side: names.theirs }) }}</button>
                </div>
              </ng-template>
            }
          }
        </div>
      </div>
    </section>
  `,
})
export class ConflictsPage {
  protected readonly cf = inject(Conflicts);
  protected readonly store = inject(Store);
  protected readonly nav = inject(Nav);
  protected readonly i18n = inject(I18n);
  protected readonly t = this.i18n.t;
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);

  /// The three panes, the overview bar and the result, line by line.
  protected readonly view = computed(() => {
    const s = this.cf.state();
    const parts: Part[] = s.data?.threeWay || [];
    const t = this.t;
    const names = this.cf.sideNames();
    const labels: Record<Version, string> = { A: t('Common ancestor'), B: names.ours, C: names.theirs };
    const rows: Record<Version, Row[]> = { A: [], B: [], C: [] };
    const nums: Record<Version, number> = { A: 0, B: 0, C: 0 };
    const overview: { cls: string; size: number }[] = [];
    const output: OutRow[] = [];
    let ci = 0;
    let autos = 0;
    for (const p of parts) {
      const index = p.kind === 'conflict' ? ci++ : -1;
      const current = index >= 0 && index === s.current ? ' cur' : '';
      const height = Math.max(p.base.length, p.ours.length, p.theirs.length);
      for (const v of VERSIONS) {
        const lines = Conflicts.lines(p, v);
        for (let i = 0; i < height; i++) {
          const has = i < lines.length;
          let cls = 'same';
          if (p.kind !== 'same') {
            const changed = has && v !== 'A' && lines[i] !== p.base[i];
            cls = !has ? 'gap' : changed ? 'chg v' + v : p.kind === 'conflict' ? 'cf' : 'same';
          }
          if (index >= 0) cls += (s.choices[index]?.length ? ' done' : ' open') + current;
          rows[v].push({ num: has ? String(++nums[v]) : '', text: has ? show(lines[i]) : '', cls, ci: index });
        }
      }
      overview.push({ size: Math.max(height, 1), cls: p.kind === 'same' ? 'same' : p.kind === 'auto' ? 'auto' : (s.choices[index]?.length ? 'done' : 'open') + current });
      if (p.kind === 'same') {
        for (const l of p.ours) output.push({ src: '', text: show(l), cls: 'same', ci: -1 });
      } else if (p.kind === 'auto') {
        autos++;
        const src: Version = p.from === 'theirs' ? 'C' : 'B';
        for (const l of p.from === 'theirs' ? p.theirs : p.ours) output.push({ src, text: show(l), cls: 'chg v' + src, ci: -1 });
      } else {
        const picked = s.choices[index] || [];
        if (!picked.length) {
          output.push({ src: '', text: t('<Conflict: choose A, B or C>'), cls: 'unsolved' + current, ci: index });
        } else {
          let any = false;
          for (const v of picked) {
            for (const l of Conflicts.lines(p, v)) {
              any = true;
              output.push({ src: v, text: show(l), cls: 'chg v' + v + current, ci: index });
            }
          }
          if (!any) output.push({ src: '', text: t('<No lines: the chosen version is empty>'), cls: 'empty-pick' + current, ci: index });
        }
      }
    }
    return {
      panes: VERSIONS.map((v) => ({ v, label: labels[v], rows: rows[v] })),
      overview,
      output,
      autoText: autos ? t(autos === 1 ? '1 change from one side taken over automatically' : '{n} changes from one side taken over automatically', { n: autos }) : '',
    };
  });

  protected readonly pickers = computed(() => {
    const s = this.cf.state();
    const names = this.cf.sideNames();
    const picked = s.choices[s.current] || [];
    const labels: Record<Version, string> = { A: this.t('Common ancestor'), B: names.ours, C: names.theirs };
    return VERSIONS.map((v, i) => ({
      v, key: i + 1, label: labels[v], on: picked.includes(v),
      order: picked.length > 1 && picked.includes(v) ? ` (${picked.indexOf(v) + 1})` : '',
    }));
  });

  constructor() {
    // On the page: a file is always selected (as long as there are conflicts) and loaded.
    effect(() => {
      if (this.store.page() !== 'conflicts') return;
      const files = this.cf.files();
      const s = this.cf.state();
      untracked(() => {
        if (!s.file || !files.includes(s.file)) {
          const next = files[0] || null;
          if (next !== s.file) this.cf.setFile(next);
        }
        const now = this.cf.raw;
        if (now.file && !now.data && !now.error) this.cf.load();
      });
    });
    // As soon as a file is shown, jump to its first open conflict in all four editors.
    effect(() => {
      const s = this.cf.state();
      const shown = this.store.page() === 'conflicts' && this.store.conflictView() === 'three' && !!s.data?.threeWay && !s.editing;
      if (!shown) {
        this.revealedFor = null;
        return;
      }
      if (s.data === this.revealedFor) return;
      this.revealedFor = s.data;
      untracked(() => {
        this.cf.goTo(Math.max(s.choices.findIndex((c) => !c.length), 0));
        this.reveal(false);
      });
    });
  }

  private revealedFor: unknown = null;

  protected chosenCount(choices: Choice[]): number {
    return choices.filter(Boolean).length;
  }

  protected conflictSegments<T extends { kind: string }>(segments: T[]): T[] {
    return segments.filter((s) => s.kind === 'conflict');
  }

  protected options(names: { ours: string; theirs: string }): [Choice, string][] {
    return [['ours', names.ours], ['theirs', names.theirs], ['both', this.t('Both')]];
  }

  protected go(index: number): void {
    this.cf.goTo(index);
    this.reveal(true);
  }

  protected nextOpen(): void {
    const file = this.cf.raw.file;
    this.cf.nextOpen();
    // Another file is revealed when it has loaded.
    if (this.cf.raw.file === file) this.reveal(true);
  }

  /// Puts the current conflict a third from the top in the three panes and in the result.
  /// Only the first pane is scrolled; the other two follow it through `sync`.
  private reveal(smooth: boolean): void {
    setTimeout(() => requestAnimationFrame(() => {
      const current = this.cf.raw.current;
      const root = this.host.nativeElement;
      const boxes = [root.querySelector<HTMLElement>('.cf-lines[data-pane="0"]'), root.querySelector<HTMLElement>('#cf-result')];
      for (const box of boxes) {
        const row = box?.querySelector<HTMLElement>(`[data-ci="${current}"]`);
        if (!box || !row) continue;
        const top = Math.max(0, row.offsetTop - box.offsetTop - Math.round(box.clientHeight / 3));
        const calm = typeof matchMedia !== 'function' || matchMedia('(prefers-reduced-motion: reduce)').matches;
        if (typeof box.scrollTo === 'function') box.scrollTo({ top, behavior: smooth && !calm ? 'smooth' : 'auto' });
        else box.scrollTop = top;
      }
    }));
  }

  /// The three panes scroll together, like in KDiff3.
  private syncing = false;
  protected sync(event: Event): void {
    if (this.syncing) return;
    const from = event.target as HTMLElement;
    this.syncing = true;
    for (const box of Array.from(this.host.nativeElement.querySelectorAll<HTMLElement>('.cf-lines[data-pane]'))) {
      if (box !== from) {
        box.scrollTop = from.scrollTop;
        box.scrollLeft = from.scrollLeft;
      }
    }
    requestAnimationFrame(() => (this.syncing = false));
  }

  /// Ctrl+1/2/3 turns A/B/C on or off; Ctrl+↑/↓ goes to the previous or next conflict.
  protected keys(event: KeyboardEvent): void {
    const s = this.cf.raw;
    if (!(event.ctrlKey || event.metaKey) || event.altKey || s.editing || !s.data?.threeWay) return;
    const i = ['1', '2', '3'].indexOf(event.key);
    if (i >= 0) {
      event.preventDefault();
      this.cf.toggle(VERSIONS[i]);
    } else if (event.key === 'ArrowDown') {
      event.preventDefault();
      this.go(s.current + 1);
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      this.go(s.current - 1);
    }
  }
}
