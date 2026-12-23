/* HTML §3.1.4 RESOURCE METADATA MANAGEMENT and §3.1.5 REPORTING DOCUMENT LOADING STATUS.
 *
 * Four Document members that are facts about the RESOURCE this document came from — `referrer`, `cookie`,
 * `lastModified` — and one about how far its load got — `readyState`. They are one component because they are
 * two adjacent sections of one standard stated over one thing, and because none of them is a question about the
 * tree: document.c owns the tree and this owns what the document arrived WITH.
 *
 * THEY WERE OWN DATA PROPERTIES OF ONE OBJECT, which is three defects and not a placement detail. Web IDL
 * §3.7.6 puts a regular attribute on the INTERFACE PROTOTYPE OBJECT as an accessor, and a value written onto
 * the instance instead is:
 *
 *   - WRONG IN SUBJECT. `Document.prototype.cookie` did not exist, so a page could not feature-detect it, could
 *     not patch it, and `Object.getOwnPropertyDescriptor(Document.prototype, "cookie")` — which analytics shims
 *     and anti-bot code really do read — found nothing. `Object.getOwnPropertyNames(document)` listed four names
 *     a browser lists none of.
 *   - WRONG IN TIME. `readyState` was a string RE-WRITTEN by the lifecycle every time the readiness moved, so
 *     the internal slot and the property were two statements of one fact with a window between them, and
 *     `document.readyState = "complete"` — which the IDL declares READONLY — let a page skip its own
 *     DOMContentLoaded and unblock its rendering. `delete document.cookie` succeeded.
 *   - WRONG IN VALUE, which is the one that matters here. `document.cookie` is an ATTACKER SOURCE (CLAUDE.md
 *     names it beside `location.hash`, `message.origin` and the referrer), and a source is not a value latched
 *     at install: a candidate run substitutes a source with a breakout AT MINT TIME, so a source minted once
 *     before boot could never receive one and its sink would be detected and never fire-verified. It is minted
 *     PER READ, exactly as core/frame/location.c mints `search` and `hash`.
 *
 * WHAT EACH OF THE THREE INPUTS IS, AND WHY THE ENGINE IS NOT LYING ABOUT ANY OF THEM. §solver's rule is that a
 * value is a DOMAIN plus an EXAMPLE when the code pins, computes or learns one. The cookie jar this engine was
 * handed is unknown, so the domain is unconstrained and a branch on it FORKS — and the example is what the page
 * itself put there, which core/loader/cookie_jar.c stores, because that half IS known. The referrer's example is
 * the empty string for the same reason §3.1.4 gives ("unless it was blocked or there was no such document"):
 * nothing delivered one. Neither is collapsed to a bare concrete "" — that would make every cookie-gated and
 * referrer-gated path unreachable, which is the same mistake as a concrete `undefined` for absent app state.
 *
 * THE STORE ITSELF IS NOT HERE, and that is the other half of "one problem per file": §3.1.4 is two sentences
 * of HTML over an algorithm that belongs to a different standard, and the standard's own scope for that
 * algorithm is the USER AGENT rather than the document. So RFC 6265bis-22 §5's store, its receive and its read are
 * core/loader/cookie_jar.c — one per AGENT — and what stays here is exactly what HTML says: the cookie-averse
 * test, the opaque-origin throw, the request-uri to run those algorithms against, and the source the value is
 * minted as. */
#include <inttypes.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "solver/concolic.h"
#include "solver/flow.h"
#include "solver/source_cut.h"
#include "core/idl_lang_types.h"
#include "core/dom/document.h"
#include "core/dom/document_metadata.h"
#include "core/dom/node.h"
#include "core/frame/window_proxy.h"
#include "core/idl_args.h"
#include "core/loader/cookie_jar.h"
#include "core/timing/hr_time.h"
#include "core/url/origin.h"
#include "core/url/url.h"

/* THE MEMBER LIST, IN ONE PLACE, in the order §3.1.1's partial interface declares them. The getter's magic is
   its index into it and the install walks it, so a member cannot arrive with a hand-written getter. */
#define DM_MEMBERS(X)                       \
    X(REFERRER,      "referrer")            \
    X(COOKIE,        "cookie")              \
    X(LAST_MODIFIED, "lastModified")        \
    X(READY_STATE,   "readyState")

#define DM_ENUM_ONE(id, str) DM_##id,
#define DM_NAME_ONE(id, str) str,

enum { DM_MEMBERS(DM_ENUM_ONE) DM_N };
static const char *const DM_NAME[] = { DM_MEMBERS(DM_NAME_ONE) };

/* §3.1.4's referrer as the attacker source it is, and its display shape. */
#define DM_REFERRER_SRC   "document.referrer"
#define DM_REFERRER_SHAPE "{" DM_REFERRER_SRC "}"

/* §3.1.1 declares `cookie` READ-WRITE and the other three READ-ONLY, which is what decides whether an assignment
   is the setter's algorithm or a TypeError in strict mode. Stated once, beside the names. */
static int g_id_cookie_set = -1;

/* WEB IDL §3.7.6 Attributes' BRAND CHECK. An attribute reached with a receiver that does not implement the
   interface is a
   TypeError thrown AT THE READ — the corpus pulls these getters off the prototype and applies them deliberately
   — so it is not an engine invariant and not a DCHECK. Answers the receiver's DOM document, which is what says
   WHICH document the member is about. */
static lxb_dom_document_t *dm_receiver(JSContext *ctx, JSValueConst this_val)
{
    lxb_dom_node_t *n = node_of(this_val);

    if (!n || n->type != LXB_DOM_NODE_TYPE_DOCUMENT) {
        JS_ThrowTypeError(ctx, "this is not a Document");
        return NULL;
    }
    return lxb_dom_interface_document(n);
}

/* ---- §3.1.4's cookie-averse test and the origin question in front of the store ---------------------------- */

/* §3.1.4's COOKIE-AVERSE test AND the REQUEST-URI in one, because they are one question asked of one thing.
   "A Document object whose browsing context is null" or "a Document whose URL's scheme is not an HTTP(S) scheme"
   is cookie-averse — the getter answers the empty string and the setter does nothing. Everything else IS the
   document's URL, which is what RFC 6265bis-22 §5.7 and §5.8.3 mean by the request-uri: its host is the canonicalized
   request-host, its path is what the default-path and every path-match are computed from, and its scheme is
   what the Secure attribute is measured against. So the parse that answers the averse test is the parse the
   store needs, and doing it twice would be two answers to one question.
   Read off the DOCUMENT rather than off the running realm, because the receiver is what names which document
   the member is about — `frame.contentDocument.cookie` read from the parent is about the CHILD's URL.
   Returns false for a cookie-averse document. `*rec` is initialised either way and the caller ALWAYS frees it. */
static bool dm_cookie_request_uri(lxb_dom_document_t *dom, UrlRecord *rec)
{
    const char *url = document_url_of(dom);

    url_record_init(rec);
    if (JS_IsNull(document_window_of(lxb_dom_interface_node(dom))))
        return false;    /* no browsing context */
    /* A document with a browsing context always has an address — document_install refuses to build one for a
       realm with no URL — so an unparseable one here is a disagreement about what an address is, not a state. */
    if (!url || !*url) return false;
    CHECK(url_parse(rec, url, strlen(url), NULL),
          "a document's own address is not a URL — the host captured something this engine cannot make a "
          "principal out of");
    return rec->scheme && (strcmp(rec->scheme, "http") == 0 || strcmp(rec->scheme, "https") == 0);
}

/* §3.1.4's second condition, "the Document's origin is an OPAQUE ORIGIN" — a "SecurityError" from both the
   getter and the setter. IT IS ANSWERED NOW, and it used to be `return false` with a note that this engine
   could not know: a document's origin is opaque when its navigable container sandboxes it, and also — which
   is the case that was always reachable — whenever URL §4.7 gives its address an opaque origin, which is
   every `data:`, `file:` and unknown-scheme document. §7.1.1's origin is a RECORD here (core/url/origin.h) and
   the record says which kind it is, so the step is a computation.
   READ OFF THE AGENT, not off `dom`, and that is exact rather than a shortcut: an instance is an ORIGIN-KEYED
   agent cluster, so every document in this heap has this one principal — navigable.c asserts it at the one
   place a second realm is built. `dom` stays in the signature because the RECEIVER is what names which
   document the member is about, and the day two principals could share a heap this is where that would be
   read from. */
static bool dm_origin_is_opaque(lxb_dom_document_t *dom)
{
    (void)dom;
    return origin_is_opaque(origin_agent());
}

/* ---- the members ----------------------------------------------------------------------------------------- */

/* §3.1.4's `lastModified`: "the date and time of the Document's source file's last modification, in the user's
   local time zone", as MM/DD/YYYY hh:mm:ss with every component but the year zero-padded to two digits — "if
   the last modification date and time are not known, the attribute must return the CURRENT date and time in the
   above format". No response this engine is handed carries a `Last-Modified`, so the second sentence is the
   answer, and it is the standard's own answer rather than a placeholder. */
static JSValue dm_last_modified(JSContext *ctx)
{
    /* The current date and time is ECMAScript's, broken down by Date's own local time (ECMAScript §21.4.1.25
       LocalTime ( tv )), so `lastModified` and `new Date().toString()` agree; the C library's calendar
       functions read a time zone of their own. */
    JSTimeFields lt;
    char buf[48];

    JS_LocalTimeFields(hr_time_current_time_value(ctx), &lt);
    snprintf(buf, sizeof buf, "%02d/%02d/%04" PRId64 " %02d:%02d:%02d", lt.month + 1, lt.date, lt.year, lt.hours,
             lt.minutes, lt.seconds);
    return JS_NewString(ctx, buf);
}

/* The slot of a document whose referrer this path read as the attacker's. */
#define DM_REFERRER_READ "referrerIsAttackers"

/* Whether `dom`'s referrer is what the attacker makes it: of a document no document of the run navigated to, and of a
   top-level one the run did navigate to, which the attacker can open too. One attack opens one document, so on one path it is
   the first whose referrer is read; a later one's is its own navigation's, as a frame's and a popup's always is.
   Named residual. Not covered: a finding from a document's referrer on a path that read an earlier document's. Next diff
   builds: that document opened as a solving root of its own. Absence shows as: a page reached by a link, from one that reads
   its referrer too, whose use of its own gives no finding. */
static bool dm_referrer_is_attackers(lxb_dom_document_t *dom)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(dom);
    JSContext *realm = document_active_realm_of(n);
    JSValueConst proxy;
    JSValue read;
    bool mine;

    if (document_referrer(dom) == NULL) return true;
    if (realm == NULL) return false;
    proxy = document_window_proxy(realm);
    if (!window_proxy_is_top_level(proxy) || window_proxy_opened_by_page(proxy)) return false;
    read = node_internal_slot(n, DM_REFERRER_READ);
    mine = !JS_IsUninitialized(read);
    JS_FreeValue(realm, read);
    return mine || flow_running() == NULL || !source_read_has(flow_running(), DM_REFERRER_SRC);
}

static JSValue dm_referrer(JSContext *ctx, lxb_dom_document_t *dom)
{
    const char *stated = document_referrer(dom);
    JSValue v = JS_NewString(ctx, stated != NULL ? stated : "");

    CHECK(!JS_IsException(v), "document metadata: OOM answering a referrer");
    if (!dm_referrer_is_attackers(dom)) return v;
    if (stated != NULL && concolic_is_exploring())
        node_internal_slot_set(ctx, lxb_dom_interface_node(dom), DM_REFERRER_READ, JS_TRUE);
    return concolic_source_wrap(ctx, DM_REFERRER_SHAPE, DM_REFERRER_SRC, idl_member_types("Document", "referrer"), v);
}

static JSValue js_doc_metadata(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_document_t *dom = dm_receiver(ctx, this_val);

    if (!dom) return JS_EXCEPTION;
    DCHECK(magic >= 0 && magic < DM_N, "a Document metadata getter was installed with a magic that is not a "
                                       "member index — the magic IS the index into the one member X-list");
    switch (magic) {
    /* §3.1.4: "The referrer attribute must return the document's referrer.", which is a source (declared in _init) where the
       attacker opens the document: its example is the referrer of the run's own navigation, or none where a person typed the
       address. */
    case DM_REFERRER:
        return dm_referrer(ctx, dom);
    /* §3.1.4's cookie GETTER, in the standard's own order: cookie-averse first, then the opaque-origin throw,
       then "the cookie-string for the document's URL for a 'non-HTTP' API".
       THE SOURCE IS MINTED PER READ, never once at the install — see the file header — and the AGENT-WIDE store
       does not change that by one line: the identity is `document.cookie`, the source a candidate run
       substitutes, and it is minted HERE, in the realm whose code made the read, out of a cookie-string computed
       for THIS document's URL. Two documents sharing a jar therefore share cookies and share nothing else: each
       read is its own concolic, carrying its own document's example. */
    case DM_COOKIE: {
        UrlRecord uri;
        JSValue str;

        if (!dm_cookie_request_uri(dom, &uri)) {
            url_record_free(&uri);
            return JS_NewStringLen(ctx, "", 0);
        }
        if (dm_origin_is_opaque(dom)) {
            url_record_free(&uri);
            return JS_ThrowDOMException(ctx, "SecurityError",
                                        "a document with an opaque origin has no cookies");
        }
        str = cookie_jar_cookie_string(ctx, &uri);
        url_record_free(&uri);
        /* The source is the jar's unknown remainder, the cookies no write of this path set, with no example
           bytes; the cookies the jar holds follow it as themselves, so a value set from an attacker source is
           that source's piece of the string the page parses. */
        {
            JSValue rest = concolic_source_wrap(ctx, "{document.cookie}", "document.cookie",
                                                idl_member_types("Document", "cookie"),
                                                JS_NewStringLen(ctx, "", 0));
            size_t n = 1;

            if (JS_IsString(str)) {
                const char *t = JS_ToCStringLen(ctx, &n, str);

                CHECK(t != NULL, "document.cookie: the cookie string could not be read back");
                JS_FreeCString(ctx, t);
            }
            if (n == 0) { JS_FreeValue(ctx, str); return rest; }
            /* RFC 6265bis-22 §5.8.3 step 6 puts "; " between the cookies a world delivers and those the jar holds.
               The unknown remainder spells its own, since it may be no cookie. */
            if (JS_IsString(rest)) {
                const char *held = JS_ToCStringLen(ctx, &n, rest);

                CHECK(held != NULL, "document.cookie: a delivered cookie could not be read back");
                JS_FreeCString(ctx, held);
                if (n) rest = concolic_string_concat(ctx, rest, JS_NewString(ctx, "; "));
            }
            return concolic_string_concat(ctx, rest, str);
        }
    }
    case DM_LAST_MODIFIED:
        return dm_last_modified(ctx);
    /* §3.1.5: "The readyState getter steps are to return this's current document readiness." It is the
       DOCUMENT's, so it is asked of the component that owns the load lifecycle rather than reflected into a
       property beside it — two statements of one fact is how they came apart. */
    default:
        DCHECK(magic == DM_READY_STATE, "a Document metadata getter reached a member with no case to answer it");
        return JS_NewString(ctx, document_readiness_of(lxb_dom_interface_node(dom)));
    }
}

/* The members' getter steps as one step machine, magic the member index. Its one stage rests before `referrer`,
   which reads the attacker source: the solver may ask for a snapshot standing before the read
   (concolic_source_cut_due), which the read waits for by yielding and asking again. Every other member reads at
   once. */
#define DM_GET_STAGES(X) \
    X(DM_GET_READ, "HTML §3.1.4 Resource metadata management: the attribute's getter steps")
enum { IDL_STEP_STAGE_BASE(DM_GET_STAGES) DM_GET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DM_GET_STEPS[] = { DM_GET_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* No state: the stage is the whole position, and the member is the magic. */
typedef struct { uint8_t unused; } DmGetState;

static void dm_get_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

static int dm_get_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                       JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    static const char *const SRCS[] = { DM_REFERRER_SRC };
    int magic = idl_step_magic(hdr);

    (void)st; (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == DM_GET_READ, "a Document metadata getter resumed into a stage §3.1.4 does not have");
    if (!dm_receiver(ctx, hdr->this_val)) return JS_STEP_ABRUPT;
    if (magic == DM_REFERRER && dm_referrer_is_attackers(dm_receiver(ctx, hdr->this_val)) &&
        concolic_source_cut_due(SRCS, 1))
        return JS_STEP_YIELD;
    *presult = js_doc_metadata(ctx, hdr->this_val, magic);
    return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const IdlStepDecl DM_GET_DECL = { dm_get_step, sizeof(DmGetState), dm_get_visit, NULL,
                                         "HTML §3.1.4 Document metadata attribute getters", DM_GET_STEPS };
/* Declared with g_id_cookie_set and given back with it, so they are valid exactly while it is. */
static int g_id_dm_get[DM_N];

/* §3.1.4's cookie SETTER. `attribute USVString cookie`, so the value is a real string by the time this runs —
   the declaration converted it, and a page's `toString` ran as a rest point of the conversion rather than
   inside this C activation. */
static JSValue js_doc_set_cookie(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_document_t *dom = dm_receiver(ctx, this_val);
    UrlRecord uri;

    (void)magic;
    if (!dom) return JS_EXCEPTION;
    if (!dm_cookie_request_uri(dom, &uri)) {                           /* "must do nothing" */
        url_record_free(&uri);
        return JS_UNDEFINED;
    }
    if (dm_origin_is_opaque(dom)) {
        url_record_free(&uri);
        return JS_ThrowDOMException(ctx, "SecurityError", "a document with an opaque origin has no cookies");
    }
    DCHECK(JS_IsString(val) || concolic_is(val),
           "document.cookie= reached the body unconverted — the IDL declaration is what converts it, and running "
           "the page's toString from here is the drive-to-completion the flow machinery exists to avoid");
    /* "act as it would when receiving a set-cookie-string for the document's URL via a 'non-HTTP' API". */
    cookie_jar_receive(ctx, &uri, val);
    url_record_free(&uri);
    return JS_UNDEFINED;
}

/* ---- the declaration and the per-realm install ------------------------------------------------------------ */

/* THIS COMPONENT'S NAME AS A CLAIMANT, spelled once. It is what solver/concolic.c's registry stores on each of
   the two rows below and what the release hands back, so the declaration and the release cannot name two
   different owners — which is the one way a give-back keyed by the claimant can go wrong, and the one way a
   literal typed out twice invites it to. It is `document_metadata` and not `document` because the CLAIM is
   this file's: §3.1.4's members are declared from document_init, but nothing in core/dom/document.c states
   what a browser does to an attacker's bytes on their way into a cookie or a referrer. */
#define DM_COMPONENT "document_metadata"

void document_metadata_init(JSContext *ctx)
{
    DCHECK(g_id_cookie_set < 0, "document_metadata_init ran twice — the setter's declaration and the two "
                                "sources are declared once per AGENT");
    /* A REFERRER is the attacker page's own URL, which the victim arrives from (Referrer Policy §8.3
       "Determine request's Referrer"), served under `unsafe-url` with the payload in its path. The page's
       address is parsed with URL §1.3's path percent-encode set — space, `"`, `#`, `<`, `>`, `?`, `^`, the
       backtick, `{` and `}` — and Chrome encodes `|` there too; `#` and `?` would end the path, so they arrive
       encoded as well. The apostrophe survives, which makes a JS-context breakout through a referrer real.
       Named residual: a backslash is not covered — in a special URL's path it becomes `/`, which no encode set
       states. The next diff gives the carrier a byte map for such a substitution. Its absence shows as a
       referrer PoC with a backslash that fires in the model and not in Chrome.
       A COOKIE is application state, not an attacker source: only the application's Set-Cookie or its own
       script writes the jar, so a finding rooted there is labelled with that precondition. The source is the
       cookies the observed jar lacks and its example is the empty string, so an arm against the example takes
       such a cookie as present (an assumption). */
    concolic_declare_source_state(DM_COMPONENT, "document.cookie", SRC_PRE_APPLICATION_STATE, ";");
    concolic_source_precondition_absent(DM_COMPONENT, "document.cookie");
    concolic_declare_source(DM_COMPONENT, DM_REFERRER_SRC, " \"#<>?^`{}|", 0, SRC_DELIVER_REFERRING_ADDRESS);
    /* §3.1.1's `attribute USVString cookie` — the only read-write member here, and its type is what performs
       §3.2.12's scalar value conversion before the body ever sees the string. */
    g_id_cookie_set = idl_setter_id(ctx, IDL_USVSTRING, false, js_doc_set_cookie, 0);
    for (int i = 0; i < DM_N; i++) g_id_dm_get[i] = idl_getter_id_step(ctx, &DM_GET_DECL, i);
}

void document_metadata_install(JSContext *ctx, JSValueConst proto)
{
    int i;

    DCHECK(g_id_cookie_set >= 0, "Document's metadata members were installed before they were declared — the "
                                 "declarations are the AGENT's and the installs are the REALM's");
    for (i = 0; i < DM_N; i++)
        idl_install_accessor_step(ctx, proto, DM_NAME[i], g_id_dm_get[i], i == DM_COOKIE ? g_id_cookie_set : -1);
}

/* RELEASED BY ITS DECLARER — §3.1.4's four members are declared from document_init, so document_agent_free
 * gives them back. The setter's pool entry is the whole of what a C static holds here: the accessors are each
 * REALM's, installed onto the prototype that goes with its context, and the per-realm cookie store goes with it.
 *
 * AND THE TWO ATTACKER SOURCES, WHICH ARE A CLAIM AND NOT A HANDLE. `document.cookie` and `document.referrer`
 * are declared into solver/concolic.c's source registry, whose STORAGE is that component's array and whose
 * CLAIM is this one's — core/platform.h's fourth paragraph exactly, and the reason the give-back is here
 * rather than a reset over there: a component that emptied the registry would be undoing a declaration it did
 * not make, and concolic_free's own assert would then say nothing about anybody. Given back at the release of
 * the component that owns the source, this file's declaration and this file's release are the two halves of
 * one statement, and the holder's assert is what says so.
 *
 * LAST, BECAUSE THE SOURCES ARE DECLARED FIRST and a release is the inverse of its declaration. Nothing here
 * reads either, so no dependency arranges it — which is exactly why it is worth writing the inverse anyway:
 * the day one of these lines does depend on the other, the order that survives is the one that was already
 * right for a reason rather than by accident. */
void document_metadata_free(void)
{
    DCHECK(g_id_cookie_set >= 0, "§3.1.4's members were released in an agent that never declared them");
    g_id_cookie_set = -1;
    for (int i = 0; i < DM_N; i++) g_id_dm_get[i] = -1;
    concolic_undeclare_sources(DM_COMPONENT);
}
