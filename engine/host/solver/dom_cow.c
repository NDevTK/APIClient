/* Per-flow DOM COW delta — see dom_cow.h. */
#include <string.h>
#include <stdlib.h>
#include <stdio.h>
#include <stdint.h>   /* uintptr_t/uint64_t — the creation-claim index hashes a node's ADDRESS */
#include "solver/reclaim.h"   /* the engine's own allocations ask for a flow back before they fail */
#include "check.h"        /* CHECK — an OOM here corrupts DOM isolation, fatal in every build */
#include "solver/dom_cow.h"
#include "solver/cow.h"       /* cow_gen_is_running_flows — a node and an object share one fork generation */
#include "solver/cold.h"      /* a freed segment's park name is forgotten (cold_dom_seg_freed) */
#include "core/dom/document.h"   /* document_record_release — a destroyed document hands back its record */
#include "core/layout/layout_job.h"   /* a layout job's memo, which every write below may invalidate */
#include "core/css/attribute_change.h"
#include "core/css/child_change.h"
#include "core/css/css_cascade_pass.h"   /* the running flow's cascade input generation, which every write raises */
#include "core/dom/attr_list.h"   /* §4.9's attribute-list algorithms — what the delta restores an attribute THROUGH */
#include "core/dom/name_intern.h"   /* a node's names are per-DOCUMENT state, so kind 8 moves them with the pointer */
#include "core/dom/node_heap.h"     /* …and its BYTES are the agent's, which is why kind 8 asserts and moves nothing */
#include "core/dom/node_interface.h"   /* dom_document_destroy — a document's nodes go back before its arenas do */
#include "core/dom/document_name_index.h"   /* kind 9 moves one element's values in and out of its index */
#include "core/dom/node_insert.h"   /* DOM §4.2.3 insert step 7.7 for a shared parse's insert */
#include "core/dom/node.h"   /* node_template_content — §4.12.3's second tree, which a parse also builds into */
#include "core/dom/element.h"   /* element_create_ns and element_prefix — an element read back by its three names */
#include "solver/quantum.h"   /* quantum_slice_open — HOST TIME, asserted by the baseline write below */
#include "core/dom/attr.h"   /* an attribute's concolic value, which lives on the Attr and rides the heap delta */
/* DOM §4.4 Interface Node's `clone a node` STEP 3 CLONING STEPS, which a private tree's copy owes exactly as
   clone-a-node does — these are the same two component entries core/dom/node.c calls at its own step 3, and
   the two the list does NOT cover are what the copy crashes on by name. */
#include "core/dom/shadow_root.h"        /* §4.9's ELEMENT -> shadow root ASSOCIATION, a per-flow WRAPPER slot no
                                            C walk can see — which is why BOTH halves of a private tree have to
                                            ask for it by name, and is a different edge from the BASELINE
                                            owning one the node-death dispatcher follows */
#include "core/html/declarative_shadow.h"   /* HTML §13.2.6.4.4's template start tag steps */
#include "core/html/event_handler_attribute.h"   /* §8.1.8.1's attribute change steps for a parsed element */
#include "core/html/html_script.h"       /* HTML §4.12.1.1's pair: `already started`, which §13.4's Inert mode sets */
#include "core/html/media_element.h"     /* §4.8.11 — state on the wrapper, and no cloning steps at all */
#include "core/html/nonce_attribute.h"   /* §2.5.6's pair, over every HTML element and not one tag */
#include <lexbor/core/avl.h>   /* the node->node map: a pointer map with no structure to invent */
#include <lexbor/dom/dom.h>
#include <lexbor/dom/capture.h>   /* lexbor's mutators record their writes through this file */
#include "solver/bookkeeping.h"   /* what a switch walks, in dev builds */

typedef struct DomUndo {
    /* kind 0 covers a content attribute on an element, whose bytes live in the Lexbor tree. Its concolic value
       lives on the Attr (core/dom/attr.h), so the heap delta restores it with whichever node an entry puts back.
       AN ATTRIBUTE ENTRY NAMES THE ATTRIBUTE THE WAY §4.9 DOES: (ns, name) is (namespace, LOCAL name), which is
       the identity every namespace-aware algorithm is keyed on, and `prefix` is what a restore needs to rebuild
       the qualified name when it has to CREATE the attribute again. Keyed on the qualified name instead, a
       revert of `xlink:href` could only write a qualified name back — producing a SECOND attribute in the null
       namespace wearing that name, which is not the attribute the baseline had. `ns`/`prefix` are NULL for the
       null namespace. */
    int kind; lxb_dom_element_t *el; char *ns; char *prefix; char *name;
    lxb_char_t *old; size_t old_len; int had;                 /* kind 0: baseline attr VALUE */
    /* kind 0: THE ATTRIBUTE NODE ITSELF, and where in the list it sat. §9.4.7's "remove an attribute" clears
       the attribute's element and NOTHING ELSE — the node survives, and `removeAttributeNode` returns it — so a
       restore RE-ATTACHES THE SAME NODE rather than building a replacement out of (ns, prefix, local, value).
       Rebuilt, `el.getAttributeNode("x")` held across a context switch would come back a different object, and
       `attributes[0] === attributes[0]` would stop holding across a park. `attr_next` is the attribute it sat
       BEFORE at capture time, which is what puts it back at the index the page read it from; a reverse-order
       restore always finds that successor attached, because an attribute removed EARLIER cannot be the
       successor recorded later. */
    lxb_dom_attr_t *attr, *attr_next;
    lxb_char_t *cur; size_t cur_len; int cur_had;             /* kind 0: flow's attr VALUE (valid while parked) */
    lxb_dom_attr_t *cur_attr, *cur_attr_next;                 /* kind 0: the NODE serving it while parked */
    lxb_dom_node_t *node, *parent, *next;                     /* kind 1/2: the node + its position */
    int detached;                                             /* kind 1: currently detached (unapplied) */
    /* kind 2: a node the BASELINE had and this flow REMOVED. The mirror of kind 1 in every direction: revert
       and unapply put it back, apply takes it away again. innerHTML= is what needs it — it REPLACES the
       children, and without a removal capture the old subtree would survive into the new markup and leak
       across a context switch into a sibling flow that never removed it. */
    int reinserted;                                           /* kind 2: currently back in the tree (unapplied) */
    /* kind 1/2: a link or removal whose subtree's name-index upkeep is carried by kind-9 entries (recorded after
       the link, before the removal), so its unlink and re-link walk no index (dom_cow_name_index_apart). */
    int index_apart;
    /* kind 9: an element whose id and name values left (`sign` -1) or joined (+1) `index_doc`'s name index while
       linked in its tree; unapply applies the opposite sign and apply the recorded one. Ordered against its kind 1
       or 2 entry so both directions run with the element linked. */
    lxb_dom_document_t *index_doc;
    int sign;
    /* kind 6: an ATTRIBUTE this flow created — kind 4's twin, and a separate kind because both halves of what
       a creation entry does differ. "Is it still reachable?" is `owner != NULL` for an attribute and not
       `dom_is_attached` (an Attr's parent is always null, so kind 4's test would call an attribute sitting in
       an element's list unattached and free it out from under that list), and the free is the Attr
       destructor rather than a deep tree walk. The node it names is `node`, reached as an attribute. */
    /* kind 5: a whole DOCUMENT this flow created (§4.5.1's createHTMLDocument / createDocument). Its own field
       rather than `node` reused, because what has to be destroyed is the lxb_html_document_t and not the node
       at its root — a different destructor, over a different allocation, and a type pun through the node would
       compile and free the wrong thing. */
    lxb_html_document_t *doc;
    /* kind 8: a node's NODE DOCUMENT. DOM §4.5's adopt writes it for every shadow-including inclusive
       descendant of the node being adopted, and nothing captured it: a flow that adopted a subtree moved those
       nodes into another document for EVERY flow, so a sibling arm that never adopted read `node.ownerDocument`
       as the adopting arm's answer, and `createElement` on it built into the wrong tree.
       TWO FIELDS AND NOT `doc` REUSED, for kind 5's stated reason one step further: kind 5 owns an
       lxb_html_document_t it must DESTROY, this one holds two lxb_dom_document_t it must never destroy — it
       only points a node back at one — and a type pun between them would compile and free a document the page
       is still using. */
    lxb_dom_document_t *doc_old, *doc_cur;
    /* WHICH OF THE PAGE'S OWN LINES WROTE THIS ENTRY — quickjs's JS_RunningSiteHash, recorded here and not
       merely counted, because a flow that is PARKED has to be able to say which sites it executed and the only
       thing that travels with it is its delta. A switch-out detaches the head (dom_buf_take) and a fork freezes
       it into a shared segment, so an entry is the one place a site name can sit and still be there when the
       flow comes back; a scalar held beside the running flow would have to be carried by every take, every
       load and every fork, and CLAUDE.md §EVERY-TERM-IS-CARRIED-BY-A-FORK says a value a fork does not carry is
       a way for a flow to change its identity by branching.
       TWO FIELDS AND NOT A RESERVED HASH, which is the whole of why `sited` exists. JS_RunningSiteHash answers
       two questions on purpose — whether a page frame was standing, and which site — and the unsited population
       (this engine's own C acting inside a slice) is LARGE. Seating it on some reserved value would put it on a
       value a real site can also fold to, and this tree has already shipped a hash that mapped a whole
       population onto one slot while every instrument read green. */
    int sited; uint64_t site;
} DomUndo;

static DomUndo *g_dom_undo = NULL;
static int g_dom_undo_n = 0, g_dom_undo_cap = 0;
int g_dom_capture = 0;
static JSContext *g_cow_ctx = NULL;   /* the context the change hooks run in (set at init) */
static bool dom_node_is_flows(const lxb_dom_node_t *n);
static lxb_dom_node_t *dom_root_of(lxb_dom_node_t *n);

/* THE KEYED KINDS: an entry over a value whose whole state its unapply snapshots and its restore puts back —
   kind 0 over (element, namespace, local name), kind 3 and kind 7 over a node's bytes, kind 8 over a node's node
   document. The first entry a head holds for a key records the baseline, so a later one for the same key
   restores nothing the first does not; the head holds one entry per key, as cow.c holds one per slot, and grows
   with the shared state a flow touched rather than with the number of its writes. */
enum { DOM_KEYED_ATTR, DOM_KEYED_TEXT, DOM_KEYED_ATTR_NODE, DOM_KEYED_NODE_DOC, DOM_KEYED_N };
_Static_assert(DOM_KEYED_N == DOM_COW_KEYED_CLASSES, "dom_cow.h's keyed census has a row per key class");
static int dom_keyed_of(int kind)
{
    return kind == 0 ? DOM_KEYED_ATTR : kind == 3 ? DOM_KEYED_TEXT : kind == 7 ? DOM_KEYED_ATTR_NODE
         : kind == 8 ? DOM_KEYED_NODE_DOC : -1;
}

/* Each ask of a keyed producer with capture on takes one arm: the key is the running flow's own (born after its
   last fork, so no other flow reads it), the head already holds the key, or an entry is pushed (counted at
   dom_undo_push). Lifetime counts per key class, read by dom_cow_keyed_stats; an ask is counted with its arm. */
static long g_dom_keyed_asks[DOM_KEYED_N], g_dom_keyed_own[DOM_KEYED_N], g_dom_keyed_held[DOM_KEYED_N],
            g_dom_keyed_pushed[DOM_KEYED_N];
#define DOM_KEYED_ARM(k, arm) do { \
    g_dom_keyed_asks[k]++; (arm)[k]++; \
    DCHECK(g_dom_keyed_asks[k] == g_dom_keyed_own[k] + g_dom_keyed_held[k] + g_dom_keyed_pushed[k], \
           "a keyed DOM capture ask took no arm or two — own, held and pushed partition the asks"); \
} while (0)

/* Which keys the attached head holds, as the index of the entry holding each. A derived cache of the head: reset
   when the head is taken, loaded, unapplied or frozen, and rebuilt by dom_flow_rebuild from the head dom_apply
   replayed. While it is not valid nothing is held, which costs entries and never isolation. A slot is live when
   its epoch is the current one, so a reset is O(1). */
typedef struct { uint64_t epoch; int idx; } DomHeldSlot;
static DomHeldSlot *g_dom_held;
static size_t g_dom_held_cap, g_dom_held_n;   /* cap a power of two, 0 before the first key */
static uint64_t g_dom_held_epoch = 1;
static bool g_dom_held_valid = true;          /* the head starts empty, and so does the index */

static void dom_held_reset(bool valid)
{
    g_dom_held_epoch++;
    g_dom_held_n = 0;
    g_dom_held_valid = valid;
}

static uint64_t dom_held_hash(int kind, const void *p, const char *ns, const char *local)
{
    uint64_t h = ((uint64_t)(uintptr_t)p ^ (uint64_t)kind) * 0x9E3779B97F4A7C15ull;

    if (kind == 0) {
        for (const char *s = ns; s && *s; s++) h = (h ^ (unsigned char)*s) * 1099511628211ull;
        h = (h ^ 0xff) * 1099511628211ull;
        for (const char *s = local; *s; s++) h = (h ^ (unsigned char)*s) * 1099511628211ull;
    }
    return h ^ (h >> 29);
}

static bool dom_held_same(const DomUndo *u, int kind, const void *p, const char *ns, const char *local)
{
    if (u->kind != kind) return false;
    if (kind != 0) return u->node == p;
    return u->el == p && (u->ns == NULL ? ns == NULL : ns != NULL && strcmp(u->ns, ns) == 0) &&
           strcmp(u->name, local) == 0;
}

/* The index of the head entry holding the key (`p` is the element for kind 0 and the node otherwise), or -1. */
static int dom_held_find(int kind, const void *p, const char *ns, const char *local)
{
    size_t mask, i;

    if (!g_dom_held_valid || g_dom_held_cap == 0) return -1;
    mask = g_dom_held_cap - 1;
    for (i = (size_t)dom_held_hash(kind, p, ns, local) & mask; g_dom_held[i].epoch == g_dom_held_epoch;
         i = (i + 1) & mask) {
        int k = g_dom_held[i].idx;

        DCHECKF(k >= 0 && k < g_dom_undo_n,
                "the held-key index names entry %d of a head of %d — the head changed without a reset, so a key "
                "it reports held may be one no entry of this head restores", k, g_dom_undo_n);
        if (dom_held_same(&g_dom_undo[k], kind, p, ns, local)) return k;
    }
    return -1;
}

static void dom_held_put(DomHeldSlot *tab, size_t cap, int kind, const void *p, const char *ns, const char *local,
                         int k)
{
    size_t i;

    for (i = (size_t)dom_held_hash(kind, p, ns, local) & (cap - 1); tab[i].epoch == g_dom_held_epoch;
         i = (i + 1) & (cap - 1)) ;
    tab[i].epoch = g_dom_held_epoch;
    tab[i].idx = k;
}

static const void *dom_held_key_of(const DomUndo *u) { return u->kind == 0 ? (const void *)u->el : u->node; }

/* Record that head entry `k` holds its key, unless an earlier entry does. The table grows through the allocator that can sell a flow; a sale
   frees other flows' heads and segments and never this head, which is all the index describes. */
static void dom_held_add(int k)
{
    const DomUndo *u = &g_dom_undo[k];

    DCHECK(dom_keyed_of(u->kind) >= 0, "a head entry of an unkeyed kind was offered to the held-key index");
    if (!g_dom_held_valid) return;
    if (dom_held_find(u->kind, dom_held_key_of(u), u->ns, u->name) >= 0) return;   /* the first entry stays */
    if ((g_dom_held_n + 1) * 2 > g_dom_held_cap) {
        size_t cap = g_dom_held_cap ? g_dom_held_cap : 64;
        DomHeldSlot *tab;

        while ((g_dom_held_n + 1) * 2 > cap) cap *= 2;
        tab = reclaim_calloc(cap, sizeof *tab);
        CHECK(tab != NULL, "dom-cow-oom: the held-key index could not grow");
        for (size_t i = 0; i < g_dom_held_cap; i++)
            if (g_dom_held[i].epoch == g_dom_held_epoch) {
                const DomUndo *v = &g_dom_undo[g_dom_held[i].idx];

                dom_held_put(tab, cap, v->kind, dom_held_key_of(v), v->ns, v->name, g_dom_held[i].idx);
            }
        free(g_dom_held);
        g_dom_held = tab;
        g_dom_held_cap = cap;
    }
    dom_held_put(g_dom_held, g_dom_held_cap, u->kind, dom_held_key_of(u), u->ns, u->name, k);
    g_dom_held_n++;
}

/* The DOM half of the persistent-versioned-heap: a mutable HEAD (g_dom_undo) layered over a chain of IMMUTABLE,
   refcounted, structurally-shared base segments (DomSeg), exactly mirroring the JS heap's CowSeg chain. A fork
   (dom_cow_fork) freezes the head into a segment BOTH the running flow and a snapshot-forked sibling reference
   (refcount 2), so a continuation/sibling SHARES the parent's O(N) DOM delta in O(1) instead of copying it. NULL
   until the first fork -> the base-chain walks are no-ops and behaviour is byte-identical to the flat buffer. */
/* `newsites`/`n_newsites`/`digest` are the site-set half — see the census at dom_site_note. `newsites` holds
   the site names FIRST SEEN while this segment was the head, so a name appears in exactly one segment of any
   one chain and the union down the chain is the frozen part of a flow's set with each member stored once.
   `digest` is the accumulated fold over that whole union, cached so a switched-in flow reads its frozen
   identity in O(1) instead of re-folding, and CHECKED against the walk that rebuilds it. An ARRAY and not a
   table, which is why a zero name needs no flag here: there is no empty slot to collide with. */
/* `depth` is the segment's height in its chain, 1 at the bottom, written where the segment is built, so a switch
   finds the common ancestor in what the two chains diverged by (dom_seg_common), never in their depth. */
typedef struct DomSeg { DomUndo *e; int n; int depth; struct DomSeg *base; int refcount;
                        uint64_t *newsites; int n_newsites; uint64_t digest; } DomSeg;
static DomSeg *g_dom_base = NULL;
static uint64_t g_dom_loads;   /* how often another head or base was installed (dom_delta_removed) */

/* THE CHAIN THAT IS CURRENTLY APPLIED TO THE DOCUMENT, and the whole reason a switch is not O(delta).
 *
 * The segments are already immutable, refcounted and structurally SHARED — two flows that forked from a common
 * point hold the same suffix by POINTER — and the swap threw all of that away: it unapplied the outgoing flow's
 * entire chain and applied the incoming flow's entire chain, redoing by hand the part they agree on. For a flow
 * that had appended three hundred nodes that is six hundred node detach/re-attach operations per switch, and
 * the scheduler switches often, so the cost of one scheduling DECISION grew with the size of the document —
 * exactly backwards for an engine whose whole point is interleaving flows over a real page.
 *
 * What is applied is a property of the DOCUMENT, not of any flow, so it is tracked here: everything from
 * `g_dom_installed` downward is live in the tree. A switch moves that pointer to the incoming flow's chain by
 * walking to the two chains' lowest common segment and touching only what lies above it. The shared suffix is
 * never unapplied and never re-applied, because both flows agree about it by construction — a segment is frozen
 * at a fork and immutable after, so any two holders read the same values from it.
 * The HEAD is different and is always swapped: it is mutable and private to one flow. */
static DomSeg *g_dom_installed = NULL;
static void dom_seg_unref(DomSeg *s);
static void dom_note_created_attr(lxb_dom_attr_t *a);   /* fwd: the chokepoint is above the creation records */

/* WHAT THIS FILE IS HOLDING WHEN IT ALLOCATES — the DOM twin of cow.c's capture scope, and the DIFFERENCE is
 * the whole reason it is its own mechanism rather than the same pair of depths.
 *
 * THE HEAP'S GUARD ANSWERS TWO QUESTIONS AND THIS ONE ANSWERS ONLY THE SECOND. cow.c needs `g_swapping`
 * because the heap's capture edge is a HOOK the runtime calls on every property write, so the engine's own
 * apply/unapply — which writes the heap — would be re-captured into the delta it is restoring out of. This
 * file has no such hook: its capture edge is the CHOKEPOINT (dom_cow.h), an explicit call a browser component
 * makes, and dom_unapply_entry / dom_apply_entry reach lexbor and attr_list.c directly and call no
 * producer. That was read out of the callees rather than assumed — `g_dom_capture` is read at ten sites and
 * every one is in this file, attr_list.c and name_intern.c never name dom_cow, and node_finalizer is empty —
 * so a swap scope here would be a guard with nothing to guard, and dom_cow_fork's `g_dom_capture = 0` round
 * trip, which admitted as much in its own comment ("defensive symmetry"), is DELETED rather than mirrored. It
 * was the fallback shape: a re-capture it would have silently DROPPED now aborts at dom_undo_push.
 *
 * WHAT IS LEFT IS THE ONE FACT ONLY A CAPTURE CAN STATE: this file is holding a RAW POINTER INTO THE DOCUMENT
 * — an element, an attribute node, an `lxb_dom_attr_value` byte pointer, a parent/next link — across an
 * allocation that can SELL A FLOW (solver/reclaim.h). The ten entry producers do it, and so do the two copies
 * that produce no entry (dupn's identity copy, attr_old_value's §9.4.6 old value), which is why the scope is
 * defined over the READ and not over the delta: excluding the two that only copy would make them the sites the
 * proof below does not cover, which is the hand-picked list exactly.
 *
 * THE SALE CANNOT INVALIDATE THAT READ, AND THAT IS TWO FACTS, EACH ALREADY A CONSTRUCTION:
 *   - it never touches the RUNNING flow's document state. engine_reclaim_tail sells flow_worst(flow_running())
 *     and asserts the flow it picked is not the running one, and a sold flow's created nodes were detached at
 *     its switch-out — so every node the sale destroys is one per-flow isolation guarantees the running flow
 *     cannot reach, and a node BOTH of them can reach lives in a segment with a second reference.
 *   - it cannot move the APPLIED CHAIN. `g_dom_installed` is the running flow's own `g_dom_base` (dom_apply
 *     installs it, dom_unapply asserts it); every flow holds ONE counted reference on its base and every
 *     segment holds one on ITS base — dom_cow_fork hands out refcount 2, one for the running flow and one for
 *     the sibling, and moves the running flow's old-base ref into `seg->base` (over an empty head the sibling refs
 *     that base) — so a segment the running flow stands on has refcount >= 2 once another chain reaches it, and
 *     dom_base_release's dying prefix stops at the first segment whose refcount is not 1. dom_install_chain is
 *     therefore unreachable from inside a sale.
 * The second is a proof about refcounts, which is exactly the kind of statement that stops being true without
 * anyone noticing, so it is held by the DCHECK at dom_install_chain rather than restated at twelve read sites.
 * AND IT IS THE DEREFERENCE THAT IS AT STAKE, NOT ONLY THE POINTER, which is what makes reordering these sites
 * buy nothing: dom_attr_capture resolves the attribute and its value bytes BEFORE it allocates and then
 * memcpy's out of them AFTER, and lxb_dom_capture_character_data takes the length before and the bytes after — so the
 * allocation stands between the read and the use in every one of them by construction. The consequence here is
 * worse than the heap's wrong value: a dying segment DESTROYS the nodes its entries created
 * (dom_release_created_all), so a read that spans a chain move can copy out of freed tree, and the entry it
 * writes names tree the next swap re-attaches.
 *
 * A DEPTH, AND IT MAY NOT NEST. cow.c's scopes nest because a swap legitimately runs inside a capture there;
 * here a producer reached from inside another producer could only be the SALE re-entering this file, and that
 * is not a hazard to argue away: dom_undo_push hands `g_dom_undo` to reclaim_realloc, so a nested push that
 * grows the log first leaves the outer retry holding the pointer the nested one freed, and publishing the
 * outer's stale capacity over it writes past the end of the array it just built. Asserted at the OPEN, which
 * is the origin; the depth is what makes the balance checkable at the close. */
static int g_dom_capturing;

/* A layout job's memo (core/layout/layout_job.h) is computed from the document; a write made while a job's
   activation holds the thread would leave answers it already served computed from a tree that is gone.
   Layout writes nothing, so a write here is a component calling a mutator from inside layout. A macro, so
   the crash names the write entry. */
#define DOM_WRITE_CHECK() \
    DCHECK(!layout_job_holds_thread(), \
           "a DOM write was made while a layout job's activation holds the thread — layout reads the tree " \
           "and the cascade and writes neither, and the job's memo is valid only while neither moves; find " \
           "the mutator called from inside layout and take it out of the walk")
/* …and of one that may move any style, where `n`, the node whose child list or data is written, is in a document that is shown. */
#define DOM_WRITE_OUTSIDE_LAYOUT(n) do { \
    DOM_WRITE_CHECK(); \
    css_cascade_tree_written(n); \
} while (0)

/* …and of one of a node's children, which is weighed (core/css/child_change.h); one of a node no parent holds moves none. */
static void dom_child_written(lxb_dom_node_t *parent, lxb_dom_node_t *node)
{
    if (parent != NULL) child_change_written(parent, node);
}

static void dom_capture_begin(void) {
    DCHECK(g_dom_capturing == 0,
           "a DOM capture opened inside another one — the only thing that can run between this file's read of "
           "the document and the copy it makes of it is the allocator selling a flow, so this is the sale "
           "re-entering this file, and the nested push grows g_dom_undo and leaves the outer reclaim_realloc "
           "retrying on the pointer the nested one freed");
    g_dom_capturing++;
}
static void dom_capture_end(void) {
    DCHECK(g_dom_capturing > 0,
           "a DOM capture scope was closed that was never opened — from here on this file's reads of the "
           "document are invisible to dom_install_chain's check, so a chain move under one records freed tree "
           "in an entry that every later swap replays");
    g_dom_capturing--;
}

void dom_cow_set_ctx(JSContext *ctx) { g_cow_ctx = ctx; }

/* The character-data hook runs in the runtime dom_cow_set_ctx names; a host that registers the hook without
   naming one would run no replace-data steps and say nothing. */
#define CDATA_HOOK_NO_CTX \
    "a character-data write reached DOM §4.10 replace data's hook with no context: dom_cow_set_ctx names the " \
    "runtime it runs in, and a host that registers the hook without it queues no characterData record"

static void (*g_attr_hook)(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                           const char *old_val, size_t old_len, const char *val, size_t val_len);
void dom_cow_set_attr_hook(void (*fn)(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                                      const char *old_val, size_t old_len, const char *val, size_t val_len))
{
    g_attr_hook = fn;
}

/* §9.4.6's OLD VALUE, copied out before the write replaces it. The change steps run AFTER the value is stored
   (step 2 sets it, step 3 handles the change), so the element no longer holds the old one by the time they run
   and it has to be carried across. NULL when the attribute was absent, which is the null `oldValue` a page's
   attributeChangedCallback branches on. The caller frees. */
static char *attr_old_value(lxb_dom_element_t *el, const char *ns, const char *local, size_t *len)
{
    lxb_dom_attr_t *a = dom_attr_get_ns(el, ns, local);
    const lxb_char_t *v;
    size_t vl = 0;
    char *copy;

    *len = 0;
    if (!a) return NULL;
    v = lxb_dom_attr_value(a, &vl);
    if (!v) return NULL;
    /* `v` POINTS INTO THE TREE and is held across an allocation that can sell a flow — the same read the
       producers hold, made by the one function here that copies without writing an entry. */
    dom_capture_begin();
    copy = reclaim_malloc(vl + 1);
    CHECK(copy != NULL, "dom-cow-oom: §9.4.6's old attribute value could not be copied — the change steps run "
                        "after the write and the element no longer holds it");
    memcpy(copy, v, vl);
    copy[vl] = 0;
    dom_capture_end();
    *len = vl;
    return copy;
}

static void (*g_cdata_hook)(JSContext *ctx, lxb_dom_node_t *node, const char *old, size_t old_len);
void dom_cow_set_cdata_hook(void (*fn)(JSContext *ctx, lxb_dom_node_t *node, const char *old, size_t old_len))
{ g_cdata_hook = fn; }

/* THE DELTA'S TWO ATTRIBUTE PRIMITIVES, over the identity an entry holds. Both go through §4.9's attribute-list
   algorithms rather than lexbor's qualified-name shortcuts, which is the whole point of storing the identity:
   a restore puts the attribute back where it was, in the namespace it was in. */
static void attr_put(const DomUndo *u, lxb_dom_attr_t *a, lxb_dom_attr_t *before,
                     const lxb_char_t *val, size_t len) {
    DCHECK(a != NULL, "an attribute delta says this identity was PRESENT and names no attribute node to put "
                      "back — presence is recorded with the node that served it, so the two cannot disagree");
    if (!a->owner) {
        /* (namespace, local name) is §4.9's UNIQUENESS key on the list, so whatever is serving this identity
           now has to come out before the restored node goes in. `setAttributeNode` is what makes that a real
           case rather than a defensive one: it REPLACES an attribute with a different Attr object at the same
           identity, and the baseline's node is the one this entry has to put back. */
        lxb_dom_attr_t *occupant = dom_attr_get_ns(u->el, u->ns, u->name);
        if (occupant) dom_attr_detach(occupant);
        dom_attr_attach(u->el, a, (before && before->owner == u->el) ? before : NULL);
    }
    dom_attr_set_value(a, (const char *)(val ? val : (const lxb_char_t *)""), len);
}
static void attr_drop(const DomUndo *u) {
    lxb_dom_attr_t *a = dom_attr_get_ns(u->el, u->ns, u->name);
    if (a) dom_attr_detach(a);   /* §9.4.7: the node survives — the delta that CREATED it is what frees it */
}

/* THE LIVE CREATION CLAIMS, INDEXED BY THE ADDRESS THEY CLAIM — the O(1) form of the one question a creation
 * has to ask before it records ownership.
 *
 * A kind-4 entry is an OWNERSHIP CLAIM, and two of them over one address is a second
 * `lxb_dom_node_destroy_deep` of memory the first release already freed. That is why every creation is checked
 * against the claims already standing, and the check WAS A WALK — the running flow's head, then every entry of
 * every segment in its base chain, once per creation. It is a DCHECK, so it is an O(delta) assert sitting
 * inside an O(1) primitive, and for a creation-heavy document the delta IS the creations (one entry each), so
 * a page that builds N nodes pays N²/2 comparisons in the DEV build — which is the build a CPU budget is
 * measured on. A document that builds a hundred thousand elements and gives each of them a shadow root spends
 * its whole budget inside this one assert, and the release build it is compiled out of runs fine, which is the
 * signature of a check that costs more than the thing it guards.
 *
 * SO THE CLAIM IS INDEXED WHERE IT IS MADE AND WHERE IT IS SPENT, and nowhere else has to remember. Made is
 * dom_undo_push — the one line every producer goes through, which is why the capture scope is asserted there
 * too — and spent is dom_release_created, the one place a kind-4 entry's node is nulled. No other operation on
 * a delta brings a claim into existence or ends one: a fork MOVES the head's entries into a segment, a park
 * MOVES the head's array to the flow, and a swap moves neither.
 *
 * WHICH IS WHY IT IS SWITCH-INVARIANT AND NO SWAP TOUCHES IT. A context switch changes which entries are
 * REACHABLE from the running flow (dom_buf_take/dom_buf_load hand the head over, dom_install_chain moves the
 * applied chain) and creates and spends nothing — so an index over EVERY live claim needs no patching at a
 * switch and has no way to drift out of step with one. It is deliberately NOT delta state: a per-flow set
 * carried in the delta would have to be applied, unapplied, forked and parked alongside it, and a malloc'd
 * side structure whose head is reverted by pointer at a switch is exactly the shape that leaves its contents
 * reachable from nothing. Nothing here is captured, so a flow-private creation is as invisible to the delta as
 * it was — the index records the ENTRY, and an entry only exists where one was already going to be written.
 *
 * AND THE QUESTION IT ANSWERS IS STRICTLY STRONGER THAN THE WALK'S, which is the point rather than a side
 * effect. The walk saw the RUNNING flow's chain only, so it answered "no claim" for one parked in another
 * flow's delta — and that is precisely the shape of the second way to reach the assert it serves: an arena
 * address recycled under an unspent claim is a document destroyed while some OTHER delta still named a node
 * inside it, and that delta is a parked one every time the running flow is the one creating. The index holds
 * every live claim there is, so it fires where the walk was silent, and what it names then is a delta that
 * will `destroy_deep` an address the allocator has already handed to somebody else.
 *
 * PLAIN calloc/free AND NOT reclaim_malloc, for re-entrancy and not for taste. A reclaim allocation SELLS A
 * FLOW; a sale releases DOM segments; dom_release_created is where a released segment spends its claims — so
 * an ask from inside this table's own rehash would mutate the table that rehash is standing on, through the
 * pointer it is copying out of. A direct call to the C library cannot ask, so it cannot re-enter. The cost of
 * that choice is that a dev build meets a real memory wall here instead of paging its tail out, which is the
 * right trade for one pointer per node a delta owns, in a structure that vanishes with the assert it serves. */
#if APICLIENT_DEV
/* A slot is NULL when it has never been used and DOM_CLAIM_SPENT when a claim that lived there was spent —
   the two cannot be one value, because a probe stops at the first NULL and a spent slot must not end a probe
   that was placed past it. */
#define DOM_CLAIM_SPENT ((const lxb_dom_node_t *)(uintptr_t)1)
static const lxb_dom_node_t **g_dom_claim;
static size_t g_dom_claim_cap;    /* a power of two, 0 before the first claim */
static size_t g_dom_claim_live;   /* claims standing */
static size_t g_dom_claim_used;   /* claims standing + spent slots — what the probe actually walks */
static unsigned g_dom_claim_bits;

/* The multiplicative ("Fibonacci") hash over the ADDRESS, taking the TOP `bits` of the product: a node comes
   out of an arena, so consecutive nodes differ by a fixed stride in the LOW bits, which a mask alone would
   turn into a run of collisions — the multiply is what carries that stride up into the bits the mask keeps. */
static size_t dom_claim_hash(const lxb_dom_node_t *n, unsigned bits)
{
    uint64_t h = (uint64_t)(uintptr_t)n * 0x9E3779B97F4A7C15ULL;
    return (size_t)(h >> (64 - bits));
}

/* The slot holding `n`, or NULL when no claim on it is standing. The probe terminates because the table is
   rehashed before it can fill: `used` never reaches `cap`, so a NULL slot always exists to stop at. */
static const lxb_dom_node_t **dom_claim_find(const lxb_dom_node_t *n)
{
    size_t mask, i;

    if (g_dom_claim_cap == 0)
        return NULL;
    mask = g_dom_claim_cap - 1;
    for (i = dom_claim_hash(n, g_dom_claim_bits) & mask; ; i = (i + 1) & mask) {
        const lxb_dom_node_t *k = g_dom_claim[i];
        if (k == NULL) return NULL;
        if (k == n) return &g_dom_claim[i];
    }
}

/* Rebuild the table. It GROWS only when the STANDING claims are what filled it; a table full of spent slots is
   rebuilt at the same size, so a run that creates and discards forever does not climb. */
static void dom_claim_rehash(void)
{
    unsigned bits = g_dom_claim_bits;
    const lxb_dom_node_t **tab;
    size_t cap, i;

    if (bits == 0) bits = 9;                                            /* 512 slots for the first claim */
    else if ((g_dom_claim_live + 1) * 4 > ((size_t)1 << bits) * 3) bits++;
    cap = (size_t)1 << bits;
    tab = reclaim_calloc(cap, sizeof *tab);
    CHECK(tab != NULL, "dom-cow-oom: the DOM creation-claim index could not be grown — the assert that keeps "
                       "one node from being claimed twice, and so destroyed twice, cannot be answered");
    for (i = 0; i < g_dom_claim_cap; i++) {
        const lxb_dom_node_t *k = g_dom_claim[i];
        size_t j;
        if (k == NULL || k == DOM_CLAIM_SPENT) continue;
        for (j = dom_claim_hash(k, bits) & (cap - 1); tab[j] != NULL; j = (j + 1) & (cap - 1)) ;
        tab[j] = k;
    }
    free(g_dom_claim);
    g_dom_claim = tab; g_dom_claim_cap = cap; g_dom_claim_bits = bits;
    g_dom_claim_used = g_dom_claim_live;   /* the spent slots are gone with the old table */
}

/* Record that a kind-4 entry now claims `n`. */
static void dom_claim_index_note(const lxb_dom_node_t *n)
{
    size_t mask, i, reuse;

    DCHECK(n != NULL, "a DOM creation claim was indexed for no node — NULL is this table's empty slot, so "
                      "storing one would make every later probe stop at it and report every claim past it as "
                      "absent");
    if ((g_dom_claim_used + 1) * 4 > g_dom_claim_cap * 3)
        dom_claim_rehash();
    mask = g_dom_claim_cap - 1;
    reuse = g_dom_claim_cap;
    for (i = dom_claim_hash(n, g_dom_claim_bits) & mask; ; i = (i + 1) & mask) {
        const lxb_dom_node_t *k = g_dom_claim[i];
        if (k == NULL) break;
        if (k == DOM_CLAIM_SPENT) { if (reuse == g_dom_claim_cap) reuse = i; continue; }
        DCHECK(k != n, "the creation-claim index was asked to record a claim it already holds — dom_undo_push "
                       "is the only writer and dom_cow_note_created asserts against this same index before it "
                       "pushes, so the two disagree and a node is about to be owned by two entries");
    }
    if (reuse != g_dom_claim_cap) { g_dom_claim[reuse] = n; }
    else                          { g_dom_claim[i] = n; g_dom_claim_used++; }
    g_dom_claim_live++;
}

/* The claim on `n` has been spent — its entry is about to be nulled and the node destroyed. */
static void dom_claim_index_forget(const lxb_dom_node_t *n)
{
    const lxb_dom_node_t **slot = dom_claim_find(n);

    DCHECK(slot != NULL, "a DOM creation claim was spent that the index never held — every kind-4 entry is "
                         "indexed by dom_undo_push, so a claim missing here is one written past that push, "
                         "and the index now under-reports: the next creation at this address passes the "
                         "double-ownership assert and the node is destroyed twice");
    *slot = DOM_CLAIM_SPENT;
    g_dom_claim_live--;
}

static bool dom_claim_holds(const lxb_dom_node_t *n) { return dom_claim_find(n) != NULL; }
#else
/* Release: the index exists only to answer a DCHECK, which is compiled out with it. The query survives as a
   definition because a compiled-out DCHECK still type-checks its condition. */
static void dom_claim_index_note(const lxb_dom_node_t *n) { (void)n; }
static void dom_claim_index_forget(const lxb_dom_node_t *n) { (void)n; }
static bool dom_claim_holds(const lxb_dom_node_t *n) { (void)n; return false; }
#endif

/* The claim as the node carries it, `lxb_dom_node_t.claimed`: the fact a release build reads, set where a kind-4
   entry is pushed or read back and cleared where it is spent or handed to the root it hangs under. Like the index
   it is switch-invariant, since a claim is made and spent by entries, never by a swap. */
static void dom_claim_note(lxb_dom_node_t *n)
{
    DCHECK(!n->claimed, "a node already marked as owned by a creation entry was claimed again — two entries "
                        "destroy it twice at discard");
    dom_claim_index_note(n);
    n->claimed = true;
}

static void dom_claim_forget(lxb_dom_node_t *n)
{
    DCHECK(n->claimed, "a creation claim was spent on a node not marked as claimed — the mark and the entries "
                       "disagree about who owns it");
    dom_claim_index_forget(n);
    n->claimed = false;
}

/* ── WHICH OF THE PAGE'S OWN LINES CHANGED THE DOCUMENT ──────────────────────────────────────────────────────
 *
 * A MEASUREMENT AND NOT A FEATURE. A forced multi-path solver gives one document as many APPEARANCES as it has
 * flows, and a person reading a report wants to know which SURFACES a bundle can render — so something has to
 * say when two of those appearances are the same surface and when they are two. The candidate identity is the
 * SET OF DOM-MUTATING CALL SITES that built a state, for the reason solver/flow.h's orphan locator gives about
 * a function: it is composed of what the BUNDLE determines and the session does not, so the same surface built
 * with different DATA is one name and two surfaces that merely look alike at one viewport stay two. That is a
 * HYPOTHESIS, and this census is what has to be read before anything is built on it — the alphabet it would be
 * drawn over, measured on real documents, against the traffic it would have to key.
 *
 * WHERE IT IS RECORDED, AND WHY IT IS AT THE PUSH RATHER THAN AT THE CHOKEPOINT DOOR. CLAUDE.md
 * §AN-INVARIANT-OVER-A-GATED-OPERATION says to count the ASK where a gate may legitimately decline, so that a
 * component which never asked is not confused with one the gate correctly refused. This file has exactly two
 * gates in front of the push and NEITHER of them can hide a site:
 *   - `g_dom_capture` is the SLICE (solver/engine.c sets it at slice entry and clears it at slice exit), so
 *     every write it declines is HOST TIME — the baseline tree the parse builds, a write between two slices —
 *     and on host time no bytecode frame is standing at all. The declined population is exactly the population
 *     with no site to lose, so counting it here would add a row of zeroes to the unsited count and change
 *     nothing a reader could act on.
 *   - a PARSE'S OWN PRIVATE TREE is declined by dom_cow_parse_declare's root test, and that decline is what
 *     makes this census answer the question it is FOR: `el.innerHTML = "<div>…"` parses into a private tree and
 *     then MOVES it in, so the document sees ONE write at ONE site instead of one per parsed node. Counting the
 *     ask would report a surface built by one assignment as dozens of sites, which is the identity being wrong
 *     in the direction that makes two renderings of one panel look like two panels.
 * So the question this census asks is "which of the page's lines CHANGED THE DOCUMENT", and the push is where
 * that fact exists. What a reader still cannot get from these rows is how much of the tree the parse built
 * without any script — that is `domSegs`/`domSegEntries` beside them, which are not
 * this row's to restate.
 *
 * THE KINDS: all four are LIFETIME COUNTS over the session, raised here and lowered by nothing, so any of them
 * may be differenced across two samples. `domSites` is monotone for a second reason on top of that — a name is
 * inserted once and never retired — which makes it a HIGH-WATER MARK as well as a count, so a plateau in it is
 * not evidence of a ceiling (CLAUDE.md §AND-THE-COUNTER-KIND-NONE-OF-THAT-REACHES) and only its terminal value
 * beside `domWritesSited` says anything.
 * THE IDENTITIES, both asserted below where both halves are in one hand rather than checked at the composer:
 *   domWrites == domWritesSited + domWritesUnsited      (the partition — every push takes exactly one arm)
 *   domSites  <= domWritesSited                         (a name cannot be seen distinctly more often than it
 *                                                        was seen at all)
 * A reader who subtracts the first two rows gets the third; a reader for whom they do not sum is looking at a
 * census that contradicts itself, which is what makes the partition worth emitting rather than a ratio.
 *
 * NO CAP ON THE TABLE. §NO BOUNDS: a distinct-site index that stopped growing would silently truncate the one
 * quantity this census exists to report, and the truncation would read as a small alphabet — the answer that
 * makes the hypothesis look GOOD. It grows through the allocator that asks for a flow back before it fails,
 * which is what the undo log beneath it does and for the same reason.
 * ZERO IS THE EMPTY SLOT AND THE ONE NAME THAT COULD COLLIDE WITH IT IS HELD BESIDE THE TABLE, so no population
 * sits on a reserved value: a locator that genuinely folds to zero is a 2^-64 event and it is recorded as a
 * flag rather than left to read as an empty slot forever. */
static long g_dom_site_writes = 0, g_dom_site_sited = 0, g_dom_site_unsited = 0, g_dom_site_n = 0;
static uint64_t *g_dom_site_tab = NULL;
static size_t g_dom_site_cap = 0;
static int g_dom_site_zero_seen = 0;   /* the one name the empty slot cannot hold */

/* ── AND WHICH SITES ONE FLOW RAN, WHICH IS A DIFFERENT QUESTION FROM WHICH SITES THE RUN RAN ────────────────
 *
 * The four rows above count names over the WHOLE SESSION. A session-wide count is the ALPHABET and cannot be
 * an identity for anything: every flow's sites are merged into one pile, so two flows that rendered two
 * different surfaces and one flow that rendered one are the same number. The identity a rendered surface would
 * be keyed by is the SET of sites THAT FLOW executed, and these rows are that set measured — still not a
 * feature, still a census, and deliberately NOT a count of surfaces (see the ceiling argument at dom_panel_note).
 *
 * WHERE THE SET LIVES, AND WHY IT IS DERIVED RATHER THAN CARRIED. A flow's full DOM delta is its mutable HEAD
 * plus the immutable refcounted BASE CHAIN below it, and both already travel with the flow: dom_buf_take
 * detaches the head at a switch-out, dom_cow_fork freezes it into a segment the sibling SHARES, dom_base_take
 * parks the chain. So the set is a function of state the engine already moves, and this file keeps a LIVE TABLE
 * of it only as a cache that dom_flow_rebuild reconstructs at every dom_apply. Nothing outside this file has to
 * cooperate, which is the point: a fork carries the set BY CONSTRUCTION (the sibling holds the same segment by
 * pointer) rather than because engine.c remembers to copy a field, and CLAUDE.md §EVERY-TERM-IS-CARRIED-BY-A-FORK
 * is satisfied with nothing to forget. A cold-tier park carries nothing at all and needs to: that flow is
 * re-derived from its recipe and the replay re-executes the sites, which rebuilds the set as a side effect of
 * running.
 *
 * THE FOLD IS ORDER-INDEPENDENT AND IDEMPOTENT, AND THOSE ARE TWO SEPARATE OBLIGATIONS. Order-independence is
 * what makes two flows that ran the same sites in different orders one name, and XOR gives it. Idempotence —
 * running one site twice not changing the answer — XOR does NOT give: the second fold would CANCEL the first
 * and the set would silently lose a member. It comes from the membership test below instead, so a name is
 * folded exactly once per flow and the digest is a set hash rather than a parity of the traffic. An OR-fold
 * would be idempotent without a test and is refused for the reason the header refuses a reserved hash: 64 bits
 * saturate after 64 distinct names, after which every flow reads all-ones and every surface is one surface.
 *
 * AND THE RAW SITE HASH IS NOT WHAT IS FOLDED. JS_RunningSiteHash is FNV-1a over (body locator, opcode byte
 * offset), so two sites in ONE body share every input but the last four bytes — the population most likely to
 * appear together in one flow's set is exactly the population whose names are most correlated, and XOR is the
 * one fold correlated values cancel in. dom_site_mix is splitmix64's finalizer, a BIJECTION with full
 * avalanche, so a set hash over it collides at the birthday bound rather than structurally. */
static uint64_t dom_site_mix(uint64_t h)
{
    uint64_t z = h + 0x9E3779B97F4A7C15ULL;
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ULL;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBULL;
    return z ^ (z >> 31);
}

/* THE RUNNING FLOW'S SET — a cache of head-plus-chain and never a second source of truth for it. */
static uint64_t *g_dom_flow_tab = NULL;   /* distinct site names, open-addressed; 0 is the empty slot */
static size_t g_dom_flow_cap = 0;
static long g_dom_flow_n = 0;             /* members, including the zero name if it is one */
static int g_dom_flow_zero = 0;           /* the one name the empty slot cannot hold */
static uint64_t g_dom_flow_digest = 0;    /* XOR of dom_site_mix over exactly those members */
static uint64_t *g_dom_flow_new = NULL;   /* …of those, the ones first seen SINCE THE LAST FREEZE: what the next
                                             fork hands the segment. An ARRAY, so no name is a sentinel in it. */
static int g_dom_flow_new_n = 0, g_dom_flow_new_cap = 0;
/* THE SET IS THE INSTALLED FLOW'S OR IT IS NOTHING. Cleared at dom_unapply and rebuilt at dom_apply, so the
   window between a switch-out and the next switch-in is marked rather than argued about. A sited push cannot
   happen in that window — no page frame is standing between two flows, so JS_RunningSiteHash answers 0 and the
   fold is never reached — and this is the assert that says so at the origin instead of a paragraph. It starts
   VALID because the pre-boot set is genuinely the empty one. */
static int g_dom_flow_valid = 1;
/* DISTINCT SITE SETS ANY FLOW HAS STOOD IN, session-wide. Same table shape and same zero flag as the site index
   above, for the same reason. */
static uint64_t *g_dom_setseen_tab = NULL;
static size_t g_dom_setseen_cap = 0;
static long g_dom_setseen_n = 0;
static int g_dom_setseen_zero = 0;
static long g_dom_site_folds = 0, g_dom_site_repeats = 0;
/* The site names thawed records brought: each was folded in the session that parked it. */
static long g_dom_site_thawed = 0;

static void dom_site_grow(void)
{
    size_t cap = g_dom_site_cap ? g_dom_site_cap * 2 : 256;
    uint64_t *tab = reclaim_calloc(cap, sizeof *tab);
    size_t i;

    CHECK(tab != NULL, "dom-cow-oom: the DOM call-site index could not be grown — the alphabet of sites this "
                       "document renders from is the one quantity this census reports, and a table that "
                       "stopped growing would report a SMALLER alphabet, which is indistinguishable from a "
                       "bundle that renders from few sites");
    long occ = 0;

    for (i = 0; i < g_dom_site_cap; i++) {
        uint64_t k = g_dom_site_tab[i];
        size_t j;
        if (k == 0) continue;
        occ++;
        for (j = (size_t)k & (cap - 1); tab[j] != 0; j = (j + 1) & (cap - 1)) ;
        tab[j] = k;
    }
    /* THE SENTINEL EQUALS THE CONDITION IT STANDS FOR, asserted where both halves are in one hand and paid for
       by a walk that was happening anyway. `0` means EMPTY SLOT here and the one real name that folds to it is
       held in a flag beside the table, so the count and the occupancy can only agree while no population has
       come to sit on the reserved value. They are compared at the one moment the whole table is already being
       read, which is why this costs nothing and is not a sampling. */
    DCHECK(occ + (g_dom_site_zero_seen ? 1 : 0) == g_dom_site_n,
           "the DOM call-site index holds a different number of names than it has counted — either a name was "
           "counted without being stored, or a population has landed on the reserved empty slot and the flag "
           "beside the table is no longer the only thing sitting there");
    free(g_dom_site_tab);
    g_dom_site_tab = tab; g_dom_site_cap = cap;
}

/* ONE NAME INTO ONE OF THE TWO SET TABLES. Shared because they are the same structure asking the same question
   of two populations — the running flow's site names, and the digests of the sets flows have stood in — and a
   second spelling of one table is the shape that drifts. Returns whether the name was NEW. */
static void dom_set_grow(uint64_t **tabp, size_t *capp, long n, int zero_seen)
{
    size_t cap = *capp ? *capp * 2 : 256;
    uint64_t *tab = reclaim_calloc(cap, sizeof *tab);
    size_t i;
    long occ = 0;

    CHECK(tab != NULL, "dom-cow-oom: a DOM site-set index could not be grown — the set of sites a flow ran is "
                       "the candidate identity of the surface it rendered, and a table that stopped growing "
                       "would report a SMALLER set, which reads as two surfaces being one");
    for (i = 0; i < *capp; i++) {
        uint64_t k = (*tabp)[i];
        size_t j;
        if (k == 0) continue;
        occ++;
        for (j = (size_t)k & (cap - 1); tab[j] != 0; j = (j + 1) & (cap - 1)) ;
        tab[j] = k;
    }
    DCHECK(occ + (zero_seen ? 1 : 0) == n,
           "a DOM site-set index holds a different number of names than it has counted — either a name was "
           "counted without being stored, or a population has landed on the reserved empty slot");
    free(*tabp);
    *tabp = tab; *capp = cap;
}

static int dom_set_add(uint64_t **tabp, size_t *capp, long *np, int *zerop, uint64_t k)
{
    size_t i;

    if (k == 0) {                      /* the one name the empty slot cannot hold */
        if (*zerop) return 0;
        *zerop = 1; (*np)++;
        return 1;
    }
    if ((*np + 1) * 2 > (long)*capp) dom_set_grow(tabp, capp, *np, *zerop);
    for (i = (size_t)k & (*capp - 1); (*tabp)[i] != 0; i = (i + 1) & (*capp - 1))
        if ((*tabp)[i] == k) return 0;
    (*tabp)[i] = k; (*np)++;
    return 1;
}

/* ADD ONE SITE TO THE RUNNING FLOW'S SET, folding it into the digest exactly once. `fresh` says whether a new
   name also belongs to the SINCE-THE-LAST-FREEZE list the next fork hands its segment — true while the head is
   being read or written, false while the chain below it is being replayed, because those names are frozen
   already. Returns whether the name was new to this flow. */
static int dom_flow_add(uint64_t h, int fresh)
{
    if (!dom_set_add(&g_dom_flow_tab, &g_dom_flow_cap, &g_dom_flow_n, &g_dom_flow_zero, h))
        return 0;
    g_dom_flow_digest ^= dom_site_mix(h);
    if (fresh) {
        if (g_dom_flow_new_n >= g_dom_flow_new_cap) {
            int nc = g_dom_flow_new_cap ? g_dom_flow_new_cap * 2 : 32;
            uint64_t *n = reclaim_realloc(g_dom_flow_new, (size_t)nc * sizeof *n);
            CHECK(n, "dom-cow-oom: the running flow's new-site list could not be grown — a fork would freeze a "
                     "segment that under-reports which names it introduced, and every flow below it would read "
                     "a set with members missing");
            g_dom_flow_new = n; g_dom_flow_new_cap = nc;
        }
        g_dom_flow_new[g_dom_flow_new_n++] = h;
    }
    return 1;
}

/* THE FOLD OVER A SEGMENT'S OWN NEW NAMES — the derivation the cached `digest` is checked against. */
static uint64_t dom_sites_fold(const uint64_t *a, int n)
{
    uint64_t d = 0;
    int i;
    for (i = 0; i < n; i++) d ^= dom_site_mix(a[i]);
    return d;
}

/* ONE SET THE RUN HAS STOOD IN. Recorded at every FOLD, which is what makes the row a CEILING on the number of
   surfaces rather than a count of them: a flow passes through every PREFIX of its own set on the way to it, so
   a flow that ends at {A,B,C} contributes {A}, {A,B} and {A,B,C}. Naming this row for surfaces would be the
   over-claim the four rows above already refuse to make — what a count of SURFACES needs is a moment at which a
   flow's set has SETTLED, and §NO BOUNDS says no such moment can be decided from the inside, so there is none
   here and the honest quantity is the one that can be measured. */
static void dom_panel_note(uint64_t digest)
{
    dom_set_add(&g_dom_setseen_tab, &g_dom_setseen_cap, &g_dom_setseen_n, &g_dom_setseen_zero, digest);
}

/* THE SITE SET AT A RENDERING OPPORTUNITY — HTML §8.1.7.3 "Processing model"'s in-parallel half, censused so
   that the moment can be JUDGED as a candidate identity for a rendered surface instead of assumed to be one.
   `setseen` above is a CEILING because a flow passes through every PREFIX of its set and no moment inside the
   flow says the set has settled; a rendering opportunity is a moment the STANDARD names, so it is the one
   candidate for that moment which is not a bound anybody chose. These rows are what decide whether it works.
   THE ASK IS COUNTED, NOT THE OUTCOME. §8.1.7.3's in-parallel list has FOUR ways to decline and THREE of them
   are the machine working — no navigable might have one (its step 1), a timer expires before the frame, and
   the host still owes this flow a reply so the clock may not be jumped past it. The fourth is this component's
   own declaration latch, which is why `asks` is raised ABOVE it too: a caller that reached the function asked,
   whatever the component had got round to declaring. A census of grants alone could tell none of those from a
   run whose scheduler never reached that rung, and those take opposite work.
   AND A ZERO `asks` IS ATTRIBUTABLE IN THIS ENGINE, which is what makes that split worth having: rendering_init
   is a row on core/platform.c's UNCONDITIONAL agent-component table, so the hook is installed for every agent
   and a zero here is the scheduler's rung never being REACHED — the zeroth conjunct solver/engine.c's ladder
   names — rather than the component being absent.
   ALL THREE COUNTS ARE LIFETIME COUNTS OF EVENTS over this session, raised here and lowered by nothing, so any
   of them may be differenced across two samples. Deliberately not a gauge of the running flow's own set: that
   number falls at every context switch and is the one row on this line a reader could difference into nonsense.
   NOTHING A FORK HAS TO CARRY. The digest read here is derived from the chain and the head at every dom_apply
   (dom_flow_rebuild), so a sibling reads its parent's set with nothing handed over; these three are session
   totals that belong to no flow, so branching cannot move any of them. */
static long g_dom_ro_asks = 0, g_dom_ro_grants = 0, g_dom_ro_sited = 0;
/* DISTINCT DIGESTS STOOD AT A GRANTED OPPORTUNITY. Same table shape, same helper and same zero flag as the two
   indexes above — a second spelling of one table is the shape that drifts — and the flag is LOAD-BEARING here
   rather than theoretical: a flow that reaches this rung has run out of work, and a flow that has run out of
   work without the page's own code writing the document stands at the EMPTY set, whose digest is exactly 0.
   That is the commonest digest this row will ever see, so a reserved value with a population on it would be the
   defect rather than a hazard. */
static uint64_t *g_dom_ro_tab = NULL;
static size_t g_dom_ro_cap = 0;
static long g_dom_ro_n = 0;
static int g_dom_ro_zero = 0;

void dom_cow_rendering_asked(void) { g_dom_ro_asks++; }

void dom_cow_rendering_granted(void)
{
    uint64_t digest;
    int n;

    /* THE SET IS THE STANDING FLOW'S OR THERE IS NO SURFACE TO NAME. This rung is a step of a dispatched flow
       (solver/engine.c asks it inside flow_step, with the flow's chain installed), so the window dom_unapply
       marks cannot be open here; the whole point of the row is that the digest belongs to the flow that reached
       the opportunity, and a digest taken between two flows would name whoever ran last. */
    DCHECK(g_dom_flow_valid,
           "a rendering opportunity was granted between a switch-out and the next switch-in — the site set "
           "this row is about was taken down with its head, so the digest recorded would belong to no flow. "
           "§8.1.7.3's in-parallel half is asked as a rung of a flow's own step, so either that stopped being "
           "true or a switch is no longer going through dom_apply");
    /* BOTH READS BEFORE ANYTHING ALLOCATES, for dom_site_note's reason one level up: the table grow below asks
       the allocator, an ask can SELL A FLOW, and a sale runs this file's own frees. They are plain integers
       once copied, so nothing below re-reads state a sale could have moved. */
    digest = g_dom_flow_digest;
    n = g_dom_flow_n;
    g_dom_ro_grants++;
    if (n > 0) g_dom_ro_sited++;
    dom_set_add(&g_dom_ro_tab, &g_dom_ro_cap, &g_dom_ro_n, &g_dom_ro_zero, digest);
    /* THE GATE CAN ONLY DECLINE, so a grant with no ask under it is a caller that reached the enqueue without
       going through the top of the algorithm — which is the one thing that would make `asks - grants` stop
       being the declines. */
    DCHECK(g_dom_ro_grants <= g_dom_ro_asks,
           "§8.1.7.3's in-parallel half granted more rendering opportunities than it was asked for — a grant "
           "is reached only through the ask that precedes every one of its four decline arms, so this is a "
           "caller that queued a rendering task without going through rendering_run_opportunity's top");
    DCHECK(g_dom_ro_sited <= g_dom_ro_grants,
           "more rendering opportunities carried a non-empty site set than were granted at all — the two are "
           "raised by the same line and one of them has stopped being fed by it");
    /* THE ROW AGAINST ITS OWN POPULATION, and the `+ 1` is the EMPTY SET rather than slack: a grant whose flow
       has written nothing from the page's own code stands at the empty set, which is ONE digest however many
       grants carry it, and every other digest belongs to a grant whose set was non-empty. So this holds exactly
       and it holds without assuming anything about the fold — a non-empty set whose members happen to XOR to
       zero lands in the zero flag, which is already the one the `+ 1` pays for. A reader who finds this tight
       is reading a run in which every rendering opportunity stood in a set no other one did, which is the
       reading that REFUTES the collapse this row exists to measure. */
    DCHECK(g_dom_ro_n <= g_dom_ro_sited + 1,
           "the census counted more distinct site-set digests at rendering opportunities than there were "
           "opportunities that could have produced a distinct one — every digest but the empty set's comes "
           "from a grant whose flow had a non-empty set, so the table is answering `absent` for a name it "
           "already holds or a grant is being recorded twice");
}

/* WHAT THE RENDERING-OPPORTUNITY CENSUS HOLDS — see the statics above for each number's kind and the three
   identities dom_cow_rendering_granted asserts between them. */
void dom_cow_rendering_stats(long *asks, long *grants, long *sited, long *digests) {
    if (asks)    *asks    = g_dom_ro_asks;
    if (grants)  *grants  = g_dom_ro_grants;
    if (sited)   *sited   = g_dom_ro_sited;
    if (digests) *digests = g_dom_ro_n;
}

/* ONE WRITE'S WORTH OF CENSUS. Called at the END of the push for the reason dom_claim_note is: the table grow
   above asks the allocator, which can SELL A FLOW and so runs this file's own frees, and by here the entry is
   stored and nothing the producer still holds is dereferenced again. */
static void dom_site_note(void)
{
    uint64_t h = 0;
    size_t i;
    int sited;

    DCHECK(g_cow_ctx != NULL,
           "a DOM delta entry was written with no context — a capture happens only inside a slice, and a slice "
           "cannot be open before engine.c has named the runtime through dom_cow_set_ctx, so a NULL here is a "
           "flow running against a runtime this file was never told about");
    g_dom_site_writes++;
    sited = JS_RunningSiteHash(g_cow_ctx, &h);
    if (sited) g_dom_site_sited++;
    else       g_dom_site_unsited++;
    /* ON THE ENTRY BEFORE ANYTHING ALLOCATES, because everything below this line can ask the allocator and an
       ask can SELL A FLOW, which runs this file's own frees. The entry is stored by now (dom_undo_push appends
       and then calls here), and its site is the one fact a PARKED flow has no other way to keep: the head is
       detached at the next switch-out and replayed at the switch-in after it, and dom_flow_rebuild reads this
       field to put the name back into the set. Both fields together, never one: `sited` is the answer to
       whether a page frame was standing at all, and `site` is meaningless without it. */
    DCHECK(g_dom_undo_n > 0,
           "the DOM call-site census ran with no entry behind it — this is called at the END of the push, after "
           "the entry is stored, so an empty head here means the ordering that lets it name that entry is gone");
    g_dom_undo[g_dom_undo_n - 1].sited = sited;
    g_dom_undo[g_dom_undo_n - 1].site  = sited ? h : 0;
    /* THE PARTITION, ASSERTED WHERE BOTH HALVES ARE IN ONE HAND rather than re-derived at the composer: every
       push takes exactly one arm, so a total that stops summing is a third arm somebody added without a row. */
    DCHECK(g_dom_site_writes == g_dom_site_sited + g_dom_site_unsited,
           "the DOM call-site census lost a write between its total and its two arms — every push takes exactly "
           "one of them, so a total that does not sum is an arm with no row");
    if (!sited)
        return;
    /* THE SITED WRITE'S OWN PARTITION — was this name NEW to the flow standing here, or one it has already
       executed. It is the same shape as the partition above and answers the question that one cannot: how much
       of the traffic is a flow REACHING somewhere and how much is it going round again, which is exactly what
       an identity keyed on the SET rather than on the count would have to key. */
    DCHECK(g_dom_flow_valid,
           "a sited DOM write landed between a switch-out and the next switch-in — the running flow's site set "
           "was taken down with its head and the name about to be folded belongs to no flow's set. A page frame "
           "cannot be standing there, so this is host time that has learned to look like page time, or a switch "
           "that stopped going through dom_apply");
    if (dom_flow_add(h, 1)) {
        g_dom_site_folds++;
        dom_panel_note(g_dom_flow_digest);
    } else {
        g_dom_site_repeats++;
    }
    DCHECK(g_dom_site_sited == g_dom_site_folds + g_dom_site_repeats,
           "the DOM site-set census lost a sited write between its total and its two arms — a name is either "
           "new to the flow standing here or one it has already run, and a total that does not sum is a third "
           "arm somebody added without a row");
    /* A SET IS RECORDED ONLY WHERE ONE GREW, so the distinct sets seen can never outrun the growths that
       produced them — the ceiling on a row that is itself a ceiling, and the thing that would break first if
       dom_panel_note were ever called from somewhere that is not a fold. */
    DCHECK(g_dom_setseen_n <= g_dom_site_folds,
           "the DOM census counted more distinct site SETS than folds that could have produced one — a set is "
           "recorded only where a name was new to a flow, so a set with no fold under it came from a caller "
           "this identity does not know about");
    if (h == 0) {
        /* The one name the empty slot cannot hold — see the header above. */
        if (g_dom_site_zero_seen)
            return;
        g_dom_site_zero_seen = 1;
        g_dom_site_n++;
    } else {
        if ((g_dom_site_n + 1) * 2 > (long)g_dom_site_cap)
            dom_site_grow();
        for (i = (size_t)h & (g_dom_site_cap - 1); g_dom_site_tab[i] != 0; i = (i + 1) & (g_dom_site_cap - 1))
            if (g_dom_site_tab[i] == h)
                return;
        g_dom_site_tab[i] = h;
        g_dom_site_n++;
    }
    DCHECK(g_dom_site_n <= g_dom_site_sited,
           "the DOM call-site census counted more DISTINCT sites than sited writes — a name is inserted at most "
           "once per write that carried it, so this is the index answering `absent` for a name it already holds");
    /* A name new to the session was, at that same write, new to the flow standing here, or the flow brought it from the
       session that parked it. */
    DCHECK(g_dom_site_n <= g_dom_site_folds + g_dom_site_thawed,
           "the DOM census counted more session-distinct sites than per-flow first executions and thawed names, so "
           "the two indexes have stopped being fed by the same write");
}

static void dom_undo_push(DomUndo u) {
    /* THE ONE LINE EVERY PRODUCER GOES THROUGH, which is why the scope is asserted here and not at each of the
       ten of them: an eleventh entry kind written tomorrow does not get to choose whether it declares the read
       it is standing on, it aborts at its first push. */
    DCHECK(g_dom_capturing > 0,
           "a DOM delta entry was written outside a capture scope — this push's own realloc can SELL A FLOW, "
           "and the entry it is about to store holds raw pointers into the document (an element, an attribute "
           "node, a parent/next link), so nothing would catch the applied chain moving under the read they "
           "came from");
    if (g_dom_undo_n >= g_dom_undo_cap) {
        int nc = g_dom_undo_cap ? g_dom_undo_cap * 2 : 64;
        /* Skipping a DOM capture silently breaks DOM isolation (this flow's DOM write never reverts -> leaks
           into the next flow's baseline -> wrong sinks/taint). OOM is a should-never-happen: CRASH, never skip.
           AND THIS IS THE SITE THAT PROVED THE THIRD ALLOCATOR EXISTS. With the refusal edge in the runtime's
           allocator and in lexbor's, a 2 GB wall run died HERE, with 9457 flows live and not one of them
           paged, because this log is grown by a direct call to the C library and so had nothing to ask. It
           asks now (solver/reclaim.h) and the CHECK stays: the edge makes the failure recoverable, and the
           CHECK is still the answer when the engine has no flow left to sell.
           THE RECLAIM RUNS THIS FILE'S OWN CODE — selling a flow frees DOM segments and destroys the nodes
           they created — so the one-deep latch inside JS_ReclaimMemory is load-bearing here rather than
           defensive: the frees it performs allocate at most plainly and cannot ask again from inside the ask.
           `g_dom_undo` is the RUNNING flow's head and the sale never takes the running flow (asserted in
           engine_reclaim_tail), so the buffer this is growing is not one the sale can free. */
        DomUndo *n = reclaim_realloc(g_dom_undo, (size_t)nc * sizeof(DomUndo));
        CHECK(n, "dom-cow-oom: DOM undo-log realloc failed — DOM isolation would be silently corrupted");
        g_dom_undo = n; g_dom_undo_cap = nc;
    }
    g_dom_undo[g_dom_undo_n++] = u;
    /* AFTER THE STORE AND AFTER EVERY ALLOCATION THAT COULD SELL A FLOW. A sale spends claims through
       dom_release_created, so an index write interleaved with the grow above would be a write into a table a
       nested spend is editing; by here the reclaim_realloc has returned.
       THIS USED TO END `and nothing else on this path asks`, WHICH THE LINE BELOW MADE FALSE — rewritten
       rather than deleted, because a reader who re-derives the ordering rule from the sale's own behaviour
       will re-derive that clause and then have no way to place the census. The rule that holds is the one the
       retired clause was an instance of: an allocation that can sell must not stand BETWEEN the claim index's
       read and its write, and the census below stands entirely AFTER that write, so the index is consistent
       before anything can re-enter this file. What the census keeps is a static array of names, which a sale
       cannot reach at all. */
    if (u.kind == 4)
        dom_claim_note(u.node);
    if (dom_keyed_of(u.kind) >= 0) {
        DOM_KEYED_ARM(dom_keyed_of(u.kind), g_dom_keyed_pushed);
        dom_held_add(g_dom_undo_n - 1);
    }
    /* AND WHICH OF THE PAGE'S OWN LINES DID IT — see dom_site_note above for why this is the ASK for that
       question and not merely the outcome of one. LAST ON THIS PATH, because its table grow asks the
       allocator that can sell a flow and nothing after it reads anything a sale can move. */
    dom_site_note();
}
/* Whether (ns, local) is an identity the name index reads and `el` hangs in a tree another flow reads. The index
   then holds the value for that tree, and the tree's root was linked by a captured link whose unapply takes only
   the values its kind-9 entries recorded, so a value written after the link needs an entry of its own. */
static bool dom_attr_is_indexed_for_others(lxb_dom_element_t *el, const char *ns, const char *local) {
    if (ns != NULL || (strcmp(local, "id") != 0 && strcmp(local, "name") != 0)) return false;
    return !dom_node_is_flows(dom_root_of(lxb_dom_interface_node(el)));
}
/* Record (element, namespace, local name)'s BASELINE: the bytes and the Attr node serving them. The node carries
   its own concolic value, which the heap delta restores with it.
   THE PREFIX IS READ OFF THE ATTRIBUTE, NEVER TAKEN FROM THE CALLER. It is only ever consulted by a restore
   that has to CREATE the attribute again, which happens exactly when the baseline HAD one — so the prefix that
   restore must rebuild is that attribute's own, and the caller's is about the attribute it is on its way to
   write. Taken from the caller, `removeAttributeNS(XLINK, "href")` (which has no prefix to pass) reverted to an
   XLink `href` with no prefix at all: the same attribute by §4.9's identity, printing `href` where the page's
   markup said `xlink:href`.
   No entry when the write changes only the running flow's own state: the element, the attribute serving the
   identity and `incoming` (the node a list write places, or NULL) were all born after its last fork, so no other
   flow reads them, and the name index holds the value for no tree another flow reads
   (dom_attr_is_indexed_for_others). Kind 3's capture takes the first test over its node.
   A list write is never held: the node it places may leave another identity whose entry stands later in the
   head, and that entry's unapply puts the node back only if an entry after it has taken the node off this
   element first. */
static void dom_attr_capture(lxb_dom_element_t *el, const char *ns, const char *local,
                             const lxb_dom_attr_t *incoming, const char *now, size_t now_len, bool stated) {
    lxb_dom_attr_t *a = dom_attr_get_ns(el, ns, local);
    size_t vl = 0, pl = 0;
    const lxb_char_t *cur, *prefix;
    DomUndo u;

    /* An attribute write is a style write: `class`, `style` and every presentational attribute reach the cascade (css-cascade-5 §6 "Cascading", including §6.5 "Precedence of
       Non-CSS Presentational Hints") without touching the tree's shape. The layout job's records, cascaded
       values included, are made exclusive with it at the write, ahead of the capture gate, because a write
       performed while capture is off is the same write to the cascade. */
    DOM_WRITE_CHECK();
    cur = a ? lxb_dom_attr_value(a, &vl) : NULL;
    attribute_change_written(el, ns, local, a && !cur ? (const lxb_char_t *)"" : cur, cur ? vl : 0, (const lxb_char_t *)now, now_len,
                             stated && (!a || JS_IsUndefined(attr_value_concolic(a))));
    if (!g_dom_capture) return;
    if (dom_node_is_flows(lxb_dom_interface_node(el)) && (!a || dom_node_is_flows(lxb_dom_interface_node(a))) &&
        (!incoming || dom_node_is_flows(lxb_dom_interface_node(incoming))) &&
        !dom_attr_is_indexed_for_others(el, ns, local)) {
        DOM_KEYED_ARM(DOM_KEYED_ATTR, g_dom_keyed_own);
        return;
    }
    if (!incoming && dom_held_find(0, el, ns, local) >= 0) {
        DOM_KEYED_ARM(DOM_KEYED_ATTR, g_dom_keyed_held);
        return;
    }
    dom_capture_begin();   /* `a`, `cur` and `prefix` are the tree's, held across four allocations that can sell */
    cur = a ? lxb_dom_attr_value(a, &vl) : NULL;
    prefix = a ? dom_attr_prefix(a, &pl) : NULL;
    memset(&u, 0, sizeof u);
    u.kind = 0; u.el = el; u.had = a ? 1 : 0;
    u.attr = a; u.attr_next = a ? a->next : NULL;   /* the node, and the index it sat at */
    u.name = reclaim_strdup(local);
    CHECK(u.name, "dom-cow-oom: attr local-name strdup failed");
    if (ns) { u.ns = reclaim_strdup(ns); CHECK(u.ns, "dom-cow-oom: attr namespace strdup failed"); }
    if (prefix) {
        u.prefix = reclaim_malloc(pl + 1);
        CHECK(u.prefix, "dom-cow-oom: attr prefix copy failed");
        memcpy(u.prefix, prefix, pl); u.prefix[pl] = 0;
    }
    if (cur) { u.old = reclaim_malloc(vl ? vl : 1); CHECK(u.old, "dom-cow-oom: baseline attr snapshot malloc failed — the delta could not restore its baseline"); memcpy(u.old, cur, vl); u.old_len = vl; }
    dom_undo_push(u);
    dom_capture_end();
}

/* §4.9 "get an attribute by name" RESOLVED TO AN IDENTITY: which attribute a qualified name means is a question
   about the element's current attribute list, so it is asked HERE, once, rather than by each caller inventing a
   key that the delta and the readers then have to agree about.
   An element with no such attribute is the setAttribute case — §4.9 step 5 creates one whose local name IS the
   qualified name, in the null namespace — which is exactly the identity this returns.
   OWNED COPIES, not pointers into the tree: lexbor's intern table stores a string with its length beside it and
   NUL-terminates only the short ones, and the delta's key outlives the attribute anyway (a removal frees it and
   the entry still has to name it on revert). No fixed buffer: a name's length is the page's data. */
typedef struct { char *ns; char *prefix; char *local; } AttrIdent;

static char *dupn(const lxb_char_t *s, size_t n) {
    char *p;
    /* `s` IS THE INTERN TABLE'S OWN BYTES — the callers read a namespace, a prefix and a local name off a live
       attribute and hand each one straight here, so the read is held across this allocation exactly as a
       producer's is. One scope at the copy covers every identity read rather than one per caller. */
    dom_capture_begin();
    p = reclaim_malloc(n + 1);
    CHECK(p != NULL, "dom-cow-oom: an attribute identity could not be copied");
    memcpy(p, s, n); p[n] = 0;
    dom_capture_end();
    return p;
}

static void attr_ident_of(lxb_dom_element_t *el, const char *qname, AttrIdent *id) {
    lxb_dom_attr_t *a = dom_attr_get_qname(el, qname);
    const lxb_char_t *s;
    size_t len = 0;

    id->ns = id->prefix = NULL;
    if (!a) { id->local = dupn((const lxb_char_t *)qname, strlen(qname)); return; }
    if ((s = dom_attr_ns(a, &len)) != NULL) id->ns = dupn(s, len);
    if ((s = dom_attr_prefix(a, &len)) != NULL) id->prefix = dupn(s, len);
    s = lxb_dom_attr_local_name(a, &len);
    id->local = dupn(s, len);
}
/* THE SAME IDENTITY READ OFF AN ATTRIBUTE NODE, which is what the node-valued operations are given: they name
   the attribute by object, and every delta entry is over (namespace, local name). */
static void attr_ident_of_node(const lxb_dom_attr_t *a, AttrIdent *id) {
    const lxb_char_t *s;
    size_t len = 0;

    id->ns = id->prefix = NULL;
    if ((s = dom_attr_ns(a, &len)) != NULL) id->ns = dupn(s, len);
    if ((s = dom_attr_prefix(a, &len)) != NULL) id->prefix = dupn(s, len);
    s = lxb_dom_attr_local_name((lxb_dom_attr_t *)a, &len);
    DCHECK(s != NULL, "an attribute carries no local name — §4.9.1 says a local name is a non-empty string");
    id->local = dupn(s, len);
}
static void attr_ident_free(AttrIdent *id) { free(id->ns); free(id->prefix); free(id->local); }

/* THE DETACHED NODE'S VALUE, as a delta entry over the NODE — kind 3's shape (a value in place on a node whose
   identity must survive the write) over an Attr instead of a CharacterData. Pushed by the DETACH, which is the
   moment a shared attribute's value stops being reachable through its element and starts being reachable only
   through the object the page is holding. An attribute born after the running flow's last fork is in no other
   flow's world, so its detach records nothing. */
static void dom_attr_node_value_capture(lxb_dom_attr_t *a) {
    DomUndo u;
    size_t vl = 0;
    const lxb_char_t *v;

    if (!g_dom_capture) return;
    if (dom_node_is_flows(lxb_dom_interface_node(a))) {
        DOM_KEYED_ARM(DOM_KEYED_ATTR_NODE, g_dom_keyed_own);
        return;
    }
    if (dom_held_find(7, lxb_dom_interface_node(a), NULL, NULL) >= 0) {
        DOM_KEYED_ARM(DOM_KEYED_ATTR_NODE, g_dom_keyed_held);
        return;
    }
    memset(&u, 0, sizeof u);
    dom_capture_begin();   /* `v` is the detached attribute's own storage, held across the copy below */
    u.kind = 7; u.node = lxb_dom_interface_node(a);
    v = lxb_dom_attr_value(a, &vl);
    if (v) {
        u.old = reclaim_malloc(vl ? vl : 1);
        CHECK(u.old, "dom-cow-oom: a detached attribute's baseline value could not be snapshotted");
        memcpy(u.old, v, vl); u.old_len = vl;
    }
    u.had = 1;
    dom_undo_push(u);
    dom_capture_end();
}

/* THE DOM-mutation CHOKEPOINT (see dom_cow.h): capture the baseline THEN mutate, so a write cannot bypass the
   per-flow delta. Every browser-component attribute write funnels through here — the capture-before-mutate order
   is guaranteed in ONE place, not re-remembered at each call site.
 *
 * The bytes and the concolic value are one write, onto the attribute the write served (core/dom/attr.h), so no
 * caller can store one without the other. `taint` is JS_UNDEFINED for a concrete write. */
void dom_cow_set_attribute_ns(lxb_dom_element_t *el, const char *ns, const char *prefix, const char *local,
                              const char *val, size_t val_len, JSValueConst taint) {
    size_t old_len = 0;
    char *old = (g_attr_hook && g_cow_ctx) ? attr_old_value(el, ns, local, &old_len) : NULL;

    dom_attr_capture(el, ns, local, NULL, val, val_len, JS_IsUndefined(taint));   /* baseline into the running flow's delta FIRST (no-op if !g_dom_capture) */
    {
        bool created = false;
        lxb_dom_attr_t *a = dom_attr_write(el, ns, prefix, local, val, val_len, &created);
        /* AN ATTRIBUTE A FLOW CREATES IS THE FLOW'S, and the write is the one place that knows it made one. */
        if (created) dom_note_created_attr(a);
        DCHECK(g_cow_ctx != NULL, "an attribute write ran with no context named (dom_cow_set_ctx)");
        attr_value_concolic_set(g_cow_ctx, a, taint);
    }
    /* AFTER the write — §9.4.6 step 2 stores the value and step 3 handles the change, in that order, so a
       page's attributeChangedCallback reading the attribute back sees the value it was told about and
       §4.2.2's slot steps re-derive a slottable's name from the attribute that is now there. It used to fire
       BEFORE, with a comment claiming the standard says so; it does not. */
    if (g_attr_hook && g_cow_ctx) g_attr_hook(g_cow_ctx, el, ns, local, old, old_len, val, val_len);
    free(old);
}
/* Remove an ATTRIBUTE the baseline may own — the fourth thing a flow can change about the tree, and the one
   that had no chokepoint, so a boolean reflection (`el.hidden = false`, `script.async = false`) had no way to
   unset itself without going around the per-flow delta. Same capture-then-mutate order as the setter. */
void dom_cow_remove_attribute_ns(lxb_dom_element_t *el, const char *ns, const char *local) {
    /* §4.9 "remove an attribute by namespace and local name" step 2: the removal — and therefore the change
       steps and the delta entry — happen ONLY when there is an attribute to remove. The guard
       is here rather than in the by-name wrapper because §4.9's key is this one: a qualified name that matches
       nothing still resolves to an identity, and the question "is there one" is only answerable at the key the
       list is unique over. */
    lxb_dom_attr_t *a = dom_attr_get_ns(el, ns, local);
    if (!a) return;
    dom_cow_remove_attribute_node(a);
}
/* §4.9 "REMOVE AN ATTRIBUTE" OVER THE NODE ITSELF, which is what `removeAttributeNode` and `removeNamedItem`
   are defined on: they find the attribute by IDENTITY (a containment test on the list), not by a name. */
void dom_cow_remove_attribute_node(lxb_dom_attr_t *a) {
    lxb_dom_element_t *el;
    AttrIdent id;

    DCHECK(a != NULL, "an attribute-node removal was asked for no attribute");
    el = a->owner;
    if (!el) return;   /* §9.4.7 over an attribute whose element is already null */
    attr_ident_of_node(a, &id);
    dom_attr_capture(el, id.ns, id.local, NULL, NULL, 0, true);
    /* THE DETACHED NODE'S VALUE BECOMES REACHABLE STATE, so it is captured HERE and not at the write that
       changes it. §9.4.7 leaves the removed attribute alive with its value, and a page can write that value
       while it sits detached (`const a = el.removeAttributeNode(x); a.value = "..."`). The node is SHARED —
       another flow's world still has it in the element's list — so the write has to revert; recording the
       baseline at the detach makes every later write to it free, and leaves an attribute the flow CREATED
       (which no other flow can name) with no entry at all, which is the invariant that keeps a delta O(shared
       state touched). */
    dom_attr_detach(a);                                /* §9.4.7: the node survives, detached, value and all */
    dom_attr_node_value_capture(a);
    /* §9.4.7 step 4: handle attribute changes with the attribute's value as the OLD one and NULL as the new,
       AFTER step 2 took it out of the list. The value is still on the detached node, which is what §9.4.7
       leaves alive. */
    if (g_attr_hook && g_cow_ctx) {
        size_t vl = 0;
        const lxb_char_t *v = lxb_dom_attr_value(a, &vl);
        g_attr_hook(g_cow_ctx, el, id.ns, id.local, (const char *)v, v ? vl : 0, NULL, 0);
    }
    attr_ident_free(&id);
}
/* §4.9 "SET AN ATTRIBUTE" STEPS 6 AND 7 — the list write with a NODE the caller supplies, which is what
   `setAttributeNode` and `setNamedItem` do and what no name-keyed setter can express: the page's own Attr
   object has to BE the attribute afterwards, so this cannot go through a create.
   ONE change notification either way — §9.4.8 step 6 reports a REPLACE against the OLD attribute's name and
   namespace with the NEW attribute's value, and the two agree on that identity by construction. */
void dom_cow_put_attribute_node(lxb_dom_element_t *el, lxb_dom_attr_t *a) {
    lxb_dom_attr_t *old;
    AttrIdent id;
    size_t vl = 0;
    const lxb_char_t *v;

    DCHECK(el && a, "an attribute-node write was asked for no element or no attribute");
    DCHECK(a->owner == NULL || a->owner == el,
           "an attribute already on ANOTHER element reached the list write — §4.9's \"set an attribute\" step 2 "
           "throws InUseAttributeError for that, so it never gets here");
    attr_ident_of_node(a, &id);
    old = dom_attr_get_ns(el, id.ns, id.local);
    if (old != a) {
        size_t old_len = 0;
        char *old_val = (g_attr_hook && g_cow_ctx) ? attr_old_value(el, id.ns, id.local, &old_len) : NULL;

        v = lxb_dom_attr_value(a, &vl);
        dom_attr_capture(el, id.ns, id.local, a, v ? (const char *)v : "", v ? vl : 0, JS_IsUndefined(attr_value_concolic(a)));
        if (old) dom_attr_replace(old, a);             /* step 6 — in place, keeping the index */
        else dom_attr_attach(el, a, NULL);             /* step 7 */
        /* §9.4.8 step 6: ONE change notification, reported against the OLD attribute's name and namespace with
           the NEW attribute's value — and after the list write, like every other. */
        if (g_attr_hook && g_cow_ctx)
            g_attr_hook(g_cow_ctx, el, id.ns, id.local, old_val, old_len,
                        (const char *)(v ? v : (const lxb_char_t *)""), vl);
        free(old_val);
        if (old) dom_attr_node_value_capture(old);   /* the displaced node is reachable and now detached */
    }
    attr_ident_free(&id);
}
/* §4.9.2 "create an attribute" — the delta owns what the flow creates, exactly as it owns a created node. */
lxb_dom_attr_t *dom_cow_create_attribute(lxb_dom_document_t *doc, const char *ns, const char *prefix,
                                         const char *local) {
    lxb_dom_attr_t *a = dom_attr_create(doc, ns, prefix, local);
    dom_note_created_attr(a);
    return a;
}
/* §4.9.2 "set an existing attribute value" step 1/4's arm — the attribute's element is NULL. No capture: a
   detached attribute is either one this flow CREATED (which no other flow can name) or one this flow DETACHED
   from an element, and the detach already recorded its baseline value. */
void dom_cow_set_detached_attr_value(lxb_dom_attr_t *a, const char *val, size_t val_len, JSValueConst taint) {
    DCHECK(a != NULL, "a detached attribute value write was asked for no attribute");
    DCHECK(a->owner == NULL, "a detached-attribute write was made to an attribute that is ON an element — its "
                             "value is keyed state there, and the write has to go through the identity");
    DCHECK(g_cow_ctx != NULL, "a detached attribute write ran with no context named (dom_cow_set_ctx)");
    dom_attr_set_value(a, val, val_len);
    attr_value_concolic_set(g_cow_ctx, a, taint);
}


void dom_cow_set_attribute(lxb_dom_element_t *el, const char *name, const char *val, size_t val_len,
                           JSValueConst taint) {
    AttrIdent id;

    attr_ident_of(el, name, &id);
    dom_cow_set_attribute_ns(el, id.ns, id.prefix, id.local, val, val_len, taint);
    attr_ident_free(&id);
}
void dom_cow_remove_attribute(lxb_dom_element_t *el, const char *name) {
    AttrIdent id;

    attr_ident_of(el, name, &id);   /* §4.9 "remove an attribute by name" step 1 — the identity that name means */
    dom_cow_remove_attribute_ns(el, id.ns, id.local);
    attr_ident_free(&id);
}
/* The concolic value of the attribute at this identity (attr_value_concolic), BORROWED, and JS_UNDEFINED when the
   element has no such attribute or its bytes are its value. The by-name read resolves the qualified name as the
   fused write does, so the two cannot name different attributes. */
JSValue dom_cow_attr_taint_ns(lxb_dom_element_t *el, const char *ns, const char *local) {
    lxb_dom_attr_t *a = dom_attr_get_ns(el, ns, local);

    return a ? attr_value_concolic(a) : JS_UNDEFINED;
}
JSValue dom_cow_attr_taint(lxb_dom_element_t *el, const char *name) {
    lxb_dom_attr_t *a = dom_attr_get_qname(el, name);

    return a ? attr_value_concolic(a) : JS_UNDEFINED;
}

/* Depth of a tree link or unlink whose subtree's name-index upkeep is carried per element (kind 9). */
static int g_dom_index_apart;
bool dom_cow_name_index_apart(void) { return g_dom_index_apart > 0; }

/* A kind-9 entry undoes its element's upkeep where the unapply undoes the link that carried it. A link the delta does
   not capture (the subtree root, its parent and the tree's root all the flow's own, dom_link_is_flows) is not
   undone, so its subtree's upkeep is not recorded either: the index keeps describing the tree the unapply leaves. */
static void dom_index_element_push(lxb_dom_document_t *doc, lxb_dom_element_t *el, const lxb_dom_node_t *root,
                                   int sign) {
    DomUndo u;

    DCHECK(root != NULL && root->parent != NULL,
           "a subtree's name-index upkeep was recorded with its root out of every tree — the insert asks after its "
           "link and the removal before its unlink, so the root's own link is what the capture decided");
    if (!g_dom_capture || dom_cow_link_is_flows(root->parent, root)) return;
    memset(&u, 0, sizeof u);
    dom_capture_begin();
    u.kind = 9; u.el = el; u.index_doc = doc; u.sign = sign;
    dom_undo_push(u);
    dom_capture_end();
}

void dom_cow_remove_index_element(lxb_dom_document_t *doc, lxb_dom_element_t *el, const lxb_dom_node_t *root) {
    if (document_name_index_element(doc, el, -1)) dom_index_element_push(doc, el, root, -1);
}

void dom_cow_insert_index_element(lxb_dom_document_t *doc, lxb_dom_element_t *el, const lxb_dom_node_t *root) {
    if (document_name_index_element(doc, el, +1)) dom_index_element_push(doc, el, root, +1);
}

void dom_cow_insert_link(lxb_dom_node_t *parent, lxb_dom_node_t *node, lxb_dom_node_t *ref) {
    DCHECK(parent != NULL && node != NULL && node->parent == NULL,
           "an insert's link was asked for no parent, no node, or a node still in a tree");
    DCHECK(ref == NULL || ref->parent == parent, "an insert's link was given a reference child of another parent");
    g_dom_index_apart++;
    if (ref) lxb_dom_node_insert_before(ref, node);
    else     lxb_dom_node_insert_child(parent, node);
    g_dom_index_apart--;
    DCHECK(node->parent == parent && node->next == ref, "an insert's link did not land where it was aimed");
}

/* DOM §4.2.3 remove step 7's unlink. When the link is the running flow's own (dom_link_is_flows), the delta does
   not capture it, so the node leaves its tree in every world and the root that owned it no longer reaches it:
   standing alone, it takes a creation claim of its own unless it holds one (a node a private parse or a deep clone
   made is owned through its root until it leaves it). */
void dom_cow_remove_detach(lxb_dom_node_t *node) {
    bool own;

    DCHECK(node != NULL && node->parent != NULL, "a removal's unlink was asked for no node or a node with no parent");
    own = g_dom_capture && dom_cow_link_is_flows(node->parent, node);
    g_dom_index_apart++;
    lxb_dom_node_remove(node);
    g_dom_index_apart--;
    if (own && !node->claimed) dom_cow_note_created(node);
}

/* A PRIVATE TREE — the DOM's half of the invariant the heap COW already keeps: a delta captures only SHARED
   baseline state, because state the running flow created cannot be observed by another flow, and capturing it
   would make the delta O(everything the flow built) instead of O(shared state it touched).
   Two callers need it and they need it for opposite directions. The fragment parse builds a detached tree and
   moves nodes OUT of it into the real one — the move is a shared write and goes through the chokepoint, but the
   detach from the parse's own tree, and destroying that tree afterwards, are writes to something nothing else
   has ever seen. cloneNode builds a detached tree by inserting INTO it, node by node.
   THE DECLARATION IS A PARAMETER, not a scope. It was a scope — a `begin`/`end` pair around a global — and that
   was wrong the moment a MACHINE needed it: a clone of the page's subtree parks in the middle of building the
   copy, and a scope held in a global is open while another flow runs and opens its own. Passing the root makes
   the declaration part of the call, so it survives a suspension because there is nothing to survive.
   NO PREDICATE ON THE NODE WOULD DO. "Unparented" is what a detached tree and a subtree REMOVED from the
   document both look like, and the second must never be written raw — another flow's baseline still holds it,
   and that flow's unapply re-inserts what this one changed or freed. So the declared root is checked against
   every live removal entry, which is the difference between the two. */

/* IS THIS NODE ACTUALLY IN ITS PARENT'S CHILD LIST? Not the same question as "does it have a parent pointer",
   which is why this is a function and not `n->parent != NULL`. Lexbor's fragment parse ENDS by pointing its
   detached root's `parent` at the document — `parser->root->parent = &doc->node` — without ever linking it as a
   child, so the root can reach an owner document while being in nobody's tree. A linked child is either the
   first one or has a previous sibling; a node that is neither is unattached however its parent pointer reads. */
static bool dom_is_attached(const lxb_dom_node_t *n) {
    return n->parent && (n->parent->first_child == n || n->prev != NULL);
}

/* Whether the running flow made `n` after its last fork, so no other flow can reach it: the heap's test of an
   object's fork generation, over the stamp lexbor gives every node at creation. */
static bool dom_node_is_flows(const lxb_dom_node_t *n) { return cow_gen_is_running_flows(n->generation); }

/* A node whose link a delta entry captured stops being the running flow's own. An unapply restores that entry
   against the links it recorded, which holds only while every later link of the node is captured as well: a
   node removed from the document and then appended to a fragment of the flow's own would otherwise be
   reinserted into the document while the fragment still lists it. Generation 0 is older than every fork, so
   the stamp is right in every world and only ever widens what is captured. The parent of a captured link stops
   being the flow's own with it: the entry places its node beside a sibling, so every later change of that child
   list has to be undone before the entry is. */
static void dom_node_leave_flows(lxb_dom_node_t *n) { n->generation = 0; }


/* The tree `n` belongs to, following only REAL attachment for the reason above. */
static lxb_dom_node_t *dom_root_of(lxb_dom_node_t *n) {
    while (dom_is_attached(n)) n = n->parent;
    return n;
}

/* Whether a link between `parent` and `node` stays inside a tree the running flow owns: both ends and the root
   `parent` hangs in were born after its last fork. A link into a tree another flow reads (the page's document)
   is captured even between two of the flow's nodes, because the attribute and name-index entries recorded
   around it restore against the linkage their capture saw, which only a captured link reproduces. The climb is
   paid only when both ends are the flow's own. */
static bool dom_link_is_flows(const lxb_dom_node_t *parent, const lxb_dom_node_t *node) {
    return dom_node_is_flows(node) && dom_node_is_flows(parent) &&
           dom_node_is_flows(dom_root_of((lxb_dom_node_t *)(uintptr_t)parent));
}
bool dom_cow_link_is_flows(const lxb_dom_node_t *parent, const lxb_dom_node_t *node) {
    return dom_link_is_flows(parent, node);
}

/* THE TREE A PARSE BUILDS, WHICH IS NOT THE SAME WALK, because a parse builds MORE THAN ONE tree and only one
   of them is reached by child links. HTML §13.2.6.4.4 'The "in head" insertion mode' gives a `<template>` its
   own DocumentFragment for §4.12.3's template contents and tree construction inserts the markup into THAT — so
   `<template><b>x</b></template>` puts `b` in a root whose parent is null, reachable from the document only
   through the host element. A walk that stopped there would call every template's contents a tree of its own,
   and a parse's declared root would match nothing inside one.
   THE STEP THROUGH THE HOST IS core/dom/node.h's `node_template_content_host`, which is that header's round
   trip and not a type test: a shadow root is a DocumentFragment with a host too, and a parse produces none
   (§13.2.6.4.4's declarative conversion runs at the parse BOUNDARY over the finished fragment), so one
   appearing under a parse is a tree that parse never built and must not be climbed out of. */
static lxb_dom_node_t *dom_parse_root_of(lxb_dom_node_t *n) {
    for (;;) {
        lxb_dom_node_t *host;

        while (dom_is_attached(n)) n = n->parent;
        host = node_template_content_host(n);
        if (host == NULL) return n;
        n = host;
    }
}

/* Whether this node is parked in some flow's delta as removed: shared-tree state on loan, not private. The whole
   chain, not just the head: a sibling's base segment holds its removals too. Dev-only. A placement asks it of one
   root for every node it moves, so what it read of the installed delta for that root is not read again. */
static bool dom_delta_removed(lxb_dom_node_t *n) {
    static const lxb_dom_node_t *asked;
    static uint64_t asked_load;
    static int asked_n;

    if (asked != n || asked_load != g_dom_loads || asked_n > g_dom_undo_n) {
        for (DomSeg *s = g_dom_base; s; s = s->base)
            for (int i = 0; i < s->n; i++)
                if (s->e[i].kind == 2 && s->e[i].node == n) return true;
        asked = n; asked_load = g_dom_loads; asked_n = 0;
    }
    for (; asked_n < g_dom_undo_n; asked_n++)
        if (g_dom_undo[asked_n].kind == 2 && g_dom_undo[asked_n].node == n) return true;
    return false;
}

/* The declaration, asserted. Every operation below runs it on the root it was handed, so a caller cannot
   establish privacy once and then drift into a tree that stopped being private. */
static void dom_private_check(lxb_dom_node_t *root) {
    DCHECK(root && !dom_is_attached(root), "a private tree was declared for a node that is in someone's tree");
    /* Lexbor captures a link unless both ends were born after the running flow's last fork, and a private tree's
       destroyer frees it outside any delta, so a declared root the stamp calls shared would have its links
       recorded into a delta that outlives the tree. */
    DCHECK(!g_dom_capture || dom_node_is_flows(root),
           "a private tree was declared for a root born before the running flow's last fork, which the creation "
           "stamp calls shared: find the lexbor create that left lxb_dom_node_t.generation unstamped, or the "
           "caller that holds a private tree across a fork");
    DCHECK(!dom_delta_removed(root),
           "a private tree was declared for a subtree that a flow REMOVED from the document — another flow's "
           "baseline still holds it and that flow's unapply re-inserts it, so writing it raw is invisible to "
           "that flow and destroying it frees live tree");
}

/* Take a node OUT of the private tree. No capture, because nothing shared changes: the node is about to be
 * handed to a capturing insert, and that insert is the write another flow could see.
 *
 * AND THIS IS THE ONE SEAM AT WHICH A PARSE'S NODE BECOMES THE FLOW'S — THE OTHER HALF OF A RULE THAT ONLY
 * WORKS IF BOTH HALVES ARE KEPT. A parse declared PRIVATE records NOTHING: its nodes are owned by the private
 * ROOT (a Document the same operation created, which the delta owns as a kind-5 entry, or a fragment the parse
 * itself destroys), so there is one owner for the whole tree and no per-node claim to make. A node's own claim
 * is made HERE and only here, because leaving the private tree is exactly the moment the root stops being able
 * to free it. The two conventions are not interchangeable and they cannot be MIXED: a parse that records per
 * node AND a placement that records at this seam gives every placed node two kind-4 entries, and
 * dom_release_created destroys through the first and then destroys freed memory through the second. That is
 * what dom_cow_note_created's own assert now refuses. */
void dom_cow_take_private(lxb_dom_node_t *root, lxb_dom_node_t *node) {
    dom_private_check(root);
    DCHECK(node && dom_root_of(node) == root,
           "dom_cow_take_private on a node outside the declared private tree — a detach of shared tree state "
           "must be captured, or the flow that still has it in its baseline re-inserts freed memory on unapply");
    lxb_dom_node_remove(node);
    /* It was reachable only through the private root, which the parse destroys; out of that tree it stands on
       its own, so this is where it becomes a node the FLOW owns. Parsed markup enters the document exactly
       here, which is why the entry belongs at this seam rather than at each caller. */
    dom_cow_note_created(node);
}

/* Insert INTO the private tree — what building a clone is. The child must be nowhere at all: a node that is in
   any tree is one some flow can reach, and moving it here would be a structural change with no delta entry.
   THE DECLARED ROOT IS THE IMMEDIATE TREE and not the whole of what the caller is building: a clone walk that
   descends into a `<template>`'s content fragment re-declares THAT fragment as its root for the length of the
   descent, because the fragment is a root with no parent and its own tree in every walk's terms. HTML
   §13.2.6's members ask a different containment question over the same trees and state it themselves. */
void dom_cow_insert_private(lxb_dom_node_t *root, lxb_dom_node_t *parent, lxb_dom_node_t *child) {
    dom_private_check(root);
    DCHECK(parent && dom_root_of(parent) == root,
           "dom_cow_insert_private into a parent outside the declared private tree");
    DCHECK(child && !dom_is_attached(child),
           "dom_cow_insert_private with a child that is already in a tree — that is a MOVE, which is a "
           "structural change to wherever it came from and needs the capturing chokepoint");
    lxb_dom_node_insert_child(parent, child);
}

/* Is `a` `b` or one of its ancestors — the cycle question the move below asks. Dev-only, and it climbs by
   parent because that is the direction with a bound: the depth already built. */
static bool dom_is_inclusive_ancestor(const lxb_dom_node_t *a, const lxb_dom_node_t *b) {
    for (; b; b = b->parent)
        if (a == b) return true;
    return false;
}

/* MOVE between two private trees — see dom_cow.h for why this is neither of the two above. Both roots are
   checked, and the child is checked against the one it is leaving: a child that is not in `from_root` is a
   node this caller does not own, and moving one of those is a structural change to a tree some flow's baseline
   still holds. Nothing is captured, because nothing shared changes at either end. */
void dom_cow_move_private(lxb_dom_node_t *from_root, lxb_dom_node_t *to_root,
                          lxb_dom_node_t *parent, lxb_dom_node_t *child) {
    dom_private_check(from_root);
    dom_private_check(to_root);
    DCHECK(child && dom_root_of(child) == from_root,
           "dom_cow_move_private with a child outside the private tree it was declared to be leaving");
    DCHECK(parent && dom_root_of(parent) == to_root,
           "dom_cow_move_private into a parent outside the declared destination tree");
    DCHECK(!dom_is_inclusive_ancestor(child, parent),
           "dom_cow_move_private would put a node inside its own descendant — that is a cycle, and every tree "
           "walk in this engine loops on one forever");
    lxb_dom_node_remove(child);
    lxb_dom_node_insert_child(parent, child);
}

/* INSERT BEFORE A SIBLING, inside one private tree — the positional form of dom_cow_insert_private.
 *
 * IT EXISTS BECAUSE POSITION IS THE WHOLE POINT OF THE OPERATION THAT NEEDED IT. HTML §8.6.4 step 1.5.2.5
 * replaces an element with its children IN ITS PLACE, and an append would put them at the END of their new
 * parent — the sanitizer would reorder the page's markup while claiming only to have removed an element, which
 * is a wrong answer that looks like a correct one. Every other private operation happens to be an append
 * because a parse builds in order; this one is not building, it is splicing.
 *
 * `ref` IS A CHILD OF `parent`, not merely in the tree, and that is asserted rather than trusted: lexbor's
 * insert-before writes links relative to `ref`, so a `ref` under a different parent silently detaches a subtree
 * from somewhere else in the same private tree.
 * Nothing is captured, for the reason none of these capture: the tree is the running flow's own and no other
 * flow can observe it. */
void dom_cow_insert_before_private(lxb_dom_node_t *root, lxb_dom_node_t *ref, lxb_dom_node_t *child) {
    dom_private_check(root);
    DCHECK(ref && dom_root_of(ref) == root,
           "dom_cow_insert_before_private before a reference node outside the declared private tree");
    DCHECK(ref->parent != NULL,
           "dom_cow_insert_before_private before the ROOT of the private tree — there is no position before it "
           "and lexbor would link the child to a null parent");
    DCHECK(child && !dom_is_attached(child),
           "dom_cow_insert_before_private with a child that is already in a tree — that is a MOVE, which is a "
           "structural change to wherever it came from and needs the capturing chokepoint");
    DCHECK(!dom_is_inclusive_ancestor(child, ref),
           "dom_cow_insert_before_private would put a node inside its own descendant — that is a cycle, and "
           "every tree walk in this engine loops on one forever");
    lxb_dom_node_insert_before(ref, child);
}

/* MOVE a node to a POSITION in a private tree — dom_cow_move_private's positional twin, and the one §8.6.4
   step 1.5.2.5 actually performs: the children being spliced into their grandparent are already in the tree,
   so they are moved rather than inserted. Both ends are the same declared private tree here, which is what
   distinguishes it from move_private's two-root form. */
void dom_cow_move_before_private(lxb_dom_node_t *root, lxb_dom_node_t *ref, lxb_dom_node_t *child) {
    dom_private_check(root);
    DCHECK(ref && dom_root_of(ref) == root,
           "dom_cow_move_before_private before a reference node outside the declared private tree");
    DCHECK(ref->parent != NULL,
           "dom_cow_move_before_private before the ROOT of the private tree — there is no position before it");
    DCHECK(child && dom_root_of(child) == root,
           "dom_cow_move_before_private with a child outside the private tree it was declared to move within");
    DCHECK(!dom_is_inclusive_ancestor(child, ref),
           "dom_cow_move_before_private would put a node inside its own descendant — that is a cycle");
    lxb_dom_node_remove(child);
    lxb_dom_node_insert_before(ref, child);
}

/* The node ownership contract: a node a flow created dies with that flow's delta, through its kind-4 entry. A
 * kind-1 entry cannot say it: it also records a baseline node this flow moved, and one node can be inserted,
 * removed and inserted again.
 * Which node an entry destroys is read off the tree once the delta is unapplied. Every link a capture recorded is
 * undone by then, so a created node still attached was linked under another node born after the same fork, by a
 * write nothing captured, and the root it hangs under is destroyed deep with it: dom_release_created_owned drops
 * such a node's claim before anything in the block is destroyed. A created node that is detached is a root of
 * its own and its entry destroys it deep, interior and all. */
static void dom_release_created(DomUndo *u)
{
    if (u->kind != 4 || !u->node)
        return;
    /* dom_release_created_owned ran first over the block and left only roots. */
    DCHECK(!dom_is_attached(u->node),
           "a flow's created node was still in a tree when its entry came to destroy it — the block's owned pass "
           "hands every attached creation to its root, so this one was attached after that pass");
    /* A kind-2 entry for this node is NOT a reason to keep it, and asserting that it was is a mistake this
       DCHECK caught on its first run: kind-2 records that a REMOVAL was captured, not that the baseline owned
       the node. A flow that creates a node, inserts it and then removes it records all three, and the node is
       still entirely its own. The creation entry is the authoritative statement of ownership, which is exactly
       why ownership is recorded at creation rather than inferred from positions.
       A SIBLING cannot lose tree this way either, and for a structural reason rather than a check: a creation
       made before a fork lives in the frozen segment BOTH flows reference, so its refcount holds it alive until
       the last of them is gone. Only a creation genuinely private to the discarded delta is reached here. */
    /* THE WRAPPERS AND THE TAINT GO BACK INSIDE THE DESTROY, not in a sweep this caller performs first. A walk
       here would be one of a list of callers that must remember, and this file HELD that list — four of them,
       while a document's whole tree died through dom_document_destroy with none. core/dom/node_interface.c's
       dispatcher is what every `lxb_dom_node_destroy_deep` reaches, per node, so there is nothing to remember. */
    /* THE CLAIM IS SPENT BEFORE THE NODE IS, so the index never names an address the allocator has taken
       back — a stale key would make the next node handed out at that address fail the double-ownership assert
       for a claim nobody holds. */
    dom_claim_forget(u->node);
    lxb_dom_node_destroy_deep(u->node);
    u->node = NULL;   /* the entry has spent its claim; nothing may act on it twice */
}

/* EVERY CREATION IN A DELTA GOES BACK, NODES FIRST AND DOCUMENTS AFTER — see dom_cow_note_created_document for
 * why the order is load-bearing rather than tidy. One function because the order is a property of the RELEASE
 * and not of any one caller: three of them discard a delta, and an order restated three times is an order two
 * of them can lose. */
/* AN ATTRIBUTE THIS FLOW CREATED — kind 4's twin, released BEFORE it. See the ordering in
 * dom_release_created_all: an attribute lives in an ELEMENT's list, and lexbor's element destroy frees every
 * attribute the element still holds. */
static void dom_release_created_attr(DomUndo *u)
{
    lxb_dom_attr_t *a;

    if (u->kind != 6 || !u->node)
        return;
    a = lxb_dom_interface_attr(u->node);
    DCHECK(a->owner == NULL,
           "a flow's created attribute was still ON an element when its delta was discarded — the revert runs "
           "first and detaches it through its kind-0 entry, so an attached one means that entry is missing");
    /* The wrapper record, and with it the attribute's concolic value, goes back inside dom_attr_destroy, the
       point an Attr's death converges on. */
    dom_attr_destroy(a);
    u->node = NULL;   /* the entry has spent its claim; nothing may act on it twice */
}

/* Whether creation entry `u` names a node its own entry owns: an attribute, or a node that is the root of its
   tree once the delta is unapplied (see the ownership contract above). */
static bool dom_entry_created_root(const DomUndo *u)
{
    if (u->kind == 6) return u->node != NULL && lxb_dom_interface_attr(u->node)->owner == NULL;
    return u->kind == 4 && u->node != NULL && !dom_is_attached(u->node);
}

/* A created node that hangs under another node is owned by the root of that tree, which is a creation of the same
   block (a node, or a document) because the link between them was not captured: both were born after one fork.
   Asked of the node through `node`, so the block's entries and a sold member's creation list share it. */
static bool dom_created_root_is_owned(const lxb_dom_node_t *root)
{
    return dom_claim_holds(root) ||
           (root->type == LXB_DOM_NODE_TYPE_DOCUMENT && (root->generation != 0 || root->claimed));
}
static bool dom_created_node_owned(const lxb_dom_node_t *n)
{
    if (!dom_is_attached(n)) return false;
    DCHECKF(dom_created_root_is_owned(dom_parse_root_of((lxb_dom_node_t *)(uintptr_t)n)),
            "a flow's created node (type %d) is still linked under a root that no creation of any delta owns — "
            "the link was left uncaptured because both ends looked born after the running flow's last fork, and "
            "the root then outlives the delta that is freeing the tree", (int)n->type);
    return true;
}
/* A created attribute still on an element is on one of the flow's own (an element whose attribute writes took no
   entry, dom_attr_capture), whose destroy frees its attribute list. */
static bool dom_created_attr_owned(const lxb_dom_node_t *n)
{
    const lxb_dom_element_t *owner = lxb_dom_interface_attr((lxb_dom_node_t *)(uintptr_t)n)->owner;
    lxb_dom_node_t *el;

    if (owner == NULL) return false;
    el = lxb_dom_interface_node((lxb_dom_element_t *)(uintptr_t)owner);
    DCHECKF(dom_created_root_is_owned(dom_parse_root_of(el)),
            "a flow's created attribute is on an element (type %d) in a tree no creation of any delta owns — an "
            "attribute on a shared element is detached by its kind-0 entry before the release", (int)el->type);
    return true;
}

/* The owned pass: every creation that hangs under another (a node under a root, an attribute on an element)
   hands its claim to that root before any node of the block is destroyed, since the root's deep destroy frees
   it. */
static void dom_release_created_owned(DomUndo *e, int n)
{
    for (int i = 0; i < n; i++) {
        if (e[i].kind == 4 && e[i].node && dom_created_node_owned(e[i].node)) {
            dom_claim_forget(e[i].node);
            e[i].node = NULL;
        } else if (e[i].kind == 6 && e[i].node && dom_created_attr_owned(e[i].node)) {
            e[i].node = NULL;
        }
    }
}

/* Depth of a delta entry being restored (unapply or apply) or a document released: the tree writes it makes are the
   scheduler's, not any flow's act, so work they cause is charged to no flow. */
static int g_dom_restoring;
static void dom_release_created_all(DomUndo *e, int n)
{
    int i;

    dom_release_created_owned(e, n);

    /* ATTRIBUTES BEFORE NODES, for the same reason nodes come before documents below and one level down: an
       attribute lives in an ELEMENT's attribute list, and lexbor's `lxb_dom_element_interface_destroy` walks
       that list and destroys every attribute still on it. A flow that clones an element and then writes an
       attribute on the copy records the element (kind 4) before the attribute (kind 6), so releasing in entry
       order freed the element first and the attribute's own release then read memory that was already gone —
       `Node-cloneNode.html` SIGSEGV. */
    for (i = 0; i < n; i++) dom_release_created_attr(&e[i]);
    for (i = 0; i < n; i++) dom_release_created(&e[i]);
    for (i = 0; i < n; i++) {
        if (e[i].kind != 5 || !e[i].doc)
            continue;
        g_dom_restoring++;   /* a tree a finished flow made comes apart in no path's act */
        dom_cow_destroy_document(e[i].doc);
        g_dom_restoring--;
        e[i].doc = NULL;   /* the entry has spent its claim; nothing may act on it twice */
    }
}

/* THIS FLOW CREATED THIS NODE — the delta's third kind of record, beside a mutation and a position.
 * §state-isolation says the delta captures MUTATIONS and CREATIONS, and only the first half was built: a node's
 * creation was inferred from the INSERTION that put it somewhere, which is a different fact. An insertion also
 * covers a baseline node being MOVED, and one node can be inserted, removed and re-inserted, so the inference
 * both over-claimed (freeing tree the baseline owns) and double-counted (freeing the same node twice — an
 * out-of-bounds access on the first run that tried it).
 * Recorded where the node is actually made, it is exact: one entry per node, no entry for a node the flow
 * merely moved, and no entry at all when capture is off — which is precisely the boot flow, whose creations
 * ARE the baseline and must outlive every delta. The entry is inert to apply/unapply (creating a node changes
 * nothing shared; its VISIBILITY is the insertion's job) and rides the existing head/fork/free machinery, so
 * sharing and refcounting need no new mechanism. */
/* THIS FLOW CREATED THIS ATTRIBUTE — kind 4's twin over an Attr node, and separate for the two reasons the
 * entry's own comment gives: reachability is `owner != NULL` rather than dom_is_attached, and the free is the
 * Attr destructor. Called from the attribute chokepoint, which is the only place that learns a write had to
 * make one. */
static void dom_note_created_attr(lxb_dom_attr_t *a)
{
    DomUndo u;
    if (!g_dom_capture || !a)
        return;
    memset(&u, 0, sizeof u);
    dom_capture_begin();
    u.kind = 6; u.node = lxb_dom_interface_node(a);
    dom_undo_push(u);
    dom_capture_end();
}

/* RETURNS WHETHER THE DELTA TOOK IT, exactly as its DOCUMENT twin below does and for the identical reason: a
 * creation made with capture OFF is BASELINE, and baseline state needs an owner that outlives every delta.
 * `false` is therefore not "nothing happened" — it is this seam telling its caller that the OTHER arm is now
 * the caller's to take, which is the shape core/dom/document.c's `if (!dom_cow_note_created_document(dom))
 * doc_realm_owns(ctx, d);` already states one kind up. A caller with only ONE possible owner ignores the
 * answer and is right to: a node it created and then INSERTED is owned by the tree it went into, and the
 * document's own destroy frees that. A caller whose node ends up in NO tree has two owners to choose between
 * and must choose — see core/dom/shadow_root.c, whose node is a tree of its own. */
bool dom_cow_note_created(lxb_dom_node_t *node)
{
    DomUndo u;
    if (!g_dom_capture || !node)
        return false;
    /* ONE CLAIM PER NODE, ASSERTED WHERE THE CLAIM IS MADE — which is the only place it can be asserted once
       rather than at each of the twenty-odd callers. A second entry over one node is not a duplicate record,
       it is a second `lxb_dom_node_destroy_deep` at discard: dom_release_created nulls ITS OWN entry and knows
       nothing of the other, so the second call reads a freed node's `first_child` and frees it again.
       THE TWO WAYS TO REACH IT ARE BOTH CONVENTION MISTAKES, and the message names both because the fix
       differs. (a) A PRIVATE parse that records per created node, whose product is then placed through
       dom_cow_take_private — that parse must record nothing and let this seam make the claim (see
       dom_cow_take_private). (b) A node whose address lexbor has RECYCLED out of an arena while some delta
       still holds a live claim on the old occupant — which is a document freed out from under an unspent
       entry, and the entry, not this creation, is the bug.
       THE ANSWER COMES FROM THE CLAIM INDEX AND NOT FROM A WALK OF THIS FLOW'S DELTA, which is what makes (b)
       reachable at all: the delta holding the stale claim is a PARKED one every time the running flow is the
       one doing the creating, and a walk of the running chain says nothing whatever about those. */
    DCHECK(!dom_claim_holds(node),
           "a node was recorded as a creation while a live delta entry — in ANY delta, running or parked — "
           "already claims that address. Ownership "
           "is recorded ONCE: a parse declared DOM_PARSE_ROOT_PRIVATE records nothing and its nodes are owned "
           "by the private root, and a node's own claim is made where it LEAVES that root "
           "(dom_cow_take_private) — so a parse that also records per node double-claims every node it places, "
           "and dom_release_created destroy_deeps freed memory on the second entry. The other way here is an "
           "arena address recycled under an unspent claim, which is a document destroyed while a delta still "
           "named a node inside it");
    memset(&u, 0, sizeof u);
    dom_capture_begin();
    u.kind = 4; u.node = node;
    dom_undo_push(u);
    dom_capture_end();
    return true;
}

void dom_cow_destroy_document(lxb_html_document_t *dom)
{
    DCHECK(dom != NULL, "a document destroy was asked for no document");
    /* A child navigable's Document whose realm the collector has not reached: its record destroys it. */
    if (document_active_takes_tree(dom)) return;
    /* THE RECORD NAMES THE TREE, so it cannot outlive it — and it holds the document's wrapper and its
       DOMImplementation, which is one struct and two references per document any exploration arm ever built. */
    document_record_release(dom);
    /* The tree's wrapper records go back inside dom_document_destroy — per node through the destroy
       dispatcher, and the document's own node in that function itself. This entry point is left holding only
       the fact no destroy could know: that the flow's delta owned the document. */
    dom_document_destroy(dom);
}

/* THIS FLOW CREATED THIS DOCUMENT — the delta's fifth kind of record, and the reason it is a KIND rather than a
 * fourth-kind entry over the document's root node: destroying a document is `dom_document_destroy`, which frees
 * every node the document still owns and hands the agent's arenas back, and kind 4's lxb_dom_node_destroy_deep
 * would free the root and leave the rest of the tree.
 * THAT ORDER IS ALSO WHY THE RELEASE IS TWO PASSES. A node this flow created INSIDE a document this flow
 * created is still a child of it, so the document's own destroy would free it a second time — every node goes
 * back before any document does, and the document then finds nothing of the flow's left to free. */
bool dom_cow_note_created_document(lxb_html_document_t *dom)
{
    DomUndo u;
    DCHECK(dom != NULL, "a created document was noted for no document");
    if (!g_dom_capture)
        return false;
    memset(&u, 0, sizeof u);
    dom_capture_begin();
    u.kind = 5; u.doc = dom;
    dom_undo_push(u);
    dom_capture_end();
    lxb_dom_interface_node(dom)->claimed = true;   /* its generation goes when a captured link names it as parent */
    return true;
}

/* THE ONE ELEMENT OF THIS TREE WHOSE SECOND TREE THE FREE BELOW CANNOT REACH, or NULL. It is the condition of
   the assertion under it and nothing else, so it runs in a dev build and vanishes with the assert — the same
   shape dom_delta_removed and dom_parse_root_of already have in this file.
   IT WALKS EXACTLY WHAT THE FREE FREES, because an assertion over a different set answers a different
   question: child links, and a `<template>`'s CONTENT fragment, which is not a child and which
   core/dom/node_interface.c's destroy dispatcher follows for every node it is handed. A SHADOW ROOT is the
   third tree, and that dispatcher follows the BASELINE ones now — `lxb_dom_element_t::baseline_shadow_root`,
   an owning C edge written by core/dom/shadow_root.c wherever the attach happened with capture off. It is
   exactly the ones inside a PRIVATE tree that it still cannot follow, and not for want of a realm: a flow's
   attach writes §4.9's association as a per-flow slot on the host's WRAPPER and leaves the node claimed by the
   flow's delta, which is the second owner this walk exists to report. So the question is asked here, where
   there is a realm to read that slot with, and this entry takes one for that reason. */
static lxb_dom_element_t *dom_private_shadow_host_in(JSContext *ctx, lxb_dom_node_t *root)
{
    lxb_dom_node_t *n = root, *content, *host;

    for (;;) {
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
            shadow_root_of_element(ctx, lxb_dom_interface_element(n)) != NULL)
            return lxb_dom_interface_element(n);
        /* The content fragment BEFORE the element's own children, so the climb back out of it lands on those
           children and neither list is walked twice. HTML §4.12.3 keeps them as two separate lists. */
        content = node_template_content(n);
        if (content != NULL && content->first_child != NULL) { n = content->first_child; continue; }
        if (n->first_child != NULL) { n = n->first_child; continue; }
        for (;;) {
            if (n == root) return NULL;      /* asked FIRST: a detached root's own sibling links are nobody's */
            if (n->next != NULL) { n = n->next; break; }
            if (n->parent != NULL) { n = n->parent; continue; }
            host = node_template_content_host(n);
            DCHECK(host != NULL,
                   "a private tree's shadow-host scan walked out of the tree it was given — the only root it "
                   "enters other than the top is a <template>'s content, which is reached through its host");
            n = host;
            if (n->first_child != NULL) { n = n->first_child; break; }
        }
    }
}

void dom_cow_destroy_private(JSContext *ctx, lxb_dom_node_t *root, bool with_children) {
    dom_private_check(root);
    /* THE SECOND TREE THIS FREE CANNOT REACH, asserted before anything is freed. A shadow root is not a child
       of its host, so `lxb_dom_node_destroy_deep` walks straight past it and the host goes while the root
       stays — reachable from a wrapper whose node is gone, with `sr->host` naming freed bytes from that
       instant until whatever else claims it gets round to it. It is not a leak today and that is the whole
       problem: `attach a shadow root` records the root as a CREATION on the running flow's delta, so a second
       owner frees it later, and the private-tree convention (dom_cow.h: one owner, the private root) is
       broken with nothing anywhere to say so. Build the single owner — see the shadow-host DCHECK in
       dom_private_copy_one, which is this same contract read forwards, and core/html/sanitizer.c's removal
       DCHECK, which is it read from a third side. */
    DCHECK(dom_private_shadow_host_in(ctx, root) == NULL,
           "a flow-private DOM tree is about to be freed with a SHADOW HOST still in it, and DOM §4.8's "
           "shadow root is not one of the host's children — so this free walks past it and the root outlives "
           "the host it names. Give a private tree ONE owner that covers its shadow roots (the forwards half "
           "of this is the shadow-host DCHECK in dom_private_copy_one) instead of leaving `attach a shadow "
           "root`'s creation entry to free it out of another flow's delta at another time");
    DCHECK(with_children || root->first_child == NULL,
           "a private tree was destroyed with children still in it — those nodes are about to be freed under "
           "whatever took a reference to them");
    /* `with_children` HAS TO MEAN SOMETHING. It was `(void)`'d and the free was lxb_dom_node_destroy, which
       frees exactly ONE node — so a caller that passed true had every child leaked with its parent link naming
       freed memory, while a sweep that ran here had already walked the WHOLE subtree and dropped those children
       out of the identity map, so a JS wrapper for one of them survived pointing at a node the map no longer
       knew. Nothing had caught it because the only caller passing true destroys a childless element.
       The argument was a claim about a capability that did not exist, which is the same defect as a comment
       where a DCHECK belongs. lxb_dom_node_destroy_deep is what a tree destroy is, and it is what the delta's
       own creation release already uses for a subtree a flow built — and it is also what now hands every one of
       those nodes' wrappers back, one per node, from inside the destroy. */
    if (with_children) lxb_dom_node_destroy_deep(root);
    else               lxb_dom_node_destroy(root);
}

/* THE NODE MAP'S TWO OPERATIONS. lexbor's AVL is keyed on a `size_t`, which a node ADDRESS is; both sides of
   every entry are pointers into the same document's arena. */
static void dom_private_map_put(lexbor_avl_t *avl, lexbor_avl_node_t **avl_root,
                                const lxb_dom_node_t *src, lxb_dom_node_t *dst)
{
    DCHECK(src != NULL && dst != NULL, "a private-tree copy's node map was given half of a pair");
    /* A SECOND ENTRY FOR ONE SOURCE NODE IS A WALK THAT REACHED IT TWICE, and the later one is what a lookup
       would answer — so a cursor would be re-pointed at a copy nothing is linked to. The walk reaches a
       `<template>`'s content through its element and every other node through child links exactly once. */
    DCHECK(lexbor_avl_search(avl, *avl_root, (size_t)(uintptr_t)src) == NULL,
           "a private-tree copy reached one source node twice — the second copy is what a cursor would be "
           "re-pointed at, and nothing is linked to it");
    CHECK(lexbor_avl_insert(avl, avl_root, (size_t)(uintptr_t)src, dst) != NULL,
          "a fork could not record a node in the map for the private tree it is copying");
}

static lxb_dom_node_t *dom_private_map_get(lexbor_avl_t *avl, lexbor_avl_node_t *avl_root,
                                           const lxb_dom_node_t *src)
{
    lexbor_avl_node_t *e;
    if (src == NULL) return NULL;
    e = lexbor_avl_search(avl, avl_root, (size_t)(uintptr_t)src);
    return e != NULL ? (lxb_dom_node_t *)e->value : NULL;
}

/* ONE NODE OF A PRIVATE TREE, COPIED — lexbor's own clone for this document, which is the code that MADE the
   node, so attributes, namespaces and every per-interface field are copied by it and not by a second answer
   written here; then DOM §4.4 Interface Node's step 3 cloning steps, which are what carries the per-flow state
   that lives on the node's WRAPPER rather than on the node.
   THE TWO THIS CANNOT ANSWER ARE ASKED FIRST AND CRASH — see the banner below. */
static lxb_dom_node_t *dom_private_copy_one(JSContext *ctx, lxb_dom_document_t *doc, const lxb_dom_node_t *src)
{
    lxb_dom_node_t *c;

    if (src->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        DCHECK(shadow_root_of_element(ctx, lxb_dom_interface_element(src)) == NULL,
               "a private tree a fork must copy holds a SHADOW HOST. THE REMEDY THAT STOOD HERE IS RETIRED "
               "AND IT WAS SPEC-WRONG: it said to give DOM §4.4 Interface Node's clone-a-node step 6 a caller "
               "that can be abrupt. Step 6 runs only \"If node is an element, node is a shadow host, and "
               "node's shadow root's clonable is true\", and DOM §4.8 Interface ShadowRoot says of that field "
               "\"Shadow roots have an associated clonable (a boolean). It is initially set to false\" — so a "
               "fork built on step 6 would SILENTLY DROP every non-clonable shadow root from the sibling's "
               "copy, which is the corruption a fork abort exists to prevent, arriving through the fix. The "
               "throw is a SYMPTOM of calling a page-visible clone: step 6.4 is `attach a shadow root` and "
               "the refusals are DOM §4.9 Interface Element's. A fork's copy is not a clone — it is a copy "
               "the sibling must be unable to tell it took — so a faithful copy calls no attach and there is "
               "nothing left for a visit to have to carry out. BUILD IT IN THIS ORDER. "
               "(1) THE OWNER, which is the subproblem and is not the walk: a shadow root attached to a host "
               "inside a private tree has TWO candidate owners — `attach a shadow root` records a creation on "
               "the running flow's delta (kind 4) while every other node of that tree is owned by the private "
               "root, which is the convention mixing dom_cow_note_created's own assert refuses one node at a "
               "time and cannot see here, because the private root makes no claim to collide with. The delta "
               "cannot own a COPY either: a step machine's tree is cloned BEFORE dom_cow_fork freezes the "
               "head, so the claim would land in a base segment BOTH arms reference. One owner — the private "
               "root owns what is under it, shadow roots included, and no creation is recorded for a node "
               "inside a declared private tree, which needs dom_cow to be able to answer WHICH trees are "
               "declared rather than only asserting privacy per call. "
               "(2) THE COPY, once there is an owner: a ShadowRoot node in this same document whose host is "
               "the copy and whose mode is the original's, §4.8's record copied FIELD FOR FIELD (`available "
               "to element internals` COPIED and never recomputed — §4.9's attach derives it from the host's "
               "custom element state, and a fork copies state rather than deriving it), the registry "
               "association carried over, and the shadow children copied by this same walk with the new root "
               "as its `croot` and the climb out through the host. THE DESTROY OWES THE SAME ROOT COMING "
               "BACK and now crashes for it in dom_cow_destroy_private (core/html/sanitizer.c's removal "
               "DCHECK is that half from a third side). A fragment parse reaches this because "
               "declarative_shadow_parsed runs at its FRAG_FEED boundary, before the placement and before "
               "§8.6.4's walk");
        DCHECK(!media_element_is(src),
               "a private tree a fork must copy holds a MEDIA ELEMENT, whose §4.8.11 state is on its wrapper "
               "and whose resource-selection job is already enqueued NAMING THE ORIGINAL's wrapper — and "
               "§4.8.11 states no cloning steps, so there is nothing to call and the sibling arm would get a "
               "media element in a network state nothing put it in. BUILD THE FORK'S ANSWER for a pending job "
               "that names a node the fork has just copied; media_element_parsed at the FRAG_FEED boundary is "
               "what enqueues it");
    }
    c = lxb_html_interface_clone(doc, src);
    CHECK(c != NULL, "a fork could not copy a node of the flow-private DOM tree a step machine declared");
    /* THE COPY IS IN THE SAME DOCUMENT AS THE ORIGINAL. lxb_dom_node_interface_copy takes its
       `dst->owner_document == src->owner_document` path and assigns local_name, ns and prefix verbatim, so no
       name is re-interned and a placement out of the copy still needs no §4.5 adopt. The moment that stops
       being true every tag and attribute id lands in another hash, silently and correctly-looking. */
    DCHECK(c->owner_document == src->owner_document,
           "a copied flow-private node belongs to a different document than the node it was copied from — its "
           "interned tag and attribute ids are then meaningless against the document it will be placed into");
    /* §4.4 STEP 3's CLONING STEPS, which are these two component entries and not a list restated here — the
       same two core/dom/node.c's clone-a-node machine calls at its own step 3. HTML §4.12.1.1's pair carries a
       `<script>`'s `already started`, without which a fork undoes §13.4's Inert mode; HTML §2.5.6's carries
       [[CryptographicNonce]] for every HTML element, and the attribute the clone above already copied is the
       STALE half of that pair by design. Both are unconditional on §4.4's `subtree`, so both run per node. */
    html_script_cloned(ctx, (lxb_dom_node_t *)src, c);
    nonce_attribute_cloned(ctx, (lxb_dom_node_t *)src, c);
    /* AND NOTHING IS NOTED CREATED. The whole copy has ONE owner — the sibling's own declared tree slot, which
       its teardown destroys — so a per-node creation claim would be a second owner for every node, and the
       discard would destroy through the first and then through freed memory. That is dom_cow.h's one
       ownership convention over a private tree, kept here as every parse that feeds one keeps it. */
    return c;
}

/* The tree a copied node belongs to — the copy's top, or a `<template>`'s content fragment. Both are roots
   with no parent, which is exactly the question dom_cow's private-tree declaration asks. */
static lxb_dom_node_t *dom_private_root_of(lxb_dom_node_t *n)
{
    while (n->parent != NULL) n = n->parent;
    return n;
}

/* WHERE THE WALK GOES AFTER `n`'s SUBTREE IS FINISHED. Iterative, and it climbs by `parent` and by a content
   fragment's `host` rather than carrying a level stack: those two links are the only way into or out of a
   level and the tree already holds both, so the depth here is the page's markup and none of it is on the C
   stack. `croot` changes at the one transition that changes it — leaving a `<template>`'s content for the
   template element's OWN children, which HTML §4.12.3 keeps as two separate child lists. */
static lxb_dom_node_t *dom_private_walk_next(lxb_dom_node_t *n, const lxb_dom_node_t *top,
                                             lexbor_avl_t *avl, lexbor_avl_node_t *avl_root,
                                             lxb_dom_node_t **croot)
{
    for (;;) {
        lxb_dom_node_t *up, *host, *host_copy;

        if (n->next != NULL) return n->next;
        up = n->parent;
        if (up == NULL) {
            /* A CONTENT FRAGMENT HAS NO PARENT — it is reached through its host, which is the one link out of
               it. Anything else with no parent is a second tree this walk was never given. */
            host = node_template_content_host(n);
            DCHECK(host != NULL,
                   "a private-tree copy walked out of the tree it was given — the only root it enters other "
                   "than the top is a <template>'s content fragment, which is reached through its host");
            host_copy = dom_private_map_get(avl, avl_root, host);
            DCHECK(host_copy != NULL,
                   "a private-tree copy left a <template>'s content and its host has no copy — the host is "
                   "copied before its content is walked, so the map cannot be missing it");
            *croot = dom_private_root_of(host_copy);
            n = host;
            if (n->first_child != NULL) return n->first_child;
            continue;
        }
        if (up == top) return NULL;
        DCHECK(dom_private_map_get(avl, avl_root, up) != NULL,
               "a private-tree copy climbed into a node it never copied — the only trees it enters are the one "
               "it was given and a <template>'s content, and it copies every node of both");
        n = up;
    }
}

/* THE TWO SIDES OF A PRIVATE TREE A STEP MACHINE DECLARES — see dom_cow.h. Written as a pair because they are
 * one contract read in two directions: whatever the clone gives the sibling is exactly what the sibling's own
 * teardown will destroy, and a field either side names alone is a leak or a double free.
 *
 * THE MAP IS lexbor's OWN AVL, keyed on the source node's ADDRESS and carrying the copy — a pointer map with
 * no structure to invent, in the pinned tree, allocated out of a dobject it destroys with itself. It records a
 * copy that has just been made and nothing about it parks, so it is a STACK-LIFETIME artifact of this one call
 * and is not a field of anything. That is also why the cursors are an argument here rather than a slot kind of
 * their own: the only moment at which "which node does this cursor now name" has an answer is while this map
 * is alive.
 *
 * WHAT A COPY OWES BEYOND ITS SHAPE IS DOM §4.4 Interface Node's STEP 3 CLONING STEPS, and that list is the thing a
 * subtree copy is silently wrong without. A node's PER-FLOW state does not live on the lexbor node at all — it
 * lives on the node's JS WRAPPER, because §3.7 makes it a per-flow fact — so a walk that copied structure and
 * stopped would hand the sibling arm a `<script>` whose `already started` is FALSE for markup this parse
 * marked dead, and §13.4's Inert scripting mode would be undone by taking a fork. The steps are not this
 * file's to state: they are the component entries core/dom/node.c's clone-a-node machine calls at its own step
 * 3, called here from the one other walk that copies nodes, so there is one list and not two.
 *
 * THE TWO THE LIST DOES NOT COVER CRASH BY NAME rather than being skipped, because skipping is exactly the
 * shape that is wrong in silence. §4.4 step 6's SHADOW ROOT is the one this file used to describe as an
 * ABRUPTNESS problem, and that framing was wrong in a way worth keeping: step 6 is conditioned on the
 * original root's `clonable`, so it is a LOSSY, page-visible clone and a fork that ran it would drop a
 * non-clonable root from the sibling's copy in silence. A fork's copy is not a clone, so it calls no `attach
 * a shadow root` and inherits none of its refusals; what it is actually blocked on is WHO OWNS a shadow root
 * inside a private tree, which the DCHECK at dom_private_copy_one states and dom_cow_destroy_private states
 * back. §4.8.11's MEDIA ELEMENT keeps its state on the wrapper AND has already enqueued a resource-selection
 * job naming the ORIGINAL's wrapper, and §4.8.11 states no cloning steps at all, so there is nothing to call
 * and the sibling would silently get a media element in the wrong network state. Both are cases a seam BEFORE
 * the fork created (core/html/fragment_parser.c's FRAG_FEED boundary runs declarative_shadow_parsed and
 * media_element_parsed on the tree it hands on), which is why they are asked here per node and not once at
 * the root. */
static void *dom_private_tree_clone(JSContext *ctx, void *root, void **cursors[], int ncursors)
{
    lxb_dom_node_t *src = root, *top, *croot, *n;
    lexbor_avl_t *avl;
    lexbor_avl_node_t *avl_root = NULL;
    int i;

    dom_private_check(src);
    DCHECK(src->owner_document != NULL,
           "a flow-private DOM node with no owner document was declared to a fork — the copy is made against "
           "that document so its interned tag and attribute ids stay meaningful, and there is no other "
           "document this operation could name");
    avl = lexbor_avl_create();
    CHECK(avl != NULL && lexbor_avl_init(avl, 128, sizeof(lexbor_avl_node_t)) == LXB_STATUS_OK,
          "a fork could not create the node map for the flow-private tree a step machine declared");

    /* THE TOP IS COPIED HERE AND NOT BY THE LOOP: every private tree a step machine owns is DETACHED, so its
       root is no child of anything a walk from a parent would start at. */
    top = dom_private_copy_one(ctx, src->owner_document, src);
    dom_private_map_put(avl, &avl_root, src, top);
    croot = top;
    n = src->first_child;
    while (n != NULL) {
        lxb_dom_node_t *parent = dom_private_map_get(avl, avl_root, n->parent);
        lxb_dom_node_t *copy, *content, *ccontent;

        DCHECK(parent != NULL,
               "a private-tree copy reached a node whose parent it has not copied — the walk is pre-order over "
               "both trees, so a parent is always in the map before its children");
        copy = dom_private_copy_one(ctx, src->owner_document, n);
        dom_cow_insert_private(croot, parent, copy);
        dom_private_map_put(avl, &avl_root, n, copy);

        /* HTML §4.12.3's CLONING STEPS — a `<template>`'s markup is not under the element, it is in a separate
           fragment reached through it, and lexbor's clone gives the copy its own EMPTY one because the
           template interface's constructor makes it. The fragment goes in the map like every element, because
           it is the insertion parent its children are looked up by, and `croot` follows it because a content
           fragment is a root with no parent and therefore its own private tree in dom_cow's terms. */
        content  = node_template_content(n);
        ccontent = node_template_content(copy);
        if (content != NULL) {
            DCHECK(ccontent != NULL,
                   "a copied <template> has no content fragment — lexbor's clone built something other than a "
                   "template interface for a node whose tag is template");
            dom_private_map_put(avl, &avl_root, content, ccontent);
            if (content->first_child != NULL) { croot = ccontent; n = content->first_child; continue; }
        } else {
            DCHECK(ccontent == NULL,
                   "the copy of a non-template node has a template content fragment — the two sides of this "
                   "walk have stopped being the same kind of node");
        }
        if (n->first_child != NULL) { n = n->first_child; continue; }
        n = dom_private_walk_next(n, src, avl, avl_root, &croot);
    }

    for (i = 0; i < ncursors; i++) {
        lxb_dom_node_t *c = *cursors[i], *cc;

        if (c == NULL) continue;   /* a cursor the algorithm has not taken yet */
        cc = dom_private_map_get(avl, avl_root, c);
        DCHECK(cc != NULL,
               "a cursor into a flow-private tree names a node this copy does not know — every cursor a "
               "machine declares beside its tree must name a node OF that tree, and one that does not is left "
               "aimed at the arm this fork was taken from");
        *cursors[i] = cc;
    }
    lexbor_avl_destroy(avl, true);
    return top;
}

static void dom_private_tree_destroy(JSContext *ctx, void *root)
{
    dom_cow_destroy_private(ctx, root, /*with_children*/ true);
}

const JSStepTreeOps dom_cow_private_tree_ops = { dom_private_tree_clone, dom_private_tree_destroy };

/* DESTROY ONE NODE OF a private tree — see dom_cow.h. `lxb_dom_node_destroy` detaches before it frees, and it
   frees through the DOCUMENT's per-interface destructor, which for a `<template>` is what releases the template
   contents fragment along with the element AND, since core/dom/node_interface.c owns that dispatcher, the
   markup HTML §4.12.3 put inside it — which the `first_child == NULL` assertion below does not cover and
   never could, because a template's contents are not its children. */
void dom_cow_discard_private(lxb_dom_node_t *root, lxb_dom_node_t *node) {
    dom_private_check(root);
    DCHECK(node && node != root && dom_root_of(node) == root,
           "dom_cow_discard_private on a node outside the declared private tree — a node of the shared tree "
           "freed here is memory another flow's baseline still names");
    DCHECK(node->first_child == NULL,
           "dom_cow_discard_private on a node that still has children — they would be freed with it, and this "
           "operation exists because what was under it went somewhere else");
    lxb_dom_node_destroy(node);
}

/* A CHARACTER-DATA node's VALUE (§4.10 `data`). The third thing a flow can change about the tree, after an
   attribute and a node's presence: `text.data = x` mutates bytes the baseline owns, in place, on a node whose
   IDENTITY must survive the write — so it cannot be modelled as a remove+insert of a replacement node the way
   textContent legitimately is. Same shape as the attribute entry, over the node instead of the element. */
/* DOM §4.5 ADOPT's WRITE OF A NODE'S NODE DOCUMENT — the chokepoint entry, because a node document is shared
 * baseline state exactly like a parent link or an attribute value.
 *
 * IT WAS THE ONE PIECE OF TREE STATE WITH NO ENTRY KIND. adopt sets the node document of every
 * shadow-including inclusive descendant it walks, and the delta had kinds for tree structure, attributes and
 * character data and none for this — so a flow that adopted a subtree moved those nodes into another document
 * for EVERY flow. A sibling arm that never adopted read `node.ownerDocument` as the adopting arm's answer, and
 * anything it derived from that (the document a `createElement` on it builds into, §2.4.3 Document base URLs' base URL, which
 * registry §4.13 looks a definition up in) followed the wrong document. Nothing said so: node.c's write was a
 * plain field assignment that DCHECKed capture was OFF, which is honest about the gap and is exactly the shape
 * this entry closes.
 *
 * NOTHING IS DESTROYED ON REVERT. The entry points a node back at a document it did not create — kind 5 is the
 * one that owns a document, and this one only ever moves a pointer. */
void dom_cow_set_node_document(lxb_dom_node_t *node, lxb_dom_document_t *doc) {
    DCHECK(node != NULL, "dom_cow_set_node_document on no node");
    DCHECK(doc != NULL, "a node was given a NULL node document — §4.5 adopts INTO a document, and every node "
                        "has one");
    if (g_dom_capture && node->owner_document != doc && dom_held_find(8, node, NULL, NULL) >= 0) {
        DOM_KEYED_ARM(DOM_KEYED_NODE_DOC, g_dom_keyed_held);
    } else if (g_dom_capture && node->owner_document != doc) {
        DomUndo u; memset(&u, 0, sizeof u);
        dom_capture_begin();   /* the node's CURRENT document is read off the node and written down by the push */
        u.kind = 8; u.node = node;
        u.doc_old = node->owner_document;
        u.doc_cur = doc;
        dom_undo_push(u);
        dom_capture_end();
    }
    node->owner_document = doc;
}

void dom_cow_set_text(lxb_dom_node_t *node, const char *val, size_t val_len) {
    lxb_dom_character_data_t *cd;
    if (!node) return;
    DCHECK(node_is_chardata(node), "dom_cow_set_text on a node that holds no character data");
    cd = lxb_dom_interface_character_data(node);
    /* Before the write, because §4.10's replace data queues its record with the node's current data. */
    DCHECK(!g_cdata_hook || g_cow_ctx, CDATA_HOOK_NO_CTX);
    if (g_cdata_hook)
        g_cdata_hook(g_cow_ctx, node, (const char *)cd->data.data, cd->data.length);
    CHECK(lxb_dom_character_data_replace(cd, (const lxb_char_t *)val, val_len, 0, cd->data.length)
              == LXB_STATUS_OK,
          "dom-cow-oom: DOM §4.10's replace data could not grow the node's storage");
}

/* lexbor/dom/capture.h: a node is stamped as a JS object is, with the heap's fork generation, so "created since the
   running flow's last fork" is one question over both halves of the world, and with the running timeline's creation
   stamp, so a world reach marks the wrapper of a node only in the timelines that continue its creation
   (core/dom/node.c's node_wrap_realm_mark). */
void lxb_dom_capture_stamp(lxb_dom_node_t *node)
{
    node->generation = JS_FlowGen();
    node->timeline = JS_TimelineStamp();
}

/* An element made where page code stands is named by that code's site and the flow's next ordinal of it, as
   JS_CreationName names a closure or a plain object; one made at host time keeps no name here, and a parse names
   its own (lxb_html_tree_node_created). */
void lxb_dom_capture_element_created(lxb_dom_element_t *el) {
    DCHECK(el != NULL && el->creation.kind == LXB_DOM_ELEMENT_CREATION_NONE && el->node.parent == NULL,
           "an element was announced as created twice, or after it was linked into a tree");
    if (g_cow_ctx && JS_MintCreation(g_cow_ctx, "el", &el->creation.site, &el->creation.ord))
        el->creation.kind = LXB_DOM_ELEMENT_CREATION_SCRIPT;
}

/* lexbor/dom/capture.h's writes are recorded before lexbor makes them, unless what they change is the running
   flow's own: a node born after its last fork, or a link inside a tree whose root is (dom_link_is_flows), which no
   other flow can read. A created node linked that way is owned by the root it hangs under (dom_release_created).
   The delta's own
   restore is a write no flow makes. Every other structural write advances the tree version, captured or not.
   The data write is the node's whole value before the write; an unapply writes those bytes back. */
void lxb_dom_capture_character_data(lxb_dom_character_data_t *cd) {
    DomUndo u;

    if (dom_cow_restoring()) return;
    DOM_WRITE_CHECK();
    dom_child_written(lxb_dom_interface_node(cd)->parent, lxb_dom_interface_node(cd));
    if (!g_dom_capture) return;
    if (dom_node_is_flows(lxb_dom_interface_node(cd))) {
        DOM_KEYED_ARM(DOM_KEYED_TEXT, g_dom_keyed_own);
        return;
    }
    if (dom_held_find(3, lxb_dom_interface_node(cd), NULL, NULL) >= 0) {
        DOM_KEYED_ARM(DOM_KEYED_TEXT, g_dom_keyed_held);
        return;
    }
    memset(&u, 0, sizeof u);
    /* The length is read before the allocation and the bytes copied after it, so the sale stands between the
       two (see the capture scope's comment). */
    dom_capture_begin();
    u.kind = 3; u.node = lxb_dom_interface_node(cd);
    u.had = 1; u.old_len = cd->data.length;
    u.old = reclaim_malloc(u.old_len ? u.old_len : 1);
    CHECK(u.old != NULL, "dom-cow-oom: the character-data baseline snapshot failed — unapply would lose the "
                         "text the baseline had");
    /* A node whose storage was never allocated has a NULL `data` and a zero length; the entry still holds an
       empty baseline, so the unapply arm needs no case for it. */
    if (u.old_len) memcpy(u.old, cd->data.data, u.old_len);
    dom_undo_push(u);
    dom_capture_end();
}

/* A kind-1 entry holds only the node: unapply reads its position, and the link's subtree upkeep is the caller's
   when it carries the name index per element (dom_cow_name_index_apart). */
void lxb_dom_capture_insert(lxb_dom_node_t *parent, lxb_dom_node_t *node) {
    DomUndo u;

    if (dom_cow_restoring()) return;
    DOM_WRITE_CHECK();
    dom_child_written(parent, node);
    DCHECK(parent != NULL && node != NULL,
           "lexbor linked a node under no parent, or linked nothing — there is no position beside a tree's root");
    DCHECKF(!dom_is_attached(node) && node->prev == NULL && node->next == NULL,
            "lexbor linked a node that is still in a tree (parent %p, prev %p, next %p) — an insert takes a node "
            "in no tree, and linking one twice gives it two parents and a sibling chain that loops",
            (void *)node->parent, (void *)node->prev, (void *)node->next);
    flow_running_tree_written();
    if (!g_dom_capture || dom_link_is_flows(parent, node)) return;
    memset(&u, 0, sizeof u);
    u.kind = 1; u.node = node; u.index_apart = g_dom_index_apart > 0;
    dom_capture_begin();
    dom_undo_push(u);
    dom_capture_end();
    dom_node_leave_flows(node);
    dom_node_leave_flows(parent);
}

/* A kind-2 entry holds the node and the position it sat at, read off the tree before the unlink NULLs it. A node
   with a parent pointer that no child list holds (lexbor's fragment root) changes no tree when it is removed. */
void lxb_dom_capture_remove(lxb_dom_node_t *node) {
    DomUndo u;

    if (dom_cow_restoring()) return;
    DOM_WRITE_CHECK();
    DCHECK(node != NULL, "lexbor unlinked no node");
    dom_child_written(node->parent, node);
    if (!dom_is_attached(node)) {
        DCHECK(node->prev == NULL && node->next == NULL,
               "lexbor unlinked a node with siblings and no parent whose child list holds it");
        return;
    }
    flow_running_tree_written();
    if (!g_dom_capture || dom_link_is_flows(node->parent, node)) return;
    memset(&u, 0, sizeof u);
    dom_capture_begin();   /* the position is read off the live tree and written down by the push */
    u.kind = 2; u.node = node; u.index_apart = g_dom_index_apart > 0;
    u.parent = node->parent; u.next = node->next;
    dom_undo_push(u);
    dom_capture_end();
    dom_node_leave_flows(node);
    dom_node_leave_flows(node->parent);
}

/* ---- HTML §13.2.6 "Tree construction"'s DOM writes, as this file's own — see dom_cow.h ---------------------
 *
 * ONE RECORD PER PARSE IN FLIGHT, keyed on the `lxb_html_tree_t` every one of §13.2.6's writes carries. That is
 * the whole of the context these members have and the whole of what they need: the caller that OPENED the parse
 * knows whose tree it is, and nothing downstream of it can recover that.
 * THE SCAN IS OVER PARSES, NEVER OVER THE DELTA — a fragment parse yields between bytes, so a flow parked
 * mid-`innerHTML =` holds one entry, and the walk below is bounded by how many of those exist rather than by
 * anything the page's markup decides. */
typedef struct { lxb_html_tree_t *tree; lxb_dom_node_t *root; DomParseRootKind kind; } DomParseDecl;

/* Whether `n` is in the tree parse `d` declared. A Document's parse keeps inserting into the elements on its stack
   of open elements after the page has moved them, "or indeed removed from the DOM entirely" (HTML §13.2.6.1
   Creating and inserting nodes), so for a Document root the question is the node document of the root
   dom_parse_root_of reaches; a private tree runs no page code mid-parse, so its root must be reached. */
static bool dom_parse_declares(const DomParseDecl *d, lxb_dom_node_t *n) {
    lxb_dom_node_t *r = dom_parse_root_of(n);

    if (d->root->type != LXB_DOM_NODE_TYPE_DOCUMENT || r->type == LXB_DOM_NODE_TYPE_DOCUMENT) return r == d->root;
    return lxb_dom_interface_node(r->owner_document) == d->root;
}
static DomParseDecl *g_dom_parse = NULL;
static int g_dom_parse_n = 0, g_dom_parse_cap = 0;

static DomParseDecl *cow_tc_decl_of(lxb_html_tree_t *tree)
{
    int i;
    for (i = 0; i < g_dom_parse_n; i++)
        if (g_dom_parse[i].tree == tree)
            return &g_dom_parse[i];
    return NULL;
}

void dom_cow_parse_declare(lxb_html_tree_t *tree, lxb_dom_node_t *root, DomParseRootKind kind)
{
    DCHECK(tree != NULL,
           "a §13.2.6 parse was declared with no tree builder — the tree is the KEY every one of tree "
           "construction's writes arrives with, so a declaration without one names no parse at all");
    /* THE ROOT OF A PARSE IS ITS DOCUMENT NODE, for both kinds. §13.4 "Parsing HTML fragments" step 3 makes a
       Document for the fragment and hangs the `html` element it creates under it; a document parse writes the
       Document it was opened on. Asserting it is what makes the declaration's own privacy check a ONE-TIME
       cost: a Document node is never inserted anywhere and never removed from anywhere, so the root cannot
       drift out of the state dom_private_check just verified, and re-asking per write would buy nothing. */
    DCHECK(root != NULL && root->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "a §13.2.6 parse declared a root that is not a Document node — both parse kinds build a Document's "
           "tree (§13.4 step 3 makes one for a fragment), and a root that is an ELEMENT is one that can be "
           "moved and removed, which is exactly what this declaration may not have to re-check");
    DCHECK(cow_tc_decl_of(tree) == NULL,
           "a §13.2.6 parse was declared on a tree builder that already has a live declaration — either a "
           "parse was opened twice, or an earlier parse's release never ran and this tree's address now names "
           "somebody else's document");
    if (kind == DOM_PARSE_ROOT_PRIVATE)
        dom_private_check(root);
    if (g_dom_parse_n >= g_dom_parse_cap) {
        int nc = g_dom_parse_cap ? g_dom_parse_cap * 2 : 8;
        DomParseDecl *n;
        /* The read this stands on is `root`, held across an allocation that can SELL A FLOW — the same
           statement every producer in this file makes, and made here even though no delta entry is written,
           because the scope is defined over the READ (see the capture scope's own comment). */
        dom_capture_begin();
        n = reclaim_realloc(g_dom_parse, (size_t)nc * sizeof(DomParseDecl));
        CHECK(n, "dom-cow-oom: the parse-declaration table could not grow — a §13.2.6 write with no declaration "
                 "cannot tell the page's own tree from a parse's private one, and guessing either way is a "
                 "silently wrong document");
        g_dom_parse = n; g_dom_parse_cap = nc;
        dom_capture_end();
    }
    g_dom_parse[g_dom_parse_n].tree = tree;
    g_dom_parse[g_dom_parse_n].root = root;
    g_dom_parse[g_dom_parse_n].kind = kind;
    g_dom_parse_n++;
}

void dom_cow_parse_release(lxb_html_tree_t *tree)
{
    DomParseDecl *d = cow_tc_decl_of(tree);

    DCHECK(d != NULL,
           "a §13.2.6 parse was released that was never declared — the declaration is made where the parse is "
           "opened and released where it ends, so an unmatched release is a second close of one parse or a "
           "close of a parse some other entry opened");
    /* `d->root` is deliberately not touched: §13.4's temporary document is destroyed by
       `lxb_html_parse_fragment_chunk_end`, so by the time a fragment parse says it is finished the root it
       declared is already freed. Order-preserving compaction, so the table reads in the order parses opened. */
    memmove(d, d + 1, (size_t)(&g_dom_parse[g_dom_parse_n] - (d + 1)) * sizeof(DomParseDecl));
    g_dom_parse_n--;
}

/* WHICH PARSE THIS WRITE BELONGS TO — and a write whose parse nobody declared CRASHES rather than picking a
   side. Both sides are wrong in different ways: called private, a shared write builds the page's document with
   no entry and every sibling flow reads a parse it never ran; called shared, a fragment parse puts its whole
   internal structure in the delta. A crash here names the parse entry that has to declare. */
static DomParseDecl *cow_tc_decl(lxb_html_tree_t *tree)
{
    DomParseDecl *d;

    DCHECK(tree != NULL, "a §13.2.6 tree-construction write arrived with no tree builder — the tree is what "
                         "names the parse, and without it this file cannot tell whose tree is being written");
    d = cow_tc_decl_of(tree);
    DCHECK(d != NULL,
           "HTML §13.2.6 tree construction wrote through a parse that never declared whose tree it builds. "
           "Whoever opens the parse states it — dom_cow_parse_declare with the Document node it writes into "
           "and DOM_PARSE_ROOT_PRIVATE for a tree the same operation created (§13.4's temporary document, a "
           "scratch Document) or DOM_PARSE_ROOT_SHARED for the ACTIVE document — and releases it where the "
           "parse ends. There is no default: guessing private writes the page's tree with no delta entry");
    return d;
}

/* §13.2.6 MADE A NODE — the half of a shared parse's isolation a mutation capture cannot express: the captures
 * say what to put back when a flow's delta is unapplied, and this says what to destroy when it is discarded.
 * Noted at the creation and not at an insert, because §13.2.6.4.7's adoption agency inserts one node several
 * times, and two records that each destroy it are a double free.
 * A shared parse claims every node it makes. Its links into the page's document are captured; a link inside a
 * subtree the flow owns is not (dom_link_is_flows), so at discard a claimed node can still hang under another
 * one, and dom_release_created leaves it to that root's deep destroy.
 * A private parse claims nothing: its root owns the tree, and a node gets its own claim where it leaves it
 * (dom_cow_take_private). That root must be the running flow's own for the whole parse, since a link into it
 * would otherwise be captured into a delta that outlives the tree its destroyer frees.
 * Lexbor's own failure paths destroy a node it has already made (`create_element_for_token` on a failed
 * attribute append, `insert_foreign_element` on a failed open-elements push, `create_document_type_from_token`
 * on a failed doctype parse); all three are allocation failures, which reach the parse entry's CHECK. */
void lxb_html_tree_node_created(lxb_html_tree_t *tree, lxb_dom_node_t *node)
{
    DomParseDecl *d = cow_tc_decl(tree);

    DCHECK(node != NULL, "§13.2.6 announced a node it did not make — the factory calls this only on a node it "
                         "built, so a NULL here is a caller that is not that factory");
    DCHECK(node->parent == NULL,
           "§13.2.6 announced a CREATION for a node that is already in a tree — the hook is called by the node "
           "factory before the node is anywhere, so a parented node here is an ownership record about to be "
           "taken for the second time, which is a double free at discard");
    /* HTML §13.2.6.1 creates the node in its target parent's node document, and the token's names are ids in the
       parser's Document's tables, which a template contents owner borrows (document_template_contents_owner). */
    /* An element no page code made is named by its ordinal in the parse of its document's bytes. A fragment's
       parse at host time has no bytes of a document to count in, so its elements stay unnamed. */
    if (node->type == LXB_DOM_NODE_TYPE_ELEMENT && tree->fragment == NULL &&
        lxb_dom_interface_element(node)->creation.kind == LXB_DOM_ELEMENT_CREATION_NONE) {
        lxb_dom_element_creation_t *c = &lxb_dom_interface_element(node)->creation;

        DCHECK(tree->elements_named != UINT32_MAX, "a parse named more elements than its ordinal can count");
        c->ord = ++tree->elements_named;
        c->kind = LXB_DOM_ELEMENT_CREATION_PARSE;
    }
    if (node->owner_document->tags != tree->document->dom_document.tags)
        DFAIL("§13.2.6.1 created a node in a document whose name tables are not the parse's: a template the page "
              "adopted into another document while it was open on the stack of open elements. Build the token's "
              "names interned into that document at creation, and end tags matched against its elements by name");
    if (d->kind == DOM_PARSE_ROOT_PRIVATE) {
        DCHECK(!g_dom_capture || dom_node_is_flows(d->root),
               "a private §13.2.6 parse made a node after a fork came between it and its declaration: the tree "
               "is now older than the running flow's last fork, so lexbor captures the links into it while its "
               "own destroyer still frees it — the opener must hold the parse unforkable from declaration to "
               "release, as core/html/fragment_parser.c's feed does");
        return;
    }
    dom_cow_note_created(node);
}

/* HTML §13.2.6.1's create an element for a token, after its attributes are appended: the attribute change steps
   a shared parse's Document runs for them (core/html/event_handler_attribute.h). A private tree's owner runs
   them over its finished tree. */
void lxb_html_tree_element_created(lxb_html_tree_t *tree, lxb_dom_element_t *el)
{
    DCHECK(el != NULL && lxb_dom_interface_node(el)->parent == NULL,
           "§13.2.6.1 announced a created element that is missing or already in a tree");
    if (cow_tc_decl(tree)->kind == DOM_PARSE_ROOT_PRIVATE) return;
    event_handler_attribute_parser_created(el);
}

/* HTML §13.2.6.1 inserted `node` with DOM's insert (lexbor/html/tree.h), which captured the link itself: a shared
   parse's Document runs DOM §4.2.3 insert step 7.7 for it. A private tree's owner runs nothing here: its
   Document gets a realm only after the parse, and §13.4's temporary document's nodes reach a realm's tree only
   through DOM §4.2.3 insert. */
void lxb_html_tree_node_inserted(lxb_html_tree_t *tree, lxb_dom_node_t *node)
{
    DomParseDecl *d = cow_tc_decl(tree);

    DCHECK(node != NULL && node->parent != NULL, "§13.2.6 announced an insert of a node that is in no tree");
    /* The parse's own containment question, asked over dom_parse_declares: an insertion point inside a
       `<template>`'s content fragment is still this parse's tree. */
    DCHECK(dom_parse_declares(d, node->parent),
           "§13.2.6 inserted into a tree its parse never declared — the insertion point climbed out to a root "
           "that is not the Document this parse was opened on, so either the parse walked into somebody else's "
           "document or a `<template>`'s content fragment lost the host that reaches it");
    if (d->kind == DOM_PARSE_ROOT_SHARED)
        node_parser_insertion_steps(node);
}

/* HTML §13.2.6.1 flush pending text appends to `text` with DOM §4.10 replace data (offset its length, count 0):
   a shared parse's Document runs step 4, the characterData record with the data before the write. Steps 8-11 move
   no live range at offset = length with count 0, and a Text node has no step 12. A private tree's owner runs
   nothing, as for an insert.
   Named residual. Not covered: step 13, the children changed steps of the Text node's parent, which this
   parse's inserts (node_parser_insertion_steps) do not run either. Next diff: run DOM §4.2.3's children changed
   steps from both of the parser's writes. Absent, a component whose children changed steps react to text (a
   style or title element) sees a script's text writes and never the parser's. */
void lxb_html_tree_text_replacing(lxb_html_tree_t *tree, lxb_dom_character_data_t *text)
{
    lxb_dom_node_t *node = lxb_dom_interface_node(text);

    DCHECK(node->parent != NULL && dom_parse_declares(cow_tc_decl(tree), node->parent),
           "§13.2.6.1 flush pending text replaced the data of a Text node outside the tree its parse declared");
    if (cow_tc_decl(tree)->kind == DOM_PARSE_ROOT_PRIVATE) return;
    DCHECK(!g_cdata_hook || g_cow_ctx, CDATA_HOOK_NO_CTX);
    if (g_cdata_hook)
        g_cdata_hook(g_cow_ctx, node, (const char *)text->data.data, text->data.length);
}

void dom_cow_parse_discard(lxb_dom_node_t *node, DomParseRootKind kind)
{
    DOM_WRITE_OUTSIDE_LAYOUT(node);
    DCHECK(node != NULL && dom_is_attached(node) && node->first_child == NULL,
           "a parse's discard was asked for no node, a node in no tree, or a node that still has children");
    if (kind == DOM_PARSE_ROOT_SHARED && g_dom_capture) {
        lxb_dom_node_remove(node);
        return;
    }
    flow_running_tree_written();
    lxb_dom_node_destroy(node);
}

/* HTML §13.2.6.4.4's template start tag for a parse whose allow declarative shadow roots is true, which only a
   Document's own load sets (core/html/html_parse.h). The template the standard never inserts is owned by its
   creation record, which lxb_html_tree_node_created took on the running flow's delta. */
lxb_dom_node_t *lxb_html_tree_declarative_shadow_root(lxb_html_tree_t *tree, lxb_dom_node_t *host,
                                                      lxb_dom_element_t *template_element)
{
    DomParseDecl *d = cow_tc_decl(tree);

    DCHECK(d->kind == DOM_PARSE_ROOT_SHARED && dom_parse_declares(d, host),
           "a declarative shadow root was asked for by a private parse, or for a host outside the parse's tree — "
           "only a Document's load allows declarative shadow roots at the start tag");
    DCHECK(dom_claim_holds(lxb_dom_interface_node(template_element)),
           "HTML §13.2.6.4.4's template has no creation record: a parse outside any flow would leave the "
           "element the standard never inserts owned by nothing");
    return declarative_shadow_start_tag(host, template_element);
}

/* DOM §4.2.3 move steps 13 and 19-20: a removal's unlink and an insert's link, which lexbor captures, and none of
   remove's or insert's steps (see dom_cow.h).
   THE PAIR IS ASSERTED, in dev, through one file-static: a `_move_out` whose `_move_in` never came is a node
   taken out of the tree with no removing steps run for it, which is a leak of live tree from every walk in the
   engine and shows up nowhere. Nothing between the two can run the page's code (§4.2.3's steps 14-18 are slot
   assignment and live-range arithmetic, neither of which calls out), so ONE pointer is the whole state the
   invariant needs — and it is compiled out with the check it exists for. */
#if APICLIENT_DEV
static lxb_dom_node_t *g_move_in_flight;
#endif

void dom_cow_move_out(lxb_dom_node_t *node) {
    DCHECK(node != NULL, "§4.2.3's move was asked to take nothing out of a tree — `node` is non-nullable in the "
                         "algorithm's own signature");
    DCHECK(node->parent != NULL,
           "§4.2.3 move step 8 asserts oldParent is non-null and it is null — step 1's shadow-including-root "
           "test is what guarantees it, so reaching here with a parentless node means the member skipped it");
#if APICLIENT_DEV
    DCHECK(g_move_in_flight == NULL,
           "§4.2.3's move took a second node out of the tree while the first was still detached — the pair is "
           "one uninterrupted operation, so a nested move is a caller running two algorithms at once");
    g_move_in_flight = node;
#endif
    lxb_dom_node_remove(node);
}

void dom_cow_move_in(lxb_dom_node_t *parent, lxb_dom_node_t *node, lxb_dom_node_t *ref) {
    DCHECK(parent != NULL && node != NULL, "§4.2.3's move was asked to put nothing anywhere");
    DCHECK(node->parent == NULL,
           "§4.2.3 move step 19/20 ran on a node that is still in a tree — step 13's detach is what makes the "
           "slot steps between them recompute anything, so a move that skipped it inserts a node with two "
           "parents and a sibling chain that loops");
    DCHECK(ref == NULL || ref->parent == parent,
           "§4.2.3's move was given a reference child of another parent — step 3's NotFoundError is what keeps "
           "that out, and reaching here past it inserts into a tree the member never named");
#if APICLIENT_DEV
    DCHECK(g_move_in_flight == node,
           "§4.2.3's move put back a node its own step 13 never took out — the two halves are one operation "
           "over one node, and a mismatch is a removal whose removing steps nobody ran");
    g_move_in_flight = NULL;
#endif
    if (ref) lxb_dom_node_insert_before(ref, node);
    else     lxb_dom_node_insert_child(parent, node);
}

/* The baseline write: see dom_cow.h for the named residual it leaves. Lexbor captures the link and the unlink,
   so a baseline write time-travels like any other write. */
void dom_cow_append_baseline(lxb_dom_node_t *parent, lxb_dom_node_t *child) {
    DCHECKF(layout_job_alive() == 0,
            "a host-time BASELINE write was made while %zu layout jobs are alive — a driven job rests inside a "
            "flow's member call with a memo computed from the baseline this write changes, so its resume "
            "would serve answers about a tree that is gone; write the baseline before any flow runs",
            layout_job_alive());
    DCHECK(parent != NULL && child != NULL, "a baseline tree write was asked to put nothing anywhere");
    DCHECK(!quantum_slice_open(),
           "a BASELINE tree write was made while a flow held the thread — this entry exists for HOST TIME, "
           "before any flow, where there is no declared member for DOM §4.2.3's steps to be owed to and the "
           "tree being written is the one every flow starts from. A write from inside a slice is a FLOW's "
           "mutation: it must run core/dom/node_insert.h's machine, which runs §4.2.3's steps and records the "
           "member's own drain, and taking this door instead would silently skip an inserted <script>'s "
           "preparation, an <iframe>'s child navigable and a custom element's upgrade");
    lxb_dom_node_insert_child(parent, child);
    /* THE SAME ASSERTION THE APPEND CHOKEPOINT MAKES, kept because it is about where LEXBOR put the node and
       not about the hook: a caller that reads back the subtree it just placed is entitled to the same answer
       on both doors. */
    DCHECK(child->parent == parent && child->next == NULL,
           "a baseline tree write did not land where it was aimed — the caller reads the subtree back at this "
           "position, so a node that is not the parent's last child is a tree nobody built");
}

void dom_cow_discard_baseline(lxb_dom_node_t *node) {
    DCHECKF(layout_job_alive() == 0,
            "a host-time BASELINE write was made while %zu layout jobs are alive — a driven job rests inside a "
            "flow's member call with a memo computed from the baseline this write changes, so its resume "
            "would serve answers about a tree that is gone; write the baseline before any flow runs",
            layout_job_alive());
    if (!node) return;
    DCHECK(!quantum_slice_open(),
           "a BASELINE tree removal was made while a flow held the thread — see dom_cow_append_baseline for "
           "why this entry is host time's and why a flow's removal must run core/dom/node_remove.h's machine, "
           "which runs §4.2.3's removing steps");
    lxb_dom_node_remove(node);
    lxb_dom_node_destroy_deep(node);
}
/* dom_revert — the "DISCARD the running flow's writes -> baseline" twin of dom_unapply — is DELETED, and this
 * note is here because the deletion is the point rather than a tidy-up. It was the ONE caller's (flow_finish's)
 * private discard: the same per-entry restore dom_unapply already does, minus the stash into `cur`, plus
 * dom_release_created_all over the head and a blanket unapply of the whole installed chain. So a finishing flow
 * and an evicted one tore their document down through two different code paths that had to agree — and they had
 * already stopped agreeing, because the blanket unapply reverted the document all the way to the baseline even
 * when a SIBLING still held the chain, which the next switch-in then replayed in full.
 * A finish is now a switch-out followed by a release (engine.c's flow_finish), so the head goes through
 * dom_unapply + dom_buf_take and its creations die in dom_buf_free, and the chain through dom_base_release,
 * which walks the document down to the deepest segment that actually survives. ONE path, exercised by every
 * flow that finishes rather than only by an eviction no test reaches. */
/* per-entry UNAPPLY (flow -> parked): stash the flow's value into cur, restore the baseline. */
bool dom_cow_restoring(void) { return g_dom_restoring > 0; }

/* A restore links an entry's node where the delta's order leaves it in no tree, beside a reference child of the
   parent it aims at, and unlinks one its parent lists. A node another parent still lists is a later link of it
   that went uncaptured, which replaying this entry would give two parents. */
#define DOM_RESTORE_LINKABLE(u) \
    DCHECKF(!dom_is_attached((u)->node) && (u)->node->prev == NULL && (u)->node->next == NULL && \
                ((u)->next == NULL || (u)->next->parent == (u)->parent), \
            "the delta's restore of a kind-%d entry links node %p under %p (reference child %p, whose parent is " \
            "%p) while the node is still in a tree (parent %p, prev %p, next %p): a later link of it was not " \
            "captured", (u)->kind, (void *)(u)->node, (void *)(u)->parent, (void *)(u)->next, \
            (void *)((u)->next ? (u)->next->parent : NULL), (void *)(u)->node->parent, (void *)(u)->node->prev, \
            (void *)(u)->node->next)
#define DOM_RESTORE_LINKED(u) \
    DCHECKF(dom_is_attached((u)->node) && (u)->node->parent == (u)->parent, \
            "the delta's restore of a kind-%d entry left node %p with parent %p, where it aimed at %p", \
            (u)->kind, (void *)(u)->node, (void *)(u)->node->parent, (void *)(u)->parent)
#define DOM_RESTORE_UNLINKABLE(u) \
    DCHECKF(dom_is_attached((u)->node), \
            "the delta's restore of a kind-%d entry unlinks node %p, which no parent's child list holds (parent " \
            "pointer %p)", (u)->kind, (void *)(u)->node, (void *)(u)->node->parent)

static void dom_unapply_entry_body(DomUndo *u);
static void dom_unapply_entry(DomUndo *u) { g_dom_restoring++; dom_unapply_entry_body(u); g_dom_restoring--; }
static void dom_unapply_entry_body(DomUndo *u) {
    if (u->kind == 0) {
        lxb_dom_attr_t *a = dom_attr_get_ns(u->el, u->ns, u->name);
        size_t vl = 0; const lxb_char_t *c = a ? lxb_dom_attr_value(a, &vl) : NULL;
        free(u->cur); u->cur = NULL; u->cur_len = 0; u->cur_had = a ? 1 : 0;   /* stash the flow's attr value */
        /* AND THE NODE, for the same reason the baseline side holds one: the attribute the FLOW put here
           may be a different Attr from the baseline's, and the page may be holding it. */
        u->cur_attr = a; u->cur_attr_next = a ? a->next : NULL;
        if (c) { u->cur = reclaim_malloc(vl ? vl : 1); CHECK(u->cur, "dom-cow-oom: parked flow attr snapshot malloc failed — apply would lose the flow's DOM write"); memcpy(u->cur, c, vl); u->cur_len = vl; }
        if (u->had) attr_put(u, u->attr, u->attr_next, u->old, u->old_len);
        else attr_drop(u);
    } else if (u->kind == 7) {
        lxb_dom_attr_t *a = lxb_dom_interface_attr(u->node);
        size_t vl = 0; const lxb_char_t *c = lxb_dom_attr_value(a, &vl);
        free(u->cur); u->cur = NULL; u->cur_len = 0; u->cur_had = 1;       /* stash the flow's bytes */
        if (c) { u->cur = reclaim_malloc(vl ? vl : 1);
                 CHECK(u->cur, "dom-cow-oom: parked detached-attribute snapshot malloc failed");
                 memcpy(u->cur, c, vl); u->cur_len = vl; }
        dom_attr_set_value(a, (const char *)(u->old ? u->old : (lxb_char_t *)""), u->old_len);   /* baseline back */
    } else if (u->kind == 3) {
        lxb_dom_character_data_t *cd = lxb_dom_interface_character_data(u->node);
        free(u->cur); u->cur_len = cd->data.length; u->cur_had = 1;       /* stash the flow's text */
        u->cur = reclaim_malloc(u->cur_len ? u->cur_len : 1);
        CHECK(u->cur != NULL, "dom-cow-oom: the parked character-data snapshot failed — apply would lose the "
                              "flow's text write");
        if (u->cur_len) memcpy(u->cur, cd->data.data, u->cur_len);
        lxb_dom_character_data_replace(cd, u->old, u->old_len, 0, cd->data.length);   /* baseline back */
    } else if (u->kind == 8) {
        /* Stash the flow's node document, restore the baseline's — the same shape every other kind has, and the
           reason the entry holds two: a parked flow resumes into the document IT adopted the node into. */
        u->doc_cur = u->node->owner_document;
        u->node->owner_document = u->doc_old;
        /* AND THE NAMES, because a name id is per-document state that the pointer alone does not carry. A
           flow's `d = createHTMLDocument(); d.body.appendChild(el)` interns `el`'s namespace, prefix, local
           name and every attribute's four into `d`'s hashes; parking restores `el` to the baseline document
           and kind 5 then DESTROYS `d`, hashes and all. Without this the baseline's own element would name
           freed entries — the delta's revert would be what created the dangling id. Re-interning the bytes
           dedupes to the entries the baseline already held, so the restore is byte-identical. */
        dom_import_node_names(u->doc_old, u->doc_cur, u->node);
        /* THE BYTES NEED NO MIRROR, and this is the assertion that states it rather than the silence that
           would look identical. The names had to move because a name id is an address into ONE document's
           hashes; a node's own storage does not, because every document in this agent allocates out of the
           SAME arenas (core/dom/node_heap.h) — so the kind-5 destroy of `d` cannot free the bytes the baseline
           element sits in, whichever document the pointer above names. */
        DCHECK(dom_storage_owned_by(u->doc_old, u->node),
               "the delta's revert put a node back in a document whose arenas are not the ones its bytes are "
               "in — kind 5 then destroys the document the flow created, and this node would be freed with it");
    } else if (u->kind == 1 && !u->detached) {
        u->parent = lxb_dom_interface_node(u->node)->parent;              /* remember re-insert position */
        u->next = lxb_dom_interface_node(u->node)->next;
        DOM_RESTORE_UNLINKABLE(u);
        g_dom_index_apart += u->index_apart;
        lxb_dom_node_remove(u->node); u->detached = 1;
        g_dom_index_apart -= u->index_apart;
    } else if (u->kind == 2 && !u->reinserted) {
        /* the baseline HAD this node and this flow removed it: parking restores the baseline. */
        DOM_RESTORE_LINKABLE(u);
        g_dom_index_apart += u->index_apart;
        if (u->next) lxb_dom_node_insert_before(u->next, u->node);
        else if (u->parent) lxb_dom_node_insert_child(u->parent, u->node);
        g_dom_index_apart -= u->index_apart;
        DOM_RESTORE_LINKED(u);
        u->reinserted = 1;
    } else if (u->kind == 9) {
        document_name_index_element(u->index_doc, u->el, -u->sign);
    }
}
/* per-entry APPLY (parked -> flow): restore the flow's value over the baseline. */
static void dom_apply_entry_body(DomUndo *u);
static void dom_apply_entry(DomUndo *u) { g_dom_restoring++; dom_apply_entry_body(u); g_dom_restoring--; }
static void dom_apply_entry_body(DomUndo *u) {
    if (u->kind == 0) {
        if (u->cur_had) attr_put(u, u->cur_attr, u->cur_attr_next, u->cur, u->cur_len);
        else attr_drop(u);
    } else if (u->kind == 7 && u->cur_had) {
        dom_attr_set_value(lxb_dom_interface_attr(u->node),
                           (const char *)(u->cur ? u->cur : (lxb_char_t *)""), u->cur_len);
    } else if (u->kind == 3 && u->cur_had) {
        lxb_dom_character_data_t *cd = lxb_dom_interface_character_data(u->node);
        lxb_dom_character_data_replace(cd, u->cur, u->cur_len, 0, cd->data.length);   /* the flow's text back */
    } else if (u->kind == 8) {
        u->node->owner_document = u->doc_cur;
        dom_import_node_names(u->doc_cur, u->doc_old, u->node);   /* the mirror — see the unapply arm */
        DCHECK(dom_storage_owned_by(u->doc_cur, u->node),
               "the delta's apply moved a node into a document whose arenas are not the ones its bytes are in");
    } else if (u->kind == 2 && u->reinserted) {
        /* resuming the flow: it had removed this node, so take it back out. */
        DOM_RESTORE_UNLINKABLE(u);
        g_dom_index_apart += u->index_apart;
        lxb_dom_node_remove(u->node); u->reinserted = 0;
        g_dom_index_apart -= u->index_apart;
    } else if (u->kind == 9) {
        document_name_index_element(u->index_doc, u->el, u->sign);
    } else if (u->kind == 1 && u->detached) {
        DOM_RESTORE_LINKABLE(u);
        g_dom_index_apart += u->index_apart;
        if (u->next) lxb_dom_node_insert_before(u->next, u->node);
        else if (u->parent) lxb_dom_node_insert_child(u->parent, u->node);
        g_dom_index_apart -= u->index_apart;
        DOM_RESTORE_LINKED(u);
        u->detached = 0;
    }
}
/* apply a base chain FORWARD (deepest ancestor first, then up); unapply is the mirror. NULL-safe (flat delta). */
/* THE BASE CHAIN IS WALKED, NOT RECURSED. These two ran on every context switch, once per shared base segment,
   and the chain's depth is the fork depth — so a deeply forked frontier put an unbounded C recursion on the
   hottest path the scheduler has. All recursion is banned here for one reason: C stack cannot be suspended,
   parked or resumed, and a switch that cannot be interrupted mid-way is a switch that cannot time-travel. That
   neither of these runs any of the page's code makes no difference.
   UNAPPLY is head-first, so it is a plain loop. APPLY is deepest-ancestor-first, which the recursion got by
   unwinding; it gets it here by REVERSING the base pointers in place, walking forward, and reversing them back
   — O(depth), no allocation, and nothing to fail on a path where a failed allocation would corrupt the swap. */
/* How deep a chain is — the number of forks behind it, never the number of entries — read from its top segment. */
static int dom_seg_depth(const DomSeg *s) { return s ? s->depth : 0; }

/* The deepest segment BOTH chains hold. Pointer identity is the whole test: a segment is frozen once and never
   written again, so two chains that reach the same pointer agree about everything from there down. */
static DomSeg *dom_seg_common(DomSeg *a, DomSeg *b, BookSpan *span)
{
    int da = dom_seg_depth(a), db = dom_seg_depth(b);
    while (da > db) { a = a->base; da--; BOOK_UNITS(span, 1); }
    while (db > da) { b = b->base; db--; BOOK_UNITS(span, 1); }
    while (a != b) { a = a->base; b = b->base; BOOK_UNITS(span, 2); }
    return a;
}

/* Apply `s` down to (not including) `stop`, deepest-first. `stop` stands in for NULL as the end of the part
   being reversed, so the shared suffix below it is not touched at all — not read, not written, not walked.
   UNAPPLY is head-first, so it is a plain loop. APPLY is deepest-ancestor-first, which a recursion would get by
   unwinding; it gets it here by REVERSING the base pointers in place, walking forward, and reversing them back
   — O(depth), no allocation, and nothing to fail on a path where a failed allocation would corrupt the swap.
   All recursion is banned here for one reason: C stack cannot be suspended, parked or resumed, and a switch
   that cannot be interrupted mid-way is a switch that cannot time-travel. */
static void dom_apply_seg_until(DomSeg *s, DomSeg *stop)
{
    DomSeg *prev = stop, *cur = s, *next;

    while (cur != stop) { next = cur->base; cur->base = prev; prev = cur; cur = next; }
    cur = prev; prev = stop;
    while (cur != stop) {
        for (int i = 0; i < cur->n; i++) dom_apply_entry(&cur->e[i]);
        next = cur->base; cur->base = prev; prev = cur; cur = next;
    }
}

/* Make `want` the installed chain: the ONE place the document's applied state changes, and the reason a switch
   between two related flows costs what they DIVERGED by rather than everything either of them has done. */
static void dom_install_chain(DomSeg *want)
{
    BookSpan span;
    DomSeg *common, *s;

    BOOK_BEGIN(&span, BOOK_DOM_INSTALL);
    common = dom_seg_common(g_dom_installed, want, &span);

    /* THE DOCUMENT MAY NOT MOVE UNDER A CAPTURE'S READ, AND THIS IS THE ONE PLACE IT COULD.
       A producer reads an element, an attribute node or a byte pointer off the live tree and writes it into an
       entry, and the ONE thing that can run between those two is a SALE: dom_undo_push and the copies around
       it ask reclaim_malloc/realloc, which pages the frontier's tail out, and dom_base_release walks the chain
       down to the deepest segment that survives it. Reaching here from inside one is impossible — the segment
       the document is SHOWING is the running flow's own base, every flow holds one counted reference on its
       base and every segment one on its base, so a segment two chains reach has a refcount of at least 2, and
       a release's dying prefix stops at the first segment whose refcount is not 1. That is a proof about
       refcounts, which is exactly the kind of statement that stops being true without anyone noticing, so it
       is held here rather than restated at each read. If this fires, the entry that producer is about to write
       names a node from a timeline the document no longer shows — and, because a dying segment DESTROYS the
       nodes its entries created, quite possibly one that no longer exists, which the next swap re-attaches. */
    DCHECK(g_dom_capturing == 0,
           "the applied DOM chain moved while this file was standing on a read of the document — the entry "
           "about to be written names tree from another flow's timeline, or tree the dying segment just "
           "destroyed, and every context switch from then on replays it");
    for (s = g_dom_installed; s != common; s = s->base)      /* head-first, as unapply always is */
        for (int i = s->n - 1; i >= 0; i--) dom_unapply_entry(&s->e[i]);
    dom_apply_seg_until(want, common);
    g_dom_installed = want;
    BOOK_END(&span);
}

/* drop a chain reference: refcount--, free the segment's entries (parked: old/cur held) when it hits 0, recurse. */
/* WHAT THE DOCUMENT'S CHAIN IS HOLDING — the same pair the heap chain reports, counted at the same two points
   (the fork that freezes a segment and this unref), and reported beside it because a per-flow delta that is
   never released looks identical in the two halves and has to be told apart by which number climbs. */
static long g_dom_seg_live, g_dom_seg_entries_live;
void dom_cow_chain_stats(long *segs, long *entries) {
    if (segs) *segs = g_dom_seg_live;
    if (entries) *entries = g_dom_seg_entries_live;
}
long dom_cow_chain_bytes(void) {
    return g_dom_seg_live * (long)sizeof(DomSeg) + g_dom_seg_entries_live * (long)sizeof(DomUndo);
}
long dom_cow_head_bytes(int cap) { return (long)cap * (long)sizeof(DomUndo); }

static void dom_entry_serial(const DomUndo *u, DomSerialCensus *out) {
    DCHECK(u->kind >= 0 && u->kind < DOM_UNDO_KINDS, "a DOM undo entry's kind is outside the census's rows");
    out->kinds[u->kind]++;
    if (u->name) out->str_bytes += (long)strlen(u->name);
    if (u->ns) out->str_bytes += (long)strlen(u->ns);
    if (u->prefix) out->str_bytes += (long)strlen(u->prefix);
    if (u->kind == 0 || u->kind == 3) out->str_bytes += (long)u->old_len + (long)u->cur_len;
    if (dom_entry_created_root(u) && u->kind == 4) {
        const lxb_dom_node_t *root = u->node, *n = root;
        while (n) {
            out->created_nodes++;
            if (node_is_chardata(n))
                out->created_text_bytes += (long)lxb_dom_interface_character_data(n)->data.length;
            if (n->first_child) { n = n->first_child; continue; }
            while (n != root && !n->next) n = n->parent;
            n = n == root ? NULL : n->next;
        }
    }
}

void dom_cow_serial_census(const void *head, int n, const void *base, DomSerialCensus *out) {
    memset(out, 0, sizeof *out);
    out->head = n;
    for (int i = 0; i < n; i++) dom_entry_serial(&((const DomUndo *)head)[i], out);
    out->head_bytes = out->str_bytes + out->created_nodes * 64 + out->created_text_bytes;
    for (const DomSeg *s = base; s != NULL; s = s->base) {
        out->segs++;
        out->chain += s->n;
    }
}
/* THE DOM CALL-SITE CENSUS — see dom_site_note for what each number is, which arm of the push raises it, and
   the two identities that hold between them. All four are LIFETIME COUNTS over this session. */
void dom_cow_site_stats(long *writes, long *sited, long *unsited, long *sites) {
    if (writes)  *writes  = g_dom_site_writes;
    if (sited)   *sited   = g_dom_site_sited;
    if (unsited) *unsited = g_dom_site_unsited;
    if (sites)   *sites   = g_dom_site_n;
}
/* AND WHICH SITES ONE FLOW RAN — see dom_site_note for what each number is and which arm raises it. All three
   are LIFETIME COUNTS over this session, like the four above and for the same reason, so any of them may be
   differenced across two samples; `setsSeen` is a HIGH-WATER MARK on top of that. Deliberately NOT a gauge of
   the running flow's own set: that number falls at every switch and would be the one row on this line a reader
   could difference into nonsense. */
void dom_cow_site_set_stats(long *folds, long *repeats, long *sets_seen) {
    if (folds)     *folds     = g_dom_site_folds;
    if (repeats)   *repeats   = g_dom_site_repeats;
    if (sets_seen) *sets_seen = g_dom_setseen_n;
}
/* The keyed captures' asks and arms — see dom_cow.h. */
void dom_cow_keyed_stats(long asks[DOM_COW_KEYED_CLASSES], long own[DOM_COW_KEYED_CLASSES],
                         long held[DOM_COW_KEYED_CLASSES], long pushed[DOM_COW_KEYED_CLASSES]) {
    for (int k = 0; k < DOM_KEYED_N; k++) {
        asks[k] = g_dom_keyed_asks[k]; own[k] = g_dom_keyed_own[k];
        held[k] = g_dom_keyed_held[k]; pushed[k] = g_dom_keyed_pushed[k];
    }
}

static void dom_seg_unref(DomSeg *s) {
    while (s && --s->refcount <= 0) {
        DomSeg *base = s->base;
        /* THE DOCUMENT MAY NOT BE SHOWING WHAT IS ABOUT TO BE FREED — the heap half asserts the same thing at
           the same point and for the same reason. `g_dom_installed` holds no reference, so a refcount reaching
           zero says nothing about whether the segment is applied, and here the consequence is worse than a
           dangling pointer: dom_release_created_all destroys the nodes a segment's entries created, and a
           segment still applied has those nodes IN THE TREE. dom_base_release is what brings the document down
           to the deepest survivor first. */
        DCHECK(s != g_dom_installed,
               "a frozen DOM segment was freed while the document was still SHOWING it — the nodes it created "
               "are live tree, its writes stay standing in the baseline, and the installed chain points into "
               "freed memory");
        g_dom_seg_live--; g_dom_seg_entries_live -= s->n;
        cold_dom_seg_freed(s);
        dom_release_created_all(s->e, s->n);
        for (int i = 0; i < s->n; i++) { DomUndo *u = &s->e[i];
            free(u->ns); free(u->prefix); free(u->name); free(u->old); free(u->cur); }
        free(s->e); free(s->newsites); free(s);
        s = base;
    }
}
/* UNAPPLY (flow -> parked): head reverse, then the shared base chain. Restores the baseline DOM. */
void dom_unapply(void) {
    /* THE HEAD IS THE OTHER HALF OF dom_install_chain'S CHECK, and it needs its own because the head is taken
       down WITHOUT going through the chain walk: a producer standing on a read while its own flow's writes are
       reverted would record the baseline it is being restored to as the value it saw. Unreachable — a producer
       is a straight line through this file with no scheduler entry in it — which is why it is asserted rather
       than arranged. */
    DCHECK(g_dom_capturing == 0,
           "the running flow's DOM head was unapplied while this file was standing on a read of the document — "
           "the entry about to be written records the baseline the unapply just restored as the value the flow "
           "had, and the apply that resumes this flow writes it back as its own");
    /* ONLY THE HEAD. The base chain stays applied and `g_dom_installed` says so — the incoming flow's apply
       decides how much of it actually has to move, which for a sibling is none of it. */
    for (int i = g_dom_undo_n - 1; i >= 0; i--) dom_unapply_entry(&g_dom_undo[i]);
    dom_held_reset(false);   /* the head is about to be detached; dom_flow_rebuild re-derives the index */
    /* THE SITE SET GOES DOWN WITH THE HEAD IT WAS DERIVED FROM. It is a cache of head-plus-chain and the head
       is about to be detached, so from here until the next dom_apply there is no running flow for it to be the
       set OF. Marked rather than merely stale: dom_site_note asserts on this, so a sited write in the window
       names itself instead of folding a page's name into whoever ran last. */
    g_dom_flow_valid = 0;
    DCHECK(g_dom_installed == g_dom_base,
           "the applied chain is not the running flow's — a base was loaded or taken without going through "
           "dom_apply, so the document is showing a chain nobody is running");
}
/* REBUILD THE RUNNING FLOW'S SITE SET from the two things that already travel with the flow — the chain the
   base load just installed and the head the buf load just attached. Called from dom_apply and nowhere else,
   because dom_apply is the one line that means "this flow is the running one now".
   IT IS A DERIVATION AND THE CACHE IS CHECKED AGAINST IT, which is the only reason the cache is allowed to
   exist: each segment carries the accumulated digest of everything at and below it, and the walk here recomputes
   that same number out of the per-segment name lists. A cached value that drifts from its own derivation is the
   defect this file would otherwise have no way to see, since both halves render as a plausible 64-bit number.
   COST. O(distinct names below) plus O(head entries), and the second of those is a pass dom_apply is already
   making. It is NOT O(delta): a name is stored in the one segment of this chain that first saw it, so the walk
   reads each member once however many entries carried it. The head is short by construction — a fork empties it. */
static void dom_flow_rebuild(void)
{
    DomSeg *s;
    uint64_t chain;
    int i;

    g_dom_flow_n = 0; g_dom_flow_zero = 0; g_dom_flow_digest = 0; g_dom_flow_new_n = 0;
    if (g_dom_flow_cap) memset(g_dom_flow_tab, 0, g_dom_flow_cap * sizeof *g_dom_flow_tab);
    for (s = g_dom_base; s; s = s->base)
        for (i = 0; i < s->n_newsites; i++)
            dom_flow_add(s->newsites[i], 0);   /* frozen already: not the next fork's to hand over */
    chain = g_dom_flow_digest;
    DCHECK(g_dom_base == NULL || chain == g_dom_base->digest,
           "a frozen DOM chain's cached site digest is not what its own name lists fold to — the cache each "
           "segment carries and the walk that rebuilds it have diverged, so a flow's identity depends on which "
           "of the two a reader asked, and a switched-in sibling is standing in a set its parent never had");
    for (i = 0; i < g_dom_undo_n; i++)
        if (g_dom_undo[i].sited)
            dom_flow_add(g_dom_undo[i].site, 1);   /* the head is what the next fork freezes */
    /* The held-key index over the head just replayed; a key with two entries keeps its first, which is the one
       holding the baseline. */
    dom_held_reset(true);
    for (i = 0; i < g_dom_undo_n; i++)
        if (dom_keyed_of(g_dom_undo[i].kind) >= 0) dom_held_add(i);
    /* THE DOCUMENT IS STILL SHOWING THE FLOW dom_apply JUST INSTALLED. This walk is the first thing in
       dom_apply that ASKS THE ALLOCATOR — the set tables grow — and an ask can sell a flow, whose release walks
       the frozen chain and can bring the document down to a surviving segment. It cannot reach this flow's
       chain (the running flow holds a reference on every segment of it, so none of them can reach refcount
       zero, and engine_reclaim_tail asserts the sale never takes the running flow), and that is an argument
       rather than a check everywhere else it is made. Here it is the check: dom_unapply asserts the same
       equality at the other end of the same pair. */
    DCHECK(g_dom_installed == g_dom_base,
           "the document stopped showing the running flow's chain while its site set was being rebuilt — the "
           "only thing between the apply above and here that can move it is a sale taken from this walk's own "
           "allocation, which means a segment this flow still names was released under it");
    g_dom_flow_valid = 1;
}

/* APPLY (parked -> flow): base chain forward (deepest first), then the head on top. */
void dom_apply(void) {
    dom_install_chain(g_dom_base);
    for (int i = 0; i < g_dom_undo_n; i++) dom_apply_entry(&g_dom_undo[i]);
    /* LAST, AND AFTER THE REPLAY, for dom_undo_push's own reason one level up: this walk asks the allocator
       (the set tables grow) and an ask can SELL A FLOW, which frees other flows' segments. By here the document
       is showing this flow's writes and nothing below is read again. */
    dom_flow_rebuild();
}
/* FORK the DOM delta: freeze the running flow's HEAD into a shared immutable base segment that BOTH the running
   flow and a snapshot-forked sibling reference (refcount 2) — the sibling SHARES the parent's O(N) DOM delta
   instead of copying it. Head is applied, so UNAPPLY it to parked state (values -> cur, DOM -> baseline), freeze
   that, then RE-APPLY so the running flow continues byte-identically.
   CAPTURE IS NO LONGER SUSPENDED ACROSS THE ROUND TRIP, and the deletion is the point. It was `g_dom_capture =
   0` restored at the end, justified as "defensive symmetry with the heap fork ... so no re-capture, but the
   guard documents+enforces the invariant" — a guard for a hazard the same sentence says does not exist, and
   one that ENFORCED nothing: had the round trip ever reached a producer, clearing the flag would have made the
   entry silently vanish. The invariant is now the assert at dom_undo_push, which crashes there instead.
   Returns the shared base. */
void *dom_cow_fork(void) {
    /* A head holding no entry and introducing no site name has nothing to freeze, so the sibling takes one
       reference on the running flow's base, as cow_delta_fork does for an empty heap head. A chain's depth then
       counts the forks that wrote the document, which is what dom_install_chain walks at every switch. */
    if (g_dom_undo_n == 0 && g_dom_flow_new_n == 0) {
        DCHECK(g_dom_installed == g_dom_base,
               "a DOM fork found the document showing a chain other than the running flow's base — the sibling "
               "would share a base whose state is not what the document holds");
        DCHECK(g_dom_flow_digest == (g_dom_base ? g_dom_base->digest : 0),
               "a DOM fork over an empty head found the running flow's site digest differing from its base's — "
               "the head introduced no name, so the two are one set");
        if (g_dom_base) g_dom_base->refcount++;
        return g_dom_base;
    }
    /* ASKED BEFORE THE UNAPPLY, because this allocation can SELL A FLOW (solver/reclaim.h) and a sale walks
       the frozen document chain. Between the unapply below and the re-apply at the end, the running flow's
       head is half-taken-down and the document shows a tree no entry describes; nothing in this file is
       written to meet a re-entry there. The seg's three fields are all readable now, so there is nothing the
       later position bought. */
    DomSeg *seg = reclaim_malloc(sizeof(DomSeg));
    uint64_t *newsites = NULL;
    int n_newsites = g_dom_flow_new_n;

    CHECK(seg, "dom-cow-oom: fork segment alloc failed — a shared DOM delta would be corrupted");
    /* THE SITE NAMES THIS HEAD INTRODUCED, COPIED BEFORE THE UNAPPLY FOR THE REASON THE SEGMENT ITSELF IS
       ALLOCATED BEFORE IT: this ask can sell a flow too, and between the unapply below and the re-apply at the
       end the running flow's head is half-taken-down. Both asks are up here so that the round trip contains
       none of them.
       THIS IS THE WHOLE OF WHAT MAKES A FORK CARRY THE SET. The sibling holds `seg` by POINTER — refcount 2 —
       so it inherits these names and every name below them without anything being copied per arm and without
       engine.c knowing this census exists. A sibling cannot change its identity by branching because branching
       is not an operation on the set at all. */
    if (n_newsites) {
        newsites = reclaim_malloc((size_t)n_newsites * sizeof *newsites);
        CHECK(newsites, "dom-cow-oom: fork site-name copy failed — the frozen segment would under-report which "
                        "names it introduced, and every flow that shares it would read a set with members "
                        "missing, which is two surfaces reading as one");
        memcpy(newsites, g_dom_flow_new, (size_t)n_newsites * sizeof *newsites);
    }
    /* The segment keeps its entry count, not the head's doubled capacity: a frozen log is never appended to, and
       every flow standing on the segment holds it, so the head's first capacity alone (64 entries) would stand
       for each frozen segment however few entries it froze. A shrink asks nothing to sell. A head that introduced
       site names and holds no entry freezes no array. */
    g_dom_undo = dom_buf_fit(g_dom_undo, g_dom_undo_n, &g_dom_undo_cap);
    for (int i = g_dom_undo_n - 1; i >= 0; i--) dom_unapply_entry(&g_dom_undo[i]);
    seg->e = g_dom_undo; seg->n = g_dom_undo_n; seg->base = g_dom_base; seg->refcount = 2;   /* running flow + sibling */
    seg->depth = dom_seg_depth(seg->base) + 1;
    seg->newsites = newsites; seg->n_newsites = n_newsites; seg->digest = g_dom_flow_digest;
    /* THE CACHE AGAINST ITS OWN DERIVATION, at the one moment both are in one hand. dom_flow_rebuild makes the
       same comparison from the other end — it folds the chain and checks the cache — and this is the write that
       would have put a wrong number there. */
    DCHECK(seg->digest == ((seg->base ? seg->base->digest : 0) ^ dom_sites_fold(newsites, n_newsites)),
           "a DOM fork froze a segment whose cached site digest is not the chain below it folded with the names "
           "this head introduced — the running flow's live digest and the set it is supposed to be the digest "
           "OF have diverged, so every flow that shares this segment inherits an identity nobody can re-derive");
    g_dom_flow_new_n = 0;   /* they belong to the frozen segment now; the fresh head introduces none yet */
    g_dom_seg_live++; g_dom_seg_entries_live += seg->n;
    g_dom_undo = NULL; g_dom_undo_n = 0; g_dom_undo_cap = 0;   /* fresh empty head for the running flow */
    g_dom_loads++;
    dom_held_reset(true);
    g_dom_base = seg;
    g_dom_installed = seg;   /* the frozen head belongs to the applied chain now, not to anyone's head */
    for (int i = 0; i < seg->n; i++) dom_apply_entry(&seg->e[i]);   /* re-apply head -> running flow continues */
    return seg;
}
/* Take / install the shared BASE chain alongside the head (a flow's full DOM delta is head + base chain). */
void *dom_base_take(void) { void *b = g_dom_base; g_dom_base = NULL; g_dom_loads++; return b; }
void dom_base_load(void *base) { g_dom_base = (DomSeg *)base; g_dom_loads++; }
/* RELEASE one flow's reference on the document's frozen chain — the DOM twin of cow_delta_release, and the same
   walk for the same reason. The document comes back down to the deepest segment that SURVIVES the release and
   no further: a segment a sibling still holds stays applied (a switch to that sibling then costs nothing), and a
   dying one is unapplied BEFORE dom_seg_unref destroys the nodes its entries created — which, unlike the heap
   half, is not merely a dangling pointer but live tree being freed out of the document. */
void dom_base_release(void *base) {
    DomSeg *surv, *s;

    if (!base) return;
    for (surv = (DomSeg *)base; surv && surv->refcount == 1; surv = surv->base) ;
    for (s = (DomSeg *)base; s != surv; s = s->base)
        if (s == g_dom_installed) { dom_install_chain(surv); break; }
    dom_seg_unref((DomSeg *)base);
}
/* dom_base_ref — "add ONE ref (each orphan forks the document flow's shared DOM delta)" — is DELETED, and it
 * is deleted BECAUSE of the proof above rather than because it was unused. No orphan does that: an orphan flow
 * is seeded with no base and takes one only by forking, which is dom_cow_fork, so the sentence was accurate
 * about the design and wrong about this tree — and nothing in the engine has ever called it. What it left
 * behind was a hole in the arithmetic dom_install_chain now asserts on: with it gone, a DomSeg's refcount is
 * exactly the number of flows whose `dom_base` names it plus the number of segments whose `base` names it, and
 * both of those are written in this file. An exported function that can raise a refcount from outside makes
 * that equation something no reader can check. */
/* Free a parked DOM delta buffer — and the nodes the flow CREATED go with it. The comment here used to read
   "its nodes stay detached, owned by the doc", which was the leak stated as if it were a design. */
void dom_buf_free(void *buf, int n) {
    DomUndo *b = (DomUndo *)buf;
    dom_release_created_all(b, n);
    for (int i = 0; i < n; i++) {
        free(b[i].ns); free(b[i].prefix); free(b[i].name); free(b[i].old); free(b[i].cur);
    }
    free(b);
}
/* dom_buf_snapshot (the O(delta) selective COPY of a continuation's DOM attribute delta) is DELETED: its sole
   caller (flow_defer_callback) now SHARES the delta via dom_cow_fork's refcounted immutable base segment —
   O(1), and it carries the inserted-node (kind-1) entries the copy dropped as pointer-fragile. */
void *dom_buf_take(int *n, int *cap) {
    void *b = g_dom_undo;

    *n = g_dom_undo_n; *cap = g_dom_undo_cap;
    g_dom_undo = NULL; g_dom_undo_n = 0; g_dom_undo_cap = 0;
    g_dom_loads++;
    dom_held_reset(true);
    return b;
}
/* A loaded head's keys are indexed by the dom_apply that shows it (dom_flow_rebuild). */
void dom_buf_load(void *buf, int n, int cap) {
    g_dom_undo = (DomUndo *)buf; g_dom_undo_n = n; g_dom_undo_cap = cap;
    g_dom_loads++;
    dom_held_reset(n == 0);
}
void *dom_buf_fit(void *buf, int n, int *cap)
{
    DomUndo *fit;

    DCHECKF(cap != NULL && n >= 0 && n <= *cap && (buf == NULL) == (*cap == 0),
            "a DOM head of %d entries was fitted with capacity %d, or its array and its capacity disagree", n,
            cap ? *cap : -1);
    if (n == 0) {
        free(buf);
        *cap = 0;
        return NULL;
    }
    if (n == *cap) return buf;
    fit = realloc(buf, (size_t)n * sizeof *fit);
    if (fit == NULL) return buf;
    *cap = n;
    return fit;
}
const void *dom_buf_current(int *n, int *cap)
{
    if (n) *n = g_dom_undo_n;
    if (cap) *cap = g_dom_undo_cap;
    return g_dom_undo;
}

/* ---- The cross-session form — see dom_cow.h's DomCowCross ---------------------------------------------------
 * A record is unsigned LEB128 numbers and length-led byte runs (a run's lead is 0 for none, one more than its
 * length otherwise): the trees the entries created, each node led by its parent's place in its tree; then the
 * entries in order, each node named by its name and each attribute by its name or by its element and index; then,
 * for a frozen segment, the site names it introduced and its digest. Nothing in it is a pointer, so a process of
 * the same build reads it against its own seal. */

bool dom_cow_baseline_shown(void) { return g_dom_installed == NULL && g_dom_undo == NULL && g_dom_undo_n == 0; }

void dom_cow_install_baseline(void)
{
    DCHECK(g_dom_undo == NULL && g_dom_undo_n == 0 && g_dom_base == NULL,
           "the document's baseline was asked for while a flow's DOM head or chain is loaded — the switch-out "
           "takes both, so a flow is still switched in");
    dom_install_chain(NULL);
}

int dom_cow_seg_count(const void *seg) { return ((const DomSeg *)seg)->n; }
const void *dom_cow_seg_below(const void *seg) { return ((const DomSeg *)seg)->base; }

/* `refusable`: a refused growth sets `refused` and writes nothing more (DomCowCross.refusable). */
typedef struct { uint8_t *b; size_t n, cap; bool refusable, refused; } DomXOut;
static void dx_put(DomXOut *o, const void *p, size_t k)
{
    if (o->refused) return;
    if (o->n + k > o->cap) {
        size_t cap = o->cap ? o->cap : 256;
        uint8_t *b;

        while (cap < o->n + k) cap *= 2;
        b = realloc(o->b, cap);
        if (b == NULL && o->refusable) { o->refused = true; return; }
        CHECK(b != NULL, "dom-cow: OOM writing a DOM delta's cross-session form");
        o->b = b;
        o->cap = cap;
    }
    if (k) memcpy(o->b + o->n, p, k);
    o->n += k;
}
static void dx_num(DomXOut *o, uint64_t v)
{
    uint8_t b[10];
    int k = 0;

    do { b[k] = (uint8_t)(v & 0x7f); v >>= 7; if (v) b[k] |= 0x80; k++; } while (v);
    dx_put(o, b, (size_t)k);
}
static void dx_run(DomXOut *o, const void *p, size_t k, bool present)
{
    dx_num(o, present ? (uint64_t)k + 1 : 0);
    if (present) dx_put(o, p, k);
}
static void dx_cstr(DomXOut *o, const char *s) { dx_run(o, s, s ? strlen(s) : 0, s != NULL); }

/* The writer's two passes over one record: a survey that finds the nodes the record describes and every gap, and
   the write, which runs only over a survey with no gap, after every described node took its name. `set` maps a
   described node's address to its place in `born` plus one. */
typedef struct { const void *k; uint32_t v; } DomXSlot;
typedef struct {
    const DomCowCross *x;
    bool survey, gap;
    const lxb_dom_node_t **born;
    uint32_t n_born, cap_born;
    DomXSlot *set;
    uint32_t set_cap;
    DomXOut out;
} DomXW;

static uint32_t dx_set_get(const DomXW *w, const void *k)
{
    if (!w->set_cap) return 0;
    for (uint32_t h = (uint32_t)(((uintptr_t)k * 0x9E3779B97F4A7C15ull) >> 17) & (w->set_cap - 1); w->set[h].k;
         h = (h + 1) & (w->set_cap - 1))
        if (w->set[h].k == k) return w->set[h].v;
    return 0;
}
static void dx_set_put(DomXSlot *set, uint32_t cap, const void *k, uint32_t v)
{
    uint32_t h = (uint32_t)(((uintptr_t)k * 0x9E3779B97F4A7C15ull) >> 17) & (cap - 1);

    while (set[h].k) h = (h + 1) & (cap - 1);
    set[h] = (DomXSlot){ k, v };
}
static void dx_born_add(DomXW *w, const lxb_dom_node_t *n)
{
    DCHECK(dx_set_get(w, n) == 0, "a DOM delta's survey reached one created node twice — every node a creation "
                                  "entry owns is under that entry's node alone, and no node has two creations");
    if (w->n_born == w->cap_born) {
        w->cap_born = w->cap_born ? w->cap_born * 2 : 64;
        w->born = realloc(w->born, sizeof *w->born * w->cap_born);
        CHECK(w->born != NULL, "dom-cow: OOM surveying a DOM delta's created nodes");
    }
    w->born[w->n_born++] = n;
    if ((w->n_born + 1) * 2 > w->set_cap) {
        uint32_t cap = w->set_cap ? w->set_cap * 2 : 128;
        DomXSlot *set = calloc(cap, sizeof *set);

        CHECK(set != NULL, "dom-cow: OOM indexing a DOM delta's created nodes");
        for (uint32_t i = 0; i < w->n_born - 1; i++) dx_set_put(set, cap, w->born[i], i + 1);
        free(w->set);
        w->set = set;
        w->set_cap = cap;
    }
    dx_set_put(w->set, w->set_cap, n, w->n_born);
}
static void dx_gap(DomXW *w, const char *kind)
{
    w->gap = true;
    if (w->x->gap) w->x->gap(kind, w->x->opaque);
}
/* A node an entry or a tree names: its name, or, while surveying, a gap when nothing names it and the record does
   not describe it. */
static void dx_node(DomXW *w, const lxb_dom_node_t *n)
{
    uint64_t v = n ? w->x->name(n, w->x->opaque) : 0;

    if (w->survey) {
        if (n && !v && !dx_set_get(w, n)) dx_gap(w, "dom node unnamed");
        return;
    }
    DCHECK(n == NULL || v != 0, "a node the survey of a DOM delta found named or described has no name at the write");
    dx_num(&w->out, v);
}
/* An attribute an entry names: 0 for none; 1 and its name; or 2, its element and its index in that element's list. */
static void dx_attr(DomXW *w, const lxb_dom_attr_t *a)
{
    const lxb_dom_node_t *n = a ? lxb_dom_interface_node(a) : NULL;
    uint64_t v = n ? w->x->name(n, w->x->opaque) : 0;
    uint64_t i = 0;

    if (w->survey) {
        if (n && !v && !dx_set_get(w, n)) {
            if (a->owner) dx_node(w, lxb_dom_interface_node(a->owner));
            else dx_gap(w, "dom attr unnamed");
        }
        return;
    }
    if (!a) { dx_num(&w->out, 0); return; }
    if (v) { dx_num(&w->out, 1); dx_num(&w->out, v); return; }
    DCHECK(a->owner != NULL, "an attribute the survey of a DOM delta found on an element is on none at the write");
    for (const lxb_dom_attr_t *b = a->owner->first_attr; b != a; b = b->next) {
        DCHECK(b != NULL, "an attribute is not in the list of the element it names as its owner");
        i++;
    }
    dx_num(&w->out, 2);
    dx_node(w, lxb_dom_interface_node(a->owner));
    dx_num(&w->out, i);
}

/* The node after `n` in a created tree's walk under `top`: a template's content before its children, each
   subtree before the next sibling. Climbs out of a content fragment through its host, the one link out of it. */
static const lxb_dom_node_t *dx_walk_next(const lxb_dom_node_t *n, const lxb_dom_node_t *top)
{
    const lxb_dom_node_t *c = node_template_content(n);

    if (c && c->first_child) return c->first_child;
    if (n->first_child) return n->first_child;
    for (;;) {
        if (n == top) return NULL;
        if (n->next) return n->next;
        if (n->parent == NULL) {
            const lxb_dom_node_t *host = node_template_content_host(n);

            DCHECK(host != NULL, "a created tree's walk climbed out of a root that is not a template's content");
            if (host->first_child) return host->first_child;
            n = host;
            continue;
        }
        n = n->parent;
    }
}

static const lxb_char_t *dx_ns(const lxb_dom_node_t *n, size_t *len)
{
    *len = 0;
    return n->ns == LXB_NS__UNDEF ? NULL : lxb_ns_by_id(n->owner_document->ns, n->ns, len);
}

/* An attribute by content: its three names, its qualified name (which the read builds from the three and the write
   again compares), and its value, absent for none. */
static void dx_attr_body(DomXW *w, lxb_dom_attr_t *a)
{
    const lxb_char_t *s;
    size_t l;

    s = dom_attr_ns(a, &l); dx_run(&w->out, s, l, s != NULL);
    s = dom_attr_prefix(a, &l); dx_run(&w->out, s, l, s != NULL);
    s = lxb_dom_attr_local_name(a, &l); dx_run(&w->out, s, l, true);
    s = lxb_dom_attr_qualified_name(a, &l); dx_run(&w->out, s, l, true);
    s = lxb_dom_attr_value(a, &l); dx_run(&w->out, s, l, s != NULL);
}

/* A described node's timeline stamp: 0 and JS_TIMELINE_UNPLACED as themselves, any other by the writer's name. */
static void dx_timeline(DomXW *w, const lxb_dom_node_t *n)
{
    uint32_t name = n->timeline;

    if (name != 0 && name != JS_TIMELINE_UNPLACED) {
        DCHECK(w->x->timeline_name != NULL, "a DOM delta describing a node a flow created names no timeline: give "
                                            "the write a DomCowCross.timeline_name");
        name = w->x->timeline_name(name, w->x->opaque);
        DCHECK(name != 0, "a writer named a flow's timeline with the baseline's stamp");
    }
    dx_num(&w->out, name);
}

/* One created tree, from the node a creation entry owns: surveyed (each node into `born`, in the walk's order,
   with its attributes and a template's content after it), or written, each node after the first led by its
   parent's place among the tree's described nodes. */
static void dx_tree(DomXW *w, const lxb_dom_node_t *top)
{
    uint32_t start = 0;
    uint64_t m = 0;

    if (top->type == LXB_DOM_NODE_TYPE_ATTRIBUTE) {
        lxb_dom_attr_t *a = lxb_dom_interface_attr((lxb_dom_node_t *)(uintptr_t)top);

        if (w->survey) {
            DCHECK(a->owner == NULL, "a flow's created attribute is on an element while the document shows its "
                                     "baseline — the entry that attached it is unapplied, so it is detached");
            dx_node(w, lxb_dom_interface_node(top->owner_document));
            dx_born_add(w, top);
            return;
        }
        dx_num(&w->out, 0);
        dx_node(w, lxb_dom_interface_node(top->owner_document));
        dx_attr_body(w, a);
        dx_timeline(w, top);
        return;
    }
    if (w->survey) {
        if (top->type == LXB_DOM_NODE_TYPE_DOCUMENT_FRAGMENT && lxb_dom_interface_document_fragment(top)->host)
            dx_gap(w, "dom fragment hosted");
    } else {
        start = dx_set_get(w, top) - 1;
        dx_num(&w->out, 1);
        dx_node(w, lxb_dom_interface_node(top->owner_document));
        for (const lxb_dom_node_t *n = top; n; n = dx_walk_next(n, top)) m++;
        dx_num(&w->out, m);
    }
    if (w->survey) dx_node(w, lxb_dom_interface_node(top->owner_document));
    for (const lxb_dom_node_t *n = top; n; n = dx_walk_next(n, top)) {
        if (w->survey) {
            if (n->owner_document != top->owner_document) dx_gap(w, "dom node document mixed");
            dx_born_add(w, n);
        } else if (n != top) {
            uint32_t p = dx_set_get(w, n->parent);

            DCHECK(p > start, "a created tree's node has a parent the walk did not describe before it");
            dx_num(&w->out, p - 1 - start);
        }
        if (!w->survey) dx_num(&w->out, (uint64_t)n->type);
        switch (n->type) {
        case LXB_DOM_NODE_TYPE_ELEMENT: {
            lxb_dom_element_t *el = lxb_dom_interface_element((lxb_dom_node_t *)(uintptr_t)n);
            const lxb_dom_node_t *c = node_template_content(n);
            const lxb_char_t *s;
            size_t l;
            uint64_t na = 0;

            if (w->survey) {
                if (el->baseline_shadow_root || (g_cow_ctx && shadow_root_of_element(g_cow_ctx, el)))
                    dx_gap(w, "dom shadow host");
                for (lxb_dom_attr_t *a = el->first_attr; a; a = a->next) dx_born_add(w, lxb_dom_interface_node(a));
                if (c) dx_born_add(w, c);
                break;
            }
            s = dx_ns(n, &l); dx_run(&w->out, s, l, s != NULL);
            s = (const lxb_char_t *)element_prefix(el, &l); dx_run(&w->out, s, l, s != NULL);
            s = lxb_dom_element_local_name(el, &l); dx_run(&w->out, s, l, true);
            s = lxb_dom_element_qualified_name(el, &l); dx_run(&w->out, s, l, true);
            dx_run(&w->out, el->is_value ? el->is_value->data : NULL, el->is_value ? el->is_value->length : 0,
                   el->is_value != NULL);
            dx_num(&w->out, (uint64_t)el->custom_state);
            dx_timeline(w, n);
            for (lxb_dom_attr_t *a = el->first_attr; a; a = a->next) na++;
            dx_num(&w->out, na);
            for (lxb_dom_attr_t *a = el->first_attr; a; a = a->next) {
                dx_attr_body(w, a);
                dx_timeline(w, lxb_dom_interface_node(a));
            }
            dx_num(&w->out, c != NULL);
            if (c) dx_timeline(w, c);
            break;
        }
        case LXB_DOM_NODE_TYPE_TEXT:
        case LXB_DOM_NODE_TYPE_CDATA_SECTION:
        case LXB_DOM_NODE_TYPE_COMMENT:
        case LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION: {
            const lxb_dom_character_data_t *cd = lxb_dom_interface_character_data((lxb_dom_node_t *)(uintptr_t)n);

            if (w->survey) break;
            if (n->type == LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION) {
                const lexbor_str_t *t = &lxb_dom_interface_processing_instruction((lxb_dom_node_t *)(uintptr_t)n)->target;
                dx_run(&w->out, t->data, t->length, true);
            }
            dx_run(&w->out, cd->data.data, cd->data.length, true);
            dx_timeline(w, n);
            break;
        }
        case LXB_DOM_NODE_TYPE_DOCUMENT_TYPE: {
            lxb_dom_document_type_t *dt = lxb_dom_interface_document_type((lxb_dom_node_t *)(uintptr_t)n);
            const lxb_char_t *s;
            size_t l;

            if (w->survey) break;
            s = lxb_dom_document_type_name(dt, &l);
            dx_run(&w->out, s, l, dt->name != LXB_DOM_ATTR__UNDEF);
            dx_run(&w->out, dt->public_id.data, dt->public_id.length, dt->public_id.data != NULL);
            dx_run(&w->out, dt->system_id.data, dt->system_id.length, dt->system_id.data != NULL);
            dx_timeline(w, n);
            break;
        }
        case LXB_DOM_NODE_TYPE_DOCUMENT_FRAGMENT:
            if (w->survey && n != top) dx_gap(w, "dom node type fragment child");
            if (!w->survey) dx_timeline(w, n);
            break;
        default:
            if (w->survey) dx_gap(w, "dom node type");
            break;
        }
    }
}

/* One entry: its kind and site, then the fields its kind's apply and unapply read, as the baseline leaves them. */
static void dx_entry(DomXW *w, const DomUndo *u)
{
    DomXOut *o = &w->out;

    if (w->survey) {
        DCHECK(u->kind != 1 || u->detached, "a DOM insert entry is applied while the document shows its baseline");
        DCHECK(u->kind != 2 || u->reinserted, "a DOM removal entry is applied while the document shows its baseline");
        if (u->kind == 5 && w->x->born) dx_gap(w, "dom created document");
    } else {
        dx_num(o, (uint64_t)u->kind);
        dx_num(o, (uint64_t)u->sited);
        if (u->sited) dx_num(o, u->site);
    }
    switch (u->kind) {
    case 0:
        dx_node(w, lxb_dom_interface_node(u->el));
        dx_attr(w, u->attr); dx_attr(w, u->attr_next); dx_attr(w, u->cur_attr); dx_attr(w, u->cur_attr_next);
        if (w->survey) break;
        dx_cstr(o, u->ns); dx_cstr(o, u->prefix); dx_cstr(o, u->name);
        dx_run(o, u->old, u->old_len, u->old != NULL); dx_num(o, (uint64_t)u->had);
        dx_run(o, u->cur, u->cur_len, u->cur != NULL); dx_num(o, (uint64_t)u->cur_had);
        break;
    case 1:
    case 2:
        dx_node(w, u->node); dx_node(w, u->parent); dx_node(w, u->next);
        if (!w->survey) dx_num(o, (uint64_t)u->index_apart);
        break;
    case 3:
    case 7:
        dx_node(w, u->node);
        if (w->survey) break;
        dx_run(o, u->old, u->old_len, u->old != NULL); dx_num(o, (uint64_t)u->had);
        dx_run(o, u->cur, u->cur_len, u->cur != NULL); dx_num(o, (uint64_t)u->cur_had);
        break;
    case 4:
    case 6:
        dx_node(w, u->node);
        break;
    case 8:
        dx_node(w, u->node);
        dx_node(w, lxb_dom_interface_node(u->doc_old));
        dx_node(w, lxb_dom_interface_node(u->doc_cur));
        break;
    case 9:
        dx_node(w, lxb_dom_interface_node(u->el));
        dx_node(w, lxb_dom_interface_node(u->index_doc));
        if (!w->survey) dx_num(o, u->sign > 0);
        break;
    case 5:
        /* a document is named, never described: only a write with no `born` reaches here unsurveyed */
        dx_node(w, lxb_dom_interface_node(u->doc));
        break;
    default:
        DCHECK(false, "a DOM delta entry's kind is not one of the kinds dom_cow.c pushes");
        break;
    }
}

static void dx_pass(DomXW *w, const DomUndo *e, int n, const DomSeg *seg)
{
    uint64_t roots = 0;

    for (int i = 0; i < n && w->x->born; i++) roots += dom_entry_created_root(&e[i]);
    if (!w->survey) dx_num(&w->out, roots);
    for (int i = 0; i < n && w->x->born; i++)
        if (dom_entry_created_root(&e[i])) dx_tree(w, e[i].node);
    if (!w->survey) dx_num(&w->out, (uint64_t)n);
    for (int i = 0; i < n; i++) dx_entry(w, &e[i]);
    if (w->survey || !seg) return;
    dx_num(&w->out, (uint64_t)seg->n_newsites);
    for (int i = 0; i < seg->n_newsites; i++) dx_num(&w->out, seg->newsites[i]);
    dx_num(&w->out, seg->digest);
}

/* Whether the document shows `s`: it is on the chain installed from g_dom_installed down. */
static bool dom_seg_shown(const DomSeg *s)
{
    for (const DomSeg *t = g_dom_installed; t; t = t->base)
        if (t == s) return true;
    return false;
}

uint8_t *dom_cow_cross_write(const void *seg, const void *head, int n, const DomCowCross *x, size_t *len)
{
    const DomSeg *s = seg;
    const DomUndo *e = s ? s->e : head;
    DomXW w = { .x = x, .survey = true, .out = { .refusable = x && x->refusable } };

    DCHECK(x && x->name, "a DOM delta's cross-session write was given no names to write it with");
    DCHECK(!x->born || dom_cow_baseline_shown(),
           "a DOM delta was described while the document shows a flow's writes — an entry's parked fields and a "
           "created node's shape are the baseline's only when every chain is unapplied");
    DCHECK(x->born || (s ? !dom_seg_shown(s) : e != g_dom_undo || n == 0),
           "a DOM delta was written by its names while the document shows its entries — only unapplied entries "
           "hold their parked fields");
    if (s) n = s->n;
    dx_pass(&w, e, n, s);
    if (!w.gap) {
        for (uint32_t i = 0; i < w.n_born; i++) x->born(w.born[i], x->opaque);
        w.survey = false;
        dx_pass(&w, e, n, s);
    }
    free(w.born);
    free(w.set);
    if (w.gap || w.out.refused) { free(w.out.b); *len = 0; return NULL; }
    *len = w.out.n;
    if (w.out.b == NULL) w.out.b = malloc(1);
    if (w.out.b == NULL && x->refusable) return NULL;
    CHECK(w.out.b != NULL, "dom-cow: OOM writing an empty DOM delta's cross-session form");
    return w.out.b;
}

/* ---- The read ---- */
typedef struct { const uint8_t *p, *end; } DomXIn;
static uint64_t dxi_num(DomXIn *in)
{
    uint64_t v = 0;
    int sh = 0;

    for (;;) {
        uint8_t b;

        CHECK(in->p < in->end && sh < 64, "dom-cow: a DOM delta's cross-session record ends inside a number");
        b = *in->p++;
        v |= (uint64_t)(b & 0x7f) << sh;
        if (!(b & 0x80)) return v;
        sh += 7;
    }
}
/* A run, NUL-terminated in a malloc'd copy (NULL for none), its length in `*len`. */
static char *dxi_run(DomXIn *in, size_t *len)
{
    uint64_t lead = dxi_num(in);
    char *s;

    *len = 0;
    if (lead == 0) return NULL;
    CHECK(lead - 1 <= (uint64_t)(in->end - in->p), "dom-cow: a DOM delta's cross-session run is longer than its record");
    *len = (size_t)(lead - 1);
    s = reclaim_malloc(*len + 1);
    CHECK(s != NULL, "dom-cow: OOM reading a DOM delta's cross-session record");
    memcpy(s, in->p, *len);
    s[*len] = 0;
    in->p += *len;
    return s;
}
static lxb_dom_node_t *dxi_node(DomXIn *in, const DomCowCross *x)
{
    uint64_t v = dxi_num(in);
    lxb_dom_node_t *n;

    if (v == 0) return NULL;
    n = x->node(v, x->opaque);
    CHECK(n != NULL, "dom-cow: a DOM delta's cross-session record names a node this session has no node for");
    return n;
}
static lxb_dom_attr_t *dxi_attr(DomXIn *in, const DomCowCross *x)
{
    uint64_t tag = dxi_num(in), i;
    lxb_dom_node_t *n;
    lxb_dom_attr_t *a;

    if (tag == 0) return NULL;
    if (tag == 1) {
        n = dxi_node(in, x);
        CHECK(n && n->type == LXB_DOM_NODE_TYPE_ATTRIBUTE, "dom-cow: a cross-session attribute name names no attribute");
        return lxb_dom_interface_attr(n);
    }
    CHECK(tag == 2, "dom-cow: a cross-session attribute is named in no form the writer has");
    n = dxi_node(in, x);
    CHECK(n && n->type == LXB_DOM_NODE_TYPE_ELEMENT, "dom-cow: a cross-session attribute's element is no element");
    i = dxi_num(in);
    for (a = lxb_dom_interface_element(n)->first_attr; a && i; a = a->next) i--;
    CHECK(a != NULL, "dom-cow: a cross-session attribute's index is past its element's list");
    return a;
}
static lxb_dom_attr_t *dxi_attr_body(DomXIn *in, lxb_dom_document_t *doc)
{
    size_t nl, pl, ll, ql, vl;
    char *ns = dxi_run(in, &nl), *prefix = dxi_run(in, &pl), *local = dxi_run(in, &ll), *qname = dxi_run(in, &ql);
    char *val = dxi_run(in, &vl);
    lxb_dom_attr_t *a;

    CHECK(local != NULL, "dom-cow: a cross-session attribute has no local name");
    a = dom_attr_create(doc, ns, prefix, local);
    CHECK(a != NULL, "dom-cow: an attribute could not be built from its cross-session description");
    if (val) dom_attr_set_value(a, val, vl);
    free(ns); free(prefix); free(local); free(qname); free(val);
    return a;
}
/* A described node's timeline stamp, as dx_timeline wrote it: 0 and JS_TIMELINE_UNPLACED as themselves, any other
   the stamp the reader's name rebuilds as. */
static uint32_t dxi_timeline(DomXIn *in, const DomCowCross *x)
{
    uint64_t name = dxi_num(in);

    CHECK(name <= UINT32_MAX, "dom-cow: a cross-session node's timeline is past every stamp");
    if (name == 0 || name == JS_TIMELINE_UNPLACED) return (uint32_t)name;
    CHECK(x->timeline_handle != NULL, "dom-cow: a cross-session node names a timeline and its read names none");
    name = x->timeline_handle((uint32_t)name, x->opaque);
    DCHECK(name != 0, "a cross-session read stamped a flow's node with the baseline");
    return (uint32_t)name;
}
/* One created tree, built in the writer's walk order, each described node given through `built`: an attribute
   (led by 0) or a node and what is under it (led by 1), after the name of its node document. */
/* A rebuilt node's generation is the baseline's: the record does not say which flow's own it was, and reading as
   shared only makes the flows standing on it capture their writes to it. Its timeline is the one the record names. */
static void dxi_tree(DomXIn *in, const DomCowCross *x)
{
    lxb_dom_node_t **slot = NULL;
    uint64_t m;
    uint32_t n_slot = 0, cap_slot = 0;
    lxb_dom_document_t *doc;
    lxb_dom_node_t *docn;

#define DXI_SLOT(nd) do { \
        if (n_slot == cap_slot) { \
            cap_slot = cap_slot ? cap_slot * 2 : 32; \
            slot = realloc(slot, sizeof *slot * cap_slot); \
            CHECK(slot != NULL, "dom-cow: OOM building a created tree from its cross-session description"); \
        } \
        slot[n_slot++] = (nd); \
        (nd)->generation = 0; \
        (nd)->timeline = dxi_timeline(in, x); \
        x->built((nd), x->opaque); \
    } while (0)

    m = dxi_num(in);
    CHECK(m <= 1, "dom-cow: a created tree is led by neither an attribute's nor a node's mark");
    docn = dxi_node(in, x);
    CHECK(docn && docn->type == LXB_DOM_NODE_TYPE_DOCUMENT, "dom-cow: a created tree's node document is no document");
    doc = lxb_dom_interface_document(docn);
    if (m == 0) {
        lxb_dom_node_t *a = lxb_dom_interface_node(dxi_attr_body(in, doc));

        a->timeline = dxi_timeline(in, x);
        x->built(a, x->opaque);
        return;
    }
    m = dxi_num(in);
    CHECK(m >= 1, "dom-cow: a created tree holds no node");
    for (uint64_t k = 0; k < m; k++) {
        lxb_dom_node_t *parent = NULL, *nd = NULL;
        uint64_t type;

        if (k) {
            uint64_t p = dxi_num(in);

            CHECK(p < n_slot, "dom-cow: a created tree's node names a parent not built before it");
            parent = slot[p];
        }
        type = dxi_num(in);
        switch (type) {
        case LXB_DOM_NODE_TYPE_ELEMENT: {
            size_t nl, pl, ll, ql, il;
            char *ns = dxi_run(in, &nl), *prefix = dxi_run(in, &pl), *local = dxi_run(in, &ll);
            char *qname = dxi_run(in, &ql), *is = dxi_run(in, &il);
            lxb_dom_element_t *el;
            uint64_t state, na;

            CHECK(local != NULL, "dom-cow: a cross-session element has no local name");
            el = element_create_ns(doc, ns, nl, local, ll, prefix, pl);
            if (is) CHECK(lxb_dom_element_is_set(el, (const lxb_char_t *)is, il) == LXB_STATUS_OK,
                          "dom-cow: an element's is value could not be stored");
            state = dxi_num(in);
            el->custom_state = (lxb_dom_element_custom_state_t)state;
            free(ns); free(prefix); free(local); free(qname); free(is);
            nd = lxb_dom_interface_node(el);
            DXI_SLOT(nd);
            na = dxi_num(in);
            for (uint64_t i = 0; i < na; i++) {
                lxb_dom_attr_t *a = dxi_attr_body(in, doc);

                dom_attr_attach(el, a, NULL);
                DXI_SLOT(lxb_dom_interface_node(a));
            }
            if (dxi_num(in)) {
                lxb_dom_node_t *c = node_template_content(nd);

                CHECK(c != NULL, "dom-cow: a cross-session template element was built with no content");
                DXI_SLOT(c);
            } else {
                CHECK(node_template_content(nd) == NULL, "dom-cow: an element was built with a content the writer's had not");
            }
            break;
        }
        case LXB_DOM_NODE_TYPE_TEXT:
        case LXB_DOM_NODE_TYPE_CDATA_SECTION:
        case LXB_DOM_NODE_TYPE_COMMENT:
        case LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION: {
            size_t tl = 0, dl;
            char *target = type == LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION ? dxi_run(in, &tl) : NULL;
            char *data = dxi_run(in, &dl);
            const lxb_char_t *d = (const lxb_char_t *)(data ? data : "");

            if (type == LXB_DOM_NODE_TYPE_TEXT)
                nd = lxb_dom_interface_node(lxb_dom_document_create_text_node(doc, d, dl));
            else if (type == LXB_DOM_NODE_TYPE_COMMENT)
                nd = lxb_dom_interface_node(lxb_dom_document_create_comment(doc, d, dl));
            else if (type == LXB_DOM_NODE_TYPE_CDATA_SECTION)
                nd = lxb_dom_interface_node(lxb_dom_document_create_cdata_section(doc, d, dl));
            else
                nd = lxb_dom_interface_node(lxb_dom_document_create_processing_instruction(
                    doc, (const lxb_char_t *)(target ? target : ""), tl, d, dl));
            CHECK(nd != NULL, "dom-cow: a character-data node could not be built from its cross-session description");
            free(target); free(data);
            DXI_SLOT(nd);
            break;
        }
        case LXB_DOM_NODE_TYPE_DOCUMENT_TYPE: {
            size_t nl, pl, sl;
            char *name = dxi_run(in, &nl), *pub = dxi_run(in, &pl), *sys = dxi_run(in, &sl);
            lxb_dom_document_type_t *dt = lxb_dom_document_type_interface_create(doc);

            CHECK(dt != NULL, "dom-cow: a doctype could not be built from its cross-session description");
            if (name) {
                dt->name = dom_intern_attribute_local_name(doc, name, nl);
            }
            if (pub) {
                dt->public_id.data = lxb_dom_document_create_text(doc, pl + 1);
                CHECK(dt->public_id.data != NULL, "dom-cow: OOM building a doctype's public id");
                (void)lexbor_str_copy_to_with_null(&dt->public_id, (const lxb_char_t *)pub, pl);
            }
            if (sys) {
                dt->system_id.data = lxb_dom_document_create_text(doc, sl + 1);
                CHECK(dt->system_id.data != NULL, "dom-cow: OOM building a doctype's system id");
                (void)lexbor_str_copy_to_with_null(&dt->system_id, (const lxb_char_t *)sys, sl);
            }
            free(name); free(pub); free(sys);
            nd = lxb_dom_interface_node(dt);
            DXI_SLOT(nd);
            break;
        }
        case LXB_DOM_NODE_TYPE_DOCUMENT_FRAGMENT:
            CHECK(k == 0, "dom-cow: a cross-session fragment is not its tree's root");
            nd = lxb_dom_interface_node(lxb_dom_document_create_document_fragment(doc));
            CHECK(nd != NULL, "dom-cow: a fragment could not be built from its cross-session description");
            DXI_SLOT(nd);
            break;
        default:
            CHECK(0, "dom-cow: a cross-session tree names a node type the writer does not describe");
        }
        if (parent) lxb_dom_node_insert_child(parent, nd);
    }
#undef DXI_SLOT
    free(slot);
}

void *dom_cow_cross_read(const uint8_t *b, size_t len, bool frozen, void *below, const DomCowCross *x, int *n)
{
    DomXIn in = { b, b + len };
    DomSeg *base = below;
    DomUndo *e = NULL;
    uint64_t roots, count;

    DCHECK(x && x->node, "a DOM delta's cross-session read was given no names to read it with");
    roots = dxi_num(&in);
    CHECK(roots == 0 || x->built, "dom-cow: a DOM delta's record describes nodes to a read that builds none");
    DCHECK(roots == 0 || !g_dom_capture, "a DOM delta's nodes were built with capture on — they would be recorded "
                                         "as a running flow's creations");
    for (uint64_t r = 0; r < roots; r++) dxi_tree(&in, x);
    count = dxi_num(&in);
    CHECK(count <= (uint64_t)INT32_MAX, "dom-cow: a DOM delta's cross-session record holds more entries than a delta");
    if (count) {
        e = reclaim_calloc((size_t)count, sizeof *e);
        CHECK(e != NULL, "dom-cow: OOM reading a DOM delta's entries");
    }
    for (uint64_t i = 0; i < count; i++) {
        DomUndo *u = &e[i];
        size_t l;

        u->kind = (int)dxi_num(&in);
        u->sited = (int)dxi_num(&in);
        if (u->sited) {
            u->site = dxi_num(&in);
            g_dom_site_thawed++;
        }
        switch (u->kind) {
        case 0:
            u->el = lxb_dom_interface_element(dxi_node(&in, x));
            u->attr = dxi_attr(&in, x); u->attr_next = dxi_attr(&in, x);
            u->cur_attr = dxi_attr(&in, x); u->cur_attr_next = dxi_attr(&in, x);
            u->ns = dxi_run(&in, &l); u->prefix = dxi_run(&in, &l); u->name = dxi_run(&in, &l);
            u->old = (lxb_char_t *)dxi_run(&in, &u->old_len); u->had = (int)dxi_num(&in);
            u->cur = (lxb_char_t *)dxi_run(&in, &u->cur_len); u->cur_had = (int)dxi_num(&in);
            break;
        case 1:
        case 2:
            u->node = dxi_node(&in, x); u->parent = dxi_node(&in, x); u->next = dxi_node(&in, x);
            u->index_apart = (int)dxi_num(&in);
            if (u->kind == 1) u->detached = 1; else u->reinserted = 1;
            break;
        case 3:
        case 7:
            u->node = dxi_node(&in, x);
            u->old = (lxb_char_t *)dxi_run(&in, &u->old_len); u->had = (int)dxi_num(&in);
            u->cur = (lxb_char_t *)dxi_run(&in, &u->cur_len); u->cur_had = (int)dxi_num(&in);
            break;
        case 4:
        case 6:
            u->node = dxi_node(&in, x);
            CHECK(u->node && (u->kind == 4) == (u->node->type != LXB_DOM_NODE_TYPE_ATTRIBUTE),
                  "dom-cow: a cross-session creation entry names a node of the other creation kind");
            if (u->kind == 4) dom_claim_note(u->node);
            break;
        case 8:
            u->node = dxi_node(&in, x);
            u->doc_old = lxb_dom_interface_document(dxi_node(&in, x));
            u->doc_cur = lxb_dom_interface_document(dxi_node(&in, x));
            break;
        case 9:
            u->el = lxb_dom_interface_element(dxi_node(&in, x));
            u->index_doc = lxb_dom_interface_document(dxi_node(&in, x));
            u->sign = dxi_num(&in) ? 1 : -1;
            break;
        case 5:
            u->node = dxi_node(&in, x);
            CHECK(u->node && u->node->type == LXB_DOM_NODE_TYPE_DOCUMENT,
                  "dom-cow: a cross-session created-document entry names no document");
            u->doc = lxb_html_interface_document(u->node);
            u->node = NULL;
            break;
        default:
            CHECK(0, "dom-cow: a cross-session record holds an entry of a kind the writer does not write");
        }
    }
    if (base) base->refcount++;
    if (!frozen) {
        CHECK(in.p == in.end, "dom-cow: a parked DOM head's cross-session record holds more than its entries");
        *n = (int)count;
        return e;
    }
    {
        DomSeg *seg = reclaim_calloc(1, sizeof *seg);
        uint64_t k = dxi_num(&in);

        CHECK(seg != NULL, "dom-cow: OOM reading a frozen DOM segment");
        CHECK(k <= (uint64_t)INT32_MAX, "dom-cow: a frozen DOM segment introduces more site names than a segment holds");
        seg->n_newsites = (int)k;
        if (k) {
            seg->newsites = reclaim_malloc(sizeof *seg->newsites * (size_t)k);
            CHECK(seg->newsites != NULL, "dom-cow: OOM reading a frozen DOM segment's site names");
            for (uint64_t i = 0; i < k; i++) seg->newsites[i] = dxi_num(&in);
            g_dom_site_thawed += (long)k;
        }
        seg->digest = dxi_num(&in);
        CHECK(in.p == in.end, "dom-cow: a frozen DOM segment's cross-session record holds more than its segment");
        CHECK(seg->digest == ((base ? base->digest : 0) ^ dom_sites_fold(seg->newsites, seg->n_newsites)),
              "dom-cow: a frozen DOM segment's digest is not its chain's folded with the names it introduced");
        seg->e = e; seg->n = (int)count; seg->base = base; seg->refcount = 1;
        seg->depth = dom_seg_depth(base) + 1;
        g_dom_seg_live++; g_dom_seg_entries_live += seg->n;
        *n = seg->n;
        return seg;
    }
}

/* ---- A sold member's delta, named by address (dom_cow.h) ---- */
static uint64_t dx_addr_name(const lxb_dom_node_t *n, void *opaque)
{
    (void)opaque;
    return (uint64_t)(uintptr_t)n;
}
static lxb_dom_node_t *dx_addr_node(uint64_t name, void *opaque)
{
    (void)opaque;
    return (lxb_dom_node_t *)(uintptr_t)name;
}
static const DomCowCross DX_ADDR = { .name = dx_addr_name, .node = dx_addr_node, .refusable = true };

int dom_cow_chain_private(const void *base)
{
    int k = 0;

    for (const DomSeg *s = base; s && s->refcount == 1 && !dom_seg_shown(s); s = s->base) k++;
    return k;
}

/* One creation a sold member's bytes own: its entry's kind and what it created. */
typedef struct { int kind; void *p; } DomMade;

/* Lists one block's creations in dom_release_created_all's order: attributes, nodes, documents. */
static int dom_made_block(const DomUndo *e, int n, DomMade *out)
{
    static const int ORDER[3] = { 6, 4, 5 };
    int k = 0;

    for (int pass = 0; pass < 3; pass++)
        for (int i = 0; i < n; i++) {
            void *p = e[i].kind == 5 ? (void *)e[i].doc : (void *)e[i].node;

            if (e[i].kind != ORDER[pass] || p == NULL) continue;
            if (out) out[k] = (DomMade){ e[i].kind, p };
            k++;
        }
    return k;
}

/* The layout: the segment count, then each block as a run (its length, its bytes), the lowest segment first, so
   a read builds each over the one before it, and the head last. */
uint8_t *dom_cow_sold_write(const void *head, int n, const void *base, int segs, size_t *len, void **made,
                            int *n_made)
{
    const DomSeg **chain = malloc(sizeof *chain * (size_t)(segs + 1));
    DomXOut out = { .refusable = true };
    const DomSeg *s = base;
    DomMade *m = NULL;
    int nm;

    DCHECK(segs >= 0 && segs <= dom_cow_chain_private(base),
           "a sold member's DOM write was asked for segments its chain shares or the document shows");
    if (chain == NULL) return NULL;
    for (int i = 0; i < segs; i++, s = s->base) chain[i] = s;
    nm = dom_made_block(head, n, NULL);
    for (int i = 0; i < segs; i++) nm += dom_made_block(chain[i]->e, chain[i]->n, NULL);
    if (nm && (m = malloc(sizeof *m * (size_t)nm)) == NULL) out.refused = true;
    dx_num(&out, (uint64_t)segs);
    for (int i = 0; i <= segs && !out.refused; i++) {
        size_t bl = 0;
        uint8_t *blk = i < segs ? dom_cow_cross_write(chain[segs - 1 - i], NULL, 0, &DX_ADDR, &bl)
                                : dom_cow_cross_write(NULL, head, n, &DX_ADDR, &bl);

        if (blk == NULL) out.refused = true;
        else dx_run(&out, blk, bl, true);
        free(blk);
    }
    if (!out.refused && m) {
        int k = dom_made_block(head, n, m);

        for (int i = 0; i < segs; i++) k += dom_made_block(chain[i]->e, chain[i]->n, m + k);
        DCHECK(k == nm, "a sold member's creations were counted once and listed another number of times");
    }
    free(chain);
    if (out.refused) { free(out.b); free(m); return NULL; }
    *len = out.n;
    *made = m;
    *n_made = nm;
    return out.b;
}

/* An entry moved into a sold member's bytes: its strings go, and its creation stays, owned by the member's
   creation list (dom_cow_made_free). */
static void dom_entry_moved(DomUndo *u)
{
    free(u->ns); free(u->prefix); free(u->name); free(u->old); free(u->cur);
}

void *dom_cow_sold_release(void *head, int n, void *base, int segs)
{
    DomUndo *h = head;
    DomSeg *s = base;

    DCHECK(h != g_dom_undo || n == 0, "the running flow's DOM head was moved into a sold member's bytes");
    for (int i = 0; i < n; i++) dom_entry_moved(&h[i]);
    free(h);
    for (int k = 0; k < segs; k++) {
        DomSeg *below = s->base;

        DCHECK(s->refcount == 1 && !dom_seg_shown(s),
               "a frozen DOM segment another holder reaches, or the document shows, was moved into a sold "
               "member's bytes");
        g_dom_seg_live--; g_dom_seg_entries_live -= s->n;
        cold_dom_seg_freed(s);
        for (int i = 0; i < s->n; i++) dom_entry_moved(&s->e[i]);
        free(s->e); free(s->newsites); free(s);
        s = below;
    }
    return s;
}

void dom_cow_made_free(void *made, int n_made, bool destroy)
{
    DomMade *m = made;

    /* dom_release_created_owned's pass, over the member's creation list. */
    for (int i = 0; i < n_made && destroy; i++)
        if (m[i].kind == 4 && dom_created_node_owned(m[i].p)) {
            dom_claim_forget(m[i].p);
            m[i].p = NULL;
        } else if (m[i].kind == 6 && dom_created_attr_owned(m[i].p)) {
            m[i].p = NULL;
        }
    for (int i = 0; i < n_made; i++) {
        if (m[i].p == NULL) continue;
        DomUndo u = { .kind = m[i].kind };

        if (!destroy) {
            /* the read notes the claim of the entry that owns it again */
            if (m[i].kind == 4) dom_claim_forget(m[i].p);
            continue;
        }
        if (m[i].kind == 5) { dom_cow_destroy_document(m[i].p); continue; }
        u.node = m[i].p;
        if (m[i].kind == 6) dom_release_created_attr(&u);
        else dom_release_created(&u);
    }
    free(m);
}

void *dom_cow_sold_read(const uint8_t *b, size_t len, void **base, int *n)
{
    DomXIn in = { b, b + len };
    DomSeg *cur = *base;
    uint64_t segs = dxi_num(&in);
    void *head = NULL;

    CHECK(segs <= (uint64_t)INT32_MAX, "dom-cow: a sold member's DOM bytes hold more segments than a chain");
    for (uint64_t k = 0; k <= segs; k++) {
        size_t bl;
        const uint64_t lead = dxi_num(&in);
        int got = 0;

        CHECK(lead >= 1 && lead - 1 <= (uint64_t)(in.end - in.p), "dom-cow: a sold member's DOM block overruns its bytes");
        bl = (size_t)(lead - 1);
        if (k < segs) {
            DomSeg *seg = dom_cow_cross_read(in.p, bl, true, cur, &DX_ADDR, &got);

            /* the read took a reference on `cur`, which takes over the one its holder had */
            if (cur) { DCHECK(cur->refcount >= 2, "a sold member's rebuilt segment stands on one nobody held"); cur->refcount--; }
            cur = seg;
        } else {
            head = dom_cow_cross_read(in.p, bl, false, NULL, &DX_ADDR, n);
        }
        in.p += bl;
    }
    CHECK(in.p == in.end, "dom-cow: a sold member's DOM bytes hold more than its blocks");
    *base = cur;
    return head;
}
