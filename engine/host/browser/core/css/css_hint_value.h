/* What HTML §15.2 "The CSS user agent style sheet and presentational hints" makes of an attribute's value: "maps to the
   pixel length property", "maps to the dimension property" and the like, for the files that state which attribute of which
   element maps to what (css_presentational_hints.c, css_table_hints.c). Each function reads one attribute of `el` and hands
   the declarations to the sink, or none where the attribute is absent or its value is an error. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_HINT_VALUE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_HINT_VALUE_H
#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_presentational_hints.h"

/* The attribute `name`'s value, borrowed, "" for one with no value; NULL where `el` has none. */
const char *css_hint_attribute(const lxb_dom_element_t *el, const char *name, size_t *n);

/* `property: value`, a shorthand as the longhands it sets. */
void css_hint_declare(const char *property, const char *value, CssHintSink sink, void *ud);

/* The value of the attribute, matched in any ASCII case, as `property`'s: the first keyword it is, up to a NULL one. */
typedef struct { const char *keyword, *value; } CssHintKeyword;
bool css_hint_keyword(const lxb_dom_element_t *el, const char *name, const char *property, const CssHintKeyword *map,
                      CssHintSink sink, void *ud);

/* HTML §2.3.4.4's rules for parsing dimension values: the CSS length or percentage, owned (free()), or NULL for an error. */
char *css_hint_parse_dimension(const char *s, size_t n);

/* The dimension property mapping, to every property of the NULL-ended list. */
typedef enum { CSS_HINT_DIMENSION, CSS_HINT_DIMENSION_NONZERO, CSS_HINT_LENGTH_ONLY } CssHintDimension;
void css_hint_dimension(const lxb_dom_element_t *el, const char *name, CssHintDimension rule,
                        const char *const *properties, CssHintSink sink, void *ud);

/* `n` as a pixel length, of every property of the NULL-ended list. */
void css_hint_pixels(long long n, const char *const *properties, CssHintSink sink, void *ud);

/* HTML §2.3.6's legacy color, of every property of the NULL-ended list. */
void css_hint_color(const lxb_dom_element_t *el, const char *name, const char *const *properties, CssHintSink sink, void *ud);

/* The attribute as `property`'s value, one that takes no function, by the property's own grammar. */
void css_hint_parsed(const lxb_dom_element_t *el, const char *name, const char *property, CssHintSink sink, void *ud);

/* The `background` attribute as `background-image`: a non-empty value, encoding-parsed against the element's document. */
void css_hint_background(const lxb_dom_element_t *el, CssHintSink sink, void *ud);

/* The four sides of a border, NULL-ended, in the order top, right, bottom, left. */
extern const char *const CSS_HINT_BORDER_WIDTHS[5];
extern const char *const CSS_HINT_BORDER_STYLES[5];
extern const char *const CSS_HINT_BORDER_COLORS[5];
/* The margins `hspace` and `vspace` set, NULL-ended. */
extern const char *const CSS_HINT_MARGINS_INLINE[3];
extern const char *const CSS_HINT_MARGINS_BLOCK[3];
/* One style on all four sides. */
void css_hint_border_style(const char *style, CssHintSink sink, void *ud);

#endif
