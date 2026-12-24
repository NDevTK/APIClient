# APIClient

A web browser that maps a site's API and finds its script-injection holes while you look at the page.

It loads an address as Chrome does and runs the page's own, unmodified JavaScript. Wherever a value the page cannot
know (part of the address, a server's reply, a stored key, a click) decides a branch, it runs both sides, each in its
own copy of the page that can be paused and resumed. One run gives two views:

- **The app's API**, including endpoints the page never called, with example keys and values and the input that reaches
  each one. A single-page app ships the same code to everyone, so this shows much of the logged-in API while logged out.
- **Security findings**: cross-site scripting and requests an attacker can redirect, each proven by running the attack
  the engine built.

![The solver panel beside a page with a script-injection hole](docs/screenshots/solver-panel-surface.png)

By default it sends only what the page itself would send. A request it worked out by exploring is listed, not sent,
until you allow it for that origin. `SECURITY.md` has the full model.

## The window

The toolbar has back, forward, reload or stop, and an address bar. The page takes your clicks, typing and scrolling. The
count at the right of the address bar, or F12, opens the solver panel, which fills in while the run goes on:

| Tab | What it lists |
|---|---|
| Findings | Attacks the solver ran in this browser and saw work, then the places attacker input reached and nothing is proven yet, which does not mean they are safe; each says whether it is still being tried. What ran only with something no attacker's page can bring about is folded apart, with what it needs. |
| API | The requests of the page's code, grouped by endpoint, with those it has not sent on this visit; the events someone else can cause; and the pages it leads to. **attacker** leaves only what an attacker chooses a part of or can make the page send. |
| Not sent | The requests that were worked out and not sent, by origin and reason. **Grant…** allows more at that origin, after a confirmation the host draws itself. |
| Gaps | The unbuilt engine features this page ran into. Results after one may be incomplete. |

A record opens to its details: the request with the values to fill in, where each value comes from, what an attacker
can choose, and the steps that lead there. A request can be copied as an address, `curl`, `fetch()` or HTTP, or filled in and
sent from the panel.

![A proven finding, with the steps that reproduce it](docs/screenshots/solver-panel-record.png)

**PoC page** copies the steps as one HTML file an attacker would host. Its buttons open the page and post the messages. What
the victim has to do, such as a click, is written out for you to do by hand, and nothing in the file runs on the site under
test. Its first lines say whether the attack has fired, what no run asked the server and where the file has to be hosted.

Not built yet: more than one tab, and a view of the worlds a run forked.

## Running a downloaded build

There is a package for Linux (x64), Windows (x64) and macOS (Apple silicon). Each presents itself as Chrome 159 on the
system it runs on. On a system with no measured Chrome, such as an Intel Mac or Windows on Arm, it refuses to start and
says what is missing.

On Linux a page is drawn in the fonts of the machine, as Chrome draws it there. On Windows and macOS it is drawn in the ones the
browser brings, DejaVu, Liberation and Noto Sans CJK, so text looks different from Chrome's until those systems' fonts are read too. Emoji are
drawn in colour on Linux where the machine's emoji font holds pictures, as Noto Color Emoji does. On the others, and in a canvas, a
black sign, a box or a gap stands in their place, as the font of the text has it.

### Linux

1. Pick a run's result on the `ci-results` branch: `ci/<revision>/package-linux-x64.md` names the artifact and
   its download address, which GitHub serves to a signed-in account until the repository's artifact retention
   ends. `build-linux-x64.md` beside it states the build's own verdict and the oldest glibc the binaries run on.
2. Unzip the download, then `tar -xzf apiclient-linux-x64-<revision>.tar.gz`, `cd` into the directory, and check
   it with `sha256sum -c SHA256SUMS`.
3. `./run.sh https://example.com/` opens the window on that seed. The profile is kept in
   `~/.local/share/apiclient` (`APICLIENT_DATA` moves it). The network process trusts the followed Chrome's
   root store, compiled in, as Chrome does on every OS; behind a TLS-intercepting proxy, `APICLIENT_CA_BUNDLE`
   names a PEM file holding its CA, which the host adds as Chrome's enterprise policy would. Closing the
   window ends the session. The window loads the X11 keyboard library at run time, which a desktop install has;
   a minimal one adds it (`sudo apt-get install libxkbcommon-x11-0` on Debian and Ubuntu).
4. On a system that restricts unprivileged user namespaces (Ubuntu 23.10 and later), the host refuses to start
   and says so, because its sandbox is built on them. Allow this directory's binaries once, as Ubuntu allows
   Chrome: `sudo bash apparmor/install.sh "$PWD/*"`.

### Windows

The package `apiclient-windows-x64-<revision>` runs on 64-bit Windows 10 or 11 on x64. It holds
`apiclient-host.exe` (the browser and its window), `apiclient-net-process.exe` (the network process),
`qjs.cwasm` and `qjs.mjs.build.json` (the compiled engine and its build stamp), `run.cmd` and `SHA256SUMS`.

1. Pick a run's result on the `ci-results` branch: `ci/<revision>/package-windows-x64.md` names the artifact and
   its download address, which GitHub serves to a signed-in account until the repository's artifact retention
   ends. `smoke-windows-x64.md` beside it records that package running a real seed on a Windows runner.
2. Extract the download (Explorer's "Extract All", or `tar -xf apiclient-windows-x64-<revision>.zip` in a
   terminal) and open PowerShell in the extracted directory. Check it against `SHA256SUMS`; this prints nothing
   when every file matches:
   ```
   Get-Content SHA256SUMS | ForEach-Object { $h, $f = $_ -split '\s+', 2; if ((Get-FileHash -Algorithm SHA256 $f).Hash -ne $h) { "MISMATCH $f" } }
   ```
3. Windows marks downloaded files as coming from the internet, and the binaries are not signed. Clear the mark
   once so they start: `Get-ChildItem | Unblock-File`. Where Smart App Control is on, it refuses unsigned
   programs whatever the mark; it has to be off for this build to run.
4. `.\run.cmd https://example.com/` (or `run.cmd https://example.com/` from `cmd`) opens the window on that seed.
   The profile is kept in `%LOCALAPPDATA%\APIClient` (`APICLIENT_DATA` moves it). Behind a
   TLS-intercepting proxy, `APICLIENT_CA_BUNDLE` names a PEM file holding its CA. Closing the window ends the
   session. `.\apiclient-host.exe --sandbox-selftest` starts the engine role under the Windows sandbox and says
   whether it held.

### macOS

The package `apiclient-macos-arm64-<revision>` runs on Apple silicon Macs. It holds `apiclient-host` (the
browser and its window), `apiclient-net-process` (the network process), `qjs.cwasm` and `qjs.mjs.build.json` (the
compiled engine and its build stamp), `run.sh` and `SHA256SUMS`.

1. Pick a run's result on the `ci-results` branch: `ci/<revision>/package-macos-arm64.md` names the artifact and
   its download address; `smoke-macos-arm64.md` beside it records the package running a real seed on a macOS
   runner.
2. Unzip the download, then `tar -xzf apiclient-macos-arm64-<revision>.tar.gz`, `cd` into the directory, and
   check it with `shasum -a 256 -c SHA256SUMS`.
3. macOS quarantines what a browser downloads, and Gatekeeper refuses to start an unsigned program that carries
   the quarantine attribute; these binaries are not signed by a developer. Lift it from this directory once:
   `xattr -dr com.apple.quarantine .`
4. `./run.sh https://example.com/` opens the window on that seed. The profile is kept in
   `~/Library/Application Support/APIClient` (`APICLIENT_DATA` moves it); behind a TLS-intercepting proxy,
   `APICLIENT_CA_BUNDLE` names a PEM file holding its CA. Closing the window ends the session.

## Building

The engine builds on Linux only; the packages for Windows and macOS are built by CI.

Requirements: Node 22, clang 18, and Rust 1.97 for the host. The WASM engine also needs an emsdk installed
at `engine/.work/emsdk`, because build.mjs spawns `engine/.work/emsdk/upstream/emscripten/emcc`.

```
npm install
node engine/build.mjs                # the shipped engine: the Memory64 WASM build
node engine/build.mjs native         # the native engine build
node engine/build.mjs native-host    # the Rust host beside the WASM engine
```

`build.mjs` compiles, links, stamps and installs, and runs no document. The stages run afterwards against what it
installed, each refusing an artifact whose stamp is not this checkout's build:

```
node engine/stages.mjs native [min]  # the native build's fixture documents and their parity stages
node engine/stages.mjs native-host   # the Rust host over a fixture, on the WASM engine and, where built, the native one
node engine/stages.mjs gates [min]   # the gate suite (slow), after the default build
```

A single fixture document runs against a native build: `qjs-native-none --doc <name>`. The document names
are `TF_DOCS` in `engine/host/test_forced.c`.

### Running it

`node engine/build.mjs` installs the WASM engine at `engine/host/out/abi/qjs.wasm`, and `node engine/build.mjs
native-host` compiles it for this platform (`qjs.cwasm`) and builds the host that runs it, and its network process, in
`engine/host/out`:

```
engine/host/out/apiclient-host --engine engine/host/out/abi/qjs.cwasm \
  --user-data-dir <profile directory> --net-process engine/host/out/apiclient-net-process [--additional-trust-anchors <pem>] \
  --window --seed https://example.com/
```

Without `--window` it runs headless. `--user-data-dir` is the profile, as Chromium names it: what the host keeps across sessions, the record store of
the product's identities among it, lives there; a run in a fresh one starts from an empty product.

`--engine-native <qjs-native program>` runs the native engine build in place of `--engine` (Linux,
development only). The host writes the result document to stdout as one `@RESULT` line (and `@PARK` for
the parked frontier), and its records (`@SEND`, `@E`, DFAIL sites and the rest) to stderr as JSON lines.

## Layout

| Path | What it is |
|---|---|
| `engine/qjs`, `engine/lexbor` | The JavaScript engine, grown from QuickJS, and the DOM, HTML, CSS and URL parsers, grown from Lexbor (C). |
| `engine/host` | The browser components (`browser/`), the scheduler and solver (`solver/`) and the test documents (`fixture/`, driven by `test_forced.c`) (C). |
| `host/` | The program itself, a Rust workspace: the window and session (`src/`, `window`, `compositor`), the trusted zone that decides every request (`zone`), the network process (`net_process`) with its own TLS, HTTP and QUIC stack ported from Chromium (`net_stack`), and the sandbox for Linux, Windows and macOS (`sandbox`). |
| `testing/` | Real-site runs, comparisons against real Chrome, and the CI scripts. `testing/README.md` is the guide. |
| `engine/*.mjs` | Build, check and publish tools (Node). None of it ships. |

Pages run in a WebAssembly engine inside an operating-system sandbox, one process per origin. No JavaScript runs in
the host. `docs/spec/host.md` and `docs/spec/network-stack.md` say more.

## Tests

GitHub Actions runs them, and <https://ndevtk.github.io/APIClient/> shows the results. The raw tables are on the
`ci-results` branch under `ci/<revision>/`.

| Workflow | What it runs | When |
|---|---|---|
| `fixtures` | Every test document on the native engine | Each batch of changes, before it reaches `main` |
| `test262` | The JavaScript conformance suite | When the JavaScript engine changes |
| `wpt` | The web platform tests | Daily, when `main` has moved |
| `host-matrix` | The host on Linux, Windows and macOS, and the three packages, each run on its own system | By hand |
| `chrome-roll` | Whether a newer major Chrome is out, and what differs | Daily |

## Contributing

`CLAUDE.md` is the specification every change follows, with rules for each area in `docs/spec/`. The licenses of the
work this builds on are in `THIRD_PARTY_LICENSES.md`.
