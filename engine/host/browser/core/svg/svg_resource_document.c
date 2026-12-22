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
#include "core/dom/node.h"
#include "core/dom/node_interface.h"
#include "core/fetch/fetch.h"
#include "core/fetch/headers.h"
#include "core/html/html_parse.h"
#include "core/loader/document_load.h"
#include "core/loader/document_load_decode.h"
#include "core/loader/document_load_type.h"
#include "core/loader/script_fetch.h"   /* Fetch §2.2.3 "Statuses"' ok status */
#include "core/mime/mime_type.h"
#include "core/rendering/visual_update.h"
#include "core/svg/svg_resource_document.h"
#include "quickjs-step.h"
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/reclaim.h"

/* A record entry is one of these words, or the parsed Document for a loaded resource. */
static const char *const STATE_WORD[SVG_RESOURCE_STATES] = { NULL, "loading", NULL, "error" };
/* The record's key prefix per referrer: two referrers make two requests with different modes. */
static const char *const FROM_WORD[SVG_RESOURCE_FROM_N] = { "use", "property" };

static JSClassID  g_slot = JS_INVALID_CLASS_ID;   /* the per-realm record: referrer and URL -> state */
static JSRuntime *g_rt;                           /* the runtime this was declared in */
static int        g_parse_stepid = -1;            /* the processResponse machine (srd_parse_def) */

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
    if (JS_IsObject(v)) {
        JS_FreeValue(ctx, v);
        return SVG_RESOURCE_LOADED;
    }
    s = JS_ToCString(ctx, v);
    CHECK(s != NULL, "svg: OOM reading a resource document's state");
    for (int i = SVG_RESOURCE_LOADING; i < SVG_RESOURCE_STATES; i++)
        if (STATE_WORD[i] != NULL && strcmp(s, STATE_WORD[i]) == 0) state = (SvgResourceState)i;
    DCHECKF(state != SVG_RESOURCE_NONE, "a resource document's state is `%s`, which this file never writes", s);
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, v);
    return state;
}

static void srd_set_state(JSContext *ctx, const char *key, SvgResourceState state)
{
    JSValue rec = srd_record(ctx);

    DCHECK(state == SVG_RESOURCE_LOADING || state == SVG_RESOURCE_ERROR,
           "a resource document was given a state word other than loading or error; a loaded one is its Document");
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

lxb_dom_document_t *svg_resource_document_get(JSContext *ctx, const char *url, SvgResourceReferrer from)
{
    char *key = srd_key(url, from);
    JSValue rec = srd_record(ctx), v = JS_GetPropertyStr(ctx, rec, key);
    lxb_dom_document_t *doc = NULL;

    if (JS_IsObject(v)) {
        doc = lxb_dom_interface_document(node_of(v));
        DCHECK(doc != NULL, "a loaded resource document's record entry is an object that is no Document");
    }
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, rec);
    free(key);
    return doc;
}

/* Whether a reply whose Content-Type essence is `essence` is parsed. §16.1.7.3 parses "a type that the user agent
   can parse to create a document object model". Chrome for Testing 155.0.8059.84 parses image/svg+xml, text/xml,
   application/xml and application/xhtml+xml, matched without case or parameters, and no other type: neither
   another `+xml` subtype nor a type it would sniff from a reply with no Content-Type (paint14-srv in the lane
   scratchpad). Each of the four is an XML MIME type, whose computed type is the supplied one (MIME Sniffing §7),
   so HTML §7.4.5's dispatch sends each to §7.5.3. */
static bool srd_parses(const char *essence)
{
    return strcmp(essence, "image/svg+xml") == 0 || strcmp(essence, "text/xml") == 0 ||
           strcmp(essence, "application/xml") == 0 || strcmp(essence, "application/xhtml+xml") == 0;
}

/* §16.1.7.2's processResponse and §16.1.7.3 for the request keyed by the closure's first datum, as a machine,
   because the parse is work of the reply's size, one rest unit per step (core/loader/document_load.h). The
   closure's second datum is the load-event delay the request raised. */
#define SRD_PARSE_STAGES(X) \
    X(SRD_RESPONSE, "SVG 2 §16.1.7.2 \"Fetching the document\"'s response (an error or an empty response body " \
                    "is an invalid reference), then §16.1.7.3 \"Processing the subresource document\"'s " \
                    "Document created and its parse opened in secure static mode") \
    X(SRD_PARSE,    "SVG 2 §16.1.7.3 \"Processing the subresource document\" (the fetched file parsed into a " \
                    "document object model, one rest unit per step)") \
    X(SRD_LOADED,   "SVG 2 §16.1.7.3 \"Processing the subresource document\" (the parsed document kept for " \
                    "§16.1.7.4's identification of the target element)")
enum { SRD_PARSE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SRD_PARSE_STEPS[] = { SRD_PARSE_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr     hdr;       /* first: the driver writes the def and the operand bounds through it */
    uint8_t       started;
    JSValue       doc;       /* the Document the reply parses into (owned), JS_UNDEFINED for none */
    DocumentLoad *load;      /* its §7.5.3 load while the parse stands (owned), NULL otherwise */
} SrdParse;

static void srd_parse_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    SrdParse *s = stp;

    /* A step state arrives zeroed, and a zeroed JSValue is not JS_UNDEFINED, so nothing is owned before the
       first step places the fields. */
    if (!s->started) return;
    v->val(ctx, &s->doc);
    if (s->load != NULL) v->tree(ctx, (void **)&s->load, NULL, 0, &document_load_step_ops);
}

/* SRD_RESPONSE's half after the status: false where the reply is an invalid reference. Otherwise creates the
   Document (a Document with no browsing context, so its scripts never run and it fetches nothing: §16.1.7.3's
   secure static mode) and opens its load through HTML §7.4.5's dispatch, as a shared parse because the load
   spans rest points a fork may stand between. */
static bool srd_open(JSContext *ctx, SrdParse *s, JSValueConst reply)
{
    HeaderList hl = { 0 };
    MimeType mt;
    JSValue body = fetch_reply_body(ctx, reply);
    size_t n = 0, text_n = 0;
    const uint8_t *bytes = fetch_body_bytes(ctx, body, &n);
    char *content_type, *essence = NULL, *url, *text;
    bool have_mime, ok;
    int encoding;
    lxb_html_document_t *dom;

    fetch_reply_header_list(ctx, reply, &hl);
    content_type = header_list_get(&hl, "content-type");
    have_mime = mime_type_extract(&mt, content_type);
    free(content_type);
    if (have_mime) essence = mime_type_essence(&mt);
    ok = n > 0 && essence != NULL && srd_parses(essence);
    if (ok) {
        DCHECK(document_load_type_of(&mt) == DOC_LOAD_XML,
               "a resource document type this file parses is not one HTML §7.4.5 sends to §7.5.3; the four are "
               "XML MIME types");
        /* HTML §13.2.3.2 by the component every Document built from a response calls; a resource document has
           no container document. */
        encoding = document_load_decode(&text, &text_n, &hl, bytes, n, -1);
        dom = dom_document_create();
        CHECK(dom != NULL, "svg: OOM creating a resource document");
        url = fetch_reply_url(ctx, reply);
        CHECK(url != NULL, "svg: a loaded resource document's reply carries no URL");
        s->doc = document_new(ctx, dom, url, DOCUMENT_IFACE_DOCUMENT, document_kind(/*is_xml*/true, essence));
        CHECK(!JS_IsException(s->doc), "svg: OOM wrapping a resource document");
        s->load = document_load_begin(dom, DOM_PARSE_ROOT_SHARED, HTML_SCRIPTING_DISABLED, &mt, encoding,
                                      (const lxb_char_t *)text, text_n);
        CHECK(s->load != NULL, "svg: HTML §7.4.5 refused a resource document's XML arm");
        free(text);   /* §7.5.3's build takes its own copy at its open */
        free(url);
    }
    free(essence);
    if (have_mime) mime_type_free(&mt);
    header_list_free(&hl);
    JS_FreeValue(ctx, body);
    return ok;
}

/* The record's entry for this request: the parsed Document, or `error` for an invalid reference. Then the
   load-event delay the request raised is lowered, and a loaded document asks its referencing document to render
   again, since a reference that was unresolved may now name a target. */
static void srd_settle(JSContext *ctx, SrdParse *s, bool loaded)
{
    JSValueConst keyv = JS_StepClosureData(&s->hdr, 0), delay = JS_StepClosureData(&s->hdr, 1);
    const char *key = JS_ToCString(ctx, keyv);
    JSValue rec;

    CHECK(key != NULL, "svg: OOM reading the key a resource document's reply answered");
    DCHECKF(srd_state_of_key(ctx, key) == SVG_RESOURCE_LOADING,
            "a reply for the resource document `%s` arrived for a request that is not loading; the fetch is issued "
            "once per document and writes `loading` before it parks", key);
    if (loaded) {
        DCHECK(JS_IsObject(s->doc), "a resource document settled as loaded with no Document");
        rec = srd_record(ctx);
        JS_SetPropertyStr(ctx, rec, key, JS_DupValue(ctx, s->doc));
        JS_FreeValue(ctx, rec);
        visual_update_document_changed(document_associated(ctx));
    } else {
        srd_set_state(ctx, key, SVG_RESOURCE_ERROR);
    }
    JS_FreeCString(ctx, key);
    if (!JS_IsNull(delay)) document_load_event_delay_lower(ctx, JS_DupValue(ctx, delay));
}

static int srd_parse_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    SrdParse *s = stp;
    JSValueConst reply = step_arg(&s->hdr, 0);

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    STEP_DISPATCH(SRD_PARSE_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(SRD_RESPONSE);
    s->started = 1;
    s->doc = JS_UNDEFINED;
    s->load = NULL;
    DCHECK(s->hdr.argc >= 1 && (JS_IsObject(reply) || JS_IsNull(reply)),
           "an SVG resource document's reply was delivered as something other than the host's reply record or "
           "null for a network error");
    /* A network error is the host's null; a status that is not an ok status is an error too. */
    if (JS_IsNull(reply) || !script_fetch_status_ok(fetch_reply_status(ctx, reply)) || !srd_open(ctx, s, reply)) {
        srd_settle(ctx, s, false);
        return JS_STEP_DONE;
    }
    s->hdr.stage = SRD_PARSE;
    return JS_STEP_YIELD;

    STEP_ARM(SRD_PARSE);
    if (!document_load_ended(s->load)) {
        document_load_step(s->load);
        return JS_STEP_YIELD;
    }
    s->hdr.stage = SRD_LOADED;

    STEP_ARM(SRD_LOADED);
    /* §7.5.3 defines no failure: an ill-formed file is a Document holding its inline report, in which §16.1.7.4
       finds no target. */
    CHECK(document_load_finish(s->load) == LXB_STATUS_OK, "svg: a resource document's parse failed to allocate");
    s->load = NULL;
    srd_settle(ctx, s, true);
    return JS_STEP_DONE;
}

static const JSTrampStepDef srd_parse_def = {
    sizeof(SrdParse), srd_parse_step, NULL, 0,
    .visit = srd_parse_visit,
    .algorithm = "SVG 2 §16.1.7.2's processResponse and §16.1.7.3 \"Processing the subresource document\"",
    .steps = SRD_PARSE_STEPS
};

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
    JSValue keyv, deliver, delay;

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
    delay = document_load_event_delay_raise(ctx, lxb_dom_interface_node(el));
    data[0] = keyv;
    data[1] = delay;
    DCHECK(g_parse_stepid >= 0, "an SVG resource document was fetched before its processResponse was registered");
    deliver = JS_NewStepClosure(ctx, g_parse_stepid, 1, 2, data);
    CHECK(!JS_IsException(deliver), "svg: OOM allocating a resource document's processResponse steps");
    JS_FreeValue(ctx, keyv);
    JS_FreeValue(ctx, delay);
    srd_set_state(ctx, key, SVG_RESOURCE_LOADING);
    req.method = "GET";
    req.url = abs;
    req.destination = "image";
    req.initiator_type = from == SVG_RESOURCE_FROM_USE ? "use" : "css";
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
    g_parse_stepid = JS_RegisterStepDef(g_rt, &srd_parse_def);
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
    g_parse_stepid = -1;
    g_rt = NULL;
}
