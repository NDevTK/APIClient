/* An element's creation name as text: how a person's or the tool's act names its target in a recipe, so the name
 * survives a replay and a build where a position in the tree or an author's id would not. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_CREATION_NAME_H
#define ENGINE_HOST_BROWSER_CORE_DOM_CREATION_NAME_H

#include <stdbool.h>

#include <lexbor/dom/interfaces/element.h>

#include "quickjs.h"

/* `parse#<ord>` for an element its document's parse made, the ord-th of that parse's elements; `el@<site>#<ord>`
   for one page code made, its site in 16 lower-case hex digits (JS_MintCreation); malloc'd. NULL for an element
   made at host time, which nothing a replay re-runs names. */
char *element_creation_name(const lxb_dom_element_t *el);

/* Whether `s` is a name element_creation_name spells. Recipe text is input, so its reader refuses one that is not. */
bool element_creation_name_well_formed(const char *s);

/* The element of the tree rooted at `root` (a document of `ctx`'s realm), shadow-including (DOM §4.2.2 Shadow tree),
   whose creation `name` names, in the running flow's tree; NULL when none does. `name` is well formed. */
lxb_dom_element_t *element_by_creation_name(JSContext *ctx, const lxb_dom_node_t *root, const char *name);

#endif
