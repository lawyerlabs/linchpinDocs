#!/usr/bin/env python3
"""Stdlib-only smoke server: 127.0.0.1 only.

Usage: python3 serve.py <port> <site-dir> <fixture-path> [host-dir]

Serves the built site dir, the host files (index.html, host.js, host.css),
a generated /assets.json (hashed Trunk .js / _bg.wasm names found in the
site dir), and the DOCX fixture at /fixture.docx. Only those listed files
may be served from outside the site dir; path traversal is rejected.
Every response carries the Content-Security-Policy below.
"""
import http.server
import json
import os
import sys

CSP = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"

HOST_FILES = ("index.html", "host.js", "host.css")


def find_assets(site_dir):
    manifest = os.path.join(site_dir, "assets.json")
    if os.path.exists(manifest):  # a bundle (bundle.sh)
        with open(manifest, encoding="utf-8") as f:
            return json.load(f)
    js = sorted(f for f in os.listdir(site_dir)
                if f.startswith("wordcraft-web-") and f.endswith(".js"))
    wasm = sorted(f for f in os.listdir(site_dir) if f.endswith("_bg.wasm"))
    if not js or not wasm:
        raise SystemExit(
            f"error: no wordcraft-web-*.js / *_bg.wasm found in {site_dir} "
            "(run linchpin/web/build.sh first)")
    return {"js": js[0], "wasm": wasm[0]}


def main():
    if len(sys.argv) < 4:
        raise SystemExit("usage: python3 serve.py <port> <site-dir> <fixture-path> [host-dir]")
    port = int(sys.argv[1])
    site_dir = os.path.realpath(sys.argv[2])
    fixture = os.path.realpath(sys.argv[3])
    host_dir = os.path.realpath(sys.argv[4]) if len(sys.argv) > 4 else os.path.realpath(
        os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "host"))
    assets = find_assets(site_dir)

    # The only files allowed to be served from outside the site dir.
    outside = {"/fixture.docx": fixture}
    for name in HOST_FILES:
        outside["/" + name] = os.path.join(host_dir, name)

    class Handler(http.server.SimpleHTTPRequestHandler):
        def translate_path(self, path):
            clean = path.split("?", 1)[0].split("#", 1)[0]
            if clean == "/assets.json":
                return None  # handled in do_GET
            if clean in outside:
                return outside[clean]
            # Anything else must stay inside the site dir.
            rel = clean.lstrip("/")
            if ".." in rel.split("/"):
                return None
            candidate = os.path.realpath(os.path.join(site_dir, rel))
            if candidate != site_dir and not candidate.startswith(site_dir + os.sep):
                return None
            return candidate

        def do_GET(self):
            if self.path.split("?", 1)[0] == "/assets.json":
                body = json.dumps(assets).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
                return
            if self.path == "/favicon.ico":  # browsers ask for it; the test page has no icon
                self.send_response(204)
                self.end_headers()
                return
            super().do_GET()

        def send_head(self):
            """A file, or its compressed copy when the browser takes one."""
            path = self.translate_path(self.path)
            if path is None:
                self.send_error(404, "Not Found")
                return None
            accepted = [e.split(";")[0].strip() for e in self.headers.get("Accept-Encoding", "").split(",")]
            for encoding, suffix in (("br", ".br"), ("gzip", ".gz")):
                if encoding in accepted and os.path.isfile(path + suffix):
                    f = open(path + suffix, "rb")
                    self.send_response(200)
                    self.send_header("Content-Type", self.guess_type(path))
                    self.send_header("Content-Encoding", encoding)
                    self.send_header("Content-Length", str(os.fstat(f.fileno()).st_size))
                    self.end_headers()
                    return f
            return super().send_head()

        def end_headers(self):
            self.send_header("Content-Security-Policy", CSP)
            super().end_headers()

        def log_message(self, *args):
            pass

    http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()


if __name__ == "__main__":
    main()
