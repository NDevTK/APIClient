#!/usr/bin/env bash
# Writes the result file $1 for a job that ended before its script wrote one, naming the requested revision $2
# and the run's address; a file the script already wrote is kept.
set -eu
f="$1"
if [ ! -s "$f" ]; then
  mkdir -p "$(dirname "$f")"
  printf '# %s\nrunner: %s\nrequested: %s\nthe job ended before its testing/ci script wrote this file; read the run: %s/%s/actions/runs/%s\n' \
    "$(basename "$f" .md)" "${RUNNER_OS:-unknown}" "$2" "${GITHUB_SERVER_URL:-}" "${GITHUB_REPOSITORY:-}" \
    "${GITHUB_RUN_ID:-}" > "$f"
fi
