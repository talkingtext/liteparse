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

## Regression testing

Before a patch lands, and after a sync that touches parsing, run:
- talkingtext-rag's corpus regression (`bench/regress.py`, about 1,000 PDFs);
- `./run_benchmarks.sh --liteparse-only --benches=opendataloader`.
