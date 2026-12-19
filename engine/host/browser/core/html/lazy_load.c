/* HTML §2.5.7 "Lazy loading attributes"' processing half — see lazy_load.h.
 *
 * Both per-node facts are internal slots (core/dom/node.h), so a flow's write is in its delta: an element's lazy
 * load resumption steps, null when the slot is absent, and a document's lazy load intersection observer, null when
 * absent. The observer is a real IntersectionObserver (core/intersection_observer), so §3.2.10 decides at update
 * the rendering whether a deferred element intersects, and the scheduler's modelled user scroll reaches its
 * targets as it reaches a page's. */
#include <float.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/html/html_image.h"
#include "core/html/lazy_load.h"
#include "core/html/lazy_loading_attribute.h"
#include "core/intersection_observer/intersection_observer.h"
#include "core/intersection_observer/intersection_observer_entry.h"
#include "core/scripting.h"

#define LAZY_LOAD_STEPS "lazyLoadResumptionSteps"
#define LAZY_LOAD_OBSERVER "lazyLoadIntersectionObserver"

/* §2.5.7's lazy load scroll margin, implementation-defined, as Chrome 155 chooses it for an effective connection
   type of 4g: 1250px on the top and bottom edges and 625px on the left and right, applied to the viewport and to
   every scroll container. Measured in Chrome for Testing 155.0.8059.84 (headless, 1280x720, 10px `loading=lazy`
   images at 5px steps): an image whose top is at 1965 loads and one at 1970 does not; across, 1900 loads and
   1905 does not, and inside a 1000px-wide `overflow: auto` or `overflow: hidden` scroller 1620 loads and 1625
   does not. Chrome scales it with the connection (3g measured 2500px and 1250px); this user agent models no
   Network Information, and 4g is what Chrome reports on a good connection. */
#define LAZY_LOAD_SCROLL_MARGIN "1250px 625px"

bool lazy_load_will_lazy_load(const lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "the will lazy load element steps were asked of no element");
    if (scripting_disabled_for_node(lxb_dom_interface_node(el))) return false;   /* step 1 */
    return lazy_loading_attribute_is_lazy(el);                                     /* steps 2 and 3 */
}

/* Runs a record lazy_load_defer stored, which its element no longer holds. */
static void lazy_load_invoke(JSContext *ctx, JSValueConst el, JSValueConst steps)
{
    JSValue k = JS_GetPropertyUint32(ctx, steps, 0);
    int32_t kind = 0;

    DCHECK(JS_IsNumber(k), "a lazy load resumption steps record does not open with the algorithm it resumes");
    JS_ToInt32(ctx, &kind, k);
    switch ((LazyLoadResume)kind) {
    case LAZY_LOAD_RESUME_IMG:
        html_image_lazy_load_resume(ctx, el, steps);
        return;
    default:
        DFAIL("a lazy load resumption steps record names an algorithm LazyLoadResume does not list");
        return;
    }
}

/* §2.5.7's stop intersection-observing a lazy loading element for `el`. */
static void lazy_load_stop(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *doc = lxb_dom_interface_node(node_of(el)->owner_document);   /* step 1 */
    JSValue observer = node_internal_slot(doc, LAZY_LOAD_OBSERVER);

    DCHECK(JS_IsObject(observer), "a lazy loading element was unobserved by a document with no lazy load "
                                  "intersection observer — step 2 asserts the observer is not null");
    intersection_observer_unobserve(ctx, observer, el);                         /* step 3 */
    JS_FreeValue(ctx, observer);
}

/* The lazy load intersection observer's callback, given entries and observer. The entries are the Array §3.2.5
   step 3.2 cloned, so reading its indices runs nothing the page wrote. No element this user agent builds has
   poster lazy load resumption steps (no `video`), so posterResumptionSteps stays null. */
static JSValue lazy_load_observed(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv)
{
    JSValue len;
    uint32_t n = 0, i;

    (void)this_val;
    DCHECK(argc >= 1 && JS_IsArray(argv[0]), "the lazy load intersection observer was called without §3.2.5's "
                                             "entries");
    len = JS_GetPropertyStr(ctx, argv[0], "length");
    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++) {
        JSValue entry = JS_GetPropertyUint32(ctx, argv[0], i);
        JSValue target = intersection_observer_entry_target(ctx, entry);
        JSValue steps = JS_UNINITIALIZED;

        if (intersection_observer_entry_is_intersecting(ctx, entry))     /* "If entry.isIntersecting is true" */
            steps = node_internal_slot(node_of(target), LAZY_LOAD_STEPS);
        JS_FreeValue(ctx, entry);
        if (JS_IsUninitialized(steps)) {                                 /* "then continue" */
            JS_FreeValue(ctx, target);
            continue;
        }
        lazy_load_stop(ctx, target);
        node_internal_slot_clear(ctx, node_of(target), LAZY_LOAD_STEPS);
        lazy_load_invoke(ctx, target, steps);
        JS_FreeValue(ctx, steps);
        JS_FreeValue(ctx, target);
    }
    return JS_UNDEFINED;
}

void lazy_load_defer(JSContext *ctx, JSValueConst el, JSValue steps)
{
    lxb_dom_node_t *n = node_of(el), *doc;
    JSContext *dctx;
    JSValue observer;

    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && JS_IsArray(steps),
           "lazy load resumption steps were set on something that is not an element, or are not a record");
    node_internal_slot_set(ctx, n, LAZY_LOAD_STEPS, steps);
    JS_FreeValue(ctx, steps);
    /* Start intersection-observing a lazy loading element: the observer is the node document's, in its realm. */
    doc = lxb_dom_interface_node(n->owner_document);                              /* step 1 */
    dctx = document_realm_of(doc);
    observer = node_internal_slot(doc, LAZY_LOAD_OBSERVER);
    if (JS_IsUninitialized(observer)) {                                           /* step 2 */
        /* The smallest positive float32 threshold is Chrome's, so an element whose box only touches the
           dilated viewport is not intersecting (intersection_observer.c's threshold-gated isIntersecting). */
        JSValue cb = JS_NewCFunction(dctx, lazy_load_observed, "", 2);

        CHECK(!JS_IsException(cb), "OOM creating the lazy load intersection observer's callback");
        observer = intersection_observer_new(dctx, cb, "0px", LAZY_LOAD_SCROLL_MARGIN, (double)FLT_MIN);
        JS_FreeValue(dctx, cb);
        node_internal_slot_set(dctx, doc, LAZY_LOAD_OBSERVER, observer);
    }
    intersection_observer_observe(dctx, observer, el);                            /* step 3 */
    JS_FreeValue(dctx, observer);
}

void lazy_load_resume(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);
    JSValue steps = node_internal_slot(n, LAZY_LOAD_STEPS);

    if (JS_IsUninitialized(steps)) return;
    node_internal_slot_clear(ctx, n, LAZY_LOAD_STEPS);
    lazy_load_invoke(ctx, el, steps);
    JS_FreeValue(ctx, steps);
}
