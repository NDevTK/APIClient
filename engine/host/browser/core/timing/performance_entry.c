/* Performance Timeline §3 The PerformanceEntry interface. See performance_entry.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/crypto/crypto.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/timing/hr_time.h"
#include "core/timing/performance_entry.h"
#include "solver/concolic.h"   /* an entry's name and startTime may be unknown */
#include "solver/cow.h"

static JSClassID g_entry_class;
static int g_id_tojson = -1;   /* toJSON() */
static JSClassID g_navid_slot; /* §2's current navigation id of a Window */

/* The attributes that answer a stored field. `duration` computes, and has a getter of its own. */
enum { PE_NAME = 0, PE_ENTRY_TYPE, PE_START_TIME, PE_NAVIGATION_ID };

const PerfEntry *performance_entry_of(JSValueConst v)
{
    return g_entry_class ? JS_GetOpaque(v, g_entry_class) : NULL;
}

bool performance_entry_is(JSValueConst v)
{
    return g_entry_class != 0 && JS_GetClassID(v) == g_entry_class;
}

bool performance_entry_is_a(JSValueConst v, const PerfEntryClass *cls)
{
    PerfEntry *e;

    DCHECK(cls != NULL, "a PerformanceEntry brand check was asked which DERIVED interface with no interface "
                        "named — the class record is the deriving component's own static and is the only "
                        "thing on an entry a page cannot forge");
    e = g_entry_class ? JS_GetOpaque(v, g_entry_class) : NULL;
    for (const PerfEntryClass *c = e ? e->cls : NULL; c != NULL; c = c->base)
        if (c == cls) return true;
    return false;
}

JSValue performance_entry_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_entry_class);

    DCHECK(!JS_IsNull(proto), "PerformanceEntry.prototype was asked for in a realm that never ran its install "
                              "— a derived interface's prototype must chain to THIS realm's, and one built "
                              "over Object.prototype would answer §3's four attributes nowhere while Web IDL "
                              "§3.7.3's proto-step assertion at the derived tag is what would say so");
    return proto;
}

/* The derived classes, declared at their components' inits. A flow graph names one by a hash of its interface's
   identifier, the same in every process. A fact about the binary, so it outlives a runtime. */
enum { PERF_ENTRY_CLASSES = 8 };
static const PerfEntryClass *g_classes[PERF_ENTRY_CLASSES];
static int g_n_classes;

static uint32_t class_name_of(const PerfEntryClass *cls)
{
    uint32_t h = 2166136261u;   /* FNV-1a */

    for (const unsigned char *c = (const unsigned char *)cls->name; *c; c++) h = (h ^ *c) * 16777619u;
    return h ? h : 1;
}
static const PerfEntryClass *class_named(uint32_t name)
{
    for (int i = 0; i < g_n_classes; i++)
        if (class_name_of(g_classes[i]) == name) return g_classes[i];
    return NULL;
}
static bool class_is_declared(const PerfEntryClass *cls)
{
    for (int i = 0; i < g_n_classes; i++)
        if (g_classes[i] == cls) return true;
    return false;
}
void performance_entry_declare(const PerfEntryClass *cls)
{
    DCHECK(cls != NULL && cls->name != NULL && cls->rec != NULL && cls->rec->size >= sizeof(PerfEntry) &&
               cls->rec->variants == NULL && !cls->rec->runtime_memory,
           "a PerformanceEntry class was declared with no name, no layout, a layout smaller than §3's fields, or "
           "one that is not a concrete layout from the C allocator");
    if (class_is_declared(cls)) return;
    DCHECKF(class_named(class_name_of(cls)) == NULL, "two PerformanceEntry classes share %s's flow graph name",
            cls->name);
    CHECK(g_n_classes < PERF_ENTRY_CLASSES, "more PerformanceEntry classes were declared than the table holds");
    g_classes[g_n_classes++] = cls;
}

static uint32_t entry_cls_name(const void *rec, const void *field)
{
    (void)rec;
    return class_name_of(*(const PerfEntryClass *const *)field);
}
static void *entry_cls_resolve(const void *rec, const void *field, uint32_t name)
{
    (void)rec; (void)field;
    return (void *)class_named(name);
}
const JSRecordBorrow performance_entry_class_borrow = { "PerformanceEntry derived class", entry_cls_name,
                                                        entry_cls_resolve };

/* The record family of the one class: a record's layout is its derived interface's. */
static const JSRecordLayout *entry_layout(const void *rec)
{
    return ((const PerfEntry *)rec)->cls->rec;
}
static uint32_t entry_layout_name(const JSRecordLayout *v)
{
    for (int i = 0; i < g_n_classes; i++)
        if (g_classes[i]->rec == v) return class_name_of(g_classes[i]);
    DFAIL("a PerformanceEntry's layout is no declared class's — performance_entry_new mints only declared ones");
    return 0;
}
static const JSRecordLayout *entry_layout_resolve(uint32_t name)
{
    const PerfEntryClass *cls = class_named(name);

    return cls ? cls->rec : NULL;
}
static const JSRecordVariants ENTRY_VARIANTS = { entry_layout, entry_layout_name, entry_layout_resolve };
static const JSRecordLayout ENTRY_FAMILY = { sizeof(PerfEntry), NULL, 0, NULL, 0, NULL, false, NULL, NULL,
                                             &ENTRY_VARIANTS };

/* §3's "initialize a PerformanceEntry". */
JSValue performance_entry_new(JSContext *ctx, JSValueConst proto, const PerfEntryClass *cls, void *derived,
                              JSValue start_time, JSValue entry_type, JSValue name, double end_time)
{
    PerfEntry *e = (PerfEntry *)derived;
    JSValue obj;

    DCHECK(g_entry_class != 0, "a PerformanceEntry was minted before performance_entry_init declared §3's "
                               "class");
    DCHECK(cls != NULL && cls->rec != NULL && derived != NULL,
           "a PerformanceEntry was minted with no derived-interface record — §3 is a BASE interface and every "
           "entry a page sees is an instance of something derived from it, so the mint is reached with that "
           "interface's identity and COW layout or not at all");
    DCHECK(cls->rec->size >= sizeof(PerfEntry),
           "a PerformanceEntry's derived record states a COW layout SMALLER than §3's own fields — the derived "
           "struct's first member must be a PerfEntry, and its layout must be the whole of it");
    DCHECKF(class_is_declared(cls), "a %s was minted with a class its component's init never declared "
            "(performance_entry_declare), so no flow graph can name its layout", cls->name);
    /* Step 1: the type is a row of the entry type registry, and so a literal of the component that mints it. */
    DCHECK(JS_IsString(entry_type),
           "a PerformanceEntry was minted with an entryType that is not a string — §3 step 1 asserts the type "
           "is defined in the Timing Entry Types Registry, so it is a constant of the standard that mints the "
           "entry and never a value a page reached this engine with");
    DCHECK(JS_IsString(name) || concolic_is(name),
           "a PerformanceEntry's name reached the mint as neither a string nor unknown external input — every "
           "door onto this operation declares it `DOMString`, so core/idl_args.h's conversion produces one of "
           "those two and a third shape means this entry was minted from a path that never ran a declaration");
    DCHECK(JS_IsNumber(start_time) || concolic_is(start_time),
           "a PerformanceEntry's startTime reached the mint as neither a Number nor unknown external input — "
           "§3 declares it DOMHighResTimeStamp, which is a `double`");

    obj = JS_NewObjectProtoClass(ctx, proto, g_entry_class);
    if (JS_IsException(obj)) {
        JS_FreeValue(ctx, start_time);
        JS_FreeValue(ctx, entry_type);
        JS_FreeValue(ctx, name);
        return JS_EXCEPTION;
    }
    /* Complete before it is attached, with nothing in between that could collect. */
    e->cls = cls;
    e->start_time = start_time;
    e->entry_type = entry_type;
    e->name = name;
    e->end_time = end_time;
    /* §3: the current navigation id of a Window, or 0 for another global. */
    e->navigation_id = 0;
    if (idl_global_names_are_window(realm_global_names(ctx))) {
        JSValue id = realm_value_get(ctx, g_navid_slot);
        int64_t v = 0;

        DCHECK(JS_IsNumber(id), "a Window realm minted a PerformanceEntry with no current navigation id — "
                                "performance_entry_install draws it for every Window realm it builds");
        JS_ToInt64(ctx, &v, id);
        e->navigation_id = (uint64_t)v;
    }
    JS_SetOpaque(obj, e);
    return obj;
}

/* Web IDL §3.7.6's check of an attribute's receiver, a TypeError. */
static const PerfEntry *entry_here(JSContext *ctx, JSValueConst v)
{
    const PerfEntry *e = performance_entry_of(v);

    if (!e) {
        JS_ThrowTypeError(ctx, "a PerformanceEntry member was reached on something that is not a "
                               "PerformanceEntry");
        return NULL;
    }
    return e;
}

/* §3's `name`, `entryType`, `startTime` and `navigationId`. */
static JSValue js_entry_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    const PerfEntry *e = entry_here(ctx, this_val);

    if (!e) return JS_EXCEPTION;
    switch (magic) {
    case PE_NAME:       return JS_DupValue(ctx, e->name);
    case PE_ENTRY_TYPE: return JS_DupValue(ctx, e->entry_type);
    case PE_START_TIME: return JS_DupValue(ctx, e->start_time);
    /* Exact below 2^53. */
    case PE_NAVIGATION_ID: return JS_NewInt64(ctx, (int64_t)e->navigation_id);
    default: break;
    }
    DFAIL("a PerformanceEntry attribute was installed with a magic naming none of §3's attributes that read a "
          "stored field — `duration` is not one of them, because §3 gives it GETTER STEPS that compute and it "
          "has its own body");
    return JS_UNDEFINED;
}

/* §3's `duration`: "return 0 if this's end time is 0; otherwise this's end time - this's startTime".


   Named residual. Not covered: an end time of 0 that a measure states, where Chrome 159 subtracts and the
   standard does not. Next diff builds: a flag beside `end_time`, set where the mint is given one. Absence shows
   as: `performance.measure("m", "a", "navigationStart")` with the mark at 20 has a duration of 0, and of -20 in
   Chrome. */
static JSValue js_entry_get_duration(JSContext *ctx, JSValueConst this_val, int magic)
{
    const PerfEntry *e = entry_here(ctx, this_val);
    double start = 0;

    (void)magic;
    if (!e) return JS_EXCEPTION;
    if (e->cls->end != NULL) {
        JSValue end = e->cls->end(ctx, e);
        double d = 0;

        if (JS_IsNumber(end)) {
            JS_ToFloat64(ctx, &d, end);
            if (d == 0) return end;
        }
        return hr_time_duration(ctx, JS_DupValue(ctx, e->start_time), end);
    }
    if (e->end_time == 0) return JS_NewFloat64(ctx, 0);
    /* measure() resolves both ends to numbers before it mints. */
    DCHECK(JS_IsNumber(e->start_time),
           "§3's duration getter reached its subtracting arm over a startTime that is unknown external input "
           "— the interface that gives an entry a non-zero end time resolves both ends to real timestamps "
           "before minting it, so an unknown here means the entry was minted without that resolution");
    JS_ToFloat64(ctx, &start, e->start_time);
    return JS_NewFloat64(ctx, e->end_time - start);
}

/* §3's toJSON(), Web IDL §3.7.7.1.1's default steps: §3's five attributes in order, by their getters. */
JSValue performance_entry_json(JSContext *ctx, JSValueConst this_val)
{
    static const struct { const char *key; IdlGetter get; int magic; } J[] = {
        { "name",      js_entry_get,          PE_NAME },
        { "entryType", js_entry_get,          PE_ENTRY_TYPE },
        { "startTime", js_entry_get,          PE_START_TIME },
        { "duration",  js_entry_get_duration, 0 },
        { "navigationId", js_entry_get,       PE_NAVIGATION_ID },
    };
    JSValue out;
    size_t i;

    DCHECK(performance_entry_is(this_val),
           "§3's toJSON() ran on a receiver that is not a PerformanceEntry — the declaration states Web IDL "
           "§3.7 Interfaces' implementation check, so reaching the body means idl_implementation_check did "
           "not run for it");
    out = JS_NewObject(ctx);
    CHECK(!JS_IsException(out), "a PerformanceEntry's toJSON result could not be allocated");
    for (i = 0; i < sizeof J / sizeof J[0]; i++) {
        JSValue v = J[i].get(ctx, this_val, J[i].magic);

        if (JS_IsException(v)) { JS_FreeValue(ctx, out); return JS_EXCEPTION; }
        JS_SetPropertyStr(ctx, out, J[i].key, v);
    }
    return out;
}

static JSValue js_entry_tojson(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)argc; (void)argv; (void)magic;
    return performance_entry_json(ctx, this_val);
}

static void performance_entry_install(JSContext *ctx)
{
    JSValue proto, prev, global;

    prev = JS_GetClassProto(ctx, g_entry_class);
    DCHECK(JS_IsNull(prev), "performance_entry_install ran twice in one realm — everything already holding "
                            "the first PerformanceEntry.prototype would answer out of a discarded object");
    JS_FreeValue(ctx, prev);

    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "PerformanceEntry.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "PerformanceEntry");
    /* None of the getters runs the page's code, which each declares, so C may read the properties. */
    idl_install_accessor_no_user_code(ctx, proto, "name", js_entry_get, PE_NAME, -1);
    idl_install_accessor_no_user_code(ctx, proto, "entryType", js_entry_get, PE_ENTRY_TYPE, -1);
    idl_install_accessor_no_user_code(ctx, proto, "startTime", js_entry_get, PE_START_TIME, -1);
    idl_install_accessor_no_user_code(ctx, proto, "duration", js_entry_get_duration, 0, -1);
    idl_install_accessor_no_user_code(ctx, proto, "navigationId", js_entry_get, PE_NAVIGATION_ID, -1);
    idl_install_method(ctx, proto, "toJSON", g_id_tojson);
    JS_SetClassProto(ctx, g_entry_class, JS_DupValue(ctx, proto));

    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "PerformanceEntry",
                                         idl_interface_object(ctx, "PerformanceEntry", proto));
    JS_FreeValue(ctx, global);
    JS_FreeValue(ctx, proto);

    /* §2: "initially set to a random integer between 100 and 10000 (inclusive)". Drawn from this realm's random
       stream (core/crypto/crypto.h) at the install, so every flow of the realm reads one value. */
    if (idl_global_names_are_window(realm_global_names(ctx))) {
        uint8_t b[4];
        uint32_t r;

        crypto_random_bytes(ctx, CRYPTO_DRAW_NAVIGATION_ID, b, sizeof b);
        r = (uint32_t)b[0] | (uint32_t)b[1] << 8 | (uint32_t)b[2] << 16 | (uint32_t)b[3] << 24;
        realm_value_set(ctx, g_navid_slot, JS_NewInt32(ctx, (int32_t)(100 + r % 9901)));
    }
}

void performance_entry_init(JSContext *ctx)
{
    JSClassDef d = { "PerformanceEntry", .record = &ENTRY_FAMILY };

    DCHECK(g_entry_class == 0, "performance_entry_init ran twice — §3's class is declared once per AGENT, and "
                               "a second class id would leave every entry already minted branded with the "
                               "first");
    JS_NewClassID(JS_GetRuntime(ctx), &g_entry_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_entry_class, &d) == 0,
          "PerformanceEntry: the class could not be declared");
    g_id_tojson = idl_method_id(ctx, NULL, 0, js_entry_tojson, 0);
    idl_this_iface(performance_entry_is, "PerformanceEntry");
    agent_state_class("performance_entry", &g_entry_class,
                      "PERFORMANCE TIMELINE §3's PerformanceEntry class — the opaque every derived entry "
                      "wears, and this component's declaration latch");
    agent_state_id("performance_entry", &g_id_tojson, "§3's toJSON() declaration");
    g_navid_slot = realm_value_declare(ctx, "PERFORMANCE TIMELINE §2 a Window's current navigation id");
    agent_state_realm_slot("performance_entry", &g_navid_slot,
                           "the per-realm slot PERFORMANCE TIMELINE §2's current navigation id lives in");
    realm_declare_intrinsic(performance_entry_install);
}

void performance_entry_free(void)
{
    /* What the realms own goes with their contexts, and an entry is released by its layout, which reads none of
       these. The class id goes back to 0 because a class belongs to a runtime. */
    g_entry_class = 0;
    g_id_tojson = -1;
    g_navid_slot = JS_INVALID_CLASS_ID;
}
