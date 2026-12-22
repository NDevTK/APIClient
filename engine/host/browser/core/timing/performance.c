/* High Resolution Time §7 The Performance interface and §8.1 the `performance` attribute. See performance.h. */
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/events/event_target.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/timing/hr_time.h"
#include "core/timing/navigation_timing.h"
#include "core/timing/performance.h"
#include <lexbor/core/base.h>   /* the engine's allocator */

static JSClassID g_perf_class;
/* §8.1's Performance of this realm. One object, whose identity a page can compare. */
static JSClassID g_perf_slot = JS_INVALID_CLASS_ID;
static int g_id_now = -1;      /* now() */
static int g_id_tojson = -1;   /* toJSON() */

/* §7's members answer for "this's relevant global object". A C function runs in the realm that made it, and Web
   IDL §3.7.6 admits a receiver of any realm, so the environment is the object's own.

   `realm` is that environment, not counted. `global` is its global object and keeps it alive: the global's
   functions hold their realm. It is a marked JSValue and not a JS_DupContext, whose reference the collector
   cannot see, so the realm could never be collected. A receiver of another realm is of this agent, since no
   cross-origin window exposes its `Performance`. */
typedef struct {
    JSContext *realm;    /* not counted */
    JSValue    global;   /* owned */
} Performance;


bool performance_is(JSValueConst v)
{
    return g_perf_class != 0 && JS_GetClassID(v) == g_perf_class;
}

/* Written once, at the mint, so it is const and never captured. */
static const Performance *performance_rec(JSValueConst v)
{
    const Performance *p = g_perf_class ? JS_GetOpaque(v, g_perf_class) : NULL;
    return p;
}

/* By JS_GetAnyOpaque: the agent's release zeroes the class id before the last collection. */
static void perf_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id = 0;
    Performance *p = JS_GetAnyOpaque(val, &id);

    (void)id;
    DCHECK(p != NULL, "a Performance was finalized with no record — §8.1's object has exactly one mint and it "
                      "attaches the record with nothing in between that could collect");
    JS_FreeValueRT(rt, p->global);
    free(p);
}

static void perf_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID id = 0;
    const Performance *p = JS_GetAnyOpaque(val, &id);

    (void)id;
    DCHECK(p != NULL, "a Performance was marked with no record — its global is a counted reference and an "
                      "unmarked child is read by gc_scan as rooted from outside the heap, which would make "
                      "this realm uncollectable for the life of the runtime");
    JS_MarkValue(rt, p->global, mark_func);
}

/* Web IDL §3.7.6's check of an attribute's receiver, a TypeError. The operations state theirs at their declaration. */
static bool perf_brand(JSContext *ctx, JSValueConst this_val)
{
    DCHECK(g_perf_class != 0, "a Performance member ran before performance_init declared the class — the member "
                              "is only reachable through a prototype the per-realm install builds");
    if (performance_is(this_val)) return true;
    JS_ThrowTypeError(ctx, "a Performance member was reached on something that is not a Performance");
    return false;
}

JSContext *performance_environment(JSValueConst this_val)
{
    const Performance *p = performance_rec(this_val);

    DCHECK(p != NULL, "a Performance reached a member with no record — the brand is the class and the mint "
                      "attaches the record before the object leaves it, so a branded object without one came "
                      "from a second mint that does not exist");
    DCHECK(p->realm != NULL, "a Performance names no environment — §8.1's mint is the one writer of this field "
                             "and it writes the realm it is installing into");
    return p->realm;
}

/* §7.2 timeOrigin: §4's get time origin timestamp for the receiver's global object. */
static JSValue js_perf_time_origin(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    if (!perf_brand(ctx, this_val)) return JS_EXCEPTION;
    return hr_time_origin_timestamp(performance_environment(this_val));
}

/* §7.1 now(): §4's current high resolution time for the receiver's global object. The clock is
   core/timing/event_loop.c's virtual one, which the running flow's own opcodes advance, so `while
   (performance.now() - start < 8)` ends, and a resumed flow reads the moment it was suspended at. It is never
   the wall clock, which would break replay. */
static JSValue js_perf_now(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)ctx; (void)argc; (void)argv; (void)magic;
    DCHECK(performance_is(this_val),
           "§7.1's now() ran on a receiver that is not a Performance — the declaration states Web IDL §3.7's "
           "implementation check, so reaching the body means idl_implementation_check did not run for it");
    return hr_time_current(performance_environment(this_val));
}

/* §7.3 toJSON(), Web IDL §3.7.7.1.1's default steps: the interface's regular attributes in order, Navigation Timing
   §8.3's two among them. EventTarget declares no toJSON, so nothing of it appears. */
static JSValue js_perf_tojson(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue out, time_origin;

    (void)argc; (void)argv; (void)magic;
    DCHECK(performance_is(this_val),
           "§7.3's toJSON() ran on a receiver that is not a Performance — the declaration states Web IDL §3.7's "
           "implementation check, so reaching the body means idl_implementation_check did not run for it");
    /* An object of the function's realm, as ECMAScript has it. The value is the receiver's. */
    out = JS_NewObject(ctx);
    CHECK(!JS_IsException(out), "a Performance's toJSON result could not be allocated");
    /* The getter, as the steps say. */
    time_origin = js_perf_time_origin(ctx, this_val, 0);
    if (JS_IsException(time_origin)) { JS_FreeValue(ctx, out); return JS_EXCEPTION; }
    JS_SetPropertyStr(ctx, out, "timeOrigin", time_origin);
    if (idl_global_names_are_window(realm_global_names(performance_environment(this_val)))) {
        JS_SetPropertyStr(ctx, out, "timing", navigation_timing_legacy(performance_environment(this_val), false));
        JS_SetPropertyStr(ctx, out, "navigation", navigation_timing_legacy(performance_environment(this_val), true));
    }
    return out;
}

JSValue performance_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_perf_class);

    DCHECK(!JS_IsNull(proto), "Performance.prototype was asked for in a realm that never ran performance_"
                              "install — a partial interface's member would be installed on nothing and would "
                              "be absent from that document with nothing to say so. The order is core/"
                              "platform.c's row order, which core/realm.h states IS the declaration order");
    return proto;
}

JSValue performance_object(JSContext *ctx)
{
    return realm_value_get(ctx, g_perf_slot);
}

JSValue performance_now_value(JSContext *ctx)
{
    return hr_time_current(ctx);
}

/* §8.1's `performance`: the realm's one object. */
/* Named residual. Not covered: a receiver that is another realm's global, for which the getter answers its own
   realm's object. Next diff builds: a global's realm read off the receiver (realm_of_global in core/realm.h).
   Absence shows as: an iframe's `performance` getter called on its parent answers the iframe's Performance,
   where Chrome 159 answers the parent's. */
static JSValue js_win_performance(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)this_val; (void)magic;
    return realm_value_get(ctx, g_perf_slot);
}

/* Each realm's prototype, interface object and Performance. */
static void performance_install(JSContext *ctx)
{
    JSValue proto, prev, global, obj;
    Performance *perf;

    prev = JS_GetClassProto(ctx, g_perf_class);
    DCHECK(JS_IsNull(prev), "performance_install ran twice in one realm — everything already holding the first "
                            "Performance.prototype would answer out of a discarded object");
    JS_FreeValue(ctx, prev);

    proto = event_target_derived_proto(ctx);
    idl_interface_tag(ctx, proto, "Performance");
    idl_install_accessor(ctx, proto, "timeOrigin", js_perf_time_origin, 0, -1);
    idl_install_method(ctx, proto, "now", g_id_now);
    idl_install_method(ctx, proto, "toJSON", g_id_tojson);
    JS_SetClassProto(ctx, g_perf_class, JS_DupValue(ctx, proto));

    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "Performance", idl_interface_object(ctx, "Performance", proto));

    /* The one mint of the record, complete before JS_SetOpaque, with nothing in between that could collect. */
    obj = JS_NewObjectProtoClass(ctx, proto, g_perf_class);
    JS_FreeValue(ctx, proto);
    CHECK(!JS_IsException(obj), "this realm's Performance object could not be allocated");
    perf = lexbor_calloc(1, sizeof *perf);
    CHECK(perf != NULL, "this realm's Performance record could not be allocated");
    perf->realm = ctx;
    perf->global = JS_DupValue(ctx, global);
    JS_SetOpaque(obj, perf);
    realm_value_set(ctx, g_perf_slot, obj);

    /* idl_install_replaceable_member asks the generated exposure table which object of this realm carries the
       member: the global of a Window, `WorkerGlobalScope.prototype` in a worker. */
    idl_install_replaceable_member(ctx, global, "performance", js_win_performance, 0);
    JS_FreeValue(ctx, global);
}

void performance_init(JSContext *ctx)
{
    JSClassDef d = { "Performance", perf_finalizer, perf_gc_mark };

    DCHECK(g_perf_slot == JS_INVALID_CLASS_ID, "performance_init ran twice — the class, the slot and the two operations are "
                            "declared once per AGENT");
    /* The class is the prototype slot of each realm, the brand, and the way to the record. */
    JS_NewClassID(JS_GetRuntime(ctx), &g_perf_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_perf_class, &d) == 0,
          "Performance: the per-realm prototype slot could not be declared");
    g_perf_slot = realm_value_declare(ctx, "HR-TIME §8.1 the global object's Performance, of the interface §7 "
                                           "declares");

    g_id_now = idl_method_id(ctx, NULL, 0, js_perf_now, 0);
    idl_this_iface(performance_is, "Performance");
    g_id_tojson = idl_method_id(ctx, NULL, 0, js_perf_tojson, 0);
    idl_this_iface(performance_is, "Performance");

    agent_state_class("performance", &g_perf_class,
                      "HR-TIME §7 Performance's class — its per-realm prototype slot and Web IDL §3.7.6 "
                      "Attributes' and §3.7.7 Operations' brand");
    agent_state_realm_slot("performance", &g_perf_slot,
                           "HR-TIME §8.1's realm-value slot for the global's Performance, and this component's "
                           "declaration latch");
    agent_state_id("performance", &g_id_now, "HR-TIME §7.1 now()'s declaration");
    agent_state_id("performance", &g_id_tojson, "HR-TIME §7.3 toJSON()'s declaration");
    realm_declare_intrinsic(performance_install);
}

void performance_free(void)
{
    /* What the realms own goes with their contexts. The class id goes back to 0 because a class belongs to a
       runtime. A Performance finalized after this finds its record by JS_GetAnyOpaque. */
    g_perf_class = 0;
    g_perf_slot = JS_INVALID_CLASS_ID;
    g_id_now = -1;
    g_id_tojson = -1;
}
