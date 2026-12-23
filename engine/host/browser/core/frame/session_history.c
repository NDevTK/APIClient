/* HTML §7.4.1's session history, §7.4.3's traversal, and the two synchronous history updates — §7.4.4's URL
   and history update steps and §7.4.2.3.3's navigate to a fragment — see session_history.h. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/dom/document.h"
#include "core/events/event_target.h"
#include "core/events/hash_change_event.h"
#include "core/events/pop_state_event.h"
#include "core/fetch/fetch.h"   /* Referrer Policy §3's policies, for §7.4.1.2's request referrer policy */
#include "core/frame/fragment_scroll.h"
#include "core/frame/document_abort.h"   /* the descendant navigables this agent holds */
#include "core/frame/navigable.h"
#include "core/frame/navigation.h"
#include "core/frame/session_history.h"
#include "core/frame/location.h"
#include "core/frame/viewport.h"
#include "core/layout/block_flow.h"   /* the drive loop the restore's viewport open asks under */
#include "solver/rest_unit.h"
#include "core/layout/layout_job.h"   /* §7.4.6.5's restore measures the viewport on a job */
#include "core/dom/perform_scroll.h"   /* ScrollRequest */
#include "core/frame/window_proxy.h"
#include "core/html/user_activation.h"   /* §7.2.6.10.4 inner step 8 asks a browser UI traversal's activation */
#include "core/idl_args.h"   /* the fragment door is a declared step member */
#include "core/realm.h"
#include "core/structured_clone.h"
#include "core/url/url.h"
#include "solver/concolic.h"   /* an entry's URL is an address value, a String or a derivation of unknown input */
#include "solver/endpoint.h"     /* …and the surface lists it */
#include "solver/route_seed.h"   /* §7.4.4 step 8 is where an application declares one of its own pages */
#include "solver/reclaim.h"
#include "solver/engine.h"   /* the presented instance states its applied history steps to the zone */

static JSClassID g_slot = JS_INVALID_CLASS_ID;

/* ---- §7.4.1.1's SESSION HISTORY ENTRY, and §7.4.1.2's DOCUMENT STATE -----------------------------------------
 *
 * Both are STRUCTS in the standard and both are ORDINARY JS OBJECTS here, for the reason session_history.h
 * gives: a struct a flow mutates has to ride that flow's COW delta, and a property write already does. Their
 * fields are named by these atoms and by nothing else, so a field the code reads and no builder writes is one
 * assertion away rather than a silent `undefined`.
 *
 * §7.4.1.1's SCROLL POSITION DATA is held (SH_E_SCROLLDATA); its PERSISTED USER STATE is optional and not held.
 * §7.4.6.5's save and restore are the only writer and reader of the first.
 *
 * THE NAVIGATION API'S THREE FIELDS ARE HELD, and they are §7.4.1.1's own rather than §7.2.6's: an entry has a
 * navigation API STATE (serialized, initially StructuredSerializeForStorage(UNDEFINED) — not null, which is
 * what the classic state's initial value is, and the difference is observable through `entry.getState()`), a
 * navigation API KEY and a navigation API ID. core/frame/navigation.c reads all three through the accessors at
 * the foot of this file and writes none of them directly. */
#define SH_E_STEP    "step"        /* a non-negative integer, or the string "pending" */
#define SH_E_URL     "url"
#define SH_E_URL_NAV "urlNavigationComponents" /* the URL's provenance per component (document_url_nav) */
#define SH_E_DOCSTATE "documentState"
#define SH_E_CLASSIC "classicState" /* serialized state — an ArrayBuffer of §2.7 bytes, never a live value */
/* THE SECOND SLOT BESIDE IT, AND IT IS WHAT MAKES A CONCOLIC ABLE TO CROSS THIS ENTRY AT ALL. core/
   structured_clone.c's write hook REFUSES a concolic reached from a value whose carrier is one ArrayBuffer with
   no second slot, by name, and names §7.2.5's pushState/replaceState and §7.2.6.6's updateCurrentEntry as the
   two paths that land here -- so `history.pushState({t: location.hash}, "")` aborted where a browser stores a
   string. §Solver makes a concolic a PRIMITIVE that stands for unknown external input, and §Security says a
   live JSValue crosses neither a park, a session nor an instance; an entry does all three. So the triple rides
   as DATA -- the source identity, the display shape and the example -- in the Array
   structured_serialize_transfer answers as `symbols`, and concolic_new rebuilds it where the bytes are read.
   JS_UNDEFINED IS A POSITIVE STATEMENT AND NOT A HOLE: it says the bytes were produced by an algorithm with no
   symbol slot at all -- structured_serialize, the plain entry -- which is the truth for every initial value,
   since §7.4.1.1's two are StructuredSerializeForStorage of a PRIMITIVE and §2.7.4's first arm cannot reach a
   concolic from one. structured_transfer_len already declares JS_UNDEFINED as an empty list, so the reader
   needs no second spelling for it. An EMPTY ARRAY would say the serializer looked and found none, which is a
   different fact and is what a `symbols` from the pair entry carries. */
#define SH_E_CLASSIC_SYM "classicStateSymbols"
#define SH_E_SCROLL  "scrollRestoration"
/* §7.4.1.1's scroll position data: null for none, or {x, y}, the viewport's position when it was saved. */
#define SH_E_SCROLLDATA "scrollPositionData"
#define SH_E_NAV_STATE "navigationState" /* §7.2.6's serialized state — an ArrayBuffer, never a live value */
/* ITS SYMBOL TABLE, for the same reason SH_E_CLASSIC_SYM has one and under the same three-state spelling:
   JS_UNDEFINED means the bytes came from the plain serializer and there is no table, an EMPTY ARRAY means the
   pair entry looked and the value held no concolic, and a non-empty one carries the triples a reference past
   the transfer list resolves out of. §7.2.6.6's updateCurrentEntry is the writer core/structured_clone.c's
   refusal names beside §7.2.5's, so this is the other half of that crash's population. */
#define SH_E_NAV_SYM "navigationStateSymbols"
#define SH_E_NAV_KEY   "navigationKey"
#define SH_E_NAV_ID    "navigationId"

/* §7.4.1.2's document state. Its `document` is a Document or null, and a DOCUMENT IS NAMED BY ITS ID here —
   the same id the world registry names documents by, which is what crosses an instance, a session and a park.
   A `JSContext *` is none of those things, which is the whole reason the name is the field. */
#define SH_D_DOC     "document"     /* the world-registry document id; -1 for §7.4.1.2's null document */
#define SH_D_ORIGIN  "origin"
#define SH_D_EVER    "everPopulated"
/* §7.4.1.2 "Document state"'s RESOURCE, verbatim: "a resource, a string, POST resource or null, initially
   null", with the section's own note beside it — "a string is treated as HTML. It's used to store the source
   of an iframe srcdoc document". THE TYPE LIST ADMITS A STRING and that is the arm this holds; the POST
   RESOURCE arm is not held, because §4.10.22's form submission is its only producer and this build has none —
   which is the same sentence session_history_is_fragment_navigation's own note makes about the first conjunct
   of §7.4.2.2's same-document test, and a field whose second arm has no writer would be a second absence with
   no meaning.
   JS_NULL IS THE ABSENCE AND THE EMPTY STRING IS A DESTINATION. `<iframe srcdoc="">` specifies the attribute,
   so §4.8.5's step 1 carries a real empty string and §7.4.5 takes its SRCDOC constructor over it; an absent
   resource takes the fetching constructor instead. The two are therefore told apart by the SLOT (JS_IsString)
   and never by the string's length, which is the rule core/frame/navigable.c states at the job's own slot. */
#define SH_D_RESOURCE "resource"
/* §7.4.1.2's REQUEST REFERRER POLICY: "a referrer policy, initially the default referrer policy", the policy
   §7.4.5 fetches this entry's document with, which §7.4.3's reload re-populates the entry under. */
#define SH_D_REQUEST_REFERRER_POLICY "requestReferrerPolicy"

/* ---- the per-realm record: one navigable's session history ----------------------------------------------------
 *
 * `entries` is this navigable's session history entries (§7.4.1.4): a traversable's own, or a child navigable's
 * nested history (§7.4.1.2), held here and not in its parent entry's document state. `active`, `current`, `latest`,
 * `state`, `length` and `index` are this navigable's and its Document's. `step` and `steps` are the traversable's and
 * are read off its record alone (sh_traversable_record). */
#define SH_R_ENTRIES "entries"
#define SH_R_STEP    "step"    /* the current session history step */
/* How many steps the traversable has: §7.4.1.4's used history steps are 0 to one less. The section collects them from
   the entries of every navigable; in Chrome 159.0.8154.112 a step stays when the frame that pushed it is removed. */
#define SH_R_STEPS   "steps"
#define SH_R_ACTIVE  "active"
/* §7.4.6.1's "set navigable's CURRENT session history entry to targetEntry" — a SECOND entry beside the active
   one, and the two are different things whenever a traversal is in flight. The standard's own worked example
   says why they cannot be one field: `location.href = '#foo'` "synchronously changes the ACTIVE session history
   entry to a newly-created one … Note that this does not yet update the current session history entry, current
   session history step, or the session history entries list; those updates cannot be done synchronously, and
   instead must be done as part of the queued steps." So the ACTIVE entry is what the document is showing and
   what §7.2.5's `state` and `scrollRestoration` read; the CURRENT entry is where the traversable has decided the
   navigable is going, and §7.4.1.4's get-all-navigables-whose-current-session-history-entry-will-change is the
   algorithm that reads it. */
#define SH_R_CURRENT "current"
#define SH_R_LATEST  "latest"
#define SH_R_STATE   "state"
#define SH_R_LENGTH  "length"
#define SH_R_INDEX   "index"
/* THE COUNTER §7.4.1.1's "generate a random UUID" IS ANSWERED FROM — see session_history.h for why a counter
   and not a draw. It is on the RECORD rather than in a C static for the reason core/file/blob.c's mint counter
   is: a static is one number for the whole agent, so two arms of a fork minting an entry at the same source
   line would get DIFFERENT keys, which is precisely what the determinism exists to prevent. */
#define SH_R_UUID    "uuidCounter"
#define SH_R_KEPT    "keptScroll"   /* the {x, y} the Document's load scrolls to (session_history_kept_scroll) */

static void sh_list_put(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v);

static JSValue sh_record(JSContext *ctx)
{
    JSValue rec = realm_value_get(ctx, g_slot);

    DCHECK(JS_IsObject(rec), "a realm answered for its §7.4.1 session history with no record — the record is "
                             "built with the realm by session_history_install_realm");
    return rec;
}

/* ---- INFRA's list operations over a JS Array, as §6.6.7's autofocus candidates already spell them ----------- */

static uint32_t list_len(JSContext *ctx, JSValueConst list)
{
    JSValue len = JS_GetPropertyStr(ctx, list, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    return n;
}

static void list_truncate(JSContext *ctx, JSValueConst list, uint32_t n)
{
    JS_SetPropertyStr(ctx, list, "length", JS_NewUint32(ctx, n));
}

/* ---- reading a record's fields ------------------------------------------------------------------------------ */

static uint32_t rec_uint(JSContext *ctx, JSValueConst rec, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, rec, name);
    uint32_t n = 0;

    DCHECK(JS_IsNumber(v), "a §7.4.1 record field that is a non-negative integer held something else — every "
                           "writer of these fields is in this file and every one of them writes a number");
    JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

static void rec_set_uint(JSContext *ctx, JSValueConst rec, const char *name, uint32_t n)
{
    JS_SetPropertyStr(ctx, rec, name, JS_NewUint32(ctx, n));
}

/* ---- the traversable, and the navigables under it --------------------------------------------------------------- */

/* The realm of the active Document of this realm's navigable's traversable (§7.3.1.2), climbing while the parent is a
   navigable this agent holds.
   Named residual. Not covered: a navigable whose parent another instance holds, which is taken for the traversable
   here. Next diff builds: a push, a replace and a traversal routed to the traversable's instance, whose answer sets
   the length and index. Absence shows as: `history.length` in a cross-origin frame counting its own entries alone. */
static JSContext *sh_traversable_realm(JSContext *ctx)
{
    JSValue nav = JS_DupValue(ctx, document_window_proxy(ctx));
    JSContext *realm = ctx;

    while (window_proxy_is(nav) && !window_proxy_parent_is_peer(nav)) {
        JSValue up = window_proxy_parent_navigable(ctx, nav);

        JS_FreeValue(ctx, nav);
        nav = up;
        if (!window_proxy_is(nav) || window_proxy_is_remote(nav) || !window_proxy_materialized(nav)) break;
        realm = window_proxy_realm(ctx, nav);
    }
    JS_FreeValue(ctx, nav);
    return realm;
}

/* The traversable's record. Owned. */
static JSValue sh_traversable_record(JSContext *ctx) { return sh_record(sh_traversable_realm(ctx)); }

/* The WindowProxies of the navigables one history step changes, as an Array (owned): the traversable's, then its
   descendants' whose active Document this agent holds, in tree order. One no read has materialized holds its initial
   about:blank, whose one entry no step changes. */
static JSValue sh_navigables(JSContext *ctx)
{
    JSContext *top = sh_traversable_realm(ctx);
    JSValue out = JS_NewArray(ctx), kids = document_descendant_navigables(ctx, top);
    uint32_t n = list_len(ctx, kids), i;

    CHECK(!JS_IsException(out), "session history: OOM listing a traversable's navigables");
    sh_list_put(ctx, out, 0, JS_DupValue(ctx, document_window_proxy(top)));
    for (i = 0; i < n; i++) sh_list_put(ctx, out, i + 1, JS_GetPropertyUint32(ctx, kids, i));
    JS_FreeValue(ctx, kids);
    return out;
}

/* Navigable `i` of that list as its active Document's realm. */
static JSContext *sh_navigable_at(JSContext *ctx, JSValueConst navigables, uint32_t i)
{
    JSValue nav = JS_GetPropertyUint32(ctx, navigables, i);
    JSContext *realm;

    DCHECK(window_proxy_is(nav), "a traversable's navigables hold something that is no WindowProxy");
    realm = window_proxy_realm(ctx, nav);
    JS_FreeValue(ctx, nav);
    return realm;
}

/* §7.4.1.4's get session history entries, for this realm's navigable. Owned. */
static JSValue sh_entries(JSContext *ctx)
{
    JSValue rec = sh_record(ctx), list = JS_GetPropertyStr(ctx, rec, SH_R_ENTRIES);

    JS_FreeValue(ctx, rec);
    DCHECK(JS_IsArray(list), "§7.4.1.1 \"Session history entries\"' list held something that is not a list");
    return list;
}

/* ---- §7.4.1.1's entry, and §7.4.1.2's document state --------------------------------------------------------- */

/* SERIALIZED STATE IS BYTES, NEVER A LIVE VALUE — the same rule a cross-document message is carried under, and
   here for the same three reasons: an entry parks to the IDB cold tier, resumes in a later session, and is read
   back by a DESERIALIZE that must produce a fresh object graph in the reading realm each time. An ArrayBuffer
   is what carries bytes through all three for free. `d` is BORROWED; this copies. */
static JSValue sh_state_buffer(JSContext *ctx, const StructuredData *d)
{
    JSValue buf;

    DCHECK(d != NULL && d->buf != NULL, "§7.4.1.1's serialized state was built from no bytes — the initial "
                                        "value is StructuredSerializeForStorage(null), which is bytes, so an "
                                        "entry never legitimately holds nothing");
    buf = JS_NewArrayBufferCopy(ctx, d->buf, d->len);
    CHECK(!JS_IsException(buf), "session history: an entry's serialized state could not be allocated");
    return buf;
}

/* §2.7's StructuredSerializeForStorage of a PRIMITIVE — §7.4.1.1's two initial values, and they are two
   DIFFERENT primitives: the classic history API state starts at serialized NULL and the navigation API state
   at serialized UNDEFINED. The difference is observable (`history.state` is null on a fresh document while
   `navigation.currentEntry.getState()` is undefined), which is why this takes the value rather than baking one
   in. `out` is the caller's to free with structured_data_free. */
static void sh_serialize_primitive(JSContext *ctx, JSValueConst v, StructuredData *out)
{
    int r = structured_serialize(ctx, v, out);

    DCHECK(JS_IsNull(v) || JS_IsUndefined(v),
           "§7.4.1.1's initial serialized states are null and undefined and this is neither — a value that can "
           "run the page's code has no business being serialized from a plain C call");
    CHECK(r == 0, "session history: StructuredSerializeForStorage of a primitive failed — null and undefined "
                  "are serializable by every clause of §2.7, so a refusal here is the serializer being unable "
                  "to allocate");
}

/* §7.4.1.2's DOCUMENT STATE for the Document of `ctx`. Its `ever populated` is TRUE: this engine's Documents
   are built from a completed parse, so a document state exists only once its document does. */
static JSValue sh_document_state_new(JSContext *ctx)
{
    JSValueConst proxy = document_window_proxy(ctx);
    const Origin *origin = window_proxy_origin(proxy);
    JSValue ds = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(ds), "session history: a §7.4.1.2 document state could not be allocated");
    JS_SetPropertyStr(ctx, ds, SH_D_DOC, JS_NewUint32(ctx, document_doc(ctx)));
    /* §7.4.1.2's origin is "the origin that we set about:-schemed Documents' origin to … also used to compare
       the origin before and after the session history entry is repopulated". The navigable's active document's
       origin IS that origin, and window_proxy is the one place this engine holds it. IT IS STORED AS A HANDLE
       — a §7.1.1 origin is a record whose first comparison step is IDENTITY, so an entry that kept only the
       serialization could not tell one opaque origin from another and would break exactly the run of
       about:-schemed entries this field exists for. */
    JS_SetPropertyStr(ctx, ds, SH_D_ORIGIN, JS_NewUint32(ctx, origin_id(origin)));
    JS_SetPropertyStr(ctx, ds, SH_D_EVER, JS_TRUE);
    /* §7.4.1.2's RESOURCE AT ITS INITIAL VALUE, WRITTEN RATHER THAN LEFT OFF. The load that carried one fills
       it through session_history_set_active_entry_resource the moment this entry exists; a slot never written
       would answer `undefined`, which is a THIRD state neither reader can tell from the null — and the reader
       that matters is §7.4.5's arm choice, where the two answers are two different constructors. */
    JS_SetPropertyStr(ctx, ds, SH_D_RESOURCE, JS_NULL);
    JS_SetPropertyStr(ctx, ds, SH_D_REQUEST_REFERRER_POLICY, JS_NewString(ctx, "strict-origin-when-cross-origin"));
    return ds;
}

/* §7.4.1.1's "the result of GENERATING A RANDOM UUID", answered deterministically — see session_history.h for
   why, and core/file/blob.c for the same rule stated where it was first paid for. The shape is a version-4
   UUID's, because a page reads these as opaque UUID strings and some of them validate the shape; what fills it
   is this DOCUMENT's id and a counter on the per-realm record, which makes it unique by construction across
   every entry of every document in the agent rather than unique with high probability. OWNED. */
static JSValue sh_mint_uuid(JSContext *ctx)
{
    JSValue rec = sh_record(ctx);
    uint32_t n = rec_uint(ctx, rec, SH_R_UUID);
    char buf[40];

    rec_set_uint(ctx, rec, SH_R_UUID, n + 1);
    JS_FreeValue(ctx, rec);
    snprintf(buf, sizeof buf, "%08x-0000-4000-8000-%012x", (unsigned)document_doc(ctx), (unsigned)n);
    return JS_NewString(ctx, buf);
}

/* §7.4.1.1's "a session history entry is a struct with the following items", built with the seven this engine
   holds. `url` (an address value, core/dom/document.h's document_url_value), `doc_state`, `classic`, `classic_sym`,
   `nav_state` and `nav_sym` are CONSUMED; `scroll` is copied. The KEY and the ID
   are minted here and are never arguments: §7.4.4's new entry takes neither from the entry it replaces, and
   §7.4.2.3.1's cross-document finalize — the one algorithm that DOES carry a key across — is not in this build
   (see sh_finalize_same_document_navigation). */
static JSValue sh_entry_new(JSContext *ctx, JSValue url, unsigned url_nav, JSValue doc_state, JSValue classic,
                            JSValue classic_sym, JSValue nav_state, JSValue nav_sym, const char *scroll)
{
    JSValue e = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(e), "session history: a §7.4.1.1 entry could not be allocated");
    DCHECK(JS_IsString(url) || concolic_is(url),
           "a §7.4.1.1 entry was built with a URL that is no address value — every caller hands the address the "
           "Document holds or the one §7.4.4 or §7.4.2.3.3 computed, a String or a derivation of unknown input");
    /* "step, a non-negative integer or 'pending', initially 'pending'" — the string, because a number that
       means "not a number yet" is a sentinel the assertions below could not tell from a real step. */
    JS_SetPropertyStr(ctx, e, SH_E_STEP, JS_NewString(ctx, "pending"));
    /* The value, so a traversal back to this entry installs the address the page computed with its domain. */
    JS_SetPropertyStr(ctx, e, SH_E_URL, url);
    /* The URL's provenance per component, which a traversal installs with it: the entry the navigation built
       holds the navigation's components, and one a page write built holds the page's. */
    JS_SetPropertyStr(ctx, e, SH_E_URL_NAV, JS_NewUint32(ctx, url_nav));
    JS_SetPropertyStr(ctx, e, SH_E_DOCSTATE, doc_state);
    JS_SetPropertyStr(ctx, e, SH_E_CLASSIC, classic);
    /* CONSUMED LIKE THE BYTES IT BELONGS TO, and written on EVERY entry rather than only where there is
       something to say: a slot some entries carry and others do not is read by `JS_GetPropertyStr` as
       `undefined` either way, so the reader could not tell an entry built before this field from one whose
       serializer found no symbols -- and those are the two states the three-state spelling above separates. */
    JS_SetPropertyStr(ctx, e, SH_E_CLASSIC_SYM, classic_sym);
    JS_SetPropertyStr(ctx, e, SH_E_NAV_STATE, nav_state);
    JS_SetPropertyStr(ctx, e, SH_E_NAV_SYM, nav_sym);   /* CONSUMED, and written on every entry */
    JS_SetPropertyStr(ctx, e, SH_E_NAV_KEY, sh_mint_uuid(ctx));
    JS_SetPropertyStr(ctx, e, SH_E_NAV_ID, sh_mint_uuid(ctx));
    JS_SetPropertyStr(ctx, e, SH_E_SCROLL, JS_NewString(ctx, scroll));
    JS_SetPropertyStr(ctx, e, SH_E_SCROLLDATA, JS_NULL);
    return e;
}

/* THE NAVIGABLE'S ACTIVE SESSION HISTORY ENTRY. OWNED. */
static JSValue sh_active_entry(JSContext *ctx)
{
    JSValue rec = sh_record(ctx), e = JS_GetPropertyStr(ctx, rec, SH_R_ACTIVE);

    JS_FreeValue(ctx, rec);
    DCHECK(JS_IsObject(e),
           "a navigable answered for its ACTIVE SESSION HISTORY ENTRY with nothing — every navigable has one "
           "from the moment its Document is installed (session_history_install_document), so a realm that has "
           "a Document and no active entry never ran that install");
    return e;
}

static uint32_t sh_entry_step(JSContext *ctx, JSValueConst e)
{
    JSValue v = JS_GetPropertyStr(ctx, e, SH_E_STEP);
    uint32_t n = 0;

    DCHECK(JS_IsNumber(v), "a session history entry's step was read while it was still \"pending\" — §7.4.2.3.3's "
                           "finalize-a-same-document-navigation is what assigns one, and it runs before any "
                           "algorithm that indexes by step");
    JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

/* IS THIS ENTRY'S §7.4.1.2 DOCUMENT STATE NAMING THIS REALM'S DOCUMENT — the question §7.4.6.1 asks twice, as
   "targetEntry's document is null" (a traversal that must fetch) and "targetEntry's document is equal to
   displayedDocument" (a traversal that unloads nothing). A document state names its document BY ID here — see
   SH_D_DOC — and -1 is §7.4.1.2's null document, which no id equals because a minted id is non-negative. */
static bool sh_entry_is_this_document(JSContext *ctx, JSValueConst e)
{
    JSValue ds = JS_GetPropertyStr(ctx, e, SH_E_DOCSTATE);
    JSValue d;
    uint32_t id = 0;
    bool same;

    DCHECK(JS_IsObject(ds), "a session history entry held no §7.4.1.2 document state");
    d = JS_GetPropertyStr(ctx, ds, SH_D_DOC);
    DCHECK(JS_IsNumber(d), "a §7.4.1.2 document state's document is not an id — the world registry names "
                           "documents by id, and that name is the field because it is what crosses an "
                           "instance, a session and a park");
    JS_ToUint32(ctx, &id, d);
    same = id == document_doc(ctx);
    JS_FreeValue(ctx, d);
    JS_FreeValue(ctx, ds);
    return same;
}

/* §7.4.4 STEP 4's "document's IS INITIAL about:blank" — defined with the URL and history update steps below,
   and read by §7.4.6.1's activate-history-entry assertion above it. */
static bool sh_is_initial_about_blank(JSContext *ctx);

/* ---- §7.4.1.4's low-level operations -------------------------------------------------------------------------- */

/* The index in `entries` of the entry with the greatest step at most `step`, or -1. A navigable's entries are in the
   order of their steps: a push appends one past the current step, once later ones are cleared, and a replace keeps
   the step. */
static int64_t sh_target_index(JSContext *ctx, JSValueConst entries, uint32_t step)
{
    int64_t i = (int64_t)list_len(ctx, entries), at = -1;
    uint32_t after = UINT32_MAX;

    while (--i >= 0) {
        JSValue e = JS_GetPropertyUint32(ctx, entries, (uint32_t)i);
        uint32_t s = sh_entry_step(ctx, e);

        JS_FreeValue(ctx, e);
        DCHECKF(s < after, "a navigable's session history entries are out of the order of their steps: step %u stands "
                           "before step %u", s, after);
        after = s;
        if (at < 0 && s <= step) at = i;
#if !APICLIENT_DEV
        if (at >= 0) break;
#endif
    }
    return at;
}

/* Clear the forward session history: every entry of every navigable whose step is past `step`. A navigable created past
   it (sh_target_history_entry) keeps the entry it shows, which is at `step` from then on.
   Named residual. Not covered: the Navigation of a navigable other than the one that pushed, which keeps the wrappers
   of the entries it lost. Next diff builds: §7.2.6.4's update for each such navigable, with its `dispose` events.
   Absence shows as: `navigation.entries()` in a page whose frame pushed after a traversal back counting entries the
   traversable no longer has, where Chrome 159.0.8154.112 drops them. */
static void sh_clear_forward(JSContext *ctx, uint32_t step)
{
    JSValue navigables = sh_navigables(ctx);
    uint32_t n = list_len(ctx, navigables), i;

    for (i = 0; i < n; i++) {
        JSContext *realm = sh_navigable_at(ctx, navigables, i);
        JSValue entries = sh_entries(realm);
        int64_t at = sh_target_index(ctx, entries, step);

        list_truncate(ctx, entries, (uint32_t)(at + 1));
        if (at < 0) {
            JSValue shown = sh_active_entry(realm);

            JS_SetPropertyStr(ctx, shown, SH_E_STEP, JS_NewUint32(ctx, step));
            sh_list_put(ctx, entries, 0, shown);   /* consumes it */
        }
        JS_FreeValue(ctx, entries);
    }
    JS_FreeValue(ctx, navigables);
}

/* Get the target history entry of this realm's navigable for `step`, owned, or null for a navigable created past that
   step, which has none: Chrome 159.0.8154.112 leaves such a frame as it is. */
static JSValue sh_target_history_entry(JSContext *ctx, uint32_t step)
{
    JSValue entries = sh_entries(ctx), e;
    int64_t at = sh_target_index(ctx, entries, step);

    e = at < 0 ? JS_NULL : JS_GetPropertyUint32(ctx, entries, (uint32_t)at);
    JS_FreeValue(ctx, entries);
    return e;
}

/* §7.4.6.1's get the history object length and index at the traversable's step `step`, set on the History object of
   every navigable under it. */
static void sh_set_length_and_index(JSContext *ctx, uint32_t step)
{
    JSValue trec = sh_traversable_record(ctx), navigables = sh_navigables(ctx);
    uint32_t length = rec_uint(ctx, trec, SH_R_STEPS), n = list_len(ctx, navigables), i;

    JS_FreeValue(ctx, trec);
    DCHECKF(step < length, "a traversable of %u steps stands at step %u", length, step);
    for (i = 0; i < n; i++) {
        JSContext *realm = sh_navigable_at(ctx, navigables, i);
        JSValue rec = sh_record(realm);

        rec_set_uint(realm, rec, SH_R_LENGTH, length);
        rec_set_uint(realm, rec, SH_R_INDEX, step);
        JS_FreeValue(realm, rec);
    }
    JS_FreeValue(ctx, navigables);
}

/* ---- §7.4.1.4's GET SESSION HISTORY ENTRIES FOR THE NAVIGATION API ------------------------------------------
 *
 * IT IS NOT THE ENTRIES LIST. The navigation API sees only the SAME-ORIGIN CONTIGUOUS RUN around the entry the
 * document is at: the algorithm starts at the entry with the greatest step less than or equal to targetStep,
 * walks BACKWARDS while each entry's document state's origin is same origin with that one's and stops at the
 * first that is not, then walks FORWARDS the same way. That truncation is the whole reason §7.2.6.6's
 * `canGoBack` is documented as "there is a previous session history entry for this navigable, AND its document
 * state's origin is same origin with the current Document's" — a cross-origin entry two steps back is simply
 * not in the list, so an index of 0 already means there is nothing this API may go back to.
 *
 * EVERY ENTRY THIS BUILD CREATES SHARES ONE DOCUMENT STATE, so every origin in the run is this document's and
 * neither walk ever breaks — which makes the answer the whole list today and makes the origin comparison a
 * branch nothing yet takes. It is written anyway, because the first cross-document navigation puts an entry
 * with another origin in the middle of the list, and it compares against the STARTING entry's origin, which is
 * what the standard says and is not the same thing as this realm's.
 *
 * The answer is a new JS Array holding the entries themselves. OWNED. */

/* A §7.4.1.2 document state's ORIGIN. The slot holds the origin's HANDLE rather than its serialization, for
   the reason the standard's own wording gives — the field is "the origin that we set about:-schemed
   Documents' origin to … also used to COMPARE the origin before and after the entry is repopulated", and a
   comparison of origins is §7.1.1's algorithm, whose first step is identity. A serialization drops that.
   BORROWED: an origin lives for the agent (core/url/origin.h), so there is nothing here for the caller to
   free — which is why this no longer hands back a JSValue to hold. */
static const Origin *sh_entry_origin(JSContext *ctx, JSValueConst e)
{
    JSValue ds = JS_GetPropertyStr(ctx, e, SH_E_DOCSTATE);
    JSValue ov;
    uint32_t id = 0;
    int rc;

    DCHECK(JS_IsObject(ds), "a session history entry held no §7.4.1.2 document state");
    ov = JS_GetPropertyStr(ctx, ds, SH_D_ORIGIN);
    JS_FreeValue(ctx, ds);
    rc = JS_ToUint32(ctx, &id, ov);
    (void)rc;
    JS_FreeValue(ctx, ov);
    DCHECK(rc == 0 && id != 0, "a §7.4.1.2 document state held no origin handle — every entry is built by "
                               "sh_document_state_new, which writes one");
    return origin_by_id(id);
}

/* Element `i` of a list this file owns (a navigable's session history entries, a step list, a POST resource
   pair), written by [[DefineOwnProperty]] (ECMA-262 §7.3.6 CreateDataPropertyOrThrow): each is an Array of the
   page's realm, and a [[Set]] at or past its end consults %Array.prototype%, where a page may put a setter. The
   records the lists hold have a null prototype and need no such care. Takes `v`. */
static void sh_list_put(JSContext *ctx, JSValueConst list, uint32_t i, JSValue v)
{
    CHECK(JS_DefinePropertyValueUint32(ctx, list, i, v, JS_PROP_C_W_E) >= 0, "session history: OOM writing a list");
}

JSValue session_history_entries_for_navigation_api(JSContext *ctx)
{
    JSValue entries = sh_entries(ctx), trec = sh_traversable_record(ctx), out = JS_NewArray(ctx);
    JSValue start;
    uint32_t target_step, n, k = 0;
    int64_t from;
    const Origin *start_origin;
    int64_t i;

    CHECK(!JS_IsException(out), "session history: §7.4.1.4's navigation API entry list could not be allocated");
    target_step = rec_uint(ctx, trec, SH_R_STEP);
    JS_FreeValue(ctx, trec);
    n = list_len(ctx, entries);
    from = sh_target_index(ctx, entries, target_step);
    CHECK(from >= 0, "a Document's navigable has no session history entry at or before its traversable's step");
    start = JS_GetPropertyUint32(ctx, entries, (uint32_t)from);
    start_origin = sh_entry_origin(ctx, start);
    sh_list_put(ctx, out, k++, start);   /* CONSUMES start */
    /* The BACKWARD walk. The standard's condition is `while i > 0`, so the entry at index 0 is reached by the
       body when i is 1 and index 0 itself is never tested — written here as the same bound rather than as
       `i >= 0`, because the difference is one entry and it is the FIRST one. */
    for (i = from - 1; i > 0; i--) {
        JSValue e = JS_GetPropertyUint32(ctx, entries, (uint32_t)i);
        /* §7.1.1's SAME ORIGIN over two document states, decided on the RECORD — so two entries that share one
           opaque origin (an about:blank document and the document that created it) stay in one run, which a
           serialized comparison answered "different" for. */
        bool same = origin_same(sh_entry_origin(ctx, e), start_origin);
        uint32_t j;

        if (!same) { JS_FreeValue(ctx, e); break; }
        /* PREPEND — the list stays in session-history order, which is what makes §7.2.6.5's `index` mean what
           a page reads it as. A shift is what a prepend over an Array is; its length is the session history's
           and not anything one navigation grows. */
        for (j = k; j > 0; j--)
            sh_list_put(ctx, out, j, JS_GetPropertyUint32(ctx, out, j - 1));
        sh_list_put(ctx, out, 0, e);
        k++;
    }
    /* The FORWARD walk. */
    for (i = from + 1; i < (int64_t)n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, entries, (uint32_t)i);
        bool same = origin_same(sh_entry_origin(ctx, e), start_origin);

        if (!same) { JS_FreeValue(ctx, e); break; }
        sh_list_put(ctx, out, k++, e);
    }
    JS_FreeValue(ctx, entries);
    return out;
}

/* §7.4.3 steps 4.1 to 4.4: the step `delta` from the traversable's current one; false where there is none, which aborts
   the traversal. */
static bool sh_resolve_delta(JSContext *ctx, int32_t delta, uint32_t *ptarget_step)
{
    JSValue trec = sh_traversable_record(ctx);
    int64_t target = (int64_t)rec_uint(ctx, trec, SH_R_STEP) + (int64_t)delta;
    int64_t n = rec_uint(ctx, trec, SH_R_STEPS);

    JS_FreeValue(ctx, trec);
    if (target < 0 || target >= n) return false;
    *ptarget_step = (uint32_t)target;
    return true;
}

/* A session history entry's URL as bytes: the address value's (core/dom/document.c's document_address_example).
   OWNED — released with JS_FreeCString. */
static const char *sh_entry_url(JSContext *ctx, JSValueConst e)
{
    JSValue v = JS_GetPropertyStr(ctx, e, SH_E_URL);
    const char *s = document_address_example(ctx, v);

    JS_FreeValue(ctx, v);
    return s;
}

/* §7.4.6.2 step 6.4.5's "if oldURL's FRAGMENT is not equal to entry's URL's fragment". §4.1's fragment is a
   string OR NULL, and the two are distinct: `/a` has no fragment and `/a#` has the empty one, so a traversal
   between them DOES fire `hashchange`. A comparison that folded null into "" would silently drop that. */
static bool sh_fragment_equal(const char *a_url, const char *b_url)
{
    UrlRecord a, b;
    bool same;

    url_record_init(&a);
    url_record_init(&b);
    CHECK(url_parse(&a, a_url, strlen(a_url), NULL) && url_parse(&b, b_url, strlen(b_url), NULL),
          "session history: an entry's URL is not a URL — every writer of the field serialized a URL record");
    if (!a.fragment || !b.fragment) same = a.fragment == b.fragment;
    else                            same = strcmp(a.fragment, b.fragment) == 0;
    url_record_free(&a);
    url_record_free(&b);
    return same;
}

/* §7.4.2.2's THIRD AND FOURTH CONJUNCTS — see session_history.h for the other two and for why this is a
 * component rather than an `if` at a call site.
 *
 * THE THIRD IS URL §4.6 "URL equivalence" WITH EXCLUDE FRAGMENTS, and that algorithm is a comparison of
 * SERIALIZATIONS and of nothing else: "let serializedA be the result of serializing A, with exclude fragment
 * set to exclude fragments … return true if serializedA is serializedB; otherwise false". A field-by-field
 * comparison is a different predicate — it would call two records that serialize alike unequal whenever the
 * parser had a choice, and §4.6 exists precisely so that nobody makes that choice twice.
 *
 * THE FOURTH IS `url's fragment is NON-NULL`, and null is not the empty string: `/a` has no fragment and `/a#`
 * has the empty one. `location.href = "/a"` from `/a#x` therefore fails this conjunct and is a CROSS-DOCUMENT
 * navigation that re-fetches — which is what browsers do and what a folded comparison would silently turn into
 * a no-op. */
bool session_history_is_fragment_navigation(JSContext *ctx, const char *url)
{
    UrlRecord target, active;
    JSValue entry;
    const char *active_url;
    char *bare_target, *bare_active;
    bool same;

    DCHECK(g_slot != JS_INVALID_CLASS_ID, "§7.4.2.2's same-document test ran before session_history_init declared the record");
    DCHECK(url != NULL, "§7.4.2.2's same-document test was asked about no URL — its caller has a destination "
                        "or it is not navigating");
    url_record_init(&target);
    url_record_init(&active);
    CHECK(url_parse(&target, url, strlen(url), NULL),
          "session history: §7.4.2.2's destination is not a URL — every caller hands over a SERIALIZATION of a "
          "record the parser produced, and a serialized URL re-parses");
    entry = sh_active_entry(ctx);
    /* An address an attack opened is the entry's URL at the components it gave, which the entry holds the visit's bytes of. */
    if (document_url_nav(ctx) != 0) {
        JSValue opened = location_address_value(ctx);

        if (JS_IsString(opened)) { JS_FreeValue(ctx, entry); entry = opened; }
        else JS_FreeValue(ctx, opened);
    }
    active_url = JS_IsString(entry) ? JS_ToCString(ctx, entry) : sh_entry_url(ctx, entry);
    CHECK(active_url != NULL && url_parse(&active, active_url, strlen(active_url), NULL),
          "session history: the active entry's URL is not a URL — every writer of the field serialized a URL "
          "record");
    bare_target = url_serialize(&target, /*exclude_fragment*/ true);
    bare_active = url_serialize(&active, /*exclude_fragment*/ true);
    CHECK(bare_target && bare_active, "session history: a URL could not be serialized for §4.6's equivalence");
    same = strcmp(bare_target, bare_active) == 0 && target.fragment != NULL;
    free(bare_target);
    free(bare_active);
    JS_FreeCString(ctx, active_url);
    JS_FreeValue(ctx, entry);
    url_record_free(&target);
    url_record_free(&active);
    return same;
}

/* ---- §7.4.6's APPLY THE HISTORY STEP — ONE ALGORITHM, TWO ENTRY POINTS ---------------------------------------
 *
 * §7.4.6.1's apply-the-history-step is an enormous algorithm because it coordinates a traversable with every
 * descendant navigable that a traversal changes, populating them in parallel and synchronising back up. Its four
 * entry points — update-for-navigable-creation/destruction, apply-the-PUSH/REPLACE-history-step, apply-the-RELOAD
 * -history-step and apply-the-TRAVERSE-history-step — differ only in the five arguments they pass, and the
 * standard writes them as five one-line wrappers over the one algorithm for exactly that reason. TWO of them are
 * built here (push/replace and traverse) and they are ONE body, not two: a second implementation beside this one
 * is where the two would disagree about what a `pushState` inside a `popstate` handler does.
 *
 * WHAT SPLITS THE BODY IN HALF IS THE STANDARD'S OWN SPLIT, not this engine's. §7.4.6.1 queues the per-navigable
 * work as two tasks and says why: "this set of steps are split into two parts to allow synchronous navigations to
 * be processed before documents unload. State is stored in changingNavigableContinuations for the second part."
 * SessionHistoryApply IS that changing navigable continuation state — the standard's struct, with the
 * length/index and the previous entry the second half is also handed — and _begin and _finish are its two parts.
 *
 * ONLY ONE OF THE TWO HALVES CAN RUN THE PAGE'S CODE, and that is what lets a caller that cannot park still
 * reach the algorithm. A PUSH or a REPLACE takes the update-only exit — §7.4.4 synchronously set the navigable's
 * active session history entry to the new entry, so the algorithm's own test ("if displayedEntry is targetEntry
 * and targetEntry's document state's reload pending is false, set update-only to true and abort these steps")
 * holds, its note saying "this case occurs due to a synchronous navigation which already updated the active
 * session history entry" — and §7.4.6.2 then reaches neither the popstate branch nor the reactivate branch, which
 * is the standard's own explanation of why "popstate events fire for fragment navigations, but not for
 * history.pushState() calls". A TRAVERSAL takes the other exit and fires popstate at the page's listeners, which
 * is a DISPATCH and therefore a request the caller's machine parks on. So the entry points differ in whether
 * they can park, exactly as core/events/event_target.c's two reaches into §2.9 do, and the algorithm does not.
 *
 * WHERE THIS MACHINE RESTS. `stage` is on the continuation state rather than only on the step header because the
 * synchronous caller has no header and must still be told, by the same field, that the algorithm wants to park —
 * which it asserts against. The traversal machine copies it onto its header, so there is ONE declaration of the
 * rest points and the two cannot drift. There are THREE now: the traversal's own resolve, step 6.4.2's
 * navigation API update (which fires `currententrychange` and then `dispose` at each disposed entry, so the
 * walk inside it has its own sub-cursor) and step 6.4.3's popstate. */
#define SH_APPLY_STAGES(X)                                                                              \
    X(SH_APPLY_STEP,     "HTML §7.4.3 traverse the history by a delta steps 4.1-4.5 (get all used "      \
                         "history steps, resolve the delta, apply the traverse history step)")           \
    X(SH_APPLY_ACTIVATION, "HTML §7.2.6.10.4 inner navigate event firing algorithm step 8 (a browser UI " \
                         "traversal asks whether navigation's relevant global object has history-action " \
                         "activation)")                                                                   \
    X(SH_APPLY_NAVIGATE, "HTML §7.4.6.1 apply the history step step 5 (check if unloading is canceled: "  \
                         "fire a traverse navigate event at the traversable's active window's "           \
                         "navigation API)")                                                               \
    X(SH_APPLY_NAV,      "HTML §7.4.6.2 update document for history step application step 6.4.2 (update " \
                         "the navigation API entries for a same-document navigation: currententrychange, " \
                         "then dispose at each disposed entry)")                                          \
    X(SH_APPLY_POPSTATE, "HTML §7.4.6.2 update document for history step application step 6.4.3 (fire "  \
                         "an event named popstate at the document's relevant global object, using "      \
                         "PopStateEvent)")                                                                \
    X(SH_APPLY_RESTORE_OPEN, "HTML §7.4.6.2 step 6.4.4 (restore persisted state given entry: §7.4.6.5's "  \
                         "restore scroll position data, the viewport's box opened on a layout job)")      \
    X(SH_APPLY_RESTORE_AREA, "HTML §7.4.6.2 step 6.4.4 (restore scroll position data: CSSOM VIEW §4 "      \
                         "scroll() steps 7-13 over the viewport scrolling area measured under a resting " \
                         "drive)")
enum { SH_APPLY_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SH_APPLY_STEPS[] = { SH_APPLY_STAGES(JS_STEP_STAGE_LABEL) NULL };
/* ONE NAME FOR THE ALGORITHM THESE STAGES ARE STEPS OF. Three functions dispatch on this one stage list — the
   traversal machine's step, the apply's second half, and §7.4.6.2 — and the machine's definition names it a
   fourth time. Written out at each of them they are four statements of one fact, and the abort a
   STEP_DISPATCH raises would name a different algorithm depending on which of the three it came from. */
#define SH_APPLY_ALGORITHM "HTML §7.4.6.1 apply the history step, as the traversable's queued session history " \
                           "traversal steps"

/* §7.4.6.1's CHANGING NAVIGABLE CONTINUATION STATE is SessionHistoryApply, and it is DECLARED IN THE HEADER —
   see there for what its fields are and why. It moved out of this file when §7.4.2.3.3's fragment navigation
   became a machine a MEMBER hosts: §7.4.2.3.3 step 14 calls update-document-for-history-step-application, whose
   three rest points are this struct's `stage`, so the record has to be a field of a work record a caller
   outside this file declares. Nothing else about it changed, and every function below still takes it. */

static void sh_restore_history_object_state(JSContext *ctx, JSValueConst entry);

static void sh_apply_free(JSContext *ctx, SessionHistoryApply *a)
{
    int k;

    JS_FreeValue(ctx, a->target_entry);
    JS_FreeValue(ctx, a->displayed_entry);
    JS_FreeValue(ctx, a->old_url);
    JS_FreeValue(ctx, a->popstate);
    a->target_entry = a->displayed_entry = a->old_url = a->popstate = JS_UNDEFINED;
    STEP_CB_FOREACH(a->fire_cb, k) {
        JS_FreeValue(ctx, a->fire_cb[k]);
        a->fire_cb[k] = JS_UNDEFINED;
    }
    navigation_update_work_release(ctx, &a->nav);
    if (a->restore_job) layout_job_release(a->restore_job);
    a->restore_job = NULL;
}

/* The slots of a record a machine hosts, for that machine's visit: the traversal's and §7.4.2.3.3's. */
static void sh_apply_visit(JSContext *ctx, SessionHistoryApply *a, JSStepVisit *v)
{
    int k;

    v->val(ctx, &a->target_entry);
    v->val(ctx, &a->displayed_entry);
    v->val(ctx, &a->old_url);
    v->val(ctx, &a->popstate);
    STEP_CB_FOREACH(a->fire_cb, k)
        v->val(ctx, &a->fire_cb[k]);
    navigation_update_work_visit(ctx, &a->nav, v);
    v->tree(ctx, (void **)&a->restore_job, NULL, 0, &layout_job_step_ops);
}

/* HTML §7.4.6.5 "Persisted history entry state"'s save persisted state to a session history entry: "set the
 * scroll position data of entry to contain the scroll positions for all of entry's document's restorable
 * scrollable regions" (its viewport, and its scrollable regions other than navigable containers). The optional
 * persisted user state is not held. A realm with no viewport has no region to save, so the entry keeps none.
 * Named residual. Not covered: element scrollable regions; core/dom/perform_scroll.c refuses to move an
 * element's box, so each sits at its origin. Next diff builds: their positions in the data, keyed by element,
 * when element scrolling lands. Absence shows as: an element scrolled before a traversal back at its origin. */
static void sh_save_persisted_state(JSContext *ctx, JSValueConst entry)
{
    JSValue data;

    if (!viewport_exists(ctx)) return;
    data = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(data), "session history: §7.4.6.5's scroll position data could not be allocated");
    JS_SetPropertyStr(ctx, data, "x", JS_NewFloat64(ctx, viewport_window_scroll(ctx, false)));
    JS_SetPropertyStr(ctx, data, "y", JS_NewFloat64(ctx, viewport_window_scroll(ctx, true)));
    JS_SetPropertyStr(ctx, entry, SH_E_SCROLLDATA, data);
}

/* Entry `entry`, the zone's current one, stated to it (session_history.h).
 * Named residual. Not covered: the entry's navigation API key, ID and state, and the entries of the frames under the
 * traversable. Next diff builds: those fields and each frame's record beside this one's. Absence shows as:
 * `navigation.currentEntry.key` new after Back across instances, and a frame at its first address there. */
static void sh_state_entry(JSContext *ctx, JSValueConst entry)
{
    JSValue mode_v = JS_GetPropertyStr(ctx, entry, SH_E_SCROLL), data = JS_GetPropertyStr(ctx, entry, SH_E_SCROLLDATA);
    JSValue state = JS_GetPropertyStr(ctx, entry, SH_E_CLASSIC);
    const char *mode = JS_ToCString(ctx, mode_v);
    char at[2][32] = { "", "" }, *b64, *op;
    size_t len = 0, cap, n;
    uint8_t *bytes = JS_GetArrayBuffer(ctx, &len, state);

    CHECK(mode != NULL, "session history: an entry's scroll restoration mode could not be read");
    DCHECK(bytes != NULL, "§7.4.1.1's classic history API state held something that is not the serialized bytes");
    for (int k = 0; k < 2 && JS_IsObject(data); k++) {
        JSValue v = JS_GetPropertyStr(ctx, data, k == 0 ? "x" : "y");
        double d = 0;

        JS_ToFloat64(ctx, &d, v);
        snprintf(at[k], sizeof at[k], "%.17g", d);
    }
    cap = JS_Base64EncodedSize(len) + 1;
    b64 = malloc(cap);
    CHECK(b64 != NULL, "session history: OOM stating an entry to the zone");
    n = JS_Base64Encode(b64, cap, bytes, len);
    b64[n] = '\0';
    {
        const char *const fields[] = { mode, at[0], at[1], b64 };

        op = engine_notice_build("history.entry", fields, sizeof fields / sizeof fields[0]);
    }
    engine_host_notify(ctx, op);
    free(op);
    free(b64);
    JS_FreeCString(ctx, mode);
    JS_FreeValue(ctx, mode_v);
    JS_FreeValue(ctx, data);
    JS_FreeValue(ctx, state);
}

void session_history_state_active_entry(JSContext *ctx)
{
    JSValue entry;

    if (!engine_presents(ctx)) return;
    entry = sh_active_entry(ctx);
    sh_save_persisted_state(ctx, entry);
    sh_state_entry(ctx, entry);
    JS_FreeValue(ctx, entry);
}

/* §7.4.6.5's restore persisted state from a session history entry, up to the scroll itself: whether there is a
 * position to restore, written into `a` for the two restore stages. "If entry's scroll restoration mode is
 * 'auto', and [the] navigation API's suppress normal scroll restoration during ongoing navigation is false" —
 * that flag is false here in every world: its one true-writer is commit-a-navigate-event's "traverse" arm,
 * reached only through intercept(), which navigate_event_fire.c asserts is not installed. Restore scroll
 * position data's "has been scrolled by the user" is never set: nothing in this engine is a user scrolling a
 * document (no victim act scrolls). */
static bool sh_restore_persisted_state_begin(JSContext *ctx, SessionHistoryApply *a)
{
    JSValue mode = JS_GetPropertyStr(ctx, a->target_entry, SH_E_SCROLL);
    JSValue data = JS_GetPropertyStr(ctx, a->target_entry, SH_E_SCROLLDATA);
    const char *m = JS_ToCString(ctx, mode);
    bool restore;

    CHECK(m != NULL, "session history: an entry's scroll restoration mode could not be read");
    DCHECK(JS_IsNull(data) || JS_IsObject(data),
           "a session history entry's scroll position data is neither null nor the {x, y} record "
           "sh_save_persisted_state writes — every entry is built with null");
    restore = !strcmp(m, "auto") && JS_IsObject(data) && viewport_exists(ctx);
    if (restore) {
        JSValue x = JS_GetPropertyStr(ctx, data, "x"), y = JS_GetPropertyStr(ctx, data, "y");

        DCHECK(JS_IsNumber(x) && JS_IsNumber(y), "§7.4.6.5's scroll position data holds a position that is not "
                                                 "the two numbers the save wrote");
        JS_ToFloat64(ctx, &a->restore_x, x);
        JS_ToFloat64(ctx, &a->restore_y, y);
        DCHECK(a->restore_job == NULL, "§7.4.6.5's restore began with a layout job still held from another");
        a->restore_job = layout_job_take();
    }
    JS_FreeCString(ctx, m);
    JS_FreeValue(ctx, mode);
    JS_FreeValue(ctx, data);
    return restore;
}

/* §7.4.6.1's ACTIVATE HISTORY ENTRY for this navigable — reached only when update-only is false, which is only
 * ever a TRAVERSAL here.
 *
 * THE DOCUMENT'S ADDRESS MOVES WITH THE ACTIVE ENTRY, and the standard does not say so in this algorithm. That
 * is not a licence to leave it behind: §7.4.6.2 step 6.4.5 fires `hashchange` with its `newURL` "initialized to
 * the serialization of entry's URL", and §7.2.7.3 defines that attribute as "the URL of the session history
 * entry that IS NOW CURRENT" — so a Document whose address stayed at the old entry would hand a listener a
 * `newURL` its own `location.href` disagreed with, and §7.2.5's `state` and `scrollRestoration` (which read
 * through the ACTIVE entry) would answer for one entry while `location` answered for another. §7.4.4 step 8
 * sets the document's URL when an entry becomes active by a push or a replace; which entry is active is a fact
 * about the navigable, not about the route by which it got there.
 *
 * "MAKE ACTIVE newDocument" and "set the initial visibility state" are the two remaining steps, and both are
 * already true of this document: it never stopped being the navigable's active document (this is a SAME-document
 * traversal — _begin asserts it) and it never stopped being visible. */
static void sh_activate_history_entry(JSContext *ctx, JSValueConst entry)
{
    JSValue rec;

    {
        JSValue active = sh_active_entry(ctx);

        sh_save_persisted_state(ctx, active);   /* "save persisted state to the navigable's active session history entry" */
        if (engine_presents(ctx)) sh_state_entry(ctx, active);
        JS_FreeValue(ctx, active);
    }
    /* "Assert: newDocument's is initial about:blank is false, i.e., we never traverse back to the initial
       about:blank Document because it always gets replaced when we navigate away from it." */
    DCHECK(!sh_is_initial_about_blank(ctx),
           "§7.4.6.1's activate-history-entry asserts the entry's document is not the initial about:blank — an "
           "entry naming one is an entry §7.4.4 built before the navigable was ever navigated, and §7.4.4 step "
           "4 turns a push on such a document into a replace precisely so that no second entry can name it");
    rec = sh_record(ctx);
    JS_SetPropertyStr(ctx, rec, SH_R_ACTIVE, JS_DupValue(ctx, entry));
    JS_FreeValue(ctx, rec);
    /* The entry's URL is the address value its builder held, so an address the page computed comes back with
       its domain. */
    document_set_url(ctx, JS_GetPropertyStr(ctx, entry, SH_E_URL), rec_uint(ctx, entry, SH_E_URL_NAV));
}

/* ---- §7.4.6.2's UPDATE DOCUMENT FOR HISTORY STEP APPLICATION -------------------------------------------------
 *
 * Returns JS_STEP_CALL when it has parked on step 6.4.3's popstate dispatch (the caller returns it), or 0 when
 * the algorithm is finished. `in` is the dispatch's answer on re-entry.
 *
 * THE THREE BRANCHES THIS BUILD DOES NOT TAKE ARE EVALUATED, NOT DROPPED. documentIsNew is false because a
 * Document reaching this always has a latest entry (session_history_install_document gives it one before any
 * page script runs), so step 8's WebDriver BiDi branch and step 6.5's initialize-the-navigation-API-entries
 * branch are unreachable and say so — the latter is run at the document's install instead, which is where this
 * engine's collapsed populate-and-activate happens. Step 7's NavigationActivation branch has a REAL condition —
 * "navigationType is 'reload' or previousEntryForActivation's document is not document" — which is evaluated
 * here and is false for both callers, because neither a push/replace nor a same-document traversal changes the
 * document. */
static int sh_update_document_for_history_step(JSContext *ctx, JSStepHdr *hdr, SessionHistoryApply *a, JSValue in,
                                               JSValue **out_cb, int *out_argc)
{
    JSValue rec, latest, global;
    bool documents_entry_changed, more;
    int r;

    STEP_DISPATCH(SH_APPLY_STAGES, a->stage, SH_APPLY_ALGORITHM, JS_STEP_ABRUPT);

    /* The traversal machine rests at these two on its own header, before this record is begun. */
    STEP_ARM(SH_APPLY_ACTIVATION);
    STEP_ARM(SH_APPLY_NAVIGATE);
    DFAIL("§7.4.6.1's apply record was entered at step 5's navigate event stage, which only the traversal "
          "machine's header rests at, before sh_apply_history_step_begin starts this record");
    return JS_STEP_ABRUPT;

    STEP_ARM(SH_APPLY_STEP);
    rec = sh_record(ctx);
    latest = JS_GetPropertyStr(ctx, rec, SH_R_LATEST);
    /* STEP 1. */
    DCHECK(JS_IsObject(latest),
           "§7.4.6.2 step 1's documentIsNew is TRUE — a Document reached update-document-for-history-step-"
           "application with no LATEST ENTRY, which cannot happen while every Document gets one at install. "
           "Its branch is step 8: assert the during-loading navigation ID for WebDriver BiDi is not null, "
           "invoke WebDriver BiDi navigation committed, and TRY TO SCROLL TO THE FRAGMENT (§7.4.6.4)");
    /* STEP 2. */
    documents_entry_changed = JS_VALUE_GET_PTR(latest) != JS_VALUE_GET_PTR(a->target_entry);
    /* STEPS 3 AND 4 — the real values, replacing §7.4.4 step 6's "temporary best-guess" ones. */
    rec_set_uint(ctx, rec, SH_R_INDEX, a->index);
    rec_set_uint(ctx, rec, SH_R_LENGTH, a->length);
    /* STEP 5 is "let navigation be history's relevant global object's NAVIGATION API" — this realm's, which
       core/frame/navigation.c answers for; the two later steps that read it reach it through that component
       rather than holding one here. */
    if (!documents_entry_changed) {
        /* STEP 9: "otherwise, if documentsEntryChanged is false and doNotReactivate is false, REACTIVATE
           document". doNotReactivate is update-only, and the two are false together only when a Document comes
           back out of the back/forward cache — which needs a document that was deactivated rather than one that
           never stopped being active. */
        DCHECK(a->update_only,
               "§7.4.6.2 reached step 9 — documentsEntryChanged is false and doNotReactivate is false, which is "
               "a Document being RESTORED FROM BFCACHE. §7.4.6.2's REACTIVATE has to be written: reset every "
               "autofill=off form control, resume the suspended timer handles by the suspension's duration, "
               "restore persisted state, and run §7.2.6.4's UPDATE THE NAVIGATION API ENTRIES FOR REACTIVATION "
               "(core/frame/navigation.c holds its two siblings and names this one at its initialize)");
        JS_FreeValue(ctx, latest);
        JS_FreeValue(ctx, rec);
        /* `in` is a REQUEST'S ANSWER and every exit owns it: the dispatch below consumes it, so an exit that
           never reaches the dispatch releases it here. */
        JS_FreeValue(ctx, in);
        goto activation_branch;
    }
    /* STEP 6.1 — oldURL, read BEFORE step 6.2 replaces the latest entry, and held across the dispatch below
       because a `pushState` from a popstate listener replaces the latest entry again before step 6.4.5 reads
       the fragments. */
    a->old_url = JS_GetPropertyStr(ctx, latest, SH_E_URL);
    JS_FreeValue(ctx, latest);
    /* STEP 6.2. */
    JS_SetPropertyStr(ctx, rec, SH_R_LATEST, JS_DupValue(ctx, a->target_entry));
    JS_FreeValue(ctx, rec);
    /* STEP 6.3. */
    sh_restore_history_object_state(ctx, a->target_entry);
    /* STEP 6.4.1: "assert: navigationType is not null." */
    DCHECK(a->navigation_type != NULL,
           "§7.4.6.2 step 6.4.1 asserts a non-null NavigationType, and the only entry point that passes null is "
           "§7.4.6.1's update-for-navigable-creation/destruction — which never changes a document's entry");
    /* AND IT RETURNS RATHER THAN RUNNING ON. Step 6.4.1 ends here and step 6.4.2 is the next stage; a machine
       that assigns the stage and falls into the next arm has crossed a boundary the driver never saw, so the
       label would name a rest point the engine could not park at — which is the cap quickjs-step.h's
       JSTrampStepDef::steps refuses. JS_STEP_YIELD is what asks: the scheduler parks this traversal if a
       sibling flow outranks it and re-enters immediately if none does. `in` is this entry's request answer and
       nothing below has asked for one yet, so it is released here rather than carried across the rest point. */
    JS_FreeValue(ctx, in);
    STEP_GOTO(a->stage, SH_APPLY_NAV, &a->nav.phase, &a->fire_phase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(SH_APPLY_NAV);
    /* STEP 6.4.2: "UPDATE THE NAVIGATION API ENTRIES FOR A SAME-DOCUMENT NAVIGATION given navigation, entry
       and navigationType." IT RUNS THE PAGE'S CODE — `currententrychange` at the Navigation, then `dispose` at
       every entry the update threw away — so it is a request and this is where the traversal parks first. It
       runs BEFORE the popstate below, which is the standard's order and is observable: a `currententrychange`
       listener sees `navigation.currentEntry` already moved while `history.state` has just been restored. */
    r = navigation_update_entries_run(ctx, &a->nav, a->target_entry, a->navigation_type, in, out_cb, out_argc);
    if (r != 0) return r;
    in = JS_UNDEFINED;
    /* STEP 6.4.3 — the popstate event. `hasUAVisualTransition` is "true if a VISUAL TRANSITION, to display a
       cached rendered state of the latest entry, was done by the user agent"; this user agent performs none, so
       it is false — a computed answer about this agent and not a default. The `state` is the history object's,
       which step 6.3 has just deserialized into this realm, and it is handed over as the SAME object so that a
       listener's `e.state === history.state` holds. */
    {
        JSValue state = session_history_state(ctx);

        a->popstate = pop_state_event_new_to_fire(ctx, state, /*has_ua_visual_transition*/ false);
        JS_FreeValue(ctx, state);
        if (JS_IsException(a->popstate)) {
            a->popstate = JS_UNDEFINED;
            JS_FreeValue(ctx, in);
            return JS_STEP_ABRUPT;
        }
    }
    /* The event is minted in the stage that ENDS and the fire is the stage that begins, for the reason
       core/file/file_picker.c mints step 7.4's `dismissed` a stage early: the next arm is re-entered by its own
       request cursor on every resume of the dispatch, so anything it built itself it would build again. */
    STEP_GOTO(a->stage, SH_APPLY_POPSTATE, &a->nav.phase, &a->fire_phase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(SH_APPLY_POPSTATE);
    global = JS_GetGlobalObject(ctx);
    /* `popstate` is not cancelable, so there is no cancellation to read back — §2.9's answer is discarded the
       way DOM's fire-an-event discards it for every event no algorithm branches on. */
    r = event_target_fire_run(ctx, &a->fire_phase, STEP_CB(a->fire_cb), global, a->popstate, JS_UNDEFINED, in,
                              NULL, out_cb, out_argc);
    JS_FreeValue(ctx, global);
    if (r > 0) return r;
    JS_FreeValue(ctx, a->popstate);
    a->popstate = JS_UNDEFINED;
    /* STEP 6.4.4: "restore persisted state given entry". The restore is a scroll of the viewport, which CSSOM
       VIEW §4's steps 7 and 8 clamp into the scrolling area as laid out now, so it measures the viewport on a
       layout job across two stages, as window.scrollTo does (core/frame/viewport.c). */
    if (!sh_restore_persisted_state_begin(ctx, a)) goto hashchange;
    STEP_GOTO(a->stage, SH_APPLY_RESTORE_OPEN, &a->nav.phase, &a->fire_phase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(SH_APPLY_RESTORE_OPEN);
    JS_FreeValue(ctx, in);
    DCHECKF(hdr != NULL && a->restore_job != NULL,
            "§7.4.6.2 step 6.4.4's restore was reached with no machine header (%p) or no layout job (%p) — only a "
            "hosted machine reaches it, and sh_restore_persisted_state_begin made the job",
            (void *)hdr, (void *)a->restore_job);
    r = layout_job_fork(ctx, hdr, a->restore_job);
    if (r) return r;
    {
        LayoutJobDrive d;
        bool opened = false;

        rest_unit_begin(REST_UNIT_LAYOUT_WORK);
        layout_job_enter(a->restore_job);
        (void)layout_job_drive_begin_resting(&d);
        while (!opened && block_flow_drive_deferred(&d))
            opened = element_scrolling_measure_viewport_ask(&a->restore_m, ctx);
        layout_job_drive_end(&d);
        layout_job_leave(a->restore_job);
        rest_unit_end();
        if (layout_job_declined(a->restore_job)) {
            r = layout_job_fork(ctx, hdr, a->restore_job);
            return r ? r : JS_STEP_YIELD;
        }
        if (!opened) {
            layout_job_rested(a->restore_job);
            return JS_STEP_YIELD;
        }
    }
    STEP_GOTO(a->stage, SH_APPLY_RESTORE_AREA, &a->nav.phase, &a->fire_phase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(SH_APPLY_RESTORE_AREA);
    JS_FreeValue(ctx, in);
    r = layout_job_fork(ctx, hdr, a->restore_job);
    if (r) return r;
    layout_job_enter(a->restore_job);
    more = element_scrolling_measure_next(&a->restore_m);
    if (!more)
        viewport_scroll_measured(&a->restore_m, scroll_request_px(a->restore_x), scroll_request_px(a->restore_y),
                                 "auto");
    layout_job_leave(a->restore_job);
    if (layout_job_declined(a->restore_job)) {
        r = layout_job_fork(ctx, hdr, a->restore_job);
        return r ? r : JS_STEP_YIELD;
    }
    if (more) {
        layout_job_rested(a->restore_job);
        return JS_STEP_YIELD;
    }
    layout_job_release(a->restore_job);
    a->restore_job = NULL;
hashchange:
    /* STEP 6.4.5: "if oldURL's fragment is not equal to entry's URL's fragment, then QUEUE A GLOBAL TASK on the
       DOM MANIPULATION task source … to fire an event named hashchange … using HashChangeEvent, with the oldURL
       attribute initialized to the serialization of oldURL and the newURL attribute initialized to the
       serialization of entry's URL". QUEUED, unlike the popstate above — which is why this is the other reach
       into §2.9 (event_target_fire) and not a second request. */
    {
        const char *old_url = document_address_example(ctx, a->old_url), *new_url;
        JSValue new_url_value = JS_GetPropertyStr(ctx, a->target_entry, SH_E_URL);

        new_url = sh_entry_url(ctx, a->target_entry);
        if (!sh_fragment_equal(old_url, new_url)) {
            JSValue win = JS_GetGlobalObject(ctx);

            event_target_fire(ctx, win, hash_change_event_new_to_fire(ctx, a->old_url, new_url_value),
                              JS_UNDEFINED, TASK_SOURCE_DOM_MANIPULATION);   /* §7.4.6.2 queues this one */
            JS_FreeValue(ctx, win);
        }
        JS_FreeValue(ctx, new_url_value);
        JS_FreeCString(ctx, new_url);
        JS_FreeCString(ctx, old_url);
    }
activation_branch:
    /* STEP 7's condition, EVALUATED. Its third disjunct is "navigationType is 'reload' or
       previousEntryForActivation's DOCUMENT is not document" — and both callers here are same-document, so the
       branch is not entered. The moment a cross-document traversal or a reload exists it is. */
    DCHECK(strcmp(a->navigation_type, "reload") != 0 && sh_entry_is_this_document(ctx, a->displayed_entry),
           "§7.4.6.2 step 7 was reached with a previous entry belonging to ANOTHER Document, or with a reload — "
           "its body is §7.2.6.9's NAVIGATION ACTIVATION, an interface core/frame/navigation.c does not build "
           "(its `activation` member is absent for exactly this reason). Build NavigationActivation there — "
           "old entry, new entry, navigation type — and then here: create one in the navigation API's relevant "
           "realm if it has none, set its old entry from previousEntryForActivation's index in the entry list "
           "(or, for a \"replace\" from a same-origin non-initial-about:blank document, a fresh "
           "NavigationHistoryEntry over that entry), its new entry to navigation's current entry, and its "
           "navigation type to navigationType");
    /* AND THE ALGORITHM IS BACK AT ITS FIRST STEP. §7.4.6.2 is finished, so the record its caller carries names
       the step it would be re-entered at rather than the last one it rested at — which is what the traversal
       machine copies onto its header. The update-only exit reaches here already there, which STEP_GOTO admits:
       a write that changes nothing is not a transition. */
    STEP_GOTO(a->stage, SH_APPLY_STEP, &a->nav.phase, &a->fire_phase, NULL);
    return 0;
}

/* ---- §7.4.6.1's APPLY THE HISTORY STEP, first half --------------------------------------------------------- */

static void sh_apply_history_step_begin(JSContext *ctx, SessionHistoryApply *a, uint32_t step, const char *nav_type)
{
    JSValue trec = sh_traversable_record(ctx);
    int k;

    DCHECK(nav_type != NULL && (!strcmp(nav_type, "push") || !strcmp(nav_type, "replace") ||
                                !strcmp(nav_type, "traverse")),
           "§7.4.6.1 was entered with a NavigationType none of its entry points passes — the four are \"push\", "
           "\"replace\", \"reload\" and \"traverse\", and the two this component builds are the first, the "
           "second and the last");
    a->navigation_type = nav_type;
    a->stage = SH_APPLY_STEP;
    a->target_entry = a->displayed_entry = a->old_url = a->popstate = JS_UNDEFINED;
    a->fire_phase = 0;
    STEP_CB_FOREACH(a->fire_cb, k) a->fire_cb[k] = JS_UNDEFINED;
    navigation_update_work_start(&a->nav);
    a->restore_job = NULL;
    a->begin_step = rec_uint(ctx, trec, SH_R_STEP);

    /* Step 2's used step is the step: every step of a traversable is used (SH_R_STEPS). */
    a->target_step = step;
    a->length = rec_uint(ctx, trec, SH_R_STEPS);
    a->index = step;
    JS_FreeValue(ctx, trec);
    a->target_entry = sh_target_history_entry(ctx, step);
    CHECK(JS_IsObject(a->target_entry), "a history step was applied to a navigable that has no entry at or before it");
    /* Step 3's sandboxing check of the initiator and step 5's check if unloading is canceled are the traversal
       machine's (js_sh_traverse_step): a push or a replace passes neither an initiator nor checkForCancelation. */
    /* §7.4.6.1's "for each navigable of changingNavigables: SET NAVIGABLE'S CURRENT SESSION HISTORY ENTRY to
       targetEntry". It is set for BOTH exits — the update-only test below is about the ACTIVE entry, not this
       one — which is what makes §7.4.1.4's get-all-navigables-whose-current-entry-will-change answer correctly
       for the next application. */
    {
        JSValue rec = sh_record(ctx);
        JS_SetPropertyStr(ctx, rec, SH_R_CURRENT, JS_DupValue(ctx, a->target_entry));
        JS_FreeValue(ctx, rec);
    }
    /* The per-navigable job's FIRST half: "let displayedEntry be navigable's ACTIVE session history entry; let
       targetEntry be navigable's CURRENT session history entry" — and then the update-only test. There is no
       RELOAD PENDING on a document state here (nothing sets one: §7.4.3's reload is the only writer and this
       component installs no reload), so the test is the entry comparison alone. */
    a->displayed_entry = sh_active_entry(ctx);
    a->update_only = JS_VALUE_GET_PTR(a->displayed_entry) == JS_VALUE_GET_PTR(a->target_entry);
    if (!a->update_only) {
        JSValue ds = JS_GetPropertyStr(ctx, a->target_entry, SH_E_DOCSTATE);
        JSValue ever = JS_GetPropertyStr(ctx, ds, SH_D_EVER);

        /* The NavigationType switch. Only the traverse arm is reachable with update-only false: a push or a
           replace has already made its new entry the active one, which is the test just above. */
        DCHECK(!strcmp(a->navigation_type, "traverse"),
               "§7.4.6.1's per-navigable job took the CHANGING exit for a push or a replace — its switch then "
               "asserts that targetEntry's step is displayedEntry's step (replace) or displayedEntry's step + 1 "
               "(push) AND that the entry's document state's EVER POPULATED is false, which is a brand-new "
               "entry that no Document has been built for: §7.4.5's populate-a-session-history-entry is what "
               "would have to run");
        DCHECK(JS_ToBool(ctx, ever),
               "§7.4.6.1's \"traverse\" arm asserts targetEntry's document state's EVER POPULATED is true, and "
               "this entry's is false — an entry whose Document has never been built. §7.4.5's POPULATE THE "
               "HISTORY ENTRY'S DOCUMENT has to run for it: fetch the entry's URL, build the Document, and only "
               "then continue the traversal");
        JS_FreeValue(ctx, ever);
        JS_FreeValue(ctx, ds);
        /* "If targetEntry's DOCUMENT IS NULL, or targetEntry's document state's reload pending is true" — a
           CROSS-DOCUMENT traversal, which fetches. Every entry this component creates shares the ACTIVE entry's
           document state (§7.4.4 steps 1-3), so the document is this one and the traversal is same-document. */
        DCHECK(sh_entry_is_this_document(ctx, a->target_entry),
               "§7.4.6.1 reached a traversal whose target entry names ANOTHER Document — a CROSS-DOCUMENT "
               "traversal. It is the long half of the algorithm and none of it is here: §7.4.5's populate the "
               "history entry's document IN PARALLEL, then §7.4.6.1's DEACTIVATE (pageswap, unload-a-document-"
               "and-its-descendants, pagehide), then activate-history-entry over the new Document. Build it in "
               "this file beside the same-document path, driven from the same machine");
    }
}

/* ---- §7.4.6.1's APPLY THE HISTORY STEP, second half -------------------------------------------------------- */

/* The history step from `begin` to `step` applied to the presented traversable, stated to the zone, which keeps the
   traversable's entries across instances (`history.step`, its navigation type, the distance between the steps, the
   traversable's target entry's URL). The person's world forks nothing, so the steps reach the zone in the order
   applied. */
static void sh_notify_applied(JSContext *ctx, const char *navigation_type, uint32_t begin, uint32_t step)
{
    JSContext *top = sh_traversable_realm(ctx);
    JSValue target = sh_target_history_entry(top, step);
    char delta[16];
    const char *url = sh_entry_url(top, target);
    char *op;

    CHECK(url != NULL, "session history: OOM serializing an applied entry's URL for the zone");
    snprintf(delta, sizeof delta, "%lld", (long long)step - (long long)begin);
    {
        const char *const fields[] = { navigation_type, delta, url };

        op = engine_notice_build("history.step", fields, sizeof fields / sizeof fields[0]);
    }
    engine_host_notify(ctx, op);
    free(op);
    sh_state_entry(top, target);
    JS_FreeCString(ctx, url);
    JS_FreeValue(ctx, target);
}

/* §7.4.6.1's last steps, once every changing navigable is updated: the length and index of the navigables under the
   traversable, and its current step. */
static void sh_apply_history_step_done(JSContext *ctx, const char *navigation_type, uint32_t begin, uint32_t step)
{
    JSValue trec = sh_traversable_record(ctx);

    DCHECKF(rec_uint(ctx, trec, SH_R_STEP) == begin,
            "a history step from %u was applied while the traversable moved to %u — a listener it called pushed or "
            "traversed; build §7.4.1.3's session history traversal queue, which orders the two", begin,
            rec_uint(ctx, trec, SH_R_STEP));
    rec_set_uint(ctx, trec, SH_R_STEP, step);
    JS_FreeValue(ctx, trec);
    sh_set_length_and_index(ctx, step);
    if (engine_presents(sh_traversable_realm(ctx))) sh_notify_applied(ctx, navigation_type, begin, step);
}

static int sh_apply_history_step_finish(JSContext *ctx, JSStepHdr *hdr, SessionHistoryApply *a, JSValue in,
                                        JSValue **out_cb, int *out_argc)
{
    STEP_DISPATCH(SH_APPLY_STAGES, a->stage, SH_APPLY_ALGORITHM, JS_STEP_ABRUPT);

    /* The traversal machine rests at these two on its own header, before this record is begun. */
    STEP_ARM(SH_APPLY_ACTIVATION);
    STEP_ARM(SH_APPLY_NAVIGATE);
    DFAIL("§7.4.6.1's apply record was entered at step 5's navigate event stage, which only the traversal "
          "machine's header rests at, before sh_apply_history_step_begin starts this record");
    return JS_STEP_ABRUPT;

    STEP_ARM(SH_APPLY_STEP);
    {
        /* "If changingNavigableContinuation's update-only is true, OR targetEntry's document is
           displayedDocument: this is a SAME-DOCUMENT NAVIGATION, we proceed without unloading" — both hold, the
           second because _begin asserted the target entry names this Document. The other arm DEACTIVATES the
           displayed document, and _begin's assertion names what that needs.
           "afterPotentialUnloads: let previousEntry be navigable's ACTIVE SESSION HISTORY ENTRY" — read here
           rather than reused from _begin because that is where the standard reads it, and because reading it
           twice is what catches a second history step having been applied in between. */
        JSValue previous = sh_active_entry(ctx);
        bool same = JS_VALUE_GET_PTR(previous) == JS_VALUE_GET_PTR(a->displayed_entry);

        JS_FreeValue(ctx, previous);
        DCHECK(same,
               "§7.4.6.1's afterPotentialUnloads found the navigable's active session history entry is no "
               "longer the displayed entry its own first half recorded — a SECOND history step was applied "
               "across this one. §7.4.1.3's SESSION HISTORY TRAVERSAL QUEUE is what orders them (its algorithm "
               "set, its running-nested-apply-history-step flag, and §7.4.6.1's "
               "navigablesThatMustWaitBeforeHandlingSyncNavigation), and it has to be built for two "
               "applications to overlap");
        /* "If changingNavigableContinuation's update-only is false, then ACTIVATE HISTORY ENTRY targetEntry for
           navigable." */
        if (!a->update_only)
            sh_activate_history_entry(ctx, a->target_entry);
        /* "If targetEntry's document is equal to displayedDocument, then PERFORM updateDocument" — it is, so it
           runs here rather than as a queued task in the target document's realm. */
    }
    /* AND THE THREE ARMS SHARE THIS TAIL, which is `case A: case B: case C:` and reads as one: §7.4.6.2 IS the
       perform-updateDocument this step reaches, and the two later stages are rest points INSIDE it, so a resume
       at either of them re-enters the same call. The stage has not moved across the arms above, so no rest
       point is crossed by falling into it. */
    STEP_ARM(SH_APPLY_NAV);
    STEP_ARM(SH_APPLY_POPSTATE);
    STEP_ARM(SH_APPLY_RESTORE_OPEN);
    STEP_ARM(SH_APPLY_RESTORE_AREA);
    {
        int r = sh_update_document_for_history_step(ctx, hdr, a, in, out_cb, out_argc);

        /* Chrome 159.0.8154.112 also gives the document the target element of the entry's fragment, and moves no focus. */
        if (r == 0 && !a->update_only) fragment_scroll_traversed(ctx);
        return r;
    }
}

/* §7.4.6.1's APPLY THE PUSH/REPLACE HISTORY STEP: "return the result of applying the history step step to
   traversable given false, null, null, userInvolvement, and historyHandling". It is the entry point that CANNOT
   PARK, and the assertion below is what makes that safe rather than assumed: the update-only exit runs none of
   the page's code, which is the standard's own reason `popstate` does not fire for `pushState`. */
static void sh_apply_push_replace_history_step(JSContext *ctx, uint32_t target_step, const char *history_handling)
{
    SessionHistoryApply a;
    JSValue *cb = NULL;
    int cb_argc = 0, r;

    sh_apply_history_step_begin(ctx, &a, target_step, history_handling);
    DCHECK(a.update_only,
           "§7.4.6.1's apply-the-push/replace-history-step took the CHANGING exit — §7.4.4 step 10 sets the "
           "navigable's active session history entry to the new entry before §7.4.2.3.3's finalize reaches "
           "here, so the update-only test holds unless a second writer moved it");
    /* §7.4.6.2 step 2's documentsEntryChanged is false here, so its step 6.4.4 restore (the only stage that
       needs a machine header) is not reached and no header is passed. */
    {
        JSValue rec = sh_record(ctx), latest = JS_GetPropertyStr(ctx, rec, SH_R_LATEST);

        DCHECKF(JS_VALUE_GET_PTR(latest) == JS_VALUE_GET_PTR(a.target_entry),
                "§7.4.6.1's apply-the-push/replace-history-step reaches §7.4.6.2 with the document's latest entry "
                "(%s) not its target entry (%s), so documentsEntryChanged is true and step 6.4.4's restore would run "
                "with no machine to rest in — §7.4.4's URL and history update steps make the new entry the latest",
                JS_IsObject(latest) ? sh_entry_url(ctx, latest) : "none", sh_entry_url(ctx, a.target_entry));
        JS_FreeValue(ctx, latest);
        JS_FreeValue(ctx, rec);
    }
    r = sh_apply_history_step_finish(ctx, NULL, &a, JS_UNDEFINED, &cb, &cb_argc);
    DCHECK(r == 0,
           "§7.4.6.1's apply-the-push/replace-history-step PARKED — the update-only exit reached §7.4.6.2's "
           "popstate dispatch, which runs the page's listeners, and this entry point is a plain C algorithm "
           "called from §7.2.5's pushState with no flow to suspend. Either documentsEntryChanged became true "
           "for a push (which §7.4.4 step 10 forbids), or this call has to become a queued job on §7.4.1.3's "
           "SESSION HISTORY TRAVERSAL QUEUE like the traversal below");
    sh_apply_free(ctx, &a);
    sh_apply_history_step_done(ctx, history_handling, a.begin_step, target_step);
}

/* ---- §7.4.2.3.3's FINALIZE A SAME-DOCUMENT NAVIGATION ---------------------------------------------------------
 *
 * IT IS THE STEP THAT GIVES THE NEW ENTRY ITS PLACE IN THE LIST, and the standard runs it on the traversable's
 * SESSION HISTORY TRAVERSAL PARALLEL QUEUE, one turn later than the synchronous updates §7.4.4 makes. That
 * queue exists to serialise modifications that arrive from MULTIPLE EVENT LOOPS — §7.4.1.3: "this is especially
 * important due to how session history is influenced by all of the descendant navigables, and thus by multiple
 * event loops" — and its step 2 ("if targetNavigable's active session history entry is not targetEntry, then
 * return") is how a queued finalize discovers that a later synchronous navigation overtook it.
 *
 * Here the navigable and the traversable it is taken for (sh_traversable_realm) are one event loop, so no second
 * writer exists for the queue to order against and the finalize runs in the turn that made it. */
static void sh_finalize_same_document_navigation(JSContext *ctx, JSValueConst target_entry,
                                                 JSValueConst entry_to_replace, const char *history_handling)
{
    JSValue entries = sh_entries(ctx), trec = sh_traversable_record(ctx), active;
    uint32_t current, target_step;

    /* STEP 2 — the race resolver. It is an assertion rather than a return for the reason above: with one event
       loop nothing can have overtaken this, and a silent return would leave an entry that is the navigable's
       active one and is in no list. */
    active = sh_active_entry(ctx);
    DCHECK(JS_VALUE_GET_PTR(active) == JS_VALUE_GET_PTR(target_entry),
           "§7.4.2.3.3's finalize found the navigable's active session history entry is not the entry it was "
           "given — §7.4.4 set it in the same turn, so a second writer exists and the SESSION HISTORY TRAVERSAL "
           "PARALLEL QUEUE (§7.4.1.3) has to be built for these steps to be ordered against it");
    JS_FreeValue(ctx, active);

    current = rec_uint(ctx, trec, SH_R_STEP);
    if (JS_IsNull(entry_to_replace)) {
        /* STEP 5's FIRST BRANCH — a PUSH. Clearing the forward history first is what makes a push after a
           traversal discard the entries the page went back past, those of the other navigables included. */
        sh_clear_forward(ctx, current);
        target_step = current + 1;
        rec_set_uint(ctx, trec, SH_R_STEPS, target_step + 1);
        JS_SetPropertyStr(ctx, (JSValue)target_entry, SH_E_STEP, JS_NewUint32(ctx, target_step));
        sh_list_put(ctx, entries, list_len(ctx, entries), JS_DupValue(ctx, target_entry));
    } else {
        /* STEP 5's second branch, a replace: the new entry takes the replaced one's place and its step. */
        uint32_t n = list_len(ctx, entries), i, at = n;

        for (i = 0; i < n; i++) {
            JSValue e = JS_GetPropertyUint32(ctx, entries, i);
            bool same = JS_VALUE_GET_PTR(e) == JS_VALUE_GET_PTR(entry_to_replace);

            JS_FreeValue(ctx, e);
            if (same) { at = i; break; }
        }
        DCHECK(at < n, "§7.4.2.3.3's finalize was told to replace an entry that is not in the navigable's "
                       "session history entries — the entry to replace is the ACTIVE one, and an active entry "
                       "that is in no list is an entry §7.4.4 appended nowhere");
        target_step = sh_entry_step(ctx, entry_to_replace);
        JS_SetPropertyStr(ctx, (JSValue)target_entry, SH_E_STEP, JS_NewUint32(ctx, target_step));
        sh_list_put(ctx, entries, at, JS_DupValue(ctx, target_entry));
        /* THE NAVIGATION API KEY IS NOT CARRIED ACROSS, and that is the standard's own asymmetry rather than an
           omission here: §7.4.2.3.1's finalize-a-CROSS-document-navigation has the line ("if historyEntry's
           document state's origin is same origin with entryToReplace's … set historyEntry's navigation API key
           to entryToReplace's navigation API key") and §7.4.2.3.3's finalize — this one, the one a
           `replaceState` reaches — does not. So `replaceState` mints a fresh key, which is what the spec text
           says and what a reader coming from §7.2.6.5's prose about keys surviving a replace will not expect.
           Checked against the standard, not inferred; do not "fix" it without the line to point at. */
        /* "Set targetStep to traversable's current session history step" — a replace does not move it. */
        target_step = current;
    }
    JS_FreeValue(ctx, trec);
    JS_FreeValue(ctx, entries);
    /* STEP 6, "done even for replace navigations, as it resolves race conditions across multiple synchronous
       navigations". The HISTORY HANDLING travels with it because §7.4.6.1's apply-the-push/replace-history-step
       passes it on as the NavigationType, which §7.4.6.1's own switch and §7.4.6.2 step 6.4.1 both read. */
    DCHECK(history_handling != NULL && (!strcmp(history_handling, "push") || !strcmp(history_handling, "replace")),
           "§7.4.2.3.3's finalize was given a history handling behaviour that is neither \"push\" nor "
           "\"replace\" — those are the two §7.4.4 selects between, and the entry-to-replace argument above is "
           "the same choice spelled a second way");
    DCHECK(JS_IsNull(entry_to_replace) == (strcmp(history_handling, "push") == 0),
           "§7.4.2.3.3's finalize was told to push and handed an entry to replace, or told to replace and "
           "handed none — §7.4.4 step 5 derives the one from the other, so they cannot disagree");
    sh_apply_push_replace_history_step(ctx, target_step, history_handling);
}

/* ---- §7.4.6.2's RESTORE THE HISTORY OBJECT STATE -------------------------------------------------------------
 *
 * "Let state be StructuredDeserialize(entry's classic history API state, targetRealm). If this throws an
 * exception, catch it and let state be null." The catch is the standard's, and it is not reachable from a page:
 * the bytes were written by this engine's own serializer from a value it accepted, so a refusal on the way back
 * in is the engine disagreeing with itself — which structured_deserialize already asserts. */
static void sh_restore_history_object_state(JSContext *ctx, JSValueConst entry)
{
    JSValue buf = JS_GetPropertyStr(ctx, entry, SH_E_CLASSIC), rec;
    StructuredWithTransfer d;
    JSValue state, values = JS_UNDEFINED;

    d.data.buf = JS_GetArrayBuffer(ctx, &d.data.len, buf);
    DCHECK(d.data.buf != NULL, "§7.4.1.1's classic history API state held something that is not the serialized "
                               "bytes — every writer of the field is in this file and every one writes an "
                               "ArrayBuffer");
    /* THE PAIR ENTRY, BECAUSE THE BYTES MAY NAME A SYMBOL. A reference past the transfer list resolves out of
       the record's `symbols`, and reading these bytes through the bare entry would hand the resolver nothing to
       resolve it from -- which core/structured_clone.c answers with "the engine serialized a value it could not
       then deserialize", a crash about the engine disagreeing with itself rather than about this entry. The
       bytes are BORROWED from the ArrayBuffer, so this record is never freed through
       structured_with_transfer_free: the buffer owns them and the two JSValues are freed by hand below.
       `holders` IS JS_UNDEFINED AND NEVER AN EMPTY ARRAY, which is the same positive statement the writer
       makes: §7.2.5 names no transfer list, so there is nowhere for a transferable to have been named. */
    d.holders = JS_UNDEFINED;
    d.symbols = JS_GetPropertyStr(ctx, entry, SH_E_CLASSIC_SYM);
    state = structured_deserialize_transfer(ctx, &d, &values);
    /* THE OUT-PARAMETER IS OWNED WHATEVER IT HOLDS, so it is freed below on every arm. */
    /* NOTHING WAS MOVED, AND THE ARRAY IS NOT THEREFORE EMPTY — THE RETIRED ASSERT IS KEPT BELOW THE
       verdict because a reader who re-derives it from "§2.7.9 calls this the [[TransferredValues]]" will
       WRITE IT AGAIN. It read `structured_transfer_len(ctx, values) == 0`, and its message was exactly right
       about HOLDERS and silent about SYMBOLS: core/structured_clone.c appends one entry per rebuilt triple to
       the same array the holders filled, under ONE numbering its writer chose so a reference in the body
       resolves without the reader knowing which kind it was. So the array is non-empty for any state carrying
       unknown external input, and the condition fired on the commonest thing a client-side router does.
       MEASURED rather than reasoned: `history.pushState({t: location.hash.slice(1)}, '', '/p')` aborted a dev
       build at this line, 3 of 312 fixture statements answered, at a table composed before any flow was
       dispatched. The abort was CORRECT in the sense §Offensive-programming means — it named a wrong
       invariant — and the invariant was this assert's, not the engine's.
       WHAT IS LIVE HERE IS THE MOVE AND IT IS STILL WORTH ASSERTING: §7.2.5 names no transfer list, so no
       receiving steps can have run, and a moved entry would be this file handing the deserializer a holder
       list it had just set to JS_UNDEFINED. structured_moved_len is that question asked of the one array,
       with the record it came from as the other operand — not a count kept beside it, which would be a
       second copy of a numbering only the resolver reads. */
    DCHECK(structured_moved_len(ctx, &d, values) == 0,
           "§7.4.6.2's restore of the history object state deserialized MOVED values — §7.2.5's pushState "
           "names no transfer list and this read set `holders` to JS_UNDEFINED three lines up, so a received "
           "transferable here is this file disagreeing with itself. A REBUILT CONCOLIC TRIPLE IS NOT ONE OF "
           "THESE and does not reach this count: structured_moved_len subtracts the symbols the entry "
           "carried, which is what the retired form of this assert could not tell apart");
    JS_FreeValue(ctx, values);
    JS_FreeValue(ctx, d.symbols);
    JS_FreeValue(ctx, buf);
    rec = sh_record(ctx);
    JS_SetPropertyStr(ctx, rec, SH_R_STATE, state);
    JS_FreeValue(ctx, rec);
}

/* ---- §7.4.4's URL AND HISTORY UPDATE STEPS -------------------------------------------------------------------- */

/* §7.4.4 STEP 4's "document's IS INITIAL about:blank" — the CONJUNCTION, and both halves are needed.
 *
 * §7.4's create-a-new-navigable makes every navigable with an initial about:blank Document at that address, and
 * core/frame/window_proxy.c's `ever_navigated` records the one operation that ever replaces a navigable's
 * active document. So a document addressed `about:blank` in a navigable nothing has navigated IS that Document,
 * and one addressed `about:blank` in a navigable that HAS been navigated is a different document that happens
 * to share the address — which is a state this tree really reaches, because §7.4 step 14's load navigates to
 * `about:blank` for real (navigable.c: "the corpus does it while an initial load is still pending"). Testing
 * the address alone would call that one initial and silently turn its pushState into a replaceState. */
static bool sh_is_initial_about_blank(JSContext *ctx)
{
    const char *url = document_url(ctx);

    if (!url || strcmp(url, "about:blank") != 0) return false;
    return !window_proxy_ever_navigated(document_window_proxy(ctx));
}

bool session_history_is_initial_about_blank(JSContext *ctx)
{
    return sh_is_initial_about_blank(ctx);
}

/* ---- WHAT §7.4.3's RELOAD READS OFF THE ACTIVE ENTRY — see session_history.h for why it is the ENTRY -------- */

JSValue session_history_active_entry_url(JSContext *ctx)
{
    JSValue e = sh_active_entry(ctx), url = JS_GetPropertyStr(ctx, e, SH_E_URL);

    JS_FreeValue(ctx, e);
    DCHECK(JS_IsString(url) || concolic_is(url),
           "§7.4.1.1's session history entry held no URL — sh_entry_new writes an address value for every entry "
           "this component makes and the field has no other writer, so an entry without one was not built here");
    return url;
}

JSValue session_history_active_entry_navigation_state(JSContext *ctx)
{
    JSValue e = sh_active_entry(ctx), buf = JS_GetPropertyStr(ctx, e, SH_E_NAV_STATE);

    JS_FreeValue(ctx, e);
    DCHECK(JS_IsArrayBuffer(buf),
           "§7.4.1.1's navigation API state held something that is not the SERIALIZED bytes — every writer of "
           "the field is in this file and every one writes an ArrayBuffer");
    return buf;
}

void session_history_set_active_entry_address(JSContext *ctx)
{
    JSValue e = sh_active_entry(ctx);

    JS_SetPropertyStr(ctx, e, SH_E_URL, document_url_value(ctx));
    JS_SetPropertyStr(ctx, e, SH_E_URL_NAV, JS_NewUint32(ctx, document_url_nav(ctx)));
    JS_FreeValue(ctx, e);
}

/* §7.4.1.2 "Document state"'s RESOURCE OF THE ACTIVE ENTRY'S DOCUMENT STATE — the field §7.4.5 "Populating a
 * session history entry"'s arm choice reads, and the one this engine's collapsed populate has to write from
 * OUTSIDE the navigate that carried it (see the header).
 *
 * IT IS THE ENTRY'S AND NOT THE DOCUMENT'S, which is the whole reason the pair is here. §7.4.2.2 builds the
 * document state listing the resource as one of its rows, and §7.4.5 reads it back off "entry's document
 * state's resource", so the value belongs to the thing that OUTLIVES the load — a re-population has no
 * navigate under it to be handed one, and a Document does not hold the markup it was parsed from.
 *
 * THE WRITE IS ONCE PER ENTRY AND THAT IS ASSERTED. An entry is minted by session_history_install_document with
 * the field at §7.4.1.2's initial null, and the load that produced that Document is the one operation that has
 * a resource to state; a second write would mean two loads claim one entry, which is the same impossible state
 * that install's own one-Document-per-realm assert refuses from the other end.
 * WHAT IS *NOT* ASSERTED HERE IS THE PAIRING WITH THE ADDRESS, deliberately: §7.4.5 reads a resource in exactly
 * one constructor and that constructor states its own response URL, and core/frame/navigable.c already asks
 * that question at navigable_load_enqueue — the ONE place every load converges, the reload included, since the
 * reload hands that call the entry's URL and the entry's resource together. A second spelling of one predicate
 * is the shape that drifts, and the two objects it would be asked of cannot disagree: the entry's field comes
 * from the job whose address that assert has already judged.
 * THE BYTES ARE THE PAGE'S and no assert stands on their CONTENT — a srcdoc's markup is whatever an author
 * wrote, so the only invariant is the SLOT's type. */
void session_history_set_active_entry_resource(JSContext *ctx, const char *resource)
{
    JSValue e = sh_active_entry(ctx), ds = JS_GetPropertyStr(ctx, e, SH_E_DOCSTATE), prior;

    DCHECK(resource != NULL,
           "§7.4.1.2's resource was set to a null POINTER, which is not §7.4.1.2's null — the absence is the "
           "field's initial value and is what sh_document_state_new already wrote, so a caller with nothing to "
           "state has nothing to call");
    DCHECK(JS_IsObject(ds),
           "a §7.4.1.1 entry answered for its DOCUMENT STATE with nothing — sh_entry_new gives every entry one "
           "and the field has no other writer, so an entry without one was not built by this component");
    prior = JS_GetPropertyStr(ctx, ds, SH_D_RESOURCE);
    DCHECK(JS_IsNull(prior),
           "§7.4.1.2's resource was written over a value that was already there — an entry is minted with the "
           "field at the section's initial null and the load that built its Document is the one operation that "
           "can state one, so a second write means two loads claim one entry");
    JS_FreeValue(ctx, prior);
    JS_SetPropertyStr(ctx, ds, SH_D_RESOURCE, JS_NewString(ctx, resource));
    JS_FreeValue(ctx, ds);
    JS_FreeValue(ctx, e);
}

void session_history_set_active_entry_post(JSContext *ctx, const uint8_t *body, size_t body_len,
                                          const char *content_type)
{
    JSValue e = sh_active_entry(ctx), ds = JS_GetPropertyStr(ctx, e, SH_E_DOCSTATE), prior, pr;

    DCHECK(content_type != NULL && *content_type && (body != NULL || body_len == 0),
           "§7.4.1.2's POST resource was set with no request content-type or a length with no bytes — HTML "
           "§4.10.22.3's Submit as entity body states both");
    DCHECK(JS_IsObject(ds),
           "a §7.4.1.1 entry answered for its DOCUMENT STATE with nothing — sh_entry_new gives every entry one");
    prior = JS_GetPropertyStr(ctx, ds, SH_D_RESOURCE);
    DCHECK(JS_IsNull(prior),
           "§7.4.1.2's resource was written over a value that was already there — the load that built the entry's "
           "Document is the one operation that states one");
    JS_FreeValue(ctx, prior);
    pr = JS_NewArray(ctx);
    CHECK(!JS_IsException(pr), "session history: OOM keeping §7.4.1.2's POST resource");
    sh_list_put(ctx, pr, 0, JS_NewArrayBufferCopy(ctx, body, body_len));
    sh_list_put(ctx, pr, 1, JS_NewString(ctx, content_type));
    JS_SetPropertyStr(ctx, ds, SH_D_RESOURCE, pr);
    JS_FreeValue(ctx, ds);
    JS_FreeValue(ctx, e);
}

void session_history_set_active_entry_request_referrer_policy(JSContext *ctx, const char *policy)
{
    JSValue e = sh_active_entry(ctx), ds = JS_GetPropertyStr(ctx, e, SH_E_DOCSTATE);

    DCHECK(policy != NULL && fetch_is_referrer_policy(policy),
           "§7.4.1.2's request referrer policy was set to something that is not a Referrer Policy §3 policy");
    DCHECK(JS_IsObject(ds),
           "a §7.4.1.1 entry answered for its DOCUMENT STATE with nothing — sh_entry_new gives every entry one");
    JS_SetPropertyStr(ctx, ds, SH_D_REQUEST_REFERRER_POLICY, JS_NewString(ctx, policy));
    JS_FreeValue(ctx, ds);
    JS_FreeValue(ctx, e);
}

char *session_history_active_entry_request_referrer_policy(JSContext *ctx)
{
    JSValue e = sh_active_entry(ctx), ds = JS_GetPropertyStr(ctx, e, SH_E_DOCSTATE), v;
    const char *s;
    char *out;

    DCHECK(JS_IsObject(ds),
           "a §7.4.1.1 entry answered for its DOCUMENT STATE with nothing — sh_entry_new gives every entry one");
    v = JS_GetPropertyStr(ctx, ds, SH_D_REQUEST_REFERRER_POLICY);
    DCHECK(JS_IsString(v), "§7.4.1.2's request referrer policy is not a string — sh_document_state_new writes "
                           "the default and one setter in this file writes a policy");
    s = JS_ToCString(ctx, v);
    CHECK(s != NULL, "session history: OOM reading §7.4.1.2's request referrer policy");
    out = reclaim_strdup(s);
    CHECK(out != NULL, "session history: OOM copying §7.4.1.2's request referrer policy");
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, ds);
    JS_FreeValue(ctx, e);
    return out;
}

JSValue session_history_active_entry_resource(JSContext *ctx)
{
    JSValue e = sh_active_entry(ctx), ds = JS_GetPropertyStr(ctx, e, SH_E_DOCSTATE), r;

    DCHECK(JS_IsObject(ds),
           "a §7.4.1.1 entry answered for its DOCUMENT STATE with nothing — see "
           "session_history_set_active_entry_resource, which is the writer of the field being read here");
    r = JS_GetPropertyStr(ctx, ds, SH_D_RESOURCE);
    JS_FreeValue(ctx, ds);
    JS_FreeValue(ctx, e);
    /* The three arms §7.4.1.2 admits here (a string, a POST resource, null), and nothing else. `undefined` would
       be the slot never written, which sh_document_state_new makes impossible; anything else would be a writer
       outside this file. */
    DCHECK(JS_IsString(r) || JS_IsNull(r) || JS_IsArray(r),
           "§7.4.1.2's resource held something that is neither a string, a POST resource nor the section's null "
           "— the field is written at its initial value with the document state and by two setters in this file, "
           "and §7.4.5 chooses its constructor and its request on which it is");
    return r;
}

/* §7.4.4's TWO HALVES — see session_history.h for where the split is and why it is there.
 *
 * ONE REST POINT, which is step 11's request. Steps 12 and 13 after it are the finalize and the
 * apply-the-push/replace-history-step, both of which take §7.4.6.1's update-only exit and run none of the
 * page's code (sh_apply_push_replace_history_step asserts exactly that, and its assertion is why the whole tail
 * can be a plain call). */
void session_history_url_update_start(SessionHistoryUrlUpdate *w)
{
    /* A zeroed JSValue is the INTEGER 0, not undefined — the same rule core/streams/stream_work.h states, and
       the same one this record would be read through if a caller forgot. */
    w->push = false;
    w->new_entry = w->to_replace = JS_UNDEFINED;
    navigation_update_work_start(&w->nav);
}

void session_history_url_update_visit(JSContext *ctx, SessionHistoryUrlUpdate *w, JSStepVisit *v)
{
    v->val(ctx, &w->new_entry);
    v->val(ctx, &w->to_replace);
    navigation_update_work_visit(ctx, &w->nav, v);
}

void session_history_url_update_release(JSContext *ctx, SessionHistoryUrlUpdate *w)
{
    JS_FreeValue(ctx, w->new_entry);
    JS_FreeValue(ctx, w->to_replace);
    w->new_entry = w->to_replace = JS_UNDEFINED;
    navigation_update_work_release(ctx, &w->nav);
}

void session_history_url_update_begin(JSContext *ctx, SessionHistoryUrlUpdate *w, JSValueConst new_url,
                                      unsigned new_url_nav, const StructuredData *serialized,
                                      JSValueConst serialized_symbols, bool push)
{
    JSValue active, doc_state, classic, classic_sym, nav_state, rec;
    const char *scroll;
    const char *new_url_bytes;
    JSValue scroll_v;
    StructuredData undef;

    DCHECK(g_slot != JS_INVALID_CLASS_ID, "§7.4.4's URL and history update steps ran before session_history_init declared the "
                        "record");
    DCHECK(!JS_IsUndefined(new_url) && !JS_IsNull(new_url),
           "§7.4.4 runs with a URL — its step 2 defaults newURL to the document's own address, so the caller "
           "always has one");
    /* The address's bytes, for the one byte consumer here: the route declaration folded into step 8. Step 3's
       entry and step 8's set take the value. */
    new_url_bytes = document_address_example(ctx, new_url);
    DCHECK(JS_IsUndefined(w->new_entry),
           "§7.4.4's _begin ran twice over one work record — the algorithm builds ONE entry and the second "
           "would leave the first as the navigable's active entry and in no list");
    /* STEPS 1-3: the new entry, with the ACTIVE entry's DOCUMENT STATE — shared by reference, which is what
       §7.4.1.2's "several contiguous entries in a session history can share the same document state" is, and
       what makes ten pushState calls ten entries of ONE Document rather than ten documents. */
    active = sh_active_entry(ctx);
    doc_state = JS_GetPropertyStr(ctx, active, SH_E_DOCSTATE);
    DCHECK(JS_IsObject(doc_state), "a session history entry held no §7.4.1.2 document state");
    scroll_v = JS_GetPropertyStr(ctx, active, SH_E_SCROLL);
    scroll = JS_ToCString(ctx, scroll_v);
    CHECK(scroll != NULL, "session history: an entry's scroll restoration mode could not be read");
    if (serialized) {
        classic = sh_state_buffer(ctx, serialized);
        /* THE SYMBOLS COME FROM THE SAME CALLER AS THE BYTES AND ARE NEVER RE-DERIVED HERE. They are the
           caller's `symbols` for THESE bytes; a concolic's source identity is what correlates every constraint
           its flow narrowed, so a rebuilt one would be a SECOND symbol about which that narrowing says
           nothing -- a wrong answer rather than a lossy one, which is why core/structured_clone.c interns by
           pointer and hands the triple over rather than copying the value. */
        classic_sym = JS_DupValue(ctx, serialized_symbols);
    } else {
        classic = JS_GetPropertyStr(ctx, active, SH_E_CLASSIC);   /* "otherwise activeEntry's classic … state" */
        /* AND THE SYMBOLS ARE INHERITED WITH THEM, because the standard's "otherwise activeEntry's classic
           history API state" names ONE value and these bytes are half of it: taking the bytes from the active
           entry and the symbols from the caller would resolve this entry's references against another
           serialization's table, which is the one way this pair can be wrong without either half being. */
        classic_sym = JS_GetPropertyStr(ctx, active, SH_E_CLASSIC_SYM);
        DCHECK(JS_IsUndefined(serialized_symbols),
               "§7.4.4 was handed symbols for a classic history API state it was not handed bytes for — the "
               "two are one value and its caller supplies both or neither");
    }
    /* §7.4.4's new entry names FIVE fields and the navigation API state is not one of them, so it takes
       §7.4.1.1's initial value — serialized UNDEFINED — rather than the active entry's. That is why
       `history.pushState(x, "")` leaves `navigation.currentEntry.getState()` undefined while
       `navigation.navigate(url, {state:x})` does not: the two stores are unrelated, which §7.2.6.5 says. */
    sh_serialize_primitive(ctx, JS_UNDEFINED, &undef);
    nav_state = sh_state_buffer(ctx, &undef);
    structured_data_free(ctx, &undef);
    /* JS_UNDEFINED for the navigation API state's table: §7.4.4 takes §7.4.1.1's INITIAL value for that
       field -- serialized UNDEFINED through the plain entry -- which has no table at all, as the paragraph
       above explains it takes no value from the active entry either. */
    w->new_entry = sh_entry_new(ctx, JS_DupValue(ctx, new_url), new_url_nav, doc_state, classic, classic_sym, nav_state,
                                JS_UNDEFINED,
                                scroll);
    JS_FreeCString(ctx, scroll);
    JS_FreeValue(ctx, scroll_v);

    /* STEP 4: "if document's is initial about:blank is true, then set historyHandling to replace". The
       standard's own note — "this means that pushState() on an initial about:blank Document behaves as a
       replaceState() call". */
    if (sh_is_initial_about_blank(ctx)) push = false;
    w->push = push;
    /* Chrome 159.0.8154.112 saves the position of the entry a push leaves, where the standard saves at a traversal alone:
       after `scrollTo(0, 700); history.pushState(...)`, Back scrolls to 700. */
    if (push) {
        sh_save_persisted_state(ctx, active);
        if (engine_presents(ctx)) sh_state_entry(ctx, active);
    }
    /* STEP 5. */
    w->to_replace = push ? JS_NULL : JS_DupValue(ctx, active);

    rec = sh_record(ctx);
    /* STEP 6's TEMPORARY BEST-GUESS VALUES, "for immediate synchronous access" — a page reading
       `history.length` on the line after a pushState reads these, and §7.4.6.1's apply-the-push/replace step
       overwrites them with the real ones. They are no longer merely notional: step 11 below RUNS THE PAGE'S
       CODE, so a `currententrychange` listener really does observe the algorithm between these two writes,
       which is exactly the state the standard describes them as holding. */
    if (push) {
        uint32_t index = rec_uint(ctx, rec, SH_R_INDEX) + 1;

        rec_set_uint(ctx, rec, SH_R_INDEX, index);
        rec_set_uint(ctx, rec, SH_R_LENGTH, index + 1);
    }
    /* STEP 7. */
    if (serialized) sh_restore_history_object_state(ctx, w->new_entry);
    /* STEP 8: "set the URL given document to newURL". The standard's note is why nothing is fired here —
       "since this is neither a navigation nor a history traversal, it does not cause a hashchange event to be
       fired".
       AND IT IS THE ONE PLACE AN APPLICATION SAYS "THIS ADDRESS IS A PAGE OF MINE". §7.4.4's own opening
       sentence is why the observation belongs to this algorithm rather than to §7.2.5's members: "session
       history entries can be pushed or replaced via one more mechanism, the URL and history update steps. The
       most well-known callers of these steps are the history.replaceState() and history.pushState() APIs, but
       various other parts of the standard also need to perform updates to the active history entry, and they
       use these steps to do so." So a caller added later declares its route through this same line, and there
       is no second site for the question to go unasked at. solver/route_seed.h holds what a declaration IS,
       why running the page's own call to a routing member is not the string-matching §RUN-DON'T-MATCH forbids,
       and why the address leaves as a one-way notice rather than as a park.
       BEFORE THE SET, because the declaration is that the address CHANGED and the comparison needs both sides
       — the same "an operation takes its inputs with it" the loader's own job already turns on.
       THE DECLARATION TAKES THE COMPUTED ADDRESS AND NOT A SHAPE, which is the whole reason this algorithm is
       handed a value: `"/routes/" + cfg.region + "/admin"` over a config the run fetched declares
       `/routes/us-east-1/admin`, a page a person can be served, and a shape here would declare
       `/routes/{…}.region/admin`, which no server has. */
    route_seed_declare(ctx, document_url(ctx), new_url_bytes);
    /* And it is a page the surface lists, under the value it is: an address no request is made of.
       Named residual. Not covered: a route a page keeps in the fragment, which §7.4.2.3.3 sets. Next diff: the fragment
       navigation recorded where the page's code reads the fragment back. Absence shows as: an app routed by `#/settings`
       that lists one page. */
    if (strcmp(document_url(ctx), new_url_bytes))
        endpoint_record(ctx, "GET", new_url, NULL, 0, NULL, engine_prov_of_running_path(),
                        engine_driven_of_running_path(), EPD_HISTORY_STATE, FETCH_CREDENTIALS_UNPLACED);
    /* STEP 8 ITSELF, WITH THE VALUE. The Document's address keeps the domain that the entry above does not, so
       a `location.pathname` read on the next line still forks both arms while the seed already went out
       carrying the real bytes — the two facts §Solver-half says an address is, each reaching the consumer that
       needs it. */
    document_set_url(ctx, JS_DupValue(ctx, new_url), new_url_nav);
    /* STEPS 9 AND 10 — the Document's latest entry and the NAVIGABLE's active session history entry. Both are
       set before the finalize below, which is what makes its step 2 hold. */
    JS_SetPropertyStr(ctx, rec, SH_R_LATEST, JS_DupValue(ctx, w->new_entry));
    JS_SetPropertyStr(ctx, rec, SH_R_ACTIVE, JS_DupValue(ctx, w->new_entry));
    JS_FreeValue(ctx, rec);
    JS_FreeValue(ctx, active);
    JS_FreeCString(ctx, new_url_bytes);
}

int session_history_url_update_run(JSContext *ctx, SessionHistoryUrlUpdate *w, JSValue in,
                                   JSValue **out_cb, int *out_argc)
{
    int r;

    DCHECK(JS_IsObject(w->new_entry),
           "§7.4.4's _run reached a work record with no entry — _begin builds it and must run first");
    /* STEP 11: "UPDATE THE NAVIGATION API ENTRIES FOR A SAME-DOCUMENT NAVIGATION given document's relevant
       global object's navigation API, newEntry, and historyHandling." This is the step that makes a pushState
       run the page's code, and its position is load-bearing: it is BEFORE the finalize, so a
       `currententrychange` listener sees the Document's URL and `history.state` already changed while the
       entry is not yet in §7.4.1's list and `history.length` still holds step 6's best guess. */
    r = navigation_update_entries_run(ctx, &w->nav, w->new_entry, w->push ? "push" : "replace", in,
                                      out_cb, out_argc);
    if (r != 0) return r;
    /* STEPS 12-13. */
    sh_finalize_same_document_navigation(ctx, w->new_entry, w->to_replace, w->push ? "push" : "replace");
    return 0;
}

/* ---- §7.4.2.3.3's NAVIGATE TO A FRAGMENT ----------------------------------------------------------------------
 *
 * THE OTHER SYNCHRONOUS HISTORY UPDATE, AND IT SITS HERE SO THE TWO CAN BE READ AGAINST EACH OTHER. §7.4.4's
 * own closing note is the comparison: "although both fragment navigation and the URL and history update steps
 * perform synchronous history updates, only fragment navigation contains a synchronous call to UPDATE DOCUMENT
 * FOR HISTORY STEP APPLICATION. The URL and history update steps instead perform a few select updates inside
 * the above algorithm, omitting others. This is somewhat of an unfortunate historical accident … For example,
 * this means that popstate events fire for fragment navigations, but not for history.pushState() calls."
 *
 * SO THE STEPS ABOVE ARE NOT REUSED AND MUST NOT BE. Four of their differences are observable and none of them
 * is a refinement: this algorithm fires a navigate event of its own (step 4) where §7.2.5's caller fires
 * §7.4.4's; its entry carries the ACTIVE entry's NAVIGATION API STATE where §7.4.4's takes §7.4.1.1's initial
 * serialized `undefined`; it sets neither the Document's LATEST ENTRY nor `history.state` from a serialization,
 * because §7.4.6.2 steps 6.2 and 6.3 do both when step 14 calls it; and it has no is-initial-about:blank step,
 * because §7.4.2.2 resolved historyHandling before it branched here.
 *
 * ITS ENTRY IS PER-FLOW STATE AND THAT IS THE WHOLE POINT. Two forked flows exploring two routes each assign
 * `location.hash` and each appends its own entry; the entries are ordinary JS objects in a JS array on the
 * per-realm record, so every append, every step assignment and the active-entry write are PROPERTY WRITES the
 * heap COW delta already captures. One flow's route change is therefore invisible to its sibling, and a flow
 * parked mid-`popstate` resumes with the history it built and not with the one that overtook it. A malloc'd
 * list here would revert its head/tail POINTERS on a context switch and leave the entries reachable from
 * nothing, which is the leak the runtime's own GC walk cannot see. */
#define SHFRAG_STAGES(X)                                                                                       \
    X(SHFRAG_EVENT,  "HTML §7.4.2.3.3 navigate to a fragment steps 1-4 (the destination navigation API state, " \
                     "then firing a push/replace/reload navigate event at the navigation API with "             \
                     "isSameDocument set to true)")                                                             \
    X(SHFRAG_UPDATE, "HTML §7.4.2.3.3 navigate to a fragment steps 5-14 (the event's answer, the new session "  \
                     "history entry, the history object's best-guess index and length, the document's URL, "    \
                     "the navigable's active session history entry, and update document for history step "      \
                     "application)")                                                                            \
    X(SHFRAG_TAIL,   "HTML §7.4.2.3.3 navigate to a fragment steps 15-17 (scroll to the fragment, and the "     \
                     "queued finalize-a-same-document-navigation)")
enum { SHFRAG_STAGES(JS_STEP_STAGE_ENUM) };
/* THERE IS NO `steps` ARRAY HERE, and that is what SH_APPLY_STAGES does too: the array is materialized where a
   JSTrampStepDef declares it, and no def declares THIS algorithm — the MEMBER that drives it declares its own
   stages, and its label for the one that drives this names the algorithm rather than restating its steps. The
   X-list is where the labels live either way, and STEP_DISPATCH is generated from it. */
/* ONE NAME FOR THE ALGORITHM THESE STAGES ARE STEPS OF — the dispatch's abort reads it, so a record entered at
   a stage it does not declare says which algorithm's stage list it was measured against. */
#define SHFRAG_ALGORITHM "HTML §7.4.2.3.3 navigate to a fragment"

void session_history_fragment_nav_start(SessionHistoryFragmentNav *w)
{
    int k;

    /* A zeroed JSValue is the INTEGER 0, not undefined, so every slot the visit walks is started here — on the
       one call that precedes every stage — rather than by whichever stage happens to write it first. */
    w->stage = SHFRAG_EVENT;
    w->history_handling = NULL;
    w->url_nav = 0;
    w->user_involvement = USER_NAVIGATION_INVOLVEMENT_NONE;
    w->source_element = JS_NULL;
    w->url = w->history_entry = w->to_replace = JS_UNDEFINED;
    navigate_event_fire_work_start(&w->fire);
    /* §7.4.6.1's continuation state has no _start of its own — sh_apply_history_step_begin is the only other
       producer and it is §7.4.6.1's entry, which this algorithm is not — so its slots are started here, on the
       same one call. Step 14 below writes the rest of them out of values steps 6-13 compute. */
    w->apply.target_entry = w->apply.displayed_entry = JS_UNDEFINED;
    w->apply.old_url = w->apply.popstate = JS_UNDEFINED;
    STEP_CB_FOREACH(w->apply.fire_cb, k) w->apply.fire_cb[k] = JS_UNDEFINED;
    w->apply.fire_phase = 0;
    w->apply.stage = 0;
    w->apply.update_only = false;
    w->apply.navigation_type = NULL;
    w->apply.target_step = w->apply.begin_step = w->apply.length = w->apply.index = 0;
    navigation_update_work_start(&w->apply.nav);
    w->apply.restore_job = NULL;
}

void session_history_fragment_nav_visit(JSContext *ctx, SessionHistoryFragmentNav *w, JSStepVisit *v)
{
    v->val(ctx, &w->url);
    v->val(ctx, &w->source_element);
    v->val(ctx, &w->history_entry);
    v->val(ctx, &w->to_replace);
    navigate_event_fire_work_visit(ctx, &w->fire, v);
    sh_apply_visit(ctx, &w->apply, v);
}

void session_history_fragment_nav_begin(JSContext *ctx, SessionHistoryFragmentNav *w, JSValueConst url_value,
                                        unsigned url_nav, const char *history_handling,
                                        UserNavigationInvolvement user_involvement, JSValueConst source_element)
{
    const char *url = document_address_example(ctx, url_value);

    DCHECK(g_slot != JS_INVALID_CLASS_ID, "§7.4.2.3.3's navigate to a fragment ran before session_history_init declared the "
                        "record");
    DCHECK(url != NULL && *url, "§7.4.2.3.3 was begun with no destination — §7.4.2.2's fourth conjunct is that "
                                "the URL has a non-null FRAGMENT, so a caller that reached this branch has one");
    DCHECK(history_handling != NULL &&
           (!strcmp(history_handling, "push") || !strcmp(history_handling, "replace")),
           "§7.4.2.3.3 was begun with a history handling behaviour that is neither \"push\" nor \"replace\" — "
           "§7.4.2.2's step 9 resolves \"auto\" to one of the two before it branches here, and its \"reload\" "
           "reaches §7.4.3 and never this algorithm");
    DCHECK(JS_IsUndefined(w->url),
           "§7.4.2.3.3's _begin ran twice over one work record — the algorithm builds ONE entry, and the second "
           "would leave the first as the navigable's active entry and in no list");
    DCHECK(session_history_is_fragment_navigation(ctx, url),
           "§7.4.2.3.3 was begun for a destination §7.4.2.2's own test says is NOT a fragment navigation — the "
           "four conjuncts are what selects this algorithm, so a caller that asked a different question has "
           "routed a CROSS-DOCUMENT navigation into the one algorithm that never fetches");
    /* The destination is taken with the operation, as the value it is, and it is never read back off the
       navigable. Between the navigate event below and step 12's write every `navigate` listener the page has
       runs, and any of them may push an entry or change the address — so a re-read on resume would resolve this
       navigation against whatever a listener left behind. */
    JS_FreeCString(ctx, url);
    w->url = JS_DupValue(ctx, url_value);
    w->url_nav = url_nav;
    w->history_handling = history_handling;
    w->user_involvement = (uint8_t)user_involvement;
    w->source_element = JS_DupValue(ctx, source_element);
}

int session_history_fragment_nav_run(JSContext *ctx, JSStepHdr *hdr, SessionHistoryFragmentNav *w, JSValue in,
                                     JSValue **out_cb, int *out_argc)
{
    JSValue rec, active;
    int r;

    STEP_DISPATCH(SHFRAG_STAGES, w->stage, SHFRAG_ALGORITHM, JS_STEP_ABRUPT);

    STEP_ARM(SHFRAG_EVENT);
    DCHECK(!JS_IsUndefined(w->url), "§7.4.2.3.3's _run reached a work record with no destination — _begin takes it "
                                "and must run first");
    /* STEP 1 is "let navigation be navigable's active window's NAVIGATION API" — this realm's, which
       core/frame/navigation.c answers for; the steps below reach it through that component rather than holding
       one across the dispatch.
       STEPS 2-3: "let destinationNavigationAPIState be navigable's ACTIVE session history entry's navigation
       API state. If navigationAPIState is not null, then set destinationNavigationAPIState to
       navigationAPIState." Every caller here is a navigation, not `navigation.navigate(url, {state})`, so the
       argument is null and step 3 does not fire — which is the standard's own note: "for other fragment
       navigations, including user-initiated ones, the navigation API state is CARRIED OVER from the previous
       entry". It is carried at step 6 below, straight off the active entry — AND IT IS ALSO STEP 4's, which
       this site used to leave out: the sentence above accounted for the ENTRY the algorithm builds and said
       nothing about the NAVIGATE EVENT it fires first, so the page's own `navigate` listener was handed
       `event.destination.getState()` of the serialization of `null` for a state the page itself had put on
       the entry. Reading it HERE and not at step 6 is the same rule the destination above is taken by: every
       `navigate` listener runs between the two, and any of them may make a different entry active.
       STEP 4: "let continue be the result of FIRING A PUSH/REPLACE/RELOAD NAVIGATE EVENT at navigation with
       navigationType set to historyHandling, isSameDocument set to TRUE, … destinationURL set to url, and
       navigationAPIState set to destinationNavigationAPIState."
       ITS classicHistoryAPIState IS NULL AND THAT IS THE SPEC'S OWN ASYMMETRY, not an omission: §7.2.5's
       pushState passes the bytes it serialized and this wrapper has none to pass, which is the same sentence
       §7.4.1.1 states about the entry ("the classic history API state is never carried over"). */
    {
        JSValue dest_state = session_history_active_entry_navigation_state(ctx);

        navigate_event_fire_push_replace_reload_begin(ctx, &w->fire, w->history_handling, w->url,
                                                      /*is_same_document*/ true, /*classic_state*/ NULL,
                                                      dest_state, w->user_involvement, w->source_element,
                                                      /*form_data_entry_list*/ JS_NULL);
        JS_FreeValue(ctx, dest_state);
    }
    /* AND IT RETURNS RATHER THAN RUNNING ON: the dispatch is the next stage, and a body that sets its stage and
       falls into the next arm has crossed a boundary the driver never saw. `in` is this entry's request answer
       and nothing below has asked for one, so it is released here rather than carried across the rest point. */
    JS_FreeValue(ctx, in);
    STEP_GOTO(w->stage, SHFRAG_UPDATE, &w->fire.phase, &w->fire.abort.phase, &w->fire.abort.sig.phase,
              &w->apply.nav.phase, &w->apply.fire_phase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(SHFRAG_UPDATE);
    /* WHAT THIS TEST IS, AND WHAT IT IS NOT. It is not "have I started" — a stage can never answer that, and a
       machine that needs one keeps a byte. It asks whether STEP 14's continuation state has been BUILT, which
       is a fact about a field with exactly one writer: `target_entry` is JS_UNDEFINED until step 14's arguments
       are assembled and an object for ever after. On the first entry to this stage the navigate event has just
       answered and steps 5-13 have not run; on every resume through §7.4.6.2's own three rest points it has,
       and none of those steps runs twice. */
    if (JS_IsUndefined(w->apply.target_entry)) {
        bool proceed = false;

        /* §7.2.6.10.4 answers, having dispatched `navigate` at this realm's Navigation and run every listener
           the page registered for it. */
        r = navigate_event_fire_run(ctx, &w->fire, in, out_cb, out_argc, &proceed);
        if (r != 0) return r;
        in = JS_UNDEFINED;
        /* STEP 5: "if continue is FALSE … return." A router's `navigate` listener called preventDefault(), so
           the address does not move, no entry is appended, and the member that asked answers exactly as it does
           when the navigation succeeded — §7.2.4's setters have no return value and this return is not an
           error.
           STEP 5.1 IS NOT WRITTEN, AND ITS READER NOW CRASHES RATHER THAN ANSWERING. It sets the navigable's
           ONGOING NAVIGATION to this navigation's id, and the standard's own note says what that is for: "this
           makes intercepted hash navigations cancelable by browser UI or window.stop()". This build has no
           browser UI, and §7.2.2.1's `stop()` used to SHARE §6.6.6's `blur` no-effect body — which is what made
           the absence unreadable from either end: a field with one writer and no reader here, and a member over
           there returning the exact bytes the standard prescribes for a member with no steps. The member's body
           (core/frame/window.c's js_win_stop) is now its own and DFAILs at its step 2, naming §7.4.2.5 Aborting
           navigation's `ongoing navigation` field and this line as its writer. So the two still land together
           and the crash is what says so; the day that diff runs, this line writes the id and that DFAIL goes
           with it. core/html/document_open.c's §8.4.1 step 8 is the other reader waiting on the same field. */
        if (!proceed) return 0;
        /* STEP 6: "let historyEntry be a NEW SESSION HISTORY ENTRY, with URL url, document state navigable's
           active session history entry's DOCUMENT STATE, navigation API state destinationNavigationAPIState,
           and scroll restoration mode navigable's active session history entry's scroll restoration mode."
           THE DOCUMENT STATE IS SHARED BY REFERENCE, which is §7.4.1.2's "several contiguous entries in a
           session history can share the same document state" and is what makes ten hash routes ten entries of
           ONE Document rather than ten documents. THE CLASSIC HISTORY API STATE IS NOT IN THE LIST, so the
           entry takes §7.4.1.1's initial value — StructuredSerializeForStorage(NULL) — which is the standard's
           "the classic history API state is never carried over", and is why a hash route nulls `history.state`
           even when the entry it left carried one. */
        active = sh_active_entry(ctx);
        {
            JSValue doc_state = JS_GetPropertyStr(ctx, active, SH_E_DOCSTATE);
            JSValue nav_state = JS_GetPropertyStr(ctx, active, SH_E_NAV_STATE);
            JSValue scroll_v = JS_GetPropertyStr(ctx, active, SH_E_SCROLL);
            const char *scroll = JS_ToCString(ctx, scroll_v);
            StructuredData null_state;

            DCHECK(JS_IsObject(doc_state), "a session history entry held no §7.4.1.2 document state");
            CHECK(scroll != NULL, "session history: an entry's scroll restoration mode could not be read");
            sh_serialize_primitive(ctx, JS_NULL, &null_state);
            /* JS_UNDEFINED, AND IT IS DECIDED RATHER THAN DEFAULTED: these bytes are
               StructuredSerializeForStorage(null) from sh_serialize_primitive, which goes through the PLAIN
               entry and has no `symbols` field for a concolic to ride -- and §2.7.4's first arm cannot reach one
               from a primitive anyway, so there is nothing for this slot to carry. */
            /* THE NAVIGATION API STATE IS THE ACTIVE ENTRY'S HERE, so its table is the active entry's too --
                one value, both halves from one place, for the reason §7.4.4's inherit branch gives. */
            w->history_entry = sh_entry_new(ctx, JS_DupValue(ctx, w->url), w->url_nav, doc_state,
                                            sh_state_buffer(ctx, &null_state),
                                            JS_UNDEFINED, nav_state,
                                            JS_GetPropertyStr(ctx, active, SH_E_NAV_SYM), scroll);
            structured_data_free(ctx, &null_state);
            JS_FreeCString(ctx, scroll);
            JS_FreeValue(ctx, scroll_v);
        }
        /* STEP 7: "let entryToReplace be navigable's active session history entry if historyHandling is
           'replace', otherwise null." */
        w->to_replace = strcmp(w->history_handling, "replace") == 0 ? JS_DupValue(ctx, active) : JS_NULL;
        /* As in the URL and history update steps. */
        if (JS_IsNull(w->to_replace)) {
            sh_save_persisted_state(ctx, active);
            if (engine_presents(ctx)) sh_state_entry(ctx, active);
        }
        /* STEPS 8-11. The history object's index and length are read BEFORE they are adjusted, which is what
           makes them §7.4.4 step 6's "temporary best-guess values for immediate synchronous access" — a
           `popstate` listener really does observe them, because step 14 below runs it. Step 11's THREE
           sub-steps fire only for a push: `history.state` is nulled, the index is incremented, and the length
           becomes the index + 1. The null is not redundant with the entry's initial classic state: §7.4.6.2
           step 6.3 restores the state from the entry a moment later, and between here and there a `navigate`
           listener has already returned and the popstate has not yet been minted. */
        rec = sh_record(ctx);
        w->apply.index = rec_uint(ctx, rec, SH_R_INDEX);
        w->apply.length = rec_uint(ctx, rec, SH_R_LENGTH);
        if (strcmp(w->history_handling, "push") == 0) {
            JS_SetPropertyStr(ctx, rec, SH_R_STATE, JS_NULL);
            w->apply.index += 1;
            w->apply.length = w->apply.index + 1;
        }
        /* STEP 12: "set navigable's active document's URL to url". It moves BEFORE step 14 fires anything, so
           a `popstate` listener reading `location.href` sees the new address — which is the whole reason a
           router listens for it.
           AND IT HANDS OVER THE VALUE. §7.4.2.3.3's destination is whatever the page assigned — `location.hash
           = route` puts an attacker source or a computed string straight into it — so reading it back as bytes
           here would be the same collapse §7.4.4 step 8 refuses one algorithm over, at the one other place a
           Document's address moves without a load. */
        document_set_url(ctx, JS_DupValue(ctx, w->url), w->url_nav);
        /* STEP 13: "set navigable's ACTIVE session history entry to historyEntry" — and NOT its current entry
           and not the entries list, which is the standard's own worked example: "note that this does not yet
           update the current session history entry, current session history step, or the session history
           entries list; those updates cannot be done synchronously, and instead must be done as part of the
           queued steps". Step 17's finalize is those queued steps. */
        JS_SetPropertyStr(ctx, rec, SH_R_ACTIVE, JS_DupValue(ctx, w->history_entry));
        JS_FreeValue(ctx, rec);
        /* STEP 14's ARGUMENTS, ONTO §7.4.6.1's CONTINUATION STATE: "update document for history step
           application given navigable's active document, historyEntry, TRUE, scriptHistoryIndex,
           scriptHistoryLength, and historyHandling". The third argument is doNotReactivate, which is the field
           §7.4.6.1 calls update-only; the Document is this realm's, so it is not a field (sh_traversable_realm
           the one place a second navigable would matter).
           `displayed_entry` IS THE ENTRY THIS ALGORITHM JUST REPLACED, because §7.4.6.2 step 7 is the only
           reader and what it wants is previousEntryForActivation. Reading the ACTIVE entry here would answer
           with historyEntry, which step 13 has just installed, and the step-7 assertion would then be checking
           the new entry against itself. */
        w->apply.displayed_entry = active;         /* the reference sh_active_entry returned, kept */
        w->apply.target_entry = JS_DupValue(ctx, w->history_entry);
        w->apply.update_only = true;
        w->apply.navigation_type = w->history_handling;
        /* `target_step` AND `begin_step` ARE §7.4.6.1's OWN AND STAY AT THEIR START VALUES, because step 14 is
           not §7.4.6.1: the only reader of either is sh_apply_history_step_finish, which the finalize at step
           17 reaches through its OWN continuation state and not through this one. A step 17 that reused this
           record would be applying a history step whose target step nobody computed. */
    }
    /* STEP 14, DRIVEN. §7.4.6.2 owns three rest points of its own — the navigation API's `currententrychange`
       and `dispose`, then the `popstate` dispatch — and it re-enters itself at whichever of them the record
       holds, so a resume at this stage runs none of the steps above again; the `target_entry` test above is
       what keeps steps 5-13 on the first entry only.
       THE hashchange IS QUEUED AND THE popstate IS NOT, and that asymmetry is §7.4.6.2's own: step 6.4.3 fires
       `popstate` synchronously at the Window, and step 6.4.5 QUEUES A GLOBAL TASK on the DOM manipulation task
       source to fire `hashchange`. A router that listens for both therefore sees popstate inside its own
       assignment and hashchange in a later task — which is observable, is what every browser does, and is why
       neither may be turned into the other here. */
    r = sh_update_document_for_history_step(ctx, hdr, &w->apply, in, out_cb, out_argc);
    if (r != 0) return r;
    STEP_GOTO(w->stage, SHFRAG_TAIL, &w->fire.phase, &w->fire.abort.phase, &w->fire.abort.sig.phase,
              &w->apply.nav.phase, &w->apply.fire_phase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(SHFRAG_TAIL);
    /* Step 15: "Scroll to the fragment given navigable's active document". The popstate fire's request is over, so its cursor
       and buffer carry this one. */
    r = fragment_scroll_run(ctx, &w->apply.fire_phase, STEP_CB(w->apply.fire_cb), in, out_cb, out_argc);
    if (r != 0) return r;
    /* STEPS 16-17: "let traversable be navigable's TRAVERSABLE NAVIGABLE. Append the following session history
       SYNCHRONOUS NAVIGATION STEPS involving navigable to traversable: finalize a same-document navigation …;
       invoke WebDriver BiDi fragment navigated …". The finalize is what gives the entry its STEP and its place
       in the list, and it is the same one §7.4.4 step 13 reaches — one implementation, so a fragment route and
       a `pushState` cannot disagree about what a push after a traversal discards.
       IT RUNS IN THIS TURN, which is the degenerate case of the standard's queue and not a shortcut past it:
       the navigable and the traversable it is taken for are one event loop here (sh_traversable_realm), so there is no second
       writer for the queue to order against, and its step 2 — "if targetNavigable's active session history
       entry is not targetEntry, then return" — is the assertion inside the finalize rather than a return.
       There is no WebDriver BiDi in this build at all; it is a remote-control protocol for a browser under
       test, and every one of its invocations in §7.4 is a report to an agent that does not exist. */
    sh_finalize_same_document_navigation(ctx, w->history_entry, w->to_replace, w->history_handling);
    /* AND THE ALGORITHM IS BACK AT ITS FIRST STEP: the record a caller holds names the step it would be
       re-entered at rather than the last one it rested at. */
    STEP_GOTO(w->stage, SHFRAG_EVENT, &w->fire.phase, &w->fire.abort.phase, &w->fire.abort.sig.phase,
              &w->apply.nav.phase, &w->apply.fire_phase, NULL);
    return 0;
}

/* ---- HTML §7.4.2.2 navigate step 16's fragment arm, as a door a caller's machine calls ------------------------
 *
 * A caller whose own state cannot hold §7.4.2.3.3's work record (a link's activation behaviour runs on the
 * dispatch machine) parks on a call of this door instead, and the door's state is that record. Its two stages
 * are location.c's two: begin with the operands, then drive the algorithm, which owns every rest point. */
#define SHFRAG_DOOR_STAGES(X)                                                                                   \
    X(SHFRAG_DOOR_BEGIN, "HTML §7.4.2.2 navigate step 16.1 (navigate to a fragment given navigable, url, "      \
                         "historyHandling and the rest)")                                                       \
    X(SHFRAG_DOOR_RUN,   "HTML §7.4.2.3.3 Fragment navigations (its own steps are its work record's)")
enum { IDL_STEP_STAGE_BASE(SHFRAG_DOOR_STAGES) SHFRAG_DOOR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SHFRAG_DOOR_STEPS[] = { SHFRAG_DOOR_STAGES(JS_STEP_STAGE_LABEL) NULL };
static int g_fragment_door_id = -1;

static void shfrag_door_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    session_history_fragment_nav_visit(ctx, st, v);
}

/* `navigateToFragment(url, urlNav, historyHandling, userInvolvement, sourceElement)`: the address value, its
   provenance per component as a Number, "push" or "replace", a UserNavigationInvolvement as a Number, and an
   Element or null. */
static int js_shfrag_door(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                          JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    SessionHistoryFragmentNav *w = st;
    uint32_t url_nav = 0, involvement = 0;
    const char *h;
    bool push;
    int r;

    STEP_DISPATCH(SHFRAG_DOOR_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(SHFRAG_DOOR_BEGIN);
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    session_history_fragment_nav_start(w);
    DCHECK(argc == 5 && JS_IsNumber(argv[1]) && JS_IsString(argv[2]) && JS_IsNumber(argv[3]) &&
           (JS_IsNull(argv[4]) || JS_IsObject(argv[4])),
           "§7.4.2.2's fragment door was called without its address, provenance, history handling, user "
           "involvement and source element — session_history_fragment_nav_call is its one caller and states all "
           "five");
    CHECK(JS_ToUint32(ctx, &url_nav, argv[1]) == 0, "session history: a fragment door's provenance is no Number");
    CHECK(JS_ToUint32(ctx, &involvement, argv[3]) == 0, "session history: a fragment door's involvement is no Number");
    DCHECK(involvement <= USER_NAVIGATION_INVOLVEMENT_BROWSER_UI,
           "§7.4.2.2's fragment door was given a user navigation involvement outside §7.4.2.1's three values");
    h = JS_ToCString(ctx, argv[2]);
    CHECK(h != NULL, "session history: OOM reading a fragment door's history handling");
    push = !strcmp(h, "push");
    DCHECK(push || !strcmp(h, "replace"), "§7.4.2.3.3 was asked with a history handling that is neither \"push\" "
                                          "nor \"replace\" — navigable_history_handling resolves to one of them");
    JS_FreeCString(ctx, h);
    session_history_fragment_nav_begin(ctx, w, argv[0], url_nav, push ? "push" : "replace",
                                       (UserNavigationInvolvement)involvement, argv[4]);
    STEP_GOTO(hdr->stage, SHFRAG_DOOR_RUN, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(SHFRAG_DOOR_RUN);
    r = session_history_fragment_nav_run(ctx, hdr, w, cb_result, out_cb, out_argc);
    if (r != 0) return r;
    *presult = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static const IdlStepDecl SHFRAG_DOOR_DECL = {
    js_shfrag_door, sizeof(SessionHistoryFragmentNav), shfrag_door_visit, NULL,
    "HTML §7.4.2.2 navigate step 16's fragment arm, over §7.4.2.3.3 Fragment navigations", SHFRAG_DOOR_STEPS
};

int session_history_fragment_nav_call(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap,
                                      JSValueConst url_value, unsigned url_nav, const char *history_handling,
                                      UserNavigationInvolvement user_involvement, JSValueConst source_element,
                                      JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValue out = JS_UNDEFINED;
    int r;

    DCHECK(cb_cap >= SESSION_HISTORY_FRAGMENT_NAV_CB_SLOTS,
           "§7.4.2.2's fragment door was handed a request buffer narrower than step_call_run's "
           "[this, func, url, urlNav, historyHandling, userInvolvement, sourceElement] shape");
    if (*phase == 0) {
        JSValue fn, argv[5];

        DCHECK(g_fragment_door_id >= 0, "§7.4.2.2's fragment door was called before session_history_init declared it");
        fn = idl_step_function(ctx, "navigateToFragment", g_fragment_door_id);
        CHECK(!JS_IsException(fn), "session history: the fragment door could not be allocated");
        argv[0] = JS_DupValue(ctx, url_value);
        argv[1] = JS_NewUint32(ctx, url_nav);
        argv[2] = JS_NewString(ctx, history_handling);
        CHECK(!JS_IsException(argv[2]), "session history: OOM naming a fragment door's history handling");
        argv[3] = JS_NewUint32(ctx, (uint32_t)user_involvement);
        argv[4] = JS_DupValue(ctx, source_element);
        r = step_call_run(ctx, phase, cb, cb_cap, fn, JS_UNDEFINED, 5, argv, in, &out, out_cb, out_argc);
        JS_FreeValue(ctx, fn);
        JS_FreeValue(ctx, argv[0]);
        JS_FreeValue(ctx, argv[2]);
        JS_FreeValue(ctx, argv[4]);
        DCHECK(r == JS_STEP_CALL, "§7.4.2.2's fragment door answered without parking");
        return r;
    }
    r = step_call_run(ctx, phase, cb, cb_cap, JS_UNDEFINED, JS_UNDEFINED, 5, NULL, in, &out, out_cb, out_argc);
    if (r < 0) return r;
    DCHECK(r == 0 && JS_IsUndefined(out), "§7.4.2.3.3 resumed into something other than its completion");
    JS_FreeValue(ctx, out);
    return 0;
}

JSValue *session_history_fragment_flow(JSContext *ctx, const char *url)
{
    JSValue argv[5], fn, *base;

    DCHECK(g_fragment_door_id >= 0, "§7.4.2.2's fragment door was called before session_history_init declared it");
    if (!session_history_is_fragment_navigation(ctx, url)) return NULL;
    fn = idl_step_function(ctx, "navigateToFragment", g_fragment_door_id);
    argv[0] = JS_NewString(ctx, url);
    argv[1] = JS_NewUint32(ctx, 0);
    argv[2] = JS_NewString(ctx, navigable_history_handling(ctx, url, "auto"));
    CHECK(!JS_IsException(fn) && !JS_IsException(argv[0]) && !JS_IsException(argv[2]),
          "session history: OOM beginning the person's fragment navigation");
    argv[3] = JS_NewUint32(ctx, USER_NAVIGATION_INVOLVEMENT_BROWSER_UI);
    argv[4] = JS_NULL;
    base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, 5, (JSValueConst *)argv, false);
    CHECK(base != NULL, "session history: OOM allocating the person's fragment navigation's frame");
    JS_FreeValue(ctx, fn);
    JS_FreeValue(ctx, argv[0]);
    JS_FreeValue(ctx, argv[2]);
    return base;
}

/* ---- §7.4.3's TRAVERSE THE HISTORY BY A DELTA, AS A JOB -------------------------------------------------------
 *
 * IT IS A WORK ITEM AND THE STANDARD SAYS SO: every step of §7.4.3 after the first three is inside "APPEND THE
 * FOLLOWING SESSION HISTORY TRAVERSAL STEPS to traversable", so `history.back()` returns to its caller having
 * scheduled the traversal and not having performed it — which is why a page that calls `back()` and then reads
 * `location.href` on the next line still reads the address it was already at.
 *
 * AND THE DELTA IS RESOLVED IN THE JOB, NOT AT THE CALL. §7.4.3's steps 4.1-4.3 read the traversable's CURRENT
 * session history step when the queued steps run, so `history.back(); history.back();` in one turn is two
 * traversals resolved against two different current steps and goes back TWO — where a delta resolved at the call
 * would resolve both against the same step and go back one. That is the whole reason this component's resolution
 * lives inside the machine below rather than in §7.2.5's member.
 *
 * IT SUSPENDS BECAUSE §7.4.6.2 FIRES popstate, and a dispatch runs the page's listeners: the machine parks on
 * the fire (event_target_fire_run, the request reach into §2.9), sibling flows run while a listener's own loop
 * or `await` is in flight, and the traversal resumes at the exact step it rested at — SH_APPLY_STAGES names
 * which one. It is a flow on the ONE frontier, not a driver: nothing here loops over anything.
 *
 * THE MACHINE OWNS NOTHING BUT THE CONTINUATION STATE. Its `visit` walks SessionHistoryApply's five value
 * fields plus the fire request's buffer, which is the same list `fini` releases — one list, so a field added to the struct is
 * added to both by being added to sh_apply_free and to this. */
typedef struct {
    JSStepHdr           hdr;   /* FIRST — the driver writes the def and the operand bounds through it */
    SessionHistoryApply apply;
    JSValue             navigables;    /* the traversable's (sh_navigables), once its delta is resolved (owned) */
    uint32_t            at;            /* the one being updated */
    uint32_t            begin;         /* the traversable's step as this began */
    /* §7.4.6.1 step 5's traverse navigate event, and the step it asks about, held across its dispatch. */
    NavigateEventFireWork fire;
    uint32_t            target;
    uint8_t             involvement;   /* §7.4.3's userInvolvement, a UserNavigationInvolvement */
    uint8_t             ua_phase;      /* the history-action activation question's (core/html/user_activation.h) */
} SHTraverseState;

static void js_sh_traverse_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    SHTraverseState *s = st;

    v->val(ctx, &s->navigables);
    sh_apply_visit(ctx, &s->apply, v);
    navigate_event_fire_work_visit(ctx, &s->fire, v);
}

/* Whether the traversable's active Document made the entry at `step`. */
static bool sh_step_is_held(JSContext *ctx, uint32_t step)
{
    JSContext *top = sh_traversable_realm(ctx);
    JSValue e = sh_target_history_entry(top, step);
    const bool held = JS_IsObject(e);

    JS_FreeValue(top, e);
    return held;
}

/* The page's own traversal of the presented traversable by `delta`, to no entry its Document holds, stated to the zone
   (`history.go`). */
static void sh_notify_elsewhere(JSContext *ctx, int32_t delta)
{
    char number[16];
    const char *const fields[] = { number };
    char *op;

    snprintf(number, sizeof number, "%d", (int)delta);
    op = engine_notice_build("history.go", fields, sizeof fields / sizeof fields[0]);
    engine_host_notify(ctx, op);
    free(op);
}

/* Whether the traversal's step changes navigable `nav`, whose realm is `*prealm` then: its target entry is not its active
   one. False for one this agent no longer holds, and for one with no entry at that step (sh_target_history_entry). */
static bool sh_traverse_changes(JSContext *ctx, JSValueConst nav, uint32_t step, JSContext **prealm)
{
    JSValue target, active;
    bool changes;

    if (window_proxy_destroyed(nav) || window_proxy_is_remote(nav) || !window_proxy_materialized(nav)) return false;
    *prealm = window_proxy_realm(ctx, nav);
    target = sh_target_history_entry(*prealm, step);
    active = sh_active_entry(*prealm);
    changes = JS_IsObject(target) && JS_VALUE_GET_PTR(target) != JS_VALUE_GET_PTR(active);
    JS_FreeValue(*prealm, active);
    JS_FreeValue(*prealm, target);
    return changes;
}

/* §7.4.6.1 step 3: whether the initiator may navigate every navigable the step changes. A script's traversal carries its
   document's source snapshot params as the job's last three arguments (sh_traverse_callee), the browser UI's none. */
static bool sh_traverse_initiator_may(JSContext *ctx, const SHTraverseState *s, JSValueConst nav)
{
    JSValueConst source = step_arg(&s->hdr, 2);
    uint32_t flags;

    if (JS_IsNull(source)) return true;
    JS_ToUint32(ctx, &flags, step_arg(&s->hdr, 3));
    switch (navigation_sandboxing_allowed_from(ctx, source, (SandboxFlags)flags, nav)) {
    case NAVIGATION_SANDBOXING_ALLOWED: return true;
    case NAVIGATION_SANDBOXING_DISALLOWED: return false;
    case NAVIGATION_SANDBOXING_ASK_ACTIVATION: break;
    }
    return navigation_sandboxing_flags_allow((SandboxFlags)flags, JS_ToBool(ctx, step_arg(&s->hdr, 4)));
}

static bool sh_traverse_initiator_allowed(JSContext *ctx, const SHTraverseState *s)
{
    uint32_t n = list_len(ctx, s->navigables), i;
    bool allowed = true;

    for (i = 0; i < n && allowed; i++) {
        JSValue nav = JS_GetPropertyUint32(ctx, s->navigables, i);
        JSContext *realm;

        allowed = !sh_traverse_changes(ctx, nav, s->target, &realm) || sh_traverse_initiator_may(ctx, s, nav);
        JS_FreeValue(ctx, nav);
    }
    return allowed;
}

/* The realm of the next navigable whose current entry this traversal changes, or NULL past the last. In tree order, so
   the traversable is updated before its descendants, as in Chrome 159.0.8154.112. A frame a listener has removed or
   navigated since the list was made is asked as it is now. */
static JSContext *sh_traverse_next(JSContext *ctx, SHTraverseState *s)
{
    for (uint32_t n = list_len(ctx, s->navigables); s->at < n; s->at++) {
        JSValue nav = JS_GetPropertyUint32(ctx, s->navigables, s->at);
        JSContext *realm;
        bool changes = sh_traverse_changes(ctx, nav, s->target, &realm);

        JS_FreeValue(ctx, nav);
        if (changes) return realm;
    }
    return NULL;
}

/* `ctx` is the traversable's realm; each navigable's steps run in its own. */
static int js_sh_traverse_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    SHTraverseState *s = st;
    uint32_t target = 0;
    int32_t delta = 0;
    bool proceed = false;
    JSContext *realm;
    int r;

    STEP_DISPATCH(SH_APPLY_STAGES, s->hdr.stage, SH_APPLY_ALGORITHM, JS_STEP_ABRUPT);

    STEP_ARM(SH_APPLY_STEP);
    {
        uint32_t involvement;

        /* STEPS 4.1-4.4. `delta` arrived as the job's first argument, already converted by §7.2.5's `optional long
           delta = 0` declaration — a `long` is 32 bits and signed, which is why the arithmetic below is. The
           second is steps 1-3's userInvolvement: "none" for a script's, "browser UI" for the person's. */
        DCHECK(JS_IsNumber(step_arg(&s->hdr, 0)) && JS_IsNumber(step_arg(&s->hdr, 1)),
               "§7.4.3's traversal job was given a delta or a user navigation involvement that is not a number "
               "— session_history_traverse_by_delta and session_history_traverse_flow write both");
        JS_ToInt32(ctx, &delta, step_arg(&s->hdr, 0));
        JS_ToUint32(ctx, &involvement, step_arg(&s->hdr, 1));
        DCHECK(involvement == USER_NAVIGATION_INVOLVEMENT_NONE || involvement == USER_NAVIGATION_INVOLVEMENT_BROWSER_UI,
               "§7.4.3's traversal job carried a user navigation involvement its steps 2-3 do not produce");
        s->involvement = (uint8_t)involvement;
        DCHECK(delta != 0, "§7.4.3's traversal job was enqueued with a delta of 0 — §7.2.5's delta traverse "
                           "step 4 answers that with a RELOAD and returns before it ever reaches §7.4.3");
        if (!sh_resolve_delta(ctx, delta, &target) || !sh_step_is_held(ctx, target)) {
            /* STEP 4.4: "if allSteps[targetStepIndex] does not exist, then ABORT THESE STEPS." A step another Document
               of the traversable made is one the zone knows, which keeps a presented traversable's entries. */
            if (engine_presents(sh_traversable_realm(ctx)) &&
                sh_traverse_initiator_may(ctx, s, document_window_proxy(sh_traversable_realm(ctx))))
                sh_notify_elsewhere(ctx, delta);
            JS_FreeValue(ctx, cb_result);
            return JS_STEP_DONE;
        }
        s->target = target;
        s->navigables = sh_navigables(ctx);
        if (!sh_traverse_initiator_allowed(ctx, s)) {   /* "initiator-disallowed" */
            JS_FreeValue(ctx, cb_result);
            return JS_STEP_DONE;
        }
        {
            JSValue trec = sh_traversable_record(ctx);

            s->begin = rec_uint(ctx, trec, SH_R_STEP);
            JS_FreeValue(ctx, trec);
        }
        JS_FreeValue(ctx, cb_result);
        STEP_GOTO(s->hdr.stage, SH_APPLY_ACTIVATION, &s->ua_phase, NULL);
        return JS_STEP_YIELD;
    }

    STEP_ARM(SH_APPLY_ACTIVATION);
    {
        bool history_action = false;

        realm = sh_traverse_next(ctx, s);
        if (realm == NULL) {
            JS_FreeValue(ctx, cb_result);
            sh_apply_history_step_done(ctx, "traverse", s->begin, s->target);
            return JS_STEP_DONE;
        }
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* §7.2.6.10.4 inner step 8's history-action activation, asked where that step asks it: a browser UI
           traversal of a top-level traversable to a same-document entry, inner step 1 not having returned. No
           step between here and step 8 runs the page's code (the traverse wrapper has no abort loop). */
        if (s->involvement == USER_NAVIGATION_INVOLVEMENT_BROWSER_UI &&
            window_proxy_is_top_level(document_window_proxy(realm)) &&
            !navigation_entries_and_events_disabled(realm)) {
            r = user_activation_history_action_run(realm, &s->hdr, &s->ua_phase, &history_action);
            if (r) return r;
        }
        /* The traverse navigate event: the traversable's is §7.4.6.1 step 5's check if unloading is canceled, which a
           listener may cancel, and a descendant's is step 12.7.2's, which none can. The entry's document is the
           navigable's own (sh_apply_history_step_begin asserts it). */
        {
            JSValue she = sh_target_history_entry(realm, s->target);
            JSValue url = JS_GetPropertyStr(realm, she, SH_E_URL);
            JSValue state = JS_GetPropertyStr(realm, she, SH_E_NAV_STATE);
            JSValue nhe = navigation_entry_of(realm, she);

            navigate_event_fire_work_start(&s->fire);
            navigate_event_fire_traverse_begin(realm, &s->fire, url, nhe, state, /*is_same_document*/ true,
                                               (UserNavigationInvolvement)s->involvement, history_action);
            JS_FreeValue(realm, nhe);
            JS_FreeValue(realm, state);
            JS_FreeValue(realm, url);
            JS_FreeValue(realm, she);
        }
        STEP_GOTO(s->hdr.stage, SH_APPLY_NAVIGATE, &s->ua_phase, NULL);
        return JS_STEP_YIELD;
    }

    STEP_ARM(SH_APPLY_NAVIGATE);
    realm = sh_navigable_at(ctx, s->navigables, s->at);
    r = navigate_event_fire_run(realm, &s->fire, cb_result, out_cb, out_argc, &proceed);
    if (r) return r;   /* parked on the page's `navigate` listeners, at a rest point of its own, or thrown */
    navigate_event_fire_work_release(realm, &s->fire);
    /* §7.4.6.1 step 5's "canceled-by-navigate": the traversable's current step stays where it was. */
    if (!proceed && s->at == 0) return JS_STEP_DONE;
    cb_result = JS_UNDEFINED;   /* the dispatch's answer was consumed by the inner algorithm */
    /* The listener may have removed or navigated the frame it ran in. */
    if (sh_traverse_next(ctx, s) != realm) {
        STEP_GOTO(s->hdr.stage, SH_APPLY_ACTIVATION, &s->ua_phase, NULL);
        return JS_STEP_YIELD;
    }
    sh_apply_history_step_begin(realm, &s->apply, s->target, "traverse");
    /* THE SAME SHARED TAIL AS THE HALF IT DRIVES, for the same reason: §7.4.6.1's second half owns all three
       stages, so a resume at either of the later two re-enters it and nothing above runs again. */
    STEP_ARM(SH_APPLY_NAV);
    STEP_ARM(SH_APPLY_POPSTATE);
    STEP_ARM(SH_APPLY_RESTORE_OPEN);
    STEP_ARM(SH_APPLY_RESTORE_AREA);
    realm = sh_navigable_at(ctx, s->navigables, s->at);
    r = sh_apply_history_step_finish(realm, &s->hdr, &s->apply, cb_result, out_cb, out_argc);
    /* THE MACHINE'S REST POINT IS THE ALGORITHM'S — one declaration (SH_APPLY_STAGES), copied rather than
       restated, so a parked traversal names the spec step it is parked at and cannot name a different one from
       the algorithm that parked it. */
    s->hdr.stage = s->apply.stage;
    if (r != 0) return r;   /* JS_STEP_CALL: parked on the popstate dispatch. JS_STEP_ABRUPT: it threw. */
    sh_apply_free(realm, &s->apply);
    s->at++;
    s->hdr.stage = SH_APPLY_ACTIVATION;
    return JS_STEP_YIELD;
}

static const JSTrampStepDef js_sh_traverse_def = {
    sizeof(SHTraverseState), js_sh_traverse_step, NULL, 0, .visit = js_sh_traverse_visit,
    .algorithm = SH_APPLY_ALGORITHM,
    .steps = SH_APPLY_STEPS,
    .host_steps = 1   /* minted only as a queued task's callee or a presented act's frame */
};
static int g_traverse_stepid = -1;

/* The traversal job's callee, minted in the traversable's realm `ctx`, and its arguments: §7.4.3's delta, steps 1 to 3's
   userInvolvement, and the source snapshot params of the document that asked: its navigable (null for the browser UI),
   its sandboxing flags and whether its Window has transient activation. */
#define SH_TRAVERSE_ARGS 5
static JSValue sh_traverse_callee(JSContext *ctx, int32_t delta, UserNavigationInvolvement involvement,
                                  JSContext *source, bool activated, JSValue argv[SH_TRAVERSE_ARGS])
{
    JSValue fn;

    DCHECK(g_slot != JS_INVALID_CLASS_ID && g_traverse_stepid >= 0,
           "§7.4.3's traversal ran before session_history_init declared the record and registered its machine");
    DCHECK(delta != 0, "§7.4.3 was reached with a delta of 0 — §7.2.5's delta traverse step 4 turns that into a "
                       "RELOAD of the document's node navigable, and the browser UI's reload is its own act");
    fn = JS_NewCFunction2(ctx, NULL, "traverse", SH_TRAVERSE_ARGS, JS_CFUNC_step, g_traverse_stepid);
    CHECK(!JS_IsException(fn), "the history traversal job's callee could not be allocated");
    argv[0] = JS_NewInt32(ctx, delta);
    argv[1] = JS_NewUint32(ctx, (uint32_t)involvement);
    argv[2] = source ? JS_DupValue(ctx, document_window_proxy(source)) : JS_NULL;
    argv[3] = JS_NewUint32(ctx, source ? (uint32_t)document_active_sandbox_flags(source) : 0);
    argv[4] = JS_NewBool(ctx, activated);
    return fn;
}

NavigationSandboxing session_history_traverse_sandboxing(JSContext *ctx)
{
    return navigation_sandboxing_allowed(ctx, document_window_proxy(sh_traversable_realm(ctx)));
}

/* §7.4.3's steps after the third are session history traversal steps appended to the traversable (§7.4.1.3), whose
   observable effects are global tasks on the navigation and traversal task source; both are the one task below. So
   `history.back()` never completes inside the script that asked. The work is the traversable's, and outlives a frame
   that asks and is then removed. */
void session_history_traverse_by_delta(JSContext *ctx, int32_t delta, bool has_transient_activation)
{
    JSContext *top = sh_traversable_realm(ctx);
    JSValue argv[SH_TRAVERSE_ARGS],
            fn = sh_traverse_callee(top, delta, USER_NAVIGATION_INVOLVEMENT_NONE, ctx, has_transient_activation, argv);

    JS_EnqueueCallTask(top, fn, SH_TRAVERSE_ARGS, (JSValueConst *)argv, TASK_SOURCE_NAVIGATION_AND_TRAVERSAL);
    JS_FreeValue(top, argv[2]);
    JS_FreeValue(top, fn);
}

JSValue *session_history_traverse_flow(JSContext *ctx, int32_t delta)
{
    JSValue argv[SH_TRAVERSE_ARGS],
            fn = sh_traverse_callee(ctx, delta, USER_NAVIGATION_INVOLVEMENT_BROWSER_UI, NULL, false, argv);
    JSValue *base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, SH_TRAVERSE_ARGS, (JSValueConst *)argv, false);

    JS_FreeValue(ctx, fn);
    CHECK(base != NULL, "the browser UI's history traversal frame could not be allocated");
    return base;
}

/* ---- what §7.2.5's members read ------------------------------------------------------------------------------ */

uint32_t session_history_entry_count(JSContext *ctx)
{
    JSValue entries = sh_entries(ctx);
    uint32_t n = list_len(ctx, entries);

    JS_FreeValue(ctx, entries);
    return n;
}

uint32_t session_history_length(JSContext *ctx)
{
    JSValue rec;

    rec = sh_record(ctx);
    uint32_t n = rec_uint(ctx, rec, SH_R_LENGTH);

    JS_FreeValue(ctx, rec);
    return n;
}

JSValue session_history_state(JSContext *ctx)
{
    JSValue rec = sh_record(ctx), v = JS_GetPropertyStr(ctx, rec, SH_R_STATE);

    JS_FreeValue(ctx, rec);
    return v;
}

const char *session_history_scroll_restoration(JSContext *ctx)
{
    JSValue e = sh_active_entry(ctx), v = JS_GetPropertyStr(ctx, e, SH_E_SCROLL);
    const char *s;

    JS_FreeValue(ctx, e);
    /* The two values are the IDL enumeration's, so the pointer can be a static: the setter below writes one of
       these two strings and nothing else, which is asserted there. */
    s = JS_ToCString(ctx, v);
    CHECK(s != NULL, "session history: a scroll restoration mode could not be read");
    JS_FreeValue(ctx, v);
    if (!strcmp(s, "manual")) { JS_FreeCString(ctx, s); return "manual"; }
    DCHECK(!strcmp(s, "auto"), "§7.4.1.1's scroll restoration mode held a value the ScrollRestoration "
                               "enumeration does not have — the setter is declared with the enumeration as its "
                               "IDL type, so a third value never reaches the field");
    JS_FreeCString(ctx, s);
    return "auto";
}

void session_history_set_scroll_restoration(JSContext *ctx, const char *mode)
{
    JSValue e;

    DCHECK(mode != NULL && (!strcmp(mode, "auto") || !strcmp(mode, "manual")),
           "§7.2.5's scrollRestoration setter was handed a value the ScrollRestoration enumeration does not "
           "have — the member declares IDL_ENUM, so Web IDL §3.7.6's setter returns before this for any other string");
    e = sh_active_entry(ctx);
    JS_SetPropertyStr(ctx, e, SH_E_SCROLL, JS_NewString(ctx, mode));
    if (engine_presents(ctx)) sh_state_entry(ctx, e);
    JS_FreeValue(ctx, e);
}

/* The next field of a seated entry's record, ended in place. */
static char *sh_field(char **at)
{
    char *field = *at, *end = field != NULL ? strchr(field, '\t') : NULL;

    CHECK(field != NULL, "the zone seated a Document with a history entry that has a field too few");
    if (end != NULL) *end = '\0';
    *at = end != NULL ? end + 1 : NULL;
    return field;
}

void session_history_seat_entry(JSContext *ctx, const char *record)
{
    char *own = strdup(record), *at = own, *mode, *x, *y, *b64;
    JSValue rec = sh_record(ctx), entry = sh_active_entry(ctx);
    uint32_t length, index;

    CHECK(own != NULL, "session history: OOM seating an entry");
    length = (uint32_t)strtoul(sh_field(&at), NULL, 10);
    index = (uint32_t)strtoul(sh_field(&at), NULL, 10);
    mode = sh_field(&at);
    x = sh_field(&at);
    y = sh_field(&at);
    b64 = sh_field(&at);
    CHECK(at == NULL && index < length && (!strcmp(mode, "auto") || !strcmp(mode, "manual")) && (*x != '\0') == (*y != '\0'),
          "the zone seated a Document with a history entry that is not one");
    DCHECK(session_history_entry_count(ctx) == 1 && window_proxy_is_top_level(document_window_proxy(ctx)),
           "a history entry was seated in a traversable that has made entries of its own, or in a frame");
    rec_set_uint(ctx, rec, SH_R_STEPS, length);
    rec_set_uint(ctx, rec, SH_R_STEP, index);
    rec_set_uint(ctx, entry, SH_E_STEP, index);
    sh_set_length_and_index(ctx, index);
    JS_SetPropertyStr(ctx, entry, SH_E_SCROLL, JS_NewString(ctx, mode));
    if (*x != '\0') {
        JSValue data = JS_NewObjectProto(ctx, JS_NULL);

        CHECK(!JS_IsException(data), "session history: OOM seating an entry's scroll position");
        JS_SetPropertyStr(ctx, data, "x", JS_NewFloat64(ctx, strtod(x, NULL)));
        JS_SetPropertyStr(ctx, data, "y", JS_NewFloat64(ctx, strtod(y, NULL)));
        JS_SetPropertyStr(ctx, entry, SH_E_SCROLLDATA, data);
        if (!strcmp(mode, "auto")) JS_SetPropertyStr(ctx, rec, SH_R_KEPT, JS_DupValue(ctx, data));
    }
    if (*b64 != '\0') {
        size_t n = strlen(b64), cap = JS_Base64DecodedMax(n) + 1;
        uint8_t *bytes = malloc(cap);
        int err = 0;

        CHECK(bytes != NULL, "session history: OOM seating an entry's state");
        n = JS_Base64Decode(bytes, cap, b64, n, &err);
        CHECK(!err, "the zone seated a history entry whose state is not base64");
        JS_SetPropertyStr(ctx, entry, SH_E_CLASSIC, JS_NewArrayBufferCopy(ctx, bytes, n));
        free(bytes);
        sh_restore_history_object_state(ctx, entry);
    }
    JS_FreeValue(ctx, entry);
    JS_FreeValue(ctx, rec);
    free(own);
}

bool session_history_kept_scroll(JSContext *ctx, double *x, double *y)
{
    JSValue rec = sh_record(ctx), kept = JS_GetPropertyStr(ctx, rec, SH_R_KEPT);
    const bool keeps = JS_IsObject(kept);

    if (keeps) {
        JSValue vx = JS_GetPropertyStr(ctx, kept, "x"), vy = JS_GetPropertyStr(ctx, kept, "y");

        JS_ToFloat64(ctx, x, vx);
        JS_ToFloat64(ctx, y, vy);
        JS_FreeValue(ctx, vx);
        JS_FreeValue(ctx, vy);
    }
    JS_FreeValue(ctx, kept);
    JS_FreeValue(ctx, rec);
    return keeps;
}

void session_history_drop_kept_scroll(JSContext *ctx)
{
    JSValue rec = sh_record(ctx);

    JS_SetPropertyStr(ctx, rec, SH_R_KEPT, JS_UNDEFINED);
    JS_FreeValue(ctx, rec);
}

/* ---- what §7.2.6's navigation API reads off a §7.4.1.1 entry ------------------------------------------------ */

/* The two UUIDs, as the strings §7.2.6.5's `key` and `id` return. They are read rather than computed: an
   entry's key and id are minted once, at sh_entry_new, and nothing rewrites them — §7.4.2.3.1's cross-document
   finalize is the one algorithm in the standard that ever assigns a key to an existing entry, and it is not in
   this build (sh_finalize_same_document_navigation names the asymmetry). */
static JSValue sh_entry_string(JSContext *ctx, JSValueConst e, const char *field)
{
    JSValue v = JS_GetPropertyStr(ctx, e, field);

    DCHECK(JS_IsString(v), "a §7.4.1.1 entry's navigation API key or ID is not a string — both are minted by "
                           "sh_entry_new and neither has another writer");
    return v;
}

JSValue session_history_entry_nav_key(JSContext *ctx, JSValueConst e)
{
    return sh_entry_string(ctx, e, SH_E_NAV_KEY);
}

JSValue session_history_entry_nav_id(JSContext *ctx, JSValueConst e)
{
    return sh_entry_string(ctx, e, SH_E_NAV_ID);
}

JSValue session_history_entry_url(JSContext *ctx, JSValueConst e)
{
    JSValue v = JS_GetPropertyStr(ctx, e, SH_E_URL);

    DCHECK(JS_IsString(v) || concolic_is(v), "a §7.4.1.1 entry's URL is no address value — sh_entry_new writes "
                                              "one and the field has no other writer");
    return v;
}

bool session_history_entry_is_this_document(JSContext *ctx, JSValueConst e)
{
    return sh_entry_is_this_document(ctx, e);
}

JSValue session_history_entry_nav_state(JSContext *ctx, JSValueConst e)
{
    JSValue buf = JS_GetPropertyStr(ctx, e, SH_E_NAV_STATE), v, values = JS_UNDEFINED;
    StructuredWithTransfer d;

    d.data.buf = JS_GetArrayBuffer(ctx, &d.data.len, buf);
    DCHECK(d.data.buf != NULL, "§7.4.1.1's navigation API state held something that is not the serialized bytes "
                               "— every writer of the field is in this file and every one writes an "
                               "ArrayBuffer");
    /* THE PAIR ENTRY, for the reason §7.4.6.2's restore gives above: these bytes may name a symbol, and the
       bare entry would hand the resolver no table to resolve it from. BORROWED bytes, so this record is never
       freed through structured_with_transfer_free. */
    d.holders = JS_UNDEFINED;
    d.symbols = JS_GetPropertyStr(ctx, e, SH_E_NAV_SYM);
    /* A FRESH DESERIALIZATION, which is what §7.2.6.5's `getState()` promises and why it is a method: "unless
       the state value is a primitive, entry.getState() !== entry.getState()". */
    v = structured_deserialize_transfer(ctx, &d, &values);
    /* THE SAME RE-KEYING AS §7.4.6.2's RESTORE ABOVE, LANDED IN THE SAME DIFF FOR
       §AND-THE-MIRROR-OF-THAT-IS-A-FIX-WHOSE-SITE-COUNT-IS-LARGER-THAN-ONE's REASON: the two were the only
       sites in this tree asking `is the resolution array empty` to mean `was anything moved`, and they are
       wrong for ONE reason, so repairing one and leaving the other would file the recurrence where nobody
       reading this file would meet it. The derivation that bounded the sweep, rather than the figure:
       `git grep -n 'structured_transfer_len(ctx, values) == 0'` answered these two and nothing else, and the
       two `ports` callers of the same array were read and are SAFE — they filter by BRAND
       (core/events/message_event.c's `message_event_ports_of`), which is not keyed on the numbering at all,
       so a rebuilt triple is excluded there by construction rather than by luck. The §9.5 broadcast caller
       names the array `rebuilt` and frees it, having already reasoned the dual nature out at its own site. */
    DCHECK(structured_moved_len(ctx, &d, values) == 0,
           "§7.2.6.5's getState deserialized MOVED values — §7.2.6.6's updateCurrentEntry names no transfer "
           "list and this read set `holders` to JS_UNDEFINED four lines up, so a received transferable here is "
           "this file disagreeing with itself. A REBUILT CONCOLIC TRIPLE IS NOT ONE OF THESE: an entry whose "
           "state carries unknown external input has a non-empty `symbols`, which structured_moved_len "
           "subtracts and the retired `== 0` form of this assert counted as a transfer");
    JS_FreeValue(ctx, values);
    JS_FreeValue(ctx, d.symbols);
    JS_FreeValue(ctx, buf);
    return v;
}

void session_history_entry_set_nav_state(JSContext *ctx, JSValueConst e, const StructuredWithTransfer *d)
{
    DCHECK(d != NULL && JS_IsUndefined(d->holders),
           "§7.2.6.6's updateCurrentEntry wrote a navigation API state whose record carries a holders list — "
           "that method names no transfer list, so a holders list here would mean a page had named a "
           "transferable it has no member for");
    JS_SetPropertyStr(ctx, (JSValue)e, SH_E_NAV_STATE, sh_state_buffer(ctx, &d->data));
    /* THE TABLE WITH THE BYTES, both from the caller's ONE record: taking one from here and one from the entry
       would resolve these bytes against another serialization's table. */
    JS_SetPropertyStr(ctx, (JSValue)e, SH_E_NAV_SYM, JS_DupValue(ctx, d->symbols));
}

/* ---- declaration and install --------------------------------------------------------------------------------- */

/* THE RECORD IS BUILT WITH THE REALM and the ENTRY with the DOCUMENT — see session_history.h for why the two
   cannot be one call. Both are baseline: a record or an entry made on first touch would belong to whichever
   flow happened to read first, and every flow that forked before it would have a history it never built. */
static void session_history_install_realm(JSContext *ctx)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL), entries;

    CHECK(!JS_IsException(rec), "session history: this realm's §7.4.1 record could not be allocated");
    entries = JS_NewArray(ctx);
    CHECK(!JS_IsException(entries), "session history: this realm's §7.4.1 entries list could not be allocated");
    JS_SetPropertyStr(ctx, rec, SH_R_ENTRIES, entries);
    JS_SetPropertyStr(ctx, rec, SH_R_STEP, JS_NewUint32(ctx, 0));
    JS_SetPropertyStr(ctx, rec, SH_R_STEPS, JS_NewUint32(ctx, 1));
    JS_SetPropertyStr(ctx, rec, SH_R_ACTIVE, JS_NULL);
    JS_SetPropertyStr(ctx, rec, SH_R_CURRENT, JS_NULL);
    JS_SetPropertyStr(ctx, rec, SH_R_LATEST, JS_NULL);
    /* §7.2.5: "Each History object has state, initially null … a length, initially 0 … an index, initially
       0." The two integers are corrected by the first apply-the-history-step, which the document install runs
       below; they are written here because a field with no value is a field a getter answers `undefined` for. */
    JS_SetPropertyStr(ctx, rec, SH_R_STATE, JS_NULL);
    JS_SetPropertyStr(ctx, rec, SH_R_LENGTH, JS_NewUint32(ctx, 0));
    JS_SetPropertyStr(ctx, rec, SH_R_INDEX, JS_NewUint32(ctx, 0));
    JS_SetPropertyStr(ctx, rec, SH_R_UUID, JS_NewUint32(ctx, 0));
    realm_value_set(ctx, g_slot, rec);
}

/* The step of a Document's first entry. A traversable's is 0; a child navigable's is its parent's target entry's
   (§7.3.1.3 "Child navigables"' create a new child navigable), and a Document that replaces another in one takes that
   one's active entry's. Never past the traversable's step: one created past it is shown at it.
   Named residual. Not covered: a frame's navigation, which is a push of a new step and keeps the entries before it, and
   the entries a traversable's earlier Documents made (session_history_follow_document). Next diff builds: the outgoing
   entries handed to this install with §7.4.6.1's cross-document arm, which a traversal back to them needs. Absence
   shows as: `history.length` not growing when a frame navigates, and a solving path ending at a `history.back()` to
   the Document before. */
static uint32_t sh_first_entry_step(JSContext *ctx)
{
    JSValueConst nav = document_window_proxy(ctx);
    JSContext *from;
    JSValue e, trec;
    uint32_t step, now;

    if (window_proxy_is_top_level(nav) || window_proxy_parent_is_peer(nav)) return 0;
    {
        JSValue up = window_proxy_parent_navigable(ctx, nav);

        if (!window_proxy_is(up) || window_proxy_is_remote(up) || !window_proxy_materialized(up)) {
            JS_FreeValue(ctx, up);
            return 0;
        }
        from = window_proxy_realm(ctx, up);
        JS_FreeValue(ctx, up);
    }
    trec = sh_traversable_record(from);
    now = rec_uint(from, trec, SH_R_STEP);
    JS_FreeValue(from, trec);
    if (window_proxy_materialized(nav) && window_proxy_realm(ctx, nav) != ctx) {
        e = sh_active_entry(window_proxy_realm(ctx, nav));
    } else {
        e = sh_target_history_entry(from, now);
        if (!JS_IsObject(e)) return now;   /* the parent itself was created past the step */
    }
    step = sh_entry_step(from, e);
    JS_FreeValue(from, e);
    return step < now ? step : now;
}

void session_history_install_document(JSContext *ctx)
{
    JSValue rec, entry, entries;
    StructuredData nul, undef;

    DCHECK(g_slot != JS_INVALID_CLASS_ID, "a document reached §7.4.1 before session_history_init declared the record");
    rec = sh_record(ctx);
    {
        JSValue prev = JS_GetPropertyStr(ctx, rec, SH_R_ACTIVE);
        bool none = JS_IsNull(prev);

        JS_FreeValue(ctx, prev);
        DCHECK(none, "a second Document was installed into one realm's session history — a realm is a Document "
                     "here, so that is a NAVIGATION, and a navigation appends an entry through §7.4.6's "
                     "activate-history-entry rather than replacing the list this navigable already has");
    }
    sh_serialize_primitive(ctx, JS_NULL, &nul);
    sh_serialize_primitive(ctx, JS_UNDEFINED, &undef);
    /* JS_UNDEFINED for the same reason the other initial entry gives: §7.4.1.1's two initial values are
       serialized PRIMITIVES through the plain entry, so neither has a symbol table. */
    entry = sh_entry_new(ctx, document_url_value(ctx), document_url_nav(ctx), sh_document_state_new(ctx),
                         sh_state_buffer(ctx, &nul),
                         JS_UNDEFINED, sh_state_buffer(ctx, &undef), JS_UNDEFINED, "auto");
    structured_data_free(ctx, &undef);
    structured_data_free(ctx, &nul);
    JS_SetPropertyStr(ctx, entry, SH_E_STEP, JS_NewUint32(ctx, sh_first_entry_step(ctx)));
    JS_SetPropertyStr(ctx, rec, SH_R_ACTIVE, JS_DupValue(ctx, entry));
    /* THE CURRENT SESSION HISTORY ENTRY IS THE SAME ONE while nothing is traversing — they diverge only between
       §7.4.6.1 setting the current entry and activate-history-entry making it active, which is the window a
       traversal is in flight in. It is written here rather than left null because §7.4.1.4's
       get-all-navigables-whose-current-session-history-entry-will-change reads it for the FIRST traversal, and a
       field with no value would make that read `undefined`. */
    JS_SetPropertyStr(ctx, rec, SH_R_CURRENT, JS_DupValue(ctx, entry));
    JS_SetPropertyStr(ctx, rec, SH_R_LATEST, JS_DupValue(ctx, entry));
    {
        /* An initial about:blank is not activated below, and its History answers the traversable's length too. */
        JSValue trec = sh_traversable_record(ctx);

        rec_set_uint(ctx, rec, SH_R_LENGTH, rec_uint(ctx, trec, SH_R_STEPS));
        rec_set_uint(ctx, rec, SH_R_INDEX, rec_uint(ctx, trec, SH_R_STEP));
        JS_FreeValue(ctx, trec);
    }
    entries = sh_entries(ctx);
    DCHECK(list_len(ctx, entries) == 0, "a realm's session history entries were not empty when its Document was "
                                        "installed — a realm is installed once");
    sh_list_put(ctx, entries, 0, entry);   /* consumes it */
    JS_FreeValue(ctx, entries);
    /* A Document its navigable already presents is active now; a navigated one is presented by the navigation that
       built it, which runs this after window_proxy_navigate. Until then the navigable answers for the outgoing
       Document. */
    if (window_proxy_realm_of_document(document_doc(ctx)) == ctx) session_history_new_document_activated(ctx);
    JS_FreeValue(ctx, rec);
}

void session_history_follow_document(JSContext *ctx, JSContext *outgoing, const char *handling)
{
    JSValue from = sh_record(outgoing), rec = sh_record(ctx), entry = sh_active_entry(ctx);
    const bool push = !strcmp(handling, "push");
    const uint32_t step = rec_uint(outgoing, from, SH_R_STEP) + (push ? 1 : 0);

    /* The outgoing Document's entry, whose position the zone keeps for a traversal back to it. */
    if (engine_presents(ctx)) {
        JSValue left = sh_active_entry(outgoing);

        sh_save_persisted_state(outgoing, left);
        sh_state_entry(outgoing, left);
        JS_FreeValue(outgoing, left);
    }
    DCHECK(window_proxy_is_top_level(document_window_proxy(ctx)) && session_history_entry_count(ctx) == 1,
           "a traversable's Document followed another as a frame's, or with entries of its own");
    rec_set_uint(ctx, rec, SH_R_STEPS, push ? step + 1 : rec_uint(outgoing, from, SH_R_STEPS));
    rec_set_uint(ctx, rec, SH_R_STEP, step);
    rec_set_uint(ctx, entry, SH_E_STEP, step);
    JS_FreeValue(ctx, entry);
    JS_FreeValue(ctx, rec);
    JS_FreeValue(outgoing, from);
}

void session_history_new_document_activated(JSContext *ctx)
{
    JSValue for_nav, active;

    DCHECK(window_proxy_realm_of_document(document_doc(ctx)) == ctx,
           "a Document its navigable does not yet present was activated — its entries and events are disabled, so "
           "§7.2.6.4 would leave its current entry index at −1");
    {
        JSValue trec = sh_traversable_record(ctx);
        uint32_t step = rec_uint(ctx, trec, SH_R_STEP);

        JS_FreeValue(ctx, trec);
        sh_set_length_and_index(ctx, step);   /* §7.4.6.1's update for navigable creation/destruction */
    }
    /* After the entry is in the list: §7.4.1.4's get-session-history-entries-for-the-navigation-API reads that
       list, and §7.2.6.4 step 5 looks the initial entry up inside it. */
    for_nav = session_history_entries_for_navigation_api(ctx);
    active = sh_active_entry(ctx);
    navigation_initialize_entries(ctx, for_nav, active);
    JS_FreeValue(ctx, active);
    JS_FreeValue(ctx, for_nav);
}

void session_history_document_navigated(JSContext *ctx, const char *handling)
{
    const char *const fields[] = { handling, world_doc_name(document_doc(ctx)), document_url(ctx) };
    char *op;

    if (!engine_presents(ctx)) return;
    op = engine_notice_build("history.load", fields, sizeof fields / sizeof fields[0]);
    engine_host_notify(ctx, op);
    free(op);
}

void session_history_document_left(JSContext *ctx, const char *handling, uint32_t incoming)
{
    const char *const fields[] = { handling, world_doc_name(incoming) };
    char *op = engine_notice_build("history.leave", fields, sizeof fields / sizeof fields[0]);

    session_history_state_active_entry(ctx);
    engine_host_notify(ctx, op);
    free(op);
}

void session_history_init(JSContext *ctx)
{
    DCHECK(g_slot == JS_INVALID_CLASS_ID, "session_history_init ran twice — §7.4.1's record is declared once per AGENT");
    g_slot = realm_value_declare(ctx, "HTML §7.4.1 the session history entries, the current session history "
                                      "step, and the History object's state, length and index");
    /* What this component holds for the agent, declared (core/agent_state.h). The traversal machine is
       registered here, with the agent, so no flow writes its id. */
    agent_state_realm_slot("session_history", &g_slot,
                           "HTML §7.4.1 Session history's realm-value slot for the session history entries, the "
                           "current session history step and the History object's state, length and index — and this "
                           "component's declaration latch");
    {
        static const IdlArgType FIVE_ANY[5] = { IDL_ANY, IDL_ANY, IDL_ANY, IDL_ANY, IDL_ANY };

        g_fragment_door_id = idl_method_id_step(ctx, FIVE_ANY, 5, NULL, 0, &SHFRAG_DOOR_DECL, 0);
        agent_state_id("session_history", &g_fragment_door_id,
                       "HTML §7.4.2.2 navigate step 16's fragment door, declared with the IDL pool");
    }
    g_traverse_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_sh_traverse_def);
    CHECK(g_traverse_stepid >= 0, "§7.4.3's traversal machine could not be registered with this runtime");
    agent_state_id("session_history", &g_traverse_stepid,
                   "HTML §7.4.3 Reloading and traversing's traverse-the-history-by-a-delta step definition, "
                   "registered with the runtime");
    realm_declare_intrinsic(session_history_install_realm);
}

void session_history_free(void)
{
    /* The records are the REALMS' — each is released with its context. What the agent holds is the slot and the
       traversal machine's registered id, and both name things in a runtime that is going away with them. */
    g_slot = JS_INVALID_CLASS_ID;
    g_traverse_stepid = -1;
    g_fragment_door_id = -1;
}
