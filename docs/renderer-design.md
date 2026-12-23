# The Rust renderer

The renderer (page engine, JavaScript engine and solver) is rewritten in Rust, in `renderer/`, on a design made for many
worlds from its first line. The C engine ships until the new one replaces it whole. This file is the design and the marks its
first slice is judged by. A sentence marked *open* is a hypothesis the slice settles.

## Why not a translation

QuickJS and Lexbor are built for one timeline. Worlds were added on top: every write is captured by hand, every C record says
by hand what it owns, and a switch of worlds takes one world's writes out of memory and puts another's in. Rust written the
same way would keep all of that. What changes is the memory.

## 1. One heap, and a world is a root

- Everything a path can read or write is a record in one heap: JavaScript objects, environments and call frames, DOM nodes,
  styles, boxes, timers, queues, unknowns. There is no malloc'd side state, no static and no second tree with wrappers: a DOM
  node is itself the object script holds.
- A record is named by a typed handle, `Ref<T>`: an index, never an address. Records lie in fixed-size blocks, and a world is
  the root of a persistent table of blocks.
- **Fork** copies the root. **Switch** is using another root. **Write** copies the block if another world shares it, and the
  table nodes above it. **Snapshot** is the root. **Park** writes the blocks the baseline does not hold, as they are,
  because they hold no address.
- So the cost of a world is what it wrote, a fork and a switch cost the same however much it wrote, and no code captures
  anything.
- Handles are given out per world, in the order the path makes records. A replay therefore gives every record the handle
  it had, and which other world ran in between is no input.
- Worlds share only blocks nobody writes, so several threads can run worlds of one instance, each on its own root. Every
  world keeps its own work clock, so what a path does cannot depend on the thread. The scheduler alone orders the picks.

## 2. What the compiler refuses

- A record type is declared through one macro, which derives its tracing, its byte form and its size. Its fields may be
  numbers, handles, immutable text and other records. A `Box`, `Vec`, `Rc`, `Cell`, reference or raw pointer does not compile.
- The only way to a record is through the world: `world.get(r)` reads and `world.edit(r)` writes. Writing without capture,
  forgetting to trace a field, or keeping a pointer into a world past its next write are compile errors.
- `unsafe` is allowed in the heap crate and nowhere else in `renderer/`.
- A handle of the wrong kind or to a freed record is a check, fatal in every build, never a read of other memory.
- Growing lists, maps and text buffers are heap types of the heap crate, so they are shared and copied by block too.

## 3. Running code

- Every algorithm that can run page code or walk page-sized input is a step machine whose state is a record on the world's own
  stack of frames. The host stack holds one step and nothing of a path. Rust's `async` is not used: its futures can be neither
  copied for a fork nor written to disk.
- One driver runs all of them, charges work and yields at the quantum. Built-ins, parsers, layout and the interpreter have no
  driver of their own.
- The journal is one list per path from the start (`docs/spec/time-travel-resume.md`); no log of a kind of input exists.
- An unknown is a value like any other: a handle to a record of its source, its domain and its example. An operation that reads
  the kind of a value has to handle the unknown, because the match does not compile without it.

## 4. Reclaiming memory

*Open.* Blocks are counted, so a dropped world frees what only it held. Dead records inside a living world need tracing.
The proposal: a fork freezes what the world holds, a frozen part is traced once for all worlds that share it, and a world
traces only what it made since. What is dead in a frozen part stays until the last world above it goes.

## 5. What stays

- The host ABI (`qjs_abi.h`). The new engine speaks it unchanged, so the zone, the window and the panel do not see the change,
  and both engines run under one harness.
- The fixture documents and their expected rows, WPT, test262, and what was measured in Chrome. A row judges the engine's
  output text, so the C judges run over the Rust engine's output.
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
| Correct trees | html5lib tree construction and WPT parsing: nothing the C engine passes fails, and every other difference is settled with Chrome |
| Parsing the saved pages | no more processor time than Lexbor |
| Property reads, calls and closures in loops | no more than 1.3 times the C interpreter's processor time, unknowns off |
| 10,000 live worlds that each wrote one attribute | less memory a world than today, and a switch whose cost does not grow with what a world wrote |
| Parked at every step of a small page and resumed | the same bytes |
| Two and four threads on independent worlds | the same results as one thread, and at least 1.6 and 2.8 times the work a second |
| Code | no capture written by hand; `unsafe` only in the heap; lines beside the C they replace |

If the interpreter mark fails, the table is changed (a flat table of the running world's blocks, brought up to date at a
switch) before the plan is.

## 7. Order after the slice

1. The rest of JavaScript, by test262. 2. DOM, events, the event loop and Web IDL bindings, by WPT and the fixtures. 3. The
solver: constraints, domains, scheduler, journal, findings. 4. Fetch, navigation, workers and storage. 5. CSS, layout and
paint. 6. The switch: one diff that ships the new engine and deletes the C one, once it passes what the C engine passes and its
pictures and findings on the saved sites are no worse.

## 8. The C engine until then

It gets repairs of what ends or misleads a real site, and work that carries over: tests, measurements in Chrome, the solver's
rules, and everything in the host, the zone and the sandboxed decoders. It gets no new large mechanism.
