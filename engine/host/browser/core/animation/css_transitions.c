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
#include "core/animation/css_animations.h"
#include "core/animation/css_interpolation.h"
#include "core/animation/css_transitions.h"
#include "core/css/css_cascade_pass.h"
#include "core/layout/layout_job.h"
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

static void ct_delete(JSContext *ctx, JSValueConst set, const char *k)
{
    JSAtom a = JS_NewAtom(ctx, k);

    JS_DeleteProperty(ctx, set, a, 0);
    JS_FreeAtom(ctx, a);
}

/* Adds the transition `a` (owned) of `prop` to an element's running set, whose values its computed style reads. */
static void ct_run(JSContext *ctx, JSValueConst running, const char *prop, JSValue a)
{
    JS_SetPropertyStr(ctx, running, prop, a);
    layout_input_written();
}

static void ct_unrun(JSContext *ctx, JSValueConst running, const char *prop)
{
    ct_delete(ctx, running, prop);
    layout_input_written();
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
    ct_unrun(ctx, running, prop);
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

static void ct_match_one(JSContext *ctx, JSValueConst match, const char *prop, int i)
{
    if (css_computed_models(prop) && css_interpolation_property_interpolable(prop))
        JS_SetPropertyStr(ctx, match, prop, JS_NewInt32(ctx, i));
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
        const char *item = l->property.v[i], *all;
        const char *const *lh;
        double duration, delay;

        if (strcmp(item, "none") == 0 || ct_combined(l, i, &duration, &delay) <= 0) continue;
        if (strcmp(item, "all") == 0) {
            for (k = 0; (all = css_interpolation_property_at(k)) != NULL; k++) ct_match_one(ctx, match, all, i);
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
    if (shape == CSS_COMPUTED_SHAPE_TEXT_INDENT) {
        CssTextIndent t = css_computed_text_indent(el);
        const char *keywords = css_text_indent_keywords(t);
        char *length = css_length_serialize(&t.length), *out;
        size_t n = strlen(length) + strlen(keywords) + 1;

        out = malloc(n);
        CHECK(out != NULL, "CSS Transitions: OOM reading a computed text-indent");
        snprintf(out, n, "%s%s", length, keywords);
        free(length);
        return out;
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

/* ---- the before-change style ------------------------------------------------------------------------------- */

/* Level 1 §3's before-change style is "the computed values of all properties on the element as of the previous
   style change event". Only an interpolable longhand starts a transition (ct_match), so an element the event
   found rendered holds, on its wrapper, the computed value of each longhand css_interpolation_property_at lists
   and this engine computes (empty for one it does not), in that order, each preceded by CT_FIELD: a control
   character CSSOM's serialize a string escapes, so no computed value holds it. The text is written only when it
   changed, so an event writes the elements whose values it changed. */
#define CT_FIELD '\x1f'

/* The before-change style text this event leaves for `el`. OWNED. */
static char *ct_style_text(lxb_dom_element_t *el)
{
    size_t len = 0, cap = 1024, k, n;
    char *out = malloc(cap);
    const char *p;

    CHECK(out != NULL, "CSS Transitions: OOM taking an element's before-change style");
    for (k = 0; (p = css_interpolation_property_at(k)) != NULL; k++) {
        char *v = css_computed_models(p) ? ct_value(el, p) : NULL;

        n = v != NULL ? strlen(v) : 0;
        DCHECKF(v == NULL || strchr(v, CT_FIELD) == NULL, "`%s` computed to a value holding the field separator", p);
        if (len + n + 2 > cap) {
            cap = (len + n + 2) * 2;
            out = realloc(out, cap);
            CHECK(out != NULL, "CSS Transitions: OOM taking an element's before-change style");
        }
        out[len++] = CT_FIELD;
        if (n) memcpy(out + len, v, n);
        len += n;
        free(v);
    }
    out[len] = '\0';
    return out;
}

/* Field `k` of a before-change style text, which holds one per listed property. OWNED. */
static char *ct_style_field(const char *style, int k)
{
    const char *f = style, *end;
    char *v;
    int i;

    DCHECK(k >= 0, "a before-change value was asked for a property that does not interpolate");
    for (i = 0; i <= k; i++) {
        f = strchr(f, CT_FIELD);
        DCHECKF(f != NULL, "a before-change style text holds fewer fields than property %d needs", k);
        f++;
    }
    end = strchr(f, CT_FIELD);
    v = end != NULL ? strndup(f, (size_t)(end - f)) : strdup(f);
    CHECK(v != NULL, "CSS Transitions: OOM reading a before-change value");
    return v;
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

/* Level 1 §3's start a transition of `prop` from `start` to `end` on the element `wrap`, its timing item `i`'s,
   with Level 2 §3.2's `generation`, the reversing-adjusted start value `reversing` and the reversing shortening
   factor `factor` (§3.1 "Faster reversing of interrupted transitions"), which scales the duration and a negative
   delay. OWNED: the CSSTransition. */
static JSValue ct_start(JSContext *ctx, JSValueConst wrap, const CtLists *l, int i, const char *prop,
                        const char *start, const char *end, int32_t generation, const char *reversing,
                        double factor)
{
    JSValue fx = JS_NewObjectProto(ctx, JS_NULL), proto = JS_GetClassProto(ctx, g_class);
    JSValue tl = animation_timeline_default(ctx), a, slots;
    double duration, delay;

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
    JS_SetPropertyStr(ctx, fx, "target", JS_DupValue(ctx, wrap));
    /* CSS Transitions Level 2 §4.1: "not added to the global animation list when they are created". */
    a = animation_create(ctx, proto, tl, fx, false);
    slots = animation_slots(ctx, a);
    JS_SetPropertyStr(ctx, slots, "owner", JS_DupValue(ctx, wrap));
    JS_SetPropertyStr(ctx, slots, "cssTransitionProperty", JS_NewString(ctx, prop));
    JS_SetPropertyStr(ctx, slots, "cssTransitionStart", JS_NewString(ctx, start));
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

/* The `color` `currentcolor` stands for in `prop` on `el`: the element's used colour, or for `color` itself its
   parent's (CSS Color 4 §6.4 "The currentcolor keyword"). False for the initial value. */
static bool ct_current_color(lxb_dom_element_t *el, const char *prop, CssColor *out)
{
    lxb_dom_element_t *from = strcmp(prop, "color") == 0 ? css_parent_element(el) : el;

    return from != NULL && css_used_color(from, "color", out);
}

/* Whether `prop`'s pair `start`, `end` interpolates through the colour `currentcolor` stands for on its element
   itself, which `color` (whose currentcolor is its parent's) never does. */
static bool ct_reads_own_color(const char *prop, const char *start, const char *end)
{
    return strcmp(prop, "color") != 0 && (strcasecmp(start, "currentcolor") == 0 || strcasecmp(end, "currentcolor") == 0);
}

/* Level 1 §3's "current value of the property in the running transition" `run` on `el`: its start and end values
   interpolated at its effect's transformed progress (Web Animations §4.7.7), and that progress in `*progress`.
   `in_cascade` is §4's ask from inside `el`'s own cascade, which cannot read `el`'s used colour back: the pair
   must not interpolate through it (ct_reads_own_color). OWNED. */
static char *ct_current(JSContext *ctx, lxb_dom_element_t *el, JSValueConst run, const char *prop, double *progress,
                        bool in_cascade)
{
    JSValue s = ct_slot(ctx, run, "cssTransitionStart"), e = ct_slot(ctx, run, "cssTransitionEnd");
    const char *start = JS_ToCString(ctx, s), *end = JS_ToCString(ctx, e);
    CssColor current;
    bool resolved = animation_transformed_progress(ctx, run, progress), has;
    char *v;

    DCHECK(resolved, "a running CSS transition has no transformed progress: a transition's effect fills backwards "
                     "and leaves the running set when it finishes, so its active time is resolved while it runs");
    CHECK(start != NULL && end != NULL, "CSS Transitions: OOM reading a transition's values");
    DCHECKF(!in_cascade || !ct_reads_own_color(prop, start, end), "`%s` transitions between `%s` and `%s` on an "
            "element whose cascade is being collected", prop, start, end);
    has = (!in_cascade || strcmp(prop, "color") == 0) && ct_current_color(el, prop, &current);
    v = css_interpolation_at(prop, start, end, *progress, has ? &current : NULL);
    JS_FreeCString(ctx, start);
    JS_FreeCString(ctx, end);
    JS_FreeValue(ctx, s);
    JS_FreeValue(ctx, e);
    return v;
}

/* Level 1 §3's arms for a running transition `run` of `prop` whose end value is not `after`, with matching item
   `idx`: cancel it, and start a reversed (§3.1) or a new transition from its current value where that value and
   `after` are transitionable and differ. */
static void ct_interrupt(JSContext *ctx, JSValueConst wrap, JSValueConst rec, lxb_dom_element_t *el,
                         const CtLists *l, const char *prop, const char *after, int idx, JSValueConst run)
{
    JSValue running = ct_get(ctx, rec, "running"), rs = ct_slot(ctx, run, "cssTransitionReversingStart");
    JSValue re = ct_slot(ctx, run, "cssTransitionEnd"), g = ct_get(ctx, rec, "generation");
    const char *reversing = JS_ToCString(ctx, rs), *end = JS_ToCString(ctx, re);
    double progress, old_factor = ct_slot_number(ctx, run, "cssTransitionShortening"), duration, delay, factor;
    char *current = ct_current(ctx, el, run, prop, &progress, false);
    int32_t gen = 0;

    CHECK(reversing != NULL && end != NULL, "CSS Transitions: OOM reading a transition's values");
    JS_ToInt32(ctx, &gen, g);
    ct_cancel(ctx, running, prop);
    if (strcmp(current, after) != 0 && css_interpolation_merges(prop, current, after) &&
        ct_combined(l, idx, &duration, &delay) > 0) {
        if (strcmp(reversing, after) == 0) {
            factor = fmin(fabs(progress * old_factor + 1 - old_factor), 1);
            /* A factor of 0 is a transition whose current value is its reversing-adjusted start, which equals
               `after`, so the arm above has already cancelled it. */
            DCHECK(factor > 0, "a reversal reached a shortening factor of 0 with the current value unequal to the "
                               "after-change value");
            ct_run(ctx, running, prop, ct_start(ctx, wrap, l, idx, prop, current, after, gen, end, factor));
        } else {
            ct_run(ctx, running, prop, ct_start(ctx, wrap, l, idx, prop, current, after, gen, current, 1));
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
static void ct_property(JSContext *ctx, JSValueConst wrap, JSValueConst rec, lxb_dom_element_t *el,
                        const CtLists *l, const char *prop, const char *b, const char *after, int idx)
{
    JSValue running = ct_get(ctx, rec, "running"), completed = ct_get(ctx, rec, "completed");
    JSValue run = ct_get(ctx, running, prop), done = ct_get(ctx, completed, prop);
    const char *c = JS_IsString(done) ? JS_ToCString(ctx, done) : NULL;

    /* Level 1 §5 "Completion of transitions": a transition past its end time moves to the completed set. */
    if (JS_IsObject(run) && strcmp(animation_play_state(ctx, run), "finished") == 0) {
        JSValue end = ct_slot(ctx, run, "cssTransitionEnd");

        ct_unrun(ctx, running, prop);
        JS_SetPropertyStr(ctx, completed, prop, JS_DupValue(ctx, end));
        JS_FreeCString(ctx, c);
        c = JS_ToCString(ctx, end);
        JS_FreeValue(ctx, end);
        JS_FreeValue(ctx, run);
        run = JS_UNDEFINED;
    }
    if (!JS_IsObject(run)) {
        if (b != NULL && strcmp(b, after) != 0 && css_interpolation_merges(prop, b, after) &&
            (c == NULL || strcmp(c, after) != 0) &&
            idx >= 0) {
            JSValue g = ct_get(ctx, rec, "generation");
            int32_t gen = 0;

            JS_ToInt32(ctx, &gen, g);
            JS_FreeValue(ctx, g);
            ct_delete(ctx, completed, prop);
            JS_SetPropertyStr(ctx, running, prop, ct_start(ctx, wrap, l, idx, prop, b, after, gen, b, 1));
        } else if (c != NULL && strcmp(c, after) != 0) {
            ct_delete(ctx, completed, prop);
        }
    }
    if (JS_IsObject(run) && idx < 0) {
        ct_cancel(ctx, running, prop);
    } else if (JS_IsObject(run) && !ct_slot_is(ctx, run, "cssTransitionEnd", after)) {
        ct_interrupt(ctx, wrap, rec, el, l, prop, after, idx, run);
    }
    if (c != NULL && idx < 0) ct_delete(ctx, completed, prop);
    JS_FreeCString(ctx, c);
    JS_FreeValue(ctx, done);
    JS_FreeValue(ctx, run);
    JS_FreeValue(ctx, completed);
    JS_FreeValue(ctx, running);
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

void css_transitions_collect(lxb_dom_element_t *el, CssCascadedStyle *s, uint32_t seq)
{
    JSValueConst wrap = node_wrap_peek(lxb_dom_interface_node(el));
    JSContext *ctx;
    JSValue rec, running, keys, len;
    uint32_t n = 0, i;

    DCHECK(css_cascade_pass_transitions_apply(), "CSS transitions' current values were collected into an "
                                                 "after-change cascade, which Level 1 §3 excludes them from");
    /* Only an element the style change event updated holds a record, and it wrapped the element to hold it. */
    if (!JS_IsObject(wrap)) return;
    ctx = ct_realm(el);
    rec = ct_record(ctx, wrap, false);
    if (!JS_IsObject(rec)) {
        JS_FreeValue(ctx, rec);
        return;
    }
    running = ct_get(ctx, rec, "running");
    keys = ct_keys(ctx, running);
    len = JS_GetPropertyStr(ctx, keys, "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++) {
        JSValue k = JS_GetPropertyUint32(ctx, keys, i), run, sv, ev;
        const char *p = JS_ToCString(ctx, k), *start, *end;
        double progress;
        bool own;
        char *v;

        CHECK(p != NULL, "CSS Transitions: OOM reading a running transition's property");
        run = JS_GetPropertyStr(ctx, running, p);
        sv = ct_slot(ctx, run, "cssTransitionStart");
        ev = ct_slot(ctx, run, "cssTransitionEnd");
        start = JS_ToCString(ctx, sv);
        end = JS_ToCString(ctx, ev);
        CHECK(start != NULL && end != NULL, "CSS Transitions: OOM reading a transition's values");
        own = ct_reads_own_color(p, start, end);
        JS_FreeCString(ctx, start);
        JS_FreeCString(ctx, end);
        JS_FreeValue(ctx, sv);
        JS_FreeValue(ctx, ev);
        /* §4: "when or after the transition has started and before the end time": a transition past its end, or
           canceled by script, has no active time until the next style change event takes it out of the set. */
        if (!animation_transformed_progress(ctx, run, &progress)) {
            JS_FreeValue(ctx, run);
            JS_FreeCString(ctx, p);
            JS_FreeValue(ctx, k);
            continue;
        }
        if (own) {
            DFAILF("`%s` transitions through `currentcolor`, whose colour is this element's own used `color`, "
                   "which its cascade being collected cannot read: build the current value as a colour that "
                   "computes after `color` (a color-mix() over currentcolor resolved at used-value time)", p);
            JS_FreeValue(ctx, run);
            JS_FreeCString(ctx, p);
            JS_FreeValue(ctx, k);
            continue;
        }
        /* §4: "Implementations must add this value to the cascade if and only if that property is not currently
           undergoing a CSS Animation on the same element." */
        if (css_animations_any(el))
            DFAILF("`%s` is transitioning on an element with CSS animations, and whether one of them animates it "
                   "is unanswered: build css-animations-1 §4's keyframe declarations per property, so Level 1 §4 "
                   "adds the transition's value only where none does", p);
        v = ct_current(ctx, el, run, p, &progress, true);
        css_cascaded_style_add(s, p, CSS_ORIGIN_TRANSITION, false, false, NULL, 0, seq, i, v);
        free(v);
        JS_FreeValue(ctx, run);
        JS_FreeCString(ctx, p);
        JS_FreeValue(ctx, k);
    }
    JS_FreeValue(ctx, keys);
    JS_FreeValue(ctx, running);
    JS_FreeValue(ctx, rec);
}

/* Level 2 §3: an element not rendered runs no transition and has no before-change style for the next event. */
void css_transitions_update_unrendered(lxb_dom_element_t *el)
{
    JSValueConst wrap = node_wrap_peek(lxb_dom_interface_node(el));
    JSContext *ctx;
    JSValue rec, running, keys, len;
    uint32_t n = 0, i;

    if (!JS_IsObject(wrap)) return;
    ctx = ct_realm(el);
    ct_style_hold(ctx, wrap, NULL);
    rec = ct_record(ctx, wrap, false);
    if (!JS_IsObject(rec)) return;
    running = ct_get(ctx, rec, "running");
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
    JSValue wrap, rec, match, keys = JS_UNDEFINED, len = JS_UNDEFINED, running = JS_UNDEFINED;
    const char *held;
    char *style;
    CtLists l;
    uint32_t n = 0, i;

    DCHECK(g_rt != NULL, "an element's CSS transitions were updated before CSSTransition was declared");
    DCHECK(!css_cascade_pass_transitions_apply(), "an element's CSS transitions were updated from a cascade that "
                                                  "applies them; Level 1 §3's after-change style excludes them");
    if (ct_not_rendered(el)) {
        css_transitions_update_unrendered(el);
        return;
    }
    wrap = node_wrap(ctx, lxb_dom_interface_node(el));
    rec = ct_record(ctx, wrap, false);
    held = ct_style_held(ctx, wrap);
    style = ct_style_text(el);
    css_computed_list(el, "transition-property", &l.property);
    css_computed_list(el, "transition-duration", &l.duration);
    css_computed_list(el, "transition-timing-function", &l.timing);
    css_computed_list(el, "transition-delay", &l.delay);
    match = ct_match(ctx, &l);
    if (!JS_IsObject(rec)) {
        JSValue mk = ct_keys(ctx, match), ml = JS_GetPropertyStr(ctx, mk, "length");
        uint32_t mn = 0;

        JS_ToUint32(ctx, &mn, ml);
        JS_FreeValue(ctx, ml);
        JS_FreeValue(ctx, mk);
        /* Most elements carry the initial `all 0s` and hold no record. */
        if (mn == 0) {
            JS_FreeValue(ctx, match);
            css_computed_list_free(&l.property);
            css_computed_list_free(&l.duration);
            css_computed_list_free(&l.timing);
            css_computed_list_free(&l.delay);
            goto out;
        }
        rec = ct_record(ctx, wrap, true);
    }
    running = ct_get(ctx, rec, "running");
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
    keys = ct_keys(ctx, match);
    len = JS_GetPropertyStr(ctx, keys, "length");
    JS_ToUint32(ctx, &n, len);
    for (i = 0; i < n; i++) {
        JSValue k = JS_GetPropertyUint32(ctx, keys, i), ix;
        const char *p = JS_ToCString(ctx, k);
        int at = css_interpolation_property_index(p);
        char *after = ct_style_field(style, at), *b = held != NULL ? ct_style_field(held, at) : NULL;
        int32_t idx = -1;

        ix = ct_get(ctx, match, p);
        JS_ToInt32(ctx, &idx, ix);
        JS_FreeValue(ctx, ix);
        DCHECKF(after[0] != '\0', "`%s`, which a transition names, computed to no value", p);
        ct_property(ctx, wrap, rec, el, &l, p, b, after, idx);
        free(b);
        free(after);
        JS_FreeCString(ctx, p);
        JS_FreeValue(ctx, k);
    }
    JS_FreeValue(ctx, match);
    css_computed_list_free(&l.property);
    css_computed_list_free(&l.duration);
    css_computed_list_free(&l.timing);
    css_computed_list_free(&l.delay);
out:
    /* The after-change style is the next event's before-change style. */
    if (style != NULL && (held == NULL || strcmp(held, style) != 0)) ct_style_hold(ctx, wrap, style);
    free(style);
    JS_FreeCString(ctx, held);
    JS_FreeValue(ctx, len);
    JS_FreeValue(ctx, keys);
    JS_FreeValue(ctx, running);
    JS_FreeValue(ctx, rec);
    JS_FreeValue(ctx, wrap);
}

void css_transitions_removing_steps(JSContext *ctx, JSValueConst element)
{
    DCHECK(g_rt != NULL, "an element's removing steps reached CSS transitions before CSSTransition was declared");
    ct_style_hold(ctx, element, NULL);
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

bool css_transitions_are_slots(JSContext *ctx, JSValueConst slots)
{
    JSValue p = JS_GetPropertyStr(ctx, slots, "cssTransitionProperty");
    const bool are = JS_IsString(p);

    JS_FreeValue(ctx, p);
    return are;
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
