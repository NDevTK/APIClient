/* Fetch §5.6 Fetch methods' `fetch(input, init)`, the seam through which every component owes the host a
   request, Fetch §4.1 Main fetch's checks, and the reply record. See fetch.h.

   The member is a step machine, since its conversions run the page's code. It fetches nothing: the promise is
   pending, the request is parked on the flow that made it, and the flow goes on when the host delivers the
   reply (SECURITY.md). Every request that is reached is recorded as an endpoint, sent or not. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/concolic.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "solver/endpoint.h"
#include "solver/engine.h"     /* the provenance of the running path */
#include "solver/multipart_batch.h"
#include "solver/reply_bytes.h"
#include "core/agent_state.h"
#include "core/fetch/fetch.h"
#include "core/fetch/integrity_policy.h"
#include "core/fetch/mixed_content.h"
#include "core/fetch/scheme_fetch.h"
#include "core/file/blob.h"
#include "core/frame/location.h"
#include "core/dom/document.h"
#include "core/frame/window_proxy.h"
#include "core/fetch/headers.h"
#include "core/fetch/port_blocking.h"
#include "core/fetch/body.h"
#include "core/byte_reader.h"   /* Infra's parse JSON from bytes */
#include "core/fetch/response.h"
#include "core/events/event_target.h"   /* §8.1.4.7's listener at the global */
#include "core/fetch/reply_source.h"
#include "core/url/origin.h"           /* this agent's origin */
#include "core/streams/readable_stream.h"
#include "core/fetch/request.h"
#include "core/dom/abort.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "solver/reclaim.h"
#include "solver/reply_body.h"   /* a streamed reply's source and its parks */
#include <lexbor/core/base.h>   /* the engine's allocator */

static const FetchProvider *g_provider;
/* The body machine's step id, defined below its machine. */
static int g_body_stepid;

/* The base is the document base URL of the running realm (HTML §2.4.3). Without one only an absolute URL parses. */
bool fetch_parse_url(JSContext *ctx, UrlRecord *rec, const char *url, size_t len)
{
    const char *base_str = document_base_url(ctx);
    UrlRecord base;
    bool ok;

    if (!base_str)
        return url_parse(rec, url, len, NULL);
    url_record_init(&base);
    ok = url_parse(&base, base_str, strlen(base_str), NULL) && url_parse(rec, url, len, &base);
    url_record_free(&base);
    return ok;
}

void fetch_set_provider(const FetchProvider *p) { g_provider = p; }

/* In the standard's order. */
bool fetch_is_destination_type(const char *destination)
{
    static const char *const TYPES[] = {
        "", "audio", "audioworklet", "document", "embed", "font", "frame", "iframe", "image", "json",
        "manifest", "object", "paintworklet", "report", "script", "serviceworker", "sharedworker",
        "style", "text", "track", "video", "webidentity", "worker", "xslt"
    };
    size_t i;

    if (!destination) return false;
    for (i = 0; i < sizeof TYPES / sizeof *TYPES; i++)
        if (!strcmp(destination, TYPES[i])) return true;
    return false;
}

bool fetch_is_script_like(const char *destination)
{
    static const char *const SCRIPT_LIKE[] = {
        "audioworklet", "paintworklet", "script", "serviceworker", "sharedworker", "worker"
    };
    size_t i;

    if (!destination) return false;
    for (i = 0; i < sizeof SCRIPT_LIKE / sizeof *SCRIPT_LIKE; i++)
        if (!strcmp(destination, SCRIPT_LIKE[i])) return true;
    return false;
}

const char *fetch_credentials_token(FetchCredentialsMode m)
{
    switch (m) {
    case FETCH_CREDENTIALS_OMIT:        return "omit";
    case FETCH_CREDENTIALS_SAME_ORIGIN: return "same-origin";
    case FETCH_CREDENTIALS_INCLUDE:     return "include";
    case FETCH_CREDENTIALS_UNPLACED:    break;
    }
    /* Fatal in release too, where falling through would hand the zone an uninitialized word. */
    CHECK_FAIL("a request's credentials mode was spelled for the wire and is not one Fetch §2.2.5 \"Requests\" "
               "defines — the domain is `omit`, `same-origin` and `include`, and the zero is core/fetch/fetch.h's "
               "_UNPLACED, which is a producer that stated nothing rather than a request in a fourth state");
    return NULL;
}

FetchCredentialsMode fetch_credentials_of_token(const char *token)
{
    if (token) {
        if (!strcmp(token, "omit"))        return FETCH_CREDENTIALS_OMIT;
        if (!strcmp(token, "same-origin")) return FETCH_CREDENTIALS_SAME_ORIGIN;
        if (!strcmp(token, "include"))     return FETCH_CREDENTIALS_INCLUDE;
    }
    CHECK_FAIL("a request record's credentials mode is a word Fetch §2.2.5 \"Requests\" does not define — the "
               "only producer holding this field as TEXT is §5.4 \"Request class\"'s record, whose value came "
               "through Web IDL §3.2.18 Enumeration types' conversion of `RequestCredentials` and is therefore "
               "one of the three by the time the record is filled. An arrival here is this engine's own "
               "conversion having stopped, never a string a page reached this function with");
    return FETCH_CREDENTIALS_UNPLACED;
}

const char *fetch_address_token(FetchAddressClass a)
{
    switch (a) {
    case FETCH_ADDRESS_CONCRETE: return "concrete";
    case FETCH_ADDRESS_EXAMPLE:  return "example";
    case FETCH_ADDRESS_UNKNOWN:  return "unknown";
    case FETCH_ADDRESS_UNPLACED: break;
    }
    CHECK_FAIL("a request's address class was spelled and is none of core/fetch/fetch.h's three — the zero is a "
               "producer that stated nothing, and the trusted zone reads the word to refuse a URL that is no "
               "address");
}

const char *fetch_body_class_token(FetchBodyClass c)
{
    switch (c) {
    case FETCH_BODY_NONE:     return "none";
    case FETCH_BODY_CONCRETE: return "concrete";
    case FETCH_BODY_EXAMPLE:  return "example";
    case FETCH_BODY_UNKNOWN:  return "unknown";
    }
    CHECK_FAIL("fetch: a request body's class is outside FetchBodyClass — the trusted zone reads the word as "
               "the request's `body` signal");
}

const char *fetch_method_class_token(FetchMethodClass c)
{
    switch (c) {
    case FETCH_METHOD_CONCRETE: return "concrete";
    case FETCH_METHOD_EXAMPLE:  return "example";
    case FETCH_METHOD_UNKNOWN:  return "unknown";
    }
    CHECK_FAIL("fetch: a request method's class is outside FetchMethodClass — the trusted zone reads the word as "
               "a part of the request's `bytes` signal");
}

const char *fetch_mode_token(FetchMode m)
{
    switch (m) {
    case FETCH_MODE_SAME_ORIGIN:  return "same-origin";
    case FETCH_MODE_CORS:         return "cors";
    case FETCH_MODE_NO_CORS:      return "no-cors";
    case FETCH_MODE_NAVIGATE:     return "navigate";
    case FETCH_MODE_WEBSOCKET:    return "websocket";
    case FETCH_MODE_WEBTRANSPORT: return "webtransport";
    case FETCH_MODE_UNPLACED:     break;
    }
    CHECK_FAIL("a request's mode was spelled for the wire and is not one Fetch §2.2.5 \"Requests\" defines — "
               "the zero is core/fetch/fetch.h's _UNPLACED, a producer that stated nothing, and both park doors "
               "refuse it before a request can reach this spelling");
    return NULL;
}

const char *fetch_referrer_policy_static(const char *p)
{
    static const char *const POLICIES[] = {
        "", "no-referrer", "no-referrer-when-downgrade", "same-origin", "origin", "strict-origin",
        "origin-when-cross-origin", "strict-origin-when-cross-origin", "unsafe-url"
    };
    size_t i;

    if (!p) return NULL;
    for (i = 0; i < sizeof POLICIES / sizeof *POLICIES; i++)
        if (!strcmp(p, POLICIES[i])) return POLICIES[i];
    return NULL;
}

bool fetch_is_referrer_policy(const char *p) { return fetch_referrer_policy_static(p) != NULL; }

char *fetch_referrer_policy_of_response(const HeaderList *headers)
{
    char *value = header_list_get(headers, "referrer-policy");
    const char *policy = "";
    char *out, *p, *tok;
    bool ok = true;

    if (value) {
        /* The header's value is a list of policy-tokens and extension-tokens (Referrer Policy §4.1). A member
           outside that grammar makes the extraction fail, which leaves no tokens. The last one that is a known
           policy wins. */
        for (p = value; ok && (tok = strsep(&p, ",")) != NULL; ) {
            size_t n;
            while (*tok == ' ' || *tok == '\t') tok++;
            n = strlen(tok);
            while (n && (tok[n - 1] == ' ' || tok[n - 1] == '\t')) tok[--n] = 0;
            if (!n) continue;
            if (strspn(tok, "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-") != n) { ok = false; break; }
        }
        free(value);
        value = ok ? header_list_get(headers, "referrer-policy") : NULL;
        for (p = value; value && (tok = strsep(&p, ",")) != NULL; ) {
            size_t n;
            while (*tok == ' ' || *tok == '\t') tok++;
            n = strlen(tok);
            while (n && (tok[n - 1] == ' ' || tok[n - 1] == '\t')) tok[--n] = 0;
            if (n && fetch_is_referrer_policy(tok)) policy = tok;
        }
    }
    out = reclaim_strdup(policy);
    free(value);
    CHECK(out != NULL, "fetch: OOM spelling a response's referrer policy");
    return out;
}

char *fetch_referrer_for_wire(JSContext *ctx, const char *referrer)
{
    char *out;

    DCHECK(referrer != NULL && *referrer,
           "a request reached the wire with no Fetch §2.2.5 referrer — its initial value is \"client\", so a "
           "NULL or empty one is a producer that did not state the field");
    if (!strcmp(referrer, "client")) {
        out = document_referrer_source(ctx);
        if (out) return out;
        referrer = "no-referrer";
    }
    out = reclaim_strdup(referrer);
    CHECK(out != NULL, "fetch: OOM spelling a referrer");
    return out;
}

const char *fetch_referrer_policy_for_wire(JSContext *ctx, const char *policy)
{
    DCHECK(fetch_is_referrer_policy(policy),
           "a request reached the wire with a referrer policy Referrer Policy §3 does not define — every "
           "producer states an element attribute's keyword, a RequestInit enumeration value, or the empty "
           "string, so anything else is a producer that did not state the field");
    return *policy ? policy : policy_container_referrer_policy(document_policy(ctx));
}

FetchMode fetch_mode_of_token(const char *token)
{
    if (token) {
        if (!strcmp(token, "same-origin")) return FETCH_MODE_SAME_ORIGIN;
        if (!strcmp(token, "cors"))        return FETCH_MODE_CORS;
        if (!strcmp(token, "no-cors"))     return FETCH_MODE_NO_CORS;
        if (!strcmp(token, "navigate"))    return FETCH_MODE_NAVIGATE;
        if (!strcmp(token, "websocket"))   return FETCH_MODE_WEBSOCKET;
        if (!strcmp(token, "webtransport")) return FETCH_MODE_WEBTRANSPORT;
    }
    CHECK_FAIL("a request record's MODE is a word Fetch §2.2.5 \"Requests\" does not define — the only "
               "producer holding this field as TEXT is §5.4 \"Request class\"'s record, whose value came "
               "through Web IDL §3.2.18 Enumeration types' conversion of `RequestMode` and is therefore one "
               "of the six by the time the record is filled. An arrival here is this engine's own conversion "
               "having stopped, never a string a page reached this function with");
    return FETCH_MODE_UNPLACED;
}

char *fetch_main_upgrade(JSContext *ctx, const char *url, const char *destination, const char *initiator)
{
    DCHECK(url != NULL, "§4.1 step 6 was asked about a request with no address — every caller resolved one "
                        "before it built the request this step is about");
    DCHECK(destination != NULL,
           "§4.1 step 6 was asked about a request stating no DESTINATION — Mixed Content §4.1's step 1.4 "
           "is a "
           "membership test over it and decides this step's whole answer, so a request without one would be "
           "compared against a pointer nobody wrote");
    /* Step 5, Upgrade Insecure Requests' own. */
    if (document_upgrades_insecure_requests(ctx)) {
        char *up = insecure_request_upgrade_url(url);

        if (up) return up;
    }
    return mixed_content_upgrade_url(ctx, url, destination, initiator);
}

void fetch_main_report_csp(JSContext *ctx, const char *url, const char *destination,
                           CspRequestMetadata metadata)
{
    UrlRecord rec;

    DCHECK(url != NULL && destination != NULL,
           "§4.1 step 4 was asked about a request with no address or no destination — CSP §6.8.1 switches on "
           "the destination, and every caller resolved the address before building the request");
    url_record_init(&rec);
    /* The reporter is the client's global, as at step 7. */
    if (url_parse(&rec, url, strlen(url), NULL))
        policy_report_violations_for_request(csp_reporter(ctx), document_policy(ctx), &rec, destination,
                                             metadata, /*redirect count*/ 0);
    url_record_free(&rec);
}

/* CSP §4.1.2 alone, over a serialized address. */
static bool fetch_policy_blocked(JSContext *ctx, const char *url, const char *destination, CspRequestMetadata metadata)
{
    UrlRecord rec;
    bool blocked;

    url_record_init(&rec);
    blocked = url_parse(&rec, url, strlen(url), NULL) &&
              policy_should_block_request(csp_reporter(ctx), document_policy(ctx), &rec, destination, metadata,
                                          /*redirect count*/ 0) == CSP_REQUEST_BLOCKED;
    url_record_free(&rec);
    return blocked;
}

int fetch_main_blocked(JSContext *ctx, const char *url, const char *destination,
                       CspRequestMetadata metadata, FetchMode mode)
{
    UrlRecord rec;
    int blocked;
    bool has_parent = false;

    DCHECK(url != NULL, "§4.1 step 7 was asked about a request with no address — every caller resolved one "
                        "before it built the request, and there is no URL for §6.7.2's relations to read");
    DCHECK(destination != NULL,
           "§4.1 step 7 was asked about a request stating no DESTINATION — CSP §6.8.1 \"Get the effective "
           "directive for request\" switches on it, so a request without one would be governed by whichever "
           "directive that switch's trailing row names rather than by the one its algorithm creates it for");
    DCHECK(mode != FETCH_MODE_UNPLACED,
           "§4.1 step 7 was asked about a request stating no MODE — Fetch §2.2.5 \"Requests\" gives every "
           "request one, and the fourth disjunct's early-allow arm is a conjunction with it, so an unstated "
           "mode is not a missing detail: it flips that arm and refuses a request carrying integrity metadata "
           "that a browser loads. State the mode the algorithm creating this request names (HTML §2.5.1's "
           "create a potential-CORS request answers it from the element's `crossorigin` state)");
    /* Mixed Content §4.4 step 1.4 reads the parent navigable of a "document" request only, and no worker makes one. */
    if (!strcmp(destination, "document")) {
        DCHECK(!realm_global_is_worker(ctx),
               "a worker client stated a `document` destination — no algorithm a worker runs creates a "
               "navigation request, and Mixed Content §4.4 step 1.4's target browsing context is a navigable's");
        has_parent = !window_proxy_is_top_level(document_window_proxy(ctx));
    }
    url_record_init(&rec);
    /* A URL that does not parse is not blocked: the caller's algorithm answers for it. */
    blocked = url_parse(&rec, url, strlen(url), NULL) &&
              (fetch_block_bad_port(&rec) == FETCH_PORT_BLOCKED ||
               mixed_content_should_block_fetching(ctx, &rec, destination, has_parent) ||
               /* A socket's policy was asked of the socket's own URL (core/websockets/web_socket.c). */
               (mode != FETCH_MODE_WEBSOCKET &&
                policy_should_block_request(csp_reporter(ctx), document_policy(ctx), &rec, destination,
                                            metadata, /*redirect count*/ 0) == CSP_REQUEST_BLOCKED) ||
               integrity_policy_should_block_request(
                   ctx, policy_container_integrity_policy(document_policy(ctx)), &rec, destination,
                   metadata.integrity, metadata.integrity_len, metadata.integrity_unknown,
                   mode) == INTEGRITY_POLICY_BLOCKED);
    url_record_free(&rec);
    return blocked;
}

void fetch_cancel(JSContext *ctx, JSValueConst deliver)
{
    DCHECK(g_provider != NULL && g_provider->cancel != NULL,
           "a fetch was aborted with no host cancel edge installed — the host would go on sending a request no "
           "flow is owed; every FetchProvider states `cancel` beside `owe`");
    DCHECK(JS_IsFunction(ctx, deliver), "a fetch was aborted naming no delivery closure — the closure is the "
                                        "park's identity on the flow's register");
    g_provider->cancel(ctx, deliver);
}

void fetch_owe(JSContext *ctx, JSValueConst deliver, const FetchRequest *req)
{
    DCHECK(g_provider != NULL && g_provider->owe != NULL,
           "a browser component owed a request with no host network provider installed — the reply would be "
           "owed to nobody and the flow that issued it could never finish");
    DCHECK(req != NULL && req->url != NULL && *req->url,
           "a request was owed to the host with no address — the reply seam is keyed on (method, url), so a "
           "request with neither names nothing the host can be asked for");
    DCHECK(req->address != FETCH_ADDRESS_UNPLACED,
           "a request was owed to the host without stating whether its URL is bytes it may be sent to — the "
           "producer holds the address value and is the only one that knows (core/fetch/fetch.h's "
           "FetchAddressClass)");
    DCHECK(req->method != NULL && *req->method,
           "a request was owed to the host without stating its METHOD — Fetch §2.2.5 \"Requests\" gives every "
           "request one (`GET` unless stated otherwise), so a component that reached this seam unnamed "
           "dropped a field rather than made a request that lacks it");
    /* Asserted here, where the component that built the request is still on the stack. */
    DCHECK(fetch_is_destination_type(req->destination),
           "a request was owed to the host stating a DESTINATION that is not one Fetch §2.2.5 Requests "
           "enumerates — §2.2.5 gives every request one (\"unless stated otherwise it is the empty string\") "
           "and the CORB class is read off it. State the destination the algorithm creating this request "
           "names (`image` at §4.8.4.3.5, `script` at §8.1.4.2, the empty string at §5.6's fetch()), and if "
           "you hold an `as`-attribute keyword run Fetch §2.2.7 Miscellaneous' translate a potential "
           "destination over it first — `fetch` is a POTENTIAL destination and not a destination");
    DCHECK(req->mode != FETCH_MODE_UNPLACED,
           "a request was owed to the host without stating its MODE — Fetch §2.2.5 \"Requests\" gives every "
           "request one, and §4.1 step 7's Integrity Policy check reads it in a conjunction with the "
           "request's integrity metadata, so a request that does not say does not merely lose a detail: it "
           "takes the arm that REFUSES a `<script src integrity crossorigin>` a browser loads, with nothing "
           "downstream to crash. State the mode the algorithm creating this request names (HTML §2.5.1's "
           "create a potential-CORS request answers it from the element's `crossorigin` state — "
           "core/html/cors_settings_attribute.h; XHR states `cors`; §5.4's constructor `cors` for a request "
           "built from a string)");
    DCHECK(req->credentials != FETCH_CREDENTIALS_UNPLACED,
           "a request was owed to the host stating no CREDENTIALS MODE — Fetch §2.2.5 \"Requests\" gives every "
           "request one (\"unless stated otherwise, it is `same-origin`\") and the trusted zone decides the "
           "credential question from it, so a component that reaches this seam without one is not making a "
           "request that lacks the field, it is making one whose cookies are decided by silence. State the "
           "mode the algorithm creating this request names — core/html/cors_settings_attribute.h holds HTML "
           "§2.5.1's and §2.5.4's two answers over the element's `crossorigin` state, and they differ");
    /* §4.3 Scheme fetch first. It has no captured blob URL entry, which only a Request has. */
    if (scheme_fetch_answer(ctx, deliver, req, JS_UNDEFINED))
        return;
    g_provider->owe(ctx, deliver, JS_UNDEFINED, req);
}

static int    g_fetch_stepid = -1;
static JSRuntime *g_fetch_rt;   /* the runtime that §5.6's step definitions are registered in */

typedef struct JSFetchState JSFetchState;
struct JSFetchState {
    /* §5.4 steps 5 and 6's URL as the page's own value, which the endpoint surface reports. It may be an unknown. */
    JSValue   url;
    /* §5.4 step 5's parsed URL, serialized: the request's URL from then on, whatever page code does to the
       document base URL. JS_UNDEFINED for a Request input, and for an unknown whose example did not ground it. */
    JSValue   req_url;
    JSValue   input;    /* kept for a Request's captured blob URL entry */
    /* §5.4 steps 10 to 27's record (request.h). request_record_visit declares its fields, so `release` must not
       free them. */
    RequestRecord rec;
    RequestInitForks init_forks;   /* the forks that request_init_apply has answered, over this stage's re-entries */
    /* §5.2's extracted body. body_state_visit declares it, so `release` must not free it. */
    BodyState body;
    /* The type that §5.2 returns beside the body. JS_UNDEFINED for a body that has none. */
    JSValue   body_mime;
    /* The first stage has filled the slots. A zeroed state's JSValue is the integer 0, so no slot can be asked. */
    uint8_t   captured;
    /* Whether §5.4 step 5 parses the unknown input's example: 0 in the world where the input is another value. */
    uint8_t   ground;
    /* For the endpoint edge census, which `release` feeds: whether the state offered the surface an address, and
       the stage it stands at, since `release` is given the state alone. Both are copied to each arm of a fork. */
    uint8_t   offered;
    /* as wide as JSStepHdr's stage */
    uint16_t  stage_at;
    HeadersFill fill;   /* parks at each key */
    /* §5.4's header list, as header pairs (core/fetch/headers.h), which can hold unknown values. */
    JSValue hdrs;
};

/* Everything the state owns. The teardown releases each, and a fork takes a second reference. */
static void js_fetch_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSFetchState *s = st;
    v->val(ctx, &s->url);
    v->val(ctx, &s->req_url);
    v->val(ctx, &s->input);
    v->val(ctx, &s->body_mime);
    request_record_visit(ctx, &s->rec, v);
    body_state_visit(ctx, &s->body, v);
    headers_fill_visit(ctx, &s->fill, v);
    v->val(ctx, &s->hdrs);
}

/* Only the census: the driver releases every slot that `visit` declares, and core/idl_args.c asserts that none
   moved here. */
static void js_fetch_release(JSContext *ctx, void *st)
{
    JSFetchState *s = st;
    /* A state torn down before its first stage ran belongs to the argument conversion. */
    if (s->captured) endpoint_fetch_edge_freed(s->stage_at, s->offered);
}

/* The delivery of a reply to `fetch()`: a closure over the promise's two resolving functions and the call's
   record. It makes a Response of the reply record, or a TypeError of a network error, and settles the promise.

   It is a step machine, because resolving with a Response reads its `then`, which the page can define on
   Object.prototype. That code runs on a flow base, where it can suspend. */
enum { FETCH_DELIVER_RESOLVE = 0, FETCH_DELIVER_REJECT, FETCH_DELIVER_RECORD };

/* The call's record: `aborted` is §5.6's locallyAborted, `response` its responseObject or null, and
   `controller` the delivery closure that the host was owed the request with, or null for a request that never
   reached the host. No page can reach it. */
static JSValue fetch_call_record_new(JSContext *ctx)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(rec), "fetch: OOM minting a fetch() call's record");
    JS_DefinePropertyValueStr(ctx, rec, "aborted", JS_FALSE, JS_PROP_WRITABLE);
    JS_DefinePropertyValueStr(ctx, rec, "response", JS_NULL, JS_PROP_WRITABLE);
    JS_DefinePropertyValueStr(ctx, rec, "controller", JS_NULL, JS_PROP_WRITABLE);
    return rec;
}

static bool fetch_call_aborted(JSContext *ctx, JSValueConst rec)
{
    JSValue v = JS_GetPropertyStr(ctx, rec, "aborted");

    DCHECK(JS_IsBool(v), "a fetch() call's record has no boolean `aborted` — fetch_call_record_new defines it");
    return JS_ToBool(ctx, v);
}

#define FETCH_DELIVER_STAGES(X) \
    X(FETCH_DELIVER_BUILD, "Fetch §5.6 fetch(input, init) step 12's processResponse steps 3-4 (a network " \
                           "error's TypeError, or the Response object for the reply)") \
    X(FETCH_DELIVER_SETTLE, "Fetch §5.6 fetch(input, init) step 12's processResponse step 3 or 5 (reject p " \
                            "with the TypeError, or resolve p with responseObject)")
enum { FETCH_DELIVER_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const js_fetch_deliver_steps[] = { FETCH_DELIVER_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;      /* must be first */
    uint8_t   cphase;   /* held across a suspension */
    uint8_t   reject;   /* settle with the reject function */
    JSValue   value;    /* the Response or the TypeError (owned) */
    JSValue   cb[3];    /* this, the resolving function, the value */
} JSFetchDeliverState;

static void js_fetch_deliver_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSFetchDeliverState *s = st;
    int k;
    v->val(ctx, &s->value);
    for (k = 0; k < 3; k++) v->val(ctx, &s->cb[k]);
}

static int js_fetch_deliver_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSFetchDeliverState *s = st;
    JSValue settled;
    int r;

    if (s->hdr.stage == FETCH_DELIVER_BUILD) {
        JSValueConst body_v = s->hdr.argc > 0 ? s->hdr.argv[0] : JS_UNDEFINED;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* processResponse step 1. The abort steps have already rejected the promise. */
        if (fetch_call_aborted(ctx, JS_StepClosureData(&s->hdr, FETCH_DELIVER_RECORD))) {
            s->value = JS_UNDEFINED;
            return JS_STEP_DONE;
        }
        if (JS_IsNull(body_v)) {
            /* The message every browser gives. */
            JS_ThrowTypeError(ctx, "Failed to fetch");
            s->value = JS_GetException(ctx);
            s->reject = 1;
        } else if (reply_body_streamed(ctx, body_v)) {
            /* The head came before its body. The Response is built over an empty stream, which Fetch §4.7's
               fetch tasks feed through the body delivery parked on the reply's source. */
            JSValue ul_v = JS_GetPropertyStr(ctx, body_v, "urlList");
            char *stx = fetch_reply_status_text(ctx, body_v);
            int status = fetch_reply_status(ctx, body_v);
            HeaderList hl = { 0 };
            JSValue stream, data[1], body_deliver;

            DCHECK(JS_IsArray(ul_v) && stx != NULL,
                   "a streamed head carries no URL list or status message — the zone states both on every head");
            DCHECK(fetch_reply_type(ctx, body_v) != FETCH_REPLY_OPAQUE,
                   "an opaque response was streamed — nothing may read its body, so the zone reads none");
            fetch_reply_header_list(ctx, body_v, &hl);
            stream = readable_stream_host_new(ctx);
            s->value = JS_IsException(stream) ? JS_EXCEPTION
                     : response_new_streamed(ctx, ul_v, status, stx, hl.n ? &hl : NULL, stream,
                                             fetch_reply_type(ctx, body_v) == FETCH_REPLY_CORS);
            header_list_free(&hl);
            free(stx);
            JS_FreeValue(ctx, ul_v);
            if (JS_IsException(s->value)) { JS_FreeValue(ctx, stream); return JS_STEP_ABRUPT; }
            data[0] = stream;
            DCHECK(g_body_stepid >= 0, "a streamed head was delivered before the body machine was declared");
            body_deliver = JS_NewStepClosure(ctx, g_body_stepid, 1, 1, data);
            JS_FreeValue(ctx, stream);
            if (JS_IsException(body_deliver)) return JS_STEP_ABRUPT;
            reply_body_park(ctx, body_v, body_deliver, 0, document_environment_doc(ctx));
            JS_FreeValue(ctx, body_deliver);
        } else if (fetch_reply_type(ctx, body_v) == FETCH_REPLY_OPAQUE) {
            /* An opaque filtered response is built from the type alone, so bytes on the record would not reach
               the page. */
            s->value = response_new_opaque(ctx);
            if (JS_IsException(s->value)) return JS_STEP_ABRUPT;
        } else {
            /* §2.2.6's URL list, which only the host can state. */
            JSValue ul_v = JS_GetPropertyStr(ctx, body_v, "urlList");
            JSValue bd_v = JS_GetPropertyStr(ctx, body_v, "body");
            char *stx = fetch_reply_status_text(ctx, body_v);
            size_t body_len = 0;
            const uint8_t *body = fetch_body_bytes(ctx, bd_v, &body_len);
            HeaderList hl = { 0 };
            int status = fetch_reply_status(ctx, body_v);
            fetch_reply_header_list(ctx, body_v, &hl);
            DCHECK(JS_IsArray(ul_v),
                   "the host delivered a reply carrying no `urlList` — §2.2.6's URL list is what `url` and "
                   "`redirected` are, and the host is the only zone that performed the fetch that grew it");
            DCHECK(stx != NULL,
                   "the reply delivery read a NULL status message off a record that is not a network error — "
                   "fetch_reply_status_text answers NULL for the JSON `null` alone, and this arm already "
                   "tested for that, so the two disagree about which reply has no response at all");
            {
                /* The body of a reply that no server sent. */
                JSValue ub = fetch_reply_unknown_body(ctx, body_v);
                int cors = fetch_reply_type(ctx, body_v) == FETCH_REPLY_CORS;

                s->value = concolic_is(ub)
                               ? response_new_unknown(ctx, ul_v, status, stx, hl.n ? &hl : NULL, ub, cors)
                               : response_new(ctx, ul_v, status, stx, hl.n ? &hl : NULL, (const char *)body,
                                              body_len, cors);
                if (!JS_IsException(s->value) && fetch_reply_attacker_served_is(ctx, body_v))
                    response_mark_attacker_served(s->value);
                JS_FreeValue(ctx, ub);
            }
            header_list_free(&hl);
            free(stx);
            JS_FreeValue(ctx, ul_v);
            JS_FreeValue(ctx, bd_v);
            if (JS_IsException(s->value)) return JS_STEP_ABRUPT;
        }
        if (!s->reject)
            JS_SetPropertyStr(ctx, (JSValue)JS_StepClosureData(&s->hdr, FETCH_DELIVER_RECORD), "response",
                              JS_DupValue(ctx, s->value));
        STEP_GOTO(s->hdr.stage, FETCH_DELIVER_SETTLE, &s->cphase, NULL);
    }

    DCHECK(s->hdr.stage == FETCH_DELIVER_SETTLE,
           "the fetch delivery was re-entered at a stage §5.6 step 12's processResponse does not have");
    r = step_call_run(ctx, &s->cphase, STEP_CB(s->cb),
                      JS_StepClosureData(&s->hdr, s->reject ? FETCH_DELIVER_REJECT : FETCH_DELIVER_RESOLVE),
                      JS_UNDEFINED, 1, (JSValueConst *)&s->value, cb_result, &settled, out_cb, out_argc);
    if (r > 0) return r;          /* parked in the settle */
    JS_FreeValue(ctx, settled);
    return JS_STEP_DONE;
}

static const JSTrampStepDef js_fetch_deliver_def = {
    /* no completion: a resolving function's result is not observable */
    sizeof(JSFetchDeliverState), js_fetch_deliver_step, NULL, 0,
    .visit = js_fetch_deliver_visit,
    .algorithm = "Fetch §5.6 fetch(input, init) step 12's processResponse",
    .steps = js_fetch_deliver_steps
};
static int g_deliver_stepid = -1;

bool fetch_is_delivery(JSContext *ctx, JSValueConst deliver)
{
    DCHECK(g_deliver_stepid >= 0, "a parked delivery was asked about before fetch()'s machine was declared");
    return JS_IsStepClosureOf(ctx, deliver, g_deliver_stepid);
}

/* Both resolving functions name one promise. The Response and the TypeError are made in the closure's realm. */
bool fetch_delivery_runs_page_code(JSContext *ctx, JSValueConst deliver, bool can_fulfil, bool can_reject)
{
    JSContext *realm;
    JSValue global;
    bool runs;

    DCHECK(fetch_is_delivery(ctx, deliver), "fetch()'s promise was asked of a delivery that is not fetch()'s");
    DCHECK(can_fulfil || can_reject, "a fetch() delivery was asked about with neither settle possible — the "
                                     "register's answer is a response, a network error, or still owed");
    if (fetch_call_aborted(ctx, JS_StepClosureDataOf(ctx, deliver, g_deliver_stepid, FETCH_DELIVER_RECORD)))
        return false;
    if (JS_ResolvingFunctionHasReaction(ctx, JS_StepClosureDataOf(ctx, deliver, g_deliver_stepid,
                                                                  FETCH_DELIVER_RESOLVE)))
        return true;
    realm = JS_GetFunctionRealm(ctx, deliver);
    CHECK(realm != NULL, "a fetch() delivery closure has no realm");
    if (can_fulfil && response_then_runs_page_code(realm)) return true;
    if (!can_reject) return false;
    global = JS_GetGlobalObject(realm);
    runs = event_target_has_listener_for(realm, global, "unhandledrejection", /*capture_only*/ false);
    JS_FreeValue(realm, global);
    return runs;
}

/* Feeds one piece of a streamed body into its stream (Fetch §4.7 HTTP-network fetch's fetch task): enqueue,
   close, or error with a TypeError. The closure holds the stream. The argument is a piece from
   solver/reply_body.h, or JS_NULL for the failure arm of a declined request. A stream that the page cancelled
   or aborted takes no piece. */

/* Named residual. Not covered: a body that every flow has stopped reading is not cancelled at the trusted zone.
   Next diff builds: a terminate notice naming the stream once no park on its source is left. Absence shows as:
   a send in the zone that outlives every reader of its body. */
#define FETCH_BODY_STAGES(X) \
    X(FETCH_BODY_PIECE, "Fetch §4.7 HTTP-network fetch's fetch task (enqueue a piece into the response " \
                        "body's stream, close it, or error it with a TypeError)")
enum { FETCH_BODY_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const js_fetch_body_steps[] = { FETCH_BODY_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;      /* must be first */
    uint8_t   cphase;   /* held across a suspension */
    uint8_t   began;    /* the op and its argument are chosen */
    uint8_t   op;
    JSValue   arg;      /* the chunk or the TypeError (owned) */
    JSValue   cb[3];    /* this, the function, the argument */
} JSFetchBodyState;

static void js_fetch_body_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSFetchBodyState *s = st;
    int k;
    v->val(ctx, &s->arg);
    for (k = 0; k < 3; k++) v->val(ctx, &s->cb[k]);
}

static int js_fetch_body_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSFetchBodyState *s = st;
    JSValueConst stream = JS_StepClosureData(&s->hdr, 0);
    JSValue op_fn, out;
    int r;

    if (!s->began) {
        JSValueConst piece = s->hdr.argc > 0 ? s->hdr.argv[0] : JS_UNDEFINED;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->began = 1;
        s->arg = JS_UNDEFINED;
        if (!readable_ctrl_can_close_or_enqueue(ctx, readable_stream_controller(stream))) return JS_STEP_DONE;
        s->op = JS_IsNull(piece) ? REPLY_BODY_ERROR : (uint8_t)reply_body_piece_op(ctx, piece);
        if (s->op == REPLY_BODY_ENQUEUE) {
            JSValue ab = JS_GetPropertyStr(ctx, piece, "bytes");
            size_t n = 0;
            const uint8_t *b = fetch_body_bytes(ctx, ab, &n);

            /* The flow's own copy, since the page may write into it. */
            s->arg = JS_NewUint8ArrayCopy(ctx, b, n);
            JS_FreeValue(ctx, ab);
            if (JS_IsException(s->arg)) { s->arg = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        } else if (s->op == REPLY_BODY_ERROR) {
            JS_ThrowTypeError(ctx, "network error");
            s->arg = JS_GetException(ctx);
        }
    }
    DCHECK(s->hdr.stage == FETCH_BODY_PIECE, "a body piece's delivery was re-entered at a stage it does not have");
    op_fn = readable_stream_ctrl_op(ctx, s->op == REPLY_BODY_ENQUEUE ? RS_CTRL_ENQUEUE
                                       : s->op == REPLY_BODY_CLOSE ? RS_CTRL_CLOSE : RS_CTRL_ERROR);
    r = step_call_run(ctx, &s->cphase, STEP_CB(s->cb), op_fn, readable_stream_controller(stream),
                      s->op == REPLY_BODY_CLOSE ? 0 : 1, (JSValueConst *)&s->arg, cb_result, &out, out_cb,
                      out_argc);
    JS_FreeValue(ctx, op_fn);
    if (r > 0) return r;
    if (JS_IsException(out)) return JS_STEP_ABRUPT;
    JS_FreeValue(ctx, out);
    return JS_STEP_DONE;
}

static const JSTrampStepDef js_fetch_body_def = {
    /* no completion: nothing reads the task's result */
    sizeof(JSFetchBodyState), js_fetch_body_step, NULL, 0,
    .visit = js_fetch_body_visit,
    .algorithm = "Fetch §4.7 HTTP-network fetch's fetch task over a response body's stream",
    .steps = js_fetch_body_steps
};
static int g_body_stepid = -1;

bool fetch_is_body_delivery(JSContext *ctx, JSValueConst deliver)
{
    DCHECK(g_body_stepid >= 0, "a body delivery was asked about before its machine was declared");
    return JS_IsStepClosureOf(ctx, deliver, g_body_stepid);
}

bool fetch_body_delivery_open(JSContext *ctx, JSValueConst deliver)
{
    JSValueConst stream = JS_StepClosureDataOf(ctx, deliver, g_body_stepid, 0);

    return readable_ctrl_can_close_or_enqueue(ctx, readable_stream_controller(stream));
}

/* Fetch §5.6 step 11's abort steps, added to requestObject's signal: abort the controller, reject the promise,
   and error a response body that is still readable. The body of the request is not cancelled, since no page
   holds its stream. A send that the zone was handed goes on there. */
enum { FETCH_ABORT_REJECT_FN = 0, FETCH_ABORT_RECORD, FETCH_ABORT_SIGNAL };
#define FETCH_ABORT_STAGES(X) \
    X(FETCH_ABORT_REJECT, "Fetch §5.6 fetch(input, init) step 11's abort steps (set locallyAborted; abort a " \
                          "fetch() call: reject p with the signal's abort reason)") \
    X(FETCH_ABORT_BODY, "Fetch §5.6 abort a fetch() call (error responseObject's body with the reason, as it " \
                        "is readable)")
enum { FETCH_ABORT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const js_fetch_abort_steps[] = { FETCH_ABORT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;      /* must be first */
    uint8_t   cphase;   /* held across a suspension */
    JSValue   reason;   /* the signal's abort reason (owned) */
    JSValue   stream;   /* the response body's stream, while it is errored (owned) */
    JSValue   cb[3];    /* this, the function, the argument */
} JSFetchAbortState;

static void js_fetch_abort_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSFetchAbortState *s = st;
    int k;
    v->val(ctx, &s->reason);
    v->val(ctx, &s->stream);
    for (k = 0; k < 3; k++) v->val(ctx, &s->cb[k]);
}

static int js_fetch_abort_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSFetchAbortState *s = st;
    JSValueConst rec = JS_StepClosureData(&s->hdr, FETCH_ABORT_RECORD);
    JSValue out;
    int r;

    if (s->hdr.stage == FETCH_ABORT_REJECT) {
        if (s->cphase == 0) {
            JSValue controller = JS_GetPropertyStr(ctx, rec, "controller");

            s->reason = abort_signal_reason(ctx, JS_StepClosureData(&s->hdr, FETCH_ABORT_SIGNAL));
            s->stream = JS_UNDEFINED;
            JS_SetPropertyStr(ctx, (JSValue)rec, "aborted", JS_TRUE);
            if (!JS_IsNull(controller)) fetch_cancel(ctx, controller);
            JS_FreeValue(ctx, controller);
        }
        r = step_call_run(ctx, &s->cphase, STEP_CB(s->cb), JS_StepClosureData(&s->hdr, FETCH_ABORT_REJECT_FN),
                          JS_UNDEFINED, 1, (JSValueConst *)&s->reason, cb_result, &out, out_cb, out_argc);
        if (r > 0) return r;
        cb_result = JS_UNDEFINED;
        if (JS_IsException(out)) return JS_STEP_ABRUPT;
        JS_FreeValue(ctx, out);
        {
            JSValue response = JS_GetPropertyStr(ctx, rec, "response");

            if (JS_IsNull(response)) return JS_STEP_DONE;
            s->stream = body_readable_stream(ctx, response);
            JS_FreeValue(ctx, response);
        }
        if (JS_IsException(s->stream)) { s->stream = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        if (JS_IsUndefined(s->stream)) return JS_STEP_DONE;
        STEP_GOTO(s->hdr.stage, FETCH_ABORT_BODY, &s->cphase, NULL);
    }
    DCHECK(s->hdr.stage == FETCH_ABORT_BODY, "fetch()'s abort steps were re-entered at a stage they do not have");
    {
        JSValue op = readable_stream_ctrl_op(ctx, RS_CTRL_ERROR);

        r = step_call_run(ctx, &s->cphase, STEP_CB(s->cb), op, readable_stream_controller(s->stream), 1,
                          (JSValueConst *)&s->reason, cb_result, &out, out_cb, out_argc);
        JS_FreeValue(ctx, op);
    }
    if (r > 0) return r;
    if (JS_IsException(out)) return JS_STEP_ABRUPT;
    JS_FreeValue(ctx, out);
    return JS_STEP_DONE;
}

static const JSTrampStepDef js_fetch_abort_def = {
    /* no completion: nothing reads an abort algorithm's result */
    sizeof(JSFetchAbortState), js_fetch_abort_step, NULL, 0,
    .visit = js_fetch_abort_visit,
    .algorithm = "Fetch §5.6 fetch(input, init) step 11's abort steps",
    .steps = js_fetch_abort_steps
};
static int g_abort_stepid = -1;

void fetch_reply_header_list(JSContext *ctx, JSValueConst reply, HeaderList *out)
{
    JSValue hs_v, len_v;
    uint32_t hi, hn = 0;

    DCHECK(out != NULL && out->n == 0,
           "a reply's header list was read into a list that already holds entries — a response has ONE header "
           "list, and a second fill would make `get` join two responses' values into one header");
    DCHECK(JS_IsObject(reply) || JS_IsNull(reply),
           "a header list was asked of something that is not the host's reply record — the record is an object "
           "and a network error is the JSON `null`, and there is no third thing this edge carries");
    if (!JS_IsObject(reply)) return;
    hs_v = JS_GetPropertyStr(ctx, reply, "headers");
    DCHECK(JS_IsArray(hs_v),
           "the host's reply record carries no `headers` array — a response with no headers is the EMPTY one, "
           "so an absent field is a producer that did not build this record, and every read below would be a "
           "property read on `undefined`");
    len_v = JS_GetPropertyStr(ctx, hs_v, "length");
    JS_ToUint32(ctx, &hn, len_v);
    JS_FreeValue(ctx, len_v);
    for (hi = 0; hi < hn; hi++) {
        JSValue pair = JS_GetPropertyUint32(ctx, hs_v, hi);
        JSValue nv = JS_GetPropertyUint32(ctx, pair, 0), vv = JS_GetPropertyUint32(ctx, pair, 1);
        const char *nn = JS_ToCString(ctx, nv), *vc = JS_ToCString(ctx, vv);
        if (nn && vc) header_list_append(out, nn, vc);
        if (nn) JS_FreeCString(ctx, nn);
        if (vc) JS_FreeCString(ctx, vc);
        JS_FreeValue(ctx, nv); JS_FreeValue(ctx, vv); JS_FreeValue(ctx, pair);
    }
    JS_FreeValue(ctx, hs_v);
}

void fetch_reply_set_body(JSContext *ctx, JSValueConst reply, const uint8_t *bytes, size_t n)
{
    JSValue v;

    DCHECK(JS_IsObject(reply),
           "a body was written onto something that is not the host's reply record — a network error is the "
           "JSON `null` and carries no body at all, so a body arriving with one is a host that answered a "
           "failure and a payload in the same breath");
    DCHECK(bytes != NULL || n == 0,
           "a reply's body arrived as a null pointer with a length — the two describe ONE byte sequence, and a "
           "host with no body at all passes an empty one");
#if APICLIENT_DEV
    {
        /* The zone's record is JSON, so a producer that still wrote a decoded `body` into it would show here
           only. The record's own slot is asked. */
        JSAtom body_atom = JS_NewAtom(ctx, "body");
        JSValue had = JS_UNDEFINED;
        int own;

        CHECK(body_atom != JS_ATOM_NULL, "fetch: OOM naming a reply record's body");
        own = JS_GetOwnSlot(ctx, &had, reply, body_atom);
        JS_FreeAtom(ctx, body_atom);
        DCHECK(own == 0,
               "the host's reply record already carried a `body` — the bytes cross BESIDE that JSON and never "
               "inside it, so a record that arrived with one is a producer still running Fetch §5.3 Body "
               "mixin's `text()` (a UTF-8 decode, whatever the response's charset says) in a zone that does "
               "not own decodes — §5.4 stood on this sentence and is Request class, which includes the mixin "
               "rather than defining it");
        JS_FreeValue(ctx, had);
    }
#endif
    /* The caller funds a first copy at rest (engine_rest_arm), so what reaches the CHECK is a body larger than
       the instance's limit. */
    v = reply_bytes_intern(ctx, bytes, n);
    CHECK(!JS_IsException(v), "fetch: a delivered reply's body is larger than the instance's whole memory limit, "
                              "which no relocation can fund — the flow parked on it would resume reading a "
                              "successful response with nothing in it");
    /* Defined, not set (fetch_reply_with_list). */
    CHECK(JS_DefinePropertyValueStr(ctx, reply, "body", v, JS_PROP_C_W_E) >= 0,
          "fetch: a reply record refused its body");
}

JSValue fetch_reply_body(JSContext *ctx, JSValueConst reply)
{
    DCHECK(JS_IsObject(reply) || JS_IsNull(reply),
           "a body was asked of something that is not the host's reply record — qjs_provide parses the trusted "
           "zone's JSON and every host builds the same record, and a network error is the JSON `null`");
    if (!JS_IsObject(reply)) {
        /* Immutable, as every record's body is. */
        JSValue none = JS_NewArrayBufferCopy(ctx, (const uint8_t *)"", 0);

        if (!JS_IsException(none))
            CHECK(JS_SetImmutableArrayBuffer(none, true) == 0, "fetch: a network error's empty body is no buffer");
        return none;
    }
    {
        /* The record's own slot, so that no getter of the page runs. */
        JSAtom body_atom = JS_NewAtom(ctx, "body");
        JSValue b = JS_UNDEFINED;
        int own;

        CHECK(body_atom != JS_ATOM_NULL, "fetch: OOM naming a reply record's body");
        own = JS_GetOwnSlot(ctx, &b, reply, body_atom);
        JS_FreeAtom(ctx, body_atom);
        DCHECK(own >= 0, "a reply record's own body slot threw on a read — the record is a plain object this engine "
                         "built, whose own slots are data");
        DCHECK(JS_IsImmutableArrayBuffer(b) == 1,
               "a reply record's body is not the reply body store's immutable buffer — fetch_reply_set_body and "
               "fetch_reply_with_list are its two writers and both take it from reply_bytes_intern");
        return b;
    }
}

const uint8_t *fetch_body_bytes(JSContext *ctx, JSValueConst body, size_t *out_n)
{
    static const uint8_t EMPTY[1] = { 0 };
    size_t n = 0;
    uint8_t *p;

    /* Before JS_GetArrayBuffer, which would leave a TypeError pending. */
    DCHECK(JS_IsArrayBuffer(body),
           "a reply's body is not a byte sequence — Fetch §2.2.5 makes a body one, every producer of this "
           "record writes an ArrayBuffer, and a STRING here is a zone that ran a decode this engine owns");
    if (!JS_IsArrayBuffer(body)) { if (out_n) *out_n = 0; return EMPTY; }
    p = JS_GetArrayBuffer(ctx, &n, body);
    DCHECK(p != NULL || n == 0,
           "a reply's body answered no bytes and a non-zero length — the only way JS_GetArrayBuffer does that "
           "is a DETACHED buffer, and nothing in this engine transfers a reply's body away from it");
    if (out_n) *out_n = n;
    return p ? p : EMPTY;
}

/* Builds the reply record. `url_list` is taken, so a reply that no server sent can hold an unknown URL.

   Each field is defined and never set. A set can walk the prototype chain, and would then run or be refused by
   what a page put there, between two slices of the scheduler. An allocation failure is fatal, since a flow is
   parked on this reply. */
static JSValue fetch_reply_with_list(JSContext *ctx, int status, const char *status_text, const HeaderList *headers,
                                     const char *body, size_t body_len, JSValue url_list,
                                     const char *computed_type, const char *type)
{
    /* No prototype, so that a missing field reads as absent. */
    JSValue o = JS_NewObjectProto(ctx, JS_NULL), h, v;
    int i;

    CHECK(!JS_IsException(o), "fetch: OOM allocating the host's reply record — the flow parked on this reply "
                              "would resume holding a Response with no status, no headers and no body");
    CHECK(!JS_IsException(url_list), "fetch: OOM building a reply's §2.2.6 URL list — `url` and `redirected` are "
                                     "read off nothing else, so the Response would report a different address "
                                     "than the one that was fetched");
    DCHECK(JS_IsArray(url_list), "a reply's §2.2.6 URL list was built as something other than a list");
    CHECK(JS_DefinePropertyValueStr(ctx, o, "urlList", url_list, JS_PROP_C_W_E) >= 0,
          "fetch: a reply record refused its URL list");
    CHECK(JS_DefinePropertyValueStr(ctx, o, "status", JS_NewInt32(ctx, status), JS_PROP_C_W_E) >= 0,
          "fetch: a reply record refused its status");
    v = JS_NewString(ctx, status_text ? status_text : "");
    CHECK(!JS_IsException(v), "fetch: OOM allocating a reply's status message");
    CHECK(JS_DefinePropertyValueStr(ctx, o, "statusText", v, JS_PROP_C_W_E) >= 0, "fetch: a reply record refused its status message");
    v = reply_bytes_intern(ctx, (const uint8_t *)body, body_len);
    CHECK(!JS_IsException(v), "fetch: OOM allocating a reply's body — a body that silently became empty is a "
                              "page reading a successful response with nothing in it");
    CHECK(JS_DefinePropertyValueStr(ctx, o, "body", v, JS_PROP_C_W_E) >= 0, "fetch: a reply record refused its body");
    h = JS_NewArray(ctx);
    CHECK(!JS_IsException(h), "fetch: OOM allocating a reply's header list");
    for (i = 0; headers && i < headers->n; i++) {
        JSValue pair = JS_NewArray(ctx);
        CHECK(!JS_IsException(pair), "fetch: OOM allocating a reply header's name/value pair");
        v = JS_NewString(ctx, headers->e[i].name);
        CHECK(!JS_IsException(v), "fetch: OOM allocating a reply header's name");
        CHECK(JS_DefinePropertyValueUint32(ctx, pair, 0, v, JS_PROP_C_W_E) >= 0, "fetch: a header pair refused its name");
        v = JS_NewString(ctx, headers->e[i].value);
        CHECK(!JS_IsException(v), "fetch: OOM allocating a reply header's value");
        CHECK(JS_DefinePropertyValueUint32(ctx, pair, 1, v, JS_PROP_C_W_E) >= 0, "fetch: a header pair refused its value");
        CHECK(JS_DefinePropertyValueUint32(ctx, h, (uint32_t)i, pair, JS_PROP_C_W_E) >= 0,
              "fetch: a reply's header list refused a pair — the Content-Type that decides whether a body "
              "parses is one of these");
    }
    CHECK(JS_DefinePropertyValueStr(ctx, o, "headers", h, JS_PROP_C_W_E) >= 0,
          "fetch: a reply record refused its header list");
    /* Stated by the host, and never "" on its behalf: "" says that the sniff ran and named nothing.
       solver/engine.c decides from this field whether the body runs as a program. */

    /* Named residual. Not covered: a head that arrives before its body, whose type no sniff has computed yet.
       It has "" too. Next diff builds: a value for that state, with the first reader that needs it. Absence
       shows as: an empty `computedType` beside a `Content-Type` that parses. */
    CHECK(computed_type != NULL,
          "a host built a reply without stating what it computed the resource to be — the sniff belongs to "
          "whoever read the bytes, and a host that has not decided is not finished building this record; a "
          "server that named nothing and bytes that named nothing is the EMPTY string, which is a value the "
          "HOST states and never one this entry may supply on its behalf");
    v = JS_NewString(ctx, computed_type);
    CHECK(!JS_IsException(v), "fetch: OOM allocating a reply's computed MIME type");
    CHECK(JS_DefinePropertyValueStr(ctx, o, "computedType", v, JS_PROP_C_W_E) >= 0,
          "fetch: a reply record refused its computed MIME type");
    CHECK(type != NULL && (!strcmp(type, "basic") || !strcmp(type, "cors") || !strcmp(type, "opaque")),
          "a host built a reply without stating which Fetch §2.2.6 filtered response it is");
    v = JS_NewString(ctx, type);
    CHECK(!JS_IsException(v), "fetch: OOM allocating a reply's response type");
    CHECK(JS_DefinePropertyValueStr(ctx, o, "type", v, JS_PROP_C_W_E) >= 0,
          "fetch: a reply record refused its response type");
    return o;
}

JSValue fetch_reply_new(JSContext *ctx, int status, const char *status_text, const HeaderList *headers,
                        const char *body, size_t body_len, const char *const *url_list, int url_list_n,
                        const char *computed_type, const char *type)
{
    DCHECK(url_list_n >= 1,
           "a host built a reply with an empty URL list — §4.1 gives a fetched response at least a clone of "
           "the request's URL list, and `url`/`redirected` are read off nothing else");
    return fetch_reply_with_list(ctx, status, status_text, headers, body, body_len,
                                 response_url_list(ctx, url_list, url_list_n), computed_type, type);
}

/* A reply that no server sent, with the URL list `url_list`. `body` is JS_UNDEFINED for no body, an unknown, or
   the String that a candidate substitutes. Both are taken. */
static JSValue fetch_reply_forced_with(JSContext *ctx, JSValue url_list, const char *type, JSValue body,
                                       const HeaderList *headers, const char *computed_type)
{
    JSValue o;

    if (JS_IsUndefined(body)) {
        o = fetch_reply_with_list(ctx, 200, "", headers, "", 0, url_list, computed_type, type);
    } else if (concolic_is(body)) {
        o = fetch_reply_with_list(ctx, 200, "", headers, "", 0, url_list, computed_type, type);
        /* `text()` makes a String of any bytes. */
        concolic_mark_json_value(body);
        CHECK(JS_DefinePropertyValueStr(ctx, o, "unknownBody", body, JS_PROP_C_W_E) >= 0,
              "fetch: a reply record refused its unknown body");
    } else {
        size_t bl = 0;
        const char *bs;

        DCHECK(JS_IsString(body), "an unknown reply body's source answered neither an unknown nor bytes");
        bs = JS_ToCStringLen(ctx, &bl, body);
        CHECK(bs != NULL, "fetch: OOM reading a candidate's reply body");
        o = fetch_reply_with_list(ctx, 200, "", headers, bs, bl, url_list, computed_type, type);
        JS_FreeCString(ctx, bs);
        JS_FreeValue(ctx, body);
    }
    CHECK(JS_DefinePropertyValueStr(ctx, o, "unobserved", JS_TRUE, JS_PROP_C_W_E) >= 0,
          "fetch: a reply record refused its unobserved mark");
    return o;
}

static JSValue fetch_reply_forced(JSContext *ctx, JSValue url_list, const char *type, JSValue body)
{
    return fetch_reply_forced_with(ctx, url_list, type, body, NULL, "");
}

JSValue fetch_reply_unknown(JSContext *ctx, const char *url, const char *mode)
{
    FetchMode m = fetch_mode_of_token(mode);
    UrlRecord u;
    const char *type, *list[1] = { url };
    JSValue body = JS_UNDEFINED;
    bool same;

    url_record_init(&u);
    /* It parsed when it was parked. */
    CHECK(fetch_parse_url(ctx, &u, url, strlen(url)), "fetch: a declined request's address does not parse");
    same = origin_same_as_url(origin_agent(), &u);
    url_record_free(&u);
    /* §4.1's response tainting. A `same-origin` request to another origin is a network error. */
    type = same ? "basic" : m == FETCH_MODE_CORS ? "cors" : m == FETCH_MODE_NO_CORS ? "opaque" : NULL;
    if (!type)
        return JS_UNINITIALIZED;
    if (strcmp(type, "opaque") != 0) {
        char *src = reply_source_name(url, strlen(url)), *shape;
        size_t n;

        CHECK(src != NULL, "fetch: a declined request's address has no reply source name");
        n = strlen(src) + 3;
        shape = lexbor_malloc(n);
        CHECK(shape != NULL, "fetch: OOM spelling an unknown reply body's provenance");
        snprintf(shape, n, "{%s}", src);   /* a source's shape is its provenance in braces (concolic.h) */
        /* The world's bytes, with no example, since no server was asked. */
        body = concolic_new(ctx, shape, src, CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_ALL, JS_UNDEFINED);
        free(shape);
        free(src);
    }
    return fetch_reply_forced(ctx, response_url_list(ctx, list, 1), type, body);
}

JSValue fetch_request_current_url_unknown(JSContext *ctx, JSValueConst address, JSValueConst current_url)
{
    const char *base = document_base_url(ctx);
    JSValueConst argv[2];
    JSValue base_v = JS_UNDEFINED, current;

    DCHECK(concolic_is(address), "the current URL of an unknown address was asked of a known one — a known "
                                 "address is parsed (fetch_reply_unknown)");
    DCHECK(JS_IsUndefined(current_url) || concolic_is(current_url),
           "a request's already-parsed current URL is neither absent nor an unknown URL record");
    if (!JS_IsUndefined(current_url))
        return JS_DupValue(ctx, current_url);
    argv[0] = address;
    if (base) {
        base_v = JS_NewString(ctx, base);
        CHECK(!JS_IsException(base_v), "fetch: OOM spelling the document base URL");
        argv[1] = base_v;
    }
    current = url_construct_unknown(ctx, base ? 2 : 1, argv);
    JS_FreeValue(ctx, base_v);
    CHECK(!JS_IsException(current), "fetch: OOM composing an unknown address's current URL");
    return current;
}

JSValue fetch_main_same_origin_unknown(JSContext *ctx, JSValueConst current)
{
    const Origin *self = origin_agent();
    JSValue origin, mine, same;

    DCHECK(concolic_is(current), "the same-origin test over an unknown current URL was asked of a known one — a "
                                 "known address is parsed and compared (fetch_reply_unknown)");
    /* An opaque origin is same origin only with itself (HTML §7.1.1), and a URL's is a new one. */
    if (origin_is_opaque(self))
        return JS_FALSE;
    origin = url_member_unknown(ctx, current, URL_ORIGIN);
    mine = JS_NewString(ctx, origin_serialized(self));
    CHECK(!JS_IsException(mine), "fetch: OOM spelling this agent's origin");
    same = concolic_strict_equal(ctx, origin, mine);
    JS_FreeValue(ctx, origin);
    JS_FreeValue(ctx, mine);
    return same;
}

/* The URL list of a reply to an unknown address, or JS_UNDEFINED for `same-origin`, which can only fail. */
static JSValue fetch_reply_unaddressed_list(JSContext *ctx, JSValueConst current, FetchMode m)
{
    JSValue list;

    DCHECK(concolic_is(current), "a reply to an unknown address was built without the request's unknown current "
                                 "URL — §4.1 Main fetch clones the request's URL list into the response's, and "
                                 "the display shape of the address is no URL");
    if (m == FETCH_MODE_SAME_ORIGIN)
        return JS_UNDEFINED;
    /* Main fetch's clone of the request's URL list. */
    list = JS_NewArray(ctx);
    CHECK(!JS_IsException(list), "fetch: OOM building an unaddressed reply's URL list");
    CHECK(JS_DefinePropertyValueUint32(ctx, list, 0, JS_DupValue(ctx, current), JS_PROP_C_W_E) >= 0,
          "fetch: an unaddressed reply's URL list refused the request's current URL");
    DCHECK(m == FETCH_MODE_NO_CORS || m == FETCH_MODE_CORS,
           "a fetch() reached §4.1 step 12 in a mode §5.4's constructor cannot set — `navigate` and `websocket` "
           "are refused there");
    return list;
}

JSValue fetch_reply_attacker_body(JSContext *ctx, const char *src)
{
    size_t n = strlen(src) + 3;
    char *shape = lexbor_malloc(n);
    JSValue body;

    CHECK(shape != NULL, "fetch: OOM spelling the attacker's reply body's provenance");
    snprintf(shape, n, "{%s}", src);   /* as above */
    body = concolic_new(ctx, shape, src, CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_ALL, JS_UNDEFINED);
    lexbor_free(shape);
    return body;
}

JSValue fetch_reply_unaddressed(JSContext *ctx, JSValueConst current, const char *mode, const char *src)
{
    FetchMode m = fetch_mode_of_token(mode);
    JSValue list;

    DCHECK(src != NULL && *src, "the attacker's reply was built with no source for its body");
    list = fetch_reply_unaddressed_list(ctx, current, m);
    if (JS_IsUndefined(list))
        return JS_UNINITIALIZED;
    if (m == FETCH_MODE_NO_CORS)
        return fetch_reply_forced(ctx, list, "opaque", JS_UNDEFINED);
    return fetch_reply_forced(ctx, list, "cors", fetch_reply_attacker_body(ctx, src));
}

JSValue fetch_reply_attacker_served(JSContext *ctx, const char *url, const char *mode, const char *src)
{
    FetchMode m = fetch_mode_of_token(mode);
    const char *list[1] = { url };
    HeaderList hl = { 0 };
    JSValue o;

    DCHECK(src != NULL && *src && url != NULL && *url, "the attacker's server answered with no source or no URL");
    if (m == FETCH_MODE_SAME_ORIGIN)
        return JS_NULL;
    DCHECK(m == FETCH_MODE_NO_CORS || m == FETCH_MODE_CORS,
           "a request reached the attacker's server in a mode §4.1 step 12 does not answer over HTTP(S)");
    /* What a serve act promises: status 200, its bytes and `Content-Type: text/javascript`, which a module
       script's type test reads. An opaque response shows no headers. The computed type stays empty, because the
       program queue that reads it runs the app's own chunks. */
    if (m == FETCH_MODE_CORS) header_list_append(&hl, "Content-Type", "text/javascript");
    o = fetch_reply_forced_with(ctx, response_url_list(ctx, list, 1), m == FETCH_MODE_CORS ? "cors" : "opaque",
                                fetch_reply_attacker_body(ctx, src), &hl, "");
    header_list_free(&hl);
    CHECK(JS_DefinePropertyValueStr(ctx, o, "attackerServed", JS_TRUE, JS_PROP_C_W_E) >= 0,
          "fetch: a reply record refused its attacker-served mark");
    return o;
}

JSValue fetch_reply_unaddressed_world(JSContext *ctx, JSValueConst current, const char *mode, const char *name)
{
    FetchMode m = fetch_mode_of_token(mode);
    JSValue list, body;
    char *src, *shape;
    size_t n;

    DCHECK(name != NULL && *name, "a page-chosen server's reply was built with no request name to source it at");
    list = fetch_reply_unaddressed_list(ctx, current, m);
    if (JS_IsUndefined(list))
        return JS_UNINITIALIZED;
    if (m == FETCH_MODE_NO_CORS)
        return fetch_reply_forced(ctx, list, "opaque", JS_UNDEFINED);
    src = reply_source_name(name, strlen(name));
    CHECK(src != NULL, "fetch: a request's name has no reply source name");
    n = strlen(src) + 3;
    shape = lexbor_malloc(n);
    CHECK(shape != NULL, "fetch: OOM spelling an unknown reply body's provenance");
    snprintf(shape, n, "{%s}", src);
    /* The world's bytes, with no example. */
    body = concolic_new(ctx, shape, src, CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_ALL, JS_UNDEFINED);
    lexbor_free(shape);
    free(src);
    return fetch_reply_forced(ctx, list, "cors", body);
}

/* A field that most records lack, read as the record's own slot, so that no getter of the page runs. Owned, or
   JS_UNDEFINED. */
static JSValue fetch_reply_own_field(JSContext *ctx, JSValueConst reply, const char *name)
{
    JSAtom a = JS_NewAtom(ctx, name);
    JSValue v = JS_UNDEFINED;
    int r;

    CHECK(a != JS_ATOM_NULL, "fetch: OOM naming a reply record's field");
    r = JS_GetOwnSlot(ctx, &v, reply, a);
    JS_FreeAtom(ctx, a);
    CHECK(r >= 0, "fetch: reading a reply record's own field threw");
    return r ? v : JS_UNDEFINED;
}

bool fetch_reply_attacker_served_is(JSContext *ctx, JSValueConst reply)
{
    JSValue v = fetch_reply_own_field(ctx, reply, "attackerServed");
    bool served = JS_IsBool(v) && JS_ToBool(ctx, v);

    JS_FreeValue(ctx, v);
    return served;
}

bool fetch_reply_unobserved(JSContext *ctx, JSValueConst reply)
{
    JSValue v;
    bool r;

    if (!JS_IsObject(reply)) return false;
    v = fetch_reply_own_field(ctx, reply, "unobserved");
    r = JS_IsBool(v) && JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return r;
}

JSValue fetch_reply_unknown_body(JSContext *ctx, JSValueConst reply)
{
    DCHECK(JS_IsObject(reply), "an unknown body was asked of something that is not a reply record");
    return fetch_reply_own_field(ctx, reply, "unknownBody");
}

FetchReplyType fetch_reply_type(JSContext *ctx, JSValueConst reply)
{
    JSValue v;
    const char *s;
    FetchReplyType t = 0;

    DCHECK(JS_IsObject(reply), "a response type was asked of something that is not the host's reply record — a "
                               "network error has no response and is not asked");
    v = JS_GetPropertyStr(ctx, reply, "type");
    s = JS_IsString(v) ? JS_ToCString(ctx, v) : NULL;
    if (s && !strcmp(s, "basic")) t = FETCH_REPLY_BASIC;
    else if (s && !strcmp(s, "cors")) t = FETCH_REPLY_CORS;
    else if (s && !strcmp(s, "opaque")) t = FETCH_REPLY_OPAQUE;
    if (s) JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, v);
    /* Fatal in release too, since the type decides whether the page may read the body. */
    CHECK(t != 0, "the host's reply record states no Fetch §2.2.6 filtered response type (`basic`, `cors` or "
                  "`opaque`) — the trusted zone decides it from the request's mode and origin, and an absent one "
                  "is a producer that stopped stating it");
    return t;
}

char *fetch_reply_computed_type(JSContext *ctx, JSValueConst reply)
{
    JSValue v;
    const char *s;
    char *out;

    DCHECK(JS_IsObject(reply) || JS_IsNull(reply),
           "a computed MIME type was asked of something that is not the host's reply record — qjs_provide "
           "parses the trusted zone's JSON and every C host builds the same record, and a network error is "
           "the JSON `null`");
    if (!JS_IsObject(reply)) return NULL;
    v = JS_GetPropertyStr(ctx, reply, "computedType");
    DCHECK(JS_IsString(v),
           "the host's reply record carries no `computedType` — the zone that READ THE BYTES is the one that "
           "may decide what a resource is, and a record without that decision is a producer that did not "
           "finish building it; a resource nothing could name is the EMPTY string");
    s = JS_ToCString(ctx, v);
    out = s ? reclaim_strdup(s) : NULL;
    if (s) JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, v);
    return out;
}

char *fetch_reply_status_text(JSContext *ctx, JSValueConst reply)
{
    JSValue v;
    const char *s;
    char *out;

    DCHECK(JS_IsObject(reply) || JS_IsNull(reply),
           "a status message was asked of something that is not the host's reply record — qjs_provide parses "
           "the trusted zone's JSON and every C host builds the same record, and a network error is the JSON "
           "`null`");
    /* NULL and not "", which is what an HTTP/2 reply has. */
    if (!JS_IsObject(reply)) return NULL;
    v = JS_GetPropertyStr(ctx, reply, "statusText");
    DCHECK(JS_IsString(v),
           "the host's reply record carries no `statusText` — every producer writes one (fetch_reply_new "
           "takes it as a parameter, and the trusted zone stamps the server's reason phrase on a reply and the "
           "REFUSAL'S OWN REASON on a request it declined to make), and an absent one is indistinguishable "
           "from Fetch §2.2.6 \"Responses\"' own commonest value: \"Responses over an HTTP/2 connection will "
           "always have the empty byte sequence as status message as HTTP/2 does not support them.\" So the "
           "account of a blocked request would arrive here already deleted, wearing the shape of an ordinary "
           "HTTP/2 reply");
    s = JS_ToCString(ctx, v);
    CHECK(s != NULL,
          "fetch: a reply record's `statusText` would not read back as a C string — the field is written as a "
          "string by every producer, so this is OOM or a value the page put where the trusted zone's reason "
          "phrase belongs");
    out = reclaim_strdup(s);
    CHECK(out != NULL, "fetch: OOM copying a reply's status message");
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, v);
    return out;
}

bool fetch_reply_redirect_refused(JSContext *ctx, JSValueConst reply, const char *destination,
                                  CspRequestMetadata metadata)
{
    JSValue list;
    const char *first = NULL;
    int64_t n = 0;
    bool refused = false;

    DCHECK(JS_IsObject(reply), "a network error was asked for its redirects");
    list = JS_GetPropertyStr(ctx, reply, "urlList");
    CHECK(!JS_IsException(list) && JS_GetLength(ctx, list, &n) == 0, "fetch: OOM reading a reply's URL list");
    /* A list of one URL is a reply with no redirect, and its URL may be an unknown: a reply that no server sent is built
       with the request's own address alone (fetch_reply_unaddressed). A longer list is the zone's, whose request had bytes. */
    for (int64_t i = 0; n > 1 && i < n && !refused; i++) {
        JSValue v = JS_GetPropertyInt64(ctx, list, i);
        const char *s;
        UrlRecord rec;

        DCHECK(JS_IsString(v), "a reply that was redirected states an address that is not known bytes");
        s = JS_ToCString(ctx, v);
        CHECK(s != NULL, "fetch: OOM reading a reply's URL");
        JS_FreeValue(ctx, v);
        if (i == 0) {
            first = s;
            continue;
        }
        metadata.first_url = first;
        url_record_init(&rec);
        if (url_parse(&rec, s, strlen(s), NULL)) {
            policy_report_violations_for_request(csp_reporter(ctx), document_policy(ctx), &rec, destination, metadata,
                                                 (int)i);
            refused = policy_should_block_request(csp_reporter(ctx), document_policy(ctx), &rec, destination, metadata,
                                                  (int)i) == CSP_REQUEST_BLOCKED ||
                      (strcmp(destination, "image") != 0 &&
                       mixed_content_should_block_fetching(ctx, &rec, destination, /*has_parent*/ false));
        }
        url_record_free(&rec);
        JS_FreeCString(ctx, s);
    }
    if (first) JS_FreeCString(ctx, first);
    JS_FreeValue(ctx, list);
    return refused;
}

char *fetch_reply_url(JSContext *ctx, JSValueConst reply)
{
    JSValue ul, last;
    int64_t n = 0;
    const char *s;
    char *out;

    DCHECK(JS_IsObject(reply) || JS_IsNull(reply),
           "a response URL was asked of something that is not the host's reply record — a network error is the "
           "JSON `null`");
    if (!JS_IsObject(reply)) return NULL;
    ul = JS_GetPropertyStr(ctx, reply, "urlList");
    CHECK(!JS_IsException(ul) && JS_GetLength(ctx, ul, &n) == 0, "fetch: OOM reading a reply's URL list");
    DCHECKF(JS_IsArray(ul) && n >= 1, "the host's reply record carries no URL list of at least one URL (%lld) — "
                                      "every producer states the URLs it fetched", (long long)n);
    last = JS_GetPropertyInt64(ctx, ul, n - 1);
    DCHECK(JS_IsString(last), "the last item of a reply record's URL list is not a serialized URL");
    s = JS_ToCString(ctx, last);
    CHECK(s != NULL, "fetch: OOM reading a reply's URL");
    DCHECK(*s != '\0', "the last item of a reply record's URL list is empty — it is the URL a request was made to");
    out = reclaim_strdup(s);
    CHECK(out != NULL, "fetch: OOM copying a reply's URL");
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, last);
    JS_FreeValue(ctx, ul);
    return out;
}

int fetch_status_is_null_body(int status)
{
    return status == 101 || status == 103 || status == 204 || status == 205 || status == 304;
}

int fetch_reply_status(JSContext *ctx, JSValueConst reply)
{
    JSValue v;
    int32_t st = 0;
    int coerced;

    DCHECK(JS_IsObject(reply) || JS_IsNull(reply),
           "a status was asked of something that is not the host's reply record — qjs_provide parses the "
           "trusted zone's JSON and every C host builds the same record, and a network error is the JSON "
           "`null`");
    if (!JS_IsObject(reply)) return 0;   /* §2.2.6's status of a network error */
    v = JS_GetPropertyStr(ctx, reply, "status");
    /* An absent status would coerce to 0, the status of a network error. */
    DCHECK(JS_IsNumber(v),
           "the host's reply record carries no `status` — every producer writes a NUMBER there, and an absent "
           "one coerces to 0, which is Fetch §2.2.6 \"Responses\"' NETWORK-ERROR status: every reply this "
           "engine ever fetched would read as a request that never reached a server, with nothing to say so");
    coerced = JS_ToInt32(ctx, &st, v);
    JS_FreeValue(ctx, v);
    CHECK(coerced == 0,
          "fetch: a reply record's `status` refused an integer coercion — the field is written as a number by "
          "every producer, so a value that throws out of ToNumber is not a status this seam can report");
    DCHECK(st >= 0 && st <= 999,
           "the host's reply record carries a `status` outside Fetch §2.2.3 \"Statuses\"' own range — \"A "
           "status is an integer in the range 0 to 999, inclusive.\" — so a number beyond it is a producer "
           "inventing one rather than a server having sent it");
    return st;
}

/* Settles the promise of a request that Main fetch blocked, through a flow, because resolving can run the
   page's code. `value` is consumed. */
static void fetch_settle_local(JSContext *ctx, JSValue *resolving, JSValue value, int reject)
{
    if (JS_IsException(value))
        return;
    if (JS_CallAsFlow(ctx, resolving[reject], value) < 0) {
        JSValue exc = JS_GetException(ctx);
        JS_FreeValue(ctx, exc);   /* the page's own handler threw */
    }
    JS_FreeValue(ctx, value);
}


FetchBodyClass fetch_body_class_of(const BodyState *b, bool grounded)
{
    const char *bytes;
    size_t len;
    int nspan = 0;
    const BodySpan *span;

    switch (body_state_content(b, &bytes, &len)) {
    case BODY_NONE:   return FETCH_BODY_NONE;
    case BODY_SHAPE:  return grounded ? FETCH_BODY_EXAMPLE : FETCH_BODY_UNKNOWN;
    case BODY_STREAM: return FETCH_BODY_UNKNOWN;   /* refused before the park */
    case BODY_BYTES:  break;
    }
    DCHECK(!grounded, "a body holding bytes was said to be grounded on an unknown's example — only BODY_SHAPE "
                      "holds an unknown for the park to ground");
    span = body_state_spans(b, &nspan);
    for (int i = 0; i < nspan; i++)
        if (span[i].example == NULL) return FETCH_BODY_UNKNOWN;
    return nspan > 0 ? FETCH_BODY_EXAMPLE : FETCH_BODY_CONCRETE;
}
/* The bytes and class of a request record's field that §5.4 can leave unknown (the method, the referrer, the
   integrity metadata): the String, or an unknown's example where it has one now, or its display shape. Owned:
   free with JS_FreeCString. */
static FetchMethodClass fetch_record_bytes(JSContext *ctx, JSValueConst v, const char **pbytes, size_t *plen)
{
    JSValue ex;

    if (!concolic_is(v)) {
        DCHECK(JS_IsString(v), "a request record's field is neither a String nor an unknown");
        *pbytes = JS_ToCStringLen(ctx, plen, v);
        return FETCH_METHOD_CONCRETE;
    }
    ex = concolic_example(ctx, v);
    if (JS_IsString(ex)) {
        *pbytes = JS_ToCStringLen(ctx, plen, ex);
        JS_FreeValue(ctx, ex);
        return FETCH_METHOD_EXAMPLE;
    }
    JS_FreeValue(ctx, ex);
    *pbytes = concolic_name_cstr(ctx, v);
    *plen = *pbytes ? strlen(*pbytes) : 0;
    return FETCH_METHOD_UNKNOWN;
}

static JSValue fetch_park(JSContext *ctx, JSValueConst url, JSValueConst req_url, const RequestRecord *rec,
                          JSValueConst input, const HeaderList *hdrs, const char *body, size_t body_len,
                          FetchBodyClass body_class, JSValueConst signal)
{
    JSValue promise, resolving[2], deliver, call;
    JSValueConst data[3];
    const char *u;
    /* §5.4 step 5's parsed URL, for the host */
    char *abs = NULL;
    /* The integrity metadata comes from §5.4's `integrity` member. The constructor sets neither the nonce nor
       the parser metadata, so both keep their initial value. */
    CspRequestMetadata csp_meta;
    FetchMode req_mode;
    /* Borrowed from the record until fetch_owe has returned, and freed at the one exit. */
    const char *m_method = NULL, *m_dest = NULL, *m_integrity = NULL, *m_cred = NULL;
    const char *m_ref = NULL, *m_refpol = NULL;
    size_t integrity_len = 0, scratch_len = 0;
    FetchAddressClass address;
    FetchMethodClass method_class, referrer_class, integrity_class;

    promise = JS_NewPromiseCapability(ctx, resolving);
    if (JS_IsException(promise))
        return promise;
    call = fetch_call_record_new(ctx);
    if (abort_signal_is(ctx, signal)) {
        JSValue algo;

        data[0] = resolving[1];
        data[1] = call;
        data[2] = signal;
        DCHECK(g_abort_stepid >= 0, "fetch() added its abort steps before their machine was declared");
        algo = JS_NewStepClosure(ctx, g_abort_stepid, 0, 3, data);
        CHECK(!JS_IsException(algo), "fetch: OOM minting §5.6 step 11's abort steps");
        abort_signal_add_algorithm(ctx, signal, algo);   /* borrowed: the signal takes its own reference */
        JS_FreeValue(ctx, algo);
    }
    /* An unknown address is given to the host as its display shape, asked for by name, because converting the
       value would lose its source. */
    /* `req_url` is a string beside an unknown `url` exactly where its example grounded it. */
    address = !concolic_is(url) ? FETCH_ADDRESS_CONCRETE
            : JS_IsString(req_url) ? FETCH_ADDRESS_EXAMPLE : FETCH_ADDRESS_UNKNOWN;
    if (concolic_is(url)) {
        const char *sh = concolic_shape_c(url);
        JSValue sv;
        DCHECK(sh != NULL, "a concolic URL reached §5.4 with no display shape — the shape is what this edge "
                           "sends in place of an address it cannot know, so a value that has lost it would be "
                           "fetched as the two characters an unnameable hole prints as");
        sv = JS_NewString(ctx, sh);
        u = JS_ToCString(ctx, sv);
        JS_FreeValue(ctx, sv);
    } else {
        u = JS_ToCString(ctx, url);
    }
    /* An integrity string may hold a U+0000, so its length is taken from the value. */
    CHECK(rec != NULL && (JS_IsString(rec->integrity) || concolic_is(rec->integrity)),
          "fetch() reached the host edge with a request record carrying no integrity metadata — Fetch §5.4 "
          "step 23 fills it on every path and §2.2.5 makes the empty string its initial value, so an absent "
          "one is a record request_init_apply never filled");
    integrity_class = fetch_record_bytes(ctx, rec->integrity, &m_integrity, &integrity_len);
    method_class = fetch_record_bytes(ctx, rec->method, &m_method, &scratch_len);
    referrer_class = fetch_record_bytes(ctx, rec->referrer, &m_ref, &scratch_len);
    m_dest      = JS_ToCString(ctx, rec->destination);
    m_cred      = JS_ToCString(ctx, rec->credentials);
    m_refpol    = JS_ToCString(ctx, rec->referrer_policy);
    CHECK(m_integrity && m_method && m_dest && m_cred && m_ref && m_refpol,
          "OOM borrowing the §2.2.5 request record's bytes for the trusted host seam");
    csp_meta = integrity_class == FETCH_METHOD_UNKNOWN
             ? csp_request_metadata_integrity_unknown(/*cryptographic nonce metadata*/ "", 0,
                                                      /*parser metadata*/ CSP_PARSER_METADATA_EMPTY)
             : csp_request_metadata(/*cryptographic nonce metadata*/ "", 0,
                                    m_integrity, integrity_len,
                                    /*parser metadata*/ CSP_PARSER_METADATA_EMPTY);
    {
        const char *mode_c = JS_ToCString(ctx, rec->mode);
        CHECK(mode_c != NULL, "OOM borrowing §2.2.5's mode for §4.1 step 7's Integrity Policy disjunct");
        req_mode = fetch_mode_of_token(mode_c);
        JS_FreeCString(ctx, mode_c);
    }
    if (u) {
        /* The parsed URL decides the scheme. A shape may parse or not. */
        UrlRecord rec;
        const char *scheme;
        const char *pu = JS_IsString(req_url) ? JS_ToCString(ctx, req_url) : NULL;
        const char *src = pu ? pu : u;

        CHECK(!JS_IsString(req_url) || pu != NULL, "OOM borrowing Fetch §5.4 step 5's parsed URL");
        url_record_init(&rec);
        scheme = fetch_parse_url(ctx, &rec, src, strlen(src)) ? rec.scheme : NULL;
        /* A shape can parse, and is still not the address that the request goes to, so no algorithm below reads
           it as the request's URL. */
        bool url_is_real = address != FETCH_ADDRESS_UNKNOWN, refused = false;

        DCHECK(scheme != NULL || !url_is_real,
               "a concrete fetch() URL reached Fetch §4.3's scheme switch and the URL parser refused it. It is "
               "§5.4 step 5's own serialization (FETCH_RECORD), or a Request input's serialized URL, and a "
               "serialized URL parses against any base, so this is the parser and its serializer disagreeing");

        /* §4.1 Main fetch steps 4, 6 and 7, before §4.3's scheme fetch. A blocked request is a network error,
           which rejects the promise, and never becomes a park. An unknown address is not blocked: no check can
           answer for it. */
        char *up = NULL;

        if (url_is_real) {
            fetch_main_report_csp(ctx, src, /*destination*/ "", csp_meta);   /* §4.1 step 4 */
            up = fetch_main_upgrade(ctx, src, /*destination*/ "", /*initiator*/ NULL);
            /* Chrome 159.0.8154.112 asks a fetch()'s policy of the address before its upgrade as well. */
            refused = up != NULL && fetch_policy_blocked(ctx, src, /*destination*/ "", csp_meta);
        }
        if (url_is_real && (refused || fetch_main_blocked(ctx, up ? up : src, /*destination*/ "", csp_meta,
                                                          req_mode))) {
            JSValue value;

            free(up);
            JS_ThrowTypeError(ctx, "Failed to fetch");
            value = JS_GetException(ctx);
            url_record_free(&rec);
            JS_FreeCString(ctx, pu);
            fetch_settle_local(ctx, resolving, value, /*reject*/ 1);
            JS_FreeCString(ctx, u);
            goto done;
        }
        free(up);   /* the park upgrades the address it is given */
        /* The host is given the parsed URL, since the page's string may be relative. A shape is kept as it is:
           serialized, its braces would be escaped. */
        if (url_is_real)
            abs = url_serialize(&rec, /*exclude_fragment*/ false);
        url_record_free(&rec);
        JS_FreeCString(ctx, pu);
    }
    if (u) {
        data[FETCH_DELIVER_RESOLVE] = resolving[0];
        data[FETCH_DELIVER_REJECT] = resolving[1];
        data[FETCH_DELIVER_RECORD] = call;
        DCHECK(g_deliver_stepid >= 0, "fetch() parked a reply before its delivery machine was declared");
        deliver = JS_NewStepClosure(ctx, g_deliver_stepid, 1, 3, data);
        if (!JS_IsException(deliver)) {
            FetchRequest req = {0};
            JS_SetPropertyStr(ctx, call, "controller", JS_DupValue(ctx, deliver));
            DCHECK(*m_method,
                   "fetch() reached the host edge with a request record carrying no method — Fetch §5.4 step 25 "
                   "fills it on every path and §2.2.5 gives a request `GET` unless stated otherwise, so an "
                   "absent one is a record request_init_apply never filled. The EMPTY test is on the borrowed "
                   "bytes rather than the value because that is what the park is keyed on");
            req.method = m_method;
            req.method_class = method_class;
            req.metadata = csp_meta;
            /* The parsed URL, or an unknown's shape. */
            req.url = abs ? abs : u;
            req.destination = m_dest;
            req.initiator_type = "fetch";
            req.credentials = fetch_credentials_of_token(m_cred);
            req.mode = req_mode;
            /* The record holds what §5.4's getter answers: "" for "no-referrer" and "about:client" for "client". */
            req.referrer = !*m_ref ? "no-referrer" : !strcmp(m_ref, "about:client") ? "client" : m_ref;
            req.referrer_unknown = referrer_class == FETCH_METHOD_UNKNOWN;
            req.referrer_policy = m_refpol;
            req.keepalive = rec->keepalive != 0;
            req.address = address;
            req.address_value = url;
            if (request_is(input)) {
                const char *grounded;

                req.address_url = request_url_unknown(input, &grounded);
            } else {
                req.address_url = JS_UNDEFINED;
            }
            req.headers = hdrs;
            req.body = body;
            req.body_len = body_len;
            req.body_class = body_class;
            /* Asked here with a Request's captured blob URL entry, so that a blob: URL revoked since then still
               answers. fetch_owe asks again without it, for a request that is HTTP(S) by then. */
            if (!scheme_fetch_answer(ctx, deliver, &req, request_blob_entry(input)))
                fetch_owe(ctx, deliver, &req);
            JS_FreeValue(ctx, deliver);
        }
        JS_FreeCString(ctx, u);
    }
 done:
    free(abs);
    JS_FreeCString(ctx, m_integrity);
    JS_FreeCString(ctx, m_method);
    JS_FreeCString(ctx, m_dest);
    JS_FreeCString(ctx, m_cred);
    JS_FreeCString(ctx, m_ref);
    JS_FreeCString(ctx, m_refpol);
    JS_FreeValue(ctx, resolving[0]);
    JS_FreeValue(ctx, resolving[1]);
    JS_FreeValue(ctx, call);
    return promise;
}

/* fetch() performs §5.4's constructor steps inline, since the request never becomes a Request object. `init` is
   the converted RequestInit, from the table that the constructor declares (request_init_members), so nothing
   below reads the page's object. Every throw becomes a rejection, by idl_returns_promise (Web IDL §3.7.7). */

#define FETCH_STAGES(X) \
    X(FETCH_URL = IDL_STEP_FIRST, \
      "Fetch §5.4 new Request(input, init) steps 5-6 (the request's URL: the input Request's own, or the " \
      "USVString input itself)") \
    X(FETCH_URL_STR,  "Web IDL §3.2.12 USVString (converting a non-Request `input` to its USVString — the " \
                      "union's other member, which runs the page's own toString)") \
    X(FETCH_GROUND,   "Fetch §5.4 new Request(input, init) step 5 over an unknown input whose bytes open its " \
                      "host (the URL parsed from its example, or another value the attacker's server answers)") \
    X(FETCH_RECORD,   "Fetch §5.4 new Request(input, init) steps 10-27 (every member of the converted " \
                      "RequestInit applied to the request record, with the TypeErrors those steps state)") \
    X(FETCH_HEADERS,  "Fetch §5.4 new Request(input, init) steps 32.2-33 (the header fill under the guard step " \
                      "32 chose)") \
    X(FETCH_BODY,     "Fetch §5.4 new Request(input, init) steps 35-39 (a body on GET or HEAD is a TypeError; " \
                      "extract init[\"body\"] and its Content-Type; a stream body needs `duplex` and a mode)") \
    X(FETCH_CALL,     "Fetch §5.6 Fetch methods' fetch(input, init) steps 4 and 12 (an already-aborted signal, " \
                      "then fetch given request — the endpoint the flow parks on until the host answers)") \
    X(FETCH_GUARD,    "Fetch §5.4 new Request(input, init) step 32.1 (under a \"no-cors\" mode, a method that is " \
                      "not a CORS-safelisted method is a TypeError; an unknown method forks)")
enum { FETCH_STAGES(JS_STEP_STAGE_ENUM) };
#define FETCH_GROUND_OP "Fetch §5.4 step 5 (the unknown input is its example, or another value)"
static const char *const js_fetch_steps[] = { FETCH_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* The realm fetch() runs in, its receiver's: Web IDL §3.7.7 Operations takes the global of a missing receiver,
   and Chrome takes the request's client, its base URL and the promise from the receiver too, so
   `other.fetch(u)` is the other window's request.

   A receiver whose navigable is gone answers NULL with a TypeError pending. §5.6 has no such step; Chrome 155
   rejects on the line after the iframe's removal. It is asked at each stage that reads the client, since page
   code between them can remove the frame. */
static JSContext *fetch_receiver_realm(JSContext *ctx, JSValueConst this_val)
{
    JSValueConst nav;

    if (realm_global_is_worker(ctx)) {
        /* A worker realm's code can reach one WorkerGlobalScope, its own. */
        JSValue g = JS_GetGlobalObject(ctx);
        bool own = JS_IsUndefined(this_val) || JS_IsNull(this_val) || JS_IsStrictEqual(ctx, this_val, g);

        JS_FreeValue(ctx, g);
        if (own) return ctx;
        JS_ThrowTypeError(ctx, "Failed to execute 'fetch' on 'WorkerGlobalScope': Illegal invocation");
        return NULL;
    }
    nav = window_proxy_this_navigable(ctx, this_val);
    if (JS_IsUninitialized(nav)) return NULL;
    switch (window_proxy_document_state(window_proxy_doc(nav))) {
    case WP_DOC_ACTIVE:
    case WP_DOC_INITIAL:
        if (window_proxy_navigable_null(ctx, nav)) {
            JS_ThrowTypeError(ctx, "Failed to execute 'fetch' on 'Window': the receiver's document is not "
                                   "fully active");
            return NULL;
        }
        return window_proxy_realm(ctx, nav);
    case WP_DOC_DESTROYED:
    case WP_DOC_REPLACED:
    case WP_DOC_NO_NAVIGABLE:
        JS_ThrowTypeError(ctx, "Failed to execute 'fetch' on 'Window': the receiver's document is not active");
        return NULL;
    case WP_DOC_REMOTE:
        break;
    }
    DFAIL("fetch() reached its algorithm with a receiver whose document is in another instance — HTML §7.2.1.1's "
          "security check refuses a cross-origin receiver before this, and one instance is one origin");
    JS_ThrowTypeError(ctx, "Failed to execute 'fetch' on 'Window': the receiver is in another agent cluster");
    return NULL;
}

static int js_fetch_step_1(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                           JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSFetchState *s = st;
    JSValueConst input = argc > 0 ? argv[0] : JS_UNDEFINED;
    JSValueConst init  = argc > 1 ? argv[1] : JS_UNDEFINED;
    HeadersGuard guard;
    HeaderList hl = { 0 };   /* the header list as the surface and the host are shown it */
    int r, prov, driven;
    const char *body_bytes = NULL;
    size_t body_bytes_len = 0;
    BodyContent body_kind = BODY_NONE;

    if (hdr->stage == FETCH_URL) {
        if (!s->captured) {
            if (!fetch_receiver_realm(ctx, hdr->this_val)) {
                JS_FreeValue(ctx, cb_result);
                return -1;
            }
            s->captured = 1;
            /* One ask for each world whose call reached this body. A copy that a fork made after this line does
               not come here (solver/endpoint.h). */
            endpoint_fetch_edge_began();
            s->input = JS_DupValue(ctx, input);
            s->url = s->req_url = s->body_mime = JS_UNDEFINED;
            s->hdrs = header_pairs_new(ctx);
            request_record_init(&s->rec);
        }
        /* §5.4 steps 5 and 6. The arm of `Request or USVString` is a brand test, since an unknown URL is
           carried as an object. A Request's URL is read off its record, and not through its `url` attribute. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->url = request_is(input) ? request_url(ctx, input) : JS_DupValue(ctx, input);
        s->ground = 1;
        hdr->stage = FETCH_URL_STR;
    }
    if (hdr->stage == FETCH_URL_STR) {
        /* ToString on a page's object runs the page's code. An unknown stays as it is, since converting it
           would lose its source. */
        if (JS_IsObject(s->url) && !concolic_is(s->url)) {
            JSValue str;
            /* An object may answer an unknown, as a URL over an unknown record does. */
            r = step_tostring_carry_run(ctx, hdr, s->url, cb_result, &str, out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return -1;
            JS_FreeValue(ctx, s->url);
            s->url = str;
        } else {
            JS_FreeValue(ctx, cb_result);
        }
        cb_result = JS_UNDEFINED;
        hdr->stage = FETCH_GROUND;
    }
    if (hdr->stage == FETCH_GROUND) {
        /* An unknown address is grounded on its example below, the world this session observed. Where the
           input's own bytes leave the host open, the world where it is another value runs as well: the attacker
           chooses the server, and its reply. Outcome 0 is the example's. */

        /* Named residual. Not covered: the same two worlds for a Request input and for XMLHttpRequest's open(),
           which ground on the example alone. Next diff builds: this question asked there. Absence shows as: an
           XMLHttpRequest whose host the fragment decides, with no attacker-server search over its reply. */
        JSContext *rctx = fetch_receiver_realm(ctx, hdr->this_val);
        int arm;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        if (!rctx) return -1;
        if (!request_is(s->input) && concolic_is(s->url) &&
            url_unknown_host_open(ctx, s->url, document_base_url(rctx))) {
            JSValue ex = concolic_example(ctx, s->url);
            bool has_example = JS_IsString(ex);

            JS_FreeValue(ctx, ex);
            if (has_example) {
                r = step_fork_run(ctx, hdr, s->url, FETCH_GROUND_OP, 2, 0, &arm);
                if (r) return r;
                s->ground = arm == 0;
            }
        }
        hdr->stage = FETCH_RECORD;
    }
    if (hdr->stage == FETCH_RECORD) {
        JSContext *rctx = fetch_receiver_realm(ctx, hdr->this_val);

        if (!rctx) {
            JS_FreeValue(ctx, cb_result);
            return -1;
        }
        /* §5.4 steps 10 to 27 (request.h). The declaration has converted every member. */

        /* Named residual. Not covered: a Request input's signal (step 6.3): this request follows init["signal"]
           alone. Next diff builds: step 29's list holding the input's signal where init["signal"] does not
           replace it, at the two reads of init["signal"] below. Absence shows as: a fetch of a Request whose
           own signal was aborted is sent. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* An example that does not parse grounds nothing, and the address stays unknown: step 5's TypeError is
           not every world's. */
        if (!request_is(s->input) && concolic_is(s->url) && s->ground) {
            JSValue ex = concolic_example(ctx, s->url);

            if (JS_IsString(ex)) {
                UrlRecord parsed;
                size_t n = 0;
                const char *in = JS_ToCStringLen(ctx, &n, ex);

                CHECK(in != NULL, "OOM reading an address's example for Fetch §5.4 step 5");
                url_record_init(&parsed);
                if (fetch_parse_url(rctx, &parsed, in, n) &&
                    !(parsed.username && *parsed.username) && !(parsed.password && *parsed.password)) {
                    char *ser = url_serialize(&parsed, /*exclude_fragment*/ false);
                    JSValue v;

                    CHECK(ser != NULL, "OOM serializing an address's example for Fetch §5.4 step 5");
                    v = JS_NewString(ctx, ser);
                    free(ser);
                    CHECK(!JS_IsException(v), "OOM holding an address's example for Fetch §5.4 step 5");
                    JS_FreeValue(ctx, s->req_url);
                    s->req_url = v;
                }
                url_record_free(&parsed);
                JS_FreeCString(ctx, in);
            }
            JS_FreeValue(ctx, ex);
        }
        /* A Request grounded its own unknown URL at its construction. */
        if (request_is(s->input) && concolic_is(s->url)) {
            const char *grounded = NULL;

            request_url_unknown(s->input, &grounded);
            if (grounded) {
                JSValue v = JS_NewString(ctx, grounded);

                CHECK(!JS_IsException(v), "OOM holding a Request's grounded URL for Fetch §5.4 step 6");
                JS_FreeValue(ctx, s->req_url);
                s->req_url = v;
            }
        }
        if (!request_is(s->input) && !concolic_is(s->url)) {
            UrlRecord parsed;
            size_t n = 0;
            const char *in = JS_ToCStringLen(ctx, &n, s->url);
            char *ser;
            JSValue v;
            int bad;

            if (!in) return -1;
            bad = request_parse_input_url(rctx, in, n, &parsed);
            JS_FreeCString(ctx, in);
            if (bad < 0) return -1;
            ser = url_serialize(&parsed, /*exclude_fragment*/ false);
            url_record_free(&parsed);
            CHECK(ser != NULL, "OOM serializing Fetch §5.4 step 5's parsed URL");
            v = JS_NewString(ctx, ser);
            free(ser);
            if (JS_IsException(v)) return -1;
            JS_FreeValue(ctx, s->req_url);
            s->req_url = v;
        }
        /* A fork over an unknown method re-enters this stage at its top, and `rec` is initialized again. */
        r = request_init_apply(rctx, hdr, &s->init_forks, init, request_record_of(s->input), &s->rec);
        if (r != 0) return r;
        /* §5.4 step 12's copy of the input's header list, under this request's guard as step 33.4 appends it.
           init["headers"] replaces it. */
        if (request_is(s->input)) {
            JSValue hv = idl_dict_get(ctx, init, "headers");
            bool given = !JS_IsUndefined(hv);

            JS_FreeValue(ctx, hv);
            if (!given &&
                header_pairs_append_guarded(ctx, s->hdrs,
                                            request_str_is(ctx, s->rec.mode, "no-cors")
                                                ? HEADERS_GUARD_REQUEST_NO_CORS : HEADERS_GUARD_REQUEST,
                                            headers_pairs_of(request_headers(s->input))) < 0)
                return -1;
        }
        headers_fill_init(&s->fill);
        hdr->stage = FETCH_GUARD;
    }

    /* §5.4 steps 31 and 32's guard, by the mode. */
    DCHECK(JS_IsString(s->rec.mode) && (JS_IsString(s->rec.method) || concolic_is(s->rec.method)),
           "the fetch machine reached §5.4 step 32 with an unfilled request record — every stage from here on "
           "reads the mode and the method, and request_init_apply fills both or fails, so a record with "
           "neither means a stage transition skipped FETCH_RECORD rather than a member being absent. The test "
           "is for a STRING and not for a non-null pointer: a record these stages reach before FETCH_RECORD "
           "holds JS_UNDEFINED, and one whose holder was allocated zeroed holds the integer 0");
    guard = request_str_is(ctx, s->rec.mode, "no-cors") ? HEADERS_GUARD_REQUEST_NO_CORS : HEADERS_GUARD_REQUEST;

    if (hdr->stage == FETCH_GUARD) {
        /* §5.4 step 32.1. A stage of its own, because it can fork over an unknown method and the header fill
           after it parks. */
        bool safelisted = true;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        if (guard == HEADERS_GUARD_REQUEST_NO_CORS) {
            r = request_method_in_step(ctx, hdr, s->rec.method, REQUEST_METHOD_CORS_SAFELISTED, &safelisted);
            if (r > 0) return r;
        }
        if (!safelisted) {
            JS_ThrowTypeError(ctx, "a fetch with mode \"no-cors\" must use a CORS-safelisted method");
            return -1;
        }
        hdr->stage = FETCH_HEADERS;
    }
    if (hdr->stage == FETCH_HEADERS) {
        {
            JSValue hv = idl_dict_get(ctx, init, "headers");
            r = headers_fill_run(ctx, hdr, &s->fill, hv, s->hdrs, guard, cb_result, out_cb, out_argc);
            JS_FreeValue(ctx, hv);
        }
        if (r > 0) return r;
        if (r < 0) return -1;
        cb_result = JS_UNDEFINED;
        hdr->stage = FETCH_BODY;
    }
    if (hdr->stage == FETCH_BODY) {
        JSValue bv = idl_dict_get(ctx, init, "body");
        bool init_body = !JS_IsUndefined(bv) && !JS_IsNull(bv);
        const BodyState *input_body = request_is(s->input) ? request_body(s->input) : NULL;

        if (input_body && !input_body->has) input_body = NULL;
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* §5.4 step 35, for the body of init or of the input. */
        if (init_body || input_body) {
            bool get_head = false;

            /* Before this stage writes anything, because a fork re-enters it at its top. */
            r = request_method_in_step(ctx, hdr, s->rec.method, REQUEST_METHOD_GET_OR_HEAD, &get_head);
            if (r > 0) { JS_FreeValue(ctx, bv); return r; }
            if (get_head) {
                JS_FreeValue(ctx, bv);
                JS_ThrowTypeError(ctx, "a fetch with a GET or HEAD method cannot have a body");
                return -1;
            }
        }
        if (init_body) {
            char *mime = NULL;
            /* §5.2 refuses a stream where keepalive is true. */
            if (body_extract(ctx, &s->body, bv, s->rec.keepalive != 0, &mime) < 0) {
                free(mime);
                JS_FreeValue(ctx, bv);
                return -1;
            }
            /* Appended below, once the header list is asked. */
            JS_FreeValue(ctx, s->body_mime);
            s->body_mime = mime ? JS_NewString(ctx, mime) : JS_UNDEFINED;
            free(mime);
            /* Only §5.2's ReadableStream arm leaves the source null. §5.4 step 39 then needs `duplex`, whose
               one value the conversion has checked, and the mode "same-origin" or "cors". */
            if (s->body.source_null) {
                JSValue dv = idl_dict_get(ctx, init, "duplex");
                bool has_duplex = !JS_IsUndefined(dv);

                JS_FreeValue(ctx, dv);
                if (!has_duplex) {
                    JS_FreeValue(ctx, bv);
                    JS_ThrowTypeError(ctx, "a fetch with a ReadableStream body must set duplex to \"half\"");
                    return -1;
                }
                if (!request_str_is(ctx, s->rec.mode, "same-origin") &&
                    !request_str_is(ctx, s->rec.mode, "cors")) {
                    JS_FreeValue(ctx, bv);
                    JS_ThrowTypeError(ctx, "a fetch with a ReadableStream body must have mode \"same-origin\" "
                                           "or \"cors\"");
                    return -1;
                }
            }
        }
        JS_FreeValue(ctx, bv);
        if (!init_body && input_body) {
            bool locked = false;

            /* Step 39.2. */
            if (input_body->source_null && !request_str_is(ctx, s->rec.mode, "same-origin") &&
                !request_str_is(ctx, s->rec.mode, "cors")) {
                JS_ThrowTypeError(ctx, "a fetch with a ReadableStream body must have mode \"same-origin\" "
                                       "or \"cors\"");
                return -1;
            }
            /* Step 41.1: the body is unusable (§2.2.4). */
            readable_stream_query(input_body->stream, NULL, &locked);
            if (input_body->used || readable_stream_disturbed(input_body->stream) || locked) {
                JS_ThrowTypeError(ctx, "a Request whose body is disturbed or locked cannot be fetched");
                return -1;
            }
            /* Step 41.2, which leaves the input's body disturbed. */
            if (body_create_proxy(ctx, s->input, input_body, &s->body) < 0)
                return -1;
        }
        hdr->stage = FETCH_CALL;
    }

    DCHECK(hdr->stage == FETCH_CALL,
           "the fetch machine was re-entered at a stage §5.4 and §5.6 do not have between them");
    JS_FreeValue(ctx, cb_result);
    JSContext *rctx = fetch_receiver_realm(ctx, hdr->this_val);
    if (!rctx) return -1;
    /* §5.6 step 4. init["signal"] gives the answer of §5.4 step 30's dependent signal, which takes the abort
       reason of an aborted source. A later abort is step 11's (js_fetch_abort_step). */
    {
        JSValue sig = idl_dict_get(ctx, init, "signal");

        if (abort_signal_aborted(ctx, sig)) {
            JSValue reason = abort_signal_reason(ctx, sig);

            JS_FreeValue(ctx, sig);
            JS_Throw(ctx, reason);
            return -1;
        }
        JS_FreeValue(ctx, sig);
    }
    /* §5.4 step 37.4. */
    if (!JS_IsUndefined(s->body_mime)) {
        char *have = header_pairs_get(ctx, s->hdrs, "Content-Type");
        const char *m = have ? NULL : JS_ToCString(ctx, s->body_mime);
        if (m) { header_pairs_append(ctx, s->hdrs, "Content-Type", m); JS_FreeCString(ctx, m); }
        free(have);
    }
    body_kind = body_state_content(&s->body, &body_bytes, &body_bytes_len);
    /* Named residual. Not covered: a stream body, whose bytes are in the stream while the park takes bytes.
       Next diff builds: the full read of the stream as a stage of this machine, before this point. Absence
       shows as: `fetch(u, {method: "POST", body: stream, duplex: "half"})` stops a dev build, and a release
       build lists it with an empty body and never sends it. */
    DCHECK(body_kind != BODY_STREAM,
           "fetch() reached the host edge with a STREAM-BACKED request body: Fetch §5.2's ReadableStream arm leaves "
           "the bytes in the stream and this edge takes bytes. Build the full read as a stage of this machine "
           "(acquire a reader, read to the end, accumulate) and park with those bytes");
    /* One answer for the request and the sub-requests in its body, which one act composed. */
    prov = engine_prov_of_running_path();
    driven = engine_driven_of_running_path();
    header_pairs_state(ctx, s->hdrs, &hl);
    {
        /* The surface's own form of the header list, which does not know HeaderList. */
        EndpointHeader *eh = NULL;
        int i;
        EndpointBody eb = endpoint_body(NULL, NULL, 0, EPB_UNSTATED);
        const EndpointBody *ebp = NULL;
        EndpointBodySpan *espan = NULL;
        int nespan = 0;
        char *body_ct = NULL;
        const char *ext_mime = NULL;   /* step 37.4's type, used only where the list names none */
        if (hl.n) {
            eh = js_malloc(ctx, sizeof(*eh) * (size_t)hl.n);
            if (!eh) { header_list_free(&hl); return -1; }
            for (i = 0; i < hl.n; i++) {
                eh[i].name = hl.e[i].name;
                eh[i].value = hl.e[i].value;
                eh[i].root = hl.e[i].root;
            }
        }
        /* An unknown body contributes its display shape, whose fields the surface parses: `{"id":"{state}.id"}`
           names `id`. */
        if (body_kind == BODY_BYTES || body_kind == BODY_SHAPE) {
            body_ct = header_list_get(&hl, "content-type");
            if (!body_ct && !JS_IsUndefined(s->body_mime)) ext_mime = JS_ToCString(ctx, s->body_mime);
            const BodySpan *bs = body_state_spans(&s->body, &nespan);

            eb.mime = body_ct ? body_ct : ext_mime;
            eb.bytes = body_bytes;
            eb.len = body_bytes_len;
            if (nespan > 0) {
                int k;

                espan = js_malloc(ctx, sizeof(*espan) * (size_t)nespan);
                if (!espan) {
                    free(body_ct);
                    if (ext_mime) JS_FreeCString(ctx, ext_mime);
                    js_free(ctx, eh);
                    header_list_free(&hl);
                    return -1;
                }
                for (k = 0; k < nespan; k++) {
                    espan[k].off = bs[k].off;
                    espan[k].len = bs[k].len;
                    espan[k].shape = bs[k].shape;
                    espan[k].example = bs[k].example;
                    espan[k].root = bs[k].root;
                    espan[k].ident = bs[k].ident;
                }
            }
            eb.span = espan;
            eb.nspan = nespan;
            /* What the bytes are: the shape of an unknown, a block with unknown parts, or what is sent. A block
               with unknown parts is no payload, since the bytes of a part without an example are ones that
               nobody wrote. A shape has no parts, which the surface asserts. */
            eb.kind = body_kind == BODY_SHAPE ? EPB_SHAPE : (nespan > 0 ? EPB_EXAMPLE : EPB_SENT);
            /* the unknown that a shape spells */
            eb.root = body_kind == BODY_SHAPE ? concolic_root_c(s->body.unknown) : NULL;
            ebp = &eb;
        }
        /* Counts the offer and not the record, which the surface may suppress. */
        DCHECK(!s->offered,
               "a fetch state reached §5.6 step 12 twice — this stage does not park, so a second arrival is a "
               "re-entry the machine's own stage assert did not refuse, and the edge census would count one "
               "construction as two offers while the surface merged the second address into the first");
        s->offered = 1;
        endpoint_fetch_edge_offered();
        {
            /* An unknown method is named by its display shape. */
            const char *em = concolic_is(s->rec.method) ? concolic_name_cstr(ctx, s->rec.method)
                                                        : JS_ToCString(ctx, s->rec.method);
            const char *ec;
            CHECK(em != NULL, "OOM borrowing §2.2.5's method for the @H surface's endpoint identity");
            DCHECK(JS_IsString(s->rec.credentials), "a fetch reached §5.6 step 12 with no credentials mode on its "
                                                    "request record — §5.4 sets one on every Request");
            ec = JS_ToCString(ctx, s->rec.credentials);
            CHECK(ec != NULL, "OOM borrowing §2.2.5's credentials mode for the @H surface");
            endpoint_record(rctx, em, s->url, eh, hl.n, ebp, prov, driven, EPD_FETCH,
                            fetch_credentials_of_token(ec));
            JS_FreeCString(ctx, ec);
            JS_FreeCString(ctx, em);
        }
        if (ext_mime) JS_FreeCString(ctx, ext_mime);
        free(body_ct);
        js_free(ctx, espan);
        js_free(ctx, eh);
    }
    /* A batch request's body names requests that the page composed too (`multipart/mixed`), each recorded with
       this request's provenance. A shape is not parsed for them: its addresses would be the shape's. */
    multipart_batch_learn(rctx, &hl, s->body_mime,
                          body_kind == BODY_BYTES ? body_bytes : NULL,
                          body_kind == BODY_BYTES ? body_bytes_len : 0, prov, driven);
    /* §5.4 step 30's signal, so that the abort steps run after the listeners of init["signal"]. Its test cannot
       fork here, since step 4 asked the same operand. */
    {
        JSValue isig = idl_dict_get(ctx, init, "signal");
        JSValue rsig = JS_UNDEFINED;
        /* An unknown body is sent as its example, read now, since an arm may have contradicted it after the
           extraction. The surface keeps the shape. */

        /* Named residual. Not covered: an example that is `undefined` or `null`, whose world sends no body and
           no extracted type. Next diff builds: that request stated at the park as grounded. Absence shows as: a
           POST of a field that the page reads as absent, listed with the body class `unknown` and never sent. */
        size_t ground_len = 0;
        char *ground = body_kind == BODY_SHAPE ? body_state_example_bytes(ctx, &s->body, &ground_len) : NULL;
        FetchBodyClass cls = fetch_body_class_of(&s->body, ground != NULL);

        if (abort_signal_is(ctx, isig)) rsig = abort_signal_dependent_new(rctx, (JSValueConst *)&isig, 1);
        JS_FreeValue(ctx, isig);
        *presult = fetch_park(rctx, s->url, s->req_url, &s->rec, s->input, &hl,
                              ground ? ground : body_bytes, ground ? ground_len : body_bytes_len, cls, rsig);
        js_free(ctx, ground);
        JS_FreeValue(ctx, rsig);
    }
    header_list_free(&hl);
    if (JS_IsException(*presult)) { *presult = JS_UNDEFINED; return -1; }
    return 0;
}

/* Records the stage that the state stands at, for `release`. It is written after the body ran, because the
   stages fall through. */
static int js_fetch_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                         JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    int r = js_fetch_step_1(ctx, hdr, st, argc, argv, cb_result, presult, out_cb, out_argc);

    ((JSFetchState *)st)->stage_at = hdr->stage;
    return r;
}

static const IdlStepDecl js_fetch_decl = {
    js_fetch_step, sizeof(JSFetchState), js_fetch_visit, js_fetch_release,
    "Fetch §5.6 Fetch methods' fetch(input, init), performing §5.4 new Request(input, init) inline",
    js_fetch_steps,
    /* throws propagate to the caller */
    0
};


/* §5.6's member, on the global of a Window and on WorkerGlobalScope.prototype (idl_global_member_target). */
static void fetch_install_realm(JSContext *ctx)
{
    JSValue global = JS_GetGlobalObject(ctx), target;

    DCHECK(g_fetch_stepid >= 0, "fetch was installed into a realm before fetch_init declared it");
    target = idl_global_member_target(ctx, global, "fetch");
    idl_install_method(ctx, target, "fetch", g_fetch_stepid);
    JS_FreeValue(ctx, target);
    JS_FreeValue(ctx, global);
}

void fetch_init(JSContext *ctx)
{
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(g_fetch_rt == NULL || g_fetch_rt == rt,
           "fetch was declared into a second runtime — its step ids belong to the first, and one WASM "
           "instance is one document");
    DCHECK(g_fetch_stepid < 0, "fetch_init ran twice — §5's machines are declared once per AGENT");
    /* The table that names this machine's stages to the endpoint edge census, and the name by which a program
       calls it. */
    endpoint_fetch_edge_declare("fetch", js_fetch_steps, IDL_STEP_FIRST);
    g_fetch_rt = rt;
    g_deliver_stepid = JS_RegisterStepDef(rt, &js_fetch_deliver_def);
    g_abort_stepid = JS_RegisterStepDef(rt, &js_fetch_abort_def);
    g_body_stepid = JS_RegisterStepDef(rt, &js_fetch_body_def);
    /* A body is a stream, so Streams is declared with it. */
    readable_stream_init(ctx);
    response_init(ctx);
    headers_init(ctx);
    request_init(ctx);
    /* §5.6's `[NewObject] Promise<Response> fetch(RequestInfo input, optional RequestInit init = {})`, over the
       constructor's own table of members. `input` is IDL_ANY, since FETCH_URL resolves the union by its brand. */
    {
        int nmembers = 0;
        const IdlDictMember *members = request_init_members(&nmembers);
        static const IdlArgType FETCH_ARGS[2] = { IDL_ANY, IDL_DICT };

        g_fetch_stepid = idl_method_id_step(ctx, FETCH_ARGS, 2, members, nmembers, &js_fetch_decl, 0);
        idl_optional_from(1);
        idl_iface_brand(abort_signal_class());   /* RequestInit's one interface-typed member */
        idl_returns_promise();
    }
    agent_state_id("fetch", &g_fetch_stepid, "Fetch §5.6 Fetch methods' machine, and the declaration latch");
    agent_state_id("fetch", &g_deliver_stepid, "the reply-delivery machine every parked fetch closes over");
    agent_state_ptr("fetch", &g_fetch_rt, "the runtime §5.6's step definitions are registered in");
    /* After `worker_global_scope`, whose object the install reads. */
    realm_declare_intrinsic(fetch_install_realm);
}

/* The interfaces that fetch_init declares have their own releases. */
void fetch_free(JSRuntime *rt)
{
    (void)rt;
    g_fetch_stepid = -1;
    g_deliver_stepid = -1;
    g_abort_stepid = -1;
    g_body_stepid = -1;
    g_fetch_rt = NULL;
    reply_source_free();   /* the rows that Response and XMLHttpRequest declared */
}

