# Het scherm in Angular (web/)

Branch `angular`. Eerst testen en vergelijken; pas samenvoegen met main als de gebruiker dat zegt.

## Stand (18 november 2026)

- Alles uit `ui/app.js` is overgezet: dezelfde pagina's, vensters, menu's, sneltoetsen en teksten.
- De rooktest (`uitest/smoke.mjs`, 321 nagebootste commando's) slaagt ongewijzigd tegen beide
  schermen: `npm test` voor `ui/`, `TAK_UI=web npm test` voor `web/` (na `npm run build` in `web/`).
- Schermafdrukken van beide versies met dezelfde nagebootste gegevens zijn gelijk.
- Op deze branch bouwt Tauri `web/dist` als **"Tak (Angular)"** (eigen naam en id), zodat het naast
  de gewone Tak te installeren is. Bij samenvoegen: naam, id en titel in `app/tauri.conf.json` terug
  naar "Tak" / `nl.tak.gitclient`, en `ui/` weghalen.
- `.github/workflows/testversie.yml` maakt bij elke push naar `angular` een voorlopige release
  `angular-testversie` met de Windows-installer en het losse programma.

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

- Taal werkt precies als in `ui/`: de Engelse tekst is de sleutel, `NL` vertaalt, `NOTICES` per code,
  `{plek}` invullen, en wisselen werkt meteen. Geen Angular i18n of bibliotheek.
- Elke handeling tekent meteen bij (`SyncEvents`, een plugin voor Angular-events). Zo ziet code die
  direct na een klik het scherm leest (focus, de rooktest) al het nieuwe scherm.
- Eén bundel zonder lazy loading; de rooktest laadt `main.js` als gewoon script.
- CSP: geen inline scripts of event-attributen (`inlineCritical` staat uit).
- Een terminal op `window.Terminal` gaat voor op de meegebundelde xterm (de rooktest gebruikt dat).
