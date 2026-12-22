/* HTML §4.6.3 "API for hyperlink elements" and §4.6.4 "API for a and area elements": the URL members of `<a>`
   and `<area>`, over url.c's own member getters and setters. Below them, HTML §4.6.2 "Links created by a and
   area elements" and §4.6.5 "Following hyperlinks": what a click on one does.

   The URL is parsed again from the `href` attribute at each access and never kept, so each flow reads the URL
   of its own attribute. A URL that does not parse is null, and no member throws for it. */

/* Named residual. Not covered: hyperlinkSuffix, the click's coordinates in an `<img ismap>` inside the link.
   Next diff builds: §4.6.2's steps over the event's target, and step 10 of following. Absence shows as: a
   server-side image map requested without its `?x,y`. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "solver/solve.h"
#include "solver/concolic.h"
#include "solver/endpoint.h"
#include "solver/engine.h"
#include "core/html/hyperlink.h"
#include "core/html/hyperlink_audit.h"
#include "core/html/hyperlink_download.h"
#include "core/html/referrer_policy_attribute.h"
#include "core/html/html_base_element.h"
#include "core/dom/element.h"
#include "core/dom/document.h"
#include "core/url/url.h"
#include "core/idl_args.h"
#include "core/dom/node.h"
#include "core/events/event_target.h"
#include "core/frame/navigable.h"
#include "core/frame/session_history.h"
#include "core/frame/user_navigation_involvement.h"
#include "core/frame/window_proxy.h"
#include "core/frame/window_features.h"
#include "core/html/user_activation.h"
#include "quickjs-step.h"
#include <lexbor/core/base.h>   /* lexbor_malloc */

/* §4.6.3's reinitialize url: `href` parsed against the base URL of the element's node document, which need not
   be the realm's active one. False when there is no href or it does not parse. `raw_href`, when asked for,
   receives the attribute's value: owned, and JS_NULL when absent.

   An unknown href is parsed through its example; js_link_get answers for the unknown itself. */

/* Named residual. Not covered: the encoding of the document, which decides how the query is percent-encoded.
   Next diff builds: an encoding argument on url_parse, for media_element.c's parse as well. Absence shows as:
   `a.search` in UTF-8 in a windows-1252 page. */
static bool hyperlink_url(JSContext *ctx, JSValueConst el, UrlRecord *out, JSValue *raw_href)
{
    JSValue href = element_attr_get_value(ctx, el, "href");
    lxb_dom_node_t *node = node_of(el);
    JSValue concrete;
    const char *base_url;
    const char *s;
    size_t len = 0;
    UrlRecord base;
    bool have_base, ok = false;

    url_record_init(out);
    DCHECK(node != NULL && node->owner_document != NULL,
           "§4.6.3's reinitialize url ran for something that is not a node, or a node with no node document — "
           "the members are installed on HTMLAnchorElement/HTMLAreaElement prototypes, so a receiver that is "
           "neither reached them through a path that did not brand it");
    base_url = document_base_url_of(node->owner_document);
    if (JS_IsNull(href) || JS_IsException(href)) goto done;

    concrete = concolic_is(href) ? concolic_example(ctx, href) : JS_DupValue(ctx, href);
    if (!JS_IsString(concrete)) { JS_FreeValue(ctx, concrete); goto done; }
    s = JS_ToCStringLen(ctx, &len, concrete);
    JS_FreeValue(ctx, concrete);
    if (!s) goto done;

    url_record_init(&base);
    have_base = base_url && *base_url && url_parse(&base, base_url, strlen(base_url), NULL);
    ok = url_parse(out, s, len, have_base ? &base : NULL);
    url_record_free(&base);
    JS_FreeCString(ctx, s);
    if (!ok) url_record_free(out);

done:
    if (raw_href) *raw_href = href; else JS_FreeValue(ctx, href);
    return ok;
}

/* The members in IDL order. js_link_get indexes it by member id and asserts that each row is at its own. */
static const struct { const char *name; int member; bool readonly; } HL_M[] = {
    { "href",     URL_HREF,     false },
    { "origin",   URL_ORIGIN,   true  },
    { "protocol", URL_PROTOCOL, false },
    { "username", URL_USERNAME, false },
    { "password", URL_PASSWORD, false },
    { "host",     URL_HOST,     false },
    { "hostname", URL_HOSTNAME, false },
    { "port",     URL_PORT,     false },
    { "pathname", URL_PATHNAME, false },
    { "search",   URL_SEARCH,   false },
    { "hash",     URL_HASH,     false },
};
#define HL_N ((int)(sizeof HL_M / sizeof HL_M[0]))

/* §4.6.3's url over an href attribute holding unknown input `href` (borrowed): the unknown URL record that its
   encoding-parse relative to the node document's base URL is (url_construct_unknown, as `new URL(href, base)`
   composes it), and member `magic` is that record's (url_member_unknown). A member the page's own bytes decide
   is then concrete, and the rest derive from one record, so `a.href = a.href` keeps it. Owned. */
static JSValue hyperlink_record_unknown(JSContext *ctx, JSValueConst el, JSValueConst href)
{
    const char *base_url = document_base_url_of(node_of(el)->owner_document);
    JSValueConst argv[2];
    JSValue base = JS_UNDEFINED, rec;

    DCHECK(concolic_is(href), "a hyperlink's unknown url was asked of an href the page determined");
    argv[0] = href;
    if (base_url && *base_url) {
        base = JS_NewString(ctx, base_url);
        CHECK(!JS_IsException(base), "hyperlink: OOM spelling the document base URL");
        argv[1] = base;
    }
    rec = url_construct_unknown(ctx, JS_IsUndefined(base) ? 1 : 2, argv);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(rec), "hyperlink: OOM composing an unknown href's URL record");
    return rec;
}

static JSValue hyperlink_member_unknown(JSContext *ctx, JSValueConst el, JSValueConst href, int magic)
{
    JSValue rec = hyperlink_record_unknown(ctx, el, href), r = url_member_unknown(ctx, rec, HL_M[magic].member);

    JS_FreeValue(ctx, rec);
    return r;
}

static JSValue js_link_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    UrlRecord u;
    JSValue raw = JS_NULL, r;
    bool ok;

    DCHECK(magic >= 0 && magic < HL_N && HL_M[magic].member == magic,
           "§4.6.3's member table is not indexed by the member id it names — the getter reads the member's "
           "name out of it to compose a derived value's identity, and a shifted row gives two members one");

    ok = hyperlink_url(ctx, this_val, &u, &raw);
    /* An unknown href is an unknown URL, unless its example is known not to parse. */
    if (concolic_is(raw) && (ok || !concolic_example_present(raw))) {
        if (ok) url_record_free(&u);
        r = hyperlink_member_unknown(ctx, this_val, raw, magic);
        JS_FreeValue(ctx, raw);
        return r;
    }
    if (!ok) {
        /* The null URL: `href` gives the attribute's value back, `protocol` is ":" and the rest are empty. */
        if (magic == URL_HREF && !JS_IsNull(raw)) return raw;
        JS_FreeValue(ctx, raw);
        if (magic == URL_PROTOCOL) return JS_NewStringLen(ctx, ":", 1);
        return JS_NewStringLen(ctx, "", 0);
    }
    {
        char *s = url_member_get(&u, magic);
        r = JS_NewString(ctx, s ? s : "");
        free(s);
    }
    url_record_free(&u);
    JS_FreeValue(ctx, raw);
    return r;
}

static JSValue js_link_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const char *v;
    size_t vlen = 0;
    UrlRecord u;
    JSValue raw = JS_NULL;
    bool ok;

    /* §4.6.4's href setter sets the attribute and parses nothing. It is handed the value, not its bytes, so
       that an unknown keeps its source. */
    if (magic == URL_HREF) {
        element_attr_set_value(ctx, this_val, "href", val);
        return JS_UNDEFINED;
    }

    /* Every other member: reinitialize url, return where url is null, run the URL member's setter steps, and write the
       serialization back (§4.6.3 "API for hyperlink elements"' update href). Where the href or the value is unknown
       input, the href written is the record the setter derives, which keeps what each was computed from. */
    ok = hyperlink_url(ctx, this_val, &u, &raw);
    if (!ok && !(concolic_is(raw) && !concolic_example_present(raw))) {
        JS_FreeValue(ctx, raw);
        return JS_UNDEFINED;
    }
    if (concolic_is(raw) || concolic_is(val)) {
        JSValue url, href;

        if (concolic_is(raw)) {
            url = hyperlink_record_unknown(ctx, this_val, raw);
        } else {
            char *s = url_serialize(&u, false);

            url = JS_NewString(ctx, s ? s : "");
            free(s);
            CHECK(!JS_IsException(url), "hyperlink: OOM serializing a hyperlink's url");
        }
        if (ok) url_record_free(&u);
        href = url_href_set_unknown(ctx, url, HL_M[magic].member, val);
        element_attr_set_value(ctx, this_val, "href", href);
        JS_FreeValue(ctx, href);
        JS_FreeValue(ctx, url);
        JS_FreeValue(ctx, raw);
        return JS_UNDEFINED;
    }
    JS_FreeValue(ctx, raw);
    v = JS_ToCStringLen(ctx, &vlen, val);
    if (!v) {
        url_record_free(&u);
        return JS_EXCEPTION;
    }
    /* url_member_set only fails for href, which this branch never passes, so its result carries no case the
       spec has an answer for here. */
    DCHECK(magic != URL_HREF, "the href setter must not reach the URL-record path");
    if (magic == URL_ORIGIN) {
        /* `origin` is readonly. */
        DFAIL("a setter was declared for the readonly `origin` member");
    }
    url_member_set(&u, magic, v, vlen);
    JS_FreeCString(ctx, v);
    {
        char *s = url_serialize(&u, false);
        element_attr_set(ctx, this_val, "href", s ? s : "");
        free(s);
    }
    url_record_free(&u);
    return JS_UNDEFINED;
}

/* The stringifier is `href`. */
static JSValue js_link_tostring(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)argc; (void)argv; (void)magic;
    return js_link_get(ctx, this_val, URL_HREF);
}

/* Link types and get an element's noopener, HTML §4.6.8 "Link types" and §4.6.5. A form submission asks both of
   these too. */

/* Infra's ASCII whitespace. isspace() follows the C locale and includes U+000B. */
static bool link_ascii_ws(char c)
{
    return c == ' ' || c == '\t' || c == '\n' || c == '\f' || c == '\r';
}

/* Whether `keyword` is a token of `rel`, split on ASCII whitespace and compared ASCII case-insensitively. NULL
   is an absent attribute, which has no tokens. */
static bool link_types_include(const char *rel, const char *keyword)
{
    size_t klen = keyword ? strlen(keyword) : 0;
    const char *p = rel;

    DCHECK(keyword != NULL && klen > 0,
           "HTML §4.6.8 \"Link types\"' membership was asked about no keyword — the question is whether a "
           "keyword is among the element's link types, so a caller with none has not decided what it is asking");
    if (!rel) return false;
    while (*p) {
        const char *tok;
        size_t i;

        while (*p && link_ascii_ws(*p)) p++;
        tok = p;
        while (*p && !link_ascii_ws(*p)) p++;
        if ((size_t)(p - tok) != klen) continue;
        for (i = 0; i < klen; i++) {
            char c = tok[i];
            /* Not strncasecmp, which follows the C locale. */
            if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
            if (c != keyword[i]) break;
        }
        if (i == klen) return true;
    }
    return false;
}

bool hyperlink_link_types_include(JSContext *ctx, JSValueConst element, const char *keyword)
{
    char *rel = element_attr_get(ctx, element, "rel");
    bool r = link_types_include(rel, keyword);

    free(rel);
    return r;
}

/* Whether `target`, which is not NUL-terminated, is `_blank` in any ASCII case. */
static bool link_target_is_blank(const char *target, size_t len)
{
    static const char BLANK[] = "_blank";
    size_t i;

    if (!target || len != sizeof BLANK - 1) return false;
    for (i = 0; i < len; i++) {
        char c = target[i];
        if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
        if (c != BLANK[i]) return false;
    }
    return true;
}

bool hyperlink_element_noopener(JSContext *ctx, JSValueConst element, const char *target, size_t target_len)
{
    char *rel = element_attr_get(ctx, element, "rel");
    bool r;

    /* Step 1. */
    if (link_types_include(rel, "noopener") || link_types_include(rel, "noreferrer"))
        r = true;
    /* Step 2: `_blank` alone severs the opener, unless `rel` says `opener`. */

    /* Named residual. Not covered: step 3, a blob URL minted in an environment that is not same site with this
       one. Next diff builds: the parsed URL as a parameter, a blob URL entry reachable from it, and the same
       site test. Absence shows as: a window opened on such a blob URL that still has an `opener`. */
    else
        r = !link_types_include(rel, "opener") && link_target_is_blank(target, target_len);
    free(rel);
    return r;
}

bool hyperlink_rel_supported(const char *token, size_t len)
{
    size_t i;
    /* The supported tokens of `rel` in §4.6.2 and §4.10.3 "The form element", which name the same three. */
    static const char *const KEYWORDS[] = { "noopener", "noreferrer", "opener" };

    DCHECK(token != NULL,
           "HTML §4.6.2 \"Links created by a and area elements\"'s supported-token question was asked with "
           "no keyword — the caller resolves the candidate string before asking, so a null here is a caller "
           "that asked without one");
    /* Exact, since DOM §7.1 "Interface DOMTokenList"'s validation steps have lowercased the token. */
    for (i = 0; i < sizeof(KEYWORDS) / sizeof(KEYWORDS[0]); i++) {
        size_t n = strlen(KEYWORDS[i]);
        if (len == n && memcmp(token, KEYWORDS[i], n) == 0) return true;
    }
    return false;
}

bool hyperlink_has_activation(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);
    size_t qn = 0;
    const lxb_char_t *q;
    JSValue href;
    bool has;

    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    /* §4.6.2: only `a` and `area`, and only with an `href`. */
    q = lxb_dom_element_qualified_name((lxb_dom_element_t *)n, &qn);
    if (!q || !((qn == 1 && q[0] == 'a') || (qn == 4 && !memcmp(q, "area", 4)))) return false;
    href = element_attr_get_value(ctx, el, "href");
    has = !JS_IsNull(href) && !JS_IsException(href);
    JS_FreeValue(ctx, href);
    return has;
}

/* §4.6.5's cannot navigate. A node document other than the realm's associated Document has no navigable (a
   DOMParser result, a template's contents), so it is not fully active. */
static bool link_cannot_navigate(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);
    size_t qn = 0;
    const lxb_char_t *q;

    if (n->owner_document != document_associated(ctx) || !document_fully_active(ctx)) return true;
    q = lxb_dom_element_qualified_name((lxb_dom_element_t *)n, &qn);
    return !(qn == 1 && q[0] == 'a') && !node_is_connected(n);
}

/* hyperlink_run_activation's sub-stages in its `phase` byte: §4.6.5 up to §7.3.1.7 steps 2-7 and step 8's create, step
   8's popup blocker, §4.6.5 step 11's navigate parked in §7.4.2.2 step 16's fragment arm or in its navigate door, and
   §4.6.6's download. */
enum { LINK_CHOOSE = 0, LINK_ACTIVATION, LINK_FRAGMENT, LINK_DOCUMENT, LINK_DOWNLOAD };

/* Step 9's urlString: `href` parsed against this realm's document and serialized, or NULL when it does not
   parse. Owned. */
static char *link_url_string(JSContext *ctx, const char *href)
{
    const char *base_url = document_base_url(ctx);
    UrlRecord base, rec;
    char *out = NULL;

    url_record_init(&base);
    url_record_init(&rec);
    CHECK(base_url && url_parse(&base, base_url, strlen(base_url), NULL),
          "§4.6.5 step 4: this document's base URL is not a URL — §2.4.3 resolves it out of a parsed address");
    if (url_parse(&rec, href, strlen(href), &base)) {
        out = url_serialize(&rec, /*exclude_fragment*/ false);
        CHECK(out != NULL, "§4.6.5 step 9: OOM serializing a hyperlink's url");
    }
    url_record_free(&rec);
    url_record_free(&base);
    return out;
}

/* §4.6.5 step 4's OPERAND as bytes: unknown input's are its example, a concatenation holding none derived again over
   its holes' proposals, as window.open's url is (HTML §7.2.2.1 step 3). Owned, freed with JS_FreeCString. */
static const char *link_href_bytes(JSContext *ctx, JSValueConst href)
{
    JSValue a = concolic_rederive(ctx, href);
    const char *s = document_address_example(ctx, a);

    JS_FreeValue(ctx, a);
    return s;
}

/* Whether `href` is unknown input with no bytes: no example once its holes' domains have proposed, and more than its
   fragment unknown. */
static bool link_href_unaddressed(JSContext *ctx, JSValueConst href)
{
    JSValue a;
    char *page = NULL;
    bool none;

    if (!concolic_is(href)) return false;
    a = concolic_rederive(ctx, href);
    none = !concolic_example_present(a) && !(page = url_unknown_in_fragment_alone(ctx, a));
    free(page);
    JS_FreeValue(ctx, a);
    return none;
}

/* The followed URL as an address value: `url`, or the derivation of an unknown href, whose example it is. Owned. */
static JSValue link_address_value(JSContext *ctx, JSValueConst el, JSValueConst href, const char *url)
{
    JSValue a, v;

    if (concolic_is(href)) {
        a = concolic_rederive(ctx, href);
        v = hyperlink_member_unknown(ctx, el, a, URL_HREF);
        JS_FreeValue(ctx, a);
        return v;
    }
    v = JS_NewString(ctx, url);
    CHECK(!JS_IsException(v), "hyperlink: OOM spelling a followed URL");
    return v;
}

/* HTML §4.6.2 "Links created by a and area elements"' activation behavior: audit the hyperlink (§4.6.7), then
   download it (§4.6.6) or follow it (§4.6.5 "Following hyperlinks").

   Named residual. Not covered: an href that does not parse; the standard returns (§4.6.5 step 5), and Chrome
   159.0.8154.112 sends the pings, fires a navigate event for the URL as written and loads `about:blank#blocked`. Next
   diff builds: that navigate over an invalid URL. Absence shows as: a click on `<a href="http://[">` that leaves the
   document in place. */
int hyperlink_run_activation(JSContext *ctx, JSStepHdr *h, JSValueConst el, JSValueConst ev, uint8_t *phase,
                             uint8_t *ua_phase, uint8_t *call_phase, JSValue *cb, int cb_cap, JSValue in,
                             uint32_t *proposed, JSValue **out_cb, int *out_argc)
{
    const UserNavigationInvolvement involvement = user_navigation_involvement_of_event(ctx, ev);
    WindowFeatures feat = { false, false, false };
    WindowType window_type = WINDOW_TYPE_EXISTING_OR_NONE;   /* §4.6.5 step 7 takes only the navigable */
    bool at_destination = false;   /* a noopener traversable, created at its destination (navigable.h) */
    bool create = false;           /* §7.3.1.7 step 8's third option is taken */
    const char *href, *tv, *referrer_policy;
    char *target = NULL, *url = NULL;
    size_t tlen = 0;
    JSValue hrefv, navigable = JS_UNDEFINED, address;
    int r;

    /* A call of the page's listeners is outstanding, and its answer ends the behavior. */
    if (*phase == LINK_FRAGMENT)
        r = session_history_fragment_nav_call(ctx, call_phase, cb, cb_cap, JS_UNDEFINED, 0, NULL, involvement, JS_NULL,
                                              in, out_cb, out_argc);
    else if (*phase == LINK_DOCUMENT)
        r = navigable_navigate_call(ctx, call_phase, cb, cb_cap, JS_UNDEFINED, NULL, NULL, involvement, JS_NULL, in,
                                    out_cb, out_argc);
    else if (*phase == LINK_DOWNLOAD)
        r = hyperlink_download_call(ctx, call_phase, cb, cb_cap, JS_UNDEFINED, JS_UNDEFINED, involvement, in, out_cb,
                                    out_argc);
    else
        goto enter;
    if (r > 0) return r;
    *phase = LINK_CHOOSE;
    return r < 0 ? JS_STEP_ABRUPT : JS_STEP_DONE;

enter:
    JS_FreeValue(ctx, in);
    hrefv = element_attr_get_value(ctx, el, "href");
    if (*phase == LINK_CHOOSE) {
        /* §4.6.5 step 1. */
        if (link_cannot_navigate(ctx, el)) {
            JS_FreeValue(ctx, hrefv);
            return JS_STEP_DONE;
        }
        /* An href holding no example has its holes' string domains propose first, and the behavior is entered again.
           Then its arrival at the solver's URL sink, whose vector is a `javascript:` URL: asked whatever the taint,
           since a candidate's href is concrete. */
        if (document_address_propose(hrefv, proposed) || solve_url_sink(ctx, hrefv)) {
            JS_FreeValue(ctx, hrefv);
            return JS_STEP_YIELD;
        }
    }
    DCHECK(JS_IsString(hrefv) || concolic_is(hrefv),
           "a hyperlink with no href was picked as an activation target — hyperlink_has_activation is what decides "
           "that, and it reads the same attribute");
    /* A request holding a value with no example never leaves, so a link to one is recorded and the document stays.
       Named residual. Not covered: the rest of the activation over such an href (its pings, its download, the
       navigable its target names and the navigate event). Next diff builds: each step over the unknown as its operand.
       Absence shows as: a `navigate` listener that a click on such a link does not run. */
    if (link_href_unaddressed(ctx, hrefv)) {
        address = link_address_value(ctx, el, hrefv, NULL);
        endpoint_record(ctx, "GET", address, NULL, 0, NULL, engine_prov_of_running_path(),
                        engine_driven_of_running_path(), EPD_NAVIGATION, FETCH_CREDENTIALS_UNPLACED);
        JS_FreeValue(ctx, address);
        JS_FreeValue(ctx, hrefv);
        *phase = LINK_CHOOSE;
        return JS_STEP_DONE;
    }
    /* Steps 4, 5 and 9. */
    href = link_href_bytes(ctx, hrefv);
    url = link_url_string(ctx, href);
    JS_FreeCString(ctx, href);
    if (!url) {
        JS_FreeValue(ctx, hrefv);
        return JS_STEP_DONE;
    }
    if (*phase == LINK_CHOOSE) {
        hyperlink_audit_send(ctx, el, url);
        if (hyperlink_download_wanted(ctx, el, url)) {
            address = link_address_value(ctx, el, hrefv, url);
            *phase = LINK_DOWNLOAD;
            r = hyperlink_download_call(ctx, call_phase, cb, cb_cap, el, address, involvement, JS_UNDEFINED, out_cb,
                                        out_argc);
            DCHECK(r == JS_STEP_CALL, "a download answered without parking");
            JS_FreeValue(ctx, address);
            goto out;
        }
    }
    /* Steps 2 and 3. A copy, because the pointer is into an attribute buffer the navigation outlives.
       Named residual. Not covered: a target holding U+0000, whose name ends there. Next diff builds: a navigable's name
       as a string value. Absence shows as: `targeting-with-embedded-null-in-target.html` naming a window `abc`. */
    tv = html_base_element_get_target(node_of(el), NULL, 0, &tlen);
    target = lexbor_malloc(tlen + 1);
    CHECK(target != NULL, "§4.6.5 step 3: OOM copying a hyperlink's target");
    memcpy(target, tv, tlen);
    target[tlen] = '\0';
    feat.noreferrer = hyperlink_link_types_include(ctx, el, "noreferrer");
    feat.noopener = hyperlink_element_noopener(ctx, el, target, tlen);   /* step 6 */
    /* The hyperlink referrer policy. */
    referrer_policy = feat.noreferrer ? "no-referrer"
                                      : referrer_policy_attribute_keyword(lxb_dom_interface_element(node_of(el)));
    /* Step 7, §7.3.1.7's rules: steps 2-7 at the first entry, and step 8's popup blocker, a question over §6.4.1's
       transient activation, which forks, at a sub-stage of its own. */
    if (*phase == LINK_CHOOSE) {
        navigable = navigable_open_choose(ctx, target, &feat, node_of(el), &window_type);
        if (JS_IsUndefined(navigable)) {
            if (navigable_popup_blocker()) *phase = LINK_ACTIVATION;
            else if (navigable_open_sandboxed(ctx)) navigable = JS_NULL;
            else create = true;
        }
    }
    if (*phase == LINK_ACTIVATION) {
        bool activated = false;

        r = user_activation_transient_run(ctx, h, ua_phase, &activated);
        if (r) goto out;
        /* Step 8's first option (no transient activation, popups blocked) and its second (the sandboxed
           auxiliary navigation browsing context flag) both leave chosen null and consume nothing. */
        if (!activated || navigable_open_sandboxed(ctx)) navigable = JS_NULL;
        else create = true;
    }
    if (create) {
        user_activation_consume(ctx);   /* step 8's third option, before it creates */
        navigable = navigable_open_create(ctx, url, target, &feat, &window_type, &at_destination, /*post*/ NULL,
                                          referrer_policy);
    }
    *phase = LINK_CHOOSE;
    r = JS_STEP_DONE;
    /* Steps 8 and 11. A traversable created at its destination (a noopener one) is not navigated again. */
    if (at_destination || !window_proxy_is(navigable)) goto out;
    /* §7.4.2.2 step 16: a destination that differs from the active entry's URL in its fragment alone is navigated to as
       a fragment. Either navigate runs the page's `navigate` listeners, so the behavior parks on it. */
    if (JS_VALUE_GET_PTR(navigable) == JS_VALUE_GET_PTR(document_window_proxy(ctx)) &&
        session_history_is_fragment_navigation(ctx, url)) {
        address = link_address_value(ctx, el, hrefv, url);
        *phase = LINK_FRAGMENT;
        r = session_history_fragment_nav_call(ctx, call_phase, cb, cb_cap, address, /*url_nav*/ 0,
                                              navigable_history_handling(ctx, url, "auto"), involvement, el,
                                              JS_UNDEFINED, out_cb, out_argc);
        JS_FreeValue(ctx, address);
        goto out;
    }
    *phase = LINK_DOCUMENT;
    r = navigable_navigate_call(ctx, call_phase, cb, cb_cap, navigable, url, referrer_policy, involvement, el,
                                JS_UNDEFINED, out_cb, out_argc);
    if (r <= 0) {
        *phase = LINK_CHOOSE;
        r = r < 0 ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }
out:
    JS_FreeValue(ctx, navigable);
    JS_FreeValue(ctx, hrefv);
    free(target);
    free(url);
    return r;
}

/* Declared once per agent, installed per realm. */
static int g_hl_set[HL_N];
static int g_hl_tostring = -1;

void hyperlink_declare(JSContext *ctx)
{
    int i;
    for (i = 0; i < HL_N; i++)
        g_hl_set[i] = HL_M[i].readonly ? -1
                                       : idl_setter_id(ctx, IDL_USVSTRING, false, js_link_set, HL_M[i].member);
    g_hl_tostring = idl_method_id(ctx, NULL, 0, js_link_tostring, 0);
    hyperlink_download_declare(ctx);
}

void hyperlink_free(void)
{
    int i;

    DCHECK(g_hl_tostring >= 0, "§4.6.3 was released in an agent that never declared it");
    for (i = 0; i < HL_N; i++) g_hl_set[i] = -1;
    g_hl_tostring = -1;
    hyperlink_download_free();
}

void hyperlink_install(JSContext *ctx, JSValueConst proto)
{
    int i;

    DCHECK(g_hl_tostring >= 0, "HTMLHyperlinkElementUtils was installed before it was declared");
    for (i = 0; i < HL_N; i++)
        idl_install_accessor(ctx, proto, HL_M[i].name, js_link_get, HL_M[i].member, g_hl_set[i]);
    idl_install_method(ctx, proto, "toString", g_hl_tostring);
}
