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
| `host/` | The native host, a Rust workspace. `engine` embeds the WASM engine through wasmtime. `zone` is the trusted zone's egress, URL and referrer logic. `net` and `net_process` hold the network process, which links libcurl-impersonate. `sandbox` is the OS sandbox. `modules/` holds fetch metadata, the cookie jar and the public suffix list. |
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
  --net-process engine/host/out/apiclient-net-process --ca-bundle /etc/ssl/certs/ca-certificates.crt \
  --seed https://example.com/
```

`testing/census/census.mjs` builds that pair at a revision and runs the seed list `testing/census/seeds.json`
(testing/README.md).

## Status of the migration

The product is moving to a native host. It is the browser the person uses, its UI included, so time travel
covers the whole product.

- The host is Rust, apart from established C libraries that a requirement forces, such as BoringSSL for
  matching Chrome on the wire.
- Every process that parses untrusted bytes runs in an OS sandbox: the engine instances (which also have the
  WASM wall), the network process and the chrome renderer.
- The shipped host targets Linux and Windows.

No JavaScript runs in the product. The Chrome extension and the Node trusted zone are deleted: the native host
runs the census's seeds, and its zone owns egress, referrer, cookies, the HTTP cache, fetch and provisioning.

## CI

`.github/workflows/host-matrix.yml` runs only when started by hand. Given a revision, it builds and tests the
Rust host on Linux, Windows and macOS. It commits each runner's result to the `ci-results` branch as
`ci/<revision>/<runner>.md`.
