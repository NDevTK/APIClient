#!/usr/bin/env bash
# Commits the result files of the directory $2 to the ci-results branch as ci/$1/<name>.md, so a reader fetches that
# branch instead of a run's logs. GITHUB_TOKEN writes the repository's contents.
set -eu
dir="ci/$1" results="$(cd "$2" && pwd)"
out="$(mktemp -d)" && cd "$out"
git init -q
git remote add origin "https://x-access-token:$GITHUB_TOKEN@github.com/$GITHUB_REPOSITORY.git"
if git fetch -q --depth 1 origin ci-results; then
  git checkout -q -b ci-results FETCH_HEAD
else
  git checkout -q --orphan ci-results
fi
mkdir -p "$dir"
cp "$results"/*.md "$dir/"
git add "$dir"
git -c user.name=host-matrix -c user.email=host-matrix@users.noreply.github.com \
  commit -q -m "$GITHUB_WORKFLOW: $1 (run $GITHUB_RUN_ID)"
git push -q origin HEAD:ci-results
