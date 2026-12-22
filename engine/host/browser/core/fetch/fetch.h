/* Fetch: the request and the reply record as they cross the host's edge, Main fetch's checks, and §5.6's
   `fetch()`. See fetch.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_FETCH_H
#define ENGINE_HOST_BROWSER_CORE_FETCH_H
#include "quickjs.h"
#include "core/url/url.h"
#include "core/fetch/body.h"
#include "core/fetch/headers.h"
#include "core/frame/policy_container.h"   /* CspRequestMetadata, a part of the request */

/* Declares §5's interfaces for the agent, with their per-realm prototypes, and installs `fetch` in each realm. */
void fetch_init(JSContext *ctx);
/* Resets the agent's declarations. */
void fetch_free(JSRuntime *rt);

/* The request, as a component hands it to the host. The strings are borrowed: a park copies them. Start from
   `{0}`, since the zero of each field that a producer must state is refused where the request is owed. */

/* The destination is the string that Fetch §2.2.5 Requests enumerates. CSP reads a directive off it, and the
   trusted zone whether the reply will run as a program. */

/* Fetch §2.2.5's credentials mode, stated by the algorithm that creates the request. It is a statement about the
   request and no permission: whether cookies go is the trusted zone's decision. The zero is a producer that stated
   nothing, which is refused, because the default `same-origin` is a wrong answer for some of the algorithms. */
typedef enum {
    FETCH_CREDENTIALS_UNPLACED = 0,
    FETCH_CREDENTIALS_OMIT,
    FETCH_CREDENTIALS_SAME_ORIGIN,
    FETCH_CREDENTIALS_INCLUDE,
} FetchCredentialsMode;

/* The mode's one wire spelling. Fatal on the zero, in release too, since the zone decides from it whether
   cookies go. */
const char *fetch_credentials_token(FetchCredentialsMode m);

/* The inverse, for §5.4's record, which holds the member's string. Web IDL has already refused any other word,
   so one here is this engine's error, and fatal. */
FetchCredentialsMode fetch_credentials_of_token(const char *token);

/* Fetch §2.2.5's mode. The integrity policy's check reads it, and the trusted zone, which runs §4.1's response
   tainting and §4.10's CORS check from it. Two requests that differ in mode are two requests there. The zero is
   refused, because a wrong mode fails silently: a script with integrity metadata is refused, or a reply is read
   that the page could not read. */
typedef enum {
    FETCH_MODE_UNPLACED = 0,
    FETCH_MODE_SAME_ORIGIN,
    FETCH_MODE_CORS,
    FETCH_MODE_NO_CORS,
    FETCH_MODE_NAVIGATE,
    FETCH_MODE_WEBSOCKET,
    FETCH_MODE_WEBTRANSPORT,
} FetchMode;

/* The mode's words in both directions, fatal as the credentials mode's are. */
FetchMode fetch_mode_of_token(const char *token);
const char *fetch_mode_token(FetchMode m);

bool fetch_is_referrer_policy(const char *p);
/* The static spelling of a Referrer Policy §3 referrer policy, the empty string included, or NULL for any other
   word. A flow's capture of it restores a live string. */
const char *fetch_referrer_policy_static(const char *p);
/* The initial referrer policy of a policy container (HTML §7.1.7). */
#define FETCH_DEFAULT_REFERRER_POLICY "strict-origin-when-cross-origin"
/* Referrer Policy §8.1 Parse a referrer policy from a Referrer-Policy header: the last policy it names that is
   known, or "". Owned. */
char *fetch_referrer_policy_of_response(const HeaderList *headers);
/* A request's referrer as the pending line states it: "no-referrer" or a URL, owned. "client" is resolved here
   by Referrer Policy §8.3's `client` arm, since the environment is this engine's. The policy and the stripping
   are the zone's. */
char *fetch_referrer_for_wire(JSContext *ctx, const char *referrer);
/* A request's referrer policy, or the policy container's where it is "" (Fetch §4.1 Main fetch). Borrowed from
   the request or the container. */
const char *fetch_referrer_policy_for_wire(JSContext *ctx, const char *policy);
/* Whether a request's URL is bytes that it may be sent to, stated by the producer, which holds the value. The
   zero is refused.
   - CONCRETE: the page computed the bytes.
   - EXAMPLE: the address holds an unknown, and the bytes are what the page computes from its example.
   - UNKNOWN: there are no bytes, and `url` is the display shape. The engine declines the request before any
     host is asked (solver/engine.c's pending_park_request). */
typedef enum {
    FETCH_ADDRESS_UNPLACED = 0,
    FETCH_ADDRESS_CONCRETE,
    FETCH_ADDRESS_EXAMPLE,
    FETCH_ADDRESS_UNKNOWN,
} FetchAddressClass;
/* The words of the three, fatal on the zero. */
const char *fetch_address_token(FetchAddressClass a);
/* What a request's body is.
   - NONE: a null body.
   - CONCRETE: bytes that the page computed.
   - EXAMPLE: a block whose unknown parts all hold their examples.
   - UNKNOWN: the display shape of an unknown, or a block with a part that has no example. The request is
     listed, and the trusted zone never sends it. */
typedef enum {
    FETCH_BODY_NONE = 0,
    FETCH_BODY_CONCRETE,
    FETCH_BODY_EXAMPLE,
    FETCH_BODY_UNKNOWN,
} FetchBodyClass;
/* The words of the four, fatal on any other value. */
const char *fetch_body_class_token(FetchBodyClass c);
/* The class of the body that §5.2 extracted. `grounded` says that the producer sends an unknown body as its
   example. */

/* Named residual. Not covered: XMLHttpRequest's send(), which grounds nothing (it passes false). Next diff
   builds: that send grounding as fetch()'s park does. Absence shows as: an `xhr.send(JSON.stringify(...))` over
   unknowns with examples listed with the body class `unknown` and never sent. */
FetchBodyClass fetch_body_class_of(const BodyState *b, bool grounded);
/* What a request's method is. The zero is CONCRETE, the class of every producer but fetch(): XMLHttpRequest
   keeps an unknown method from the host. EXAMPLE is the normalized example of an unknown method, and UNKNOWN
   its display shape, with which the engine declines the request (PENDING_DECLINED_UNMETHODED). */
typedef enum {
    FETCH_METHOD_CONCRETE = 0,
    FETCH_METHOD_EXAMPLE,
    FETCH_METHOD_UNKNOWN,
} FetchMethodClass;
/* The words of the three, fatal on any other value. */
const char *fetch_method_class_token(FetchMethodClass c);

typedef struct {
    const char   *method;
    const char   *url;
    const char   *destination;
    const HeaderList *headers;
    const char   *body;
    size_t        body_len;
    CspRequestMetadata metadata;
    /* Required. HTML §2.5.1's create a potential-CORS request, §2.5.4's CORS settings attribute, XMLHttpRequest
       and §5.4 give different answers, `include` against `same-origin` for the same element state, so no
       default is right for all. fetch_owe and solver/engine.c's pending_park_request refuse the zero. */
    FetchCredentialsMode credentials;
    /* §2.2.5's initiator, NULL for none, which is its initial value. Mixed Content §4.1 step 1.5 reads
       "imageset", which core/html/html_image.c states. A literal. */
    const char *initiator;
    /* Required, and stated by the algorithm that creates the request. */
    FetchMode mode;
    /* §2.2.5's referrer: "no-referrer", "client" or a serialized URL. Borrowed. */
    const char *referrer;
    /* A Referrer Policy §3 referrer policy, or "" where the algorithm states none. Borrowed. */
    const char *referrer_policy;
    /* Required. This field and those below come last, so that solver/engine.c's positional initializers leave
       them zero. */
    FetchAddressClass address;
    /* The unknown that `url` is the shape of, read only for FETCH_ADDRESS_UNKNOWN. Borrowed. */
    JSValueConst address_value;
    /* The unknown URL record that a Request's constructor parsed `address_value` into, or JS_UNDEFINED where
       the park parses it. Borrowed. */
    JSValueConst address_url;
    /* FETCH_BODY_NONE exactly where `body` is NULL. */
    FetchBodyClass body_class;
    FetchMethodClass method_class;
    /* `referrer` is the shape of an unknown URL with no example, and the engine declines the request
       (PENDING_DECLINED_UNREFERRED). */
    bool referrer_unknown;
    /* §2.2.5's keepalive: the request may outlive its client, and its body counts against the quota below. */
    bool keepalive;
    /* Fetch §2.2.5's initiator type, for Resource Timing's `initiatorType`: "script", "fetch" and so on, a literal.
       NULL where the creating algorithm states none, and the fetch is then not reported (a WebSocket's). */
    const char *initiator_type;
} FetchRequest;

/* Fetch §4.6 HTTP-network-or-cache fetch's limit on the bodies of keepalive requests in flight. Beacon §3
   reports it as `false`. */
#define FETCH_KEEPALIVE_QUOTA_BYTES (64 * 1024)

/* Fetch §4.1 Main fetch step 7: whether the request is blocked by a bad port, as mixed content, by Content Security
   Policy or by Integrity Policy. Non-zero is blocked. `url` is the request's current URL, serialized, after
   fetch_main_upgrade. One that does not parse is not blocked, being the failure of the algorithm that made the
   request.

   It is a predicate, and is asked twice: by the component that builds the request, and by solver/engine.c's park. */

/* Named residual. Not covered: a caller that asks this of the address before step 6, which nothing detects.
   Next diff builds: the initiator on this signature, and a dev check that Mixed Content §4.1 leaves `url` as it
   is, which holds after a first run because that algorithm is idempotent. Absence shows as: an `<img>` that
   fires `error` where a browser upgrades and loads it. */
int fetch_main_blocked(JSContext *ctx, const char *url, const char *destination,
                      CspRequestMetadata metadata, FetchMode mode);

/* Fetch §4.1 Main fetch steps 5 and 6: Upgrade Insecure Requests' upgrade, then Mixed Content §4.1's. Returns the upgraded address, owned, or
   NULL to leave the request as it is. Call it before fetch_main_blocked, and ask that of the address it
   returned; a second call answers NULL. `initiator` is NULL for none. */

/* Named residual. Not covered: a fetch()'s Response states the upgraded address in `url`, where Chrome 159.0.8154.112
   states the page's own unless the reply was redirected. Next diff builds: the address before step 5 on the pending
   record, given back as the first of the reply's URL list. Absence shows as: `r.url` beginning with `https:` for
   `fetch("http://a/")` under `upgrade-insecure-requests`. */
char *fetch_main_upgrade(JSContext *ctx, const char *url, const char *destination, const char *initiator);

/* Fetch §4.1 Main fetch step 4 (CSP §4.1.1): reports what the document's report-only policies refuse. Called
   once per request, before step 6, by the component that builds it, or by solver/engine.c's park for a program
   load that no component checks. */
void fetch_main_report_csp(JSContext *ctx, const char *url, const char *destination,
                           CspRequestMetadata metadata);

/* Whether the string is a destination of Fetch §2.2.5. The `as` keyword `fetch` is a potential destination
   (§2.2.7) and is none. host/zone/src/egress_policy.rs holds the zone's list of the script-like ones. */
bool fetch_is_destination_type(const char *destination);

/* Whether the destination is script-like (Fetch §2.2.5). `xslt` is not, although it can run script: a caller
   that cares asks for it by name. */
bool fetch_is_script_like(const char *destination);

/* The host's network. `owe` parks the running flow on a request whose reply `deliver` takes, or JS_NULL for a
   network error, and the flow cannot finish before it is called. `cancel` ends a park that `owe` made: the
   running flow stops waiting, and the host ends the transfer once no flow is owed it. */
typedef struct {
    void (*owe)(JSContext *ctx, JSValueConst deliver, JSValueConst value, const FetchRequest *req);
    void (*cancel)(JSContext *ctx, JSValueConst deliver);
} FetchProvider;
void fetch_set_provider(const FetchProvider *p);

/* Owes the host a request, for any component: `deliver` is called with the reply record, or JS_NULL for a
   network error. A scheme that §4.3 Scheme fetch answers itself never reaches the host. */
void fetch_owe(JSContext *ctx, JSValueConst deliver, const FetchRequest *req);
/* Ends the park that fetch_owe made with `deliver`. */
void fetch_cancel(JSContext *ctx, JSValueConst deliver);
/* Whether a parked delivery is §5.6's `fetch()`'s. */

/* Whether running a fetch() delivery runs page code, given whether the reply can be a response (`can_fulfil`) and
   a network error (`can_reject`). It does where the promise has a reaction, where resolving with a Response reads
   a `then` that the page owns, or where a rejection fires `unhandledrejection` at a global that listens for it. A
   call that was aborted runs nothing. Without these nothing holds the Response, so nothing can read its body. */
bool fetch_is_delivery(JSContext *ctx, JSValueConst deliver);
bool fetch_delivery_runs_page_code(JSContext *ctx, JSValueConst deliver, bool can_fulfil, bool can_reject);
/* Whether `deliver` is the closure that feeds a streamed response's body (Fetch §4.7's fetch task), and whether
   its stream still takes pieces. */
bool fetch_is_body_delivery(JSContext *ctx, JSValueConst deliver);
bool fetch_body_delivery_open(JSContext *ctx, JSValueConst deliver);

/* Parses a URL that the page wrote against the document base URL. On failure `rec` is already freed, and the
   caller throws the error its algorithm states. */
bool fetch_parse_url(JSContext *ctx, UrlRecord *rec, const char *url, size_t len);

/* A reply record, as a host builds it.
   - `headers` is NULL for a host that knows none.
   - `url_list` is §2.2.6's URL list, of at least one URL: only the host saw the redirects. A script can observe
     its first and last items.
   - `body` is bytes.
   - `computed_type` is the essence of the host's MIME sniff, "" where neither the server nor the bytes named a
     type. NULL is a host that has not decided, and is fatal.
   - `type` is the filtered response: "basic", "cors" or "opaque". */
JSValue fetch_reply_new(JSContext *ctx, int status, const char *status_text, const HeaderList *headers,
                        const char *body, size_t body_len, const char *const *url_list, int url_list_n,
                        const char *computed_type, const char *type);

/* The reply on the arm that explores the success of a request the zone declined (solver/engine.c's
   flow_decline_fork). Its body is an unknown with no example, sourced at `url`'s reply name
   (core/fetch/reply_source.h). Its type is §4.1's response tainting under `mode`: an opaque reply has no body,
   and JS_UNINITIALIZED answers a `same-origin` request to another origin, which can only fail. The record is
   marked `unobserved`, which makes its flow forced. */

/* Named residual. Not covered: the status and the headers, which are 200 and none here and unknown in truth.
   Next diff builds: an unknown status within 200 to 299 on the record, for §5.5's `status` and `ok`. Absence
   shows as: a branch on `r.status === 201` that takes one side without a fork. */
JSValue fetch_reply_unknown(JSContext *ctx, const char *url, const char *mode);
/* The current URL of a request whose address is the unknown `address`: an unknown URL record, parsed against
   the document base URL. `current_url` is that record where a Request's constructor made it, and is then the
   answer, or else JS_UNDEFINED. Both borrowed; the answer is owned. */
JSValue fetch_request_current_url_unknown(JSContext *ctx, JSValueConst address, JSValueConst current_url);
/* Whether the unknown URL record `current` is same origin with this agent, which §4.1 Main fetch asks: an
   unknown boolean, or false for an opaque agent origin. Borrows `current`; owned. */
JSValue fetch_main_same_origin_unknown(JSContext *ctx, JSValueConst current);
/* The reply to a request whose unknown address went to another origin. For `cors` its body is the attacker
   source `src`, since whoever chose the address chose the server, whose headers can pass the CORS check in
   every credentials mode. For `no-cors` it is opaque. JS_UNINITIALIZED answers `same-origin`, which can only
   fail. The URL list is «`current`», so the Response's `url` derives from the unknown. Marked `unobserved`. */
JSValue fetch_reply_unaddressed(JSContext *ctx, JSValueConst current, const char *mode, const char *src);
/* The attacker's server's answer to a request at `url`, from the serve act of the running world
   (solve_attacker_serve). The body is the source `src`. JS_NULL, a network error, answers `same-origin`. An
   opaque one, for `no-cors`, still runs in a classic script. Marked `unobserved`. */
JSValue fetch_reply_attacker_served(JSContext *ctx, const char *url, const char *mode, const char *src);
bool    fetch_reply_attacker_served_is(JSContext *ctx, JSValueConst reply);
/* The body that the attacker's server writes: a read of the source `src`, which a candidate answers with its
   bytes. Owned. */
JSValue fetch_reply_attacker_body(JSContext *ctx, const char *src);
/* As fetch_reply_unaddressed, for an address whose host the page's own bytes decide. The body is then the
   world's, sourced at the reply name of the request's shape `name`. */
JSValue fetch_reply_unaddressed_world(JSContext *ctx, JSValueConst current, const char *mode, const char *name);
/* Whether a record is one that no server sent, and its unknown body, owned, or JS_UNDEFINED where the body is
   bytes. */
bool    fetch_reply_unobserved(JSContext *ctx, JSValueConst reply);
JSValue fetch_reply_unknown_body(JSContext *ctx, JSValueConst reply);

/* Which filtered response the reply is (Fetch §2.2.6), decided by the host from the request's mode and origin.
   The zone has already removed the headers that a CORS filtered response hides, and the bytes of an opaque one.
   Fatal on an absent or unknown word, since it decides what the page may read. A network error has no type and
   is not asked. */
typedef enum { FETCH_REPLY_BASIC = 1, FETCH_REPLY_CORS, FETCH_REPLY_OPAQUE } FetchReplyType;
FetchReplyType fetch_reply_type(JSContext *ctx, JSValueConst reply);

/* Writes the body onto a record whose other fields came as JSON, which cannot hold bytes. The record must have
   none. `bytes` is borrowed. The body is an immutable ArrayBuffer shared by every record of the same bytes
   (solver/reply_bytes.h). Each consumer runs the decode that its own standard names. */
void fetch_reply_set_body(JSContext *ctx, JSValueConst reply, const uint8_t *bytes, size_t n);

/* The record's body, owned. A network error answers an empty one. */
JSValue fetch_reply_body(JSContext *ctx, JSValueConst reply);

/* The bytes of a body, valid while the caller holds the value. Never NULL. */
const uint8_t *fetch_body_bytes(JSContext *ctx, JSValueConst body, size_t *out_n);

/* Appends the record's header list to `out`, which must be empty. A network error has none. */
void fetch_reply_header_list(JSContext *ctx, JSValueConst reply, HeaderList *out);

/* The type that the host computed for the resource, owned. "" is a resource that nothing named, and NULL a
   network error. It is never derived here: a renderer that sniffed the bytes itself could classify a body that
   a real one is given as opaque. */
char *fetch_reply_computed_type(JSContext *ctx, JSValueConst reply);

/* The reply's status (Fetch §2.2.3), asserted present. 0 is a network error, which is the status §2.2.6 gives one. */

/* Named residual. Not covered: XMLHttpRequest, which reads the field itself with 0 where it is absent. Next
   diff builds: its read through this function. Absence shows as: a record with no status read there as a
   network error, with no assert. */
int fetch_reply_status(JSContext *ctx, JSValueConst reply);

/* Whether the status is a null body status (Fetch §2.2.3). Main fetch nulls the body of such a reply, and of a
   HEAD or CONNECT request's, which a record does not say. */
int fetch_status_is_null_body(int status);

/* The reply's status message, owned, asserted present. "" is what every HTTP/2 reply has, and NULL a network
   error. For a request that the zone refused it is the reason. */
char *fetch_reply_status_text(JSContext *ctx, JSValueConst reply);

/* Whether a redirect of the reply `reply` led to an address that Content Security Policy, asked with the redirect count,
   or Mixed Content §4.4 refuses `ctx`'s document, so that the request is a network error. Every refusal is reported, a
   report-only policy's too.
   Named residual. Not covered: the request to that address, which the zone has made before its reply is judged here, and
   an image's, which Mixed Content §4.1 upgrades at a redirect too. Next diff builds: a subresource request that stops at
   each redirect as a navigation's does (host/src/fetch.rs). Absence shows as: a request to a host that `connect-src`
   refuses, for a `fetch()` whose allowed address redirects there. */
bool fetch_reply_redirect_refused(JSContext *ctx, JSValueConst reply, const char *destination,
                                  CspRequestMetadata metadata);

/* The reply's URL, the last of its URL list, owned. NULL is a network error. */
char *fetch_reply_url(JSContext *ctx, JSValueConst reply);

#endif
