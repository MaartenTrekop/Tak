import { Injectable, computed, inject, signal } from '@angular/core';

import { Prefs } from './prefs';
import { Account, Diff, Rule, RuleResult, Snapshot } from './types';

export type Page = 'history' | 'rules' | 'terminal' | 'pipelines' | 'pulls' | 'commit' | 'file' | 'conflicts' | 'cleanup';
export type Feature = 'terminal' | 'pipelines' | 'pulls' | 'rules' | 'amend';
export type MenuName = 'repo' | 'acc' | 'ctx' | 'branch' | null;

export const FEATURES: Feature[] = ['terminal', 'pipelines', 'pulls', 'rules', 'amend'];
export const FEATURE_PAGES: Partial<Record<Feature, Page>> = { terminal: 'terminal', pipelines: 'pipelines', pulls: 'pulls', rules: 'rules' };

export interface Amend {
  /** The commit that will be amended; only as long as that one is checked out. */
  id: string;
  message: string;
  pushed: boolean;
  loading: boolean;
}

/// The shared state of the UI. Every field is a signal: a component that reads it
/// re-renders when it changes.
@Injectable({ providedIn: 'root' })
export class Store {
  private readonly prefs = inject(Prefs);

  readonly repo = signal<string | null>(null); // path of the open repository
  readonly snap = signal<Snapshot | null>(null); // latest snapshot from the Rust side
  readonly selected = signal<string | null>(null); // selected branch in the left menu
  readonly pins = signal<string[]>([]);
  readonly pinDirs = signal<string[]>([]); // pinned groups per section, such as 'remote:origin|feature/team'
  readonly sideWidth = signal(Number(this.prefs.get('tak.sideWidth', 336)) || 336);
  readonly collapsed = signal<Record<string, boolean>>(this.prefs.get('tak.collapsed', {}));
  readonly histClosed = signal(false);
  readonly busy = signal<string | null>(null); // description of the action in progress
  readonly recent = signal<string[]>(this.prefs.get('tak.recent', []));
  // Extra features you switch on or off in Settings; they are on by default.
  readonly features = signal<Record<Feature, boolean>>({
    terminal: true, pipelines: true, pulls: true, rules: true, amend: true, ...this.prefs.get('tak.features', {}),
  });
  readonly account = signal<string | null>(this.prefs.get('tak.account', null)); // the active account
  readonly accounts = signal<Account[]>([]);
  readonly light = signal(this.prefs.get<string>('tak.theme', 'dark') === 'light');
  readonly menu = signal<MenuName>(null);
  // Warn before closing while the open repository has local changes or commits that are not pushed.
  readonly quitWarn = signal(this.prefs.get<boolean>('tak.quitWarn', true));
  readonly autoFetch = signal(Number(this.prefs.get('tak.autoFetch', 0)) || 0); // minutes; 0 is off
  lastFetch = Date.now();
  readonly page = signal<Page>('history');
  focused = true; // does the window have focus
  readonly file = signal<string | null>(null); // selected file in the list of local changes
  readonly diff = signal<Diff | null>(null); // the preview of that file
  readonly rules = signal<Rule[]>([]);
  readonly results = signal<Record<string, RuleResult>>({}); // latest outcome per rule
  readonly ruleSel = signal<string | null>(null);
  readonly ruleForm = signal(false);
  readonly branchMenu = signal<string | null>(null); // name of the branch whose ⋯ menu is open
  readonly amend = signal<Amend | null>(null); // set when "amend last commit" is on
  readonly commitMsg = signal(''); // the commit message
  readonly pushAfter = signal<boolean>(this.prefs.get('tak.pushAfter', false));
  // How conflicts are shown: three-way (A, B, C like KDiff3) or the two sides next to each other.
  readonly conflictView = signal<'three' | 'two'>(this.prefs.get<string>('tak.conflictView', 'three') === 'two' ? 'two' : 'three');

  readonly busyNow = computed(() => !!this.busy());
  readonly currentAccount = computed(() => this.accounts().find((a) => a.id === this.account()) || null);

  feat = (name: Feature): boolean => this.features()[name] !== false;

  stagedCount = (): number => {
    const snap = this.snap();
    return snap ? snap.changes.filter((c) => c.staged).length : 0;
  };

  isRemote = (name: string): boolean => {
    const snap = this.snap();
    return !!snap && snap.branches.some((b) => b.remote && b.name === name);
  };

  fileChange = (path: string | null) => {
    const snap = this.snap();
    return snap && path ? snap.changes.find((c) => c.path === path) || null : null;
  };
}
