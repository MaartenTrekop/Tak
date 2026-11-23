# Het scherm (web/)

Het scherm van Tak, in Angular (TypeScript). Tot november 2026 was het een los script zonder
bouwstap (`ui/`); op 23 november 2026 is deze versie het scherm geworden en is `ui/` weggehaald.

- Bouwen: `npm ci` en `npm run build` in `web/`. Tauri neemt `web/dist` mee (`app/tauri.conf.json`).
- Testen: na het bouwen `npm test` in `uitest/` (rooktest met een nagebootste Rust-kant).
- Schermafdrukken voor de site: `python tools/beelden/maak.py`, ook na het bouwen.

## Opbouw

- `core/`: de gedeelde stand (`store.ts`, signals), taal (`i18n.ts` + `text.ts`), de Rust-kant
  (`tauri.ts`), voorkeuren, meldingen en menu's (`ui.ts`), openen en werkplekken (`workspace.ts`),
  het dagelijkse werk (`work.ts`), pagina's en terug/vooruit (`nav.ts`), de map met repositories
  (`found.ts`), en `sync-events.ts` (zie hieronder).
- `top-bar/`, `sidebar/`: de bovenbalk en de branchlijst.
- `pages/`: één map per pagina, met een component en zo nodig een service (historie, regels,
  terminal, commit en bestand, conflicten, opschonen, pipelines).
- `dialogs/`: de vensters. `dialogs.service.ts` + `act-dialog.ts` vormen het ene actievenster
  (branch, merge, stash, reset…); `manage.service.ts` vult het.
- `shared/`: iconen, diff-regels, de lijsten met repositories, sneltoetsen en kleine hulpfuncties.

## Afspraken

- Taal: de Engelse tekst is de sleutel, `NL` vertaalt, `NOTICES` per code,
  `{plek}` invullen, en wisselen werkt meteen. Geen Angular i18n of bibliotheek.
- Elke handeling tekent meteen bij (`SyncEvents`, een plugin voor Angular-events). Zo ziet code die
  direct na een klik het scherm leest (focus, de rooktest) al het nieuwe scherm.
- Eén bundel zonder lazy loading; de rooktest laadt `main.js` als gewoon script.
- CSP: geen inline scripts of event-attributen (`inlineCritical` staat uit).
- Een terminal op `window.Terminal` gaat voor op de meegebundelde xterm (de rooktest gebruikt dat).
