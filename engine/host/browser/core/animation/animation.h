/* Web Animations Level 1 §4.5 "Animations" and §6.4 "The Animation interface".
 *
 * An animation's §4.5 state lives in internal slots on a null-prototype object, so every write is the running
 * flow's own and a fork's sibling never sees it.
 *
 * A pending play or pause task runs "as soon as animation is ready" (§4.5.6): the user agent has rendered the
 * associated effect's first frame and the timeline is active. That is the next update animations and send events
 * for the timeline's Document (core/animation/document_animations.h), whose `now` is the ready time.
 *
 * The associated effect is held as a record: its timing (§4.6's start delay, iteration duration, iteration count, end
 * delay, fill mode and direction), which §4.5's algorithms and §4.6.7's relevance read, and its keyframes and composite
 * operation, which core/animation/effect_stack.h reads.
 * core/animation/keyframe_effect.h gives a page its object. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_ANIMATION_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_ANIMATION_H

#include <stdbool.h>

#include "quickjs.h"

void animation_init(JSContext *ctx);
/* The Window half: the Animation interface object. */
void animation_install(JSContext *ctx, JSValueConst global);
void animation_free(JSRuntime *rt);

/* Does `v` implement Animation (CSSAnimation included)? */
bool animation_is(JSContext *ctx, JSValueConst v);
/* Animation.prototype of this realm, for an interface inheriting it. OWNED. */
JSValue animation_proto(JSContext *ctx);

/* A new animation with prototype `proto` (borrowed; Animation.prototype or an inheriting interface's): §6.4's
   constructor steps over `timeline` (null for none) and an associated effect given by its timing record `effect`
   (null for none). Not appended to the global animation list when `listed` is false (CSS Animations Level 2 §2.2
   keeps an animation with an owning element off it). OWNED. */
JSValue animation_create(JSContext *ctx, JSValueConst proto, JSValueConst timeline, JSValueConst effect, bool listed);
/* §6.8's animate() over the effect record `effect` (core/animation/keyframe_effect.h): a new Animation on `timeline` (undefined for
   the default one) with `id` (undefined for none), played. An exception where playing throws. OWNED. */
JSValue animation_start(JSContext *ctx, JSValueConst effect, JSValueConst timeline, JSValueConst id);
/* The associated effect's timing, keyframes or target changed: §4.5.12's update an animation's finished state. */
void animation_effect_changed(JSContext *ctx, JSValueConst animation);
/* §4.4.3's current time. OWNED. */
JSValue animation_current_time(JSContext *ctx, JSValueConst animation);
/* "activeDuration" or "endTime" of an effect record with or without an animation. */
double animation_effect_record_number(JSContext *ctx, JSValueConst effect, const char *name);
/* §5.5.2's steps for one animation another replaced: its replace state is `removed`, and a `remove` event is queued. */
void animation_remove_replaced(JSContext *ctx, JSValueConst animation);
/* The animation's internal slots, for a component layering an interface over Animation. OWNED. */
JSValue animation_slots(JSContext *ctx, JSValueConst animation);

/* §4.5.8 play an animation (auto-rewind), §4.5.9 pause an animation and §4.5.14 cancel an animation, for a
   caller other than the page. Play and pause answer false with a DOMException pending where the procedure
   throws. */
bool animation_play(JSContext *ctx, JSValueConst animation, bool auto_rewind);
bool animation_pause(JSContext *ctx, JSValueConst animation);
void animation_cancel(JSContext *ctx, JSValueConst animation);
/* §4.5.17's play state, as AnimationPlayState's string. */
const char *animation_play_state(JSContext *ctx, JSValueConst animation);

/* §4.4 steps 1 and 3's finish notifications: between hold(record) and hold(JS_UNDEFINED), the microtask
   §4.5.12 step 5 queues is held on `record` instead, and run_held runs those as step 3's checkpoint does. */
void animation_hold_finish_notifications(JSValueConst record);
void animation_run_held_finish_notifications(JSContext *ctx, JSValueConst record);

/* §4.4 step 1 for one animation associated with a timeline just updated: run its pending task if it is now ready,
   then update its finished state. */
void animation_frame_service(JSContext *ctx, JSValueConst animation);
/* Does this animation owe its Document another update animations and send events: a pending task, or a running
   playback whose end the timeline has not reached? */
bool animation_needs_frame(JSContext *ctx, JSValueConst animation);
/* Whether `animation` runs without end and owes no frame: nobody sees one, and nothing hears of one. */
bool animation_skips_frames(JSContext *ctx, JSValueConst animation);
/* Does it owe that frame, and has its effect keyframes, so that the frame shows another style? */
bool animation_moves_style(JSContext *ctx, JSValueConst animation);
/* Records what the effect of `animation`, one with keyframes, gives at its time now. True where that is not what the last
   record says, so the element shows something else: false through a delay, a plateau between two keyframes, a step of an
   easing and a fill. */
bool animation_sample(JSContext *ctx, JSValueConst animation);
/* The values `animation`'s effect gives its target were written, and a frame is owed that shows them where `shown`. */
void animation_effect_written(JSContext *ctx, JSValueConst animation, bool shown);
/* Can an update animations and send events that services this animation run the page's code: a listener on it, a
   reaction on a promise it would settle, or CSS animation events on its owning element's path? */
bool animation_runs_page_code(JSContext *ctx, JSValueConst animation);
/* §5.5.2's replaceable. */
bool animation_replaceable(JSContext *ctx, JSValueConst animation);
/* §4.6.7: is this animation relevant (associated effect current or in effect, replace state not removed)? */
bool animation_relevant(JSContext *ctx, JSValueConst animation);
/* §4.6.6's phase of the associated effect, idle where its local time is unresolved (which CSS Animations Level 2
   §5.1 calls the idle phase). Asserts the animation has an associated effect. */
typedef enum { ANIMATION_PHASE_IDLE = 0, ANIMATION_PHASE_BEFORE, ANIMATION_PHASE_ACTIVE, ANIMATION_PHASE_AFTER }
    AnimationPhase;
AnimationPhase animation_effect_phase(JSContext *ctx, JSValueConst animation);
/* §4.7.2's active time, in milliseconds, with the effect's own fill mode or with `both`; false where unresolved. */
bool animation_active_time(JSContext *ctx, JSValueConst animation, bool fill_both, double *out);
/* §4.7.5's current iteration index; false where unresolved. */
bool animation_current_iteration(JSContext *ctx, JSValueConst animation, double *out);
/* §4.7.7's transformed progress of the associated effect, through its timing's `direction` and `easing` (a
   computed <easing-function>); false where unresolved. */
bool animation_transformed_progress(JSContext *ctx, JSValueConst animation, double *out);
/* A number of the associated effect's timing: "delay", "duration", "iterations", "iterationStart", or
   "activeDuration" (§4.6.5.2) and "endTime" (§4.6.5.3). */
double animation_effect_number(JSContext *ctx, JSValueConst animation, const char *name);

/* §5.4.2's composite order of the animations of two effects: negative when `a` sorts first, zero when equal. */
int animation_composite_order(JSContext *ctx, JSValueConst a, JSValueConst b);

#endif
