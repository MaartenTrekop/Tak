'use strict';

// Het scherm van Tak. Alle gegevens komen van de Rust-kant via `invoke`;
// dit bestand tekent ze en stuurt acties terug. Tekst uit een repository
// (bestandsnamen, commitberichten) komt alleen via textContent op het scherm,
// nooit als HTML.

(() => {
  const invoke = (command, args) => window.__TAURI__.core.invoke(command, args);
  const $ = (id) => document.getElementById(id);

  // Kleine voorkeuren (taal, thema, laatst geopende repository, pins) bewaart het venster zelf.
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

  // ---------- Taal ----------
  // De Engelse tekst is de sleutel. Engels is de standaard; Nederlands is een vertaling.

  const NL = {
    'No repository': 'Geen repository',
    'detached HEAD': 'losse HEAD',
    'Recently opened': 'Recent geopend',
    'Open folder…': 'Map openen…',
    'No repositories opened yet.': 'Nog geen repositories geopend.',
    'Settings': 'Instellingen',
    'Account for this repository': 'Account voor deze repository',
    'Manage accounts…': 'Accounts beheren…',
    'Unlink': 'Ontkoppelen',
    'Fetch all': 'Alles ophalen',
    'This repository has no remote': 'Deze repository heeft geen remote',
    'Open a repository': 'Open een repository',
    'Choose the folder of a git repository. Tak only reads; nothing changes until you do something yourself.':
      'Kies de map van een git-repository. Tak leest alleen; er verandert niets tot je zelf iets doet.',
    'Branches': 'Branches',
    'Local changes': 'Lokale wijzigingen',
    'Stage all': 'Alles stagen',
    'Commit message': 'Commitbericht',
    'What did you change?': 'Wat heb je veranderd?',
    'Push right after the commit': 'Direct pushen na de commit',
    'History': 'Historie',
    'Pull': 'Pullen',
    'Push': 'Pushen',
    'Open in lazygit': 'Openen in lazygit',
    'Close message': 'Melding sluiten',
    'Close': 'Sluiten',
    'Close menu': 'Menu sluiten',
    'Accounts': 'Accounts',
    'An account holds no passwords or tokens. Only who you are and which key belongs to it.':
      'Een account bevat geen wachtwoorden of tokens. Alleen wie je bent en welke sleutel erbij hoort.',
    'Add or change an account': 'Account toevoegen of wijzigen',
    'Short name': 'Korte naam',
    'Provider': 'Provider',
    'Other': 'Anders',
    'Name in commits': 'Naam in commits',
    'Email in commits': 'E-mail in commits',
    'Path to SSH key (optional)': 'Pad naar SSH-sleutel (optioneel)',
    'Username for HTTPS (optional)': 'Gebruikersnaam voor HTTPS (optioneel)',
    'Save': 'Opslaan',
    'Language': 'Taal',
    'Theme': 'Thema',
    'Dark': 'Donker',
    'Light': 'Licht',
    'Changes apply immediately and are remembered on this computer.':
      'Wijzigingen gelden direct en worden op deze computer onthouden.',
    'Switch to dark mode': 'Naar donkere modus',
    'Switch to light mode': 'Naar lichte modus',
    'No account': 'Geen account',
    'Commits are made as {name} <{email}>': 'Commits komen op naam van {name} <{email}>',
    '(no name)': '(geen naam)',
    'no email': 'geen e-mail',
    'No name or email is set for commits.': 'Er is geen naam of e-mail ingesteld voor commits.',
    'matches the remote': 'past bij de remote',
    'No accounts yet. Add one via "Manage accounts".': 'Nog geen accounts. Voeg er een toe via "Accounts beheren".',
    'Remote': 'Remote',
    'No upstream': 'Geen upstream',
    'Upstream gone': 'Upstream verdwenen',
    'Up to date with upstream': 'Gelijk met upstream',
    '{n} ahead': '{n} vooruit',
    '{n} behind': '{n} achter',
    'Current': 'Huidig',
    'Double-click to check out': 'Dubbelklik om uit te checken',
    'Unpin: {name}': 'Losmaken: {name}',
    'Pin: {name}': 'Vastpinnen: {name}',
    'Pinned': 'Vastgepind',
    'Branches · local': 'Branches · lokaal',
    'Branches · remote': 'Branches · remote',
    'No branches.': 'Geen branches.',
    'Pin group: {name}': 'Groep vastpinnen: {name}',
    'Unpin group: {name}': 'Groep losmaken: {name}',
    'Remote · {remote}': 'Remote · {remote}',
    'Find remote branch…': 'Remote branch zoeken…',
    'Find a remote branch': 'Remote branch zoeken',
    'Part of the name, for example a team or ticket': 'Deel van de naam, bijvoorbeeld een team of ticket',
    'Search': 'Zoeken',
    '{n} of {m} remote branches': '{n} van {m} remote branches',
    'No remote branch matches.': 'Geen remote branch gevonden.',
    'This repository has no remote branches yet. Fetch first.': 'Deze repository heeft nog geen remote branches. Haal eerst op.',
    'Already local; Tak switches to it': 'Bestaat al lokaal; Tak wisselt ernaar',
    'Checks out as a new local branch': 'Wordt uitgecheckt als nieuwe lokale branch',
    'Enter checks out the highlighted branch. Fetch to see branches that were pushed recently.': 'Enter checkt de gemarkeerde branch uit. Haal op om pas gepushte branches te zien.',
    'Resize the branch list': 'Breedte van de branchlijst aanpassen',
    'Keyboard shortcuts': 'Sneltoetsen',
    'Action': 'Actie',
    'this computer': 'deze computer',
    'Everywhere': 'Overal',
    'Fetch all remotes': 'Alle remotes ophalen',
    'Pull the current branch': 'Huidige branch pullen',
    'Show keyboard shortcuts': 'Sneltoetsen tonen',
    'Close a menu or window': 'Menu of venster sluiten',
    'In the search window': 'In het zoekvenster',
    'Choose a branch': 'Branch kiezen',
    'Check out the chosen branch': 'Gekozen branch uitchecken',
    'On the edge of the branch list': 'Op de rand van de branchlijst',
    'Narrower or wider': 'Smaller of breder',
    'Narrowest or widest': 'Smalst of breedst',
    'Back to the standard width': 'Terug naar de standaardbreedte',
    'double-click': 'dubbelklik',
    'On the Terminal page, keys go to lazygit or the shell, so these shortcuts do not work there.': 'Op de Terminal-pagina gaan toetsen naar lazygit of de shell; daar werken deze sneltoetsen niet.',
    'Conflict': 'Conflict',
    'New': 'Nieuw',
    'Modified': 'Gewijzigd',
    'Deleted': 'Verwijderd',
    'Renamed': 'Hernoemd',
    'Copied': 'Gekopieerd',
    'Type changed': 'Type gewijzigd',
    'partly staged': 'deels gestaged',
    '{staged} of {total} staged. A tick stages the file.': '{staged} van {total} gestaged. Een vinkje staget het bestand.',
    'file': 'bestand',
    'files': 'bestanden',
    'Your working tree is clean.': 'Je werkmap is schoon.',
    'No local changes. New changes show up here by themselves.': 'Geen lokale wijzigingen. Nieuwe wijzigingen verschijnen hier vanzelf.',
    'Commit': 'Committen',
    'Commit and push': 'Committen en pushen',
    'Resolve {n} first.': 'Los eerst {n} op.',
    'conflict': 'conflict',
    'conflicts': 'conflicten',
    'Stage at least one file to commit.': 'Stage minstens één bestand om te committen.',
    'Write a commit message.': 'Schrijf een commitbericht.',
    'Check out': 'Uitchecken',
    'Check out: {name}': 'Uitchecken: {name}',
    'This branch has no upstream': 'Deze branch heeft geen upstream',
    'Collapse history': 'Historie inklappen',
    'Expand history': 'Historie uitklappen',
    'This repository has no commits yet.': 'Deze repository heeft nog geen commits.',
    'Opening repository': 'Repository openen',
    'Staging': 'Stagen',
    'Unstaging': 'Unstagen',
    'Committing': 'Committen',
    'Fetching': 'Ophalen',
    'Pulling': 'Pullen',
    'Pushing': 'Pushen',
    'Checking out': 'Uitchecken',
    'Linking account': 'Account koppelen',
    'Unlinking': 'Ontkoppelen',
    'Commit {id} was created, but pushing failed:': 'Commit {id} is gemaakt, maar pushen is mislukt:',
    'Created commit {id} and pushed it.': 'Commit {id} gemaakt en gepusht.',
    'Created commit {id}. Not pushed yet.': 'Commit {id} gemaakt. Nog niet gepusht.',
    'All remotes were fetched.': 'Alle remotes zijn opgehaald.',
    'Your branch is already up to date.': 'Je branch is al bij.',
    'Pulled {n}.': '{n} binnengehaald.',
    'commit': 'commit',
    'commits': 'commits',
    'Nothing changed: your branch is {ahead} ahead and {behind} behind. Choose between rebasing and merging yourself.':
      'Niets gewijzigd: je branch is {ahead} vooruit en {behind} achter. Kies zelf tussen rebasen en mergen.',
    'Pushed. The upstream is now {upstream}.': 'Gepusht. De upstream is nu {upstream}.',
    'Pushed.': 'Gepusht.',
    'You are now on {name}.': 'Je staat nu op {name}.',
    'Linked to {id}. Note: {warnings}': 'Gekoppeld aan {id}. Let op: {warnings}',
    'This repository now uses account {id}.': 'Deze repository gebruikt nu account {id}.',
    'The account was unlinked.': 'De koppeling met het account is verwijderd.',
    'No accounts yet.': 'Nog geen accounts.',
    'key: {key}': 'sleutel: {key}',
    'Change': 'Wijzigen',
    'Remove account {id}': 'Account {id} verwijderen',
    'Account {id} was removed.': 'Account {id} is verwijderd.',
    'Saved. Note: {warnings}': 'Opgeslagen. Let op: {warnings}',
    'Account {id} was saved.': 'Account {id} is opgeslagen.',
    'Terminal': 'Terminal',
    'Pages': "Pagina's",
    'Resolve in lazygit': 'Oplossen in lazygit',
    'Fetch automatically': 'Automatisch ophalen',
    'Off': 'Uit',
    'Every 5 minutes': 'Elke 5 minuten',
    'Every 15 minutes': 'Elke 15 minuten',
    'Every 30 minutes': 'Elke 30 minuten',
    'Rules updated {changed} after an automatic fetch.': 'Regels hebben {changed} bijgewerkt na automatisch ophalen.',
    'After an automatic fetch, rules stopped for {blocked}. See Rules.': 'Na automatisch ophalen zijn regels gestopt voor {blocked}. Zie Regels.',
    'last run {time}': 'laatst uitgevoerd {time}',
    'Rules': 'Regels',
    'Preview': 'Voorbeeld',
    'Changes in the selected file': 'Wijzigingen in het geselecteerde bestand',
    'Stage: {path}': 'Stagen: {path}',
    'Select a file to see its changes.': 'Selecteer een bestand om de wijzigingen te zien.',
    'Binary file; there is no preview.': 'Binair bestand; er is geen voorbeeld.',
    'No changes to show.': 'Geen wijzigingen om te tonen.',
    'The preview is shortened.': 'Het voorbeeld is ingekort.',
    'New rule': 'Nieuwe regel',
    'A rule keeps branches up to date. It never force-pushes, and it stops when there is a conflict or a branch has diverged.':
      'Een regel houdt branches bij. Hij force-pusht nooit, en stopt bij een conflict of als een branch uiteen is gelopen.',
    'Name': 'Naam',
    'When': 'Als',
    'Then': 'Dan',
    'after every fetch': 'na elke keer ophalen',
    'only when I run it': 'alleen als ik hem start',
    'fast-forward to the upstream': 'vooruitzetten naar de upstream',
    'merge the base branch in': 'de basisbranch erin mergen',
    'delete when merged and the upstream is gone': 'verwijderen als gemerged en de upstream weg is',
    'Apply to branches': 'Toepassen op branches',
    'Base branch': 'Basisbranch',
    'This is how the rule reads': 'Zo leest de regel',
    'Save rule': 'Regel opslaan',
    'Cancel': 'Annuleren',
    'After every fetch': 'Na elke keer ophalen',
    'When I run it': 'Als ik hem start',
    'fast-forward {pattern} to the upstream': '{pattern} vooruitzetten naar de upstream',
    'merge {base} into {pattern}': '{base} in {pattern} mergen',
    'delete {pattern} when merged into {base} and the upstream is gone': '{pattern} verwijderen als gemerged in {base} en de upstream weg is',
    '{rules} · {stopped} stopped': '{rules} · {stopped} gestopt',
    'rule': 'regel',
    'rules': 'regels',
    'No rules yet. Add one with "New rule".': 'Nog geen regels. Voeg er een toe met "Nieuwe regel".',
    '{n} stopped': '{n} gestopt',
    'Paused': 'Gepauzeerd',
    'Not run yet': 'Nog niet uitgevoerd',
    'Stopped for {n}': 'Gestopt voor {n}',
    'branch': 'branch',
    'branches': 'branches',
    'Updated {n}': '{n} bijgewerkt',
    'Nothing to do': 'Niets te doen',
    'Check: would update {n}': 'Controle: zou {n} bijwerken',
    'Check: nothing to do': 'Controle: niets te doen',
    'Check': 'Controleren',
    'Run': 'Uitvoeren',
    'Pause': 'Pauzeren',
    'Resume': 'Hervatten',
    'Remove rule {name}': 'Regel {name} verwijderen',
    'Checking rule': 'Regel controleren',
    'Running rule': 'Regel uitvoeren',
    'Check (nothing was changed)': 'Controle (er is niets gewijzigd)',
    'Result': 'Resultaat',
    'No branches match this rule.': 'Geen branches passen bij deze regel.',
    'Already up to date': 'Al bij',
    'Would fast-forward {count} commits': 'Zou {count} commits vooruitzetten',
    'Fast-forwarded {count} commits': '{count} commits vooruitgezet',
    'Stopped: diverged from the upstream': 'Gestopt: uiteengelopen met de upstream',
    'Skipped: no upstream': 'Overgeslagen: geen upstream',
    'Skipped: the upstream is gone': 'Overgeslagen: de upstream is weg',
    'Would merge {count} commits from the base': 'Zou {count} commits uit de basis mergen',
    'Merged {count} commits from the base': '{count} commits uit de basis gemerged',
    'Stopped: conflict in {n} files': 'Gestopt: conflict in {n} bestanden',
    'Stopped: the working tree has changes': 'Gestopt: de werkmap heeft wijzigingen',
    'Would delete': 'Zou verwijderen',
    'Deleted': 'Verwijderd',
    'Kept: not merged into the base': 'Bewaard: niet gemerged in de basis',
    'Kept: this is the current branch': 'Bewaard: dit is de huidige branch',
    'Stopped: the base branch does not exist': 'Gestopt: de basisbranch bestaat niet',
    'Fetched. Rules updated {changed}.': 'Opgehaald. Regels hebben {changed} bijgewerkt.',
    'Fetched. Rules updated {changed} and stopped for {blocked}. See Rules.': 'Opgehaald. Regels hebben {changed} bijgewerkt en zijn gestopt voor {blocked}. Zie Regels.',
    'Rule {name} was saved.': 'Regel {name} is opgeslagen.',
    'Expand terminal': 'Terminal uitklappen',
    'Collapse terminal': 'Terminal inklappen',
    'Runs in {folder}': 'Draait in {folder}',
    'process ended': 'proces beëindigd',
    'The terminal is not available in this window.': 'De terminal is niet beschikbaar in dit venster.',
  };

  // Meldingen van de Rust-kant, per vaste code. Zonder vertaling geldt de Engelse tekst van de Rust-kant.
  const NOTICES = {
    en: {
      git_missing: 'Could not start git. Is git installed?',
      no_remote: 'This repository has no remote.',
      detached_head: 'HEAD is detached. Switch to a branch first.',
      no_upstream: 'This branch has no upstream. Push it first.',
      empty_message: 'The commit message is empty.',
      nothing_staged: 'Nothing is staged.',
      unresolved_conflicts: 'There are unresolved conflicts. Resolve them first.',
      unknown_branch: 'Branch does not exist: {arg}',
      account_id: 'The short name may only contain lowercase letters, digits and dashes.',
      account_empty: 'The {arg} is empty.',
      account_chars: 'The {arg} contains characters that are not allowed.',
      account_email: 'The email address has no @.',
      account_unknown: 'Unknown account: {arg}',
      terminal_spawn: 'Could not start {arg}. Is it installed and on your PATH?',
      key_missing: 'The key file does not exist: {arg}',
      azure_needs_rsa: 'Azure DevOps only accepts RSA keys over SSH; this key is of type {arg}.',
    },
    nl: {
      git_missing: 'Git kon niet gestart worden. Is git geïnstalleerd?',
      no_remote: 'Deze repository heeft geen remote.',
      detached_head: 'HEAD staat los van een branch. Wissel eerst naar een branch.',
      no_upstream: 'Deze branch heeft geen upstream. Push hem eerst.',
      empty_message: 'Het commitbericht is leeg.',
      nothing_staged: 'Er is niets gestaged.',
      unresolved_conflicts: 'Er zijn nog conflicten. Los die eerst op.',
      unknown_branch: 'Branch bestaat niet: {arg}',
      account_id: 'De korte naam mag alleen kleine letters, cijfers en streepjes bevatten.',
      account_empty: 'Het veld {arg} is leeg.',
      account_chars: 'Het veld {arg} bevat tekens die niet mogen.',
      account_email: 'Het e-mailadres mist een @.',
      account_path: 'Het pad is geen geldige tekst.',
      account_file: 'Het accountbestand is niet bereikbaar.',
      account_unknown: 'Onbekend account: {arg}',
      no_config_dir: 'Er is geen configuratiemap gevonden voor de accounts.',
      terminal_spawn: '{arg} kon niet gestart worden. Is het geïnstalleerd en staat het in je PATH?',
      terminal_pty: 'De terminal kon niet worden aangemaakt.',
      key_missing: 'Het sleutelbestand bestaat niet: {arg}',
      azure_needs_rsa: 'Azure DevOps accepteert via SSH alleen RSA-sleutels; deze sleutel is van het type {arg}.',
    },
  };
  Object.assign(NOTICES.en, {
    rule_id: 'Give the rule a name with at least one letter or digit.',
    rule_name: 'The name is empty or contains characters that are not allowed.',
    rule_pattern: 'The branch pattern is empty or contains characters that are not allowed. Use letters, digits, / . - and *.',
    rule_base: 'This action needs a base branch, for example main.',
    rule_unknown: 'Unknown rule: {arg}',
  });
  Object.assign(NOTICES.nl, {
    rule_id: 'Geef de regel een naam met minstens één letter of cijfer.',
    rule_name: 'De naam is leeg of bevat tekens die niet mogen.',
    rule_pattern: 'Het branchpatroon is leeg of bevat tekens die niet mogen. Gebruik letters, cijfers, / . - en *.',
    rule_base: 'Deze actie heeft een basisbranch nodig, bijvoorbeeld main.',
    rule_unknown: 'Onbekende regel: {arg}',
  });
  const FIELDS_NL = { name: 'naam', email: 'e-mail', 'key path': 'sleutelpad', username: 'gebruikersnaam' };

  const state = {
    lang: prefs.get('tak.lang', 'en') === 'nl' ? 'nl' : 'en',
    repo: null, // pad van de geopende repository
    snap: null, // laatste momentopname van de Rust-kant
    selected: null, // geselecteerde branch in het menu links
    pins: [],
    pinDirs: [], // vastgepinde groepen per sectie, zoals 'remote:origin|feature/team'
    sideWidth: Number(prefs.get('tak.sideWidth', 280)) || 280,
    find: { query: '', index: 0 },
    collapsed: prefs.get('tak.collapsed', {}),
    histClosed: false,
    busy: null, // omschrijving van de actie die loopt
    recent: prefs.get('tak.recent', []),
    light: prefs.get('tak.theme', 'dark') === 'light',
    menu: null, // 'repo' of 'acc'
    toastTimer: null,
    term: { tab: 'lazygit', sessions: {} },
    autoFetch: Number(prefs.get('tak.autoFetch', 0)) || 0, // minuten; 0 is uit
    lastFetch: Date.now(),
    page: 'history', // 'history', 'rules' of 'terminal'
    file: null, // geselecteerd bestand in de lijst met lokale wijzigingen
    diff: null, // het voorbeeld van dat bestand
    rules: [],
    results: {}, // laatste uitkomst per regel: { steps, applied }
    ruleSel: null,
    ruleForm: false,
  };

  function fill(text, vars) {
    return vars ? text.replace(/\{(\w+)\}/g, (all, key) => (key in vars ? String(vars[key]) : all)) : text;
  }

  /// Vertaalt een Engelse tekst naar de gekozen taal en vult de {plekken} in.
  function t(english, vars) {
    return fill(state.lang === 'nl' ? NL[english] || english : english, vars);
  }

  /// Maakt van een fout of waarschuwing van de Rust-kant een zin in de gekozen taal.
  function noticeText(n) {
    if (n == null) return '';
    if (typeof n !== 'object') return String(n);
    const template = NOTICES[state.lang][n.code];
    if (!template) return n.message || String(n);
    const arg = state.lang === 'nl' && FIELDS_NL[n.arg] ? FIELDS_NL[n.arg] : n.arg;
    return fill(template, { arg: arg == null ? '' : arg });
  }

  function plural(n, one, many) {
    return `${n} ${t(n === 1 ? one : many)}`;
  }

  /// Zet de vaste teksten van de pagina in de gekozen taal.
  function applyLanguage() {
    document.documentElement.lang = state.lang;
    for (const el of document.querySelectorAll('[data-t]')) el.textContent = t(el.dataset.t);
    for (const el of document.querySelectorAll('[data-t-aria]')) el.setAttribute('aria-label', t(el.dataset.tAria));
    for (const el of document.querySelectorAll('[data-t-title]')) el.title = t(el.dataset.tTitle);
    for (const el of document.querySelectorAll('[data-t-ph]')) el.placeholder = t(el.dataset.tPh);
  }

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
    for (const d of paths) {
      if (d.startsWith('c:')) {
        const [cx, cy, r] = d.slice(2).split(',');
        el.append(s('circle', { cx, cy, r }));
      } else {
        el.append(s('path', { d }));
      }
    }
    return el;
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
    search: ['c:11,11,6.5', 'M16 16l4.5 4.5'],
  };

  const KIND = {
    added: 'New', modified: 'Modified', deleted: 'Deleted', renamed: 'Renamed',
    copied: 'Copied', typechanged: 'Type changed', untracked: 'New',
  };
  const providerName = (p) => (p === 'github' ? 'GitHub' : p === 'azure' ? 'Azure DevOps' : t('Other'));
  const LANE_COLORS = ['var(--blue)', 'var(--orange)', 'var(--ok)', 'var(--violet)', 'var(--warn)', 'var(--muted)'];

  function baseName(path) {
    const parts = String(path).split(/[\\/]/).filter(Boolean);
    return parts.length ? parts[parts.length - 1] : String(path);
  }

  function when(seconds) {
    if (!seconds) return '';
    const locale = state.lang === 'nl' ? 'nl-NL' : 'en-GB';
    const date = new Date(seconds * 1000);
    const now = new Date();
    if (date.toDateString() === now.toDateString()) {
      return date.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });
    }
    const options = { day: 'numeric', month: 'short' };
    if (date.getFullYear() !== now.getFullYear()) options.year = 'numeric';
    return date.toLocaleDateString(locale, options);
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
      note(noticeText(e), 'error');
    } finally {
      state.busy = null;
      renderAll();
    }
  }

  function applySnapshot(snap) {
    state.snap = snap;
    const names = snap.branches.map((b) => b.name);
    if (!state.selected || !names.includes(state.selected)) state.selected = snap.branch;
    const paths = snap.changes.map((c) => c.path);
    if (!paths.includes(state.file)) state.file = paths[0] || null;
    loadDiff();
  }

  async function refresh() {
    if (!state.repo) return;
    applySnapshot(await invoke('snapshot', { path: state.repo }));
  }

  /// Ververst zonder melding, bijvoorbeeld nadat er in de terminal iets is gedaan.
  async function quietRefresh() {
    if (!state.repo || state.busy) return;
    try {
      await refresh();
      renderAll();
    } catch (e) {
      // Een mislukte stille verversing is geen melding waard; de volgende actie meldt het wel.
    }
  }

  function openRepo(path) {
    closeMenu();
    return act(t('Opening repository'), async () => {
      const snap = await invoke('snapshot', { path });
      if (state.repo !== snap.root) {
        closeTerminals();
        state.results = prefs.get(`tak.results.${snap.root}`, {});
        state.ruleSel = null;
        if (state.page === 'terminal') state.page = 'history';
      }
      state.repo = snap.root;
      state.selected = snap.branch;
      state.pins = prefs.get(`tak.pins.${snap.root}`, []);
      // Oudere versies bewaarden een groep zonder sectie; die hoorde bij lokaal.
      state.pinDirs = prefs.get(`tak.pinDirs.${snap.root}`, []).map((k) => (k.includes('|') ? k : `local|${k}`));
      state.recent = [snap.root, ...state.recent.filter((p) => p !== snap.root)].slice(0, 8);
      prefs.set('tak.recent', state.recent);
      prefs.set('tak.repo', snap.root);
      applySnapshot(snap);
      await loadRules();
    });
  }

  async function pickRepo() {
    closeMenu();
    let path = null;
    try {
      path = await invoke('pick_folder');
    } catch (e) {
      note(noticeText(e), 'error');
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
    return act(t(fully ? 'Unstaging' : 'Staging'), async () => {
      await invoke(fully ? 'unstage' : 'stage', { path: state.repo, files });
      await refresh();
    });
  }

  function toggleAll() {
    const all = state.snap.changes.length > 0 && state.snap.changes.every((c) => c.staged && !c.unstaged);
    return act(t(all ? 'Unstaging' : 'Staging'), async () => {
      await invoke(all ? 'unstage_all' : 'stage_all', { path: state.repo });
      await refresh();
    });
  }

  function commit() {
    const message = $('commit-msg').value;
    const push = $('push-after').checked;
    return act(t('Committing'), async () => {
      const result = await invoke('commit', { path: state.repo, message, push });
      $('commit-msg').value = '';
      await refresh();
      const id = result.shortId;
      if (result.pushError) {
        note(`${t('Commit {id} was created, but pushing failed:', { id })}\n${noticeText(result.pushError)}`, 'error');
      } else if (result.pushed) {
        note(t('Created commit {id} and pushed it.', { id }), 'ok');
      } else {
        note(t('Created commit {id}. Not pushed yet.', { id }), 'ok');
      }
    });
  }

  function fetchAll() {
    return act(t('Fetching'), async () => {
      await invoke('fetch', { path: state.repo });
      state.lastFetch = Date.now();
      const ran = await runFetchRules();
      await refresh();
      const changed = plural(ran.changed, 'branch', 'branches');
      if (!ran.count) note(t('All remotes were fetched.'), 'ok');
      else if (ran.blocked) {
        note(t('Fetched. Rules updated {changed} and stopped for {blocked}. See Rules.', { changed, blocked: plural(ran.blocked, 'branch', 'branches') }), 'info');
      } else note(t('Fetched. Rules updated {changed}.', { changed }), 'ok');
    });
  }

  function pull() {
    return act(t('Pulling'), async () => {
      const result = await invoke('pull', { path: state.repo });
      await refresh();
      if (result.outcome === 'uptodate') note(t('Your branch is already up to date.'), 'ok');
      else if (result.outcome === 'fastforwarded') note(t('Pulled {n}.', { n: plural(result.commits, 'commit', 'commits') }), 'ok');
      else {
        note(t('Nothing changed: your branch is {ahead} ahead and {behind} behind. Choose between rebasing and merging yourself.', result), 'info');
      }
    });
  }

  function push() {
    return act(t('Pushing'), async () => {
      const upstream = await invoke('push', { path: state.repo });
      await refresh();
      note(upstream ? t('Pushed. The upstream is now {upstream}.', { upstream }) : t('Pushed.'), 'ok');
    });
  }

  function switchBranch(name) {
    return act(t('Checking out'), async () => {
      const local = await invoke('switch_branch', { path: state.repo, name });
      state.selected = local;
      await refresh();
      note(t('You are now on {name}.', { name: local }), 'ok');
    });
  }

  function useAccount(id) {
    closeMenu();
    return act(t('Linking account'), async () => {
      const warnings = await invoke('use_account', { path: state.repo, id });
      await refresh();
      if (warnings.length) note(t('Linked to {id}. Note: {warnings}', { id, warnings: warnings.map(noticeText).join(' ') }), 'info');
      else note(t('This repository now uses account {id}.', { id }), 'ok');
    });
  }

  function clearAccount() {
    closeMenu();
    return act(t('Unlinking'), async () => {
      await invoke('clear_account', { path: state.repo });
      await refresh();
      note(t('The account was unlinked.'), 'ok');
    });
  }

  function togglePin(name) {
    state.pins = state.pins.includes(name) ? state.pins.filter((p) => p !== name) : [...state.pins, name];
    prefs.set(`tak.pins.${state.repo}`, state.pins);
    renderBranches();
  }

  function togglePinDir(scope, dir) {
    const key = `${scope}|${dir}`;
    state.pinDirs = state.pinDirs.includes(key) ? state.pinDirs.filter((p) => p !== key) : [...state.pinDirs, key];
    prefs.set(`tak.pinDirs.${state.repo}`, state.pinDirs);
    renderBranches();
  }

  /// Een groep is dicht als de gebruiker dat koos; anders geldt de standaard van die plek.
  function isClosed(key, byDefault = false) {
    return key in state.collapsed ? !!state.collapsed[key] : byDefault;
  }

  function toggleGroup(key, byDefault = false) {
    state.collapsed = { ...state.collapsed, [key]: !isClosed(key, byDefault) };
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
    if (!state.recent.length) return [h('div', { class: 'empty', text: t('No repositories opened yet.') })];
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
    $('app').className = state.light ? 'tak light' : 'tak';

    $('repo-name').textContent = snap ? snap.name : t('No repository');
    $('repo-branch').textContent = snap ? (snap.branch || t('detached HEAD')) : '';
    $('recent-list').replaceChildren(...recentItems());
    $('busy').textContent = state.busy ? `${state.busy}…` : '';

    const themeLabel = t(state.light ? 'Switch to dark mode' : 'Switch to light mode');
    const theme = $('theme-btn');
    theme.setAttribute('aria-label', themeLabel);
    theme.title = themeLabel;
    theme.replaceChildren(icon(state.light ? ICONS.moon : ICONS.sun));

    const account = snap && snap.accounts.find((a) => a.id === snap.accountId);
    $('acc-dot').className = `dot${account ? ` ${account.provider}` : ''}`;
    $('acc-label').textContent = account ? `${account.id} · ${providerName(account.provider)}` : t('No account');
    $('acc-btn').disabled = !snap;

    const fetchButton = $('fetch-btn');
    fetchButton.disabled = !snap || !snap.hasRemote || !!state.busy;
    fetchButton.title = snap && !snap.hasRemote ? t('This repository has no remote') : '';

    if (!snap) return;
    $('acc-identity').textContent = snap.identityName || snap.identityEmail
      ? t('Commits are made as {name} <{email}>', { name: snap.identityName || t('(no name)'), email: snap.identityEmail || t('no email') })
      : t('No name or email is set for commits.');
    const items = snap.accounts.map((a) => {
      const current = a.id === snap.accountId;
      const fits = snap.suggested.includes(a.id);
      return h('button', { type: 'button', class: `item${current ? ' current' : ''}`, 'aria-pressed': String(current), disabled: !!state.busy, onclick: () => useAccount(a.id) },
        h('span', { class: `dot ${a.provider}`, 'aria-hidden': 'true' }),
        h('span', { class: 'col' },
          h('span', { class: current ? 'strong' : '', text: `${a.id} · ${providerName(a.provider)}` }),
          h('span', { class: 'small muted', text: `${a.name} <${a.email}>${fits ? ` · ${t('matches the remote')}` : ''}` })),
        current ? icon(ICONS.check) : null);
    });
    $('acc-list').replaceChildren(...(items.length ? items : [h('div', { class: 'empty', text: t('No accounts yet. Add one via "Manage accounts".') })]));
    $('acc-clear').hidden = !snap.accountId;
  }

  function trackingText(b) {
    if (b.remote) return t('Remote');
    if (b.tracking === 'none') return t('No upstream');
    if (b.tracking === 'gone') return t('Upstream gone');
    if (!b.ahead && !b.behind) return t('Up to date with upstream');
    const parts = [];
    if (b.ahead) parts.push(t('{n} ahead', { n: b.ahead }));
    if (b.behind) parts.push(t('{n} behind', { n: b.behind }));
    return parts.join(' · ');
  }

  const branchMeta = (b) => (b.isHead ? `${t('Current')} · ` : '') + trackingText(b);

  // Naam zonder de remote ervoor: 'origin/feature/x' wordt 'feature/x'.
  const shortName = (b) => (b.remote ? b.name.slice(b.name.indexOf('/') + 1) : b.name);
  const remoteOf = (b) => b.name.slice(0, b.name.indexOf('/'));

  function branchRow(b, label = b.name) {
    const selected = b.name === state.selected;
    const pinned = state.pins.includes(b.name);
    const pinLabel = t(pinned ? 'Unpin: {name}' : 'Pin: {name}', { name: b.name });
    return h('div', { class: `branch${selected ? ' selected' : ''}${b.isHead ? ' head' : ''}` },
      h('button', {
        type: 'button', class: 'branch-main', 'aria-pressed': String(selected), title: `${b.name} · ${t('Double-click to check out')}`,
        onclick: () => { state.selected = b.name; renderBranches(); renderHistory(); },
        ondblclick: () => { if (!b.isHead) switchBranch(b.name); },
      },
      h('span', { class: 'col grow', style: 'gap:0' },
        h('span', { class: 'mono name', text: label }),
        h('span', { class: 'small muted', text: branchMeta(b) })),
      selected ? icon(ICONS.right, 14) : null),
      h('button', { type: 'button', class: `pin${pinned ? ' on' : ''}`, 'aria-label': pinLabel, title: pinLabel, 'aria-pressed': String(pinned), onclick: () => togglePin(b.name) },
        icon(ICONS.pin, 16, pinned ? { fill: 'currentColor' } : {})));
  }

  /// Bouwt een boom uit de delen van de naam tussen de schuine strepen:
  /// 'feature/team/x' komt in de groep 'feature', daarbinnen in 'team'.
  /// `strip` is het aantal tekens dat van het pad af moet (voor een vastgepinde groep).
  function branchTree(list, strip = 0) {
    const root = { path: '', dirs: new Map(), leaves: [], count: 0 };
    for (const b of list) {
      const parts = shortName(b).slice(strip).split('/');
      let node = root;
      node.count += 1;
      parts.slice(0, -1).forEach((part, i) => {
        if (!node.dirs.has(part)) {
          node.dirs.set(part, { name: part, path: shortName(b).slice(0, strip) + parts.slice(0, i + 1).join('/'), dirs: new Map(), leaves: [], count: 0 });
        }
        node = node.dirs.get(part);
        node.count += 1;
      });
      node.leaves.push({ branch: b, label: parts[parts.length - 1] });
    }
    return root;
  }

  /// Tekent de inhoud van een groep: eerst de subgroepen, dan de branches.
  /// Een groep met maar één branch wordt geen groep; die branch staat er met zijn pad.
  function treeKids(node, scope, closedByDefault) {
    const out = [];
    const loose = [...node.leaves];
    for (const dir of [...node.dirs.values()].sort((a, b) => a.name.localeCompare(b.name))) {
      if (dir.count === 1) {
        let only = dir;
        let label = dir.name;
        while (!only.leaves.length) {
          only = [...only.dirs.values()][0];
          label += `/${only.name}`;
        }
        loose.push({ branch: only.leaves[0].branch, label: `${label}/${only.leaves[0].label}` });
      } else out.push(folder(dir, scope, closedByDefault));
    }
    loose.sort((a, b) => a.label.localeCompare(b.label));
    return [...out, ...loose.map((leaf) => branchRow(leaf.branch, leaf.label))];
  }

  function folder(dir, scope, closedByDefault, label = dir.name) {
    const key = `${scope}:${dir.path}`;
    const closed = isClosed(key, closedByDefault);
    const pinned = state.pinDirs.includes(`${scope}|${dir.path}`);
    const pinLabel = t(pinned ? 'Unpin group: {name}' : 'Pin group: {name}', { name: dir.path });
    return h('div', { class: 'folder' },
      h('div', { class: 'folder-row' },
        h('button', { type: 'button', class: 'folder-head', 'aria-expanded': String(!closed), title: dir.path, onclick: () => toggleGroup(key, closedByDefault) },
          icon(closed ? ICONS.right : ICONS.down, 12, { 'stroke-width': 2.4 }),
          h('span', { class: 'mono name grow', text: label }),
          h('span', { class: 'count small muted', text: String(dir.count) })),
        h('button', { type: 'button', class: `pin${pinned ? ' on' : ''}`, 'aria-label': pinLabel, title: pinLabel, 'aria-pressed': String(pinned), onclick: () => togglePinDir(scope, dir.path) },
          icon(ICONS.pin, 16, pinned ? { fill: 'currentColor' } : {}))),
      closed ? null : h('div', { class: 'folder-kids' }, treeKids(dir, scope, closedByDefault)));
  }

  function branchGroup(key, label, count, kids) {
    const closed = isClosed(key);
    return h('section', { class: 'group' },
      h('h3', {},
        h('button', { type: 'button', class: 'group-head', 'aria-expanded': String(!closed), onclick: () => toggleGroup(key) },
          icon(closed ? ICONS.right : ICONS.down, 12, { 'stroke-width': 2.4 }),
          h('span', { text: label }),
          h('span', { class: 'count', text: String(count) }))),
      closed ? null : kids,
      !closed && !count ? h('div', { class: 'empty small', text: t('No branches.') }) : null);
  }

  /// De inhoud van één sectie (lokaal, of één remote). Wat in deze sectie is
  /// vastgepind staat bovenaan de sectie; daaronder de rest als boom.
  function sectionKids(list, scope, closedByDefault) {
    const dirs = state.pinDirs
      .filter((k) => k.startsWith(`${scope}|`))
      .map((k) => k.slice(scope.length + 1))
      .sort((a, b) => a.localeCompare(b));
    const rows = list.filter((b) => state.pins.includes(b.name)).sort((a, b) => shortName(a).localeCompare(shortName(b)));
    const free = list.filter((b) => !state.pins.includes(b.name));
    // Een branch hoort bij de langste vastgepinde groep waar hij in valt.
    const owner = (b) => dirs.filter((d) => shortName(b).startsWith(`${d}/`)).sort((a, b) => b.length - a.length)[0];
    const top = [
      ...dirs.map((d) => {
        const tree = branchTree(free.filter((b) => owner(b) === d), d.length + 1);
        return folder({ name: d, path: d, dirs: tree.dirs, leaves: tree.leaves, count: tree.count }, scope, false);
      }),
      ...rows.map((b) => branchRow(b, shortName(b))),
    ];
    const rest = treeKids(branchTree(free.filter((b) => !owner(b))), scope, closedByDefault);
    return top.length ? [h('div', { class: 'pinned-block' }, top), ...rest] : rest;
  }

  function renderBranches() {
    const snap = state.snap;
    if (!snap) return;
    const local = snap.branches.filter((b) => !b.remote);
    const remote = snap.branches.filter((b) => b.remote);
    const groups = [branchGroup('local', t('Branches · local'), local.length, sectionKids(local, 'local', false))];
    // Bij één remote staat de naam van de remote er niet nog eens boven.
    const remotes = [...new Set(remote.map(remoteOf))].sort();
    const remoteKids = remotes.length === 1
      ? sectionKids(remote, `remote:${remotes[0]}`, true)
      : remotes.map((name) => {
        const mine = remote.filter((b) => remoteOf(b) === name);
        const closed = isClosed(`remote:${name}`, true);
        return h('div', { class: 'folder' },
          h('div', { class: 'folder-row' },
            h('button', { type: 'button', class: 'folder-head', 'aria-expanded': String(!closed), onclick: () => toggleGroup(`remote:${name}`, true) },
              icon(closed ? ICONS.right : ICONS.down, 12, { 'stroke-width': 2.4 }),
              h('span', { class: 'mono name grow', text: name }),
              h('span', { class: 'count small muted', text: String(mine.length) }))),
          closed ? null : h('div', { class: 'folder-kids' }, sectionKids(mine, `remote:${name}`, true)));
      });
    groups.push(branchGroup('remote', t('Branches · remote'), remote.length, remoteKids));
    $('branch-groups').replaceChildren(...groups);
  }

  // ---------- Remote branch zoeken ----------

  function findMatches() {
    const all = state.snap ? state.snap.branches.filter((b) => b.remote) : [];
    const words = state.find.query.toLowerCase().split(/\s+/).filter(Boolean);
    const hits = all.filter((b) => words.every((w) => b.name.toLowerCase().includes(w)));
    hits.sort((a, b) => b.time - a.time || a.name.localeCompare(b.name));
    return { all, hits, shown: hits.slice(0, 50) };
  }

  function renderFind() {
    if (!$('find-dialog').hasAttribute('open')) return;
    const { all, hits, shown } = findMatches();
    state.find.index = Math.max(0, Math.min(state.find.index, shown.length - 1));
    const locals = new Set(state.snap ? state.snap.branches.filter((b) => !b.remote).map((b) => b.name) : []);
    $('find-count').textContent = all.length ? t('{n} of {m} remote branches', { n: hits.length, m: all.length }) : '';
    $('find-fetch').disabled = !!state.busy;
    const items = shown.map((b, i) => h('button', {
      type: 'button', class: `item${i === state.find.index ? ' current' : ''}`, role: 'option', 'aria-selected': String(i === state.find.index),
      onclick: () => checkoutFound(b.name),
    },
    h('span', { class: 'col' },
      h('span', { class: 'mono name', text: b.name }),
      h('span', { class: 'small muted', text: `${when(b.time)} · ${t(locals.has(shortName(b)) ? 'Already local; Tak switches to it' : 'Checks out as a new local branch')}` }))));
    const empty = all.length ? t('No remote branch matches.') : t('This repository has no remote branches yet. Fetch first.');
    $('find-list').replaceChildren(...(items.length ? items : [h('div', { class: 'empty', text: empty })]));
    const current = $('find-list').querySelector('.current');
    if (current && current.scrollIntoView) current.scrollIntoView({ block: 'nearest' });
  }

  function openFind() {
    if (!state.snap) return;
    state.find = { query: '', index: 0 };
    $('find-input').value = '';
    $('find-dialog').showModal();
    renderFind();
    $('find-input').focus();
  }

  function checkoutFound(name) {
    $('find-dialog').close();
    if (state.page !== 'history') showPage('history');
    return switchBranch(name);
  }

  function findKey(event) {
    const { shown } = findMatches();
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      state.find.index += event.key === 'ArrowDown' ? 1 : -1;
      renderFind();
    } else if (event.key === 'Enter' && shown[state.find.index]) {
      event.preventDefault();
      checkoutFound(shown[state.find.index].name);
    }
  }

  // ---------- Sneltoetsen ----------

  const PLATFORM = (() => {
    const nav = window.navigator;
    const name = ((nav.userAgentData && nav.userAgentData.platform) || nav.platform || '').toLowerCase();
    if (name.includes('mac')) return 'mac';
    if (name.includes('win')) return 'windows';
    return 'linux';
  })();

  // Toetsen per systeem. Windows en Linux zijn gelijk; macOS gebruikt Command en symbolen.
  const PC = (...keys) => ({ pc: keys, mac: keys.map((k) => ({ Ctrl: '⌘', Shift: '⇧' }[k] || k)) });
  const SHORTCUTS = [
    { section: 'Everywhere' },
    { id: 'find', action: 'Find a remote branch', ...PC('Ctrl', 'K') },
    { id: 'fetch', action: 'Fetch all remotes', ...PC('Ctrl', 'Shift', 'F') },
    { id: 'pull', action: 'Pull the current branch', ...PC('Ctrl', 'Shift', 'P') },
    { id: 'help', action: 'Show keyboard shortcuts', ...PC('?') },
    { action: 'Close a menu or window', ...PC('Esc') },
    { section: 'In the search window' },
    { action: 'Choose a branch', ...PC('↑', '↓') },
    { action: 'Check out the chosen branch', ...PC('Enter') },
    { section: 'On the edge of the branch list' },
    { action: 'Narrower or wider', ...PC('←', '→') },
    { action: 'Narrowest or widest', ...PC('Home', 'End') },
    { action: 'Back to the standard width', mouse: 'double-click' },
  ];
  const SYSTEMS = [['windows', 'Windows'], ['mac', 'macOS'], ['linux', 'Linux']];

  /// De toetsen van een sneltoets als tekst, voor een knop of tooltip.
  function keyText(id, system = PLATFORM) {
    const keys = SHORTCUTS.find((s) => s.id === id)[system === 'mac' ? 'mac' : 'pc'];
    return system === 'mac' ? keys.join('') : keys.join('+');
  }

  function keyCell(row, system) {
    if (row.mouse) return h('td', { class: 'muted', text: t(row.mouse) });
    const keys = row[system === 'mac' ? 'mac' : 'pc'];
    // Pijltjes zijn twee losse toetsen, geen combinatie.
    const apart = keys.length === 2 && !['Ctrl', 'Shift', '⌘', '⇧'].includes(keys[0]);
    return h('td', {}, keys.map((k, i) => [i ? h('span', { class: 'muted', text: apart ? ' / ' : system === 'mac' ? '' : '+' }) : null, h('kbd', { class: 'key', text: k })]).flat());
  }

  function renderKeys() {
    const head = h('tr', {}, h('th', { scope: 'col', text: t('Action') }),
      SYSTEMS.map(([id, name]) => h('th', { scope: 'col', class: id === PLATFORM ? 'here' : null, text: id === PLATFORM ? `${name} · ${t('this computer')}` : name })));
    const rows = SHORTCUTS.map((row) => (row.section
      ? h('tr', { class: 'keys-section' }, h('th', { scope: 'colgroup', colspan: 4, text: t(row.section) }))
      : h('tr', {}, h('th', { scope: 'row', text: t(row.action) }),
        SYSTEMS.map(([id]) => {
          const cell = keyCell(row, id);
          if (id === PLATFORM) cell.className = `${cell.className} here`.trim();
          return cell;
        }))));
    $('keys-table').replaceChildren(h('thead', {}, head), h('tbody', {}, rows));
  }

  function openKeys() {
    renderKeys();
    $('keys-dialog').showModal();
  }

  /// Is de focus in een plek waar je tekst typt? Dan is '?' gewoon een vraagteken.
  function typing(target) {
    return !!target && (/^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName) || target.isContentEditable);
  }

  function shortcut(event) {
    if (event.key === 'Escape' && state.menu) closeMenu();
    // Op de Terminal-pagina horen de toetsen bij lazygit of de shell.
    if (state.page === 'terminal' || document.querySelector('dialog[open]')) return;
    const mod = event.ctrlKey || event.metaKey;
    const key = (event.key || '').toLowerCase();
    let run = null;
    if (mod && !event.shiftKey && !event.altKey && key === 'k') run = openFind;
    else if (mod && event.shiftKey && !event.altKey && key === 'f') run = () => state.repo && fetchAll();
    else if (mod && event.shiftKey && !event.altKey && key === 'p') {
      run = () => {
        if (!state.snap) return;
        if (!state.snap.upstream) note(t('This branch has no upstream'), 'info');
        else pull();
      };
    } else if (!mod && !event.altKey && event.key === '?' && !typing(event.target)) run = openKeys;
    if (!run) return;
    event.preventDefault();
    run();
  }

  // ---------- Breedte van de branchlijst ----------

  const SIDE_MIN = 200;
  const SIDE_MAX = 640;

  function setSideWidth(width, save = true) {
    state.sideWidth = Math.round(Math.max(SIDE_MIN, Math.min(SIDE_MAX, width)));
    $('work').style.setProperty('--side-w', `${state.sideWidth}px`);
    $('side-resize').setAttribute('aria-valuenow', String(state.sideWidth));
    if (save) prefs.set('tak.sideWidth', state.sideWidth);
  }

  function fileRow(change) {
    const fully = !!change.staged && !change.unstaged;
    const partly = !!change.staged && !!change.unstaged;
    const selected = change.path === state.file;
    const kind = change.conflicted ? t('Conflict') : t(KIND[change.staged || change.unstaged] || 'Modified');
    const path = change.originalPath ? `${change.originalPath} → ${change.path}` : change.path;
    // Het vinkje staget; een klik op de naam selecteert het bestand voor het voorbeeld.
    return h('div', { class: `file${selected ? ' selected' : ''}` },
      h('label', { class: 'file-check' },
        h('input', {
          type: 'checkbox', 'aria-label': t('Stage: {path}', { path: change.path }), checked: fully, indeterminate: partly,
          disabled: change.conflicted || !!state.busy, onchange: () => toggleFile(change),
        })),
      h('button', {
        type: 'button', class: 'file-main', 'aria-pressed': String(selected),
        onclick: () => { state.file = change.path; state.diff = null; renderChanges(); loadDiff(); },
      },
      h('span', { class: 'mono path', text: path }),
      h('span', { class: `kind${change.conflicted ? ' conflict' : ''}`, text: partly ? `${kind} · ${t('partly staged')}` : kind }),
      selected ? icon(ICONS.right, 14) : null));
  }

  // Het voorbeeld hoort bij het laatst gekozen bestand; een antwoord op een eerdere vraag telt niet meer.
  let diffRequest = 0;
  async function loadDiff() {
    diffRequest += 1;
    const request = diffRequest;
    const file = state.file;
    if (!state.repo || !file) {
      state.diff = null;
      renderPreview();
      return;
    }
    let diff;
    try {
      diff = await invoke('file_diff', { path: state.repo, file });
    } catch (e) {
      diff = { error: noticeText(e), lines: [], added: 0, removed: 0 };
    }
    if (request !== diffRequest) return;
    state.diff = diff;
    renderPreview();
  }

  function renderPreview() {
    const diff = state.diff;
    $('preview-path').textContent = state.file || '';
    $('preview-stats').textContent = state.file && diff && !diff.error && !diff.binary ? `+${diff.added} −${diff.removed}` : '';
    const empty = (text) => [h('div', { class: 'empty muted', text })];
    let kids;
    if (!state.file) kids = empty(t('Select a file to see its changes.'));
    else if (!diff) kids = [];
    else if (diff.error) kids = empty(diff.error);
    else if (diff.binary) kids = empty(t('Binary file; there is no preview.'));
    else if (!diff.lines.length) kids = empty(t('No changes to show.'));
    else {
      const MARK = { added: '+', removed: '−', hunk: '', context: '' };
      kids = diff.lines.map((line) => h('div', { class: `dl ${line.kind}` },
        h('span', { class: 'mark', text: MARK[line.kind] }),
        h('span', { text: line.text })));
      if (diff.truncated) kids.push(h('div', { class: 'empty muted', text: t('The preview is shortened.') }));
    }
    $('preview').replaceChildren(...kids);
  }

  function renderChanges() {
    const snap = state.snap;
    if (!snap) return;
    const changes = snap.changes;
    const staged = stagedCount();
    const conflicts = changes.filter((c) => c.conflicted).length;

    $('staged-text').textContent = changes.length
      ? t('{staged} of {total} staged. A tick stages the file.', { staged, total: plural(changes.length, 'file', 'files') })
      : t('Your working tree is clean.');
    $('all-row').hidden = !changes.length;
    const all = $('all-check');
    all.checked = changes.length > 0 && changes.every((c) => c.staged && !c.unstaged);
    all.indeterminate = !all.checked && staged > 0;
    all.disabled = !!state.busy || conflicts > 0;

    $('file-list').replaceChildren(...(changes.length
      ? changes.map(fileRow)
      : [h('div', { class: 'empty', text: t('No local changes. New changes show up here by themselves.') })]));

    renderCommitButton();
    renderPreview();
  }

  function renderCommitButton() {
    const snap = state.snap;
    const button = $('commit-btn');
    button.textContent = t($('push-after').checked ? 'Commit and push' : 'Commit');
    if (!snap) return;
    const staged = stagedCount();
    const conflicts = snap.changes.filter((c) => c.conflicted).length;
    const message = $('commit-msg').value.trim();
    button.disabled = !!state.busy || !staged || !message || conflicts > 0;
    let hint = '';
    if (conflicts) hint = t('Resolve {n} first.', { n: plural(conflicts, 'conflict', 'conflicts') });
    else if (!snap.changes.length) hint = '';
    else if (!staged) hint = t('Stage at least one file to commit.');
    else if (!message) hint = t('Write a commit message.');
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

  /// De tekening van één rij. Het nulpunt ligt op het midden van de rij; lijnen lopen
  /// ver voorbij de boven- en onderkant en worden door de rij afgesneden. Zo sluiten ze
  /// altijd aan op de rij erboven en eronder, ook als een rij hoger is dan normaal.
  function graph(commit, width) {
    const far = 2000;
    const bend = ROW / 2;
    const x = laneX(commit.lane);
    const line = (d, lane) => s('path', { d, stroke: laneColor(lane), 'stroke-width': 2, fill: 'none' });
    const el = s('svg', { 'aria-hidden': 'true', width, height: 1 });
    for (const lane of commit.through) el.append(line(`M${laneX(lane)} ${-far}V${far}`, lane));
    for (const lane of commit.joins) {
      const from = laneX(lane);
      el.append(line(lane === commit.lane
        ? `M${x} ${-far}V0`
        : `M${from} ${-far}V${-bend}C${from} ${-bend * 0.3} ${x} ${-bend * 0.7} ${x} 0`, lane));
    }
    for (const lane of commit.parentLanes) {
      const to = laneX(lane);
      el.append(line(lane === commit.lane
        ? `M${x} 0V${far}`
        : `M${x} 0C${x} ${bend * 0.7} ${to} ${bend * 0.3} ${to} ${bend}V${far}`, lane));
    }
    el.append(s('circle', { cx: x, cy: 0, r: commit.isHead ? 5.5 : 4.5, fill: laneColor(commit.lane), stroke: 'var(--panel)', 'stroke-width': commit.isHead ? 0 : 1.5 }));
    if (commit.isHead) el.append(s('circle', { cx: x, cy: 0, r: 2, fill: 'var(--panel)' }));
    return h('span', { class: 'graph', style: `width:${width}px` }, el);
  }

  function isRemote(name) {
    return !!state.snap && state.snap.branches.some((b) => b.remote && b.name === name);
  }

  function commitRow(commit, width) {
    const badges = [];
    if (commit.isHead) badges.push(h('span', { class: 'badge head', text: 'HEAD' }));
    for (const b of commit.branches) badges.push(h('span', { class: `badge${isRemote(b) ? ' remote' : ''}`, text: b }));
    for (const tag of commit.tags) badges.push(h('span', { class: 'badge tag', text: tag }));
    return h('li', { class: 'commit' },
      graph(commit, width),
      h('span', { class: 'subject' }, h('span', { text: commit.subject }), badges),
      h('span', { class: 'mono id', text: commit.shortId }),
      h('span', { class: 'author small', text: commit.author, title: commit.author }),
      h('span', { class: 'when small', text: when(commit.time) }));
  }

  function renderHistory() {
    const snap = state.snap;
    if (!snap) return;
    const selected = snap.branches.find((b) => b.name === state.selected);
    $('hist-meta').textContent = selected
      ? `${selected.name} · ${branchMeta(selected)}`
      : (snap.branch ? snap.branch : t('detached HEAD'));

    const switchButton = $('switch-btn');
    switchButton.hidden = !selected || selected.isHead;
    switchButton.disabled = !!state.busy;
    switchButton.textContent = selected ? t('Check out: {name}', { name: selected.name }) : t('Check out');

    $('pull-btn').disabled = !!state.busy || !snap.upstream;
    $('pull-btn').title = snap.upstream ? `${t('Pull')} (${keyText('pull')})` : t('This branch has no upstream');
    $('push-btn').disabled = !!state.busy || !snap.branch || !snap.hasRemote;

    const toggle = $('hist-toggle');
    const label = t(state.histClosed ? 'Expand history' : 'Collapse history');
    toggle.setAttribute('aria-label', label);
    toggle.title = label;
    toggle.setAttribute('aria-expanded', String(!state.histClosed));
    toggle.replaceChildren(icon(state.histClosed ? ICONS.up : ICONS.down, 14));
    $('history').classList.toggle('closed', state.histClosed);
    document.querySelector('.changes').classList.toggle('fill', state.histClosed);
    $('commit-wrap').hidden = state.histClosed;

    const width = laneX(graphWidth(snap.commits)) + 12;
    $('commit-list').replaceChildren(...(snap.commits.length
      ? snap.commits.map((c) => commitRow(c, width))
      : [h('li', { class: 'empty', text: t('This repository has no commits yet.') })]));
  }

  function renderAll() {
    const hasRepo = !!state.snap;
    $('welcome').hidden = hasRepo;
    $('work').hidden = !hasRepo;
    $('welcome-open').disabled = !!state.busy;
    $('welcome-recent').replaceChildren(...(state.recent.length ? [h('div', { class: 'menu-title', text: t('Recently opened') }), ...recentItems()] : []));
    renderHeader();
    renderMenus();
    renderBranches();
    renderFind();
    $('find-open').disabled = !state.snap;
    $('find-kbd').textContent = keyText('find').replace('+', ' ');
    $('find-open').title = `${t('Find remote branch…')} (${keyText('find')})`;
    $('fetch-btn').title = `${t('Fetch all')} (${keyText('fetch')})`;
    if ($('keys-dialog').hasAttribute('open')) renderKeys();
    renderChanges();
    renderHistory();
    renderTerminal();
    $('page-history').hidden = state.page !== 'history';
    $('page-rules').hidden = state.page !== 'rules';
    $('page-terminal').hidden = state.page !== 'terminal';
    for (const page of ['history', 'rules', 'terminal']) {
      const on = state.page === page;
      $(`nav-${page}`).className = `nav-item${on ? ' on' : ''}`;
      if (on) $(`nav-${page}`).setAttribute('aria-current', 'page');
      else $(`nav-${page}`).removeAttribute('aria-current');
    }
    renderRules();
  }

  // ---------- Terminal ----------
  // lazygit en een shell draaien aan de Rust-kant in een pseudo-terminal. Het scherm
  // toont de uitvoer met xterm.js en stuurt toetsaanslagen terug.

  const pendingData = new Map(); // uitvoer die binnenkomt voordat het nummer van de terminal bekend is
  const pendingExit = new Set();

  function termTheme() {
    return state.light
      ? { background: '#FBFBFC', foreground: '#15181E', cursor: '#15181E', selectionBackground: '#C9D6F2' }
      : { background: '#0B0D10', foreground: '#E8EAF0', cursor: '#E8EAF0', selectionBackground: '#33415C' };
  }

  function sessionById(id) {
    return Object.values(state.term.sessions).find((x) => x && x.id === id);
  }

  function decode(base64) {
    const raw = atob(base64);
    const bytes = new Uint8Array(raw.length);
    for (let i = 0; i < raw.length; i += 1) bytes[i] = raw.charCodeAt(i);
    return bytes;
  }

  function endSession(session) {
    if (session.dead) return;
    session.dead = true;
    session.term.write(`\r\n[${t('process ended')}]\r\n`);
    renderTerminal();
    quietRefresh();
  }

  function fitSession(session) {
    if (!session || session.dead || $('page-terminal').hidden) return;
    try {
      session.fit.fit();
    } catch (e) {
      // Passen kan pas als het paneel zichtbaar is; de volgende keer lukt het.
    }
  }

  async function ensureSession(tab) {
    let session = state.term.sessions[tab];
    if (session && !session.dead) {
      fitSession(session);
      session.term.focus();
      return;
    }
    if (session) session.term.dispose();
    const view = $(`term-${tab}`);
    view.replaceChildren();
    if (!window.Terminal || !window.FitAddon) {
      view.textContent = t('The terminal is not available in this window.');
      return;
    }
    const term = new window.Terminal({
      fontFamily: "'Cascadia Mono', Consolas, ui-monospace, Menlo, monospace",
      fontSize: 13, cursorBlink: true, theme: termTheme(),
    });
    const fit = new window.FitAddon.FitAddon();
    term.loadAddon(fit);
    term.open(view);
    session = { id: null, term, fit, dead: false };
    state.term.sessions[tab] = session;
    fitSession(session);
    try {
      session.id = await invoke('term_open', { path: state.repo, program: tab, cols: term.cols, rows: term.rows });
    } catch (e) {
      session.dead = true;
      term.write(`${noticeText(e)}\r\n`);
      note(noticeText(e), 'error');
      renderTerminal();
      return;
    }
    term.onData((data) => {
      if (!session.dead) invoke('term_write', { id: session.id, data }).catch(() => {});
    });
    term.onResize(({ cols, rows }) => {
      if (!session.dead) invoke('term_resize', { id: session.id, cols, rows }).catch(() => {});
    });
    // Pas nu de vroege uitvoer tonen: de terminal kan daarin een vraag stellen
    // (bijvoorbeeld waar de cursor staat) en het antwoord moet terug kunnen.
    for (const chunk of pendingData.get(session.id) || []) term.write(chunk);
    pendingData.delete(session.id);
    if (pendingExit.delete(session.id)) endSession(session);
    term.focus();
  }

  function showTerminal(tab) {
    if (!state.repo) return;
    state.page = 'terminal';
    state.term.tab = tab;
    renderAll();
    ensureSession(tab);
  }

  /// Wisselt van pagina. Wie de terminal verlaat, ziet daarna wat daar veranderd is.
  function showPage(page) {
    const leavingTerminal = state.page === 'terminal' && page !== 'terminal';
    state.page = page;
    renderAll();
    if (leavingTerminal) quietRefresh();
  }

  function closeTerminals() {
    for (const session of Object.values(state.term.sessions)) {
      if (!session) continue;
      if (session.id != null && !session.dead) invoke('term_close', { id: session.id }).catch(() => {});
      session.dead = true;
      session.term.dispose();
    }
    state.term.sessions = {};
    for (const tab of ['lazygit', 'shell']) $(`term-${tab}`).replaceChildren();
  }

  function renderTerminal() {
    const visible = state.page === 'terminal';
    for (const name of ['lazygit', 'shell']) {
      const on = visible && state.term.tab === name;
      $(`tab-${name}`).className = `tab mono${on ? ' on' : ''}`;
      $(`tab-${name}`).setAttribute('aria-pressed', String(on));
      $(`term-${name}`).hidden = state.term.tab !== name;
    }
    $('term-note').textContent = state.snap ? t('Runs in {folder}', { folder: state.snap.name }) : '';
    $('lazygit-btn').disabled = !state.snap;
  }

  // ---------- Regels ----------

  const STEP_TEXT = {
    up_to_date: 'Already up to date',
    would_fast_forward: 'Would fast-forward {count} commits',
    fast_forwarded: 'Fast-forwarded {count} commits',
    diverged: 'Stopped: diverged from the upstream',
    no_upstream: 'Skipped: no upstream',
    upstream_gone: 'Skipped: the upstream is gone',
    would_merge: 'Would merge {count} commits from the base',
    merged: 'Merged {count} commits from the base',
    conflict: 'Stopped: conflict in {n} files',
    dirty_worktree: 'Stopped: the working tree has changes',
    would_delete: 'Would delete',
    deleted: 'Deleted',
    not_merged: 'Kept: not merged into the base',
    is_current: 'Kept: this is the current branch',
    base_missing: 'Stopped: the base branch does not exist',
  };
  const stepText = (step) => t(STEP_TEXT[step.code] || step.code, { count: step.count, n: step.files.length });
  const stepClass = (step) => (step.blocked ? 'blocked' : step.changed || step.code.startsWith('would_') ? 'ok' : 'idle');
  const stepIcon = (cls) => icon(cls === 'blocked' ? ICONS.warn : cls === 'ok' ? ICONS.okCircle : ICONS.info, 15);

  function ruleSentence(rule) {
    const when = t(rule.trigger === 'after-fetch' ? 'After every fetch' : 'When I run it');
    const vars = { pattern: rule.pattern || '…', base: rule.base || '…' };
    const then = rule.action === 'fast-forward' ? t('fast-forward {pattern} to the upstream', vars)
      : rule.action === 'merge-base' ? t('merge {base} into {pattern}', vars)
        : t('delete {pattern} when merged into {base} and the upstream is gone', vars);
    return `${when}: ${then}.`;
  }

  function ruleStatus(rule) {
    const result = state.results[rule.id];
    if (!rule.enabled) return { cls: 'idle', text: t('Paused') };
    if (!result) return { cls: 'idle', text: t('Not run yet') };
    const count = (test) => plural(result.steps.filter(test).length, 'branch', 'branches');
    if (result.steps.some((x) => x.blocked)) return { cls: 'blocked', text: t('Stopped for {n}', { n: count((x) => x.blocked) }) };
    if (result.applied) {
      return result.steps.some((x) => x.changed) ? { cls: 'ok', text: t('Updated {n}', { n: count((x) => x.changed) }) } : { cls: 'idle', text: t('Nothing to do') };
    }
    const would = (x) => x.code.startsWith('would_');
    return result.steps.some(would) ? { cls: 'ok', text: t('Check: would update {n}', { n: count(would) }) } : { cls: 'idle', text: t('Check: nothing to do') };
  }

  const stoppedRules = () => state.rules.filter((r) => r.enabled && state.results[r.id] && state.results[r.id].steps.some((x) => x.blocked)).length;

  function setResult(id, steps, applied) {
    state.results[id] = { steps, applied, at: Math.floor(Date.now() / 1000) };
    prefs.set(`tak.results.${state.repo}`, state.results);
  }

  /// Haalt op de achtergrond op en draait de regels die daarop wachten. Een mislukte poging
  /// (bijvoorbeeld zonder netwerk) geeft geen melding; de volgende poging komt vanzelf.
  async function autoFetchTick() {
    if (!state.autoFetch || !state.repo || !state.snap || !state.snap.hasRemote || state.busy) return;
    if (Date.now() - state.lastFetch < state.autoFetch * 60000) return;
    state.lastFetch = Date.now();
    state.busy = t('Fetching');
    renderAll();
    try {
      await invoke('fetch', { path: state.repo });
      const ran = await runFetchRules();
      await refresh();
      if (ran.blocked) note(t('After an automatic fetch, rules stopped for {blocked}. See Rules.', { blocked: plural(ran.blocked, 'branch', 'branches') }), 'info');
      else if (ran.changed) note(t('Rules updated {changed} after an automatic fetch.', { changed: plural(ran.changed, 'branch', 'branches') }), 'ok');
    } catch (e) {
      // Stil: zie de toelichting hierboven.
    } finally {
      state.busy = null;
      renderAll();
    }
  }

  async function loadRules() {
    if (!state.repo) return;
    try {
      state.rules = (await invoke('rules_list', { path: state.repo })) || [];
    } catch (e) {
      state.rules = [];
      note(noticeText(e), 'error');
    }
  }

  function runRule(id, apply) {
    return act(t(apply ? 'Running rule' : 'Checking rule'), async () => {
      const steps = await invoke('rule_run', { path: state.repo, id, apply });
      setResult(id, steps, apply);
      state.ruleSel = id;
      if (apply) await refresh();
    });
  }

  /// Voert na het ophalen de regels uit die daarop wachten.
  async function runFetchRules() {
    const due = state.rules.filter((r) => r.enabled && r.trigger === 'after-fetch');
    const total = { count: due.length, changed: 0, blocked: 0 };
    for (const rule of due) {
      const steps = await invoke('rule_run', { path: state.repo, id: rule.id, apply: true });
      setResult(rule.id, steps, true);
      total.changed += steps.filter((x) => x.changed).length;
      total.blocked += steps.filter((x) => x.blocked).length;
    }
    return total;
  }

  function setRuleEnabled(rule, enabled) {
    return act(t(enabled ? 'Resume' : 'Pause'), async () => {
      await invoke('rule_save', { path: state.repo, rule: { ...rule, enabled } });
      await loadRules();
    });
  }

  function removeRule(rule) {
    return act(t('Remove rule {name}', rule), async () => {
      await invoke('rule_remove', { path: state.repo, id: rule.id });
      delete state.results[rule.id];
      prefs.set(`tak.results.${state.repo}`, state.results);
      if (state.ruleSel === rule.id) state.ruleSel = null;
      await loadRules();
    });
  }

  function formRule() {
    const name = $('r-name').value.trim();
    const action = $('r-action').value;
    // De korte naam volgt uit de naam; een bestaande krijgt een volgnummer.
    const slug = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 36);
    let id = slug;
    for (let n = 2; id && state.rules.some((r) => r.id === id); n += 1) id = `${slug}-${n}`;
    return {
      id, name, action, pattern: $('r-pattern').value.trim(),
      base: action === 'fast-forward' ? null : $('r-base').value.trim() || null,
      trigger: $('r-trigger').value, enabled: true,
    };
  }

  function renderRuleForm() {
    $('rule-form').hidden = !state.ruleForm;
    $('rule-new').setAttribute('aria-expanded', String(state.ruleForm));
    $('r-base-field').hidden = $('r-action').value === 'fast-forward';
    $('rule-preview').textContent = ruleSentence(formRule());
  }

  async function saveRule(event) {
    event.preventDefault();
    const rule = formRule();
    try {
      await invoke('rule_save', { path: state.repo, rule });
      state.ruleForm = false;
      $('r-name').value = '';
      $('rule-form-note').textContent = '';
      await loadRules();
      state.ruleSel = rule.id;
      renderAll();
      note(t('Rule {name} was saved.', rule), 'ok');
    } catch (e) {
      $('rule-form-note').textContent = noticeText(e);
    }
  }

  function ruleRow(rule) {
    const status = ruleStatus(rule);
    const selected = rule.id === state.ruleSel;
    const removeLabel = t('Remove rule {name}', rule);
    return h('div', { class: `rule${selected ? ' selected' : ''}` },
      h('button', { type: 'button', class: 'rule-main', 'aria-pressed': String(selected), onclick: () => { state.ruleSel = rule.id; renderRules(); } },
        h('span', { class: 'strong', text: rule.name }),
        h('span', { class: 'small muted', text: ruleSentence(rule) }),
        h('span', { class: `rule-status ${status.cls}` }, stepIcon(status.cls), h('span', { text: status.text }))),
      h('button', { type: 'button', class: 'btn', disabled: !!state.busy, onclick: () => runRule(rule.id, false) }, t('Check')),
      h('button', { type: 'button', class: 'btn', disabled: !!state.busy || !rule.enabled, onclick: () => runRule(rule.id, true) }, t('Run')),
      h('button', { type: 'button', class: 'btn', disabled: !!state.busy, onclick: () => setRuleEnabled(rule, !rule.enabled) }, t(rule.enabled ? 'Pause' : 'Resume')),
      h('button', { type: 'button', class: 'btn icon', 'aria-label': removeLabel, title: removeLabel, disabled: !!state.busy, onclick: () => removeRule(rule) }, icon(ICONS.trash)));
  }

  function renderRules() {
    const stopped = stoppedRules();
    const badge = $('nav-rules-badge');
    badge.hidden = !stopped;
    badge.textContent = t('{n} stopped', { n: stopped });
    $('rules-summary').textContent = t('{rules} · {stopped} stopped', { rules: plural(state.rules.length, 'rule', 'rules'), stopped });
    $('rule-list').replaceChildren(...(state.rules.length
      ? state.rules.map(ruleRow)
      : [h('div', { class: 'empty', text: t('No rules yet. Add one with "New rule".') })]));
    renderRuleForm();

    const rule = state.rules.find((r) => r.id === state.ruleSel);
    const result = rule && state.results[rule.id];
    $('rule-result').hidden = !result;
    if (!result) return;
    $('rule-lazygit').hidden = !result.steps.some((x) => x.code === 'conflict');
    $('rule-result-kind').textContent = `${t(result.applied ? 'Result' : 'Check (nothing was changed)')}${result.at ? ` · ${t('last run {time}', { time: when(result.at) })}` : ''}`;
    $('rule-result-title').textContent = rule.name;
    $('rule-steps').replaceChildren(...(result.steps.length ? result.steps.map((step) => {
      const cls = stepClass(step);
      return h('div', { class: `stepline ${cls}` }, stepIcon(cls),
        h('div', { class: 'col tight' },
          h('span', { class: 'mono', text: step.branch }),
          h('span', { text: stepText(step) }),
          step.files.length ? h('ul', { class: 'mono' }, step.files.map((file) => h('li', { text: file }))) : null));
    }) : [h('div', { class: 'empty', text: t('No branches match this rule.') })]));
  }

  // ---------- Accounts beheren ----------

  async function renderAccountDialog() {
    let accounts = [];
    try {
      accounts = await invoke('list_accounts');
    } catch (e) {
      $('acc-form-note').textContent = noticeText(e);
    }
    $('acc-existing').replaceChildren(...(accounts.length ? accounts.map((a) =>
      h('div', { class: 'item' },
        h('span', { class: `dot ${a.provider}`, 'aria-hidden': 'true' }),
        h('span', { class: 'col' },
          h('span', { class: 'strong', text: `${a.id} · ${providerName(a.provider)}` }),
          h('span', { class: 'small muted', text: `${a.name} <${a.email}>${a.sshKey ? ` · ${t('key: {key}', { key: a.sshKey })}` : ''}` })),
        h('button', { type: 'button', class: 'btn', onclick: () => fillAccountForm(a) }, t('Change')),
        h('button', { type: 'button', class: 'btn icon', 'aria-label': t('Remove account {id}', a), title: t('Remove account {id}', a), onclick: () => removeAccount(a.id) }, icon(ICONS.trash))))
      : [h('div', { class: 'empty', text: t('No accounts yet.') })]));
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
      $('acc-form-note').textContent = t('Account {id} was removed.', { id });
      await renderAccountDialog();
      await refresh();
      renderAll();
    } catch (e) {
      $('acc-form-note').textContent = noticeText(e);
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
        ? t('Saved. Note: {warnings}', { warnings: warnings.map(noticeText).join(' ') })
        : t('Account {id} was saved.', { id: account.id.trim() });
      $('acc-form').reset();
      await renderAccountDialog();
      await refresh();
      renderAll();
    } catch (e) {
      $('acc-form-note').textContent = noticeText(e);
    }
  }

  // ---------- Instellingen ----------

  function setTheme(light) {
    state.light = light;
    prefs.set('tak.theme', light ? 'light' : 'dark');
    $('s-theme').value = light ? 'light' : 'dark';
    for (const session of Object.values(state.term.sessions)) {
      if (session) session.term.options.theme = termTheme();
    }
    renderHeader();
  }

  function setLanguage(lang) {
    state.lang = lang === 'nl' ? 'nl' : 'en';
    prefs.set('tak.lang', state.lang);
    $('s-lang').value = state.lang;
    applyLanguage();
    renderAll();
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
  $('theme-btn').addEventListener('click', () => setTheme(!state.light));
  $('settings-btn').addEventListener('click', () => $('settings-dialog').showModal());
  $('settings-close').addEventListener('click', () => $('settings-dialog').close());
  $('s-lang').addEventListener('change', () => setLanguage($('s-lang').value));
  $('s-theme').addEventListener('change', () => setTheme($('s-theme').value === 'light'));
  $('hist-toggle').addEventListener('click', () => {
    state.histClosed = !state.histClosed;
    renderHistory();
  });
  $('lazygit-btn').addEventListener('click', () => showTerminal('lazygit'));
  $('find-open').addEventListener('click', openFind);
  $('find-close').addEventListener('click', () => $('find-dialog').close());
  $('find-fetch').addEventListener('click', fetchAll);
  $('find-input').addEventListener('input', () => {
    state.find = { query: $('find-input').value, index: 0 };
    renderFind();
  });
  $('find-input').addEventListener('keydown', findKey);

  // De rand tussen de branchlijst en de rest is te verslepen; met de pijltjestoetsen kan het ook.
  const resizer = $('side-resize');
  let drag = null;
  resizer.addEventListener('pointerdown', (event) => {
    drag = { x: event.clientX, width: state.sideWidth };
    if (resizer.setPointerCapture) resizer.setPointerCapture(event.pointerId);
    resizer.classList.add('on');
    event.preventDefault();
  });
  resizer.addEventListener('pointermove', (event) => {
    if (drag) setSideWidth(drag.width + event.clientX - drag.x, false);
  });
  const endDrag = () => {
    if (!drag) return;
    drag = null;
    resizer.classList.remove('on');
    setSideWidth(state.sideWidth);
  };
  resizer.addEventListener('pointerup', endDrag);
  resizer.addEventListener('pointercancel', endDrag);
  resizer.addEventListener('dblclick', () => setSideWidth(280));
  resizer.addEventListener('keydown', (event) => {
    const step = { ArrowLeft: -16, ArrowRight: 16 }[event.key];
    if (step) setSideWidth(state.sideWidth + step);
    else if (event.key === 'Home') setSideWidth(SIDE_MIN);
    else if (event.key === 'End') setSideWidth(SIDE_MAX);
    else return;
    event.preventDefault();
  });
  $('tab-lazygit').addEventListener('click', () => showTerminal('lazygit'));
  $('tab-shell').addEventListener('click', () => showTerminal('shell'));
  // De focus verlaat de terminal: wat daar gedaan is, moet in de rest van het scherm te zien zijn.
  $('term-body').addEventListener('focusout', () => setTimeout(quietRefresh, 300));
  $('nav-history').addEventListener('click', () => showPage('history'));
  $('nav-rules').addEventListener('click', () => showPage('rules'));
  $('nav-terminal').addEventListener('click', () => showTerminal(state.term.tab));
  $('rule-lazygit').addEventListener('click', () => showTerminal('lazygit'));
  $('s-autofetch').addEventListener('change', () => {
    state.autoFetch = Number($('s-autofetch').value) || 0;
    state.lastFetch = Date.now();
    prefs.set('tak.autoFetch', state.autoFetch);
  });
  // Eens per minuut kijken of het tijd is om op te halen. De gebeurtenis maakt het testbaar.
  window.addEventListener('tak:tick', autoFetchTick);
  setInterval(() => window.dispatchEvent(new window.Event('tak:tick')), 60000);
  $('rule-new').addEventListener('click', () => { state.ruleForm = !state.ruleForm; renderRuleForm(); if (state.ruleForm) $('r-name').focus(); });
  $('rule-cancel').addEventListener('click', () => { state.ruleForm = false; renderRuleForm(); });
  $('rule-form').addEventListener('submit', saveRule);
  $('rule-form').addEventListener('input', renderRuleForm);
  document.addEventListener('keydown', shortcut);
  $('keys-btn').addEventListener('click', openKeys);
  $('keys-close').addEventListener('click', () => $('keys-dialog').close());
  // Terug in het venster: opnieuw lezen, want er kan buiten Tak iets veranderd zijn.
  window.addEventListener('focus', quietRefresh);
  if (window.ResizeObserver) {
    new ResizeObserver(() => fitSession(state.term.sessions[state.term.tab])).observe($('term-body'));
  }

  const events = window.__TAURI__.event;
  if (events && events.listen) {
    events.listen('term-data', (event) => {
      const { id, data } = event.payload;
      const bytes = decode(data);
      const session = sessionById(id);
      if (session) session.term.write(bytes);
      else pendingData.set(id, [...(pendingData.get(id) || []), bytes]);
    });
    events.listen('term-exit', (event) => {
      const session = sessionById(event.payload.id);
      if (session) endSession(session);
      else pendingExit.add(event.payload.id);
    });
  }

  $('push-after').checked = prefs.get('tak.pushAfter', false);
  $('s-lang').value = state.lang;
  $('s-theme').value = state.light ? 'light' : 'dark';
  $('s-autofetch').value = String(state.autoFetch);
  setSideWidth(state.sideWidth, false);
  applyLanguage();
  renderAll();
  const last = prefs.get('tak.repo', null);
  if (last) openRepo(last);
})();
