/* SVG 2 §13.2's <paint> over its serialized computed text (core/css/css_paint.h). */
#include <string.h>

#include "check.h"
#include "core/css/css_paint.h"

bool css_paint_split(const char *v, CssPaint *out)
{
    static const char OPEN[] = "url(\"";
    const char *end, *rest;

    DCHECK(v != NULL && out != NULL, "a <paint> was split from no text or into nothing");
    memset(out, 0, sizeof *out);
    if (strcmp(v, "none") == 0) { out->kind = CSS_PAINT_NONE; return true; }
    if (strcmp(v, "context-fill") == 0) { out->kind = CSS_PAINT_CONTEXT_FILL; return true; }
    if (strcmp(v, "context-stroke") == 0) { out->kind = CSS_PAINT_CONTEXT_STROKE; return true; }
    if (strncmp(v, OPEN, sizeof OPEN - 1) != 0) {
        out->kind = CSS_PAINT_COLOR;
        out->color = v;
        out->color_len = strlen(v);
        return out->color_len > 0;
    }
    /* The URL ends at the last `")`: a fallback is `none` or a <color>, and neither holds that pair. */
    for (end = NULL, rest = v + sizeof OPEN - 1; (rest = strstr(rest, "\")")) != NULL; rest += 2) end = rest;
    if (end == NULL) return false;
    out->kind = CSS_PAINT_URL;
    out->url = v + sizeof OPEN - 1;
    out->url_len = (size_t)(end - out->url);
    rest = end + 2;
    if (*rest == '\0') return true;
    if (*rest != ' ' || rest[1] == '\0') return false;
    rest++;
    if (strcmp(rest, "none") == 0) {
        out->fallback_none = true;
        return true;
    }
    out->color = rest;
    out->color_len = strlen(rest);
    return true;
}
