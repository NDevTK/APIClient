/* HTML §6.6 "Focus". See focus.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_FOCUS_H
#define ENGINE_HOST_BROWSER_CORE_HTML_FOCUS_H
#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"

/* Once per agent, from document_init. */
void focus_init(JSContext *ctx);
/* From document_agent_free. */
void focus_free(void);

/* `activeElement` and `hasFocus()` on Document.prototype, and the realm's initial focused area. */
void focus_install_document_members(JSContext *ctx, JSValueConst proto);
/* `activeElement` on ShadowRoot.prototype. */
void focus_install_shadow_root_members(JSContext *ctx, JSValueConst proto);
/* `focus()`, `blur()` and `tabIndex`, on the prototype of an interface that includes HTMLOrSVGOrMathMLElement. */
void focus_install_html_members(JSContext *ctx, JSValueConst proto);
/* `Window.focus()` and `Window.blur()`, on the global or on the WindowProxy's cross-origin surface. */
void focus_install_window_members(JSContext *ctx, JSValueConst target);

/* The focus fixup of §8.1.7.3's update the rendering, step 17. The first asks whether the focused area of the
   realm's Document is a focusable area, under a layout job the caller has entered. The second runs the focusing
   steps for its viewport.

   Each `_run` here is a request, since the focusing steps fire events at the page's listeners. `phase` and `cb`
   are the calling machine's, which visits them; `in` is its re-entry value and is consumed. Answers
   JS_STEP_CALL for the caller to return, or 0 when finished. */
#define FOCUS_VIEWPORT_CB_SLOTS (2 + 0)   /* [this, func] */
bool focus_focused_area_is_focusable(JSContext *docctx);
int  focus_viewport_run(JSContext *docctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValue in,
                        JSValue **out_cb, int *out_argc);

/* The allow focus steps, given the realm's Document. Forks at `h`, the calling machine's header, when they
   reach transient activation, which is unknown. `phase` is that machine's. Answers JS_STEP_FORK for the caller
   to return, or 0 with `*out` set. `h` may be NULL only where the first clause answers. */
int focus_allow_focus_steps_run(JSContext *docctx, JSStepHdr *h, uint8_t *phase, bool *out);

/* Whether the focused area of the realm's Document is its viewport. */
bool focus_focused_area_is_viewport(JSContext *docctx);

/* The DOM anchor of the focused area of the realm's Document, owned: an element, or the Document when it is the
   viewport. */
JSValue focus_focused_area_dom_anchor(JSContext *docctx);

/* The focused element of the top-level traversable, owned, or JS_NULL. Unlike the anchor above it is looked for
   in child navigables too. */
JSValue focus_focused_element(JSContext *ctx);

/* The target of a key event (UI Events §3.5.5 "Keyboard Event Order"): the focused element, else the body or
   the document element of the focused viewport's Document. Owned, JS_NULL for none. */
JSValue focus_key_event_target(JSContext *ctx);

/* §6.6.5 "Sequential focus navigation", up to its focusing steps: the candidate, owned, with `*prealm` the realm
   of its Document, or JS_NULL with `*prealm` NULL. Runs no page code. The caller has entered a layout job. */
JSValue focus_sequential_navigation(JSContext *ctx, bool forward, JSContext **prealm);

/* Whether the element has the focus as `:focus` means it (§4.16.3 "Pseudo-classes"): the focused element, or a
   shadow host around it, and never a navigable container. `ctx` is a realm of the element's agent. */
bool focus_element_has_the_focus(JSContext *ctx, const lxb_dom_node_t *el);
/* Whether the focus of the realm's Document's focused element is indicated, so that `:focus-visible` matches it. */
bool focus_is_indicated(JSContext *docctx);
/* The person's pointer is about to focus `area`, an element of the realm's Document or JS_NULL for its viewport: told
   before the focusing steps run. */
void focus_moves_by_pointer(JSContext *docctx, JSValueConst area);
/* The person pressed a key, no modifier alone and none with Control, Alt or Meta held: Chrome 159.0.8154.112 then
   indicates the focus a click made. */
void focus_key_pressed(JSContext *docctx);

/* Whether the element is a focusable area or getting the focusable area for it answers one. Runs no page code.
   The caller has entered a layout job, as focus_delegate's has.

   Named residual. Not covered: rests. The caller enters a job for one activation, and the walk runs whole on
   it. Next diff builds: each candidate's element_view_box_tests_ask under a resting drive, with the walk's
   position in the caller's state. Absence shows as: a slice overrun inside dialog show(), showPopover() or an
   autofocus flush with `_layoutJobRests` flat. */
bool focus_focusable_area_exists(JSContext *docctx, JSValueConst el);

/* The focus delegate of an element, owned, or JS_NULL. Runs no page code. */
JSValue focus_delegate(JSContext *ctx, JSValueConst focus_target);
/* The autofocus delegate of an element (HTML §6.6.4 "Processing model"), under the same terms. */
JSValue focus_autofocus_delegate(JSContext *ctx, JSValueConst focus_target);

/* The focusing steps for an element, a request as focus_viewport_run is. `docctx` is the realm of the element's
   own Document (asserted), which can be a child of the caller's. */
#define FOCUS_ELEMENT_CB_SLOTS (2 + 1)   /* [this, func, element] */
int  focus_element_run(JSContext *docctx, JSValueConst el, uint8_t *phase, JSValue *cb, int cb_cap, JSValue in,
                       JSValue **out_cb, int *out_argc);

#endif
