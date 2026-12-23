/* A DOCUMENT'S PENDING VISUAL UPDATE — HTML §8.1.7.3's Unnecessary rendering step's visible effect. See
   visual_update.h. */
#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/realm.h"
#include "core/css/child_change.h"
#include "core/css/css_cascade_pass.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/layout/layout_job.h"   /* the inputs of the kept layout */
#include "core/rendering/visual_update.h"
#include "solver/flow.h"   /* the running flow is told what ink its page wrote */

static JSClassID g_slot = JS_INVALID_CLASS_ID;   /* the per-realm record (a baseline object) */
static JSAtom    g_atom_pending = JS_ATOM_NULL, g_atom_unraised = JS_ATOM_NULL;
/* The runtime this component was declared in, and the only slot that says "declared". */
static JSRuntime *g_rt;

/* This document's record, OWNED. */
static JSValue vu_record(JSContext *docctx)
{
    JSValue rec;

    DCHECK(g_rt != NULL, "a document's pending visual update was reached before the component was declared, "
                         "or after visual_update_free gave its slot back");
    rec = realm_value_get(docctx, g_slot);
    DCHECK(JS_IsObject(rec), "a realm has no pending-visual-update record — visual_update_install_proto is "
                             "on realm.h's one list, so this realm skipped it");
    return rec;
}

/* What the record holds, each holding what the one before it asks of a frame. */
typedef enum { VU_NONE, VU_TITLED, VU_SCROLLED, VU_CHANGED } VuPending;

static void vu_set(JSContext *docctx, VuPending pending)
{
    JSValue rec = vu_record(docctx);

    JS_SetProperty(docctx, rec, g_atom_pending, JS_NewInt32(docctx, (int32_t)pending));
    JS_FreeValue(docctx, rec);
}

static VuPending vu_get(JSContext *docctx)
{
    JSValue rec = vu_record(docctx), v = JS_GetProperty(docctx, rec, g_atom_pending);
    int32_t pending = VU_NONE;

    JS_ToInt32(docctx, &pending, v);
    JS_FreeValue(docctx, v);
    JS_FreeValue(docctx, rec);
    return (VuPending)pending;
}

bool visual_update_pending(JSContext *docctx) { return vu_get(docctx) != VU_NONE; }
bool visual_update_repaints(JSContext *docctx) { return vu_get(docctx) == VU_CHANGED; }
bool visual_update_moves(JSContext *docctx) { return vu_get(docctx) >= VU_SCROLLED; }

uint32_t visual_update_frame_unraised(JSContext *docctx)
{
    JSValue rec = vu_record(docctx), v = JS_GetProperty(docctx, rec, g_atom_unraised);
    uint32_t n = 0;

    JS_ToUint32(docctx, &n, v);
    JS_FreeValue(docctx, v);
    JS_SetProperty(docctx, rec, g_atom_unraised, JS_NewUint32(docctx, ++n));
    JS_FreeValue(docctx, rec);
    return n;
}

void visual_update_taken(JSContext *docctx)
{
    if (vu_get(docctx) != VU_NONE) vu_set(docctx, VU_NONE);
}

static void vu_raise(lxb_dom_document_t *doc, VuPending to)
{
    JSContext *docctx;

    if (doc == NULL) return;
    docctx = document_active_realm_of(lxb_dom_interface_node(doc));
    if (docctx == NULL) return;
    /* Written only where it rises, so a flow's run of writes captures the record once. */
    if (vu_get(docctx) < to) vu_set(docctx, to);
}
/* `el`'s ink changed, or anything's of `doc` where it is NULL. */
static void vu_ink(lxb_dom_document_t *doc, lxb_dom_element_t *el)
{
    if (doc == NULL || document_active_realm_of(lxb_dom_interface_node(doc)) == NULL) return;
    flow_running_ink_written(el);
    vu_raise(doc, VU_CHANGED);
}

void visual_update_document_ink_changed(lxb_dom_document_t *doc) { vu_ink(doc, NULL); }
void visual_update_document_bars_changed(lxb_dom_document_t *doc) { vu_raise(doc, VU_CHANGED); }
void visual_update_document_titled(lxb_dom_document_t *doc) { vu_raise(doc, VU_TITLED); }
void visual_update_document_scrolled(lxb_dom_document_t *doc) { vu_raise(doc, VU_SCROLLED); }

void visual_update_document_changed(lxb_dom_document_t *doc)
{
    if (doc == NULL || document_active_realm_of(lxb_dom_interface_node(doc)) == NULL) return;
    layout_input_written();
    visual_update_document_ink_changed(doc);
}

void visual_update_element_ink_changed(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    if (node_is_connected(n)) vu_ink(n->owner_document, el);
}

void visual_update_element_box_changed(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    if (node_is_connected(n)) visual_update_document_ink_changed(n->owner_document);
}

void visual_update_element_scrolled(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    if (node_is_connected(n)) visual_update_document_scrolled(n->owner_document);
}

void visual_update_element_changed(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    if (node_is_connected(n)) visual_update_document_changed(n->owner_document);
}

/* DOM §4.2.3's children changed steps: `parent`'s children or data changed. `ctx` is the mutating realm and
   decides nothing here. */
static void vu_children_changed(JSContext *ctx, lxb_dom_node_t *parent)
{
    (void)ctx;
    DCHECK(parent != NULL && parent->owner_document != NULL,
           "DOM §4.2.3's children changed steps named a parent that has no node document");
    if (!child_change_is_unseen(parent)) visual_update_document_changed(parent->owner_document);
    else if (css_cascade_tree_is_shown(parent)) visual_update_document_titled(parent->owner_document);
}

void visual_update_init(JSContext *ctx)
{
    DCHECK(g_rt == NULL, "visual_update_init ran twice — one declaration per agent");
    g_rt = JS_GetRuntime(ctx);
    g_atom_pending = JS_NewAtom(ctx, "visualUpdatePending");
    g_atom_unraised = JS_NewAtom(ctx, "framesUnraised");
    CHECK(g_atom_pending != JS_ATOM_NULL && g_atom_unraised != JS_ATOM_NULL,
          "the pending-visual-update keys could not be interned");
    g_slot = realm_value_declare(ctx, "§8.1.7.3 a document's pending visual update");
    node_add_children_changed_hook(vu_children_changed);
    agent_state_ptr("visual_update", &g_rt,
                    "the runtime the pending-visual-update realm-value slot was declared in");
    agent_state_atom("visual_update", &g_atom_pending, "the per-realm record's key");
    agent_state_atom("visual_update", &g_atom_unraised, "the per-realm record's count of frames nothing was written for");
    agent_state_realm_slot("visual_update", &g_slot,
                           "the per-realm slot a document's pending visual update lives in");
    realm_declare_intrinsic(visual_update_install_proto);
}

void visual_update_install_proto(JSContext *ctx)
{
    JSValue rec;

    DCHECK(g_rt != NULL, "a realm asked for its pending-visual-update record before the component was declared");
    /* Built with the realm, so the record is the pre-boot baseline's and a flow's write is captured by its
       COW delta rather than private to it. */
    rec = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(rec), "a document's pending-visual-update record could not be allocated");
    JS_SetProperty(ctx, rec, g_atom_pending, JS_NewInt32(ctx, VU_NONE));
    JS_SetProperty(ctx, rec, g_atom_unraised, JS_NewUint32(ctx, 0));
    realm_value_set(ctx, g_slot, rec);
}

void visual_update_free(JSRuntime *rt)
{
    DCHECK(g_rt != NULL, "the pending visual update was released in an agent that never declared it");
    DCHECK(g_rt == rt, "the pending visual update was released against a runtime other than the one it was "
                       "declared in");
    /* The records are the realms' — each goes with its context. node.c gives the hook list back per agent. */
    JS_FreeAtomRT(rt, g_atom_pending);
    JS_FreeAtomRT(rt, g_atom_unraised);
    g_atom_pending = g_atom_unraised = JS_ATOM_NULL;
    g_slot = JS_INVALID_CLASS_ID;
    g_rt = NULL;
}
