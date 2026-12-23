# linchpinDocs

linchpinDocs (formerly Linchpin Word) is LawyerLabs' lawyer-focused distribution of [WordCraft](https://github.com/storytold/wordcraft).
Everything outside `linchpin/`, `apps/linchpin-*` and `crates/legal-*` is WordCraft, merged from upstream
every week. Read [ADR 0001](docs/adr/0001-distribution-model.md) before changing anything outside those paths.

- The supported product is the browser editor for the Linchpin PWA: see [web](web/README.md).
- `upstream-main` mirrors `storytold/wordcraft` `main`. Never commit to it.
- `linchpin` is the default branch: upstream plus our layer.
- `.github/workflows/linchpin-upstream-sync.yml` opens the weekly merge PR.
