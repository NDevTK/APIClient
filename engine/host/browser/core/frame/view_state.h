/* The zone's view state applied to the document a window presents: the host's chrome, a script-free document
   the zone seats once and then updates by records rather than by a new document. Each record names an element by
   its ID (DOM §4.9's "ID") and either a content attribute, which the DOM's setAttribute sets (DOM §4.9), or
   `#text`, which its textContent setter replaces the element's children with (DOM §4.4). See view_state.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_VIEW_STATE_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_VIEW_STATE_H

#include <stdbool.h>
#include <stddef.h>

#include "quickjs.h"

/* Declared once per agent, from core/dom/element.c's init, after the DOM it writes. */
void view_state_init(JSContext *ctx);
/* Its release, from core/dom/element.c's, before the DOM group's: gives the step id back. */
void view_state_free(void);

/* Whether `records` (`len` bytes) is a list of view-state records: lines of `ID \t name \t value \n`, the ID and
   the name non-empty, the name `#text` or an attribute name of ASCII lowercase letters and `-`, no field holding
   a tab or a line feed. The zone composes them, so a refusal is a broken contract the caller asserts. */
bool view_state_records_valid(const char *records, size_t len);

/* The zone's view state `records` applied to this realm's document, as a call frame a flow installs at a task
   boundary (solver/engine.c's presented act). Owned by the caller. */
JSValue *view_state_apply_flow(JSContext *ctx, const char *records, size_t len);

#endif
