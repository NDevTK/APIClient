/* HTML §7.2.4 "The Location interface". It is where the attacker's URL enters a page.

   - origin, protocol, host, hostname and port are the principal, and are concrete: a page builds its request
     URLs from them, and no history change can alter them (§7.2.5, can have its URL rewritten).
   - The path, the query and the fragment are the attacker's, each a source of its own, since a browser
     percent-encodes them differently; pathname, search, hash and href are derived from them. The first two reach the
     server, so a value delivered in either holds only where the server answers that address with this document. It
     is assumed of a query and stated of a path (solver/attack.c): of 18 sites asked on 22 December 2026, all 18
     answered another query with the same scripts and 2 another path.
   - Of an address the page computed, every member is derived (loc_of_address).

   Every member is [LegacyUnforgeable], so it is a non-configurable property of the object itself and the
   prototype has none (Web IDL §3.4.10): a page cannot change what a Location says its URL is. Every member
   reads the document's address when it is called, since a navigation changes it. */

/* Named residual. Not covered: a relative URL, which resolves against the bytes of the document base URL and so against
   a known path. Next diff builds: the document base URL as an address value (core/dom/document.h). Absence shows as:
   `fetch('x.json')` whose endpoint names a fixed directory where the attacker's path decides it. */
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "solver/concolic.h"
#include "core/idl_lang_types.h"
#include "solver/solve.h"        /* the URL sink */
#include "solver/world.h"        /* whether this agent hosts the document */
#include "core/agent_state.h"
#include "core/frame/location.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/url/url.h"
#include "core/html/parse_url.h"
#include "core/dom/document.h"   /* the document's address */
#include "core/encoding/encoding.h"      /* the document's encoding, for the search setter */
#include "core/frame/navigation_sandboxing.h"   /* §7.4.2.4, for a fragment destination */
#include "core/html/user_activation.h"   /* transient activation */
#include "core/frame/navigable.h"        /* navigate and reload */
#include "core/frame/remote_location.h"   /* CrossOriginProperties(Location) */
#include "core/frame/session_history.h"  /* navigate to a fragment */
#include "core/frame/window_proxy.h"     /* whether the browsing context is null */
#include "core/html/dom_string_list.h"   /* ancestorOrigins */
#include "solver/reclaim.h"
#include <lexbor/core/base.h>   /* lexbor_malloc, the allocator that reports a refusal to the engine */

/* What §7.2.1.3.1's CrossOriginProperties(Location) lets another origin do with an attribute. */
typedef enum {
    /* Not on the list: a SecurityError. */
    LOC_XO_NONE = 0,
    /* It may be written and not read. That is `href` alone, by which one document navigates another. */
    LOC_XO_SETTER,
} LocCrossOrigin;

/* The attributes that read and write the url, in the IDL's order: the name, the cross-origin entry, and whether
   it is readonly. A member's magic is its index. `ancestorOrigins` reads something else and is not here. */
#define LOC_MEMBERS(X)                                     \
    X(HREF,     "href",     LOC_XO_SETTER, false)          \
    X(ORIGIN,   "origin",   LOC_XO_NONE,   true)           \
    X(PROTOCOL, "protocol", LOC_XO_NONE,   false)          \
    X(HOST,     "host",     LOC_XO_NONE,   false)          \
    X(HOSTNAME, "hostname", LOC_XO_NONE,   false)          \
    X(PORT,     "port",     LOC_XO_NONE,   false)          \
    X(PATHNAME, "pathname", LOC_XO_NONE,   false)          \
    X(SEARCH,   "search",   LOC_XO_NONE,   false)          \
    X(HASH,     "hash",     LOC_XO_NONE,   false)

#define LOC_ENUM_ONE(id, str, xo, ro) LOC_##id,
#define LOC_NAME_ONE(id, str, xo, ro) str,
#define LOC_XO_ONE(id, str, xo, ro)   xo,
#define LOC_RO_ONE(id, str, xo, ro)   ro,
/* The name of the derivation a setter makes of its value (loc_destination). */
#define LOC_SETTER_OP_ONE(id, str, xo, ro) "Location." str "=",

enum { LOC_MEMBERS(LOC_ENUM_ONE) LOC_N };
static const char *const LOC_NAME[] = { LOC_MEMBERS(LOC_NAME_ONE) };
static const LocCrossOrigin LOC_XO[] = { LOC_MEMBERS(LOC_XO_ONE) };
static const bool LOC_READONLY[] = { LOC_MEMBERS(LOC_RO_ONE) };
static const char *const LOC_SETTER_OP[] = { LOC_MEMBERS(LOC_SETTER_OP_ONE) };

/* The magic of assign and replace. */
enum { LOC_ASSIGN, LOC_REPLACE };
/* Their derivations' names, by that magic. */

/* The class is the brand (Web IDL §3.7.6 "Attributes", §3.7.7 "Operations"). */
static JSClassID g_loc_class;
static JSClassID g_obj_slot = JS_INVALID_CLASS_ID;   /* this realm's Location */
/* The Location's associated empty DOMStringList, which ancestorOrigins answers when there is no relevant
   Document. It is kept because every read must answer the same object. */
static JSClassID g_empty_asl_slot = JS_INVALID_CLASS_ID;

/* Declared once per agent; -1 for a readonly attribute. */
static int g_loc_set[LOC_N];
static int g_loc_assign = -1, g_loc_replace = -1, g_loc_reload = -1;
/* The setter of the Window's `location`, which is [PutForwards=href]. */
static int g_win_location_set = -1;

static bool loc_brand(JSContext *ctx, JSValueConst this_val)
{
    DCHECK(g_loc_class != 0, "a Location member ran before location_init declared the class — the member is an "
                             "own property of an object the per-realm install builds, so there is no route here "
                             "that has not run the declaration first");
    if (JS_GetClassID(this_val) == g_loc_class) return true;
    JS_ThrowTypeError(ctx, "a Location member was reached on something that is not a Location");
    return false;
}

/* Asserts that the receiver is this realm's Location. A member runs in the realm that defined it, and would
   read that document's address for another's Location. */
static void loc_assert_this_realm(JSContext *ctx, JSValueConst this_val)
{
    JSValue own = realm_value_get(ctx, g_obj_slot);
    bool same = JS_VALUE_GET_PTR(own) == JS_VALUE_GET_PTR(this_val);

    JS_FreeValue(ctx, own);
    DCHECK(same, "a Location member was reached on ONE realm's Location through ANOTHER realm's getter — the "
                 "getter reads document_base_url of ITS OWN realm, so the answer would be a different "
                 "document's address wearing this document's Location. BUILD the Location that carries its own "
                 "realm: give the instance its realm as its class opaque (with the finalizer, gc_mark and "
                 "cow_capture_host_record contract that entails) so the member reads it off THIS");
}

/* Whether this Location's relevant Document is null, which is when its browsing context is: after §7.5.10
   "Destroying documents", and after an opener policy swapped the browsing context group. Every setter and
   method then returns before it can throw. */
static bool loc_document_is_null(JSContext *ctx)
{
    JSValueConst proxy = document_window_proxy(ctx);

    return !window_proxy_is(proxy) || window_proxy_browsing_context_null(ctx, proxy);
}

/* §7.2.4's security check: the relevant Document's origin is same origin-domain with the entry settings
   object's. It always is, because an instance is one origin-keyed agent cluster and this agent hosts the
   Document, which is what is asserted. The href setter and replace have no such check in the standard. */
static void loc_assert_same_origin_domain(JSContext *ctx)
{
    DCHECK(world_doc_hosted(document_doc(ctx)),
           "§7.2.4's security check ran against a Document a PEER INSTANCE holds — an instance is an "
           "origin-keyed agent cluster, so a Document this agent hosts is same origin-domain with every realm "
           "the entry settings object could be, and that premise is the ONLY reason this check can be a "
           "constant. A Location whose Document lives elsewhere needs the real comparison: §7.2.1's filtered "
           "cross-origin object, and a SecurityError for the members outside CrossOriginProperties(Location)");
}

/* This Location's url: the document's address, or about:blank when there is no relevant Document. The caller
   frees `rec`. */
static void loc_url(JSContext *ctx, UrlRecord *rec)
{
    const char *addr = loc_document_is_null(ctx) ? "about:blank" : document_url(ctx);

    CHECK(url_parse(rec, addr, strlen(addr), NULL),
          "this realm's document address is not a URL — the host captured something this engine cannot make a "
          "principal out of");
}

/* A string of the serialization `owned`, which it frees. */
static JSValue loc_string(JSContext *ctx, char *owned)
{
    JSValue v;

    CHECK(owned != NULL, "a Location member's serialization could not be allocated");
    v = JS_NewString(ctx, owned);
    free(owned);
    CHECK(!JS_IsException(v), "a Location member's string could not be allocated");
    return v;
}

static char *loc_concat(const char *a, const char *b)
{
    size_t na, nb;
    char *r;

    CHECK(a != NULL && b != NULL,
          "a Location member joined a serialization that is not there — every url_serialize_* answers with an "
          "allocated string, the empty one included, so a NULL here is an allocation that was never checked");
    na = strlen(a); nb = strlen(b);
    r = lexbor_malloc(na + nb + 1);
    CHECK(r, "location: OOM building an address");
    memcpy(r, a, na);
    memcpy(r + na, b, nb);
    r[na + nb] = 0;
    return r;
}

/* A member's answer over the document's address. Where the page computed the address, the answer is a
   derivation of it under `op`, so a later branch on it forks. `owned` is the serialization of the address's
   example, and is freed.

   The principal's five members never come here, nor the attacker's own query and fragment
   (loc_attacker_component), whose reads are the sources. `member` is the URL_* index of the part, or -1: where
   url.c kept the record of the address, url_member_unknown answers, and is concrete when the page's own bytes
   decide the member. */
static JSValue loc_of_address(JSContext *ctx, char *owned, const char *op, int member)
{
    JSValue computed = loc_string(ctx, owned);
    JSValue addr, derived;
    const JSValue *rec;

    if (loc_document_is_null(ctx)) return computed;
    addr = document_url_value(ctx);
    if (!concolic_is(addr)) { JS_FreeValue(ctx, addr); return computed; }
    /* The href of a record url.c keeps answers the member url.c derives, concrete where its page bytes decide it. */
    if (member >= 0 && concolic_kept_operands(addr, "href", &rec) == 1) {
        JS_FreeValue(ctx, computed);
        derived = url_member_unknown(ctx, rec[0], member);
        JS_FreeValue(ctx, addr);
        return derived;
    }
    derived = concolic_builtin_hook(ctx, addr, op, computed);   /* consumes `computed` */
    JS_FreeValue(ctx, addr);
    DCHECK(concolic_is(derived),
           "a Location member over a COMPUTED address answered with something that is not a derivation — the "
           "address is unknown external input, so every serialization of it is, and a plain string here is the "
           "collapse to bare-concrete that deletes the arm a later branch on this member would have forked");
    return derived;
}

/* The three components an attacker writes. `delim` begins the component in a serialization, and for the path is its
   first `/`, which the component leaves out and which is always there; a null query or fragment has no delimiter. */
typedef enum { LOC_PATH = 0, LOC_QUERY, LOC_FRAGMENT, LOC_COMPONENTS } LocComponent;
static const struct {
    const char *src, *shape, *getter, *member, *serialize;
    char delim;
    unsigned nav;   /* DOCUMENT_URL_NAV_* */
    int set, url_member;
} LOC_PART[LOC_COMPONENTS] = {
    [LOC_PATH] = { LOCATION_PATH_SRC, LOCATION_PATH_SHAPE, LOCATION_PATHNAME_SRC, "pathname",
                   "serialize(path)", '/', DOCUMENT_URL_NAV_PATH, URL_SET_SPECIAL_PATH, URL_PATHNAME },
    [LOC_QUERY] = { LOCATION_QUERY_SRC, LOCATION_QUERY_SHAPE, LOCATION_SEARCH_SRC, "search",
                    "serialize(query)", '?', DOCUMENT_URL_NAV_QUERY, URL_SET_SPECIAL_QUERY, URL_SEARCH },
    [LOC_FRAGMENT] = { LOCATION_FRAGMENT_SRC, LOCATION_FRAGMENT_SHAPE, LOCATION_HASH_SRC, "hash",
                       "serialize(fragment)", '#', DOCUMENT_URL_NAV_FRAGMENT, URL_SET_FRAGMENT, URL_HASH },
};

/* Component `c` of `rec`'s, or NULL for a null one. A path is the caller's to free through `*owned`. */
static const char *loc_part(const UrlRecord *rec, LocComponent c, char **owned)
{
    *owned = NULL;
    if (c == LOC_QUERY) return rec->query;
    if (c == LOC_FRAGMENT) return rec->fragment;
    *owned = url_serialize_path(rec);
    CHECK(*owned != NULL, "location: OOM serializing a path");
    DCHECK((*owned)[0] == '/', "an HTTP(S) URL's path does not begin with `/`");
    return *owned + 1;
}

/* The getter's answer over the component's own bytes, which the caller frees: the path with its first `/`, and the
   query or fragment with its delimiter, or "" for a null or an empty one (step 2 of the search and hash getters). */
static char *loc_getter_bytes(const UrlRecord *rec, LocComponent c)
{
    const char delim[2] = { LOC_PART[c].delim, 0 };
    char *owned = NULL, *out;
    const char *part;

    if (c == LOC_PATH) {
        out = url_serialize_path(rec);
        CHECK(out != NULL, "location: OOM serializing a path");
        return out;
    }
    part = loc_part(rec, c, &owned);
    return part && *part ? loc_concat(delim, part) : loc_concat("", "");
}

/* Whether the attacker's own navigation produces this Location's address, so that its path, query and fragment
   are attacker sources: a top-level traversable that no page opened, at an HTTP(S) URL. Any other document's
   address is the page's (a frame's or a popup's) or the standard's (about:blank, about:srcdoc). One the page's own
   navigation loaded in the top-level traversable counts, since the attacker can open that address too. */
static bool loc_attacker_addressed(JSContext *ctx, const char *scheme)
{
    JSValueConst proxy;

    if (loc_document_is_null(ctx)) return false;
    proxy = document_window_proxy(ctx);
    return window_proxy_is_top_level(proxy) && !window_proxy_opened_by_page(proxy) && url_scheme_is_http_s(scheme);
}

/* Whether component `c` is the attacker's: the address is (loc_attacker_addressed), and the component still holds what
   that navigation brought (document_url_nav). One the page has written since is the page's, and a traversal back to
   the navigation's entry makes it the attacker's again. */
static bool loc_attacker_component(JSContext *ctx, const char *scheme, LocComponent c)
{
    return loc_attacker_addressed(ctx, scheme) && (document_url_nav(ctx) & LOC_PART[c].nav);
}

/* The scheme of the document's address, read from its serialization. A parse would charge work, and a getter
   asks this before a rest that it may repeat. The caller frees it. */
static char *loc_address_scheme(JSContext *ctx)
{
    const char *addr = loc_document_is_null(ctx) ? "about:blank" : document_url(ctx);
    const char *colon = strchr(addr, ':');
    char *out;

    CHECK(colon != NULL, "this realm's document address is no serialized URL — the document asserts it has one");
    out = malloc((size_t)(colon - addr) + 1);
    CHECK(out != NULL, "location: OOM reading the address's scheme");
    memcpy(out, addr, (size_t)(colon - addr));
    out[colon - addr] = 0;
    return out;
}

char *location_attack_address(const char *address, const char *src, const char *read)
{
    LocComponent c = LOC_COMPONENTS;
    char *out, *owned;
    UrlRecord rec, back;

    for (int i = 0; i < LOC_COMPONENTS; i++)
        if (!strcmp(src, LOC_PART[i].src)) c = (LocComponent)i;
    CHECK(c != LOC_COMPONENTS, "an attack address was asked for a source that is no component this file declares");
    CHECK(url_parse(&rec, address, strlen(address), NULL), "an attack address is built on no URL");
    if (c == LOC_PATH) {
        char *path = loc_concat("/", read);

        (void)url_member_set(&rec, URL_PATHNAME, path, strlen(path));
        free(path);
    } else {
        char **part = c == LOC_QUERY ? &rec.query : &rec.fragment;

        if (!*read && !*part) {   /* the loaded address answers it (loc_component_read) */
            url_record_free(&rec);
            out = reclaim_strdup(address);
            CHECK(out, "location: OOM composing an attack address");
            return out;
        }
        free(*part);
        *part = reclaim_strdup(read);
        CHECK(*part, "location: OOM composing an attack address");
    }
    out = url_serialize(&rec, /*exclude_fragment*/ false);
    CHECK(out, "location: OOM serializing an attack address");
    CHECK(url_parse(&back, out, strlen(out), NULL), "an attack address does not parse back");
    {
        const char *got = loc_part(&back, c, &owned);

        DCHECKF(got && !strcmp(got, read),
                "the attack address `%s` reads `%s` back as `%s` where the engine's delivery answered `%s` — "
                "the component's declared percent-encode set and URL §4.4's parse disagree", out, src,
                got ? got : "(null)", read);
        free(owned);
    }
    url_record_free(&back);
    url_record_free(&rec);
    return out;
}

char *location_address_path(const char *address)
{
    UrlRecord u;
    char *path;

    CHECK(url_parse(&u, address, strlen(address), NULL), "the path of an attack's address was asked of no URL");
    path = url_serialize_path(&u);
    CHECK(path, "location: OOM serializing a path");
    url_record_free(&u);
    return path;
}

char *location_address_query(const char *address)
{
    UrlRecord u;
    char *query;

    CHECK(url_parse(&u, address, strlen(address), NULL), "the query of an attack's address was asked of no URL");
    query = u.query ? reclaim_malloc(strlen(u.query) + 2) : reclaim_strdup("");
    CHECK(query, "location: OOM copying a query");
    if (u.query) {
        query[0] = '?';
        strcpy(query + 1, u.query);
    }
    url_record_free(&u);
    return query;
}

/* The read of an attacker's component: null (never the path) or a string, with the component of the address that was
   loaded as its example. It is made for each read, because a candidate run delivers its bytes where the source is
   made. An empty delivery is null where the loaded address has none: it says what the getter answers, and the address
   needs no delimiter for it (location_attack_address). */
static JSValue loc_component_read(JSContext *ctx, const UrlRecord *rec, LocComponent c)
{
    char *owned;
    const char *part = loc_part(rec, c, &owned);
    const bool none = part == NULL;
    JSValue ex, pin;

    DCHECK(loc_attacker_component(ctx, rec->scheme, c),
           "an attacker URL source was minted for a component of a Location that no attacker navigation produced, "
           "or that the page wrote since");
    /* A path that pinned the component's getter has decided the component: the answer without its delimiter, or, for
       "", null or empty as the address has it. A candidate's delivery is never replaced by a pin. */
    pin = concolic_src_delivering(LOC_PART[c].src) ? JS_UNINITIALIZED : concolic_getter_pin(ctx, LOC_PART[c].getter);
    if (!JS_IsUninitialized(pin)) {
        const char *b = JS_IsString(pin) ? JS_ToCString(ctx, pin) : NULL;

        DCHECK(b != NULL, "an address component's getter was pinned to something that is not a String");
        DCHECK(*b ? b[0] == LOC_PART[c].delim : c != LOC_PATH,
               "an address component's getter was pinned to a String it does not answer: one its delimiter does not "
               "begin, or an empty pathname");
        ex = *b ? JS_NewString(ctx, b + 1) : part && !*part ? JS_NewString(ctx, "") : JS_NULL;
        JS_FreeCString(ctx, b);
        JS_FreeValue(ctx, pin);
        free(owned);
        CHECK(!JS_IsException(ex), "location: OOM spelling a pinned component");
        return ex;
    }
    ex = part ? JS_NewString(ctx, part) : JS_NULL;
    free(owned);
    CHECK(!JS_IsException(ex), "location: OOM spelling a component's example");
    ex = concolic_source_wrap(ctx, LOC_PART[c].shape, LOC_PART[c].src,
                              c == LOC_PATH ? CONCOLIC_TYF_STRING : CONCOLIC_TYF_NULL | CONCOLIC_TYF_STRING, ex);
    if (none && JS_IsString(ex)) {
        size_t n = 0;
        const char *b = JS_ToCStringLen(ctx, &n, ex);

        CHECK(b != NULL, "location: OOM reading a delivered component");
        JS_FreeCString(ctx, b);
        if (n == 0) { JS_FreeValue(ctx, ex); return JS_NULL; }
    }
    return ex;
}

/* A component as a string after `delim`, or "" for null. With `empty_is_absent` an empty one is "" too, which
   is the search and hash getters' step 2; without, it is the delimiter alone (URL §4.5 "URL serializing" steps
   6 and 7). `component` is borrowed, and the caller frees the answer. */
static char *loc_component_string(JSContext *ctx, JSValueConst component, char delim, bool empty_is_absent)
{
    const char *b;
    char lead[2] = { delim, 0 }, *out;

    if (JS_IsNull(component)) return loc_concat("", "");
    DCHECK(JS_IsString(component), "an address component's value is neither null nor a String");
    b = JS_ToCString(ctx, component);
    CHECK(b != NULL, "location: OOM reading an address component");
    out = empty_is_absent && !*b ? loc_concat("", "") : loc_concat(lead, b);
    JS_FreeCString(ctx, b);
    return out;
}

/* The pathname, search or hash getter over the attacker's component. A candidate's or a pinned component is a string or
   null, and the answer is then concrete. */
static JSValue loc_source(JSContext *ctx, const UrlRecord *rec, LocComponent c)
{
    JSValue part = loc_component_read(ctx, rec, c), v;

    v = concolic_is(part) ? concolic_component_getter(ctx, part)
                          : loc_string(ctx, loc_component_string(ctx, part, LOC_PART[c].delim, c != LOC_PATH));
    JS_FreeValue(ctx, part);
    return v;
}

/* The pathname, search or hash getter. */
static JSValue loc_component_get(JSContext *ctx, const UrlRecord *rec, LocComponent c)
{
    if (loc_attacker_component(ctx, rec->scheme, c)) return loc_source(ctx, rec, c);
    return loc_of_address(ctx, loc_getter_bytes(rec, c), LOC_PART[c].member, LOC_PART[c].url_member);
}

/* URL §4.5 steps 6 and 7 for the attacker's component: its delimiter and units, or nothing for null. It is a
   derivation over the component read, and its domain is empty or the delimiter and the units the component's
   percent-encode set leaves. Consumes `part`. */
static JSValue loc_serialized_component(JSContext *ctx, JSValue part, LocComponent c)
{
    uint32_t pairs[2 * URL_COMPONENT_UNIT_PAIRS];
    char delim = LOC_PART[c].delim;
    JSValue ex = JS_UNDEFINED, v;

    if (!concolic_is(part)) {
        v = loc_string(ctx, loc_component_string(ctx, part, delim, false));
        JS_FreeValue(ctx, part);
        return v;
    }
    if (concolic_example_present(part)) {
        JSValue pe = concolic_example(ctx, part);

        ex = loc_string(ctx, loc_component_string(ctx, pe, delim, false));
        JS_FreeValue(ctx, pe);
    }
    v = concolic_new_component_serialized(ctx, part, ex);
    JS_FreeValue(ctx, part);
    concolic_state_url_component(ctx, v, delim, URL_LEAD_BARE, pairs, url_component_units(LOC_PART[c].set, pairs));
    return v;
}

/* The href getter, and DOM §4.5's `URL`: the address's origin, then its path, query and fragment serialized. It is
   composed so that `new URL(location.href).searchParams` reads the same source as location.search, and a candidate
   arrives through both. The first `/` is the page's bytes, so the origin is decided in every world. A component that
   is not the attacker's is derived like any other member's. `rec` is borrowed.

   The assert below holds the example to the serialization of the whole address, when every component still has
   its own. */
static JSValue loc_href(JSContext *ctx, UrlRecord *rec)
{
    JSValue v;
    bool observed = true, any = false;

    for (int c = 0; c < LOC_COMPONENTS; c++) any |= loc_attacker_component(ctx, rec->scheme, (LocComponent)c);
    if (!any) return loc_of_address(ctx, url_serialize(rec, /*exclude_fragment*/ false), "href", URL_HREF);
    {
        char *path = url_serialize_path(rec), *whole = url_serialize(rec, /*exclude_fragment*/ true);
        size_t head;

        CHECK(path && whole, "location: OOM serializing an address");
        head = strlen(whole) - (rec->query ? strlen(rec->query) + 1 : 0) - strlen(path);
        DCHECK(!strncmp(whole + head, path, strlen(path)), "a serialized URL does not hold its path after its host");
        whole[head + 1] = '\0';   /* what precedes the path, and the path's first `/` */
        free(path);
        v = loc_string(ctx, whole);
    }
    for (int i = 0; i < LOC_COMPONENTS; i++) {
        LocComponent c = (LocComponent)i;
        JSValue part;

        if (loc_attacker_component(ctx, rec->scheme, c)) {
            part = loc_component_read(ctx, rec, c);
            /* Its example is not the address's component in a candidate run, on a path that contradicts it, or
               where its string domain proposed another. */
            observed &= concolic_is(part) && concolic_example_present(part) && !concolic_example_proposed(part) &&
                        !concolic_src_delivering(LOC_PART[c].src);
            if (c != LOC_PATH) part = loc_serialized_component(ctx, part, c);
        } else {
            const char delim[2] = { c == LOC_PATH ? 0 : LOC_PART[c].delim, 0 };
            char *owned;
            const char *bytes = loc_part(rec, c, &owned);

            part = loc_of_address(ctx, bytes ? loc_concat(delim, bytes) : loc_concat("", ""), LOC_PART[c].serialize, -1);
            free(owned);
            observed &= !concolic_is(part) || concolic_example_present(part);
        }
        v = concolic_string_concat(ctx, v, part);
    }
#if APICLIENT_DEV
    APICLIENT_UNPRICED_BLOCK
    if (observed && !(concolic_is(v) && concolic_example_state(v) == CONCOLIC_EX_CONTRADICTED)) {
        char *want = url_serialize(rec, /*exclude_fragment*/ false);
        JSValue ex = concolic_is(v) ? concolic_example_string(ctx, v) : JS_DupValue(ctx, v);
        const char *got = JS_IsString(ex) ? JS_ToCString(ctx, ex) : NULL;

        DCHECKF(want && got && !strcmp(want, got),
                "§7.2.4's href over the address `%s` composed the example `%s` out of its components — the example is "
                "URL §4.5's serialization, so the composition and the serializer disagree", want ? want : "(null)",
                got ? got : "(none)");
        if (got) JS_FreeCString(ctx, got);
        JS_FreeValue(ctx, ex);
        free(want);
    }
#else
    (void)observed;
#endif
    return v;
}

JSValue location_address_value(JSContext *ctx)
{
    UrlRecord rec;
    JSValue v;

    /* Such a Document keeps its URL, while its Location answers about:blank. */
    if (loc_document_is_null(ctx)) return document_url_value(ctx);
    loc_url(ctx, &rec);
    v = loc_href(ctx, &rec);
    url_record_free(&rec);
    return v;
}

/* The getter of every attribute of the table. */
static JSValue js_loc_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    UrlRecord rec;
    JSValue v;

    if (!loc_brand(ctx, this_val)) return JS_EXCEPTION;
    loc_assert_this_realm(ctx, this_val);
    DCHECK(magic >= 0 && magic < LOC_N, "a Location getter was installed with a magic that is not a member "
                                        "index — the magic IS the index into the one member X-list");
    loc_url(ctx, &rec);
    switch ((int)magic) {
    case LOC_HREF:     v = loc_href(ctx, &rec); break;
    case LOC_ORIGIN:   v = loc_string(ctx, url_serialize_origin(&rec)); break;
    case LOC_PROTOCOL: v = loc_string(ctx, loc_concat(rec.scheme, ":")); break;
    case LOC_HOST:     v = loc_string(ctx, url_serialize_host_port(&rec)); break;
    case LOC_HOSTNAME: v = loc_string(ctx, url_serialize_host(&rec.host)); break;
    case LOC_PORT:     v = loc_string(ctx, url_serialize_port(&rec)); break;
    case LOC_PATHNAME: v = loc_component_get(ctx, &rec, LOC_PATH); break;
    case LOC_SEARCH:   v = loc_component_get(ctx, &rec, LOC_QUERY); break;
    case LOC_HASH:     v = loc_component_get(ctx, &rec, LOC_FRAGMENT); break;
    default:
        DFAIL("a Location member was read with a magic no member of this file declares — the magic IS the "
              "member, so an unknown one means a name was installed without a case to answer it");
        v = JS_UNDEFINED;
        break;
    }
    url_record_free(&rec);
    return v;
}

/* The getters as a step machine, with the member as the magic. A member that reads an attacker source rests
   before the read when the solver wants a snapshot there (concolic_source_cut_due). */
#define LOC_GET_STAGES(X) \
    X(LOC_GET_READ, "HTML §7.2.4 The Location interface: the attribute's getter steps")
enum { IDL_STEP_STAGE_BASE(LOC_GET_STAGES) LOC_GET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const LOC_GET_STEPS[] = { LOC_GET_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* no state */
typedef struct { uint8_t unused; } LocGetState;

static void loc_get_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

static int loc_get_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                        JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    int magic = idl_step_magic(hdr);

    (void)st; (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == LOC_GET_READ, "a Location getter resumed into a stage §7.2.4 does not have");
    if (!loc_brand(ctx, hdr->this_val)) return -1;
    if (magic == LOC_HREF || magic == LOC_PATHNAME || magic == LOC_SEARCH || magic == LOC_HASH) {
        const int only = magic == LOC_PATHNAME ? LOC_PATH : magic == LOC_SEARCH ? LOC_QUERY
                                                          : magic == LOC_HASH ? LOC_FRAGMENT : -1;
        char *scheme = loc_address_scheme(ctx);
        const char *due[LOC_COMPONENTS];
        int n = 0;

        for (int c = 0; c < LOC_COMPONENTS; c++)
            if ((only < 0 || only == c) && loc_attacker_component(ctx, scheme, (LocComponent)c)) due[n++] = LOC_PART[c].src;
        free(scheme);
        if (n && concolic_source_cut_due(due, n)) return JS_STEP_YIELD;
    }
    *presult = js_loc_get(ctx, hdr->this_val, magic);
    return JS_IsException(*presult) ? -1 : JS_STEP_DONE;
}

static const IdlStepDecl LOC_GET_DECL = { loc_get_step, sizeof(LocGetState), loc_get_visit, NULL,
                                          "HTML §7.2.4 Location attribute getters", LOC_GET_STEPS };
static int g_loc_get[LOC_N];

/* The stringifier, which answers as href does (Web IDL §3.7.8). It makes `new URL(path, location)` work. */
static JSValue js_loc_to_string(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv)
{
    (void)argc; (void)argv;
    return js_loc_get(ctx, this_val, LOC_HREF);
}

/* §7.2.4, Location-object navigate, for the setters and for assign and replace. Each of them computes a URL,
   and HTML §7.4.2.2 "Beginning navigation" does the rest, in one of two arms. A URL that differs from the
   active session history entry's only in its fragment is navigated to in place (§7.4.2.3.3 "Fragment
   navigations"), so `location.hash = "#/route"` leaves the router that runs it alive. Any other loads a new
   document. Which arm it is, session_history_is_fragment_navigation says. */


/* How far loc_navigate_begin got: the navigation is over; it is a fragment's; it is a fragment's and still owes
   §7.4.2.4's question of transient activation; it is a document's, whose navigate event is owed; or it threw. */
typedef enum { LOC_ARM_NONE = 0, LOC_ARM_FRAGMENT, LOC_ARM_FRAGMENT_SANDBOX, LOC_ARM_DOCUMENT, LOC_ARM_THREW } LocArm;
typedef struct {
    SessionHistoryFragmentNav frag;
    NavigableNavigateWork doc;
    /* Step 2's sourceDocument, as the incumbent's WindowProxy (owned). */
    JSValue source;
    uint8_t ua_phase;   /* where the question of transient activation stands */
    /* How many of the value's holes have been asked for a proposal (document_address_propose).
       loc_navigate_start keeps it, since the stage is entered again to read them. */
    unsigned proposed;
    /* Step 3 has been answered (loc_step3_owed), and its answer is to replace. Both kept as `proposed` is. */
    bool step3_done, replace;
} LocNavigate;

static void loc_navigate_start(LocNavigate *w)
{
    session_history_fragment_nav_start(&w->frag);
    navigable_navigate_start(&w->doc);
    w->source = JS_UNDEFINED;
    w->ua_phase = 0;
}

static void loc_navigate_visit(JSContext *ctx, LocNavigate *w, JSStepVisit *v)
{
    session_history_fragment_nav_visit(ctx, &w->frag, v);
    navigable_navigate_visit(ctx, &w->doc, v);
    v->val(ctx, &w->source);
}

/* The incumbent's realm: that of the script that called this member, which need not be the member's. */
static JSContext *loc_incumbent(JSContext *ctx)
{
    JSContext *incumbent = JS_GetActiveScriptRealm(ctx);

    DCHECK(incumbent != NULL,
           "a Location member navigated with no script on the stack, so §7.2.4 step 2 has no incumbent global "
           "object; build HTML §8.1.4.4's backup incumbent settings object stack for the caller that reached it");
    return incumbent;
}

/* The same, on a later entry of the machine. */
static JSContext *loc_navigate_source(JSContext *ctx, const LocNavigate *w)
{
    JSContext *src;

    DCHECK(window_proxy_is(w->source), "a Location member drove its cross-document arm before beginning it");
    src = window_proxy_realm(ctx, w->source);
    DCHECK(src != NULL, "the incumbent realm a Location-object navigate began in has no active realm left");
    return src;
}

/* §7.4.2.2 step 6 for a fragment destination, where the answer depends on the incumbent's transient activation,
   which is a fork. Returns 0 when the navigation is allowed, a request's code while it is outstanding, or
   JS_STEP_ABRUPT with a SecurityError pending. */
static int loc_fragment_sandbox_run(JSContext *ctx, JSStepHdr *hdr, LocNavigate *w)
{
    JSContext *src = loc_navigate_source(ctx, w);
    bool activated = false;
    int r = user_activation_transient_run(src, hdr, &w->ua_phase, &activated);

    if (r != 0) return r;
    if (navigation_sandboxing_allowed_given_activation(src, activated)) return 0;
    JS_ThrowDOMException(ctx, "SecurityError", "the navigating document is not allowed by sandboxing to navigate "
                                               "this Location's navigable");
    return JS_STEP_ABRUPT;
}

/* Step 3: "If location's relevant Document is not yet completely loaded, and the incumbent global object does not
   have transient activation, then set historyHandling to `replace`". True while the question of activation is to be
   asked, in the LOC_NAV_ACTIVATION stage, which comes back to the one that called this. */
static bool loc_step3_owed(JSContext *ctx, LocNavigate *w)
{
    if (w->step3_done) return false;
    w->step3_done = document_completely_loaded(ctx);
    return !w->step3_done;
}

static int loc_step3_run(JSContext *ctx, JSStepHdr *hdr, LocNavigate *w)
{
    bool activated = false;
    int r = user_activation_transient_run(loc_incumbent(ctx), hdr, &w->ua_phase, &activated);

    if (r != 0) return r;
    w->step3_done = true;
    w->replace = !activated;
    return 0;
}

/* The cross-document arm of the Location-object navigate, to `addr`, or to an unknown `dest` with no bytes where
   it is NULL. It runs as the incumbent's document, whose sandboxing §7.4.2.2 step 6 asks about, with no
   documentResource and no referrer policy. The navigate event runs page code, so the member parks on the record. */
static LocArm loc_navigate_document(JSContext *ctx, LocNavigate *w, const char *addr, JSValueConst dest,
                                    const char *requested_handling)
{
    JSContext *src = loc_incumbent(ctx);
    const NavigationComputed computed = { concolic_is(dest) ? dest : JS_UNDEFINED, JS_UNDEFINED };
    JSValue r;

    w->source = JS_DupValue(ctx, document_window_proxy(src));
    if (navigable_navigate_computed_begin(src, &w->doc, document_window_proxy(ctx), addr, &computed,
                                          /*documentResource*/ NULL, /*post*/ NULL, "", requested_handling,
                                          USER_NAVIGATION_INVOLVEMENT_NONE, /*source_element*/ JS_NULL,
                                          /*form_data_entry_list*/ JS_NULL, /*exceptionsEnabled*/ true, &r))
        return LOC_ARM_DOCUMENT;
    CHECK(!JS_IsUndefined(r),
          "§7.4.2.2's navigate refused a URL this component serialized out of a parsed record — a serialized "
          "URL re-parses, so this is a round-trip the URL component broke rather than anything a page did");
    /* Step 6's SecurityError. */
    if (JS_IsException(r)) return LOC_ARM_THREW;
    JS_FreeValue(ctx, r);
    return LOC_ARM_NONE;
}

static LocArm loc_navigate_begin(JSContext *ctx, LocNavigate *w, const UrlRecord *target,
                                 JSValueConst dest, unsigned dest_nav, const char *requested_handling)
{
    const char *history_handling;
    char *addr;
    LocArm arm;

    DCHECK(!loc_document_is_null(ctx),
           "§7.2.4's Location-object navigate ran for a Location whose relevant Document is NULL — every one "
           "of the twelve algorithms that reach it returns at its own step 1 in that case, so arriving here "
           "means a body skipped it and is about to navigate a navigable that has no browsing context");

    addr = url_serialize(target, false);
    CHECK(addr != NULL, "location: the destination could not be serialized");
    /* The initiator is this realm's document, as navigable_history_handling assumes. */
    history_handling = navigable_history_handling(ctx, addr, requested_handling);
    /* §7.4.2.2 step 6 comes before the fragment arm. Chrome 155.0.8059.84 throws a SecurityError for
       `top.location.hash = x` from `<iframe sandbox="allow-scripts allow-same-origin">`, also with
       allow-top-navigation-by-user-activation and no activation, and navigates with allow-top-navigation. */
    if (session_history_is_fragment_navigation(ctx, addr)) {
        JSContext *src = loc_incumbent(ctx);
        NavigationSandboxing allowed = navigation_sandboxing_allowed(src, document_window_proxy(ctx));

        free(addr);
        if (allowed == NAVIGATION_SANDBOXING_DISALLOWED) {
            JS_ThrowDOMException(ctx, "SecurityError", "the navigating document is not allowed by sandboxing to "
                                                       "navigate this Location's navigable");
            return LOC_ARM_THREW;
        }
        session_history_fragment_nav_begin(ctx, &w->frag, dest, dest_nav, history_handling,
                                           USER_NAVIGATION_INVOLVEMENT_NONE, /* no source element */ JS_NULL);
        if (allowed == NAVIGATION_SANDBOXING_ALLOWED) return LOC_ARM_FRAGMENT;
        w->source = JS_DupValue(ctx, document_window_proxy(src));
        return LOC_ARM_FRAGMENT_SANDBOX;
    }
    arm = loc_navigate_document(ctx, w, addr, dest, requested_handling);
    free(addr);
    return arm;
}

/* Announces a destination to the solver's URL sink, whose one vector is a `javascript:` URL. Only href, assign
   and replace are sinks, because they parse the whole value. The other setters parse into a copy of the current
   URL with a state override, which cannot reach its scheme, and `protocol` stops at a scheme that is not HTTP(S).

   It is asked for a known value too, since a candidate's is one. True when a candidate's measurement ends the
   member here. Each caller says itself whether its value is the whole URL, because the two number their members
   differently. */
static bool loc_announce_url_sink(JSContext *ctx, JSValueConst val, bool value_is_whole_url)
{
    return value_is_whole_url && solve_url_sink(ctx, val);
}

/* An unknown's example as a string, if it has one. A concatenation is derived again over its holes' proposals
   first. */
static JSValue loc_example_string(JSContext *ctx, JSValueConst val)
{
    JSValue r = concolic_rederive(ctx, val), ex = concolic_example_string(ctx, r);

    JS_FreeValue(ctx, r);
    return ex;
}

/* Whether a member was given an unknown that has no example, so its destination has no bytes and is navigated to
   as the value (loc_navigate_document). The hash setter's has the address's own. */
static bool loc_value_unaddressed(JSContext *ctx, JSValueConst val)
{
    JSValue ex;
    bool none;

    if (!concolic_is(val)) return false;
    ex = loc_example_string(ctx, val);
    none = JS_IsUndefined(ex);
    JS_FreeValue(ctx, ex);
    return none;
}

/* The value a member was given, as bytes. An unknown gives its example, and the destination is then derived
   from the unknown (loc_destination). Without an example the hash setter goes on with the empty string, since only
   the fragment is unknown; no other member asks (loc_value_unaddressed). NULL with an exception pending. */
static const char *loc_value_bytes(JSContext *ctx, JSValueConst val, bool fragment_alone, size_t *len)
{
    JSValue ex;
    const char *b;

    if (!concolic_is(val)) return JS_ToCStringLen(ctx, len, val);
    ex = loc_example_string(ctx, val);
    DCHECK(!JS_IsUndefined(ex) || fragment_alone, "a Location member asked an unknown with no example for its bytes");
    if (JS_IsUndefined(ex)) {
        JSValue empty = JS_NewString(ctx, "");

        b = JS_ToCStringLen(ctx, len, empty);
        JS_FreeValue(ctx, empty);
        CHECK(b != NULL, "location: OOM spelling the empty string");
        return b;
    }
    b = JS_ToCStringLen(ctx, len, ex);
    JS_FreeValue(ctx, ex);
    CHECK(b != NULL, "location: OOM reading an assigned value's example");
    return b;
}

/* The destination of href, assign and replace as a value: the serialization of `dest`, or the parse of `val` where
   that is unknown (loc_encoding_parse's, relative to the entry settings object). `dest` is NULL where `val` has no
   example. Owned. */
static JSValue loc_whole_destination(JSContext *ctx, JSValueConst val, const UrlRecord *dest)
{
    JSContext *entry = JS_GetEntryScriptRealm(ctx);

    if (concolic_is(val)) return html_encoding_parse_unknown_url(entry ? entry : ctx, val);
    DCHECK(dest != NULL, "a Location destination of known bytes was asked for before its parse");
    return loc_string(ctx, url_serialize(dest, /*exclude_fragment*/ false));
}

/* A setter's destination as a value. A component setter's comes from this document's address and the value
   together (url_location_set_unknown), where either is unknown. `dest` is as above. Owned. */
static JSValue loc_destination(JSContext *ctx, JSValueConst val, int magic, const UrlRecord *dest)
{
    JSValue v, here, d, ex;
    bool has_example = true;

    if (magic == LOC_HREF) return loc_whole_destination(ctx, val, dest);
    v = dest ? loc_string(ctx, url_serialize(dest, /*exclude_fragment*/ false)) : JS_UNDEFINED;
    /* A value without an example ran the steps on a stand-in, so `dest` is no example. */
    if (concolic_is(val)) {
        ex = loc_example_string(ctx, val);
        has_example = !JS_IsUndefined(ex);
        JS_FreeValue(ctx, ex);
    }
    here = document_url_value(ctx);
    d = url_location_set_unknown(ctx, LOC_SETTER_OP[magic], here, val, has_example ? dest : NULL);
    JS_FreeValue(ctx, here);
    if (JS_IsUninitialized(d)) return v;
    JS_FreeValue(ctx, v);
    return d;
}

/* HTML §2.4.2 "Parsing URLs", encoding-parse a URL relative to the entry settings object, for href, assign and
   replace: the document whose script or callback runs, which need not be this Location's. The base is its document
   base URL, which `<base href>` changes, and not the address. False when it does not parse, for the caller's
   SyntaxError. `*nav` says which components came with this document's own navigation. */
static bool loc_encoding_parse(JSContext *ctx, const char *v, size_t vlen, UrlRecord *out, unsigned *nav)
{
    UrlRecord base;
    JSContext *entry = JS_GetEntryScriptRealm(ctx);
    const char *api_base;
    unsigned from_base = 0;
    bool ok;

    DCHECK(entry != NULL, "a Location member parsed a URL with no script on the stack, so there is no entry settings "
                          "object to parse it relative to");
    if (entry == NULL) entry = ctx;
    api_base = document_base_url(entry);

    url_record_init(&base);
    CHECK(url_parse(&base, api_base, strlen(api_base), NULL),
          "§7.2.2.6's API base URL of this realm is not a URL — §2.4.3 resolves a document base URL out of the "
          "document's address and a `<base href>`, both of which parsed, so an unparseable result is that "
          "resolution's bug and not this caller's");
    ok = url_parse_from_base(out, v, vlen, &base, document_encoding(entry), &from_base);
    url_record_free(&base);
    /* A path or a query the parser took from the base is still this document's when the base is its address. */
    *nav = strcmp(api_base, document_url(ctx)) ? 0
           : document_url_nav(ctx) & ((from_base & URL_FROM_BASE_PATH ? DOCUMENT_URL_NAV_PATH : 0) |
                                      (from_base & URL_FROM_BASE_QUERY ? DOCUMENT_URL_NAV_QUERY : 0));
    return ok;
}

/* The setter of every attribute of the table. All but href write into a copy of the url, each by a basic URL
   parse from the state its step names, and navigate to the copy.

   They are not URL §6.1's setters. `protocol` throws when the parse fails, and does nothing for a scheme that
   is not HTTP(S). `search` parses as UTF-8 where §7.2.4 has the document's encoding, because Chrome does:
   `location.search = "?y=ß"` in a windows-1252 page of Chrome 159.0.8154.112 asks for `%C3%9F`. `hash` does not treat the empty string specially,
   and does nothing when the fragment stays the same.

   It is a step machine because the navigation runs page code: the `navigate` event, and for a fragment also
   `popstate`. */
#define LOC_NAV_STAGES(X)                                                                                     \
    X(LOC_NAV_COMPUTE,  "HTML §7.2.4's attribute setters and its `assign`/`replace` (the relevant-Document "   \
                        "and same origin-domain checks, and the one write into a copy of this Location's "     \
                        "url that the member is), ending at §7.2.4's Location-object navigate step 4")         \
    X(LOC_NAV_ACTIVATION, "HTML §7.2.4's Location-object navigate step 3 (whether the incumbent global object has " \
                        "transient activation, §6.4.1, while the relevant Document is not completely loaded)")  \
    X(LOC_NAV_FRAGMENT_SANDBOX, "HTML §7.4.2.2 beginning navigation step 6 for a fragment destination (§7.4.2.4 " \
                        "steps 3.2-3.3: does the source snapshot params' has transient activation hold, §6.4.1)") \
    X(LOC_NAV_FRAGMENT, "HTML §7.4.2.2 beginning navigation step 15 (navigate to a fragment given navigable, " \
                        "url, historyHandling, userInvolvement, sourceElement, navigationAPIState and "        \
                        "navigationId — §7.4.2.3.3, whose own steps its work record names)")                  \
    X(LOC_NAV_DOCUMENT, "HTML §7.4.2.2 beginning navigation's cross-document navigate event, then the load "   \
                        "(navigable.h's navigate record names its steps)")
enum { IDL_STEP_STAGE_BASE(LOC_NAV_STAGES) LOC_NAV_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const LOC_NAV_STEPS[] = { LOC_NAV_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void loc_nav_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    loc_navigate_visit(ctx, st, v);
}

/* The setters' state. `bailout` is the hash setter's step 8 question, held across the fork that asks it, and
   JS_UNINITIALIZED when there is none; it is valid once `started`. */
typedef struct {
    LocNavigate nav;
    uint8_t started;
    JSValue bailout;
} LocSetState;

static void loc_set_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    LocSetState *s = st;

    loc_navigate_visit(ctx, &s->nav, v);
    if (s->started) v->val(ctx, &s->bailout);
}

#define LOC_HASH_BAILOUT_OP "HTML §7.2.4 hash setter step 8 (copyURL's fragment is thisURLFragment)"

/* The hash setter's step 8, "if copyURL's fragment is thisURLFragment, then return", as a value: the strict
   equality of the hash getter over both URLs. With an unknown on either side it is a predicate over that
   unknown, and otherwise the Boolean `same`. `copy` is step 7's result, and `val` is borrowed. Owned. */
static JSValue loc_hash_bailout(JSContext *ctx, JSValueConst val, const UrlRecord *copy, bool same)
{
    UrlRecord here;
    JSValue sp[2], dest;
    const JSValue *rec;

    dest = loc_destination(ctx, val, LOC_HASH, copy);
    sp[0] = concolic_kept_operands(dest, "href", &rec) == 1 ? url_member_unknown(ctx, rec[0], URL_HASH)
                                                            : loc_string(ctx, loc_getter_bytes(copy, LOC_FRAGMENT));
    JS_FreeValue(ctx, dest);
    loc_url(ctx, &here);
    sp[1] = loc_component_get(ctx, &here, LOC_FRAGMENT);
    url_record_free(&here);
    if (!concolic_is(sp[0]) && !concolic_is(sp[1])) {
        JS_FreeValue(ctx, sp[0]);
        JS_FreeValue(ctx, sp[1]);
        return JS_NewBool(ctx, same);
    }
    concolic_cmp_hook(ctx, sp + 2, 0, JS_CONCOLIC_EQ_STRICT);
    return sp[0];
}

static int js_loc_set(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                      JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    LocSetState *s = st;
    LocNavigate *w = &s->nav;
    JSValueConst this_val = hdr->this_val, val;
    UrlRecord copy;
    const char *v;
    size_t vlen = 0;
    /* Cleared by a step that ends the member without throwing. */
    bool navigate = true;
    LocArm arm = LOC_ARM_NONE;
    int magic = idl_step_magic(hdr), r;

    STEP_DISPATCH(LOC_NAV_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(LOC_NAV_COMPUTE);
    /* No request has been made yet. */
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    if (!s->started) {
        s->started = 1;
        s->bailout = JS_UNINITIALIZED;
    }
    loc_navigate_start(w);
    DCHECK(argc >= 1, "§7.2.4's setter body ran with no value — a step setter is delivered as a ONE-argument "
                      "call, so the assigned value is argv[0] and the declaration placed it there");
    val = argv[0];
    if (!loc_brand(ctx, this_val)) return JS_STEP_ABRUPT;
    loc_assert_this_realm(ctx, this_val);
    DCHECK(magic >= 0 && magic < LOC_N, "a Location setter was installed with a magic that is not a member "
                                        "index — the magic IS the index into the one member X-list");
    DCHECK(magic != LOC_ORIGIN, "§7.2.4 declares `origin` READONLY, so reaching a setter for it means one was "
                                "declared — a mistake in the install below and not anything a page can cause");

    /* Step 1. */
    if (loc_document_is_null(ctx)) return JS_STEP_DONE;
    /* Step 2, which href does not have. */
    if (magic != LOC_HREF) loc_assert_same_origin_domain(ctx);

    /* An unknown without an example asks its string domains to propose one, and the stage is entered again to
       read it. The hash setter does without. */
    if (magic != LOC_HASH && document_address_propose(val, &w->proposed)) return JS_STEP_YIELD;
    if (loc_step3_owed(ctx, w)) {
        STEP_GOTO(hdr->stage, LOC_NAV_ACTIVATION, &w->ua_phase, NULL);
        return JS_STEP_YIELD;
    }
    if (loc_announce_url_sink(ctx, val, magic == LOC_HREF)) return JS_STEP_DONE;
    /* Named residual. Not covered: what a component setter does with a value it cannot use (`protocol` and an
       opaque path return without navigating), and `protocol` with one that is no scheme, which throws. Next diff
       builds: those as decisions over the value, before this. Absence shows as: `location.protocol = x` for an
       unknown `x` recording a navigation in every world. */
    if (magic != LOC_HASH && loc_value_unaddressed(ctx, val)) {
        JSValue dest = loc_destination(ctx, val, magic, NULL);

        arm = loc_navigate_document(ctx, w, NULL, dest, w->replace ? "replace" : "auto");
        JS_FreeValue(ctx, dest);
        if (arm == LOC_ARM_NONE) return JS_STEP_DONE;
        if (arm == LOC_ARM_THREW) return JS_STEP_ABRUPT;
        STEP_GOTO(hdr->stage, LOC_NAV_DOCUMENT, NULL);
        return JS_STEP_YIELD;
    }
    v = loc_value_bytes(ctx, val, magic == LOC_HASH, &vlen);
    if (!v) return JS_STEP_ABRUPT;

    /* href parses the whole value and has no copy of the url. */
    if (magic == LOC_HREF) {
        UrlRecord target;
        unsigned nav;
        JSValue dest;

        url_record_init(&target);
        if (!loc_encoding_parse(ctx, v, vlen, &target, &nav)) {
            url_record_free(&target);
            JS_FreeCString(ctx, v);
            JS_ThrowDOMException(ctx, "SyntaxError", "the value assigned to location.href is not a URL");
            return JS_STEP_ABRUPT;
        }
        JS_FreeCString(ctx, v);
        dest = loc_destination(ctx, val, magic, &target);
        arm = loc_navigate_begin(ctx, w, &target, dest, nav, w->replace ? "replace" : "auto");
        JS_FreeValue(ctx, dest);
        url_record_free(&target);
        if (arm == LOC_ARM_NONE) return JS_STEP_DONE;
        if (arm == LOC_ARM_THREW) return JS_STEP_ABRUPT;
        if (arm == LOC_ARM_DOCUMENT) STEP_GOTO(hdr->stage, LOC_NAV_DOCUMENT, NULL);
        else if (arm == LOC_ARM_FRAGMENT_SANDBOX) STEP_GOTO(hdr->stage, LOC_NAV_FRAGMENT_SANDBOX, &w->ua_phase, NULL);
        else STEP_GOTO(hdr->stage, LOC_NAV_FRAGMENT, NULL);
        return JS_STEP_YIELD;
    }

    /* A copy, so a refused write leaves the address as it was. */
    {
        UrlRecord here;

        loc_url(ctx, &here);
        CHECK(url_record_copy(&copy, &here), "location: this document's address could not be copied");
        url_record_free(&here);
    }

    switch (magic) {
    case LOC_PROTOCOL: {
        /* The value and a colon, so `https:` means the same as `https`. */
        char *with_colon = lexbor_malloc(vlen + 2);

        CHECK(with_colon, "location: OOM building the protocol setter's input");
        memcpy(with_colon, v, vlen);
        with_colon[vlen] = ':';
        with_colon[vlen + 1] = 0;
        if (!url_parse_override(&copy, with_colon, vlen + 1, URL_OVERRIDE_SCHEME_START)) {
            /* A string that is no scheme throws. */
            free(with_colon);
            url_record_free(&copy);
            JS_FreeCString(ctx, v);
            JS_ThrowDOMException(ctx, "SyntaxError",
                                 "the value assigned to location.protocol is not a scheme");
            return JS_STEP_ABRUPT;
        }
        free(with_colon);
        /* A scheme that is not HTTP(S) does nothing. */
        if (!url_scheme_is_http_s(copy.scheme)) navigate = false;
        break;
    }
    case LOC_HOST:
        /* An opaque path: return. */
        if (copy.opaque_path) navigate = false;
        else url_parse_override(&copy, v, vlen, URL_OVERRIDE_HOST);
        break;
    case LOC_HOSTNAME:
        if (copy.opaque_path) navigate = false;
        else url_parse_override(&copy, v, vlen, URL_OVERRIDE_HOSTNAME);
        break;
    case LOC_PORT:
        /* The empty string is the null port. */
        if (url_cannot_have_username_password_port(&copy)) navigate = false;
        else if (vlen == 0) copy.port = -1;
        else url_parse_override(&copy, v, vlen, URL_OVERRIDE_PORT);
        break;
    case LOC_PATHNAME:
        /* The path is emptied first, so it is replaced and not appended to. */
        if (copy.opaque_path) {
            navigate = false;
        } else {
            while (copy.npath) free(copy.path[--copy.npath]);
            url_parse_override(&copy, v, vlen, URL_OVERRIDE_PATH_START);
        }
        break;
    case LOC_SEARCH:
        /* The empty string is the null query. */
        if (vlen == 0) {
            free(copy.query);
            copy.query = NULL;
        } else {
            /* Without one leading "?". */
            const char *in = v[0] == '?' ? v + 1 : v;
            size_t n = v[0] == '?' ? vlen - 1 : vlen;

            free(copy.query);
            copy.query = reclaim_strdup("");
            CHECK(copy.query != NULL, "location: OOM emptying the query before the search setter's parse");
            url_parse_override(&copy, in, n, URL_OVERRIDE_QUERY);
        }
        break;
    default: {
        /* The hash setter. Its comparison takes a null fragment for "", so `location.hash = ""` does nothing at
           an address without one. */
        const char *in = v[0] == '#' ? v + 1 : v;
        size_t n = v[0] == '#' ? vlen - 1 : vlen;
        char *before;
        int same;

        DCHECK(magic == LOC_HASH, "a Location setter was declared for a member this file does not answer — the "
                                  "magic IS the member, so an unknown one means a name was installed without a "
                                  "case to write it");
        before = reclaim_strdup(copy.fragment ? copy.fragment : "");
        CHECK(before != NULL, "location: OOM recording the fragment the hash setter compares against");
        free(copy.fragment);
        copy.fragment = reclaim_strdup("");
        CHECK(copy.fragment != NULL, "location: OOM emptying the fragment before the hash setter's parse");
        url_parse_override(&copy, in, n, URL_OVERRIDE_FRAGMENT);
        DCHECK(copy.fragment != NULL, "§4.4's fragment state under a state override left copyURL's fragment null "
                                      "where step 6 set it to the empty string");
        /* Step 8. A sibling of the fork enters this stage again and computes everything above anew; only the
           question is held. */
        if (JS_IsUninitialized(s->bailout))
            s->bailout = loc_hash_bailout(ctx, val, &copy, strcmp(copy.fragment, before) == 0);
        free(before);
        r = step_tobool_run(ctx, hdr, s->bailout, LOC_HASH_BAILOUT_OP, &same);
        if (r) {
            url_record_free(&copy);
            JS_FreeCString(ctx, v);
            return r;
        }
        JS_FreeValue(ctx, s->bailout);
        s->bailout = JS_UNINITIALIZED;
        if (same) navigate = false;
        break;
    }
    }

    JS_FreeCString(ctx, v);
    if (navigate) {
        /* The components the member did not write keep their provenance. */
        unsigned nav = document_url_nav(ctx) & ~(magic == LOC_SEARCH ? DOCUMENT_URL_NAV_QUERY
                                                 : magic == LOC_HASH ? DOCUMENT_URL_NAV_FRAGMENT
                                                 : magic == LOC_PATHNAME ? DOCUMENT_URL_NAV_PATH : 0u);
        JSValue dest = loc_destination(ctx, val, magic, &copy);

        arm = loc_navigate_begin(ctx, w, &copy, dest, nav, w->replace ? "replace" : "auto");
        JS_FreeValue(ctx, dest);
    }
    url_record_free(&copy);
    if (arm == LOC_ARM_NONE) return JS_STEP_DONE;
    if (arm == LOC_ARM_THREW) return JS_STEP_ABRUPT;
    /* No request has been made since the record was started, so no phase is in progress. */
    if (arm == LOC_ARM_DOCUMENT) STEP_GOTO(hdr->stage, LOC_NAV_DOCUMENT, NULL);
    else if (arm == LOC_ARM_FRAGMENT_SANDBOX) STEP_GOTO(hdr->stage, LOC_NAV_FRAGMENT_SANDBOX, &w->ua_phase, NULL);
    else STEP_GOTO(hdr->stage, LOC_NAV_FRAGMENT, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(LOC_NAV_ACTIVATION);
    r = loc_step3_run(ctx, hdr, w);
    if (r != 0) return r;
    STEP_GOTO(hdr->stage, LOC_NAV_COMPUTE, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(LOC_NAV_FRAGMENT_SANDBOX);
    r = loc_fragment_sandbox_run(ctx, hdr, w);
    if (r != 0) return r;
    STEP_GOTO(hdr->stage, LOC_NAV_FRAGMENT, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(LOC_NAV_FRAGMENT);
    /* Navigate to a fragment. A navigation that a `navigate` listener cancels answers 0 too, and the member
       returns undefined either way. */
    r = session_history_fragment_nav_run(ctx, hdr, &w->frag, cb_result, out_cb, out_argc);
    if (r != 0) return r;
    /* Set by the entry that finishes: each has its own `presult`. */
    *presult = JS_UNDEFINED;
    return JS_STEP_DONE;

    STEP_ARM(LOC_NAV_DOCUMENT);
    {
        JSValue nav_result = JS_UNDEFINED;

        /* The navigate event, then the load. A canceled one answers 0 too. */
        r = navigable_navigate_run(loc_navigate_source(ctx, w), hdr, &w->doc, cb_result, out_cb, out_argc,
                                   &nav_result);
        if (r != 0) return r;
        JS_FreeValue(ctx, nav_result);
    }
    *presult = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static const IdlStepDecl LOC_SET_DECL = {
    js_loc_set, sizeof(LocSetState), loc_set_visit, NULL,
    "HTML §7.2.4's Location attribute setters, over its Location-object navigate", LOC_NAV_STEPS
};

/* §7.2.4 assign(url) and replace(url), which differ in that replace has no security check and replaces the
   session history entry. The stages are the setters'. */
static int js_loc_assign_replace(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                 JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    LocNavigate *w = st;
    JSValueConst this_val = hdr->this_val;
    UrlRecord target;
    const char *v;
    size_t vlen = 0;
    int magic = idl_step_magic(hdr), r;
    unsigned nav;
    JSValue dest;
    LocArm arm;

    STEP_DISPATCH(LOC_NAV_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(LOC_NAV_COMPUTE);
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    loc_navigate_start(w);
    if (!loc_brand(ctx, this_val)) return JS_STEP_ABRUPT;
    loc_assert_this_realm(ctx, this_val);
    DCHECK(argc >= 1, "§7.2.4's assign/replace ran with no argument — `USVString url` is required, so §3.6's "
                      "arity check answered that before this body was entered");
    DCHECK(magic == LOC_ASSIGN || magic == LOC_REPLACE,
           "§7.2.4's assign/replace body ran with a magic neither of its two members declares");

    if (loc_document_is_null(ctx)) return JS_STEP_DONE;             /* step 1 */
    if (magic == LOC_ASSIGN) loc_assert_same_origin_domain(ctx);    /* step 2, of assign alone */

    /* As in the setters. */
    if (document_address_propose(argv[0], &w->proposed)) return JS_STEP_YIELD;
    if (magic == LOC_ASSIGN && loc_step3_owed(ctx, w)) {
        STEP_GOTO(hdr->stage, LOC_NAV_ACTIVATION, &w->ua_phase, NULL);
        return JS_STEP_YIELD;
    }
    if (loc_announce_url_sink(ctx, argv[0], true)) return JS_STEP_DONE;
    if (loc_value_unaddressed(ctx, argv[0])) {
        dest = loc_whole_destination(ctx, argv[0], NULL);
        arm = loc_navigate_document(ctx, w, NULL, dest, magic == LOC_ASSIGN && !w->replace ? "auto" : "replace");
        JS_FreeValue(ctx, dest);
        if (arm == LOC_ARM_NONE) return JS_STEP_DONE;
        if (arm == LOC_ARM_THREW) return JS_STEP_ABRUPT;
        STEP_GOTO(hdr->stage, LOC_NAV_DOCUMENT, NULL);
        return JS_STEP_YIELD;
    }
    v = loc_value_bytes(ctx, argv[0], /*fragment_alone*/ false, &vlen);
    if (!v) return JS_STEP_ABRUPT;
    url_record_init(&target);
    if (!loc_encoding_parse(ctx, v, vlen, &target, &nav)) {
        url_record_free(&target);
        JS_FreeCString(ctx, v);
        JS_ThrowDOMException(ctx, "SyntaxError", "the URL passed to location.%s could not be parsed",
                             magic == LOC_ASSIGN ? "assign" : "replace");
        return JS_STEP_ABRUPT;
    }
    JS_FreeCString(ctx, v);
    dest = loc_whole_destination(ctx, argv[0], &target);
    arm = loc_navigate_begin(ctx, w, &target, dest, nav, magic == LOC_ASSIGN && !w->replace ? "auto" : "replace");
    JS_FreeValue(ctx, dest);
    url_record_free(&target);
    if (arm == LOC_ARM_NONE) return JS_STEP_DONE;
    if (arm == LOC_ARM_THREW) return JS_STEP_ABRUPT;
    if (arm == LOC_ARM_DOCUMENT) STEP_GOTO(hdr->stage, LOC_NAV_DOCUMENT, NULL);
    else if (arm == LOC_ARM_FRAGMENT_SANDBOX) STEP_GOTO(hdr->stage, LOC_NAV_FRAGMENT_SANDBOX, &w->ua_phase, NULL);
    else STEP_GOTO(hdr->stage, LOC_NAV_FRAGMENT, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(LOC_NAV_ACTIVATION);
    r = loc_step3_run(ctx, hdr, w);
    if (r != 0) return r;
    STEP_GOTO(hdr->stage, LOC_NAV_COMPUTE, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(LOC_NAV_FRAGMENT_SANDBOX);
    r = loc_fragment_sandbox_run(ctx, hdr, w);
    if (r != 0) return r;
    STEP_GOTO(hdr->stage, LOC_NAV_FRAGMENT, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(LOC_NAV_FRAGMENT);
    r = session_history_fragment_nav_run(ctx, hdr, &w->frag, cb_result, out_cb, out_argc);
    if (r != 0) return r;
    *presult = JS_UNDEFINED;
    return JS_STEP_DONE;

    STEP_ARM(LOC_NAV_DOCUMENT);
    {
        JSValue nav_result = JS_UNDEFINED;

        /* The navigate event, then the load. A canceled one answers 0 too. */
        r = navigable_navigate_run(loc_navigate_source(ctx, w), hdr, &w->doc, cb_result, out_cb, out_argc,
                                   &nav_result);
        if (r != 0) return r;
        JS_FreeValue(ctx, nav_result);
    }
    *presult = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static const IdlStepDecl LOC_ASSIGN_DECL = {
    js_loc_assign_replace, sizeof(LocNavigate), loc_nav_visit, NULL,
    "HTML §7.2.4's `assign` and `replace`, over its Location-object navigate", LOC_NAV_STEPS
};

/* §7.2.4 reload(), whose last step is HTML §7.4.3 "Reloading and traversing"'s reload. It is a step machine
   because that fires a navigate event, which the page can cancel. The state is navigable.h's reload record. */
#define LOC_RELOAD_STAGES(X)                                                                                   \
    X(LOC_RELOAD_CHECKS,    "HTML §7.2.4's `reload()` steps 1-3 (this's relevant Document, and the same "       \
                            "origin-domain security check), ending at step 4's reload of the Document's node "  \
                            "navigable")                                                                       \
    X(LOC_RELOAD_NAVIGABLE, "HTML §7.4.3's reload a navigable (its navigate event and everything past it, "     \
                            "whose own rest points its work record names)")
enum { IDL_STEP_STAGE_BASE(LOC_RELOAD_STAGES) LOC_RELOAD_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const LOC_RELOAD_STEPS[] = { LOC_RELOAD_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void loc_reload_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    navigable_reload_visit(ctx, st, v);
}

static int js_loc_reload(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                         JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NavigableReloadWork *w = st;
    JSValueConst this_val = hdr->this_val;
    int r;

    (void)argc; (void)argv;

    STEP_DISPATCH(LOC_RELOAD_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(LOC_RELOAD_CHECKS);
    /* No request has been made yet. */
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    navigable_reload_start(w);
    if (!loc_brand(ctx, this_val)) return JS_STEP_ABRUPT;
    loc_assert_this_realm(ctx, this_val);

    /* Step 2, before the security check, so it does nothing without a relevant Document. */
    if (loc_document_is_null(ctx)) return JS_STEP_DONE;
    loc_assert_same_origin_domain(ctx);                   /* step 3 */
    /* Step 4, begun here and driven by the next stage. */
    navigable_reload_begin(ctx, w);
    STEP_GOTO(hdr->stage, LOC_RELOAD_NAVIGABLE, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(LOC_RELOAD_NAVIGABLE);
    /* A canceled reload answers 0 too. */
    r = navigable_reload_run(ctx, w, cb_result, out_cb, out_argc);
    if (r != 0) return r;
    *presult = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static const IdlStepDecl LOC_RELOAD_DECL = {
    js_loc_reload, sizeof(NavigableReloadWork), loc_reload_visit, NULL,
    "HTML §7.2.4's `reload`, over §7.4.3's reload a navigable", LOC_RELOAD_STEPS
};

/* §7.2.4 ancestorOrigins. */
static JSValue js_loc_ancestor_origins(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    if (!loc_brand(ctx, this_val)) return JS_EXCEPTION;
    loc_assert_this_realm(ctx, this_val);

    /* Step 1: the same empty list for every read. */
    if (loc_document_is_null(ctx))
        return realm_value_get(ctx, g_empty_asl_slot);
    loc_assert_same_origin_domain(ctx);
    /* The list was built when the Document was created, so it does not follow the tree. */
    return document_ancestor_origins(ctx);
}

JSValue location_object(JSContext *ctx)
{
    /* owned; asserts that this realm has one */
    return realm_value_get(ctx, g_obj_slot);
}

/* The Window's location getter. */
static JSValue js_win_location(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)this_val; (void)magic;
    return location_object(ctx);
}

/* Create a Location object steps 2 to 4: own `valueOf` and %Symbol.toPrimitive% that a page can neither write
   nor reconfigure, so that `location + ""` always reaches the stringifier. The reads below meet no accessor. */
static void loc_pin_to_primitive(JSContext *ctx, JSValueConst loc)
{
    JSValue global = JS_GetGlobalObject(ctx), ctor, proto, value_of, sym_ctor, to_prim;
    JSAtom a;

    ctor = JS_GetPropertyStr(ctx, global, "Object");
    CHECK(JS_IsObject(ctor), "§7.2.4 step 2 wants this realm's %Object.prototype.valueOf% and the realm has no "
                             "`Object` — the Location is built with the realm's intrinsics, so this is a realm "
                             "whose intrinsics were never installed");
    proto = JS_GetPropertyStr(ctx, ctor, "prototype");
    CHECK(JS_IsObject(proto), "this realm's `Object` has no `prototype`");
    value_of = JS_GetPropertyStr(ctx, proto, "valueOf");
    CHECK(JS_IsFunction(ctx, value_of), "this realm's %Object.prototype.valueOf% is not a function");
    JS_FreeValue(ctx, proto);
    JS_FreeValue(ctx, ctor);
    /* flags 0: neither writable, enumerable nor configurable */
    JS_DefinePropertyValueStr(ctx, loc, "valueOf", value_of, 0);

    sym_ctor = JS_GetPropertyStr(ctx, global, "Symbol");
    CHECK(JS_IsObject(sym_ctor), "this realm has no `Symbol`, so %Symbol.toPrimitive% cannot be named");
    to_prim = JS_GetPropertyStr(ctx, sym_ctor, "toPrimitive");
    CHECK(JS_IsSymbol(to_prim), "%Symbol.toPrimitive% is not a symbol in this realm");
    JS_FreeValue(ctx, sym_ctor);
    a = JS_ValueToAtom(ctx, to_prim);
    JS_FreeValue(ctx, to_prim);
    CHECK(a != JS_ATOM_NULL, "%Symbol.toPrimitive% could not be interned");
    JS_DefinePropertyValue(ctx, loc, a, JS_UNDEFINED, 0);
    JS_FreeAtom(ctx, a);
    JS_FreeValue(ctx, global);
}

/* Asserts that this Location has every member on CrossOriginProperties(Location), which
   core/frame/remote_location.c exposes of a Location in another instance. */
static void loc_assert_cross_origin_surface(JSContext *ctx, JSValueConst loc)
{
    int i;

    for (i = 0; i < LOCATION_XO_N; i++) {
        JSAtom a = JS_NewAtom(ctx, LOCATION_CROSS_ORIGIN[i].name);
        int has;

        DCHECK(a != JS_ATOM_NULL, "a §7.2.1.3.1 cross-origin property name could not be interned");
        has = JS_HasProperty(ctx, loc, a);
        JS_FreeAtom(ctx, a);
        CHECK(has >= 0, "[[HasProperty]] over an engine-built Location runs none of the page's code and has "
                        "nothing to throw with");
        DCHECK(has,
               "HTML §7.2.1.3.1's CrossOriginProperties(Location) names a member this Location does not have "
               "— the two sections have drifted, because §7.2.4's IDL is what declares the member and §7.2.1 "
               "only says which of them survive a cross-origin filter. Add the member to §7.2.4's install "
               "below, or take the entry off core/frame/remote_location.h's list if §7.2.1 no longer names it");
    }
    /* An entry that may be written has a setter. */
    for (i = 0; i < LOC_N; i++)
        DCHECK(LOC_XO[i] != LOC_XO_SETTER || !LOC_READONLY[i],
               "a Location member is on §7.2.1's cross-origin list with [[NeedsSetter]] and is declared "
               "READONLY by the member table — the two columns describe the same member and cannot both be "
               "right, and the filtered object §7.2.1 describes would expose a setter that does not exist");
}

/* §7.2.4.4 [[PreventExtensions]] ( ): return false, for every origin. Without it Object.freeze(location) would
   succeed, and [[IsExtensible]], which §7.2.4.3 says is true, would then be false. The other methods stay
   ordinary. */
static int loc_prevent_extensions(JSContext *ctx, JSValueConst obj)
{
    (void)ctx; (void)obj;
    return 0;
}

static const JSClassExoticMethods LOC_EXOTIC = {
    .prevent_extensions = loc_prevent_extensions,
};

/* This realm's Location.prototype, interface object and Location, built with the realm: each Window has one
   Location, made when the Window is. */
static void location_install_realm(JSContext *ctx)
{
    JSValue proto, prev, global, loc;
    int i;

    /* Location is [Exposed=Window] (Web IDL §3.8 "Platform objects implementing interfaces").

       Named residual. Not covered: a worker's `self.location`, a WorkerLocation (HTML §10.2.1.1 "The
       WorkerGlobalScope common interface"), which is a different interface. Next diff builds: that interface
       over the worker's URL. Absence shows as: a bundle's worker chunk loader throwing a TypeError on
       `self.location.href`. */
    if (!idl_exposed_in_realm(ctx, "Location")) return;

    prev = JS_GetClassProto(ctx, g_loc_class);
    DCHECK(JS_IsNull(prev), "location_install_realm ran twice in one realm — everything already holding the "
                            "first Location would answer out of a discarded object");
    JS_FreeValue(ctx, prev);

    /* Only `constructor` and the class string, because every member is unforgeable. */
    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "Location.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "Location");
    JS_SetClassProto(ctx, g_loc_class, JS_DupValue(ctx, proto));

    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "Location", idl_interface_object(ctx, "Location", proto));

    loc = JS_NewObjectProtoClass(ctx, proto, g_loc_class);
    JS_FreeValue(ctx, proto);
    CHECK(!JS_IsException(loc), "the Window's associated Location could not be allocated");
    /* Named by its definition, as an intrinsic is. */
    JS_SetDefName(ctx, loc, "%Window.location%");

    /* Own, non-configurable accessors on the Location (Web IDL §3.4.10). */
    for (i = 0; i < LOC_N; i++)
        idl_install_accessor_unforgeable_step(ctx, loc, LOC_NAME[i], g_loc_get[i], g_loc_set[i]);
    idl_install_accessor_unforgeable(ctx, loc, "ancestorOrigins", js_loc_ancestor_origins, 0, -1);
    idl_install_method_unforgeable(ctx, loc, "assign", g_loc_assign);
    idl_install_method_unforgeable(ctx, loc, "replace", g_loc_replace);
    idl_install_method_unforgeable(ctx, loc, "reload", g_loc_reload);
    JS_DefinePropertyValueStr(ctx, loc, "toString",
                              JS_NewCFunction(ctx, js_loc_to_string, "toString", 0), JS_PROP_ENUMERABLE);
    loc_pin_to_primitive(ctx, loc);
    loc_assert_cross_origin_surface(ctx, loc);

    /* The Window's `[PutForwards=href, LegacyUnforgeable] readonly attribute Location location`: an assignment
       to it sets `href` on the Location and never replaces it. */
    idl_install_accessor_unforgeable(ctx, global, "location", js_win_location, 0, g_win_location_set);
    realm_value_set(ctx, g_obj_slot, loc);
    {
        /* Made with the Location and never again. */
        JSValue empty = JS_NewArray(ctx);

        CHECK(!JS_IsException(empty), "location: §7.2.4's empty DOMStringList could not be allocated");
        realm_value_set(ctx, g_empty_asl_slot, dom_string_list_new(ctx, empty));
    }
    JS_FreeValue(ctx, global);
}

/* The owner's name, for its agent state and for the sources it declares, which are given back by it. */
#define LOC_COMPONENT "location"

void location_init(JSContext *ctx)
{
    JSClassDef d = { "Location", .exotic = &LOC_EXOTIC };
    static const IdlArgType URL_ARG[] = { IDL_USVSTRING };
    int i;

    DCHECK(g_obj_slot == JS_INVALID_CLASS_ID, "location_init ran twice — the class, the slot and the two sources are declared once "
                           "per AGENT");
    /* Declared here, because the IDL pool is sealed after the agent's init. */
    for (i = 0; i < LOC_N; i++) {
        g_loc_get[i] = idl_getter_id_step(ctx, &LOC_GET_DECL, i);
        g_loc_set[i] = LOC_READONLY[i] ? -1
                                       : idl_setter_id_step(ctx, IDL_USVSTRING, false, &LOC_SET_DECL, i);
    }
    g_loc_assign  = idl_method_id_step(ctx, URL_ARG, 1, NULL, 0, &LOC_ASSIGN_DECL, LOC_ASSIGN);
    g_loc_replace = idl_method_id_step(ctx, URL_ARG, 1, NULL, 0, &LOC_ASSIGN_DECL, LOC_REPLACE);
    g_loc_reload  = idl_method_id_step(ctx, NULL, 0, NULL, 0, &LOC_RELOAD_DECL, 0);
    /* The forwarding is Web IDL's (§3.7.6 "Attributes"), and resolves `href` on the receiver, so
       `otherWindow.location = u` navigates the other window. */
    g_win_location_set = idl_setter_id_put_forwards(ctx, "location", "href");
    /* The attacker sources, delivered in the victim's address, with the bytes a browser percent-encodes in each, as
       Chrome 159.0.8154.112 does. */
    concolic_declare_source(LOC_COMPONENT, LOCATION_FRAGMENT_SRC, " \"<>`", '#', SRC_DELIVER_ADDRESS);
    concolic_declare_source(LOC_COMPONENT, LOCATION_QUERY_SRC, " \"#<>'", '?', SRC_DELIVER_ADDRESS);
    concolic_declare_source(LOC_COMPONENT, LOCATION_PATH_SRC, " \"#<>?^`{|}\\", '/', SRC_DELIVER_ADDRESS);
    /* The getters' own rows. A candidate solved at one is delivered at its component. */
    for (i = 0; i < LOC_COMPONENTS; i++) concolic_declare_getter_source(LOC_COMPONENT, LOC_PART[i].getter, LOC_PART[i].src);

    JS_NewClassID(JS_GetRuntime(ctx), &g_loc_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_loc_class, &d) == 0,
          "Location: the per-realm prototype slot could not be declared");
    g_obj_slot = realm_value_declare(ctx, "HTML §7.2.4 the Window's associated Location");
    g_empty_asl_slot = realm_value_declare(ctx, "HTML §7.2.4 the Location's associated empty DOMStringList");
    realm_declare_intrinsic(location_install_realm);
    agent_state_class(LOC_COMPONENT, &g_loc_class, "§7.2.4's per-realm prototype slot and brand");
    agent_state_realm_slot(LOC_COMPONENT, &g_obj_slot, "the per-realm slot §7.2.4's one Location lives in");
    agent_state_realm_slot(LOC_COMPONENT, &g_empty_asl_slot,
                           "the per-realm slot §7.2.4's associated empty DOMStringList lives in");
}

/* Gives back what location_init declared (core/platform.h). */
void location_free(void)
{
    int i;

    DCHECK(g_obj_slot != JS_INVALID_CLASS_ID, "§7.2.4's Location was released in an agent that never declared it");
    /* The prototypes, the interface objects and the Locations are the realms'. */
    g_obj_slot = JS_INVALID_CLASS_ID;
    g_empty_asl_slot = JS_INVALID_CLASS_ID;
    g_loc_class = 0;
    for (i = 0; i < LOC_N; i++) g_loc_get[i] = g_loc_set[i] = -1;
    g_loc_assign = g_loc_replace = g_loc_reload = -1;
    g_win_location_set = -1;
    /* By owner, so no source this component declared is left behind. */
    concolic_undeclare_sources(LOC_COMPONENT);
}
