import { Injectable, inject } from '@angular/core';
import { FitAddon } from '@xterm/addon-fit';
import { Terminal } from '@xterm/xterm';

import { I18n } from '../../core/i18n';
import { lazy } from '../../core/lazy';
import { Nav } from '../../core/nav';
import { Render } from '../../core/render';
import { Store } from '../../core/store';
import { Tauri } from '../../core/tauri';
import { Ui } from '../../core/ui';
import { Workspace } from '../../core/workspace';

export type Tab = 'lazygit' | 'shell';

interface Session {
  id: number | null;
  term: Terminal;
  fit: FitAddon;
  dead: boolean;
}

function decode(base64: string): Uint8Array {
  const raw = atob(base64);
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i += 1) bytes[i] = raw.charCodeAt(i);
  return bytes;
}

/// lazygit en een shell draaien aan de Rust-kant in een pseudo-terminal. Het scherm
/// toont de uitvoer met xterm.js en stuurt toetsaanslagen terug.
@Injectable({ providedIn: 'root' })
export class Terminals {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly i18n = inject(I18n);
  private readonly ui = inject(Ui);
  private readonly render = inject(Render);
  private readonly nav = lazy(Nav);
  private readonly workspace = lazy(Workspace);

  private sessions: Partial<Record<Tab, Session>> = {};
  private readonly pendingData = new Map<number, Uint8Array[]>(); // uitvoer die binnenkomt voordat het nummer van de terminal bekend is
  private readonly pendingExit = new Set<number>();

  constructor() {
    this.tauri.listen<{ id: number; data: string }>('term-data', (event) => {
      const { id, data } = event.payload;
      const bytes = decode(data);
      const session = this.byId(id);
      if (session) session.term.write(bytes);
      else this.pendingData.set(id, [...(this.pendingData.get(id) || []), bytes]);
    }).catch(() => {});
    this.tauri.listen<{ id: number }>('term-exit', (event) => {
      const session = this.byId(event.payload.id);
      if (session) this.end(session);
      else this.pendingExit.add(event.payload.id);
    }).catch(() => {});
  }

  private theme() {
    return this.store.light()
      ? { background: '#FBFBFC', foreground: '#15181E', cursor: '#15181E', selectionBackground: '#C9D6F2' }
      : { background: '#0B0D10', foreground: '#E8EAF0', cursor: '#E8EAF0', selectionBackground: '#33415C' };
  }

  applyTheme(): void {
    for (const session of Object.values(this.sessions)) {
      if (session) session.term.options.theme = this.theme();
    }
  }

  private byId(id: number): Session | undefined {
    return Object.values(this.sessions).find((x) => x && x.id === id);
  }

  private end(session: Session): void {
    if (session.dead) return;
    session.dead = true;
    session.term.write(`\r\n[${this.i18n.t('process ended')}]\r\n`);
    this.workspace().quietRefresh();
  }

  fit(tab: Tab = this.store.termTab()): void {
    const session = this.sessions[tab];
    const page = document.getElementById('page-terminal');
    if (!session || session.dead || !page || page.hidden) return;
    try {
      session.fit.fit();
    } catch {
      // Passen kan pas als het paneel zichtbaar is; de volgende keer lukt het.
    }
  }

  private async ensure(tab: Tab): Promise<void> {
    let session = this.sessions[tab];
    if (session && !session.dead) {
      this.fit(tab);
      session.term.focus();
      return;
    }
    if (session) session.term.dispose();
    const view = document.getElementById(`term-${tab}`);
    if (!view) return;
    view.replaceChildren();
    // Een terminal op window gaat voor (de rooktest zet daar een nagebootste neer).
    const w = window as unknown as { Terminal?: typeof Terminal; FitAddon?: { FitAddon: typeof FitAddon } };
    const TerminalClass = w.Terminal || Terminal;
    const FitClass = (w.FitAddon && w.FitAddon.FitAddon) || FitAddon;
    const term = new TerminalClass({
      fontFamily: "'Cascadia Mono', Consolas, ui-monospace, Menlo, monospace",
      fontSize: 13, cursorBlink: true, theme: this.theme(),
    });
    const fit = new FitClass();
    term.loadAddon(fit);
    term.open(view);
    const created: Session = { id: null, term, fit, dead: false };
    session = created;
    this.sessions[tab] = created;
    this.fit(tab);
    try {
      created.id = await this.tauri.invoke<number>('term_open', { path: this.store.repo(), program: tab, cols: term.cols, rows: term.rows });
    } catch (e) {
      created.dead = true;
      term.write(`${this.i18n.noticeText(e)}\r\n`);
      this.ui.note(this.i18n.noticeText(e), 'error');
      return;
    }
    term.onData((data) => {
      if (!created.dead) this.tauri.invoke('term_write', { id: created.id, data }).catch(() => {});
    });
    term.onResize(({ cols, rows }) => {
      if (!created.dead) this.tauri.invoke('term_resize', { id: created.id, cols, rows }).catch(() => {});
    });
    // Pas nu de vroege uitvoer tonen: de terminal kan daarin een vraag stellen
    // (bijvoorbeeld waar de cursor staat) en het antwoord moet terug kunnen.
    for (const chunk of this.pendingData.get(created.id) || []) term.write(chunk);
    this.pendingData.delete(created.id);
    if (this.pendingExit.delete(created.id)) this.end(created);
    term.focus();
  }

  show(tab: Tab): void {
    if (!this.store.repo() || !this.store.feat('terminal')) return;
    this.store.page.set('terminal');
    this.store.termTab.set(tab);
    this.nav().track();
    this.render.now();
    this.ensure(tab);
  }

  closeAll(): void {
    for (const session of Object.values(this.sessions)) {
      if (!session) continue;
      if (session.id != null && !session.dead) this.tauri.invoke('term_close', { id: session.id }).catch(() => {});
      session.dead = true;
      session.term.dispose();
    }
    this.sessions = {};
    for (const tab of ['lazygit', 'shell']) document.getElementById(`term-${tab}`)?.replaceChildren();
  }
}
