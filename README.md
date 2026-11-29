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
| `host/` | The native host, a Rust workspace. `src/` is the `apiclient-host` binary: the session, the trusted zone's fetch and the engine-process side of the ABI. `engine` embeds the WASM engine through wasmtime. `zone` is the trusted zone's egress policy, URL and referrer logic. `net` and `net_process` hold the network process, which links libcurl-impersonate. `sandbox` is the OS sandbox and platform layer, with a backend each for Linux, Windows and macOS. `check` is `check.h`'s DCHECK/CHECK/DFAIL in Rust. `modules/` holds the cookie jar, the HTTP cache, fetch metadata, MIME sniffing and the public suffix list. |
| `engine/*.mjs` | Build, gate and publish tooling (Node). It is not product code. |
| `testing/` | The standing real-site census and its Chrome oracle (`testing/census`), the native oracle drivers (`testing/native`), the wire capture against real Chrome, and the CI matrix script. |

## Building and running

Requirements: Node 22, clang 18, and Rust 1.97 for the host. The WASM engine also needs an emsdk installed
at `engine/.work/emsdk`, because build.mjs spawns `engine/.work/emsdk/upstream/emscripten/emcc`.

```
npm install
node engine/build.mjs                # the shipped engine: the Memory64 WASM build
node engine/build.mjs native dev min # the native engine build and its fixture sessions
node engine/build.mjs native-host    # the Rust host, run over a fixture against the WASM engine
node engine/build.mjs gates          # the gate suite (slow)
```

A single fixture document runs against a native build: `qjs-native-none --doc <name>`. The document names
are `TF_DOCS` in `engine/host/test_forced.c`.

Several agents share one checkout. Run builds from a frozen snapshot of one revision:
`engine/frozen_snapshot.sh <sha> <name> node engine/build.mjs …`.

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

- It is Rust, apart from established C libraries that a requirement forces, such as BoringSSL and
  curl-impersonate for matching Chrome on the wire, and the project's own layout, paint and rasterizer.
- Every process that parses untrusted bytes runs in an OS sandbox. The engine instances also have the WASM
  wall, and the network process is the zone's only route to the network.
- It targets Linux, Windows and macOS.
- No JavaScript runs in the product. The Chrome extension and the Node trusted zone are deleted. The zone owns
  egress, referrer, cookies, the HTTP cache, fetch and provisioning.

The host has no window yet: a run is a command line whose output is the result document and the record stream
above. The browser UI is being built in the host: a native window composited by the zone, a sandboxed chrome
process, and panels that show the observed world beside what solving computed.

## CI

`.github/workflows/host-matrix.yml` runs only when started by hand. Given a revision, it builds and tests the
Rust host on Linux, Windows and macOS. It commits each runner's result to the `ci-results` branch as
`ci/<revision>/<runner>.md`.
