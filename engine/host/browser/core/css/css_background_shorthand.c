/* css-backgrounds-3 §2.10's `background` shorthand — see css_background_shorthand.h for why it is a component
   of its own. */
#include <ctype.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_background_shorthand.h"
#include "core/css/css_color.h"
#include "core/css/css_component_value.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_fill_layer.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"

#define BG_N(a) ((unsigned)(sizeof(a) / sizeof((a)[0])))

/* The slots of §2.10's `<bg-layer>`, which ARE indices into the longhand list below and into every parallel
   array in this file. A second numbering is how a `<visual-box>` pair ends up assigned to the wrong axis. */
#define BG_IMAGE      0
#define BG_POSITION   1
#define BG_SIZE       2
#define BG_REPEAT     3
#define BG_ATTACHMENT 4
#define BG_ORIGIN     5
#define BG_CLIP       6
#define BG_COLOR      7

const char *const CSS_BACKGROUND_SHORTHAND_LONGHANDS[CSS_BACKGROUND_SHORTHAND_N] = {
    "background-image", "background-position", "background-size", "background-repeat",
    "background-attachment", "background-origin", "background-clip", "background-color",
};

/* EACH PROPERTY'S OWN `Initial:` LINE, IN THE FORM THIS FILE SERIALIZES IT — which is not always the form the
   line is written in, and the difference is a spec rule rather than a convenience.
     §2.3 background-image      -> none
     §2.6 background-position   -> `0% 0%`, already the two components css-values-4 §8.3.2 always writes
     §2.9 background-size       -> the line reads `auto`, and §2.9.1 "Serialization of background-size values"
                                   says the type's specified value "always serialize[s] as two values, even
                                   when the second value is auto", so its serialization is `auto auto`. The two
                                   are one value written two ways, and this array is the SERIALIZED face
                                   because that is the face §6.7.2's omission rule compares against.
     §2.4 background-repeat     -> repeat
     §2.5 background-attachment -> scroll
     §2.8 background-origin     -> padding-box
     §2.7 background-clip       -> border-box
     §2.2 background-color      -> transparent
   THE TWO `<visual-box>` INITIALS DIFFER, which is the one thing that makes §2.10's one-value form a rule
   rather than a shorthand for equality: `origin: padding-box, clip: border-box` is BOTH-INITIAL and writes
   nothing, while `origin: border-box, clip: border-box` is EQUAL and writes one value. A serializer that
   tested only equality would emit `padding-box border-box` for an undeclared background. */
static const char *const BG_INITIAL[CSS_BACKGROUND_SHORTHAND_N] = {
    "none", "0% 0%", "auto", "repeat", "scroll", "padding-box", "border-box", "transparent",
};

/* THE LONGEST `<final-bg-layer>` §2.10's grammar admits, component by component: `<bg-image>` (1) plus
   `<bg-position>` at css-backgrounds-3 §2.6's four (4) plus the `/` delim (1) plus `<bg-size>`'s `{2}` (2)
   plus `<repeat-style>`'s `{1,2}` (2) plus `<attachment>` (1) plus two `<visual-box>` (2) plus
   `<'background-color'>` (1) — fourteen. A layer longer than that matches NO arm, so refusing it is the
   grammar's own answer. */
#define BG_MAX_WORDS CSS_FILL_LAYER_MAX_WORDS

/* ---- §2.10's TERM GRAMMARS ------------------------------------------------------------------------------
 *
 * Each matcher answers how many component values it CONSUMED (0 for no match) and writes the term's own
 * serialized specified value. The keyword sets below are DISJOINT — no `<repeat-style>` word is an
 * `<attachment>` word is a `<visual-box>` word is one of css-values-4 §8.3's position keywords, and none of
 * them is a CSS named colour — which is what lets a `||` whose terms are order-free be partitioned by looking
 * at one component at a time. */

/* §2.5 "Affixing Images: the background-attachment property": `<attachment> = scroll | fixed | local`. */
static const char *const BG_ATTACHMENT_KEYWORDS[] = { "scroll", "fixed", "local" };
/* css-box-4 §2.3 "Box-edge Keywords": `<visual-box> = content-box | padding-box | border-box`, which is what
   §2.7 "Painting Area: the background-clip property" and §2.8 "Positioning Area: the background-origin
   property" both name. */
static const char *const BG_VISUAL_BOX_KEYWORDS[] = { "content-box", "padding-box", "border-box" };
static unsigned bg_match_attachment(const char *const *w, const size_t *wl, unsigned n, char **out)
{
    const char *kw;

    if (n == 0) return 0;
    kw = css_fill_layer_keyword(BG_ATTACHMENT_KEYWORDS, BG_N(BG_ATTACHMENT_KEYWORDS), w[0], wl[0]);
    if (!kw) return 0;
    *out = css_fill_layer_strdup(kw);
    return 1;
}

static unsigned bg_match_visual_box(const char *const *w, const size_t *wl, unsigned n, char **out)
{
    const char *kw;

    if (n == 0) return 0;
    kw = css_fill_layer_keyword(BG_VISUAL_BOX_KEYWORDS, BG_N(BG_VISUAL_BOX_KEYWORDS), w[0], wl[0]);
    if (!kw) return 0;
    *out = css_fill_layer_strdup(kw);
    return 1;
}

/* §2.2 "Base Color: the background-color property"'s `<color>`, through core/css/css_color.h — the agent's ONE
   `<color>` parse, the same one the colour well and the canvas go through. */
static unsigned bg_match_color(const char *const *w, const size_t *wl, unsigned n, char **out)
{
    CssColor c;

    if (n == 0) return 0;
    if (!css_color_parse(w[0], wl[0], &c)) return 0;
    *out = css_fill_layer_dupn(w[0], wl[0]);
    return 1;
}

/* ---- one layer ------------------------------------------------------------------------------------------ */

typedef struct { char *v[CSS_BACKGROUND_SHORTHAND_N]; } BgLayer;

static void bg_layer_free(BgLayer *l)
{
    unsigned i;

    for (i = 0; i < CSS_BACKGROUND_SHORTHAND_N; i++) {
        free(l->v[i]);
        l->v[i] = NULL;
    }
}

/* §2.10's `<bg-layer>` (or `<final-bg-layer>`), partitioned one component value at a time.
   §2.10's OWN SENTENCE IS WHY AN UNSET SLOT STAYS NULL RATHER THAN GETTING ITS INITIAL HERE: "for each layer
   the shorthand first sets the corresponding value of each of [the seven] to that property's initial value,
   then assigns any explicit values specified for this layer". The initial is therefore a property of the
   LAYER and is filled by the caller out of BG_INITIAL; keeping the slot NULL is what lets the serialization
   direction tell "the author wrote the initial" from "the author wrote nothing", which §6.7.2's omission rule
   does not need to distinguish but §2.10's non-final-layer colour check does.
   THE POSITION IS TRIED FIRST AT EVERY COMPONENT, because it is the only multi-component term and css-values-4
   §8.3.1 "Parsing <position>" makes it greedy; every other term is one or two keywords whose sets are
   disjoint from each other and from a position's, so their order among themselves cannot matter. */
static bool bg_layer_parse(const char *text, size_t len, bool final, BgLayer *out)
{
    const char *w[BG_MAX_WORDS];
    size_t wl[BG_MAX_WORDS];
    int n = css_component_values(text, len, w, wl, BG_MAX_WORDS);
    unsigned i = 0, rest;
    char *v = NULL;
    unsigned took;

    memset(out, 0, sizeof *out);
    if (n <= 0) return false;
    while (i < (unsigned)n) {
        rest = (unsigned)n - i;
        if (!out->v[BG_POSITION] && (took = css_fill_layer_match_position(w + i, wl + i, rest, &v)) != 0) {
            out->v[BG_POSITION] = v;
            i += took;
            /* `[ / <bg-size> ]?` — the ONE infix in the grammar, and it is anchored to the position: a `/`
               anywhere else matches no term and drops the declaration, which is what the fall-through below
               does with it. */
            if (i < (unsigned)n && wl[i] == 1 && w[i][0] == '/') {
                i++;
                took = css_fill_layer_match_size(w + i, wl + i, (unsigned)n - i, &v);
                if (took == 0) { bg_layer_free(out); return false; }
                out->v[BG_SIZE] = v;
                i += took;
            }
            continue;
        }
        if (!out->v[BG_REPEAT] && (took = css_fill_layer_match_repeat(w + i, wl + i, rest, &v)) != 0) {
            out->v[BG_REPEAT] = v;
            i += took;
            continue;
        }
        if (!out->v[BG_ATTACHMENT] && (took = bg_match_attachment(w + i, wl + i, rest, &v)) != 0) {
            out->v[BG_ATTACHMENT] = v;
            i += took;
            continue;
        }
        if (!out->v[BG_CLIP] && (took = bg_match_visual_box(w + i, wl + i, rest, &v)) != 0) {
            /* §2.10: "if two values are present, then the first sets background-origin and the second
               background-clip" — so the FIRST fills the origin slot and the second the clip slot, and the
               one-value case is resolved after the whole layer is read. */
            out->v[out->v[BG_ORIGIN] ? BG_CLIP : BG_ORIGIN] = v;
            i += took;
            continue;
        }
        /* THE IMAGE IS ASKED BEFORE THE COLOUR, which is §2.10's own term order and is also the ordering that
           cannot go wrong: `<bg-image>`'s `none` keyword and its functions are decidable without consulting
           `<color>`, while `<color>`'s grammar is the widest in the layer — a colour parse asked first would
           be the one place a keyword belonging to another term could be silently absorbed. */
        if (!out->v[BG_IMAGE] && (took = css_fill_layer_match_image(w + i, wl + i, rest, &v)) != 0) {
            out->v[BG_IMAGE] = v;
            i += took;
            continue;
        }
        /* §2.10's Note: "a color is permitted in <final-bg-layer>, but not in <bg-layer>". A colour in an
           earlier layer therefore matches no term at all and drops the declaration, which is the spec's own
           answer and not an extra rule. */
        if (final && !out->v[BG_COLOR] && (took = bg_match_color(w + i, wl + i, rest, &v)) != 0) {
            out->v[BG_COLOR] = v;
            i += took;
            continue;
        }
        bg_layer_free(out);
        return false;
    }
    /* §2.10: "if one <visual-box> value is present then it sets both background-origin and background-clip to
       that value." */
    if (out->v[BG_ORIGIN] && !out->v[BG_CLIP]) out->v[BG_CLIP] = css_fill_layer_strdup(out->v[BG_ORIGIN]);
    return true;
}

static int bg_longhand_index(const char *longhand)
{
    unsigned i;

    if (!longhand) return -1;
    for (i = 0; i < CSS_BACKGROUND_SHORTHAND_N; i++)
        if (strcmp(CSS_BACKGROUND_SHORTHAND_LONGHANDS[i], longhand) == 0) return (int)i;
    return -1;
}

/* ---- the forward direction ------------------------------------------------------------------------------ */

char *css_background_shorthand_component(const char *value, const char *longhand)
{
    int idx = bg_longhand_index(longhand);
    size_t len, pos;
    const char *g;
    size_t gl;
    unsigned total = 0, k = 0;
    CssFillLayerBuf b;
    char *color = NULL;

    DCHECK(value != NULL, "a `background` declaration was expanded with no value");
    if (idx < 0) return NULL;
    /* CSS Cascade §Shorthand Properties: "if a shorthand is specified as one of the CSS-wide keywords, it sets
       all of its sub-properties to that keyword" — the ENTIRE value, ahead of §2.10's own grammar, in which
       `inherit` is no term at all. §7's DEFAULTING step is what resolves it. */
    if (css_wide_keyword(value)) return css_fill_layer_strdup(value);
    len = strlen(value);
    for (pos = 0; css_comma_list_next(value, len, &pos, &g, &gl);) total++;
    if (total == 0) return NULL;
    css_fill_layer_buf_init(&b);
    for (pos = 0; css_comma_list_next(value, len, &pos, &g, &gl);) {
        BgLayer layer;

        k++;
        if (!bg_layer_parse(g, gl, k == total, &layer)) {
            free(b.s);
            free(color);
            return NULL;
        }
        if (idx == BG_COLOR) {
            /* §2.10: "finally background-color is set to the specified color, if any, else set to its initial
               value" — ONE value for the whole declaration rather than one per layer, which is why this slot
               is not part of the comma-joined list below. */
            if (layer.v[BG_COLOR]) {
                free(color);
                color = css_fill_layer_strdup(layer.v[BG_COLOR]);
            }
        } else {
            if (k > 1) css_fill_layer_buf_addz(&b, ", ");
            css_fill_layer_buf_addz(&b, layer.v[idx] ? layer.v[idx] : BG_INITIAL[idx]);
        }
        bg_layer_free(&layer);
    }
    if (idx == BG_COLOR) {
        free(b.s);
        return color ? color : css_fill_layer_strdup(BG_INITIAL[BG_COLOR]);
    }
    return b.s;
}

bool css_background_shorthand_validates_longhand(const char *longhand)
{
    int idx = bg_longhand_index(longhand);

    /* `background-color` and `background-position` are the two §2.10 names that lexbor's property registry
       carries, so its parser has already validated and canonically serialized the declaration and a second
       grammar here would be one question with two answers. */
    return idx >= 0 && idx != BG_COLOR && idx != BG_POSITION;
}

/* THE `Initial:` LINE of one of §2.10's eight, READ OFF THE SAME ARRAY the shorthand serializer omits against.
   An initial value is a fact about the PROPERTY, stated on its own `Initial:` line, and it is true whether or
   not anything asks for it — but SEVEN OF THE EIGHT ARE IN NO REGISTRY, so nothing else in this engine holds
   the fact and css-cascade-5 §7.1 "Initial Values" had nothing to fall to for them. This entry is what lets
   the cascade ask the component that owns the grammar, which is the same shape core/css/css_style_declaration.c
   already uses for the NAMES (it asks CSS_BACKGROUND_SHORTHAND_LONGHANDS rather than listing them): a second
   table of these values somewhere else would be one fact with two sources, and the copy that drifts is always
   the one no serializer reads.
   IT ANSWERS FOR ALL EIGHT AND NOT FOR THE SEVEN, which is deliberate and is not the question
   `css_background_shorthand_validates_longhand` answers: THAT predicate is about who owns the VALUE GRAMMAR,
   and this is about a line in the spec. `background-color` has an `Initial:` line exactly as the others do,
   and the fact that lexbor also types it makes the registry the FIRST place a caller asks — not a reason for
   this component to deny owning §2.2's own text. Splitting one bit across two questions is how the two answers
   drift apart when a caller appears that wants the other one.
   NULL for a name §2.10 does not carry. NOT OWNED: the string is this component's own static text. */
const char *css_background_shorthand_initial(const char *longhand)
{
    int idx = bg_longhand_index(longhand);

    DCHECK(longhand != NULL, "a background longhand's initial value was asked for with no property name");
    return idx >= 0 ? BG_INITIAL[idx] : NULL;
}

char *css_background_shorthand_longhand_value(const char *longhand, const char *value)
{
    int idx = bg_longhand_index(longhand);
    size_t len, pos;
    const char *g;
    size_t gl;
    unsigned k = 0;
    CssFillLayerBuf b;

    DCHECK(value != NULL, "a `background` longhand declaration was validated with no value");
    DCHECK(css_background_shorthand_validates_longhand(longhand),
           "a longhand this component does not own the grammar of was routed through it — the predicate and "
           "this function are one list and have come apart, and the failure is silent in the direction that "
           "matters: `background-color`, which lexbor DOES type, would have its own parser's answer replaced");
    if (css_wide_keyword(value)) return css_fill_layer_strdup(value);
    len = strlen(value);
    css_fill_layer_buf_init(&b);
    /* Each of the seven is a `<X>#` — a comma-separated list of the SAME term the layer partition matches, so
       one grammar answers both spellings and the `background-repeat: repeat-x, no-repeat` a page writes
       directly is validated by the sentence that validates the one inside a `background`. */
    for (pos = 0; css_comma_list_next(value, len, &pos, &g, &gl);) {
        const char *w[BG_MAX_WORDS];
        size_t wl[BG_MAX_WORDS];
        int n = css_component_values(g, gl, w, wl, BG_MAX_WORDS);
        char *v = NULL;
        unsigned took = 0;

        if (n <= 0) { free(b.s); return NULL; }
        switch (idx) {
        case BG_IMAGE:      took = css_fill_layer_match_image(w, wl, (unsigned)n, &v); break;
        case BG_SIZE:       took = css_fill_layer_match_size(w, wl, (unsigned)n, &v); break;
        case BG_REPEAT:     took = css_fill_layer_match_repeat(w, wl, (unsigned)n, &v); break;
        case BG_ATTACHMENT: took = bg_match_attachment(w, wl, (unsigned)n, &v); break;
        default:
            DCHECK(idx == BG_ORIGIN || idx == BG_CLIP,
                   "a `background` longhand index reached the longhand grammar with no arm — the switch and "
                   "the slot constants are one list and have come apart");
            took = bg_match_visual_box(w, wl, (unsigned)n, &v);
            break;
        }
        /* THE TERM MUST CONSUME THE WHOLE GROUP. A longhand's list item is exactly one value of its type, so a
           trailing component is not a second item — it is an invalid declaration, and `background-repeat:
           repeat scroll` has to be dropped rather than read as `repeat`. */
        if (took == 0 || took != (unsigned)n) {
            free(v);
            free(b.s);
            return NULL;
        }
        if (k > 0) css_fill_layer_buf_addz(&b, ", ");
        css_fill_layer_buf_addz(&b, v);
        free(v);
        k++;
    }
    if (k == 0) { free(b.s); return NULL; }
    return b.s;
}

/* ---- CSSOM §6.7.2's REVERSE DIRECTION -------------------------------------------------------------------- */

char *css_background_shorthand_value(const char *const *values)
{
    unsigned layers = 0, i, k;
    CssFillLayerBuf b;

    DCHECK(values != NULL, "a `background` serialization was asked with no value list");
    for (i = 0; i < CSS_BACKGROUND_SHORTHAND_N; i++)
        DCHECK(values[i] != NULL,
               "a `background` serialization was asked with a longhand the block does not declare. §6.6's own "
               "loop establishes that every longhand of a shorthand is present BEFORE it asks for the "
               "shorthand's value, so a NULL here is a caller that skipped that step and the answer would be "
               "a layer built out of one property's list and another's absence");
    for (i = 0; i < CSS_BACKGROUND_SHORTHAND_N; i++)
        DCHECK(!css_wide_keyword(values[i]),
               "a `background` serialization was handed a longhand carrying a CSS-wide keyword. A keyword is a "
               "value of the WHOLE shorthand, so whether the list can be written as one is a question about "
               "EVERY shorthand and is answered once, in css_shorthand.c's own step, before this kind is "
               "dispatched to — a second answer here would be a second rule for the mixture");
    /* §2.10 states ONE layer count for the whole declaration, so a block whose seven list-valued longhands
       disagree about it is one no `background` declaration could have produced — §6.7.2's "the shorthand
       cannot exactly represent the values of all the properties in list". */
    for (i = 0; i < BG_COLOR; i++) {
        unsigned count = 0;
        char *first = css_fill_layer_group_at(values[i], 0, &count);

        free(first);
        if (i == 0) layers = count;
        else if (count != layers) return NULL;
    }
    if (layers == 0) return NULL;
    css_fill_layer_buf_init(&b);
    for (k = 0; k < layers; k++) {
        char *t[CSS_BACKGROUND_SHORTHAND_N];
        bool wrote = false, need_size, boxes_initial;

        for (i = 0; i < BG_COLOR; i++) t[i] = css_fill_layer_group_at(values[i], k, NULL);
        /* The colour rides the FINAL layer, which is the half of §2.10 that is not a list. */
        t[BG_COLOR] = css_fill_layer_strdup(k + 1 == layers ? values[BG_COLOR] : BG_INITIAL[BG_COLOR]);
        for (i = 0; i < CSS_BACKGROUND_SHORTHAND_N; i++)
            CHECK(t[i] != NULL, "cssom: a `background` layer lost a longhand value the layer count said was "
                                "there — the two readings of one list disagree");
        if (k > 0) css_fill_layer_buf_addz(&b, ", ");
        /* §6.7.2's two syntactic rules, in order: the `||`'s terms in the property's own canonical order, and
           every term that can be omitted without changing the meaning omitted — which for a `||` over
           properties with initial values is exactly the terms holding theirs. */
        if (strcmp(t[BG_IMAGE], BG_INITIAL[BG_IMAGE]) != 0) {
            css_fill_layer_buf_addz(&b, t[BG_IMAGE]);
            wrote = true;
        }
        /* A NON-INITIAL SIZE FORCES ITS POSITION TO BE WRITTEN even when the position is initial, because
           `<bg-size>` has no spelling of its own in the shorthand: §2.10 puts it behind `<bg-position> [ /
           <bg-size> ]?`, so `background-size: cover` with an initial position can only be written
           `0% 0% / cover`. Omitting the position there would produce a `/ cover` that matches no arm. */
        need_size = strcmp(t[BG_SIZE], BG_INITIAL[BG_SIZE]) != 0;
        if (need_size || strcmp(t[BG_POSITION], BG_INITIAL[BG_POSITION]) != 0) {
            if (wrote) css_fill_layer_buf_addz(&b, " ");
            css_fill_layer_buf_addz(&b, t[BG_POSITION]);
            wrote = true;
            if (need_size) {
                css_fill_layer_buf_addz(&b, " / ");
                css_fill_layer_buf_addz(&b, t[BG_SIZE]);
            }
        }
        if (strcmp(t[BG_REPEAT], BG_INITIAL[BG_REPEAT]) != 0) {
            if (wrote) css_fill_layer_buf_addz(&b, " ");
            css_fill_layer_buf_addz(&b, t[BG_REPEAT]);
            wrote = true;
        }
        if (strcmp(t[BG_ATTACHMENT], BG_INITIAL[BG_ATTACHMENT]) != 0) {
            if (wrote) css_fill_layer_buf_addz(&b, " ");
            css_fill_layer_buf_addz(&b, t[BG_ATTACHMENT]);
            wrote = true;
        }
        boxes_initial = strcmp(t[BG_ORIGIN], BG_INITIAL[BG_ORIGIN]) == 0 &&
                        strcmp(t[BG_CLIP], BG_INITIAL[BG_CLIP]) == 0;
        if (!boxes_initial) {
            if (wrote) css_fill_layer_buf_addz(&b, " ");
            css_fill_layer_buf_addz(&b, t[BG_ORIGIN]);
            if (strcmp(t[BG_ORIGIN], t[BG_CLIP]) != 0) {
                css_fill_layer_buf_addz(&b, " ");
                css_fill_layer_buf_addz(&b, t[BG_CLIP]);
            }
            wrote = true;
        }
        if (k + 1 == layers && strcmp(t[BG_COLOR], BG_INITIAL[BG_COLOR]) != 0) {
            if (wrote) css_fill_layer_buf_addz(&b, " ");
            css_fill_layer_buf_addz(&b, t[BG_COLOR]);
            wrote = true;
        }
        /* `<bg-layer>` is a `||`, and a `||` requires at least one of its terms — so an all-initial layer has
           no empty spelling and is written as the `background-image` initial, which is the term that expands
           back to exactly this layer. */
        if (!wrote) css_fill_layer_buf_addz(&b, BG_INITIAL[BG_IMAGE]);
        for (i = 0; i < CSS_BACKGROUND_SHORTHAND_N; i++) free(t[i]);
    }
    return b.s;
}
