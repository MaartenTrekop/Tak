# The UI (web/)

Tak's UI, in Angular (TypeScript). Until November 2026 it was a standalone script without a
build step (`ui/`); on 23 November 2026 this version became the UI and `ui/` was removed.

- Build: `npm ci` and `npm run build` in `web/`. Tauri bundles `web/dist` (`app/tauri.conf.json`).
- Test: after building, `npm test` in `uitest/` (smoke test with a fake Rust side).
- Screenshots for the site: `python tools/screenshots/make.py`, also after building.

## Structure

- `core/`: the shared state (`store.ts`, signals), language (`i18n.ts` + `text.ts`), the Rust side
  (`tauri.ts`), preferences, messages and menus (`ui.ts`), opening and workspaces (`workspace.ts`),
  the daily work (`work.ts`), pages and back/forward (`nav.ts`), the folder with repositories
  (`found.ts`), and `sync-events.ts` (see below).
- `top-bar/`, `sidebar/`: the top bar and the branch list.
- `pages/`: one folder per page, with a component and a service where needed (history, rules,
  terminal, commit and file, conflicts, cleanup, pipelines).
- `dialogs/`: the dialogs. `dialogs.service.ts` + `act-dialog.ts` make up the single action dialog
  (branch, merge, stash, reset…); `manage.service.ts` fills it.
- `shared/`: icons, diff lines, the repository lists, keyboard shortcuts and small helpers.

## Conventions

- Language: the English text is the key, `NL` translates it, `NOTICES` translates per code,
  `{placeholder}` gets filled in, and switching takes effect immediately. No Angular i18n or library.
- Every interaction re-renders right away (`SyncEvents`, a plugin for Angular events). This way code
  that reads the UI right after a click (focus, the smoke test) already sees the new UI.
- One bundle without lazy loading; the smoke test loads `main.js` as a plain script.
- CSP: no inline scripts or event attributes (`inlineCritical` is off).
- A terminal on `window.Terminal` takes precedence over the bundled xterm (the smoke test uses that).
