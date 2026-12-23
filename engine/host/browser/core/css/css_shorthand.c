/* CSS Cascade §Shorthand Properties — see css_shorthand.h for why the expansion is here and not in lexbor. */
#include <ctype.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_animation_shorthand.h"
#include "core/css/css_transition_shorthand.h"
#include "core/css/css_background_shorthand.h"
#include "core/css/css_mask_shorthand.h"
#include "core/css/css_basic_shape.h"
#include "core/css/css_color.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_clip.h"
#include "core/css/css_contain.h"
#include "core/css/css_contain_intrinsic_size.h"
#include "core/css/css_container.h"
#include "core/css/css_cursor.h"
#include "core/css/css_aspect_ratio.h"
#include "core/css/css_font_settings.h"
#include "core/css/css_position_value.h"
#include "core/css/css_scroll_offset.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_text_size_adjust.h"
#include "core/css/css_zoom.h"
#include "core/css/css_user_select.h"
#include "core/css/css_touch_action.h"
#include "core/css/css_scrollbar.h"
#include "core/css/css_shadow.h"
#include "core/css/css_filter.h"
#include "core/css/css_font_shorthand.h"
#include "core/css/css_grid_placement.h"
#include "core/css/css_grid_template.h"
#include "core/css/css_image.h"
#include "core/css/css_keyword.h"
#include "core/css/css_length.h"
#include "core/css/css_pending_substitution.h"
#include "core/css/css_property_id.h"
#include "core/css/css_component_value.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_value_parse.h"
#include "core/css/css_var.h"
#include "solver/reclaim.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */
#include <lexbor/css/css.h>

static char *css_sh_strdup(const char *s)
{
    char *out = reclaim_strdup(s);
    CHECK(out != NULL, "cssom: OOM expanding a shorthand — a dropped component would read as undeclared");
    return out;
}

/* One component value of a shorthand, copied out of the serialized declaration. OWNED. */
static char *css_sh_dupn(const char *s, size_t n)
{
    char *out = lexbor_malloc(n + 1);

    CHECK(out != NULL, "cssom: OOM copying a shorthand component — a dropped one would read as undeclared, "
                       "which is the property's INITIAL value and a different number");
    memcpy(out, s, n);
    out[n] = '\0';
    return out;
}

/* A CSS keyword comparison. CSS Syntax §4 makes an ident ASCII case-insensitive, and lexbor serializes a
   token as the author wrote it, so `HIDDEN` and `hidden` arrive here as different bytes and are one value.
   `kw` is the CANONICAL (lower-case) spelling, which is what CSSOM serializes back out. */
static bool css_word_is(const char *w, size_t n, const char *kw)
{
    size_t i;

    for (i = 0; i < n; i++)
        if (kw[i] == '\0' || (char)tolower((unsigned char)w[i]) != kw[i]) return false;
    return kw[n] == '\0';
}

int css_shorthand_components(const char *v, const char **w, size_t *len, int max)
{
    DCHECK(v != NULL, "a shorthand's component values were asked for with no value");
    return css_component_values(v, strlen(v), w, len, max);
}

int css_comma_list_items(const char *text, char ***items)
{
    size_t len = strlen(text), pos = 0, n;
    const char *item;
    int k = 0, cap = 0;

    *items = NULL;
    while (css_comma_list_next(text, len, &pos, &item, &n)) {
        while (n && isspace((unsigned char)*item)) { item++; n--; }
        while (n && isspace((unsigned char)item[n - 1])) n--;
        if (k == cap) {
            cap = cap ? 2 * cap : 8;
            *items = realloc(*items, (size_t)cap * sizeof **items);
            CHECK(*items != NULL, "OOM splitting a comma-separated list");
        }
        (*items)[k] = malloc(n + 1);
        CHECK((*items)[k] != NULL, "OOM copying a comma-separated list's item");
        memcpy((*items)[k], item, n);
        (*items)[k++][n] = '\0';
    }
    return k;
}

void css_comma_list_free(char **items, int n)
{
    int i;

    for (i = 0; i < n; i++) free(items[i]);
    free(items);
}

bool css_shorthand_string(const char *w, size_t n)
{
    char q;
    size_t i;

    DCHECK(w != NULL,
           "css-values-4 §4.4's `<string>` production was asked about a NULL span — a component value is a span "
           "inside the declaration it was split out of, and an absent pointer is a caller that lost it");
    if (n < 2) return false;
    q = w[0];
    if (q != '"' && q != '\'') return false;
    if (w[n - 1] != q) return false;
    for (i = 1; i + 1 < n; i++) {
        if (w[i] == '\\') {
            /* THE CLOSING QUOTE IS NOT THE END WHERE AN ESCAPE REACHES IT: a span of `"a\"` is §4.3.5's
               `<bad-string-token>`, because the escape consumes the quote and the string never closes. */
            if (i + 2 >= n) return false;
            i++;
            continue;
        }
        /* css-values-4 §4.4: "Double quotes cannot occur inside double quotes, unless escaped ... Analogously for
           single quotes", and §4.3.5 ends a string at a newline with a `<bad-string-token>`. §3.3 "Preprocessing the
           input stream" is why all three spellings of a newline are refused and not only U+000A: it folds CR,
           FF and CRLF to one LF, so each of them IS a newline wherever a declaration's raw bytes are read. */
        if (w[i] == q || w[i] == '\n' || w[i] == '\r' || w[i] == '\f') return false;
    }
    return true;
}

#define CSS_SH_N(a) (sizeof(a) / sizeof((a)[0]))

/* The CANONICAL spelling of the keyword `w` in `set`, or NULL when it is none of them — which is how each of
   the grammars below both VALIDATES a component and lower-cases it for CSSOM to serialize back. */
static const char *css_sh_keyword(const char *const *set, unsigned n, const char *w, size_t len)
{
    unsigned i;

    for (i = 0; i < n; i++)
        if (css_word_is(w, len, set[i])) return set[i];
    return NULL;
}

/* The same answer over a core/css/css_keyword.h set, for a longhand whose `Value:` line is a row of
   core/css/css_property_id.h's table: the grammar the computed value is typed by is the one parsed here. */
static const char *css_sh_keyword_in(CssKeywordSet set, const char *w, size_t len)
{
    CssKeyword k = css_keyword_of(w, len);

    return css_keyword_set_has(set, k) ? css_keyword_name(k) : NULL;
}

bool css_shorthand_number(const char *w, size_t n, double *out)
{
    char buf[64];
    char *end = NULL;
    size_t i;

    DCHECK(w != NULL && out != NULL,
           "css-values-4 §5.3's `<number>` production was asked about a NULL span, or with nowhere to report "
           "the value — a component value is a span inside the declaration it was split out of, and an absent "
           "pointer is a caller that lost it");
    /* §5.3's OWN SPELLING IS THE FILTER, and it runs BEFORE the conversion rather than after it: `strtod` is a
       C production, so it accepts `0x10`, `inf` and `nan` — three spans §5.3 does not admit and each of which
       would otherwise reach a property's `Value:` line as a number nobody wrote. What §5.3 permits is decimal
       digits, ONE dot, an `e`/`E` exponent and a leading sign, and the whole-span conversion below is what
       refuses the malformed arrangements of those characters (`1e`, `1.2.3`, `+`). */
    if (n == 0 || n >= sizeof buf) return false;
    for (i = 0; i < n; i++) {
        char c = w[i];

        if (!(c >= '0' && c <= '9') && c != '.' && c != 'e' && c != 'E' && c != '+' && c != '-') return false;
    }
    memcpy(buf, w, n);
    buf[n] = '\0';
    *out = strtod(buf, &end);
    return end != NULL && *end == '\0';
}

/* IS THIS COMPONENT VALUE A `<length>` — OR A `<length-percentage>` — THAT CSS ACTUALLY ADMITS, asked HERE
   because for the properties this file owns the grammar of, this is THE ONLY CHECK THERE IS.
 *
 * WHY core/css/css_length.h's PREDICATE IS NOT THAT QUESTION, AND WHY THAT IS NOT A BUG IN IT. Its own header
 * says what it does: it hands the span to `strtod` and "leaves the refusal of what CSS does not admit to the
 * parse that later ASSERTS it". That is exactly the right split for a value LEXBOR HAS ALREADY TYPED, which is
 * every length-valued property in its registry — `width`, `margin-*`, `font-size`, `line-height` — because
 * lexbor's own `<length-percentage>` grammar has already refused a bare non-zero number before the cascade
 * sees it, so the assert can only ever fire on this engine's own logic. IT IS THE WRONG SPLIT FOR THE FIVE
 * PROPERTIES LEXBOR'S REGISTRY DOES NOT CARRY AND THIS FILE VALIDATES — the four `border-*-width` longhands
 * and `border-spacing` — because for those there is nothing in front of this grammar at all: lexbor turns a
 * property it has no id for into a `__CUSTOM` declaration carrying the RAW value, and it arrives here
 * unjudged.
 *
 * WHAT THAT COST, WHICH IS WHY THIS IS A SHARED ENTRY AND NOT A LINE AT ONE SITE. `strtod` reads three spans
 * CSS does not admit — a bare non-zero number, `inf`/`nan`/`Infinity`, and a hexadecimal literal — so
 * `border-width: 2`, `border-top-width: Infinity` and `border-spacing: 0x10` were each ADMITTED by the grammar
 * and then ABORTED core/css/css_length.c's parse, which asserts the unitless number is zero. Every one of
 * those is an ordinary authoring mistake in a STRANGER'S stylesheet, or the result of `el.style.borderWidth =
 * n` with a number in `n` — the commonest way a real bundle writes a length — and CLAUDE.md is unambiguous
 * that a `DCHECK` may stand only on a value this codebase COMPUTED. A page's own typo may not be this
 * engine's assertion mechanism. The right answer is the one CSS Syntax §2.2 "Error Handling" already gives:
 * "the user agent checks it against its expected grammar. If it does not match the grammar" it is ignored.
 *
 * AND IT IS ONE ENTRY BECAUSE THE FILE ALREADY HELD THE ANSWER ONCE. `flex_take_basis` reasoned this out for
 * `flex-basis` — the third property here with no lexbor grammar in front of it — and wrote the test inline,
 * where it protected that one caller and nothing else. Two more sites asked the same question the same wrong
 * way, which is what happens to a right answer kept at its own site, so the answer moves here and the three
 * callers ROUTE to it rather than each carrying a copy.
 *
 * THE TWO SENTENCES IT IS MADE OF, and each is asked of a different part of the span:
 *   css-values-4 §5.4 "Numbers with Units: dimension values" — "When written literally, a dimension is a
 *   number immediately followed by a unit identifier, which is an identifier." So a literal `<length>` splits
 *   into a `<number>` and a UNIT at the first code point that cannot continue the number, and BOTH halves are
 *   then asked of the entry that owns them: `css_shorthand_number` for §5.3's spelling (which is what refuses
 *   `inf`, `nan` and `0x10`, since none of them is that spelling) and core/css/css_length.h's unit table for
 *   the identifier. Neither is re-derived here.
 *   css-values-4 §6 "Distance Units: the <length> type" — the unit may be omitted only for zero. So a span
 *   that is WHOLLY a number is a `<length>` exactly when it is zero, which is the arm that refuses
 *   `border-width: 2` while leaving `border-width: 0` the valid declaration every browser accepts.
 * A MATH FUNCTION IS THE OTHER SPELLING §5.4 ADMITS and is not a literal dimension at all, so it is handed to
 * the wide predicate, which type-checks it through core/css/css_math.h — the one judgement this entry has no
 * business making a second time. */
bool css_shorthand_length(const char *w, size_t n, bool percentage_too, size_t *number_n)
{
    size_t k = 0;
    double v;

    DCHECK(number_n != NULL, "a length component was split with nowhere to put its number's length");
    *number_n = 0;
    if (n == 0) return false;
    /* §5.4's other spelling. The `(` is CSS Syntax's own one-character difference between a FUNCTION and an
       IDENT, which is the same test core/css/css_length.c makes at the same fork and for the same reason. */
    if (memchr(w, '(', n) != NULL) {
        char *probe = css_sh_dupn(w, n);
        bool ok = percentage_too ? css_length_is_length_percentage(probe) : css_length_is_length(probe);

        free(probe);
        return ok;
    }
    /* §5.4's split. The exponent's own `e` is why the scan does not simply stop at the first letter: `1e2px`
       is a dimension whose number is `1e2`, and a unit is never reached by treating that `e` as one. */
    while (k < n && ((w[k] >= '0' && w[k] <= '9') || w[k] == '.' || w[k] == '+' || w[k] == '-')) k++;
    if (k < n && (w[k] == 'e' || w[k] == 'E')) {
        size_t q = k + 1;

        if (q < n && (w[q] == '+' || w[q] == '-')) q++;
        if (q < n && w[q] >= '0' && w[q] <= '9') {
            while (q < n && w[q] >= '0' && w[q] <= '9') q++;
            k = q;
        }
    }
    if (!css_shorthand_number(w, k, &v)) return false;
    *number_n = k;
    if (k == n) return v == 0.0;                        /* §6: the unit is optional only for zero */
    /* §5.5 "Percentages: the <percentage> type" is a SIBLING production of §6's `<length>` and never one, so
       it is admitted only where the caller's own grammar writes `<length-percentage>`. */
    if (percentage_too && n - k == 1 && w[k] == '%') return true;
    return css_length_is_length_unit(w + k, n - k);
}

char *css_shorthand_length_specified(const char *w, size_t n, bool percentage_too, lxb_css_number_form_t form)
{
    char unit[16];
    size_t k, u;
    double v;

    if (!css_shorthand_length(w, n, percentage_too, &k)) return NULL;
    if (k == 0)
        return css_math_specified_serialize(w, n, percentage_too ? LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE
                                                                 : LXB_CSS_MATH_PRODUCTION_LENGTH,
                                            form);
    if (k == n) return css_sh_strdup("0px");
    if (!css_shorthand_number(w, k, &v)) DFAIL("a length the grammar admitted has a number that does not parse");
    DCHECK(n - k < sizeof unit, "a CSS length unit is longer than every unit css-values-4 §6 names");
    for (u = 0; u < n - k && u < sizeof unit - 1; u++)
        unit[u] = (char)((w[k + u] >= 'A' && w[k + u] <= 'Z') ? w[k + u] - 'A' + 'a' : w[k + u]);
    unit[u] = '\0';
    return css_length_serialize_number_in(v, unit, form);
}

static bool sh_length_component(const char *w, size_t n, bool percentage_too)
{
    size_t k;

    return css_shorthand_length(w, n, percentage_too, &k);
}

/* CSS 2.1 §8.3's four-side rotation, which css-backgrounds-3 states for `border-width`, `border-style` and
   `border-color` and css-position-3 §3.2 for `inset`: "If there is only one component value, it applies to all
   sides. If there are two values, the top and bottom … are set to the first value and the right and left … to
   the second. If there are three values, the top is set to the first value, the left and right are set to the
   second, and the bottom is set to the third. If there are four values, they apply to the top, right, bottom,
   and left, respectively." One row per component count, four columns in the longhands' own order. `margin`
   and `padding` are lexbor registry rows, whose longhand callback applies the same rotation. */
static const int SIDE_OF[5][4] = {
    { -1, -1, -1, -1 },   /* 0 components: not a declaration */
    {  0,  0,  0,  0 },   /* 1: all four sides */
    {  0,  1,  0,  1 },   /* 2: top/bottom, then right/left */
    {  0,  1,  2,  1 },   /* 3: top, then right/left, then bottom */
    {  0,  1,  2,  3 },   /* 4: top, right, bottom, left */
};

/* The four sides in the order every four-side rule in CSS states them, which is also the order of SIDE_OF's
   columns and the order `border-width: 1px 2px 3px 4px` assigns. */
static const char *const SIDES[] = { "top", "right", "bottom", "left" };

/* The sides a border longhand names: the four physical ones in SIDES' order, then css-logical-1 §4.5's flow-relative
   ones, a block and an inline pair, each start then end. */
#define BORDER_SIDE_PHYSICAL 4
static const char *const BORDER_SIDES[] = {
    "top", "right", "bottom", "left", "block-start", "block-end", "inline-start", "inline-end",
};

/* The border group names its longhands `border-<side>-<part>` — the side in the MIDDLE, which is why the
   function above does not answer for them and why `border-width`'s rotation and `border-top`'s triple are
   both indexed through this one. -1 when `longhand` is not `border-<side>-<part>` for this `part`. */
static int border_side_index(const char *longhand, const char *part)
{
    static const char PFX[] = "border-";
    const char *p = longhand;
    unsigned i;

    if (strncmp(p, PFX, sizeof PFX - 1) != 0) return -1;
    p += sizeof PFX - 1;
    for (i = 0; i < CSS_SH_N(BORDER_SIDES); i++) {
        size_t n = strlen(BORDER_SIDES[i]);

        if (strncmp(p, BORDER_SIDES[i], n) == 0 && p[n] == '-' && strcmp(p + n + 1, part) == 0) return (int)i;
    }
    return -1;
}

/* ---- css-position-3 §3.2's `inset`, `inset-block` and `inset-inline`, and css-logical-1 §4.2's `margin-block`
 * and `margin-inline` and §4.4's `padding-block` and `padding-inline` --------------------------------------
 *
 * Each is a multiplier over ONE longhand's `Value:` line (`<'top'>`, `<'margin-top'>`, `<'padding-top'>`), and
 * every longhand they set is a lexbor registry row, so a component is parsed by that longhand's own registry
 * grammar and serialized as a declaration of it would be. `css_shorthand_validates_longhand` answers false for
 * all of them: the registry is their one grammar. */
static const char *const LH_INSET_BLOCK[]    = { "inset-block-start",    "inset-block-end"    };
static const char *const LH_INSET_INLINE[]   = { "inset-inline-start",   "inset-inline-end"   };
static const char *const LH_MARGIN_BLOCK[]   = { "margin-block-start",   "margin-block-end"   };
static const char *const LH_MARGIN_INLINE[]  = { "margin-inline-start",  "margin-inline-end"  };
static const char *const LH_PADDING_BLOCK[]  = { "padding-block-start",  "padding-block-end"  };
static const char *const LH_PADDING_INLINE[] = { "padding-inline-start", "padding-inline-end" };
/* css-logical-1 §4.5's flow-relative border shorthands: a part of an axis's two sides, a side's three parts, and an axis's
   six longhands by part. */
static const char *const LH_BORDER_BLOCK_WIDTH[] = { "border-block-start-width", "border-block-end-width" };
static const char *const LH_BORDER_BLOCK_STYLE[] = { "border-block-start-style", "border-block-end-style" };
static const char *const LH_BORDER_BLOCK_COLOR[] = { "border-block-start-color", "border-block-end-color" };
static const char *const LH_BORDER_BLOCK_START[] = {
    "border-block-start-width", "border-block-start-style", "border-block-start-color",
};
static const char *const LH_BORDER_BLOCK_END[] = {
    "border-block-end-width", "border-block-end-style", "border-block-end-color",
};
static const char *const LH_BORDER_BLOCK[] = {
    "border-block-start-width", "border-block-end-width", "border-block-start-style", "border-block-end-style",
    "border-block-start-color", "border-block-end-color",
};
static const char *const LH_BORDER_INLINE_WIDTH[] = { "border-inline-start-width", "border-inline-end-width" };
static const char *const LH_BORDER_INLINE_STYLE[] = { "border-inline-start-style", "border-inline-end-style" };
static const char *const LH_BORDER_INLINE_COLOR[] = { "border-inline-start-color", "border-inline-end-color" };
static const char *const LH_BORDER_INLINE_START[] = {
    "border-inline-start-width", "border-inline-start-style", "border-inline-start-color",
};
static const char *const LH_BORDER_INLINE_END[] = {
    "border-inline-end-width", "border-inline-end-style", "border-inline-end-color",
};
static const char *const LH_BORDER_INLINE[] = {
    "border-inline-start-width", "border-inline-end-width", "border-inline-start-style", "border-inline-end-style",
    "border-inline-start-color", "border-inline-end-color",
};
/* css-scroll-snap-1 §4.2's and §5.1's six, each "exactly as the padding property does for its longhands"; the longhands are
   core/css/css_scroll_offset.h's. */
static const char *const LH_SCROLL_MARGIN[] = {
    "scroll-margin-top", "scroll-margin-right", "scroll-margin-bottom", "scroll-margin-left",
};
static const char *const LH_SCROLL_MARGIN_BLOCK[]  = { "scroll-margin-block-start",  "scroll-margin-block-end"  };
static const char *const LH_SCROLL_MARGIN_INLINE[] = { "scroll-margin-inline-start", "scroll-margin-inline-end" };
static const char *const LH_SCROLL_PADDING[] = {
    "scroll-padding-top", "scroll-padding-right", "scroll-padding-bottom", "scroll-padding-left",
};
static const char *const LH_SCROLL_PADDING_BLOCK[]  = { "scroll-padding-block-start",  "scroll-padding-block-end"  };
static const char *const LH_SCROLL_PADDING_INLINE[] = { "scroll-padding-inline-start", "scroll-padding-inline-end" };

/* css-overscroll-1 §4.1's `overscroll-behavior`, "overscroll-behavior-x and overscroll-behavior-y in that order". */
static const char *const LH_OVERSCROLL[] = { "overscroll-behavior-x", "overscroll-behavior-y" };

/* css-sizing-4 §5.1's `contain-intrinsic-size`: "The first value represents the 'contain-intrinsic-width' value, and the
   second represents the 'contain-intrinsic-height' value." */
static const char *const LH_CONTAIN_INTRINSIC[] = { "contain-intrinsic-width", "contain-intrinsic-height" };

/* The keyword set of a longhand whose whole value is one keyword and which lexbor's registry does not carry, or carries with
   other keywords than Chrome's. */
static bool css_sh_own_keyword_longhand(const char *longhand, CssKeywordSet *set)
{
    if (strncmp(longhand, "overscroll-behavior-", 20) == 0) *set = CSS_KEYWORDS_OVERSCROLL_BEHAVIOR;
    else if (strcmp(longhand, "content-visibility") == 0) *set = CSS_KEYWORDS_CONTENT_VISIBILITY;
    else if (strcmp(longhand, "text-anchor") == 0) *set = CSS_KEYWORDS_TEXT_ANCHOR;
    else if (strcmp(longhand, "dominant-baseline") == 0) *set = CSS_KEYWORDS_DOMINANT_BASELINE;
    else if (strcmp(longhand, "alignment-baseline") == 0) *set = CSS_KEYWORDS_ALIGNMENT_BASELINE_DECLARED;
    else return false;
    return true;
}

bool css_shorthand_is_own_keyword(const char *longhand, const char *value)
{
    CssKeywordSet set;
    const char *w[1];
    size_t wl[1];

    return css_sh_own_keyword_longhand(longhand, &set) && css_shorthand_components(value, w, wl, 1) == 1 &&
           css_sh_keyword_in(set, w[0], wl[0]) != NULL;
}

/* Component `w` (`n` bytes) as registry longhand `longhand`'s specified value, numbers in `form`, or NULL where
   its grammar refuses it. A CSS-wide keyword is a whole value (css-cascade-5 §3 "Shorthand Properties") and
   never a component, though the longhand's own grammar admits it. OWNED. */
static char *registry_component(const char *longhand, const char *w, size_t n, lxb_css_number_form_t form)
{
    const lxb_css_entry_data_t *e = lxb_css_property_by_name((const lxb_char_t *)longhand, strlen(longhand));
    const lxb_css_rule_declaration_t *d;
    CssValueParse vp;
    char *out = NULL, *word;

    DCHECKF(e != NULL, "`%s` is set by a registry-component shorthand and is no lexbor registry row", longhand);
    word = css_sh_dupn(w, n);
    if (css_wide_keyword(word)) {
        free(word);
        return NULL;
    }
    free(word);
    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, e->unique, w, n);
    if (d != NULL) out = css_value_parse_serialize(&vp, d->u.user, e->unique, form);
    css_value_parse_end(&vp);
    return out;
}

/* css-backgrounds-3 §3.4's OTHER HALF, which its own prose states outright: "The border shorthand also resets
   border-image to its initial value." That is not a footnote here — CSSOM §6.6 re-forms a shorthand only when
   EVERY longhand it sets is present in the block, so a `border` that did not set these five would be a
   shorthand no declaration block could ever put back together, and `border: 1px solid red` would read back out
   of `cssText` as three separate four-side shorthands. "Resets" means the value is the same whatever the
   border's own value is; the declaration still has to be VALID first, which §3.4's own grammar decides. */
static const char *const BORDER_IMAGE_LONGHANDS[] = {
    "border-image-source", "border-image-slice", "border-image-width",
    "border-image-outset", "border-image-repeat",
};
/* css-backgrounds-3 §6.1 through §6.5's `Initial:` lines, in that same order. */
static const char *const BORDER_IMAGE_INITIAL[] = { "none", "100%", "1", "0", "stretch" };

static int border_image_index(const char *longhand)
{
    unsigned i;

    for (i = 0; i < sizeof(BORDER_IMAGE_LONGHANDS) / sizeof(BORDER_IMAGE_LONGHANDS[0]); i++)
        if (strcmp(BORDER_IMAGE_LONGHANDS[i], longhand) == 0) return (int)i;
    return -1;
}

const char *css_shorthand_unsupported_value(const char *longhand)
{
    int i = border_image_index(longhand);

    return i >= 0 && cssom_supported_css_property_named(longhand) == NULL ? BORDER_IMAGE_INITIAL[i] : NULL;
}

/* css-backgrounds-3 §3.4's THREE TERMS, in the order its `<line-width> || <line-style> || <color>` states
   them, with the INITIAL VALUE each longhand takes when the shorthand's value omits it — §3.3's `medium`,
   §3.2's `none` and §3.1's `currentcolor`. The initial is load-bearing rather than decorative: CSS Cascade
   §Shorthand Properties says a shorthand "sets all of its longhand sub-properties, exactly as if expanded in
   place" and that "each missing sub-property is assigned its initial value", so `border: solid` sets
   `border-top-width` to `medium` — and answering NULL for it would let a `border-width: 5px` from an earlier
   declaration survive a later `border: solid` the cascade says overrode it. */
static const char *const BORDER_PARTS[] = { "width", "style", "color" };
static const char *const BORDER_PART_INITIAL[] = { "medium", "none", "currentcolor" };
/* THE FOUR-SIDE SHORTHAND OF EACH PART, indexed the same way — §3.3's `border-width`, §3.2's `border-style` and
   §3.1's `border-color`, each `<its component>{1,4}` over the same rotation. css_shorthand_init asserts that
   each one's recorded longhand list IS the four `border-<side>-<part>`, so the three tables cannot drift. */
static const char *const BORDER_PART_SHORTHAND[] = { "border-width", "border-style", "border-color" };

/* ---- css-inline-3 §4.2 "Transverse Box Alignment: the vertical-align property" -----------------------------
 *
 * `vertical-align` IS A SHORTHAND IN THIS ENGINE, AND THAT IS A FACT ABOUT THE VENDORED PARSER RATHER THAN A
 * CHOICE. CSS 2.2 §10.8 "Line height calculations: the 'line-height' and 'vertical-align' properties" defines
 * it as a longhand whose value is `baseline | sub | super | top | text-top | middle | bottom | text-bottom |
 * <percentage> | <length>`; css-inline-3 §4.2 redefines it as `[ first | last ] || <'alignment-baseline'> ||
 * <'baseline-shift'>`, a shorthand over three longhands the module states separately (§4.2.1 "Alignment
 * Baseline Source: the baseline-source longhand", §4.2.2 "Alignment Baseline Type: the alignment-baseline
 * longhand", §4.2.3 "Post-Alignment Shift: the baseline-shift longhand"). Lexbor's property registry carries
 * ALL FOUR names, its `vertical-align` state machine is §4.2's `||` and stores into an `alignment` and a
 * `shift` sub-value, and its serializer writes those two back in the grammar's own order — so §4.2 is the
 * grammar a declaration in this engine has actually been through, and CSS 2.2's ten-value list is a production
 * nothing here parses. Every CSS 2.1 value still reaches a longhand: `baseline`, `middle`, `text-top` and
 * `text-bottom` are §4.2.2's, and `sub`, `super`, `top`, `bottom`, a `<length>` and a `<percentage>` are
 * §4.2.3's.
 *
 * WHICH MEANS THE COMPUTED VALUE IS THE LONGHANDS' AND NOT THIS PROPERTY'S, and the two specs disagree about
 * it in the one way that matters. CSS 2.2 §10.8 gives `vertical-align` "for <percentage> and <length> the
 * absolute length, otherwise as specified" over a `Percentages:` line of "refer to the 'line-height' of the
 * element itself"; §4.2.3 gives `baseline-shift` "the specified keyword or a computed <length-percentage>
 * value" over "refer to the USED VALUE of line-height". A used value is not a value any cascade step holds, so
 * §4.2.3's percentage cannot resolve at computed-value time and CSS 2.2's sentence describes a resolution this
 * engine must not perform — which is exactly why recording the shorthand comes first: the three longhands are
 * where the `Computed value:` lines that CAN be honoured are written.
 *
 * THE THREE TERM SETS ARE DISJOINT, which is what makes §4.2's `||` splittable by the component value alone
 * rather than by position. `baseline` belongs only to §4.2.2; `top`, `center` and `bottom` belong only to
 * §4.2.3 — its LINE-RELATIVE shift values, which §4.2.3's own note flags as the three it is least sure of
 * ("the line-relative shift values don't fit perfectly in the dichotomy between alignment-baseline and
 * baseline-shift"), so a future edition moving them is the change that would break this split and it will
 * break it LOUDLY; and `first`/`last` belong only to the source term. A word in two of them would
 * make the shorthand ambiguous and the split a guess — so the disjointness is asserted rather than assumed,
 * beside the round trip, in css_shorthand_init. */
static const char *const BASELINE_SOURCE_KEYWORDS[] = { "first", "last" };
/* §4.2.2's term is its longhand row's keyword set, and §4.2.3's keyword arm is its row's; the shift's
   `<length-percentage>` arm is core/css/css_length.h's production, asked below. */
/* Each longhand's own `Initial:` line — §4.2.1's `auto`, §4.2.2's `baseline`, §4.2.3's `0` — which is what an
   OMITTED term of the `||` is set to. §4.2 states the first of them outright ("if first or last is specified,
   it sets baseline-source, WHICH IS OTHERWISE RESET TO AUTO"), and CSS Cascade 5 §3 "Shorthand Properties"
   states the rule the other two follow: "each “missing” sub-property is assigned its initial value".
   THE SHIFT'S ZERO CARRIES ITS UNIT, AND THAT IS THE SAME LENGTH §4.2.3 WRITES WITHOUT ONE. css-values-4 §6
   "Distance Units: the <length> type": "for zero lengths the unit identifier is optional (i.e. can be
   syntactically represented as the <number> 0)" — so `0` and `0px` are two spellings of one value, and this
   list must be written in the spelling its READERS produce. It has two: the expansion fills an omitted term
   from it, and §6.6.1's shorthand step compares it against each longhand's RESOLVED value — which for a
   length is always core/css/css_length.c's serialization, and that always writes the unit. A bare `0` here
   would match neither, so `vertical-align` would report an all-initial element as `0px` rather than as its
   own `Initial:` line, which is the one case whole_initial exists for. */
static const char *const VERTICAL_ALIGN_INITIAL[] = { "auto", "baseline", "0px" };

/* css-ui-4 §3.1 "Outlines Shorthand: the outline property"'s longhands in Chrome 155's order, which its
   serialization writes (`red solid 1px`, where the spec's canonical order is the grammar's), each with its
   registry row and its initial value. */
static const char *const LH_OUTLINE[] = { "outline-color", "outline-style", "outline-width" };
static const uintptr_t OUTLINE_ROW[] = {
    LXB_CSS_PROPERTY_OUTLINE_COLOR, LXB_CSS_PROPERTY_OUTLINE_STYLE, LXB_CSS_PROPERTY_OUTLINE_WIDTH,
};
/* §3.1's `<'outline-width'> || <'outline-style'> || <'outline-color'>` read as Chrome 155 reads it
   (css_parsing_utils::ConsumeShorthandGreedilyViaLonghands): each component goes to the first longhand in
   LH_OUTLINE's order not yet set whose own registry grammar admits it, and a component none admits, or a
   CSS-wide keyword among components, makes the declaration invalid (NULL). An omitted longhand is `initial`,
   Chrome's implicit initial value, which getPropertyValue reads back as `initial` (css24-chrome/ii1.html). The
   answer is longhand `term`'s registry serialization, numbers in `form`. OWNED. */
static char *outline_component(const char *value, unsigned term, lxb_css_number_form_t form)
{
    const char *w[3];
    size_t wl[3];
    char *got[3] = { NULL, NULL, NULL };
    CssValueParse vp;
    unsigned t;
    int n, i;
    bool ok = true;

    DCHECK(term < CSS_SH_N(LH_OUTLINE), "the outline expansion was asked for a longhand outside its three");
    n = css_shorthand_components(value, w, wl, 3);
    if (n < 1) return NULL;
    css_value_parse_begin(&vp);
    for (i = 0; i < n && ok; i++) {
        char *comp = css_sh_dupn(w[i], wl[i]);

        ok = false;
        for (t = 0; t < CSS_SH_N(LH_OUTLINE) && !ok && !css_wide_keyword(comp); t++) {
            const lxb_css_rule_declaration_t *d;

            if (got[t] != NULL) continue;
            d = css_value_parse(&vp, OUTLINE_ROW[t], w[i], wl[i]);
            if (d == NULL) continue;
            got[t] = css_value_parse_serialize(&vp, d->u.user, OUTLINE_ROW[t], form);
            CHECK(got[t] != NULL, "cssom: OOM serializing an outline longhand");
            ok = true;
        }
        free(comp);
    }
    css_value_parse_end(&vp);
    for (t = 0; t < CSS_SH_N(LH_OUTLINE); t++) {
        if (t == term) continue;
        free(got[t]);
    }
    if (!ok) {
        free(got[term]);
        return NULL;
    }
    return got[term] != NULL ? got[term] : css_sh_strdup("initial");
}

static const char *const LH_VERTICAL_ALIGN[] = { "baseline-source", "alignment-baseline", "baseline-shift" };

/* WHICH OF §4.2's THREE TERMS the component value `w` is — 0 the source, 1 the alignment baseline, 2 the
   shift — or -1 for a value outside the shorthand's grammar, which drops the declaration. `*canon` is set to
   the keyword's CANONICAL (lower-case) spelling, or to NULL for the `<length-percentage>` arm, which has no
   canonical spelling of this component's to give: core/css/css_length.h owns the unit's case and every other
   question about it, so that arm is copied verbatim exactly as a `margin`'s component is. */
static int vertical_align_term_of(const char *w, size_t n, const char **canon)
{
    *canon = css_sh_keyword(BASELINE_SOURCE_KEYWORDS, CSS_SH_N(BASELINE_SOURCE_KEYWORDS), w, n);
    if (*canon) return 0;
    *canon = css_sh_keyword_in(CSS_KEYWORDS_VERTICAL_ALIGN_BASELINE, w, n);
    if (*canon) return 1;
    *canon = css_sh_keyword_in(CSS_KEYWORDS_BASELINE_SHIFT, w, n);
    if (*canon) return 2;
    /* §4.2.3's `<length-percentage>` carries NO range restriction — "raise (positive value) or lower (negative
       value)" — so a leading `-` is a value and not the invalid declaration it is for a `<line-width>`, and
       `sh_length_component` admits the sign for exactly that reason.
       IT GOES THROUGH THAT ENTRY FOR THE REASON THE OTHER THREE DO, and the route in is narrower than it looks
       rather than absent: a bare `2` never reaches here on its own, because lexbor TYPES `vertical-align`,
       refuses a unitless non-zero at its own `<length-percentage>`, and core/css/css_style_declaration.c drops
       a refused declaration that carries no math function. `vertical-align: calc(1px) 2` is the one that does
       arrive — that gate admits a value containing a math function and routes a SHORTHAND here whole — and the
       `2` would be taken as §4.2.3's shift, copied into `baseline-shift`, and ABORT the length parse when
       core/layout/line_box.c asks for its computed value. */
    return sh_length_component(w, n, true) ? 2 : -1;
}

/* §4.2's expansion: the component values in ANY ORDER, each term at most once, omitted terms initial — the same
   `||` shape §3.4's border triple has, over a different partition of the value space. */
static char *vertical_align_component(const char *value, int part)
{
    const char *w[3], *found[3] = { NULL, NULL, NULL }, *canon[3] = { NULL, NULL, NULL };
    size_t wl[3], flen[3] = { 0, 0, 0 };
    int n, i;

    n = css_shorthand_components(value, w, wl, 3);
    if (n < 1) return NULL;
    for (i = 0; i < n; i++) {
        const char *c;
        int term = vertical_align_term_of(w[i], wl[i], &c);

        if (term < 0) return NULL;              /* outside §4.2's grammar: an invalid declaration */
        if (found[term] != NULL) return NULL;   /* `||` admits each term at most once */
        found[term] = w[i];
        flen[term] = wl[i];
        canon[term] = c;
    }
    if (found[part] == NULL) return css_sh_strdup(VERTICAL_ALIGN_INITIAL[part]);
    return canon[part] ? css_sh_strdup(canon[part]) : css_sh_dupn(found[part], flen[part]);
}

/* Which of §4.2's three longhands `longhand` is, or -1 for a name it does not set. The list is read rather than
   restated so the index the expansion writes and the index the table's canonical order names are ONE. */
static int vertical_align_longhand_index(const char *longhand)
{
    unsigned i;

    for (i = 0; i < CSS_SH_N(LH_VERTICAL_ALIGN); i++)
        if (strcmp(LH_VERTICAL_ALIGN[i], longhand) == 0) return (int)i;
    return -1;
}

/* Which of §3.4's three terms `longhand` is, and on which side. -1 when it is not a border longhand. */
static int border_part_index(const char *longhand, int *pside)
{
    unsigned i;

    for (i = 0; i < CSS_SH_N(BORDER_PARTS); i++) {
        int side = border_side_index(longhand, BORDER_PARTS[i]);

        if (side >= 0) { *pside = side; return (int)i; }
    }
    return -1;
}

/* Which term of §3.4's `||` a component value is, or -1 for one that is none of the three. */
static int border_term_of(const char *w, size_t n)
{
    CssColor c;

    if (css_sh_keyword_in(CSS_KEYWORDS_LINE_WIDTH, w, n)) return 0;
    if (css_sh_keyword_in(CSS_KEYWORDS_LINE_STYLE, w, n)) return 1;
    if (n > 0 && w[0] != '-' && sh_length_component(w, n, false)) return 0;
    return css_color_parse(w, n, &c) ? 2 : -1;
}

/* One component value of §3.4's term `part` as its longhand's specified value: §3.3's `<line-width>`, §3.2's
   `<line-style>` or §3.1's `<color>`. NULL for one outside that grammar, which drops the declaration. OWNED. */
static char *border_part_component(int part, const char *w, size_t n, lxb_css_number_form_t form)
{
    const char *kw;

    if (part == 1) {
        kw = css_sh_keyword_in(CSS_KEYWORDS_LINE_STYLE, w, n);
        return kw != NULL ? css_sh_strdup(kw) : NULL;
    }
    if (part == 2) return registry_component("border-top-color", w, n, form);
    kw = css_sh_keyword_in(CSS_KEYWORDS_LINE_WIDTH, w, n);
    if (kw != NULL) return css_sh_strdup(kw);
    if (n > 0 && w[0] == '-') return NULL;   /* §3.3: "Negative values are invalid" */
    return css_shorthand_length_specified(w, n, false, form);
}

/* §3.4's expansion: the component values in ANY ORDER, each term at most once, omitted terms `omitted`'s. */
static char *border_triple_component(const char *value, int part, const char *const *omitted, lxb_css_number_form_t form)
{
    const char *w[3], *found[3] = { NULL, NULL, NULL };
    size_t wl[3], flen[3] = { 0, 0, 0 };
    int n, i;

    n = css_shorthand_components(value, w, wl, 3);
    if (n < 1) return NULL;
    for (i = 0; i < n; i++) {
        int term = border_term_of(w[i], wl[i]);

        if (term < 0) return NULL;
        if (found[term] != NULL) return NULL;   /* `||` admits each term at most once: an invalid declaration */
        found[term] = w[i];
        flen[term] = wl[i];
    }
    if (found[part] != NULL) return border_part_component(part, found[part], flen[part], form);
    return css_sh_strdup(omitted[part]);
}

/* css-logical-1 §4.5.4 "Flow-Relative Border Shorthand": does `shorthand` set the triple of border side `side`? A name of
   one side sets that one, `border` the four physical ones, and `border-block` and `border-inline` their pair. */
static bool border_triple_sets(const char *shorthand, int side)
{
    char name[32];

    if (strcmp(shorthand, "border") == 0) return side < BORDER_SIDE_PHYSICAL;
    if (strcmp(shorthand, "border-block") == 0) return side == BORDER_SIDE_PHYSICAL || side == BORDER_SIDE_PHYSICAL + 1;
    if (strcmp(shorthand, "border-inline") == 0) return side > BORDER_SIDE_PHYSICAL + 1;
    snprintf(name, sizeof name, "border-%s", BORDER_SIDES[side]);
    return strcmp(shorthand, name) == 0;
}

/* CSS 2.1 §8.3's four-side rotation over components of one of §3.4's terms (css-backgrounds-3 §3.1, §3.2 and §3.3): the
   component side `side` takes, or NULL where any of them is outside the grammar, which drops the declaration. OWNED. */
static char *border_four_side_component(const char *value, int side, int part, lxb_css_number_form_t form)
{
    const char *w[4];
    char *c[4] = { NULL, NULL, NULL, NULL }, *out = NULL;
    size_t wl[4];
    int n = css_shorthand_components(value, w, wl, 4), i;

    if (n < 1) return NULL;
    for (i = 0; i < n; i++) {
        c[i] = border_part_component(part, w[i], wl[i], form);
        if (c[i] == NULL) break;
    }
    if (i == n) out = c[SIDE_OF[n][side]];
    for (i = 0; i < n; i++)
        if (c[i] != out) free(c[i]);
    return out;
}

/* css-flexbox-1 §7.1 "The flex Shorthand"'s longhands in its grammar's order, and the value each has where the shorthand
   omits it, which is not its initial one. §7.1's omitted basis is 0; Chrome 159.0.8154.112's is `0%`, which under an
   indefinite height behaves as `content`: `flex: 1` in a column of automatic height is as tall as its content, and
   `flex: 1 1 0` there is 0px and no taller than its minimum. */
static const char *const LH_FLEX[] = { "flex-grow", "flex-shrink", "flex-basis" };
static const char *const FLEX_OMITTED[] = { "1", "1", "0%" };

/* §7.2.3 "The flex-basis property"' `Value:` line, `content | <'width'>`, with §7.2.3's own keyword first and
   `<'width'>` spelled out after it. `<'width'>` is css-sizing-3 §3.1.1 "Preferred Size Properties: the width
   and height properties"' `auto | <box-size>`, and §3.2 "Sizing Values: the <length-percentage [0,∞]>, auto |
   none, stretch, min-content, max-content, and fit-content values" is where `<box-size>` is defined: "Values
   other than auto and none are grouped under the <box-size> production:
   <box-size> = <length-percentage> | stretch | min-content | max-content | fit-content". THE LEVEL-3 KEYWORDS
   ARE `flex-basis`'s BY REFERENCE AND NOT BY ANALOGY, which §3.2 states in a note of its own — "The flex-basis
   property hereby also gains these new keywords, as its values are defined by reference to <'width'>" — so a
   set that stopped at CSS 2.1's `auto` would drop three keywords a page may legitimately write.
   `none` IS NOT HERE. §3.1.1's `Value:` line is `auto | <box-size>` and the `none` in §3.2's TITLE belongs to
   the MAXIMUM size properties (§3.1.3), whose line is `none | <box-size>` — so reading the title as a value
   set would give `flex-basis` a keyword `width` itself does not have. */
static const char *const FLEX_BASIS_KEYWORDS[] = {
    "content", "auto", "stretch", "min-content", "max-content", "fit-content",
};

/* Which of css-flexbox-1 §7.1 "The flex Shorthand"'s three longhands `longhand` is, or -1. Read off the list above so the index the expansion
   writes and the index the table's canonical order names are ONE. */
static int flex_longhand_index(const char *longhand)
{
    unsigned i;

    for (i = 0; i < CSS_SH_N(LH_FLEX); i++)
        if (strcmp(LH_FLEX[i], longhand) == 0) return (int)i;
    return -1;
}

/* One of css-flexbox-1 §7.1 "The flex Shorthand"'s three specified values, as a span into the declaration or at one of the literals above. */
typedef struct { const char *p; size_t n; } CssShSpan;

static void flex_span(CssShSpan *o, const char *p, size_t n) { o->p = p; o->n = n; }

/* Is this component value a `<'flex-grow'>` / `<'flex-shrink'>` — §7.2.1 "The flex-grow property" and §7.2.2
   "The flex-shrink property" both give `<number [0,∞]>`, and both say "Negative values are not allowed." */
static bool flex_is_factor(const char *w, size_t n)
{
    double v;

    return (css_shorthand_number(w, n, &v) && v >= 0.0) || css_math_matches(w, n, LXB_CSS_MATH_PRODUCTION_NUMBER);
}

/* Take this component value as the `<'flex-basis'>`, canonicalizing a keyword to its lower-case spelling.
   FALSE for a value outside §7.2.3's grammar, which drops the whole declaration.
   `zero_ok` IS §7.1's OWN DISAMBIGUATION RULE AND NOT A TOLERANCE: "A unitless zero that is not already
   preceded by two flex factors must be interpreted as a flex factor. To avoid misinterpretation or invalid
   declarations, authors must specify a zero <'flex-basis'> component with a unit or precede it by two flex
   factors." So a bare number reaching this entry is a `<'flex-basis'>` in exactly one arrangement — third,
   after both factors — and is a zero even there. It is asked HERE rather than at the arrangement because the
   arrangement is what knows how many factors precede it, and the value is what knows whether it is a zero.
   IT MUST BE ASKED BEFORE THE `<length-percentage>` TEST, because css_length_is_length_percentage answers TRUE
   for a unitless NON-ZERO as well — css-values-4 §6 "Distance Units: the <length> type" permits the unit to be
   omitted only for zero, and that entry leaves the refusal to the parse that later asserts it. Asking it in
   the other order would make `flex: 1 1 5` a declaration whose `flex-basis` computed value crashes the length
   parser rather than one the cascade drops. */
static bool flex_take_basis(CssShSpan *o, const char *w, size_t n, bool zero_ok)
{
    const char *kw = css_sh_keyword(FLEX_BASIS_KEYWORDS, CSS_SH_N(FLEX_BASIS_KEYWORDS), w, n);
    double v;

    if (kw != NULL) { flex_span(o, kw, strlen(kw)); return true; }
    if (css_shorthand_number(w, n, &v)) {
        if (!zero_ok || v != 0.0) return false;
        flex_span(o, "0px", 3);
        return true;
    }
    /* css-sizing-3 §3.2's `<length-percentage [0,∞]>`: "Negative values are invalid." The test is the LITERAL
       sign and not the value, exactly as `border-<part>`'s is one grammar up: a `calc(1rem - 2rem)` is a VALID
       declaration whose used value is clamped, so refusing it here would drop a declaration CSS admits. */
    if (n == 0 || w[0] == '-') return false;
    /* AND WHAT REMAINS MUST BE A `<length-percentage>` CSS ADMITS, which is `sh_length_component`'s question.
       THIS FILE REASONED IT OUT HERE FIRST AND KEPT THE ANSWER AT THIS SITE, which protected `flex-basis` and
       nothing else — `border-*-width` and `border-spacing` went on asking it the wrong way, through the wide
       predicate, until each was found to abort the length parse from a stylesheet. The test is now one entry
       and this caller ROUTES to it; a second correct answer beside it is the shape that drifts. */
    if (!sh_length_component(w, n, true)) return false;
    flex_span(o, w, n);
    return true;
}

/* css-flexbox-1 §7.1 "The flex Shorthand"'s EXPANSION, answered once for all three longhands:
   `none | [ <'flex-grow'> <'flex-shrink'>? || <'flex-basis'> ]`, with each omitted component at its
   FLEX_OMITTED default. FALSE for a value outside the grammar, which is an invalid declaration and sets no
   longhand at all.
   The `||` has an ordered pair inside it, which makes this a different algorithm from `border-<side>`'s
   any-order triple. css-values-4 §2.2 "Component Value Combinators" gives the combinator — "A double bar (||) separates two or more options: one or more of
   them must occur, in any order" — so its two terms give four arrangements: the factors alone, the basis
   alone, and each order of the two. The factors WITHIN their term are positional: grow first, shrink second,
   never reversed.
   EACH ARRANGEMENT IS TRIED WITH THE FACTORS ASSIGNED GREEDILY AND THAT IS §7.1's RULE RATHER THAN A
   PREFERENCE. A bare `<number>` is not a `<'flex-basis'>` at all (css-values-4 §6 "Distance Units: the
   <length> type" admits a unitless length only for zero), so the only span the two terms can both claim is a
   literal zero — and §7.1's own sentence
   awards it to the factor unless two factors already precede it. Trying the factor arrangement first IS that
   sentence, which is why an arrangement that fails afterwards is not retried the other way round: a span the
   factor arm claimed is one the basis arm is forbidden to take. */
static bool flex_triple(const char *value, CssShSpan out[3])
{
    const char *w[3];
    size_t wl[3];
    int n = css_shorthand_components(value, w, wl, 3);
    unsigned i;

    for (i = 0; i < CSS_SH_N(FLEX_OMITTED); i++)
        flex_span(&out[i], FLEX_OMITTED[i], strlen(FLEX_OMITTED[i]));
    if (n < 1) return false;   /* -1 is a value carrying more components than the grammar admits */
    /* css-flexbox-1 §7.1 "The flex Shorthand"'s OTHER TOP-LEVEL ARM, ahead of the bracketed one it is an
       alternative to: "The keyword none expands to 0 0 auto." It is written as the three values rather than
       kept as a keyword because css-flexbox-1 §7.1 "The flex Shorthand"'s `Computed value:` line is "see
       individual properties", so what the cascade carries is each longhand's own value and `none` is not one
       of them. */
    if (n == 1 && css_word_is(w[0], wl[0], "none")) {
        flex_span(&out[0], "0", 1);
        flex_span(&out[1], "0", 1);
        flex_span(&out[2], "auto", 4);
        return true;
    }
    switch (n) {
    case 1:
        if (flex_is_factor(w[0], wl[0])) { flex_span(&out[0], w[0], wl[0]); return true; }
        return flex_take_basis(&out[2], w[0], wl[0], false);
    case 2:
        if (flex_is_factor(w[0], wl[0]) && flex_is_factor(w[1], wl[1])) {
            flex_span(&out[0], w[0], wl[0]);
            flex_span(&out[1], w[1], wl[1]);
            return true;
        }
        if (flex_is_factor(w[0], wl[0])) {
            flex_span(&out[0], w[0], wl[0]);
            return flex_take_basis(&out[2], w[1], wl[1], false);
        }
        if (flex_is_factor(w[1], wl[1])) {
            flex_span(&out[0], w[1], wl[1]);
            return flex_take_basis(&out[2], w[0], wl[0], false);
        }
        return false;
    default:
        DCHECK(n == 3, "css_shorthand_components answered a count outside the 1..3 its own `max` argument permits");
        if (flex_is_factor(w[0], wl[0]) && flex_is_factor(w[1], wl[1])) {
            flex_span(&out[0], w[0], wl[0]);
            flex_span(&out[1], w[1], wl[1]);
            /* THE ONE PLACE A UNITLESS ZERO IS A BASIS — two flex factors precede it, which is §7.1's own
               condition and the arrangement its "or precede it by two flex factors" instructs authors to use. */
            return flex_take_basis(&out[2], w[2], wl[2], true);
        }
        if (flex_is_factor(w[1], wl[1]) && flex_is_factor(w[2], wl[2])) {
            flex_span(&out[0], w[1], wl[1]);
            flex_span(&out[1], w[2], wl[2]);
            return flex_take_basis(&out[2], w[0], wl[0], false);
        }
        return false;
    }
}

/* ---- css-lists-3 §3.6 "Styling Markers: the list-style shorthand property" ---------------------------------
 *
 * ITS `Value:` LINE IS `<'list-style-position'> || <'list-style-image'> || <'list-style-type'>`, WHICH IS
 * CSS_SH_ALL_OF's RULE IN ONE DIRECTION AND NOT IN THE OTHER — which is why the kind exists and why the ROW
 * still carries the per-longhand `initial` list that kind reads. The SERIALIZATION is exactly the `||` rule:
 * canonical order, each term omitted when it holds that longhand's own `Initial:` line, and §6.7.2's "cannot
 * exactly represent the values" arm when every one of them is, because §3.6's own `Initial:` line is "see
 * individual properties" and states none. The EXPANSION is not, and the sentence that breaks it is §3.6's own:
 * "Using a value of none in the shorthand is potentially ambiguous, as none is a valid value for both
 * list-style-image and list-style-type. To resolve this ambiguity, a value of none in the shorthand must be
 * applied to whichever of the two properties aren’t otherwise set by the shorthand." A `||` assigns each word
 * to the ONE term whose grammar admits it; `none` is admitted by TWO, and §3.6's resolution is not a tie-break
 * but a distribution — its third worked example is `list-style: none`, which "Sets both image and type to
 * "none"", so ONE word fills TWO terms and neither of them takes its longhand's initial.
 *
 * ITS FOURTH WORKED EXAMPLE IS WHAT MAKES THE DISTRIBUTION A REFUSAL AND NOT A PREFERENCE:
 * `list-style: none disc url(bullet.png)` carries the annotation `Syntax error` where its three siblings each
 * name the two values they set — all three terms are spoken for, so the `none` has nothing left to be applied
 * to and the declaration sets NOTHING. A reader who implements
 * the distribution as "put it wherever it fits, else ignore it" admits that value and sets two longhands a
 * browser leaves untouched.
 *
 * Named residual: `inside` and `outside` are never the type term here. css-values-4 §4.2 "Unprefixed
 * Author-defined Identifiers: the <custom-ident> type" lets a <custom-ident> "claim the keyword if no other
 * unfulfilled production can claim it", so `list-style: inside outside` sets position `inside` and type
 * `outside`, as Chrome 155.0.8059.84 does (css8-chrome/ls-chrome155.txt); css-counter-styles-3 §2.1 "Counter
 * Style Names"' note that such names "won’t be usable there" is not normative. The next diff, `list-style` as a
 * lexbor shorthand row, assigns a position keyword to the type term once position is taken. Its absence shows as
 * `list-style: inside outside` dropped where Chrome sets both longhands. */
/* §3.6's `Value:` line order — POSITION, IMAGE, TYPE — which is the order the serialization reads positionally
   and the expansion writes, with each longhand's own `Initial:` line beside it: css-lists-3 §3.5 "Positioning Markers: The
   list-style-position property"' `outside`, §3.3 "Image Markers: the list-style-image property"' `none` and
   §3.4 "Text-based Markers: the list-style-type property"' `disc`. */
static const char *const LH_LIST_STYLE[] = { "list-style-position", "list-style-image", "list-style-type" };
static const char *const LIST_STYLE_INITIAL[] = { "outside", "none", "disc" };

/* Is `longhand` the one of §3.6's three whose grammar this file owns, §3.3's image? §3.4's type and §3.5's
   position are lexbor registry rows. One predicate for the two sites that ask, because the name and the
   grammar behind it are one statement: a name answered here with no arm in `list_style_longhand_value` is the
   silent shape css_shorthand.h's completeness entry describes. */
static bool list_style_host_owns(const char *longhand)
{
    return strcmp(longhand, "list-style-image") == 0;
}

/* §3.4's `<counter-style> | <string>` arms over ONE component value, asked of lexbor's `list-style-type` row: its
   serialization, or NULL where the row does not type the span as one of the two. OWNED. `none` and a CSS-wide
   keyword are no type term here: the caller answers `none`, and a CSS-wide keyword is a whole value. */
static char *list_style_type_term(const char *w, size_t n)
{
    const lxb_css_rule_declaration_t *d;
    char *out = NULL;
    CssValueParse vp;

    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_LIST_STYLE_TYPE, w, n);
    if (d != NULL && (d->u.list_style_type->type == LXB_CSS_VALUE__COUNTER_STYLE ||
                      d->u.list_style_type->type == LXB_CSS_VALUE__STRING))
        out = css_value_parse_serialize(&vp, d->u.user, LXB_CSS_PROPERTY_LIST_STYLE_TYPE, LXB_CSS_NUMBER_FORM_CSSOM);
    css_value_parse_end(&vp);
    return out;
}

/* §3.6's `||` ASSIGNMENT for ONE component value: which of the three terms admits it, 3 for the `none` that
   two of them admit and whose term §3.6's disambiguation decides, and -1 for a value no term admits — which is
   a declaration CSS Syntax drops. `*canon` receives the term's specified value, OWNED, or NULL where it is the
   author's own bytes (an `<image>`, for the reason core/css/css_image.h states).
   THE ORDER OF THE ARMS IS THE GRAMMAR AND NOT AN OPTIMISATION: position's two keywords are tried before
   `<counter-style>` (the named residual above says where that is narrower than §4.2), and `none` is answered before
   `<image>` and `<counter-style>` because neither production admits it (core/css/css_image.h refuses it by name
   and css-counter-styles-3 §2.1 excludes it from a `<counter-style-name>`), so an arm order that reached them
   first would answer -1 for §3.6's own examples. */
static int list_style_term_of(const char *w, size_t n, char **canon)
{
    const char *kw = css_sh_keyword_in(CSS_KEYWORDS_LIST_STYLE_POSITION, w, n);

    *canon = NULL;
    if (kw != NULL) {
        *canon = css_sh_strdup(kw);
        return 0;
    }
    if (css_word_is(w, n, "none")) return 3;
    if (css_image_is_image(w, n)) return 1;
    *canon = list_style_type_term(w, n);
    return *canon != NULL ? 2 : -1;
}

/* §3.6's WHOLE VALUE, expanded into the longhand at `term`. NULL is the dropped declaration.
   THE SPANS ARE RESOLVED FOR ALL THREE TERMS AND ONE IS RETURNED, because §3.6's disambiguation is stated over
   the whole value — which of the two properties a `none` goes to depends on what the OTHER components set — so
   a per-term expansion that looked only for its own term could not answer it. That is the same shape
   `flex_triple` has and for the same reason. */
static char *list_style_component(const char *value, int term)
{
    const char *w[3];
    char *span[3] = { NULL, NULL, NULL }, *out = NULL;
    size_t wl[3];
    int n, i, nones = 0, free_terms;

    n = css_shorthand_components(value, w, wl, (int)CSS_SH_N(w));
    if (n < 1) return NULL;
    for (i = 0; i < n; i++) {
        char *canon;
        int t = list_style_term_of(w[i], wl[i], &canon);

        if (t < 0) goto done;
        if (t == 3) { nones++; continue; }
        /* A `||` ADMITS EACH TERM AT MOST ONCE, so a second `inside`, a second `<image>` or a second
           `<counter-style>` is a declaration outside §3.6's grammar and sets nothing. */
        if (span[t] != NULL) {
            free(canon);
            goto done;
        }
        span[t] = canon != NULL ? canon : css_sh_dupn(w[i], wl[i]);
    }
    /* §3.6's disambiguation, over the two terms `none` is a value of. "whichever of the two properties aren’t
       otherwise set by the shorthand" is PLURAL where both are free, which is the `list-style: none` example
       setting both; and a `none` with no free term left is §3.6's fourth example, the syntax error. */
    free_terms = (span[1] == NULL) + (span[2] == NULL);
    if (nones > free_terms) goto done;
    if (nones > 0) {
        if (span[1] == NULL) span[1] = css_sh_strdup("none");
        if (span[2] == NULL) span[2] = css_sh_strdup("none");
    }
    /* css-cascade-5 §3 "Shorthand Properties": "when values are omitted from a shorthand form, unless
       otherwise defined, each missing sub-property is assigned its initial value", so a term §3.6's grammar
       left out takes its own longhand's `Initial:` line — which is the SAME list the serialization omits a term
       for holding, and is the row's so that the two directions read one statement.
       §3.6's `none` DISTRIBUTION RUNS BEFORE THIS AND IS NOT AN INSTANCE OF IT, which is the whole difference
       between the two: `list-style: none` leaves the type term unwritten and §3.4's initial is `disc`, so the
       ordering above is what makes that value `none` rather than "unless otherwise defined" reaching for the
       initial. §3.6 IS that otherwise. */
    out = span[term] != NULL ? span[term] : css_sh_strdup(LIST_STYLE_INITIAL[term]);
    span[term] = NULL;
done:
    for (i = 0; i < 3; i++) free(span[i]);
    return out;
}

/* §3.3's `list-style-image: <image> | none`, the one longhand of §3.6 whose value grammar is this file's (§3.4's
   and §3.5's are lexbor registry rows). The answer is the SPECIFIED value: `none`, or the `<image>` verbatim.
   NULL for a value the grammar does not admit, which is a declaration CSS Syntax drops. Only ever reached for
   a name `css_shorthand_validates_longhand` answers TRUE for, and CSS Cascade §7.3's keywords have already been
   taken by the caller.
   Named residual: this grammar, and §3.6's shorthand above, are the host's, where lexbor's registry should
   type `list-style` as a shorthand row over the three as it does `margin`. That row needs §3.3's `<image>`
   (core/css/css_image.h) in lexbor first; the next diffs move that production, then add the row and delete
   this function and `list_style_component`. Its absence shows as a list-style-image declaration reaching the
   cascade as an untyped declaration this file re-judges, never as one lexbor typed. */
static char *list_style_longhand_value(const char *longhand, const char *value)
{
    const char *w[1];
    size_t wl[1];

    /* §3.3's `Value:` line is a single component value with NO multiplier over it, so a second one is an
       invalid declaration, which the split reports by refusing to write past `max`. */
    if (css_shorthand_components(value, w, wl, 1) != 1) return NULL;
    DCHECK(strcmp(longhand, "list-style-image") == 0,
           "a longhand other than css-lists-3 §3.3's reached the list-style-image grammar. This function "
           "and `list_style_host_owns` are one list and have come apart, and the failure is silent in the "
           "direction that matters: a property with a grammar of its own would have that grammar replaced by "
           "`<image> | none`");
    /* §3.3's `none` is answered before the production, because core/css/css_image.h refuses `none` by name. */
    if (css_word_is(w[0], wl[0], "none")) return css_sh_strdup("none");
    return css_image_is_image(w[0], wl[0]) ? css_sh_dupn(w[0], wl[0]) : NULL;
}

static bool css_sh_lexbor_expands(const char *shorthand, const char *value, const char *longhand,
                                  lxb_css_number_form_t form, char **out);

char *css_shorthand_component(const char *shorthand, const char *value, const char *longhand,
                              lxb_css_number_form_t form)
{
    const char *w[4];
    size_t wl[4];
    int n, side = -1, part;
    char *lexbor_out;

    DCHECK(shorthand != NULL && value != NULL && longhand != NULL,
           "the shorthand expansion was asked about a NULL property name or value — a declaration always "
           "carries both by the time lexbor has serialized it");
    /* THE SHORTHANDS THIS COMPONENT EXPANDS. Every other name — a longhand, a custom property, a shorthand
       nothing here reads — sets no longhand through this path, which is what css_shorthand_complete_for is for:
       it is the assertion that the caller's longhand is one whose shorthands are all in this function. */
    if (css_sh_lexbor_expands(shorthand, value, longhand, form, &lexbor_out)) return lexbor_out;

    /* ---- css-fonts-4 §2.7's `font` ------------------------------------------------------------------------
       The whole grammar — including CSS Cascade §7.3's keywords, which for this shorthand reach the RESET-ONLY
       group as well and so cannot be answered here — belongs to the component that owns §2.7. */
    if (strcmp(shorthand, "font") == 0) return css_font_shorthand_component(value, longhand);

    /* ---- css-backgrounds-3 §2.10's `background` ------------------------------------------------------------
       The one shorthand whose value is a comma-separated LIST OF LAYERS, so one declaration answers each
       longhand with a list of its own; core/css/css_background_shorthand.h owns §2.10 and this table owns the
       row, exactly as CSS_SH_FONT is the seam for §2.7. */
    if (strcmp(shorthand, "background") == 0) return css_background_shorthand_component(value, longhand);
    if (strcmp(shorthand, "mask") == 0) return css_mask_shorthand_component(value, longhand);

    /* ---- CSS Animations 1 §4.9's `animation`, a comma-separated list of `<single-animation>`s whose
       grammar core/css/css_animation_shorthand.h owns. */
    if (strcmp(shorthand, "animation") == 0) return css_animation_shorthand_component(value, longhand);
    /* CSS Transitions 2 §2.6's `transition`; core/css/css_transition_shorthand.h owns its grammar. */
    if (strcmp(shorthand, "transition") == 0) return css_transition_shorthand_component(value, longhand);

    /* ---- css-grid-1 §7.4's `grid-template` and §7.8's `grid` --------------------------------------------- */
    if (strcmp(shorthand, "grid-template") == 0) return css_grid_template_component(false, value, longhand);
    if (strcmp(shorthand, "grid") == 0) return css_grid_template_component(true, value, longhand);

    /* ---- css-grid-1 §8.4's `grid-area`, `grid-column` and `grid-row` ------------------------------------- */
    if (strcmp(shorthand, "grid-area") == 0 || strcmp(shorthand, "grid-column") == 0 ||
        strcmp(shorthand, "grid-row") == 0)
        return css_grid_placement_component(shorthand, value, longhand);

    /* ---- CSS Conditional 5 §5.3's `container`, whose grammar core/css/css_container.h owns ----------------- */
    if (strcmp(shorthand, "container") == 0) {
        if (strcmp(longhand, "container-name") != 0 && strcmp(longhand, "container-type") != 0) return NULL;
        /* css-cascade-5 §3 "Shorthand Properties": a CSS-wide keyword sets every sub-property to itself. */
        if (css_wide_keyword(value)) return css_sh_strdup(value);
        return css_container_shorthand_component(value, longhand);
    }

    /* ---- css-lists-3 §3.6's `list-style` ------------------------------------------------------------------ */
    if (strcmp(shorthand, "list-style") == 0) {
        int term = -1;
        unsigned t;

        for (t = 0; t < CSS_SH_N(LH_LIST_STYLE); t++)
            if (strcmp(longhand, LH_LIST_STYLE[t]) == 0) { term = (int)t; break; }
        if (term < 0) return NULL;   /* this shorthand does not name that longhand */
        /* css-cascade-5 §3 "Shorthand Properties" on a CSS-wide keyword: "it sets all of its sub-properties
           to that keyword, including any that are reset-only sub-properties". It is the ENTIRE value, so it
           precedes §3.6's own grammar, in which `inherit` is no term at all. css-cascade-5 §7.3 "Explicit
           Defaulting" is what resolves it, and for these three that matters: all of css-lists-3 §3.3, §3.4 and
           §3.5 state `Inherited: yes`, so an explicit `inherit` and css-cascade-5 §7.2 "Inheritance"' own
           inheritance reach the same answer through different steps and must not be conflated here. */
        if (css_wide_keyword(value)) return css_sh_strdup(value);
        return list_style_component(value, term);
    }

    /* ---- css-inline-3 §4.2's `vertical-align` -------------------------------------------------------------- */
    if (strcmp(shorthand, "vertical-align") == 0) {
        int term = vertical_align_longhand_index(longhand);

        if (term < 0) return NULL;
        /* CSS Cascade §Shorthand Properties: "if a shorthand is specified as one of the CSS-wide keywords, it
           sets all of its sub-properties to that keyword" — the ENTIRE value, so it precedes §4.2's own
           grammar, in which `inherit` is no term at all. §7's DEFAULTING step is what resolves it. */
        if (css_wide_keyword(value)) return css_sh_strdup(value);
        return vertical_align_component(value, term);
    }

    /* ---- css-ui-4 §3.1's `outline` ------------------------------------------------------------------------- */
    if (strcmp(shorthand, "outline") == 0) {
        unsigned t;

        for (t = 0; t < CSS_SH_N(LH_OUTLINE) && strcmp(longhand, LH_OUTLINE[t]) != 0; t++) {}
        if (t == CSS_SH_N(LH_OUTLINE)) return NULL;   /* `outline` does not set that longhand */
        /* css-cascade-5 §3 "Shorthand Properties": a CSS-wide keyword sets every sub-property to itself. */
        if (css_wide_keyword(value)) return css_sh_strdup(value);
        return outline_component(value, t, form);
    }
    /* ---- css-backgrounds-3 §3.2, §3.3 and §3.4's BORDER SHORTHANDS ---------------------------------------- */
    /* §3.4's reset of `border-image`, ahead of the side/part split because these five longhands carry the side
       nowhere in their names. A CSS-wide keyword is the whole value and is handed on the same way the triple's
       is; otherwise the triple's grammar runs as the VALIDITY test, because an invalid `border` declaration is
       dropped and sets nothing at all — including these. */
    if (strcmp(shorthand, "border") == 0) {
        int img = border_image_index(longhand);

        if (img >= 0) {
            char *valid;

            if (css_wide_keyword(value)) return css_sh_strdup(value);
            valid = border_triple_component(value, 0, BORDER_PART_INITIAL, form);
            if (!valid) return NULL;
            free(valid);
            return css_sh_strdup(BORDER_IMAGE_INITIAL[img]);
        }
    }
    part = border_part_index(longhand, &side);
    if (part >= 0) {
        if (border_triple_sets(shorthand, side)) {
            /* A flow-relative side's shorthand leaves an omitted term at `initial`, as Chrome 159.0.8154.112 reads it back
               (`border-inline-start: solid` gives its width `initial`); every other one writes the initial value. */
            static const char *const INITIAL[] = { "initial", "initial", "initial" };
            const bool one = side >= BORDER_SIDE_PHYSICAL && strcmp(shorthand, "border-block") != 0 &&
                             strcmp(shorthand, "border-inline") != 0;

            /* css-cascade-5 §3 "Shorthand Properties": a CSS-wide keyword is the entire value and every longhand's. */
            if (css_wide_keyword(value)) return css_sh_strdup(value);
            return border_triple_component(value, part, one ? INITIAL : BORDER_PART_INITIAL, form);
        }
        /* `border-width`, `border-style` and `border-color` each rotate over the FOUR SIDES of their own part
           and set no other part's longhand — which the part index says outright, so the three rows are one
           branch rather than three. */
        if (side < BORDER_SIDE_PHYSICAL && strcmp(shorthand, BORDER_PART_SHORTHAND[part]) == 0) {
            if (css_wide_keyword(value)) return css_sh_strdup(value);
            return border_four_side_component(value, side, part, form);
        }
        /* css-logical-1 §4.5.1 to §4.5.3's per-axis shorthands are the pairs below. */
        if (side < BORDER_SIDE_PHYSICAL) return NULL;
    }
    /* ---- css-position-3 §3.2's `inset`, `inset-block`, `inset-inline`; css-logical-1 §4.2's `margin-block`,
       `margin-inline` and §4.4's `padding-block`, `padding-inline` ------------------------------------------
       `inset` is `<'top'>{1,4}` and takes CSS 2.1 §8.3's rotation ("exactly as the margin property does for its
       longhands"). The six others are `{1,2}`: "The first component value sets the start side, the second sets
       the end ; if omitted, the second value defaults to the first" (css-position-3 §3.2), and css-logical-1
       §4.2 and §4.4 say the same. Every component is validated before any sets a longhand, since an invalid
       shorthand is dropped whole. */
    {
        static const struct { const char *name; const char *const *lh; int m; } ROWS[] = {
            { "border-block-width", LH_BORDER_BLOCK_WIDTH, 2 },
            { "border-block-style", LH_BORDER_BLOCK_STYLE, 2 },
            { "border-block-color", LH_BORDER_BLOCK_COLOR, 2 },
            { "border-inline-width", LH_BORDER_INLINE_WIDTH, 2 },
            { "border-inline-style", LH_BORDER_INLINE_STYLE, 2 },
            { "border-inline-color", LH_BORDER_INLINE_COLOR, 2 },
            { "inset", SIDES, 4 },
            { "inset-block", LH_INSET_BLOCK, 2 },         { "inset-inline", LH_INSET_INLINE, 2 },
            { "margin-block", LH_MARGIN_BLOCK, 2 },       { "margin-inline", LH_MARGIN_INLINE, 2 },
            { "overscroll-behavior", LH_OVERSCROLL, 2 },
            { "padding-block", LH_PADDING_BLOCK, 2 },     { "padding-inline", LH_PADDING_INLINE, 2 },
            { "scroll-margin", LH_SCROLL_MARGIN, 4 },     { "scroll-margin-block", LH_SCROLL_MARGIN_BLOCK, 2 },
            { "scroll-margin-inline", LH_SCROLL_MARGIN_INLINE, 2 },
            { "scroll-padding", LH_SCROLL_PADDING, 4 },   { "scroll-padding-block", LH_SCROLL_PADDING_BLOCK, 2 },
            { "scroll-padding-inline", LH_SCROLL_PADDING_INLINE, 2 },
        };
        const char *const *lh = NULL;
        int m = 0, k, comp;
        unsigned r;

        for (r = 0; r < CSS_SH_N(ROWS); r++)
            if (strcmp(shorthand, ROWS[r].name) == 0) { lh = ROWS[r].lh; m = ROWS[r].m; }
        if (lh != NULL) {
            char *c[4] = { NULL, NULL, NULL, NULL }, *out;

            side = -1;
            for (k = 0; k < m; k++)
                if (strcmp(lh[k], longhand) == 0) { side = k; break; }
            if (side < 0) return NULL;   /* this shorthand does not name that longhand */
            if (css_wide_keyword(value)) return css_sh_strdup(value);
            n = css_shorthand_components(value, w, wl, m);
            if (n < 1) return NULL;
            comp = (m == 4) ? SIDE_OF[n][side] : ((side == 1 && n > 1) ? 1 : 0);
            for (k = 0; k < n; k++) {
                /* A row's longhands share one `Value:` line, so `lh[k]`'s grammar is component k's. */
                CssKeywordSet set;
                const char *kw;

                if (css_scroll_offset_is(lh[k])) {
                    c[k] = css_scroll_offset_component(lh[k], w[k], wl[k], form);
                } else if (part >= 0) {
                    c[k] = border_part_component(part, w[k], wl[k], form);
                } else if (css_sh_own_keyword_longhand(lh[k], &set)) {
                    kw = css_sh_keyword_in(set, w[k], wl[k]);
                    c[k] = kw != NULL ? css_sh_strdup(kw) : NULL;
                } else {
                    c[k] = registry_component(lh[k], w[k], wl[k], form);
                }
                if (c[k] == NULL) break;
            }
            out = (k == n) ? c[comp] : NULL;
            for (k = 0; k < n; k++)
                if (c[k] != out) free(c[k]);
            return out;
        }
    }
    if (strcmp(shorthand, "contain-intrinsic-size") == 0) {
        const bool height = strcmp(longhand, LH_CONTAIN_INTRINSIC[1]) == 0;
        char *axis[2];

        if (!height && strcmp(longhand, LH_CONTAIN_INTRINSIC[0]) != 0) return NULL;
        if (css_wide_keyword(value)) return css_sh_strdup(value);
        if (!css_contain_intrinsic_specified(value, 2, form, axis)) return NULL;
        free(axis[!height]);
        return axis[height];
    }
    /* ---- css-flexbox-1 §7.1 "The flex Shorthand"'s `flex` --------------------------------------------------
       csscascade-5 §3 "Shorthand Properties"' CSS-wide keyword arm again, and it matters more here than for
       most: §7.1's own grammar has a `none` in it, so a reader could take `initial` for one more keyword of the
       same kind. It is not — a CSS-wide keyword is the ENTIRE value for every property in CSS and sets all
       three longhands to itself, where `none` is one production of this property's own `Value:` line and
       expands to three DIFFERENT values. */
    if (strcmp(shorthand, "flex") == 0) {
        CssShSpan t[3];
        int term = flex_longhand_index(longhand);

        if (term < 0) return NULL;
        if (css_wide_keyword(value)) return css_sh_strdup(value);
        if (!flex_triple(value, t)) return NULL;
        return css_sh_dupn(t[term].p, t[term].n);
    }

    return NULL;
}

static char *css_sh_two_axis_value(const char *const *v);

/* css-logical-1 §4.6 "Flow-Relative Corner Rounding"'s four, which lexbor's registry does not carry. */
static bool corner_radius_is_flow_relative(const char *longhand)
{
    static const char *const NAMES[] = {
        "border-start-start-radius", "border-start-end-radius", "border-end-start-radius", "border-end-end-radius",
    };

    for (unsigned i = 0; i < CSS_SH_N(NAMES); i++)
        if (strcmp(longhand, NAMES[i]) == 0) return true;
    return false;
}

/* css-backgrounds-3 §4.1's `<length-percentage [0,∞]>{1,2}`, the second written where it differs. OWNED. */
static char *corner_radius_specified(const char *value)
{
    const char *w[2];
    char *c[2] = { NULL, NULL }, *out = NULL;
    size_t wl[2];
    int n = css_shorthand_components(value, w, wl, 2), i;

    for (i = 0; i < n; i++) {
        if (wl[i] > 0 && w[i][0] == '-') break;
        c[i] = css_shorthand_length_specified(w[i], wl[i], true, LXB_CSS_NUMBER_FORM_CSSOM);
        if (c[i] == NULL) break;
    }
    if (n > 0 && i == n) out = n == 1 ? css_sh_strdup(c[0]) : css_sh_two_axis_value((const char *const *)c);
    free(c[0]);
    free(c[1]);
    return out;
}

/* `border-spacing`'s own value grammar, the one table longhand that is no keyword row. The answer is the
   SPECIFIED value, verbatim lengths, or NULL for a value the grammar does not admit, which is a declaration CSS
   Syntax drops. CSS Cascade §7.3's keywords have already been taken by the caller. */
static char *table_longhand_value(const char *longhand, const char *value)
{
    const char *w[2];
    size_t wl[2];
    int n, i;
    char *out;
    size_t len;

    DCHECK(strcmp(longhand, "border-spacing") == 0,
           "a longhand outside CSS 2.1 §17 Tables' four reached the table-property grammar. This function and "
           "`css_shorthand_validates_longhand`'s §17 arm are one list and have come apart, and the failure is "
           "silent in the direction that matters: a property with a grammar of its own would have that grammar "
           "replaced by `<length> <length>?`");
    /* CSS 2.1 §17.6.1 The separated borders model's `<length> <length>?`, and its own two sentences about what
       the components mean: "If one length is specified, it gives both the horizontal and vertical spacing. If
       two are specified, the first gives the horizontal spacing and the second the vertical spacing." Which of
       the two a reader gets is the COMPUTED value's question and not this one — this is the specified value,
       so a one-length declaration stays one length and core/css/css_computed_value.h's entry is what doubles
       it. A THIRD component is an invalid declaration, which the split reports by refusing to write past 2. */
    n = css_shorthand_components(value, w, wl, 2);
    if (n < 1) return NULL;
    for (i = 0; i < n; i++) {
        /* §17.6.1: "Lengths may not be negative." `sh_length_component` answers the PRODUCTION and not the
           range, so the sign is tested here exactly as css-backgrounds-3 §3.3's is for a border width. */
        if (wl[i] > 0 && w[i][0] == '-') return NULL;
        if (!sh_length_component(w[i], wl[i], false)) return NULL;
    }
    /* Rebuilt from the components rather than copied from `value`, so the specified value carries ONE space
       between two lengths however the author spaced the declaration — the same canonicalization every keyword
       grammar here performs, applied to the one production that has no keyword to canonicalize to. */
    len = wl[0] + ((n > 1) ? wl[1] + 1 : 0);
    out = lexbor_malloc(len + 1);
    CHECK(out != NULL, "cssom: OOM copying a `border-spacing` — a dropped one would read as undeclared, which "
                       "is CSS 2.1 §17.6.1's initial `0` and a different distance");
    memcpy(out, w[0], wl[0]);
    if (n > 1) {
        out[wl[0]] = ' ';
        memcpy(out + wl[0] + 1, w[1], wl[1]);
    }
    out[len] = '\0';
    return out;
}

bool css_shorthand_validates_longhand(const char *longhand)
{
    int side, part;
    CssKeywordSet set;
    bool settings;

    DCHECK(longhand != NULL, "the longhand-grammar question was asked about a NULL property name");
    /* CSS 2.1 §17.6.1's `border-spacing`, which lexbor's registry does not carry. */
    if (strcmp(longhand, "border-spacing") == 0) return true;
    /* css-contain-2 §2's `contain`, which lexbor's registry does not carry; core/css/css_contain.h owns its
       grammar. */
    if (strcmp(longhand, "contain") == 0) return true;
    /* css-sizing-4 §5.1's contain-intrinsic-*; core/css/css_contain_intrinsic_size.h owns their grammar. */
    if (css_contain_intrinsic_is(longhand)) return true;
    /* CSS Conditional 5 §5.1's and §5.2's two, which it does not carry either; core/css/css_container.h owns
       their grammars. */
    if (strcmp(longhand, "container-type") == 0 || strcmp(longhand, "container-name") == 0) return true;
    /* filter-effects-1 §5's `filter` and filter-effects-2 §2's `backdrop-filter`; core/css/css_filter.h owns
       their grammar. */
    if (strcmp(longhand, "filter") == 0 || strcmp(longhand, "backdrop-filter") == 0) return true;
    /* css-masking-1 §5.1's `clip-path`; core/css/css_basic_shape.h owns its grammar. */
    if (strcmp(longhand, "clip-path") == 0) return true;
    /* css-masking-1 Appendix A's `clip`; core/css/css_clip.h owns its grammar. */
    if (strcmp(longhand, "clip") == 0) return true;
    /* css-ui-4 §5.1.1's `cursor`; core/css/css_cursor.h owns its grammar. */
    if (strcmp(longhand, "cursor") == 0) return true;
    /* css-ui-4 §6.1's `user-select`; core/css/css_user_select.h owns its grammar. */
    if (strcmp(longhand, "user-select") == 0) return true;
    /* css-size-adjust-1 §3's `text-size-adjust`; core/css/css_text_size_adjust.h owns its grammar. */
    if (strcmp(longhand, "text-size-adjust") == 0) return true;
    /* css-fonts-4 §6.12 and §8.2's settings, whose grammars core/css/css_font_settings.h owns, and §8.1's keywords. */
    if (css_font_settings_property(longhand, &settings) || strcmp(longhand, "font-optical-sizing") == 0) return true;
    /* css-sizing-4 §4.1's `aspect-ratio`; core/css/css_aspect_ratio.h owns its grammar. */
    if (strcmp(longhand, "aspect-ratio") == 0) return true;
    /* Pointer Events 4 §7.1's `touch-action`; core/css/css_touch_action.h owns its grammar. */
    if (strcmp(longhand, "touch-action") == 0) return true;
    /* css-scrollbars-1 §2's and css-overflow-3 §5.2's two; core/css/css_scrollbar.h owns their grammars. */
    if (strcmp(longhand, "scrollbar-color") == 0 || strcmp(longhand, "scrollbar-gutter") == 0) return true;
    /* css-images-3 §4.6's `object-position`, a `<position>`; core/css/css_position_value.h. */
    if (strcmp(longhand, "object-position") == 0) return true;
    /* css-scroll-snap-1's scroll-padding and scroll-margin; core/css/css_scroll_offset.h owns their grammar. */
    if (css_scroll_offset_is(longhand)) return true;
    /* css-viewport-1 §4's `zoom`; core/css/css_zoom.h owns its grammar. */
    if (strcmp(longhand, "zoom") == 0) return true;
    if (css_sh_own_keyword_longhand(longhand, &set)) return true;
    /* css-backgrounds-3 §6.1's `box-shadow` and css-text-decor-4 §4's `text-shadow`; core/css/css_shadow.h. */
    if (strcmp(longhand, "box-shadow") == 0 || strcmp(longhand, "text-shadow") == 0) return true;
    /* SEVEN OF css-backgrounds-3 §2.10's EIGHT, for the same reason and with the same split: lexbor's registry
       carries `background-color` and none of the other seven, so §2.10's component owns their grammars and
       lexbor's parser owns the colour's. The question is FORWARDED rather than answered here, because the list
       and the grammar behind it are one statement in one file. */
    if (css_background_shorthand_validates_longhand(longhand)) return true;
    if (css_mask_shorthand_validates_longhand(longhand)) return true;
    /* CSS Animations 1 §4's eight, none of which lexbor types: core/css/css_animation_shorthand.h's grammars. */
    if (css_animation_shorthand_validates_longhand(longhand)) return true;
    /* CSS Transitions' five, likewise: core/css/css_transition_shorthand.h's grammars. */
    if (css_transition_shorthand_validates_longhand(longhand)) return true;
    /* css-lists-3 §3.3's image, whose initial value core/css/css_style_declaration.c records: lexbor's property
       registry does not carry it, so it reaches the cascade as a `__CUSTOM` holding the name and the RAW
       TOKENS, with nothing having validated them against its `Value:` line. */
    if (list_style_host_owns(longhand)) return true;
    /* css-grid-1 §7's six template and implicit-grid longhands, which lexbor's registry does not carry;
       core/css/css_grid_template.h owns their grammars. */
    if (css_grid_template_validates_longhand(longhand)) return true;
    /* css-grid-1 §8.3's four line-based placement longhands, likewise; core/css/css_grid_placement.h. */
    if (css_grid_placement_validates_longhand(longhand)) return true;
    if (corner_radius_is_flow_relative(longhand)) return true;
    part = border_part_index(longhand, &side);
    /* The widths and the flow-relative sides' styles and colours. The physical ones' are lexbor registry rows. */
    return part == 0 || (part > 0 && side >= BORDER_SIDE_PHYSICAL);
}

char *css_shorthand_longhand_value(const char *longhand, const char *value)
{
    bool variation;
    const char *w[1], *kw;
    size_t wl[1];
    int side, part = border_part_index(longhand, &side);
    CssKeywordSet set;

    (void)side;
    DCHECK(value != NULL, "a longhand declaration was validated with no value");
    /* css-values-5 "Appendix A: Arbitrary Substitution Functions" / "Resolving in Properties": "If a property
       value contains one or more arbitrary substitution functions, and all of those functions are themselves
       syntactically valid according to their argument grammars, the entire value’s grammar must be assumed to
       be valid at parse time." The grammar is asked after substitution, in core/css/css_computed_value.c. This
       is the scan the shorthand arm of css_style_declaration.c's collection asks. */
    if (css_var_references(value)) return css_sh_strdup(value);
    if (css_background_shorthand_validates_longhand(longhand))
        return css_background_shorthand_longhand_value(longhand, value);
    if (css_mask_shorthand_validates_longhand(longhand)) return css_mask_shorthand_longhand_value(longhand, value);
    if (css_animation_shorthand_validates_longhand(longhand))
        return css_animation_shorthand_longhand_value(longhand, value);
    if (css_transition_shorthand_validates_longhand(longhand))
        return css_transition_shorthand_longhand_value(longhand, value);
    DCHECK(css_shorthand_validates_longhand(longhand),
           "a longhand this component does not own the grammar of was routed through it — the predicate and "
           "this function are one list and have come apart, and the failure is silent in the direction that "
           "matters: a property lexbor DOES type would have its own parser's answer replaced by this one");
    /* CSS Cascade §7.3's keywords are a value for EVERY property, so they precede the property's own grammar
       and are handed on for §7's DEFAULTING step to resolve (css_computed_value.h says where that crashes). */
    if (css_wide_keyword(value)) return css_sh_strdup(value);
    if (strcmp(longhand, "border-spacing") == 0) return table_longhand_value(longhand, value);
    if (strcmp(longhand, "contain") == 0) {
        unsigned bits;

        return css_contain_parse(value, &bits) ? css_contain_serialize(bits) : NULL;
    }
    if (css_contain_intrinsic_is(longhand)) {
        char *axis[2];

        return css_contain_intrinsic_specified(value, 1, LXB_CSS_NUMBER_FORM_CSSOM, axis) ? axis[0] : NULL;
    }
    if (strcmp(longhand, "container-type") == 0) {
        unsigned bits;

        return css_container_type_parse(value, &bits) ? css_container_type_serialize(bits) : NULL;
    }
    if (strcmp(longhand, "container-name") == 0) return css_container_name_specified(value);
    if (strcmp(longhand, "filter") == 0 || strcmp(longhand, "backdrop-filter") == 0)
        return css_filter_specified(value);
    if (strcmp(longhand, "clip-path") == 0) return css_clip_path_specified(value);
    if (strcmp(longhand, "clip") == 0) return css_clip_specified(value);
    if (strcmp(longhand, "cursor") == 0) return css_cursor_specified(value);
    if (strcmp(longhand, "user-select") == 0) return css_user_select_specified(value);
    if (strcmp(longhand, "text-size-adjust") == 0) return css_text_size_adjust_specified(value);
    if (css_font_settings_property(longhand, &variation)) return css_font_settings_specified(value, variation);
    if (strcmp(longhand, "font-optical-sizing") == 0) {
        if (css_shorthand_components(value, w, wl, 1) != 1 || wl[0] != 4) return NULL;
        if (strncasecmp(w[0], "auto", 4) == 0) return css_sh_strdup("auto");
        return strncasecmp(w[0], "none", 4) == 0 ? css_sh_strdup("none") : NULL;
    }
    if (strcmp(longhand, "aspect-ratio") == 0) return css_aspect_ratio_specified(value);
    if (strcmp(longhand, "touch-action") == 0) return css_touch_action_specified(value);
    if (strcmp(longhand, "scrollbar-color") == 0) return css_scrollbar_color_specified(value);
    if (strcmp(longhand, "scrollbar-gutter") == 0) {
        kw = css_scrollbar_gutter_specified(value);
        return kw != NULL ? css_sh_strdup(kw) : NULL;
    }
    if (strcmp(longhand, "zoom") == 0) return css_zoom_specified(value);
    if (strcmp(longhand, "object-position") == 0) return css_position_specified(value, strlen(value), false);
    if (css_sh_own_keyword_longhand(longhand, &set)) {
        if (css_shorthand_components(value, w, wl, 1) != 1) return NULL;
        kw = css_sh_keyword_in(set, w[0], wl[0]);
        return kw != NULL ? css_sh_strdup(kw) : NULL;
    }
    if (css_scroll_offset_is(longhand))
        return css_shorthand_components(value, w, wl, 1) == 1 ? css_scroll_offset_component(longhand, w[0], wl[0], LXB_CSS_NUMBER_FORM_CSSOM) : NULL;
    if (strcmp(longhand, "box-shadow") == 0) return css_shadow_specified(value, CSS_SHADOW_BOX);
    if (strcmp(longhand, "text-shadow") == 0) return css_shadow_specified(value, CSS_SHADOW_TEXT);
    /* css-lists-3 §3.3's grammar, AFTER §7.3's keywords, which its `Value:` line does not name. */
    if (list_style_host_owns(longhand)) return list_style_longhand_value(longhand, value);
    if (css_grid_template_validates_longhand(longhand)) return css_grid_template_longhand_value(longhand, value);
    if (css_grid_placement_validates_longhand(longhand)) return css_grid_placement_longhand_value(longhand, value);
    if (corner_radius_is_flow_relative(longhand)) return corner_radius_specified(value);
    /* One component of §3.3's, §3.2's or §3.1's grammar. */
    DCHECK(part >= 0, "a longhand outside every grammar this component owns reached its last one");
    if (css_shorthand_components(value, w, wl, 1) != 1) return NULL;
    return border_part_component(part, w[0], wl[0], LXB_CSS_NUMBER_FORM_CSSOM);
}

/* ---- CSSOM §6.6's REVERSE DIRECTION -----------------------------------------------------------------------
 *
 * THE FORWARD DIRECTION ABOVE ANSWERS ONE QUESTION AT A TIME — what does this declaration give that longhand
 * — and the cascade never needs another, because it resolves one property for one element. CSSOM §6.6's
 * SERIALIZE A CSS DECLARATION BLOCK asks the mirror question and cannot be written without it: given the whole
 * set of declarations, which shorthand covers a group of them, and what value would that shorthand carry.
 * Its declaration loop is "if property maps to one or more shorthand properties, let shorthands be an array of
 * those shorthand properties, IN PREFERRED ORDER", and its shorthand loop then needs the shorthand's OWN
 * longhand list to ask whether all of them are present.
 *
 * SO THE TABLE IS THE COMPONENT, AND THE TWO DIRECTIONS ARE TWO READINGS OF IT. The reverse reading is derived
 * by scanning the rows rather than typed a second time, which is the only way "margin-top's shorthands" and
 * "margin's longhands" cannot come apart — and the forward reading is tied to it by css_shorthand_init's round
 * trip, which runs EVERY row's fixture through the expansion and back, so a longhand added to a row with no
 * branch to expand it crashes at init.
 *
 * EVERY ROW IN THE TABLE IS EXPANDED, and `border-color` was the one that was not. Putting four `border-*-color`
 * declarations lexbor TYPED back together needs no grammar of this component's — the values are already
 * canonical — while taking `border-color: red green` APART needs the `<color>` production, so the row sat in the
 * table with an `expands: false` flag beside it. What that flag actually bought was a `border-color: red` that
 * set NO longhand: the cascade read every `border-*-color` as undeclared, and css_shorthand_complete_for
 * answered FALSE for the four of them so every consumer that asserts completeness crashed on them. The `<color>`
 * production is core/css/css_color.h's — the agent's ONE `<color>`, the same parse the colour well and the
 * canvas go through — so it is ASKED, the row expands like every other, and the flag is deleted.
 *
 * WHAT IS DELIBERATELY NOT IN THE TABLE AT ALL: every CSS shorthand this engine has no grammar for.
 * css_shorthand_is_shorthand answers FALSE for each, and the block serialization then emits their longhands
 * separately — css-backgrounds-3 §5.7's `border-image` is one such, and css_shorthand_complete_for leaves its
 * five longhands incomplete rather than claiming them.
 *
 * A row's kind is its grammar's shape, which is why `flex` is a kind of its own. css-flexbox-1 §7.1 "The flex
 * Shorthand"'s `flex` is `none | [ <'flex-grow'> <'flex-shrink'>? || <'flex-basis'> ]`, which is not
 * CSS_SH_ALL_OF's rule: it puts an ordered pair inside the `||`, and §7.1 gives its omitted components
 * defaults that are not their longhands' `Initial:` lines — "When omitted, it is set to 1" for both factors against a `flex-grow` initial
 * of 0, and "When omitted from the flex shorthand, its specified value is 0" for the basis against an initial
 * of `auto`. So neither direction of CSS_SH_ALL_OF is its rule: the expansion cannot fill an omitted term from
 * this table's `initial` list, and the serialization cannot omit a term for holding one. CSS_SH_FLEX is that
 * pair of rules and nothing else; the reason it is a KIND rather than a wider CSS_SH_ALL_OF is that widening
 * one would make the `initial` field mean two things at once, and the field a row states its `Initial:` lines
 * in is the field the omission rule reads.
 *
 * AND TWO ROWS' GRAMMARS ARE NOT HERE. css-fonts-4 §2.7's `font` is a positional SEQUENCE with an unordered
 * optional prefix, an infix `/` and a trailing comma-list, over six component grammars nothing else in this
 * engine has; css-backgrounds-3 §2.10's `background` is a comma-separated LIST OF LAYERS whose final layer has
 * one more term than the others, with an infix inside one term and two terms over one keyword set that ORDER
 * tells apart. Both are a different shape from the four kinds above, which are each arithmetic over ONE
 * component grammar applied to ONE value. core/css/css_font_shorthand.h owns §2.7 and
 * core/css/css_background_shorthand.h owns §2.10; this table owns the rows, and CSS_SH_FONT and
 * CSS_SH_BACKGROUND are the seams. */

/* HOW A SHORTHAND'S VALUE IS PUT BACK TOGETHER — CSSOM §6.7.2's "serialize a CSS value ... with a list", which
   is "serialize a CSS value from a hypothetical declaration of the property shorthand with its value
   representing the combined values of the declarations in list", under §6.7.2's two syntactic rules: reorder
   `||` terms into the property's canonical order, and OMIT any component that can be dropped or shortened
   without changing the meaning. Each kind is one grammar's answer to those two rules, run backwards. */
typedef enum {
    CSS_SH_FOUR_SIDE,   /* CSS 2.1 §8.3's rotation reversed: top/right/bottom/left with the tail dropped */
    CSS_SH_TWO_AXIS,    /* css-overflow §3.1's `{1,2}`: the second omitted when it equals the first */
    CSS_SH_ALL_OF,      /* an n-term `||`, each term omitted when it holds that longhand's initial; the
                           count is the row's own `n` */
    CSS_SH_FLEX,        /* css-flexbox-1 §7.1's `flex`: an ordered factor pair inside a `||`, whose omitted
                           components take §7.1's own defaults rather than their longhands' `Initial:` lines */
    CSS_SH_BORDER,      /* §3.4's `border`: one triple common to all four sides, over an untouched border-image */
    CSS_SH_BORDER_AXIS, /* css-logical-1 §4.5.4's `border-block` and `border-inline`: one triple common to two sides */
    CSS_SH_FONT,        /* css-fonts-4 §2.7's `font`, whose grammar is core/css/css_font_shorthand.h's */
    CSS_SH_LIST_STYLE,  /* css-lists-3 §3.6's `list-style`: CSS_SH_ALL_OF's `||` in the SERIALIZATION direction
                           — which is why its row still carries the per-longhand `initial` list that rule reads
                           — over an EXPANSION whose `none` is distributed across two terms rather than
                           assigned to one. See that section's block above `LH_LIST_STYLE` */
    CSS_SH_ANIMATION,   /* CSS Animations 1 §4.9's `animation`, a list whose grammar is
                           core/css/css_animation_shorthand.h's */
    CSS_SH_TRANSITION,  /* CSS Transitions 2 §2.6's `transition`, core/css/css_transition_shorthand.h's */
    CSS_SH_BACKGROUND,  /* css-backgrounds-3 §2.10's `background`, whose grammar is a LIST OF LAYERS and lives
                           in core/css/css_background_shorthand.h */
    CSS_SH_MASK,        /* css-masking-1 §7.9's `mask`, core/css/css_mask_shorthand.h's */
    CSS_SH_GRID_TEMPLATE,   /* css-grid-1 §7.4's `grid-template`, whose grammar is core/css/css_grid_template.h's */
    CSS_SH_GRID,            /* css-grid-1 §7.8's `grid`, the same component's */
    CSS_SH_GRID_PLACEMENT,  /* css-grid-1 §8.4's three placement shorthands, whose grammar is
                               core/css/css_grid_placement.h's */
    CSS_SH_CONTAINER,       /* CSS Conditional 5 §5.3's `container`, whose grammar is core/css/css_container.h's */
    CSS_SH_OUTLINE,         /* css-ui-4 §3.1's `outline`: each longhand that is `initial` left out (Chrome's) */
    CSS_SH_LEXBOR           /* a shorthand lexbor's property registry carries: its grammar, its longhands and
                               both directions between them are the registry row's */
} CssShKind;

typedef struct {
    const char *name;
    const char *const *longhands;
    unsigned n;
    CssShKind kind;
    /* ONE FIXTURE VALUE, in the canonical form the round trip must reproduce — expand it into every longhand,
       consolidate the results back, and the string must come out unchanged. Every row carries one, because
       css_shorthand_component answers for every row's every longhand: a row that did not was a shorthand whose
       declarations set NOTHING, and the flag that used to record that is deleted with the row that had it. */
    const char *probe;
    /* THE TWO `||` KINDS ONLY — CSS_SH_ALL_OF and CSS_SH_LIST_STYLE — each longhand's own `Initial:` line, in
       the row's canonical order. §6.7.2's rule is "If component values can be omitted or replaced with a
       shorter representation without changing the meaning of the value, omit/replace them.", and a term
       holding its initial is exactly one that can be, so this list is the omission's DATA and belongs to the
       row rather than to the algorithm. It is the SAME list the forward expansion fills an omitted term from,
       which is what keeps the two directions one statement. NULL for every other kind, asserted.
       IT IS TWO KINDS AND NOT ONE BECAUSE A KIND NAMES THE EXPANSION'S RULE, AND THIS FIELD IS THE
       SERIALIZATION'S: css-lists-3 §3.6 "Styling Markers: the list-style shorthand property" serializes by
       exactly the `||` rule and expands by a different one, so widening the kind would have made the field
       mean two things at once — which is the argument CSS_SH_FLEX is a kind for, read from the other side. */
    const char *const *initial;
    /* THE SAME TWO KINDS ONLY — the SHORTHAND'S OWN `Initial:` line, for the case where every term is omitted
       and the omission would leave the empty string, which matches no production of any of these grammars.
       IT IS NULL WHERE THE PROPERTY DEFINITION STATES NONE, which is what separates the one row that states
       one from the three that do not: css-inline-3 §4.2 gives `vertical-align` an `Initial:` line of
       `baseline`, so an all-initial list has a value it can be written as; css-backgrounds-3 §3.4's
       `border-<side>` and css-lists-3 §3.6's `list-style` each give "see individual properties", so they have none and §6.7.2's "cannot exactly represent" arm is the answer
       instead. css_shorthand_init asserts that a stated one EXPANDS BACK to this row's own initials, so the
       two cannot state different faces of one value. */
    const char *whole_initial;
} CssShorthandRow;

/* CSS Conditional 5 §5.3's two, in its `Value:` line's order. */
static const char *const LH_CONTAINER[] = { "container-name", "container-type" };
static const char *const LH_BORDER_WIDTH[] = {
    "border-top-width", "border-right-width", "border-bottom-width", "border-left-width"
};
static const char *const LH_BORDER_STYLE[] = {
    "border-top-style", "border-right-style", "border-bottom-style", "border-left-style"
};
static const char *const LH_BORDER_COLOR[] = {
    "border-top-color", "border-right-color", "border-bottom-color", "border-left-color"
};
static const char *const LH_BORDER_TOP[]    = { "border-top-width", "border-top-style", "border-top-color" };
static const char *const LH_BORDER_RIGHT[]  = { "border-right-width", "border-right-style", "border-right-color" };
static const char *const LH_BORDER_BOTTOM[] = { "border-bottom-width", "border-bottom-style", "border-bottom-color" };
static const char *const LH_BORDER_LEFT[]   = { "border-left-width", "border-left-style", "border-left-color" };
/* §3.4's `border` — the twelve side longhands and the five `border-image` ones it resets. Grouped by PART
   rather than by side, because CSS_SH_BORDER reads them positionally: 0-3 widths, 4-7 styles, 8-11 colors,
   12-16 image. §6.6.1's getPropertyValue walks the same list "in canonical order" and is order-insensitive
   there — it requires every one of them and stops at the first that is missing. */
static const char *const LH_BORDER[] = {
    "border-top-width", "border-right-width", "border-bottom-width", "border-left-width",
    "border-top-style", "border-right-style", "border-bottom-style", "border-left-style",
    "border-top-color", "border-right-color", "border-bottom-color", "border-left-color",
    "border-image-source", "border-image-slice", "border-image-width",
    "border-image-outset", "border-image-repeat",
};

/* IN ASCENDING NAME ORDER, asserted by css_shorthand_init — the preferred-order sort's first step is
   lexicographic, and a table that is already sorted is what makes that step a scan instead of a comparison
   nobody would notice going wrong. */
static const CssShorthandRow SHORTHANDS[] = {
    /* css-backgrounds-3 §2.10. The fixture names EVERY term of one `<final-bg-layer>`, each away from its own
       initial and in the grammar's canonical order, so the round trip exercises the whole partition at once —
       an `<image>`, a two-component `<bg-position>`, the `/` infix and its `<bg-size>`, a `<repeat-style>`, an
       `<attachment>`, the ONE-value `<visual-box>` form (§2.10: "if one <visual-box> value is present then it
       sets both background-origin and background-clip to that value") and the colour only the final layer may
       carry. `10em auto` and the one-value box are the two places the two directions could disagree and not be
       noticed: the first is §2.9.1's always-two-values serialization, and the second is the rule that a single
       box is not the same fact as two equal ones. */
    /* CSS Animations 1 §4.9: every term of one `<single-animation>`, each away from its own initial but the
       delay, in the order the serialization writes them. */
    { "animation",     CSS_ANIMATION_SHORTHAND_LONGHANDS, CSS_ANIMATION_SHORTHAND_N, CSS_SH_ANIMATION,
      "1s linear 0s infinite alternate both paused spin", NULL, NULL },
    { "background",    CSS_BACKGROUND_SHORTHAND_LONGHANDS, CSS_BACKGROUND_SHORTHAND_N, CSS_SH_BACKGROUND,
      "url(\"chess.png\") 40% 50% / 10em auto round fixed border-box gray", NULL, NULL },
    { "border",        LH_BORDER,        17, CSS_SH_BORDER,    "1px solid red", NULL, NULL },
    /* css-logical-1 §4.5's, with a side's omitted terms as `initial`. */
    { "border-block", LH_BORDER_BLOCK, 6, CSS_SH_BORDER_AXIS, "1px solid red", NULL, NULL },
    { "border-block-color", LH_BORDER_BLOCK_COLOR, 2, CSS_SH_TWO_AXIS, "red green", NULL, NULL },
    { "border-block-end", LH_BORDER_BLOCK_END, 3, CSS_SH_OUTLINE, "1px solid red", NULL, NULL },
    { "border-block-start", LH_BORDER_BLOCK_START, 3, CSS_SH_OUTLINE, "1px solid red", NULL, NULL },
    { "border-block-style", LH_BORDER_BLOCK_STYLE, 2, CSS_SH_TWO_AXIS, "solid dashed", NULL, NULL },
    { "border-block-width", LH_BORDER_BLOCK_WIDTH, 2, CSS_SH_TWO_AXIS, "1px 2px", NULL, NULL },
    { "border-bottom", LH_BORDER_BOTTOM,  3, CSS_SH_ALL_OF,    "1px solid red", BORDER_PART_INITIAL, NULL },
    { "border-color",  LH_BORDER_COLOR,   4, CSS_SH_FOUR_SIDE, "red green", NULL, NULL },
    { "border-inline", LH_BORDER_INLINE, 6, CSS_SH_BORDER_AXIS, "1px solid red", NULL, NULL },
    { "border-inline-color", LH_BORDER_INLINE_COLOR, 2, CSS_SH_TWO_AXIS, "red green", NULL, NULL },
    { "border-inline-end", LH_BORDER_INLINE_END, 3, CSS_SH_OUTLINE, "1px solid red", NULL, NULL },
    { "border-inline-start", LH_BORDER_INLINE_START, 3, CSS_SH_OUTLINE, "1px solid red", NULL, NULL },
    { "border-inline-style", LH_BORDER_INLINE_STYLE, 2, CSS_SH_TWO_AXIS, "solid dashed", NULL, NULL },
    { "border-inline-width", LH_BORDER_INLINE_WIDTH, 2, CSS_SH_TWO_AXIS, "1px 2px", NULL, NULL },
    { "border-left",   LH_BORDER_LEFT,    3, CSS_SH_ALL_OF,    "1px solid red", BORDER_PART_INITIAL, NULL },
    { "border-right",  LH_BORDER_RIGHT,   3, CSS_SH_ALL_OF,    "1px solid red", BORDER_PART_INITIAL, NULL },
    { "border-style",  LH_BORDER_STYLE,   4, CSS_SH_FOUR_SIDE, "solid", NULL, NULL },
    { "border-top",    LH_BORDER_TOP,     3, CSS_SH_ALL_OF,    "1px solid red", BORDER_PART_INITIAL, NULL },
    { "border-width",  LH_BORDER_WIDTH,   4, CSS_SH_FOUR_SIDE, "1px", NULL, NULL },
    /* CSS Conditional 5 §5.3. The fixture names both terms, each away from its initial, so the round trip
       exercises the `/` and both grammars. */
    { "contain-intrinsic-size", LH_CONTAIN_INTRINSIC, 2, CSS_SH_TWO_AXIS, "auto 1px none", NULL, NULL },
    { "container",     LH_CONTAINER,      2, CSS_SH_CONTAINER, "card main / inline-size", NULL, NULL },
    /* css-flexbox-1 §7.1. The fixture names ALL THREE components with each away from its own OMITTED default
       — 2 against a default grow of 1, 3 against a default shrink of 1, `10px` against a default basis of 0 —
       which is the condition under which every one of them is written out, so the round trip exercises the
       whole `||` in the one arrangement that shows all of it. The arrangements one fixture cannot reach (the
       basis BEFORE the factors, `none`, and §7.1's unitless-zero rule) are asserted separately by
       css_shorthand_init, because each of them is a DIFFERENT sentence of §7.1 rather than another value of
       the same one. THE FIXTURE IS NOT `0 1 auto`: that is §7.1's `Initial:` line, and it is the one triple
       whose every component is at its LONGHAND's initial rather than at its omitted default, so a round trip
       over it would exercise the omission rule at none of its three terms. */
    { "flex",          LH_FLEX,           3, CSS_SH_FLEX,      "2 3 10px", NULL, NULL },
    /* §2.7's own longhand list, taken from the component that owns the grammar so the ORDER the serialization
       reads positionally and the order the expansion writes are ONE statement in ONE file. The fixture is the
       shortest value §2.7's grammar admits — its `<'font-size'>` and `<'font-family'>#` are both required and
       everything else is optional — so the round trip exercises all nineteen longhands (the seven set, and the
       twelve reset to their initial values) without depending on how any one component canonicalizes. */
    { "font", CSS_FONT_SHORTHAND_LONGHANDS, CSS_FONT_SHORTHAND_N, CSS_SH_FONT, "12px sans-serif", NULL, NULL },
    /* css-grid-1 §7.8 and §7.4. `grid`'s fixture is the row-flow form with every optional term present, the one
       arrangement that sets four of its six longhands away from their initials; `grid-template`'s is the
       ASCII-art form with names spliced between two rows, a size omitted (`auto`), a minmax() and a column list,
       which exercises every rule of §7.4's third arm and of its serialization at once. */
    { "grid", CSS_GRID_LONGHANDS, CSS_GRID_N, CSS_SH_GRID, "auto-flow dense 10px / 1fr 2fr", NULL, NULL },
    /* css-grid-1 §8.4. Each fixture writes every longhand with no trailing value §8.4 would restore, so the round
       trip keeps all of them, and together they reach each form of §8.3's `<grid-line>`. */
    { "grid-area", CSS_GRID_AREA_LONGHANDS, CSS_GRID_AREA_N, CSS_SH_GRID_PLACEMENT, "a / 2 / span 3 / -1 b",
      NULL, NULL },
    { "grid-column", CSS_GRID_COLUMN_LONGHANDS, 2, CSS_SH_GRID_PLACEMENT, "b / auto", NULL, NULL },
    { "grid-row", CSS_GRID_ROW_LONGHANDS, 2, CSS_SH_GRID_PLACEMENT, "2 a / span b", NULL, NULL },
    { "grid-template", CSS_GRID_LONGHANDS, CSS_GRID_TEMPLATE_N, CSS_SH_GRID_TEMPLATE,
      "[a] \"x y\" 10px [b c] \"z z\" / 1fr minmax(0px, 2fr)", NULL, NULL },
    /* css-position-3 §3.2's three rows. `inset`'s four components all differ, so the rotation writes all four;
       each `{1,2}` pair differs, since an equal pair serializes back to one word. Each component is in the
       canonical form its longhand's registry serialization writes. */
    { "inset",        SIDES,           4, CSS_SH_FOUR_SIDE, "auto 0px 10% 2px", NULL, NULL },
    { "inset-block",  LH_INSET_BLOCK,  2, CSS_SH_TWO_AXIS,  "auto 4px",       NULL, NULL },
    { "inset-inline", LH_INSET_INLINE, 2, CSS_SH_TWO_AXIS,  "3% auto",        NULL, NULL },
    /* css-lists-3 §3.6. The fixture names ALL THREE terms, in the grammar's canonical order and none of them
       at its own initial, so the round trip exercises the whole `||` in the one arrangement that writes every
       term. The arrangements one fixture cannot reach are each a DIFFERENT sentence of §3.6 — its own four
       worked examples of the `none` distribution, the `||` in another order, a `<string>` carrying a space and
       css-counter-styles-3 §4's `symbols()` — and are asserted separately by css_shorthand_init. THE FIXTURE IS
       NOT `outside none disc`: that is each longhand's own `Initial:` line, and a round trip over it would
       exercise the omission rule at none of its three terms and answer §6.7.2's "cannot exactly represent" arm
       for all of them at once. */
    { "list-style",    LH_LIST_STYLE,     3, CSS_SH_LIST_STYLE, "inside url(bullet.png) upper-roman",
      LIST_STYLE_INITIAL, NULL },
    /* css-logical-1 §4.2's two rows: `auto`, a negative length and a percentage, which `<'margin-top'>` admits. */
    { "margin-block",  LH_MARGIN_BLOCK,   2, CSS_SH_TWO_AXIS,  "auto -2px",       NULL, NULL },
    { "margin-inline", LH_MARGIN_INLINE,  2, CSS_SH_TWO_AXIS,  "3% auto",         NULL, NULL },
    /* css-masking-1 §7.9: every term away from its initial, in the order the serialization writes them. */
    { "mask",          CSS_MASK_SHORTHAND_LONGHANDS, CSS_MASK_SHORTHAND_N, CSS_SH_MASK,
      "url(\"m.png\") 40% 50% / 10em auto round fill-box no-clip exclude luminance", NULL, NULL },
    /* css-ui-4 §3.1. */
    { "outline",       LH_OUTLINE,        3, CSS_SH_OUTLINE,   "red solid 1px", NULL, NULL },
    /* css-overscroll-1 §4.1. */
    { "overscroll-behavior", LH_OVERSCROLL, 2, CSS_SH_TWO_AXIS, "none contain", NULL, NULL },
    /* css-logical-1 §4.4's two rows. */
    { "padding-block", LH_PADDING_BLOCK,  2, CSS_SH_TWO_AXIS,  "3% 4px",          NULL, NULL },
    { "padding-inline", LH_PADDING_INLINE, 2, CSS_SH_TWO_AXIS, "0px 2em",         NULL, NULL },
    /* css-scroll-snap-1 §5.1's and §4.2's, a negative length being §5.1's alone and `auto` and a percentage §4.2's. */
    { "scroll-margin", LH_SCROLL_MARGIN,  4, CSS_SH_FOUR_SIDE, "1px -2em 0px 3px", NULL, NULL },
    { "scroll-margin-block",  LH_SCROLL_MARGIN_BLOCK,  2, CSS_SH_TWO_AXIS, "1px -2em", NULL, NULL },
    { "scroll-margin-inline", LH_SCROLL_MARGIN_INLINE, 2, CSS_SH_TWO_AXIS, "0px 3px",  NULL, NULL },
    { "scroll-padding", LH_SCROLL_PADDING, 4, CSS_SH_FOUR_SIDE, "auto 0px 10% 2px", NULL, NULL },
    { "scroll-padding-block",  LH_SCROLL_PADDING_BLOCK,  2, CSS_SH_TWO_AXIS, "auto 4px", NULL, NULL },
    { "scroll-padding-inline", LH_SCROLL_PADDING_INLINE, 2, CSS_SH_TWO_AXIS, "3% auto",  NULL, NULL },
    /* CSS Transitions 2 §2.6: every term of one `<single-transition>` away from its initial, in the order the
       specified serialization writes them. */
    { "transition",    CSS_TRANSITION_SHORTHAND_LONGHANDS, CSS_TRANSITION_SHORTHAND_N, CSS_SH_TRANSITION,
      "opacity 1s linear 2s allow-discrete", NULL, NULL },
    /* css-inline-3 §4.2. The fixture names all three terms, in the grammar's canonical order and none of them
       at its initial, so the round trip exercises every arm of the partition at once — a `[first|last]`, an
       `<'alignment-baseline'>` and an `<'baseline-shift'>` keyword. */
    { "vertical-align", LH_VERTICAL_ALIGN, 3, CSS_SH_ALL_OF, "first middle super",
      VERTICAL_ALIGN_INITIAL, "baseline" },
};

/* EVERY SHORTHAND, in ascending name order: the table above merged with the rows of lexbor's property registry
   that carry longhands (CSS_SH_LEXBOR, whose grammar and expansion are the registry's). Built once per process
   by css_sh_rows_build from immutable data; every reader of the set reads this and never SHORTHANDS. The
   arrays are sized by the two sources' own extents. */
static CssShorthandRow g_rows[CSS_SH_N(SHORTHANDS) + LXB_CSS_PROPERTY__LAST_ENTRY];
static const char *g_lexbor_longhands[LXB_CSS_PROPERTY__LAST_ENTRY][CSS_SHORTHAND_MAX_LONGHANDS];
static unsigned g_rows_n;

static void css_sh_rows_build(void)
{
    CssShorthandRow lex[LXB_CSS_PROPERTY__LAST_ENTRY];
    unsigned nl = 0, i = 0, j = 0;
    uintptr_t id;
    size_t k;

    for (id = LXB_CSS_PROPERTY__CUSTOM + 1; id < LXB_CSS_PROPERTY__LAST_ENTRY; id++) {
        const lxb_css_entry_data_t *e = lxb_css_property_by_id(id);

        if (e->longhands == NULL) continue;
        CHECK(e->longhands_length >= 2 && e->longhands_length <= CSS_SHORTHAND_MAX_LONGHANDS
              && e->longhand != NULL && e->compose != NULL,
              "cssom: a lexbor shorthand row has fewer than two longhands, more than CSS_SHORTHAND_MAX_LONGHANDS, "
              "or no expansion callbacks; the generator (engine/lexbor/utils/lexbor/css/names.py) emits all four");
        for (k = 0; k < e->longhands_length; k++)
            g_lexbor_longhands[nl][k] = (const char *)lxb_css_property_by_id(e->longhands[k])->name;
        lex[nl] = (CssShorthandRow){ (const char *)e->name, g_lexbor_longhands[nl], (unsigned)e->longhands_length,
                                     CSS_SH_LEXBOR, NULL, NULL, NULL };
        nl++;
    }
    /* lexbor's registry is generated in name order, so both sources are sorted and one merge orders the set. */
    while (i < CSS_SH_N(SHORTHANDS) || j < nl) {
        if (j == nl || (i < CSS_SH_N(SHORTHANDS) && strcmp(SHORTHANDS[i].name, lex[j].name) < 0))
            g_rows[g_rows_n++] = SHORTHANDS[i++];
        else
            g_rows[g_rows_n++] = lex[j++];
    }
}

static const CssShorthandRow *css_sh_row(const char *name)
{
    unsigned i;

    CHECK(g_rows_n != 0, "the shorthand set was read before css_shorthand_init built it");
    for (i = 0; i < g_rows_n; i++)
        if (strcmp(g_rows[i].name, name) == 0) return &g_rows[i];
    return NULL;
}

/* css-backgrounds-3 §4.1's `<length-percentage [0,∞]>`, whose math function is clamped where it is used. */
static bool radius_component(const char *w, size_t n)
{
    return n > 0 && w[0] != '-' && sh_length_component(w, n, true);
}

bool css_shorthand_corner_radius_valid(const char *value)
{
    const char *w[2];
    size_t wl[2];
    int n = css_shorthand_components(value, w, wl, 2), i;

    for (i = 0; i < n; i++)
        if (!radius_component(w[i], wl[i])) return false;
    return n > 0;
}

/* §4.1's `border-radius: <length-percentage>{1,4} [ / <length-percentage>{1,4} ]?` for corner `corner` of its longhands,
   "given in the order top-left, top-right, bottom-right, bottom-left" and rotated as §8.3's four sides are, over a value
   with a math function, which lexbor's row does not read. OWNED; NULL outside the grammar. */
static char *border_radius_component(const char *value, int corner)
{
    const char *w[9], *h, *v;
    size_t wl[9], hl, vl;
    int n = css_shorthand_components(value, w, wl, 9), slash = n, i, down;
    char *out;

    for (i = 0; i < n; i++) {
        if (wl[i] == 1 && w[i][0] == '/' && slash == n) slash = i;
        else if (!radius_component(w[i], wl[i])) return NULL;
    }
    down = slash < n ? n - slash - 1 : 0;
    if (slash < 1 || slash > 4 || down > 4 || (slash < n && down < 1)) return NULL;
    i = SIDE_OF[slash][corner];
    h = w[i];
    hl = wl[i];
    if (down > 0) i = slash + 1 + SIDE_OF[down][corner];
    v = w[i];
    vl = wl[i];
    if (hl == vl && memcmp(h, v, hl) == 0) return css_sh_dupn(h, hl);
    out = lexbor_malloc(hl + vl + 2);
    CHECK(out != NULL, "cssom: OOM expanding a `border-radius`");
    memcpy(out, h, hl);
    out[hl] = ' ';
    memcpy(out + hl + 1, v, vl);
    out[hl + 1 + vl] = '\0';
    return out;
}

/* css_shorthand_component for a CSS_SH_LEXBOR row: TRUE when `shorthand` is one, with `*out` the longhand's
   specified value, its numbers in `form`, or NULL for a longhand it does not set or a value its grammar does not
   admit. */
static bool css_sh_lexbor_expands(const char *shorthand, const char *value, const char *longhand,
                                  lxb_css_number_form_t form, char **out)
{
    const CssShorthandRow *row = css_sh_row(shorthand);
    const lxb_css_entry_data_t *e;
    const lxb_css_rule_declaration_t *d;
    CssValueParse vp;
    unsigned i;

    if (row == NULL || row->kind != CSS_SH_LEXBOR) return false;
    *out = NULL;
    for (i = 0; i < row->n && strcmp(row->longhands[i], longhand) != 0; i++) {}
    if (i == row->n) return true;
    /* css-cascade-5 §3 "Shorthand Properties": a CSS-wide keyword sets every longhand to itself, including the
       ones (`revert-layer`, `revert-rule`) lexbor's grammar does not carry. */
    if (css_wide_keyword(value)) {
        *out = css_sh_strdup(value);
        return true;
    }
    e = lxb_css_property_by_name((const lxb_char_t *)shorthand, strlen(shorthand));
    DCHECK(e != NULL && e->longhands_length == row->n, "a CSS_SH_LEXBOR row is not its registry entry");
    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, e->unique, value, strlen(value));
    if (d != NULL) {
        void *lv = e->longhand(vp.mem, d->u.user, i);

        CHECK(lv != NULL, "cssom: OOM expanding a lexbor shorthand into a longhand");
        *out = css_value_parse_serialize(&vp, lv, e->longhands[i], form);
    } else if (strcmp(shorthand, "border-radius") == 0) {
        *out = border_radius_component(value, (int)i);
    }
    css_value_parse_end(&vp);
    return true;
}

/* CSSOM §6.7.2 "Serializing CSS Values" for a CSS_SH_LEXBOR row: each longhand's value parsed by its own
   grammar, composed by the registry into the shorthand's value and serialized, numbers in `form`. NULL where no
   value of the shorthand sets the longhands to `values`. CSS-wide keywords and pending substitutions are
   answered by the caller before this. */
static char *css_sh_lexbor_value(const CssShorthandRow *row, const char *const *values, lxb_css_number_form_t form)
{
    const lxb_css_entry_data_t *e = lxb_css_property_by_name((const lxb_char_t *)row->name, strlen(row->name));
    const void *parsed[CSS_SHORTHAND_MAX_LONGHANDS];
    CssValueParse vp;
    void *whole = NULL;
    char *out = NULL;
    unsigned i;

    DCHECK(e != NULL && e->longhands_length == row->n, "a CSS_SH_LEXBOR row is not its registry entry");
    css_value_parse_begin(&vp);
    for (i = 0; i < row->n; i++) {
        const lxb_css_rule_declaration_t *d = css_value_parse(&vp, e->longhands[i], values[i], strlen(values[i]));

        if (d == NULL) break;
        parsed[i] = d->u.user;
    }
    if (i == row->n) {
        CHECK(e->compose(vp.mem, parsed, &whole) == LXB_STATUS_OK, "cssom: OOM composing a lexbor shorthand");
        if (whole != NULL) out = css_value_parse_serialize(&vp, whole, e->unique, form);
    }
    css_value_parse_end(&vp);
    return out;
}

const char *const *css_shorthand_longhands(const char *shorthand, unsigned *pn)
{
    const CssShorthandRow *row;

    DCHECK(shorthand != NULL && pn != NULL,
           "the shorthand's longhand list was asked for with no name or nowhere to report the count");
    row = css_sh_row(shorthand);
    *pn = row ? row->n : 0;
    return row ? row->longhands : NULL;
}

bool css_shorthand_is_shorthand(const char *name)
{
    DCHECK(name != NULL, "the shorthand question was asked about a NULL property name");
    return css_sh_row(name) != NULL;
}

const char *css_shorthand_name_at(unsigned i)
{
    CHECK(g_rows_n != 0, "the shorthand set was read before css_shorthand_init built it");
    return i < g_rows_n ? g_rows[i].name : NULL;
}

const char *css_shorthand_property_named(const char *name)
{
    const CssShorthandRow *row;

    DCHECK(name != NULL, "CSSOM §2's supported-property question was asked about no name at all");
    row = css_sh_row(name);
    return row ? row->name : NULL;
}

/* CSSOM §6.6's PREFERRED ORDER is a definition, not a UA preference, and it is FOUR steps applied in its own
   order — each a stable rearrangement of the one before, so the last is the primary key and the first is the
   tie-break. Written out step by step rather than collapsed into one comparator, because the collapsed form is
   where the tie-break silently inverts.
   THE NUMBERS BELOW ARE THE COMMITTED CORPUS'S AND THE LIVE DRAFT HAS FIVE OF THEM, so a reader renumbering
   them against the draft re-points every label after its inserted second step — core/css/css_shorthand.h's
   entry for `css_shorthand_shorthands_of` carries what that insertion is, why its population over this table
   is empty today, and why only the removal and not the re-spelling is outstanding. */
static bool css_sh_prefixed(const char *s) { return s[0] == '-'; }

static bool css_sh_prefixed_not_webkit(const char *s)
{
    static const char WK[] = "-webkit-";

    return s[0] == '-' && strncmp(s, WK, sizeof WK - 1) != 0;
}

static void css_sh_move_last(const char **v, unsigned n, bool (*pred)(const char *))
{
    unsigned i, at = 0;
    const char *keep[CSS_SHORTHAND_MAX_OF], *moved[CSS_SHORTHAND_MAX_OF];
    unsigned nk = 0, nm = 0;

    for (i = 0; i < n; i++) {
        if (pred(v[i])) moved[nm++] = v[i];
        else keep[nk++] = v[i];
    }
    for (i = 0; i < nk; i++) v[at++] = keep[i];
    for (i = 0; i < nm; i++) v[at++] = moved[i];
}

/* THE OPERAND IS ANY PROPERTY NAME AND NOT NECESSARILY A LONGHAND, which is why no assert here refuses a
   SHORTHAND: `css_page_property_applies` asks about the declaration as written and before any expansion, so
   `@page { list-style: none }` reaches this scan with a name the table records as a ROW, and 0 is the answer
   CSSOM §6.6 "CSS Declaration Blocks"' own condition gives it. core/css/css_shorthand.h's entry states what the
   zero means and which predicate answers the other question. */
unsigned css_shorthand_shorthands_of(const char *property, const char **out, unsigned max)
{
    unsigned n = 0, i, j;

    DCHECK(property != NULL && out != NULL,
           "a property's shorthand set was asked for with no name or nowhere to write it");
    DCHECK(max >= CSS_SHORTHAND_MAX_OF,
           "a caller offered less room than a longhand's shorthand set can need — CSS_SHORTHAND_MAX_OF is the "
           "table's own maximum and css_shorthand_init asserts the table against it");
    CHECK(g_rows_n != 0, "the shorthand set was read before css_shorthand_init built it");
    for (i = 0; i < g_rows_n; i++) {
        for (j = 0; j < g_rows[i].n; j++) {
            if (strcmp(g_rows[i].longhands[j], property) != 0) continue;
            CHECK(n < max, "cssom: a longhand maps to more shorthands than the caller made room for — the "
                           "next write would be past the end of its array");
            out[n++] = g_rows[i].name;
            break;
        }
    }
    CHECK(n <= CSS_SHORTHAND_MAX_OF,
          "cssom: a longhand maps to more shorthands than CSS_SHORTHAND_MAX_OF — the preferred-order steps "
          "below rearrange through arrays sized by that constant, so raise it with the row that broke it");
    /* Step 1, lexicographic: the table is already in ascending name order and is scanned in that order, which
       css_shorthand_init asserts — so the scan above IS this step, and a table that stopped being sorted
       crashes there rather than silently reordering `border-top` ahead of `border-color` here. */
    /* Steps 2 and 3: the prefixed spellings last, then the non-`-webkit-` prefixed ones after them. */
    css_sh_move_last(out, n, css_sh_prefixed);
    css_sh_move_last(out, n, css_sh_prefixed_not_webkit);
    /* Step 4, the primary key: the greatest number of longhands first, stably. `border` (17) therefore
       precedes `border-width` (4), which precedes `border-top` (3) — which is what makes a block holding all
       twelve side longhands serialize as `border-width; border-style; border-color` rather than as four
       `border-<side>` declarations, and what makes one holding all seventeen serialize as `border`. */
    for (i = 1; i < n; i++) {
        const char *cur = out[i];
        unsigned cn = css_sh_row(cur)->n;

        for (j = i; j > 0 && css_sh_row(out[j - 1])->n < cn; j--) out[j] = out[j - 1];
        out[j] = cur;
    }
    return n;
}

/* @LOGICAL — THE LOGICAL PROPERTY GROUP TABLE THAT STOOD HERE IS GONE, and it is gone rather than kept
   because a second copy of one fact is how a `margin-inline-start` ends up in a group in one file and out of
   it in another. It is core/css/css_logical.h's now, whole, and §6.6's serialization asks that component
   through `css_logical_group_of`.
   THE ARGUMENT IT CARRIED IS THE REASON §6.6 ASKS AT ALL, so it is rewritten here rather than deleted with
   the code: css-logical-1 §4 "Flow-Relative Box Model Properties" says a pair of flow-relative and physical
   properties "share a computed value ... determined by cascading the declarations of both properties together
   as one", so re-forming `margin: 10px` across a block that declared `margin-top` and `margin-inline-start`
   in a particular order would move one of them past the other and change which of the pair the shared value
   comes from.
   WHAT THE MOVE CHANGED IS THE GROUPS IT COVERS AND NOT THE ANSWER FOR ANY SHORTHAND THIS FILE HAS. The table
   here recorded only the six groups these shorthands reach; css_logical.h's is css-logical-1 §4's own list
   and adds `inset`, `size`, `min-size` and `max-size`. None of those four has a shorthand in SHORTHANDS
   above — `inset` is a border-style keyword in this file and not a property — so the widening can block no
   consolidation that used to happen, and it is the correct answer for the day one of them gains a row. */
/* ---- §6.7.2's serialize a CSS value, over a list of longhands --------------------------------------------- */

static char *css_sh_join(const char *const *parts, unsigned n)
{
    size_t total = 1;
    unsigned i;
    char *out;
    size_t at = 0;

    for (i = 0; i < n; i++) total += strlen(parts[i]) + 1;
    out = lexbor_malloc(total);
    CHECK(out != NULL, "cssom: OOM serializing a shorthand value — a dropped one reads as the empty string, "
                       "which is how §6.6 is told the shorthand could not represent the declarations");
    for (i = 0; i < n; i++) {
        size_t l = strlen(parts[i]);

        if (i) out[at++] = ' ';
        memcpy(out + at, parts[i], l);
        at += l;
    }
    out[at] = '\0';
    return out;
}

/* CSS Cascade §7.3's keywords are a value for EVERY property, and a shorthand carrying one "sets all of its
   sub-properties to that keyword" — so a list in which every longhand carries the SAME keyword is exactly what
   such a declaration produced and serializes back as the keyword. Any other mixture is a list no single
   declaration could have produced, and §6.7.2's answer for that is the empty string.
   NOTE THAT THIS ENGINE NEVER STORES THE KEYWORD `initial` FOR AN OMITTED SUB-PROPERTY — border_triple_component
   answers with the initial VALUE (`medium`, `none`, `currentcolor`) — so there is no shorthand here that has to
   tolerate a mixture containing it. Returns 1 when it answered, 0 when no longhand carries a keyword at all,
   and -1 for the mixture. */
/* Is every CSS-wide keyword among `v`'s `n` values `initial`? */
static bool css_sh_wide_only_initial(const char *const *v, unsigned n)
{
    unsigned i;

    for (i = 0; i < n; i++)
        if (css_wide_keyword(v[i]) && strcmp(v[i], "initial") != 0) return false;
    return true;
}

static int css_sh_wide_value(const char *const *v, unsigned n, char **out)
{
    unsigned i;
    bool any = false;

    for (i = 0; i < n; i++)
        if (css_wide_keyword(v[i])) { any = true; break; }
    if (!any) return 0;
    for (i = 1; i < n; i++)
        if (strcmp(v[i], v[0]) != 0) return -1;
    if (!css_wide_keyword(v[0])) return -1;
    *out = css_sh_strdup(v[0]);
    return 1;
}

/* CSS 2.1 §8.3's rotation run backwards. The three tests are the exact inverse of SIDE_OF's rows: the fourth
   component is written only when left differs from right, the third only when bottom differs from top or a
   fourth is being written, the second only when right differs from top or a third is. */
static char *css_sh_four_side_value(const char *const *v)
{
    const char *parts[4];
    unsigned n = 1;
    bool show_left = strcmp(v[1], v[3]) != 0;
    bool show_bottom = strcmp(v[0], v[2]) != 0 || show_left;
    bool show_right = strcmp(v[0], v[1]) != 0 || show_bottom;

    parts[0] = v[0];
    if (show_right) parts[n++] = v[1];
    if (show_bottom) parts[n++] = v[2];
    if (show_left) parts[n++] = v[3];
    return css_sh_join(parts, n);
}

/* css-overflow §3.1's `{1,2}`: "if the second value is omitted, it is copied from the first". */
static char *css_sh_two_axis_value(const char *const *v)
{
    if (strcmp(v[0], v[1]) == 0) return css_sh_strdup(v[0]);
    return css_sh_join(v, 2);
}

/* AN n-TERM `||`, written in the canonical order of the grammar with each term omitted when it holds that
   longhand's initial value — §6.7.2's "If component values can be omitted or replaced with a shorter
   representation without changing the meaning of the value, omit/replace them." `initial` is the same list the forward expansion fills an omitted term from, which is
   what keeps the two directions one statement; it is the ROW's, because the rule is one algorithm over two
   grammars (css-backgrounds-3 §3.4's `<line-width> || <line-style> || <color>` and css-inline-3 §4.2's
   `[first|last] || <'alignment-baseline'> || <'baseline-shift'>`).
   EVERY TERM INITIAL LEAVES NOTHING TO WRITE, and the empty string matches no production of either grammar —
   so the answer is the SHORTHAND's own `Initial:` line where its definition states one and §6.7.2's "cannot
   exactly represent the values" arm where it does not. See the row's `whole_initial` for why that is the
   difference between the two rows rather than a preference. */
/* css-ui-4 §3.1's `outline` as Chrome 155 serializes it (StylePropertySerializer::GetShorthandValue): the longhands
   in LH_OUTLINE's order, each that is `initial` left out, whether the expansion omitted it or a declaration wrote
   it (`outline: medium` reads `medium`, `outline: none 0 currentcolor` reads `currentcolor none 0px`). OWNED. */
static char *css_sh_outline_value(const char *const *v)
{
    const char *parts[3];
    unsigned n = 0, i;

    for (i = 0; i < CSS_SH_N(parts); i++)
        if (strcmp(v[i], "initial") != 0) parts[n++] = v[i];
    DCHECK(n > 0, "an all-`initial` outline reached its serializer past the CSS-wide keyword's own answer");
    return css_sh_join(parts, n);
}

static char *css_sh_all_of_value(const char *const *v, const char *const *initial, unsigned terms,
                                 const char *whole_initial)
{
    const char *parts[4];
    unsigned n = 0, i;

    DCHECK(terms >= 1 && terms <= CSS_SH_N(parts),
           "§6.7.2's `||` serialization was asked for a term count this function has no room for. It is a "
           "FIXED array because every row of this kind is one property definition's own `Value:` line and none "
           "of them is longer than that — a row that is has a grammar to state here, not a larger buffer");
    for (i = 0; i < terms; i++)
        if (strcmp(v[i], initial[i]) != 0) parts[n++] = v[i];
    if (n == 0) return whole_initial ? css_sh_strdup(whole_initial) : NULL;
    return css_sh_join(parts, n);
}

/* `flex`'s value: all three components, as Chrome 159.0.8154.112 writes `flex: 1` (`1 1 0%`), where CSSOM §6.7.2 "Serializing
   CSS Values" would omit those the grammar supplies. NULL for a basis no `flex` declaration carries, §6.7.2's "cannot exactly
   represent the values of all the properties in list". */
static char *css_sh_flex_value(const char *const *v)
{
    CssShSpan probe;

    if (!flex_take_basis(&probe, v[2], strlen(v[2]), true)) return NULL;
    return css_sh_join((const char **)v, 3);
}

/* §3.4's `border`, which "cannot set different values on the four borders": a list whose four widths, four
   styles or four colors disagree is one no `border` declaration could have produced. And the five
   `border-image` longhands it resets must still hold what it reset them to — a `border-image` set afterwards
   is precisely the case WPT's border-shorthand-serialization.html pins, where `rule.style.border` is the empty
   string although all twelve side longhands are present. */
static char *css_sh_border_value(const char *const *v)
{
    unsigned i;

    for (i = 0; i < CSS_SH_N(BORDER_IMAGE_INITIAL); i++)
        if (strcmp(v[12 + i], BORDER_IMAGE_INITIAL[i]) != 0) return NULL;
    for (i = 1; i < 4; i++)
        if (strcmp(v[i], v[0]) != 0 || strcmp(v[4 + i], v[4]) != 0 || strcmp(v[8 + i], v[8]) != 0) return NULL;
    {
        /* The three parts of ONE side, gathered out of the twelve — `border` has already been established to
           set every side alike, so any side's triple is the shorthand's. §3.4 gives it an `Initial:` line of
           "see individual properties" exactly as `border-<side>` has, so an all-initial list has no value to
           be written as here either. */
        const char *const triple[3] = { v[0], v[4], v[8] };

        return css_sh_all_of_value(triple, BORDER_PART_INITIAL, 3, NULL);
    }
}

/* css-logical-1 §4.5.4's `border-block` or `border-inline` over its two widths, two styles and two colours. */
static char *css_sh_border_axis_value(const char *const *v)
{
    const char *const triple[3] = { v[0], v[2], v[4] };

    if (strcmp(v[0], v[1]) != 0 || strcmp(v[2], v[3]) != 0 || strcmp(v[4], v[5]) != 0) return NULL;
    return css_sh_all_of_value(triple, BORDER_PART_INITIAL, 3, NULL);
}

char *css_shorthand_serialize_value(const char *shorthand, const char *const *values)
{
    return css_shorthand_serialize_value_in(shorthand, values, LXB_CSS_NUMBER_FORM_CSSOM);
}

char *css_shorthand_serialize_value_in(const char *shorthand, const char *const *values, lxb_css_number_form_t form)
{
    const CssShorthandRow *row;
    char *wide = NULL;
    unsigned i;
    int w;

    DCHECK(shorthand != NULL && values != NULL,
           "§6.7.2's serialize-a-CSS-value was asked for with no shorthand or no values");
    row = css_sh_row(shorthand);
    DCHECK(row != NULL,
           "§6.7.2's serialize-a-CSS-value was asked for a name this component does not record as a shorthand. "
           "The caller reached here through css_shorthand_shorthands_of, which only ever names rows of the "
           "table above, so the two have come apart");
    if (!row) return NULL;
    for (i = 0; i < row->n; i++)
        DCHECK(values[i] != NULL,
               "§6.7.2's serialize-a-CSS-value was handed a list with a longhand missing. §6.6's loop asks "
               "whether ALL of a shorthand's longhands are present BEFORE it builds the list, so a hole here "
               "is that test having been skipped — and a hole read as a value is the shorthand claiming a "
               "declaration the block never made");
    /* css-values-5 "Appendix A: Arbitrary Substitution Functions" / "Substitution in Shorthand Properties" —
       AN APPENDIX, so the titles are the citation and no § is written beside them. AHEAD OF EVERY OTHER RULE
       HERE, because a pending-substitution value is not a value of this property's grammar at all and every
       arm below would read its bytes as one: "If all of the component longhand properties for a given
       shorthand are pending-substitution values from the same original shorthand value, the shorthand
       property must serialize to that original (arbitrary substitution function-containing) value.
       Otherwise, if any of the component longhand properties for a given shorthand are pending-substitution
       values, or contain arbitrary substitution functions of their own that have not yet been substituted,
       the shorthand property must serialize to the empty string." A NULL IS THAT EMPTY STRING for both this
       entry's callers — CSSOM §6.6.1's getPropertyValue answers nothing for the property, and §6.6's block
       serializer writes the longhands out separately instead — which is why the second arm needs no value of
       its own.
       THE FIRST ARM IS WHAT MAKES A SHORTHAND ROUND-TRIP: `margin: var(--g) 0` read back through `cssText`
       or `getPropertyValue("margin")` answers the bytes the page wrote, which is the one observation an
       author has of a value the same sentence calls unobservable.
       BOTH DISJUNCTS OF THE `Otherwise` ARM ARE ANSWERED, which is why this is one call: a longhand DECLARED
       with an arbitrary substitution function of its own — `margin-top: var(--x)` beside three literal
       margins — is not a pending-substitution value and the standard gives it the same empty string. Without
       it this entry would answer `var(--x) 1px 1px 1px`, which no grammar here produced and no browser
       serializes. */
    {
        char *pending = NULL;

        if (css_pending_serialize(row->name, values, row->n, &pending)) return pending;
    }
    w = css_sh_wide_value(values, row->n, &wide);
    /* Chrome 155 writes `gap` over an `initial` longhand beside a value (`row-gap: initial; column-gap: 1px`
       reads back `gap: initial 1px`), and Chrome 159 `columns`, so lexbor's composer, which states that rule for the
       two, decides the mixture. */
    if (w < 0 && (strcmp(row->name, "gap") == 0 || strcmp(row->name, "columns") == 0)) return css_sh_lexbor_value(row, values, form);
    /* Chrome 155 admits `initial` beside other values into `outline` (AllowInitialInShorthand), and no other
       CSS-wide keyword. */
    if (w < 0 && row->kind == CSS_SH_OUTLINE && css_sh_wide_only_initial(values, row->n))
        return css_sh_outline_value(values);
    if (w != 0) return w > 0 ? wide : NULL;
    switch (row->kind) {
    case CSS_SH_FOUR_SIDE: return css_sh_four_side_value(values);
    case CSS_SH_TWO_AXIS:  return css_sh_two_axis_value(values);
    case CSS_SH_BORDER_AXIS: return css_sh_border_axis_value(values);
    case CSS_SH_LEXBOR:    return css_sh_lexbor_value(row, values, form);
    case CSS_SH_ALL_OF:
    case CSS_SH_LIST_STYLE:
        /* §6.7.2's `||` rule is css-lists-3 §3.6's serialization unchanged — see the kind's own entry for why
           only the EXPANSION differs, and why the row therefore carries an `initial` list of its own. */
        return css_sh_all_of_value(values, row->initial, row->n, row->whole_initial);
    case CSS_SH_FLEX:      return css_sh_flex_value(values);
    case CSS_SH_FONT:      return css_font_shorthand_value(values);
    case CSS_SH_BACKGROUND: return css_background_shorthand_value(values);
    case CSS_SH_MASK: return css_mask_shorthand_value(values);
    case CSS_SH_ANIMATION:  return css_animation_shorthand_value(values);
    case CSS_SH_TRANSITION: return css_transition_shorthand_value(values);
    case CSS_SH_GRID_TEMPLATE: return css_grid_template_value(false, values);
    case CSS_SH_GRID:       return css_grid_template_value(true, values);
    case CSS_SH_GRID_PLACEMENT: return css_grid_placement_value(row->name, values);
    case CSS_SH_CONTAINER:  return css_container_shorthand_serialize(values);
    case CSS_SH_OUTLINE:    return css_sh_outline_value(values);
    default:
        DCHECK(row->kind == CSS_SH_BORDER,
               "a shorthand row carries a value-serialization kind this switch does not implement");
        return css_sh_border_value(values);
    }
}

#if APICLIENT_DEV
/* THE LONGHANDS THIS TABLE NAMES WHOSE SHORTHAND SET IS KNOWINGLY NOT RECORDED IN FULL — the other half of
   css_shorthand_complete_for's partition, and the reason that predicate is not and CANNOT be derived from the
   table. Every name here is named by some row above AND is set by a shorthand that has NO row, so a derivation
   over the rows would answer TRUE for it where the correct answer is FALSE. It is a hand list because the fact
   it states is about CSS rather than about this table: nothing in here knows what is outside it.
     THE FIVE `border-image-*` — css-backgrounds-3 §5.7 "Border Image Shorthand: the border-image property",
       whose `Value:` line is `<'border-image-source'> || <'border-image-slice'> [ / <'border-image-width'> |
       / <'border-image-width'>? / <'border-image-outset'> ]? || <'border-image-repeat'>`, so it is a shorthand
       over exactly these five and it has no row in the table. The `border` row names them because
       css-backgrounds-3 §3.4 RESETS them, which makes `border` ONE of the two shorthands that can set
       them and not both. Whether these five are in lexbor's
       property registry is a SEPARATE axis and is deliberately not stated here — css-backgrounds-3 §5.7's
       missing row alone decides this one.
   A NAME IS IN EXACTLY ONE OF THE TWO LISTS, asserted by css_shorthand_init over every longhand the table
   names, so a row
   added with no decision about its longhands crashes instead of silently answering FALSE for them.
   DEV-ONLY, AND THAT IS A STATEMENT RATHER THAN A BUILD DETAIL: css_shorthand_complete_for answers FALSE for
   every name here in BOTH builds, which is the correct answer either way. This list exists only to tell that
   FALSE — the one somebody decided — from the FALSE nobody looked at, and the only thing that needs the
   difference is the assert, so the list is compiled exactly where the assert is.
   RETIREMENT: this list goes when `border-image` has a row of its own, because every
   longhand the table names is then set only by shorthands the table carries and the partition's second arm is
   unreachable rather than empty. */
static const char *const SH_INCOMPLETE_BY_DESIGN[] = {
    "border-image-source", "border-image-slice", "border-image-width",
    "border-image-outset", "border-image-repeat",
};

static bool css_sh_incomplete_by_design(const char *longhand)
{
    unsigned i;

    for (i = 0; i < CSS_SH_N(SH_INCOMPLETE_BY_DESIGN); i++)
        if (strcmp(SH_INCOMPLETE_BY_DESIGN[i], longhand) == 0) return true;
    return false;
}
#endif

void css_shorthand_init(void)
{
#if APICLIENT_DEV
    unsigned i, j, k;
#endif

    if (g_rows_n != 0) return;   /* process data over immutable rows; a later instance finds it built */
    css_keyword_init();
    css_sh_rows_build();
#if APICLIENT_DEV
    for (i = 0; i < g_rows_n; i++) {
        const CssShorthandRow *row = &g_rows[i];
        const char *sh[CSS_SHORTHAND_MAX_OF];
        char *values[CSS_SHORTHAND_MAX_LONGHANDS];
        char *back;
        unsigned back_n;

        DCHECK(i == 0 || strcmp(g_rows[i - 1].name, row->name) < 0,
               "css_shorthand.c's shorthand table is not in ascending name order, and CSSOM §6.6's preferred "
               "order takes its lexicographic tie-break FROM that order — so a row inserted out of place "
               "silently reorders two shorthands of equal length and changes which one a block serializes as");
        DCHECK(row->n >= 2 && row->n <= CSS_SHORTHAND_MAX_LONGHANDS,
               "a shorthand row names fewer than two longhands or more than CSS_SHORTHAND_MAX_LONGHANDS. The "
               "upper bound is what every caller sizes its value array to; raise the constant with the row");
        DCHECK(row->kind == CSS_SH_LEXBOR || row->probe != NULL,
               "a shorthand row carries no fixture value, so nothing exercises its expansion. Every row in this "
               "table is one css_shorthand_component takes apart — a row that is not is a shorthand whose "
               "declarations set no longhand at all, which reads as the property's INITIAL value everywhere");
        DCHECK((row->kind == CSS_SH_ALL_OF || row->kind == CSS_SH_LIST_STYLE) == (row->initial != NULL),
               "a shorthand row carries a per-longhand INITIAL list without being one of the kinds that read "
               "it, or is one of them and carries none. §6.7.2's omission rule needs exactly that list to "
               "know which terms can be dropped, and a NULL one would be read past the null pointer rather "
               "than reported");
        DCHECK(row->whole_initial == NULL || row->initial != NULL,
               "a shorthand row states its OWN `Initial:` line without the per-longhand initials the all-"
               "initial case is detected by — the second is what decides that the first is ever reached");
        if (row->whole_initial != NULL)
            for (j = 0; j < row->n; j++) {
                char *from_whole = css_shorthand_component(row->name, row->whole_initial, row->longhands[j],
                                                           LXB_CSS_NUMBER_FORM_CSSOM);

                DCHECK(from_whole != NULL && strcmp(from_whole, row->initial[j]) == 0,
                       "a shorthand's own `Initial:` line does not EXPAND to its longhands' own initial values, "
                       "so the two faces of one value disagree. The serialization writes that line whenever "
                       "every term is initial and the cascade writes those initials whenever the shorthand is "
                       "not declared, and a page reading the shorthand back would then see a value no "
                       "declaration of it could have produced");
                free(from_whole);
            }
        for (j = 0; j < row->n; j++) {
            DCHECK(strcmp(row->longhands[j], row->name) != 0,
                   "a shorthand names ITSELF among its longhands");
            DCHECK(!css_shorthand_is_shorthand(row->longhands[j]),
                   "a name is recorded BOTH as a shorthand and as a longhand of another one. §6.6's loop asks "
                   "each declaration which shorthands map to it and would then ask the same name for its own "
                   "longhands — CSS Logical's own definition of a property group excludes shorthands for the "
                   "same reason");
            for (k = 0; k < j; k++)
                DCHECK(strcmp(row->longhands[k], row->longhands[j]) != 0,
                       "a shorthand names one longhand twice, so its value list has two entries for one "
                       "declaration and the positional serializations read the wrong slot");
            back_n = css_shorthand_shorthands_of(row->longhands[j], sh, CSS_SHORTHAND_MAX_OF);
            DCHECK(back_n >= 1,
                   "a longhand named by a shorthand row does not find that row from the other direction");
            /* THE THIRD READING OF THE SAME ROW, and the one nothing used to ask. The reverse reading above is
               DERIVED from the table; css_shorthand_complete_for's first half is not and cannot be, so the two
               are tied together HERE instead — every longhand the table names is in exactly one of the
               predicate's recorded list and SH_INCOMPLETE_BY_DESIGN. A row whose longhands are in NEITHER is
               the silence this partition exists to end: the row expands, this loop's own round trip passes, and
               every consumer that asserts completeness before reading one of those longhands' computed values
               crashes at ITS OWN site instead of here, holding a declaration nothing took apart. */
            DCHECKF(css_shorthand_complete_for(row->longhands[j])
                    || css_sh_incomplete_by_design(row->longhands[j]),
                    "the `%s` row names `%s`, and that longhand is in NEITHER css_shorthand_complete_for's "
                    "recorded list NOR SH_INCOMPLETE_BY_DESIGN — so nobody has answered whether the set of "
                    "shorthands that can set it is recorded IN FULL, and the predicate answers FALSE by "
                    "default. Record it in the first list if this table carries every shorthand that sets it, "
                    "and in the second — with the section of the one that is missing — if it does not",
                    row->name, row->longhands[j]);
            DCHECKF(!(css_shorthand_complete_for(row->longhands[j])
                      && css_sh_incomplete_by_design(row->longhands[j])),
                    "`%s` is recorded BOTH as a longhand whose shorthand set is complete and as one knowingly "
                    "incomplete, so the two lists state opposite answers to one question and whichever is read "
                    "first decides. Delete whichever entry the live decision retired — a shorthand GAINING a "
                    "row in this table makes the by-design entry stale, and losing one makes the recorded "
                    "entry stale",
                    row->longhands[j]);
        }
        /* A lexbor row's grammar and expansion are the registry's, exercised by lexbor's value parse; it carries
           no fixture here. */
        if (row->kind == CSS_SH_LEXBOR) continue;
        for (j = 0; j < row->n; j++) {
            values[j] = css_shorthand_component(row->name, row->probe, row->longhands[j], LXB_CSS_NUMBER_FORM_CSSOM);
            DCHECK(values[j] != NULL,
                   "a shorthand this table says it EXPANDS gave one of its own longhands no value. The reverse "
                   "reading gained a longhand that the forward one has no branch for, and nothing else would "
                   "have said so: the cascade would read that longhand as undeclared, which is its INITIAL "
                   "value and a different number, and §6.6 would stop re-forming the shorthand entirely");
        }
        back = css_shorthand_serialize_value(row->name, (const char *const *)values);
        DCHECK(back != NULL && strcmp(back, row->probe) == 0,
               "a shorthand's fixture value did not survive being expanded into its longhands and consolidated "
               "back. §6.7.2's serialization is the exact inverse of the expansion above, so a round trip that "
               "changes the string means one of the two is wrong — and the visible symptom is a `cssText` that "
               "differs from what the page wrote for no reason a reader could see");
        free(back);
        for (j = 0; j < row->n; j++) free(values[j]);
    }
    /* css-flexbox-1 §7.1's ARRANGEMENTS AND SENTENCES ONE FIXTURE CANNOT REACH. The row's round trip exercises
       the grammar in the arrangement where every component is written; each case below is a DIFFERENT sentence
       of §7.1, and each of them fails SILENTLY — the declaration is not dropped, it sets a wrong `flex-basis`
       or a wrong factor on a page that will simply lay out at the wrong width. That is the one failure mode a
       crash cannot find later, so it is pinned here.
       THE EXPECTED TRIPLES ARE READ OFF §7.1's OWN TEXT and not off this implementation: `none` "expands to
       0 0 auto"; a value of one `<number>` is a flex factor with the other two components omitted, so §7.1.1
       "Basic Values of flex" states `flex: <number [1,∞]>` as "Equivalent to flex: <number [1,∞]> 1 0"; the
       `||` admits the basis before the factors as well as after; and "A unitless zero that is not already
       preceded by two flex factors must be interpreted as a flex factor", which makes `1 1 0` a basis of 0 and
       `0 1 1` a declaration no arrangement matches. */
    {
        static const struct { const char *value; const char *want[3]; } FLEX_CASES[] = {
            /* §7.1's `none` arm, whose three values are its own sentence rather than the omitted defaults. */
            { "none",       { "0", "0", "auto" } },
            /* §7.1.1's `flex: <number>`, and the omitted-default pair that is not the longhands' initials. */
            { "2",          { "2", "1", "0%" } },
            /* §7.1's `Initial:` line, which IS each longhand's own initial — the one triple where the two
               lists agree, and the reason a reader can mistake them for one list. */
            { "0 1 auto",   { "0", "1", "auto" } },
            /* The `||` in the other order: a `<'flex-basis'>` ahead of the ordered factor pair, with one
               factor and with both. The factors stay grow-then-shrink inside their own term. */
            { "10px 2",     { "2", "1", "10px" } },
            { "10px 2 3",   { "2", "3", "10px" } },
            /* The unitless zero AS A BASIS, which is only ever the third component of three — and a zero
               written any other way, which the serialization has to keep both factors in front of. */
            { "1 1 0",      { "1", "1", "0px" } },
            { "1 1 0.0",    { "1", "1", "0px" } },
            /* And as a FACTOR everywhere else — including where a basis would have been grammatical. */
            { "0 auto",     { "0", "1", "auto" } },
            { "1 0",        { "1", "0", "0%" } },
            /* A zero WITH A UNIT is the spelling §7.1 tells authors to write, and it is a basis anywhere. */
            { "0px",        { "1", "1", "0px" } },
            /* A keyword `<'flex-basis'>` is answered in its canonical spelling, as every keyword here is,
               and css-sizing-3 §3.2's level-3 additions are in the set by reference from §7.2.3. */
            { "MIN-CONTENT", { "1", "1", "min-content" } },
            { "stretch",    { "1", "1", "stretch" } },
            /* A math function is ONE component value however many spaces its arguments carry. */
            { "calc(10px + 2em)", { "1", "1", "calc(10px + 2em)" } },
        };
        /* Triples the three LONGHANDS can each hold and no `flex` declaration produces — CSSOM §6.7.2's
           "cannot exactly represent the values of all the properties in list", which the block serialization
           reads as the empty string and answers by moving on. Each is a `<'flex-basis'>` the grammar would
           read back as something other than a basis, which is the one way this shorthand reaches that arm. */
        static const char *const FLEX_UNREPRESENTABLE[][3] = {
            { "1", "1", "5" },        /* a bare non-zero re-reads as a flex factor */
            { "1", "1", "-3px" },     /* css-sizing-3 §3.2: "Negative values are invalid" */
            { "2", "3", "inf" },      /* a C number that is not a CSS one */
        };
        /* Values §7.1's grammar does not admit. Each is a DROPPED declaration setting no longhand at all, and
           each is one this file would have got wrong in a different way: a unitless non-zero basis (which
           css_length_is_length_percentage answers TRUE for), a third flex factor, a negative factor, a
           negative length, and a fourth component. */
        static const char *const FLEX_INVALID[] = {
            "0 1 1", "1 1 1", "1 2 3 4", "-1 auto", "1 -1", "1 1 -10px", "1 1 5", "nope", "1 nope", "none 1",
            /* AND THE THREE SPANS `strtod` READS AS NUMBERS AND CSS DOES NOT, which are the reason
               css_shorthand_number filters the span and flex_take_basis asks css-values-4 §5.4's first
               character. Each of them would otherwise reach a computed value as a `<number>` or a
               `<length>` that no production of either grammar admits. */
            "0x10 auto", "inf", "nan auto",
        };

        for (i = 0; i < CSS_SH_N(FLEX_CASES); i++) {
            char *back;
            char *got[3];

            for (j = 0; j < CSS_SH_N(got); j++) {
                got[j] = css_shorthand_component("flex", FLEX_CASES[i].value, LH_FLEX[j], LXB_CSS_NUMBER_FORM_CSSOM);
                DCHECKF(got[j] != NULL && strcmp(got[j], FLEX_CASES[i].want[j]) == 0,
                        "css-flexbox-1 §7.1's expansion of `flex: %s` gave `%s` the value `%s` where the "
                        "section states `%s`. This is the failure that does not crash: the declaration is "
                        "ACCEPTED and one of its three longhands carries a value the page never wrote, so "
                        "every flex item under it is laid out at a size §9.9.3's cap and floor derive from a "
                        "number nobody chose",
                        FLEX_CASES[i].value, LH_FLEX[j], got[j] ? got[j] : "(dropped)",
                        FLEX_CASES[i].want[j]);
            }
            /* AND THE SERIALIZATION AGREES WITH THE EXPANSION ON EVERY ONE OF THEM, which is a stronger
               statement than the row's own round trip: that one starts from a value already in the omitted
               form, and these start from values §6.7.2 must SHORTEN. Re-expanding the shortened form is what
               says the shortening preserved the meaning, which is the whole of §6.7.2's condition. */
            back = css_shorthand_serialize_value("flex", (const char *const *)got);
            DCHECKF(back != NULL,
                    "css-flexbox-1 §7.1's serialization reported that `flex: %s`'s own three longhand values "
                    "cannot be written as a `flex` declaration — but they came OUT of one, so §6.7.2's "
                    "\"cannot exactly represent\" arm has claimed a triple this grammar produces",
                    FLEX_CASES[i].value);
            for (j = 0; j < CSS_SH_N(got); j++) {
                char *again = back ? css_shorthand_component("flex", back, LH_FLEX[j],
                                                             LXB_CSS_NUMBER_FORM_CSSOM) : NULL;

                DCHECKF(again != NULL && strcmp(again, FLEX_CASES[i].want[j]) == 0,
                        "css-flexbox-1 §7.1's serialization shortened `flex: %s` to `%s`, and re-expanding "
                        "that gives `%s` the value `%s` rather than `%s`. CSSOM §6.7.2 permits an omission "
                        "only \"without changing the meaning of the value\", so a component was dropped that "
                        "the grammar reads back as something else — §7.1's unitless-zero rule is where that "
                        "happens",
                        FLEX_CASES[i].value, back ? back : "(nothing)", LH_FLEX[j],
                        again ? again : "(dropped)", FLEX_CASES[i].want[j]);
                free(again);
            }
            free(back);
            for (j = 0; j < CSS_SH_N(got); j++) free(got[j]);
        }
        for (i = 0; i < CSS_SH_N(FLEX_UNREPRESENTABLE); i++) {
            char *back = css_shorthand_serialize_value("flex", FLEX_UNREPRESENTABLE[i]);

            DCHECKF(back == NULL,
                    "css-flexbox-1 §7.1's serialization wrote `%s` for a `flex-basis` of `%s`, and no `flex` "
                    "declaration carrying those bytes reads them back as that basis. CSSOM §6.7.2 permits a "
                    "shortening only \"without changing the meaning of the value\", so this is the "
                    "\"cannot exactly represent\" arm being skipped — and the visible symptom is a `cssText` "
                    "the page never wrote and this engine cannot re-parse",
                    back ? back : "(nothing)", FLEX_UNREPRESENTABLE[i][2]);
            free(back);
        }
        for (i = 0; i < CSS_SH_N(FLEX_INVALID); i++)
            for (j = 0; j < CSS_SH_N(LH_FLEX); j++) {
                char *got = css_shorthand_component("flex", FLEX_INVALID[i], LH_FLEX[j], LXB_CSS_NUMBER_FORM_CSSOM);

                DCHECKF(got == NULL,
                        "css-flexbox-1 §7.1's expansion accepted `flex: %s` and gave `%s` the value `%s`. CSS "
                        "Syntax drops a declaration outside a property's grammar WHOLE, so a value this "
                        "section does not admit must set none of the three longhands — accepting one is a "
                        "number on the page that no declaration of it could have produced",
                        FLEX_INVALID[i], LH_FLEX[j], got);
                free(got);
            }
    }
    /* css-lists-3 §3.6's `none` DISTRIBUTION AND THE ARRANGEMENTS ONE FIXTURE CANNOT REACH. The row's round
       trip exercises the grammar where every term is written; each case below is a DIFFERENT sentence of §3.6
       or of a production it names, and each of them fails SILENTLY — the declaration is not dropped, it sets a
       marker a page never asked for. THE EXPECTED TRIPLES ARE §3.6's OWN WORKED EXAMPLES and are read off that
       section's text rather than off this implementation: `list-style: none disc` "Sets the image to "none" and
       the type to "disc"", `list-style: none url(bullet.png)` "Sets the image to "url(bullet.png)" and the type
       to "none"", and `list-style: none` "Sets both image and type to "none"". */
    {
        /* `writable` IS §6.7.2's "cannot exactly represent the values of all the properties in list" ARM, and
           it is a field rather than a derived test because §3.6's FIRST worked example lands on it: `list-style:
           none disc` sets the image to `none` and the type to `disc`, which are §3.3's and §3.4's OWN
           `Initial:` lines, so with the position also omitted every term of the `||` is dropped and the
           omission leaves the empty string — which matches no production of §3.6's `Value:` line. §3.6 states
           no `Initial:` line of its own ("see individual properties"), so the row carries no `whole_initial`
           to write instead and NULL is the answer, exactly as it is for an all-initial `border-<side>`. The
           expansion is pinned for such a case and the serialization is asserted to refuse, because those are two different claims and a shared `back != NULL`
           would have made §3.6's own example the one value in this table that crashes. */
        static const struct { const char *value; const char *want[3]; bool writable; } LIST_STYLE_CASES[] = {
            /* §3.6's three `none` examples, in its own order. The POSITION is each triple's first entry and is
               `outside` throughout, because none of the three names one and CSS Cascade's shorthand rule
               resets an omitted longhand to its own `Initial:` line — §3.5's. */
            { "none disc",             { "outside", "none", "disc" }, false },
            { "none url(bullet.png)",  { "outside", "url(bullet.png)", "none" }, true },
            /* The one word that fills TWO terms, which is the whole reason this is a kind of its own: the type
               does NOT fall to §3.4's `disc` here, so a reader who implemented the distribution as a tie-break
               over one free term would answer `disc` for the value every reset stylesheet writes. */
            { "none",                  { "outside", "none", "none" }, true },
            /* §3.6's own two examples of the `||` in prose, each in the OTHER order from the row's fixture, so
               the assignment is exercised without depending on a term's position. */
            { "upper-roman inside",    { "inside", "none", "upper-roman" }, true },
            { "circle outside",        { "outside", "none", "circle" }, true },
            /* css-counter-styles-3 §2.1 "Counter Style Names"' case rule — "the names defined in this
               specification are ASCII lowercased on parse wherever they are used as counter styles, e.g. in the
               list-style set of properties" — against the sentence directly before it, "Counter style names are
               generally case-sensitive", which leaves an author's own name exactly as written. */
            { "UPPER-ROMAN",           { "outside", "none", "upper-roman" }, true },
            { "MyStyle",               { "outside", "none", "MyStyle" }, true },
            /* §3.4's `<string>` arm, carrying a SPACE — the component value CSS Syntax §4's split answers as
               one and a split on whitespace answers as two, which is the arm `css_shorthand_components` gained
               for this property and the only value in this table that exercises it. §3.4's own example. */
            { "\"Note: \" inside",     { "inside", "none", "\"Note: \"" }, true },
            /* css-counter-styles-3 §4 "Defining Anonymous Counter Styles: the symbols() function", whose two
               worked examples are these two: a `symbols()` with its `<symbols-type>` omitted and one with
               `cyclic`. Both are ONE component value with THREE spaces inside, so each exercises the function
               arm of the split as well as §4's grammar. Each string is serialized by CSSOM §2.1, its escapes
               written as the characters they are, as Chrome 155 does (css8-chrome/ls3-chrome155.txt). */
            { "symbols(\"*\" \"\\2020\" \"\\2021\" \"\\A7\")",
              { "outside", "none", "symbols(\"*\" \"\u2020\" \"\u2021\" \"\u00a7\")" }, true },
            { "symbols(cyclic \"*\" \"\\2020\")",
              { "outside", "none", "symbols(cyclic \"*\" \"\u2020\")" }, true },
            /* CSS Syntax §4.3.5 "Consume a string token" returns the token at EOF, so the escaped quote leaves
               a string ending in `"`, which Chrome 155 accepts. */
            { "\"unterminated\\\"", { "outside", "none", "\"unterminated\\\"\"" }, true },
        };
        /* Values §3.6's grammar does not admit. Each is a DROPPED declaration setting none of the three, and
           each is one this file would have got wrong in a different way. */
        static const char *const LIST_STYLE_INVALID[] = {
            /* §3.6's FOURTH worked example, annotated `Syntax error`: every term is spoken for, so the `none`
               has nothing left to be applied to. It is the one value the distribution must REFUSE. */
            "none disc url(bullet.png)",
            /* A `||` admits each term at most once — a second position, a second type, a second image, and a
               `none` pair with only one free term left. */
            "inside outside", "disc circle", "url(a.png) url(b.png)", "none none disc",
            /* `none` three times: §3.6 has two terms it can be applied to and no third. */
            "none none none",
            /* A fourth component value, which no multiplier over the three terms admits. */
            "inside url(a.png) disc extra",
            /* A value no term's production admits. The first is an ident sequence `<counter-style-name>` would
               claim and `!` is not an ident code point; the second is a `<length>`, which is no term of §3.6
               at all; the third is css-counter-styles-3 §4's own invalid arm ("If the system is alphabetic or
               numeric, there must be at least two <string>s or <image>s"); and the last is a `symbols()` whose
               one argument is neither a `<string>` nor an `<image>`. */
            "bogus!", "1px", "symbols(numeric \"a\")", "symbols(bogus)",
        };

        for (i = 0; i < CSS_SH_N(LIST_STYLE_CASES); i++) {
            char *back;
            char *got[3];

            for (j = 0; j < CSS_SH_N(got); j++) {
                got[j] = css_shorthand_component("list-style", LIST_STYLE_CASES[i].value, LH_LIST_STYLE[j],
                                                 LXB_CSS_NUMBER_FORM_CSSOM);
                DCHECKF(got[j] != NULL && strcmp(got[j], LIST_STYLE_CASES[i].want[j]) == 0,
                        "css-lists-3 §3.6's expansion of `list-style: %s` gave `%s` the value `%s` where the "
                        "section states `%s`. This is the failure that does not crash: the declaration is "
                        "ACCEPTED and one of its three longhands carries a value the page never wrote, so "
                        "§3.2 \"Generating Marker Contents\" reads a marker off a property nobody set",
                        LIST_STYLE_CASES[i].value, LH_LIST_STYLE[j], got[j] ? got[j] : "(dropped)",
                        LIST_STYLE_CASES[i].want[j]);
            }
            /* AND THE SERIALIZATION AGREES WITH THE EXPANSION ON EVERY ONE OF THEM, which is a stronger
               statement than the row's own round trip: that one starts from a value already in the omitted
               form, and these start from values §6.7.2 must SHORTEN. Re-expanding the shortened form is what
               says the shortening preserved the meaning, which is the whole of §6.7.2's condition — and for
               this shorthand it is the one check that can catch the omission rule and the `none` distribution
               disagreeing, since an image omitted for holding its initial `none` is re-read through the
               distribution rather than through the omission. */
            back = css_shorthand_serialize_value("list-style", (const char *const *)got);
            DCHECKF((back != NULL) == LIST_STYLE_CASES[i].writable,
                    "css-lists-3 §3.6's serialization answered `%s` for `list-style: %s`'s own three longhand "
                    "values where this case expects the opposite. A value that came OUT of a declaration must "
                    "serialize back unless EVERY term of the `||` holds its longhand's initial, which is the "
                    "one state §6.7.2's \"cannot exactly represent\" arm answers for a shorthand whose own "
                    "`Initial:` line is \"see individual properties\" — so the two directions disagree about "
                    "which state that is",
                    back ? back : "(nothing)", LIST_STYLE_CASES[i].value);
            for (j = 0; back != NULL && j < CSS_SH_N(got); j++) {
                char *again = css_shorthand_component("list-style", back, LH_LIST_STYLE[j], LXB_CSS_NUMBER_FORM_CSSOM);

                DCHECKF(again != NULL && strcmp(again, LIST_STYLE_CASES[i].want[j]) == 0,
                        "css-lists-3 §3.6's serialization shortened `list-style: %s` to `%s`, and re-expanding "
                        "that gives `%s` the value `%s` rather than `%s`. CSSOM §6.7.2 permits an omission "
                        "only \"without changing the meaning of the value\", so a component was dropped that "
                        "the grammar reads back as something else — §3.6's `none` distribution is where that "
                        "happens, because an omitted image is not an absent one",
                        LIST_STYLE_CASES[i].value, back ? back : "(nothing)", LH_LIST_STYLE[j],
                        again ? again : "(dropped)", LIST_STYLE_CASES[i].want[j]);
                free(again);
            }
            free(back);
            for (j = 0; j < CSS_SH_N(got); j++) free(got[j]);
        }
        for (i = 0; i < CSS_SH_N(LIST_STYLE_INVALID); i++)
            for (j = 0; j < CSS_SH_N(LH_LIST_STYLE); j++) {
                char *got = css_shorthand_component("list-style", LIST_STYLE_INVALID[i], LH_LIST_STYLE[j],
                                                    LXB_CSS_NUMBER_FORM_CSSOM);

                DCHECKF(got == NULL,
                        "css-lists-3 §3.6's expansion accepted `list-style: %s` and gave `%s` the value `%s`. "
                        "CSS Syntax drops a declaration outside a property's grammar WHOLE, so a value this "
                        "section does not admit must set none of the three longhands — accepting one is a "
                        "marker on the page that no declaration of it could have produced",
                        LIST_STYLE_INVALID[i], LH_LIST_STYLE[j], got);
                free(got);
            }
    }
    /* css-inline-3 §4.2's THREE TERM SETS ARE DISJOINT, which is the property that lets its `||` be split by
       the component value alone. Asserted by asking the partition itself about every keyword of every set: a
       word that answered a term other than its own would be one the header's claim is false of, and the
       symptom would be a `vertical-align: middle` setting `baseline-shift` — a silent wrong longhand rather
       than a dropped declaration. The `<length-percentage>` arm needs no row here: it is the fallback the
       partition reaches only after all three keyword sets have refused. */
    {
        unsigned k;

        for (k = CSS_KEYWORD_INVALID + 1; k < CSS_KEYWORD_COUNT; k++) {
            const char *kw = css_keyword_name((CssKeyword)k), *canon = NULL;
            int want = css_sh_keyword(BASELINE_SOURCE_KEYWORDS, CSS_SH_N(BASELINE_SOURCE_KEYWORDS), kw,
                                      strlen(kw)) != NULL ? 0
                       : css_keyword_set_has(CSS_KEYWORDS_VERTICAL_ALIGN_BASELINE, (CssKeyword)k) ? 1
                       : css_keyword_set_has(CSS_KEYWORDS_BASELINE_SHIFT, (CssKeyword)k) ? 2 : -1;
            int in = (want == 0) + css_keyword_set_has(CSS_KEYWORDS_VERTICAL_ALIGN_BASELINE, (CssKeyword)k) +
                     css_keyword_set_has(CSS_KEYWORDS_BASELINE_SHIFT, (CssKeyword)k);
            /* The partition is run HERE and not inside the assert: it writes through `canon`, and a DCHECK's
               condition must be side-effect-free (check.h) so that the compiled-out build runs the same
               program as the dev one. */
            int term;

            if (want < 0) continue;
            term = vertical_align_term_of(kw, strlen(kw), &canon);
            DCHECK(in == 1 && term == want && canon != NULL && strcmp(canon, kw) == 0,
                   "a keyword of one of css-inline-3 §4.2's three term sets is classified as another "
                   "term's, so the sets are not disjoint and the shorthand's `||` cannot be split by the "
                   "component value. Whichever set is scanned FIRST would take the shared word and the "
                   "other longhand would silently read its initial value");
        }
    }
    /* THE THREE PART TABLES ARE ONE INDEX, and css_shorthand_component reads all three by it: the part index
       `border_part_index` answers with names the component grammar (BORDER_PARTS), the initial value the
       triple falls back to (BORDER_PART_INITIAL) and the four-side shorthand of that part
       (BORDER_PART_SHORTHAND). A row reordered in one and not the others would expand `border-color` through
       the `<line-width>` grammar and drop every colour. */
    for (i = 0; i < CSS_SH_N(BORDER_PARTS); i++) {
        const CssShorthandRow *row = css_sh_row(BORDER_PART_SHORTHAND[i]);
        unsigned s;

        DCHECK(CSS_SH_N(BORDER_PART_INITIAL) == CSS_SH_N(BORDER_PARTS) &&
                   CSS_SH_N(BORDER_PART_SHORTHAND) == CSS_SH_N(BORDER_PARTS),
               "the three border-part tables have different lengths, so one of them is indexed past its end by "
               "a part index the other two answer for");
        DCHECK(row != NULL && row->n == 4,
               "a border part's four-side shorthand is not a recorded four-longhand row");
        for (s = 0; s < 4; s++) {
            char name[40];

            snprintf(name, sizeof name, "border-%s-%s", SIDES[s], BORDER_PARTS[i]);
            DCHECK(strcmp(row->longhands[s], name) == 0,
                   "a border part's four-side shorthand does not name that part's four side longhands in side "
                   "order — the rotation writes each component into the slot SIDE_OF names, so a list in another "
                   "order assigns `border-color: red green` to the wrong sides");
        }
    }
#endif
}

bool css_shorthand_complete_for(const char *longhand)
{
    /* THE LONGHANDS WHOSE SHORTHAND SET IS RECORDED IN FULL, and what makes each complete:
         overflow-x, overflow-y — `overflow` is the only shorthand in CSS that sets them (css-overflow §3.1;
           the logical `overflow-block`/`overflow-inline` are longhands of the same group, not shorthands);
         display, float, position, box-sizing — NO shorthand sets any of the four;
         clear — NO shorthand in CSS sets it. CSS 2.1 §9.5.2 "Controlling flow next to floats: the 'clear'
           property" declares it as a standalone property with its own `Value:`, `Initial:` and `Computed
           value:` lines, and CSS 2.1 states no container over it; CSS Page Floats 3 redeclares the same
           property name and adds no shorthand either. It shares its section's
           subject with `float` and its name with nothing — CSS 2.1 §9.5.1 "Positioning the float: the
           'float' property" declares `float` separately, and the two are siblings rather than longhands of
           anything. IT IS IN lexbor's PROPERTY REGISTRY
           (`LXB_CSS_PROPERTY_CLEAR`, initial `none`), so the row is what lets a declaration
           the cascade already carries be READ as a computed value;
         the four margins and the four paddings, physical and flow-relative — see the margin and padding groups
           below;
         width, height, min-width, max-width, min-height, max-height — NO shorthand sets any of them. CSS 2.1
           has none, and css-sizing adds none: `flex` sets `flex-basis`, not `width`, and `aspect-ratio` is a
           longhand of its own;
         color — NO shorthand sets it;
         visibility — NO shorthand in CSS sets it. css-display-3 §4 "Invisibility: the visibility property"
           declares it as a standalone property with its own `Value:` line (`visible | hidden | collapse`) and
           its own `Computed value:` line, and the module states no shorthand over it: §2's `display` decides
           whether a box is GENERATED and is a different property, which §4's own parenthesis says outright
           ("Set the display property to none to suppress box generation altogether"). It shares a keyword
           with `overflow` (`hidden`) and a name with nothing;
         flex-direction, flex-wrap — `flex-flow` is the only shorthand that sets either (css-flexbox-1 §5.3,
           whose `Value:` line is exactly those two longhands), and it is a row of lexbor's registry. §7.1's `flex`
           sets the three flexibility longhands and neither of these two.
           THIS PARAGRAPH STOOD FOR A WHILE WITH NEITHER NAME IN THE LIST BELOW, which is the quietest shape
           this defect has and is worth recording rather than tidying away: the ARGUMENT was written and the
           two entries were not, so the reasoning read as done while the predicate answered FALSE — and
           css_computed_value.c asserts this predicate before it derives anything, so every read of either
           property aborted at a message about an UNEXPANDED SHORTHAND for a shorthand that was in fact
           expanded. A list a paragraph argues for is a list a reader will believe without checking;
         flex-grow, flex-shrink, flex-basis — css-flexbox-1 §7.1 "The flex Shorthand"'s `flex` is the ONLY
           shorthand in CSS that sets any of the three, and it is in the table above. §7.1's `Value:` line is
           `none | [ <'flex-grow'> <'flex-shrink'>? || <'flex-basis'> ]`, which is exactly these three and
           nothing else, while §7.2.1, §7.2.2 and §7.2.3 declare each as a standalone longhand with its own
           `Value:`, `Initial:` and `Computed value:` lines. No module states a second container over them:
           §5.3's `flex-flow` sets `flex-direction` and `flex-wrap` and none of these, §5.4's `order` is a
           sibling property about painting and ordering rather than about flexibility, and CSS Box Alignment 3's
           `place-*` shorthands are over `align-*`/`justify-*`, which are different properties again. All three
           ARE in lexbor's property registry, so — like `text-align` and unlike the border longhands — their own
           declarations were typed and validated all along and it was the SHORTHAND that set nothing: a
           `flex: 1` reached the cascade as a declaration of a property no consumer reads, and §9.9.3 "Flex Item
           Intrinsic Size Contributions"' cap and floor would have read a `flex-grow` of 0 and a `flex-shrink`
           of 1 off every item on every page that writes the shorthand;
         THE EIGHT css-backgrounds-3 §2.10 NAMES — `background` is the ONLY shorthand in CSS that sets any of
           them, and it is in the table above. §2.10 states the whole of the relation in its own words ("given
           a valid declaration, for each layer the shorthand first sets the corresponding value of each of
           background-image, background-position, background-size, background-repeat, background-origin,
           background-clip and background-attachment to that property's initial value … finally
           background-color is set to the specified color"), and each of the eight is declared as a standalone
           longhand by its own section (§2.2 through §2.9). No module states a second container over them:
           §5.7 "Border Image Shorthand: the border-image property" sets the five `border-image-*` longhands
           and none of these, and CSS Logical states no flow-relative group over any of the eight, so there is
           no `background-*-block`/`-inline` pair to be a second spelling of one.
           `background-color` IS THE ONE THIS ROW WAS BUILT FOR, and it is the quietest shape the missing-row
           defect has: it is in CSSOM §9's unconditional used-value list, so `getComputedStyle(el)
           .backgroundColor` is a USED value and every used-value consumer asserts this predicate first — which
           means a `background: red` two lines above the read was not merely unexpanded, it was UNREACHABLE,
           and the answer would have been `transparent` with a real colour to show for it;
         caret-color is NOT here: it needs css-ui-4 §5.2.4 "Insertion caret shorthand: caret", which is not in
           the table above, and the longhand is not in lexbor's property registry either, so a row alone would
           not finish it — the cascade has no value to read for a property nothing types;
         the twelve border side longhands — THREE shorthands set each and all three are in the table above:
           `border-width` (or `border-style`, or `border-color`), `border-<side>` and `border`, which is
           css-backgrounds-3 §3.3, §3.2, §3.1 and §3.4. `border-image` sets no width, style or color longhand
           (its own `border-image-width` is a different property), and the logical `border-block`/
           `border-inline` group sets the logical longhands, which lexbor's registry does not carry and which
           are different properties for the same reason `margin-block` is.
       THE OTHER HALF OF THE QUESTION — is every one of those shorthands one the expansion above actually takes
       APART — is no longer asked HERE, because it is now a property of the TABLE rather than of a longhand:
       css_shorthand_init runs every row's fixture through the expansion and back and crashes on a row that does
       not answer for one of its own longhands. It used to be a per-call read of an `expands` flag whose only
       FALSE was `border-color`, and the flag is gone with the gap.
       A name absent from this list is not "probably fine": it is a question nobody has answered, and the
       answer decides whether a `margin: 0` two lines up was read or ignored.
       THIS LIST IS NOT DERIVED FROM THE TABLE ABOVE AND CANNOT BE, which the header states the whole of: the
       question quantifies over CSS and the table knows only what is in it, so a derivation over the rows would
       be wrong in BOTH directions — it could not produce `display`, which no row mentions and which is complete
       because NO shorthand in CSS sets it, and it would answer TRUE for `border-image-source`, which the
       `border` row names and which css-backgrounds-3 §5.7 makes incomplete. What is tied to the table is the partition:
       css_shorthand_init asserts that every longhand the table names is in this list or in
       SH_INCOMPLETE_BY_DESIGN and never in both, so a row added with no decision about its longhands crashes
       at init rather than reaching here and answering FALSE.
       `direction` and `writing-mode` — NO shorthand in CSS sets either. css-writing-modes-4 declares both as
       standalone properties (§2.1 "Specifying Directionality: the direction property", §3.2 "Block Flow
       Direction: the writing-mode property"), each with its own `Value:` line and its own `Computed value:`
       line, and the module states no shorthand over them — its own §3.2.1 "Obsolete SVG1.1 writing-mode Values"
       is about VALUES of `writing-mode` and not about a second property that sets it. The `text-orientation`
       §5.1 declares is a sibling longhand, not a container.
       `baseline-source`, `alignment-baseline` and `baseline-shift` — css-inline-3 §4.2's `vertical-align` is
       the only shorthand that sets any of the three, and it is in the table above. §4.2 says so in its own
       words for the first ("if first or last is specified, it sets baseline-source, which is otherwise reset
       to auto") and declares the other two as its remaining components; no other module states a shorthand
       over them, and CSS Box Alignment 3's `place-*` shorthands are over `align-*`/`justify-*`, which are
       different properties. THE ROW THAT MADE THIS ANSWERABLE IS THE SHORTHAND'S, and until it existed a
       `vertical-align: middle` set NO longhand at all — the declaration reached the cascade as one lexbor had
       typed and nothing had taken apart, so all three read as undeclared, with their initial values to show
       for it and nothing to say the declaration was never looked at.

       `transform` — NO shorthand in CSS sets it. css-transforms-1 §3 "The transform Property" declares it as a
       standalone property with its own `Value:` line (`none | <transform-list>`), and the module states no
       shorthand over it: its §4 `transform-origin` and §5 `transform-box` are SIBLING longhands, not
       containers, and css-transforms-2's `translate`, `rotate`, `scale` and `perspective` are separate
       PROPERTIES that contribute to the same rendering — §3's own "Any computed value other than none for the
       transform affects containing block and stacking context" is stated over this property alone — rather
       than longhands of this one. `transition` and `animation` name a property, they do not set it.

       The font longhands. css-fonts-4 §2.7's `font` is the only
       shorthand in CSS that sets `font-size`, `line-height`, `font-family`, `font-style`, `font-weight` or
       `font-stretch` — §2.3.1 makes `font-width` a legacy name ALIAS of that last one rather than a second
       property — and it is the only one that resets `font-feature-settings`, `font-kerning`,
       `font-language-override`, `font-optical-sizing`, `font-size-adjust` or `font-variation-settings`. It is
       in the table above, so those twelve are complete.
       The seven `font-variant-*` longhands are set by `font` and by css-fonts-4 §6.11's `font-variant`, a
       lexbor registry row.

       `text-align` and `text-align-last` — no shorthand sets either: this engine follows Chrome 155's
       longhand `text-align` rather than css-text-4 §7.1's shorthand (see the registry row in
       engine/lexbor/utils/lexbor/css/names.py).

       CSS 2.1 §17 Tables' `caption-side`, `table-layout`, `border-collapse` and `border-spacing` — NO
       shorthand in CSS sets any of the four. §17.4.1 Caption position and alignment, §17.5.2 Table width
       algorithms: the 'table-layout' property, §17.6 Borders and §17.6.1 The separated borders model each
       declare one of them as a standalone property with its own `Value:` line, and CSS 2.1 states no container
       over any of them. THE ONE THAT LOOKS LIKE A COUNTEREXAMPLE IS `border`, AND IT IS NOT ONE: css-
       backgrounds-3 §3.4 "Border Shorthand Property: the border property" sets the twelve `border-*-width`,
       `border-*-style` and `border-*-color` longhands — the same twelve this list already records three
       shorthands for — and neither `border-collapse` nor `border-spacing` is among them. The two share a
       PREFIX with that family and nothing else: they are §17.6's two properties about which BORDER MODEL a
       table is in and how far apart separated cell borders sit, not about any one box's own border edge.
       All four are absent from lexbor's property registry, so their grammars are this component's (the §17
       table above) and a declaration reaching the cascade has been through one.

       `align-items`, `align-self`, `justify-items` and `justify-self` — css-align-3 §7.3 "Default Alignment
       Shorthand: the place-items property"' `place-items` and §6.3 "Self-Alignment Shorthand: the place-self
       property"' `place-self` are the only shorthands that set any of the four, and both are rows of lexbor's
       registry.

       `z-index` — NO shorthand in CSS sets it. CSS 2.1 §9.9.1 "Specifying the stack level: the 'z-index'
       property" declares it as a standalone property with its own `Value:` line (`auto | <integer> |
       inherit`), and no later module states a container over it: css-position-3 §3.2 "Box Insets Shorthands:
       the inset-block , inset-inline , and inset properties" is the only shorthand that module adds and it
       sets the four INSET longhands, which are the box's position along two axes rather than along the
       z-axis; css-display-3 §3's `order` is a sibling property about a flex or grid item's ORDINAL inside
       its container and sets nothing. The name it shares a prefix with — nothing — is the reason this row
       is short: there is no family here to have missed a member of.
       IT IS IN lexbor's PROPERTY REGISTRY (`LXB_CSS_PROPERTY_Z_INDEX`, initial `LXB_CSS_Z_INDEX_AUTO`), so a
       `z-index: 3` declaration has been typed and validated all along and this row is what lets the value be
       READ as a computed one: core/css/css_computed_value.c asserts this predicate before it derives
       anything.

       `top`, `right`, `bottom` and `left` — css-position-3 §3.2 "Box Insets Shorthands: the inset-block ,
       inset-inline , and inset properties"' THREE shorthands are the only ones in CSS that can decide any of
       the four, and ALL THREE ARE NOW IN THE TABLE ABOVE. That is one more than a reader counts from §3.2's
       physical sentence alone, and the extra two are the whole reason this row could not be written before.
       §3.2's `inset` is the direct one: its `Value:` line is `<'top'>{1,4}` and it assigns "to the
       corresponding physical longhand properties — top , right , bottom , and left — which for historical
       reasons do not have an inset- prefix". `inset-block` and `inset-inline` set the FLOW-RELATIVE longhands,
       and for every other four-side family in this list that would end the question — the dismissal three
       paragraphs up, that a logical group's shorthands "set the logical longhands, which are different
       properties", is the one `margin` and `padding` are recorded under. IT DOES NOT HOLD HERE, and the
       sentence that overturns it is css-logical-1 §4 "Flow-Relative Box Model Properties"': paired properties
       "share a computed value", which "is determined by cascading the declarations of both properties together
       as one". core/css/css_style_declaration.c's `cssom_cascaded_value` implements exactly that — it resolves
       `left`'s partner for this element's writing mode and collects BOTH members' declarations into one
       cascade — so in `horizontal-tb`/`ltr` an `inset-inline: 10px` IS a declaration of `left`'s own cascade,
       and a row recorded on the strength of the `inset` row alone would have claimed a completeness that is
       false in precisely the direction this predicate exists to catch.
       THE SAME THREE SHORTHANDS ARE DECLARED A SECOND TIME, by css-logical-1 §4.3 "Flow-Relative Offsets: the
       inset-block-start , inset-block-end , inset-inline-start , inset-inline-end properties and inset-block ,
       inset-inline , and inset shorthands", with the identical `Value:` lines and the identical rules — its
       `inset` sentence is "this shorthand property sets the top, right, bottom, and left properties" and its
       `{1,2}` rule is "if only one value is given, it applies to both the start and end edges". Two standards
       stating one property definition is not two containers and adds no row here; it is recorded so that a
       reader who finds §4.3 does not read it as one. WHERE THE TWO DISAGREE IS THE `Initial:` LINE — §3.2
       gives `inset` `auto` and §4.3 gives it "see individual properties" — and nothing here reads it, because
       a shorthand's own `Initial:` line is the `whole_initial` field and only CSS_SH_ALL_OF consults it. A
       diff that gives one of these three rows a `whole_initial` is choosing between two standards and owes
       that choice a sentence.
       ALL EIGHT §3.1 LONGHANDS ARE IN lexbor's PROPERTY REGISTRY (`LXB_CSS_PROPERTY_TOP`, `_LEFT`, `_BOTTOM`,
       `_RIGHT` and the four `_INSET_*`, each with an initial of `LXB_CSS_VALUE_AUTO`, which is §3.1's own
       `Initial: auto`), so their declarations were typed and validated all along and it was the three
       SHORTHANDS that set nothing: lexbor's registry carries none of them, so an `inset: 0` reached the
       cascade as a `__CUSTOM` nothing took apart. The four physical ones ARE modelled by
       core/css/css_computed_value.c, so this predicate was the LAST of the two asserts standing between a
       consumer and the value — CSS 2.1 §10.3.7 "Absolutely positioned, non-replaced elements"' constraint
       equation reads `css_computed_length(el, "left")` for every absolutely positioned box, which is most
       boxes of most application pages, and it aborted there.
       THE FOUR FLOW-RELATIVE ONES ARE RECORDED TOO and their set is the pair above and nothing else: §3.2's
       `inset` is stated over the physical four by name, so it is no container for them. What they have not got
       is a `Computed value:` line in core/css/css_computed_value.c, so a reader asking for one crashes at
       `css_cv_modelled`'s FIRST assert naming the property — the same genuinely-open question the two
       `justify-*` rows above are in, and a different question from this one.

       `list-style-position`, `list-style-image` and `list-style-type` — css-lists-3 §3.6 "Styling Markers: the
       list-style shorthand property"' `list-style` is the ONLY shorthand in CSS that sets any of the three, and
       IT IS NOW IN THE TABLE ABOVE. That row is the whole of what these entries were waiting on. §3.6 states
       the relation in its own words ("The list-style property is a shorthand notation for setting the three
       properties list-style-type, list-style-image, and list-style-position at the same place in the style
       sheet"), while css-lists-3 §3.5 "Positioning Markers: The list-style-position property", §3.3 "Image Markers: the
       list-style-image property" and §3.4 "Text-based Markers: the list-style-type property" each declare one
       of them as a standalone longhand with its own `Value:`, `Initial:` and `Computed value:` lines. No module
       states a second container over them: css-lists-3 §3.7 "The marker-side property"' `marker-side` and §4's
       `counter-reset`, `counter-increment` and `counter-set` are sibling properties of the same module that set
       nothing, and the `::marker` pseudo-element §3.1 "The ::marker Pseudo-Element" names takes properties of
       its own rather than setting these.
       UNTIL THAT ROW EXISTED A `list-style: none` SET NOTHING AT ALL, which is the quietest shape this defect
       has and the one `text-align`, `vertical-align` and the `place-*` pair were each in — with one difference
       that made it louder on real pages and is why it is recorded: lexbor's registry carries NO `list-style`
       anything, so BOTH spellings were unmodelled, and a page writing the shorthand every reset stylesheet
       carries read back §3.4's `Initial:` of `disc` while the byte-identical `list-style-type: none` beside it
       was honoured. core/css/css_style_declaration.c's unregistered-initial table states the registry
       derivation and its armed control.
       WHAT THESE THREE HAVE NOT GOT IS A `Computed value:` LINE in core/css/css_computed_value.c, so a reader
       asking for one crashes at `css_cv_modelled`'s FIRST assert naming the property — the same genuinely-open
       question the two `justify-*` rows and the four flow-relative inset rows above are in, and a different
       question from this one.

       The margin and padding groups are complete: `margin`/`padding` and css-logical-1 §4.2's `margin-block`/
       `margin-inline` and §4.4's `padding-block`/`padding-inline` are all in the table above, and the paired
       cascade makes each a declaration of both members of a pair, so the physical and the flow-relative
       longhands of both groups are recorded below. */
    static const char *const RECORDED[] = {
        "overflow-x", "overflow-y", "display", "float", "clear", "position", "box-sizing", "color",
        "tab-size",
        /* css-text-4 §3's `white-space` and §5.5's `text-wrap`, registry rows, are the only shorthands over these. */
        "white-space-collapse", "text-wrap-mode", "text-wrap-style",
        /* `text-justify` — css-text-4 §7.5 declares it standalone and no shorthand sets it. */
        "text-justify",
        "direction", "writing-mode", "transform", "visibility",
        /* `unicode-bidi` — css-writing-modes-4 §2.2 declares it standalone and no shorthand sets it. */
        "unicode-bidi",
        /* `text-orientation` — css-writing-modes-4 §5.1 declares it standalone. §5.1.3 "Obsolete: the SVG1.1
           glyph-orientation-vertical property" lets a UA alias that property as its shorthand, optionally; this
           engine does not support it, so lexbor drops its declarations and none sets this longhand. */
        "text-orientation",
        /* `contain` — css-contain-2 §2 declares it standalone and no shorthand sets it. */
        "contain",
        /* css-contain-2 §4's `content-visibility` is declared standalone; css-sizing-4 §5.1's `contain-intrinsic-size`, in the
           table above, is the only shorthand over the four. */
        "content-visibility",
        "contain-intrinsic-width", "contain-intrinsic-height", "contain-intrinsic-inline-size", "contain-intrinsic-block-size",
        /* CSS Conditional 5 §5.3's `container`, in the table above, is the only shorthand over these two. */
        "container-type", "container-name",
        /* `will-change` — css-will-change-1 §2 declares it standalone and no shorthand sets it. */
        "will-change",
        /* `transform-box` — css-transforms-1 §5 declares it standalone and no shorthand sets it. */
        "transform-box",
        /* `transform-origin` — css-transforms-1 §4 declares it standalone and no shorthand sets it. */
        "transform-origin",
        /* css-transforms-2 §5's three individual transforms, each declared standalone. */
        "translate", "rotate", "scale",
        /* css-transforms-2 §7, §8, §9 and §10, each declared standalone. */
        "perspective", "perspective-origin", "transform-style", "backface-visibility",
        /* css-color-4 §3.3, filter-effects-1 §5, filter-effects-2 §2 and compositing-2 §3.4.1 and §3.4.2, each
           declared standalone. */
        "opacity", "filter", "backdrop-filter", "mix-blend-mode", "isolation",
        /* css-scrollbars-1 §2 and §3 and css-overflow-3 §5.2, each declared standalone. */
        "scrollbar-color", "scrollbar-width", "scrollbar-gutter",
        /* css-images-3 §4.5, §4.6, §5.1 and §5.2, each declared standalone. */
        "object-fit", "object-position", "image-orientation", "image-rendering",
        /* css-ui-4 §4.1 and SVG 2 §13.10.2, each declared standalone. */
        "resize", "text-rendering",
        /* css-masking-1 §5.1 and Appendix A, each declared standalone. */
        "clip-path", "clip",
        /* css-viewport-1 §4, declared standalone. */
        "zoom",
        /* css-ui-4 §5.1.1 and §6.1, each declared standalone. */
        "cursor", "user-select",
        /* css-size-adjust-1 §3, declared standalone. */
        "text-size-adjust",
        /* css-sizing-4 §4.1, declared standalone. */
        "aspect-ratio",
        /* Pointer Events 4 §7.1, declared standalone. */
        "touch-action",
        /* css-overscroll-1 §4.1's `overscroll-behavior`, in the table above, is the only shorthand over the first two. */
        "overscroll-behavior-x", "overscroll-behavior-y", "overscroll-behavior-inline", "overscroll-behavior-block",
        /* css-scroll-snap-1 §5.1's `scroll-margin`, `scroll-margin-block` and `scroll-margin-inline` and §4.2's three
           of scroll-padding, in the table above, are the only shorthands over these. */
        "scroll-margin-top", "scroll-margin-right", "scroll-margin-bottom", "scroll-margin-left",
        "scroll-margin-block-start", "scroll-margin-block-end",
        "scroll-margin-inline-start", "scroll-margin-inline-end",
        "scroll-padding-top", "scroll-padding-right", "scroll-padding-bottom", "scroll-padding-left",
        "scroll-padding-block-start", "scroll-padding-block-end",
        "scroll-padding-inline-start", "scroll-padding-inline-end",
        /* css-ui-4 §3.1's `outline`, in the table above, is the only shorthand over its three; §3.5's
           outline-offset is declared standalone (§3.1: "The shorthand purposefully omits the outline-offset
           property"). */
        "outline-color", "outline-style", "outline-width", "outline-offset",
        /* css-backgrounds-3 §6.1 and css-text-decor-4 §4, each declared standalone. */
        "box-shadow", "text-shadow",
        /* `pointer-events` — NO shorthand in CSS sets it. css-ui-4 §6.2 "Exclusion from Hit-testing: the
           pointer-events property" declares it as a standalone property with its own `Value:` line
           (`auto | none`) and its own `Computed value:` line, and the module states no shorthand over it:
           css-ui-4 §6.3 "Preventing All Interaction: the interactivity property"'s `interactivity` is a
           SEPARATE property that css-ui-4 §6.3 says acts ON this one's behalf
           ("Hit-testing must act as if pointer-events was none, regardless of its actual value") rather than
           setting it, which is a different relation from a shorthand and leaves this longhand's own cascade
           untouched. It shares its section's subject with `interactivity` and its name with nothing.
           SVG 2 §15.6 REDECLARES THE SAME PROPERTY NAME with a wider keyword set, which css-ui-4 §6.2's own Note
           records ("SVG 2 § 15.6 The 'pointer-events' property defines a variant of this property for SVG
           elements, with more possible values. The effect of such values outside of SVG is currently not
           defined."), and adds no shorthand either — the same shape `clear` above has with CSS Page Floats 3. */
        "pointer-events",
        "flex-direction", "flex-wrap", "flex-grow", "flex-shrink", "flex-basis",
        "background-image", "background-position", "background-size", "background-repeat",
        "background-attachment", "background-origin", "background-clip", "background-color",
        "mask-image", "mask-position", "mask-size", "mask-repeat", "mask-origin", "mask-clip", "mask-composite", "mask-mode",
        /* CSS Animations 1 §4.9's `animation`, in the table above, is the only shorthand over these eight. */
        "animation-duration", "animation-timing-function", "animation-delay", "animation-iteration-count",
        "animation-direction", "animation-fill-mode", "animation-play-state", "animation-name",
        /* CSS Animations 2 §4.4 states no shorthand over it. */
        "animation-composition",
        /* CSS Transitions 2 §2.6's `transition` is the only shorthand over these five. */
        "transition-property", "transition-duration", "transition-timing-function", "transition-delay",
        "transition-behavior",
        "baseline-source", "alignment-baseline", "baseline-shift",
        "text-align", "text-align-last",
        /* css-text-4 states no shorthand over these three. */
        "text-transform", "letter-spacing", "word-spacing",
        "-webkit-box-orient", "-webkit-box-direction", "-webkit-box-align", "-webkit-box-pack", "-webkit-box-flex",
        "-webkit-box-ordinal-group", "-webkit-line-clamp",
        "word-break", "line-break", "hyphens", "overflow-wrap", "text-overflow", "text-indent",
        "font-size", "line-height", "font-family", "font-style", "font-weight", "font-stretch",
        "font-feature-settings", "font-kerning", "font-language-override", "font-optical-sizing",
        "font-size-adjust", "font-variation-settings",
        "font-variant-ligatures", "font-variant-caps", "font-variant-alternates", "font-variant-numeric",
        "font-variant-east-asian", "font-variant-position", "font-variant-emoji",
        "margin-top", "margin-right", "margin-bottom", "margin-left",
        "padding-top", "padding-right", "padding-bottom", "padding-left",
        "margin-block-start", "margin-block-end", "margin-inline-start", "margin-inline-end",
        "padding-block-start", "padding-block-end", "padding-inline-start", "padding-inline-end",
        "width", "height", "min-width", "max-width", "min-height", "max-height",
        /* css-logical-1 §4.1's six; no shorthand sets them or their physical partners. */
        "inline-size", "block-size", "min-inline-size", "min-block-size", "max-inline-size", "max-block-size",
        "border-top-width", "border-right-width", "border-bottom-width", "border-left-width",
        "border-top-style", "border-right-style", "border-bottom-style", "border-left-style",
        "border-top-color", "border-right-color", "border-bottom-color", "border-left-color",
        /* css-logical-1 §4.5's flow-relative ones; its shorthands are in the table above. */
        "border-block-start-width", "border-block-end-width",
        "border-inline-start-width", "border-inline-end-width",
        "border-block-start-style", "border-block-end-style",
        "border-inline-start-style", "border-inline-end-style",
        "border-block-start-color", "border-block-end-color",
        "border-inline-start-color", "border-inline-end-color",
        "caption-side", "table-layout", "border-collapse", "border-spacing",
        /* css-backgrounds-3 §4.1's `border-radius`, a registry row, is the only shorthand over the four
           physical corner radii; css-logical-1's flow-relative corner radii are longhands with no shorthand. */
        "border-start-start-radius", "border-start-end-radius", "border-end-start-radius", "border-end-end-radius",
        "border-top-left-radius", "border-top-right-radius", "border-bottom-right-radius",
        "border-bottom-left-radius",
        /* css-text-decor-4 §2.5's `text-decoration`, a registry row, is the only shorthand over the first four. */
        "text-decoration-line", "text-decoration-thickness", "text-decoration-style", "text-decoration-color",
        "text-underline-offset", "text-decoration-skip-ink", "-webkit-text-fill-color",
        /* SVG 2 §13.4's and §13.5's paint longhands; no shorthand sets them. */
        "fill", "fill-rule", "fill-opacity", "stroke", "stroke-width", "stroke-linecap", "stroke-linejoin",
        "stroke-miterlimit", "stroke-dasharray", "stroke-dashoffset", "stroke-opacity",
        /* SVG 2 §14.2.4.2's stop properties; no shorthand sets them. */
        "stop-color", "stop-opacity",
        /* SVG 2 §11.10.1.1's `text-anchor` and css-inline-3 §4.1's `dominant-baseline`; no shorthand sets them. */
        "text-anchor", "dominant-baseline",
        /* css-ui-4 §6.1's `appearance`; no shorthand sets it. */
        "appearance",
        /* css-color-adjust-1 §2.2's `color-scheme`; no shorthand sets it. */
        "color-scheme",
        /* css-gaps-1 §2.2's `gap`, a registry row, is the only shorthand over these two (§2.4's `grid-gap` is a
           name of it). */
        "row-gap", "column-gap",
        "column-width", "column-count", "column-height", "column-wrap", "column-span", "column-fill",
        /* css-fonts-4 §2.8.5's `font-synthesis`, a registry row, is the only shorthand over these three; Chrome 155's
           `font` does not reset them. */
        "font-synthesis-weight", "font-synthesis-style", "font-synthesis-small-caps",
        "align-items", "align-self", "justify-items", "justify-self",
        /* css-align-3 §5.2's `place-content`, a registry row, is the only shorthand over these two, and
           none sets css-display-3 §3's `order`. */
        "align-content", "justify-content", "order",
        "top", "right", "bottom", "left",
        "inset-block-start", "inset-block-end", "inset-inline-start", "inset-inline-end",
        "list-style-position", "list-style-image", "list-style-type",
        /* css-grid-1 §7.4's `grid-template` and §7.8's `grid`, both in the table above, are the only shorthands
           over the three template longhands, and `grid` the only one over the three implicit-grid ones. */
        "grid-template-rows", "grid-template-columns", "grid-template-areas",
        "grid-auto-rows", "grid-auto-columns", "grid-auto-flow",
        /* css-grid-1 §8.4's `grid-area`, `grid-column` and `grid-row`, all in the table above, are the only
           shorthands over §8.3's four. */
        "grid-row-start", "grid-column-start", "grid-row-end", "grid-column-end",
        "z-index",
        /* CSS Generated Content 3 §1's `content` is declared standalone; no shorthand sets it. */
        "content",
        /* css-lists-3 §4.1 and §4.2's counter properties are declared standalone; no shorthand sets them. */
        "counter-reset", "counter-increment", "counter-set",
        /* css-content-3 §4.1's `quotes` is declared standalone; no shorthand sets it. */
        "quotes",
    };
    unsigned i;

    DCHECK(longhand != NULL, "the shorthand-completeness question was asked about a NULL property name");
    for (i = 0; i < sizeof(RECORDED) / sizeof(RECORDED[0]); i++) {
        if (strcmp(RECORDED[i], longhand) != 0) continue;
        DCHECK(!css_shorthand_is_shorthand(longhand),
               "a SHORTHAND is listed among the longhands whose shorthand set is recorded — the two are asked "
               "different questions and a name cannot be both");
        return true;
    }
    return false;
}
