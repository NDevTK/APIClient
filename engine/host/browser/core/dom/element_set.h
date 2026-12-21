/* Infra §5.1.3 "Ordered sets" of elements a Document keeps (HTML §3.1.6's render-blocking element set, HTML §4.2.7's
   script-blocking style sheet set): a JS Array of element wrappers made with the realm, so each flow's writes to
   it are its own through the heap's delta, and it parks and resumes with the flow. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_SET_H
#define ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_SET_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* An empty set. Owned. */
JSValue element_set_new(JSContext *realm);
uint32_t element_set_len(JSContext *realm, JSValueConst set);
/* Member `i`, borrowed: the tree's node. */
lxb_dom_node_t *element_set_at(JSContext *realm, JSValueConst set, uint32_t i);
bool element_set_contains(JSContext *realm, JSValueConst set, const lxb_dom_node_t *n);
/* Infra's append; false when `n` is a member already. */
bool element_set_append(JSContext *realm, JSValueConst set, lxb_dom_node_t *n);
/* Infra's remove; false when `n` is no member. */
bool element_set_remove(JSContext *realm, JSValueConst set, const lxb_dom_node_t *n);

#endif
