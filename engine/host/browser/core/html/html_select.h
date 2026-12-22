/* HTML §4.10.7 "The select element": the members HTMLSelectElement declares over its list of options, and the
 * select's half of an option's selectedness. The wrapper of a `select` is a Web IDL §3.9 legacy platform object,
 * because the interface has an indexed property getter and setter.
 *
 * The list of options and the selectedness setting algorithm are core/html/html_form.h's, an option's selectedness is
 * core/html/html_option.h's, the collections are core/dom/collections.h's, and the edits of the list are
 * core/html/html_options_collection.h's. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_SELECT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_SELECT_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* Whether `n` is an HTML `select` element. */
bool html_select_is(const lxb_dom_node_t *n);

/* The agent's declarations, HTMLOptionsCollection's among them, once per runtime. */
void html_select_declare(JSContext *ctx);
/* The class every HTML `select` element's wrapper is built with; 0 before html_select_declare. */
JSClassID html_select_class(void);
/* The members on HTMLSelectElement.prototype of `ctx`'s realm. */
void html_select_install(JSContext *ctx, JSValueConst proto);
void html_select_free(void);

/* The `selectedIndex` getter and setter declared for one more interface: HTMLOptionsCollection's acts on the
   select it is rooted on. */
void html_select_declare_selected_index(JSContext *ctx, bool (*is)(JSValueConst), const char *iface, int *getter,
                                        int *setter);

/* The size of the Array html_form_select_option_list built. */
uint32_t html_select_option_list_length(JSContext *ctx, JSValueConst list);

/* Whether `select` shows no option by the page's own act: the selectedIndex and value setters leave every option's
   selectedness false when none matches, "even in the case of the select element having no multiple attribute and a
   display size of 1". The selectedness setting algorithm runs at each read (html_option.h), so this per-flow state is
   what keeps such a read from choosing the first option. */
bool html_select_shows_none(const lxb_dom_node_t *select);
/* "To reset a select's selectedness", where the standard runs it: an option enters or leaves the list, an option's
   `selected` or `disabled` or the select's `size` or `multiple` changes, an option's `selected` is set, and the select
   is reset. It ends the state above. */
void html_select_reset_selectedness(JSContext *ctx, lxb_dom_node_t *select);
/* "If the multiple attribute is absent, whenever an option element in the select element's list of options has its
   selectedness set to true ... the user agent must set the selectedness of all the other option elements in its
   list of options to false." */
void html_select_option_selected(JSContext *ctx, lxb_dom_node_t *select, lxb_dom_node_t *option);
/* The select HTML element attribute change steps, for `size` and `multiple`. */
void html_select_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                              const char *old_val, const char *val);

#endif
