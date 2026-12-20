# A CI job's result file, sourced by the testing/ci scripts: `report_open <file> <title>` writes its header,
# `step <name> <command...>` runs one step and records its command, exit status and output tail, and
# `report_close` writes the count of red steps and exits with it. Steps are independent, so a red step does not
# hide the ones after it.

report_open() {
  out="$1"
  red=0
  mkdir -p "$(dirname "$out")"
  {
    echo "# $2"
    echo "runner: ${RUNNER_OS:-unknown} ${RUNNER_ARCH:-unknown} (${ImageOS:-unknown} ${ImageVersion:-})"
    echo "revision: $(git rev-parse HEAD)"
    echo "run: ${GITHUB_SERVER_URL:-}/${GITHUB_REPOSITORY:-}/actions/runs/${GITHUB_RUN_ID:-} attempt ${GITHUB_RUN_ATTEMPT:-}"
    echo
  } > "$out"
}

step() {
  local name="$1"; shift
  local log start end rc
  log="$(mktemp)"
  start=$(date +%s)
  "$@" > "$log" 2>&1
  rc=$?
  end=$(date +%s)
  [ "$rc" -eq 0 ] || red=$((red + 1))
  {
    echo "## $name"
    echo "command: $*"
    echo "exit: $rc"
    echo "seconds: $((end - start))"
    echo '```'
    tail -n 80 "$log"
    echo '```'
    # Every test binary the step ran and its result line, wherever they sit in the log, so a green step
    # still says which targets ran and how many tests each held. A custom-harness target (harness = false)
    # writes its own verdict, "<target>: every row holds", in place of libtest's result line.
    if grep -q -E '^ +Running |^test result:|: every row holds$' "$log"; then
      echo "ran:"
      echo '```'
      grep -E '^ +Running |^test result:|: every row holds$' "$log"
      echo '```'
    fi
    # A red step's own reasons, wherever they sit in its log: each panic, record, failure list and error
    # with the lines around it, so a failing target's cause survives a long run's tail. A build.mjs refusal
    # (`[identity]`, the obj store's unidentifiable tool) is one of them. A red step none of these patterns
    # matched says so, rather than leaving the block empty.
    if [ "$rc" -ne 0 ]; then
      echo "reasons:"
      echo '```'
      local reasons
      reasons="$(grep -n -E -B3 -A25 'panicked at|^@E |FAILED|^failures:|^error(\[|:)|^\[identity\]' "$log")"
      if [ -n "$reasons" ]; then
        head -n 600 <<< "$reasons"
      else
        echo "no line matched report.sh's reason patterns; the step's tail above is its only record"
      fi
      echo '```'
    fi
    echo
  } >> "$out"
  rm -f "$log"
}

report_close() {
  echo "red steps: $red" >> "$out"
  exit "$red"
}
