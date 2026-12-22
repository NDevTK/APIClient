/* HTML §2.6.1 "Reflecting content attributes in IDL attributes" for an IDL attribute of type `T?` with T an Element:
   the explicitly set attr-element beside the content attribute's ID. See element_reference.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_REFERENCE_H
#define ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_REFERENCE_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* The first element of `root`'s tree, in tree order, whose ID is the `len` bytes of `id`, or NULL. */
lxb_dom_node_t *element_first_by_id(lxb_dom_node_t *root, const char *id, size_t len);

/* The attributes this file keeps, by the element that has them. */
typedef enum { ELEMENT_REF_POPOVERTARGET = 0, ELEMENT_REF_COMMANDFOR, ELEMENT_REF_N } ElementReference;

/* "Get the attr-associated element" of `el`, or NULL. */
lxb_dom_node_t *element_reference_get(JSContext *ctx, const lxb_dom_node_t *el, ElementReference ref);
/* The IDL setter's steps: `value` is an Element or JS_NULL, borrowed. */
void element_reference_set(JSContext *ctx, JSValueConst el, ElementReference ref, JSValueConst value);
/* The attribute change steps: any other write of the content attribute drops the explicitly set element. */
void element_reference_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local);

#endif
