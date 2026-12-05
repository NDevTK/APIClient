/* SVG 2 §13.2 "Specifying paint"'s <paint>, read from the computed text lexbor's fill and stroke rows serialize:
 * `none`, `context-fill`, `context-stroke`, a <color>, or `url("…")` with its fallback (`none` or a <color>) after
 * one space. Every reader of a computed fill or stroke splits it here, so the painter and getComputedStyle read one
 * grammar. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_PAINT_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_PAINT_H

#include <stdbool.h>
#include <stddef.h>

typedef enum {
    CSS_PAINT_NONE,
    CSS_PAINT_CONTEXT_FILL,
    CSS_PAINT_CONTEXT_STROKE,
    CSS_PAINT_COLOR,
    CSS_PAINT_URL
} CssPaintKind;

/* Spans into the split text. `color` is the <color> of a COLOR paint or the fallback colour of a URL paint
   (`color_len` 0 when there is none); `url` is the URL string of a URL paint, and `fallback_none` says its
   fallback is the keyword `none`. */
typedef struct {
    CssPaintKind kind;
    const char  *url;
    size_t       url_len;
    const char  *color;
    size_t       color_len;
    bool         fallback_none;
} CssPaint;

/* Splits computed `<paint>` text `v`. False for text outside the serialized grammar, which a computed value from
   lexbor's row never is. */
bool css_paint_split(const char *v, CssPaint *out);

#endif
