#!/usr/bin/env bash
set -eu

# run_recall.sh - load .env, run the recall-scraper (which sends ntfy notifications
# for new recalls), print its output, and optionally email it via Mailgun.

# cron starts us in $HOME; work from the script's own directory so .env and the DB are found
cd "$(dirname "$(readlink -f "$0")")"

# Load .env if present (ignore comments and blank lines)
if [ -f .env ]; then
  # shellcheck disable=SC1091
  set -a
  . ./.env
  set +a
fi

TMP_OUT=${TMP_OUT:-/tmp/recall_output.txt}
EXIT_CODE=0

# Run the container if docker is available, otherwise run the local binary
if command -v docker >/dev/null 2>&1; then
  mkdir -p data
  # DB lives in ./data on the host; ntfy settings come from the environment loaded above
  docker run --rm \
    --user "$(id -u):$(id -g)" \
    -v "$PWD/data:/data" \
    -e NTFY_TOPIC -e NTFY_URL -e NTFY_TOKEN \
    recall-scraper:latest >"$TMP_OUT" || EXIT_CODE=$?
elif [ -x ./target/release/recall-scraper ]; then
  ./target/release/recall-scraper >"$TMP_OUT" || EXIT_CODE=$?
else
  echo "No docker and no local binary found; build the project or install docker." >&2
  exit 2
fi

# Print output (JSON array of new items) to stdout
cat "$TMP_OUT"

if [ "$EXIT_CODE" -ne 0 ]; then
  echo "recall-scraper failed with exit code $EXIT_CODE" >&2
  exit "$EXIT_CODE"
fi

# Optional: if Mailgun env vars are set and there are new items, also email them
if [ -n "${MAILGUN_API_KEY:-}" ] && [ -n "${MAILGUN_DOMAIN:-}" ] && [ -n "${TO_EMAIL:-}" ] && [ -n "${MAILGUN_FROM:-}" ] \
  && grep -q '"url"' "$TMP_OUT"; then
  curl -s --user "api:$MAILGUN_API_KEY" \
    "https://api.mailgun.net/v3/$MAILGUN_DOMAIN/messages" \
    -F from="$MAILGUN_FROM" \
    -F to="$TO_EMAIL" \
    -F subject="New product recalls" \
    -F text="$(cat "$TMP_OUT")"
fi

exit 0
