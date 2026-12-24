# Testing

The tools here measure the shipped host and the engine; none of them is product code. `node engine/build.mjs`
installs the WASM engine at `engine/host/out/abi/` (qjs.wasm, its loader qjs.mjs and its stamp
qjs.mjs.build.json), which the native host and every wasm driver load.

## The native host on a real seed

The shipped host's run of a seed address is the native host over the WASM engine. `node engine/build.mjs
native-host` compiles that engine for this platform (`qjs.cwasm`, which only the host built with it runs) and builds
`engine/host/out/apiclient-host` and `apiclient-net-process`:

```
engine/host/out/apiclient-host --engine engine/host/out/abi/qjs.cwasm \
  --user-data-dir <profile directory> --net-process engine/host/out/apiclient-net-process [--additional-trust-anchors <pem>] \
  --seed https://example.com/
```

A host built alone (`cargo build`) runs `--engine <qjs.wasm> --store <object store>`: it compiles the module at its first
run, which takes about a minute, and keeps it in the store.

`--user-data-dir` is the host's profile; one fresh profile per case, so no case starts from another's product.

`--engine-native <qjs-native program>` in place of `--engine` is the development vehicle: the
native engine build (`node engine/build.mjs native`, `engine/host/out/qjs-native-none`) runs as the engine
process, unsandboxed, under the same zone. Its run's first record is `@DEVENGINE`, and `@PROCESS` names the
engine's pid, so `gdb -p <pid>` attaches to it. No reading of such a run is a reading of the shipped engine.

`--scripted-window <file>` in place of `--window` runs the session in a window with no screen, whose person is the file:
an act a line, listed in `host/window/src/scripted.rs`. `-` reads the acts from the standard input as they arrive, so a test
makes each one after it saw what the last led to, as `testing/page_navigation_native.mjs` does. The acts enter where a platform's window hands its own, so they
are judged as a person's, and the window writes each cursor it would show, which `testing/page_cursor_native.mjs` compares
with Chrome's; `testing/element_resize_native.mjs` drags the corners that resize a box and compares each size with Chrome's.
`testing/page_loading_native.mjs` presses Reload, Stop, Back and Forward and compares each request with Chrome's.
`testing/quit_requests_native.mjs` closes the window while the page's server never answers and states what still leaves and how long
the process stays.
`testing/page_acts_native.mjs` scrolls, types and follows a link on a long page that never rests, or on a real one kept on disk
(`--saved <dir>`), and states the time from each act to its picture and the processor time the page's engine spent in between.
Compare two builds by the processor time: the time follows the load of the machine. Neither can be read inside a page, since
`performance.now()`, `Date.now()` and the timers of our pages count work, so a page measures what an operation is charged and
never how long it takes.
`testing/page_visits_native.mjs` visits thirty pages and states the engine processes and their memory after each.
`testing/page_room_native.mjs` grows a page beside its solver in a memory cgroup too small for both.
`testing/saved_pages_native.mjs` serves pages kept on disk to a development engine, whose stops it checks against a list of the
known gaps, and to the shipped one, whose visible text and height it compares with Chrome's.
`testing/integrity_native.mjs` loads scripts, styles and modules that state an `integrity` and compares each answer with Chrome's.
`testing/two_sessions_native.mjs` uses it to open the panel, resize and close over sessions
that share a profile:

```
node testing/two_sessions_native.mjs --host engine/host/out/apiclient-host --engine engine/host/out/abi/qjs.cwasm
```

`testing/random_key_native.mjs` loads, presses and reloads a page over three such sessions and states that no random value is
drawn twice and that the solver draws what the page drew.

## The standing census and its differential oracle

`testing/census/` runs the native host over the seed list `testing/census/seeds.json` (its source is named in
the file; the user sets it), loads each seed twice in Chrome for Testing 155.0.8059.84 just before, and writes
the crash table (`census.md`) and the oracle's divergences (`oracle.md`) per SHA:

```
node testing/census/census.mjs build <sha> <artifacts-root>          # prints the artifacts directory
node testing/census/census.mjs run <artifacts-dir> <out-dir> --backstop-s 300
testing/census/standing.sh <out-root> --backstop-s 300 &             # every newest origin/main, in turn
kill -TERM $(cat <out-root>/standing.pid)                            # stops it at the running seed
```

## Proofs in real Chrome

`testing/poc_chrome.mjs` opens the attacks a result calls proven in real Chrome, from an attacker's page and with
real input, and says of each whether it fired, did not, or cannot be performed from what its record states.
`testing/firing_range/measure.mjs` runs the host over the client-side pages of Google's Firing Range and then that
check, as one measure. `seeds.json` states for each page whether an attacker's page can run script in it and why not, so
the measure counts the attackable pages proven and missed and the claims on pages that are not attackable, which must be
none. Its `--report` compares two runs:

```
node testing/firing_range/measure.mjs <artifacts-dir> <out-dir> --chrome /opt/chrome-for-testing-<version>/chrome
node testing/firing_range/measure.mjs --report <out-dir> <out-dir before>
node testing/poc_chrome.mjs <chrome> <out.json> <result file or directory>...
```

`testing/findings/` holds small pages with attacks on them, each attack with its steps and the verdict a solver must give
it (`rows.json`). `node testing/findings/check.mjs <chrome>` performs them all in real Chrome against a local server.

## The served fixtures

`testing/fixtures/` holds documents this project wrote, each stating in its own prose what it predicts. They are
driven by hand: serve the directory and hand the native host a fixture's address.

```
git ls-files testing/fixtures/                              # the set
node testing/fixtures_server.cjs &                          # serves the directory; FIX_PORT, default 8765
engine/host/out/apiclient-host --engine engine/host/out/abi/qjs.cwasm \
  --user-data-dir <profile directory> --net-process engine/host/out/apiclient-net-process [--additional-trust-anchors <pem>] \
  --seed http://127.0.0.1:8765/<name>
```

The oracle for a served fixture is the server's own access log, `testing/fixtures_access.<port>.log`, which
`fixtures_server.cjs` truncates and stamps at startup and writes before it decides a status. `python3 -m
http.server` is not interchangeable with it: it writes no access log, serves no `<file>.headers` sidecar and
honours no `?pipe=status(...)`. A witness path in one of these documents is a constant, since a path composed
from a computed value is not a concrete string and is never sent. No runner enumerates this directory, so
nothing in it is collected by a gate.

## Rules that are not style

* **One targeted minimal test at a time.** Never a bulk sweep against live sites.
* **Clear storage before concluding any bug.**
* **One run of a live site is not a measurement.** The bytes, the server's answers and the
  order orphans are reached all move under you. Report a live number with its run count, its
  spread, the ENGINE's revision and the HOUR, or do not report it as a comparison — the
  subject's own revision is not ours to state.
  This bullet used to answer that with `a before/after belongs on frozen bytes — a mirror, a
  fixture, a recorded payload replayed`, and the MIRROR half is RETIRED by the project owner:
  a page's scripts and styles are computed and fetched at runtime, so a frozen copy of somebody
  else's site is a program no visitor is served, and this repository carries none. The retired
  wording is kept because a reader who re-derives it from run-to-run variance will re-propose a
  mirror; `.gitignore`'s `testing/fixtures/*` block records the same retirement and the reason
  it does NOT reach a fixture this project WROTE, which is an instrument rather than a capture.
  What replaces the mirror needs no new mechanism: compare on the quantities that do not move
  with reach — a crash's IDENTITY, a conservation identity read WITHIN one sample, a count that
  cannot be true, a value that is wrong rather than small.
* **On a site that aborts, the endpoint count beside the crash is noise.** How much a run
  learned before it died is a function of where the crash landed. The crash record is the
  stable fact.
* Bulk gates (test262, WPT, solvergate) belong to the main agent and are run once, serialized.
