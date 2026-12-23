/* Per-flow COW isolation — the swappable delta that makes flows INTERLEAVE like a browser.
 *
 * Each flow owns a CowDelta: the baseline (obj,prop) slots IT wrote, layered over the shared baseline. The
 * scheduler does NOT revert-to-baseline-then-rerun (a serial undo-log that forces a writer to run to
 * completion); it SWAPS deltas on every context switch — cow_unapply the outgoing flow (restore baseline,
 * SAVING the flow's current value so it can return) then cow_apply the incoming flow (replay ITS writes). So
 * two flows can each mutate the same shared `state.x` and each sees only its own value across any number of
 * mid-execution preemptions. A flow-local object (created during the run) is never captured, so a delta is
 * O(shared baseline state touched), never O(the run's transients).
 *
 * cow_capture_hook (installed as JSTimeTravelHooks.prop_write) records a baseline slot's pre-write value into
 * the CURRENT flow's delta (set by cow_set_current before each resume). unapply/apply are inverse and
 * idempotent-in-pairs. */
#ifndef ENGINE_HOST_SOLVER_COW_H
#define ENGINE_HOST_SOLVER_COW_H

#include <stdbool.h>
#include <stddef.h>

#include "quickjs.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT: a capture site's census record */

typedef struct CowDelta CowDelta;

CowDelta *cow_delta_new(void);
/* RELEASE ONE FLOW'S DELTA — the head it owns, and its reference on the frozen chain below it.
 *
 * ITS HEAD IS NOT ON THE LIVE HEAP, and that is the whole contract rather than a caveat: the head's entries
 * are freed, never unapplied, so a head still applied would leave this flow's writes standing in the baseline
 * with nothing left that could take them back out.
 *
 * THIS SENTENCE READ "IT IS THE DELTA THE SCHEDULER IS *NOT* SWITCHED INTO … (cow_unapply +
 * cow_set_current(NULL)) is what makes that true", AND THAT IS A PROXY FOR THE FACT RATHER THAN THE FACT. It
 * is rewritten and not deleted because it is the reading a reader re-derives from the switch-out's own two
 * lines: the switch-out really does clear the route right after the unapply, so within a flow's turn the two
 * agree exactly. What it misses is that clearing the route is ALSO what a slice exit and an engine-bookkeeping
 * write do, and neither of those takes the head off the heap — so in both windows the proxy passes for the one
 * state it exists to forbid. The delta carries the fact now (CowDelta::head_applied) and cow_apply/cow_unapply
 * are its two writers.
 *
 * WHAT IT UNAPPLIES IS EXACTLY WHAT IT IS ABOUT TO FREE, which is the half a whole-engine park never needed.
 * `g_cow_installed` is not a counted reference, so a segment can be the one the heap is SHOWING and still be
 * held by nobody but this delta — which is every finishing flow. The heap is walked back down to the deepest
 * segment that SURVIVES the release, no further: a segment a sibling still holds stays applied, so releasing a
 * PARKED flow (an evicted tail, a foreign world's segment) costs nothing and — the part that matters — cannot
 * revert the RUNNING flow's heap out from under it, which a blanket revert-to-baseline silently did. */
void      cow_delta_release(JSContext *ctx, CowDelta *d);

/* Fork a delta at a branch: freeze src's HEAD into a shared immutable base segment (refcount 2) that both src
   and the returned sibling reference, so the sibling inherits src's branch-point state in O(1) — NOT a copy —
   then each diverges on its own head. The DOM twin is dom_cow_fork. Pairs with JS_FlowClone.
   This is what it does NOW; it said so while COPYING every entry and cloning every async blob, and the swap
   below then replayed that whole copied history on every context switch.
   WHERE THE BRANCH-POINT VALUES COME FROM depends on whether `src`'s HEAD is on the heap right now, and this
   asks rather than making the caller say — asks the DELTA, which carries that fact, and not `g_current`, which
   carries where captures are being ROUTED. Those two are one fact only inside a flow's turn. For the RUNNING flow's delta they are in the LIVE HEAP and
   the unapply is what fetches them; for a PARKED one they are already in the entries (cow_unapply put them
   there when the flow was switched out), so the freeze is pure bookkeeping that must touch neither the heap nor
   the installed chain — the heap belongs to whichever flow is running, and replaying a parked delta's entries
   into it installs another timeline's writes under the running one with nothing to unapply them.
   It is one operation because it is one question about one fact cow.c already holds. The world registry
   materializes a foreign world's segment by forking an ancestor, and whether that ancestor happens to be
   applied depends on which host is asking; a caller that answered it wrong would corrupt both deltas silently. */
CowDelta *cow_delta_fork(JSContext *ctx, CowDelta *src);

/* HAS ANYTHING BEEN WRITTEN INTO THIS DELTA — head AND frozen chain, since a delta that forked a non-empty
   parent holds its writes in the chain and nothing in its head. The cross-instance seam asks it of a FOREIGN
   WORLD's segment: that segment is empty exactly when the world has written nothing in this instance, which is
   the one case in which conjoining that world with a local flow's timeline is the local flow's timeline. */
bool      cow_delta_empty(const CowDelta *d);

/* Route captures to `d` (the flow about to run). NULL = captures are dropped (baseline setup). */
void      cow_set_current(CowDelta *d);
/* …AND WHAT IS ROUTED NOW, for the ONE boundary that has to take the route off and put back what it found —
   engine_sched_step, around the return to the host. Not a question anybody else may ask: "which flow is
   running" is flow_running()'s to answer, and a second reader of this would be that question re-spelled. */
CowDelta *cow_current(void);
/* THE PARTITION OF A REFCOUNT SURPRISE: how many entries of the RUNNING delta name `v`, with the BASE CHAIN's
   share through `out_base`. It is for an assert's own message -- a bare count over an unsplit population is
   not a localisation -- and its scope is the running flow's delta and its ancestry only, never every flow's.
   A shortfall against the refcount is therefore a POSITIVE statement that the rest is elsewhere: a sibling
   flow's delta, a pending task's closure, or the cold tier. See cow.c for why `obj` is the field. */
int cow_entries_naming(JSValueConst v, int *out_base);
/* How many COW entries name `v` across the deltas `delta_at(0..n-1, arg)` answers (NULL and repeated deltas
   skipped): each delta's own entries, and each base segment once however many of the deltas stand on it, since
   chains share suffixes and a segment's entries each hold one dup. Every capture dups its target, so the answer is
   exactly the references those deltas hold. For a refcount identity over the whole frontier
   (flow_cow_entries_naming); its visited set is paged, so no block is sized by the frontier. */
int cow_entries_naming_over(JSValueConst v, const CowDelta *(*delta_at)(int i, void *arg), int n, void *arg);

/* Install as JSTimeTravelHooks.prop_write: called before a write to a baseline object; appends to the current
   delta.
   A DELETE IS ONE OF THOSE WRITES — delete_property calls this before it removes the slot, and the entry
   therefore has to be able to say that the flow does NOT have the slot. It records a PAIR on each side (does
   the slot exist, and only then its §6.2.6 DESCRIPTOR — the value or the accessor pair, and the C/W/E bits):
   the baseline's read here, the flow's read at unapply. Without the flow's absent case a deletion came back as
   `obj.x = undefined`, so the property returned inside the flow that deleted it and two flows disagreed about
   the shape of shared state; without the ATTRIBUTES a flow's `Object.freeze` on shared state could not be
   widened back and a slot the flow created non-configurable could not be removed at all. See CowEntry in
   cow.c. */
void      cow_capture_hook(JSContext *ctx, JSValueConst obj, JSAtom prop);
/* Bracket flow_release_bulk's teardown of a parked flow, inside which the write hooks refuse a write: the flow
   is not switched in, so a write would land in another world. */
void      cow_release_scope_begin(void);
void      cow_release_scope_end(void);

/* Install as JSTimeTravelHooks.cell_write: called before a write to a shared CLOSURE CELL; captures it into the
   current delta so a snapshot-forked sibling that shares the cell stays isolated on write. */
void      cow_capture_varref(JSContext *ctx, void *vref);

/* Install as JSTimeTravelHooks.arr_append: O(1) capture of a KNOWN-NEW fast-array append slot (no dedup scan, no
   baseline lookup — an append is always a fresh existed=0 slot). The accumulator hot path. */
void      cow_capture_arr_append(JSContext *ctx, JSValueConst obj, JSAtom atom);

/* Install as JSTimeTravelHooks.buf_state: capture a shared ARRAY BUFFER's whole STORAGE STATE before this flow
   changes any of it — any of its BYTES, or the EXTENT they live in (`resize`/`grow`, `transfer`, a detach).
   `abuf` is the ArrayBuffer/SharedArrayBuffer OBJECT.
 *
 * THE UNIT IS THE BUFFER'S BYTES, NOT A VIEW'S ELEMENT, and that is decided by the code rather than by taste.
 * A typed array's elements are raw bytes in an ArrayBuffer, so `ta[i] = v` reached no property hook and no
 * element hook and was captured by nothing at all; the same is true of fill, copyWithin, set's memmove, sort's
 * writeback, reverse, DataView's setters and Atomics. Three things rule the element out as the entry:
 *   - a DATAVIEW write has no element. `dv.setFloat64(3, x)` writes bytes 3..10, a DataView exposes no indexed
 *     properties, and those bytes cross the element boundary of every view over the buffer, so an (object,
 *     index) entry cannot name the write at all;
 *   - a JSValue cannot CARRY the bytes back. Under JS_NAN_BOXING — every 32-bit build, and the wasm one is
 *     32-bit — __JS_NewFloat64 normalises a NaN, so a Float64Array element with a payload comes back canonical
 *     and the resume is not byte-identical, which §Time-travel's razor makes a cap;
 *   - the builtins write with memmove/memset, where an entry per element costs sizeof(CowEntry) per BYTE.
 * Aliasing then needs no handling: a Float64Array and a Uint8Array over one buffer ARE one entry, because they
 * are one storage. The entry names the BUFFER OBJECT and never its data pointer, which is why it cannot be the
 * existing COW_STATE_HOST byte arm: that one holds a raw `target` into a record its owner never moves, while an
 * ArrayBuffer's storage is freed by a detach and reallocated by a resize.
 * ONE entry per buffer per flow, holding the storage as this flow FIRST found it — so a loop overwriting one
 * element a million times costs one entry and the delta stays O(shared state touched), which an undo log of
 * ranges would not. A DETACHED buffer is skipped, and that is a positive statement: no operation in §25.1
 * re-attaches one, so its state is terminal and a swap has nothing to put back.
 *
 * THE EXTENT IS IN THE SAME ENTRY AS THE BYTES, AND IT WAS IN NO ENTRY AT ALL. This held `a_len` bytes read off
 * the buffer, so a `resize`/`grow` left it describing a length the buffer no longer had and a `transfer`/detach
 * left it naming freed storage; a separate mutation hook existed for exactly those three operations and its
 * host arm could only ABORT. Two orderings, one silent: write-then-resize reached a save-side check, while
 * resize-then-write created the entry AFTER the mutation over the post-resize bytes, so nothing ever disagreed
 * with itself and the sibling inherited both the new size and the write. A buffer EMPTY at first touch is that
 * ordering with no alternative, which is why the `len == 0` skip that used to stand here is gone.
 * GIVING THE EXTENT A SECOND ENTRY IS NOT THE FIX, and that is the part worth keeping. Two entries over one
 * buffer have an ORDER in the head, and apply replays forward: a flow that resized and then wrote gets its
 * bytes replayed before its length, into an extent they do not fit. So the blob holds the whole storage state —
 * the bytes, the byte length, the detached bit and the one per-view window a resize does not re-derive — the
 * two capture points become one capture, and a flow that reaches any part of a buffer's storage may write any
 * other. That is the same argument cow_capture_obj_state makes for its three fields, and the blob is the
 * engine's (JS_BufferStateSave) for the same reason: it must allocate and free real storage, and it holds a
 * counted reference on each of the views whose cached window a resize does not re-derive — which is
 * length-tracking DataViews and nothing else. */
void      cow_capture_buffer(JSContext *ctx, JSValueConst abuf);

/* Install as JSTimeTravelHooks.map_add: O(1) capture of a KNOWN-NEW Set/Map record (Set.add / Map.set of a fresh
   key on a shared collection). unapply deletes the flow's added record (JS_MapDeleteRecord), apply re-adds it
   (JS_MapAddRecord) — the Set/Map accumulator analogue of cow_capture_arr_append. */
void      cow_capture_map_add(JSContext *ctx, JSValueConst obj, JSValueConst key, JSValueConst val);

/* Install as JSTimeTravelHooks.map_mutate: capture a reversible OVERWRITE / DELETE of an existing Set/Map record
   as an undo-log entry (apply replays it, unapply inverts it), completing cow_capture_map_add's add-only capture
   so every shared STRONG Set/Map mutation is per-flow isolated. op is JS_MAP_MUTATE_OVERWRITE / _DELETE.

   RESIDUAL — WEAK COLLECTIONS ARE NOT CAPTURED, AND THIS LINE USED TO SAY "ALL". That word is why the gap
   survived: a reader auditing per-flow isolation reads a total and stops looking, which is the under-claim
   nobody discovers by acting on it, because acting on it means not looking here.
   WHAT IS NOT COVERED: a WeakMap/WeakSet write on a collection in the shared baseline. Both hooks are skipped
   for one, and the derivation is a command rather than a coordinate, because that file moves:
       git grep -n --recurse-submodules 'g_time_travel.map_\(add\|mutate\) &&' engine/qjs
   Each hit is guarded on `!s->is_weak`, and the justification standing beside them — "weak collections are
   never snapshot-shared this way" — is a claim about THIS TREE with no derivation under it. It is false for
   the commonest weak collection on the web: core-js's internal-state module installs `new WeakMap` while the
   polyfill chunk runs, which is BOOT, and a boot creation is baseline by construction (§State-isolation).
   WHAT THE NEXT DIFF BUILDS: route the weak arms through these same two hooks. It is NOT this component's to
   make — the call sites are in the engine submodule — so it is a request rather than work waiting here. The
   one thing that differs is the inverse: a weak record hangs off the KEY rather than the hash, so `pos` has
   no meaning for it (a weak collection is not iterable, so insertion order is unobservable) and the delete
   inverse must unlink from the key's list.
   HOW ITS ABSENCE WOULD SHOW: a sibling arm observing a key it never set. The place to observe it is the
   PAGE'S OWN ERROR SURFACE rather than any counter here, because a collection used as an identity map turns
   exactly that into a thrown TypeError on the arm that did not write — `enforce`-style guards that refuse a
   second initialisation are the shape, and a page whose polyfill throws one never finishes that program, so
   the member stays framed and everything queued behind it stays queued.
   `pos` is WHERE the inverse must put a deleted record back — its POSITION is part of its state, because a
   Set/Map iterates in insertion order and that order is observable. JS_MAP_POS_TAIL for an OVERWRITE, whose
   inverse creates nothing. */
void      cow_capture_map_mutate(JSContext *ctx, JSValueConst obj, JSValueConst key, JSValueConst old_val, JSValueConst val, int op, int pos);
/* Install as JSTimeTravelHooks.obj_state: capture a shared object's OWN state — its EXTENSIBLE bit, its
   PROTOTYPE, and its [[PrimitiveValue]]/[[DateValue]]/[[ErrorData]] internal slot — before this flow changes
   any of them. None is a property slot and none is a class opaque record, so no other capture here could see
   them: a flow's `Object.freeze(sharedCfg)`, `Object.setPrototypeOf(shared, x)` or `d.setHours(0)` on a
   baseline Date stood for every sibling, permanently. The prototype is not only fidelity — §@S names
   PROTOTYPE-POLLUTION as a gadget class this engine solves BY RUNNING it, which needs the arm that pollutes to
   be isolated from the arm that must not see it. ONE capture for the three because they are one object.
   The blob is engine-owned (JS_ObjStateSave/Restore/Free): two of the three fields are engine-internal and
   each holds a reference, so a byte copy would be the uncounted-reference bug cow_capture_host_state warns of. */
void      cow_capture_obj_state(JSContext *ctx, JSValueConst obj);

/* Install as JSTimeTravelHooks.iter_state: capture a shared ITERATOR object's ENUMERATION STATE — the cursor in
   the engine's own class opaque — before this flow advances it. `obj` is the iterator.
   IT LOOKS LIKE THE MOST FLOW-PRIVATE OBJECT THERE IS AND IS NOT, which is why it needed its own unit: a
   snapshot fork copies the frame and dups every operand stack slot, so the iterator arrives in the sibling as a
   REFERENCE and both arms walk ONE record. Each advance moved the other's cursor and the two arms SPLIT one
   enumeration, each reporting a proper subset of the keys with no abort and nothing to say so — and §Solver-half
   makes that the ordinary case rather than an edge one, since an iteration over unknown input forks each
   iteration as its own parkable flow.
   The blob is engine-owned (JS_IterStateSave/Restore/Free) because THE RECORDS ARE: each is private to
   quickjs.c, so nobody outside it could supply the CowRecord offset list below. The for-in record adds the
   sharper reason, which holds even against a public layout — what it owns is an ATOM, a counted reference
   `val_off` cannot name, since that names JSValues — so the byte-copy arm would take a reference it never
   counted. Arms differ in what they own; none of them can be expressed from out here. */
void      cow_capture_iter_state(JSContext *ctx, JSValueConst obj);

/* Install as JSTimeTravelHooks.layout_state: capture a shared object's KEY ORDER before this flow creates or
   removes one of its slots. The slot entries restore which keys exist; this entry, restored after them in both
   directions, restores their order (§10.1.11.1 OrdinaryOwnPropertyKeys). One entry per object per segment. */
void      cow_capture_layout_state(JSContext *ctx, JSValueConst obj);

/* Install as JSTimeTravelHooks.async_state: capture a shared promise's settlement (state + result + pending
   reactions) or a resolving-function pair's already_resolved latch before this flow changes it, so each arm of
   a fork settles a pre-fork promise on its OWN timeline. */
void      cow_capture_async_state(JSContext *ctx, JSValueConst obj);

/* Install as JSTimeTravelHooks.module_eval: capture a MODULE record's evaluation state (status + capability +
   cycle fields) before this flow changes it. Its BINDINGS are closure cells cell_write already captures; this is
   the state that decides whether a flow EVALUATES the module, so without it the first flow to import a chunk
   left it EVALUATED for every sibling and the siblings read its exports as TDZ.
   IT IS NOT THE WHOLE OF `status`, AND READING IT AS "whether a flow evaluates the module AT ALL" IS WHAT SENT
   TWO READERS AT THE WRONG PRIMITIVE: §16.2.1.6.1.2 Link ( ) writes the same four fields at three sites that do
   not call this hook, so the link phase is baseline where the eval phase is per-flow. The capture is CORRECT and
   NARROWER; the named residual at its definition in cow.c states the three sites, what the next diff builds, and
   why that diff is not a cow_capture_host_record over the module graph. */
void      cow_capture_module_eval(JSContext *ctx, void *mod);

/* Install as JSTimeTravelHooks.body_mark: capture a function body's mark (quickjs.h's JSBodyMark) before this flow
   first raises it, holding `body` (the bytecode) for the life of the entry, so a body one timeline ran or took is
   still unentered in every other. */
void      cow_capture_body_mark(JSContext *ctx, JSValueConst body, JSBodyMark *mark);
/* Install as JSTimeTravelHooks.closure_mark: the same for one closure's own mark (JS_ClosureEnteredMark). */
void      cow_capture_closure_mark(JSContext *ctx, JSValueConst fn);

/* Capture a BROWSER COMPONENT's own mutable C record (`n` bytes at `p`) before this flow changes it. A component
   that keeps state in its class opaque writes it where no property hook and no engine hook can see, so that write
   does not time-travel: Response's body-used latch, set by whichever arm of a fork read the reply first, left the
   reply consumed for every sibling and the sibling's own first read threw. Called by the component at its
   mutation point, exactly as a DOM write host-edge calls dom_attr_capture — the browser owns the API, the solver
   owns the time travel. `owner` is the JS object the record belongs to and is HELD for the life of the entry,
   because `p` points into storage that object owns and a parked flow can outlive every other reference to it.

   THE ADDRESS IS THE CALLER'S — see THE SITE TRAVELS WITH THE OPERATION below, which governs all three of these
   entries. This one's asserts name a component's own capture call (`n` is not a scalar, `owner` is not an
   object), and a component is exactly what a line inside cow.c cannot name. */
void      cow_capture_host_state_at(JSContext *ctx, JSValueConst owner, void *p, size_t n,
                                    const char *file, int line);
#define cow_capture_host_state(ctx_, owner_, p_, n_) \
    cow_capture_host_state_at((ctx_), (owner_), (p_), (n_), __FILE__, __LINE__)

/* A COMPONENT RECORD THAT OWNS JSValues — the same isolation, for the state that is not a latch.
 *
 * cow_capture_host_state copies BYTES, which is right for a body-used flag and WRONG for a slot: a byte copy of
 * a JSValue makes a second reference and counts none of it, so the next restore frees a value the blob still
 * names and the one after that reads freed memory. Streams are made of such records — §4.2's stream holds its
 * reader, its queue and its stored error; §4.3's reader holds the stream it locked and the resolving functions
 * of its `closed` promise — and none of it was captured, so a flow that acquired a reader held it for every
 * sibling. `res.clone()` becoming a tee is what made that reachable: a body is a stream now, and two arms of a
 * fork reading one reply each took a reader on the same branch. It surfaced as "this reader was released while
 * it was still in use" and as a body read back with bytes that were not its own.
 *
 * `val_off` names the record's owned-value offsets — the same list the component's gc_mark walks, and for the
 * same reason: it is the one statement of what the record OWNS, and a field added to one and not the other is
 * the bug this exists to prevent.
 *
 * The call sites are a component's write accessors: each record has a read accessor that answers a const
 * pointer and captures nothing, and a write accessor that captures before it answers a mutable one, so a read
 * leaves no entry and a write through the read pointer does not compile. A slot write asserts the capture in
 * cow_record_set. The accessors take only the object, so the context is the session's (cow_set_ctx). */
typedef JSRecordLayout CowRecord;   /* quickjs.h's layout; the byte capture takes only one with no `fields` */
/* A field of a crossing record's bytes that holds a pointer or a process-local id, and the name its target has in
   another process of the same build. `name` answers whether the target has one and, given `out`, hands it as one
   value, a reference the caller owns (`ctx` may be NULL without `out`). The field's `size` bytes are zeroed in
   the image that crosses. `unname` is its inverse in the reading process: it writes the field of `rec` from the
   value `name` handed (borrowed), after the record's values and the fields named before it are in place, and
   refuses with CHECK a value `name` could not have handed, because a record is storage input. */
typedef struct CowRecordName {
    uint16_t off, size;
    bool (*name)(JSContext *ctx, const void *rec, const void *field, JSValue *out);
    void (*unname)(JSContext *ctx, void *rec, void *field, JSValueConst name);
} CowRecordName;
/* A component record's cross-session statement, its layout's `host`: the layout's name, the record's place among
   its owner's records (nonzero), so an entry names its target by the owner and the place, never by address, and
   `names`, every field of its bytes that holds a pointer or a process-local id. A record whose `names` all answer
   crosses; one whose field names a target with no name in another process does not, and the census names it
   `unnamed`. `at` is `place`'s inverse, the record at a place among the owner's records (NULL for none), which a
   cross-session read names its target by; a layout is found by its name once cow_record_cross_declare has
   declared it.
   Named residual. Not covered: a layout whose pointer fields are not declared (a string, a type, a module) has no
   statement and does not cross. Next diff builds: each such layout's `names`. Absence shows as: `heap state
   hostRec <site>` rows in the cross census for those layouts' capture sites. */
typedef struct CowRecordCross {
    const char *name;
    uint32_t (*place)(JSValueConst owner, const void *p);
    const CowRecordName *names;
    int n_names;
    void *(*at)(JSValueConst owner, uint32_t place);
} CowRecordCross;
/* A crossing layout declared for the cross-session read, at its component's class declaration; declaring it again
   is a no-op, and two layouts may not share a name. */
void cow_record_cross_declare(const CowRecord *rec);
/* A CowRecordName for a `char *` field: its bytes as a string, or null. */
bool cow_record_name_cstr(JSContext *ctx, const void *rec, const void *field, JSValue *out);

/* WHICH COMPONENT ASKED — the per-site half of this unit's ask count, and the one question `cowStateAsks`
 * cannot be made to answer however many kinds cow.h's list grows.
 *
 * THE AGGREGATE NAMED A COST AND COULD NOT NAME AN OWNER. A census window measured 125,800,636 asks of THIS
 * kind — 99.6% of every stepped microsecond in the window, byte-identical across two independent runs — and
 * the only thing the number could say was "a component record was reached". `cowStateAsks.hostRec` is one
 * counter behind ~30 accessors, so the reading that actually directs work ("which unwrap supplies two million
 * asks a turn") was not a smaller version of it: it was a partition the counter has no room for. This is that
 * partition, and it costs nothing to take because the address ALREADY ARRIVES — the macro below has been
 * threading `__FILE__`/`__LINE__` to the checks since THE SITE TRAVELS WITH THE OPERATION was written.
 *
 * THE KEY IS THE EXPANSION AND NOT THE ADDRESS, WHICH IS THE ONE DECISION HERE THAT COULD HAVE BEEN WRONG
 * QUIETLY. A table keyed on `(file pointer, line)` is the obvious shape and it rests on a property the
 * language does not give: C11 §6.4.5 "String literals" — "It is unspecified whether these arrays are distinct
 * provided their elements have the appropriate values." So whether two expansions of `__FILE__` in one
 * translation unit are ONE object is a fact about the toolchain's literal pooling rather than about the
 * program, and this project links two toolchains. Keying on the STRING instead puts a `strcmp` on the hottest
 * path in the engine. Neither is needed: a macro expansion can carry its OWN STORAGE, so each call site gets
 * one of these structs, the identity is that object's address, and a merge or a split is not expressible —
 * two expansions are two objects and one expansion is one object, at every optimisation level and on either
 * host. What `(file, line)` is still good for is the LABEL, resolved once at the site's first ask.
 * IT IS ALSO WHY THE RECORD IS NOT THE KEY, which is the other shape a reader will reach for and which is
 * wrong in both directions at once: one layout can be passed from several sites, which keying on it would merge
 * into one row, and one site can pass a layout chosen at run time, which keying on it would split.
 *
 * NO TABLE, NO CAPACITY AND NO ALLOCATION: the sites are threaded onto a list through the statics THE LINKER
 * HAS ALREADY ALLOCATED, so there is no array to size, nothing to grow inside a capture (where an allocation
 * can raise a cold-tier sale back into this file — see cow_state_entry_set's first DCHECK), and no bound for
 * a thirty-fifth call site to fall off the end of. `file` is NULL until the site's first ask and is what says
 * "not yet on the list"; static storage zeroes it, so there is no initialiser for a call site to forget.
 *
 * `asks` IS A LIFETIME COUNT, raised at the same event and in the same breath as `g_state_asks[HOST_REC]` —
 * after the prologue's gate and before this unit's own — so it may be differenced across two samples and the
 * rows are a PARTITION of that kind's ask count. That identity is `cow_host_rec_sites`' own, asserted where
 * both halves are in one hand, and re-derived from outside the process by engine/build.mjs's @SWAP reader
 * because the DCHECK that states it is compiled out of the release build that reader still runs on. */
typedef struct CowHostRecSite CowHostRecSite;
struct CowHostRecSite {
    long             asks;   /* LIFETIME COUNT of this expansion's asks — never a gauge, never a rate */
    const char      *file;   /* the expansion's own `__FILE__`; NULL until its first ask files it below */
    int              line;
    CowHostRecSite  *next;
    /* THE LAYOUT THIS SITE HAS ALREADY VALIDATED, so the layout's own assertions are asked once per
       (site, layout) and not once per ASK. It is a pointer COMPARE and not a bit, so a site that somehow
       reaches this function with a second layout validates that one too — the check stays complete, and
       what it stops being is quadratic. NULL until the first ask, and `rec` is asserted non-NULL before
       this is read, so the first ask at every site always validates. See cow_capture_host_record_at. */
    const CowRecord *checked;
};
void      cow_capture_host_record_at(JSValueConst owner, void *p, const CowRecord *rec,
                                     const char *file, int line, CowHostRecSite *site);
/* THE STATIC IS THE SITE, so the `do`/`while(0)` is not punctuation — it is the scope the storage lives in.
   Every one of this macro's call sites is in statement position (an `if (x) …;`, a bare statement, or a
   braced arm), which is what makes that legal here and is worth re-checking before anyone writes the first
   one that is not. */
#define cow_capture_host_record(owner_, p_, rec_) do {                                  \
    STATIC_INSTRUMENT static CowHostRecSite cow_hr_site_;                               \
    cow_capture_host_record_at((owner_), (p_), (rec_), __FILE__, __LINE__,              \
                               &cow_hr_site_);                                          \
} while (0)

/* THE SITES THIS RUN HAS ACTUALLY REACHED, newest first; NULL when no component record was ever asked for
   under a running flow. A site that has never been reached is not on the list at all, which is the honest
   shape: this is a census of asks and a row of 0 would be a claim about a call site's reachability that the
   ask count is not entitled to make. */
/* THE IDENTITY IS ARMED BY THIS CALL AND IS THE SINGLE MOST VALUABLE LINE IN THE PARTITION, which is why
   there is no separate total accessor to forget to call: the rows sum to `g_state_asks[COW_STATE_HOST_REC]`
   — the same number `cowStateAsks.hostRec` publishes — and that is asserted at this door, where both halves
   are in one hand, rather than left to whoever renders them. A consumer needs no total of its own; the
   denominator it should be taking shares against is already a row of the same census. */
const CowHostRecSite *cow_host_rec_sites(void);

/* AND THE WRITE, WHICH THE LAYOUT HAD NO OPERATION FOR — PUBLISH BEFORE RELEASE.
 *
 * `val_off` is the one statement of what a record OWNS and it has FOUR consumers, not three: the finalizer
 * frees it, the gc_mark walks it, the capture above dups it, and something WRITES it. Only the write had no
 * operation, so every component spelled it by hand as `JS_FreeValue(ctx, d->f); d->f = <build a new one>;` —
 * and that order leaves the slot naming FREED STORAGE for the whole of the build.
 *
 * IT IS NOT A NARROW WINDOW, AND THAT IS THE WHOLE POINT: an object allocation IS a collection
 * (JS_NewObjectFromShape calls js_trigger_gc), so `d->f = JS_NewArray(ctx)` collects with the slot dangling,
 * the collector reaches the record through the component's own gc_mark — which walks exactly this list — and
 * decrefs a JSObject whose storage is already back on the allocator's free list. quickjs asserts the child's
 * refcount at that decrement, which is the ONLY reason the defect has a symptom rather than a silent
 * corruption; the assert names quickjs's collector and says nothing about the component that dangled the slot.
 * The release of the OLD value is the same hazard from the other side: a host class's finalizer is the page's
 * platform code, and it may allocate.
 * quickjs's own name for the correct order is `set_value`, which is `static inline` inside quickjs.c and so
 * cannot be reached by a component under engine/host/browser. This is that operation, plus the one assert the
 * layout makes possible: the slot written must be a slot the layout NAMES, so a field added to the struct and
 * not to `*_VALS[]` crashes at its FIRST write rather than being missed by the walk and the finalizer both.
 * A record's INITIALIZATION is not a write and must not come here — before JS_SetOpaque the collector cannot
 * reach the record and there is no previous value to release.
 *
 * THE SITE TRAVELS WITH THE OPERATION, AND IT GOVERNS THE THREE ENTRIES ABOVE AS WELL AS THIS ONE.
 * A DCHECK stamps the file and line it is WRITTEN at, so an invariant checked INSIDE a shared helper reports
 * THE HELPER for every caller — and the three asserts below are all about the SLOT, whose only wrong value is
 * one a caller passed. Written as a plain function they said "add the field's offsetof to the record's layout"
 * and named ONE line in cow.c for every component in the tree, which is a correct instruction with no object:
 * a reader who tries to obey it has nowhere to apply it, and the crash is rediscovered instead of fixed.
 * So the caller's `__FILE__`/`__LINE__` are captured HERE, at the expansion, and threaded to the check, which
 * is why each of these is a macro over an `_at` function rather than a function. It is the same mechanism
 * core/html/sanitizer.c's san_require_known_* pair uses, and for the same reason.
 * AND AN INTERMEDIATE MUST NOT ABSORB THE ADDRESS. A component that wraps this in a plain function of its own
 * — binding its record and layout once, which is worth doing — becomes the new single line the abort names,
 * for every write in that file: the defect one level down, and invisible, because the wrapper supplies its own
 * `__FILE__`/`__LINE__` and cannot be told from a converted caller. Every such wrapper therefore takes
 * `file`/`line` and forwards them, behind a macro of its own (`fr_set` over `fr_set_at`), or is a macro
 * outright (core/css/css_rule.c's `rule_set`, which expands this one at the leaf and needs nothing else).
 * A wrapper written as a plain function is an unconverted caller, not a supported spelling. */
void      cow_record_set_at(JSContext *ctx, JSValueConst owner, void *p, const CowRecord *rec, JSValue *slot,
                            JSValue v, const char *file, int line);
#define cow_record_set(ctx_, owner_, p_, rec_, slot_, v_) \
    cow_record_set_at((ctx_), (owner_), (p_), (rec_), (slot_), (v_), __FILE__, __LINE__)

/* The session's context, for the captures that have no call-site one. The DOM delta's twin is dom_cow_set_ctx. */
void      cow_set_ctx(JSContext *ctx);

/* Whether C storage a component built at flow generation `gen` (JS_FlowGen() at its birth) is the running flow's
   own: no delta is routed, or it was born after the flow's last fork. It is the flow-private test
   cow_capture_host_record makes of an owner object, for a component whose per-flow state is a pointer latch over
   storage it builds: storage this answers true for no other world names, so the flow writes it in place, and any
   other is copied and the latch captured before the copy is written. */
bool      cow_gen_is_running_flows(uint32_t gen);

/* THE SCHEDULER'S OWN BOOKKEEPING IS NOT A FLOW'S WRITE, and this is what says so at the write.
 *
 * The flows' pending register (solver/pending.h) is a JS object graph the SCHEDULER owns: it records what the
 * host still owes ONE flow. The host reads EVERY flow's register from outside any flow's delta — engine_provide
 * fills whichever flows parked on a REQUEST, engine_host_requests joins what is outstanding across all of them, and
 * the preempt hook asks whether the running flow is blocked. If a delta captured those writes, an entry's
 * contents would depend on which delta happened to be applied: an entry appended after a fork would be
 * TRUNCATED away the moment a sibling switched in, and the reply would be delivered into a slot that no longer
 * exists. That is not an isolation question — the register is not state a page can observe — so it is answered
 * where the write is made rather than by a generational accident that a later fork invalidates.
 * Nestable, and asserted balanced: an unclosed bracket would silently stop capturing the PAGE's writes. */
void      cow_engine_write_begin(void);
/* A field of `obj`'s own record was filled with an answer that is one and the same in every world, by the first world to
   ask. Told to an audited turn (solver/cow_audit.h), which takes any other such change for a leak; no state moves. */
void      cow_memo_filled(JSValueConst obj);
void      cow_engine_write_end(void);

/* The capture census over composing classes (JS_ClassComposesOwnProperty): rows by class id, `rows()` of them;
   a row's class name, or NULL for an id never captured, with its lifetime entry count in `*n`. */
uint32_t    cow_composing_capture_rows(void);
const char *cow_composing_capture_row(uint32_t i, long *n);

/* Install as JSTimeTravelHooks.async_fork: record the per-flow swap of a shared suspended ASYNC activation. The
   engine cloned it because resuming CONSUMES it; this makes the clone what this flow's resolve/reject closure
   names, leaving the original as the baseline every other arm still finds. */
void      cow_capture_async_fork(JSContext *ctx, JSValueConst closure, void *base_data, void *cur_data);
/* JSTimeTravelHooks.gen_isolate: installs `cur_gd` on `genobj` and records the swap on the running flow's delta
   through cow_delta_add_gendata; with no running flow, releases `cur_gd` and leaves `genobj` on `base_gd`. */
void      cow_capture_gen_isolate(JSContext *ctx, JSValueConst genobj, void *base_gd, void *cur_gd);
/* JSTimeTravelHooks.agen_isolate: the same for an async generator's record. */
void      cow_capture_agen_isolate(JSContext *ctx, JSValueConst agobj, void *base_ad, void *cur_ad);

/* Record a per-flow GENERATOR-STATE swap into delta `d` (JSTimeTravelHooks.gen_fork): the shared generator or
   async generator object `genobj` (`kind`) must resolve to `cur_gd` (a per-flow clone `d` OWNS) while `d` runs
   and to `base_gd` (the record it named before) otherwise. Applied/unapplied like any other slot on
   context-switch. Dedup-REPLACES an existing entry for `genobj` (a re-fork or a resume inside this flow), keeping
   the entry's base. `d` takes ownership of one ref on `cur_gd` (JS_GenDataUnref or JS_AsyncGenDataUnref). */
void      cow_delta_add_gendata(JSContext *ctx, CowDelta *d, JSValueConst genobj, JSForkRecordKind kind,
                                void *base_gd, void *cur_gd);

/* Context-switch AWAY from `d`: save each HEAD slot's current (flow) value and restore what the chain below it
   holds. The shared base chain is left APPLIED — the incoming flow's cow_apply moves it only as far as the two
   flows actually diverge, so a switch costs what they differ by rather than everything either has written. */
void      cow_unapply(JSContext *ctx, CowDelta *d);

/* Context-switch INTO `d`: move the installed base chain to this flow's (touching only the segments above the
   two chains' lowest common one), then replay its head on top. After this the heap shows exactly what this flow
   last saw. */
void      cow_apply(JSContext *ctx, CowDelta *d);

/* Moves the installed base chain to none, so the heap shows the baseline itself: what a switch-out leaves
   standing is the outgoing flow's shared chain, which is a timeline and not the baseline. For a host act that
   builds baseline state between slices (solver/engine.h's engine_host_baseline). No head may be applied. */
void      cow_install_baseline(JSContext *ctx);

/* INSTALL THE TIME-TRAVEL RECORD BOUNDARY — the per-flow COW capture set, declared once for the reason the
   concolic set is: two entries each spelled it out as a struct literal, which is a list that can drift, and one
   of them already had. `.gen_fork` is the scheduler's, which is why this lives with the capture hooks that make
   up the rest of it rather than at either entry. */
/* `gen_fork` is the caller's: the ten other hooks are this file's capture points, and the eleventh belongs to
   whoever assembles the sibling flow. See the definition. */
void cow_install_time_travel_hooks(JSTimeTravelGenFork gen_fork, uint64_t (*timeline)(void),
                                   uint32_t (*timeline_handle)(void), int (*timeline_continues)(uint32_t),
                                   uint32_t (*timeline_chain)(const uint32_t **));

/* THE STATE KINDS AS ONE LIST — each unit's id and the name a census prints it under. The list is in this
   header rather than beside the enum in cow.c for the reason solver/step_unit.h's list is in one: the ENUM,
   the NAME and the WIDTH of the rendered histogram are three expansions of it, so a kind added below is
   counted, named and fitted in the same edit and none of the three can be the one somebody forgot. WHAT EACH
   KIND MEANS stays at that enum — the banner there is the ARGUMENT for each unit and not a list anybody
   indexes, so this is the one list and not a second copy of it.
   APPEND, NEVER INSERT, AND THAT IS THE WHOLE OF WHAT THE ORDER DECIDES: cow_entry_init names the FIRST id
   explicitly, so a non-state entry's unread `state_kind` reads as it. Nothing else depends on the values —
   a delta names its targets by live heap pointer and is never serialized, so these reach no wire and no
   cold-tier residue. */
#define COW_STATE_KINDS(X)  \
    X(ASYNC,    "async")    \
    X(MODULE,   "module")   \
    X(HOST,     "host")     \
    X(HOST_REC, "hostRec")  \
    X(BUFFER,   "buffer")   \
    X(OBJECT,   "object")   \
    X(ITER,     "iter")     \
    X(BODY,     "body")     \
    X(CLOSURE,  "closure")  \
    X(LAYOUT,   "layout")

/* HOW WIDE ONE OF THE TWO KIND HISTOGRAMS IS AS JSON, DERIVED FROM THE LIST RATHER THAN COUNTED BY HAND — the
   derivation solver/step_unit.h makes and for its reason: this sizes a STACK buffer a caller fills row by row,
   which is the one place on the result seam where a length must be known BEFORE the bytes exist, so it is an
   expansion of the list it renders and a kind added above widens it in the same edit. solver/compose.h's own
   banner is why a hand-counted constant is not an option here.
   One row is `"<name>":<long>,` — a quote, the name, a quote, a colon, up to 20 digits of `long`, a comma — so
   24 characters beside the name; plus the two braces and the terminator. */
#define COW_STATE_KIND_WIDTH(id, name) + (sizeof(name) - 1) + 24
enum { COW_STATE_KINDS_JSON_MAX = 2 COW_STATE_KINDS(COW_STATE_KIND_WIDTH) + 1 };
#undef COW_STATE_KIND_WIDTH

/* HOW OFTEN EACH STATE UNIT WAS ASKED FOR AND HOW OFTEN IT RECORDED ONE — two LIFETIME COUNTS per kind, and
   they are a PAIR because a bare `made` of zero means three different things and only one of them is a defect:
   nothing ever reached that capture point under a running flow, or it was reached and the unit's own gate
   correctly refused (the object is flow-private, so there is no shared state to record), or the unit is broken.
   `asks` is the DENOMINATOR that separates the first from the second — it is raised at the CALL, before every
   gate, which is the recording point CLAUDE.md §AN-INVARIANT-OVER-A-GATED-OPERATION requires of a question
   about whether anyone asked; `made` is raised at the OUTCOME, because "were entries actually made" is what a
   capture's own prediction is about and no count of asks can answer it.
   THEY ARE NOT A RATIO AND THE PAIR MUST NOT BE DIVIDED. A walk yields many keys and captures ONCE — the dedup
   is the mechanism working — so `asks` legitimately runs far ahead of `made` on a healthy unit, and the only
   thing the pair separates is the zeroes. The identity that DOES hold is `made <= asks` for every kind, and it
   is asserted where an entry is made rather than left here, because that is the one place both are in hand.
   THE KIND IS AN INDEX INTO THIS FILE'S OWN LIST, ASKED FOR BY COUNT AND BY NAME so that a caller rendering
   them holds no list of its own: `cow_state_kind_count()` bounds the loop and `cow_state_kind_name()` spells
   the row, both expansions of COW_STATE_KINDS above. A kind outside the list is a DFAIL and not a blank row. */
int         cow_state_kind_count(void);
const char *cow_state_kind_name(int kind);
void        cow_state_kind_stats(int kind, long *asks, long *made);

/* What the delta swaps have cost so far: how many chain installs, how many entries they touched in total, and
   the worst single one. A switch is supposed to be O(divergence); this says what the divergence actually is. */
void cow_swap_stats(long *count, long *total, long *max);
/* One install in 64: how many were read, the entries they touched, and the distinct slots those entries name. An
   entry that names no slot (a coroutine's swap, a collection's record) counts as one of its own. */
typedef struct { long installs, entries, slots; } CowSwapSample;
CowSwapSample cow_swap_sample(void);
/* The entries a switch to `d` touches from the chain now installed: what cow_apply of it counts, and its head's. */
long cow_install_cost(const CowDelta *d);

/* WHICH COROUTINE-ACTIVATION SWAPS THE SESSION REACHED AND WHICH IT RECORDED — the `is_gendata` entry kind,
   split by its two sub-kinds (a GENERATOR object and an async resolve/reject CLOSURE) and by whether the
   producer was reached or an entry was actually made. LIFETIME COUNTS, so either half may be differenced
   across two samples; they are counts and not a ratio, because the gap means a different thing on each side
   and neither gap is a failure rate.
   IT IS A SEPARATE ACCESSOR FROM cow_state_kind_stats BECAUSE IT IS A SEPARATE ENTRY KIND. A gendata entry is
   not an `is_state` entry: it passes through neither cow_state_ask nor cow_state_entry_set, so no growth of
   cow.h's COW_STATE_KINDS list can ever make that pair speak for it, and a run in which the coroutine swap
   recorded nothing prints bytes there identical to one in which it carried the traffic.
   THE CALL HALF IS THE ONE THAT ANSWERS A ZERO, and it is why this is a pair rather than an entry count. An
   entry count of zero is two states that take opposite work — the producer was never reached, or it was
   reached and its own arm declined (no delta owns the swap) or deduped (a re-fork inside one flow) — and only
   the call count tells them apart. See the counters in cow.c for which gap belongs to which sub-kind. */
void cow_coro_swap_stats(long *gen_calls, long *gen_made, long *async_calls, long *async_made,
                         long *agen_calls, long *agen_made);

/* WHAT THE CHAIN IS HOLDING RIGHT NOW — the frozen segments still referenced and the entries in them. The swap
   counters above say what a SWITCH costs and say nothing about what is RETAINED, so a run whose frontier is
   four flows while its allocator holds gigabytes had no counter that could tell a chain nobody released from
   memory belonging somewhere else entirely. A segment is freed when its last holder drops it, so this number
   falling to nothing as flows finish is the whole claim that the structural sharing is also a lifetime. */
void cow_chain_stats(long *segs, long *entries);
/* …AND WHAT IT COSTS IN BYTES. The pair above counts segments and entries, which is the right unit for "is the
   sharing working"; the cold tier needs the other unit, because what it pages is bytes. Asked of this file
   rather than multiplied out by the caller: `sizeof(CowEntry)` is private, and a caller that guessed it would
   report a number that drifts the next time an entry kind is added. Entries on the disk tier are not counted. */
long cow_chain_bytes(void);
/* The chain's bytes by who stands on it, for a census at the RAM floor (engine.c's engine_floor_census): begin,
   add each resident delta's chain, then each stub's. A segment counts once, as resident when a resident chain
   reaches it, else under the first stub reaching it, its bytes split into its entries, the component bytes
   (HOST, BODY) and the component records (HOST_REC) they own. Allocates nothing. The records are also split by
   their owner's class (the first COW_SPLIT_REC_CLASSES classes met; the rest in `rec_other`), each with the records
   whose flow side equals their baseline: a write that left the record as it found it. A segment on the disk tier
   is read from what its move recorded, never from the tier, and its records are all in `rec_other`. */
#define COW_SPLIT_REC_CLASSES 48
typedef struct { uint32_t cls; long n, bytes, same_n, same_bytes; } CowRecClass;
typedef struct {
    long entries, pod, rec;
    int n_cls;
    CowRecClass cls[COW_SPLIT_REC_CLASSES], rec_other;
} CowChainBytes;
/* The component record entries freezes have frozen into segments (cow_delta_fork): their blocks' bytes in `rec`,
   and by owner class each class's entries and bytes, with those whose flow side equals their baseline. Only a write
   captures a record, so an equal pair is a write that put back what it found. Lifetime counts. */
const CowChainBytes *cow_rec_frozen(void);
void cow_chain_split_begin(void);
void cow_chain_split_resident(const CowDelta *d, CowChainBytes *acc);
void cow_chain_split_stub(const CowDelta *d, CowChainBytes *acc);
/* `d`'s head into `acc`: the delta and its entry and index arrays as blocks in c_alloc_live's unit
   (solver/c_alloc.h), and the component bytes and records its entries own, as a segment's are counted. */
void cow_delta_head_split(const CowDelta *d, CowChainBytes *acc);
/* A frozen segment's entries move to the disk tier (engine.h's EngineSpillStore) at the RAM floor, from a segment
   only written stubs stand on, and come back at the restore of a stub standing on it. Every chain a switch-in may
   apply is pinned by its owner (cow_delta_pin, +1 or -1, counted: each resident member's delta, the one a restore
   is switching in, each foreign world's), and so is the chain the heap shows, by cow.c; a pin reaches every segment
   of its chain; a pinned delta is not released. cow_chain_loose counts the segments whose entries are here that no pin reaches; cow_chain_spillable
   answers whether `d`'s chain holds one, and cow_chain_spill moves the nearest such one, false when there is none
   or the tier refused. The entries keep every reference they own, counted, so nothing they name is freed; they
   are read back only in this process. cow_chain_fill reads every segment of `d`'s chain back; a walk that only
   reads or releases a segment's entries reads it a chunk at a time. `out_stats`: segments on the tier now and
   their entries' bytes (gauges), and segments moved out and read back (lifetime). In a dev build the reach of a
   split census's marks (cow_chain_mark_resident, cow_chain_mark_installed) is the oracle for the pins'
   (cow_chain_spillable_marked). */
void cow_delta_pin(CowDelta *d, int by);
long cow_chain_loose(void);
/* A waiter on a chain none of whose segments is loose (the pager's chain index: flow.c's flow_chain_least sets a
   written stub aside on one). cow_chain_wait files `w` on `d`'s chain, which must not be spillable (asserted);
   when a segment of that chain next becomes loose (a pin's reach leaves it, or it is read back with none), cow.c
   unfiles `w` and calls cow_chain_woken with it, which the caller defines; cow_chain_unwait unfiles it earlier.
   Embedded in its owner, so no step allocates; a segment with a waiter in its subtree is not freed (its owner's
   delta holds it). */
typedef struct CowWait { struct CowWait *next, *prev; struct CowSeg *at; unsigned char filed; } CowWait;
void cow_chain_wait(const CowDelta *d, CowWait *w);
void cow_chain_unwait(CowWait *w);
void cow_chain_woken(CowWait *w);
#if APICLIENT_DEV
void cow_chain_mark_resident(const CowDelta *d);
void cow_chain_mark_installed(void);
bool cow_chain_spillable_marked(const CowDelta *d);
#endif
bool cow_chain_spillable(const CowDelta *d);
bool cow_chain_spill(const CowDelta *d);
void cow_chain_fill(CowDelta *d);
void cow_chain_out_stats(long *segs, long *bytes, long *spills, long *fills);

/* THE OBJECTS ONE DELTA HOLDS — every object value its head and its frozen chain own a counted reference to: a
   captured slot's owner and its base and current descriptors, a strong map record's operands, a component
   record's saved values (CowRecord's val_off) in both halves. For a head applied to the heap the current half is
   the live heap's, read as an unapply would read it. `visit` receives the segment the value is in
   (NULL for the head). `enter` is asked before each frozen segment, nearest first, and a false return skips that
   segment's entries, so a caller walking many flows can answer a shared segment once. Not walked: the engine's
   own state blobs (async, module, buffer, object and iteration state) and generator records, which a component
   record's census does not need. */
typedef bool (*CowSegEnter)(const void *seg, void *arg);
typedef void (*CowObjectVisit)(const void *seg, JSValueConst v, void *arg);
void cow_delta_objects(const CowDelta *d, CowSegEnter enter, CowObjectVisit visit, void *arg);

/* ONE FLOW'S OWN HEAD — the writes it has made since its last fork, which is the part of the heap delta that
   is NOT shared with any sibling and therefore the part a pager pays for once per parked flow. `bytes` is the
   delta's whole host allocation (the struct, its entry array at capacity, and its hash index). */
void cow_delta_head_stats(const CowDelta *d, long *entries, long *bytes);
/* The most entries one segment of `d`'s chain holds, and the largest block `d`'s storage asked the allocator for,
   in bytes asked: its head's entries and index, and the entries of each segment of its chain still here. */
long cow_delta_seg_entries_max(const CowDelta *d);
size_t cow_delta_block_max(const CowDelta *d);

/* The fork generation of what a cold resume rebuilds: its objects, and the fork every restored head stands past, so a
   restored member captures its writes to them. A session's own first generation is above it, so what a restored member
   creates is its own. */
#define COW_GEN_RESTORED (JS_FLOW_GEN_COMPILE + 1)

/* What a serialized copy of one parked delta's head would hold: entry by kind, the bytes of the host records it
   saved, and each value its flow-side half holds handed to `val` (a parked head, so `cur`). The unit is entries,
   not the host struct, because a serialized entry is a name and a value, not a CowEntry. */
typedef struct {
    long head, chain, segs, slots, cells, coro, maps, states[16], host_bytes, host_bytes_head;
    /* The distinct layouts of its component records that do not cross (`states`' hostRec row counts them all),
       up to the array's width; `host_recs_more` says a further one was met. */
    const CowRecord *host_recs[16];
    int host_rec_n, host_recs_more;
} CowSerialCensus;
/* Whether state kind `kind` is the component record's, whose census rows are named per layout. */
bool cow_state_kind_is_host_rec(int kind);
/* Whether a component record of layout `rec` has a cross-session form (its CowRecordCross), and the lifetime
   count of such records cow_state_cross_each has handed over. */
bool cow_host_rec_crosses(const CowRecord *rec);
long cow_host_rec_crossed(void);
/* …and of those, the records whose layout declares named fields (CowRecordCross's `names`). */
long cow_host_rec_named_crossed(void);
/* The first reached capture site whose layout is `rec` (`file`'s basename and its line), for a census row. */
void cow_host_rec_site_of(const CowRecord *rec, const char **file, int *line);
uint32_t cow_delta_fork_gen(const CowDelta *d);   /* the generation its last fork stamped (0: never forked) */
/* The kinds of entry a delta holds over its head and its whole chain, which a park's gap set reads off a member's
   heap (cold.c's park_member_gaps): `states` has bit k for an entry of state kind k, and `host_recs` lists the
   distinct component layouts that do not cross, head first and then the chain from the top, up to the array's
   width, `host_recs_more` saying a further one was met. A frozen segment's answer for itself and its chain is
   worked out at the first ask of a walk and kept on it for that walk, so a park reads each segment once, not once
   per member on it. A walk holds the thread and runs no flow between its begin and end; walks nest, an inner one
   sharing the outer's answers, and the kinds are asked only inside one. */
typedef struct {
    bool slots, cells, coro;
    uint32_t states;
    const CowRecord *host_recs[16];
    int host_rec_n;
    bool host_recs_more;
} CowDeltaKinds;
void cow_kinds_walk_begin(void);
void cow_kinds_walk_end(void);
void cow_delta_kinds(const CowDelta *d, CowDeltaKinds *out);
/* The census over the head alone, with the chain's entries and segments counted per segment and its entries
   neither read nor handed to `val`: a frozen segment is immutable and shared by every member standing on it, and
   its values were written before the member's last fork, so none is an object only the member holds. Every row
   but `head`, `chain` and `segs` is the head's. */
void cow_delta_head_census(const CowDelta *d, void (*val)(JSValueConst v, void *arg), void *arg,
                           CowSerialCensus *out);

/* A sold member's head, written and read back within the session (solver/engine.c's sale and its restore). The
   head is the part of a delta its member alone holds; the frozen chain below it stays referenced by the stub.
   An entry is written as its values, handed to `take` in entry order with a reference the callee owns, a
   closure cell's cell to `take_cell` the same way, an await continuation's per-flow activation to `take_act`
   borrowed (the caller's graph writes it, JSFlowGraphRoots.acts), and the rest of it as bytes. A target, a
   record layout and an activation the stub's values hold are written as the pointers they are, so the bytes are
   read only in the process that wrote them. Every kind but a property slot, a closure cell, a component's bytes
   or record, a shared async object's settlement and an await continuation's activation swap is unwritten:
   `gaps` names each such entry of a parked head ("delta map", "delta coroutine", "delta " and a state kind),
   and the write asserts there is none. Answers 0 with `*bytes` NULL when the allocator refused the bytes'
   storage; every value, cell and activation already handed over is the callee's either way. */
void   cow_delta_head_gaps(const CowDelta *d, void (*gap)(const char *kind, void *arg), void *arg);
size_t cow_delta_head_write(JSContext *ctx, const CowDelta *d, void (*take)(JSValue v, void *arg),
                            void (*take_cell)(void *cell, void *arg), void (*take_act)(void *act, void *arg),
                            void *arg, uint8_t **bytes);
/* The head freed and the chain kept: the delta then holds no entry of its own. The head is not applied. */
void   cow_delta_head_drop(JSContext *ctx, CowDelta *d);
/* The head rebuilt into a delta that holds none, from the bytes cow_delta_head_write wrote, the values read back
   in the order it handed them (`vals`, n of them), and the cells and activations it handed (`cells`, `acts`, all
   of them), whose references it takes. Returns how many values it took. */
int    cow_delta_head_read(JSContext *ctx, CowDelta *d, const uint8_t *bytes, size_t n, JSValue *vals, int n_vals,
                           void *const *cells, int n_cells, void *const *acts, int n_acts);

/* The cross-session writer's reads of a delta (solver/cold.c). A property slot entry: its index among the entries
   of its head or segment, whether the slot existed before the write, the recorded state of `cur` (COW_CUR_*), the
   owner, the key, and the two descriptors, all borrowed. Not covered: a cell, map, coroutine or state entry, which
   cow_slot_each skips (cow_state_cross_each, cow_map_cross_each and cow_cell_cross_each hand those that cross). */
typedef struct {
    int index, existed, cur_state;
    JSValueConst obj;
    JSAtom atom;
    const JSPropertyDescriptor *base, *cur;
} CowSlotView;
/* Each slot entry of `d`'s head (`seg` NULL; the head is not on the heap) or of frozen segment `seg`, in order. */
void cow_slot_each(const CowDelta *d, const void *seg, void (*visit)(const CowSlotView *v, void *arg), void *arg);
/* Each state entry of `d`'s head or of frozen segment `seg` whose kind has a cross-session form, as the values
   `put` takes (a reference each): the negated kind less one, the entry's index, the owner, then the kind's
   fields. A body's entered mark: its base and current bytes (-1 for a half holding none). A shared async
   object's settlement: for each half whether it holds a blob, then that blob's chunks (a length and its bytes
   four at a time) and values in JS_AsyncStateWrite's order. A component record whose layout crosses
   (cow_host_rec_crosses): its layout's name, its place, then for each half whether it holds a blob, then the
   blob's bytes as an ArrayBuffer with its value slots zeroed, and its values in `val_off` order.
   cow_state_kind_crosses says which kinds these are, so a census names the others. */
bool cow_state_kind_crosses(int kind);
void cow_state_cross_each(JSContext *ctx, const CowDelta *d, const void *seg, void (*put)(JSValue v, void *arg),
                          void *arg);
/* Each Set/Map record entry of `d`'s head or of frozen segment `seg`, as the values `put` takes (a reference
   each): -1 less cow_state_kind_count() (a lead no state kind takes), the entry's index, the collection, its
   operation (0 add, 1 overwrite, 2 delete), the position a delete's inverse restores (JS_MAP_POS_TAIL
   otherwise), its holding (0 strong, 1 weak, 2 weak with its key collected, a no-op either way it is applied),
   then for a held key the key, the value before and the value after (undefined where the operation has none).
   cow_map_crossed(weak) is the lifetime count of entries handed, strong (0) or weak (1). */
void cow_map_cross_each(JSContext *ctx, const CowDelta *d, const void *seg, void (*put)(JSValue v, void *arg),
                        void *arg);
long cow_map_crossed(int weak);
/* Each closure cell entry of `d`'s head or of frozen segment `seg`, as the values `put` takes and the cell
   `put_cell` takes (a reference each): -2 less cow_state_kind_count(), the entry's index, its recorded state, its
   base value, its current value (undefined while unrecorded), then the cell. */
void cow_cell_cross_each(JSContext *ctx, const CowDelta *d, const void *seg, void (*put)(JSValue v, void *arg),
                         void (*put_cell)(void *cell, void *arg), void *arg);
/* `d`'s nearest frozen segment and a segment's own base, NULL past the chain's end: identities, borrowed. */
const void *cow_delta_chain(const CowDelta *d);
const void *cow_seg_below(const void *seg);
/* Whether the heap shows the baseline: no chain installed and no head applied. */
bool cow_baseline_shown(void);

/* The cross-session read (solver/cold.c), the inverse of the four walks above: a frozen segment over `below`
   (NULL: the baseline), or a head over `chain`, rebuilt from the values and cells one record's walks handed, in
   their order (`vals`, `cells`, borrowed: each entry takes its own references), and the entry count the writer stated
   (cow_entry_count). Every field must have its walk's type and every index must be within the count once; a record
   that does not is refused with CHECK. NULL, with the kind this reader has none for in `gap`, for an entry no walk
   writes (`entry unwritten`) or a weak entry whose key was collected. The segment holds one reference (cow_seg_cross_release); the head is a delta of its own
   (cow_delta_release), unapplied, whose fork generation is `fork_gen`. */
int         cow_entry_count(const CowDelta *d, const void *seg);
const void *cow_seg_cross_read(JSContext *ctx, const void *below, const JSValue *vals, int n, void *const *cells,
                               int n_cells, int count, const char **gap);
CowDelta   *cow_delta_cross_read(JSContext *ctx, const void *chain, const JSValue *vals, int n, void *const *cells,
                                 int n_cells, int count, uint32_t fork_gen, const char **gap);
void        cow_seg_cross_release(JSContext *ctx, const void *seg);

#endif
