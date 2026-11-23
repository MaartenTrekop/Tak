"""Maakt de schermafdrukken voor de productsite (docs/beelden/*.webp).

Opent het echte scherm (de build in web/dist) in een browser, met een nagebootste Rust-kant
(mock.js) en voorbeeldgegevens, en klikt naar elk scherm.

Gebruik (vanuit de map van de repository, na `npm run build` in web/):
    pip install playwright pillow
    python -m playwright install chromium     # alleen nodig zonder eigen Chrome
    python tools/beelden/maak.py               # alle schermen
    python tools/beelden/maak.py cleanup rules # alleen deze

Met de omgevingsvariabele CHROME kies je een eigen Chrome of Edge, bijvoorbeeld
CHROME="C:/Program Files/Google/Chrome/Application/chrome.exe".
"""

import functools
import io
import os
import sys
import threading
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from PIL import Image
from playwright.sync_api import sync_playwright

HIER = Path(__file__).resolve().parent
REPO = HIER.parent.parent
DIST = REPO / 'web' / 'dist'
MOCK = HIER / 'mock.js'
UIT = REPO / 'docs' / 'beelden'

# Zelfde maat als het ontwerp (16:10).
VENSTER = {'width': 1984, 'height': 1240}
SCHERMEN = ['history', 'history-light', 'commit', 'cleanup', 'conflicts', 'pipelines', 'rules']
BRANCH = 'feature/TRAIL-142-offline-maps'


def klik_menu(pg, branch, begin):
    """Opent het ⋯-menu van een branch en kiest het item dat met `begin` begint."""
    pg.evaluate("b => [...document.querySelectorAll('.branch-more')].find(x => x.dataset.branch === b).click()", branch)
    pg.wait_for_timeout(200)
    pg.evaluate("t => [...document.querySelector('.branch-menu').querySelectorAll('button')].find(x => x.textContent.startsWith(t)).click()", begin)


def klik_knop(pg, binnen, tekst, nummer=0):
    pg.evaluate(
        "([s, t, n]) => [...document.querySelectorAll(s + ' button')].filter(b => b.textContent === t)[n].click()",
        [binnen, tekst, nummer],
    )


def naar_scherm(pg, naam):
    if naam == 'history':
        pg.click('.file >> nth=1')
    elif naam == 'commit':
        pg.click('#commit-list .commit >> nth=0')
    elif naam == 'cleanup':
        klik_menu(pg, BRANCH, 'Clean up commits')
        pg.wait_for_timeout(800)
        klik_knop(pg, '#page-cleanup', 'Fixup', 0)  # WIP
        pg.wait_for_timeout(400)
        klik_knop(pg, '#page-cleanup', 'Fixup', 3)  # typo
    elif naam == 'conflicts':
        klik_menu(pg, 'main', 'Merge into')
        pg.wait_for_timeout(500)
        pg.evaluate("""window.__setSnap({
            operation: { kind: 'merge', conflicts: ['src/map/offline-store.ts'], step: null, steps: null, message: '' },
            changes: [
              { path: 'src/map/offline-store.ts', originalPath: null, staged: null, unstaged: 'modified', conflicted: true },
              { path: 'src/map/regions.ts', originalPath: null, staged: 'added', unstaged: null, conflicted: false },
            ] })""")
        klik_knop(pg, '#act-buttons', 'Merge')
        pg.wait_for_timeout(900)
        klik_knop(pg, '#page-conflicts', 'Your branch')
    elif naam == 'pipelines':
        pg.click('#nav-pipelines')
        pg.wait_for_timeout(1200)
        pg.locator('.pl-run').nth(1).click()  # de mislukte run, met log
        pg.wait_for_timeout(800)
    elif naam == 'rules':
        pg.click('#nav-rules')
        pg.wait_for_timeout(500)
        klik_knop(pg, '.rule', 'Check', 1)
    else:
        raise SystemExit(f'Onbekend scherm: {naam}. Kies uit: {", ".join(SCHERMEN)}')


def main():
    schermen = sys.argv[1:] or SCHERMEN
    if not (DIST / 'index.html').exists():
        raise SystemExit('web/dist ontbreekt: bouw eerst het scherm met `npm run build` in web/.')
    UIT.mkdir(parents=True, exist_ok=True)
    # Het scherm is een module; die laadt een browser niet vanaf file://, dus een kleine lokale server.
    stil = type('Stil', (SimpleHTTPRequestHandler,), {'log_message': lambda *a: None})
    server = ThreadingHTTPServer(('127.0.0.1', 0), functools.partial(stil, directory=str(DIST)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    ui = f'http://127.0.0.1:{server.server_port}/index.html'
    with sync_playwright() as p:
        chrome = os.environ.get('CHROME')
        browser = p.chromium.launch(executable_path=chrome) if chrome else p.chromium.launch()
        for scherm in schermen:
            thema = 'light' if scherm.endswith('-light') else 'dark'
            naam = scherm.removesuffix('-light')
            # Elk scherm in een eigen context, zodat er niets van het vorige blijft hangen.
            ctx = browser.new_context(viewport=VENSTER, device_scale_factor=1)
            ctx.add_init_script(path=str(MOCK))
            ctx.add_init_script(script=f"""try {{
                localStorage.setItem('tak.account', JSON.stringify('personal'));
                localStorage.setItem('tak.theme', JSON.stringify('{thema}'));
            }} catch (e) {{}}""")
            pg = ctx.new_page()
            pg.on('pageerror', lambda e: print('Fout in het scherm:', e))
            pg.goto(ui)
            pg.wait_for_timeout(300)
            pg.click('#welcome-open')
            pg.wait_for_timeout(600)
            naar_scherm(pg, naam)
            pg.wait_for_timeout(400)
            pg.evaluate("(() => { const t = document.getElementById('toast'); if (t) t.hidden = true; })()")
            png = pg.screenshot()
            doel = UIT / f'{scherm}.webp'
            Image.open(io.BytesIO(png)).convert('RGB').save(doel, 'WEBP', quality=82, method=6)
            print(f'{doel.relative_to(REPO)}  ({doel.stat().st_size // 1024} KB)')
            ctx.close()
        browser.close()


if __name__ == '__main__':
    main()
