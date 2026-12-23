/* CSS Animations' CSSAnimation objects. See css_animations.h. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/layout/layout_job.h"
#include "core/agent_state.h"
#include "core/animation/animation.h"
#include "core/animation/animation_event.h"
#include "core/animation/animation_timeline.h"
#include "core/animation/animation_holder.h"
#include "core/animation/css_animations.h"
#include "core/dom/pseudo_element.h"
#include "core/animation/css_transitions.h"
#include "core/animation/transition_event.h"
#include "core/events/event_target.h"
#include "core/animation/css_keyframe_effect.h"
#include "core/animation/document_animations.h"
#include "core/css/css_animation_shorthand.h"
#include "core/css/css_author_sheets.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_time_value.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/idl_args.h"
#include "core/realm.h"

static JSRuntime *g_rt;
static JSClassID g_class;              /* CSSAnimation's prototype slot; instances are Animation's class */
static JSValue g_key = JS_UNDEFINED;   /* the private Symbol an element's CSS animations live under */

static uint32_t ca_len(JSContext *ctx, JSValueConst arr)
{
    JSValue len = JS_GetPropertyStr(ctx, arr, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    return n;
}

/* ---- the computed values, as a coordinated value list -------------------------------------------------- */

typedef CssComputedList CaList;

static void ca_list_free(CaList *l)
{
    css_comma_list_free(l->v, l->n);
    l->v = NULL;
    l->n = 0;
}

/* The longhand's computed list, read through CSS Values 4 Appendix A "Coordinating List-Valued Properties": item `i` of
   a list shorter than the base's repeats it. */
static void ca_longhand(lxb_dom_element_t *el, const char *name, CaList *out)
{
    char *v = css_computed_value(el, name);

    DCHECK(v != NULL, "a list-valued longhand computed to no value — its row derives one for every element");
    out->n = css_comma_list_items(v, &out->v);
    free(v);
    DCHECK(out->n > 0, "a list-valued longhand computed to an empty list — its grammar admits none");
}

static const char *ca_item(const CaList *l, int i) { return l->v[i % l->n]; }

void css_computed_list(lxb_dom_element_t *el, const char *name, CssComputedList *out) { ca_longhand(el, name, out); }

void css_computed_list_free(CssComputedList *l) { ca_list_free(l); }

/* A `<keyframes-name>` item as the name it is: a `<string>`'s contents, or the identifier. OWNED. */
static char *ca_name_of(const char *item)
{
    size_t n = strlen(item), i, k = 0;
    char *out = malloc(n + 1);

    CHECK(out != NULL, "CSS Animations: OOM reading an animation name");
    if (n >= 2 && (item[0] == '"' || item[0] == '\'')) {
        for (i = 1; i + 1 < n; i++) {
            if (item[i] == '\\' && i + 2 < n) i++;
            out[k++] = item[i];
        }
        out[k] = '\0';
        return out;
    }
    memcpy(out, item, n + 1);
    return out;
}

/* The associated effect for the `i`th animation, of the keyframes `rule` gives `el`: its timing (Web Animations §4.6) is CSS
   Animations Level 2 §4's correspondence of each longhand to its Web Animations concept, and its `frames` and `composite`
   are core/animation/keyframe_list.h's text and §4.4's operation. */
static JSValue ca_effect(JSContext *ctx, lxb_dom_element_t *el, const CssRuleKeyframes *rule, const CaList *lists, int i)
{
    char *frames = css_keyframe_effect_frames(el, rule, ca_item(&lists[1], i));
    JSAtom text = JS_NewAtom(ctx, frames);
    JSValue fx = JS_NewObjectProto(ctx, JS_NULL);
    double duration = 0, delay = 0, iterations = 1;
    const char *count = ca_item(&lists[3], i);
    bool parsed;

    CHECK(!JS_IsException(fx), "a CSS animation's effect timing could not be allocated");
    parsed = css_time_value_ms(ca_item(&lists[0], i), &duration);
    DCHECK(parsed, "a computed `animation-duration` item is not a time — its computed value is one by definition");
    parsed = css_time_value_ms(ca_item(&lists[2], i), &delay);
    DCHECK(parsed, "a computed `animation-delay` item is not a time — its computed value is one by definition");
    iterations = strcmp(count, "infinite") == 0 ? INFINITY : strtod(count, NULL);
    JS_SetPropertyStr(ctx, fx, "duration", JS_NewFloat64(ctx, duration));
    JS_SetPropertyStr(ctx, fx, "delay", JS_NewFloat64(ctx, delay));
    JS_SetPropertyStr(ctx, fx, "iterations", JS_NewFloat64(ctx, iterations));
    JS_SetPropertyStr(ctx, fx, "endDelay", JS_NewFloat64(ctx, 0));
    JS_SetPropertyStr(ctx, fx, "iterationStart", JS_NewFloat64(ctx, 0));
    JS_SetPropertyStr(ctx, fx, "direction", JS_NewString(ctx, ca_item(&lists[4], i)));
    JS_SetPropertyStr(ctx, fx, "fill", JS_NewString(ctx, ca_item(&lists[5], i)));
    /* CSS Animations Level 2 §4.3 "The animation-easing property": its `auto` sets the effect easing function to
       linear, which is every element's value while Chrome 155 ships no animation-easing. */
    JS_SetPropertyStr(ctx, fx, "easing", JS_NewString(ctx, "linear"));
    /* The runtime's one string of that text, which every element of one animation holds. */
    CHECK(text != JS_ATOM_NULL, "a CSS animation's keyframes could not be held");
    JS_SetPropertyStr(ctx, fx, "frames", JS_AtomToString(ctx, text));
    JS_SetPropertyStr(ctx, fx, "composite", JS_NewString(ctx, ca_item(&lists[7], i)));
    JS_FreeAtom(ctx, text);
    free(frames);
    return fx;
}

static const char *const CA_FIELD[] = { "duration", "delay", "iterations", "direction", "fill", "frames", "composite" };

/* Keeps on `effect` what the element's style gave it, so a later style is compared with that and not with what the page's code
   made of it since. */
static void ca_effect_styled(JSContext *ctx, JSValueConst effect)
{
    JSValue styled = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(styled), "a CSS animation's effect could not be held");
    for (size_t i = 0; i < sizeof CA_FIELD / sizeof CA_FIELD[0]; i++)
        JS_SetPropertyStr(ctx, styled, CA_FIELD[i], JS_GetPropertyStr(ctx, effect, CA_FIELD[i]));
    JS_SetPropertyStr(ctx, effect, "styled", styled);
}

static bool ca_field_same(JSContext *ctx, JSValueConst a, JSValueConst b, const char *field)
{
    JSValue x = JS_GetPropertyStr(ctx, a, field), y = JS_GetPropertyStr(ctx, b, field);
    const bool same = JS_IsStrictEqual(ctx, x, y);

    JS_FreeValue(ctx, x);
    JS_FreeValue(ctx, y);
    return same;
}

/* CSS Animations Level 2 §4's update of `animation`, whose effect is `held`, to `fx`, the one its element's style now gives: a
   property the style changed is carried over, unless the page's code changed that part of the effect or replaced the effect. */
static void ca_effect_update(JSContext *ctx, JSValueConst animation, JSValueConst held, JSValueConst fx)
{
    JSValue styled = JS_IsObject(held) ? JS_GetPropertyStr(ctx, held, "styled") : JS_UNDEFINED;
    bool changed = false;

    /* The values of the keyframes it had, and below those of the ones it has. */
    for (size_t i = 0; JS_IsObject(styled) && !changed && i < sizeof CA_FIELD / sizeof CA_FIELD[0]; i++)
        changed = !ca_field_same(ctx, styled, fx, CA_FIELD[i]);
    if (changed) animation_effect_written(ctx, animation, false);
    changed = false;
    for (size_t i = 0; JS_IsObject(styled) && i < sizeof CA_FIELD / sizeof CA_FIELD[0]; i++) {
        const char *f = CA_FIELD[i];

        if (ca_field_same(ctx, styled, fx, f)) continue;
        if (ca_field_same(ctx, styled, held, f)) JS_SetPropertyStr(ctx, held, f, JS_GetPropertyStr(ctx, fx, f));
        JS_SetPropertyStr(ctx, styled, f, JS_GetPropertyStr(ctx, fx, f));
        changed = true;
    }
    JS_FreeValue(ctx, styled);
    if (!changed) return;
    animation_effect_written(ctx, animation, false);
    animation_effect_changed(ctx, animation);
}

/* ---- Level 2 §5.1 event dispatch ------------------------------------------------------------------------- */

static int ca_int_slot(JSContext *ctx, JSValueConst slots, const char *k, int dflt)
{
    JSValue v = JS_GetPropertyStr(ctx, slots, k);
    int32_t n = dflt;

    if (JS_IsNumber(v)) JS_ToInt32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

void css_animations_queue_event(JSContext *ctx, JSValueConst animation, JSValueConst owner, JSValue ev, double elapsed_ms)
{
    JSValue slots = animation_slots(ctx, animation), tl = JS_GetPropertyStr(ctx, slots, "timeline");
    JSValue start = JS_GetPropertyStr(ctx, slots, "start"), rate = JS_GetPropertyStr(ctx, slots, "rate");
    JSValue record, when = JS_NULL;
    double r = 0, s0 = 0;

    DCHECK(animation_timeline_is(ctx, tl), "an animation event was queued for an animation with no timeline — its "
                                           "document for timing holds the pending animation event queue");
    if (JS_IsNumber(start) && JS_IsNumber(rate)) {
        JS_ToFloat64(ctx, &s0, start);
        JS_ToFloat64(ctx, &r, rate);
        if (r != 0) {
            double at = s0 + (animation_effect_number(ctx, animation, "delay") + elapsed_ms) / r;
            JSValue t = JS_NewFloat64(ctx, at);

            when = animation_timeline_to_origin_relative(ctx, tl, t);
        }
    }
    record = animation_timeline_document_record(ctx, tl);
    document_animations_append_event(ctx, record, ev, owner, when, animation);
    JS_FreeValue(ctx, record);
    JS_FreeValue(ctx, when);
    JS_FreeValue(ctx, rate);
    JS_FreeValue(ctx, start);
    JS_FreeValue(ctx, tl);
    JS_FreeValue(ctx, slots);
}

/* Queue one AnimationEvent of `type` for `animation` at `owner`, `elapsed_ms` after the animation's start. */
static void ca_queue(JSContext *ctx, JSValueConst animation, JSValueConst owner, const char *type, double elapsed_ms)
{
    JSValue slots = animation_slots(ctx, animation), name = JS_GetPropertyStr(ctx, slots, "cssName");

    /* "it must be divided by 1,000 to produce a value in seconds before being assigned to the elapsedTime". */
    css_animations_queue_event(ctx, animation, owner, animation_event_new(ctx, type, animation, name, elapsed_ms / 1000.0),
                               elapsed_ms);
    JS_FreeValue(ctx, name);
    JS_FreeValue(ctx, slots);
}

/* `animationcancel` for an animation about to be canceled off its owning element, when it is neither idle nor
   after: elapsed time is "the active time of the animation at the moment it was cancelled calculated using a fill
   mode of both". */
static void ca_cancel_event(JSContext *ctx, JSValueConst animation)
{
    JSValue slots = animation_slots(ctx, animation), owner = JS_GetPropertyStr(ctx, slots, "owner");
    int prev = ca_int_slot(ctx, slots, "cssPrevPhase", ANIMATION_PHASE_IDLE);
    double active = 0;

    if (JS_IsObject(owner) && prev != ANIMATION_PHASE_IDLE && prev != ANIMATION_PHASE_AFTER) {
        if (!animation_active_time(ctx, animation, true, &active)) active = 0;
        ca_queue(ctx, animation, owner, "animationcancel", active);
    }
    JS_SetPropertyStr(ctx, slots, "cssPrevPhase", JS_NewInt32(ctx, ANIMATION_PHASE_IDLE));
    JS_FreeValue(ctx, owner);
    JS_FreeValue(ctx, slots);
}

static void ca_frame_event(JSContext *ctx, JSValueConst animation, JSValueConst owner, bool queues, const char *type,
                           double elapsed_ms)
{
    if (queues) ca_queue(ctx, animation, owner, type, elapsed_ms);
}

/* `queues`: whether the frame's events are queued. */
static void ca_frame(JSContext *ctx, JSValueConst animation, bool queues)
{
    JSValue slots, owner;
    AnimationPhase now, prev;
    double delay, active, end, istart, iend, it = 0, prev_it, iduration;
    bool has_it;

    if (!css_animations_is(ctx, animation)) return;
    slots = animation_slots(ctx, animation);
    owner = JS_GetPropertyStr(ctx, slots, "owner");
    /* "If there is no owning element, no CSS animation events are dispatched". */
    if (!JS_IsObject(owner)) { JS_FreeValue(ctx, owner); JS_FreeValue(ctx, slots); return; }
    now = animation_effect_phase(ctx, animation);
    prev = (AnimationPhase)ca_int_slot(ctx, slots, "cssPrevPhase", ANIMATION_PHASE_IDLE);
    delay = animation_effect_number(ctx, animation, "delay");
    active = animation_effect_number(ctx, animation, "activeDuration");
    end = animation_effect_number(ctx, animation, "endTime");
    istart = fmax(fmin(-delay, active), 0);                 /* interval start */
    iend = fmax(fmin(end - delay, active), 0);               /* interval end */
    has_it = animation_current_iteration(ctx, animation, &it);
    {
        JSValue p = JS_GetPropertyStr(ctx, slots, "cssPrevIteration");

        prev_it = JS_IsNumber(p) ? 0 : NAN;
        if (JS_IsNumber(p)) JS_ToFloat64(ctx, &prev_it, p);
        JS_FreeValue(ctx, p);
    }
    if ((prev == ANIMATION_PHASE_IDLE || prev == ANIMATION_PHASE_BEFORE) && now == ANIMATION_PHASE_ACTIVE) {
        ca_frame_event(ctx, animation, owner, queues, "animationstart", istart);
    } else if ((prev == ANIMATION_PHASE_IDLE || prev == ANIMATION_PHASE_BEFORE) && now == ANIMATION_PHASE_AFTER) {
        ca_frame_event(ctx, animation, owner, queues, "animationstart", istart);
        ca_frame_event(ctx, animation, owner, queues, "animationend", iend);
    } else if (prev == ANIMATION_PHASE_ACTIVE && now == ANIMATION_PHASE_BEFORE) {
        ca_frame_event(ctx, animation, owner, queues, "animationend", istart);
    } else if (prev == ANIMATION_PHASE_ACTIVE && now == ANIMATION_PHASE_ACTIVE) {
        if (has_it && !isnan(prev_it) && it != prev_it) {
            /* The table's †: the iteration boundary crossed, times the iteration duration. */
            double boundary = prev_it > it ? it + 1 : it;

            iduration = animation_effect_number(ctx, animation, "duration");
            ca_frame_event(ctx, animation, owner, queues, "animationiteration",
                     (boundary - animation_effect_number(ctx, animation, "iterationStart")) * iduration);
        }
    } else if (prev == ANIMATION_PHASE_ACTIVE && now == ANIMATION_PHASE_AFTER) {
        ca_frame_event(ctx, animation, owner, queues, "animationend", iend);
    } else if (prev == ANIMATION_PHASE_AFTER && now == ANIMATION_PHASE_ACTIVE) {
        ca_frame_event(ctx, animation, owner, queues, "animationstart", iend);
    } else if (prev == ANIMATION_PHASE_AFTER && now == ANIMATION_PHASE_BEFORE) {
        ca_frame_event(ctx, animation, owner, queues, "animationstart", iend);
        ca_frame_event(ctx, animation, owner, queues, "animationend", istart);
    } else if (prev != ANIMATION_PHASE_IDLE && prev != ANIMATION_PHASE_AFTER && now == ANIMATION_PHASE_IDLE) {
        /* The active time Web Animations §4.5.14's cancel recorded at its moment. Named residual: an animation
           made idle without a cancel (its timeline set to null) reports the previous frame's active time. The next
           diff records it at §4.5.2's set the timeline too. Its absence shows as that `animationcancel`'s
           elapsedTime lagging the moment of the change by up to one frame. */
        JSValue at = JS_GetPropertyStr(ctx, slots, "cancelActiveTime");
        double cancel_ms = 0;

        if (!JS_IsNumber(at)) { JS_FreeValue(ctx, at); at = JS_GetPropertyStr(ctx, slots, "cssPrevActive"); }
        if (JS_IsNumber(at)) JS_ToFloat64(ctx, &cancel_ms, at);
        JS_FreeValue(ctx, at);
        JS_SetPropertyStr(ctx, slots, "cancelActiveTime", JS_UNDEFINED);
        ca_frame_event(ctx, animation, owner, queues, "animationcancel", cancel_ms);
    }
    JS_SetPropertyStr(ctx, slots, "cssPrevPhase", JS_NewInt32(ctx, (int32_t)now));
    JS_SetPropertyStr(ctx, slots, "cssPrevIteration", has_it ? JS_NewFloat64(ctx, it) : JS_NULL);
    {
        double a = 0;

        JS_SetPropertyStr(ctx, slots, "cssPrevActive",
                          animation_active_time(ctx, animation, true, &a) ? JS_NewFloat64(ctx, a) : JS_NULL);
    }
    JS_SetPropertyStr(ctx, slots, "cssSkips", JS_NewBool(ctx, animation_skips_frames(ctx, animation)));
    JS_FreeValue(ctx, owner);
    JS_FreeValue(ctx, slots);
}

void css_animations_frame_events(JSContext *ctx, JSValueConst animation) { ca_frame(ctx, animation, true); }

void css_animations_frame_skipped(JSContext *ctx, JSValueConst animation)
{
    JSValue slots, skips;

    if (!css_animations_is(ctx, animation)) return;
    slots = animation_slots(ctx, animation);
    skips = JS_GetPropertyStr(ctx, slots, "cssSkips");
    if (JS_ToBool(ctx, skips) > 0) ca_frame(ctx, animation, false);
    JS_FreeValue(ctx, skips);
    JS_FreeValue(ctx, slots);
}

/* ---- the element's list --------------------------------------------------------------------------------- */

/* The list `wrap` holds, OWNED, or undefined. Makes no object. */
static JSValue ca_list_held(JSContext *ctx, JSValueConst wrap)
{
    JSAtom k = JS_ValueToAtom(ctx, g_key);
    JSValue l = JS_UNDEFINED;

    CHECK(k != JS_ATOM_NULL, "the CSS animations key could not be reached");
    if (JS_GetOwnSlot(ctx, &l, wrap, k) <= 0) l = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    if (JS_IsArray(l)) return l;
    JS_FreeValue(ctx, l);
    return JS_UNDEFINED;
}

/* The same list, or a new empty one where `wrap` holds none. */
static JSValue ca_list_get(JSContext *ctx, JSValueConst wrap)
{
    JSValue l = ca_list_held(ctx, wrap);

    /* The engine's own list: no %Array.prototype% under it. */
    return JS_IsUndefined(l) ? JS_NewArrayInternal(ctx) : l;
}

static void ca_list_set(JSContext *ctx, JSValueConst wrap, JSValue list)
{
    JSAtom k = JS_ValueToAtom(ctx, g_key);

    CHECK(k != JS_ATOM_NULL, "the CSS animations key could not be reached");
    JS_DefinePropertyValue(ctx, (JSValue)wrap, k, list, JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    JS_FreeAtom(ctx, k);
}

static JSContext *ca_realm(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSContext *ctx = document_realm_of(lxb_dom_interface_node(n->owner_document));

    DCHECK(ctx != NULL, "an element whose CSS animations were asked for has no document realm");
    return ctx;
}

bool css_animations_any(lxb_dom_element_t *el)
{
    JSContext *ctx = ca_realm(el);
    JSValue holder = animation_holder_peek(ctx, el), l;
    bool any;

    if (!JS_IsObject(holder)) return false;
    /* The wrapper is whichever flow's first read the node, so a list born here would be charged to the paths that find
       one and not to the others. */
    l = ca_list_held(ctx, holder);
    JS_FreeValue(ctx, holder);
    any = JS_IsArray(l) && ca_len(ctx, l) > 0;
    JS_FreeValue(ctx, l);
    return any;
}

JSValue css_animations_of(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue holder = animation_holder(ctx, el), l = ca_list_get(ctx, holder);

    JS_FreeValue(ctx, holder);
    return l;
}

/* CSS Animations Level 2 §2.1: an element displayed as `none`, or inside one, runs no animations. */
static bool ca_display_none(lxb_dom_element_t *el)
{
    lxb_dom_element_t *e;

    for (e = el; e != NULL; e = css_parent_element(e))
        if (css_computed_display_is(e, CSS_KEYWORD_NONE)) return true;
    return false;
}

static bool ca_name_is(JSContext *ctx, JSValueConst animation, const char *name)
{
    JSValue slots = animation_slots(ctx, animation), v = JS_GetPropertyStr(ctx, slots, "cssName");
    const char *s = JS_ToCString(ctx, v);
    bool is = s != NULL && strcmp(s, name) == 0;

    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, slots);
    return is;
}

/* Whether `names` lists an animation other than `none`. */
static bool ca_names_any(const CaList *names)
{
    for (int i = 0; i < names->n; i++) if (strcmp(names->v[i], "none") != 0) return true;
    return false;
}

static const char *const LONGHAND_ORDER[] = {
    "animation-duration", "animation-timing-function", "animation-delay", "animation-iteration-count",
    "animation-direction", "animation-fill-mode", "animation-play-state", "animation-composition",
};

/* The `@keyframes` rule named `name` (CSS Animations 1 §3) that applies to `el`'s animations, borrowed, or NULL: one of the
   shadow tree it hosts, or of its own tree. An outer tree's is none, which css-shadow-1 §4.2 "Name-Defining Constructs and Inheritance"
   would find and Chrome 159 does not. */
static const CssRuleKeyframes *ca_keyframes(JSContext *ctx, lxb_dom_element_t *el, const char *name)
{
    const PseudoElement *pe = pseudo_element_from(el);
    lxb_dom_node_t *hosted;
    const CssRuleKeyframes *rule;

    if (pe != NULL) el = pe->originating;
    hosted = shadow_root_of_element(ctx, el);
    rule = hosted != NULL ? css_author_sheets_keyframes(cssom_author_sheets(hosted), name) : NULL;

    return rule != NULL ? rule : css_author_sheets_keyframes(cssom_author_sheets(node_root(lxb_dom_interface_node(el))), name);
}

bool css_animations_element_displayed(lxb_dom_element_t *el) { return !ca_display_none(el); }

/* `rendered`: whether `el` is displayed, and inside nothing displayed as `none`. */
static void ca_update(lxb_dom_element_t *el, bool rendered)
{
    JSContext *ctx = ca_realm(el);
    JSValue holder, existing, fresh, out, proto, tl;
    CaList names = { NULL, 0 }, lists[8];
    int i, j, nl = (int)(sizeof LONGHAND_ORDER / sizeof LONGHAND_ORDER[0]);
    uint32_t k, m;

    DCHECK(g_rt != NULL, "an element's CSS animations were updated before CSSAnimation was declared");
    if (rendered) ca_longhand(el, "animation-name", &names);
    /* Most elements name none and hold none, and an update of them writes nothing. */
    if (!ca_names_any(&names) && !css_animations_any(el)) {
        ca_list_free(&names);
        return;
    }
    holder = animation_holder(ctx, el);
    existing = ca_list_get(ctx, holder);
    for (j = 0; j < nl; j++) {
        lists[j].v = NULL;
        lists[j].n = 0;
        if (names.n) ca_longhand(el, LONGHAND_ORDER[j], &lists[j]);
    }
    proto = JS_GetClassProto(ctx, g_class);
    tl = animation_timeline_default(ctx);
    /* Both lists are the engine's own, so their holes and appends never reach the page's %Array.prototype%. */
    fresh = JS_NewArrayInternal(ctx);
    /* Level 1 §2: "iterating over the new list of animations from last to first, and, for each animation,
       finding the last matching animation in the list of existing animations". */
    for (i = names.n - 1; i >= 0; i--) {
        char *name = ca_name_of(names.v[i]);
        JSValue anim = JS_UNDEFINED, slots, fx, held;
        const CssRuleKeyframes *rule = strcmp(names.v[i], "none") != 0 ? ca_keyframes(ctx, el, name) : NULL;

        if (rule == NULL) { free(name); continue; }
        for (k = ca_len(ctx, existing); k-- > 0;) {
            JSValue a = JS_GetPropertyUint32(ctx, existing, k);

            if (!JS_IsUndefined(a) && ca_name_is(ctx, a, name)) {
                anim = a;
                JS_DefinePropertyValueUint32(ctx, existing, k, JS_UNDEFINED,
                                             JS_PROP_C_W_E);   /* "removed from the existing list" */
                break;
            }
            JS_FreeValue(ctx, a);
        }
        fx = ca_effect(ctx, el, rule, lists, i);
        if (JS_IsUndefined(anim)) {
            layout_job_told_page();
            ca_effect_styled(ctx, fx);
            anim = animation_create(ctx, proto, tl, fx, false);
            slots = animation_slots(ctx, anim);
            animation_holder_own(ctx, anim, el);
            JS_SetPropertyStr(ctx, slots, "cssName", JS_NewString(ctx, name));
            animation_effect_written(ctx, anim, false);
        } else {
            slots = animation_slots(ctx, anim);
            held = JS_GetPropertyStr(ctx, slots, "effect");
            ca_effect_update(ctx, anim, held, fx);
            JS_FreeValue(ctx, held);
        }
        JS_SetPropertyStr(ctx, slots, "cssIndex", JS_NewInt32(ctx, i));
        JS_FreeValue(ctx, fx);
        JS_FreeValue(ctx, slots);
        JS_DefinePropertyValueUint32(ctx, fresh, (uint32_t)i, anim, JS_PROP_C_W_E);
        free(name);
    }
    /* An existing animation nothing matched is canceled and disassociated (Level 2 §2.1); its owning element at
       that moment is what CSS Animations Level 2 §2.2 orders its cancel event by. */
    for (k = 0, m = ca_len(ctx, existing); k < m; k++) {
        JSValue a = JS_GetPropertyUint32(ctx, existing, k), slots;

        if (JS_IsUndefined(a)) continue;
        ca_cancel_event(ctx, a);
        animation_cancel(ctx, a);
        slots = animation_slots(ctx, a);
        JS_SetPropertyStr(ctx, slots, "formerOwner", JS_GetPropertyStr(ctx, slots, "owner"));
        JS_SetPropertyStr(ctx, slots, "owner", JS_NULL);
        JS_FreeValue(ctx, slots);
        animation_effect_written(ctx, a, false);
        JS_FreeValue(ctx, a);
    }
    /* The new list without the names that generated nothing, in `animation-name` order; then Level 2 §4.5's
       play state, applied where it is newly running or newly paused. */
    out = JS_NewArrayInternal(ctx);
    for (i = 0, m = 0; i < names.n; i++) {
        JSValue a = JS_GetPropertyUint32(ctx, fresh, (uint32_t)i), slots, prev;
        const char *state = ca_item(&lists[6], i), *p;
        bool newly;

        if (JS_IsUndefined(a)) continue;
        slots = animation_slots(ctx, a);
        prev = JS_GetPropertyStr(ctx, slots, "cssPlayState");
        p = JS_IsString(prev) ? JS_ToCString(ctx, prev) : NULL;
        newly = p == NULL || strcmp(p, state) != 0;
        JS_FreeCString(ctx, p);
        JS_FreeValue(ctx, prev);
        if (newly) {
            bool ok = strcmp(state, "paused") == 0 ? animation_pause(ctx, a) : animation_play(ctx, a, false);

            /* Web Animations §4.5.9 throws for a page-reversed playback rate over an infinite effect; the style
               change event that ran the procedure has no caller to hand the exception to. */
            if (!ok) JS_FreeValue(ctx, JS_GetException(ctx));
            JS_SetPropertyStr(ctx, slots, "cssPlayState", JS_NewString(ctx, state));
        }
        JS_FreeValue(ctx, slots);
        JS_DefinePropertyValueUint32(ctx, out, m++, a, JS_PROP_C_W_E);
    }
    ca_list_set(ctx, holder, out);
    JS_FreeValue(ctx, fresh);
    JS_FreeValue(ctx, tl);
    JS_FreeValue(ctx, proto);
    JS_FreeValue(ctx, existing);
    JS_FreeValue(ctx, holder);
    for (j = 0; j < nl; j++) ca_list_free(&lists[j]);
    ca_list_free(&names);
}

void css_animations_update(lxb_dom_element_t *el) { ca_update(el, !ca_display_none(el)); }

void css_animations_update_unrendered(lxb_dom_element_t *el) { ca_update(el, false); }

/* ---- CSS Animations Level 2 §2.2 composite order ------------------------------------------------------------- */

static JSValue ca_slot(JSContext *ctx, JSValueConst animation, const char *k)
{
    JSValue slots = animation_slots(ctx, animation), v = JS_GetPropertyStr(ctx, slots, k);

    JS_FreeValue(ctx, slots);
    return v;
}

/* `n`'s parent in the shadow-including tree, a shadow root's being its host. */
static lxb_dom_node_t *ca_including_parent(lxb_dom_node_t *n)
{
    return shadow_root_is(n) ? lxb_dom_interface_node(shadow_root_host(n)) : n->parent;
}

static int ca_depth(lxb_dom_node_t *n)
{
    int d = 0;

    while ((n = ca_including_parent(n)) != NULL) d++;
    return d;
}

int css_animations_tree_order(lxb_dom_node_t *a, lxb_dom_node_t *b)
{
    int da = ca_depth(a), db = ca_depth(b);
    lxb_dom_node_t *x;

    if (a == b) return 0;
    for (; da > db; da--) { a = ca_including_parent(a); if (a == b) return 1; }    /* `b` is an ancestor of `a` */
    for (; db > da; db--) { b = ca_including_parent(b); if (b == a) return -1; }   /* `a` is an ancestor of `b` */
    while (ca_including_parent(a) != ca_including_parent(b)) {
        a = ca_including_parent(a);
        b = ca_including_parent(b);
    }
    /* DOM §4.8's shadow-including preorder has a host's shadow root before its children. */
    if (shadow_root_is(a)) return -1;
    if (shadow_root_is(b)) return 1;
    for (x = a; x; x = x->next)
        if (x == b) return -1;
    return 1;
}

/* The element CSS Animations Level 2 §2.2 orders `animation` by: its owning element, or, for one canceled off it
   and not yet back on the global animation list, the owning element at the moment it was canceled. JS_NULL for
   neither. */
static JSValue ca_order_owner(JSContext *ctx, JSValueConst animation, bool *canceled)
{
    JSValue o = ca_slot(ctx, animation, "owner"), listed;
    int32_t pos = 0;

    *canceled = false;
    if (JS_IsObject(o)) return o;
    JS_FreeValue(ctx, o);
    listed = ca_slot(ctx, animation, "listed");
    JS_ToInt32(ctx, &pos, listed);
    if (pos != 0) return JS_NULL;
    o = ca_slot(ctx, animation, "formerOwner");
    if (!JS_IsObject(o)) { JS_FreeValue(ctx, o); return JS_NULL; }
    *canceled = true;
    return o;
}

bool css_animations_is(JSContext *ctx, JSValueConst v)
{
    JSValue name;
    bool is;

    if (!animation_is(ctx, v)) return false;
    name = ca_slot(ctx, v, "cssName");
    is = JS_IsString(name);
    JS_FreeValue(ctx, name);
    return is;
}

bool css_animations_has_owning_element(JSContext *ctx, JSValueConst animation)
{
    JSValue o = ca_slot(ctx, animation, "owner");
    bool has = JS_IsObject(o);

    JS_FreeValue(ctx, o);
    return has;
}

bool css_animations_heard(JSContext *ctx, JSValueConst animation)
{
    static const char *const ANIMATION[] = { "animationstart", "animationiteration", "animationend", "animationcancel" };
    static const char *const TRANSITION[] = { "transitionrun", "transitionstart", "transitionend", "transitioncancel" };
    const bool css = css_animations_is(ctx, animation);
    JSValue slots, owner, name, ev;
    bool heard = false;

    if (!css && !css_transitions_is(ctx, animation)) return false;
    slots = animation_slots(ctx, animation);
    owner = JS_GetPropertyStr(ctx, slots, "owner");
    JS_FreeValue(ctx, slots);
    if (JS_IsObject(owner)) {
        name = JS_NewString(ctx, "");
        ev = css ? animation_event_new(ctx, ANIMATION[0], animation, name, 0)
                 : transition_event_new(ctx, TRANSITION[0], animation, name, 0);
        heard = event_target_path_listens_any(ctx, owner, ev, css ? ANIMATION : TRANSITION, 4);
        JS_FreeValue(ctx, ev);
        JS_FreeValue(ctx, name);
    }
    JS_FreeValue(ctx, owner);
    return heard;
}

bool css_animations_owned(JSContext *ctx, JSValueConst animation)
{
    bool canceled;
    JSValue o = ca_order_owner(ctx, animation, &canceled);
    bool owned = JS_IsObject(o);

    JS_FreeValue(ctx, o);
    return owned;
}

int css_animations_pseudo_order(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    JSValue pa = ca_slot(ctx, a, "ownerPseudo"), pb = ca_slot(ctx, b, "ownerPseudo");
    const int r = animation_holder_pseudo_order(ctx, pa, pb);

    JS_FreeValue(ctx, pa);
    JS_FreeValue(ctx, pb);
    return r;
}

int css_animations_order(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    bool ka, kb;
    JSValue oa = ca_order_owner(ctx, a, &ka), ob = ca_order_owner(ctx, b, &kb), ia, ib;
    int r;
    int32_t xa = 0, xb = 0;

    DCHECK(JS_IsObject(oa) && JS_IsObject(ob), "CSS Animations §2.2 ordered an animation with no owning element");
    r = css_animations_tree_order(node_of(oa), node_of(ob));
    if (r == 0) r = css_animations_pseudo_order(ctx, a, b);
    /* Within one element, a canceled animation's position sorts before every position not canceled. */
    if (r == 0 && ka != kb) r = ka ? -1 : 1;
    if (r == 0) {
        ia = ca_slot(ctx, a, "cssIndex");
        ib = ca_slot(ctx, b, "cssIndex");
        JS_ToInt32(ctx, &xa, ia);
        JS_ToInt32(ctx, &xb, ib);
        r = xa < xb ? -1 : xa > xb;
    }
    JS_FreeValue(ctx, oa);
    JS_FreeValue(ctx, ob);
    return r;
}

/* ---- CSS Animations Level 2 §6.1 The CSSAnimation interface -------------------------------------------------- */

/* `readonly attribute CSSOMString animationName`: "the value of the animation-name property that caused this
   object to be generated". */
static JSValue js_css_animation_name(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue v;

    (void)magic;
    if (!animation_is(ctx, this_val)) return JS_ThrowTypeError(ctx, "'animationName' getter called on a non-CSSAnimation");
    v = ca_slot(ctx, this_val, "cssName");
    if (!JS_IsString(v)) {
        JS_FreeValue(ctx, v);
        return JS_ThrowTypeError(ctx, "'animationName' getter called on a non-CSSAnimation");
    }
    return v;
}

static void css_animations_install_realm(JSContext *ctx)
{
    JSValue base = animation_proto(ctx), proto, prev;

    prev = JS_GetClassProto(ctx, g_class);
    DCHECK(JS_IsNull(prev), "css_animations_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);
    proto = JS_NewObjectProto(ctx, base);   /* Level 2 §6.1: `interface CSSAnimation : Animation` */
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "CSSAnimation.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "CSSAnimation");
    idl_install_accessor(ctx, proto, "animationName", js_css_animation_name, 0, -1);
    JS_SetClassProto(ctx, g_class, proto);
}

void css_animations_install(JSContext *ctx, JSValueConst global)
{
    JSValue proto = JS_GetClassProto(ctx, g_class), ctor;

    DCHECK(!JS_IsNull(proto), "CSSAnimation was installed in a realm with no prototype for it");
    ctor = idl_interface_object(ctx, "CSSAnimation", proto);
    CHECK(!JS_IsException(ctor), "the CSSAnimation interface object could not be allocated");
    JS_FreeValue(ctx, proto);
    idl_define_global_property_reference(ctx, global, "CSSAnimation", ctor);
}

void css_animations_init(JSContext *ctx)
{
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(g_rt == NULL, "css_animations_init ran twice — CSSAnimation is declared once per agent");
    g_rt = rt;
    {
        JSClassDef def = { "CSSAnimation" };

        JS_NewClassID(rt, &g_class);
        CHECK(JS_NewClass(rt, g_class, &def) == 0, "CSSAnimation's prototype slot could not be declared");
    }
    g_key = JS_NewPrivateSymbol(ctx, "cssAnimations");
    CHECK(!JS_IsException(g_key), "the CSS animations key could not be allocated");
    agent_state_ptr("animation", &g_rt, "the runtime CSS Animations Level 2 §6.1 was declared in");
    agent_state_class("animation", &g_class, "CSS Animations Level 2 §6.1 CSSAnimation's prototype slot");
    agent_state_value("animation", &g_key, "the private key an element's CSS animations live under");
    realm_declare_intrinsic(css_animations_install_realm);
}

void css_animations_free(JSRuntime *rt)
{
    DCHECK(g_rt == rt, "CSSAnimation was released against a runtime other than the one it was declared in");
    JS_FreeValueRT(rt, g_key);
    agent_state_reached("animation");   /* animation_free undoes the row's slots, these included */
}
