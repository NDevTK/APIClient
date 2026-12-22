/* HTML §4.9 "Tabular data": the table model members of HTMLTableElement (§4.9.1), HTMLTableSectionElement (§4.9.5 "The
 * tbody element", `thead` and `tfoot` too), HTMLTableRowElement (§4.9.8 "The tr element") and HTMLTableCellElement
 * (§4.9.9 "The td element"). The live collections are core/dom/collections.h's, over the walk and filters here. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_TABLE_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_TABLE_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* The members' declarations, once per agent, and their install on the prototype of one of the four interfaces. */
void html_table_declare(JSContext *ctx);
void html_table_install(JSContext *ctx, JSValueConst proto, const char *iface);
void html_table_free(void);

/* The `tr` after `row` (the first for NULL), or before it (the last), in the order of `table`'s rows collection: the
   rows of its `thead` children, then its own and its `tbody` children's, then its `tfoot` children's. NULL past the
   end. */
lxb_dom_node_t *html_table_adjacent_row(lxb_dom_node_t *table, lxb_dom_node_t *row, bool forward);
/* The filters of the other three collections: a `tr`, a `tbody`, and a `td` or `th`. */
bool html_table_is_row(const lxb_dom_node_t *n);
bool html_table_is_body(const lxb_dom_node_t *n);
bool html_table_is_cell(const lxb_dom_node_t *n);

#endif
