/* A computed value's component values. See css_value_components.h. */
#include <ctype.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_length.h"
#include "core/css/css_value_components.h"
#include "core/json_buf.h"

static void *cc_checked(void *p)
{
    CHECK(p != NULL, "css components: out of memory");
    return p;
}

CssComponent css_component(CssComponentKind kind)
{
    CssComponent c;

    memset(&c, 0, sizeof c);
    c.kind = kind;
    return c;
}

static CssComponent *cc_push(CssComponents *l, CssComponent c)
{
    if (l->n == l->cap) {
        l->cap = l->cap ? l->cap * 2 : 4;
        l->v = cc_checked(realloc(l->v, l->cap * sizeof *l->v));
    }
    l->v[l->n] = c;
    return &l->v[l->n++];
}

static void cc_free(CssComponent *v, size_t n)
{
    size_t i;

    for (i = 0; i < n; i++) {
        free(v[i].text);
        cc_free(v[i].args, v[i].n);
    }
    free(v);
}

void css_components_free(CssComponents *l)
{
    cc_free(l->v, l->n);
    memset(l, 0, sizeof *l);
}

void css_components_add_all(CssComponents *l, const CssComponent *from, size_t n)
{
    size_t i;

    for (i = 0; i < n; i++) css_components_add(l, &from[i]);
}

void css_components_add(CssComponents *l, const CssComponent *c)
{
    CssComponents args = { NULL, 0, 0 };
    CssComponent copy = *c;

    if (c->text != NULL) copy.text = cc_checked(strdup(c->text));
    css_components_add_all(&args, c->args, c->n);
    copy.args = args.v;
    copy.n = args.n;
    cc_push(l, copy);
}

/* ---- the parse ---------------------------------------------------------------------------------------------- */

/* Where the component at `p` ends: a string's quote, a function's closing parenthesis, or the first separator. */
static const char *cc_end(const char *p, const char *end)
{
    int depth = 0;
    char quote = 0;

    for (; p < end; p++) {
        if (*p == '\\' && p + 1 < end) {
            p++;
        } else if (quote != 0) {
            if (*p == quote) quote = 0;
        } else if (*p == '"' || *p == '\'') {
            quote = *p;
        } else if (*p == '(') {
            depth++;
        } else if (*p == ')') {
            depth--;
        } else if (depth == 0 && (*p == ' ' || *p == ',' || *p == '/')) {
            break;
        }
    }
    return p;
}

static bool cc_is_color_function(const char *name, size_t n)
{
    static const char *const NAMES[] = { "rgb", "rgba", "hsl", "hsla", "hwb", "lab", "lch", "oklab", "oklch", "color", "color-mix",
                                         "light-dark" };
    size_t i;

    for (i = 0; i < sizeof NAMES / sizeof NAMES[0]; i++)
        if (strlen(NAMES[i]) == n && strncasecmp(NAMES[i], name, n) == 0) return true;
    return false;
}

/* A length as css_length_serialize writes one: a length in px, a percentage, or §10.13's two-term `calc(P% + Lpx)`. */
static bool cc_length(const char *s, CssComponent *c)
{
    char *end;
    double pct, px;
    char op;

    if (strncmp(s, "calc(", 5) == 0) {
        pct = strtod(s + 5, &end);
        if (end == s + 5 || strncmp(end, "% ", 2) != 0) return false;
        op = end[2];
        if ((op != '+' && op != '-') || end[3] != ' ') return false;
        s = end + 4;
        px = strtod(s, &end);
        if (end == s || strcmp(end, "px)") != 0) return false;
        c->has_pct = c->has_px = true;
        c->pct = pct;
        c->px = op == '+' ? px : -px;
        return true;
    }
    px = strtod(s, &end);
    if (end == s) return false;
    if (strcmp(end, "px") == 0) c->has_px = true;
    else if (strcmp(end, "%") == 0) c->has_pct = true;
    else return false;
    if (c->has_px) c->px = px;
    else c->pct = px;
    return true;
}

static CssComponent cc_one(const char *s, const char *end)
{
    const size_t n = (size_t)(end - s);
    char *text = cc_checked(strndup(s, n)), *after;
    const char *open = memchr(s, '(', n);
    CssComponent c = css_component(CSS_COMPONENT_WORD);

    if (isdigit((unsigned char)s[0]) || strchr("+-.", s[0]) != NULL || strncmp(text, "calc(", 5) == 0) {
        if (cc_length(text, &c)) {
            c.kind = CSS_COMPONENT_LENGTH;
            free(text);
            return c;
        }
        c.v = strtod(text, &after);
        if (after != text && strlen(after) < sizeof c.unit && strspn(after, "abcdefghijklmnopqrstuvwxyz") == strlen(after)) {
            c.kind = CSS_COMPONENT_NUMBER;
            memcpy(c.unit, after, strlen(after) + 1);
            free(text);
            return c;
        }
        c.v = 0;
    } else if (open != NULL && cc_is_color_function(s, (size_t)(open - s))) {
        c.kind = CSS_COMPONENT_COLOR;
    } else if (open != NULL && s[0] != '"' && s[0] != '\'' && end[-1] == ')' && strncasecmp(s, "url(", 4) != 0 &&
               strncasecmp(s, "src(", 4) != 0) {
        CssComponents args;

        css_components_parse(open + 1, (size_t)(end - 1 - (open + 1)), &args);
        text[open - s] = '\0';
        c.kind = CSS_COMPONENT_FUNCTION;
        c.args = args.v;
        c.n = args.n;
    } else if (strcasecmp(text, "currentcolor") == 0) {
        c.kind = CSS_COMPONENT_COLOR;
    }
    c.text = text;
    return c;
}

void css_components_parse(const char *text, size_t len, CssComponents *out)
{
    const char *p = text, *const end = text + len, *e;

    memset(out, 0, sizeof *out);
    while (p < end) {
        if (*p == ' ') {
            p++;
        } else if (*p == ',' || *p == '/') {
            cc_push(out, css_component(*p == ',' ? CSS_COMPONENT_COMMA : CSS_COMPONENT_SLASH));
            p++;
        } else {
            e = cc_end(p, end);
            DCHECKF(e > p, "a computed value holds no component at `%s`", p);
            cc_push(out, cc_one(p, e));
            p = e;
        }
    }
}

/* ---- the text ----------------------------------------------------------------------------------------------- */

static char *cc_text(const CssComponent *c)
{
    char *args, *out;
    size_t n;

    switch (c->kind) {
    case CSS_COMPONENT_WORD:
    case CSS_COMPONENT_COLOR: return cc_checked(strdup(c->text));
    case CSS_COMPONENT_NUMBER: return cc_checked(css_length_serialize_number(c->v + 0.0, c->unit));
    case CSS_COMPONENT_LENGTH:
        return cc_checked(!c->has_pct ? css_length_serialize_px(c->px + 0.0)
                          : !c->has_px ? css_length_serialize_pct(c->pct + 0.0) : css_length_serialize_calc(c->pct, c->px));
    case CSS_COMPONENT_FUNCTION:
        args = css_components_text(c->args, c->n);
        n = strlen(c->text) + strlen(args) + 3;
        out = cc_checked(malloc(n));
        snprintf(out, n, "%s(%s)", c->text, args);
        free(args);
        return out;
    case CSS_COMPONENT_COMMA: return cc_checked(strdup(","));
    case CSS_COMPONENT_SLASH: return cc_checked(strdup("/"));
    }
    CHECK_FAIL("a component value is of no kind css_components_parse makes");
}

char *css_components_text(const CssComponent *v, size_t n)
{
    JsonBuf b;
    size_t i;

    memset(&b, 0, sizeof b);
    json_buf_raw(&b, "");
    for (i = 0; i < n; i++) {
        char *t = cc_text(&v[i]);

        if (i > 0 && v[i].kind != CSS_COMPONENT_COMMA) json_buf_raw(&b, " ");
        json_buf_raw(&b, t);
        free(t);
    }
    return cc_checked(json_buf_take(&b));
}
