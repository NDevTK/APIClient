/* The person's mouse over a document: its moves, presses, releases and leaving, with the trusted events, the `:hover` and
   `:active` designation, the pointer capture and the click a user agent makes of them. Blink's MouseEventManager and
   PointerEventManager. See mouse_event_manager.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_MOUSE_EVENT_MANAGER_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_MOUSE_EVENT_MANAGER_H

#include <stddef.h>

#include <lexbor/dom/interfaces/element.h>

#include "quickjs.h"
#include "solver/engine.h"   /* EnginePointer */

/* Declared once per agent, from core/events/event.c's subclass list, after the event interfaces it mints. */
void mouse_event_manager_init(JSContext *ctx);
/* Its release, from core/events/event.c's, in reverse declaration order: gives the step id back. */
void mouse_event_manager_free(void);

/* This realm's function performing a listener act's click, called as `click(target)`: a press and a release at `target`, an
   element of this realm's active document. A flow runs it as a call (solver/engine.c's listener act); it answers
   undefined. A new reference. */
JSValue mouse_event_manager_click_new(JSContext *ctx);
/* The person's pointer act `a` over this realm's active document, as a call frame a flow installs at a task boundary
   (solver/engine.c's person act). With `target` JS_UNDEFINED the hit test at the act's point finds the element and the act is
   recorded, but for a move the page could not tell from none, which does nothing. A recorded act is performed at `target`,
   the element its record names, or JS_NULL for a leave. Owned by the caller. */
JSValue *mouse_event_manager_pointer_flow(JSContext *ctx, const EnginePointer *a, JSValueConst target);
/* The `data-intent` value of `target` or of its nearest ancestor element that has one, `*len` bytes borrowed from
   the tree, or NULL when none has one: what a chrome surface's element asks of the zone when the person's click
   hits it (main.c's qjs_person_hit_intent). */
const lxb_char_t *mouse_event_manager_intent(lxb_dom_element_t *target, size_t *len);

#endif
