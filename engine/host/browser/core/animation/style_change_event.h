/* The style change event's walk: the elements whose CSS animations core/animation/css_animations.h and CSS
 * transitions core/animation/css_transitions.h update when their style is resolved, and whose images
 * core/css/style_image.h fetches then, as a resting step that a step machine owns.
 *
 * The walk holds a layout job of its own and updates elements under a resting drive, charged as a DOM walk; it
 * rests where the drive's allowance is spent or an element's author match parks, and forks the owning machine
 * where a selector cannot be decided. It is a re-derivable cache: a fork sheds it, and the copy walks again,
 * which updates nothing a second time because the update is a function of the computed values. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_STYLE_CHANGE_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_STYLE_CHANGE_EVENT_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"

typedef struct StyleChangeWalk StyleChangeWalk;

/* The JSStepVisit cache destructor a holder declares the walk through. */
void style_change_walk_destroy(JSContext *ctx, void *walk);

/* The style change event over the Document of `docctx` (CSS Transitions Level 1 §3) when a cascade input was
   written since its last one, for the machine `hdr`, whose cache `*walk` holds the walk across its rests: 0 once
   the Document's style is current, otherwise the step code the machine returns (a rest, or a fork's). Level 1 §3
   forbids using a computed value "without updating the computed value" for "all properties and elements" at
   once, so a reader of one runs it first: in Chrome 155 a getComputedStyle value read, offsetWidth,
   getBoundingClientRect() and getAnimations() each start a transition written before them, on any element.
   Named residual. Not covered: Range's client rects (core/dom/range.c), elementFromPoint
   (core/dom/document_view.c), MouseEvent's offsetX and offsetY (core/events/mouse_event.c) and the Element scroll
   methods and scrollIntoView (core/dom/element_view.c) read layout without it. Next diff: each of their machines
   runs it before its job's first read, as offsetWidth's does. Its absence shows as an element made, measured
   through a Range, then given a transition and a new value, holding no CSSTransition. */
/* Named residual. Not covered: a query container whose size an animation or a transition moves is no write that makes an event due,
   so what its `@container` rules then change starts no transition. Next diff: a container's extent compared after each layout,
   and its descendants reached where it moved. Its absence shows as an element with `transition: color`, whose colour a container
   query sets, changing at once as its container's width transitions. */
/* An event visits the elements the writes since the last one reached, where each says so (core/css/style_write_log.h).
   Named residual. Not covered: every write but that of an element's state that reaches ink alone, after which the Document is
   stale as a whole and the event takes each element's before-change style. Next diff: the same of an attribute, `class` and
   `style` first, by the selectors that name it, and of a write that reaches layout. Its absence shows as an
   event's work growing with the Document's elements, not the written ones: a write and an offsetWidth read in a
   loop charge a whole walk per iteration. */
int style_change_event_run(JSContext *ctx, JSStepHdr *hdr, StyleChangeWalk **walk, JSContext *docctx);
/* The same for a frame no one is shown (core/rendering/rendering.h), where laying the text out in a paint is what would
   start its font loads: the walk starts them, and runs for a pending visual update too, since written text is no cascade
   input. */
int style_change_event_run_frame(JSContext *ctx, JSStepHdr *hdr, StyleChangeWalk **walk, JSContext *docctx);
/* The same where the text's font loads start whoever is shown the document: at the end of its parse, as Chrome updates its
   style there before the last delay of the `load` event is counted. */
int style_change_event_run_loading(JSContext *ctx, JSStepHdr *hdr, StyleChangeWalk **walk, JSContext *docctx);
/* The same over the Document `node` belongs to, whose realm must exist. */
int style_change_event_run_for(JSContext *ctx, JSStepHdr *hdr, StyleChangeWalk **walk, lxb_dom_node_t *node);

/* The process's census of the walks: the elements they updated, and the rests they took. */
unsigned long long style_change_walk_elements_life(void);
unsigned long long style_change_walk_rests_life(void);

#endif
