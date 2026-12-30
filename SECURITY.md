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
| Film process (`apiclient-host --type=films`, `host/films`) | untrusted input, sandboxed | decodes the videos and the sounds of one page's visit, whose bytes no other process reads: memory-safe Rust with no `unsafe` in it or its decoders (`video/`, `sound/`), without a file, a network or a window; what it says is checked as a renderer's word is: see "What a film process may do" |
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

## What a film process may do

- It is started for the visit of one page, once that asks for a video or a sound, and by no solver (`Solving::run_films` in `host/src/solving/films.rs`). It has the rights of
  a renderer (`Role::Films` in `host/sandbox`): no file, no network, no window; and at most 2 GiB of memory.
- It is given the bytes of that page's own videos: of a file, the reply that the zone kept as it came for a request of that page for a video, as
  memory that it can only read; of what a script made with Media Source Extensions, what the page's renderer said (`ToFilms` in `messages/src/films.rs`).
  It is given the clock of each film, and what of its picture the window shows. It hears no address, no cookie and nothing of another page. The renderer
  names a request of its own page or none, so it has no way to the file of another.
- It draws into one memory that it shares with the zone and writes its sound there, and says three things: that a frame stands there, that the pixels do which a canvas asked for, and that a film is broken at a picture. The zone
  (`Said::hear` in `host/films/src/lib.rs`) ends one that says anything else: bytes that are no message, a film that it was not given, a frame out of
  its turn or more than two before the window took the first, a place outside its memory, pixels that nobody asked for, a film broken twice, and a frame with
  any of what only a document's has: where the person writes, what scrolls, what is embedded. `testing/native/film_process.rs` tells such lies.
- What stays for one that lies, as after a video that took it over: other pixels, at other times, within the place that the page gave the video, over which
  the window lays what the page has above it, and a click there is the page's; and that a video is broken where it is not. It has the bytes of the other
  videos of the same page too, some of them of other origins. It can show them there, which no script reads, and can say them to the page only by the five numbers that go
  with each broken video, and by the pixels of a canvas.
- A canvas has the pixels of a video in memory that the zone makes for the two of them, the process of the page's films and the renderer of the page's visit
  (`SHEET` in `messages/src/films.rs`). The process writes there. The renderer has it by a handle for reading alone, copies each picture once, and takes any bytes there as
  colours, so a process that lies or writes late shows it other pixels and no more. The zone reads none of it: it passes on the places of a picture's tiles, each of
  which it holds against how many there are. No other page has any of that memory. So the renderer has the pixels of a video of another origin too, as it has the bytes
  of any image that it shows: that no script reads those is its own rule (`player::is_foreign`), as in Chrome.
- Its sound is samples by the time of the page, which a thread of the zone reads at each moment that the system's device comes to, adds up with that of other pages and
  gives to that (`host/loudspeaker`): any bits are a sample, one that is no number is silence, and none is louder than the loudest that there is. How much there is it
  says by two numbers, which name a place in that memory or none. So one that lies lets other sound be heard than the page's. That a page nobody touched is not loud is
  its renderer's rule, as in Chrome. A tab that the person has be silent is so by the zone's own act (`Solving::has_silent`): it reads nothing of a page all of whose
  films are in such tabs, and tells the process of one that is in others too that the films of this tab are at the loudness of nothing.
- One that ends takes its pictures and its sound with it, and the page hears that its videos are broken; another is started once the page loads a video after that. Its work
  is on its own threads, fourteen at most, of which eight work and the others wait nearly always.
- All of a page's films, those in its frames of other origins too, have the one budget of memory that its visits have (`Solving::has_room`), and at most 1 GiB
  of it (`MOST`): the files that the zone keeps for them, what a renderer says of a film, where each thing that it names weighs something, and what the frames of each
  film process may have, which its decoders hold to (`video/src/budget.rs`). What goes beyond that has no pictures, and its page hears that it is broken. A renderer that names films and pieces for ever comes to
  that end: nothing is kept of a film that ended.

## The person's logins on the disk

- What the sites keep is on the disk sealed alone, by AES-256-GCM: their cookies (`host/cookies/src/sealed.rs`), and their local storage and caches
  (`host/seal`), whose names and storage keys are in the seal too. So are the pages that the person visited, the tabs of the last session, and what they set
  for sites: isolated ones, those that are not solved, markers, permissions, how the solver's list is split, and zoom. The font list, the width of the panel, the
  switch of the solver and the search engine say nothing of a site and are open. Each store has a key of its own, drawn from one that the person's own system keeps:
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

- The visit sends what its page asks for, as in every browser, and the person's Send the one request that the window has shown.
- The solver sends requests of its own to the servers that a page's code names: scripts and data by GET, as you, with your cookies where the
  browser's rules have them go along, and also from code that your visit never runs. A POST and its like it lists and does not send
  (`Fetch::is_asked` in `host/src/fetch.rs`).
- The person turns the solver off for all sites or for one, and only they do, in the window (`host/src/solver_switch.rs`). Then no process runs a page but
  that of its visit, and nothing leaves but what the visit and the person's Send ask for; what was found stays, and what a server did before is done.
- That is no protection. A server may do something at a GET, such as signing you out, and does it then, and the cookies that it answers with are kept.
  A page chooses what its code asks for. A path of one document can send a message to another, whose solver then asks for something by it.
- The renderers are not believed about who asks: which of them runs the visit is the host's own record. One that lies can ask for what the page's
  code could, and reads of the answers what Fetch lets the page read.
- An isolated site and one behind the password are reached by none of these requests from elsewhere, at each redirect (`ZoneFetch::hop_facts`).
- A page of the web reaches a server of this machine or of its network only where the person allowed that site, by the address that the connection
  was really made to (`host/src/fetch/reach.rs`, `host/net_process/src/connected.rs`). The solver does not reach one from such a page at all.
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
the Windows sandbox's unbuilt parts.
