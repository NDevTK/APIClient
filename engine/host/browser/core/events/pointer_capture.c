/* Pointer Events 4 §8 "Pointer capture". The two overrides are the document's (core/input/mouse_pointer.h), for the one
   pointer there is, the mouse. The members write the pending one alone; the steps below make it the other before the
   pointer's next event. Pointer Events 4 §8.4's implicit capture is a touch or pen contact's, which this user agent does
   not have. */

/* Named residual. Not covered: a pointer lock (Pointer Lock 2.0), under which setPointerCapture throws and whose start
   releases the capture. Next diff builds: Element.requestPointerLock, with both steps. Absence shows as:
   `document.pointerLockElement` undefined. */
#include <stdbool.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/events/pointer_capture.h"

#include "core/agent_state.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/idl_args.h"
#include "core/idl_name_chain.h"
#include "core/input/mouse_pointer.h"
#include "solver/concolic.h"

enum { PC_SET = 0, PC_RELEASE, PC_HAS, PC_MEMBERS };
static int g_id[PC_MEMBERS] = { -1, -1, -1 };

/* ---- the members ---- */

#define PC_PREDICATE "Pointer Events 4 §8 (pointerId is the active pointer"
IDL_NAME_CHAIN_SPELLS(PC_PREDICATE, 1);
#define PC_ALGORITHM "Pointer Events 4 §4 Extensions to the Element interface setPointerCapture, " \
                     "releasePointerCapture and hasPointerCapture"
#define PC_STAGES(X) X(PC_STEPS, PC_ALGORITHM " (the method's steps, for the active pointer that pointerId names)")
enum { IDL_STEP_STAGE_BASE(PC_STAGES) PC_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const PC_STEP_NAMES[] = { PC_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    IdlNameChainKey key;
} PointerCaptureCall;

static void pc_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

static int js_pointer_capture(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result,
                              JSValue *presult, JSValue **out_cb, int *out_argc)
{
    PointerCaptureCall *s = st;
    lxb_dom_node_t *n = node_of(hdr->this_val);
    const int member = idl_step_magic(hdr);
    JSContext *realm;
    JSValue pending;
    double id = 0;
    bool active, has;
    int have, rc;

    (void)out_cb; (void)out_argc;
    DCHECK(hdr->stage == PC_STEPS && argc >= 1, "a pointer capture member ran with no pointerId");
    JS_FreeValue(ctx, cb_result);
    *presult = member == PC_HAS ? JS_FALSE : JS_UNDEFINED;
    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT, "a pointer capture member's receiver is no Element");
    /* Chrome 159.0.8154.112 does nothing for an element whose document no navigable presents. */
    realm = document_active_realm_of(lxb_dom_interface_node(n->owner_document));
    if (realm == NULL) return JS_STEP_DONE;
    /* Step 1 of §8.2 and §8.3. An unknown pointerId is the mouse's in one world and no active pointer's in another. */
    have = idl_number_of(ctx, IDL_LONG, argv[0], &id);
    active = have && id == MOUSE_POINTER_ID;
    if (concolic_is(argv[0])) {
        rc = idl_name_chain_ask(ctx, hdr, &s->key, argv[0], PC_PREDICATE, "1", have ? active : JS_OUTCOME_REAL_UNSTATED,
                                PC_ALGORITHM, &active);
        if (rc) return rc;
    }
    if (!active) {
        if (member == PC_HAS) return JS_STEP_DONE;
        JS_ThrowDOMException(ctx, "NotFoundError", "No active pointer with the given id is found.");
        return JS_STEP_ABRUPT;
    }
    pending = mouse_pointer_get(realm, MOUSE_POINTER_PENDING);
    has = !JS_IsNull(pending) && node_of(pending) == n;
    JS_FreeValue(ctx, pending);
    if (member == PC_HAS) {
        *presult = JS_NewBool(ctx, has);
    } else if (member == PC_RELEASE) {
        if (has) mouse_pointer_set(realm, MOUSE_POINTER_PENDING, JS_NULL);
    } else {
        if (!node_is_connected(n)) {
            JS_ThrowDOMException(ctx, "InvalidStateError", "the element is not connected");
            return JS_STEP_ABRUPT;
        }
        /* §8.2 steps 5 and 6. The record is the element's own document's, whose press is the pointer's or is none. */
        if (mouse_pointer_pressed(realm)) mouse_pointer_set(realm, MOUSE_POINTER_PENDING, hdr->this_val);
    }
    return JS_STEP_DONE;
}

static const IdlStepDecl PC_DECL = {
    js_pointer_capture, sizeof(PointerCaptureCall), pc_visit, NULL, PC_ALGORITHM, PC_STEP_NAMES, 0, NULL
};

/* ---- process pending pointer capture ---- */

enum { PCR_BEGIN = 0, PCR_LOST, PCR_OVER, PCR_GOT, PCR_REMOVED };

void pointer_capture_run_visit(JSContext *ctx, PointerCaptureRun *r, JSStepVisit *v)
{
    int k;

    if (r->stage == PCR_BEGIN) return;   /* zeroed: it holds nothing */
    v->val(ctx, &r->to);
    v->val(ctx, &r->target);
    v->val(ctx, &r->ev);
    boundary_event_run_visit(ctx, &r->over, v);
    STEP_CB_FOREACH(r->cb, k) v->val(ctx, &r->cb[k]);
}

/* Begins the fire of `type` at `el`, or at its document where `el` is no longer connected. */
static void pcr_fire(JSContext *ctx, PointerCaptureRun *r, uint8_t stage, const char *type, JSValueConst el,
                     PointerEventMaker make, void *arg)
{
    lxb_dom_node_t *n = node_of(el);

    r->stage = stage;
    r->target = node_is_connected(n) ? JS_DupValue(ctx, el) : node_wrap(ctx, lxb_dom_interface_node(n->owner_document));
    r->ev = make(ctx, arg, type, JS_NULL);
}

int pointer_capture_run(JSContext *ctx, PointerCaptureRun *r, PointerEventMaker make, void *arg, JSValue in,
                        JSValue **out_cb, int *out_argc)
{
    JSValue held;
    bool got;
    int rc, k;

    if (r->stage == PCR_BEGIN) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        held = mouse_pointer_get(ctx, MOUSE_POINTER_CAPTURE);
        r->to = mouse_pointer_get(ctx, MOUSE_POINTER_PENDING);
        if (JS_VALUE_GET_TAG(held) == JS_VALUE_GET_TAG(r->to) &&
            (JS_IsNull(held) || JS_VALUE_GET_PTR(held) == JS_VALUE_GET_PTR(r->to))) {
            JS_FreeValue(ctx, held);
            JS_FreeValue(ctx, r->to);
            memset(r, 0, sizeof *r);
            return 0;
        }
        r->target = r->ev = JS_UNDEFINED;
        STEP_CB_FOREACH(r->cb, k) r->cb[k] = JS_UNDEFINED;
        r->stage = PCR_LOST;
        if (!JS_IsNull(held)) {
            mouse_pointer_set(ctx, MOUSE_POINTER_CAPTURE, JS_NULL);
            pcr_fire(ctx, r, PCR_LOST, "lostpointercapture", held, make, arg);
        }
        JS_FreeValue(ctx, held);
    }
    for (;;) {
        if (!JS_IsUndefined(r->ev)) {
            rc = event_target_fire_run(ctx, &r->fphase, STEP_CB(r->cb), r->target, r->ev, JS_UNDEFINED, in, NULL, out_cb,
                                       out_argc);
            if (rc > 0) return rc;
            in = JS_UNDEFINED;
            JS_FreeValue(ctx, r->ev);
            JS_FreeValue(ctx, r->target);
            r->ev = r->target = JS_UNDEFINED;
        }
        got = !JS_IsNull(r->to) && node_is_connected(node_of(r->to));
        if (r->stage == PCR_LOST && got) r->stage = PCR_OVER;
        if (r->stage == PCR_OVER) {
            rc = boundary_event_run(ctx, &r->over, MOUSE_POINTER_OVER, r->to, make, arg, in, out_cb, out_argc);
            if (rc > 0) return rc;
            in = JS_UNDEFINED;
            pcr_fire(ctx, r, PCR_GOT, "gotpointercapture", r->to, make, arg);
            continue;
        }
        if (r->stage == PCR_GOT && !got) {   /* its listener removed it */
            pcr_fire(ctx, r, PCR_REMOVED, "lostpointercapture", r->to, make, arg);
            continue;
        }
        if (r->stage == PCR_GOT) mouse_pointer_set(ctx, MOUSE_POINTER_CAPTURE, r->to);
        JS_FreeValue(ctx, in);
        JS_FreeValue(ctx, r->to);
        memset(r, 0, sizeof *r);
        return 0;
    }
}

/* ---- the declarations ---- */

void pointer_capture_init(JSContext *ctx)
{
    static const IdlArgType ID[1] = { IDL_LONG };
    int i;

    for (i = 0; i < PC_MEMBERS; i++) {
        DCHECK(g_id[i] < 0, "pointer_capture_init ran twice in one agent");
        g_id[i] = idl_method_id_step(ctx, ID, 1, NULL, 0, &PC_DECL, i);
        idl_this_iface(element_is, "Element");
        agent_state_id("element", &g_id[i], "a pointer capture member of Element (core/events/pointer_capture.c)");
    }
}

void pointer_capture_install(JSContext *ctx, JSValueConst proto)
{
    idl_install_method(ctx, (JSValue)proto, "setPointerCapture", g_id[PC_SET]);
    idl_install_method(ctx, (JSValue)proto, "releasePointerCapture", g_id[PC_RELEASE]);
    idl_install_method(ctx, (JSValue)proto, "hasPointerCapture", g_id[PC_HAS]);
}

void pointer_capture_free(void) { agent_state_reached("element"); }
