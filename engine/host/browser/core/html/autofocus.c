/* HTML §6.6.7 — THE AUTOFOCUS ATTRIBUTE: a Document's autofocus candidates, its autofocus processed flag, the
 * insertion steps that fill the list, and FLUSH AUTOFOCUS CANDIDATES, which HTML §8.1.7.3 update the rendering
 * step 7 runs.
 *
 * WHAT WAS HERE BEFORE was rendering.c's assertion that step 7 could not be written yet, standing at the step
 * and naming this file's contents as the work: "update the rendering step 7 flushes doc's AUTOFOCUS CANDIDATES
 * (HTML §6.6), whose step 5.11.3 runs the focusing steps and fires blur/focusout/focus/focusin — this build now
 * has focus events, so that list has a producer and step 7 must be written". That is what a two-sided producer
 * assertion is FOR: it stayed silent while §6.6's focus model was absent and fired the moment it landed.
 *
 * WHY IT IS A QUEUE AND NOT A `focus()` CALL AT PARSE TIME, which is the thing every re-implementation of this
 * gets wrong. `<input autofocus>` does NOT focus the input when the parser sees it. The element is APPENDED to a
 * list on the TOP-LEVEL traversable's active document — even when the element is three iframes down — and the
 * list is drained at a RENDERING OPPORTUNITY, at which point most of its entries are discarded: only the first
 * candidate that is still in a fully active document under the same traversable, whose ancestors have not been
 * pointed somewhere else by a `#fragment`, and which is (or yields) a focusable area, is focused. The rest are
 * thrown away, and the flag makes the whole thing happen ONCE per document. Every one of those clauses exists
 * because a real page hits it: a component library that marks three inputs `autofocus`, a lazily-inserted
 * dialog, a frame that navigates while the document is still parsing.
 *
 * WHAT THIS IS WORTH TO THE SOLVER. Focusing an element runs §6.6.4's focus update steps, which fire four
 * events at the page's own listeners — and an `autofocus` control is precisely the one a page hangs its
 * first-interaction handlers on. Without this the whole of that region is code the forced execution never
 * reaches, because nothing ever gives it a focus to react to.
 *
 * THE STATE IS PER DOCUMENT AND IT TIME-TRAVELS. Both pieces live in a per-realm record — the shape document.c's
 * readiness, §6.2's visibility state and §6.6.2's focused area already use — so the list is a JS ARRAY and the
 * flag a property on an ordinary object: their mutations are property writes the heap COW captures, which is
 * what makes a flow that inserted an `<input autofocus>` see a candidate its sibling does not, and what carries
 * a half-drained list to the IDB cold tier and back. A malloc'd list of node pointers could do neither. */
#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/dom/document.h"
#include "core/frame/sandboxing.h"
#include "core/dom/node.h"
#include "core/frame/window_proxy.h"
#include "core/html/autofocus.h"
#include "core/html/focus.h"
#include "core/layout/layout_job.h"

static JSClassID g_slot = JS_INVALID_CLASS_ID;
static int g_id_flush = -1;
static int g_ready;

/* ---- §6.6.7's data model ------------------------------------------------------------------------------------
 *
 * "Each Document has an autofocus candidates list, initially empty" and "each Document has an autofocus
 * processed flag boolean, initially false". Both on one record, because they are written together — every step
 * that empties the list sets the flag in the next line, and a reader that saw one without the other would run
 * the whole algorithm a second time. */

static JSValue af_record(JSContext *ctx)
{
    JSValue rec = realm_value_get(ctx, g_slot);

    DCHECK(JS_IsObject(rec), "a realm answered for its §6.6.7 autofocus state with no record — the record is "
                             "built with the realm by autofocus_install_document");
    return rec;
}

/* §6.6.7's AUTOFOCUS CANDIDATES for this realm's active document. OWNED. */
static JSValue af_candidates(JSContext *ctx)
{
    JSValue rec = af_record(ctx), list = JS_GetPropertyStr(ctx, rec, "candidates");

    JS_FreeValue(ctx, rec);
    DCHECK(JS_IsArray(list), "§6.6.7's autofocus candidates held something that is not a list");
    return list;
}

bool autofocus_candidates_pending(JSContext *docctx)
{
    JSValue list = af_candidates(docctx), len = JS_GetPropertyStr(docctx, list, "length");
    uint32_t n = 0;

    JS_ToUint32(docctx, &n, len);
    JS_FreeValue(docctx, len);
    JS_FreeValue(docctx, list);
    return n > 0;
}

static bool af_processed(JSContext *ctx)
{
    JSValue rec = af_record(ctx), v = JS_GetPropertyStr(ctx, rec, "processed");
    int b;

    JS_FreeValue(ctx, rec);
    DCHECK(JS_IsBool(v), "§6.6.7's autofocus processed flag held something that is not a boolean");
    b = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return b > 0;
}

/* The flag is only ever SET — §6.6.7 has no step that clears it, because a document's autofocus is processed
   once and a new document is a new realm with a new record. */
static void af_mark_processed(JSContext *ctx)
{
    JSValue rec = af_record(ctx);

    JS_SetPropertyStr(ctx, rec, "processed", JS_TRUE);
    JS_FreeValue(ctx, rec);
}

/* ---- INFRA's list operations over a JS Array ---------------------------------------------------------------- */

static uint32_t list_len(JSContext *ctx, JSValueConst list)
{
    JSValue len = JS_GetPropertyStr(ctx, list, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    return n;
}

/* INFRA's "empty a list", and the truncation §6.6.7 spells that way at steps 4.1 and 5.11.1. */
static void list_truncate(JSContext *ctx, JSValueConst list, uint32_t n)
{
    JS_SetPropertyStr(ctx, list, "length", JS_NewUint32(ctx, n));
}

/* INFRA's "remove", which CLOSES THE GAP — that is what makes candidates[0] the algorithm's cursor and why this
   machine needs no cursor of its own to park with. */
static void list_remove_at(JSContext *ctx, JSValueConst list, uint32_t i)
{
    uint32_t n = list_len(ctx, list), k;

    DCHECK(i < n, "§6.6.7 removed an autofocus candidate at an index the list does not have");
    for (k = i + 1; k < n; k++)
        JS_DefinePropertyValueUint32(ctx, list, k - 1, JS_GetPropertyUint32(ctx, list, k), JS_PROP_C_W_E);
    list_truncate(ctx, list, n - 1);
}

/* Membership by OBJECT IDENTITY, which is what the insertion steps' "remove the element from" means: the DOM's
   identity table gives a node exactly one wrapper, so two reads of the same element are the same pointer. */
static int64_t list_index_of(JSContext *ctx, JSValueConst list, JSValueConst v)
{
    uint32_t n = list_len(ctx, list), i;

    for (i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, list, i);
        bool same = JS_VALUE_GET_PTR(e) == JS_VALUE_GET_PTR(v);

        JS_FreeValue(ctx, e);
        if (same) return (int64_t)i;
    }
    return -1;
}

/* ---- the navigable facts §6.6.7 asks for -------------------------------------------------------------------- */

/* "target's node navigable's TOP-LEVEL TRAVERSABLE's ACTIVE DOCUMENT", as a realm. NULL only when that document
   lives in another WASM instance, which every caller asserts at its own step rather than answering for a
   document it cannot see. */
static JSContext *top_document_realm(JSContext *docctx)
{
    JSValue top = window_proxy_top_navigable(docctx, document_window_proxy(docctx));
    JSContext *realm = NULL;

    if (JS_IsObject(top) && !window_proxy_is_remote(top))
        realm = window_proxy_realm(docctx, top);
    JS_FreeValue(docctx, top);
    DCHECK(realm != NULL,
           "HTML §6.6.7 asked for the active document of a top-level traversable in ANOTHER WASM instance — the "
           "autofocus candidates list belongs to THAT instance's document, so appending to it is a "
           "cross-instance operation (SECURITY.md's closed set) that suspends the asking flow. Build it in "
           "core/frame/window_proxy.c beside the other cross-instance requests");
    return realm;
}

/* §6.6.7's insertion steps step 4, "target's ACTIVE SANDBOXING FLAG SET has the SANDBOXED AUTOMATIC FEATURES
   BROWSING CONTEXT FLAG". §7.1.5 relaxes that flag with `allow-scripts` rather than with a keyword of its own —
   "when scripts are enabled these features are trivially possible anyway" — so `<iframe sandbox>` and
   `<iframe sandbox="allow-forms">` both stop an autofocus and `sandbox="allow-scripts"` does not.
   IT IS THE TARGET DOCUMENT'S SET, not the running realm's: the step names `target`, which is the element's
   node document, and `docctx` is that document's realm. */
static bool sandboxes_automatic_features(JSContext *docctx)
{
    return (document_active_sandbox_flags(docctx) & SANDBOX_AUTOMATIC_FEATURES) != 0;
}

/* §6.6.7 flush step 4's second disjunct — "or topDocument has non-null TARGET ELEMENT".
   A Document's target element is HTML §7.4.6.4 "Scrolling to a fragment"'s: that algorithm sets it from the
   document's indicated part and no other algorithm in any standard writes one, so core/dom/document.h owns the
   field and answers it. THIS STEP IS NOW THE READ IT IS RATHER THAN A PROBE — it asked
   `realm_awaits(docctx, "scrollTo", …)`, a NAME ON THE GLOBAL standing in for a Document field, and that proxy
   was wrong in both directions at once: installing CSSOM VIEW §4's `scrollTo` on the Window would have fired it
   while no Document could hold a target element, and building §7.4.6.4 — three of whose four observable effects
   have nothing to do with scrolling — would have left it silent at the moment this step came alive. Reading the
   field needs no two-sided assertion at all: the day §7.4.6.4 writes one, this step starts skipping the
   algorithm exactly as §6.6.7 says it must. */
static bool top_document_has_target_element(JSContext *docctx)
{
    return document_target_element(docctx) != NULL;
}

/* §6.6.7 flush steps 5.7-5.8 — "let inclusiveAncestorDocuments be a list consisting of the active document of
   doc's INCLUSIVE ANCESTOR NAVIGABLES" / "if any Document in inclusiveAncestorDocuments has non-null target
   element, then continue". Step 4 above is a single read and is written as one; THIS one is a CLIMB, and the
   climb is what is missing rather than the field.
   SO THE ASSERTION IS OVER THE FIELD AND NOT OVER A NAME, and `doc` itself is what it can be asked about: the
   list is INCLUSIVE, so doc is a member of it, and a target element on doc alone is already enough to make this
   step continue. It asked `realm_awaits(docctx, "scrollTo", …)` — see step 4 above for why a name on the global
   was neither necessary nor sufficient for a Document field. */
static bool an_ancestor_document_has_target_element(JSContext *docctx)
{
    DCHECK(document_target_element(docctx) == NULL,
           "HTML §6.6.7 \"The `autofocus` attribute\" flush autofocus candidates step 5.8 SKIPS a candidate "
           "when any of the active documents of its navigable's INCLUSIVE ANCESTOR NAVIGABLES has a non-null "
           "TARGET ELEMENT — a `#fragment` in an ancestor frame outranks a descendant's autofocus. A Document "
           "can hold one now, and this reads only doc's own: write step 5.7 as the collection of the active "
           "documents of doc's inclusive ancestor navigables that it is, and step 5.8 as the search over that "
           "list");
    return false;
}

/* §6.6.7 flush step 5.5 — "if doc's SCRIPT-BLOCKING STYLE SHEET SET is not empty, then return", leaving this
   candidate at the head of the list for the next rendering opportunity.
   THE PRODUCER THIS NAMES IS NOT `CSSStyleSheet`, AND IT USED TO BE. A CSSStyleSheet exists in this build now
   (core/css/css_style_sheet.c, created by §4.2.6's update a style block), and the set is still empty and
   provably stays empty — so had this gone on probing that name it would have aborted every page carrying both
   an `autofocus` and a `<style>`, on a claim §4.2.6 does not make. The set's real condition is the LAST clause
   of "contributes a script-blocking style sheet": "the user agent hasn't given up on loading that particular
   style sheet yet". An inline `<style>` has no critical subresources, so it is parsed and processed in the same
   turn and is off the set before any flush can see it; what puts an element ON it is a sheet whose bytes are
   still being FETCHED — §4.2.4's `<link rel=stylesheet>` (and an `@import` inside a sheet, which needs §6.4's
   CSSImportRule). `sheet` on HTMLLinkElement is the member that arrives with the first of those. */
static bool has_script_blocking_style_sheets(JSContext *docctx)
{
    realm_awaits(docctx, "HTMLLinkElement.prototype.sheet",
                 "HTML §6.6.7 flush autofocus candidates step 5.5 RETURNS, leaving the head candidate in the "
                 "list for the next rendering opportunity, while doc's SCRIPT-BLOCKING STYLE SHEET SET (HTML "
                 "§4.2.4) is not empty — the candidate is the best one but its document is not ready to be "
                 "focused. A `<link rel=stylesheet>` with a CSS style sheet is the element that can BE on that "
                 "set, because it is the one whose sheet is still loading while scripts run: give the Document "
                 "the set, append the link while its critical subresources are outstanding, remove it when they "
                 "complete, and read it here");
    return false;
}

/* ---- §6.6.7's INSERTION STEPS -------------------------------------------------------------------------------
 *
 * "When an element with the autofocus attribute specified is INSERTED INTO A DOCUMENT, run the following steps."
 * The standard's own note is why the list is not filtered here: "we do not check if an element is a focusable
 * area before storing it in the autofocus candidates list, because even if it is not a focusable area when it is
 * inserted, it could become one by the time flush autofocus candidates sees it." */
int autofocus_element_inserted(lxb_dom_element_t *el, JSStepHdr *h, uint8_t *ua_phase)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSContext *target, *topctx;
    JSValue wrap, list;
    int64_t at;
    bool allowed = false;
    int r;

    DCHECK(g_ready, "an element was inserted before autofocus_init declared §6.6.7's state");
    DCHECK(n->type == LXB_DOM_NODE_TYPE_ELEMENT, "§6.6.7's insertion steps ran for a node that is not an "
                                                 "element");
    /* The algorithm is stated over "an element with the AUTOFOCUS ATTRIBUTE SPECIFIED", so the attribute is the
       first question — asked here rather than at the caller, because the caller is DOM §4.2.3's per-node walk
       and every condition an insertion step has belongs to the step. "Specified" is presence. */
    if (!lxb_dom_element_has_attribute(el, (const lxb_char_t *)"autofocus", 9)) return 0;
    /* AND THE REST OF THAT SAME SENTENCE — "is INSERTED INTO A DOCUMENT" — which is a DEFINED TERM rather
       than prose, and is the condition these steps were missing. HTML §2.1.4 "DOM trees" defines it and its
       neighbour in ADJACENT paragraphs, spelled differently on purpose and pointing at two different DOM
       concepts: "A node is inserted into a document when the insertion steps are invoked with it as the
       argument and it is now in a document tree", against "A node becomes connected when the insertion steps
       are invoked with it as the argument and it is now connected". DOM §4.2.1 "Document tree" settles the
       first — "A node is in a document tree if its root is a document" — and DOM §4.2.2 "Shadow tree" the
       second: "A node is connected if its shadow-including root is a document". ROOT against SHADOW-INCLUDING
       ROOT, so an element in a shadow tree IS connected and is NOT in a document tree.
       IT IS ASKED HERE FOR THE REASON THE ATTRIBUTE ABOVE IS, and the callers must not ask it: DOM §4.2.3
       "Mutation algorithms" runs the insertion steps for "each shadow-including inclusive descendant" of the
       inserted node, so the mutation chokepoint is RIGHT to walk that way and right to gate only on
       connectedness — it drives every element insertion step there is, and this step's neighbours there
       (§4.8.2's `source`, §4.8.3's `img`, §4.6.8.20's `link`) are stated over hooks that DO reach a shadow
       tree. The steps therefore RUN for a node in a shadow tree and this one has to decline. Without the
       decline an `<input autofocus>` a script wrote into a shadow root became a candidate, and the flush would
       run §6.6.4's focusing steps on it — the four focus events at the page's own listeners, fired for an
       element no browser fires them for.
       `node_root` is DOM §4.4's "root" and is the primitive node_is_connected is built out of, one climb
       short of it — shadow_root_shadow_including_root is this walk plus the hop to the host — so asking it
       here is routing to the spelling the tree already has rather than writing a second one. */
    if (node_root(n)->type != LXB_DOM_NODE_TYPE_DOCUMENT) return 0;
    /* STEP 1 is the standard's own OPTIONAL return: "if the user has indicated (for example, by starting to
       type in a form control) that they do not wish focus to be changed, then optionally return." It is
       conditioned on an indication that arrives through an input device, and this user agent dispatches no
       trusted input event for one to arrive on — so there is no indication, and the branch not taken is the
       optional one the standard permits either way. */
    /* STEPS 2-3: "let target be the element's node document"; "if target is not fully active, then return". */
    target = n->owner_document ? document_active_realm_of(lxb_dom_interface_node(n->owner_document)) : NULL;
    if (!target || !document_fully_active(target)) return 0;
    if (sandboxes_automatic_features(target)) return 0;                                     /* step 4 */
    /* STEP 5's ALLOW FOCUS STEPS, as the REQUEST they are. Their second clause is §6.4.1's TRANSIENT
       ACTIVATION, which is UNKNOWN EXTERNAL STATE (core/html/user_activation.h), so the answer FORKS: this
       flow takes one arm and a sibling is snapshotted holding the other, and both reach code worth running —
       one returns here with the element never becoming a candidate, the other queues it for §8.1.7.3 step 7's
       flush and the four focus events that fire at the page's own listeners.
       THE FORK IS RETURNED to DOM §4.2.3's walk and forwarded by idl_tree_drain to the driving machine, which
       is what snapshots the flow; the re-entry lands back on this line inside the same node's phase, so
       nothing this node already had done to it happens twice.
       The first clause short-circuits, so a document that is same origin with its top-level document is
       answered without asking anything — which is every document in an ordinary page. Only an `autofocus`
       element inserted into a CROSS-ORIGIN-embedded document reaches the question. */
    r = focus_allow_focus_steps_run(target, h, ua_phase, &allowed);                         /* step 5 */
    if (r) {
        DCHECK(r == JS_STEP_FORK, "§6.6.6's allow focus steps answered §6.6.7's insertion steps with something "
                                  "other than a fork — the only thing they ask is §6.4.1's activation state");
        return r;
    }
    if (!allowed) return 0;
    topctx = top_document_realm(target);                                                    /* step 6 */
    if (!topctx) return 0;
    /* STEP 7: "if topDocument's autofocus processed flag is false, then REMOVE the element from topDocument's
       autofocus candidates, and APPEND the element to topDocument's autofocus candidates." Remove-then-append
       rather than append-if-absent: re-inserting an element MOVES it to the back of the queue, which is what
       makes the last-inserted `autofocus` element the one a page that re-parents its dialog gets. */
    if (af_processed(topctx)) return 0;
    /* The wrapper is minted in the ELEMENT's own realm — the DOM's identity table gives a node one wrapper
       whatever realm asks, and its prototype comes from the realm that first wrapped it, which for an element
       of `target`'s tree is `target`. */
    wrap = node_wrap(target, n);
    list = af_candidates(topctx);
    at = list_index_of(topctx, list, wrap);
    if (at >= 0) list_remove_at(topctx, list, (uint32_t)at);
    JS_DefinePropertyValueUint32(topctx, list, list_len(topctx, list), wrap, JS_PROP_C_W_E);   /* CONSUMES wrap */
    JS_FreeValue(topctx, list);
    return 0;
}

/* THE SAME STEPS FOR THE TREE THE PARSER BUILT, and the one caller with NO DRIVING MACHINE: this runs inside
   document install, at the pre-boot COW baseline, where no flow exists to snapshot. The header is therefore
   NULL — and that is not a shape the steps tolerate, it is one focus_allow_focus_steps_run ASSERTS against at
   the moment the question is reached, so a parsed tree that needs the fork names the mechanism to build rather
   than silently taking an arm. Every step before that question is decided without asking, which is why this
   walk is correct for every document whose parsed tree does not reach it.

   THE WALK IS LIGHT, AND THAT IS §6.6.7'S OWN ANSWER RATHER THAN AN OMISSION IN IT — it is the one walk in
   this install sequence whose steps are stated over "inserted into a document", and the paragraph above at the
   attribute test is why that phrase decides the tree order: it holds only where the element's ROOT is a
   document, which a shadow tree's is not. So the parsed tree's `<template shadowrootmode=open><input
   autofocus>` is correctly invisible here, and routing this walk to shadow-including tree order would be a
   SPEC REGRESSION rather than a widening.
   §4.8.5'S PARSED-IFRAME WALK BESIDE THIS ONE IS THE CONTRAST AND NOT THE PRECEDENT. It is stated over the
   POST-CONNECTION steps, which DOM §4.2.3 "Mutation algorithms" gates on "if node is connected" — so it is
   shadow-including for exactly the reason this walk is not, and the two sit one line apart in document_install
   disagreeing on tree order because the STANDARD disagrees about their hooks. A neighbouring walk's tree order
   is evidence about the hook ITS feature is stated over and about nothing else; the majority in this sequence
   is not evidence about this one. */
void autofocus_document_parsed(JSContext *ctx)
{
    lxb_dom_node_t *root = document_root_node(ctx), *n;
    uint8_t ua_phase = 0;

    DCHECK(g_ready, "a parsed document reached §6.6.7 before autofocus_init declared its state");
    for (n = root; n; n = node_next_in(n, root)) {
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
            int r = autofocus_element_inserted(lxb_dom_interface_element(n), NULL, &ua_phase);

            DCHECK(r == 0, "§6.6.7's insertion steps parked while walking the tree the PARSER built — that walk "
                           "runs inside document install, which has no flow and no machine to park at");
            (void)r;
        }
    }
}

/* ---- THE FOUR STEPS §6.12's AND §4.11.4's FOCUSING STEPS BOTH END IN ---------------------------------------
 *
 * HTML §6.12 The popover attribute's POPOVER FOCUSING STEPS and HTML §4.11.4 The dialog element's DIALOG
 * FOCUSING STEPS are each ten steps, and their last four are the SAME four, word for word:
 *   7. "Let topDocument be control's node navigable's top-level traversable's active document."
 *   8. "If control's node document's origin is not the same as the origin of topDocument, then return."
 *   9. "Empty topDocument's autofocus candidates."
 *   10. "Set topDocument's autofocus processed flag to true."
 * They live HERE and not at either caller because the state they act on is §6.6.7's, and because two copies of
 * one sentence is two chances for one case to be read differently — the same argument this file's own
 * top_document_realm note makes, and the reason §7.1.1's same-origin question has one answer in
 * core/frame/window_proxy.c rather than one per asker.
 *
 * STEPS 9 AND 10 ARE ONE OPERATION AND ARE EXPORTED AS ONE. The note above af_record gives the reason: the two
 * pieces of state are written together, and a reader that saw one without the other would run the whole
 * algorithm a second time. Handing a caller two doors would let it take one.
 *
 * `ctlctx` IS THE CONTROL'S NODE DOCUMENT'S REALM — steps 7 and 8 both name `control`, not the subject, and the
 * two are the same element only until a caller's autofocus-delegate arm lands. */
void autofocus_focusing_steps_tail(JSContext *ctlctx)
{
    JSContext *topctx;
    JSValue list;

    DCHECK(g_ready, "a focusing steps tail reached §6.6.7 before autofocus_init declared its state");
    /* A CONTROL WITH NO LIVE DOCUMENT REALM HAS NO NAVIGABLE, SO STEP 7 RESOLVES NO topDocument AND THERE IS
       NOTHING FOR STEPS 9 AND 10 TO WRITE. This is a POSITIVE answer and not a swallowed error, which is why it
       is a return and not an assert: step 6 has just run §6.6.4's focusing steps, which fire `blur`,
       `focusout`, `focus` and `focusin` at the PAGE's own listeners, and one of those may navigate the
       control's document away — so the null is a state a page produces, not one this engine's logic excludes,
       and §WHOSE-BYTES-STATE-THE-VALUE reserves DCHECK for the second. It is also what keeps the dereference
       below out of a release build that has no assert in front of it. */
    if (!ctlctx) return;
    topctx = top_document_realm(ctlctx);                                                    /* step 7 */
    if (!topctx) return;
    /* Step 8. §7.1.1's SAME ORIGIN over the two origin RECORDS, asked through the one place that answers it;
       a top-level document is its own top, so this is true for one — INCLUDING one whose origin is opaque,
       because §7.1.1 step 1 makes an opaque origin same origin with itself. */
    if (!window_proxy_same_origin_with_top(ctlctx)) return;
    list = af_candidates(topctx);
    list_truncate(topctx, list, 0);                                                         /* step 9 */
    JS_FreeValue(topctx, list);
    af_mark_processed(topctx);                                                              /* step 10 */
}

/* ---- FLUSH AUTOFOCUS CANDIDATES, as a machine ---------------------------------------------------------------
 *
 * IT RESTS ONCE PER CANDIDATE, and that is not decoration: step 5 is a `while` over a list a page controls the
 * length of, and a stage that walked it to the end would be a span the scheduler cannot preempt. The walk needs
 * NO CURSOR to be resumable, because every iteration of step 5 either removes candidates[0] or returns — the
 * list is the cursor, and a resume looks at its head again. */
#define FLUSH_STAGES(X) \
    X(AF_START,     "HTML §6.6.7 flush autofocus candidates steps 1-4 (the processed flag, the candidates, the " \
                    "empty check, and the early return that empties the list when topDocument's focus is "       \
                    "already placed)")                                                                          \
    X(AF_CANDIDATE, "HTML §6.6.7 flush autofocus candidates step 5 (one candidate per rest: its document's "     \
                    "fully-active and top-level-traversable tests, its script-blocking style sheets, the "       \
                    "ancestor target-element skip, and getting its focusable area)")                             \
    X(AF_FOCUS,     "HTML §6.6.7 flush autofocus candidates step 5.11.3 (run HTML §6.6.4's focusing steps for "  \
                    "the candidate — which fires blur/focusout down the old focus chain and focus/focusin up "   \
                    "the new one)")
enum { IDL_STEP_STAGE_BASE(FLUSH_STAGES) FLUSH_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const FLUSH_STEPS[] = { FLUSH_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint8_t fphase;                       /* step 5.11.3's focusing-steps request */
    JSValue target;                       /* the candidate being focused, held across it (owned) */
    JSValue cb[FOCUS_ELEMENT_CB_SLOTS];   /* that request's buffer — its width is focus.h's, not a number */
} FlushState;

static void flush_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    FlushState *s = st;
    int k;

    v->val(ctx, &s->target);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

/* The realm whose ACTIVE DOCUMENT a candidate's node document is. §6.6.7 step 5.4 admits a candidate from any
   document under topDocument's top-level traversable, so this is routinely a CHILD realm and never assumed to
   be the flushing one. */
static JSContext *candidate_realm(JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);

    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "§6.6.7's autofocus candidates held something that is not an element — the insertion steps append "
           "the element they ran for, and nothing else reaches the list");
    if (!n || !n->owner_document) return NULL;
    return document_active_realm_of(lxb_dom_interface_node(n->owner_document));
}

static int flush_step(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                      JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    FlushState *s = state;
    JSValue list;
    int k, r;

    (void)argc; (void)argv;
    *presult = JS_UNDEFINED;
    /* THE DELIVERED VALUE BELONGS TO THE ONE REQUEST THIS MACHINE MAKES, and `fphase` is exactly the flag for
       whether one is outstanding — so it is released here, once, on every other re-entry. */
    if (s->fphase == 0) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }

    if (hdr->stage == AF_START) {
        /* EVERY OWNED FIELD IS ON THE STATE BEFORE ANYTHING THAT CAN FAIL — the failure path tears this state
           down through flush_visit, which names exactly what the state owns and nothing else. */
        s->target = JS_UNDEFINED;
        s->fphase = 0;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;

        DCHECK(g_ready, "§6.6.7's flush ran before autofocus_init declared its state");
        DCHECK(window_proxy_is_top_level(document_window_proxy(ctx)),
               "§6.6.7's flush autofocus candidates ran for a document that is not a top-level traversable's "
               "active document — §8.1.7.3 step 7 states that as its condition, and the insertion steps append "
               "only to the TOP document's list, so any other document's is empty by construction and flushing "
               "it would be a walk that can never do anything");
        if (af_processed(ctx)) return 0;                                                    /* step 1 */
        list = af_candidates(ctx);                                                          /* step 2 */
        if (list_len(ctx, list) == 0) { JS_FreeValue(ctx, list); return 0; }                /* step 3 */
        /* STEP 4: "if topDocument's focused area is not topDocument itself, or topDocument has non-null target
           element" — the page, a script or a fragment has already placed the focus, and an autofocus must not
           take it back. Both halves discard the list and mark it processed, so this document never tries again. */
        if (!focus_focused_area_is_viewport(ctx) || top_document_has_target_element(ctx)) {
            list_truncate(ctx, list, 0);                                                    /* step 4.1 */
            af_mark_processed(ctx);                                                         /* step 4.2 */
            JS_FreeValue(ctx, list);
            return 0;                                                                       /* step 4.3 */
        }
        JS_FreeValue(ctx, list);
        STEP_GOTO(hdr->stage, AF_CANDIDATE, &s->fphase, NULL);
        return JS_STEP_YIELD;
    }

    if (hdr->stage == AF_CANDIDATE) {
        JSContext *elctx;
        LayoutJob *job;
        JSValue el;
        bool exists;

        list = af_candidates(ctx);
        if (list_len(ctx, list) == 0) {          /* step 5's `while candidates is not empty` is over */
            JS_FreeValue(ctx, list);
            return 0;
        }
        el = JS_GetPropertyUint32(ctx, list, 0);                                            /* step 5.1 */
        elctx = candidate_realm(el);                                                        /* step 5.2 */
        /* STEP 5.3 — a document that is no realm's ACTIVE document is not the active document of a navigable
           either, so §7.3.1's first conjunct already fails for it. */
        if (!elctx || !document_fully_active(elctx)) {
            list_remove_at(ctx, list, 0);
            JS_FreeValue(ctx, el);
            JS_FreeValue(ctx, list);
            return JS_STEP_YIELD;
        }
        /* STEP 5.4: "if doc's node navigable's top-level traversable is not the same as topDocument's node
           navigable" — topDocument IS its traversable's active document (AF_START asserted it), so comparing
           the two documents' realms compares the two navigables. */
        if (top_document_realm(elctx) != ctx) {
            list_remove_at(ctx, list, 0);
            JS_FreeValue(ctx, el);
            JS_FreeValue(ctx, list);
            return JS_STEP_YIELD;
        }
        /* STEP 5.5 RETURNS WITHOUT REMOVING — the candidate stays at the head and the flag stays false, so the
           next rendering opportunity tries the same one again. */
        if (has_script_blocking_style_sheets(elctx)) {
            JS_FreeValue(ctx, el);
            JS_FreeValue(ctx, list);
            return 0;
        }
        list_remove_at(ctx, list, 0);                                                       /* step 5.6 */
        if (an_ancestor_document_has_target_element(elctx)) {                          /* steps 5.7-5.8 */
            JS_FreeValue(ctx, el);
            JS_FreeValue(ctx, list);
            return JS_STEP_YIELD;
        }
        /* STEPS 5.9-5.10: target is the element, or the focusable area it yields, decided on a layout job this
           activation owns, so each candidate's box test reads its cascade record. */
        job = layout_job_new();
        layout_job_enter(job);
        exists = focus_focusable_area_exists(elctx, el);
        layout_job_leave(job);
        layout_job_free(job);
        if (!exists) {
            JS_FreeValue(ctx, el);
            JS_FreeValue(ctx, list);
            return JS_STEP_YIELD;
        }
        /* STEP 5.11.1-5.11.2, BEFORE the focusing steps run and not after: the algorithm commits to this
           candidate first, so a `focus` listener that inserts another `autofocus` element finds the flag
           already set and appends nothing (the insertion steps' own step 7). */
        list_truncate(ctx, list, 0);                                                        /* step 5.11.1 */
        af_mark_processed(ctx);                                                             /* step 5.11.2 */
        JS_FreeValue(ctx, list);
        s->target = el;                          /* ownership moves onto the state for the request below */
        STEP_GOTO(hdr->stage, AF_FOCUS, &s->fphase, NULL);
    }

    DCHECK(hdr->stage == AF_FOCUS, "§6.6.7's flush resumed into a stage the algorithm does not have");
    {
        /* STEP 5.11.3: "run the focusing steps for target." The realm is re-derived rather than remembered
           because a `JSContext *` is not a value a snapshot can carry across a park; the ELEMENT is, and it is
           what the state holds. */
        JSContext *elctx = candidate_realm(s->target);

        DCHECK(elctx != NULL,
               "§6.6.7 step 5.11.3 reached a candidate whose node document is no realm's active document — step "
               "5.3 admitted it as fully active, and nothing between the two runs a line of the page's code");
        r = focus_element_run(elctx, s->target, &s->fphase, STEP_CB(s->cb), cb_result, out_cb, out_argc);
        if (r > 0) return r;                     /* parked on the page's focus listeners */
        DCHECK(r == 0, "§6.6.4's focusing steps answered §6.6.7 with neither a park nor a completion");
        JS_FreeValue(ctx, s->target);
        s->target = JS_UNDEFINED;
        /* Step 5.11.1 emptied the list, so step 5's `while` has nothing left to look at. */
        return 0;
    }
}

static const IdlStepDecl FLUSH_STEP = {
    flush_step, sizeof(FlushState), flush_visit, NULL,
    "HTML §6.6.7 flush autofocus candidates, run by §8.1.7.3 update the rendering step 7",
    FLUSH_STEPS
};

/* THE INTERNAL DOOR, MINTED IN topDocument's OWN REALM, for core/html/focus.c's reason: a step function carries
   its DEFINING realm, and this machine reads the candidates list, the focused area and the traversable off that
   ctx. It is minted through idl_step_function like every declared member, which is what keeps the pool's name
   for it — a hand-written JS_NewCFunction2 leaves the machine anonymous in every diagnostic. OWNED. */
static JSValue flush_door_new(JSContext *ctx)
{
    JSValue fn;

    DCHECK(g_id_flush >= 0, "the rendering algorithm reached §6.6.7's flush before autofocus_init declared it");
    fn = idl_step_function(ctx, "flushAutofocusCandidates", g_id_flush);
    CHECK(!JS_IsException(fn), "autofocus: §6.6.7's flush door could not be allocated");
    return fn;
}

int autofocus_flush_run(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValue in,
                        JSValue **out_cb, int *out_argc)
{
    JSValue out = JS_UNDEFINED;
    int r;

    /* ASKED ON BOTH LEGS, because the resume leg forwards the same capacity and a caller that got the first one
       right by accident must not get the second one wrong in silence. */
    DCHECK(cb_cap >= AUTOFOCUS_FLUSH_CB_SLOTS,
           "§8.1.7.3 step 7's flush request was handed a buffer narrower than step_call_run's [this, func] "
           "shape");
    if (*phase == 0) {
        JSValue fn = flush_door_new(ctx);

        /* step_call_run DUPS the callee into the request buffer, which is what holds it across the suspension —
           so this realm's door is released here and the parked call still owns one. */
        r = step_call_run(ctx, phase, cb, cb_cap, fn, JS_UNDEFINED, 0, NULL, in, &out, out_cb, out_argc);
        JS_FreeValue(ctx, fn);
        DCHECK(r == JS_STEP_CALL, "§8.1.7.3 step 7's flush request answered without parking");
        return r;
    }
    r = step_call_run(ctx, phase, cb, cb_cap, JS_UNDEFINED, JS_UNDEFINED, 0, NULL, in, &out, out_cb, out_argc);
    DCHECK(r == 0, "§6.6.7's flush resumed into something other than its answer");
    DCHECK(JS_IsUndefined(out),
           "§6.6.7's flush answered with a value — the algorithm has no result, so a value here is a member's "
           "return leaking through the door");
    JS_FreeValue(ctx, out);
    return 0;
}

/* ---- declaration and install -------------------------------------------------------------------------------- */

void autofocus_init(JSContext *ctx)
{
    DCHECK(!g_ready, "autofocus_init ran twice — §6.6.7's machine is declared once per agent");
    g_slot = realm_value_declare(ctx, "HTML §6.6.7 autofocus candidates and processed flag");
    g_id_flush = idl_method_id_step(ctx, NULL, 0, NULL, 0, &FLUSH_STEP, 0);
    g_ready = 1;
    /* WHAT THIS COMPONENT HOLDS FOR THE AGENT, DECLARED — core/agent_state.h. The row is `document` and
       NOT this file: §6.6.7's machine is declared from document_init, so document_agent_free is the release that
       reaches this one, and a sub-component names the row that releases it. The class id was minted
       inside core/platform.c's declare column and named to no declaration, which is the direction that
       file's conservation identity aborts on — a handle nothing gives back, read by the next agent's
       own init as a latch. */
    agent_state_realm_slot("document", &g_slot,
                           "HTML §6.6.7's per-realm autofocus candidates and processed flag");
}

void autofocus_install_document(JSContext *ctx)
{
    JSValue rec, list;

    DCHECK(g_ready, "§6.6.7's per-document state was installed before autofocus_init ran");
    rec = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(rec), "autofocus: this realm's §6.6.7 record could not be allocated");
    list = JS_NewArray(ctx);
    CHECK(!JS_IsException(list), "autofocus: this realm's §6.6.7 candidates list could not be allocated");
    JS_SetPropertyStr(ctx, rec, "candidates", list);
    JS_SetPropertyStr(ctx, rec, "processed", JS_FALSE);
    realm_value_set(ctx, g_slot, rec);
}

/* RELEASED BY ITS DECLARER — §6.6.7's machine is declared from document_init, so document_agent_free gives it
   back. The per-realm candidates list and processed flag go with their contexts; the slot id, the flush
   machine's pool entry and the latch are the agent's. */
void autofocus_free(void)
{
    DCHECK(g_ready, "§6.6.7's autofocus machine was released in an agent that never declared it");
    g_ready = 0;
    g_id_flush = -1;
    /* THE SLOT IS NOT PUT BACK HERE ANY MORE. It is declared under `document`, whose release ends in
       agent_state_undo — one reset, computed from the registry that already holds this slot's address
       and its kind. A line here as well would be a SECOND resetter beside that one, which is the pair
       core/agent_state.h's undo exists to stop being kept by hand. */
    /* AND THE CASCADE REACHED THIS FILE — the claim that entitles document_agent_free's last line to put
       this file's slot back. See core/agent_state.h's agent_state_reached. */
    agent_state_reached("document");
}
