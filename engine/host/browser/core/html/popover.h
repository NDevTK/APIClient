/* HTML §6.12 "The popover attribute": its attribute states and the algorithms that other sections run. See
   popover.c, which keeps the rest static, so the two showing-popover lists and the hint stack parent are read
   in one place. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_POPOVER_H
#define ENGINE_HOST_BROWSER_CORE_HTML_POPOVER_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/html/enumerated_attribute.h"

/* §6.12's four states. No Popover comes first: it is the missing value default, and it has no keyword. */
enum { POPOVER_STATE_NONE = 0, POPOVER_STATE_AUTO, POPOVER_STATE_MANUAL, POPOVER_STATE_HINT };

/* The keyword table and the three defaults (HTML §2.3.3 "Keywords and enumerated attributes"), for
   html_element.c's `popover` reflection row. */
extern const EnumeratedAttribute POPOVER_ATTRIBUTE;

/* The state of the element's `popover` attribute, one of the four above. */
int popover_attribute_state(const lxb_dom_element_t *el);

/* Hide a popover, as a function object of the realm: element, focusPreviousElement, fireEvents, throwExceptions
   and source, the last an element or null. It returns undefined, or throws when throwExceptions is true.

   A call and not a cursor its caller embeds, because it recurses: it runs hide popover stack until, which hides
   popovers, to a depth the page's markup decides. It is not `HTMLElement.prototype.hidePopover`, which a page
   can replace.

   Owned. */
#define POPOVER_HIDE_ARGC 5
/* step_call_run's buffer for it: this, the function and the five arguments. A caller of that function uses this
   type. */
#define POPOVER_HIDE_CB_SLOTS (2 + POPOVER_HIDE_ARGC)
typedef JSValue PopoverHideCb[POPOVER_HIDE_CB_SLOTS];

JSValue popover_hide_algorithm(JSContext *ctx);

/* Hide popovers until, given a Document's wrapper, an HTML element or JS_NULL as the endpoint,
   focusPreviousElement and fireEvents. It hides popovers and so runs `beforetoggle` listeners: the calling
   machine parks on it.

   `*slot` is NULL before the first call. The caller keeps it in its state and names it in its own visit, so a
   fork inside a listener copies the walk. Returns JS_STEP_CALL or JS_STEP_YIELD for the caller to return, -1
   with an exception live, or 0 when finished, after which the caller releases it. `in` is consumed; `document`
   and `endpoint` are borrowed. */
typedef struct PopoverHideUntilRun PopoverHideUntilRun;

void popover_hide_popovers_until_visit(JSContext *ctx, PopoverHideUntilRun **slot, JSStepVisit *v);
void popover_hide_popovers_until_release(JSContext *ctx, PopoverHideUntilRun **slot);
int  popover_hide_popovers_until_run(JSContext *ctx, PopoverHideUntilRun **slot, JSValueConst document,
                                     JSValueConst endpoint, bool focus_previous_element, bool fire_events,
                                     JSValue in, JSValue **out_cb, int *out_argc);

/* Topmost popover ancestor of a node: `source` is an HTML element or JS_NULL, and null when `is_popover` is
   false. Runs no page code. The answer is owned, JS_NULL for null. */
JSValue popover_topmost_popover_ancestor(JSContext *ctx, JSValueConst subject, JSValueConst source,
                                         bool is_popover);

/* Whether `node` is a flat tree descendant of `ancestor`, not inclusive. Runs no page code. It crashes on a
   chain through a shadow tree; popover.c names what replaces it, core/dom/flat_tree.h. */
bool popover_flat_tree_descendant_of(JSContext *ctx, const lxb_dom_node_t *node, const lxb_dom_node_t *ancestor);

/* Whether the element's popover visibility state is showing. Runs no page code. */
bool popover_element_is_showing(JSContext *ctx, JSValueConst el);

/* HTML §4.16.3 "Pseudo-classes"' `:popover-open`, over a node, for the selector matcher and the UA stylesheet. */
bool popover_open_matches(const lxb_dom_node_t *n);

/* Declared once per agent; installed on each realm's HTMLElement.prototype, which is also when the realm gets
   its hide a popover function. */
void popover_declare(JSContext *ctx);
void popover_install(JSContext *ctx, JSValueConst html_proto);
void popover_free(JSRuntime *rt);

#endif
