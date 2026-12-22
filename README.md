```diff
- WARNING this is completly vibe coded, this was your warning
```

# Tak

**A calm, safe desktop git client, built in Rust on top of git itself.**

[![CI](https://github.com/MaartenTrekop/Tak/actions/workflows/ci.yml/badge.svg)](https://github.com/MaartenTrekop/Tak/actions/workflows/ci.yml)

![The Tak window: branches grouped by type and team, local changes with a per-line preview, and the history with its commit graph](docs/images/history.webp)

Tak does not reimplement git. Every action runs the real `git` on your machine, without a shell and without interactive prompts, and Tak shows you what will happen before anything changes. The UI is in English by default; Dutch is available in Settings.

- [Features](#features)
- [Download](#download)
- [Using Tak](#using-tak)
- [Command line](#command-line)
- [Building from source](#building-from-source)
- [Project layout](#project-layout)
- [Releasing](#releasing)

## Features

### Safety first

- **Check first, then act.** Every action that changes something shows its consequences up front: commits that only exist on a branch, expected conflicts, pushed commits that would be rewritten.
- **Nothing is ever thrown away for good.** Discarding changes and a hard reset always keep a copy under Stashes first. Removing a repository moves the folder to the trash.
- **A warning before closing.** If the open repository has local changes or commits that are on no remote, Tak asks before it closes. On Windows this also holds back signing out and shutting down: Windows lists Tak with what is not pushed, and you choose. Turn it off in Settings → "When closing Tak".
- **No careless force pushes.** Pull fast-forwards when it can; if your branch and the remote have diverged, it merges the remote in with a merge commit (like Fork) and stops on conflicts. Force push happens only when the branch has diverged, after confirmation, and always with a lease: if someone else pushed in the meantime, nothing is overwritten.
- **Never the wrong remote branch.** Tak pushes, renames and deletes only the remote branch with the same name as yours. A branch that follows another one, such as `feature/x` that tracks `origin/main`, is published under its own name first. The default branch of the remote is never renamed or deleted along with a local branch.
- **Your local versions are safe.** Before a pull, switch, merge, rebase or reset, Tak saves every file you keep local in `.git/tak-kept` and removes that copy only after your version is back in place.
- **Secrets stay where they belong.** SSH goes through your own agent, HTTPS through git's credential helper. A GitHub token is stored in the system's secret store and never written to a file.

### Everyday git

- **History and graph** with branches grouped by type and team (`feature/{team}/…`), pins, and ahead/behind per branch.
- **Local changes** with a preview of the selected file. Stage, unstage or discard per file, per hunk or per line.
- **Commit** with optional push right after, amend the last commit, and the ticket number from the branch name (`HYP-482` in `feature/team/HYP-482-status-filter`) filled in with Tab.
- **Branches:** create, rename (also on the remote), push, delete with undo, and find a remote branch with <kbd>Ctrl</kbd>+<kbd>K</kbd>.
- **Remotes:** add, change the URL, rename and remove (https and ssh only).
- **Stash** everything or only what is staged, then view, restore or drop it.
- **From a commit:** create a branch, cherry-pick, revert, or reset (soft, mixed or hard).
- **Update a branch by dragging:** drop `main` onto another branch and Tak brings that branch up to date (fast-forward or merge commit), without checking it out. Expected conflicts are shown first and nothing changes until you choose to merge and resolve them. Also in the branch menu as *Update with…*.
- **Live feedback on slow actions:** while pushing, fetching, pulling, cloning, creating or deleting a branch on the remote, or running rules, Tak shows the current step ("Pushing feature/x to origin"), git's own progress with a percentage, and how long it has been running.
- **Merge and rebase** with a check beforehand. On conflicts, the Conflicts page shows the common ancestor (A), your side (B) and the incoming side (C) next to each other, like KDiff3: changes from one side are taken over automatically, and per conflict you turn A, B and/or C on (Ctrl+1/2/3). You can also edit by hand or take a whole side per file, then finish or abort. Settings has the older two-sided view as an option.
- **Clean up commits (interactive rebase)** without a text editor: reword, squash, fixup, drop and reorder by dragging. Tak simulates the result first, applies it in one step and offers Undo.
- **Inspect:** search the whole history (<kbd>Ctrl</kbd>+<kbd>F</kbd>) by message, author or file; commit details with diff; file history across renames; blame.

### Beyond the basics

- **Multiple accounts.** Work and personal side by side. Every repository belongs to one account with its own name, email and SSH key, and every account remembers its own repositories, page and branch.
- **Rules.** Let branches keep themselves up to date: pull from the upstream (fast-forward only, also for branches that are not checked out), merge the base branch in, or clean up after a merge. Rules run on demand or after every fetch, never force-push, and stop on a conflict. "Check" is a dry run. Cleaning up also recognises a branch that was squash-merged, and a deleted branch can be brought back from the result.
- **Pull requests** (Azure DevOps). The ones you created and the ones that wait for your vote, across every project of the organization. After a push, Tak offers the page to create a pull request, filled in, on GitHub and Azure DevOps.
- **Pipelines.** Follow and start GitHub Actions, read job logs, re-run failed jobs and cancel runs, without leaving Tak.
- **Clone** from the repository list of your GitHub or Azure DevOps account, or from any https or ssh address.
- **Terminal.** A shell in the repository folder, on a page of its own, to run git commands yourself.
- **Keyboard first.** Shortcuts per platform (press <kbd>?</kbd> for the overview), a context menu everywhere (also via the menu key or <kbd>Shift</kbd>+<kbd>F10</kbd>), and back/forward with the mouse buttons or <kbd>Alt</kbd>+<kbd>←</kbd>/<kbd>→</kbd>.

## Download

Get the latest version from the [releases page](https://github.com/MaartenTrekop/Tak/releases/latest).

| File | For |
|---|---|
| `Tak-<version>-windows-setup.exe` | Windows installer (recommended) |
| `Tak-<version>-windows-portable.exe` | Windows, standalone program without installation |
| `Tak-<version>-macos-arm64.dmg` | macOS, Apple silicon |
| `Tak-<version>-linux-x86_64.AppImage` | Linux, one file without installation |
| `Tak-<version>-linux-amd64.deb` | Debian and Ubuntu |
| `tak-<version>-windows-x86_64.exe`, `tak-<version>-linux-x86_64`, `tak-<version>-macos-arm64` | Command line only |
| `SHA256SUMS.txt` | Checksums of all files |

**Requirements:** git on your `PATH`. On Windows also the WebView2 runtime, which ships with Windows 10 and 11.

Tak is not code-signed, so your system may warn on first start:

- **Windows** (SmartScreen): choose "More info" → "Run anyway".
- **macOS**: open Tak once, then go to System Settings → Privacy & Security and choose "Open Anyway".
- **Linux** (AppImage): make the file executable first, with `chmod +x`.

On Linux, storing tokens needs a Secret Service, such as GNOME Keyring or KWallet.

## Using Tak

### Accounts

Open the account menu at the top right to add accounts and switch between them. When you open a repository, Tak links it to the account that matches the remote (GitHub or Azure DevOps), otherwise to the active account. Opening a repository that belongs to another account switches along. Use "Move … to another account" to fix a wrong link.

Linking writes the name, email and SSH key into the **local** git config of that repository only; your global git config is never touched. For SSH, Tak sets `core.sshCommand` with `IdentitiesOnly=yes`, so the server sees the right key even when your agent holds several. Tak warns if the key file is missing, or if an Azure DevOps account uses a key that is not RSA.

Per account you can choose a folder where your repositories live (repository menu → "Choose folder…"). Tak lists the repositories in it, up to two levels deep, and clones into it by default.

### Pipelines and cloning from GitHub

Paste a GitHub token once per account on the Pipelines page or in the clone dialog. A fine-grained token with access to the repository and the permissions *Actions: read and write*, *Contents: read* and *Metadata: read* is enough; a classic token needs the `repo` scope.

Tak validates the token with GitHub and stores it in Windows Credential Manager, the macOS Keychain or the Secret Service on Linux. The UI never gets it back. Refreshing is deliberately calm: only while the Pipelines page is open and the window has focus, every 30 seconds while a run is in progress and every 2 minutes otherwise, using ETags so unchanged responses do not count against your rate limit.

### Cloning from Azure DevOps or an address

For an Azure DevOps account, the clone dialog asks once for the organization (the name, or `https://dev.azure.com/<organization>`) and a personal access token with the scope *Code: Read*. Tak checks them by listing the repositories of the organization and keeps both in the same secret store as the GitHub tokens.

Cloning goes over SSH if the account has a key. Otherwise it goes over HTTPS, and git gets the token as an `Authorization` header through `GIT_CONFIG_*` environment variables: only for that one clone, not in the process list and not written to the repository's config. Later fetches and pushes use git's own credential manager, as for any other repository.

"From an address" clones any https or ssh address with the chosen account and links the clone to it. For an HTTPS address on Azure DevOps it uses the account's token if there is one; Tak warns if the address is on another service than the account.

### Rules

Rules live per repository in `.git/tak-rules`, so they never end up in a commit. A branch that is not checked out is updated without touching your working tree. Rules never do anything that needs a force push.

### Optional features

Settings → "Extra features" switches Terminal, Pipelines, Rules and Amend on or off. A feature that is off disappears from the menu and stops working in the background (for example, Pipelines no longer contacts GitHub). Everything is on by default.

## Command line

The `tak` command line is a small front end to the same git layer, mainly for trying it out.

```sh
tak status   [path]
tak branches [path]
tak log      [path] [count]

tak [-C path] fetch
tak [-C path] pull                       # fast-forward, or merge when diverged
tak [-C path] push                       # never with force
tak [-C path] stage   <files…|--all>
tak [-C path] unstage <files…|--all>
tak [-C path] commit -m <message> [--push]
tak [-C path] switch <branch>

tak account list
tak account add <id> --name <name in commits> --email <email> --provider <github|azure|other> \
                     [--ssh-key <path>] [--username <username>]
tak account remove <id>
tak account use <id> [path]              # link a repository to an account
tak account show [path]                  # which account belongs to this repository
tak account clear [path]                 # remove the link
```

Profiles are stored in `~/.config/tak/accounts`, or in the file set in `TAK_CONFIG`. A profile holds no secrets.

## Building from source

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22 and git.

```sh
# Library and command line
cargo test --all-features
cargo run -- status /path/to/repo

# UI (Angular, in web/)
cd web
npm ci
npm run build

# UI smoke test against a fake Rust side (after building the UI)
cd ../uitest
npm ci
npm test

# Desktop app (Tauri, in app/; bundles web/dist)
cd ../app
npx @tauri-apps/cli@2 build
```

`cargo build` and `cargo test` in the repository root only build the library and the command line, so no desktop libraries are needed for them. The desktop app is the `tak-gui` crate in `app/`.

Cargo features of the library:

| Feature | What it adds |
|---|---|
| `terminal` | The built-in terminal (pseudo terminal via `portable-pty`) |
| `github` | The GitHub Actions client (HTTPS via `ureq` with the system's certificates and proxy) |
| `azure` | Listing the Git repositories of an Azure DevOps organization (same HTTPS stack) |

CI (`.github/workflows/ci.yml`) checks formatting and clippy, runs the tests on Linux, Windows and macOS, runs the UI smoke test, and builds the Windows desktop app and installer.

## Project layout

| Path | What |
|---|---|
| `src/git/` | The only place where `git` is run. `run.rs` executes git (no shell, no prompts, fixed language); one parser per read command (`status.rs`, `branches.rs`, `log.rs`, `diff.rs`, `graph.rs`); `write.rs`, `clone.rs`, `patch.rs` (per-line staging), `inspect.rs`, `cleanup.rs` (interactive rebase), `refs.rs` (work on branches that are not checked out) and `manage/` (branches, remotes, stash, reset, cherry-pick, merge, rebase, conflicts) |
| `src/accounts.rs` | Profiles, linking a repository to an account, and choosing the account when a repository is opened |
| `src/rules.rs` | Rules, their storage and execution with dry run |
| `src/github/` | GitHub Actions client (feature `github`) |
| `src/azure/` | Azure DevOps client for the clone dialog (feature `azure`) |
| `src/terminal.rs` | A program in a pseudo terminal (feature `terminal`) |
| `src/main.rs` | The `tak` command line |
| `app/` | The desktop app: a thin layer of Tauri commands on top of the library, one file per topic |
| `web/` | The UI in Angular (TypeScript). See [`web/ARCHITECTURE.md`](web/ARCHITECTURE.md) |
| `uitest/` | Smoke test of the UI with a fake Rust side |
| `tests/` | Integration tests against real, temporary repositories |
| `docs/` | The product site, deployed to GitHub Pages |
| `tools/screenshots/` | Generates the screenshots for the site |
| `release-notes/` | Release notes per version |

Unit tests live in a `tests.rs` file next to each module.

## Releasing

1. Set the version in `Cargo.toml`, `app/Cargo.toml` and `app/tauri.conf.json`.
2. Write `release-notes/v<version>.md`.
3. Push a tag `v<version>`, or start the "Release" workflow by hand.

The workflow checks that the versions match, builds everything, attaches the files with checksums to a draft release, and publishes it only when all builds have succeeded.
