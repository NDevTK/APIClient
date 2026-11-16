/* The `load` event an `svg` element is sent.
 *
 * SVG 2 §15.2 "Supported events" dispatches `load` "only to structurally external elements and to the Window",
 * and adds that "the load event on 'svg' elements is only dispatched when all resources in the document have been
 * completely loaded". Measured in Chrome for Testing 155.0.8059.84, an outermost `svg` (one whose parent is not an
 * SVG element, or is a `foreignObject`) that is connected when the document finishes loading gets `load` after
 * readiness is "complete" and before the window's `load`, in tree order and in shadow trees too; one inserted after
 * the window's `load`, or removed before it, gets none. This file builds that half.
 * Named residual. Not covered: the other half Chrome sends, `load` at a nested `svg` (one whose parent is an SVG
 * element other than `foreignObject`) when the HTML parser pops it, synchronously, in pop order, during a
 * fragment parse too and before the fragment is placed; a document without a browsing context sends none. Next
 * diff builds: the tree builder's pop of a nested svg recorded, and the fragment parser dispatching those loads
 * at a stage before placement. Absence shows as: `<svg><svg onload>` written by innerHTML runs its handler in
 * Chrome and not here. */
#include <stddef.h>

#include "check.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/svg/svg_load_event.h"
#include "core/timing/task_source.h"
#include "core/timing/thread_work.h"

bool svg_load_is_outermost_svg(const lxb_dom_node_t *n)
{
    const lxb_dom_node_t *p;

    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != LXB_NS_SVG || n->local_name != LXB_TAG_SVG)
        return false;
    p = n->parent;
    if (p == NULL || p->type != LXB_DOM_NODE_TYPE_ELEMENT || p->ns != LXB_NS_SVG)
        return true;
    return p->local_name == LXB_TAG_FOREIGNOBJECT;
}

/* Named residual. Not covered: Chrome holds an outermost `svg`'s `load` until the resources its subtree is
   loading have loaded. Next diff builds: the svg's load-delay set over its `image` and `script` descendants.
   Absence shows as: an `svg` holding a slow `image` whose `load` arrives before the image's own. */
void svg_load_document_loaded(JSContext *ctx, lxb_dom_node_t *doc)
{
    uint64_t read = 0;

    DCHECK(doc != NULL && doc->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "the svg elements' document-load event was asked of something that is not a Document");
    for (lxb_dom_node_t *n = doc; n; n = shadow_root_next_in_shadow_including(ctx, n, doc)) {
        read++;
        if (!svg_load_is_outermost_svg(n))
            continue;
        JSValue el = node_wrap(ctx, n);
        CHECK(!JS_IsException(el), "an outermost svg element could not be wrapped for its load event");
        event_target_fire(ctx, el, event_new(ctx, "load", /*bubbles*/ false, /*cancelable*/ false), JS_UNDEFINED,
                          TASK_SOURCE_DOM_MANIPULATION);
        JS_FreeValue(ctx, el);
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, read);
}
