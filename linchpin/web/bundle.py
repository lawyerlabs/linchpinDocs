#!/usr/bin/env python3
"""Collect a built editor into the folder that is published.

Called by bundle.sh. The folder holds:

- the program (`editor-<hash>_bg.wasm`, its .js loader and snippets), named by content, with .br
  and .gz copies beside each file;
- `assets.json`: the names to load, their sizes and SHA-256, and the source commit;
- `licences/`: the licence notices of the program, its fonts, its word lists and every Rust
  package in it;
- `SHA256SUMS`: the hash of every other file, for `sha256sum --check`.

It holds no page: the Linchpin PWA has its own.
"""
import argparse
import gzip
import hashlib
import json
import pathlib
import re
import shutil
import subprocess
import sys

TARGET = "wasm32-unknown-unknown"
LICENCE_NAMES = re.compile(r"^(licen[cs]e|copying|notice|unlicense|copyright)", re.I)
# Folder names of a person's computer, which must not be published.
PRIVATE = re.compile(rb"(?:/home/|/Users/|/mnt/|[A-Z]:\\Users\\)[A-Za-z0-9._-]+")


def fail(message):
    sys.exit(f"error: {message}")


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def program_files(site):
    """The loader, the program and the loader's snippets, each as (source, published name)."""
    loaders, programs = sorted(site.glob("wordcraft-web-*.js")), sorted(site.glob("wordcraft-web-*_bg.wasm"))
    if len(loaders) != 1 or len(programs) != 1:
        fail(f"expected one loader and one program in {site}, found {len(loaders)} and {len(programs)}")
    snippets = [(p, str(p.relative_to(site))) for p in sorted((site / "snippets").rglob("*")) if p.is_file()]
    return loaders[0], programs[0], snippets


def packages(root):
    """Every Rust package compiled into the program, from Cargo's own graph."""
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET],
        cwd=root, check=True, capture_output=True, text=True).stdout)
    by_id = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    start = next(p["id"] for p in meta["packages"] if p["name"] == "wordcraft-web")
    seen, todo = set(), [start]
    while todo:
        at = todo.pop()
        if at in seen:
            continue
        seen.add(at)
        for dep in nodes[at]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):  # not build or dev
                todo.append(dep["pkg"])
    return sorted((by_id[i] for i in seen), key=lambda p: (p["name"], p["version"]))


def licence_files(package):
    """The package's licence texts: beside its manifest, else at the root of its repository."""
    folder = pathlib.Path(package["manifest_path"]).parent
    for place in [folder, *list(folder.parents)[:3]]:
        found = sorted(p for p in place.iterdir() if p.is_file() and LICENCE_NAMES.match(p.name))
        if found:
            return found
        if (place / ".git").exists() or (place / ".cargo-ok").exists():
            break
    return []


def package_notices(root):
    """One text: each package with its licence, and each different licence text once."""
    texts, lines, missing = {}, [], []
    for package in packages(root):
        if package["source"] is None:
            continue  # this repository's own: LICENSE-MIT and LICENSE-APACHE
        numbers = []
        for path in licence_files(package):
            text = path.read_text(encoding="utf-8", errors="replace").strip()
            numbers.append(texts.setdefault(text, len(texts) + 1))
        name = f"{package['name']} {package['version']}"
        licence = package["license"] or "see its licence file"
        if not package["license"] and not numbers:
            missing.append(name)
        where = f"texts {', '.join(map(str, sorted(set(numbers))))}" if numbers else "no licence file in the package"
        lines.append(f"{name}: {licence} ({where}) {package['repository'] or ''}".rstrip())
    if missing:
        fail("no licence known for: " + ", ".join(missing))
    parts = ["Rust packages in this program, their licences, and the licence texts they carry.\n", "\n".join(lines) + "\n"]
    parts += [f"\n==== Text {number} ====\n\n{text}\n" for text, number in texts.items()]
    return "\n".join(parts)


def compress(paths):
    """A .gz and a .br copy beside each file, with no name or date in them."""
    for path in paths:
        packed = gzip.compress(path.read_bytes(), compresslevel=9, mtime=0)
        pathlib.Path(f"{path}.gz").write_bytes(packed)
    # Python has no Brotli; Node has. Window 24 is the largest every browser accepts.
    script = """
const fs = require('fs'), zlib = require('zlib'), c = zlib.constants;
for (const f of process.argv.slice(1)) {
  const data = fs.readFileSync(f);
  fs.writeFileSync(f + '.br', zlib.brotliCompressSync(data, { params: {
    [c.BROTLI_PARAM_QUALITY]: 9, [c.BROTLI_PARAM_LGWIN]: 24, [c.BROTLI_PARAM_SIZE_HINT]: data.length } }));
}"""
    subprocess.run(["node", "-e", script, *map(str, paths)], check=True)


def main():
    parser = argparse.ArgumentParser()
    for name in ("root", "site", "i18n", "out"):
        parser.add_argument(f"--{name}", type=pathlib.Path, required=True)
    parser.add_argument("--commit", required=True)
    args = parser.parse_args()

    marker = args.out / "assets.json"
    if args.out.exists():
        if any(args.out.iterdir()) and not marker.exists():
            fail(f"{args.out} holds files that are not a bundle")
        shutil.rmtree(args.out)
    args.out.mkdir(parents=True)

    loader, program, snippets = program_files(args.site)
    wasm = args.out / f"editor-{sha256(program)[:16]}_bg.wasm"
    shutil.copyfile(program, wasm)
    # The loader names the program only through `init`, so its own content decides its name.
    js = args.out / f"editor-{sha256(loader)[:16]}.js"
    shutil.copyfile(loader, js)
    published = [js, wasm]
    for source, name in snippets:
        target = args.out / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
        published.append(target)
    for path in published:
        found = PRIVATE.search(path.read_bytes())
        if found:
            fail(f"{path.name} holds a folder name of this computer: {found.group().decode()}")
    compress(published)

    licences = args.out / "licences"
    licences.mkdir()
    for name in ("LICENSE-MIT", "LICENSE-APACHE", "ATTRIBUTION.md"):
        shutil.copyfile(args.root / name, licences / name)
    for path in sorted((args.root / "assets/fonts").glob("OFL-*.txt")):
        shutil.copyfile(path, licences / path.name)
    language = licences / "language-data"
    for path in sorted((args.i18n / "language-data").glob("en-*/LICEN[CS]E*")):
        (language / path.parent.name).mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, language / path.parent.name / path.name)
    if not language.exists():
        fail("the word lists' licence notices are missing")
    for name in ("ATTRIBUTION.md", "LICENSE-MIT", "LICENSE-APACHE"):
        shutil.copyfile(args.i18n / name, language / name)
    (licences / "RUST-PACKAGES.txt").write_text(package_notices(args.root), encoding="utf-8")

    def described(path):
        return {"path": str(path.relative_to(args.out)), "bytes": path.stat().st_size, "sha256": sha256(path)}

    manifest = {
        "format": "linchpin-editor/v1",
        "commit": args.commit,
        "js": js.name,
        "wasm": wasm.name,
        "files": [described(p) for path in published for p in (path, pathlib.Path(f"{path}.br"), pathlib.Path(f"{path}.gz"))],
    }
    marker.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")

    everything = sorted(p for p in args.out.rglob("*") if p.is_file())
    (args.out / "SHA256SUMS").write_text(
        "".join(f"{sha256(p)}  {p.relative_to(args.out)}\n" for p in everything), encoding="utf-8")
    for path in (wasm, pathlib.Path(f"{wasm}.br"), pathlib.Path(f"{wasm}.gz")):
        print(f"{path.name}: {path.stat().st_size:,} bytes")
    print(f"wrote {args.out}")


if __name__ == "__main__":
    main()
