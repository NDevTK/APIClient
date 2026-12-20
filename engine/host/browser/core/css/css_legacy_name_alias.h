/* Compatibility Standard §3.4.1 "Legacy name aliases" and §3.4.2 "Prefixed legacy name aliases": the -webkit-
 * prefixed properties a user agent supports as legacy name aliases of their unprefixed property (css-cascade-5
 * §3.1's term: "requests for the old property name transparently transfer to the new property name"). The tables
 * are the two sections' own, then the aliases Chrome 155 ships beyond them; which rows a consumer can honour depends on how it implements the unprefixed property, which is
 * the consumer's question. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_LEGACY_NAME_ALIAS_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_LEGACY_NAME_ALIAS_H

#include <stddef.h>

/* The `i`th row's alias, with its unprefixed property in `*target`; NULL past the last row. Static. */
const char *css_legacy_name_alias_at(size_t i, const char **target);
/* The unprefixed property `name` is an alias of (matched ASCII case-insensitively), or NULL. Static. */
const char *css_legacy_name_alias_target(const char *name);

#endif
