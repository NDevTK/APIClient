#ifndef ENGINE_HOST_FIXTURE_COLD_H
#define ENGINE_HOST_FIXTURE_COLD_H

/* THE CROSS-SESSION ROUND TRIP'S DOCUMENT — the third, a document with no peer in it. Both documents above open
 * child navigables (§7.4 `open()`, the cross-origin popup, the iframe loads), and a residue holding a peer's
 * segments crosses them as 'w' records (solver/cold.h); that park is exercised against a real second instance by
 * engine/route.mjs. This one keeps the single-instance round trip about the recipe grammar alone.
 *
 * WHAT IT HAS TO CARRY IS THE RECIPE GRAMMAR — one statement per record kind — because a residue made of one
 * kind proves nothing about the arms that read the others, and until this document existed the only residue any
 * process in this tree had ever produced was a single `f-,<val>`: a park taken before the first pick, one
 * unstarted boot flow standing on nothing (engine/solvergate.mjs's `park` schedule). Every other arm of
 * cold_resume — the segment rebuild, the hex decode, the sink-class re-bind, the probe address — had never run.
 *   - A CONCOLIC BRANCH (`cfg.admin`), so flows stand on FROZEN DECISION SEGMENTS: the park then writes 's'
 *     records and the ordinals that name them, and the resume walks a chain instead of a stub.
 *   - A LOOP, so the flows are PREEMPTED mid-body on their back-edges and the recorded path is one that was
 *     suspended and rebuilt many times before it was written down.
 *   - AN @S SINK (`eval`), so solve.c seeds candidate sessions and the park writes 'c' records. They are the
 *     only records that carry ATTACKER TEXT, so they are the only path through park_hex/park_unhex, and their
 *     sink class is the only field that crosses the tier by NAME and has to be re-bound to a live pointer.
 *   - AN ENDPOINT, which is what makes this origin enter the endpoint surface at all.
 *
 * WHAT IT DOES NOT PRODUCE is one kind and no longer two. A 'd' record is an engine-seeded discovery probe and
 * active discovery is the trusted zone's, so that arm cannot run at all. 'f' and 'c' now arrive TOGETHER, which
 * is a correction of what stood here: candidates used to be seeded only where the frontier had drained, so a 'c'
 * record implied there was no exploration flow left to write an 'f' for. They are seeded at the PICK now (a
 * candidate is a work item the moment its sink exists — engine.c), so the moment this host parks at holds both
 * the arms still exploring and the candidates verifying, and the residue is 's' + 'f' + 'c'.
 * It is deliberately SMALL in every other respect: one fork and a six-iteration loop, so the document drains in
 * a second session rather than becoming a frontier this fixture cannot finish measuring. */
static const char HTML_COLD[] =
    "<!doctype html><html><body>"
    /* The WebAssembly memory and store and the Map below are minted here, before the fork, so both arms share
       them. */
    "<script>var cfg = { admin: state.admin }; var wmem = wasmMemoryNew(1); wasmMemoryStore(wmem, 300, 7);"
    " var wst = wasmStoreNew(); wasmStoreOp(wst, 'tset', 1, 4); var cmap = new Map([['k', 1], ['d', 2]]);</script>"
    "<script>"
    "var acc = 0; for (var i = 0; i < 6; i++) { acc += i; }"                       /* back-edges: a preempt mid-body, so a parked flow is FRAMED */
    "if (cfg.admin) { fetch('/api/cold/admin?a=' + acc); }"                        /* the fork: two arms, two decision chains, and an endpoint per arm */
    " else { fetch('/api/cold/public?a=' + acc); }"
    "eval(\"'\" + state.code + \"'\");"                                            /* the @S sink: candidate sessions, hence 'c' records */
    "eval(\"'\" + new URLSearchParams(location.search).get('ck') + \"'\");"       /* a keyed root: its 'c' records re-declare the row */
    /* Code the page shipped and never called: a resume re-runs the document, which never calls it, so it is what
       makes the park write an 'o' record and the resume rebuild a drive from one. Its body holds four parts:
         - a loop, so a parked drive is preempted on a back-edge and has a live frame;
         - a branch on its own unknown argument, so several flows carry one locator and the resume hands one
           body back to all of them, not to the first;
         - a nested function nothing calls, which is no orphan until this body runs (quickjs's take), and keeps
           the orphan set non-empty across the park moment;
         - an @S sink in that nested body over a member no other sink reads: a candidate is done at its own
           write, so the sinks above are gone before any drive exists, and this search opens only once a drive
           of the nested body stands, so its candidates stand deep while the moment's other conjuncts hold. */
    "function coldOrphan(q) {"
      "var s = 0; for (var j = 0; j < 4; j++) { s += j; }"
      "function coldOrphanInner(r) { fetch('/api/cold/orphan2?r=' + r + '&s=' + s); eval(\"'\" + state.note + \"'\"); }"
      "if (q) { fetch('/api/cold/orphanA?s=' + s); } else { fetch('/api/cold/orphanB?s=' + s); }"
    "}"
    "</script>"
    TF_CANVAS_INK
    /* §State-isolation's PER-FLOW COW DELTA, ASKED ABOUT AN EDGE THE DELTA CANNOT SEE — AND THE CAPTURE
       NOW LEARNS THAT EDGE. A reader who meets `/api/nwiso/t-sees-f` or `/api/nwiso/f-sees-t` has met a
       REGRESSION and not the state this statement was landed in: core/dom/node.c's `node_wrap` mints a
       node's wrapper inside a `JS_SetFlowGen` baseline bracket, so the ONE entry the identity map holds per
       node is shared state whose writes the delta captures, and the two `nwiso-*` rows in the probe table
       assert the absence of both paths.

       IT WAS APPENDED TO `HTML` FIRST AND WAS NEVER REACHED THERE. Recorded rather than moved silently,
       because placement is the half of this probe that is easy to get wrong twice. MEASURED at 7c2d6dd4,
       frozen snapshot, native, writer confirmed exited by PID before the log was read: `/api/nwiso/reach`
       **0** and no nwiso path of any kind, terminal event CPU BUDGET SPENT — against a positive control of
       237 log lines matching `api/` and a negative control of 0, with the strings present in the built
       binary and `api/cold/admin` answering 1 there. So the statement compiled, existed, and the run
       stopped short of it. That is this row's own FIRST table entry — UNSCORED, and emphatically not a
       clean result — and the reachability witness is the only reason it was read that way rather than as
       isolation holding, which is the prediction-of-an-absence §Testing says a path nobody took satisfies
       identically to a correct fix.

       WHY THIS DOCUMENT RATHER THAN AN EARLIER LINE OF AN EXPLORING DOCUMENT. Moving it UP one is an INSERTION, and the
       append-only rule the module, crypto and operand-shape statements each state forbids precisely that:
       that document is ONE LINE, so a `@WHY` frame's COLUMN is the only coordinate a reader has into it and
       an insertion silently re-points every column after it. This document is the one the fixture already
       builds TO DRAIN — its own banner calls it "deliberately SMALL in every other respect: one fork and a
       six-iteration loop, so the document drains in a second session" — and engine/build.mjs drives it
       TWICE per native build, as session ONE (`--cold-park`) and session TWO (`--cold-resume`), on the host
       whose slice is CPU-denominated. A resume RE-RUNS the document, so this statement is reached whichever
       session arrives first, and `/api/nwiso/reach` says which.

       WHY IT BRANCHES ON `cfg.admin`, WHICH IS THE ONE CHANGE THE MOVE REQUIRED. `decide_arm` asks
       `concolic_branch_decided` above the replay and above the fork, so every `if (cfg.admin)` in one
       document composes the same branch key: the FIRST forks and every later one is REFINED inside the arm
       that already exists. This statement therefore adds NO fork, and this document's stated shape — one
       fork — is preserved rather than doubled, which its banner asks for by name. It also means both arms
       exist BEFORE this statement runs, which is exactly what the order argument below needs.

       WHAT IT ASSERTS. `cow_capture_hook`'s whole gate is `JS_ObjFlowGen(obj) > d->fork_gen`, so the capture
       decision is made on the AGE OF THE OBJECT BEING WRITTEN and never on who can reach it. That gate is
       SOUND for an ordinary object, by an induction `HTML_ISOLATION`'s weak-collection paragraph states as "each arm
       mints its own": a sibling can reach a post-fork object X only through some O that existed at the fork,
       O is old, so the write O->X IS captured and reverts — and X goes unreachable in the same instant its
       own uncaptured slots survive.

       THE DEFECT SHAPE, WHICH IS WHAT OUTLIVES THIS ROW. An edge from shared state to a JS object that is
       held in a C IDENTITY TABLE rather than in a JS slot presents no property write for a hook to see, so
       the induction's "O->X is captured" step has no capture in it and the conclusion does not follow.
       `node_wrap`'s map is such a table: ONE wrapper per node, minted by whichever arm reaches the node
       first and handed to every arm after, declared through `agent_state_ptr` as AGENT-lifetime state and
       released only by `node_wrap_forget` when the NODE dies. Its own DCHECK names two objects for one node
       as the error it exists to prevent; one object across two worlds is what that costs here.

       WHY THE WRAPPER IS MINTED MID-FLOW, WHICH IS THE WHOLE OF THE ORDER CONSTRAINT AND WHICH SURVIVES THE
       REPAIR RATHER THAN RETIRING WITH IT. `node_wrap_peek` exists so the PARSER never mints — its own banner
       says minting there would put a wrapper in the identity map for every node in the page — so a baseline
       element's wrapper is minted MID-FLOW by whatever member body asks first, and `getElementById` answers
       through `node_wrap`. `cow_delta_fork` sets BOTH deltas' fork_gen to the live generation and only THEN
       bumps it, so a wrapper minted after the fork WOULD be strictly younger than both arms' threshold and
       every expando written on it skipped by both — which is exactly what `node_wrap`'s baseline bracket now
       prevents, and which this row is the regression detector for. A `getElementById` hoisted above the fork
       would mint at the PRE-fork generation, so the AGE TEST ALONE would capture the write and revert it, and
       this row would read CLEAN with the bracket deleted — proving nothing, which is worse than unscored
       because it looks like an answer. THIS DOCUMENT MAKES THAT CHECKABLE BY READING RATHER
       THAN BY SURVEY, which is the second reason the row is here and not in a larger exploring document: it is short enough to
       read whole, it performs NO element access anywhere above this line — no `getElementById`, no
       `querySelector`, no collection — and `id=nwisoel` is named by nothing else in this fixture. Insertion
       -time custom-element candidacy is safe by construction: it asks `node_wrap_peek` and answers no for a
       hyphenless tag. The `<span>` this adds counts against nothing: §Testing's shared page-ink declaration
       records that `HTML_MIN`, `HTML_COLD` and `HTML_POPOVER` "read no collection and count no elements at
       all", and no probe in any document counts `body`'s children.

       HOW ITS ABSENCE WOULD SHOW, as an observation rather than as an instance: an arm reads back an expando
       it never wrote, on a platform object it did not create, in a world no statement ever assigned it in —
       so a page keeping per-request state on a DOM element is handed another world's value, and every @H
       example downstream of that read is a fact about a session this flow was never in.

       THE PAYLOAD IS A CONSTANT ADDRESS AND NOT A COMPOSED ONE, which is a requirement rather than a style:
       a witness built out of the leaked value could itself be UNKNOWN in precisely the runs where the engine
       is doing its job, the request would never be issued, and that silence would read identically to the
       path not being taken. Both arms therefore choose between two string LITERALS, and the answer is WHICH
       address appears.

       THE REACHABILITY WITNESS IS `/api/nwiso/reach`, emitted unconditionally and TOUCHING NO ELEMENT for
       the order reason above. It is what separates four states a single clean reading would merge, and it is
       read BEFORE any verdict here. ABSENT: this statement never ran and this row says nothing whatever.
       Present with records from ONE family only (`t-` or `f-`, not both): only one arm reached this
       statement, and the claim is UNSCORED rather than clean — a leak is visible only to the arm that runs
       SECOND, because the first to arrive always reads undefined. Present with BOTH families: the claim is
       SCORED, AND THE VERDICT IS THE PRESENCE OF ANY `-sees-` PATH, NEVER A COUNT OF RECORDS — with more
       than two flows a LATER same-family arrival can emit `-sees-` too and all four arm paths appear, and an
       endpoint's identity carries its path and its provenance, so each path is ONE record however many flows
       fetch it. Present with NEITHER family: `getElementById` answered null and the assignment threw, which
       is a fact about this fixture's markup and not about isolation. IT IS ANSWERABLE IN A RUN WHOSE `jobs
       run` IS 0: nothing here sits behind an await, and an endpoint record is emitted BEFORE the park, so a
       fire-and-forget `fetch` emits whatever becomes of its reply.

       THERE WAS DELIBERATELY NO ROW IN `probes` UNTIL THE CAPTURE LANDED, AND THAT DECISION IS RECORDED
       HERE because it is the reason the two rows that exist now have the shape they have. A row landed ahead
       of the repair would have been RED ON EVERY RUN, which is §A-VERDICT-THAT-IS-RED-ON-EVERY-RUN's
       furniture — for the same
       reason, and worse here because a red row in that table is read by every lane that builds. So both rows
       arrived in the SAME commit as the capture that closes the edge, and each reads the ABSENCE of a
       `-sees-` path from `endpoint_json_array()` and never the PRESENCE of a `-clean` one — which would be
       red on a session that does not reach the statement, re-introducing exactly that furniture through the
       clause written to strengthen the row.

       RETIREMENT: what is left of this banner is the ORDER argument — that nothing reads `#nwisoel` above
       the document's first fork, so the wrapper is minted young and the row is asked the question it names.
       That is held by READING today, and this record goes when it is held by CONSTRUCTION: an assertion that
       fires if this element is first reached before the fork, so a later edit cannot hoist the read and make
       the row read CLEAN while proving nothing.

       APPENDED IN FRONT OF `</body></html>` AND NOT INSERTED, for the reason stated above: this document is
       ONE LINE too, and an insertion re-points every column after it. */
    "<span id=nwisoel></span>"
    "<script>"
    "fetch('/api/nwiso/reach');"
    "if (cfg.admin) {"
    " document.getElementById('nwisoel').nwArmT = 1;"
    " fetch(document.getElementById('nwisoel').nwArmF === undefined"
    "       ? '/api/nwiso/t-clean' : '/api/nwiso/t-sees-f');"
    "} else {"
    " document.getElementById('nwisoel').nwArmF = 1;"
    " fetch(document.getElementById('nwisoel').nwArmT === undefined"
    "       ? '/api/nwiso/f-clean' : '/api/nwiso/f-sees-t');"
    "}"
    "</script>"
    /* WebAssembly Core §4.2.9's linear memory per flow (core/wasm/linear_memory.h): each arm of the one fork
       writes its own byte into the SAME 4 KiB chunk of the memory minted before the fork, then reads back both
       arms' bytes and the pre-fork one. Refined on `cfg.admin`, so it adds no fork. The park session's row is
       the isolation claim; the resume session's reads the memory a resumed member holds, in the in-flight
       reply's reaction below. */
    "<script>"
    "if (cfg.admin) { wasmMemoryStore(wmem, 100, 65);"
    " fetch('/api/wmem/t?v=A' + wasmMemoryLoad(wmem, 100) + 'B' + wasmMemoryLoad(wmem, 200)"
    "       + 'C' + wasmMemoryLoad(wmem, 300)); }"
    "else { wasmMemoryStore(wmem, 200, 80);"
    " fetch('/api/wmem/f?v=A' + wasmMemoryLoad(wmem, 100) + 'B' + wasmMemoryLoad(wmem, 200)"
    "       + 'C' + wasmMemoryLoad(wmem, 300)); }"
    "</script>"
    /* WebAssembly Core §4.2.3's store per flow (core/wasm/store.h): each arm writes its own record of each kind in
       the store minted before the fork (a global, a table element and the table's size, an element and a data
       segment's drop, a memory byte, and an appended global at the same address) and reads both arms' records
       back, so a leak shows whichever arm runs first. Refined on `cfg.admin`. */
    "<script>"
    "function wstRead(arm) { var o = function (op, i) { return wasmStoreOp(wst, op, i, 0); };"
    " fetch('/api/wstore/' + arm + '?g=' + o('gget', 0) + '.' + o('gget', 1) + '&t=' + o('tget', 0) + '.'"
    "       + o('tget', 1) + '.' + o('tsize', 0) + '&e=' + o('elen', 0) + '.' + o('elen', 1) + '&d=' + o('dlen', 0)"
    "       + '.' + o('dlen', 1) + '&m=' + o('mload', 100) + '.' + o('mload', 200) + '&n=' + o('gcount', 0) + '.'"
    "       + o('gget', 2)); }"
    "function wstWrite(k, g, t, grow, m, add) { var w = function (op, i, v) { wasmStoreOp(wst, op, i, v); };"
    " w('gset', k, g); w('tset', k, t); w('tgrow', grow, 0); w('edrop', k, 0); w('ddrop', k, 0);"
    " w('mstore', m, g + 2); w('gadd', 0, add); }"
    "if (cfg.admin) { wstWrite(0, 65, 66, 3, 100, 68); wstRead('t'); }"
    "else { wstWrite(1, 80, 81, 1, 200, 83); wstRead('f'); }"
    "</script>"
    /* WebAssembly Core §4.7.2's instantiation as the JS API's machine: a module of one page whose start function
       stores memory.grow(1)'s answer at byte 0, so the grow's two outcomes are two flows, the success's memory
       holding 1 and a second page, the assumption's 255 and none. `wiv` is the read-back the in-flight reply's
       reaction reads the instance's memory against again. */
    "<script>"
    "var wis = wasmStoreNew(); var wia = wasmInstantiator(wis)(new Uint8Array([0,97,115,109,1,0,0,0,1,4,1,96,0,0,"
    "3,2,1,0,5,3,1,0,1,8,1,0,10,13,1,11,0,65,0,65,1,64,0,58,0,0,11]));"
    "var wim = wasmInstanceMemory(wis, wia, 0); var wiv = wasmMemoryLoad(wim, 0) + '.' + wasmMemoryLoad(wim, 65536);"
    "fetch('/api/winst/g?v=' + wiv);"
    "</script>"
    /* JS API §5.10's error objects: a module of an unknown binary version is a CompileError, a start function's
       unreachable a RuntimeError, each an Error by its prototype chain. */
    "<script>"
    "function werr(b) { try { wasmInstantiator(wasmStoreNew())(new Uint8Array(b)); return 'none'; }"
    " catch (e) { return e.name + '.' + (e instanceof Error) + '.' + (e instanceof TypeError); } }"
    "fetch('/api/werr/g?v=' + werr([0,97,115,109,2,0,0,0]) + '_' + werr([0,97,115,109,1,0,0,0,1,4,1,96,0,0,3,2,"
    "1,0,8,1,0,10,5,1,3,0,0,11]));"
    "</script>"
    /* A shared Map's records per flow (solver/cow.c's map entries): one arm overwrites a record and adds one, the
       other deletes one and adds one, and each reads the collection back in iteration order. Refined on
       `cfg.admin`. The parked members hold these entries, so the park hands them to its 'h' and 'p' records. */
    "<script>"
    "if (cfg.admin) { cmap.set('k', 3); cmap.set('t', 4); } else { cmap.delete('d'); cmap.set('f', 5); }"
    "fetch('/api/cmap/' + (cfg.admin ? 't' : 'f') + '?v=' + Array.from(cmap).join('.'));"
    "</script>"
    /* HTML §7.2.2.1 "Opening and closing windows"' name setter per flow: each arm renames this navigable, which
       writes its WindowProxy's record (core/frame/window_proxy.c), so the park hands that record with its pointer
       fields named. */
    "<script>window.name = cfg.admin ? 'coldNameT' : 'coldNameF';</script>"
    /* AND ONE EXTERNAL SCRIPT THIS FIXTURE'S ZONE REFUSES TO ASK FOR, WHICH IS THE ONE CURSOR THIS ENGINE
       CANNOT PASS AND THEREFORE THE FIRST HALF OF `park-remoteop`. That row asks whether a flow parked
       ACROSS a cross-agent operation resumes, and it reads 0 for a reason no peer and no second instance
       moves: a queued operation becomes a PROGRAM ROW only when a member is STEPPED holding it, and the
       member then compiles that row on its very next step — because flow_step's sequence arm stands above
       every resting arm, so a member whose sequence is EXHAUSTED runs whatever an append puts at its end.
       A row a member cannot reach is what makes the operation SURVIVE to the park, and there is exactly one
       kind: a DYN_SCRIPT_SRC row whose bytes have not come back, which sets `seq_awaits`, compiles nothing
       and rests. Every other fetch in this document is UNAWAITED, so its members rest on
       `pending_outstanding` with the sequence exhausted — which is precisely the shape that RUNS the
       appended row.
       IT IS A REFUSAL AND NOT A WITHHELD REPLY, WHICH IS WHAT MAKES IT LEGAL HERE. run_scheduler asserts
       after every payment that this host owes nothing, so a provider that simply sat on a reply would abort
       at that line before any of this row's rungs were read. `engine_decline` is the third state: it leaves
       `haveValue` CLEAR, so the flow is not handed a network error it never observed and stays PARKED, and
       `engine_pending_fetches` SKIPS a refused entry in the same expression that skips an answered one, so
       the assert cannot fire on it and the host is never re-shown the request.
       IT IS APPENDED AND NOT INSERTED, for this document's own stated reason and for a second one that is
       specific to this kind of row: a member RESTS here, so everything below this line would never run for
       the waiting arm. The FAILURE arm flow_decline_fork mints takes the network error, advances through
       DYN_SCRIPT_FAILED and runs the one statement after it, so no statement is lost by both arms.
       IT HAS NO BODY AND NEVER WILL, WHICH IS NOT A STUB. The address is refused, so the bytes are not a
       thing this fixture declined to write — they are a thing no party ever asks for, which is the whole
       of what a decline means. A reader looking for what it would have contained has misread the row.
       THE ADDRESS IS A CONSTANT AND IS NAMED BY NOTHING ELSE IN THIS FILE, so the provider's refusal can
       be keyed on it by equality rather than by a shape, and a later address that happens to resemble it
       cannot be refused by accident. */
    /* A request whose reply is in flight at the park: the zone holds it in the park session (tf_cold_late_hold),
       so a member of the arm that asks waits for it at its due point and parks with it outstanding, and its reply
       is what the next request waits on. One arm asks, so the other's members go on to the orphan drives the park
       moment waits for. The reaction also reads the instance's memory again beside `wiv`, the read-back of its
       own timeline at the instantiation, and the shared memory's three bytes: what a resumed member's instance
       and memory answer after the resume (winst-resume, wmem-resume). */
    "<script>if (cfg.admin) { fetch('/api/cold/inflight')"
    ".then(function () { fetch('/api/cold/landed');"
    " fetch('/api/winst/r?v=' + wasmMemoryLoad(wim, 0) + '.' + wasmMemoryLoad(wim, 65536) + '_' + wiv);"
    " fetch('/api/wmem/r?v=A' + wasmMemoryLoad(wmem, 100) + 'B' + wasmMemoryLoad(wmem, 200)"
    "       + 'C' + wasmMemoryLoad(wmem, 300)); }); }"
    "</script>"
    /* `defer`, so the row is a member of the list of scripts that will execute when the document has finished
       parsing (HTML §4.12.1.1 step 35): a parser-blocking script is its parse's to wait on and takes no row. */
    "<script defer src=/api/cold/held.js></script>"
    /* A request a member waiting at the external script makes only after its coordinate, through the arm that
       takes the script's network error: what a restored member's lineage is compared on (resumed-whole-same).
       Deferred too, so it keeps its place after the held script in that list. */
    "<script defer src=\"data:text/javascript,fetch('/api/cold/after?a='+(cfg.admin?'t':'f'))\"></script>"
    "</body></html>";

#endif /* ENGINE_HOST_FIXTURE_COLD_H */
