/* SVG 2 §16.1.7.2 "Fetching the document". See svg_resource_document.h. */
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/realm.h"
#include "core/dom/document.h"
#include "core/fetch/fetch.h"
#include "core/loader/script_fetch.h"   /* Fetch §2.2.3 "Statuses"' ok status */
#include "core/svg/svg_resource_document.h"
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/reclaim.h"

static const char *const STATE_WORD[SVG_RESOURCE_STATES] = { NULL, "loading", "loaded", "error" };
/* The record's key prefix per referrer: two referrers make two requests with different modes. */
static const char *const FROM_WORD[SVG_RESOURCE_FROM_N] = { "use", "property" };

static JSClassID  g_slot = JS_INVALID_CLASS_ID;   /* the per-realm record: referrer and URL -> state */
static JSRuntime *g_rt;                           /* the runtime this was declared in */

static JSValue srd_record(JSContext *ctx)
{
    JSValue rec;

    DCHECK(g_rt != NULL, "a document's SVG resource documents were reached before svg_resource_document_init");
    rec = realm_value_get(ctx, g_slot);
    DCHECK(JS_IsObject(rec), "a realm has no SVG resource-document record; svg_resource_document_install is on "
                             "realm.h's one list, so this realm skipped it");
    return rec;
}

/* The record's key for `url` asked for by `from`. Owned. */
static char *srd_key(const char *url, SvgResourceReferrer from)
{
    size_t n;
    char *key;

    DCHECK(url != NULL && from >= 0 && from < SVG_RESOURCE_FROM_N,
           "an SVG resource document was keyed with no URL or by a referrer that is not one of the two");
    n = strlen(FROM_WORD[from]) + strlen(url) + 2;
    key = malloc(n);
    CHECK(key != NULL, "svg: OOM keying a resource document");
    snprintf(key, n, "%s %s", FROM_WORD[from], url);
    return key;
}

static SvgResourceState srd_state_of_key(JSContext *ctx, const char *key)
{
    JSValue rec = srd_record(ctx), v = JS_GetPropertyStr(ctx, rec, key);
    SvgResourceState state = SVG_RESOURCE_NONE;
    const char *s;

    JS_FreeValue(ctx, rec);
    if (JS_IsUndefined(v)) return SVG_RESOURCE_NONE;
    s = JS_ToCString(ctx, v);
    CHECK(s != NULL, "svg: OOM reading a resource document's state");
    for (int i = SVG_RESOURCE_LOADING; i < SVG_RESOURCE_STATES; i++)
        if (strcmp(s, STATE_WORD[i]) == 0) state = (SvgResourceState)i;
    DCHECKF(state != SVG_RESOURCE_NONE, "a resource document's state is `%s`, which this file never writes", s);
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, v);
    return state;
}

static void srd_set_state(JSContext *ctx, const char *key, SvgResourceState state)
{
    JSValue rec = srd_record(ctx);

    DCHECK(state > SVG_RESOURCE_NONE && state < SVG_RESOURCE_STATES,
           "a resource document was given a state that is not one of the three");
    JS_SetPropertyStr(ctx, rec, key, JS_NewString(ctx, STATE_WORD[state]));
    JS_FreeValue(ctx, rec);
}

SvgResourceState svg_resource_document_state(JSContext *ctx, const char *url, SvgResourceReferrer from)
{
    char *key = srd_key(url, from);
    SvgResourceState state = srd_state_of_key(ctx, key);

    free(key);
    return state;
}

/* §16.1.7.2's processResponse for the request keyed `func_data[0]`: "If the fetching algorithm results in an
   error or an empty response body, the reference URL is treated as an invalid reference." A network error is the
   host's null; a status that is not an ok status is one too. An ok reply is recorded as loaded and its body is
   left unread (svg_resource_document.h's residual). */
static JSValue srd_deliver(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic,
                           JSValueConst *func_data)
{
    const char *key;
    bool ok;

    (void)this_val; (void)magic;
    DCHECK(argc >= 1 && (JS_IsObject(argv[0]) || JS_IsNull(argv[0])),
           "an SVG resource document's reply was delivered as something other than the host's reply record or "
           "null for a network error");
    ok = argc >= 1 && JS_IsObject(argv[0]) && script_fetch_status_ok(fetch_reply_status(ctx, argv[0]));
    key = JS_ToCString(ctx, func_data[0]);
    CHECK(key != NULL, "svg: OOM reading the key a resource document's reply answered");
    DCHECKF(srd_state_of_key(ctx, key) == SVG_RESOURCE_LOADING,
            "a reply for the resource document `%s` arrived for a request that is not loading; the fetch is issued "
            "once per document and writes `loading` before it parks", key);
    srd_set_state(ctx, key, ok ? SVG_RESOURCE_LOADED : SVG_RESOURCE_ERROR);
    JS_FreeCString(ctx, key);
    if (!JS_IsNull(func_data[1]))   /* the load-event delay a `use` element's request raised */
        document_load_event_delay_lower(ctx, JS_DupValue(ctx, func_data[1]));
    return JS_UNDEFINED;
}

SvgResourceState svg_resource_document_fetch(JSContext *ctx, lxb_dom_element_t *el, const char *url,
                                             SvgResourceReferrer from)
{
    /* §16.1.7.2's corsAttributeState: "anonymous" for a style property, "no-cors" for a `use` element's href.
       Chrome for Testing 155.0.8059.84 sends the use element's as Sec-Fetch-Mode same-origin and the property's
       as cors, so the use element's mode follows Chrome. Credentials are "same-origin" for both: "anonymous" is
       HTML §2.5.4 "CORS settings attributes"' same-origin credentials mode. */
    const FetchMode mode = from == SVG_RESOURCE_FROM_USE ? FETCH_MODE_SAME_ORIGIN : FETCH_MODE_CORS;
    CspRequestMetadata meta = csp_request_metadata_unstated();
    FetchRequest req = { 0 };
    char *key = srd_key(url, from), *abs, *up;
    SvgResourceState state = srd_state_of_key(ctx, key);
    JSValueConst data[2];
    JSValue keyv, deliver, delay = JS_NULL;

    DCHECK(el != NULL && lxb_dom_interface_node(el)->owner_document == document_associated(ctx),
           "an SVG resource document was fetched for an element outside its realm's associated Document; only "
           "that Document's fetches have a client to issue them");
    if (state != SVG_RESOURCE_NONE) {
        free(key);
        return state;
    }
    DCHECK(flow_running() != NULL,
           "an SVG resource document was fetched outside a running flow; a `use` element is connected and a "
           "property is rendered inside a flow's task");
    abs = reclaim_strdup(url);
    CHECK(abs != NULL, "svg: OOM copying a resource document's address");
    fetch_main_report_csp(ctx, abs, "image", meta);
    up = fetch_main_upgrade(ctx, abs, "image", NULL);
    if (up != NULL) { free(abs); abs = up; }
    if (fetch_main_blocked(ctx, abs, "image", meta, mode)) {
        srd_set_state(ctx, key, SVG_RESOURCE_ERROR);
        free(abs);
        free(key);
        return SVG_RESOURCE_ERROR;
    }
    keyv = JS_NewString(ctx, key);
    CHECK(!JS_IsException(keyv), "svg: OOM keeping a resource document's key for its reply");
    if (from == SVG_RESOURCE_FROM_USE) delay = document_load_event_delay_raise(ctx, lxb_dom_interface_node(el));
    data[0] = keyv;
    data[1] = delay;
    deliver = JS_NewCFunctionData(ctx, srd_deliver, 1, 0, 2, data);
    CHECK(!JS_IsException(deliver), "svg: OOM allocating a resource document's processResponse steps");
    JS_FreeValue(ctx, keyv);
    JS_FreeValue(ctx, delay);
    srd_set_state(ctx, key, SVG_RESOURCE_LOADING);
    req.method = "GET";
    req.url = abs;
    req.destination = "image";
    req.metadata = meta;
    req.credentials = FETCH_CREDENTIALS_SAME_ORIGIN;
    req.mode = mode;
    req.referrer = "client";
    req.referrer_policy = "";
    req.address = FETCH_ADDRESS_CONCRETE;
    engine_pending_resource_url(ctx, deliver, &req);
    JS_FreeValue(ctx, deliver);
    free(abs);
    free(key);
    return SVG_RESOURCE_LOADING;
}

void svg_resource_document_init(JSContext *ctx)
{
    DCHECK(g_rt == NULL, "svg_resource_document_init ran twice; one declaration per agent");
    g_rt = JS_GetRuntime(ctx);
    g_slot = realm_value_declare(ctx, "SVG 2 §16.1.7.2 a document's resource documents");
    agent_state_ptr("svg_resource_document", &g_rt, "the runtime the resource-document realm-value slot was "
                                                    "declared in");
    agent_state_realm_slot("svg_resource_document", &g_slot, "the per-realm slot a document's SVG resource "
                                                             "documents live in");
    realm_declare_intrinsic(svg_resource_document_install);
}

void svg_resource_document_install(JSContext *ctx)
{
    JSValue rec;

    DCHECK(g_rt != NULL, "a realm asked for its resource-document record before the component was declared");
    /* Built with the realm, so a flow's write is captured by its delta and a fork inherits its parent's requests. */
    rec = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(rec), "a document's SVG resource-document record could not be allocated");
    realm_value_set(ctx, g_slot, rec);
}

void svg_resource_document_free(JSRuntime *rt)
{
    DCHECK(g_rt != NULL, "the SVG resource documents were released in an agent that never declared them");
    DCHECK(g_rt == rt, "the SVG resource documents were released against a runtime other than their own");
    g_slot = JS_INVALID_CLASS_ID;
    g_rt = NULL;
}
