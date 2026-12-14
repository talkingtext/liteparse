# talkingtext fork of LiteParse

This is [run-llama/liteparse](https://github.com/run-llama/liteparse) with a few
patches that TalkingText's ingestion pipeline
([talkingtext-rag](https://github.com/talkingtext/talkingtext-rag)) needs.

- `main` mirrors upstream `main`.
- `talkingtext` (the default branch) is upstream `main` plus the patches below.
  `.github/workflows/sync-upstream.yml` rebases it onto upstream every day and
  runs the tests. A failed rebase or test run opens a `sync-failed` issue.
- Each patch is a single commit, so it can be offered upstream as it is.

## Patches

| Commit | What | Why |
|---|---|---|
| perf(figure_cluster) | Union dense grid cells instead of comparing every pair | Pages with 80k–200k vector primitives (scatter plots) made projection quadratic: one 346-page book took 396 s; now 23 s |
| feat(pdfium) internal links | `Page::internal_links`: GoTo / named-destination links with their target page and y | Hyperlinked tables of contents point exactly at each chapter |
| feat(stages) outline_from_toc | `stages::internal_links`, `stages::outline_from_toc`: an outline from the printed table of contents for PDFs without bookmarks: entries parsed ("3.2 Title …… 45", "Chapter 3 …", LibreTexts "1: Title 1.1: …"), placed by their links, else by title in the body, else by the printed-page offset | 741 of 741 LibreTexts PDFs (and many others) have no bookmarks, so no chapters; with this, 22 of 30 sampled get them |

## Regression testing

Before a patch lands, and after a sync that touches parsing, run:
- talkingtext-rag's corpus regression (`bench/regress.py`, about 1,000 PDFs);
- `./run_benchmarks.sh --liteparse-only --benches=opendataloader`.
