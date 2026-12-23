/* filter-effects-1 §5 "Graphic filters: the filter property"'s `none | <filter-value-list>`, which
 * filter-effects-2 §2 "Backdrop filters: the backdrop-filter property" shares, with filter-effects-1 §6.1
 * "Supported Filter Functions"' arguments and filter-effects-1 §6.2 "Computed Values of Filter Functions".
 * The grammar a declaration is admitted by and the computed value a consumer reads are one parse. */

#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_FILTER_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_FILTER_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "core/css/css_length.h"
#include "core/graphics/filter_effect.h"

/* `value` against the grammar: the specified value with function names lowercased and one space between
   components, or NULL for a value outside it (page input, so the declaration is dropped). OWNED. */
char *css_filter_specified(const char *value);

/* filter-effects-1 §6.2's computed value of a specified value `css_filter_specified` produced: omitted
   arguments included at their defaults, lengths absolutized through core/css/css_length.h, percentages as numbers,
   angles in degrees and a drop-shadow's colour first. OWNED. */
char *css_filter_computed(JSContext *realm, const CssFontMetrics *font, const char *specified);

/* `computed` with each `currentcolor` the used `color` `*current`, as Chrome 159.0.8154.112's getComputedStyle() answers. OWNED. */
char *css_filter_resolved(const char *computed, const CssColor *current);

/* The effects of a specified or computed value `css_filter_specified` produced, in the order they apply, lengths against `font`
   and `currentcolor`, an omitted colour, `*current` (black for NULL, where no element's `color` is asked);
   lexbor_malloc'd, `*n` of them, and NULL for none.
   Named residual. Not covered: `url()` and `src()`, which apply nothing here. Next diff builds: core/svg's filter element as
   effects. Absence shows as: `ctx.filter = "url(#goo)"` painting the shape unfiltered. */
FilterEffect *css_filter_effects(JSContext *realm, const CssFontMetrics *font, const char *specified, const CssColor *current,
                                 uint32_t *n);

/* Whether a computed value is `none`, the value that applies no filter and forms no stacking context. */
bool css_filter_is_none(const char *computed);

#endif
