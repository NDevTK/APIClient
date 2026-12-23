/* CSSOM §6.2 — CSS style sheet collections. See style_sheet_list.h for where the list lives and why.
 *
 * "AT THE APPROPRIATE LOCATION" IS TREE ORDER, AND THE LIST'S OWN ORDER IS WHAT MAKES FINDING IT O(TREE).
 * The naive reading — for each node in the tree, ask whether any sheet in the list owns it — is O(tree x list)
 * per insertion. It is not needed, because this function is the ONLY thing that ever inserts and it therefore
 * MAINTAINS the invariant it wants to use: the list is already in tree order, so at any point in the walk the
 * only sheet whose owner could be the node under the cursor is the one at the running count. One list read per
 * node, and the invariant is asserted rather than assumed.
 *
 * THE INDEXED VIEW IS LIVE BECAUSE IT SHARES THE ARRAY OBJECT. §6.1.2's own note about `cssRules` — "even
 * though the returned object is read-only it can nevertheless change over time due to its liveness status" —
 * is the same requirement one level up: `document.styleSheets` is [SameObject], so a page holds ONE
 * StyleSheetList across every mutation, and it must see sheets added after it was minted. The collection holds
 * the very Array the root's wrapper holds, and add/remove mutate that Array in place. Rebuilding a fresh Array
 * on each mutation would leave every StyleSheetList ever handed out pointing at a snapshot. */
#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/css/css_cascade_pass.h"   /* the layout job's record a cascade-input write may not land inside */
#include "core/css/css_style_sheet.h"
#include "core/css/style_sheet_list.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/html/html_link.h"   /* a link's alternate and explicitly enabled states */
#include "core/idl_args.h"
#include "core/idl_index_arg.h"
#include "core/idl_indexed.h"
#include "core/idl_observable_array.h"
#include "core/realm.h"
#include "core/rendering/visual_update.h"   /* a document's sheet list moving is a visible effect */
#include "solver/concolic.h"

static JSClassID g_list_class;
/* THE FOUR PRIVATE KEYS, all Symbols so a page can neither see nor forge one, and all read as own SLOTS.
   `g_sheets_key` hangs §6.2's Array off the ROOT's wrapper; `g_view_key` hangs the [SameObject] collection off
   that same wrapper; `g_holder_key` hangs the root's wrapper off the SHEET, which is how a removal finds the
   list it was added to; and `g_backing_key` hangs the very same Array off the COLLECTION.
   THE LAST TWO OF THOSE ARE TWO KEYS FOR ONE ARRAY ON PURPOSE. The collection's slot is also its BRAND — an
   indexed-property object is what anything with an indexed getter is, so the own slot is the only thing that
   tells one collection from another — and the root's wrapper carries the array as well. One key for both would
   have made `StyleSheetList.prototype.length.call(document)` answer instead of throwing, because a Document
   would have passed the brand check on the strength of holding its own list. */
static JSValue g_sheets_key = JS_UNDEFINED, g_view_key = JS_UNDEFINED, g_holder_key = JS_UNDEFINED,
               g_backing_key = JS_UNDEFINED,
               g_preferred_key = JS_UNDEFINED,   /* the preferred style sheet set's name, on the document's wrapper */
               g_adopted_key = JS_UNDEFINED,     /* adoptedStyleSheets' backing list, on the root's wrapper */
               g_adopted_view_key = JS_UNDEFINED,   /* and its observable array, there too */
               g_paid_key = JS_UNDEFINED;        /* style_sheet_list_pay's mark, on the root's wrapper */
static JSAtom  g_atom_sheets = JS_ATOM_NULL, g_atom_view = JS_ATOM_NULL, g_atom_holder = JS_ATOM_NULL,
               g_atom_backing = JS_ATOM_NULL, g_atom_preferred = JS_ATOM_NULL,
               g_atom_adopted = JS_ATOM_NULL, g_atom_adopted_view = JS_ATOM_NULL,
               g_atom_paid = JS_ATOM_NULL;
static int     g_id_item = -1, g_id_adopted_set = -1;
static int     g_adopted_type = -1;   /* adoptedStyleSheets among core/idl_observable_array.h's types */

/* ---- INFRA's list operations over a JS Array ------------------------------------------------------------- */

static uint32_t list_len(JSContext *ctx, JSValueConst list)
{
    JSValue len = JS_GetPropertyStr(ctx, list, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    return n;
}

/* Element `i` of the document's list of CSS style sheets, an Array of the page's realm this file owns, written by
   [[DefineOwnProperty]] (ECMA-262 §7.3.6 CreateDataPropertyOrThrow): a [[Set]] at or past its end consults
   %Array.prototype%, where a page may put a setter. Takes `v`. */
static void sheet_list_put(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v)
{
    CHECK(JS_DefinePropertyValueUint32(ctx, list, i, v, JS_PROP_C_W_E) >= 0, "CSSOM: OOM writing the style sheet list");
}

/* INFRA's "insert at" — opens the gap, which is what "at the appropriate location" needs and what an append
   cannot do: a `<style>` prepended to the head belongs at index 0 however late the page wrote it. */
static void list_insert_at(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v)   /* CONSUMES v */
{
    uint32_t n = list_len(ctx, list), k;

    DCHECK(i <= n, "§6.2 inserted a CSS style sheet at an index past the end of the list");
    for (k = n; k > i; k--)
        sheet_list_put(ctx, list, k, JS_GetPropertyUint32(ctx, list, k - 1));
    sheet_list_put(ctx, list, i, v);
}

/* INFRA's "remove", which CLOSES the gap — the list is dense and its indices ARE §6.2.2's supported property
   indices, so a hole would be a `styleSheets[i]` of undefined between two real sheets. */
static void list_remove_at(JSContext *ctx, JSValueConst list, uint32_t i)
{
    uint32_t n = list_len(ctx, list), k;

    DCHECK(i < n, "§6.2 removed a CSS style sheet at an index the list does not have");
    for (k = i + 1; k < n; k++)
        sheet_list_put(ctx, list, k - 1, JS_GetPropertyUint32(ctx, list, k));
    JS_SetPropertyStr(ctx, (JSValue)list, "length", JS_NewUint32(ctx, n - 1));
}

/* Membership by OBJECT IDENTITY: §6.1's create mints exactly one object per sheet, so the sheet a removal holds
   is pointer-identical to the one the add put in. */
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

/* ---- the list a root keeps ------------------------------------------------------------------------------- */

/* THE LIST A ROOT ALREADY HAS, or JS_UNDEFINED — the READ, with NO mint. It is its own function because the
   two callers ask two different questions and only one of them may answer by creating: an ADD is entitled to
   bring the list into existence, and a REMOVE asking the same function would answer its own question by
   MINTING AN EMPTY ARRAY and then reporting the sheet missing from it. That is one predicate answering two
   questions, and the cost landed on the reader of the removal's abort, which could not tell "this root has no
   list at all" from "this sheet is not in the list it has". OWNED. */
static JSValue root_sheets_existing(JSContext *ctx, JSValueConst root_wrap)
{
    JSValue cur;

    DCHECK(g_atom_sheets != JS_ATOM_NULL, "§6.2's list was asked for before style_sheet_list_init ran");
    if (JS_GetOwnSlot(ctx, &cur, root_wrap, g_atom_sheets) <= 0) return JS_UNDEFINED;
    if (JS_IsArray(cur)) return cur;
    JS_FreeValue(ctx, cur);
    return JS_UNDEFINED;
}

/* The Array of `root_wrap`'s CSS style sheets, CREATING it when the root has none. Creating it here rather than
   at the root's construction is what keeps a document that declares no styles from carrying one.
   THIS COMMENT USED TO SAY "a flow that made it owns it (the delta skips a flow's own creations, which is
   correct — NO OTHER FLOW CAN SEE THIS ONE'S ARRAY)", and that is false the line after the array is made: it
   is PUBLISHED onto `root_wrap`, which every flow reaches, and onto every [SameObject] StyleSheetList the page
   holds. The delta's skip is gated on the ARRAY's own age, not on who can reach it, so what the sentence
   described is a write regime and not a privacy guarantee. It is rewritten rather than deleted because a
   reader who re-derives it from the skip's name will write it again. OWNED. */
static JSValue root_sheets(JSContext *ctx, JSValueConst root_wrap)
{
    JSValue cur = root_sheets_existing(ctx, root_wrap);

    if (JS_IsArray(cur)) return cur;
    cur = JS_NewArray(ctx);
    CHECK(!JS_IsException(cur), "§6.2's list of document or shadow root CSS style sheets could not be allocated");
    JS_SetProperty(ctx, (JSValue)root_wrap, g_atom_sheets, JS_DupValue(ctx, cur));
    return cur;
}

/* The WRAPPER of `owner`'s root — the Document or the ShadowRoot whose collection the sheet belongs to. OWNED. */
static JSValue root_wrap_of(JSContext *ctx, lxb_dom_node_t *owner)
{
    lxb_dom_node_t *root = node_root(owner);
    JSValue w;

    DCHECK(root->type == LXB_DOM_NODE_TYPE_DOCUMENT || shadow_root_is(root),
           "§6.2's list belongs to a DOCUMENT or a SHADOW ROOT, and an owner node's root is neither — HTML "
           "§4.2.6 step 3 returns for an element that is not connected, so an element that reached the add is "
           "one whose shadow-including root is a document and whose own root is therefore one of the two");
    w = node_wrap(ctx, root);
    DCHECK(JS_IsObject(w), "§6.2's list could not reach the wrapper of the root that holds it");
    return w;
}

/* §6.2's "at the appropriate location" — TREE ORDER over the owner nodes. Returns the index `owner`'s sheet
   belongs at, using the order the list is already in (see the file header). */
static uint32_t appropriate_location(JSContext *ctx, JSValueConst list, lxb_dom_node_t *root,
                                     lxb_dom_node_t *owner)
{
    uint32_t n = list_len(ctx, list), at = 0;
    lxb_dom_node_t *p;

    for (p = root; p; p = node_next_in(p, root)) {
        JSValue s;
        lxb_dom_node_t *o;

        if (p == owner) return at;
        if (at >= n) continue;   /* past every sheet already listed; only `owner` is still being looked for */
        s = JS_GetPropertyUint32(ctx, list, at);
        o = css_style_sheet_owner_node(s);
        JS_FreeValue(ctx, s);
        DCHECK(o != NULL,
               "§6.2's list holds a CSS style sheet with no owner node — the removal that nulls one takes the "
               "sheet out of the list first, so a listed sheet always has the node its position is decided by");
        if (p == o) at++;
    }
    DFAIL("§6.2's add walked the whole of the root's tree without reaching the owner node it was placing — the "
          "root was taken FROM that node, so the walk that starts there must reach it");
    return at;
}

void style_sheet_list_add(JSContext *ctx, JSValueConst sheet, JSValueConst owner_node)
{
    lxb_dom_node_t *owner = node_of(owner_node);
    JSValue root_wrap, list;

    DCHECK(css_style_sheet_is(sheet), "§6.2's add was given something that is not a CSS style sheet");
    /* A cascade input moving while a layout job holds its record (core/css/css_cascade_pass.h) crashes at the write. */
    DCHECK(!css_cascade_record_is_held(),
           "CSSOM §6.2's ADD A CSS STYLE SHEET ran while css-cascade-5 §4.2 \"Cascaded Values\"' record was held "
           "by a layout job. The author origin IS this list, read for the element's own root, and every "
           "cascaded value this render has already "
           "served was the winner of a cascade over the sheet graph this write is replacing — "
           "nothing else in this engine can see that happen, because the tree version does not move "
           "for it. "
           "Layout reads the cascade and writes none of its inputs: find the write reached from inside "
           "a layout job's activation (core/layout/layout_job.h) and take it out of the walk");
    css_cascade_sheets_written();
    /* §6.2's create is the only caller, and every sheet IT builds has an owner node. Two other kinds of sheet
       have none, and neither belongs in a document's collection: an @import'd sheet (a parent CSS style sheet
       and an owner CSS rule, no owner node) and a CONSTRUCTED one. The constructed one exists in this build —
       CSSOM §6.1's create a constructed CSSStyleSheet, core/css/css_style_sheet.c — and it does not reach this
       function, because it is a different creator rather than this one with the add skipped; that is what the
       assert below now guards rather than predicts. The @import'd one is still to come, and it is the same
       decision: it must not silently root itself at whatever tree its parent's owner happens to be in. */
    DCHECK(owner != NULL,
           "§6.2's add a CSS style sheet was given a sheet with NO OWNER NODE. The only such sheets are one an "
           "@import at-rule pulled in (CSSOM §6.4.4's CSSImportRule) and one §6.1's constructor made, and "
           "NEITHER belongs in the list of document CSS style sheets — `document.styleSheets` holds the "
           "top-level sheets, and a constructed sheet reaches a document only through adoptedStyleSheets. The "
           "constructed one is built and mints WITHOUT this add; an @import'd one reaching here is a creator "
           "that routed through the wrong algorithm");
    visual_update_document_changed(owner->owner_document);   /* a visible effect (core/rendering/visual_update.h) */
    root_wrap = root_wrap_of(ctx, owner);
    list = root_sheets(ctx, root_wrap);
    DCHECK(list_index_of(ctx, list, sheet) < 0,
           "§6.2 added a CSS style sheet that is already in the list — a sheet is created once and removed "
           "before it is replaced, so a second add means a removal was skipped");
    list_insert_at(ctx, list, appropriate_location(ctx, list, node_root(owner), owner),
                   JS_DupValue(ctx, sheet));
    /* WHICH LIST, RECORDED — see the header. It is a slot on the SHEET, so it forks and parks with everything
       else, and it is the only thing a removal after the element has left the tree can trust. */
    JS_SetProperty(ctx, (JSValue)sheet, g_atom_holder, root_wrap);   /* CONSUMES root_wrap */
    JS_FreeValue(ctx, list);
}

void style_sheet_list_remove(JSContext *ctx, JSValueConst sheet)
{
    JSValue root_wrap, list;
    int64_t at;

    DCHECK(css_style_sheet_is(sheet), "§6.2's remove was given something that is not a CSS style sheet");
    /* A cascade input moving while a layout job holds its record (core/css/css_cascade_pass.h) crashes at the write. */
    DCHECK(!css_cascade_record_is_held(),
           "CSSOM §6.2's REMOVE A CSS STYLE SHEET ran while css-cascade-5 §4.2 \"Cascaded Values\"' record was held "
           "by a layout job. The author origin IS this list, read for the element's own root, and every "
           "cascaded value this render has already "
           "served was the winner of a cascade over the sheet graph this write is replacing — "
           "nothing else in this engine can see that happen, because the tree version does not move "
           "for it. "
           "Layout reads the cascade and writes none of its inputs: find the write reached from inside "
           "a layout job's activation (core/layout/layout_job.h) and take it out of the walk");
    css_cascade_sheets_written();
    if (JS_GetOwnSlot(ctx, &root_wrap, sheet, g_atom_holder) <= 0) root_wrap = JS_UNDEFINED;
    DCHECK(JS_IsObject(root_wrap),
           "§6.2's remove a CSS style sheet reached a sheet that no add ever put in a list — §6.1's create runs "
           "the add steps for every sheet it makes, so a sheet with no recorded holder is one built by a path "
           "that skipped them");
    /* THE READ, NEVER THE MINT — see root_sheets_existing. A removal that could create the list would answer
       its own question with an empty Array and charge the miss to the sheet. */
    visual_update_document_changed(css_style_sheet_node_document(sheet));   /* a visible effect */
    list = root_sheets_existing(ctx, root_wrap);
    DCHECK(JS_IsArray(list),
           "§6.2's remove a CSS style sheet reached a holder that has NO LIST AT ALL — the add that recorded "
           "this holder hung the Array off this very wrapper one statement before it wrote the holder, so a "
           "wrapper with no Array means the ADD'S SLOT WRITE IS NOT APPLIED IN THIS FLOW WHILE THE SHEET'S "
           "HOLDER WRITE IS. That is the pair coming apart at the SLOT rather than at the membership, and it "
           "is a question about the delta and not about this list: ask which of the two writes this flow's "
           "delta holds before changing anything here");
    at = JS_IsArray(list) ? list_index_of(ctx, list, sheet) : -1;
    DCHECK(at >= 0,
           "§6.2's remove a CSS style sheet did not find the sheet in the list the holder it recorded holds. "
           "THIS MESSAGE USED TO SAY \"the holder slot and the list are written together and nothing else "
           "writes either\", and that is true of the SOURCE ORDER and false of the STORAGE: the membership "
           "goes into an Array the ROOT'S WRAPPER holds and the holder into a slot on the SHEET, and the "
           "per-flow delta decides the two separately, because its capture is gated on the AGE of the object "
           "being written and those are two objects of very different ages — a sheet is minted one call before "
           "its holder write and a root's wrapper long predates both. An unapply that reverts the membership "
           "and not the holder leaves exactly this state. Establish WHICH of the two writes this flow's delta "
           "holds; the repair is wherever that asymmetry is decided, not here");
    /* THE CALLEE'S OWN PRECONDITION, ASKED BY ITS CALLER — not a fallback: delete either abort above and
       list_remove_at still may not be handed an index the list does not have, because its release arm turns a
       -1 into `k = i + 1` WRAPPING TO 0 and shifts every element down one, so a sheet that is not in the list
       silently evicts the sheet that is at index 0. The holder is still nulled below either way: a sheet this
       algorithm has run on is out of every list whatever the list turned out to hold. */
    if (at >= 0)
        list_remove_at(ctx, list, (uint32_t)at);
    /* The holder goes with the membership: a sheet out of every list must not name one, or a second removal
       would read a live index out of a list it is not in. */
    JS_SetProperty(ctx, (JSValue)sheet, g_atom_holder, JS_NULL);
    JS_FreeValue(ctx, list);
    JS_FreeValue(ctx, root_wrap);
}

/* The sheets `root_wrap` has adopted, or JS_UNDEFINED where the attribute was never read. OWNED. */
static JSValue root_adopted_existing(JSContext *ctx, JSValueConst root_wrap)
{
    JSValue cur;

    return JS_GetOwnSlot(ctx, &cur, root_wrap, g_atom_adopted) > 0 ? cur : JS_UNDEFINED;
}

JSValue style_sheet_list_of(JSContext *ctx, lxb_dom_node_t *root)
{
    JSValue w, cur, adopted, all;
    uint32_t n = 0, k, i;

    DCHECK(g_atom_sheets != JS_ATOM_NULL, "§6.2's list was read before style_sheet_list_init ran");
    if (!root || (root->type != LXB_DOM_NODE_TYPE_DOCUMENT && !shadow_root_is(root))) return JS_UNDEFINED;
    w = node_wrap(ctx, root);
    DCHECK(JS_IsObject(w), "§6.2's list could not reach the wrapper of the root that holds it");
    cur = root_sheets_existing(ctx, w);
    adopted = root_adopted_existing(ctx, w);
    JS_FreeValue(ctx, w);
    k = JS_IsUndefined(adopted) ? 0 : list_len(ctx, adopted);
    if (k == 0) {
        JS_FreeValue(ctx, adopted);
        return cur;
    }
    all = JS_NewArray(ctx);
    CHECK(!JS_IsException(all), "CSSOM: OOM listing a tree's final CSS style sheets");
    for (i = 0; JS_IsArray(cur) && i < list_len(ctx, cur); i++)
        sheet_list_put(ctx, all, n++, JS_GetPropertyUint32(ctx, cur, i));
    for (i = 0; i < k; i++) sheet_list_put(ctx, all, n++, JS_GetPropertyUint32(ctx, adopted, i));
    JS_FreeValue(ctx, cur);
    JS_FreeValue(ctx, adopted);
    return all;
}

bool style_sheet_list_paid(JSContext *ctx, lxb_dom_node_t *root, uint64_t *writes, uint64_t *answers)
{
    JSValue w = node_wrap(ctx, root), mark;
    const char *text;
    unsigned long long a, b;
    int have;

    have = JS_GetOwnSlot(ctx, &mark, w, g_atom_paid);
    JS_FreeValue(ctx, w);
    if (have <= 0) return false;
    text = JS_ToCString(ctx, mark);
    CHECK(text != NULL, "cssom: OOM reading what a path paid for its author origin");
    have = sscanf(text, "%llu,%llu", &a, &b);
    DCHECK(have == 2, "a root's paid mark is not the two numbers style_sheet_list_pay writes");
    JS_FreeCString(ctx, text);
    JS_FreeValue(ctx, mark);
    *writes = a;
    *answers = b;
    return true;
}

void style_sheet_list_pay(JSContext *ctx, lxb_dom_node_t *root, uint64_t writes, uint64_t answers)
{
    JSValue w = node_wrap(ctx, root), mark;
    char text[48];

    snprintf(text, sizeof text, "%llu,%llu", (unsigned long long)writes, (unsigned long long)answers);
    mark = JS_NewString(ctx, text);
    CHECK(!JS_IsException(mark), "cssom: OOM recording what a path paid for its author origin");
    JS_SetProperty(ctx, w, g_atom_paid, mark);
    JS_FreeValue(ctx, w);
}

/* ---- §6.2.2's StyleSheetList ----------------------------------------------------------------------------- */

/* THE BRAND is the own slot this component put on the object — an indexed-property object is what anything with
   an indexed getter is, so the class alone would not tell one collection from another. Returns JS_UNDEFINED for
   anything that is not a StyleSheetList. */
static JSValue ssl_sheets(JSContext *ctx, JSValueConst v)
{
    JSValue sheets;

    if (!JS_IsObject(v)) return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &sheets, v, g_atom_backing) <= 0) return JS_UNDEFINED;
    return sheets;
}

/* §6.2.2: "The length attribute must return the number of CSS style sheets represented by the collection." */
static uint32_t ssl_length(JSContext *ctx, JSValueConst self)
{
    JSValue sheets = ssl_sheets(ctx, self);
    uint32_t n = 0;

    if (JS_IsArray(sheets)) n = list_len(ctx, sheets);
    JS_FreeValue(ctx, sheets);
    return n;
}

/* THE INDEXED PROPERTY GETTER — JS_UNDEFINED past the end, which is what a lookup outside §6.2.2's supported
   property indices is. The `item()` operation below turns that into the null its IDL declares. */
static JSValue ssl_item(JSContext *ctx, JSValueConst self, uint32_t i)
{
    JSValue sheets = ssl_sheets(ctx, self), r;

    if (!JS_IsArray(sheets)) { JS_FreeValue(ctx, sheets); return JS_UNDEFINED; }
    r = JS_GetPropertyUint32(ctx, sheets, i);
    JS_FreeValue(ctx, sheets);
    DCHECK(JS_IsUndefined(r) || css_style_sheet_is(r),
           "a StyleSheetList held something that is not a CSSStyleSheet — its indexed getter and its `item` "
           "both declare `CSSStyleSheet?`, and §6.2's add is the one place anything is ever put in one");
    return r;
}

static const IdlIndexedDecl SSL_INDEXED = { "StyleSheetList", ssl_length, ssl_item, NULL };

/* The brand asked by the two PROTOTYPE members — Web IDL §3.7.6 Attributes' for `length`, §3.7.7 Operations'
   for `item`: the decl callbacks above are reached only through
   an index lookup on an object idl_indexed already resolved, so they answer the empty collection for a
   stranger, while a member read off `StyleSheetList.prototype` directly must THROW — a page tells that apart
   from `undefined`. */
static bool ssl_is(JSContext *ctx, JSValueConst v)
{
    JSValue sheets = ssl_sheets(ctx, v);
    bool ok = JS_IsArray(sheets);

    JS_FreeValue(ctx, sheets);
    return ok;
}

/* §6.2.2's `item(index)`: "must return the indexth CSS style sheet in the collection. If there is no indexth
 * object in the collection, then the method must return null." The difference from the indexed getter is
 * exactly that null, which is why both exist.
 *
 * IT IS A STEP MACHINE FOR THE REASON EVERY `item(index)` IN THIS ENGINE IS — see core/idl_index_arg.h. A raw
 * `JS_ToUint32` of `argv[0]` with its return discarded stood here, under a DCHECK that refused an unknown
 * index into a non-empty list and named the fork to build; that fork is the elimination chain, and asking it
 * needs a state to snapshot. */
#define SSL_ITEM_ALGORITHM "CSSOM §6.2.2 The StyleSheetList Interface item(index)"
#define SSL_ITEM_STAGES(X)                                                                                    \
    X(SSL_ITEM_READ, SSL_ITEM_ALGORITHM " (return the indexth CSS style sheet in the collection, or null)")
enum { IDL_STEP_STAGE_BASE(SSL_ITEM_STAGES) SSL_ITEM_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SSL_ITEM_STEPS[] = { SSL_ITEM_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_ssl_item(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                       JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    IdlIndexChain *s = state;
    uint32_t i = 0;
    bool past_end = false;
    JSValue r;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* this machine makes no request that delivers a value */
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == SSL_ITEM_READ,
           "§6.2.2's `item` resumed into a stage the algorithm does not have — it is ONE sentence, and the "
           "chain of questions it may ask is a cursor on this machine's own state rather than a stage apiece");
    DCHECK(argc == 1,
           "§6.2.2's `item` reached its body with an argument count its declaration does not produce — its one "
           "`unsigned long index` is required, so §3.6's argument-count check refuses a shorter call first");
    if (!ssl_is(ctx, hdr->this_val)) {
        JS_ThrowTypeError(ctx, "StyleSheetList.prototype.item was reached on something that is not a "
                               "StyleSheetList");
        return JS_STEP_ABRUPT;
    }
    if (concolic_is(argv[0])) {
        int rc = idl_index_chain_run(ctx, hdr, s, argv[0], ssl_length(ctx, hdr->this_val),
                                     SSL_ITEM_ALGORITHM, &i, &past_end);
        if (rc)
            return rc;   /* parked at the fork */
        if (past_end) {
            *presult = JS_NULL;   /* §6.2.2's own past-the-end answer */
            return JS_STEP_DONE;
        }
    } else {
        i = idl_index_arg_known(ctx, argv[0], SSL_ITEM_ALGORITHM);
    }
    r = ssl_item(ctx, hdr->this_val, i);
    *presult = JS_IsUndefined(r) ? JS_NULL : r;
    return JS_STEP_DONE;
}

static const IdlStepDecl SSL_ITEM_DECL = {
    js_ssl_item, sizeof(IdlIndexChain), idl_index_chain_visit, NULL,
    SSL_ITEM_ALGORITHM, SSL_ITEM_STEPS, 0, NULL
};

static JSValue js_ssl_length(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    if (!ssl_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "StyleSheetList.prototype.length was reached on something that is not a "
                                      "StyleSheetList");
    return JS_NewUint32(ctx, ssl_length(ctx, this_val));
}

/* ---- §6.2.3's `styleSheets` ------------------------------------------------------------------------------ */

/* "The styleSheets attribute must return a StyleSheetList collection representing the document or shadow root
   CSS style sheets." [SameObject], so the collection is remembered on the receiver rather than rebuilt — a page
   holds `document.styleSheets` and compares it, and a fresh object per read makes every such comparison false.
   The slot is on the wrapper, so it is per-flow like everything else there. */
static JSValue js_style_sheets(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue cur, sheets, proto;

    (void)magic;
    DCHECK(g_list_class != 0, "§6.2.3's `styleSheets` ran before style_sheet_list_init declared the interface");
    {
        lxb_dom_node_t *n = node_of(this_val);

        /* Web IDL §3.7.6 Attributes' brand check, and a THROW rather than an assert: the member is on two
           prototypes and
           a page reaches an accessor off one with `.call` on anything at all. */
        if (!n || (n->type != LXB_DOM_NODE_TYPE_DOCUMENT && !shadow_root_is(n)))
            return JS_ThrowTypeError(ctx, "styleSheets was reached on something that is neither a Document nor "
                                          "a ShadowRoot");
    }
    if (JS_GetOwnSlot(ctx, &cur, this_val, g_atom_view) > 0 && JS_IsObject(cur)) return cur;
    JS_FreeValue(ctx, cur);

    proto = JS_GetClassProto(ctx, g_list_class);
    DCHECK(!JS_IsNull(proto), "a StyleSheetList was built in a realm that never ran its prototype install");
    cur = idl_indexed_new(ctx, proto, &SSL_INDEXED);
    JS_FreeValue(ctx, proto);
    CHECK(!JS_IsException(cur), "a StyleSheetList could not be allocated");
    /* THE VERY ARRAY the root holds, not a copy — that is the whole of the collection's liveness. */
    sheets = root_sheets(ctx, this_val);
    JS_DefinePropertyValue(ctx, cur, g_atom_backing, sheets, 0);
    JS_SetProperty(ctx, (JSValue)this_val, g_atom_view, JS_DupValue(ctx, cur));
    return cur;
}

/* ---- §6.2.3's `adoptedStyleSheets` ------------------------------------------------------------------------ */

/* The Document or ShadowRoot `this_val` is, or NULL with a TypeError live. */
static lxb_dom_node_t *adopted_root(JSContext *ctx, JSValueConst this_val)
{
    lxb_dom_node_t *n = node_of(this_val);

    if (n != NULL && (n->type == LXB_DOM_NODE_TYPE_DOCUMENT || shadow_root_is(n))) return n;
    JS_ThrowTypeError(ctx, "adoptedStyleSheets was reached on something that is neither a Document nor a ShadowRoot");
    return NULL;
}

/* A document's own node document is itself. */
static lxb_dom_document_t *adopted_document(lxb_dom_node_t *root)
{
    return root->type == LXB_DOM_NODE_TYPE_DOCUMENT ? lxb_dom_interface_document(root) : root->owner_document;
}

/* §6.2.3's set an indexed value algorithm. */
static int adopted_set(JSContext *ctx, JSValueConst owner, JSValueConst v, uint32_t index)
{
    (void)index;
    if (css_style_sheet_constructed(v) && css_style_sheet_constructor_document(v) == adopted_document(node_of(owner)))
        return 0;
    JS_ThrowDOMException(ctx, "NotAllowedError", css_style_sheet_constructed(v)
                                  ? "a constructed style sheet can be adopted in its constructor document alone"
                                  : "a style sheet that was not constructed cannot be adopted");
    return -1;
}

static void adopted_written(JSContext *ctx, JSValueConst owner)
{
    (void)ctx;
    DCHECK(!css_cascade_record_is_held(), "a tree's adopted style sheets were written inside a layout job, whose record holds "
                                          "the sheets that applied before");
    css_cascade_sheets_written();
    visual_update_document_changed(adopted_document(node_of(owner)));
}

static const IdlObservableArrayType ADOPTED = { "CSSStyleSheet", css_style_sheet_is, adopted_set, adopted_written };

/* The observable array of `root_wrap`, made at the first read of the attribute. OWNED. */
static JSValue adopted_view(JSContext *ctx, JSValueConst root_wrap)
{
    JSValue view, list;

    if (JS_GetOwnSlot(ctx, &view, root_wrap, g_atom_adopted_view) > 0) return view;
    list = JS_NewArray(ctx);
    CHECK(!JS_IsException(list), "CSSOM: OOM making the list of adopted style sheets");
    view = idl_observable_array_new(ctx, g_adopted_type, root_wrap, list);
    JS_SetProperty(ctx, (JSValue)root_wrap, g_atom_adopted, list);
    JS_SetProperty(ctx, (JSValue)root_wrap, g_atom_adopted_view, JS_DupValue(ctx, view));
    return view;
}

static JSValue js_adopted(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    return adopted_root(ctx, this_val) != NULL ? adopted_view(ctx, this_val) : JS_EXCEPTION;
}

static JSValue js_adopted_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue list;
    int r;

    (void)magic;
    if (adopted_root(ctx, this_val) == NULL) return JS_EXCEPTION;
    JS_FreeValue(ctx, adopted_view(ctx, this_val));
    list = root_adopted_existing(ctx, this_val);
    r = idl_observable_array_assign(ctx, g_adopted_type, this_val, list, val);
    JS_FreeValue(ctx, list);
    return r < 0 ? JS_EXCEPTION : JS_UNDEFINED;
}

void style_sheet_list_root_adopted(JSContext *ctx, lxb_dom_node_t *root)
{
    JSValue w = node_wrap(ctx, root), list;

    DCHECK(shadow_root_is(root), "a tree's adopted style sheets were dropped for a root no node document changes for");
    list = root_adopted_existing(ctx, w);
    if (!JS_IsUndefined(list)) idl_observable_array_clear(ctx, g_adopted_type, w, list);
    JS_FreeValue(ctx, list);
    JS_FreeValue(ctx, w);
}

/* ---- §6.2's CSS style sheet sets --------------------------------------------------------------------------- */

void style_sheet_list_prefer(JSContext *ctx, lxb_dom_document_t *doc, const char *name, size_t len)
{
    JSValue w, had;

    DCHECK(doc != NULL && name != NULL, "a preferred style sheet set name was given with no document or no name");
    if (len == 0) return;
    w = node_wrap(ctx, lxb_dom_interface_node(doc));
    CHECK(JS_IsObject(w), "§6.2: OOM reaching a document to name its preferred style sheet set");
    if (JS_GetOwnSlot(ctx, &had, w, g_atom_preferred) <= 0) {
        DCHECK(!css_cascade_record_is_held(), "a preferred style sheet set was named inside a layout job, whose "
                                              "record holds the sheets that applied before it");
        css_cascade_sheets_written();
        visual_update_document_changed(doc);
        JS_SetProperty(ctx, w, g_atom_preferred, JS_NewStringLen(ctx, name, len));
    } else {
        JS_FreeValue(ctx, had);
    }
    JS_FreeValue(ctx, w);
}

/* Whether `title` is `doc`'s preferred CSS style sheet set name, whose initial value is the empty string. */
static bool title_is_preferred(JSContext *ctx, lxb_dom_document_t *doc, JSValueConst title)
{
    JSValue w = node_wrap(ctx, lxb_dom_interface_node(doc)), name;
    bool same = false;

    CHECK(JS_IsObject(w), "§6.2: OOM reaching a document's preferred style sheet set name");
    if (JS_GetOwnSlot(ctx, &name, w, g_atom_preferred) > 0) {
        same = JS_IsStrictEqual(ctx, name, title);
        JS_FreeValue(ctx, name);
    }
    JS_FreeValue(ctx, w);
    return same;
}

bool style_sheet_in_enabled_set(JSContext *ctx, JSValueConst sheet)
{
    lxb_dom_node_t *owner = css_style_sheet_owner_node(sheet);
    lxb_dom_element_t *link;
    bool alternate, untitled, preferred;
    JSValue title, empty;

    if (owner == NULL) return true;
    link = html_link_is(owner) ? lxb_dom_interface_element(owner) : NULL;
    alternate = link != NULL && html_link_sheet_alternate(link);
    /* A shadow tree has no sets: its sheets have no title. */
    if (node_root(owner)->type != LXB_DOM_NODE_TYPE_DOCUMENT) return !alternate;
    title = css_style_sheet_title(ctx, sheet);
    empty = JS_NewStringLen(ctx, "", 0);
    untitled = JS_IsStrictEqual(ctx, title, empty);
    JS_FreeValue(ctx, empty);
    preferred = !untitled && title_is_preferred(ctx, owner->owner_document, title);
    JS_FreeValue(ctx, title);
    if (untitled) return !alternate;
    return preferred || (link != NULL && html_link_explicitly_enabled(ctx, link));
}

/* ---- the interface --------------------------------------------------------------------------------------- */

void style_sheet_list_init(JSContext *ctx)
{
    JSClassDef d = { "StyleSheetList" };
    static const IdlArgType ONE_ULONG[1] = { IDL_UNSIGNED_LONG };

    if (g_list_class) return;   /* one AGENT, one class and one pool entry */
    idl_indexed_declare(&SSL_INDEXED);
    JS_NewClassID(JS_GetRuntime(ctx), &g_list_class);
    JS_NewClass(JS_GetRuntime(ctx), g_list_class, &d);
    agent_state_class("element", &g_list_class, "CSSOM §6.2.2 \"The StyleSheetList Interface\"'s class");
    g_sheets_key = JS_NewPrivateSymbol(ctx, "cssStyleSheets");
    g_view_key = JS_NewPrivateSymbol(ctx, "styleSheetsView");
    g_holder_key = JS_NewPrivateSymbol(ctx, "cssStyleSheetHolder");
    g_backing_key = JS_NewPrivateSymbol(ctx, "styleSheetListBacking");
    g_preferred_key = JS_NewPrivateSymbol(ctx, "preferredStyleSheetSet");
    g_adopted_key = JS_NewPrivateSymbol(ctx, "adoptedStyleSheets");
    g_adopted_view_key = JS_NewPrivateSymbol(ctx, "adoptedStyleSheetsView");
    g_paid_key = JS_NewPrivateSymbol(ctx, "authorSheetsPaid");
    CHECK(!JS_IsException(g_sheets_key) && !JS_IsException(g_view_key) && !JS_IsException(g_holder_key) &&
          !JS_IsException(g_backing_key) && !JS_IsException(g_preferred_key) &&
          !JS_IsException(g_adopted_key) && !JS_IsException(g_adopted_view_key) &&
          !JS_IsException(g_paid_key), "the §6.2 slot key allocations failed");
    g_atom_sheets = JS_ValueToAtom(ctx, g_sheets_key);
    g_atom_view = JS_ValueToAtom(ctx, g_view_key);
    g_atom_holder = JS_ValueToAtom(ctx, g_holder_key);
    g_atom_backing = JS_ValueToAtom(ctx, g_backing_key);
    g_atom_preferred = JS_ValueToAtom(ctx, g_preferred_key);
    g_atom_adopted = JS_ValueToAtom(ctx, g_adopted_key);
    g_atom_adopted_view = JS_ValueToAtom(ctx, g_adopted_view_key);
    g_atom_paid = JS_ValueToAtom(ctx, g_paid_key);
    CHECK(g_atom_sheets != JS_ATOM_NULL && g_atom_view != JS_ATOM_NULL && g_atom_holder != JS_ATOM_NULL &&
          g_atom_backing != JS_ATOM_NULL && g_atom_preferred != JS_ATOM_NULL && g_atom_adopted != JS_ATOM_NULL &&
          g_atom_adopted_view != JS_ATOM_NULL && g_atom_paid != JS_ATOM_NULL,
          "the §6.2 slot keys could not be interned");
    /* §6.2.2's `item` IS A MACHINE — a declaration and not a dispatch, since there is no second body for
       anything to select against. Its one `unsigned long index` can be unknown external input. */
    g_id_item = idl_method_id_step(ctx, ONE_ULONG, 1, NULL, 0, &SSL_ITEM_DECL, 0);
    idl_observable_array_init(ctx);
    g_adopted_type = idl_observable_array_declare(&ADOPTED);
    g_id_adopted_set = idl_setter_id(ctx, IDL_SEQUENCE_INTERFACE, false, js_adopted_set, 0);
    idl_iface_brand(css_style_sheet_class_id());
    realm_declare_intrinsic(style_sheet_list_install_proto);
}

void style_sheet_list_install_proto(JSContext *ctx)
{
    JSValue proto, prev;

    DCHECK(g_list_class != 0, "a realm asked for StyleSheetList.prototype before the interface was declared");
    prev = JS_GetClassProto(ctx, g_list_class);
    DCHECK(JS_IsNull(prev), "style_sheet_list_install_proto ran twice in one realm");
    JS_FreeValue(ctx, prev);
    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "StyleSheetList.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "StyleSheetList");
    idl_install_accessor_no_user_code(ctx, proto, "length", js_ssl_length, 0, -1);
    idl_install_method(ctx, proto, "item", g_id_item);
    JS_SetClassProto(ctx, g_list_class, proto);
}

void style_sheet_list_install_mixin(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_list_class != 0, "§6.2.3's member was installed before style_sheet_list_init ran");
    idl_install_accessor(ctx, proto, "styleSheets", js_style_sheets, 0, -1);
    idl_install_accessor(ctx, proto, "adoptedStyleSheets", js_adopted, 0, g_id_adopted_set);
}

void style_sheet_list_install(JSContext *ctx, JSValueConst global)
{
    JSValue proto = JS_GetClassProto(ctx, g_list_class);

    DCHECK(!JS_IsNull(proto), "StyleSheetList was installed in a realm that never ran its prototype install");
    /* §6.2.2 declares no constructor, so the interface object's call and construct both throw. */
    idl_define_global_property_reference(ctx, global, "StyleSheetList",
                                         idl_interface_object(ctx, "StyleSheetList", proto));
    JS_FreeValue(ctx, proto);
}

void style_sheet_list_free(JSRuntime *rt)
{
    if (!g_list_class) return;   /* the prototype is the REALM's — released with its context */
    JS_FreeAtomRT(rt, g_atom_sheets);
    JS_FreeAtomRT(rt, g_atom_view);
    JS_FreeAtomRT(rt, g_atom_holder);
    JS_FreeAtomRT(rt, g_atom_backing);
    JS_FreeAtomRT(rt, g_atom_preferred);
    JS_FreeAtomRT(rt, g_atom_adopted);
    JS_FreeAtomRT(rt, g_atom_adopted_view);
    JS_FreeAtomRT(rt, g_atom_paid);
    g_atom_adopted = g_atom_adopted_view = JS_ATOM_NULL;
    g_atom_sheets = g_atom_view = g_atom_holder = g_atom_backing = g_atom_preferred = g_atom_paid = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_sheets_key);
    JS_FreeValueRT(rt, g_view_key);
    JS_FreeValueRT(rt, g_holder_key);
    JS_FreeValueRT(rt, g_backing_key);
    JS_FreeValueRT(rt, g_preferred_key);
    JS_FreeValueRT(rt, g_adopted_key);
    JS_FreeValueRT(rt, g_adopted_view_key);
    JS_FreeValueRT(rt, g_paid_key);
    g_adopted_key = g_adopted_view_key = JS_UNDEFINED;
    g_sheets_key = g_view_key = g_holder_key = g_backing_key = g_preferred_key = g_paid_key = JS_UNDEFINED;
    g_id_item = g_id_adopted_set = g_adopted_type = -1;
    idl_observable_array_free();
    /* THE CLASS ID IS NOT RESET HERE. It is declared under `element`, whose release ends in
       agent_state_undo — one reset, computed from the registry that already holds this slot's address and
       kind, rather than a second list kept in step with the declaration by whoever remembered. AND THE
       CASCADE REACHED THIS FILE, which is the claim that entitles element_free's last line to put it
       back: element_free calls style_sheet_list_free, and this says so.
       AND THE ID WAS THE ONE THING THIS RELEASE DID NOT GIVE BACK, while everything beside it did:
       the four §6.2 slot atoms, their keys and the pool entries above are reset here and the class was not, so a
       SECOND agent in one process met the init's own latch on a stale id, returned at once, and
       every StyleSheetList of that agent would have been keyed by JS_ATOM_NULL and served by pool entry -1.
       See core/agent_state.h. */
    agent_state_reached("element");
}
