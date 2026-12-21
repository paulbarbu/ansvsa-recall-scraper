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

`run_recall.sh` loads `.env`, keeps the DB in `./data` and runs, in order of preference: a
`recall-scraper` binary next to the script, `target/release/recall-scraper`, or the
`recall-scraper:latest` Docker image.

With Docker:

```bash
docker build -t recall-scraper .
./run_recall.sh
```

Schedule it with cron, see `crontab`.

Running on a Raspberry Pi 4B

Cross-compile a static binary on your PC, so the Pi needs neither Rust nor Docker. This uses
[cross](https://github.com/cross-rs/cross), which builds inside a container (Docker, or Podman
with `CROSS_CONTAINER_ENGINE=podman`).

1. Check which OS the Pi runs: `uname -m` prints `aarch64` for 64-bit Raspberry Pi OS (the
   default) or `armv7l` for 32-bit.

2. On your PC, build for that target:

   ```bash
   cargo install cross
   # 64-bit Pi OS (aarch64):
   cross build --release --target aarch64-unknown-linux-musl
   # 32-bit Pi OS (armv7l):
   cross build --release --target armv7-unknown-linux-musleabihf
   ```

   The binary is in `target/<target>/release/recall-scraper`. It is statically linked (musl), so
   it runs on any Pi OS version.

3. Copy the binary, the run script and your `.env` into one folder on the Pi (replace `pi` and
   `raspberrypi.local` with your user and hostname):

   ```bash
   ssh pi@raspberrypi.local mkdir -p recall-scraper
   scp target/aarch64-unknown-linux-musl/release/recall-scraper run_recall.sh .env \
       pi@raspberrypi.local:recall-scraper/
   ```

4. On the Pi, run it once by hand (the first run records existing recalls without notifying),
   then add the cron job with `crontab -e`:

   ```bash
   cd ~/recall-scraper && ./run_recall.sh
   ```

   ```
   0 * * * * /home/pi/recall-scraper/run_recall.sh >> /home/pi/recall-scraper/recall-scraper.log 2>&1
   ```

To update, rebuild on the PC and copy the new binary over the old one; the DB in `data/` is kept.

Alternatively, `docker build -t recall-scraper .` works directly on the Pi (the base images are
multi-arch), but compiling there takes much longer.

Notes
- Respects server-rendered HTML; no JS rendering.
- If you need charset detection or robots.txt checking, I can add those features.
