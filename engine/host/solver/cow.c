/* Per-flow swappable COW delta — see cow.h. */
#include "solver/cow.h"
#include "solver/reclaim.h"   /* the engine's own allocations ask for a flow back before they fail */
#include "solver/engine.h"    /* the disk tier a frozen segment's entries move to (engine_spill_*) */
#include "solver/cold.h"      /* a freed segment's park name is forgotten (cold_heap_seg_freed) */
#include "solver/c_alloc.h"   /* a head's own blocks, for the RAM floor's census */
#include "check.h"
#include "solver/paged.h"
#include "solver/buckets.h"
#include "solver/static_guard.h"   /* the browser statics are read-only while a capture route is current */
#include <malloc.h>   /* malloc_usable_size: the split census's component-block bytes */
#include <stdlib.h>
#include <string.h>
#include "solver/bookkeeping.h"   /* what a switch walks, in dev builds */
#include "solver/cow_audit.h"   /* a write no delta takes, told to an audited turn */

/* ONE CAPTURED SLOT IS TWO STATES OF IT, AND A STATE IS A PAIR: does the slot EXIST, and — only then — what
   DESCRIPTOR does it hold. The baseline's pair is (existed, base), read once at capture and restored by unapply;
   the running flow's is (cur_state, cur), read at unapply and replayed by apply. The round trip IS those two
   pairs, which is why each is asserted where it is read.
   THE STATE IS A §6.2.6 PROPERTY DESCRIPTOR AND NOT A VALUE, which is what it used to be. A slot is
   {[[Value]],[[Writable]]} XOR {[[Get]],[[Set]]}, both carrying [[Enumerable]] and [[Configurable]], and an
   entry that held only the value could express NONE of the rest: a flow's `Object.freeze(shared)` came back
   still frozen because the unapply had no attributes to widen; a flow's `Object.defineProperty(shared,"x",{})`
   — whose C/W/E all default to false — created a slot no delete could remove, so the flow's own creation stood
   in the baseline for every sibling; and an accessor slot could only ABORT, on both sides, because half a
   record cannot say which shape a slot is in. It is JSPropertyDescriptor, the engine's own record for exactly
   this, so the read fills one and the write consumes one with nothing packed or unpacked in between; the
   accessor bit inside `flags` IS the kind field, so there is no second `is_accessor` spelling to drift from it.
   THE FLOW'S HALF OF THE PAIR HAD NO ABSENT CASE, and `cur` alone cannot spell one. So a flow's own
   `delete obj.x` unapplied correctly — the baseline value came back — and then replayed on apply as
   `obj.x = undefined`: the property came back with it, `'x' in obj` answered true inside the very flow that
   deleted it, and two flows disagreed about the SHAPE of shared state, which is the isolation this file exists
   to provide. The same hole swallowed every capture whose write never landed (the hook runs BEFORE the write,
   and delete_property's runs before it even knows the slot is there), each of which apply turned into a
   property nobody ever created.
   One field with three states, so "recorded, but neither present nor absent" cannot be written down:
     COW_CUR_UNRECORDED — this flow has not been switched out since the capture, so there is nothing to replay.
     COW_CUR_ABSENT     — the flow does NOT own the slot. Apply DELETES it; `cur` is undefined and carries
                          nothing, which the DCHECK at the recording point holds it to.
     COW_CUR_PRESENT    — the flow owns the slot with value `cur`, which apply writes.
   The baseline's pair needs no UNRECORDED: a capture reads it before it returns. */
enum { COW_CUR_UNRECORDED = 0, COW_CUR_ABSENT = 1, COW_CUR_PRESENT = 2 };
/* A delta entry is EITHER a property slot (vref==NULL: obj/atom/existed) OR a closure cell (vref!=NULL: the
   shared JSVarRef, whose value is read/written via JS_VarRefGet/SetValue; obj/atom/existed unused). base/cur
   hold the baseline/flow states either way — a CELL is not a property, so only their `.value` is its state and
   the attributes stay zero (the cell arms assert that). A cell has no ABSENT state — it holds a value or does
   not exist at all — so its cur_state is only ever PRESENT, and apply asserts that rather than assuming it. */
/* A THIRD entry kind (is_gendata) swaps a shared COROUTINE object's execution-state pointer per flow: obj is
   the object, g0 its original state, g1 the per-flow clone (owned by this delta). Apply installs g1, unapply
   restores g0 — a fixed toggle, no cur/base value tracking. THREE OBJECT KINDS share it because they are one
   concept — "which activation does this shared object name while I run" — and differ only in the setter: a
   GENERATOR object (is_gendata=1), an async resolve/reject CLOSURE (is_gendata=2), whose activation is
   consumed by being resumed, and an ASYNC GENERATOR object (is_gendata=3). */
/* A FOURTH entry kind (is_map=1) is a reversible Set/Map record mutation by this flow (an UNDO-LOG entry, not a
   deduped slot): obj is the Set/Map, base.value holds the record's key, cur.value its new value, map_old its
   prior value — a record is a key and a value and has no attributes, so the descriptors' other fields stay zero.
   map_op selects the inverse pair — ADD (apply re-adds, unapply deletes), OVERWRITE (apply sets cur, unapply
   restores map_old), DELETE (apply deletes, unapply re-adds map_old). Entries replay forward on apply and invert
   in reverse on unapply, so a sequence of mutations to the same key reconstructs correctly with NO dedup and no
   SameValueZero key-hashing. Never slot-keyed (kept out of the hash index, like gendata).
   map_pos is WHERE a re-added record goes, and it is the fourth thing a record's state is made of: a Set/Map
   iterates in INSERTION order and that order is observable, so a DELETE whose inverse APPENDS rebuilds a
   different collection — `m.delete('a')` on ['a','b','c'] unapplied to ['b','c','a'], and a clear() came back
   reversed. A DELETE carries the position it was removed from; an ADD and an OVERWRITE carry JS_MAP_POS_TAIL,
   which is the append an add replays and the nothing an overwrite places (its record is already there).
   A WEAK collection's entry holds NONE of those three in its own fields: base.value, cur.value and map_old stay
   UNDEFINED and map_weak holds a cell registered on the key instead, because a dup of a WeakMap key would be the
   one counted reference in the system and would keep every key the collection has ever seen alive for the
   session, once per flow. Read the three through cow_map_key/_base/_cur and never off the fields, and ask
   cow_map_live first: a weak entry's key can be collected while the entry still stands, and the entry is then a
   NO-OP rather than an error, since an unreachable key is a record no arm can look up. map_pos is
   JS_MAP_POS_TAIL for every weak entry, asserted at the capture and again in the engine, because a weak
   collection is not iterable and so has no observable order for an inverse to restore. */
/* A FIFTH entry kind (is_state=1) is an opaque STATE BLOB over internal fields no property hook can see:
   a_base is the baseline state this flow found, a_cur the state this flow produced (saved at unapply, replayed
   at apply) — the same base/cur shape as a property slot. THREE TARGETS share it because they are one concept,
   "the state of this thing before this flow changed it", and `state_kind` says which:
     COW_STATE_ASYNC  — a shared ASYNC object's settlement (obj is the promise, or the resolving function whose
                        already_resolved latch it is; target unused).
     COW_STATE_MODULE — a MODULE record's EVALUATION state (target is the record; obj unused, a module is not a
                        JSObject). Its bindings are closure cells cell_write already captures; what was missing
                        is the state deciding whether a flow evaluates AT ALL, so the first flow to import a
                        chunk left it EVALUATED for every sibling and the siblings read TDZ exports.
     COW_STATE_HOST   — a BROWSER COMPONENT's own mutable C record (target is the bytes, a_len their count; obj
                        is the JS object that owns them, held so the storage outlives this delta). A component
                        that keeps state in its class opaque — Response's body-used latch is the first — writes
                        it where no property hook can see, so one arm of a fork consumed the reply for its
                        sibling and the sibling's own read threw. The field is not a JSValue and there is no
                        engine call that saves it, so the blob IS a byte copy; everything else about the entry
                        is what the other two targets already do.
   `state_kind` rather than a nullness test on the target: a third target cannot be told from the second by
   asking whether a pointer is set, and a fourth could not be told from any of them.
   KEYED ON (state_kind, state_key) IN THE HASH INDEX, like a slot and a cell and unlike gendata and map.
   `state_key` is the thing whose state this is and is the entry's IDENTITY — `target` for the three kinds
   that have one (MODULE, HOST, HOST_REC), the object pointer for the FOUR that do not (ASYNC, BUFFER,
   OBJECT, ITER) — and it is a SECOND field rather than a reader over `target` because a reader would have to
   be a per-kind list somewhere, which is the third copy this file's X-macro exists to prevent, and because
   one of those four must not be given a raw pointer to name at all (a buffer's storage is freed by a detach
   and reallocated by a resize, which is why that entry names the buffer OBJECT). It is written by cow_state_entry_set and by nothing else, so it cannot
   be set after the entry is filed. Each is still captured once per flow; what changed is the COST of
   asking, which was a linear scan of the whole head at every reach. */
#define COW_MAP_ADD       0
#define COW_MAP_OVERWRITE 1
#define COW_MAP_DELETE    2
/*   COW_STATE_HOST_REC — a component record that OWNS JSValues (target is the record, `rec` its layout). The
 *                        byte arm above cannot serve it: a memcpy of a JSValue makes a reference it does not
 *                        count, so the next restore frees a value the blob still names. See cow.h.
 *   COW_STATE_BUFFER   — an ARRAY BUFFER's whole STORAGE STATE (obj is the buffer object; target and a_len
 *                        unused). A typed array's elements are not JSValues and not slots — they are raw bytes
 *                        in an ArrayBuffer — so `ta[i] = v`, fill, copyWithin, set, sort, reverse, DataView's
 *                        setters and Atomics all wrote where no capture could see them. It is not the HOST byte
 *                        arm above even though both copy bytes: that one holds a raw `target` pointer into a
 *                        record whose owner never moves it, while an ArrayBuffer's storage is FREED by a detach
 *                        and REALLOCATED by a resize, so this entry names the buffer OBJECT and asks the engine
 *                        for its state at each save and restore (JS_BufferStateSave/Restore/Free). Why the unit
 *                        is the bytes and not the element is in cow.h.
 *                        THE EXTENT IS IN THE SAME BLOB AS THE BYTES, and it was in no blob at all: the entry
 *                        held `a_len` bytes read off the buffer, so a `resize`/`grow` left it describing a
 *                        length the buffer no longer had and a `transfer`/detach left it naming freed storage,
 *                        and the mutation hook could only ABORT. Giving the extent a SECOND entry over the same
 *                        buffer is not the fix — two entries have an ORDER, and an apply that replays this
 *                        flow's bytes before its length puts bytes into an extent they do not fit. So one blob
 *                        holds both, the two capture points are one capture, and a flow that reaches any part
 *                        of a buffer's storage may write any other — the same argument COW_STATE_OBJECT makes
 *                        for its three fields. The blob is the engine's because it must allocate and free
 *                        storage and it holds a counted reference on the views whose cached window a resize
 *                        does not re-derive.
 *   COW_STATE_OBJECT   — a JSObject's OWN state (obj is the object; target unused): its EXTENSIBLE bit, its
 *                        PROTOTYPE, and its [[PrimitiveValue]]/[[DateValue]]/[[ErrorData]] internal slot. Not
 *                        a property and not the class's opaque record, so no hook here could see any of them:
 *                        `Object.freeze(sharedCfg)`, `Object.setPrototypeOf(shared, x)` and `d.setHours(0)` on
 *                        a baseline Date were each permanent for every sibling — and the prototype one is what
 *                        makes an exploration arm's PROTOTYPE-POLLUTION gadget visible to the arm that must not
 *                        see it. ONE kind for the three because they are one object and a flow that reaches any
 *                        of them may write any of them; the blob is the engine's (JS_ObjStateSave) because two
 *                        of the three are engine-internal and each owns a reference.
 *   COW_STATE_ITER     — an ITERATION RECORD's state (obj is the ITERATOR object; target unused): the cursor in
 *                        the engine's own class opaque that says how far through a walk this object is. Neither
 *                        a property nor one of COW_STATE_OBJECT's three fields, so nothing here could see it
 *                        advance — and an iterator is the last object anyone suspects, because it looks purely
 *                        flow-private. It is not: a snapshot fork COPIES THE FRAME, clone_susp_frame dups every
 *                        operand stack slot, and a JSValue is a REFERENCE, so both arms walk ONE record. Each
 *                        arm's advance then moved the other's and the two SPLIT one enumeration between them,
 *                        each reporting a proper subset with no abort anywhere — a wrong answer rather than a
 *                        crash, on the shape §Solver-half makes routine, since an iteration over unknown input
 *                        forks each iteration as its own parkable flow.
 *                        IT IS NOT COW_STATE_HOST_REC EVEN THOUGH BOTH ARE A CLASS'S OPAQUE RECORD, and the
 *                        difference is who can see the layout. That one takes a caller-supplied offset list and
 *                        the caller is a browser component that owns its struct; these records are the
 *                        ENGINE's and their structs are private to quickjs.c, so there is no caller anywhere
 *                        who could supply the offset list. That reason covers every iterator kind. The for-in
 *                        record adds the sharper one, which would hold even if the layouts were public: what it
 *                        owns is an ATOM, which `val_off` cannot name at all, so the byte-copy-plus-dup arm
 *                        would take a reference it never counted. So the blob is the engine's
 *                        (JS_IterStateSave/Restore/Free), exactly as COW_STATE_OBJECT's is and for the same
 *                        reason.
 *   THE IDS THEMSELVES ARE ONE LIST IN cow.h (COW_STATE_KINDS) and the enum below is an expansion of it, as
 *   the census row's names and that row's width are. This banner stays here because it is the ARGUMENT for
 *   each unit rather than a list anybody indexes — the two are not two copies of one thing, and a kind added
 *   to the list gets its id, its name and its width without anyone editing three places. */
#define COW_STATE_KIND_ID(id, name) COW_STATE_##id,
enum { COW_STATE_KINDS(COW_STATE_KIND_ID) COW_STATE_KIND_N };
#undef COW_STATE_KIND_ID
typedef struct { JSValue obj; JSAtom atom; int existed; JSPropertyDescriptor base; JSPropertyDescriptor cur;
                 int cur_state; void *vref;
                 int is_gendata; void *g0; void *g1; int is_map; int map_op; int map_pos; JSValue map_old;
                 uint64_t map_ord;   /* the ordinal its record keeps through every swap (JS_MapAddRecord), 0 until one */
                 JSCowWeakRef *map_weak;
                 int is_state; int state_kind; void *state_key;
                 void *target; size_t a_len; void *a_base; void *a_cur;
                 const CowRecord *rec; } CowEntry;
/* A delta's or a segment's entries, in page-sized leaves (solver/paged.h), so a head that touches any number of
   shared slots asks the allocator for no block over a page; an entry's index is its capture order. The open-addressing
   index over a head is paged the same way (slot -> entry index + 1, 0 empty), and a segment on the disk tier names
   its entries by one store key per leaf. Growth goes through cow_delta_calloc, which asserts a capture scope. */
static void *cow_delta_calloc(size_t k, size_t n);
PAGED_DEFINE(CowEntries, CowEntry)
PAGED_DEFINE(CowSlots, int)
PAGED_DEFINE(CowKeys, uint64_t)
#define COW_ENTRIES_INIT ((CowEntries){ PAGED_INIT(CowEntry, cow_delta_calloc) })
#define COW_SLOTS_INIT ((CowSlots){ PAGED_INIT(int, cow_delta_calloc) })
#define COW_KEYS_INIT ((CowKeys){ PAGED_INIT(uint64_t, reclaim_calloc) })
#define COW_E(d, i) CowEntries_at(&(d)->e, (size_t)(i))

/* EVERY FIELD OF A NEW ENTRY, IN ONE PLACE. Eleven producers each spelled the whole struct out, which is a list
   that drifts exactly as §Architecture's hand-copied `_install` lines do: a field added to the struct is a field
   ten of them do not mention, and the one that forgets it hands the swap a value nobody wrote — a JSValue read
   as whatever the last entry at that address held. Each producer now writes only the fields ITS KIND owns, and
   what a kind leaves alone is a positive statement (a cell has no attributes; a map record has no atom) rather
   than a hole. */
static void cow_entry_init(CowEntry *e) {
    memset(e, 0, sizeof *e);
    e->obj = JS_UNDEFINED;
    e->atom = JS_ATOM_NULL;
    e->base.value = e->base.getter = e->base.setter = JS_UNDEFINED;
    e->cur.value = e->cur.getter = e->cur.setter = JS_UNDEFINED;
    e->map_old = JS_UNDEFINED;
    e->map_pos = JS_MAP_POS_TAIL;   /* an add appends; only a DELETE's inverse has a place to put a record back */
    e->cur_state = COW_CUR_UNRECORDED;
    e->state_kind = COW_STATE_ASYNC;
}
/* A MAP ENTRY'S THREE OPERANDS, WHICHEVER KIND OF COLLECTION IT IS. A STRONG entry dups the key and both
   values into its own descriptors; a WEAK one may not (it would be the only counted reference to a key the
   collection itself holds uncounted — see quickjs.h's JSCowWeakRef), so it holds a cell registered on the key
   and reads them back through that. Three readers and a liveness test rather than a branch at each of the four
   sites, because the sites differ in WHICH operand they want and not in how a weak entry is read.
   A DEAD CELL IS NOT AN ERROR AND NOT A LOSS: the key has been collected, so nothing can look the record up
   again, and a restore that would re-add it and one that would remove it are equally unobservable. The three
   readers refuse a dead cell (the engine asserts it) and every caller asks cow_map_live first. */
static int cow_map_live(const CowEntry *e) {
    return e->map_weak == NULL || JS_CowWeakRefLive(e->map_weak);
}
static JSValueConst cow_map_key(const CowEntry *e) {
    return e->map_weak ? JS_CowWeakRefKey(e->map_weak) : (JSValueConst)e->base.value;
}
static JSValueConst cow_map_base(const CowEntry *e) {   /* what an UNAPPLY writes back */
    return e->map_weak ? JS_CowWeakRefBase(e->map_weak) : (JSValueConst)e->map_old;
}
static JSValueConst cow_map_cur(const CowEntry *e) {    /* what an APPLY writes */
    return e->map_weak ? JS_CowWeakRefCur(e->map_weak) : (JSValueConst)e->cur.value;
}

/* ONE STATE, DUPLICATED — a restore hands the slot write a descriptor it CONSUMES, and the entry must still
   hold its own for the next switch. Every owned half is dup'd; which halves are live is the flags' business
   and not this function's, because an absent half is JS_UNDEFINED and a dup of that is free. An Array's element
   storage is no attribute of its `length` slot, so it is left to cow_storage_put. */
static JSPropertyDescriptor cow_desc_dup(JSContext *ctx, const JSPropertyDescriptor *d) {
    JSPropertyDescriptor c;
    c.flags = d->flags & ~JS_PROP_DENSE_STORAGE;
    c.value = JS_DupValue(ctx, d->value);
    c.getter = JS_DupValue(ctx, d->getter);
    c.setter = JS_DupValue(ctx, d->setter);
    return c;
}
/* A slot just read off the heap, with the element storage of the Array whose `length` it is (JS_ArrayStorage). */
static void cow_desc_note_storage(JSContext *ctx, const CowEntry *e, JSPropertyDescriptor *d) {
    if (JS_ArrayStorage(ctx, e->obj, e->atom) > 0) d->flags |= JS_PROP_DENSE_STORAGE;
}
/* The element storage one side of a `length` entry holds, put on the heap. */
static void cow_storage_put(JSContext *ctx, const CowEntry *e, const JSPropertyDescriptor *d) {
    if (e->is_gendata || e->is_state || e->is_map || e->vref || JS_ArrayStorage(ctx, e->obj, e->atom) < 0) return;
    JS_ArraySetStorage(ctx, e->obj, (d->flags & JS_PROP_DENSE_STORAGE) != 0);
}
static void cow_desc_free(JSContext *ctx, JSPropertyDescriptor *d) {
    JS_FreeValue(ctx, d->value);
    JS_FreeValue(ctx, d->getter);
    JS_FreeValue(ctx, d->setter);
    d->flags = 0;
    d->value = d->getter = d->setter = JS_UNDEFINED;
}

/* WHAT THIS FILE IS DOING TO THE HEAP RIGHT NOW — TWO DEPTHS, WHERE ONE FLAG ANSWERED BOTH QUESTIONS AND WAS
   CLEARED BY ITS OWN NESTED USER.
 *
 * `g_capturing` was a single int, set to 1 by every capture AND by every swap and written back to 0 — a
 * LITERAL — at each of their exits. That is sound until one of them runs inside another, and one of them does:
 * growing a delta asks reclaim_realloc, which SELLS THE FRONTIER'S TAIL (solver/reclaim.h), and the sale runs
 * flow_release and therefore cow_delta_release from inside cow_room_for_one — whose exit then wrote 0 over the
 * 1 the capture had set. From that line to the end of the capture the page's write hooks were ARMED with the
 * running flow's delta current, which is precisely the state cow_room_for_one's own comment says nothing here
 * is written to meet: a capture raised inside the sale appends an entry to the very array being grown, and the
 * publish that follows overwrites it with a pointer into the array realloc has freed.
 *
 * TWO NUMBERS BECAUSE THEY ARE TWO FACTS. "Do not re-capture, this is our own read or restore" is what both
 * used to say and is all a swap can say. "A capture has READ the heap and has not yet written down what it
 * read" is what only a capture can say, and it is the fact the sale has to respect — asserted at
 * cow_install_chain, the one place the applied chain moves. DEPTHS rather than flags, so a nested user puts
 * back what it found by construction instead of by remembering to.
 *
 * AND THIS IS WHY THE CAPTURES DISAGREE ABOUT ORDER AND DO NOT HAVE TO AGREE. Three read the state they are
 * capturing BEFORE the entry is reserved (prop_write's baseline descriptor, async_state's settlement,
 * module_eval's status) and five read it AFTER (host_state's bytes, host_record's fields, obj_state's blob,
 * the buffer's bytes, the closure cell's value) — and cow_capture_buffer does both, taking the LENGTH before
 * and the BYTES after, which is why its save CHECKs that the two agree. Both orders put a SALE between the
 * read and the entry, so neither order is the safe one and marching them all into one order would buy nothing.
 * What makes both correct is that a sale cannot change what the read saw, and that is two facts, each already
 * a construction:
 *   - it never touches the RUNNING flow's delta. engine_reclaim_tail sells flow_worst(flow_running()) and
 *     asserts the flow it picked is not the running one, so the entry array a capture is growing and the
 *     entries it is reading are not memory the sale can free.
 *   - it cannot move the APPLIED CHAIN. The installed segment is the running delta's own base and every delta
 *     holds one counted reference on its base, so a release's dying prefix — which stops at the first segment
 *     whose refcount is not 1 — can never reach it, and cow_install_chain is therefore never entered from
 *     inside a sale.
 * That second one is a proof about refcounts, which is exactly the kind of statement that stops being true
 * without anyone noticing, so it is held by the DCHECK at cow_install_chain rather than by this paragraph. */
static int g_capturing;   /* a capture is between its READ of the heap and the entry it writes that read into */
static int g_swapping;    /* one of this file's own heap operations (apply / unapply / fork / release) is running */

/* The hooks' one question. A page write arriving while either is up is this file's own read or restore wearing
   the page's hook, never the page's write, so it is dropped — the single test every hook here opens with. */
static int cow_hooks_off(void) { return g_capturing > 0 || g_swapping > 0; }

/* A parked flow's teardown runs while that flow is not switched in: the world current then is the running
   flow's, or the baseline at a rest point. Whatever the freed flow wrote lives in its own delta and goes with
   it, so its teardown writes no slot of any world. The engine's own records are no world's: a teardown may write one
   inside cow_engine_write_begin's bracket, which no delta captures (pending.c gives back the heap of a record whose
   last reader the flow was). Counted so the write hooks below can refuse any other. */
static int g_releasing;
void cow_release_scope_begin(void) { g_releasing++; }
void cow_release_scope_end(void)
{
    DCHECK(g_releasing > 0, "a flow-release scope was closed that was never opened");
    g_releasing--;
}
#define COW_REFUSE_RELEASE_WRITE(what)                                                                      \
    DCHECK(g_releasing == 0 || g_engine_write_depth != 0,                                                   \
           "a parked flow's teardown wrote " what " — it runs in another flow's world, or in the baseline " \
           "at a rest point, never its own; what it entered goes with its delta, so the teardown gives "    \
           "back references and writes nothing")

/* A compile stint is no world's act (quickjs.h's JS_FlowInCompileStint): it writes only what a stint created, and
   what a stint created no world writes. Asked at every hook that names the object written, ahead of the route
   test, since a stint runs with the route off. */
#define COW_CHECK_COMPILE_STINT(obj, what)                                                                      \
    do {                                                                                                        \
        DCHECK(!JS_FlowInCompileStint() || JS_ObjFlowGen(obj) == JS_FLOW_GEN_COMPILE,                           \
               "a compile stint wrote " what " of an object no stint created — the parse reached state of the " \
               "world it runs in; build the value from the source bytes alone");                                \
        DCHECK(JS_FlowInCompileStint() || JS_ObjFlowGen(obj) != JS_FLOW_GEN_COMPILE,                            \
               "a world wrote " what " of an object a compile stint created — a parse product is shared by "    \
               "every world that reaches its bytes; give the world its own object at the site that wrote");     \
    } while (0)
/* And the hooks that name no object: a stint reaches none of them. */
#define COW_REFUSE_COMPILE_STINT(what)                                                                          \
    DCHECK(!JS_FlowInCompileStint(), "a compile stint changed " what " — a compile runs no code and changes no " \
                                     "state of any world")

static void cow_capture_begin(void) { g_capturing++; }
static void cow_capture_end(void) {
    DCHECK(g_capturing > 0,
           "a capture scope was closed that was never opened — the hooks are armed from here on with the "
           "running flow's delta current, so the next allocation that sells a flow can re-enter this file "
           "through the page's write hook and append to an array it is in the middle of growing");
    g_capturing--;
}
static void cow_swap_begin(void) { g_swapping++; }
static void cow_swap_end(void) {
    DCHECK(g_swapping > 0,
           "a swap scope was closed that was never opened — an apply or unapply's own writes to the heap would "
           "then be captured back into the delta they are restoring");
    g_swapping--;
}

/* THE DELTA'S OWN STORAGE, GROWN THROUGH ONE FUNCTION — the entry array and the hash index over it, which are
   the two allocations this file makes for a delta and therefore the two that can SELL A FLOW from inside the
   ask. The scope is asserted HERE and not at the producers, because this is the line every producer already
   goes through: a seventh capture written tomorrow does not get to choose whether it opens the scope, it
   aborts at its first entry. */
static void *cow_delta_calloc(size_t k, size_t n) {
    DCHECK(g_capturing > 0,
           "a COW delta grew its own storage outside a capture scope — this allocation can SELL A FLOW, and a "
           "sale runs the scheduler's release path with the page's write hooks ARMED, so a capture raised "
           "inside it appends an entry to the very array this call is growing and the caller's publish then "
           "overwrites it with a pointer into the array realloc just freed");
    return reclaim_calloc(k, n);
}

/* forked = has this flow snapshot-forked a sibling yet? Until it has, every object it CREATED (flow_local) is
   truly private — no other flow can observe it — so capturing its mutations is pure waste (keeps the delta
   O(shared baseline touched), not O(the run's transients). Once forked, the snapshot shares the frame's
   flow_local objects with the sibling, so their mutations become cross-flow state and MUST be captured. */
/* fork_gen = the fork GENERATION this flow last forked at (0 = never forked). An object is SHARED with a sibling
   iff it existed at that fork (JS_ObjFlowGen(obj) <= fork_gen); an object created AFTER (flow_gen > fork_gen) is
   flow-PRIVATE — never captured, keeping the delta O(shared-state-touched), not O(the run's transients). A single
   "forked" bit could not distinguish a pre-fork shared object from a post-fork private one, so it over-captured
   every post-fork transient (a delta bloat that violates the O(shared-state) invariant). */
/* hash/hash_cap: an open-addressing index over the entries (slot key -> entry index +1; 0 = empty) so a capture
   dedups in O(1). Without it the dedup was an O(n) linear scan — O(n^2) to build a delta that touches n distinct
   shared slots (a flow mutating many shared globals/objects). Rebuilt on entry-array grow and on fork. */
/* THE HEAP'S BASE CHAIN — a mutable HEAD over IMMUTABLE, refcounted, structurally-shared segments, which is
   what the DOM half has had all along and what this file's header has claimed all along without doing it: the
   fork COPIED every entry, duplicating each value and CLONING each async blob, so N sibling flows each carried
   the whole history and every switch between them replayed all of it. A frozen segment is never written again,
   so two flows that reach the same segment agree about everything from there down and neither the fork nor the
   swap has to look at it. */
/* `out` is 1 while the segment's entries are on the disk tier and `e` is empty (cow_chain_spill), 0 while they are
   here. The store key of each leaf there is `key0` for a segment of one leaf and `keys` (made with the segment, so a
   move at the floor allocates nothing) for a longer one.
   `out_split` is their component bytes and records, taken at the move, so a census reads a moved segment without
   reading the tier: its entries are frozen and the blocks they own stay here. `pin` counts the pinned deltas based
   on it and the segments based on it that a pin reaches (cow_delta_pin), so a pin reaches it exactly while `pin`
   is non-zero, and reaches every segment below one it reaches. `kid` and `sib_*` link the segments based on it;
   `waiters` are the CowWaits filed at a delta based on it, and `wsub` counts those plus the segments based on it
   whose own `wsub` is not zero, so it is not zero exactly while a waiter is filed at it or above it, and a filing
   or an unfiling changes the counts only up to the first segment whose answer does not change. */
typedef struct { long pod, rec, rec_n; } CowSegSplit;
/* `depth` is the segment's height in its chain, 1 at the bottom, written at birth (cow_seg_born), so a switch finds
   the common ancestor in what the two chains diverged by (cow_seg_common), never in their depth. */
/* The kinds of entry a segment and the chain below it hold (cow.h's CowDeltaKinds), worked out at the first ask of
   a kinds walk and kept for that walk (`gen` its generation, 0 for none): the entries and the base never change,
   but whether a component record crosses reads state a flow can change. `recs` are the distinct layouts that do
   not cross, `rec_n` of them up to CowDeltaKinds' width, owned where `recs_own` and otherwise the base's array,
   worked out earlier in the same walk. */
typedef struct {
    uint64_t gen;
    uint32_t states;
    uint8_t slots, cells, coro, rec_n, recs_more, recs_own;
    const CowRecord **recs;
} CowSegKinds;
typedef struct CowSeg { CowEntries e; int n; int depth; struct CowSeg *base; int refcount; uint32_t split; int out;
                        uint64_t key0; CowKeys keys;
                        CowSegSplit out_split; int pin; struct CowSeg *kid, *sib_prev, *sib_next;
                        CowWait *waiters; long wsub; CowSegKinds kinds; } CowSeg;
/* head_applied: IS THIS DELTA'S HEAD ON THE LIVE HEAP RIGHT NOW. `g_cow_installed` states that for the frozen
   CHAIN and nothing stated it for the HEAD, so two functions here asked `g_current` instead — and `g_current`
   is a ROUTE ("where do captures go"), not an applied-state. The two are one fact only while the scheduler is
   inside a flow's turn, and this file documents TWO windows in which they are not: engine_sched_step takes the
   route off at a slice exit while §scheduler requires the yield to keep the running flow SWITCHED IN, and
   cow_engine_write_begin nulls it for the length of a bookkeeping write. In both, a delta whose head is on the
   heap answers "not applied", which is the §A-PREDICATE-THAT-ANSWERS-TWO-QUESTIONS shape: the strict question
   (the route) decided it and the loose one (applied-ness) was refused with nothing to say it was ever asked.
   The consequences are not symmetric and neither is loud. A fork that answers NO about an applied delta
   freezes a segment WITHOUT unapplying it — so the segment's `cur` is whatever its last unapply left, stale by
   everything the flow has written since — and leaves `g_cow_installed` naming a chain the freeze moved out
   from under it. A release that answers NO frees an applied head, which is the state cow.h calls catastrophic
   in its own words. So the delta states it, both ends assert it, and the proxy is gone rather than kept
   beside it. */
struct CowDelta { CowEntries e; int n; uint32_t fork_gen; CowSlots hash; int hash_cap; CowSeg *base;
                  int head_applied; int pins; };

/* THE CHAIN CURRENTLY APPLIED TO THE HEAP — a property of the heap, not of any flow, exactly as the DOM's is of
   the document. A switch moves it to the incoming flow's chain by walking to the two chains' lowest common
   segment and touching only what lies above; the shared suffix is left alone. The heap is the chain's owner while
   it shows it: it pins it (cow_installed_set), so no chain spill moves a segment an unapply will read, whoever
   owned the chain before. */
static CowSeg *g_cow_installed = NULL;
/* WHAT THE CHAIN IS HOLDING — see cow.h. Counted at the two points a segment's lifetime begins and ends (the
   fork that freezes one, and the unref that frees it), so the pair cannot drift from the thing it counts. */
static long g_seg_live, g_seg_entries_live;
/* …and of those, the segments whose entries are on the disk tier, with their entries, and the moves each way. */
static long g_seg_out, g_seg_out_entries, g_seg_spills, g_seg_fills;
/* …and the segments whose entries are here that no pin reaches (cow_chain_loose). */
static long g_seg_loose;

/* A pin's reach over a chain (cow_delta_pin): `s` gains or loses one holder, and a segment whose count leaves or
   reaches zero passes the change to the one below it. A segment whose entries are here counts in `g_seg_loose`
   exactly while its count is zero. */
static void cow_seg_loosed(CowSeg *x);
static void cow_seg_reach_add(CowSeg *s) {
    for (; s; s = s->base) {
        if (s->pin++ > 0) return;
        if (!s->out) g_seg_loose--;
    }
}
static void cow_seg_reach_drop(CowSeg *s) {
    for (; s; s = s->base) {
        DCHECK(s->pin > 0, "a pin's reach was dropped from a segment it does not reach");
        if (--s->pin > 0) return;
        if (!s->out) cow_seg_loosed(s);
    }
}

void cow_delta_pin(CowDelta *d, int by) {
    DCHECK(d != NULL && (by == 1 || by == -1) && (by > 0 || d->pins > 0),
           "a delta was pinned by other than one, or unpinned past zero");
    d->pins += by;
    if (d->base && d->pins == (by > 0 ? 1 : 0)) {
        if (by > 0) cow_seg_reach_add(d->base);
        else cow_seg_reach_drop(d->base);
    }
}

long cow_chain_loose(void) { return g_seg_loose; }

/* The heap shows `want` now: its pin moves there from the chain it showed, reached first so a segment both share
   never reads as loose between the two. */
static void cow_installed_set(CowSeg *want) {
    CowSeg *was = g_cow_installed;

    if (want) cow_seg_reach_add(want);
    g_cow_installed = want;
    if (was) cow_seg_reach_drop(was);
}

/* A frozen segment's life begins: counted live, and loose, since its entries are here and nothing pins it yet.
   Both constructors (the fork's freeze and a cross-session rebuild) call it, as cow_seg_unref is the one end. */
static void cow_seg_born(CowSeg *s) {
    DCHECK(s->pin == 0 && s->out == 0 && s->n > 0, "a segment was born pinned, on the disk tier, or empty");
    g_seg_live++; g_seg_entries_live += s->n; g_seg_loose++;
    s->depth = s->base ? s->base->depth + 1 : 1;
    s->kid = s->sib_prev = NULL; s->waiters = NULL; s->wsub = 0;
    s->kinds = (CowSegKinds){ 0 };
    s->sib_next = s->base ? s->base->kid : NULL;
    if (s->sib_next) s->sib_next->sib_prev = s;
    if (s->base) s->base->kid = s;
}

/* The waiter counts (CowSeg's `wsub`) over a chain from `s` down: one more holder at `s`, passed to the segment
   below only where `s`'s count leaves zero, and one fewer, passed on only where it reaches zero, as a pin's reach
   is (cow_seg_reach_add). */
static void cow_seg_wsub_add(CowSeg *s) {
    BookSpan span;

    BOOK_BEGIN(&span, BOOK_COW_WAIT);
    for (; s; s = s->base) {
        BOOK_UNITS(&span, 1);
        if (s->wsub++ > 0) break;
    }
    BOOK_END(&span);
}
static void cow_seg_wsub_drop(CowSeg *s) {
    BookSpan span;

    BOOK_BEGIN(&span, BOOK_COW_WAIT);
    for (; s; s = s->base) {
        BOOK_UNITS(&span, 1);
        DCHECK(s->wsub > 0, "a waiter count was dropped from a segment with no waiter at or above it");
        if (--s->wsub > 0) break;
    }
    BOOK_END(&span);
}

/* `x`, whose entries are here, became loose: every chain through it holds a loose segment now, so each waiter
   filed at it or above it is woken. A walk of the subtree that enters only segments with a waiter at or above them,
   by the tree's own links, so it allocates nothing and costs the waiters it wakes and the segments they stand on. */
static void cow_seg_loosed(CowSeg *x) {
    long total = x->wsub;
    CowSeg *n = x;

    DCHECK(x->pin == 0 && !x->out, "a segment was counted loose that a pin reaches or whose entries are out");
    g_seg_loose++;
    if (total == 0) return;
    for (;;) {
        CowSeg *next;

        while (n->waiters) {
            CowWait *w = n->waiters;

            n->waiters = w->next;
            if (w->next) w->next->prev = NULL;
            w->next = w->prev = NULL; w->at = NULL; w->filed = 0;
            cow_chain_woken(w);
        }
        n->wsub = 0;
        for (next = n->kid; next && next->wsub == 0; next = next->sib_next) {}
        while (!next && n != x) {
            for (next = n->sib_next; next && next->wsub == 0; next = next->sib_next) {}
            if (!next) n = n->base;
        }
        if (!next) break;
        n = next;
    }
    /* `x` counted one in its base, which it no longer does. */
    if (x->base) cow_seg_wsub_drop(x->base);
}

void cow_chain_wait(const CowDelta *d, CowWait *w) {
    DCHECK(d != NULL && w != NULL && !w->filed && !cow_chain_spillable(d),
           "a waiter was filed twice, or on a chain that holds a loose segment now");
    w->filed = 1;
    w->at = d->base;
    w->prev = NULL;
    w->next = d->base ? d->base->waiters : NULL;
    if (!d->base) return;
    if (w->next) w->next->prev = w;
    d->base->waiters = w;
    cow_seg_wsub_add(d->base);
}

void cow_chain_unwait(CowWait *w) {
    DCHECK(w != NULL && w->filed, "a waiter was unfiled that is not filed");
    w->filed = 0;
    if (!w->at) return;
    if (w->prev) w->prev->next = w->next; else w->at->waiters = w->next;
    if (w->next) w->next->prev = w->prev;
    cow_seg_wsub_drop(w->at);
    w->next = w->prev = NULL; w->at = NULL;
}
void cow_chain_stats(long *segs, long *entries) {
    if (segs) *segs = g_seg_live;
    if (entries) *entries = g_seg_entries_live;
}
/* The same two numbers in the unit the cold tier pages in — see cow.h. A frozen segment's last leaf ends at its
   entry count (the freeze seals it there), so the entries are the leaves, less their partial pages. */
long cow_chain_bytes(void) {
    return g_seg_live * (long)sizeof(CowSeg) + (g_seg_entries_live - g_seg_out_entries) * (long)sizeof(CowEntry);
}

void cow_chain_out_stats(long *segs, long *bytes, long *spills, long *fills) {
    *segs = g_seg_out;
    *bytes = g_seg_out_entries * (long)sizeof(CowEntry);
    *spills = g_seg_spills;
    *fills = g_seg_fills;
}

/* A segment's entries handed to `fn` as they stand, or for a segment on the disk tier, read back a chunk at a time
   into this frame: a walk that reads or releases them allocates nothing. The chunk is a copy, so `fn` writes
   nothing into it that must outlive the call. */
/* Each leaf's run of the first `n` entries of `e`, in capture order. */
static void cow_entries_each(const CowEntries *e, int n, void (*fn)(CowEntry *e, int n, void *arg), void *arg) {
    const int leaf = (int)paged_leaf_slots(sizeof(CowEntry));

    for (int i = 0; i < n; i += leaf) fn(CowEntries_at(e, (size_t)i), n - i < leaf ? n - i : leaf, arg);
}

/* The leaves of a segment of `n` entries, and the store key of its leaf `j` on the disk tier. */
static int cow_seg_leaves(int n) {
    const int leaf = (int)paged_leaf_slots(sizeof(CowEntry));

    return (n + leaf - 1) / leaf;
}
static uint64_t *cow_seg_key(const CowSeg *s, int j) {
    DCHECKF(j >= 0 && j < cow_seg_leaves(s->n) && (j == 0 || s->keys.p.n > 0),
            "leaf %d of a segment of %d entries was asked its store key", j, s->n);
    return s->keys.p.n ? CowKeys_at(&s->keys, (size_t)j) : (uint64_t *)&s->key0;
}
/* A segment's keys, made at its birth, before any move can need them: none past `key0` for one leaf. */
static void cow_seg_keys_make(CowSeg *s) {
    const int leaves = cow_seg_leaves(s->n);

    s->key0 = 0;
    s->keys = COW_KEYS_INIT;
    if (leaves <= 1) return;
    CHECK(CowKeys_grow(&s->keys, (size_t)leaves), "cow: OOM naming a frozen segment's leaves for the disk tier");
    paged_seal(&s->keys.p, (size_t)leaves);
}

enum { COW_OUT_CHUNK = BUCKET_PAGE_BYTES / sizeof(CowEntry) };
static void cow_seg_each(const CowSeg *s, void (*fn)(CowEntry *e, int n, void *arg), void *arg) {
    CowEntry chunk[COW_OUT_CHUNK];
    const int leaf = (int)paged_leaf_slots(sizeof(CowEntry));

    if (!s->out) { cow_entries_each(&s->e, s->n, fn, arg); return; }
    DCHECK(leaf <= COW_OUT_CHUNK, "a leaf of entries is longer than the chunk a moved segment is read back into");
    for (int i = 0; i < s->n; i += leaf) {
        int k = s->n - i < leaf ? s->n - i : leaf;

        engine_spill_read(*cow_seg_key(s, i / leaf), 0, (uint8_t *)chunk, (size_t)k * sizeof(CowEntry));
        fn(chunk, k, arg);
    }
}

long cow_delta_seg_entries_max(const CowDelta *d) {
    long most = 0;

    for (const CowSeg *s = d->base; s != NULL; s = s->base)
        if (s->n > most) most = s->n;
    return most;
}

size_t cow_delta_block_max(const CowDelta *d) {
    size_t most = paged_ask_max(&d->e.p) > paged_ask_max(&d->hash.p) ? paged_ask_max(&d->e.p)
                                                                          : paged_ask_max(&d->hash.p);

    for (const CowSeg *s = d->base; s != NULL; s = s->base)
        if (paged_ask_max(&s->e.p) > most) most = paged_ask_max(&s->e.p);
    return most;
}

void cow_delta_head_stats(const CowDelta *d, long *entries, long *bytes) {
    if (entries) *entries = d ? d->n : 0;
    if (bytes) *bytes = d ? (long)(sizeof *d + paged_blocks(&d->e.p) + paged_blocks(&d->hash.p)) : 0;
}
static void cow_install_chain(JSContext *ctx, CowSeg *want, bool dying);   /* defined with the rest of the chain walk */

/* THREE KEY SPACES SHARE ONE INDEX, AND THE SPACE IS PART OF THE KEY RATHER THAN A PROPERTY OF THE POINTER.
   A cell keys on its JSVarRef, a property slot on (obj pointer, atom), a STATE BLOB on (state kind, the thing
   whose state it is) — and those three pointers are drawn from the same address space, so nothing about a raw
   pointer says which space it belongs to. Encoding the state kind in the `atom` field instead is the obvious
   shortening and it is WRONG IN THE ONE DIRECTION THIS FILE CANNOT TOLERATE: a kind id is a small integer and
   JS_ATOM_NULL and the first real atoms are small integers, so a state entry over an object would answer a
   SLOT lookup on that same object, and the capture that asked would be told its slot is already recorded and
   record nothing. `space` makes the three disjoint by construction, which is a fact about the key and not an
   argument about which pointers can alias.
   COW_KEY_SLOT IS 0 SO A SLOT'S HASH IS UNCHANGED by the space term — the two hot paths that were already
   indexed keep their exact bucket distribution, so this change cannot be read in their timings. */
enum { COW_KEY_SLOT = 0, COW_KEY_CELL = 1, COW_KEY_STATE = 2 };
typedef struct { int space; void *ptr; uint32_t tag; } CowKey;

/* IS THIS ENTRY KEYED — does it have an identity some capture looks up? Stated ONCE, because the rebuild's
   filter and cow_key's own precondition are the same sentence and a rebuild that admitted an entry cow_key
   cannot key is exactly the defect recorded at the rebuild below. gendata dedups by walking for its object
   (cow_delta_gendata_for) and a map entry is an UNDO-LOG record that must never dedup at all, so neither has
   a key to be found by. */
static bool cow_entry_keyed(const CowEntry *e) { return !e->is_gendata && !e->is_map; }

/* THE KEY OF AN ENTRY, DERIVED FROM THE ENTRY — the one function the insert and the lookup BOTH go through,
   so the bucket a key is filed under and the test that recognises it there cannot come to disagree. That is
   the whole safety argument for the state arm: cow_hash_find's match is `this candidate's own key equals the
   key I asked for`, evaluated on the candidate's fields, so an index that is stale, over-full or simply wrong
   can only FAIL TO FIND an entry (one duplicate entry, which unapply and apply both compose correctly) and can
   never hand back an entry that is not the one asked for (a capture SKIPPED, which is a flow's write missing
   from its delta and another flow observing it, with nothing anywhere to say so). The two directions are not
   alike and only one of them is expressible. */
static CowKey cow_key(const CowEntry *e) {
    CowKey k;
    DCHECK(cow_entry_keyed(e),
           "a COW entry with no key reached the hash index — a coroutine swap and a Set/Map undo record are "
           "not looked up by identity, so indexing one files a row under a key no capture will ever ask for");
    if (e->is_state) { k.space = COW_KEY_STATE; k.ptr = e->state_key; k.tag = (uint32_t)e->state_kind; }
    else if (e->vref) { k.space = COW_KEY_CELL; k.ptr = e->vref; k.tag = 0; }
    else { k.space = COW_KEY_SLOT; k.ptr = JS_VALUE_GET_PTR(e->obj); k.tag = e->atom; }
    return k;
}
static uint32_t cow_key_hash(CowKey k) {
    uint64_t h = (uint64_t)(uintptr_t)k.ptr * 0x9E3779B97F4A7C15ull
               ^ ((uint64_t)k.tag * 0xC2B2AE3D27D4EB4Full)
               ^ ((uint64_t)(uint32_t)k.space * 0xD6E8FEB86659FD93ull);
    return (uint32_t)(h ^ (h >> 32));
}
static bool cow_key_eq(CowKey a, CowKey b) {
    return a.space == b.space && a.ptr == b.ptr && a.tag == b.tag;
}
static void cow_hash_put(CowDelta *d, int idx) {   /* insert entry idx; caller guarantees room */
    uint32_t m = (uint32_t)d->hash_cap - 1, h = cow_key_hash(cow_key(COW_E(d, idx))) & m;
    while (*CowSlots_at(&d->hash, h)) h = (h + 1) & m;
    *CowSlots_at(&d->hash, h) = idx + 1;
}
static void cow_hash_rebuild(CowDelta *d) {   /* size to >= 2*n (power of two), re-insert every entry */
    /* SIZED IN A LOCAL AND PUBLISHED AFTER — same rule as cow_room_for_one below, and here it is the INDEX
       rather than the entries: a `hash_cap` advertising the new size over the old, smaller table makes every
       cow_hash_find that ran during the sale read past its end. */
    int nc = 16;
    CowSlots nh = COW_SLOTS_INIT;
    while (nc < d->n * 2) nc *= 2;
    CHECK(CowSlots_grow(&nh, (size_t)nc), "cow: OOM hash index");
    CowSlots_free(&d->hash);
    d->hash = nh; d->hash_cap = nc;
    /* EVERY KEYED ENTRY, and the filter is cow_entry_keyed rather than a list spelled here, because a list
       spelled here is what went wrong twice. The map arm was missing once, so a rebuild put every map entry
       into the index under (collection, JS_ATOM_NULL) — a key no capture ever looks up; it never returned a
       wrong entry, it filled the table with rows nothing could find. Then `is_state` was in the exclusion for
       the opposite reason — a state blob genuinely had no key to be filed under — and the list outlived that
       reason by six kinds, so every state capture paid a linear scan of the whole head at every reach while
       the three already-indexed captures next to it were O(1). State entries have a key now; the predicate is
       one sentence in one place, and cow_key crashes on an entry that reaches it without one. */
    for (int i = 0; i < d->n; i++)
        if (cow_entry_keyed(COW_E(d, i))) cow_hash_put(d, i);
}
/* Record entry (d->n-1) in the hash, growing/rebuilding the table when it would exceed half-full. */
static void cow_hash_add_last(CowDelta *d) {
    if (d->hash_cap == 0 || d->hash_cap < d->n * 2) cow_hash_rebuild(d);
    else cow_hash_put(d, d->n - 1);
}
/* Find the entry holding this key: its index, or -1. The match is cow_key_eq over the CANDIDATE'S OWN key —
   see cow_key for why that, and not a hand-written field comparison, is what makes a skipped capture
   inexpressible rather than merely unlikely. */
static int cow_hash_find(CowDelta *d, CowKey k) {
    if (d->hash_cap == 0) return -1;
    uint32_t m = (uint32_t)d->hash_cap - 1, h = cow_key_hash(k) & m;
    for (int at; (at = *CowSlots_at(&d->hash, h)) != 0; h = (h + 1) & m)
        if (cow_key_eq(cow_key(COW_E(d, at - 1)), k)) return at - 1;
    return -1;
}
/* The three key constructors. A capture names its space by CALLING ONE, so "which space is this lookup in" is
   answered at the call and never inferred from whether a pointer happens to be NULL. */
static CowKey cow_key_slot(JSValueConst obj, JSAtom atom) {
    CowKey k = { COW_KEY_SLOT, JS_VALUE_GET_PTR(obj), (uint32_t)atom }; return k;
}
static CowKey cow_key_cell(void *vref) { CowKey k = { COW_KEY_CELL, vref, 0 }; return k; }
static CowKey cow_key_state(int kind, void *target) {
    CowKey k = { COW_KEY_STATE, target, (uint32_t)kind }; return k;
}

/* Room for one more entry, in one place, because the growth can sell a flow (solver/reclaim.h) and a sale runs this
   file's own release code: paged_grow publishes a leaf only after its allocation returns, so for the whole of the
   ask `d` describes the storage that exists. The capture scope is a depth, and cow_delta_calloc refuses to hand a
   delta memory outside one. An entry's index never moves, so the hash index is not rebuilt for a growth. */
static void cow_room_for_one(CowDelta *d, const char *why) {
    /* At the floor, with nothing left to sell, the refusal is the answer; the caller's sentence names which capture
       was lost. */
    CHECK(CowEntries_grow(&d->e, (size_t)d->n + 1), why);
}

static CowDelta *g_current = NULL;   /* the flow whose writes are captured right now (scheduler-owned) */
static int g_heads_applied;          /* deltas whose head is on the heap (head_applied), 0 or 1 */

CowDelta *cow_delta_new(void) {
    CowDelta *d = reclaim_calloc(1, sizeof *d);
    CHECK(d, "cow: OOM new delta");
    d->e = COW_ENTRIES_INIT;
    d->hash = COW_SLOTS_INIT;
    return d;
}

/* The engine asks the same shared-vs-private question this delta asks (JS_IsFlowShared), so the generation
   travels with the delta: setting one without the other would have the two disagree about what is shared. */
static int       g_engine_write_depth;
static CowDelta *g_engine_write_saved;
void cow_set_current(CowDelta *d) {
    DCHECK(g_engine_write_depth == 0,
           "the running flow's delta was swapped inside an engine-bookkeeping write — the bracket would put "
           "the OUTGOING flow's delta back and the incoming flow would run with captures pointed at it");
    DCHECKF(d == NULL || JS_FlowGen() <= JS_FLOW_GEN_COMPILE || d->fork_gen < JS_FlowGen(),
            "a flow that last forked at generation %u runs at generation %u, so what it creates reads as shared with its "
            "siblings", (unsigned)(d ? d->fork_gen : 0), (unsigned)JS_FlowGen());
    g_current = d; JS_SetFlowForkGen(d ? d->fork_gen : 0);
    static_guard_route(d != NULL);
}

/* WHERE CAPTURES ARE ROUTED RIGHT NOW, so the one boundary that has to take them OFF can put back exactly what
   it found. It is deliberately the only reader: a caller that asked this in order to DECIDE something would be
   asking which flow is running, and flow_running() is the authority for that. */
CowDelta *cow_current(void) { return g_current; }

/* HOW MANY ENTRIES OF THE RUNNING DELTA NAME THIS VALUE — the PARTITION a refcount assert needs and cannot
   compose for itself. A `JS_ValueRefCount(v) == N` that fails states a COUNT over a population nobody has
   split, and this engine has exactly three doors a surprise holder can come through: a per-flow COW delta, a
   pending task's closure, and the cold tier. A caller that can say "9 holders, 7 of them delta entries" has
   localised it; one that can only say 9 has a number.
   ITS SCOPE IS STATED RATHER THAN IMPLIED, because an undercount here is itself the finding. It walks the
   RUNNING delta's own entries and the BASE CHAIN behind them -- which is this flow's ancestry, since a fork
   shares its parent's segments -- and it does NOT walk other flows' deltas, for which this file holds no
   registry. So a shortfall against the refcount is not noise: it says the remaining holders are in a SIBLING
   flow's delta or behind one of the other two doors, and those take different work.
   `obj` IS THE FIELD, because that is what cow_key reads for a slot entry and what every capture dups: the
   eight sites that build an entry write `e->obj = JS_DupValue(ctx, obj)`, so one reference per entry naming it
   is exactly what a delta holds. A non-slot entry leaves `obj` undefined, whose pointer cannot equal a live
   object's, so those fall out without a kind test. */
typedef struct { void *p; int count; } CowNaming;
static void cow_naming_chunk(CowEntry *e, int n, void *arg) {
    CowNaming *nm = arg;
    for (int i = 0; i < n; i++) nm->count += JS_VALUE_GET_PTR(e[i].obj) == nm->p;
}

int cow_entries_naming(JSValueConst v, int *out_base)
{
    const CowDelta *d = cow_current();
    const CowSeg *s;
    void *p = JS_VALUE_GET_PTR(v);
    int own = 0, base = 0, i;

    if (out_base) *out_base = 0;
    if (!d) return 0;
    for (i = 0; i < d->n; i++)
        if (JS_VALUE_GET_PTR(COW_E(d, i)->obj) == p) own++;
    for (s = d->base; s; s = s->base) {
        CowNaming nm = { p, 0 };

        cow_seg_each(s, cow_naming_chunk, &nm);
        base += nm.count;
    }
    if (out_base) *out_base = base;
    return own;
}

/* cow_entries_naming_over's visited deltas and segments, chained by address; distinct objects, so one table. */
typedef struct CowSeen { const void *p; struct CowSeen *next; } CowSeen;
PAGED_DEFINE(CowSeens, CowSeen)
BUCKETS_DEFINE(CowSeenBuckets, CowSeen, calloc)

/* Whether `p` was visited before; records it if not. */
static int cow_seen(CowSeens *nodes, long *n, CowSeenBuckets *t, const void *p)
{
    CowSeen **head = CowSeenBuckets_at(t, (size_t)(((uint64_t)(uintptr_t)p >> 4) * 0x9E3779B97F4A7C15ull >> 32) &
                                              (t->cap - 1));
    CowSeen *e;

    for (e = *head; e; e = e->next)
        if (e->p == p) return 1;
    CHECK(CowSeens_grow(nodes, (size_t)*n + 1), "cow: OOM recording what a frontier-wide count has visited");
    e = CowSeens_at(nodes, (size_t)(*n)++);
    e->p = p;
    e->next = *head;
    *head = e;
    return 0;
}

int cow_entries_naming_over(JSValueConst v, const CowDelta *(*delta_at)(int i, void *arg), int n, void *arg)
{
    void *p = JS_VALUE_GET_PTR(v);
    CowSeens nodes = { PAGED_INIT(CowSeen, calloc) };
    CowSeenBuckets t = { 0 };
    long seen = 0;
    size_t cap = 16;
    int count = 0, i, k;

    while (cap < (size_t)g_seg_live + (size_t)n) cap *= 2;
    CHECK(CowSeenBuckets_make(&t, cap), "cow: OOM making the table of what a frontier-wide count has visited");
    for (i = 0; i < n; i++) {
        const CowDelta *d = delta_at(i, arg);
        const CowSeg *s;

        if (!d || cow_seen(&nodes, &seen, &t, d)) continue;   /* none, or the same delta named twice */
        for (k = 0; k < d->n; k++)
            if (JS_VALUE_GET_PTR(COW_E(d, k)->obj) == p) count++;
        for (s = d->base; s; s = s->base) {
            CowNaming nm = { p, 0 };

            if (cow_seen(&nodes, &seen, &t, s)) break;   /* a shared suffix: everything below is counted */
            cow_seg_each(s, cow_naming_chunk, &nm);
            count += nm.count;
        }
    }
    CowSeenBuckets_free(&t);
    CowSeens_free(&nodes);
    return count;
}

/* WHAT EACH STATE UNIT WAS ASKED FOR AND WHAT IT RECORDED — see cow.h for why this is a PAIR and not one
   number. Both are LIFETIME COUNTS over this instance, raised and lowered by nothing, so a reader may difference
   two samples of either; neither is a gauge and the two must not be divided (a walk asks per key and records
   once, which is the dedup working).
   THE ASK IS RAISED WHERE THE PAGE'S WRITE ARRIVES AND BEFORE ANY UNIT'S OWN GATE, which is the whole point of
   it: a capture that returns because the object is flow-private has been ASKED and correctly recorded nothing,
   and that is the state a bare `made` of zero cannot be told apart from never having been reached at all. It
   is NOT raised for this file's own reads and restores — those come through wearing the page's hook and are
   dropped by the same test every capture opens with, so counting them would make the denominator a fact about
   the swap rather than about the page. */
static long g_state_asks[COW_STATE_KIND_N];
static long g_state_made[COW_STATE_KIND_N];

/* THE ONE PROLOGUE EVERY STATE CAPTURE OPENS WITH, so the ask cannot be the line a new unit forgets: it returns
   the delta to record into, or NULL when there is nothing to record into, and a caller needs the delta. */
static CowDelta *cow_state_ask(int kind) {
    DCHECK(kind >= 0 && kind < COW_STATE_KIND_N,
           "a COW state capture named a kind outside cow.h's list — the enum and the counters are two "
           "expansions of ONE macro, so a value outside it is a cast or an uninitialised read");
    /* A promise or resolving function is page state: the engine's own bookkeeping objects (pending records, job
       arrays) are plain objects and arrays, so a settlement or a reaction registered inside an engine-write
       bracket is a page write the bracket's NULL route would leave uncaptured, leaking into every sibling. */
    DCHECK(kind != COW_STATE_ASYNC || g_engine_write_depth == 0 || cow_hooks_off(),
           "a promise's settlement or reaction list changed inside an engine-write bracket — the bracket routes "
           "captures nowhere, so this page-visible write would leak into every flow; run it outside the bracket");
    /* …and outside any bracket, a slice is open exactly while the generation stamp is nonzero (JS_SetFlowGen),
       so a promise changing then with no delta routed is a flow's write that no delta records. */
    DCHECK(kind != COW_STATE_ASYNC || g_current || g_engine_write_depth > 0 || cow_hooks_off() ||
           JS_FlowGen() == 0,
           "a promise's settlement or reaction list changed while a flow slice is open with no delta routed — "
           "the write lands on the baseline every sibling reads");
    if (cow_hooks_off() || !g_current) return NULL;
    g_state_asks[kind]++;
    return g_current;
}

/* Whether the index finds each state entry at that entry's own place: a row it lost, or a target recorded twice,
   answers false. */
static bool cow_state_index_whole(CowDelta *d) {
    for (int i = 0; i < d->n; i++)
        if (COW_E(d, i)->is_state && cow_hash_find(d, cow_key(COW_E(d, i))) != i) return false;
    return true;
}

/* THE ONE CONSTRUCTOR OF A STATE ENTRY — the kind and the flag are set together because an entry with one and
   not the other is read as a property write, and the count rides here so that a unit added later is counted by
   existing rather than by somebody remembering.
   THE ASSERT IS WHAT KEEPS THE ASK FROM DRIFTING AWAY FROM IT. A capture that recorded an entry without going
   through cow_state_ask has a `made` its `asks` cannot cover, so the pair below fires on the FIRST such entry
   rather than on a census somebody reads later — which is the only thing standing between a new unit and a
   denominator that silently reports it as never asked for. The two sides can disagree, which is the test
   CLAUDE.md puts on an assert: delete the ask in any capture here and this fires on that unit's next entry. */
/* …AND IT FILES THE ENTRY IN THE HASH INDEX, which is what makes "every state entry is findable in O(1)" a
   property of the program rather than a line seven capture sites each have to remember. `e->is_state = 1` is
   assigned HERE AND NOWHERE ELSE in this file, so an unindexed state entry is not expressible: the only thing
   that can make one is the thing that files it. That is the §Fix-the-ROOT form of the obligation — there is no
   guard against forgetting, because forgetting has no spelling.
   THE KEY IS AN ARGUMENT AND NOT A FIELD READ AFTERWARDS, for the same reason: a key set by the caller after
   this returns would be filed as NULL and found by nobody, and the site would look correct. A kind added later
   cannot compile without naming its identity.
   THE TWO ASSERTS ARE THE PRECONDITIONS cow_hash_add_last HAS ALWAYS HAD AND NEVER STATED. It files entry
   `d->n - 1`, so an entry that is not the delta's last would be filed under THIS entry's key — and THAT is the
   one remaining route to the failure this whole mechanism exists to prevent: a later capture of a different
   target finding a row that answers for it, being told its state is already recorded, and recording nothing.
   A missing write in a flow's delta is another flow observing it, at some later switch, with no crash. */
static void cow_state_entry_set(CowDelta *d, CowEntry *e, int kind, void *key) {
    DCHECK(g_capturing > 0,
           "a COW state entry was constructed outside a capture scope — filing it can grow the index, and "
           "cow_delta_calloc refuses to hand a delta memory where a sale could raise a capture into it");
    DCHECK(e == COW_E(d, d->n - 1),
           "a COW state entry was constructed somewhere other than the delta's LAST entry — the hash index "
           "files the last entry, so this one's key would name a different entry and the next capture of that "
           "key would be told its state is already recorded when it is not");
    DCHECK(key != NULL,
           "a COW state entry was constructed with no identity — every state capture dedups by one, so a NULL "
           "key files a row nothing can find and the unit records one entry per reach instead of one per flow");
    DCHECKF(cow_hash_find(d, cow_key_state(kind, key)) < 0,
            "a COW state entry of kind `%s` is being recorded for a target this delta already holds: a capture did not "
            "ask the index before it recorded", cow_state_kind_name(kind));
    e->is_state = 1;
    e->state_kind = kind;
    e->state_key = key;
    g_state_made[kind]++;
    DCHECKF(g_state_made[kind] <= g_state_asks[kind],
            "a COW state entry of kind `%s` was recorded without the capture that made it having been counted "
            "as an ASK — its prologue does not go through cow_state_ask, so this unit's census reports entries "
            "against a denominator that never moved", cow_state_kind_name(kind));
    cow_hash_add_last(d);
    /* At each power of two, so the walk costs a constant per entry; a delta of any size is walked whole. */
    DCHECKF((d->n & (d->n - 1)) != 0 || cow_state_index_whole(d),
            "the hash index of a delta of %d entries does not find each state entry at its own place: it lost a row it "
            "was given, or two entries hold one target", d->n);
}

int cow_state_kind_count(void) { return COW_STATE_KIND_N; }

/* THE NAME, FROM THE SAME LIST — a switch rather than a table indexed by the enum, so the two cannot get out of
   step by an entry being inserted in one and appended to the other. Generated from COW_STATE_KINDS, so it is
   complete by construction and a missing case is not expressible. */
#define COW_STATE_KIND_CASE(id, name) case COW_STATE_##id: return name;
const char *cow_state_kind_name(int kind) {
    switch (kind) { COW_STATE_KINDS(COW_STATE_KIND_CASE) default: break; }
    DFAIL("a COW state entry reported a kind that is not in cow.h's list — the enum and the name are two "
          "expansions of ONE macro, so a value outside it did not come from cow_state_entry_set");
    return "(not a state kind)";
}
#undef COW_STATE_KIND_CASE

void cow_state_kind_stats(int kind, long *asks, long *made) {
    DCHECK(kind >= 0 && kind < COW_STATE_KIND_N,
           "a COW state census asked for a kind outside cow.h's list — the loop bound is "
           "cow_state_kind_count(), which is that list's own length");
    if (asks) *asks = g_state_asks[kind];
    if (made) *made = g_state_made[kind];
}

/* The scheduler's own bookkeeping (cow.h), expressed as "there is no current delta", which every hook here already
   understands: baseline setup drops its captures the same way. The static guard stays armed: a bookkeeping write is
   to the heap or to the solver's own statics, neither of which it holds, and a protection change per bracket was
   most of a fetching page's processor time in a dev build. */
void cow_engine_write_begin(void) {
    if (g_engine_write_depth++ == 0) { g_engine_write_saved = g_current; g_current = NULL; }
}
void cow_engine_write_end(void) {
    DCHECK(g_engine_write_depth > 0,
           "cow_engine_write_end with no matching begin — an unbalanced bracket leaves the PAGE's writes "
           "uncaptured from here on, which is cross-flow leakage with nothing to report it");
    if (--g_engine_write_depth == 0) { g_current = g_engine_write_saved; g_engine_write_saved = NULL; }
}

/* The is_state entry's four operations, dispatched by TARGET KIND. One mechanism, three things it captures —
   the alternative was another entry kind whose unapply/apply/fork/free arms would be the same four lines again.
   The default arm asserts rather than falling through: a kind nobody wrote an arm for must abort at the
   capture, not silently restore the wrong thing on the next context switch. */
static void *cow_state_save(JSContext *ctx, const CowEntry *e) {
    /* IT ALLOCATES, SO IT CAN SELL A FLOW, and it is reached from both scopes — a capture taking its baseline
       and a swap reading a flow's side back. Either way the hooks must already be down: armed, the blob
       allocation's sale re-enters this file through the page's write hook. */
    DCHECK(cow_hooks_off(), "a COW state blob was saved with the page's write hooks still armed");
    switch (e->state_kind) {
    case COW_STATE_MODULE: {
        /* THE SAME `CHECK` FIVE ARMS BELOW ALREADY MAKE, AND IT WAS MISSING HERE AND IN THE ASYNC ARM FOR ONE
           REASON: both of those kinds CHECK their blob at the CAPTURE instead, where the save is called
           directly rather than through this switch. So the baseline could not be NULL and the FLOW SIDE could,
           because `cow_save_cur` reads it back through here — and a NULL landing in `a_cur` is not a crash but
           a LOST REPLAY: JS_ModuleEvalStateRestore's own first line is `if (!b) return;`, so the apply
           re-installs NOTHING and the flow resumes holding whatever evaluation state the sibling that ran in
           between left behind, which is exactly the cross-flow leakage cow_capture_module_eval exists to end.
           It is a CHECK and not a DCHECK by §Offensive-programming's own criterion, which names allocation by
           name: a dropped capture corrupts the frontier rather than degrading it. */
        void *blob = JS_ModuleEvalStateSave(ctx, e->target);
        CHECK(blob, "cow: OOM saving a module's evaluation state — a lost flow side is replayed as nothing, so "
                    "the flow resumes on a sibling's evaluation and reads exports it never wrote");
        return blob;
    }
    case COW_STATE_HOST:
    case COW_STATE_BODY:
    case COW_STATE_CLOSURE: {
        void *blob = reclaim_malloc(e->a_len);
        CHECK(blob, "cow: OOM saving a component's own state — a lost latch leaks one flow's read into another");
        memcpy(blob, e->target, e->a_len);
        return blob;
    }
    case COW_STATE_HOST_REC: {
        /* The bytes, then ONE REFERENCE PER OWNED VALUE. The memcpy already put the value's bits in the blob;
           the dup is what makes that a reference the blob holds rather than one it silently shares. */
        void *blob = reclaim_malloc(e->rec->size);
        int i;
        CHECK(blob, "cow: OOM saving a component's record");
        memcpy(blob, e->target, e->rec->size);
        for (i = 0; i < e->rec->n_val; i++) {
            JSValue *v = (JSValue *)((char *)blob + e->rec->val_off[i]);
            *v = JS_DupValue(ctx, *v);
        }
        return blob;
    }
    case COW_STATE_OBJECT: {
        void *blob = JS_ObjStateSave(ctx, e->obj);
        CHECK(blob, "cow: OOM saving an object's own state — a lost prototype or freeze leaks one flow's write "
                    "into every sibling");
        return blob;
    }
    case COW_STATE_LAYOUT: {
        void *blob = JS_ObjLayoutSave(ctx, e->obj);
        CHECK(blob, "cow: OOM saving an object's key order");
        return blob;
    }
    case COW_STATE_ITER: {
        void *blob = JS_IterStateSave(ctx, e->obj);
        CHECK(blob, "cow: OOM saving an iteration record's state — a lost cursor leaves two arms of a fork "
                    "sharing one enumeration, each walking a proper subset of it");
        return blob;
    }
    case COW_STATE_BUFFER: {
        /* THE STATE IS ASKED OF THE BUFFER, never read through a pointer the entry kept: a detach frees that
           storage and a resize reallocates it, which is the whole reason this is not the HOST arm above. The
           blob carries the extent and the detached bit beside the bytes, so a resize and a transfer are states
           this entry can hold rather than states it aborts on. */
        void *blob = JS_BufferStateSave(ctx, e->obj);
        CHECK(blob, "cow: OOM saving a buffer's storage state — a lost baseline leaks one flow's typed-array "
                    "state, and its resize, into every sibling");
        return blob;
    }
    default:
        DCHECK(e->state_kind == COW_STATE_ASYNC, "a COW state entry names a target kind with no save");
        {
            /* The MODULE arm's reason exactly, and the two were the same miss: this kind CHECKs its blob at
               the capture, so the arm that reads the FLOW side back had nothing standing under it, and
               JS_AsyncStateRestore tolerates a NULL — so a lost settlement is replayed as a no-op and the arm
               resumes on whichever sibling settled the promise last. */
            void *blob = JS_AsyncStateSave(ctx, e->obj);
            CHECK(blob, "cow: OOM saving a shared async object's settlement — a lost flow side is replayed as "
                        "nothing, so the arm resumes on a sibling's settlement");
            return blob;
        }
    }
}
static void cow_state_restore(JSContext *ctx, const CowEntry *e, void *blob) {
    /* AND IT WRITES THE HEAP — a buffer's bytes, a component's record, an object's prototype. Armed, each of
       those lands back in the delta it is being restored out of, as a write the flow never made. */
    DCHECK(cow_hooks_off(), "a COW state blob was restored with the page's write hooks still armed");
    switch (e->state_kind) {
    case COW_STATE_MODULE: JS_ModuleEvalStateRestore(ctx, e->target, blob); break;
    case COW_STATE_HOST:
    case COW_STATE_BODY:
    case COW_STATE_CLOSURE:
        /* A re-apply reads what the UNAPPLY recorded, so reaching here with nothing recorded means this flow
           was switched INTO without ever having been switched out of — the swap is not a pair. The async arm
           tolerates a NULL blob; this one must not, because a byte copy from NULL is a segfault whose cause is
           two switches away from where it lands. */
        DCHECK(blob != NULL, "a component's state was re-applied before any unapply had recorded one — the "
                             "context switch that parked this flow did not run");
        if (e->state_kind == COW_STATE_HOST)
            static_guard_record_open(e->target, e->a_len);   /* the time travel's own write is the latch's door */
        memcpy(e->target, blob, e->a_len);
        break;
    case COW_STATE_HOST_REC: {
        int i;
        DCHECK(blob != NULL, "a component's record was re-applied before any unapply had recorded one");
        static_guard_record_open(e->target, e->rec->size);   /* the time travel's own write is the record's door */
        /* WHAT THE RECORD HOLDS NOW GOES FIRST — it is about to be overwritten, and nothing else names it. Then
           the blob's bytes land, and each owned value is dup'd so the blob keeps the reference it saved: a
           re-apply reads the same blob again, and a blob that had handed its only reference away would be
           restoring freed values the second time. */
        for (i = 0; i < e->rec->n_val; i++)
            JS_FreeValue(ctx, *(JSValue *)((char *)e->target + e->rec->val_off[i]));
        memcpy(e->target, blob, e->rec->size);
        for (i = 0; i < e->rec->n_val; i++) {
            JSValue *v = (JSValue *)((char *)e->target + e->rec->val_off[i]);
            *v = JS_DupValue(ctx, *v);
        }
        break;
    }
    case COW_STATE_BUFFER:
        /* It asserts the blob's presence itself, at the field it needs — as the object arm below does. */
        JS_BufferStateRestore(ctx, e->obj, blob);
        break;
    case COW_STATE_OBJECT:
        JS_ObjStateRestore(ctx, e->obj, blob);   /* asserts the blob's presence itself, at the field it needs */
        break;
    case COW_STATE_ITER:
        JS_IterStateRestore(ctx, e->obj, blob);  /* asserts the blob's presence itself, at the field it needs */
        break;
    case COW_STATE_LAYOUT:
        JS_ObjLayoutRestore(ctx, e->obj, blob);  /* asserts the blob's presence itself */
        break;
    default:
        DCHECK(e->state_kind == COW_STATE_ASYNC, "a COW state entry names a target kind with no restore");
        JS_AsyncStateRestore(ctx, e->obj, blob);
    }
}
/* There is no CLONE arm, and that is not an omission: a fork FREEZES the running flow's head into a segment both
   arms reference, so no entry is ever copied and no blob ever duplicated. One was written here for the fork that
   did copy, and it outlived that fork by long enough to be extended for a third target before anyone noticed it
   had no caller. */
static void cow_state_free(JSRuntime *rt, const CowEntry *e, void *blob) {
    switch (e->state_kind) {
    case COW_STATE_MODULE: JS_ModuleEvalStateFree(rt, blob); break;
    case COW_STATE_HOST:
    case COW_STATE_CLOSURE:
    case COW_STATE_BODY: free(blob); break;   /* POD bytes: nothing in it holds a reference */
    case COW_STATE_BUFFER: JS_BufferStateFree(rt, blob); break;   /* it holds real storage and view references */
    case COW_STATE_OBJECT: JS_ObjStateFree(rt, blob); break;   /* it holds a proto and an internal-slot value */
    case COW_STATE_LAYOUT: JS_ObjLayoutFree(rt, blob); break;   /* it holds an atom per key */
    case COW_STATE_ITER: JS_IterStateFree(rt, blob); break;   /* per arm: the parked candidate's ATOM, a walk's
                                                                 own source VALUE — the engine's to free */
    case COW_STATE_HOST_REC:
        if (blob) {
            int i;
            for (i = 0; i < e->rec->n_val; i++)
                JS_FreeValueRT(rt, *(JSValue *)((char *)blob + e->rec->val_off[i]));
            free(blob);
        }
        break;
    default:
        DCHECK(e->state_kind == COW_STATE_ASYNC, "a COW state entry names a target kind with no free");
        JS_AsyncStateFree(rt, blob);
    }
}

/* The slots captured on an object whose class composes [[GetOwnProperty]], per class id, named when first seen:
   lifetime counts of entries, read by cow_composing_capture_rows. */
typedef struct { char *name; long n; } CowComposingRow;
static CowComposingRow *g_composing;
static uint32_t g_composing_cap;

static void cow_composing_note(JSContext *ctx, JSValueConst obj)
{
    JSClassID id = JS_GetClassID(obj);

    if (id >= g_composing_cap) {
        uint32_t cap = id + 16;
        CowComposingRow *t = realloc(g_composing, sizeof *t * cap);

        CHECK(t != NULL, "cow: OOM growing the composing-class capture census");
        memset(t + g_composing_cap, 0, sizeof *t * (cap - g_composing_cap));
        g_composing = t;
        g_composing_cap = cap;
    }
    if (!g_composing[id].name) {
        JSAtom a = JS_GetClassName(JS_GetRuntime(ctx), id);   /* owned */
        const char *s;

        DCHECK(a != JS_ATOM_NULL, "a captured object's class is not registered");
        s = JS_AtomToCString(ctx, a);
        JS_FreeAtom(ctx, a);
        CHECK(s != NULL, "cow: OOM naming a composing class");
        g_composing[id].name = strdup(s);
        CHECK(g_composing[id].name != NULL, "cow: OOM naming a composing class");
        JS_FreeCString(ctx, s);
    }
    g_composing[id].n++;
}

const char *cow_composing_capture_row(uint32_t i, long *n)
{
    if (i >= g_composing_cap || !g_composing[i].name) return NULL;
    *n = g_composing[i].n;
    return g_composing[i].name;
}

uint32_t cow_composing_capture_rows(void) { return g_composing_cap; }

/* A write inside cow_engine_write_begin's bracket is one every world shares by design, so an audited turn is told
   which object it reached and reports no difference there. */
static void cow_note_engine_write(JSValueConst obj)
{
#if APICLIENT_DEV
    if (g_engine_write_depth && cow_audit_on() && !cow_hooks_off()) cow_audit_engine_wrote(JS_VALUE_GET_PTR(obj));
#else
    (void)obj;
#endif
}

void cow_memo_filled(JSValueConst obj)
{
#if APICLIENT_DEV
    if (cow_audit_on()) cow_audit_engine_wrote(JS_VALUE_GET_PTR(obj));
#else
    (void)obj;
#endif
}

void cow_capture_hook(JSContext *ctx, JSValueConst obj, JSAtom atom) {
    COW_REFUSE_RELEASE_WRITE("a property slot");
    COW_CHECK_COMPILE_STINT(obj, "a property slot");
    cow_note_engine_write(obj);
    /* The engine's cow_capture routes a typed array's index to the buffer's byte entry before this hook, so a
       slot entry here would name storage that entry owns. */
    DCHECK(JS_IsConcolic(obj) || !(JS_GetTypedArrayType(obj) >= 0 && JS_AtomIsIndexName(atom)),
           "a COW delta is capturing a typed-array element as a property SLOT: its storage is the buffer's "
           "BYTES, which no JSValue round-trips (a NaN payload normalises), so route this capture through "
           "cow_capture_bytes");
    if (cow_hooks_off() || !g_current) return;
    CowDelta *d = g_current;
    /* FLOW-PRIVATE skip — the O(shared-state) invariant. An object created AFTER this flow's fork (flow_gen >
       fork_gen) is private to the flow: no sibling can observe it, so its writes are never captured. A baseline
       object (flow_gen 0) and any object that existed at the fork (flow_gen <= fork_gen) IS shared and captured. */
    if (JS_ObjFlowGen(obj) > d->fork_gen) return;
    if (cow_hash_find(d, cow_key_slot(obj, atom)) >= 0) return;   /* capture each slot ONCE (O(1)) */
    if (JS_ClassComposesOwnProperty(ctx, obj)) cow_composing_note(ctx, obj);

    cow_capture_begin();
    JSPropertyDescriptor base;
    /* the SLOT, not [[GetOwnProperty]]: this runs inside a write hook, so a Proxy trap here would be the page's
       code with no flow base, and JS_GetOwnSlotDesc asserts that it is not reachable. An ACCESSOR is READ, not
       refused: its getter and setter are function objects the descriptor carries and neither side ever calls
       one, so a flow redefining a shared accessor is isolated like any other slot. */
    /* …AND A SYNTHESISED DESCRIPTOR IS NOT ONE: JS_GetOwnSlotDesc never asks a class's composing hook, so an
       entry never claims storage a named or example member does not occupy. */
    int has = JS_GetOwnSlotDesc(ctx, &base, obj, atom);
    /* `> 0` USED TO BE THE WHOLE TEST, so a -1 became existed=0: an entry saying the slot is ABSENT for a slot
       that EXISTS — apply would then delete it — and a live exception belonging to no flow, which the next
       thing to check for one reads as its own. It was reachable: a module namespace's export in TDZ answered
       [[GetOwnProperty]] with a ReferenceError, and `delete ns.x` captures before it learns what the slot is.
       The read is a SLOT read now and does not ask that question, so the one remaining -1 is the one this
       assert names — and it is the same one cow_save_cur's read-back names, which is why the two agree. */
    DCHECK(has >= 0, "reading a slot's baseline state THREW during a capture — a delta is capturing something "
                     "that is not an object, and a write hook has no flow base to run an exception on");
    int existed = has > 0;

    cow_room_for_one(d, "cow: OOM growing delta — a lost baseline write leaks state across flows");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, obj);
    e->atom = JS_DupAtom(ctx, atom);
    e->existed = existed;
    e->base = base;
    cow_desc_note_storage(ctx, e, &e->base);
    cow_hash_add_last(d);
    cow_capture_end();
}

/* Record a CLOSURE CELL's pre-write value (JSCowVarRefHook) into the running flow's delta, so a snapshot-forked
   sibling that shares the cell is isolated on write. Captured once per cell (first write is the baseline). */
/* Record a fast-array APPEND slot (JSTimeTravelHooks.arr_append). What is KNOWN about it is its BASELINE: the
   index is at the array's dense count, so no slot is there and existed=0 without a JS_GetOwnSlotDesc. That read
   is what this saves, and it is why this is the accumulator hot path (a shared array built one element at a
   time); routing it through cow_capture_hook's baseline read on every push is what the separate hook avoids.
   IT STILL DEDUPS, and the sentence that said it "cannot already be in the delta" was false in both directions:
   `Object.defineProperty(sharedArr, "3", …)` captures the absent slot through prop_write and THEN appends
   through here, so one slot got two entries; and `a[3]='x'; a.length=3; a[3]='y'` appends the same index twice.
   Neither corrupted — two entries for one absent slot invert to the same shrink — but a `while(1){a.push(x);
   a.pop();}` loop appends the same index without bound, and an entry per iteration over ONE slot is the
   O(shared-state-touched) invariant broken. The dedup is the hash index's O(1) find, the same one every other
   capture uses. The flow-private skip is still applied (a post-fork private array — e.g. a per-flow accumulator
   built after the fork — is not captured). */
void cow_capture_arr_append(JSContext *ctx, JSValueConst obj, JSAtom atom) {
    COW_REFUSE_RELEASE_WRITE("an array element");
    COW_CHECK_COMPILE_STINT(obj, "an array element");
    cow_note_engine_write(obj);
    if (cow_hooks_off() || !g_current) return;
    CowDelta *d = g_current;
    if (JS_ObjFlowGen(obj) > d->fork_gen) return;
    if (cow_hash_find(d, cow_key_slot(obj, atom)) >= 0) return;   /* capture each slot ONCE (O(1)) */
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (arr_append)");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, obj);
    e->atom = JS_DupAtom(ctx, atom);   /* a tagged-int index atom: dup is a no-op, kept for uniform free */
    e->existed = 0;                    /* an append creates the slot; unapply shrinks the dense part past it */
    cow_hash_add_last(d);   /* in the index so a later OVERWRITE of this index dedups to the append entry */
    cow_capture_end();
}

/* Capture a KNOWN-NEW Set/Map record (JSTimeTravelHooks.map_add): the key is not already in the collection, so
   like an array append it is a fresh entry needing no dedup and no baseline lookup. Flow-private collections (a Set
   built after the fork) are skipped. base = key, cur = value for a STRONG collection; a weak one holds a cell and
   leaves both UNDEFINED, for the reason the CowEntry comment gives. Unapply deletes, apply re-adds. */
void cow_capture_map_add(JSContext *ctx, JSValueConst obj, JSValueConst key, JSValueConst val) {
    COW_CHECK_COMPILE_STINT(obj, "a collection entry");
    cow_note_engine_write(obj);
    if (cow_hooks_off() || !g_current) return;
    CowDelta *d = g_current;
    if (JS_ObjFlowGen(obj) > d->fork_gen) return;   /* flow-private skip — the O(shared-state) invariant */
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (map_add) — a lost Set/Map record leaks across flows");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, obj);
    e->is_map = 1;                     /* not slot-keyed — kept out of the hash index, like gendata */
    e->map_op = COW_MAP_ADD;
    if (JS_IsWeakCollection(obj)) {
        /* A WEAK record's key is the collection's own uncounted one, so this entry holds a CELL instead of a
           dup — quickjs.h's JSCowWeakRef says why a dup here would pin every key an identity map has seen, for
           the session, once per flow. An ADD has no BEFORE: its unapply deletes, which needs no value. */
        e->map_weak = JS_NewCowWeakRef(ctx, key, JS_UNDEFINED, val);
        CHECK(e->map_weak, "cow: OOM taking a weak handle on a Set/Map record — a lost capture leaks the "
                           "record into every sibling arm");
    } else {
        e->base.value = JS_DupValue(ctx, key);   /* the record's key (owned) */
        e->cur.value = JS_DupValue(ctx, val);    /* the record's value (owned; UNDEFINED for a Set) */
        e->cur_state = COW_CUR_PRESENT;   /* the record's value is the entry's own, not read back off the heap */
    }
    cow_capture_end();
}

/* Capture a reversible OVERWRITE / DELETE of an existing Set/Map record (JSTimeTravelHooks.map_mutate) as an
   undo-log entry — see the CowEntry comment. op is COW_MAP_OVERWRITE (base=key, cur=new, map_old=old) or
   COW_MAP_DELETE (base=key, map_old=old), those three fields being where a STRONG collection's operands live; a
   weak one holds them in a cell instead. Flow-private collections are skipped. */
void cow_capture_map_mutate(JSContext *ctx, JSValueConst obj, JSValueConst key, JSValueConst old_val, JSValueConst val, int op, int pos) {
    COW_CHECK_COMPILE_STINT(obj, "a collection entry");
    cow_note_engine_write(obj);
    if (cow_hooks_off() || !g_current) return;
    CowDelta *d = g_current;
    if (JS_ObjFlowGen(obj) > d->fork_gen) return;   /* flow-private skip */
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (map_mutate) — a lost Set/Map mutation leaks across flows");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, obj);
    e->is_map = 1;
    e->map_op = (op == JS_MAP_MUTATE_DELETE) ? COW_MAP_DELETE : COW_MAP_OVERWRITE;
    e->map_pos = pos;                         /* where the inverse must put the record back — see CowEntry */
    e->map_ord = JS_MapRecordOrd(ctx, obj, key);
    if (JS_IsWeakCollection(obj)) {
        /* BOTH values go in the cell, not one: an OVERWRITE's before and after are each a value the page
           associated with this key, so each can reach it, and an ordinary dup of either is the immortality the
           cell exists to prevent. A DELETE has no AFTER. */
        DCHECK(pos == JS_MAP_POS_TAIL,
               "a WEAK collection's record mutation was captured with a position — a weak collection is not "
               "iterable, so the order of its records is unobservable and its inverse has nowhere to place one");
        e->map_weak = JS_NewCowWeakRef(ctx, key, old_val, val);
        CHECK(e->map_weak, "cow: OOM taking a weak handle on a Set/Map record mutation — a lost capture leaks "
                           "the mutation into every sibling arm");
    } else {
        e->base.value = JS_DupValue(ctx, key);
        e->cur.value = JS_DupValue(ctx, val);  /* the new value (OVERWRITE); UNDEFINED for DELETE */
        e->cur_state = COW_CUR_PRESENT;   /* the record's value is the entry's own, not read back off the heap */
        e->map_old = JS_DupValue(ctx, old_val);   /* the prior value, restored on unapply */
    }
    cow_capture_end();
}

/* Capture a shared async object's SETTLEMENT before this flow changes it (JSTimeTravelHooks.async_state). A
   promise created before a fork is baseline state whose settle is a write no property hook can see, and the
   resolving function's already_resolved latch is the other half of it: without capturing the latch, the first
   arm to call the shared `resolve` wins and every sibling's call returns silently, so a value that differs per
   arm is lost rather than isolated. Flow-private promises (created after the fork) are skipped by the same
   generational test as every other capture — nothing else can observe them. */
void cow_capture_async_state(JSContext *ctx, JSValueConst obj) {
    COW_CHECK_COMPILE_STINT(obj, "the settlement");
    CowDelta *d = cow_state_ask(COW_STATE_ASYNC);
    if (!d) return;
    if (JS_ObjFlowGen(obj) > d->fork_gen) return;   /* flow-private skip — the O(shared-state) invariant */
    cow_capture_begin();
    void *blob = JS_AsyncStateSave(ctx, obj);
    /* The hook fires only for an object that HAS settlement state, so a NULL here is either that contract
       broken or an allocation failure — and both mean this flow's settle goes uncaptured and leaks into every
       sibling, which is a corrupted frontier rather than a degraded one. */
    CHECK(blob, "cow: a shared async object's settlement could not be captured — the flow's timeline would leak");
    /* one entry per object: the FIRST baseline is the baseline */
    if (cow_hash_find(d, cow_key_state(COW_STATE_ASYNC, JS_VALUE_GET_PTR(obj))) >= 0) {
        JS_AsyncStateFree(JS_GetRuntime(ctx), blob);
        cow_capture_end();
        return;
    }
    cow_room_for_one(d, "cow: OOM growing delta (async_state) — a lost settlement leaks a flow's timeline");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, obj);
    cow_state_entry_set(d, e, COW_STATE_ASYNC, JS_VALUE_GET_PTR(obj)); e->a_base = blob;
    cow_capture_end();
}

/* Capture a MODULE's evaluation state before this flow changes it (JSTimeTravelHooks.module_eval). Each flow is
   a possible world and evaluates the module once in it — the record's status/capability decide whether a flow
   evaluates at all, so leaving them baseline let the FIRST flow's evaluation stand for every sibling while the
   bindings it wrote stayed private to it. The sibling then read exports nothing had written in its world. There
   is no flow-private skip here: a module record is reachable from the realm's module map the moment it loads, so
   it is shared state whoever created it.
   RESIDUAL — MET FOR THE LINK PHASE AND REWRITTEN RATHER THAN DELETED, BECAUSE WHAT A READER RE-DERIVES IS THE
   GAP AND NOT THE RECORD OF IT, AND BECAUSE THE COUNT THIS ENTRY STATED WAS WRONG IN THE DIRECTION THAT MADE THE
   FIX LOOK BIGGER THAN IT IS. It read: the link phase writes these same fields and does not call this hook, and
   the over-claim is what makes that invisible — "the state that decides whether a flow evaluates at all" is the
   state that decides whether a flow LINKS at all, and §16.2.1.6.1.2 Link ( ) writes `status`, `dfs_index`,
   `dfs_ancestor_index` and `stack_prev` at THREE sites (the pre-order claim UNLINKED->LINKING, the SCC pop
   LINKING->LINKED and step 4's reset LINKING->UNLINKED), none of which announces itself; WHAT THE NEXT DIFF
   BUILDS is `js_module_eval_capture(ctx, m)` at those three sites, threading a `JSContext *` into all three.
   IT IS FIVE AND NOT THREE, and the two it missed are the `dfs_ancestor_index` minima in
   `js_module_link_advance`, which every enumeration of this gap has missed for one reason worth keeping: THEY
   ARE NOT STATUS WRITES AND DO NOT LOOK LIKE STATE. That is §THE-`WHAT-IS-NOT-COVERED`-CLAUSE's enumeration
   hazard arriving in an entry whose NOT-COVERED clause was correctly written as a PROPERTY — `a write to a
   field this blob holds, from a function this hook is not called by` — and whose illustration was a LIST. That
   run is BACKTICKED and not quoted, deliberately: it is this tree's own prose being SHOWN, and a double-quoted
   run after a § citation enters the quotation channel and is judged against the STANDARD, which reported it
   diverging from ECMAScript after two words. A spelling being shown goes outside that channel by construction
   rather than relying on a clearance some other file happens to supply.
   AND FIVE MAKES THE CONSTRUCTION SMALLER RATHER THAN LARGER, WHICH IS WHY THE CLAUSE ASKING FOR A CALL AT EACH
   SITE WAS THE WRONG REMEDY: `js_module_linking_enter` is the ONLY push onto the walk's SCC stack, so a module
   reaches that stack or a frame on the walk's path only through it, and the host's dedup is first-baseline-wins
   per flow — so ONE announcement before that claim covers all five, and the other four are the same flow writing
   a record it has already announced. What landed is `js_module_set_status`, the only way EITHER phase spells a
   status write, so the announcement is STRUCTURAL rather than remembered. The engine states all of this at
   `js_module_eval_capture`'s own site, which is where a reader counting call sites must go.
   THE EVAL PHASE IS NOW MET TOO, AND IT TOOK THE SHARED HELPER RATHER THAN A SECOND ONE. Its gap was a
   different kind: six bare `m->status` writes, so a site added there could forget, and THREE of them write an
   `m1` the enclosing frame never entered — covered, soundly, by the walk property that a module reaches that
   stack only through the announcing entry, which is an argument about the call graph and not a construction.
   The obvious repair was `js_module_eval_set_status`, which this record's own retired condition asked for by
   name, and it is TWO IDENTICAL BODIES UNDER TWO NAMES: the phase-specific name is what drifts, because
   nothing makes a new site pick the one its phase is spelled with. So the link-specific name is GONE and the
   phase argument lives in the helper's comment. The spec fact that made the link half urgent is
   unchanged and is what a reader should carry — the eval phase is per-flow and the link phase WAS baseline, one
   phase isolated two ways: every world read the module LINKED while only the linking world ran the
   §16.2.1.7.3.1 prologue that initialises its top-level FUNCTION DECLARATIONS, and those are cells born
   JS_UNINITIALIZED. A world that then read one got `_ is not initialized` out of the page's own bundle.
   AND THE TELL THAT THIS RECORD SHOULD HAVE BEEN MARKED MET BY THE COMMIT THAT BUILT IT FIRED AND WAS NOT ACTED
   ON: §AND-THE-SAME-COMMIT-HALF says a diff is not finished while a residual it satisfied still says the thing
   is absent, and names the free tell as the commit's own SUBJECT naming what the residual asked for. That
   commit's subject is "capture the link phase, so a sibling world's §16.2.1.7.3.1 prologue is its own". The
   subject quoted the residual and the residual stood for a commit longer.
   IT IS NOT a `cow_capture_host_record` over the module graph, which is what the engine's own `unforkable`
   refusal prescribes: that primitive is a byte copy plus one dup per JSValue at a named offset, and a module
   record owns ATOMS and a counted array of JSVarRef* that no `val_off` can name — the identical reason cow.h
   gives for the for-in record not taking the byte arm. The refusal's premise ("no COW delta captures" those
   fields) is the claim this entry kind retired; its conclusion still holds for the var_ref double-count.
   HOW ITS ABSENCE WOULD SHOW, kept because it is the observation for the WHOLE mechanism and not for either
   half: a flow reaching module evaluation on a record whose status is BELOW linked, which the engine asserts
   at its own §16.2.1.6.1.3.1 entry, and `cowStateAsks.module` rising only on reaches made after a graph is
   already linked.
   WHAT IS STILL CONVENTIONAL rather than enforced is that a FUTURE site spells its write through the helper
   at all: nothing refuses a bare `m->status =`, and exactly two in the engine are sanctioned — the helper
   itself and `JS_ModuleEvalStateRestore`, whose own note says why routing IT would invert the mechanism,
   since a restore announcing itself offers the value being restored as this flow's first baseline.
   RETIREMENT: this goes when the build REFUSES a bare module-status write outside those two, so the shared
   spelling is enforced rather than conventional — MEASURED ABSENT with the command, so this condition is not
   born met: `grep -c moduleStatusWrite engine/build.mjs` answers 0 against `grep -c abiCheck engine/build.mjs`
   answering 4 as the armed control. */
/* The setter/ownership pair for a coroutine-state entry, chosen by its kind. */
static void cow_gd_install(const CowEntry *e, void *gd) {
    if (e->is_gendata == 2) JS_SetObjAsyncData(e->obj, gd);
    else if (e->is_gendata == 3) JS_SetObjAsyncGenData(e->obj, gd);
    else JS_SetObjGenData(e->obj, gd);
}
static void cow_gd_ref(const CowEntry *e, void *gd) {
    if (e->is_gendata == 2) JS_AsyncDataRef(gd);
    else if (e->is_gendata == 3) JS_AsyncGenDataRef(gd);
    else JS_GenDataRef(gd);
}
static void cow_gd_unref(JSContext *ctx, const CowEntry *e, void *gd) {
    if (e->is_gendata == 2) JS_AsyncDataUnref(ctx, gd);
    else if (e->is_gendata == 3) JS_AsyncGenDataUnref(ctx, gd);
    else JS_GenDataUnref(ctx, gd);
}

/* HOW MANY COROUTINE-ACTIVATION SWAPS THIS SESSION REACHED AND HOW MANY IT RECORDED, per sub-kind. LIFETIME
   COUNTS, raised by the producers and the one constructor below and lowered by nothing, handed out through
   cow_coro_swap_stats and printed on the swap census line.
   THEY ARE NOT cow_state_ask's PAIR AND CANNOT BE. A coroutine swap is an `is_gendata` entry, so it passes
   through neither cow_state_ask nor cow_state_entry_set and is invisible to that pair however cow.h's kind
   list grows: a run in which this kind recorded nothing and one in which it carried the traffic print the
   same bytes there. That is the same blindness the state pair was built to end, one entry kind over.
   THE PAIR IS A CALL AND AN ENTRY BECAUSE A BARE `made` OF ZERO IS TWO STATES, and for the async sub-kind
   those two take opposite work: the hook was never reached, or it was reached and DECLINED because no delta
   owned the swap. The first says nothing in this run resumed a shared suspended activation at all; the second
   says something did and the ownership arm this constructor performs still never ran. Only the call count
   separates them, and an entry count alone reports both as the same zero.
   `calls` IS NOT `asks`, AND THE WORD IS DIFFERENT BECAUSE THE GATE IS. cow_state_ask counts a reach that has
   already passed `cow_hooks_off() || !g_current`, so its zero means "not reached UNDER A RUNNING FLOW"; these
   are raised before any gate this file owns, so their zero means "not reached". Spelling them `asks` would
   claim a denominator they do not have.
   The gap differs per sub-kind: the (async) generator producer is handed its delta and returns early only to
   dedup-REPLACE a second clone of one object in one flow, so its gap is replacements; the async producer
   returns early only at the no-delta decline. */
static long g_coro_gen_calls, g_coro_gen_made, g_coro_async_calls, g_coro_async_made;
static long g_coro_agen_calls, g_coro_agen_made;

/* The census pair of a sub-kind. */
static void cow_coro_counts(int kind, long **calls, long **made) {
    *calls = kind == 2 ? &g_coro_async_calls : kind == 3 ? &g_coro_agen_calls : &g_coro_gen_calls;
    *made = kind == 2 ? &g_coro_async_made : kind == 3 ? &g_coro_agen_made : &g_coro_gen_made;
}

/* THE ONE CONSTRUCTOR OF A COROUTINE-STATE ENTRY — cow_state_entry_set's twin and written for its reason: the
   sub-kind and the two activation pointers are set together because an entry carrying one and not the others
   is read as a property write, and the count rides here so that a sub-kind added later is counted by EXISTING
   rather than by somebody remembering. The two producers agree on nothing else — one is a hook that must ask
   whether a delta exists, the other is called by the fork assembly with the delta in hand — and this is the
   line they share.
   THE ASSERT IS WHAT KEEPS A CALL FROM DRIFTING AWAY FROM THE ENTRY IT MAKES. A producer that records an
   entry without having counted its call gives that sub-kind a `made` its `calls` cannot cover, and the census
   then reports swaps against a denominator that never moved — which reads as a producer nobody reaches, the
   one answer this census exists to give. It fires on the FIRST such entry rather than on a census somebody
   reads later; delete either `++` in the producers below and this fires on that sub-kind's next entry. */
static void cow_gd_entry_set(CowEntry *e, int kind, void *base, void *cur) {
    long *made, *calls;
    DCHECK(kind >= 1 && kind <= 3,
           "a coroutine-state entry named a sub-kind that is not a GENERATOR object (1), an async "
           "resolve/reject CLOSURE (2) or an ASYNC GENERATOR object (3) — cow_gd_install, cow_gd_ref and "
           "cow_gd_unref fall to the generator arm for any other value, and would install a foreign record "
           "through JS_SetObjGenData");
    e->is_gendata = kind; e->g0 = base; e->g1 = cur;
    cow_coro_counts(kind, &calls, &made);
    ++*made;
    DCHECKF(*made <= *calls,
            "a coroutine-state entry of sub-kind `%s` was recorded without its producer having counted the "
            "CALL that made it, so this sub-kind's census reports entries against a denominator that never "
            "moved — which reads as a producer nothing reaches, the one question the pair exists to answer",
            kind == 2 ? "async" : kind == 3 ? "agen" : "gen");
}

/* WHICH COROUTINE SUB-KINDS THIS SESSION ACTUALLY SWAPPED — see the counters above for what the two halves of
   each pair mean and why they are a pair. Named out-params rather than a kind-indexed accessor because the
   sub-kind is a field of the entry with values the code spells directly, and an ordinal over it would be a name
   only while that stays true. */
void cow_coro_swap_stats(long *gen_calls, long *gen_made, long *async_calls, long *async_made,
                         long *agen_calls, long *agen_made) {
    if (gen_calls) *gen_calls = g_coro_gen_calls;
    if (gen_made) *gen_made = g_coro_gen_made;
    if (async_calls) *async_calls = g_coro_async_calls;
    if (async_made) *async_made = g_coro_async_made;
    if (agen_calls) *agen_calls = g_coro_agen_calls;
    if (agen_made) *agen_made = g_coro_agen_made;
}

/* JSTimeTravelHooks.async_fork — the async twin of the generator swap. The engine has already cloned the
   activation; this records the toggle so the clone is what this flow's closure names and the original stays the
   baseline every other arm finds. The delta ADOPTS the clone's creation reference.

   AND IT TAKES A SECOND ONE, BECAUSE THE CLOSURE MARKS WHAT IT NAMES. An async resolve/reject closure reports
   `mark_func(rt, &s->header)` for whatever `u.async_function_data` names (js_async_function_resolve_mark), so
   the installed pointer is a counted EDGE in gc_decref's arithmetic and must have a counted reference behind
   it. Adopting the clone's creation reference gives the DELTA one; it gives the EDGE none, so while this flow
   is applied the clone carried exactly one reference and had exactly one edge reported to it, gc_decref took
   it to zero, and the collector freed a live per-flow activation the delta still names in `g1`.

   THE ANALOGY THIS WAS WRITTEN FROM IS FALSE IN THE ONE FIELD THE COLLECTOR READS, which is why the sentence
   below is rewritten rather than deleted: a reader re-derives it. A GENERATOR's swap is sound because
   js_generator_mark walks the state's CONTENTS (async_func_mark) and reports NO edge to the JSGeneratorData —
   that struct has no JSGCObjectHeader at all, so its pointer is a pure per-flow toggle with nothing to count.
   A JSAsyncFunctionData HAS a header and IS collectable, so the same pointer swap moves an EDGE.

   THE SWAP WAS THE SINGLE DISSENTING SITE: the mint takes a reference (js_async_function_resolve_one), the
   mark reports one, and the finalizer releases whatever is INSTALLED — three sites that all read the closure
   as owning what it names, against one that did not.

   HOW ITS ABSENCE WOULD SHOW: gc_decref_child aborts on an unbacked mark edge whose CHILD is the async
   function object the freed clone's teardown released out of its frame's `cur_func`.
   WHETHER THIS PRODUCER IS REACHED AT ALL IS A NUMBER NOW AND NOT AN OPEN QUESTION: the census below counts
   the CALL and the ENTRY separately, so `async calls` of zero says nothing in the run resumed a shared
   suspended activation, and calls above zero with entries at zero says something did and took the decline arm
   directly beneath this line — the arm in which the ownership argument above is never exercised. */
void cow_capture_async_fork(JSContext *ctx, JSValueConst closure, void *base_data, void *cur_data) {
    CowDelta *d = g_current;
    /* COUNTED AHEAD OF THE GATE, which is the whole of what lets the census answer whether this hook fires:
       the arm below is a legitimate refusal, and at an entry count it is indistinguishable from the hook
       never having been reached. */
    g_coro_async_calls++;
    if (!d) {
        /* NO FLOW OWNS THE SWAP, so there is nothing to undo it and nothing to own the clone: DECLINE. The
           closure keeps naming the original, which is correct — with no delta there is no sibling to isolate
           from. The engine re-reads the closure and proceeds with whichever activation it finds. */
        JS_AsyncDataUnref(ctx, cur_data);
        (void)base_data;
        return;
    }
    /* AN ENTRY PRODUCER IS A CAPTURE, and this one ran with the hooks ARMED — the only producer here that did,
       together with cow_delta_add_gendata. It reached cow_room_for_one, which can sell a flow, with the page's
       write hook still pointed at this very delta. */
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (async_fork) — a lost activation swap corrupts a flow's timeline");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, closure);
    /* THE POINTER IS SWAPPED AND SO IS ONE REFERENCE. The closure's own mint reference stays on the ORIGINAL,
       which is what makes the original the baseline every other arm finds and what the closure is left holding
       once this delta is unapplied. What the clone needs is TWO: the creation reference, which the delta adopts
       and releases with the entry, and the one below that backs the mark edge the closure reports while this
       flow is applied. THIS SAID the ownership was not swapped at all, "exactly as a generator object's stays
       on its object-owned state" — the half about the original is right and the analogy is not, for the reason
       the banner gives: a JSGeneratorData is not a GC object and a JSAsyncFunctionData is. */
    cow_gd_entry_set(e, 2, base_data, cur_data);
    /* …and the reference that BACKS THE CLOSURE'S MARK EDGE, taken after the kind is set because that is what
       chooses the pair. It is released with the entry, by which point the delta is unapplied and the closure
       names the original again — the same "back on its original before teardown" invariant js_generator_
       finalizer already asserts for the generator twin. */
    cow_gd_ref(e, cur_data);
    JS_SetObjAsyncData(closure, cur_data);
    cow_capture_end();
}

static void cow_delta_add_coro(JSContext *ctx, CowDelta *d, int kind, JSValueConst obj, void *base,
                               void *cur);

/* JSTimeTravelHooks.gen_isolate and .agen_isolate — the resume-time twins of the fork assembly's generator swap.
   The engine has cloned the record because another flow may still name it; this installs the clone for the
   running flow and records the toggle, so the record every other arm finds stays as it was. The pointer is set
   before the entry is recorded because a dedup-REPLACE releases the clone the object names now. */
static void cow_capture_coro_isolate(JSContext *ctx, int kind, JSValueConst obj, void *base, void *cur) {
    CowDelta *d = g_current;
    CowEntry probe = { 0 };

    probe.is_gendata = kind; probe.obj = obj;
    DCHECK((kind == 3 ? JS_GetObjAsyncGenData(obj) : JS_GetObjGenData(obj)) == base,
           "a coroutine resume asked to isolate a record its object does not name");
    if (!d) {
        /* No flow owns the swap, so there is no sibling to isolate from: decline and release the clone. */
        cow_gd_unref(ctx, &probe, cur);
        return;
    }
    cow_gd_install(&probe, cur);
    cow_delta_add_coro(ctx, d, kind, obj, base, cur);
}
void cow_capture_gen_isolate(JSContext *ctx, JSValueConst genobj, void *base_gd, void *cur_gd) {
    cow_capture_coro_isolate(ctx, 1, genobj, base_gd, cur_gd);
}
void cow_capture_agen_isolate(JSContext *ctx, JSValueConst agobj, void *base_ad, void *cur_ad) {
    cow_capture_coro_isolate(ctx, 3, agobj, base_ad, cur_ad);
}

void cow_capture_module_eval(JSContext *ctx, void *mod) {
    CowDelta *d;
    COW_REFUSE_COMPILE_STINT("a module record's evaluation state");
    /* A SILENT `if (bad) return` PAST THIS HOOK IS THE LEAK IT EXISTS TO PREVENT, which is why this is an
       assert and not a skip: every one of the engine's six call sites holds a module record it took from the
       graph, so a NULL is this codebase's own logic wrong, and the write that follows the call then lands
       outside the running flow's delta and is seen by every sibling. The invariant is already asserted on the
       engine side — two linking sites DCHECK a module request's record against §16.2.1.9 — and was tolerated
       here. The return stays for release, where a lost capture is better than a dereference.
       RETIREMENT: this goes when the hook takes a type the engine cannot spell a NULL into. */
    DCHECK(mod != NULL,
           "cow: the module-evaluation capture was handed NO module record. Its caller is about to write a "
           "field this entry would have captured, and that write will be baseline state every sibling flow "
           "sees — the module read EVALUATED in a world that never evaluated it");
    if (!mod) return;
    d = cow_state_ask(COW_STATE_MODULE);
    if (!d) return;
    /* one entry per module: the FIRST baseline is the baseline */
    if (cow_hash_find(d, cow_key_state(COW_STATE_MODULE, mod)) >= 0) return;
    cow_capture_begin();
    void *blob = JS_ModuleEvalStateSave(ctx, mod);
    CHECK(blob, "cow: a module's evaluation state could not be captured — a sibling flow would inherit this "
                "flow's evaluation and read exports it never wrote");
    cow_room_for_one(d, "cow: OOM growing delta (module_eval)");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    cow_state_entry_set(d, e, COW_STATE_MODULE, mod); e->target = mod; e->a_base = blob;
    cow_capture_end();
}

/* Capture a BROWSER COMPONENT's own mutable C record before this flow changes it. A component that keeps state
   in its class opaque writes it where no property hook and no engine hook can see, so the write does not
   time-travel: Response's body-used latch, set by whichever arm of a fork read the reply first, left the reply
   consumed for every sibling, and the sibling's own first read threw `body stream already read`. The flow that
   read it is the only one that should see it read.
   The OWNER is held for the life of the entry, because `p` points INTO the record that object owns and a parked
   flow can outlive every other reference to it — a delta naming freed storage would write those bytes back over
   whatever now occupies them. The flow-private skip is the same generational test every other capture uses. */
void cow_capture_host_state_at(JSContext *ctx, JSValueConst owner, void *p, size_t n,
                               const char *file, int line) {
    CowDelta *d;

    /* A latch in a component record is written through this door as a record is through the record capture: it
       opens the latch's span of the record arena (static_guard.h) for the rest of the step. */
    if (p != NULL) static_guard_record_open(p, n);
    d = cow_state_ask(COW_STATE_HOST);
    if (!d) return;
    DCHECKF(p != NULL && n > 0,
            "a component asked to capture no state, at %s:%d — the call site has nothing to isolate",
            file, line);
    /* A POD LATCH ONLY, and this is where that is stated rather than only described. The blob is a memcpy, so a
       JSValue inside it becomes a reference nothing counts and the next restore frees a value the blob still
       names — cow.h's whole reason for the record arm below. A latch is a SCALAR; a record with several fields
       goes through cow_capture_host_record, which takes the layout (with n_val 0 when the record owns no value,
       as BroadcastChannel's does). Anything wider than a scalar reaching here is a record captured as bytes. */
    DCHECKF(n == 1 || n == 2 || n == 4 || n == 8,
            "a component captured MORE THAN A SCALAR through the byte arm, at %s:%d — cow_capture_host_state is "
            "for a POD latch, and a memcpy of a struct makes an uncounted reference out of any JSValue in it; "
            "capture the record through cow_capture_host_record with a CowRecord layout naming its owned values",
            file, line);
    DCHECKF(JS_IsObject(owner),
            "a component's state was captured with no owning object, at %s:%d — the storage it points into "
            "would be freed out from under a parked flow's delta", file, line);
    if (JS_ObjFlowGen(owner) > d->fork_gen) return;   /* flow-private skip — the O(shared-state) invariant */
    /* one entry per record: the FIRST baseline is the baseline */
    if (cow_hash_find(d, cow_key_state(COW_STATE_HOST, p)) >= 0) return;
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (host_state)");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, owner);
    cow_state_entry_set(d, e, COW_STATE_HOST, p); e->target = p; e->a_len = n;
    e->a_base = cow_state_save(ctx, e);   /* the bytes as this flow found them */
    cow_capture_end();
}

/* A SHARED ARRAY BUFFER'S STORAGE STATE — see cow.h for why the unit is the bytes and not a view's element,
   and why the extent rides in the same entry as the bytes.
   The identity of the entry is the buffer OBJECT and not a `target` pointer, because the storage a pointer
   would name is freed by a detach and reallocated by a resize; that is also why the save and the restore ask
   the buffer for its state rather than keeping the address they first saw.
   ONE CAPTURE FOR BOTH SITES — a byte write and a resize/transfer/detach raise the same hook, so this runs
   before either and the dedup below makes them one entry. The ordering that used to decide everything (write
   then resize, or resize then write) decides nothing now: whichever comes first takes the baseline, and the
   baseline it takes describes the whole storage either way. */
void cow_capture_body_mark(JSContext *ctx, JSValueConst body, JSBodyMark *mark) {
    COW_REFUSE_COMPILE_STINT("a body's entered mark");
    CowDelta *d = cow_state_ask(COW_STATE_BODY);
    if (!d) return;
    /* A session of one timeline has no other to keep the mark from, and calls no body for it: an entry would hold the realm of a
       document the timeline left. */
    if (!engine_session_forks()) return;
    DCHECK(JS_VALUE_GET_TAG(body) == JS_TAG_FUNCTION_BYTECODE && mark != NULL && mark->entered < JS_BODY_RAN,
           "a body mark was captured with no bytecode owner, or at its highest value — the entry would hold "
           "nothing alive under the byte, or the mark was raised past JS_BODY_RAN without the hook");
    /* An eval's body born after the fork is flow-private, as an object is; a compile stint's is every world's. */
    if (JS_BodyFlowGen(body) != JS_FLOW_GEN_COMPILE && JS_BodyFlowGen(body) > d->fork_gen) return;
    if (cow_hash_find(d, cow_key_state(COW_STATE_BODY, mark)) >= 0) return;
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (body mark)");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, body);
    cow_state_entry_set(d, e, COW_STATE_BODY, mark); e->target = mark; e->a_len = sizeof *mark;
    e->a_base = cow_state_save(ctx, e);   /* 0: the mark as this timeline found it */
    cow_capture_end();
}

void cow_capture_closure_mark(JSContext *ctx, JSValueConst fn) {
    COW_REFUSE_COMPILE_STINT("a closure's entered mark");
    CowDelta *d = cow_state_ask(COW_STATE_CLOSURE);
    uint8_t *mark = JS_ClosureEnteredMark(fn);
    CowEntry *e;

    if (!d) return;
    DCHECK(*mark == 0, "a closure's mark was captured after it was raised — the entry would hold the raised one");
    if (JS_ObjFlowGen(fn) > d->fork_gen) return;   /* flow-private */
    if (cow_hash_find(d, cow_key_state(COW_STATE_CLOSURE, mark)) >= 0) return;
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (closure mark)");
    e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, fn);
    cow_state_entry_set(d, e, COW_STATE_CLOSURE, mark); e->target = mark; e->a_len = sizeof *mark;
    e->a_base = cow_state_save(ctx, e);
    cow_capture_end();
}

void cow_capture_buffer(JSContext *ctx, JSValueConst abuf) {
    COW_CHECK_COMPILE_STINT(abuf, "the storage");
    CowDelta *d = cow_state_ask(COW_STATE_BUFFER);
    if (!d) return;
    uint32_t len;
    DCHECK(JS_IsObject(abuf), "a buffer's storage state was captured with no buffer object — the capture named "
                              "a VIEW where it must name the storage the view is a window onto");
    if (JS_ObjFlowGen(abuf) > d->fork_gen) return;   /* flow-private skip — the O(shared-state) invariant */
    /* A DETACHED buffer answers NULL, and skipping it is a POSITIVE STATEMENT rather than a hole a default
       fills: no operation in §25.1 re-attaches one, so a detached buffer's state is terminal and there is
       nothing a swap could put back or take away.
       WHAT IS NOT SKIPPED ANY MORE IS AN EMPTY ONE. `len == 0` stood here and was read as "nothing to
       isolate", which is true of the CONTENTS and false of the storage: a flow that resizes a zero-length
       resizable buffer up and writes into it left no entry at all, and the sibling inherited both the new
       extent and the write. The extent is in this entry now, so an empty buffer is captured like any other. */
    if (!JS_GetBufferBytes(abuf, &len)) return;
    /* one entry per buffer: the FIRST state is the baseline */
    if (cow_hash_find(d, cow_key_state(COW_STATE_BUFFER, JS_VALUE_GET_PTR(abuf))) >= 0) return;
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (buffer state)");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, abuf);
    cow_state_entry_set(d, e, COW_STATE_BUFFER, JS_VALUE_GET_PTR(abuf));
    e->a_base = cow_state_save(ctx, e);   /* the storage as this flow found it */
    cow_capture_end();
}

/* A SHARED OBJECT'S OWN STATE — see cow.h and the COW_STATE_OBJECT arm above. Captured per OBJECT and not per
   field, because the three fields are one object and the flow that reached one may write any of them; the
   dedup is therefore what makes six mutation sites cost one entry. */
void cow_capture_obj_state(JSContext *ctx, JSValueConst obj) {
    COW_CHECK_COMPILE_STINT(obj, "the own state");
    CowDelta *d = cow_state_ask(COW_STATE_OBJECT);
    if (!d) return;
    DCHECK(JS_IsObject(obj), "an object's own state was captured with no object");
    if (JS_ObjFlowGen(obj) > d->fork_gen) return;   /* flow-private skip — the O(shared-state) invariant */
    /* one entry per object: the FIRST state is the baseline */
    if (cow_hash_find(d, cow_key_state(COW_STATE_OBJECT, JS_VALUE_GET_PTR(obj))) >= 0) return;
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (obj_state) — a lost freeze/prototype/internal slot leaks "
                            "one flow's write into every sibling");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, obj);
    cow_state_entry_set(d, e, COW_STATE_OBJECT, JS_VALUE_GET_PTR(obj));
    e->a_base = cow_state_save(ctx, e);   /* the object as this flow found it */
    cow_capture_end();
}

/* A shared object's key order (COW_STATE_LAYOUT; see cow.h). A slot entry restores whether a key exists, and a
   removed key it puts back is appended, so this entry restores where each key stands. Per object, deduped,
   under the same generational skip as every capture; the first capture in a segment holds the order the
   segment's slot entries are restored against. */
void cow_capture_layout_state(JSContext *ctx, JSValueConst obj) {
    COW_CHECK_COMPILE_STINT(obj, "the key order");
    CowDelta *d = cow_state_ask(COW_STATE_LAYOUT);
    if (!d) return;
    DCHECK(JS_IsObject(obj), "an object's key order was captured with no object");
    if (JS_ObjFlowGen(obj) > d->fork_gen) return;   /* flow-private skip — the O(shared-state) invariant */
    if (cow_hash_find(d, cow_key_state(COW_STATE_LAYOUT, JS_VALUE_GET_PTR(obj))) >= 0) return;
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (layout) — a lost key order leaks one flow's key list into "
                            "every sibling");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, obj);
    cow_state_entry_set(d, e, COW_STATE_LAYOUT, JS_VALUE_GET_PTR(obj));
    e->a_base = cow_state_save(ctx, e);   /* the order as this flow found it */
    cow_capture_end();
}

/* AN ITERATION RECORD'S STATE — the same nineteen lines as cow_capture_obj_state, over a different unit, for
   the reason COW_STATE_ITER's banner gives: the cursor in an iterator's class opaque is neither a property nor
   one of that entry's three fields.
   THE CAPTURE POINT IS THE REACH AND NOT THE WRITE, which is the engine side's choice and is why there is no
   per-write hook to forget: quickjs routes both of OP_for_in_next's arms through one accessor, so a flow that
   TOUCHES the record captures it, and the dedup below makes that one entry per iterator per flow however many
   keys the walk yields.
   THE DEDUP IS THE HASH INDEX'S O(1) FIND, the same one every other capture uses. It used to be a linear scan
   of the whole head, under an argument that the two reachable cases were each cheap for their own reason: an
   unforked walk skips before the scan on the generational test, and a forked one scans a head cow_delta_fork
   has just emptied. That argument named its own retiring measurement and the measurement came back against it
   — not from this unit but from COW_STATE_HOST_REC, whose reach is a component's `*_of(v)` unwrap on a
   BASELINE object, which never takes the generational skip and never sees a short head. The case the argument
   did not cover is a long-lived flow that has not forked recently, and it is the ordinary one. */
void cow_capture_iter_state(JSContext *ctx, JSValueConst obj) {
    COW_CHECK_COMPILE_STINT(obj, "the iteration state");
    CowDelta *d = cow_state_ask(COW_STATE_ITER);
    if (!d) return;
    DCHECK(JS_IsObject(obj), "an iteration record's state was captured with no object");
    if (JS_ObjFlowGen(obj) > d->fork_gen) return;   /* flow-private skip — the O(shared-state) invariant */
    /* one entry per iterator: the FIRST state is the baseline */
    if (cow_hash_find(d, cow_key_state(COW_STATE_ITER, JS_VALUE_GET_PTR(obj))) >= 0) return;
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (iter_state) — a lost cursor leaves two arms of a fork "
                            "splitting one enumeration, each walking a proper subset of it");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, obj);
    cow_state_entry_set(d, e, COW_STATE_ITER, JS_VALUE_GET_PTR(obj));
    e->a_base = cow_state_save(ctx, e);   /* the walk as this flow found it */
    cow_capture_end();
}

/* THE SESSION'S CONTEXT — see cow.h. One document, one context; the DOM delta keeps its own for the same
   reason and by the same route. */
static JSContext *g_cow_ctx;
void cow_set_ctx(JSContext *ctx) { g_cow_ctx = ctx; }

/* WHICH COMPONENT ASKED — the head of the list of expansions that have been reached. See cow.h for why the
   identity is the expansion's own storage rather than its `(file, line)`, and why there is no table. */
static CowHostRecSite *g_host_rec_sites;

/* A SITE'S FIRST ASK FILES IT, and this runs at most once per call site in the life of the instance — which is
   what makes the duplicate check below affordable at O(sites) and the hot path a single pointer test.
   THE DUPLICATE CHECK IS OVER THE LABEL AND NOT OVER THE STORAGE, and that is the whole of what it can find:
   two distinct statics CANNOT be the same site, so a collision here means two expansions are wearing one
   address — which is what a `static inline` in a HEADER would produce the day somebody writes one, since the
   macro would then expand once per including translation unit under one `__FILE__` and one `__LINE__`. The
   rows would look like a census with a duplicated key and the sum would still close, so nothing downstream
   could tell. Today every call site is in a `.c`; this is what says so out loud the day one is not. */
static bool cow_host_rec_site_unfiled(const char *file, int line) {
    const CowHostRecSite *o;
    for (o = g_host_rec_sites; o; o = o->next)
        if (o->line == line && strcmp(o->file, file) == 0) return false;
    return true;
}

static void cow_host_rec_site_register(CowHostRecSite *s, const char *file, int line) {
    DCHECK(file != NULL, "a component-record capture reached this file with no `__FILE__` — the address is "
                         "captured at the macro's expansion, so a call with none is a caller that reached "
                         "cow_capture_host_record_at directly and named a site nothing can print");
    DCHECKF(cow_host_rec_site_unfiled(file, line),
            "two component-record capture sites are filing under ONE address — %s:%d is already on the "
            "per-site census and a second expansion has reached it. The identity of a site is its own static, "
            "so this is one expansion reached from two translation units, which is what a `static inline` in "
            "a HEADER does; the census would then carry a duplicated key and its sum would still close, so "
            "nothing further down could tell", file, line);
    s->file = file;
    s->line = line;
    s->next = g_host_rec_sites;
    g_host_rec_sites = s;
}

/* WHAT THE ROWS ADD UP TO — asked from the DCHECK below and nowhere else, so it reads and decides nothing,
   which is what a DCHECK condition must be. A FUNCTION, because DCHECKF's
   release expansion is `sizeof` over its CONDITION, and a loop cannot be written inside one. */
static long cow_host_rec_site_sum(void) {
    const CowHostRecSite *s;
    long sum = 0;
    for (s = g_host_rec_sites; s; s = s->next) sum += s->asks;
    return sum;
}

/* THE ROWS, AND THE PARTITION'S IDENTITY ARMED ON EVERY READ OF THEM — see cow.h. It is checked HERE, at the
   one door a consumer comes through, rather than left to whoever renders them: the rows are a partition of
   `g_state_asks[COW_STATE_HOST_REC]` — the same number `cowStateAsks.hostRec` publishes — so a consumer that
   takes a share off these rows is taking it against that denominator whether or not it says so, and the two
   sides CAN disagree, which is the test CLAUDE.md puts on an assert: add a second capture path reaching
   cow_state_ask for this kind without passing a site, or an early return between the ask and the site's
   increment, and this fires on the next census rather than on a table somebody reads later and believes.
   IT IS NOT THE ONLY STATEMENT OF THIS IDENTITY AND THE OTHER ONE IS THE HALF THAT SURVIVES A RELEASE BUILD:
   engine/build.mjs's @SWAP reader sums the RENDERED rows against the `cowStateAsks.hostRec` it is handed in
   the same census, which is a different subject — this one checks the COUNTERS and that one checks the
   DOCUMENT, so a row lost between here and the composer is visible there and nowhere else. */
const CowHostRecSite *cow_host_rec_sites(void) {
    DCHECKF(cow_host_rec_site_sum() == g_state_asks[COW_STATE_HOST_REC],
            "the per-site component-record census sums to %ld over its rows against %ld asks of that kind — "
            "a site's count is raised in the same breath as the kind's, immediately after the prologue that "
            "raises it and before this unit's own gate, so a difference is an ask that reached "
            "cow_state_ask(COW_STATE_HOST_REC) by a path carrying no site, or an early return added between "
            "the two. Every reading composed from these rows would then be a share of a denominator the rows "
            "do not add up to",
            cow_host_rec_site_sum(), g_state_asks[COW_STATE_HOST_REC]);
    return g_host_rec_sites;
}

void cow_capture_host_record_at(JSValueConst owner, void *p, const CowRecord *rec,
                                const char *file, int line, CowHostRecSite *site) {
    JSContext *ctx = g_cow_ctx;
    CowDelta *d;

    /* The one door a flow writes a record through: inside a step the record arena is read-only (static_guard.h),
       and this opens the record for the rest of the step, whether or not the capture below has anything to keep. */
    if (p != NULL && rec != NULL) static_guard_record_open(p, rec->size);
    /* A record a mark function walks is part of the heap's graph, so a write to it falsifies a standing cycle
       collection trial whether or not a delta records it. Before cow_set_ctx names the session's context no
       collection is driven by steps (engine_sched_begin drives it after), so there is no trial to falsify. */
    if (ctx != NULL)
        JS_MutatorEnter(JS_GetRuntime(ctx));
    d = cow_state_ask(COW_STATE_HOST_REC);
    if (!d) return;
    /* THE SITE'S ASK, IN THE SAME BREATH AS THE KIND'S AND BEFORE THIS UNIT'S OWN GATE — which is what makes
       the rows a partition of `cowStateAsks.hostRec` rather than a second census with its own denominator.
       Counting at the MACRO instead would have counted the reaches this file's prologue correctly drops (hooks
       off, no current delta), so the rows would run ahead of the kind and cow_host_rec_sites would fire.
       THE COST IS ONE POINTER TEST AND ONE ADD on eight bytes that are in L1 by construction: it is the same
       static every time this site runs, so it adds no reference to a cold line — which is the only thing that
       could matter across the hundred-odd million asks this row exists to attribute. The branch is taken once
       per call site in the life of the instance. */
    DCHECK(site != NULL, "a component record was captured with no census site — the site is the macro's own "
                         "static and arrives with the address, so a NULL one is a caller that reached this "
                         "function directly and whose asks would be counted in the kind and in no row");
    if (!site->file) cow_host_rec_site_register(site, file, line);
    site->asks++;
    DCHECKF(ctx != NULL,
            "a component record was captured before cow_set_ctx named the session's context, at %s:%d",
            file, line);
    DCHECKF(p != NULL && rec != NULL && rec->size > 0,
            "a component record was captured with no layout, at %s:%d", file, line);
    DCHECKF(JS_IsObject(owner),
            "a component record was captured with no owning object, at %s:%d — the storage it points into "
            "would be freed out from under a parked flow's delta", file, line);
    /* THE LAYOUT IS A REFERENCE-COUNT CONTRACT, so its shape is asserted where it is used and not left to the
       reader of the offset list. Each entry names a JSValue this capture will DUP and this delta will later
       FREE, so an offset that runs off the end of the record dups whatever is next in memory, an unaligned one
       reads a value that is not there, and a DUPLICATED offset dups one field twice and frees it twice — which
       is the failure a hand-written `*_VALS[]` produces when a field is added by copying the line above it. */
    /* Asked once per (site, layout): the layout is a compile-time constant and the site a macro expansion, so `rec`
       is the same static every time a given site runs. Every assertion still fires, at the site's first ask. */
    if (rec != site->checked) {
    /* Having a layout and being capturable are two questions: a layout with owned pointers is for the runtime's
       release, mark and graph writer, and a byte copy of it would alias every pointer it owns. */
    DCHECKF(rec->n_fields == 0,
            "a record whose layout owns %d pointer field(s) reached the byte capture at %s:%d — the copy would "
            "alias them and the restore free them twice; capturing such a record is unbuilt",
            rec->n_fields, file, line);
    for (int vi = 0; vi < rec->n_val; vi++) {
        DCHECKF((size_t)rec->val_off[vi] + sizeof(JSValue) <= rec->size,
                "a component record's layout names an owned value PAST THE END of the record — entry %d, offset "
                "%u, in a record of %zu bytes, captured at %s:%d. The capture would dup whatever follows it in "
                "memory and the restore would free it",
                vi, (unsigned)rec->val_off[vi], rec->size, file, line);
        DCHECKF(rec->val_off[vi] % _Alignof(JSValue) == 0,
                "a component record's layout names an owned value at an offset no JSValue can sit at — entry "
                "%d, offset %u, captured at %s:%d. The field named is not the field the finalizer frees",
                vi, (unsigned)rec->val_off[vi], file, line);
        for (int vj = 0; vj < vi; vj++)
            DCHECKF(rec->val_off[vj] != rec->val_off[vi],
                    "a component record's layout names one owned value TWICE — entries %d and %d both name "
                    "offset %u, captured at %s:%d. The capture dups it twice and the delta frees it twice, "
                    "which is a refcount underflow on a value the page still holds",
                    vj, vi, (unsigned)rec->val_off[vi], file, line);
    }
    site->checked = rec;   /* INSIDE the guard and AFTER the loop: a layout that aborts never records
                              itself as validated, and a repeat ask stores nothing at all. */
    }
    if (JS_ObjFlowGen(owner) > d->fork_gen) return;   /* flow-private skip — the O(shared-state) invariant */
    /* one entry per record: the FIRST state is the baseline */
    if (cow_hash_find(d, cow_key_state(COW_STATE_HOST_REC, p)) >= 0) return;
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (host_record)");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, owner);
    cow_state_entry_set(d, e, COW_STATE_HOST_REC, p); e->target = p; e->rec = rec;
    e->a_base = cow_state_save(ctx, e);   /* the record as this flow found it */
    cow_capture_end();
}

/* Does the layout NAME this slot? The one question the layout makes answerable at a write, asked from the
   DCHECK below and nowhere else — it reads and decides nothing, which is what a DCHECK condition must be. */
static bool cow_record_names_slot(const void *p, const CowRecord *rec, const JSValue *slot) {
    size_t off = (size_t)((const char *)slot - (const char *)p);
    int i;
    for (i = 0; i < rec->n_val; i++)
        if ((size_t)rec->val_off[i] == off) return true;
    return false;
}

bool cow_gen_is_running_flows(uint32_t gen) {
    if (cow_hooks_off() || !g_current) return true;
    return gen > g_current->fork_gen;
}

/* Whether the running flow may write the record `p` that `owner` owns: no delta is routed, `owner` was created after
   the flow's last fork, or the flow's head holds the record's entry. Asked from the DCHECK below and nowhere else. */
static bool cow_host_record_held(JSValueConst owner, const void *p) {
    if (cow_hooks_off() || !g_current) return true;
    if (JS_ObjFlowGen(owner) > g_current->fork_gen) return true;
    return cow_hash_find(g_current, cow_key_state(COW_STATE_HOST_REC, (void *)p)) >= 0;
}

/* PUBLISH BEFORE RELEASE — see cow.h for the defect this exists to make impossible. It captures NOTHING: the
   isolation is taken by the component's write accessor, which calls cow_capture_host_record before it answers the
   record, and this asserts it was. What this owns is the ORDER. */
void cow_record_set_at(JSContext *ctx, JSValueConst owner, void *p, const CowRecord *rec, JSValue *slot,
                       JSValue v, const char *file, int line) {
    JSValue old;

    DCHECKF(p != NULL && rec != NULL && slot != NULL,
            "a component record's owned slot was written with no record, no layout or no slot, at %s:%d — the "
            "write cannot be checked against the list the finalizer frees and the gc_mark walks", file, line);
    DCHECKF((const char *)slot >= (const char *)p &&
            (const char *)slot + sizeof(JSValue) <= (const char *)p + rec->size,
            "a component record's owned slot was written THROUGH A SLOT OUTSIDE THE RECORD, at %s:%d — the "
            "pointer names storage this layout does not describe, so the value published here is one no "
            "finalizer will free and no gc_mark will walk", file, line);
    /* THE OFFSET IS PRINTED BECAUSE THE REMEDY IS AN `offsetof`. The address alone names the write; the number
       names the FIELD, which is the operand of the instruction this message gives — and a record whose slots
       are a run of JSValues is one a reader would otherwise have to count by hand to act on. */
    DCHECKF(cow_record_names_slot(p, rec, slot),
            "a component record's owned slot was written at an offset the layout does not NAME — offset %zu, "
            "written at %s:%d. The layout is the one statement of what the record owns, so a field the write "
            "knows about and `*_VALS[]` does not is a value the finalizer leaks, the gc_mark misses (leaving "
            "the reference gc_decref subtracts, so its cycle is never collected) and the COW capture neither "
            "dups nor restores; add the field's offsetof to the record's layout",
            (size_t)((const char *)slot - (const char *)p), file, line);
    DCHECKF(cow_host_record_held(owner, p),
            "a component record's owned slot was written at %s:%d by a flow that did not capture the record — "
            "the write takes the record through its write accessor, never through the read one", file, line);
    /* PUBLISHED FIRST. From this store on, a collection reaching the record through the component's gc_mark
       reads the new value — so the release below may run a host finalizer, and the caller's construction of
       `v` may have collected, with the slot naming a live value throughout. */
    old = *slot;
    *slot = v;
    JS_FreeValue(ctx, old);
}

void cow_capture_varref(JSContext *ctx, void *vref) {
    COW_REFUSE_RELEASE_WRITE("a closure cell");
    COW_REFUSE_COMPILE_STINT("a closure cell");
    if (cow_hooks_off() || !g_current || !vref) return;
    CowDelta *d = g_current;
    if (cow_hash_find(d, cow_key_cell(vref)) >= 0) return;   /* capture each cell ONCE (O(1)) */
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (var_ref)");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->base.value = JS_VarRefGetValue(vref);   /* owned dup of the cell's current (baseline) value; a cell has
                                                  no attributes and no accessor half, so the rest stays zero */
    e->vref = vref;
    JS_VarRefRef(vref);                  /* the DELTA owns it: the cell's own frames may die before the delta does */
    cow_hash_add_last(d);
    cow_capture_end();
}

/* Record a per-flow generator-state swap (see cow.h). Dedup-REPLACES an existing entry for the same generator
   (a re-fork inside this flow): release the previous clone, adopt the new one, keep the ORIGINAL base pointer. */
void cow_delta_add_gendata(JSContext *ctx, CowDelta *d, JSValueConst genobj, JSForkRecordKind kind,
                           void *base_gd, void *cur_gd) {
    DCHECK(kind == JS_FORK_RECORD_GENERATOR || kind == JS_FORK_RECORD_ASYNC_GENERATOR,
           "a fork recorded a coroutine record of no kind the swap knows");
    cow_delta_add_coro(ctx, d, kind == JS_FORK_RECORD_ASYNC_GENERATOR ? 3 : 1, genobj, base_gd, cur_gd);
}

/* The generator and async generator producer: one swap entry per object per delta. */
static void cow_delta_add_coro(JSContext *ctx, CowDelta *d, int kind, JSValueConst obj, void *base, void *cur) {
    void *gp = JS_VALUE_GET_PTR(obj);
    long *calls, *made;
    /* COUNTED AHEAD OF THE DEDUP, which is this producer's only early return — it is handed its delta and has
       no gate to decline at — so `calls - made` is exactly the replacements of one object's clone inside one
       flow and never a refusal. */
    DCHECK(kind == 1 || kind == 3, "the swap producer records a generator (1) or an async generator (3) record");
    cow_coro_counts(kind, &calls, &made);
    ++*calls;
    for (int i = 0; i < d->n; i++) {
        CowEntry *e = COW_E(d, i);
        if (e->is_gendata == kind && JS_VALUE_GET_PTR(e->obj) == gp) {
            cow_gd_unref(ctx, e, e->g1);   /* drop the previous clone; the new clone's creation ref transfers here */
            e->g1 = cur;
            (void)base;                    /* base stays e->g0, the record named before this flow's first clone */
            return;
        }
    }
    /* THE SIBLING'S DELTA IS STILL A DELTA, and growing one is still an allocation that can sell a flow. This
       producer is called by the fork assembly rather than by a hook, so it never had a scope; that made it safe
       only for as long as its one caller keeps the reclaim disarmed across the assembly, which is a fact about
       engine.c and not about this line. */
    cow_capture_begin();
    cow_room_for_one(d, "cow: OOM growing delta (gendata) — a lost generator swap corrupts per-flow state");
    CowEntry *e = COW_E(d, d->n++);
    cow_entry_init(e);
    e->obj = JS_DupValue(ctx, obj);
    cow_gd_entry_set(e, kind, base, cur);   /* adopts cur's creation ref (freed on delta free) */
    cow_capture_end();
}

/* PASS 1 of an unapply — READ this entry's flow-side state off the live heap. Writes nothing to the heap. */
static void cow_save_cur(JSContext *ctx, CowEntry *e) {
    if (e->is_gendata) return;   /* a fixed toggle between two activations: nothing is read back */
    if (e->is_state) {           /* blob state: what THIS flow produced, for apply to re-install */
        cow_state_free(JS_GetRuntime(ctx), e, e->a_cur);
        e->a_cur = cow_state_save(ctx, e);
        return;
    }
    if (e->is_map) return;       /* an UNDO-LOG entry: it inverts, it does not read the collection back */
    if (e->vref) {               /* closure cell: a value, never a descriptor — see the CowEntry comment */
        if (e->cur_state != COW_CUR_UNRECORDED) cow_desc_free(ctx, &e->cur);
        e->cur.value = JS_VarRefGetValue(e->vref); e->cur_state = COW_CUR_PRESENT;
        return;
    }
    JSPropertyDescriptor cur;
    int has;
    /* SLOTS, for the reason the baseline read states — the two must ask the same question or the flow's own
       state and its baseline are two different objects' answers. */
    has = JS_GetOwnSlotDesc(ctx, &cur, e->obj, e->atom);
    DCHECK(has >= 0, "reading back a captured slot threw — a delta holds something that is not an object, "
                     "and a context switch has no flow base to run an exception on");
    DCHECK(has > 0 || (JS_IsUndefined(cur.value) && cur.flags == 0),
           "an ABSENT slot was recorded carrying a descriptor — apply would write it back and re-create the "
           "property this flow deleted");
    if (e->cur_state != COW_CUR_UNRECORDED) cow_desc_free(ctx, &e->cur);
    e->cur = cur;
    if (has > 0) cow_desc_note_storage(ctx, e, &e->cur);
    e->cur_state = has > 0 ? COW_CUR_PRESENT : COW_CUR_ABSENT;
}

/* PASS 2 of an unapply — put the BASELINE back. Writes the heap; reads nothing of the flow's. */
static void cow_restore_base(JSContext *ctx, CowEntry *e) {
    if (e->is_gendata) { cow_gd_install(e, e->g0); return; }   /* restore the shared original */
    if (e->is_state) { cow_state_restore(ctx, e, e->a_base); return; }
    if (e->is_map) {   /* invert the flow's record mutation: ADD->delete, OVERWRITE/DELETE->restore old value */
        /* A WEAK entry whose key has been collected inverts to NOTHING, and that is exact: the key is
           unreachable, so no arm can look the record up and neither re-adding it nor removing it is
           observable. A strong entry is always live. */
        if (!cow_map_live(e)) return;
        if (e->map_op == COW_MAP_ADD) e->map_ord = JS_MapDeleteRecord(ctx, e->obj, cow_map_key(e));
        /* AT ITS POSITION — a DELETE's inverse CREATES the record, and where it lands is observable. An
           OVERWRITE's carries JS_MAP_POS_TAIL and never reaches the placement: its record is still there.
           A WEAK entry always carries the tail: its collection is not iterable, so there is no order to put
           anything back into — the engine asserts that at JS_MapAddRecord. */
        else JS_MapAddRecord(ctx, e->obj, cow_map_key(e), cow_map_base(e), e->map_pos, e->map_ord);
        return;
    }
    if (e->vref) {
        DCHECK(e->base.flags == 0 && JS_IsUndefined(e->base.getter),
               "a closure cell was recorded carrying property ATTRIBUTES — a cell is storage and not a "
               "property, so whatever wrote those read the cell as something it is not");
        JS_VarRefSetValue(ctx, e->vref, JS_DupValue(ctx, e->base.value));
        return;
    }
    uint32_t ai;
    if (e->existed)
        /* THE BASELINE DESCRIPTOR, PUT BACK — as a SLOT WRITE, which is the same thing the read side has
           always been. This was a JS_SetProperty: a [[Set]], an operation THROUGH the slot, which walks the
           prototype chain, calls a setter, and consults `writable` and `extensible` — and refuses by THROWING
           (it carries JS_PROP_THROW) inside a context switch with no flow base to run the exception on. Three
           shapes reached it and each left a pending TypeError belonging to no flow, which the next thing to
           check for an exception read as its own: a slot the flow narrowed with a define (Object.freeze,
           `{writable:false}`); a slot the flow DELETED off a non-extensible object; and a SPURIOUS capture
           whose write then threw (`Math.PI = 1` in a flow captures, fails, and comes back here to put back a
           value the slot never stopped holding). None of them can arise: JS_SetOwnSlotDesc asks none of those
           questions. And what it puts back is now the WHOLE state — the C/W/E bits and, where the slot is an
           accessor, its getter/setter pair — so the flow's own `Object.freeze` on shared state comes back off,
           which is the half that used to have an assert standing where the mechanism belonged. */
        {
            JSPropertyDescriptor d = cow_desc_dup(ctx, &e->base);
            JS_SetOwnSlotDesc(ctx, e->obj, e->atom, &d);
        }
    else if (JS_IsArrayDenseSlot(e->obj, e->atom, &ai))
        /* flow-CREATED DENSE ELEMENT: shrink the dense part past it, which is what removing one is. A
           JS_DeleteOwnSlot would convert the fast array to a slow one for every sibling. Entries are processed
           in reverse (highest index first), so a contiguous run of appends shrinks one-by-one; cur was saved in
           pass 1 so apply re-appends it.
           THE LENGTH IS NOT TOUCHED, and the sentence that used to stand here — "the array's length is derived
           from these entries rather than captured as the slot it is" — was true only while `length == count`.
           This reached the shrink through a LENGTH WRITE, so a flow's `buf[0]='a'` on a baseline
           `new Array(10)` unapplied to `buf.length === 0` for every sibling. The length is a captured slot now
           (cow_capture_append takes it beside the element), which also makes these two entries order-INDEPENDENT
           rather than order-critical: neither one's restore can move what the other one restores. */
        JS_ArrayTruncateDense(ctx, e->obj, ai);
    else
        /* THE FLOW'S OWN CREATION, REMOVED — as a SLOT REMOVAL, for the reason the write above is a slot write.
           This was JS_DeleteProperty, the [[Delete]] OPERATION, which 10.1.10.1 makes refuse a non-configurable
           slot: `Object.defineProperty(shared,"x",{value:1})` defaults C/W/E to false, so the commonest way a
           flow creates a slot was one the unapply could not take back out — it stood in the baseline for every
           sibling, and the assert that reported it is gone because the mechanism it named is here. */
        JS_DeleteOwnSlot(ctx, e->obj, e->atom);
}

static bool cow_entry_is_layout(const CowEntry *e) {
    return e->is_state && e->state_kind == COW_STATE_LAYOUT;
}

/* A SAVE IS A READ OF THE SAME HEAP A RESTORE WRITES, so ALL of one segment's entries are read BEFORE ANY of
   them is put back. Interleaving them — one loop that saved entry i and immediately restored it — made an
   entry's record of "what this flow has" depend on what a LATER-CAPTURED entry's restore had already changed,
   and the two entries that do that to each other are an array's length and its elements: `arr.length = 5`
   followed by `arr[3] = v` restores the element first, which truncates the array back to 3 (see
   cow_restore_base), and only then reads the length — recording the 3 that truncation had just produced
   instead of the 5 the flow set, so the flow resumed holding a length it never had. The two
   passes cost one extra walk of an array the swap already walks twice, and they are what make the record of a
   flow's state a statement about the flow rather than about the order its writes happened to be captured in.
   Pass 2 runs in REVERSE (symmetric with apply's forward replay); pass 1's order cannot matter, because it
   writes nothing the next entry could read.
   ACROSS segments the interleave is CORRECT and stays: cow_install_chain unapplies the topmost segment whole
   before the one below it, because the lower segment's flow-side state is precisely what the upper one's
   restore puts back. The invariant is within ONE frozen unit, whose entries are one flow's writes at one
   instant and are deduped, so no slot appears twice. */
/* `dying` is whether the unit is being freed: no apply will read its flow side, so none is saved, and the walk asks the
   allocator for nothing, which a release inside an unfunded sale may not (engine.c's engine_sale_release). */
static void cow_unapply_entries(JSContext *ctx, const CowEntries *ents, int n, bool dying) {
    for (int i = 0; !dying && i < n; i++) cow_save_cur(ctx, CowEntries_at(ents, (size_t)i));
    for (int i = n - 1; i >= 0; i--) {
        CowEntry *e = CowEntries_at(ents, (size_t)i);
        if (!cow_entry_is_layout(e)) cow_restore_base(ctx, e);
    }
    /* pass 3: the key orders, which permute the keys the slot entries have just put back, and the element storage
       of an array the flow converted, whose baseline elements all stand again */
    for (int i = 0; i < n; i++) {
        CowEntry *e = CowEntries_at(ents, (size_t)i);
        if (cow_entry_is_layout(e)) cow_restore_base(ctx, e);
        else cow_storage_put(ctx, e, &e->base);
    }
}

/* UNAPPLY (flow -> parked): ONLY THE HEAD. The base chain stays applied and g_cow_installed says so — the
   incoming flow's apply decides how much of it has to move, which for a sibling is none of it. */
void cow_unapply(JSContext *ctx, CowDelta *d) {
    if (!d) return;
    /* …AND UNAPPLIED ONCE. The second unapply's pass 1 reads a heap the first one has already put the BASELINE
       back into, so it records the baseline as this flow's own state and the next apply replays that — the
       flow resumes having lost every write this delta holds, which is the same loss as the apply above and
       arrives by the opposite route. */
    DCHECK(d->head_applied,
           "a COW delta was unapplied while its head was NOT on the heap — the read-back pass records the "
           "BASELINE as this flow's state, so the next apply replays the baseline and the flow resumes having "
           "lost every write this delta holds");
    cow_swap_begin();
    cow_unapply_entries(ctx, &d->e, d->n, false);
    d->head_applied = 0;
    g_heads_applied--;
    cow_swap_end();
    DCHECK(g_cow_installed == d->base,
           "the applied heap chain is not the running flow's — a delta was swapped without going through "
           "cow_apply, so the heap is showing a chain nobody is running");
}

/* `who` NAMES THE CALLER BECAUSE THE ASSERT BELOW CANNOT. This is a shared helper with three call sites (a
   flow's head, a segment of the installed chain, and the segment a fork has just frozen), so a DCHECK written
   here stamps ONE file:line for all of them and its remedy — "find who applied a head that was never
   unapplied" — would name an action with no object. The operand is what addresses it. */
static void cow_apply_entries(JSContext *ctx, const CowEntries *ents, int n, const char *who) {
    uint32_t at;

    for (int i = 0; i < n; i++) {   /* an array this flow converted, before the slots only the converted form holds */
        CowEntry *e = CowEntries_at(ents, (size_t)i);
        if (e->cur_state == COW_CUR_PRESENT) cow_storage_put(ctx, e, &e->cur);
    }
    for (int i = 0; i < n; i++) {   /* forward: replay the writes over the chain below */
        CowEntry *e = CowEntries_at(ents, (size_t)i);
        if (e->is_gendata) { cow_gd_install(e, e->g1); continue; }   /* install this flow's own clone */
        if (cow_entry_is_layout(e)) continue;   /* after every slot, below */
        if (e->is_state) {
            /* THE BANNER BELOW SAYS THIS SENTENCE IS "SAID ONCE FOR THE WHOLE UNIT" AND IT WAS NOT: its
               `DCHECKF` reads `cur_state`, which is the PROPERTY and CELL entry's recorded-ness, and a state
               entry records its flow side in `a_cur` and never touches `cur_state` at all — so every state
               entry `continue`s past the check five lines above the claim. The HOST arm of cow_state_restore
               held the invariant for one kind by accident of what would crash, which is the very asymmetry
               that banner set out to end; this is it stated for the kind whose violation is a VALUE. The two
               sides can disagree: apply a state entry whose flow side no unapply has read back and this
               fires, which is the same reachability argument the banner makes and not a second one. */
            DCHECKF(e->a_cur != NULL,
                    "a COW apply met a STATE entry whose flow-side blob was never saved — entry %d of %d, kind "
                    "`%s`, applied by %s. MODULE and ASYNC restore a NULL blob as a NO-OP, so this flow resumes "
                    "on whatever a sibling left in that module's evaluation state or that promise's settlement. "
                    "Either this unit was applied without having been unapplied, or an entry was appended to a "
                    "head that was not on the heap — the two are told apart by which caller is named",
                    i, n, cow_state_kind_name(e->state_kind), who);
            cow_state_restore(ctx, e, e->a_cur);   /* re-install what this flow produced */
            continue;
        }
        if (e->is_map) {   /* replay the flow's record mutation: ADD/OVERWRITE->set new value, DELETE->delete */
            if (!cow_map_live(e)) continue;   /* the key is gone; see the unapply arm */
            if (e->map_op == COW_MAP_DELETE) e->map_ord = JS_MapDeleteRecord(ctx, e->obj, cow_map_key(e));
            /* AT THE TAIL, and that is the OPERATION's position rather than the entry's: an add appended when
               it happened, and a forward replay runs the entries in the order they were captured over the state
               they were captured against, so appending reproduces it. */
            else JS_MapAddRecord(ctx, e->obj, cow_map_key(e), cow_map_cur(e), JS_MAP_POS_TAIL, e->map_ord);
            continue;
        }
        /* NEVER SWITCHED OUT SINCE THE CAPTURE, WHICH IS A STATE NO APPLY MAY MEET. The skip itself is
           right — an entry whose flow-side state was never read back has nothing to replay, and its write is
           still standing in the heap — and it is the PREMISE that has to hold: that the write is still
           standing. It is not, if anything moved the chain underneath in between, and then this `continue`
           turns a lost write into a no-op that reads as correct, which is §A-FIELD-A-CONSUMER-DEFAULTS
           performed by a swap. The state is unreachable, and that is now a statement rather than a reading:
           an entry is only ever appended while the delta is `g_current`, which head_applied's asserts make
           equivalent to "applied", so a head cannot gain an entry and be applied again without an unapply in
           between; and a SEGMENT's entries were saved by the unapply that froze them or by the park that
           switched their flow out. The `continue` stays for release, where a lost write is still better than
           a write of a value nobody recorded.
           AND ONE ENTRY KIND HAS BEEN ASSERTING THIS ALL ALONG, BY ACCIDENT OF WHAT WOULD CRASH. The HOST
           arm of cow_state_restore already refuses a re-apply with nothing recorded, in these words: "reaching
           here with nothing recorded means this flow was switched INTO without ever having been switched out
           of — the swap is not a pair". It is asserted THERE because a byte copy from a NULL blob segfaults
           and the ASYNC arm beside it tolerates one — so the invariant was held for the kind whose violation
           is loud and left silent for the kinds whose violation is a value, which is every captured binding
           and every shared slot. This is the same sentence, said once for the whole unit. */
        DCHECKF(e->cur_state != COW_CUR_UNRECORDED,
                "a COW apply met an entry whose flow-side state was never saved — entry %d of %d, applied by "
                "%s. The write that entry recorded is being replayed as NOTHING, so a captured binding or slot "
                "comes back at its pre-write BASELINE inside the very flow that wrote it. Either this unit was "
                "applied without having been unapplied, or an entry was appended to a head that was not on the "
                "heap — the two are told apart by which caller is named",
                i, n, who);
        if (e->cur_state == COW_CUR_UNRECORDED) continue;
        if (e->vref) {
            DCHECK(e->cur_state == COW_CUR_PRESENT,
                   "a closure cell was recorded ABSENT — a cell holds a value or does not exist at all, so "
                   "there is no deletion of one for apply to replay");
            JS_VarRefSetValue(ctx, e->vref, JS_DupValue(ctx, e->cur.value));
        } else if (e->cur_state == COW_CUR_PRESENT) {
            /* THE FLOW'S OWN STATE, REPLAYED — the same slot write cow_restore_base makes, and for the same
               reason, with one difference that made it worse here: it was a JS_SetProperty whose result nothing
               looked at at all, so a slot narrowed to non-writable (by this flow's own `Object.freeze` on
               shared state, or by a sibling's) refused the replay by THROWING a TypeError into a context switch
               that had no flow to own it, and the flow then resumed without the value it wrote. The descriptor
               carries the flow's own attributes with its value, so a freeze this flow made is re-applied as the
               freeze it was rather than lost or refused. */
            JSPropertyDescriptor d = cow_desc_dup(ctx, &e->cur);
            JS_SetOwnSlotDesc(ctx, e->obj, e->atom, &d);
        } else if (JS_IsArrayDenseSlot(e->obj, e->atom, &at)) {
            /* The flow's array is dense without this element, so its dense part ended before it. */
            JS_ArrayTruncateDense(ctx, e->obj, at);
        } else {
            /* THE FLOW'S OWN DELETE, REPLAYED AS A DELETE. The chain below has just put the slot back (it is
               baseline state, which is the only kind that gets captured), and writing `cur` over it would put
               back a PROPERTY holding undefined — the slot this flow removed, standing in the flow that
               removed it. A deletion is not a value, so it is replayed by the operation the flow performed.
               It cannot be refused, and that is now true by CONSTRUCTION rather than by an argument about
               what the chain below can hold: JS_DeleteOwnSlot removes the slot whatever its attributes, so
               there is no status left for an assert to read. The argument it replaced was also wrong — it
               reasoned that a non-configurable slot below could only come from a sibling, and the flow's own
               `Object.defineProperty` on shared state makes one every time. */
            JS_DeleteOwnSlot(ctx, e->obj, e->atom);
        }
    }
    for (int i = 0; i < n; i++) {   /* the key orders, over the keys the slots above put in place */
        CowEntry *e = CowEntries_at(ents, (size_t)i);
        if (!cow_entry_is_layout(e)) continue;
        DCHECKF(e->a_cur != NULL, "a COW apply met a key-order entry whose flow-side order was never saved — "
                "entry %d of %d, applied by %s", i, n, who);
        cow_state_restore(ctx, e, e->a_cur);
    }
}

/* APPLY (parked -> flow): move the installed chain to this flow's, then its head on top. */
void cow_apply(JSContext *ctx, CowDelta *d) {
    if (!d) return;
    /* APPLIED ONCE. A second apply with no unapply between them replays entries whose `cur` is the state of
       the LAST switch-out, over a heap the flow has written since — so every write since that switch-out is
       overwritten by the value it had before it, in the flow that made it, with the delta and the heap both
       self-consistent afterwards and nothing to say what happened. */
    DCHECK(!d->head_applied,
           "a COW delta was applied while its head was already on the heap — the replay puts back each entry's "
           "value as of the last switch-out, so everything this flow has written since is silently reverted "
           "inside the flow that wrote it");
    cow_swap_begin();
    cow_install_chain(ctx, d->base, false);
    cow_apply_entries(ctx, &d->e, d->n, "cow_apply: this flow's own head");
    d->head_applied = 1;
    g_heads_applied++;
    cow_swap_end();
}

/* FORK a delta at a branch: FREEZE the running flow's head into a shared immutable segment BOTH flows
   reference, exactly as the DOM half does — the sibling inherits the parent's whole history in O(1).
   It used to COPY: every entry duplicated, every async blob CLONED, and the sibling's restore point read back
   out of the live heap one slot at a time. So a delta was O(everything the flow had ever written) rather than
   O(what this arm has written since it branched), and N siblings each carried the same history and replayed all
   of it on every switch. Freezing gives the same semantics for nothing: the head is unapplied first, which is
   what stashes each entry's branch-point value into `cur`, and THAT is the sibling's restore point — the same
   state the copy went and fetched, already sitting in the entries being handed over. */
static void cow_entries_count_records(CowEntry *e, int n, void *arg);
CowDelta *cow_delta_fork(JSContext *ctx, CowDelta *src) {
    CowDelta *d = cow_delta_new();
    CowSeg *seg;

    /* IS `src` WHAT THE HEAP IS SHOWING? That one fact decides where the branch-point values are, and it is
       asked here rather than by the caller — see cow.h. IT IS ASKED OF THE DELTA AND NOT OF `g_current`, and
       that is a correction rather than a spelling: `g_current` answers "where are captures being routed", and
       the two windows named at the struct — a slice exit, and an engine-bookkeeping write — leave the route
       NULL while the running flow's head is still on the heap. Answered from the route, a fork in either of
       them takes the PARKED branch on an APPLIED delta: it freezes a segment without the unapply that is the
       only thing which puts each entry's branch-point value into `cur`, so the segment carries whatever the
       last switch-out left and every write since is lost to both arms, and it leaves `g_cow_installed` naming
       a chain the freeze has moved out from under it. The delta's own bit cannot be wrong about its head.
       A delta being captured into whose chain is NOT installed is incoherent whichever path runs: the writes
       being captured are landing on a heap showing somebody else's timeline. */
    const int applied = src->head_applied;
    /* THE ROUTE IMPLIES THE HEAP, IN THE ONE DIRECTION THAT IS SOUND. A delta being captured into is the
       running flow's, and the running flow's head is on the heap — so `g_current` answering YES and the bit
       answering NO is the pair that cannot happen. The converse is exactly the case above and is legitimate. */
    DCHECK(src != g_current || applied,
           "the delta captures are being routed into says its head is NOT on the heap — a write captured now "
           "would record a baseline read off a timeline this delta is not showing");
    DCHECK(!applied || g_cow_installed == src->base,
           "the delta being captured into is not the one the heap is showing — a write captured now records a "
           "baseline value that belongs to another flow's timeline, and the fork would freeze that");
    /* Both flows now SHARE every object that existed at THIS fork (the frame snapshot dup'd their heap refs), so
       both must capture writes to any object with flow_gen <= this generation. Record the CURRENT generation as
       both deltas' fork_gen, then BUMP it so objects created after the fork get a strictly-higher generation and
       are correctly treated as flow-private. Updating the parent's fork_gen (it may be > its previous value) is
       correct: the parent must isolate from its NEWEST sibling, which shares everything up to now. */
    src->fork_gen = d->fork_gen = JS_FlowGen();
    /* ONLY THE RUNNING DELTA PUBLISHES ITS THRESHOLD. JS_SetFlowForkGen sets what the capture hook compares
       against, which is a statement about the flow the heap is showing; a parked segment saying it would make
       the running flow capture by somebody else's fork point. */
    /* AND ONLY THE RUNNING DELTA MOVES THE STAMP, for the same reason and with a sharper consequence than the
       line above. The bump exists to make objects created AFTER A BRANCH strictly-higher than the branch's
       generation; a fork of a delta the heap is NOT showing is not a branch in anybody's instruction stream —
       it is the world registry materializing a foreign world's segment (solver/world.c), and the objects
       created after it belong to whichever flow is running, whose own threshold this fork did not touch. So
       the bump was inert there in the direction it was written for, and LOAD-BEARING in the other: it is the
       global stamp, so raising it in HOST TIME un-baselines everything the host creates next. That is exactly
       the defect main.c's `JS_FlowGen() == 0` assert describes at the qjs_step boundary — "with the stamp still
       up those objects carry the running flow's generation, so JS_ObjFlowGen(obj) > d->fork_gen skips them in
       every delta forked before" — reached from the one direction that assert cannot see, because it runs
       BEFORE the host entries and a routed delivery materializes its segment AFTER it.
       MEASURED, not argued: test_forced.c's world_registry_selftest materializes four peer segments before
       platform_agent_init, so the WHOLE platform declaration — every prototype, every interface object, every
       component's agent-lifetime JS state — was built at generation 2 with the boot delta's fork_gen at 0, and
       therefore capturable by nothing. It is invisible for a prototype (no flow writes one) and silent
       corruption for any component whose shared baseline state is a JS object; core/storage/storage_shed.c is
       the first such component and its own baseline assert is what fired. */
    if (applied) { JS_SetFlowForkGen(src->fork_gen); JS_FlowBumpGen(); }
    d->base = src->base;
    if (src->n == 0) {                  /* nothing to freeze: the sibling just takes a reference on the chain */
        if (d->base) d->base->refcount++;
        return d;
    }
    /* ALLOCATED WHILE THE WORLD IS CONSISTENT — before the unapply, not after it, which is the same rule as
       publishing a capacity late. This allocation can SELL A FLOW (solver/reclaim.h), and a sale releases a
       parked delta — which walks the shared chain, frees the segments that die with it, and asks whether the
       heap is showing one of them; asking for the memory here asks it while the running flow's head is still
       applied and the heap shows exactly the timeline the chain names. Between the unapply and the
       re-apply the head is half-taken-down, which is a state no other code in this file is written to meet.
       INSIDE THE SWAP SCOPE, because "this allocation can sell a flow" is the same sentence that opens the
       scope everywhere else in this file: a sale runs with whatever the hooks are set to, and a fork is not a
       moment at which the page may capture anything. */
    /* Allocated before the swap scope opens: the ask can sell a flow, and the round trip below must not have begun. */
    DCHECK(g_swapping == 0, "a fork segment was asked for inside a swap scope — a sale run by the ask would release "
                            "deltas while this file's own heap operation is half done");
    seg = reclaim_malloc(sizeof *seg);
    CHECK(seg, "cow: OOM fork segment — a shared delta would be corrupted");
    seg->n = src->n;
    cow_seg_keys_make(seg);
    cow_swap_begin();
    /* THE FETCH, for an applied delta only: unapply is what puts each entry's branch-point value into `cur`. A
       parked delta's entries hold it already, and running this on one would read the heap of whatever flow IS
       applied and record another timeline's values as this delta's. */
    if (applied) cow_unapply_entries(ctx, &src->e, src->n, false);
    cow_entries_each(&src->e, src->n, cow_entries_count_records, NULL);
    /* Sealed at its entry count, so a segment of fewer entries than a leaf is one block of exactly those. */
    paged_seal(&src->e.p, (size_t)src->n);
    seg->e = src->e; seg->n = src->n; seg->base = src->base; seg->refcount = 2;   /* running flow + sibling */
    seg->split = 0;
    seg->out = 0;
    seg->pin = 0;
    cow_seg_born(seg);
    src->e = COW_ENTRIES_INIT; src->n = 0;   /* fresh empty head for the running flow */
    CowSlots_free(&src->hash); src->hash_cap = 0;
    /* A pinned source's reach moves onto the new segment, which reaches everything its old base did. */
    if (src->pins > 0) {
        cow_seg_reach_add(seg);
        if (seg->base) cow_seg_reach_drop(seg->base);
    }
    src->base = d->base = seg;
    if (applied) {
        cow_installed_set(seg);                /* the frozen head is part of the applied chain now */
        cow_apply_entries(ctx, &seg->e, seg->n, /* re-apply -> the running flow continues byte-identically */
                          "cow_delta_fork: the head this fork has just frozen");
    }
    /* A PARKED FORK LEAVES g_cow_installed WHERE IT WAS, and that is coherent rather than a loose end: it names
       a chain below an unapplied head, exactly the state cow_unapply leaves, and cow_install_chain walks from
       it to whatever comes next. */
    cow_swap_end();
    return d;
}

/* EMPTY = nothing in the head and no frozen chain under it. A segment is only ever created from a non-empty
   head (both forks return early when there is nothing to freeze), so a chain that exists holds writes and the
   two tests together are the whole answer rather than an approximation of it. */
bool cow_delta_empty(const CowDelta *d) { return d == NULL || (d->n == 0 && d->base == NULL); }

static void cow_entries_free(JSContext *ctx, CowEntry *e, int n);
/* The references the first `n` entries of `e` own, then its leaves. */
static void cow_entries_release(JSContext *ctx, CowEntries *e, int n);

/* The census of the component record entries a freeze hands its segment, by owner class, with those whose flow side
   equals their baseline byte for byte (owned values compared by identity). Asked once every entry's flow side is
   read back. */
static CowChainBytes g_rec_frozen;   /* lifetime: `rec` and each class's counts */
static CowRecClass *cow_split_rec_class(CowChainBytes *acc, uint32_t cls);
static void cow_entries_count_records(CowEntry *e, int n, void *arg) {
    (void)arg;
    for (int i = 0; i < n; i++) {
        CowRecClass *c;
        long b;

        if (!e[i].is_state || e[i].state_kind != COW_STATE_HOST_REC) continue;
        DCHECKF(e[i].a_base != NULL && e[i].a_cur != NULL,
                "a component record's entry reached a freeze without both halves (base %p, flow side %p) — "
                "the flow side is read back by the unapply before the freeze",
                e[i].a_base, e[i].a_cur);
        c = cow_split_rec_class(&g_rec_frozen, JS_GetClassID(e[i].obj));
        b = (long)malloc_usable_size(e[i].a_base) + (long)malloc_usable_size(e[i].a_cur);
        c->n++;
        c->bytes += b;
        g_rec_frozen.rec += b;
        if (!memcmp(e[i].a_base, e[i].a_cur, e[i].rec->size)) {
            c->same_n++;
            c->same_bytes += b;
        }
    }
}
const CowChainBytes *cow_rec_frozen(void) { return &g_rec_frozen; }

/* Forgets every leaf a segment on the disk tier holds there. */
static void cow_seg_out_drop(CowSeg *s);
/* What a segment on the disk tier gives back at its last unref: its entries' references, read a chunk at a time. */
typedef struct { JSContext *ctx; } CowRelease;
static void cow_release_chunk(CowEntry *e, int n, void *arg) { cow_entries_free(((CowRelease *)arg)->ctx, e, n); }

/* Drop a chain reference: refcount--, free the segment's entries at zero, continue into its base. A loop, not
   recursion — the chain's depth is the fork depth and C stack cannot be parked. */
static void cow_seg_unref(JSContext *ctx, CowSeg *s) {
    while (s && --s->refcount <= 0) {
        CowSeg *base = s->base;
        /* THE HEAP MAY NOT BE SHOWING WHAT IS ABOUT TO BE FREED, asserted at the free rather than at each caller
           that could arrange it. `g_cow_installed` is a property of the HEAP and holds no reference, so nothing
           about a refcount reaching zero says the segment is unapplied — and an installed pointer into freed
           memory is what the very next context switch walks. cow_delta_release is what brings the chain down to
           the deepest SURVIVOR first; reaching here with the installed segment means a reference was dropped
           without going through it. */
        DCHECK(s != g_cow_installed,
               "a frozen heap segment was freed while the heap was still SHOWING it — the installed chain would "
               "point into freed memory and the next context switch walks it, and every write in the segment "
               "stays standing in the baseline with nothing left that can unapply it");
        DCHECK(s->pin == 0, "a frozen segment a pin reaches was freed — a pinned delta or a segment above it "
                            "still holds it");
        if (!s->out) g_seg_loose--;
        DCHECK(g_seg_loose >= 0, "a segment's free took the loose count below zero — a constructor did not count it");
        cold_heap_seg_freed(s);
        DCHECK(s->kid == NULL && s->waiters == NULL && s->wsub == 0,
               "a segment was freed that a segment is based on or a waiter is filed above — each holds a reference");
        if (s->sib_prev) s->sib_prev->sib_next = s->sib_next; else if (base) base->kid = s->sib_next;
        if (s->sib_next) s->sib_next->sib_prev = s->sib_prev;
        if (s->out) {
            CowRelease r = { ctx };

            cow_seg_each(s, cow_release_chunk, &r);
            cow_seg_out_drop(s);
            g_seg_out--; g_seg_out_entries -= s->n;
        } else {
            cow_entries_release(ctx, &s->e, s->n);
        }
        g_seg_live--; g_seg_entries_live -= s->n;
        CowKeys_free(&s->keys);
        if (s->kinds.recs_own) free(s->kinds.recs);
        free(s);
        s = base;
    }
}

static int cow_seg_depth(const CowSeg *s) { return s ? s->depth : 0; }

/* The deepest segment BOTH chains hold — pointer identity, since a segment is frozen once and never rewritten. */
static CowSeg *cow_seg_common(CowSeg *a, CowSeg *b, BookSpan *span) {
    int da = cow_seg_depth(a), db = cow_seg_depth(b);
    while (da > db) { a = a->base; da--; BOOK_UNITS(span, 1); }
    while (db > da) { b = b->base; db--; BOOK_UNITS(span, 1); }
    while (a != b) { a = a->base; b = b->base; BOOK_UNITS(span, 2); }
    return a;
}

/* Apply `s` down to (not including) `stop`, deepest-first, by reversing the base pointers in place and putting
   them back — O(depth), no allocation, and no recursion on the hottest path the scheduler has. */
static void cow_apply_seg_until(JSContext *ctx, CowSeg *s, CowSeg *stop) {
    CowSeg *prev = stop, *cur = s, *next;
    while (cur != stop) { next = cur->base; cur->base = prev; prev = cur; cur = next; }
    cur = prev; prev = stop;
    while (cur != stop) {
        DCHECK(!cur->out, "a frozen segment on the disk tier was applied — only written stubs stand on one, and a "
                          "stub's restore reads its chain back (cow_chain_fill) before its switch-in");
        cow_apply_entries(ctx, &cur->e, cur->n, "cow_install_chain: a frozen segment of the incoming chain");
        next = cur->base; cur->base = prev; prev = cur; cur = next;
    }
}

/* Make `want` the installed chain: the ONE place the heap's applied state changes, and the reason a switch
   between two related flows costs what they DIVERGED by rather than everything either of them has done. */
/* WHAT A CONTEXT SWITCH COSTS, counted where it is paid. The design says a switch "touches only what lies
   above the common segment", which is O(divergence) and cheap between siblings — but a breadth-first rotation
   picks the next flow from anywhere in the fork TREE, and two distant cousins diverge near the root, so the
   walk covers most of both histories. Whether that is tens of entries or hundreds of thousands decides whether
   the scheduler's ordering policy needs to change or the swap does, and it was being argued about rather than
   measured. Counted, not sampled: every entry this walk touches is one slot restored in the live heap. */
static long g_swap_entries, g_swap_max;
static long g_swap_count;
void cow_swap_stats(long *count, long *total, long *max) {
    if (count) *count = g_swap_count;
    if (total) *total = g_swap_entries;
    if (max)   *max   = g_swap_max;
}

/* One install in 64 read for how many distinct slots its entries name (cow.h's CowSwapSample). */
#define COW_SWAP_SAMPLE 64
static CowSwapSample g_swap_sample;
CowSwapSample cow_swap_sample(void) { return g_swap_sample; }

typedef struct { CowKey *slots; size_t cap; long distinct; } CowKeySet;
static void cow_key_set_add(CowKeySet *t, const CowSeg *s) {
    for (int i = 0; i < s->n; i++) {
        const CowEntry *e = CowEntries_at(&s->e, (size_t)i);
        CowKey k;
        size_t h;

        if (!cow_entry_keyed(e)) { t->distinct++; continue; }
        k = cow_key(e);
        h = (size_t)(((uint64_t)(uintptr_t)k.ptr >> 4 ^ (uint64_t)k.tag << 3 ^ (uint64_t)k.space) *
                     0x9e3779b97f4a7c15ull >> 32) & (t->cap - 1);
        while (t->slots[h].ptr != NULL &&
               (t->slots[h].ptr != k.ptr || t->slots[h].tag != k.tag || t->slots[h].space != k.space))
            h = (h + 1) & (t->cap - 1);
        if (t->slots[h].ptr == NULL) { t->slots[h] = k; t->distinct++; }
    }
}

/* The slots the chains between `from` and `want` name, `touched` entries in all. A table refused leaves the install
   unread. */
static void cow_swap_sample_take(const CowSeg *from, const CowSeg *want, const CowSeg *common, long touched) {
    CowKeySet t = { NULL, 64, 0 };

    while (t.cap < 2 * (size_t)touched) t.cap *= 2;
    t.slots = calloc(t.cap, sizeof *t.slots);
    if (t.slots == NULL) return;
    for (const CowSeg *s = from; s != common; s = s->base) cow_key_set_add(&t, s);
    for (const CowSeg *s = want; s != common; s = s->base) cow_key_set_add(&t, s);
    free(t.slots);
    g_swap_sample.installs++;
    g_swap_sample.entries += touched;
    g_swap_sample.slots += t.distinct;
}

long cow_install_cost(const CowDelta *d) {
    const CowSeg *a = g_cow_installed, *b = d->base;
    int da = cow_seg_depth(a), db = cow_seg_depth(b);
    long n = d->n;

    for (; da > db; da--) { n += a->n; a = a->base; }
    for (; db > da; db--) { n += b->n; b = b->base; }
    for (; a != b; a = a->base, b = b->base) n += a->n + b->n;
    return n;
}

/* `dying` is whether every segment above `want` on the installed chain is being freed (cow_unapply_entries). */
static void cow_install_chain(JSContext *ctx, CowSeg *want, bool dying) {
    BookSpan span;
    CowSeg *common, *s;
    long touched = 0;

    BOOK_BEGIN(&span, BOOK_COW_INSTALL);
    common = cow_seg_common(g_cow_installed, want, &span);
    DCHECK(!dying || common == want, "a chain being freed was installed over a segment it does not stand on");

    /* THE HEAP MAY NOT MOVE UNDER A CAPTURE'S READ, AND THIS IS THE ONE PLACE IT COULD.
       A capture reads a state off the live heap and writes it into an entry, and the ONE thing that can run
       between those two is a SALE: cow_delta_calloc asks reclaim_calloc, which pages the frontier's tail out,
       and a release walks the chain down to the deepest segment that survives it. Reaching here from inside
       one is impossible — the segment the heap is SHOWING is the running flow's own base, every delta holds a
       counted reference on its base, and a release's dying prefix stops at the first segment whose refcount is
       not 1 — and that is a proof about refcounts, which is exactly the kind of statement that stops being
       true without anyone noticing. It is the whole reason the captures may read before their allocation or
       after it, so it is held here rather than restated at each of them: if this fires, the entry that capture
       is about to write records a state belonging to a timeline the heap no longer shows, and every later
       swap replays it. */
    DCHECK(g_capturing == 0,
           "the applied COW chain moved while a capture was standing on the heap it had just read — the entry "
           "that capture is about to write would record a state from another flow's timeline, and every "
           "context switch from then on replays it");
    for (s = g_cow_installed; s != common; s = s->base) {
        DCHECK(!s->out, "the installed chain holds a frozen segment on the disk tier — the segment a resident "
                        "chain reaches is never moved");
        touched += s->n;
        cow_unapply_entries(ctx, &s->e, s->n, dying);
    }
    for (s = want; s != common; s = s->base)
        touched += s->n;
    if (g_swap_count % COW_SWAP_SAMPLE == 0 && touched > 0)
        cow_swap_sample_take(g_cow_installed, want, common, touched);
    cow_apply_seg_until(ctx, want, common);
    cow_installed_set(want);
    g_swap_count++;
    g_swap_entries += touched;
    if (touched > g_swap_max) g_swap_max = touched;
    BOOK_END(&span);
}

void cow_install_baseline(JSContext *ctx) {
    DCHECK(g_current == NULL,
           "the baseline was installed while captures are routed to a delta — a head standing on the heap "
           "would be left over a chain it was not written against");
    cow_swap_begin();
    cow_install_chain(ctx, NULL, false);
    cow_swap_end();
}

void cow_delta_release(JSContext *ctx, CowDelta *d) {
    CowSeg *surv, *s;

    if (!d) return;
    /* THIS DELTA'S HEAD IS NOT ON THE HEAP, which is the release's whole contract — see cow.h. The head is
       FREED below and never unapplied, so an applied one leaves this flow's writes standing in the shared
       baseline with nothing left that could take them back out, and every other flow reads them as baseline
       from then on.
       IT USED TO ASK `d != g_current`, ON THE ARGUMENT THAT "the two facts are one fact". They are not, and
       the argument is rewritten rather than deleted because a reader who re-derives it will re-introduce it:
       cow_set_current(NULL) is indeed what a switch-out does after cow_unapply, and it is ALSO what a slice
       exit and an engine-bookkeeping write do while the head stays on the heap. In those windows the proxy is
       VACUOUS — it passes for exactly the state it exists to forbid — and the direction it fails in is the
       one this comment calls catastrophic. The bit is the fact itself and strictly implies the proxy (a
       current delta is an applied one, asserted at the fork), so the proxy is gone rather than kept beside
       it. */
    DCHECK(!d->head_applied,
           "a COW delta was released with its head still on the heap — freeing the entries leaves this flow's "
           "writes standing in the shared baseline with nothing that can unapply them, and every other flow "
           "reads them as baseline from then on; switch the flow out first");
    DCHECK(d->pins == 0, "a pinned delta was released — its owner unpins it when it stops being a chain a "
                         "switch-in may apply");
    /* THE DEEPEST SEGMENT THAT SURVIVES. A segment dies exactly when this delta held its last reference, and the
       dying set is a contiguous prefix from `d->base` down — freeing one drops its own reference on the one
       below it. Everything from `surv` down has another holder and must not be touched at all. */
    for (surv = d->base; surv && surv->refcount == 1; surv = surv->base) ;
    /* IS THE HEAP SHOWING SOMETHING THAT IS ABOUT TO BE FREED? Only then does anything move, and then it moves
       exactly as far as the free reaches. One walk for the two cases this used to answer with a blanket revert
       to the baseline: a FINISHING flow, whose own chain is installed and held by nobody else (the heap now
       comes down to the deepest sibling-held segment rather than all the way to the baseline, which the next
       switch-in then had to replay in full), and a PARKED one — an evicted tail, a foreign world's segment —
       where the installed chain belongs to whichever flow is RUNNING and a blanket revert silently rewound that
       flow's heap and left `g_cow_installed` NULL under it. */
    cow_swap_begin();   /* the scheduler's own unapply is not a flow's write */
    for (s = d->base; s != surv; s = s->base)
        if (s == g_cow_installed) { cow_install_chain(ctx, surv, true); break; }
    cow_swap_end();
    cow_seg_unref(ctx, d->base); d->base = NULL;
    cow_entries_release(ctx, &d->e, d->n);
    /* AND THE DELTA'S OWN ALLOCATIONS, which this function did not free — it released what the entries POINTED
       AT and left the entry array, the hash index and the struct itself behind, on every flow that ever
       finished. Nothing else frees them: `cow_delta_new` is the only allocator and this is its only pair, so a
       delta outlived its flow as pure garbage no GC walk could see (it holds no live JSValue by then) and no
       counter named (the frontier stayed at ~30 live flows while the process grew by a delta per flow). At the
       fixture's ~14000 flows that is hundreds of megabytes, which is the difference between a run that fits in
       the address space and one that does not.
       AFTER the two calls above and not before: the segment unref may walk the chain this delta's head sits over. */
    CowSlots_free(&d->hash);
    free(d);
}

static void cow_entries_free(JSContext *ctx, CowEntry *e, int n) {
    for (int i = 0; i < n; i++) {
        if (e[i].is_gendata) {
            JS_FreeValue(ctx, e[i].obj);
            /* THE EDGE-BACKING REFERENCE FIRST, async only — the generator kind never took one because nothing
               marks a JSGeneratorData. See cow_capture_async_fork for why the async kind needs two. */
            if (e[i].is_gendata == 2) cow_gd_unref(ctx, &e[i], e[i].g1);
            cow_gd_unref(ctx, &e[i], e[i].g1);
            continue;
        }
        if (e[i].is_state) {
            JS_FreeValue(ctx, e[i].obj);
            cow_state_free(JS_GetRuntime(ctx), &e[i], e[i].a_base);
            cow_state_free(JS_GetRuntime(ctx), &e[i], e[i].a_cur);
            continue;
        }
        if (e[i].is_map) {   /* obj + key(base.value) + new(cur.value) + old(map_old); atom is NULL */
            JS_FreeValue(ctx, e[i].obj);
            /* A WEAK entry owns a CELL and none of the three descriptors — it never dup'd them, so freeing
               them would release values it does not hold. The cell's own free unlinks the key's weak-ref
               record where the key is still alive and finds nothing to unlink where the sweep has taken it. */
            if (e[i].map_weak) {
                JS_FreeCowWeakRef(JS_GetRuntime(ctx), e[i].map_weak);
                continue;
            }
            cow_desc_free(ctx, &e[i].base);
            cow_desc_free(ctx, &e[i].cur);
            JS_FreeValue(ctx, e[i].map_old);
            continue;
        }
        JS_FreeValue(ctx, e[i].obj);
        JS_FreeAtom(ctx, e[i].atom);
        /* THE WHOLE DESCRIPTOR, BOTH SIDES — an accessor entry owns two function objects where a data entry
           owns one value, and a free that knew only about the value would have leaked the pair. That is the
           obligation §Architecture names: a field added to the record is an obligation at every clone and every
           free, which is why the dup and this free are one pair (cow_desc_dup / cow_desc_free). */
        cow_desc_free(ctx, &e[i].base);
        if (e[i].vref) JS_VarRefUnref(ctx, e[i].vref);   /* the delta's own reference on the cell */
        if (e[i].cur_state != COW_CUR_UNRECORDED) cow_desc_free(ctx, &e[i].cur);   /* ABSENT holds nothing */
    }
}

typedef struct { JSContext *ctx; } CowFreeWalk;
static void cow_free_chunk(CowEntry *e, int n, void *arg) { cow_entries_free(((CowFreeWalk *)arg)->ctx, e, n); }
static void cow_entries_release(JSContext *ctx, CowEntries *e, int n) {
    CowFreeWalk w = { ctx };

    cow_entries_each(e, n, cow_free_chunk, &w);
    CowEntries_free(e);
}

/* One entry's owned object values, as cow_entries_free above releases them: the two must name the same
   fields. An entry of a head that is APPLIED holds its flow's state on the live heap rather than in `cur` (unset
   until the next unapply, stale after an earlier one), so its current half is read off the heap the way
   cow_save_cur reads it, and released again here. */
static void cow_entry_objects(const void *seg, const CowEntry *e, bool applied, CowObjectVisit visit, void *arg) {
    const JSValue *vals[8];
    int n = 0;

    if (e->is_gendata) return;
    vals[n++] = &e->obj;
    if (e->is_state) {
        if (e->state_kind == COW_STATE_HOST_REC) {
            for (int h = 0; h < 2; h++) {
                const char *blob = h == 0 ? e->a_base : applied ? e->target : e->a_cur;
                if (blob == NULL) continue;
                for (int i = 0; i < e->rec->n_val; i++) {
                    JSValueConst v = *(const JSValue *)(blob + e->rec->val_off[i]);
                    if (JS_IsObject(v)) visit(seg, v, arg);
                }
            }
        }
    } else if (e->is_map) {
        if (e->map_weak == NULL) {
            vals[n++] = &e->base.value; vals[n++] = &e->base.getter; vals[n++] = &e->base.setter;
            vals[n++] = &e->cur.value; vals[n++] = &e->cur.getter; vals[n++] = &e->cur.setter;
            vals[n++] = &e->map_old;
        }
    } else {
        vals[n++] = &e->base.value; vals[n++] = &e->base.getter; vals[n++] = &e->base.setter;
        if (applied) {
            JSContext *ctx = g_cow_ctx;
            DCHECK(ctx != NULL, "an applied head's entries were walked with no session context to read the heap");
            if (e->vref) {
                JSValue v = JS_VarRefGetValue(e->vref);
                if (JS_IsObject(v)) visit(seg, v, arg);
                JS_FreeValue(ctx, v);
            } else {
                JSPropertyDescriptor cur;
                int has;
                has = JS_GetOwnSlotDesc(ctx, &cur, e->obj, e->atom);
                DCHECK(has >= 0, "reading an applied head's captured slot threw — a delta holds something that is "
                                 "not an object");
                if (has > 0) {
                    if (JS_IsObject(cur.value)) visit(seg, cur.value, arg);
                    if (JS_IsObject(cur.getter)) visit(seg, cur.getter, arg);
                    if (JS_IsObject(cur.setter)) visit(seg, cur.setter, arg);
                    cow_desc_free(ctx, &cur);
                }
            }
        } else if (e->cur_state != COW_CUR_UNRECORDED) {
            vals[n++] = &e->cur.value; vals[n++] = &e->cur.getter; vals[n++] = &e->cur.setter;
        }
    }
    for (int i = 0; i < n; i++)
        if (JS_IsObject(*vals[i])) visit(seg, *vals[i], arg);
}

static bool cow_entry_crosses(const CowEntry *e);
static void cow_entry_serial(const CowEntry *e, void (*val)(JSValueConst v, void *arg), void *arg,
                             CowSerialCensus *out) {
    if (e->is_gendata) { out->coro++; return; }
    if (e->is_map) {
        out->maps++;
        if (cow_map_live(e)) { val(cow_map_key(e), arg); val(cow_map_cur(e), arg); }
        return;
    }
    _Static_assert(COW_STATE_KIND_N <= 16, "CowSerialCensus.states has a row per state kind");
    if (e->is_state) {
        out->states[e->state_kind]++;
        if (e->state_kind == COW_STATE_HOST) out->host_bytes += (long)e->a_len;
        if (e->state_kind == COW_STATE_HOST_REC) {
            int r = 0;

            while (r < out->host_rec_n && out->host_recs[r] != e->rec) r++;
            if (r == out->host_rec_n && !cow_entry_crosses(e)) {
                if (r < (int)(sizeof out->host_recs / sizeof out->host_recs[0])) out->host_recs[out->host_rec_n++] = e->rec;
                else out->host_recs_more = 1;
            }
            out->host_bytes += (long)e->rec->size;
            if (e->a_cur)
                for (int i = 0; i < e->rec->n_val; i++)
                    val(*(const JSValue *)((const char *)e->a_cur + e->rec->val_off[i]), arg);
        }
        return;
    }
    if (e->vref) out->cells++; else out->slots++;
    if (e->cur_state == COW_CUR_PRESENT) { val(e->cur.value, arg); val(e->cur.getter, arg); val(e->cur.setter, arg); }
}

uint32_t cow_delta_fork_gen(const CowDelta *d) { return d->fork_gen; }

/* One entry into a kinds answer: a non-crossing component layout is listed once, in the order met, up to the
   list's width. */
static void cow_kinds_add_rec(CowDeltaKinds *out, const CowRecord *rec) {
    int r = 0;

    while (r < out->host_rec_n && out->host_recs[r] != rec) r++;
    if (r < out->host_rec_n) return;
    if (r < (int)(sizeof out->host_recs / sizeof out->host_recs[0])) out->host_recs[out->host_rec_n++] = rec;
    else out->host_recs_more = true;
}
static void cow_kinds_entry(const CowEntry *e, CowDeltaKinds *out) {
    if (e->is_gendata) { out->coro = true; return; }
    if (e->is_map) return;
    _Static_assert(COW_STATE_KIND_N <= 32, "CowDeltaKinds.states has a bit per state kind");
    if (e->is_state) {
        out->states |= 1u << e->state_kind;
        if (e->state_kind == COW_STATE_HOST_REC && !cow_entry_crosses(e)) cow_kinds_add_rec(out, e->rec);
        return;
    }
    if (e->vref) out->cells = true; else out->slots = true;
}
static void cow_kinds_chunk(CowEntry *e, int n, void *arg) {
    for (int i = 0; i < n; i++) cow_kinds_entry(&e[i], arg);
}
/* The open kinds walk's generation, and how deep walks are nested in it: an inner walk shares the outer's. */
static uint64_t g_kinds_gen;
static int g_kinds_depth;
void cow_kinds_walk_begin(void) {
    if (g_kinds_depth++ == 0) g_kinds_gen++;
}
void cow_kinds_walk_end(void) {
    DCHECK(g_kinds_depth > 0, "a kinds walk was ended that was never begun");
    g_kinds_depth--;
}
/* `k`'s answer added to `out`, after what `out` already lists. */
static void cow_kinds_merge(CowDeltaKinds *out, const CowSegKinds *k) {
    DCHECK(k->gen == g_kinds_gen, "a segment's kinds were merged before this walk worked them out");
    out->slots |= k->slots; out->cells |= k->cells; out->coro |= k->coro;
    out->states |= k->states;
    for (int r = 0; r < k->rec_n; r++) cow_kinds_add_rec(out, k->recs[r]);
    if (k->recs_more) out->host_recs_more = true;
}
/* Works out the kinds of every segment from `s` down to the first one this walk knows, bottom first, reversing the
   base pointers on the way down and putting them back on the way up as cow_apply_seg_until does: each segment's
   own entries, then its base's answer. A list is the first distinct layouts of a segment's own entries and then
   its base's, so a merge of two first-width lists is the first width of the walk over both. */
static void cow_seg_kinds_know(CowSeg *s) {
    CowSeg *stop = s, *prev, *cur, *next;

    while (stop && stop->kinds.gen != g_kinds_gen) stop = stop->base;
    prev = stop; cur = s;
    while (cur != stop) { next = cur->base; cur->base = prev; prev = cur; cur = next; }
    cur = prev; prev = stop;
    while (cur != stop) {
        CowDeltaKinds w = { 0 };
        CowSegKinds *k = &cur->kinds;
        bool own_recs;

        next = cur->base; cur->base = prev;
        cow_seg_each(cur, cow_kinds_chunk, &w);
        own_recs = w.host_rec_n > 0;
        if (prev) cow_kinds_merge(&w, &prev->kinds);
        if (k->recs_own) free(k->recs);
        *k = (CowSegKinds){ .states = w.states, .gen = g_kinds_gen, .slots = w.slots, .cells = w.cells,
                            .coro = w.coro, .rec_n = (uint8_t)w.host_rec_n, .recs_more = w.host_recs_more };
        if (!own_recs && prev) {
            k->recs = prev->kinds.recs;   /* its own entries list none, so its list is its base's */
        } else if (own_recs) {
            k->recs = malloc(sizeof *k->recs * (size_t)w.host_rec_n);
            CHECK(k->recs != NULL, "cow: OOM listing a frozen segment's component layouts");
            memcpy(k->recs, w.host_recs, sizeof *k->recs * (size_t)w.host_rec_n);
            k->recs_own = 1;
        }
        prev = cur; cur = next;
    }
}

void cow_delta_kinds(const CowDelta *d, CowDeltaKinds *out) {
#if APICLIENT_DEV
    static unsigned long asks;
#endif
    DCHECK(d != NULL && !d->head_applied, "a delta's kinds were asked while its head is on the heap");
    DCHECK(g_kinds_depth > 0, "a delta's kinds were asked outside a kinds walk, whose generation its answers keep");
    memset(out, 0, sizeof *out);
    for (int i = 0; i < d->n; i++) cow_kinds_entry(COW_E(d, i), out);
    if (d->base) {
        cow_seg_kinds_know(d->base);
        cow_kinds_merge(out, &d->base->kinds);
    }
#if APICLIENT_DEV
    /* At each power of two of the asks, the kept answers against a walk of every entry, so the check costs a
       logarithm of the walks it saves. */
    asks++;
    if ((asks & (asks - 1)) == 0) {
        CowDeltaKinds w = { 0 };

        for (int i = 0; i < d->n; i++) cow_kinds_entry(COW_E(d, i), &w);
        for (const CowSeg *x = d->base; x != NULL; x = x->base) cow_seg_each(x, cow_kinds_chunk, &w);
        DCHECKF(w.slots == out->slots && w.cells == out->cells && w.coro == out->coro && w.states == out->states &&
                w.host_rec_n == out->host_rec_n && w.host_recs_more == out->host_recs_more &&
                !memcmp(w.host_recs, out->host_recs, sizeof *w.host_recs * (size_t)w.host_rec_n),
                "a delta's kinds from its segments' kept answers (states %#x, %d layouts) differ from a walk of its "
                "entries (states %#x, %d layouts): a segment's entries or its base changed after its answer was kept",
                out->states, out->host_rec_n, w.states, w.host_rec_n);
    }
#endif
}

void cow_delta_head_census(const CowDelta *d, void (*val)(JSValueConst v, void *arg), void *arg,
                           CowSerialCensus *out) {
    DCHECK(d != NULL && !d->head_applied, "a head census was asked of a delta whose head is on the heap — its "
                                          "flow-side values are the live heap's, not the entries'");
    memset(out, 0, sizeof *out);
    out->head = d->n;
    for (int i = 0; i < d->n; i++) cow_entry_serial(COW_E(d, i), val, arg, out);
    out->host_bytes_head = out->host_bytes;
    for (const CowSeg *s = d->base; s != NULL; s = s->base) {
        out->segs++;
        out->chain += s->n;
    }
}

/* The written head (cow.h). An entry's bytes: its kind ('P' slot, 'C' closure cell, 'H' component bytes, a body
   mark or a closure mark, 'R' component record, 'A' a shared async object's settlement, 'G' an await continuation's activation
   swap), then its kind's fields; its values go to `take` in the order the reader takes them. */
/* Whether a state kind's entry is `a_len` plain bytes at `target`. */
static bool cow_state_is_bytes(int kind) {
    return kind == COW_STATE_HOST || kind == COW_STATE_BODY || kind == COW_STATE_CLOSURE;
}
#define COW_GAP_NAME(id, name) "delta " name,
static const char *const g_cow_state_gap[] = { COW_STATE_KINDS(COW_GAP_NAME) };
#undef COW_GAP_NAME
static const char *cow_entry_unwritten(const CowEntry *e) {
    if (e->is_gendata) return e->is_gendata == 2 ? NULL : "delta coroutine";
    if (e->is_map) return "delta map";
    if (e->is_state)
        return cow_state_is_bytes(e->state_kind) || e->state_kind == COW_STATE_HOST_REC || e->state_kind == COW_STATE_ASYNC ||
               e->state_kind == COW_STATE_LAYOUT
                   ? NULL : g_cow_state_gap[e->state_kind];
    return NULL;
}

void cow_delta_head_gaps(const CowDelta *d, void (*gap)(const char *kind, void *arg), void *arg) {
    DCHECK(d != NULL && !d->head_applied, "a head's gaps were asked of a delta whose head is on the heap");
    for (int i = 0; i < d->n; i++) {
        const char *k = cow_entry_unwritten(COW_E(d, i));
        if (k) gap(k, arg);
    }
}

/* The split census (cow.h). A walk stamps each segment with this census's generation, resident walks with the
   even one and stub walks with the odd one, and stops at a stamped segment, since every segment below one was
   walked with it. */
static uint32_t g_split_gen;

void cow_chain_split_begin(void) { g_split_gen += 2; }

/* A segment's bytes into `acc`: its entries while they are here, and the component bytes and records they own,
   which stay here when the entries move (read back a chunk at a time for a segment on the disk tier). The blocks
   are the C library's (cow_state_free frees them with free), so their size is the allocator's. */
static CowRecClass *cow_split_rec_class(CowChainBytes *acc, uint32_t cls) {
    for (int k = 0; k < acc->n_cls; k++)
        if (acc->cls[k].cls == cls) return &acc->cls[k];
    if (acc->n_cls == COW_SPLIT_REC_CLASSES) return &acc->rec_other;
    acc->cls[acc->n_cls].cls = cls;
    return &acc->cls[acc->n_cls++];
}
static void cow_split_chunk(CowEntry *e, int n, void *arg) {
    CowChainBytes *acc = arg;

    for (int i = 0; i < n; i++) {
        long b = 0;
        CowRecClass *k;

        if (!e[i].is_state || (!cow_state_is_bytes(e[i].state_kind) && e[i].state_kind != COW_STATE_HOST_REC))
            continue;
        if (e[i].a_base) b += (long)malloc_usable_size(e[i].a_base);
        if (e[i].a_cur) b += (long)malloc_usable_size(e[i].a_cur);
        if (e[i].state_kind != COW_STATE_HOST_REC) { acc->pod += b; continue; }
        acc->rec += b;
        k = cow_split_rec_class(acc, JS_GetClassID(e[i].obj));
        k->n++;
        k->bytes += b;
        if (e[i].a_base && e[i].a_cur && !memcmp(e[i].a_base, e[i].a_cur, e[i].rec->size)) {
            k->same_n++;
            k->same_bytes += b;
        }
    }
}
/* A moved segment's records count under `rec_other`: their owners' classes were read off entries now on the tier. */
static void cow_seg_split_bytes(const CowSeg *s, CowChainBytes *acc) {
    acc->entries += (long)sizeof *s + (s->out ? 0 : (long)s->n * (long)sizeof(CowEntry));
    if (!s->out) { cow_entries_each(&s->e, s->n, cow_split_chunk, acc); return; }
    acc->pod += s->out_split.pod;
    acc->rec += s->out_split.rec;
    acc->rec_other.n += s->out_split.rec_n;
    acc->rec_other.bytes += s->out_split.rec;
}

void cow_delta_head_split(const CowDelta *d, CowChainBytes *acc) {
    acc->entries += (long)(c_alloc_block(d) + paged_blocks(&d->e.p) + paged_blocks(&d->hash.p));
    cow_entries_each(&d->e, d->n, cow_split_chunk, acc);
}

void cow_chain_split_resident(const CowDelta *d, CowChainBytes *acc) {
    DCHECK(g_split_gen != 0, "a chain split was walked before its census began");
    for (CowSeg *s = d->base; s != NULL && s->split != g_split_gen; s = s->base) {
        s->split = g_split_gen;
        cow_seg_split_bytes(s, acc);
    }
}

void cow_chain_split_stub(const CowDelta *d, CowChainBytes *acc) {
    DCHECK(g_split_gen != 0, "a chain split was walked before its census began");
    for (CowSeg *s = d->base; s != NULL && s->split != g_split_gen && s->split != g_split_gen + 1; s = s->base) {
        s->split = g_split_gen + 1;
        cow_seg_split_bytes(s, acc);
    }
}

#if APICLIENT_DEV
void cow_chain_mark_resident(const CowDelta *d) {
    DCHECK(g_split_gen != 0, "a chain was marked resident before its census began");
    for (CowSeg *s = d->base; s != NULL && s->split != g_split_gen; s = s->base) s->split = g_split_gen;
}

void cow_chain_mark_installed(void) {
    DCHECK(g_split_gen != 0, "the installed chain was marked before its census began");
    for (CowSeg *s = g_cow_installed; s != NULL && s->split != g_split_gen; s = s->base) s->split = g_split_gen;
}

bool cow_chain_spillable_marked(const CowDelta *d) {
    for (const CowSeg *s = d->base; s != NULL && s->split != g_split_gen; s = s->base)
        if (!s->out) return true;
    return false;
}
#endif

bool cow_chain_spillable(const CowDelta *d) {
    for (const CowSeg *s = d->base; s != NULL && s->pin == 0; s = s->base)
        if (!s->out) return true;
    return false;
}

/* The entries are written as the bytes they are, one store entry per leaf: each keeps the references it owns,
   counted, and what they point at stays resident, so the move frees the leaves and changes no object's life. */
static void cow_seg_out_drop(CowSeg *s) {
    const int leaf = (int)paged_leaf_slots(sizeof(CowEntry));

    for (int i = 0; i < s->n; i += leaf) {
        engine_spill_drop(*cow_seg_key(s, i / leaf), (size_t)(s->n - i < leaf ? s->n - i : leaf) * sizeof(CowEntry));
        *cow_seg_key(s, i / leaf) = 0;
    }
}

bool cow_chain_spill(const CowDelta *d) {
    const int leaf = (int)paged_leaf_slots(sizeof(CowEntry));

    for (CowSeg *s = d->base; s != NULL && s->pin == 0; s = s->base) {
        CowChainBytes sum;
        int i;

        if (s->out) continue;
#if APICLIENT_DEV
        for (const CowSeg *h = g_cow_installed; h; h = h->base)
            DCHECK(h != s, "a segment of the chain the heap shows is reached by no pin — cow_installed_set pins it "
                           "while it is installed, and an unapply reads its entries");
#endif
        for (i = 0; i < s->n; i += leaf) {
            EngineSpillPart part = { (const uint8_t *)CowEntries_at(&s->e, (size_t)i),
                                     (size_t)(s->n - i < leaf ? s->n - i : leaf) * sizeof(CowEntry) };

            if (engine_spill_write(&part, 1, cow_seg_key(s, i / leaf)) != 0) break;
            DCHECK(*cow_seg_key(s, i / leaf) != 0, "the disk tier stored a leaf and named it 0");
        }
        if (i < s->n) {
            /* A refusal part way: the leaves already written, each a full one, are forgotten and the segment stays
               here. */
            for (int j = 0; j < i; j += leaf) {
                engine_spill_drop(*cow_seg_key(s, j / leaf), (size_t)leaf * sizeof(CowEntry));
                *cow_seg_key(s, j / leaf) = 0;
            }
            return false;
        }
        memset(&sum, 0, sizeof sum);
        cow_entries_each(&s->e, s->n, cow_split_chunk, &sum);
        g_seg_loose--;
        s->out = 1;
        s->out_split.pod = sum.pod;
        s->out_split.rec = sum.rec;
        s->out_split.rec_n = sum.rec_other.n;
        for (int k = 0; k < sum.n_cls; k++) s->out_split.rec_n += sum.cls[k].n;
        CowEntries_free(&s->e);
        g_seg_out++; g_seg_out_entries += s->n; g_seg_spills++;
        return true;
    }
    return false;
}

void cow_chain_fill(CowDelta *d) {
    const int leaf = (int)paged_leaf_slots(sizeof(CowEntry));

    for (CowSeg *s = d->base; s != NULL; s = s->base) {
        if (!s->out) continue;
        s->e = (CowEntries){ PAGED_INIT(CowEntry, reclaim_calloc) };
        CHECK(CowEntries_grow(&s->e, (size_t)s->n), "cow: OOM reading a frozen segment back from the disk tier");
        for (int i = 0; i < s->n; i += leaf)
            engine_spill_read(*cow_seg_key(s, i / leaf), 0, (uint8_t *)CowEntries_at(&s->e, (size_t)i),
                              (size_t)(s->n - i < leaf ? s->n - i : leaf) * sizeof(CowEntry));
        paged_seal(&s->e.p, (size_t)s->n);
        cow_seg_out_drop(s);
        s->out = 0;
        if (s->pin == 0) cow_seg_loosed(s);
        g_seg_out--; g_seg_out_entries -= s->n; g_seg_fills++;
    }
}

/* A written head's bytes, grown by doubling; a refused growth marks the write refused and puts nothing more.
   Named residual. Not covered: a head past a page is written into one block its size, which the stub keeps as one
   (flow.h's FlowSold `head`) and the disk tier takes as one part. Next diff builds: the written head in pages,
   taken by the stub's record and its disk-tier write as parts. Absence shows as: `saleRefused` above zero while a
   sold member's head (`memberSnapBits`) spans more bytes than a page. */
typedef struct { uint8_t *b; size_t n, cap; int refused; } CowBytes;
static void cow_bytes_put(CowBytes *o, const void *p, size_t n) {
    if (o->refused) return;
    if (o->n + n > o->cap) {
        size_t c = o->cap ? o->cap : 256;
        uint8_t *g;
        while (c < o->n + n) c *= 2;
        g = realloc(o->b, c);
        if (g == NULL) { o->refused = 1; return; }
        o->b = g; o->cap = c;
    }
    memcpy(o->b + o->n, p, n);
    o->n += n;
}
static void cow_bytes_blob(CowBytes *o, const void *blob, size_t n) {
    uint8_t has = blob != NULL;
    cow_bytes_put(o, &has, 1);
    if (has) cow_bytes_put(o, blob, n);
}
/* The engine's blob IO over this file's byte buffer and value list (JSStateBlobIO). */
typedef struct { CowBytes *o; void (*take)(JSValue, void *); void *arg;
                 const uint8_t **p, *end; JSValue *vals; int *v, n_vals; } CowBlobIO;
static void cow_io_put(const void *p, size_t n, void *arg) { cow_bytes_put(((CowBlobIO *)arg)->o, p, n); }
static void cow_io_take(JSValue v, void *arg) { CowBlobIO *io = arg; io->take(v, io->arg); }
static void cow_io_get(void *p, size_t n, void *arg) {
    CowBlobIO *io = arg;
    CHECK((size_t)(io->end - *io->p) >= n, "cow: a sold member's head ends inside a state blob");
    memcpy(p, *io->p, n);
    *io->p += n;
}
static JSValue cow_io_next(void *arg) {
    CowBlobIO *io = arg;
    CHECK(*io->v < io->n_vals, "cow: a sold member's head holds more values than were read back");
    return io->vals[(*io->v)++];
}

/* A record blob's values, each a reference `take` owns, in val_off order. */
static void cow_rec_vals(JSContext *ctx, const CowRecord *rec, const void *blob, void (*take)(JSValue, void *),
                         void *arg) {
    if (blob == NULL) return;
    for (int i = 0; i < rec->n_val; i++)
        take(JS_DupValue(ctx, *(const JSValue *)((const char *)blob + rec->val_off[i])), arg);
}

size_t cow_delta_head_write(JSContext *ctx, const CowDelta *d, void (*take)(JSValue v, void *arg),
                            void (*take_cell)(void *cell, void *arg), void (*take_act)(void *act, void *arg),
                            void *arg, uint8_t **bytes) {
    CowBytes o = { 0 };
    int32_t n;

    DCHECK(d != NULL && !d->head_applied, "a head was written while it is on the heap — its flow-side values are "
                                          "the live heap's, not the entries'");
    n = d->n;
    cow_bytes_put(&o, &n, sizeof n);
    for (int i = 0; i < d->n; i++) {
        const CowEntry *e = COW_E(d, i);
        uint8_t kind = e->is_gendata ? 'G' : e->vref ? 'C' : !e->is_state ? 'P'
                     : e->state_kind == COW_STATE_HOST_REC ? 'R' : e->state_kind == COW_STATE_ASYNC ? 'A'
                     : e->state_kind == COW_STATE_LAYOUT ? 'L' : 'H';

        DCHECKF(cow_entry_unwritten(e) == NULL, "a sold member's head was written holding an entry of kind %s, "
                "which has no writer — the sale writes only a head cow_delta_head_gaps found whole",
                cow_entry_unwritten(e));
        cow_bytes_put(&o, &kind, 1);
        take(JS_DupValue(ctx, e->obj), arg);
        if (kind == 'G') {
            /* the activation the continuation names with this head off the heap (the closure's own, or a frozen
               segment's clone, either held by what the stub keeps), and this flow's clone, which the graph writes */
            DCHECK(e->is_gendata == 2 && e->g0 != NULL && e->g1 != NULL && e->g0 != e->g1,
                   "an activation swap's entry names no pair of distinct activations");
            cow_bytes_put(&o, &e->g0, sizeof e->g0);
            take_act(e->g1, arg);
            continue;
        }
        if (kind == 'C') {
            /* a closure cell: the cell itself (a baseline cell, which the stub keeps), its baseline value, and
               what this flow left in it once recorded */
            int32_t cs = e->cur_state;
            DCHECK(e->base.flags == 0 && e->cur.flags == 0 && JS_IsUndefined(e->base.getter) &&
                       JS_IsUndefined(e->cur.getter) && (cs == COW_CUR_UNRECORDED || cs == COW_CUR_PRESENT),
                   "a closure cell's entry carries attributes or an absent state — a cell is storage, not a "
                   "property, and holds a value or does not exist");
            cow_bytes_put(&o, &cs, sizeof cs);
            JS_VarRefRef(e->vref);
            take_cell(e->vref, arg);
            take(JS_DupValue(ctx, e->base.value), arg);
            take(JS_DupValue(ctx, e->cur.value), arg);
            continue;
        }
        if (kind == 'P') {
            int32_t f[4] = { e->existed, e->base.flags, e->cur.flags, e->cur_state };
            cow_bytes_put(&o, f, sizeof f);
            take(JS_AtomToValue(ctx, e->atom), arg);
            take(JS_DupValue(ctx, e->base.value), arg);
            take(JS_DupValue(ctx, e->base.getter), arg);
            take(JS_DupValue(ctx, e->base.setter), arg);
            take(JS_DupValue(ctx, e->cur.value), arg);
            take(JS_DupValue(ctx, e->cur.getter), arg);
            take(JS_DupValue(ctx, e->cur.setter), arg);
            continue;
        }
        if (kind == 'L') {
            /* an object's key order: each half by key name (JS_ObjLayoutWrite) */
            CowBlobIO bio = { .o = &o, .take = take, .arg = arg };
            JSStateBlobIO io = { .put = cow_io_put, .take = cow_io_take, .arg = &bio };
            for (int h = 0; h < 2; h++) {
                const void *blob = h ? e->a_cur : e->a_base;
                uint8_t has = blob != NULL;
                cow_bytes_put(&o, &has, 1);
                if (has) JS_ObjLayoutWrite(ctx, blob, &io);
            }
            continue;
        }
        if (kind == 'A') {
            CowBlobIO bio = { .o = &o, .take = take, .arg = arg };
            JSStateBlobIO io = { .put = cow_io_put, .take = cow_io_take, .arg = &bio };
            for (int h = 0; h < 2; h++) {
                const void *blob = h ? e->a_cur : e->a_base;
                uint8_t has = blob != NULL;
                cow_bytes_put(&o, &has, 1);
                if (has) JS_AsyncStateWrite(blob, &io);
            }
            continue;
        }
        {
            int32_t sk = e->state_kind;
            uint64_t len = kind == 'R' ? e->rec->size : e->a_len;
            cow_bytes_put(&o, &sk, sizeof sk);
            cow_bytes_put(&o, &e->target, sizeof e->target);
            cow_bytes_put(&o, &e->rec, sizeof e->rec);
            cow_bytes_put(&o, &len, sizeof len);
            /* A record's value slots are written as values; the bytes keep what a memcpy of them held, which
               the reader overwrites. */
            cow_bytes_blob(&o, e->a_base, (size_t)len);
            cow_bytes_blob(&o, e->a_cur, (size_t)len);
            if (kind == 'R') {
                cow_rec_vals(ctx, e->rec, e->a_base, take, arg);
                cow_rec_vals(ctx, e->rec, e->a_cur, take, arg);
            }
        }
    }
    if (o.refused) {
        free(o.b);
        *bytes = NULL;
        return 0;
    }
    *bytes = o.b;
    return o.n;
}

void cow_delta_head_drop(JSContext *ctx, CowDelta *d) {
    DCHECK(d != NULL && !d->head_applied && d != g_current,
           "a head was dropped while it is on the heap or captures are routed to it");
    cow_entries_release(ctx, &d->e, d->n);
    CowSlots_free(&d->hash);
    d->n = d->hash_cap = 0;
}

typedef struct { const uint8_t *p, *end; } CowRead;
static void cow_read_take(CowRead *r, void *dst, size_t n) {
    CHECK((size_t)(r->end - r->p) >= n, "cow: a sold member's head ends inside an entry");
    memcpy(dst, r->p, n);
    r->p += n;
}
static void *cow_read_blob(CowRead *r, size_t n) {
    uint8_t has;
    void *b;
    cow_read_take(r, &has, 1);
    if (!has) return NULL;
    b = reclaim_malloc(n ? n : 1);
    CHECK(b != NULL, "cow: OOM reading a sold member's head");
    cow_read_take(r, b, n);
    return b;
}

int cow_delta_head_read(JSContext *ctx, CowDelta *d, const uint8_t *bytes, size_t n, JSValue *vals, int n_vals,
                        void *const *cells, int n_cells, void *const *acts, int n_acts) {
    CowRead r = { bytes, bytes + n };
    int32_t count;
    int v = 0, c = 0, a = 0;

    DCHECK(d != NULL && d->n == 0 && d->e.p.n == 0 && !d->head_applied,
           "a head was read into a delta that already holds one, or whose head is on the heap");
    cow_read_take(&r, &count, sizeof count);
    CHECK(count >= 0, "cow: a sold member's head names a negative entry count");
    /* The read allocates, so it can sell a flow; inside a capture scope that sale's release raises no capture. */
    cow_capture_begin();
    if (count) CHECK(CowEntries_grow(&d->e, (size_t)count), "cow: OOM reading a sold member's head");
    for (int i = 0; i < count; i++) {
        CowEntry *e = COW_E(d, i);
        uint8_t kind;

        cow_entry_init(e);
        cow_read_take(&r, &kind, 1);
        CHECK(kind == 'P' || kind == 'C' || kind == 'H' || kind == 'R' || kind == 'A' || kind == 'G' || kind == 'L',
              "cow: a sold member's head names an entry kind it has no reader for");
        CHECK(v < n_vals, "cow: a sold member's head holds more values than were read back");
        e->obj = vals[v++];
        if (kind == 'G') {
            CHECK(a < n_acts, "cow: a sold member's activation swap names an activation its write did not hand");
            cow_read_take(&r, &e->g0, sizeof e->g0);
            /* the entry made as cow_capture_async_fork makes it, without counting a swap: this is the same one */
            e->is_gendata = 2;
            e->g1 = acts[a++];   /* the read's reference, which the entry adopts as the clone's own */
            cow_gd_ref(e, e->g1);   /* and the one behind the mark edge the closure reports while applied */
        } else if (kind == 'C') {
            int32_t cs;
            cow_read_take(&r, &cs, sizeof cs);
            CHECK(c < n_cells && v + 2 <= n_vals && (cs == COW_CUR_UNRECORDED || cs == COW_CUR_PRESENT),
                  "cow: a sold member's cell entry names a cell or values its write did not hand, or a state no "
                  "cell holds");
            e->vref = cells[c++];   /* the write's reference, which the entry now owns */
            e->cur_state = cs;
            e->base.value = vals[v++];
            e->cur.value = vals[v++];
        } else if (kind == 'P') {
            int32_t f[4];
            cow_read_take(&r, f, sizeof f);
            CHECK(v + 7 <= n_vals, "cow: a sold member's head holds more values than were read back");
            e->existed = f[0]; e->base.flags = f[1]; e->cur.flags = f[2]; e->cur_state = f[3];
            e->atom = JS_ValueToAtom(ctx, vals[v]);
            CHECK(e->atom != JS_ATOM_NULL, "cow: a sold member's slot key did not read back as a key");
            JS_FreeValue(ctx, vals[v++]);
            e->base.value = vals[v++]; e->base.getter = vals[v++]; e->base.setter = vals[v++];
            e->cur.value = vals[v++]; e->cur.getter = vals[v++]; e->cur.setter = vals[v++];
        } else if (kind == 'L') {
            CowBlobIO bio = { .p = &r.p, .end = r.end, .vals = vals, .v = &v, .n_vals = n_vals };
            JSStateBlobIO io = { .get = cow_io_get, .next = cow_io_next, .arg = &bio };
            e->is_state = 1;
            e->state_kind = COW_STATE_LAYOUT;
            e->state_key = JS_VALUE_GET_PTR(e->obj);   /* the identity cow_capture_layout_state files it under */
            for (int h = 0; h < 2; h++) {
                uint8_t has;
                cow_read_take(&r, &has, 1);
                if (has) *(h ? &e->a_cur : &e->a_base) = JS_ObjLayoutRead(ctx, &io);
            }
        } else if (kind == 'A') {
            CowBlobIO bio = { .p = &r.p, .end = r.end, .vals = vals, .v = &v, .n_vals = n_vals };
            JSStateBlobIO io = { .get = cow_io_get, .next = cow_io_next, .arg = &bio };
            e->is_state = 1;
            e->state_kind = COW_STATE_ASYNC;
            /* the identity a capture files it under (cow_state_entry_set): the object, for this kind */
            e->state_key = JS_VALUE_GET_PTR(e->obj);
            for (int h = 0; h < 2; h++) {
                uint8_t has;
                cow_read_take(&r, &has, 1);
                if (has) *(h ? &e->a_cur : &e->a_base) = JS_AsyncStateRead(ctx, &io);
            }
        } else {
            int32_t sk;
            uint64_t len;
            cow_read_take(&r, &sk, sizeof sk);
            cow_read_take(&r, &e->target, sizeof e->target);
            cow_read_take(&r, &e->rec, sizeof e->rec);
            cow_read_take(&r, &len, sizeof len);
            CHECK(kind == 'R' ? sk == COW_STATE_HOST_REC && e->rec != NULL && len == e->rec->size
                              : cow_state_is_bytes(sk) && e->rec == NULL,
                  "cow: a sold member's state entry names a kind or a layout its bytes do not fit");
            e->is_state = 1;
            e->state_kind = sk;
            /* the identity a capture files the entry under (cow_state_entry_set): the target for these kinds */
            e->state_key = e->target;
            e->a_len = kind == 'R' ? 0 : (size_t)len;
            e->a_base = cow_read_blob(&r, (size_t)len);
            e->a_cur = cow_read_blob(&r, (size_t)len);
            if (kind == 'R') {
                for (int h = 0; h < 2; h++) {
                    char *blob = h ? e->a_cur : e->a_base;
                    if (blob == NULL) continue;
                    CHECK(v + e->rec->n_val <= n_vals, "cow: a sold member's head holds more values than were read "
                                                       "back");
                    for (int k = 0; k < e->rec->n_val; k++) *(JSValue *)(blob + e->rec->val_off[k]) = vals[v++];
                }
            }
        }
        d->n = i + 1;
    }
    CHECK(r.p == r.end && c == n_cells && a == n_acts, "cow: a sold member's head has bytes past its last entry, or "
                                                       "names fewer cells or activations than its write handed");
    if (d->n) cow_hash_rebuild(d);
    cow_capture_end();
    return v;
}

typedef struct { const CowSeg *s; CowObjectVisit visit; void *arg; } CowObjectsWalk;
static void cow_objects_chunk(CowEntry *e, int n, void *arg) {
    CowObjectsWalk *w = arg;
    for (int i = 0; i < n; i++) cow_entry_objects(w->s, &e[i], false, w->visit, w->arg);
}

/* See cow.h. */
void cow_delta_objects(const CowDelta *d, CowSegEnter enter, CowObjectVisit visit, void *arg) {
    DCHECK(d != NULL && enter != NULL && visit != NULL,
           "a delta's object walk was asked without a delta, a segment test or a visitor — each is read below");
    for (int i = 0; i < d->n; i++) cow_entry_objects(NULL, COW_E(d, i), d->head_applied, visit, arg);
    for (const CowSeg *s = d->base; s != NULL; s = s->base) {
        CowObjectsWalk w = { s, visit, arg };

        if (!enter(s, arg)) continue;
        cow_seg_each(s, cow_objects_chunk, &w);
    }
}

/* `cow_free` — a session teardown that set `g_current` to NULL and did nothing else — is DELETED: it had NO
   CALLER, which is the defect class this codebase has been bitten by repeatedly (a producer nobody runs reads
   exactly like one that works). What it claimed to do is now a property the frontier's teardown ASSERTS instead
   of a function nobody called: with every delta released, no frozen segment may still be live and the heap may
   not still be showing one — see the chain assertions in flow_registry_free. */

/* THE time-travel hook set — see cow.h. Installed AFTER the context's own globals exist, so the baseline is
   pre-flow and nothing set up before it lands in a delta.
   `gen_fork` IS THE CALLER'S, and it is the only one of the eleven that is: the other ten are this file's own
   capture points, while a generator-state fork is stashed by whoever assembles the SIBLING FLOW — the
   scheduler. Naming that function here made this primitive depend on the dispatch loop, and through it on the
   whole DOM, so nothing could take the COW delta without taking the browser too. It is a parameter now, which
   is what it always was. */
void cow_install_time_travel_hooks(JSTimeTravelGenFork gen_fork, uint64_t (*timeline)(void),
                                   uint32_t (*timeline_handle)(void), int (*timeline_continues)(uint32_t),
                                   uint32_t (*timeline_chain)(const uint32_t **))
{
    static JSTimeTravelHooks HOOKS = {
        .prop_write = cow_capture_hook, .cell_write = cow_capture_varref,
        .arr_append = cow_capture_arr_append, .buf_state = cow_capture_buffer,
        .map_add = cow_capture_map_add, .map_mutate = cow_capture_map_mutate,
        .async_state = cow_capture_async_state, .module_eval = cow_capture_module_eval,
        .obj_state = cow_capture_obj_state, .iter_state = cow_capture_iter_state,
        .layout_state = cow_capture_layout_state,
        .async_fork = cow_capture_async_fork, .gen_isolate = cow_capture_gen_isolate,
        .agen_isolate = cow_capture_agen_isolate,
        .body_mark = cow_capture_body_mark, .nest_ran = engine_nest_ran, .closure_mark = cow_capture_closure_mark };
    DCHECK(gen_fork != NULL,
           "the time-travel hooks were installed with no generator-fork handler — a concolic branch inside a "
           "generator body would fork a sibling that shares the parent's execution state");
    HOOKS.gen_fork = gen_fork;
    DCHECK(timeline != NULL, "the time-travel hooks were installed with no timeline reader");
    HOOKS.timeline = timeline;
    DCHECK(timeline_handle != NULL && timeline_continues != NULL && timeline_chain != NULL,
           "the time-travel hooks were installed with no timeline handle — every function object would be stamped "
           "as the baseline's, and an orphan take would hand one timeline's closure to another");
    HOOKS.timeline_handle = timeline_handle;
    HOOKS.timeline_continues = timeline_continues;
    HOOKS.timeline_chain = timeline_chain;
    JS_SetTimeTravelHooks(&HOOKS);
}

bool cow_baseline_shown(void) { return g_cow_installed == NULL && g_heads_applied == 0; }

const void *cow_delta_chain(const CowDelta *d) { return d->base; }
const void *cow_seg_below(const void *seg) { return ((const CowSeg *)seg)->base; }

typedef struct { void (*visit)(const CowSlotView *v, void *arg); void *arg; int at; } CowSlotWalk;
static void cow_slot_chunk(CowEntry *e, int n, void *arg) {
    CowSlotWalk *w = arg;

    for (int i = 0; i < n; i++, w->at++) {
        CowSlotView v;

        if (e[i].is_gendata || e[i].is_map || e[i].is_state || e[i].vref) continue;
        v = (CowSlotView){ w->at, e[i].existed, e[i].cur_state, e[i].obj, e[i].atom, &e[i].base, &e[i].cur };
        w->visit(&v, w->arg);
    }
}

void cow_slot_each(const CowDelta *d, const void *seg, void (*visit)(const CowSlotView *v, void *arg), void *arg) {
    CowSlotWalk w = { visit, arg, 0 };

    DCHECK(seg != NULL || (d != NULL && !d->head_applied),
           "a head's slots were read while it is on the heap — its current values are the live heap's");
    if (seg) cow_seg_each(seg, cow_slot_chunk, &w);
    else cow_entries_each(&d->e, d->n, cow_slot_chunk, &w);
}

/* The cross-session form of a state entry (cow.h's cow_state_cross_each). A body's entered mark is its body and
   two bytes, and a shared async object's settlement is its owner and each half's engine blob, whose fields are
   plain bytes and values (JS_AsyncStateWrite); every other kind names a C record or a blob by address. */
static bool cow_state_crosses(int kind) {
    return kind == COW_STATE_BODY || kind == COW_STATE_CLOSURE || kind == COW_STATE_ASYNC ||
           kind == COW_STATE_LAYOUT;
}
bool cow_state_kind_is_host_rec(int kind) {
    DCHECKF(kind >= 0 && kind < COW_STATE_KIND_N, "a state kind %d outside COW_STATE_KINDS was asked", kind);
    return kind == COW_STATE_HOST_REC;
}

void cow_host_rec_site_of(const CowRecord *rec, const char **file, int *line) {
    const CowHostRecSite *s = g_host_rec_sites;
    const char *slash;

    while (s && s->checked != rec) s = s->next;
    DCHECK(s != NULL, "a component record's layout is held by a delta and no capture site validated it — every "
                      "entry is made by cow_capture_host_record_at, which records the layout on its site");
    slash = strrchr(s->file, '/');
    *file = slash ? slash + 1 : s->file;
    *line = s->line;
}

bool cow_host_rec_crosses(const CowRecord *rec) {
    DCHECK(rec != NULL, "a component record's layout was asked whether it crosses, and there is none");
    return rec->host != NULL;
}
bool cow_record_name_cstr(JSContext *ctx, const void *rec, const void *field, JSValue *out) {
    const char *s = *(const char *const *)field;

    (void)rec;
    if (out) *out = s ? JS_NewString(ctx, s) : JS_NULL;
    return true;
}
/* Whether every declared field of each half a component record entry holds has a name in another process. */
static bool cow_host_rec_named(const CowEntry *e) {
    const CowRecordCross *x = e->rec->host;

    for (int h = 0; h < 2; h++) {
        const uint8_t *blob = h ? e->a_cur : e->a_base;

        for (int i = 0; blob && i < x->n_names; i++)
            if (!x->names[i].name(NULL, blob, blob + x->names[i].off, NULL)) return false;
    }
    return true;
}
static bool cow_entry_crosses(const CowEntry *e) {
    return cow_state_crosses(e->state_kind) ||
           (e->state_kind == COW_STATE_HOST_REC && cow_host_rec_crosses(e->rec) && cow_host_rec_named(e));
}

bool cow_state_kind_crosses(int kind) {
    DCHECKF(kind >= 0 && kind < COW_STATE_KIND_N, "a state kind %d outside COW_STATE_KINDS was asked whether it "
            "crosses a session", kind);
    return cow_state_crosses(kind);
}

typedef struct { JSContext *ctx; void (*put)(JSValue v, void *arg); void *arg; int at; } CowStateWalk;
/* A body mark half (quickjs.h's JSBodyMark) as values: its `entered`, -1 for none, then its epoch's high and low
   halves when present. */
static void cow_state_body_mark_put(CowStateWalk *w, const void *blob) {
    const JSBodyMark *m = blob;

    w->put(JS_NewInt32(w->ctx, m ? m->entered : -1), w->arg);
    if (!m) return;
    w->put(JS_NewInt32(w->ctx, (int32_t)(uint32_t)((uint64_t)m->epoch >> 32)), w->arg);
    w->put(JS_NewInt32(w->ctx, (int32_t)(uint32_t)(uint64_t)m->epoch), w->arg);
}
/* An async blob's bytes as values: each chunk JS_AsyncStateWrite puts is its length, then its bytes four at a
   time, so the values alone say how the reader's gets divide them. */
static void cow_state_put_bytes(const void *p, size_t n, void *arg) {
    CowStateWalk *w = arg;

    w->put(JS_NewInt32(w->ctx, (int32_t)n), w->arg);
    for (size_t i = 0; i < n; i += 4) {
        int32_t v = 0;
        memcpy(&v, (const uint8_t *)p + i, n - i < 4 ? n - i : 4);
        w->put(JS_NewInt32(w->ctx, v), w->arg);
    }
}
static void cow_state_take(JSValue v, void *arg) { CowStateWalk *w = arg; w->put(v, w->arg); }
/* A crossing component record's fields (cow.h's cow_state_cross_each): its target by its owner and its place.
   `g_host_rec_crossed` is a lifetime count of the entries handed over. */
static long g_host_rec_crossed, g_host_rec_named_crossed;
long cow_host_rec_crossed(void) { return g_host_rec_crossed; }
long cow_host_rec_named_crossed(void) { return g_host_rec_named_crossed; }
static void cow_host_rec_cross_put(CowStateWalk *w, const CowEntry *e) {
    const CowRecordCross *x = e->rec->host;
    uint32_t place = x->place(e->obj, e->target);

    DCHECKF(place != 0, "a component record of layout `%s` is not among its owner's records — its capture names "
            "storage its owner does not hold", x->name);
    g_host_rec_crossed++;
    if (x->n_names) g_host_rec_named_crossed++;
    w->put(JS_NewString(w->ctx, x->name), w->arg);
    w->put(JS_NewInt64(w->ctx, place), w->arg);
    for (int h = 0; h < 2; h++) {
        const uint8_t *blob = h ? e->a_cur : e->a_base;
        uint8_t *bytes;

        w->put(JS_NewBool(w->ctx, blob != NULL), w->arg);
        if (!blob) continue;
        bytes = reclaim_malloc(e->rec->size ? e->rec->size : 1);
        CHECK(bytes, "cow: OOM writing a component record's cross-session form");
        memcpy(bytes, blob, e->rec->size);
        for (int v = 0; v < e->rec->n_val; v++) memset(bytes + e->rec->val_off[v], 0, sizeof(JSValue));
        for (int v = 0; v < x->n_names; v++) memset(bytes + x->names[v].off, 0, x->names[v].size);
        w->put(JS_NewArrayBufferCopy(w->ctx, bytes, e->rec->size), w->arg);
        free(bytes);
        for (int v = 0; v < e->rec->n_val; v++)
            w->put(JS_DupValue(w->ctx, *(const JSValue *)(blob + e->rec->val_off[v])), w->arg);
        for (int v = 0; v < x->n_names; v++) {
            JSValue name = JS_UNDEFINED;

            if (!x->names[v].name(w->ctx, blob, blob + x->names[v].off, &name))
                DFAILF("layout `%s`'s field at offset %u has no name, and cow_entry_crosses said it had", x->name,
                       (unsigned)x->names[v].off);
            w->put(name, w->arg);
        }
    }
}
static void cow_state_chunk(CowEntry *e, int n, void *arg) {
    CowStateWalk *w = arg;

    for (int i = 0; i < n; i++, w->at++) {
        if (!e[i].is_state || !cow_entry_crosses(&e[i])) continue;
        w->put(JS_NewInt32(w->ctx, -1 - e[i].state_kind), w->arg);
        w->put(JS_NewInt32(w->ctx, w->at), w->arg);
        w->put(JS_DupValue(w->ctx, e[i].obj), w->arg);
        if (e[i].state_kind == COW_STATE_HOST_REC) {
            cow_host_rec_cross_put(w, &e[i]);
            continue;
        }
        if (e[i].state_kind == COW_STATE_ASYNC || e[i].state_kind == COW_STATE_LAYOUT) {
            JSStateBlobIO io = { .put = cow_state_put_bytes, .take = cow_state_take, .arg = w };

            for (int h = 0; h < 2; h++) {
                const void *blob = h ? e[i].a_cur : e[i].a_base;
                w->put(JS_NewBool(w->ctx, blob != NULL), w->arg);
                if (!blob) continue;
                if (e[i].state_kind == COW_STATE_LAYOUT) JS_ObjLayoutWrite(w->ctx, blob, &io);
                else JS_AsyncStateWrite(blob, &io);
            }
            continue;
        }
        if (e[i].state_kind == COW_STATE_CLOSURE) {
            for (int h = 0; h < 2; h++) {
                const uint8_t *m = h ? e[i].a_cur : e[i].a_base;

                w->put(JS_NewInt32(w->ctx, m ? *m : -1), w->arg);
            }
            continue;
        }
        DCHECK(e[i].a_len == sizeof(JSBodyMark) && JS_VALUE_GET_TAG(e[i].obj) == JS_TAG_FUNCTION_BYTECODE,
               "a body mark entry holds no bytecode owner or another size than its mark (cow_capture_body_mark)");
        cow_state_body_mark_put(w, e[i].a_base);
        cow_state_body_mark_put(w, e[i].a_cur);
    }
}

void cow_state_cross_each(JSContext *ctx, const CowDelta *d, const void *seg, void (*put)(JSValue v, void *arg),
                          void *arg) {
    CowStateWalk w = { ctx, put, arg, 0 };

    DCHECK(seg != NULL || (d != NULL && !d->head_applied),
           "a head's state entries were read while it is on the heap — its current halves are the live heap's");
    if (seg) cow_seg_each(seg, cow_state_chunk, &w);
    else cow_entries_each(&d->e, d->n, cow_state_chunk, &w);
}

/* The cross-session form of a Set/Map record entry (cow.h's cow_map_cross_each). Its operands are read through
   cow_map_key/_base/_cur, so a weak entry's come out of its cell; a collected key hands none, since the entry
   then restores nothing. `w->at` counts every entry, as the other two walks' indices do. */
static long g_map_crossed[2];
long cow_map_crossed(int weak) { return g_map_crossed[weak != 0]; }
static void cow_map_chunk(CowEntry *e, int n, void *arg) {
    CowStateWalk *w = arg;

    for (int i = 0; i < n; i++, w->at++) {
        int weak, live;

        if (!e[i].is_map) continue;
        weak = e[i].map_weak != NULL;
        live = cow_map_live(&e[i]);
        DCHECKF(e[i].map_op >= COW_MAP_ADD && e[i].map_op <= COW_MAP_DELETE,
                "a Set/Map record entry holds operation %d, none of add, overwrite and delete", e[i].map_op);
        w->put(JS_NewInt32(w->ctx, -1 - COW_STATE_KIND_N), w->arg);
        w->put(JS_NewInt32(w->ctx, w->at), w->arg);
        w->put(JS_DupValue(w->ctx, e[i].obj), w->arg);
        w->put(JS_NewInt32(w->ctx, e[i].map_op), w->arg);
        w->put(JS_NewInt32(w->ctx, e[i].map_pos), w->arg);
        w->put(JS_NewInt32(w->ctx, !weak ? 0 : live ? 1 : 2), w->arg);
        g_map_crossed[weak]++;
        if (!live) continue;
        w->put(JS_DupValue(w->ctx, cow_map_key(&e[i])), w->arg);
        w->put(JS_DupValue(w->ctx, cow_map_base(&e[i])), w->arg);
        w->put(JS_DupValue(w->ctx, cow_map_cur(&e[i])), w->arg);
    }
}

void cow_map_cross_each(JSContext *ctx, const CowDelta *d, const void *seg, void (*put)(JSValue v, void *arg),
                        void *arg) {
    CowStateWalk w = { ctx, put, arg, 0 };

    DCHECK(seg != NULL || d != NULL, "a map entry walk was asked of neither a delta's head nor a segment");
    if (seg) cow_seg_each(seg, cow_map_chunk, &w);
    else cow_entries_each(&d->e, d->n, cow_map_chunk, &w);
}

/* The cross-session form of a closure cell entry (cow.h's cow_cell_cross_each): -2 less the state kind count, its
   index, its recorded state, its base value, its current one (undefined while unrecorded), and the cell. */
typedef struct {
    JSContext *ctx;
    void (*put)(JSValue v, void *arg);
    void (*put_cell)(void *cell, void *arg);
    void *arg;
    int at;
} CowCellWalk;
static void cow_cell_chunk(CowEntry *e, int n, void *arg) {
    CowCellWalk *w = arg;

    for (int i = 0; i < n; i++, w->at++) {
        if (!e[i].vref) continue;
        DCHECK(!e[i].is_gendata && !e[i].is_map && !e[i].is_state &&
                   (e[i].cur_state == COW_CUR_UNRECORDED || e[i].cur_state == COW_CUR_PRESENT),
               "a closure cell entry is also another kind of entry, or records its current half as absent");
        w->put(JS_NewInt32(w->ctx, -2 - COW_STATE_KIND_N), w->arg);
        w->put(JS_NewInt32(w->ctx, w->at), w->arg);
        w->put(JS_NewInt32(w->ctx, e[i].cur_state), w->arg);
        w->put(JS_DupValue(w->ctx, e[i].base.value), w->arg);
        w->put(JS_DupValue(w->ctx, e[i].cur.value), w->arg);
        JS_VarRefRef(e[i].vref);
        w->put_cell(e[i].vref, w->arg);
    }
}

void cow_cell_cross_each(JSContext *ctx, const CowDelta *d, const void *seg, void (*put)(JSValue v, void *arg),
                         void (*put_cell)(void *cell, void *arg), void *arg) {
    CowCellWalk w = { ctx, put, put_cell, arg, 0 };

    DCHECK(seg != NULL || (d != NULL && !d->head_applied),
           "a cell entry walk was asked of neither a segment nor an unapplied head");
    if (seg) cow_seg_each(seg, cow_cell_chunk, &w);
    else cow_entries_each(&d->e, d->n, cow_cell_chunk, &w);
}

/* The cross-session read (cow.h's cow_seg_cross_read): one record's values and cells, read in the order the four
   walks above put them. Each value and cell is borrowed; an entry takes its own references. */
typedef struct { JSContext *ctx; const JSValue *v; int n, at; void *const *cells; int nc, cat; } CowCrossIn;
static JSValueConst cow_in_next(CowCrossIn *in) {
    CHECK(in->at < in->n, "cow: a cross-session record ends inside an entry");
    return in->v[in->at++];
}
static int32_t cow_in_int(CowCrossIn *in) {
    JSValueConst v = cow_in_next(in);

    CHECK(JS_VALUE_GET_TAG(v) == JS_TAG_INT, "cow: a cross-session record holds a non-integer in an integer field");
    return JS_VALUE_GET_INT(v);
}
static bool cow_in_bool(CowCrossIn *in) {
    JSValueConst v = cow_in_next(in);

    CHECK(JS_VALUE_GET_TAG(v) == JS_TAG_BOOL, "cow: a cross-session record holds a non-boolean in a presence field");
    return JS_VALUE_GET_BOOL(v);
}
static void *cow_in_cell(CowCrossIn *in) {
    CHECK(in->cat < in->nc, "cow: a cross-session record names more cells than it holds");
    JS_VarRefRef(in->cells[in->cat]);
    return in->cells[in->cat++];
}
/* JS_AsyncStateRead's IO over what cow_state_put_bytes and cow_state_take put: a chunk is its length, then its
   bytes four at a time; a value is the next one, a reference the blob takes. */
static void cow_in_get(void *p, size_t n, void *arg) {
    CowCrossIn *in = arg;

    CHECK(cow_in_int(in) == (int32_t)n, "cow: a cross-session async record's chunk is not the length its read asks");
    for (size_t i = 0; i < n; i += 4) {
        int32_t v = cow_in_int(in);
        memcpy((uint8_t *)p + i, &v, n - i < 4 ? n - i : 4);
    }
}
static JSValue cow_in_value(void *arg) {
    CowCrossIn *in = arg;
    return JS_DupValue(in->ctx, cow_in_next(in));
}
/* One half cow_state_body_mark_put wrote, or NULL for none. */
static void *cow_in_body_mark(CowCrossIn *in) {
    int32_t b = cow_in_int(in);
    JSBodyMark *blob;
    uint32_t hi, lo;

    CHECK(b >= -1 && b <= JS_BODY_RAN, "cow: a cross-session body mark holds no JS_BODY_* value and is not -1");
    if (b < 0) return NULL;
    hi = (uint32_t)cow_in_int(in);
    lo = (uint32_t)cow_in_int(in);
    blob = reclaim_malloc(sizeof *blob);
    CHECK(blob != NULL, "cow: OOM reading a body mark's cross-session form");
    memset(blob, 0, sizeof *blob);
    blob->entered = (uint8_t)b;
    blob->epoch = (int64_t)(((uint64_t)hi << 32) | lo);
    return blob;
}

/* The crossing layouts declared for the read (cow.h's cow_record_cross_declare), by name: layouts are statics of
   their components, so the list holds what every agent of this build declares. */
static const CowRecord **g_cross_layouts;
static int g_cross_layouts_n;
void cow_record_cross_declare(const CowRecord *rec) {
    const CowRecordCross *x = rec->host;

    DCHECK(x != NULL && x->name != NULL && x->place != NULL && x->at != NULL,
           "a layout was declared for the cross-session read with no cross-session statement or no inverse place");
    for (int i = 0; i < x->n_names; i++)
        DCHECKF(x->names[i].name != NULL && x->names[i].unname != NULL,
                "layout `%s`'s named field at offset %u has no name or no inverse, so its read could not rebuild it",
                x->name, (unsigned)x->names[i].off);
    for (int i = 0; i < g_cross_layouts_n; i++) {
        if (g_cross_layouts[i] == rec) return;
        DCHECKF(strcmp(((const CowRecordCross *)g_cross_layouts[i]->host)->name, x->name) != 0,
                "two crossing layouts share the name `%s`, so a read could not tell which one a record is", x->name);
    }
    g_cross_layouts = realloc(g_cross_layouts, sizeof *g_cross_layouts * (size_t)(g_cross_layouts_n + 1));
    CHECK(g_cross_layouts != NULL, "cow: OOM declaring a crossing layout");
    g_cross_layouts[g_cross_layouts_n++] = rec;
}
static const CowRecord *cow_record_cross_named(const char *name) {
    for (int i = 0; i < g_cross_layouts_n; i++)
        if (!strcmp(((const CowRecordCross *)g_cross_layouts[i]->host)->name, name)) return g_cross_layouts[i];
    return NULL;
}

/* A component record entry's fields after its owner (cow_host_rec_cross_put's): its layout by name, its target by
   the owner and the place, and each half's image with its values, then its named fields, each written by its
   name's inverse in the order the layout lists them. */
static void cow_cross_host_rec(CowCrossIn *in, CowEntry *e) {
    JSContext *ctx = in->ctx;
    const char *name = JS_ToCString(ctx, cow_in_next(in));
    const CowRecord *rec;
    const CowRecordCross *x;
    JSValueConst at;
    int64_t place = 0;

    CHECK(name != NULL, "cow: a cross-session component record names its layout with no string");
    rec = cow_record_cross_named(name);
    JS_FreeCString(ctx, name);
    CHECK(rec != NULL, "cow: a cross-session component record names a layout this build declares none of");
    x = rec->host;
    at = cow_in_next(in);
    CHECK(JS_IsNumber(at) && JS_ToInt64(ctx, &place, at) == 0 && place >= 1 && place <= UINT32_MAX &&
              JS_IsObject(e->obj),
          "cow: a cross-session component record names no place, or no owner");
    e->rec = rec;
    e->target = e->state_key = x->at(e->obj, (uint32_t)place);
    CHECK(e->target != NULL, "cow: a cross-session component record names a place its owner does not hold");
    for (int h = 0; h < 2; h++) {
        size_t n = 0;
        uint8_t *image, *blob;

        if (!cow_in_bool(in)) continue;
        image = JS_GetArrayBuffer(ctx, &n, cow_in_next(in));
        CHECK(image != NULL && n == rec->size, "cow: a cross-session component record's image is not its layout's size");
        blob = reclaim_malloc(rec->size);
        CHECK(blob != NULL, "cow: OOM reading a component record's cross-session form");
        memcpy(blob, image, rec->size);
        for (int v = 0; v < rec->n_val; v++) *(JSValue *)(blob + rec->val_off[v]) = JS_DupValue(ctx, cow_in_next(in));
        *(h ? &e->a_cur : &e->a_base) = blob;
        for (int v = 0; v < x->n_names; v++) x->names[v].unname(ctx, blob, blob + x->names[v].off, cow_in_next(in));
    }
}

/* One entry from `in` into `e`, its index into `*index`. False, with `*gap`, for a kind this reader has none for;
   `e` is then whole enough for cow_entries_free. */
static bool cow_cross_entry(CowCrossIn *in, CowEntry *e, int *index, const char **gap) {
    JSContext *ctx = in->ctx;
    int32_t lead = cow_in_int(in);

    cow_entry_init(e);
    if (lead >= 0) {
        int32_t f[4];

        *index = lead;
        for (int i = 0; i < 4; i++) f[i] = cow_in_int(in);
        CHECK((f[0] == 0 || f[0] == 1) && f[3] >= COW_CUR_UNRECORDED && f[3] <= COW_CUR_PRESENT,
              "cow: a cross-session slot entry's existence or recorded state is out of its range");
        e->existed = f[0]; e->base.flags = f[1]; e->cur.flags = f[2]; e->cur_state = f[3];
        e->obj = JS_DupValue(ctx, cow_in_next(in));
        CHECK(JS_IsObject(e->obj), "cow: a cross-session slot entry's owner is not an object");
        e->atom = JS_ValueToAtom(ctx, cow_in_next(in));
        CHECK(e->atom != JS_ATOM_NULL, "cow: a cross-session slot entry's key is not a property key");
        e->base.value = JS_DupValue(ctx, cow_in_next(in));
        e->base.getter = JS_DupValue(ctx, cow_in_next(in));
        e->base.setter = JS_DupValue(ctx, cow_in_next(in));
        e->cur.value = JS_DupValue(ctx, cow_in_next(in));
        e->cur.getter = JS_DupValue(ctx, cow_in_next(in));
        e->cur.setter = JS_DupValue(ctx, cow_in_next(in));
        return true;
    }
    *index = cow_in_int(in);
    if (lead == -2 - COW_STATE_KIND_N) {
        int32_t st = cow_in_int(in);

        CHECK(st == COW_CUR_UNRECORDED || st == COW_CUR_PRESENT,
              "cow: a cross-session closure cell entry records a state a cell does not take");
        e->cur_state = st;
        e->base.value = JS_DupValue(ctx, cow_in_next(in));
        e->cur.value = JS_DupValue(ctx, cow_in_next(in));
        CHECK(st == COW_CUR_PRESENT || JS_IsUndefined(e->cur.value),
              "cow: a cross-session closure cell entry holds a current value it does not record");
        e->vref = cow_in_cell(in);   /* the entry's own reference */
        return true;
    }
    e->obj = JS_DupValue(ctx, cow_in_next(in));
    if (lead == -1 - COW_STATE_KIND_N) {
        int32_t op = cow_in_int(in), pos = cow_in_int(in), hold = cow_in_int(in);

        CHECK(op >= COW_MAP_ADD && op <= COW_MAP_DELETE && hold >= 0 && hold <= 2 && JS_IsObject(e->obj) &&
                  (JS_IsWeakCollection(e->obj) != 0) == (hold != 0),
              "cow: a cross-session Set/Map entry's operation or holding does not fit its collection");
        e->is_map = 1;
        e->map_op = op;
        e->map_pos = pos;
        if (hold == 2) { *gap = "map weak collected"; return false; }
        if (hold == 1) {
            JSValueConst key = cow_in_next(in), base = cow_in_next(in), cur = cow_in_next(in);

            e->map_weak = JS_NewCowWeakRef(ctx, key, base, cur);
            CHECK(e->map_weak, "cow: OOM taking a weak handle on a cross-session Set/Map entry");
        } else {
            e->base.value = JS_DupValue(ctx, cow_in_next(in));
            e->map_old = JS_DupValue(ctx, cow_in_next(in));
            e->cur.value = JS_DupValue(ctx, cow_in_next(in));
            e->cur_state = COW_CUR_PRESENT;
        }
        return true;
    }
    CHECK(lead < 0 && -1 - lead < COW_STATE_KIND_N &&
              (cow_state_crosses(-1 - lead) || -1 - lead == COW_STATE_HOST_REC),
          "cow: a cross-session record leads an entry with a kind no walk writes");
    e->is_state = 1;
    e->state_kind = -1 - lead;
    if (e->state_kind == COW_STATE_HOST_REC) { cow_cross_host_rec(in, e); return true; }
    if (e->state_kind == COW_STATE_BODY) {
        CHECK(JS_VALUE_GET_TAG(e->obj) == JS_TAG_FUNCTION_BYTECODE,
              "cow: a cross-session body mark names no bytecode");
        e->target = e->state_key = JS_BodyEnteredMark(e->obj);
        e->a_len = sizeof(JSBodyMark);
        e->a_base = cow_in_body_mark(in);
        e->a_cur = cow_in_body_mark(in);
        return true;
    }
    CHECK(JS_IsObject(e->obj), "cow: a cross-session async or key-order entry's owner is not an object");
    if (e->state_kind == COW_STATE_CLOSURE) {
        CHECK(JS_FunctionHasBody(e->obj), "cow: a cross-session closure mark names no closure");
        e->target = e->state_key = JS_ClosureEnteredMark(e->obj);
        e->a_len = 1;
        for (int h = 0; h < 2; h++) {
            const int32_t m = cow_in_int(in);
            uint8_t *blob;

            CHECK(m >= -1 && m <= 1, "cow: a cross-session closure mark is neither absent, 0 nor 1");
            if (m < 0) continue;
            blob = reclaim_malloc(1);
            CHECK(blob != NULL, "cow: OOM reading a closure mark's cross-session form");
            *blob = (uint8_t)m;
            *(h ? &e->a_cur : &e->a_base) = blob;
        }
        return true;
    }
    e->state_key = JS_VALUE_GET_PTR(e->obj);
    for (int h = 0; h < 2; h++) {
        JSStateBlobIO io = { .get = cow_in_get, .next = cow_in_value, .arg = in };

        if (cow_in_bool(in))
            *(h ? &e->a_cur : &e->a_base) = e->state_kind == COW_STATE_LAYOUT ? JS_ObjLayoutRead(ctx, &io)
                                                                              : JS_AsyncStateRead(ctx, &io);
    }
    return true;
}

/* A record's `count` entries, placed at their indices in `out`, which holds none. False with `*gap`, and `out` empty,
   when one has no reader or fewer than `count` were written: the walks write no closure cell, coroutine or other
   state entry, and leave its index unused. An index outside [0, count), or one named twice, is a record no walk
   wrote. */
PAGED_DEFINE(CowPlaced, unsigned char)
static bool cow_cross_entries(JSContext *ctx, const JSValue *vals, int n, void *const *cells, int n_cells, int count,
                              CowEntries *out, const char **gap) {
    CowCrossIn in = { ctx, vals, n, 0, cells, n_cells, 0 };
    CowPlaced placed = { PAGED_INIT(unsigned char, calloc) };
    int k = 0;
    bool ok = true;

    *gap = NULL;
    DCHECK(out->p.n == 0, "a cross-session record's entries were placed into an array that holds some");
    if (count) {
        CHECK(CowEntries_grow(out, (size_t)count), "cow: OOM placing a cross-session record's entries");
        CHECK(CowPlaced_grow(&placed, (size_t)count), "cow: OOM placing a cross-session record's entries");
    }
    while (ok && in.at < in.n) {
        CowEntry e;
        int index;

        ok = cow_cross_entry(&in, &e, &index, gap);
        CHECK(index >= 0 && index < count && !*CowPlaced_at(&placed, (size_t)index),
              "cow: a cross-session record names an entry index outside its count, or one index twice");
        /* 1 for an entry placed, 2 for the index the entry with no reader named, which holds none. */
        *CowPlaced_at(&placed, (size_t)index) = ok ? 1 : 2;
        if (!ok) { cow_entries_free(ctx, &e, 1); break; }
        *CowEntries_at(out, (size_t)index) = e;
        k++;
    }
    if (ok && k < count) { *gap = "entry unwritten"; ok = false; }
    CHECK(!ok || in.cat == in.nc, "cow: a cross-session record holds cells no entry names");
    if (!ok)
        for (int i = 0; i < count; i++)
            if (*CowPlaced_at(&placed, (size_t)i) == 1) cow_entries_free(ctx, CowEntries_at(out, (size_t)i), 1);
    CowPlaced_free(&placed);
    if (!ok) CowEntries_free(out);
    return ok;
}

const void *cow_seg_cross_read(JSContext *ctx, const void *below, const JSValue *vals, int n, void *const *cells,
                               int n_cells, int count, const char **gap) {
    CowSeg *seg = NULL;
    CowEntries e = COW_ENTRIES_INIT;

    CHECK(count > 0, "cow: a cross-session heap segment states no entry — a fork freezes only a head that has one");
    cow_capture_begin();
    if (cow_cross_entries(ctx, vals, n, cells, n_cells, count, &e, gap)) {
        paged_seal(&e.p, (size_t)count);
        seg = reclaim_malloc(sizeof *seg);
        CHECK(seg != NULL, "cow: OOM rebuilding a cross-session heap segment");
        *seg = (CowSeg){ .e = e, .n = count, .base = (CowSeg *)below, .refcount = 1 };
        cow_seg_keys_make(seg);
        if (seg->base) seg->base->refcount++;
        cow_seg_born(seg);
    }
    cow_capture_end();
    return seg;
}

CowDelta *cow_delta_cross_read(JSContext *ctx, const void *chain, const JSValue *vals, int n, void *const *cells,
                               int n_cells, int count, uint32_t fork_gen, const char **gap) {
    CowDelta *d = NULL;
    CowEntries e = COW_ENTRIES_INIT;

    CHECK(count >= 0, "cow: a cross-session head states a negative entry count");
    cow_capture_begin();
    if (cow_cross_entries(ctx, vals, n, cells, n_cells, count, &e, gap)) {
        d = cow_delta_new();
        d->e = e; d->n = count;
        d->fork_gen = fork_gen;
        d->base = (CowSeg *)chain;
        if (d->base) d->base->refcount++;
        if (d->n) cow_hash_rebuild(d);
    }
    cow_capture_end();
    return d;
}

int cow_entry_count(const CowDelta *d, const void *seg) { return seg ? ((const CowSeg *)seg)->n : d->n; }

void cow_seg_cross_release(JSContext *ctx, const void *seg) { cow_seg_unref(ctx, (CowSeg *)seg); }
