// Data from the Rust side (app/src). Field names as serde sends them (camelCase).

export type ChangeKindName = 'added' | 'modified' | 'deleted' | 'renamed' | 'copied' | 'typechanged' | 'untracked';

export interface Change {
  path: string;
  originalPath: string | null;
  staged: ChangeKindName | null;
  unstaged: ChangeKindName | null;
  conflicted: boolean;
}

export interface Branch {
  name: string;
  remote: boolean;
  upstream: string | null;
  tracking: 'none' | 'gone' | 'counts';
  ahead: number;
  behind: number;
  isHead: boolean;
  time: number;
  subject: string;
  /** The upstream is this branch's own remote branch: it can be renamed or deleted along. */
  ownRemote?: boolean;
  /** Its remote is on GitHub or Azure DevOps: a pull request can be made for it. */
  newPr?: boolean;
}

export interface Commit {
  id: string;
  shortId: string;
  author: string;
  time: number;
  branches: string[];
  tags: string[];
  isHead: boolean;
  subject: string;
  lane: number;
  joins: number[];
  through: number[];
  parentLanes: number[];
}

export interface Account {
  id: string;
  name: string;
  email: string;
  provider: 'github' | 'azure' | 'other';
  sshKey: string | null;
  username: string | null;
}

export interface Stash {
  index: number;
  id: string;
  time: number;
  message: string;
}

export interface Operation {
  kind: string;
  onto?: string | null;
  [key: string]: any;
}

export interface Snapshot {
  operation: Operation | null;
  stashes: Stash[];
  /** Files whose local changes are never committed (git skip-worktree). */
  kept?: KeptFile[];
  root: string;
  name: string;
  branch: string | null;
  /** The commit that is checked out. */
  head?: string | null;
  upstream: string | null;
  ahead: number;
  behind: number;
  hasRemote: boolean;
  changes: Change[];
  branches: Branch[];
  commits: Commit[];
  accountId: string | null;
  identityName: string | null;
  identityEmail: string | null;
  accounts: Account[];
  suggested: string[];
}

export interface DiffLine {
  kind: 'hunk' | 'context' | 'added' | 'removed' | string;
  text: string;
  [key: string]: any;
}

export interface Diff {
  lines: DiffLine[];
  added: number;
  removed: number;
  binary?: boolean;
  truncated?: boolean;
  error?: string;
}

export interface Rule {
  id: string;
  name: string;
  action: 'fast-forward' | 'merge-base' | 'delete-merged';
  pattern: string;
  base: string | null;
  trigger: 'after-fetch' | 'manual';
  enabled: boolean;
}

export interface Step {
  branch: string;
  code: string;
  count: number;
  files: string[];
  changed: boolean;
  blocked: boolean;
  /** For a deleted branch the commit it pointed to. */
  tip?: string | null;
}

export interface RuleResult {
  steps: Step[];
  applied: boolean;
  at?: number;
}

/** A tracked file kept local: its changes stay on this computer. */
export interface KeptFile {
  path: string;
  /** The local copy differs from the version in the repository. */
  changed: boolean;
  /** The local version is saved by Tak instead of in place, and why. */
  waiting?: 'operation' | 'nothere' | 'blocked' | null;
}
