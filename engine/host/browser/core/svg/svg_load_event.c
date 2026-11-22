/* The `load` event an `svg` element is sent.
 *
 * SVG 2 §15.2 "Supported events" dispatches `load` "only to structurally external elements and to the Window".
 * Chrome for Testing 155.0.8059.84 also sends it in two cases, measured (scratchpad svg1-probe/, svg2-probe/):
 *  - an outermost `svg` (parent not an SVG element, or a `foreignObject`) connected when the document finishes
 *    loading, after readiness is "complete" and before the window's `load`, in tree order, shadow trees too;
 *  - a nested `svg` an HTML fragment parser pops, in pop order, before the fragment is placed or returned,
 *    connected or not, trusted, not bubbling, not cancelable; only where it has a `load` listener or an
 *    ancestor element a capture one, and never where the parse's node document has no browsing context or
 *    setHTML, or setHTMLUnsafe given a second argument, parsed.
 * Named residual. Not covered: a nested `svg` a document parse pops (a document's own markup, a
 * document.write), which Chrome sends at the pop. Next diff builds: the parser suspension core/html/html_parse.h
 * owes, stopping a document parse at the pop. Absence shows as: a page's own `<svg><svg onload>` markup runs
 * its handler in Chrome and not here. */
#include <stddef.h>
#include <stdlib.h>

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

struct SvgLoadWalk {
    JSContext *ctx;
    lxb_dom_node_t *doc, *next;   /* the next node to read, NULL once every node is read */
};

SvgLoadWalk *svg_load_walk_new(JSContext *ctx, lxb_dom_node_t *doc)
{
    SvgLoadWalk *w;

    DCHECK(doc != NULL && doc->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "the svg elements' document-load event was asked of something that is not a Document");
    w = malloc(sizeof *w);
    CHECK(w != NULL, "OOM opening the walk for the svg elements' document-load event");
    w->ctx = ctx;
    w->doc = w->next = doc;
    return w;
}

/* Named residual. Not covered: Chrome holds an `svg`'s `load`, outermost or nested, until the resources its subtree is
   loading have loaded. Next diff builds: the svg's load-delay set over its `image` and `script` descendants.
   Absence shows as: an `svg` holding a slow `image` whose `load` arrives before the image's own. */
bool svg_load_walk_step(SvgLoadWalk *w, uint64_t nodes)
{
    uint64_t read = 0;

    DCHECK(w != NULL && w->next != NULL && nodes >= 1,
           "the svg elements' document-load walk was stepped after its end or for no node");
    for (; read < nodes && w->next; read++) {
        lxb_dom_node_t *n = w->next;

        w->next = shadow_root_next_in_shadow_including(w->ctx, n, w->doc);
        if (!svg_load_is_outermost_svg(n))
            continue;
        JSValue el = node_wrap(w->ctx, n);
        CHECK(!JS_IsException(el), "an outermost svg element could not be wrapped for its load event");
        event_target_fire(w->ctx, el, event_new(w->ctx, "load", /*bubbles*/ false, /*cancelable*/ false),
                          JS_UNDEFINED, TASK_SOURCE_DOM_MANIPULATION);
        JS_FreeValue(w->ctx, el);
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, read);
    return w->next != NULL;
}

void svg_load_walk_free(SvgLoadWalk *w) { free(w); }

static bool svg_load_is_nested_svg(const lxb_dom_node_t *n)
{
    return n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_SVG && n->local_name == LXB_TAG_SVG &&
           !svg_load_is_outermost_svg(n);
}

/* Whether Chrome dispatches the parse-end `load` at `el`: a `load` listener on it, or a capture one on an
   ancestor element, crossing a shadow root to its host. */
static bool svg_load_has_listener(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);

    if (event_target_has_listener_for(ctx, el, "load", /*capture_only*/ false))
        return true;
    for (n = n->parent; n != NULL; n = n->parent) {
        bool any;
        JSValue w;

        if (shadow_root_is(n))
            n = lxb_dom_interface_node(shadow_root_host(n));
        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT)
            continue;
        w = node_wrap(ctx, n);
        CHECK(!JS_IsException(w), "an svg element's ancestor could not be wrapped to read its listeners");
        any = event_target_has_listener_for(ctx, w, "load", /*capture_only*/ true);
        JS_FreeValue(ctx, w);
        if (any)
            return true;
    }
    return false;
}

static void svg_parse_popped(lxb_html_tree_t *tree, lxb_dom_node_t *node, void *vp)
{
    SvgPopObserver *obs = vp;
    SvgParseLoads *s = obs->loads;

    (void)tree;
    if (!svg_load_is_nested_svg(node))
        return;
    if (s->n_popped == s->cap_popped) {
        uint32_t cap = s->cap_popped ? s->cap_popped * 2 : 4;
        lxb_dom_node_t **p = js_realloc(obs->ctx, s->popped, cap * sizeof *p);

        CHECK(p != NULL, "the record of the svg elements a parse popped could not grow");
        s->popped = p;
        s->cap_popped = cap;
    }
    s->popped[s->n_popped++] = node;
}

void svg_parse_loads_init(SvgParseLoads *s)
{
    int i;

    s->popped = NULL;
    s->n_popped = s->cap_popped = s->next = 0;
    s->phase = 0;
    s->els = JS_UNDEFINED;
    s->ev = JS_UNDEFINED;
    STEP_CB_FOREACH(s->cb, i) s->cb[i] = JS_UNDEFINED;
}

void svg_parse_loads_visit(JSContext *ctx, SvgParseLoads *s, JSStepVisit *v)
{
    int i;

    v->buf(ctx, (void **)&s->popped, s->cap_popped * sizeof *s->popped);
    v->val(ctx, &s->els);
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, i) v->val(ctx, &s->cb[i]);
}

void svg_parse_loads_observe(lxb_html_tree_t *tree, SvgPopObserver *obs, JSContext *ctx, SvgParseLoads *s)
{
    DCHECK(JS_IsUndefined(s->els), "a parse began recording its svg pops after it had placed them");
    obs->ctx = ctx;
    obs->loads = s;
    s->n_popped = 0;
    tree->popped = svg_parse_popped;
    tree->popped_ctx = obs;
}

/* The pointers are compared and never read: a popped node the walk does not reach went into a template's
   contents, which the shadow-including walk does not enter. */
void svg_parse_loads_placed(JSContext *ctx, SvgParseLoads *s, lxb_dom_node_t *fragment, bool live)
{
    uint64_t read = 0;
    uint32_t i, k = 0;

    DCHECK(JS_IsUndefined(s->els), "a parse placed its svg pops twice");
    s->els = JS_NewArray(ctx);
    CHECK(!JS_IsException(s->els), "the svg elements a parse popped could not be listed");
    for (i = 0; live && i < s->n_popped; i++) {
        for (lxb_dom_node_t *n = fragment; n; n = shadow_root_next_in_shadow_including(ctx, n, fragment)) {
            read++;
            if (n != s->popped[i])
                continue;
            JSValue el = node_wrap(ctx, n);
            CHECK(!JS_IsException(el), "a popped svg element could not be wrapped for its load event");
            CHECK(JS_SetPropertyUint32(ctx, s->els, k++, el) >= 0, "a popped svg element could not be listed");
            break;
        }
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, read);
    js_free(ctx, s->popped);
    s->popped = NULL;
    s->n_popped = s->cap_popped = 0;
}

int svg_parse_loads_step(JSContext *ctx, SvgParseLoads *s, JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValue el;
    int64_t len = 0;
    int r;

    DCHECK(JS_IsArray(s->els), "a parse sent its svg loads before it placed them");
    CHECK(JS_GetLength(ctx, s->els, &len) == 0, "the list of a parse's popped svg elements has no length");
    if (s->phase == 0) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        for (;;) {
            if (s->next >= (uint32_t)len)
                return 0;
            el = JS_GetPropertyUint32(ctx, s->els, s->next);
            if (svg_load_has_listener(ctx, el))
                break;
            JS_FreeValue(ctx, el);
            s->next++;
        }
        JS_FreeValue(ctx, el);
        DCHECK(JS_IsUndefined(s->ev), "a parse began an svg's load with another one's event in flight");
        s->ev = event_new(ctx, "load", /*bubbles*/ false, /*cancelable*/ false);
        if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return -1; }
    }
    el = JS_GetPropertyUint32(ctx, s->els, s->next);
    r = event_target_fire_run(ctx, &s->phase, STEP_CB(s->cb), el, s->ev, JS_UNDEFINED, in, NULL, out_cb, out_argc);
    JS_FreeValue(ctx, el);
    if (r != 0)
        return r;
    JS_FreeValue(ctx, s->ev);
    s->ev = JS_UNDEFINED;
    s->next++;
    return JS_STEP_YIELD;
}
