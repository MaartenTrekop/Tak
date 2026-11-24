# Screenshots for the product site

`make.py` creates the images in `docs/images/`. It opens the real UI (the build in `web/dist`; run `npm run build` in `web/` first) in a browser. The Rust side is faked with `mock.js`, using made-up sample data, and the script clicks to each screen.

## Usage

From the repository root:

```sh
pip install playwright pillow
python -m playwright install chromium        # only needed without your own Chrome
python tools/screenshots/make.py             # all screens
python tools/screenshots/make.py cleanup     # only this screen
```

To use your own Chrome or Edge, set `CHROME` to the path of the executable, for example:

```powershell
$env:CHROME = "C:\Program Files\Google\Chrome\Application\chrome.exe"
```

The screens are `history`, `history-light`, `commit`, `cleanup`, `conflicts`, `pipelines` and `rules`.

## When to regenerate

Regenerate the images after a release that changes the UI, and commit them together with that release. If something breaks because a button or id in `web/` was renamed, adjust `go_to_screen` in `make.py`. New data, for example an extra branch, goes into `mock.js`.
