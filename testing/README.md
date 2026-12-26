# Testing

The tools here measure the shipped browser; none of them is product code. `node tools/host_build.mjs` builds its three programs into
`out/`: `apiclient-host`, `apiclient-net-process` and `apiclient-renderer-process`, which runs and solves pages.

## The host on a real seed

```
out/apiclient-host --user-data-dir <profile directory> [--additional-trust-anchors <pem>] --seed https://example.com/
```

`--user-data-dir` is the host's profile; one fresh profile per case, so no case starts from another's product.

`--scripted-window <file>` in place of `--window` runs the session in a window with no screen, whose person is the file:
an act a line, listed in `host/window/src/scripted.rs`. `-` reads the acts from the standard input as they arrive, so a test
makes each one after it saw what the last led to. The acts enter where a platform's window hands its own, so they are judged as
a person's. `testing/window_native.mjs` types an address, goes back, reloads, sends a request that the solver found and closes the
window, over two sessions that share a profile, and keeps pictures of the window with `--pictures <dir>`:

```
node testing/window_native.mjs --host out/apiclient-host
```

`testing/page_alone_native.mjs` kills the process of the page and that of its solver in turn, on Linux, and looks whether the other
goes on.

`testing/saved_pages_native.mjs` serves pages kept on disk and says of each what the solver found, what it came to that is not
built, and whether its renderer lived. `testing/integrity_native.mjs` loads scripts, styles and modules that state an `integrity`
and compares each answer with Chrome's. `testing/solving_sends_native.mjs` compares what a server is asked with what the page does
on a visit, and `testing/navigation_native.mjs` the headers of each navigation, a page's own and the person's, with those that
Chrome sent for the same acts, and what a page finds of the cookies, the storage and the history state that another left.

Four more read what a server is asked by a session without a window, each run as
`node testing/<name>.mjs --host <apiclient-host>`, the last two with `--chrome <binary>` too.
`cors_preflight_native` counts the preflights of a page's cross-origin requests, and `observed_repeat_native` the sends of a
request the page makes twice; given `--chrome` alone, each reads the same page in Chrome.
`cookie_h2_native` compares the HTTP/2 frames of a page's cookies with Chrome's, and `wire_h1_native` the HTTP/1.1 bytes of a page's
requests.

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

## Rules that are not style

* **One targeted minimal test at a time.** Never a bulk sweep against live sites.
* **Clear storage before concluding any bug.**
* **One run of a live site is not a measurement.** The bytes, the server's answers and the
  order orphans are reached all move under you. Report a live number with its run count, its
  spread, the ENGINE's revision and the HOUR, or do not report it as a comparison — the
  subject's own revision is not ours to state.
  This repository keeps no copy of anybody else's site. Compare what does not move with reach:
  a crash's identity, an identity read within one sample, a count that cannot be true, a value
  that is wrong rather than small.
* **On a site that aborts, the endpoint count beside the crash is noise.** How much a run
  learned before it died is a function of where the crash landed. The crash record is the
  stable fact.
* The corpora (test262, WPT) belong to the main agent and run once a day on GitHub's machines.
