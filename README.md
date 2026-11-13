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

- `src/git/`: de enige plek waar `git` wordt uitgevoerd, met een parser per leescommando en `write.rs` voor de acties
- `src/accounts.rs`: profielen en de koppeling van een repository aan een account
- `src/main.rs`: kleine opdrachtregel om de git-laag te proberen
- `tests/`: tests tegen een echte, tijdelijke repository en een echt accountbestand
