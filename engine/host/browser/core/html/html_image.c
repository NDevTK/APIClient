/* HTML §4.8.3 "The img element" and §4.8.4.3 "Processing model" — see html_image.h for what each half of this
 * component exists for and for what is honestly absent. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "solver/endpoint.h"      /* every request host-edge funnels one endpoint into the @H surface */
#include "solver/rest_unit.h"   /* one activation of a layout step machine is one unit */
#include "solver/engine.h"     /* the ONE composition of what a request this running code builds is evidence of */
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/url/url.h"
#include "core/dom/node.h"
#include "core/dom/element.h"
#include "core/dom/element_view.h"   /* §4.8.3's "being rendered", which is §6's "has an associated box" */
#include "core/dom/document.h"
#include "core/layout/block_flow.h"      /* the resting drive's deferred questions */
#include "core/layout/layout_job.h"      /* the job determine the dimensions' step machine owns */
#include "core/layout/replaced_element.h" /* HTML §15.4.2's rules, which decide whether §10 applies at all */
#include "core/layout/used_value.h"  /* §4.8.3's "rendered width and height" — CSS 2.1 §10's used values */
#include "core/dom/shadow_root.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/fetch/fetch.h"
#include "core/fetch/port_blocking.h"
#include "core/frame/policy_container.h"
#include "core/html/html_image.h"
#include "core/html/parse_url.h"
#include "core/html/image_source_set.h"
#include "core/html/lazy_load.h"                /* §4.8.4.3.5's lazy branch and the attribute change steps */
#include "core/html/lazy_loading_attribute.h"   /* the attribute change steps' Eager state */
#include "core/html/referrer_policy_attribute.h" /* HTML §2.5.5: the element's referrer policy */
#include "core/html/cors_settings_attribute.h" /* §4.8.4.3.5 creates a POTENTIAL-CORS request, whose
                                                    credentials mode is HTML §2.5.1's over this attribute */
#include "core/css/css_computed_value.h"  /* the element's image-orientation, which its layout size follows */
#include "core/image/bitmap_image.h"      /* the reply's image data and its decoded frame */
#include "core/image/image_resource.h"
#include "core/svg/svg_image.h"
#include "core/image/image_decoder.h"     /* css-images-3 §4.1's natural dimensions of the reply */
#include "core/rendering/visual_update.h"
#include "solver/flow.h"   /* the kept layout is told of an arrived picture */

/* §4.8.4.3 "Processing model": "An image request's state is one of the following" — and the two composite
   answers the spec gives names to are derived from it rather than stored, because a stored copy of a derived
   fact is a second thing to keep in step. */
/* THE FOUR STATES ARE `HtmlImageState` IN html_image.h — one enumeration, because HTML §15.4.2 "Images"
   decides an `img`'s whole rendering classification on them (core/layout/replaced_element.h) and a second
   private copy here would be two lists free to disagree about which integer means broken. */

/* "When an image request's state is either partially available or completely available, the image request is
   said to be available." */
static bool img_state_available(int state)
{
    return state == HTML_IMAGE_PARTIALLY_AVAILABLE || state == HTML_IMAGE_COMPLETELY_AVAILABLE;
}

/* The private Symbol §4.8.4.3's per-element state hangs off, and the atom for the own-slot read — the store
   core/html/media_element.c keeps §4.8.11's state in, for the same two reasons: it is per ELEMENT and it must
   be per FLOW, and an ordinary property on the element's own wrapper is both. */
static JSValue g_state_key = JS_UNDEFINED;
static JSAtom  g_atom_state = JS_ATOM_NULL;
/* Declared once per AGENT; installed into every realm. */
static int g_id_factory = -1;   /* §4.8.3's `Image(width, height)` argument declaration */
static int g_task_stepid = -1;  /* the DOM manipulation task that fires `load` or `error` at the element */
static int g_update_stepid = -1;   /* §4.8.4.3.5's microtask that performs the rest of the algorithm */
static int g_deliver_stepid = -1;  /* §4.8.4.3.5's processResponse, which decodes the reply's header */
/* §4.8.3's `width` and `height` SETTERS, indexed by the same magic their getters carry — 0 is the horizontal
   one — so the pair cannot be installed against each other's declaration. */
static int g_id_set_dimension[2] = { -1, -1 };
static int g_id_dimension[2] = { -1, -1 };   /* their getters, step machines, by the same magic */
static int g_ready;

/* §4.8.3's members this build does not have, asserted absent per realm rather than left as a silence the
   auditor and the next reader each have to re-derive. */
static const char *const IMG_ABSENT[] = { "decode", "controls" };

/* ---- the element, and its image requests ------------------------------------------------------------------ */

/* WHICH NODES ARE `img` ELEMENTS — the INTERNED TAG ID and the namespace, which is what
   core/html/media_element.c's media_is_node and core/html/html_script.c's script_is ask, for both of their
   reasons: an SVG `<img>` is not §4.8.3's element and wears none of its members, and the question is asked of
   every node of a parsed document. */
static bool img_is_node(const lxb_dom_node_t *n)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && lxb_html_tree_node_is(n, LXB_TAG_IMG);
}

/* The same question asked of a VALUE — the brand every member of this file performs, asked of the NODE because
   that is what the spec says an img element is. */
static bool img_is(JSValueConst v)
{
    return img_is_node(lxb_dom_interface_node(element_of_value(v)));
}

/* THE STATE RECORD, created where a flow first REACHES the element — core/html/media_element.c's rule for a
   record a flow may write, and here it is also the record's only creation site, so there is no write site left
   to miss. Every field is an ordinary property, so every write is captured by the running flow's COW delta and
   two arms that each set a `src` hold their own image requests.
   THE INITIAL VALUES ARE §4.8.4.3's OWN: "The current request is initially set to a new image request. The
   pending request is initially set to null"; "An image request's current URL is initially the empty string";
   "An image request's state is initially unavailable"; "Each img element has a last selected source, which
   must initially be null."
   `gen` IS NOT THE SPEC'S AND IS NOT AN INVENTION EITHER: §4.8.4.3.5 says "If another instance of this
   algorithm for this img element was started after this instance (even if it aborted and is no longer
   running), then return", which is a question one instance asks about another, and a counter on the element is
   what makes "started after" answerable. It is what stops `img.src = a; img.src = b` from issuing two
   requests, and what tells a reply belonging to an aborted image request from the live one. */
static JSValue img_state(JSContext *ctx, JSValueConst el)
{
    JSValue st;

    DCHECK(g_ready, "an img element's state was reached before §4.8.3 was declared");
    if (JS_GetOwnSlot(ctx, &st, el, g_atom_state) > 0) return st;

    st = idl_slots_new(ctx);
    CHECK(!JS_IsException(st), "§4.8.4.3: OOM building an img element's image requests");
    JS_SetPropertyStr(ctx, st, "state", JS_NewInt32(ctx, HTML_IMAGE_UNAVAILABLE));
    JS_SetPropertyStr(ctx, st, "currentURL", JS_NewString(ctx, ""));
    JS_SetPropertyStr(ctx, st, "lastSelected", JS_NULL);
    /* "The pending request is initially set to null" — JS_NULL is that statement and not a hole: an image
       request that exists is named by its current URL, so a null here is the absence the spec defines and
       `complete`'s steps read directly. */
    JS_SetPropertyStr(ctx, st, "pendingURL", JS_NULL);
    /* css-images-3 §4.1's NATURAL WIDTH AND HEIGHT of this request's image data, and §4.8.4.3's "Each image
       request has a CURRENT PIXEL DENSITY, which must initially be 1."
       THE DIMENSIONS CARRY NO PRESENCE FLAG AND MUST NOT GROW ONE: §4.8.4.3 already has the bit, because
       `partially available` and `completely available` are defined as "obtained ... AND AT LEAST THE IMAGE
       DIMENSIONS" while the other two states are defined as not having them. So `img_state_available` IS the
       presence flag, a second one would be free to disagree with it, and the two are asserted equal where the
       dimensions are read. The zeros here are therefore unreachable as answers rather than defaults — every
       reader is behind that state test. */
    JS_SetPropertyStr(ctx, st, "naturalWidth", JS_NewFloat64(ctx, 0.0));
    JS_SetPropertyStr(ctx, st, "naturalHeight", JS_NewFloat64(ctx, 0.0));
    JS_SetPropertyStr(ctx, st, "pixelDensity", JS_NewFloat64(ctx, 1.0));
    /* "Each image request has preferred density-corrected dimensions, which is either a struct consisting of a
       width and a height or is null. It must initially be null." */
    JS_SetPropertyStr(ctx, st, "preferredWidth", JS_NULL);
    JS_SetPropertyStr(ctx, st, "preferredHeight", JS_NULL);
    JS_SetPropertyStr(ctx, st, "gen", JS_NewInt32(ctx, 0));
    /* The fetch each of the two image requests is waiting on, named by the `gen` of the instance that issued
       it, or 0 for none: §4.8.4.3's "abort the image request" discards "any pending tasks generated by" a
       request's fetch, so a reply is applied only while its request is still the one it was issued as. */
    JS_SetPropertyStr(ctx, st, "currentReq", JS_NewInt32(ctx, 0));
    JS_SetPropertyStr(ctx, st, "pendingReq", JS_NewInt32(ctx, 0));
    /* The load-event delay each request's fetch holds (img_req_set), JS_NULL for none. */
    JS_SetPropertyStr(ctx, st, "currentDelay", JS_NULL);
    JS_SetPropertyStr(ctx, st, "pendingDelay", JS_NULL);
    JS_DefinePropertyValue(ctx, (JSValue)el, g_atom_state, JS_DupValue(ctx, st),
                           JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    return st;
}

static int32_t st_int(JSContext *ctx, JSValueConst st, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, st, name);
    int32_t n = 0;

    DCHECK(JS_IsNumber(v), "§4.8.4.3's image request answered a numeric field with something that is not a "
                           "number — every field is written by this file and by nothing else");
    JS_ToInt32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

static void st_set_int(JSContext *ctx, JSValueConst st, const char *name, int32_t v)
{
    JS_SetPropertyStr(ctx, (JSValue)st, name, JS_NewInt32(ctx, v));
}

/* THE SAME PAIR FOR A REAL NUMBER, because css-images-3 §4.1's natural dimensions and §4.8.4.3's current
   pixel density are not integers: the density is "1.0" where §4.8.4.3.5 states it and an `x` descriptor may be
   any positive number, and a natural width DIVIDED by one of those is what §4.8.3's members return. Storing
   either through `st_set_int` would round the operand before the division that needs it. */
static double st_num(JSContext *ctx, JSValueConst st, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, st, name);
    double d = 0.0;

    DCHECK(JS_IsNumber(v), "§4.8.4.3's image request answered a numeric field with something that is not a "
                           "number — every field is written by this file and by nothing else");
    JS_ToFloat64(ctx, &d, v);
    JS_FreeValue(ctx, v);
    return d;
}

static void st_set_num(JSContext *ctx, JSValueConst st, const char *name, double v)
{
    JS_SetPropertyStr(ctx, (JSValue)st, name, JS_NewFloat64(ctx, v));
}

static void st_set_str(JSContext *ctx, JSValueConst st, const char *name, const char *v)
{
    JSValue s = JS_NewString(ctx, v);

    CHECK(!JS_IsException(s), "§4.8.4.3: OOM writing an image request's URL");
    JS_SetPropertyStr(ctx, (JSValue)st, name, s);
}

/* Names the fetch the current (or pending) request waits on, `gen` 0 for none. The fetch it replaces has ended,
   so the load-event delay that fetch held is lowered: §4.8.4.3.5's "When delay load event is true, fetching the
   image must delay the load event of element's node document until the task that is queued by the networking
   task source once the resource has been fetched … has been run", and an aborted fetch queues no task. */
static void img_req_set(JSContext *ctx, JSValueConst st, bool pending, int32_t gen)
{
    const char *dk = pending ? "pendingDelay" : "currentDelay";
    JSValue d = JS_GetPropertyStr(ctx, st, dk);

    if (!JS_IsNull(d)) {
        document_load_event_delay_lower(ctx, d);
        JS_SetPropertyStr(ctx, st, dk, JS_NULL);
    }
    st_set_int(ctx, st, pending ? "pendingReq" : "currentReq", gen);
}

/* See html_image.h: the current request's state and whether it has a URL, WITHOUT minting the record. The
   absence of the record IS §4.8.4.3's initial pair, so the two answers below are the standard's own words
   rather than a default this reader chose — which is the distinction CLAUDE.md draws between a positive
   statement and a hole a `||` filled. */

/* §4.8.4.3's "abort the image request" for the current request's data: "Forget image request's image data,
   if any." Its fetch is discarded by the caller's `currentReq`/`pendingReq` write. */
static void img_forget_data(JSContext *ctx, JSValueConst st)
{
    JS_SetPropertyStr(ctx, st, "bitmap", JS_UNDEFINED);
    JS_SetPropertyStr(ctx, st, "naturalWidth", JS_NewFloat64(ctx, 0.0));
    JS_SetPropertyStr(ctx, st, "naturalHeight", JS_NewFloat64(ctx, 0.0));
    JS_SetPropertyStr(ctx, st, "pixelDensity", JS_NewFloat64(ctx, 1.0));
    JS_SetPropertyStr(ctx, st, "preferredWidth", JS_NULL);
    JS_SetPropertyStr(ctx, st, "preferredHeight", JS_NULL);
}

/* The current request of `el`, a wrapper, came to `state`, which its rendering shows, the style of its box included
   (core/layout/image_fallback.h). */
static void img_state_set(JSContext *ctx, JSValueConst el, JSValueConst st, HtmlImageState state)
{
    st_set_int(ctx, st, "state", state);
    flow_running_effect_written(lxb_dom_interface_element(node_of(el)), true);
    visual_update_element_box_changed(lxb_dom_interface_element(node_of(el)));
}

/* §4.8.4.3's "upgrade the pending request to the current request": "Set the img element's current request to
   the pending request. Set the img element's pending request to null." Every caller has aborted the current
   request first, so its data is forgotten; the pending request has no state of its own here but unavailable,
   which the caller then replaces with the arm's own. */
static void img_upgrade_pending(JSContext *ctx, JSValueConst st)
{
    JSValue url = JS_GetPropertyStr(ctx, st, "pendingURL");

    DCHECK(JS_IsString(url), "§4.8.4.3's pending request was upgraded while it is null");
    JS_SetPropertyStr(ctx, st, "currentURL", url);
    JS_SetPropertyStr(ctx, st, "pendingURL", JS_NULL);
    /* The pending request's fetch and its delay become the current request's. */
    img_req_set(ctx, st, false, st_int(ctx, st, "pendingReq"));
    JS_SetPropertyStr(ctx, st, "currentDelay", JS_GetPropertyStr(ctx, st, "pendingDelay"));
    JS_SetPropertyStr(ctx, st, "pendingDelay", JS_NULL);
    st_set_int(ctx, st, "pendingReq", 0);
    st_set_int(ctx, st, "state", HTML_IMAGE_UNAVAILABLE);
    img_forget_data(ctx, st);
}

/* §4.8.4.3.5's "abort the image request for the current request and the pending request" followed by "set the
   pending request to null". */
static void img_abort_both(JSContext *ctx, JSValueConst st)
{
    img_req_set(ctx, st, false, 0);
    img_req_set(ctx, st, true, 0);
    JS_SetPropertyStr(ctx, st, "pendingURL", JS_NULL);
    img_forget_data(ctx, st);
}

/* An attribute's value, or NULL when the element does not have it or its value is the empty string. Lexbor
   answers an empty value as NULL or as a zero-length string depending on how the markup spelled it (`src`,
   `src=""`), and both are §4.8.4.3.5's empty string, so this file spells emptiness once, as NULL. Its value
   question — "it has a src attribute specified whose value is not the empty string" — answers "no candidate"
   for both; the two that ask about PRESENCE ("the element has a src attribute", and `complete`'s "the src
   attribute's value is the empty string") ask `lxb_dom_element_has_attribute`. */
static const char *img_attr(lxb_dom_element_t *el, const char *name, size_t *out_n)
{
    size_t n = 0;
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)name, strlen(name), &n);

    if (v == NULL || n == 0) {
        if (out_n) *out_n = 0;
        return NULL;
    }
    if (out_n) *out_n = n;
    return (const char *)v;
}

/* §4.8.3's `complete` GETTER STEPS, over a record that may be ABSENT — the ONE implementation, reached from
   the member below and from the exported reader above it. It is factored out because HTML §15.4.2 "Images"'
   second rule asks the same question in different words: "the user agent has reason to believe the image will
   become available and be rendered in due course" is true of exactly an img whose request has NOT SETTLED, and
   that is `complete` being false. Deriving it a second time in core/layout/replaced_element.c from some proxy
   for it — whether the current URL is non-empty, say — gets a DIFFERENT answer at a different moment: §4.8.4.3.5
   writes the current URL after a microtask, so a layout that ran in the same task as `img.src = u` would see an
   image with nothing outstanding and classify a LOADING image as a broken one.
   `st` is JS_UNDEFINED when the element carries no image request record, which §4.8.4.3's initial values make
   a complete answer rather than a hole: state `unavailable`, current URL the empty string, pending request
   null. */
static bool img_is_complete(JSContext *ctx, lxb_dom_element_t *el, JSValueConst st)
{
    bool has_src = lxb_dom_element_has_attribute(el, (const lxb_char_t *)"src", 3);
    bool has_srcset = lxb_dom_element_has_attribute(el, (const lxb_char_t *)"srcset", 6);
    size_t sn = 0;
    /* "the src attribute's value is the empty string" — PRESENT with no value, which is one question and not
       the two `img_attr`'s NULL merges (see its note). */
    bool src_empty = has_src && img_attr(el, "src", &sn) == NULL;
    int32_t state = HTML_IMAGE_UNAVAILABLE;
    bool pending_null = true;

    if (!JS_IsUndefined(st)) {
        JSValue p = JS_GetPropertyStr(ctx, st, "pendingURL");

        state = st_int(ctx, st, "state");
        pending_null = JS_IsNull(p);
        JS_FreeValue(ctx, p);
    }
    if (!has_src && !has_srcset) return true;
    if (!has_srcset && src_empty) return true;
    if (state == HTML_IMAGE_COMPLETELY_AVAILABLE && pending_null) return true;
    if (state == HTML_IMAGE_BROKEN && pending_null) return true;
    return false;
}

/* The density-corrected natural dimensions of `st`'s image data where it is an SVG image; false where it is a bitmap. */
static bool img_svg_natural(JSContext *ctx, JSValueConst st, double density, ImageNaturalSize *out)
{
    JSValue img = JS_GetPropertyStr(ctx, st, "bitmap");
    bool svg = JS_IsObject(img) && svg_image_is(ctx, img);

    if (svg) {
        *out = svg_image_natural_size(ctx, img);
        out->width /= density;
        out->height /= density;
    }
    JS_FreeValue(ctx, img);
    return svg;
}

/* §4.8.4.3's "To determine the DENSITY-CORRECTED NATURAL WIDTH AND HEIGHT of an img element img", which is the
   ONE derivation every reader of those two numbers goes through — §4.8.3's `naturalWidth`/`naturalHeight`,
   §4.8.3's determine the dimensions step 2, and HTML §15.4.2 "Images"' first rule in
   core/layout/replaced_element.c. Three readers deriving it separately is three answers to one question.
     1. "Let density be img's current request's CURRENT PIXEL DENSITY."
     2-3. "Let dimensions be img's current request's preferred density-corrected dimensions. … If dimensions is
   not null, then set dimensions's width to dimensions's width divided by density, set dimensions's height to
   dimensions's height divided by density, and return dimensions." §4.8.4.3.6 writes them from the EXIF.
     4-6. "Let intrinsicWidth, intrinsicHeight … If intrinsicWidth is not absent, then set intrinsicWidth to
   intrinsicWidth DIVIDED BY DENSITY", and the same for the height.
     7. "Return the result of applying the DEFAULT SIZING ALGORITHM with intrinsicWidth, intrinsicHeight, and
   intrinsicRatio, using a default object size of 300 by 150" — css-images-3 §4.3.1 "Default Sizing Algorithm",
   whose no-constraints arm is "If the object has a natural height or width, its size is resolved AS IF ITS
   NATURAL DIMENSIONS WERE GIVEN AS THE SPECIFIED SIZE". Both are present whenever this function answers true
   (that is what `available` MEANS), so step 7 returns exactly what steps 5 and 6 computed and the 300 by 150
   default is unreachable from here. It is named rather than dropped because the day a format states only one
   of the two, that default is where the other comes from.
   RETURNS FALSE FOR AN IMAGE THAT IS NOT AVAILABLE, which is §4.8.3's step 1 for two of its readers and
   §15.4.2's rule ordering for the third — never a zero, which is a real answer §15.4.2's fourth rule gives. */
static bool img_density_corrected(JSContext *ctx, JSValueConst st, bool respect, double *w, double *h)
{
    static const double DEFAULT[2] = { 300.0, 150.0 };
    const bool none[2] = { false, false };
    ImageNaturalSize svg;
    double size[2];
    double density, t;
    JSValue pw, img;

    if (!img_state_available(st_int(ctx, st, "state"))) return false;
    density = st_num(ctx, st, "pixelDensity");
    /* THE DENSITY IS THIS FILE'S OWN AND IS ASSERTED, unlike anything a server sent: §4.8.4.3 states its
       initial value as 1 and the only other writer is this file, so a non-positive one is a divide this
       engine composed wrongly rather than a resource being malformed. */
    DCHECK(density > 0.0,
           "§4.8.4.3's current pixel density is not positive — it is 1 initially by the standard's own words "
           "and is written nowhere else in this build, so a zero or negative here is this file's arithmetic "
           "and not a property of any image");
    /* An SVG image's natural dimensions can be absent, and Chrome 159.0.8154.112 rounds what step 7 makes of them. */
    if (img_svg_natural(ctx, st, density, &svg)) {
        image_concrete_size(&svg, none, DEFAULT, DEFAULT, size);
        *w = round(size[0]);
        *h = round(size[1]);
        return true;
    }
    pw = JS_GetPropertyStr(ctx, st, "preferredWidth");
    if (!JS_IsNull(pw)) {
        *w = st_num(ctx, st, "preferredWidth") / density;
        *h = st_num(ctx, st, "preferredHeight") / density;
    } else {
        *w = st_num(ctx, st, "naturalWidth") / density;
        *h = st_num(ctx, st, "naturalHeight") / density;
    }
    JS_FreeValue(ctx, pw);
    /* Both are in the encoded orientation; Blink's BitmapImage::SizeWithConfig transposes them for the
       orientation the image is drawn with. */
    img = JS_GetPropertyStr(ctx, st, "bitmap");
    DCHECK(JS_IsObject(img), "an available image request holds no image data; the delivery writes it first");
    if (image_orientation_uses_width_as_height(bitmap_image_drawn_orientation(ctx, img, respect))) {
        t = *w;
        *w = *h;
        *h = t;
    }
    JS_FreeValue(ctx, img);
    return true;
}

/* See html_image.h: the current request's state and §4.8.3's `complete`, WITHOUT minting the record. */
HtmlImageState html_image_current_request_state(JSContext *ctx, lxb_dom_element_t *el, bool *complete)
{
    JSValue wrapper, st = JS_UNDEFINED;
    int32_t state = HTML_IMAGE_UNAVAILABLE;

    DCHECK(g_ready, "an img element's image request state was read before §4.8.3 was declared");
    DCHECK(el != NULL && complete != NULL,
           "§4.8.4.3's image request state was asked for with no element, or with nowhere to report whether "
           "the request has SETTLED — both facts are required because HTML §15.4.2's second rule turns on the "
           "second one and a caller holding only the state cannot tell an outstanding fetch from an `<img>` "
           "with no `src` at all");
    DCHECK(img_is_node(lxb_dom_interface_node(el)),
           "§4.8.4.3's image request state was asked about an element that is not an HTML `img` — an image "
           "request belongs to §4.8.3's element, and an SVG `img` wears none of its members");
    wrapper = element_wrap(ctx, el);
    DCHECK(!JS_IsNull(wrapper),
           "an `img` element has no wrapper to hold its image requests — §4.8.4.3's state is an own property "
           "of the element's own JS object, which is what makes it per-flow, so an element without one has "
           "nowhere for the record to live");
    if (JS_GetOwnSlot(ctx, &st, wrapper, g_atom_state) > 0)
        state = st_int(ctx, st, "state");
    else
        st = JS_UNDEFINED;                                 /* "an image request's state is initially unavailable" */
    *complete = img_is_complete(ctx, el, st);
    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrapper);
    DCHECK(state >= HTML_IMAGE_UNAVAILABLE && state <= HTML_IMAGE_BROKEN,
           "§4.8.4.3's image request holds a state that is not one of the four the standard lists — every "
           "write to it is one of this file's four, so a fifth value is a record assembled past them");
    return (HtmlImageState)state;
}

/* See html_image.h: css-images-3 §4.1's natural dimensions of the current request, WITHOUT minting the
   record — the same contract, and the same reason, as the state reader above. */
bool html_image_drawn_dimensions(JSContext *ctx, lxb_dom_element_t *el, bool respect, double *w, double *h)
{
    JSValue wrapper, st = JS_UNDEFINED;
    bool have = false;

    DCHECK(g_ready, "an img element's natural dimensions were read before §4.8.3 was declared");
    DCHECK(el != NULL && w != NULL && h != NULL,
           "§4.8.4.3's density-corrected natural dimensions were asked for with no element, or with nowhere "
           "to report one of the two — they are a PAIR, and a caller holding one of them has an object "
           "css-images-3 §4.1 has no reading for");
    DCHECK(img_is_node(lxb_dom_interface_node(el)),
           "§4.8.4.3's natural dimensions were asked about an element that is not an HTML `img` — every other "
           "replaced element states its own, and core/layout/replaced_element.c is where each of those lives");
    wrapper = element_wrap(ctx, el);
    DCHECK(!JS_IsNull(wrapper),
           "an `img` element has no wrapper to hold its image requests — §4.8.4.3's state is an own property "
           "of the element's own JS object, which is what makes it per-flow, so an element without one has "
           "nowhere for the record to live");
    /* An element no flow has reached carries no record, and §4.8.4.3's initial state is `unavailable`, so it
       has no natural dimensions — the same complete answer the absent record gives the state reader. */
    if (JS_GetOwnSlot(ctx, &st, wrapper, g_atom_state) > 0) have = img_density_corrected(ctx, st, respect, w, h);
    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrapper);
    return have;
}

/* Layout draws the image in the orientation its `image-orientation` gives, where `naturalWidth` always
   answers the EXIF one (Blink's ImageLoader::DensityCorrectedNaturalSize; measured in Chrome 155). */
bool html_image_natural_size(JSContext *ctx, lxb_dom_element_t *el, ImageNaturalSize *out)
{
    JSValue wrapper = element_wrap(ctx, el), st = JS_UNDEFINED;
    double w = 0.0, h = 0.0;
    bool svg = JS_GetOwnSlot(ctx, &st, wrapper, g_atom_state) > 0 && img_state_available(st_int(ctx, st, "state")) &&
               img_svg_natural(ctx, st, st_num(ctx, st, "pixelDensity"), out);

    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrapper);
    if (svg) return true;
    if (!html_image_drawn_dimensions(ctx, el, !css_computed_keyword_is(el, "image-orientation", CSS_KEYWORD_NONE), &w, &h))
        return false;
    *out = image_natural_size(w, h);
    return true;
}

/* See html_image.h: the current request's image data. The state is asked before the data because
   §4.8.4.3.5 leaves the record's data in place when it writes `broken` (the write and the delivery are two arms of
   one function), and `completely available` is what says the data is the current request's. */
JSValue html_image_bitmap(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue wrapper, st = JS_UNDEFINED, img = JS_UNDEFINED;

    DCHECK(g_ready, "an img element's image data was read before §4.8.3 was declared");
    DCHECK(el != NULL && img_is_node(lxb_dom_interface_node(el)),
           "image data was asked of an element that is not an HTML `img` — every other replaced element states "
           "its own content, and core/layout/replaced_element.c is where each of those lives");
    wrapper = element_wrap(ctx, el);
    if (JS_IsNull(wrapper)) return JS_UNDEFINED;
    /* An element no flow has reached carries no record, so it has no image data. */
    if (JS_GetOwnSlot(ctx, &st, wrapper, g_atom_state) > 0 &&
        st_int(ctx, st, "state") == HTML_IMAGE_COMPLETELY_AVAILABLE) {
        img = JS_GetPropertyStr(ctx, st, "bitmap");
        DCHECK(JS_IsObject(img), "a completely available image request holds no image data; the delivery that "
                                 "writes the state writes the data first");
    }
    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrapper);
    return img;
}

/* §4.8.4.3 "Processing model": "An img element is said to use srcset or picture if it has a srcset attribute
   specified or if it has a parent that is a picture element." */
static bool img_uses_srcset_or_picture(lxb_dom_element_t *el)
{
    lxb_dom_node_t *p = lxb_dom_interface_node(el)->parent;

    if (lxb_dom_element_has_attribute(el, (const lxb_char_t *)"srcset", 6)) return true;
    return p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT && lxb_html_tree_node_is(p, LXB_TAG_PICTURE);
}

/* HTML §7.3.3 "Fully active documents", asked of THE ELEMENT'S NODE DOCUMENT — which is not the question
   document_fully_active answers. §7.3.3: "A Document d is said to be FULLY ACTIVE when d is the ACTIVE
   DOCUMENT of a navigable navigable, and either navigable is a top-level traversable or navigable's container
   document is fully active." A realm holds several documents — a `DOMParser` parse, a `createHTMLDocument`, an
   XHR's responseXML — and only its ACTIVE one is any navigable's, so the element's document is fully active
   exactly when it IS this realm's active document and that document is. Asking the realm alone answers TRUE
   for a `DOMParser` document's elements, and §4.8.4.3.5 would then fetch every address in markup a page merely
   PARSED — requests a browser does not make, and which a `<template>`'s contents do not make either. */
static bool img_document_fully_active(JSContext *ctx, lxb_dom_element_t *el)
{
    lxb_dom_document_t *active = document_associated(ctx);
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    DCHECK(n != NULL, "§7.3.3's fully active was asked about no element");
    if (!active || active != n->owner_document) return false;
    return document_fully_active(ctx);
}

/* HTML §2.4.2 "Parsing URLs"'s ENCODING-PARSING AND SERIALIZING A URL, relative to the element's node
   document — the operation §4.8.4.3.5 performs on the selected source, twice. NULL is the standard's failure,
   which each of its two call sites answers differently and neither of them papers over. */
static char *img_url_absolute(JSContext *ctx, const char *src, size_t src_len)
{
    return html_encoding_parse_and_serialize_url(ctx, src, src_len);
}

/* ---- the queued element task: §4.8.4.3.5's `load` and `error` -------------------------------------------- */

/* IT IS A TASK, WHICH IS WHAT §4.8.4.3.5 SAYS IT IS — its `load` fire reads "queue an element task on the DOM
 * manipulation task source given the img element to fire an event named load at the img element", and its
 * `error` fire is that same sentence with `error` in place of `load`.
 * A synchronous fire inside the setter or inside the reply's delivery is two things wrong at
 * once: it is the wrong position in HTML §8.1.7's event loop (a page's `img.src = u` would see its own
 * `onerror` run before the next statement), and it is unparkable — the listener list is the PAGE's, so the
 * dispatch runs the page's code and must have a flow base under it. */
#define IMG_TASK_STAGES(X) \
    X(IMGT_FIRE, "HTML §4.8.4.3.5 Updating the image data — the queued element task's fire of `load` or `error`")
enum { IMG_TASK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const img_task_steps[] = { IMG_TASK_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr   hdr;       /* FIRST — the driver writes the def and the operand bounds through it */
    uint8_t     fphase;    /* the dispatch's own phase, held across a suspension */
    uint8_t     started;
    JSValue     ev;        /* the Event being dispatched (owned) */
    EventFireCb cb;        /* §2.9's dispatch request buffer, whose width travels with its type */
} ImgTask;

static void img_task_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    ImgTask *s = stp;
    int k;

    /* NOTHING IS OWNED UNTIL THE FIRST STEP RUNS. The state's block is ZEROED (quickjs-step.h), and a zeroed
       JSValue is not JS_UNDEFINED — so a visit that reached a machine the driver has allocated and not yet
       entered would hand the collector a value nobody wrote. `started` is that fact, and it is the same flag
       the step's own entry arm turns on before anything that can fail. */
    if (!s->started) return;
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static int img_task_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    ImgTask *s = stp;
    JSValueConst element = step_arg(&s->hdr, 0);
    JSValueConst name = step_arg(&s->hdr, 1);
    int r;

    STEP_DISPATCH(IMG_TASK_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(IMGT_FIRE);
        if (!s->started) {
            const char *type;
            int k;

            /* EVERY OWNED FIELD IS PLACED BEFORE THE FIRST THING THAT CAN FAIL, and the state's block is
               ZEROED rather than filled with JS_UNDEFINEDs (quickjs-step.h), so a read of `ev` between the
               entry and the first assignment is a read of a value that is not one. `JS_ToCString` allocates,
               which is a moment the collector can walk this machine through `img_task_visit`. */
            s->started = 1;
            s->fphase = 0;
            s->ev = JS_UNDEFINED;
            STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
            type = JS_ToCString(ctx, name);
            CHECK(type != NULL, "§4.8.4.3.5: OOM reading a queued image task's event name");
            /* Neither of §4.8.4.3.5's two events bubbles and neither is cancelable, and that is DOM §2.10
               Firing events speaking rather than a default picked here. §4.8.4.3.5 spells both as "fire an
               event named load at the img element" and "fire an event named error at the img element" and
               stops; §2.10's own note says what a further phrase would have looked like — "If the event needs
               its bubbles or cancelable attribute initialized, one could write 'fire an event named submit at
               target with its cancelable attribute initialized to true'". There is no such phrase, so §2.10
               step 1's default eventConstructor of Event is what is created and both keep their false. */
            s->ev = event_new(ctx, type, /*bubbles*/ false, /*cancelable*/ false);
            JS_FreeCString(ctx, type);
            if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        }
        r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), element, s->ev, JS_UNDEFINED, cb_result,
                                  NULL, out_cb, out_argc);
        if (r > 0) return r;   /* parked INSIDE the dispatch: a listener is the page's code */
        JS_FreeValue(ctx, s->ev);
        s->ev = JS_UNDEFINED;
        if (r < 0) return JS_STEP_ABRUPT;
        return JS_STEP_DONE;
}

static const JSTrampStepDef img_task_def = {
    sizeof(ImgTask), img_task_step, NULL, 0,
    .visit = img_task_visit,
    .algorithm = "HTML §4.8.4.3.5 Updating the image data — a queued element task on the DOM manipulation "
                 "task source",
    .steps = img_task_steps,
    .host_steps = 1   /* minted only as a queued task's callee */
};

/* "Queue an element task on the DOM manipulation task source given the img element and the following steps:
   … fire an event named `name` at the img element." */
static void img_queue_fire(JSContext *ctx, JSValueConst el, const char *name)
{
    JSValueConst argv[2];
    JSValue fn, nm;

    DCHECK(g_task_stepid >= 0, "an img element task was queued before §4.8.3 registered its machine");
    /* THE CALLEE IS MINTED IN THE ENQUEUING REALM: a C function runs in the realm that DEFINED it (§3.7), and
       this one fires an event at an element of THIS document. */
    fn = JS_NewCFunction2(ctx, NULL, "imageElementTask", 2, JS_CFUNC_step, g_task_stepid);
    CHECK(!JS_IsException(fn), "§4.8.4.3.5: the queued image task's callee could not be allocated");
    nm = JS_NewString(ctx, name);
    CHECK(!JS_IsException(nm), "§4.8.4.3.5: OOM allocating a queued image task's event name");
    argv[0] = el;
    argv[1] = nm;
    JS_EnqueueCallTask(ctx, fn, 2, argv, TASK_SOURCE_DOM_MANIPULATION);   /* §4.8.4.3.5 */
    JS_FreeValue(ctx, fn);
    JS_FreeValue(ctx, nm);
}

/* ---- §4.8.4.3.5's processResponse ------------------------------------------------------------------------- */

/* THE REPLY, AND WHICH OF §4.8.4.3.5's THREE ARMS IT TAKES.
 *
 * §4.8.4.3.5 ends "Fetch request. Return from this algorithm, and run the remaining steps as part of the
 * fetch's processResponse for the response response", and those remaining steps are a three-way jump: a
 * `multipart/x-mixed-replace` resource, a resource whose "type and data corresponds to a supported image
 * format", and "Otherwise". TWO OF THE THREE ARE REACHED HERE — the supported-format one whenever
 * core/image/image_decoder.h can decode the reply's header to its natural dimensions, and the "Otherwise" one
 * when it cannot. Like Blink, the arm is decided by the header alone: an image whose pixel data is cut short or
 * broken after a sound header still fires `load` in Chrome 155 (measured), and paints what was decoded.
 * THE THIRD ARM IS STILL THE ONE A REPLY THIS ENGINE CANNOT MEASURE TAKES, and its steps are stated in full:
 * "the user agent must set image request's state to broken, abort the image request for the current request
 * and the pending request, upgrade the pending request to the current request if image request is the pending
 * request, and then … queue an element task on the DOM manipulation task source given the img element to fire
 * an event named error at the img element." That is not a stub standing in for the other arms and it is not a
 * shrug: it is the arm the standard itself names for a resource this agent cannot decode, and it is the same
 * answer a real browser gives for a corrupt image. THE FIRST ARM IS STILL UNREACHABLE and is named at the
 * jump below rather than here — a `multipart/x-mixed-replace` resource is a body part STREAM and this seam is
 * handed one whole body.
 * The dimensions and the pixels are two questions, and only the first decides this switch.
 *
 * It runs none of the page's code: it writes this element's own image request and enqueues the task above, and
 * the page's `onerror` runs when the scheduler reaches that task, under a flow, as §8.1.7 says. It is a step
 * machine because the header decode that picks the arm walks bytes the server chose, so it rests at each decode
 * unit (image_decoding_header_step) inside this one networking task, with no task boundary added between the
 * reply and the arm. Captured: [the element's wrapper, urlString, the generation this request was issued at,
 * whether it was the pending request]; argv = [the reply record, or null for a network error]. */
#define IMG_DELIVER_STAGES(X) \
    X(IMGD_REPLY, "HTML §4.8.4.3.5 Updating the image data — the fetch's processResponse, applied to the image " \
                  "request it was issued as") \
    X(IMGD_HEADER, "HTML §4.8.4.3.5 Updating the image data — the image's width and height decoded from its " \
                   "header at one rest unit per activation, and the arm they pick")
enum { IMG_DELIVER_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const img_deliver_steps[] = { IMG_DELIVER_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr     hdr;       /* FIRST — the driver writes the def and the operand bounds through it */
    bool          started;   /* the fields below are written; the state block is zeroed, and a zero is no value */
    ImageResourceLoad image; /* the reply becoming image data */
} ImgDeliver;

static void img_deliver_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    ImgDeliver *s = stp;

    if (!s->started) return;
    image_resource_load_visit(ctx, &s->image, v);
}

static int img_deliver_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    ImgDeliver *s = stp;
    JSValueConst el = JS_StepClosureData(&s->hdr, 0);
    JSValueConst url = JS_StepClosureData(&s->hdr, 1);
    JSValueConst reply = step_arg(&s->hdr, 0);
    JSValue st;
    int32_t issued = 0;
    bool pending;
    const char *u;
    JSValue img;
    uint32_t nat_w = 0, nat_h = 0, pref_w = 0, pref_h = 0;
    ImageHeader hdr;
    ImageResourceAnswer answer;

    (void)cb_result; (void)out_cb; (void)out_argc;
    STEP_DISPATCH(IMG_DELIVER_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(IMGD_REPLY);
    pending = JS_ToBool(ctx, JS_StepClosureData(&s->hdr, 3));
    DCHECK(s->hdr.argc >= 1, "an image reply was delivered with no response — the host calls this with the reply "
                             "record or with null for a network error, and never with nothing");
    /* THE ENGINE↔HOST CONTRACT, ASSERTED AT THE EDGE IT CROSSES. This assert was written when NOTHING here
       read the record — every arm reached the same broken state — and its stated reason was that the shape had
       to be checked at the edge rather than discovered three frames later by whoever did read it. That reader
       is now this function: the body is taken below and handed to core/image/image_decoder.h. So the assert has
       stopped being a guard on a value nobody touches and become the precondition of the read two steps down,
       which is a stronger reason to keep it and not a reason to move it — solver/reply_decode.c still learns
       from this same reply at engine_provide, so the edge has two readers rather than one.
       A network error is the JSON `null`, which is a positive answer and not a hole. */
    DCHECK(JS_IsObject(reply) || JS_IsNull(reply),
           "an image reply arrived as something other than the host's reply record — every host builds one "
           "with fetch_reply_new or parses the trusted zone's JSON into one, and a bare string here is a host "
           "still delivering only bytes");
    JS_ToInt32(ctx, &issued, JS_StepClosureData(&s->hdr, 2));
    st = img_state(ctx, el);
    /* "To abort the image request … means to … abort any instance of the fetching algorithm for image request,
       discarding any PENDING TASKS generated by that algorithm." The reply the trusted zone was asked for
       cannot be un-asked, so the discarding happens here: a reply is applied only while its request is still
       the current or pending one it was issued as (`currentReq`/`pendingReq`). Without this a
       `img.src = a; img.src = b` pair fires two `error` events. */
    if (st_int(ctx, st, pending ? "pendingReq" : "currentReq") != issued) {
        JS_FreeValue(ctx, st);
        return JS_STEP_DONE;
    }

    u = JS_ToCString(ctx, url);
    CHECK(u != NULL, "§4.8.4.3.5: OOM reading the address an image reply answered");
    DCHECK(strcmp(u, "") != 0,
           "an image reply arrived for the empty address — the delivery closes over the urlString the fetch "
           "was issued with, and the empty string is what §4.8.4.3.5's NULL-SOURCE arm writes instead of "
           "fetching, so a reply carrying it is a closure built somewhere other than the issue site");
    JS_FreeCString(ctx, u);

    /* The three-way jump, asked of the bytes. core/image/image_decoder.h answers MIME Sniffing §6.1's "which
       image type is this" and then decodes css-images-3 §4.1's natural width and height out of that format's
       own header. A network error is the JSON `null`, which carries no record and whose body
       `fetch_reply_body` answers as the EMPTY byte sequence — so it matches no §6.1 pattern and leaves through
       the same arm as an undecodable resource, which is what "no data could be obtained" means.
       THE FIRST OF THE THREE ARMS IS STILL UNREACHABLE AND IS NAMED HERE RATHER THAN FORGOTTEN: a
       `multipart/x-mixed-replace` resource is a body part STREAM, and this seam is handed one whole body, so
       there is no second part for its "as each new body part comes in" steps to run on. It arrives with a
       streaming reply and not before. */
    /* Every arm below upgrades a pending request first: the last task's "If image request is the pending
       request, abort the image request for the current request, upgrade the pending request to the current
       request", the corrupt arm's "Abort the image request for the current request and the pending request.
       Upgrade the pending request to the current request", and the unsupported arm's "upgrade the pending
       request to the current request if image request is the pending request". Its fetch has now settled. */
    if (pending) img_upgrade_pending(ctx, st);
    /* This is the networking task the delay waits for. The header decode below rests inside it, with this
       flow's frame live, so §13.2.7 step 10 is not asked before the task ends. */
    img_req_set(ctx, st, false, 0);
    JS_FreeValue(ctx, st);
    image_resource_load_begin(ctx, &s->image, reply);
    s->started = true;
    STEP_GOTO(s->hdr.stage, IMGD_HEADER, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(IMGD_HEADER);
    answer = image_resource_load_step(ctx, &s->image, reply, &img, &hdr);
    if (answer == IMAGE_RESOURCE_RESTS) return JS_STEP_YIELD;
    st = img_state(ctx, el);
    /* "image request's image data", as core/image/bitmap_image.h's record: a JS value, so the bytes and their
       decode fork and park with the flow. A reply this engine could not measure goes to `broken` below, which
       holds no image data. */
    if (answer == IMAGE_RESOURCE_LOADED) {
        JS_SetPropertyStr(ctx, st, "bitmap", img);
        /* "If the resource type and data corresponds to a supported image format": THE NEXT TASK'S SECOND ARM
           — "Otherwise, if the user agent is able to determine image request's image's width and height, and
           image request is the CURRENT request, prepare image request for presentation given the img element
           and set image request's state to partially available."
           A pending request was upgraded to the current one above, so it is the current request here.
           Preparing it for presentation (§4.8.4.3.6) writes the preferred dimensions below.
           THEN THE LAST TASK, which is THIS task: §4.8.4.3.5 splits "the next task that is queued by the
           networking task source" from "the last task ... once the resource has been fetched" because a
           decoder consumes a body incrementally, and this seam is handed the WHOLE body in one delivery — so
           both tasks are this one and both run, in the standard's order. That is a property of a
           non-streaming fetch and not a shortcut: there is exactly one networking task, so it is both the next
           and the last. */
        /* §4.8.4.3.6's EXIF test is core/image/image_decoder.h's, as Chrome's ExtractDensityCorrectedSize; both
           sizes are kept in the encoded orientation, which img_density_corrected draws them in. */
        image_header_size_with_config(&hdr, false, false, &nat_w, &nat_h);
        st_set_num(ctx, st, "naturalWidth", nat_w);
        st_set_num(ctx, st, "naturalHeight", nat_h);
        if (hdr.has_preferred) {
            image_header_size_with_config(&hdr, true, false, &pref_w, &pref_h);
            st_set_num(ctx, st, "preferredWidth", pref_w);
            st_set_num(ctx, st, "preferredHeight", pref_h);
        }
        /* "Set image request to the COMPLETELY AVAILABLE state."
           PARTIALLY AVAILABLE IS PASSED THROUGH AND NOT WRITTEN, and that is a claim about observability
           rather than a step dropped. The two steps are separated by nothing that runs page code: this
           machine runs none, `img_queue_fire` only ENQUEUES a task, and no flow can be scheduled
           between two statements of one C activation — so a write of `partially available` here would be
           overwritten on the next line having been read by nobody, which is a dead store that reads as a
           meaningful transition. The state a page can observe is the one this leaves.
           IT BECOMES A REAL WRITE THE DAY THE DELIVERY IS INCREMENTAL, because then the two steps land in
           DIFFERENT networking tasks with the scheduler in between, and `partially available` is exactly what
           §4.8.3's `complete` and §15.4.2's second rule are meant to see while the rest of the body arrives. */
        img_state_set(ctx, el, st, HTML_IMAGE_COMPLETELY_AVAILABLE);
        /* NAMED RESIDUAL — §4.8.4.3.3 "The list of available images". WHAT IS NOT COVERED: the step between
           the two above, "Add the image to the list of available images using the key key, with the ignore
           higher-layer caching flag set", and with it §4.8.4.3.5's earlier lookup in that list. WHAT THE NEXT
           DIFF BUILDS: the list as an agent-wide map keyed by §4.8.4.3.3's key — the (URL, mode, origin)
           triple §4.8.4.3.5 composes — plus the cache-hit branch, which is the ONE place §4.8.4.3.5 spells
           "Set the current request's current pixel density to selected pixel density" and so is where the
           density below stops being the initial 1. HOW ITS ABSENCE SHOWS: two `img` elements with the same
           `src` issue two fetches instead of one, and the second fires `load` a task later than a browser
           would rather than synchronously off the cache. It is a CACHE, so its absence costs a request and
           never an answer. */
        /* "If maybe omit events is not set or previousURL is not equal to urlString, then fire an event named
           load at the img element." The maybe omit events flag is never set in this build — §4.8.4.3.2 sets it
           only for an element that ALLOWS AUTO-SIZES, which needs `loading=lazy` and `sizes=auto` and so is
           behind the same absent lazy-loading machinery — so the disjunction's first operand is true at every
           arrival here and the fire is unconditional. */
        img_queue_fire(ctx, el, "load");
        JS_FreeValue(ctx, st);
        return JS_STEP_DONE;
    }

    /* THE REMAINING TWO ARMS BOTH END HERE, and they are two arms rather than one because §4.8.4.3.5 words
       them separately: the supported-format arm's "Otherwise, if the user agent is able to determine that
       image request's image is CORRUPTED IN SOME FATAL WAY such that the image dimensions cannot be obtained,
       and image request is the current request: Abort the image request for image request. If maybe omit
       events is not set … fire an event named error", and the outer "Otherwise / The image data is not in a
       supported file format; the user agent must set image request's state to broken, abort the image request
       for the current request and the pending request, upgrade the pending request to the current request if
       image request is the pending request, and then … fire an event named error".
       THIS FILE DOES NOT ASK WHICH OF THE TWO A REPLY TOOK, and that is a decision rather than an omission:
       the two arms differ in no step this build can perform, so a flag distinguishing them would be written
       here and read nowhere.
       Both are written as `broken` because the state this file leaves an element in must be the one §4.8.3's
       `complete` and §15.4.2's rules read, and an element whose fetch settled is not `unavailable` — HTML
       §4.8.4.3 glosses `broken` as "the user agent … cannot even decode the image enough to get the image
       dimensions", which is precisely what both arms have just established. A pending request was upgraded
       above, as both arms say. */
    img_state_set(ctx, el, st, HTML_IMAGE_BROKEN);
    img_queue_fire(ctx, el, "error");
    JS_FreeValue(ctx, st);
    return JS_STEP_DONE;
}

static const JSTrampStepDef img_deliver_def = {
    sizeof(ImgDeliver), img_deliver_step, NULL, 0,
    .visit = img_deliver_visit,
    .algorithm = "HTML §4.8.4.3.5 Updating the image data — the fetch's processResponse",
    .steps = img_deliver_steps,
    .plain_rest = 1,
    .host_steps = 1   /* minted only as a resource reply's delivery */
};

/* ---- §4.8.4.3.5 "Updating the image data" ----------------------------------------------------------------- */

/* §4.8.4.3.5 from the step labeled "fetch the image": the image request is the current one (or the pending one when
   `as_pending`) of generation `started`, the request's fields are the ones the algorithm created it with, and
   `delay_load_event` is the algorithm's own. Takes `abs`. */
static void img_fetch_the_image(JSContext *ctx, JSValueConst elv, char *abs, int32_t started, bool as_pending,
                                const char *initiator, int cors, const char *referrer_policy,
                                bool delay_load_event);

/* The lazy load resumption steps record of an img (core/html/lazy_load.h): img_fetch_the_image's inputs but the
   delay, which is false for every deferred fetch. Owned. */
static JSValue img_resumption_steps(JSContext *ctx, const char *abs, int32_t started, bool as_pending,
                                    const char *initiator, int cors, const char *referrer_policy)
{
    JSValue r = JS_NewArray(ctx);

    CHECK(!JS_IsException(r), "§4.8.4.3.5: OOM recording an image's lazy load resumption steps");
    JS_DefinePropertyValueUint32(ctx, r, 0, JS_NewInt32(ctx, LAZY_LOAD_RESUME_IMG), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, r, 1, JS_NewString(ctx, abs), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, r, 2, JS_NewInt32(ctx, started), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, r, 3, JS_NewBool(ctx, as_pending), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, r, 4, initiator ? JS_NewString(ctx, initiator) : JS_NULL, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, r, 5, JS_NewInt32(ctx, cors), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, r, 6, JS_NewString(ctx, referrer_policy), JS_PROP_C_W_E);
    return r;
}

void html_image_lazy_load_resume(JSContext *ctx, JSValueConst el, JSValueConst steps)
{
    JSValue v;
    const char *u, *rp;
    char *abs;
    int32_t started = 0, cors = 0;
    bool as_pending, imageset;

    DCHECK(img_is(el) && JS_IsArray(steps), "an img's lazy load resumption steps were run for something that is not "
                                            "an img, or without the record img_resumption_steps builds");
    v = JS_GetPropertyUint32(ctx, steps, 1);
    u = JS_ToCString(ctx, v);
    JS_FreeValue(ctx, v);
    CHECK(u != NULL, "§4.8.4.3.5: OOM reading a deferred image request's address");
    abs = strdup(u);
    JS_FreeCString(ctx, u);
    CHECK(abs != NULL, "§4.8.4.3.5: OOM copying a deferred image request's address");
    v = JS_GetPropertyUint32(ctx, steps, 2);
    JS_ToInt32(ctx, &started, v);
    JS_FreeValue(ctx, v);
    v = JS_GetPropertyUint32(ctx, steps, 3);
    as_pending = JS_ToBool(ctx, v) > 0;
    JS_FreeValue(ctx, v);
    v = JS_GetPropertyUint32(ctx, steps, 4);
    imageset = JS_IsString(v);
    JS_FreeValue(ctx, v);
    v = JS_GetPropertyUint32(ctx, steps, 5);
    JS_ToInt32(ctx, &cors, v);
    JS_FreeValue(ctx, v);
    v = JS_GetPropertyUint32(ctx, steps, 6);
    rp = JS_ToCString(ctx, v);
    JS_FreeValue(ctx, v);
    CHECK(rp != NULL, "§4.8.4.3.5: OOM reading a deferred image request's referrer policy");
    img_fetch_the_image(ctx, el, abs, started, as_pending, imageset ? "imageset" : NULL, cors, rp, false);
    JS_FreeCString(ctx, rp);
}

/* THE REST OF THE ALGORITHM, WHICH THE STANDARD PUTS IN A MICROTASK — "Queue a microtask to perform the rest
 * of this algorithm, allowing the task that invoked this algorithm to continue", followed immediately by "If
 * another instance of this algorithm for this img element was started after this instance (even if it aborted
 * and is no longer running), then return", with the standard's own note: "Only the last instance takes effect,
 * to avoid multiple requests when, for example, the src, srcset, and crossorigin attributes are all set in
 * succession."
 * That pair is the whole reason the split exists, and dropping it is not a simplification: a bundle that writes
 * `img.crossOrigin = "anonymous"; img.src = u` would issue TWO requests for one image, and every one of them
 * would fire its own event at the element.
 * It runs none of the page's code, but selecting the source can read layout, so the microtask is a step machine
 * (below) and this is its tail: everything after the selection, given the generation the instance was started
 * at and the selected set, which it releases. */
static void img_update_rest_selected(JSContext *ctx, JSValueConst elv, int32_t started, ImageSourceSet ss,
                                     SolveWriteSite at)
{
    lxb_dom_element_t *el = element_of_value(elv);
    JSValue st;
    const char *selected;
    size_t selected_n = 0;
    char *abs = NULL;
    /* §4.8.4.3.5's INITIATOR, whose first consumer finally exists — core/fetch/fetch.h carried a note
       saying this field was absent "for want of a consumer", and Mixed Content §4.1's step 1.5 is that
       consumer. `imageset` is NOT upgraded, so an `<img srcset>` whose address is http on an https page is
       refused by step 7 where a plain `<img src>` is upgraded and loaded; the two differ, and stating this
       is the whole of what makes them differ correctly. */
    const char *initiator, *referrer_policy;
    bool as_pending;
    int i, cors;

    st = img_state(ctx, elv);


    /* EVERY IMAGE SOURCE IN THE SET IS AN ADDRESS THE BUNDLE SHIPPED, and only ONE of them is fetched. The
       others are what a browser at another device pixel ratio or another viewport requests from the same
       markup — which is CLAUDE.md §What-the-tool-produces exactly ("what the bundle CAN do but didn't"), so
       they reach the @H surface here even though no request is owed for them. Recorded BEFORE the policy checks
       below for the reason core/fetch/fetch.c records one before its own: a request a policy refuses is still a
       request the bundle can make. The selected one is recorded again at its own site and the surface dedupes
       on method+url, which is what makes stating it twice harmless rather than a second endpoint. */
    for (i = 0; i < ss.n; i++) {
        char *cand;
        JSValue uv;

        DCHECK(ss.items[i].url != NULL && ss.items[i].url[0] != '\0',
               "§4.8.4.3's source set holds an image source with no URL — §4.8.4.3.10 asserts a non-empty url "
               "for every candidate it appends and §4.8.4.3.8 appends a default source only when it is not the "
               "empty string, so an empty one here is one of those two disagreeing with its own assert");
        cand = img_url_absolute(ctx, ss.items[i].url, strlen(ss.items[i].url));
        if (!cand) continue;   /* HTML §2.4.2's failure: an address that is not one names no endpoint */
        /* Recorded as written, as fetch() records its input: the request class reads the URL parser's state at
           the attacker's bytes off that input (solver/solve_url.c). */
        uv = JS_NewString(ctx, ss.items[i].url);
        CHECK(!JS_IsException(uv), "§4.8.4.3.7: OOM naming an image candidate for the endpoint surface");
        endpoint_record_at(ctx, "GET", uv, NULL, 0, NULL, engine_prov_of_running_path(),
                           engine_driven_of_running_path(), EPD_IMAGE_ELEMENT, FETCH_CREDENTIALS_UNPLACED, at);
        JS_FreeValue(ctx, uv);
        free(cand);
    }

    /* AN ATTRIBUTE THE SELECTION DEPENDS ON WAS COMPOSED OUT OF UNKNOWN EXTERNAL INPUT, so which source this
       element selects is not a question any host can be asked. It is still a request the page makes: the SHAPE
       reaches the @H surface rather than disappearing, which is the same answer core/html/html_script.c gives
       an unknown `<script src>`. The image request is left at its current state — nothing was fetched, so
       nothing may claim to have been, and no event is fired for a decision that was never taken. */
    if (ss.undecided) {
        if (!JS_IsUndefined(ss.undecided_url))
            endpoint_record_at(ctx, "GET", ss.undecided_url, NULL, 0, NULL, engine_prov_of_running_path(),
                               engine_driven_of_running_path(), EPD_IMAGE_ELEMENT, FETCH_CREDENTIALS_UNPLACED, at);
        image_source_set_release(ctx, &ss);
        JS_FreeValue(ctx, st);
        return;
    }

    selected = ss.selected >= 0 ? ss.items[ss.selected].url : NULL;
    selected_n = selected ? strlen(selected) : 0;

    /* "If selected source is null: Set the current request's state to broken … Queue an element task … Change
       the current request's current URL to the empty string. If all of the following are true: the element has
       a src attribute or it uses srcset or picture; and maybe omit events is not set … then fire an event
       named error at the img element. Return."
       An `<img>` with no `src` at all therefore goes broken SILENTLY, which is what a browser does — the
       error is for an element that named a source and got nowhere. */
    if (!selected) {
        bool named_a_source = lxb_dom_element_has_attribute(el, (const lxb_char_t *)"src", 3) ||
                              img_uses_srcset_or_picture(el);
        img_state_set(ctx, elv, st, HTML_IMAGE_BROKEN);
        img_abort_both(ctx, st);
        st_set_str(ctx, st, "currentURL", "");
        if (named_a_source) img_queue_fire(ctx, elv, "error");
        image_source_set_release(ctx, &ss);
        JS_FreeValue(ctx, st);
        return;
    }

    /* "Let urlString be the result of encoding-parsing-and-serializing a URL given selected source, relative to
       the element's node document. If urlString is failure: … Set the current request's state to broken … fire
       an event named error at the img element. Return." */
    abs = img_url_absolute(ctx, selected, selected_n);
    if (!abs) {
        img_abort_both(ctx, st);
        img_state_set(ctx, elv, st, HTML_IMAGE_BROKEN);
        /* "Change the current request's current URL to SELECTED SOURCE" — the string that would not parse,
           not the empty string, which is the other failure arm's answer. */
        {
            JSValue s = JS_NewStringLen(ctx, selected, selected_n);
            CHECK(!JS_IsException(s), "§4.8.4.3.5: OOM keeping an unparseable image source");
            JS_SetPropertyStr(ctx, st, "currentURL", s);
        }
        img_queue_fire(ctx, elv, "error");
        image_source_set_release(ctx, &ss);
        JS_FreeValue(ctx, st);
        return;
    }
    /* THE SELECTED SOURCE HAS BEEN COPIED INTO `abs` AND IS NOT READ AGAIN, so the set is released here rather
       than at each return below it — `selected` points INTO the set and every read of that pointer is above
       this line, which is what the two assignments after the release keep true. */
    image_source_set_release(ctx, &ss);
    selected = NULL;
    selected_n = 0;

    /* "If the pending request is not null and urlString is the same as the pending request's current URL, then
       return." */
    {
        JSValue p = JS_GetPropertyStr(ctx, st, "pendingURL");
        const char *ps = JS_IsString(p) ? JS_ToCString(ctx, p) : NULL;
        bool same = ps != NULL && strcmp(ps, abs) == 0;

        if (ps != NULL) JS_FreeCString(ctx, ps);
        JS_FreeValue(ctx, p);
        if (same) {
            free(abs);
            JS_FreeValue(ctx, st);
            return;
        }
    }
    /* "If urlString is the same as the current request's current URL and the current request's state is
       partially available" is never reached: the reply is one networking task (img_deliver_step), so `partially
       available` is never written. */
    DCHECK(st_int(ctx, st, "state") != HTML_IMAGE_PARTIALLY_AVAILABLE,
           "an img element's current request is partially available, a state only an incremental delivery "
           "writes, so §4.8.4.3.5's partially-available arm has a case to take. BUILD it with that delivery");
    /* "Abort the image request for the pending request. Set image request to a new image request whose current
       URL is urlString. If the current request's state is unavailable or broken, then set the current request
       to image request. Otherwise, set the pending request to image request." */
    img_req_set(ctx, st, true, 0);
    JS_SetPropertyStr(ctx, st, "pendingURL", JS_NULL);
    as_pending = img_state_available(st_int(ctx, st, "state"));
    if (as_pending) {
        st_set_str(ctx, st, "pendingURL", abs);
        img_req_set(ctx, st, true, started);
    } else {
        st_set_str(ctx, st, "currentURL", abs);
        img_req_set(ctx, st, false, started);
        img_state_set(ctx, elv, st, HTML_IMAGE_UNAVAILABLE);
        img_forget_data(ctx, st);
    }

    /* THE ADDRESS AS THE @H SURFACE MUST SEE IT, recorded BEFORE the policy checks below for the reason
       core/fetch/fetch.c records one before its own: the endpoint is what the page's code COMPOSED, and a
       request a policy refuses is still a request the bundle can make. An image URL is not filtered out here
       on the grounds that images are static assets — CLAUDE.md §Attacker sources makes that a decision about
       what a RESOURCE turned out to be ("magic-byte + content-type, not URL suffix"), which is answered on the
       reply by solver/reply_decode.c and cannot be answered at the request. */
    {
        JSValue uv = JS_NewString(ctx, abs);
        CHECK(!JS_IsException(uv), "§4.8.4.3.5: OOM naming an image request for the endpoint surface");
        endpoint_record_at(ctx, "GET", uv, NULL, 0, NULL, engine_prov_of_running_path(),
                           engine_driven_of_running_path(), EPD_IMAGE_ELEMENT, FETCH_CREDENTIALS_UNPLACED, at);
        JS_FreeValue(ctx, uv);
    }

    /* The request's fields §4.8.4.3.5 sets as it creates it, ahead of the lazy branch, so a deferred fetch carries
       the element's state of that moment: the initiator, the crossorigin state and the referrer policy. */
    initiator = img_uses_srcset_or_picture(el) ? "imageset" : NULL;
    cors = cors_settings_attribute_state(el);
    referrer_policy = referrer_policy_attribute_keyword(el);
    JS_FreeValue(ctx, st);
    /* "If the will lazy load element steps given the img return true: Set the img's lazy load resumption steps to
       the rest of this algorithm starting with the step labeled fetch the image. Start intersection-observing a
       lazy loading element for element. Return." Otherwise delay load event ("true if the img's lazy loading
       attribute is in the Eager state, or if scripting is disabled for the img") is true. */
    if (lazy_load_will_lazy_load(el)) {
        lazy_load_defer(ctx, elv, img_resumption_steps(ctx, abs, started, as_pending, initiator, cors,
                                                       referrer_policy));
        free(abs);
        return;
    }
    img_fetch_the_image(ctx, elv, abs, started, as_pending, initiator, cors, referrer_policy, true);
}

static void img_fetch_the_image(JSContext *ctx, JSValueConst elv, char *abs, int32_t started, bool as_pending,
                                const char *initiator, int cors, const char *referrer_policy,
                                bool delay_load_event)
{
    lxb_dom_element_t *el = element_of_value(elv);
    JSValue st = img_state(ctx, elv);
    CspRequestMetadata csp_meta;

    /* "Let request be the result of creating a potential-CORS request given urlString, `image`, and the current
       state of the element's crossorigin content attribute" … "Fetch request."
       WHAT THIS ENGINE MAY DECIDE ABOUT THAT REQUEST AND WHAT IT MAY NOT. Fetch §4.1 "Main fetch" step 7 —
       "If should request be blocked due to a bad port, should fetching request be blocked as mixed content,
       should request be blocked by Content Security Policy, or should request be blocked by Integrity Policy
       Policy returns blocked, then set response to a network error" — runs HERE, in the engine, because a
       policy is the DOCUMENT's. §4.8.4.3.5 creates the request
       with the `image` DESTINATION, and CSP §6.8.1 "Get the effective directive for request" is the switch on
       that destination which answers `img-src`, so naming the destination is the whole of what this call site
       has to get right for the right directive to govern the check. The CORS mode is
       NOT decided here: SECURITY.md puts SOP/CORS/credentials behind the trusted zone's `safeFetch`, which is
       the one chokepoint that may see a cross-origin body, so the mode crosses as the request it is and the
       zone answers it. */
    /* FETCH §2.2.5's TWO METADATA FIELDS, UNSTATED — and that is a claim about §4.8.4.3.5, not a gap. This
       algorithm builds its request with "creating a potential-CORS request given urlString, `image`, and the
       current state of the element's crossorigin content attribute" and sets nothing else on it: neither
       `nonce`, `integrity` nor `parser metadata` appears anywhere in §4.8.4 "Images", and an `img` element
       carries no such content attribute for one to be read from. So all three fields are §2.2.5's initial
       empty string, which CSP reads as an ANSWER — §6.7.2.3 step 2 refuses an empty nonce — rather than as a
       value this call site failed to plumb. §6.7.1.1's parser-metadata arm is unreachable from here either
       way: its step 1 gates the whole algorithm on a SCRIPT-LIKE destination, and `image` is not one.
       THE DISJUNCTION AND THE URL PARSE ARE NO LONGER WRITTEN HERE: they were one of FOUR hand-written copies
       of §4.1 step 7, and core/fetch/fetch.h's fetch_main_blocked is the one component they collapsed into.
       What this site still states is what only it knows — the destination §4.8.4.3.5 creates the request with,
       and the metadata that algorithm sets. */
    csp_meta = csp_request_metadata_unstated();
    /* FETCH §4.1 "Main fetch" STEP 6, WHICH RUNS BEFORE STEP 7 BECAUSE THAT IS THE ORDER THE TWO STEPS ARE
       IN. `image` is one of the three destinations Mixed Content §4.1 upgrades, so this is one of the few
       sites where the step does anything at all. THE ADDRESS IT RETURNS REPLACES `abs` FOR EVERYTHING
       DOWNSTREAM — the step-7 check below, the request handed to the host, and the address the reply's own
       delivery names. There is ONE variable and it is overwritten here, because judging the old address and
       fetching the new one (or the reverse) is the defect core/fetch/fetch.h describes: nothing crashes, and
       the only trace is this element firing `error` where a browser fires `load`. */
    fetch_main_report_csp(ctx, abs, /*destination*/ "image", csp_meta);   /* §4.1 step 4, before step 6 */
    {
        char *up = fetch_main_upgrade(ctx, abs, /*destination*/ "image", initiator);
        if (up) { free(abs); abs = up; }
    }
    /* §4.8.4.3.5 creates its request with "creating a potential-CORS request given urlString, `image`, and
       the current state of the element's crossorigin content attribute", and HTML §2.5.1 answers a MODE out
       of that third operand exactly as it answers the destination out of the second — so this states the mode
       the algorithm names rather than a default, which §4.1 step 7's Integrity Policy disjunct reads. */
    if (fetch_main_blocked(ctx, abs, /*destination*/ "image", csp_meta,
                           cors_potential_request_mode(cors))) {
        /* A blocked request is a NETWORK ERROR, which is "no data could be obtained" — §4.8.4.3's own gloss on
           the broken state — so it takes the same arm the delivery does, without ever owing the host a reply. */
        /* §4.8.4.3.5's last arm for a network error: "set image request's state to broken, abort the image
           request for the current request and the pending request, upgrade the pending request to the current
           request if image request is the pending request". */
        if (as_pending) img_upgrade_pending(ctx, st);
        img_req_set(ctx, st, false, 0);
        img_state_set(ctx, elv, st, HTML_IMAGE_BROKEN);
        img_queue_fire(ctx, elv, "error");
        free(abs);
        JS_FreeValue(ctx, st);
        return;
    }

    {
        JSValueConst data[4];
        JSValue deliver, uv, gv;
        FetchRequest req = {0};

        uv = JS_NewString(ctx, abs);
        CHECK(!JS_IsException(uv), "§4.8.4.3.5: OOM keeping an image request's address for its reply");
        gv = JS_NewInt32(ctx, started);
        data[0] = elv;
        data[1] = uv;
        data[2] = gv;
        data[3] = JS_NewBool(ctx, as_pending);
        DCHECK(g_deliver_stepid >= 0, "an image request was issued before §4.8.3 registered its delivery");
        deliver = JS_NewStepClosure(ctx, g_deliver_stepid, 1, 4, data);
        CHECK(!JS_IsException(deliver), "§4.8.4.3.5: OOM allocating an image reply's processResponse steps");
        /* §4.8.4.3.5 creates the request and never sets a method, so it is Fetch §2.2.5 "Requests"'s `GET`.
           STATED, because the reply seam is keyed on the (method, url) pair and a park that does not say is a
           park the host's join cannot list.
           §4.8.4.3.5's "If the element USES SRCSET OR PICTURE, set request's INITIATOR to `imageset`" IS
           STATED NOW, above and on the record, and this note is the sentence that promised it. It said the
           field was not carried "because it has no reader in this engine … so it arrives with its first
           consumer", naming service workers and §4.8.4.3.13 as the readers this engine lacks — and the
           consumer that turned up is neither: Mixed Content §4.1's step 1.5 exempts an `imageset` image from
           the upgrade, so the field decides whether THIS request's address is rewritten. The rule held and
           the reader was not one of the two it guessed at, which is the ordinary way that sentence comes
           true. */
        /* …AND THE DESTINATION IS THAT SENTENCE COMING TRUE FOR THE FIELD BESIDE IT. §4.8.4.3.5's step is "Let
           request be the result of creating a potential-CORS request given urlString, `image`, and the current
           state of the element's crossorigin content attribute", and §2.5.1 "Terminology"'s create a
           potential-CORS request returns "a new request whose URL is url, destination is destination" — so
           that second operand IS Fetch §2.2.5 "Requests"' destination. Its reader is the trusted zone's CORB
           class, which asks only whether the destination is SCRIPT-LIKE; `image` is not, so this reply is data,
           and that is an answer this park states rather than a question it leaves to a default. */
        req.method = "GET";
        req.url = abs;
        req.destination = "image";
        req.initiator_type = "img";
        /* …AND §4.8.4.3.5's INITIATOR ON THE RECORD, so the park's own step 6 asks the identical question of
           the identical request rather than re-reading the element. */
        req.initiator = initiator;
        /* …AND THE THIRD FIELD THAT SAME SENTENCE STATES. §4.8.4.3.5's step is "creating a potential-CORS
           request given urlString, `image`, and the current state of the element's crossorigin content
           attribute", and HTML §2.5.1 "Terminology"'s create a potential-CORS request answers a CREDENTIALS
           MODE out of that third operand exactly as it answers the destination out of the second — "Let
           credentialsMode be `include`", then "If corsAttributeState is Anonymous, set credentialsMode to
           `same-origin`".
           SO A BARE `<img src>` IS `include`, WHICH IS THE ANSWER A CONSTANT HERE WOULD HAVE GOT WRONG. No
           CORS is the missing value default, §2.5.1 names only Anonymous, and a plain image therefore carries
           cookies in a real browser — so writing §2.2.5's `same-origin` default at this site would have been
           a fabricated fact about every image this engine fetches, and the trusted zone would have decided
           the credential question from it. The attribute is READ rather than assumed for the same reason
           §4.8.4.3.5 lists `crossorigin` among the attributes whose change re-runs this algorithm. */
        req.credentials = cors_potential_request_credentials(cors);
        /* …AND §2.5.1's MODE, its third output, from the same state — see cors_settings_attribute.h for why
           the two are separate entries rather than one call answering both. */
        req.mode = cors_potential_request_mode(cors);
        /* Fetch §2.2.5's "client", and HTML §4.8.4.3.5's "Set request's referrer policy to the current state of
           element's referrerpolicy attribute". */
        req.referrer = "client";
        req.referrer_policy = referrer_policy;
        /* resolved from a source string; an undecided source records its shape and parks nothing */
        req.address = FETCH_ADDRESS_CONCRETE;
        req.headers = NULL;
        req.body = NULL;
        req.body_len = 0;
        /* THE SAME VALUE §4.1 STEP 7 WAS ASKED WITH, on the request — so the park's own step 7 asks the
           identical question of the identical request rather than re-deriving §4.8.4.3.5's answer. */
        req.metadata = csp_meta;
        /* …AND IT IS OWED TO §4.8.4.3.5's OWN completion steps, WHICH IS WHAT THE PARK KIND SAYS AND WHAT
           `fetch_owe` COULD NOT. That door parks FLOW_PENDING_RESOLVE — Fetch §5.6 "Fetch methods"' `fetch()`,
           whose delivery compiles a JavaScript-typed reply as a CLASSIC program, because a reply a page holds
           as DATA is one nothing in the browser will ever compile and CLAUDE.md §Solver requires the solver
           to. An image's reply is never that: §4.8.4.3.5 decodes it, or fires `error` at the element, and
           there is no arm of it that runs anything. NOTHING LOUD STOOD UNDER THIS — CORB is asked of
           SCRIPT-LIKE destinations only and `image` is not one, so a server
           answering an `<img>` request with `Content-Type: text/javascript` had those bytes queued as a
           program, which is the threat model CORB exists for arriving through the engine's own register.
           IT IS THE `<link>` DEFECT'S SIBLING AND LANDED WITH IT: core/html/html_link.c's two types are the
           measured instance (a `modulepreload`'s ES module compiled classic and aborted the run) and this is
           the same question asked the same way at the second site. See solver/pending.h's
           FLOW_PENDING_RESOURCE. Everything `fetch_owe` ran before the provider, `pending_park_request` runs
           at the consumer; the destination ENUMERATION is asserted at the new entry. */
        engine_pending_resource_url(ctx, deliver, &req);
        /* "If delay load event is true": the request's slot was named with no delay, and its fetch now holds one
           until it ends. */
        if (delay_load_event) {
            const char *dk = as_pending ? "pendingDelay" : "currentDelay";
            JSValue held = JS_GetPropertyStr(ctx, st, dk);

            DCHECK(JS_IsNull(held), "an image request's fetch was issued while its slot still held the delay of "
                                    "the fetch it replaced; img_req_set lowers it when the slot is renamed");
            JS_FreeValue(ctx, held);
            JS_SetPropertyStr(ctx, st, dk, document_load_event_delay_raise(ctx, lxb_dom_interface_node(el)));
        }
        JS_FreeValue(ctx, deliver);
        JS_FreeValue(ctx, uv);
        JS_FreeValue(ctx, gv);
    }
    free(abs);
    JS_FreeValue(ctx, st);
    return;
}

/* The microtask itself. "If another instance of this algorithm for this img element was started after this
   instance (even if it aborted and is no longer running), then return" is asked first. The selection's one
   layout read (§4.8.4.3.11 step 3.3's concrete object size width, for an `img` that allows auto-sizes and is
   being rendered) is asked ahead of it on the job the state owns, so a wide box rests; no other `img` asks any
   layout. argv = [the element's wrapper, the
   generation, the page write that started the instance as its frame count and its path as a BigInt, the speculative
   parser that found the element (engine_speculative_at)]. */
#define IMG_UPDATE_STAGES(X) \
    X(IMGU_SELECT, "HTML §4.8.4.3.5 Updating the image data — the microtask's selection of an image source " \
                   "(§4.8.4.3.7), its layout asked under one resting drive per activation")
enum { IMG_UPDATE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const img_update_steps[] = { IMG_UPDATE_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr  hdr;   /* FIRST — the driver writes the def and the operand bounds through it */
    LayoutJob *job;   /* owned, declared through layout_job_step_ops; NULL before the first activation */
} ImgUpdate;

static void img_update_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    ImgUpdate *s = stp;

    v->tree(ctx, (void **)&s->job, NULL, 0, &layout_job_step_ops);
}

/* §4.8.4.3.11 step 3.3 for an img that allows auto-sizes: whether it is being rendered, and its concrete object size's
   width where it is. A LayoutJobRun. */
typedef struct {
    lxb_dom_element_t *el;
    bool               rendered;
    CssPx              width;
} ImgAutoSize;

static bool img_auto_size_run(JSContext *ctx, void *arg, LayoutJobDrive *d)
{
    ImgAutoSize *a = arg;

    (void)ctx; (void)d;
    if (!element_view_box_tests_ask(lxb_dom_interface_node(a->el))) return false;
    a->rendered = element_view_has_box(lxb_dom_interface_node(a->el));
    return !a->rendered || used_value_content_ask(a->el, false, &a->width);
}

static int img_update_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    ImgUpdate *s = stp;
    JSValueConst elv = step_arg(&s->hdr, 0);
    lxb_dom_element_t *el = element_of_value(elv);
    int32_t started = 0;
    SolveWriteSite at = { 0, 0 };
    ImageSourceSet ss;
    CssPx px;
    JSValue st;
    int64_t speculative = ENGINE_NOT_SPECULATED;
    bool auto_sized = false;
    int rc;

    (void)cb_result; (void)out_cb; (void)out_argc;
    STEP_DISPATCH(IMG_UPDATE_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(IMGU_SELECT);
    DCHECK(el != NULL && img_is_node(lxb_dom_interface_node(el)),
           "§4.8.4.3.5's microtask continuation was queued for something that is not an img element");
    JS_ToInt32(ctx, &started, step_arg(&s->hdr, 1));
    st = img_state(ctx, elv);
    /* "If another instance of this algorithm for this img element was started after this instance … return." */
    if (st_int(ctx, st, "gen") != started) {
        JS_FreeValue(ctx, st);
        return JS_STEP_DONE;
    }
    JS_FreeValue(ctx, st);
    if (image_source_set_allows_auto_sizes(el)) {
        ImgAutoSize a = { .el = el };

        if (s->job == NULL) s->job = layout_job_take();
        rc = layout_job_activate(ctx, &s->hdr, s->job, img_auto_size_run, &a);
        if (rc) return rc;
        layout_job_release(s->job);
        s->job = NULL;
        auto_sized = a.rendered;
        px = a.width;
    }
    /* "Let selected source and selected pixel density be the URL and pixel density that results from SELECTING
       AN IMAGE SOURCE" — §4.8.4.3.7, whose first step updates the source set (§4.8.4.3.9) and whose grammar and
       choice are core/html/image_source_set.h's whole problem. IT IS ASKED FOR EVERY `img` AND NOT ONLY FOR ONE
       THAT USES SRCSET OR PICTURE, which is the standard's own shape and is why this file no longer reads the
       `src` attribute for itself: for an element with a bare `src`, §4.8.4.3.9 sets default source to that
       attribute's value, §4.8.4.3.8 step 4 appends it (there is no 1x and no width descriptor to stop it) and
       §4.8.4.3.12 gives it a 1x — the same single candidate the hand-written branch produced, out of the
       algorithm that is defined to produce it rather than out of a second one that agreed with it.
       THE SELECTED PIXEL DENSITY IS STILL NOT CARRIED, AND THE REASON IS NOW THE STANDARD'S RATHER THAN THIS
       BUILD'S. It used to be that the density "is only ever read back by the density-corrected natural
       dimensions — a decoded image's, which this agent has none of"; those dimensions exist now
       (core/image/image_decoder.h), so that argument is retired. What replaces it is a fact about §4.8.4.3.5
       itself: the algorithm states "Set the current request's CURRENT PIXEL DENSITY to selected pixel
       density" in exactly ONE place, the branch taken when §4.8.4.3.3's list of available images HITS, and
       the fetch branch below states no such assignment at all. So an image this agent fetches keeps the
       current pixel density at §4.8.4.3's own initial value — "Each image request has a current pixel
       density, which must INITIALLY BE 1" — and img_density_corrected divides by that 1. Writing the selected
       density here instead would be performing a step §4.8.4.3.5 does not contain.
       NAMED RESIDUAL. WHAT IS NOT COVERED: an element whose selected source carries a non-1x density
       descriptor (`srcset="a@2x.png 2x"`) reports natural dimensions 2x larger than a browser does. WHAT THE
       NEXT DIFF BUILDS: §4.8.4.3.3's list of available images, whose cache-hit branch is where §4.8.4.3.5
       DOES state the assignment and is therefore where the density stops being 1. HOW ITS ABSENCE SHOWS:
       `naturalWidth` on a 2x srcset image answers the file's pixel count rather than half of it. */
    image_source_set_select(ctx, el, auto_sized ? &px : NULL, &ss);
    JS_ToInt32(ctx, &at.frames, step_arg(&s->hdr, 2));
    rc = JS_ToBigUint64(ctx, &at.path, step_arg(&s->hdr, 3));
    DCHECK(rc == 0 && at.frames >= 0, "§4.8.4.3.5's microtask carries no write site — html_image_update queues "
                                      "the element, the generation and the write, in that order");
    JS_ToInt64(ctx, &speculative, step_arg(&s->hdr, 4));
    engine_speculative_begin(speculative);
    img_update_rest_selected(ctx, elv, started, ss, at);
    engine_speculative_end();
    return JS_STEP_DONE;
}

static const JSTrampStepDef img_update_def = {
    sizeof(ImgUpdate), img_update_step, NULL, 0,
    .visit = img_update_visit,
    .algorithm = "HTML §4.8.4.3.5 Updating the image data — the microtask that performs the rest of the algorithm",
    .steps = img_update_steps
};

void html_image_update(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue wrap, st, fn, gv, fv, pv;
    JSValueConst data[5];
    SolveWriteSite at;
    int32_t gen;
    const char *selected;
    size_t selected_n = 0;

    if (!img_is_node(lxb_dom_interface_node(el))) return;
    DCHECK(g_ready, "an img element's data was updated before §4.8.3 was declared");

    /* STEP 1: "If the element's node document is not fully active: Continue running this algorithm IN PARALLEL.
       Wait until the element's node document is fully active. … Queue a microtask to continue this algorithm."
       The wait ends when a Document that is not fully active becomes fully active, and the documents that reach
       this line and are not — a `DOMParser` document, an `<iframe>`'s after it was removed — are documents no
       step of this engine ever makes fully active, so the wait is the whole of what happens to them. That is
       also the answer a browser gives: `new DOMParser().parseFromString(…)`'s images do not load. */
    if (!img_document_fully_active(ctx, el)) return;

    /* STEP 2: "If the user agent cannot support images, or its support for images has been disabled, then abort
       the image request … set the current request's state to unavailable … and return."
       NOT TAKEN, AND THAT IS THE DESIGN DECISION THIS FILE IS ABOUT. This agent supports images: it fetches
       them, keeps their image requests, and fires their events. What it has no DECODER for is the pixels, and
       the standard already has an arm for a resource whose data is in no supported format — the one the reply
       lands in. Taking this exit instead would issue no request and fire no event, which deletes both an
       endpoint the page named and the auto-firing sink an `onerror` is. */

    wrap = node_wrap(ctx, lxb_dom_interface_node(el));
    st = img_state(ctx, wrap);
    /* "Let previousURL be the current request's current URL." It is read only by the maybe omit events
       comparisons, and that flag is never set in this build (see img_deliver_step), so nothing is kept: a variable
       whose every reader is behind a condition that cannot hold is a value nobody has. */

    /* STEPS 3-5: "Let selected source be null and selected pixel density be undefined. If the element does not
       use srcset or picture and it has a src attribute specified whose value is not the empty string, then set
       selected source to the value of the element's src attribute and set selected pixel density to 1.0. Set
       the element's LAST SELECTED SOURCE to selected source." */
    selected = img_uses_srcset_or_picture(el) ? NULL : img_attr(el, "src", &selected_n);
    DCHECK(selected == NULL || selected_n > 0,
           "img_attr answered a zero-length `src` value — emptiness has exactly one spelling in this file and "
           "img_attr is where it is made NULL");
    if (selected) {
        JSValue s = JS_NewStringLen(ctx, selected, selected_n);
        CHECK(!JS_IsException(s), "§4.8.4.3.5: OOM keeping an img element's last selected source");
        JS_SetPropertyStr(ctx, st, "lastSelected", s);
    } else {
        JS_SetPropertyStr(ctx, st, "lastSelected", JS_NULL);
    }

    /* STEP 6: "If selected source is not null: Let urlString be … Let key be a tuple … If THE LIST OF AVAILABLE
       IMAGES contains an entry for key: … fire an event named load … Abort the update the image data
       algorithm."
       THE LIST IS EMPTY IN THIS BUILD AND THAT IS DERIVED, NOT MISSING. §4.8.4.3.5 adds to it in exactly one
       place — "Add the image to the list of available images using the key key" in the supported-file-format
       arm of the reply — and no reply of this agent reaches that arm, so a lookup can never hit and the whole
       of step 6 is a URL parse whose result is discarded. Nothing is stubbed for it, and the day a decoder
       lands, §4.8.4.3.3 "The list of available images" is built with the arm that fills it. */

    /* "QUEUE A MICROTASK to perform the rest of this algorithm, allowing the task that invoked this algorithm
       to continue." The generation is bumped HERE, at the start of the instance, because what the continuation
       asks is whether another instance was started AFTER it. The page write that started this instance (the
       `src` assignment, an insertion) goes with it: the request the rest makes is that write's, and the
       microtask runs under no page frame. */
    gen = st_int(ctx, st, "gen") + 1;
    st_set_int(ctx, st, "gen", gen);
    at = solve_write_site_here(ctx);
    gv = JS_NewInt32(ctx, gen);
    fv = JS_NewInt32(ctx, at.frames);
    pv = JS_NewBigUint64(ctx, at.path);
    CHECK(!JS_IsException(pv), "§4.8.4.3.5: OOM carrying the write that started the algorithm");
    data[0] = wrap;
    data[1] = gv;
    data[2] = fv;
    data[3] = pv;
    data[4] = JS_NewInt64(ctx, engine_speculative_at());   /* a Number, which holds no reference */
    fn = JS_NewCFunction2(ctx, NULL, "imageUpdateTheRest", 5, JS_CFUNC_step, g_update_stepid);
    CHECK(!JS_IsException(fn), "§4.8.4.3.5: OOM allocating the microtask the rest of the algorithm runs in");
    JS_EnqueueCallJob(ctx, fn, 5, data);   /* a MICROTASK, which is what the standard queues */
    JS_FreeValue(ctx, fn);
    JS_FreeValue(ctx, gv);
    JS_FreeValue(ctx, fv);
    JS_FreeValue(ctx, pv);
    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrap);
}

/* ---- §4.8.4.3.2 "Reacting to DOM mutations" --------------------------------------------------------------- */

/* WHICH `img` ELEMENTS A `source` ELEMENT'S MUTATION IS RELEVANT TO, which §4.8.4.3.9's own closing note
   answers rather than §4.8.4.3.2: "Each img element independently considers its PREVIOUS SIBLING source
   elements plus the img element itself for selecting an image source … [ignoring] source elements that are
   FOLLOWING SIBLINGS of the relevant img element." So a mutated `source` is relevant to exactly the `img`
   elements that come AFTER it under the same `picture` parent — one `<picture>` may hold several, and each of
   them selects out of a different prefix of the child list.
   A `source` OUTSIDE a `picture` is §4.8.2 "The source element"'s media-element source and is nobody's image
   candidate; it reaches this function and leaves it, which is why the parent test is here rather than at the
   call sites. (This said §4.8.12, which is "The map element" — the same mis-citation media_element.c carried
   at eight sites and a6724092 repaired there; the title travels with the number so the next reader can see a
   mismatch instead of trusting one.) */
static void img_source_mutated(JSContext *ctx, lxb_dom_element_t *src)
{
    lxb_dom_node_t *parent = lxb_dom_interface_node(src)->parent;
    lxb_dom_node_t *n;

    if (!parent || parent->type != LXB_DOM_NODE_TYPE_ELEMENT ||
        !lxb_html_tree_node_is(parent, LXB_TAG_PICTURE))
        return;
    for (n = lxb_dom_interface_node(src)->next; n; n = n->next)
        if (img_is_node(n)) html_image_update(ctx, lxb_dom_interface_element(n));
}

void html_image_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local)
{
    const lxb_dom_node_t *n = lxb_dom_interface_node(el);

    /* A content attribute is the HTML namespace's; a `foo:src` is a different attribute entirely. */
    if (ns && *ns) return;
    DCHECK(local != NULL, "§4.8.4.3.2 was asked about an attribute change with no attribute name");
    /* "The element's parent is a picture element and A SOURCE ELEMENT THAT IS A PREVIOUS SIBLING has its
       srcset, sizes, media, type, width or height attributes set, changed, or removed." SIX names, and they are
       not the img's six: `media` and `type` are §4.8.4.3.9's own two conditions on a `source`, and `width` and
       `height` are the ones its step 9 reads for the dimension attribute source. */
    if (n && n->type == LXB_DOM_NODE_TYPE_ELEMENT && lxb_html_tree_node_is(n, LXB_TAG_SOURCE)) {
        if (strcmp(local, "srcset") && strcmp(local, "sizes") && strcmp(local, "media") &&
            strcmp(local, "type") && strcmp(local, "width") && strcmp(local, "height"))
            return;
        img_source_mutated(ctx, el);
        return;
    }
    if (!img_is_node(n)) return;
    /* The img HTML element attribute change steps' last: "If localName is not loading, or oldValue and value are
       in the same lazy loading attribute state, or value is not in the Eager state, then return", then the
       resumption steps run. While an img holds resumption steps its attribute has been Lazy since they were set
       (a change to Eager clears them here), so an Eager value now is a change of state. */
    if (!strcmp(local, "loading")) {
        if (!lazy_loading_attribute_is_lazy(el)) {
            JSValue w = element_wrap(ctx, el);

            lazy_load_resume(ctx, w);
            JS_FreeValue(ctx, w);
        }
        return;
    }
    /* "The element's src, srcset, width, or sizes attributes are set, changed, or removed", plus "The element's
       crossorigin attribute's state is changed" and "The element's referrerpolicy attribute's state is
       changed". `width` is in the list because it feeds the auto-sizes machinery §4.8.4.3.9 reads, and it
       counts as a relevant mutation whether or not this build acts on the rest of that sentence. */
    if (strcmp(local, "src") && strcmp(local, "srcset") && strcmp(local, "width") &&
        strcmp(local, "sizes") && strcmp(local, "crossorigin") && strcmp(local, "referrerpolicy"))
        return;
    html_image_update(ctx, el);
}

/* Whether the algorithm was ever begun for `el`. */
static bool img_was_updated(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue wrap = node_wrap(ctx, lxb_dom_interface_node(el)), st = img_state(ctx, wrap);
    const bool updated = st_int(ctx, st, "gen") > 0;

    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrap);
    return updated;
}

void html_image_adopted(JSContext *ctx, lxb_dom_element_t *el)
{
    if (!img_is_node(lxb_dom_interface_node(el))) return;
    if (lxb_dom_element_has_attribute(el, (const lxb_char_t *)"src", 3) || img_uses_srcset_or_picture(el))
        html_image_update(ctx, el);
}

void html_image_inserted(JSContext *ctx, lxb_dom_element_t *el)
{
    const lxb_dom_node_t *n = lxb_dom_interface_node(el);

    /* An inserted `source` changes which candidates every `img` after it in the same `picture` selects from. */
    if (n && n->type == LXB_DOM_NODE_TYPE_ELEMENT && lxb_html_tree_node_is(n, LXB_TAG_SOURCE)) {
        img_source_mutated(ctx, el);
        return;
    }
    if (!img_is_node(n)) return;
    /* HTML §4.8.3 The img element, the insertion steps: "If insertedNode's parent is a picture element, then, count this as a
       relevant mutation for insertedNode." Any other place an image is moved to leaves its data as it is. An element a parse created
       is updated here for the first time, since no attribute change steps ran for it. */
    if (!(n->parent->type == LXB_DOM_NODE_TYPE_ELEMENT && lxb_html_tree_node_is(n->parent, LXB_TAG_PICTURE)) &&
        img_was_updated(ctx, el))
        return;
    html_image_update(ctx, el);
}

void html_image_parsed(JSContext *ctx, lxb_dom_node_t *root)
{
    lxb_dom_node_t *n;

    DCHECK(root != NULL, "§4.8.4.3.2's parsed-tree walk was given no tree to walk");
    DCHECK(g_ready, "a parsed tree reached §4.8.4.3.2 before html_image_declare ran");
    /* SHADOW-INCLUDING, for the reason core/html/media_element.c's walk is: a `<template shadowrootmode>` has
       by now become a shadow root whose children are in the tree and are not reachable by the ordinary walk. */
    for (n = root; n; n = shadow_root_next_in_shadow_including(ctx, n, root)) {
        if (!img_is_node(n)) continue;
        /* PRESENCE, NOT VALUE — `<img src="">` IS an element that named a source, and §4.8.4.3.5's null-source
           arm is where the empty string is answered, with the `error` event a browser fires for it. An element
           with no `src` and no `srcset` AND NO `picture` PARENT has nothing to update and is skipped so a parse
           of a document full of `<img alt>` placeholders queues nothing.
           THE PARENT IS PART OF THE TEST because §4.8.4.3 makes it part of the question: an element "uses
           srcset or picture … if it has a srcset attribute specified OR IF IT HAS A PARENT THAT IS A PICTURE
           ELEMENT", so `<picture><source srcset=a><img alt=x></picture>` selects a real source out of a
           `source` sibling while carrying neither attribute itself. Testing only the two attributes skipped
           exactly the markup this component was built for. */
        if (!lxb_dom_element_has_attribute(lxb_dom_interface_element(n), (const lxb_char_t *)"src", 3) &&
            !img_uses_srcset_or_picture(lxb_dom_interface_element(n)))
            continue;
        html_image_update(ctx, lxb_dom_interface_element(n));
    }
}

/* ---- §4.8.3's members ------------------------------------------------------------------------------------- */

static JSValue img_state_of(JSContext *ctx, JSValueConst this_val, const char *member)
{
    if (!img_is(this_val))
        return JS_ThrowTypeError(ctx, "%s called on something that is not an img element", member);
    return img_state(ctx, this_val);
}

/* "The naturalWidth and naturalHeight getter steps are: If the image is not available, then return 0. Return
   the respective component of the image's density-corrected natural width and height, in CSS pixels." */
static JSValue js_img_natural(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue st = img_state_of(ctx, this_val, magic == 0 ? "naturalWidth" : "naturalHeight");
    double w = 0.0, h = 0.0;
    bool have;

    if (JS_IsException(st)) return st;
    have = img_density_corrected(ctx, st, true, &w, &h);
    JS_FreeValue(ctx, st);
    if (!have) return JS_NewInt32(ctx, 0);                         /* step 1 */
    /* Step 2, WHICH IS NOW A READ. The crash that stood here said the density-corrected natural dimensions
       "are a decoded image's, and this agent has no image decoder, so no image request of it can be
       available" — the second clause was true of this build and the FIRST was not, which is the whole of what
       core/image/image_decoder.h changes: §4.8.4.3.5's supported-format arm is conditioned on determining an
       image's WIDTH AND HEIGHT and never on decoding it, and those two numbers are stated in the header of
       every format that arm now accepts.
       "IN CSS PIXELS" is what the division by the current pixel density produces, and it is done once for all
       three readers of these numbers in img_density_corrected.
       THE IDL TYPE IS `unsigned long`, so the double crosses through the ordinary integral conversion rather
       than being returned as a float: §4.8.3 declares `readonly attribute unsigned long naturalWidth`. */
    return JS_NewInt32(ctx, (int32_t)(magic == 0 ? w : h));
}

/* §4.8.3's "TO DETERMINE THE DIMENSIONS of an img element image", all three steps, and the ONE algorithm both
 * `width` and `height` are stated over: "The width getter steps are to return the width of this's dimensions"
 * and the same sentence for `height`.
 *   1. "If image is BEING RENDERED, then return its RENDERED WIDTH AND HEIGHT, in CSS pixels."
 *   2. "If image is AVAILABLE and has density-corrected natural width and height, then return its
 *      density-corrected natural width and height, in CSS pixels."
 *   3. "Return a width of 0 and a height of 0."
 * BEING RENDERED IS "has any associated CSS layout boxes", which core/dom/element_view.h states is the ONE
 * predicate CSSOM VIEW §6's "associated box" and HTML's "being rendered" are two names for — so step 1 is
 * `element_view_has_box` and not a second test.
 * THE RENDERED WIDTH IS THE CONTENT EXTENT, which is why this asks `used_value_content_px` and not
 * `used_value_px`. The two differ under `box-sizing: border-box`, where css-sizing §5 makes the exposed used
 * value the BORDER box's; what an image is RENDERED at is the box its content is drawn into, which css-images-3
 * §4.5 "Sizing Objects: the object-fit property" calls the concrete object size and defines under the initial
 * `fill` as "the element's used width and height". `* { box-sizing: border-box }` is on most of the modern web,
 * so the difference is not a corner.
 * THE ANSWER CROSSES THROUGH viewport.h's ONE SEAM. A used width whose containing-block chain bottoms out in
 * the initial containing block carries that fact (core/layout/used_value.h), and `img.width < 768` is the same
 * responsive question `innerWidth < 768` is — so the number is minted as a concolic exactly as CSSOM VIEW §6's
 * extents are, through the shared conversion that also owns the rounding to an integral IDL value. */
/* Step 1 is the step machine's, asked under a resting drive on the job the state owns, as CSSOM VIEW §6's
   `clientWidth` asks its padding edge: the box tests read the author matches of the element and its ancestors,
   which rest between rules (element_view_box_tests_ask), and the content extent is laid out with its questions
   suspended across rests. Steps 2 and 3 read no layout and answer in the activation that reaches them. */
#define IMG_DIMENSION_STAGES(X) \
    X(IMG_DIMENSION_MEASURE, "HTML §4.8.3 \"The img element\" determine the dimensions (step 1's rendered " \
                             "width and height, one resting drive per activation; then steps 2-3)")
enum { IDL_STEP_STAGE_BASE(IMG_DIMENSION_STAGES) IMG_DIMENSION_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const IMG_DIMENSION_STEPS[] = { IMG_DIMENSION_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    LayoutJob *job;        /* owned, declared through layout_job_step_ops; NULL before the first activation */
    bool       rendered;   /* step 1's condition held, so its content extent is being asked */
} ImgDimensionState;

static void img_dimension_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    ImgDimensionState *s = st;

    v->tree(ctx, (void **)&s->job, NULL, 0, &layout_job_step_ops);
}

static int js_img_dimension_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                 JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    ImgDimensionState *s = st;
    bool vertical = idl_step_magic(hdr) != 0, matched, done = false;
    lxb_dom_element_t *el = element_of_value(hdr->this_val);
    LayoutJobDrive d;
    CssPx px = css_px(0.0);
    JSValue state;
    int rc;

    (void)argc; (void)argv; (void)cb_result; (void)out_cb; (void)out_argc;
    STEP_DISPATCH(IMG_DIMENSION_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(IMG_DIMENSION_MEASURE);
    DCHECK(img_is(hdr->this_val), "§4.8.3's determine the dimensions reached its body on a receiver that is not an "
                                  "img element — the member states img_is at its declaration");
    if (s->job == NULL) s->job = layout_job_take();
    /* An entry the job's fork delivers to: its arm is recorded before the drive runs again. */
    rc = layout_job_fork(ctx, hdr, s->job);
    if (rc) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(s->job);
    matched = layout_job_drive_begin_resting(&d) && element_view_box_tests_ask(lxb_dom_interface_node(el));
    /* Step 1's condition, read inside the job so the box tests' cascade is held by the job's records. */
    if (matched && !s->rendered && element_view_has_box(lxb_dom_interface_node(el))) {
        /* BEING RENDERED IS NOT THE SAME AS BEING REPLACED, and this is the one member where the difference
           reaches a page as a number. HTML §15.4.2 "Images"' third rule makes an `img` that represents text —
           a broken image with an `alt` — a NON-REPLACED PHRASING ELEMENT, which still generates a box and is
           still being rendered; its rendered width is then the width of its INLINE BOXES over the alt text,
           which CSS 2.1 §10.3.1 "Inline, non-replaced elements" states outright that `width` does not
           determine. Routing it into §10's used width would answer with an algorithm that does not apply. */
        if (!replaced_element_of(el).replaced)
            DFAIL("§4.8.3's determine the dimensions was asked for the RENDERED width of an `img` that HTML "
                  "§15.4.2 \"Images\"' third rule makes a NON-REPLACED phrasing element — an image that "
                  "represents the text of its `alt` attribute because its request broke. It is being rendered, "
                  "so step 1 applies and there is a real answer; that answer is the extent of the LINE BOXES "
                  "the alt text lays out into, which CSS 2.1 §9.4.2 \"Inline formatting contexts\" defines. THE "
                  "FONT IS NO LONGER THE MISSING OPERAND — core/layout/text_run.h measures a run's advance and "
                  "its break opportunities, and §10.3.5's shrink-to-fit is computed over them — what is missing "
                  "is NOT the fill, and this crash said it was for long enough to be worth naming: "
                  "core/layout/line_box.c's `lb_fill` is built and has callers, and that file's own named "
                  "crash is about a `wbr`'s SOFT WRAP OPPORTUNITY rather than the fill — it says in its own "
                  "words that the fill 'already weighs every soft wrap opportunity in a run against each "
                  "line's available width'. The EXTENT is built too: `line_box_inline_margin_span_ask` reports "
                  "where a non-replaced inline box's edges reach as an extreme over ALL its fragments, and "
                  "it ASSERTS the non-replaced-inline precondition this arm has already established. WHAT "
                  "IS ACTUALLY LEFT IS A DEFINITION, not machinery: 'rendered width' is used by §4.8.3 and "
                  "defined by NOTHING — the term carries no `dfn` in §4.8.3, §4.8.4 or §15.4 — and CSS 2.1 "
                  "§10.3.1 'Inline, non-replaced elements' gives this box no `width` for it to name, while "
                  "§9.4.2 splits it into a SET of fragments so 'the' width is a choice among edges rather "
                  "than a read. DECIDE which edge that term names, against real Chrome per CLAUDE.md's "
                  "confirmation rule, and this member is one call. ITS ABSENCE SHOWS as this abort on "
                  "`<img src=... alt=...>` whose request broke, in any rendered document");
        s->rendered = true;
    }
    while (matched && s->rendered && block_flow_drive_deferred(&d)) {
        if (used_value_content_ask(el, vertical, &px)) {
            px = css_unscaled_px(el, px);
            done = true;
            break;
        }
        DCHECK(layout_job_drive_spent(&d) || layout_job_drive_pending(&d),
               "§4.8.3's determine the dimensions answered \"not yet\" with no question suspended and no "
               "allowance spent, so its next activation would ask the same thing over the same state for ever");
    }
    layout_job_drive_end(&d);
    layout_job_leave(s->job);
    rest_unit_end();
    if (layout_job_declined(s->job)) {
        rc = layout_job_fork(ctx, hdr, s->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (!matched || (s->rendered && !done)) {
        layout_job_rested(s->job);
        return JS_STEP_YIELD;
    }
    if (done) {   /* step 1 */
        *presult = element_view_length_long(ctx, px);
        return JS_STEP_DONE;
    }
    state = img_state(ctx, hdr->this_val);
    /* Step 2: "If image is AVAILABLE and has density-corrected natural width and height, then return its
       density-corrected natural width and height, in CSS pixels." Both conjuncts are img_density_corrected's
       answer — being available IS having them, which is what §4.8.4.3's definitions of the two available
       states say ("obtained ... and at least the image dimensions"). */
    {
        double w = 0.0, h = 0.0;
        bool have = img_density_corrected(ctx, state, true, &w, &h);

        JS_FreeValue(ctx, state);
        if (have) {
            *presult = JS_NewInt32(ctx, (int32_t)(vertical ? h : w));
            return JS_STEP_DONE;
        }
    }
    /* Step 3: "Return a width of 0 and a height of 0." It is the answer for every `img` that is not being
       rendered: one in a document no navigable presents, one whose `display` computes to `none`, one that has
       never been inserted. */
    *presult = JS_NewInt32(ctx, 0);
    return JS_STEP_DONE;
}

static const IdlStepDecl IMG_DIMENSION_STEP = {
    js_img_dimension_step, sizeof(ImgDimensionState), img_dimension_visit, NULL,
    "HTML §4.8.3 \"The img element\" width / height getter steps (determine the dimensions)",
    IMG_DIMENSION_STEPS
};

/* THE OTHER HALF OF `[CEReactions, ReflectSetter] attribute unsigned long width`, which is what makes these two
 * members asymmetric: the GETTER is §4.8.3's determine the dimensions above and the SETTER is an ordinary
 * reflection, so neither can be a row in core/html/html_element.c's reflection table and neither can be a plain
 * readonly accessor. Installing only the getter would be worse than the absence it replaces — `img.width = 50`
 * is how a page sizes an image it just constructed, and a readonly accessor drops it silently in sloppy mode.
 *
 * HTML §2.6.1 "Reflecting content attributes in IDL attributes", the `unsigned long` setter steps, which have
 * no arm this member takes but the last two: it is not limited to only positive numbers, has no default value
 * and is not clamped to a range, so `minimum` is 0, `newValue` starts at 0, and "if the given value is in the
 * range minimum to 2147483647, INCLUSIVE, then set newValue to it" is the whole of the decision. That upper
 * bound is not the `unsigned long` type's — Web IDL's conversion has already run and produced a value modulo
 * 2^32 — so `img.width = -1` arrives here as 4294967295, falls OUTSIDE the range, and writes `0`. Dropping the
 * range test would write "4294967295" instead, which is a different attribute value and a different rendered
 * box. */
static JSValue js_img_dimension_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    char buf[16];
    uint32_t v = 0;
    int wrote;

    if (!img_is(this_val))
        return JS_ThrowTypeError(ctx, "HTMLImageElement.%s was set on something that is not an img element",
                                 magic == 0 ? "width" : "height");
    DCHECK(JS_IsNumber(val),
           "§4.8.3's `width`/`height` setter was handed something that is not a number — it is declared "
           "IDL_UNSIGNED_LONG, so Web IDL's `unsigned long` conversion produced one before this body ran");
    JS_ToUint32(ctx, &v, val);
    /* Step: "If the given value is in the range minimum to 2147483647, inclusive, then set newValue to it" —
       otherwise newValue stays at `minimum`, which is 0 for this member. */
    if (v > 2147483647u) v = 0;
    wrote = snprintf(buf, sizeof buf, "%u", (unsigned)v);
    /* "the shortest possible string representing the number as a VALID NON-NEGATIVE INTEGER" — decimal digits
       with no sign, no leading zero and no exponent, which `%u` is. The widest value that reaches here is
       2147483647, ten characters, so a truncation is a value that did not come through the conversion and the
       attribute written would be a DIFFERENT NUMBER rather than an absent one. */
    DCHECK(wrote > 0 && (size_t)wrote < sizeof buf,
           "§2.6.1's `unsigned long` setter could not serialise its value — the range test above bounds it at "
           "2147483647, so a value too wide for the buffer is one that did not come through it");
    element_attr_set(ctx, this_val, magic == 0 ? "width" : "height", buf);
    return JS_UNDEFINED;
}

/* "The complete getter steps are: If any of the following are true: both the src attribute and the srcset
   attribute are omitted; the srcset attribute is omitted and the src attribute's value is the empty string;
   the img element's current request's state is completely available and its pending request is null; or the
   img element's current request's state is broken and its pending request is null, then return true. Return
   false." */
static JSValue js_img_complete(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue st = img_state_of(ctx, this_val, "complete");
    bool complete;

    (void)magic;
    if (JS_IsException(st)) return st;
    /* The four conditions are `img_is_complete` above and are NOT written twice: HTML §15.4.2's second rule
       asks the same question of the same element through core/layout/replaced_element.c, and two derivations
       of one getter's steps are two answers free to disagree about a loading image. */
    complete = img_is_complete(ctx, element_of_value(this_val), st);
    JS_FreeValue(ctx, st);
    return complete ? JS_TRUE : JS_FALSE;
}

/* "The currentSrc IDL attribute must return the img element's current request's current URL." */
static JSValue js_img_current_src(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue st = img_state_of(ctx, this_val, "currentSrc"), out;

    (void)magic;
    if (JS_IsException(st)) return st;
    out = JS_GetPropertyStr(ctx, st, "currentURL");
    DCHECK(JS_IsString(out), "§4.8.3's currentSrc read an image request with no current URL — the record is "
                             "created with the empty string §4.8.4.3 gives it and written by this file only");
    JS_FreeValue(ctx, st);
    return out;
}

/* ---- §4.8.3's LEGACY FACTORY FUNCTION --------------------------------------------------------------------- */

/* "A legacy factory function is provided for creating HTMLImageElement objects (in addition to the factory
 * methods from DOM such as createElement()): Image(width, height). When invoked, the legacy factory function
 * must perform the following steps:
 *   1. Let document be the CURRENT GLOBAL OBJECT's associated Document.
 *   2. Let img be the result of CREATING AN ELEMENT given document, "img", and the HTML namespace.
 *   3. If width is given, then SET AN ATTRIBUTE VALUE for img using "width" and width.
 *   4. If height is given, then set an attribute value for img using "height" and height.
 *   5. Return img."
 *
 * IT IS NOT `document.createElement("img")`, and the difference is observable twice. The document is the
 * CURRENT global object's — the realm whose `Image` was called, which for a C function is the realm that
 * DEFINED it (§3.7), which is why this function object is minted per realm rather than held in a static. And
 * the width and height are set only WHEN GIVEN: `new Image()` produces an element with no `width` attribute at
 * all, where a defaulted 0 would put `width="0"` in the serialized markup.
 *
 * STEPS 3 AND 4 ARE "IF GIVEN", AND `argc` DOES NOT ANSWER THAT. §4.8.3's IDL is
 * `LegacyFactoryFunction=Image(optional unsigned long width, optional unsigned long height)` — both positions
 * OPTIONAL and neither declared with a default — so Web IDL §3.6 "Overload resolution algorithm" step 15.4.2
 * ("Otherwise, append to values the special value “missing”") is the arm a page that passes `undefined` there
 * takes, exactly as step 16.2 is the arm for a page that stops short. `new Image()`, `new Image(undefined)` and
 * `new Image(undefined, undefined)` are THE SAME CALL and none of them sets an attribute.
 *
 * THIS FILE READ THE COUNT AND SO GOT ALL THREE WRONG. `argc >= 1` asks how far the page REACHED, while the
 * standard is asking which of the two kinds of entry §3.6 step 9 puts in `values` sits at that position — and
 * the count says "given" for exactly the call the standard says is not. Because §3.6 step 15.4 PLACES rather
 * than converts, the slot still held the raw `undefined` — no `unsigned long` conversion ever ran over it — so
 * DOM §4.9 "Interface Element"'s set an attribute value stringified it and `new Image(undefined).outerHTML`
 * was `<img width="undefined">` where `new Image().outerHTML` is `<img>`. The wrong instrument is named here
 * rather than merely removed, because a reader who re-derives it will reach for it again.
 *
 * WHAT ASKS IT NOW is core/idl_args.h's idl_arg_given, which is that rule as one named question and covers
 * both of §3.6's arms. NO idl_arg_default FOLLOWS THE DECLARATION BELOW, and that is the declaration matching
 * the IDL rather than an omission: §4.8.3 writes no `= …` at either position, so declaring one would make
 * every call give a width — the value the declaration invented — and steps 3 and 4 would never be skipped.
 *
 * DOM §4.9 "Interface Element"'s CREATE AN ELEMENT rather than §4.5 "Interface Document"'s createElement is
 * also what makes step 2 run no page code — there is no custom element definition for `img` to look up, and
 * the internal creation is the half that has none. */
static JSValue js_image_factory(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue img;

    (void)magic;
    /* Web IDL §3.7.2 "Legacy factory functions" step 1 of the function's steps: "If NewTarget is undefined,
       then throw a TypeError." JS_CFUNC_step_ctor delivers NEW_TARGET in the receiver slot and undefined for a
       plain call, which is how `Image()` is told apart from `new Image()`. */
    if (JS_IsUndefined(this_val))
        return JS_ThrowTypeError(ctx, "Failed to construct 'Image': please use the 'new' operator");
    img = document_create_element_internal(ctx, "img", 3);            /* steps 1-2 */
    if (JS_IsException(img)) return img;
    DCHECK(img_is_node(lxb_dom_interface_node(element_of_value(img))),
           "§4.8.3's legacy factory function created something that is not an `img` element — DOM §4.9's "
           "create an element was given the local name `img` in the HTML namespace, so a node that is not one "
           "means the element-interface resolution and this brand disagree about what an img is");
    /* Steps 3-4. DOM §4.9 "Interface Element"'s SET AN ATTRIBUTE VALUE goes through the mutation chokepoint,
       which is what makes the write per-flow AND what runs the same section's attribute change steps —
       including this file's own, which is why an `Image(w,h)` whose `width` counts as a relevant mutation is
       one update rather than a special case.
       THE VALUE CROSSES AS THE VALUE, not as a C string this function formats: `new Image(cfg.thumbSize)`
       passes an argument the page computed, and where that is unknown external input the attribute must keep
       its provenance rather than be stamped with whatever number a coercion invented. element_attr_set_value
       is the accessor that carries the whole triple into §@S's (element, name) shadow. */
    if (idl_arg_given(argc, argv, 0)) element_attr_set_value(ctx, img, "width", argv[0]);
    if (idl_arg_given(argc, argv, 1)) element_attr_set_value(ctx, img, "height", argv[1]);
    return img;                                                        /* step 5 */
}

/* ---- declaration and installation -------------------------------------------------------------------------- */

void html_image_declare(JSContext *ctx)
{
    static const IdlArgType FACTORY_ARGS[2] = { IDL_UNSIGNED_LONG, IDL_UNSIGNED_LONG };
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(!g_ready, "html_image_declare ran twice — §4.8.3's state key and machines are declared once per "
                     "AGENT, and a second Symbol would leave every element that already carries an image "
                     "request under the first key answering `unavailable` under the second");
    g_state_key = JS_NewPrivateSymbol(ctx, "imageRequests");
    CHECK(!JS_IsException(g_state_key), "§4.8.4.3: the image request slot key allocation failed");
    g_atom_state = JS_ValueToAtom(ctx, g_state_key);
    CHECK(g_atom_state != JS_ATOM_NULL, "§4.8.4.3: the image request slot key could not be interned");

    /* §4.8.3's two `[ReflectSetter] attribute unsigned long` setters. The Web IDL `unsigned long` conversion
       — ToNumber, then modulo 2^32 — runs the page's own `valueOf` before either body is entered, which is
       why they are declared rather than written as plain C setters. */
    g_id_set_dimension[0] = idl_setter_id(ctx, IDL_UNSIGNED_LONG, false, js_img_dimension_set, 0);
    g_id_set_dimension[1] = idl_setter_id(ctx, IDL_UNSIGNED_LONG, false, js_img_dimension_set, 1);
    g_id_dimension[0] = idl_getter_id_step(ctx, &IMG_DIMENSION_STEP, 0);
    idl_this_iface(img_is, "HTMLImageElement");
    g_id_dimension[1] = idl_getter_id_step(ctx, &IMG_DIMENSION_STEP, 1);
    idl_this_iface(img_is, "HTMLImageElement");
    g_id_factory = idl_method_id(ctx, FACTORY_ARGS, 2, js_image_factory, 0);
    /* `Image(optional unsigned long width, optional unsigned long height)` — BOTH optional, which is what
       makes the function object's `length` 0 (Web IDL §3.7.2 "Legacy factory functions": "the length of the
       shortest argument list"). NO idl_arg_default FOLLOWS, and that is the declaration matching the IDL
       rather than an omission: §4.8.3 writes no `= …` at either position, so Web IDL §3.6 "Overload
       resolution algorithm" step 15.4.2's "missing" is the arm an omitted argument takes and js_image_factory
       reads it through idl_arg_given. Declaring a default would make every call give a width. */
    idl_optional_from(0);
    g_task_stepid = JS_RegisterStepDef(rt, &img_task_def);
    g_update_stepid = JS_RegisterStepDef(rt, &img_update_def);
    g_deliver_stepid = JS_RegisterStepDef(rt, &img_deliver_def);
    g_ready = 1;
}

void html_image_install(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_ready, "a realm asked for §4.8.3's members before the interface was declared");
    /* The ten `[Reflect]`ed members — `src`, `srcset`, `sizes`, `alt`, `useMap`, `crossOrigin`,
       `referrerPolicy`, `loading`, `decoding`, `isMap` — are core/html/html_element.c's R_IMG and are already
       on this prototype. What goes on here is every §4.8.3 member that COMPUTES rather than mirrors. */
    idl_install_accessor(ctx, proto, "naturalWidth", js_img_natural, 0, -1);
    idl_install_accessor(ctx, proto, "naturalHeight", js_img_natural, 1, -1);
    /* `[CEReactions, ReflectSetter] attribute unsigned long width` and its `height` twin. `ReflectSetter` and
       not `Reflect` is what keeps them out of core/html/html_element.c's reflection table: only the SETTER is a
       reflection, and the getter is §4.8.3's determine the dimensions, which is a layout question. */
    idl_install_accessor_step(ctx, proto, "width", g_id_dimension[0], g_id_set_dimension[0]);
    idl_install_accessor_step(ctx, proto, "height", g_id_dimension[1], g_id_set_dimension[1]);
    idl_install_accessor(ctx, proto, "complete", js_img_complete, 0, -1);
    idl_install_accessor(ctx, proto, "currentSrc", js_img_current_src, 0, -1);
    idl_members_excluded(ctx, proto, "HTMLImageElement", IMG_ABSENT,
                         (int)(sizeof(IMG_ABSENT) / sizeof(IMG_ABSENT[0])),
                         "§4.8.3's `decode()` resolves when the image has been decoded and rejects with an "
                         "`EncodingError` when it cannot be, so it needs the DECODER this agent does not have "
                         "— the same component `naturalWidth` and determine-the-dimensions' second branch "
                         "crash for, and they must arrive together. `controls` is "
                         "§4.8.3's own attribute with no consumer in this build");
}

void html_image_install_global(JSContext *ctx, JSValueConst global, JSValueConst proto)
{
    JSValue factory;

    DCHECK(g_ready, "§4.8.3's legacy factory function was installed before the interface was declared");
    DCHECK(JS_IsObject(proto),
           "§4.8.3's legacy factory function was installed with no HTMLImageElement.prototype — Web IDL "
           "§3.7.2 gives F a non-configurable `prototype` naming the interface prototype object of THIS "
           "realm, and a factory whose `prototype` is not that object makes `new Image() instanceof "
           "HTMLImageElement` and `Image.prototype === HTMLImageElement.prototype` disagree");
    /* Web IDL §3.7.2: "Let F be CreateBuiltinFunction(steps, length, id, « », realm)", with length 0 and id
       `Image`. It is a step-declared constructor so the two `unsigned long` arguments are converted by the
       declaration before the body runs, and so a call without `new` arrives with an undefined receiver. */
    factory = idl_step_constructor(ctx, "Image", g_id_factory);
    CHECK(!JS_IsException(factory), "§4.8.3: the `Image` legacy factory function could not be allocated");
    /* "Perform ! DefinePropertyOrThrow(F, "prototype", PropertyDescriptor{[[Value]]: proto, [[Writable]]:
       false, [[Enumerable]]: false, [[Configurable]]: false})." NOT JS_SetConstructor, which would also write
       `HTMLImageElement.prototype.constructor = Image` — a legacy factory function is not the interface's
       constructor, and `Image.prototype.constructor` must stay `HTMLImageElement`. Flags 0 is exactly
       {[[Writable]]: false, [[Enumerable]]: false, [[Configurable]]: false}. */
    JS_DefinePropertyValueStr(ctx, factory, "prototype", JS_DupValue(ctx, proto), 0);
    idl_define_global_property_reference(ctx, global, "Image", factory);
}

void html_image_free(JSRuntime *rt)
{
    if (!g_ready) return;
    g_ready = 0;
    JS_FreeAtomRT(rt, g_atom_state);
    g_atom_state = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_state_key);
    g_state_key = JS_UNDEFINED;
    g_id_factory = -1;
    g_id_set_dimension[0] = -1;
    g_id_set_dimension[1] = -1;
    g_id_dimension[0] = -1;
    g_id_dimension[1] = -1;
    g_task_stepid = -1;
    g_update_stepid = -1;
    g_deliver_stepid = -1;
}
