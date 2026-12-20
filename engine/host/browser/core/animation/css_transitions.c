/* CSS Transitions' running and completed transitions and CSSTransition objects. See css_transitions.h. */
#include <math.h>
#include <stdio.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/animation/animation.h"
#include "core/animation/animation_timeline.h"
#include "core/animation/css_animations.h"
#include "core/animation/css_transitions.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_keyword.h"
#include "core/css/css_length.h"
#include "core/css/css_property_id.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_time_value.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/idl_args.h"
#include "core/realm.h"

static JSRuntime *g_rt;
static JSClassID g_class;              /* CSSTransition's prototype slot; instances are Animation's class */
static JSValue g_key = JS_UNDEFINED;   /* the private Symbol an element's transition record lives under */

/* The longhands Chrome 155.0.8059.84 interpolates (`interpolable: true` in its
   third_party/blink/renderer/core/css/css_properties.json5), sorted by code point. A property outside it is
   discrete or not animatable, so Level 1 §3's "transitionable" is false for every pair of its values.
   Named residual. Not covered: a pair of values of an interpolable property that Chrome's interpolation types
   cannot merge (`width: auto` to `10px`, `box-shadow` with and without `inset`), which are not transitionable
   either. Next diff: css-values-4 §3 "Combining Values" per computed shape, which answers per pair. Its absence
   shows as a CSSTransition for such a pair where Chrome starts none. */
static const char *const INTERPOLABLE[] = {
    "-webkit-border-horizontal-spacing", "-webkit-border-vertical-spacing", "-webkit-mask-box-image-outset",
    "-webkit-mask-box-image-slice", "-webkit-mask-box-image-source", "-webkit-mask-box-image-width",
    "-webkit-mask-position-x", "-webkit-mask-position-y", "-webkit-perspective-origin-x",
    "-webkit-perspective-origin-y", "-webkit-text-emphasis-color", "-webkit-text-fill-color",
    "-webkit-text-stroke-color", "-webkit-text-stroke-width", "-webkit-transform-origin-x",
    "-webkit-transform-origin-y", "-webkit-transform-origin-z", "accent-color", "aspect-ratio", "backdrop-filter",
    "background-color", "background-image", "background-position-x", "background-position-y", "background-size",
    "baseline-shift", "border-bottom-color", "border-bottom-left-radius", "border-bottom-right-radius",
    "border-bottom-width", "border-image-outset", "border-image-slice", "border-image-source", "border-image-width",
    "border-left-color", "border-left-width", "border-right-color", "border-right-width", "border-shape",
    "border-top-color", "border-top-left-radius", "border-top-right-radius", "border-top-width", "bottom",
    "box-shadow", "caret-color", "clip", "clip-path", "color", "column-count", "column-gap", "column-height",
    "column-rule-color", "column-rule-edge-inset-end", "column-rule-edge-inset-start",
    "column-rule-interior-inset-end", "column-rule-interior-inset-start", "column-rule-width", "column-width",
    "contain-intrinsic-height", "contain-intrinsic-width", "corner-bottom-left-shape", "corner-bottom-right-shape",
    "corner-top-left-shape", "corner-top-right-shape", "cx", "cy", "d", "fill", "fill-opacity", "filter",
    "flex-basis", "flex-grow", "flex-shrink", "flood-color", "flood-opacity", "font-palette", "font-size",
    "font-size-adjust", "font-stretch", "font-style", "font-variation-settings", "font-weight", "grid-column-gap",
    "grid-row-gap", "grid-template-columns", "grid-template-rows", "height", "inset-shadow", "left",
    "letter-spacing", "lighting-color", "line-height", "list-style-image", "margin-bottom", "margin-left",
    "margin-right", "margin-top", "mask-image", "mask-position", "mask-size", "math-depth", "max-height",
    "max-width", "min-height", "min-width", "object-position", "object-view-box", "offset-anchor",
    "offset-distance", "offset-path", "offset-position", "offset-rotate", "opacity", "order", "outline-color",
    "outline-offset", "outline-width", "padding-bottom", "padding-left", "padding-right", "padding-top",
    "perspective", "perspective-origin", "r", "right", "rotate", "row-gap", "row-rule-color",
    "row-rule-edge-inset-end", "row-rule-edge-inset-start", "row-rule-interior-inset-end",
    "row-rule-interior-inset-start", "row-rule-width", "rx", "ry", "scale", "scroll-margin-bottom",
    "scroll-margin-left", "scroll-margin-right", "scroll-margin-top", "scroll-padding-bottom",
    "scroll-padding-left", "scroll-padding-right", "scroll-padding-top", "shape-image-threshold", "shape-margin",
    "shape-outside", "stop-color", "stop-opacity", "stroke", "stroke-dasharray", "stroke-dashoffset",
    "stroke-miterlimit", "stroke-opacity", "stroke-width", "tab-size", "text-decoration-color",
    "text-decoration-inset", "text-decoration-thickness", "text-emphasis-color", "text-indent",
    "text-shadow", "text-size-adjust", "text-underline-offset", "top", "transform", "transform-origin", "translate",
    "vertical-align", "view-transition-class", "view-transition-group", "view-transition-name", "visibility",
    "width", "word-spacing", "x", "y", "z-index", "zoom",
};

static int ct_cmp(const void *k, const void *e) { return strcmp((const char *)k, *(const char *const *)e); }

static bool ct_interpolable(const char *name)
{
    return bsearch(name, INTERPOLABLE, sizeof INTERPOLABLE / sizeof INTERPOLABLE[0], sizeof INTERPOLABLE[0],
                   ct_cmp) != NULL;
}

static JSValue ct_get(JSContext *ctx, JSValueConst obj, const char *k) { return JS_GetPropertyStr(ctx, obj, k); }

static JSValue ct_slot(JSContext *ctx, JSValueConst animation, const char *k)
{
    JSValue slots = animation_slots(ctx, animation), v = JS_GetPropertyStr(ctx, slots, k);

    JS_FreeValue(ctx, slots);
    return v;
}

/* ---- the element's record --------------------------------------------------------------------------------- */

/* `el`'s record: `before` (property -> its before-change value), `running` (property -> CSSTransition),
   `completed` (property -> the completed transition's end value) and `generation` (the last one it was given),
   each object null-prototyped. Made when absent and `make`, else JS_UNDEFINED. OWNED. */
static JSValue ct_record(JSContext *ctx, JSValueConst wrap, bool make)
{
    JSAtom k = JS_ValueToAtom(ctx, g_key);
    JSValue r = JS_UNDEFINED;

    CHECK(k != JS_ATOM_NULL, "the CSS transitions key could not be reached");
    if (JS_GetOwnSlot(ctx, &r, wrap, k) <= 0) r = JS_UNDEFINED;
    if (!JS_IsObject(r) && make) {
        JS_FreeValue(ctx, r);
        r = JS_NewObjectProto(ctx, JS_NULL);
        CHECK(!JS_IsException(r), "an element's CSS transitions record could not be allocated");
        JS_SetPropertyStr(ctx, r, "before", JS_NewObjectProto(ctx, JS_NULL));
        JS_SetPropertyStr(ctx, r, "running", JS_NewObjectProto(ctx, JS_NULL));
        JS_SetPropertyStr(ctx, r, "completed", JS_NewObjectProto(ctx, JS_NULL));
        JS_SetPropertyStr(ctx, r, "generation", JS_NewInt32(ctx, 0));
        JS_DefinePropertyValue(ctx, (JSValue)wrap, k, JS_DupValue(ctx, r), JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    }
    JS_FreeAtom(ctx, k);
    return r;
}

/* The own keys of a record's set, as a JS array of strings. OWNED. */
static JSValue ct_keys(JSContext *ctx, JSValueConst set)
{
    JSPropertyEnum *tab = NULL;
    uint32_t n = 0, i;
    JSValue out = JS_NewArrayInternal(ctx);

    CHECK(JS_GetOwnPropertyNames(ctx, &tab, &n, set, JS_GPN_STRING_MASK) == 0,
          "an element's CSS transitions set could not be enumerated");
    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, out, i, JS_AtomToString(ctx, tab[i].atom), JS_PROP_C_W_E);
    JS_FreePropertyEnum(ctx, tab, n);
    return out;
}

static void ct_delete(JSContext *ctx, JSValueConst set, const char *k)
{
    JSAtom a = JS_NewAtom(ctx, k);

    JS_DeleteProperty(ctx, set, a, 0);
    JS_FreeAtom(ctx, a);
}

/* Level 2 §3's cancel a transition: disassociate it from its owning element, then Web Animations §4.5.14's
   cancel an animation. */
static void ct_cancel(JSContext *ctx, JSValueConst running, const char *prop)
{
    JSValue a = ct_get(ctx, running, prop), slots;

    DCHECK(css_transitions_is(ctx, a), "an element's running set holds something that is not a CSSTransition");
    slots = animation_slots(ctx, a);
    JS_SetPropertyStr(ctx, slots, "formerOwner", JS_GetPropertyStr(ctx, slots, "owner"));
    JS_SetPropertyStr(ctx, slots, "owner", JS_NULL);
    JS_FreeValue(ctx, slots);
    animation_cancel(ctx, a);
    JS_FreeValue(ctx, a);
    ct_delete(ctx, running, prop);
}

/* ---- matching transition-property values ------------------------------------------------------------------- */

typedef struct {
    CssComputedList property, duration, delay;
} CtLists;

static const char *ct_item(const CssComputedList *l, int i) { return l->v[i % l->n]; }

/* Level 1 §3's combined duration of item `i`: max(duration, 0s) plus delay, in milliseconds. */
static double ct_combined(const CtLists *l, int i, double *duration, double *delay)
{
    bool ok = css_time_value_ms(ct_item(&l->duration, i), duration);

    DCHECK(ok, "a computed `transition-duration` item is not a time — its computed value is one by definition");
    ok = css_time_value_ms(ct_item(&l->delay, i), delay);
    DCHECK(ok, "a computed `transition-delay` item is not a time — its computed value is one by definition");
    return fmax(*duration, 0) + *delay;
}

static void ct_match_one(JSContext *ctx, JSValueConst match, const char *prop, int i)
{
    if (css_computed_models(prop) && ct_interpolable(prop)) JS_SetPropertyStr(ctx, match, prop, JS_NewInt32(ctx, i));
}

/* Level 1 §3's matching transition-property value of every longhand, as property -> item index: the last item
   naming it (Level 1 §2.1: `all` names every property, a shorthand its longhands). A longhand whose items all
   have a combined duration of 0s or less is left out, since no transition can start from it, as is one Chrome
   does not interpolate, which is never transitionable without `allow-discrete`.
   Named residual. Not covered: a discrete property with `allow-discrete`, and a custom property. Next diff:
   discrete transitions (Level 2 §2.5 "The transition-behavior Property"). Its absence shows as no CSSTransition
   for such a property. OWNED. */
static JSValue ct_match(JSContext *ctx, const CtLists *l)
{
    JSValue match = JS_NewObjectProto(ctx, JS_NULL);
    int i;
    unsigned k, n;

    CHECK(!JS_IsException(match), "an element's matching transition-property values could not be allocated");
    for (i = 0; i < l->property.n; i++) {
        const char *item = l->property.v[i];
        const char *const *lh;
        double duration, delay;

        if (strcmp(item, "none") == 0 || ct_combined(l, i, &duration, &delay) <= 0) continue;
        if (strcmp(item, "all") == 0) {
            for (k = 0; k < sizeof INTERPOLABLE / sizeof INTERPOLABLE[0]; k++)
                ct_match_one(ctx, match, INTERPOLABLE[k], i);
            continue;
        }
        lh = css_shorthand_longhands(item, &n);
        if (lh == NULL) { ct_match_one(ctx, match, item, i); continue; }
        for (k = 0; k < n; k++) ct_match_one(ctx, match, lh[k], i);
    }
    return match;
}

/* `prop`'s computed value on `el` as the text Level 1 §3 compares, each shape through its own entry: a length's
   line height's, tab size's and border spacing's example (a CssPx's example is what C compares), anything else as
   css_computed_value writes it. OWNED. */
static char *ct_value(lxb_dom_element_t *el, const char *prop)
{
    CssComputedShape shape = css_property_shape(css_property_id_of(prop));

    if (shape == CSS_COMPUTED_SHAPE_LENGTH) {
        CssLength len = css_computed_length(el, prop);

        if (len.kind == CSS_LENGTH_KEYWORD) {
            char *k = strdup(css_keyword_name(len.keyword));

            CHECK(k != NULL, "CSS Transitions: OOM reading a computed keyword");
            return k;
        }
        return css_length_serialize(&len);
    }
    if (shape == CSS_COMPUTED_SHAPE_LINE_HEIGHT) {
        CssLineHeight lh = css_computed_line_height(el);
        char *v = lh.kind == CSS_LINE_HEIGHT_NORMAL ? strdup("normal")
                : lh.kind == CSS_LINE_HEIGHT_NUMBER ? css_length_serialize_number(lh.number, "")
                                                    : css_length_serialize_px(lh.px.px);

        CHECK(v != NULL, "CSS Transitions: OOM reading a computed line height");
        return v;
    }
    if (shape == CSS_COMPUTED_SHAPE_KEYWORD) {
        char *k = strdup(css_keyword_name(css_computed_keyword(el, prop)));

        CHECK(k != NULL, "CSS Transitions: OOM reading a computed keyword");
        return k;
    }
    if (shape == CSS_COMPUTED_SHAPE_TAB_SIZE) {
        CssTabSize t = css_computed_tab_size(el);
        char *v = t.is_number ? css_length_serialize_number(t.number, "") : css_length_serialize_px(t.px.px);

        CHECK(v != NULL, "CSS Transitions: OOM reading a computed tab size");
        return v;
    }
    if (shape == CSS_COMPUTED_SHAPE_BORDER_SPACING) {
        CssBorderSpacing bs = css_computed_border_spacing(el);
        char *h = css_length_serialize_px(bs.horizontal.px), *v = css_length_serialize_px(bs.vertical.px);
        size_t n = strlen(h) + strlen(v) + 2;
        char *out = malloc(n);

        CHECK(out != NULL, "CSS Transitions: OOM reading a computed border spacing");
        snprintf(out, n, "%s %s", h, v);
        free(h);
        free(v);
        return out;
    }
    return css_computed_value(el, prop);
}

/* ---- starting, completing and canceling --------------------------------------------------------------------- */

/* Level 1 §3's start a transition of `prop` from `start` to `end` on the element `wrap`, its timing item `i`'s,
   with Level 2 §3.2's `generation`. OWNED: the CSSTransition. */
static JSValue ct_start(JSContext *ctx, JSValueConst wrap, const CtLists *l, int i, const char *prop,
                        const char *start, const char *end, int32_t generation)
{
    JSValue fx = JS_NewObjectProto(ctx, JS_NULL), proto = JS_GetClassProto(ctx, g_class);
    JSValue tl = animation_timeline_default(ctx), a, slots;
    double duration, delay;

    CHECK(!JS_IsException(fx), "a CSS transition's effect timing could not be allocated");
    (void)ct_combined(l, i, &duration, &delay);
    /* The effect timing Chrome 155 gives a transition (css24-chrome/xfill.html): one iteration, fill backwards. */
    JS_SetPropertyStr(ctx, fx, "duration", JS_NewFloat64(ctx, fmax(duration, 0)));
    JS_SetPropertyStr(ctx, fx, "delay", JS_NewFloat64(ctx, delay));
    JS_SetPropertyStr(ctx, fx, "iterations", JS_NewFloat64(ctx, 1));
    JS_SetPropertyStr(ctx, fx, "endDelay", JS_NewFloat64(ctx, 0));
    JS_SetPropertyStr(ctx, fx, "iterationStart", JS_NewFloat64(ctx, 0));
    JS_SetPropertyStr(ctx, fx, "direction", JS_NewString(ctx, "normal"));
    JS_SetPropertyStr(ctx, fx, "fill", JS_NewString(ctx, "backwards"));
    JS_SetPropertyStr(ctx, fx, "target", JS_DupValue(ctx, wrap));
    /* CSS Transitions Level 2 §4.1: "not added to the global animation list when they are created". */
    a = animation_create(ctx, proto, tl, fx, false);
    slots = animation_slots(ctx, a);
    JS_SetPropertyStr(ctx, slots, "owner", JS_DupValue(ctx, wrap));
    JS_SetPropertyStr(ctx, slots, "cssTransitionProperty", JS_NewString(ctx, prop));
    JS_SetPropertyStr(ctx, slots, "cssTransitionStart", JS_NewString(ctx, start));
    JS_SetPropertyStr(ctx, slots, "cssTransitionEnd", JS_NewString(ctx, end));
    JS_SetPropertyStr(ctx, slots, "cssTransitionGeneration", JS_NewInt32(ctx, generation));
    JS_FreeValue(ctx, slots);
    if (!animation_play(ctx, a, false)) JS_FreeValue(ctx, JS_GetException(ctx));
    JS_FreeValue(ctx, tl);
    JS_FreeValue(ctx, proto);
    JS_FreeValue(ctx, fx);
    return a;
}

/* Is a string slot of `animation` equal to `v`? */
static bool ct_slot_is(JSContext *ctx, JSValueConst animation, const char *k, const char *v)
{
    JSValue s = ct_slot(ctx, animation, k);
    const char *c = JS_ToCString(ctx, s);
    bool is = c != NULL && strcmp(c, v) == 0;

    JS_FreeCString(ctx, c);
    JS_FreeValue(ctx, s);
    return is;
}

/* CSS Transitions Level 2 §3: an element not being rendered (displayed as `none`, or inside one) runs none. */
static bool ct_not_rendered(lxb_dom_element_t *el)
{
    lxb_dom_element_t *e;

    for (e = el; e != NULL; e = css_parent_element(e))
        if (css_computed_display_is(e, CSS_KEYWORD_NONE)) return true;
    return false;
}

static JSContext *ct_realm(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSContext *ctx = document_realm_of(lxb_dom_interface_node(n->owner_document));

    DCHECK(ctx != NULL, "an element whose CSS transitions were updated has no document realm");
    return ctx;
}

/* Level 1 §3's steps for one property `prop` whose after-change value is `after` (OWNED by the caller), with
   matching item `idx` (-1 for none). */
static void ct_property(JSContext *ctx, JSValueConst wrap, JSValueConst rec, const CtLists *l, const char *prop,
                        const char *after, int idx)
{
    JSValue before_set = ct_get(ctx, rec, "before"), running = ct_get(ctx, rec, "running");
    JSValue completed = ct_get(ctx, rec, "completed"), run = ct_get(ctx, running, prop);
    JSValue done = ct_get(ctx, completed, prop), before = ct_get(ctx, before_set, prop);
    const char *b = JS_IsString(before) ? JS_ToCString(ctx, before) : NULL;
    const char *c = JS_IsString(done) ? JS_ToCString(ctx, done) : NULL;

    /* Level 1 §5 "Completion of transitions": a transition past its end time moves to the completed set. */
    if (JS_IsObject(run) && strcmp(animation_play_state(ctx, run), "finished") == 0) {
        JSValue end = ct_slot(ctx, run, "cssTransitionEnd");

        ct_delete(ctx, running, prop);
        JS_SetPropertyStr(ctx, completed, prop, JS_DupValue(ctx, end));
        JS_FreeCString(ctx, c);
        c = JS_ToCString(ctx, end);
        JS_FreeValue(ctx, end);
        JS_FreeValue(ctx, run);
        run = JS_UNDEFINED;
    }
    if (!JS_IsObject(run)) {
        if (b != NULL && strcmp(b, after) != 0 && ct_interpolable(prop) && (c == NULL || strcmp(c, after) != 0) &&
            idx >= 0) {
            JSValue g = ct_get(ctx, rec, "generation");
            int32_t gen = 0;

            JS_ToInt32(ctx, &gen, g);
            JS_FreeValue(ctx, g);
            ct_delete(ctx, completed, prop);
            JS_SetPropertyStr(ctx, running, prop, ct_start(ctx, wrap, l, idx, prop, b, after, gen));
        } else if (c != NULL && strcmp(c, after) != 0) {
            ct_delete(ctx, completed, prop);
        }
    }
    if (JS_IsObject(run) && idx < 0) {
        ct_cancel(ctx, running, prop);
    } else if (JS_IsObject(run) && !ct_slot_is(ctx, run, "cssTransitionEnd", after)) {
        double duration, delay;

        if (ct_combined(l, idx, &duration, &delay) > 0)
            DFAIL("CSS Transitions Level 1 §3 reached a running transition whose end value is no longer the "
                  "after-change value and a combined duration over 0s: build css-values-4 §3 interpolation so the "
                  "running transition's current value can be compared and a reversal started from it");
        ct_cancel(ctx, running, prop);
    }
    if (c != NULL && idx < 0) ct_delete(ctx, completed, prop);
    JS_FreeCString(ctx, b);
    JS_FreeCString(ctx, c);
    JS_FreeValue(ctx, before);
    JS_FreeValue(ctx, done);
    JS_FreeValue(ctx, run);
    JS_FreeValue(ctx, completed);
    JS_FreeValue(ctx, running);
    JS_FreeValue(ctx, before_set);
}

/* Adds every key of `set` to `into` (property -> -1) that `into` does not hold. */
static void ct_union(JSContext *ctx, JSValueConst into, JSValueConst set)
{
    JSValue keys = ct_keys(ctx, set), len = JS_GetPropertyStr(ctx, keys, "length");
    uint32_t n = 0, i;

    JS_ToUint32(ctx, &n, len);
    for (i = 0; i < n; i++) {
        JSValue k = JS_GetPropertyUint32(ctx, keys, i);
        JSAtom a = JS_ValueToAtom(ctx, k);

        if (JS_HasProperty(ctx, into, a) == 0) JS_SetProperty(ctx, into, a, JS_NewInt32(ctx, -1));
        JS_FreeAtom(ctx, a);
        JS_FreeValue(ctx, k);
    }
    JS_FreeValue(ctx, len);
    JS_FreeValue(ctx, keys);
}

/* Named residual. Not covered: a property newly named by `transition-property` in the same style change event its
   value changes, and an element no style change event visits again (removed from the document): the first has
   no before-change value recorded and starts nothing, the second keeps its running transitions. Next diff:
   before-change values for every interpolable longhand of an element any transition names, and cancellation at
   the removing steps. Its absence shows as a class that sets `transition` and `opacity` together starting no
   CSSTransition where Chrome starts one. */
void css_transitions_update(lxb_dom_element_t *el)
{
    JSContext *ctx = ct_realm(el);
    JSValue wrap = node_wrap(ctx, lxb_dom_interface_node(el)), rec = ct_record(ctx, wrap, false), match, before;
    JSValue keys = JS_UNDEFINED, len = JS_UNDEFINED, running = JS_UNDEFINED;
    CtLists l;
    uint32_t n = 0, i;

    DCHECK(g_rt != NULL, "an element's CSS transitions were updated before CSSTransition was declared");
    /* An element with no record and nothing a transition could start from is left without one: most elements
       carry the initial `all 0s`. */
    if (!JS_IsObject(rec) && ct_not_rendered(el)) goto out;
    if (JS_IsObject(rec)) running = ct_get(ctx, rec, "running");
    if (JS_IsObject(rec) && ct_not_rendered(el)) {
        keys = ct_keys(ctx, running);
        len = JS_GetPropertyStr(ctx, keys, "length");
        JS_ToUint32(ctx, &n, len);
        for (i = 0; i < n; i++) {
            JSValue k = JS_GetPropertyUint32(ctx, keys, i);
            const char *p = JS_ToCString(ctx, k);

            ct_cancel(ctx, running, p);
            JS_FreeCString(ctx, p);
            JS_FreeValue(ctx, k);
        }
        JS_SetPropertyStr(ctx, rec, "completed", JS_NewObjectProto(ctx, JS_NULL));
        JS_SetPropertyStr(ctx, rec, "before", JS_NewObjectProto(ctx, JS_NULL));
        goto out;
    }
    css_computed_list(el, "transition-property", &l.property);
    css_computed_list(el, "transition-duration", &l.duration);
    css_computed_list(el, "transition-delay", &l.delay);
    match = ct_match(ctx, &l);
    if (!JS_IsObject(rec)) {
        JSValue mk = ct_keys(ctx, match), ml = JS_GetPropertyStr(ctx, mk, "length");
        uint32_t mn = 0;

        JS_ToUint32(ctx, &mn, ml);
        JS_FreeValue(ctx, ml);
        JS_FreeValue(ctx, mk);
        if (mn == 0) {
            JS_FreeValue(ctx, match);
            css_computed_list_free(&l.property);
            css_computed_list_free(&l.duration);
            css_computed_list_free(&l.delay);
            goto out;
        }
        rec = ct_record(ctx, wrap, true);
        running = ct_get(ctx, rec, "running");
    }
    {
        JSValue completed = ct_get(ctx, rec, "completed"), g = ct_get(ctx, rec, "generation");
        int32_t gen = 0;

        ct_union(ctx, match, running);
        ct_union(ctx, match, completed);
        JS_FreeValue(ctx, completed);
        /* Level 2 §3.2: the generation a transition this event starts carries, one past the last. */
        JS_ToInt32(ctx, &gen, g);
        JS_FreeValue(ctx, g);
        JS_SetPropertyStr(ctx, rec, "generation", JS_NewInt32(ctx, gen + 1));
    }
    before = JS_NewObjectProto(ctx, JS_NULL);
    keys = ct_keys(ctx, match);
    len = JS_GetPropertyStr(ctx, keys, "length");
    JS_ToUint32(ctx, &n, len);
    for (i = 0; i < n; i++) {
        JSValue k = JS_GetPropertyUint32(ctx, keys, i), ix;
        const char *p = JS_ToCString(ctx, k);
        char *after = ct_value(el, p);
        int32_t idx = -1;

        ix = ct_get(ctx, match, p);
        JS_ToInt32(ctx, &idx, ix);
        JS_FreeValue(ctx, ix);
        DCHECK(after != NULL, "a longhand css_computed_models answers for computed to no value");
        ct_property(ctx, wrap, rec, &l, p, after, idx);
        if (idx >= 0) JS_SetPropertyStr(ctx, before, p, JS_NewString(ctx, after));
        free(after);
        JS_FreeCString(ctx, p);
        JS_FreeValue(ctx, k);
    }
    JS_SetPropertyStr(ctx, rec, "before", before);
    JS_FreeValue(ctx, match);
    css_computed_list_free(&l.property);
    css_computed_list_free(&l.duration);
    css_computed_list_free(&l.delay);
out:
    JS_FreeValue(ctx, len);
    JS_FreeValue(ctx, keys);
    JS_FreeValue(ctx, running);
    JS_FreeValue(ctx, rec);
    JS_FreeValue(ctx, wrap);
}

/* ---- CSS Transitions Level 2 §4.1 composite order -------------------------------------------------------------- */

/* The element §4.1 orders `animation` by: its owning element, or, for one canceled off it and not yet back on the
   global animation list, the owning element it had. JS_NULL for neither. */
static JSValue ct_order_owner(JSContext *ctx, JSValueConst animation)
{
    JSValue o = ct_slot(ctx, animation, "owner"), listed;
    int32_t pos = 0;

    if (JS_IsObject(o)) return o;
    JS_FreeValue(ctx, o);
    listed = ct_slot(ctx, animation, "listed");
    JS_ToInt32(ctx, &pos, listed);
    if (pos != 0) return JS_NULL;
    o = ct_slot(ctx, animation, "formerOwner");
    if (!JS_IsObject(o)) { JS_FreeValue(ctx, o); return JS_NULL; }
    return o;
}

bool css_transitions_is(JSContext *ctx, JSValueConst v)
{
    JSValue p;
    bool is;

    if (!animation_is(ctx, v)) return false;
    p = ct_slot(ctx, v, "cssTransitionProperty");
    is = JS_IsString(p);
    JS_FreeValue(ctx, p);
    return is;
}

bool css_transitions_has_owning_element(JSContext *ctx, JSValueConst animation)
{
    JSValue o;
    bool has;

    if (!css_transitions_is(ctx, animation)) return false;
    o = ct_slot(ctx, animation, "owner");
    has = JS_IsObject(o);
    JS_FreeValue(ctx, o);
    return has;
}

bool css_transitions_owned(JSContext *ctx, JSValueConst animation)
{
    JSValue o;
    bool owned;

    if (!css_transitions_is(ctx, animation)) return false;
    o = ct_order_owner(ctx, animation);
    owned = JS_IsObject(o);
    JS_FreeValue(ctx, o);
    return owned;
}

int css_transitions_order(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    JSValue oa = ct_order_owner(ctx, a), ob = ct_order_owner(ctx, b);
    int r;

    DCHECK(JS_IsObject(oa) && JS_IsObject(ob), "CSS Transitions §4.1 ordered a transition with no owning element");
    r = css_animations_tree_order(node_of(oa), node_of(ob));
    if (r == 0) {
        JSValue ga = ct_slot(ctx, a, "cssTransitionGeneration"), gb = ct_slot(ctx, b, "cssTransitionGeneration");
        int32_t xa = 0, xb = 0;

        JS_ToInt32(ctx, &xa, ga);
        JS_ToInt32(ctx, &xb, gb);
        r = xa < xb ? -1 : xa > xb;
        JS_FreeValue(ctx, ga);
        JS_FreeValue(ctx, gb);
    }
    if (r == 0) {
        JSValue pa = ct_slot(ctx, a, "cssTransitionProperty"), pb = ct_slot(ctx, b, "cssTransitionProperty");
        const char *sa = JS_ToCString(ctx, pa), *sb = JS_ToCString(ctx, pb);

        CHECK(sa != NULL && sb != NULL, "CSS Transitions: OOM reading a transition's property name");
        /* "in ascending order by the Unicode codepoints": the names are ASCII, so bytes order as code points. */
        r = strcmp(sa, sb);
        JS_FreeCString(ctx, sa);
        JS_FreeCString(ctx, sb);
        JS_FreeValue(ctx, pa);
        JS_FreeValue(ctx, pb);
    }
    JS_FreeValue(ctx, oa);
    JS_FreeValue(ctx, ob);
    return r;
}

/* ---- Level 2 §6.1 The CSSTransition interface ------------------------------------------------------------------ */

/* `readonly attribute CSSOMString transitionProperty`: "The expanded transition property name of this
   transition." */
static JSValue js_css_transition_property(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue v;

    (void)magic;
    if (!animation_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "'transitionProperty' getter called on a non-CSSTransition");
    v = ct_slot(ctx, this_val, "cssTransitionProperty");
    if (!JS_IsString(v)) {
        JS_FreeValue(ctx, v);
        return JS_ThrowTypeError(ctx, "'transitionProperty' getter called on a non-CSSTransition");
    }
    return v;
}

static void css_transitions_install_realm(JSContext *ctx)
{
    JSValue base = animation_proto(ctx), proto, prev;

    prev = JS_GetClassProto(ctx, g_class);
    DCHECK(JS_IsNull(prev), "css_transitions_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);
    proto = JS_NewObjectProto(ctx, base);   /* Level 2 §6.1: `interface CSSTransition : Animation` */
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "CSSTransition.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "CSSTransition");
    idl_install_accessor(ctx, proto, "transitionProperty", js_css_transition_property, 0, -1);
    JS_SetClassProto(ctx, g_class, proto);
}

void css_transitions_install(JSContext *ctx, JSValueConst global)
{
    JSValue proto = JS_GetClassProto(ctx, g_class), ctor;

    DCHECK(!JS_IsNull(proto), "CSSTransition was installed in a realm with no prototype for it");
    ctor = idl_interface_object(ctx, "CSSTransition", proto);
    CHECK(!JS_IsException(ctor), "the CSSTransition interface object could not be allocated");
    JS_FreeValue(ctx, proto);
    idl_define_global_property_reference(ctx, global, "CSSTransition", ctor);
}

void css_transitions_init(JSContext *ctx)
{
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(g_rt == NULL, "css_transitions_init ran twice — CSSTransition is declared once per agent");
    g_rt = rt;
    {
        JSClassDef def = { "CSSTransition" };

        JS_NewClassID(rt, &g_class);
        CHECK(JS_NewClass(rt, g_class, &def) == 0, "CSSTransition's prototype slot could not be declared");
    }
    g_key = JS_NewPrivateSymbol(ctx, "cssTransitions");
    CHECK(!JS_IsException(g_key), "the CSS transitions key could not be allocated");
    agent_state_ptr("animation", &g_rt, "the runtime CSS Transitions Level 2 §6.1 was declared in");
    agent_state_class("animation", &g_class, "CSS Transitions Level 2 §6.1 CSSTransition's prototype slot");
    agent_state_value("animation", &g_key, "the private key an element's CSS transitions record lives under");
    realm_declare_intrinsic(css_transitions_install_realm);
}

void css_transitions_free(JSRuntime *rt)
{
    DCHECK(g_rt == rt, "CSSTransition was released against a runtime other than the one it was declared in");
    JS_FreeValueRT(rt, g_key);
    agent_state_reached("animation");   /* animation_free undoes the row's slots, these included */
}
