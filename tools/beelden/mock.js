// Nagebootste Rust-kant met voorbeeldgegevens voor de schermafdrukken van de site (docs/).
// Alles hier is verzonnen; namen en bedragen zijn voorbeelden.
(() => {
  const now = Math.floor(Date.now() / 1000);
  const ago = (min) => now - min * 60;
  const iso = (min) => new Date(Date.now() - min * 60000).toISOString();
  let n = 0;
  const hex = () => { n += 1; return (n.toString(16).padStart(4, '0') + 'a3f9c1e27b4d8e06f5a1c9b3d7e2f4a6c8b0d1e3').slice(0, 40); };
  const c = (subject, author, min, lane, extra = {}) => {
    const id = hex();
    return { id, shortId: id.slice(0, 7), author, time: ago(min), branches: [], tags: [], isHead: false, subject, lane, joins: [lane], through: [], parentLanes: [lane], ...extra };
  };
  // Twee lanes: 0 = feature-branch, 1 = main.
  const commits = [
    c('CICD-17755 Remember the last used account per repository', 'Maarten Trekop', 4, 0, { isHead: true, branches: ['feature/CICD-17755-account-memory', 'origin/feature/CICD-17755-account-memory'], joins: [], through: [] }),
    c('CICD-17755 Show the linked account in the top bar', 'Maarten Trekop', 52, 0, { through: [1] }),
    c('Merge pull request #214 from feature/CICD-17790-export', 'Jolijn van Huffelen', 95, 1, { branches: ['main', 'origin/main'], joins: [], through: [0], parentLanes: [1] }),
    c('CICD-17755 Store the account id with the workspace', 'Maarten Trekop', 130, 0, { through: [1] }),
    c('CICD-17790 Export the overview as CSV', 'Sanne de Vries', 240, 1, { through: [0] }),
    c('CICD-17790 Add a column chooser to the export', 'Sanne de Vries', 300, 1, { through: [0] }),
    c('CICD-17755 Extract the account picker into its own component', 'Maarten Trekop', 1440, 0, { through: [1], parentLanes: [1] }),
    c('Release 4.2.0', 'Ruben Bakker', 2900, 1, { tags: ['v4.2.0'] }),
    c('Bump dependencies', 'Ruben Bakker', 3000, 1),
    c('CICD-17702 Fix rounding in the interest calculation', 'Daan Visser', 4400, 1),
    c('CICD-17698 Validate the postcode before lookup', 'Jolijn van Huffelen', 5800, 1),
    c('CICD-17681 Faster loading of the dossier list', 'Daan Visser', 7300, 1),
    c('Merge pull request #205 from bugfix/CICD-17660-null-check', 'Ruben Bakker', 8700, 1),
    c('CICD-17660 Null check on an empty applicant', 'Sanne de Vries', 9000, 1),
    c('Release 4.1.0', 'Ruben Bakker', 11500, 1, { tags: ['v4.1.0'] }),
  ];
  // Bovenste commit staat op lane 0 met een lijn naar main op lane 1 die nog niet begonnen is.
  commits[0].through = [];
  commits[1].through = [];
  commits[2].joins = []; commits[2].through = [0];

  const br = (name, ahead, behind, min, remote = false, isHead = false) => ({
    name, remote, upstream: remote ? null : 'origin/' + name, tracking: remote ? 'none' : 'counts', ahead, behind, isHead, time: ago(min), subject: '',
  });
  const branches = [
    br('feature/CICD-17755-account-memory', 0, 0, 4, false, true),
    br('main', 0, 2, 95),
    br('feature/team-hypotheken/CICD-17802-search', 1, 0, 400),
    br('feature/team-hypotheken/CICD-17811-dossier-filter', 3, 1, 700),
    br('feature/team-betalen/CICD-17790-export', 0, 0, 240),
    br('bugfix/CICD-17820-null-applicant', 1, 0, 180),
    br('release/4.2', 0, 0, 2900),
    br('origin/main', 0, 0, 95, true),
    br('origin/feature/CICD-17755-account-memory', 0, 0, 4, true),
    br('origin/feature/team-hypotheken/CICD-17802-search', 0, 0, 400, true),
    br('origin/feature/team-hypotheken/CICD-17840-rates', 0, 0, 90, true),
    br('origin/feature/team-betalen/CICD-17790-export', 0, 0, 240, true),
    br('origin/release/4.2', 0, 0, 2900, true),
  ];
  const accounts = [
    { id: 'werk', name: 'Maarten Trekop', email: 'maarten@werk.example', provider: 'github', sshKey: '~/.ssh/id_werk', username: 'mtrekop' },
    { id: 'prive', name: 'Maarten Trekop', email: 'maarten@prive.example', provider: 'github', sshKey: '~/.ssh/id_ed25519', username: 'MaartenTrekop' },
  ];
  const baseSnap = {
    root: 'C:/Users/maarten/repos/hypotheken-portaal', name: 'hypotheken-portaal', branch: 'feature/CICD-17755-account-memory',
    upstream: 'origin/feature/CICD-17755-account-memory', ahead: 0, behind: 0, hasRemote: true,
    changes: [
      { path: 'src/app/accounts/account-picker.ts', originalPath: null, staged: 'modified', unstaged: null, conflicted: false },
      { path: 'src/app/accounts/workspace.ts', originalPath: null, staged: 'modified', unstaged: 'modified', conflicted: false },
      { path: 'src/app/accounts/remember.ts', originalPath: null, staged: null, unstaged: 'untracked', conflicted: false },
      { path: 'src/app/top-bar/top-bar.html', originalPath: null, staged: null, unstaged: 'modified', conflicted: false },
      { path: 'src/app/legacy/session.ts', originalPath: null, staged: null, unstaged: 'deleted', conflicted: false },
    ],
    branches, commits,
    stashes: [{ index: 0, id: 'f'.repeat(40), time: ago(200), message: 'On feature/CICD-17755-account-memory: Safety copy before discard' }],
    operation: null,
    accountId: 'werk', identityName: 'Maarten Trekop', identityEmail: 'maarten@werk.example', accounts, suggested: [],
  };
  let snap = baseSnap;
  window.__setSnap = (o) => { snap = { ...baseSnap, ...o }; };

  const diff = {
    lines: [
      { kind: 'hunk', text: '@@ -12,9 +12,14 @@ export class WorkspaceStore {' },
      { kind: 'context', text: '  private readonly key = "tak.workspaces";' },
      { kind: 'context', text: '' },
      { kind: 'removed', text: '  open(repo: string) {' },
      { kind: 'removed', text: '    this.current = repo;' },
      { kind: 'added', text: '  open(repo: string, account: AccountId) {' },
      { kind: 'added', text: '    this.current = repo;' },
      { kind: 'added', text: '    const ws = this.byAccount.get(account) ?? emptyWorkspace();' },
      { kind: 'added', text: '    ws.lastRepo = repo;' },
      { kind: 'added', text: '    this.byAccount.set(account, ws);' },
      { kind: 'added', text: '    this.save();' },
      { kind: 'context', text: '  }' },
      { kind: 'context', text: '' },
      { kind: 'context', text: '  restore(account: AccountId): Workspace | null {' },
      { kind: 'removed', text: '    return null;' },
      { kind: 'added', text: '    return this.byAccount.get(account) ?? null;' },
      { kind: 'context', text: '  }' },
    ],
    added: 7, removed: 3, binary: false, truncated: false,
  };

  const cleanupCommits = [
    { s: 'fixup! CICD-17755 Store the account id with the workspace', m: 4, f: 3 },
    { s: 'WIP', m: 20 },
    { s: 'CICD-17755 Remember the last used account per repository', m: 40 },
    { s: 'CICD-17755 Show the linked account in the top bar', m: 52 },
    { s: 'typo', m: 60 },
    { s: 'CICD-17755 Store the account id with the workspace', m: 130 },
  ].map((x, i) => ({ id: String(i + 1).repeat(40), shortId: String(i + 1).repeat(7), subject: x.s, message: x.s, author: 'Maarten Trekop', time: ago(x.m), pushed: i >= 5, fixupOf: x.f != null ? String(6).repeat(40) : null, squash: false }));
  const cleanupInfo = { branch: baseSnap.branch, base: '0'.repeat(40), tip: '1'.repeat(40), dirty: false, commits: cleanupCommits };

  const plRuns = [
    { id: 12, workflow: 'CI', workflowId: 1, title: 'CICD-17755 Remember the last used account per repository', number: 1284, event: 'push', status: 'in_progress', conclusion: null, branch: baseSnap.branch, sha: 'a41c9e2', actor: 'mtrekop', createdAt: iso(3), startedAt: iso(3), updatedAt: iso(1), url: '' },
    { id: 11, workflow: 'CI', workflowId: 1, title: 'CICD-17755 Show the linked account in the top bar', number: 1281, event: 'push', status: 'completed', conclusion: 'failure', branch: baseSnap.branch, sha: '7be03d1', actor: 'mtrekop', createdAt: iso(52), startedAt: iso(52), updatedAt: iso(46), url: '' },
    { id: 10, workflow: 'Deploy test', workflowId: 2, title: 'Deploy to test', number: 312, event: 'workflow_dispatch', status: 'completed', conclusion: 'success', branch: baseSnap.branch, sha: 'c90d4fe', actor: 'mtrekop', createdAt: iso(140), startedAt: iso(140), updatedAt: iso(131), url: '' },
    { id: 9, workflow: 'CI', workflowId: 1, title: 'CICD-17755 Store the account id with the workspace', number: 1270, event: 'push', status: 'completed', conclusion: 'success', branch: baseSnap.branch, sha: 'b12aa90', actor: 'mtrekop', createdAt: iso(130), startedAt: iso(130), updatedAt: iso(123), url: '' },
  ];
  const plJobs = [
    { id: 101, name: 'Lint', status: 'completed', conclusion: 'success', startedAt: iso(52), completedAt: iso(51), url: '', steps: [] },
    { id: 102, name: 'Unit tests', status: 'completed', conclusion: 'failure', startedAt: iso(52), completedAt: iso(47), url: '', steps: [] },
    { id: 103, name: 'Build', status: 'completed', conclusion: 'skipped', startedAt: null, completedAt: null, url: '', steps: [] },
  ];

  const rules = [
    { id: 'main-ff', name: 'Keep main up to date', action: 'fast-forward', pattern: 'main', base: null, trigger: 'after-fetch', enabled: true },
    { id: 'feature-merge', name: 'Merge main into my features', action: 'merge-base', pattern: 'feature/CICD-*', base: 'main', trigger: 'after-fetch', enabled: true },
    { id: 'cleanup', name: 'Clean up merged branches', action: 'cleanup', pattern: 'bugfix/*', base: 'main', trigger: 'manual', enabled: true },
  ];

  async function invoke(command, args) {
    switch (command) {
      case 'pick_folder': return baseSnap.root;
      case 'scan_repos': return [];
      case 'snapshot': return snap;
      case 'open_repo': return { snapshot: snap, linked: null };
      case 'repo_account': return { accountId: 'werk', suggested: [] };
      case 'list_accounts': return accounts;
      case 'diff_view':
      case 'file_diff': return diff;
      case 'rules_list': return rules;
      case 'rule_run': return args.id === 'feature-merge'
        ? [
          { branch: 'feature/CICD-17755-account-memory', code: args.apply ? 'merged' : 'would_merge', count: 2, files: [], changed: !!args.apply, blocked: false },
          { branch: 'feature/CICD-17802-search', code: 'up_to_date', count: 0, files: [], changed: false, blocked: false },
          { branch: 'feature/CICD-17811-dossier-filter', code: 'conflict', count: 3, files: ['src/app/dossier/filter.ts'], changed: false, blocked: true },
        ]
        : [{ branch: 'main', code: 'fast_forwarded', count: 2, files: [], changed: true, blocked: false }];
      case 'pipelines_info': return { repo: 'topicus/hypotheken-portaal', accountId: 'werk', hasToken: true };
      case 'account_has_token': return true;
      case 'pipelines_runs': return plRuns;
      case 'pipelines_jobs': return plJobs;
      case 'pipelines_log': return { lines: [
        { kind: 'group', text: 'Run npm test' },
        { kind: 'normal', text: ' PASS  src/app/accounts/account-picker.spec.ts' },
        { kind: 'normal', text: ' FAIL  src/app/top-bar/top-bar.spec.ts' },
        { kind: 'error', text: '   ● TopBar › shows the linked account' },
        { kind: 'normal', text: '     Expected: "werk · GitHub"' },
        { kind: 'normal', text: '     Received: "prive · GitHub"' },
        { kind: 'normal', text: 'Tests: 1 failed, 214 passed, 215 total' },
        { kind: 'error', text: 'Process completed with exit code 1.' },
      ], truncated: false };
      case 'pipelines_workflows': return [{ id: 1, name: 'CI', path: '.github/workflows/ci.yml' }, { id: 2, name: 'Deploy test', path: '.github/workflows/deploy.yml' }];
      case 'pipelines_inputs': return null;
      case 'push_state': return { ahead: 0, behind: 0, needsForce: false, overwritten: [], expected: null };
      case 'merge_check': return { incoming: 4, outgoing: 3, outgoingPushed: 3, conflicts: ['src/app/accounts/workspace.ts'], dirty: false, fastForward: false };
      case 'merge': return { conflicts: ['src/app/accounts/workspace.ts'] };
      case 'conflict_file': return {
        path: args.file, hasOurs: true, hasTheirs: true,
        segments: [
          { kind: 'text', text: 'export class WorkspaceStore {\n  private readonly key = "tak.workspaces";\n\n', ours: '', base: null, theirs: '', oursLabel: '', theirsLabel: '' },
          { kind: 'conflict', text: '', ours: '  open(repo: string, account: AccountId) {\n    const ws = this.byAccount.get(account) ?? emptyWorkspace();\n    ws.lastRepo = repo;\n', base: null, theirs: '  open(repo: string) {\n    this.recent.unshift(repo);\n    this.recent = this.recent.slice(0, 10);\n', oursLabel: 'HEAD', theirsLabel: 'main' },
          { kind: 'text', text: '    this.save();\n  }\n', ours: '', base: null, theirs: '', oursLabel: '', theirsLabel: '' },
          { kind: 'conflict', text: '', ours: '  restore(account: AccountId) {\n    return this.byAccount.get(account) ?? null;\n', base: null, theirs: '  restore() {\n    return this.recent[0] ?? null;\n', oursLabel: 'HEAD', theirsLabel: 'main' },
          { kind: 'text', text: '  }\n}\n', ours: '', base: null, theirs: '', oursLabel: '', theirsLabel: '' },
        ],
      };
      case 'cleanup_default': return '6'.repeat(40);
      case 'cleanup_info': return cleanupInfo;
      case 'cleanup_preview': {
        const groups = [];
        for (const st of args.steps) {
          if (st.action === 'drop') continue;
          const subj = (st.message || cleanupCommits.find((x) => x.id === st.id).subject).split('\n')[0];
          if ((st.action === 'squash' || st.action === 'fixup') && groups.length) groups[groups.length - 1].ids.push(st.id);
          else groups.push({ ids: [st.id], subject: subj, message: st.message || subj });
        }
        return { result: groups.reverse(), conflictAt: null, conflictFiles: [], sameFiles: !args.steps.some((s) => s.action === 'drop'), changed: true, rewritesPushed: false };
      }
      case 'commit_details': return {
        id: args.id, shortId: args.id.slice(0, 7), parents: ['b'.repeat(40)], author: 'Maarten Trekop', email: 'maarten@werk.example', time: ago(4),
        committer: 'Maarten Trekop', commitTime: ago(4), subject: 'CICD-17755 Remember the last used account per repository',
        body: 'Switching accounts now reopens the repository, page and branch you\nleft off with. Stored per account in the workspace store.',
        branches: ['feature/CICD-17755-account-memory'], tags: [], isHead: true,
        files: [
          { status: 'modified', path: 'src/app/accounts/workspace.ts', oldPath: null, added: 7, removed: 3 },
          { status: 'added', path: 'src/app/accounts/remember.ts', oldPath: null, added: 42, removed: 0 },
          { status: 'renamed', path: 'src/app/accounts/account-picker.ts', oldPath: 'src/app/picker.ts', added: 2, removed: 2 },
          { status: 'deleted', path: 'src/app/legacy/session.ts', oldPath: null, added: 0, removed: 18 },
        ],
      };
      case 'commit_diff': return diff;
      default: return null;
    }
  }
  window.__TAURI__ = { core: { invoke }, event: { listen() { return Promise.resolve(() => {}); } } };
})();
