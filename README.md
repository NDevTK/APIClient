# APIClient

A web browser that maps a site's API and finds its script-injection holes while you look at the page.

It loads an address as Chrome does and runs the page's own, unmodified JavaScript. Wherever a value the page cannot
know (part of the address, a server's reply, a stored key, a click) decides a branch, it runs both sides, each in its
own copy of the page that can be paused and resumed. One run gives two views:

- **The app's API**, including endpoints the page never called, with example keys and values and the input that reaches
  each one. A single-page app ships the same code to everyone, so this shows much of the logged-in API while logged out.
- **Security findings**: cross-site scripting and requests an attacker can redirect, each proven by running the attack
  the engine built.

![The window: the sign-in page of a NocoDB without an account on the left, and the requests that its code can make on the right](docs/screenshots/solver-panel-surface.png)

By default it sends only what the page itself would send. A request it worked out by exploring is listed, not sent,
until you allow it for that origin. `SECURITY.md` has the full model.

## The window

Each page has a tab on top, with its title: **+** or Ctrl+T opens one, its cross, the middle button or Ctrl+W closes it,
Ctrl+Tab goes to the next, and you can drag it to another place. A link opens in one behind with Ctrl or the middle button.
Below stand back, forward, reload or stop, and the address, which you can type in. The count at the right of the address, or
F12, closes and opens the solver panel, which fills in while the run goes on; drag its left edge to make it wider. The page
stands beside it and takes clicks, the wheel and the keys, once you have clicked in it: select, copy and paste, find words with
Ctrl+F, the menu of the second button, downloads, and the shortcuts of Chrome. Of images it draws PNG, JPEG, GIF,
WebP, AVIF, BMP, ICO and SVG, the first picture of an animation alone.

| Tab | What it lists |
|---|---|
| Findings | Attacks the solver ran in this browser and saw work. An empty list never means that a page is safe. |
| API | The requests of the page's code, grouped by endpoint, with those it has not sent on this visit, and the pages it leads to. **attacker** leaves only what an attacker chooses a part of. |
| Not sent | The requests that were worked out and not sent, by origin and reason. **Grant…** allows more at that origin, after a confirmation the host draws itself. |
| Gaps | The unbuilt engine features this page ran into. Results after one may be incomplete. |

A record opens to its details: what the request needs, such as a key, cookies or its origin, each field with a value to use and
where that comes from, what an attacker can choose, and the questions of the page that lead there. A value that nobody has is
marked as made up. A request can be copied as an address, `curl`, `fetch()` or HTTP. **Send…** opens it as a form with a field for
each value; what you send goes out as the page would send it, after the window has shown it to you where it takes your cookies or
may change something.

**PoC page** copies the steps as one HTML file an attacker would host. Its buttons open the page and post the messages. What
the victim has to do, such as a click, is written out for you to do by hand, and nothing in the file runs on the site under
test. Its first lines say whether the attack has fired, what no run asked the server and where the file has to be hosted.

Not built yet: a value for each field of a request that the page never sent (many say "no value known"), writing in a page's
editors, dragging, full screen, zoom, sound, printing, the clipboard and a choice of files on Windows and macOS, the
places that attacker input reached without a proof, the events that others can cause, and a view of the worlds a run forked.

## Running a downloaded build

There is a package for Linux (x64), Windows (x64) and macOS (Apple silicon). Each presents itself as Chrome 159 on the
system it runs on. On a system with no measured Chrome, such as an Intel Mac or Windows on Arm, it refuses to start and
says what is missing.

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
`apiclient-renderer-process.exe` (the engine that runs and solves pages), `run.cmd` and `SHA256SUMS`.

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
   session. `.\apiclient-host.exe --sandbox-selftest` starts the network process and a renderer under the Windows sandbox and says
   whether it held.

### macOS

The package `apiclient-macos-arm64-<revision>` runs on Apple silicon Macs. It holds `apiclient-host` (the
browser and its window), `apiclient-net-process` (the network process),
`apiclient-renderer-process` (the engine that runs and solves pages), `run.sh` and `SHA256SUMS`.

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

Rust is all a build needs: `rust-toolchain.toml` names the version. Node 22 runs the build script and the checks.

```
npm install
node tools/host_build.mjs        # the three programs into out/, for release
node tools/host_build.mjs dev    # the same with debug assertions armed
```

The packages for Linux, Windows and macOS are built by GitHub (`.github/workflows/host-matrix.yml`).

### Running it

```
out/apiclient-host --user-data-dir <profile directory> [--additional-trust-anchors <pem>] --window --seed https://example.com/
```

The page and the solver's work on it are two processes, so the page draws and scrolls while the solver runs, and either may end without
the other.

Without `--window` it runs headless. `--user-data-dir` is the profile, as Chromium names it: what the host keeps across sessions lives there.

The host writes its records to stderr as JSON lines: the requests it sends (`@SEND`), and of the pages it
solves what was proven (`@FOUND`), the requests their code composes (`@RECORD`) and what they came to that is not built (`@GAP`).

## Layout

| Path | What it is |
|---|---|
| `renderer/` | The engine: JavaScript, DOM, HTML, CSS, the event loop and the solver, in Rust, built so that a page's whole state can be forked, parked and resumed (`docs/renderer-design.md`). |
| `renderer_process/`, `messages/` | The engine as a program that seals itself in the sandbox, and the typed messages between it and the host. |
| `audio/` | What Web Audio renders, for the engine: each kind of node, as Blink computes it. |
| `raster/`, `fonts/`, `url/`, `unicode/`, `cookies/`, `csp/`, `mime_sniff/`, `encoding/`, `crypto/`, `math/` | What the engine and the host both build with: the rasterizer, the reader of fonts, the one parser of addresses, Unicode's tables, the rules of cookies, what a content security policy blocks, the types of files, the encodings of texts, cryptography ported from BoringSSL, and Math's functions. |
| `host/` | The program itself: the window and session (`src/`, `window`), the trusted zone that decides every request (`zone`), the network process (`net_process`) with its own TLS, HTTP and QUIC stack ported from Chromium (`net_stack`), and the sandbox for Linux, Windows and macOS (`sandbox`). |
| `testing/` | Real-site runs, comparisons against real Chrome, and the CI scripts. `testing/README.md` is the guide. |
| `tools/` | Build, check and publish tools (Node). None of it ships. |

Pages run in the engine inside an operating-system sandbox, two processes for the page you visit: it, and the solver's work on it. No JavaScript runs in
the host. `docs/spec/host.md` and `docs/spec/network-stack.md` say more.

## Tests

GitHub Actions runs them, and <https://ndevtk.github.io/APIClient/> shows the results. The raw tables are on the
`ci-results` branch under `ci/<revision>/`.

| Workflow | What it runs | When |
|---|---|---|
| `tests`, `heap` | Every test of the workspace on Linux and Windows, and the heap under Miri | After each landing that reaches them |
| `test262` | The JavaScript standard's own tests, on the engine | Once a day, when the engine changed |
| `host-matrix` | The host on Linux, Windows and macOS, and the three packages, each run on its own system | By hand |
| `chrome-roll` | Whether a newer major Chrome is out, and what differs | Daily |

## Contributing

`CLAUDE.md` is the specification every change follows, with rules for each area in `docs/spec/`. The licenses of the
work this builds on are in `THIRD_PARTY_LICENSES.md`.
