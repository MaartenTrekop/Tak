# Tak

Een eigen git client in Rust (werknaam "Tak"). De client roept de `git` CLI aan en implementeert git niet opnieuw.

## Stand

Stap 1: de git-laag die leest.

- `status`: huidige branch, upstream, vooruit/achter en lokale wijzigingen (gestaged, niet gestaged, hernoemd, conflict)
- `branches`: lokale en remote branches met vooruit/achter
- `log`: commits met ouders en labels voor HEAD, branches en tags

## Proberen

Rust en git zijn nodig.

```
cargo test
cargo run -- status /pad/naar/een/repo
cargo run -- branches /pad/naar/een/repo
cargo run -- log /pad/naar/een/repo 20
```

## Opbouw

- `src/git/`: de enige plek waar `git` wordt uitgevoerd, met een parser per commando
- `src/main.rs`: kleine opdrachtregel om de git-laag te proberen
- `tests/echte_repo.rs`: tests tegen een echte, tijdelijke repository
