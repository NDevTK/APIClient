/* HTMLHyperlinkElementUtils — HTML §4.6.3, the URL members of `<a>` and `<area>`.
 *
 * WHAT IT IS. `a.protocol`, `a.host`, `a.pathname`, `a.search`, `a.hash` and the rest are the SAME eleven
 * algorithms the URL interface exposes, over a URL that lives in the element's `href` CONTENT ATTRIBUTE rather
 * than in a URL object. So they are not implemented here: url_member_get and url_member_set are, and this
 * component supplies the record and decides where it comes from and where it goes back to. Two copies of "what
 * is this URL's host" would be two answers, and the second one is always the one that is subtly wrong.
 *
 * REINITIALISE, EVERY TIME. §4.6.3's "reinitialize url" re-parses the href attribute against the element's node
 * document base URL on every access, and that is load-bearing rather than lazy: the attribute is ordinary
 * markup and anything can have written it — `setAttribute('href', …)`, the parser, another flow's DOM delta —
 * so a URL cached on the element would answer for a document nobody is in. Re-parsing also makes these members
 * correct under time travel for free: the attribute read goes through the DOM chokepoint, so each flow reads
 * its own href and gets its own answer with nothing cached to invalidate.
 *
 * A failed parse is not an error. §4.6.3 says the url is then null: `href` answers the raw attribute value,
 * because a page that wrote garbage into href must read that garbage back, `protocol` answers ":", and every
 * other member answers "". None of these throw; a browser does not, and a page that sets `a.port = "notaport"` simply keeps the
 * port it had.
 *
 * WHY IT IS NOT A REFLECTION. `href` was declared as a plain string reflection, which is what an attribute
 * MIRROR is — and href is not one: reading it RESOLVES against the document base and re-serialises, so
 * `<a href="/x">` reads back as `http://host/x`, not as `/x`. That is the whole of what url/toascii and
 * url/url-setters-a-area measure, and a mirror answers every one of them wrong. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "solver/solve.h"      /* the @S URL class's ONE detector — §4.6.5 step 4 is an arrival at it */
#include "solver/concolic.h"   /* href is a slot a SOURCE can be stashed in — the members keep its provenance */
#include "core/html/hyperlink.h"
#include "core/html/activation_behavior.h"   /* §2.9's one pair, which this file registers */
#include "core/html/referrer_policy_attribute.h"   /* §4.6.5 step 11's hyperlink referrer policy */
#include "core/html/html_base_element.h"   /* §4.2.3's get an element's target — see §4.6.5 step 3 below */
#include "core/dom/element.h"
#include "core/dom/document.h"
#include "core/url/url.h"
#include "core/idl_args.h"
#include "core/dom/node.h"
#include "core/events/event_target.h"
#include "core/frame/navigable.h"
#include "core/frame/session_history.h"   /* §7.4.2.2 step 16's fragment arm, through its door */
#include "core/frame/user_navigation_involvement.h"   /* §4.6.2's userInvolvement for the click */
#include "core/frame/window_proxy.h"   /* the brand on what §7.3.1.7's rules answer with — see §4.6.5 step 11 */
#include "core/frame/window_features.h"
#include "core/html/user_activation.h"   /* §7.3.1.7 step 8's transient activation and its consumption */
#include "quickjs-step.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* §4.6.3 "reinitialize url": "set element's url to the result of encoding-parsing a URL given element's href
   content attribute's value, RELATIVE TO ELEMENT'S NODE DOCUMENT" — which is §2.4.3's DOCUMENT BASE URL of the
   document the element is IN. Both halves of that changed here: it asked the RUNNING REALM's active document
   (the wrong document for an `<a>` in a DOMParser tree, or in a second Document of this agent), and that
   function answered with the document's ADDRESS rather than its base URL (wrong for every page carrying a
   `<base href>`, which is exactly the markup that exists to move where `a.href` points).
   Returns false when there is no href or it does not parse — the url is then null, which every member has an
   answer for.
   `raw_href` receives the attribute's VALUE (owned; JS_NULL when absent), which is a CONCOLIC when a flow
   stashed an attacker string there — the parse then runs on its concrete EXAMPLE, and js_link_get answers the
   members from the unknown record instead (hyperlink_member_unknown) unless that example does not parse. */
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

    /* A concolic with no example yet has no bytes to parse here; js_link_get answers it as an unknown url. */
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

/* The mixin's members, in IDL order. `origin` is readonly; the rest are accessors whose setter re-serialises
   the URL back into the href attribute. IT IS INDEXED BY THE MEMBER ID, which the row's own `member` field
   asserts at every use — the getter below needs the member's NAME to tell one derivation from another, and a
   table that merely happened to be in enum order would answer with a neighbour's name the day a member is
   inserted. */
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
static JSValue hyperlink_member_unknown(JSContext *ctx, JSValueConst el, JSValueConst href, int magic)
{
    const char *base_url = document_base_url_of(node_of(el)->owner_document);
    JSValueConst argv[2];
    JSValue base = JS_UNDEFINED, rec, r;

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
    r = url_member_unknown(ctx, rec, HL_M[magic].member);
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
    /* Unknown input in the href is an unknown url unless its example is bytes that do not parse, which the
       null-url answers below take. */
    if (concolic_is(raw) && (ok || !concolic_example_present(raw))) {
        if (ok) url_record_free(&u);
        r = hyperlink_member_unknown(ctx, this_val, raw, magic);
        JS_FreeValue(ctx, raw);
        return r;
    }
    if (!ok) {
        /* HTML §4.6.3 API for hyperlink elements, each getter's null-url step: `href` is the attribute's own
           value (steps 3 and 4 — a page that wrote something unparseable reads back what it wrote, and an
           attacker string reads back still tainted), `protocol` is ":" (step 2), and every other member is
           the empty string. */
        if (magic == URL_HREF && !JS_IsNull(raw)) return raw;
        JS_FreeValue(ctx, raw);
        if (magic == URL_PROTOCOL) return JS_NewStringLen(ctx, ":", 1);
        return JS_NewStringLen(ctx, "", 0);
    }
    {
        char *s = url_member_get(&u, magic);   /* step 5, "url, serialized", and each member's own getter */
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

    /* §4.6.3: setting `href` sets the CONTENT ATTRIBUTE and nothing else — it is not parsed here, because the
       attribute is what the element holds and every getter re-parses it anyway.
       IT IS SET AS A VALUE AND NEVER AS BYTES, and this is FIRST because it is upstream of the getter above: a
       read cannot recover provenance a write never recorded. `a.href = location.hash.slice(1)` assigns unknown
       external input, and asking it for a C string is the ToString this engine has no concolic semantics for —
       it aborts in JS_ToStringInternal, and in a release build throws a TypeError that this component then
       dropped, so the write never reached §@S's (element, name) shadow at all. §4.9's attribute write already
       knows what a concolic is: it records the taint and stores the shape. Hand it the value. */
    if (magic == URL_HREF) {
        element_attr_set_value(ctx, this_val, "href", val);
        return JS_UNDEFINED;
    }

    /* §4.6.3's OTHER setters modify a URL RECORD, which is bytes — so unknown external input assigned to
       `a.protocol`/`a.host`/`a.search`/`a.hash` has no modelled answer yet and must not be quietly stringified
       into one. What to build: url_member_set over a concolic component, re-serialising into an href that keeps
       the provenance the way js_link_get's getter above now does. */
    DCHECK(!concolic_is(val),
           "a URL member of a hyperlink was assigned unknown external input — §4.6.3's setter writes it into a "
           "URL record as bytes, which takes the source identity and the domain off the triple. Build "
           "url_member_set over a concolic component and re-serialise under the same provenance");
    v = JS_ToCStringLen(ctx, &vlen, val);
    if (!v) return JS_EXCEPTION;

    /* Every other member: reinitialise, apply §4.4's setter, and write the whole URL back. A null url means
       there is nothing to modify, which §4.6.3 states as "return" — not as an error. */
    if (!hyperlink_url(ctx, this_val, &u, NULL)) {
        JS_FreeCString(ctx, v);
        return JS_UNDEFINED;
    }
    /* url_member_set only fails for href, which this branch never passes, so its result carries no case the
       spec has an answer for here. */
    DCHECK(magic != URL_HREF, "the href setter must not reach the URL-record path");
    if (magic == URL_ORIGIN) {
        /* §4.4: `origin` is readonly. Reaching a setter for it means one was declared, which is a mistake in
           the declaration below rather than anything a page can cause. */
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

/* §4.6.3's stringifier is `href`. */
static JSValue js_link_tostring(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)argc; (void)argv; (void)magic;
    return js_link_get(ctx, this_val, URL_HREF);
}

/* §4.6.5 "Following hyperlinks" — FOLLOW THE HYPERLINK CREATED BY AN ELEMENT, and DOM §2.9's activation
 * behaviour is how it is reached.
 *
 * THE NUMBER WAS §4.6.3 IN EVERY LINE OF THIS HALF OF THE FILE AND §4.6.3 IS A DIFFERENT SECTION. It is "API
 * for hyperlink elements" — `href`, `protocol`, `host`, `hash` — which the TOP half of this file cites
 * correctly, so the file was right about its own members and wrong about its own algorithm, in the failure mode
 * CLAUDE.md rates worse than no citation at all: a number that reads as authoritative and sends the reader to
 * a clause that does not mention the thing. Two sections are meant here and they are not the same one:
 * §4.6.5 "Following hyperlinks" owns follow-the-hyperlink and get-an-element's-noopener; §4.6.2 "Links created
 * by a and area elements" owns the ACTIVATION BEHAVIOUR that reaches them. Only this half is corrected — the
 * §4.6.3 citations above are about the URL members and are right.
 *
 * WHAT WAS MISSING. This component was the URL members and nothing else, so `<a href>` was a rich set of
 * accessors over a link that could not be followed: clicking one dispatched a real §2.9 click, ran every
 * listener, and then dropped the event. `e.preventDefault()` on such a click suppressed nothing, because there
 * was nothing after the walk to suppress.
 *
 * IT IS THE ELEMENT'S OWN BEHAVIOUR, not a listener, which is why it is registered here rather than installed
 * as one: a page cannot remove it, cannot see it in a listener list, and cannot run it out of order. §2.9 picks
 * the activation target while it builds the path and runs it after the walk only if nothing cancelled.
 *
 * THE NAVIGATION IS §7.2.2.1's, reached through navigable_open — the same §7.3.1.7 rules for choosing a
 * `window.open()` applies. `rel="noopener"` and `rel="noreferrer"` are where this caller's noopener comes
 * from instead of a features string, which is the only difference between the two callers. */
/* ---- HTML §4.6.8 "Link types" AND §4.6.5's GET AN ELEMENT'S NOOPENER --------------------------------------
 *
 * §4.6.8: "To determine which link types apply to a link, a, area, or form element, the element's rel attribute
 * must be split on ASCII whitespace. The resulting tokens are the keywords for the link types that apply to
 * that element." And of the keywords themselves: "Keywords are always ASCII case-insensitive, and must be
 * compared as such."
 *
 * BOTH HALVES OF THAT SENTENCE WERE WRITTEN DOWN HERE AND NEITHER WAS PERFORMED. The membership test was
 * `strstr(rel, "noopener") != NULL`, sitting under a comment reading "A relation LIST is space-separated and
 * ASCII case-insensitive" — which is the rule stated correctly directly above the code that breaks it, and a
 * substring search is neither of the two things it names. It was wrong in BOTH directions at once, which is
 * why no test shaped like "does rel=noopener work" could find it: `rel="nonoopener"` CONTAINS the eight bytes
 * at offset 2 and is not the keyword, so a window was severed from its opener on a token that means nothing;
 * and `rel="NOOPENER"` IS the keyword and does not contain the bytes, so the attribute a page actually wrote
 * did nothing at all.
 *
 * ONE ALGORITHM, THREE ELEMENT KINDS, TWO CALLERS. §4.6.5 defines get-an-element's-noopener over "an a, area,
 * or form element", and the standard reaches it from follow-the-hyperlink and from §4.10.22.3 "Form submission
 * algorithm" step 21. Written as an `if` at the hyperlink caller it was invisible to the other one — which is
 * exactly what §4.10.3's supported-token row had to say out loud about itself, and why that row could only
 * answer with the empty set. */

/* INFRA's ASCII whitespace: TAB, LF, FF, CR, SPACE. Named here because §4.6.8's split is over that set and not
   over `isspace`, which is the C LOCALE's and answers for U+000B as well. */
static bool link_ascii_ws(char c)
{
    return c == ' ' || c == '\t' || c == '\n' || c == '\f' || c == '\r';
}

/* §4.6.8's determination over ONE attribute value — the split, and that section's own comparison for each
   token. `rel` is the `rel` attribute's value, or NULL when the attribute is absent, which is the EMPTY set of
   link types rather than a value to default past: an element with no `rel` has no link types, which is a
   positive statement and the one every keyword is false against. */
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
            /* §4.6.8's "ASCII case-insensitive", written out rather than reached for as `strncasecmp`: that
               one is the C LOCALE's, and a Turkish locale folds `I` to `ı`. A link-type keyword is ASCII by
               definition and must not depend on where the process is running. */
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

/* §4.6.5 step 2's "ASCII case-insensitive match for `_blank`", over a target that is NOT NUL-terminated — a
   navigable name is a DOMString and its length travels with it. */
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

    /* Step 1: "If element's link types include the noopener or noreferrer keyword, then return true."
       `noreferrer` implies `noopener` because a window with no referrer has no opener — the opener is how it
       would have one — which is the same implication §7.4's features string carries. */
    if (link_types_include(rel, "noopener") || link_types_include(rel, "noreferrer"))
        r = true;
    /* Step 2: "If element's link types do not include the opener keyword and target is an ASCII
       case-insensitive match for `_blank`, then return true." THIS CLAUSE IS WHY `<a target=_blank>` WITH NO
       `rel` AT ALL SEVERS THE OPENER in every current browser, and its absence here was not a pedantic gap:
       it is the default for the commonest target a page writes, so the engine gave every `_blank` window an
       opener that a browser does not.
       NAMED RESIDUAL. What is not covered: step 3, the blob-URL-entry clause — "If url's blob URL entry is not
       null: let blobOrigin be url's blob URL entry's environment's origin; let topLevelOrigin be element's
       relevant settings object's top-level origin; if blobOrigin is not same site with topLevelOrigin, then
       return true." What the next diff builds: a third parameter on this entry holding §4.6.5's `url` as a
       parsed URL RECORD, a blob URL entry reachable from one, and INFRA's SAME SITE relation over the two
       origins. How its absence shows: following `<a href="blob:…">` to a blob minted by a cross-site
       environment opens a window that still has an opener, where a browser severs it — and, because step 3 is
       the only clause that can answer true for a target that is neither `_blank` nor `rel`-marked, the
       divergence is silent everywhere else. */
    else
        r = !link_types_include(rel, "opener") && link_target_is_blank(target, target_len);
    free(rel);
    return r;
}

bool hyperlink_rel_supported(const char *token, size_t len)
{
    size_t i;
    /* §4.6.2 "Links created by a and area elements" and §4.10.3 "The form element" say the same sentence about
       their own element kinds: "The possible supported tokens are noreferrer, noopener, and opener", filtered
       to those that "impact the processing model, and are supported by the user agent". The model is §4.6.5
       "Following hyperlinks"'s get-an-element's-noopener, which this component runs, and it now runs BOTH of
       that algorithm's decidable clauses — so all three keywords impact it and all three are reported.
       `opener` used to be absent from this list, correctly, because the second clause was not built; it is
       here now because that clause is, directly above. */
    static const char *const KEYWORDS[] = { "noopener", "noreferrer", "opener" };

    DCHECK(token != NULL,
           "HTML §4.6.2 \"Links created by a and area elements\"'s supported-token question was asked with "
           "no keyword — the caller resolves the candidate string before asking, so a null here is a caller "
           "that asked without one");
    /* §7.1's validation step 2 lowercased the candidate already, so this is an exact compare and not a second
       ASCII-case-insensitive matcher standing beside the algorithm's own. */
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
    /* §4.6.2 "Links created by a and area elements" gives `a` and `area` an activation behaviour, and its
       STEP 1 is this test: "If element has no href attribute, then return." `<a>` with none is not a hyperlink
       at all — it is a placeholder the spec says nothing happens for. */
    q = lxb_dom_element_qualified_name((lxb_dom_element_t *)n, &qn);
    if (!q || !((qn == 1 && q[0] == 'a') || (qn == 4 && !memcmp(q, "area", 4)))) return false;
    /* PRESENCE, so it asks for the VALUE and not for bytes — a link whose href a flow tainted is still a link,
       and stringifying it merely to learn that it exists is the de-taint this component is being cured of. */
    href = element_attr_get_value(ctx, el, "href");
    has = !JS_IsNull(href) && !JS_IsException(href);
    JS_FreeValue(ctx, href);
    return has;
}

/* §4.6.5's cannot navigate: "element's node document is not fully active; or element is not an a element and
   is not connected". A node document other than this realm's associated Document is one the realm made with no
   navigable (a DOMParser result, a template's contents, `new Document()`), so it is not fully active. */
static bool link_cannot_navigate(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);
    size_t qn = 0;
    const lxb_char_t *q;

    if (n->owner_document != document_associated(ctx) || !document_fully_active(ctx)) return true;
    q = lxb_dom_element_qualified_name((lxb_dom_element_t *)n, &qn);
    return !(qn == 1 && q[0] == 'a') && !node_is_connected(n);
}

/* link_run_activation's sub-stages in its `phase` byte: §7.3.1.7 steps 2-7 and step 8's create, step 8's popup
   blocker, and §4.6.5 step 11's navigate parked in §7.4.2.2 step 16's fragment arm or in its navigate door. */
enum { LINK_CHOOSE = 0, LINK_ACTIVATION, LINK_FRAGMENT, LINK_DOCUMENT };

/* §4.6.5 step 4's encoding-parse of `href` relative to this realm's document, serialized (step 9's urlString),
   or NULL where it is failure. Owned. */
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

int hyperlink_run_activation(JSContext *ctx, JSStepHdr *h, JSValueConst el, JSValueConst ev, uint8_t *phase,
                             uint8_t *ua_phase, uint8_t *call_phase, JSValue *cb, int cb_cap, JSValue in,
                             uint32_t *req, JSValue **out_cb, int *out_argc)
{
    /* §4.6.5 step 11's navigate parked in §7.4.2.3.3, which owns the rest of this behaviour: its answer ends it. */
    if (*phase == LINK_FRAGMENT) {
        int rc = session_history_fragment_nav_call(ctx, call_phase, cb, cb_cap, JS_UNDEFINED, 0, NULL,
                                                   USER_NAVIGATION_INVOLVEMENT_NONE, JS_NULL, in, out_cb,
                                                   out_argc);

        if (rc > 0) return rc;
        *phase = LINK_CHOOSE;
        return rc < 0 ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }
    if (*phase == LINK_DOCUMENT) {
        int rc = navigable_navigate_call(ctx, call_phase, cb, cb_cap, JS_UNDEFINED, NULL, NULL,
                                         USER_NAVIGATION_INVOLVEMENT_NONE, JS_NULL, in, out_cb, out_argc);

        if (rc > 0) return rc;
        *phase = LINK_CHOOSE;
        return rc < 0 ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }
    JS_FreeValue(ctx, in);   /* no call of this behaviour's is outstanding, so it is the driver's filler */

    JSValue hrefv = element_attr_get_value(ctx, el, "href");
    /* §4.6.5 step 4's OPERAND, ASKED ONCE AND READ THREE TIMES BELOW. An href a flow computed out of unknown
       external input has no bytes for step 4's encoding-parse to produce a URL record from, and therefore no
       urlString for step 11 to navigate to — see the arrival below for why that ends the algorithm rather
       than picking a destination. */
    const bool href_is_unknown = concolic_is(hrefv) != 0;
    const char *href, *tv, *referrer_policy;
    size_t tlen = 0;
    char *target;
    WindowFeatures feat = { false, false, false };
    JSValue r;
    /* §4.6.5 step 6 takes only the FIRST return value of §7.3.1.7's rules; the second is written and not read. */
    WindowType window_type;
    bool at_destination = false;   /* a noopener traversable, created at its destination (navigable.h) */
    bool create = false;           /* §7.3.1.7 step 8's third option is taken */

    /* §4.6.5 step 1: "if subject cannot navigate, then return." Asked at the behaviour's first entry, before
       step 4 parses the href, so an element that cannot navigate announces no URL sink. */
    if (*phase == LINK_CHOOSE && link_cannot_navigate(ctx, el)) {
        JS_FreeValue(ctx, hrefv);
        return JS_STEP_DONE;
    }
    /* §4.6.5 STEP 4's ARRIVAL AT THE @S URL CLASS, THROUGH THE ONE DETECTOR AND NEVER AN `if` HERE.
       `a.href = location.hash.slice(1)` then a click navigates to a destination the attacker names, and
       navigating is what executes the `javascript:` scheme (solver/solve.h), so this element's activation is
       the same sink as §7.2.4's three whole-URL algorithms, as §7.2.2.1's `url` argument and as §4.10.22.3's
       action. Those three announce through solve_url_sink and this door did not — which is not one door
       missing a feature: it is the dispatch over WHAT A SET OF BYTES IS asked at three entries out of four,
       and the entry that skipped it did not report an absent capability, it ABORTED THE ENGINE on input every
       other entry records. A page that computes an href and clicks it is ordinary, so the population was real.
       UNCONDITIONAL ON TAINT, like the other three and for their reason: solver/solve.c's URL detector is both
       the exploration-time recorder and the verification-time fire oracle, so a candidate run's href is a
       plain String by construction and announcing only the tainted arm leaves the search parked with nothing
       ever witnessed — exactly the half-a-search solve.h names.
       UNCONDITIONAL ON THE VALUE TOO, which is where this algorithm and §7.2.2.1's part company a second time.
       Step 4 encoding-parses the attribute whatever it holds, so `<a href="">` IS a destination — it resolves
       against the document's own address and a click reloads — while §7.2.2.1 step 3 leaves urlRecord null for
       the empty string. The `url_is_null` condition core/frame/navigable.c reads before its own announcement
       is that algorithm's step and not this one's, and copying it here would suppress the sink for the one
       href value a page writes without meaning to.
       AND THE `DFAIL` THIS REPLACES NAMED THE WRONG REMEDY, WHICH IS RECORDED HERE RATHER THAN DELETED WITH
       IT. It said to "build navigable_open over a concolic destination, forking the feasible arm and carrying
       the source into the navigation", and that half was a claim about this DESIGN written by someone who
       knew exactly what was missing and was guessing at what fills it. Three siblings had since settled the
       same question the other way, in writing. §7.4.2.2 "Beginning navigation" reads the destination at SIX
       predicates — the `javascript` scheme, whether the scheme is a fetch scheme, equality with the active
       document's url, the fragment together with equality-excluding-fragments, the about:blank/about:srcdoc
       match, and the origin — so an arm per feasible destination is not a fork of a NAVIGATION, it is a fork
       of a URL PARSE, and the arm that wins it still has no bytes to fetch. What the siblings do instead is
       end the algorithm at the announcement, and core/frame/location.c states the reason in full: navigating
       the exploring flow on a guess tears down the Document that flow is exploring for an address the run
       never computed, while the real §7.4.2.2 runs in the CANDIDATE flow over the attacker's real bytes,
       which is §Re-execution discharging the constraint rather than modelling it. */
    if (*phase == LINK_CHOOSE && solve_url_sink(ctx, hrefv)) {   /* once, at the behaviour's first entry */
        JS_FreeValue(ctx, hrefv);
        return JS_STEP_YIELD;
    }
    DCHECK(href_is_unknown || JS_IsString(hrefv),
           "a hyperlink with no href was picked as an activation target — hyperlink_has_activation is what decides "
           "that, and it reads the same attribute");
    /* Borrowed from `hrefv`, which outlives the navigation below — one read of the attribute, not two. NULL
       for an unknown destination, which is the same word core/frame/navigable.c hands navigable_open from
       §7.2.2.1's own unknown arm: §7.3.1.7's rules do not read the url at all, so steps 6-8 below still run in
       full and choose the right navigable, and only the tail that needs an ADDRESS is narrowed. */
    href = href_is_unknown ? NULL : JS_ToCString(ctx, hrefv);
    /* §4.6.5 step 11's "referrerPolicy set to subject's hyperlink referrer policy", of which the `noreferrer`
       link type is the half this build answers — §4.6.8's determination, asked through the ONE entry that runs
       it. §4.6.5's NOOPENER is asked below instead of here, because its second clause reads the resolved
       `target` and that string does not exist until §4.2.3 has answered. */
    feat.noreferrer = hyperlink_link_types_include(ctx, el, "noreferrer");
    /* §4.6.5 "Following hyperlinks" steps 2-3: "Let targetAttributeValue be the empty string. If subject is an
       `a` or `area` element, then set targetAttributeValue to the result of GETTING AN ELEMENT'S TARGET given
       subject." Both words of that are the algorithm's and neither was here: this read the `target` attribute
       raw, so it never looked for the document's `<base target>` (§4.2.3 step 1.2), and it never applied
       §4.2.3 step 2's reset — a `target` carrying both an ASCII tab/newline and a `<` is the tail of an
       unterminated attribute in an HTML injection, and this engine named a window after it where a browser
       refuses to. That is a smuggling primitive on the security half, and it is fixed by CALLING the algorithm
       rather than by adding its steps here: `window.open` must NOT reset (§7.2.2.1 does not run this), so the
       two paths differ by which algorithm supplies the name and by nothing else.
       It is still handed over AS IT IS — this line used to substitute the literal "_self" for an absent or
       empty target, which is HTML §7.3.1.7 "Navigable target names" step 4 written a second time in a caller.
       The rules for choosing a navigable answer the current navigable for the empty string themselves.
       COPIED BECAUSE THE POINTER IS BORROWED from a Lexbor attribute buffer that the navigation below outlives,
       and NUL-terminated because navigable_open takes a C string — which is where a name holding an embedded
       U+0000 loses its tail today (`targeting-with-embedded-null-in-target.html` reads `abc` for `abc\0def`).
       That is the navigable NAME's representation and not this call's: it is a DOMString the whole way down and
       the fix is to hold it as a JSValue, which the same length is already carried past here for. */
    tv = html_base_element_get_target(node_of(el), NULL, 0, &tlen);
    target = lexbor_malloc(tlen + 1);
    CHECK(target != NULL, "§4.6.5 step 3: OOM copying a hyperlink's target");
    memcpy(target, tv, tlen);
    target[tlen] = '\0';
    /* §7.4 STEPS 6 AND 14. `phase` and `req` are this behaviour's suspension, held by the dispatch machine that
       called it: the navigate inside here FETCHES, and when that fetch becomes the host request it already has
       to be (navigable.h), it is these two words the wait lives in and this line that returns JS_STEP_YIELD.
       It does not park yet — navigable_open reaches the host's synchronous fetcher — so this always finishes in
       one entry, and the contract is what makes the change to child_document a change to child_document. */
    /* §4.6.5 step 11 navigates "with … sourceElement set to subject" — the element is what makes this an
       ELEMENT-initiated navigation, which is the one thing §7.3.1.7's rules cannot ask of the name alone and
       the fact the assert at their entry is about. */
    /* §4.6.5's GET AN ELEMENT'S NOOPENER, ONE COMPONENT AND NOT AN `if` HERE — §4.10.22.3 step 21 asks the
       same question of a `form` and used to be unable to, which is what a substring test written into this
       caller costs. It is asked AFTER the target because step 2 compares that target against `_blank`. */
    feat.noopener = hyperlink_element_noopener(ctx, el, target, tlen);
    /* §4.6.5 step 11's subject's hyperlink referrer policy: "no-referrer" for the `noreferrer` link type,
       otherwise the current state of the `referrerpolicy` attribute. */
    referrer_policy = feat.noreferrer ? "no-referrer"
                                      : referrer_policy_attribute_keyword(lxb_dom_interface_element(node_of(el)));
    /* §7.3.1.7's rules: steps 2-7 at the first entry, and step 8's popup blocker (a question over §6.4.1's
       transient activation, which forks) at a sub-stage of its own, since one stage holds one outstanding
       question; its create follows consuming user activation (§6.4.2), which asks nothing. */
    r = JS_UNDEFINED;
    window_type = WINDOW_TYPE_EXISTING_OR_NONE;
    if (*phase == LINK_CHOOSE) {
        r = navigable_open_choose(ctx, target, &feat, node_of(el), &window_type);
        if (JS_IsUndefined(r)) {
            if (navigable_popup_blocker()) *phase = LINK_ACTIVATION;
            else if (navigable_open_sandboxed(ctx)) r = JS_NULL;
            else create = true;
        }
    }
    if (*phase == LINK_ACTIVATION) {
        bool activated = false;
        int rc = user_activation_transient_run(ctx, h, ua_phase, &activated);

        if (rc) {
            if (href) JS_FreeCString(ctx, href);
            JS_FreeValue(ctx, hrefv);
            free(target);
            return rc;
        }
        /* Step 8's first option (no transient activation, popups blocked) and its second (the sandboxed
           auxiliary navigation browsing context flag) both leave chosen null and consume nothing. */
        if (!activated || navigable_open_sandboxed(ctx)) r = JS_NULL;
        else create = true;
    }
    if (create) {
        user_activation_consume(ctx);   /* step 8's third option, before it creates */
        r = navigable_open_create(ctx, href, target, &feat, &window_type, &at_destination, /*post*/ NULL,
                                  referrer_policy);
    }
    *phase = LINK_CHOOSE;
    /* §4.6.5 STEP 11: "Navigate targetNavigable to urlString using subject's node document, with referrerPolicy
       set to subject's hyperlink referrer policy, userInvolvement set to userInvolvement, and sourceElement set
       to subject." THE NUMBER WAS 9 HERE AND 11 EIGHT LINES ABOVE, IN ONE FUNCTION. Step 9 is "let urlString be
       the result of applying the URL serializer to urlRecord" and step 10 is the hyperlinkSuffix append; the
       navigate is step 11 of an eleven-step list, which engine/specindex/steps/html.json records for §4.6.5's
       third `<ol>` and which this file's own §4.6.5-step-11 sites already said. The other four `step 9` sites
       are listed in the report that landed this; they are a cluster written from one retired edition and are
       repaired per site rather than swept, because a disagreement says a defect exists and not which side has
       it. IT IS THIS CALLER'S STEP AND IT IS UNCONDITIONAL — there is no urlRecord-is-null test here,
       because §4.6.5 step 4 RETURNS when the parse fails rather than carrying a null forward, and no windowType
       branch, because step 6 takes only the FIRST return value of the rules. That is precisely where this
       algorithm and §7.2.2.1's part company: an empty `href` resolves against the document's own address and
       so a click on `<a href="">` reloads, while `window.open("")` on an existing navigable does nothing at
       all. The one navigate that used to live inside navigable_open was THIS one, imposed on both callers.
       A traversable the rules created is navigated here too, from the initial about:blank it was created
       holding; only a noopener one, created at its destination in a new browsing context group, is not.
       AND THE SECOND CONDITION IS NOT STEP 11's — it is the difference between a step whose CONDITION is false
       and a step whose condition is TRUE and which this engine cannot perform, and writing them as one `if` is
       what would hide that. An unknown destination reaches step 11 like any other; what it cannot be given is
       an address.
       RESIDUAL — THE CODE IS RIGHT AND NARROWER. NOT COVERED: with an unknown destination the exploring flow
       loads no document, so the chosen navigable goes on showing what it was showing, and a `_blank` arm is
       handed no url and stays at §7.3.2.1's initial about:blank. THE NEXT DIFF BUILDS a navigation whose
       DESTINATION is concolic — the whole-URL half of the same capability core/frame/location.c's
       component-setter assert names by URL §4.4's url_parse_override and core/frame/navigable.c's §7.2.2.1
       step 16.1 residual names for `window.open` — so §7.4 step 14's load job forks over the domain instead of
       being skipped; the two are ONE landing, because a destination that is concolic at one door and bytes at
       the other is two answers to the question navigable_open exists to ask once. HOW ITS ABSENCE WOULD SHOW:
       a route a bundle reaches ONLY by clicking a link whose href it computed from unknown input contributes
       no @H endpoint and no sink of its own to exploration, so the run's learned surface is missing everything
       behind that route while the @S URL entry for the href stands parked — read it as the endpoint set and
       the parked entry disagreeing about the same address. */
    if (!at_destination && window_proxy_is(r) && href != NULL) {
        char *url_string = link_url_string(ctx, href);

        /* §7.4.2.2 navigate step 16: no documentResource and no response, so a destination that equals this
           navigable's active entry's URL with exclude fragments and has a fragment is navigated to as a
           fragment (§7.4.2.3.3), which runs the page's `navigate` and `popstate` listeners, so the behaviour
           parks on that algorithm's door. Steps 14-15 resolve "auto" first. Step 16.1 hands on §4.6.5 step
           11's userInvolvement, which §4.6.2's activation behavior takes from the click (§7.4.2.1's user
           navigation involvement for an Event), and sourceElement, this link. */
        if (url_string && JS_VALUE_GET_PTR(r) == JS_VALUE_GET_PTR(document_window_proxy(ctx)) &&
            session_history_is_fragment_navigation(ctx, url_string)) {
            JSValue url_value = JS_NewString(ctx, url_string);
            int rc;

            CHECK(!JS_IsException(url_value), "§4.6.5 step 11: OOM spelling a hyperlink's url");
            *phase = LINK_FRAGMENT;
            rc = session_history_fragment_nav_call(ctx, call_phase, cb, cb_cap, url_value, /*url_nav*/ 0,
                                                   navigable_history_handling(ctx, url_string, "auto"),
                                                   user_navigation_involvement_of_event(ctx, ev), el,
                                                   JS_UNDEFINED, out_cb, out_argc);
            JS_FreeValue(ctx, url_value);
            free(url_string);
            JS_FreeValue(ctx, r);
            JS_FreeCString(ctx, href);
            JS_FreeValue(ctx, hrefv);
            free(target);
            (void)req;
            return rc;
        }
        free(url_string);
        /* NO §7.4.2.2 `documentResource`: §4.6.5's follow the hyperlink states none, and the string arm of
           that argument is §4.8.5's `srcdoc` alone. The navigate runs the page's `navigate` listeners
           (§7.4.2.2's cross-document navigate event), so the behaviour parks on its door. */
        {
            int rc;

            *phase = LINK_DOCUMENT;
            rc = navigable_navigate_call(ctx, call_phase, cb, cb_cap, r, href, referrer_policy,
                                         user_navigation_involvement_of_event(ctx, ev), el, JS_UNDEFINED, out_cb,
                                         out_argc);
            JS_FreeValue(ctx, r);
            JS_FreeCString(ctx, href);
            JS_FreeValue(ctx, hrefv);
            free(target);
            (void)req;
            if (rc > 0) return rc;
            *phase = LINK_CHOOSE;
            return rc < 0 ? JS_STEP_ABRUPT : JS_STEP_DONE;
        }
    }
    if (href) JS_FreeCString(ctx, href);
    JS_FreeValue(ctx, hrefv);
    free(target);
    (void)req;
    /* A URL THAT DOES NOT PARSE IS NOT AN ERROR HERE. §4.6.5 step 4 says to return if the url is failure, and a
       click is not a place a page can catch anything — unlike `window.open()`, whose caller gets the
       SyntaxError. */
    JS_FreeValue(ctx, r);
    return JS_STEP_DONE;
}

/* DECLARED ONCE PER AGENT, INSTALLED PER REALM — the IDL pool is sealed after agent init, so a helper that
   mints inline works for the first realm and aborts on the second. */
static int g_hl_set[HL_N];
static int g_hl_tostring = -1;

void hyperlink_declare(JSContext *ctx)
{
    int i;
    for (i = 0; i < HL_N; i++)
        g_hl_set[i] = HL_M[i].readonly ? -1
                                       : idl_setter_id(ctx, IDL_USVSTRING, false, js_link_set, HL_M[i].member);
    g_hl_tostring = idl_method_id(ctx, NULL, 0, js_link_tostring, 0);
    /* §2.9 asks ONE pair for every element, so it is registered with the declarations rather than from a
       per-prototype install that would set the same two pointers once per interface per realm. */
    event_target_set_activation(activation_behavior_has, activation_behavior_run);
}

void hyperlink_free(void)
{
    int i;

    DCHECK(g_hl_tostring >= 0, "§4.6.3 was released in an agent that never declared it");
    /* §2.9's ACTIVATION BEHAVIOUR IS GIVEN BACK BY WHOEVER CLAIMED IT, which is this file. The two pointers
       live in core/events/event_target.c and point at code in THIS one, so a release that kept them would
       leave the events layer holding a callback into a component the DOM group's cascade has already torn
       down — the shape core/agent_state.h found in idb_transaction. event_target_free asserts it. */
    event_target_set_activation(NULL, NULL);
    for (i = 0; i < HL_N; i++) g_hl_set[i] = -1;
    g_hl_tostring = -1;
}

void hyperlink_install(JSContext *ctx, JSValueConst proto)
{
    int i;

    DCHECK(g_hl_tostring >= 0, "HTMLHyperlinkElementUtils was installed before it was declared");
    for (i = 0; i < HL_N; i++)
        idl_install_accessor(ctx, proto, HL_M[i].name, js_link_get, HL_M[i].member, g_hl_set[i]);
    idl_install_method(ctx, proto, "toString", g_hl_tostring);
}
