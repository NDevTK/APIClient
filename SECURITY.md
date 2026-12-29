# Security model

The analyzer runs untrusted web bundles to learn their API surface, so the page, its bundle and the renderer that
executes it are all assumed hostile. This file is the threat model of the native host (`host/`): what is
trusted, each boundary and the code that enforces it, and where the residuals are stated. CLAUDE.md's
Architecture and Security sections are the rules; where this file and they disagree, CLAUDE.md governs.

Every claim names a mechanism by file and symbol, never by line number. `git grep` the symbol: the answer is
either the mechanism or its absence, and an absence is a finding about this file.

## Trust zones

| Zone | Trust | What confines it |
|------|-------|------------------|
| Web page and its bundle | untrusted | attacker code, run only inside a renderer process |
| Renderer process (`apiclient-renderer-process`, `renderer_process`) | untrusted | runs and solves one page: our own memory-safe Rust, whose `unsafe` is in the heap and in the one module of `crypto/` that runs the CPU's own instructions for hashes and ciphers, in a process of its own under the OS sandbox (`host/sandbox`), handed no file and no connection; it speaks typed messages (`messages/`) that `host/renderer` checks, and of the requests it asks for the default sends only those of the path that the visit takes |
| Network process (`apiclient-net-process`, `host/net_process`) | untrusted input, sandboxed | handed one fully computed request by the zone and returning the reply's raw bytes; no renderer reaches it |
| DNS socket process (`apiclient-net-process --type=dns-sockets`) | untrusted input, sandboxed | writes the zone's DNS queries and reads the replies over sockets the zone opened, each to one nameserver, and parses nothing; it is not the network process, so what that one reads cannot decide where a name resolves (`host/net_process/src/dns_sockets.rs`) |
| Cookie process (`apiclient-host --type=cookies`, `host/cookies`) | untrusted input, sandboxed | alone has the cookies of the profile, without a file, a network or a window of its own; the zone asks it what one request carries, checks the answer, and holds the file as sealed bytes |
| Trusted zone (`apiclient-host`, `host/src`, `host/zone`, `host/modules`) | trusted | memory-safe Rust; sends every request, holds the HTTP cache and every document record |

The sandbox backends (`host/sandbox`) follow Chromium's model per OS: on Linux namespaces, an empty root, no
capabilities, Landlock and a seccomp-bpf allowlist; on Windows a restricted token or an AppContainer, a job object,
low or untrusted integrity and mitigation policies; on macOS a Seatbelt profile. The Windows backend's table of
roles (`host/sandbox/src/windows/policy.rs`) states what it does not build yet.

## What a renderer states is input

- The zone keeps its own record of each document that it gave a renderer (`host/src/visit.rs`, `host/src/solving/mod.rs`): its
  address and origin decide every request that the renderer asks for, and no message names another document.
- Every message is read as untrusted input (`host/renderer/src/conversation.rs`) and what it asks is checked against Fetch
  (`host/src/solving/requests.rs`); one that no renderer of ours says ends its process.
- Whether a request is the visit's own is told by the process that asks (`host/src/solving/mod.rs`): the renderer that was given the
  visit runs that path alone, and the one that solves the page is never the person, whatever it says. A visit's renderer
  that lies has the visit's permissions, which are those of the one document in its process: it sends what a script of that
  page could, with that document's origin, cookies and referrer, and reads what Fetch lets that document read. A solver's that
  lies is given replies that the visit of the same page had, and acts for nobody.
- What a page finds as it opens is the zone's to say: the cookies that a script of its address may see, never an `HttpOnly` one, and
  the storage of its origin (`host/src/web_storage.rs`). What it says that it wrote is kept under the origin of the zone's record,
  within Chrome's quota, and a page that says that it stands at an address of another origin is ended.

## The person's logins on the disk

- What the sites keep is on the disk sealed alone, by AES-256-GCM: their cookies (`host/cookies/src/sealed.rs`), and their local storage and caches
  (`host/seal`), whose names and storage keys are in the seal too. So are the pages that the person visited, the tabs of the last session, and what they set
  for sites: isolated ones, markers, permissions, what the solver may send, how its list is split, and zoom. The font list, the width of the panel and the search
  engine say nothing of a site and are open. Each store has a key of its own, drawn from one that the person's own system keeps:
  Windows by their login, macOS in the Keychain, Linux in the service of `org.freedesktop.secrets` (`host/sandbox/src/os_crypt.rs`). Where a Linux
  system has no such service that key is a file of the profile that the person alone can read, and who copies the whole profile then has both. The
  browser goes on without what it cannot open, says so, writes nothing beside it and leaves it as it is, until the person removes all. An
  open file of a version before is taken in the start that makes the key and in no other: later it is one that somebody else put there.
  Where the key is a file of the profile, as on Windows, who deletes it with every sealed file has made what a version before left, and is believed. Where
  the system has one key for all profiles of the person, as on macOS and by a keyring of Linux, the open files of a second profile are refused. A start that cannot
  open the isolated sites says first that they are not isolated, and loads no page before the person went on from there; without a window it ends.
- A sealed record opens in its own file and at its own place alone. A whole file that is put back as it was earlier is not noticed.
- A program that runs as the person can ask the system for that key as the browser does, and a script in a page of the site reads what the site keeps.
  This is no wall against either. What the solver learned of requests is in memory alone.
- A request whose cookies are not to be had does not leave (`host/cookies/src/cookie_store.rs`), and a site whose cookies end that process again and again
  has none until the next start.

## What is sent

- No policy weighs a request. A page's own visit sends what the page likes, as in every browser, so weighing what the solver sends would hold
  nothing off. What decides is what a process is for, which the host knows by its own record of each renderer and never by what that says of itself.
- The visit sends what its page asks for, and the person's Send the one request that the window has shown.
- The solver fetches what its paths ask for with a method that is safe (RFC 9110 §9.2.1; `Fetch::is_asked` in `host/src/fetch.rs`), as the page's
  own request would go: the credentials mode by Fetch, the cookies by their rules, the preflight where one is due. Any other request is a record,
  which only the person can send. That a GET changes nothing is a convention between sites and browsers and no wall: a link that signs out signs
  the person out when the solver finds it, the cookies that a reply sets are kept, and a script address that does something does it.
- A renderer of the solver that lies, as a page that has its solver do so, can ask any server for anything with a GET, with the person's cookies
  where their rules have them go along. The visit of the same page can do as much. What it reads of the reply is what Fetch lets the page read.
- The solver's requests go behind the visit's, two at a time to an origin and ten in a second at the most, and to none that answered 429 or
  `Retry-After` before that time is over (`host/src/fetch/pace.rs`). One page has a budget of them, and the panel says when it is spent.
- The walls that the person put up, an isolated site and the password, stand before every request at each redirect, whoever asks.
- A request speaks as a document only with the Origin and Referer the zone derives from its own record
  (`host/zone/src/request_referrer.rs`, Referrer Policy §8.3 and Fetch §3.2), with the cookies the followed
  Chromium's defaults would send (`host/modules/cookie_jar`) and the fetch metadata it computes
  (`host/modules/fetch_metadata`).
- What a page can ask for is a rule that the zone keeps itself (`host/src/solving/shapes.rs`, over `request_headers`, which the renderer
  makes its requests by): a method, a header or a mode that no page comes to ends the renderer that says it, and the preflight follows
  from the method, the headers and the mode. What is made of each part of a request stands at it in `messages/src/kinds.rs`, and
  `testing/native/lying_renderer.rs` tells such lies.
- A reply whose bytes are not the ones its request's integrity metadata names is a network error
  (`host/zone/src/subresource_integrity.rs`), an opaque reply too.
- An answer to a request without CORS that is of another origin and holds HTML, XML, JSON or a kind of document is given to no renderer, whatever
  it was asked for as (`host/zone/src/orb.rs`, Chrome's opaque-response blocking; `testing/orb_native.mjs` compares it with Chrome).
- A reply the page reads passes Fetch's CORS check (`host/zone/src/cors.rs`, `host/zone/src/cors_preflight.rs`),
  and the type a reply is ingested as is the zone's MIME sniff (`mime_sniff`), never a renderer's.
- The send leaves from the network process, whose stack is a port of the followed Chrome's (`host/net_stack`),
  its wire measured against that Chrome's (`testing/wire_native.mjs`).

## A site that the person isolated

- What another site begins does not reach it (`host/src/isolation.rs`): asked for each address of each request, also behind a redirect
  (`ZoneFetch::walls` in `host/src/fetch.rs`), of a tab's window and those beside it as a document comes to stand there (`Session::stands`), and of each
  message and each act of one window on another (`Solving::is_walled`). Who begins it is the zone's record of the document that asks and the address that
  redirected; an origin that is no one's, a document of another scheme and another program are other sites.
- It is no store of its own: what comes there by the person or by the site itself has the cookies that it would have.
- The one way through is that a window keeps the isolated site which led it away, until it is back or the person goes elsewhere. A renderer has one word in
  that, whether the person followed a link: of its own site's documents, so one that lies opens the way to its own site alone.

## A site behind the person's password

- What it keeps is sealed twice: by the system's key as all is, and by one that the password alone makes (`host/seal`, `Lock`; `host/cookies/src/sealed.rs`). The
  password's key is scrypt's (RFC 7914, N = 2^18, r = 8, p = 1, in 256 MB, about half a second for each try: 0.44 to 0.5 s on GitHub's Windows machines and 0.63 to 0.81 s on its Linux ones; what it cost stands beside its check value, so that a later version may raise it) in a
  process of its own, which answers with one key for each store of the one site that was asked for (`host/cookies/src/password.rs`). A wrong password takes
  the time of a right one and says no more than that it is wrong; no count of tries locks the person out.
- Until the person opened it no request goes there, whoever begins it (`ZoneFetch::hop_facts`). It is isolated too. The box that asks for the password
  comes only as the person goes there, and stands over the edge of the toolbar, where no page draws.
- It is open until its last tab closes, the person locks it, their screen locks, the machine goes to sleep (these two on Windows alone yet) or the
  browser ends. Its workers do not hold it open. Then its
  renderers, solvers and workers end, and the zone lets go of their records, the replies, the storage, what servers were given as a name and a password,
  the downloads that are over and each connection that rests, with all TLS sessions (`host/src/session/locking.rs`). A download that still comes goes on,
  and what came is the person's file. For what its pages sent as they went (`sendBeacon`, `keepalive`) the site waits up to 30 seconds with that where its
  last tab closed: its keys are there until then, but whoever goes there is asked for the password, and with that it locks at once. The history and the last session never have a page of it, but for the address of its first page where a tab stood on
  one.
- What it leaves in the open, for whoever has the system's key: that the site is behind the password and isolated, whose each sealed block is, how large it
  is and when it was used, what the person decided about the site, and while a tab has it the address of its first page. What the disk itself has yet of
  files that were written over is not wiped.
- It does not stand against a program that reads this browser's memory while the site is open, nor against one that the person writes the password into.

## Verdicts

- Only firing proves a PoC, and the PoC is derived from the run (the real sink parse context, byte provenance
  through the real filter, and the path's value domain), never from a payload table. Absence of a PoC
  is never a "safe" verdict.
- An open redirect is not a finding class: a redirect executes nothing, so there is nothing for the one oracle
  to fire.

## Known residuals

Each is a named residual at the site that would close it, stating what is not covered, what the next diff
builds and how its absence shows. `node tools/residuals.mjs host` lists them; among them are
Local Network Access's address-space gate and the Windows sandbox's unbuilt parts.
