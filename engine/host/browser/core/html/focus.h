/* HTML §6.6 — THE FOCUS MODEL. See focus.c.
 *
 * The FOCUSED AREA OF THE DOCUMENT is real per-document, per-flow state, and everything else in §6.6 is stated
 * over it: `document.activeElement`, `documentOrShadowRoot.activeElement`, `document.hasFocus()`, the focusing,
 * unfocusing and focus update steps, and the `focus`/`blur` events those steps fire. It was ABSENT, behind a
 * comment claiming a headless run has no focus and that the spec defines no scriptable result — which is false
 * twice, since the focused area IS scriptable state and the events it fires are the page's own code. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_FOCUS_H
#define ENGINE_HOST_BROWSER_CORE_HTML_FOCUS_H
#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"

/* THE AGENT'S HALF: the realm slot §6.6.2's focused area lives in, and the three declared members. Reached from
   document_init, beside §6.2's visibility state and for the same reason it is paired there rather than copied
   into each host's init list — the focused area is a DOCUMENT's state and document.c is the one component every
   host that has a Document goes through. */
void focus_init(JSContext *ctx);
/* Reached from document_agent_free — §6.6 is declared by document_init, so it is released by its declarer. */
void focus_free(void);

/* §6.6.6's `activeElement` (DocumentOrShadowRoot) and `hasFocus()` (Document), plus THIS REALM'S initial
   focused area — the record is built here for the reason document.c builds its readiness here: a record made on
   first touch would be made inside whichever flow happened to read first, and would then be that flow's
   document rather than the baseline every flow forks from. */
void focus_install_document_members(JSContext *ctx, JSValueConst proto);
/* The same mixin's ONE member on ShadowRoot, whose getter RETARGETS against the receiver — which is why the
   member is one implementation over two interfaces and not two getters. */
void focus_install_shadow_root_members(JSContext *ctx, JSValueConst proto);
/* §6.6.6's `focus(options)` and `blur()` and §6.6.3's `tabIndex` — three of HTMLOrSVGOrMathMLElement's members,
   on the prototype of an interface that includes the mixin: HTMLElement's and SVGElement's. */
void focus_install_html_members(JSContext *ctx, JSValueConst proto);
/* §6.6.6's `Window.focus()` AND `Window.blur()`, on ONE object named by the caller.
   THIS USED TO SAY `Window.blur()` IS NOT HERE — that its "do nothing" steps made it the spec's own no-effect
   and put it with the Window's other members — and that reasoning held only while §7.2.2's global was the one
   place a Window member goes. HTML §7.2.1.3.1 CrossOriginProperties lists `focus` and `blur` among the thirteen
   cross-origin accessible window property names, so both are ALSO own properties of §7.2.3's WindowProxy
   surface, and a two-member list installed from two files drifts silently (a member missing from one surface
   answers `undefined` there while the other still answers). §6.6.6 defines both; this installs both. */
void focus_install_window_members(JSContext *ctx, JSValueConst target);

/* ---- HTML §8.1.7.3 update the rendering step 17 — the FOCUS FIXUP RULE --------------------------------------
 *
 * "For each doc of docs, if the focused area of doc is not a focusable area, then run the focusing steps for
 * doc's viewport, and set doc's relevant global object's navigation API's focus changed during ongoing
 * navigation to false." TWO of the three things the step needs are §6.6's — the CONDITION and the ACTION — so
 * both are answered HERE and the step reads as the sentence it implements; the alternative is a second copy of
 * "what a focusable area is" in rendering.c, which is the one-fact-two-answers defect. The THIRD is the flag,
 * which is HTML §7.2.6.8's field of the NAVIGATION API and not this component's: rendering.c clears it through
 * core/frame/navigation.h, and §6.6.4's focus update steps step 4.1.1 — in focus.c, where the designation
 * happens — is what sets it.
 *
 * THE CONDITION. §6.6.2 designates ONE focusable area of each Document as its focused area, and this step
 * exists because the tree can stop making that designation true after the fact: `hidden` added to an ancestor,
 * an `input` disabled, the element disconnected. Asked of the realm whose ACTIVE DOCUMENT doc is. The VIEWPORT
 * is a focusable area whenever the Document has a non-null browsing context — which is exactly what holding a
 * §6.6.2 record means — so only the element designation can ever answer false.
 *
 * THE ACTION IS A REQUEST, because §6.6.4's focusing steps fire `blur`, `focusout`, `focus` and `focusin` at
 * the page's own listeners: the calling machine parks on it and resumes with the algorithm finished, exactly as
 * it parks on a fire. It reaches the ONE focus machine through its own entry point (focus.c's magic), so
 * nothing of §6.6.4 is written twice. `phase` and `cb` belong to the CALLING machine — it visits them, so a
 * fork copies them and a suspension inside a `blur` listener resumes in the same stage — and `cb` is passed
 * through STEP_CB so its capacity travels with it.
 *   JS_STEP_CALL = return it, 0 = the focusing steps have finished. */
/* step_call_run's operand shape is [this, func, args…] and the focusing steps take no arguments. A caller whose
   one buffer serves several requests declares it as the WIDEST of them (EventFireCb) rather than counting; this
   is the floor that the request asserts against on both legs. */
#define FOCUS_VIEWPORT_CB_SLOTS (2 + 0)
bool focus_focused_area_is_focusable(JSContext *docctx);
int  focus_viewport_run(JSContext *docctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValue in,
                        JSValue **out_cb, int *out_argc);

/* ---- HTML §6.6.7's three calls into §6.6 --------------------------------------------------------------------
 *
 * THE AUTOFOCUS ATTRIBUTE is core/html/autofocus.c: it owns §6.6.7's own state (a Document's autofocus
 * candidates list and its autofocus processed flag) and the two algorithms stated over it — the insertion steps
 * that fill the list and the flush that drains it. But every DECISION those algorithms make is one of §6.6's,
 * named by the standard at the step that makes it, so each is answered HERE and the step reads as the sentence
 * it implements. The alternative is a second copy of "what a focusable area is" in autofocus.c — the same
 * one-fact-two-answers defect the rendering step above avoids for the same reason. */

/* §6.6.6's ALLOW FOCUS STEPS given a Document, which §6.6.7's insertion steps run as their step 5.
   A REQUEST, not a `bool`: its second clause is §6.4.1's transient activation, which is unknown external state
   (core/html/user_activation.h), so the answer FORKS — this flow takes one and a sibling is snapshotted
   holding the other. `h` is the calling step machine's header and `phase` a byte that machine owns on its own
   state, exactly as user_activation.h's own questions take one. Returns JS_STEP_FORK (the caller returns it
   and is re-entered at the same call site) or 0 with *out set. The first clause short-circuits, so a document
   that is same origin with its top-level document is answered without asking anything.
   THERE IS NO SECOND ENTRY POINT FOR THE FIRST CLAUSE ALONE. There was one — the half that decides without
   asking, exported so §6.6.7's insertion steps could answer it and CRASH on the other from inside DOM
   §4.2.3's plain-C walk — and it is gone with the walk's conversion: the tree steps carry a header and fork
   like anything else, so this is the whole algorithm's only door. A caller with no machine to fork at (the
   parsed tree's walk, which runs at the pre-boot baseline) passes a NULL header and is asserted against HERE,
   at the question, rather than by re-deciding one of the clauses at its own site. */
int focus_allow_focus_steps_run(JSContext *docctx, JSStepHdr *h, uint8_t *phase, bool *out);

/* §6.6.7 flush step 4's first disjunct, negated — "topDocument's focused area is topDocument itself". §6.6.2's
   focused area is either an element or the VIEWPORT, whose DOM anchor IS the Document, so the spec's sentence
   is exactly "the focused area is the viewport" here (focus.c's header states why this engine designates the
   viewport where the standard's prose leaves the initial designation to the user agent). */
bool focus_focused_area_is_viewport(JSContext *docctx);

/* §6.6.2 Data model's FOCUSED AREA OF THE DOCUMENT, AS ITS DOM ANCHOR — "Each focusable area has a DOM anchor,
   which is a Node object that represents the position of the focusable area in the DOM. (When the focusable
   area is itself a Node, it is its own DOM anchor.)"
   IT IS HERE RATHER THAN AT ITS CALLER for the reason the predicate above is: §6.6.2's designation is this
   component's fact, and a caller that asked the predicate and then reached for the element would hold the
   second copy of it. HTML §6.12 The popover attribute is the caller it arrives with — its show popover step 17
   is "let originallyFocusedElement be document's focused area of the document's DOM anchor" and its hide a
   popover step 20.2 asks whether that same anchor is a shadow-including inclusive descendant of the popover.
   A NODE, NOT AN ELEMENT: this engine's initial designation is the VIEWPORT, whose anchor is the Document, so a
   document nobody has focused in answers with a Document and a caller that assumed an element would be wrong on
   the ordinary page. `docctx` is the realm whose ACTIVE DOCUMENT the area belongs to. OWNED. */
JSValue focus_focused_area_dom_anchor(JSContext *docctx);

/* §6.6.2 Data model's "FOCUSED": "When an element is the DOM anchor of a focusable area of the currently
   focused area of a top-level traversable, it is focused." THE FOCUSED ELEMENT, which HTML §4.11.4 The dialog
   element's `show()` step 7 and its show a modal dialog step 16 both write into the subject's PREVIOUSLY
   FOCUSED ELEMENT.
   IT IS NOT focus_focused_area_dom_anchor. That one is scoped to ONE Document and answers about its own focused
   area, which every Document has; this one is scoped to the TOP-LEVEL TRAVERSABLE and descends through
   navigable containers, so with the focus inside a child frame the two answer with different nodes. §6.12's
   show popover step 17 states the first and §4.11.4's two show algorithms state the second, so this build has
   one door for each sentence rather than one door answering both.
   JS_NULL when nothing is focused — this engine's initial designation is the VIEWPORT, whose DOM anchor is the
   Document, and a Document is not an element. OWNED. */
JSValue focus_focused_element(JSContext *ctx);

/* UI Events §3.5.5 Keyboard Event Order's target of a key event: the element that is the DOM anchor of the
   currently focused area of `ctx`'s top-level traversable, else that area's document's body element if available,
   otherwise its root element; JS_NULL for a document with neither. OWNED. */
JSValue focus_key_event_target(JSContext *ctx);

/* HTML §6.6.5 Sequential focus navigation's algorithm for the person's request to move the focus from the currently
   focused area of `ctx`'s top-level traversable to the next (`forward`) or the previous focusable area, up to its
   "run the focusing steps for candidate": the candidate element, OWNED, with `*prealm` the realm whose active
   document holds it; JS_NULL with `*prealm` NULL when the search found none from any starting point. Runs no page
   code. It reads being rendered, so the caller has entered a layout job (focus_focusable_area_exists's
   residual). */
JSValue focus_sequential_navigation(JSContext *ctx, bool forward, JSContext **prealm);

/* HTML §4.16.3 Pseudo-classes' "has the focus", which `:focus` matches: the focused element, or a shadow host
   whose shadow tree holds an element that has the focus, and never a navigable container. `ctx` is a realm of
   the element's agent; `el` is an element (asserted). Runs none of the page's code. */
bool focus_element_has_the_focus(JSContext *ctx, const lxb_dom_node_t *el);

/* §6.6.7 flush steps 5.9-5.10's verdict: target is the candidate, and if that is not a focusable area then the
   result of GETTING THE FOCUSABLE AREA for it — is that target non-null? A question rather than a request,
   because §6.6.4's delegate search walks content attributes and shadow roots and runs no page code.
   It and focus_delegate below read "being rendered" through each candidate's computed `display`, so each asserts
   its caller's step machine has entered a layout job holding a cascade record. NAMED RESIDUAL, as at focus.c's
   focus_area_test. Not covered: the caller enters a job for the one activation and runs the walk whole with no
   resting drive, so a page-sized author match under a candidate's box test does not rest. Next: each
   candidate's element_view_box_tests_ask under a resting drive, with the walk's cursor on the caller's state.
   How its absence shows: a slice overrun inside dialog show(), showPopover() or an autofocus flush with
   `_layoutJobRests` flat. */
bool focus_focusable_area_exists(JSContext *docctx, JSValueConst el);

/* HTML §6.6.4 Processing model's FOCUS DELEGATE, 7 steps — "The focus delegate for a focusTarget, given an
   optional string focusTrigger (default 'other')". A QUESTION and not a request: it reads content attributes,
   shadow roots and the focusability predicates and runs no page code, exactly as focus_focusable_area_exists
   does.
   IT IS EXPORTED BECAUSE ANOTHER SECTION STATES IT BY NAME. HTML §4.11.4 The dialog element's DIALOG FOCUSING
   STEPS step 4 is "If control is null, then set control to the focus delegate of subject", and the search this
   is a wrapper over already exists here as §6.6.4's one implementation — so the alternative is not a smaller
   diff, it is a second reading of "what a focus delegate is" living in html_dialog.c. What the wrapper adds
   over the search is steps 1 to 3 and 7, which get-the-focusable-area's own callers never needed because that
   algorithm reaches the search through its own delegating-host branch with whereToLook already resolved.
   `focus_target` is an element's wrapper. The answer is OWNED, and JS_NULL for the standard's null. */
JSValue focus_delegate(JSContext *ctx, JSValueConst focus_target);

/* §6.6.7 flush step 5.11.3's "run the focusing steps for target", as a request the calling machine parks on —
   the same two-leg shape and the same reason as focus_viewport_run. `docctx` must be the realm whose ACTIVE
   DOCUMENT is the candidate's node document (§6.6.7 step 5.4 admits candidates from any document under
   topDocument's top-level traversable, so that is routinely a CHILD realm), which focus.c asserts at the door.
   The ELEMENT is the algorithm's own focus target: §6.6.4 step 1 re-derives the focusable area from it, which
   is the identical answer focus_focusable_area_exists just gave, since nothing between them runs page code. */
#define FOCUS_ELEMENT_CB_SLOTS (2 + 1)
int  focus_element_run(JSContext *docctx, JSValueConst el, uint8_t *phase, JSValue *cb, int cb_cap, JSValue in,
                       JSValue **out_cb, int *out_argc);

#endif
