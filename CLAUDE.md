# APIClient — working spec

This file is the spec every agent receives at spawn. It holds RULES only. It carries no status, no incident narrative, no counts, no commit SHAs and no file:line coordinates, because every one of those is true when written and wrong soon after, and a stale line here is read as the standing description of where the work is.

An incident is no reason to keep a rule: a rule stays only while it changes what a competent engineer would do here today, and good practice anyone would follow is not written down.

This file has a size budget enforced by `tools/mdgate.mjs`. A new lesson goes in as one rule sentence in the right section; its incident goes in the commit message or at the code site it is about. If a rule cannot be stated in a few sentences, the code should probably assert it instead.

## The project

A spec-compliant concolic web browser. It loads a seed address as a browser would, complies with the specs, solves by execution and runs nothing to completion. Run a page's UNMODIFIED bundle on this project's own engine under forced multi-path execution, and produce two views from one run: the app's API surface (including interesting UNUSED endpoints with computed example keys and values), and XSS/security verdicts proven by firing. The ideal is to learn the logged-in API surface while logged out, because SPAs ship the same bundle to everyone.

Every change must satisfy two viewpoints at once:
1. A Chromium/Blink engineer: one problem per file, offensive programming, Web IDL, established engine tooling and names.
2. A solver engineer: no bounds, BFS time travel, per-flow isolated state that still models shared and interprocedural code, solving example values, XSS payloads and conditionally-loaded JS.

## Disposition

- Best long-term design over speed, caution, passing tests and existing code. The biggest mechanism change comes first and lands in small diffs, its subproblems in order; a task's size is never a reason to defer it.
- Capability work is ordered by how much of the web uses it, measured: Chrome's use counters (feature and CSS popularity, stated with their fetch date) rank the features they count, a feature no counter measures ranks unknown rather than zero, and a real-site run's crash table ranks the defects it reaches inside features already built; adjacency to the last diff is no reason. A defect that ends a real site's renderer comes before any new capability, because it hides everything behind it. Usage picks which component is built next, never how much of it: a component is built to its whole spec algorithm, its corpus (WPT, test262) is the completeness oracle, and a crash table cannot see a stub, because a shape-only answer crashes nothing. Solver work is ordered by what it misses, measured where the truth is known: published apps with a documented API, served as to a person without an account (`testing/apps.mjs`), by endpoints found, wrong and with usable values. The two halves stand beside each other: neither waits for the other, and both measures are reported.
- A regression is acceptable when the wrong system is replaced, and a correct fix is never reverted to dodge one. No bulk sweeps.
- A superseded system is deleted in the same diff — never kept as a fallback, safety net or `if`. The new system stands alone and crashes where incomplete. A document that describes the old one is rewritten or deleted in that diff too.
- When a second site fails for the same reason, remove the way to make the mistake instead of auditing the remaining sites.
- Code that is wrong now crashes (DCHECK/DFAIL) or gets built; a comment is not a follow-up. The one exception is a NAMED RESIDUAL — code that is correct but narrower than the spec — stated at the site with three clauses: what is not covered, what the next diff builds, and how its absence would show (an observation, never a specific instance). It is retired in the commit that builds its thing.
- A heuristic is any choice the spec does not compute: where the scheduler explores and how it weighs value, which facts associate with an API record, whether a sighting is a new record or an existing one, and how records are grouped or ordered. It is adopted only on evidence from real sites or on the user's own judgment, given directly as the filters they set (or votes on which areas interest them) and never inferred into a model, and its evidence is named where it is defined; a fixture shows a heuristic works as built, never that it is right, and a constant fitted to fixtures is a placeholder, not a value.
- Push back on the user, a lane, a coordinator or the existing code where the spec or the tree says otherwise.
- Context length never stops the work: a lane whose context is long hands back at a clean commit with a handoff file, and a fresh lane continues from the file and the tree.
- Avoid the word "genuinely".

## Shared checkout: git and process safety

Several agents share one repository, one object store and one machine.

- Banned: `git reset --hard`, `git checkout -- <paths>`, `git stash`, `git clean`, a private index (`GIT_INDEX_FILE`), `git add -A`, `git add .`. They destroy or sweep other agents' uncommitted work with no record. Restore a tracked file with `git show HEAD:<path> > <path>`.
- Stage only your own hunks (`git diff -- <files> | git apply --cached -`) and commit in the same uninterrupted operation, bare (a pathspec re-reads the working tree), with `git commit -F <lane-named file>`.
- Publishing, landing tests and the reading of real sites are the coordinator's, in `docs/coordination.md`.
- Read tree claims at `origin/main` (`git show origin/main:<path>`); a checkout may be behind it.
- When the stop hook reports uncommitted changes, commit only your own and report the rest.
- Commit work in progress early in your own worktree: a container restart keeps commits and loses processes and uncommitted files.
- Name every scratch file and snapshot after the lane and revision, and keep them in the scratchpad.
- Stop a process by PID and only if you started it; a `pkill -f` pattern matches other lanes' work.
- Writable disk is a small per-session allowance. On ENOSPC delete artifacts that can be rebuilt, found by marker and liveness, never by name.

## Claims, evidence and measurement

- This file states what the engine must do, never what the tree does. A rule the tree does not yet satisfy is a named residual at the site that would satisfy it, and `tools/residuals.mjs` lists them.
- A crash message, comment, residual, brief or summary says where to look. Its remedy ("what to build") is a hypothesis: check it against the tree at `origin/main` and the section it cites before obeying it, and say when it is wrong. A relayed finding says how it was obtained and at which revision.
- Spec text is quoted from bytes fetched with `curl`; WebFetch and WebSearch return a model's summary. Levelled standards renumber, so cite the level.
- A verdict names what it exercised. A tool whose pass line can stand for a mode that did not run, a site not reached or a run that timed out is a defect in the tool, fixed there before the result is relayed; an absent crash is not a correct value.
- A negative probe runs beside an armed positive control and an invented negative control, in the artifact the claim is about. A textual count is a floor: function-pointer tables, registries and macros do not spell the callee at the use, so prefer a runtime invariant.
- Read a counter's accessor before quoting it: a gauge, a lifetime count and a high-water mark do not combine, and a conservation identity holds within one sample.
- Live sites vary, so one live run is not a measurement. Compare a crash's identity or a within-sample identity, never totals across runs that ended differently. A fixture's proportions describe the fixture, not real pages.
- A gate, scan or build runs in a worktree of its own at an explicit SHA, and its result is quoted with that revision and its build mode.

## Comments

- A comment describes the code as it is now, for the next engineer changing it: what it implements (the spec section with its title), the invariant it relies on, ownership of what it takes and returns, and the reason for a choice a reader would otherwise undo. A header entry is the contract in a few lines.
- History is not a comment. Incidents, measurements, counts, retired designs and arguments with a previous reader go in the commit message, and a fix that retires an argument deletes it.
- A block longer than the code it describes is a defect; `tools/commentgate.mjs` refuses a new or grown block over its limit. What cannot be said shortly belongs in an assert or a smaller function.
- No emphasis by capital letters and no `CLAUDE.md §` references in code. A DCHECK message names the violated invariant and, for a missing capability, what to build, in one or two sentences.
- A comment-only diff is published with `--prose`, so `tools/prosediff.mjs` proves the program did not change.

## Offensive programming — `renderer/base/src/check.rs`, `host/check`

- Every dev-build crash is correct: an unexpected state to be made impossible at the root, or a missing feature to be built. Never caught, swallowed, clamped or defaulted past. A page's own uncaught throw aborting boot is intentional.
- `DCHECK(cond,msg)`/`DFAIL(msg)`: dev-only invariants about this codebase's own logic, side-effect-free. A DCHECK is compiled out in release; a DFAIL in release records its site as reached and continues on its release arm. `CHECK`/`CHECK_FAIL`: always fatal, for OOM, physical floors, security boundaries and data integrity. A DCHECKed pointer that becomes load-bearing in release gets a CHECK.
- Assert every invariant eagerly at its origin. Too few asserts is the failure.
- Assert only on values this codebase computed. Bytes a page, server or attacker supplied are input, refused with the spec's error; in the @S half the analysed page's own output is input.
- An assert must be able to fail: name both operands and place it where both are in scope. An invariant over a gated operation counts the ask, not the outcome. A shared helper reports its caller's `__FILE__`/`__LINE__`.
- A consumer never defaults a producer's field (`|| 0`, `?? d`, `?.`, `catch {}`): it DCHECKs its presence and shape. A name read somewhere and written nowhere is a broken contract.
- A predicate answering two questions is split into two over one fact. A `default:` arm over a value this codebase enumerates is a guard, not work.
- A result states the engine gaps its page reached: every DFAIL site a release run crossed, by the construct's file and message, beside the surface and the findings, so an analysis that crossed unbuilt code is never read as complete.
- The release arm beneath a DFAIL is a shipped path: it leaves the renderer running, and never recurses to a depth the page chooses. Design release arms of one algorithm together, and have the downstream half guard its own precondition.

## Architecture — the engine is the browser

- The engine (`renderer/`, run as `renderer_process/`) owns all semantics: parsing, execution, the forced-exec scheduler, endpoint/@S detection, document identity, frontier logic. All that a path can read or write lies in its world (`docs/renderer-design.md` section 1).
- The host is native, its UI included, and its own code is Rust: it handles untrusted input outside any sandbox, so by Chromium's Rule of 2 it must not also be memory-unsafe. The renderer is one language, because all of it is part of time travel: a language boundary is a process boundary, never a seam inside the engine. That language is Rust, and the design is `docs/renderer-design.md`. A part that turns untrusted bytes into values and holds no path state (an image decoder, a font scanner) is no part of the renderer: it is our own Rust, never run in the trusted zone, its answer an input of the path that every world shares, and the C library it replaces goes in the same diff. The renderer is written from the standard's text and from what Chrome does, measured, and from no older engine in the history. There is no C in the product.
- What parses untrusted bytes runs in an OS-sandboxed process, and the host splits work into as many such processes as isolation asks. The trusted zone never decodes an untrusted complex format (image, font, HTML, CSS): a sandbox decodes it and hands over checked pixels.
- The OS sandbox is the one wall around an engine process, so it has to hold alone: what it refuses is proven on each OS by a program that tries it, beside a control where the same act succeeds (`docs/renderer-design.md` section 11).
- Offensive programming maps onto Rust directly: `debug_assert!` is DCHECK, `assert!` and a panic are CHECK, and no error is swallowed. Host state a flow reads or writes is part of its recipe and its snapshot, so time travel reaches the whole product.
- The edge between the host and the renderer is messages between two processes, their types in one crate that both sides build with (`docs/renderer-design.md` section 12). The host checks each message where it is read, since the renderer is untrusted.
- What a page chooses costs its own processes. Work that the host does on a page's or a renderer's word has a budget that the host counts for itself, so no page holds the browser's window, its tabs or another page's network.
- The visit that the person sees runs in a renderer process of its own beside the one that solves the page, so no solving schedule delays its frames or input, and it is never ranked against solving flows.
- Use established browser and engine names and tools: Chromium's DCHECK/CHECK, gdb, targeted ASan. No printf probes. Score sanitizer runs on `ERROR:` with no tool name (LeakSanitizer writes its own prefix).
- In `renderer/`, every record a path can read or write lives in the one heap under its world, `unsafe` stays in the heap crate (of the crates it takes, `crypto/` alone has some, in its module `asm`), and only Rust's own library is used.
- Write the project's own code (a port of what Chromium runs, or the spec's algorithm). No new library is taken on, and behaviour a page or a peer can observe (parsing a number, resolving a name) is never left to one, the C library included. An OS's own system calls and interfaces, and declarations of them, are the platform and not a library. A library already in the tree stays only where its site says why our own would be worse; a library may otherwise serve only as a test's oracle. The license of every work the tree is written from or carries is kept in `THIRD_PARTY_LICENSES.md`, in the diff that first draws on it, and never as a file header.

## Browser half — follow the spec, build like a browser

- Every semantic traces to a spec section, implemented as a component named like a real browser's, with a DCHECK on the spec invariant. A citation carries its section number and title (`HTML §13.2.5.43 comment start state`) from the document the standard's editors maintain (the Editor's Draft or living standard), and a sub-step number only where the step holds one list. Run `tools/citegen.mjs` on what you write.
- Spec order and narrow edge behaviour are the spec: event loop ordering, insertion modes, script order, percent-encode sets, and the rest. Most "solver gaps" are the browser behaving slightly wrong.
- Where the editors' text and shipping Chromium differ in what a page can observe, the engine follows Chromium: the difference is measured in real Chrome with its version, and the site cites the spec step and the measurement together. An unmeasured difference follows the spec.
- Every web feature is built time-travelable from its first diff: its state is per flow, its passes over page-grown input yield, and whatever it reads to decide a step is path state.
- A per-realm fact is answered per realm, from the realm's record and the tables that every realm is made from, never from a static.
- No stubs. A shape-only object or a bare opaque where the spec computes a value is a gap; an unbuilt API is honestly absent. Before installing an interface, check how real bundles feature-detect it: a partial install can flip a guard true and abandon a working fallback, so land the smallest diff that makes the guard's true branch survivable.
- Web IDL is a gap auditor (`renderer/idl/idl.mjs`), not a stub generator. Extended attributes modify an algorithm rather than replace it. Prefer an existing corpus (WPT, test262) as the oracle over a new auditor, but read its assertions.
- Model state without devices: mock-backed IO that round-trips (FSA, media, matchMedia, getComputedStyle). Opaque is reserved for the unknowable.
- A dispatch deciding what bytes are (which document/parser/decoder) is one component every entry point calls, with a consumer-side assert.
- An operation that becomes a work item takes its inputs with it; re-derive every field from the spec's order when making something asynchronous.
- A capability materialized per flow needs reclamation through the spec's destroy algorithm, never a flag that announces an outcome.

## Solver half — forced multi-path concolic execution on time-travel primitives

- Every value is concolic: source provenance, a constraint domain, and a concrete example when one is computed, pinned or learned. There is no binary opaque sentinel. The example propagates because the engine runs the real op on it — never a parallel tagged-value class or a recorded transform-expression.
- Forced multi-path execution plus a per-flow path constraint over inputs only. Concrete execution grounds shared state. Where the domain permits both outcomes both arms run; a contradicted arm is pruned; uncertainty keeps the arm. Concretize-on-pin. Retiring an arm needs an observation that falsified its premise, not merely one consistent with it. Count completions by observable outcome, including the one where nothing settles.
- A domain's facets must be able to express what the algorithm asks. A fork whose arms are chosen by what is cheap to mint, rather than by the spec's partition, is a narrowing.
- @H never invents: an equality-pinned value is concrete; a range/prefix-gated value is a domain-annotated shape carrying both provenance and domain. @S solves freely because every PoC is fire-verified.
- Re-execution discharges constraints: no external SMT, no taint tracker, no transform-expression, no state merging, no function summaries. Opacity survives numeric coercion.
- A string question over an unknown (a regexp test, a prefix, a length, a parse) is answered by the unknown's string domain, an automaton the engine builds from the real operation (the regexp the page compiled, the literal it compared), which proposes an example for each arm at the unknown's source; the real operation then runs on that example and decides the arm. The domain proposes and execution disposes: shared state, a function's side effects and every ECMA step remain the executed program's, and the domain is never a summary of a function or a substitute for running it.
- Encoding builtins (JSON, URI, base64, escape) run the real codec; a builtin that can throw forks success and throw arms.
- Learning from replies is the point: JS bodies are executed, and where egress holds a request back or the reply was a failure, a path goes on with a made-up reply whose parts are unknowns sought by what the page asks of them. Such a path is forced from there on, proves nothing, and its records name what they rest on; the unforced path keeps the server's own answer. Safety lives in the trusted zone's egress policy (Security), never in the engine.

## Scheduler — BFS and time travel

- Every code flow, at any depth, is suspend/resumable; nothing is driven to completion. A flow is a path, and its world is a root of the one heap, so a fork, a switch and a snapshot cost the same however much it wrote.
- Engine passes over page-grown input (parse, compile, GC, regexp, codecs, layout) are state machines too: each yields at the work quantum, and its state parks and resumes hot or cold across sessions. Run-to-completion code cannot be scheduled, and a built-in written in JavaScript is a shim; every built-in is Rust inside the sandbox.
- No bounds: no depth, step, time, run, memory, recursion or no-progress cap, watchdog, seen-set or fixpoint. A limit that a page can observe in Chrome (the depth of its calls) is behaviour, not a bound. The machine's memory is the one floor, so a design states what a waiting path keeps, and a result says when memory ended the work. Only emitted output proves a flow done. A rest granularity is a scheduler-owned policy at the unit the spec names, never a bound.
- The scheduler's one currency is engine work: retired opcodes plus host work (parse, decode, layout, codecs) charged in the opcode unit by its input. It is a function of the flow's path, identical on every host and across a resume, so cost, aging, service, rest granularity and the quantum are all work. Solver bookkeeping (constraint, decision and act lookups, a switch of worlds) is not work, so each such operation answers in time sublinear in the path's length and amortized over its steps, and a structure that grows superlinearly with depth is a defect. Time is read only to hand the thread back to the host, never to account, rank or assert.
- Each renderer's flows keep their own work clocks. A record or operation crossing renderers carries the asker's clock as its due point and enters the receiver's race with its own timers and replies the way an owed reply does; a receiver already past that point answers on a timeline re-executed up to it, a fork placed by the existing placement mechanism. No renderer's clock waits on another's.
- How flows and documents are ordered, what value is, the frontier, and how acts and jobs become flows are in `docs/spec/scheduler.md`; the current policies are in `docs/scheduler-policy.md`.

## Area rules — `docs/spec/`

These hold rules that bind one area. Before changing code in an area, read its file; any web feature is in the first three, and a brief names the others its work touches.
- `docs/spec/state-isolation.md`: what a path owns, what worlds share, and what is derived.
- `docs/spec/steps.md`: step machines in place of recursion, and builtins that call back.
- `docs/spec/time-travel-resume.md`: snapshots, recipes, parks, the cold tier and cross-build resume.
- `docs/spec/at-s-poc.md`: constructing and proving a PoC by firing it.
- `docs/spec/attacker-sources.md`: what the attacker sets, delivery through a source's transform, provenance and discovery.
- `docs/spec/tool-output.md`: the record classes and what every record states.
- `docs/spec/scheduler.md`: flow and document ordering, value, the frontier, acts and jobs.
- `docs/spec/network-stack.md`: the host's network stack.
- `docs/spec/host.md`: the host's platform layer, process layout and UI.
- `docs/coordination.md`: publishing, landing tests and real sites (the coordinator's).
- `docs/scheduler-policy.md`: the current Level 1 and Level 2 policies.

## Security → SECURITY.md

- Security-sensitive logic (egress, authorization, isolation, provenance and mark grading) has no unnecessary special cases. Every act that reaches another party's state — a fetch, a subresource, a navigation, a new navigable, a postMessage, a cross-agent operation — is judged by one rule over the same signals. A distinction earns a branch only when it changes a computed signal (whose act it is, what it may reach, what it carries), with that reason stated at the branch.
- Authorization keys on identities the host stamps from its own record of each document and renderer. The page and every renderer are untrusted, with no ambient authority, and nothing a renderer states about itself authorizes anything: a dishonest one gets the permissions of the least restrictive document in its own process and never anything another's records grant.
- Every network decision is made in the trusted zone, and the send leaves from the zone's own sandboxed network process, which no renderer reaches, so the zone that decides a send owns its reply. The host never changes another party's request.
- A request speaks as a document only with an Origin and Referer the zone derives from its own record of that document, and carries the cookies the followed Chromium's defaults would send for it (one store; a `Partitioned` cookie is keyed by its top-level site; third-party access follows Chrome's measured default settings), its headers computed for that one request. Whether a forced or tool-composed request may carry credentials at all is the egress policy's credential-state signal. A reply the page's own code reads passes Fetch's CORS check whatever its credentials.
- One renderer process per origin-keyed agent cluster, and two where the person visits it: the visit's and the solver's. State crosses between renderers through the zone as typed messages; synchronous reads across them are suspend points; the cross-origin WindowProxy allowlist is declared beside the members; cross-document messages are emissions carrying the trusted-zone-stamped sender origin and the sender's world.
- Egress is a policy in the trusted zone, configurable per origin, over computed signals (method, credential state, provenance, URL-carried authority, credential lineage, destination, intended invalidity). An undetermined signal is shown as unknown.
- The unconfigured default loads the seed address as a spec-compliant browser would, and the scripts that any path asks for, forced or not; it sends nothing else. A request fires when it is the page's own act on its unforced run: its path not forced, no fork having pinned a value, the asking document itself reached that way. The discriminator is whose act the request is, never what its reply becomes, and a victim's act the tool performs (a click, typing, a drop, a scroll, a close request) is the tool's act.
- A script that a forced path loads is fetched without cookies, and nothing in the page or its address decides whether it is. Any other request on a forced path, a probe or any tool-composed request is recorded with everything computed about it and is sent only where the person widened the origin. A request holding a value with no concrete example never leaves. A forced world's request identical to one the unforced run had answered is served from that answer's record.
- A destructive-path deny list is a floor under the tool's own autonomy only, never over an operator's explicit act. A request the host answers itself, at its own virtual origin (a harness page, a corpus case), reaches no other party: its destination signal says so and egress always allows it, while Fetch's CORS still applies.

## Build and testing

- `node tools/host_build.mjs` builds the three programs and checks what revision each states. No fixture, corpus or gate blocks a push; `tools/publish.mjs`'s own checks over the range are the rest, and GitHub's runs read what landed.
- The main agent owns publishing. A lane builds and tests its own commit in its own worktree with a target directory of its own, never in the shared checkout. A test, scan or measurement runs only where its result can change what is done next, at the least size that shows it, and never twice: what GitHub runs for every landing is not run here.
- The DCHECKs are the gate; corpora exercise code so the asserts can fire. test262 runs with features always on, under forced time travel, and reports engagement and coverage with their denominators, an uncollected test counting as an excluded one. The cases of each crate and the pages of `testing/findings` are for targeted testing.
- Verify on the real thing early: a change to layout, style, the scheduler or the network is read on real sites in the release host before more is built on it, because fixtures and dev builds do not show how a release instance fails (testing/README.md names the command; one fresh profile per case). Real Chrome is the oracle for live verify and for spec-versus-Chromium measurements, never a host.
- Measure work, never wall time; a wall-clock budget is a backstop with a distinct signal. A loaded box corrupts a CPU reading, so quote the load with it.
