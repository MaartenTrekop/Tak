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
  Object.assign(NOTICES.en, {
    gh_not_github: 'The remote of this repository is not on GitHub.',
    gh_no_account: 'Link an account to this repository first.',
    gh_no_token: 'Add a GitHub token for this account first.',
    gh_token_format: 'This does not look like a GitHub token. Paste it without spaces or line breaks.',
    gh_unauthorized: 'GitHub did not accept the token. It may have expired or been revoked.',
    gh_forbidden: 'The token may not do this: {arg}. Give it Actions: read and write, and Contents: read.',
    gh_rate_limited: 'Too many requests to GitHub for now. Tak waits and tries again later.',
    gh_not_found: 'GitHub cannot find this with the token. Check that the token has access to this repository.',
    gh_failed: 'GitHub refused: {arg}',
    gh_network: 'Could not reach GitHub: {arg}',
    gh_parse: 'GitHub sent an answer Tak could not read: {arg}',
    gh_bad_link: 'That is not a link to github.com.',
    open_failed: 'Could not open the browser.',
    secret_store: 'The secret store of this computer is not available: {arg}',
  });
  Object.assign(NOTICES.nl, {
    gh_not_github: 'De remote van deze repository staat niet op GitHub.',
    gh_no_account: 'Koppel eerst een account aan deze repository.',
    gh_no_token: 'Voeg eerst een GitHub-token toe voor dit account.',
    gh_token_format: 'Dit lijkt geen GitHub-token. Plak het zonder spaties of regeleinden.',
    gh_unauthorized: 'GitHub accepteert het token niet. Misschien is het verlopen of ingetrokken.',
    gh_forbidden: 'Het token mag dit niet: {arg}. Geef het Actions: lezen en schrijven, en Contents: lezen.',
    gh_rate_limited: 'Even te veel verzoeken aan GitHub. Tak wacht en probeert het later opnieuw.',
    gh_not_found: 'GitHub vindt dit niet met dit token. Controleer of het token toegang heeft tot deze repository.',
    gh_failed: 'GitHub weigerde: {arg}',
    gh_network: 'GitHub is niet bereikbaar: {arg}',
    gh_parse: 'GitHub stuurde een antwoord dat Tak niet kon lezen: {arg}',
    gh_bad_link: 'Dat is geen link naar github.com.',
    open_failed: 'De browser kon niet geopend worden.',
    secret_store: 'De geheimenopslag van deze computer is niet beschikbaar: {arg}',
  });
  Object.assign(NL, {
    'Pipelines': 'Pipelines',
    'Loading…': 'Laden…',
    'Pipelines work for repositories on GitHub. The remote of this repository is somewhere else.': 'Pipelines werken voor repositories op GitHub. De remote van deze repository staat ergens anders.',
    'Link an account to this repository first. The token belongs to that account.': 'Koppel eerst een account aan deze repository. Het token hoort bij dat account.',
    'Choose account': 'Account kiezen',
    'Windows Credential Manager': 'Windows Referentiebeheer',
    'the macOS Keychain': 'de macOS-sleutelhanger',
    'the Secret Service of your desktop': 'de Secret Service van je bureaublad',
    'Connect {repo}': '{repo} koppelen',
    'To watch and start workflows, Tak needs a GitHub token for account {account}. Tak keeps it in {store} and never shows it again.': 'Om workflows te volgen en te starten heeft Tak een GitHub-token nodig voor account {account}. Tak bewaart het in {store} en toont het nooit meer.',
    'Create a fine-grained token with access to {repo}.': 'Maak een fine-grained token met toegang tot {repo}.',
    'Open GitHub': 'GitHub openen',
    'Give it these repository permissions: Actions: read and write. Contents: read.': 'Geef het deze rechten op de repository: Actions: lezen en schrijven. Contents: lezen.',
    'Paste it below. A classic token works too; it needs the repo scope.': 'Plak het hieronder. Een klassiek token werkt ook; dat heeft de scope repo nodig.',
    'GitHub token': 'GitHub-token',
    'Save token': 'Token opslaan',
    'Checking the token': 'Token controleren',
    'Token saved for {account}. GitHub knows it as {login}.': 'Token opgeslagen voor {account}. GitHub kent het als {login}.',
    'Removing the token': 'Token verwijderen',
    'The token of {account} was removed from this computer.': 'Het token van {account} is van deze computer verwijderd.',
    'Remove token': 'Token verwijderen',
    'Remove the token? Click again': 'Token verwijderen? Klik nog eens',
    'Replace token': 'Token vervangen',
    'Try again': 'Opnieuw proberen',
    'GitHub Actions via account {account}': 'GitHub Actions via account {account}',
    'updated {time}': 'bijgewerkt om {time}',
    'Which runs': 'Welke runs',
    'This branch': 'Deze branch',
    'Current branch': 'Huidige branch',
    'All branches': 'Alle branches',
    'Refresh': 'Verversen',
    'Start workflow': 'Workflow starten',
    'Loading runs…': 'Runs laden…',
    'No runs on this branch yet.': 'Nog geen runs op deze branch.',
    'No runs yet.': 'Nog geen runs.',
    'Running · {time}': 'Bezig · {time}',
    'Queued': 'In de wachtrij',
    'Waiting': 'Wacht',
    'Succeeded': 'Geslaagd',
    'Failed': 'Mislukt',
    'Timed out': 'Te lang bezig',
    'Cancelled': 'Geannuleerd',
    'Skipped': 'Overgeslagen',
    'Could not start': 'Kon niet starten',
    'Needs approval': 'Wacht op goedkeuring',
    'push': 'push',
    'pull request': 'pull request',
    'started by hand': 'met de hand gestart',
    'scheduled': 'volgens schema',
    'release': 'release',
    'Cancel run': 'Run annuleren',
    'Re-run failed jobs': 'Mislukte jobs opnieuw',
    'Re-run all jobs': 'Alles opnieuw',
    'Open on GitHub': 'Openen op GitHub',
    'Jobs': 'Jobs',
    'This run has no jobs yet.': 'Deze run heeft nog geen jobs.',
    'The log appears here when the job has finished. Until then, these are its steps.': 'Het log verschijnt hier als de job klaar is. Tot die tijd zie je de stappen.',
    'Loading the log…': 'Log laden…',
    'Log of {job}': 'Log van {job}',
    'Only the last lines are shown.': 'Alleen de laatste regels staan hier.',
    'Starting again': 'Opnieuw starten',
    'The failed jobs of #{n} run again.': 'De mislukte jobs van #{n} draaien opnieuw.',
    '#{n} runs again.': '#{n} draait opnieuw.',
    'Cancelling': 'Annuleren',
    '#{n} is being cancelled.': '#{n} wordt geannuleerd.',
    'Loading workflows…': 'Workflows laden…',
    'This repository has no active workflows.': 'Deze repository heeft geen actieve workflows.',
    'Reading the workflow…': 'Workflow lezen…',
    'This workflow cannot be started by hand. Add workflow_dispatch to its triggers on this branch.': 'Deze workflow kan niet met de hand starten. Zet workflow_dispatch bij zijn triggers op deze branch.',
    'This workflow has no input fields.': 'Deze workflow heeft geen invoervelden.',
    'Workflow': 'Workflow',
    'Branch': 'Branch',
    'Start': 'Starten',
    'Fill in: {fields}': 'Vul in: {fields}',
    'Starting {workflow}': '{workflow} starten',
    '{workflow} started on {branch}. It appears in the list in a few seconds.': '{workflow} gestart op {branch}. Over een paar seconden staat hij in de lijst.',
    '{n} failed run': '{n} mislukte run',
    '{n} failed runs': '{n} mislukte runs',
  });
  Object.assign(NOTICES.en, {
    clone_name: 'This folder name cannot be used: {arg}. Use letters, digits, dots, dashes and underscores.',
    clone_target: 'Something already exists at {arg}. Choose another name or folder.',
    clone_url: 'Only https and ssh addresses can be cloned.',
    clone_parent: 'Choose an existing folder to clone into.',
    clone_github_only: 'Listing repositories works for GitHub accounts.',
  });
  Object.assign(NOTICES.nl, {
    clone_name: 'Deze mapnaam kan niet: {arg}. Gebruik letters, cijfers, punten, streepjes en liggende streepjes.',
    clone_target: 'Op {arg} staat al iets. Kies een andere naam of map.',
    clone_url: 'Alleen https- en ssh-adressen kunnen gekloond worden.',
    clone_parent: 'Kies een bestaande map om in te klonen.',
    clone_github_only: 'Repositories opvragen werkt voor GitHub-accounts.',
  });
  Object.assign(NL, {
    'Clone…': 'Klonen…',
    'Clone a repository': 'Repository klonen',
    'Account': 'Account',
    'Name or description': 'Naam of omschrijving',
    'Add an account first via "Manage accounts".': 'Voeg eerst een account toe via "Accounts beheren".',
    'Listing repositories works for GitHub accounts. For {provider}, clone with git in the terminal for now.': 'Repositories opvragen werkt voor GitHub-accounts. Kloon voor {provider} voorlopig met git in de terminal.',
    'Loading repositories…': 'Repositories laden…',
    'To list the repositories of {account}, Tak needs a GitHub token for it. It is the same token as for Pipelines; Tak keeps it in the secret store of this computer.': 'Om de repositories van {account} te tonen heeft Tak er een GitHub-token voor nodig. Het is hetzelfde token als voor Pipelines; Tak bewaart het in de geheimenopslag van deze computer.',
    'Give it at least read access to Metadata. For Pipelines too: Actions read and write, Contents read.': 'Geef het minstens leesrecht op Metadata. Voor Pipelines ook: Actions lezen en schrijven, Contents lezen.',
    '{n} of {m} repositories': '{n} van {m} repositories',
    'Repositories': 'Repositories',
    'private': 'privé',
    'public': 'openbaar',
    'fork': 'fork',
    'archived': 'gearchiveerd',
    'No repository matches.': 'Geen repository gevonden.',
    'Folder': 'Map',
    'No folder chosen': 'Geen map gekozen',
    'Choose folder…': 'Map kiezen…',
    'Folder name': 'Mapnaam',
    'Clones into {path}': 'Wordt gekloond naar {path}',
    'Over SSH with the key of {account}.': 'Via SSH met de sleutel van {account}.',
    'Over HTTPS with the credential manager of Git.': 'Via HTTPS met de credential manager van Git.',
    'Clone': 'Klonen',
    'Cloning {name}': '{name} klonen',
    '{repo} is cloned and linked to {account}.': '{repo} is gekloond en gekoppeld aan {account}.',
    '{repo} is cloned and linked to {account}. Note: {warnings}': '{repo} is gekloond en gekoppeld aan {account}. Let op: {warnings}',
  });
  Object.assign(NOTICES.en, {
    bad_commit: 'Not a commit: {arg}',
    bad_path: 'Not a path inside this repository: {arg}',
    bad_query: 'Type something to search for (up to 200 characters).',
  });
  Object.assign(NOTICES.nl, {
    bad_commit: 'Geen commit: {arg}',
    bad_path: 'Geen pad binnen deze repository: {arg}',
    bad_query: 'Typ iets om naar te zoeken (hooguit 200 tekens).',
  });
  Object.assign(NL, {
    'Search the history': 'Zoeken in de historie',
    'Search messages, authors or files': 'Zoek in berichten, auteurs of bestanden',
    'Search in': 'Zoeken in',
    'Everything': 'Alles',
    'Message': 'Bericht',
    'Author': 'Auteur',
    'File': 'Bestand',
    'Which branches': 'Welke branches',
    'Current branch only': 'Alleen de huidige branch',
    'Clear search': 'Zoeken wissen',
    'Searching…': 'Zoeken…',
    '{n} commit found': '{n} commit gevonden',
    '{n} commits found': '{n} commits gevonden',
    'Nothing found.': 'Niets gevonden.',
    'No commit matches this search.': 'Geen commit past bij deze zoekopdracht.',
    'Open commit details': 'Commitdetails openen',
    'Newer commit': 'Nieuwere commit',
    'Older commit': 'Oudere commit',
    'Date': 'Datum',
    'Committed by': 'Gecommit door',
    'Parent': 'Ouder',
    'Parents': 'Ouders',
    'Open parent {id}': 'Ouder {id} openen',
    'none (first commit)': 'geen (eerste commit)',
    'Copy commit id': 'Commit-id kopiëren',
    'Copy': 'Kopiëren',
    'Copied.': 'Gekopieerd.',
    'Could not copy.': 'Kopiëren lukte niet.',
    '{n} file · +{a} −{d}': '{n} bestand · +{a} −{d}',
    '{n} files · +{a} −{d}': '{n} bestanden · +{a} −{d}',
    'Changes compared with the first parent: what this merge brought in.': 'Wijzigingen ten opzichte van de eerste ouder: wat deze merge binnenhaalde.',
    'Changed files': 'Gewijzigde bestanden',
    'This commit changes no files.': 'Deze commit verandert geen bestanden.',
    'Changes': 'Wijzigingen',
    'from {path}': 'was {path}',
    'binary': 'binair',
    'History and blame': 'Historie en blame',
    'History and blame of {path}': 'Historie en blame van {path}',
    'No commits change this file yet.': 'Nog geen commits veranderen dit bestand.',
    'as {path}': 'als {path}',
    'Commits that changed this file': 'Commits die dit bestand veranderden',
    'Open commit': 'Commit openen',
    'Changes in this commit': 'Wijzigingen in deze commit',
    'Not committed yet': 'Nog niet gecommit',
    'Per line, the commit that last changed it. The stronger the bar, the more recent. Click a commit to open it.': 'Per regel de commit die hem het laatst veranderde. Hoe sterker de streep, hoe recenter. Klik op een commit om hem te openen.',
    'Blame of {path}': 'Blame van {path}',
    'Only the first lines are shown.': 'Alleen de eerste regels staan hier.',
    'View': 'Weergave',
    'Commit id': 'Commit-id',
    'Commit details': 'Commitdetails',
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
    page: 'history', // 'history', 'rules', 'terminal' of 'pipelines'
    focused: true, // heeft het venster de focus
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
    clock: ['c:12,12,9', 'M12 7v5l3 2'],
    copy: ['M9 9h11v11H9z', 'M5 15H4V4h11v1'],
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
        if (['terminal', 'commit', 'file'].includes(state.page)) state.page = 'history';
        plReset();
        resetInspect();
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
      plCheckQuietly();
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
      plCheckQuietly();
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
    fetchButton.title = snap && !snap.hasRemote ? t('This repository has no remote') : `${t('Fetch all')} (${keyText('fetch')})`;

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
    { id: 'search', action: 'Search the history', ...PC('Ctrl', 'F') },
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
  /// De toetsen van een sneltoets als tekst, voor een knop of tooltip.
  function keyText(id, system = PLATFORM) {
    const keys = SHORTCUTS.find((s) => s.id === id)[system === 'mac' ? 'mac' : 'pc'];
    return system === 'mac' ? keys.join('') : keys.join('+');
  }

  /// De toetsen van dit systeem; Tak herkent zelf of het Windows, macOS of Linux is.
  function keyCell(row) {
    if (row.mouse) return h('td', { class: 'muted', text: t(row.mouse) });
    const mac = PLATFORM === 'mac';
    const keys = row[mac ? 'mac' : 'pc'];
    // Pijltjes zijn twee losse toetsen, geen combinatie.
    const apart = keys.length === 2 && !['Ctrl', 'Shift', '⌘', '⇧'].includes(keys[0]);
    return h('td', {}, keys.map((k, i) => [i ? h('span', { class: 'muted', text: apart ? ' / ' : mac ? '' : '+' }) : null, h('kbd', { class: 'key', text: k })]).flat());
  }

  function renderKeys() {
    const rows = SHORTCUTS.map((row) => (row.section
      ? h('tr', { class: 'keys-section' }, h('th', { scope: 'colgroup', colspan: 2, text: t(row.section) }))
      : h('tr', {}, h('th', { scope: 'row', text: t(row.action) }), keyCell(row))));
    $('keys-table').replaceChildren(h('tbody', {}, rows));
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
    else if (mod && !event.shiftKey && !event.altKey && key === 'f') {
      run = () => {
        if (!state.snap) return;
        if (state.page !== 'history') showPage('history');
        if (state.histClosed) { state.histClosed = false; renderHistory(); }
        $('hist-q').focus();
        $('hist-q').select();
      };
    }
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
    $('preview').replaceChildren(...(state.file ? diffNodes(diff) : [h('div', { class: 'empty muted', text: t('Select a file to see its changes.') })]));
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
    return h('li', {},
      h('button', { type: 'button', class: 'commit', title: t('Open commit details'), onclick: () => openCommit(commit.id) },
        graph(commit, width),
        h('span', { class: 'subject' }, h('span', { text: commit.subject }), badges),
        h('span', { class: 'mono id', text: commit.shortId }),
        h('span', { class: 'author small', text: commit.author, title: commit.author }),
        h('span', { class: 'when small', text: when(commit.time) })));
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
    $('hist-tools').hidden = state.histClosed;

    const list = historyList();
    const searching = !!insp.search.results;
    $('hist-found').textContent = searchMeta();
    $('hist-clear').hidden = !insp.search.query;
    const width = laneX(graphWidth(list)) + 12;
    $('commit-list').replaceChildren(...(list.length
      ? list.map((c) => commitRow(c, width))
      : [h('li', { class: 'empty', text: searching ? t('No commit matches this search.') : t('This repository has no commits yet.') })]));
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
    if ($('keys-dialog').hasAttribute('open')) renderKeys();
    renderChanges();
    renderHistory();
    renderTerminal();
    $('page-history').hidden = state.page !== 'history';
    $('page-rules').hidden = state.page !== 'rules';
    $('page-terminal').hidden = state.page !== 'terminal';
    $('page-pipelines').hidden = state.page !== 'pipelines';
    $('page-commit').hidden = state.page !== 'commit';
    $('page-file').hidden = state.page !== 'file';
    for (const page of ['history', 'rules', 'terminal', 'pipelines']) {
      // Commitdetails en bestand horen bij de historie.
      const on = state.page === page || (page === 'history' && ['commit', 'file'].includes(state.page));
      $(`nav-${page}`).className = `nav-item${on ? ' on' : ''}`;
      if (on) $(`nav-${page}`).setAttribute('aria-current', 'page');
      else $(`nav-${page}`).removeAttribute('aria-current');
    }
    renderRules();
    renderPipelines();
    renderNavBadges();
    renderClone();
    renderCommit();
    renderFile();
    $('welcome-clone').disabled = !!state.busy;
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
    if (page !== 'pipelines') clearTimeout(pl.timer);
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
      plCheckQuietly();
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

  // ---------- Pipelines ----------
  // GitHub Actions van de open repository. Het token staat aan de Rust-kant in de
  // geheimenopslag van het systeem; het scherm weet alleen óf er een token is.
  // Verversen gaat rustig: alleen als de pagina open is en het venster de focus heeft,
  // elke 30 seconden zolang er iets loopt en anders elke 2 minuten.

  const PL_ACTIVE_MS = 30000;
  const PL_IDLE_MS = 120000;
  const PL_LIMITED_MS = 600000;

  const pl = {
    info: null, // { repo, accountId, hasToken }
    runs: [],
    scope: 'branch', // 'branch' of 'all'
    runId: null,
    jobs: [],
    jobId: null,
    logs: {}, // job-id -> log van een afgeronde job
    error: null,
    loading: false,
    loaded: 0, // tijdstip van de laatste geslaagde lading
    timer: null,
    limited: false, // GitHub meldde dat het tegoed op is
    form: null, // { workflows, workflow, branch, inputs, values, loading }
    confirmRemove: false,
    failed: 0, // mislukte runs op de huidige branch, voor het menu
  };

  const RUN_DONE_BAD = ['failure', 'timed_out', 'startup_failure', 'action_required'];

  function runTone(item) {
    if (item.status !== 'completed') return item.status === 'in_progress' ? 'running' : 'waiting';
    if (item.conclusion === 'success') return 'ok';
    if (RUN_DONE_BAD.includes(item.conclusion)) return 'bad';
    return 'muted';
  }

  function duration(from, to) {
    const a = Date.parse(from);
    const b = to ? Date.parse(to) : Date.now();
    if (!a || !b || b < a) return '';
    const s = Math.round((b - a) / 1000);
    const h = Math.floor(s / 3600);
    const m = Math.floor((s % 3600) / 60);
    const sec = String(s % 60).padStart(2, '0');
    return h ? `${h}:${String(m).padStart(2, '0')}:${sec}` : `${m}:${sec}`;
  }

  function runStateText(run) {
    const tone = runTone(run);
    if (tone === 'running') return t('Running · {time}', { time: duration(run.startedAt) });
    if (tone === 'waiting') return run.status === 'queued' ? t('Queued') : t('Waiting');
    return {
      success: t('Succeeded'), failure: t('Failed'), timed_out: t('Timed out'), cancelled: t('Cancelled'),
      skipped: t('Skipped'), startup_failure: t('Could not start'), action_required: t('Needs approval'),
    }[run.conclusion] || run.conclusion || '';
  }

  function eventText(event) {
    return {
      push: t('push'), pull_request: t('pull request'), workflow_dispatch: t('started by hand'),
      schedule: t('scheduled'), release: t('release'),
    }[event] || event;
  }

  // Alleen verversen als de pagina open is en het venster de focus heeft.
  const plVisible = () => state.page === 'pipelines' && !document.hidden && state.focused;

  function plSchedule() {
    clearTimeout(pl.timer);
    pl.timer = null;
    if (!plVisible() || !pl.info || !pl.info.hasToken) return;
    const busy = pl.runs.some((r) => r.status !== 'completed');
    pl.nextDelay = pl.limited ? PL_LIMITED_MS : busy ? PL_ACTIVE_MS : PL_IDLE_MS;
    pl.timer = setTimeout(() => window.dispatchEvent(new window.Event('tak:pl-tick')), pl.nextDelay);
    $('pl-runs').dataset.refreshMs = String(pl.nextDelay);
  }

  /// Telt de workflows waarvan de laatste run op de huidige branch mislukt is.
  function plCountFailed(runs) {
    const branch = state.snap && state.snap.branch;
    const latest = new Map();
    for (const run of runs) {
      if (run.branch !== branch || latest.has(run.workflowId)) continue;
      latest.set(run.workflowId, run);
    }
    return [...latest.values()].filter((r) => runTone(r) === 'bad').length;
  }

  async function plLoadInfo() {
    if (!state.repo) return;
    try {
      pl.info = await invoke('pipelines_info', { path: state.repo });
    } catch (e) {
      pl.info = null;
      pl.error = e;
    }
  }

  /// Haalt de runs (en van de gekozen run de jobs) op. `quiet`: geen laadtekst.
  async function plLoad(quiet = false) {
    if (!state.repo || !pl.info || !pl.info.repo || !pl.info.hasToken || pl.loading) return;
    pl.loading = true;
    if (!quiet) renderPipelines();
    try {
      const branch = pl.scope === 'branch' ? (state.snap && state.snap.branch) || null : null;
      const runs = await invoke('pipelines_runs', { path: state.repo, branch });
      pl.runs = runs;
      pl.error = null;
      pl.limited = false;
      pl.loaded = Date.now();
      if (pl.scope === 'branch' || !branch) pl.failed = plCountFailed(runs);
      if (!runs.some((r) => r.id === pl.runId)) {
        const pick = runs.find((r) => runTone(r) === 'bad') || runs[0];
        pl.runId = pick ? pick.id : null;
        pl.jobId = null;
      }
      await plLoadJobs();
    } catch (e) {
      pl.error = e;
      if (e && e.code === 'gh_rate_limited') pl.limited = true;
    } finally {
      pl.loading = false;
      renderPipelines();
      renderNavBadges();
      plSchedule();
    }
  }

  async function plLoadJobs() {
    if (!pl.runId) {
      pl.jobs = [];
      return;
    }
    const run = pl.runs.find((r) => r.id === pl.runId);
    // Een afgeronde run verandert niet meer; zijn jobs hoeven niet opnieuw.
    if (pl.jobs.length && pl.jobs.runId === pl.runId && run && run.status === 'completed' && pl.jobs.done) return;
    const jobs = await invoke('pipelines_jobs', { path: state.repo, run: pl.runId });
    jobs.runId = pl.runId;
    jobs.done = !!run && run.status === 'completed';
    pl.jobs = jobs;
    if (!jobs.some((j) => j.id === pl.jobId)) {
      const pick = jobs.find((j) => RUN_DONE_BAD.includes(j.conclusion)) || jobs.find((j) => j.status === 'in_progress') || jobs[0];
      pl.jobId = pick ? pick.id : null;
    }
    await plLoadLog();
  }

  async function plLoadLog() {
    const job = pl.jobs.find((j) => j.id === pl.jobId);
    if (!job || job.status !== 'completed' || pl.logs[job.id]) return;
    try {
      pl.logs[job.id] = await invoke('pipelines_log', { path: state.repo, job: job.id });
    } catch (e) {
      pl.logs[job.id] = { error: e };
    }
  }

  async function plPickRun(id) {
    pl.runId = id;
    pl.jobId = null;
    pl.jobs = [];
    renderPipelines();
    try {
      await plLoadJobs();
    } catch (e) {
      pl.error = e;
    }
    renderPipelines();
  }

  async function plPickJob(id) {
    pl.jobId = id;
    renderPipelines();
    await plLoadLog();
    renderPipelines();
  }

  function plAct(label, fn, done) {
    return act(label, async () => {
      await fn();
      note(done, 'ok');
      // GitHub verwerkt het even; daarna verschijnt het in de lijst.
      setTimeout(() => plLoad(true), 4000);
    });
  }

  function plRerun(run, failedOnly) {
    return plAct(t('Starting again'), () => invoke('pipelines_rerun', { path: state.repo, run: run.id, failedOnly }),
      failedOnly ? t('The failed jobs of #{n} run again.', { n: run.number }) : t('#{n} runs again.', { n: run.number }));
  }

  function plCancel(run) {
    return plAct(t('Cancelling'), () => invoke('pipelines_cancel', { path: state.repo, run: run.id }),
      t('#{n} is being cancelled.', { n: run.number }));
  }

  function openGithub(url) {
    invoke('open_github', { url }).catch((e) => note(noticeText(e), 'error'));
  }

  async function plSaveToken(event) {
    event.preventDefault();
    const input = $('pl-token');
    const token = input.value;
    if (!token.trim() || !pl.info || !pl.info.accountId) return;
    const account = pl.info.accountId;
    await act(t('Checking the token'), async () => {
      try {
        const login = await invoke('pipelines_token_save', { account, token });
        input.value = '';
        note(t('Token saved for {account}. GitHub knows it as {login}.', { account, login }), 'ok');
      } catch (e) {
        input.value = '';
        throw e;
      }
      await plLoadInfo();
    });
    renderPipelines();
    plLoad();
  }

  async function plRemoveToken() {
    if (!pl.confirmRemove) {
      pl.confirmRemove = true;
      renderPipelines();
      return;
    }
    pl.confirmRemove = false;
    const account = pl.info.accountId;
    await act(t('Removing the token'), () => invoke('pipelines_token_remove', { account }));
    await plLoadInfo();
    pl.runs = [];
    pl.jobs = [];
    pl.failed = 0;
    note(t('The token of {account} was removed from this computer.', { account }), 'ok');
    renderPipelines();
    renderNavBadges();
  }

  // --- Workflow starten

  /// Branches die op GitHub bestaan: de remote branches zonder de naam van de remote.
  function remoteBranchNames() {
    const names = (state.snap ? state.snap.branches : [])
      .filter((b) => b.remote && !b.name.endsWith('/HEAD'))
      .map((b) => b.name.slice(b.name.indexOf('/') + 1));
    return [...new Set(names)].sort((a, b) => a.localeCompare(b));
  }

  async function plOpenForm() {
    if (pl.form) {
      pl.form = null;
      renderPipelines();
      return;
    }
    const branches = remoteBranchNames();
    const current = state.snap && state.snap.branch;
    pl.form = { rev: 0, workflows: null, workflow: null, branch: branches.includes(current) ? current : branches[0] || current || '', branches, inputs: undefined, values: {}, loading: true };
    renderPipelines();
    try {
      pl.form.workflows = await invoke('pipelines_workflows', { path: state.repo });
      pl.form.workflow = pl.form.workflows[0] || null;
      await plLoadInputs();
    } catch (e) {
      pl.form.error = e;
    }
    pl.form.loading = false;
    renderPipelines();
  }

  async function plLoadInputs() {
    const form = pl.form;
    if (!form || !form.workflow || !form.branch) return;
    form.inputs = undefined;
    form.error = null;
    form.rev += 1;
    renderPipelines();
    try {
      form.inputs = await invoke('pipelines_inputs', { path: state.repo, workflow: form.workflow.path, branch: form.branch });
      form.values = {};
      for (const input of form.inputs || []) {
        form.values[input.name] = input.default != null ? input.default : input.kind === 'boolean' ? 'false' : input.kind === 'choice' && input.options.length ? input.options[0] : '';
      }
    } catch (e) {
      form.error = e;
    }
    form.rev += 1;
    renderPipelines();
  }

  function plMissing() {
    const form = pl.form;
    if (!form || !form.inputs) return [];
    return form.inputs.filter((i) => i.required && i.kind !== 'boolean' && !String(form.values[i.name] || '').trim()).map((i) => i.name);
  }

  async function plDispatch(event) {
    event.preventDefault();
    const form = pl.form;
    if (!form || !form.workflow || !form.inputs || plMissing().length) return;
    const name = form.workflow.name;
    const branch = form.branch;
    await act(t('Starting {workflow}', { workflow: name }), async () => {
      await invoke('pipelines_dispatch', { path: state.repo, workflow: form.workflow.id, branch, inputs: { ...form.values } });
      pl.form = null;
      if (pl.scope === 'branch' && branch !== (state.snap && state.snap.branch)) pl.scope = 'all';
      note(t('{workflow} started on {branch}. It appears in the list in a few seconds.', { workflow: name, branch }), 'ok');
      setTimeout(() => plLoad(true), 4000);
    });
    renderPipelines();
  }

  function inputField(input) {
    const form = pl.form;
    const id = `pl-in-${input.name}`;
    const set = (value) => { form.values[input.name] = value; renderStartButton(); };
    const label = h('label', { for: id, class: 'small strong', text: input.name + (input.required ? ' *' : '') });
    let control;
    if (input.kind === 'boolean') {
      return h('div', { class: 'field' },
        h('label', { class: 'check' },
          h('input', { type: 'checkbox', id, checked: form.values[input.name] === 'true', onchange: (e) => set(e.target.checked ? 'true' : 'false') }),
          h('span', { class: 'strong', text: input.name })),
        input.description ? h('span', { class: 'small muted', text: input.description }) : null);
    }
    if (input.kind === 'choice') {
      control = h('select', { id, onchange: (e) => set(e.target.value) },
        input.options.map((o) => h('option', { value: o, text: o, selected: o === form.values[input.name] || null })));
    } else {
      control = h('input', {
        id, type: input.kind === 'number' ? 'number' : 'text', value: form.values[input.name] || '', autocomplete: 'off',
        oninput: (e) => { form.values[input.name] = e.target.value; renderStartButton(); },
      });
    }
    return h('div', { class: 'field' }, label, control, input.description ? h('span', { class: 'small muted', text: input.description }) : null);
  }

  function renderStartButton() {
    const button = $('pl-start-submit');
    if (!button || !pl.form) return;
    const missing = plMissing();
    button.disabled = !!state.busy || !pl.form.inputs || missing.length > 0;
    $('pl-start-hint').textContent = missing.length ? t('Fill in: {fields}', { fields: missing.join(', ') }) : '';
  }

  function renderForm() {
    const form = pl.form;
    const box = $('pl-form');
    box.hidden = !form;
    $('pl-start').setAttribute('aria-expanded', String(!!form));
    if (!form) {
      box.replaceChildren();
      delete box.dataset.key;
      return;
    }
    // Opnieuw opbouwen alleen als de vorm verandert, zodat verversen geen invoer of focus kost.
    const key = [form.rev, form.loading, form.inputs === undefined, !!form.error, state.lang].join('|');
    if (box.dataset.key === key) {
      renderStartButton();
      return;
    }
    box.dataset.key = key;
    if (form.loading && !form.workflows) {
      box.replaceChildren(h('span', { class: 'small muted', text: t('Loading workflows…') }));
      return;
    }
    if (form.error && !form.workflows) {
      box.replaceChildren(h('span', { class: 'small warn-text', text: noticeText(form.error) }));
      return;
    }
    if (!form.workflows.length) {
      box.replaceChildren(h('span', { class: 'small muted', text: t('This repository has no active workflows.') }));
      return;
    }
    const pickWorkflow = h('select', { id: 'pl-wf', onchange: (e) => { form.workflow = form.workflows.find((w) => String(w.id) === e.target.value); form.rev += 1; plLoadInputs(); } },
      form.workflows.map((w) => h('option', { value: String(w.id), text: w.name, selected: form.workflow && w.id === form.workflow.id || null })));
    const branchOptions = form.branches.length ? form.branches : [form.branch];
    const pickBranch = h('select', { id: 'pl-branch', class: 'mono', onchange: (e) => { form.branch = e.target.value; form.rev += 1; plLoadInputs(); } },
      branchOptions.map((b) => h('option', { value: b, text: b, selected: b === form.branch || null })));
    let body;
    if (form.error) body = h('span', { class: 'small warn-text', text: noticeText(form.error) });
    else if (form.inputs === undefined) body = h('span', { class: 'small muted', text: t('Reading the workflow…') });
    else if (form.inputs === null) body = h('span', { class: 'small muted', text: t('This workflow cannot be started by hand. Add workflow_dispatch to its triggers on this branch.') });
    else if (!form.inputs.length) body = h('span', { class: 'small muted', text: t('This workflow has no input fields.') });
    else body = h('div', { class: 'fields' }, form.inputs.map(inputField));
    box.replaceChildren(
      h('div', { class: 'fields' },
        h('div', { class: 'field' }, h('label', { for: 'pl-wf', class: 'small strong', text: t('Workflow') }), pickWorkflow),
        h('div', { class: 'field' }, h('label', { for: 'pl-branch', class: 'small strong', text: t('Branch') }), pickBranch)),
      body,
      h('div', { class: 'row' },
        h('button', { type: 'submit', id: 'pl-start-submit', class: 'btn primary', text: t('Start') }),
        h('button', { type: 'button', class: 'btn', text: t('Cancel'), onclick: plOpenForm }),
        h('span', { id: 'pl-start-hint', class: 'small muted' })));
    renderStartButton();
  }

  // --- Tekenen

  function plSetup() {
    const info = pl.info;
    const box = $('pl-setup');
    const key = JSON.stringify([info, pl.error && pl.error.code, !!state.busy, state.lang]);
    if (box.dataset.key === key) return !info || !info.repo || !info.accountId || !info.hasToken;
    box.dataset.key = key;
    if (!info) {
      box.replaceChildren(h('p', { class: 'muted', text: pl.error ? noticeText(pl.error) : t('Loading…') }));
      return true;
    }
    if (!info.repo) {
      box.replaceChildren(h('h2', { text: t('Pipelines') }),
        h('p', { class: 'muted', text: t('Pipelines work for repositories on GitHub. The remote of this repository is somewhere else.') }));
      return true;
    }
    if (!info.accountId) {
      box.replaceChildren(h('h2', { text: t('Pipelines') }),
        h('p', { class: 'muted', text: t('Link an account to this repository first. The token belongs to that account.') }),
        h('button', { type: 'button', class: 'btn primary start', text: t('Choose account'), onclick: () => openMenu('acc') }));
      return true;
    }
    if (!info.hasToken) {
      const store = { windows: t('Windows Credential Manager'), mac: t('the macOS Keychain'), linux: t('the Secret Service of your desktop') }[PLATFORM];
      box.replaceChildren(
        h('h2', { text: t('Connect {repo}', { repo: info.repo }) }),
        h('p', { class: 'muted', text: t('To watch and start workflows, Tak needs a GitHub token for account {account}. Tak keeps it in {store} and never shows it again.', { account: info.accountId, store }) }),
        h('ol', { class: 'steps-text small' },
          h('li', {}, t('Create a fine-grained token with access to {repo}.', { repo: info.repo }), ' ',
            h('button', { type: 'button', class: 'link', text: t('Open GitHub'), onclick: () => openGithub('https://github.com/settings/personal-access-tokens/new') })),
          h('li', { text: t('Give it these repository permissions: Actions: read and write. Contents: read.') }),
          h('li', { text: t('Paste it below. A classic token works too; it needs the repo scope.') })),
        h('form', { id: 'pl-token-form', class: 'row', onsubmit: plSaveToken },
          h('label', { for: 'pl-token', class: 'sr', text: t('GitHub token') }),
          h('input', { id: 'pl-token', type: 'password', class: 'mono grow', autocomplete: 'off', spellcheck: 'false', placeholder: 'github_pat_…' }),
          h('button', { type: 'submit', class: 'btn primary', disabled: !!state.busy, text: t('Save token') })));
      return true;
    }
    box.replaceChildren();
    return false;
  }

  function errorBox() {
    const e = pl.error;
    if (!e) return null;
    const extra = [];
    if (e.code === 'gh_unauthorized') {
      extra.push(h('button', { type: 'button', class: 'btn', text: t('Replace token'), onclick: () => { pl.confirmRemove = true; plRemoveToken(); } }));
    }
    extra.push(h('button', { type: 'button', class: 'btn', text: t('Try again'), onclick: () => plLoad() }));
    return h('div', { class: 'pl-error', role: 'alert' },
      icon(ICONS.warn, 16),
      h('span', { class: 'grow', text: noticeText(e) }),
      extra);
  }

  function runRow(run) {
    const selected = run.id === pl.runId;
    const tone = runTone(run);
    const meta = [run.workflow, `#${run.number}`, eventText(run.event), run.actor].filter(Boolean).join(' · ');
    return h('li', {},
      h('button', { type: 'button', class: `pl-run${selected ? ' selected' : ''}`, 'aria-pressed': String(selected), onclick: () => plPickRun(run.id) },
        h('span', { class: `pl-dot ${tone}`, 'aria-hidden': 'true' }),
        h('span', { class: 'col grow', style: 'gap:0' },
          h('span', { class: 'pl-title', text: run.title || run.workflow }),
          h('span', { class: 'small muted', text: meta })),
        h('span', { class: 'mono small muted pl-branch', text: run.branch, title: run.branch }),
        h('span', { class: `small pl-state ${tone}`, text: runStateText(run) }),
        h('span', { class: 'small muted pl-when', text: when(Date.parse(run.createdAt) / 1000) })));
  }

  function plStepIcon(step) {
    const tone = runTone(step);
    return h('span', { class: `pl-dot ${tone}`, 'aria-hidden': 'true' });
  }

  function jobDetail(job) {
    if (!job) return h('div', { class: 'empty', text: t('This run has no jobs yet.') });
    const head = h('div', { class: 'preview-head' },
      h('h4', { text: job.name }),
      h('span', { class: 'small muted', text: job.startedAt ? duration(job.startedAt, job.completedAt) : '' }));
    if (job.status !== 'completed') {
      return h('div', { class: 'col' }, head,
        h('p', { class: 'small muted', text: t('The log appears here when the job has finished. Until then, these are its steps.') }),
        h('ol', { class: 'pl-steps' }, job.steps.map((s) => h('li', {}, plStepIcon(s), h('span', { text: s.name })))));
    }
    const log = pl.logs[job.id];
    let body;
    if (!log) body = h('div', { class: 'empty', text: t('Loading the log…') });
    else if (log.error) body = h('div', { class: 'empty', text: noticeText(log.error) });
    else {
      body = h('div', { class: 'pl-log mono', tabindex: '0', 'aria-label': t('Log of {job}', { job: job.name }) },
        log.truncated ? h('div', { class: 'muted', text: t('Only the last lines are shown.') }) : null,
        log.lines.map((l) => h('div', { class: `ll ${l.kind}`, text: l.text || ' ' })));
    }
    return h('div', { class: 'col' }, head, body);
  }

  function runDetail() {
    const run = pl.runs.find((r) => r.id === pl.runId);
    const box = $('pl-run');
    box.hidden = !run;
    if (!run) {
      box.replaceChildren();
      return;
    }
    const tone = runTone(run);
    const active = run.status !== 'completed';
    const buttons = [];
    if (active) buttons.push(h('button', { type: 'button', class: 'btn', disabled: !!state.busy, text: t('Cancel run'), onclick: () => plCancel(run) }));
    if (!active && RUN_DONE_BAD.includes(run.conclusion)) buttons.push(h('button', { type: 'button', class: 'btn', disabled: !!state.busy, text: t('Re-run failed jobs'), onclick: () => plRerun(run, true) }));
    if (!active) buttons.push(h('button', { type: 'button', class: 'btn', disabled: !!state.busy, text: t('Re-run all jobs'), onclick: () => plRerun(run, false) }));
    buttons.push(h('button', { type: 'button', class: 'btn', text: t('Open on GitHub'), onclick: () => openGithub(run.url) }));
    const job = pl.jobs.find((j) => j.id === pl.jobId);
    const oldLog = box.querySelector('.pl-log');
    const scroll = oldLog && oldLog.dataset.job === String(pl.jobId) ? oldLog.scrollTop : null;
    box.replaceChildren(
      h('div', { class: 'panel-head' },
        h('div', { class: 'col tight grow' },
          h('span', { class: `menu-title pl-state ${tone}`, text: runStateText(run) }),
          h('h3', { text: run.title || run.workflow }),
          h('span', { class: 'small muted', text: [`${run.workflow} #${run.number}`, run.branch, run.sha, when(Date.parse(run.createdAt) / 1000)].filter(Boolean).join(' · ') })),
        buttons),
      h('div', { class: 'pl-body' },
        h('ol', { class: 'pl-jobs', 'aria-label': t('Jobs') },
          pl.jobs.map((j) => h('li', {},
            h('button', { type: 'button', class: `pl-job${j.id === pl.jobId ? ' selected' : ''}`, 'aria-pressed': String(j.id === pl.jobId), onclick: () => plPickJob(j.id) },
              h('span', { class: `pl-dot ${runTone(j)}`, 'aria-hidden': 'true' }),
              h('span', { class: 'grow', text: j.name }),
              h('span', { class: 'small muted', text: j.startedAt ? duration(j.startedAt, j.completedAt) : '' }))))),
        h('div', { class: 'pl-detail' }, jobDetail(job))));
    const newLog = box.querySelector('.pl-log');
    if (newLog) {
      newLog.dataset.job = String(pl.jobId);
      if (scroll != null) newLog.scrollTop = scroll;
    }
  }

  function renderPipelines() {
    if (state.page !== 'pipelines') return;
    const setup = plSetup();
    $('pl-setup').hidden = !setup;
    $('pl-runs').hidden = setup;
    if (setup) {
      $('pl-run').hidden = true;
      return;
    }
    const info = pl.info;
    $('pl-title').textContent = info.repo;
    const updated = pl.loaded ? t('updated {time}', { time: new Date(pl.loaded).toLocaleTimeString(state.lang === 'nl' ? 'nl-NL' : 'en-GB', { hour: '2-digit', minute: '2-digit', second: '2-digit' }) }) : '';
    $('pl-meta').textContent = [t('GitHub Actions via account {account}', { account: info.accountId }), updated].filter(Boolean).join(' · ');
    $('pl-remove').textContent = pl.confirmRemove ? t('Remove the token? Click again') : t('Remove token');
    $('pl-remove').classList.toggle('danger', pl.confirmRemove);
    for (const scope of ['branch', 'all']) {
      const on = pl.scope === scope;
      $(`pl-scope-${scope}`).setAttribute('aria-pressed', String(on));
      $(`pl-scope-${scope}`).className = `seg${on ? ' on' : ''}`;
    }
    $('pl-scope-branch').textContent = state.snap && state.snap.branch ? t('This branch') : t('Current branch');
    $('pl-refresh').disabled = pl.loading;
    $('pl-start').disabled = !!state.busy;
    renderForm();
    const list = $('pl-list');
    const error = errorBox();
    $('pl-error').replaceChildren(...(error ? [error] : []));
    if (pl.loading && !pl.runs.length) list.replaceChildren(h('li', { class: 'empty', text: t('Loading runs…') }));
    else if (!pl.runs.length && !pl.error) list.replaceChildren(h('li', { class: 'empty', text: pl.scope === 'branch' ? t('No runs on this branch yet.') : t('No runs yet.') }));
    else list.replaceChildren(...pl.runs.map(runRow));
    runDetail();
  }

  function renderNavBadges() {
    const badge = $('nav-pipelines-badge');
    badge.hidden = !pl.failed;
    badge.textContent = String(pl.failed);
    badge.setAttribute('aria-label', t(pl.failed === 1 ? '{n} failed run' : '{n} failed runs', { n: pl.failed }));
  }

  async function showPipelines() {
    showPage('pipelines');
    await plLoadInfo();
    renderPipelines();
    if (Date.now() - pl.loaded > PL_ACTIVE_MS) await plLoad();
    else plSchedule();
  }

  /// Een stille controle voor het getal in het menu: bij openen en na ophalen.
  async function plCheckQuietly() {
    await plLoadInfo();
    if (!pl.info || !pl.info.hasToken || !pl.info.repo) {
      pl.failed = 0;
      renderNavBadges();
      return;
    }
    const scope = pl.scope;
    pl.scope = 'branch';
    await plLoad(true);
    pl.scope = scope;
  }

  function plReset() {
    clearTimeout(pl.timer);
    Object.assign(pl, { info: null, runs: [], runId: null, jobs: [], jobId: null, logs: {}, error: null, loaded: 0, form: null, confirmRemove: false, failed: 0, limited: false });
  }

  // ---------- Klonen ----------
  // Een repository van een account klonen. Voor GitHub haalt Tak de lijst op met het
  // token van dat account (hetzelfde token als voor Pipelines). Klonen gaat via SSH als
  // het account een sleutel heeft, anders via HTTPS; de kloon wordt meteen aan het account
  // gekoppeld.

  const cl = {
    accounts: [],
    account: null,
    hasToken: false,
    repos: null,
    error: null,
    loading: false,
    query: '',
    selected: null,
    name: '',
    nameTouched: false,
    parent: prefs.get('tak.cloneParent', null),
  };

  const clAccount = () => cl.accounts.find((a) => a.id === cl.account) || null;

  async function openClone() {
    closeMenu();
    try {
      cl.accounts = await invoke('list_accounts');
    } catch (e) {
      note(noticeText(e), 'error');
      return;
    }
    const linked = state.snap && state.snap.accountId;
    const github = cl.accounts.filter((a) => a.provider === 'github');
    const pick = cl.accounts.find((a) => a.id === linked && a.provider === 'github') || github[0] || cl.accounts[0] || null;
    cl.account = pick ? pick.id : null;
    Object.assign(cl, { query: '', selected: null, name: '', nameTouched: false });
    $('c-search').value = '';
    $('c-name').value = '';
    $('clone-note').textContent = '';
    $('clone-dialog').showModal();
    await loadCloneAccount();
  }

  async function loadCloneAccount() {
    Object.assign(cl, { repos: null, error: null, hasToken: false, selected: cl.nameTouched ? cl.selected : null });
    const account = clAccount();
    renderClone();
    if (!account || account.provider !== 'github') return;
    cl.loading = true;
    renderClone();
    try {
      cl.hasToken = await invoke('account_has_token', { account: account.id });
      if (cl.hasToken) cl.repos = await invoke('account_repos', { account: account.id });
    } catch (e) {
      cl.error = e;
    }
    cl.loading = false;
    renderClone();
  }

  async function cloneSaveToken(event) {
    event.preventDefault();
    const input = $('c-token');
    const token = input.value;
    const account = cl.account;
    if (!token.trim() || !account) return;
    await act(t('Checking the token'), async () => {
      try {
        const login = await invoke('pipelines_token_save', { account, token });
        note(t('Token saved for {account}. GitHub knows it as {login}.', { account, login }), 'ok');
      } finally {
        input.value = '';
      }
    });
    await loadCloneAccount();
  }

  function cloneMatches() {
    const words = cl.query.toLowerCase().split(/\s+/).filter(Boolean);
    return (cl.repos || []).filter((r) => words.every((w) => `${r.fullName} ${r.description}`.toLowerCase().includes(w)));
  }

  function pickCloneRepo(repo) {
    cl.selected = repo.fullName;
    if (!cl.nameTouched) {
      cl.name = repo.name;
      $('c-name').value = repo.name;
    }
    renderClone();
  }

  function renderClone() {
    const dialog = $('clone-dialog');
    if (!dialog.hasAttribute('open')) return;
    const account = clAccount();
    const select = $('c-account');
    const options = cl.accounts.map((a) => h('option', { value: a.id, text: `${a.id} · ${providerName(a.provider)}`, selected: a.id === cl.account || null }));
    select.replaceChildren(...options);
    select.value = cl.account || '';
    select.disabled = !cl.accounts.length;

    const body = $('clone-body');
    const searchable = account && account.provider === 'github' && cl.hasToken;
    $('c-search').disabled = !searchable;
    let content;
    if (!cl.accounts.length) {
      content = h('p', { class: 'muted', text: t('Add an account first via "Manage accounts".') });
    } else if (account.provider !== 'github') {
      content = h('p', { class: 'muted', text: t('Listing repositories works for GitHub accounts. For {provider}, clone with git in the terminal for now.', { provider: providerName(account.provider) }) });
    } else if (cl.loading) {
      content = h('p', { class: 'muted', text: t('Loading repositories…') });
    } else if (cl.error) {
      content = h('p', { class: 'warn-text', text: noticeText(cl.error) });
    } else if (!cl.hasToken) {
      content = h('div', { class: 'col' },
        h('p', { class: 'muted', text: t('To list the repositories of {account}, Tak needs a GitHub token for it. It is the same token as for Pipelines; Tak keeps it in the secret store of this computer.', { account: account.id }) }),
        h('p', { class: 'small muted', text: t('Give it at least read access to Metadata. For Pipelines too: Actions read and write, Contents read.') }),
        h('form', { id: 'c-token-form', class: 'row', onsubmit: cloneSaveToken },
          h('label', { for: 'c-token', class: 'sr', text: t('GitHub token') }),
          h('input', { id: 'c-token', type: 'password', class: 'mono grow', autocomplete: 'off', spellcheck: 'false', placeholder: 'github_pat_…' }),
          h('button', { type: 'submit', class: 'btn primary', disabled: !!state.busy, text: t('Save token') }),
          h('button', { type: 'button', class: 'link', text: t('Open GitHub'), onclick: () => openGithub('https://github.com/settings/personal-access-tokens/new') })));
    } else {
      const hits = cloneMatches();
      const shown = hits.slice(0, 200);
      content = h('div', { class: 'col' },
        h('span', { class: 'small muted', role: 'status', text: t('{n} of {m} repositories', { n: hits.length, m: cl.repos.length }) }),
        h('div', { class: 'menu-list clone-list', role: 'listbox', 'aria-label': t('Repositories') },
          shown.length ? shown.map((r) => {
            const on = r.fullName === cl.selected;
            const meta = [r.private ? t('private') : t('public'), r.fork ? t('fork') : null, r.archived ? t('archived') : null, r.pushedAt ? when(Date.parse(r.pushedAt) / 1000) : null].filter(Boolean).join(' · ');
            return h('button', { type: 'button', role: 'option', class: `item${on ? ' current' : ''}`, 'aria-selected': String(on), onclick: () => pickCloneRepo(r) },
              h('span', { class: 'col' },
                h('span', { class: 'mono strong', text: r.fullName }),
                r.description ? h('span', { class: 'small', text: r.description }) : null,
                h('span', { class: 'small muted', text: meta })),
              on ? icon(ICONS.check, 16) : null);
          }) : [h('div', { class: 'empty', text: t('No repository matches.') })]));
    }
    body.replaceChildren(content);

    $('c-parent').textContent = cl.parent || t('No folder chosen');
    $('c-parent').classList.toggle('muted', !cl.parent);
    const target = cl.parent && cl.name ? `${cl.parent.replace(/[\\/]+$/, '')}${cl.parent.includes('\\') ? '\\' : '/'}${cl.name}` : '';
    $('c-target').textContent = target ? t('Clones into {path}', { path: target }) : '';
    $('c-how').textContent = account && account.provider === 'github'
      ? (account.sshKey ? t('Over SSH with the key of {account}.', { account: account.id }) : t('Over HTTPS with the credential manager of Git.'))
      : '';
    $('clone-go').disabled = !!state.busy || !searchable || !cl.selected || !cl.parent || !cl.name.trim();
  }

  async function cloneChooseFolder() {
    const folder = await invoke('pick_folder');
    if (!folder) return;
    cl.parent = folder;
    prefs.set('tak.cloneParent', folder);
    renderClone();
  }

  async function cloneGo() {
    const account = cl.account;
    const fullName = cl.selected;
    const name = cl.name.trim();
    if (!account || !fullName || !cl.parent || !name) return;
    let result = null;
    await act(t('Cloning {name}', { name: fullName }), async () => {
      result = await invoke('clone_repo', { account, fullName, parent: cl.parent, name });
    });
    if (!result) return;
    $('clone-dialog').close();
    await openRepo(result.path);
    const warnings = (result.warnings || []).map(noticeText).join(' ');
    note(warnings
      ? t('{repo} is cloned and linked to {account}. Note: {warnings}', { repo: fullName, account, warnings })
      : t('{repo} is cloned and linked to {account}.', { repo: fullName, account }), warnings ? 'info' : 'ok');
  }

  // ---------- Zoeken, commitdetails, bestandshistorie en blame ----------
  // Alles hier leest alleen. De Historie-pagina krijgt een zoekbalk; een klik op een
  // commit opent de details; vanuit een bestand open je de historie en blame.

  const insp = {
    search: { query: '', field: 'all', allBranches: true, results: null, loading: false, error: null, seq: 0, timer: null },
    commit: null, // details van de geopende commit
    commitId: null,
    commitError: null,
    cfile: null, // geselecteerd bestand in de commit
    cdiff: null,
    file: null, // pad op de bestandspagina
    fileFrom: 'history', // waar "terug" naartoe gaat
    fileTab: 'history',
    fhist: null,
    fhistError: null,
    fsel: null, // gekozen commit in de bestandshistorie
    fdiff: null,
    blame: null,
    blameError: null,
  };

  const STATUS_LETTER = { added: 'A', modified: 'M', deleted: 'D', renamed: 'R', copied: 'C', typechanged: 'T' };
  const STATUS_NAME = { added: 'New', modified: 'Modified', deleted: 'Deleted', renamed: 'Renamed', copied: 'Copied', typechanged: 'Type changed' };

  /// De regels van een diff als elementen; gedeeld door alle voorbeelden.
  function diffNodes(diff, emptyText) {
    const empty = (text) => [h('div', { class: 'empty muted', text })];
    if (!diff) return [];
    if (diff.error) return empty(diff.error);
    if (diff.binary) return empty(t('Binary file; there is no preview.'));
    if (!diff.lines.length) return empty(emptyText || t('No changes to show.'));
    const MARK = { added: '+', removed: '−', hunk: '', context: '' };
    const kids = diff.lines.map((line) => h('div', { class: `dl ${line.kind}` },
      h('span', { class: 'mark', text: MARK[line.kind] }),
      h('span', { text: line.text })));
    if (diff.truncated) kids.push(h('div', { class: 'empty muted', text: t('The preview is shortened.') }));
    return kids;
  }

  /// De lijst waar de historie nu uit bestaat: zoekresultaten of de geladen commits.
  function historyList() {
    return insp.search.results || (state.snap ? state.snap.commits : []);
  }

  // --- Zoeken

  function searchSoon() {
    clearTimeout(insp.search.timer);
    insp.search.timer = setTimeout(runSearch, 300);
  }

  async function runSearch() {
    const s = insp.search;
    const query = s.query.trim();
    if (query.length < 2 || !state.repo) {
      s.results = null;
      s.error = null;
      s.loading = false;
      renderHistory();
      return;
    }
    const seq = ++s.seq;
    s.loading = true;
    renderHistory();
    try {
      const results = await invoke('history_search', { path: state.repo, query, field: s.field, allBranches: s.allBranches });
      if (seq !== s.seq) return; // er is intussen verder getypt
      s.results = results;
      s.error = null;
    } catch (e) {
      if (seq !== s.seq) return;
      s.results = [];
      s.error = e;
    }
    s.loading = false;
    renderHistory();
  }

  function clearSearch() {
    Object.assign(insp.search, { query: '', results: null, error: null, loading: false });
    $('hist-q').value = '';
    renderHistory();
  }

  function searchMeta() {
    const s = insp.search;
    if (s.loading) return t('Searching…');
    if (s.error) return noticeText(s.error);
    if (!s.results) return '';
    const n = s.results.length;
    return n ? t(n === 1 ? '{n} commit found' : '{n} commits found', { n }) : t('Nothing found.');
  }

  // --- Commitdetails

  async function openCommit(id) {
    insp.commitId = id;
    insp.commit = null;
    insp.commitError = null;
    insp.cfile = null;
    insp.cdiff = null;
    showPage('commit');
    try {
      const details = await invoke('commit_details', { path: state.repo, id });
      if (insp.commitId !== id) return;
      insp.commit = details;
      const first = details.files[0];
      if (first) await pickCommitFile(first);
    } catch (e) {
      insp.commitError = e;
    }
    renderCommit();
  }

  async function pickCommitFile(file) {
    insp.cfile = file;
    insp.cdiff = null;
    renderCommit();
    const id = insp.commitId;
    try {
      const diff = await invoke('commit_diff', { path: state.repo, id, file: file.path, oldPath: file.oldPath || null });
      if (insp.commitId !== id || insp.cfile !== file) return;
      insp.cdiff = diff;
    } catch (e) {
      insp.cdiff = { error: noticeText(e) };
    }
    renderCommit();
  }

  /// Naar de nieuwere (-1) of oudere (+1) commit in de lijst.
  function stepCommit(delta) {
    const list = historyList();
    const index = list.findIndex((c) => c.id === insp.commitId);
    const next = list[index + delta];
    if (next) openCommit(next.id);
  }

  async function copyText(text) {
    try {
      await navigator.clipboard.writeText(text);
      note(t('Copied.'), 'ok');
    } catch (e) {
      note(t('Could not copy.'), 'error');
    }
  }

  function dateText(seconds) {
    const locale = state.lang === 'nl' ? 'nl-NL' : 'en-GB';
    return new Date(seconds * 1000).toLocaleString(locale, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', hour: '2-digit', minute: '2-digit' });
  }

  function refBadges(item) {
    const badges = [];
    if (item.isHead) badges.push(h('span', { class: 'badge head', text: 'HEAD' }));
    for (const b of item.branches || []) badges.push(h('span', { class: `badge${isRemote(b) ? ' remote' : ''}`, text: b }));
    for (const tag of item.tags || []) badges.push(h('span', { class: 'badge tag', text: tag }));
    return badges;
  }

  function renderCommit() {
    if (state.page !== 'commit') return;
    const list = historyList();
    const index = list.findIndex((c) => c.id === insp.commitId);
    $('cm-newer').disabled = index <= 0;
    $('cm-older').disabled = index < 0 || index >= list.length - 1;
    const body = $('cm-body');
    if (insp.commitError) {
      body.replaceChildren(h('p', { class: 'warn-text', text: noticeText(insp.commitError) }));
      return;
    }
    const c = insp.commit;
    if (!c) {
      body.replaceChildren(h('p', { class: 'muted', text: t('Loading…') }));
      return;
    }
    const totalAdd = c.files.reduce((n, f) => n + (f.added || 0), 0);
    const totalDel = c.files.reduce((n, f) => n + (f.removed || 0), 0);
    const meta = [
      [t('Author'), `${c.author} <${c.email}>`],
      [t('Date'), dateText(c.time)],
    ];
    if (c.committer && c.committer !== c.author) meta.push([t('Committed by'), `${c.committer} · ${dateText(c.commitTime)}`]);
    const parentLinks = c.parents.length
      ? c.parents.map((p) => h('button', { type: 'button', class: 'link mono', text: p.slice(0, 7), title: t('Open parent {id}', { id: p.slice(0, 7) }), onclick: () => openCommit(p) }))
      : [h('span', { class: 'muted', text: t('none (first commit)') })];
    const files = c.files.map((f) => {
      const on = insp.cfile && insp.cfile.path === f.path;
      return h('li', { class: `cm-file${on ? ' selected' : ''}` },
        h('button', { type: 'button', class: 'cm-file-main', 'aria-pressed': String(!!on), onclick: () => pickCommitFile(f) },
          h('span', { class: `cm-status ${f.status}`, title: t(STATUS_NAME[f.status]), text: STATUS_LETTER[f.status] }),
          h('span', { class: 'col grow', style: 'gap:0' },
            h('span', { class: 'mono path', text: f.path }),
            f.oldPath ? h('span', { class: 'small muted mono', text: t('from {path}', { path: f.oldPath }) }) : null),
          f.added == null ? h('span', { class: 'small muted', text: t('binary') })
            : h('span', { class: 'small nums' }, h('span', { class: 'plus', text: `+${f.added}` }), ' ', h('span', { class: 'minus', text: `−${f.removed}` }))),
        f.status === 'deleted' ? null : h('button', { type: 'button', class: 'btn icon ghost', 'aria-label': t('History and blame of {path}', { path: f.path }), title: t('History and blame'), onclick: () => openFile(f.path, 'commit') }, icon(ICONS.clock, 16)));
    });
    body.replaceChildren(
      h('div', { class: 'col' },
        h('h2', { class: 'cm-subject', text: c.subject }),
        c.body ? h('p', { class: 'cm-message', text: c.body }) : null,
        h('div', { class: 'row' }, refBadges(c))),
      h('dl', { class: 'cm-meta' },
        meta.map(([k, v]) => [h('dt', { text: k }), h('dd', { text: v })]).flat(),
        h('dt', { text: t('Commit id') }),
        h('dd', { class: 'row tight' }, h('span', { class: 'mono', text: c.id }),
          h('button', { type: 'button', class: 'btn icon ghost', 'aria-label': t('Copy commit id'), title: t('Copy'), onclick: () => copyText(c.id) }, icon(ICONS.copy, 14))),
        h('dt', { text: t(c.parents.length > 1 ? 'Parents' : 'Parent') }),
        h('dd', { class: 'row tight' }, parentLinks)),
      h('div', { class: 'cm-body' },
        h('div', { class: 'col cm-files' },
          h('h3', { text: t(c.files.length === 1 ? '{n} file · +{a} −{d}' : '{n} files · +{a} −{d}', { n: c.files.length, a: totalAdd, d: totalDel }) }),
          c.parents.length > 1 ? h('span', { class: 'small muted', text: t('Changes compared with the first parent: what this merge brought in.') }) : null,
          files.length ? h('ul', { class: 'cm-filelist', 'aria-label': t('Changed files') }, files) : h('p', { class: 'muted', text: t('This commit changes no files.') })),
        h('div', { class: 'col cm-diff' },
          h('div', { class: 'preview-head' },
            h('h3', { text: t('Changes') }),
            h('span', { class: 'mono', text: insp.cfile ? insp.cfile.path : '' }),
            insp.cfile && insp.cfile.status !== 'deleted' ? h('button', { type: 'button', class: 'link small', text: t('History and blame'), onclick: () => openFile(insp.cfile.path, 'commit') }) : null),
          h('div', { class: 'preview mono', tabindex: '0', 'aria-label': t('Changes in the selected file') },
            insp.cfile ? diffNodes(insp.cdiff) : [h('div', { class: 'empty muted', text: t('Select a file to see its changes.') })]))));
  }

  // --- Bestand: historie en blame

  async function openFile(path, from) {
    insp.file = path;
    insp.fileFrom = from || 'history';
    insp.fhist = null;
    insp.fhistError = null;
    insp.fsel = null;
    insp.fdiff = null;
    insp.blame = null;
    insp.blameError = null;
    showPage('file');
    await loadFileTab();
  }

  async function loadFileTab() {
    const path = insp.file;
    if (insp.fileTab === 'history' && !insp.fhist && !insp.fhistError) {
      try {
        const rows = await invoke('file_history', { path: state.repo, file: path });
        if (insp.file !== path) return;
        insp.fhist = rows;
        if (rows[0]) await pickFileCommit(rows[0]);
      } catch (e) {
        insp.fhistError = e;
      }
    }
    if (insp.fileTab === 'blame' && !insp.blame && !insp.blameError) {
      try {
        const blame = await invoke('blame', { path: state.repo, file: path });
        if (insp.file !== path) return;
        insp.blame = blame;
      } catch (e) {
        insp.blameError = e;
      }
    }
    renderFile();
  }

  async function pickFileCommit(row) {
    insp.fsel = row;
    insp.fdiff = null;
    renderFile();
    try {
      const diff = await invoke('commit_diff', { path: state.repo, id: row.commit.id, file: row.path, oldPath: row.oldPath || null });
      if (insp.fsel !== row) return;
      insp.fdiff = diff;
    } catch (e) {
      insp.fdiff = { error: noticeText(e) };
    }
    renderFile();
  }

  function setFileTab(tab) {
    insp.fileTab = tab;
    renderFile();
    loadFileTab();
  }

  /// Kleur van een blame-regel: hoe recenter de commit, hoe sterker.
  function blameShades(commits) {
    const times = [...new Set(commits.filter((c) => !c.uncommitted).map((c) => c.time))].sort((a, b) => b - a);
    const shade = new Map();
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

  function renderFile() {
    if (state.page !== 'file') return;
    $('fl-path').textContent = insp.file || '';
    $('fl-back-text').textContent = insp.fileFrom === 'commit' ? t('Commit details') : t('History');
    for (const tab of ['history', 'blame']) {
      const on = insp.fileTab === tab;
      $(`fl-tab-${tab}`).setAttribute('aria-selected', String(on));
      $(`fl-tab-${tab}`).className = `seg${on ? ' on' : ''}`;
    }
    const body = $('fl-body');
    if (insp.fileTab === 'history') {
      if (insp.fhistError) return body.replaceChildren(h('p', { class: 'warn-text', text: noticeText(insp.fhistError) }));
      if (!insp.fhist) return body.replaceChildren(h('p', { class: 'muted', text: t('Loading…') }));
      if (!insp.fhist.length) return body.replaceChildren(h('p', { class: 'muted', text: t('No commits change this file yet.') }));
      const rows = insp.fhist.map((row) => {
        const on = insp.fsel === row;
        const counts = row.added == null ? [] : [' · ', h('span', { class: 'plus', text: `+${row.added}` }), ' ', h('span', { class: 'minus', text: `−${row.removed}` })];
        return h('li', {},
          h('button', { type: 'button', class: `fl-commit${on ? ' selected' : ''}`, 'aria-pressed': String(on), onclick: () => pickFileCommit(row) },
            h('span', { class: 'fl-title', text: row.commit.subject }),
            h('span', { class: 'small muted' }, h('span', { class: 'mono', text: row.commit.shortId }), ` · ${row.commit.author} · ${when(row.commit.time)}`, ...counts),
            row.path !== insp.file ? h('span', { class: 'small muted mono', text: t('as {path}', { path: row.path }) }) : null));
      });
      const sel = insp.fsel;
      return body.replaceChildren(h('div', { class: 'fl-split' },
        h('ol', { class: 'fl-list', 'aria-label': t('Commits that changed this file') }, rows),
        h('div', { class: 'col fl-diff' },
          h('div', { class: 'preview-head' },
            h('h3', { text: sel ? sel.commit.subject : '' }),
            sel ? h('button', { type: 'button', class: 'link small', text: t('Open commit'), onclick: () => openCommit(sel.commit.id) }) : null),
          h('div', { class: 'preview mono', tabindex: '0', 'aria-label': t('Changes in this commit') }, sel ? diffNodes(insp.fdiff) : []))));
    }
    if (insp.blameError) return body.replaceChildren(h('p', { class: 'warn-text', text: noticeText(insp.blameError) }));
    if (!insp.blame) return body.replaceChildren(h('p', { class: 'muted', text: t('Loading…') }));
    const blame = insp.blame;
    const byId = new Map(blame.commits.map((c) => [c.id, c]));
    const shade = blameShades(blame.commits);
    const lines = blame.lines.map((line, i) => {
      const c = byId.get(line.commit) || {};
      const first = i === 0 || blame.lines[i - 1].commit !== line.commit;
      const label = c.uncommitted ? t('Not committed yet') : `${c.shortId} · ${c.author} · ${when(c.time)}`;
      const gutter = !first ? h('span', { class: 'bl-who' })
        : c.uncommitted ? h('span', { class: 'bl-who muted', text: label })
          : h('button', { type: 'button', class: 'bl-who', title: `${c.summary}`, onclick: () => openCommit(c.id) },
            h('span', { class: 'mono', text: c.shortId }), h('span', { class: 'muted', text: ` ${c.author} · ${when(c.time)}` }));
      return h('div', { class: `bl-line${first && i ? ' start' : ''}` },
        h('span', { class: 'bl-age', style: `opacity:${(shade.get(line.commit) || 15) / 100}`, 'aria-hidden': 'true' }),
        gutter,
        h('span', { class: 'bl-num', text: String(line.line) }),
        h('span', { class: 'bl-text', text: line.text || ' ' }));
    });
    body.replaceChildren(
      h('p', { class: 'small muted', text: t('Per line, the commit that last changed it. The stronger the bar, the more recent. Click a commit to open it.') }),
      h('div', { class: 'bl mono', tabindex: '0', 'aria-label': t('Blame of {path}', { path: insp.file }) }, lines),
      blame.truncated ? h('p', { class: 'small muted', text: t('Only the first lines are shown.') }) : null);
  }

  function resetInspect() {
    clearTimeout(insp.search.timer);
    Object.assign(insp.search, { query: '', results: null, error: null, loading: false });
    if ($('hist-q')) $('hist-q').value = '';
    Object.assign(insp, { commit: null, commitId: null, file: null, fhist: null, blame: null });
  }

  // ---------- Koppelen aan de pagina ----------

  $('repo-btn').addEventListener('click', () => openMenu('repo'));
  $('acc-btn').addEventListener('click', () => openMenu('acc'));
  $('backdrop').addEventListener('click', closeMenu);
  $('open-folder').addEventListener('click', pickRepo);
  $('clone-open').addEventListener('click', openClone);
  $('welcome-clone').addEventListener('click', openClone);
  $('clone-close').addEventListener('click', () => $('clone-dialog').close());
  $('c-account').addEventListener('change', () => { cl.account = $('c-account').value; loadCloneAccount(); });
  $('c-search').addEventListener('input', () => { cl.query = $('c-search').value; renderClone(); });
  $('c-name').addEventListener('input', () => { cl.name = $('c-name').value; cl.nameTouched = true; renderClone(); });
  $('c-folder').addEventListener('click', cloneChooseFolder);
  $('clone-go').addEventListener('click', cloneGo);
  $('hist-q').addEventListener('input', () => { insp.search.query = $('hist-q').value; searchSoon(); });
  $('hist-q').addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && insp.search.query) { event.stopPropagation(); clearSearch(); }
    if (event.key === 'Enter') { clearTimeout(insp.search.timer); runSearch(); }
  });
  $('hist-field').addEventListener('change', () => { insp.search.field = $('hist-field').value; runSearch(); });
  $('hist-scope').addEventListener('change', () => { insp.search.allBranches = $('hist-scope').value === 'all'; runSearch(); });
  $('hist-clear').addEventListener('click', clearSearch);
  $('cm-back').addEventListener('click', () => showPage('history'));
  $('cm-newer').addEventListener('click', () => stepCommit(-1));
  $('cm-older').addEventListener('click', () => stepCommit(1));
  $('fl-back').addEventListener('click', () => showPage(insp.fileFrom === 'commit' && insp.commitId ? 'commit' : 'history'));
  $('fl-tab-history').addEventListener('click', () => setFileTab('history'));
  $('fl-tab-blame').addEventListener('click', () => setFileTab('blame'));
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
  $('nav-pipelines').addEventListener('click', showPipelines);
  $('pl-scope-branch').addEventListener('click', () => { pl.scope = 'branch'; pl.runId = null; plLoad(); });
  $('pl-scope-all').addEventListener('click', () => { pl.scope = 'all'; pl.runId = null; plLoad(); });
  $('pl-refresh').addEventListener('click', () => plLoad());
  $('pl-start').addEventListener('click', plOpenForm);
  $('pl-form').addEventListener('submit', plDispatch);
  $('pl-remove').addEventListener('click', plRemoveToken);
  window.addEventListener('tak:pl-tick', () => { if (plVisible()) plLoad(true); });
  // Zonder focus ververst de pagina niet; terug in het venster haalt hij bij als het nodig is.
  window.addEventListener('blur', () => { state.focused = false; clearTimeout(pl.timer); });
  window.addEventListener('focus', () => {
    state.focused = true;
    if (!plVisible()) return;
    if (Date.now() - pl.loaded > PL_ACTIVE_MS) plLoad(true);
    else plSchedule();
  });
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
