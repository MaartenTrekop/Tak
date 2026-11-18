# Overzetten van ui/ (vanilla JS) naar web/ (Angular)

Branch `angular`. De gebruiker wil dit eerst op een aparte branch; niet samenvoegen zonder akkoord.

Doel: hetzelfde gedrag, dezelfde id's, klassen en teksten als `ui/`, zodat de rooktest
(`uitest/smoke.mjs`) ongewijzigd tegen de Angular-build kan draaien (`TAK_UI=web`).

Afspraken:
- Vertaling werkt precies als nu: Engelse tekst is de sleutel, `NL` vertaalt, `NOTICES` per code,
  `{plek}` invullen, taal wisselt meteen. Geen Angular i18n, geen bibliotheek. Zie `core/i18n.ts`.
- Geen lazy loading (één bundel), zodat de rooktest de build als één script kan laden.
- Na elk DOM-event rendert de app meteen (`ApplicationRef.tick()` in een listener op document),
  zodat code die direct na `click()` het scherm leest hetzelfde ziet als in de oude versie.
- CSP: geen inline scripts of event-attributen (`inlineCritical` staat uit).

## Stand per onderdeel van ui/app.js

| Regels (oud) | Onderdeel | Nieuw | Stand |
|---|---|---|---|
| 1–110 | prefs, taal, state | core/prefs.ts, core/i18n.ts, core/store.ts | |
| 108–200 | bouwstenen, iconen, when | shared/icon.ts, shared/format.ts | |
| 200–310 | meldingen, act, openRepo | core/toast.ts, core/repo.ts | |
| 311–410 | werkplekken | core/workspace.ts | |
| 409–495 | map met repositories | core/found.ts, ui: found-list | |
| 496–525 | ticketnummer | history/commit-box | |
| 526–670 | acties (stage, commit, fetch, …), pins | core/repo.ts, sidebar | |
| 669–780 | menu's, kop | top-bar | |
| 780–940 | branchlijst | sidebar/branch-groups | |
| 940–1000 | remote branch zoeken | dialogs/find | |
