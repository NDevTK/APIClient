/* See css_transition_events.h. */
#include <math.h>

#include "check.h"
#include "core/animation/animation.h"
#include "core/animation/css_animations.h"
#include "core/animation/css_transition_events.h"
#include "core/animation/css_transitions.h"
#include "core/animation/transition_event.h"

static void te_queue(JSContext *ctx, JSValueConst animation, JSValueConst slots, JSValueConst owner, const char *type,
                     double elapsed_ms)
{
    JSValue name = JS_GetPropertyStr(ctx, slots, "cssTransitionProperty");

    /* "it must be divided by 1,000 to produce a value in seconds before being assigned to the elapsedTime". */
    css_animations_queue_event(ctx, animation, owner, transition_event_new(ctx, type, animation, name, elapsed_ms / 1000.0),
                               elapsed_ms);
    JS_FreeValue(ctx, name);
}

/* The transition phase at the last frame; `idle` before the first. */
static AnimationPhase te_previous(JSContext *ctx, JSValueConst slots)
{
    JSValue v = JS_GetPropertyStr(ctx, slots, "transitionPrevPhase");
    int32_t n = ANIMATION_PHASE_IDLE;

    if (JS_IsNumber(v)) JS_ToInt32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return (AnimationPhase)n;
}

void css_transitions_cancel_event(JSContext *ctx, JSValueConst animation)
{
    JSValue slots = animation_slots(ctx, animation), owner = JS_GetPropertyStr(ctx, slots, "owner");
    AnimationPhase prev = te_previous(ctx, slots);
    double active = 0;

    DCHECK(css_transitions_is(ctx, animation), "a transition's cancel was announced of something else");
    if (JS_IsObject(owner) && prev != ANIMATION_PHASE_IDLE && prev != ANIMATION_PHASE_AFTER) {
        if (!animation_active_time(ctx, animation, true, &active)) active = 0;
        te_queue(ctx, animation, slots, owner, "transitioncancel", active);
    }
    JS_SetPropertyStr(ctx, slots, "transitionPrevPhase", JS_NewInt32(ctx, ANIMATION_PHASE_IDLE));
    JS_FreeValue(ctx, owner);
    JS_FreeValue(ctx, slots);
}

void css_transitions_frame_events(JSContext *ctx, JSValueConst animation)
{
    JSValue slots, owner;
    AnimationPhase now, prev;
    double delay, active, istart, iend;

    if (!css_transitions_is(ctx, animation)) return;
    slots = animation_slots(ctx, animation);
    owner = JS_GetPropertyStr(ctx, slots, "owner");
    /* "If there is no owning element, no transition events are dispatched". */
    if (!JS_IsObject(owner)) goto out;
    now = animation_effect_phase(ctx, animation);
    prev = te_previous(ctx, slots);
    if (now == prev) goto out;
    delay = animation_effect_number(ctx, animation, "delay");
    active = animation_effect_number(ctx, animation, "activeDuration");
    istart = fmax(fmin(-delay, active), 0);   /* interval start */
    iend = fmax(fmin(animation_effect_number(ctx, animation, "endTime") - delay, active), 0);   /* interval end */
    if (now == ANIMATION_PHASE_IDLE) {
        if (prev != ANIMATION_PHASE_AFTER) {
            /* The active time Web Animations §4.5.14's cancel recorded at its moment. */
            JSValue at = JS_GetPropertyStr(ctx, slots, "cancelActiveTime");
            double cancelled = 0;

            if (JS_IsNumber(at)) JS_ToFloat64(ctx, &cancelled, at);
            JS_FreeValue(ctx, at);
            te_queue(ctx, animation, slots, owner, "transitioncancel", cancelled);
        }
    } else {
        bool fresh = prev == ANIMATION_PHASE_IDLE, waiting = fresh || prev == ANIMATION_PHASE_BEFORE;

        if (fresh) te_queue(ctx, animation, slots, owner, "transitionrun", istart);
        if (waiting && now != ANIMATION_PHASE_BEFORE) te_queue(ctx, animation, slots, owner, "transitionstart", istart);
        if (prev == ANIMATION_PHASE_AFTER) te_queue(ctx, animation, slots, owner, "transitionstart", iend);
        if (now == ANIMATION_PHASE_AFTER) te_queue(ctx, animation, slots, owner, "transitionend", iend);
        if (!waiting && now == ANIMATION_PHASE_BEFORE) te_queue(ctx, animation, slots, owner, "transitionend", istart);
    }
    JS_SetPropertyStr(ctx, slots, "transitionPrevPhase", JS_NewInt32(ctx, (int32_t)now));
out:
    JS_FreeValue(ctx, owner);
    JS_FreeValue(ctx, slots);
}
