# The renderer

The renderer (page engine, JavaScript engine and solver) is `renderer/`, in Rust, on a design made for many worlds from its first line. This
file is that design, the marks it is judged by, and what it says to the host. A sentence marked *open* is a hypothesis that no
measurement has settled.

An engine built for one timeline can only have worlds on top: every write captured by hand, every record saying by hand what it owns,
and a switch that takes one world's writes out of memory and puts another's in. Here the memory itself is made of worlds, so no code
does any of it.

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
  table nodes above it. **Snapshot** is the root. **Park** writes the blocks of the world as they are,
  because they hold no address.
- So the cost of a world is what it wrote, a fork and a switch cost the same however much it wrote, and no code captures
  anything.
- Handles are given out per world, in the order the path makes records, and a world never uses one twice. A replay under the
  same build therefore gives every record the handle it had, whenever memory was reclaimed and whatever ran in between.
- The root also holds what every path writes at each step: its clock, its call stack, the ends of its queue and its journal.
- The call stack is a small table of its own, whose cells are named by their depth: a frame takes no handle, and its place follows
  from the calls the path made. The running thread works on the stack's top in a window of bounded size, which only the heap crate
  knows of, and writes it to the table at a fork, a switch and a park. So those cost the same however deep the stack is.
- Worlds share only blocks nobody writes, so several threads can run worlds of one process, each on its own root. Every
  world keeps its own work clock, so what a path does cannot depend on the thread. The scheduler alone orders the picks.

Four things are not records of a world, and each has its one place:

- **What a content names**: reply bytes, compiled code, parsed markup, style sheets, names, shapes. One store for the
  process, written once and found by content, so two worlds that load one script after their fork share it. A park holds the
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

Each document remembers the last change of each node that changed, by its number, in a log that grows with how many nodes changed and
does not keep them. What is derived from the tree remembers the number it was derived at and asks for those behind it. So the
first change behind a fork costs a world two blocks more, however deep the node lies, and a change of any size leaves what it does
not reach to be shared.

A handle means nothing outside its world and its build. The panel, the messages (section 12) and any memo key on the world and the handle; a
journal entry, a recipe and a finding name things as `docs/spec/time-travel-resume.md` says, never by handle.

## 2. What the compiler refuses

- A record type is declared through one macro, which derives its tracing, its byte form and its size. Its fields may be
  numbers, handles, immutable text and other records. A `Box`, `Vec`, `Rc`, `Cell`, reference or raw pointer does not compile.
- The only way to a record is through the world: `world.get(r)` reads and `world.edit(r)` writes. Writing without capture,
  forgetting to trace a field, or keeping a pointer into a world past its next write are compile errors.
- `unsafe` is allowed in the heap crate and nowhere else in `renderer/`. There it stands in two places: the arena, which takes and
  gives back memory, and `mem.rs`, where bytes become records. Everything else, the table, the trace and the stack, reads and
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
- A park waits for the end of a layout that has begun. Boxes are derived, so a park has none, and one between two pieces of a layout would
  have the path begin it anew each time and never come to its end. Each piece ends a turn all the same, so other paths and the person's acts
  come between, and a layout ends. The boxes beside the park would need a second form, written and read, of all that layout has. Who parks
  asks `Pages::may_park`, and `Pages::beside` asserts it.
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
- **A worker is an agent of its page's world** (`renderer/web/src/worker.rs`, `renderer/page/src/workers.rs`), so a fork forks it, and what
  a path has its workers do is that path's. Each agent has a stack, a clock, an event loop and its jobs; the code of one is never on
  the stack of another.
  - Agents have turns by the work that they did, the least first, for one task or a slice of work. It follows from what lies in the world,
    never from the quantum.
  - Each agent's clock passes where that agent has nothing due, whatever the others do. A message, an answer or an error comes at the sender's
    moment, and its receiver has it at the later of that and its own: the rule that CLAUDE.md has between renderers.
  - Of all agents that wait, that with the first moment goes on first, so none passes a message that is still to come. Beside one that computes a
    clock passes no further than its work is worth in time, and on the person's visit no further than real time went. That bounds how far
    two clocks part, and a worker that never ends stops no timer, no answer and no act of its page.
  - A message is copied in the receiver's realm by the structured clone, which keeps where each text and number is from. So it is one more
    step of what an attacker reaches. A worker's program, what it imports and what it evaluates run with the page's origin.
  - To the zone a worker with an address of a server is a document of its own, and one of a `blob:` or `data:` address is said with each of its
    requests, which gives it less than its page has.
  - What outlives the page or is shared with others (a SharedWorker, a service worker, its registration and its caches) is changed by the
    visit's unforced run alone. What another path registers, stores or sends there stays in its world, and the zone asserts it of each
    message that lasts, from the first that is built.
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
- No handle comes back, so blocks thin out. They stay whole all the same: to store one that is not full as a bitmap and its live records
  saves a twentieth of the memory of a solver's run, and costs a tenth of its work, since most blocks that a path reads or writes are such.
- Freed memory stays with the process for what it makes next. After many worlds went at once, by a park or an end, the scheduler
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

## 5. What judges it

- WPT, test262, html5lib's cases, `testing/findings`, and what was measured in Chrome. Each part is written from the standard's text and
  from Chrome's answers, and a test's expected value is taken from one of the two, with its source.
- A red case of a corpus holds nobody back: its counts say how far the renderer is. A crate's own tests state what the crate claims,
  and hold a commit back.
- The rules of `CLAUDE.md` and `docs/spec/`. Rust's own library only; no crate from outside is added.

## 6. The marks

| Question | Has to hold | Reading, 2026-12-24 |
|---|---|---|
| Correct trees | html5lib's tree construction and WPT's parsing cases, and every difference is settled with Chrome | 18 of html5lib's 3,549 runs give another tree, each named with its reason in `html/tests/parser/trees.rs`: ten as Chrome 159 does, eight for want of the select element. Of 60,000 random documents and fragments Chrome builds the same trees |
| A switch of worlds and a fork | a cost that does not grow with what a world wrote | 0.5 to 1 µs, the refilling of remembered addresses included, over the recorded writes of helix, react.dev and linear (`heap/examples/replay.rs`) |
| Memory held for each byte alive, at the end of those recordings | at most 1.3; up to 1.4 where thousands of worlds hold almost nothing of their own, since what is over is then their nodes and roots, 0.6 KB a world | 1.18 to 1.37 |
| A loop that forks once a turn, one arm ending, 100,000 turns | flat memory | flat |
| Parked at every step of a page and resumed | the same lines and charges | holds for every page case in one session; five saved pages park as 0.9 to 2.8 MB, in 0.3 to 1.6 ms, and stand again in 0.4 to 2.0 ms (`page/examples/park.rs`). For another session: not built |
| A thousand different documents loaded one after the other in one world | no more held at the end than after the tenth | not read |
| Two and four threads on independent worlds | the same results as one thread, and at least 1.6 and 2.8 times the work a second | 1.84 to 2.02 and 3.05 to 3.90 times (`html/examples/threads.rs`) |
| Code | no capture written by hand; `unsafe` where section 2 says | holds |

How fast scripts and pages run is measured beside Chrome's, by the processor time of the same text, and between two revisions of ours
over `js/bench`. Unknowns cost a loop without any at most 3%.

## 7. What holds no path state

It needs no heap: its result is written once and found by content (section 1), and each is a crate or a module of its own: the lexer,
parser and compiler of scripts, the regular expression compiler, the automata of the string domain, the conversion of numbers and
texts, the CSS tokenizer and the parser of a sheet. One that walks page-sized input still yields at the quantum.

## 8. WebAssembly

- A module is a content of the store, found by its bytes. Its validator and its compiler are one machine (`wasm/`), which rests between two
  instructions, and every path that asks for the module is charged what the making took, whoever made it.
- A function is compiled to instructions over registers, sixteen bytes each, and not run from the stack form: an operand has a register by its
  height, and one that is a local or a constant is read from there. There is no machine code: it would need `unsafe` and memory that is
  written and run in the sandbox, and its frames would be neither copied for a fork nor parked.
- What a path has of an instance are records (`js/src/wasm/mod.rs`): a global is one, a table a list of values, and a memory a list of words
  whose blocks are shared until someone writes, so a fork of a page with 100 MB of memory costs what any other does. A buffer over a memory is
  over the same words. The heap remembers the addresses of blocks that are read as bytes in a row of their own, or a hot loop over an array
  would take the places of all other records.
- A call from script runs an activation, a record with the registers of its frames. While a step runs they lie in a window of the thread's own
  memory, which is filled with the frame that runs and written back where the step ends: a rest costs what the step touched, however deep
  the calls are. A call of script or of another instance is a call of the one stack of section 3, so a fork inside an imported function is a fork.
- Two instructions are one unit of work. A branch, a call and a return look at what is left; an instruction over many bytes or elements goes on
  in pieces, and says in the activation how far it is.
- The agents of a page have turns inside one world, so memory that they share is the same words, and an atomic instruction is an ordinary one.
  One that waits is a record at the bytes that it waits for (`js/src/builtins/atomics.rs`), and its agent has no turn until another wakes it
  or its own clock has passed the time.
- Where the standard leaves the bits of a NaN open they are those that V8 gives on x86-64, on every machine.
- An unknown that reaches a number is its example, and the path says that it assumed so (`Assumed`).
  Residual. Not covered: questions about unknowns inside a module. The next diff builds: a second form of the loop in which a register, a
  global and a word of memory may be unknown, entered when the first one comes in. Absence shows as: an address that a module puts
  together without its sources.

(The numbers 9 and 10 are free, so that what cites a later section stands.)

## 11. One sandbox

The renderer is a native program in the OS sandbox, and there is no second wall. A runtime of WebAssembly around it would cost 1.5 to 2.5
times the processor time, the runtime that compiles it, and a mapping of machine code in each process; it answers a fault that turns a page's
bytes into a write anywhere, which here can only stand in the `unsafe` that section 2 names.

A fault there reads and writes the whole process, and tries the system calls the sandbox still allows. So the process holds nothing but
its own agent cluster's data, and the sandbox is judged as if the renderer were hostile, on Linux, Windows and macOS:

| What holds | How it is shown |
|---|---|
| Every layer the OS offers refuses what it names | `testing/native/sandbox_probe.rs`: each row beside a control where the same act succeeds. A control that has nothing to refuse on a test machine is made to have it, never left out |
| A hostile renderer gets nothing | a test program in the renderer's place, with machine code of its own: files, the network, other processes and their memory, the person's windows, input and clipboard, devices, new programs, new executable memory |
| A hostile renderer gets nothing from the zone | every message (section 12) checked by the zone before it is used, and fuzzed from the renderer's side: wrong lengths, handles, orders and origins end that renderer and nothing else |
| No machine code but the program's own | Linux: no mapping or protection with PROT_EXEC after the seal. Windows: dynamic code prohibited, and hardware shadow stacks. macOS: a signed program without the right to make code |
| A ceiling on memory | the heap refuses its next block at the ceiling the zone gave and the renderer ends as a stated result; the OS holds a limit above it where it has one |
| No other site's data to read, by a fault or by timing | one process for one agent cluster, and no process kept for another after its end |
| No less than the followed Chrome's renderer | its sandbox policy at the followed version read beside ours for each OS, and each difference where ours allows more is closed or stated with its reason |

## 12. The edge to the host

The messages start from what a page, its requests and the window need, divided as Chromium's Mojo interfaces divide it (`NavigationClient`,
`LocalFrameHost`, `URLLoaderFactory`, `WidgetInputHandler`, `StorageArea`, `RemoteFrame`).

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
  world it left and how that world came to be (forced, driven, pinned), which is the renderer's claim and permits nothing. An answer reaches every path that asked the same, so the renderer asks
  once for them.
- **An answer has its moment on each path**: so long after the path asked as the answer took, whichever path ran first, and a path that
  is made again has each when it had it. A request that did not leave has no answer: its path goes on with its timers and waits.

### The families

`messages/src/kinds.rs` holds those that are built. The others have their place here and their shape from the diff that builds them.

| Family | To the renderer | To the host |
|---|---|---|
| Documents | `Commit`: number, address, policies, history entry, environment, cookie text, storage areas, and the role, the person's or solving; `Body`: the next bytes, with their moment on the page's clock; `Joins`: another one of its origin stands beside it, and `Retires`, an input that ends that | `Navigate`, `Open` (a child frame, a popup), `Loaded`, `Title`, `HistoryChanged` |
| Requests | `Answered`, `AnswerHeader`, `AnswerBytes`, `Ended`: whole, failed or not sent, and how long it took; `Stream`: the same as it comes; `Violates`; `Socket` | `Ask`: how its path came to be, method, address, mode, credentials, cache, redirect, destination, integrity, how the answer is wanted, whether a worker of the document asks, the referrer policy that the page states, and the request of the style sheet or the script that names it; `AskGuard`, `AskHeader`, `AskBytes`; `Cancel`, `Taken`, `Socket` |
| Cookies and storage | `Changed` | `SetCookie`, `Write` |
| The machine's fonts | `Face`: which font, or none; `FontBytes`: its tables alone, as memory that nobody can write | `AskFace`: a family, a generic one, a face's own name or a character; `AskFont`, once of each font |
| Input and the window | `Input`, with its moment on the page's clock: the window's sizes, the pointer, the wheel and the keys so far; editing command, display, visibility | `Resting`: how many inputs it had by then; the cursor, as what the page did; `Took` (which input, prevented or not), menu, dialog, an ask for the clipboard |
| Frames | `Shown`: which frame the window shows, and which part of the page and of each box that scrolls is wanted | `Drawn`: a frame with its number, the moment of the page's clock, the page's size and its tiles, its layers and the boxes in it that scroll, how many turns of the wheel it has, and where another may be for something else in the page; `Moves`: when something that the person sees is another by an animation alone |
| Films (`messages/src/films.rs`) | `FilmPicture`: the pixels of a film at a time, or that it has none | `Film`: a video has a new film, which the zone has the file of by the number of its request, or whose bytes and order the page says itself (Media Source Extensions); where it stands and how fast it goes from there on; it is there no more; a canvas asks for its picture of a time |
| Findings and the API's records | the names already known | `Record`, `Found`, `Gap`, `Threw`, `Reached` |
| Parked paths | `Resume`, `Rest` | `Parked`: its value, what it waits for, its bytes |
| Other renderers, of a page's frames or its popups | `Posted`, with the zone's stamp and its moment; `Tree`: a navigable is there, has another name, or is gone | `Frame`: what a document did to a frame of its own, with its name, sandbox, permissions and content box; `Post`; `Goes`: a navigation of another window; `Focuses`; `Passes`: an input is the frame's |
| Work, memory and life | `Solve` and `Commit`: for how much work, and how far a visit's clock may go; `Ceiling`, `End` | `Resting`: what waits, or when the visit goes on by itself; `Holds`, `Wants`, `Crashed` |

Three have their place and are built with the feature: a WebSocket and a stream are a request whose bytes go both ways, in pieces each
side makes room for; a download is a request whose answer the zone keeps for the person and only names to the renderer.

- **A document's Content Security Policies are the renderer's to apply**, since a `meta` element may state one on one path alone: `Commit`
  brings the headers, the window's record has all of them, and the crate `csp` reads them. What a redirect leads to only the zone sees. So a
  request says in an `AskGuard` for each policy which sources still judge its address, the zone asks no address that an enforced one does not
  match, and `Violates` tells which did not by its number alone: the address stays the zone's. A guard only narrows.
- **Cookies and storage are read without waiting.** A document has its cookie text and its areas at `Commit` and by `Changed`. A write
  takes effect in the renderer at once and is sent; the zone's jar has the last word, and a write it refuses or changes comes back as
  `Changed`.
- **The renderer rasters.** Threads, one less than there are processors and four at most, read a finished display list and draw it into
  tiles of shared memory: first the tiles that are seen, with a row of them above and below, and the others for a frame of their own if the
  page has no other picture by then. They begin before the process seals itself, and the solver's renderer has none. `Drawn` names the
  tiles, by layers from below, each with what moves it: the page, the window, a box of the page that scrolls, which has a place, a part of it
  that is seen, with round corners, and an offset, or a box that sticks to one of these, which has how far it may be moved and from where on
  (`Sticky`). A layer of its own has what is fixed, what is in such a box, and an element whose transform or
  opacity is animated; what else is painted goes with what is below it, unless something between them may lie over it. The host moves a layer by
  whole pixels, cuts it, lets it be seen by its opacity, and filters what is below it where the frame says so (filter-effects-2 §2.1), and
  nothing more: what turns, is scaled or stands in 3D the renderer draws into its tiles. So no list crosses the edge, no renderer's matrix is
  used in the zone, and pictures and glyphs stay where they are used. Both limits of what it does are counted by the host itself, by a function
  that the renderer has too, which draws a page beyond them with fewer layers. A hostile renderer draws what it likes in its own area, as it
  could by any other way.
  The host asks for tiles beyond the view, to scroll while the renderer is busy. The rasterizer is one crate in Rust, which the window's own
  drawing uses too. Were a graphics processor to raster, this is decided again.
- **A video's clock is path state, and its pictures are not.** The element's position is a function of its path's clock (`renderer/web/src/player.rs`), and which picture
  belongs to a time is one of the file alone. So the visit says when the one is no more what its last word comes to, a process of the zone's
  decodes and draws (`host/films`), and the frame has a layer that names the film. A solver plays the same film by the same clock and draws none.
  Where a script draws the video on a canvas, its path waits for those pixels as for an answer from outside, and the canvas names the film and the time.
- **A sound follows the page's clock, not the other way round.** The device's own is another one, so its reader (`host/loudspeaker`) takes the samples of the moment that the
  device is at, a thousandth faster or slower where the two drift apart. A path needs no word of a device, plays the same with none, and starts a sound so
  much later as a device needs (`LEAD` in `renderer/web/src/player.rs`).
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
- **A visit's clock is the person's.** Each message to it says how many milliseconds are gone since the page began, and while it works
  the renderer counts on from there, so a page that measures its own work sees time go by. It does what is due and rests, and one that computed for longer than that is as late as it is: an animation is where it would be by now,
  and nothing makes up for the frames between. So an input comes to the page as it is at that moment, and a request that has no answer
  yet holds no timer up. What the person did goes before all tasks, the frame that shows it next, and `Resting` says whether that is still
  to come (`renderer/web/src/pace.rs`). The solver's clock goes by itself: it passes what nothing is due in.
- **A document comes in pieces**, as its server sends it. Each path has the next piece at the moment that it came, as an answer has one, and
  runs its scripts, timers and requests in between, so the page's own parser waits as any task does. The renderer begins once the bytes tell the
  encoding, and the zone gives it the page once they tell the type. That of a frame comes whole, as an answer.
- **A document is solved for the work it was given.** A page may have paths without end, so a solving renderer rests when its work is
  done and says what waits: paths, searches that were given so many texts, or nothing. The host decides from that and from what was
  found which document goes on. The work is in the solver's unit, so the same page rests at the same place on every machine.
- **A renderer ends where its stream does.** `End` comes with the parks, which a renderer writes before it goes.

### Frames of other origins

A visit is a tree of navigables, and each of them shows a document. The zone keeps that tree and is the only one that has all of it. What
follows holds for a frame whose document is of another origin than its container's, or of an opaque one. One of the container's own origin
is in its world (section 3).

**Who runs it.**

- One renderer runs one origin-keyed agent cluster of the page: all documents of the tree with the same scheme, host and port, wherever they
  stand in it. Two such documents share a world with one event loop and reach each other directly, so the world of a cluster has several
  roots, one for each of its documents whose container is not in it. An opaque origin is a cluster of its own. `document.domain` joins none.
- Each cluster has two renderers, as the page has: the visit's and the solver's. The zone's table of channels says which a channel is.
- The frame's document is the response's, so the zone decides where it runs once the last redirect is answered: `Answered` and `FrameIs`
  where its cluster is the asker's, and else `Joins` in the renderer of its cluster, or `Commit` in a new one where there is none, and
  `Opens` behind either. Its container hears that it is elsewhere. A frame that navigates to another origin changes its renderer in the same
  way, and the document that it had gets `Retires`: it hears `pagehide`, and its renderer ends once the last of its documents
  has heard it, or half a second later. Of what that one does then only its requests, its cookies and its stored items count.
- The documents of one origin have one storage area only where each has the same place in the page: in one bit of the storage key Chrome 159
  tells one that a document of another site is around from one that none is (measured), and the areas, the databases, the caches, the locks and
  the channels of the two are apart in the same world.
- All renderers of a page's visit have one budget that the zone counts: their memory and that of its films, against a share of the machine's. An idle one has
  about 20 MB of its own (measured, a page of one line, Linux, 27 December 2026). Where the next does not fit, the frame is not loaded: its
  container hears `load` as for a frame whose server failed, its place shows the browser's own sign for that, and the page's result names it.
  Nothing of the page waits for room, so no page hangs by asking for many frames. A page has 1,000 frames at the most: beyond that a
  container has no window, as a page sees it in Chrome 159.

**The zone's record of it.** It is made when the response is there, from the zone's own records and from nothing that the document's renderer
says:

| What | From |
|---|---|
| initiator | the channel that asks for the navigation, and the document of it that the message names |
| origin | the last address's; for `srcdoc` that of the container's document, for `about:blank` and a `javascript:` address that of the initiator, for `blob:` that of the document which made the address; opaque for `data:`, and for all of them where the sandbox flags say so |
| base URL | the document's own address, or for one without an address of its own that of the record which its origin is from |
| sandbox flags | those of the container's document in the record, with those that the element states, which can only add |
| ancestors, top-level site | the tree |
| referrer | the record of the document that navigates, with the policy that the element states |
| policy container | the response's headers, or for a document without a response a copy of that of the record which its origin is from; a sandboxed `srcdoc` has an opaque origin and the container's policies |
| permissions | the response's header, within what the container's record has and its element allows |
| cookies, storage | keyed by the origin and the top-level site, as the followed Chromium's defaults have it |

Who puts a document in a renderer checks `frame-ancestors` against the origins of all ancestors before a byte of it goes to its parser, and
`X-Frame-Options` only where no enforced policy has that directive (CSP3 6.4.2): the zone for one of another origin, and the renderer of the
container for one of its own, which it may read anyway. The rule is one function (`csp::Stated`). A document that is refused is an empty one
of an opaque origin, and its container hears `load`, as it does where the server fails or does not answer, and hears nothing of a 204
(measured, Chrome 159). So it learns no more than there.

**What a window sees of a window of another cluster.** Each renderer has a copy of the tree: of each navigable its number on that channel, its
parent, its place among its siblings, its name, and whether it is there. A renderer tells the zone what its documents do to their frames, and
the zone tells the others. So the members that cross (HTML 7.2.1.3.1) are one table (`renderer/web/src/remote.rs`), and none is a question to
another process:

| Member | How |
|---|---|
| `window`, `self`, `frames`, `parent`, `top`, `opener`, `closed`, `length`, an index, a frame's name | read from the copy, as Chromium's RemoteFrame does; a script sees what it changed itself at once, and what others changed once the zone said so |
| `location`, its `href` and `replace` | `Goes`: the zone judges it as a navigation by the asker's record, the target's sandbox flags and place in the tree, and, for the top one, by whether the person acted in the asker |
| `postMessage` | `Post` |
| `focus`, `blur`, `close` | a message, which the zone follows where the followed Chromium would |

None of these is a synchronous read of the other side, so none is a suspend point. A `javascript:` address never crosses.

**Windows that a page opens.** Such a window is that of a tab, and the tabs that one opened the other of are one group (HTML 7.3.2.3): their trees
are in reach of each other by the same copies, names and messages, and all documents of one origin in the group are in one renderer. The one that
opens a window has it at once, with an `about:blank` that is its own, by a number that it gives it. The zone makes a tab of it where the person
just did something in that document, and else says that it is gone; the renderer goes by the same rule. The first document that a tab shows, and
each that comes into it, leaves the group where its `Cross-Origin-Opener-Policy` says so, and is closed for the others. `opener`, its loss, and
who may close a window and have it go are the zone's to judge as Chromium does (`LocalFrame::CanNavigate`, `DOMWindow::Close`). A tab has its own
session storage, which begins as that of the opener's.

A change of the tree goes to every renderer of the page, so the zone keeps for each of them what it has not sent by navigable and not by
change: a later one takes the place of the one that waits. What waits is never more than the tree, however often a page changes it.

**Navigation and history.** A frame that navigates makes an entry of the page's one session history (HTML 7.4.1.4), which the zone keeps:
an entry has a place for each frame that went anywhere or that the parser made, and entries between which a frame did not move share its place, as
Chromium's `FrameNavigationEntry` is shared. A place is what a document stands at: its address, what asked for it, the state that its scripts gave
it. Going there has the frames whose places differ go, outermost first. Where only entries of the same document are between the two, its renderer
goes there by itself with the address and state that it is given; else the document is asked for, from the store of replies whatever its age, in the
renderer of its cluster. A page that comes back finds its parsed frames at their places. A document hears how many entries there are and at which the page is,
as they change. The Back button passes over the entries that a page made before the person did anything in it, by the zone's own count of acts.

**Messages between them.** `Post` names the document that speaks, the navigable that is to hear, the target origin that the script gave, and
the value as bytes, in the form in which the state of a history entry is kept. The zone puts the sender's origin on it from its record,
compares the target origin with the record of the document that the navigable shows when it is delivered, and gives it as `Posted` with the
number that the sender's window has on that channel. The receiver reads the bytes as input: what is no value is a `messageerror` there.

A port that goes along leaves its renderer, and the port at its other end, which stays, is an entry in a table of the zone from then on. The
zone gives a port one owner at a time and a number on that one's channel. What is posted to a port waits in the zone until its owner starts it,
so a port that goes on again takes what waits along at no cost. Of a started one the zone keeps what it sent until the owner says that it heard
it: if the port goes on before that, the next owner has the rest, in its order and nothing twice.

The zone holds so much of `Post` of one renderer for others that have not read it, by the bytes and the ports (`Post::weight`), and no more. It
says what went on (`Input::PostsTaken`), and the sender says no more than there is room for: it keeps the rest in its own memory, against its
own ceiling, and goes on. The zone counts too, and ends one that says more, as one that breaks the conversation in another way. A receiver is
never at fault for what others say to it. It is ended where nothing went out to it for half a minute though it has much to read. What pages posted that are gone has a budget of its own. A
renderer always reads its channel, whatever it has not sent, so two that send each other much do not stand still for each other.

**Picture, size and input.**

- The container says the size of the frame's content box and its color scheme as it asks for the document, and again when they change, and the
  zone gives them to the document as its window's.
- The box of the frame is a layer of the container's picture (`Embed`): the window's number, where the box is, what of it is seen, and whether
  the alpha of the layer's tiles says how much, for a round corner or a mask. What the container paints above a frame is in a later layer. The
  zone lays the frame's own layers there, so neither renderer has a pixel of the other's or learns that it drew. Each picture is laid once.
- Where a container turns or scales the frame, `Embed` says so by a matrix. The zone takes the whole pixels of its place off and tells the frame's
  renderer the rest with what it wants (`Wanted.map`): that one draws its tiles as they are seen, with its scroll bars, so letters are as sharp
  as if they were the page's own, and says in the frame by which map they are. The zone uses the matrix for the place and
  the size, for where a pointer is that a document in the frame holds, and for how far a wheel scrolls that.
- The scroll bars of the window the zone draws by itself, from how large the page is and two colours. Where the page says how they look, by
  `::-webkit-scrollbar`, the renderer draws their parts and the zone lays them there (`Bars`): the thumbs apart, so that they go with a scroll that
  the renderer has not heard of.
- A group with an opacity that has a frame beside other things is several layers (`Group`), of which so much is seen as it says once they are
  laid. The renderer and the zone both count it with what layers cover.
- The window moves pictures by whole pixels and cuts them. It tells a frame's renderer which part of it is seen, behind all clips around it: a
  frame that is not near to what is seen draws nothing, and its animations stand still.
- The tiles of a frame that changed mark their own area of the window. What the window filters below a layer reads what the frames show there.
  What is in frames is counted by itself, as much for all of it as for the page.
- An act of the pointer goes to the page of the tab, with a number. Where the hit test of a document finds the box of a frame of another
  renderer, that document says so (`Did::Passes`), with the place in the box, and the zone sends the same act on, once into each window. So a
  container can cover a frame, as in Chrome, and can make up no act. The place is its word, as where the box is has to be. As Chrome's browser
  process has it, a document around a frame hears of the pointer as that comes into the frame, and no more until it goes elsewhere.
- A turn of the wheel that a document has no use for is its container's (`Did::Turns`). The zone tells a container by the frame's picture
  whether it may have one at all (`Input::Holds`): where not, the window and the container have the turn at once, and the frame hears of it.
- What comes next here: with each picture the boxes of the container's own things above a frame that take the pointer, so that the zone sends an
  act beside these to the frame itself while the container is busy; and from a press to its release all to the document that had the press.
- One document of a page has the keys. A press gives it them, and the zone tells each ancestor that the element of the frame has the focus. What
  the person does is noted in the record of that document and its ancestors (HTML 6.4.3), and each renderer hears it for its own documents.

**What a control drops down.** The renderer of a field draws its list as a document of its own beside the page, as Blink does with its page
popup, and asks the zone to show it (`Did::Picks`, with the field's sides in its document and the size). The zone does so only for a document in
which the person did something in the last five seconds, one in a window, and lays it below the field or above it: within the part of the
window that pages have, over the frames of other documents, and never over the browser's own bar. While it is there it takes the pointer, and a
press beside it, a turn of the wheel, the focus going elsewhere or the end of its document closes it. The keys stay with the field. What the
person chose reaches the page in the field's renderer alone, and is an input of the path as every act is.

**Time.**

- The container's `load` waits for that of the frame, which the zone passes on as `FrameLoaded`.
- Each document has its own clock and its work its own. The zone knows by how much two of a page differ, from when each began. On the visit both go
  with the person's, and a message is there when it comes.
- For the solver a message has the sender's moment, turned into the receiver's clock, as its due point: the next part.

**What the solver does with them.** Each document is solved by itself, by the solver of its cluster, and what comes of another is an input of its paths. No
world spans two processes, and no path waits for another process.

- What a path does that a document of another origin can notice is a *said* event: a message, a navigation of a window with its name and its referrer, a window
  that closes or opens, and a cookie that another host of the site reads. What the path has of these from others is *heard*. Both lie on the path in one line,
  and lines part where paths do, so what the paths of a document said and heard is a tree. An event is known by how many messages its page had posted with it
  and by a digest of what all of these were, so what two paths said alike is one event; one that the visit took is known by its place between the two
  windows, which the zone counts. Each names the one before it there and the last that had come back (`renderer/web/src/talk.rs`). The zone keeps none of them: it finds whose
  the window is and what the renderer there calls it, stamps the origin, and hands it on (`Solving::proposes`).
- A run hears an event that it *fits*: it said all that the line of the sender had heard of it, it heard all that this line said to it before, and it rests on no
  other line of that sender. So what answers a message goes to the run that posted it, at that place or behind it, where a run that is past the due point
  hears it as it stands, since no two processes promise an order between a message and a timer. Only where no such run is left is one made again up to there.
- An event of a line that nobody forced is owed, as a reply is. One of a forced line is a proposal: the run that hears it parts from one that does not, and is
  forced where the line is. With it go the replies that were made up, the acts, and for each leaf of a value which attacker's source stands from where to
  where (`records::Run`). A record of such a run names the documents that had a hand in it, since who sends it has to have those windows open.
- A thing is said each time, whatever its shape: the third message of a kind may be the one that matters. A line whose last one brought nothing new is ranked
  behind, as with acts.
- Where several senders speak, the runs that fit are as many as their combinations. Which of them hears an event is a choice of the scheduler: docs/scheduler-policy.md,
  "Who hears a message".
- A channel of a solver never speaks to one of a visit: what a path posts is a message of its own (`Long::Proposes`), which the zone brings to solvers alone.
- Where a path is not forced, the places that hold an attacker's text are unknowns of the receiver, with the sender's document and source as their provenance. A
  text that the receiver's sink wants goes back as a question, "this leaf of this post is that", and a post is a place of the sender's path at which its solver
  may ask, as at a sink. The sender's document runs with the answer. Only what it then posts is delivered, so nothing is inverted
  (docs/spec/attacker-sources.md).
- What the documents did together is then shown by one run through the browser with all its processes, where nothing is proposed. A finding needs one that nobody
  forced. For a record of a forced path each document makes its path again by its answers, and the messages alone are real: that shows that the
  conversation fits, and not that a visit comes there.
- Not in this: a script that reads `document.cookie` twice in one task, between which another host's document wrote it, sees the same twice.
- What the visit heard is part of its record. A path that nobody forced hears each at its moment, behind the solver's own path of the visit, and only if it
  posted to others what that one had by then (`renderer/solver/src/told.rs`).
- An attacker reaches such a document in two ways, and a finding in it says which: directly, by a page that frames or opens it itself, under
  the document's own refusals and with the cookies that it has there, which needs nothing of the container; or through a relay of its container.
- Such a document is a document of Level 1 as any other, of its own site, with its solver begun behind that of the page that the person sees and
  within the same share. It is found and named in the results under its own origin, with the page that holds it.
- The document of a frame on the visit's path is the page's own act. A solver is given the visit's reply for it. For a frame or a window that only
  another path makes, by a click, a route or a form with a target, the document is asked for as any safe request of a path is, by the same budget and pace, and the
  zone judges its response by the rules that the visit's has: refusals of framing, sandbox, opener policy, embedder policy. One of the renderer's
  own origin then stands in the world of the path, so it forks, waits and is made again with that, and the handles of the opener and the container
  are real; the person's acts reach what stands in it. A window that `noopener` or an opener policy keeps apart is in the same world too, and no other finds
  it there (`auxiliary::alone`). One of another origin is recorded, and nobody loads it by now.

**In which order the rest of it is built.** Each is whole for what it covers, and names at its site what the next adds.

1. Until a later one: an IntersectionObserver sees no more than its own window; a frame that stands in one group with something else by a
   blending, a filter or a mask, or by two opacities, has an empty place.
2. Of the solver of such documents, which each renderer's first one has: the documents that come beside the first; what forced paths say, between documents that
   the visit has; the documents that only a path makes, with navigations, closes and cookies as events; the question to the sender and the run that shows it.
3. What the first left out.

### Workers that outlive their page

A service worker answers for its origin's pages and a SharedWorker serves several of them, and both go on where the page that began them is gone.
So neither is an agent of a page's world, as a dedicated worker is: the zone keeps them. Of all page loads 18.6% are controlled by a service
worker and 3.2% start a SharedWorker, 30.4% touch `caches` and 19.9% read one (Chrome's counters of 24 December 2026, fetched on the 26th).

**What both kinds share** is a *standing worker* (`host/src/solving/standing.rs`): a renderer that the zone begins for a script, whose world has that
one agent and a document that no script sees, which speaks as the one that made the worker and asks for the script. It is known by its storage key
(origin, and the site of the tab where it is another), its script's address and what its kind adds; it has a record of its own (`DocumentRecord`: the
script's address, its response's policies and embedder policy, the key's origin; the policies of its maker where no server has the script), and clients,
each a document of the zone's records. It counts against the memory that visits have. It ends when its kind says so, or as a page's renderer does, and
who waited for it is told. Its `fetch`, sockets, caches, ports and timers are those of any worker. A `SharedWorker` is this with a name, a `connect` for
each client by a port of the zone's, and its end behind the last client's. Where that went with the page of its tab, Chrome keeps the page to go back to and
the worker with it, which does nothing meanwhile; so does the zone.

**What the zone keeps of a service worker**, in the profile and for each storage key: the registrations by scope, each with its installing, waiting
and active version; of a version the address, type and bytes of its script and of all that it imported while it was installed, its state, and
whether it hears `fetch`; and the caches. The jobs of a scope (register, update, unregister) run one behind the other
(Service Workers, Appendix A). A worker that was installed never asks the network for its scripts again but for an update.

| To the zone | From | What the zone checks, by its own records |
|---|---|---|
| `Does` as the body of a request that never leaves (`Destination::Serves`), answered with a `Done`: `Registers`, `Updates`, `Unregisters`, `Preloads`, `SetsPreload`, and `Finds`, which there are | a document or a worker | that it is a secure context with a storage key, whose registrations alone it finds; of `Registers` that script and scope are of its origin, that the script comes without a redirect, as JavaScript, and that the scope is below its directory or what `Service-Worker-Allowed` says |
| `SkipsWaiting`, `Claims`, `Names` and `Matches` of its clients | a worker | that a worker asks, and of `Claims` that it is the active version; what it is told of a client is what the zone has, and only those of its key |
| `Kept`, a request: open, delete, put, take out, and the body of an entry | either | the key and its quota; of a put, below |
| `Post` to a `Worker` by its number, to a `Client` by its id, or to a `Channel` of a name | either | that both are of one key; the origin is the zone's stamp, as for windows, and so is who sent it |
| `Says` of an event by its number: `Answers`, then `Body` and `Whole`; `Passes` or `FailsFor`; and `Ends`, whether what it waited for came to be | a worker | that this event waits in it, and once |

| From the zone | To |
|---|---|
| `Change` of a registration: it `Is` so, its workers' `State`, whom it `Serves` or `Claims`, that it `Goes` | each document of the key; `Answered`, behind which `Done` the next ones come, the page that has it |
| `Event` by a number of the zone's: `Installs`, `Activates`, `Fetches` with the request and the ids of its clients; how much of an answer is taken (`Takes`), and that nobody wants it (`Drops`) | the worker, begun for it where it does not run |
| `Posted` from a `Client` or a `Fellow`, as an event of such a number | the same |
| `Posted` from a `Worker` to a window, and from a `Channel` | the document, and one renderer after the other that has a document of the key |

**The caches.** What stands in them, but the bodies, a path asks for as it first needs it, and has in its own world from then on, and it is told of
each change of another before anything that this one says later. So one algorithm finds an entry, on every path. A change, and a body that a script
wants, is a request to the zone that never leaves (`Destination::Own`): a change holds once it is answered. So the solver's unforced path has the
visit's answers as it has all others, and the change of another path is not made and stays in its world.
- A put of a server's reply names the request that the zone answered with it. Its address, type, status and headers are those of the zone's
  record of that answer, so no renderer keeps words of its own as those of a server. The bytes are the renderer's, which could read them.
- Of an opaque reply the renderer never has the body, its length, status or type. The zone keeps the body beside the request, up to a budget for
  each page, and a put moves it. It counts for the quota with a random addition below 14,431 KiB, as in Chrome (`padding_key.cc`, 159.0.8154.112), so
  that `estimate()` does not tell its length. A worker that answers with one names it too, and the client gets it from the zone.
- What a script made is kept as made by it, with the type `default`.
- In the profile a body is a file that a page filled: its name is a number of the zone's, never a word of a page, and it is nothing but bytes
  that are read back. Each key has a quota and all have one. An entry stands in the list only once its file is whole and written, and a file that no
  entry names is deleted as the profile is opened.

**The databases and the locks.** The zone has both by the storage key, and the pages of the person's visits have the same ones. What stands in a
database a page has whole from the moment it opens it, and works on it in its own world; the zone says whose turn it is to open, to upgrade or to
delete one and which transactions may go on beside one another, keeps what each leaves changed, and tells the pages that have it too. Of a lock the zone
says when a request has it: in the order in which they came, whatever page they are of. A page's word is about its own turn, transaction and request
and no other's, and what a page holds goes with it. A path of the solver's has its own from what stood there, and no other hears of it.

**Which requests a worker has.** The zone decides it, by its record of the client and never by what a renderer says: for a navigation the active
version of the longest scope that the address begins with, unless the person loads it past the cache; for all else of a document the version that
controls it, and of a dedicated worker that of its own address. Where a worker redirects one it is asked for the next address too, and behind a
server's redirect none is but for a document or a worker. None has a request of a service worker itself, nor a script or an import of one, a socket,
a request of a worker of a `data:` address or of the solver, or one that the person sends from the panel.
- One that the worker answers never leaves. It has no cookie, and stands in the records at the page's
  endpoint, which says so in a field of its own; where the worker asks the same endpoint of the server, that is one with both facts. A document so
  answered has its origin and address by the request, and its policies by the head that the worker gave.
- One that it leaves alone goes on as if there were no worker, from the zone's own copy. So it does where the worker does not begin, or there is
  no room for it; where the worker breaks behind the event, it fails.
- The static routes of a worker (`addRoutes()`) are kept with it in the zone, which asks them before the worker: a pattern with a regular expression of
  the page's is none, so the zone needs no machine for these, and the routes of one request have a budget there. A route leads to the server, by the
  rules of any request, to a cache of the key, or to the server and the worker at once, where the first good answer is the answer.
- One that the worker sends is the worker's, whatever it was made from: judged by the worker's record, with the referrer of the request that it
  passes on where that is of its own origin. A navigation that it passes on is that one itself, from the zone's copy: its client, its cookies and
  the redirects before it are what they were, and no script can make another. What Chrome sends then (`Sec-Fetch-*`, cookies with SameSite, the referrer) is measured first.
- So requests leave with no tab of that site open: `waitUntil` goes on behind an event, and an update is looked for after a navigation. They are the
  page's own acts on its unforced run, since an event that a client of the visit caused began them, and end with the time of that event. A worker
  that nothing woke sends nothing. The script is asked for again, past the HTTP cache once that was a day ago, on `register`, on `update`, and
  behind a navigation below the scope, and at no other time (`service_worker_consts.h`).
- What the person takes away takes these along: "Remove all" of the history, and what they remove of one site, ends the workers of those keys and
  deletes their registrations and caches, before it says that it is done.
- An event has five minutes, an idle worker 30 seconds, a new one five minutes to begin (`service_worker_version.h`, 159.0.8154.112). What a worker posts to
  another, or to itself, lasts no longer than what it does itself, and one that serves nobody and asks for its own update waits 30 seconds before the
  second, a minute and two before the next, and then has none. So with no document of the key open no worker keeps itself there.

**On a path.** All of these come from the visit's unforced run (`Did`), and the conversation refuses them from a renderer of all paths, so what a
forced path registers, stores or answers stays in its world.
- A `SharedWorker` that a path makes is an agent of that path's world, with the page and all that the page says to it, and what it asks on the visit's path has
  the answers that the visit's own worker had (`host/src/solving/worker_replay.rs`).
- A service worker has a solver of its own beside its visit, one for each script by its bytes, as a document of Level 1 under its own origin. Its unforced path has
  the events that the visit had, as a page's has its messages. Its handlers are entries of their own: much of an app's API stands in one, and a
  page that never goes offline never comes to it.
- What others reach of it: `fetch` of a navigation below its scope, whose address a link sets, so that a text of it in an answer that is
  HTML is a finding with that link as its proof; `message` from documents of its own origin, behind what reaches those; `push` from its server.
- The page's own solver has for each request the reply that its visit had, whoever gave it. A `register` of another path names a script that is
  recorded as code to be had, and is not begun.

**In which order it is built.** Nothing of `navigator.serviceWorker` is there before 3, since a page that finds it waits for `ready`.
1. The caches in the zone, which pages have at once.
2. The standing worker, with SharedWorker as its first user, which is no more than a constructor and an event on top of it.
3. Registration, `install`, `activate`, `ready`, the controller, and `fetch` for documents and all that they ask for, over WPT `/service-workers/`.
4. Messages, clients, update, unregister, navigation preload (3.4%).
5. Its solver, with what others reach of it.
6. Static routes (2.3%).
7. Push and notifications (8.4% of loads have a listener for a push). No push service has this browser as its client, so on the visit `subscribe()` says what
   Chrome says without one. The paths that make up what a worker hears have it pushed to and its notifications clicked and closed, and a page subscribed.
   The person's leave and a notification that they see come with the zone's `Permission`. Background sync (0.3%) stays absent until then.

### Two loops

- The renderer has one thread for the channel. Its loop takes the person's input first, then a frame that is due, then the page's tasks.
  Solving runs in processes of its own.
- The host has one loop over all that arrives, with one handler for each kind, which changes the host's record and sends what follows.
- The host draws the last whole frame it has and scrolls it itself. A renderer has at most two frames that were not shown, and `Shown`
  lets it make the next.
- The host sends an input and goes on. Moves and wheels that the renderer has not taken are joined into one.
- How long the oldest input may stay untaken before the window says that the page does not respond is a policy of the window, named and
  set there, with Chrome's own time as its evidence. Closing works at any time.

### How the edge is tested

`testing/native/renderer_process.rs` starts the program in the sandbox, sends the pages of `testing/findings` and compares the findings
with `rows.json`, on Linux, Windows and macOS; stand-ins in its place send wrong lengths, numbers, orders and kinds. `testing/native/lying_renderer.rs` puts one behind
the whole host, where a lie ends that renderer and nothing else, and what crossed an answer changes nothing; `changed_words.rs` changes by
chance what our own renderer says there, and `every_answer.rs` crosses requests with a server's answers. A fuzz target
(`host/renderer/fuzz`) reads any bytes.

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
container is found by the tree, its size by layout. No style in a container is asked for before layout knows its size, and that
does not wait for these, because a size container has size containment (css-conditional-5 §5.1): its size comes from its own style
and from what is around it. An entry notes that it asked something of a container, and all rules that its element matches, be their
conditions true or not. A new size matches nothing again: of what is in the container those that asked choose among their rules
once more. A style query asks the container's style, which stands. A scroll-state query asks what the last frame wrote, a record.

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

## 14. What the person had and has not got back

The sandbox, the network stack, the history, the record store's rules, the confirmations and the window were
designed for the browser and stand. Some of what they had was lost for a while with the engine before this one,
and it comes back from the history at `a76bbe4347`, not written anew, each with the message of section 12 that it works on. A row leaves
this list in the commit that brings it back.

| What the person had | Its file there | Comes back with |
|---|---|---|
| The page for a load that failed as a document of its own (its words stand in the page's area) | `error_page.rs` | a renderer for the zone's own documents |
| A page's own image as the pointer | `page_cursor.rs` | input and `Took` |
| X11's selection, that the middle button pastes | `clipboard_access.rs` | the window's part for each |
| The scroll place of an entry whose document loads again, windows that a page opens | `session.rs`, `navigation_controller.rs` | input and navigation |
| "Leave site?" and a page's last requests as it ends | `confirmation.rs`, `quit_watch.rs` | leaving a page |
| What became of a proof opened in the person's own page | `poc_page.rs`, `record_detail.rs` | the solver's payload known on the visit |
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
- **Containers.** The styles of what is in a container ask its size, which comes from layout. So the boxes around know a container
  by itself alone, and what is in it is styled and made while the lines are laid out, once these come to it and its content box is
  known. What was made stands under the container and that size, so another layout, a layout that only tries a size, and another
  world find it again. A size that was tried last need not be the one that stayed: at the end each container is looked at from the
  outer ones in, and where the two differ its content is made for the one it has. That ends, because the size does not come from
  what is in it. A scroll bar is the one way it could: one that came in a layout stays until that layout is done.
- **Columns.** What flows through columns is laid out once as one strip, as if they stood below each other: each box is asked with how
  high a column is and how far down in one it begins, so what has no room goes to the next, and a balanced row is asked again with
  higher columns until all have room. The strip is then cut: each column has a fragment of every box that is in it, and a box that
  lies in one column as a whole keeps the one that it had.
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
Blink's paint property trees. Scrolling, a transform's or an opacity's animation changes a tree and no item. It names no record, so another
thread reads it while the page runs on.

The list is made of parts, each of the items of one place in the trees, as Blink's paint chunks are: a box itself, the lines of a box
between two boxes in them, or a drawing. A part is found again by all that it was painted from: the box's style and its fragment, for
lines and drawings the stamp of their element, which is another behind each change that reaches something in it (`Boxes::stamp`), and
for a drawing the stamps of what it names besides. All boxes, or all lines, of a span of blocks in a row are one part as well, found
by the span, which the walk over the boxes makes anew where the stamp of its box is another; what is painted by itself in it, an item of
a grid or a box in a line, stands in the span too. So a hover paints the link's lines, and the others are put there as they are. A span
that is far from the window, 4000 pixels as in Blink, is not painted, unless something in it is drawn far from its box or shows another
document; once the window went half of that, a further picture is painted. What makes a part stale stands in one place, `renderer/paint/src/parts.rs`, and a build with
asserts paints each part anew all the same and ends where the two differ. Two lists are compared by their parts, and of a tile that
was drawn only the rectangle is drawn again in which something differs.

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
  in it is a table applied when it is blended. A tile that was drawn is kept while no item
  that shows in it differs in the next list, and what is below the last backdrop is kept by itself.
- Canvas 2D draws with it too. A canvas a path can read back is the world's: its pixels lie in records by tile, and a draw is
  charged.

**Residual: a process that composes.** Not covered: the window's own thread lays a page's layers on each other and filters what is below
them, so it does what a page asks of it, within `TILES`, `COVERED` and `FILTERED` (`messages/src/picture.rs`). The next diff builds: a sandboxed
process that has the tiles and the frames of the renderers and takes over from the host where each layer is as the person scrolls, the
filters and the laying, and hands the window one finished picture, beside which the host draws its own controls. Absence shows as: a
toolbar that answers late while a page has many layers, and a blurred backdrop over a whole window that the renderer draws anew as
the page scrolls below it.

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
