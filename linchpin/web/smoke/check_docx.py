#!/usr/bin/env python3
"""Compare an input DOCX with the DOCX saved by the browser smoke test.

Usage: python3 check_docx.py <input.docx> <saved.docx> [inserted-text]
Default inserted text: "SYNTHETIC EDIT " (what smoke.cjs inserts).
Exits 1 with a clear message on any mismatch.
"""
import re
import sys
import zipfile

import docx


def paragraphs(xml):
    return ["".join(re.findall(r"<w:t(?: [^>]*)?>([^<]*)", p))
            for p in re.findall(r"<w:p[ >].*?</w:p>", xml, re.S)]


def main():
    if len(sys.argv) < 3:
        raise SystemExit("usage: python3 check_docx.py <input.docx> <saved.docx> [inserted-text]")
    inp, saved = sys.argv[1], sys.argv[2]
    inserted = sys.argv[3] if len(sys.argv) > 3 else "SYNTHETIC EDIT "
    failures = []

    def check(cond, message):
        if not cond:
            failures.append(message)

    def read(f):
        with zipfile.ZipFile(f) as z:
            return z.read("word/document.xml").decode()

    xa, xb = read(inp), read(saved)
    a, b = paragraphs(xa), paragraphs(xb)
    check(len(a) == len(b), f"paragraph count differs: input {len(a)} vs saved {len(b)}")

    diffs = [(i, p, q) for i, (p, q) in enumerate(zip(a, b)) if p != q]
    check(len(diffs) == 1 and diffs and diffs[0][0] == 0,
          f"only the first paragraph should change, got diffs at {[d[0] for d in diffs]}")
    if diffs and diffs[0][0] == 0:
        old, new = diffs[0][1], diffs[0][2]
        check(inserted in new and new.replace(inserted, "", 1) == old,
              f"first paragraph changed by more than the inserted text: {old!r} -> {new!r}")

    da, db = docx.Document(inp), docx.Document(saved)
    check(da.sections[0].header.paragraphs[0].text ==
          db.sections[0].header.paragraphs[0].text, "header text differs")
    check(xa.count("<w:tbl>") == xb.count("<w:tbl>"),
          f"table count differs: {xa.count('<w:tbl>')} vs {xb.count('<w:tbl>')}")
    page_breaks = lambda x: len(re.findall(r'<w:br w:type="page"', x))
    check(page_breaks(xa) == page_breaks(xb),
          f"page break count differs: {page_breaks(xa)} vs {page_breaks(xb)}")

    sdts = re.findall(r"<w:sdt>.*?</w:sdt>", xb, re.S)
    check(any('w:val="deponent.name"' in s and "Alex Sample" in s for s in sdts),
          'content control tag deponent.name with text "Alex Sample" not present in saved file')

    if failures:
        for f in failures:
            print(f"FAIL: {f}", file=sys.stderr)
        sys.exit(1)
    print("check_docx PASSED")


if __name__ == "__main__":
    main()
