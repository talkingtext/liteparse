"""Synthetic books without bookmarks for the TOC outline (talkingtext fork).

- toc_links.pdf: a contents page whose entries are internal links; the body
  headings are worded differently, so only the links can place them.
- toc_printed.pdf: no links; dot leaders and printed page numbers that run
  4 behind the physical ones (a title page and 3 front-matter pages).
"""

from pathlib import Path

import pymupdf

OUT = Path(__file__).resolve().parent.parent / "crates/liteparse/tests/fixtures/toc"
CHAPTERS = ["Measurement", "Vectors", "Motion", "Forces", "Energy"]


def body_page(doc, heading, n):
    page = doc.new_page()
    page.insert_text((72, 90), heading, fontsize=20)
    for i in range(12):
        page.insert_text((72, 140 + 18 * i), f"Body text of {heading.lower()}, line {i + 1} on this page.", fontsize=11)
    page.insert_text((300, 800), str(n), fontsize=9)
    return page


def links():
    doc = pymupdf.open()
    doc.new_page().insert_text((72, 90), "A Linked Book", fontsize=24)
    toc = doc.new_page()
    toc.insert_text((72, 90), "Contents", fontsize=20)
    rows = []
    for i, c in enumerate(CHAPTERS):
        y = 140 + 22 * i
        toc.insert_text((72, y), f"{i + 1} {c}", fontsize=12)
        toc.insert_text((480, y), str(3 + 2 * i), fontsize=12)
        rows.append(pymupdf.Rect(70, y - 12, 500, y + 4))
    for i, c in enumerate(CHAPTERS):
        body_page(doc, f"Part {i + 1} of the book: about {c}", 3 + 2 * i)
        body_page(doc, f"More on {c}", 4 + 2 * i)
    toc = doc[1]  # the page object is stale once more pages exist
    for i, r in enumerate(rows):
        toc.insert_link({"kind": pymupdf.LINK_GOTO, "from": r, "page": 2 + 2 * i, "to": pymupdf.Point(72, 70)})
    doc.set_toc([])
    doc.save(OUT / "toc_links.pdf")


def printed():
    doc = pymupdf.open()
    doc.new_page().insert_text((72, 90), "A Printed Book", fontsize=24)
    toc = doc.new_page()
    toc.insert_text((72, 90), "Table of Contents", fontsize=20)
    for i, c in enumerate(CHAPTERS):
        toc.insert_text((72, 140 + 22 * i), f"Chapter {i + 1} {c} " + "." * 60 + f" {1 + 3 * i}", fontsize=12)
    doc.new_page().insert_text((72, 90), "Preface", fontsize=20)
    doc.new_page().insert_text((72, 90), "Acknowledgements", fontsize=20)
    n = 1
    for i, c in enumerate(CHAPTERS):
        body_page(doc, f"Chapter {i + 1} {c}", n)
        body_page(doc, f"{i + 1}.1 Basics of {c.lower()}", n + 1)
        body_page(doc, f"{i + 1}.2 More {c.lower()}", n + 2)
        n += 3
    doc.set_toc([])
    doc.save(OUT / "toc_printed.pdf")


OUT.mkdir(parents=True, exist_ok=True)
links()
printed()
print("written to", OUT)
