import { Injectable, inject } from '@angular/core';

import { I18n } from '../../core/i18n';
import { Versioned, lazy } from '../../core/lazy';
import { Nav } from '../../core/nav';
import { Store } from '../../core/store';
import { Tauri } from '../../core/tauri';
import { Commit, Diff } from '../../core/types';

export const STATUS_LETTER: Record<string, string> = { added: 'A', modified: 'M', deleted: 'D', renamed: 'R', copied: 'C', typechanged: 'T' };
export const STATUS_NAME: Record<string, string> = { added: 'New', modified: 'Modified', deleted: 'Deleted', renamed: 'Renamed', copied: 'Copied', typechanged: 'Type changed' };

export interface CommitFile {
  status: string;
  path: string;
  oldPath: string | null;
  added: number | null;
  removed: number | null;
}

export interface CommitDetails {
  id: string;
  shortId: string;
  parents: string[];
  author: string;
  email: string;
  time: number;
  committer: string;
  commitTime: number;
  subject: string;
  body: string;
  branches: string[];
  tags: string[];
  isHead: boolean;
  files: CommitFile[];
}

export interface FileRow {
  commit: Commit;
  path: string;
  oldPath: string | null;
  added: number | null;
  removed: number | null;
}

export interface BlameCommit {
  id: string;
  shortId: string;
  author: string;
  time: number;
  summary: string;
  uncommitted?: boolean;
}

export interface Blame {
  commits: BlameCommit[];
  lines: { commit: string; line: number; text: string }[];
  truncated?: boolean;
}

interface Search {
  query: string;
  field: string;
  allBranches: boolean;
  results: Commit[] | null;
  loading: boolean;
  error: unknown;
}

interface InspState {
  search: Search;
  commit: CommitDetails | null; // details of the opened commit
  isStash: boolean; // the opened "commit" is a stash
  commitId: string | null;
  commitError: unknown;
  cfile: CommitFile | null; // selected file in the commit
  cdiff: Diff | null;
  file: string | null; // path on the file page
  fileFrom: string; // where "back" goes to
  fileTab: 'history' | 'blame';
  fhist: FileRow[] | null;
  fhistError: unknown;
  fsel: FileRow | null; // selected commit in the file history
  fdiff: Diff | null;
  blame: Blame | null;
  blameError: unknown;
}

/// Everything here is read only. The History page gets a search bar; a click on a
/// commit opens the details; from a file you open its history and blame.
@Injectable({ providedIn: 'root' })
export class Inspect extends Versioned<InspState> {
  private readonly store = inject(Store);
  private readonly tauri = inject(Tauri);
  private readonly i18n = inject(I18n);
  private readonly nav = lazy(Nav);
  private searchSeq = 0;
  private searchTimer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    super({
      search: { query: '', field: 'all', allBranches: true, results: null, loading: false, error: null },
      commit: null, isStash: false, commitId: null, commitError: null, cfile: null, cdiff: null,
      file: null, fileFrom: 'history', fileTab: 'history', fhist: null, fhistError: null, fsel: null, fdiff: null,
      blame: null, blameError: null,
    });
  }

  /// The list the history currently consists of: search results or the loaded commits.
  historyList = (): Commit[] => this.state().search.results || this.store.snap()?.commits || [];

  // --- Search

  setQuery(query: string): void {
    this.raw.search.query = query;
    this.touch();
    clearTimeout(this.searchTimer);
    this.searchTimer = setTimeout(() => this.runSearch(), 300);
  }

  setField(field: string): void {
    this.raw.search.field = field;
    this.runSearch();
  }

  setAllBranches(all: boolean): void {
    this.raw.search.allBranches = all;
    this.runSearch();
  }

  async runSearch(): Promise<void> {
    clearTimeout(this.searchTimer);
    const s = this.raw.search;
    const query = s.query.trim();
    if (query.length < 2 || !this.store.repo()) {
      Object.assign(s, { results: null, error: null, loading: false });
      this.touch();
      return;
    }
    const seq = ++this.searchSeq;
    s.loading = true;
    this.touch();
    try {
      const results = await this.tauri.invoke<Commit[]>('history_search', { path: this.store.repo(), query, field: s.field, allBranches: s.allBranches });
      if (seq !== this.searchSeq) return; // the user kept typing in the meantime
      s.results = results;
      s.error = null;
    } catch (e) {
      if (seq !== this.searchSeq) return;
      s.results = [];
      s.error = e;
    }
    s.loading = false;
    this.touch();
  }

  clearSearch(): void {
    clearTimeout(this.searchTimer);
    Object.assign(this.raw.search, { query: '', results: null, error: null, loading: false });
    this.touch();
  }

  searchMeta = (): string => {
    const t = this.i18n.t;
    const s = this.state().search;
    if (s.loading) return t('Searching…');
    if (s.error) return this.i18n.noticeText(s.error);
    if (!s.results) return '';
    const n = s.results.length;
    return n ? t(n === 1 ? '{n} commit found' : '{n} commits found', { n }) : t('Nothing found.');
  };

  // --- Commit details

  async openCommit(id: string, opts: { stash?: boolean } = {}): Promise<void> {
    this.patch({ isStash: !!opts.stash, commitId: id, commit: null, commitError: null, cfile: null, cdiff: null });
    this.nav().showPage('commit');
    try {
      const details = await this.tauri.invoke<CommitDetails>('commit_details', { path: this.store.repo(), id });
      if (this.raw.commitId !== id) return;
      this.raw.commit = details;
      const first = details.files[0];
      if (first) await this.pickCommitFile(first);
    } catch (e) {
      this.raw.commitError = e;
    }
    this.touch();
  }

  async pickCommitFile(file: CommitFile): Promise<void> {
    this.patch({ cfile: file, cdiff: null });
    const id = this.raw.commitId;
    try {
      const diff = await this.tauri.invoke<Diff>('commit_diff', { path: this.store.repo(), id, file: file.path, oldPath: file.oldPath || null });
      if (this.raw.commitId !== id || this.raw.cfile !== file) return;
      this.raw.cdiff = diff;
    } catch (e) {
      this.raw.cdiff = { error: this.i18n.noticeText(e), lines: [], added: 0, removed: 0 };
    }
    this.touch();
  }

  /// To the newer (-1) or older (+1) commit in the list.
  stepCommit(delta: number): void {
    const list = this.historyList();
    const index = list.findIndex((c) => c.id === this.raw.commitId);
    const next = list[index + delta];
    if (next) this.openCommit(next.id);
  }

  // --- File: history and blame

  async openFile(path: string, from?: string): Promise<void> {
    this.patch({ file: path, fileFrom: from || 'history', fhist: null, fhistError: null, fsel: null, fdiff: null, blame: null, blameError: null });
    this.nav().showPage('file');
    await this.loadFileTab();
  }

  private async loadFileTab(): Promise<void> {
    const insp = this.raw;
    const path = insp.file;
    if (insp.fileTab === 'history' && !insp.fhist && !insp.fhistError) {
      try {
        const rows = await this.tauri.invoke<FileRow[]>('file_history', { path: this.store.repo(), file: path });
        if (insp.file !== path) return;
        insp.fhist = rows;
        if (rows[0]) await this.pickFileCommit(rows[0]);
      } catch (e) {
        insp.fhistError = e;
      }
    }
    if (insp.fileTab === 'blame' && !insp.blame && !insp.blameError) {
      try {
        const blame = await this.tauri.invoke<Blame>('blame', { path: this.store.repo(), file: path });
        if (insp.file !== path) return;
        insp.blame = blame;
      } catch (e) {
        insp.blameError = e;
      }
    }
    this.touch();
  }

  async pickFileCommit(row: FileRow): Promise<void> {
    this.patch({ fsel: row, fdiff: null });
    try {
      const diff = await this.tauri.invoke<Diff>('commit_diff', { path: this.store.repo(), id: row.commit.id, file: row.path, oldPath: row.oldPath || null });
      if (this.raw.fsel !== row) return;
      this.raw.fdiff = diff;
    } catch (e) {
      this.raw.fdiff = { error: this.i18n.noticeText(e), lines: [], added: 0, removed: 0 };
    }
    this.touch();
  }

  setFileTab(tab: 'history' | 'blame'): void {
    this.patch({ fileTab: tab });
    this.loadFileTab();
  }

  backFromFile(): void {
    this.nav().showPage(this.raw.fileFrom === 'commit' && this.raw.commitId ? 'commit' : 'history');
  }

  reset(): void {
    clearTimeout(this.searchTimer);
    Object.assign(this.raw.search, { query: '', results: null, error: null, loading: false });
    this.patch({ commit: null, commitId: null, file: null, fhist: null, blame: null });
  }
}

/// Colour of a blame line: the more recent the commit, the stronger.
export function blameShades(commits: BlameCommit[]): Map<string, number> {
  const times = [...new Set(commits.filter((c) => !c.uncommitted).map((c) => c.time))].sort((a, b) => b - a);
  const shade = new Map<string, number>();
  for (const c of commits) {
    if (c.uncommitted) {
      shade.set(c.id, 100);
      continue;
    }
    const rank = times.indexOf(c.time);
    const share = times.length > 1 ? 1 - rank / (times.length - 1) : 1;
    shade.set(c.id, Math.round(15 + share * 85));
  }
  return shade;
}
