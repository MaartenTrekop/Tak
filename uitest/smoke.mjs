// Rooktest van het scherm. Laadt ui/index.html in jsdom, vervangt de Rust-kant
// door een nagebootste `invoke` en controleert wat er op het scherm komt en
// welke commando's het scherm terugstuurt.

import assert from 'node:assert/strict';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { JSDOM } from 'jsdom';

const here = path.dirname(fileURLToPath(import.meta.url));
const page = path.join(here, '..', 'ui', 'index.html');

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

async function invoke(command, args) {
  calls.push({ command, args });
  if (failNext === command) {
    failNext = null;
    throw 'git fetch mislukte (code 128): geen verbinding';
  }
  switch (command) {
    case 'pick_folder': return '/werk/klantportaal';
    case 'snapshot': return current;
    case 'commit': return { shortId: 'abc1234', pushed: args.push, pushError: null };
    case 'pull': return { outcome: 'diverged', commits: 0, ahead: 2, behind: 1 };
    case 'push': return null;
    case 'use_account': return [];
    case 'list_accounts': return current.accounts;
    case 'switch_branch': return 'main';
    default: return null;
  }
}

const dom = await JSDOM.fromFile(page, {
  runScripts: 'dangerously',
  resources: 'usable',
  pretendToBeVisual: true,
  beforeParse(window) {
    window.__TAURI__ = { core: { invoke } };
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
assert.match($('staged-text').textContent, /^1 van 3 bestanden gestaged/);
assert.match($('hist-meta').textContent, /feature\/x · Huidig · 2 vooruit · 1 achter/);
assert.equal($('acc-label').textContent, 'Geen account');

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
assert.equal($('commit-hint').textContent, 'Schrijf een commitbericht.');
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
assert.equal($('commit-btn').textContent, 'Committen en pushen');
$('commit-btn').click();
await tick(); await tick();
assert.deepEqual(plain(last('commit').args), { path: '/werk/klantportaal', message: 'mijn wijziging', push: true });
assert.equal($('commit-msg').value, '');
assert.equal($('toast').hidden, false);
assert.equal($('toast-text').textContent, 'Commit abc1234 gemaakt en gepusht.');

// 8. Pullen bij uiteenlopende historie zegt dat er niets is gewijzigd.
$('pull-btn').click();
await tick(); await tick();
assert.match($('toast-text').textContent, /^Niets gewijzigd: je branch is 2 vooruit en 1 achter/);

// 9. Een fout blijft staan als waarschuwing en blokkeert het scherm niet.
failNext = 'fetch';
$('fetch-btn').click();
await tick(); await tick();
assert.equal($('toast').getAttribute('role'), 'alert');
assert.match($('toast-text').textContent, /geen verbinding/);
assert.equal($('fetch-btn').disabled, false);
$('toast-close').click();
assert.equal($('toast').hidden, true);

// 10. Een andere branch selecteren biedt uitchecken aan.
assert.equal($('switch-btn').hidden, true);
[...document.querySelectorAll('.branch-main')].find((b) => b.textContent.includes('main')).click();
assert.equal($('switch-btn').hidden, false);
assert.equal($('switch-btn').textContent, 'Uitchecken: main');
$('switch-btn').click();
await tick(); await tick();
assert.deepEqual(plain(last('switch_branch').args), { path: '/werk/klantportaal', name: 'main' });

// 11. Vastpinnen maakt een eigen groep bovenaan.
assert.equal(document.querySelectorAll('.group').length, 2);
document.querySelector('.pin').click();
assert.equal(document.querySelectorAll('.group').length, 3);
assert.equal(document.querySelector('.group-head').textContent.includes('Vastgepind'), true);

// 12. Het accountmenu koppelt een account en sluit met Escape.
$('acc-btn').click();
assert.equal($('acc-menu').hidden, false);
assert.match($('acc-list').textContent, /prive · GitHub.*past bij de remote/);
document.dispatchEvent(new window.KeyboardEvent('keydown', { key: 'Escape' }));
assert.equal($('acc-menu').hidden, true);
$('acc-btn').click();
[...document.querySelectorAll('#acc-list .item')].find((b) => b.textContent.includes('werk')).click();
await tick(); await tick();
assert.deepEqual(plain(last('use_account').args), { path: '/werk/klantportaal', id: 'werk' });

// 13. Een gekoppeld account staat in de bovenbalk.
current = snapshot({ accountId: 'werk', suggested: [] });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
assert.equal($('acc-label').textContent, 'werk · Azure DevOps');

// 14. Een schone werkmap en een conflict.
current = snapshot({ changes: [] });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
assert.equal($('staged-text').textContent, 'Je werkmap is schoon.');
assert.equal($('all-row').hidden, true);
current = snapshot({ changes: [{ path: 'src/a.rs', originalPath: null, staged: null, unstaged: null, conflicted: true }] });
window.dispatchEvent(new window.Event('focus'));
await tick(); await tick();
assert.equal(document.querySelector('.file input').disabled, true);
assert.equal($('commit-hint').textContent, 'Los eerst 1 conflict op.');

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

console.log(`rooktest geslaagd: ${calls.length} commando's nagebootst`);
window.close();
