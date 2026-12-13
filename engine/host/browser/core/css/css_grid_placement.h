/* css-grid-1 §8.3 "Line-based Placement: the grid-row-start, grid-column-start, grid-row-end, and grid-column-end
 * properties" and §8.4 "Placement Shorthands: the grid-column, grid-row, and grid-area properties".
 *
 * Lexbor's property registry carries none of the seven, so a declaration reaches the cascade as raw tokens. This
 * component is their grammar in both spellings: a longhand declaration is validated and put in its canonical
 * specified form, and a shorthand declaration is expanded into the same forms when it is collected, so the
 * cascade orders it against its longhands as css-cascade-5 §3 "Shorthand Properties" requires ("A shorthand
 * property sets all of its longhand sub-properties, exactly as if expanded in place"). A value outside the
 * grammar is CSS Syntax's invalid declaration, dropped whole. core/css/css_shorthand.c owns the three table
 * rows; core/css/css_computed_value.h's `css_computed_grid_line` is the computed value layout reads. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_GRID_PLACEMENT_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_GRID_PLACEMENT_H
#include <stdbool.h>
#include <stddef.h>

/* One `<grid-line>`: `auto`, a line (an `<integer>`, a `<custom-ident>`, or both), or a span. */
typedef enum { CSS_GRID_LINE_AUTO = 0, CSS_GRID_LINE_LINE, CSS_GRID_LINE_SPAN } CssGridLineKind;

typedef struct {
    CssGridLineKind kind;
    bool  has_integer;
    long  integer;   /* when `has_integer` and `math` is NULL */
    char *math;      /* owned: an `<integer>` math function, specified; computed-value time resolves it */
    char *name;      /* owned: the `<custom-ident>`, unescaped; NULL for none */
} CssGridLine;

/* §8.4's longhands, each list in its shorthand's own order: `grid-area` sets row-start, column-start, row-end,
   column-end; `grid-row` and `grid-column` set start, then end. */
#define CSS_GRID_AREA_N 4
extern const char *const CSS_GRID_AREA_LONGHANDS[CSS_GRID_AREA_N];
extern const char *const CSS_GRID_ROW_LONGHANDS[2];
extern const char *const CSS_GRID_COLUMN_LONGHANDS[2];

/* The `n` bytes at `v` as one `<grid-line>` into `*out`; false, with `*out` at `auto`, for text outside §8.3's
   grammar. `*out` owns its strings: css_grid_line_free. */
bool css_grid_line_parse(const char *v, size_t n, CssGridLine *out);
void css_grid_line_free(CssGridLine *l);

/* `l` in §8.3's canonical order, "per grammar": `span`, the integer, the name, with a span's integer 1 beside a
   name omitted as Chrome 155.0.8059.84 omits it (css19-chrome/gp2: `span 1 a` reads back `span a`). A
   `computed` line writes its integer in Chrome's six-significant-digit number form (gp5: `1234567` computes to
   `1.23457e+06`); a specified one writes it whole. OWNED. */
char *css_grid_line_serialize(const CssGridLine *l, bool computed);

/* Whether `l` is a lone `<custom-ident>`, the form §8.3 first matches against a named area's edge and §8.4
   copies into an omitted longhand. */
bool css_grid_line_is_custom_ident(const CssGridLine *l);

/* The specified value `shorthand: value` gives `longhand`, for `shorthand` one of §8.4's three. OWNED. NULL for a
   longhand the shorthand does not set and for a value outside its grammar. */
char *css_grid_placement_component(const char *shorthand, const char *value, const char *longhand);

/* CSSOM §6.7.2's serialization of a hypothetical `shorthand` declaration from its longhands' canonical values, in
   the shorthand's own longhand order: each trailing value §8.4 would restore when omitted is omitted. OWNED. */
char *css_grid_placement_value(const char *shorthand, const char *const *values);

/* Whether this component owns `longhand`'s value grammar: §8.3's four. */
bool css_grid_placement_validates_longhand(const char *longhand);

/* The specified value `longhand: value` gives `longhand`, in canonical form, or NULL for a value outside its
   grammar. `longhand` must be one of §8.3's four (asserted). OWNED. */
char *css_grid_placement_longhand_value(const char *longhand, const char *value);

#endif
