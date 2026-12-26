# The Rust renderer

The renderer (page engine, JavaScript engine and solver) is rewritten in Rust, in `renderer/`, on a design made for many
worlds from its first line. This file is the design and the marks its
first slice is judged by. A sentence marked *open* is a hypothesis the slice settles.

## Why not a translation

QuickJS and Lexbor are built for one timeline. Worlds were added on top: every write is captured by hand, every C record says
by hand what it owns, and a switch of worlds takes one world's writes out of memory and puts another's in. Rust written the
same way would keep all of that. What changes is the memory.

## 1. One heap, and a world is a root

- Everything a path can read or write is a record in one heap: JavaScript objects, environments and call frames, DOM nodes,
  styles, boxes, timers, queues, unknowns. There is no malloc'd side state, no static and no second tree with wrappers: a DOM
  node is itself the object script holds.
- A record is named by a typed handle, `Ref<T>`: a place of eight bytes, never an address. Places lie in blocks of 256 bytes, and
  a world is the root of a persistent table of blocks. A handle has 48 bits: none is used twice, and a loop that only makes
  garbage uses up 32 bits of places in under a minute.
- A block and a table node are units named by a 32-bit number, so a node of 16 entries takes 64 bytes. Every fork copies the
  nodes above what it writes: nodes of 64 entries were 30% of what react.dev's and helix's many small worlds held, of 16 they are
  12%. A read that finds no remembered address walks one or two levels more.
- A thread remembers the addresses of the blocks it used last, with the number of the run that found them. A switch and a fork
  only raise that number. A write that copies a block replaces its address.
- **Fork** copies the root. **Switch** is using another root. **Write** copies the block if another world shares it, and the
  table nodes above it. **Snapshot** is the root. **Park** writes the blocks the baseline does not hold, as they are,
  because they hold no address.
- So the cost of a world is what it wrote, a fork and a switch cost the same however much it wrote, and no code captures
  anything.
- Handles are given out per world, in the order the path makes records, and a world never uses one twice. A replay under the
  same build therefore gives every record the handle it had, whenever memory was reclaimed and whatever ran in between.
- The root also holds what every path writes at each step: its clock, its call stack, the ends of its queue and its journal.
- The call stack is a small table of its own, whose cells are named by their depth: a frame takes no handle, and its place follows
  from the calls the path made. The running thread works on the stack's top in a window of bounded size, which only the heap crate
  knows of, and writes it to the table at a fork, a switch and a park. So those cost the same however deep the stack is.
- Worlds share only blocks nobody writes, so several threads can run worlds of one instance, each on its own root. Every
  world keeps its own work clock, so what a path does cannot depend on the thread. The scheduler alone orders the picks.

Four things are not records of a world, and each has its one place:

- **What a content names**: reply bytes, compiled code, parsed markup, style sheets, names, shapes. One store for the
  instance, written once and found by content, so two worlds that load one script after their fork share it. A park holds the
  name. A number of the store depends on what other worlds stored first, so it decides no order and no result, and a park for
  another session writes what it names. A content names no handle: an object holds its prototype itself, its shape the keys only.
- **What is derived**: matched styles, boxes, layout, shaped text. An area of its own, never parked and never named by a
  record. It is charged by the question asked and not by the computing, so a path cannot tell whether an answer still stood.
- **What the solver learned from other worlds**: an example, a count for a place in the code. A world that reads one takes an
  input, and it stands in the journal.
- **The solver's own work on a path**, such as probing an example or printing a value. It runs in a fork that is thrown away,
  so it takes no handle and leaves no trace.

A node of the DOM is one object of script, of a class for its type, and its handle is its identity. Its first cells are its parent,
its neighbours and its document, then what its type has, and they stay where they are whatever properties a script gives it: a walk
over a tree asks no shape. It gets its prototype from its document's realm when it is made, and one that moves into a document of
another realm keeps it (measured in Chrome 159). What few elements have lies in a second record, one word for each feature, and only
the DOM's crate declares a word. Attributes are one record of names and values. A long text of a node or an attribute is a cut of the page's decoded text. From a text of script
it is one only if it is at least a quarter of it, so a node keeps no more than four times its own length alive. An element, a text
or a value made of an unknown says which of its units made it.

Each document remembers which nodes changed last, about thirty, and the number of the last change, in one block. What is derived
from the tree remembers the number it was derived at, and one that fell behind the row takes the whole document as changed. So the
first change behind a fork costs a world one block more, however deep the node lies.

A handle means nothing outside its world and its build. The panel, the messages (section 12) and any memo key on the world and the handle; a
journal entry, a recipe and a finding name things as `docs/spec/time-travel-resume.md` says, never by handle.

## 2. What the compiler refuses

- A record type is declared through one macro, which derives its tracing, its byte form and its size. Its fields may be
  numbers, handles, immutable text and other records. A `Box`, `Vec`, `Rc`, `Cell`, reference or raw pointer does not compile.
- The only way to a record is through the world: `world.get(r)` reads and `world.edit(r)` writes. Writing without capture,
  forgetting to trace a field, or keeping a pointer into a world past its next write are compile errors.
- `unsafe` is allowed in the heap crate and nowhere else in `renderer/`. There it stands in two places: the arena, which takes and
  gives back memory, and `mem.rs`, where bytes become records. Everything else, the table, packing, the trace and the stack, reads and
  writes rows of atomic words, which no mistake turns into undefined behaviour. Any bytes are a record once their kind and size were
  seen to fit their block. No change of the crate goes in without Miri, over many orders of threads (`.github/workflows/heap.yml`).
  Of the crates beside `renderer/` that it takes, `crypto/` alone has some, in its module `asm`: the CPU's instructions for hashes and
  ciphers, which are up to a hundred times as fast as the portable code that every machine tests too. What calls them asks the CPU first,
  inside the module, so that no caller writes `unsafe`. A step's work counts the input's length and not the path, which gives the same bytes.
- A handle of the wrong kind or to a freed record is a check, fatal in every build, never a read of other memory. One of a sister
  world may name a record of its kind here. In a dev build the sides of a fork hand out places far apart, so it names nothing; which
  of the two its build does stands in every park, and a build reads only parks of its own way.
- Growing lists, maps and text buffers are heap types of the heap crate, so they are shared and copied by block too. A list is a
  run of places, element i at the run's place + i, and takes memory only for the blocks written. A full list moves to a run twice as
  long, which is charged by its length, whoever shares the old run. An index far past the end is no run: the object holds it apart.
- A handle is good inside one step. A trace runs only between steps, called by the driver, which a step cannot reach; what is held
  longer is held by a frame or by the record the world's anchor names.

## 3. Running code

- Every algorithm that can run page code or walk page-sized input is a step machine whose state is a record on the world's own
  stack of frames. The host stack holds one step and nothing of a path. Rust's `async` is not used: its futures can be neither
  copied for a fork nor written to disk.
- One driver runs all of them, charges work and yields at the quantum. Built-ins, parsers, layout and the interpreter have no
  driver of their own.
- The journal is one list per path from the start (`docs/spec/time-travel-resume.md`); no log of a kind of input exists.
- A member of a web interface is its algorithm and nothing else. What it takes and gives, and how an attribute reflects, stands in
  tables written from the Web IDL files (`renderer/idl`), and one machine does Web IDL's part for all: the check of `this`, the
  conversions, which rest wherever the page's code runs, and the messages. A member without an algorithm is absent.
- A function runs in the realm that it was made in. One realm runs at a time, and between the frames of two functions of different ones
  lies a frame that goes back to the caller's.
- The frames of a page that show documents of its own origin are in its world. Each has a realm, a share of the event loop, a parser
  and a document. Whoever runs the page lets each document go on with its load, and then takes the task of all of them that is due
  first, by its time and by its place among all that were queued. The window of a frame is made when something first asks for it. When a
  frame navigates, the old and the new global object exchange what they are, so the one that others hold is the window that is shown.
- An unknown is a value like any other: a handle to a record of its source, its domain and its example. An operation that reads
  the kind of a value has to handle the unknown, because the match does not compile without it.

## 4. Reclaiming memory

Blocks are counted, so a dropped or parked world frees what only it held. Dead records inside a living world are traced: a world
traces what it alone holds and takes what it shares as alive.

- When the last other holder of a shared part goes, the part is the remaining world's own again and is traced with the rest.
  Without this a page's long run would keep every temporary that was alive at one of its forks.
- A handle made after the last fork whose other side still stands can only be named by blocks the world alone holds, by its stack
  and by its root. So a trace reads those and nothing shared, and takes every older record as alive.
- Marks lie outside the blocks, or a trace would copy them.
- Reclaiming is no input: it moves no handle and no charge.

- New records lie in young blocks of their own, which are swept before a fork freezes them: in recordings of helix, linear and
  react.dev most records that die do so before the next fork, and most of those within a few KiB of making.
- No handle comes back, so blocks thin out. One that is not full is stored packed, a bitmap of its live places and those
  records in a row, which moves no handle. A world packs what it wrote when it forks, or before it stands aside for long. A packed
  block is read where it is, one read much gets a whole copy that lasts until the next switch, and a write makes it whole again.
- Freed memory stays with the instance for what it makes next. After many worlds went at once, by a park or an end, the scheduler
  asks for a trim, which gives back every piece of 512 KiB that holds nothing. Units do not move, so a piece with one unit in use stays.
- Blocks are small, 256 bytes: most worlds write few records, and what a world copies grows with the block.

- A world that builds something large, such as a document, says how much of what it made is alive for certain, and is not traced for
  it. Without this a trace that finds nothing dead took a quarter of the time of a large page's parse.
- The store is reclaimed too, or a day of browsing in one process would keep every document's text, every script and every name.
  When what it holds has doubled since the last time, and while no step runs, every block of the arena is read once, whatever
  number of worlds share it, and the contents that a record names are marked, then those that marked contents name. What no record,
  no derived answer and no answer of the solver names goes, and its number is given out again, since a number decides nothing. A
  field that names a content has a type of its own, so no declaration can forget it. *Not built yet:* the names stand under a tag
  already, the shapes and the code numbers are plain numbers still.

*Open:* how much two long-lived worlds keep alive between them on a real site.

## 5. What stays

- The host: the zone and its policies, the network stack, the sandbox, the window and the panel. The C engine's ABI does not stay
  (section 12).
- WPT, test262, html5lib's cases, `testing/findings`, and what was measured in Chrome. They judge the renderer, and nothing of the C
  engine does: its code is no reference, for a web feature as little as for the heap, and its fixtures' expected rows are what older
  code was made to answer. Each part is written from the standard's text and from Chrome's answers, and a test's expected value is
  taken from one of the two, with its source.
- A red test is allowed while the renderer grows. The counts of WPT and test262 say how far it is; only a crate's own tests, which
  state what the crate claims, hold a commit back.
- The rules of `CLAUDE.md` and `docs/spec/`. Where one describes today's mechanism (the delta swap, the DOM capture), the diff
  that ships the new engine rewrites it.
- Rust's own library only. No crate is added.

## 6. The first slice

Two parts, both kept as the start of the real thing if they pass. The interpreter part is in it because property reads are where
an extra step through a table would hurt most.

- **A.** The heap; the HTML tokenizer and tree builder, resumable at any input unit; the DOM's nodes, attributes and text.
- **B.** The interpreter's core: values, shapes, property reads and writes, calls, closures, exceptions, and the unknown with
  its fork at a branch.

Both are measured against the C engine on the same machine in the same session, release builds, with the load stated.

| Question | Passes when |
|---|---|
| Correct trees | html5lib tree construction and WPT parsing, and every difference is settled with Chrome |
| Parsing the saved pages | no more processor time than Lexbor |
| Property reads, calls and closures in loops | no more than 1.3 times the C interpreter's processor time, unknowns off |
| The writes of real worlds, recorded from the C engine on helix, react.dev and linear, replayed on the heap | less memory a live world than the C engine's on each, and a switch whose cost does not grow with what a world wrote |
| A loop that forks once a turn, one arm ending, 100,000 turns | flat memory |
| The same recordings at their end | at most 1.3 bytes held for each byte alive; up to 1.4 where thousands of worlds hold almost nothing of their own, since what is over is then their nodes and roots, 0.6 KB a world |
| Parked at every step of a small page and resumed | the same bytes |
| A thousand different documents loaded one after the other in one world | no more held at the end than after the tenth |
| Two and four threads on independent worlds | the same results as one thread, and at least 1.6 and 2.8 times the work a second |
| Code | no capture written by hand; `unsafe` only in the heap; lines beside the C they replace |

If the interpreter mark fails, the table is changed (a flat table of the running world's blocks, brought up to date at a
switch) before the plan is. First reading, 2026-12-24: 0.10 to 0.45 times the C interpreter's processor time over twelve loops
(`renderer/js/bench`), without accessors, texts made at run time and unknowns. It is read again as each of those is built.
Unknowns, with a fork at a branch, changed no loop by more than 3%, up or down. Texts made at run time and the driver of machines
changed them by 2 to 10%; the loops over texts read 0.79 (appending), 0.44 (a unit at an index) and 0.44 (cuts compared), and
exceptions thrown and caught 0.44. The table read without the remembered addresses
took 1.2 to 2.6 times as long as with them, which would have met the mark too. A switch costs 0.5 to 1 µs, refilling them
included. Half of the recorded turns do more than 500 (helix), 1,100 (react.dev) and 6,300 (linear) reads. At 15 ns a read with
what stands around it, all switches together are 0.1% (linear), 0.6% (helix) and 1.4% (react.dev) of the turns. The shortest tenth
pays most: about a third of the turn on linear and helix, and on react.dev that tenth reads nothing at all.

The recordings, replayed on the heap (`renderer/heap/examples/replay.rs`, 2026-12-24; the C engine's bytes are reckoned from the
same events and the sizes of its structures):

| | worlds | a world, KB | C, a world, KB | held for each live byte |
|---|---|---|---|---|
| helix | 4,494 to 6,412 | 7.6 to 3.6 | 19.8 to 9.4 | 1.28 to 1.37 |
| linear | 296 to 1,194 | 88 to 33 | 222 to 82 | 1.19 to 1.23 |
| react.dev | 4,490 to 26,990 | 11.4 to 4.3 | 24.5 to 10.1 | 1.18 to 1.31 |

The parser (`renderer/html`, 2026-12-24). Of the 3,549 runs of html5lib's cases 18 give another tree than the files say, each named
with its reason in `html/tests/parser/trees.rs`: ten where Chrome 159 differs from the files as well, and eight where the select
element fills a selectedcontent element, which is no parser's work. Of the newer files in WPT's parsing folder that need no script
ten runs differ, for two of the same reasons. Each case of html5lib is also parsed with a rest after every state, a unit at a time,
out of a text of script, and through forks in the middle of tokens whose other side reads something else. Of 60,000 random documents
and fragments Chrome 159 builds the same trees. Where Chrome and the standard differ, the parser follows Chrome, and each place says
so.

Against Lexbor, processor time with the decoding of the bytes in it, the least of three runs, load 5 to 9. Both keep the memory of one
parse for the next, as an engine in a linear memory does. A first reading let Lexbor give its memory back to the system after each
parse, and so counted the system's time against it; on a page of 377 KB that is a third.

| page | Lexbor, ms | here, ms | | Lexbor holds, KB | here, KB |
|---|---|---|---|---|---|
| 377 KB, 17,287 nodes | 2.9 | 3.4 | 1.15 | 6,305 | 1,820 |
| 295 KB, 6,451 nodes | 1.5 | 1.8 | 1.15 | 3,457 | 827 |
| 128 KB, 2,590 nodes | 0.6 | 0.7 | 1.08 | 1,674 | 316 |
| 139 KB, 2,738 nodes | 0.6 | 0.8 | 1.26 | 1,786 | 341 |
| 129 KB, 3,177 nodes | 0.6 | 0.8 | 1.20 | 1,770 | 401 |

The mark is missed by 8 to 26%. A tenth of the time here decodes the bytes and finds the text in the store, which the C engine does
where a script reads a string, and a tenth takes and gives back blocks.

### The slice's table, read (2026-12-24)

| Question | Reading | |
|---|---|---|
| Correct trees | 18 of 3,549 runs of html5lib differ: 10 as Chrome 159 does, 8 for want of the select element, which the C engine has. 60,000 random documents as Chrome's | passed but for those 8 |
| Parsing the saved pages | 1.08 to 1.26 times Lexbor's processor time, 18 to 29% of its memory | missed natively |
| Property reads, calls and closures in loops | 0.11 to 0.50 of the C interpreter's in fifteen loops, 0.78 where a text is appended to | passed |
| The writes of real worlds | a world holds less than half of what the C engine's holds on each site; a switch takes 0.5 to 1 µs whatever the world wrote | passed |
| A loop that forks once a turn | flat | passed |
| The same recordings at their end | 1.19 to 1.37 bytes for each byte alive | passed |
| Parked at every step and resumed | in one session: every page case, parked at each rest, prints the same lines. Five saved pages park as 0.9 to 2.8 MB, in 0.3 to 1.6 ms, and stand again in 0.4 to 2.0 ms (`page/examples/park.rs`). For another session: not built | open |
| A thousand documents in one world | not built: the store is not reclaimed yet | open |
| Two and four threads | the same work done; 1.84 to 2.02 and 3.05 to 3.90 times as much a second, in five loops and two pages (`html/examples/threads.rs`) | passed |
| Code | no capture by hand; `unsafe` in 14 blocks of the heap; the DOM and the parser take 6,700 lines, Lexbor's 40,000, tables of data not counted on either side | passed |

The time of a thread is what it ran or waited for another of ours. What it waited for a processor is left out, since the machine runs
other programs.

**In WebAssembly**, under the host's wasmtime 51 with its settings. The engine ships with 64-bit memory; this renderer's numbers
for units and blocks are 32 bits wide, so it can do with 32-bit memory as long as one instance holds less than 4 GiB. Milliseconds,
the least of two runs; a page is 300 parses:

| | here, native | 32-bit memory | 64-bit memory | C engine, 64-bit memory |
|---|---|---|---|---|
| the page of 377 KB | 996 | 2147 | 2441 | 2536 |
| the page of 139 KB | 215 | 527 | 570 | 489 |
| calls | 964 | 1558 | 2378 | 14507 |
| fib | 853 | 1421 | 1924 | 8455 |
| prop_read | 483 | 850 | 1340 | 2700 |
| prop_write | 451 | 770 | 1221 | 5340 |
| object_make | 544 | 819 | 1192 | 16793 |
| graph | 357 | 614 | 1073 | 3985 |
| text_build | 398 | 679 | 764 | 1580 |
| exceptions | 146 | 258 | 371 | 2210 |
| floats | 524 | 840 | 1332 | 2495 |

So 32-bit memory costs 1.5 to 1.8 times the native time in the loops and 64-bit memory 1.9 to 3.0 times: with 32 bits the runtime checks no
bounds, because the address space around the memory is reserved. As the engine ships, the parser is level with Lexbor.

## 7. Order after the slice

1. The rest of JavaScript, by test262. 2. DOM, events, the event loop and Web IDL bindings, by WPT and Chrome. 3. The
solver: constraints, domains, scheduler, journal, findings. 4. Fetch, navigation, workers and storage. 5. CSS, layout and
paint.

Both steps are done. All pages are solved, and visited, by this renderer: its unforced path is the page's own run, whose requests go out
as the visit's. The window shows its pictures of the visit (sections 12 and 15), judged beside Chrome's of live and saved sites. The toolbar
and the panel are text in cells until the host's own drawing and a renderer for the zone's documents are there.

## 8. The C engine

It is deleted. The renderer is written from the standard's text and from what Chrome does, measured, and the C engine is no reference
for it: not its code in the history, not its comments, not what its test documents expected. The marks below that name it were
measured beside it while it stood.

## 9. What can be built beside the first slice

What holds no path state needs no heap: its result is written once and found by content (section 1). It is built at the same time,
each part a crate of its own: the JavaScript lexer, parser and compiler; the regular expression compiler and its matcher; the
automata of the string domain; number and text conversion; the CSS tokenizer and the parser of a sheet. A part that walks
page-sized input still yields at the quantum.

## 10. What stands in `testing/` and `tools/`

A script stays if a landing, a workflow or another script runs it, and `testing/README.md` names it with its command. Any other is
deleted. The web platform tests need a runner over the messages of section 12, which is not written yet.

## 11. One sandbox

The new renderer is a native program in the OS sandbox and in no other. WebAssembly was the second wall of an engine written in C,
where a page's bytes can turn a fault into a write anywhere. Here `unsafe` stays in the heap crate and in the module of `crypto/` that
section 2 names, and the second wall costs 1.5 to 2.5 times the processor time (section 6), the runtime that compiles it, and a mapping of machine code in each engine process.
WebAssembly is gone with the C engine that needed it.

What is lost with it: a fault in the heap crate reads and writes the whole process, and tries the system calls the sandbox still
allows. So the process holds nothing but its own agent cluster's data, and the sandbox is judged as if the engine were hostile. Each
row stands before the switch, on Linux, Windows and macOS:

| What holds | How it is shown |
|---|---|
| Every layer the OS offers refuses what it names | `testing/native/sandbox_probe.rs`: each row beside a control where the same act succeeds. A control that has nothing to refuse on a test machine is made to have it, never left out |
| A hostile engine gets nothing | a test program in the engine's place, with machine code of its own: files, the network, other processes and their memory, the person's windows, input and clipboard, devices, new programs, new executable memory |
| A hostile engine gets nothing from the zone | every message (section 12) checked by the zone before it is used, and fuzzed from the engine's side: wrong lengths, handles, orders and origins end that engine and nothing else |
| No machine code but the program's own | Linux: no mapping or protection with PROT_EXEC after the seal. Windows: dynamic code prohibited, and hardware shadow stacks, which wasmtime could not have. macOS: a signed program without the right to make code |
| A ceiling on memory | the heap refuses its next block at the ceiling the zone gave and the instance ends as a stated result; the OS holds a limit above it where it has one |
| No other site's data to read, by a fault or by timing | one process for one agent cluster, and no process kept for another after its end |
| No less than the followed Chrome's renderer | its sandbox policy at the followed version read beside ours for each OS, and each difference where ours allows more is closed or stated with its reason |

## 12. The edge to the host

`qjs_abi.h` is a hundred C functions for a WebAssembly instance that the host steps: it calls in, waits, and copies text out of linear
memory. None of its reasons outlives that instance, so nothing of it is kept, and no layer translates for it. The messages below start
from what a page, egress and the window need, divided as Chromium's Mojo interfaces divide it (`NavigationClient`, `LocalFrameHost`,
`URLLoaderFactory`, `WidgetInputHandler`, `StorageArea`, `RemoteFrame`).

- **Messages between two processes, both ways, and no calls.** The renderer runs its own loop and sends what it has. No handler of the
  host waits for an answer, so no renderer holds a frame, an input, another renderer or the person who quits.
- **One crate states the types**: `messages/`, at the top of the repository, without dependencies, which `host/`
  and `renderer/` take by path, so neither depends on the other. A field that one side lacks does not compile. A macro over plain structs
  and enums derives writing, reading and the largest size of each kind; no text formats, and no library. The program that joins the
  renderer, the messages and the OS sandbox is `renderer_process/`, beside both for the same reason; the zone's side of it is
  `host/renderer`, which starts one, keeps the record of its documents and judges what it says.
- **Each kind has its largest size at compile time**, from the limits of its fields: a text, a list or a map without a limit does not
  compile. None is over 64 KiB. What is larger is shared memory of a length the zone set, made by the zone and counted against the
  renderer that asked for it.
- **The host does not trust a message.** Reading one checks its length, each enum, each index and each text's form, and gives a typed
  value or ends that renderer. The number of a document, a request or a frame must stand in the table of that channel. No message
  states an origin: which document asks is taken from the host's record of the channel.
- **Neither side fills the other.** The host reads no more ahead of itself than one process may have waiting, and holds back what it
  sends to a process that does not read.
- **Time travel sees none of it.** A message in is an input of the paths it reaches, written to the journal; a message out names the
  world it left and how that world came to be (forced, driven, pinned), which is the renderer's claim: egress judges from it whether the
  message goes further than the record, and it permits nothing. An answer reaches every path that asked the same, so the renderer asks
  once for them.
- **An answer has its moment on each path**: so long after the path asked as the answer took, whichever path ran first, and a path that
  is made again has each when it had it. A request that did not leave has no answer: its path goes on with its timers and waits.

### The families

| Family | To the renderer | To the host | In the host |
|---|---|---|---|
| Documents | `Commit`: number, address, policies, history entry, environment, cookie text, storage areas, and the role, the person's or solving; `Body`; `Retire` | `Navigate`, `Open` (a child frame, a popup), `Loaded`, `Title`, `HistoryChanged` | `navigation_controller`, `registry` and `error_page` stay; what seats a document in `session.rs` is written anew |
| Requests | `Answered`, `AnswerHeader`, `AnswerBytes`, `Ended`: whole, failed or not sent, and how long it took | `Ask`: how its path came to be, method, address, mode, credentials, cache, redirect, destination, integrity; `AskHeader`, `AskBytes`; `Cancel` | `fetch.rs`, the egress policy, CORS, cookies and integrity stay; `requests.rs`, `pay.rs` and the zone's `pending.rs` go, and `host/renderer` gathers a request before anything judges it. Redirects stay in the zone |
| Cookies and storage | `Changed` | `SetCookie`, `Write` | the cookie jar stays; the storage areas are `web_storage.rs` |
| The machine's fonts | `Face`: which font, or none; `FontBytes`: its tables alone | `AskFace`: a family, a generic one, a face's own name or a character; `AskFont`, once of each font | `host/fonts` chooses, on a thread of `font_service.rs`. The renderer keeps the answers for all its paths in `renderer/faces` |
| Input and the window | `Input`, with its moment on the page's clock: the window's sizes so far; pointer, wheel, key, text, editing command, display, visibility | `Resting`: how many inputs it had by then; `Took` (which input, prevented or not), cursor, menu, dialog, an ask for the clipboard | `pointer.rs`, `context_menu`, `clipboard_access` and `confirmation` stay |
| Frames | `Shown`: which frame the window shows, and which part of the page is wanted | `Drawn`: a frame with its number, the moment of the page's clock, the page's size and its tiles | `page_view.rs` in the window's thread, which scrolls what it has |
| Findings and the API's records | the names already known | `Record`, `Found`, `Gap`, `Threw`, `Reached` | `host/src/solving` makes the panel's rows of the typed values; the record store and the panel stay |
| Parked paths | `Resume`, `Rest` | `Parked`: its value, what it waits for, its bytes | the store that keeps them and the division of work by what pages found are written anew |
| Other renderers | `Posted`, `Asked`, `Completed`, each with the zone's stamp and due point | `Post`, `AskPeer`, `Complete`, with world and clock | `registry` and `operations.rs` stay; the text forms of `notice.rs` go |
| Work, memory and life | `Solve` and `Commit`: for how much work, and how far a visit's clock may go; `Ceiling`, `End` | `Resting`: what waits, or when the visit goes on by itself; `Holds`, `Wants`, `Crashed` | how the zone divides memory stays |

Three have their place and are built with the feature: a WebSocket and a stream are a request whose bytes go both ways, in pieces each
side makes room for; a download is a request whose answer the zone keeps for the person and only names to the renderer.

- **Cookies and storage are read without waiting.** A document has its cookie text and its areas at `Commit` and by `Changed`. A write
  takes effect in the renderer at once and is sent; the zone's jar has the last word, and a write it refuses or changes comes back as
  `Changed`.
- **The renderer rasters.** A thread reads a finished display list and draws it into tiles of shared memory. `Drawn` names the tiles, of
  one layer so far; with layers come the transform, clip, opacity, scroll area and damage of each. The host composes them and nothing
  more, so no list crosses the edge, and pictures and glyphs stay where they are used. A hostile renderer draws what it likes in its own area, as it could by any other way.
  The host asks for tiles beyond the view, to scroll while the renderer is busy. The rasterizer is one crate in Rust, which the window's own
  drawing uses too. Were a graphics processor to raster, this is decided again.
- **Shared memory and its writer.** What the zone parses it reads only once the writer can change it no more: Linux seals the memory; on
  Windows and macOS the zone copies it once and checks the copy. Tiles need neither. The zone reads them as bytes, with bounds from its own
  record, and by volatile or atomic reads, never as a `&[u8]` over memory another process writes; a writer that changes one spoils its own
  area.
- **The person's page and the solver's work on it are two renderers.** `Commit` says which paths each runs. The one with the visit alone
  has nothing unknown on its path, draws, and is the only one whose words act for the person: what it asks for leaves as the person's, and
  its cookies, history and navigations count. The other runs all paths. On the visit's own it is given the replies that the visit had,
  matched in their order by what was asked, each as long behind as the visit's was, so it goes the same way and nothing is asked twice;
  what it asks for there and the visit did not is the tool's request. Either may end without the other, and memory is won back from the
  solvers.
- **A visit's clock goes with the person's.** Each message to it says how many milliseconds are gone since the page began, and it does
  what is due by then and rests until the next. So an input comes to the page as it is at that moment, and a request that has no answer
  yet holds no timer up. The solver's clock goes by itself: it passes what nothing is due in.
- **A document is solved for the work it was given.** A page may have paths without end, so a solving renderer rests when its work is
  done and says what waits: paths, searches that were given so many texts, or nothing. The host decides from that and from what was
  found which document goes on. The work is in the solver's unit, so the same page rests at the same place on every machine.
- **A renderer ends where its stream does.** `End` comes with the parks, which a renderer writes before it goes.

### Two loops

- The renderer has one thread for the channel. Its loop takes the person's input first, then a frame that is due, then the page's tasks.
  Solving runs in processes of its own.
- The host has one loop over all that arrives, with one handler for each kind, which changes the host's record and sends what follows.
  Of `session.rs` the loop, the registry, the person's view and history, quitting, grants, and the choice of what runs stay.
  Stepping an instance goes, with the queue of what is written before its next step, the lines pulled after one, and the calls answered in
  place.
- The host draws the last whole frame it has and scrolls it itself. A renderer has at most two frames that were not shown, and `Shown`
  lets it make the next.
- The host sends an input and goes on. Moves and wheels that the renderer has not taken are joined into one.
- How long the oldest input may stay untaken before the window says that the page does not respond is a policy of the window, named and
  set there, with Chrome's own time as its evidence. Closing works at any time.

### The order

1. The crate with `Commit`, `Body` and `Solve`, `Found`, `Gap`, `Threw`, `Resting` and `Crashed`, and the renderer as a program that
   seals itself and runs the solver on the documents it is sent. Its test (`testing/native/renderer_process.rs`) starts it in the
   sandbox, sends the pages of `testing/findings` and compares the findings with `rows.json`, on Linux, Windows and macOS; stand-ins
   in its place send wrong lengths, numbers, orders and kinds. A fuzz target (`host/renderer/fuzz`) reads any bytes.
2. Requests, so that a page's own scripts load and WPT runs on it.
3. The person's page: input, frames, storage and cookies, with the parts of the renderer they need.

## 13. Style

A sheet is a content, found by its text and by whether it was parsed in quirks mode, which the values' syntax asks. A record of
the world says which sheets a document uses, with their media, their base address and whether they are disabled. Everything else
of style is derived. An answer found by its content, whether a sheet, a list of rules, a style or a group of its values, is
compared whole on a hit. Its digest only says where to look.

- **Rules.** The sheets in use, with the conditions of theirs that hold for the document, make one index: each selector lies
  under what its subject must have, an id, a class, an attribute, a state few elements are in, a tag, or nothing. It says too
  what the subject's ancestors must have, which a filter for each element refuses at once.
- **Chains.** An element and its ancestors, each by its name, its id, its class list and those of its attributes that selectors
  ask of ancestors, are a chain. What a selector finds out by these alone holds for every element of the chain, so a chain has
  one row: the rules that match all of them, and the selectors that ask something else, a place among siblings or a state, which
  are asked of each.
- **A style** is found by its parent's style, the blocks of declarations that matched, in order, and what computing it asked
  outside of the two: the viewport, a font's metrics, a container's size, each with its answer. So elements that match alike
  share one.
- **What a change reaches.** A compound of a selector that asks for a fact (a class, an id, an attribute, a state, a place among
  siblings) says with its combinators where the subject can stand: at the node itself, below it, behind it, or, in `:has()`,
  above it. So each fact has its ways to the subjects, each with what the subject must have, and a changed node marks what
  stands on them. Nothing else is matched again. A document whose last changes are no longer known is matched whole.
- **Shadow trees.** Each row of sheets has an index of its own: the document's, the browser's alone, and one for every
  different row that shadow trees use, however many trees use it. An element asks the index of its tree and the browser's, and
  then what other trees say of it: its own shadow tree by `:host`, the trees whose slots show it by `::slotted()`, those around
  its tree by `::part()`. The last two are read from the entries of its slot and of its host, which are made before its own, since
  an element inherits from the one around it in the flat tree.
- **The charge.** A document's record says which change its styles were asked at last. It is a write that a read makes, and it
  stays: the charge is what the path changed since then, so it follows from the path alone, where the work done depends on which
  world ran before.

**Questions to layout.** Whether a container condition holds is a question for each element: the nearest ancestor that is such a
container is found by the tree, its size by layout. The style machine rests there with "the size of this container". That ends,
because a size container has size containment (css-conditional-5 §container-type): its size comes from its own style and from
what is around it, and layout asks for no style below it. An entry holds each condition's answer that it was matched with, under
the container's place. A new size that leaves every answer as it was matches nothing again, and a container unit makes the size
itself one of the style's own questions. A style query asks the container's style, which stands. A scroll-state query asks what
the last frame wrote, a record.

**Questions to fonts.** `ch`, `ex`, `cap`, `ic`, `lh`, `rlh` and `font-size-adjust` need the metrics of the first available
font. The machine rests with the list of families, the size and the axes. Which face that is follows from the world's own faces
and from the machine's fonts, an input every world shares, so the answer is the same in every world with those faces.

**Animations.** A running animation or transition is a record of the world: its element, its properties, its two values or its
keyframes, its start on the world's clock. The derived map holds only what the cascade says without them. An element with one
has a second style, that one with the effects at the clock laid over it, which stands until the clock moves, and what inherits
from it is found by that second style as by any parent's. What a child's own transitions are looked for by is what it has from
the style with the animations and without the transitions, so a colour that moves in a parent begins none in it. The style before a change is asked after the change, and may be asked
of any element, since the change itself may bring the transition along (css-transitions-1 §3). It is "the computed values of all
properties on the element as of the previous style change event". The world's map as of that event has them, and keeping it is
one count more. It is the one derived answer that the tree of now cannot make again, so it is never thrown away under a world
that runs. Of a world that stands aside, or is parked, the old styles of those elements stay whose style is another by now; the
rest equals what the tree gives, and is made again before the world runs on.

**The order of the cascade** (css-cascade-6 §3.1) has all its places from the start. A block of declarations is sorted by one
key: origin, the depth of its tree context, whether it is the element's own, layer, specificity, scope proximity, place in the
sheets. Important declarations are a second pass over the same row, which reads origin, context and layer in the other
direction. Animations stand between the two passes and transitions behind both, as the second style above.

| What | Where it lies |
|---|---|
| Pseudo-elements | A rule for one lies under its subject like another, with the pseudo-element's number. Matching an element notes which it met; the style of one is made when asked, under the element's entry. |
| Shadow trees | Each tree scope has an index of its own. An element is matched against its scope's; a host also against its shadow's `:host` rules, a slotted element against the `::slotted()` rules of each slot's scope, a part against the `::part()` rules of the scopes it is exposed to. The four are lists of the index beside the ids and classes. |
| `@layer` | The merged index numbers the layers in the order in which its sheets name them; a rule carries its number. |
| `@scope` | A rule carries its scope. Matching finds the scoping root, and with it the proximity in the key. |
| `@container` | A rule carries its condition, asked as above, once the selector matched. |
| `@property` | The merged index holds the registered names, those of `CSS.registerProperty()` in the document's record before them. A custom property of no registration keeps its tokens. |
| Quirks mode | In a sheet's name, for the values' syntax, and in the index's: there it compares classes and ids without their case. |

**An unknown** in a class, an id, an attribute or a style's text is matched by its example. A read of a style that another text
would change is a question of the path. The style side gives the solver a list with that read: one entry for each name a
selector asks the text for, with the answer the example has. An id and `[a=v]` ask whether the value equals a text; every other
test is a pattern over the value, with its units escaped and letters of either case spelt out, since a pattern's own folding is
Unicode's. The value is the attribute's own, so that its units say where they came from. `[a]` asks nothing, nor does a test
that no text passes, such as `[a^=""]`.

The list holds every name whose answer could change what was read, alone or together with others of it. A name too many costs a
fork. One left out lets the solver claim that no text changes the read, so what is unsure is listed. How the list is asked, all
at once or name by name, is the solver's.

A map's memory counts against the heap's ceiling, and maps go before anything else does when memory is short, those that were
not asked for longest first. The map as of the last style change event goes last: only with its world, when that is parked,
which writes down what no one could make again. A world's maps go with its last root.

| Question | Passes when |
|---|---|
| A sheet: its tokens, selectors, values and index | its time beside Chrome 159's for the same text, stated as a ratio |
| All elements of a saved page | the same, beside Chrome's style recalculation of that page |
| Correct styles | every longhand of every element of the saved pages is what Chrome 159's `getComputedStyle` gives, and each difference is settled |

## 14. What of the host was made for the C engine

About a third of the host's own code (`host/src`, `host/zone`, `host/engine`) exists because of the C engine's form. It goes with the
step that ends its reason, and is not carried over as it is:

| Today | Why it is so | Instead |
|---|---|---|
| `host/engine`: wasmtime, the module cache, the linear memory, the spill store, paint ahead | an instance of WebAssembly is stepped | a program in the sandbox; its own heap, ceiling and tiles |
| `session.rs`, one file of 9,000 lines: step an instance, then pull its lines, requests and notices | the engine answers calls | one handler for each kind of message, in the file of its family |
| `notice.rs`, `pay.rs`, `requests.rs`, `xhr_send.rs`, `environment.rs`, the zone's `pending.rs`, `operation.rs`: text forms read line by line | text was what a C ABI could carry | typed messages, checked where they are read |
| `serde_json` in the host | convenience | gone with the text forms, or our own where a log line or a proof needs one |

What was designed for the browser and not for that engine is kept: the sandbox, the network stack, the egress decision, the history,
the record store's rules, the confirmations and the window. Some of it left with the C engine, because nothing drew a page or took
an act on one, and it comes back from the history at `a76bbe4347`, not written anew, each with the message of section 12 that it works
on. A row leaves this list in the commit that brings it back.

| What the person had | Its file there | Comes back with |
|---|---|---|
| Scrolling an area inside of a page, and telling a page how far the person is ahead of its own frame | `scrolled.rs` | input, layers |
| The page for a load that failed as a document of its own (its words stand in the page's area) | `error_page.rs` | a renderer for the zone's own documents |
| Clicks, drags, the wheel, keys and text in the page or the panel, and the pointer's shape | `pointer.rs`, `page_cursor.rs` | input and `Took` |
| The menu of a right click | `context_menu.rs`, `menu_surface.rs` | input, menu |
| Copy, cut, paste and X11's selection in a page | `clipboard_access.rs` | input, the ask for the clipboard |
| Back and Forward inside a document without a load, the scroll place of an entry, windows that a page opens | `session.rs`, `navigation_controller.rs` | input and navigation |
| "Leave site?" and a page's last requests as it ends | `confirmation.rs`, `quit_watch.rs` | leaving a page |
| The tab strip and toolbar in real type | `chrome.rs`, `chrome_document.rs` | the host's own drawing (`docs/spec/host.md`) |
| The panel in real type | `panel_document.rs` | a renderer for the zone's own documents |
| What became of a proof opened in the person's own page | `poc_page.rs`, `record_detail.rs` | the solver's payload known on the visit |
| What a frame may use, as Permissions Policy hands it down from the page around it (not seen, but it guards the person) | `permissions_policy.rs`, `registry.rs` | the record the zone keeps of each frame's document |
| Solving that goes on in a later session | `park_store.rs` | parks |
| Events that others can cause, what an input reached without a proof, the acts that lead to a request | `record_row.rs`, `record_detail.rs` | the solver's records of each |

## 15. Boxes, layout and the picture

Four parts, each with one input and one output: boxes from the tree and its styles, fragments from boxes, a display list from
fragments, tiles from a display list. All of it is derived (section 1). What a path can ask of it, a size, a place, the element at
a point, is charged by the question.

- **A box is a content**: the values of its style, the names of its children, and what it shows itself, a text, a picture's name
  and size, a control's value. It names no element and not how its style was found: groups of values are compared by value, so a
  sheet that changes nothing makes no new box. A change makes the boxes from the changed one up to the root anew and no other,
  worlds that made the same change share them, and no dirty bit exists that code could forget to set.
- **It has two names**: one of what layout reads, the groups of its style that it asks, the text and its children's layout names,
  and one of what painting reads. A fragment is found by the first, a display list by the box and its fragment. So a colour on
  `body` or the background of a hover lays nothing out.
- **A long row of children is a tree of short rows.** A row is cut behind a child whose digest ends in so many zeros, with a
  longest row, so the same children give the same tree whatever history made them, and an insertion makes a few rows new. Cuts by
  position would make them all new. In block layout a row has a fragment of its own, found by the margins and floats that reach
  it.
- **A fragment stands under its box's layout name with the parts of the space that this layout read**, each with its answer, as a
  style does with what it asked: the sizes on offer and whether they are definite, percentages, writing mode, the baseline and
  floats that reach it (Chrome's `ConstraintSpace`). A block that read no height is found again at any height. It is written once,
  with its children's fragments and their offsets, so nothing is laid out in place, and a layout for the content size and one for
  good are two entries.
- **Containers.** A box is named by its children, their styles may ask a container's size, and that comes from layout. So boxes
  are made with the sizes of the last layout, none at first. Where layout comes to a container of another size it rests before
  going in, the styles and boxes below are made with the new one, and layout begins again from the root, where all that did not
  change is found. That is one new start for each depth of containers, and it ends, because a queried size does not come from what
  is in the container. A scroll bar is the one way it could: one that came in a layout stays until that layout is done.
- **Lengths** are whole numbers of 1/64 of a pixel, as in Chrome, since `getBoundingClientRect` shows them. Rounding is Chrome's,
  measured at each algorithm.
- **Layout is a step machine** like a parser: a box deeper in is a frame of the world's stack, and it rests where a style asks for
  the size of a container (section 13) or a picture's or a font's bytes are not there. No layout runs page code.
- **Text.** The items of an inline formatting context are one text with its styles and directions. A run is shaped once for its
  text, face, size, features and language, and found by those. Breaking lines cuts runs and shapes again only where the font says
  that a cut is unsafe.
- **Scrolling** is a record of the world and changes no box. Sticky and anchored boxes take their shift where the list is made.
- **An unknown** in what a box shows, or in its style, is laid out by its example. The box says that one is in it and a fragment
  that one went into it; which one, the elements below say, since a content names no record. A number read from such a fragment is
  an unknown with that example, so a page that compares a width has both arms. A size that no unknown went into is a number.
- **Where an element is**: a derived row from an element to its box's place in its short row, and from the first element of a row
  to that row's place in the one above, so an insertion leaves the rows behind it as they were. A text has a second such answer,
  from an offset in its node to the place in the collapsed text of its formatting context, for `Range` and the caret.
  Element-from-point goes down the fragments in the reverse of the painting order.

**The display list** is made in the order of CSS 2 Appendix E and css-position-4 §Painting Order: rectangles, rounded rectangles,
paths, runs of glyphs, pictures and shadows, each with a place in four trees, of transforms, clips, effects and scroll areas, as
Blink's paint property trees. Scrolling, a transform's or an opacity's animation changes a tree and no item. The list of a
fragment is found by the fragment, so an unchanged part is not painted again, and it names no record, so another thread reads it
while the page runs on.

**The rasterizer**, `raster/` at the top of the repository, without dependencies, takes such a list and
draws a tile. It reads no file format: pictures come as pixels and glyphs as outlines. So the window's own drawing may use it
inside the trusted zone.

- A pixel's coverage is the area of what the fill rule keeps in it, after a shape's points moved to the grid that Chrome's software
  raster moves them to, since a page reads coverage back from a canvas. A row is cut where edges begin, end and cross, and the
  trapezoids between them are summed: a sum of signed areas is wrong where contours overlap inside a pixel. Colours are blended in
  sRGB with eight bits, premultiplied. The grid, the rounding, the gradients' precision and the dither are measured in Chrome, and a
  picture of Chrome's says that it was drawn in software: with a graphics processor its edges differ.
- Its arithmetic gives the same bytes on every machine: only `+ - * /` and the square root of `f32` and `f64`, and its own sine
  and power in place of the C library's. Coverage is computed from the shape's own coordinates and not from where a tile begins,
  so a list drawn whole and in tiles, with any number of threads, is the same bytes. A picture test therefore holds one row for
  all systems.
- A glyph's coverage is kept by its face, size, glyph and quarter of a pixel, without the colour: what a text's brightness changes
  in it is a table applied when it is blended. A tile that was drawn is kept by its list's name.
- Canvas 2D draws with it too. A canvas a path can read back is the world's: its pixels lie in records by tile, and a draw is
  charged.

**Fonts** are read by one crate of ours, `fonts/` beside it, which runs in a sandbox only: names and coverage for the choice of a
face, metrics, outlines (`glyf`, `CFF`, `CFF2`) with their variations, colour glyphs, and shaping with `GSUB`, `GPOS` and `kern`.
It takes what reads a font's bytes from `host/fonts` and `host/images`. What reads the machine's settings and picks among its
fonts stays in the host. Its answers are an input every world shares. What Chrome does with hints and with positions between
pixels is measured on each system before any of it is built; outlines without hints come first.

**A picture early.** Each step below ends with pictures of the saved pages beside Chrome's, from the first on, however little is
on them:

1. The rasterizer with rectangles, paths, clips, gradients, pictures and glyph outlines, tested on lists written by hand against
   pictures Chrome made of the same shapes. It needs nothing else of the renderer.
2. Boxes, block layout and lines of text in one face; backgrounds, borders and text painted.
3. Floats, positioning, flex, then grid and tables, in the order in which the saved pages have elements in a wrong place because
   of each.
4. `Frame` over the messages, and with it the person's page.

| Question | Passes when |
|---|---|
| Correct places | the rectangle of every element of the saved pages is Chrome 159's, and each difference is settled |
| Correct pictures | pixels beside Chrome's, with the difference shown, and WPT's reference tests |
| A small change | its layout reads a number of boxes that follows from the change and its ancestors, not from the page |
| A page's first layout, and a tile | their time beside Chrome 159's, stated as a ratio |
