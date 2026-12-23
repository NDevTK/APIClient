/* HTML §15.3.8 "Tables"' presentational hints: the attributes of a `table`, a caption, a column, a row group, a row and a
   cell, and what a table's `cellpadding`, `border`, `bordercolor` and `rules` give the boxes inside it. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_TABLE_HINTS_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_TABLE_HINTS_H

#include <lexbor/dom/dom.h>

#include "core/css/css_presentational_hints.h"

/* The declarations for `el`, an HTML element, none where it is no part of a table. A longhand may be handed over more than
   once: the last stands. */
void css_table_hints_collect(const lxb_dom_element_t *el, CssHintSink sink, void *ud);

#endif
