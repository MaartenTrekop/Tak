// Smoke test of the UI. Loads the build in web/dist into jsdom, replaces the Rust side
// with a fake `invoke` and checks what appears on screen and
// which commands the UI sends back.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { JSDOM } from 'jsdom';

const here = path.dirname(fileURLToPath(import.meta.url));
// jsdom does not run modules, so the bundle is loaded as a plain script (it has no import
// or export). Build first: `npm run build` in web/.
const page = (() => {
  const dist = path.join(here, '..', 'web', 'dist');
  if (!fs.existsSync(path.join(dist, 'main.js'))) {
    console.error('web/dist is missing: build the UI first with `npm run build` in web/.');
    process.exit(1);
  }
  const html = fs.readFileSync(path.join(dist, 'index.html'), 'utf8').replace(' type="module"', '');
  const test = path.join(dist, 'index.test.html');
  fs.writeFileSync(test, html);
  return test;
})();

const commit = (id, subject, extra = {}) => ({
  id: id.repeat(40).slice(0, 40), shortId: id.repeat(7).slice(0, 7), author: 'Test', time: 1700000000,
  branches: [], tags: [], isHead: false, subject, lane: 0, joins: [0], through: [], parentLanes: [0], ...extra,
});

function snapshot(overrides = {}) {
  return {
    root: '/work/customer-portal', name: 'customer-portal', branch: 'feature/x', upstream: 'origin/feature/x',
    ahead: 2, behind: 1, hasRemote: true,
    changes: [
      { path: 'src/a.rs', originalPath: null, staged: 'modified', unstaged: null, conflicted: false },
      { path: 'src/b.rs', originalPath: null, staged: null, unstaged: 'modified', conflicted: false },
      { path: 'new.txt', originalPath: null, staged: null, unstaged: 'untracked', conflicted: false },
    ],
    branches: [
      { name: 'feature/x', remote: false, upstream: 'origin/feature/x', tracking: 'counts', ahead: 2, behind: 1, isHead: true, time: 1, subject: 's' },
      { name: 'main', remote: false, upstream: 'origin/main', tracking: 'counts', ahead: 0, behind: 0, isHead: false, time: 1, subject: 's' },
      { name: 'origin/main', remote: true, upstream: null, tracking: 'none', ahead: 0, behind: 0, isHead: false, time: 1, subject: 's' },
    ],
    commits: [
      commit('a', 'work on feature', { isHead: true, branches: ['feature/x'], joins: [] }),
      commit('b', '<img src=x onerror="window.hacked=1">', { lane: 1, joins: [], through: [0], parentLanes: [0], branches: ['main', 'origin/main'] }),
      commit('c', 'first commit', { tags: ['v1.0'], parentLanes: [] }),
    ],
    accountId: null, identityName: 'Test', identityEmail: 'test@example.invalid',
    accounts: [
      { id: 'work', name: 'Test', email: 'test@work.invalid', provider: 'azure', sshKey: null, username: null },
      { id: 'personal', name: 'Test', email: 'test@personal.invalid', provider: 'github', sshKey: null, username: null },
    ],
    suggested: ['personal'],
    ...overrides,
  };
}

const calls = [];
let current = snapshot();
let failNext = null;
// Keeps a command waiting until `hold.release()`, to look at the UI while it runs.
let hold = null;
let terminalId = 6;
let rules = [];
let ruleSteps = () => [];
// Fake GitHub side for the Pipelines page.
let plInfo = { repo: null, accountId: null, hasToken: false };
let plRuns = [];
let plJobs = [];
let plInputs = null;
let plSavedToken = null;
// Fake cloning.
let clTokens = { personal: false };
let azOrgs = {};
let prList = [];
let prSkipped = [];
let prReview = [];
let fetchFailed = [];
let clFolder = '/work/projects';
const handlers = {};
// Fakes for phases 2 to 6.
let pushState = { ahead: 2, behind: 0, needsForce: false, overwritten: [], expected: null };
let remotes = [{ name: 'origin', url: 'https://example.invalid/customer-portal.git' }];
let nextConflicts = [];
let nextConflictFile = null;
const links = {};
const cloned = new Set();
const cleanupInfo = {
  branch: 'feature/x', base: '0'.repeat(40), tip: 'f'.repeat(40), dirty: false,
  commits: [
    { id: 'f'.repeat(40), shortId: 'fffffff', subject: 'fixup! Add A', message: 'fixup! Add A', author: 'Test', time: 4, pushed: false, fixupOf: 'd'.repeat(40), squash: false },
    { id: 'e'.repeat(40), shortId: 'eeeeeee', subject: 'WIP', message: 'WIP', author: 'Test', time: 3, pushed: false, fixupOf: null, squash: false },
    { id: '1'.repeat(40), shortId: '1111111', subject: 'Add B', message: 'Add B', author: 'Test', time: 2, pushed: false, fixupOf: null, squash: false },
    { id: 'd'.repeat(40), shortId: 'ddddddd', subject: 'Add A', message: 'Add A', author: 'Test', time: 1, pushed: true, fixupOf: null, squash: false },
  ],
};

// Every folder is its own repository with its own link.
function mockSnapshot(path) {
  if (path && cloned.has(path)) {
    const name = path.slice(path.lastIndexOf('/') + 1);
    return { ...current, root: path, name, accountId: links[path] ?? null, suggested: [] };
  }
  return links[current.root] && !current.accountId ? { ...current, accountId: links[current.root], suggested: [] } : current;
}

async function invoke(command, args) {
  calls.push({ command, args });
  if (failNext && failNext.command === command) {
    const error = failNext.error;
    failNext = null;
    throw error;
  }
  if (hold && hold.command === command) await hold.promise;
  switch (command) {
    case 'branch_update': {
      if (args.base === 'origin/main') return { branch: args.name, code: 'conflict', count: 1, files: ['src/a.rs'], changed: false, blocked: true };
      return { branch: args.name, code: args.apply ? 'merged' : 'would_merge', count: 3, files: [], changed: !!args.apply, blocked: false };
    }
    case 'pick_folder': return clFolder;
    case 'scan_repos': return Array.from({ length: 9 }, (_, i) => ({ name: i === 0 ? 'mortgages-api' : `repo-${i}`, path: `${args.folder}/${i === 0 ? 'mortgages-api' : `repo-${i}`}` }));
    case 'changes': { const x = mockSnapshot(args.path); return { branch: x.branch, head: x.head ?? null, upstream: x.upstream, ahead: x.ahead, behind: x.behind, changes: x.changes }; }
    case 'snapshot': return mockSnapshot(args.path);
    case 'open_repo': {
      // Like link_target in Rust: requested account, then the only one that matches the remote,
      // then the active one, otherwise the first.
      let snap = mockSnapshot(args.path);
      const ids = snap.accounts.map((a) => a.id);
      let linked = null;
      if (ids.length && !ids.includes(snap.accountId)) {
        const known = (id) => (id && ids.includes(id) ? id : null);
        linked = known(args.requested) || (snap.suggested.length === 1 ? snap.suggested[0] : null) || known(args.active) || ids[0];
        links[snap.root] = linked;
        if (snap.root === current.root) current = { ...current, accountId: linked, suggested: [] };
        snap = mockSnapshot(snap.root);
      }
      return { snapshot: snap, linked };
    }
    case 'commit': return { shortId: 'abc1234', pushed: args.push, pushError: null };
    case 'pull': return { outcome: 'merged', commits: 1, ahead: 2, behind: 1, conflicts: [] };
    case 'push': return null;
    case 'use_account': links[args.path] = args.id; if (args.path === current.root) current = { ...current, accountId: args.id, suggested: [] }; return [];
    case 'list_accounts': return current.accounts;
    case 'switch_branch': return 'main';
    case 'term_open': terminalId += 1; return terminalId;
    case 'diff_view':
    case 'file_diff': return {
      lines: [
        { kind: 'hunk', text: '@@ -1,2 +1,2 @@' }, { kind: 'context', text: 'fn main() {' },
        { kind: 'removed', text: `    old(); // ${args.file}` }, { kind: 'added', text: '    <b>new</b>();' },
      ],
      added: 1, removed: 1, binary: args.file.endsWith('.bin'), truncated: false,
    };
    case 'rules_list': return rules;
    case 'rule_save': rules = [...rules.filter((r) => r.id !== args.rule.id), args.rule]; return null;
    case 'rule_remove': rules = rules.filter((r) => r.id !== args.id); return null;
    case 'rule_run': return ruleSteps(args.apply);
    case 'pipelines_info': return { ...plInfo };
    case 'account_has_token': return !!clTokens[args.account];
    case 'history_search': return args.query === 'nothing' ? [] : [
      commit('d', `found: ${args.query} in ${args.field}`, { joins: [], parentLanes: [] }),
      commit('e', 'second hit', { joins: [], parentLanes: [], author: 'Sanne' }),
    ];
    case 'commit_details': return {
      id: args.id, shortId: args.id.slice(0, 7), parents: args.id.startsWith('a') ? ['b'.repeat(40)] : ['c'.repeat(40), 'f'.repeat(40)],
      author: 'Maarten', email: 'm@example.invalid', time: 1800000000, committer: 'Maarten', commitTime: 1800000000,
      subject: 'show <b>status</b>', body: 'Longer explanation.\nSecond line.', branches: ['feature/x'], tags: ['v1.0'], isHead: true,
      files: [
        { status: 'modified', path: 'src/a.rs', oldPath: null, added: 2, removed: 1 },
        { status: 'renamed', path: 'src/lib/b.rs', oldPath: 'src/b.rs', added: 1, removed: 0 },
        { status: 'added', path: 'logo.png', oldPath: null, added: null, removed: null },
        { status: 'deleted', path: 'old.rs', oldPath: null, added: 0, removed: 4 },
      ],
    };
    case 'commit_diff': return { lines: [{ kind: 'hunk', text: '@@ -1 +1 @@' }, { kind: 'added', text: `new in ${args.file} <i>x</i>` }], added: 1, removed: 0, binary: args.file.endsWith('.png'), truncated: false };
    case 'file_history': return [
      { commit: commit('a', 'show status', { joins: [], parentLanes: [] }), path: args.file, oldPath: 'src/b.rs', added: 1, removed: 0 },
      { commit: commit('c', 'initial setup', { joins: [], parentLanes: [], author: 'Daan' }), path: 'src/b.rs', oldPath: null, added: 4, removed: 0 },
    ];
    case 'blame': return {
      lines: [
        { commit: 'c'.repeat(40), line: 1, text: 'fn b() {}' }, { commit: 'c'.repeat(40), line: 2, text: 'fn c() {}' },
        { commit: 'a'.repeat(40), line: 3, text: 'fn <b>f</b>() {}' }, { commit: '0'.repeat(40), line: 4, text: 'not yet' },
      ],
      commits: [
        { id: 'c'.repeat(40), shortId: 'ccccccc', author: 'Daan', time: 1700000000, summary: 'initial setup', uncommitted: false },
        { id: 'a'.repeat(40), shortId: 'aaaaaaa', author: 'Maarten', time: 1800000000, summary: 'show status', uncommitted: false },
        { id: '0'.repeat(40), shortId: '0000000', author: 'Not Committed Yet', time: 1800000100, summary: '', uncommitted: true },
      ],
      truncated: false,
    };
    case 'account_repos': return [
      { fullName: 'maarten/recipe-api', name: 'recipe-api', owner: 'maarten', description: 'C# API for recipes', private: true, fork: false, archived: false, pushedAt: '2026-11-16T10:00:00Z' },
      { fullName: 'maarten/ReelStopper', name: 'ReelStopper', owner: 'maarten', description: '<b>Android</b>', private: false, fork: false, archived: false, pushedAt: '2026-11-10T10:00:00Z' },
      { fullName: 'topicus/old', name: 'old', owner: 'topicus', description: '', private: false, fork: true, archived: true, pushedAt: '2025-01-01T10:00:00Z' },
    ];
    case 'azure_info': return { organization: azOrgs[args.account] ?? null };
    case 'azure_connect': azOrgs[args.account] = args.organization.replace('https://dev.azure.com/', ''); return [azOrgs[args.account], 2];
    case 'azure_disconnect': delete azOrgs[args.account]; return null;
    case 'azure_pull_requests': return { pulls: (args.role === 'review' ? prReview : prList).filter((p) => args.state === 'all' || p.status === args.state), skipped: prSkipped };
    case 'open_azure': return null;
    case 'azure_repos': return [
      { id: 'r1', fullName: 'Mortgages/mortgages-api', name: 'mortgages-api', project: 'Mortgages', defaultBranch: 'main', size: 3 * 1024 * 1024 },
      { id: 'r2', fullName: 'Mortgages/<b>web</b>', name: 'web', project: 'Mortgages', defaultBranch: 'develop', size: 2048 },
    ];
    case 'azure_clone': cloned.add(`${args.parent}/${args.name}`); links[`${args.parent}/${args.name}`] = args.account; return { path: `${args.parent}/${args.name}`, warnings: [] };
    case 'clone_from_url': cloned.add(`${args.parent}/${args.name}`); links[`${args.parent}/${args.name}`] = args.account; return { path: `${args.parent}/${args.name}`, warnings: args.url.includes('github.com') && args.account === 'work' ? [{ code: 'clone_other_provider', message: 'x', arg: 'GitHub' }] : [] };
    case 'clone_repo': cloned.add(`${args.parent}/${args.name}`); links[`${args.parent}/${args.name}`] = args.account; return { path: `${args.parent}/${args.name}`, warnings: [] };
    case 'pipelines_token_save': plSavedToken = args.token; plInfo = { ...plInfo, hasToken: true }; clTokens[args.account] = true; return 'maarten';
    case 'pipelines_token_remove': plInfo = { ...plInfo, hasToken: false }; return null;
    case 'pipelines_runs': return plRuns.filter((r) => !args.branch || r.branch === args.branch);
    case 'pipelines_jobs': return plJobs;
    case 'pipelines_log': return { lines: [{ kind: 'group', text: 'Run cargo test' }, { kind: 'normal', text: '<b>test</b> ... FAILED' }, { kind: 'error', text: 'Process completed with exit code 101.' }], truncated: false };
    case 'pipelines_workflows': return [{ id: 5, name: 'Deploy', path: '.github/workflows/deploy.yml' }, { id: 6, name: 'CI', path: '.github/workflows/ci.yml' }];
    case 'pipelines_inputs': return args.workflow.endsWith('ci.yml') ? null : plInputs;
    case 'push_state': return pushState;
    case 'branch_create': return args.publish ? `origin/${args.name}` : null;
    case 'branch_publish': return `origin/${args.name}`;
    case 'branch_delete_check': return { onlyHere: [commit('9', 'only here', { joins: [], parentLanes: [] })], isCurrent: false, upstream: 'origin/main' };
    case 'branch_delete': return '9'.repeat(40);
    case 'remotes_list': return remotes;
    case 'remote_add': remotes = [...remotes, { name: args.name, url: args.url }]; return null;
    case 'merge_check': return { incoming: 3, outgoing: 2, outgoingPushed: 1, conflicts: ['src/a.rs'], dirty: false, fastForward: false };
    case 'merge':
    case 'rebase':
    case 'cherry_pick':
    case 'revert':
    case 'stash_pop':
    case 'op_continue': return { conflicts: nextConflicts };
    case 'pick_check': return [];
    case 'reset_check': return { removed: [commit('a', 'work on feature', { joins: [], parentLanes: [] })], pushed: 1, dirty: true };
    case 'fetch': return fetchFailed;
    case 'last_commit': return { id: 'a'.repeat(40), message: 'previous message', pushed: true };
    case 'amend': return 'fff0000';
    case 'conflict_file': return nextConflictFile || {
      path: args.file, hasOurs: true, hasTheirs: true,
      segments: [
        { kind: 'text', text: 'begin\n', ours: '', base: null, theirs: '', oursLabel: '', theirsLabel: '' },
        { kind: 'conflict', text: '', ours: 'my <b>line</b>\n', base: null, theirs: 'their line\n', oursLabel: 'HEAD', theirsLabel: 'main' },
        { kind: 'text', text: 'end\n', ours: '', base: null, theirs: '', oursLabel: '', theirsLabel: '' },
      ],
      threeWay: [
        { kind: 'auto', from: 'theirs', base: [], ours: [], theirs: ['// header\n'] },
        { kind: 'same', from: '', base: ['begin\n'], ours: ['begin\n'], theirs: ['begin\n'] },
        { kind: 'conflict', from: '', base: ['old line\n'], ours: ['my <b>line</b>\n'], theirs: ['their line\n'] },
        { kind: 'same', from: '', base: ['end\n'], ours: ['end\n'], theirs: ['end\n'] },
      ],
    };
    case 'cleanup_default': return 'd'.repeat(40);
    case 'cleanup_info': return cleanupInfo;
    case 'cleanup_preview': {
      const groups = [];
      for (const st of args.steps) {
        if (st.action === 'drop') continue;
        if ((st.action === 'squash' || st.action === 'fixup') && groups.length) groups[groups.length - 1].ids.push(st.id);
        else groups.push({ ids: [st.id], subject: (st.message || cleanupInfo.commits.find((c) => c.id === st.id).subject).split('\n')[0], message: st.message || 'message' });
      }
      const original = [...cleanupInfo.commits].reverse().map((c) => c.id);
      const changed = args.steps.some((st, i) => st.id !== original[i] || st.action !== 'pick');
      return { result: groups.reverse(), conflictAt: null, conflictFiles: [], sameFiles: !args.steps.some((st) => st.action === 'drop'), changed, rewritesPushed: false };
    }
    case 'cleanup_apply': return { conflicts: [], oldTip: 'f'.repeat(40), newTip: 'e'.repeat(40) };
    case 'commit_fixup': return 'abc1234';
    case 'repo_remove_check': return { changes: 2, unpushed: [{ branch: 'feature/x', count: 2 }], stashes: 1 };
    default: return null;
  }
}

const dom = await JSDOM.fromFile(page, {
  runScripts: 'dangerously',
  resources: 'usable',
  pretendToBeVisual: true,
  beforeParse(window) {
    window.__TAURI__ = {
      core: { invoke },
      event: { listen(name, handler) { handlers[name] = handler; return Promise.resolve(() => {}); } },
    };
    // jsdom does not know matchMedia; xterm.js uses it to ask for the pixel density.
    if (!window.matchMedia) {
      window.matchMedia = () => ({ matches: false, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {} });
    }
    // jsdom knows <dialog> but does not show it; for this test open/closed is enough.
    const proto = window.HTMLDialogElement && window.HTMLDialogElement.prototype;
    if (proto && !proto.showModal) {
      proto.showModal = function () { this.setAttribute('open', ''); };
      proto.close = function () { this.removeAttribute('open'); };
    }
  },
});
const { window } = dom;
const { document } = window;
const $ = (id) => document.getElementById(id);
const tick = () => new Promise((resolve) => setTimeout(resolve, 20));
const last = (command) => calls.filter((c) => c.command === command).at(-1);
// Objects from the window have their own Object prototype; compare them as plain data.
const plain = (value) => JSON.parse(JSON.stringify(value));

await new Promise((resolve) => window.addEventListener('load', resolve));
await tick();

// 1. Without a repository: only the welcome screen.
assert.equal($('welcome').hidden, false);
assert.equal($('work').hidden, true);
assert.equal($('fetch-btn').disabled, true);

// 2. Choosing a folder opens the repository and renders everything.
$('welcome-open').click();
await tick(); await tick();
assert.equal($('welcome').hidden, true);
assert.equal($('work').hidden, false);
assert.equal($('repo-name').textContent, 'customer-portal');
assert.equal($('repo-branch').textContent, 'feature/x');
assert.equal(document.querySelectorAll('.branch').length, 3);
assert.equal(document.querySelectorAll('.commit').length, 3);
assert.equal(document.querySelectorAll('.file').length, 3);
assert.equal($('all-check').indeterminate, true, 'partly staged');
assert.match($('hist-meta').textContent, /feature\/x · Current · 2 ahead · 1 behind/);
assert.equal($('acc-label').textContent, 'personal · GitHub', 'linked to the account that matches the remote');
assert.equal(document.documentElement.lang, 'en');
assert.equal($('fetch-btn').getAttribute('aria-label'), 'Fetch all');

// 3. Text from the repository is never read as HTML.
assert.equal(document.querySelectorAll('#commit-list img').length, 0);
assert.equal(window.hacked, undefined);
assert.ok($('commit-list').textContent.includes('<img src=x'));

// 4. The graph draws a dot per commit; the second row has a passing line.
const rows = [...document.querySelectorAll('.commit svg')];
assert.ok(rows.every((svg) => svg.querySelectorAll('circle').length >= 1));
assert.equal(rows[1].querySelectorAll('path').length, 2);

// 5. Committing is only possible with a message.
assert.equal($('commit-btn').disabled, true);
assert.equal($('commit-hint').textContent, '', 'no explanation below the button');
$('commit-msg').value = 'my change';
$('commit-msg').dispatchEvent(new window.Event('input'));
assert.equal($('commit-btn').disabled, false);

// 6. A checkbox on an unstaged file stages exactly that file.
const boxes = [...document.querySelectorAll('.file input')];
assert.deepEqual(boxes.map((b) => b.checked), [true, false, false]);
boxes[1].click();
await tick();
assert.deepEqual(plain(last('stage').args), { path: '/work/customer-portal', files: ['src/b.rs'] });
// Unchecking a staged file unstages it.
document.querySelectorAll('.file input')[0].click();
await tick();
assert.deepEqual(plain(last('unstage').args), { path: '/work/customer-portal', files: ['src/a.rs'] });

// 7. Committing with "push right away" sends both and reports the result.
$('push-after').click();
assert.equal($('commit-btn').textContent, 'Commit and push');
$('commit-btn').click();
await tick(); await tick();
assert.deepEqual(plain(last('commit').args), { path: '/work/customer-portal', message: 'my change', push: true });
assert.equal($('commit-msg').value, '');
assert.equal($('toast').hidden, false);
assert.equal($('toast-text').textContent, 'Created commit abc1234 and pushed it.');

// 8. Pulling with diverged history merges the upstream in, like Fork.
$('pull-btn').click();
await tick(); await tick();
assert.equal($('toast-text').textContent, 'Pulled 1 commit and merged with your 2 local commits.');

// 9. An error stays as a warning and does not block the UI.
failNext = { command: 'fetch', error: { code: 'git_failed', message: 'git fetch failed (exit code 128): no connection', arg: null } };
$('fetch-btn').click();
await tick(); await tick();
assert.equal($('toast').getAttribute('role'), 'alert');
assert.match($('toast-text').textContent, /no connection/);
assert.equal($('fetch-btn').disabled, false);
$('toast-close').click();
assert.equal($('toast').hidden, true);

// 10. Selecting another branch offers a checkout.
assert.equal($('switch-btn').hidden, true);
[...document.querySelectorAll('.branch-main')].find((b) => b.textContent.includes('main')).click();
assert.equal($('switch-btn').hidden, false);
assert.equal($('switch-btn').textContent, 'Check out: main');
$('switch-btn').click();
await tick(); await tick();
assert.deepEqual(plain(last('switch_branch').args), { path: '/work/customer-portal', name: 'main' });

// 11. Pinning puts a branch at the top of its own section, not in a separate group.
assert.equal(document.querySelectorAll('.group').length, 3);
assert.equal(document.querySelector('.pinned-block'), null);
[...document.querySelectorAll('.group')][0].querySelectorAll('.branch .pin')[1].click();
assert.equal(document.querySelectorAll('.group').length, 3);
const block = [...document.querySelectorAll('.group')][0].querySelector('.pinned-block');
assert.equal(block.querySelector('.name').textContent, 'main');
assert.equal(block.querySelector('.pin').getAttribute('aria-pressed'), 'true');

// 12. A repository always belongs to an account: on opening it is linked to the account
// that matches the remote. The account menu switches accounts and can move the repository.
assert.equal(links['/work/customer-portal'], 'personal', 'linked on opening');
assert.equal(calls.some((c) => c.command === 'use_account'), false, 'linking happens in open_repo');
assert.equal($('acc-label').textContent, 'personal · GitHub');
$('acc-btn').click();
assert.equal($('acc-menu').hidden, false);
assert.match($('acc-list').textContent, /work · Azure DevOps.*no repository open.*personal · GitHub.*customer-portal/);
assert.equal($('acc-move').hidden, false);
assert.equal($('acc-move-title').textContent, 'Move customer-portal to another account');
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Escape' }));
assert.equal($('acc-menu').hidden, true);
$('acc-btn').click();
$('acc-move-list').querySelector('.item').click();
await tick(); await tick();
assert.deepEqual(plain(last('use_account').args), { path: '/work/customer-portal', id: 'work' });

// 13. The active account is in the top bar.
assert.equal($('acc-label').textContent, 'work · Azure DevOps');
assert.match($('toast-text').textContent, /customer-portal now belongs to account work/);

// 14. A clean working tree and a conflict.
current = snapshot({ changes: [] });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
assert.match($('file-list').textContent, /No local changes/);
assert.equal($('all-row').hidden, true);
current = snapshot({ changes: [{ path: 'src/a.rs', originalPath: null, staged: null, unstaged: null, conflicted: true }] });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
assert.equal(document.querySelector('.file input').disabled, true);
assert.equal($('commit-hint').textContent, 'Resolve 1 conflict first.');

// 15. Theme and collapsing the history.
$('theme-btn').click();
assert.equal($('app').className, 'tak light');
$('hist-toggle').click();
assert.equal($('commit-wrap').hidden, true);
assert.equal($('hist-toggle').getAttribute('aria-expanded'), 'false');

// 16. Managing accounts: saving sends the form.
$('acc-btn').click();
$('acc-manage').click();
await tick();
assert.equal($('acc-dialog').hasAttribute('open'), true);
$('f-id').value = 'new'; $('f-name').value = 'Name'; $('f-email').value = 'n@example.invalid'; $('f-provider').value = 'github';
$('acc-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick();
assert.deepEqual(plain(last('save_account').args.account), { id: 'new', provider: 'github', name: 'Name', email: 'n@example.invalid', sshKey: null, username: null });

$('acc-dialog-close').click();

// 17. Language: English is the default; choosing Dutch translates fixed and rendered text.
current = snapshot();
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
$('settings-btn').click();
assert.equal($('settings-dialog').hasAttribute('open'), true);
assert.equal($('s-lang').value, 'en');
$('s-lang').value = 'nl';
$('s-lang').dispatchEvent(new window.Event('change'));
assert.equal(document.documentElement.lang, 'nl');
assert.equal($('fetch-btn').getAttribute('aria-label'), 'Alles ophalen');
assert.equal($('commit-msg').placeholder, 'Wat heb je veranderd?');
assert.equal($('settings-title').textContent, 'Instellingen');
// A refusal from the Rust side arrives in the chosen language.
failNext = { command: 'push', error: { code: 'no_upstream', message: 'this branch has no upstream; push it first', arg: null } };
$('push-btn').click();
await tick(); await tick();
assert.equal($('toast-text').textContent, 'Deze branch heeft geen upstream. Push hem eerst.');
$('s-lang').value = 'en';
$('s-lang').dispatchEvent(new window.Event('change'));
assert.equal($('fetch-btn').getAttribute('aria-label'), 'Fetch all');
failNext = { command: 'push', error: { code: 'no_upstream', message: 'this branch has no upstream; push it first', arg: null } };
$('push-btn').click();
await tick(); await tick();
assert.equal($('toast-text').textContent, 'This branch has no upstream. Push it first.');
// An unknown code falls back to the English text from the Rust side.
failNext = { command: 'push', error: { code: 'git_failed', message: 'git push failed (exit code 1): rejected', arg: null } };
$('push-btn').click();
await tick(); await tick();
assert.equal($('toast-text').textContent, 'git push failed (exit code 1): rejected');
$('settings-close').click();

// 18. Terminal: start a shell, show output, send keys back and report the end.
const terminals = [];
class FakeTerminal {
  constructor() { this.cols = 100; this.rows = 30; this.written = []; this.options = {}; terminals.push(this); }
  loadAddon() {}
  open(element) { this.element = element; }
  write(data) { this.written.push(typeof data === 'string' ? data : new window.TextDecoder().decode(data)); }
  onData(handler) { this.dataHandler = handler; }
  onResize(handler) { this.resizeHandler = handler; }
  focus() {}
  dispose() { this.disposed = true; }
}
window.Terminal = FakeTerminal;
window.FitAddon = { FitAddon: class { fit() {} } };

assert.equal($('page-terminal').hidden, true);
assert.equal(document.getElementById('lazygit-btn'), null, 'no lazygit button');
$('nav-terminal').click();
await tick(); await tick();
assert.equal($('page-terminal').hidden, false);
assert.equal($('page-history').hidden, true);
assert.equal($('nav-terminal').getAttribute('aria-current'), 'page');
assert.equal(document.getElementById('tab-lazygit'), null, 'no lazygit tab');
assert.deepEqual(plain(last('term_open').args), { path: '/work/customer-portal', program: 'shell', cols: 100, rows: 30 });
handlers['term-data']({ payload: { id: 7, data: Buffer.from('status: done').toString('base64') } });
assert.equal(terminals[0].written.join(''), 'status: done');
terminals[0].dataHandler('q');
await tick();
assert.deepEqual(plain(last('term_write').args), { id: 7, data: 'q' });
terminals[0].resizeHandler({ cols: 120, rows: 40 });
await tick();
assert.deepEqual(plain(last('term_resize').args), { id: 7, cols: 120, rows: 40 });
handlers['term-exit']({ payload: { id: 7 } });
await tick();
assert.match(terminals[0].written.join(''), /\[process ended\]/);

// A stopped shell starts again; output that arrives before the number is known is not lost.
handlers['term-data']({ payload: { id: 8, data: Buffer.from('early').toString('base64') } });
$('nav-terminal').click();
await tick(); await tick();
assert.equal(terminals.length, 2);
assert.equal(last('term_open').args.program, 'shell');
assert.equal(terminals.at(-1).written.join(''), 'early');

// The shell cannot start: a clear message.
handlers['term-exit']({ payload: { id: 8 } });
await tick();
failNext = { command: 'term_open', error: { code: 'terminal_spawn', message: 'could not start bash: not found', arg: 'bash' } };
$('nav-terminal').click();
await tick(); await tick();
assert.equal($('toast-text').textContent, 'Could not start bash. Is it installed and on your PATH?');

// The terminal is a page of its own: going back to History hides it and refreshes the repository.
const snapshotsBefore = calls.filter((c) => c.command === 'snapshot').length;
$('nav-history').click();
await tick(); await tick();
assert.equal($('page-terminal').hidden, true);
assert.equal($('page-history').hidden, false);
assert.equal(calls.filter((c) => c.command === 'snapshot').length, snapshotsBefore + 1);

// 19. Preview: the first file is selected; a click on a name shows that file.
current = snapshot();
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
assert.equal($('preview-path').textContent, 'src/a.rs');
assert.equal($('preview-stats').textContent, '+1 −1');
assert.equal(document.querySelectorAll('#preview .dl').length, 4);
assert.equal(document.querySelector('#preview .dl.added').textContent, '+    <b>new</b>();');
assert.equal(document.querySelectorAll('#preview b').length, 0, 'file content is text, not HTML');
[...document.querySelectorAll('.file-main')].find((b) => b.textContent.includes('new.txt')).click();
await tick();
assert.deepEqual(plain(last('diff_view').args), { path: '/work/customer-portal', file: 'new.txt', staged: false });
assert.equal($('preview-path').textContent, 'new.txt');
assert.equal(document.querySelector('.file.selected .path').textContent, 'new.txt');
assert.match(document.querySelector('#preview .dl.removed').textContent, /new\.txt/);
// Selecting does not stage.
assert.equal(calls.filter((c) => c.command === 'stage').length, 1);
// A clean working tree: no file to show.
current = snapshot({ changes: [] });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
assert.equal($('preview').textContent, 'Select a file to see its changes.');
current = snapshot();
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();

// 20. Rules: a page of its own with a form, check, run and run after fetch.
assert.equal($('page-rules').hidden, true);
$('nav-rules').click();
assert.equal($('page-rules').hidden, false);
assert.equal($('page-history').hidden, true);
assert.equal($('nav-rules').getAttribute('aria-current'), 'page');
assert.match($('rule-list').textContent, /No rules yet/);
$('rule-new').click();
assert.equal($('rule-form').hidden, false);
$('r-name').value = 'Update feature branches';
$('r-action').value = 'merge-base';
$('r-pattern').value = 'feature/*';
$('r-base').value = 'main';
$('rule-form').dispatchEvent(new window.Event('input'));
assert.equal($('rule-preview').textContent, 'After every fetch: merge main into feature/*.');
assert.equal($('r-base-field').hidden, false);
$('rule-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick();
assert.deepEqual(plain(last('rule_save').args.rule), {
  id: 'update-feature-branches', name: 'Update feature branches', action: 'merge-base',
  pattern: 'feature/*', base: 'main', trigger: 'after-fetch', enabled: true,
});
assert.equal(document.querySelectorAll('.rule').length, 1);
assert.match($('rules-summary').textContent, /^1 rule · 0 stopped/);
assert.match(document.querySelector('.rule-status').textContent, /Not run yet/);

// Check is a dry run.
ruleSteps = (apply) => [
  { branch: 'feature/clean', code: apply ? 'merged' : 'would_merge', count: 2, files: [], changed: apply, blocked: false },
  { branch: 'feature/clash', code: 'conflict', count: 2, files: ['src/a.rs', 'src/b.rs'], changed: false, blocked: true },
];
const ruleButton = (label) => [...document.querySelectorAll('.rule .btn')].find((b) => b.textContent === label);
ruleButton('Check').click();
await tick(); await tick();
assert.deepEqual(plain(last('rule_run').args), { path: '/work/customer-portal', id: 'update-feature-branches', apply: false });
assert.equal($('rule-result').hidden, false);
assert.match($('rule-result-kind').textContent, /^Check \(nothing was changed\) · last run /);
assert.equal($('rule-terminal').hidden, false);
assert.match($('rule-steps').textContent, /feature\/cleanWould merge 2 commits from the base/);
assert.match($('rule-steps').textContent, /feature\/clashStopped: conflict in 2 filessrc\/a\.rssrc\/b\.rs/);
assert.match(document.querySelector('.rule-status').textContent, /Stopped for 1 branch/);
assert.equal($('nav-rules-badge').hidden, false);
assert.equal($('nav-rules-badge').textContent, '1 stopped');

// The page list collapses to a row of icon buttons; the badge stays.
$('nav-toggle').click();
await tick();
assert.equal($('nav-toggle').getAttribute('aria-expanded'), 'false');
assert.ok(document.querySelector('.nav').classList.contains('compact'));
assert.equal($('nav-rules').getAttribute('title'), 'Rules');
assert.equal($('nav-rules-badge').hidden, false);
$('nav-toggle').click();
await tick();
assert.equal($('nav-toggle').getAttribute('aria-expanded'), 'true');
assert.ok(!document.querySelector('.nav').classList.contains('compact'));
assert.equal($('nav-rules').getAttribute('title'), null);

// The whole sidebar minimises to a column of icons, and back with Ctrl+\ or a section icon.
const side = () => document.querySelector('aside.side');
$('side-toggle').click();
await tick();
assert.ok(side().classList.contains('rail'));
assert.equal($('side-resize').hidden, true);
assert.equal($('branch-groups'), null);
assert.equal($('nav-rules').getAttribute('aria-label'), 'Rules, 1 stopped');
assert.ok($('nav-rules-badge'));
assert.match($('rail-local').getAttribute('aria-label'), /^Branches · local: \d+/);
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: '\\', ctrlKey: true, bubbles: true }));
await tick();
assert.ok(!side().classList.contains('rail'));
assert.ok($('branch-groups'));
$('side-toggle').click();
await tick();
$('rail-stashes').click();
await tick();
assert.ok(!side().classList.contains('rail'));
assert.equal($('side-resize').hidden, false);

// Pull and push sit in the top bar next to fetch, with what is waiting on either side.
assert.ok($('pull-btn').closest('.sync'), 'pull is in the sync group of the top bar');
assert.ok($('push-btn').closest('.sync'));
assert.equal($('history').querySelector('#pull-btn'), null, 'no longer in the history panel');
assert.equal($('pull-count').textContent, '1');
assert.equal($('push-count').textContent, '2');
assert.equal($('pull-btn').getAttribute('aria-label'), 'Pull: 1 new on origin');
assert.equal($('push-btn').getAttribute('aria-label'), 'Push: 2 not on origin yet');

// VS Code opens the root of the open repository, from the top bar or with Ctrl+Shift+E.
$('vscode-btn').click();
await tick();
const vscodePath = last('open_in_vscode').args.path;
assert.ok(vscodePath);
assert.match($('vscode-btn').getAttribute('title'), /^Open in VS Code \(Ctrl\+Shift\+E\)$/);
const vscodeCalls = calls.filter((c) => c.command === 'open_in_vscode').length;
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'E', ctrlKey: true, shiftKey: true, bubbles: true }));
await tick();
assert.equal(calls.filter((c) => c.command === 'open_in_vscode').length, vscodeCalls + 1);

// Run applies and refreshes.
ruleButton('Run').click();
await tick(); await tick();
assert.equal(last('rule_run').args.apply, true);
assert.match($('rule-result-kind').textContent, /^Result · last run /);
assert.match($('rule-steps').textContent, /Merged 2 commits from the base/);

// After a fetch the rules waiting for it run, and the message says what happened.
$('nav-history').click();
const runsBefore = calls.filter((c) => c.command === 'rule_run').length;
$('fetch-btn').click();
await tick(); await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'rule_run').length, runsBefore + 1);
assert.equal($('toast-text').textContent, 'Fetched. Rules updated 1 branch and stopped for 1 branch. See Rules.');

// Pause and delete.
$('nav-rules').click();
ruleButton('Pause').click();
await tick(); await tick();
assert.equal(last('rule_save').args.rule.enabled, false);
assert.match(document.querySelector('.rule-status').textContent, /Paused/);
assert.equal($('nav-rules-badge').hidden, true);
document.querySelector('.rule .btn.icon').click();
await tick(); await tick();
assert.equal(last('rule_remove').args.id, 'update-feature-branches');
assert.equal(document.querySelectorAll('.rule').length, 0);

// An invalid rule: the message from the Rust side appears in the form.
$('rule-new').click();
$('r-name').value = '!!!';
failNext = { command: 'rule_save', error: { code: 'rule_id', message: 'invalid rule', arg: null } };
$('rule-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick();
assert.equal($('rule-form-note').textContent, 'Give the rule a name with at least one letter or digit.');

// 21. Auto fetch: off by default, and fetches by itself after the configured number of minutes.
const fetches = () => calls.filter((c) => c.command === 'fetch').length;
const realNow = window.Date.now;
let before = fetches();
window.Date.now = () => realNow() + 60 * 60000;
window.dispatchEvent(new window.Event('tak:tick'));
await tick(); await tick();
assert.equal(fetches(), before, 'off is off');
window.Date.now = realNow;
assert.equal($('s-autofetch').value, '0');
$('s-autofetch').value = '5';
$('s-autofetch').dispatchEvent(new window.Event('change'));
window.dispatchEvent(new window.Event('tak:tick'));
await tick(); await tick();
assert.equal(fetches(), before, 'not yet five minutes passed');
window.Date.now = () => realNow() + 6 * 60000;
window.dispatchEvent(new window.Event('tak:tick'));
await tick(); await tick();
assert.equal(fetches(), before + 1);
// A failed attempt in the background gives no error message.
$('toast-close').click();
window.Date.now = () => realNow() + 20 * 60000;
failNext = { command: 'fetch', error: { code: 'git_failed', message: 'no network', arg: null } };
window.dispatchEvent(new window.Event('tak:tick'));
await tick(); await tick();
assert.equal($('toast').hidden, true);
assert.equal($('fetch-btn').disabled, false);
window.Date.now = realNow;

// 22. Branches are grouped by the parts of their name; a group can be expanded and collapsed.
const tak = (name, remote = false, extra = {}) => ({ name, remote, upstream: null, tracking: 'none', ahead: 0, behind: 0, isHead: false, time: 1700000000, subject: 's', ...extra });
current = snapshot({
  branch: 'main',
  branches: [
    tak('main', false, { isHead: true }),
    tak('feature/mortgages/rate'), tak('feature/mortgages/duration'), tak('feature/billing/ideal'),
    tak('bugfix/mortgages/rounding'),
    tak('origin/main', true), tak('origin/feature/mortgages/rate', true), tak('origin/feature/mortgages/new', true, { time: 1700000500 }),
    tak('origin/feature/billing/ideal', true), tak('origin/bugfix/mortgages/rounding', true),
  ],
});
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
const groupOf = (label) => [...document.querySelectorAll('.group')].find((g) => g.querySelector('.group-head').textContent.includes(label));
const folderHead = (root, name) => [...root.querySelectorAll('.folder-head')].find((b) => b.querySelector('.name').textContent === name);
const names = (root) => [...root.querySelectorAll('.branch .name')].map((n) => n.textContent);
const localGroup = () => groupOf('Branches · local');
assert.ok(folderHead(localGroup(), 'feature'), 'feature is a group');
assert.ok(folderHead(localGroup(), 'mortgages'), 'the team is a group inside feature');
// A group with one branch does not become a group: the branch is shown with its path.
assert.ok(names(localGroup()).includes('bugfix/mortgages/rounding'));
assert.ok(names(localGroup()).includes('billing/ideal'));
assert.ok(names(localGroup()).includes('rate'));
// Remote groups are collapsed by default.
assert.equal(folderHead(groupOf('Branches · remote'), 'feature').getAttribute('aria-expanded'), 'false');
assert.deepEqual(names(groupOf('Branches · remote')), ['bugfix/mortgages/rounding', 'main']);
folderHead(localGroup(), 'feature').click();
assert.equal(folderHead(localGroup(), 'feature').getAttribute('aria-expanded'), 'false');
assert.equal(names(localGroup()).includes('rate'), false);
folderHead(localGroup(), 'feature').click();

// 23. A pinned group is at the top of its own section and no longer in its old place.
assert.equal(groupOf('Pinned'), undefined);
folderHead(localGroup(), 'mortgages').parentElement.querySelector('.pin').click();
const localBlock = localGroup().querySelector('.pinned-block');
assert.ok(folderHead(localBlock, 'feature/mortgages'));
assert.deepEqual(names(localBlock), ['duration', 'rate', 'main'], 'first the pinned group, then the pinned branch from step 11');
assert.equal(folderHead(localGroup(), 'mortgages'), undefined, 'no longer under feature');
assert.equal(groupOf('Branches · remote').querySelector('.pinned-block'), null, 'the remote section stays as it was');
// Pinning in the remote section keeps the group at the top of the remote section, and expanded.
const remoteGroup = () => groupOf('Branches · remote');
folderHead(remoteGroup(), 'feature').click();
folderHead(remoteGroup(), 'mortgages').parentElement.querySelector('.pin').click();
const remoteBlock = remoteGroup().querySelector('.pinned-block');
assert.ok(folderHead(remoteBlock, 'feature/mortgages'));
assert.equal(folderHead(remoteBlock, 'feature/mortgages').getAttribute('aria-expanded'), 'true');
assert.deepEqual(names(remoteBlock), ['new', 'rate']);
assert.equal(remoteGroup().querySelector('.folder-kids .pinned-block'), null);
// Unpinning puts the group back in its place.
folderHead(remoteBlock, 'feature/mortgages').parentElement.querySelector('.pin').click();
assert.equal(remoteGroup().querySelector('.pinned-block'), null);
assert.ok(folderHead(remoteGroup(), 'mortgages'));

// 24. Searching for a remote branch and checking it out.
$('find-open').click();
assert.equal($('find-dialog').hasAttribute('open'), true);
assert.match($('find-count').textContent, /^5 of 5 remote/);
$('find-input').value = 'mort new';
$('find-input').dispatchEvent(new window.Event('input'));
assert.match($('find-count').textContent, /^1 of 5 remote/);
assert.match($('find-list').textContent, /origin\/feature\/mortgages\/new.*new local branch/);
$('find-input').value = 'mortgages';
$('find-input').dispatchEvent(new window.Event('input'));
// The newest is at the top; arrow down selects the next.
assert.match($('find-list').querySelector('.current').textContent, /new/);
$('find-input').dispatchEvent(new window.KeyboardEvent('keydown', { key: 'ArrowDown' }));
const chosen = $('find-list').querySelector('.current .name').textContent;
assert.notEqual(chosen, 'origin/feature/mortgages/new');
$('find-input').dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Enter' }));
await tick(); await tick();
assert.equal($('find-dialog').hasAttribute('open'), false);
assert.deepEqual(plain(last('switch_branch').args), { path: '/work/customer-portal', name: chosen });
// Ctrl+K opens the search again; without a match there is an explanation.
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'k', ctrlKey: true }));
assert.equal($('find-dialog').hasAttribute('open'), true);
$('find-input').value = 'does-not-exist';
$('find-input').dispatchEvent(new window.Event('input'));
assert.equal($('find-list').textContent, 'No remote branch matches.');
$('find-close').click();

// 25. The width of the branch list can be adjusted and is remembered.
const handle = $('side-resize');
handle.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'ArrowRight' }));
assert.equal($('work').style.getPropertyValue('--side-w'), '352px', 'default 336, 20% wider than 280');
assert.equal(handle.getAttribute('aria-valuenow'), '352');
handle.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Home' }));
assert.equal($('work').style.getPropertyValue('--side-w'), '200px');
handle.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'End' }));
assert.equal($('work').style.getPropertyValue('--side-w'), '640px');
handle.dispatchEvent(new window.MouseEvent('dblclick'));
assert.equal($('work').style.getPropertyValue('--side-w'), '336px');

// 26. Lines in the graph run beyond the edge of the row, so rows connect to each other.
const second = document.querySelectorAll('.commit .graph svg')[1];
assert.ok([...second.querySelectorAll('path')].some((p) => /^M\d+ -2000V2000$/.test(p.getAttribute('d'))));

// 27. The history arrow points down when it is open and up when it is closed.
const arrow = () => $('hist-toggle').querySelector('path').getAttribute('d');
if ($('hist-toggle').getAttribute('aria-expanded') === 'false') $('hist-toggle').click();
assert.equal(arrow(), 'M6 9l6 6 6-6');
$('hist-toggle').click();
assert.equal(arrow(), 'M6 15l6-6 6 6');
$('hist-toggle').click();

// 28. Shortcuts for fetch and pull.
const press = (key, extra = {}, target = document) => target.dispatchEvent(new window.KeyboardEvent('keydown', { key, bubbles: true, ...extra }));
let countBefore = calls.filter((c) => c.command === 'fetch').length;
press('F', { ctrlKey: true, shiftKey: true });
await tick(); await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'fetch').length, countBefore + 1);
countBefore = calls.filter((c) => c.command === 'pull').length;
press('P', { ctrlKey: true, shiftKey: true });
await tick(); await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'pull').length, countBefore + 1);
assert.match($('fetch-btn').title, /Ctrl\+Shift\+F/);
assert.match($('pull-btn').title, /Ctrl\+Shift\+P/);
// On the Terminal page the keys go to the terminal.
$('nav-terminal').click();
await tick();
countBefore = calls.filter((c) => c.command === 'fetch').length;
press('F', { ctrlKey: true, shiftKey: true });
await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'fetch').length, countBefore);
$('nav-history').click();
await tick();

// 29. '?' shows the shortcuts per system; in a text field '?' is just a character.
press('?', {}, $('commit-msg'));
assert.equal($('keys-dialog').hasAttribute('open'), false);
press('?');
assert.equal($('keys-dialog').hasAttribute('open'), true);
// Only the keys of this system (jsdom presents itself as Linux).
assert.equal($('keys-table').querySelectorAll('thead').length, 0);
const fetchRow = [...$('keys-table').querySelectorAll('tbody tr')].find((tr) => tr.textContent.startsWith('Fetch all remotes'));
assert.deepEqual([...fetchRow.querySelectorAll('td')].map((td) => td.textContent), ['Ctrl+Shift+F']);
assert.equal($('keys-table').textContent.includes('⌘'), false);
const arrowRow = [...$('keys-table').querySelectorAll('tbody tr')].find((tr) => tr.textContent.startsWith('Choose a branch'));
assert.equal(arrowRow.querySelector('td').textContent, '↑ / ↓');
$('keys-close').click();
$('keys-btn').click();
assert.equal($('keys-dialog').hasAttribute('open'), true);
$('keys-close').click();

// 30. The repository is in the middle of the top bar, with fetch as an icon next to it.
assert.ok(document.querySelector('.bar-mid #repo-btn'));
assert.ok(document.querySelector('.bar-mid #fetch-btn'));
assert.equal($('fetch-btn').textContent.trim(), '');
assert.equal($('fetch-btn').title, 'Fetch all (Ctrl+Shift+F)');
current = snapshot({ hasRemote: false });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
assert.equal($('fetch-btn').title, 'This repository has no remote');

// 31. Pipelines: without a GitHub remote, without an account and without a token the page says what is needed.
current = snapshot({ branch: 'feature/x', hasRemote: true });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
$('nav-pipelines').click();
await tick(); await tick();
assert.equal($('page-pipelines').hidden, false);
assert.equal($('pl-setup').hidden, false);
assert.match($('pl-setup').textContent, /repositories on GitHub/);
plInfo = { repo: 'o/customer-portal', accountId: null, hasToken: false };
$('nav-history').click(); $('nav-pipelines').click();
await tick(); await tick();
assert.match($('pl-setup').textContent, /Link an account/);
plInfo = { repo: 'o/customer-portal', accountId: 'work', hasToken: false };
$('nav-history').click(); $('nav-pipelines').click();
await tick(); await tick();
assert.match($('pl-setup').textContent, /Connect o\/customer-portal/);
assert.match($('pl-setup').textContent, /Actions: read and write/);
assert.equal($('pl-token').type, 'password');
assert.equal(calls.filter((c) => c.command === 'pipelines_runs').length, 0, 'no request to GitHub without a token');

// 32. Saving a token: it goes to the Rust side once and the field is empty afterwards.
const runAt = (min) => new Date(Date.now() - min * 60000).toISOString();
plRuns = [
  { id: 12, workflow: 'CI', workflowId: 1, title: 'show status', number: 412, event: 'push', status: 'in_progress', conclusion: null, branch: 'feature/x', sha: 'a41c9e2', actor: 'maarten', createdAt: runAt(3), startedAt: runAt(3), updatedAt: runAt(1), url: 'https://github.com/o/customer-portal/actions/runs/12' },
  { id: 11, workflow: 'CI', workflowId: 1, title: 'routes <b>for</b> application', number: 411, event: 'push', status: 'completed', conclusion: 'failure', branch: 'feature/x', sha: '7be03d1', actor: 'maarten', createdAt: runAt(60), startedAt: runAt(60), updatedAt: runAt(57), url: 'https://github.com/o/customer-portal/actions/runs/11' },
  { id: 10, workflow: 'Deploy', workflowId: 2, title: 'Deploy to test', number: 87, event: 'workflow_dispatch', status: 'completed', conclusion: 'failure', branch: 'feature/x', sha: 'c90d4fe', actor: 'maarten', createdAt: runAt(90), startedAt: runAt(90), updatedAt: runAt(80), url: 'https://github.com/o/customer-portal/actions/runs/10' },
  { id: 9, workflow: 'CI', workflowId: 1, title: 'merge', number: 410, event: 'push', status: 'completed', conclusion: 'success', branch: 'main', sha: 'aaaaaaa', actor: 'x', createdAt: runAt(200), startedAt: runAt(200), updatedAt: runAt(195), url: 'https://github.com/o/customer-portal/actions/runs/9' },
];
plJobs = [
  { id: 101, name: 'Format and lint', status: 'completed', conclusion: 'success', startedAt: runAt(60), completedAt: runAt(59), url: '', steps: [] },
  { id: 102, name: 'Test (linux)', status: 'completed', conclusion: 'failure', startedAt: runAt(60), completedAt: runAt(57), url: '', steps: [] },
];
$('pl-token').value = '  github_pat_abc  ';
$('pl-token-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick(); await tick(); await tick();
assert.deepEqual(plain(last('pipelines_token_save').args), { account: 'work', token: '  github_pat_abc  ' });
assert.match($('toast-text').textContent, /Token saved for work\. GitHub knows it as maarten/);
assert.equal($('pl-setup').hidden, true);
assert.equal($('pl-runs').hidden, false);

// 33. The runs of this branch: the failed one is selected, with the failed job and its log.
assert.deepEqual(plain(last('pipelines_runs').args), { path: '/work/customer-portal', branch: 'feature/x' });
const plRows = [...$('pl-list').querySelectorAll('.pl-run')];
assert.equal(plRows.length, 3);
assert.match(plRows[0].textContent, /show status.*CI · #412 · push · maarten.*Running · 3:/);
assert.equal(plRows[0].querySelector('.pl-dot').className, 'pl-dot running');
assert.equal($('pl-list').querySelectorAll('b').length, 0, 'titles are text, not HTML');
assert.equal(plRows[1].getAttribute('aria-pressed'), 'true');
assert.match($('pl-run').textContent, /Failed.*routes <b>for<\/b> application/);
assert.equal(last('pipelines_jobs').args.run, 11);
assert.equal(last('pipelines_log').args.job, 102);
assert.equal($('pl-run').querySelector('.pl-job.selected').textContent.includes('Test (linux)'), true);
const logLines = [...$('pl-run').querySelectorAll('.pl-log .ll')];
assert.deepEqual(logLines.map((l) => l.className), ['ll group', 'll normal', 'll error']);
assert.equal($('pl-run').querySelectorAll('.pl-log b').length, 0);
// Only Deploy failed last; the latest CI run is still running.
assert.equal($('nav-pipelines-badge').hidden, false);
assert.equal($('nav-pipelines-badge').textContent, '1');
assert.equal($('nav-pipelines-badge').getAttribute('aria-label'), '1 failed run');

// 34. Re-run, cancel and open on GitHub.
const plButton = (text) => [...$('pl-run').querySelectorAll('button')].find((b) => b.textContent === text);
assert.ok(plButton('Re-run failed jobs'));
assert.equal(plButton('Cancel run'), undefined, 'a finished run cannot be cancelled');
plButton('Re-run failed jobs').click();
await tick(); await tick();
assert.deepEqual(plain(last('pipelines_rerun').args), { path: '/work/customer-portal', run: 11, failedOnly: true });
plButton('Open on GitHub').click();
await tick();
assert.equal(last('open_github').args.url, 'https://github.com/o/customer-portal/actions/runs/11');
plRows[0].click();
await tick(); await tick();
plJobs = [{ id: 201, name: 'Test (windows)', status: 'in_progress', conclusion: null, startedAt: runAt(2), completedAt: null, url: '', steps: [
  { number: 1, name: 'Set up job', status: 'completed', conclusion: 'success' },
  { number: 2, name: 'cargo test', status: 'in_progress', conclusion: null },
] }];
[...$('pl-list').querySelectorAll('.pl-run')][0].click();
await tick(); await tick();
assert.match($('pl-run').textContent, /log appears here when the job has finished/);
assert.equal($('pl-run').querySelectorAll('.pl-steps li').length, 2);
plButton('Cancel run').click();
await tick(); await tick();
assert.deepEqual(plain(last('pipelines_cancel').args), { path: '/work/customer-portal', run: 12 });

// 35. Calm refreshing: 30 seconds while something runs, 2 minutes when everything is done, nothing without focus.
const runsCalls = () => calls.filter((c) => c.command === 'pipelines_runs').length;
let plBefore = runsCalls();
window.dispatchEvent(new window.Event('tak:pl-tick'));
await tick(); await tick();
assert.equal(runsCalls(), plBefore + 1);
assert.equal($('pl-runs').dataset.refreshMs, '30000');
window.dispatchEvent(new window.Event('blur'));
plBefore = runsCalls();
window.dispatchEvent(new window.Event('tak:pl-tick'));
await tick();
assert.equal(runsCalls(), plBefore, 'no request without focus');
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
plRuns = plRuns.map((r) => ({ ...r, status: 'completed', conclusion: r.conclusion || 'success' }));
window.dispatchEvent(new window.Event('tak:pl-tick'));
await tick(); await tick();
assert.equal($('pl-runs').dataset.refreshMs, '120000');
$('nav-history').click();
plBefore = runsCalls();
window.dispatchEvent(new window.Event('tak:pl-tick'));
await tick();
assert.equal(runsCalls(), plBefore, 'no request on another page');

// 36. All branches, and starting a workflow with input fields.
$('nav-pipelines').click();
await tick(); await tick();
$('pl-scope-all').click();
await tick(); await tick();
assert.equal(last('pipelines_runs').args.branch, null);
assert.equal($('pl-list').querySelectorAll('.pl-run').length, 4);
plInputs = [
  { name: 'environment', description: 'Where to', required: true, default: null, kind: 'choice', options: ['test', 'acceptance'] },
  { name: 'version', description: '', required: true, default: null, kind: 'string', options: [] },
  { name: 'quick', description: '', required: false, default: 'false', kind: 'boolean', options: [] },
];
current = snapshot({ branch: 'feature/x', branches: [...snapshot().branches, { name: 'origin/feature/x', remote: true, upstream: null, tracking: 'none', ahead: 0, behind: 0, isHead: false, time: 1, subject: 's' }] });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
$('pl-start').click();
await tick(); await tick(); await tick();
assert.equal($('pl-form').hidden, false);
assert.equal($('pl-branch').value, 'feature/x');
assert.deepEqual(plain(last('pipelines_inputs').args), { path: '/work/customer-portal', workflow: '.github/workflows/deploy.yml', branch: 'feature/x' });
assert.equal($('pl-start-submit').disabled, true);
assert.match($('pl-start-hint').textContent, /Fill in: version/);
$('pl-in-version').value = '1.2.3';
$('pl-in-version').dispatchEvent(new window.Event('input'));
assert.equal($('pl-start-submit').disabled, false);
// Refreshing while the form is open keeps the input.
window.dispatchEvent(new window.Event('tak:pl-tick'));
await tick(); await tick();
assert.equal($('pl-in-version').value, '1.2.3');
$('pl-in-quick').checked = true;
$('pl-in-quick').dispatchEvent(new window.Event('change'));
$('pl-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick();
assert.deepEqual(plain(last('pipelines_dispatch').args), { path: '/work/customer-portal', workflow: 5, branch: 'feature/x', inputs: { environment: 'test', version: '1.2.3', quick: 'true' } });
assert.equal($('pl-form').hidden, true);
// A workflow without workflow_dispatch cannot be started.
$('pl-start').click();
await tick(); await tick(); await tick();
$('pl-wf').value = '6';
$('pl-wf').dispatchEvent(new window.Event('change'));
await tick(); await tick();
assert.match($('pl-form').textContent, /cannot be started by hand/);
assert.equal($('pl-start-submit').disabled, true);
$('pl-start').click();

// 37. GitHub errors are shown on the page, with a way out; removing the token needs a second click.
failNext = { command: 'pipelines_runs', error: { code: 'gh_unauthorized', message: 'x', arg: null } };
$('pl-refresh').click();
await tick(); await tick();
assert.match($('pl-error').textContent, /did not accept the token/);
assert.ok([...$('pl-error').querySelectorAll('button')].some((b) => b.textContent === 'Replace token'));
$('pl-remove').click();
await tick();
assert.equal($('pl-remove').textContent, 'Remove the token? Click again');
assert.equal(calls.filter((c) => c.command === 'pipelines_token_remove').length, 0);
$('pl-remove').click();
await tick(); await tick(); await tick();
assert.deepEqual(plain(last('pipelines_token_remove').args), { account: 'work' });
assert.equal($('pl-setup').hidden, false);
assert.equal($('nav-pipelines-badge').hidden, true);
$('nav-history').click();

// 38. Cloning: the dialog picks the GitHub account, asks for a token first and then shows the repositories.
const openCalls = calls.filter((c) => c.command === 'pick_folder').length;
$('repo-btn').click();
$('clone-open').click();
await tick(); await tick(); await tick();
assert.equal($('clone-dialog').hasAttribute('open'), true);
assert.equal($('c-account').value, 'work', 'the linked account, now that Azure DevOps can be listed too');
$('c-account').value = 'personal';
$('c-account').dispatchEvent(new window.Event('change'));
await tick(); await tick(); await tick();
assert.match($('clone-body').textContent, /needs a GitHub token/);
assert.equal($('clone-go').disabled, true);
$('c-token').value = 'github_pat_x';
$('c-token-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick(); await tick(); await tick();
assert.deepEqual(plain(last('pipelines_token_save').args), { account: 'personal', token: 'github_pat_x' });
assert.deepEqual(plain(last('account_repos').args), { account: 'personal' });
assert.match($('clone-body').textContent, /3 of 3 repositories/);
assert.equal($('clone-body').querySelectorAll('b').length, 0, 'descriptions are text');
// Search by name or description.
$('c-search').value = 'recipes';
$('c-search').dispatchEvent(new window.Event('input'));
assert.match($('clone-body').textContent, /1 of 3 repositories/);
const repoItem = $('clone-body').querySelector('.item');
assert.match(repoItem.textContent, /maarten\/recipe-api.*private/);
repoItem.click();
assert.equal($('c-name').value, 'recipe-api');
assert.equal($('clone-go').disabled, true, 'no folder chosen yet');
$('c-folder').click();
await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'pick_folder').length, openCalls + 1);
assert.equal($('c-parent').textContent, '/work/projects');
assert.equal($('c-target').textContent, 'Clones into /work/projects/recipe-api');
assert.equal($('c-how').textContent, 'Over HTTPS with the credential manager of Git.');
assert.equal($('clone-go').disabled, false);
// A different directory name stays when you choose another repository.
$('c-name').value = 'recipes-api';
$('c-name').dispatchEvent(new window.Event('input'));
$('clone-go').click();
await tick(); await tick(); await tick(); await tick();
assert.deepEqual(plain(last('clone_repo').args), { account: 'personal', fullName: 'maarten/recipe-api', parent: '/work/projects', name: 'recipes-api' });
assert.equal($('clone-dialog').hasAttribute('open'), false);
assert.ok(calls.some((c) => c.command === 'open_repo' && c.args.path === '/work/projects/recipes-api'));
assert.match($('toast-text').textContent, /maarten\/recipe-api is cloned and linked to personal/);
// An error while cloning keeps the dialog open with the message.
$('repo-btn').click();
$('clone-open').click();
await tick(); await tick(); await tick();
$('clone-body').querySelector('.item').click();
failNext = { command: 'clone_repo', error: { code: 'clone_target', message: 'x', arg: '/work/projects/recipe-api' } };
$('clone-go').click();
await tick(); await tick();
assert.equal($('clone-dialog').hasAttribute('open'), true);
assert.match($('toast-text').textContent, /Something already exists at \/work\/projects\/recipe-api/);
// An Azure DevOps account: first the organization and a token, then the list.
$('c-account').value = 'work';
$('c-account').dispatchEvent(new window.Event('change'));
await tick(); await tick(); await tick();
assert.deepEqual(plain(last('azure_info').args), { account: 'work' });
assert.match($('clone-body').textContent, /Azure DevOps organization and a personal access token/);
assert.equal($('clone-go').disabled, true);
$('c-az-org').value = 'https://dev.azure.com/contoso';
$('c-az-token').value = 'pat-secret';
$('c-az-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick(); await tick(); await tick();
assert.deepEqual(plain(last('azure_connect').args), { account: 'work', organization: 'https://dev.azure.com/contoso', token: 'pat-secret' });
assert.equal($('c-az-token'), null, 'the form is gone');
assert.match($('toast-text').textContent, /Token saved for work\. It sees 2 repositories in contoso/);
assert.match($('clone-body').textContent, /Organization contoso/);
assert.match($('clone-body').textContent, /2 of 2 repositories/);
assert.equal($('clone-body').querySelectorAll('b').length, 0, 'names are text');
const azItem = $('clone-body').querySelector('.item');
assert.match(azItem.textContent, /Mortgages\/mortgages-api.*main · 3\.0 MB/);
azItem.click();
assert.equal($('c-name').value, 'mortgages-api');
assert.equal($('c-how').textContent, 'Over HTTPS with the Azure DevOps token of work.');
$('c-name').value = 'mortgages-api-2';
$('c-name').dispatchEvent(new window.Event('input'));
assert.equal($('clone-go').disabled, false);
$('clone-go').click();
await tick(); await tick(); await tick(); await tick();
assert.deepEqual(plain(last('azure_clone').args), { account: 'work', id: 'r1', parent: '/work/projects', name: 'mortgages-api-2' });
assert.equal($('clone-dialog').hasAttribute('open'), false);
assert.match($('toast-text').textContent, /Mortgages\/mortgages-api is cloned and linked to work/);
// Removing the token brings the form back.
$('repo-btn').click();
$('clone-open').click();
await tick(); await tick(); await tick();
$('c-account').value = 'work';
$('c-account').dispatchEvent(new window.Event('change'));
await tick(); await tick(); await tick();
$('c-az-forget').click();
await tick(); await tick(); await tick(); await tick();
assert.deepEqual(plain(last('azure_disconnect').args), { account: 'work' });
assert.ok($('c-az-form'));
// From an address: the folder name follows the address until you type one yourself.
$('c-mode-url').click();
await tick();
assert.equal($('c-search'), null, 'no search for an address');
assert.equal($('clone-go').disabled, true);
$('c-url').value = 'https://github.com/maarten/Tak.git';
$('c-url').dispatchEvent(new window.Event('input'));
assert.equal($('c-name').value, 'Tak');
assert.equal($('c-how').textContent, 'Over HTTPS with the credential manager of Git.');
$('c-url').value = 'git@ssh.dev.azure.com:v3/contoso/Mortgages/web';
$('c-url').dispatchEvent(new window.Event('input'));
assert.equal($('c-name').value, 'web');
assert.equal($('c-how').textContent, 'Over SSH.');
$('c-url').value = 'https://github.com/maarten/Tak.git';
$('c-url').dispatchEvent(new window.Event('input'));
$('clone-go').click();
await tick(); await tick(); await tick(); await tick();
assert.deepEqual(plain(last('clone_from_url').args), { account: 'work', url: 'https://github.com/maarten/Tak.git', parent: '/work/projects', name: 'Tak' });
assert.equal($('clone-dialog').hasAttribute('open'), false);
assert.match($('toast-text').textContent, /cloned and linked to work\. Note: This address is on GitHub, not on the service of the account/);
// Back to customer-portal, so it is again the last repository of work.
$('repo-btn').click();
[...$('recent-list').querySelectorAll('.item')].find((b) => b.textContent.includes('customer-portal')).click();
await tick(); await tick(); await tick();

// Back to customer-portal (via the work account) for the rest of the test.
$('acc-btn').click();
[...$('acc-list').querySelectorAll('.item')].find((b) => b.textContent.includes('work')).click();
await tick(); await tick(); await tick();
assert.equal($('repo-name').textContent, 'customer-portal');
$('nav-history').click();
await tick();

// 39. Searching the history: only from two characters, with field and branches, and clearing.
current = snapshot();
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
$('nav-history').click();
if ($('hist-toggle').getAttribute('aria-expanded') === 'false') $('hist-toggle').click();
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
let searches = calls.filter((c) => c.command === 'history_search').length;
$('hist-q').value = 's';
$('hist-q').dispatchEvent(new window.Event('input'));
await wait(350);
assert.equal(calls.filter((c) => c.command === 'history_search').length, searches, 'one character does not search yet');
$('hist-field').value = 'author';
$('hist-field').dispatchEvent(new window.Event('change'));
$('hist-q').value = 'sanne';
$('hist-q').dispatchEvent(new window.Event('input'));
await wait(350); await tick();
assert.deepEqual(plain(last('history_search').args), { path: '/work/customer-portal', query: 'sanne', field: 'author', allBranches: true });
assert.equal($('commit-list').querySelectorAll('.commit').length, 2);
assert.match($('commit-list').textContent, /found: sanne in author/);
assert.equal($('hist-found').textContent, '2 commits found');
assert.equal($('hist-clear').hidden, false);
$('hist-scope').value = 'head';
$('hist-scope').dispatchEvent(new window.Event('change'));
await tick(); await tick();
assert.equal(last('history_search').args.allBranches, false);
$('hist-q').value = 'nothing';
$('hist-q').dispatchEvent(new window.Event('keydown', { key: 'Enter' }));
$('hist-q').dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Enter' }));
$('hist-q').dispatchEvent(new window.Event('input'));
await wait(350); await tick();
assert.equal($('commit-list').textContent, 'No commit matches this search.');
assert.equal($('hist-found').textContent, 'Nothing found.');
$('hist-clear').click();
assert.equal($('hist-q').value, '');
assert.equal($('commit-list').querySelectorAll('.commit').length, 3, 'back to the loaded history');
// Ctrl+F puts the focus in the search field.
$('nav-rules').click();
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'f', ctrlKey: true, bubbles: true }));
assert.equal($('page-history').hidden, false);
assert.equal(document.activeElement, $('hist-q'));

// 40. Opening a commit: message, author, parents, files and the diff of the first file.
$('commit-list').querySelector('.commit').click();
await tick(); await tick(); await tick();
assert.equal($('page-commit').hidden, false);
assert.ok($('nav-history').className.includes('on'), 'the history stays selected in the menu');
assert.equal(last('commit_details').args.id, 'a'.repeat(40));
const cm = $('cm-body');
assert.equal(cm.querySelector('.cm-subject').textContent, 'show <b>status</b>');
assert.equal(cm.querySelectorAll('b').length, 0, 'text from the repository is not HTML');
assert.match(cm.textContent, /Longer explanation\.\nSecond line\./);
assert.match(cm.textContent, /Maarten <m@example\.invalid>/);
assert.match(cm.textContent, /4 files · \+3 −5/);
assert.deepEqual(plain(last('commit_diff').args), { path: '/work/customer-portal', id: 'a'.repeat(40), file: 'src/a.rs', oldPath: null });
assert.match(cm.querySelector('.preview').textContent, /new in src\/a\.rs <i>x<\/i>/);
assert.equal(cm.querySelectorAll('.preview i').length, 0);
// A renamed file sends the old path along; a binary file has no preview.
const cmFile = (path) => [...cm.querySelectorAll('.cm-file-main')].find((b) => b.textContent.includes(path));
cmFile('src/lib/b.rs').click();
await tick(); await tick();
assert.deepEqual(plain(last('commit_diff').args), { path: '/work/customer-portal', id: 'a'.repeat(40), file: 'src/lib/b.rs', oldPath: 'src/b.rs' });
assert.match($('cm-body').textContent, /from src\/b\.rs/);
cmFile('logo.png').click();
await tick(); await tick();
assert.match($('cm-body').querySelector('.preview').textContent, /Binary file/);
// A deleted file has no history button.
const deletedRow = [...$('cm-body').querySelectorAll('.cm-file')].find((li) => li.textContent.includes('old.rs'));
assert.equal(deletedRow.querySelectorAll('button').length, 1);
// Copy hash.
let copied = null;
Object.defineProperty(window.navigator, 'clipboard', { value: { writeText: async (text) => { copied = text; } }, configurable: true });
[...$('cm-body').querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Copy commit id').click();
await tick();
assert.equal(copied, 'a'.repeat(40));
// To the older commit in the list, and to a parent.
assert.equal($('cm-newer').disabled, true);
$('cm-older').click();
await tick(); await tick(); await tick();
assert.equal(last('commit_details').args.id, 'b'.repeat(40));
assert.match($('cm-body').textContent, /Parents/);
[...$('cm-body').querySelectorAll('.cm-meta .link')][0].click();
await tick(); await tick(); await tick();
assert.equal(last('commit_details').args.id, 'c'.repeat(40));

// 41. History and blame of a file, and back.
$('commit-list').querySelector('.commit').click();
await tick(); await tick(); await tick();
const histBtn = [...$('cm-body').querySelectorAll('.cm-file button')].find((b) => b.getAttribute('aria-label') === 'History and blame of src/lib/b.rs');
histBtn.click();
await tick(); await tick(); await tick();
assert.equal($('page-file').hidden, false);
assert.equal($('fl-path').textContent, 'src/lib/b.rs');
assert.equal($('fl-back-text').textContent, 'Commit details');
assert.deepEqual(plain(last('file_history').args), { path: '/work/customer-portal', file: 'src/lib/b.rs' });
const flRows = [...$('fl-body').querySelectorAll('.fl-commit')];
assert.equal(flRows.length, 2);
assert.match(flRows[1].textContent, /initial setup.*Daan.*\+4.*as src\/b\.rs/);
assert.deepEqual(plain(last('commit_diff').args), { path: '/work/customer-portal', id: 'a'.repeat(40), file: 'src/lib/b.rs', oldPath: 'src/b.rs' });
flRows[1].click();
await tick(); await tick();
assert.deepEqual(plain(last('commit_diff').args), { path: '/work/customer-portal', id: 'c'.repeat(40), file: 'src/b.rs', oldPath: null });
$('fl-tab-blame').click();
await tick(); await tick(); await tick();
assert.equal($('fl-tab-blame').getAttribute('aria-selected'), 'true');
const blLines = [...$('fl-body').querySelectorAll('.bl-line')];
assert.equal(blLines.length, 4);
// The commit is only shown on the first line of a block; newer commits get a stronger stripe.
assert.match(blLines[0].querySelector('.bl-who').textContent, /ccccccc Daan/);
assert.equal(blLines[1].querySelector('.bl-who').textContent, '');
assert.ok(Number(blLines[2].querySelector('.bl-age').style.opacity) > Number(blLines[0].querySelector('.bl-age').style.opacity));
assert.equal(blLines[3].querySelector('.bl-who').textContent, 'Not committed yet');
assert.equal(blLines[3].querySelector('button'), null, 'uncommitted lines are not clickable');
assert.equal($('fl-body').querySelectorAll('.bl-text b').length, 0);
blLines[2].querySelector('button.bl-who').click();
await tick(); await tick(); await tick();
assert.equal($('page-commit').hidden, false);
assert.equal(last('commit_details').args.id, 'a'.repeat(40));
$('cm-back').click();
assert.equal($('page-history').hidden, false);

// ---------- Phases 2 to 6 ----------
const dlgBtn = (text) => [...$('act-buttons').querySelectorAll('button')].find((b) => b.textContent === text);
const menuFor = async (name) => {
  [...document.querySelectorAll('.branch-more')].find((b) => b.dataset.branch === name).click();
  await tick();
  return document.querySelector('.branch-menu');
};
const menuItem = (menu, text) => [...menu.querySelectorAll('button')].find((b) => b.textContent.startsWith(text));
current = snapshot({ stashes: [], operation: null });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();

// 42. A new branch from another branch, via the ⋯ menu.
let bm = await menuFor('main');
assert.ok(bm, 'the menu is open');
assert.equal($('backdrop').hidden, false);
assert.ok(menuItem(bm, 'Merge into feature/x'));
assert.ok(menuItem(bm, 'Rebase feature/x onto main'));
menuItem(bm, 'New branch from here').click();
await tick();
assert.equal(document.querySelector('.branch-menu'), null);
assert.equal($('act-dialog').hasAttribute('open'), true);
assert.equal($('act-title').textContent, 'New branch');
assert.equal($('dlg-start').value, 'main');
assert.equal(dlgBtn('Create branch').disabled, true);
// A folder already in use is completed by Tab; spaces become dashes right away.
$('dlg-name').value = 'fe';
$('dlg-name').dispatchEvent(new window.Event('input'));
assert.equal($('dlg-name-suggest').textContent, 'Press Tab for feature/');
const folderTab = new window.KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true });
$('dlg-name').dispatchEvent(folderTab);
assert.equal(folderTab.defaultPrevented, true, 'Tab vult aan');
assert.equal($('dlg-name').value, 'feature/');
assert.equal($('dlg-name-suggest').textContent, '');
const folderTabFree = new window.KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true });
$('dlg-name').dispatchEvent(folderTabFree);
assert.equal(folderTabFree.defaultPrevented, false, 'without a suggestion Tab just moves on');
$('dlg-name').value = 'feature/my new branch';
$('dlg-name').dispatchEvent(new window.Event('input'));
assert.equal($('dlg-name').value, 'feature/my-new-branch');
$('dlg-name').value = 'feature/team/new';
$('dlg-name').dispatchEvent(new window.Event('input'));
assert.equal(dlgBtn('Create branch').disabled, false);
dlgBtn('Create branch').click();
await tick(); await tick();
assert.deepEqual(plain(last('branch_create').args), { path: '/work/customer-portal', name: 'feature/team/new', start: 'main', checkout: true, publish: false });
assert.equal($('act-dialog').hasAttribute('open'), false);
assert.equal($('toast-text').textContent, 'Branch feature/team/new created.');

// 43. Deleting shows what exists only on that branch, and can be undone.
bm = await menuFor('main');
menuItem(bm, 'Delete…').click();
await tick(); await tick();
assert.match($('act-body').textContent, /1 commit exists only on this branch.*only here/);
$('act-body').querySelector('input[type=checkbox]').click();
dlgBtn('Delete anyway').click();
await tick(); await tick();
assert.deepEqual(plain(last('branch_delete').args), { path: '/work/customer-portal', name: 'main', onRemote: true });
assert.equal($('toast-action').hidden, false);
assert.equal($('toast-action').textContent, 'Undo');
$('toast-action').click();
await tick(); await tick();
assert.deepEqual(plain(last('branch_create').args), { path: '/work/customer-portal', name: 'main', start: '9'.repeat(40), checkout: false, publish: false });
assert.equal($('toast-action').hidden, true, 'a plain message has no button');

// 44. Managing remotes from the repository menu.
$('repo-btn').click();
$('remotes-open').click();
await tick(); await tick();
assert.equal($('act-title').textContent, 'Remotes');
assert.match($('act-body').textContent, /origin.*example\.invalid/);
$('dlg-name').value = 'upstream';
$('dlg-name').dispatchEvent(new window.Event('input'));
$('dlg-url').value = 'https://example.invalid/bron.git';
$('dlg-url').dispatchEvent(new window.Event('input'));
fetchFailed = ['upstream'];
dlgBtn('Add').click();
await tick(); await tick(); await tick();
assert.match($('act-dialog').textContent, /upstream could not be reached/, 'a wrong address does not go by unnoticed');
fetchFailed = [];
assert.deepEqual(plain(last('remote_add').args), { path: '/work/customer-portal', name: 'upstream', url: 'https://example.invalid/bron.git' });
assert.equal(last('fetch').args.path, '/work/customer-portal');
assert.match($('act-body').textContent, /upstream/);
$('act-close').click();
assert.equal($('act-dialog').hasAttribute('open'), false);

// 45. Stashing, and restoring it with a conflict.
$('stash-btn').click();
await tick();
assert.equal($('act-title').textContent, 'Put changes aside');
$('dlg-message').value = 'half work';
$('dlg-message').dispatchEvent(new window.Event('input'));
dlgBtn('Put aside').click();
await tick(); await tick();
assert.deepEqual(plain(last('stash_push').args), { path: '/work/customer-portal', message: 'half work', includeUntracked: true, keepIndex: false, stagedOnly: false });
// Stash only what is staged.
current = snapshot({ changes: [
  { path: 'src/a.rs', originalPath: null, staged: 'modified', unstaged: null, conflicted: false },
  { path: 'src/b.rs', originalPath: null, staged: null, unstaged: 'modified', conflicted: false },
] });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
$('stash-btn').click();
await tick();
const stashRadios = [...document.querySelectorAll('#act-dialog input[type=radio][name=stash-what]')];
assert.equal(stashRadios.length, 2, 'choice of everything or only staged');
assert.equal(stashRadios[0].checked, true);
stashRadios[1].click();
await tick();
assert.ok(!/Include new files/.test($('act-dialog').textContent), 'checkboxes disappear with only staged');
assert.match($('act-dialog').textContent, /1 file staged; everything else stays/);
dlgBtn('Put aside').click();
await tick(); await tick();
assert.equal(plain(last('stash_push').args).stagedOnly, true);
current = snapshot({ stashes: [{ index: 0, id: '5'.repeat(40), time: 1700000000, message: 'On feature/x: half work' }], operation: null });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
const stashRow = document.querySelector('.stash');
assert.match(stashRow.textContent, /half work/);
stashRow.querySelector('.stash-main').click();
await tick(); await tick();
assert.equal($('page-commit').hidden, false);
assert.equal($('cm-newer').hidden, true);
assert.ok([...$('cm-body').querySelectorAll('button')].some((b) => b.textContent === 'Bring back'));
assert.ok(![...$('cm-body').querySelectorAll('button')].some((b) => b.textContent === 'Cherry-pick'));
$('cm-back').click();

// 46. Discarding per file keeps a copy first.
[...document.querySelectorAll('.file')].find((f) => f.textContent.includes('src/b.rs')).querySelector('.file-discard').click();
await tick();
assert.equal($('act-title').textContent, 'Discard changes');
assert.match($('act-body').textContent, /Safety net/);
dlgBtn('Discard').click();
await tick(); await tick();
assert.deepEqual(plain(last('discard').args), { path: '/work/customer-portal', files: ['src/b.rs'] });
assert.equal($('toast-text').textContent, 'Discarded. A copy is under Stashes.');

// 47. Staging per line and per hunk.
[...document.querySelectorAll('.file-main')].find((b) => b.textContent.includes('src/b.rs')).click();
await tick(); await tick();
assert.deepEqual(plain(last('diff_view').args), { path: '/work/customer-portal', file: 'src/b.rs', staged: false });
assert.equal($('pv-view').hidden, false);
assert.equal($('pv-staged').disabled, true);
assert.equal(document.querySelectorAll('#preview .pick input').length, 2);
document.querySelectorAll('#preview .pick input')[1].click();
assert.match($('pv-actions').textContent, /1 line chosen/);
[...$('pv-actions').querySelectorAll('button')].find((b) => b.textContent === 'Stage lines').click();
await tick(); await tick();
assert.deepEqual(plain(last('stage_lines').args), { path: '/work/customer-portal', file: 'src/b.rs', lines: [3] });
[...document.querySelectorAll('#preview .hunk-bar button')].find((b) => b.textContent === 'Stage block').click();
await tick(); await tick();
assert.deepEqual(plain(last('stage_lines').args), { path: '/work/customer-portal', file: 'src/b.rs', lines: [2, 3] });

// 48. Amending the last commit, with a warning because it was already pushed.
$('commit-msg').value = '';
$('commit-msg').dispatchEvent(new window.Event('input'));
$('push-after').checked = false;
$('push-after').dispatchEvent(new window.Event('change'));
$('amend').click();
await tick(); await tick();
assert.equal($('commit-msg').value, 'previous message');
assert.equal($('amend-note').hidden, false);
assert.equal($('commit-btn').textContent, 'Amend last commit');
$('commit-btn').click();
await tick(); await tick();
assert.deepEqual(plain(last('amend').args), { path: '/work/customer-portal', message: 'previous message', expected: 'a'.repeat(40) });
assert.equal($('amend').checked, false);
assert.equal($('toast-text').textContent, 'The last commit is now fff0000.');

// 49. Pushing after an amend asks for a force push with lease.
pushState = { ahead: 1, behind: 1, needsForce: true, overwritten: [commit('a', 'old version', { joins: [], parentLanes: [] })], expected: 'a'.repeat(40) };
const pushesBefore = calls.filter((c) => c.command === 'push').length;
$('push-btn').click();
await tick(); await tick();
assert.equal($('act-title').textContent, 'Force push');
assert.match($('act-body').textContent, /1 commit on the remote will be replaced.*old version/);
dlgBtn('Force push').click();
await tick(); await tick();
assert.deepEqual(plain(last('push_force').args), { path: '/work/customer-portal', expected: 'a'.repeat(40) });
assert.equal(calls.filter((c) => c.command === 'push').length, pushesBefore, 'no plain push');
pushState = { ahead: 2, behind: 0, needsForce: false, overwritten: [], expected: null };

// 50. Merging with an expected conflict, and resolving the conflict in Tak.
bm = await menuFor('main');
menuItem(bm, 'Merge into feature/x').click();
await tick(); await tick();
assert.equal($('act-title').textContent, 'Merge or rebase');
assert.match($('act-body').textContent, /3 new commits from main/);
assert.match($('act-body').textContent, /A conflict is expected in 1 file/);
const conflicted = snapshot({
  stashes: [], operation: { kind: 'merge', conflicts: ['src/a.rs'], step: null, steps: null, message: '' },
  changes: [{ path: 'src/a.rs', originalPath: null, staged: null, unstaged: 'modified', conflicted: true }],
});
current = conflicted;
nextConflicts = ['src/a.rs'];
dlgBtn('Merge').click();
await tick(); await tick(); await tick();
assert.deepEqual(plain(last('merge').args), { path: '/work/customer-portal', other: 'main' });
assert.equal($('page-conflicts').hidden, false);
assert.equal($('cf-title').textContent, 'Merging into feature/x');
assert.equal($('cf-finish').disabled, true);
// Three-way view (the default): A, B and C side by side, the result below.
assert.equal($('cf-body').querySelectorAll('.cf-pane').length, 3);
assert.equal($('cf-body').querySelectorAll('b').length, 0, 'content is text');
assert.equal($('cf-pos').textContent, 'Conflict 1 of 1');
assert.ok($('cf-body').classList.contains('fill'), 'the editors fill the free height');
assert.ok($('cf-body').querySelector('.cf-pane .cf-ln.cur'), 'opens on the first open conflict');
assert.ok($('cf-result').querySelector('.cf-ln.cur'));
assert.equal($('cf-resolve').disabled, true);
assert.match($('cf-result').textContent, /C\/\/ header/, 'one-sided change taken over, marked C');
assert.match($('cf-result').textContent, /<Conflict: choose A, B or C>/);
assert.match($('cf-status').textContent, /1 conflict open/);
assert.match($('cf-body').textContent, /1 change from one side taken over automatically/);
const panes = [...$('cf-body').querySelectorAll('.cf-pane')];
assert.match(panes[0].textContent, /Common ancestor.*old line/s);
assert.match(panes[1].textContent, /Your branch.*my <b>line<\/b>/s);
assert.match(panes[2].textContent, /Incoming.*their line/s);
$('cf-pick-C').click();
await tick();
assert.equal($('cf-pick-C').getAttribute('aria-pressed'), 'true');
assert.match($('cf-result').textContent, /Ctheir line/);
assert.equal($('cf-resolve').disabled, false);
// Two versions: in the order clicked.
$('cf-pick-B').click();
await tick();
assert.match($('cf-result').textContent, /Ctheir lineBmy <b>line<\/b>/);
assert.match($('cf-pick-B').textContent, /\(2\)/);
$('cf-pick-B').click();
// Ctrl+1 turns A on.
$('cf-toolbar').dispatchEvent(new window.KeyboardEvent('keydown', { key: '1', ctrlKey: true, bubbles: true }));
await tick();
assert.equal($('cf-pick-A').getAttribute('aria-pressed'), 'true');
$('cf-clear').click();
await tick();
assert.equal($('cf-resolve').disabled, true);
$('cf-rest-c').click();
await tick();
assert.equal($('cf-pick-C').getAttribute('aria-pressed'), 'true');
$('cf-resolve').click();
await tick(); await tick(); await tick();
assert.deepEqual(plain(last('resolve_text').args), { path: '/work/customer-portal', file: 'src/a.rs', content: '// header\nbegin\ntheir line\nend\n' });

// The two-sided view, chosen in Settings.
$('settings-btn').click();
assert.equal($('s-conflicts').value, 'three');
$('s-conflicts').value = 'two';
$('s-conflicts').dispatchEvent(new window.Event('change'));
$('settings-close').click();
await tick();
assert.equal($('cf-body').querySelectorAll('.cf-block').length, 1);
const markBtn = () => [...$('cf-body').querySelectorAll('button')].find((b) => b.textContent === 'Mark as resolved');
assert.equal(markBtn().disabled, true);
[...$('cf-body').querySelectorAll('.cf-choices .seg')].find((b) => b.textContent === 'Incoming').click();
assert.match($('cf-body').querySelector('.cf-result').textContent, /begin\ntheir line\nend/);
current = snapshot({ stashes: [], operation: { kind: 'merge', conflicts: [], step: null, steps: null, message: '' } });
nextConflicts = [];
markBtn().click();
await tick(); await tick(); await tick();
assert.deepEqual(plain(last('resolve_blocks').args), { path: '/work/customer-portal', file: 'src/a.rs', choices: ['theirs'] });
assert.equal($('cf-finish').disabled, false);
$('cf-back').click();
assert.equal($('op-banner').hidden, false);
assert.equal($('op-finish').hidden, false);
assert.equal($('op-resolve').hidden, true);
current = snapshot({ stashes: [], operation: null });
$('op-finish').click();
await tick(); await tick(); await tick();
assert.equal(last('op_continue').args.path, '/work/customer-portal');
assert.equal($('op-banner').hidden, true);
assert.equal($('toast-text').textContent, 'Done.');

// 51. From a commit: reset with a choice of how.
document.querySelector('.commit').click();
await tick(); await tick(); await tick();
[...$('cm-body').querySelectorAll('.cm-actions button')].find((b) => b.textContent === 'Reset to here…').click();
await tick(); await tick();
assert.equal($('act-title').textContent, 'Reset to here');
assert.match($('act-body').textContent, /1 commit leaves feature\/x/);
[...$('act-body').querySelectorAll('.radio-card')].find((r) => r.textContent.startsWith('Hard')).querySelector('input').click();
assert.match($('act-body').textContent, /Your local changes are saved first/);
assert.equal(dlgBtn('Reset').className, 'btn danger');
dlgBtn('Reset').click();
await tick(); await tick();
assert.deepEqual(plain(last('reset').args), { path: '/work/customer-portal', target: 'a'.repeat(40), mode: 'hard' });
assert.equal($('page-history').hidden, false);

// 53. Back and forward with the mouse buttons and Alt+arrow, like in a browser, over several steps.
const mouse = async (button) => {
  window.dispatchEvent(new window.MouseEvent('mouseup', { button, bubbles: true }));
  await wait(220);
};
const where = () => ['history', 'commit', 'rules', 'pipelines'].find((p) => !$(`page-${p}`).hidden);
$('nav-history').click();
await tick();
document.querySelectorAll('.commit')[0].click();
await tick(); await tick();
const firstId = last('commit_details').args.id;
document.querySelectorAll('.commit')[1].click();
await tick(); await tick();
const secondId = last('commit_details').args.id;
$('nav-rules').click();
await tick();
$('nav-pipelines').click();
await tick(); await tick();
assert.equal(where(), 'pipelines');
const backs = [];
for (let i = 0; i < 4; i++) { await mouse(3); backs.push(where() === 'commit' ? `commit ${last('commit_details').args.id === firstId ? 1 : 2}` : where()); }
assert.deepEqual(backs, ['rules', 'commit 2', 'commit 1', 'history'], 'all steps back');
const fwds = [];
for (let i = 0; i < 5; i++) { await mouse(4); fwds.push(where() === 'commit' ? `commit ${last('commit_details').args.id === secondId ? 2 : 1}` : where()); }
assert.deepEqual(fwds, ['commit 1', 'commit 2', 'rules', 'pipelines', 'pipelines'], 'all steps forward');
// Alt+← twice, then a new page: what was ahead is dropped.
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'ArrowLeft', altKey: true, bubbles: true }));
await wait(220);
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'ArrowLeft', altKey: true, bubbles: true }));
await wait(220);
assert.equal(where(), 'commit');
$('nav-history').click();
await tick();
await mouse(4);
assert.equal(where(), 'history', 'nothing ahead anymore');
await mouse(3);
assert.equal(where(), 'commit');
$('nav-history').click();
await tick();

// 54. The right mouse button opens a menu on commits, branches, files and stashes.
const rightClick = (el) => el.dispatchEvent(new window.MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 300, clientY: 200 }));
const ctxItem = (text) => [...$('ctx-menu').querySelectorAll('button')].find((b) => b.textContent === text);
rightClick(document.querySelector('.commit'));
assert.equal($('ctx-menu').hidden, false);
assert.ok(ctxItem('Copy commit id'));
assert.ok(ctxItem('Reset to here…'));
assert.equal(document.activeElement, $('ctx-menu').querySelector('button'));
ctxItem('Revert…').click();
await tick(); await tick();
assert.equal($('ctx-menu').hidden, true);
assert.equal($('act-title').textContent, 'Revert');
$('act-close').click();
rightClick([...document.querySelectorAll('.branch-main')].find((b) => b.textContent.includes('main') && !b.textContent.includes('origin')));
assert.ok(ctxItem('Merge into feature/x…'));
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
assert.equal($('ctx-menu').hidden, true);
rightClick([...document.querySelectorAll('.file-main')].find((b) => b.textContent.includes('src/b.rs')));
assert.ok(ctxItem('History and blame'));
ctxItem('Stage').click();
await tick(); await tick();
assert.deepEqual(plain(last('stage').args), { path: '/work/customer-portal', files: ['src/b.rs'] });
// 54b. Keep a file local: only for tracked files without staged changes; listed under the changes.
rightClick([...document.querySelectorAll('.file-main')].find((b) => b.textContent.includes('new.txt')));
assert.equal(ctxItem('Keep local, never commit').disabled, true, 'not for a new file');
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
rightClick([...document.querySelectorAll('.file-main')].find((b) => b.textContent.includes('src/a.rs')));
assert.equal(ctxItem('Keep local, never commit').disabled, true, 'not with staged changes');
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
current = snapshot({ stashes: [], operation: null });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
rightClick([...document.querySelectorAll('.file-main')].find((b) => b.textContent.includes('src/b.rs')));
current = snapshot({ stashes: [], operation: null, changes: snapshot().changes.filter((c) => c.path !== 'src/b.rs'), kept: [{ path: 'src/b.rs', changed: true }] });
ctxItem('Keep local, never commit').click();
await tick(); await tick();
assert.deepEqual(plain(last('keep_local').args), { path: '/work/customer-portal', file: 'src/b.rs' });
const keptRow = document.querySelector('.kept-file');
assert.ok(keptRow, 'the kept file is listed');
assert.match(keptRow.textContent, /src\/b\.rs/);
assert.match(keptRow.textContent, /changed here/);
current = snapshot({ stashes: [], operation: null });
keptRow.querySelector('button').click();
await tick(); await tick();
assert.deepEqual(plain(last('stop_keeping_local').args), { path: '/work/customer-portal', file: 'src/b.rs' });
assert.equal(document.querySelector('.kept-file'), null);
const plainMenu = new window.MouseEvent('contextmenu', { bubbles: true, cancelable: true });
document.querySelector('.main').dispatchEvent(plainMenu);
assert.equal(plainMenu.defaultPrevented, true, 'no webview menu');
const textMenu = new window.MouseEvent('contextmenu', { bubbles: true, cancelable: true });
$('commit-msg').dispatchEvent(textMenu);
assert.equal(textMenu.defaultPrevented, false, 'in a text field cut and paste stays');

// 55. Cleaning up commits: fixups are in place right away, choices, moving, rewriting and undo.
bm = await menuFor('feature/x');
menuItem(bm, 'Clean up commits').click();
await tick(); await wait(80);
assert.equal(last('cleanup_info').args.from, 'd'.repeat(40), 'starts at the oldest unpushed');
assert.equal($('page-cleanup').hidden, false);
assert.equal($('nav-history').getAttribute('aria-current'), 'page');
assert.equal($('rb-title').textContent, 'Clean up commits on feature/x');
const rbRows = () => [...$('rb-list').querySelectorAll('.rb-row')];
const rbShort = () => rbRows().map((r) => r.querySelector('.mono').textContent);
assert.deepEqual(rbShort(), ['eeeeeee', '1111111', 'fffffff', 'ddddddd'], 'fixup sits above its commit');
assert.match(rbRows()[2].className, /fixup/);
assert.match(rbRows()[2].textContent, /Joins ddddddd “Add A”; this message is dropped/);
const firstSteps = plain(last('cleanup_preview').args.steps);
assert.deepEqual(firstSteps.map((x) => [x.id[0], x.action]), [['d', 'pick'], ['f', 'fixup'], ['1', 'pick'], ['e', 'pick']], 'from old to new');
assert.equal($('rb-go').textContent, 'Rewrite (4 → 3 commits)');
assert.match($('rb-checks').textContent, /No conflicts expected/);
// Squash and fixup are not possible on the bottom commit.
const lowestActs = [...rbRows()[3].querySelectorAll('.rb-acts .seg')];
assert.equal(lowestActs.find((b) => b.textContent === 'Squash').disabled, true);
// Drop WIP, give B a new message.
[...rbRows()[0].querySelectorAll('.rb-acts .seg')].find((b) => b.textContent === 'Drop').click();
[...rbRows()[1].querySelectorAll('.rb-acts .seg')].find((b) => b.textContent === 'Edit message').click();
const msgBox = rbRows()[1].querySelector('textarea');
msgBox.value = 'Add B\n\nwith explanation';
msgBox.dispatchEvent(new window.Event('input'));
await wait(500);
const st2 = plain(last('cleanup_preview').args.steps);
assert.deepEqual(st2.find((x) => x.id[0] === '1'), { id: '1'.repeat(40), action: 'reword', message: 'Add B\n\nwith explanation' });
assert.equal(st2.find((x) => x.id[0] === 'e').action, 'drop');
assert.match($('rb-checks').textContent, /The files end up different from now/);
// Move with Alt+↓ on the handle.
rbRows()[1].querySelector('.rb-handle').dispatchEvent(new window.KeyboardEvent('keydown', { key: 'ArrowDown', altKey: true, bubbles: true }));
assert.deepEqual(rbShort(), ['eeeeeee', 'fffffff', '1111111', 'ddddddd']);
assert.equal(document.activeElement, rbRows()[2].querySelector('.rb-handle'), 'focus follows');
// Back to how it was, then the fixup again and rewrite.
$('rb-reset').click();
await wait(300);
assert.deepEqual(rbShort(), ['fffffff', 'eeeeeee', '1111111', 'ddddddd']);
assert.equal($('rb-go').disabled, true, 'nothing changed');
[...rbRows()[1].querySelectorAll('.rb-acts .seg')].find((b) => b.textContent === 'Squash').click();
await wait(300);
assert.equal($('rb-go').disabled, false);
assert.ok($('rb-msg').querySelector('textarea'), 'message of the squashed commit');
$('rb-go').click();
await tick(); await tick();
assert.equal(last('cleanup_apply').args.base, '0'.repeat(40));
assert.equal($('page-history').hidden, false);
assert.match($('toast-text').textContent, /Commits cleaned up: 4 → 3/);
$('toast-action').click();
await tick(); await tick();
assert.deepEqual(plain(last('cleanup_undo').args), { path: '/work/customer-portal', oldTip: 'f'.repeat(40), newTip: 'e'.repeat(40) });
// Fixup for a commit, from the context menu.
rightClick(document.querySelector('.commit'));
assert.ok(ctxItem('Clean up from here…'));
ctxItem('Fixup for this commit').click();
await tick(); await tick();
assert.equal(last('commit_fixup').args.id, 'a'.repeat(40));
assert.match($('toast-text').textContent, /Fixup commit abc1234 made/);

// 56. Switching accounts opens where you left off there.
$('nav-rules').click();
await tick();
const wsOpensBefore = calls.filter((c) => c.command === 'open_repo').length;
$('acc-btn').click();
[...$('acc-list').querySelectorAll('.item')].find((b) => b.textContent.includes('personal')).click();
await tick(); await tick();
await tick();
assert.equal($('acc-label').textContent, 'personal · GitHub');
assert.equal($('repo-name').textContent, 'recipes-api', 'the last repository of personal');
assert.equal($('page-history').hidden, false);
assert.equal($('recent-list').textContent.includes('customer-portal'), false, 'the work repository is not under personal');
$('acc-btn').click();
assert.match($('acc-list').textContent, /work · Azure DevOps.*customer-portal/);
[...$('acc-list').querySelectorAll('.item')].find((b) => b.textContent.includes('work')).click();
await tick(); await tick(); await tick();
assert.equal($('work').hidden, false);
assert.equal(calls.filter((c) => c.command === 'open_repo').length > wsOpensBefore, true);
assert.equal(last('open_repo').args.path, '/work/customer-portal');
assert.equal($('page-rules').hidden, false, 'back on the page where you were');
$('nav-history').click();
await tick();

// 56b. Pull requests: the active Azure DevOps account, a token first, then the list grouped per repository.
delete azOrgs.work;
prList = [];
const prCallsBefore = calls.filter((c) => c.command === 'azure_pull_requests').length;
$('nav-pulls').click();
await tick(); await tick();
assert.equal($('page-pulls').hidden, false);
assert.equal($('pr-setup').hidden, false);
assert.match($('pr-setup').textContent, /Connect Azure DevOps for account work/);
assert.match($('pr-setup').textContent, /Code: Read/);
assert.equal($('pr-token').type, 'password');
assert.equal(calls.filter((c) => c.command === 'azure_pull_requests').length, prCallsBefore, 'no request without a token');
const prAt = (min) => new Date(Date.now() - min * 60000).toISOString();
prList = [
  { id: 4812, title: 'HYP-2231 Fixed <b>rate</b>', description: 'Adds the period.\nSecond line.', project: 'Mortgages', repository: 'mortgages-api', sourceBranch: 'main', targetBranch: 'release', status: 'active', draft: false, mergeStatus: 'succeeded', created: prAt(10), closed: null,
    reviewers: [{ name: 'Jolijn van Huffelen', vote: 'approved', required: false, group: false }, { name: '[Mortgages]\\Team Mortgages', vote: 'none', required: true, group: true }], url: 'https://dev.azure.com/contoso/Mortgages/_git/mortgages-api/pullrequest/4812', localRemote: 'origin' },
  { id: 4790, title: 'HYP-2198 Partner income', description: '', project: 'Mortgages', repository: 'mortgages-api', sourceBranch: 'bugfix/HYP-2198', targetBranch: 'main', status: 'active', draft: false, mergeStatus: 'conflicts', created: prAt(60 * 26), closed: null, reviewers: [], url: 'https://dev.azure.com/contoso/Mortgages/_git/mortgages-api/pullrequest/4790', localRemote: null },
  { id: 1377, title: 'HYP-2240 Monthly costs', description: '', project: 'Mortgages', repository: 'portal', sourceBranch: 'feature/HYP-2240', targetBranch: 'develop', status: 'active', draft: true, mergeStatus: 'notSet', created: prAt(60 * 50), closed: null, reviewers: [], url: '', localRemote: null },
];
prReview = [
  { ...prList[1], id: 5001, title: 'Please look', myVote: 'none' },
  { ...prList[1], id: 5002, title: 'Seen already', myVote: 'approved' },
  { ...prList[1], id: 5003, title: 'Still a draft', draft: true, myVote: 'none' },
];
$('pr-org').value = 'contoso';
$('pr-token').value = 'azure-pat-123';
$('pr-token-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick(); await tick();
assert.deepEqual(plain(last('azure_connect').args), { account: 'work', organization: 'contoso', token: 'azure-pat-123' });
assert.equal($('pr-token') ? $('pr-token').value : '', '', 'the token field is empty again');
assert.equal($('pr-setup').hidden, true);
assert.deepEqual(plain(calls.filter((c) => c.command === 'azure_pull_requests' && c.args.role === 'mine').at(-1).args), { account: 'work', role: 'mine', state: 'active', fresh: false, path: '/work/customer-portal' });
assert.match($('pr-meta').textContent, /organization contoso via account work/);
const groups = [...document.querySelectorAll('#pr-list .pr-group')].map((h) => h.textContent.replace(/\s+/g, ' ').trim());
assert.deepEqual(groups, ['Mortgages / mortgages-api 2', 'Mortgages / portal 1']);
assert.equal(document.querySelectorAll('#pr-list .pr-row').length, 3);
assert.match($('pr-list').textContent, /HYP-2231 Fixed <b>rate<\/b>/, 'titles are text, not HTML');
assert.match($('pr-list').textContent, /1 of 2 approved/);
assert.match($('pr-list').textContent, /Merge conflicts/);
assert.match($('pr-list').textContent, /Draft/);
assert.equal($('nav-pulls-badge').textContent, '1', 'the menu counts what waits for your vote');
assert.equal($('nav-pulls-badge').hidden, false);
// The newest is selected: reviewers, merge state and description.
assert.match($('pr-detail').textContent, /Jolijn van Huffelen.*Approved/);
assert.match($('pr-detail').textContent, /Team Mortgages · required.*No vote yet/);
assert.match($('pr-detail').textContent, /No conflicts/);
assert.match($('pr-detail').textContent, /Adds the period/);
assert.equal($('pr-checkout').disabled, false, 'the open repository is this one');
$('pr-open').click();
await tick();
assert.deepEqual(plain(last('open_azure').args), { url: 'https://dev.azure.com/contoso/Mortgages/_git/mortgages-api/pullrequest/4812' });
// Another pull request: its repository is not open here, so no checkout.
document.querySelectorAll('#pr-list .pr-row')[1].click();
await tick();
assert.equal($('pr-checkout').disabled, true);
assert.match($('pr-detail').textContent, /No reviewers yet/);
// Filters ask Azure DevOps again.
$('pr-filter-completed').click();
await tick(); await tick();
assert.equal(last('azure_pull_requests').args.state, 'completed');
assert.match($('pr-list').textContent, /No completed pull requests/);
assert.equal($('nav-pulls-badge').textContent, '1');
prSkipped = ['Archive'];
$('pr-filter-active').click();
await tick(); await tick();
assert.match($('pr-skipped').textContent, /No answer from Archive/);
assert.equal(document.querySelectorAll('#pr-list .pr-row').length, 3, 'the others are still listed');
prSkipped = [];
$('pr-refresh').click();
await tick(); await tick();
assert.equal($('pr-skipped'), null);
// Checking out a branch that is already on the remote goes to the history.
document.querySelectorAll('#pr-list .pr-row')[0].click();
await tick();
$('pr-checkout').click();
await tick(); await tick(); await tick();
assert.deepEqual(plain(last('switch_branch').args), { path: '/work/customer-portal', name: 'origin/main' });
assert.equal($('page-history').hidden, false);
// The list to review shows your own vote; refreshing by hand also asks for the projects again.
$('nav-pulls').click();
await tick(); await tick();
$('pr-role-review').click();
await tick(); await tick();
assert.equal(last('azure_pull_requests').args.role, 'review');
assert.match($('pr-list').textContent, /Please look.*Waits for your vote/);
assert.match($('pr-list').textContent, /Seen already.*You: Approved/);
$('pr-refresh').click();
await tick(); await tick();
assert.equal(last('azure_pull_requests').args.fresh, true);
prReview = [];
$('pr-refresh').click();
await tick(); await tick();
assert.match($('pr-list').textContent, /No pull requests with you as a reviewer/);
assert.equal($('nav-pulls-badge').hidden, true);
$('pr-role-mine').click();
await tick(); await tick();
$('nav-history').click();
await tick();
// An expired token: the error offers to replace it.
failNext = { command: 'azure_pull_requests', error: { code: 'az_unauthorized', message: 'x', arg: null } };
$('nav-pulls').click();
await tick(); await tick();
$('pr-refresh').click();
await tick(); await tick();
assert.match($('pr-list-panel').textContent, /did not accept the token/);
assert.ok([...$('pr-list-panel').querySelectorAll('button')].some((b) => b.textContent === 'Replace token'));
$('nav-history').click();
await tick();

// 57. A folder with repositories per account: in the repository menu, with search; opening links to that account.
$('repo-btn').click();
await tick(); await tick();
assert.match($('repo-found').textContent, /Folder of work/);
assert.match($('repo-found').textContent, /Choose the folder where your repositories already are/);
const pickFolders = calls.filter((c) => c.command === 'pick_folder').length;
[...$('repo-found').querySelectorAll('button')].find((b) => b.textContent === 'Choose folder…').click();
await tick(); await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'pick_folder').length, pickFolders + 1);
assert.equal(last('scan_repos').args.folder, '/work/projects');
assert.match($('toast-text').textContent, /Repositories of work are in \/work\/projects/);
$('repo-btn').click();
await tick(); await tick();
assert.equal($('repo-found').querySelectorAll('.found-list .item').length, 9);
const fq = $('menu-found-q');
fq.value = 'mort';
fq.dispatchEvent(new window.Event('input'));
assert.equal($('repo-found').querySelectorAll('.found-list .item').length, 1);
assert.equal(document.activeElement.id, 'menu-found-q', 'focus stays in the search field');
$('repo-found').querySelector('.found-list .item').click();
await tick(); await tick(); await tick();
assert.ok(calls.some((c) => c.command === 'open_repo' && c.args.path === '/work/projects/mortgages-api'));
// Cloning picks that folder by default.
$('repo-btn').click();
$('clone-open').click();
await tick(); await tick();
assert.equal($('c-parent').textContent, '/work/projects');
$('clone-close').click();

// 58. The ticket number from the branch name is shown as a placeholder in the commit field; Tab inserts it.
current = snapshot({ branch: 'feature/mortgages/HYP-482-status-filter' });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
$('commit-msg').value = '';
$('commit-msg').dispatchEvent(new window.Event('input'));
assert.equal($('commit-msg').placeholder, 'HYP-482 What did you change?');
assert.equal($('ticket-hint').hidden, false);
assert.equal($('ticket-hint').textContent, 'Press Tab to start with HYP-482');
const tabKey = new window.KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true });
$('commit-msg').dispatchEvent(tabKey);
assert.equal(tabKey.defaultPrevented, true);
assert.equal($('commit-msg').value, 'HYP-482 ');
assert.equal($('ticket-hint').hidden, true);
// With text in it Tab just works as Tab.
const tabAgain = new window.KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true });
$('commit-msg').dispatchEvent(tabAgain);
assert.equal(tabAgain.defaultPrevented, false);
// Without a ticket in the name no placeholder; release-1 is not a ticket.
current = snapshot({ branch: 'release-2026' });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
$('commit-msg').value = '';
$('commit-msg').dispatchEvent(new window.Event('input'));
assert.equal($('commit-msg').placeholder, 'What did you change?');
assert.equal($('ticket-hint').hidden, true);
current = snapshot();
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();

// 59. Extra features on and off in Settings: Terminal, Pipelines and Rules.
$('nav-pipelines').click();
await tick(); await tick();
assert.equal($('page-pipelines').hidden, false);
$('settings-btn').click();
await tick();
assert.equal($('s-feat-pipelines').checked, true);
$('s-feat-pipelines').click();
await tick();
assert.equal($('nav-pipelines').hidden, true, 'Pipelines gone from the menu');
assert.equal($('page-history').hidden, false, 'back to the history');
$('s-feat-terminal').click();
$('s-feat-rules').click();
assert.equal($('s-feat-amend').checked, true);
$('s-feat-amend').click();
await tick();
assert.equal($('amend-row').hidden, true, 'amend checkbox gone');
assert.equal($('nav-terminal').hidden, true);
assert.equal($('nav-rules').hidden, true);
$('settings-close').click();
// Fetching runs no rules and does not check GitHub.
const featRunsBefore = calls.filter((c) => c.command === 'rule_run').length;
const featPlBefore = calls.filter((c) => c.command === 'pipelines_info').length;
$('fetch-btn').click();
await tick(); await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'rule_run').length, featRunsBefore);
assert.equal(calls.filter((c) => c.command === 'pipelines_info').length, featPlBefore);
// On again.
$('settings-btn').click();
for (const name of ['terminal', 'pipelines', 'rules', 'amend']) $(`s-feat-${name}`).click();
$('s-feat-pulls').click();
assert.equal($('nav-pulls').hidden, true, 'Pull requests can be switched off');
$('s-feat-pulls').click();
assert.equal($('nav-pulls').hidden, false);
await tick();
assert.equal($('amend-row').hidden, false);
assert.equal($('nav-terminal').hidden, false);
assert.equal($('nav-pipelines').hidden, false);
assert.equal($('nav-rules').hidden, false);
$('settings-close').click();
await tick();

// 60. Settings, shortcuts and other dialogs close with a click outside, not with a click inside.
const clickAt = (el, x, y) => {
  el.dispatchEvent(new window.MouseEvent('pointerdown', { bubbles: true, clientX: x, clientY: y }));
  el.dispatchEvent(new window.MouseEvent('click', { bubbles: true, clientX: x, clientY: y }));
};
for (const [btn, dlg] of [['settings-btn', 'settings-dialog'], ['keys-btn', 'keys-dialog']]) {
  $(btn).click();
  await tick();
  const d = $(dlg);
  assert.equal(d.hasAttribute('open'), true);
  d.getBoundingClientRect = () => ({ left: 100, right: 500, top: 100, bottom: 400 });
  clickAt(d, 300, 200);
  assert.equal(d.hasAttribute('open'), true, `${dlg}: a click inside keeps it open`);
  clickAt(d, 20, 20);
  assert.equal(d.hasAttribute('open'), false, `${dlg}: a click outside closes it`);
}

// 51b. Feedback while something slow runs: the action, the step and how far git is.
{
  let release;
  hold = { command: 'push', promise: new Promise((r) => { release = r; }) };
  $('push-btn').click();
  await tick();
  const bar = () => document.querySelector('header .activity');
  assert.ok(bar(), 'the indicator appears right away');
  assert.match(bar().textContent, /Pushing…/, 'before the first step: the action itself');
  handlers['git-progress']({ payload: { step: 'Pushing {name} to {remote}', args: { name: 'feature/x', remote: 'origin' }, phase: null, percent: null } });
  await tick();
  assert.match(bar().textContent, /Pushing feature\/x to origin…/);
  assert.doesNotMatch(bar().textContent, /Pushing…/, 'the step replaces the general text');
  assert.equal(bar().querySelector('[role=progressbar]').getAttribute('aria-valuenow'), null, 'no percentage yet');
  handlers['git-progress']({ payload: { step: null, args: {}, phase: 'Writing objects', percent: 45 } });
  await tick();
  assert.match(bar().textContent, /Writing objects 45%/);
  assert.equal(bar().querySelector('[role=progressbar]').getAttribute('aria-valuenow'), '45');
  assert.equal($('busy').textContent, 'Pushing… Pushing feature/x to origin', 'screen readers get the step, not every percentage');
  hold = null;
  release();
  await tick(); await tick();
  assert.equal(bar(), null, 'gone when the action is done');
  // Progress that arrives after the action is ignored.
  handlers['git-progress']({ payload: { step: 'Fetching from the remotes', args: {}, phase: null, percent: null } });
  await tick();
  assert.equal(bar(), null);
}

// 51c. Dragging main onto the current branch offers to update it; a click stays a click.
{
  const row = (name) => document.querySelector(`.branch[data-name="${name}"]`);
  const main = row('main').querySelector('.branch-main');
  const target = row('feature/x');
  const realFromPoint = document.elementFromPoint;
  document.elementFromPoint = () => target.querySelector('.branch-main');
  const ev = (type, x, y) => new window.MouseEvent(type, { bubbles: true, button: 0, clientX: x, clientY: y });
  // A tiny movement is not a drag.
  main.dispatchEvent(ev('pointerdown', 10, 10));
  window.dispatchEvent(ev('pointermove', 12, 11));
  await tick();
  assert.equal(document.querySelector('.drag-ghost'), null);
  window.dispatchEvent(ev('pointerup', 12, 11));
  // A real drag shows where it would go.
  main.dispatchEvent(ev('pointerdown', 10, 10));
  window.dispatchEvent(ev('pointermove', 60, 80));
  await tick();
  assert.match(document.querySelector('.drag-ghost').textContent, /main\s*→\s*feature\/x/);
  assert.ok(target.classList.contains('drop-target'));
  assert.ok(row('main').classList.contains('drag-source'));
  // Escape cancels.
  window.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  await tick();
  assert.equal(document.querySelector('.drag-ghost'), null);
  assert.equal($('act-dialog').hasAttribute('open'), false);
  // Drag again and drop.
  main.dispatchEvent(ev('pointerdown', 10, 10));
  window.dispatchEvent(ev('pointermove', 60, 80));
  window.dispatchEvent(ev('pointerup', 60, 80));
  await tick(); await tick();
  document.elementFromPoint = realFromPoint;
  assert.equal(document.querySelector('.drag-ghost'), null);
  assert.equal($('act-title').textContent, 'Update feature/x');
  assert.deepEqual(plain(last('branch_update').args), { path: '/work/customer-portal', name: 'feature/x', base: 'main', apply: false });
  assert.match($('act-body').textContent, /3 new commits from main/);
  assert.ok(dlgBtn('Rebase instead…'), 'the current branch can also be rebased');
  // Another source with expected conflicts: nothing is changed, merging and resolving is offered.
  $('dlg-source').value = 'origin/main';
  $('dlg-source').dispatchEvent(new window.Event('change'));
  await tick(); await tick();
  assert.match($('act-body').textContent, /A conflict is expected in 1 file/);
  assert.ok(dlgBtn('Merge and resolve…'));
  $('dlg-source').value = 'main';
  $('dlg-source').dispatchEvent(new window.Event('change'));
  await tick(); await tick();
  dlgBtn('Update').click();
  await tick(); await tick();
  assert.deepEqual(plain(last('branch_update').args), { path: '/work/customer-portal', name: 'feature/x', base: 'main', apply: true });
  assert.equal($('act-dialog').hasAttribute('open'), false);
  assert.match($('toast-text').textContent, /main is merged into feature\/x/);
}

// 61. Before closing: Rust watches the open repository while the setting is on, and Tak
// asks when work would stay behind (also when Windows signs out or shuts down).
assert.equal(plain(last('quit_guard').args).path, '/work/customer-portal');
assert.equal($('s-quit').value, 'warn', 'on by default');
$('s-quit').value = 'close';
$('s-quit').dispatchEvent(new window.Event('change'));
await tick();
assert.equal(plain(last('quit_guard').args).path, null);
$('s-quit').value = 'warn';
$('s-quit').dispatchEvent(new window.Event('change'));
await tick();
assert.equal(plain(last('quit_guard').args).path, '/work/customer-portal');
handlers['quit-requested']({ payload: { path: '/work/customer-portal', changes: 1, unpushed: [{ branch: 'feature/x', count: 2 }], session: true } });
await tick();
assert.equal($('act-title').textContent, 'Close Tak?');
assert.match($('act-body').textContent, /2 commits on feature\/x are not pushed/);
assert.match($('act-body').textContent, /1 file has local changes/);
assert.match($('act-body').textContent, /Windows is waiting to sign out or shut down/);
dlgBtn('Keep Tak open').click();
await tick();
assert.equal($('act-dialog').hasAttribute('open'), false);
assert.ok(last('quit_cancel'), 'keeping Tak open: the next close asks again');
assert.equal(last('quit_now'), undefined, 'keeping Tak open does not close');
handlers['quit-requested']({ payload: { path: '/work/customer-portal', changes: 0, unpushed: [{ branch: 'main', count: 1 }], session: false } });
await tick();
assert.match($('act-body').textContent, /1 commit on main is not pushed/);
assert.doesNotMatch($('act-body').textContent, /Windows is waiting|local changes/);
dlgBtn('Close anyway').click();
await tick();
assert.ok(last('quit_now'), 'closing anyway goes to Rust');
$('act-dialog').removeAttribute('open');

// 56. Amend belongs to one commit: another repository or another checked-out commit turns it off.
const show = async (snap) => {
  current = snap;
  window.dispatchEvent(new window.Event('focus'));
  await tick(); await tick(); await tick();
};
const setMsg = (text) => { $('commit-msg').value = text; $('commit-msg').dispatchEvent(new window.Event('input')); };
const amendOn = async () => { $('amend').click(); await tick(); await tick(); };
$('nav-history').click();
await show(snapshot({ head: 'a'.repeat(40) }));
setMsg('');
await amendOn();
assert.equal($('amend').checked, true);
assert.equal($('commit-msg').value, 'previous message');
await show(snapshot({ head: 'a'.repeat(40) }));
assert.equal($('amend').checked, true, 'a refresh on the same commit keeps it');
await show(snapshot({ head: 'b'.repeat(40), branch: 'main' }));
assert.equal($('amend').checked, false, 'another commit is checked out');
assert.equal($('commit-msg').value, '', 'the old message goes too');
await show(snapshot({ head: 'a'.repeat(40) }));
await amendOn();
setMsg('typed myself');
await show(snapshot({ head: 'b'.repeat(40) }));
assert.equal($('commit-msg').value, 'typed myself', 'own text stays');

await show(snapshot({ head: 'a'.repeat(40) }));
await amendOn();
cloned.add('/work/projects/other');
$('repo-btn').click();
await tick(); await tick();
const otherRepo = [...document.querySelectorAll('#repo-menu .item')].find((b) => !b.textContent.includes('customer-portal'));
const amendsBefore = calls.filter((c) => c.command === 'amend').length;
otherRepo.click();
await tick(); await tick(); await tick(); await tick();
assert.notEqual(last('open_repo').args.path, '/work/customer-portal');
assert.equal($('amend').checked, false, 'amend does not come along to another repository');
assert.equal($('commit-msg').value, '', 'nor does the message');
$('repo-btn').click();
await tick(); await tick();
[...document.querySelectorAll('#repo-menu .item')].find((b) => b.textContent.includes('/work/customer-portal')).click();
await tick(); await tick(); await tick(); await tick();
assert.equal($('commit-msg').value, 'typed myself', 'the draft is back in its own repository');
assert.equal($('amend').checked, false);
assert.equal(calls.filter((c) => c.command === 'amend').length, amendsBefore);
setMsg('');

// 57. A branch that follows a remote branch with another name is published under its own name.
await show(snapshot({ head: 'a'.repeat(40), upstream: 'origin/main' }));
pushState = { ahead: 1, behind: 1, needsForce: false, overwritten: [], expected: null, upstream: 'origin/main', publishAs: 'origin/feature/x' };
const forcesBefore = calls.filter((c) => c.command === 'push_force' || c.command === 'push').length;
$('push-btn').click();
await tick(); await tick();
assert.equal($('act-title').textContent, 'Push under its own name');
assert.match($('act-body').textContent, /follows origin\/main.*Pushes to origin\/feature\/x.*origin\/main stays as it is/);
dlgBtn('Push as origin/feature/x').click();
await tick(); await tick();
assert.deepEqual(plain(last('branch_publish').args), { path: '/work/customer-portal', name: 'feature/x' });
assert.equal(calls.filter((c) => c.command === 'push_force' || c.command === 'push').length, forcesBefore);
pushState = { ahead: 2, behind: 0, needsForce: false, overwritten: [], expected: null };

// Renaming on the remote too is only offered for the branch's own remote branch.
const withOwn = (own) => snapshot({ branches: snapshot().branches.map((b) => (b.name === 'feature/x' ? { ...b, ownRemote: own } : b)) });
for (const own of [true, false]) {
  await show(withOwn(own));
  const menu = await menuFor('feature/x');
  menuItem(menu, 'Rename…').click();
  await tick(); await tick();
  assert.equal(!!$('act-body').querySelector('input[type=checkbox]'), own);
  if (!own) assert.match($('act-body').textContent, /origin\/feature\/x stays as it is/);
  $('dlg-name').value = 'feature/z';
  $('dlg-name').dispatchEvent(new window.Event('input'));
  dlgBtn('Rename').click();
  await tick(); await tick();
  assert.equal(last('branch_rename').args.onRemote, own);
}

// 58. The local version of a kept file that cannot be in place now: shown, or thrown away.
await show(snapshot({ kept: [{ path: 'cfg/dev.json', changed: true, waiting: 'nothere' }] }));
const waitingRow = document.querySelector('.kept-file');
assert.match(waitingRow.textContent, /cfg\/dev\.json.*not on this branch; your version is saved/);
waitingRow.querySelector('button').click();
await tick(); await tick();
assert.deepEqual(plain(last('kept_copy_show').args), { path: '/work/customer-portal', file: 'cfg/dev.json' });
document.querySelector('.kept-file .file-discard').click();
await tick();
assert.match($('act-body').textContent, /cannot be undone/);
dlgBtn('Throw away').click();
await tick(); await tick();
assert.deepEqual(plain(last('kept_copy_drop').args), { path: '/work/customer-portal', file: 'cfg/dev.json' });
await show(snapshot({ kept: [{ path: 'cfg/dev.json', changed: true, waiting: 'operation' }] }));
assert.match(document.querySelector('.kept-file').textContent, /comes back when this is finished/);
assert.equal(document.querySelector('.kept-file .file-discard'), null, 'not during a merge');

// 59. Editing a conflict by hand keeps Windows line endings.
const crlfFile = {
  path: 'win.cs', hasOurs: true, hasTheirs: true, mixedEncoding: false,
  segments: [
    { kind: 'text', text: 'a\r\n', ours: '', base: null, theirs: '', oursLabel: '', theirsLabel: '' },
    { kind: 'conflict', text: '', ours: 'B\r\n', base: null, theirs: 'C\r\n', oursLabel: 'HEAD', theirsLabel: 'x' },
  ],
  threeWay: [{ kind: 'same', from: '', base: ['a\r\n'], ours: ['a\r\n'], theirs: ['a\r\n'] }, { kind: 'conflict', from: '', base: ['b\r\n'], ours: ['B\r\n'], theirs: ['C\r\n'] }],
};
nextConflictFile = crlfFile;
const clash = [{ path: 'win.cs', originalPath: null, staged: null, unstaged: null, conflicted: true }];
await show(snapshot({ changes: clash, operation: { kind: 'merge', conflicts: ['win.cs'], step: null, steps: null, message: 'm' } }));
document.querySelector('.file .btn.tiny').click();
await tick(); await tick(); await tick();
[...$('page-conflicts').querySelectorAll('button')].find((b) => b.textContent === 'Edit by hand').click();
await tick();
const area = document.querySelector('.cf-edit');
area.value = 'a\nB and C\n';
area.dispatchEvent(new window.Event('input'));
[...$('page-conflicts').querySelectorAll('button')].find((b) => b.textContent === 'Mark as resolved').click();
await tick(); await tick();
assert.equal(last('resolve_text').args.content, 'a\r\nB and C\r\n');
nextConflictFile = { ...crlfFile, mixedEncoding: true, segments: [], threeWay: null };
await show(snapshot({ changes: clash, operation: { kind: 'merge', conflicts: ['win.cs'], step: null, steps: null, message: 'm' } }));
$('nav-history').click();
await tick();
document.querySelector('.file .btn.tiny').click();
await tick(); await tick(); await tick();
assert.match($('page-conflicts').textContent, /different text encodings/);
nextConflictFile = null;
$('nav-history').click();
await show(snapshot());

// 60. A remote that cannot be reached is named; the rest of the fetch counts.
fetchFailed = ['old'];
$('fetch-btn').click();
await tick(); await tick(); await tick();
assert.match($('toast-text').textContent, /Fetched, but old could not be reached/);
fetchFailed = [];

// 61. After a push: a button to make the pull request, also in the menu of the branch.
const prSnap = snapshot({ branches: snapshot().branches.map((b) => (b.name === 'feature/x' ? { ...b, ownRemote: true, newPr: true } : b)) });
await show(prSnap);
$('push-btn').click();
await tick(); await tick(); await tick();
assert.equal($('toast-action').textContent, 'Create pull request');
$('toast-action').click();
await tick();
assert.deepEqual(plain(last('open_new_pr').args), { path: '/work/customer-portal', branch: 'feature/x' });
assert.ok(menuItem(await menuFor('feature/x'), 'Create pull request'));
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
await tick();
assert.equal(menuItem(await menuFor('main'), 'Create pull request'), undefined, 'not for the default branch');
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
await tick();

// 62. A squash-merged branch that a rule deleted can come back.
rules = [{ id: 'clean', name: 'Clean up', action: 'delete-merged', pattern: 'feature/*', base: 'main', trigger: 'manual', enabled: true }];
ruleSteps = () => [{ branch: 'feature/old', code: 'deleted_squashed', count: 0, files: [], changed: true, blocked: false, tip: '7'.repeat(40) }];
$('repo-btn').click();
await tick(); await tick();
[...document.querySelectorAll('#repo-menu .item')].find((b) => b.textContent.includes('/work/customer-portal')).click();
await tick(); await tick(); await tick(); await tick();
$('nav-rules').click();
await tick();
[...$('rule-list').querySelectorAll('button')].find((b) => b.textContent === 'Run').click();
await tick(); await tick(); await tick();
assert.match($('rule-steps').textContent, /feature\/old.*squash-merged into the base/);
document.querySelector('.step-back').click();
await tick(); await tick();
assert.deepEqual(plain(last('branch_create').args), { path: '/work/customer-portal', name: 'feature/old', start: '7'.repeat(40), checkout: false, publish: false });
$('nav-history').click();
await tick();

// 63. Staging only reads the local changes again; if something else changed too, everything.
await show(snapshot({ head: 'a'.repeat(40) }));
const fullBefore = calls.filter((c) => c.command === 'snapshot').length;
current = snapshot({ head: 'a'.repeat(40), changes: snapshot().changes.map((c) => (c.path === 'src/b.rs' ? { ...c, staged: 'modified', unstaged: null } : c)) });
document.querySelectorAll('#file-list .file-check input')[1].click();
await tick(); await tick();
assert.equal(last('stage').args.files[0], 'src/b.rs');
assert.equal(document.querySelectorAll('#file-list .file-check input')[1].checked, true);
assert.equal(calls.filter((c) => c.command === 'snapshot').length, fullBefore, 'no full refresh');
current = snapshot({ head: 'b'.repeat(40), ahead: 3 });
document.querySelectorAll('#file-list .file-check input')[1].click();
await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'snapshot').length, fullBefore + 1, 'a commit in the terminal is noticed');

// 52. Removing a repository: from the list, or the folder to the trash.
$('repo-btn').click();
document.querySelector('#recent-list .recent-remove').click();
await tick(); await tick();
assert.equal($('act-title').textContent, 'Remove repository');
[...$('act-body').querySelectorAll('.radio-card')].find((r) => /Recycle Bin|Trash/.test(r.textContent)).querySelector('input').click();
assert.match($('act-body').textContent, /2 commits on feature\/x are not pushed/);
(dlgBtn('Move to the Trash') || dlgBtn('Move to the Recycle Bin')).click(); // the name depends on the system
await tick(); await tick();
assert.deepEqual(plain(last('repo_trash').args), { path: '/work/customer-portal' });
assert.equal($('welcome').hidden, false);
assert.equal($('work').hidden, true);

console.log(`smoke test passed: ${calls.length} commands faked`);
window.close();
