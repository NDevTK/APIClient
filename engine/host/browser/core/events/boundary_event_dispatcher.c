/* Boundary events. See boundary_event_dispatcher.h. The order is Chrome 159.0.8154.112's: out at the element left, leave
   from it up to below the nearest common flat tree ancestor, over at the element entered, enter from below that ancestor
   down to it. An element that stands in for a removed one was told of no over event, so it is sent no out. */
#include <string.h>

#include "check.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/events/boundary_event_dispatcher.h"

enum { BE_OUT = 0, BE_LEAVE, BE_OVER, BE_ENTER };

static const char *const BE_POINTER[] = { "pointerout", "pointerleave", "pointerover", "pointerenter" };
static const char *const BE_MOUSE[] = { "mouseout", "mouseleave", "mouseover", "mouseenter" };

static bool be_same(JSValueConst a, JSValueConst b)
{
    return JS_IsNull(a) ? JS_IsNull(b) : !JS_IsNull(b) && node_of(a) == node_of(b);
}

bool boundary_event_due(JSContext *ctx, MousePointerSlot slot, JSValueConst to)
{
    JSValue from = mouse_pointer_get(ctx, slot);
    bool due = !be_same(from, to) || mouse_pointer_stands_in(ctx, slot);

    JS_FreeValue(ctx, from);
    return due;
}

static void be_push(JSContext *ctx, BoundaryEventRun *r, uint32_t *n, int kind, lxb_dom_node_t *target)
{
    JS_DefinePropertyValueUint32(ctx, r->list, (*n)++, JS_NewInt32(ctx, kind), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, r->list, (*n)++, node_wrap(ctx, target), JS_PROP_C_W_E);
}

/* `el`, where it is still in the tree of its document. */
static lxb_dom_node_t *be_connected(JSValueConst el)
{
    lxb_dom_node_t *n = JS_IsNull(el) ? NULL : node_of(el);

    return n != NULL && node_is_connected(n) ? n : NULL;
}

static uint32_t be_depth(const lxb_dom_node_t *n)
{
    uint32_t d = 0;

    for (; n != NULL; n = flat_tree_parent(n)) d++;
    return d;
}

/* The nearest inclusive flat tree ancestor of both, or NULL. */
static const lxb_dom_node_t *be_common(const lxb_dom_node_t *a, const lxb_dom_node_t *b)
{
    uint32_t da = be_depth(a), db = be_depth(b);

    for (; da > db; da--) a = flat_tree_parent(a);
    for (; db > da; db--) b = flat_tree_parent(b);
    for (; a != b; a = flat_tree_parent(a)) b = flat_tree_parent(b);
    return a;
}

/* The elements from `el` up to below `common`: inner first for a leave and outer first for an enter. */
static void be_push_chain(JSContext *ctx, BoundaryEventRun *r, uint32_t *n, int kind, lxb_dom_node_t *el,
                          const lxb_dom_node_t *common)
{
    lxb_dom_node_t *a;
    uint32_t depth = 0, i, base = *n;

    for (a = el; a != NULL && a != common; a = flat_tree_parent(a))
        if (a->type == LXB_DOM_NODE_TYPE_ELEMENT) depth++;
    for (a = el, i = 0; a != NULL && a != common; a = flat_tree_parent(a)) {
        uint32_t at = base + 2 * (kind == BE_LEAVE ? i : depth - 1 - i);

        if (a->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        i++;
        be_push(ctx, r, &at, kind, a);
    }
    *n = base + 2 * depth;
}

static void be_begin(JSContext *ctx, BoundaryEventRun *r, MousePointerSlot slot, JSValueConst to)
{
    bool removed = mouse_pointer_stands_in(ctx, slot);
    lxb_dom_node_t *left, *entered;
    const lxb_dom_node_t *common;
    uint32_t n = 0;
    int k;

    r->running = true;
    r->from = mouse_pointer_get(ctx, slot);
    r->to = JS_DupValue(ctx, to);
    r->ev = JS_UNDEFINED;
    r->at = 0;
    STEP_CB_FOREACH(r->cb, k) r->cb[k] = JS_UNDEFINED;
    r->list = JS_NewArray(ctx);
    CHECK(!JS_IsException(r->list), "the pointer's boundary events could not be listed");
    mouse_pointer_set(ctx, slot, to);
    left = be_connected(r->from);
    entered = be_connected(r->to);
    common = be_common(left, entered);
    if (left != NULL && !removed) be_push(ctx, r, &n, BE_OUT, left);
    if (left != NULL) be_push_chain(ctx, r, &n, BE_LEAVE, left, common);
    if (entered != NULL) be_push(ctx, r, &n, BE_OVER, entered);
    if (entered != NULL) be_push_chain(ctx, r, &n, BE_ENTER, entered, common);
}

void boundary_event_run_visit(JSContext *ctx, BoundaryEventRun *r, JSStepVisit *v)
{
    int k;

    if (!r->running) return;   /* zeroed: it holds nothing */
    v->val(ctx, &r->list);
    v->val(ctx, &r->from);
    v->val(ctx, &r->to);
    v->val(ctx, &r->ev);
    STEP_CB_FOREACH(r->cb, k) v->val(ctx, &r->cb[k]);
}

int boundary_event_run(JSContext *ctx, BoundaryEventRun *r, MousePointerSlot slot, JSValueConst to, PointerEventMaker make,
                       void *arg, JSValue in, JSValue **out_cb, int *out_argc)
{
    const char *const *types = slot == MOUSE_POINTER_OVER ? BE_POINTER : BE_MOUSE;

    if (!r->running) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        if (!boundary_event_due(ctx, slot, to)) return 0;
        be_begin(ctx, r, slot, to);
    }
    for (;;) {
        JSValue kind = JS_GetPropertyUint32(ctx, r->list, 2 * r->at), target;
        int rc, k;

        if (JS_IsUndefined(kind)) break;
        k = JS_VALUE_GET_INT(kind);
        target = JS_GetPropertyUint32(ctx, r->list, 2 * r->at + 1);
        /* The two events that bubble are fired at an element still in the document only. */
        if (JS_IsUndefined(r->ev) && (k == BE_OUT || k == BE_OVER) && !node_is_connected(node_of(target))) {
            JS_FreeValue(ctx, target);
            r->at++;
            continue;
        }
        if (JS_IsUndefined(r->ev)) r->ev = make(ctx, arg, types[k], k == BE_OUT || k == BE_LEAVE ? r->to : r->from);
        rc = event_target_fire_run(ctx, &r->fphase, STEP_CB(r->cb), target, r->ev, JS_UNDEFINED, in, NULL, out_cb, out_argc);
        JS_FreeValue(ctx, target);
        if (rc > 0) return rc;
        in = JS_UNDEFINED;
        JS_FreeValue(ctx, r->ev);
        r->ev = JS_UNDEFINED;
        r->at++;
    }
    JS_FreeValue(ctx, in);
    JS_FreeValue(ctx, r->list);
    JS_FreeValue(ctx, r->from);
    JS_FreeValue(ctx, r->to);
    memset(r, 0, sizeof *r);
    return 0;
}
