/* HTML §4.11.1 The details element and §4.11.2 The summary element: the open state, the details name group and the
   summary's activation behavior. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_DETAILS_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_DETAILS_H

#include <lexbor/dom/dom.h>
#include <stdbool.h>

#include "quickjs.h"

/* §4.11.1's details HTML element attribute change steps, for every element and attribute; `ctx` is the element's
   document's realm. */
void html_details_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                               const char *old_val, const char *val);
/* §4.11.1's details HTML element insertion steps, for any element. */
void html_details_insertion_steps(JSContext *ctx, lxb_dom_element_t *el);
/* The attribute change steps of the `open` attributes a parse wrote, which it writes past the DOM's own: for `n`,
   and for every node under `root`. */
void html_details_parser_attributes(JSContext *ctx, lxb_dom_node_t *n);
void html_details_parsed(JSContext *ctx, lxb_dom_node_t *root);

/* The ancestor revealing algorithm's step for a details element (HTML §4.11.1): opens it where it is closed. */
void html_details_reveal(lxb_dom_element_t *details);
/* §4.11.2's "a summary element is a summary for its parent details". */
bool html_summary_is_for_parent_details(const lxb_dom_node_t *n);
/* §4.11.2's activation behavior of summary elements, for a click whose event was targeted at `target` (NULL for
   none). Runs none of the page's code. */
void html_summary_activate(lxb_dom_node_t *summary, const lxb_dom_node_t *target);

#endif
