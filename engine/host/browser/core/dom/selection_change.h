/* Selection API §6.2.1 Scheduling selectionchange event and §6.2.2 Firing selectionchange event, for a document whose selection
   changed and for a text control whose own did. See selection_change.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_SELECTION_CHANGE_H
#define ENGINE_HOST_BROWSER_CORE_DOM_SELECTION_CHANGE_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

void selection_change_declare(JSContext *ctx);
void selection_change_free(void);
/* Schedules a selectionchange event on `target`, an `input`, a `textarea` or a document. */
void selection_change_schedule(JSContext *ctx, lxb_dom_node_t *target);
/* The person or a script moved the selection of `control`'s document into it. Scheduled where the selection was elsewhere,
   as Chrome 159.0.8154.112 does when a control is focused. */
void selection_change_enter_control(JSContext *ctx, lxb_dom_node_t *control);
/* Whether the selection of `control`'s document is in it. */
bool selection_change_in_control(lxb_dom_node_t *control);
/* The selection of `doc` is in its own text now, in no control. */
void selection_change_leave_control(JSContext *ctx, lxb_dom_node_t *doc);

#endif
