import { Injectable, computed, inject, signal } from '@angular/core';

import { Prefs } from './prefs';
import { Account, Diff, Rule, RuleResult, Snapshot } from './types';

export type Page = 'history' | 'rules' | 'terminal' | 'pipelines' | 'commit' | 'file' | 'conflicts' | 'cleanup';
export type Feature = 'terminal' | 'pipelines' | 'rules' | 'amend';
export type MenuName = 'repo' | 'acc' | 'ctx' | 'branch' | null;

export const FEATURES: Feature[] = ['terminal', 'pipelines', 'rules', 'amend'];
export const FEATURE_PAGES: Partial<Record<Feature, Page>> = { terminal: 'terminal', pipelines: 'pipelines', rules: 'rules' };

export interface Amend {
  message: string;
  pushed: boolean;
  loading: boolean;
}

/// De gedeelde stand van het scherm. Elk veld is een signal: een component die het leest,
/// tekent opnieuw als het verandert.
@Injectable({ providedIn: 'root' })
export class Store {
  private readonly prefs = inject(Prefs);

  readonly repo = signal<string | null>(null); // pad van de geopende repository
  readonly snap = signal<Snapshot | null>(null); // laatste momentopname van de Rust-kant
  readonly selected = signal<string | null>(null); // geselecteerde branch in het menu links
  readonly pins = signal<string[]>([]);
  readonly pinDirs = signal<string[]>([]); // vastgepinde groepen per sectie, zoals 'remote:origin|feature/team'
  readonly sideWidth = signal(Number(this.prefs.get('tak.sideWidth', 336)) || 336);
  readonly collapsed = signal<Record<string, boolean>>(this.prefs.get('tak.collapsed', {}));
  readonly histClosed = signal(false);
  readonly busy = signal<string | null>(null); // omschrijving van de actie die loopt
  readonly recent = signal<string[]>(this.prefs.get('tak.recent', []));
  // Extra onderdelen die je in Settings aan of uit zet; standaard staan ze aan.
  readonly features = signal<Record<Feature, boolean>>({
    terminal: true, pipelines: true, rules: true, amend: true, ...this.prefs.get('tak.features', {}),
  });
  readonly account = signal<string | null>(this.prefs.get('tak.account', null)); // het actieve account
  readonly accounts = signal<Account[]>([]);
  readonly light = signal(this.prefs.get<string>('tak.theme', 'dark') === 'light');
  readonly menu = signal<MenuName>(null);
  readonly autoFetch = signal(Number(this.prefs.get('tak.autoFetch', 0)) || 0); // minuten; 0 is uit
  lastFetch = Date.now();
  readonly page = signal<Page>('history');
  focused = true; // heeft het venster de focus
  readonly file = signal<string | null>(null); // geselecteerd bestand in de lijst met lokale wijzigingen
  readonly diff = signal<Diff | null>(null); // het voorbeeld van dat bestand
  readonly rules = signal<Rule[]>([]);
  readonly results = signal<Record<string, RuleResult>>({}); // laatste uitkomst per regel
  readonly ruleSel = signal<string | null>(null);
  readonly ruleForm = signal(false);
  readonly branchMenu = signal<string | null>(null); // naam van de branch waarvan het ⋯-menu open is
  readonly amend = signal<Amend | null>(null); // als "laatste commit aanpassen" aan staat
  readonly commitMsg = signal(''); // het commitbericht
  readonly pushAfter = signal<boolean>(this.prefs.get('tak.pushAfter', false));
  readonly termTab = signal<'lazygit' | 'shell'>('lazygit');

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
