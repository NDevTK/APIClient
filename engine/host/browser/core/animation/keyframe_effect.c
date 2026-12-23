/* Web Animations §6.5 and §6.6's effect interfaces, and §6.8's animate(). See keyframe_effect.h. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/animation/animation.h"
#include "core/animation/animation_timeline.h"
#include "core/animation/css_animations.h"
#include "core/animation/css_keyframe_effect.h"
#include "core/animation/css_transitions.h"
#include "core/animation/element_animations.h"
#include "core/animation/keyframe_effect.h"
#include "core/animation/keyframes_argument.h"
#include "core/animation/style_change_event.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/rendering/visual_update.h"
#include "solver/concolic.h"

static JSRuntime *g_rt;
static JSClassID g_class, g_base_class;   /* KeyframeEffect's, its objects' brand, and AnimationEffect's prototype slot */
static JSValue g_key = JS_UNDEFINED;      /* the private Symbol a KeyframeEffect's record lives under */
static int g_id_ctor = -1, g_id_set_keyframes = -1, g_id_animate = -1, g_id_get_timing = -1, g_id_computed_timing = -1,
           g_id_update_timing = -1, g_id_get_keyframes = -1, g_id_set_target = -1, g_id_set_pseudo = -1, g_id_set_composite = -1;

IDL_ENUM_VALUES(KE_FILL, "none", "forwards", "backwards", "both", "auto");
IDL_ENUM_VALUES(KE_DIRECTION, "normal", "reverse", "alternate", "alternate-reverse");
IDL_ENUM_VALUES(KE_COMPOSITE, "replace", "add", "accumulate");

static JSValue ke_get(JSContext *ctx, JSValueConst o, const char *k) { return JS_GetPropertyStr(ctx, o, k); }

static void ke_put(JSContext *ctx, JSValueConst o, const char *k, JSValue v)
{
    CHECK(JS_SetPropertyStr(ctx, o, k, v) >= 0, "a keyframe effect could not be written: out of memory");
}

bool keyframe_effect_is(JSContext *ctx, JSValueConst v)
{
    (void)ctx;
    return g_rt != NULL && JS_IsObject(v) && JS_GetClassID(v) == g_class;
}

static bool ke_is_value(JSValueConst v) { return keyframe_effect_is(NULL, v); }

static bool ke_is_element(JSContext *ctx, JSValueConst v)
{
    (void)ctx;
    return element_is(v);
}

JSValue keyframe_effect_record(JSContext *ctx, JSValueConst v)
{
    JSAtom k = JS_ValueToAtom(ctx, g_key);
    JSValue r = JS_UNDEFINED;

    DCHECK(keyframe_effect_is(ctx, v), "an effect's record was asked of no KeyframeEffect");
    CHECK(k != JS_ATOM_NULL, "the KeyframeEffect record key could not be reached");
    if (JS_GetOwnSlot(ctx, &r, v, k) <= 0) r = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    DCHECK(JS_IsObject(r), "a KeyframeEffect holds no record");
    return r;
}

JSValue keyframe_effect_object(JSContext *ctx, JSValueConst effect)
{
    JSValue o = ke_get(ctx, effect, "object"), proto;
    JSAtom k;

    if (JS_IsObject(o)) return o;
    JS_FreeValue(ctx, o);
    proto = JS_GetClassProto(ctx, g_class);
    o = JS_NewObjectProtoClass(ctx, proto, g_class);
    JS_FreeValue(ctx, proto);
    CHECK(!JS_IsException(o), "a KeyframeEffect could not be allocated");
    k = JS_ValueToAtom(ctx, g_key);
    CHECK(k != JS_ATOM_NULL, "the KeyframeEffect record key could not be reached");
    JS_DefinePropertyValue(ctx, o, k, JS_DupValue(ctx, effect), 0);
    JS_FreeAtom(ctx, k);
    ke_put(ctx, effect, "object", JS_DupValue(ctx, o));
    return o;
}

/* The associated animation and what reads the effect, after a change of it. */
static void ke_changed(JSContext *ctx, JSValueConst effect)
{
    JSValue a = ke_get(ctx, effect, "animation");

    visual_update_document_changed(document_associated(ctx));
    if (JS_IsObject(a)) animation_effect_changed(ctx, a);
    JS_FreeValue(ctx, a);
}

/* ---- timing ---------------------------------------------------------------------------------------------------- */

static JSValue ke_record_new(JSContext *ctx)
{
    JSValue r = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(r), "a keyframe effect could not be allocated");
    ke_put(ctx, r, "duration", JS_NewFloat64(ctx, 0));
    ke_put(ctx, r, "autoDuration", JS_TRUE);
    ke_put(ctx, r, "delay", JS_NewFloat64(ctx, 0));
    ke_put(ctx, r, "endDelay", JS_NewFloat64(ctx, 0));
    ke_put(ctx, r, "iterations", JS_NewFloat64(ctx, 1));
    ke_put(ctx, r, "iterationStart", JS_NewFloat64(ctx, 0));
    ke_put(ctx, r, "direction", JS_NewString(ctx, "normal"));
    ke_put(ctx, r, "fill", JS_NewString(ctx, "auto"));
    ke_put(ctx, r, "easing", JS_NewString(ctx, "linear"));
    ke_put(ctx, r, "target", JS_NULL);
    ke_put(ctx, r, "pseudo", JS_NULL);
    ke_put(ctx, r, "composite", JS_NewString(ctx, "replace"));
    ke_put(ctx, r, "animation", JS_NULL);
    return r;
}

/* A number at `name` of the options `o` into `*out`; false where the member is absent. */
static bool ke_number(JSContext *ctx, JSValueConst o, const char *name, double *out)
{
    JSValue v = idl_dict_get(ctx, o, name);
    const bool has = JS_IsNumber(v);

    if (has) JS_ToFloat64(ctx, out, v);
    JS_FreeValue(ctx, v);
    return has;
}

/* `duration`'s `(unrestricted double or DOMString)`: a number, or `auto`. -1 with a TypeError live, 0 for an absent member and 1
   with `*ms` (0 for auto) and `*is_auto`.
   Named residual. Not covered: an object there, whose ToString is the page's code. Next diff builds: Web IDL's union in
   core/idl_args.h. Absence shows as: a duration whose toString() answers "auto" refused. */
static int ke_duration(JSContext *ctx, JSValueConst o, double *ms, bool *is_auto)
{
    JSValue v = idl_dict_get(ctx, o, "duration"), known = concolic_is(v) ? concolic_example(ctx, v) : JS_DupValue(ctx, v);
    const char *s;
    int r = 1;

    *ms = 0;
    *is_auto = false;
    if (JS_IsUndefined(known)) {
        r = 0;
    } else if (JS_IsNumber(known)) {
        JS_ToFloat64(ctx, ms, known);
        if (isnan(*ms) || *ms < 0) r = -1;
    } else if (JS_IsString(known)) {
        s = JS_ToCString(ctx, known);
        *is_auto = s != NULL && strcmp(s, "auto") == 0;
        JS_FreeCString(ctx, s);
        if (!*is_auto) r = -1;
    } else {
        r = -1;
    }
    JS_FreeValue(ctx, known);
    JS_FreeValue(ctx, v);
    if (r < 0) JS_ThrowTypeError(ctx, "duration must be non-negative or auto");
    return r;
}

/* §6.5's "update the timing properties of an animation effect" of the record `r` from the EffectTiming members `o` has. False with
   a TypeError live, and nothing written. */
static bool ke_update_timing(JSContext *ctx, JSValueConst r, JSValueConst o)
{
    static const char *const COPIED[] = { "delay", "endDelay", "direction", "fill", "iterationStart", "iterations" };
    double start = 0, iterations = 1, ms;
    bool is_auto;
    JSValue easing = idl_dict_get(ctx, o, "easing");
    char *computed = NULL;
    size_t i;
    int duration;

    if (ke_number(ctx, o, "iterationStart", &start) && start < 0) {
        JS_ThrowTypeError(ctx, "iterationStart must be non-negative");
        goto refused;
    }
    if (ke_number(ctx, o, "iterations", &iterations) && (isnan(iterations) || iterations < 0)) {
        JS_ThrowTypeError(ctx, "iterationCount must be non-negative");
        goto refused;
    }
    duration = ke_duration(ctx, o, &ms, &is_auto);
    if (duration < 0) goto refused;
    if (JS_IsString(easing)) {
        const char *s = JS_ToCString(ctx, easing);

        CHECK(s != NULL, "an effect's easing could not be read: out of memory");
        computed = keyframe_easing_of(ctx, s);
        if (computed == NULL) JS_ThrowTypeError(ctx, "'%s' is not a valid value for easing", s);
        JS_FreeCString(ctx, s);
        if (computed == NULL) goto refused;
        ke_put(ctx, r, "easing", JS_NewString(ctx, computed));
        free(computed);
    }
    if (duration > 0) {
        ke_put(ctx, r, "duration", JS_NewFloat64(ctx, ms));
        ke_put(ctx, r, "autoDuration", JS_NewBool(ctx, is_auto));
    }
    for (i = 0; i < sizeof COPIED / sizeof COPIED[0]; i++) {
        JSValue v = idl_dict_get(ctx, o, COPIED[i]);

        if (JS_IsUndefined(v)) {
            JS_FreeValue(ctx, v);
            continue;
        }
        /* The time model computes over numbers and names: an unknown is its example. */
        if (concolic_is(v)) {
            JSValue known = concolic_example(ctx, v);

            JS_FreeValue(ctx, v);
            v = known;
        }
        if (JS_IsNumber(v) || JS_IsString(v)) ke_put(ctx, r, COPIED[i], v);
        else JS_FreeValue(ctx, v);
    }
    JS_FreeValue(ctx, easing);
    return true;
refused:
    JS_FreeValue(ctx, easing);
    return false;
}

/* §6.5's getTiming() and, with `computed`, getComputedTiming(): the members in the order Chrome's binding defines them. */
static JSValue ke_timing(JSContext *ctx, JSValueConst r, bool computed)
{
    static const char *const MEMBER[] = { "delay", "direction", "duration", "easing", "endDelay", "fill", "iterationStart",
                                          "iterations" };
    JSValue out = JS_NewObject(ctx), a = ke_get(ctx, r, "animation"), is_auto = ke_get(ctx, r, "autoDuration"), local;
    double v;
    size_t i;

    CHECK(!JS_IsException(out), "an effect's timing could not be allocated");
    for (i = 0; i < sizeof MEMBER / sizeof MEMBER[0]; i++) {
        JSValue m = ke_get(ctx, r, MEMBER[i]);

        if (!computed && strcmp(MEMBER[i], "duration") == 0 && JS_VALUE_GET_TAG(is_auto) == JS_TAG_BOOL &&
            JS_VALUE_GET_BOOL(is_auto)) {
            JS_FreeValue(ctx, m);
            m = JS_NewString(ctx, "auto");
        } else if (computed && strcmp(MEMBER[i], "fill") == 0) {
            const char *s = JS_ToCString(ctx, m);
            const bool none = s != NULL && strcmp(s, "auto") == 0;   /* §4.7.1: a keyframe effect's `auto` is `none` */

            JS_FreeCString(ctx, s);
            if (none) {
                JS_FreeValue(ctx, m);
                m = JS_NewString(ctx, "none");
            }
        }
        JS_SetPropertyStr(ctx, out, MEMBER[i], m);
    }
    if (computed) {
        const bool on = JS_IsObject(a);

        JS_SetPropertyStr(ctx, out, "activeDuration", JS_NewFloat64(ctx, animation_effect_record_number(ctx, r, "activeDuration")));
        JS_SetPropertyStr(ctx, out, "currentIteration",
                          on && animation_current_iteration(ctx, a, &v) ? JS_NewFloat64(ctx, v) : JS_NULL);
        JS_SetPropertyStr(ctx, out, "endTime", JS_NewFloat64(ctx, animation_effect_record_number(ctx, r, "endTime")));
        local = on ? animation_current_time(ctx, a) : JS_NULL;
        JS_SetPropertyStr(ctx, out, "localTime", local);
        JS_SetPropertyStr(ctx, out, "progress", on && animation_transformed_progress(ctx, a, &v) ? JS_NewFloat64(ctx, v) : JS_NULL);
    }
    JS_FreeValue(ctx, is_auto);
    JS_FreeValue(ctx, a);
    return out;
}

/* ---- keyframes --------------------------------------------------------------------------------------------------- */

static JSValue ke_text(JSContext *ctx, const KeyframeList *l)
{
    char *t = keyframe_list_text(l);
    JSValue v = JS_NewString(ctx, t);

    free(t);
    CHECK(!JS_IsException(v), "an effect's keyframes could not be held");
    return v;
}

/* §6.6.2's setKeyframes over a processed list, which it releases. */
static void ke_set_frames(JSContext *ctx, JSValueConst r, KeyframeList *given)
{
    KeyframeList frames;

    css_keyframes_expand(given, &frames);
    ke_put(ctx, r, "given", ke_text(ctx, given));
    ke_put(ctx, r, "frames", ke_text(ctx, &frames));
    keyframe_list_free(&frames);
    keyframe_list_free(given);
}

/* §6.5's "animation property name to IDL attribute name". */
static void ke_idl_name(const char *css, char *out, size_t cap)
{
    size_t k = 0;

    if (strcmp(css, "float") == 0) css = "cssFloat";
    else if (strcmp(css, "offset") == 0) css = "cssOffset";
    if (css[0] == '-' && css[1] == '-') {
        snprintf(out, cap, "%s", css);
        return;
    }
    for (; *css != '\0' && k + 1 < cap; css++) {
        if (*css == '-' && css[1] >= 'a' && css[1] <= 'z') out[k++] = (char)(*++css - 'a' + 'A');
        else out[k++] = *css;
    }
    out[k] = '\0';
}

static JSValue js_ke_get_keyframes(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    static const char *const COMPOSITE[] = { "auto", "replace", "add", "accumulate" };
    JSValue r = keyframe_effect_record(ctx, this_val), text = ke_get(ctx, r, "given"), out = JS_NewArray(ctx);
    KeyframeList l;
    const char *s;
    size_t i, j;

    (void)argc; (void)argv; (void)magic;
    if (!JS_IsString(text)) {
        JS_FreeValue(ctx, text);
        text = ke_get(ctx, r, "frames");
    }
    JS_FreeValue(ctx, r);
    if (JS_IsException(out) || !JS_IsString(text)) {
        JS_FreeValue(ctx, text);
        return out;
    }
    s = JS_ToCString(ctx, text);
    CHECK(s != NULL, "an effect's keyframes could not be read: out of memory");
    keyframe_list_parse(s, &l);
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, text);
    for (i = 0; i < l.n; i++) {
        const Keyframe *k = &l.v[i];
        JSValue o = JS_NewObject(ctx);
        char name[160];

        CHECK(!JS_IsException(o), "a keyframe could not be allocated");
        JS_SetPropertyStr(ctx, o, "offset", k->automatic ? JS_NULL : JS_NewFloat64(ctx, k->offset));
        JS_SetPropertyStr(ctx, o, "easing", JS_NewString(ctx, k->easing));
        JS_SetPropertyStr(ctx, o, "composite", JS_NewString(ctx, COMPOSITE[k->composite]));
        for (j = 0; j < k->n; j += 2) {
            ke_idl_name(k->decl[j], name, sizeof name);
            JS_SetPropertyStr(ctx, o, name, JS_NewString(ctx, k->decl[j + 1]));
        }
        JS_SetPropertyStr(ctx, o, "computedOffset", JS_NewFloat64(ctx, k->offset));
        JS_DefinePropertyValueUint32(ctx, out, (uint32_t)i, o, JS_PROP_C_W_E);
    }
    keyframe_list_free(&l);
    return out;
}

/* ---- the attributes ------------------------------------------------------------------------------------------------- */

enum { KE_TARGET = 0, KE_PSEUDO, KE_COMPOSITE_OP };
static const char *const KE_ATTRIBUTE[] = { "target", "pseudoElement", "composite" };
static const char *const KE_FIELD[] = { "target", "pseudo", "composite" };

static JSValue js_ke_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue r, v;

    if (!keyframe_effect_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "'%s' getter called on an object that is not a KeyframeEffect", KE_ATTRIBUTE[magic]);
    r = keyframe_effect_record(ctx, this_val);
    v = ke_get(ctx, r, KE_FIELD[magic]);
    JS_FreeValue(ctx, r);
    return JS_IsUndefined(v) ? JS_NULL : v;
}

/* A `pseudoElement` as it is held: null, or the selector of a pseudo-element, its one-colon spellings with two (§6.6.1). False with
   a SyntaxError live. */
static bool ke_pseudo(JSContext *ctx, JSValueConst v, JSValue *out)
{
    static const char *const LEGACY[] = { ":before", ":after", ":first-line", ":first-letter" };
    static const char *const NAMES[] = { "::before", "::after", "::first-line", "::first-letter", "::marker", "::placeholder",
                                         "::selection", "::backdrop", "::file-selector-button", "::scroll-marker" };
    char text[64];
    const char *s;
    size_t i;

    *out = JS_NULL;
    if (JS_IsNull(v) || JS_IsUndefined(v)) return true;
    s = JS_ToCString(ctx, v);
    if (s == NULL) return false;
    snprintf(text, sizeof text, "%s", s);
    JS_FreeCString(ctx, s);
    for (i = 0; i < sizeof LEGACY / sizeof LEGACY[0]; i++)
        if (strcmp(LEGACY[i], text) == 0) snprintf(text, sizeof text, ":%s", LEGACY[i]);
    for (i = 0; i < sizeof NAMES / sizeof NAMES[0]; i++)
        if (strcmp(NAMES[i], text) == 0) {
            *out = JS_NewString(ctx, text);
            return true;
        }
    JS_ThrowDOMException(ctx, "SyntaxError", "'%s' is not a valid pseudo-element.", text);
    return false;
}

static JSValue js_ke_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue r = keyframe_effect_record(ctx, this_val), v = JS_NULL;
    const char *s;
    size_t i;
    bool known = false;

    switch (magic) {
    case KE_TARGET: v = JS_IsUndefined(val) ? JS_NULL : JS_DupValue(ctx, val); break;
    case KE_PSEUDO:
        if (!ke_pseudo(ctx, val, &v)) {
            JS_FreeValue(ctx, r);
            return JS_EXCEPTION;
        }
        break;
    case KE_COMPOSITE_OP:
        /* Web IDL §3.7.6 step 3.6: a string that is no value of the enumeration is ignored. */
        s = JS_ToCString(ctx, val);
        for (i = 0; s != NULL && KE_COMPOSITE[i] != NULL; i++) known = known || strcmp(KE_COMPOSITE[i], s) == 0;
        JS_FreeCString(ctx, s);
        if (!known) {
            JS_FreeValue(ctx, r);
            return JS_UNDEFINED;
        }
        v = JS_DupValue(ctx, val);
        break;
    default: DFAIL("a KeyframeEffect setter was installed with a magic its switch does not have");
    }
    ke_put(ctx, r, KE_FIELD[magic], v);
    ke_changed(ctx, r);
    JS_FreeValue(ctx, r);
    return JS_UNDEFINED;
}

enum { KE_GET_TIMING = 0, KE_GET_COMPUTED_TIMING, KE_UPDATE_TIMING };

static JSValue js_ke_timing(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue r = keyframe_effect_record(ctx, this_val), out = JS_UNDEFINED;

    if (magic != KE_UPDATE_TIMING) {
        out = ke_timing(ctx, r, magic == KE_GET_COMPUTED_TIMING);
    } else if (argc > 0 && JS_IsObject(argv[0])) {
        if (ke_update_timing(ctx, r, argv[0])) ke_changed(ctx, r);
        else out = JS_EXCEPTION;
    }
    JS_FreeValue(ctx, r);
    return out;
}

/* ---- the members that answer for the element's style ----------------------------------------------------------------- */

#define KE_READ_STAGES(X) \
    X(KE_READ_STYLE, "Web Animations §6.5 \"The AnimationEffect interface\" getTiming() / getComputedTiming() and §6.6's " \
                     "getKeyframes() (the style changes pending over the owning element of a CSS animation, then the answer)")
enum { IDL_STEP_STAGE_BASE(KE_READ_STAGES) KE_READ_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const KE_READ_STEPS[] = { KE_READ_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    StyleChangeWalk *walk;   /* the style change event's walk, a cache; NULL while none is in progress */
} KeReadState;

enum { KE_READ_KEYFRAMES = 3 };

static void ke_read_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    v->cache(ctx, (void **)&((KeReadState *)st)->walk, style_change_walk_destroy);
}

/* The owning element of the animation of the effect record `r`, borrowed, or NULL. */
static lxb_dom_element_t *ke_owner(JSContext *ctx, JSValueConst r)
{
    JSValue animation = ke_get(ctx, r, "animation"), slots, owner;
    lxb_dom_element_t *el = NULL;

    if (JS_IsObject(animation) && (css_animations_has_owning_element(ctx, animation) ||
                                   css_transitions_has_owning_element(ctx, animation))) {
        slots = animation_slots(ctx, animation);
        owner = JS_GetPropertyStr(ctx, slots, "owner");
        el = element_of_value(owner);
        JS_FreeValue(ctx, owner);
        JS_FreeValue(ctx, slots);
    }
    JS_FreeValue(ctx, animation);
    return el;
}

/* CSS Animations Level 2 §4 "Changes to animation properties": what an animation's effect answers has the style changes pending. */
static int js_ke_read_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result,
                           JSValue *presult, JSValue **out_cb, int *out_argc)
{
    KeReadState *s = st;
    const int member = idl_step_magic(hdr);
    lxb_dom_element_t *owner;
    JSValue r;
    int rc;

    (void)argc; (void)argv; (void)cb_result; (void)out_cb; (void)out_argc;
    STEP_DISPATCH(KE_READ_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(KE_READ_STYLE);
    r = keyframe_effect_record(ctx, hdr->this_val);
    owner = ke_owner(ctx, r);
    JS_FreeValue(ctx, r);
    if (owner != NULL) {
        rc = style_change_event_run_for(ctx, hdr, &s->walk, lxb_dom_interface_node(owner));
        if (rc) return rc;
    }
    *presult = member == KE_READ_KEYFRAMES ? js_ke_get_keyframes(ctx, hdr->this_val, 0, NULL, 0)
                                           : js_ke_timing(ctx, hdr->this_val, 0, NULL, member);
    return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const IdlStepDecl KE_READ_DECL = {
    js_ke_read_step, sizeof(KeReadState), ke_read_visit, NULL,
    "Web Animations §6.5 getTiming() / getComputedTiming() and §6.6 getKeyframes()", KE_READ_STEPS
};

/* ---- the members that take keyframes ---------------------------------------------------------------------------------- */

/* §3.2.17's read order: EffectTiming, KeyframeEffectOptions, KeyframeAnimationOptions. */
static const IdlDictMember KE_OPTIONS[] = {
    { "delay", IDL_DOUBLE, false, NULL, 0 },
    { "direction", IDL_ENUM, false, KE_DIRECTION, 0 },
    { "duration", IDL_ANY, false, NULL, 0 },
    { "easing", IDL_DOMSTRING, false, NULL, 0 },
    { "endDelay", IDL_DOUBLE, false, NULL, 0 },
    { "fill", IDL_ENUM, false, KE_FILL, 0 },
    { "iterationStart", IDL_DOUBLE, false, NULL, 0 },
    { "iterations", IDL_UNRESTRICTED_DOUBLE, false, NULL, 0 },
    { "composite", IDL_ENUM, false, KE_COMPOSITE, 1 },
    { "pseudoElement", IDL_DOMSTRING_NULLABLE, false, NULL, 1 },
    { "id", IDL_DOMSTRING, false, NULL, 2 },
    { "timeline", IDL_INTERFACE_NULLABLE, false, NULL, 2, .iface_is = animation_timeline_is, .iface_name = "AnimationTimeline" },
};
enum { KE_TIMING_MEMBERS = 8, KE_EFFECT_MEMBERS = 10, KE_ANIMATE_MEMBERS = 12 };
static const IdlDictDecl KE_EFFECT_OPTIONS = { "KeyframeEffectOptions", KE_OPTIONS, KE_EFFECT_MEMBERS };
static const IdlDictDecl KE_ANIMATION_OPTIONS = { "KeyframeAnimationOptions", KE_OPTIONS, KE_ANIMATE_MEMBERS };

enum { KE_CONSTRUCT = 0, KE_SET_KEYFRAMES, KE_ANIMATE };

#define KE_STAGES(X)                                                                                                       \
    X(KE_STAGE_OPTIONS, "Web Animations §6.6.1 KeyframeEffect(target, keyframes, options) / §6.8 animate() (the options)") \
    X(KE_STAGE_KEYFRAMES, "Web Animations §6.6.3 Processing a keyframes argument (one read of it at a time)")
enum { IDL_STEP_STAGE_BASE(KE_STAGES) KE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const KE_STEPS[] = { KE_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    IdlDictWalk       walk;
    JSValue           options;     /* the converted dictionary, or undefined */
    double            duration;    /* the options argument that is a number */
    uint8_t           is_number;
    KeyframesArgument keyframes;
} KeState;

static void ke_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    KeState *s = st;

    idl_dict_walk_visit(ctx, &s->walk, NULL, 0, v);
    v->val(ctx, &s->options);
    keyframes_argument_visit(ctx, &s->keyframes, v);
}

/* `(unrestricted double or KeyframeEffectOptions)`: Web IDL §3.2.25 takes the dictionary for undefined, null and an object, and
   ToNumber's answer otherwise. */
static int ke_options(JSContext *ctx, JSStepHdr *hdr, KeState *s, JSValueConst v, const IdlDictDecl *d, JSValue in,
                      JSValue **out_cb, int *out_argc)
{
    int r;

    if (!JS_IsObject(v) && !JS_IsUndefined(v) && !JS_IsNull(v)) {
        s->is_number = 1;
        return step_todouble_run(ctx, hdr, v, in, &s->duration, out_cb, out_argc);
    }
    if (!s->walk.started) {
        r = idl_dict_walk_start(ctx, &s->walk, v, d->members, d->n, idl_dict_declared(d), d->name, 0, NULL, NULL, 0);
        if (r < 0) return r;
    }
    r = idl_dict_walk_run(ctx, hdr, &s->walk, NULL, 0, in, out_cb, out_argc);
    if (r == 0) s->options = idl_dict_walk_take(ctx, &s->walk);
    return r;
}

/* The effect §6.6.1's constructor builds on `target`; an exception with its error live. OWNED: a record. */
static JSValue ke_build(JSContext *ctx, KeState *s, JSValueConst target, bool has_keyframes)
{
    JSValue r = ke_record_new(ctx), v, pseudo;
    KeyframeList given = { 0 };

    if (s->is_number) {
        if (isnan(s->duration) || s->duration < 0) {
            JS_ThrowTypeError(ctx, "duration must be non-negative or auto");
            goto refused;
        }
        ke_put(ctx, r, "duration", JS_NewFloat64(ctx, s->duration));
        ke_put(ctx, r, "autoDuration", JS_FALSE);
    } else {
        if (!ke_update_timing(ctx, r, s->options)) goto refused;
        v = idl_dict_get(ctx, s->options, "pseudoElement");
        if (!ke_pseudo(ctx, v, &pseudo)) {
            JS_FreeValue(ctx, v);
            goto refused;
        }
        JS_FreeValue(ctx, v);
        ke_put(ctx, r, "pseudo", pseudo);
        v = idl_dict_get(ctx, s->options, "composite");
        if (JS_IsString(v)) ke_put(ctx, r, "composite", v);
        else JS_FreeValue(ctx, v);
    }
    ke_put(ctx, r, "target", JS_IsObject(target) ? JS_DupValue(ctx, target) : JS_NULL);
    if (has_keyframes && !keyframes_argument_take(ctx, &s->keyframes, &given)) goto refused;
    ke_set_frames(ctx, r, &given);
    return r;
refused:
    JS_FreeValue(ctx, r);
    return JS_EXCEPTION;
}

/* §6.6.1's KeyframeEffect(source): a new effect with the source's keyframes, target, composite operation and timing. */
static JSValue ke_copy(JSContext *ctx, JSValueConst source)
{
    static const char *const FIELD[] = { "duration", "autoDuration", "delay", "endDelay", "iterations", "iterationStart", "direction",
                                         "fill", "easing", "target", "pseudo", "composite", "frames", "given" };
    JSValue from = keyframe_effect_record(ctx, source), r = ke_record_new(ctx);
    size_t i;

    for (i = 0; i < sizeof FIELD / sizeof FIELD[0]; i++) {
        JSValue v = ke_get(ctx, from, FIELD[i]);

        if (JS_IsUndefined(v)) JS_FreeValue(ctx, v);
        else ke_put(ctx, r, FIELD[i], v);
    }
    JS_FreeValue(ctx, from);
    return r;
}

static int js_ke_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result, JSValue *presult,
                      JSValue **out_cb, int *out_argc)
{
    KeState *s = st;
    const int member = idl_step_magic(hdr);
    const int at = member == KE_CONSTRUCT ? 1 : 0;   /* the keyframes argument's position */
    JSValueConst target = member == KE_CONSTRUCT ? argc > 0 ? argv[0] : JS_UNDEFINED : hdr->this_val;
    JSValueConst keyframes = argc > at ? argv[at] : JS_NULL;
    JSValue effect, timeline, id;
    int r;

    STEP_DISPATCH(KE_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(KE_STAGE_OPTIONS);
    if (!s->walk.started && !s->is_number) {
        keyframes_argument_begin(&s->keyframes);
        s->options = JS_UNDEFINED;
        if (member == KE_CONSTRUCT && argc < 2) {
            if (!keyframe_effect_is(ctx, target)) {
                JS_ThrowTypeError(ctx, "Failed to construct 'KeyframeEffect': parameter 1 is not of type 'KeyframeEffect'.");
                return JS_STEP_ABRUPT;
            }
            effect = ke_copy(ctx, target);
            *presult = keyframe_effect_object(ctx, effect);
            JS_FreeValue(ctx, effect);
            return JS_STEP_DONE;
        }
        if (member == KE_CONSTRUCT && !JS_IsNull(target) && !JS_IsUndefined(target) && !element_is(target)) {
            JS_ThrowTypeError(ctx, "Failed to construct 'KeyframeEffect': parameter 1 is not of type 'Element'.");
            return JS_STEP_ABRUPT;
        }
    }
    if (member != KE_SET_KEYFRAMES) {
        r = ke_options(ctx, hdr, s, argc > at + 1 ? argv[at + 1] : JS_UNDEFINED,
                       member == KE_ANIMATE ? &KE_ANIMATION_OPTIONS : &KE_EFFECT_OPTIONS, cb_result, out_cb, out_argc);
        if (r != 0) return r;
        cb_result = JS_UNDEFINED;
    }
    STEP_GOTO(hdr->stage, KE_STAGE_KEYFRAMES, &hdr->get_phase, &hdr->str_phase, NULL);
    JS_FreeValue(ctx, cb_result);
    return JS_STEP_YIELD;

    STEP_ARM(KE_STAGE_KEYFRAMES);
    if (JS_IsObject(keyframes)) {
        r = keyframes_argument_run(ctx, hdr, &s->keyframes, keyframes, cb_result, out_cb, out_argc);
        if (r != 0) return r;
    } else {
        JS_FreeValue(ctx, cb_result);
    }
    if (member == KE_SET_KEYFRAMES) {
        KeyframeList given = { 0 };

        if (JS_IsObject(keyframes) && !keyframes_argument_take(ctx, &s->keyframes, &given)) return JS_STEP_ABRUPT;
        effect = keyframe_effect_record(ctx, hdr->this_val);
        ke_set_frames(ctx, effect, &given);
        ke_changed(ctx, effect);
        JS_FreeValue(ctx, effect);
        *presult = JS_UNDEFINED;
        return JS_STEP_DONE;
    }
    effect = ke_build(ctx, s, target, JS_IsObject(keyframes));
    if (JS_IsException(effect)) return JS_STEP_ABRUPT;
    if (member == KE_CONSTRUCT) {
        *presult = keyframe_effect_object(ctx, effect);
    } else {
        timeline = s->is_number ? JS_UNDEFINED : idl_dict_get(ctx, s->options, "timeline");
        id = s->is_number ? JS_UNDEFINED : idl_dict_get(ctx, s->options, "id");
        *presult = animation_start(ctx, effect, timeline, id);
        JS_FreeValue(ctx, timeline);
        JS_FreeValue(ctx, id);
    }
    JS_FreeValue(ctx, effect);
    return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const IdlStepDecl KE_DECL = {
    .body = js_ke_step, .state_size = sizeof(KeState), .visit = ke_visit,
    .algorithm = "Web Animations §6.6 KeyframeEffect(target, keyframes, options) / setKeyframes() / §6.8 animate()", .steps = KE_STEPS
};

/* ---- install ---------------------------------------------------------------------------------------------------------------- */

void keyframe_effect_install_element_members(JSContext *ctx, JSValueConst element_proto)
{
    DCHECK(g_id_animate >= 0, "Element.animate was installed before Web Animations was declared");
    idl_install_method(ctx, element_proto, "animate", g_id_animate);
}

static void keyframe_effect_install_realm(JSContext *ctx)
{
    JSValue base = JS_NewObject(ctx), proto;

    CHECK(!JS_IsException(base), "AnimationEffect.prototype could not be allocated");
    idl_interface_tag(ctx, base, "AnimationEffect");
    idl_install_method(ctx, base, "getComputedTiming", g_id_computed_timing);
    idl_install_method(ctx, base, "getTiming", g_id_get_timing);
    idl_install_method(ctx, base, "updateTiming", g_id_update_timing);
    proto = JS_NewObjectProto(ctx, base);   /* §6.6: `interface KeyframeEffect : AnimationEffect` */
    CHECK(!JS_IsException(proto), "KeyframeEffect.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "KeyframeEffect");
    idl_install_accessor(ctx, proto, "target", js_ke_get, KE_TARGET, g_id_set_target);
    idl_install_accessor(ctx, proto, "pseudoElement", js_ke_get, KE_PSEUDO, g_id_set_pseudo);
    idl_install_accessor(ctx, proto, "composite", js_ke_get, KE_COMPOSITE_OP, g_id_set_composite);
    idl_install_method(ctx, proto, "getKeyframes", g_id_get_keyframes);
    idl_install_method(ctx, proto, "setKeyframes", g_id_set_keyframes);
    JS_SetClassProto(ctx, g_base_class, base);
    JS_SetClassProto(ctx, g_class, proto);
}

void keyframe_effect_install(JSContext *ctx, JSValueConst global)
{
    JSValue base = JS_GetClassProto(ctx, g_base_class), proto = JS_GetClassProto(ctx, g_class), base_ctor, ctor;

    DCHECK(JS_IsObject(base) && JS_IsObject(proto), "KeyframeEffect was installed in a realm with no prototype for it");
    base_ctor = idl_interface_object(ctx, "AnimationEffect", base);
    ctor = idl_step_constructor(ctx, "KeyframeEffect", g_id_ctor);
    CHECK(!JS_IsException(base_ctor) && !JS_IsException(ctor), "the KeyframeEffect interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    CHECK(JS_SetPrototype(ctx, ctor, base_ctor) >= 0, "the KeyframeEffect interface object could not inherit");
    JS_FreeValue(ctx, base);
    JS_FreeValue(ctx, proto);
    idl_define_global_property_reference(ctx, global, "AnimationEffect", base_ctor);
    idl_define_global_property_reference(ctx, global, "KeyframeEffect", ctor);
}

void keyframe_effect_init(JSContext *ctx)
{
    static const IdlArgType CTOR_ARGS[3] = { IDL_ANY, IDL_OBJECT_NULLABLE, IDL_ANY };
    static const IdlArgType ANIMATE_ARGS[2] = { IDL_OBJECT_NULLABLE, IDL_ANY };
    static const IdlArgType TIMING_ARGS[1] = { IDL_DICT };
    JSRuntime *rt = JS_GetRuntime(ctx);
    JSClassDef def = { "KeyframeEffect" }, base = { "AnimationEffect" };

    DCHECK(g_rt == NULL, "keyframe_effect_init ran twice — §6.6 is declared once per agent");
    g_rt = rt;
    JS_NewClassID(rt, &g_class);
    JS_NewClassID(rt, &g_base_class);
    CHECK(JS_NewClass(rt, g_class, &def) == 0 && JS_NewClass(rt, g_base_class, &base) == 0,
          "KeyframeEffect's prototype slot could not be declared");
    g_key = JS_NewPrivateSymbol(ctx, "keyframeEffect");
    CHECK(!JS_IsException(g_key), "the KeyframeEffect record key could not be allocated");
    (void)idl_dict_declare(ctx, &KE_EFFECT_OPTIONS);
    (void)idl_dict_declare(ctx, &KE_ANIMATION_OPTIONS);
    g_id_ctor = idl_method_id_step(ctx, CTOR_ARGS, 3, NULL, 0, &KE_DECL, KE_CONSTRUCT);
    idl_optional_from(1);
    g_id_set_keyframes = idl_method_id_step(ctx, CTOR_ARGS + 1, 1, NULL, 0, &KE_DECL, KE_SET_KEYFRAMES);
    idl_this_iface(ke_is_value, "KeyframeEffect");
    g_id_animate = idl_method_id_step(ctx, ANIMATE_ARGS, 2, NULL, 0, &KE_DECL, KE_ANIMATE);
    idl_optional_from(1);
    idl_this_iface(element_is, "Element");
    g_id_get_timing = idl_method_id_step(ctx, NULL, 0, NULL, 0, &KE_READ_DECL, KE_GET_TIMING);
    idl_this_iface(ke_is_value, "AnimationEffect");
    g_id_computed_timing = idl_method_id_step(ctx, NULL, 0, NULL, 0, &KE_READ_DECL, KE_GET_COMPUTED_TIMING);
    idl_this_iface(ke_is_value, "AnimationEffect");
    g_id_update_timing = idl_method_id_dict(ctx, TIMING_ARGS, 1, KE_OPTIONS, KE_TIMING_MEMBERS, js_ke_timing, KE_UPDATE_TIMING);
    idl_optional_from(0);
    idl_this_iface(ke_is_value, "AnimationEffect");
    g_id_get_keyframes = idl_method_id_step(ctx, NULL, 0, NULL, 0, &KE_READ_DECL, KE_READ_KEYFRAMES);
    idl_this_iface(ke_is_value, "KeyframeEffect");
    g_id_set_target = idl_setter_id(ctx, IDL_INTERFACE_NULLABLE, false, js_ke_set, KE_TARGET);
    idl_arg_iface(0, ke_is_element, "Element");
    idl_this_iface(ke_is_value, "KeyframeEffect");
    g_id_set_pseudo = idl_setter_id(ctx, IDL_DOMSTRING_NULLABLE, false, js_ke_set, KE_PSEUDO);
    idl_this_iface(ke_is_value, "KeyframeEffect");
    g_id_set_composite = idl_setter_id(ctx, IDL_DOMSTRING, false, js_ke_set, KE_COMPOSITE_OP);
    idl_this_iface(ke_is_value, "KeyframeEffect");
    agent_state_class("animation", &g_class, "Web Animations §6.6 KeyframeEffect's prototype slot and brand");
    agent_state_class("animation", &g_base_class, "Web Animations §6.5 AnimationEffect's prototype slot");
    agent_state_ptr("animation", &g_rt, "the runtime Web Animations §6.6 was declared in");
    agent_state_value("animation", &g_key, "the private key a KeyframeEffect's record lives under");
    agent_state_id("animation", &g_id_ctor, "§6.6.1 KeyframeEffect's constructor declaration");
    agent_state_id("animation", &g_id_set_keyframes, "§6.6 KeyframeEffect's `setKeyframes()` declaration");
    agent_state_id("animation", &g_id_animate, "§6.8 Element's `animate()` declaration");
    agent_state_id("animation", &g_id_get_timing, "§6.5 AnimationEffect's `getTiming()` declaration");
    agent_state_id("animation", &g_id_computed_timing, "§6.5 AnimationEffect's `getComputedTiming()` declaration");
    agent_state_id("animation", &g_id_update_timing, "§6.5 AnimationEffect's `updateTiming()` declaration");
    agent_state_id("animation", &g_id_get_keyframes, "§6.6 KeyframeEffect's `getKeyframes()` declaration");
    agent_state_id("animation", &g_id_set_target, "§6.6 KeyframeEffect's `target` setter declaration");
    agent_state_id("animation", &g_id_set_pseudo, "§6.6 KeyframeEffect's `pseudoElement` setter declaration");
    agent_state_id("animation", &g_id_set_composite, "§6.6 KeyframeEffect's `composite` setter declaration");
    realm_declare_intrinsic(keyframe_effect_install_realm);
}

void keyframe_effect_free(JSRuntime *rt)
{
    DCHECK(g_rt == rt, "KeyframeEffect was released against a runtime other than the one it was declared in");
    JS_FreeValueRT(rt, g_key);
    agent_state_reached("animation");   /* animation_free undoes the row's slots, these included */
}
