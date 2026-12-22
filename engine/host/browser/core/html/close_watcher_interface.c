/* HTML §6.10.3 The CloseWatcher interface.

   An instance's internal close watcher is an own slot under a private Symbol, written as a property, so the
   heap delta gives each arm of a fork its own. The brand is the instance's class. */
#include <stdbool.h>
#include <stdint.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/dom/abort.h"
#include "core/dom/document.h"
#include "core/events/event_target.h"
#include "core/html/close_watcher.h"
#include "core/html/close_watcher_interface.h"
#include "solver/concolic.h"

static JSClassID g_cw_class;
static JSValue   g_slot_key = JS_UNDEFINED;   /* the internal close watcher slot's key, the agent's */
static JSAtom    g_slot_atom = JS_ATOM_NULL;
static int       g_id_ctor = -1, g_id_request_close = -1, g_id_close = -1, g_id_destroy = -1;

/* The brand check of every member (Web IDL §3.7.6, §3.7.7). */
static bool cwi_is(JSValueConst v)
{
    return JS_GetClassID(v) == g_cw_class;
}

/* This's internal close watcher (owned). */
static JSValue cwi_internal(JSContext *ctx, JSValueConst self)
{
    JSValue w;

    DCHECK(g_slot_atom != JS_ATOM_NULL,
           "a CloseWatcher's internal close watcher was read before close_watcher_interface_declare minted "
           "its slot key");
    if (JS_GetOwnSlot(ctx, &w, self, g_slot_atom) <= 0)
        w = JS_UNDEFINED;
    DCHECK(JS_IsObject(w),
           "a CloseWatcher has no internal close watcher — §6.10.3's constructor step 4 sets it on every "
           "instance it returns and nothing ever clears it, so an instance without one was not built by that "
           "constructor");
    return w;
}

/* `dictionary CloseWatcherOptions { AbortSignal signal; }`: not required and with no default, so step 3 asks
   whether it exists. */
/* Not const: `iface` is a class id, minted at agent start and written by the declaration. */
static IdlDictMember CW_OPTIONS[] = {
    { "signal", IDL_INTERFACE, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL, .iface = 0, .iface_narrow = NULL }
};

/* The constructor's step 3.2: destroy the watcher when the signal aborts, as an algorithm of the signal (DOM
   §3.2), which the page neither sees nor removes. It runs in the constructor's realm, whose Window's manager
   holds the watcher. */
static JSValue js_cw_signal_destroy(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                    int magic, JSValueConst *data)
{
    (void)this_val; (void)argc; (void)argv; (void)magic;
    DCHECK(JS_IsObject(data[0]), "§6.10.3's signal abort algorithm was minted with no close watcher to destroy");
    close_watcher_destroy(ctx, data[0]);
    return JS_UNDEFINED;
}

static JSValue js_cw_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValueConst opts = argc > 0 ? argv[0] : JS_UNDEFINED;
    JSValue obj, watcher, sig, proto;

    (void)magic;
    /* Step 1, which is also what establish a close watcher asserts. */
    if (!document_fully_active(ctx))
        return JS_ThrowDOMException(ctx, "InvalidStateError",
                                    "a CloseWatcher cannot be constructed in a Document that is not fully "
                                    "active");
    /* The instance comes first: the watcher's actions fire at it. */
    proto = JS_GetClassProto(ctx, g_cw_class);
    DCHECK(!JS_IsNull(proto), "a CloseWatcher was constructed in a realm that never ran its install");
    obj = JS_NewObjectProtoClass(ctx, proto, g_cw_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj))
        return obj;
    /* Step 2. The kind stands for the three algorithms the step gives (close_watcher.h). */
    watcher = close_watcher_establish(ctx, CLOSE_WATCHER_KIND_CLOSE_WATCHER, obj);
    /* Step 3. An absent member and `undefined` are the same (Web IDL §3.2.17 step 4.1.4). */
    sig = idl_dict_get(ctx, opts, "signal");
    if (!JS_IsUndefined(sig)) {
        /* An AbortSignal, or unknown external input, which the member loop crosses as itself.

           Named residual. Not covered: an unknown `signal`, on which this skips step 3. Next diff builds: a fork
           over whether it is a signal already aborted, one not aborted, or no AbortSignal (a TypeError), at a stage
           of a constructor machine. Absence shows as: `new CloseWatcher({signal: unknown})` stopping a dev build. */
        IDL_DCHECK_MEMBER(abort_signal_is(ctx, sig), sig, "signal", "`AbortSignal signal`");
        if (abort_signal_is(ctx, sig)) {
            /* Step 3.1. An aborted signal takes no further algorithm. */
            if (abort_signal_aborted(ctx, sig))
                close_watcher_destroy(ctx, watcher);
            else {
                JSValueConst data[1];
                JSValue algo;

                data[0] = watcher;
                algo = JS_NewCFunctionData(ctx, js_cw_signal_destroy, 0, 0, 1, data);   /* step 3.2 */
                CHECK(!JS_IsException(algo),
                      "close watcher: the abort algorithm for a signal-scoped CloseWatcher could not be "
                      "allocated — a dropped one is a watcher that outlives the signal that owns it");
                abort_signal_add_algorithm(ctx, sig, algo);   /* the signal takes its own reference */
                JS_FreeValue(ctx, algo);
            }
        }
    }
    JS_FreeValue(ctx, sig);
    /* Step 4. */
    JS_DefinePropertyValue(ctx, obj, g_slot_atom, watcher, JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    return obj;
}

/* requestClose() and close(): one machine with a magic, since they differ only in the §6.10.2 algorithm they run. */

enum { M_REQUEST_CLOSE = 0, M_CLOSE };

#define CWI_STAGES(X) \
    X(CWI_ENTER, "HTML §6.10.3 The CloseWatcher interface's requestClose()/close() prologue: Web IDL §3.7.7 " \
                 "Operations' brand check and the resolution of this's internal close watcher — two O(1) " \
                 "engine actions, " \
                 "a class-id comparison and one own-slot read") \
    X(CWI_RUN,   "HTML §6.10.3 The CloseWatcher interface's requestClose() method steps (\"to request to " \
                 "close this's internal close watcher with false\") or close() method steps (\"to close " \
                 "this's internal close watcher\") — one stage for either, because the delegation is a single " \
                 "call and every rest point inside it belongs to HTML §6.10.2 Close watcher infrastructure's " \
                 "own request, which parks and resumes at its own call site with this stage unmoved")
enum { IDL_STEP_STAGE_BASE(CWI_STAGES) CWI_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CWI_STEPS[] = { CWI_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSValue         watcher;   /* this's internal close watcher, held across a park (owned) */
    CloseWatcherRun run;       /* §6.10.2's request */
} CwiState;

static void cwi_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    CwiState *s = st;

    v->val(ctx, &s->watcher);
    close_watcher_run_visit(ctx, &s->run, v);
}

static int cwi_body(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                    JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    CwiState *s = state;
    int magic = idl_step_magic(hdr);
    bool proceed = true;
    int rc;

    (void)argc; (void)argv;
    if (hdr->stage == CWI_ENTER) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Placed before anything can fail, since the teardown releases what the visit names. */
        s->watcher = JS_UNDEFINED;
        close_watcher_run_init(&s->run);
        if (!cwi_is(hdr->this_val)) {
            JS_ThrowTypeError(ctx, "requestClose()/close() was called on something that is not a CloseWatcher");
            return JS_STEP_ABRUPT;
        }
        s->watcher = cwi_internal(ctx, hdr->this_val);
        STEP_GOTO(hdr->stage, CWI_RUN, NULL);
    }
    DCHECK(hdr->stage == CWI_RUN, "a §6.10.3 member resumed at a stage this machine does not have");
    if (magic == M_REQUEST_CLOSE) {
        /* Request to close this's internal close watcher with false, so the cancel event is always cancelable
           and no activation is asked. The answer is dropped: the member returns undefined. */
        rc = close_watcher_request_to_close_run(ctx, hdr, &s->run, s->watcher, /*requireHistory*/ false,
                                                cb_result, &proceed, out_cb, out_argc);
    } else {
        DCHECK(magic == M_CLOSE, "a §6.10.3 member ran with a magic this file has no member for");
        /* Close this's internal close watcher. */
        rc = close_watcher_close_run(ctx, &s->run, s->watcher, cb_result, out_cb, out_argc);
    }
    if (rc > 0) return rc;
    if (rc < 0) return JS_STEP_ABRUPT;
    *presult = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static const IdlStepDecl CWI_DECL = {
    cwi_body, sizeof(CwiState), cwi_visit, NULL,
    "HTML §6.10.3 The CloseWatcher interface's requestClose() and close()", CWI_STEPS
};

/* destroy(). It runs no action of the watcher, so it is a plain body. */
static JSValue js_cw_destroy(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue watcher;

    (void)argc; (void)argv; (void)magic;
    if (!cwi_is(this_val))
        return JS_ThrowTypeError(ctx, "destroy() was called on something that is not a CloseWatcher");
    watcher = cwi_internal(ctx, this_val);
    close_watcher_destroy(ctx, watcher);
    JS_FreeValue(ctx, watcher);
    return JS_UNDEFINED;
}

/* CloseWatcher's prototype and interface object for one realm. Its C members run in the realm that made them,
   so a shared one would reach another Window's manager. */
static void close_watcher_interface_install_realm(JSContext *ctx)
{
    JSValue proto, prev, ctor, global;

    DCHECK(g_id_ctor >= 0, "a realm asked for CloseWatcher before close_watcher_interface_declare declared it");
    prev = JS_GetClassProto(ctx, g_cw_class);
    DCHECK(JS_IsNull(prev), "close_watcher_interface_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);

    /* `interface CloseWatcher : EventTarget` */
    proto = event_target_derived_proto(ctx);
    CHECK(!JS_IsException(proto), "CloseWatcher.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "CloseWatcher");
    /* oncancel and onclose, which this interface declares itself. */
    event_target_install_handlers(ctx, proto, EH_CLOSE_WATCHER);
    idl_install_method(ctx, proto, "requestClose", g_id_request_close);
    idl_install_method(ctx, proto, "close", g_id_close);
    idl_install_method(ctx, proto, "destroy", g_id_destroy);
    JS_SetClassProto(ctx, g_cw_class, JS_DupValue(ctx, proto));

    ctor = idl_step_constructor(ctx, "CloseWatcher", g_id_ctor);
    CHECK(!JS_IsException(ctor), "the CloseWatcher interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "CloseWatcher", ctor);
    JS_FreeValue(ctx, global);
}

void close_watcher_interface_declare(JSContext *ctx)
{
    static const IdlArgType CTOR_ARGS[1] = { IDL_DICT };
    JSClassDef d = { "CloseWatcher" };

    DCHECK(g_id_ctor < 0, "close_watcher_interface_declare ran twice — the class, the slot key and the four "
                          "members' pool ids are the AGENT's");
    JS_NewClassID(JS_GetRuntime(ctx), &g_cw_class);
    JS_NewClass(JS_GetRuntime(ctx), g_cw_class, &d);
    /* The `element` row releases this file's slots, through element_free (core/agent_state.h). */
    agent_state_class("element", &g_cw_class, "HTML §6.10.3's CloseWatcher class");
    g_slot_key = JS_NewPrivateSymbol(ctx, "closeWatcherInternal");
    CHECK(!JS_IsException(g_slot_key), "the CloseWatcher internal-close-watcher slot key allocation failed");
    g_slot_atom = JS_ValueToAtom(ctx, g_slot_key);
    CHECK(g_slot_atom != JS_ATOM_NULL, "the CloseWatcher internal-close-watcher slot key could not be interned");

    /* The `abort` row of core/platform.c's list runs before the `element` row that reaches this, so the class
       exists; idl_iface_brand refuses a zero one. */
    CW_OPTIONS[0].iface = abort_signal_class();
    g_id_ctor = idl_method_id_dict(ctx, CTOR_ARGS, 1, CW_OPTIONS,
                                   (int)(sizeof(CW_OPTIONS) / sizeof(CW_OPTIONS[0])), js_cw_ctor, 0);
    /* constructor(optional CloseWatcherOptions options = {}) */
    idl_optional_from(0);
    g_id_request_close = idl_method_id_step(ctx, NULL, 0, NULL, 0, &CWI_DECL, M_REQUEST_CLOSE);
    g_id_close = idl_method_id_step(ctx, NULL, 0, NULL, 0, &CWI_DECL, M_CLOSE);
    g_id_destroy = idl_method_id(ctx, NULL, 0, js_cw_destroy, 0);
    realm_declare_intrinsic(close_watcher_interface_install_realm);
}

void close_watcher_interface_free(JSRuntime *rt)
{
    /* The slot's key is a GC object the agent holds; the prototypes go with their realms. */
    JS_FreeAtomRT(rt, g_slot_atom);
    g_slot_atom = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_slot_key);
    g_slot_key = JS_UNDEFINED;
    g_id_ctor = g_id_request_close = g_id_close = g_id_destroy = -1;
    /* The class id is put back by element_free's undo, which this lets reach the file. */
    agent_state_reached("element");
}
