import { Component, ElementRef, afterNextRender, effect, inject, viewChild } from '@angular/core';

import { Found } from './core/found';
import { I18n } from './core/i18n';
import { Nav } from './core/nav';
import { Prefs } from './core/prefs';
import { Render } from './core/render';
import { Store } from './core/store';
import { Ui } from './core/ui';
import { SIDE_MAX, SIDE_MIN, Work } from './core/work';
import { Workspace } from './core/workspace';
import { AccountsDialog } from './dialogs/accounts-dialog';
import { ActDialog } from './dialogs/act-dialog';
import { CloneDialog } from './dialogs/clone-dialog';
import { CloneService } from './dialogs/clone.service';
import { FindDialog, FindService } from './dialogs/find-dialog';
import { KeysDialog, KeysDialogService } from './dialogs/keys-dialog';
import { Manage } from './dialogs/manage.service';
import { SettingsDialog } from './dialogs/settings-dialog';
import { CleanupPage } from './pages/cleanup/cleanup-page';
import { ConflictsPage } from './pages/conflicts/conflicts-page';
import { HistoryPage } from './pages/history/history-page';
import { CommitPage } from './pages/inspect/commit-page';
import { FilePage } from './pages/inspect/file-page';
import { Inspect } from './pages/inspect/inspect.service';
import { PipelinesPage } from './pages/pipelines/pipelines-page';
import { RulesPage } from './pages/rules/rules-page';
import { TerminalPage } from './pages/terminal/terminal-page';
import { FoundList } from './shared/found-list';
import { typing } from './shared/format';
import { Icon } from './shared/icon';
import { RecentItems } from './shared/recent-list';
import { PLATFORM } from './shared/shortcuts';
import { Sidebar } from './sidebar/sidebar';
import { TopBar } from './top-bar/top-bar';

@Component({
  selector: 'app-root',
  imports: [
    Icon, TopBar, Sidebar, FoundList, RecentItems, HistoryPage, RulesPage, TerminalPage, CommitPage, FilePage,
    ConflictsPage, CleanupPage, PipelinesPage, AccountsDialog, FindDialog, KeysDialog, CloneDialog, SettingsDialog, ActDialog,
  ],
  host: { style: 'display: contents' },
  template: `
    @let snap = store.snap();
    @let page = store.page();
    <div id="app" [class]="store.light() ? 'tak light' : 'tak'">
      <header takTopBar></header>

      <section id="welcome" class="welcome" [hidden]="!!snap">
        <div class="panel welcome-card">
          <h2>{{ t('Open a repository') }}</h2>
          <p class="muted">{{ t('Choose the folder of a git repository. Tak only reads; nothing changes until you do something yourself.') }}</p>
          <div class="row">
            <button type="button" id="welcome-open" class="btn primary" [disabled]="store.busyNow()" (click)="workspace.pickRepo()">{{ t('Open folder…') }}</button>
            <button type="button" id="welcome-clone" class="btn" [disabled]="store.busyNow()" (click)="clone.open()">{{ t('Clone…') }}</button>
          </div>
          <div id="welcome-recent" class="menu-list">
            @if (store.recent().length) {
              <div class="menu-title">{{ store.account() ? t('Repositories of {id}', { id: store.account() }) : t('Recently opened') }}</div>
              <tak-recent-items />
            }
          </div>
          <div id="welcome-found" class="found" takFound="welcome"></div>
        </div>
      </section>

      <div id="work" class="body" [hidden]="!snap" [style.--side-w.px]="store.sideWidth()">
        <aside takSidebar></aside>
        <div #resizer id="side-resize" class="resizer" role="separator" aria-orientation="vertical" tabindex="0" aria-controls="branch-groups"
          [attr.aria-valuemin]="sideMin" [attr.aria-valuemax]="sideMax" [attr.aria-valuenow]="store.sideWidth()"
          [attr.aria-label]="t('Resize the branch list')" [title]="t('Resize the branch list')"
          (pointerdown)="dragStart($event)" (pointermove)="dragMove($event)" (pointerup)="dragEnd()" (pointercancel)="dragEnd()"
          (dblclick)="work.setSideWidth(336)" (keydown)="resizeKey($event)"></div>

        <main class="main">
          <div id="page-history" class="page" [hidden]="page !== 'history'" takHistoryPage></div>
          <div id="page-rules" class="page" [hidden]="page !== 'rules'" takRulesPage></div>
          <div id="page-terminal" class="page" [hidden]="page !== 'terminal'" takTerminalPage></div>
          <div id="page-commit" class="page" [hidden]="page !== 'commit'" takCommitPage></div>
          <div id="page-file" class="page" [hidden]="page !== 'file'" takFilePage></div>
          <div id="page-conflicts" class="page" [hidden]="page !== 'conflicts'" takConflictsPage></div>
          <div id="page-cleanup" class="page" [hidden]="page !== 'cleanup'" takCleanupPage></div>
          <div id="page-pipelines" class="page" [hidden]="page !== 'pipelines'" takPipelinesPage></div>
        </main>
      </div>

      @let toast = ui.toast();
      <div id="toast" [class]="'toast in ' + (toast?.kind || '')" [attr.role]="toast?.kind === 'error' ? 'alert' : 'status'" [hidden]="!toast">
        <span id="toast-icon" class="toast-icon">@if (toast) {<svg [takIcon]="toast.kind === 'error' ? 'warn' : toast.kind === 'ok' ? 'okCircle' : 'info'" [size]="18"></svg>}</span>
        <span id="toast-text" class="grow">{{ toast?.text }}</span>
        <button type="button" id="toast-action" class="btn small-btn" [hidden]="!toast?.action" (click)="toast?.action?.run()">{{ toast?.action?.label }}</button>
        <button type="button" id="toast-close" class="btn icon small-icon" [attr.aria-label]="t('Close message')" (click)="ui.hideNote()"><svg takIcon="x" [size]="14"></svg></button>
      </div>

      <tak-accounts-dialog />
      <tak-find-dialog />
      <tak-keys-dialog />
      <tak-clone-dialog />
      <tak-settings-dialog />
      <tak-act-dialog />

      @let ctx = ui.ctx();
      <div #ctxMenu id="ctx-menu" class="ctx-menu in" role="menu" [hidden]="store.menu() !== 'ctx'" (keydown)="ctxKeys($event)">
        @if (ctx && store.menu() === 'ctx') {
          @for (it of ctx.items; track $index) {
            @if (it) {
              <button type="button" role="menuitem" [class]="'item' + (it[2] ? ' ' + it[2] : '')" [disabled]="!!it[3]" (click)="ui.closeMenu(); it[1]()">{{ it[0] }}</button>
            } @else {
              <div class="menu-sep" role="separator"></div>
            }
          }
        }
      </div>

      <div id="repo-menu" class="menu repo-pop" role="dialog" aria-labelledby="repo-pop-title" [hidden]="store.menu() !== 'repo'">
        <div class="dialog-head">
          <h2 id="repo-pop-title">{{ t('Open a repository') }}</h2>
          <button type="button" id="repo-close" class="btn icon" [attr.aria-label]="t('Close')" (click)="ui.closeMenu()"><svg takIcon="x" [size]="14"></svg></button>
        </div>
        <div class="repo-cols">
          <div class="col tight">
            <div class="menu-title">{{ t('Recently opened') }}</div>
            <div id="recent-list" class="menu-list"><tak-recent-items /></div>
          </div>
          @if (store.menu() === 'repo') {<div id="repo-found" class="found" takFound="menu"></div>} @else {<div id="repo-found" class="found"></div>}
        </div>
        <div class="menu-foot">
          <button type="button" id="clone-open" class="btn grow" (click)="clone.open()">{{ t('Clone…') }}</button>
          <button type="button" id="open-folder" class="btn grow" (click)="workspace.pickRepo()">{{ t('Open folder…') }}</button>
        </div>
        <div class="menu-foot">
          <button type="button" id="remotes-open" class="btn grow" [disabled]="!snap" (click)="manage.openRemotes()">{{ t('Remotes…') }}</button>
        </div>
      </div>

      <button type="button" id="backdrop" class="bd" [class.dim]="store.menu() === 'repo'" [attr.aria-label]="t('Close menu')" [hidden]="!store.menu()" (click)="ui.closeMenu()" (contextmenu)="ui.closeMenu()"></button>
    </div>
  `,
})
export class App {
  protected readonly store = inject(Store);
  protected readonly ui = inject(Ui);
  protected readonly work = inject(Work);
  protected readonly workspace = inject(Workspace);
  protected readonly manage = inject(Manage);
  protected readonly clone = inject(CloneService);
  private readonly nav = inject(Nav);
  private readonly prefs = inject(Prefs);
  private readonly render = inject(Render);
  private readonly inspect = inject(Inspect);
  private readonly find = inject(FindService);
  private readonly keys = inject(KeysDialogService);
  private readonly i18n = inject(I18n);
  protected readonly t = this.i18n.t;
  protected readonly sideMin = SIDE_MIN;
  protected readonly sideMax = SIDE_MAX;

  private readonly resizer = viewChild.required<ElementRef<HTMLElement>>('resizer');
  private readonly ctxMenu = viewChild.required<ElementRef<HTMLElement>>('ctxMenu');
  private drag: { x: number; width: number } | null = null;

  constructor() {
    inject(Found);
    document.documentElement.lang = this.i18n.lang();

    // Na elke handeling meteen bijtekenen, zodat wat erna komt (de focus, een test) het nieuwe scherm ziet.
    for (const type of ['click', 'dblclick', 'input', 'change', 'keydown', 'submit', 'contextmenu', 'pointerdown', 'pointerup', 'dragend', 'drop', 'focusout']) {
      document.addEventListener(type, () => this.render.now());
    }

    // Het rechtermuismenu: binnen het venster houden en de focus op het eerste item.
    effect(() => {
      const ctx = this.ui.ctx();
      if (!ctx || this.store.menu() !== 'ctx') return;
      queueMicrotask(() => {
        const menu = this.ctxMenu().nativeElement;
        const w = menu.offsetWidth || 260;
        const hgt = menu.offsetHeight || 200;
        menu.style.left = `${Math.max(8, Math.min(ctx.x, window.innerWidth - w - 8))}px`;
        menu.style.top = `${Math.max(8, Math.min(ctx.y, window.innerHeight - hgt - 8))}px`;
        const first = menu.querySelector<HTMLElement>('button:not(:disabled)');
        if (first) first.focus();
      });
    });

    document.addEventListener('keydown', (event) => this.shortcut(event));
    // Muisknoppen 4 en 5 (terug en vooruit). Bij het indrukken alleen tegenhouden, zodat de
    // webview zelf niet gaat navigeren; bij het loslaten de stap zetten.
    window.addEventListener('mousedown', (event) => { if (event.button === 3 || event.button === 4) event.preventDefault(); });
    window.addEventListener('mouseup', (event) => {
      if (event.button === 3) { event.preventDefault(); this.nav.back(); } else if (event.button === 4) { event.preventDefault(); this.nav.forward(); }
    });
    // Het standaardmenu van de webview heeft hier niets te zoeken, behalve in tekstvelden (knippen en plakken).
    document.addEventListener('contextmenu', (event) => { if (!typing(event.target)) event.preventDefault(); });
    // Terug in het venster: opnieuw lezen, want er kan buiten Tak iets veranderd zijn.
    window.addEventListener('focus', () => this.workspace.quietRefresh());
    // Eens per minuut kijken of het tijd is om op te halen. De gebeurtenis maakt het testbaar.
    window.addEventListener('tak:tick', () => this.work.autoFetchTick());
    setInterval(() => window.dispatchEvent(new window.Event('tak:tick')), 60000);
    window.addEventListener('beforeunload', () => { if (this.store.repo()) this.workspace.wsSave(); });

    afterNextRender(() => this.start());
  }

  private async start(): Promise<void> {
    await this.workspace.loadAccounts();
    const account = this.store.account();
    const start = account ? this.workspace.wsLoad(account) : { repo: this.prefs.get<string | null>('tak.repo', null) };
    if (start.repo) await this.workspace.openRepo(start.repo, { restore: account ? (start as ReturnType<Workspace['wsLoad']>) : undefined });
  }

  // ---------- De rand van de branchlijst ----------

  protected dragStart(event: PointerEvent): void {
    const el = this.resizer().nativeElement;
    this.drag = { x: event.clientX, width: this.store.sideWidth() };
    if (el.setPointerCapture) el.setPointerCapture(event.pointerId);
    el.classList.add('on');
    event.preventDefault();
  }

  protected dragMove(event: PointerEvent): void {
    if (this.drag) this.work.setSideWidth(this.drag.width + event.clientX - this.drag.x, false);
  }

  protected dragEnd(): void {
    if (!this.drag) return;
    this.drag = null;
    this.resizer().nativeElement.classList.remove('on');
    this.work.setSideWidth(this.store.sideWidth());
  }

  protected resizeKey(event: KeyboardEvent): void {
    const step = ({ ArrowLeft: -16, ArrowRight: 16 } as Record<string, number>)[event.key];
    if (step) this.work.setSideWidth(this.store.sideWidth() + step);
    else if (event.key === 'Home') this.work.setSideWidth(SIDE_MIN);
    else if (event.key === 'End') this.work.setSideWidth(SIDE_MAX);
    else return;
    event.preventDefault();
  }

  // ---------- Toetsen ----------

  protected ctxKeys(event: KeyboardEvent): void {
    const items = [...this.ctxMenu().nativeElement.querySelectorAll<HTMLElement>('button:not(:disabled)')];
    const i = items.indexOf(document.activeElement as HTMLElement);
    const step = ({ ArrowDown: 1, ArrowUp: -1 } as Record<string, number>)[event.key];
    if (step) {
      event.preventDefault();
      items[(i + step + items.length) % items.length].focus();
    } else if (event.key === 'Home' || event.key === 'End') {
      event.preventDefault();
      items[event.key === 'Home' ? 0 : items.length - 1].focus();
    } else if (event.key === 'Tab') {
      event.preventDefault();
      this.ui.closeMenu();
    }
  }

  private shortcut(event: KeyboardEvent): void {
    const s = this.store;
    if (event.key === 'Escape' && s.menu()) this.ui.closeMenu();
    // Op de Terminal-pagina horen de toetsen bij lazygit of de shell.
    if (s.page() === 'terminal' || document.querySelector('dialog[open]')) return;
    const mod = event.ctrlKey || event.metaKey;
    const key = (event.key || '').toLowerCase();
    let run: (() => void) | null = null;
    if (mod && !event.shiftKey && !event.altKey && key === 'k') run = () => this.find.open();
    else if (mod && !event.shiftKey && !event.altKey && key === 'f') {
      run = () => {
        if (!s.snap()) return;
        if (s.page() !== 'history') this.nav.showPage('history');
        if (s.histClosed()) s.histClosed.set(false);
        this.render.focus('hist-q', true);
      };
    } else if (mod && event.shiftKey && !event.altKey && key === 'f') run = () => { if (s.repo()) this.work.fetchAll(); };
    else if (mod && event.shiftKey && !event.altKey && key === 'p') {
      run = () => {
        const snap = s.snap();
        if (!snap) return;
        if (!snap.upstream) this.ui.note(this.t('This branch has no upstream'), 'info');
        else this.work.pull();
      };
    } else if (event.altKey && !mod && !event.shiftKey && (event.key === 'ArrowLeft' || event.key === 'ArrowRight') && !typing(event.target)) {
      run = event.key === 'ArrowLeft' ? () => this.nav.back() : () => this.nav.forward();
    } else if (PLATFORM === 'mac' && event.metaKey && !event.shiftKey && !event.altKey && (event.key === '[' || event.key === ']')) {
      run = event.key === '[' ? () => this.nav.back() : () => this.nav.forward();
    } else if (mod && !event.shiftKey && !event.altKey && key === 'b') run = () => this.manage.newBranch();
    else if (mod && event.shiftKey && !event.altKey && key === 's') run = () => this.manage.stashDialog();
    else if (!mod && !event.altKey && event.key === '?' && !typing(event.target)) run = () => this.keys.open();
    if (!run) return;
    event.preventDefault();
    run();
  }
}
