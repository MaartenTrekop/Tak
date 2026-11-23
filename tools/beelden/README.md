# Schermafdrukken voor de productsite

`maak.py` maakt de beelden in `docs/beelden/`. Het opent het echte scherm (de build in `web/dist`, eerst `npm run build` in `web/`) in een browser. De Rust-kant wordt nagebootst met `mock.js`, met verzonnen voorbeeldgegevens, en het script klikt naar elk scherm.

## Gebruik

Vanuit de map van de repository:

```sh
pip install playwright pillow
python -m playwright install chromium   # alleen nodig zonder eigen Chrome
python tools/beelden/maak.py            # alle schermen
python tools/beelden/maak.py cleanup    # alleen dit scherm
```

Wil je een eigen Chrome of Edge gebruiken, zet dan `CHROME` op het pad van het programma, bijvoorbeeld:

```powershell
$env:CHROME = "C:\Program Files\Google\Chrome\Application\chrome.exe"
```

De schermen zijn `history`, `history-light`, `commit`, `cleanup`, `conflicts`, `pipelines` en `rules`.

## Wanneer opnieuw maken

Maak de beelden opnieuw na een release die het scherm verandert, en commit ze samen met die release. Gaat er iets mis omdat een knop of id in `web/` anders heet, pas dan `naar_scherm` in `maak.py` aan. Nieuwe gegevens, bijvoorbeeld een extra branch, zet je in `mock.js`.
