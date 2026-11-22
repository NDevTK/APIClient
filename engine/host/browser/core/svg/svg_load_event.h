/* The `load` event an `svg` element is sent. See svg_load_event.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_SVG_SVG_LOAD_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_SVG_SVG_LOAD_EVENT_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include <lexbor/html/tree.h>

#include "quickjs.h"
#include "core/events/event_target.h"

/* Whether `n` is an `svg` element that Chrome treats as outermost: an SVG `svg` whose parent is not an SVG
   element, or is a `foreignObject`. */
bool svg_load_is_outermost_svg(const lxb_dom_node_t *n);

/* SVG 2 §15.2 "Supported events"' `load` on `svg` elements, "only dispatched when all resources in the document
   have been completely loaded": a walk of `doc`'s shadow-including tree that queues `load` at every outermost `svg`
   element, in tree order. The caller is the load task of HTML §13.2.7 "The end", before it fires `load` at the
   window. A step reads `nodes` nodes, charged as THREAD_WORK_DOM_WALK, and answers whether nodes are left; the
   walk holds a pointer to the next node, so its caller steps it again before the flow runs anything else. */
typedef struct SvgLoadWalk SvgLoadWalk;
SvgLoadWalk *svg_load_walk_new(JSContext *ctx, lxb_dom_node_t *doc);
bool svg_load_walk_step(SvgLoadWalk *w, uint64_t nodes);
void svg_load_walk_free(SvgLoadWalk *w);

/* The `load` Chrome sends a nested `svg` (one svg_load_is_outermost_svg refuses) that an HTML fragment parse
   popped off its stack of open elements. `popped` is the raw pop record while the parse's tree is private
   (js_malloc'd, named by svg_parse_loads_visit); svg_parse_loads_placed turns it into `els`, the wrappers of the
   ones to be sent, after which svg_parse_loads_step sends them one at a time. All-zero is the inert state. */
typedef struct {
    lxb_dom_node_t **popped;
    uint32_t n_popped, cap_popped;
    uint32_t next;     /* the next index of `els` to send */
    uint8_t phase;     /* the dispatch request's own phase, held across the suspension */
    JSValue els;       /* an Array of svg element wrappers in pop order (owned), or JS_UNDEFINED */
    JSValue ev;        /* the event in flight (owned), or JS_UNDEFINED */
    EventFireCb cb;
} SvgParseLoads;

/* The observer a parse hangs on its tree builder (lxb_html_tree_t's `popped`), whose context is this record.
   It holds the JSContext the record's buffer is allocated in, so it lives as long as the parser does. */
typedef struct {
    JSContext *ctx;
    SvgParseLoads *loads;
} SvgPopObserver;

void svg_parse_loads_init(SvgParseLoads *s);
void svg_parse_loads_visit(JSContext *ctx, SvgParseLoads *s, JSStepVisit *v);
/* Hangs `obs` on `tree` and empties the pop record: a parse that is fed again from its first byte (a fork's
   copy re-derives its parser) records its pops again. */
void svg_parse_loads_observe(lxb_html_tree_t *tree, SvgPopObserver *obs, JSContext *ctx, SvgParseLoads *s);
/* The parse's tree has been placed under `fragment`: keeps, in pop order, the popped svgs that are still in
   `fragment`'s shadow-including tree, and only when `live` (the parse's node document has a browsing context),
   and frees the raw record. */
void svg_parse_loads_placed(JSContext *ctx, SvgParseLoads *s, lxb_dom_node_t *fragment, bool live);
/* Sends the next `load`. Returns JS_STEP_CALL (return it), JS_STEP_YIELD with more to send, 0 when every one
   has been sent, or -1 having thrown. `in` is the answer the last request delivered, and is consumed. */
int svg_parse_loads_step(JSContext *ctx, SvgParseLoads *s, JSValue in, JSValue **out_cb, int *out_argc);

#endif
