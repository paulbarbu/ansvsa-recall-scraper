recall-scraper
===============

Small Rust CLI that scrapes the ANSVSA product recalls page, stores the recalls in SQLite and sends a push notification via [ntfy](https://ntfy.sh) for every newly posted one.

Quick start

Build and run:

```bash
cargo build --release
cargo run --release -- --url https://www.ansvsa.ro/informatii-pentru-public/produse-rechemateretrase/
```

Options
- `--url` (comma-separated) — URL(s) to fetch. If omitted, defaults to the ANSVSA recalls page above.
- `--compact` — print compact JSON on one line.
- `--db <path>` (or `RECALL_DB`) — SQLite database, default `items.db`.
- `--no-notify` — record new items without sending notifications.

Output is a JSON array of the items that were new in this run.

Notifications

1. Copy `.env.example` to `.env` and set `NTFY_TOPIC` to a long random name.
2. On your phone, install the ntfy app (Android/iOS) and subscribe to that topic, or open
   `https://ntfy.sh/<topic>` in a browser and allow notifications.
3. Each new recall sends one notification; tapping it opens the PDF. More than 5 at once are
   sent as a single summary.

The first run against an empty database records everything that is already on the page without
notifying.

Running on a server

```bash
docker build -t recall-scraper .
./run_recall.sh   # loads .env, keeps the DB in ./data
```

Schedule it with cron, see `crontab`.

Notes
- Respects server-rendered HTML; no JS rendering.
- If you need charset detection or robots.txt checking, I can add those features.
