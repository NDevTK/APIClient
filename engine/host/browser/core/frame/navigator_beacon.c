/* BEACON §2.1 "sendBeacon() Method" and §3 "Processing Model" — Blink modules/beacon.
 *
 * WHY THIS MEMBER IS NOT A FIDELITY FOOTNOTE. `sendBeacon(url, data)` IS a request: a URL the page composed
 * and a body the page composed, POSTed. Analytics, telemetry, error reporters and session-end reporting reach
 * their collector through this member and through nothing else, so an engine without it loses the endpoint
 * TWICE — the address is never recorded, and the call throws `TypeError: navigator.sendBeacon is not a
 * function`, which aborts the flow at that line and takes everything after it with it.
 *
 * The request is fetched as every other request is: §3 step 7 builds it and parks it on the running flow
 * (engine_pending_resource_url), and the trusted zone decides whether it leaves, as it decides a fetch()'s. The
 * engine holds no method predicate: §3 writes `POST` as a constant, and egress is one rule over the request's
 * signals in that zone, never a per-door choice here.
 *
 * THE BOOLEAN IS COMPUTED, NEVER A CONSTANT, and it splits exactly where the knowledge does. §3 step 6.2
 * refuses a payload that exceeds the keepalive quota, which Fetch §4.6 "HTTP-network-or-cache fetch" states as
 * `contentLength + inflightKeepaliveBytes > 64 kibibytes`. `inflightKeepaliveBytes` is a sum over the fetch
 * group's in-flight keepalive requests — network timing this engine does not model — so:
 *
 *   - a body LARGER than the quota answers a CONCRETE `false`. The sum is never smaller than contentLength, so
 *     every world agrees and there is no other arm for a branch to reach;
 *   - anything else answers a CONCOLIC boolean whose example is `true` (what an idle fetch group returns), and
 *     BOTH arms are then reachable. That is not pedantry: `if (!navigator.sendBeacon(u, d)) fetchFallback(u, d)`
 *     is the standard shape in the wild, and the fallback usually names a SECOND endpoint. Collapsing the
 *     return to a bare `true` deletes that arm and the endpoint behind it.
 *
 * WHAT §3 STEP 6.2 ALSO MEANS IS THAT AN OVER-QUOTA BEACON RECORDS NOTHING. The step terminates the algorithm
 * before step 7 builds a request at all, so there is no request to record — recording one would put a request
 * on the @H surface that no user agent ever creates. The `false` it returns is what carries the information
 * forward: the page's own fallback runs, and the surface learns whatever THAT sends.
 *
 * corsMode (steps 5 and 6.3.1-6.3.2) is the mode of step 7's request, and step 6.3.3's Content-Type is a header
 * of both that request and the @H record. */
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/fetch/body.h"
#include "core/fetch/fetch.h"
#include "core/frame/navigator.h"
#include "core/frame/navigator_beacon.h"
#include "core/idl_args.h"
#include "core/agent_state.h"
#include "core/url/url.h"
#include "solver/concolic.h"
#include "core/idl_lang_types.h"
#include "solver/endpoint.h"
#include "solver/engine.h"     /* the ONE composition of what a request this running code builds is evidence of */
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* Fetch §4.6 "HTTP-network-or-cache fetch": "If the sum of contentLength and inflightKeepaliveBytes is greater
   than 64 kibibytes, then return a network error." Beacon §3 step 6.2 is that same limit reported as a `false`
   rather than as a network error, which is why the number lives here once and is compared with `>`. */
#define BEACON_KEEPALIVE_QUOTA_BYTES (64 * 1024)

static int g_id_send_beacon = -1;

/* WEB IDL §3.7.7 "Operations"' BRAND CHECK — "If jsValue does not implement the interface target, throw a
   TypeError" — asked of the component that owns the class. A page tells a TypeError apart
   from `undefined` — a feature detector reads the throw as "this is a real interface" — so it is a real throw
   and never an assert. */
static bool beacon_brand(JSContext *ctx, JSValueConst this_val)
{
    if (navigator_is(this_val)) return true;
    JS_ThrowTypeError(ctx, "sendBeacon was reached on something that is not a Navigator");
    return false;
}

/* §2.1.4's RETURN VALUE for a request the algorithm did reach step 7 with. See the file comment for why this
   is a concolic rather than a constant, and for the one case that is concrete instead.
   `url_text` is the address this beacon names — its serialized URL, or an unknown URL's display shape. It is
   part of the value's IDENTITY because two beacons to two collectors ask two independent questions, and an
   identity shared between them would let a flow that pinned one DECIDE the other and prune an arm nothing
   contradicts (solver/concolic.h). It is composed out of the ADDRESS rather than out of a call counter for the
   reason §the-scheduler gives for a drive's name: an ordinal is session-local, so a resumed flow would ask a
   different question at the first branch and discard every arm it had recorded. */
static JSValue beacon_queue_result(JSContext *ctx, const char *url_text)
{
    char *name, *hole;
    JSValue v;
    int n;

    DCHECK(url_text != NULL, "the beacon queue result was named against no address — every path that reaches "
                             "step 7 has either a serialized URL or an unknown URL's display shape");
    n = snprintf(NULL, 0, "navigator.sendBeacon(%s)", url_text);
    CHECK(n > 0, "beacon: measuring the queue result's source name failed");
    name = lexbor_malloc((size_t)n + 1);
    CHECK(name, "beacon: OOM naming the queue result's source");
    snprintf(name, (size_t)n + 1, "navigator.sendBeacon(%s)", url_text);
    /* THE SHAPE IS THAT NAME IN BRACES — concolic_new's rule, and it is spelled here rather than folded into
       the format above because the two halves are different facts. `url_text` may itself be an unknown URL's
       display shape, so the shape can nest (`{navigator.sendBeacon({location.hash})}`); a path param's name
       strips every brace (solver/endpoint.c's path_param_name), so the nesting composes to one stable name. */
    n = snprintf(NULL, 0, "{%s}", name);
    CHECK(n > 0, "beacon: measuring the queue result's display shape failed");
    hole = lexbor_malloc((size_t)n + 1);
    CHECK(hole, "beacon: OOM naming the queue result's hole");
    snprintf(hole, (size_t)n + 1, "{%s}", name);
    /* THE SEAM, not concolic_new: a host that is not exploring (the conformance runner installs the value
       semantics and NOT the source overlay) gets the plain boolean back, which is what a spec test reads. */
    v = concolic_source_wrap(ctx, hole, name, idl_member_types("Navigator", "sendBeacon"), JS_TRUE);
    free(name);
    free(hole);
    return v;
}

/* Fetch §2.2.5's processResponse of §3 step 7's fetch: the Beacon standard states none, so the reply is taken and
   nothing is done with it. */
static JSValue beacon_response(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv)
{
    (void)ctx; (void)this_val; (void)argc; (void)argv;
    return JS_UNDEFINED;
}

/* §3 step 7: "Let req be a new request" with method `POST`, url parsedUrl, header list headerList, credentials
   mode `include`, body transmittedData and mode corsMode, then "Fetch req", parked on the running flow with the
   request's client `env` (this's relevant settings object). `url_arg` is the page's url argument, `url_owned`
   step 3's serialization of a concrete one; `b` is step 6's extraction (b->has false for a null `data`), and
   `mime` its content type or NULL. */
static void beacon_fetch(JSContext *ctx, JSContext *env, JSValueConst url_arg, const char *url_owned,
                         const BodyState *b, const char *mime)
{
    FetchRequest req = { 0 };
    HeaderList hl = { 0 };
    FetchAddressClass address = FETCH_ADDRESS_CONCRETE;
    char *ex_url = NULL, *ground = NULL;
    size_t ground_len = 0;
    FetchMode mode = FETCH_MODE_NO_CORS;    /* step 5 */
    JSValue deliver;

    if (concolic_is(url_arg)) {
        /* Step 3 over the example where the run holds a string one, else over the display shape, as EventSource's
           constructor parses its unknown url: the example's world reaches step 7 only when it parses to an
           http(s) URL and sends there, and every other world parks the unknown, which the park declines. */
        JSValue ex = concolic_example(ctx, url_arg);
        const char *t = JS_IsString(ex) ? JS_ToCString(ctx, ex) : NULL;
        const char *shape = concolic_shape_c(url_arg);
        UrlRecord rec;
        bool http = false;

        DCHECK(shape != NULL, "an unknown beacon address reached step 7 with no display shape");
        url_record_init(&rec);
        if (t && fetch_parse_url(env, &rec, t, strlen(t))) {
            http = rec.scheme && (!strcmp(rec.scheme, "http") || !strcmp(rec.scheme, "https"));
            if (!http) url_record_free(&rec);
        }
        if (t) JS_FreeCString(ctx, t);
        JS_FreeValue(ctx, ex);
        address = http ? FETCH_ADDRESS_EXAMPLE : FETCH_ADDRESS_UNKNOWN;
        if (!http) url_record_init(&rec);
        if (!http && !fetch_parse_url(env, &rec, shape, strlen(shape))) {
            DFAIL("an unknown beacon address's display shape does not resolve against the API base URL (an opaque "
                  "base), so step 7 has no request to park; build the park of an unknown address from its unknown "
                  "URL record (fetch_request_current_url_unknown)");
            return;
        }
        ex_url = url_serialize(&rec, /*exclude_fragment*/ false);
        url_record_free(&rec);
        CHECK(ex_url != NULL, "beacon: OOM serializing step 3's parse of an unknown address");
    } else {
        DCHECK(url_owned != NULL, "a concrete beacon address reached step 7 without step 3's serialization");
    }
    if (b->has) {
        const char *bytes = NULL;
        size_t len = 0;
        BodyContent kind = body_state_content(b, &bytes, &len);

        /* Step 6.3: a content type makes the request `cors` unless (Content-Type, it) is CORS-safelisted. */
        if (mime) {
            if (!header_cors_safelisted("content-type", mime)) mode = FETCH_MODE_CORS;
            header_list_append(&hl, "Content-Type", mime);
        }
        if (kind == BODY_SHAPE) ground = body_state_example_bytes(ctx, b, &ground_len);
        req.body = ground ? ground : bytes;
        req.body_len = ground ? ground_len : len;
        req.body_class = fetch_body_class_of(b, ground != NULL);
    } else {
        req.body_class = FETCH_BODY_NONE;
    }
    req.method = "POST";
    req.url = address == FETCH_ADDRESS_CONCRETE ? url_owned : ex_url;
    req.destination = "";
    req.headers = &hl;
    req.metadata = csp_request_metadata_unstated();
    req.credentials = FETCH_CREDENTIALS_INCLUDE;
    req.mode = mode;
    req.referrer = "client";
    req.referrer_policy = "";
    req.address = address;
    req.address_value = address == FETCH_ADDRESS_UNKNOWN ? url_arg : JS_UNDEFINED;
    req.address_url = JS_UNDEFINED;
    req.method_class = FETCH_METHOD_CONCRETE;
    deliver = JS_NewCFunction(env, beacon_response, "beacon", 1);
    CHECK(!JS_IsException(deliver), "beacon: OOM allocating step 7's processResponse");
    fetch_main_report_csp(env, req.url, req.destination, req.metadata);
    engine_pending_resource_url(env, deliver, &req);
    JS_FreeValue(env, deliver);
    header_list_free(&hl);
    js_free(ctx, ground);
    free(ex_url);
}

/* BEACON §3 "Processing Model". */
static JSValue js_nav_send_beacon(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                  int magic)
{
    JSValueConst url_arg, data;
    /* §3 step 4: "Let headerList be an empty list." At most one entry ever reaches it — step 6.3.3's
       Content-Type — because §1 states the method takes no custom request headers. */
    EndpointHeader hdrs[1];
    int nhdrs = 0;
    EndpointBody eb = { NULL, NULL, 0 };
    const EndpointBody *ebp = NULL;
    /* WHICH BYTES OF THE PAYLOAD THE PAGE DID NOT DETERMINE, projected out of the body state for the reason
       the header above is projected: the solver must not learn what a BodyState is. The same projection
       stands at core/fetch/fetch.c's host edge, which is the other producer whose body state is still alive
       at its record call. `nespan` stays 0 through every early return, which is the true statement for a beacon
       that never reached step 6 at all. */
    EndpointBodySpan *espan = NULL;
    int nespan = 0;
    BodyState b = { 0 };
    char *mime = NULL;
    /* The address as the @H surface must see it: the JSValue endpoint_record reads (a concolic passes through
       as itself so its shape is preserved), and the TEXT the queue result is named against. */
    JSValueConst url_value;
    JSValue url_str = JS_UNDEFINED;
    const char *url_c = NULL;      /* JS_ToCString'd, freed with JS_FreeCString */
    char *url_owned = NULL;        /* url_serialize'd, freed with free */
    const char *url_text;
    JSValue ret = JS_UNDEFINED;
    JSContext *env;

    (void)magic;
    if (!beacon_brand(ctx, this_val)) return JS_EXCEPTION;
    /* "THIS's RELEVANT SETTINGS OBJECT", ANSWERED RATHER THAN ASSERTED ABOUT. §3 "Processing Model" opens
       "Set base to this's relevant settings object's API base URL" and "Set origin to this's relevant settings
       object's origin", and step 7's request carries `client` = "this's relevant settings object" — so the
       environment those read is the RECEIVER'S, and `ctx` is whichever realm's Navigator.prototype the call
       went through (`js_call_c_function` sets `ctx = p->u.cfunc.realm`). The two coincide for every ordinary
       `navigator.sendBeacon`.
       WHAT STOOD HERE WAS A DCHECK THAT THEY COINCIDED, and a receiver is PAGE-SUPPLIED INPUT, which a DCHECK
       may never stand on: `Object.getOwnPropertyDescriptor(Navigator.prototype, "sendBeacon")` is not even
       needed — `Navigator.prototype.sendBeacon.call(otherFrame.navigator, "/x")` is one line and ended the
       process. Web IDL §3.7.7 asks the BRAND and nothing beside it, and `beacon_brand` answers that above.
       ITS CITATION IS CORRECTED RATHER THAN DROPPED: it said "§3's sendBeacon", and §3 is "Processing Model"
       while the METHOD is §2.1 "sendBeacon() Method" — §3 defines its steps and does not declare it.
       `ctx` IS STILL THE RIGHT ARGUMENT FOR EVERYTHING ELSE in this member, which is the split the deleted
       assert was hiding: the coercions, the throws, the strings and the returned value are the CALL's, and only
       the environment reads below are THIS's. */
    env = navigator_environment(this_val);

    DCHECK(argc >= 2, "§2.1's sendBeacon was called with fewer positions than its declaration lists — the args "
                      "machine converts a declared optional position with a default (`data = null`) even when "
                      "the page stopped short of it, so both are always present");
    url_arg = argv[0];
    data    = argv[1];

    /* ---- §3 step 3: parse the URL, and refuse a scheme the beacon cannot use ------------------------------ */
    if (concolic_is(url_arg)) {
        /* AN UNKNOWN ADDRESS IS NOT REFUSED. §3 step 3's throw is decided by the parse and by the scheme, and
           neither is known for a URL built out of unknown external input — the solver's rule for an undecided
           predicate is that uncertainty KEEPS the arm, which is the same answer core/fetch/fetch.c gives §2.9's
           port block and §4.1.2's CSP check over a shape. Refusing on the accident that a display shape's text
           carried no `http` would delete a real endpoint from the surface. */
        const char *shape = concolic_shape_c(url_arg);

        DCHECK(shape != NULL, "a concolic URL reached §3 step 3 with no display shape — the shape is what this "
                              "member records in place of an address it cannot know, so a value that has lost "
                              "it would be recorded as the two characters an unnameable hole prints as");
        url_value = url_arg;
        url_text = shape;
    } else {
        UrlRecord rec;
        bool ok;

        DCHECK(JS_IsString(url_arg), "§2.1 declares `USVString url`, so the declaration has already converted "
                                     "every value that is not unknown external input — a non-string here means "
                                     "the position was declared with the wrong IDL type");
        url_c = JS_ToCString(ctx, url_arg);
        if (!url_c) return JS_EXCEPTION;
        url_record_init(&rec);
        /* THE BASE IS STEP 1's, and fetch_parse_url is the ONE operation in this engine that resolves a URL a
           page wrote against HTML's API base URL — restating it here would be a second answer to one question.
           IT TAKES `env` AND NOT `ctx`: step 1 names "this's relevant settings object's API base URL", and the
           base is what decides which document a relative address resolves against, so a member applied to
           another realm's Navigator would otherwise record an endpoint at an address no document asked for. */
        ok = fetch_parse_url(env, &rec, url_c, strlen(url_c));
        if (ok && (!rec.scheme || (strcmp(rec.scheme, "http") && strcmp(rec.scheme, "https")))) {
            url_record_free(&rec);
            JS_FreeCString(ctx, url_c);
            /* §3 step 3's second half, and it is a THROW rather than a `false`: the two are different answers
               and a page that feature-detects with `try { navigator.sendBeacon("x:") }` reads them apart. */
            return JS_ThrowTypeError(ctx, "sendBeacon requires an http or https URL");
        }
        if (!ok) {
            JS_FreeCString(ctx, url_c);
            return JS_ThrowTypeError(ctx, "sendBeacon could not parse its URL");
        }
        /* The address the surface records is the PARSED one, which is what step 3 produced and what steps 7's
           request carries — a relative reference is an endpoint nothing can replay. */
        url_owned = url_serialize(&rec, /*exclude_fragment*/ false);
        url_record_free(&rec);
        JS_FreeCString(ctx, url_c);
        url_c = NULL;
        CHECK(url_owned, "beacon: OOM serializing §3 step 3's parsed URL");
        url_str = JS_NewString(ctx, url_owned);
        if (JS_IsException(url_str)) { free(url_owned); return JS_EXCEPTION; }
        url_value = url_str;
        url_text = url_owned;
    }

    /* ---- §3 step 6: extract the body ---------------------------------------------------------------------- */
    if (!JS_IsNull(data) && !JS_IsUndefined(data)) {
        const char *bbytes = NULL;
        size_t blen = 0;
        BodyContent bkind;

        /* THE UNION'S RULE IS ASKED ONCE, IN THE UNION. A `concolic_is(data)` pre-check stood here with its
           own shape read and its own `text/plain;charset=UTF-8`, which was §5.2's string arm written a second
           time — the exact duplication core/fetch/body.c's header gives as the reason the extraction exists at
           all, and the reason `new Response(blob)` once carried the thirteen bytes of "[object Blob]". The
           extraction now carries an unknown itself (core/fetch/body.h's `unknown`), so this member asks for a
           body like every other caller and reads what it got. */
        /* §3 step 6.1: "extract data's byte stream WITH THE KEEPALIVE FLAG SET". The flag is §5.2's own
           argument and it is not decorative: the ReadableStream arm throws a TypeError when it is set, so
           `navigator.sendBeacon(u, someStream)` must throw where the page wrote it. */
        if (body_extract(ctx, &b, data, /*keepalive*/ true, &mime) < 0) {
            free(mime);
            body_state_free(JS_GetRuntime(ctx), &b);
            JS_FreeValue(ctx, url_str);
            free(url_owned);
            return JS_EXCEPTION;
        }
        DCHECK(b.has, "§5.2's extraction answered NO BODY for a `data` that is neither null nor undefined "
                      "— every arm of the union produces one, so an absent body here is an arm that was "
                      "taken and produced nothing");
        bkind = body_state_content(&b, &bbytes, &blen);
        DCHECK(bkind != BODY_STREAM,
               "§3 step 6.1 extracted a STREAM-BACKED body with the keepalive flag SET — §5.2's ReadableStream "
               "arm's first step throws a TypeError for exactly that, so this arm is unreachable and reaching "
               "it means the flag did not travel");
        /* §3 step 6.2, which Fetch §4.6 states as the sum against 64 KiB. A body over the quota on its own
           exceeds it in EVERY world (the sum is never smaller than contentLength), so that arm is concrete
           and the algorithm terminates there: step 7 never builds a request, so there is nothing to record.
           IT IS ASKED OF BODY_BYTES AND OF NOTHING ELSE, and that is a POSITIVE STATEMENT rather than a guard:
           an UNKNOWN body's length is unknown, so step 6.2's comparison is UNDECIDED and CLAUDE.md's rule for
           an undecided predicate is that uncertainty KEEPS the arm — the request is derived and recorded. A
           `blen` read off a display shape would be the length of a spelling of a hole, and comparing it here
           would terminate or continue on an accident of how the hole is printed. */
        if (bkind == BODY_BYTES && blen > BEACON_KEEPALIVE_QUOTA_BYTES) {
            free(mime);
            body_state_free(JS_GetRuntime(ctx), &b);
            JS_FreeValue(ctx, url_str);
            free(url_owned);
            return JS_FALSE;
        }
        eb.mime = mime;                    /* NULL for §5.2's arms that carry no type — a BufferSource */
        eb.bytes = bbytes;                 /* the bytes, or an unknown body's DISPLAY SHAPE — body.h */
        eb.len = blen;
        /* WHICH OF THOSE TWO IT IS, STATED RATHER THAN LEFT FOR THE SURFACE TO GUESS. The comment above this
           line already knew, and `bkind` already held it; the answer stopped here and the surface published
           an unknown body's display spelling as bytes the beacon sent. It is the same fact step 6.2 above
           declines to measure a length from, for the same reason. */
        {
            const BodySpan *bs = body_state_spans(&b, &nespan);

            if (nespan > 0) {
                int k;

                espan = lexbor_malloc(sizeof(*espan) * (size_t)nespan);
                CHECK(espan != NULL, "beacon: OOM naming which bytes of a beacon's payload are unknown input");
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
        }
        /* A SPANNED BODY IS REFUSED THE REPLAY CLAIM FOR A SECOND REASON AND UNDER ITS OWN NAME: some of these
           bytes are an unknown's EXAMPLE and some are a byte nobody wrote, because §10.4.5.18
           TypedArraySetElement skips the block write entirely for an unknown carrying no example rather than
           inventing one. So the beacon does not send exactly these bytes and no record of it may say that it
           does — and EPB_EXAMPLE says that while still stating what the payload LOOKS LIKE, where EPB_SHAPE
           said it by recording nothing at all (the surface's `body_named` test drops a shape whose ranges
           `params` already names). BODY_SHAPE still wins the test: a shape body has no data block for a span
           to name an offset into, so the two are disjoint and solver/endpoint.c asserts the pairing. */
        eb.kind = bkind == BODY_SHAPE ? EPB_SHAPE : (nespan > 0 ? EPB_EXAMPLE : EPB_SENT);
        eb.root = bkind == BODY_SHAPE ? concolic_root_c(b.unknown) : NULL;
        ebp = &eb;
        if (mime) {                        /* step 6.3.3, run only "if contentType is not null" */
            hdrs[nhdrs].name = "Content-Type";
            hdrs[nhdrs].value = mime;
            hdrs[nhdrs].root = NULL;   /* §5.2's extracted type, bytes this engine wrote */
            nhdrs++;
        }
    }

    DCHECK(nhdrs <= (int)(sizeof hdrs / sizeof hdrs[0]),
           "§3 built a beacon header list longer than the one entry step 6.3.3 can append — §1 states the "
           "member provides no way to add custom request headers, so a second entry means a step was invented");
    DCHECK(ebp == NULL || ebp->bytes != NULL,
           "§3 step 7 was reached with a body record naming no bytes — a body is bytes WITH a type, and a "
           "record holding one of the two is what solver/endpoint.h refuses to represent");

    /* ---- §3 step 7's request, recorded on the @H surface and fetched. ----------------------------------------
       `ctx` AND NOT `env`, DELIBERATELY: endpoint_record's context is what it reads the URL VALUE with
       (url_display and url_example of the argument beside it) and carries no environment fact of its own, so
       passing `env` here would change nothing and would imply a keying this surface does not have.

       NAMED RESIDUAL — §3's steps 2 and 7 do not separately read the environment. NOT COVERED: step 2's
       "Set origin to this's relevant settings object's origin" and step 7's request `client` = "this's
       relevant settings object" are not modelled as fields of the recorded request at all; only step 1's base
       is answered from THIS, which is what makes the ADDRESS correct. WHAT THE NEXT DIFF BUILDS: an origin
       and a client on the recorded request, taken from `env` at this line, once solver/endpoint.h's record
       carries either — it carries neither today, so there is no field to write and nothing here is narrowing
       a capability that exists. HOW ITS ABSENCE WOULD SHOW: a beacon sent through one document's Navigator on
       another same-origin document's would be recorded with an address resolved against the right base and a
       request whose origin and client name whichever document the surface infers, so two sightings that a
       browser distinguishes by client would be indistinguishable in the emitted @H surface. */
    endpoint_record(ctx, "POST", url_value, nhdrs ? hdrs : NULL, nhdrs, ebp,
                    engine_prov_of_running_path(), engine_driven_of_running_path(), EPD_BEACON, FETCH_CREDENTIALS_UNPLACED);
    beacon_fetch(ctx, env, url_arg, url_owned, &b, mime);

    ret = beacon_queue_result(ctx, url_text);

    free(mime);
    free(espan);
    body_state_free(JS_GetRuntime(ctx), &b);
    JS_FreeValue(ctx, url_str);
    free(url_owned);
    return ret;
}

void navigator_beacon_install(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_id_send_beacon >= 0, "§2.1's member was installed on a realm before navigator_beacon_init "
                                  "declared it — the declaration is per AGENT and the install per REALM");
    /* `boolean sendBeacon(USVString url, optional BodyInit? data = null)`: ONE required argument, so the
       function's `length` is 1. The IDL has no [SecureContext] and Chrome exposes it over http, so it is
       installed unconditionally rather than through the exposure-stating form. */
    idl_install_method(ctx, proto, "sendBeacon", g_id_send_beacon);
}

void navigator_beacon_init(JSContext *ctx)
{
    /* §2.1's IDL, as the declaration: the USVString's §3.2.12 scalar-value conversion and the BodyInit union's
       brand test are the ARGUMENT MACHINE's, so the body below receives values that are already the types the
       spec names — or unknown external input, which crosses every IDL boundary as itself. */
    static const IdlArgType BEACON_ARGS[] = { IDL_USVSTRING, IDL_BODYINIT_NULLABLE };

    DCHECK(g_id_send_beacon < 0, "navigator_beacon_init ran twice — §2.1's member is declared once per AGENT");
    g_id_send_beacon = idl_method_id(ctx, BEACON_ARGS, 2, js_nav_send_beacon, 0);
    /* `optional … data = null` — both halves of it. The position is optional from index 1, and its DEFAULT is
       the IDL's `null` rather than the absence: declared, the machine PLACES a real null and the body reads
       the IDL's value instead of inventing one from a hole. */
    idl_optional_from(1);
    idl_arg_default(1, IDL_DEFAULT_NULL, NULL);
    /* DECLARED UNDER `navigator`, BECAUSE THE NAME IS THE ROW'S AND NOT THE FILE'S — core/agent_state.h.
       core/platform.c's list has no `navigator_beacon` row and must not grow one: §2.1's member is a partial
       interface of §8.10.1's Navigator, so navigator_init is what declares this component and navigator_free
       is what releases it, exactly as it is for Permissions §6 beside it. `navigator` is therefore the row
       whose release column this declaration is the inverse of. Declared under this file's own name it was not
       a smaller check but an ABSENT one — the row pairing can only ask "does anybody release this?" about a
       name a row carries — and it left `navigator` able to report "declared no agent state" in exactly the
       words a component that had declared nothing would use. */
    agent_state_id("navigator", &g_id_send_beacon, "Beacon §2.1's sendBeacon declaration");
}

void navigator_beacon_free(void)
{
    g_id_send_beacon = -1;
}
