// Rooktest van het scherm. Laadt de build in web/dist in jsdom, vervangt de Rust-kant
// door een nagebootste `invoke` en controleert wat er op het scherm komt en
// welke commando's het scherm terugstuurt.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { JSDOM } from 'jsdom';

const here = path.dirname(fileURLToPath(import.meta.url));
// jsdom draait geen modules, dus de bundel wordt als gewoon script geladen (hij heeft geen import
// of export). Eerst bouwen: `npm run build` in web/.
const page = (() => {
  const dist = path.join(here, '..', 'web', 'dist');
  if (!fs.existsSync(path.join(dist, 'main.js'))) {
    console.error('web/dist ontbreekt: bouw eerst het scherm met `npm run build` in web/.');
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
    root: '/werk/klantportaal', name: 'klantportaal', branch: 'feature/x', upstream: 'origin/feature/x',
    ahead: 2, behind: 1, hasRemote: true,
    changes: [
      { path: 'src/a.rs', originalPath: null, staged: 'modified', unstaged: null, conflicted: false },
      { path: 'src/b.rs', originalPath: null, staged: null, unstaged: 'modified', conflicted: false },
      { path: 'nieuw.txt', originalPath: null, staged: null, unstaged: 'untracked', conflicted: false },
    ],
    branches: [
      { name: 'feature/x', remote: false, upstream: 'origin/feature/x', tracking: 'counts', ahead: 2, behind: 1, isHead: true, time: 1, subject: 's' },
      { name: 'main', remote: false, upstream: 'origin/main', tracking: 'counts', ahead: 0, behind: 0, isHead: false, time: 1, subject: 's' },
      { name: 'origin/main', remote: true, upstream: null, tracking: 'none', ahead: 0, behind: 0, isHead: false, time: 1, subject: 's' },
    ],
    commits: [
      commit('a', 'werk op feature', { isHead: true, branches: ['feature/x'], joins: [] }),
      commit('b', '<img src=x onerror="window.gehackt=1">', { lane: 1, joins: [], through: [0], parentLanes: [0], branches: ['main', 'origin/main'] }),
      commit('c', 'eerste commit', { tags: ['v1.0'], parentLanes: [] }),
    ],
    accountId: null, identityName: 'Test', identityEmail: 'test@example.invalid',
    accounts: [
      { id: 'werk', name: 'Test', email: 'test@werk.invalid', provider: 'azure', sshKey: null, username: null },
      { id: 'prive', name: 'Test', email: 'test@prive.invalid', provider: 'github', sshKey: null, username: null },
    ],
    suggested: ['prive'],
    ...overrides,
  };
}

const calls = [];
let current = snapshot();
let failNext = null;
let terminalId = 6;
let rules = [];
let ruleSteps = () => [];
// Nagebootste GitHub-kant voor de Pipelines-pagina.
let plInfo = { repo: null, accountId: null, hasToken: false };
let plRuns = [];
let plJobs = [];
let plInputs = null;
let plSavedToken = null;
// Nagebootst klonen.
let clTokens = { prive: false };
let clFolder = '/werk/projecten';
const handlers = {};
// Nagebootst voor fase 2 tot 6.
let pushState = { ahead: 2, behind: 0, needsForce: false, overwritten: [], expected: null };
let remotes = [{ name: 'origin', url: 'https://example.invalid/klantportaal.git' }];
let nextConflicts = [];
const links = {};
const cloned = new Set();
const cleanupInfo = {
  branch: 'feature/x', base: '0'.repeat(40), tip: 'f'.repeat(40), dirty: false,
  commits: [
    { id: 'f'.repeat(40), shortId: 'fffffff', subject: 'fixup! A toevoegen', message: 'fixup! A toevoegen', author: 'Test', time: 4, pushed: false, fixupOf: 'd'.repeat(40), squash: false },
    { id: 'e'.repeat(40), shortId: 'eeeeeee', subject: 'WIP', message: 'WIP', author: 'Test', time: 3, pushed: false, fixupOf: null, squash: false },
    { id: '1'.repeat(40), shortId: '1111111', subject: 'B toevoegen', message: 'B toevoegen', author: 'Test', time: 2, pushed: false, fixupOf: null, squash: false },
    { id: 'd'.repeat(40), shortId: 'ddddddd', subject: 'A toevoegen', message: 'A toevoegen', author: 'Test', time: 1, pushed: true, fixupOf: null, squash: false },
  ],
};

// Elke map is een eigen repository met zijn eigen koppeling.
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
  switch (command) {
    case 'pick_folder': return clFolder;
    case 'scan_repos': return Array.from({ length: 9 }, (_, i) => ({ name: i === 0 ? 'hypotheken-api' : `repo-${i}`, path: `${args.folder}/${i === 0 ? 'hypotheken-api' : `repo-${i}`}` }));
    case 'snapshot': return mockSnapshot(args.path);
    case 'open_repo': {
      // Zoals link_target in Rust: gevraagd account, dan het enige dat bij de remote past,
      // dan het actieve, anders het eerste.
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
    case 'pull': return { outcome: 'diverged', commits: 0, ahead: 2, behind: 1 };
    case 'push': return null;
    case 'use_account': links[args.path] = args.id; if (args.path === current.root) current = { ...current, accountId: args.id, suggested: [] }; return [];
    case 'list_accounts': return current.accounts;
    case 'switch_branch': return 'main';
    case 'term_open': terminalId += 1; return terminalId;
    case 'diff_view':
    case 'file_diff': return {
      lines: [
        { kind: 'hunk', text: '@@ -1,2 +1,2 @@' }, { kind: 'context', text: 'fn main() {' },
        { kind: 'removed', text: `    oud(); // ${args.file}` }, { kind: 'added', text: '    <b>nieuw</b>();' },
      ],
      added: 1, removed: 1, binary: args.file.endsWith('.bin'), truncated: false,
    };
    case 'rules_list': return rules;
    case 'rule_save': rules = [...rules.filter((r) => r.id !== args.rule.id), args.rule]; return null;
    case 'rule_remove': rules = rules.filter((r) => r.id !== args.id); return null;
    case 'rule_run': return ruleSteps(args.apply);
    case 'pipelines_info': return { ...plInfo };
    case 'account_has_token': return !!clTokens[args.account];
    case 'history_search': return args.query === 'niets' ? [] : [
      commit('d', `gevonden: ${args.query} in ${args.field}`, { joins: [], parentLanes: [] }),
      commit('e', 'tweede treffer', { joins: [], parentLanes: [], author: 'Sanne' }),
    ];
    case 'commit_details': return {
      id: args.id, shortId: args.id.slice(0, 7), parents: args.id.startsWith('a') ? ['b'.repeat(40)] : ['c'.repeat(40), 'f'.repeat(40)],
      author: 'Maarten', email: 'm@example.invalid', time: 1800000000, committer: 'Maarten', commitTime: 1800000000,
      subject: '<b>status</b> tonen', body: 'Langere uitleg.\nTweede regel.', branches: ['feature/x'], tags: ['v1.0'], isHead: true,
      files: [
        { status: 'modified', path: 'src/a.rs', oldPath: null, added: 2, removed: 1 },
        { status: 'renamed', path: 'src/lib/b.rs', oldPath: 'src/b.rs', added: 1, removed: 0 },
        { status: 'added', path: 'logo.png', oldPath: null, added: null, removed: null },
        { status: 'deleted', path: 'oud.rs', oldPath: null, added: 0, removed: 4 },
      ],
    };
    case 'commit_diff': return { lines: [{ kind: 'hunk', text: '@@ -1 +1 @@' }, { kind: 'added', text: `nieuw in ${args.file} <i>x</i>` }], added: 1, removed: 0, binary: args.file.endsWith('.png'), truncated: false };
    case 'file_history': return [
      { commit: commit('a', 'status tonen', { joins: [], parentLanes: [] }), path: args.file, oldPath: 'src/b.rs', added: 1, removed: 0 },
      { commit: commit('c', 'eerste opzet', { joins: [], parentLanes: [], author: 'Daan' }), path: 'src/b.rs', oldPath: null, added: 4, removed: 0 },
    ];
    case 'blame': return {
      lines: [
        { commit: 'c'.repeat(40), line: 1, text: 'fn b() {}' }, { commit: 'c'.repeat(40), line: 2, text: 'fn c() {}' },
        { commit: 'a'.repeat(40), line: 3, text: 'fn <b>f</b>() {}' }, { commit: '0'.repeat(40), line: 4, text: 'nog niet' },
      ],
      commits: [
        { id: 'c'.repeat(40), shortId: 'ccccccc', author: 'Daan', time: 1700000000, summary: 'eerste opzet', uncommitted: false },
        { id: 'a'.repeat(40), shortId: 'aaaaaaa', author: 'Maarten', time: 1800000000, summary: 'status tonen', uncommitted: false },
        { id: '0'.repeat(40), shortId: '0000000', author: 'Not Committed Yet', time: 1800000100, summary: '', uncommitted: true },
      ],
      truncated: false,
    };
    case 'account_repos': return [
      { fullName: 'maarten/recept-api', name: 'recept-api', owner: 'maarten', description: 'C# API voor recepten', private: true, fork: false, archived: false, pushedAt: '2026-11-16T10:00:00Z' },
      { fullName: 'maarten/ReelStopper', name: 'ReelStopper', owner: 'maarten', description: '<b>Android</b>', private: false, fork: false, archived: false, pushedAt: '2026-11-10T10:00:00Z' },
      { fullName: 'topicus/oud', name: 'oud', owner: 'topicus', description: '', private: false, fork: true, archived: true, pushedAt: '2025-01-01T10:00:00Z' },
    ];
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
    case 'branch_delete_check': return { onlyHere: [commit('9', 'alleen hier', { joins: [], parentLanes: [] })], isCurrent: false, upstream: 'origin/main' };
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
    case 'reset_check': return { removed: [commit('a', 'werk op feature', { joins: [], parentLanes: [] })], pushed: 1, dirty: true };
    case 'last_commit': return { message: 'vorig bericht', pushed: true };
    case 'amend': return 'fff0000';
    case 'conflict_file': return {
      path: args.file, hasOurs: true, hasTheirs: true,
      segments: [
        { kind: 'text', text: 'begin\n', ours: '', base: null, theirs: '', oursLabel: '', theirsLabel: '' },
        { kind: 'conflict', text: '', ours: 'mijn <b>regel</b>\n', base: null, theirs: 'hun regel\n', oursLabel: 'HEAD', theirsLabel: 'main' },
        { kind: 'text', text: 'eind\n', ours: '', base: null, theirs: '', oursLabel: '', theirsLabel: '' },
      ],
    };
    case 'cleanup_default': return 'd'.repeat(40);
    case 'cleanup_info': return cleanupInfo;
    case 'cleanup_preview': {
      const groups = [];
      for (const st of args.steps) {
        if (st.action === 'drop') continue;
        if ((st.action === 'squash' || st.action === 'fixup') && groups.length) groups[groups.length - 1].ids.push(st.id);
        else groups.push({ ids: [st.id], subject: (st.message || cleanupInfo.commits.find((c) => c.id === st.id).subject).split('\n')[0], message: st.message || 'bericht' });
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
    // jsdom kent matchMedia niet; xterm.js vraagt ermee naar de pixeldichtheid.
    if (!window.matchMedia) {
      window.matchMedia = () => ({ matches: false, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {} });
    }
    // jsdom kent <dialog> maar toont hem niet; voor deze test is open/dicht genoeg.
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
// Objecten uit het venster hebben een eigen Object-prototype; vergelijk ze als gewone gegevens.
const plain = (value) => JSON.parse(JSON.stringify(value));

await new Promise((resolve) => window.addEventListener('load', resolve));
await tick();

// 1. Zonder repository: alleen het welkomscherm.
assert.equal($('welcome').hidden, false);
assert.equal($('work').hidden, true);
assert.equal($('fetch-btn').disabled, true);

// 2. Een map kiezen opent de repository en tekent alles.
$('welcome-open').click();
await tick(); await tick();
assert.equal($('welcome').hidden, true);
assert.equal($('work').hidden, false);
assert.equal($('repo-name').textContent, 'klantportaal');
assert.equal($('repo-branch').textContent, 'feature/x');
assert.equal(document.querySelectorAll('.branch').length, 3);
assert.equal(document.querySelectorAll('.commit').length, 3);
assert.equal(document.querySelectorAll('.file').length, 3);
assert.equal($('all-check').indeterminate, true, 'deels gestaged');
assert.match($('hist-meta').textContent, /feature\/x · Current · 2 ahead · 1 behind/);
assert.equal($('acc-label').textContent, 'prive · GitHub', 'gekoppeld aan het account dat bij de remote past');
assert.equal(document.documentElement.lang, 'en');
assert.equal($('fetch-btn').getAttribute('aria-label'), 'Fetch all');

// 3. Tekst uit de repository wordt nooit als HTML gelezen.
assert.equal(document.querySelectorAll('#commit-list img').length, 0);
assert.equal(window.gehackt, undefined);
assert.ok($('commit-list').textContent.includes('<img src=x'));

// 4. De graph tekent per commit een punt; de tweede rij heeft een passerende lijn.
const rows = [...document.querySelectorAll('.commit svg')];
assert.ok(rows.every((svg) => svg.querySelectorAll('circle').length >= 1));
assert.equal(rows[1].querySelectorAll('path').length, 2);

// 5. Committen kan pas met een bericht.
assert.equal($('commit-btn').disabled, true);
assert.equal($('commit-hint').textContent, '', 'geen uitleg onder de knop');
$('commit-msg').value = 'mijn wijziging';
$('commit-msg').dispatchEvent(new window.Event('input'));
assert.equal($('commit-btn').disabled, false);

// 6. Een vinkje bij een niet-gestaged bestand staget precies dat bestand.
const boxes = [...document.querySelectorAll('.file input')];
assert.deepEqual(boxes.map((b) => b.checked), [true, false, false]);
boxes[1].click();
await tick();
assert.deepEqual(plain(last('stage').args), { path: '/werk/klantportaal', files: ['src/b.rs'] });
// Een vinkje weghalen bij een gestaged bestand unstaget het.
document.querySelectorAll('.file input')[0].click();
await tick();
assert.deepEqual(plain(last('unstage').args), { path: '/werk/klantportaal', files: ['src/a.rs'] });

// 7. Committen met "direct pushen" stuurt beide door en meldt het resultaat.
$('push-after').click();
assert.equal($('commit-btn').textContent, 'Commit and push');
$('commit-btn').click();
await tick(); await tick();
assert.deepEqual(plain(last('commit').args), { path: '/werk/klantportaal', message: 'mijn wijziging', push: true });
assert.equal($('commit-msg').value, '');
assert.equal($('toast').hidden, false);
assert.equal($('toast-text').textContent, 'Created commit abc1234 and pushed it.');

// 8. Pullen bij uiteenlopende historie zegt dat er niets is gewijzigd.
$('pull-btn').click();
await tick(); await tick();
assert.match($('toast-text').textContent, /^Nothing changed: your branch is 2 ahead and 1 behind/);

// 9. Een fout blijft staan als waarschuwing en blokkeert het scherm niet.
failNext = { command: 'fetch', error: { code: 'git_failed', message: 'git fetch failed (exit code 128): no connection', arg: null } };
$('fetch-btn').click();
await tick(); await tick();
assert.equal($('toast').getAttribute('role'), 'alert');
assert.match($('toast-text').textContent, /no connection/);
assert.equal($('fetch-btn').disabled, false);
$('toast-close').click();
assert.equal($('toast').hidden, true);

// 10. Een andere branch selecteren biedt uitchecken aan.
assert.equal($('switch-btn').hidden, true);
[...document.querySelectorAll('.branch-main')].find((b) => b.textContent.includes('main')).click();
assert.equal($('switch-btn').hidden, false);
assert.equal($('switch-btn').textContent, 'Check out: main');
$('switch-btn').click();
await tick(); await tick();
assert.deepEqual(plain(last('switch_branch').args), { path: '/werk/klantportaal', name: 'main' });

// 11. Vastpinnen zet een branch bovenaan zijn eigen sectie, niet in een aparte groep.
assert.equal(document.querySelectorAll('.group').length, 3);
assert.equal(document.querySelector('.pinned-block'), null);
[...document.querySelectorAll('.group')][0].querySelectorAll('.branch .pin')[1].click();
assert.equal(document.querySelectorAll('.group').length, 3);
const blok = [...document.querySelectorAll('.group')][0].querySelector('.pinned-block');
assert.equal(blok.querySelector('.name').textContent, 'main');
assert.equal(blok.querySelector('.pin').getAttribute('aria-pressed'), 'true');

// 12. Een repository hoort altijd bij een account: bij het openen gekoppeld aan het account
// dat bij de remote past. Het accountmenu wisselt van account en kan de repository verhuizen.
assert.equal(links['/werk/klantportaal'], 'prive', 'bij het openen gekoppeld');
assert.equal(calls.some((c) => c.command === 'use_account'), false, 'koppelen gebeurt in open_repo');
assert.equal($('acc-label').textContent, 'prive · GitHub');
$('acc-btn').click();
assert.equal($('acc-menu').hidden, false);
assert.match($('acc-list').textContent, /werk · Azure DevOps.*no repository open.*prive · GitHub.*klantportaal/);
assert.equal($('acc-move').hidden, false);
assert.equal($('acc-move-title').textContent, 'Move klantportaal to another account');
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Escape' }));
assert.equal($('acc-menu').hidden, true);
$('acc-btn').click();
$('acc-move-list').querySelector('.item').click();
await tick(); await tick();
assert.deepEqual(plain(last('use_account').args), { path: '/werk/klantportaal', id: 'werk' });

// 13. Het actieve account staat in de bovenbalk.
assert.equal($('acc-label').textContent, 'werk · Azure DevOps');
assert.match($('toast-text').textContent, /klantportaal now belongs to account werk/);

// 14. Een schone werkmap en een conflict.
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

// 15. Thema en inklappen van de historie.
$('theme-btn').click();
assert.equal($('app').className, 'tak light');
$('hist-toggle').click();
assert.equal($('commit-wrap').hidden, true);
assert.equal($('hist-toggle').getAttribute('aria-expanded'), 'false');

// 16. Accounts beheren: opslaan stuurt het formulier door.
$('acc-btn').click();
$('acc-manage').click();
await tick();
assert.equal($('acc-dialog').hasAttribute('open'), true);
$('f-id').value = 'nieuw'; $('f-name').value = 'Naam'; $('f-email').value = 'n@example.invalid'; $('f-provider').value = 'github';
$('acc-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick();
assert.deepEqual(plain(last('save_account').args.account), { id: 'nieuw', provider: 'github', name: 'Naam', email: 'n@example.invalid', sshKey: null, username: null });

$('acc-dialog-close').click();

// 17. Taal: Engels is de standaard; Nederlands kiezen vertaalt vaste en getekende tekst.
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
// Een weigering van de Rust-kant komt in de gekozen taal.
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
// Een onbekende code valt terug op de Engelse tekst van de Rust-kant.
failNext = { command: 'push', error: { code: 'git_failed', message: 'git push failed (exit code 1): rejected', arg: null } };
$('push-btn').click();
await tick(); await tick();
assert.equal($('toast-text').textContent, 'git push failed (exit code 1): rejected');
$('settings-close').click();

// 18. Terminal: lazygit starten, uitvoer tonen, toetsen terugsturen en het einde melden.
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
$('lazygit-btn').click();
await tick(); await tick();
assert.equal($('page-terminal').hidden, false);
assert.equal($('page-history').hidden, true);
assert.equal($('nav-terminal').getAttribute('aria-current'), 'page');
assert.equal($('tab-lazygit').getAttribute('aria-pressed'), 'true');
assert.deepEqual(plain(last('term_open').args), { path: '/werk/klantportaal', program: 'lazygit', cols: 100, rows: 30 });
handlers['term-data']({ payload: { id: 7, data: Buffer.from('status: klaar').toString('base64') } });
assert.equal(terminals[0].written.join(''), 'status: klaar');
terminals[0].dataHandler('q');
await tick();
assert.deepEqual(plain(last('term_write').args), { id: 7, data: 'q' });
terminals[0].resizeHandler({ cols: 120, rows: 40 });
await tick();
assert.deepEqual(plain(last('term_resize').args), { id: 7, cols: 120, rows: 40 });
handlers['term-exit']({ payload: { id: 7 } });
await tick();
assert.match(terminals[0].written.join(''), /\[process ended\]/);

// Het tabblad shell start een eigen terminal; een gestopte lazygit start opnieuw.
$('tab-shell').click();
await tick(); await tick();
assert.equal(last('term_open').args.program, 'shell');
assert.equal($('term-shell').hidden, false);
assert.equal($('term-lazygit').hidden, true);
// Uitvoer die binnenkomt voordat het nummer bekend is, gaat niet verloren.
handlers['term-data']({ payload: { id: 9, data: Buffer.from('vroeg').toString('base64') } });
$('tab-lazygit').click();
await tick(); await tick();
assert.equal(terminals.at(-1).written.join(''), 'vroeg');

// lazygit niet geïnstalleerd: een duidelijke melding.
handlers['term-exit']({ payload: { id: 9 } });
await tick();
failNext = { command: 'term_open', error: { code: 'terminal_spawn', message: 'could not start lazygit: not found', arg: 'lazygit' } };
$('lazygit-btn').click();
await tick(); await tick();
assert.equal($('toast-text').textContent, 'Could not start lazygit. Is it installed and on your PATH?');

// De terminal is een eigen pagina: terug naar History verbergt hem en ververst de repository.
const snapshotsBefore = calls.filter((c) => c.command === 'snapshot').length;
$('nav-history').click();
await tick(); await tick();
assert.equal($('page-terminal').hidden, true);
assert.equal($('page-history').hidden, false);
assert.equal(calls.filter((c) => c.command === 'snapshot').length, snapshotsBefore + 1);

// 19. Voorbeeld: het eerste bestand is geselecteerd; een klik op een naam toont dat bestand.
current = snapshot();
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
assert.equal($('preview-path').textContent, 'src/a.rs');
assert.equal($('preview-stats').textContent, '+1 −1');
assert.equal(document.querySelectorAll('#preview .dl').length, 4);
assert.equal(document.querySelector('#preview .dl.added').textContent, '+    <b>nieuw</b>();');
assert.equal(document.querySelectorAll('#preview b').length, 0, 'inhoud van een bestand is tekst, geen HTML');
[...document.querySelectorAll('.file-main')].find((b) => b.textContent.includes('nieuw.txt')).click();
await tick();
assert.deepEqual(plain(last('diff_view').args), { path: '/werk/klantportaal', file: 'nieuw.txt', staged: false });
assert.equal($('preview-path').textContent, 'nieuw.txt');
assert.equal(document.querySelector('.file.selected .path').textContent, 'nieuw.txt');
assert.match(document.querySelector('#preview .dl.removed').textContent, /nieuw\.txt/);
// Selecteren staget niet.
assert.equal(calls.filter((c) => c.command === 'stage').length, 1);
// Een schone werkmap: geen bestand om te tonen.
current = snapshot({ changes: [] });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
assert.equal($('preview').textContent, 'Select a file to see its changes.');
current = snapshot();
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();

// 20. Regels: een eigen pagina met een formulier, controleren, uitvoeren en uitvoeren na ophalen.
assert.equal($('page-rules').hidden, true);
$('nav-rules').click();
assert.equal($('page-rules').hidden, false);
assert.equal($('page-history').hidden, true);
assert.equal($('nav-rules').getAttribute('aria-current'), 'page');
assert.match($('rule-list').textContent, /No rules yet/);
$('rule-new').click();
assert.equal($('rule-form').hidden, false);
$('r-name').value = 'Feature branches bijwerken';
$('r-action').value = 'merge-base';
$('r-pattern').value = 'feature/*';
$('r-base').value = 'main';
$('rule-form').dispatchEvent(new window.Event('input'));
assert.equal($('rule-preview').textContent, 'After every fetch: merge main into feature/*.');
assert.equal($('r-base-field').hidden, false);
$('rule-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick();
assert.deepEqual(plain(last('rule_save').args.rule), {
  id: 'feature-branches-bijwerken', name: 'Feature branches bijwerken', action: 'merge-base',
  pattern: 'feature/*', base: 'main', trigger: 'after-fetch', enabled: true,
});
assert.equal(document.querySelectorAll('.rule').length, 1);
assert.match($('rules-summary').textContent, /^1 rule · 0 stopped/);
assert.match(document.querySelector('.rule-status').textContent, /Not run yet/);

// Controleren is een droogloop.
ruleSteps = (apply) => [
  { branch: 'feature/schoon', code: apply ? 'merged' : 'would_merge', count: 2, files: [], changed: apply, blocked: false },
  { branch: 'feature/botst', code: 'conflict', count: 2, files: ['src/a.rs', 'src/b.rs'], changed: false, blocked: true },
];
const ruleButton = (label) => [...document.querySelectorAll('.rule .btn')].find((b) => b.textContent === label);
ruleButton('Check').click();
await tick(); await tick();
assert.deepEqual(plain(last('rule_run').args), { path: '/werk/klantportaal', id: 'feature-branches-bijwerken', apply: false });
assert.equal($('rule-result').hidden, false);
assert.match($('rule-result-kind').textContent, /^Check \(nothing was changed\) · last run /);
assert.equal($('rule-lazygit').hidden, false);
assert.match($('rule-steps').textContent, /feature\/schoonWould merge 2 commits from the base/);
assert.match($('rule-steps').textContent, /feature\/botstStopped: conflict in 2 filessrc\/a\.rssrc\/b\.rs/);
assert.match(document.querySelector('.rule-status').textContent, /Stopped for 1 branch/);
assert.equal($('nav-rules-badge').hidden, false);
assert.equal($('nav-rules-badge').textContent, '1 stopped');

// Uitvoeren past toe en ververst.
ruleButton('Run').click();
await tick(); await tick();
assert.equal(last('rule_run').args.apply, true);
assert.match($('rule-result-kind').textContent, /^Result · last run /);
assert.match($('rule-steps').textContent, /Merged 2 commits from the base/);

// Na ophalen draaien de regels die daarop wachten, en de melding zegt wat er gebeurd is.
$('nav-history').click();
const runsBefore = calls.filter((c) => c.command === 'rule_run').length;
$('fetch-btn').click();
await tick(); await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'rule_run').length, runsBefore + 1);
assert.equal($('toast-text').textContent, 'Fetched. Rules updated 1 branch and stopped for 1 branch. See Rules.');

// Pauzeren en verwijderen.
$('nav-rules').click();
ruleButton('Pause').click();
await tick(); await tick();
assert.equal(last('rule_save').args.rule.enabled, false);
assert.match(document.querySelector('.rule-status').textContent, /Paused/);
assert.equal($('nav-rules-badge').hidden, true);
document.querySelector('.rule .btn.icon').click();
await tick(); await tick();
assert.equal(last('rule_remove').args.id, 'feature-branches-bijwerken');
assert.equal(document.querySelectorAll('.rule').length, 0);

// Een ongeldige regel: de melding van de Rust-kant komt in het formulier.
$('rule-new').click();
$('r-name').value = '!!!';
failNext = { command: 'rule_save', error: { code: 'rule_id', message: 'invalid rule', arg: null } };
$('rule-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick();
assert.equal($('rule-form-note').textContent, 'Give the rule a name with at least one letter or digit.');

// 21. Automatisch ophalen: staat uit, en haalt na het ingestelde aantal minuten vanzelf op.
const fetches = () => calls.filter((c) => c.command === 'fetch').length;
const realNow = window.Date.now;
let before = fetches();
window.Date.now = () => realNow() + 60 * 60000;
window.dispatchEvent(new window.Event('tak:tick'));
await tick(); await tick();
assert.equal(fetches(), before, 'uit is uit');
window.Date.now = realNow;
assert.equal($('s-autofetch').value, '0');
$('s-autofetch').value = '5';
$('s-autofetch').dispatchEvent(new window.Event('change'));
window.dispatchEvent(new window.Event('tak:tick'));
await tick(); await tick();
assert.equal(fetches(), before, 'nog geen vijf minuten voorbij');
window.Date.now = () => realNow() + 6 * 60000;
window.dispatchEvent(new window.Event('tak:tick'));
await tick(); await tick();
assert.equal(fetches(), before + 1);
// Een mislukte poging op de achtergrond geeft geen foutmelding.
$('toast-close').click();
window.Date.now = () => realNow() + 20 * 60000;
failNext = { command: 'fetch', error: { code: 'git_failed', message: 'no network', arg: null } };
window.dispatchEvent(new window.Event('tak:tick'));
await tick(); await tick();
assert.equal($('toast').hidden, true);
assert.equal($('fetch-btn').disabled, false);
window.Date.now = realNow;

// 22. Branches staan gegroepeerd op de delen van hun naam; een groep is in en uit te klappen.
const tak = (name, remote = false, extra = {}) => ({ name, remote, upstream: null, tracking: 'none', ahead: 0, behind: 0, isHead: false, time: 1700000000, subject: 's', ...extra });
current = snapshot({
  branch: 'main',
  branches: [
    tak('main', false, { isHead: true }),
    tak('feature/hypotheken/rente'), tak('feature/hypotheken/looptijd'), tak('feature/betalen/ideal'),
    tak('bugfix/hypotheken/afronding'),
    tak('origin/main', true), tak('origin/feature/hypotheken/rente', true), tak('origin/feature/hypotheken/nieuw', true, { time: 1700000500 }),
    tak('origin/feature/betalen/ideal', true), tak('origin/bugfix/hypotheken/afronding', true),
  ],
});
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
const groupOf = (label) => [...document.querySelectorAll('.group')].find((g) => g.querySelector('.group-head').textContent.includes(label));
const folderHead = (root, name) => [...root.querySelectorAll('.folder-head')].find((b) => b.querySelector('.name').textContent === name);
const names = (root) => [...root.querySelectorAll('.branch .name')].map((n) => n.textContent);
const localGroup = () => groupOf('Branches · local');
assert.ok(folderHead(localGroup(), 'feature'), 'feature is een groep');
assert.ok(folderHead(localGroup(), 'hypotheken'), 'het team is een groep binnen feature');
// Een groep met één branch wordt geen groep: de branch staat er met zijn pad.
assert.ok(names(localGroup()).includes('bugfix/hypotheken/afronding'));
assert.ok(names(localGroup()).includes('betalen/ideal'));
assert.ok(names(localGroup()).includes('rente'));
// Remote groepen zijn standaard dicht.
assert.equal(folderHead(groupOf('Branches · remote'), 'feature').getAttribute('aria-expanded'), 'false');
assert.deepEqual(names(groupOf('Branches · remote')), ['bugfix/hypotheken/afronding', 'main']);
folderHead(localGroup(), 'feature').click();
assert.equal(folderHead(localGroup(), 'feature').getAttribute('aria-expanded'), 'false');
assert.equal(names(localGroup()).includes('rente'), false);
folderHead(localGroup(), 'feature').click();

// 23. Een vastgepinde groep staat bovenaan zijn eigen sectie en niet meer op zijn oude plek.
assert.equal(groupOf('Pinned'), undefined);
folderHead(localGroup(), 'hypotheken').parentElement.querySelector('.pin').click();
const lokaalBlok = localGroup().querySelector('.pinned-block');
assert.ok(folderHead(lokaalBlok, 'feature/hypotheken'));
assert.deepEqual(names(lokaalBlok), ['looptijd', 'rente', 'main'], 'eerst de vastgepinde groep, dan de vastgepinde branch uit stap 11');
assert.equal(folderHead(localGroup(), 'hypotheken'), undefined, 'niet meer onder feature');
assert.equal(groupOf('Branches · remote').querySelector('.pinned-block'), null, 'de remote sectie blijft zoals hij was');
// In de remote sectie vastpinnen houdt de groep bovenaan de remote sectie, en open.
const remoteGroup = () => groupOf('Branches · remote');
folderHead(remoteGroup(), 'feature').click();
folderHead(remoteGroup(), 'hypotheken').parentElement.querySelector('.pin').click();
const remoteBlok = remoteGroup().querySelector('.pinned-block');
assert.ok(folderHead(remoteBlok, 'feature/hypotheken'));
assert.equal(folderHead(remoteBlok, 'feature/hypotheken').getAttribute('aria-expanded'), 'true');
assert.deepEqual(names(remoteBlok), ['nieuw', 'rente']);
assert.equal(remoteGroup().querySelector('.folder-kids .pinned-block'), null);
// Losmaken zet de groep terug op zijn plek.
folderHead(remoteBlok, 'feature/hypotheken').parentElement.querySelector('.pin').click();
assert.equal(remoteGroup().querySelector('.pinned-block'), null);
assert.ok(folderHead(remoteGroup(), 'hypotheken'));

// 24. Zoeken naar een remote branch en die uitchecken.
$('find-open').click();
assert.equal($('find-dialog').hasAttribute('open'), true);
assert.match($('find-count').textContent, /^5 of 5 remote/);
$('find-input').value = 'hypo nie';
$('find-input').dispatchEvent(new window.Event('input'));
assert.match($('find-count').textContent, /^1 of 5 remote/);
assert.match($('find-list').textContent, /origin\/feature\/hypotheken\/nieuw.*new local branch/);
$('find-input').value = 'hypotheken';
$('find-input').dispatchEvent(new window.Event('input'));
// De nieuwste staat bovenaan; pijl omlaag kiest de volgende.
assert.match($('find-list').querySelector('.current').textContent, /nieuw/);
$('find-input').dispatchEvent(new window.KeyboardEvent('keydown', { key: 'ArrowDown' }));
const gekozen = $('find-list').querySelector('.current .name').textContent;
assert.notEqual(gekozen, 'origin/feature/hypotheken/nieuw');
$('find-input').dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Enter' }));
await tick(); await tick();
assert.equal($('find-dialog').hasAttribute('open'), false);
assert.deepEqual(plain(last('switch_branch').args), { path: '/werk/klantportaal', name: gekozen });
// Ctrl+K opent het zoeken opnieuw; zonder treffer staat er een uitleg.
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'k', ctrlKey: true }));
assert.equal($('find-dialog').hasAttribute('open'), true);
$('find-input').value = 'bestaat-niet';
$('find-input').dispatchEvent(new window.Event('input'));
assert.equal($('find-list').textContent, 'No remote branch matches.');
$('find-close').click();

// 25. De breedte van de branchlijst is aan te passen en blijft bewaard.
const greep = $('side-resize');
greep.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'ArrowRight' }));
assert.equal($('work').style.getPropertyValue('--side-w'), '352px', 'standaard 336, 20% breder dan 280');
assert.equal(greep.getAttribute('aria-valuenow'), '352');
greep.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Home' }));
assert.equal($('work').style.getPropertyValue('--side-w'), '200px');
greep.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'End' }));
assert.equal($('work').style.getPropertyValue('--side-w'), '640px');
greep.dispatchEvent(new window.MouseEvent('dblclick'));
assert.equal($('work').style.getPropertyValue('--side-w'), '336px');

// 26. Lijnen in de graph lopen tot voorbij de rand van de rij, zodat rijen op elkaar aansluiten.
const tweede = document.querySelectorAll('.commit .graph svg')[1];
assert.ok([...tweede.querySelectorAll('path')].some((pad) => /^M\d+ -2000V2000$/.test(pad.getAttribute('d'))));

// 27. Het pijltje van de historie wijst omlaag als die open is en omhoog als die dicht is.
const pijl = () => $('hist-toggle').querySelector('path').getAttribute('d');
if ($('hist-toggle').getAttribute('aria-expanded') === 'false') $('hist-toggle').click();
assert.equal(pijl(), 'M6 9l6 6 6-6');
$('hist-toggle').click();
assert.equal(pijl(), 'M6 15l6-6 6 6');
$('hist-toggle').click();

// 28. Sneltoetsen voor ophalen en pullen.
const toets = (key, extra = {}, doel = document) => doel.dispatchEvent(new window.KeyboardEvent('keydown', { key, bubbles: true, ...extra }));
let voor = calls.filter((c) => c.command === 'fetch').length;
toets('F', { ctrlKey: true, shiftKey: true });
await tick(); await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'fetch').length, voor + 1);
voor = calls.filter((c) => c.command === 'pull').length;
toets('P', { ctrlKey: true, shiftKey: true });
await tick(); await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'pull').length, voor + 1);
assert.match($('fetch-btn').title, /Ctrl\+Shift\+F/);
assert.match($('pull-btn').title, /Ctrl\+Shift\+P/);
// Op de Terminal-pagina gaan de toetsen naar de terminal.
$('nav-terminal').click();
await tick();
voor = calls.filter((c) => c.command === 'fetch').length;
toets('F', { ctrlKey: true, shiftKey: true });
await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'fetch').length, voor);
$('nav-history').click();
await tick();

// 29. '?' toont de sneltoetsen per systeem; in een tekstveld is '?' gewoon een teken.
toets('?', {}, $('commit-msg'));
assert.equal($('keys-dialog').hasAttribute('open'), false);
toets('?');
assert.equal($('keys-dialog').hasAttribute('open'), true);
// Alleen de toetsen van dit systeem (jsdom geeft zich uit als Linux).
assert.equal($('keys-table').querySelectorAll('thead').length, 0);
const ophaalRij = [...$('keys-table').querySelectorAll('tbody tr')].find((tr) => tr.textContent.startsWith('Fetch all remotes'));
assert.deepEqual([...ophaalRij.querySelectorAll('td')].map((td) => td.textContent), ['Ctrl+Shift+F']);
assert.equal($('keys-table').textContent.includes('⌘'), false);
const pijlRij = [...$('keys-table').querySelectorAll('tbody tr')].find((tr) => tr.textContent.startsWith('Choose a branch'));
assert.equal(pijlRij.querySelector('td').textContent, '↑ / ↓');
$('keys-close').click();
$('keys-btn').click();
assert.equal($('keys-dialog').hasAttribute('open'), true);
$('keys-close').click();

// 30. De repository staat in het midden van de bovenbalk, met ophalen als pictogram ernaast.
assert.ok(document.querySelector('.bar-mid #repo-btn'));
assert.ok(document.querySelector('.bar-mid #fetch-btn'));
assert.equal($('fetch-btn').textContent.trim(), '');
assert.equal($('fetch-btn').title, 'Fetch all (Ctrl+Shift+F)');
current = snapshot({ hasRemote: false });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
assert.equal($('fetch-btn').title, 'This repository has no remote');

// 31. Pipelines: zonder GitHub-remote, zonder account en zonder token zegt de pagina wat er nodig is.
current = snapshot({ branch: 'feature/x', hasRemote: true });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
$('nav-pipelines').click();
await tick(); await tick();
assert.equal($('page-pipelines').hidden, false);
assert.equal($('pl-setup').hidden, false);
assert.match($('pl-setup').textContent, /repositories on GitHub/);
plInfo = { repo: 'o/klantportaal', accountId: null, hasToken: false };
$('nav-history').click(); $('nav-pipelines').click();
await tick(); await tick();
assert.match($('pl-setup').textContent, /Link an account/);
plInfo = { repo: 'o/klantportaal', accountId: 'werk', hasToken: false };
$('nav-history').click(); $('nav-pipelines').click();
await tick(); await tick();
assert.match($('pl-setup').textContent, /Connect o\/klantportaal/);
assert.match($('pl-setup').textContent, /Actions: read and write/);
assert.equal($('pl-token').type, 'password');
assert.equal(calls.filter((c) => c.command === 'pipelines_runs').length, 0, 'zonder token geen verzoek naar GitHub');

// 32. Een token opslaan: het gaat één keer naar de Rust-kant en het veld is daarna leeg.
const runAt = (min) => new Date(Date.now() - min * 60000).toISOString();
plRuns = [
  { id: 12, workflow: 'CI', workflowId: 1, title: 'status tonen', number: 412, event: 'push', status: 'in_progress', conclusion: null, branch: 'feature/x', sha: 'a41c9e2', actor: 'maarten', createdAt: runAt(3), startedAt: runAt(3), updatedAt: runAt(1), url: 'https://github.com/o/klantportaal/actions/runs/12' },
  { id: 11, workflow: 'CI', workflowId: 1, title: 'routes <b>voor</b> aanvraag', number: 411, event: 'push', status: 'completed', conclusion: 'failure', branch: 'feature/x', sha: '7be03d1', actor: 'maarten', createdAt: runAt(60), startedAt: runAt(60), updatedAt: runAt(57), url: 'https://github.com/o/klantportaal/actions/runs/11' },
  { id: 10, workflow: 'Deploy', workflowId: 2, title: 'Deploy naar test', number: 87, event: 'workflow_dispatch', status: 'completed', conclusion: 'failure', branch: 'feature/x', sha: 'c90d4fe', actor: 'maarten', createdAt: runAt(90), startedAt: runAt(90), updatedAt: runAt(80), url: 'https://github.com/o/klantportaal/actions/runs/10' },
  { id: 9, workflow: 'CI', workflowId: 1, title: 'merge', number: 410, event: 'push', status: 'completed', conclusion: 'success', branch: 'main', sha: 'aaaaaaa', actor: 'x', createdAt: runAt(200), startedAt: runAt(200), updatedAt: runAt(195), url: 'https://github.com/o/klantportaal/actions/runs/9' },
];
plJobs = [
  { id: 101, name: 'Opmaak en lint', status: 'completed', conclusion: 'success', startedAt: runAt(60), completedAt: runAt(59), url: '', steps: [] },
  { id: 102, name: 'Test (linux)', status: 'completed', conclusion: 'failure', startedAt: runAt(60), completedAt: runAt(57), url: '', steps: [] },
];
$('pl-token').value = '  github_pat_abc  ';
$('pl-token-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick(); await tick(); await tick();
assert.deepEqual(plain(last('pipelines_token_save').args), { account: 'werk', token: '  github_pat_abc  ' });
assert.match($('toast-text').textContent, /Token saved for werk\. GitHub knows it as maarten/);
assert.equal($('pl-setup').hidden, true);
assert.equal($('pl-runs').hidden, false);

// 33. De runs van deze branch: de mislukte is gekozen, met de mislukte job en zijn log.
assert.deepEqual(plain(last('pipelines_runs').args), { path: '/werk/klantportaal', branch: 'feature/x' });
const plRows = [...$('pl-list').querySelectorAll('.pl-run')];
assert.equal(plRows.length, 3);
assert.match(plRows[0].textContent, /status tonen.*CI · #412 · push · maarten.*Running · 3:/);
assert.equal(plRows[0].querySelector('.pl-dot').className, 'pl-dot running');
assert.equal($('pl-list').querySelectorAll('b').length, 0, 'titels zijn tekst, geen HTML');
assert.equal(plRows[1].getAttribute('aria-pressed'), 'true');
assert.match($('pl-run').textContent, /Failed.*routes <b>voor<\/b> aanvraag/);
assert.equal(last('pipelines_jobs').args.run, 11);
assert.equal(last('pipelines_log').args.job, 102);
assert.equal($('pl-run').querySelector('.pl-job.selected').textContent.includes('Test (linux)'), true);
const logLines = [...$('pl-run').querySelectorAll('.pl-log .ll')];
assert.deepEqual(logLines.map((l) => l.className), ['ll group', 'll normal', 'll error']);
assert.equal($('pl-run').querySelectorAll('.pl-log b').length, 0);
// Alleen Deploy is als laatste mislukt; de laatste CI-run loopt nog.
assert.equal($('nav-pipelines-badge').hidden, false);
assert.equal($('nav-pipelines-badge').textContent, '1');
assert.equal($('nav-pipelines-badge').getAttribute('aria-label'), '1 failed run');

// 34. Opnieuw draaien, annuleren en openen op GitHub.
const plButton = (text) => [...$('pl-run').querySelectorAll('button')].find((b) => b.textContent === text);
assert.ok(plButton('Re-run failed jobs'));
assert.equal(plButton('Cancel run'), undefined, 'een afgeronde run kun je niet annuleren');
plButton('Re-run failed jobs').click();
await tick(); await tick();
assert.deepEqual(plain(last('pipelines_rerun').args), { path: '/werk/klantportaal', run: 11, failedOnly: true });
plButton('Open on GitHub').click();
await tick();
assert.equal(last('open_github').args.url, 'https://github.com/o/klantportaal/actions/runs/11');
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
assert.deepEqual(plain(last('pipelines_cancel').args), { path: '/werk/klantportaal', run: 12 });

// 35. Rustig verversen: 30 seconden als er iets loopt, 2 minuten als alles klaar is, niets zonder focus.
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
assert.equal(runsCalls(), plBefore, 'zonder focus geen verzoek');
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
assert.equal(runsCalls(), plBefore, 'op een andere pagina geen verzoek');

// 36. Alle branches, en een workflow starten met invoervelden.
$('nav-pipelines').click();
await tick(); await tick();
$('pl-scope-all').click();
await tick(); await tick();
assert.equal(last('pipelines_runs').args.branch, null);
assert.equal($('pl-list').querySelectorAll('.pl-run').length, 4);
plInputs = [
  { name: 'omgeving', description: 'Waarheen', required: true, default: null, kind: 'choice', options: ['test', 'acceptatie'] },
  { name: 'versie', description: '', required: true, default: null, kind: 'string', options: [] },
  { name: 'snel', description: '', required: false, default: 'false', kind: 'boolean', options: [] },
];
current = snapshot({ branch: 'feature/x', branches: [...snapshot().branches, { name: 'origin/feature/x', remote: true, upstream: null, tracking: 'none', ahead: 0, behind: 0, isHead: false, time: 1, subject: 's' }] });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
$('pl-start').click();
await tick(); await tick(); await tick();
assert.equal($('pl-form').hidden, false);
assert.equal($('pl-branch').value, 'feature/x');
assert.deepEqual(plain(last('pipelines_inputs').args), { path: '/werk/klantportaal', workflow: '.github/workflows/deploy.yml', branch: 'feature/x' });
assert.equal($('pl-start-submit').disabled, true);
assert.match($('pl-start-hint').textContent, /Fill in: versie/);
$('pl-in-versie').value = '1.2.3';
$('pl-in-versie').dispatchEvent(new window.Event('input'));
assert.equal($('pl-start-submit').disabled, false);
// Verversen terwijl het formulier open is, laat de invoer staan.
window.dispatchEvent(new window.Event('tak:pl-tick'));
await tick(); await tick();
assert.equal($('pl-in-versie').value, '1.2.3');
$('pl-in-snel').checked = true;
$('pl-in-snel').dispatchEvent(new window.Event('change'));
$('pl-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick();
assert.deepEqual(plain(last('pipelines_dispatch').args), { path: '/werk/klantportaal', workflow: 5, branch: 'feature/x', inputs: { omgeving: 'test', versie: '1.2.3', snel: 'true' } });
assert.equal($('pl-form').hidden, true);
// Een workflow zonder workflow_dispatch kan niet starten.
$('pl-start').click();
await tick(); await tick(); await tick();
$('pl-wf').value = '6';
$('pl-wf').dispatchEvent(new window.Event('change'));
await tick(); await tick();
assert.match($('pl-form').textContent, /cannot be started by hand/);
assert.equal($('pl-start-submit').disabled, true);
$('pl-start').click();

// 37. Fouten van GitHub staan op de pagina, met een uitweg; het token verwijderen vraagt een tweede klik.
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
assert.deepEqual(plain(last('pipelines_token_remove').args), { account: 'werk' });
assert.equal($('pl-setup').hidden, false);
assert.equal($('nav-pipelines-badge').hidden, true);
$('nav-history').click();

// 38. Klonen: het venster kiest het GitHub-account, vraagt eerst een token en toont dan de repositories.
const openCalls = calls.filter((c) => c.command === 'pick_folder').length;
$('repo-btn').click();
$('clone-open').click();
await tick(); await tick(); await tick();
assert.equal($('clone-dialog').hasAttribute('open'), true);
assert.equal($('c-account').value, 'prive', 'het GitHub-account, niet het Azure-account');
assert.match($('clone-body').textContent, /needs a GitHub token/);
assert.equal($('clone-go').disabled, true);
$('c-token').value = 'github_pat_x';
$('c-token-form').dispatchEvent(new window.Event('submit', { cancelable: true }));
await tick(); await tick(); await tick(); await tick();
assert.deepEqual(plain(last('pipelines_token_save').args), { account: 'prive', token: 'github_pat_x' });
assert.deepEqual(plain(last('account_repos').args), { account: 'prive' });
assert.match($('clone-body').textContent, /3 of 3 repositories/);
assert.equal($('clone-body').querySelectorAll('b').length, 0, 'omschrijvingen zijn tekst');
// Zoeken op naam of omschrijving.
$('c-search').value = 'recepten';
$('c-search').dispatchEvent(new window.Event('input'));
assert.match($('clone-body').textContent, /1 of 3 repositories/);
const repoItem = $('clone-body').querySelector('.item');
assert.match(repoItem.textContent, /maarten\/recept-api.*private/);
repoItem.click();
assert.equal($('c-name').value, 'recept-api');
assert.equal($('clone-go').disabled, true, 'nog geen map gekozen');
$('c-folder').click();
await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'pick_folder').length, openCalls + 1);
assert.equal($('c-parent').textContent, '/werk/projecten');
assert.equal($('c-target').textContent, 'Clones into /werk/projecten/recept-api');
assert.equal($('c-how').textContent, 'Over HTTPS with the credential manager of Git.');
assert.equal($('clone-go').disabled, false);
// Een andere mapnaam blijft staan als je een andere repository kiest.
$('c-name').value = 'recepten-api';
$('c-name').dispatchEvent(new window.Event('input'));
$('clone-go').click();
await tick(); await tick(); await tick(); await tick();
assert.deepEqual(plain(last('clone_repo').args), { account: 'prive', fullName: 'maarten/recept-api', parent: '/werk/projecten', name: 'recepten-api' });
assert.equal($('clone-dialog').hasAttribute('open'), false);
assert.ok(calls.some((c) => c.command === 'open_repo' && c.args.path === '/werk/projecten/recepten-api'));
assert.match($('toast-text').textContent, /maarten\/recept-api is cloned and linked to prive/);
// Een fout bij klonen laat het venster open met de melding.
$('repo-btn').click();
$('clone-open').click();
await tick(); await tick(); await tick();
$('clone-body').querySelector('.item').click();
failNext = { command: 'clone_repo', error: { code: 'clone_target', message: 'x', arg: '/werk/projecten/recept-api' } };
$('clone-go').click();
await tick(); await tick();
assert.equal($('clone-dialog').hasAttribute('open'), true);
assert.match($('toast-text').textContent, /Something already exists at \/werk\/projecten\/recept-api/);
// Een Azure-account: uitleg in plaats van een lijst.
$('c-account').value = 'werk';
$('c-account').dispatchEvent(new window.Event('change'));
await tick(); await tick();
assert.match($('clone-body').textContent, /works for GitHub accounts/);
assert.equal($('clone-go').disabled, true);
$('clone-close').click();

// Terug naar klantportaal (via het account werk) voor de rest van de test.
$('acc-btn').click();
[...$('acc-list').querySelectorAll('.item')].find((b) => b.textContent.includes('werk')).click();
await tick(); await tick(); await tick();
assert.equal($('repo-name').textContent, 'klantportaal');
$('nav-history').click();
await tick();

// 39. Zoeken in de historie: pas vanaf twee tekens, met veld en branches, en wissen.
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
assert.equal(calls.filter((c) => c.command === 'history_search').length, searches, 'één teken zoekt nog niet');
$('hist-field').value = 'author';
$('hist-field').dispatchEvent(new window.Event('change'));
$('hist-q').value = 'sanne';
$('hist-q').dispatchEvent(new window.Event('input'));
await wait(350); await tick();
assert.deepEqual(plain(last('history_search').args), { path: '/werk/klantportaal', query: 'sanne', field: 'author', allBranches: true });
assert.equal($('commit-list').querySelectorAll('.commit').length, 2);
assert.match($('commit-list').textContent, /gevonden: sanne in author/);
assert.equal($('hist-found').textContent, '2 commits found');
assert.equal($('hist-clear').hidden, false);
$('hist-scope').value = 'head';
$('hist-scope').dispatchEvent(new window.Event('change'));
await tick(); await tick();
assert.equal(last('history_search').args.allBranches, false);
$('hist-q').value = 'niets';
$('hist-q').dispatchEvent(new window.Event('keydown', { key: 'Enter' }));
$('hist-q').dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Enter' }));
$('hist-q').dispatchEvent(new window.Event('input'));
await wait(350); await tick();
assert.equal($('commit-list').textContent, 'No commit matches this search.');
assert.equal($('hist-found').textContent, 'Nothing found.');
$('hist-clear').click();
assert.equal($('hist-q').value, '');
assert.equal($('commit-list').querySelectorAll('.commit').length, 3, 'terug naar de geladen historie');
// Ctrl+F zet de focus in het zoekveld.
$('nav-rules').click();
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'f', ctrlKey: true, bubbles: true }));
assert.equal($('page-history').hidden, false);
assert.equal(document.activeElement, $('hist-q'));

// 40. Een commit openen: bericht, auteur, ouders, bestanden en de diff van het eerste bestand.
$('commit-list').querySelector('.commit').click();
await tick(); await tick(); await tick();
assert.equal($('page-commit').hidden, false);
assert.ok($('nav-history').className.includes('on'), 'de historie blijft in het menu gekozen');
assert.equal(last('commit_details').args.id, 'a'.repeat(40));
const cm = $('cm-body');
assert.equal(cm.querySelector('.cm-subject').textContent, '<b>status</b> tonen');
assert.equal(cm.querySelectorAll('b').length, 0, 'tekst uit de repository is geen HTML');
assert.match(cm.textContent, /Langere uitleg\.\nTweede regel\./);
assert.match(cm.textContent, /Maarten <m@example\.invalid>/);
assert.match(cm.textContent, /4 files · \+3 −5/);
assert.deepEqual(plain(last('commit_diff').args), { path: '/werk/klantportaal', id: 'a'.repeat(40), file: 'src/a.rs', oldPath: null });
assert.match(cm.querySelector('.preview').textContent, /nieuw in src\/a\.rs <i>x<\/i>/);
assert.equal(cm.querySelectorAll('.preview i').length, 0);
// Een hernoemd bestand stuurt het oude pad mee; een binair bestand heeft geen voorbeeld.
const cmFile = (path) => [...cm.querySelectorAll('.cm-file-main')].find((b) => b.textContent.includes(path));
cmFile('src/lib/b.rs').click();
await tick(); await tick();
assert.deepEqual(plain(last('commit_diff').args), { path: '/werk/klantportaal', id: 'a'.repeat(40), file: 'src/lib/b.rs', oldPath: 'src/b.rs' });
assert.match($('cm-body').textContent, /from src\/b\.rs/);
cmFile('logo.png').click();
await tick(); await tick();
assert.match($('cm-body').querySelector('.preview').textContent, /Binary file/);
// Een verwijderd bestand heeft geen historie-knop.
const deletedRow = [...$('cm-body').querySelectorAll('.cm-file')].find((li) => li.textContent.includes('oud.rs'));
assert.equal(deletedRow.querySelectorAll('button').length, 1);
// Hash kopiëren.
let copied = null;
Object.defineProperty(window.navigator, 'clipboard', { value: { writeText: async (text) => { copied = text; } }, configurable: true });
[...$('cm-body').querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Copy commit id').click();
await tick();
assert.equal(copied, 'a'.repeat(40));
// Naar de oudere commit in de lijst, en naar een ouder.
assert.equal($('cm-newer').disabled, true);
$('cm-older').click();
await tick(); await tick(); await tick();
assert.equal(last('commit_details').args.id, 'b'.repeat(40));
assert.match($('cm-body').textContent, /Parents/);
[...$('cm-body').querySelectorAll('.cm-meta .link')][0].click();
await tick(); await tick(); await tick();
assert.equal(last('commit_details').args.id, 'c'.repeat(40));

// 41. Historie en blame van een bestand, en terug.
$('commit-list').querySelector('.commit').click();
await tick(); await tick(); await tick();
const histBtn = [...$('cm-body').querySelectorAll('.cm-file button')].find((b) => b.getAttribute('aria-label') === 'History and blame of src/lib/b.rs');
histBtn.click();
await tick(); await tick(); await tick();
assert.equal($('page-file').hidden, false);
assert.equal($('fl-path').textContent, 'src/lib/b.rs');
assert.equal($('fl-back-text').textContent, 'Commit details');
assert.deepEqual(plain(last('file_history').args), { path: '/werk/klantportaal', file: 'src/lib/b.rs' });
const flRows = [...$('fl-body').querySelectorAll('.fl-commit')];
assert.equal(flRows.length, 2);
assert.match(flRows[1].textContent, /eerste opzet.*Daan.*\+4.*as src\/b\.rs/);
assert.deepEqual(plain(last('commit_diff').args), { path: '/werk/klantportaal', id: 'a'.repeat(40), file: 'src/lib/b.rs', oldPath: 'src/b.rs' });
flRows[1].click();
await tick(); await tick();
assert.deepEqual(plain(last('commit_diff').args), { path: '/werk/klantportaal', id: 'c'.repeat(40), file: 'src/b.rs', oldPath: null });
$('fl-tab-blame').click();
await tick(); await tick(); await tick();
assert.equal($('fl-tab-blame').getAttribute('aria-selected'), 'true');
const blLines = [...$('fl-body').querySelectorAll('.bl-line')];
assert.equal(blLines.length, 4);
// De commit staat alleen bij de eerste regel van een blok; nieuwere commits krijgen een sterkere streep.
assert.match(blLines[0].querySelector('.bl-who').textContent, /ccccccc Daan/);
assert.equal(blLines[1].querySelector('.bl-who').textContent, '');
assert.ok(Number(blLines[2].querySelector('.bl-age').style.opacity) > Number(blLines[0].querySelector('.bl-age').style.opacity));
assert.equal(blLines[3].querySelector('.bl-who').textContent, 'Not committed yet');
assert.equal(blLines[3].querySelector('button'), null, 'niet gecommitte regels zijn niet klikbaar');
assert.equal($('fl-body').querySelectorAll('.bl-text b').length, 0);
blLines[2].querySelector('button.bl-who').click();
await tick(); await tick(); await tick();
assert.equal($('page-commit').hidden, false);
assert.equal(last('commit_details').args.id, 'a'.repeat(40));
$('cm-back').click();
assert.equal($('page-history').hidden, false);

// ---------- Fase 2 tot 6 ----------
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

// 42. Een nieuwe branch vanaf een andere branch, via het ⋯-menu.
let bm = await menuFor('main');
assert.ok(bm, 'het menu staat open');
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
// Een map die al in gebruik is, vult Tab aan; spaties worden meteen streepjes.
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
assert.equal(folderTabFree.defaultPrevented, false, 'zonder voorstel gaat Tab gewoon verder');
$('dlg-name').value = 'feature/mijn nieuwe branch';
$('dlg-name').dispatchEvent(new window.Event('input'));
assert.equal($('dlg-name').value, 'feature/mijn-nieuwe-branch');
$('dlg-name').value = 'feature/team/nieuw';
$('dlg-name').dispatchEvent(new window.Event('input'));
assert.equal(dlgBtn('Create branch').disabled, false);
dlgBtn('Create branch').click();
await tick(); await tick();
assert.deepEqual(plain(last('branch_create').args), { path: '/werk/klantportaal', name: 'feature/team/nieuw', start: 'main', checkout: true, publish: false });
assert.equal($('act-dialog').hasAttribute('open'), false);
assert.equal($('toast-text').textContent, 'Branch feature/team/nieuw created.');

// 43. Verwijderen toont wat alleen op die branch staat, en is ongedaan te maken.
bm = await menuFor('main');
menuItem(bm, 'Delete…').click();
await tick(); await tick();
assert.match($('act-body').textContent, /1 commit exists only on this branch.*alleen hier/);
$('act-body').querySelector('input[type=checkbox]').click();
dlgBtn('Delete anyway').click();
await tick(); await tick();
assert.deepEqual(plain(last('branch_delete').args), { path: '/werk/klantportaal', name: 'main', onRemote: true });
assert.equal($('toast-action').hidden, false);
assert.equal($('toast-action').textContent, 'Undo');
$('toast-action').click();
await tick(); await tick();
assert.deepEqual(plain(last('branch_create').args), { path: '/werk/klantportaal', name: 'main', start: '9'.repeat(40), checkout: false, publish: false });
assert.equal($('toast-action').hidden, true, 'een gewone melding heeft geen knop');

// 44. Remotes beheren vanuit het repositorymenu.
$('repo-btn').click();
$('remotes-open').click();
await tick(); await tick();
assert.equal($('act-title').textContent, 'Remotes');
assert.match($('act-body').textContent, /origin.*example\.invalid/);
$('dlg-name').value = 'upstream';
$('dlg-name').dispatchEvent(new window.Event('input'));
$('dlg-url').value = 'https://example.invalid/bron.git';
$('dlg-url').dispatchEvent(new window.Event('input'));
dlgBtn('Add').click();
await tick(); await tick(); await tick();
assert.deepEqual(plain(last('remote_add').args), { path: '/werk/klantportaal', name: 'upstream', url: 'https://example.invalid/bron.git' });
assert.equal(last('fetch').args.path, '/werk/klantportaal');
assert.match($('act-body').textContent, /upstream/);
$('act-close').click();
assert.equal($('act-dialog').hasAttribute('open'), false);

// 45. Opzijzetten, en het terughalen met een conflict.
$('stash-btn').click();
await tick();
assert.equal($('act-title').textContent, 'Put changes aside');
$('dlg-message').value = 'half werk';
$('dlg-message').dispatchEvent(new window.Event('input'));
dlgBtn('Put aside').click();
await tick(); await tick();
assert.deepEqual(plain(last('stash_push').args), { path: '/werk/klantportaal', message: 'half werk', includeUntracked: true, keepIndex: false, stagedOnly: false });
// Alleen wat gestaged is opzijzetten.
current = snapshot({ changes: [
  { path: 'src/a.rs', originalPath: null, staged: 'modified', unstaged: null, conflicted: false },
  { path: 'src/b.rs', originalPath: null, staged: null, unstaged: 'modified', conflicted: false },
] });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
$('stash-btn').click();
await tick();
const stashRadios = [...document.querySelectorAll('#act-dialog input[type=radio][name=stash-what]')];
assert.equal(stashRadios.length, 2, 'keuze alles of alleen gestaged');
assert.equal(stashRadios[0].checked, true);
stashRadios[1].click();
await tick();
assert.ok(!/Include new files/.test($('act-dialog').textContent), 'vinkjes verdwijnen bij alleen gestaged');
assert.match($('act-dialog').textContent, /1 file staged; everything else stays/);
dlgBtn('Put aside').click();
await tick(); await tick();
assert.equal(plain(last('stash_push').args).stagedOnly, true);
current = snapshot({ stashes: [{ index: 0, id: '5'.repeat(40), time: 1700000000, message: 'On feature/x: half werk' }], operation: null });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
const stashRow = document.querySelector('.stash');
assert.match(stashRow.textContent, /half werk/);
stashRow.querySelector('.stash-main').click();
await tick(); await tick();
assert.equal($('page-commit').hidden, false);
assert.equal($('cm-newer').hidden, true);
assert.ok([...$('cm-body').querySelectorAll('button')].some((b) => b.textContent === 'Bring back'));
assert.ok(![...$('cm-body').querySelectorAll('button')].some((b) => b.textContent === 'Cherry-pick'));
$('cm-back').click();

// 46. Weggooien per bestand bewaart eerst een kopie.
[...document.querySelectorAll('.file')].find((f) => f.textContent.includes('src/b.rs')).querySelector('.file-discard').click();
await tick();
assert.equal($('act-title').textContent, 'Discard changes');
assert.match($('act-body').textContent, /Safety net/);
dlgBtn('Discard').click();
await tick(); await tick();
assert.deepEqual(plain(last('discard').args), { path: '/werk/klantportaal', files: ['src/b.rs'] });
assert.equal($('toast-text').textContent, 'Discarded. A copy is under Stashes.');

// 47. Stagen per regel en per blok.
[...document.querySelectorAll('.file-main')].find((b) => b.textContent.includes('src/b.rs')).click();
await tick(); await tick();
assert.deepEqual(plain(last('diff_view').args), { path: '/werk/klantportaal', file: 'src/b.rs', staged: false });
assert.equal($('pv-view').hidden, false);
assert.equal($('pv-staged').disabled, true);
assert.equal(document.querySelectorAll('#preview .pick input').length, 2);
document.querySelectorAll('#preview .pick input')[1].click();
assert.match($('pv-actions').textContent, /1 line chosen/);
[...$('pv-actions').querySelectorAll('button')].find((b) => b.textContent === 'Stage lines').click();
await tick(); await tick();
assert.deepEqual(plain(last('stage_lines').args), { path: '/werk/klantportaal', file: 'src/b.rs', lines: [3] });
[...document.querySelectorAll('#preview .hunk-bar button')].find((b) => b.textContent === 'Stage block').click();
await tick(); await tick();
assert.deepEqual(plain(last('stage_lines').args), { path: '/werk/klantportaal', file: 'src/b.rs', lines: [2, 3] });

// 48. De laatste commit aanpassen, met een waarschuwing omdat hij al gepusht is.
$('commit-msg').value = '';
$('commit-msg').dispatchEvent(new window.Event('input'));
$('push-after').checked = false;
$('push-after').dispatchEvent(new window.Event('change'));
$('amend').click();
await tick(); await tick();
assert.equal($('commit-msg').value, 'vorig bericht');
assert.equal($('amend-note').hidden, false);
assert.equal($('commit-btn').textContent, 'Amend last commit');
$('commit-btn').click();
await tick(); await tick();
assert.deepEqual(plain(last('amend').args), { path: '/werk/klantportaal', message: 'vorig bericht' });
assert.equal($('amend').checked, false);
assert.equal($('toast-text').textContent, 'The last commit is now fff0000.');

// 49. Pushen na een amend vraagt om een force push met lease.
pushState = { ahead: 1, behind: 1, needsForce: true, overwritten: [commit('a', 'oude versie', { joins: [], parentLanes: [] })], expected: 'a'.repeat(40) };
const pushesBefore = calls.filter((c) => c.command === 'push').length;
$('push-btn').click();
await tick(); await tick();
assert.equal($('act-title').textContent, 'Force push');
assert.match($('act-body').textContent, /1 commit on the remote will be replaced.*oude versie/);
dlgBtn('Force push').click();
await tick(); await tick();
assert.deepEqual(plain(last('push_force').args), { path: '/werk/klantportaal', expected: 'a'.repeat(40) });
assert.equal(calls.filter((c) => c.command === 'push').length, pushesBefore, 'geen gewone push');
pushState = { ahead: 2, behind: 0, needsForce: false, overwritten: [], expected: null };

// 50. Mergen met een verwacht conflict, en het conflict oplossen in Tak.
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
assert.deepEqual(plain(last('merge').args), { path: '/werk/klantportaal', other: 'main' });
assert.equal($('page-conflicts').hidden, false);
assert.equal($('cf-title').textContent, 'Merging into feature/x');
assert.equal($('cf-finish').disabled, true);
assert.equal($('cf-body').querySelectorAll('.cf-block').length, 1);
assert.equal($('cf-body').querySelectorAll('b').length, 0, 'inhoud is tekst');
const markBtn = () => [...$('cf-body').querySelectorAll('button')].find((b) => b.textContent === 'Mark as resolved');
assert.equal(markBtn().disabled, true);
[...$('cf-body').querySelectorAll('.cf-choices .seg')].find((b) => b.textContent === 'Incoming').click();
assert.match($('cf-body').querySelector('.cf-result').textContent, /begin\nhun regel\neind/);
current = snapshot({ stashes: [], operation: { kind: 'merge', conflicts: [], step: null, steps: null, message: '' } });
nextConflicts = [];
markBtn().click();
await tick(); await tick(); await tick();
assert.deepEqual(plain(last('resolve_blocks').args), { path: '/werk/klantportaal', file: 'src/a.rs', choices: ['theirs'] });
assert.equal($('cf-finish').disabled, false);
$('cf-back').click();
assert.equal($('op-banner').hidden, false);
assert.equal($('op-finish').hidden, false);
assert.equal($('op-resolve').hidden, true);
current = snapshot({ stashes: [], operation: null });
$('op-finish').click();
await tick(); await tick(); await tick();
assert.equal(last('op_continue').args.path, '/werk/klantportaal');
assert.equal($('op-banner').hidden, true);
assert.equal($('toast-text').textContent, 'Done.');

// 51. Vanaf een commit: terugzetten met een keuze hoe.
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
assert.deepEqual(plain(last('reset').args), { path: '/werk/klantportaal', target: 'a'.repeat(40), mode: 'hard' });
assert.equal($('page-history').hidden, false);

// 53. Terug en vooruit met de muisknoppen en Alt+pijl, zoals in een browser, over meerdere stappen.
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
assert.deepEqual(backs, ['rules', 'commit 2', 'commit 1', 'history'], 'alle stappen terug');
const fwds = [];
for (let i = 0; i < 5; i++) { await mouse(4); fwds.push(where() === 'commit' ? `commit ${last('commit_details').args.id === secondId ? 2 : 1}` : where()); }
assert.deepEqual(fwds, ['commit 1', 'commit 2', 'rules', 'pipelines', 'pipelines'], 'alle stappen vooruit');
// Alt+← twee keer, dan een nieuwe pagina: wat vooruit lag, vervalt.
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'ArrowLeft', altKey: true, bubbles: true }));
await wait(220);
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'ArrowLeft', altKey: true, bubbles: true }));
await wait(220);
assert.equal(where(), 'commit');
$('nav-history').click();
await tick();
await mouse(4);
assert.equal(where(), 'history', 'niets meer vooruit');
await mouse(3);
assert.equal(where(), 'commit');
$('nav-history').click();
await tick();

// 54. De rechtermuisknop opent een menu bij commits, branches, bestanden en stashes.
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
assert.deepEqual(plain(last('stage').args), { path: '/werk/klantportaal', files: ['src/b.rs'] });
const plainMenu = new window.MouseEvent('contextmenu', { bubbles: true, cancelable: true });
document.querySelector('.main').dispatchEvent(plainMenu);
assert.equal(plainMenu.defaultPrevented, true, 'geen menu van de webview');
const textMenu = new window.MouseEvent('contextmenu', { bubbles: true, cancelable: true });
$('commit-msg').dispatchEvent(textMenu);
assert.equal(textMenu.defaultPrevented, false, 'in een tekstveld blijft knippen en plakken');

// 55. Commits opschonen: fixups staan meteen goed, keuzes, verplaatsen, herschrijven en ongedaan maken.
bm = await menuFor('feature/x');
menuItem(bm, 'Clean up commits').click();
await tick(); await wait(80);
assert.equal(last('cleanup_info').args.from, 'd'.repeat(40), 'begint bij de oudste ongepushte');
assert.equal($('page-cleanup').hidden, false);
assert.equal($('nav-history').getAttribute('aria-current'), 'page');
assert.equal($('rb-title').textContent, 'Clean up commits on feature/x');
const rbRows = () => [...$('rb-list').querySelectorAll('.rb-row')];
const rbShort = () => rbRows().map((r) => r.querySelector('.mono').textContent);
assert.deepEqual(rbShort(), ['eeeeeee', '1111111', 'fffffff', 'ddddddd'], 'fixup staat boven zijn commit');
assert.match(rbRows()[2].className, /fixup/);
assert.match(rbRows()[2].textContent, /Joins ddddddd “A toevoegen”; this message is dropped/);
const firstSteps = plain(last('cleanup_preview').args.steps);
assert.deepEqual(firstSteps.map((x) => [x.id[0], x.action]), [['d', 'pick'], ['f', 'fixup'], ['1', 'pick'], ['e', 'pick']], 'van oud naar nieuw');
assert.equal($('rb-go').textContent, 'Rewrite (4 → 3 commits)');
assert.match($('rb-checks').textContent, /No conflicts expected/);
// Squash en fixup kunnen niet op de onderste commit.
const lowestActs = [...rbRows()[3].querySelectorAll('.rb-acts .seg')];
assert.equal(lowestActs.find((b) => b.textContent === 'Squash').disabled, true);
// WIP weglaten, B een nieuw bericht geven.
[...rbRows()[0].querySelectorAll('.rb-acts .seg')].find((b) => b.textContent === 'Drop').click();
[...rbRows()[1].querySelectorAll('.rb-acts .seg')].find((b) => b.textContent === 'Edit message').click();
const msgBox = rbRows()[1].querySelector('textarea');
msgBox.value = 'B toevoegen\n\nmet uitleg';
msgBox.dispatchEvent(new window.Event('input'));
await wait(500);
const st2 = plain(last('cleanup_preview').args.steps);
assert.deepEqual(st2.find((x) => x.id[0] === '1'), { id: '1'.repeat(40), action: 'reword', message: 'B toevoegen\n\nmet uitleg' });
assert.equal(st2.find((x) => x.id[0] === 'e').action, 'drop');
assert.match($('rb-checks').textContent, /The files end up different from now/);
// Verplaatsen met Alt+↓ op de greep.
rbRows()[1].querySelector('.rb-handle').dispatchEvent(new window.KeyboardEvent('keydown', { key: 'ArrowDown', altKey: true, bubbles: true }));
assert.deepEqual(rbShort(), ['eeeeeee', 'fffffff', '1111111', 'ddddddd']);
assert.equal(document.activeElement, rbRows()[2].querySelector('.rb-handle'), 'focus gaat mee');
// Terug zoals het was, dan opnieuw de fixup en herschrijven.
$('rb-reset').click();
await wait(300);
assert.deepEqual(rbShort(), ['fffffff', 'eeeeeee', '1111111', 'ddddddd']);
assert.equal($('rb-go').disabled, true, 'niets veranderd');
[...rbRows()[1].querySelectorAll('.rb-acts .seg')].find((b) => b.textContent === 'Squash').click();
await wait(300);
assert.equal($('rb-go').disabled, false);
assert.ok($('rb-msg').querySelector('textarea'), 'bericht van de samengevoegde commit');
$('rb-go').click();
await tick(); await tick();
assert.equal(last('cleanup_apply').args.base, '0'.repeat(40));
assert.equal($('page-history').hidden, false);
assert.match($('toast-text').textContent, /Commits cleaned up: 4 → 3/);
$('toast-action').click();
await tick(); await tick();
assert.deepEqual(plain(last('cleanup_undo').args), { path: '/werk/klantportaal', oldTip: 'f'.repeat(40), newTip: 'e'.repeat(40) });
// Fixup voor een commit, vanuit het rechtermuismenu.
rightClick(document.querySelector('.commit'));
assert.ok(ctxItem('Clean up from here…'));
ctxItem('Fixup for this commit').click();
await tick(); await tick();
assert.equal(last('commit_fixup').args.id, 'a'.repeat(40));
assert.match($('toast-text').textContent, /Fixup commit abc1234 made/);

// 56. Wisselen van account opent waar je daar gebleven was.
$('nav-rules').click();
await tick();
const wsOpensBefore = calls.filter((c) => c.command === 'open_repo').length;
$('acc-btn').click();
[...$('acc-list').querySelectorAll('.item')].find((b) => b.textContent.includes('prive')).click();
await tick(); await tick();
await tick();
assert.equal($('acc-label').textContent, 'prive · GitHub');
assert.equal($('repo-name').textContent, 'recepten-api', 'de laatste repository van prive');
assert.equal($('page-history').hidden, false);
assert.equal($('recent-list').textContent.includes('klantportaal'), false, 'de werkrepository staat niet bij prive');
$('acc-btn').click();
assert.match($('acc-list').textContent, /werk · Azure DevOps.*klantportaal/);
[...$('acc-list').querySelectorAll('.item')].find((b) => b.textContent.includes('werk')).click();
await tick(); await tick(); await tick();
assert.equal($('work').hidden, false);
assert.equal(calls.filter((c) => c.command === 'open_repo').length > wsOpensBefore, true);
assert.equal(last('open_repo').args.path, '/werk/klantportaal');
assert.equal($('page-rules').hidden, false, 'terug op de pagina waar je was');
$('nav-history').click();
await tick();

// 57. Een map met repositories per account: in het repositorymenu, met zoeken; openen koppelt aan dat account.
$('repo-btn').click();
await tick(); await tick();
assert.match($('repo-found').textContent, /Folder of werk/);
assert.match($('repo-found').textContent, /Choose the folder where your repositories already are/);
const pickFolders = calls.filter((c) => c.command === 'pick_folder').length;
[...$('repo-found').querySelectorAll('button')].find((b) => b.textContent === 'Choose folder…').click();
await tick(); await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'pick_folder').length, pickFolders + 1);
assert.equal(last('scan_repos').args.folder, '/werk/projecten');
assert.match($('toast-text').textContent, /Repositories of werk are in \/werk\/projecten/);
$('repo-btn').click();
await tick(); await tick();
assert.equal($('repo-found').querySelectorAll('.found-list .item').length, 9);
const fq = $('menu-found-q');
fq.value = 'hypo';
fq.dispatchEvent(new window.Event('input'));
assert.equal($('repo-found').querySelectorAll('.found-list .item').length, 1);
assert.equal(document.activeElement.id, 'menu-found-q', 'focus blijft in het zoekveld');
$('repo-found').querySelector('.found-list .item').click();
await tick(); await tick(); await tick();
assert.ok(calls.some((c) => c.command === 'open_repo' && c.args.path === '/werk/projecten/hypotheken-api'));
// Klonen kiest standaard die map.
$('repo-btn').click();
$('clone-open').click();
await tick(); await tick();
assert.equal($('c-parent').textContent, '/werk/projecten');
$('clone-close').click();

// 58. Het ticketnummer uit de branchnaam staat als voorbeeld in het commitveld; Tab zet het erin.
current = snapshot({ branch: 'feature/hypotheken/HYP-482-status-filter' });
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
// Met tekst erin werkt Tab gewoon als Tab.
const tabAgain = new window.KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true });
$('commit-msg').dispatchEvent(tabAgain);
assert.equal(tabAgain.defaultPrevented, false);
// Zonder ticket in de naam geen voorbeeld; release-1 is geen ticket.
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

// 59. Extra onderdelen aan en uit in Settings: Terminal, Pipelines en Regels.
$('nav-pipelines').click();
await tick(); await tick();
assert.equal($('page-pipelines').hidden, false);
$('settings-btn').click();
await tick();
assert.equal($('s-feat-pipelines').checked, true);
$('s-feat-pipelines').click();
await tick();
assert.equal($('nav-pipelines').hidden, true, 'Pipelines weg uit het menu');
assert.equal($('page-history').hidden, false, 'terug naar de historie');
$('s-feat-terminal').click();
$('s-feat-rules').click();
assert.equal($('s-feat-amend').checked, true);
$('s-feat-amend').click();
await tick();
assert.equal($('amend-row').hidden, true, 'amend-vinkje weg');
assert.equal($('nav-terminal').hidden, true);
assert.equal($('nav-rules').hidden, true);
assert.equal($('lazygit-btn').hidden, true);
$('settings-close').click();
// Ophalen voert geen regels uit en kijkt niet bij GitHub.
const featRunsBefore = calls.filter((c) => c.command === 'rule_run').length;
const featPlBefore = calls.filter((c) => c.command === 'pipelines_info').length;
$('fetch-btn').click();
await tick(); await tick(); await tick();
assert.equal(calls.filter((c) => c.command === 'rule_run').length, featRunsBefore);
assert.equal(calls.filter((c) => c.command === 'pipelines_info').length, featPlBefore);
// Weer aan.
$('settings-btn').click();
for (const name of ['terminal', 'pipelines', 'rules', 'amend']) $(`s-feat-${name}`).click();
await tick();
assert.equal($('amend-row').hidden, false);
assert.equal($('nav-terminal').hidden, false);
assert.equal($('nav-pipelines').hidden, false);
assert.equal($('nav-rules').hidden, false);
$('settings-close').click();
await tick();

// 60. Settings, sneltoetsen en andere vensters sluiten met een klik ernaast, niet met een klik erin.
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
  assert.equal(d.hasAttribute('open'), true, `${dlg}: klik erin laat hem open`);
  clickAt(d, 20, 20);
  assert.equal(d.hasAttribute('open'), false, `${dlg}: klik ernaast sluit hem`);
}

// 52. Een repository verwijderen: uit de lijst, of de map naar de prullenbak.
$('repo-btn').click();
document.querySelector('#recent-list .recent-remove').click();
await tick(); await tick();
assert.equal($('act-title').textContent, 'Remove repository');
[...$('act-body').querySelectorAll('.radio-card')].find((r) => r.textContent.includes('Recycle Bin')).querySelector('input').click();
assert.match($('act-body').textContent, /2 commits on feature\/x are not pushed/);
dlgBtn('Move to the Recycle Bin').click();
await tick(); await tick();
assert.deepEqual(plain(last('repo_trash').args), { path: '/werk/klantportaal' });
assert.equal($('welcome').hidden, false);
assert.equal($('work').hidden, true);

console.log(`rooktest geslaagd: ${calls.length} commando's nagebootst`);
window.close();
