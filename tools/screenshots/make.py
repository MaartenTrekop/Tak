"""Makes the screenshots for the product site (docs/images/*.webp).

Opens the real UI (the build in web/dist) in a browser, with a fake Rust side
(mock.js) and sample data, and clicks to each screen.

Usage (from the repository root, after `npm run build` in web/):
    pip install playwright pillow
    python -m playwright install chromium          # only needed without your own Chrome
    python tools/screenshots/make.py               # all screens
    python tools/screenshots/make.py cleanup rules # only these

Use the CHROME environment variable to pick your own Chrome or Edge, for example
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

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
DIST = REPO / 'web' / 'dist'
MOCK = HERE / 'mock.js'
OUT = REPO / 'docs' / 'images'

# Same size as the design (16:10).
VIEWPORT = {'width': 1984, 'height': 1240}
SCREENS = ['history', 'history-light', 'commit', 'cleanup', 'conflicts', 'pipelines', 'pulls', 'rules']
BRANCH = 'feature/TRAIL-142-offline-maps'


def click_menu(pg, branch, prefix):
    """Opens the ⋯ menu of a branch and picks the item that starts with `prefix`."""
    pg.evaluate("b => [...document.querySelectorAll('.branch-more')].find(x => x.dataset.branch === b).click()", branch)
    pg.wait_for_timeout(200)
    pg.evaluate("t => [...document.querySelector('.branch-menu').querySelectorAll('button')].find(x => x.textContent.startsWith(t)).click()", prefix)


def click_button(pg, within, text, index=0):
    pg.evaluate(
        "([s, t, n]) => [...document.querySelectorAll(s + ' button')].filter(b => b.textContent === t)[n].click()",
        [within, text, index],
    )


def go_to_screen(pg, name):
    if name == 'history':
        pg.click('.file >> nth=1')
    elif name == 'commit':
        pg.click('#commit-list .commit >> nth=0')
    elif name == 'cleanup':
        click_menu(pg, BRANCH, 'Clean up commits')
        pg.wait_for_timeout(800)
        click_button(pg, '#page-cleanup', 'Fixup', 0)  # WIP
        pg.wait_for_timeout(400)
        click_button(pg, '#page-cleanup', 'Fixup', 3)  # typo
    elif name == 'conflicts':
        click_menu(pg, 'main', 'Merge into')
        pg.wait_for_timeout(500)
        pg.evaluate("""window.__setSnap({
            operation: { kind: 'merge', conflicts: ['src/map/offline-store.ts'], step: null, steps: null, message: '' },
            changes: [
              { path: 'src/map/offline-store.ts', originalPath: null, staged: null, unstaged: 'modified', conflicted: true },
              { path: 'src/map/regions.ts', originalPath: null, staged: 'added', unstaged: null, conflicted: false },
            ] })""")
        click_button(pg, '#act-buttons', 'Merge')
        pg.wait_for_timeout(900)
        pg.click('#cf-pick-B')  # first conflict: your branch; the second stays open
    elif name == 'pipelines':
        pg.click('#nav-pipelines')
        pg.wait_for_timeout(1200)
        pg.locator('.pl-run').nth(1).click()  # the failed run, with its log
        pg.wait_for_timeout(800)
    elif name == 'pulls':
        pg.click('#nav-pulls')
        pg.wait_for_timeout(1200)
    elif name == 'rules':
        pg.click('#nav-rules')
        pg.wait_for_timeout(500)
        click_button(pg, '.rule', 'Check', 1)
    else:
        raise SystemExit(f'Unknown screen: {name}. Choose from: {", ".join(SCREENS)}')


def main():
    screens = sys.argv[1:] or SCREENS
    if not (DIST / 'index.html').exists():
        raise SystemExit('web/dist is missing: build the UI first with `npm run build` in web/.')
    OUT.mkdir(parents=True, exist_ok=True)
    # The UI is a module; a browser does not load that from file://, so use a small local server.
    quiet = type('Quiet', (SimpleHTTPRequestHandler,), {'log_message': lambda *a: None})
    server = ThreadingHTTPServer(('127.0.0.1', 0), functools.partial(quiet, directory=str(DIST)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    ui = f'http://127.0.0.1:{server.server_port}/index.html'
    with sync_playwright() as p:
        chrome = os.environ.get('CHROME')
        browser = p.chromium.launch(executable_path=chrome) if chrome else p.chromium.launch()
        for screen in screens:
            theme = 'light' if screen.endswith('-light') else 'dark'
            name = screen.removesuffix('-light')
            # Every screen in its own context, so nothing lingers from the previous one.
            ctx = browser.new_context(viewport=VIEWPORT, device_scale_factor=1)
            ctx.add_init_script(path=str(MOCK))
            ctx.add_init_script(script=f"""try {{
                localStorage.setItem('tak.account', JSON.stringify('{'work' if name == 'pulls' else 'personal'}'));
                localStorage.setItem('tak.theme', JSON.stringify('{theme}'));
            }} catch (e) {{}}""")
            pg = ctx.new_page()
            pg.on('pageerror', lambda e: print('Error in the UI:', e))
            pg.goto(ui)
            pg.wait_for_timeout(300)
            pg.click('#welcome-open')
            pg.wait_for_timeout(600)
            go_to_screen(pg, name)
            pg.wait_for_timeout(400)
            pg.evaluate("(() => { const t = document.getElementById('toast'); if (t) t.hidden = true; })()")
            png = pg.screenshot()
            target = OUT / f'{screen}.webp'
            Image.open(io.BytesIO(png)).convert('RGB').save(target, 'WEBP', quality=82, method=6)
            print(f'{target.relative_to(REPO)}  ({target.stat().st_size // 1024} KB)')
            ctx.close()
        browser.close()


if __name__ == '__main__':
    main()
