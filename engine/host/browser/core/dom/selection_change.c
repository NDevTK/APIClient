/* See selection_change.h. "Has scheduled selectionchange event" and the control the document's selection is in are internal
   slots of their nodes, so both are per flow. */
#include <stdbool.h>
#include <stdint.h>

#include "check.h"
#include "quickjs-step.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/dom/selection.h"
#include "core/dom/selection_change.h"
#include "core/events/event.h"
#include "core/events/event_target.h"

#define SC_SCHEDULED "hasScheduledSelectionchange"
#define SC_CONTROL   "selectionControl"

#define SC_FIRE_STAGES(X) \
    X(SCF_EVENT, "Selection API §6.2.2 Firing selectionchange event step 1 (nothing is scheduled any more)") \
    X(SCF_FIRE,  "Selection API §6.2.2 Firing selectionchange event steps 2 and 3 (the event at the target)")
enum { SC_FIRE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SC_FIRE_STEPS[] = { SC_FIRE_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr   hdr;
    uint8_t     fphase;
    JSValue     ev;       /* owned */
    EventFireCb cb;
} ScFire;

static int g_fire_id = -1;

static int sc_fire_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    ScFire *s = st;
    JSValueConst target = step_arg(&s->hdr, 0);
    lxb_dom_node_t *n = node_of(target);
    int r, k;

    STEP_DISPATCH(SC_FIRE_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(SCF_EVENT);
    /* Every owned field before the first thing that can fail. */
    s->ev = JS_UNDEFINED;
    STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
    s->fphase = 0;
    JS_FreeValue(ctx, cb_result);
    node_internal_slot_clear(ctx, n, SC_SCHEDULED);
    s->ev = event_new(ctx, "selectionchange", /*bubbles*/ n->type == LXB_DOM_NODE_TYPE_ELEMENT, /*cancelable*/ false);
    if (JS_IsException(s->ev)) {
        s->ev = JS_UNDEFINED;
        return JS_STEP_ABRUPT;
    }
    STEP_GOTO(s->hdr.stage, SCF_FIRE, &s->fphase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(SCF_FIRE);
    r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), target, s->ev, JS_UNDEFINED, cb_result, NULL, out_cb,
                              out_argc);
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    JS_FreeValue(ctx, s->ev);
    s->ev = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static void sc_fire_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    ScFire *s = st;
    int k;

    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static const JSTrampStepDef sc_fire_def = {
    sizeof(ScFire), sc_fire_step, NULL, 0,
    .visit = sc_fire_visit,
    .algorithm = "Selection API §6.2.2 Firing selectionchange event",
    .steps = SC_FIRE_STEPS,
    .host_steps = 1   /* minted only as a queued task's callee */
};

void selection_change_declare(JSContext *ctx)
{
    DCHECK(g_fire_id < 0, "selection_change_declare ran twice; one instance is one agent");
    g_fire_id = JS_RegisterStepDef(JS_GetRuntime(ctx), &sc_fire_def);
    DCHECK(g_fire_id >= 0, "the selectionchange task's machine could not be registered");
}

void selection_change_free(void) { g_fire_id = -1; }

void selection_change_schedule(JSContext *ctx, lxb_dom_node_t *target)
{
    JSValue scheduled = node_internal_slot(target, SC_SCHEDULED), wrap, fn;
    bool pending = !JS_IsUninitialized(scheduled);

    JS_FreeValue(ctx, scheduled);
    if (pending) return;
    node_internal_slot_set(ctx, target, SC_SCHEDULED, JS_TRUE);
    /* The callee is minted in the target's realm: a C function runs in the realm that defined it. */
    fn = JS_NewCFunction2(ctx, NULL, "fireSelectionchange", 1, JS_CFUNC_step, g_fire_id);
    CHECK(!JS_IsException(fn), "the selectionchange task's callee could not be allocated");
    wrap = node_wrap(ctx, target);
    CHECK(!JS_IsException(wrap), "a selectionchange event's target could not be wrapped");
    JS_EnqueueCallTask(ctx, fn, 1, (JSValueConst *)&wrap, TASK_SOURCE_USER_INTERACTION);
    JS_FreeValue(ctx, wrap);
    JS_FreeValue(ctx, fn);
}

bool selection_change_in_control(lxb_dom_node_t *control)
{
    JSValue in = node_internal_slot(lxb_dom_interface_node(control->owner_document), SC_CONTROL);
    bool there = !JS_IsUninitialized(in) && node_of(in) == control;

    JS_FreeValue(document_realm_of(control), in);
    return there;
}

void selection_change_leave_control(JSContext *ctx, lxb_dom_node_t *doc)
{
    JSValue in = node_internal_slot(doc, SC_CONTROL);

    if (!JS_IsUninitialized(in)) node_internal_slot_clear(ctx, doc, SC_CONTROL);
    JS_FreeValue(ctx, in);
}

void selection_change_enter_control(JSContext *ctx, lxb_dom_node_t *control)
{
    lxb_dom_node_t *doc = lxb_dom_interface_node(control->owner_document);
    JSValue wrap;

    if (selection_change_in_control(control)) return;
    wrap = node_wrap(ctx, control);
    CHECK(!JS_IsException(wrap), "the control a document's selection entered could not be wrapped");
    node_internal_slot_set(ctx, doc, SC_CONTROL, wrap);
    JS_FreeValue(ctx, wrap);
    selection_enter_control(ctx, control);
    selection_change_schedule(ctx, control);
}
