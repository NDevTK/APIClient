/* Resource Timing §3.4, §3.5 and §4. See resource_timing.h. */
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>      /* the entry type's maxBufferSize */

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/fetch/fetch.h"
#include "core/fetch/headers.h"
#include "core/idl_args.h"
#include "core/mime/mime_type.h"
#include "core/realm.h"
#include "core/timing/hr_time.h"
#include "core/timing/performance.h"
#include "core/timing/performance_observer.h"
#include "core/timing/resource_timing.h"
#include "core/url/origin.h"
#include "core/url/url.h"
#include "solver/concolic.h"
#include <lexbor/core/base.h>

/* §3.5: "a resource timing buffer size limit which should initially be 250 or greater". */
#define RT_BUFFER_LIMIT 250
/* §3.4's transferSize: the constant that stands for the headers. */
#define RT_HEADER_BYTES 300

/* The record's layout: every value it owns, and its class. */
#define RT_V(i) (uint16_t)(offsetof(PerfResource, v) + (i) * sizeof(JSValue))
static uint16_t g_vals[3 + RT_N];
static const JSRecordField RT_FIELDS[] = { PERF_ENTRY_CLASS_FIELD(PerfResource) };
static bool rt_valid(const void *rec) { return ((const PerfEntry *)rec)->cls == &resource_timing_class; }
static const JSRecordLayout RT_REC = { sizeof(PerfResource), g_vals, 3 + RT_N, RT_FIELDS, 1, NULL, false, NULL,
                                       rt_valid };
static JSValue rt_end(JSContext *ctx, const PerfEntry *e)
{
    return JS_DupValue(ctx, ((const PerfResource *)e)->v[RT_RESPONSE_END]);
}
const PerfEntryClass resource_timing_class = { "PerformanceResourceTiming", &RT_REC, rt_end };

/* The attributes in toJSON()'s order, which is Chrome 159's, by field. */
static const char *const RT_NAME[RT_N] = {
    "initiatorType", "deliveryType", "nextHopProtocol", "renderBlockingStatus", "contentType", "contentEncoding",
    "workerStart", "workerRouterEvaluationStart", "workerCacheLookupStart", "workerMatchedRouterSource",
    "workerFinalRouterSource", "workerMatchedSourceType", "workerFinalSourceType", "redirectStart", "redirectEnd",
    "fetchStart", "domainLookupStart", "domainLookupEnd", "connectStart", "secureConnectionStart", "connectEnd",
    "requestStart", "responseStart", "firstInterimResponseStart", "finalResponseHeadersStart", "responseEnd",
    "transferSize", "encodedBodySize", "decodedBodySize", "responseStatus", "serverTiming",
};

static JSClassID g_proto_slot;   /* each realm's prototype; no object has this class */
/* §3.5's state of a realm: an object holding `limit`, `pending` and the array `secondary`, so a flow's writes are
   in its delta. The buffer itself is Performance Timeline's, and its length is §3.5's current size. */
static JSClassID g_state_slot = JS_INVALID_CLASS_ID;
static JSClassID g_full_slot = JS_INVALID_CLASS_ID;   /* the buffer full task's callee */
static int g_id_json = -1, g_id_clear = -1, g_id_limit = -1, g_full_stepid = -1;

bool resource_timing_is(JSValueConst v)
{
    return performance_entry_is_a(v, &resource_timing_class);
}

JSValue resource_timing_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_proto_slot);

    DCHECK(!JS_IsNull(proto), "PerformanceResourceTiming.prototype was asked for in a realm that never ran its "
                              "install, whose order is core/platform.c's row order");
    return proto;
}

JSValue resource_timing_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    if (!resource_timing_is(this_val))
        return JS_ThrowTypeError(ctx, "Illegal invocation");
    DCHECK(magic >= 0 && magic < RT_N, "a PerformanceResourceTiming attribute names no field of the record");
    return JS_DupValue(ctx, ((const PerfResource *)performance_entry_of(this_val))->v[magic]);
}

JSValue resource_timing_json(JSContext *ctx, JSValueConst this_val)
{
    JSValue out = performance_entry_json(ctx, this_val);
    const PerfResource *r = (const PerfResource *)performance_entry_of(this_val);

    if (JS_IsException(out)) return out;
    for (int i = 0; i < RT_N; i++) JS_SetPropertyStr(ctx, out, RT_NAME[i], JS_DupValue(ctx, r->v[i]));
    return out;
}

static JSValue js_rt_json(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)argc; (void)argv; (void)magic;
    return resource_timing_json(ctx, this_val);
}

static uint32_t rt_len(JSContext *ctx, JSValueConst arr)
{
    JSValue v = JS_GetPropertyStr(ctx, arr, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}
static void rt_push(JSContext *ctx, JSValueConst arr, JSValue v)
{
    CHECK(JS_DefinePropertyValueUint32(ctx, arr, rt_len(ctx, arr), v, JS_PROP_C_W_E) >= 0,
          "a resource timing buffer could not take an entry");
}

/* ---- §4 ---------------------------------------------------------------------------------------------------- */

/* Fetch §4.10 TAO check, over what the zone lets through: a reply of this origin, or one whose
   `Timing-Allow-Origin` it exposed and which names this origin or `*`. */
static bool rt_timing_allowed(JSContext *ctx, JSValueConst reply, const HeaderList *hl)
{
    char *v;
    const char *self = origin_serialized(origin_agent());
    bool ok = false;

    if (fetch_reply_type(ctx, reply) == FETCH_REPLY_BASIC) return true;
    v = header_list_get(hl, "Timing-Allow-Origin");
    for (char *p = v; p != NULL && !ok;) {
        char *comma = strchr(p, ','), *end = comma ? comma : p + strlen(p);

        while (p < end && (*p == ' ' || *p == '\t')) p++;
        while (end > p && (end[-1] == ' ' || end[-1] == '\t')) end--;
        ok = (end - p == 1 && *p == '*') || ((size_t)(end - p) == strlen(self) && !memcmp(p, self, (size_t)(end - p)));
        p = comma ? comma + 1 : NULL;
    }
    free(v);
    return ok;
}

/* MIME Sniffing §4.6 minimize a supported MIME type, of the reply's `Content-Type`. */
static JSValue rt_content_type(JSContext *ctx, const HeaderList *hl)
{
    char *ct = header_list_get(hl, "Content-Type"), *essence;
    MimeType m;
    JSValue r;

    mime_type_init(&m);
    if (ct == NULL || !mime_type_extract(&m, ct)) {
        r = JS_NewString(ctx, "");
    } else {
        essence = mime_type_essence(&m);
        r = JS_NewString(ctx, mime_type_is_javascript(&m) ? "text/javascript"
                            : mime_type_is_json(&m) ? "application/json"
                            : !strcmp(essence, "image/svg+xml") ? essence
                            : mime_type_is_xml(&m) ? "application/xml" : essence);
        free(essence);
    }
    mime_type_free(&m);
    free(ct);
    return r;
}

/* The three sizes of Fetch §2.2.4's response body info. The encoded one is `Content-Length`'s where the body was
   content-coded, since the zone hands over decoded bytes. */
static void rt_sizes(JSContext *ctx, JSValue v[RT_N], JSValueConst reply, const HeaderList *hl, bool allowed)
{
    static const struct { ResourceTimingField f; const char *op; } U[] = {
        { RT_TRANSFER_SIZE, "Resource Timing §3.4 transferSize" },
        { RT_ENCODED_BODY_SIZE, "Resource Timing §3.4 encodedBodySize" },
        { RT_DECODED_BODY_SIZE, "Resource Timing §3.4 decodedBodySize" },
    };
    size_t decoded = 0;
    int64_t encoded;
    char *cl = header_list_get(hl, "Content-Length"), *ce = header_list_get(hl, "Content-Encoding");

    if (fetch_reply_unobserved(ctx, reply)) {
        JSValue body = fetch_reply_unknown_body(ctx, reply);

        if (concolic_is(body)) {
            for (size_t i = 0; i < COUNTOF(U); i++) {
                JS_FreeValue(ctx, v[U[i].f]);
                v[U[i].f] = concolic_new_derived(ctx, U[i].op, (JSValueConst *)&body, 1, JS_UNDEFINED);
            }
            JS_FreeValue(ctx, body);
            free(cl); free(ce);
            return;
        }
        JS_FreeValue(ctx, body);
    }
    {
        JSValue body = fetch_reply_body(ctx, reply);

        if (!concolic_is(body)) (void)fetch_body_bytes(ctx, body, &decoded);
        JS_FreeValue(ctx, body);
    }
    encoded = (int64_t)decoded;
    if (cl != NULL && (ce != NULL || decoded == 0)) {
        char *end;
        long long n = strtoll(cl, &end, 10);

        if (end != cl && *end == '\0' && n >= 0) encoded = n;
    }
    if (decoded == 0 && ce == NULL) decoded = (size_t)encoded;   /* a streamed body's head */
    v[RT_ENCODED_BODY_SIZE] = JS_NewInt64(ctx, encoded);
    v[RT_DECODED_BODY_SIZE] = JS_NewInt64(ctx, (int64_t)decoded);
    /* Chrome 159 answers 0 where the TAO check fails. */
    if (allowed) v[RT_TRANSFER_SIZE] = JS_NewInt64(ctx, encoded + RT_HEADER_BYTES);
    free(cl); free(ce);
}

/* The number of URLs in the reply's URL list, past the first of which each is a redirect. */
static uint32_t rt_url_count(JSContext *ctx, JSValueConst reply)
{
    JSValue ul = JS_GetPropertyStr(ctx, reply, "urlList");
    uint32_t n = JS_IsArray(ul) ? rt_len(ctx, ul) : 1;

    JS_FreeValue(ctx, ul);
    return n;
}

void resource_timing_setup(JSContext *realm, JSValue v[RT_N], const ResourceTimingReport *rep)
{
    static const ResourceTimingField AT_START[] = { RT_DOMAIN_LOOKUP_START, RT_DOMAIN_LOOKUP_END, RT_CONNECT_START,
                                                    RT_CONNECT_END, RT_REQUEST_START };
    static const ResourceTimingField AT_END[] = { RT_RESPONSE_START, RT_FINAL_RESPONSE_HEADERS_START };
    JSValue start = hr_time_relative(realm, rep->start), end = hr_time_relative(realm, rep->end);
    HeaderList hl = { 0 };
    int i;

    for (i = 0; i < RT_N; i++) v[i] = JS_NewInt32(realm, 0);
    for (i = RT_DELIVERY_TYPE; i <= RT_CONTENT_ENCODING; i++) v[i] = JS_NewString(realm, "");
    for (i = RT_WORKER_MATCHED_ROUTER_SOURCE; i <= RT_WORKER_FINAL_SOURCE_TYPE; i++) v[i] = JS_NewString(realm, "");
    v[RT_INITIATOR_TYPE] = JS_NewString(realm, rep->initiator_type);
    JS_FreeValue(realm, v[RT_RENDER_BLOCKING_STATUS]);
    v[RT_RENDER_BLOCKING_STATUS] = JS_NewString(realm, rep->render_blocking ? "blocking" : "non-blocking");
    v[RT_FETCH_START] = JS_DupValue(realm, start);
    v[RT_RESPONSE_END] = JS_DupValue(realm, end);
    /* Named residual. Not covered: Server Timing §4, whose entries this list holds for a reply with a `Server-Timing`
       header. Next diff builds: the header's parse and PerformanceServerTiming. Absence shows as: `entry.serverTiming`
       empty for a reply that carries the header. */
    v[RT_SERVER_TIMING] = JS_NewArray(realm);
    CHECK(idl_freeze_array(realm, v[RT_SERVER_TIMING]) >= 0, "a serverTiming list could not be frozen");
    if (JS_IsObject(rep->reply)) {
        bool allowed;

        fetch_reply_header_list(realm, rep->reply, &hl);
        allowed = rt_timing_allowed(realm, rep->reply, &hl);
        v[RT_RESPONSE_STATUS] = JS_NewInt32(realm, fetch_reply_status(realm, rep->reply));
        if (fetch_reply_type(realm, rep->reply) != FETCH_REPLY_OPAQUE) {
            char *ce = header_list_get(&hl, "Content-Encoding");

            JS_FreeValue(realm, v[RT_CONTENT_TYPE]);
            v[RT_CONTENT_TYPE] = rt_content_type(realm, &hl);
            if (ce != NULL && allowed) {
                JS_FreeValue(realm, v[RT_CONTENT_ENCODING]);
                v[RT_CONTENT_ENCODING] = JS_NewString(realm, ce);
            }
            free(ce);
            rt_sizes(realm, v, rep->reply, &hl, allowed);
        }
        if (allowed) {
            for (i = 0; i < (int)COUNTOF(AT_START); i++) v[AT_START[i]] = JS_DupValue(realm, start);
            for (i = 0; i < (int)COUNTOF(AT_END); i++) v[AT_END[i]] = JS_DupValue(realm, end);
            if (JS_IsString(rep->url)) {
                const char *u = JS_ToCString(realm, rep->url);

                CHECK(u != NULL, "OOM reading a resource timing entry's URL");
                if (!strncmp(u, "https:", 6)) v[RT_SECURE_CONNECTION_START] = JS_DupValue(realm, start);
                JS_FreeCString(realm, u);
            }
            if (rt_url_count(realm, rep->reply) > 1) {
                v[RT_REDIRECT_START] = JS_DupValue(realm, start);
                v[RT_REDIRECT_END] = JS_DupValue(realm, start);
            }
        }
        header_list_free(&hl);
    }
    JS_FreeValue(realm, start);
    JS_FreeValue(realm, end);
}

/* ---- §3.5 -------------------------------------------------------------------------------------------------- */

static JSValue rt_state(JSContext *realm)
{
    JSValue s = realm_value_get(realm, g_state_slot);

    DCHECK(JS_IsObject(s), "a realm was asked for its resource timing buffer state before its install built it");
    return s;
}
static uint32_t rt_state_u32(JSContext *realm, JSValueConst s, const char *k)
{
    JSValue v = JS_GetPropertyStr(realm, s, k);
    uint32_t n = 0;

    DCHECKF(JS_IsNumber(v), "a realm's resource timing buffer state holds no `%s`", k);
    JS_ToUint32(realm, &n, v);
    JS_FreeValue(realm, v);
    return n;
}
/* "can add resource timing entry" */
static bool rt_can_add(JSContext *realm, JSValueConst s, JSValueConst buffer)
{
    return rt_len(realm, buffer) < rt_state_u32(realm, s, "limit");
}

/* "add a PerformanceResourceTiming entry", `entry` borrowed. */
static void rt_buffer_add(JSContext *realm, JSValueConst entry)
{
    JSValue s = rt_state(realm), buffer = performance_observer_buffer(realm, "resource"), second;
    bool pending = rt_state_u32(realm, s, "pending") != 0;

    if (!pending && rt_can_add(realm, s, buffer)) {
        rt_push(realm, buffer, JS_DupValue(realm, entry));
    } else {
        if (!pending) {
            JSValue fn = realm_value_get(realm, g_full_slot);

            JS_SetPropertyStr(realm, s, "pending", JS_NewInt32(realm, 1));
            JS_EnqueueCallTask(realm, fn, 0, NULL, TASK_SOURCE_PERFORMANCE_TIMELINE);
            JS_FreeValue(realm, fn);
        }
        second = JS_GetPropertyStr(realm, s, "secondary");
        rt_push(realm, second, JS_DupValue(realm, entry));
        JS_FreeValue(realm, second);
    }
    JS_FreeValue(realm, buffer);
    JS_FreeValue(realm, s);
}

void resource_timing_mark(JSContext *realm, const ResourceTimingReport *rep)
{
    PerfResource *r = lexbor_calloc(1, sizeof *r);
    JSValue proto = resource_timing_proto(realm), entry;

    CHECK(r != NULL, "a PerformanceResourceTiming's record could not be allocated");
    resource_timing_setup(realm, r->v, rep);
    entry = performance_entry_new(realm, proto, &resource_timing_class, r, JS_DupValue(realm, r->v[RT_FETCH_START]),
                                  JS_NewString(realm, "resource"), JS_DupValue(realm, rep->url), 0);
    CHECK(!JS_IsException(entry), "a PerformanceResourceTiming could not be allocated");
    JS_FreeValue(realm, proto);
    performance_observer_notify_entry(realm, entry);
    rt_buffer_add(realm, entry);
    JS_FreeValue(realm, entry);
}

#define RT_FULL_STAGES(X)                                                                                     \
    X(RT_FULL_FIRE, "RESOURCE TIMING §3.5 fire a buffer full event step 1.2 (fire resourcetimingbufferfull at " \
                    "the Performance object, whose listeners may clear or extend the buffer)")
enum { RT_FULL_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const RT_FULL_STEPS[] = { RT_FULL_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;        /* first, as the driver requires */
    JSValue   ev;         /* the event in flight, or JS_UNDEFINED between fires */
    EventFireCb cb;
    uint32_t  before;     /* step 1.1's number of excess entries */
    uint8_t   phase, started;
} RtFullTask;

static void js_rt_full_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    RtFullTask *s = st;
    int k;

    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}
static JSValue js_rt_full_fini(JSContext *ctx, void *st, bool take_result)
{
    (void)ctx; (void)st; (void)take_result;
    return JS_UNDEFINED;
}

/* §3.5 fire a buffer full event. */
static int js_rt_full_step(JSContext *ctx, void *st, JSValue in, JSValue **out_cb, int *out_argc)
{
    RtFullTask *s = st;
    JSValue state = rt_state(ctx), buffer = performance_observer_buffer(ctx, "resource"), second;
    int r = 0, k;

    if (!s->started) {
        s->ev = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        s->started = 1;
    }
    second = JS_GetPropertyStr(ctx, state, "secondary");
    for (;;) {
        if (JS_IsUndefined(s->ev)) {
            if (rt_len(ctx, second) == 0) break;                          /* step 1 */
            s->before = rt_len(ctx, second);                              /* step 1.1 */
            if (!rt_can_add(ctx, state, buffer)) {                        /* step 1.2 */
                s->ev = event_new(ctx, "resourcetimingbufferfull", false, false);
                CHECK(!JS_IsException(s->ev), "OOM building a resourcetimingbufferfull event");
            }
        }
        if (!JS_IsUndefined(s->ev)) {
            JSValue perf = performance_object(ctx);

            r = event_target_fire_run(ctx, &s->phase, STEP_CB(s->cb), perf, s->ev, JS_UNDEFINED, in, NULL,
                                      out_cb, out_argc);
            in = JS_UNDEFINED;
            JS_FreeValue(ctx, perf);
            if (r != 0) goto out;
            JS_FreeValue(ctx, s->ev);
            s->ev = JS_UNDEFINED;
            s->phase = 0;
            JS_FreeValue(ctx, buffer);   /* a listener's clear is a new length of the same array */
            buffer = performance_observer_buffer(ctx, "resource");
        }
        {   /* step 1.3, copy secondary buffer */
            uint32_t n = rt_len(ctx, second), moved = 0, i;

            while (moved < n && rt_can_add(ctx, state, buffer))
                rt_push(ctx, buffer, JS_GetPropertyUint32(ctx, second, moved++));
            for (i = moved; i < n; i++)
                JS_DefinePropertyValueUint32(ctx, second, i - moved, JS_GetPropertyUint32(ctx, second, i),
                                             JS_PROP_C_W_E);
            JS_SetPropertyStr(ctx, second, "length", JS_NewUint32(ctx, n - moved));
        }
        if (s->before <= rt_len(ctx, second)) {                           /* steps 1.4 and 1.5 */
            JS_SetPropertyStr(ctx, second, "length", JS_NewInt32(ctx, 0));
            break;
        }
    }
    JS_SetPropertyStr(ctx, state, "pending", JS_NewInt32(ctx, 0));        /* step 2 */
    r = JS_STEP_DONE;
out:
    JS_FreeValue(ctx, in);
    JS_FreeValue(ctx, second);
    JS_FreeValue(ctx, buffer);
    JS_FreeValue(ctx, state);
    return r < 0 ? JS_STEP_ABRUPT : r;
}
static const JSTrampStepDef js_rt_full_def = {
    sizeof(RtFullTask), js_rt_full_step, js_rt_full_fini, 0, .visit = js_rt_full_visit,
    .algorithm = "RESOURCE TIMING §3.5 fire a buffer full event", .steps = RT_FULL_STEPS, .host_steps = 1
};

static JSValue js_rt_clear(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSContext *realm = performance_environment(this_val);
    JSValue buffer = performance_observer_buffer(realm, "resource");

    (void)argc; (void)argv; (void)magic;
    JS_SetPropertyStr(ctx, buffer, "length", JS_NewInt32(ctx, 0));
    JS_FreeValue(ctx, buffer);
    return JS_UNDEFINED;
}

/* setResourceTimingBufferSize(unsigned long maxSize). */
static JSValue js_rt_limit(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSContext *realm = performance_environment(this_val);
    JSValue s = rt_state(realm);
    double n = 0;

    (void)argc; (void)magic;
    /* Named residual. Not covered: an unknown size, which is its example, and with none leaves the limit. Next
       diff builds: the limit as a value, compared where an entry is added. Absence shows as: a size from a reply
       under which no path drops an entry. */
    if (idl_number_of(ctx, IDL_UNSIGNED_LONG, argv[0], &n))
        JS_SetPropertyStr(realm, s, "limit", JS_NewUint32(realm, (uint32_t)n));
    JS_FreeValue(realm, s);
    return JS_UNDEFINED;
}

/* ---- install ----------------------------------------------------------------------------------------------- */

static void resource_timing_install(JSContext *ctx)
{
    JSValue base = performance_entry_proto(ctx), proto = JS_NewObjectProto(ctx, base), global, perf, s, fn;

    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "PerformanceResourceTiming.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "PerformanceResourceTiming");
    for (int i = 0; i < RT_N; i++)
        idl_install_accessor_no_user_code(ctx, proto, RT_NAME[i], resource_timing_get, i, -1);
    idl_install_method(ctx, proto, "toJSON", g_id_json);
    JS_SetClassProto(ctx, g_proto_slot, JS_DupValue(ctx, proto));
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "PerformanceResourceTiming",
                                         idl_interface_object(ctx, "PerformanceResourceTiming", proto));
    JS_FreeValue(ctx, global);
    JS_FreeValue(ctx, proto);

    perf = performance_proto(ctx);
    idl_install_method(ctx, perf, "clearResourceTimings", g_id_clear);
    idl_install_method(ctx, perf, "setResourceTimingBufferSize", g_id_limit);
    event_target_install_handlers(ctx, perf, EH_PERFORMANCE);
    JS_FreeValue(ctx, perf);

    s = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(s), "a realm's resource timing buffer state could not be allocated");
    JS_SetPropertyStr(ctx, s, "limit", JS_NewInt32(ctx, RT_BUFFER_LIMIT));
    JS_SetPropertyStr(ctx, s, "pending", JS_NewInt32(ctx, 0));
    JS_SetPropertyStr(ctx, s, "secondary", JS_NewArray(ctx));
    realm_value_set(ctx, g_state_slot, s);
    fn = JS_NewCFunction2(ctx, NULL, "fireBufferFullEvent", 0, JS_CFUNC_step, g_full_stepid);
    CHECK(!JS_IsException(fn), "a realm's buffer full task could not be allocated");
    realm_value_set(ctx, g_full_slot, fn);
}

void resource_timing_init(JSContext *ctx)
{
    static const IdlArgType LIMIT_ARGS[1] = { IDL_UNSIGNED_LONG };
    JSClassDef d = { "PerformanceResourceTiming" };

    DCHECK(g_id_json < 0, "resource_timing_init ran twice: the interface is declared once per agent");
    g_vals[0] = (uint16_t)offsetof(PerfResource, base.name);
    g_vals[1] = (uint16_t)offsetof(PerfResource, base.entry_type);
    g_vals[2] = (uint16_t)offsetof(PerfResource, base.start_time);
    for (int i = 0; i < RT_N; i++) g_vals[3 + i] = RT_V(i);
    performance_entry_declare(&resource_timing_class);
    performance_observer_declare_entry_type("resource", INFINITY);   /* §3.5's limit is this file's */
    JS_NewClassID(JS_GetRuntime(ctx), &g_proto_slot);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_proto_slot, &d) == 0,
          "PerformanceResourceTiming: the per-realm prototype slot could not be declared");
    g_state_slot = realm_value_declare(ctx, "Resource Timing §3.5's buffer state");
    g_full_slot = realm_value_declare(ctx, "Resource Timing §3.5's buffer full task callee");
    g_id_json = idl_method_id(ctx, NULL, 0, js_rt_json, 0);
    idl_this_iface(resource_timing_is, "PerformanceResourceTiming");
    g_id_clear = idl_method_id(ctx, NULL, 0, js_rt_clear, 0);
    idl_this_iface(performance_is, "Performance");
    g_id_limit = idl_method_id(ctx, LIMIT_ARGS, 1, js_rt_limit, 0);
    idl_this_iface(performance_is, "Performance");
    g_full_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_rt_full_def);
    CHECK(g_full_stepid >= 0, "no step id for Resource Timing §3.5's buffer full task");
    agent_state_class("resource_timing", &g_proto_slot, "PerformanceResourceTiming's per-realm prototype slot");
    agent_state_realm_slot("resource_timing", &g_state_slot, "the per-realm slot of §3.5's buffer state");
    agent_state_realm_slot("resource_timing", &g_full_slot, "the per-realm slot of §3.5's task callee");
    agent_state_id("resource_timing", &g_id_json, "PerformanceResourceTiming's toJSON() declaration");
    agent_state_id("resource_timing", &g_id_clear, "§3.5 clearResourceTimings()'s declaration");
    agent_state_id("resource_timing", &g_id_limit, "§3.5 setResourceTimingBufferSize()'s declaration");
    agent_state_id("resource_timing", &g_full_stepid, "§3.5's buffer full task machine");
    realm_declare_intrinsic(resource_timing_install);
}

void resource_timing_free(void)
{
    agent_state_undo("resource_timing");
}
