#!/usr/bin/env python3
"""Generate the synthetic DOCX fixture used by the smoke test.

Usage: python3 make_fixture.py [output-path]  (default: fixture.docx)
Requires python-docx. All names/content are synthetic.
"""
import sys

import docx
from docx.enum.text import WD_ALIGN_PARAGRAPH as W
from docx.oxml import parse_xml
from docx.oxml.ns import nsdecls
from docx.shared import Pt

out = sys.argv[1] if len(sys.argv) > 1 else "fixture.docx"

d = docx.Document()
s = d.styles["Normal"]
s.font.name = "Times New Roman"
s.font.size = Pt(12)


def p(t, a=None, b=False):
    x = d.add_paragraph()
    r = x.add_run(t)
    r.bold = b
    if a is not None:
        x.alignment = a
    return x


d.sections[0].header.paragraphs[0].text = "SYNTHETIC - Court File No. CV-00-00000000-0000"
p("ONTARIO\nSUPERIOR COURT OF JUSTICE", W.CENTER, True)
p("BETWEEN:")
for a, b in (("SAMPLE PLAINTIFF INC.", "Plaintiff"),
             ("SAMPLE DEFENDANT LTD.", "Defendant")):
    p(a, W.CENTER, True)
    p(b, W.RIGHT)
p("AFFIDAVIT OF ALEX SAMPLE", W.CENTER, True)
x = d.add_paragraph("I, ")
x._p.append(parse_xml(
    '<w:sdt %s><w:sdtPr><w:alias w:val="Deponent"/><w:tag w:val="deponent.name"/>'
    '<w:id w:val="1001"/><w:text/></w:sdtPr>'
    '<w:sdtContent><w:r><w:t>Alex Sample</w:t></w:r></w:sdtContent></w:sdt>'
    % nsdecls("w")))
x.add_run(", of the City of Toronto, in the Province of Ontario, MAKE OATH AND SAY:")
for i in range(3):
    d.add_paragraph(
        f"Synthetic numbered paragraph {i + 1}. I have knowledge of the matters to which I depose.",
        style="List Number")
t = d.add_table(1, 2)
t.style = "Table Grid"
t.cell(0, 0).text = "SWORN before me at Toronto"
t.cell(0, 1).text = "ALEX SAMPLE"
d.add_page_break()
p("BACK PAGE", W.CENTER, True)
d.save(out)
print(f"wrote {out}")
