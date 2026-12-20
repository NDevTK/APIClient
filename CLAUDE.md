# APIClient — working spec

This file is the spec every agent receives at spawn. It holds RULES only. It carries no status, no incident narrative, no counts, no commit SHAs and no file:line coordinates, because every one of those is true when written and wrong soon after, and a stale line here is read as the standing description of where the work is.

The full history of how these rules were learned — every incident, measurement and retired argument — is preserved verbatim in `docs/claude-record.md`. It is not injected into agents; read it on demand. A comment in the tree that cites `CLAUDE.md §SOME-NAME` names a record in that file: grep it there. When a rule here seems wrong or under-specified for your case, grep the record for your ARTIFACT (the file, subsystem or concept you are touching), not for the principle — the record that names your exact artifact is the one worth reading.

This file has a size budget enforced by `engine/mdgate.mjs`. A new lesson goes in as one rule sentence in the right section; its incident goes in the commit message or at the code site it is about. If a rule cannot be stated in a few sentences, the code should probably assert it instead.

## The project

A spec-compliant concolic web browser. It loads a seed address as a browser would, complies with the specs, solves by execution and runs nothing to completion; the host that supplies the seed is undecided, so nothing may assume one. Run a page's UNMODIFIED bundle on a patched QuickJS (with Lexbor as the DOM) under forced multi-path execution, and produce two views from one run: the app's API surface (including interesting UNUSED endpoints with computed example keys and values), and XSS/security verdicts proven by firing. The ideal is to learn the logged-in API surface while logged out, because SPAs ship the same bundle to everyone.

Every change must satisfy two viewpoints at once:
1. A Chromium/Blink engineer: one problem per file, offensive programming, Web IDL, established engine tooling and names.
2. A solver engineer: no bounds, BFS time travel, per-flow isolated state that still models shared and interprocedural code, solving example values, XSS payloads and conditionally-loaded JS.

## Disposition

- Best long-term design over speed, caution, passing tests and existing code. Never paper over a problem. Land at least one concrete diff per turn; a probe that localises a trap, or a verified narrowing, counts. Context length never stops the work: a lane whose context is long hands back at a clean commit with a handoff file, and a fresh lane continues from the file and the tree.
- Biggest mechanism change first. A task's size is never a reason to defer. The bigger the goal, the smaller the first concrete diff — decompose and land the first member this turn. The biggest change names the goal; subproblem order names the diff.
- Capability work is ordered by how much of the web uses it, measured: Chrome's use counters (feature and CSS popularity, stated with their fetch date) rank the features they count, a feature no counter measures ranks unknown rather than zero, and a real-site run's crash table ranks the defects it reaches inside features already built; adjacency to the last diff is no reason. Usage picks which component is built next, never how much of it: a component is built to its whole spec algorithm, its corpus (WPT, test262) is the completeness oracle, and a crash table cannot see a stub, because a shape-only answer crashes nothing.
- Regressions are acceptable and expected when replacing the wrong system. Never revert a correct fix to dodge one. No bulk sweeps.
- A superseded system is deleted in the same diff — never kept as a fallback, safety net or `if`. The new system stands alone and crashes where incomplete.
- Fix the root. Make an impossible state impossible, then delete the now-dead workaround. Do subproblems in order; never jump ahead of a subproblem.
- Comments are not follow-ups: if code is wrong now, it crashes (DCHECK/DFAIL) or it gets built. The one exception is a NAMED RESIDUAL — code that is correct but narrower than the spec — stated at the site with three clauses: what is not covered, what the next diff builds, and how its absence would show (an observation, never a specific instance). A residual is retired, and marked met, in the same commit that builds its thing.
- A heuristic is any choice the spec does not compute: where the scheduler explores and how it weighs value, which facts associate with an API record, whether a sighting is a new record or an existing one, and how records are grouped or ordered. It is adopted only on evidence from real sites or on the user's own judgment, given directly as the filters they set (or votes on which areas interest them) and never inferred into a model, and its evidence is named where it is defined; a fixture shows a heuristic works as built, never that it is right, and a constant fitted to fixtures is a placeholder, not a value.
- Push back. Agreeing because something was asserted — by the user, a lane, a coordinator or the existing code — rather than because it is spec-true is a design failure. Prove disagreements against the spec or the code.
- Deleting non-perfect code, riskiest first, is valued. Dead-code removal alone shows nothing.
- A legacy path not designed for suspend/resume is an unbuilt capability: convert it so the old body is deleted and the C entry becomes a DFAIL naming the route to fix. Never invent a counter or report that keeps a suite green while the old path runs.
- Avoid the word "genuinely".

## Shared checkout: git and process safety

Several agents share one working tree, one index and one machine. These rules are absolute.

- Banned: `git reset --hard`, `git checkout -- <paths>`, `git stash`, `git clean`, a private index (`GIT_INDEX_FILE`), `git add -A`, `git add .`. They destroy or sweep other agents' uncommitted work with no record.
- Never compose a read and a write of one file in one expression (`open(p,"w").write(open(p).read()…)`, or a redirect onto its own source): it truncates before reading. Read fully into a variable, then write. Restore a tracked file with `git show HEAD:<path> > <path>`.
- Stage and commit as one uninterrupted operation, and stage only your own hunks: `git diff -- <files> | git apply --cached -`, choosing hunks by content, never by position. The commit is bare: no `-q` (it prints no SHA) and no pathspec (it re-reads the working tree). Use `git commit -F <message-file>` with a lane-named message file. If the commit fails, retry immediately with nothing in between.
- Publishing (pushing, the ancestry rule, branch cleanup), post-push testing, the gate suite and the standing census are the coordinator's, in `docs/coordination.md`.
- Take the SHA from `git commit`'s own output, capture it once, never re-derive it, never use `HEAD` for it. Then read it back with `git show --stat <sha>` and compare the counts against what you staged.
- Before believing any file, diff or count, establish the checkout's relationship to `origin/main` (`git rev-list --left-right --count origin/main...HEAD`); behind and ahead take opposite bases. Read tree claims at `origin/main` (`git show origin/main:<path>`).
- When the stop hook reports uncommitted changes, attribute them by content to the agents that own them. Commit only your own; report the rest. Never commit a live lane's in-flight work.
- Name every scratch file and snapshot after the lane and revision, never after its role. Verify a commit from git, not from a scratch file.
- An untracked `.c` under `engine/host/` is compiled. Put scratch copies in the scratchpad.
- Address processes by PID, never by `pkill -f`/`pgrep -f` pattern. Attribute a process by its parent chain. Gate any destructive step on a check's exit status (`if check; then destroy; fi`), never `check; destroy`. Probe liveness by PID, not by output side effects.
- A backgrounded job's completion notice is about its wrapper. Wait on the PID, then read the job's own artifact and terminal line. A pipeline's status is its last stage's. A turn must not end with a backgrounded process as its only outstanding item.
- A lane commits work in progress early in its own worktree; work that lives only in a process or an uncommitted file is lost when the container restarts.
- After any rejected or interrupted tool call, verify what the tree actually contains before claiming anything about it.
- Writable disk is a per-session allowance; on ENOSPC delete large stale artifacts (dead snapshots are found by marker and liveness, not by name).

## Claims, evidence and measurement

Most wasted work in this project came from believing something that had stopped being true, or had never been checked. These rules apply to your own findings as much as anyone else's.

- This file states what the engine must do, never what the tree does. A rule the tree does not yet satisfy is a named residual at the site that would satisfy it, `engine/residuals.mjs` lists them, and a brief takes the tree's state from that list and the code, never from a sentence here.
- A claim about this tree is checked before it is acted on and re-checked before it is relayed: grep the entry a crash, comment, residual, brief or summary names, at `origin/main`. A DFAIL stays right about the spec and goes wrong about the tree. A name in a summary is the coordinate most likely to be invented.
- A relayed finding says where to look, never what is there. When briefing, state how each claim was obtained — fetched, grepped at a named revision, measured with a stated command, or inferred — and paste predicates and commands rather than paraphrasing them. When a lane refutes its brief, that is the mechanism working; record the correction where the claim was made.
- A remedy clause ("what to build") is a hypothesis; the spec half beside it is evidence. Before obeying a clause, read the callers of the site it names, fetch the section it cites, and check the population it assumes.
- A section number or title is fetched before it is written or relayed, including in a checklist. A quotation is pasted from fetched bytes: fetch with `curl` and read the file. WebFetch and WebSearch return a model's summary, which is a claim to check, never a source. Verify against the edition the corpus records as its base. Levelled standards renumber; cite the level.
- A count names its unit and the command that produced it. Count constructs, not names (`DFAIL\(` not `DFAIL`); count occurrences (`grep -o | wc -l`) where lines are long; run prose greps with `-i`; use fixed-string search for literals with regex metacharacters; read the exit status (2 means the pattern was refused). State a sweep's result as a floor, name what it could not see, and prefer a runtime invariant over a textual sweep.
- An empty search result suggests a mis-addressed question first: grep the symbol with no path. `git grep` does not descend into gitlinks. Function-pointer tables, registries and macros do not spell the callee at the use.
- A negative probe needs an armed positive control and an invented negative control, run together, in the artifact the claim is about (a built binary shows what compiled; a log shows what fired).
- Read a counter's accessor before quoting it. A gauge and a lifetime counter cannot be summed or differenced together; a rate is a difference between samples, not a quotient of totals; a high-water mark plateaus like a ceiling. Read a series in file order, take the terminal census, sort numerically, and say which census you read.
- An absent value and a zero are different facts. A zero has several readings; count the arms that can produce it, including a callee's failure arm, and name which reading the evidence picks. Rows behind one gate are one reading, not several.
- A conservation identity holds within one sample. Check enumerations against the total printed beside them.
- A prediction states its reachability witness and the artifact it is read from. An absent crash is not a correct value; an unreached site leaves a prediction unscored, not confirmed. Score predictions by the construct's identity, not its line number. A stage that declares itself one interleaving is not a verdict about the revision.
- One live run is not a measurement. Live sites vary and real runs are bimodal; compare a crash's identity, a within-sample identity, or a count that cannot be true — never totals across runs whose terminal events or job counts differ. A fixture's workload proportions describe the fixture, not real pages.
- A gate, scan or build runs from a frozen snapshot at an explicit SHA (`engine/frozen_snapshot.sh`), and its result is quoted with that revision. Read an artifact's stamp, build mode and distance from the tip before trusting what it says about a revision.
- Read a run's whole log the first time; search the body for a refusal before theorising about a surprising number. A finding total is read beside its judged/verified denominator.
- A log is not final until its writer has exited; a final log can still be truncated or the output of a different mode. Check the terminal verdict and your own invocation.
- Retracting a method means re-running everything that method concluded.
- Your own measurement goes stale the moment someone fixes what it found. Re-derive it before relaying it.

## Comments

A comment is read by every agent that opens the file, so its cost is paid on every read. Write it for the next engineer changing the code, as a Chromium engineer would.

- A comment describes the code as it is now: what it implements (cite the spec section with its title), the invariant it relies on or establishes, ownership of what it takes and returns, and the reason for a choice a reader would otherwise undo. Present tense, ordinary sentence case.
- History is not a comment. Incidents, measurements, run results, counts, "this used to…", retired designs, refutations, who found what, and arguments with a previous reader go in the commit message (where `git log -L` and `git blame` find them) or in `docs/claude-record.md`. When a fix retires an argument, delete the argument; the commit records it.
- A header entry is the contract in a few lines: what the function does, preconditions (which it asserts), what it owns, and the spec step. Design rationale goes once, at the definition, briefly.
- Keep blocks short. A block longer than the code it describes is a defect; `engine/commentgate.mjs` refuses a new or grown block over its line limit, and `engine/publish.mjs` runs it on every publish. If a block cannot be short, the fact it states probably belongs in an assert or in a smaller function.
- No emphasis by capital letters and no `CLAUDE.md §` references in code. State the rule's content in a clause, or nothing.
- A DCHECK message names the violated invariant and, for a missing capability, what to build — one or two sentences.
- When rewriting comments, keep every fact a reader needs to change the code correctly; compress the prose around it. A comment-only diff is published with `--prose` so `engine/prosediff.mjs` proves the program did not change.

## Offensive programming — `engine/host/check.h`

- Every dev-build crash is correct. It is either an unexpected state, to be made impossible at the root, or a missing feature, to be built. Never caught, swallowed, clamped or defaulted past. A page's own uncaught throw aborting boot is intentional.
- `DCHECK(cond,msg)`/`DFAIL(msg)`: dev-only invariants about this codebase's own logic; side-effect-free; a DCHECK is compiled out in release, and a DFAIL in release records its site as reached and continues on its release arm. `CHECK`/`CHECK_FAIL`: always fatal, for OOM, physical floors, security boundaries and data integrity. When a diff makes a DCHECKed pointer load-bearing in release, promote the guard.
- Assert every invariant eagerly at its origin. Too few asserts is the failure.
- Assert only on values this codebase computed. Bytes a page, server or attacker supplied are input: refuse them with the spec's error, never assert on them. In the @S half the analysed page's own output is input.
- An assert must be able to fail: name both operands, and place it where both are in scope. A message conceding the state is legitimate is evidence the assert is wrong. Two seams over one primitive that disagree about an assert: the silent one is usually right.
- A shared helper reports its own line for every caller, so pass the caller's `__FILE__`/`__LINE__` to the check; invariants over transitions are macros expanded at each site.
- A consumer never defaults a producer's field (`|| 0`, `?? d`, `?.`, `catch {}`). DCHECK its presence and shape. A name read somewhere and written nowhere is a broken contract. When reviving a dead path, check what it would write.
- A predicate answering two questions is decided by the stricter one; split it into two predicates over one fact. A constant indexing two namespaces is two questions.
- A `default:` arm over a value this codebase enumerates is a guard, not work.
- An invariant over a gated operation counts the ask, not the outcome.
- Asserts must not rely on a structural property both populations share; record the act instead.
- A result states the engine gaps its page reached: every DFAIL site a release run crossed, by the construct's file and message, beside the surface and the findings, so an analysis that crossed unbuilt code is never read as complete. The count is a debt shown to the reader, never a reason to leave a gap unbuilt.
- The release arm beneath a DFAIL is a shipped path: design release arms of one algorithm together, and have the downstream half guard its own precondition.

## Architecture — the C engine is the browser

- Lexbor (DOM) and QuickJS (JS) in C own all semantics: parsing, execution, the forced-exec scheduler, endpoint/@S detection, document identity, frontier logic. Components are isolated per document and flow (COW).
- The host is native, its UI included, and its own code is Rust: it handles untrusted input (replies, cookies, URLs, every request an engine instance makes) outside any sandbox, so by Chromium's Rule of 2 it must not also be memory-unsafe. The engine stays C inside its sandbox, and no engine code moves to Rust, so its time travel keeps one memory model. New host code is Rust; host C is only an established library a stated requirement forces or the project's own layout, paint and rasterizer, bound through FFI, and C that parses untrusted bytes runs behind a sandbox, which is an OS-sandboxed process (on Linux seccomp-bpf and Landlock, the platform's equivalent elsewhere) with WASM an added wall where a rule names it, and the host splits work into as many such processes as isolation asks: the network stack runs in a sandboxed network process that only the zone drives, handed one fully computed request and returning the reply's raw bytes. The trusted zone never decodes an untrusted complex format (image, font, HTML, CSS); a sandbox decodes it and hands checked pixels the Rust compositor composites. Offensive programming maps directly: `debug_assert!` is DCHECK, `assert!` and a panic are CHECK, and no error is swallowed. Host state a flow reads or writes is part of its recipe and its snapshot, so time travel reaches the whole product. Its platform layer, process layout and UI are in `docs/spec/host.md`.
- Every host↔engine edge (the ABI in `qjs_abi.h`) is a typed contract that both sides assert.
- The host's network stack is its own Rust, ported from the followed Chromium, and its sends are indistinguishable on the wire from that Chromium version's; its rules are in `docs/spec/network-stack.md`.
- The world the person sees is served apart from solving, by its own instance or thread, so no solving schedule delays its frames or input; the scheduler's one currency stays work, and the person's world is never ranked against solving flows. Each engine instance runs in an OS-sandboxed process as a second wall behind the WASM sandbox.
- A deprecated host stays runnable as the real-site measurement vehicle until its replacement runs the same seeds, and is deleted then.
- Use established browser and engine names and tools: Chromium's DCHECK/CHECK, QuickJS's dump infrastructure (`JS_DumpValue`, `JS_DumpGCObject`, `JS_DUMP_*`), gdb, targeted ASan. No printf probes. Score sanitizer runs on `ERROR:` with no tool name (LeakSanitizer writes its own prefix).
- `engine/qjs` (grown from QuickJS-ng) and `engine/lexbor` (grown from Lexbor) are this project's own code, tracked as ordinary content, restructured freely into what forced execution needs and not kept syncable with upstream; every gate and rule that applies to `engine/host` applies to them. The host/scheduler lives outside both in `engine/host`.
- Write the project's own code (a port of what Chromium runs, or the spec's algorithm): owning it gives the control and the understanding that time travel and Chrome-identical networking need. A library is used only as it is and only where that has no downside, with the reason at the site; one that would need a fork or customizing to fit a rule here is written as our own code instead, and a common task is no reason for a dependency. The license of every work the tree is written from or carries is kept in `THIRD_PARTY_LICENSES.md`, in the diff that first draws on it, and never as a file header.

## Browser half — follow the spec, build like a browser

- Every semantic traces to a spec section, implemented as a component named like a real browser's, with a DCHECK on the spec invariant. A citation carries its section number and its title (`HTML §13.2.5.43 comment start state`), verified against fetched text. Run `engine/citegen.mjs` on what you write.
- A citation is owed to the document the standard's editors maintain (the Editor's Draft or living standard; a Recommendation only where editors have stopped). A sub-step number is written only where the step holds one list; count list items with depth tracked.
- Spec order and narrow edge behaviour are the spec: event loop ordering, insertion modes, script order, percent-encode sets, and the rest. Most "solver gaps" are the browser behaving slightly wrong.
- Where the editors' text and shipping Chromium differ in what a page can observe, the engine follows Chromium: the difference is measured in real Chrome with its version, and the site cites the spec step and the measurement together. An unmeasured difference follows the spec.
- A per-realm fact is answered per realm: per-realm class protos built eagerly at realm creation through one list every realm uses. Never a module static.
- No stubs. A shape-only object or a bare opaque where the spec computes a value is a gap; an unbuilt API is honestly absent. Before installing an interface, check how real bundles feature-detect it: a partial install can flip a guard true and abandon a working fallback, so land the smallest diff that makes the guard's true branch survivable.
- Web IDL is a gap auditor (`engine/idlgen.mjs`), not a stub generator. Extended attributes modify an algorithm rather than replace it. Prefer an existing corpus (WPT, test262) as the oracle over a new auditor, but read its assertions.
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
- A string question over an unknown (a regexp test, a prefix, a length, a parse) is answered by the unknown's string domain, an automaton the engine builds in C from the real operation (the regexp the page compiled, the literal it compared), which proposes an example for each arm at the unknown's source; the real operation then runs on that example and decides the arm. The domain proposes and execution disposes: shared state, a function's side effects and every ECMA step remain the executed program's, and the domain is never a summary of a function or a substitute for running it.
- Encoding builtins (JSON, URI, base64, escape) run the real codec; a builtin that can throw forks success and throw arms.
- Learning from replies is the point: consumed replies are always fetched and JS bodies executed. Safety lives in the trusted zone's egress policy (Security), never in the engine.

## Scheduler — BFS and time travel

- Every code flow, at any depth, is suspend/resumable; nothing is driven to completion. A flow is a path isolated by its COW delta and captured as a snapshot.
- Engine passes over page-grown input (parse, compile, GC, regexp, codecs, Lexbor, layout) are state machines too: each yields at the work quantum, and its state parks and resumes hot or cold across sessions. Run-to-completion code cannot be scheduled, and a built-in written in JavaScript is a shim; every built-in is C inside the sandbox.
- No bounds: no depth, step, time, run, memory, recursion or no-progress cap, watchdog, seen-set or fixpoint. Only emitted output proves a flow done. A rest granularity is a scheduler-owned policy at the unit the spec names, never a bound.
- The scheduler's one currency is engine work: retired opcodes plus host work (parse, decode, layout, codecs) charged in the opcode unit by its input. It is a function of the flow's path, identical on every host and across a resume, so cost, aging, service, rest granularity and the quantum are all work. Solver bookkeeping (constraint, decision and act lookups, a context switch's delta install) is not work, since a switch's cost depends on which flow ran before; so each such operation answers in time sublinear in the path's length and amortized over its steps, and a structure that grows superlinearly with depth is a defect. Time is read only to hand the thread back to the host, never to account, rank or assert.
- Each instance's flows keep their own work clocks. A record or operation crossing instances carries the asker's clock as its due point and enters the receiver's race with its own timers and replies the way an owed reply does; a receiver already past that point answers on a timeline re-executed up to it, a fork placed by the existing placement mechanism. No instance's clock waits on another's.
- How flows and documents are ordered, what value is, the frontier, and how acts and jobs become flows are in `docs/spec/scheduler.md`; the current policies are in `docs/scheduler-policy.md`.

## Area rules — `docs/spec/`

These hold rules that bind one area. Before changing code in an area, read its file; a brief names the files its work touches.
- `docs/spec/state-isolation.md`: the per-flow COW delta, what is captured and how a flow is torn down.
- `docs/spec/c-stack.md`: trampolining, step machines and call-site-resolved builtins.
- `docs/spec/time-travel-resume.md`: snapshots, recipes, parks, the cold tier and cross-build resume.
- `docs/spec/at-s-poc.md`: constructing and proving a PoC by firing it.
- `docs/spec/attacker-sources.md`: what the attacker sets, delivery through a source's transform, provenance and discovery.
- `docs/spec/tool-output.md`: the record classes and what every record states.
- `docs/spec/scheduler.md`: flow and document ordering, value, the frontier, acts and jobs.
- `docs/spec/network-stack.md`: the host's network stack.
- `docs/spec/host.md`: the host's platform layer, process layout and UI.
- `docs/coordination.md`: publishing, post-push testing, the gate suite and the census (the coordinator's).
- `docs/scheduler-policy.md`: the current Level 1 and Level 2 policies.

## Security → SECURITY.md

- Security- and risk-sensitive logic (egress, authorization, isolation, provenance and mark grading) has no unnecessary special cases. Every act that reaches another party's state — a fetch, a navigation, a postMessage, a cross-agent operation — is judged by one rule over the same signals, and a new kind of act maps onto the existing signals rather than gaining an arm. A distinction earns its own branch only when it changes a computed signal (whose act it is, what it may reach, what it carries), and that reason is stated at the branch; a special case is a second copy of the rule, and the two drift.
- Authorization keys on identities the host stamps from its own record of each document and instance; nothing an engine states about itself authorizes anything. The page and every engine instance are untrusted: an instance has an opaque origin and no ambient authority. What an engine states is bounded by its own instance: a dishonest engine gets the permissions of the least restrictive document in that instance and never anything another instance's records grant. Every network decision is made in the trusted zone and the send leaves from the zone's own sandboxed network process, which no engine instance reaches, so the zone that decides a send owns its reply. A request speaks as a document only with an Origin and Referer the zone derives from its own record of that document, carries the cookies the followed Chromium's defaults would send for it (one store; a `Partitioned` cookie is keyed by its top-level site, and third-party access follows Chrome's default settings, measured), while whether a forced or tool-composed request may carry credentials at all is the egress policy's credential-state signal, and has its headers computed for that one request; the host never changes another party's request. A reply the page's own code reads passes Fetch's CORS check whatever its credentials.
- One WASM instance per origin-keyed agent cluster. Cross-instance state crosses as serialized, typed text; synchronous cross-instance reads are suspend points; the cross-origin WindowProxy allowlist is declared beside the members; cross-document messages are emissions carrying the trusted-zone-stamped sender origin and the sender's world.
- Egress is a policy in the trusted zone, configurable per origin, over computed signals (method, credential state, provenance, URL-carried authority, credential lineage, destination, intended invalidity). An undetermined signal is shown as unknown. The unconfigured default loads the seed address as a spec-compliant browser would and sends nothing else: a request fires when it is the page's own act on its unforced run — its path not forced, no fork having pinned a value, the asking document itself reached that way — whatever kind of act it is (a program or subresource load, a fetch, a navigation, a new navigable or a postMessage are one rule, never special-cased). A request on a forced path, a probe or any tool-composed request is recorded with everything computed about it and is sent only where the person widened the origin; a request holding a value with no concrete example never leaves; and a forced world's request identical to one the unforced run had answered is served from that answer's record. The discriminator is whose act the request is, never what its reply becomes; a victim's act the tool performs (a click, typing, a drop, a scroll, a close request) is the tool's act. A destructive-path deny list is a floor under the tool's own autonomy only, never over an operator's explicit act. A request the host answers itself (a resource it hosts at its own virtual origin, such as a harness page or a corpus case, so no local server is needed) reaches no other party: its destination signal says so and egress always allows it, while Fetch's CORS still applies between that origin and the requester.

## Build and testing

- `node engine/build.mjs` is a compile: it resolves the revision, compiles, links, stamps and installs. No fixture, corpus or gate blocks a push. A range is compiled before it is pushed only when it touches a file that main changed since the range's base; `engine/publish.mjs`'s own checks over the range are the rest.
- The main agent owns publishing and every build in the shared checkout; a newer build supersedes an older one (stop the old one by PID). A lane may build its own commit in a lane-named frozen snapshot (`engine/frozen_snapshot.sh <sha> <lane> node engine/build.mjs`) and drive the native fixture or another built artifact against it with a bounded command; it never builds in the shared checkout and never runs the gate suite. A lane reports the snapshot revision every reading came from.
- A snapshot run holds a build slot: `engine/frozen_snapshot.sh` grants lanes one fewer than the cores and keeps one for the coordinator, so builds queue instead of contending. A lane never works around the queue, and the coordinator starts no new lane while the oldest queued build has waited longer than one build takes.
- The DCHECKs are the gate; corpora exercise code so the asserts can fire. test262 runs with features always on, under forced time travel, and reports engagement and coverage with their denominators. Uncollected or uncheckout-ed tests are excluded tests. Use `test_forced.c` for targeted testing. Delete one-off regression tests after use.
- Verify on the real thing only when ready: the shipped host's run of a seed address, one fresh profile per case (testing/README.md names the current command). Real Chrome is the oracle for live verify and for spec-versus-Chromium measurements, never a host. Read what the shipped path writes, not harness prints.
- Measure work; CPU only prices work on a host, and wall time never measures; a wall-clock budget is a backstop with a distinct signal. A loaded box (including the build's own load and finished agents' leftover processes) corrupts measurements; quote load with them and do not start a load under a lane you told to measure.
