/* Each property definition's "Applies to:" line, the first conjunct of CSSOM §9 "Resolved Values": "If the property applies to the
 * element or pseudo-element and the resolved value of the display property is not none or contents, then the resolved value is
 * the used value. Otherwise the resolved value is the computed value." It is decided from the computed `display`, blockified:
 *   `width`   "all elements but non-replaced inline elements, table rows, and row groups"       (CSS 2.1 §10.2)
 *   `height`  "all elements but non-replaced inline elements, table columns, and column groups" (CSS 2.1 §10.5)
 *             where Chrome 159.0.8154.112 resolves both to the box's extent, and so does this
 *   margins   "all elements except elements with table display types other than table-caption, table and inline-table" (§8.3)
 *   paddings  "all elements except table-row-group, table-header-group, table-footer-group, table-row, table-column-group and
 *             table-column" (§8.4)
 *   insets    "positioned elements" (§9.3.2)
 * Whether an inline element is replaced is core/layout/replaced_element.h's answer, which changes under a running flow (HTML
 * §15.4.2: an `img` whose request broke, with an `alt`, is not). A pseudo-element is core/dom/pseudo_element.h's record, answered
 * from its computed `display` as an element is. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_PROPERTY_APPLIES_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_PROPERTY_APPLIES_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

/* Does `name`'s "Applies to:" line cover `el`? Asked of the properties CSSOM §9 asks it of; a property whose
   line this component has not recorded crashes rather than being waved through, for css_computed_value.h's
   reason — a default here is a used value computed for a box that never had the property. */
bool css_property_applies(lxb_dom_element_t *el, const char *name);

#endif
