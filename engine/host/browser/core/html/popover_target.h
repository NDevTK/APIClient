/* HTML §6.12.1 "The popover target attributes". See popover_target.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_POPOVER_TARGET_H
#define ENGINE_HOST_BROWSER_CORE_HTML_POPOVER_TARGET_H

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/html/enumerated_attribute.h"

enum { POPOVER_TARGET_TOGGLE = 0, POPOVER_TARGET_SHOW, POPOVER_TARGET_HIDE };
/* `popovertargetaction`, whose states are the three above. */
extern const EnumeratedAttribute POPOVER_TARGET_ACTION_ATTRIBUTE;
int popover_target_action(const lxb_dom_node_t *button);

/* "Get the popover target element" of `node`, or NULL. */
lxb_dom_node_t *popover_target_element(JSContext *ctx, lxb_dom_node_t *node);

/* The PopoverTargetAttributes mixin's popoverTargetElement: declared once per agent, installed on the prototype of each
   interface that includes the mixin. popoverTargetAction is a reflection row of core/html/html_element.c. */
void popover_target_declare(JSContext *ctx);
void popover_target_install(JSContext *ctx, JSValueConst proto);

#endif
