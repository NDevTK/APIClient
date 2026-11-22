/* THE FETCH API — Blink core/fetch, as a STEP MACHINE.
 *
 * `fetch(input, init)`: the request's URL comes from `input` (a USVString, or a Request whose `url` attribute
 * names it) and its method from `init.method`, defaulting to GET. Every request forced execution reaches
 * funnels one endpoint into the @H surface, whether or not it ever fires — that is the tool's headline output,
 * and endpoint_record owns the shape/literal decision.
 *
 * IT IS A STEP MACHINE BECAUSE ITS ARGUMENTS ARE THE PAGE'S OBJECTS. Both IDL reads are ordinary [[Get]]s on
 * values the page supplied, so each is one accessor or Proxy trap away from being the page's code — and running
 * that from a C builtin with no flow base is what the engine's twelve internal-method entries abort on. The
 * first version of this file read them with JS_GetPropertyStr and aborted on
 * `fetch(new Proxy({url:"/q"}, {get(){}}))` immediately. Each read is a REQUEST now: the machine parks, the
 * trap runs on the tramp where it can suspend and fork, and the machine is re-entered with the answer.
 *
 * IT DOES NOT FETCH. SECURITY.md puts every byte of network behind the trusted safeFetch chokepoint the sandbox
 * cannot reach, so the promise is PENDING and the URL goes on the flow's own register: the trusted host fetches
 * it, qjs_provide fills the entry, and the flow's continuation resumes with the body. The flow cannot finish
 * while a reply is owed, which is what keeps reply-gated code reachable. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/concolic.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "solver/endpoint.h"
#include "solver/engine.h"     /* the ONE composition of what a request this running code builds is evidence of */
#include "solver/multipart_batch.h"
#include "solver/reply_bytes.h"   /* a reply body is stored once by content */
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
#include "core/byte_reader.h"   /* Infra's parse JSON from bytes, shared with `Response.json()` */
#include "core/fetch/response.h"
#include "core/fetch/reply_source.h"   /* the one spelling of a reply's source identity */
#include "core/url/origin.h"           /* §4.1's response tainting against this agent's origin */
#include "core/streams/readable_stream.h"
#include "core/fetch/request.h"
#include "core/dom/abort.h"    /* §5.6 step 4's already-aborted signal, and RequestInit's one interface brand */
#include "core/idl_args.h"     /* §5.6's IDL, declared rather than hand-rolled — see fetch_init */
#include "core/realm.h"        /* the realm-kind answer the receiver resolution and the install read */
#include "solver/reclaim.h"
#include "solver/reply_body.h"   /* a streamed head's body source and its parks */
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* The id JS_RegisterStepDef handed this runtime, and the two IDL attribute names the machine reads by. Atoms
   belong to a runtime, and SECURITY.md gives this build one WASM instance per DOCUMENT — one runtime — so these
   are that runtime's. The DCHECK at install is what makes a second one impossible rather than merely unlikely. */
static const FetchProvider *g_provider;
/* The body-piece machine's id (below), which the head delivery above it mints closures of. */
static int g_body_stepid;

/* §4.4's URL parse, against HTML's API base URL. Both of Fetch's entry points that take a URL STRING come
   here, so a relative endpoint — which is how a bundle names its own API — resolves the same way from both.
   A document with no address has no base, and the parse is then absolute-only: that is the honest answer for a
   platform-less build rather than a base this component invented. */
bool fetch_parse_url(JSContext *ctx, UrlRecord *rec, const char *url, size_t len)
{
    /* THE BASE IS THE READING REALM'S DOCUMENT BASE URL, asked of the Document rather than of a module-static
       copy. HTML says "the current settings object's API base URL", which §8.1.5.1 defines as "the current
       BASE URL of window's associated Document" — §2.4.3's document base URL, so a page shipping
       `<base href="/app/v2/">` moves every `fetch("api/users")` in it and this is the line that carries that.
       With one realm per same-origin document the current settings object is whichever realm is running: an
       opener and a popup have two, and one stored copy answers with whichever installed last. */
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

/* FETCH §2.2.5 "Requests"' DESTINATION TYPE, ENUMERATED — see fetch.h for why it is an export of THIS
   component rather than a `static` in one of its three consumers. The list is the standard's, in the
   standard's order: "the empty string, `audio`, `audioworklet`, `document`, `embed`, `font`, `frame`,
   `iframe`, `image`, `json`, `manifest`, `object`, `paintworklet`, `report`, `script`, `serviceworker`,
   `sharedworker`, `style`, `text`, `track`, `video`, `webidentity`, `worker`, or `xslt`".
   `fetch` IS NOT IN IT, and that absence is the whole reason §2.2.7 "Miscellaneous" has to define a POTENTIAL
   destination separately ("`fetch` or a destination which is not the empty string") and a translation from one
   to the other. A caller holding an `as`-attribute keyword holds a potential destination, not a destination. */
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

/* FETCH §2.2.5 "Requests"' SCRIPT-LIKE, ENUMERATED — see fetch.h for why it is an export. The list is the
   standard's own sentence: "A request's destination is script-like if it is `audioworklet`, `paintworklet`,
   `script`, `serviceworker`, `sharedworker`, or `worker`."
   IT IS A STRICT SUBSET OF THE TABLE ABOVE AND IS NOT DERIVED FROM IT, because the two answer different
   questions: `document` and `style` are destination types and are not script-like, and `xslt` is a
   destination type that CAUSES script execution and is still not script-like (§2.2.5's note). A predicate
   written as `a destination type that is not data` would be a third reading of a rule neither list states. */
bool fetch_is_script_like(const char *destination)
{
    static const char *const SCRIPT_LIKE[] = {
        "audioworklet", "paintworklet", "script", "serviceworker", "sharedworker", "worker"
    };
    size_t i;

    /* THE SAME REFUSAL THE PREDICATE ABOVE MAKES: a request with no destination is a caller that has not read
       §2.2.5 — every request has one and the EMPTY STRING is a destination, never the absence of one. It is a
       `false` rather than an assert for the same reason: this answers a question ABOUT a string, and the
       callers that must not be handed a null one assert that where the field is read. */
    if (!destination) return false;
    for (i = 0; i < sizeof SCRIPT_LIKE / sizeof *SCRIPT_LIKE; i++)
        if (!strcmp(destination, SCRIPT_LIKE[i])) return true;
    return false;
}

/* FETCH §2.2.5 "Requests"' CREDENTIALS MODE, IN THE TWO DIRECTIONS ONE MAPPING GOES — see core/fetch/fetch.h
   for why the domain is an enum and the wire spelling is only here. The three words are §2.2.5's own: "A
   request has an associated credentials mode, which is `omit`, `same-origin`, or `include`. Unless stated
   otherwise, it is `same-origin`." */
const char *fetch_credentials_token(FetchCredentialsMode m)
{
    switch (m) {
    case FETCH_CREDENTIALS_OMIT:        return "omit";
    case FETCH_CREDENTIALS_SAME_ORIGIN: return "same-origin";
    case FETCH_CREDENTIALS_INCLUDE:     return "include";
    case FETCH_CREDENTIALS_UNPLACED:    break;
    }
    /* A GUARD OVER A DOMAIN THIS ENGINE ENUMERATES, and fatal rather than dev-only because the alternative in
       release is not a wrong word but an UNINITIALISED one: the caller is about to state a credential fact to
       the party that decides from it. `_UNPLACED` reaches here only from a record whose producer never wrote
       the field, which `fetch_owe` refuses first — so this is the same refusal at the one entry that could be
       reached by a component that does not go through the seam. */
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

/* FETCH §2.2.5 "Requests"' MODE, spelled for the wire. The words are §2.2.5's own: "A request has an
   associated mode, which is `same-origin`, `cors`, `no-cors`, `navigate`, `websocket`, or `webtransport`."
   Fatal on `_UNPLACED` for `fetch_credentials_token`'s reason: the trusted zone decides from this word whether
   the reply may be read by the page at all. */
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

/* Referrer Policy §3 "Referrer Policies": the empty string, "no-referrer", "no-referrer-when-downgrade",
   "same-origin", "origin", "strict-origin", "origin-when-cross-origin", "strict-origin-when-cross-origin", or
   "unsafe-url". */
bool fetch_is_referrer_policy(const char *p)
{
    static const char *const POLICIES[] = {
        "", "no-referrer", "no-referrer-when-downgrade", "same-origin", "origin", "strict-origin",
        "origin-when-cross-origin", "strict-origin-when-cross-origin", "unsafe-url"
    };
    size_t i;

    if (!p) return false;
    for (i = 0; i < sizeof POLICIES / sizeof *POLICIES; i++)
        if (!strcmp(p, POLICIES[i])) return true;
    return false;
}

char *fetch_referrer_policy_of_response(const HeaderList *headers)
{
    char *value = header_list_get(headers, "referrer-policy");
    const char *policy = "";
    char *out, *p, *tok;
    bool ok = true;

    if (value) {
        /* "Let policy-tokens be the result of extracting header list values given `Referrer-Policy`": the
           `1#(policy-token / extension-token)` list of Referrer Policy §4.1, where an extension-token is
           `1*( ALPHA / "-" )`. A member outside that grammar makes the extraction a failure, which yields no
           tokens. "For each token in policy-tokens, if token is a referrer policy and token is not the empty
           string, then set policy to token": the last known one wins. */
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

/* FETCH §2.2.5 "Requests"' MODE, from the word §5.4's record holds. */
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

/* THE SAME SEAM, FOR A COMPONENT WHOSE OWN STANDARD SAYS "FETCH REQUEST" — see fetch.h. `value` is the second
   parameter the provider takes and is JS_UNDEFINED here for the reason it is at `fetch()`'s own call: the
   URL form of the park owes its answer to the host, and a value supplied up front is a reply nobody asked
   for.
   AND §4.3 SCHEME FETCH RUNS HERE, WHICH IS WHY THIS IS A SEAM AND NOT A FORWARDER. Every component whose
   standard says "fetch request" reaches the host through this one function, so this is the point at which the
   question "who answers these bytes" can be asked ONCE for all of them — and it was being asked at `fetch()`
   and at XMLHttpRequest and NOWHERE ELSE, so an `<img src="data:image/svg+xml,…">` and a
   `<link rel=preload>` of one went to the trusted zone, which can fetch nothing but an HTTP(S) scheme and
   answered a refusal the page cannot tell from a network failure. §4.3 answers it with a 200 out of bytes that
   were already in this address space, and `deliver` is exactly the processResponse steps that answer needs. */
/* FETCH §4.1 "Main fetch" STEP 6 — see core/fetch/fetch.h. It is a forwarder to Mixed Content §4.1 and
   nothing else, which is the point: the STEP is Fetch's and the ALGORITHM is that standard's, and a caller
   that reached into the other standard directly would be spelling Fetch's step ordering at its own site. */
char *fetch_main_upgrade(JSContext *ctx, const char *url, const char *destination, const char *initiator)
{
    DCHECK(url != NULL, "§4.1 step 6 was asked about a request with no address — every caller resolved one "
                        "before it built the request this step is about");
    DCHECK(destination != NULL,
           "§4.1 step 6 was asked about a request stating no DESTINATION — Mixed Content §4.1's step 1.4 "
           "is a "
           "membership test over it and decides this step's whole answer, so a request without one would be "
           "compared against a pointer nobody wrote");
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
    /* THE REPORTER IS THIS REALM, as at step 7: §2.4.2 reads "request's client's global object". */
    if (url_parse(&rec, url, strlen(url), NULL))
        policy_report_violations_for_request(csp_reporter(ctx), document_policy(ctx), &rec, destination,
                                             metadata, /*redirect count*/ 0);
    url_record_free(&rec);
}

/* FETCH §4.1 "Main fetch" STEP 7 — see core/fetch/fetch.h for why it is one component and what each caller
   owes it. The disjunction is written ONCE here; the four hand-written copies that stood at `fetch()`,
   §4.8.4.3.5, §4.6.8.20 and §3.5.2's send() are calls to it, and the fifth entry that had no copy at all —
   §4.12.1.1's `<script src>` — is reached through solver/engine.c's park. */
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
    /* AN UNPARSEABLE ADDRESS IS NOT BLOCKED BY THIS STEP, which is what all four copies did (each guarded its
       disjunction with `url_parse(...) && (...)`) and is kept because it is right: §4.1 step 7 asks about a
       request's URL, and a string that names none is a failure the caller's own algorithm answers. */
    /* THE MODE IS REFUSED WHERE IT IS UNSTATED, and this assert is the deliverable as much as the disjunct
       below is. The integrity-policy check's early-allow arm is a CONJUNCTION with the mode, so a producer
       that left it zero does not fail open here — it silently REFUSES a `<script src integrity crossorigin>`
       a browser loads, the element fires `error` instead of `load`, and this engine explores a path the real
       page never takes with an endpoint surface smaller than the real one. Nothing downstream would crash,
       which is exactly why the check has to be here. */
    DCHECK(mode != FETCH_MODE_UNPLACED,
           "§4.1 step 7 was asked about a request stating no MODE — Fetch §2.2.5 \"Requests\" gives every "
           "request one, and the fourth disjunct's early-allow arm is a conjunction with it, so an unstated "
           "mode is not a missing detail: it flips that arm and refuses a request carrying integrity metadata "
           "that a browser loads. State the mode the algorithm creating this request names (HTML §2.5.1's "
           "create a potential-CORS request answers it from the element's `crossorigin` state)");
    /* Mixed Content §4.4 step 1.4 reads "request's target browsing context has no parent browsing context"
       only for a `document` destination, a navigation request, whose client is a Window's; §4.3 decides a
       worker client from its own origin alone ("If settings' global object is a window" guards the ancestor
       walk). So the navigable is asked only there, and a worker client never reaches it. */
    if (!strcmp(destination, "document")) {
        DCHECK(!realm_global_is_worker(ctx),
               "a worker client stated a `document` destination — no algorithm a worker runs creates a "
               "navigation request, and Mixed Content §4.4 step 1.4's target browsing context is a navigable's");
        has_parent = !window_proxy_is_top_level(document_window_proxy(ctx));
    }
    url_record_init(&rec);
    /* THE DISJUNCTION IS §4.1 STEP 7'S AND IS WRITTEN AS ONE — bad port, MIXED CONTENT, Content Security
       Policy, and Subresource Integrity §3.8.2's Integrity Policy. ALL FOUR ARE ASKED HERE, and
       core/fetch/fetch.h keeps the shape of why the second of them landed last. This sentence named mixed
       content as STILL ABSENT while the call to it stood six lines below, which is the way an absence note
       fails: it closes the question, so nobody greps, and it outlives the thing it denies.
       C's `||` IS THE STANDARD'S OWN SHORT-CIRCUIT and not an optimisation: a request blocked by a bad port
       is a network error whatever a policy would have said, so the later checks are not merely redundant but
       are asked of a request the algorithm has already answered. */
    blocked = url_parse(&rec, url, strlen(url), NULL) &&
              (fetch_block_bad_port(&rec) == FETCH_PORT_BLOCKED ||
               /* MIXED CONTENT, THE SECOND DISJUNCT, ASKED OF THE ADDRESS STEP 6 HAS ALREADY REWRITTEN. This
                  component judges whatever `url` it is handed, so the ORDER is the caller's obligation and the
                  contract for it is stated at fetch_main_upgrade — a caller that judges the pre-upgrade
                  address refuses an `<img src="http://…">` on an https page that a browser loads, and nothing
                  crashes when it does.
                  Step 1.4's parent question is answered above. */
               mixed_content_should_block_fetching(ctx, &rec, destination, has_parent) ||
               /* THE REPORTER IS THIS REALM. §4.1.2 step 3.3.1 runs §5.5 "Report a violation" for every
                  policy that refuses, and §2.4.1 reads the GLOBAL OBJECT's url off it — `ctx` is the client
                  here for the same reason the line above gives about the URL parse and the policy container,
                  and is the global §2.4.2 means by "request's client's global object". */
               policy_should_block_request(csp_reporter(ctx), document_policy(ctx), &rec, destination,
                                           metadata, /*redirect count*/ 0) == CSP_REQUEST_BLOCKED ||
               integrity_policy_should_block_request(
                   ctx, policy_container_integrity_policy(document_policy(ctx)), &rec, destination,
                   metadata.integrity, metadata.integrity_len, mode) == INTEGRITY_POLICY_BLOCKED);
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
    /* AND ITS DESTINATION, ASSERTED HERE AS WELL AS AT THE PARK because THIS is where the component that
       dropped it is still on the stack. Fetch §2.2.5 "Requests" gives every request a destination, and the
       trusted zone decides from it whether the reply may be ingested as CODE — so a component that reaches
       this seam without one is not making a request that lacks the field, it is making one whose reply will be
       classified by silence. The EMPTY STRING is §2.2.5's own default and passes: what does not is NULL.
       AND IT IS THE ENUMERATION AND NOT MERELY PRESENCE, which is the correction. Asking only "is it there"
       admitted a word §2.2.5 does not define, and the consumers do not fail alike on one: CSP §6.8.1's
       trailing "Return connect-src" answers an unlisted row, the chokepoint's script-like predicate answers
       false for one, and the pending join aborts — so a component stating `fetch` (the `as` keyword, which
       §2.2.7 Miscellaneous translates to the EMPTY string and which is not a destination) reached three
       consumers, was right at two of them by accident, and killed a dev build at the third with the producing
       component long gone from the stack. Here it is still on it. */
    DCHECK(fetch_is_destination_type(req->destination),
           "a request was owed to the host stating a DESTINATION that is not one Fetch §2.2.5 Requests "
           "enumerates — §2.2.5 gives every request one (\"unless stated otherwise it is the empty string\") "
           "and the CORB class is read off it. State the destination the algorithm creating this request "
           "names (`image` at §4.8.4.3.5, `script` at §8.1.4.2, the empty string at §5.6's fetch()), and if "
           "you hold an `as`-attribute keyword run Fetch §2.2.7 Miscellaneous' translate a potential "
           "destination over it first — `fetch` is a POTENTIAL destination and not a destination");
    /* …AND ITS MODE, FOR THE SAME REASON AND WITH A SHARPER CONSEQUENCE. Fetch §2.2.5 "Requests" gives every
       request one, and unlike the destination — whose wrong value reaches three consumers that fail loudly at
       one of them — a wrong or unstated MODE fails at NONE of them: its single reader is §4.1 step 7's
       Integrity Policy disjunct, whose early-allow arm is a conjunction with it, so a zero silently refuses a
       request carrying integrity metadata that a browser loads. There is no downstream abort to catch it and
       no gate here that would notice a slightly smaller endpoint surface, which is why the guard is at the
       door rather than at the symptom. */
    DCHECK(req->mode != FETCH_MODE_UNPLACED,
           "a request was owed to the host without stating its MODE — Fetch §2.2.5 \"Requests\" gives every "
           "request one, and §4.1 step 7's Integrity Policy check reads it in a conjunction with the "
           "request's integrity metadata, so a request that does not say does not merely lose a detail: it "
           "takes the arm that REFUSES a `<script src integrity crossorigin>` a browser loads, with nothing "
           "downstream to crash. State the mode the algorithm creating this request names (HTML §2.5.1's "
           "create a potential-CORS request answers it from the element's `crossorigin` state — "
           "core/html/cors_settings_attribute.h; XHR states `cors`; §5.4's constructor `cors` for a request "
           "built from a string)");
    /* …AND ITS CREDENTIALS MODE, ASSERTED HERE FOR THE DESTINATION'S REASON EXACTLY: this is the last line at
       which the component that built the request is still on the stack. Fetch §2.2.5 "Requests" gives every
       request one, and the party that knows which is the algorithm that CREATED it — HTML §2.5.1
       "Terminology"'s create a potential-CORS request for an `<img>` and a `<link rel=preload>`, HTML §2.5.4
       "CORS settings attributes"' CORS settings attribute credentials mode for a `modulepreload`, §5.4
       "Request class"'s `RequestInit` for a `fetch()`. Those algorithms DISAGREE about the No CORS state, so
       there is no default this seam could supply that is right for more than one of its callers, and the zero
       is not a fourth state but a producer that stated nothing.
       THE ENGINE STATES AND THE ZONE DECIDES. This is not a credential policy and there is no `if` about it
       anywhere below: SECURITY.md puts SOP, CORS and credentials behind the trusted chokepoint, and what this
       assert buys that zone is a request it can decide ABOUT rather than one it has to guess at. */
    DCHECK(req->credentials != FETCH_CREDENTIALS_UNPLACED,
           "a request was owed to the host stating no CREDENTIALS MODE — Fetch §2.2.5 \"Requests\" gives every "
           "request one (\"unless stated otherwise, it is `same-origin`\") and the trusted zone decides the "
           "credential question from it, so a component that reaches this seam without one is not making a "
           "request that lacks the field, it is making one whose cookies are decided by silence. State the "
           "mode the algorithm creating this request names — core/html/cors_settings_attribute.h holds HTML "
           "§2.5.1's and §2.5.4's two answers over the element's `crossorigin` state, and they differ");
    /* §4.3 SCHEME FETCH, FIRST. A scheme this agent answers is answered here and the host is never told about
       it; only §4.3's "HTTP(S) scheme" arm reaches the provider. The blob URL entry is JS_UNDEFINED because no
       standard but §5.4's Request constructor has one to have captured (core/fetch/scheme_fetch.h). */
    if (scheme_fetch_answer(ctx, deliver, req, JS_UNDEFINED))
        return;
    g_provider->owe(ctx, deliver, JS_UNDEFINED, req);
}

static int    g_fetch_stepid = -1;
static JSRuntime *g_fetch_rt;   /* the runtime §5.6's step definitions are registered in */

typedef struct JSFetchState JSFetchState;
struct JSFetchState {
    /* §5.4 steps 5-6's URL, AS A VALUE — see the FETCH_URL_STR stage. It is not a `char *` and it is not on
       the §2.2.5 record beside the rest of the request, because a `fetch('/api/u?uid=' + state.id)` address is
       UNKNOWN EXTERNAL INPUT and a concolic cannot ride a `const char *`. That is also the one thing keeping
       §5.6 step 2's literal Request construction out of reach — request.h's residual states it. */
    JSValue   url;
    /* §5.4 step 5's parsed URL, serialized: the request's URL from that step on, whatever page code in the
       stages after it does to the document base URL. JS_UNDEFINED for a Request input (step 6 supplies the
       URL) and for a concolic whose example step 5 could not ground (fetch_park reads that as an address with
       no bytes). `url` stays the page's own value, which is what the endpoint surface reports. */
    JSValue   req_url;
    JSValue   input;    /* the argument ITSELF — a Request carries a captured blob URL entry the URL cannot */
    /* §5.4 steps 10-27, applied by request.c's ONE implementation of them over the CONVERTED dictionary. This
       used to be a lone `JSValue method`: the only one of `RequestInit`'s seventeen members this machine kept,
       beside `headers` and `body`, with the other thirteen never read at all.
       ITS NINE FIELDS ARE JSValues AND THEY ARE DECLARED — `js_fetch_visit` names them through
       `request_record_visit`, so a deep fork RE-TAKES them and the driver's teardown discharges them. They were
       `js_strdup`'d `char *`, which is a heap pointer on a byte-copied struct, which is the rule stated on
       `body_mime` below: freed by both arms. That is what the deleted `js_fetch_unforkable` had to refuse a
       fork for, and the record was the first of its three terms to stop being one; the refusal itself is gone
       now that the last of them is declared — see the block above this machine's definition. BECAUSE THEY ARE DECLARED, THIS MACHINE'S `release` MUST NOT
       FREE THEM — idl_args.c's release fold aborts on a release that moved a declared slot. */
    RequestRecord rec;
    /* §5.2's EXTRACTED BODY, AND IT IS DECLARED TOO — `js_fetch_visit` names everything it owns through
       `body_state_visit`: §2.2.4 "Bodies"' stream, §5.2's unknown `object`, the bytes, and §10.4.5.18's span
       record. A POST that dropped its body asked the server a different question, and a POST this machine
       refused to fork asked nobody anything: the body was the SECOND of this struct's three undeclared
       allocations and its conversion deleted the second of three fork terms. BECAUSE IT IS DECLARED, THIS
       MACHINE'S `release` MUST NOT CALL body_state_free — the same fold that aborts on a moved record slot
       aborts on a moved body slot, naming this member. */
    BodyState body;
    /* THE TYPE Fetch §5.2's extract a body RETURNS BESIDE THE BODY — Fetch §5.2 calls it `type` and never
       `Content-Type`, which is the header a CALLER sets from it. As a JS STRING rather than a malloc'd one:
       a step state is BYTE-COPIED at a deep fork and only what `visit` names is re-taken, so a heap pointer
       here would be freed by both arms. JS_UNDEFINED for a body whose arm has no type. */
    JSValue   body_mime;
    /* FETCH §5.6 "Fetch methods" STEP 4's SIGNAL TEST HELD WHERE THE SIBLING'S SNAPSHOT CARRIES IT —
       `abort_signal_aborted_step`'s borrowed operand. `fetch(u, {signal: AbortSignal.timeout(n)})` passes a
       signal whose `aborted` is UNKNOWN EXTERNAL INPUT, so step 4's test FORKS: one world where the call
       rejects with the reason and one where it reaches step 12 and the flow parks on the endpoint, and the
       second is the surface this engine exists to report. The seam borrows the flag for the length of the
       request and a step state is BYTE-COPIED at a deep fork, so a flag in a C local would be gone in the arm
       that resumes and one in an unvisited field would be freed by both — which is why it is a field and why
       `js_fetch_visit` names it.
       JS_UNINITIALIZED IS THE EMPTY VALUE, WRITTEN EXPLICITLY, AND HERE IT IS LOAD-BEARING FOR THE ANSWER AND
       NOT ONLY FOR THE OWNERSHIP — which is one more reason than the rule stated on `captured` above. A zeroed
       step state's JSValue is the INTEGER 0, which `JS_IsUninitialized` does not read as empty, so an
       un-initialised slot is handed to the branch seam AS THE OPERAND: a non-object, which §7.1.2 ToBoolean
       answers `false` for with no request and no fork, so every `fetch()` carrying a timeout signal would be
       told concretely that it is not aborted. The slot's emptiness is a thing this machine STATES. */
    JSValue   sig_flag;
    /* A FLAG, not a test on the slot. A zeroed step state's JSValue is the INTEGER 0 and not JS_UNDEFINED, so
       "is this slot filled yet" asked of the slot answers YES for every request. The first stage can PARK — on
       §5.4 step 6's `url` read — and a parked stage is re-entered at its first line, so the capture below is
       gated on a flag rather than on what a slot happens to hold. */
    uint8_t   captured;
    /* Whether §5.4 step 5 parses the unknown input's example (FETCH_GROUND's arm): 1 for the example's world, 0
       for the world where the input is another value; 1 where nothing was asked. */
    uint8_t   ground;
    /* WHETHER THIS STATE REACHED §5.6 STEP 12 AND OFFERED THE @H SURFACE AN ADDRESS, and WHERE IT WAS STANDING
       — the two facts the teardown census below needs and cannot ask anyone for. `release` is handed the body
       state alone, so `hdr->stage` is not in its hand at all and the stage has to be MIRRORED here; the mirror
       is written by the wrapper around this machine's body, AFTER the body has run, because the stages fall
       through (a single entry at FETCH_URL can leave standing at FETCH_CALL) and a mirror taken on the way IN
       would name the stage a state was ENTERED at rather than the one it died at.
       BOTH ARE PLAIN BYTES AND NEITHER IS DECLARED TO `visit`, which is correct and is the one thing to check
       when adding a field here: a deep fork BYTE-COPIES this struct, so a scalar is carried to both arms with
       no ownership to split — and carrying them is what makes a forked arm's own teardown file itself under
       the stage IT was standing at rather than under its parent's. */
    uint8_t   offered;
    /* THE MIRROR IS THE SAME WIDTH AS THE THING IT MIRRORS. JSStepHdr::stage is a `uint16_t`, and a narrower
       copy of it would not be a smaller number, it would be a DIFFERENT stage: stage 258 truncates to 2, which
       this machine's table names, so the teardown would file a state under an arm it never stood at and the
       partition would still sum. There is nothing to save here and a wrong row is the one failure this census
       cannot report. */
    uint16_t  stage_at;
    HeadersFill fill;   /* the fill's cursor: it parks per key, so it cannot be a loop here */
    /* What the request carries: §5.4 steps 12 and 33's header list, the pairs core/fetch/headers.h declares,
       which hold an unknown value as itself. Built with `captured`. */
    JSValue hdrs;
};

/* WHAT THIS MACHINE OWNS. Declared once and read by both consumers: the teardown releases each, and the
   deep-fork clone takes a second reference — a concolic branch inside the `url` getter forks the flow at that
   depth, and the two arms must not share one answer slot. */
static void js_fetch_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSFetchState *s = st;
    v->val(ctx, &s->url);
    v->val(ctx, &s->req_url);
    v->val(ctx, &s->input);
    v->val(ctx, &s->body_mime);
    v->val(ctx, &s->sig_flag);   /* §5.6 step 4's borrowed `aborted` flag, held across its fork */
    /* §2.2.5's REQUEST RECORD — its nine fields, through the record's own one list (request.h). It is here
       rather than open-coded because the list belongs to the record: a tenth field is one edit in request.c and
       this machine does not have to be told. This is the line that deleted a fork refusal. */
    request_record_visit(ctx, &s->rec, v);
    /* §5.2's EXTRACTED BODY — its stream, its unknown `object`, its bytes and its §10.4.5.18 span record,
       through the body's own one list (body.h). It is here rather than open-coded for the reason the record's
       line above is: the list belongs to the BodyState, and a fifth owned field is one edit in body.c. This is
       the line that deleted the second of this machine's three fork refusals. */
    body_state_visit(ctx, &s->body, v);
    headers_fill_visit(ctx, &s->fill, v);   /* the fill's own slots — it parks mid-conversion like any machine */
    v->val(ctx, &s->hdrs);
}

/* Everything this state owns is declared through `visit` and discharged by the driver: core/idl_args.c folds
   every declared slot's identity on each side of this call, so a free of one left here aborts there. */
static void js_fetch_release(JSContext *ctx, void *st)
{
    JSFetchState *s = st;
    /* AND THE OUTCOME HALF OF THE EDGE CENSUS, HERE BECAUSE HERE IS WHERE EVERY STATE ENDS — originals and
       deep-fork copies alike, whether the member completed or was abandoned parked, since idl_args.c's
       teardown discharges this release on both edges. `captured` is the gate and not a guard past a broken
       invariant: a state torn down before its first stage ran never entered §5.4 at all, so it belongs to the
       ARGUMENT CONVERSION's population and not to this one, which solver/endpoint.h names as this census's
       own residual rather than folding in as a seventh arm. */
    if (s->captured) endpoint_fetch_edge_freed(s->stage_at, s->offered);
    /* AND NOT THE HEADER LIST. It is declared through `visit` now, so idl_args.c's one teardown discharges it;
       freeing it here as well would be the second list beside the declaration that this file's own
       `request_record_visit` line argues against, and core/idl_args.c's fingerprint bracket is what says so —
       it folds the slots this `visit` names across this call and asserts they are unmoved. This `release`
       survives for the census edge alone, which is NOT a reference and which no declaration can name. */
}

/* Park the request on the FLOW that issued it: the URL the trusted host must fetch, and the capability that
   delivers the body into this flow's continuation. There is ONE pending register and it is the flow's own —
   a second one beside it cannot resolve into the flow that owns the reaction, which is the whole point. */
/* THE REPLY BECOMES A RESPONSE HERE, in the component that promised one. The host delivers a reply RECORD and
   knows nothing about the Fetch API; this closure sits between them, so `fetch()` keeps its contract (a
   Promise<Response>) without the host learning what a Response is. func_data = [resolve, reject].
   A NULL delivery is §5.6's NETWORK ERROR and REJECTS with a TypeError. It used to be stringified into the
   body like any other value, so a request the host could not satisfy resolved with a Response reading "null"
   — a page's `.catch` never ran, and the failure arrived disguised as data.
   THE URL IS NOT CAPTURED HERE ANY MORE. This closure held the REQUEST's URL and handed it to the Response as
   its `url`, which is a different fact from the one §2.2.6 defines: the response's URL is the LAST item of its
   URL LIST, and the list is what the fetch — which is the trusted host's — observed. A captured request URL
   cannot express a redirect at all, so `redirected` had nothing to read and was the literal `false`. The list
   rides the reply record instead, and this capture is gone with the question it answered. */
/* THE REPLY'S DELIVERY IS A STEP MACHINE, because settling the promise is the PAGE'S code. 27.5.1.3 step 2.f
 * reads `Get(resolution, "then")` off the value being resolved with, and the value here is a Response — an
 * ordinary object whose prototype the page owns, so `Object.prototype.then = { get(){…} }` makes that read the
 * page's, and prototype pollution is a gadget class this engine exists to RUN rather than assume away. It was a
 * JS_Call out of the host's pump: an activation with no flow base, where a loop in that getter drives to
 * completion. body.c fixed exactly this for its readers; this is the same defect one layer out.
 *
 * It is a CLOSURE machine — JS_NewStepClosure — because a reaction knows which promise it belongs to only by
 * capture, and the work it does (settling) is work only a machine may do. Those two were mutually exclusive
 * before: JS_NewCFunctionData gives capture without the machine, JS_CFUNC_step gives the machine without
 * capture. What it captured is read back off the callee its own header carries. */
enum { FETCH_DELIVER_RESOLVE = 0, FETCH_DELIVER_REJECT, FETCH_DELIVER_RECORD };

/* The fetch() call's own record, which §5.6 keeps as locals that step 11's abort steps and step 12's
   processResponse both read: `aborted` is locallyAborted, `response` is responseObject, null until
   processResponse makes one, and `controller` is the delivery closure the host was owed the request with, null
   until fetch_park mints it (a request blocked or answered before the host is reached has none). A null-prototype
   object no page can reach, so it rides the flow's heap like any
   other value and its reads run nothing of the page's. */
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

/* WHERE THIS MACHINE RESTS. §5.6 step 12's processResponse is what a reply runs, and its five sub-steps split
   exactly once: everything up to and including "creating a Response object" runs on the engine's own values,
   and the settle is the page's code. */
#define FETCH_DELIVER_STAGES(X) \
    X(FETCH_DELIVER_BUILD, "Fetch §5.6 fetch(input, init) step 12's processResponse steps 3-4 (a network " \
                           "error's TypeError, or the Response object for the reply)") \
    X(FETCH_DELIVER_SETTLE, "Fetch §5.6 fetch(input, init) step 12's processResponse step 3 or 5 (reject p " \
                            "with the TypeError, or resolve p with responseObject)")
enum { FETCH_DELIVER_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const js_fetch_deliver_steps[] = { FETCH_DELIVER_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;      /* FIRST — the driver writes the def and the operand bounds through it */
    uint8_t   cphase;   /* the settle call's own phase, held across a suspension */
    uint8_t   reject;   /* which of the capability's two functions this delivery settles with */
    JSValue   value;    /* the Response, or the TypeError a null delivery makes (owned) */
    JSValue   cb[3];    /* the call request buffer: [this, resolving function, value] */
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
        /* processResponse's first step: "If locallyAborted is true, then abort these steps." The abort steps
           have already rejected p, so the reply the host still delivered settles nothing. */
        if (fetch_call_aborted(ctx, JS_StepClosureData(&s->hdr, FETCH_DELIVER_RECORD))) {
            s->value = JS_UNDEFINED;
            return JS_STEP_DONE;
        }
        if (JS_IsNull(body_v)) {
            /* The host could not fetch it. §5.6 rejects with a TypeError, and the message is the one every
               browser uses, because a page that matches on it is matching on that. */
            JS_ThrowTypeError(ctx, "Failed to fetch");
            s->value = JS_GetException(ctx);
            s->reject = 1;
        } else if (reply_body_streamed(ctx, body_v)) {
            /* A HEAD WHOSE BODY IS STILL ARRIVING: Fetch §5.6's processResponse runs once the response's head is
               available, so the Response is built now over a stream with nothing in it yet, and §4.7's fetch
               tasks feed it piece by piece through the body delivery, parked here on the reply's source. */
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
            /* A `no-cors` request to another origin: Fetch §4.1 "Main fetch" makes its response an opaque
               filtered response, and the page reads nothing of it. The trusted zone sent no bytes for it; the
               Response is built from the type alone, so a record that carried some still exposes none. */
            s->value = response_new_opaque(ctx);
            if (JS_IsException(s->value)) return JS_STEP_ABRUPT;
        } else {
            /* THE REPLY THE HOST BUILT. It is this engine's own object, so these reads run none of the page's
               code — the value never passes through the page's hands between the host and here. */
            /* §2.2.6's URL LIST, which is the whole of what `url` and `redirected` are, and the one field only
               the host can answer: the fetch is the TRUSTED zone's (SECURITY.md), so the redirect chain is
               observed there and crosses here as TEXT carrying its type — an Array of serialized URLs. */
            JSValue ul_v = JS_GetPropertyStr(ctx, body_v, "urlList");
            JSValue bd_v = JS_GetPropertyStr(ctx, body_v, "body");
            /* §2.2.6's STATUS MESSAGE, THROUGH THE ONE READER OF THAT FIELD (fetch.h), for the reason the
               status and the header list beside it are. This was `JS_ToCString(...)` and `stx ? stx : ""` at
               the call — the same default the status carried, at the one field where "" is not a rare legal
               value but what every HTTP/2 reply legitimately has, so a record that had lost the field was
               indistinguishable from the ordinary case and the REFUSAL REASON a blocked request carries here
               would have been deleted in silence. */
            char *stx = fetch_reply_status_text(ctx, body_v);
            /* THE BODY, AS BYTES. §2.2.5 makes a response's body a byte sequence and the record now carries one
               (fetch.h), so this is a read of the bytes rather than a re-encode of a string somebody else had
               already decoded — which is what `arrayBuffer()` used to under-report at the first interior NUL
               and what `text()` used to answer U+FFFD for on every byte its own charset would have named. */
            size_t body_len = 0;
            const uint8_t *body = fetch_body_bytes(ctx, bd_v, &body_len);
            HeaderList hl = { 0 };
            /* §2.2.6's STATUS, THROUGH THE ONE READER OF THAT FIELD (fetch.h), for the reason the header list
               one line down is read through one. This was `int32_t status = 200; JS_ToInt32(ctx, &status, v);`
               — a DEFAULT on a field every producer writes, and the worse of the two the record had: a reply
               that arrived without one settled the page's `fetch()` with `response.ok === true` and a 200 it
               was never sent, which is a refusal read as a success and is exactly the plausible datum
               CLAUDE.md §Architecture counts. The reader asserts the field instead. */
            int status = fetch_reply_status(ctx, body_v);
            /* THE RECORD'S HEADER LIST, through the ONE reader of that field (above). The pair walk stood here
               written out, and a second consumer of the same record — the script decode that needs the
               `Content-Type` charset — would have been a second copy of it. */
            fetch_reply_header_list(ctx, body_v, &hl);
            /* THE ENGINE↔HOST CONTRACT, ASSERTED AT THE EDGE IT CROSSES. A reply without a URL list is not a
               reply this component can answer `url` or `redirected` from, and taking `undefined` for it would
               make every response report no redirect — the exact silence the literal `false` used to be. */
            DCHECK(JS_IsArray(ul_v),
                   "the host delivered a reply carrying no `urlList` — §2.2.6's URL list is what `url` and "
                   "`redirected` are, and the host is the only zone that performed the fetch that grew it");
            /* NON-NULL BY CONSTRUCTION AND ASSERTED ANYWAY: this arm runs only where `body_v` is not the
               JSON `null`, which is the one input the reader answers NULL for, so a NULL here is the null
               test above and the reader having parted company about what a network error is. */
            DCHECK(stx != NULL,
                   "the reply delivery read a NULL status message off a record that is not a network error — "
                   "fetch_reply_status_text answers NULL for the JSON `null` alone, and this arm already "
                   "tested for that, so the two disagree about which reply has no response at all");
            {
                /* A reply no server sent carries its body as an unknown (fetch_reply_unknown). */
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
        /* "Set responseObject to the result of creating a Response object", which the abort steps read. */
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
    if (r > 0) return r;          /* parked ON THE SETTLE; the `then` read runs with a flow base under it */
    JS_FreeValue(ctx, settled);
    return JS_STEP_DONE;
}

static const JSTrampStepDef js_fetch_deliver_def = {
    /* a resolving function's return value is undefined and unobservable, so there is no completion to state */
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

/* Either resolving function names the same promise, so asking the resolve half answers for both. */
bool fetch_delivery_has_reaction(JSContext *ctx, JSValueConst deliver)
{
    DCHECK(fetch_is_delivery(ctx, deliver), "fetch()'s promise was asked of a delivery that is not fetch()'s");
    return JS_ResolvingFunctionHasReaction(ctx, JS_StepClosureDataOf(ctx, deliver, g_deliver_stepid,
                                                                     FETCH_DELIVER_RESOLVE));
}

/* ONE PIECE OF A STREAMED RESPONSE BODY INTO ITS STREAM — Fetch §4.7 "HTTP-network fetch"'s fetch task: each
   piece the transmission yields is enqueued into the response body's stream, which is closed when the
   transmission is done normally and errored with a TypeError when it ends otherwise. The closure is minted per
   Response by the head delivery below (data: [the stream]) and called with a piece from solver/reply_body.h, or
   JS_NULL for a decline's failure arm. A stream that no longer takes pieces (the page cancelled it, or §5.6's
   abort steps errored it) is left as it is. Each op is the controller's own (Streams §4.9.4), reached as an
   abstract operation rather than through the page-visible members, and a call of the page's code where it
   settles a read request, so this is a machine.
   Named residual. Not covered: a body every flow has stopped reading (cancelled or aborted) is not cancelled
   at the trusted zone, which reads on until the server ends it. Next diff: a terminate notice naming the
   stream token once no park on its source remains. Absence shows as a zone send that outlives every reader
   of its body. */
#define FETCH_BODY_STAGES(X) \
    X(FETCH_BODY_PIECE, "Fetch §4.7 HTTP-network fetch's fetch task (enqueue a piece into the response " \
                        "body's stream, close it, or error it with a TypeError)")
enum { FETCH_BODY_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const js_fetch_body_steps[] = { FETCH_BODY_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;      /* FIRST — the driver writes the def and the operand bounds through it */
    uint8_t   cphase;   /* the controller call's phase, held across a suspension */
    uint8_t   began;    /* the op and its argument are chosen */
    uint8_t   op;       /* ReplyBodyOp */
    JSValue   arg;      /* the chunk, or the TypeError (owned) */
    JSValue   cb[3];    /* the call request buffer: [this, function, argument] */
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

            /* A chunk of this flow's own: the page may write into what it reads. */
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
    /* the task's return value is not read, so there is no completion to state */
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

/* Fetch §5.6 "Fetch methods" step 11's abort steps, added to requestObject's signal: set locallyAborted, then
   abort the fetch() call with p, request, responseObject and the signal's abort reason — reject p (a no-op
   once processResponse has settled it) and, when responseObject exists and its body is still readable, error
   that body with the reason. The request's body was extracted by the constructor and no page holds its
   stream, so cancelling it observes nothing and is not performed. "Abort controller" is the provider's
   `cancel` (fetch_cancel) over the record's `controller`: the flow stops waiting on the park, and the send
   stays with the zone, which was handed it at the park.
   Closure data: [reject, the call's record, requestObject's signal]. */
enum { FETCH_ABORT_REJECT_FN = 0, FETCH_ABORT_RECORD, FETCH_ABORT_SIGNAL };
#define FETCH_ABORT_STAGES(X) \
    X(FETCH_ABORT_REJECT, "Fetch §5.6 fetch(input, init) step 11's abort steps (set locallyAborted; abort a " \
                          "fetch() call: reject p with the signal's abort reason)") \
    X(FETCH_ABORT_BODY, "Fetch §5.6 abort a fetch() call (error responseObject's body with the reason, as it " \
                        "is readable)")
enum { FETCH_ABORT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const js_fetch_abort_steps[] = { FETCH_ABORT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;      /* FIRST — the driver writes the def and the operand bounds through it */
    uint8_t   cphase;   /* the current call's phase, held across a suspension */
    JSValue   reason;   /* requestObject's signal's abort reason (owned) */
    JSValue   stream;   /* responseObject's readable body stream, while it is errored (owned) */
    JSValue   cb[3];    /* the call request buffer: [this, function, argument] */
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
            /* "Abort controller with requestObject's signal's abort reason", before p is rejected. */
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
    /* an abort algorithm's return value is not read, so there is no completion to state */
    sizeof(JSFetchAbortState), js_fetch_abort_step, NULL, 0,
    .visit = js_fetch_abort_visit,
    .algorithm = "Fetch §5.6 fetch(input, init) step 11's abort steps",
    .steps = js_fetch_abort_steps
};
static int g_abort_stepid = -1;

/* THE RECORD'S HEADER LIST, READ BACK — see fetch.h. It runs none of the page's code: the record is this
   engine's own object, built by fetch_reply_new or parsed by qjs_provide out of the trusted zone's JSON, so
   every read below is an ordinary own-property read on a plain Object. */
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
    if (!JS_IsObject(reply)) return;   /* a network error has no headers, which is not the same as none named */
    hs_v = JS_GetPropertyStr(ctx, reply, "headers");
    /* THE FIELD IS ASSERTED, NEVER DEFAULTED. Every producer of this record fills it — fetch_reply_new writes
       an Array whatever the host knew, and every host that crosses JSON writes `[[name, value], …]` — so a
       record without one is a producer that stopped, not a response that had no headers (that is an EMPTY
       array, which this walk reads as the zero headers it is). */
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

/* ---- §2.2.5's BODY on that same record — see fetch.h for why it is bytes and not text ------------------- */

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
        /* THE HALF OF THE SEAM THAT CANNOT BE SEEN FROM THE OTHER SIDE. The trusted zone's record is JSON, so
           the only way a decoded string can still reach the engine is a producer that kept writing `body` into
           that text — and it would arrive here as a plausible reply whose body is a STRING, which every reader
           below would then read as zero bytes. Asked before the write, because after it the field is ours; asked
           of the record's own slot, because its prototype is the page's Object.prototype. */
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
    /* The body is the store's immutable buffer for these bytes (solver/reply_bytes.h), shared by every record whose
       body is the same sequence. Every caller funds a first copy at rest (solver/engine.h's engine_rest_arm), and a
       refusal at the floor stops in JS_ThrowOutOfMemory, so what reaches the CHECK is a body past the instance's
       whole limit. */
    v = reply_bytes_intern(ctx, bytes, n);
    CHECK(!JS_IsException(v), "fetch: a delivered reply's body is larger than the instance's whole memory limit, "
                              "which no relocation can fund — the flow parked on it would resume reading a "
                              "successful response with nothing in it");
    /* An own define, never a [[Set]]: the record's prototype is the page's Object.prototype, and a [[Set]] would
       run a setter the page put there in the host's own time (fetch_reply_with_list states the rule). */
    CHECK(JS_DefinePropertyValueStr(ctx, reply, "body", v, JS_PROP_C_W_E) >= 0,
          "fetch: a reply record refused its body");
}

JSValue fetch_reply_body(JSContext *ctx, JSValueConst reply)
{
    DCHECK(JS_IsObject(reply) || JS_IsNull(reply),
           "a body was asked of something that is not the host's reply record — qjs_provide parses the trusted "
           "zone's JSON and every host builds the same record, and a network error is the JSON `null`");
    /* A NETWORK ERROR HAS NO BODY, and the empty byte sequence is what its readers measure: a script that did
       not load runs nothing, and a reader of a reply that never arrived reads zero bytes. The fetch kind never
       reaches here — it rejects on the same value, in the delivery machine. */
    if (!JS_IsObject(reply)) {
        /* Immutable like every record's body, so a reader holding it in place (solver/dyn_body.h) reads one kind. */
        JSValue none = JS_NewArrayBufferCopy(ctx, (const uint8_t *)"", 0);

        if (!JS_IsException(none))
            CHECK(JS_SetImmutableArrayBuffer(none, true) == 0, "fetch: a network error's empty body is no buffer");
        return none;
    }
    {
        /* The record's own slot, which fetch_reply_set_body defines: a [[Get]] would walk to the page's
           Object.prototype and run a getter there. */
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

    /* ASKED BEFORE `JS_GetArrayBuffer`, WHICH THROWS. A body that is not a byte sequence is a producer that
       did not build this record, and leaving that as a live TypeError would surface three frames later inside
       whatever the caller does next — a page's own error, for a host's mistake. */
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

/* THE REPLY, as one engine-built object every host delivers. It is engine-built, so the reads on the other
   side run none of the page's code — which is why this is an object and not a second provider callback.
   `url_list` is §2.2.6's URL list, and it is a PARAMETER rather than a field this function invents: a host
   that followed a redirect saw a list of more than one, a host that did not saw the request's own URL, and
   only the host knows which. It is the same shape the trusted zone's JSON reply carries, so there is ONE reply
   record and not one per host. This builder takes the list as the Array it is (taken), so a reply no server sent
   can carry a request's unknown current URL in it; fetch_reply_new below builds it from serialized URLs. */
static JSValue fetch_reply_with_list(JSContext *ctx, int status, const char *status_text, const HeaderList *headers,
                                     const char *body, size_t body_len, JSValue url_list,
                                     const char *computed_type, const char *type)
{
    /* No prototype, as JS_ParseJSONHostRecord's root: a field the record lacks is absent to the readers. */
    JSValue o = JS_NewObjectProto(ctx, JS_NULL), h, v;
    int i;

    /* A RECORD THIS FUNCTION FAILED TO BUILD IS NOT A REPLY, AND IT USED TO BE RETURNED AS ONE. Eleven
       allocations and property writes stood here and not one return value was read, so every way this can fail
       produced the SAME answer as success: an object. A caller cannot tell those apart — `JS_IsObject` says yes
       to both — and the flow parked on the reply is resumed with a Response built out of nothing, which is the
       consumer-defaults rule from the other side: the producer handed over a plausible datum in place of a
       measurement.
       IT WAS NOT HYPOTHETICAL. The smoke fixture aborted in the delivery on a record whose own property list
       was EMPTY — `fields=(none)`, engine.c's provide-side contract assert — which is exactly what this
       function returns when the writes below fail and it reports nothing.
       THEY ARE `CHECK`, NOT `DCHECK`, AND THAT IS LOAD-BEARING TWICE OVER. An allocation failure is CLAUDE.md's
       named CHECK case — a dropped work item corrupts the frontier, and a reply is the work item a suspended
       flow is waiting on — so it must abort in release too, where there is no version of this the engine may
       proceed past. And a DCHECK's condition is UNEVALUATED in release: writing the record inside one would
       compile the whole build away and return the empty object always. The side effects belong in the
       condition here precisely because this macro keeps them. */
    CHECK(!JS_IsException(o), "fetch: OOM allocating the host's reply record — the flow parked on this reply "
                              "would resume holding a Response with no status, no headers and no body");
    /* EVERY FIELD BELOW IS AN OWN DEFINE, NEVER A [[Set]], AND THAT IS A STATEMENT ABOUT WHOSE OBJECT THIS IS.
     *
     * This record belongs to the TRUSTED ZONE — it is what a host hands the engine when a flow's fetch is
     * answered — but it is built out of an ordinary `JS_NewObject`, so its prototype is the PAGE'S
     * `Object.prototype`. `JS_SetPropertyStr` is [[Set]] — ECMA-262 §10.1.9 "[[Set]] ( propertyKey, value,
     * receiver )", which delegates to §10.1.9.2 "OrdinarySetWithOwnDescriptor ( obj, propertyKey, value,
     * receiver, ownDesc )", whose first step is "If ownDesc is undefined, then Let parent be ? obj.[[GetPrototypeOf]]()"
     * — the prototype-chain walk. So writing `body`, `status`, `headers`, `statusText`, `urlList` or `computedType` through it
     * consults whatever the page put on that chain. Three things follow, and each of them has been observed as
     * a different-looking bug elsewhere in this tree:
     *   (1) an ACCESSOR on Object.prototype named for one of these fields makes this function CALL PAGE CODE —
     *       and it is called in the HOST's own time, between two scheduler slices, where a flow may be parked
     *       and there is no flow base to run anything on. That is the exact state quickjs.c's parked-flow
     *       assert aborts on ("the page's own code was entered while a flow is PARKED"), reached from a host
     *       that never meant to run anything at all — and an accessor IS page bytecode, so it is caught at the
     *       bytecode dispatch where that assert now stands rather than at this function's own door;
     *   (2) a FROZEN Object.prototype, or a non-writable data property on it, makes the [[Set]] REFUSE, and
     *       JS_SetPropertyStr refuses by THROWING — leaving a completion standing in the per-runtime exception
     *       slot during the host's own time, which the next flow the scheduler resumes then finds as its own;
     *   (3) prototype pollution is a thing this engine exists to FIND (§@S names it beside DOM-clobbering), so
     *       a page that pollutes Object.prototype could read every URL, status and body the trusted zone
     *       delivers, and substitute values in them. The untrusted side must not be able to see this record
     *       being built, let alone intercept it.
     * solver/cow.c reached the identical conclusion for the identical reason and wrote it down at its own
     * restore ("This was a JS_SetProperty: a [[Set]], an operation THROUGH the slot, which walks the prototype
     * chain, calls a setter, and consults `writable` and `extensible` — and refuses by THROWING"). Same
     * sentence, different file. A define creates an OWN data property: no chain walk, no setter, no consult,
     * nothing for a page to reach. JS_PROP_C_W_E is exactly the shape a plain assignment would have produced,
     * so every reader — including engine.c's own provide-side field census — sees what it saw before. */
    /* §2.2.6's URL LIST FIRST, because it is the field the delivery reads before any other and the one a host
       cannot invent (fetch.h). A list that failed to build must never reach the record as `undefined`. */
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
    /* §2.2.5's body, as the byte sequence it is: never a string, whose construction is a decode no standard asked
       for, so each consumer runs its own standard's decode. It is the store's immutable buffer for these bytes
       (solver/reply_bytes.h), the kind fetch_reply_set_body writes, so a reader holding it in place
       (solver/dyn_body.h) reads one kind whichever builder made the record. */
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
    /* AND WHAT THE HOST DECIDED THIS RESOURCE IS (fetch.h). THE COMMENT THAT STOOD HERE SAID "Asserted rather
       than defaulted at the WRITE" AND THE NEXT LINE DEFAULTED: `computed_type ? computed_type : ""` is the
       `?:`-past-a-broken-invariant §Offensive-programming bans by name, standing under the very assert that
       forbids it — and a DCHECK's condition is not evaluated at all in release, so a host that had not sniffed
       shipped a record POSITIVELY STATING that neither the server nor the bytes named this resource. The
       default did not lose a decision; it fabricated one.
       WHY THE `statusText` DEFAULT IN THIS SAME FUNCTION IS RIGHT AND THIS ONE WAS NOT — the asymmetry is in
       the standards rather than in the fields. Fetch §2.2.6 "Responses" gives that field a default ITSELF:
       "A response has an associated status message", and "Unless stated otherwise it is the empty byte
       sequence." A computed type has none. MIME Sniffing §5.1 "Interpreting the resource metadata" spends its
       `undefined` on the SUPPLIED type — "If supplied type is not a MIME type, the supplied MIME type is
       undefined" — and MIME Sniffing §7 "Determining the computed MIME type of a resource" assigns on every
       arm it can take, ending unconditionally with "The computed MIME type is the supplied MIME type". So ""
       here is THE SNIFF HAVING RUN and answering an undefined supplied type, which is exactly the fact a host that
       never ran it has not established. It is a value the HOST states, never one this entry may state for it.
       IT IS A `CHECK` BECAUSE REMOVING THE `?:` MAKES THE POINTER LOAD-BEARING IN RELEASE, which
       §Offensive-programming makes the promotion's own mechanical trigger — a dev abort traded for a release
       segfault is not a repair — and because continuing means stamping a sniff result no host computed onto the
       one field `solver/engine.c` reads to decide whether a reply's bytes are QUEUED AS A PROGRAM. That is
       `fetch_reply_status_text`'s own argument about this record ("continuing means answering
       `response.statusText` with a phrase no producer wrote") arriving at the field where the fabrication is
       CORB-adjacent. IT FIRES FOR NOBODY TODAY: every producer passes a literal, a CHECKed essence, or its own
       deliberate "" — wpt_runner.c's `wpt_computed_type` mallocs an empty string rather than answering NULL —
       so this makes an already impossible state unspellable rather than reporting a live one.
       NAMED RESIDUAL — ONE VALUE STILL CARRIES TWO FACTS, AND THE SECOND HAS NO PRODUCER.
         NOT COVERED: the sniff is an algorithm over a WHOLE resource, so a head built before its body is complete has
         no computed type at all, and that is a different fact from the sniff having run and answered an undefined
         supplied type. Both are "".
         WHAT THE NEXT DIFF BUILDS: nothing here. A value for the unrun state is minted by whichever diff
         builds a producer that can BE in it, because one stated now would have no writer and no reader —
         every consumer already refuses "", `mime_type_extract` failing on it because MIME Sniffing §4.4
         "Parsing a MIME type" admits no empty token, so neither compile door reaches `mime_type_is_javascript`.
         HOW ITS ABSENCE WOULD SHOW: a reply whose header list names a parseable `Content-Type` while its
         `computedType` is empty — a pair the sniff's final arm cannot produce, and the first thing a head-before-body
         producer would emit.
         AND EXACTLY ONE CONSUMER IS BLOCKED WITHOUT THAT PRODUCER, WHICH DECIDES WHICH LANDING MINTS THE VALUE
         AND IS WHY THE CLAUSE ABOVE SAYS `nothing here` RATHER THAN `not yet`. BLOCKED and not WANTED is the
         whole of the distinction, and the weaker word is the one that picks the landing: the head-before-body
         producer is NOT part of the chunk seam core/xhr/xml_http_request.c's XR_LOADING residual names, and
         XHR would nonetheless BENEFIT from it — its stage machine already has `processResponse` and
         `processBodyChunk` as SEPARATE stages (XR_RESPONSE before XR_LOADING) and feeds BOTH from the one
         whole reply XR_WAIT waits for, so its XHR_HEADERS_RECEIVED fires at the wrong time. Wrong, and not
         BLOCKED: it synthesizes that state and proceeds. The only algorithm in this tree that CANNOT
         synthesize the head is HTML §9.2.2 "The EventSource
         interface"' constructor step 15, which puts its refusal and its announce in `processResponse` — "if
         res's status is not 200, or if res's `Content-Type` is not `text/event-stream`, then fail the
         connection. Otherwise, announce the connection and interpret res's body line by line." — and an event
         stream has no end of body to synthesize at. So a diff that builds this producer under XHR builds one
         with no reader; it lands with that constructor, and core/eventsource/event_source_parser.h carries the
         ordering and the two-member split.
       RETIREMENT: this record goes when a computed type reaches this entry as a value that cannot be spelled
       absent — the state and the string in one — because a default is then unwritable rather than forbidden. */
    CHECK(computed_type != NULL,
          "a host built a reply without stating what it computed the resource to be — the sniff belongs to "
          "whoever read the bytes, and a host that has not decided is not finished building this record; a "
          "server that named nothing and bytes that named nothing is the EMPTY string, which is a value the "
          "HOST states and never one this entry may supply on its behalf");
    v = JS_NewString(ctx, computed_type);
    CHECK(!JS_IsException(v), "fetch: OOM allocating a reply's computed MIME type");
    CHECK(JS_DefinePropertyValueStr(ctx, o, "computedType", v, JS_PROP_C_W_E) >= 0,
          "fetch: a reply record refused its computed MIME type");
    /* The filtered response this is (fetch.h), stated by the host; the reader is fatal on anything else. */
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

/* A reply no server sent, of filtered type `type`, with the URL list `url_list` (taken): no body for JS_UNDEFINED
   (an opaque reply), an unknown body for a concolic, or the bytes of a String a candidate re-fire substituted.
   `body` is consumed. */
static JSValue fetch_reply_forced_with(JSContext *ctx, JSValue url_list, const char *type, JSValue body,
                                       const HeaderList *headers, const char *computed_type)
{
    JSValue o;

    if (JS_IsUndefined(body)) {
        o = fetch_reply_with_list(ctx, 200, "", headers, "", 0, url_list, computed_type, type);
    } else if (concolic_is(body)) {
        o = fetch_reply_with_list(ctx, 200, "", headers, "", 0, url_list, computed_type, type);
        /* Whatever bytes a server sends, text() makes a String of them. */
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

/* The same, with no header list: a reply no server answered states no header. */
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
    /* The address a park carries went through the URL parser, so it parses again. */
    CHECK(fetch_parse_url(ctx, &u, url, strlen(url)), "fetch: a declined request's address does not parse");
    same = origin_same_as_url(origin_agent(), &u);
    url_record_free(&u);
    /* §4.1 Main fetch's response tainting: same origin is basic, `cors` is cors, `no-cors` is opaque. A
       `same-origin` request to another origin is a network error, which the failure arm already is. */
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
        /* The world's: a server states these bytes, and no example: no server was asked. A candidate re-fire
           substituting its payload at this source answers those bytes instead. */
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
    /* §7.1.1 step 1: an opaque origin is same origin only with itself, and a URL's origin is a new one. */
    if (origin_is_opaque(self))
        return JS_FALSE;
    /* URL §6.1's origin getter over the record, as a page's `new URL(address, base).origin` reads it. */
    origin = url_member_unknown(ctx, current, URL_ORIGIN);
    mine = JS_NewString(ctx, origin_serialized(self));
    CHECK(!JS_IsException(mine), "fetch: OOM spelling this agent's origin");
    same = concolic_strict_equal(ctx, origin, mine);
    JS_FreeValue(ctx, origin);
    JS_FreeValue(ctx, mine);
    return same;
}

/* The URL list «current» of a reply to an unknown address under `m`, or JS_UNDEFINED for `same-origin`, whose
   only completion at another origin is the network error. */
static JSValue fetch_reply_unaddressed_list(JSContext *ctx, JSValueConst current, FetchMode m)
{
    JSValue list;

    DCHECK(concolic_is(current), "a reply to an unknown address was built without the request's unknown current "
                                 "URL — §4.1 Main fetch clones the request's URL list into the response's, and "
                                 "the display shape of the address is no URL");
    if (m == FETCH_MODE_SAME_ORIGIN)
        return JS_UNDEFINED;
    /* §4.1 Main fetch: "If internalResponse's URL list is empty, then set it to a clone of request's URL list",
       which is « current URL » for a request no redirect grew. Defined, never [[Set]], for response_url_list's
       reason: the Array's prototype is the page's. */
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
    snprintf(shape, n, "{%s}", src);   /* a source's shape is its provenance in braces (concolic.h) */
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
    /* §4.1 Main fetch step 12: a `same-origin` request to another origin is a network error. */
    if (m == FETCH_MODE_SAME_ORIGIN)
        return JS_NULL;
    DCHECK(m == FETCH_MODE_NO_CORS || m == FETCH_MODE_CORS,
           "a request reached the attacker's server in a mode §4.1 step 12 does not answer over HTTP(S)");
    /* The reply the serve contract states (extension/lib/attacker-site.js's ATTACKER_SITE_SERVE_PATH): 200 with
       the act's bytes and `Content-Type: text/javascript`, which a module script's JavaScript MIME type test
       reads. Its CORS headers pass Fetch §4.10 for every request, which the "cors" type states; an opaque
       filtered response's header list is « » (Fetch §2.2.6 Responses). The computed type stays empty: it is
       the trusted zone's sniff, which no serve act passes, and the program queue that reads it learns the
       app's own chunks, so it must not run the attacker's bytes as code the page never runs. */
    if (m == FETCH_MODE_CORS) header_list_append(&hl, "content-type", "text/javascript");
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
    snprintf(shape, n, "{%s}", src);   /* a source's shape is its provenance in braces (concolic.h) */
    /* The world's, as fetch_reply_unknown's body is: the server states these bytes, and no example. */
    body = concolic_new(ctx, shape, src, CONCOLIC_WHOSE_WORLD, CONCOLIC_TYF_ALL, JS_UNDEFINED);
    lexbor_free(shape);
    free(src);
    return fetch_reply_forced(ctx, list, "cors", body);
}

/* One of fetch_reply_unknown's two fields, read as the record's OWN slot: every other record lacks both, and a
   [[Get]] would then walk the page's Object.prototype and could run its getter. Owned, or JS_UNDEFINED. */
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

    if (!JS_IsObject(reply)) return false;   /* a network error is nobody's reply */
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
    /* Fatal in release: the type decides whether the page may read the body, and an unread field would be
       answered by whichever arm a consumer wrote as its else. */
    CHECK(t != 0, "the host's reply record states no Fetch §2.2.6 filtered response type (`basic`, `cors` or "
                  "`opaque`) — the trusted zone decides it from the request's mode and origin, and an absent one "
                  "is a producer that stopped stating it");
    return t;
}

/* THE COMPUTED TYPE, READ BACK — see fetch.h for why it is read and never derived. */
char *fetch_reply_computed_type(JSContext *ctx, JSValueConst reply)
{
    JSValue v;
    const char *s;
    char *out;

    DCHECK(JS_IsObject(reply) || JS_IsNull(reply),
           "a computed MIME type was asked of something that is not the host's reply record — qjs_provide "
           "parses the trusted zone's JSON and every C host builds the same record, and a network error is "
           "the JSON `null`");
    if (!JS_IsObject(reply)) return NULL;   /* a network error: nothing answered, so nothing was computed */
    v = JS_GetPropertyStr(ctx, reply, "computedType");
    /* THE FIELD IS ASSERTED, NEVER DEFAULTED — CLAUDE.md's greppable contract, from the reader's end. The
       trusted zone's `safeFetch` stamps it on every path it has and `fetch_reply_new` takes it as a parameter,
       so `undefined` here is a producer that stopped and would otherwise become a plausible "no type" that is
       indistinguishable from a server that really named none. */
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

/* §2.2.6 "Responses"' STATUS MESSAGE, READ BACK — see fetch.h for why the empty string is the one
   default that cannot show as one. */
char *fetch_reply_status_text(JSContext *ctx, JSValueConst reply)
{
    JSValue v;
    const char *s;
    char *out;

    DCHECK(JS_IsObject(reply) || JS_IsNull(reply),
           "a status message was asked of something that is not the host's reply record — qjs_provide parses "
           "the trusted zone's JSON and every C host builds the same record, and a network error is the JSON "
           "`null`");
    /* §2.2.6 gives a network error the EMPTY status message, so answering "" here would be spec-correct and
       would delete the distinction this reader exists for. NULL says nothing answered; "" says it answered and
       named nothing. */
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
    /* ALWAYS FATAL, for `status`' coercion reason: there is no message to continue with, and continuing means
       answering `response.statusText` with a phrase no producer wrote. */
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

/* Fetch §2.2.6 "Responses"' URL, the last item of the record's URL list; see fetch.h. */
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

/* §2.2.6 "Responses"' STATUS, READ BACK — see fetch.h for why it is one reader and not a literal per caller. */
/* Fetch §2.2.3 "Statuses"' null body status, as the one spelling of that list in this tree — see fetch.h for
   why it is not a `static` in the consumer that happened to need it first. It is the SAME five statuses
   core/fetch/response.c's §5.5 "Response class" constructor test asks about and the same five Fetch §4.1
   "Main fetch" nulls a body for, so a reader here and a reader there cannot disagree. */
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
    if (!JS_IsObject(reply)) return 0;   /* §2.2.6: a network error's status IS 0 — the answer, not a sentinel */
    v = JS_GetPropertyStr(ctx, reply, "status");
    /* THE FIELD IS ASSERTED, NEVER DEFAULTED. `fetch_reply_new` defines it on every record and the trusted
       zone stamps it on the JSON qjs_provide parses, so `undefined` here is a producer that stopped — and it
       is the one absence that cannot show as one, because its coercion is 0 and 0 is a status §2.2.6 gives a
       meaning to. */
    DCHECK(JS_IsNumber(v),
           "the host's reply record carries no `status` — every producer writes a NUMBER there, and an absent "
           "one coerces to 0, which is Fetch §2.2.6 \"Responses\"' NETWORK-ERROR status: every reply this "
           "engine ever fetched would read as a request that never reached a server, with nothing to say so");
    coerced = JS_ToInt32(ctx, &st, v);
    JS_FreeValue(ctx, v);
    /* ALWAYS FATAL, BECAUSE THERE IS NO ANSWER TO CONTINUE WITH. A status that would not coerce is a value the
       page put where the trusted zone's number belongs, and every consumer of this reader decides from the
       number whether the server ANSWERED the request or REFUSED it — so proceeding on a guess is the reply of
       a refusal being mined as though it described the resource. */
    CHECK(coerced == 0,
          "fetch: a reply record's `status` refused an integer coercion — the field is written as a number by "
          "every producer, so a value that throws out of ToNumber is not a status this seam can report");
    DCHECK(st >= 0 && st <= 999,
           "the host's reply record carries a `status` outside Fetch §2.2.3 \"Statuses\"' own range — \"A "
           "status is an integer in the range 0 to 999, inclusive.\" — so a number beyond it is a producer "
           "inventing one rather than a server having sent it");
    return st;
}

/* SETTLING A REQUEST §4.1 MAIN FETCH STEP 7 REFUSED — a bad port, or a Content Security Policy that blocks it.
   The settle runs through a FLOW, because resolving reads `then` off the value and the page owns that
   prototype. `value` is consumed.
   §4.3's two locally-answered schemes used to settle through here as well, out of two arms written into this
   function. They are core/fetch/scheme_fetch.c's now, and they settle through the SAME `deliver` closure a
   host reply settles through — which is why this is left with the one caller that has no reply at all. */
static void fetch_settle_local(JSContext *ctx, JSValue *resolving, JSValue value, int reject)
{
    if (JS_IsException(value))
        return;
    if (JS_CallAsFlow(ctx, resolving[reject], value) < 0) {
        JSValue exc = JS_GetException(ctx);
        JS_FreeValue(ctx, exc);   /* the page's own handler threw; that is its completion, not this call's */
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
    case BODY_STREAM: return FETCH_BODY_UNKNOWN;   /* refused before the park (js_fetch's stream DCHECK) */
    case BODY_BYTES:  break;
    }
    DCHECK(!grounded, "a body holding bytes was said to be grounded on an unknown's example — only BODY_SHAPE "
                      "holds an unknown for the park to ground");
    span = body_state_spans(b, &nspan);
    for (int i = 0; i < nspan; i++)
        if (span[i].example == NULL) return FETCH_BODY_UNKNOWN;
    return nspan > 0 ? FETCH_BODY_EXAMPLE : FETCH_BODY_CONCRETE;
}
/* FIVE FACTS OF THIS REQUEST COME OFF §2.2.5's RECORD, AND THIS IS WHERE BYTES ARE BORROWED OUT OF THEM. The
   record carries JSValues so a deep fork can re-take them (request.h); the host seam below carries
   `const char *`, because `FetchRequest` and `CspRequestMetadata` are read by the TRUSTED ZONE across a
   boundary no JSValue crosses.
   THEY SPLIT BY WHETHER ANYTHING DOWNSTREAM HOLDS THE POINTER, which is the only thing that decides where a
   borrow is given back. `FetchRequest.method` and `.destination` are `const char *` members and
   `CspRequestMetadata.integrity` is a borrowed pointer, so those THREE must outlive `fetch_owe` and are taken
   near the top and released at the single exit. `mode` and `credentials` are CONSUMED INTO AN ENUM
   (`FetchMode`, `FetchCredentialsMode`) and nothing downstream holds their tokens at all: the mode's borrow is
   given back on the line after it is read, and `credentials` is hoisted beside the three only because its read
   sits inside two nested blocks where a fourth local-and-free bracket would be noise — stated so a reader does
   not take its position for a lifetime requirement it does not have.
   A CONVERSION PER READ WOULD BE THE SAME BYTES SEVERAL TIMES AND THE SAME OWNERSHIP RULE SEVERAL TIMES, which
   is the shape a later diff gets wrong by one. The record was filled by §5.4 steps 10-27, and a request that
   reached this seam is one whose method the standard has already normalized and refused. */
/* The bytes the host edge is handed for a request's method, owned (JS_FreeCString), and what they are: the
   String itself; for an unknown, its example where it has one at the park — an arm that contradicted the
   example since step 25.3 derived it grounds nothing, as the body's does — and its display shape otherwise. */
static FetchMethodClass fetch_method_bytes(JSContext *ctx, JSValueConst method, const char **pbytes)
{
    JSValue ex;

    if (!concolic_is(method)) {
        DCHECK(JS_IsString(method), "a request record's method is neither a String nor an unknown");
        *pbytes = JS_ToCString(ctx, method);
        return FETCH_METHOD_CONCRETE;
    }
    ex = concolic_example(ctx, method);
    if (JS_IsString(ex)) {
        *pbytes = JS_ToCString(ctx, ex);
        JS_FreeValue(ctx, ex);
        return FETCH_METHOD_EXAMPLE;
    }
    JS_FreeValue(ctx, ex);
    *pbytes = concolic_name_cstr(ctx, method);
    return FETCH_METHOD_UNKNOWN;
}

static JSValue fetch_park(JSContext *ctx, JSValueConst url, JSValueConst req_url, const RequestRecord *rec,
                          JSValueConst input, const HeaderList *hdrs, const char *body, size_t body_len,
                          FetchBodyClass body_class, JSValueConst signal)
{
    JSValue promise, resolving[2], deliver, call;
    JSValueConst data[3];
    const char *u;
    /* §5.4 step 2'S PARSED URL, kept for the host below. See where it is filled. */
    char *abs = NULL;
    /* FETCH §2.2.5's TWO METADATA FIELDS OF THIS REQUEST, composed HERE because the block below declares a
       `UrlRecord rec` that shadows this function's request record — and read off the RECORD rather than
       written as constants, for the reason `req.destination` two screens down is read off it: §5.4 is the one
       application of RequestInit and a second copy of any of its members drifts from it.
       THE INTEGRITY METADATA IS A REAL FIELD A PAGE CAN SET. §5.4 "Request class"'s constructor states it —
       "If init[\"integrity\"] exists, then set request's integrity metadata to it" — so `fetch(u, {integrity:
       \"sha256-…\"})` carries a digest that CSP §6.7.2.4 is entitled to see. It does not change THIS call's
       verdict today and that is the algorithm's doing rather than a shortcut: §6.8.1 gives a `fetch()` the
       empty destination, whose effective directive is `connect-src`, and §6.1.2.1 "connect-src Pre-request
       check" has no integrity arm — only the script directives reach §6.7.1.1. Carrying the field anyway is
       what keeps the request's state a fact about the REQUEST rather than about the check that happens to
       read it, so the day §6.8.1 routes one of these to a script directive nothing here has to change.
       THE CRYPTOGRAPHIC NONCE METADATA AND THE PARSER METADATA ARE BOTH UNSTATED, and that is §5.4's answer
       and not this file's: the constructor sets neither on any path, and there is no element behind a
       `fetch()` for §2.2.5's note — "generally populated from attributes and flags on the HTML element
       responsible for creating a request" — to draw either from. Each holds its initial empty string. They
       are written out rather than left to csp_request_metadata_unstated because the INTEGRITY beside them is
       stated, and this record's three fields do not all come from one claim. */
    CspRequestMetadata csp_meta;
    FetchMode req_mode;
    /* THE BORROWS THAT OUTLIVE THE SEAM — see this function's banner for which of them have to and which is
       here for shape. NULL-initialized so the single exit's give-back is one unconditional run of four frees
       rather than four tests: `JS_FreeCString` over NULL is a no-op, and the early return above happens before
       any of them is taken. */
    const char *m_method = NULL, *m_dest = NULL, *m_integrity = NULL, *m_cred = NULL;
    const char *m_ref = NULL, *m_refpol = NULL;
    size_t integrity_len = 0;
    FetchAddressClass address;
    FetchMethodClass method_class;

    promise = JS_NewPromiseCapability(ctx, resolving);
    if (JS_IsException(promise))
        return promise;
    /* §5.6 step 11, before step 12's fetch: the abort steps go on requestObject's signal, when there is one. */
    call = fetch_call_record_new(ctx);
    if (abort_signal_is(ctx, signal)) {
        JSValue algo;

        data[0] = resolving[1];
        data[1] = call;
        data[2] = signal;
        DCHECK(g_abort_stepid >= 0, "fetch() added its abort steps before their machine was declared");
        algo = JS_NewStepClosure(ctx, g_abort_stepid, 0, 3, data);
        CHECK(!JS_IsException(algo), "fetch: OOM minting §5.6 step 11's abort steps");
        abort_signal_add_algorithm(ctx, signal, algo);   /* BORROWED: the signal takes its own reference */
        JS_FreeValue(ctx, algo);
    }
    /* THE CONCRETE PROJECTION IS ASKED FOR EXPLICITLY. A URL built out of unknown external input is a CONCOLIC,
       and the ToString boundary owes C a real string rather than one — so this edge reads the concolic's own
       SHAPE, which is the display form the @H surface reports ("/api/{location.hash}"). Coercing it
       generically would either crash at that boundary or, worse, quietly de-taint the URL. */
    /* What the URL is (core/fetch/fetch.h's FetchAddressClass): §5.4 step 5 left `req_url` a string beside a
       concolic `url` exactly where it grounded the address on its example. */
    address = !concolic_is(url) ? FETCH_ADDRESS_CONCRETE
            : JS_IsString(req_url) ? FETCH_ADDRESS_EXAMPLE : FETCH_ADDRESS_UNKNOWN;
    if (concolic_is(url)) {
        /* the SHAPE, made a real string first, so there is exactly ONE ownership rule for `u` below. A live
           concolic always HAS one (solver/concolic.c mints it with the value), so the `: "{}"` that stood here
           guarded a state that cannot arise and would have sent this request to an address spelled `{}`. */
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
    /* ALWAYS FATAL, and it is a DESIGN INVARIANT rather than an OOM now: `request_init_apply` returns 0 only
       with all nine fields placed as strings, which its own closing assert states field by field, so a
       non-string here is a record that reached this seam without those steps having run. The `js_strdup` whose
       failure this used to name is gone with the `char *`. It stays a CHECK and not a DCHECK because the BYTES
       borrowed below are a RELEASE read of this value. */
    CHECK(rec != NULL && JS_IsString(rec->integrity),
          "fetch() reached the host edge with a request record carrying no integrity metadata — Fetch §5.4 "
          "step 23 fills it on every path and §2.2.5 makes the empty string its initial value, so an absent "
          "one is a record request_init_apply never filled");
    /* AND THE BORROWS, TAKEN HERE. The LENGTH comes from the value rather than from a
       `strlen` of it: §2.2.5's integrity metadata is a BYTE SEQUENCE and a JS string may hold an interior NUL,
       which `strlen` would silently truncate the digest at — `JS_ToCStringLen` is the length the string has. */
    m_integrity = JS_ToCStringLen(ctx, &integrity_len, rec->integrity);
    method_class = fetch_method_bytes(ctx, rec->method, &m_method);
    m_dest      = JS_ToCString(ctx, rec->destination);
    m_cred      = JS_ToCString(ctx, rec->credentials);
    m_ref       = JS_ToCString(ctx, rec->referrer);
    m_refpol    = JS_ToCString(ctx, rec->referrer_policy);
    CHECK(m_integrity && m_method && m_dest && m_cred && m_ref && m_refpol,
          "OOM borrowing the §2.2.5 request record's bytes for the trusted host seam");
    csp_meta = csp_request_metadata(/*cryptographic nonce metadata*/ "", 0,
                                    m_integrity, integrity_len,
                                    /*parser metadata*/ CSP_PARSER_METADATA_EMPTY);
    /* AND §2.2.5's MODE, READ HERE FOR csp_meta's REASON: the §4.3 block below declares its own `UrlRecord
       rec`, which shadows the request record, so both facts this function takes OFF that record are taken
       before the shadow rather than reached for inside it. */
    {
        /* THE MODE IS CONSUMED INTO A DOMAIN AND NOT CARRIED, so its bytes are borrowed and given back right
           here rather than joining the four above: `FetchMode` is an enum and nothing downstream holds the
           token. */
        const char *mode_c = JS_ToCString(ctx, rec->mode);
        CHECK(mode_c != NULL, "OOM borrowing §2.2.5's mode for §4.1 step 7's Integrity Policy disjunct");
        req_mode = fetch_mode_of_token(mode_c);
        JS_FreeCString(ctx, mode_c);
    }
    if (u) {
        /* §4.3 SCHEME FETCH: "Switch on request's current URL's scheme". The scheme is what the URL PARSER
           says it is and not what the string starts with, so the URL is parsed here and every arm below reads
           that record — which is also what lets §6 have the parsed URL it asserts on. A concrete URL is
           parsed from §5.4 step 5's serialization (`req_url`), which the parser accepts against any base. A
           concolic's shape may parse or not, and is none of the local arms either way. */
        UrlRecord rec;
        const char *scheme;
        /* What is parsed: §5.4 step 5's serialization where the string arm made one, else the value's own
           string (a Request input's URL, or a concolic's shape). */
        const char *pu = JS_IsString(req_url) ? JS_ToCString(ctx, req_url) : NULL;
        const char *src = pu ? pu : u;

        CHECK(!JS_IsString(req_url) || pu != NULL, "OOM borrowing Fetch §5.4 step 5's parsed URL");
        url_record_init(&rec);
        scheme = fetch_parse_url(ctx, &rec, src, strlen(src)) ? rec.scheme : NULL;
        /* WHETHER THIS FLOW HAS A URL AT ALL, asked ONCE because two different steps below turn on the same
           one fact. A CONCOLIC's parse produced a record out of a DISPLAY FORM: its shape
           `/api/u?uid={state}.id` does parse, and it is not the address the request will go to — §5.4 step 2's
           URL is unknown for exactly as long as the value is, unless step 5 grounded it on its example. Every algorithm that reads a URL record as the
           request's URL is therefore off for it, which is why the serialization below and §2.9 above it read
           this and not the parse's own success. */
        bool url_is_real = address != FETCH_ADDRESS_UNKNOWN;

        DCHECK(scheme != NULL || !url_is_real,
               "a concrete fetch() URL reached Fetch §4.3's scheme switch and the URL parser refused it. It is "
               "§5.4 step 5's own serialization (FETCH_RECORD), or a Request input's serialized URL, and a "
               "serialized URL parses against any base, so this is the parser and its serializer disagreeing");

        /* §4.1 MAIN FETCH STEP 7, and it runs HERE — before §4.3's scheme fetch, which is step 12 — because
           that is the order the two steps are in. "If should request be blocked due to a bad port, should
           fetching request be blocked as mixed content, should request be blocked by Content Security Policy,
           or should request be blocked by Integrity Policy Policy returns blocked, then set response to a
           network error", and §5.6 step 12's processResponse
           step 3 makes a network error a rejected TypeError. It is the same settle §4.3's two local schemes
           reject through, and it returns before the host is owed anything: a blocked request must never
           become a pending entry, or the flow parks forever on a reply the trusted zone was never asked for.
           THE STEP IS ONE DISJUNCTION AND IS WRITTEN AS ONE. CSP §4.1.2 is the second of its three checks
           (core/frame/policy_container.h), asked of THIS document's policy container with Fetch §2.2.5's
           DESTINATION for a `fetch()`, which is the EMPTY STRING — §6.8.1's first row, and the reason
           `connect-src` is the directive that governs this call. A fresh request has a REDIRECT COUNT of 0,
           which is what makes a `script-src https://cdn/a/` path-part mean the path it says.
           A CONCOLIC IS ALLOWED, and soundly so rather than by omission: §2.9 asks whether the port is one of
           83 numbers, an unknown value answers neither yes nor no, and the solver's rule for an undecided
           predicate is that uncertainty KEEPS the arm. Blocking on the accident that a shape's text carried
           `:25` would delete a real endpoint from the surface. The same sentence covers §4.1.2: a policy is
           matched against a URL, and a shape is not the URL the request will go to. */
        /* FETCH §4.1 "Main fetch" STEP 6, BEFORE STEP 7. §5.4's Request has the EMPTY destination, which is
           none of Mixed Content §4.1's three, so this answers NULL and `abs` below is the address step 2
           resolved. It is asked anyway, for the reason the disjunction is one component: a step some entries
           ask and others do not is one missing capability wearing two names. */
        if (url_is_real) {
            /* §5.4's constructor steps set no INITIATOR — the field's §2.2.5 initial value — so NULL is this
               algorithm's answer and not a value this entry failed to read off the record. */
            char *up;

            fetch_main_report_csp(ctx, src, /*destination*/ "", csp_meta);   /* §4.1 step 4 */
            up = fetch_main_upgrade(ctx, src, /*destination*/ "", /*initiator*/ NULL);
            DCHECK(up == NULL,
                   "Mixed Content §4.1 upgraded a fetch()'s address — its step 1.4 ends the algorithm for a "
                   "destination that is not `image`, `audio` or `video`, and Fetch §5.4 \"Request class\" "
                   "gives a request built here the EMPTY destination (§2.2.5's \"unless stated otherwise\"), "
                   "so an upgrade means this entry's destination has come apart from the one it states below");
            free(up);
        }
        if (url_is_real && fetch_main_blocked(ctx, src, /*destination*/ "", csp_meta,
                                              req_mode)) {
            JSValue value;

            JS_ThrowTypeError(ctx, "Failed to fetch");
            value = JS_GetException(ctx);
            url_record_free(&rec);
            JS_FreeCString(ctx, pu);
            fetch_settle_local(ctx, resolving, value, /*reject*/ 1);
            JS_FreeCString(ctx, u);
            JS_FreeValue(ctx, resolving[0]);
            JS_FreeValue(ctx, resolving[1]);
            JS_FreeValue(ctx, call);
            return promise;
        }
        /* §5.4 STEP 2'S ANSWER, KEPT RATHER THAN THROWN AWAY — and this is the whole of the fix. The parse
           above already resolved the page's string against the API base URL, which is what step 2 says the
           request's URL IS; the record was then freed and the host was handed `u`, the RAW string the page
           wrote. So a bundle's ordinary `fetch('/api/users')` asked the trusted zone to fetch the nine
           characters `/api/users`, and Fetch §4.1 "Main fetch" — "If internalResponse's URL list is empty,
           then set it to a clone of request's URL list" — gave the reply a list whose one member is a
           relative reference. `response.url` then runs the URL
           parser back over that member with NO BASE, because every item of a URL list is absolute by the time
           it is in one, and refuses it: `a response's URL list held a string the URL parser refuses`, which is
           where the WPT corpus aborts. Every host was papering over it differently — the smoke fixture
           re-resolves against the document address before building its reply, the WPT runner passes `req.url`
           straight through and aborts — which is exactly the shape of a contract that was never stated.
           IT ALSO GIVES THE ENDPOINT SURFACE ITS HOST. `<METHOD> <host><path>` is the identity a learned schema
           is filed under (engine.c), and a relative reference has no host to file it by, so two origins'
           `/api/users` were one key.
           A CONCOLIC IS EXEMPT, and that is not an oversight to tidy later: its shape is a DISPLAY form, not a
           URL. `/api/u?uid={state}.id` does parse — the parser percent-encodes the braces — and serializing it
           would hand back `%7Bstate%7D.id`, which is the quiet de-tainting the projection above exists to
           prevent. A shape stays the shape. */
        if (url_is_real)
            abs = url_serialize(&rec, /*exclude_fragment*/ false);
        url_record_free(&rec);
        JS_FreeCString(ctx, pu);
    }
    if (u) {
        /* TWO CAPTURES, not three. The request's URL used to ride the closure and become the Response's `url`;
           §2.2.6 makes that the last item of the response's URL LIST, which the trusted host observes and
           delivers on the reply — so the capture is gone rather than kept beside the list as a second answer
           to one question. */
        data[FETCH_DELIVER_RESOLVE] = resolving[0];
        data[FETCH_DELIVER_REJECT] = resolving[1];
        data[FETCH_DELIVER_RECORD] = call;
        DCHECK(g_deliver_stepid >= 0, "fetch() parked a reply before its delivery machine was declared");
        deliver = JS_NewStepClosure(ctx, g_deliver_stepid, 1, 3, data);
        if (!JS_IsException(deliver)) {
            FetchRequest req = {0};
            JS_SetPropertyStr(ctx, call, "controller", JS_DupValue(ctx, deliver));
            /* `GET` IS THE REQUEST'S OWN METHOD, NOT A HOLE FILLED HERE — Fetch §2.2.5 "Requests": "A request has an
               associated method (a method). Unless stated otherwise it is `GET`." The park is keyed on
               (method, url) (solver/engine.h), so a request that reached the seam unnamed would collect another
               request's reply. IT IS ON THE RECORD NOW, which is where this comment said it belonged: §5.4
               step 25 writes it there, and `GET` is what step 12 leaves standing for a page that named none. */
            DCHECK(*m_method,
                   "fetch() reached the host edge with a request record carrying no method — Fetch §5.4 step 25 "
                   "fills it on every path and §2.2.5 gives a request `GET` unless stated otherwise, so an "
                   "absent one is a record request_init_apply never filled. The EMPTY test is on the borrowed "
                   "bytes rather than the value because that is what the park is keyed on");
            req.method = m_method;
            req.method_class = method_class;
            /* AND THE METADATA THE CHECK ABOVE WAS GIVEN, ON THE REQUEST — so the park's own §4.1 step 7 asks
               the identical question of the identical request. It is the same value and not a second reading
               of §5.4: `csp_meta` is composed once, above, out of the record's integrity and §5.4's unstated
               nonce. */
            req.metadata = csp_meta;
            /* THE PARSED URL WHERE THERE IS ONE. `u` survives as the fallback for the two inputs that have no
               parsed form: a concolic's shape, and a relative reference in a document with no address at all
               (fetch_parse_url is absolute-only then, which is the honest answer for a platform-less build). */
            req.url = abs ? abs : u;
            /* AND ITS DESTINATION IS THE EMPTY STRING, WHICH IS A VALUE AND NOT AN OMISSION. Fetch §2.2.5
               "Requests" gives a request a destination and says "unless stated otherwise it is the empty
               string"; §5.4's Request constructor states nothing otherwise, and §2.2.5's own table puts
               `fetch()` and XMLHttpRequest on the row whose destination is "" and whose CSP directive is
               `connect-src`. So this is the request's real destination — the positive statement `these bytes
               are data, not a resource of a type`, which is what makes the trusted zone's CORB class a fact
               read off the request rather than a guess made about the address. It is READ off the record now
               rather than written here, because §2.2.5 puts it on the request and both of §5's entry points
               fill it through the one function that does. */
            req.destination = m_dest;
            /* AND ITS CREDENTIALS MODE, OFF THE SAME RECORD — §5.4 step 19 is "If init[\"credentials\"] exists,
               then set request's credentials mode to it", over a request that already holds §2.2.5's
               `same-origin` for an input that named none, and request_init_apply writes exactly that. It is
               READ here rather than decided here for `destination`'s reason: §5.4 puts the field on the
               request and the one function that applies that dictionary fills it.
               THIS MACHINE'S OWN BANNER RECORDS THIS FIELD AS A DEFECT THE DICTIONARY CONVERSION CLOSED
               ("the other thirteen were accepted by the page and dropped on the floor"), and it closed half
               of it: `{credentials: "include"}` has been CONVERTED and answerable through
               `request.credentials` since that diff, and it still reached the network as nothing at all,
               because this record had nowhere to put it. This line is the other half. */
            req.credentials = fetch_credentials_of_token(m_cred);
            /* …AND FETCH §2.2.5's MODE, off the same record and for the identical reason. §5.4's constructor
               steps set it — "Let mode be init["mode"] if it exists, and fallbackMode otherwise", where a
               request built from a STRING has fallbackMode `cors`, which is what makes an ordinary
               `fetch(url)` a CORS request. request_init_apply writes that word; this reads it back as the
               domain, and its only consumer is §4.1 step 7's Integrity Policy disjunct. */
            req.mode = req_mode;
            /* …AND §2.2.5's REFERRER AND REFERRER POLICY, off the same record. The record holds the referrer in
               the form §5.4's getter answers (request_referrer_apply), so "" is "no-referrer" and
               "about:client" is "client"; anything else is the URL step 14 kept. */
            req.referrer = !*m_ref ? "no-referrer" : !strcmp(m_ref, "about:client") ? "client" : m_ref;
            req.referrer_policy = m_refpol;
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
            /* §4.3 SCHEME FETCH, ASKED HERE AND NOT ONLY AT THE SEAM BELOW, BECAUSE THIS CALLER HOLDS ONE INPUT
               NO OTHER CALLER HAS: §5.4's CAPTURED blob URL entry. A `Request` resolved its `blob:` URL when it
               was built, so a page that revoked the URL afterwards still fetches; a URL STRING has nothing to
               have captured and the store is consulted for it. Every other component reaches §4.3 through
               `fetch_owe`, which asks with no capture because no other standard has a Request to have made one.
               The seam asks AGAIN on the way past and cannot disagree: the capture is read by §4.3's `blob` arm
               alone, and a request that reached the line below took the `HTTP(S) scheme` arm, which no capture
               can move. */
            if (!scheme_fetch_answer(ctx, deliver, &req, request_blob_entry(input)))
                fetch_owe(ctx, deliver, &req);
            JS_FreeValue(ctx, deliver);
        }
        JS_FreeCString(ctx, u);
    }
    free(abs);
    /* THE BORROWED STRINGS, BACK AT THE ONE EXIT — after `fetch_owe`, because `FetchRequest.method`,
       `.destination` and `CspRequestMetadata.integrity` hold them BY POINTER and the trusted host reads them
       inside that call. */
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

/* §5.6 "Fetch methods"' `fetch(input, init)` NEVER THROWS, AND THAT IS NOW A DECLARATION.
 *
 * §3.7.7 Operations' `Try` wraps the brand check, the overload resolution, EVERY argument conversion and the
 * method steps, and its last steps are "if an exception E was thrown: If op has a return type that is a promise
 * type, then return ! Call(%Promise.reject%, %Promise%, «E»)". §5.6's IDL is
 * `[NewObject] Promise<Response> fetch(RequestInfo input, optional RequestInit init = {})`, so an invalid
 * header value, a refused method, a `{mode: "navigate"}` or a `{credentials: "always"}` all REJECT — a page
 * writes `fetch(u, init).catch(...)` and a synchronous throw goes straight past the catch it wrote.
 *
 * A HAND-ROLLED `fetch_reject_pending` STOOD HERE and every stage of this machine had to remember to call it.
 * It could only ever cover the throws this file's OWN copy of §5.4 made; the ones Web IDL makes during the
 * dictionary conversion — which is where thirteen of `RequestInit`'s members now get their TypeErrors — were
 * never reachable from it at all. `idl_returns_promise` states the rule once, in the place §3.7.7 puts it. */

/* WHERE THIS MACHINE RESTS, AS THE TWO STANDARDS NUMBER IT.
 *
 * §5.6 "Fetch methods"' `fetch(input, init)` is THIRTEEN steps, and its SECOND one is
 * "Let requestObject be the result of invoking the initial value of Request as constructor with input and init
 * as arguments" — so the algorithm this machine walks is §5.4's, and every stage below but the last names a
 * step of it. (This banner said "three steps" and that was simply wrong; the count is the spec's own, taken by
 * walking its `<ol>` with list depth tracked, which is also how §5.4's forty-two were counted.)
 *
 * IT PERFORMS §5.4 INLINE because the request it builds never becomes a Request OBJECT, and it may not yet be
 * one: §5.4 step 5 parses the input STRING, and this tool's headline input is a URL built out of unknown
 * external input, which no `const char *` can carry. request.h's residual on `request_init_apply` states what
 * that costs and what closes it. What is NOT a consequence of that, and was the defect, is the INIT: `init` is
 * `RequestInit`, Web IDL §3.2.17 Dictionary types converts it member by member IN LEXICOGRAPHICAL ORDER before
 * step 1 of either algorithm, and this machine used to do that conversion ITSELF with three [[Get]]s — `body`,
 * `headers`, `method` — out of a dictionary with SEVENTEEN members. The other thirteen were accepted by the
 * page and dropped on the floor: `{credentials: "include"}` reached the network as "same-origin",
 * `{mode: "navigate"}` and `{cache: "only-if-cached"}` built requests a browser refuses, `{keepalive: true}`
 * was extracted as false, and `{signal}` produced a request that could not be aborted. Those are WRONG ANSWERS,
 * and the reason they could exist is that the second copy of §5.4 had no way of being told the first had grown
 * a step.
 *
 * SO THE DICTIONARY IS THE DECLARATION'S NOW — the SAME `RequestInit` table §5.4's own constructor declares
 * (request_init_members) — and the five stages that hand-read it are gone with it. Nothing below reads a
 * property of `init` at all: it is the engine-built converted dictionary, so the whole span from step 10 to
 * step 27 runs in one stage that cannot park. */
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

/* The realm fetch() runs in, which is its receiver's: Web IDL §3.7.7 "Operations" takes "the this value, if it
   is not null or undefined, or realm's global object otherwise", and Fetch §5.6 "Fetch methods" reads "this's
   relevant realm" for the Response. Chrome 155 also takes the request's client, its URL's base and the
   returned promise from the receiver, so a fetch taken from another window and called on this one is this
   window's request (measured with the iframe live and removed). A receiver whose document is not fully
   active answers NULL with a TypeError pending, as Chrome 155 rejects it on the line after the iframe's
   removal; §5.6 states no such step for fetch() (fetchLater's step does), so Chrome is the oracle here. The
   test is the Window's navigable being null (window_proxy_navigable_null), which §7.3.1.6's sever makes true
   synchronously, ahead of §7.5.10's queued destroy. Asked at each stage that reads the client, since page
   code between stages can remove the receiver's iframe. */
static JSContext *fetch_receiver_realm(JSContext *ctx, JSValueConst this_val)
{
    JSValueConst nav;

    if (realm_global_is_worker(ctx)) {
        /* A worker realm's one global is the only WorkerGlobalScope its code can reach (HTML §8.1.2.1: one
           realm per worker agent), so §3.7.7's receiver is this realm or not a WorkerGlobalScope at all. Its
           client is the worker's environment settings object (HTML §10.2.6.2), which document_base_url,
           document_referrer_source and document_policy answer for this realm. */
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
    HeaderList hl = { 0 };   /* the header list as the surface and the host are shown it, stated at the edge */
    int r, prov, driven;
    /* THE HOST EDGE'S ONE READING OF WHAT THIS REQUEST'S BODY IS — see the switch at the edge below. */
    const char *body_bytes = NULL;
    size_t body_bytes_len = 0;
    BodyContent body_kind = BODY_NONE;

    if (hdr->stage == FETCH_URL) {
        /* THE ONE-TIME CAPTURE, GATED ON A FLAG AND NOT ON A SLOT: the flag is also what the release reads to
           pair endpoint_fetch_edge_began with its teardown row. A zeroed step state's JSValue is the INTEGER 0
           and not JS_UNDEFINED, so "is this slot filled" is never the question; the flag is.
           THE INPUT IS KEPT rather than read back off the arguments later, because a Request carries a captured
           blob URL entry that its `url` string cannot express. */
        if (!s->captured) {
            if (!fetch_receiver_realm(ctx, hdr->this_val)) {
                JS_FreeValue(ctx, cb_result);
                return -1;
            }
            s->captured = 1;
            /* THE CONSTRUCTION BEGAN — the ASK this edge owes the @H surface, raised once per world in which a
               page-level `fetch()` call reached this body. solver/endpoint.h states why it may be paired by a
               containment with neither the teardown rows nor the call row: a copy forked after this line
               inherits the flag and does not come through here, and a copy forked in the prologue's
               conversions comes through here again against the one call. */
            endpoint_fetch_edge_began();
            s->input = JS_DupValue(ctx, input);
            s->url = s->req_url = s->body_mime = JS_UNDEFINED;
            s->hdrs = header_pairs_new(ctx);   /* before any stage that appends to it */
            /* …AND §2.2.5's RECORD, FOR THE SAME REASON AS THE TWO SLOTS ABOVE AND ONE MORE: its nine fields
               are DECLARED to this machine's `visit`, so a deep-fork copy arrives holding its own references to
               them and inherits `captured` — running this on a sibling would drop nine references the clone
               took. The flag is what keeps the init on the original's single first entry, which is the same
               thing it does for `input`. */
            request_record_init(&s->rec);
        }
        /* Fetch §5.4 Request class step 5 takes a USVString input as the URL to parse; step 6.2 takes a Request
           input's request, whose URL is read off the record (request_url) and not through the page-visible `url`
           attribute. Which arm runs is a brand, Web IDL §3.2.25 Union types' resolution of `RequestInfo = Request
           or USVString`, never a shape test: a concolic URL is carried as an object and is the string member. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->url = request_is(input) ? request_url(ctx, input) : JS_DupValue(ctx, input);
        s->ground = 1;
        hdr->stage = FETCH_URL_STR;
    }
    if (hdr->stage == FETCH_URL_STR) {
        /* THE UNION'S OTHER MEMBER, CONVERTED — and it is its own stage because ToString on a page object runs
           the PAGE's code, so it is a request the machine parks on rather than a coercion performed from C.
           A CONCOLIC IS NOT CONVERTED HERE, and that is the one exception this stage must state rather than
           discover. Its value is not known yet, so there is no string to produce; fetch_park asks it for its
           SHAPE explicitly at the ToString boundary, and stringifying it here would hand that boundary a plain
           string and DE-TAINT the URL — the endpoint would still be recorded, and it would be recorded as
           though the page had computed it. Primitives need no stage either: `JS_ToCString` in fetch_park is
           already ToString for every one of them. */
        if (JS_IsObject(s->url) && !concolic_is(s->url)) {
            JSValue str;
            /* An object may answer unknown input (a URL whose record is unknown serializes to one): that
               unknown is the string member, carried as an unknown input is, so the request is classed and
               recorded by it. */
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
        /* The address of an unknown input is grounded on its example below, which is the world this session
           observed. Where the input's own bytes leave its host open, the world where it is another value is a
           second completion of step 5: its request is the attacker's to point, and its reply the attacker's
           server's (engine.c's declined arm names that source), so it runs too. Outcome 0, the example's, is
           the completion run on the operand's example.
           Named residual. Not covered: the same two worlds for a Request input (request.c's
           request_url_unknown_parse) and for XMLHttpRequest's open(), which ground on the example alone. Next
           diff builds: their grounding asked as this question. Absence shows as: a reply source read from an
           XMLHttpRequest whose host the fragment decides, parked with no attacker-server search. */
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
        /* §5.4's "this's relevant settings object", for the request the receiver's realm constructs. */
        JSContext *rctx = fetch_receiver_realm(ctx, hdr->this_val);

        if (!rctx) {
            JS_FreeValue(ctx, cb_result);
            return -1;
        }
        /* §5.4 steps 10-27 through the one implementation of them (request.h). None of this can park: the
           declaration converted every member before this machine's first stage ran. A Request input's record
           is step 12's carry-forward; its header list is carried below and its body at FETCH_BODY.
           Named residual. Not covered: a Request input's signal (step 6.3), so this request's signal follows
           init["signal"] alone. Next diff builds: step 29's « signal » holding the input's signal where
           init["signal"] does not replace it, at the two reads of init["signal"] below. Absence shows as a
           fetch of a Request whose own signal was aborted being sent. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* §5.4 STEP 5, the string arm, through the constructor's own implementation: a string the URL parser
           refuses, or one carrying credentials, is a TypeError and the promise rejects. The parsed URL IS the
           request's URL from here on, so it is held in `req_url` before the stages below run page code that
           could move the document base URL. A Request input contributes its parsed URL (step 6). A concolic
           has no bytes to parse yet; fetch_park reads its shape. */
        /* An address composed out of unknown input is grounded on its example where it has one: the example is
           the address the page computes from what this session observed, so it is step 5's input for that
           session. An example that does not parse grounds nothing and the address stays unknown, rather than
           throwing step 5's TypeError for every world the unknown admits. fetch_park reads the outcome off
           `req_url`: a string beside a concolic `url` is a grounded address. */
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
        /* A Request built from an unknown input grounded its URL on the input's example the same way, at its own
           §5.4 step 5 (request_url_unknown). */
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
        /* A positive answer is step 25.2's fork over an unknown method, with `s->rec` re-initialized: this
           stage is re-entered at its top, and everything above re-runs over values it frees first. */
        r = request_init_apply(rctx, hdr, init, request_record_of(s->input), &s->rec);
        if (r != 0) return r;
        /* §5.4 step 12's "A copy of request's header list" for a Request input, whose Headers object's list
           is its request's (step 31), so a header the page wrote through `request.headers` is on it. It is
           re-appended under this request's guard as step 33.4 does and dropped where init["headers"] exists
           (steps 33.2-33.3), which request.c's constructor states the equivalence of. */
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

    /* §5.4 steps 31 and 32.2's guard, a function of the mode step 18 settled: "request", or
       "request-no-cors" under a "no-cors" mode, which drops what that mode does not admit. */
    DCHECK(JS_IsString(s->rec.mode) && (JS_IsString(s->rec.method) || concolic_is(s->rec.method)),
           "the fetch machine reached §5.4 step 32 with an unfilled request record — every stage from here on "
           "reads the mode and the method, and request_init_apply fills both or fails, so a record with "
           "neither means a stage transition skipped FETCH_RECORD rather than a member being absent. The test "
           "is for a STRING and not for a non-null pointer: a record these stages reach before FETCH_RECORD "
           "holds JS_UNDEFINED, and one whose holder was allocated zeroed holds the integer 0");
    guard = request_str_is(ctx, s->rec.mode, "no-cors") ? HEADERS_GUARD_REQUEST_NO_CORS : HEADERS_GUARD_REQUEST;

    if (hdr->stage == FETCH_GUARD) {
        /* §5.4 step 32.1: under a "no-cors" mode the method must be a CORS-safelisted method — §2.2.1 Methods'
           `GET`, `HEAD` or `POST` — and anything else is a TypeError. Its own stage because it forks over an
           unknown method and the header fill after it parks (request.c's constructor states the same). */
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
        /* §5.1: a request's header list has guard "request" — the names the browser owns (Host, Cookie,
           Origin, the method-override family carrying CONNECT/TRACE/TRACK) are dropped rather than sent. */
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
        /* §5.4 step 34: "Let inputBody be input's request's body if input is a Request object; otherwise
           null." */
        BodyState *input_body = request_is(s->input) ? request_body(s->input) : NULL;

        if (input_body && !input_body->has) input_body = NULL;
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* §5.4 step 35: a body with a GET or a HEAD is a TypeError, whether it is the init's or the input
           Request's. The method is the record's, so this is the test the constructor makes. */
        if (init_body || input_body) {
            bool get_head = false;

            /* Asked before this stage writes anything, because a fork re-enters it at its top. */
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
            /* §5.4 step 37.1 extracts "with keepalive set to request's keepalive", the value step 24 read out
               of the dictionary: §5.2's ReadableStream arm throws a TypeError where keepalive is true. */
            if (body_extract(ctx, &s->body, bv, s->rec.keepalive != 0, &mime) < 0) {
                free(mime);
                JS_FreeValue(ctx, bv);
                return -1;
            }
            /* §5.4 step 37.4's type: appended only where the init's own headers do not already name one, which
               the fill above has decided — so it is appended after asking the list. */
            JS_FreeValue(ctx, s->body_mime);
            s->body_mime = mime ? JS_NewString(ctx, mime) : JS_UNDEFINED;
            free(mime);
            /* WHY A NULL SOURCE MEANS A STREAM: Fetch §5.2 "BodyInit unions"' extract opens by letting source
               be null and every arm but the ReadableStream one assigns over it, so a body whose source is null
               came from that arm and no other. core/fetch/body.h stores the fact because it cannot be derived.
               FETCH §5.4 "Request class" STEP 39 is what then applies, and both of its sub-steps are §5.4's:
               step 39.1 throws a TypeError when initBody is non-null and init["duplex"] does not exist, and
               step 39.2 throws one when this's request's mode is neither "same-origin" nor "cors". The whole
               step was unreachable here, because `duplex` and `mode` were two of the thirteen members this
               machine never read. It is the PRESENCE of `duplex` and never its value: `RequestDuplex` has the
               one value "half", so Web IDL §3.2.18 Enumeration types has already refused every other spelling
               at the conversion. */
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
        /* §5.4 steps 38-41: the input Request's body is this request's only where the init supplied none. */
        if (!init_body && input_body) {
            bool locked = false;

            /* Step 39.2, for a body whose source is null (§5.2's ReadableStream arm). */
            if (input_body->source_null && !request_str_is(ctx, s->rec.mode, "same-origin") &&
                !request_str_is(ctx, s->rec.mode, "cors")) {
                JS_ThrowTypeError(ctx, "a fetch with a ReadableStream body must have mode \"same-origin\" "
                                       "or \"cors\"");
                return -1;
            }
            /* Step 41.1: "If inputBody is unusable, then throw a TypeError", §2.2.4 Bodies' disturbed or
               locked. */
            readable_stream_query(input_body->stream, NULL, &locked);
            if (input_body->used || readable_stream_disturbed(input_body->stream) || locked) {
                JS_ThrowTypeError(ctx, "a Request whose body is disturbed or locked cannot be fetched");
                return -1;
            }
            /* Step 41.2: "Set finalBody to the result of creating a proxy for inputBody", which leaves the
               input Request's body disturbed (core/fetch/body.h). */
            if (body_create_proxy(ctx, s->input, input_body, &s->body) < 0)
                return -1;
        }
        hdr->stage = FETCH_CALL;
    }

    DCHECK(hdr->stage == FETCH_CALL,
           "the fetch machine was re-entered at a stage §5.4 and §5.6 do not have between them");
    JS_FreeValue(ctx, cb_result);
    /* The request's client, the endpoint it is recorded under and the promise and Response §5.6 step 12
       makes are the receiver realm's. */
    JSContext *rctx = fetch_receiver_realm(ctx, hdr->this_val);
    if (!rctx) return -1;
    /* Fetch §5.6 "Fetch methods" STEP 4: "If requestObject's signal is aborted, then: Abort the fetch() call with p, request, null,
       and requestObject's signal's abort reason. Return p." — and aborting a fetch() call step 1 is "Reject
       promise with error", which §3.7.7's promise return type makes a throw from here.
       IT ASKS init["signal"] AND NOT A REQUEST OBJECT'S, and the two give the same answer for this step. §5.4
       step 30 sets the request object's signal to DOM §3.2 Interface AbortSignal's create a dependent abort
       signal over « init["signal"] », whose step 2 is "For each signal of signals: if signal is aborted, then
       set resultSignal's abort reason to signal's abort reason and return resultSignal" — so a dependent
       signal built from an aborted source is aborted, with that source's reason.
       A signal aborted after this line is step 11's, whose abort steps fetch_park adds (js_fetch_abort_step). */
    {
        JSValue sig = idl_dict_get(ctx, init, "signal");
        int aborted = 0;

        /* ONCE PER INVOCATION, NOT ONCE PER ENTRY — and `step_fork_pending` is the only test that is. A fork
           re-enters this arm AT ITS TOP TWICE, once in the parent carrying the answer and once in the sibling
           re-asking, so an init placed here unguarded runs on both of them and OVERWRITES the owned reference
           the seam is HOLDING in `sig_flag` across the park, with nothing left to free it: about two leaked
           references to the concolic flag per fork, which §Testing counts as a failure. `hdr->stage` is not
           that test — it is FETCH_CALL on all three entries — and neither is a phase counter written below the
           ask, which still reads its initial value on both fork entries; abort.h names this exit rather than
           leaving each caller to re-derive it, because the seam's FIRST consumer was landed with exactly that
           defect. THE CHOICE IS NOT BETWEEN THIS AND `captured`: that flag would also be clean here (it is
           written at FETCH_URL, ABOVE the ask, so it reads 1 on both fork entries, which is the property a
           phase counter lacks), and it is not used because the init belongs where a reader of the ask can see
           it and because this stage cannot be re-entered except by a fork — §5.6 step 12 does not park this
           machine, it returns the promise the flow parks on, which the `offered` assert below states.
           THE GUARD IS ON THE INIT AND NEVER ON THE ASK: the sibling MUST re-ask, because the arm it takes is
           replayed from the flow's own decision vector AT the ask, and an answer baked into the clone would be
           a second, weaker answer to a question the vector has already settled. */
        if (!step_fork_pending(hdr))
            s->sig_flag = JS_UNINITIALIZED;
        /* THE SLOT IS EMPTY EXACTLY WHEN NO FORK OVER IT IS OUTSTANDING — one fact about the seam's borrow, and
           the only thing about this slot a reader can check. Both halves are the two defects the init above is
           for and each is constructible: delete the init and a first entry arrives holding the INTEGER 0 of a
           zeroed state with no fork outstanding, which the seam reads as a filled slot and answers `false`
           from; delete the GUARD and a fork entry arrives empty, which is the leak. */
        DCHECK(step_fork_pending(hdr) ? !JS_IsUninitialized(s->sig_flag)
                                      : JS_IsUninitialized(s->sig_flag),
               "§5.6 step 4's signal test reached its ask with the seam's borrow and this machine's outstanding "
               "fork disagreeing — abort_signal_aborted_step fills this slot at the ask, HOLDS it across "
               "JS_STEP_FORK because the sibling resumes AT the ask, and clears it when it answers, so a held "
               "slot with no fork outstanding is a reference nothing will free and an empty one with a fork "
               "outstanding is the operand the resuming arm was about to be asked about");
        /* THE PARKING FORM, because this ask CAN fork and this machine CAN carry the sibling. The plain
           `abort_signal_aborted` returns a `bool` and therefore cannot say "I forked", so it reached
           solver/engine.c's seam from inside this C activation with nowhere for the sibling to resume and
           ABORTED — on `AbortSignal.timeout()`, which is what a real bundle's own use of this member spells.
           There is nothing to build here: `js_fetch_decl` already declares this body a step machine, so the
           driver holds the resume point it clones at and the whole repair is asking through the seam that can
           return the fork code. It is the BRANCH seam (`step_tobool_run`), keyed by the OPERAND'S OWN identity,
           so a page's own `if (signal.aborted)` and this test are ONE constraint entry — not the outcome seam,
           which keys by (operand, operation, completion) and is for a machine's own completions.
           THE BRAND TEST STAYS IN FRONT OF IT and is not redundant with the seam's own non-signal arm: it is
           what keeps an absent `signal` — the ordinary `fetch(u)` — from reaching the solver at all. */
        if (abort_signal_is(ctx, sig)) {
            r = abort_signal_aborted_step(ctx, hdr, sig, &s->sig_flag, &aborted);
            if (r) {
                /* PARKED. `sig` is released and there is nothing outstanding to discharge: this stage freed
                   `cb_result` above, and both entries a fork produces are re-entered with JS_UNDEFINED rather
                   than with the same delivery (quickjs.c states it at `step_fork_pending`, which is also why
                   that free is correct on all three entries). The stage is unchanged, so the re-read of §5.6
                   step 4's signal is the same read of the same converted member. */
                JS_FreeValue(ctx, sig);
                return r;
            }
        }
        if (aborted) {
            /* §5.6 step 4's abort reason, and it REPLAYS rather than forking a second time — verified at
               decide.c rather than assumed, because a second fork here would reach the same abort this routing
               exists to remove. `abort_signal_reason` asks the NON-parking test over the SAME `aborted` flag,
               and `decide_key` composes a branch identity out of THE VALUE ALONE, so both asks are one key;
               `decide_arm` then asks the CONSTRAINT FIRST and consumes no vector slot for a predicate this flow
               has already decided. This arm has just recorded `aborted = 1` under that key, so the read is
               answered as a feasible refinement and never reaches `engine_prepare_fork`. A flag that is not
               concolic does not reach the solver at all — `decide_branch` returns -1 for one before any key is
               composed — so the concrete `AbortSignal.abort()` case is unchanged. */
            JSValue reason = abort_signal_reason(ctx, sig);

            JS_FreeValue(ctx, sig);
            JS_Throw(ctx, reason);
            return -1;
        }
        JS_FreeValue(ctx, sig);
    }
    /* §5.4 step 37.4, asked of the list the fill built: the extracted type is appended only where the init's
       own headers named no `Content-Type`. */
    if (!JS_IsUndefined(s->body_mime)) {
        char *have = header_pairs_get(ctx, s->hdrs, "content-type");
        const char *m = have ? NULL : JS_ToCString(ctx, s->body_mime);
        if (m) { header_pairs_append(ctx, s->hdrs, "content-type", m); JS_FreeCString(ctx, m); }
        free(have);
    }
    /* WHAT THE BODY IS, READ ONCE FOR THE WHOLE EDGE. Three of core/fetch/body.h's four arms reach here and
       they are three different facts this edge used to average into `bytes == NULL`:
       BODY_BYTES is the ordinary request; BODY_SHAPE is a body built out of UNKNOWN EXTERNAL INPUT, whose
       DISPLAY SHAPE is what the @H surface records for exactly the reason fetch_park above records a concolic
       URL's; and BODY_STREAM has no bytes at all yet. */
    body_kind = body_state_content(&s->body, &body_bytes, &body_bytes_len);
    /* A STREAM-BACKED BODY HAS NO BYTES YET, AND THE PARK TAKES BYTES. Fetch §5.2's ReadableStream arm sets the
       body's stream and leaves `source` null — there is nothing to send until the stream is READ — while every
       other arm produces the bytes during extraction. This park read `bytes`, which the stream arm never
       writes, so `fetch(u, {method:"POST", body: stream})` went to the host as a POST with an EMPTY body and
       the endpoint surface recorded that request as the one the page made. What to build is Fetch §5.2's
       transmission: fully read the body's stream BEFORE this point — a stage of this machine that acquires a
       reader and reads to the end, the way body.c's readers do, driven as a FLOW because each read answers a
       promise — and hand the park the bytes it produced.
       IT IS ASKED OF THE ARM AND NO LONGER OF `bytes == NULL`, which was true of an UNKNOWN body too — so the
       commonest POST a bundle writes aborted here under a message about a stream it does not have. */
    DCHECK(body_kind != BODY_STREAM,
           "fetch() reached the host edge with a STREAM-BACKED request body: Fetch §5.2's ReadableStream arm leaves "
           "the bytes in the stream and this edge takes bytes. Build the full read as a stage of this machine "
           "(acquire a reader, read to the end, accumulate) and park with those bytes");
    /* WHAT THIS REQUEST IS EVIDENCE OF, READ ONCE FOR THE WHOLE ACT. The outer endpoint below and the
       sub-requests its body names are the same `fetch()` call being composed by the same running code, so
       they are one act and take one answer — asking the flow twice would let two records of one act disagree
       if the path forked between the two reads. §scheduler's "an operation takes its inputs with it", read at
       the smallest scale there is. */
    prov = engine_prov_of_running_path();
    driven = engine_driven_of_running_path();
    header_pairs_state(ctx, s->hdrs, &hl);
    {
        /* The surface's own header shape, built from the list — two fields either way, so this is a projection
           and not a second representation. The solver must not learn what a HeaderList is. */
        EndpointHeader *eh = NULL;
        int i;
        /* AND THE BODY, WHICH IS HALF OF WHAT A POST IS. The type that governs the read is the one the request
           will SEND, and Fetch §5.4 "Request class" step 37.4 says which that is: the extracted mime is
           appended only "if type is non-null and this's headers's header list does not contain `Content-Type`".
           So the header list wins here for the same reason it wins above. */
        EndpointBody eb;
        const EndpointBody *ebp = NULL;
        /* WHICH BYTES OF THE PAYLOAD THE PAGE DID NOT DETERMINE, projected out of the body state for the
           reason the header list is projected above: the solver must not learn what a BodyState is. The same
           projection stands at core/frame/navigator_beacon.c, which is the other producer whose body state is
           still alive at its record call; there is no third, because XHR's slot holds a STRING by the time it
           records (see the residual there). */
        EndpointBodySpan *espan = NULL;
        int nespan = 0;
        char *body_ct = NULL;
        const char *ext_mime = NULL;   /* step 37.4's extracted type, used only where the list names none */
        if (hl.n) {
            eh = js_malloc(ctx, sizeof(*eh) * (size_t)hl.n);
            if (!eh) { header_list_free(&hl); return -1; }
            for (i = 0; i < hl.n; i++) {
                eh[i].name = hl.e[i].name;
                eh[i].value = hl.e[i].value;
                eh[i].root = hl.e[i].root;
            }
        }
        /* BOTH ARMS THAT HAVE SOMETHING TO SAY. A BODY_SHAPE contributes its display form, which is what a
           reviewer replays a derived POST with and what a sniffer can never produce — CLAUDE.md
           §What-the-tool-produces' "what the bundle CAN do but didn't". Recording nothing for it, which is
           what testing `s->body.bytes` did, reported the POST as BODYLESS.
           THE SURFACE IS TOLD WHICH OF THE TWO IT HAS, which it could not be asked before: EndpointBody now
           carries a `kind` and this line states it from the arm body_state_content just answered. The
           residual that stood here is retired by that, and what it was RIGHT about is worth keeping — a
           display shape did arrive at the surface looking like a payload, and the surface base64'd it into a
           record promising a reviewer those were the bytes the request sent.
           IT ASKED FOR ONE CONSEQUENCE THIS DIFF DELIBERATELY DID NOT TAKE, recorded here because the next
           reader would otherwise build it. The clause said a shape body should state that its FIELDS are
           unknown INSTEAD OF being parsed. Parsing it is in fact how the fields of most unknown-bearing
           bodies are learned at all: a page that composes its payload by joining text carries every operand's
           display form into the result, so `'{"id":"' + id + '"}'` reaches the surface spelling
           `{"id":"{state}.id"}` and the JSON arm names `id` with the hole as its value — which is exactly the
           report this tool exists to produce. Refusing the parse would have thrown that away to close a case
           the shape grammar makes unreachable: an ATOMIC shape is a brace-wrapped source path, which is not a
           JSON text, and the one that does parse (`{}`) yields no fields. So the parse stays and only the
           REPLAYABLE-BYTES claim is refused, which is where the fabrication actually was. */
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
            /* The arm the line above already took, carried instead of dropped — BODY_SHAPE's bytes are the
               display spelling of an unknown and must never be published as what the request sends.
               A SPANNED BODY IS REFUSED THE SAME CLAIM FOR A SECOND REASON AND UNDER ITS OWN NAME: some of
               these bytes are an unknown's EXAMPLE and some are a byte nobody wrote, because §10.4.5.18 skips
               the block write entirely for an unknown carrying no example rather than inventing one. So the
               request does not send exactly these bytes and no record of it may say that it does.
               IT STOOD AS EPB_SHAPE AND THAT WAS THE REFUSAL WITHOUT THE STATEMENT, which solver/endpoint.c's
               own shape arm names as the trap it fell into once: a shape is a C string naming WHICH SOURCE
               composes a body, and these are BYTES with a per-range provenance already on `params`, so
               grading them as a shape recorded neither — the surface's `body_named` test then dropped them
               entirely. EPB_EXAMPLE is that refusal with the fact kept.
               BODY_SHAPE STILL WINS THE TEST, and that ordering is the assertion rather than a tie-break: a
               shape body has no data block for a span to name an offset into (core/fetch/body.c captures
               spans only on the BufferSource arm), so the two are disjoint and the surface's mint DCHECKs the
               pairing — a shape arriving with spans fires there instead of quietly becoming an example. */
            eb.kind = body_kind == BODY_SHAPE ? EPB_SHAPE : (nespan > 0 ? EPB_EXAMPLE : EPB_SENT);
            /* The unknown a shape body spells, whose root the surface marks the request by (body.h's `unknown`). */
            eb.root = body_kind == BODY_SHAPE ? concolic_root_c(s->body.unknown) : NULL;
            ebp = &eb;
        }
        /* AND THE SECOND HALF OF THE ASK, ON THE LINE BEFORE THE DOOR. It counts OFFERS and never records —
           the surface's own gate may still suppress this one, and telling those two apart is what the census
           this pair feeds exists for. Asserted rather than assumed to happen once: a second offer from one
           state would double this edge's share of the surface's asks, and it would do it silently, because
           the door below would record the same address twice and merge it. */
        DCHECK(!s->offered,
               "a fetch state reached §5.6 step 12 twice — this stage does not park, so a second arrival is a "
               "re-entry the machine's own stage assert did not refuse, and the edge census would count one "
               "construction as two offers while the surface merged the second address into the first");
        s->offered = 1;
        endpoint_fetch_edge_offered();
        /* THE METHOD'S BYTES, BORROWED FOR THE ONE CALL — the surface identifies an endpoint by (method, url)
           and takes a `const char *`, and the record carries a value. It is taken and given back HERE rather
           than hoisted beside the host seam's four, because this is a different edge with a different
           lifetime: `endpoint_record` is done with the bytes when it returns, where `FetchRequest` holds its
           pointers across `fetch_owe`. */
        {
            /* An unknown method is identified by its display shape, as XHR's is (concolic_name_cstr). */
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
    /* AND THE SUB-REQUESTS THE BODY ITSELF NAMES. A batch API takes N calls in ONE request — `POST /batch`
       whose `multipart/mixed` body holds `GET /v1/animals/pony HTTP/1.1`, `POST /v1/farms HTTP/1.1`, … — and
       those N addresses were composed by the page's own code, so each is evidence about the app exactly as
       the request carrying them is. The line above recorded exactly one of them and the other N were discarded.
       AND AT THE OUTER REQUEST'S OWN GRADE, handed down rather than re-read: a sub-request is written inside
       a body this same running code composed, so it is evidence of exactly what the request carrying it is
       evidence of. */
    /* BODY_BYTES ONLY, AND THAT IS A STATEMENT RATHER THAN A GUARD. A batch parse reads addresses OUT of a
       body; run over a DISPLAY SHAPE it would read them out of a spelling of a hole and record sub-requests
       the page never composed — the fabrication CLAUDE.md §@H forbids, arriving one layer in. An unknown body
       genuinely names no sub-requests THIS RUN KNOWS OF, which is what passing none says. */
    multipart_batch_learn(rctx, &hl, s->body_mime,
                          body_kind == BODY_BYTES ? body_bytes : NULL,
                          body_kind == BODY_BYTES ? body_bytes_len : 0, prov, driven);
    /* Fetch §5.6 "Fetch methods" STEP 12's "fetch given request", and steps 1 and 13's promise: the endpoint the flow parks on. */
    /* The park takes the body's bytes with their class beside it (fetch_body_class_of): a body with no example
       goes as its shape, listed and judged, and the trusted zone never sends it. */
    /* §5.4 step 30's requestObject signal: a dependent signal over init["signal"], made in this's relevant
       realm, so the abort steps run after init["signal"]'s own `abort` listeners (DOM §3.2 "signal abort" runs a
       dependent's abort steps after its source's). Its flag test cannot fork here: step 4 above asked this same
       operand, and the flow's decision for it stands. */
    {
        JSValue isig = idl_dict_get(ctx, init, "signal");
        JSValue rsig = JS_UNDEFINED;
        /* A body built out of unknown input is sent as its example where the flow holds one: the example is
           the body the page computes from what this session observed, read at the park, so an arm that
           contradicted it since the extraction grounds nothing. The surface above keeps the shape.
           Named residual. Not covered: an example that is `undefined` or `null`, whose world sends §5.2's null
           body without the string arm's Content-Type. Next diff: the park states that world's request (no body,
           the header list without the extracted type) as grounded. Absence shows as a POST of a field the page
           reads as absent listed with the body class `unknown` and never sent. */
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

/* THE STAGE THIS STATE IS STANDING AT, MIRRORED ONTO THE STATE SO THE TEARDOWN CAN READ IT. `release` is
 * handed the body state and nothing else — idl_args.c calls it with `idl_body_state(m, st)` — so `hdr->stage`
 * is not in its hand, and the edge census's whole content is WHICH STAGE a construction died at.
 *
 * IT IS A WRAPPER AND NOT A LINE AT THE TOP OF THE BODY, AND THE DIFFERENCE IS THE WHOLE POINT. This machine's
 * stages FALL THROUGH: one entry at FETCH_URL can run §5.4's construction end to end and leave standing at
 * FETCH_CALL, so a mirror taken on the way IN records the stage a state was ENTERED at, which for every state
 * that dies after its first entry is the wrong answer — and wrong in the direction that piles the whole
 * population onto the first row. Taken on the way OUT it is right on both edges a state can leave by: the body
 * sets `hdr->stage` to the stage it will resume at before returning a park, and a body that THREW leaves it at
 * the stage the throw came from.
 *
 * IT IS ALSO WHY THERE IS NO MIRROR AT THE FIVE `hdr->stage =` ASSIGNMENTS INSIDE. Writing it at each of them
 * is the same fact in five places, with an obligation at every stage a later diff adds and nothing to catch
 * the one that is missed — which is the second-list shape idl_args.h's own `visit` contract exists to end, one
 * field over. There is one write, it cannot be forgotten, and it costs one call per step. */
static int js_fetch_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                         JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    int r = js_fetch_step_1(ctx, hdr, st, argc, argv, cb_result, presult, out_cb, out_argc);

    ((JSFetchState *)st)->stage_at = hdr->stage;
    return r;
}

/* This machine forks at every stage because everything it owns is declared: a step state is byte-copied at a
   deep fork and the declared slots are taken a second time through `visit`, so an undeclared heap pointer
   would be held by two arms and freed twice. §2.2.5's request record is nine values (request_record_visit),
   §5.2's extracted body is body_state_visit's list, and §5.4's header list is a value. A zeroed state's
   JSValue is the integer 0 and not JS_UNDEFINED, so no stage asks a slot whether it is filled; `captured`
   answers. */
static const IdlStepDecl js_fetch_decl = {
    js_fetch_step, sizeof(JSFetchState), js_fetch_visit, js_fetch_release,
    "Fetch §5.6 Fetch methods' fetch(input, init), performing §5.4 new Request(input, init) inline",
    js_fetch_steps,
    /* `catches_abrupt` = 0: this member PROPAGATES — a throwing header value or body `toString` is the page's
       to see at the call it wrote, and the epilogue re-raises it. */
    0
};


/* Fetch §5.6 "Fetch methods"' member, on the object Web IDL §3.7.3 puts it on, in every realm. It is declared on
   `partial interface mixin WindowOrWorkerGlobalScope`, so HTML §8.2's two includes make it a `Window` member (the
   global) and a `WorkerGlobalScope` member (`WorkerGlobalScope.prototype`); idl_global_member_target asks that
   conditional of browser/idl_exposure.h. Installed through the declaration, so `length` and the argument
   conversion are Web IDL §3.7.7 Operations' own. */
static void fetch_install_realm(JSContext *ctx)
{
    JSValue global = JS_GetGlobalObject(ctx), target;

    DCHECK(g_fetch_stepid >= 0, "fetch was installed into a realm before fetch_init declared it");
    target = idl_global_member_target(ctx, global, "fetch");
    idl_install_method(ctx, target, "fetch", g_fetch_stepid);
    JS_FreeValue(ctx, target);
    JS_FreeValue(ctx, global);
}

/* §5.1, §5.5 and §5.4's agent-wide declarations, made at agent init so their per-realm prototypes are in
   core/realm.h's list before the agent's first realm runs it, and §5.6's per-realm `fetch`. */
void fetch_init(JSContext *ctx)
{
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(g_fetch_rt == NULL || g_fetch_rt == rt,
           "fetch was declared into a second runtime — its step ids belong to the first, and one WASM "
           "instance is one document");
    /* A crash, not an early return: fetch has one declaration site (core/platform.c's row), so a second entry is
       a release that forgot its latch (core/agent_state.h). */
    DCHECK(g_fetch_stepid < 0, "fetch_init ran twice — §5's machines are declared once per AGENT");
    /* THIS MACHINE'S STAGE TABLE, HANDED TO THE @H SURFACE'S EDGE CENSUS. It is `js_fetch_steps[]` itself and
       never a copy — a table of literals with static storage, so the surface may key rows on it for the life
       of the session and a stage added to FETCH_STAGES adds a row there with no edit at all.
       `IDL_STEP_FIRST` IS PASSED RATHER THAN ASSUMED BY THE READER, because a member's stages are numbered
       from it and which constant that is belongs to idl_args.h: the census keys `steps[stage - first]`, so the
       base is the machine's to state and a copy of the number on the other side would be wrong the day the
       prologue grows a stage.
       AND THE NAME A PROGRAM SPELLS TO REACH THIS MACHINE AT ALL, which is this component's fact and not the
       census's: it is the same literal `idl_install_method` installs this member under below, and the surface
       keys its compile report on it so that a document whose bundle spells `fetch` and whose call rows read
       zero is a FINDING there rather than a zero indistinguishable from a bundle that spells none. Two literals
       in one file rather than one because the install is a §5.6 step and the declaration is a census's; a
       reader who changes one changes both, and they are ninety lines apart in the same function. */
    endpoint_fetch_edge_declare("fetch", js_fetch_steps, IDL_STEP_FIRST);
    g_fetch_rt = rt;
    /* The reply's delivery, declared once for the runtime — every parked fetch mints a CLOSURE over this
       one definition rather than a definition per request. */
    g_deliver_stepid = JS_RegisterStepDef(rt, &js_fetch_deliver_def);
    g_abort_stepid = JS_RegisterStepDef(rt, &js_fetch_abort_def);
    g_body_stepid = JS_RegisterStepDef(rt, &js_fetch_body_def);
    /* §5.4's BODY IS A STREAM — `.body` answers one, and "clone a body" tees one — so §4 is not an
       optional neighbour of this component, it is a dependency. Each host installing it separately meant
       the dependency held only where a host had remembered: test_forced's fixture reached `res.clone()`
       with §4's class ids never minted and aborted at the DCHECK that says so. */
    readable_stream_init(ctx);
    response_init(ctx);
    headers_init(ctx);
    request_init(ctx);
    /* Fetch §5.6 "Fetch methods"' `[NewObject] Promise<Response> fetch(RequestInfo input, optional RequestInit init = {})`, AS
       ITS IDL — and the dictionary is §5.4's OWN TABLE, borrowed from the component that declares it rather
       than restated here. That is the whole of the fix: a second hand-written member list is exactly how
       thirteen of `RequestInit`'s seventeen members went missing from this entry point and not the other, and
       a list this file could not see growing is a list this file would have gone on being wrong about.
       `input` is IDL_ANY because `RequestInfo = Request or USVString` is a UNION whose arm decides which of
       §5.4 steps 5 and 6 runs, and the brand test for that arm is `request_is` at the FETCH_URL stage —
       Web IDL §3.2's union resolution, asked where the two arms differ rather than at the conversion. */
    {
        int nmembers = 0;
        const IdlDictMember *members = request_init_members(&nmembers);
        static const IdlArgType FETCH_ARGS[2] = { IDL_ANY, IDL_DICT };

        g_fetch_stepid = idl_method_id_step(ctx, FETCH_ARGS, 2, members, nmembers, &js_fetch_decl, 0);
        idl_optional_from(1);      /* Fetch §5.6 "Fetch methods": `optional RequestInit init = {}` */
        idl_iface_brand(abort_signal_class());   /* RequestInit's one interface-typed member */
        idl_returns_promise();     /* §3.7.7: every throw above becomes the rejection §5.6 step 2 states */
    }
    agent_state_id("fetch", &g_fetch_stepid, "Fetch §5.6 Fetch methods' machine, and the declaration latch");
    agent_state_id("fetch", &g_deliver_stepid, "the reply-delivery machine every parked fetch closes over");
    agent_state_ptr("fetch", &g_fetch_rt, "the runtime §5.6's step definitions are registered in");
    /* After `worker_global_scope` in core/platform.c's list: the install below reads §3.7.3's object that
       component builds, and per-realm intrinsics run in declaration order. */
    realm_declare_intrinsic(fetch_install_realm);
}

/* The agent-wide handles fetch_init set, given back; core/agent_state.h asserts each at the end of the release
   column. The components fetch_init declares (§4's ReadableStream, §5's Response, Headers and Request) have
   their own releases, which the host teardowns call. */
void fetch_free(JSRuntime *rt)
{
    (void)rt;
    g_fetch_stepid = -1;
    g_deliver_stepid = -1;
    g_abort_stepid = -1;
    g_body_stepid = -1;
    g_fetch_rt = NULL;
    reply_source_free();   /* the reply rows Response and XMLHttpRequest declared (core/fetch/reply_source.h) */
}

