# linchpinDocs web

linchpinDocs supports only the PWA browser editor. The desktop and CLI apps
stay in the tree only to keep upstream merges easy; they are not built or
supported here.

## Build the bundle

```sh
CRAFT_I18N_DIR=<craft-i18n checkout> linchpin/web/bundle.sh
```

The checkout must be at the commit in `craft-i18n.rev`. The script needs `trunk`, the
`wasm32-unknown-unknown` Rust target, `python3` and `node`. It writes `dist/linchpin-editor/`:

| File | Use |
|---|---|
| `editor-<hash>.js`, `editor-<hash>_bg.wasm`, `snippets/` | The program. Each name comes from the content, so browsers can keep it. |
| `*.br`, `*.gz` | Compressed copies. Serve these with `Content-Encoding`. |
| `assets.json` | The names to load, sizes, SHA-256 values and the source commit. |
| `licences/` | Licence notices of the program, fonts, word lists and Rust packages. Publish them with the program. |
| `SHA256SUMS` | Check the folder with `sha256sum --check SHA256SUMS`. |

The script stops if the program holds a folder name of the computer that built it. It also stops if
the source has uncommitted changes.

`linchpin/web/build.sh` builds the plain page for development and prints its size.

## The editor in a host page

A page hosts the editor with `data-host="page"` on the canvas (see `host/`). The messages are in
`apps/wordcraft-web/src/host.rs`. In a host page the editor:

- keeps nothing in the browser: settings, added fonts and the Normal template last for the visit;
- opens only the document that the page sends; a person can drop a picture, but no other file;
- keeps locked text locked;
- hides the Developer and Citations tabs, Share, the community, update and agent controls, and the
  File pages that open other documents; `crates/ui-egui/src/hosted.rs` has the lists, and the same
  commands are refused from the keyboard and the page;
- shows the name Linchpin, and keeps the licence notices in Help;
- checks spelling as Canadian English when a document names no language;
- gives the page two calls: `window.wordcraft.docInspect()`, and `window.wordcraft.execute()` for
  `file.save`, `file.exportPdf`, `edit.goto`, and `insert.link` with only `url` (`https://`) and
  `text` (one line);
- leaves out of a PDF each prompt that nobody replaced. A prompt is a placeholder control with a tag
  that starts with `prompt:`. The document does not change.

A person can still open a web link that is in the document, in a new tab.

## Smoke test

```sh
python3 linchpin/web/smoke/make_fixture.py fixture.docx
python3 linchpin/web/smoke/serve.py 8799 dist/linchpin-editor fixture.docx &
node linchpin/web/smoke/smoke.cjs http://127.0.0.1:8799 saved.docx /fixture.docx
python3 linchpin/web/smoke/check_docx.py fixture.docx saved.docx
```

`serve.py` uses only the standard library, listens on 127.0.0.1 only, and sends a strict
Content-Security-Policy. `make_fixture.py` and `check_docx.py` need `python-docx`. `smoke.cjs` needs
Playwright (`PLAYWRIGHT_MODULE`, `CHROMIUM_PATH` optional). It works with the mouse and keyboard. It
checks that the browser holds nothing after the editor closes, that no request leaves the page's
origin, and that the page API has only the calls above. All names in the test are synthetic.

## Known gaps

- Screen readers are out of scope for now.
- Word and Edge have not been tested yet; only Chromium via Playwright.

## Download size

The bundle of 2026-12-23 is 127 MB: 29.8 MB with Brotli, 43.9 MB with gzip. Serve the Brotli copy. The
build of 2026-12-22, before the language data, the added fonts and the hosted mode, was 117 MB, 40 MB
with gzip. The source files of the English language data are 2.7 MB (1.3 MB with gzip), and the four
Liberation Serif fonts are 1.5 MB (0.8 MB with gzip).

About 35% of the program code (before `wasm-opt`) is the shared UI library `craft_ui_contract`, mostly
the same generic functions compiled again for each control. Upstream's web zip grew from 24.8 MB in
0.19.1 to 41.7 MB in 0.20.0.

A build with `CARGO_PROFILE_RELEASE_OPT_LEVEL=s` was tried on 2026-12-23 and not kept. It is 69 MB
(28 MB compressed), but slower. Script time per step, median of 12 samples of 3 steps each, in
Chromium with software drawing on a busy computer, the two builds in turns:

| | Normal | Smaller |
|---|---|---|
| Typing | 84 ms | 104 ms (24% more) |
| Scrolling | 95 ms | 135 ms (42% more) |

The normal build in this comparison was made before the hosted mode and the language data.
