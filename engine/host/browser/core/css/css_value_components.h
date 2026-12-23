/* A computed value's text as its component values (css-values-4 §2 "Value Definition Syntax"): the numbers, lengths, colours,
 * keywords and functions css-values-4 §3 "Combining Values" combines pair by pair, and the text of a list of them again. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_VALUE_COMPONENTS_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_VALUE_COMPONENTS_H

#include <stdbool.h>
#include <stddef.h>

typedef enum {
    CSS_COMPONENT_WORD = 1,   /* a keyword, a string, a url() or a function kept whole: `text` */
    CSS_COMPONENT_NUMBER,     /* `v`, with `unit` where it has one that is not of a length (deg, fr) */
    CSS_COMPONENT_LENGTH,     /* a <length-percentage>: `px`, `pct` or both, as `has_px` and `has_pct` say */
    CSS_COMPONENT_COLOR,      /* a computed <color> or `currentcolor`: `text` */
    CSS_COMPONENT_FUNCTION,   /* `text` is its name and `args` its arguments, separators included */
    CSS_COMPONENT_COMMA,
    CSS_COMPONENT_SLASH
} CssComponentKind;

typedef struct CssComponent {
    CssComponentKind     kind;
    char                *text;
    double               v;
    char                 unit[8];
    bool                 has_px, has_pct;
    double               px, pct;
    struct CssComponent *args;
    size_t               n;
} CssComponent;

/* A list of components; the storage is its owner's. */
typedef struct { CssComponent *v; size_t n, cap; } CssComponents;

/* The components of the computed value `text` (`len` bytes). The caller releases them. */
void css_components_parse(const char *text, size_t len, CssComponents *out);
void css_components_free(CssComponents *l);
/* Appends a copy of `c`, or of every component of `from`. */
void css_components_add(CssComponents *l, const CssComponent *c);
void css_components_add_all(CssComponents *l, const CssComponent *from, size_t n);
/* A component with no text, unit or value. */
CssComponent css_component(CssComponentKind kind);

/* The components as CSSOM §6.7.2 "Serializing CSS Values" joins them: a space between two, none before a comma. OWNED. */
char *css_components_text(const CssComponent *v, size_t n);

#endif
