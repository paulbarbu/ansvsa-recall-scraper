#!/usr/bin/env bash
set -eu

# run_recall.sh - load .env and run the recall-scraper, which sends ntfy notifications
# for new recalls and prints them as JSON.

# cron starts us in $HOME; work from the script's own directory so .env and the DB are found
cd "$(dirname "$(readlink -f "$0")")"

# Load .env if present (ignore comments and blank lines)
if [ -f .env ]; then
  # shellcheck disable=SC1091
  set -a
  . ./.env
  set +a
fi

EXIT_CODE=0
# The DB lives in ./data, whether we run the binary or the container
mkdir -p data

# Prefer a binary next to this script (e.g. one copied to a Raspberry Pi), then a local
# cargo build, then the Docker image.
BIN=""
for candidate in ./recall-scraper ./target/release/recall-scraper; do
  if [ -x "$candidate" ] && [ ! -d "$candidate" ]; then
    BIN=$candidate
    break
  fi
done

if [ -n "$BIN" ]; then
  RECALL_DB="${RECALL_DB:-$PWD/data/items.db}" "$BIN" || EXIT_CODE=$?
elif command -v docker >/dev/null 2>&1; then
  # ntfy settings come from the environment loaded above
  docker run --rm \
    --user "$(id -u):$(id -g)" \
    -v "$PWD/data:/data" \
    -e NTFY_TOPIC -e NTFY_URL -e NTFY_TOKEN \
    recall-scraper:latest || EXIT_CODE=$?
else
  echo "No recall-scraper binary and no docker found; build the project or install docker." >&2
  exit 2
fi

if [ "$EXIT_CODE" -ne 0 ]; then
  echo "recall-scraper failed with exit code $EXIT_CODE" >&2
  exit "$EXIT_CODE"
fi

exit 0
