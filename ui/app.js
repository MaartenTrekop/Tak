'use strict';

// Het scherm van Tak. Alle gegevens komen van de Rust-kant via `invoke`;
// dit bestand tekent ze en stuurt acties terug. Tekst uit een repository
// (bestandsnamen, commitberichten) komt alleen via textContent op het scherm,
// nooit als HTML.

(() => {
  const invoke = (command, args) => window.__TAURI__.core.invoke(command, args);
  const $ = (id) => document.getElementById(id);

  // Kleine voorkeuren (thema, laatst geopende repository, pins) bewaart het venster zelf.
  const prefs = {
    get(key, fallback) {
      try {
        const raw = localStorage.getItem(key);
        return raw == null ? fallback : JSON.parse(raw);
      } catch (e) {
        return fallback;
      }
    },
    set(key, value) {
      try {
        localStorage.setItem(key, JSON.stringify(value));
      } catch (e) {
        // Zonder opslag werkt alles, alleen wordt de keuze niet onthouden.
      }
    },
  };

  const state = {
    repo: null, // pad van de geopende repository
    snap: null, // laatste momentopname van de Rust-kant
    selected: null, // geselecteerde branch in het menu links
    pins: [],
    collapsed: prefs.get('tak.collapsed', {}),
    histClosed: false,
    busy: null, // omschrijving van de actie die loopt
    recent: prefs.get('tak.recent', []),
    light: prefs.get('tak.theme', 'dark') === 'light',
    menu: null, // 'repo' of 'acc'
    toastTimer: null,
  };

  // ---------- Bouwstenen ----------

  function h(tag, props, ...kids) {
    const el = document.createElement(tag);
    for (const [key, value] of Object.entries(props || {})) {
      if (value == null || value === false) continue;
      if (key === 'class') el.className = value;
      else if (key === 'text') el.textContent = value;
      else if (key.startsWith('on')) el.addEventListener(key.slice(2), value);
      else if (key === 'checked' || key === 'disabled' || key === 'indeterminate') el[key] = !!value;
      else el.setAttribute(key, value === true ? '' : String(value));
    }
    for (const kid of kids.flat()) {
      if (kid == null || kid === false) continue;
      el.append(kid.nodeType ? kid : document.createTextNode(String(kid)));
    }
    return el;
  }

  const SVG = 'http://www.w3.org/2000/svg';
  function s(tag, attrs, ...kids) {
    const el = document.createElementNS(SVG, tag);
    for (const [key, value] of Object.entries(attrs || {})) el.setAttribute(key, String(value));
    el.append(...kids);
    return el;
  }

  function icon(paths, size = 16, extra = {}) {
    const el = s('svg', {
      'aria-hidden': 'true', width: size, height: size, viewBox: '0 0 24 24', fill: 'none',
      stroke: 'currentColor', 'stroke-width': 2, 'stroke-linecap': 'round', 'stroke-linejoin': 'round', ...extra,
    });
    for (const d of paths) el.append(d.startsWith('c:') ? circle(d) : s('path', { d }));
    return el;
  }
  function circle(spec) {
    const [cx, cy, r] = spec.slice(2).split(',');
    return s('circle', { cx, cy, r });
  }

  const ICONS = {
    down: ['M6 9l6 6 6-6'],
    right: ['M9 6l6 6-6 6'],
    up: ['M6 15l6-6 6 6'],
    check: ['M5 12.5l4.5 4.5L19 7'],
    warn: ['M12 3l10 18H2z', 'M12 10v5', 'M12 18h.01'],
    okCircle: ['c:12,12,9', 'M8 12.5l3 3 5-6'],
    info: ['c:12,12,9', 'M12 11v6', 'M12 7.5h.01'],
    pin: ['M9 4h6l-1 6 3 3v2H7v-2l3-3z', 'M12 15v5'],
    sun: ['c:12,12,4', 'M12 2v2', 'M12 20v2', 'M2 12h2', 'M20 12h2', 'M5 5l1.5 1.5', 'M17.5 17.5L19 19', 'M5 19l1.5-1.5', 'M17.5 6.5L19 5'],
    moon: ['M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z'],
    trash: ['M4 7h16', 'M9 7V4h6v3', 'M6 7l1 13h10l1-13'],
  };

  const KIND = {
    added: 'Nieuw', modified: 'Gewijzigd', deleted: 'Verwijderd', renamed: 'Hernoemd',
    copied: 'Gekopieerd', typechanged: 'Type gewijzigd', untracked: 'Nieuw',
  };
  const PROVIDER = { github: 'GitHub', azure: 'Azure DevOps', other: 'Anders' };
  const LANE_COLORS = ['var(--blue)', 'var(--orange)', 'var(--ok)', 'var(--violet)', 'var(--warn)', 'var(--muted)'];

  function baseName(path) {
    const parts = String(path).split(/[\\/]/).filter(Boolean);
    return parts.length ? parts[parts.length - 1] : String(path);
  }

  function when(seconds) {
    if (!seconds) return '';
    const date = new Date(seconds * 1000);
    const now = new Date();
    if (date.toDateString() === now.toDateString()) {
      return date.toLocaleTimeString('nl-NL', { hour: '2-digit', minute: '2-digit' });
    }
    const options = { day: 'numeric', month: 'short' };
    if (date.getFullYear() !== now.getFullYear()) options.year = 'numeric';
    return date.toLocaleDateString('nl-NL', options);
  }

  function plural(n, one, many) {
    return `${n} ${n === 1 ? one : many}`;
  }

  // ---------- Meldingen ----------

  function note(text, kind = 'info') {
    const toast = $('toast');
    clearTimeout(state.toastTimer);
    toast.className = `toast in ${kind}`;
    toast.setAttribute('role', kind === 'error' ? 'alert' : 'status');
    $('toast-icon').replaceChildren(icon(kind === 'error' ? ICONS.warn : kind === 'ok' ? ICONS.okCircle : ICONS.info, 18));
    $('toast-text').textContent = text;
    toast.hidden = false;
    // Een fout blijft staan tot je hem sluit; de rest verdwijnt vanzelf.
    if (kind !== 'error') state.toastTimer = setTimeout(hideNote, 6000);
  }
  function hideNote() {
    clearTimeout(state.toastTimer);
    $('toast').hidden = true;
  }

  // ---------- Acties ----------

  /// Voert één actie tegelijk uit, toont wat er loopt en meldt fouten.
  async function act(label, fn) {
    if (state.busy) return;
    state.busy = label;
    renderAll();
    try {
      await fn();
    } catch (e) {
      note(String(e && e.message ? e.message : e), 'error');
    } finally {
      state.busy = null;
      renderAll();
    }
  }

  function applySnapshot(snap) {
    state.snap = snap;
    const names = snap.branches.map((b) => b.name);
    if (!state.selected || !names.includes(state.selected)) state.selected = snap.branch;
  }

  async function refresh() {
    if (!state.repo) return;
    applySnapshot(await invoke('snapshot', { path: state.repo }));
  }

  function openRepo(path) {
    closeMenu();
    return act('Repository openen', async () => {
      const snap = await invoke('snapshot', { path });
      state.repo = snap.root;
      state.selected = snap.branch;
      state.pins = prefs.get(`tak.pins.${snap.root}`, []);
      state.recent = [snap.root, ...state.recent.filter((p) => p !== snap.root)].slice(0, 8);
      prefs.set('tak.recent', state.recent);
      prefs.set('tak.repo', snap.root);
      applySnapshot(snap);
    });
  }

  async function pickRepo() {
    closeMenu();
    let path = null;
    try {
      path = await invoke('pick_folder');
    } catch (e) {
      note(String(e), 'error');
    }
    if (path) await openRepo(path);
  }

  function stagedCount() {
    return state.snap ? state.snap.changes.filter((c) => c.staged).length : 0;
  }

  function toggleFile(change) {
    const fully = change.staged && !change.unstaged;
    const files = [change.path];
    // Bij een hernoeming hoort het oude pad erbij, anders blijft de verwijdering gestaged.
    if (fully && change.originalPath) files.push(change.originalPath);
    return act(fully ? 'Unstagen' : 'Stagen', async () => {
      await invoke(fully ? 'unstage' : 'stage', { path: state.repo, files });
      await refresh();
    });
  }

  function toggleAll() {
    const all = state.snap.changes.length > 0 && state.snap.changes.every((c) => c.staged && !c.unstaged);
    return act(all ? 'Unstagen' : 'Stagen', async () => {
      await invoke(all ? 'unstage_all' : 'stage_all', { path: state.repo });
      await refresh();
    });
  }

  function commit() {
    const message = $('commit-msg').value;
    const push = $('push-after').checked;
    return act(push ? 'Committen en pushen' : 'Committen', async () => {
      const result = await invoke('commit', { path: state.repo, message, push });
      $('commit-msg').value = '';
      await refresh();
      if (result.pushError) {
        note(`Commit ${result.shortId} is gemaakt, maar pushen is mislukt:\n${result.pushError}`, 'error');
      } else if (result.pushed) {
        note(`Commit ${result.shortId} gemaakt en gepusht.`, 'ok');
      } else {
        note(`Commit ${result.shortId} gemaakt. Nog niet gepusht.`, 'ok');
      }
    });
  }

  function fetchAll() {
    return act('Ophalen', async () => {
      await invoke('fetch', { path: state.repo });
      await refresh();
      note('Alle remotes zijn opgehaald.', 'ok');
    });
  }

  function pull() {
    return act('Pullen', async () => {
      const result = await invoke('pull', { path: state.repo });
      await refresh();
      if (result.outcome === 'uptodate') note('Je branch is al bij.', 'ok');
      else if (result.outcome === 'fastforwarded') note(`${plural(result.commits, 'commit', 'commits')} binnengehaald.`, 'ok');
      else {
        note(`Niets gewijzigd: je branch is ${result.ahead} vooruit en ${result.behind} achter. Kies zelf tussen rebasen en mergen.`, 'info');
      }
    });
  }

  function push() {
    return act('Pushen', async () => {
      const upstream = await invoke('push', { path: state.repo });
      await refresh();
      note(upstream ? `Gepusht. De upstream is nu ${upstream}.` : 'Gepusht.', 'ok');
    });
  }

  function switchBranch(name) {
    return act('Uitchecken', async () => {
      const local = await invoke('switch_branch', { path: state.repo, name });
      state.selected = local;
      await refresh();
      note(`Je staat nu op ${local}.`, 'ok');
    });
  }

  function useAccount(id) {
    closeMenu();
    return act('Account koppelen', async () => {
      const warnings = await invoke('use_account', { path: state.repo, id });
      await refresh();
      if (warnings.length) note(`Gekoppeld aan ${id}. Let op: ${warnings.join(' ')}`, 'info');
      else note(`Deze repository gebruikt nu account ${id}.`, 'ok');
    });
  }

  function clearAccount() {
    closeMenu();
    return act('Ontkoppelen', async () => {
      await invoke('clear_account', { path: state.repo });
      await refresh();
      note('De koppeling met het account is verwijderd.', 'ok');
    });
  }

  function togglePin(name) {
    state.pins = state.pins.includes(name) ? state.pins.filter((p) => p !== name) : [...state.pins, name];
    prefs.set(`tak.pins.${state.repo}`, state.pins);
    renderBranches();
  }

  function toggleGroup(key) {
    state.collapsed = { ...state.collapsed, [key]: !state.collapsed[key] };
    prefs.set('tak.collapsed', state.collapsed);
    renderBranches();
  }

  // ---------- Menu's ----------

  function openMenu(name) {
    state.menu = state.menu === name ? null : name;
    renderMenus();
  }
  function closeMenu() {
    if (!state.menu) return;
    const button = $(state.menu === 'repo' ? 'repo-btn' : 'acc-btn');
    state.menu = null;
    renderMenus();
    button.focus();
  }

  function renderMenus() {
    $('repo-menu').hidden = state.menu !== 'repo';
    $('acc-menu').hidden = state.menu !== 'acc';
    $('repo-btn').setAttribute('aria-expanded', String(state.menu === 'repo'));
    $('acc-btn').setAttribute('aria-expanded', String(state.menu === 'acc'));
    $('backdrop').hidden = !state.menu;
  }

  function recentItems() {
    if (!state.recent.length) return [h('div', { class: 'empty', text: 'Nog geen repositories geopend.' })];
    return state.recent.map((path) => {
      const current = path === state.repo;
      return h('button', { type: 'button', class: `item${current ? ' current' : ''}`, 'aria-pressed': String(current), onclick: () => openRepo(path) },
        h('span', { class: 'col' },
          h('span', { class: current ? 'strong' : '', text: baseName(path) }),
          h('span', { class: 'mono muted', text: path })),
        current ? icon(ICONS.check) : null);
    });
  }

  // ---------- Tekenen ----------

  function renderHeader() {
    const snap = state.snap;
    const app = $('app');
    app.className = state.light ? 'tak light' : 'tak';

    $('repo-name').textContent = snap ? snap.name : 'Geen repository';
    $('repo-branch').textContent = snap ? (snap.branch || 'losse HEAD') : '';
    $('recent-list').replaceChildren(...recentItems());
    $('busy').textContent = state.busy ? `${state.busy}…` : '';

    const themeLabel = state.light ? 'Naar donkere modus' : 'Naar lichte modus';
    const theme = $('theme-btn');
    theme.setAttribute('aria-label', themeLabel);
    theme.title = themeLabel;
    theme.replaceChildren(icon(state.light ? ICONS.moon : ICONS.sun));

    const account = snap && snap.accounts.find((a) => a.id === snap.accountId);
    $('acc-dot').className = `dot${account ? ` ${account.provider}` : ''}`;
    $('acc-label').textContent = account ? `${account.id} · ${PROVIDER[account.provider] || account.provider}` : 'Geen account';
    $('acc-btn').disabled = !snap;

    const fetchButton = $('fetch-btn');
    fetchButton.disabled = !snap || !snap.hasRemote || !!state.busy;
    fetchButton.title = snap && !snap.hasRemote ? 'Deze repository heeft geen remote' : '';

    if (!snap) return;
    const who = snap.identityName || snap.identityEmail
      ? `Commits komen op naam van ${snap.identityName || '(geen naam)'} <${snap.identityEmail || 'geen e-mail'}>`
      : 'Er is geen naam of e-mail ingesteld voor commits.';
    $('acc-identity').textContent = who;
    const items = snap.accounts.map((a) => {
      const current = a.id === snap.accountId;
      const fits = snap.suggested.includes(a.id);
      return h('button', { type: 'button', class: `item${current ? ' current' : ''}`, 'aria-pressed': String(current), disabled: !!state.busy, onclick: () => useAccount(a.id) },
        h('span', { class: `dot ${a.provider}`, 'aria-hidden': 'true' }),
        h('span', { class: 'col' },
          h('span', { class: current ? 'strong' : '', text: `${a.id} · ${PROVIDER[a.provider] || a.provider}` }),
          h('span', { class: 'small muted', text: `${a.name} <${a.email}>${fits ? ' · past bij de remote' : ''}` })),
        current ? icon(ICONS.check) : null);
    });
    $('acc-list').replaceChildren(...(items.length ? items : [h('div', { class: 'empty', text: 'Nog geen accounts. Voeg er een toe via "Accounts beheren".' })]));
    $('acc-clear').hidden = !snap.accountId;
  }

  function trackingText(b) {
    if (b.remote) return 'Remote';
    if (b.tracking === 'none') return 'Geen upstream';
    if (b.tracking === 'gone') return 'Upstream verdwenen';
    if (!b.ahead && !b.behind) return 'Gelijk met upstream';
    const parts = [];
    if (b.ahead) parts.push(`${b.ahead} vooruit`);
    if (b.behind) parts.push(`${b.behind} achter`);
    return parts.join(' · ');
  }

  function branchRow(b) {
    const selected = b.name === state.selected;
    const pinned = state.pins.includes(b.name);
    const meta = (b.isHead ? 'Huidig · ' : '') + trackingText(b);
    const pinLabel = `${pinned ? 'Losmaken' : 'Vastpinnen'}: ${b.name}`;
    return h('div', { class: `branch${selected ? ' selected' : ''}${b.isHead ? ' head' : ''}` },
      h('button', {
        type: 'button', class: 'branch-main', 'aria-pressed': String(selected), title: 'Dubbelklik om uit te checken',
        onclick: () => { state.selected = b.name; renderBranches(); renderHistory(); },
        ondblclick: () => { if (!b.isHead) switchBranch(b.name); },
      },
      h('span', { class: 'col grow', style: 'gap:0' },
        h('span', { class: 'mono name', text: b.name }),
        h('span', { class: 'small muted', text: meta })),
      selected ? icon(ICONS.right, 14) : null),
      h('button', { type: 'button', class: `pin${pinned ? ' on' : ''}`, 'aria-label': pinLabel, title: pinLabel, 'aria-pressed': String(pinned), onclick: () => togglePin(b.name) },
        icon(ICONS.pin, 16, pinned ? { fill: 'currentColor' } : {})));
  }

  function branchGroup(key, label, list) {
    const closed = !!state.collapsed[key];
    return h('section', { class: 'group' },
      h('h3', {},
        h('button', { type: 'button', class: 'group-head', 'aria-expanded': String(!closed), onclick: () => toggleGroup(key) },
          icon(closed ? ICONS.right : ICONS.down, 12, { 'stroke-width': 2.4 }),
          h('span', { text: label }),
          h('span', { class: 'count', text: String(list.length) }))),
      closed ? null : list.map(branchRow),
      !closed && !list.length ? h('div', { class: 'empty small', text: 'Geen branches.' }) : null);
  }

  function renderBranches() {
    const snap = state.snap;
    if (!snap) return;
    const pinned = snap.branches.filter((b) => state.pins.includes(b.name));
    const rest = snap.branches.filter((b) => !state.pins.includes(b.name));
    const groups = [];
    if (pinned.length) groups.push(branchGroup('pinned', 'Vastgepind', pinned));
    groups.push(branchGroup('local', 'Branches · lokaal', rest.filter((b) => !b.remote)));
    groups.push(branchGroup('remote', 'Branches · remote', rest.filter((b) => b.remote)));
    $('branch-groups').replaceChildren(...groups);
  }

  function fileRow(change) {
    const fully = !!change.staged && !change.unstaged;
    const partly = !!change.staged && !!change.unstaged;
    const kind = change.conflicted ? 'Conflict' : KIND[change.staged || change.unstaged] || 'Gewijzigd';
    const path = change.originalPath ? `${change.originalPath} → ${change.path}` : change.path;
    return h('label', { class: 'check file' },
      h('input', {
        type: 'checkbox', checked: fully, indeterminate: partly,
        disabled: change.conflicted || !!state.busy, onchange: () => toggleFile(change),
      }),
      h('span', { class: 'mono path', text: path }),
      h('span', { class: `kind${change.conflicted ? ' conflict' : ''}`, text: partly ? `${kind} · deels gestaged` : kind }));
  }

  function renderChanges() {
    const snap = state.snap;
    if (!snap) return;
    const changes = snap.changes;
    const staged = stagedCount();
    const conflicts = changes.filter((c) => c.conflicted).length;

    $('staged-text').textContent = changes.length
      ? `${staged} van ${plural(changes.length, 'bestand', 'bestanden')} gestaged. Een vinkje staget het bestand.`
      : 'Je werkmap is schoon.';
    $('all-row').hidden = !changes.length;
    const all = $('all-check');
    all.checked = changes.length > 0 && changes.every((c) => c.staged && !c.unstaged);
    all.indeterminate = !all.checked && staged > 0;
    all.disabled = !!state.busy || conflicts > 0;

    $('file-list').replaceChildren(...(changes.length
      ? changes.map(fileRow)
      : [h('div', { class: 'empty', text: 'Geen lokale wijzigingen. Nieuwe wijzigingen verschijnen hier vanzelf.' })]));

    renderCommitButton();
  }

  function renderCommitButton() {
    const snap = state.snap;
    if (!snap) return;
    const staged = stagedCount();
    const conflicts = snap.changes.filter((c) => c.conflicted).length;
    const message = $('commit-msg').value.trim();
    const push = $('push-after').checked;
    const button = $('commit-btn');
    button.textContent = push ? 'Committen en pushen' : 'Committen';
    button.disabled = !!state.busy || !staged || !message || conflicts > 0;
    let hint = '';
    if (conflicts) hint = `Los eerst ${plural(conflicts, 'conflict', 'conflicten')} op.`;
    else if (!snap.changes.length) hint = '';
    else if (!staged) hint = 'Stage minstens één bestand om te committen.';
    else if (!message) hint = 'Schrijf een commitbericht.';
    $('commit-hint').textContent = hint;
  }

  function graphWidth(commits) {
    let max = 0;
    for (const c of commits) max = Math.max(max, c.lane, ...c.joins, ...c.through, ...c.parentLanes);
    return max;
  }

  const ROW = 36;
  const laneX = (lane) => 12 + lane * 16;
  const laneColor = (lane) => LANE_COLORS[lane % LANE_COLORS.length];

  function graph(commit, width) {
    const mid = ROW / 2;
    const x = laneX(commit.lane);
    const line = (d, lane) => s('path', { d, stroke: laneColor(lane), 'stroke-width': 2, fill: 'none' });
    const el = s('svg', { 'aria-hidden': 'true', width, height: ROW, viewBox: `0 0 ${width} ${ROW}` });
    for (const lane of commit.through) el.append(line(`M${laneX(lane)} 0V${ROW}`, lane));
    for (const lane of commit.joins) {
      const from = laneX(lane);
      el.append(line(lane === commit.lane ? `M${x} 0V${mid}` : `M${from} 0C${from} ${mid * 0.7} ${x} ${mid * 0.3} ${x} ${mid}`, lane));
    }
    for (const lane of commit.parentLanes) {
      const to = laneX(lane);
      el.append(line(lane === commit.lane ? `M${x} ${mid}V${ROW}` : `M${x} ${mid}C${x} ${mid * 1.7} ${to} ${mid * 1.3} ${to} ${ROW}`, lane));
    }
    el.append(s('circle', { cx: x, cy: mid, r: commit.isHead ? 5.5 : 4.5, fill: laneColor(commit.lane), stroke: 'var(--panel)', 'stroke-width': commit.isHead ? 0 : 1.5 }));
    if (commit.isHead) el.append(s('circle', { cx: x, cy: mid, r: 2, fill: 'var(--panel)' }));
    return el;
  }

  function commitRow(commit, width) {
    const badges = [];
    if (commit.isHead) badges.push(h('span', { class: 'badge head', text: 'HEAD' }));
    for (const b of commit.branches) badges.push(h('span', { class: `badge${b.includes('/') && isRemote(b) ? ' remote' : ''}`, text: b }));
    for (const t of commit.tags) badges.push(h('span', { class: 'badge tag', text: t }));
    return h('li', { class: 'commit' },
      graph(commit, width),
      h('span', { class: 'subject' }, h('span', { text: commit.subject }), badges),
      h('span', { class: 'mono id', text: commit.shortId }),
      h('span', { class: 'author small', text: commit.author, title: commit.author }),
      h('span', { class: 'when small', text: when(commit.time) }));
  }

  function isRemote(name) {
    return !!state.snap && state.snap.branches.some((b) => b.remote && b.name === name);
  }

  function renderHistory() {
    const snap = state.snap;
    if (!snap) return;
    const selected = snap.branches.find((b) => b.name === state.selected);
    $('hist-meta').textContent = selected
      ? `${selected.name} · ${(selected.isHead ? 'Huidig · ' : '') + trackingText(selected)}`
      : (snap.branch ? snap.branch : 'Losse HEAD');

    const switchButton = $('switch-btn');
    switchButton.hidden = !selected || selected.isHead;
    switchButton.disabled = !!state.busy;
    switchButton.textContent = selected ? `Uitchecken: ${selected.name}` : 'Uitchecken';

    $('pull-btn').disabled = !!state.busy || !snap.upstream;
    $('pull-btn').title = snap.upstream ? '' : 'Deze branch heeft geen upstream';
    $('push-btn').disabled = !!state.busy || !snap.branch || !snap.hasRemote;

    const toggle = $('hist-toggle');
    const label = state.histClosed ? 'Historie uitklappen' : 'Historie inklappen';
    toggle.setAttribute('aria-label', label);
    toggle.title = label;
    toggle.setAttribute('aria-expanded', String(!state.histClosed));
    toggle.replaceChildren(icon(state.histClosed ? ICONS.down : ICONS.up, 14));
    $('history').classList.toggle('closed', state.histClosed);
    document.querySelector('.changes').classList.toggle('fill', state.histClosed);
    $('commit-wrap').hidden = state.histClosed;

    const width = laneX(graphWidth(snap.commits)) + 12;
    $('commit-list').replaceChildren(...(snap.commits.length
      ? snap.commits.map((c) => commitRow(c, width))
      : [h('li', { class: 'empty', text: 'Deze repository heeft nog geen commits.' })]));
  }

  function renderAll() {
    const hasRepo = !!state.snap;
    $('welcome').hidden = hasRepo;
    $('work').hidden = !hasRepo;
    $('welcome-open').disabled = !!state.busy;
    $('welcome-recent').replaceChildren(...(state.recent.length ? [h('div', { class: 'menu-title', text: 'Recent geopend' }), ...recentItems()] : []));
    renderHeader();
    renderMenus();
    renderBranches();
    renderChanges();
    renderHistory();
  }

  // ---------- Accounts beheren ----------

  async function renderAccountDialog() {
    let accounts = [];
    try {
      accounts = await invoke('list_accounts');
    } catch (e) {
      $('acc-form-note').textContent = String(e);
    }
    $('acc-existing').replaceChildren(...(accounts.length ? accounts.map((a) =>
      h('div', { class: 'item' },
        h('span', { class: `dot ${a.provider}`, 'aria-hidden': 'true' }),
        h('span', { class: 'col' },
          h('span', { class: 'strong', text: `${a.id} · ${PROVIDER[a.provider] || a.provider}` }),
          h('span', { class: 'small muted', text: `${a.name} <${a.email}>${a.sshKey ? ` · sleutel: ${a.sshKey}` : ''}` })),
        h('button', { type: 'button', class: 'btn', onclick: () => fillAccountForm(a) }, 'Wijzigen'),
        h('button', { type: 'button', class: 'btn icon', 'aria-label': `Account ${a.id} verwijderen`, title: `Account ${a.id} verwijderen`, onclick: () => removeAccount(a.id) }, icon(ICONS.trash))))
      : [h('div', { class: 'empty', text: 'Nog geen accounts.' })]));
  }

  function fillAccountForm(a) {
    $('f-id').value = a.id;
    $('f-provider').value = a.provider;
    $('f-name').value = a.name;
    $('f-email').value = a.email;
    $('f-key').value = a.sshKey || '';
    $('f-user').value = a.username || '';
    $('f-name').focus();
  }

  async function removeAccount(id) {
    try {
      await invoke('remove_account', { id });
      $('acc-form-note').textContent = `Account ${id} is verwijderd.`;
      await renderAccountDialog();
      await refresh();
      renderAll();
    } catch (e) {
      $('acc-form-note').textContent = String(e);
    }
  }

  async function saveAccount(event) {
    event.preventDefault();
    const account = {
      id: $('f-id').value, provider: $('f-provider').value, name: $('f-name').value,
      email: $('f-email').value, sshKey: $('f-key').value || null, username: $('f-user').value || null,
    };
    try {
      const warnings = await invoke('save_account', { account });
      $('acc-form-note').textContent = warnings.length
        ? `Opgeslagen. Let op: ${warnings.join(' ')}`
        : `Account ${account.id.trim()} is opgeslagen.`;
      $('acc-form').reset();
      await renderAccountDialog();
      await refresh();
      renderAll();
    } catch (e) {
      $('acc-form-note').textContent = String(e);
    }
  }

  // ---------- Koppelen aan de pagina ----------

  $('repo-btn').addEventListener('click', () => openMenu('repo'));
  $('acc-btn').addEventListener('click', () => openMenu('acc'));
  $('backdrop').addEventListener('click', closeMenu);
  $('open-folder').addEventListener('click', pickRepo);
  $('welcome-open').addEventListener('click', pickRepo);
  $('fetch-btn').addEventListener('click', fetchAll);
  $('pull-btn').addEventListener('click', pull);
  $('push-btn').addEventListener('click', push);
  $('switch-btn').addEventListener('click', () => switchBranch(state.selected));
  $('commit-btn').addEventListener('click', commit);
  $('all-check').addEventListener('change', toggleAll);
  $('commit-msg').addEventListener('input', renderCommitButton);
  $('push-after').addEventListener('change', () => {
    prefs.set('tak.pushAfter', $('push-after').checked);
    renderCommitButton();
  });
  $('toast-close').addEventListener('click', hideNote);
  $('acc-clear').addEventListener('click', clearAccount);
  $('acc-manage').addEventListener('click', async () => {
    closeMenu();
    $('acc-form-note').textContent = '';
    await renderAccountDialog();
    $('acc-dialog').showModal();
  });
  $('acc-dialog-close').addEventListener('click', () => $('acc-dialog').close());
  $('acc-form').addEventListener('submit', saveAccount);
  $('theme-btn').addEventListener('click', () => {
    state.light = !state.light;
    prefs.set('tak.theme', state.light ? 'light' : 'dark');
    renderHeader();
  });
  $('hist-toggle').addEventListener('click', () => {
    state.histClosed = !state.histClosed;
    renderHistory();
  });
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && state.menu) closeMenu();
  });
  // Terug in het venster: opnieuw lezen, want er kan buiten Tak iets veranderd zijn.
  window.addEventListener('focus', async () => {
    if (!state.repo || state.busy) return;
    try {
      await refresh();
      renderAll();
    } catch (e) {
      // Een mislukte stille verversing is geen melding waard; de volgende actie meldt het wel.
    }
  });

  $('push-after').checked = prefs.get('tak.pushAfter', false);
  renderAll();
  const last = prefs.get('tak.repo', null);
  if (last) openRepo(last);
})();
