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

## Proberen

Rust en git zijn nodig.

```
cargo test
cargo run -- status /pad/naar/een/repo
cargo run -- branches /pad/naar/een/repo
cargo run -- log /pad/naar/een/repo 20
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

- `src/git/`: de enige plek waar `git` wordt uitgevoerd, met een parser per commando
- `src/accounts.rs`: profielen en de koppeling van een repository aan een account
- `src/main.rs`: kleine opdrachtregel om de git-laag te proberen
- `tests/`: tests tegen een echte, tijdelijke repository en een echt accountbestand
