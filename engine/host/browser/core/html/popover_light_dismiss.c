/* HTML §6.12.2 "Popover light dismiss": a press and a release outside every auto and hint popover, or both inside one,
   hide the popovers above it. The pressed popover is an internal slot of the Document, so each flow has its own. */
#include "check.h"
#include "core/html/popover_light_dismiss.h"

#include "core/dom/document.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/html/button_command.h"
#include "core/html/popover.h"

static const char PRESSED_SLOT[] = "popover pointerdown target";

/* Whether `n` is an auto or hint popover that is showing. */
static bool open_auto_or_hint(JSContext *ctx, lxb_dom_node_t *n)
{
    JSValue w;
    bool open;

    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || !popover_open_matches(n)) return false;
    w = node_wrap(ctx, n);
    open = popover_stack_position(ctx, w) > 0;
    JS_FreeValue(ctx, w);
    return open;
}

/* "Find the topmost clicked popover". Owned, or JS_NULL. */
static JSValue topmost_clicked(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *n, *clicked = NULL, *invoked = NULL, *t;
    JSValue a, b;

    for (n = node_of(target); n; n = flat_tree_parent(n)) {
        if (!clicked && open_auto_or_hint(ctx, n)) clicked = n;
        if (!invoked && (t = popover_target_of(ctx, n)) != NULL && open_auto_or_hint(ctx, t)) invoked = t;
        if (clicked && invoked) break;
    }
    a = clicked ? node_wrap(ctx, clicked) : JS_NULL;
    b = invoked ? node_wrap(ctx, invoked) : JS_NULL;
    if (!JS_IsNull(a) && (JS_IsNull(b) || popover_stack_position(ctx, a) > popover_stack_position(ctx, b))) {
        JS_FreeValue(ctx, b);
        return a;
    }
    JS_FreeValue(ctx, a);
    return b;
}

void popover_light_dismiss_press(JSContext *ctx, JSValueConst target)
{
    lxb_dom_node_t *doc = lxb_dom_interface_node(document_associated(ctx));
    JSValue clicked;

    if (!popover_any_auto_or_hint(ctx, document_object(ctx))) return;
    clicked = topmost_clicked(ctx, target);
    node_internal_slot_set(ctx, doc, PRESSED_SLOT, clicked);
    JS_FreeValue(ctx, clicked);
}

int popover_light_dismiss_release_run(JSContext *ctx, PopoverHideUntilRun **slot, JSValueConst target, JSValue in,
                                      JSValue **out_cb, int *out_argc)
{
    lxb_dom_node_t *doc = lxb_dom_interface_node(document_associated(ctx));
    JSValue pressed, released = JS_UNDEFINED;
    int r;

    if (*slot == NULL) {
        bool same;

        if (!popover_any_auto_or_hint(ctx, document_object(ctx))) {
            JS_FreeValue(ctx, in);
            return 0;
        }
        released = topmost_clicked(ctx, target);
        pressed = node_internal_slot(doc, PRESSED_SLOT);
        same = JS_IsNull(released) ? JS_IsUninitialized(pressed) || JS_IsNull(pressed)
                                   : JS_IsObject(pressed) && node_of(pressed) == node_of(released);
        JS_FreeValue(ctx, pressed);
        node_internal_slot_clear(ctx, doc, PRESSED_SLOT);
        if (!same) {
            JS_FreeValue(ctx, released);
            JS_FreeValue(ctx, in);
            return 0;
        }
    }
    r = popover_hide_popovers_until_run(ctx, slot, document_object(ctx), released, /*focusPreviousElement*/ false,
                                        /*fireEvents*/ true, in, out_cb, out_argc);
    JS_FreeValue(ctx, released);
    if (r <= 0) popover_hide_popovers_until_release(ctx, slot);
    return r;
}
