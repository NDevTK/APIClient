/* A Document's animation state and Web Animations Level 1 §4.4 "Animation Frames"'s update animations and send
 * events, which HTML §8.1.7.3 "update the rendering" step 11 runs for each document.
 *
 * The record is per realm (a realm is one Document here, document.open() included, which §4.3.1.1 says keeps its
 * default document timeline) and is built at realm install, so it is baseline and every flow's writes to it are
 * that flow's own delta. It holds the `now` timestamp the procedure was last given, the document's timelines in
 * creation order, the pending animation event queue, and the copy step 4 takes for steps 6-7 to dispatch. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_DOCUMENT_ANIMATIONS_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_DOCUMENT_ANIMATIONS_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"

void document_animations_init(JSContext *ctx);
void document_animations_free(JSRuntime *rt);

/* This realm's record. OWNED. */
JSValue document_animations_record(JSContext *ctx);
/* The `now` of the record's timelines, as a time value: null before update animations and send events first ran. As Blink's
   AnimationClock does, a task that asks for it outside a frame moves it to the last frame there would have been, and one task
   sees one time. OWNED. */
JSValue document_animations_now(JSContext *ctx, JSValueConst record);
/* Associate a document timeline with the record's Document (§4.3 "A timeline can be associated with a document"). */
void document_animations_add_timeline(JSContext *ctx, JSValueConst record, JSValueConst timeline);
/* Append `ev` (consumed) to the record's pending animation event queue with its target, its scheduled event time
   and the animation it is about, whose composite order §4.4 step 5 sorts by (the target, for a CSS animation
   event, is the owning element). */
void document_animations_append_event(JSContext *ctx, JSValueConst record, JSValue ev, JSValueConst target,
                                      JSValueConst scheduled, JSValueConst animation);

/* Web Animations §4.5's global animation list, appended to: the position (from 1) the appended animation holds. The
   list's order is all §5.4.2 reads of it, so a per-realm count in creation order is the list. */
uint32_t document_animations_list_append(JSContext *ctx);

/* Every animation associated with one of this realm's Document's timelines, timeline by timeline. OWNED. */
JSValue document_animations_all(JSContext *ctx);

/* Has a cascade input of the running flow been written since this Document's last whole style change event, so
   that update the rendering step 16.2.1's recalculation has CSS animations to update? True before the first. */
bool document_animations_style_stale(JSContext *docctx);
/* The generation that event ran at; false before the first, or with no flow running. */
bool document_animations_style_generation(JSContext *docctx, uint64_t *gen);
/* The whole style change event over this Document has run at the running flow's cascade input generation. */
void document_animations_style_resolved(JSContext *docctx);

/* HTML §8.1.7.3 step 4's "no visible effect" term for this document: an animation of it owes a pending task,
   a finish its timeline has not reached, or an event the queue holds. */
bool document_animations_pending(JSContext *docctx);
/* Whether an animation of this document goes on without its frames (animation_skips_frames). */
bool document_animations_skip_frames(JSContext *docctx);
/* Can this document's update animations and send events run the page's code: an event its queue holds with a
   listener on its path (an element target's path is not inspected), or an animation of it that can
   (animation_runs_page_code)? */
bool document_animations_run_page_code(JSContext *docctx);

/* §4.4 steps 1-5 for the Document of `docctx` at `now` (borrowed): update every timeline and the animations
   associated with them, remove replaced animations, the microtask checkpoint, and the copy, clear and stable sort
   of the pending animation event queue. Raises the document's visual update where an effect's value moved
   (animation_sample), and nowhere else, so a frame in which none did leaves the last one standing. Answers how many events steps 6-7 dispatch. */
uint32_t document_animations_update(JSContext *docctx, JSValueConst now);
/* Step 7's `i`th event and its target, both OWNED. */
void document_animations_event_at(JSContext *docctx, uint32_t i, JSValue *target, JSValue *ev);
/* Step 7 is done: the copy is released. */
void document_animations_dispatch_end(JSContext *docctx);

#endif
