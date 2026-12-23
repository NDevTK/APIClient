/* css-contain-2 §4 "Suppressing An Element's Contents Entirely: the content-visibility property": which elements skip their
 * contents, and css-sizing-4 §5.1.1 "Last Remembered Size". Blink's core/display_lock.
 *
 * An element with `content-visibility: hidden` skips its contents, and one with `auto` does while it is not relevant to the
 * user, both where size containment can apply. Skipping is a fact of the element that layout reads (core/layout/containment.h
 * turns containment on by it); what is in the contents is laid out when a page measures it, and is not painted, hit, focused by
 * a `hidden` one, animated or observed. Paint, hit testing and each other reader ask here.
 *
 * What is kept is per flow, on internal slots (core/dom/node.h): an `auto` element's proximity to the viewport and its flag, a
 * remembered size, and each Document's list of the elements that have either, which the style change event's walk makes. */
#ifndef ENGINE_HOST_BROWSER_CORE_DISPLAY_LOCK_DISPLAY_LOCK_H
#define ENGINE_HOST_BROWSER_CORE_DISPLAY_LOCK_DISPLAY_LOCK_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "quickjs.h"
#include "quickjs-step.h"

struct LayoutJob;

/* Named residual. Not covered: a frame whose container skips its contents or is in some that are goes on rendering, and an element
   in the top layer that `content-visibility: hidden` skips has a box, which §4.5, 7 and 11 take from them. Next diff builds: the one
   as a document update the rendering step 3 removes, the other as no box in core/dom/element_view.h's test. Absence shows as: the
   animation frame callbacks of such a frame, and a height for such a modal dialog. */
/* Named residual. Not covered: a script that asks the style of a skipped element starts no transition or animation of it, where
   Chrome 159.0.8154.112 has it start then. Next diff builds: the style change event's walk down to the element asked about. Absence
   shows as: getAnimations() of an element in skipped contents empty after its getComputedStyle(). */

void display_lock_init(JSContext *ctx);
void display_lock_install(JSContext *ctx, JSValueConst global);
void display_lock_free(JSRuntime *rt);

/* Whether `el` has a `content-visibility` that applies, by its computed value: §4's layout, style and paint containment. */
bool display_lock_contains(lxb_dom_element_t *el);
/* Whether `el` skips its contents. */
bool display_lock_skips(lxb_dom_element_t *el);
/* The nearest element whose contents `n` is in that skips them, or NULL; of `content-visibility: hidden` ones alone where
   `hidden`. */
lxb_dom_element_t *display_lock_over(const lxb_dom_node_t *n, bool hidden);

/* css-sizing-4 §5.1: `el`'s explicit intrinsic inner size on one physical axis, `*out`; false where it has none. Its computed
   values are asked on the held record; the caller has found size containment on the axis. */
bool display_lock_intrinsic_size(lxb_dom_element_t *el, bool vertical, CssPx *out);

/* The style change event reached `el`, a rendered element whose style is current: it enters its Document's list where it has
   something to keep, and `contentvisibilityautostatechange` is queued where it began or ended to skip. */
void display_lock_styled(lxb_dom_element_t *el);

/* `n`, or what is in it, is about to be focused or placed in the top layer, which makes the `auto` elements it is in relevant
   to the user at once, as in Chrome 159.0.8154.112. */
void display_lock_reveal(lxb_dom_node_t *n);

/* §4's "update content relevancy for a document", which update the rendering step 16.2 runs. `apply` is its updateNonInitial
   part: each flag becomes what the last frame found. `run` is the rest, on the current layout: each element's proximity is
   determined and an initial determination takes effect, `*changed` where one did; a remembered size is recorded or dropped.
   It is a stage of the machine `hdr`, resting on the job the walk owns: 0 when done, or a step code. */
void display_lock_relevancy_apply(JSContext *docctx);
typedef struct {
    struct LayoutJob *job;   /* owned; NULL while no walk is under way */
    uint32_t          at;    /* the position in the Document's list */
} DisplayLockWalk;
void display_lock_walk_visit(JSContext *ctx, DisplayLockWalk *w, JSStepVisit *v);
int  display_lock_relevancy_run(JSContext *docctx, JSStepHdr *hdr, DisplayLockWalk *w, bool *changed);
/* Whether a frame of `docctx`'s Document may queue the event: it lists an element. */
bool display_lock_any(JSContext *docctx);
/* Whether a next frame of `docctx`'s Document has a flag to change, for step 4's "no visible effect". */
bool display_lock_pending(JSContext *docctx);

#endif
