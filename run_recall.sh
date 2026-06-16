#!/usr/bin/env bash
set -eu

# run_recall.sh - load .env, run the recall-scraper, print output, optional Mailgun send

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
  docker run --rm recall-scraper:latest >"$TMP_OUT" || true
else
  if [ -x ./target/release/recall-scraper ]; then
    ./target/release/recall-scraper >"$TMP_OUT"
    EXIT_CODE=$?
    # TODO: can be improved, the robots set "-eu", but this doesn;t need it, I want to send emails when there are new items recalled
  else
    echo "No docker and no local binary found; build the project or install docker." >&2
    exit 2
  fi
fi

# Print output to stdout
cat "$TMP_OUT"

#TODO: parse the output with jq and create a nicely formatted message

# If Mailgun env vars are set, send the output as an email
if [ -n "${MAILGUN_API_KEY:-}" ] && [ -n "${MAILGUN_DOMAIN:-}" ] && [ -n "${TO_EMAIL:-}" ] && [ -n "${MAILGUN_FROM:-}" ] && [ "$EXIT_CODE" -eq "0" ]; then
  curl -s --user "api:$MAILGUN_API_KEY" \
    "https://api.mailgun.net/v3/$MAILGUN_DOMAIN/messages" \
    -F from="$MAILGUN_FROM" \
    -F to="$TO_EMAIL" \
    -F subject="Daily recall-scraper output" \
    -F text="$(sed -e 's/"/\\"/g' "$TMP_OUT")"
fi

exit 0
