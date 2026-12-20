/* The Fetch API — Blink core/fetch. One global, installed on the baseline before any flow runs. */
#ifndef ENGINE_HOST_BROWSER_CORE_FETCH_H
#define ENGINE_HOST_BROWSER_CORE_FETCH_H
#include "quickjs.h"
#include "core/url/url.h"
#include "core/fetch/body.h"
#include "core/fetch/headers.h"
#include "core/frame/policy_container.h"   /* §2.2.5's two metadata fields ride the request — see below */

/* §5.1/§5.5/§5.4's agent-wide declarations, including the three components' per-realm prototype entries, and
   §5.6's `fetch` as a per-realm intrinsic of every realm. Every request forced execution reaches funnels one
   endpoint into the @H surface; the network itself is the trusted bridge's, never this sandbox's. */
void fetch_init(JSContext *ctx);
/* §5's four interned field names — the agent's, so core/platform.h's release column gives them back. */
void fetch_free(JSRuntime *rt);

/* THE HOST'S NETWORK, as a seam the browser half takes rather than names.
 *
 * §5.6's `fetch()` is the browser's; WHO actually goes to the network is the host's, and SECURITY.md puts
 * every byte of it behind a trusted chokepoint the sandbox cannot reach. `owe` is the whole contract: the
 * component has built a Promise<Response> and a `deliver` closure, and it hands the host the URL it must
 * satisfy; the host calls `deliver` with the body when it has one, and the flow cannot finish until it does —
 * which is what keeps reply-gated code reachable.
 * It is a PARAMETER because the two hosts differ and neither is a special case of the other: the extension's
 * host parks the request on the flow's pending register and lets the trusted zone fetch it, while the wpt
 * runner serves the checked-out corpus off disk. Naming the solver's register here made the browser half
 * depend on the scheduler, and through it on the whole DOM, so nothing could take `fetch` without taking the
 * solver too. */
/* WHAT THE HOST IS OWED, as the REQUEST and not as a URL. It was a URL string, which is the half of a request
   that names WHERE — and a host that can actually answer needs the rest: a POST's method and body decide what
   comes back, and a request's headers are what a handler echoes. The wpt runner reached the point of asking
   (its corpus's `echo-content.py` and `inspect-headers.py` answer exactly those), and the extension's host has
   always needed them to satisfy a real request through the trusted zone. `headers` is the request's own list,
   borrowed; `body`/`body_len` are its bytes, NULL for a request that has none. */
/* …AND ITS DESTINATION, WHICH IS WHAT THE BYTES ARE FOR. Fetch §2.2.5 "Requests": "A request has an associated
   destination, which is destination type. Unless stated otherwise it is the empty string", the type being one
   of "", "audio", "audioworklet", "document", "embed", "font", "frame", "iframe", "image", "json", "manifest",
   "object", "paintworklet", "report", "script", "serviceworker", "sharedworker", "style", "text", "track",
   "video", "webidentity", "worker" or "xslt". It is as much a part of the request as the METHOD is, and it is
   carried for the same reason: the party that will ISSUE it cannot decide about a property it was never told.
   ITS READER IS THE CORB CLASS, and until that reader existed this field would have been the mirror of the
   defect core/html/html_image.c names at its own park — a producer writing what nothing reads. §2.2.5 makes
   a destination SCRIPT-LIKE if it is "audioworklet", "paintworklet", "script", "serviceworker", "sharedworker"
   or "worker", and script-like is exactly "these bytes will RUN as code", which is the one question the trusted
   zone's chokepoint asks of a reply before it hands it back (SECURITY.md §Network). A request that does not
   state one cannot be classified, and a body that is not classified as code and then compiled is the hole this
   field closes: a cross-origin HTML or JSON body ingested as data and handed to the compiler.
   BORROWED like `method` and `url` — the park copies it into the flow's register (solver/pending.h). */
/* …AND FETCH §2.2.5's THREE METADATA FIELDS, WHICH RIDE THE REQUEST FOR THE DESTINATION'S REASON EXACTLY.
   Their reader is Fetch §4.1 "Main fetch" step 7's CSP check, and the party that can state them is the
   algorithm that CREATES the request — a `<script>`'s [[CryptographicNonce]], its `integrity` attribute and
   whether the parser inserted it are facts about an element that is long off the stack by the time a park
   runs. Carried here, a component that builds a request states them once beside its method and its
   destination; carried as a seam parameter they would be stated by whichever seam its author remembered.
   THERE IS NO "I DO NOT KNOW" VALUE, and that is core/frame/policy_container.h's design rather than this
   field's: two spellings, each a claim about a named algorithm. A producer writes csp_request_metadata when
   the algorithm sets values and csp_request_metadata_unstated when the algorithm sets neither, and it owes
   the reader the name of that algorithm at its own site.
   ZERO-INITIALISE THE RECORD (`FetchRequest req = {0};`) SO A FORGOTTEN FIELD IS AN ABORT AND NOT GARBAGE.
   Both pointers are non-NULL in every legal value and the parser metadata's zero is its own not-a-value
   member, so a zero-filled struct is DISTINGUISHABLE from every legal one and policy_should_block_request's
   own asserts name it — while an uninitialised automatic would hand the CSP walk a stack address to compare
   bytes at. */

/* FETCH §2.2.5 "Requests"' CREDENTIALS MODE, AS ITS OWN CLOSED DOMAIN — "A request has an associated
 * credentials mode, which is `omit`, `same-origin`, or `include`. Unless stated otherwise, it is
 * `same-origin`."
 *
 * IT IS A STATEMENT ABOUT A REQUEST AND NEVER A PERMISSION, which is the whole reason it may live in this
 * engine at all. SECURITY.md puts the credential DECISION behind the trusted zone's chokepoint, and this
 * field does not move it: the algorithm that CREATES a request is the only party that knows what the standard
 * says its credentials mode is, and a zone that was never told cannot decide about it. That is the same
 * sentence `destination` and the §2.2.5 metadata are carried by, arriving at the field CLAUDE.md's
 * §A-REQUEST-CARRIES-THE-PROVENANCE names beside the method: "`safeFetch` decides, from the provenance the
 * request declares beside its method and credential state".
 *
 * IT IS AN ENUM AND NOT A `const char *`, which is where it parts company with `destination` one field up.
 * That one is text because §2.2.5's destination enumeration MOVES and is shared across the ABI with the
 * trusted zone, so two copies of a growing list would disagree. This domain is CLOSED at three members and
 * has not moved, and the one thing anything does with it is compare identity — so a string would put the
 * literal at every producer, where a misspelling is not a compile error and lands on whichever arm a
 * consumer's `else` happens to be. That is core/frame/policy_container.h's argument for making the parser
 * metadata an enum while its two neighbours stay strings, and it is the same argument here. The WIRE spelling
 * is `fetch_credentials_token`'s and nobody else's, exactly as solver/engine.h's provenance has one mapping
 * and two spellings so a caller cannot reach a fourth answer.
 *
 * `_UNPLACED` IS NOT A REQUEST STATE AND IS NOT "I DO NOT KNOW". It is what a zero-fill leaves, and it exists
 * for the reason the record's own paragraph above rests on: it is what makes a struct nobody assigned
 * DISTINGUISHABLE from every legal value. §2.2.5's "unless stated otherwise" default is `same-origin`, which
 * is a POSITIVE answer a producer may state and not a hole — so a producer that has not been told writes
 * nothing and `fetch_owe` aborts, rather than writing the default and making "the algorithm says
 * same-origin" indistinguishable from "nobody plumbed this". There is deliberately NO constructor meaning
 * unknown, for policy_container.h's reason word for word. */
typedef enum {
    FETCH_CREDENTIALS_UNPLACED = 0,
    FETCH_CREDENTIALS_OMIT,
    FETCH_CREDENTIALS_SAME_ORIGIN,
    FETCH_CREDENTIALS_INCLUDE,
} FetchCredentialsMode;

/* THE ONE WIRE SPELLING OF THAT DOMAIN, and the only place the three words are written. Fatal — never a
   DCHECK — on `_UNPLACED` and on anything outside the enum, for the reason solver/engine.h's
   `engine_provenance_token` gives about its own three: a release build falling through would hand the trusted
   zone whatever the compiler left in the register, and the zone would decide a credential question from it. */
const char *fetch_credentials_token(FetchCredentialsMode m);

/* …AND ITS INVERSE, for the one producer that holds the mode as TEXT because Web IDL handed it one: §5.4's
   `RequestInit` member is an `enum RequestCredentials`, so core/fetch/request.h keeps the record's field as
   the string §2.6.1-style reflection hands back to `request.credentials`. Mapping it here rather than at that
   producer is what keeps ONE vocabulary: a second switch beside the record would be free to answer a word
   this one does not. Fatal on a word §2.2.5 does not define, and that is an assertion about THIS engine and
   not about a page — Web IDL §3.2.18 Enumeration types has already refused every other string before the
   record was filled, so an arrival here is our own conversion having stopped. */
FetchCredentialsMode fetch_credentials_of_token(const char *token);

/* Fetch §2.2.5 "Requests"' mode: "A request has an associated mode, which is `same-origin`, `cors`,
 * `no-cors`, `navigate`, `websocket`, or `webtransport`. Unless stated otherwise, it is `no-cors`."
 * Two readers: Subresource Integrity's integrity-policy check, and the trusted zone, which gets it on the
 * pending line (`fetch_mode_token`) because it runs Fetch §4.1 "Main fetch"'s response tainting (a `cors`
 * reply passes §4.10 "CORS check", a `no-cors` one is opaque, a `same-origin` one refuses another origin).
 * The mode is part of the request's identity there: two requests differing only in mode are two requests.
 * `_UNPLACED` is the zero, as for FETCH_CREDENTIALS_UNPLACED, because a wrong mode fails silently: the
 * integrity-policy check refuses a `<script src integrity crossorigin>` a browser loads, or the zone reads a
 * reply the page could not. A `no-cors` default would make that state indistinguishable from a legal one, so
 * the zero is not a mode and the seams below refuse it. */
typedef enum {
    FETCH_MODE_UNPLACED = 0,
    FETCH_MODE_SAME_ORIGIN,
    FETCH_MODE_CORS,
    FETCH_MODE_NO_CORS,
    FETCH_MODE_NAVIGATE,
    FETCH_MODE_WEBSOCKET,
    FETCH_MODE_WEBTRANSPORT,
} FetchMode;

/* §2.2.5's six words, in both directions. `fetch_mode_of_token` reads back the TEXT a §5.4 "Request class"
   record holds, which Web IDL §3.2.18 "Enumeration types" already validated, so an unrecognised word is this
   engine's own conversion having stopped. `fetch_mode_token` is the one wire spelling, fatal on `_UNPLACED`
   for `fetch_credentials_token`'s reason. */
FetchMode fetch_mode_of_token(const char *token);
const char *fetch_mode_token(FetchMode m);

/* Whether `p` is a Referrer Policy §3 referrer policy, the empty string included. */
bool fetch_is_referrer_policy(const char *p);
/* The static spelling of the Referrer Policy §3 referrer policy `p` (the empty string included), or NULL when `p`
   is none: a pointer that lives for the program, so a flow's capture of it restores a live string. */
const char *fetch_referrer_policy_static(const char *p);
/* Referrer Policy §3 "Referrer Policies"' default referrer policy, which HTML §7.1.7 makes a new policy
   container's initial referrer policy. */
#define FETCH_DEFAULT_REFERRER_POLICY "strict-origin-when-cross-origin"
/* Referrer Policy §8.1 "Parse a referrer policy from a Referrer-Policy header" over a response's header list:
   the last known policy it names, or the empty string. OWNED. */
char *fetch_referrer_policy_of_response(const HeaderList *headers);
/* A request's referrer as the pending line states it: "no-referrer" or a URL. "client" is resolved here, by
   Referrer Policy §8.3 "Determine request's Referrer"'s `client` arm against this realm's Document
   (document_referrer_source), because that environment is this engine's and not the trusted zone's; the
   policy and the stripping of §8.3's later steps are the zone's. OWNED. */
char *fetch_referrer_for_wire(JSContext *ctx, const char *referrer);
/* A request's referrer policy after Fetch §4.1 "Main fetch"'s "If request's referrer policy is the empty
   string, then set request's referrer policy to request's policy container's referrer policy", with this
   realm's Document's container. BORROWED from the request or the container. */
const char *fetch_referrer_policy_for_wire(JSContext *ctx, const char *policy);
/* WHETHER A REQUEST'S URL IS BYTES IT MAY BE SENT TO. Fetch §2.2.5 "Requests" gives every request a URL, and a
   URL is bytes; an address composed out of a value this run holds no bytes for has a display shape
   (`/api/{location.hash}`), which is this engine's annotation and never a URL. CONCRETE: the page's code
   computed the bytes. EXAMPLE: the address holds an unknown and the bytes are the address the page computes
   from that unknown's example, which is what a session with that input sends. UNKNOWN: no bytes exist, so the
   request is not fetchable, and the engine declines it before any host is asked (solver/engine.c's
   pending_park_request). `_UNPLACED` is the zero, as for the modes above, so a producer that states nothing is
   refused rather than read as concrete. */
typedef enum {
    FETCH_ADDRESS_UNPLACED = 0,
    FETCH_ADDRESS_CONCRETE,
    FETCH_ADDRESS_EXAMPLE,
    FETCH_ADDRESS_UNKNOWN,
} FetchAddressClass;
/* The one spelling of the three placed words; fatal on `_UNPLACED`. */
const char *fetch_address_token(FetchAddressClass a);
/* What a request's body is (Fetch §2.2.5 "Requests": "null, a byte sequence, or a body"), stated by the
   producer that extracted it. NONE: a null body, the zero, so a producer with a body that states nothing is
   refused at the park. CONCRETE: bytes the page computed. EXAMPLE: a data block whose unknown elements hold
   their unknowns' examples (core/fetch/body.h's spans, every span with one). UNKNOWN: the display shape of an
   unknown the run holds no bytes for, or a block with a span that has no example; the request is listed and
   judged, and the trusted zone never sends it. */
typedef enum {
    FETCH_BODY_NONE = 0,
    FETCH_BODY_CONCRETE,
    FETCH_BODY_EXAMPLE,
    FETCH_BODY_UNKNOWN,
} FetchBodyClass;
/* The one spelling of the four words; fatal on a value outside them. */
const char *fetch_body_class_token(FetchBodyClass c);
/* What the body §5.2 extracted into `b` is, for every producer that hands one to a host (fetch(), and
   XMLHttpRequest §3.5.6 step 4's). `grounded`: the producer sends a BODY_SHAPE body as its unknown's example
   (body_state_example_bytes), so the class is `example`; the body state itself keeps the unknown.
   Named residual. Not covered: XMLHttpRequest's send() does not ground (it passes false), so an XHR body that
   is one computed value of a source with an example is `unknown`. Next diff: the XHR send grounds as fetch()'s
   park does. Its absence shows as an own-run `xhr.send(JSON.stringify(...))` over unknowns with examples
   listed with the body class `unknown` and never sent. */
FetchBodyClass fetch_body_class_of(const BodyState *b, bool grounded);
/* What a request's method is. CONCRETE: bytes the producer computed, which is every producer but fetch() — a
   literal, or XHR, whose open() keeps an unknown method off the host edge (core/xhr/xml_http_request.c) — so
   it is the zero. EXAMPLE: the normalized example of an unknown method (Fetch §5.4 step 25.3's derivation over
   it), which a session with that input sends. UNKNOWN: the display shape of an unknown method with no
   example, which is no method; the engine declines the request before any host is asked (solver/engine.c's
   pending_park_request, PENDING_DECLINED_UNMETHODED), as it declines an address with no bytes. */
typedef enum {
    FETCH_METHOD_CONCRETE = 0,
    FETCH_METHOD_EXAMPLE,
    FETCH_METHOD_UNKNOWN,
} FetchMethodClass;
/* The one spelling of the three words; fatal on a value outside them. */
const char *fetch_method_class_token(FetchMethodClass c);

typedef struct {
    const char   *method;
    const char   *url;
    const char   *destination;
    const HeaderList *headers;
    const char   *body;
    size_t        body_len;
    CspRequestMetadata metadata;
    /* Fetch §2.2.5 "Requests"' credentials mode — see the domain above. STATED by the algorithm that creates
       the request, because that algorithm is the only thing that knows: HTML §2.5.1 "Terminology"'s create a
       potential-CORS request answers it for an `<img>`, a `<link rel=preload>` and an `EventSource`, HTML
       §2.5.4 "CORS settings attributes"' CORS settings attribute credentials mode answers it for a
       `modulepreload`, XHR §3.5.6 "The send() method" answers it from `withCredentials`, and Fetch §5.4
       "Request class" answers it from `RequestInit`. Those five do not agree — §2.5.1 and §2.5.4 give the No
       CORS state OPPOSITE answers, `include` against `same-origin`, which is HTML §2.5.4's own "repurposed
       to have a slightly different meaning" — so there is no value this record could carry by default that
       is right for more than one of them. THAT DISAGREEMENT IS WHY `_UNPLACED` EXISTS and why nothing writes
       §2.2.5's `same-origin` in its place: it is a fact about the standards and it does not expire, so a
       reader who reaches for a default is re-deriving a question these five algorithms already answered
       differently.

       AND IT REACHES THE PARTY THAT DECIDES FROM IT. That is the rule now, and it is written here because
       the absence it replaced is the kind a reader re-derives: the field was stated on this record for
       several commits while stopping short of the wire, and the sentence describing that gap outlived it.
       A STATED MODE LEAVES THIS RECORD BY EXACTLY TWO DOORS AND THERE IS NO THIRD — `fetch_owe`
       (core/fetch/fetch.c), which Fetch §5.6 "Fetch methods"' `fetch()` reaches, and `pending_park_request`
       (solver/engine.c), where the parks that build their own record arrive. THE FIRST CLAUSE USED TO SAY
       that every browser component owing the host a request reaches it, and that stopped being true when
       the elements whose reply their OWN algorithm consumes — an `<img>`, a `<link rel=preload>`, a
       `<link rel=modulepreload>` — moved to a park kind of their own, because riding `fetch()`'s kind had
       their JavaScript-typed replies compiled as classic programs (solver/pending.h's FLOW_PENDING_RESOURCE).
       WHAT THE SENTENCE IS ACTUALLY ABOUT SURVIVES THAT WHOLE AND IS WHY IT IS REWRITTEN RATHER THAN DELETED:
       there are TWO doors, both refuse the zero, and no producer reaches the wire without passing one. BOTH
       REFUSE THE ZERO, one with the producing component still on the stack and one at the consumer, and the
       wire spelling is `fetch_credentials_token`'s alone and is FATAL on `_UNPLACED` in release too — so the
       token that crosses the seam is one of §2.2.5's three or the program is already dead. On the far side
       it stays a STATEMENT about what the request IS and never a decision about what that zone will DO:
       the zone's egress policy (host/zone/src/egress_policy.rs) composes it with its own willingness to spend the person's session, and
       the composition can only ever NARROW, because there is no arm on which a mode stated in this engine
       turns credentials ON. That asymmetry is the whole licence for the field living here at all — an engine
       that could turn them on would be holding the network policy SECURITY.md puts in one zone — and it is
       why carrying the token took no new decision at any call site.

       THE RESIDUAL THAT STOOD HERE IS RETIRED AND ITS `WHAT THE NEXT DIFF BUILDS` CLAUSE WAS WRONG, WHICH IS
       THE PART WORTH KEEPING. CLAUDE.md rates that clause a HYPOTHESIS about this tree written by someone who
       knew what was missing and was guessing at what fills it, and says that where it disagrees with what the
       code needed it is nearly always the clause that yields; this is a worked example in three ways at once.
       It named the WRONG READER — a caller that only RELAYS rather than the egress policy — because that zone's willingness is ONE BIT while §2.2.5's
       domain has THREE members, so what was actually owed was a COMPOSITION and a decision about which end
       gives. Collapsing three to one in THIS engine would have made it answer "is this address same-origin
       with the page principal", the SOP question SECURITY.md gives to the trusted zone and to nothing else,
       and no reading of the clause contains that. It named a MODEL THAT DOES NOT HOLD: the XHR route it
       pointed at as already speaking these three words speaks TWO and is fatal on the third — correctly, since
       XHR §3.5.6 "The send() method" computes only `include` and `same-origin` — and the third, `omit`, is the
       one value on which the new path's only new capability, REFUSAL, depends, so a reader copying that model
       would have built a relay that aborts on the value it was built to carry. And its ENUMERATION WAS SHORT:
       it said TWO parks build their own record, and there were THREE at the very revision that wrote it, the
       document's own external `<script src>` being the one no sentence named. The structural fact that would
       have predicted it, and that does not rot, is that a park building its own record is any park whose
       reply is a PROGRAM — so the population is the script-bearing kinds and never a list of two.
       ITS CITATION WAS MIS-AIMED TOO, on the one axis a quotation check is blind to by construction: it put
       the parks' mode at HTML §4.12.1 "The script element", whose number and title are each exactly right and
       which does not hold the step. HTML §4.12.1.1 "Processing model" does — "Let module script credentials
       mode be the CORS settings attribute credentials mode for el's crossorigin content attribute" — and a
       dynamic `import()` inherits it unchanged through HTML §8.1.4.2 "Fetching scripts"' get the descendant
       script fetch options. A correctly-numbered, correctly-titled citation of a section that does not GOVERN
       is the one every instrument here confirms and only a reader can catch. */
    FetchCredentialsMode credentials;
    /* Fetch §2.2.5 "Requests"' INITIATOR. NULL is the field's own initial value — a request whose creating
       algorithm states none — and is a real answer rather than a hole, which is why it is a pointer and not
       an enum with an unplaced zero: unlike the mode below, an absent initiator takes the SAME arm as every
       value but one, so nothing is silently decided by not stating it. Its only reader is Mixed Content §4.1
       step 1.5's `imageset` exemption; core/html/html_image.c is the only producer that states one.
       BORROWED and never freed here: every producer passes a literal. */
    const char *initiator;
    /* Fetch §2.2.5 "Requests"' MODE. Stated by the algorithm that CREATES the request and never derived here:
       §5.4's constructor gives a request built from a string `cors`, HTML §2.5.1's create a potential-CORS
       request gives `no-cors` or `cors` off the element's `crossorigin` state, and XHR states `cors` outright.
       Read by §4.1 step 7's integrity-policy disjunct here, and carried on the pending line to the trusted
       zone, which decides from it what the page may read of the reply. */
    FetchMode mode;
    /* Fetch §2.2.5 "Requests"' referrer: "no-referrer", "client", or a URL serialization. Unless stated
       otherwise it is "client"; §5.4's constructor is the producer that states the others. BORROWED. */
    const char *referrer;
    /* Fetch §2.2.5's referrer policy, a Referrer Policy §3 referrer policy, the empty string where the creating
       algorithm states none (§4.1 "Main fetch" then takes the policy container's). BORROWED. */
    const char *referrer_policy;
    /* Whether `url` is bytes this request may be sent to (FetchAddressClass above), stated by the producer that
       holds the address value: fetch() and XHR from the value the page passed, every other producer CONCRETE
       because it parks only addresses it resolved from strings (an element whose address is unknown input
       records the shape on the @H surface and fetches nothing). Last with the field below, so the positional
       initializers in solver/engine.c leave it at `_UNPLACED` and must state it. */
    FetchAddressClass address;
    /* The unknown `url` is the display shape of, read only where `address` is FETCH_ADDRESS_UNKNOWN; fetch()
       states it from the value the page passed. BORROWED. */
    JSValueConst address_value;
    /* The current URL a Request's constructor already parsed `address_value` from (request_url_unknown), an
       unknown URL record, or JS_UNDEFINED where the park parses the address itself; fetch() states it, and it is
       read only beside `address_value`. BORROWED. */
    JSValueConst address_url;
    /* What `body`'s bytes are (FetchBodyClass above); FETCH_BODY_NONE exactly where `body` is NULL, which
       pending_park_request asserts. After the positional initializers' fields, so a bodiless one states the zero. */
    FetchBodyClass body_class;
    /* What `method`'s bytes are (FetchMethodClass above). */
    FetchMethodClass method_class;
    /* `referrer` is the display shape of an unknown URL with no example (§5.4 step 14's URL arm over an
       unknown init["referrer"]), which is no referrer a host could send; the engine declines the request
       (solver/engine.c's pending_park_request, PENDING_DECLINED_UNREFERRED). */
    bool referrer_unknown;
    /* Fetch §2.2.5 "Requests"' keepalive: the request may outlive its client (§2.4 Fetch groups terminates only
       a record whose keepalive is false), and its body counts against §4.6's in-flight quota below. False unless
       the creating algorithm states it: §5.4's constructor from init["keepalive"], Beacon §3 step 7 true. */
    bool keepalive;
} FetchRequest;

/* Fetch §4.6 "HTTP-network-or-cache fetch": "If the sum of contentLength and inflightKeepaliveBytes is greater
   than 64 kibibytes, then return a network error." Beacon §3 step 6.2 reports the same limit as a `false`. */
#define FETCH_KEEPALIVE_QUOTA_BYTES (64 * 1024)

/* FETCH §4.1 "Main fetch" STEP 7, AS THE ONE COMPONENT IT IS A STEP OF — "If should request be blocked due to
 * a bad port, should fetching request be blocked as mixed content, should request be blocked by Content
 * Security Policy, or should request be blocked by Integrity Policy Policy returns blocked, then set response
 * to a network error".
 *
 * ALL FOUR CHECKS RUN, AND THIS PARAGRAPH IS WHAT IS LEFT OF THE RESIDUAL THAT TRACKED THEM. The step's
 * four disjuncts are bad port, MIXED CONTENT, Content Security Policy and Integrity Policy, and every one is
 * asked here. What the residual recorded, and what is worth keeping now that it is discharged, is the SHAPE
 * of why the last one took longest: mixed content was never blocked by its own difficulty but by the step
 * BEFORE it. §4.1 step 6 — "Upgrade a mixed content request to a potentially trustworthy URL, if appropriate"
 * — REWRITES the address step 7 judges, so the disjunct could not be added to this predicate until that
 * rewrite existed as its own component with every request-creating site calling it first. A reader who had
 * priced the disjunct by reading Mixed Content §4.4 alone would have found a short algorithm and been
 * wrong about the work
 * by the whole of step 6, its address plumbing, and the request MODE and INITIATOR neither step could ask for
 * until they were carried.
 *
 * BOTH STANDARDS THIS STEP DEPENDS ON ARE INDEXED AND CHECKED — engine/specindex holds `mixedcontent` and
 * `sri`, each at its editor's draft, so every number and quotation the two components give is resolved and
 * compared like any other. This paragraph said the opposite, and is REWRITTEN RATHER THAN DELETED because of
 * the direction it was wrong in: the only reader of `no tool can see this axis` is somebody deciding whether
 * to BUILD one, so a stale absence argues for a second auditor standing beside a working one. Its figure was
 * never right either — it priced Mixed Content's draft at 46 numbered headings, and that document has TWENTY,
 * every one of them in the row.
 * RETIREMENT: this note goes when a coverage claim here carries the command that read engine/specindex.
 *
 * WHAT REMAINS IS NOT A DISJUNCT. Mixed Content §4.3's ancestor-navigable walk answers only for ancestors in
 * a PEER instance and is the residual at core/fetch/mixed_content.h; SRI §3.8.3's violation report and its
 * report-only policy are the residuals at core/fetch/integrity_policy.h and core/frame/policy_container.c.
 * Each is named where its own algorithm lives.
 *
 * IT WAS FOUR HAND-WRITTEN COPIES, ONE PER ENTRY, and the fifth entry is what proved that shape wrong: a
 * `<script src>` ran NO CSP check at all, because §4.12.1.1's fetch is the one nobody remembered to add a copy
 * to, and nothing anywhere reported it. Each copy also hand-parsed the URL and hand-wrote the disjunction, so
 * they could drift in three ways rather than one. A question some entries ask and others do not is one
 * missing capability wearing two names.
 *
 * THE CALLER STATES WHAT ONLY THE CALLER KNOWS AND NOTHING ELSE. The DESTINATION is the creating algorithm's
 * (CSP §6.8.1 "Get the effective directive for request" switches on it, which is what makes `img-src` govern
 * an image and `script-src` a script) and the METADATA is the creating element's; the URL PARSE, the bad-port
 * check, the policy container and the redirect count are this component's, because every caller answered them
 * the same way and one of them answering differently would be a bug rather than a variation.
 *
 * A REQUEST WHOSE ADDRESS DOES NOT PARSE IS NOT BLOCKED BY THIS STEP, which is the behaviour all four copies
 * had and is kept deliberately: every copy guarded its disjunction with `url_parse(...) && (...)`, so a
 * failure answered ALLOWED and the caller's own algorithm dealt with the unparseable address. §4.1 step 7 is
 * a question about a request's URL and there is no request to ask it of.
 *
 * THE ORDER THIS ENTRY DEPENDS ON IS A CONVENTION NOTHING CHECKS, AND THAT IS A NAMED RESIDUAL.
 * WHAT IS NOT COVERED: this component cannot tell whether §4.1 step 6 ran on the address it is handed. The
 * step-6-then-step-7 order is stated in prose beside each request-creating pair and enforced by no code, so a
 * site that judges the pre-upgrade address is a defect this entry accepts silently — which is the hazard the
 * paragraph above describes without offering a caller any way to act on it.
 * WHAT THE NEXT DIFF BUILDS: Fetch §2.2.5's INITIATOR on this signature, and a dev-only assert that re-running
 * fetch_main_upgrade over the address answers NULL. That is sound because Mixed Content §4.1 is IDEMPOTENT —
 * its only path to a non-NULL answer requires an `http` scheme and writes `https` — so a second run can change
 * nothing a first run already changed, and a non-NULL answer here means no first run happened. THE INITIATOR
 * IS LOAD-BEARING AND NOT DECORATION: Mixed Content §4.1 step 1.5 exempts an `image` whose initiator is
 * `imageset`, so an assert that cannot see it answers non-NULL for a request step 6 CORRECTLY left alone and
 * aborts the engine on page markup — the page-held abort switch §Offensive-programming forbids, reached by
 * asserting on a value this component was never told. An assert is owed the same inputs as the algorithm it
 * re-runs.
 * AND THE CLAUSE ABOVE CANNOT BE SPELLED AS IT IS WRITTEN, WHICH IS THE PART A READER WILL ONLY FIND BY
 * BUILDING IT: fetch_main_upgrade returns a `char *`, so RE-RUNNING IT ALLOCATES, and §Offensive-programming
 * requires a DCHECK's condition to be side-effect-free — a condition that is unevaluated in release may not
 * own a reference nothing frees, which is the reason solver/engine.c states verbatim at its own urlList read.
 * So the assert is a DEV BLOCK that runs the upgrade, tests the answer and FREES it, with the DCHECK inside
 * on a plain bool; a non-allocating `mixed_content_url_is_upgradeable` beside §4.1 would do as well and is
 * the shape to prefer if a second caller ever wants the question. THE OTHER HALF OF THE COST IS THE CALL
 * SITES: the INITIATOR goes on THIS entry's signature, not on fetch_main_upgrade's, which already carries one
 * — `git grep -n "fetch_main_blocked(" -- engine/host/browser/` names the callers that must state it, and
 * every one of them has the value its own algorithm computed for the step-6 call it already makes.
 * HOW ITS ABSENCE WOULD SHOW: the address this step JUDGED and the address the request is finally owed at
 * `fetch_owe` are one value where step 6 ran at the caller and two where it did not, and nothing compares
 * them — so observe it at those two seams for one request. What a reader sees instead is an element firing
 * `error` where a browser fires `load`, with no abort at either seam and no row naming the step that was
 * skipped.
 *
 * Answers non-zero for BLOCKED. `url` is the request's serialized current URL. */
int fetch_main_blocked(JSContext *ctx, const char *url, const char *destination,
                      CspRequestMetadata metadata, FetchMode mode);

/* FETCH §4.1 "Main fetch" STEP 6, AS THE ONE COMPONENT IT IS A STEP OF — "Upgrade a mixed content request to
 * a potentially trustworthy URL, if appropriate", which is Mixed Content §4.1 and lives in
 * core/fetch/mixed_content.h. Returns an OWNED upgraded address, or NULL for that algorithm's "return
 * without modifying request".
 *
 * IT IS A SEPARATE ENTRY FROM STEP 7 ABOVE AND MUST STAY ONE, WHICH IS A CLAIM ABOUT WHAT EACH STEP IS RATHER
 * THAN A STYLE. Step 7 is a PURE PREDICATE and is evaluated TWICE for every request that reaches the host —
 * once at the component that builds it and again at solver/engine.c's park, whose comment rests on the two
 * evaluations being unable to disagree. Step 6 MUTATES. Folding a rewrite into a predicate would make the
 * second evaluation's answer depend on whether the first had already run, which is exactly the property that
 * comment relies on not being true.
 *
 * AND EVERY CALLER RUNS THEM IN THE STANDARD'S ORDER — 6 THEN 7 — ON THE SAME ADDRESS. Step 7's second
 * disjunct asks whether the request's URL is potentially trustworthy, so asking it of the address a caller
 * STARTED with refuses an `<img src="http://…">` on an https page that a browser upgrades and loads. THE
 * SILENT ONE IS THE ORDER, not the omission: a caller that runs step 6 and then judges the OLD address, or
 * that composes a park key from the old address after upgrading, produces a run in which nothing crashes and
 * the only trace is an element firing `error` where a browser fires `load`. solver/engine.c's park composes
 * its `(method, url)` key AFTER this call for that reason, and asserts the ordering it depends on.
 *
 * IDEMPOTENT, WHICH IS WHAT MAKES THE DOUBLE EVALUATION SAFE: an address this returns is https, and Mixed
 * Content §4.1's step 1.1 ends the algorithm for a potentially trustworthy URL — so a second call on an
 * upgraded address answers NULL and the park's re-run cannot disagree with the producer's.
 *
 * `initiator` is Fetch §2.2.5's initiator, which only Mixed Content §4.1 step 1.5 reads. NULL is a
 * request whose creating
 * algorithm sets none — §2.2.5's own initial value and a real answer rather than a hole. */
char *fetch_main_upgrade(JSContext *ctx, const char *url, const char *destination, const char *initiator);

/* FETCH §4.1 "Main fetch" STEP 4, "Run report Content Security Policy violations for request" (CSP §4.1.1),
 * over this realm's document's policy container. It runs before step 6, on the address as resolved, and
 * EXACTLY ONCE per request, because a report-only violation blocks nothing and a second run would fire its
 * event twice: at the component that builds the request (`fetch()`, XHR, `<img>`, `<link>`), and at
 * solver/engine.c's park for the program loads no component pre-checks. An unparseable address reports
 * nothing, as step 7 blocks nothing for one. */
void fetch_main_report_csp(JSContext *ctx, const char *url, const char *destination,
                           CspRequestMetadata metadata);

/* IS THIS ONE OF FETCH §2.2.5 "Requests"' DESTINATION TYPES — the enumeration quoted in the paragraph above,
 * as a predicate, in the component whose record carries the field.
 * IT IS AN EXPORT BECAUSE THE FIELD HAS THREE CONSUMERS AND ALL THREE ASSERT AGAINST IT, and while it was a
 * `static` in ONE of them the other two either restated the table or trusted a producer. `solver/engine.c`
 * kept its own copy for the pending join and the pending splitter; `core/html/html_link.c` needs it for Fetch
 * §2.2.7 "Miscellaneous"' translate-a-potential-destination assert; and the trusted zone's `destination_script_like`
 * (host/zone/src/egress_policy.rs) holds the one on the other side of the ABI, where the answer is the egress
 * signal that classes a request as a program. Two
 * copies inside one program is what §2.2.5 being a moving enumeration makes expensive — a destination type
 * added to one copy and not the other is a request one half of the engine refuses and the other half fetches. */
bool fetch_is_destination_type(const char *destination);

/* IS THAT DESTINATION SCRIPT-LIKE — Fetch §2.2.5 "Requests": "A request's destination is script-like if it is
 * `audioworklet`, `paintworklet`, `script`, `serviceworker`, `sharedworker`, or `worker`."
 * IT IS AN EXPORT FOR THE REASON THE PREDICATE ABOVE IS, and the paragraph above already made the argument:
 * this is a MOVING ENUMERATION and a second copy of it is a question one half of the program answers `yes` to
 * and the other `no`. The consumers do not ask it for one purpose either, which is what makes a shared reading
 * matter rather than merely tidy — the trusted zone asks it to class a request as a
 * program, and CSP §6.7.1.1 "Script directives pre-request check" asks it as the GATE on its whole
 * step 1, so a destination one of them calls script-like and the other does not is a body compiled under a
 * check that was never run over it.
 * `xslt` IS NOT IN THE SET AND THAT IS DELIBERATE, in the standard rather than here: Fetch's own note says
 * "Algorithms that use script-like should also consider `xslt` as that too can cause script execution. It is
 * not included in the list as it is not always relevant and might require different behavior." A caller that
 * wants it says so at its own site; this predicate answers §2.2.5's question and no other. */
bool fetch_is_script_like(const char *destination);

/* The host's network. `owe` parks the running flow on a request whose reply `deliver` takes. `cancel` is Fetch §2
   Infrastructure's "abort a fetch controller" for a park `owe` made: the running flow stops waiting on the
   `deliver` it names, and the host ends the transfer once no flow is owed it. */
typedef struct {
    void (*owe)(JSContext *ctx, JSValueConst deliver, JSValueConst value, const FetchRequest *req);
    void (*cancel)(JSContext *ctx, JSValueConst deliver);
} FetchProvider;
void fetch_set_provider(const FetchProvider *p);

/* OWE THE HOST A REQUEST THAT IS NOT `fetch()`'S — the seam above, reached by the OTHER browser components
   whose own standards say "fetch request". HTML §4.8.4.3.5 "Updating the image data" is the first: an `img`
   element's request is a request in every sense this file means one — it goes to the same host, it is subject
   to the same SOP/CORS decision in the trusted zone, and its address belongs on the same @H surface — and it
   is not a `fetch()`, so it has no promise and no Response. `deliver` is called with the host's reply record
   (or JS_NULL for a network error) exactly as the one above is, and what the caller does with it is that
   caller's standard's processResponse steps.
   IT IS THIS ENTRY AND NOT THE PROVIDER STRUCT DIRECTLY, because the provider is a STATIC of this component
   and the assertion that a host installed one belongs with it: a component that reached for `g_provider`
   itself would each need its own copy of that check, and a request owed to nobody is a flow parked for the
   rest of the session. */
void fetch_owe(JSContext *ctx, JSValueConst deliver, const FetchRequest *req);
/* Abort the park fetch_owe made with `deliver`, through the provider's `cancel`. */
void fetch_cancel(JSContext *ctx, JSValueConst deliver);
/* Whether a parked delivery is §5.6 fetch()'s, and whether running it runs page code, given whether the reply
   can be a response (`can_fulfil`) and a network error (`can_reject`). A call §5.6's abort steps already settled
   runs nothing (processResponse step 1). Otherwise the settle runs page code where the promise holds a reaction
   (a `then`, an `await`), where fulfilling reads a page-owned `then` (response_then_runs_page_code), or where a
   rejection with no handler is HTML §8.1.4.7 Unhandled promise rejections' `unhandledrejection` fire at a
   global holding a listener for it. Without these nothing holds the Response, so nothing can read its body.
   fetch_delivery_runs_page_code requires fetch_is_delivery. */
bool fetch_is_delivery(JSContext *ctx, JSValueConst deliver);
bool fetch_delivery_runs_page_code(JSContext *ctx, JSValueConst deliver, bool can_fulfil, bool can_reject);
/* A streamed body's delivery closure (Fetch §4.7's fetch task over one Response's stream), which
   solver/reply_body.h's parks carry: whether `deliver` is one, and whether its stream still takes pieces. */
bool fetch_is_body_delivery(JSContext *ctx, JSValueConst deliver);
bool fetch_body_delivery_open(JSContext *ctx, JSValueConst deliver);

/* PARSE A URL A PAGE WROTE, against HTML's API base URL — the one operation every Fetch entry point performs
   on a URL string, so `new Request("/api/users")` and `Response.redirect("/there")` resolve the same address by
   the same rule rather than each reaching for url_parse with whatever base it remembered. Fills `*rec` and
   returns true; on failure `*rec` is already freed and the caller throws whichever error its spec names — a
   TypeError for both of today's two, but the spec says so at each site rather than here. */
bool fetch_parse_url(JSContext *ctx, UrlRecord *rec, const char *url, size_t len);

/* THE REPLY, as the value a host DELIVERS. It was the body's bytes and nothing else, so every reply built from
   it had no status but 200 and NO HEADERS AT ALL — `response.headers.get(...)` was null for everything a page
   fetched, and with it went the Content-Type that decides whether `.formData()` parses a body and the
   `Location` an endpoint's redirect is made of. A host builds one of these with whatever it knows; `headers`
   may be NULL for a host that knows none, which is a different statement from a reply that HAD none.
   `url_list`/`url_list_n` are §2.2.6's URL LIST, and they are the host's to report because the host is what
   FETCHED: only it saw the redirect chain, and `response.url` (the list's last item) and `response.redirected`
   (its size > 1) are read off nothing else. A host that followed no redirect reports the one URL it requested
   — §4.1's "If internalResponse's URL list is empty, then set it to a clone of request's URL list" — so the
   list is never empty and the DCHECKs at both ends say so. Only the FIRST and LAST items are ever exposed to
   script, which is why a host that cannot enumerate the middle of a chain still reports a faithful list.
   `body`/`body_len` are §2.2.5's BODY, which is a BYTE SEQUENCE and reaches the record as one.
   `computed_type` is §4.2's ESSENCE of what the HOST decided this resource IS — the sniff's answer, taken
   where the bytes were read. It is a PARAMETER for the same reason the URL list is: only the host performed
   the fetch, and only the host may sniff. A renderer that derives a type from response bytes for itself can
   classify — and then MINE — a cross-origin body a real renderer would have been handed as an opaque, empty
   response, which is why §7 runs in the network service and why this crosses as an answer rather than as
   evidence. The native host states the type its MIME sniff computed (host/modules/mime_sniff); a C host states
   what it served. The EMPTY string is §5.1's "the supplied MIME type is undefined" surviving the sniff
   — the server named nothing and the bytes named nothing either, a positive answer — and NULL is not allowed:
   a host that has not decided has not finished building the record. THAT REFUSAL IS A `CHECK` AND SO REFUSES IN
   RELEASE TOO, which is a statement about the FAILURE MODE a producer gets rather than a second rule: the
   entry used to answer a NULL with `?:` and "" — the sniff's own positive answer, fabricated on behalf of a host that
   had run no sniff — and the abort names that at the omission instead. fetch.c's own site carries the
   asymmetry in full, and the one fact this record still cannot state: a head built before its body is
   complete has no computed type, and "" is not it. */
JSValue fetch_reply_new(JSContext *ctx, int status, const char *status_text, const HeaderList *headers,
                        const char *body, size_t body_len, const char *const *url_list, int url_list_n,
                        const char *computed_type, const char *type);

/* A REPLY NO SERVER SENT: what a request the trusted zone declined is answered with on the arm that explores its
   success path (solver/engine.c's flow_decline_fork). The server decides the status, headers and body, so the
   body is unknown external input: a concolic standing for its text, sourced at `url`'s reply name
   (core/fetch/reply_source.h), with no example. The type is §4.1 Main fetch's response tainting under `mode`
   against this agent's origin; an opaque reply carries no body to be unknown, and JS_UNINITIALIZED answers a
   `same-origin` request to another origin, whose only completion is the network error. The record states
   `unobserved`, which the delivery reads to mark its flow forced.
   Named residual. Not covered: the status is 200 and the header list is absent, where the server's are an
   unknown ok status and unknown headers. Next diff builds: an unknown status bounded to 200-299 on the record,
   which §5.5's `status` and `ok` getters answer from. How its absence shows: a branch over `r.status === 201`
   on this arm takes one side without forking. */
JSValue fetch_reply_unknown(JSContext *ctx, const char *url, const char *mode);
/* The current URL of a request whose address is `address`, an unknown: the API URL parser's parse of it against the
   document base URL (url_construct_unknown, the identity a page's `new URL(address, base)` composes), an unknown
   URL record. `current_url` is that parse where a Request's constructor already made it
   (FetchRequest.address_url), answered as it is, else JS_UNDEFINED. Both borrowed; owned. */
JSValue fetch_request_current_url_unknown(JSContext *ctx, JSValueConst address, JSValueConst current_url);
/* Fetch §4.1 Main fetch step 12's "request's current URL's origin is same origin with request's origin" for a
   request whose current URL is `current`, an unknown URL record (fetch_request_current_url_unknown): HTML §7.1.1
   Origins' same origin between that URL's origin and this agent's tuple origin is the strict equality of their
   serializations. An unknown boolean, or false for an opaque agent origin, which no URL's origin is same origin
   with. Borrows `current`; owned. */
JSValue fetch_main_same_origin_unknown(JSContext *ctx, JSValueConst current);
/* The reply on the arm where a request whose current URL is the unknown URL record `current` (borrowed), parsed from
   the unknown `address`, went to another origin (fetch_main_same_origin_unknown answered false), under §4.1 Main
   fetch step 12's rows for `mode`: JS_UNINITIALIZED for `same-origin`, whose only completion is the network error;
   an opaque reply for `no-cors`; for `cors` a cors reply whose body is the attacker source the attacker's server
   writes for that request, `src` (reply_source_attacker of its display shape), because whoever chose the
   address chose the server and its headers (an exact Access-Control-Allow-Origin and
   Access-Control-Allow-Credentials: true pass the CORS check in every credentials mode). Its URL list is
   «current», §4.1 Main fetch's clone of the request's URL list, so §5.5 Response class's `url` answers the record's
   serialization as a derivation. Marked `unobserved`, like fetch_reply_unknown's. */
JSValue fetch_reply_unaddressed(JSContext *ctx, JSValueConst current, const char *mode, const char *src);
/* The attacker's server's answer to a request it was sent at `url`, a URL under the attacker's site, from the
   serve act the running world holds for it (solve_attacker_serve): its body is the attacker-server source `src`,
   under §4.1 Main fetch step 12's rows for `mode`: JS_NULL (a network error) for `same-origin`, a cors reply for
   `cors` (the attacker writes the CORS headers that pass), and an opaque one for `no-cors`, whose body a
   classic script still runs. Marked `unobserved`: no host sent it. */
JSValue fetch_reply_attacker_served(JSContext *ctx, const char *url, const char *mode, const char *src);
/* Whether `reply` is fetch_reply_attacker_served's: the attacker's server answered it from a serve act. */
bool    fetch_reply_attacker_served_is(JSContext *ctx, JSValueConst reply);
/* The body the attacker's server writes: a read of the attacker-server source `src` (owned), the world's bytes,
   which a candidate delivered at that source answers instead. */
JSValue fetch_reply_attacker_body(JSContext *ctx, const char *src);
/* The same rows for a request whose unknown address leaves its host to the page's bytes (url_unknown_host_open
   answers 0): the server at another origin is the page's choice, so a `cors` reply's body is the world's, an
   unknown sourced at the reply name of `name`, the request's display shape, as fetch_reply_unknown's is. */
JSValue fetch_reply_unaddressed_world(JSContext *ctx, JSValueConst current, const char *mode, const char *name);
/* Whether a record is fetch_reply_unknown's, and its unknown body (owned, or JS_UNDEFINED for one of bytes). */
bool    fetch_reply_unobserved(JSContext *ctx, JSValueConst reply);
JSValue fetch_reply_unknown_body(JSContext *ctx, JSValueConst reply);

/* WHICH FILTERED RESPONSE THE REPLY IS — Fetch §2.2.6 "Responses"' basic, CORS and opaque filtered responses,
   chosen by the host that performed the fetch from the request's mode and origin (Fetch §4.1 "Main fetch"'s
   response tainting). The record's `type` field states it; a C host states `basic` for what it serves. The
   trusted zone has already removed what a CORS filtered response does not expose from the header list, and an
   opaque reply to a `fetch()` carries no bytes. A `fetch()` delivery builds the matching Response; an element
   that consumes the internal response reads the body as before. Fatal on an absent or unknown word: it decides
   what a page may read. A network error (the JSON `null`) has no type and is not asked. */
typedef enum { FETCH_REPLY_BASIC = 1, FETCH_REPLY_CORS, FETCH_REPLY_OPAQUE } FetchReplyType;
FetchReplyType fetch_reply_type(JSContext *ctx, JSValueConst reply);

/* ---- §2.2.6's BODY, WHICH IS A BYTE SEQUENCE AND CROSSES AS ONE ------------------------------------------
 *
 * §2.2.6 "Responses": "A response has an associated body (null or a body)", and §2.2.4 "Bodies" makes a
 * body's source "a byte sequence". THE NUMBER ABOVE READ §2.2.5 AND THAT IS A REPAIR, NOT A RENUMBER: §2.2.5
 * is "Requests", the quotation is about a RESPONSE, and no channel could report it while the surrounding
 * citations left this file's standard to a vote — it became visible only when unrelated citations were added
 * above and the resolver started judging this site. A correctly-numbered claim about the wrong section is the
 * one axis a quotation check sees only once it is ASKED. It was a JS STRING
 * on this record, at every producer, and that is not a representation choice — it is a DECODE, run by whoever
 * built the record, before any standard's own decode could run:
 *
 *   • the extension's trusted zone ran Fetch §5.3 "Body mixin"'s `text()`, whose steps are "to return the
 *     result of running consume body with this and UTF-8 decode" (§5.4 stood here and is "Request class",
 *     which INCLUDES the mixin rather than defining it, so the number named a caller for a definition),
 *     so a script served `charset=windows-1252` arrived already mangled and HTML §8.1.4.2's classic decode
 *     (core/loader/script_fetch.h), whose whole job is to honour that label, was handed the wrong bytes;
 *   • `fetch_reply_new` ran `JS_NewStringLen`, which is quickjs's own UTF-8 decode, so EVERY C host destroyed
 *     the same evidence a step earlier than the extension did. cutils.h states its error mode outright —
 *     `encoding errors are converted as 0xFFFD and use a single byte` — so a lone 0x81 became U+FFFD, and
 *     `JS_ToCStringLen` on the other side re-encoded that as EF BF BD. The classic decode has therefore never
 *     once received a byte a server actually sent, on any host.
 *
 * A decode is a SEMANTIC and semantics are the engine's (CLAUDE.md §Architecture), so the record carries the
 * bytes and each consumer runs the algorithm ITS OWN standard names: §8.1.4.2's two script decodes, Fetch's
 * "parse JSON from bytes" (UTF-8 decode, then JSON.parse), XHR §3.6.6's final encoding, MIME Sniffing §7 over
 * the bytes themselves. An ArrayBuffer is what a byte sequence is in this heap — it is already what
 * `pending_set_bytes` stores a REQUEST body as — and it is the one JS value whose contents survive a round
 * trip unexamined. */

/* WRITE the body onto a record whose other fields arrived as JSON. The bytes cross beside that text rather
   than inside it, because JSON cannot say a byte sequence: `JSON.stringify` on a Uint8Array answers
   `{"0":72,…}`, a plausible record carrying a body that is not the body. Asserts the record did NOT already
   carry one — a producer still sending a decoded string is the defect this edge exists to make impossible.
   `bytes` is borrowed; the body is an immutable ArrayBuffer shared with every record of the same bytes, so no
   reader may write it (solver/reply_bytes.h). */
void fetch_reply_set_body(JSContext *ctx, JSValueConst reply, const uint8_t *bytes, size_t n);

/* READ it: the record's body VALUE, a reference the caller frees. A network error (the JSON `null`) has no
   record and answers the EMPTY byte sequence — which is what a script that did not load runs, and what a
   reader of a reply that never arrived measures. */
JSValue fetch_reply_body(JSContext *ctx, JSValueConst reply);

/* …and the BYTES of a body value. The pointer is into the value's own buffer, so it is valid exactly as long
   as the caller holds that value — there is nothing to free. Never NULL: an empty body answers a zero length
   and a pointer that may be read zero times, so no caller needs a null test that a body of length 0 would be
   the only thing to exercise. */
const uint8_t *fetch_body_bytes(JSContext *ctx, JSValueConst body, size_t *out_n);

/* …AND THE READ OF IT, in the component that owns the WRITE. The record's `headers` field is an Array of
   [name, value] pairs — a LIST and not a map, because §5.1 never combines two entries and Fetch §2.2.2's "get"
   is what joins them — and turning it back into a `HeaderList` is the one operation every consumer of a reply
   needs before it can ask for a header. It had two readers written out by hand (the fetch() delivery, and the
   script decode that needs the `Content-Type` charset); a record shape known in more than one place is a record
   shape that drifts from its writer.
   `out` must be an EMPTY list — a response has ONE header list, and filling one twice would make `get` join two
   responses' values together. A reply that is the JSON `null` (a network error) carries no headers and leaves
   `out` empty, which is what a caller reads as "the response had none". */
void fetch_reply_header_list(JSContext *ctx, JSValueConst reply, HeaderList *out);

/* WHAT THE HOST DECIDED THIS RESOURCE IS — the record's `computedType`, as a malloc'd string the caller frees.
   It is READ instead of derived: the alternative is this process running its own sniff over the body, or
   re-parsing the raw `Content-Type` and calling that a type, and both are the renderer answering a question
   the network side already answered about the same bytes. Two answers to one question is the shape that has
   nothing to make them agree.
   THE FIELD IS ASSERTED AND NEVER DEFAULTED. Every producer of this record writes it — `fetch_reply_new` takes
   it as a parameter and the trusted zone stamps it on the JSON — so an absent one is a producer that stopped,
   not a resource whose type is unknown. That case has its own value and it is the EMPTY string.
   A NETWORK ERROR (the JSON `null`) has no record at all and answers NULL, which is the one thing a reader
   must distinguish from "" — "this address answered nothing" against "it answered, and named nothing". */
char *fetch_reply_computed_type(JSContext *ctx, JSValueConst reply);

/* WHAT THE SERVER ANSWERED WITH — Fetch §2.2.6 "Responses"' status, whose vocabulary Fetch §2.2.3
   "Statuses" fixes: "A status is an integer in the range 0 to 999, inclusive."
   IT IS A READER BECAUSE THE FIELD HAD TWO HAND-WRITTEN ONES AND BOTH OF THEM DEFAULTED IT. This is
   `fetch_reply_header_list`'s argument about the same record — "a record shape known in more than one place is
   a record shape that drifts from its writer" — arriving at the one field whose absence is INDISTINGUISHABLE
   FROM A VALUE. Each did `int32_t status = <literal>; JS_ToInt32(ctx, &status, v);`, so a record that had lost
   the field reported that literal: 200 at the `fetch()` delivery (a refusal read as a success) and 0 at
   XMLHttpRequest (a real reply read as a network error). Neither could crash, because both numbers are
   statuses a reply legitimately carries. The `fetch()` one is converted; XMLHttpRequest's §3.5.6 reply read is
   the one still spelled out by hand.
   A NETWORK ERROR ANSWERS 0, AND THAT IS THE SPEC'S OWN VALUE RATHER THAN THIS READER'S SENTINEL: §2.2.6 says
   "A network error is a response whose type is `error`, status is 0, status message is the empty byte
   sequence, header list is « », …", and the JSON `null` a host sends for one IS that response. So a caller
   telling "nothing answered" apart from "the server refused" compares 0 against 401 and needs no second call.
   THE FIELD IS ASSERTED AND NEVER DEFAULTED, for `computedType`'s reason with a sharper failure: `JS_ToInt32`
   of `undefined` is 0, which is exactly §2.2.6's network-error status — so a producer that stopped writing
   `status` would make every reply this engine ever fetched read as a request that never reached a server, and
   every reader downstream would be correct about the value it was handed. */
int fetch_reply_status(JSContext *ctx, JSValueConst reply);

/* WHETHER THAT STATUS IS ONE HTTP GIVES NO BODY — Fetch §2.2.3 "Statuses" in its own words: "A null body
   status is a status that is 101, 103, 204, 205, or 304."
   IT IS DECLARED HERE RATHER THAN STAYING A `static` IN ONE CONSUMER, and the reason is the one this project
   keeps paying for: the list was spelled once inside core/fetch/response.c for §5.5 "Response class"'s
   constructor test, and a SECOND reader of the same question then has a choice between a second spelling and
   this one. Two right answers to one question is the shape that drifts, and the drift here is silent — a
   status added to one copy and not the other makes two components disagree about whether a reply has a body.
   WHAT IT IS ASKED FOR, BESIDE THAT CONSTRUCTOR. Fetch §4.1 "Main fetch" is what makes a fetched response's
   body null — "If response is not a network error and either request's method is `HEAD` or `CONNECT`, or
   internalResponse's status is a null body status, set internalResponse's body to null and disregard any
   enqueuing toward it (if any)" — and a CONSUMER of a reply record cannot see that nulling, because the
   record carries a byte sequence and the trusted zone's reader answers the EMPTY one for a stream that was
   never there: a response with no body is not an empty one. So a reader that
   must tell §4.1's null body from a real zero-length one re-derives it from the status, which is the half of
   §4.1's disjunction this predicate answers.
   IT IS A PREDICATE OVER A STATUS AND NOT OVER A RECORD, deliberately: the other half of that disjunction is
   the REQUEST's method, which no reply record carries, so a record-arity spelling would be a predicate whose
   name promised an answer it structurally cannot give. */
int fetch_status_is_null_body(int status);

/* …AND THE STATUS MESSAGE BESIDE IT — Fetch §2.2.6 "Responses"' status message, as a malloc'd string the
   caller frees. It is the LAST field of this record that two consumers still read by hand, and it defaults in
   both: the fetch() delivery did `JS_ToCString(...); stx ? stx : ""` and XMLHttpRequest's §3.5.6 reply read did
   `JS_IsString(v) ? dup : JS_NewString(ctx, "")`. That is `fetch_reply_status`' argument arriving at the one
   field where the default is INDISTINGUISHABLE FROM THE COMMONEST REAL VALUE rather than merely from a legal
   one: §2.2.6 says "A response has an associated status message. Unless stated otherwise it is the empty byte
   sequence." and, for the protocol most of the web now speaks, "Responses over an HTTP/2 connection will
   always have the empty byte sequence as status message as HTTP/2 does not support them." So `""` is not an
   edge case a reader might notice — it is what a correct producer writes most of the time, and a producer that
   stopped writing the field at all lands on the same two bytes with nothing anywhere to say which happened.
   THE FIELD IS ASSERTED AND NEVER DEFAULTED, for `computedType`'s reason. `fetch_reply_new` defines it on
   every record and the trusted zone's `safeFetch` stamps it on both of its return paths — a real reply carries
   the server's reason phrase and a REFUSED one carries the refusal's own reason, the only account a page or
   a person ever gets of a request the zone did not make. So
   an absent one is a producer that stopped, and the account it was carrying is what gets deleted.
   ONLY THE TYPE IS ASSERTED, NEVER THE CONTENT. The bytes are a SERVER'S reason phrase, so what they say is
   not an invariant this codebase's logic can violate; that the field is a string is this project's producers'
   contract, and it is the half worth crashing on.
   A NETWORK ERROR (the JSON `null`) ANSWERS NULL, WHICH IS THE ONE THING A READER MUST NOT CONFUSE WITH "" —
   §2.2.6 gives a network error "status message is the empty byte sequence", so "nothing answered" and "it
   answered and named nothing" are two facts that the spec's own value cannot separate and this reader can. */
char *fetch_reply_status_text(JSContext *ctx, JSValueConst reply);

/* Fetch §2.2.6 "Responses"' URL, "a pointer to the last URL in response’s URL list", as a string the caller
   frees. The list is asserted present with at least one URL; a network error (the JSON `null`) answers NULL. */
char *fetch_reply_url(JSContext *ctx, JSValueConst reply);

#endif
