Next steps: insert entries into SLQite
run once a day
Notify on new ones
recall-scraper
===============

Small Rust CLI that fetches a page, parses anchors, and lists product recall links (PDFs or links whose text contains Romanian recall keywords).

Quick start

Build and run:

```bash
cargo build --release
cargo run --release -- --url https://www.ansvsa.ro/informatii-pentru-public/produse-rechemateretrase/
```

Options
- `--url` (comma-separated) — URL(s) to fetch. If omitted, defaults to the ANSVSA recalls page above.
- `--compact` — print compact JSON on one line.

Notes
- Respects server-rendered HTML; no JS rendering.
- If you need charset detection or robots.txt checking, I can add those features.
