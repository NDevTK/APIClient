# APIClient

A spec-compliant concolic web browser. It loads a seed address the way a browser does and runs the page's
unmodified bundle on a patched QuickJS over a Lexbor DOM, under forced multi-path execution: wherever a value
the page cannot know (a URL component, a reply, a stored key, a user act) decides a branch, both arms run, each
in its own copy-on-write world that can be parked and resumed. One run produces two views:

- the app's API surface, including endpoints the page never calls, with computed example keys and values and
  the inputs that reach each one;
- security findings (XSS sinks, attacker-steered requests), each proven by firing the PoC the engine built.

The goal is to learn the logged-in surface while logged out, because a single-page app ships the same bundle
to everyone.

`CLAUDE.md` is the specification every change follows. `docs/claude-record.md` holds the history behind its
rules.

## Layout

| Path | What it is |
|---|---|
| `engine/qjs` | QuickJS, grown into the forced-execution engine (C). |
| `engine/lexbor` | Lexbor, the DOM, HTML and CSS parsers and URL (C). |
| `engine/host` | The browser components (`browser/`), the scheduler and solver (`solver/`), and the fixture driver `test_forced.c` (C). |
| `host/` | The native host, a Rust workspace. `src/` is the `apiclient-host` binary: the session, the trusted zone's fetch and the engine-process side of the ABI. `engine` embeds the WASM engine through wasmtime. `zone` is the trusted zone's egress policy, URL and referrer logic. `net` and `net_process` hold the network process; the zone resolves and connects every socket the network process speaks over and hands it the connected socket. `net_stack` is the network process's own Rust stack (TLS, HTTP/1.1, HTTP/2, QUIC), being built to replace libcurl-impersonate and BoringSSL, which the network process links until `net_stack` matches Chrome on the wire. `sandbox` is the OS sandbox and platform layer, with a backend each for Linux, Windows and macOS. `check` is `check.h`'s DCHECK/CHECK/DFAIL in Rust. `modules/` holds the cookie jar, the HTTP cache, fetch metadata, MIME sniffing and the public suffix list. |
| `engine/*.mjs` | Build, gate and publish tooling (Node). It is not product code. |
| `testing/` | The standing real-site census and its Chrome oracle (`testing/census`), the native oracle drivers (`testing/native`), the wire capture against real Chrome, and the CI matrix script. |

## Platforms

Linux, macOS and Windows run the browser from a package each run of the CI workflow publishes (see CI), a real
site in the host's window with no build of your own; CI's smoke job runs each package on its own platform's
runner.

| OS | What runs | What does not, and why |
|---|---|---|
| Linux (x64) | Everything in this file: the package `apiclient-linux-x64-<revision>`, or a build from source. | |
| macOS (Apple silicon) | The package `apiclient-macos-arm64-<revision>`, in its window, under the Seatbelt sandbox. | Building the engine from source, which `engine/build.mjs` does on Linux. |
| Windows (x64) | The package `apiclient-windows-x64-<revision>`, in its window, under the Windows sandbox (restricted tokens, a job, an alternate desktop, win32k lockdown, and an AppContainer for the network process). | Building the engine from source. |

The host presents the OS it runs on, as a person's Chrome there does: the user agent, client hints and navigator
values are the followed Chrome's, measured on that OS (`engine/followed_chromium.json`). On an OS with no
measured row, such as an Intel Mac or Windows on Arm, it refuses to start and names the measurement it lacks.

The WASM engine (`qjs.wasm`) is the same file on every OS, but `engine/build.mjs` builds it on Linux.

### Running a downloaded build on Linux

1. Pick a run's result on the `ci-results` branch: `ci/<revision>/package-linux-x64.md` names the artifact and
   its download address, which GitHub serves to a signed-in account until the repository's artifact retention
   ends. `build-linux-x64.md` beside it states the build's own verdict and the oldest glibc the binaries run on.
2. Unzip the download, then `tar -xzf apiclient-linux-x64-<revision>.tar.gz`, `cd` into the directory, and check
   it with `sha256sum -c SHA256SUMS`.
3. `./run.sh https://example.com/` opens the window on that seed. The object store and the profile are kept in
   `~/.local/share/apiclient` (`APICLIENT_DATA` moves them). The network process trusts the package's
   `chrome-root-store.pem`, the followed Chrome's root store (`engine/chrome_root_store.mjs`), as Chrome does on
   every OS; behind a TLS-intercepting proxy, `APICLIENT_CA_BUNDLE` names a PEM file holding its CA. Closing the
   window ends the session. The window loads the X11 keyboard library at run time, which a desktop install has;
   a minimal one adds it (`sudo apt-get install libxkbcommon-x11-0` on Debian and Ubuntu).
4. On a system that restricts unprivileged user namespaces (Ubuntu 23.10 and later), the host refuses to start
   and says so, because its sandbox is built on them. Allow this directory's binaries once, as Ubuntu allows
   Chrome: `sudo bash apparmor/install.sh "$PWD/*"`.

### Running a downloaded build on Windows

The package `apiclient-windows-x64-<revision>` runs on 64-bit Windows 10 or 11 on x64. It holds
`apiclient-host.exe` (the browser and its window), `apiclient-net-process.exe` (the network process),
`qjs.wasm` and `qjs.mjs.build.json` (the engine and its build stamp), `chrome-root-store.pem` (the followed
Chrome's root store, the network process's CA bundle), `run.cmd` and `SHA256SUMS`.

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
   The object store and the profile are kept in `%LOCALAPPDATA%\APIClient` (`APICLIENT_DATA` moves them). Behind a
   TLS-intercepting proxy, `APICLIENT_CA_BUNDLE` names a PEM file holding its CA. Closing the window ends the
   session. `.\apiclient-host.exe --sandbox-selftest` starts the engine role under the Windows sandbox and says
   whether it held.

### Running a downloaded build on macOS

The package `apiclient-macos-arm64-<revision>` runs on Apple silicon Macs. It holds `apiclient-host` (the
browser and its window), `apiclient-net-process` (the network process), `qjs.wasm` and `qjs.mjs.build.json` (the
engine and its build stamp), `chrome-root-store.pem` (the followed Chrome's root store, the network process's CA
bundle), `run.sh` and `SHA256SUMS`.

1. Pick a run's result on the `ci-results` branch: `ci/<revision>/package-macos-arm64.md` names the artifact and
   its download address; `smoke-macos-arm64.md` beside it records the package running a real seed on a macOS
   runner.
2. Unzip the download, then `tar -xzf apiclient-macos-arm64-<revision>.tar.gz`, `cd` into the directory, and
   check it with `shasum -a 256 -c SHA256SUMS`.
3. macOS quarantines what a browser downloads, and Gatekeeper refuses to start an unsigned program that carries
   the quarantine attribute; these binaries are not signed by a developer. Lift it from this directory once:
   `xattr -dr com.apple.quarantine .`
4. `./run.sh https://example.com/` opens the window on that seed. The object store and the profile are kept in
   `~/Library/Application Support/APIClient` (`APICLIENT_DATA` moves them); behind a TLS-intercepting proxy,
   `APICLIENT_CA_BUNDLE` names a PEM file holding its CA. Closing the window ends the session.

## Building and running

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
node engine/stages.mjs native-host   # the Rust host over a fixture, on the WASM engine and the native one
node engine/stages.mjs gates [min]   # the gate suite (slow), after the default build
```

A single fixture document runs against a native build: `qjs-native-none --doc <name>`. The document names
are `TF_DOCS` in `engine/host/test_forced.c`.

Several agents share one checkout. Run builds from a frozen snapshot of one revision:
`engine/frozen_snapshot.sh <sha> <name> node engine/build.mjs …`, which holds a build slot while the build runs.
The stages need no slot: run `nice -n 15 node engine/stages.mjs …` in that snapshot afterwards.

### Running a real site

`node engine/build.mjs` installs the WASM engine at `engine/host/out/abi/qjs.wasm`, and `node engine/build.mjs
native-host` builds the host and its network process beside it in `engine/host/out`:

```
engine/host/out/apiclient-host --engine engine/host/out/abi/qjs.wasm --store <object store> \
  --user-data-dir <profile directory> --net-process engine/host/out/apiclient-net-process --ca-bundle /etc/ssl/certs/ca-certificates.crt \
  --seed https://example.com/
```

`--user-data-dir` is the profile, as Chromium names it: what the host keeps across sessions, the record store of
the product's identities among it, lives there; a run in a fresh one starts from an empty product.

`--engine-native <qjs-native program>` runs the native engine build in place of `--engine`/`--store` (Linux,
development only). The host writes the result document to stdout as one `@RESULT` line (and `@PARK` for
the parked frontier), and its records (`@SEND`, `@E`, DFAIL sites and the rest) to stderr as JSON lines.

`testing/census/census.mjs` builds that pair at a revision and runs the seed list `testing/census/seeds.json`
(testing/README.md).

## The native host

The host is the browser the person uses, so time travel covers the whole product.

- It is Rust, apart from the project's own layout, paint and rasterizer. The network process still links
  curl-impersonate and BoringSSL; they are being replaced by the host's own Rust network stack
  (`host/net_stack`), which must send exactly what Chrome sends before the switch deletes them.
- Every process that parses untrusted bytes runs in an OS sandbox. The engine instances also have the WASM
  wall, and the network process is the zone's only route to the network.
- It targets Linux, Windows and macOS.
- No JavaScript runs in the product. The Chrome extension and the Node trusted zone are deleted. The zone owns
  egress, referrer, cookies, the HTTP cache, fetch and provisioning.

`--window` opens the host's browser window and shows the person's world in it:

```
engine/host/out/apiclient-host --engine engine/host/out/abi/qjs.wasm --store <object store> \
  --net-process engine/host/out/apiclient-net-process --ca-bundle /etc/ssl/certs/ca-certificates.crt \
  --window --seed https://example.com/
```

- The window is winit's, and softbuffer presents it (`host/window`). It is the platform layer's windowing on X11,
  Wayland, Win32 and AppKit.
- The zone composites the frames it is handed (`host/compositor`). A frame is checked RGBA that an engine
  process painted with the project's own layout, paint and rasterizer. The zone decodes no format.
- Closing the window is the person's stop: the session writes its frontier and prints its result.
- The person's world runs in an engine instance of its own, which does not fork. Solving instances re-execute
  it: their trunk's requests are answered from the person's instance's record, never sent again. The person's
  instance's result is printed as `[host] @OBSERVEDRESULT`, beside the solver's `@RESULT`, and never merged
  into it.

- The chrome is a script-free document that a sandboxed chrome process draws (`host/src/chrome.rs`) from view
  state the zone hands it: one tab, whose title, loading spinner and crashed state it shows, and a toolbar with
  reload, an address bar that edits and navigates, and back and forward buttons.
- The zone keeps the session history of the person's tab (`host/src/navigation_controller.rs`): an entry for each
  document the person's navigations load, and the entries a page adds to its own document (`pushState`,
  fragments), which its engine instance states as it applies them. Back and forward between entries of the shown
  document go to that instance, which fires `popstate`; to another document's entry they load that document
  again, since no back/forward cache keeps it.
- In the page's area the person's primary-button clicks, typed text and keys reach their world.
- Resizing the window, or docking the solver panel, is a new viewport reading: the page relays out and gets
  `resize` and its media query changes in the order Chrome fires them.

### The solver panel

F12, or the record count beside the address bar, docks the solver panel at the right of the page. A sandboxed
chrome process draws it as a script-free document from view state the zone hands it, and every click on it is
checked against what the zone last showed.

- Surface: the records solving has found so far, streamed in as they land, in the four record classes (plain
  API, security-relevant API, request findings, sink findings). Each row states computed facts, never a rank,
  and the person filters by class and by fact (fire-verified, credentialed, orphan drive, victim act, assumes
  state) and sorts by when it was learned, address, method, origin, input class or verification.
- A record's detail: its request, egress signals, attacker roots, minimal input class, assumed state, and per
  witness its verification, world, the person's steps and the attack's steps.
- Egress: the requests solving composed that the egress policy refused, one per request identity, grouped by
  origin and the signal that refused them, with what a grant at that origin would release.

![The solver panel's Surface list on excalidraw.com](docs/screenshots/solver-panel-surface.png)

![A record's detail in the solver panel](docs/screenshots/solver-panel-record.png)

Not built yet: session history entries that a page's own cross-document navigations make (links, forms), more
than one tab, scrolling, the zone-drawn confirmation that widens an origin's egress, and a timeline of the
worlds that solving forked.

## CI

`.github/workflows/host-matrix.yml` runs only when started by hand. Given a revision, it tests the Rust host on
Linux, Windows and macOS (`testing/ci/host_matrix.sh`), builds the release WASM engine and the Linux host with
`node engine/build.mjs release native-host` (`testing/ci/build_linux.sh`) and the Windows and macOS hosts with
cargo (`testing/ci/build_host.sh`), uploads one package per platform as a workflow artifact
(`testing/ci/package.sh`), and runs each package on its own platform's runner against https://example.com/,
headless and in its window (`testing/ci/smoke_package.sh`). It commits each job's result to the `ci-results`
branch under `ci/<revision>/`: a matrix runner's as `<runner>.md`, a build's as `build-<platform>.md`, a
package's, with its download address, as `package-<platform>.md`, and its run's as `smoke-<platform>.md`. The newest result is the branch's tip commit (`git log origin/ci-results`): the
directories are named by revision, so they sort by hash, not by time.
