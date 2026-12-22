// Fake Rust side with sample data for the site screenshots (docs/).
// Everything here is made up; names and amounts are examples.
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
  // Two lanes: 0 = feature branch, 1 = main.
  const commits = [
    c('TRAIL-142 Cache map tiles for offline use', 'Maarten Trekop', 4, 0, { isHead: true, branches: ['feature/TRAIL-142-offline-maps', 'origin/feature/TRAIL-142-offline-maps'], joins: [], through: [] }),
    c('TRAIL-142 Show the offline status in the top bar', 'Maarten Trekop', 52, 0, { through: [1] }),
    c('Merge pull request #87 from feature/TRAIL-131-elevation', 'Lotte Jansen', 95, 1, { branches: ['main', 'origin/main'], joins: [], through: [0], parentLanes: [1] }),
    c('TRAIL-142 Store downloaded regions per device', 'Maarten Trekop', 130, 0, { through: [1] }),
    c('TRAIL-131 Draw the elevation profile under the map', 'Noah Smit', 240, 1, { through: [0] }),
    c('TRAIL-131 Add a distance scale to the profile', 'Noah Smit', 300, 1, { through: [0] }),
    c('TRAIL-142 Move the tile loader into its own module', 'Maarten Trekop', 1440, 0, { through: [1], parentLanes: [1] }),
    c('Release 2.3.0', 'Eva de Boer', 2900, 1, { tags: ['v2.3.0'] }),
    c('Bump dependencies', 'Eva de Boer', 3000, 1),
    c('TRAIL-125 Fix distance rounding on long routes', 'Finn Mulder', 4400, 1),
    c('TRAIL-120 Validate GPX files before import', 'Lotte Jansen', 5800, 1),
    c('TRAIL-118 Faster loading of saved routes', 'Finn Mulder', 7300, 1),
    c('Merge pull request #79 from bugfix/TRAIL-110-empty-route', 'Eva de Boer', 8700, 1),
    c('TRAIL-110 Handle a route without waypoints', 'Noah Smit', 9000, 1),
    c('Release 2.2.0', 'Eva de Boer', 11500, 1, { tags: ['v2.2.0'] }),
  ];
  // The top commit is on lane 0 with a line to main on lane 1 that has not started yet.
  commits[0].through = [];
  commits[1].through = [];
  commits[2].joins = []; commits[2].through = [0];

  const br = (name, ahead, behind, min, remote = false, isHead = false) => ({
    name, remote, upstream: remote ? null : 'origin/' + name, tracking: remote ? 'none' : 'counts', ahead, behind, isHead, time: ago(min), subject: '',
  });
  const branches = [
    br('feature/TRAIL-142-offline-maps', 0, 0, 4, false, true),
    br('main', 0, 2, 95),
    br('feature/maps/TRAIL-150-place-search', 1, 0, 400),
    br('feature/maps/TRAIL-153-route-filter', 3, 1, 700),
    br('feature/app/TRAIL-131-elevation', 0, 0, 240),
    br('bugfix/TRAIL-157-empty-waypoint', 1, 0, 180),
    br('release/2.3', 0, 0, 2900),
    br('origin/main', 0, 0, 95, true),
    br('origin/feature/TRAIL-142-offline-maps', 0, 0, 4, true),
    br('origin/feature/maps/TRAIL-150-place-search', 0, 0, 400, true),
    br('origin/feature/maps/TRAIL-160-weather-layer', 0, 0, 90, true),
    br('origin/feature/app/TRAIL-131-elevation', 0, 0, 240, true),
    br('origin/release/2.3', 0, 0, 2900, true),
  ];
  const accounts = [
    { id: 'personal', name: 'Maarten Trekop', email: 'maarten@example.com', provider: 'github', sshKey: '~/.ssh/id_ed25519', username: 'MaartenTrekop' },
    { id: 'opensource', name: 'Maarten Trekop', email: 'maarten@users.example.org', provider: 'github', sshKey: '~/.ssh/id_oss', username: 'mtrekop' },
    { id: 'work', name: 'Maarten Trekop', email: 'maarten@contoso.example', provider: 'azure', sshKey: null, username: null },
  ];
  // The Pull requests screen runs as the Azure DevOps account (see make.py).
  const owner = () => { try { return JSON.parse(localStorage.getItem('tak.account')) || 'personal'; } catch (e) { return 'personal'; } };
  const baseSnap = {
    root: 'C:/Users/maarten/projects/trailmap', name: 'trailmap', branch: 'feature/TRAIL-142-offline-maps',
    upstream: 'origin/feature/TRAIL-142-offline-maps', ahead: 0, behind: 0, hasRemote: true,
    changes: [
      { path: 'src/map/tile-cache.ts', originalPath: null, staged: 'modified', unstaged: null, conflicted: false },
      { path: 'src/map/offline-store.ts', originalPath: null, staged: 'modified', unstaged: 'modified', conflicted: false },
      { path: 'src/map/regions.ts', originalPath: null, staged: null, unstaged: 'untracked', conflicted: false },
      { path: 'src/ui/top-bar.html', originalPath: null, staged: null, unstaged: 'modified', conflicted: false },
      { path: 'src/legacy/tiles-v1.ts', originalPath: null, staged: null, unstaged: 'deleted', conflicted: false },
    ],
    branches, commits,
    stashes: [{ index: 0, id: 'f'.repeat(40), time: ago(200), message: 'On feature/TRAIL-142-offline-maps: Safety copy before discard' }],
    operation: null,
    accountId: 'personal', identityName: 'Maarten Trekop', identityEmail: 'maarten@example.com', accounts, suggested: [],
  };
  let snap = baseSnap;
  window.__setSnap = (o) => { snap = { ...baseSnap, ...o }; };

  const diff = {
    lines: [
      { kind: 'hunk', text: '@@ -12,9 +12,14 @@ export class OfflineStore {' },
      { kind: 'context', text: '  private readonly db = openTileDb("trailmap");' },
      { kind: 'context', text: '' },
      { kind: 'removed', text: '  save(region: Region) {' },
      { kind: 'removed', text: '    this.regions.add(region.id);' },
      { kind: 'added', text: '  async save(region: Region, device: DeviceId) {' },
      { kind: 'added', text: '    this.regions.add(region.id);' },
      { kind: 'added', text: '    const list = this.byDevice.get(device) ?? [];' },
      { kind: 'added', text: '    list.push(region.id);' },
      { kind: 'added', text: '    this.byDevice.set(device, list);' },
      { kind: 'added', text: '    await this.db.put(region.tiles);' },
      { kind: 'context', text: '  }' },
      { kind: 'context', text: '' },
      { kind: 'context', text: '  regionsFor(device: DeviceId): RegionId[] {' },
      { kind: 'removed', text: '    return [];' },
      { kind: 'added', text: '    return this.byDevice.get(device) ?? [];' },
      { kind: 'context', text: '  }' },
    ],
    added: 7, removed: 3, binary: false, truncated: false,
  };

  const cleanupCommits = [
    { s: 'fixup! TRAIL-142 Store downloaded regions per device', m: 4, f: 3 },
    { s: 'WIP', m: 20 },
    { s: 'TRAIL-142 Cache map tiles for offline use', m: 40 },
    { s: 'TRAIL-142 Show the offline status in the top bar', m: 52 },
    { s: 'typo', m: 60 },
    { s: 'TRAIL-142 Store downloaded regions per device', m: 130 },
  ].map((x, i) => ({ id: String(i + 1).repeat(40), shortId: String(i + 1).repeat(7), subject: x.s, message: x.s, author: 'Maarten Trekop', time: ago(x.m), pushed: i >= 5, fixupOf: x.f != null ? String(6).repeat(40) : null, squash: false }));
  const cleanupInfo = { branch: baseSnap.branch, base: '0'.repeat(40), tip: '1'.repeat(40), dirty: false, commits: cleanupCommits };

  const plRuns = [
    { id: 12, workflow: 'CI', workflowId: 1, title: 'TRAIL-142 Cache map tiles for offline use', number: 1284, event: 'push', status: 'in_progress', conclusion: null, branch: baseSnap.branch, sha: 'a41c9e2', actor: 'MaartenTrekop', createdAt: iso(3), startedAt: iso(3), updatedAt: iso(1), url: '' },
    { id: 11, workflow: 'CI', workflowId: 1, title: 'TRAIL-142 Show the offline status in the top bar', number: 1281, event: 'push', status: 'completed', conclusion: 'failure', branch: baseSnap.branch, sha: '7be03d1', actor: 'MaartenTrekop', createdAt: iso(52), startedAt: iso(52), updatedAt: iso(46), url: '' },
    { id: 10, workflow: 'Deploy preview', workflowId: 2, title: 'Deploy preview', number: 312, event: 'workflow_dispatch', status: 'completed', conclusion: 'success', branch: baseSnap.branch, sha: 'c90d4fe', actor: 'MaartenTrekop', createdAt: iso(140), startedAt: iso(140), updatedAt: iso(131), url: '' },
    { id: 9, workflow: 'CI', workflowId: 1, title: 'TRAIL-142 Store downloaded regions per device', number: 1270, event: 'push', status: 'completed', conclusion: 'success', branch: baseSnap.branch, sha: 'b12aa90', actor: 'MaartenTrekop', createdAt: iso(130), startedAt: iso(130), updatedAt: iso(123), url: '' },
  ];
  const plJobs = [
    { id: 101, name: 'Lint', status: 'completed', conclusion: 'success', startedAt: iso(52), completedAt: iso(51), url: '', steps: [] },
    { id: 102, name: 'Unit tests', status: 'completed', conclusion: 'failure', startedAt: iso(52), completedAt: iso(47), url: '', steps: [] },
    { id: 103, name: 'Build', status: 'completed', conclusion: 'skipped', startedAt: null, completedAt: null, url: '', steps: [] },
  ];

  const rules = [
    { id: 'main-ff', name: 'Keep main up to date', action: 'fast-forward', pattern: 'main', base: null, trigger: 'after-fetch', enabled: true },
    { id: 'feature-merge', name: 'Merge main into my features', action: 'merge-base', pattern: 'feature/*', base: 'main', trigger: 'after-fetch', enabled: true },
    { id: 'cleanup', name: 'Clean up merged branches', action: 'cleanup', pattern: 'bugfix/*', base: 'main', trigger: 'manual', enabled: true },
  ];

  const pr = (id, title, repository, source, target, min, extra = {}) => ({
    id, title, description: '', project: 'Trailmap', repository, sourceBranch: source, targetBranch: target, status: 'active', draft: false,
    mergeStatus: 'succeeded', created: new Date(Date.now() - min * 60000).toISOString(), closed: null, reviewers: [],
    url: `https://dev.azure.com/contoso/Trailmap/_git/${repository}/pullrequest/${id}`, localRemote: repository === 'trailmap' ? 'origin' : null, ...extra,
  });
  const who = (name, vote, required = false, group = false) => ({ name, vote, required, group });
  const pulls = [
    pr(1284, 'TRAIL-142 Cache map tiles for offline use', 'trailmap', 'feature/TRAIL-142-offline-maps', 'main', 52, {
      description: 'Tiles of downloaded regions are kept in IndexedDB, so the map keeps working on the trail without a connection.\n\nTest: download a region, switch to airplane mode, pan around.',
      reviewers: [who('Sanne de Vries', 'approved'), who('Joris Bakker', 'suggestions'), who('[Trailmap]\\Maps team', 'none', true, true)],
    }),
    pr(1279, 'TRAIL-157 Empty waypoint list after import', 'trailmap', 'bugfix/TRAIL-157-empty-waypoint', 'main', 60 * 20, {
      mergeStatus: 'conflicts', reviewers: [who('Sanne de Vries', 'waiting'), who('Joris Bakker', 'none')],
    }),
    pr(412, 'TRAIL-160 Weather layer on the map', 'trailmap-web', 'feature/TRAIL-160-weather-layer', 'develop', 60 * 30, { draft: true }),
    pr(88, 'CI: cache npm packages between runs', 'pipeline-templates', 'feature/npm-cache', 'main', 60 * 24 * 6, {
      reviewers: [who('Pim Jansen', 'none')],
    }),
  ];
  const reviews = [
    pr(1290, 'TRAIL-163 Share a route with a friend', 'trailmap', 'feature/TRAIL-163-share-route', 'main', 35, {
      myVote: 'none', reviewers: [who('Maarten Trekop', 'none', true), who('Joris Bakker', 'approved')],
    }),
    pr(1271, 'TRAIL-149 Smaller map tiles', 'trailmap', 'feature/TRAIL-149-smaller-tiles', 'main', 60 * 26, {
      myVote: 'approved', reviewers: [who('Maarten Trekop', 'approved')],
    }),
  ];

  async function invoke(command, args) {
    switch (command) {
      case 'pick_folder': return baseSnap.root;
      case 'scan_repos': return [];
      case 'changes': return snap;
      case 'snapshot': return { ...snap, accountId: owner() };
      case 'open_repo': return { snapshot: { ...snap, accountId: owner() }, linked: null };
      case 'repo_account': return { accountId: owner(), suggested: [] };
      case 'list_accounts': return accounts;
      case 'diff_view':
      case 'file_diff': return diff;
      case 'rules_list': return rules;
      case 'rule_run': return args.id === 'feature-merge'
        ? [
          { branch: 'feature/TRAIL-142-offline-maps', code: args.apply ? 'merged' : 'would_merge', count: 2, files: [], changed: !!args.apply, blocked: false },
          { branch: 'feature/maps/TRAIL-150-place-search', code: 'up_to_date', count: 0, files: [], changed: false, blocked: false },
          { branch: 'feature/maps/TRAIL-153-route-filter', code: 'conflict', count: 3, files: ['src/map/route-filter.ts'], changed: false, blocked: true },
        ]
        : [{ branch: 'main', code: 'fast_forwarded', count: 2, files: [], changed: true, blocked: false }];
      case 'pipelines_info': return { repo: 'MaartenTrekop/trailmap', accountId: 'personal', hasToken: true };
      case 'account_has_token': return true;
      case 'pipelines_runs': return plRuns;
      case 'pipelines_jobs': return plJobs;
      case 'pipelines_log': return { lines: [
        { kind: 'group', text: 'Run npm test' },
        { kind: 'normal', text: ' PASS  src/map/tile-cache.spec.ts' },
        { kind: 'normal', text: ' FAIL  src/ui/top-bar.spec.ts' },
        { kind: 'error', text: '   ● TopBar › shows the offline badge' },
        { kind: 'normal', text: '     Expected: "Offline"' },
        { kind: 'normal', text: '     Received: "Online"' },
        { kind: 'normal', text: 'Tests: 1 failed, 96 passed, 97 total' },
        { kind: 'error', text: 'Process completed with exit code 1.' },
      ], truncated: false };
      case 'pipelines_workflows': return [{ id: 1, name: 'CI', path: '.github/workflows/ci.yml' }, { id: 2, name: 'Deploy preview', path: '.github/workflows/deploy.yml' }];
      case 'pipelines_inputs': return null;
      case 'push_state': return { ahead: 0, behind: 0, needsForce: false, overwritten: [], expected: null };
      case 'merge_check': return { incoming: 4, outgoing: 3, outgoingPushed: 3, conflicts: ['src/map/offline-store.ts'], dirty: false, fastForward: false };
      case 'merge': return { conflicts: ['src/map/offline-store.ts'] };
      case 'conflict_file': return {
        path: args.file, hasOurs: true, hasTheirs: true,
        segments: [
          { kind: 'text', text: 'export class OfflineStore {\n  private readonly db = openTileDb("trailmap");\n\n', ours: '', base: null, theirs: '', oursLabel: '', theirsLabel: '' },
          { kind: 'conflict', text: '', ours: '  async save(region: Region, device: DeviceId) {\n    const list = this.byDevice.get(device) ?? [];\n    list.push(region.id);\n', base: null, theirs: '  async save(region: Region) {\n    this.regions.add(region.id);\n    await this.prefetch(region, { zoom: [10, 16] });\n', oursLabel: 'HEAD', theirsLabel: 'main' },
          { kind: 'text', text: '    await this.db.put(region.tiles);\n  }\n\n', ours: '', base: null, theirs: '', oursLabel: '', theirsLabel: '' },
          { kind: 'conflict', text: '', ours: '  regionsFor(device: DeviceId) {\n    return this.byDevice.get(device) ?? [];\n', base: null, theirs: '  regionsFor() {\n    return [...this.regions];\n', oursLabel: 'HEAD', theirsLabel: 'main' },
          { kind: 'text', text: '  }\n}\n', ours: '', base: null, theirs: '', oursLabel: '', theirsLabel: '' },
        ],
        threeWay: [
          { kind: 'same', from: '', base: ["import { openTileDb } from \"./db\";\n"], ours: ["import { openTileDb } from \"./db\";\n"], theirs: ["import { openTileDb } from \"./db\";\n"] },
          { kind: 'auto', from: 'theirs', base: [], ours: [], theirs: ["import { prefetch } from \"./prefetch\";\n"] },
          { kind: 'same', from: '', base: ["\n", "export class OfflineStore {\n", "  private readonly db = openTileDb(\"trailmap\");\n", "  private readonly regions = new Set<RegionId>();\n"], ours: ["\n", "export class OfflineStore {\n", "  private readonly db = openTileDb(\"trailmap\");\n", "  private readonly regions = new Set<RegionId>();\n"], theirs: ["\n", "export class OfflineStore {\n", "  private readonly db = openTileDb(\"trailmap\");\n", "  private readonly regions = new Set<RegionId>();\n"] },
          { kind: 'auto', from: 'ours', base: [], ours: ["  private readonly byDevice = new Map<DeviceId, RegionId[]>();\n"], theirs: [] },
          { kind: 'same', from: '', base: ["\n"], ours: ["\n"], theirs: ["\n"] },
          { kind: 'conflict', from: '', base: ["  async save(region: Region) {\n", "    this.regions.add(region.id);\n"], ours: ["  async save(region: Region, device: DeviceId) {\n", "    const list = this.byDevice.get(device) ?? [];\n", "    list.push(region.id);\n"], theirs: ["  async save(region: Region) {\n", "    this.regions.add(region.id);\n", "    await this.prefetch(region, { zoom: [10, 16] });\n"] },
          { kind: 'same', from: '', base: ["    await this.db.put(region.tiles);\n", "  }\n", "\n"], ours: ["    await this.db.put(region.tiles);\n", "  }\n", "\n"], theirs: ["    await this.db.put(region.tiles);\n", "  }\n", "\n"] },
          { kind: 'conflict', from: '', base: ["  regionsFor() {\n", "    return [...this.regions];\n"], ours: ["  regionsFor(device: DeviceId) {\n", "    return this.byDevice.get(device) ?? [];\n"], theirs: ["  regionsFor(): RegionId[] {\n", "    return [...this.regions].sort();\n"] },
          { kind: 'same', from: '', base: ["  }\n", "\n", "  clear() {\n", "    this.regions.clear();\n", "  }\n", "}\n"], ours: ["  }\n", "\n", "  clear() {\n", "    this.regions.clear();\n", "  }\n", "}\n"], theirs: ["  }\n", "\n", "  clear() {\n", "    this.regions.clear();\n", "  }\n", "}\n"] },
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
        id: args.id, shortId: args.id.slice(0, 7), parents: ['b'.repeat(40)], author: 'Maarten Trekop', email: 'maarten@example.com', time: ago(4),
        committer: 'Maarten Trekop', commitTime: ago(4), subject: 'TRAIL-142 Cache map tiles for offline use',
        body: 'Tiles of downloaded regions are kept in IndexedDB, so the map keeps\nworking on the trail without a connection.',
        branches: ['feature/TRAIL-142-offline-maps'], tags: [], isHead: true,
        files: [
          { status: 'modified', path: 'src/map/offline-store.ts', oldPath: null, added: 7, removed: 3 },
          { status: 'added', path: 'src/map/regions.ts', oldPath: null, added: 42, removed: 0 },
          { status: 'renamed', path: 'src/map/tile-cache.ts', oldPath: 'src/tiles.ts', added: 2, removed: 2 },
          { status: 'deleted', path: 'src/legacy/tiles-v1.ts', oldPath: null, added: 0, removed: 18 },
        ],
      };
      case 'commit_diff': return diff;
      case 'azure_info': return { organization: args.account === 'work' ? 'contoso' : null };
      case 'azure_pull_requests': return { pulls: (args.role === 'review' ? reviews : pulls).filter((p) => args.state === 'all' || p.status === args.state), skipped: [] };
      default: return null;
    }
  }
  window.__TAURI__ = { core: { invoke }, event: { listen() { return Promise.resolve(() => {}); } } };
})();
