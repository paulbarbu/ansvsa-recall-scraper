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

# Run the container if docker is available, otherwise run the local binary
if command -v docker >/dev/null 2>&1; then
  mkdir -p data
  # DB lives in ./data on the host; ntfy settings come from the environment loaded above
  docker run --rm \
    --user "$(id -u):$(id -g)" \
    -v "$PWD/data:/data" \
    -e NTFY_TOPIC -e NTFY_URL -e NTFY_TOKEN \
    recall-scraper:latest || EXIT_CODE=$?
elif [ -x ./target/release/recall-scraper ]; then
  ./target/release/recall-scraper || EXIT_CODE=$?
else
  echo "No docker and no local binary found; build the project or install docker." >&2
  exit 2
fi

if [ "$EXIT_CODE" -ne 0 ]; then
  echo "recall-scraper failed with exit code $EXIT_CODE" >&2
  exit "$EXIT_CODE"
fi

exit 0
