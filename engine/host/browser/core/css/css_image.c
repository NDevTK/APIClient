/* CSS Images 3 §2 "Image Values: the <image> type"'s `<url> | <gradient>`, with `<gradient>` read at
   css-images-4 §3 "Gradients" — see css_image.h for why it is a component of its own, and for why the two
   levels sit side by side in it. */
#include <ctype.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>
#include <lexbor/css/css.h>

#include "check.h"
#include "core/css/css_gradient.h"
#include "core/css/css_image.h"
#include "core/css/css_value_parse.h"

/* A CSS keyword comparison over a span. CSS Syntax §4 makes an ident and a function name ASCII
   case-insensitive, and a declaration lexbor's registry does not type arrives as the author's own bytes. */
static bool img_word_is(const char *w, size_t n, const char *kw)
{
    size_t i;

    for (i = 0; i < n; i++)
        if (kw[i] == '\0' || (char)tolower((unsigned char)w[i]) != kw[i]) return false;
    return kw[n] == '\0';
}

static void img_trim(const char **s, size_t *n)
{
    while (*n > 0 && isspace((unsigned char)(*s)[0])) { (*s)++; (*n)--; }
    while (*n > 0 && isspace((unsigned char)(*s)[*n - 1])) (*n)--;
}

/* CSS Syntax §4's FUNCTION TOKEN, split into its name and its arguments. False for a component value that is
   not one, which for §2's purposes is the whole answer: `<image>` has no keyword arm and no bare-ident arm. */
static bool img_function(const char *text, size_t len, const char **name, size_t *name_len,
                         const char **args, size_t *args_len)
{
    size_t i;

    if (len < 3 || text[len - 1] != ')') return false;
    for (i = 0; i < len; i++)
        if (text[i] == '(') break;
    if (i == 0 || i > len - 2) return false;
    *name = text;
    *name_len = i;
    *args = text + i + 1;
    *args_len = len - i - 2;
    return true;
}

/* css-values-4 §4.5 "Resource Locators: the <url> type":
     <url> = <url()> | <src()>
     <url()> = url( <string> <url-modifier>* ) | <url-token>
     <src()> = src( <string> <url-modifier>* )
   THE `url()` ARM IS ACCEPTED WHOLE and that is the grammar rather than a shortcut: §4.5.3 "URL Modifiers"
   says "this specification does not define any <url-modifier>s" and makes one "either an <ident> or a
   functional notation", so every balanced argument list matches; and the unquoted form is a `<url-token>`,
   which CSS Syntax 3 §4.3.6 "Consume a url token" has already decided by the time a declaration's text exists
   — a `url(` holding an unescaped paren, quote or space never arrives as one component value.
   `src()` HAS NO url-token ARM, so its first argument must be a `<string>`, or the `var()` §4.5's own example
   uses ("background: src(var(--foo))") which substitutes before this grammar is applied. */
static bool img_url(const char *name, size_t name_len, const char *args, size_t args_len)
{
    if (img_word_is(name, name_len, "url")) return true;
    if (!img_word_is(name, name_len, "src")) return false;
    img_trim(&args, &args_len);
    if (args_len == 0) return false;
    if (args[0] == '"' || args[0] == '\'') return true;
    return args[args_len - 1] == ')' && memchr(args, '(', args_len) != NULL;
}

CssImageKind css_image_kind(const char *text, size_t len)
{
    const char *name, *args;
    size_t name_len, args_len;
    CssGradientSyntax g;

    DCHECK(text != NULL, "css-images-3 §2's <image> was asked about a NULL component value");
    img_trim(&text, &len);
    if (!img_function(text, len, &name, &name_len, &args, &args_len)) return CSS_IMAGE_NOT_AN_IMAGE;
    if (img_url(name, name_len, args, args_len)) return CSS_IMAGE_URL;
    /* css-images-4 §3 "Gradients"'s six notations are core/css/css_gradient.h's grammar. A gradient name whose
       arguments do not match is not an `<image>`, and no other arm below names it. */
    if (css_gradient_parse(text, len, &g)) {
        css_gradient_syntax_free(&g);
        return CSS_IMAGE_GRADIENT;
    }
    if (img_word_is(name, name_len, "image") || img_word_is(name, name_len, "image-set") ||
        img_word_is(name, name_len, "cross-fade") || img_word_is(name, name_len, "element"))
        DFAIL("a component value names one of css-images-4 §2 \"2D Image Values: the <image> type\"'s FOUR "
              "extra arms — `<image()>`, `<image-set()>`, `<cross-fade()>` or `<element()>` — which "
              "css-images-3 §2's `<image> = <url> | <gradient>` does not have. Each is a real production with "
              "its own section in css-images-4, and each is a value a page can legitimately write, so "
              "refusing it here DROPS a valid declaration rather than reporting a gap. BUILD the arm the "
              "crash names; `image-set()` is the one a real page reaches first, since it is how a bundle "
              "ships a 2x asset");
    return CSS_IMAGE_NOT_AN_IMAGE;
}

char *css_image_url(const char *text, size_t len)
{
    const lxb_css_rule_declaration_t *d;
    CssValueParse vp;
    char *out = NULL;

    img_trim(&text, &len);
    /* SVG 2 §13.2's <paint> is the registry row whose value is one <url> and which keeps it decoded. */
    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_FILL, text, len);
    if (d != NULL && d->u.fill->type == LXB_CSS_VALUE__URL) {
        out = lexbor_malloc(d->u.fill->url.length + 1);
        CHECK(out != NULL, "css-images: OOM copying an image's url");
        memcpy(out, d->u.fill->url.data, d->u.fill->url.length);
        out[d->u.fill->url.length] = '\0';
    }
    css_value_parse_end(&vp);
    return out;
}

/* css_image.h's one-walk paragraph, as code: this is an INEQUALITY over the kind and not a second scan of the
   same component value, so no state of the program can make the two answers disagree and there is nothing here
   for an assert to stand on. The walk that used to live in this body is the one above, unchanged except for
   what it returns. */
bool css_image_is_image(const char *text, size_t len)
{
    return css_image_kind(text, len) != CSS_IMAGE_NOT_AN_IMAGE;
}
