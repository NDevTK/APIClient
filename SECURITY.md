# Security model

The analyzer runs untrusted web bundles to learn their API surface, so the page, its bundle and the engine that
executes it are all assumed hostile. This file is the threat model of the native host (`host/`): what is
trusted, each boundary and the code that enforces it, and where the residuals are stated. CLAUDE.md's
Architecture and Security sections are the rules; where this file and they disagree, CLAUDE.md governs.

Every claim names a mechanism by file and symbol, never by line number. `git grep` the symbol: the answer is
either the mechanism or its absence, and an absence is a finding about this file.

## Trust zones

| Zone | Trust | What confines it |
|------|-------|------------------|
| Web page and its bundle | untrusted | attacker code, run only inside an engine instance |
| Engine instance (the Memory64 WASM build, `host/engine`) | untrusted | one OS-sandboxed process per agent cluster (`host/sandbox`), the WASM sandbox inside it, and no import but the list `host/engine/src/imports.rs` states, checked at the link and at instantiation |
| Network process (`apiclient-net-process`, `host/net_process`) | untrusted input, sandboxed | handed one fully computed request by the zone and returning the reply's raw bytes; no engine instance reaches it |
| DNS socket process (`apiclient-net-process --type=dns-sockets`) | untrusted input, sandboxed | writes the zone's DNS queries and reads the replies over sockets the zone opened, each to one nameserver, and parses nothing; it is not the network process, so what that one reads cannot decide where a name resolves (`host/net_process/src/dns_sockets.rs`) |
| Trusted zone (`apiclient-host`, `host/src`, `host/zone`, `host/modules`) | trusted | memory-safe Rust; holds the egress decision, the registry, the cookie jar, the HTTP cache and every document record |

The sandbox backends (`host/sandbox`) follow Chromium's model per OS: on Linux namespaces, an empty root, no
capabilities, Landlock and a seccomp-bpf allowlist; on Windows a restricted token or an AppContainer, a job object,
low or untrusted integrity and mitigation policies; on macOS a Seatbelt profile. The Windows backend's table of
roles (`host/sandbox/src/windows/policy.rs`) states what it does not build yet.

## What an engine states is input

- The instance registry (`host/src/registry.rs`) keys every instance by the agent cluster the zone computed and
  holds the zone's own record of each document. An engine names an asking document by its world name, and the
  registry answers from that instance's records alone, so a dishonest engine is bounded by its own instance and
  never reaches what another instance's records grant.
- Every notice (`host/src/notice.rs`, `judge`) and every pending line (`host/zone/src/pending.rs`) is parsed as
  untrusted input and refused when outside its grammar; a refusal ends the session rather than defaulting a
  field. The notice tables are held to `core/frame/navigable_notice.h` by `tables_are_the_headers`.
- A cross-agent operation or post (`host/src/operations.rs`, `host/src/session.rs`) is routed as typed text to
  the instance holding its target and stamped with the sender's origin from the zone's record, never one the
  engine states.
- Every random value page script reads (`Math.random`, Web Crypto, a UUID, a blob URL) is an HMAC-SHA-256 of the
  draw's name under a key the zone states to the instance (`host/src/random_key.rs`,
  `core/crypto/random_source.h`). The zone draws a secret from the system for each page load and derives each
  agent cluster's key from it, so no reload repeats a value and no instance can compute another origin's. The solver
  is given the key of the page it re-executes, so it knows that page's random values; the key itself is written only
  to the profile's park store, in a directory its owner alone enters.

## Every send is judged by one rule

- The egress decision (`host/zone/src/egress_policy.rs`, `Zone::decide` and `decide_cross_document`) is one rule
  over one computed signal vector for every act that reaches another party. The unconfigured default admits
  only the page's own act on its unforced run, the attacker site the zone answers, and the load the person
  asked for; a request with a part that has no example never leaves; anything else leaves only where the person
  permitted every gating signal's value at its origin. The unit test
  `the_default_sends_the_page_own_unforced_act_only` holds the default and its refusals.
- A request speaks as a document only with the Origin and Referer the zone derives from its own record
  (`host/zone/src/request_referrer.rs`, Referrer Policy §8.3 and Fetch §3.2), with the cookies the followed
  Chromium's defaults would send (`host/modules/cookie_jar`) and the fetch metadata it computes
  (`host/modules/fetch_metadata`).
- A reply the page reads passes Fetch's CORS check (`host/zone/src/cors.rs`, `host/zone/src/cors_preflight.rs`),
  and the type a reply is ingested as is the zone's MIME sniff (`host/modules/mime_sniff`), never a renderer's.
- The send leaves from the network process, whose stack is a port of the followed Chrome's (`host/net_stack`),
  its wire measured against that Chrome's (`testing/wire_native.mjs`).

## Verdicts

- Only firing proves a PoC, and the PoC is derived from the run (the real sink parse context, byte provenance
  through the real filter, and the path's value domain), never from a payload table. Absence of a PoC is a
  parked search, never a "safe" verdict.
- An open redirect is not a finding class: a redirect executes nothing, so there is nothing for the one oracle
  to fire (`engine/host/browser/core/frame/location.c`).

## Known residuals

Each is a named residual at the site that would close it, stating what is not covered, what the next diff
builds and how its absence shows. `node engine/residuals.mjs host` lists them; among them are credential
lineage (every request reads `lineage=unknown`), Local Network Access's address-space gate, the destructive-path
deny list under the tool's own autonomy, and the Windows sandbox's unbuilt parts.

No reply is compared with its request's `integrity` yet (Subresource Integrity §3.3.4 "Do bytes match metadataList?"), so a file changed
at its server is used where a browser refuses it.

Novelty against the product, the Level 1 order across documents and the acceptance of a result document by
its census rows are such residuals, in `host/src/session.rs`.
