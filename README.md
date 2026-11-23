# Tak

Een eigen git client in Rust (werknaam "Tak"). De client roept de `git` CLI aan en implementeert git niet opnieuw.

## Stand

Stap 1: de git-laag die leest.

- `status`: huidige branch, upstream, vooruit/achter en lokale wijzigingen (gestaged, niet gestaged, hernoemd, conflict)
- `branches`: lokale en remote branches met vooruit/achter
- `log`: commits met ouders en labels voor HEAD, branches en tags

Stap 2: accounts.

- profielen opslaan (naam, e-mail, provider, optioneel een SSH-sleutel en gebruikersnaam)
- een repository aan een account koppelen: naam, e-mail en sleutel komen in de lokale git-config van die repository
- een passend account voorstellen op basis van de remote (GitHub of Azure DevOps)
- waarschuwen als de sleutel ontbreekt, of als Azure DevOps een sleutel krijgt die geen RSA is

Een profiel bevat geen geheimen. De sleutel blijft bij de SSH-agent en tokens blijven bij git's credential helper.

Stap 3: schrijven.

- `fetch`: alle remotes ophalen, zonder een lokale branch te wijzigen
- `pull`: alleen fast-forward; zijn lokaal en remote uit elkaar gegroeid, dan verandert er niets
- `push`: nooit met force; een nieuwe branch krijgt bij de eerste push een upstream
- `stage` en `unstage` per bestand of alles, `commit` met optioneel direct pushen
- `switch`: wisselen van branch; een remote branch wordt een lokale branch die de remote volgt

Stap 4: het programma met venster (Tauri).

- Historie-pagina: branches links (vastpinnen, inklappen), commitlijst met graph, lokale wijzigingen met stagen en committen
- repository kiezen en onthouden, account per repository in de bovenbalk, accounts beheren
- ophalen, pullen, pushen en uitchecken vanuit het scherm, lichte en donkere modus

Stap 5: Engels als standaardtaal en de ingebouwde terminal.

- het programma is standaard Engels; via Settings kies je Nederlands. Meldingen van de Rust-kant hebben een vaste code en worden in het scherm vertaald
- terminal onderaan het venster met tabbladen `lazygit` en `shell`, in de map van de repository; lazygit moet zelf geïnstalleerd zijn
- de opdrachtregel `tak` spreekt Engels

Stap 6: regels en het bestandsvoorbeeld.

- regels houden branches bij: vooruitzetten naar de upstream, de basisbranch erin mergen, of opruimen na een merge
- een regel force-pusht nooit en stopt bij een conflict of een uiteengelopen branch; "Check" is een droogloop die niets wijzigt
- een branch die niet is uitgecheckt wordt bijgewerkt zonder de werkmap aan te raken
- regels draaien op verzoek of na elke keer ophalen, en staan per repository in `.git/tak-rules`
- naast de bestandenlijst staat een voorbeeld van de wijzigingen in het geselecteerde bestand

Stap 7: afwerking.

- de terminal is een eigen pagina (History, Rules, Terminal in het menu links) in plaats van een balk onderaan
- automatisch ophalen in Settings (uit, of elke 5, 15 of 30 minuten); daarna draaien de regels die op ophalen wachten
- de laatste uitkomst per regel wordt per repository onthouden
- GitHub Actions bouwt ook een installatieprogramma voor Windows (artifact `tak-installer-windows`)

Nog niet: rebasen als regel (daar is een force-push voor nodig), ondertekenen van het programma, en inloggen bij GitHub of Azure DevOps voor pull requests.

## Downloaden

De laatste versie staat op de [releases-pagina](https://github.com/MaartenTrekop/git-client-rust/releases/latest). Voor Windows is `Tak-<versie>-windows-setup.exe` de installer.

Een nieuwe release maken: zet de versie in `Cargo.toml`, `app/Cargo.toml` en `app/tauri.conf.json`, schrijf `release-notes/v<versie>.md` en push een tag `v<versie>` (of start de workflow "Release" met de hand). De workflow bouwt alles, hangt de bestanden met controlegetallen aan de release en publiceert die pas als alle builds geslaagd zijn.

## Programma met venster

GitHub Actions bouwt bij elke push `tak-gui.exe` voor Windows (artifact `tak-venster-windows`) en een installatieprogramma (artifact `tak-installer-windows`).
Het programma heeft git nodig, en de WebView2-runtime die bij Windows 10 en 11 hoort.

Zelf bouwen kan met Node en Rust:

```
cd app
npx @tauri-apps/cli@2 build
```

## Historie doorzoeken en commits bekijken

- **Zoeken:** boven de historie staat een zoekbalk (Ctrl+F). Zoek in berichten, auteurs, bestandsnamen of alles tegelijk, in alle branches of alleen de huidige. Git zoekt in de hele historie, niet alleen in de 300 geladen commits; hoofdletters tellen niet en de tekst is letterlijk.
- **Commitdetails:** een klik op een commit toont bericht, auteur, datum, hash (te kopiëren), ouders, branches en tags, de gewijzigde bestanden met +/− en de wijzigingen per bestand. Bij een merge zijn dat de wijzigingen ten opzichte van de eerste ouder.
- **Bestand:** vanuit een commit open je de historie van een bestand (ook van voor een hernoeming) en blame: per regel de commit die hem het laatst veranderde.

## Branches, remotes en wijzigingen beheren

- **Branches:** de knop + naast "Find remote branch…" (Ctrl+B) maakt een branch, vanaf de huidige branch, een andere branch of een commit; optioneel meteen pushen. Het ⋯-menu per branch kan uitchecken, een branch vanaf daar maken, mergen of rebasen, hernoemen (ook op de remote), pushen en verwijderen. Voor verwijderen toont Tak welke commits alleen op die branch staan, en direct erna kun je het ongedaan maken.
- **Remotes:** via het repositorymenu → Remotes… voeg je remotes toe (alleen https en ssh), wijzig je het adres, hernoem of verwijder je ze.
- **Opzijzetten (stash):** "Put aside…" (Ctrl+Shift+S) zet lokale wijzigingen opzij; ze staan onder Stashes in de zijbalk, waar je ze bekijkt, terughaalt of weggooit.
- **Weggooien:** per bestand of alles. Tak zet eerst altijd een kopie bij Stashes, zodat je je kunt bedenken.
- **Per regel stagen:** in het voorbeeld kies je regels met een vinkje, of een heel blok, en stage, unstage of gooi je alleen die weg. Wissel tussen "Not staged" en "Staged".
- **Laatste commit aanpassen (amend):** het vinkje onder het commitbericht. Is de commit al gepusht, dan waarschuwt Tak.
- **Force push:** alleen als de branch en de remote uit elkaar zijn gelopen, na bevestiging, en altijd met een lease: heeft iemand anders intussen gepusht, dan wordt er niets overschreven.
- **Vanaf een commit:** branch maken, cherry-pick, revert en terugzetten (soft, mixed of hard; bij hard bewaart Tak je lokale wijzigingen eerst). Elke actie toont vooraf wat er gebeurt, ook of er conflicten verwacht worden.
- **Mergen en rebasen** met een controle vooraf. Bij conflicten opent de pagina Conflicten: kies per blok jouw versie, de binnenkomende of allebei, pas het resultaat met de hand aan, of kies een hele kant per bestand. Daarna Afronden, of Afbreken om alles terug te zetten.
- **Repository verwijderen:** het prullenbakje bij een repository in het repositorymenu. Alleen uit de lijst halen, of de hele map naar de prullenbak, met eerst een overzicht van wat niet gepusht is.

## Accounts: werk en privé gescheiden

- Elk account heeft zijn eigen werkplek: de lijst met repositories, de laatst geopende repository, de pagina waar je was (Historie, Regels of Pipelines) en de geselecteerde branch.
- Wisselen gaat via het accountmenu rechtsboven ("Switch account"). Tak opent dan waar je bij dat account gebleven was.
- Een repository hoort altijd bij één account. Bij het openen koppelt Tak hem aan het account dat bij de remote past, anders aan het actieve account. Opent je een repository van een ander account, dan wisselt Tak mee.
- Verkeerd ingedeeld? In hetzelfde menu: "Move … to another account".
- De eerste keer verdeelt Tak de eerder geopende repositories over de accounts: naar het gekoppelde account, anders naar het account dat bij de remote past, anders naar het eerste account.
- Zonder accounts werkt Tak zoals eerst, met één lijst.
- Per account kies je een map waar je repositories al staan (repositorymenu → "Choose folder…"). Tak zoekt daarin tot twee niveaus diep naar repositories en toont ze in het repositorymenu en op het beginscherm, met zoeken. Klonen gaat standaard naar die map.

## Extra onderdelen aan of uit

In Settings → "Extra features" zet je Terminal, Pipelines en Regels aan of uit. Staat een onderdeel uit, dan verdwijnt het uit het menu (bij Terminal ook de knop "Open in lazygit"). Pipelines vraagt GitHub dan niets meer, en regels draaien niet meer na het ophalen; ze blijven wel bewaard. Standaard staat alles aan.

## Ticketnummer in het commitbericht

Heet de branch bijvoorbeeld `HYP-482-status-filter` of `feature/hypotheken/HYP-482-status-filter`, dan staat `HYP-482` als voorbeeld in het commitveld. Druk in het lege veld op Tab en Tak zet `HYP-482 ` erin; daarna typ je de rest. Met tekst in het veld werkt Tab gewoon. Namen als `release-2026` tellen niet als ticket.

## Commits opschonen (interactieve rebase)

- Start via de rechtermuisknop op een commit ("Clean up from here…"), de commitpagina, of het ⋯-menu van de huidige branch ("Clean up commits…"; begint bij de oudste commit die nog niet gepusht is).
- Per commit: houden, bericht aanpassen, samenvoegen (squash), fixup of weglaten. Verplaatsen met slepen, de pijlknoppen of Alt+↑/↓. Nieuwste staat bovenaan, zoals in de historie.
- Commits met "fixup! …" of "squash! …" staan meteen bij hun commit. Zo'n commit maak je met de rechtermuisknop op een commit → "Fixup for this commit" (gebruikt de gestagede wijzigingen).
- Tak speelt alles eerst na zonder iets te veranderen en toont het resultaat: verwachte conflicten, of de bestanden aan het eind gelijk blijven en of gepushte commits herschreven worden.
- Zonder conflicten zet Tak de branch in één stap op het resultaat; "Undo" in de melding zet het terug. Met conflicten loopt een gewone rebase en neemt de pagina Conflicten het over. Git opent nooit een editor.
- Mergecommits in het bereik en de allereerste commit van de repository kunnen niet mee.

## Pipelines (GitHub Actions)

De pagina Pipelines toont de runs van GitHub Actions voor de open repository, met jobs en logs. Je kunt er een workflow starten (als die `workflow_dispatch` heeft), mislukte jobs opnieuw laten draaien en een run annuleren.

- **Token:** per account plak je één keer een GitHub-token op de pagina. Een fine-grained token met toegang tot de repository en de rechten *Actions: lezen en schrijven* en *Contents: lezen* is genoeg; een klassiek token heeft de scope `repo` nodig.
- **Opslag:** Tak controleert het token bij GitHub en bewaart het in de geheimenopslag van het systeem: Windows Referentiebeheer, de macOS-sleutelhanger of de Secret Service op Linux. Het scherm krijgt het token daarna nooit meer terug, en het staat in geen enkel bestand van Tak. Verwijderen kan op de pagina.
- **Verversen:** alleen als de pagina open is en het venster de focus heeft, elke 30 seconden zolang er een run loopt en anders elke 2 minuten. Tak vraagt met een ETag; een onveranderd antwoord kost bij GitHub geen verzoek van het tegoed. Daarnaast kijkt Tak één keer bij het openen van een repository en na het ophalen, voor het getal bij Pipelines in het menu.

## Klonen

Via het repositorymenu of het welkomstscherm kies je **Klonen…**. Voor een GitHub-account toont Tak de repositories die het token van dat account kan zien (hetzelfde token als voor Pipelines; minstens leesrecht op Metadata). Je kiest een repository, een map en een mapnaam.

Tak kloont via SSH met de sleutel van het account als het account er een heeft, en anders via HTTPS met de credential manager van Git. De nieuwe repository wordt meteen aan het account gekoppeld en geopend. Alleen https- en ssh-adressen zijn toegestaan, en de mapnaam mag nog niet bestaan. Voor Azure DevOps-accounts is er nog geen lijst.

## Proberen

Rust en git zijn nodig.

```
cargo test
cargo run -- status /pad/naar/een/repo
cargo run -- branches /pad/naar/een/repo
cargo run -- log /pad/naar/een/repo 20
```

Schrijven (met `-C` kies je de repository):

```
cargo run -- -C /pad/naar/een/repo fetch
cargo run -- -C /pad/naar/een/repo pull
cargo run -- -C /pad/naar/een/repo stage src/bestand.rs
cargo run -- -C /pad/naar/een/repo commit -m "bericht" --push
cargo run -- -C /pad/naar/een/repo switch origin/feature/x
```

Accounts:

```
cargo run -- account add werk --name "Jouw Naam" --email jij@werk.example --provider azure --ssh-key ~/.ssh/id_rsa_werk
cargo run -- account add prive --name "Jouw Naam" --email jij@prive.example --provider github
cargo run -- account list
cargo run -- account show /pad/naar/een/repo
cargo run -- account use werk /pad/naar/een/repo
cargo run -- account clear /pad/naar/een/repo
```

De profielen staan in `~/.config/tak/accounts` (of in het bestand uit `TAK_CONFIG`).

## Opbouw

- `src/git/`: de enige plek waar `git` wordt uitgevoerd
  - `run.rs` voert git uit (zonder shell, zonder prompts), `error.rs` bevat de fouten en weigerredenen
  - een parser per leescommando (`status.rs`, `branches.rs`, `log.rs`, `diff.rs`, `graph.rs`)
  - `write.rs` voor stagen, committen, fetch, pull, push en wisselen; `clone.rs` voor klonen
  - `manage/` voor branches, remotes, opzijzetten, reset, cherry-pick, merge, rebase en conflicten
  - `refs.rs` met bouwstenen voor branches die niet uitgecheckt zijn (proefmerge, verplaatsen met controle)
  - `inspect.rs` voor commitdetails, zoeken, bestandshistorie en blame; `cleanup.rs` voor commits opschonen
- `src/rules.rs`: de regels, hun opslag en de uitvoering met droogloop (via de git-laag)
- `src/terminal.rs`: een programma in een pseudo-terminal (feature `terminal`)
- `src/accounts.rs`: profielen, de koppeling van een repository aan een account en de keuze welk account een repository bij het openen krijgt
- `src/github/`: de client voor GitHub Actions (feature `github`); `app/src/pipelines.rs` bewaart het token en koppelt de client aan het scherm
- `app/`: het programma met venster; een dunne laag Tauri-commando's bovenop de bibliotheek, per onderwerp een bestand (`repo.rs`, `accounts.rs`, `manage.rs`, `rules.rs`, `terminal.rs`, …)
- `web/`: het scherm, in Angular (TypeScript); bouwen met `npm run build` in `web/`, het venster neemt `web/dist` mee. Zie `web/MIGRATIE.md`
- `ui/`: het oude scherm zonder bouwstap; nog gebruikt door de rooktest en het script voor de schermafdrukken
- `uitest/`: rooktest van het scherm met een nagebootste Rust-kant
- `src/main.rs`: kleine opdrachtregel om de git-laag te proberen
- `tests/`: integratietests tegen een echte, tijdelijke repository en een echt accountbestand
- `<module>/tests.rs`: unit tests van een module, in een eigen bestand naast de code
