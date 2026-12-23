/* The followed Chrome's legacy name aliases (css-cascade-5 §3.1: "requests for the old property name transparently transfer to the
 * new property name"), Compatibility Standard §3.4.1 "Legacy name aliases" and §3.4.2 "Prefixed legacy name aliases" among them.
 * engine/lexbor/utils/lexbor/css/names.py reads the same table for the properties lexbor types.
 *
 * Named residual. Not covered: the one alias whose value Chrome reads otherwise than its property's: two lengths of
 * `-webkit-border-radius` are `3px / 5px`. Next diff builds: a grammar by the name declared. Absence shows as: `-webkit-border-radius:
 * 3px 5px` rounding two corners by 3px and two by 5px, where Chrome rounds every corner 3px across and 5px down. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_LEGACY_NAME_ALIAS_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_LEGACY_NAME_ALIAS_H

#include <stddef.h>

/* The `i`th row's alias, with its property in `*target`; NULL past the last row. Static. */
const char *css_legacy_name_alias_at(size_t i, const char **target);
/* The property `name` is an alias of (matched ASCII case-insensitively), or NULL. Static. */
const char *css_legacy_name_alias_target(const char *name);

#endif
