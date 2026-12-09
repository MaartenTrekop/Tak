import { Injectable, inject } from '@angular/core';

import { Cleanup } from '../pages/cleanup/cleanup.service';
import { Inspect } from '../pages/inspect/inspect.service';
import { Pipelines } from '../pages/pipelines/pipelines.service';
import { Pulls } from '../pages/pulls/pulls.service';
import { Terminals } from '../pages/terminal/terminals.service';
import { Dialogs } from '../dialogs/dialogs.service';
import { lazy } from './lazy';
import { Render } from './render';
import { FEATURE_PAGES, Feature, Page, Store } from './store';
import { Ui } from './ui';
import { Workspace } from './workspace';

interface Place {
  page: Page;
  id: string | null;
  stash: boolean;
  file: string | null;
  from: string;
}

/// Pages and back/forward. Like in a browser: every page (and every opened commit or
/// file) goes into a history. The entries live in the webview's own history
/// (history.pushState), so the mouse buttons, Alt+←/→ and whatever the webview does with them
/// all go through a single history.
@Injectable({ providedIn: 'root' })
export class Nav {
  private readonly store = inject(Store);
  private readonly ui = inject(Ui);
  private readonly render = inject(Render);
  private readonly inspect = lazy(Inspect);
  private readonly pipelines = lazy(Pipelines);
  private readonly pulls = lazy(Pulls);
  private readonly terminals = lazy(Terminals);
  private readonly cleanup = lazy(Cleanup);
  private readonly workspace = lazy(Workspace);
  private readonly dialogs = lazy(Dialogs);

  private places: Place[] = [];
  private idx = -1;
  private session = 1;
  private restoring = false;
  private popped = 0;

  constructor() {
    window.addEventListener('popstate', (event) => { this.onPopState(event); this.render.now(); });
  }

  /// Switches page. Whoever leaves the terminal then sees what changed there.
  showPage(page: Page): void {
    if (Object.values(FEATURE_PAGES).includes(page) && !this.store.feat(page as Feature)) page = 'history';
    const leavingTerminal = this.store.page() === 'terminal' && page !== 'terminal';
    if (page !== 'pipelines') this.pipelines().stopTimer();
    if (page !== 'pulls') this.pulls().stopTimer();
    this.store.page.set(page);
    this.track();
    if (leavingTerminal) this.workspace().quietRefresh();
  }

  private here(): Place {
    const insp = this.inspect().raw;
    return { page: this.store.page(), id: insp.commitId, stash: insp.isStash, file: insp.file, from: insp.fileFrom };
  }

  private samePlace(a: Place | undefined, b: Place): boolean {
    if (!a || !b || a.page !== b.page) return false;
    if (a.page === 'commit') return a.id === b.id && a.stash === b.stash;
    if (a.page === 'file') return a.file === b.file;
    return true;
  }

  private writeHistory(push: boolean): void {
    const state = { tak: this.idx, session: this.session };
    try {
      if (push) window.history.pushState(state, '');
      else window.history.replaceState(state, '');
    } catch {
      // No history available: back and forward then do nothing.
    }
  }

  /// After every page switch: a new entry in the history.
  track(): void {
    if (this.store.repo()) this.workspace().wsSave();
    const now = this.here();
    const cur = this.places[this.idx];
    if (this.restoring || this.samePlace(cur, now)) {
      if (this.idx < 0) {
        this.idx = 0;
        this.places = [now];
        this.writeHistory(false);
      } else this.places[this.idx] = now;
      return;
    }
    this.places = this.places.slice(0, this.idx + 1);
    this.places.push(now);
    this.idx = this.places.length - 1;
    this.writeHistory(this.idx > 0);
  }

  /// Another repository: a new history, with the current page as the start.
  reset(): void {
    this.session += 1;
    this.places = [];
    this.idx = -1;
  }

  start(): void {
    if (this.idx >= 0) return;
    this.places = [this.here()];
    this.idx = 0;
    this.writeHistory(false);
  }

  private goTo(place: Place): void {
    this.restoring = true;
    try {
      if (place.page === 'commit') this.inspect().openCommit(place.id!, { stash: place.stash });
      else if (place.page === 'file') this.inspect().openFile(place.file!, place.from);
      else if (place.page === 'terminal') this.terminals().show();
      else if (place.page === 'pipelines') this.pipelines().show();
      else if (place.page === 'pulls') this.pulls().show();
      else if (place.page === 'cleanup') this.showPage(this.cleanup().raw.info ? 'cleanup' : 'history');
      else this.showPage(place.page);
    } finally {
      this.restoring = false;
    }
  }

  private onPopState(event: PopStateEvent): void {
    const st = event.state as { tak: number; session: number } | null;
    this.popped = Date.now();
    if (!st || st.session !== this.session || !this.places[st.tak] || !this.store.snap()) return;
    this.ui.closeMenu();
    if (document.querySelector('#act-dialog[open]')) this.dialogs().close();
    this.idx = st.tak;
    this.goTo(this.places[this.idx]);
  }

  /// Back or forward. If the webview already does it itself (mouse buttons or Alt+arrow),
  /// a popstate arrives shortly and Tak does nothing extra.
  private step(dir: number): void {
    const asked = Date.now();
    setTimeout(() => {
      if (this.popped >= asked) return;
      if (dir < 0 && this.idx > 0) window.history.back();
      else if (dir > 0 && this.idx < this.places.length - 1) window.history.forward();
    }, 120);
  }

  back(): void {
    this.step(-1);
  }

  forward(): void {
    this.step(1);
  }
}
