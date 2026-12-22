/* Navigation Timing Level 2 §3.3, §5 and §8. See navigation_timing.h. */
#include <math.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/fetch/fetch.h"
#include "core/frame/location.h"
#include "core/loader/document_load_timing.h"
#include "core/realm.h"
#include "core/timing/event_loop.h"
#include "core/timing/hr_time.h"
#include "core/timing/navigation_timing.h"
#include "core/timing/performance.h"
#include "core/timing/performance_observer.h"
#include "core/timing/resource_timing.h"
#include "solver/concolic.h"
#include <lexbor/core/base.h>

static uint16_t g_vals[3 + RT_N];
static const JSRecordField NT_FIELDS[] = { PERF_ENTRY_CLASS_FIELD(PerfResource) };
static const PerfEntryClass NT_CLASS;
static bool nt_valid(const void *rec) { return ((const PerfEntry *)rec)->cls == &NT_CLASS; }
/* §3.3's own fields are the Document's, read when asked, so the record is Resource Timing's. */
static const JSRecordLayout NT_REC = { sizeof(PerfResource), g_vals, 3 + RT_N, NT_FIELDS, 1, NULL, false, NULL,
                                       nt_valid };
/* §3.1: the duration ends at loadEventEnd, 0 until the load event has run. */
static JSValue nt_end(JSContext *ctx, const PerfEntry *e)
{
    (void)e;
    return document_load_timing_get(ctx, DOCUMENT_LOAD_TIMING_LOAD_EVENT_END);
}
static const PerfEntryClass NT_CLASS = { "PerformanceNavigationTiming", &NT_REC, nt_end, &resource_timing_class };

static JSClassID g_nav_proto, g_timing_class, g_navigation_class, g_confidence_class;
static JSClassID g_entry_slot = JS_INVALID_CLASS_ID;        /* this realm's record holding `entry`, §5's entry */
static JSClassID g_timing_slot = JS_INVALID_CLASS_ID;       /* §8.3's `timing` */
static JSClassID g_navigation_slot = JS_INVALID_CLASS_ID;   /* §8.3's `navigation` */
static int g_id_json = -1, g_id_timing_json = -1, g_id_navigation_json = -1, g_id_confidence_json = -1;

/* This realm's navigation timing entry (owned), undefined until navigation_timing_create. */
static JSValue nt_entry(JSContext *realm)
{
    JSValue rec = realm_value_get(realm, g_entry_slot), e = JS_GetPropertyStr(realm, rec, "entry");

    JS_FreeValue(realm, rec);
    return e;
}

static bool nt_is(JSValueConst v)         { return performance_entry_is_a(v, &NT_CLASS); }
static bool timing_is(JSValueConst v)     { return g_timing_class && JS_GetClassID(v) == g_timing_class; }
static bool navigation_is(JSValueConst v) { return g_navigation_class && JS_GetClassID(v) == g_navigation_class; }
static bool confidence_is(JSValueConst v) { return g_confidence_class && JS_GetClassID(v) == g_confidence_class; }

/* ---- §3.3 ---------------------------------------------------------------------------------------------------- */

typedef enum { NT_ZERO = -1, NT_TYPE = -2, NT_NULL = -3, NT_CONFIDENCE = -4 } NtOther;
/* §3.3's attributes in toJSON()'s order, Chrome 159's: an item of the load timing info, or one of the others.
   Named residual. Not covered: the previous document's unload times, 0 also for a same-origin previous document.
   Next diff builds: HTML §7.4.6.3's previous document unload timing, carried by the navigation. Absence shows as:
   `unloadEventStart` 0 after a same-origin navigation. */
static const struct { const char *name; int what; } NT[] = {
    { "unloadEventStart", NT_ZERO }, { "unloadEventEnd", NT_ZERO },
    { "domInteractive", DOCUMENT_LOAD_TIMING_DOM_INTERACTIVE },
    { "domContentLoadedEventStart", DOCUMENT_LOAD_TIMING_DCL_EVENT_START },
    { "domContentLoadedEventEnd", DOCUMENT_LOAD_TIMING_DCL_EVENT_END },
    { "domComplete", DOCUMENT_LOAD_TIMING_DOM_COMPLETE },
    { "loadEventStart", DOCUMENT_LOAD_TIMING_LOAD_EVENT_START },
    { "loadEventEnd", DOCUMENT_LOAD_TIMING_LOAD_EVENT_END },
    { "type", NT_TYPE }, { "redirectCount", NT_ZERO }, { "activationStart", NT_ZERO },
    { "criticalCHRestart", NT_ZERO }, { "notRestoredReasons", NT_NULL }, { "confidence", NT_CONFIDENCE },
};

static bool nt_is_zero(JSContext *ctx, JSValueConst v)
{
    double d = 1;

    if (JS_IsNumber(v)) JS_ToFloat64(ctx, &d, v);
    return d == 0;
}

static JSValue nt_value(JSContext *ctx, int what)
{
    JSValue v, proto;

    switch (what) {
    case NT_ZERO: return JS_NewInt32(ctx, 0);
    case NT_TYPE: return JS_NewString(ctx, "navigate");
    case NT_NULL: return JS_NULL;
    case NT_CONFIDENCE:
        v = document_load_timing_get(ctx, DOCUMENT_LOAD_TIMING_DOM_INTERACTIVE);
        if (nt_is_zero(ctx, v)) return JS_NULL;                 /* step 1 */
        JS_FreeValue(ctx, v);
        proto = JS_GetClassProto(ctx, g_confidence_class);
        v = JS_NewObjectProtoClass(ctx, proto, g_confidence_class);
        JS_FreeValue(ctx, proto);
        return v;
    default: return document_load_timing_get(ctx, (DocumentLoadTimingItem)what);
    }
}

static JSValue js_nt_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    if (!nt_is(this_val)) return JS_ThrowTypeError(ctx, "Illegal invocation");
    return nt_value(ctx, NT[magic].what);
}

static JSValue js_nt_json(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue out = resource_timing_json(ctx, this_val);

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(out)) return out;
    for (size_t i = 0; i < COUNTOF(NT); i++) JS_SetPropertyStr(ctx, out, NT[i].name, nt_value(ctx, NT[i].what));
    return out;
}

/* §3.3.2 PerformanceTimingConfidence. The rate is Chrome 159's; the value is the underlying one, which a draw below
   the rate may also be. */
static JSValue js_confidence_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    if (!confidence_is(this_val)) return JS_ThrowTypeError(ctx, "Illegal invocation");
    return magic == 0 ? JS_NewFloat64(ctx, 0.4994798) : JS_NewString(ctx, "high");
}
static JSValue js_confidence_json(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue out = JS_NewObject(ctx);

    (void)argc; (void)argv; (void)magic;
    CHECK(!JS_IsException(out), "a PerformanceTimingConfidence's toJSON result could not be allocated");
    JS_SetPropertyStr(ctx, out, "randomizedTriggerRate", js_confidence_get(ctx, this_val, 0));
    JS_SetPropertyStr(ctx, out, "value", js_confidence_get(ctx, this_val, 1));
    return out;
}

/* ---- §8 ------------------------------------------------------------------------------------------------------ */

/* §8.1's attributes: a field of the navigation entry's transfer, or an item of the load timing info. `may_be_absent`
   marks one that is 0 where its event did not happen; the others are the time origin at the least. */
static const struct { const char *name; int field, item; bool may_be_absent; } PT[] = {
    { "navigationStart", -1, -1, false },
    { "unloadEventStart", -1, -1, true }, { "unloadEventEnd", -1, -1, true },
    { "redirectStart", RT_REDIRECT_START, -1, true }, { "redirectEnd", RT_REDIRECT_END, -1, true },
    { "fetchStart", RT_FETCH_START, -1, false },
    { "domainLookupStart", RT_DOMAIN_LOOKUP_START, -1, false }, { "domainLookupEnd", RT_DOMAIN_LOOKUP_END, -1, false },
    { "connectStart", RT_CONNECT_START, -1, false }, { "connectEnd", RT_CONNECT_END, -1, false },
    { "secureConnectionStart", RT_SECURE_CONNECTION_START, -1, true },
    { "requestStart", RT_REQUEST_START, -1, false }, { "responseStart", RT_RESPONSE_START, -1, false },
    { "responseEnd", RT_RESPONSE_END, -1, false }, { "domLoading", RT_RESPONSE_END, -1, false },
    { "domInteractive", -1, DOCUMENT_LOAD_TIMING_DOM_INTERACTIVE, true },
    { "domContentLoadedEventStart", -1, DOCUMENT_LOAD_TIMING_DCL_EVENT_START, true },
    { "domContentLoadedEventEnd", -1, DOCUMENT_LOAD_TIMING_DCL_EVENT_END, true },
    { "domComplete", -1, DOCUMENT_LOAD_TIMING_DOM_COMPLETE, true },
    { "loadEventStart", -1, DOCUMENT_LOAD_TIMING_LOAD_EVENT_START, true },
    { "loadEventEnd", -1, DOCUMENT_LOAD_TIMING_LOAD_EVENT_END, true },
};

/* §8.1: a moment as milliseconds since the Unix epoch, whole ones, as Chrome 159 answers. */
static JSValue pt_value(JSContext *ctx, int i)
{
    static const char OP[] = "Navigation Timing §8.1 milliseconds since the epoch";
    JSValue rel, origin, r;
    double o = 0, d = 0;

    if (PT[i].item >= 0) {
        rel = document_load_timing_get(ctx, (DocumentLoadTimingItem)PT[i].item);
    } else if (PT[i].field >= 0) {
        JSValue e = nt_entry(ctx);

        DCHECK(JS_IsObject(e), "a document's performance.timing was read before its navigation timing entry was made");
        rel = resource_timing_get(ctx, e, PT[i].field);
        JS_FreeValue(ctx, e);
    } else {
        rel = JS_NewInt32(ctx, 0);
    }
    if (PT[i].may_be_absent && nt_is_zero(ctx, rel)) return rel;
    origin = hr_time_origin_timestamp(ctx);
    if (JS_IsNumber(rel) && JS_IsNumber(origin)) {
        JS_ToFloat64(ctx, &d, rel);
        JS_ToFloat64(ctx, &o, origin);
        return JS_NewFloat64(ctx, floor(o + d));
    }
    {
        JSValueConst ops[2] = { origin, rel };
        JSValue ex = JS_UNDEFINED;

        if (idl_number_of(ctx, IDL_DOUBLE, origin, &o) && idl_number_of(ctx, IDL_DOUBLE, rel, &d))
            ex = JS_NewFloat64(ctx, floor(o + d));
        r = concolic_new_derived(ctx, OP, ops, 2, ex);
    }
    JS_FreeValue(ctx, origin);
    JS_FreeValue(ctx, rel);
    return r;
}

static JSValue js_pt_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    if (!timing_is(this_val)) return JS_ThrowTypeError(ctx, "Illegal invocation");
    return pt_value(ctx, magic);
}
static JSValue js_pt_json(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue out = JS_NewObject(ctx);

    (void)this_val; (void)argc; (void)argv; (void)magic;
    CHECK(!JS_IsException(out), "a PerformanceTiming's toJSON result could not be allocated");
    for (int i = 0; i < (int)COUNTOF(PT); i++) JS_SetPropertyStr(ctx, out, PT[i].name, pt_value(ctx, i));
    return out;
}

/* §8.2's `type`, 0 for TYPE_NAVIGATE, and `redirectCount`. */
static JSValue js_pn_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    if (!navigation_is(this_val)) return JS_ThrowTypeError(ctx, "Illegal invocation");
    return JS_NewInt32(ctx, 0);
}
static JSValue js_pn_json(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue out = JS_NewObject(ctx);

    (void)argc; (void)argv; (void)magic;
    CHECK(!JS_IsException(out), "a PerformanceNavigation's toJSON result could not be allocated");
    JS_SetPropertyStr(ctx, out, "type", js_pn_get(ctx, this_val, 0));
    JS_SetPropertyStr(ctx, out, "redirectCount", js_pn_get(ctx, this_val, 1));
    return out;
}

JSValue navigation_timing_legacy(JSContext *realm, bool navigation)
{
    return realm_value_get(realm, navigation ? g_navigation_slot : g_timing_slot);
}
/* §8.3's `timing` and `navigation`, one object each per Performance. */
static JSValue js_perf_legacy(JSContext *ctx, JSValueConst this_val, int magic)
{
    if (!performance_is(this_val)) return JS_ThrowTypeError(ctx, "Illegal invocation");
    return navigation_timing_legacy(performance_environment(this_val), magic != 0);
}

/* ---- §5 ------------------------------------------------------------------------------------------------------ */

/* The lengths of a body of `len` bytes, where the setup had only its header list: a coded body's encoded length is
   the header's, which the setup read. Chrome 159 adds 300 for the head (Resource Timing §3.4 transferSize). */
static void nt_sizes(JSContext *realm, JSValue v[RT_N], size_t len)
{
    JS_FreeValue(realm, v[RT_DECODED_BODY_SIZE]);
    v[RT_DECODED_BODY_SIZE] = JS_NewInt64(realm, (int64_t)len);
    if (!nt_is_zero(realm, v[RT_ENCODED_BODY_SIZE])) return;
    v[RT_ENCODED_BODY_SIZE] = JS_NewInt64(realm, (int64_t)len);
    JS_FreeValue(realm, v[RT_TRANSFER_SIZE]);
    v[RT_TRANSFER_SIZE] = JS_NewInt64(realm, (int64_t)len + 300);
}

void navigation_timing_create(JSContext *realm, const char *url, const HeaderList *headers, size_t body_len)
{
    PerfResource *r = lexbor_calloc(1, sizeof *r);
    JSValue proto = JS_GetClassProto(realm, g_nav_proto), named = JS_NewString(realm, url), reply = JS_NULL;
    JSValue at = realm_time_origin(realm), entry = nt_entry(realm), rec;

    CHECK(r != NULL && !JS_IsException(named), "a document's navigation timing entry could not be allocated");
    DCHECK(!JS_IsNull(proto), "a navigation timing entry was created in a realm that has no such interface");
    DCHECK(JS_IsUndefined(entry), "a document's navigation timing entry was created twice");
    if (headers != NULL)
        reply = fetch_reply_new(realm, 200, "OK", headers, "", 0, &url, 1, "text/html", "basic");
    resource_timing_setup(realm, r->v, &(ResourceTimingReport){ named, "navigation", at, at, reply, false });
    if (headers != NULL) nt_sizes(realm, r->v, body_len);
    JS_FreeValue(realm, reply);
    JS_FreeValue(realm, at);
    JS_FreeValue(realm, named);
    /* Its name is the address as `location.href` reads it, whose query and fragment are the attacker's. */
    entry = performance_entry_new(realm, proto, &NT_CLASS, r, JS_NewInt32(realm, 0),
                                  JS_NewString(realm, "navigation"), location_address_value(realm), 0);
    CHECK(!JS_IsException(entry), "a document's navigation timing entry could not be allocated");
    JS_FreeValue(realm, proto);
    rec = realm_value_get(realm, g_entry_slot);
    CHECK(JS_SetPropertyStr(realm, rec, "entry", JS_DupValue(realm, entry)) >= 0,
          "a document's navigation timing entry could not be recorded");
    JS_FreeValue(realm, rec);
    performance_observer_add_entry(realm, entry);
    JS_FreeValue(realm, entry);
}

void navigation_timing_queue(JSContext *realm)
{
    JSValue entry = nt_entry(realm);

    DCHECK(JS_IsObject(entry), "a document finished loading without a navigation timing entry");
    performance_observer_notify_entry(realm, entry);
    JS_FreeValue(realm, entry);
}

/* ---- install ------------------------------------------------------------------------------------------------- */

/* The realm's half of an interface that inherits from none: `proto`, tagged by the caller, and its global name. */
static void nt_expose(JSContext *ctx, JSValueConst proto, const char *iface, JSClassID cls)
{
    JSValue global = JS_GetGlobalObject(ctx);

    JS_SetClassProto(ctx, cls, JS_DupValue(ctx, proto));
    idl_define_global_property_reference(ctx, global, iface, idl_interface_object(ctx, iface, proto));
    JS_FreeValue(ctx, global);
}

static const JSCFunctionListEntry PN_CONSTANTS[] = {
    JS_PROP_INT32_DEF("TYPE_NAVIGATE", 0, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("TYPE_RELOAD", 1, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("TYPE_BACK_FORWARD", 2, IDL_CONSTANT_PROP_FLAGS),
    JS_PROP_INT32_DEF("TYPE_RESERVED", 255, IDL_CONSTANT_PROP_FLAGS),
};

static void navigation_timing_install(JSContext *ctx)
{
    JSValue base, proto, global, perf, ctor;

    if (!idl_global_names_are_window(realm_global_names(ctx))) return;   /* [Exposed=Window] */
    base = resource_timing_proto(ctx);
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "PerformanceNavigationTiming.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "PerformanceNavigationTiming");
    for (int i = 0; i < (int)COUNTOF(NT); i++) idl_install_accessor(ctx, proto, NT[i].name, js_nt_get, i, -1);
    idl_install_method(ctx, proto, "toJSON", g_id_json);
    JS_SetClassProto(ctx, g_nav_proto, JS_DupValue(ctx, proto));
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "PerformanceNavigationTiming",
                                         idl_interface_object(ctx, "PerformanceNavigationTiming", proto));
    JS_FreeValue(ctx, proto);

    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "PerformanceTimingConfidence.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "PerformanceTimingConfidence");
    nt_expose(ctx, proto, "PerformanceTimingConfidence", g_confidence_class);
    idl_install_accessor(ctx, proto, "randomizedTriggerRate", js_confidence_get, 0, -1);
    idl_install_accessor(ctx, proto, "value", js_confidence_get, 1, -1);
    idl_install_method(ctx, proto, "toJSON", g_id_confidence_json);
    JS_FreeValue(ctx, proto);

    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "PerformanceTiming.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "PerformanceTiming");
    nt_expose(ctx, proto, "PerformanceTiming", g_timing_class);
    for (int i = 0; i < (int)COUNTOF(PT); i++) idl_install_accessor(ctx, proto, PT[i].name, js_pt_get, i, -1);
    idl_install_method(ctx, proto, "toJSON", g_id_timing_json);
    realm_value_set(ctx, g_timing_slot, JS_NewObjectProtoClass(ctx, proto, g_timing_class));
    JS_FreeValue(ctx, proto);

    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "PerformanceNavigation.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "PerformanceNavigation");
    JS_SetClassProto(ctx, g_navigation_class, JS_DupValue(ctx, proto));
    idl_install_accessor(ctx, proto, "type", js_pn_get, 0, -1);
    idl_install_accessor(ctx, proto, "redirectCount", js_pn_get, 1, -1);
    idl_install_members(ctx, proto, PN_CONSTANTS);
    idl_install_method(ctx, proto, "toJSON", g_id_navigation_json);
    ctor = idl_interface_object(ctx, "PerformanceNavigation", proto);
    idl_install_members(ctx, ctor, PN_CONSTANTS);
    idl_define_global_property_reference(ctx, global, "PerformanceNavigation", ctor);
    realm_value_set(ctx, g_entry_slot, JS_NewObjectProto(ctx, JS_NULL));
    realm_value_set(ctx, g_navigation_slot, JS_NewObjectProtoClass(ctx, proto, g_navigation_class));
    JS_FreeValue(ctx, proto);
    JS_FreeValue(ctx, global);

    perf = performance_proto(ctx);
    idl_install_accessor(ctx, perf, "timing", js_perf_legacy, 0, -1);
    idl_install_accessor(ctx, perf, "navigation", js_perf_legacy, 1, -1);
    JS_FreeValue(ctx, perf);
}

static void nt_class(JSContext *ctx, JSClassID *cls, const char *name)
{
    JSClassDef d = { name };

    JS_NewClassID(JS_GetRuntime(ctx), cls);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), *cls, &d) == 0, "a Navigation Timing class could not be declared");
    agent_state_class("navigation_timing", cls, name);
}

void navigation_timing_init(JSContext *ctx)
{
    DCHECK(g_id_json < 0, "navigation_timing_init ran twice: the interfaces are declared once per agent");
    g_vals[0] = (uint16_t)offsetof(PerfResource, base.name);
    g_vals[1] = (uint16_t)offsetof(PerfResource, base.entry_type);
    g_vals[2] = (uint16_t)offsetof(PerfResource, base.start_time);
    for (int i = 0; i < RT_N; i++) g_vals[3 + i] = (uint16_t)(offsetof(PerfResource, v) + i * sizeof(JSValue));
    performance_entry_declare(&NT_CLASS);
    performance_observer_declare_entry_type("navigation", 1);
    nt_class(ctx, &g_nav_proto, "PerformanceNavigationTiming");
    nt_class(ctx, &g_timing_class, "PerformanceTiming");
    nt_class(ctx, &g_navigation_class, "PerformanceNavigation");
    nt_class(ctx, &g_confidence_class, "PerformanceTimingConfidence");
    g_entry_slot = realm_value_declare(ctx, "Navigation Timing §5's navigation timing entry");
    g_timing_slot = realm_value_declare(ctx, "Navigation Timing §8.3's timing");
    g_navigation_slot = realm_value_declare(ctx, "Navigation Timing §8.3's navigation");
    g_id_json = idl_method_id(ctx, NULL, 0, js_nt_json, 0);
    idl_this_iface(nt_is, "PerformanceNavigationTiming");
    g_id_timing_json = idl_method_id(ctx, NULL, 0, js_pt_json, 0);
    idl_this_iface(timing_is, "PerformanceTiming");
    g_id_navigation_json = idl_method_id(ctx, NULL, 0, js_pn_json, 0);
    idl_this_iface(navigation_is, "PerformanceNavigation");
    g_id_confidence_json = idl_method_id(ctx, NULL, 0, js_confidence_json, 0);
    idl_this_iface(confidence_is, "PerformanceTimingConfidence");
    agent_state_realm_slot("navigation_timing", &g_entry_slot, "the per-realm slot of §5's entry");
    agent_state_realm_slot("navigation_timing", &g_timing_slot, "the per-realm slot of §8.3's timing");
    agent_state_realm_slot("navigation_timing", &g_navigation_slot, "the per-realm slot of §8.3's navigation");
    agent_state_id("navigation_timing", &g_id_json, "PerformanceNavigationTiming's toJSON() declaration");
    agent_state_id("navigation_timing", &g_id_timing_json, "PerformanceTiming's toJSON() declaration");
    agent_state_id("navigation_timing", &g_id_navigation_json, "PerformanceNavigation's toJSON() declaration");
    agent_state_id("navigation_timing", &g_id_confidence_json, "PerformanceTimingConfidence's toJSON() declaration");
    realm_declare_intrinsic(navigation_timing_install);
}

void navigation_timing_free(void)
{
    agent_state_undo("navigation_timing");
}
