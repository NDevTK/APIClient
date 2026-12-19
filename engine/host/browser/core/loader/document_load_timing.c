/* See document_load_timing.h. */
#include "core/loader/document_load_timing.h"

#include "check.h"
#include "core/agent_state.h"
#include "core/realm.h"
#include "core/timing/hr_time.h"

static JSClassID g_dlt_slot = JS_INVALID_CLASS_ID;

/* The record's property per item, in DocumentLoadTimingItem's order; `parser` is the association. */
static const char *const DLT_ITEM[DOCUMENT_LOAD_TIMING_N] = {
    "navigationStart", "domInteractive", "domContentLoadedEventStart", "domContentLoadedEventEnd",
    "domComplete", "loadEventStart", "loadEventEnd",
};

void document_load_timing_init(JSContext *ctx)
{
    DCHECK(g_dlt_slot == JS_INVALID_CLASS_ID,
           "document_load_timing_init ran twice — the load timing info's realm slot is declared once per agent");
    g_dlt_slot = realm_value_declare(ctx, "HTML §3.1.5's document load timing info");
    /* Declared from document_init, so the `document` row's release gives the slot back. */
    agent_state_realm_slot("document", &g_dlt_slot, "the per-realm slot HTML §3.1.5's load timing info lives in");
}

void document_load_timing_free(void)
{
    DCHECK(g_dlt_slot != JS_INVALID_CLASS_ID, "the load timing info was released in an agent that never declared it");
    agent_state_reached("document");
}

void document_load_timing_install(JSContext *ctx)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);
    int i;

    CHECK(!JS_IsException(rec), "OOM building a realm's HTML §3.1.5 document load timing info");
    for (i = 0; i < DOCUMENT_LOAD_TIMING_N; i++) JS_SetPropertyStr(ctx, rec, DLT_ITEM[i], JS_NewInt32(ctx, 0));
    JS_SetPropertyStr(ctx, rec, "parser", JS_FALSE);
    realm_value_set(ctx, g_dlt_slot, rec);
}

static JSValue dlt_record(JSContext *realm)
{
    JSValue rec = realm_value_get(realm, g_dlt_slot);

    DCHECK(JS_IsObject(rec), "a realm answered for its Document's load timing info with no record — "
                             "document_install_proto builds one with the realm's Document members");
    return rec;
}

void document_load_timing_mark(JSContext *realm, DocumentLoadTimingItem item)
{
    JSValue rec;

    DCHECK(item > DOCUMENT_LOAD_TIMING_NAVIGATION_START && item < DOCUMENT_LOAD_TIMING_N,
           "a load timing info item The end does not set was marked as one it does");
    rec = dlt_record(realm);
    JS_SetPropertyStr(realm, rec, DLT_ITEM[item], hr_time_current(realm));
    JS_FreeValue(realm, rec);
}

/* §3.1.5 step 3's "is 0" over a stored item: the default, or a concrete moment at the time origin. A moment
   derived from an unknown (a fired timer's) is a write the clock made after the origin, so it is not 0. */
static bool dlt_is_zero(JSContext *ctx, JSValueConst v)
{
    double d;

    if (!JS_IsNumber(v)) return false;
    JS_ToFloat64(ctx, &d, v);
    return d == 0;
}

void document_load_timing_readiness(JSContext *realm, int stage)
{
    JSValue rec, parser, cur;
    DocumentLoadTimingItem item;

    DCHECK(stage >= 0 && stage <= 2, "a document readiness HTML does not define");
    if (stage == 0) return;   /* step 3 writes for "complete" and "interactive" only */
    item = stage == 2 ? DOCUMENT_LOAD_TIMING_DOM_COMPLETE : DOCUMENT_LOAD_TIMING_DOM_INTERACTIVE;
    rec = dlt_record(realm);
    parser = JS_GetPropertyStr(realm, rec, "parser");
    DCHECK(JS_IsBool(parser), "a load timing info record holds no HTML parser association");
    if (JS_ToBool(realm, parser)) {                         /* "If document is associated with an HTML parser" */
        cur = JS_GetPropertyStr(realm, rec, DLT_ITEM[item]);
        if (dlt_is_zero(realm, cur)) JS_SetPropertyStr(realm, rec, DLT_ITEM[item], hr_time_current(realm));
        JS_FreeValue(realm, cur);
    }
    JS_FreeValue(realm, rec);
}

void document_load_timing_parser_associated(JSContext *realm)
{
    JSValue rec = dlt_record(realm);

    JS_SetPropertyStr(realm, rec, "parser", JS_TRUE);
    JS_FreeValue(realm, rec);
}

JSValue document_load_timing_get(JSContext *realm, DocumentLoadTimingItem item)
{
    JSValue rec, v;

    DCHECK(item >= 0 && item < DOCUMENT_LOAD_TIMING_N, "a load timing info item HTML §3.1.5 does not define");
    rec = dlt_record(realm);
    v = JS_GetPropertyStr(realm, rec, DLT_ITEM[item]);
    JS_FreeValue(realm, rec);
    DCHECK(JS_IsNumber(v) || JS_VALUE_GET_TAG(v) == JS_TAG_CONCOLIC,
           "a load timing info item holds neither its default 0 nor a moment");
    return v;
}
