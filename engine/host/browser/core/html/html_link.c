/* HTML §4.2.4 "The link element": fetching and processing the resource of an external resource link, for the
   link types preload (§4.6.8.20), modulepreload (§4.6.8.12) and stylesheet (§4.6.8.23). */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "solver/endpoint.h"      /* every request is recorded as an endpoint */
#include "core/idl_slots.h"
#include "core/url/url.h"
#include "core/dom/node.h"
#include "core/dom/element.h"
#include "core/dom/document.h"
#include "core/dom/render_blocking.h"   /* HTML §3.1.6 */
#include "core/dom/shadow_root.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/fetch/fetch.h"
#include "core/fetch/port_blocking.h"
#include "core/frame/policy_container.h"
#include "core/css/media_query.h"   /* matches the environment */
#include "solver/dom_cow.h"      /* an `href` can be unknown */
#include "solver/flow.h"         /* a fetch parks on a flow */
#include "solver/engine.h"       /* the scheduler serves the inventoried links */
#include "core/mime/mime_type.h"    /* the `type` attribute's groups */
#include "core/css/css_style_sheet.h" /* the sheet a stylesheet link creates */
#include "core/css/css_sheet_build.h"   /* its rules, built a rest unit at a time */
#include "solver/rest_unit.h"   /* the rest units the process steps rest at */
#include "core/encoding/encoding.h" /* the decoding of its bytes */
#include "core/loader/module_map.h"   /* modulepreload fetches into the document's module map */
#include "core/loader/script_fetch.h" /* an ok status */
#include "solver/concolic.h"        /* a nonce can be unknown */
#include "core/html/nonce_attribute.h" /* the request's nonce */
#include "core/html/referrer_policy_attribute.h" /* the request's referrer policy */
#include "core/html/cors_settings_attribute.h" /* the request's mode and credentials mode */
#include "core/html/image_source_set.h" /* the source an `as=image` preload selects */
#include "core/html/html_link.h"
#include <lexbor/core/base.h>   /* lexbor_malloc, the allocator that reports a refusal to the engine */

static int      g_ready;
static JSValue  g_state_key;
static JSAtom   g_atom_state = JS_ATOM_NULL;
static int      g_task_stepid = -1;
static int      g_sheet_stepid = -1;   /* the process steps of a stylesheet's reply */
/* The documents whose links html_link_parsed recorded and html_link_connected_step has still to serve, as an array
   with a length `n` and a cursor `i`. JS properties, because flows write it: a child navigable's document exists
   only in the flow that made it. Null-prototype, so a page's Object.prototype cannot answer for its fields. */
static JSValue  g_parsed;

static bool link_is_node(const lxb_dom_node_t *n)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && lxb_html_tree_node_is(n, LXB_TAG_LINK);
}

static const char *link_attr(lxb_dom_element_t *el, const char *name, size_t *out_n)
{
    size_t n = 0;
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)name, strlen(name), &n);

    if (out_n) *out_n = v ? n : 0;
    return (const char *)v;
}

/* Whether `rel` has a keyword: a set of space-separated tokens, compared ASCII case-insensitively (§4.6.8 "Link
   types"). */
static bool rel_has(const char *rel, size_t rel_n, const char *kw)
{
    size_t kw_n = strlen(kw), i = 0;

    if (!rel) return false;
    while (i < rel_n) {
        size_t start;
        while (i < rel_n && (rel[i] == ' ' || rel[i] == '\t' || rel[i] == '\n' ||
                             rel[i] == '\f' || rel[i] == '\r')) i++;
        start = i;
        while (i < rel_n && !(rel[i] == ' ' || rel[i] == '\t' || rel[i] == '\n' ||
                              rel[i] == '\f' || rel[i] == '\r')) i++;
        if (i - start == kw_n) {
            size_t k;
            for (k = 0; k < kw_n; k++) {
                char c = rel[start + k];
                if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
                if (c != kw[k]) break;
            }
            if (k == kw_n) return true;
        }
    }
    return false;
}

/* What external resource link an element's `rel` creates. */
typedef enum {
    LINK_EXT_NONE = 0,        /* none */
    LINK_EXT_PRELOAD,         /* §4.6.8.20 */
    LINK_EXT_MODULEPRELOAD,   /* §4.6.8.12 */
    LINK_EXT_STYLESHEET,      /* §4.6.8.23 */
    LINK_EXT_UNBUILT,         /* one whose steps are not built */
} LinkExternalType;

/* §4.6.8's other keywords that create an external resource link. `alternate` does so only with `stylesheet`. */
static const char *const LINK_EXT_KEYWORDS[] = {
    "stylesheet", "icon", "manifest", "prefetch", "preconnect", "dns-prefetch", "expect",
};

/* Classifies a `rel` value. html_link_rel_supported asks it of a single keyword, so what a page is told is
   supported is what the triggers below serve. */
static LinkExternalType link_rel_external_type(const char *rel, size_t rel_n)
{
    size_t i;

    if (!rel) return LINK_EXT_NONE;
    if (rel_has(rel, rel_n, "preload")) return LINK_EXT_PRELOAD;
    if (rel_has(rel, rel_n, "modulepreload")) return LINK_EXT_MODULEPRELOAD;
    /* Named residual. Not covered: `rel="alternate stylesheet"` (§4.6.8.1), which is not fetched. Next diff
       builds: the sheet's alternate flag and CSSOM §6.2's preferred style sheet set, which leaves such a sheet
       disabled; without them it would be built enabled. Absence shows as: the sheet missing from
       `document.styleSheets`. */
    if (rel_has(rel, rel_n, "stylesheet") && !rel_has(rel, rel_n, "alternate"))
        return LINK_EXT_STYLESHEET;
    for (i = 0; i < sizeof(LINK_EXT_KEYWORDS) / sizeof(LINK_EXT_KEYWORDS[0]); i++)
        if (rel_has(rel, rel_n, LINK_EXT_KEYWORDS[i])) return LINK_EXT_UNBUILT;
    return LINK_EXT_NONE;
}

static LinkExternalType link_external_type_of(lxb_dom_element_t *el)
{
    size_t rel_n = 0;
    const char *rel = link_attr(el, "rel", &rel_n);

    return link_rel_external_type(rel, rel_n);
}

/* Whether this file has the link type's steps. §4.2.4 allows a keyword among `rel`'s supported tokens only if
   it does. */
static bool link_type_processed(LinkExternalType t)
{
    return t == LINK_EXT_PRELOAD || t == LINK_EXT_MODULEPRELOAD || t == LINK_EXT_STYLESHEET;
}

bool html_link_rel_supported(const char *token, size_t len)
{
    DCHECK(token != NULL,
           "HTML §4.2.4 \"The link element\"'s supported-token question was asked with no keyword — the "
           "caller resolves the candidate string before asking, so a null here is a caller that asked "
           "without one");
    return link_type_processed(link_rel_external_type(token, len));
}

/* Whether the element's link type is one whose appropriate times to fetch this file serves. The triggers and
   the inventory's cursor must ask the same question. */
static bool link_times_registered(lxb_dom_element_t *el)
{
    return link_type_processed(link_external_type_of(el));
}

/* A link's processing state, a record in a slot on its wrapper, so a flow's writes to it are captured in its
   delta. Owned.

   `obtained` answers §4.6.8.20's two conditional times: a change of `type` or `media` fetches a link that was
   not obtained because of it. The reason is not kept, because a link that was not obtained for another reason
   is refused for it again. */
static JSValue link_state(JSContext *ctx, JSValueConst el)
{
    JSValue st;

    DCHECK(g_ready, "a link element's processing state was reached before html_link_declare interned its key — "
                    "HTML §4.6.8.20 Link type \"preload\"'s conditional appropriate times are what read it");
    if (JS_GetOwnSlot(ctx, &st, el, g_atom_state) > 0) return st;

    st = idl_slots_new(ctx);
    CHECK(!JS_IsException(st),
          "HTML §4.6.8.20 Link type \"preload\": OOM building a link element's processing state");
    JS_SetPropertyStr(ctx, st, "obtained", JS_FALSE);
    /* §4.6.8.23's associated CSS style sheet, or null. */
    JS_SetPropertyStr(ctx, st, "sheet", JS_NULL);
    /* Whether the node document's parser created the element, which makes a stylesheet link implicitly
       potentially render-blocking.

       Named residual. Not covered: a link whose parse runs its insertion steps, as every load's does
       (html_link_inserted from node_parser_insertion_steps), which nothing marks; only html_link_connected_step
       does. Next diff builds: the parser's own call saying so, with the parse standing at the element. Absence
       shows as: `requestAnimationFrame` running before a `<link rel=stylesheet>` in the head has loaded. */
    JS_SetPropertyStr(ctx, st, "parserCreated", JS_FALSE);
    JS_DefinePropertyValue(ctx, (JSValue)el, g_atom_state, JS_DupValue(ctx, st),
                           JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    return st;
}

static bool link_obtained(JSContext *ctx, JSValueConst el)
{
    JSValue st = link_state(ctx, el);
    JSValue v = JS_GetPropertyStr(ctx, st, "obtained");
    bool b;

    DCHECK(JS_IsBool(v),
           "the state HTML §4.6.8.20 Link type \"preload\"'s \"previously not obtained\" times read answered "
           "`obtained` with something that is not a boolean — the field is written by this file and nothing else");
    b = JS_ToBool(ctx, v) != 0;
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, st);
    return b;
}

static void link_set_obtained(JSContext *ctx, JSValueConst el)
{
    JSValue st = link_state(ctx, el);

    JS_SetPropertyStr(ctx, st, "obtained", JS_TRUE);
    JS_FreeValue(ctx, st);
}

static bool link_parser_created(JSContext *ctx, JSValueConst el)
{
    JSValue st = link_state(ctx, el);
    JSValue v = JS_GetPropertyStr(ctx, st, "parserCreated");
    bool b;

    DCHECK(JS_IsBool(v), "a link element's parser-created field is not a boolean — this file is its only writer");
    b = JS_ToBool(ctx, v) != 0;
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, st);
    return b;
}

static void link_set_parser_created(JSContext *ctx, JSValueConst el)
{
    JSValue st = link_state(ctx, el);

    JS_SetPropertyStr(ctx, st, "parserCreated", JS_TRUE);
    JS_FreeValue(ctx, st);
}

/* The associated CSS style sheet, or JS_NULL. Owned. */
static JSValue link_sheet_of(JSContext *ctx, JSValueConst el)
{
    JSValue st = link_state(ctx, el);
    JSValue v = JS_GetPropertyStr(ctx, st, "sheet");

    JS_FreeValue(ctx, st);
    if (!css_style_sheet_is(v)) {
        DCHECK(JS_IsNull(v),
               "a link element's associated-CSS-style-sheet field held something that is not a CSS style "
               "sheet — §4.6.8.23's process steps are the only writer and they write a sheet or the null the "
               "record is created with, so anything else is a second writer rather than a value to interpret");
        JS_FreeValue(ctx, v);
        return JS_NULL;
    }
    return v;
}

static void link_set_sheet(JSContext *ctx, JSValueConst el, JSValue sheet)   /* takes ownership of `sheet` */
{
    JSValue st = link_state(ctx, el);

    JS_SetPropertyStr(ctx, st, "sheet", sheet);
    JS_FreeValue(ctx, st);
}

/* The task that fires `load` or `error` at a link. It is a task because the listeners are page code: fired in
   place, they would run before the statement after the one that inserted the link. */
#define LINK_TASK_STAGES(X) \
    X(LINKT_FIRE, "HTML §4.2.4 \"The link element\" — the queued task's fire of `load` or `error`")
enum { LINK_TASK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const link_task_steps[] = { LINK_TASK_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr   hdr;       /* first: the driver writes through it */
    uint8_t     fphase;    /* the dispatch's phase */
    uint8_t     started;
    JSValue     ev;        /* the event being dispatched (owned) */
    EventFireCb cb;        /* the dispatch's request */
} LinkTask;

static void link_task_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    LinkTask *s = stp;
    int k;

    /* A new state is zeroed, and a zeroed JSValue is not JS_UNDEFINED, so nothing is owned before the first step. */
    if (!s->started) return;
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static int link_task_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    LinkTask *s = stp;
    JSValueConst element = step_arg(&s->hdr, 0);
    JSValueConst name = step_arg(&s->hdr, 1);
    int r;

    STEP_DISPATCH(LINK_TASK_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(LINKT_FIRE);
        if (!s->started) {
            const char *type;
            int k;

            /* Every owned field is set before anything can fail or collect. */
            s->started = 1;
            s->fphase = 0;
            s->ev = JS_UNDEFINED;
            STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
            type = JS_ToCString(ctx, name);
            CHECK(type != NULL, "§4.6.8.20: OOM reading a queued link task's event name");
            s->ev = event_new(ctx, type, /*bubbles*/ false, /*cancelable*/ false);
            JS_FreeCString(ctx, type);
            if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        }
        r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), element, s->ev, JS_UNDEFINED, cb_result,
                                  NULL, out_cb, out_argc);
        if (r > 0) return r;   /* parked in a listener */
        JS_FreeValue(ctx, s->ev);
        s->ev = JS_UNDEFINED;
        if (r < 0) return JS_STEP_ABRUPT;
        return JS_STEP_DONE;
}

static const JSTrampStepDef link_task_def = {
    sizeof(LinkTask), link_task_step, NULL, 0,
    .visit = link_task_visit,
    .algorithm = "HTML §4.2.4 \"The link element\" — the task that fires a linked resource's `load` or "
                 "`error` (§4.6.8.20 Link type \"preload\"'s response steps, §4.6.8.12 Link type "
                 "\"modulepreload\"'s step 3 and step 14)",
    .steps = link_task_steps,
    .host_steps = 1   /* only ever a queued task's callee */
};

/* Queues the fire of `name` at a link. Only §4.6.8.12 step 3 names a task source. The other fires are not tasks
   in the standard, and state TASK_SOURCE_NOT_A_TASK. */
static void link_queue_fire(JSContext *ctx, JSValueConst el, const char *name, TaskSource src)
{
    JSValueConst argv[2];
    JSValue fn, nm;

    DCHECK(g_task_stepid >= 0,
           "a link element task was queued before html_link_declare registered its step machine — the task "
           "fires HTML §4.2.4 \"The link element\"'s `load` or `error` for whichever of this file's two types "
           "queued it, so a queue with no machine is a component whose events have nothing to run them");
    /* Made in the realm of the element's document: a function runs in the realm that made it. */
    fn = JS_NewCFunction2(ctx, NULL, "linkElementTask", 2, JS_CFUNC_step, g_task_stepid);
    CHECK(!JS_IsException(fn), "§4.6.8.20: the queued link task's callee could not be allocated");
    nm = JS_NewString(ctx, name);
    CHECK(!JS_IsException(nm), "§4.6.8.20: OOM allocating a queued link task's event name");
    argv[0] = el;
    argv[1] = nm;
    JS_EnqueueCallTask(ctx, fn, 2, argv, src);
    JS_FreeValue(ctx, fn);
    JS_FreeValue(ctx, nm);
}

/* §4.6.8.20's response steps: a network error, the host's null, fires `error`, and any response fires `load`, a
   404 included. The section notes that browsers do otherwise; what Chrome does has not been measured. */
static JSValue link_deliver(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                            int magic, JSValueConst *func_data)
{
    JSValueConst el = func_data[0];

    (void)this_val; (void)magic;
    DCHECK(argc >= 1, "a preload reply was delivered with no response — the host calls this with the reply "
                      "record or with null for a network error, and never with nothing");
    DCHECK(argc < 1 || JS_IsObject(argv[0]) || JS_IsNull(argv[0]),
           "a preload reply arrived as something other than the host's reply record — every host builds one "
           "with fetch_reply_new or parses the trusted zone's JSON into one, and a bare string here is a host "
           "still delivering only bytes");
    link_queue_fire(ctx, el, (argc >= 1 && JS_IsNull(argv[0])) ? "error" : "load",
                    TASK_SOURCE_NOT_A_TASK);
    return JS_UNDEFINED;
}

/* §4.6.8.20: the preload destinations. */
static const char *const PRELOAD_DESTINATIONS[] = { "fetch", "font", "image", "script", "style", "track" };

static bool is_preload_destination(const char *d)
{
    size_t i;
    if (!d) return false;
    for (i = 0; i < sizeof(PRELOAD_DESTINATIONS) / sizeof(PRELOAD_DESTINATIONS[0]); i++)
        if (!strcmp(d, PRELOAD_DESTINATIONS[i])) return true;
    return false;
}

static const char *preload_destination_of(lxb_dom_element_t *el)
{
    size_t as_n = 0;
    const char *as = link_attr(el, "as", &as_n);
    size_t i;

    if (!as) return NULL;
    for (i = 0; i < sizeof(PRELOAD_DESTINATIONS) / sizeof(PRELOAD_DESTINATIONS[0]); i++) {
        size_t n = strlen(PRELOAD_DESTINATIONS[i]);
        size_t k;
        if (n != as_n) continue;
        /* An enumerated attribute's keywords are ASCII case-insensitive. */
        for (k = 0; k < n; k++) {
            char c = as[k];
            if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
            if (c != PRELOAD_DESTINATIONS[i][k]) break;
        }
        if (k == n) return PRELOAD_DESTINATIONS[i];
    }
    return NULL;
}

/* Fetch §2.2.7 "Miscellaneous", translate a potential destination: `fetch` becomes the empty string. A preload
   destination and a request's destination are different vocabularies because of that one member. */
static const char *translate_potential_destination(const char *potential)
{
    DCHECK(potential != NULL,
           "Fetch §2.2.7 Miscellaneous' translate a potential destination was given nothing — its input is "
           "`fetch` or a destination which is not the empty string, and the absence of one is answered by the "
           "caller returning before it gets here");
    if (!strcmp(potential, "fetch"))
        return "";
    DCHECK(fetch_is_destination_type(potential),
           "Fetch §2.2.7 Miscellaneous asserts its input is a destination once `fetch` is handled, and this "
           "one is not in §2.2.5 Requests' enumeration — the value would land on a request's destination, "
           "where the pending join, CSP §6.8.1's effective directive and the chokepoint's CORB class each "
           "decide from it and none of the three can answer for a word the platform does not define");
    return potential;
}

/* §4.6.8.12: a module preload destination. */
static bool is_module_preload_destination(const char *d)
{
    if (!d) return false;
    if (!strcmp(d, "json") || !strcmp(d, "style") || !strcmp(d, "text")) return true;
    return fetch_is_script_like(d);
}

/* §4.2.4: the state of the `as` attribute, lowercased into `buf`, or NULL for no state. Its keywords are the
   preload and module preload destinations. A value too long for `buf` matches none of them. */
#define LINK_AS_MAX 32
static const char *link_as_state(lxb_dom_element_t *el, char *buf, size_t cap)
{
    size_t as_n = 0;
    const char *as = link_attr(el, "as", &as_n);
    size_t i;

    DCHECK(buf != NULL && cap >= LINK_AS_MAX,
           "HTML §4.2.4 \"The link element\"'s `as` state was asked for into a buffer shorter than the "
           "longest keyword of the union it answers over — an attribute value that does not fit is answered "
           "\"no state\", which is only the same answer while no keyword can reach that length");
    if (!as || as_n == 0 || as_n >= cap) return NULL;
    for (i = 0; i < as_n; i++) {
        char c = as[i];
        buf[i] = (c >= 'A' && c <= 'Z') ? (char)(c - 'A' + 'a') : c;
    }
    buf[as_n] = 0;
    if (is_preload_destination(buf) || is_module_preload_destination(buf)) return buf;
    return NULL;
}

/* §4.6.8.20: whether the link's `type` matches a preload destination, taken before translation, because step 2 asks
   whether it is `fetch`. Step 4's test that the type is supported is left out: step 5 only lists supported ones. */
static bool type_matches_preload_destination(lxb_dom_element_t *el, const char *destination)
{
    size_t type_n = 0;
    const char *type = link_attr(el, "type", &type_n);
    MimeType m;
    bool ok = false;

    DCHECK(is_preload_destination(destination),
           "§4.6.8.20's type-matches-a-preload-destination was given something that is not a PRELOAD "
           "destination — the six are `fetch`, `font`, `image`, `script`, `style` and `track`, and the caller "
           "that hands it Fetch §2.2.7 Miscellaneous' TRANSLATED destination instead makes step 2 unreachable "
           "and drops every `<link rel=preload as=fetch>` that states a type");
    if (!type || type_n == 0) return true;                          /* step 1 */
    if (!strcmp(destination, "fetch")) return true;                 /* step 2 */
    /* Step 3. */
    if (!mime_type_parse(&m, type, type_n)) { mime_type_free(&m); return false; }

    /* Step 5. */
    if (!strcmp(destination, "script"))     ok = mime_type_is_javascript(&m);
    else if (!strcmp(destination, "image")) ok = mime_type_is_image(&m);
    else if (!strcmp(destination, "font"))  ok = mime_type_is_font(&m);
    else if (!strcmp(destination, "style") || !strcmp(destination, "track")) {
        const char *want = !strcmp(destination, "style") ? "text/css" : "text/vtt";
        char *essence = mime_type_essence(&m);
        CHECK(essence, "§4.6.8.20: OOM reading a link `type` attribute's essence");
        ok = !strcmp(essence, want);
        free(essence);
    }
    mime_type_free(&m);
    return ok;                                                      /* step 6 */
}

/* §4.2.4.1 "Processing the media attribute": whether the link's `media` matches the environment. C cannot fork
   here, so this is the environment the flow is in. */
static bool link_media_matches(JSContext *ctx, lxb_dom_element_t *el)
{
    size_t media_n = 0;
    const char *media = link_attr(el, "media", &media_n);
    MediaQuerySet *set;
    char *text;
    bool m;

    if (!media) return true;   /* the default is `all` */
    text = lexbor_malloc(media_n + 1);
    CHECK(text, "HTML §4.2.4.1 \"Processing the media attribute\": OOM copying a link element's `media` value");
    memcpy(text, media, media_n);
    text[media_n] = 0;
    set = media_query_parse(text);
    free(text);
    DCHECK(set != NULL,
           "media_query_parse answered NULL for a link element's `media` attribute. MQ4 §3.1 makes an empty "
           "list match everything and an unparseable query `not all`, so every string this attribute can hold "
           "parses to a set — a NULL is the parser refusing input it defines an answer for");
    m = media_query_matches_now(ctx, set);
    media_query_free(set);
    return m;
}

/* §4.2.4.3 "Fetching and processing a resource from a link element", create a link request steps 2 and 3:
   `href` resolved against the document base URL. malloc'd, or NULL when it does not parse. */
static char *link_url_absolute(JSContext *ctx, const char *href, size_t href_n)
{
    UrlRecord base, rec;
    const char *base_url = document_base_url(ctx);
    bool have_base;
    char *abs_url = NULL;

    url_record_init(&base);
    have_base = base_url && url_parse(&base, base_url, strlen(base_url), NULL);
    url_record_init(&rec);
    if (url_parse(&rec, href, href_n, have_base ? &base : NULL))
        abs_url = url_serialize(&rec, /*exclude_fragment*/ false);
    url_record_free(&rec);
    url_record_free(&base);
    return abs_url;
}

/* Makes a link's request and parks it: what is common to the three link types. The caller states what its own
   steps decide, which is the destination, the parser metadata, the credentials mode, the mode and the steps for
   the response. `wrap` and `abs` stay the caller's.

   `deliver` receives the reply when `deliver_stepid` is negative, and otherwise only the network error of a
   request that is refused here. Both get the element, the request's URL and `deliver_extra` as their data. */
static void link_fetch_request(JSContext *ctx, lxb_dom_element_t *el, JSValueConst wrap, const char *abs,
                               const char *destination, CspParserMetadata parser_metadata,
                               FetchCredentialsMode credentials, FetchMode mode, JSCFunctionData *deliver,
                               int deliver_stepid, JSValueConst deliver_extra)
{
    char *upgraded;
    size_t integrity_n = 0;
    const char *integrity = link_attr(el, "integrity", &integrity_n);
    JSValue nonce_slot;
    const char *nonce;
    CspRequestMetadata metadata;

    DCHECK(abs != NULL && destination != NULL,
           "a link element's request reached Fetch §4.1 \"Main fetch\" step 7 with no address or no "
           "destination — both are computed by the type's own algorithm before it creates a request, and step "
           "7's CSP walk decides from the destination which directive governs the address");
    DCHECK(parser_metadata != CSP_PARSER_METADATA_UNPLACED,
           "a link element's request was created with no parser metadata stated — Fetch §2.2.5 \"Requests\" "
           "gives the field an initial empty string and each of this file's two types says which of the three "
           "values its own algorithm sets, so the unplaced zero here is a caller that stated nothing");
    DCHECK(credentials != FETCH_CREDENTIALS_UNPLACED,
           "a link element's request was created with no CREDENTIALS MODE stated — this file's two types "
           "reach it by two different algorithms (HTML §2.5.1 \"Terminology\"'s create a potential-CORS "
           "request for §4.2.4.3, HTML §2.5.4 \"CORS settings attributes\"' CORS settings attribute "
           "credentials mode for §4.6.8.12 step 7) and those two disagree about the No CORS state, so there "
           "is no value this function could supply that is right for both callers");

    /* Create a link request steps 6 and 7, and §4.6.8.12 steps 8 to 10. The nonce is the [[CryptographicNonce]]
       slot's and not the attribute's, which are different once the element is connected (§2.5.6 "Nonce
       attributes"). */
    nonce_slot = nonce_attribute_current(ctx, el);
    /* Named residual. Not covered: an unknown nonce, which CSP §6.7.2.3 compares with the policy's nonce
       sources. Next diff builds: a fork into the matching and the other arm, each with its domain narrowed.
       Absence shows as: the assert below for `link.nonce = <unknown>`. */
    DCHECK(!concolic_is(nonce_slot),
           "a `<link>` element's [[CryptographicNonce]] is an unknown external value, and CSP §6.7.2.3 "
           "step 3.1 compares it against this policy's nonce-source expressions for identity — which an "
           "unconstrained domain does not answer. Fork the request here into the matching and "
           "non-matching arms and let each carry the narrowed domain, the way an opaque operand forks "
           "every other predicate; a coerced example reports ONE arm's verdict as though it were both");
    nonce = JS_ToCString(ctx, nonce_slot);
    CHECK(nonce != NULL, "§4.2.4.3: OOM reading a link element's cryptographic nonce metadata");
    metadata = csp_request_metadata(nonce, strlen(nonce),
                                    /* No attribute is the empty string. §4.6.8.12 step 10 would look in the
                                       import map's integrity entries, and no import map is parsed. */
                                    integrity ? integrity : "", integrity_n,
                                    parser_metadata);

    /* Fetch §4.1 "Main fetch" steps 4, 6 and 7. They run in the engine because the policy is the document's.
       The destination selects the CSP directive (CSP §6.8.1), so `as=fetch` must be the empty string here,
       which connect-src governs. The upgraded address is this function's to free. */
    fetch_main_report_csp(ctx, abs, destination, metadata);
    upgraded = fetch_main_upgrade(ctx, abs, destination, /*initiator*/ NULL);
    if (upgraded) abs = upgraded;
    if (fetch_main_blocked(ctx, abs, destination, metadata, mode)) {
        /* A refused request is a network error, delivered in place. */
        JSValueConst data[3], none = JS_NULL;
        JSValue urlv = JS_NewString(ctx, abs);

        CHECK(!JS_IsException(urlv), "§4.2.4.3: OOM carrying a blocked link request's URL to its processing");
        free(upgraded);
        JS_FreeCString(ctx, nonce);
        JS_FreeValue(ctx, nonce_slot);
        data[0] = wrap;
        data[1] = urlv;
        data[2] = deliver_extra;
        JS_FreeValue(ctx, deliver(ctx, JS_UNDEFINED, 1, &none, 0, data));
        JS_FreeValue(ctx, urlv);
        return;
    }

    {
        JSValueConst data[3];
        JSValue d, urlv;
        FetchRequest req = {0};

        /* The URL goes with the request, because a stylesheet's location is the address that was asked for and
           `href` can have changed by the time the reply arrives. */
        urlv = JS_NewString(ctx, abs);
        CHECK(!JS_IsException(urlv), "§4.2.4.3: OOM carrying a link request's URL to its processResponse steps");
        data[0] = wrap;
        data[1] = urlv;
        data[2] = deliver_extra;   /* JS_UNDEFINED for a type with none */
        d = deliver_stepid >= 0 ? JS_NewStepClosure(ctx, deliver_stepid, 1, 3, data)
                                : JS_NewCFunctionData(ctx, deliver, 1, 0, 3, data);
        JS_FreeValue(ctx, urlv);
        CHECK(!JS_IsException(d), "§4.2.4.3: OOM allocating a link request's processResponse steps");
        req.method = "GET";
        req.url = abs;
        /* The zone reads from this whether the reply will run as code: a script-like destination has to be
           answered with JavaScript or from the same origin. */
        req.destination = destination;
        req.initiator_type = "link";
        req.headers = NULL;
        req.body = NULL;
        req.body_len = 0;
        req.metadata = metadata;
        req.credentials = credentials;
        req.mode = mode;
        req.referrer = "client";
        req.referrer_policy = referrer_policy_attribute_keyword(el);
        /* an unknown `href` was recorded by the caller and does not reach here */
        req.address = FETCH_ADDRESS_CONCRETE;
        /* Parked as a resource and not as a `fetch()`: the solver runs a JavaScript reply to a `fetch()` as a
           classic script, and a preloaded one is not run at all. */
        engine_pending_resource_url(ctx, d, &req);
        JS_FreeValue(ctx, d);
    }
    /* The request borrowed these, and the park has copied them. */
    free(upgraded);
    JS_FreeCString(ctx, nonce);
    JS_FreeValue(ctx, nonce_slot);
}

/* §4.6.8.20, fetch and process the linked resource. Step 1's source set is built where "to preload" step 2
   reads it, since nothing else does. */
static void link_preload(JSContext *ctx, lxb_dom_element_t *el)
{
    const char *preload_destination, *destination;
    size_t href_n = 0;
    const char *href;
    char *abs;
    JSValue wrap;

    /* Step 3. A missing or invalid `as` fetches nothing. */
    preload_destination = preload_destination_of(el);
    if (!preload_destination) return;
    /* Step 4. */
    destination = translate_potential_destination(preload_destination);

    /* "To preload" step 1, with the untranslated destination. */
    if (!type_matches_preload_destination(el, preload_destination)) return;

    /* §4.2.4.1: a link whose `media` does not match is not applied, and a preload has nothing but the fetch to
       apply. */
    if (!link_media_matches(ctx, el)) return;

    /* Step 1 and "to preload" step 2. The source set is never null here: a link with only an `href` has it as
       the one source. */
    if (strcmp(preload_destination, "image") == 0) {
        ImageSourceSet ss;
        int i;

        /* the image argument is null for a link */
        image_source_set_select(ctx, el, NULL, &ss);

        /* Every source is an address the page names, for some other environment, so each is recorded as an
           endpoint. Recording the selected one again below adds nothing. */
        for (i = 0; i < ss.n; i++) {
            char *cand;
            JSValue uv;

            DCHECK(ss.items[i].url != NULL && ss.items[i].url[0] != '\0',
                   "§4.8.4.3's source set handed §4.6.8.20's preload an image source with no URL — §4.8.4.3.10 "
                   "asserts a non-empty url for every candidate it appends and §4.8.4.3.8 appends a default "
                   "source only when it is not the empty string, so an empty one here is one of those two "
                   "disagreeing with its own assert");
            cand = link_url_absolute(ctx, ss.items[i].url, strlen(ss.items[i].url));
            if (!cand) continue;    /* it does not parse */
            uv = JS_NewString(ctx, cand);
            CHECK(!JS_IsException(uv), "§4.6.8.20: OOM naming an image candidate for the endpoint surface");
            endpoint_record(ctx, "GET", uv, NULL, 0, NULL, engine_prov_of_running_path(), engine_driven_of_running_path(), EPD_LINK_ELEMENT, FETCH_CREDENTIALS_UNPLACED);
            JS_FreeValue(ctx, uv);
            free(cand);
        }

        /* An attribute the selection depends on is unknown, so the source is too. Its shape is recorded and
           nothing is fetched. The link is not obtained, so a later change of `type` or `media` tries again. */
        if (ss.undecided) {
            if (!JS_IsUndefined(ss.undecided_url))
                endpoint_record(ctx, "GET", ss.undecided_url, NULL, 0, NULL, engine_prov_of_running_path(), engine_driven_of_running_path(), EPD_LINK_ELEMENT, FETCH_CREDENTIALS_UNPLACED);
            image_source_set_release(ctx, &ss);
            return;
        }

        /* No source: create a link request step 1 asserts that the address is not empty. */
        if (ss.selected < 0) { image_source_set_release(ctx, &ss); return; }

        /* Resolved before the release, because the source points into the set. */
        abs = link_url_absolute(ctx, ss.items[ss.selected].url, strlen(ss.items[ss.selected].url));
        image_source_set_release(ctx, &ss);
        if (!abs) return;
    } else {
        /* An unknown `href` is recorded as its shape and not fetched: there is no address. The link is not
           obtained. */
        {
            /* borrowed */
            JSValueConst t = dom_cow_attr_taint(el, "href");
            if (!JS_IsUndefined(t)) { endpoint_record(ctx, "GET", t, NULL, 0, NULL, engine_prov_of_running_path(), engine_driven_of_running_path(), EPD_LINK_ELEMENT, FETCH_CREDENTIALS_UNPLACED); return; }
        }

        /* §4.2.4: without an `href` the element defines no link. */
        href = link_attr(el, "href", &href_n);
        if (!href || href_n == 0) return;

        abs = link_url_absolute(ctx, href, href_n);
        if (!abs) return;
    }

    /* Obtained once the request exists, whatever a policy decides, so a later change of `type` does not repeat it. */
    wrap = node_wrap(ctx, lxb_dom_interface_node(el));
    CHECK(!JS_IsException(wrap), "§4.6.8.20: OOM reaching a link element's processing state");
    link_set_obtained(ctx, wrap);

    /* Recorded before the policy is asked: a request it refuses is still one the page makes. */
    {
        JSValue uv = JS_NewString(ctx, abs);
        CHECK(!JS_IsException(uv), "§4.6.8.20: OOM naming a preload for the endpoint surface");
        endpoint_record(ctx, "GET", uv, NULL, 0, NULL, engine_prov_of_running_path(), engine_driven_of_running_path(), EPD_LINK_ELEMENT, FETCH_CREDENTIALS_UNPLACED);
        JS_FreeValue(ctx, uv);
    }

    /* A potential-CORS request (§2.5.1 "Terminology"), so without `crossorigin` it carries credentials.
       §4.2.4.3 states no parser metadata. */
    link_fetch_request(ctx, el, wrap, abs, destination, CSP_PARSER_METADATA_EMPTY,
                       cors_potential_request_credentials(cors_settings_attribute_state(el)),
                       cors_potential_request_mode(cors_settings_attribute_state(el)), link_deliver, -1,
                       JS_UNDEFINED);
    JS_FreeValue(ctx, wrap);
    free(abs);
}


/* §4.6.8.12 step 14's onComplete, a reaction on the module map entry's promise: `magic` 1 is a module script,
   which fires `load`, and 0 is null, which fires `error`. */
static JSValue link_module_complete(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                    int magic, JSValueConst *func_data)
{
    JSValueConst el = func_data[0];
    lxb_dom_node_t *n = node_of(el);
    JSContext *realm = n ? document_realm_of(n) : NULL;

    (void)ctx; (void)this_val; (void)argc; (void)argv;
    DCHECK(realm != NULL, "a modulepreload's onComplete reached a link element with no document realm — the "
                          "reaction holds the element it was attached for");
    link_queue_fire(realm, el, magic ? "load" : "error",
                    TASK_SOURCE_NOT_A_TASK);
    return JS_UNDEFINED;
}

/* The reply of a modulepreload's fetch, or null for a network error, goes to the module map entry it was issued
   for (func_data[2]), which settles everything waiting on it. */
static JSValue link_module_deliver(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                   int magic, JSValueConst *func_data)
{
    (void)this_val; (void)magic;
    DCHECK(argc >= 1 && (JS_IsObject(argv[0]) || JS_IsNull(argv[0])),
           "a modulepreload reply arrived as something other than the host's reply record or a network error's "
           "null — every host builds one with fetch_reply_new or parses the trusted zone's JSON into one");
    module_map_settle(ctx, func_data[2], argv[0]);
    return JS_UNDEFINED;
}

/* §4.6.8.12, fetch and process the linked resource. The module goes into the document's module map, under the
   key an import of its URL reads, so one fetch serves both. Its dependencies are not fetched, which the
   standard leaves optional. */
static void link_modulepreload(JSContext *ctx, lxb_dom_element_t *el)
{
    char as_buf[LINK_AS_MAX];
    const char *state, *destination;
    size_t href_n = 0;
    const char *href;
    char *abs;
    JSValue wrap;

    /* Step 1. */
    href = link_attr(el, "href", &href_n);
    if (!href || href_n == 0) return;

    /* Step 2. A missing or invalid `as` is `script` here. */
    state = link_as_state(el, as_buf, sizeof as_buf);
    destination = state ? state : "script";

    /* Step 3. */
    if (!is_module_preload_destination(destination)) {
        wrap = node_wrap(ctx, lxb_dom_interface_node(el));
        CHECK(!JS_IsException(wrap), "§4.6.8.12: OOM reaching a link element to fire `error` at");
        link_queue_fire(ctx, wrap, "error", TASK_SOURCE_NETWORKING);
        JS_FreeValue(ctx, wrap);
        return;
    }

    /* §4.2.4.1. */
    if (!link_media_matches(ctx, el)) return;

    /* An unknown `href` is recorded as its shape and not fetched. */
    {
        /* borrowed */
        JSValueConst t = dom_cow_attr_taint(el, "href");
        if (!JS_IsUndefined(t)) { endpoint_record(ctx, "GET", t, NULL, 0, NULL, engine_prov_of_running_path(), engine_driven_of_running_path(), EPD_LINK_ELEMENT, FETCH_CREDENTIALS_UNPLACED); return; }
    }

    /* Steps 4 and 5. An address that does not parse fires nothing. */
    href = link_attr(el, "href", &href_n);
    if (!href || href_n == 0) return;
    abs = link_url_absolute(ctx, href, href_n);
    if (!abs) return;

    wrap = node_wrap(ctx, lxb_dom_interface_node(el));
    CHECK(!JS_IsException(wrap), "§4.6.8.12: OOM reaching a link element's processing state");

    /* `obtained` is not set: it is §4.6.8.20's, and a link whose `rel` later becomes preload would be refused
       by it. */

    /* Recorded before the policy is asked. */
    {
        JSValue uv = JS_NewString(ctx, abs);
        CHECK(!JS_IsException(uv), "§4.6.8.12: OOM naming a modulepreload for the endpoint surface");
        endpoint_record(ctx, "GET", uv, NULL, 0, NULL, engine_prov_of_running_path(), engine_driven_of_running_path(), EPD_LINK_ELEMENT, FETCH_CREDENTIALS_UNPLACED);
        JS_FreeValue(ctx, uv);
    }

    /* Steps 6 to 14. The credentials mode is §2.5.4 "CORS settings attributes"'s, which is same-origin without
       a `crossorigin`, and the mode is always cors. Step 12's fetch priority has no field on the request. The
       promise's reactions are attached before the fetch is issued, because a refused one settles the entry at
       once. Only a new entry is fetched. */
    {
        JSValue promise, fetch, on[2], derived;
        ModuleMapAsk ask = module_map_ask(ctx, abs, MODULE_TYPE_JAVASCRIPT_OR_WASM, &promise, &fetch);

        on[0] = JS_NewCFunctionData(ctx, link_module_complete, 1, 1, 1, (JSValueConst *)&wrap);
        on[1] = JS_NewCFunctionData(ctx, link_module_complete, 1, 0, 1, (JSValueConst *)&wrap);
        CHECK(!JS_IsException(on[0]) && !JS_IsException(on[1]),
              "§4.6.8.12: OOM minting a modulepreload's step 14 onComplete");
        derived = JS_PerformPromiseThen(ctx, promise, on[0], on[1]);
        CHECK(!JS_IsException(derived), "§4.6.8.12: OOM attaching a modulepreload's step 14 onComplete");
        if (ask == MODULE_MAP_FETCH)
            link_fetch_request(ctx, el, wrap, abs, destination, CSP_PARSER_METADATA_NOT_PARSER_INSERTED,
                               cors_settings_attribute_credentials(cors_settings_attribute_state(el)),
                               FETCH_MODE_CORS, link_module_deliver, -1, fetch);
        JS_FreeValue(ctx, derived);
        JS_FreeValue(ctx, on[0]);
        JS_FreeValue(ctx, on[1]);
        JS_FreeValue(ctx, promise);
        JS_FreeValue(ctx, fetch);
    }
    JS_FreeValue(ctx, wrap);
    free(abs);
}

/* CSS Syntax 3 §3.2 "The input byte stream": the encoding an encoding declaration in the first 1024 bytes
   names, or -1. It is a pattern of bytes and not an at-rule: other spacing or quotes do not match. */
static int link_css_encoding_declaration(const uint8_t *p, size_t n)
{
    static const char PRE[] = "@charset \"";
    const size_t pre = sizeof PRE - 1;
    size_t i, lim = n < 1024 ? n : 1024;
    int enc;

    if (lim < pre) return -1;
    if (memcmp(p, PRE, pre) != 0) return -1;
    for (i = pre; i < lim; i++) {
        if (p[i] == 0x22) break;      /* the closing quote */
        if (p[i] > 0x7F) return -1;   /* outside both ranges */
    }
    /* The quote and the semicolon are part of the pattern, so they too are within the 1024 bytes. */
    if (i + 1 >= lim || p[i] != 0x22 || p[i + 1] != 0x3B) return -1;
    enc = encoding_lookup((const char *)p + pre, i - pre);
    if (enc < 0) return -1;
    /* A declaration that could be read as ASCII is not in UTF-16. */
    if (enc == encoding_lookup("utf-16be", 8) || enc == encoding_lookup("utf-16le", 8))
        return encoding_utf8();
    return enc;
}

/* CSS Syntax 3 §3.2, determine the fallback encoding, with §4.6.8.23's environment encoding. It is not a
   document's encoding sniffing (core/loader/document_load_decode.h), which has other steps. `mt` is the reply's
   MIME type, or NULL. */
static int link_css_fallback_encoding(const MimeType *mt, lxb_dom_element_t *el, lxb_dom_document_t *doc,
                                      const uint8_t *body, size_t body_n)
{
    size_t cs_n = 0;
    const char *cs;
    int enc;

    /* Step 1. */
    enc = mime_type_legacy_extract_encoding(mt, -1);
    if (enc >= 0) return enc;
    /* Step 2. */
    enc = link_css_encoding_declaration(body, body_n);
    if (enc >= 0) return enc;
    /* Step 3, the environment encoding: the `charset` attribute's, then the document's. */
    cs = link_attr(el, "charset", &cs_n);
    if (cs && cs_n != 0) {
        enc = encoding_lookup(cs, cs_n);
        if (enc >= 0) return enc;
    }
    /* The element's document and not the running realm's. */
    return document_encoding_of(doc);
}

/* §4.6.8.23, process this type of linked resource, steps 2 and 3. False when step 2 returns: the link is a
   stylesheet no more. Step 2's other condition, that the resource is due to be fetched again, is not asked,
   because this file fetches as soon as one is due. The old sheet is removed even when the new one fails. */
static bool link_stylesheet_steps_2_3(JSContext *realm, JSValueConst el, lxb_dom_element_t *elem)
{
    JSValue had;

    if (link_external_type_of(elem) != LINK_EXT_STYLESHEET) return false;
    had = link_sheet_of(realm, el);
    if (!JS_IsNull(had)) {
        css_style_sheet_remove(realm, had);
        link_set_sheet(realm, el, JS_NULL);
    }
    JS_FreeValue(realm, had);
    return true;
}

/* §4.2.4: a stylesheet link delays its document's load event until it is processed. `token` is what
   link_stylesheet raised. */
static void link_stylesheet_delay_end(JSContext *ctx, JSValueConst token)
{
    if (!JS_IsNull(token)) document_load_event_delay_lower(ctx, JS_DupValue(ctx, token));
}

static void link_stylesheet_failed(JSContext *ctx, JSValueConst el, lxb_dom_element_t *elem)
{
    link_queue_fire(ctx, el, "error", TASK_SOURCE_NOT_A_TASK);   /* step 5 */
    render_blocking_unblock(elem);
}

/* The element of a stylesheet's delivery, and in `*prealm` the realm of its document. */
static lxb_dom_element_t *link_stylesheet_element(JSValueConst el, JSContext **prealm)
{
    lxb_dom_node_t *n = node_of(el);

    DCHECK(n != NULL,
           "§4.6.8.23's process steps were reached with no element — the wrapper is held by the park's own "
           "completion steps, so a value that is not a node is a delivery to the wrong record");
    *prealm = document_realm_of(n);
    DCHECK(*prealm != NULL,
           "§4.6.8.23's process steps reached a link element in a document no realm was installed for — the "
           "sheet is a runtime-lifetime object whose every member answers from the realm it was minted in, so "
           "there is no realm this could fall back to that would not be the wrong one for ever");
    return lxb_dom_interface_element(n);
}

/* A request that was refused before it was sent, which is a network error. */
static JSValue link_stylesheet_refused(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                       int magic, JSValueConst *func_data)
{
    JSContext *realm;
    lxb_dom_element_t *elem = link_stylesheet_element(func_data[0], &realm);

    (void)this_val; (void)magic;
    DCHECK(argc >= 1 && JS_IsNull(argv[0]),
           "a refused stylesheet request was delivered something other than the network error — "
           "link_fetch_request calls this with the host's null and nothing else");
    if (link_stylesheet_steps_2_3(realm, func_data[0], elem)) link_stylesheet_failed(ctx, func_data[0], elem);
    link_stylesheet_delay_end(ctx, func_data[2]);
    return JS_UNDEFINED;
}

/* §4.6.8.23, process this type of linked resource, over a reply. A step machine, because the text is the page's
   and its rules are built a rest unit at a time (core/css/css_sheet_build.h).

   The URL came with the request. `rel`, `media` and `title` are read from the element now, as the section says,
   and the sheet is made in the realm of the element's document, which its members answer from. */

/* Named residual. Not covered: the quirk that a same-origin sheet of a document in quirks mode is text/css
   whatever its type. Next diff builds: that test in step 1, from document_quirks_mode and the two origins.
   Absence shows as: a same-origin sheet served as text/plain firing `error` in a quirks mode page. */

/* Named residual. Not covered: five of §4.6.8.23's appropriate times, a change of `disabled`, `crossorigin` or
   `type` (in two cases) and the alternate style sheet's. Next diff builds: a table of times for each link type
   in html_link_attr_changed, and a record of the obtained resource's type. Absence shows as: `link.disabled =
   false` leaving the page unstyled. */

/* Named residual. Not covered: the script-blocking style sheet set, in step 2, step 6 and fetch setup step 2,
   and a parser's wait for it before running a script. Next diff builds: that set on the Document, asked before
   a parser's script runs. Absence shows as: an inline script after a `<link rel=stylesheet>` reading the
   computed styles from before it. */
#define LINK_SHEET_STAGES(X) \
    X(LSP_RESPONSE, "HTML §4.6.8.23 Link type \"stylesheet\"'s process the linked resource steps 1-4 (success, " \
                    "the styling test, the old sheet removed, the new one created and its text decoded)") \
    X(LSP_RULES,    "HTML §4.6.8.23 step 4's CSS rules cell: CSS Syntax 3 §5.4.3 parse a stylesheet over the " \
                    "text, and its rules built as CSSOM §6.4 rule objects") \
    X(LSP_LOAD,     "HTML §4.6.8.23 steps 4 and 7 (the sheet associated with el, `load` fired, rendering " \
                    "unblocked)")
enum { LINK_SHEET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const link_sheet_steps[] = { LINK_SHEET_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr     hdr;      /* first: the driver writes through it */
    uint8_t       started;
    JSValue       sheet;    /* step 4's sheet (owned) */
    CssSheetBuild build;    /* its rules */
} LinkSheet;

static void link_sheet_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    LinkSheet *s = stp;

    /* A new state is zeroed, and a zeroed JSValue is not JS_UNDEFINED, so nothing is owned before the first step. */
    if (!s->started) return;
    v->val(ctx, &s->sheet);
    css_sheet_build_visit(ctx, &s->build, v);
}

static int link_sheet_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    LinkSheet *s = stp;
    JSValueConst el = JS_StepClosureData(&s->hdr, 0);
    JSValueConst location = JS_StepClosureData(&s->hdr, 1);
    JSValueConst reply = step_arg(&s->hdr, 0);
    JSContext *realm;
    lxb_dom_element_t *elem = link_stylesheet_element(el, &realm);

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    STEP_DISPATCH(LINK_SHEET_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(LSP_RESPONSE);
    {
        bool success = false;
        MimeType mt;
        bool have_mime = false;
        JSValue body = JS_UNDEFINED;
        const uint8_t *bytes = NULL;
        size_t bytes_n = 0;

        s->started = 1;
        s->sheet = JS_UNDEFINED;
        s->build = (CssSheetBuild){ .chain = JS_UNDEFINED };
        DCHECK(s->hdr.argc >= 1, "a stylesheet reply was delivered with no response — the host calls this with "
                                 "the reply record or with null for a network error, and never with nothing");
        DCHECK(JS_IsObject(reply) || JS_IsNull(reply),
               "a stylesheet reply arrived as something other than the host's reply record — every host builds "
               "one with fetch_reply_new or parses the trusted zone's JSON into one, and a bare string here is a "
               "host still delivering only bytes");
        DCHECK(JS_IsString(location),
               "§4.6.8.23's process steps were reached with no request URL — `location` is captured at the "
               "request by link_fetch_request and carried in the closure's data, so an absent one is a park "
               "whose completion steps were built somewhere else");
        /* §4.2.4.3's processResponseConsumeBody: a network error or a status that is not ok is no success. */
        if (!JS_IsNull(reply)) {
            success = script_fetch_status_ok(fetch_reply_status(ctx, reply));
            {
                HeaderList hl = { 0 };
                char *content_type;

                fetch_reply_header_list(ctx, reply, &hl);
                content_type = header_list_get(&hl, "content-type");
                have_mime = mime_type_extract(&mt, content_type);
                free(content_type);
                header_list_free(&hl);
            }
            /* Step 1, on the essence, so `text/css; charset=utf-8` passes. No Content-Type is no text/css. */
            if (success) {
                char *essence = have_mime ? mime_type_essence(&mt) : NULL;

                success = essence != NULL && strcmp(essence, "text/css") == 0;
                free(essence);
            }
            body = fetch_reply_body(ctx, reply);
            bytes = fetch_body_bytes(ctx, body, &bytes_n);
        }
        if (!link_stylesheet_steps_2_3(realm, el, elem)) {
            if (have_mime) mime_type_free(&mt);
            JS_FreeValue(ctx, body);
            link_stylesheet_delay_end(ctx, JS_StepClosureData(&s->hdr, 2));
            return JS_STEP_DONE;
        }
        if (!success) {
            if (have_mime) mime_type_free(&mt);
            JS_FreeValue(ctx, body);
            link_stylesheet_failed(ctx, el, elem);
            link_stylesheet_delay_end(ctx, JS_StepClosureData(&s->hdr, 2));
            return JS_STEP_DONE;
        }
        /* Step 4. */
        {
            size_t mlen = 0;
            const lxb_char_t *mv = lxb_dom_element_get_attribute(elem, (const lxb_char_t *)"media", 5, &mlen);
            char *media = NULL;

            /* No `media` attribute is NULL, which applies to every medium. `title` is not passed: the sheet
               reads it from its owner node. */
            if (mv) {
                media = lexbor_malloc(mlen + 1);
                CHECK(media != NULL, "§4.6.8.23: OOM reading a <link> element's media attribute");
                memcpy(media, mv, mlen);
                media[mlen] = '\0';
            }
            s->sheet = css_style_sheet_create(realm, el, JS_NULL, JS_NULL, location, media);
            free(media);
            CHECK(!JS_IsException(s->sheet), "§4.6.8.23: OOM creating a <link> element's CSS style sheet");
        }
        /* The section leaves the CSS rules uninitialized (its issue 2997); they are the rules of the body. A
           byte order mark takes precedence over the fallback encoding, so the decoder is given all the bytes. */
        {
            int fallback = link_css_fallback_encoding(have_mime ? &mt : NULL, elem, lxb_dom_interface_node(elem)->owner_document,
                                                      bytes, bytes_n);
            char *text, *held;
            size_t text_n = 0;

            DCHECK(fallback >= 0,
                   "CSS Syntax 3 §3.2's determine the fallback encoding answered no encoding at all — its "
                   "last step is \"Otherwise, return utf-8\" and the step before it is a document's character "
                   "encoding, which DOM §4.5 gives every document, so the algorithm cannot fail and a "
                   "negative here is a step that returned a failure sentinel as an answer");
            text = encoding_decode((const char *)bytes, bytes_n, fallback, &text_n);
            CHECK(text != NULL, "§4.6.8.23: OOM decoding a <link> element's stylesheet");
            held = js_malloc(ctx, text_n + 1);
            CHECK(held != NULL, "§4.6.8.23: OOM holding a <link> element's stylesheet text");
            memcpy(held, text, text_n);
            held[text_n] = '\0';
            free(text);
            css_sheet_build_init(&s->build, held, text_n);
        }
        if (have_mime) mime_type_free(&mt);
        JS_FreeValue(ctx, body);
        s->hdr.stage = LSP_RULES;
        return JS_STEP_YIELD;
    }

    STEP_ARM(LSP_RULES);
    if (css_sheet_build_step(realm, &s->build, s->sheet)) return JS_STEP_YIELD;
    s->hdr.stage = LSP_LOAD;

    STEP_ARM(LSP_LOAD);
    link_set_sheet(realm, el, s->sheet);   /* takes ownership of the sheet */
    s->sheet = JS_UNDEFINED;
    link_queue_fire(ctx, el, "load", TASK_SOURCE_NOT_A_TASK);
    render_blocking_unblock(elem);   /* step 7 */
    link_stylesheet_delay_end(ctx, JS_StepClosureData(&s->hdr, 2));
    return JS_STEP_DONE;
}

static const JSTrampStepDef link_sheet_def = {
    sizeof(LinkSheet), link_sheet_step, NULL, 0,
    .visit = link_sheet_visit,
    .algorithm = "HTML §4.6.8.23 Link type \"stylesheet\"'s process the linked resource",
    .steps = link_sheet_steps
};

/* §4.6.8.23, fetch and process the linked resource, which is §4.2.4.3's default. `media` does not decide the
   fetch, only whether the sheet applies, which the cascade asks (css_style_sheet_media_matches). `obtained` is
   not set, as in link_modulepreload. `by_parser` is true when the parser stands at the element. */
static void link_stylesheet(JSContext *ctx, lxb_dom_element_t *el, bool by_parser)
{
    size_t href_n = 0;
    const char *href;
    char *abs;
    JSValue wrap;

    /* §4.2.4: without an `href` the element defines no link. */
    href = link_attr(el, "href", &href_n);
    if (!href || href_n == 0) return;

    /* Linked resource fetch setup step 1: a boolean attribute, so any value sets it. */
    {
        size_t d_n = 0;

        if (link_attr(el, "disabled", &d_n) != NULL) return;
    }

    /* An unknown `href` is recorded as its shape and not fetched. */
    {
        /* borrowed */
        JSValueConst t = dom_cow_attr_taint(el, "href");
        if (!JS_IsUndefined(t)) { endpoint_record(ctx, "GET", t, NULL, 0, NULL, engine_prov_of_running_path(), engine_driven_of_running_path(), EPD_LINK_ELEMENT, FETCH_CREDENTIALS_UNPLACED); return; }
    }

    abs = link_url_absolute(ctx, href, href_n);
    if (!abs) return;

    wrap = node_wrap(ctx, lxb_dom_interface_node(el));
    CHECK(!JS_IsException(wrap), "§4.6.8.23: OOM reaching a link element's processing state");

    /* Recorded before the policy is asked. */
    {
        JSValue uv = JS_NewString(ctx, abs);
        CHECK(!JS_IsException(uv), "§4.6.8.23: OOM naming a stylesheet for the endpoint surface");
        endpoint_record(ctx, "GET", uv, NULL, 0, NULL, engine_prov_of_running_path(), engine_driven_of_running_path(), EPD_LINK_ELEMENT, FETCH_CREDENTIALS_UNPLACED);
        JS_FreeValue(ctx, uv);
    }

    /* Linked resource fetch setup step 3. */
    if (link_parser_created(ctx, wrap) && link_media_matches(ctx, el))
        render_blocking_block(el, by_parser ? lxb_dom_interface_node(el) : NULL);
    {
        /* Carried to the process steps, which lower it. */
        JSValue delay = document_load_event_delay_raise(ctx, lxb_dom_interface_node(el));

        link_fetch_request(ctx, el, wrap, abs, "style", CSP_PARSER_METADATA_EMPTY,
                           cors_potential_request_credentials(cors_settings_attribute_state(el)),
                           cors_potential_request_mode(cors_settings_attribute_state(el)),
                           link_stylesheet_refused, g_sheet_stepid, delay);
        JS_FreeValue(ctx, delay);
    }
    JS_FreeValue(ctx, wrap);
    free(abs);
}

/* Runs the steps of the element's link type. The triggers have asked link_times_registered. */
static void link_fetch_and_process(JSContext *ctx, lxb_dom_element_t *el, bool by_parser)
{
    LinkExternalType t = link_external_type_of(el);

    switch (t) {
    case LINK_EXT_PRELOAD:
        link_preload(ctx, el);
        return;
    case LINK_EXT_MODULEPRELOAD:
        link_modulepreload(ctx, el);
        return;
    case LINK_EXT_STYLESHEET:
        link_stylesheet(ctx, el, by_parser);
        return;
    case LINK_EXT_UNBUILT:
        DFAIL("§4.2.4.3's fetch and process the linked resource was entered for an external resource link "
              "whose own steps this engine has no component for — every such type defines its own algorithm "
              "and its own appropriate times, so this line is reachable only if a trigger below was registered "
              "for a type whose steps were not. Build the type's component and dispatch it above. THE "
              "`stylesheet` EXAMPLE THIS NAMED IS BUILT — §4.6.8.23 is the arm directly above, and what it "
              "needed was not a CSS style sheet (core/css/css_style_sheet.c has had one all along, for "
              "`<style>`) but a FETCH, a CSS Syntax 3 §3.2 decode and a cascade that honours the sheet's "
              "media. What remains unbuilt behind this line is `alternate stylesheet`, whose sheet §4.6.8.23 "
              "gives a SET alternate flag that core/css/css_style_sheet.h records as having no reader, and "
              "the four types LINK_EXT_KEYWORDS names beside them");
        return;
    case LINK_EXT_NONE:
        DFAIL("§4.2.4.3's fetch and process the linked resource was entered for a link element whose `rel` "
              "creates no external resource link — the algorithm is defined only over external resource links, "
              "so the triggers below must ask before they call and one of them did not");
        return;
    }
    DFAIL("HTML §4.2.4 \"The link element\"'s link-category classifier answered with a state this dispatch has "
          "no arm for");
}

/* Runs the element's link if it is connected and is of a type this file serves: every appropriate time is of a
   connected element. `by_parser` is true when the parser stands at the element. */
static void link_trigger(JSContext *ctx, lxb_dom_element_t *el, bool by_parser)
{
    if (!link_is_node(lxb_dom_interface_node(el))) return;
    if (!node_is_connected(lxb_dom_interface_node(el))) return;
    if (!link_times_registered(el)) return;
    /* The steps end in a fetch, and a fetch parks on the running flow. No task is queued to reach one: §4.2.4.3
       has none, and it would reorder the request. */
    DCHECK(flow_running() != NULL,
           "§4.2.4.3's fetch and process the linked resource was entered with no running flow — it ends in a "
           "fetch, and a fetch parks on the FLOW's own pending register, so a caller with none has nowhere to "
           "be owed a reply. Every one of §4.6.8.20's appropriate times reaches this from a flow: the mutation "
           "entries are script or a job, and the parser's own elements are served by html_link_connected_step, "
           "which the scheduler asks INSIDE a flow. A fourth entry has been added without one");
    link_fetch_and_process(ctx, el, by_parser);
}

void html_link_inserted(JSContext *ctx, lxb_dom_element_t *el)
{
    /* "When the external resource link's link element becomes browsing-context connected." */
    link_trigger(ctx, el, false);
}

void html_link_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local)
{
    /* An attribute in a namespace is another attribute. */
    if (ns && *ns) return;
    DCHECK(local != NULL, "§4.6.8.20 was asked about an attribute change with no attribute name");
    if (!link_is_node(lxb_dom_interface_node(el))) return;

    /* The link is created, or its address changed: times of all three types. */
    if (!strcmp(local, "rel") || !strcmp(local, "href")) {
        link_trigger(ctx, el, false);
        return;
    }

    /* The rest are §4.6.8.20's. A modulepreload is not fetched again for a changed attribute, and stylesheet's
       own times are the residual at link_sheet_step. */
    if (link_external_type_of(el) != LINK_EXT_PRELOAD) return;

    if (!strcmp(local, "as")) {
        link_trigger(ctx, el, false);
        return;
    }
    /* Only for a link that has not been obtained (link_state). */
    if (!strcmp(local, "type") || !strcmp(local, "media")) {
        JSValue wrap;
        bool done;

        if (!node_is_connected(lxb_dom_interface_node(el))) return;
        wrap = node_wrap(ctx, lxb_dom_interface_node(el));
        CHECK(!JS_IsException(wrap), "§4.6.8.20: OOM reaching a link element's processing state");
        done = link_obtained(ctx, wrap);
        JS_FreeValue(ctx, wrap);
        if (done) return;
        link_trigger(ctx, el, false);
    }
}

/* An integer field of the inventory's records. This file writes every field when it creates the record. */
static int link_rec_int(JSContext *ctx, JSValueConst rec, const char *field)
{
    JSValue v = JS_GetPropertyStr(ctx, rec, field);
    int32_t i = 0;

    DCHECK(JS_IsNumber(v),
           "the parsed-document record serving HTML §4.6.8.20 Link type \"preload\"'s browsing-context-connected "
           "time answered a counter with something that is not a number — every field of this record is written "
           "by this file at the one site that creates it, so a non-number here is a read of a field that was "
           "never written rather than a value to interpret");
    JS_ToInt32(ctx, &i, v);
    JS_FreeValue(ctx, v);
    return (int)i;
}

static void link_rec_set_int(JSContext *ctx, JSValueConst rec, const char *field, int v)
{
    JS_SetPropertyStr(ctx, (JSValue)rec, field, JS_NewInt32(ctx, v));
}

/* The `want`th connected link of a served type, in shadow-including tree order, or NULL. The index stays valid
   between calls: the scheduler serves these before the flow runs any program of the document. */
static lxb_dom_element_t *link_parsed_nth(JSContext *ctx, lxb_dom_node_t *root, int want)
{
    lxb_dom_node_t *n;
    int i = 0;

    for (n = root; n; n = shadow_root_next_in_shadow_including(ctx, n, root)) {
        if (!link_is_node(n)) continue;
        if (!node_is_connected(n)) continue;
        if (!link_times_registered(lxb_dom_interface_element(n))) continue;
        if (i++ == want) return lxb_dom_interface_element(n);
    }
    return NULL;
}

/* Its contract is in html_link.h. It records the document and fetches nothing, because it runs where no flow
   does. A document with no such link is not recorded. */
void html_link_parsed(JSContext *ctx, lxb_dom_node_t *root)
{
    JSValue rec;
    int n;

    DCHECK(root != NULL,
           "HTML §4.6.8.20 Link type \"preload\"'s parsed-tree walk was given no tree to walk");
    DCHECK(g_ready,
           "a parsed tree reached HTML §4.6.8.20 Link type \"preload\"'s inventory before html_link_declare ran");
    if (!link_parsed_nth(ctx, root, 0)) return;
    rec = idl_slots_new(ctx);
    CHECK(!JS_IsException(rec),
          "HTML §4.6.8.20 Link type \"preload\": OOM recording a parsed document's link elements");
    /* The Document and not its node pointer. The reference is dropped once the document is served. */
    DCHECK(JS_IsObject(document_object(ctx)),
           "HTML §4.6.8.20 Link type \"preload\"'s parsed-tree walk ran in a realm with no Document object — "
           "the walk is reached from the install that BUILDS one, so an entry filed here without it would name "
           "no document at the service and every one of that document's preloads would be a request nothing "
           "could issue");
    JS_SetPropertyStr(ctx, rec, "doc", JS_DupValue(ctx, document_object(ctx)));
    link_rec_set_int(ctx, rec, "served", 0);
    n = link_rec_int(ctx, g_parsed, "n");
    JS_DefinePropertyValueUint32(ctx, g_parsed, (uint32_t)n, rec, JS_PROP_C_W_E);
    link_rec_set_int(ctx, g_parsed, "n", n + 1);
}

/* Its contract is in html_link.h. A served entry's `served` is -1. */
int html_link_connected_due(JSContext *ctx)
{
    int i, n;

    if (!g_ready) return 0;
    n = link_rec_int(ctx, g_parsed, "n");
    for (i = link_rec_int(ctx, g_parsed, "i"); i < n; i++) {
        JSValue rec = JS_GetPropertyUint32(ctx, g_parsed, (uint32_t)i);
        int served;

        DCHECK(JS_IsObject(rec),
               "HTML §4.6.8.20 Link type \"preload\"'s parsed-document list holds no entry at an index below "
               "its own length — the entry and the length are written together at the one site that appends, "
               "so a hole here is a list whose count outran what a flow can see of it");
        served = link_rec_int(ctx, rec, "served");
        JS_FreeValue(ctx, rec);
        if (served >= 0) return 1;
    }
    return 0;
}

/* Its contract is in html_link.h. One element per call, so a document with many links does not hold the thread.
   The cursors are JS properties, so each flow serves the list once for itself. The steps run in the realm of
   the entry's document, whose base URL, policy and media environment they read. */
void html_link_connected_step(JSContext *ctx)
{
    int i, n, served;
    JSValue rec, docv;
    lxb_dom_node_t *root;
    JSContext *dctx;
    lxb_dom_element_t *el;

    DCHECK(html_link_connected_due(ctx),
           "§4.6.8.20's connected time was performed with no parsed document owing it — the scheduler asks "
           "html_link_connected_due and performs only on its yes");
    n = link_rec_int(ctx, g_parsed, "n");
    /* Entries below the cursor have been served. */
    for (i = link_rec_int(ctx, g_parsed, "i");; i++) {
        DCHECK(i < n, "the parsed-document list's due read found an owed entry this walk did not");
        rec = JS_GetPropertyUint32(ctx, g_parsed, (uint32_t)i);
        served = link_rec_int(ctx, rec, "served");
        if (served >= 0) break;
        JS_FreeValue(ctx, rec);
        link_rec_set_int(ctx, g_parsed, "i", i + 1);
    }
    docv = JS_GetPropertyStr(ctx, rec, "doc");
    root = node_of(docv);
    DCHECK(root != NULL,
           "HTML §4.6.8.20 Link type \"preload\"'s parsed-document list holds an entry whose `doc` is "
           "not a node — it is written from that Document's own object and from nowhere else, and it "
           "is cleared only together with the `served` sentinel that stops this arm being reached");
    dctx = document_realm_of(root);
    /* html_link_document_destroyed drops the entry of a destroyed Document. */
    DCHECK(dctx != NULL,
           "the parsed-document list owes a document with no realm — §7.5.10 step 5 drops a destroyed "
           "Document's entry in the destroying timeline (html_link_document_destroyed), so this realm "
           "went away by a route that is not that destruction");
    el = link_parsed_nth(dctx, root, served);
    /* The entry is done when no link follows this one. The page may have removed links since, so there may be
       none now. */
    if (el && link_parsed_nth(dctx, root, served + 1)) {
        link_rec_set_int(ctx, rec, "served", served + 1);
    } else {
        link_rec_set_int(ctx, rec, "served", -1);
        JS_SetPropertyStr(ctx, rec, "doc", JS_UNDEFINED);
        link_rec_set_int(ctx, g_parsed, "i", i + 1);
    }
    JS_FreeValue(ctx, docv);
    JS_FreeValue(ctx, rec);
    if (el) {
        /* The inventory holds only the parser's elements. */
        JSValue wrap = node_wrap(dctx, lxb_dom_interface_node(el));

        CHECK(!JS_IsException(wrap), "§4.6.8.20: OOM reaching a parsed link element's processing state");
        link_set_parser_created(dctx, wrap);
        JS_FreeValue(dctx, wrap);
        link_trigger(dctx, el, true);
    }
}

/* Its contract is in html_link.h. */
void html_link_document_destroyed(JSContext *realm)
{
    JSValueConst doc = document_object(realm);
    int i, n;

    DCHECK(g_ready, "HTML §7.5.10 step 5 reached §4.6.8.20's inventory before html_link_declare ran");
    DCHECK(JS_IsObject(doc), "HTML §7.5.10 step 5 dropped the link inventory of a realm with no Document object — "
                             "steps 6 and 7 release the realm after step 5, so the Document is still installed");
    n = link_rec_int(realm, g_parsed, "n");
    for (i = link_rec_int(realm, g_parsed, "i"); i < n; i++) {
        JSValue rec = JS_GetPropertyUint32(realm, g_parsed, (uint32_t)i);
        JSValue d = JS_GetPropertyStr(realm, rec, "doc");

        if (JS_IsObject(d) && JS_VALUE_GET_PTR(d) == JS_VALUE_GET_PTR(doc)) {
            link_rec_set_int(realm, rec, "served", -1);
            JS_SetPropertyStr(realm, rec, "doc", JS_UNDEFINED);
        }
        JS_FreeValue(realm, d);
        JS_FreeValue(realm, rec);
    }
}

/* The agent's declaration. */

void html_link_declare(JSContext *ctx)
{
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(!g_ready, "html_link_declare ran twice — HTML §4.6.8.20 Link type \"preload\"'s state key and task "
                     "machine are declared once per AGENT, and a second Symbol would leave every link element "
                     "that already carries its processing state under the first key answering as though it had "
                     "none under the second");
    g_state_key = JS_NewPrivateSymbol(ctx, "linkProcessing");
    CHECK(!JS_IsException(g_state_key),
          "HTML §4.6.8.20 Link type \"preload\": the link processing state key allocation failed");
    g_atom_state = JS_ValueToAtom(ctx, g_state_key);
    CHECK(g_atom_state != JS_ATOM_NULL,
          "HTML §4.6.8.20 Link type \"preload\": the link processing state key could not be interned");
    g_task_stepid = JS_RegisterStepDef(rt, &link_task_def);
    g_sheet_stepid = JS_RegisterStepDef(rt, &link_sheet_def);
    /* Made before any flow runs, so every flow has the list. */
    g_parsed = idl_slots_new(ctx);
    CHECK(!JS_IsException(g_parsed),
          "HTML §4.6.8.20 Link type \"preload\": the parsed-document list allocation failed");
    JS_SetPropertyStr(ctx, g_parsed, "n", JS_NewInt32(ctx, 0));
    JS_SetPropertyStr(ctx, g_parsed, "i", JS_NewInt32(ctx, 0));
    /* Once per agent. */
    engine_set_link_connected_hooks(html_link_connected_due, html_link_connected_step);
    g_ready = 1;
}

void html_link_free(JSRuntime *rt)
{
    if (!g_ready) return;
    engine_set_link_connected_hooks(NULL, NULL);
    JS_FreeAtomRT(rt, g_atom_state);
    g_atom_state = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_state_key);
    g_state_key = JS_UNDEFINED;
    JS_FreeValueRT(rt, g_parsed);
    g_parsed = JS_UNDEFINED;
    g_task_stepid = -1;
    g_sheet_stepid = -1;
    g_ready = 0;
}
