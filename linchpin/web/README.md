# linchpinDocs web

linchpinDocs supports only the PWA browser editor. The desktop and CLI apps
stay in the tree only to keep upstream merges easy; they are not built or
supported here.

## Build

```sh
linchpin/web/build.sh
```

Requires `trunk` and the `wasm32-unknown-unknown` Rust target. It runs
`trunk build --release` in `apps/wordcraft-web` (output: `dist/web/`) and
prints the raw and gzip size of each `.wasm`. It builds the browser app only.

## Smoke test

```sh
python3 linchpin/web/smoke/make_fixture.py /tmp/fixture.docx
python3 linchpin/web/smoke/serve.py 8799 dist/web /tmp/fixture.docx &
node linchpin/web/smoke/smoke.cjs http://127.0.0.1:8799 /tmp/saved.docx /fixture.docx
python3 linchpin/web/smoke/check_docx.py /tmp/fixture.docx /tmp/saved.docx
```

`serve.py` is stdlib-only, listens on 127.0.0.1 only, and sends a strict
Content-Security-Policy on every response. `smoke.cjs` needs Playwright
(`PLAYWRIGHT_MODULE`, default `playwright`; `CHROMIUM_PATH` optional).
It opens the fixture, inserts text through `window.wordcraft.execute`,
presses Ctrl+S, and writes the saved DOCX to the argv path. `check_docx.py`
compares the input and saved files.

## Known gaps

- Screen readers are out of scope for now.
- Word and Edge have not been tested yet; only Chromium via Playwright.

## Download size

Measured 2026-12-22: 117 MB, 40 MB with gzip. Program code is 100 MB of that and built-in data 16 MB.
About 35% of the program code (before `wasm-opt`) is the shared UI library `craft_ui_contract`, mostly
the same generic functions compiled again for each control. Upstream's web zip grew from 24.8 MB in
0.19.1 to 41.7 MB in 0.20.0. Not tried yet: building with `CARGO_PROFILE_RELEASE_OPT_LEVEL=s`.
