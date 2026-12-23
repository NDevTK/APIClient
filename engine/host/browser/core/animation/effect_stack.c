/* Web Animations §5.4's effect stack. See effect_stack.h. */
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/animation/animation.h"
#include "core/animation/animation_holder.h"
#include "core/animation/css_animations.h"
#include "core/animation/css_interpolation.h"
#include "core/animation/css_transitions.h"
#include "core/animation/effect_stack.h"
#include "core/animation/element_animations.h"
#include "core/animation/keyframe_list.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_easing_function.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/json_buf.h"
#include "solver/static_guard.h"   /* STATIC_ACTIVATION */

/* One effect of the stack that is in effect. */
typedef struct {
    KeyframeList        frames;
    KeyframeComposite   composite;
    double              progress;    /* §4.7.7's transformed progress */
    CssOrigin           origin;
    lxb_dom_element_t **subject;     /* per keyframe: the subject its values are computed on in this pass, or NULL */
} EsEffect;

/* One property's combined value. `name` is borrowed from the effect that animates it. */
typedef struct { const char *name; char *value; CssOrigin origin; } EsResult;

typedef struct EsStack {
    const struct EsStack *up;        /* the stack being combined around this one */
    JSContext            *ctx;       /* the document's realm */
    lxb_dom_element_t    *el;
    EsEffect             *effect;
    size_t                n;
    EsResult             *result;
    size_t                nresult, cap;
    size_t                prior;     /* the results of the passes before this one */
    lxb_dom_element_t    *base;      /* `el` with no effect but those, or NULL before the pass asks it */
    uint32_t              ordinal;   /* the next restyled subject's */
} EsStack;

STATIC_ACTIVATION static const EsStack *g_combining;

/* The pass a property is combined in: what the values of a later pass may read. */
enum { ES_PASS_CUSTOM = 0, ES_PASS_READ, ES_PASS_REST, ES_PASSES };

static int es_pass(const char *name)
{
    static const char *const READ[] = { "color", "color-scheme", "font-family", "font-size", "font-size-adjust", "font-stretch",
                                        "font-style", "font-variation-settings", "font-weight" };
    size_t i;

    if (name[0] == '-' && name[1] == '-') return ES_PASS_CUSTOM;
    for (i = 0; i < sizeof READ / sizeof READ[0]; i++)
        if (strcmp(READ[i], name) == 0) return ES_PASS_READ;
    return ES_PASS_REST;
}

static char *es_dup(const char *s)
{
    char *d = strdup(s);

    CHECK(d != NULL, "effect stack: out of memory");
    return d;
}

/* ---- the effects -------------------------------------------------------------------------------------------- */

/* Reads `animation`'s effect into `out`; false where it has none, has no keyframes or is not in effect. */
static bool es_effect_read(JSContext *ctx, JSValueConst animation, CssOrigin origin, EsEffect *out)
{
    JSValue slots = animation_slots(ctx, animation), fx = JS_GetPropertyStr(ctx, slots, "effect"), frames, composite;
    const char *text, *op;
    bool in = false;

    memset(out, 0, sizeof *out);
    JS_FreeValue(ctx, slots);
    if (!JS_IsObject(fx)) return false;
    frames = JS_GetPropertyStr(ctx, fx, "frames");
    if (JS_IsString(frames) && animation_transformed_progress(ctx, animation, &out->progress)) {
        composite = JS_GetPropertyStr(ctx, fx, "composite");
        text = JS_ToCString(ctx, frames);
        op = JS_ToCString(ctx, composite);
        CHECK(text != NULL && op != NULL, "effect stack: OOM reading an effect's keyframes");
        keyframe_list_parse(text, &out->frames);
        out->composite = keyframe_composite_of(op);
        out->origin = origin;
        out->subject = calloc(out->frames.n + 1, sizeof *out->subject);
        CHECK(out->subject != NULL, "effect stack: out of memory");
        JS_FreeCString(ctx, text);
        JS_FreeCString(ctx, op);
        JS_FreeValue(ctx, composite);
        in = true;
    }
    JS_FreeValue(ctx, frames);
    JS_FreeValue(ctx, fx);
    return in;
}

static void es_effect_free(EsEffect *e)
{
    keyframe_list_free(&e->frames);
    free(e->subject);
}

/* Appends the effects of the animations in the array `list` (owned). */
static void es_effects_add(EsStack *k, JSValue list, CssOrigin origin)
{
    JSValue len = JS_GetPropertyStr(k->ctx, list, "length");
    uint32_t n = 0, i;

    JS_ToUint32(k->ctx, &n, len);
    JS_FreeValue(k->ctx, len);
    if (n > 0) {
        k->effect = realloc(k->effect, (k->n + n) * sizeof *k->effect);
        CHECK(k->effect != NULL, "effect stack: out of memory");
    }
    for (i = 0; i < n; i++) {
        JSValue a = JS_GetPropertyUint32(k->ctx, list, i);

        if (es_effect_read(k->ctx, a, origin, &k->effect[k->n])) k->n++;
        JS_FreeValue(k->ctx, a);
    }
    JS_FreeValue(k->ctx, list);
}

/* ---- the values a keyframe declares -------------------------------------------------------------------------- */

static EsResult *es_result(const EsStack *k, const char *name)
{
    size_t i;

    for (i = 0; i < k->nresult; i++)
        if (strcmp(k->result[i].name, name) == 0) return &k->result[i];
    return NULL;
}

/* `k->el` with no effect but the earlier passes' results and the declarations of `frame` (NULL for none) this pass combines. */
static lxb_dom_element_t *es_subject(EsStack *k, const Keyframe *frame, int pass)
{
    const char **decl = calloc(2 * k->prior + (frame != NULL ? frame->n : 0) + 1, sizeof *decl);
    lxb_dom_element_t *subject;
    size_t n = 0, i;

    CHECK(decl != NULL, "effect stack: out of memory");
    for (i = 0; i < k->prior; i++) {
        decl[n++] = k->result[i].name;
        decl[n++] = k->result[i].value;
    }
    for (i = 0; frame != NULL && i < frame->n; i += 2) {
        if (es_pass(frame->decl[i]) != pass) continue;
        decl[n++] = frame->decl[i];
        decl[n++] = frame->decl[i + 1];
    }
    subject = css_cascade_pass_restyled(k->el, k->ordinal++, decl, n);
    free(decl);
    return subject;
}

/* Lets go the answers of a subject the pass is done with. */
static void es_shed(lxb_dom_element_t **subject)
{
    if (*subject != NULL) css_cascade_pass_element_shed(*subject);
    *subject = NULL;
}

static lxb_dom_element_t *es_base(EsStack *k, int pass)
{
    if (k->base == NULL) k->base = es_subject(k, NULL, pass);
    return k->base;
}

/* `name`'s computed value on `subject`. OWNED. */
static char *es_computed(lxb_dom_element_t *subject, const char *name)
{
    char *v = css_computed_text(subject, name);

    DCHECKF(v != NULL || es_pass(name) == ES_PASS_CUSTOM, "`%s`, which a keyframe names, computed to no value", name);
    /* css-variables-1 §2.2's guaranteed-invalid value, which `initial` declares. */
    return v != NULL ? v : es_dup("initial");
}

/* §5.3.4's underlying value of `name`: what the effects below have made of it, or its base value. Borrowed, `*held` owning the
   base value once it is asked. */
static const char *es_underlying(EsStack *k, const char *name, int pass, CssOrigin origin, char **held)
{
    const EsResult *r = es_result(k, name);

    if (r != NULL && r->origin == origin) return r->value;
    if (*held == NULL) *held = es_computed(es_base(k, pass), name);
    return *held;
}

/* ---- §5.3.4 "The effect value of a keyframe effect" ------------------------------------------------------------- */

/* The neutral keyframe §5.3.4 generates where no keyframe of a property is at offset 0, or none at 1. */
#define ES_NEUTRAL ((size_t)-1)

/* The value of `name` at keyframe `i` of `e`, composited onto the underlying value where its operation asks. OWNED. */
static char *es_endpoint(EsStack *k, EsEffect *e, size_t i, const char *name, int pass, char **held)
{
    KeyframeComposite op;
    const Keyframe *f;
    char *v, *sum;

    if (i == ES_NEUTRAL) return es_dup(es_underlying(k, name, pass, e->origin, held));
    f = &e->frames.v[i];
    if (e->frames.computed) return es_dup(keyframe_value(f, name));
    if (e->subject[i] == NULL) e->subject[i] = es_subject(k, f, pass);
    v = es_computed(e->subject[i], name);
    op = f->composite != KEYFRAME_COMPOSITE_AUTO ? f->composite : e->composite;
    if (op == KEYFRAME_COMPOSITE_REPLACE || pass == ES_PASS_CUSTOM) return v;
    sum = css_interpolation_add(k->ctx, name, es_underlying(k, name, pass, e->origin, held), v,
                                op == KEYFRAME_COMPOSITE_ACCUMULATE);
    if (sum == NULL) return v;
    free(v);
    return sum;
}

/* The two keyframes around `e`'s progress for `name`, and the fraction of the way between them its first one's easing gives.
   True where the effect value is the first's alone. */
static bool es_interval(const EsEffect *e, const char *name, size_t *a, size_t *b, double *fraction)
{
    const KeyframeList *l = &e->frames;
    const double p = e->progress;
    size_t first0 = ES_NEUTRAL, last0 = ES_NEUTRAL, first1 = ES_NEUTRAL, last1 = ES_NEUTRAL, i;
    const char *easing;
    CssEasingFunction f;
    double from, to;

    *a = *b = ES_NEUTRAL;
    for (i = 0; i < l->n; i++) {
        const double o = l->v[i].offset;

        if (keyframe_value(&l->v[i], name) == NULL) continue;
        if (o == 0) {
            if (first0 == ES_NEUTRAL) first0 = i;
            last0 = i;
        } else if (o == 1) {
            if (first1 == ES_NEUTRAL) first1 = i;
            last1 = i;
        }
        if (o < 1 && (o == 0 || o <= p)) *a = i;
        else if (*b == ES_NEUTRAL) *b = i;
    }
    if (p < 0 && first0 != last0) {
        *a = first0;
        return true;
    }
    if (p >= 1 && first1 != last1) {
        *a = last1;
        return true;
    }
    from = *a != ES_NEUTRAL ? l->v[*a].offset : 0;
    to = *b != ES_NEUTRAL ? l->v[*b].offset : 1;
    easing = *a != ES_NEUTRAL ? l->v[*a].easing : l->easing;
    css_easing_function_parse_computed(easing, &f);
    *fraction = css_easing_function_output(&f, (p - from) / (to - from), false);
    css_easing_function_release(&f);
    return false;
}

/* Whether two keyframes give every property one value. */
static bool es_keyframes_same(const Keyframe *a, const Keyframe *b)
{
    size_t i;

    if (a->n != b->n || a->composite != b->composite) return false;
    for (i = 0; i < a->n; i++)
        if (strcmp(a->decl[i], b->decl[i]) != 0) return false;
    return true;
}

static bool es_mentions_currentcolor(const char *v) { return strcasestr(v, "currentcolor") != NULL; }

/* The colour `currentcolor` is for `name`: the subject's used `color`, or for `color` itself its parent's (CSS Color 4 §6.4
   "The currentcolor keyword"). False for the initial value. */
static bool es_current_color(EsStack *k, const char *name, int pass, CssColor *out)
{
    lxb_dom_element_t *from = strcmp(name, "color") == 0 ? css_parent_element(k->el) : es_base(k, pass);

    return from != NULL && css_used_color(from, "color", out);
}

/* `a` to `b` at `fraction`. OWNED. */
static char *es_between(EsStack *k, const char *name, int pass, const char *a, const char *b, double fraction)
{
    CssColor current;
    bool has;

    /* css-display-4 §3.1 "Animating and Interpolating display" and css-contain-2 §4's content-visibility: "interpolated as a
       discrete step where values of the timing function between 0 and 1 map to" the one that shows. */
    if (strcmp(name, "display") == 0 || strcmp(name, "content-visibility") == 0) {
        const char *hides = name[0] == 'd' ? "none" : "hidden";

        if (fraction > 0 && fraction < 1 && (strcmp(a, hides) == 0) != (strcmp(b, hides) == 0))
            return es_dup(strcmp(a, hides) == 0 ? b : a);
    }
    if (!css_interpolation_merges(k->ctx, name, a, b)) return es_dup(fraction < 0.5 ? a : b);
    has = (es_mentions_currentcolor(a) || es_mentions_currentcolor(b)) && es_current_color(k, name, pass, &current);
    return css_interpolation_at(k->ctx, name, a, b, fraction, has ? &current : NULL);
}

static char *es_effect_value(EsStack *k, EsEffect *e, const char *name, int pass)
{
    char *held = NULL, *a, *b, *v;
    double fraction = 0;
    size_t ia, ib;
    const bool alone = es_interval(e, name, &ia, &ib, &fraction);

    a = es_endpoint(k, e, ia, name, pass, &held);
    b = alone ? es_dup(a) : es_endpoint(k, e, ib, name, pass, &held);
    v = es_between(k, name, pass, a, b, fraction);
    free(a);
    free(b);
    free(held);
    return v;
}

char *effect_stack_sample(JSContext *ctx, JSValueConst animation)
{
    EsEffect e;
    JsonBuf b = { 0 };
    size_t i, j, h, ia, ib;

    if (!es_effect_read(ctx, animation, CSS_ORIGIN_ANIMATION, &e)) return es_dup("");
    json_buf_raw(&b, "in");
    for (i = 0; i < e.frames.n; i++)
        for (j = 0; j < e.frames.v[i].n; j += 2) {
            const char *name = e.frames.v[i].decl[j];
            double fraction = 0;
            bool alone;

            for (h = 0; h < i && keyframe_value(&e.frames.v[h], name) == NULL; h++) { }
            if (h < i) continue;
            alone = es_interval(&e, name, &ia, &ib, &fraction);
            if (!alone && (ia == ib || (ia != ES_NEUTRAL && ib != ES_NEUTRAL &&
                                        es_keyframes_same(&e.frames.v[ia], &e.frames.v[ib]))))
                alone = true;
            /* Two neutral keyframes and two keyframes of one content interpolate to themselves. */
            json_buf_printf(&b, " %ld", ia == ES_NEUTRAL ? -1L : (long)ia);
            if (!alone) json_buf_printf(&b, ",%ld,%.17g", ib == ES_NEUTRAL ? -1L : (long)ib, fraction);
        }
    es_effect_free(&e);
    return json_buf_take(&b);
}

CssPropertyReach effect_stack_reach(JSContext *ctx, JSValueConst fx, lxb_dom_element_t **el)
{
    JSValue frames, target;
    CssPropertyReach reach = CSS_REACH_NOTHING;
    KeyframeList list = { 0 };
    const char *text;

    *el = NULL;
    if (!JS_IsObject(fx)) return reach;
    frames = JS_GetPropertyStr(ctx, fx, "frames");
    target = JS_GetPropertyStr(ctx, fx, "target");
    if (JS_IsString(frames) && JS_IsObject(target)) {
        *el = element_of_value(target);
        text = JS_ToCString(ctx, frames);
        CHECK(text != NULL, "effect stack: OOM reading an effect's keyframes");
        keyframe_list_parse(text, &list);
        JS_FreeCString(ctx, text);
        for (size_t i = 0; i < list.n && reach != CSS_REACH_LAYOUT; i++)
            for (size_t j = 0; j < list.v[i].n; j += 2) {
                const CssPropertyReach r = css_property_effect_reach(list.v[i].decl[j], *el);

                if (r > reach) reach = r;
            }
        keyframe_list_free(&list);
    }
    JS_FreeValue(ctx, target);
    JS_FreeValue(ctx, frames);
    return reach;
}

/* ---- §5.4.3 "Calculating the result of an effect stack" ----------------------------------------------------------- */

static void es_result_set(EsStack *k, const char *name, char *value, CssOrigin origin)
{
    EsResult *r = es_result(k, name);

    if (r != NULL) {
        free(r->value);
        r->value = value;
        r->origin = origin;
        return;
    }
    if (k->nresult == k->cap) {
        k->cap = k->cap ? k->cap * 2 : 8;
        k->result = realloc(k->result, k->cap * sizeof *k->result);
        CHECK(k->result != NULL, "effect stack: out of memory");
    }
    k->result[k->nresult++] = (EsResult){ name, value, origin };
}

/* Combines `e`'s part of `pass`: each property once, whatever number of keyframes declare it. */
static void es_combine(EsStack *k, EsEffect *e, int pass)
{
    size_t i, j, m;

    for (i = 0; i < e->frames.n; i++)
        for (j = 0; j < e->frames.v[i].n; j += 2) {
            const char *name = e->frames.v[i].decl[j];
            const EsResult *r;

            if (es_pass(name) != pass) continue;
            for (m = 0; m < i && keyframe_value(&e->frames.v[m], name) == NULL; m++) {}
            if (m < i) continue;
            /* CSS Transitions Level 1 §4: "Implementations must add this value to the cascade if and only if that property is
               not currently undergoing a CSS Animation on the same element." */
            r = es_result(k, name);
            if (e->origin == CSS_ORIGIN_TRANSITION && r != NULL && r->origin == CSS_ORIGIN_ANIMATION) continue;
            es_result_set(k, name, es_effect_value(k, e, name, pass), e->origin);
        }
}

/* The result of the effects of `k`, lowest first, in `k->result`. */
static void es_run(EsStack *k)
{
    const EsStack *up;
    size_t i, j;
    int pass;

    for (up = g_combining; up != NULL; up = up->up)
        DCHECK(up->el != k->el, "an element's effect stack read the style it is being combined into: a keyframe's value is "
                                "computed on a restyled subject, whose every read of its element maps to itself");
    k->up = g_combining;
    g_combining = k;
    for (pass = 0; pass < ES_PASSES && k->n > 0; pass++) {
        for (i = 0; i < k->n; i++) es_combine(k, &k->effect[i], pass);
        k->prior = k->nresult;
        es_shed(&k->base);
        for (i = 0; i < k->n; i++)
            for (j = 0; j < k->effect[i].frames.n; j++) es_shed(&k->effect[i].subject[j]);
    }
    g_combining = k->up;
}

static void es_free(EsStack *k)
{
    size_t i;

    for (i = 0; i < k->nresult; i++) free(k->result[i].value);
    for (i = 0; i < k->n; i++) es_effect_free(&k->effect[i]);
    free(k->result);
    free(k->effect);
}

static JSContext *es_realm(lxb_dom_element_t *el)
{
    JSContext *ctx = document_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document));

    DCHECK(ctx != NULL, "an element whose effect stack was asked for has no document realm");
    return ctx;
}

void effect_stack_collect(lxb_dom_element_t *el, CssCascadedStyle *s, uint32_t seq)
{
    EsStack k = { .el = el };
    JSValue holder;
    size_t i;
    bool held;

    DCHECK(css_cascade_pass_animations_apply(), "an effect stack was collected into an after-change cascade, which CSS "
                                                "Transitions Level 1 §3 excludes it from");
    k.ctx = es_realm(el);
    holder = animation_holder_peek(k.ctx, el);
    held = JS_IsObject(holder);
    JS_FreeValue(k.ctx, holder);
    if (!held) return;
    if (css_animations_any(el)) es_effects_add(&k, css_animations_of(k.ctx, el), CSS_ORIGIN_ANIMATION);
    if (element_animations_any(el)) es_effects_add(&k, element_animations_of(k.ctx, el), CSS_ORIGIN_ANIMATION);
    es_effects_add(&k, css_transitions_running(k.ctx, el), CSS_ORIGIN_TRANSITION);
    es_run(&k);
    for (i = 0; i < k.nresult; i++)
        css_cascaded_style_add(s, k.result[i].name, k.result[i].origin, false, false, NULL, 0, seq, (uint32_t)i,
                               k.result[i].value);
    es_free(&k);
}

/* The members of `list` (owned) before `animation` in composite order. OWNED. */
static JSValue es_below(JSContext *ctx, JSValue list, JSValueConst animation)
{
    JSValue out = JS_NewArrayInternal(ctx), len = JS_GetPropertyStr(ctx, list, "length");
    uint32_t n = 0, m = 0, i;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++) {
        JSValue a = JS_GetPropertyUint32(ctx, list, i);

        if (animation_composite_order(ctx, a, animation) < 0) JS_DefinePropertyValueUint32(ctx, out, m++, a, JS_PROP_C_W_E);
        else JS_FreeValue(ctx, a);
    }
    JS_FreeValue(ctx, list);
    return out;
}

void effect_stack_commit(JSContext *ctx, lxb_dom_element_t *el, JSValueConst animation,
                         void (*put)(void *opaque, const char *name, const char *value), void *opaque)
{
    EsStack k = { .ctx = ctx, .el = el };
    JSValue self = JS_NewArrayInternal(ctx);
    size_t i;

    DCHECK(css_cascade_pass_animations_apply(), "commitStyles() was computed in an after-change cascade");
    if (css_animations_any(el)) es_effects_add(&k, es_below(ctx, css_animations_of(ctx, el), animation), CSS_ORIGIN_ANIMATION);
    es_effects_add(&k, es_below(ctx, element_animations_of(ctx, el), animation), CSS_ORIGIN_ANIMATION);
    es_effects_add(&k, es_below(ctx, css_transitions_running(ctx, el), animation), CSS_ORIGIN_ANIMATION);
    i = k.n;
    JS_DefinePropertyValueUint32(ctx, self, 0, JS_DupValue(ctx, animation), JS_PROP_C_W_E);
    es_effects_add(&k, self, CSS_ORIGIN_ANIMATION);
    if (k.n > i) {
        es_run(&k);
        for (i = 0; i < k.nresult; i++)
            if (keyframe_list_animates(&k.effect[k.n - 1].frames, k.result[i].name))
                put(opaque, k.result[i].name, k.result[i].value);
    }
    es_free(&k);
}

char *effect_stack_animation_value(JSContext *ctx, lxb_dom_element_t *el, JSValueConst animation, const char *prop,
                                   double *progress)
{
    EsStack k = { .ctx = ctx, .el = el, .base = el };
    EsEffect e;
    char *v = NULL;

    if (!es_effect_read(ctx, animation, CSS_ORIGIN_TRANSITION, &e)) return NULL;
    DCHECK(e.frames.computed, "the value one effect alone gives was asked of an effect whose keyframes are not computed, which "
                              "needs the stack below it");
    *progress = e.progress;
    if (keyframe_list_animates(&e.frames, prop)) v = es_effect_value(&k, &e, prop, es_pass(prop));
    es_effect_free(&e);
    return v;
}

bool effect_stack_animates(JSContext *ctx, lxb_dom_element_t *el, const char *prop)
{
    EsStack k = { .ctx = ctx, .el = el };
    bool animates = false;
    size_t i;

    if (css_animations_any(el)) es_effects_add(&k, css_animations_of(ctx, el), CSS_ORIGIN_ANIMATION);
    if (element_animations_any(el)) es_effects_add(&k, element_animations_of(ctx, el), CSS_ORIGIN_ANIMATION);
    for (i = 0; i < k.n; i++) {
        animates = animates || keyframe_list_animates(&k.effect[i].frames, prop);
        es_effect_free(&k.effect[i]);
    }
    free(k.effect);
    return animates;
}
