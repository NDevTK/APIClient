/* CSS Transitions' running and completed transitions and CSSTransition objects. See css_transitions.h. */
#include <math.h>
#include <stdio.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/animation/animation.h"
#include "core/animation/animation_timeline.h"
#include "core/animation/animation_holder.h"
#include "core/animation/css_animations.h"
#include "core/animation/css_interpolation.h"
#include "core/animation/css_transition_events.h"
#include "core/animation/css_transitions.h"
#include "core/animation/effect_stack.h"
#include "core/animation/keyframe_list.h"
#include "core/css/css_cascade_pass.h"
#include "core/layout/layout_job.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_keyword.h"
#include "core/css/css_length.h"
#include "core/css/css_property_id.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_time_value.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT */

static JSRuntime *g_rt;
static JSClassID g_class;              /* CSSTransition's prototype slot; instances are Animation's class */
static JSValue g_key = JS_UNDEFINED;   /* the private Symbol an element's transition record lives under */
static JSValue g_style_key = JS_UNDEFINED;   /* the private Symbol an element's before-change style lives under */

static JSValue ct_get(JSContext *ctx, JSValueConst obj, const char *k) { return JS_GetPropertyStr(ctx, obj, k); }

static JSValue ct_slot(JSContext *ctx, JSValueConst animation, const char *k)
{
    JSValue slots = animation_slots(ctx, animation), v = JS_GetPropertyStr(ctx, slots, k);

    JS_FreeValue(ctx, slots);
    return v;
}

/* ---- the element's record --------------------------------------------------------------------------------- */

/* `el`'s record: `running` (property -> CSSTransition), `completed` (property -> the completed transition's end
   value) and `generation` (the last one it was given), each object null-prototyped. Made when absent and `make`,
   else JS_UNDEFINED. OWNED. */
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

/* Level 2 §3.2's transition generation of the transitions this event starts on the element: one past the last. */
static void ct_generation_next(JSContext *ctx, JSValueConst rec)
{
    JSValue g = ct_get(ctx, rec, "generation");
    int32_t gen = 0;

    JS_ToInt32(ctx, &gen, g);
    JS_FreeValue(ctx, g);
    JS_SetPropertyStr(ctx, rec, "generation", JS_NewInt32(ctx, gen + 1));
}

static void ct_delete(JSContext *ctx, JSValueConst set, const char *k)
{
    JSAtom a = JS_NewAtom(ctx, k);

    JS_DeleteProperty(ctx, set, a, 0);
    JS_FreeAtom(ctx, a);
}

/* Adds the transition `a` (owned) of `prop` to `el`'s running set, whose values its computed style reads. */
static void ct_run(JSContext *ctx, lxb_dom_element_t *el, JSValueConst running, const char *prop, JSValue a)
{
    JS_SetPropertyStr(ctx, running, prop, a);
    css_cascade_effect_written(el, css_property_effect_reach(prop, el));
}

static void ct_unrun(JSContext *ctx, lxb_dom_element_t *el, JSValueConst running, const char *prop)
{
    ct_delete(ctx, running, prop);
    css_cascade_effect_written(el, css_property_effect_reach(prop, el));
}

/* Level 2 §3's cancel a transition: disassociate it from its owning element, then Web Animations §4.5.14's
   cancel an animation. */
static void ct_cancel(JSContext *ctx, lxb_dom_element_t *el, JSValueConst running, const char *prop)
{
    JSValue a = ct_get(ctx, running, prop), slots;

    DCHECK(css_transitions_is(ctx, a), "an element's running set holds something that is not a CSSTransition");
    css_transitions_cancel_event(ctx, a);
    slots = animation_slots(ctx, a);
    JS_SetPropertyStr(ctx, slots, "formerOwner", JS_GetPropertyStr(ctx, slots, "owner"));
    JS_SetPropertyStr(ctx, slots, "owner", JS_NULL);
    JS_FreeValue(ctx, slots);
    animation_cancel(ctx, a);
    JS_FreeValue(ctx, a);
    ct_unrun(ctx, el, running, prop);
}

/* ---- matching transition-property values ------------------------------------------------------------------- */

typedef struct {
    CssComputedList property, duration, timing, delay;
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

/* Level 1 §3's matching transition-property value of `prop` as its item's index, or -1: the last item naming it (Level 1
   §2.1: `all` names every property, a shorthand its longhands). An item with a combined duration of 0s or less is left
   out, since no transition can start from it.
   Named residual. Not covered: a discrete property with `allow-discrete`, and a custom property. Next diff:
   discrete transitions (Level 2 §2.5 "The transition-behavior Property"). Its absence shows as no CSSTransition
   for such a property. */
static int ct_matching(const CtLists *l, const char *prop)
{
    int i;

    for (i = l->property.n - 1; i >= 0; i--) {
        const char *item = l->property.v[i];
        const char *const *lh;
        double duration, delay;
        unsigned n = 0, k;

        if (strcmp(item, "none") == 0 || ct_combined(l, i, &duration, &delay) <= 0) continue;
        if (strcmp(item, "all") == 0 || strcmp(item, prop) == 0) return i;
        lh = css_shorthand_longhands(item, &n);
        for (k = 0; lh != NULL && k < n; k++)
            if (strcmp(lh[k], prop) == 0) return i;
    }
    return -1;
}

/* Whether a listed property is a longhand of CSSOM §2 "Terminology"'s supported set here (`vertical-align` is a shorthand). */
static bool ct_supported(const char *prop)
{
    return cssom_supported_css_property_named(prop) != NULL && !css_shorthand_is_shorthand(prop);
}

/* `prop`'s computed value on `el` as the text Level 1 §3 compares, a length's being its example, which is what C
   compares. OWNED. */
static char *ct_value(lxb_dom_element_t *el, const char *prop)
{
    return css_computed_text(el, prop);
}

/* ---- the before-change style ------------------------------------------------------------------------------- */

/* Level 1 §3's before-change style is "the computed values of all properties on the element as of the previous style
   change event". Only an interpolable longhand starts a transition, so an element the event found rendered holds, on its
   wrapper, one text of the longhands css_interpolation_property_at lists that this engine supports: in that order, a field
   per property whose value its declarations and its inheritance decide. A property with no field is one that is not
   inherited and that nothing on the element declares, whose value is the initial one computed
   (css_cascade_pass_initial_box).
   A field is CT_FIELD, the property's index in two digits of base 64, and the computed value as CSSOM serializes it;
   CT_FIELD is a control character CSSOM's serialize a string escapes, so no value holds it. */
#define CT_FIELD '\x1f'
#define CT_DIGIT '0'

/* A set of the listed properties, by index. */
typedef struct { uint64_t w[CSS_INTERPOLATION_WORDS]; } CtSet;

static void ct_set_add(CtSet *s, size_t k) { s->w[k / 64] |= UINT64_C(1) << (k % 64); }
static bool ct_set_has(const CtSet *s, size_t k) { return (s->w[k / 64] >> (k % 64)) & 1u; }

static bool ct_set_empty(const CtSet *s)
{
    size_t i;

    for (i = 0; i < CSS_INTERPOLATION_WORDS; i++)
        if (s->w[i] != 0) return false;
    return true;
}

typedef struct { char *v; size_t n, cap; } CtText;

static void ct_text_put(CtText *t, const char *v, size_t n)
{
    if (t->n + n + 1 > t->cap) {
        t->cap = (t->n + n + 1) * 2;
        t->v = realloc(t->v, t->cap);
        CHECK(t->v != NULL, "CSS Transitions: OOM taking an element's before-change style");
    }
    memcpy(t->v + t->n, v, n);
    t->n += n;
    t->v[t->n] = '\0';
}

/* A field of a style text: its property's index and its value, `n` bytes, borrowed. */
typedef struct { size_t at; const char *v; size_t n; } CtField;

/* Reads the field `*p` stands at and moves past it; false at the text's end. */
static bool ct_field_next(const char **p, CtField *f)
{
    const char *s = *p;

    if (*s == '\0') return false;
    DCHECK(s[0] == CT_FIELD && s[1] >= CT_DIGIT && s[2] >= CT_DIGIT, "a before-change style text is not a run of fields");
    f->at = (size_t)(s[1] - CT_DIGIT) * 64 + (size_t)(s[2] - CT_DIGIT);
    f->v = s + 3;
    f->n = strcspn(f->v, "\x1f");
    *p = f->v + f->n;
    return true;
}

static void ct_field_put(CtText *t, const CtField *f)
{
    const char head[3] = { CT_FIELD, (char)(CT_DIGIT + f->at / 64), (char)(CT_DIGIT + f->at % 64) };

    ct_text_put(t, head, sizeof head);
    ct_text_put(t, f->v, f->n);
}

/* The listed properties whose computed value reads another property of their element, as { read, reader }:
   css-backgrounds-3 §3.3's border widths are 0 under a style of `none`, a `font-size` a generic family sets reads
   `font-family`, and css-sizing-4 §5.1's intrinsic sizes gain an `auto` beside `content-visibility: auto`. */
static const char *const CT_READS[][2] = {
    { "border-top-style", "border-top-width" },       { "border-right-style", "border-right-width" },
    { "border-bottom-style", "border-bottom-width" }, { "border-left-style", "border-left-width" },
    { "font-family", "font-size" },                   { "content-visibility", "contain-intrinsic-width" },
    { "content-visibility", "contain-intrinsic-height" },
};

/* The listed properties whose value on `el` its own declarations decide. */
static void ct_declared(lxb_dom_element_t *el, CtSet *own)
{
    const char *name;
    uint32_t at = 0;

    while (cssom_cascaded_next(el, &at, &name)) {
        int k = css_interpolation_property_index(name);
        size_t i;

        /* `border` resets `border-image-*`, longhands outside the supported set. */
        if (k >= 0 && ct_supported(name)) ct_set_add(own, (size_t)k);
        for (i = 0; i < sizeof CT_READS / sizeof CT_READS[0]; i++)
            if (strcmp(CT_READS[i][0], name) == 0)
                ct_set_add(own, (size_t)css_interpolation_property_index(CT_READS[i][1]));
    }
}

/* The before-change style text this event leaves for `el`, whose parent element on the flattened tree holds `parent`, or NULL
   where it holds none: an inherited property nothing on `el` declares has the parent's field. OWNED. */
static char *ct_style_text(lxb_dom_element_t *el, const char *parent)
{
    CtText t = { NULL, 0, 0 };
    CtSet own = { { 0 } };
    CtField up = { 0 }, f;
    const char *p, *name;
    bool more;

    ct_declared(el, &own);
    for (f.at = 0; parent == NULL && (name = css_interpolation_property_at(f.at)) != NULL; f.at++)
        if (ct_supported(name) && css_property_inherited(name)) ct_set_add(&own, f.at);
    p = parent != NULL ? parent : "";
    more = ct_field_next(&p, &up);
    ct_text_put(&t, "", 0);
    for (f.at = 0; (name = css_interpolation_property_at(f.at)) != NULL; f.at++) {
        while (more && up.at < f.at) more = ct_field_next(&p, &up);
        if (ct_set_has(&own, f.at)) {
            char *v = ct_value(el, name);

            f.v = v;
            f.n = strlen(v);
            DCHECKF(strchr(v, CT_FIELD) == NULL, "`%s` computed to a value holding the field separator", name);
            ct_field_put(&t, &f);
            free(v);
        } else if (more && up.at == f.at && css_property_inherited(name)) {
            ct_field_put(&t, &up);
        }
    }
    return t.v;
}

/* The value of the listed property `k` in the style text `style` of `el`. OWNED. */
static char *ct_style_value(lxb_dom_element_t *el, const char *style, size_t k)
{
    const char *p = style, *name = css_interpolation_property_at(k);
    CtField f;
    char *v;

    while (ct_field_next(&p, &f)) {
        if (f.at != k) continue;
        v = strndup(f.v, f.n);
        CHECK(v != NULL, "CSS Transitions: OOM reading a before-change value");
        return v;
    }
    DCHECKF(!css_property_inherited(name), "a before-change style holds no value of `%s`, which is "
            "inherited", name);
    return ct_value(css_cascade_pass_initial_box(el), name);
}

/* Adds the properties whose field differs between the texts `a` and `b`, or that one of them has none of. */
static void ct_style_differs(const char *a, const char *b, CtSet *out)
{
    CtField x, y;
    bool in_a = ct_field_next(&a, &x), in_b = ct_field_next(&b, &y);

    while (in_a || in_b) {
        bool take_a = in_a && (!in_b || x.at <= y.at), take_b = in_b && (!in_a || y.at <= x.at);

        if (!take_a || !take_b || x.n != y.n || memcmp(x.v, y.v, x.n) != 0) ct_set_add(out, take_a ? x.at : y.at);
        if (take_a) in_a = ct_field_next(&a, &x);
        if (take_b) in_b = ct_field_next(&b, &y);
    }
}

/* A dev build reads every listed property of the first, second, fourth, ... element an event updates and compares: a computed
   value that depends on another property of its element, which CT_READS does not name, shows here. */
static void ct_style_check(lxb_dom_element_t *el, const char *style)
{
#if APICLIENT_DEV
    STATIC_INSTRUMENT static unsigned long long n;
    const char *name;
    size_t k;

    n++;
    if ((n & (n - 1)) != 0) return;
    APICLIENT_UNPRICED_BLOCK
        for (k = 0; (name = css_interpolation_property_at(k)) != NULL; k++) {
            char *now, *held;

            if (!ct_supported(name)) continue;
            now = ct_value(el, name);
            held = ct_style_value(el, style, k);
            DCHECKF(strcmp(now, held) == 0, "a before-change style says `%s: %s` where the element computes `%s`: name what "
                    "the value reads in CT_READS", name, held, now);
            free(now);
            free(held);
        }
#else
    (void)el; (void)style;
#endif
}

/* The before-change style `wrap` holds, or NULL for an element the previous event did not find rendered in the
   document. Release with JS_FreeCString. */
static const char *ct_style_held(JSContext *ctx, JSValueConst wrap)
{
    JSAtom k = JS_ValueToAtom(ctx, g_style_key);
    JSValue v = JS_UNDEFINED;
    const char *s = NULL;

    CHECK(k != JS_ATOM_NULL, "the before-change style key could not be reached");
    if (JS_GetOwnSlot(ctx, &v, wrap, k) > 0 && JS_IsString(v)) {
        s = JS_ToCString(ctx, v);
        CHECK(s != NULL, "CSS Transitions: OOM reading a before-change style");
    }
    JS_FreeValue(ctx, v);
    JS_FreeAtom(ctx, k);
    return s;
}

/* Hold `style` as `wrap`'s before-change style, or drop the one it holds when `style` is NULL; dropping none
   writes nothing. */
static void ct_style_hold(JSContext *ctx, JSValueConst wrap, const char *style)
{
    JSAtom k = JS_ValueToAtom(ctx, g_style_key);
    JSValue v = JS_UNDEFINED;

    CHECK(k != JS_ATOM_NULL, "the before-change style key could not be reached");
    if (style != NULL) {
        /* The runtime's one string of that text: elements of one style, and every world's record of an element, hold
           the same one. */
        JSAtom text = JS_NewAtom(ctx, style);

        CHECK(text != JS_ATOM_NULL, "CSS Transitions: OOM holding a before-change style");
        JS_DefinePropertyValue(ctx, (JSValue)wrap, k, JS_AtomToString(ctx, text), JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
        JS_FreeAtom(ctx, text);
    } else if (JS_GetOwnSlot(ctx, &v, wrap, k) > 0)
        JS_DeleteProperty(ctx, wrap, k, 0);
    JS_FreeValue(ctx, v);
    JS_FreeAtom(ctx, k);
}

/* ---- starting, completing and canceling --------------------------------------------------------------------- */

/* Level 1 §3's start a transition of `prop` from `start` to `end` on `el`, its timing item `i`'s,
   with Level 2 §3.2's `generation`, the reversing-adjusted start value `reversing` and the reversing shortening
   factor `factor` (§3.1 "Faster reversing of interrupted transitions"), which scales the duration and a negative
   delay. OWNED: the CSSTransition. */
static JSValue ct_start(JSContext *ctx, lxb_dom_element_t *el, const CtLists *l, int i, const char *prop,
                        const char *start, const char *end, int32_t generation, const char *reversing,
                        double factor)
{
    JSValue fx = JS_NewObjectProto(ctx, JS_NULL), proto = JS_GetClassProto(ctx, g_class);
    JSValue tl = animation_timeline_default(ctx), a, slots;
    KeyframeList frames = { .computed = true };
    double duration, delay;
    char *text;

    layout_job_told_page();
    CHECK(!JS_IsException(fx), "a CSS transition's effect timing could not be allocated");
    (void)ct_combined(l, i, &duration, &delay);
    DCHECK(factor > 0 && factor <= 1, "a transition was started with a reversing shortening factor outside (0, 1]");
    /* The effect timing Chrome 155 gives a transition (css24-chrome/xfill.html): one iteration, fill backwards,
       and the matching transition-timing-function item as the effect easing (css25-chrome/rev.html). */
    JS_SetPropertyStr(ctx, fx, "duration", JS_NewFloat64(ctx, fmax(duration, 0) * factor));
    JS_SetPropertyStr(ctx, fx, "delay", JS_NewFloat64(ctx, delay < 0 ? delay * factor : delay));
    JS_SetPropertyStr(ctx, fx, "easing", JS_NewString(ctx, ct_item(&l->timing, i)));
    JS_SetPropertyStr(ctx, fx, "iterations", JS_NewFloat64(ctx, 1));
    JS_SetPropertyStr(ctx, fx, "endDelay", JS_NewFloat64(ctx, 0));
    JS_SetPropertyStr(ctx, fx, "iterationStart", JS_NewFloat64(ctx, 0));
    JS_SetPropertyStr(ctx, fx, "direction", JS_NewString(ctx, "normal"));
    JS_SetPropertyStr(ctx, fx, "fill", JS_NewString(ctx, "backwards"));
    keyframe_declare(keyframe_list_add(&frames, 0, "linear", KEYFRAME_COMPOSITE_AUTO), prop, start);
    keyframe_declare(keyframe_list_add(&frames, 1, "linear", KEYFRAME_COMPOSITE_AUTO), prop, end);
    text = keyframe_list_text(&frames);
    keyframe_list_free(&frames);
    JS_SetPropertyStr(ctx, fx, "frames", JS_NewString(ctx, text));
    JS_SetPropertyStr(ctx, fx, "composite", JS_NewString(ctx, "replace"));
    free(text);
    /* CSS Transitions Level 2 §4.1: "not added to the global animation list when they are created". */
    a = animation_create(ctx, proto, tl, fx, false);
    slots = animation_slots(ctx, a);
    animation_holder_own(ctx, a, el);
    JS_SetPropertyStr(ctx, slots, "cssTransitionProperty", JS_NewString(ctx, prop));
    JS_SetPropertyStr(ctx, slots, "cssTransitionEnd", JS_NewString(ctx, end));
    JS_SetPropertyStr(ctx, slots, "cssTransitionReversingStart", JS_NewString(ctx, reversing));
    JS_SetPropertyStr(ctx, slots, "cssTransitionShortening", JS_NewFloat64(ctx, factor));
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

/* A number slot of `animation`. */
static double ct_slot_number(JSContext *ctx, JSValueConst animation, const char *k)
{
    JSValue v = ct_slot(ctx, animation, k);
    double d = 0;

    DCHECK(JS_IsNumber(v), "a CSSTransition's number slot is absent: ct_start writes every one");
    JS_ToFloat64(ctx, &d, v);
    JS_FreeValue(ctx, v);
    return d;
}

/* Level 1 §3's arms for a running transition `run` of `prop` whose end value is not `after`, with matching item
   `idx`: cancel it, and start a reversed (§3.1) or a new transition from its current value where that value and
   `after` are transitionable and differ. */
static void ct_interrupt(JSContext *ctx, JSValueConst rec, lxb_dom_element_t *el,
                         const CtLists *l, const char *prop, const char *after, int idx, JSValueConst run)
{
    JSValue running = ct_get(ctx, rec, "running"), rs = ct_slot(ctx, run, "cssTransitionReversingStart");
    JSValue re = ct_slot(ctx, run, "cssTransitionEnd"), g = ct_get(ctx, rec, "generation");
    const char *reversing = JS_ToCString(ctx, rs), *end = JS_ToCString(ctx, re);
    double progress, old_factor = ct_slot_number(ctx, run, "cssTransitionShortening"), duration, delay, factor;
    char *current = effect_stack_animation_value(ctx, el, run, prop, &progress);
    int32_t gen = 0;

    CHECK(reversing != NULL && end != NULL, "CSS Transitions: OOM reading a transition's values");
    DCHECK(current != NULL, "a running CSS transition is not in effect: its effect fills backwards and it leaves the running set "
                            "when it finishes");
    JS_ToInt32(ctx, &gen, g);
    ct_cancel(ctx, el, running, prop);
    if (strcmp(current, after) != 0 && css_interpolation_merges(ctx, prop, current, after) &&
        ct_combined(l, idx, &duration, &delay) > 0) {
        if (strcmp(reversing, after) == 0) {
            factor = fmin(fabs(progress * old_factor + 1 - old_factor), 1);
            /* A factor of 0 is a transition whose current value is its reversing-adjusted start, which equals
               `after`, so the arm above has already cancelled it. */
            DCHECK(factor > 0, "a reversal reached a shortening factor of 0 with the current value unequal to the "
                               "after-change value");
            ct_run(ctx, el, running, prop, ct_start(ctx, el, l, idx, prop, current, after, gen, end, factor));
        } else {
            ct_run(ctx, el, running, prop, ct_start(ctx, el, l, idx, prop, current, after, gen, current, 1));
        }
    }
    free(current);
    JS_FreeCString(ctx, reversing);
    JS_FreeCString(ctx, end);
    JS_FreeValue(ctx, rs);
    JS_FreeValue(ctx, re);
    JS_FreeValue(ctx, g);
    JS_FreeValue(ctx, running);
}

/* Level 1 §3's steps for one property `prop` of `el` whose before-change value is `b` (NULL where the element
   has no before-change style) and after-change value is `after`, both borrowed, with matching item `idx` (-1
   for none). */
static void ct_property(JSContext *ctx, JSValueConst rec, lxb_dom_element_t *el,
                        const CtLists *l, const char *prop, const char *b, const char *after, int idx)
{
    JSValue running = ct_get(ctx, rec, "running"), completed = ct_get(ctx, rec, "completed");
    JSValue run = ct_get(ctx, running, prop), done = ct_get(ctx, completed, prop);
    const char *c = JS_IsString(done) ? JS_ToCString(ctx, done) : NULL;

    /* Level 1 §5 "Completion of transitions": a transition past its end time moves to the completed set. */
    if (JS_IsObject(run) && strcmp(animation_play_state(ctx, run), "finished") == 0) {
        JSValue end = ct_slot(ctx, run, "cssTransitionEnd");

        ct_unrun(ctx, el, running, prop);
        JS_SetPropertyStr(ctx, completed, prop, JS_DupValue(ctx, end));
        JS_FreeCString(ctx, c);
        c = JS_ToCString(ctx, end);
        JS_FreeValue(ctx, end);
        JS_FreeValue(ctx, run);
        run = JS_UNDEFINED;
    }
    if (!JS_IsObject(run)) {
        if (b != NULL && strcmp(b, after) != 0 && css_interpolation_merges(ctx, prop, b, after) &&
            (c == NULL || strcmp(c, after) != 0) &&
            idx >= 0) {
            JSValue g = ct_get(ctx, rec, "generation");
            int32_t gen = 0;

            JS_ToInt32(ctx, &gen, g);
            JS_FreeValue(ctx, g);
            ct_delete(ctx, completed, prop);
            ct_run(ctx, el, running, prop, ct_start(ctx, el, l, idx, prop, b, after, gen, b, 1));
        } else if (c != NULL && strcmp(c, after) != 0) {
            ct_delete(ctx, completed, prop);
        }
    }
    if (JS_IsObject(run) && idx < 0) {
        ct_cancel(ctx, el, running, prop);
    } else if (JS_IsObject(run) && !ct_slot_is(ctx, run, "cssTransitionEnd", after)) {
        ct_interrupt(ctx, rec, el, l, prop, after, idx, run);
    }
    if (c != NULL && idx < 0) ct_delete(ctx, completed, prop);
    JS_FreeCString(ctx, c);
    JS_FreeValue(ctx, done);
    JS_FreeValue(ctx, run);
    JS_FreeValue(ctx, completed);
    JS_FreeValue(ctx, running);
}

/* Adds the properties a record's set holds. */
static void ct_set_add_keys(JSContext *ctx, CtSet *into, JSValueConst set)
{
    JSValue keys = ct_keys(ctx, set), len = JS_GetPropertyStr(ctx, keys, "length");
    uint32_t n = 0, i;

    JS_ToUint32(ctx, &n, len);
    for (i = 0; i < n; i++) {
        JSValue k = JS_GetPropertyUint32(ctx, keys, i);
        const char *p = JS_ToCString(ctx, k);
        int at;

        CHECK(p != NULL, "CSS Transitions: OOM reading a transition's property");
        at = css_interpolation_property_index(p);
        DCHECKF(at >= 0, "an element's transitions name `%s`, which does not interpolate", p);
        ct_set_add(into, (size_t)at);
        JS_FreeCString(ctx, p);
        JS_FreeValue(ctx, k);
    }
    JS_FreeValue(ctx, len);
    JS_FreeValue(ctx, keys);
}

JSValue css_transitions_running(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue holder = animation_holder_peek(ctx, el);
    JSValue out = JS_NewArrayInternal(ctx), rec, running, keys, len;
    uint32_t n = 0, i;

    /* Only an element the style change event updated holds a record. */
    if (!JS_IsObject(holder)) return out;
    rec = ct_record(ctx, holder, false);
    JS_FreeValue(ctx, holder);
    if (!JS_IsObject(rec)) return out;
    running = ct_get(ctx, rec, "running");
    keys = ct_keys(ctx, running);
    len = JS_GetPropertyStr(ctx, keys, "length");
    JS_ToUint32(ctx, &n, len);
    for (i = 0; i < n; i++) {
        JSValue k = JS_GetPropertyUint32(ctx, keys, i);
        JSAtom prop = JS_ValueToAtom(ctx, k);

        JS_DefinePropertyValueUint32(ctx, out, i, JS_GetProperty(ctx, running, prop), JS_PROP_C_W_E);
        JS_FreeAtom(ctx, prop);
        JS_FreeValue(ctx, k);
    }
    JS_FreeValue(ctx, len);
    JS_FreeValue(ctx, keys);
    JS_FreeValue(ctx, running);
    JS_FreeValue(ctx, rec);
    return out;
}

/* Level 2 §3: an element not rendered runs no transition and has no before-change style for the next event. */
void css_transitions_update_unrendered(lxb_dom_element_t *el)
{
    JSContext *ctx = ct_realm(el);
    JSValue holder = animation_holder_peek(ctx, el), rec, running, keys, len;
    uint32_t n = 0, i;

    if (!JS_IsObject(holder)) return;
    ct_style_hold(ctx, holder, NULL);
    rec = ct_record(ctx, holder, false);
    JS_FreeValue(ctx, holder);
    if (!JS_IsObject(rec)) return;
    running = ct_get(ctx, rec, "running");
    keys = ct_keys(ctx, running);
    len = JS_GetPropertyStr(ctx, keys, "length");
    JS_ToUint32(ctx, &n, len);
    for (i = 0; i < n; i++) {
        JSValue k = JS_GetPropertyUint32(ctx, keys, i);
        const char *p = JS_ToCString(ctx, k);

        ct_cancel(ctx, el, running, p);
        JS_FreeCString(ctx, p);
        JS_FreeValue(ctx, k);
    }
    JS_SetPropertyStr(ctx, rec, "completed", JS_NewObjectProto(ctx, JS_NULL));
    JS_FreeValue(ctx, len);
    JS_FreeValue(ctx, keys);
    JS_FreeValue(ctx, running);
    JS_FreeValue(ctx, rec);
}

/* Named residual. Not covered: an element removed from the document keeps its running transitions and its
   completed set, which Level 1 §3 says "implementations must cancel" and remove. Next diff: that cancellation in
   css_transitions_removing_steps. Its absence shows as a removed element's CSSTransition still `running`. */
void css_transitions_update(lxb_dom_element_t *el)
{
    JSContext *ctx = ct_realm(el);
    JSValue holder, rec, up;
    lxb_dom_element_t *parent;
    const char *held, *inherited = NULL;
    char *style;
    CtSet asked = { { 0 } };

    DCHECK(g_rt != NULL, "an element's CSS transitions were updated before CSSTransition was declared");
    DCHECK(!css_cascade_pass_animations_apply(), "an element's CSS transitions were updated from a cascade that "
                                                  "applies them; Level 1 §3's after-change style excludes them");
    if (ct_not_rendered(el)) {
        css_transitions_update_unrendered(el);
        return;
    }
    /* The parent was updated before `el` in tree order; one the event does not walk (a slot) holds no style. */
    parent = css_parent_element(el);
    up = parent != NULL ? animation_holder_peek(ctx, parent) : JS_UNDEFINED;
    if (JS_IsObject(up)) inherited = ct_style_held(ctx, up);
    JS_FreeValue(ctx, up);
    holder = animation_holder(ctx, el);
    rec = ct_record(ctx, holder, false);
    held = ct_style_held(ctx, holder);
    style = ct_style_text(el, inherited);
    ct_style_check(el, style);
    if (held != NULL) ct_style_differs(held, style, &asked);
    if (JS_IsObject(rec)) {
        JSValue running = ct_get(ctx, rec, "running"), completed = ct_get(ctx, rec, "completed");

        ct_set_add_keys(ctx, &asked, running);
        ct_set_add_keys(ctx, &asked, completed);
        JS_FreeValue(ctx, completed);
        JS_FreeValue(ctx, running);
    }
    /* Level 1 §3 decides nothing for a property whose value did not change and that has neither a running nor a completed
       transition. */
    if (!ct_set_empty(&asked)) {
        const char *p;
        CtLists l;
        size_t k;

        css_computed_list(el, "transition-property", &l.property);
        css_computed_list(el, "transition-duration", &l.duration);
        css_computed_list(el, "transition-timing-function", &l.timing);
        css_computed_list(el, "transition-delay", &l.delay);
        if (JS_IsObject(rec)) ct_generation_next(ctx, rec);
        for (k = 0; (p = css_interpolation_property_at(k)) != NULL; k++) {
            char *before, *after;
            int idx;

            /* Chrome 159 starts, interrupts and completes no transition of a property a CSS animation has. */
            if (!ct_set_has(&asked, k) || effect_stack_animates(ctx, el, p)) continue;
            idx = ct_matching(&l, p);
            if (!JS_IsObject(rec)) {
                if (idx < 0) continue;
                rec = ct_record(ctx, holder, true);
                ct_generation_next(ctx, rec);
            }
            before = held != NULL ? ct_style_value(el, held, k) : NULL;
            after = ct_value(el, p);
            ct_property(ctx, rec, el, &l, p, before, after, idx);
            free(before);
            free(after);
        }
        css_computed_list_free(&l.property);
        css_computed_list_free(&l.duration);
        css_computed_list_free(&l.timing);
        css_computed_list_free(&l.delay);
    }
    /* The after-change style is the next event's before-change style. */
    if (held == NULL || strcmp(held, style) != 0) ct_style_hold(ctx, holder, style);
    free(style);
    JS_FreeCString(ctx, held);
    JS_FreeCString(ctx, inherited);
    JS_FreeValue(ctx, rec);
    JS_FreeValue(ctx, holder);
}

bool css_transitions_found_rendered(JSContext *ctx, JSValueConst holder)
{
    const char *style = ct_style_held(ctx, holder);
    const bool found = style != NULL;

    JS_FreeCString(ctx, style);
    return found;
}

void css_transitions_removing_steps(JSContext *ctx, JSValueConst element)
{
    static const char *const PSEUDO[] = { "::before", "::after" };

    DCHECK(g_rt != NULL, "an element's removing steps reached CSS transitions before CSSTransition was declared");
    ct_style_hold(ctx, element, NULL);
    for (size_t i = 0; i < sizeof PSEUDO / sizeof PSEUDO[0]; i++) {
        JSValue name = JS_NewString(ctx, PSEUDO[i]), holder = animation_holder_for(ctx, element, name, false);

        if (JS_IsObject(holder)) ct_style_hold(ctx, holder, NULL);
        JS_FreeValue(ctx, holder);
        JS_FreeValue(ctx, name);
    }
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
    if (r == 0) r = css_animations_pseudo_order(ctx, a, b);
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
    g_style_key = JS_NewPrivateSymbol(ctx, "cssBeforeChangeStyle");
    CHECK(!JS_IsException(g_style_key), "the before-change style key could not be allocated");
    agent_state_ptr("animation", &g_rt, "the runtime CSS Transitions Level 2 §6.1 was declared in");
    agent_state_class("animation", &g_class, "CSS Transitions Level 2 §6.1 CSSTransition's prototype slot");
    agent_state_value("animation", &g_key, "the private key an element's CSS transitions record lives under");
    agent_state_value("animation", &g_style_key, "the private key an element's before-change style lives under");
    realm_declare_intrinsic(css_transitions_install_realm);
}

void css_transitions_free(JSRuntime *rt)
{
    DCHECK(g_rt == rt, "CSSTransition was released against a runtime other than the one it was declared in");
    JS_FreeValueRT(rt, g_key);
    JS_FreeValueRT(rt, g_style_key);
    agent_state_reached("animation");   /* animation_free undoes the row's slots, these included */
}
