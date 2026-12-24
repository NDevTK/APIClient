/* MEDIA QUERIES LEVEL 4 — the grammar of §3 "Syntax", the features of §4 "Viewport/Page Dimensions Media
   Features" through §7 "Interaction Media Features". See media_query.h for why the evaluation is a plain bool,
   why the logic is three-valued, and why nothing here throws.
   A CITATION HERE NAMES ITS LEVEL OR IT NAMES TWO DIFFERENT SECTIONS. Level 5 DEFINES features Level 4 has no
   counterpart for — its §9 "Scripting Media Features" and §12 "User Preference Media Features" — and it also
   RENUMBERS two rows this table holds: `overflow-block` and `overflow-inline` are Level 4's §5.5 and §5.6 and
   Level 5's §4.5 and §4.6. An unlevelled number is not a shorter citation, it is a citation of whichever of
   the two documents the reader happens to open. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/css/css_code_point.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_dimension.h"
#include "core/css/css_length.h"
#include "core/css/font_metrics.h"
#include "core/css/font_size_functions.h"
#include "core/css/media_query.h"
#include "core/dom/document.h"
#include "core/frame/display.h"
#include "core/frame/viewport.h"
#include "core/frame/window_proxy.h"
#include "solver/compose.h"
#include "solver/concolic.h"
#include "core/idl_lang_types.h"
#include "solver/decide.h"
#include "solver/flow.h"   /* the cascade input generation a memo is valid under */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* ---- three-valued logic — MQ4 §3.1 -------------------------------------------------------------------------
   Kleene's, which is what the spec's own table is. `unknown` is a real third answer and not a stand-in for
   false: `(bogus: 1) or (min-width: 1px)` is TRUE and `(bogus: 1) and (min-width: 1px)` is FALSE, and a leaf
   that collapsed to false would get the first of those wrong. */
enum { MQ_FALSE = 0, MQ_TRUE = 1, MQ_UNKNOWN = 2 };

static int mq_not(int a) { return a == MQ_UNKNOWN ? MQ_UNKNOWN : (a == MQ_TRUE ? MQ_FALSE : MQ_TRUE); }
static int mq_and(int a, int b)
{
    if (a == MQ_FALSE || b == MQ_FALSE) return MQ_FALSE;
    return (a == MQ_UNKNOWN || b == MQ_UNKNOWN) ? MQ_UNKNOWN : MQ_TRUE;
}
static int mq_or(int a, int b)
{
    if (a == MQ_TRUE || b == MQ_TRUE) return MQ_TRUE;
    return (a == MQ_UNKNOWN || b == MQ_UNKNOWN) ? MQ_UNKNOWN : MQ_FALSE;
}

/* ---- the AST ------------------------------------------------------------------------------------------------ */

/* `<mf-comparison>` — MQ4 §3. MQ_CMP_NONE is "no bound on this side". */
enum { MQ_CMP_NONE = 0, MQ_CMP_LT, MQ_CMP_LE, MQ_CMP_GT, MQ_CMP_GE, MQ_CMP_EQ };

/* `<mf-value> = <number> | <dimension> | <ident> | <ratio>` (§4). A ratio's second term defaults to 1, which is
   what makes a bare `<number>` acceptable wherever a ratio is wanted. */
typedef enum { MV_ABSENT = 0, MV_NUMBER, MV_DIMENSION, MV_RATIO, MV_IDENT } MqValueKind;
typedef struct {
    MqValueKind kind;
    double      a, b;                 /* the number, or a ratio's two terms */
    const char *unit;                 /* MV_DIMENSION: lowercased; owned by the set's strings */
    const char *ident;                /* MV_IDENT: lowercased; owned by the set's strings */
} MqValue;

/* A `<media-feature>`, NORMALISED to the general range form `lo <lo_cmp> name <hi_cmp> hi`, with `eq` for the
   `<mf-plain>` colon form and `boolean` for `<mf-boolean>`. `min-`/`max-` are the same thing spelled two ways —
   §4 says `(min-width: 600px)` IS `(width >= 600px)` — so they normalise into a bound here and `prefix` is kept
   only so the serialization answers what the page wrote. */
typedef struct {
    const char *name;                 /* lowercased, prefix stripped; owned by the set's strings */
    uint8_t prefix;                   /* 0 none, 1 min-, 2 max- */
    bool    boolean;                  /* `<mf-boolean>` */
    bool    unknown;                  /* `<general-enclosed>`: parsed, not understood, evaluates to unknown */
    const char *raw;                  /* a general-enclosed's own text, which is what it serializes as */
    MqValue eq;                       /* `<mf-plain>` / `name = value` */
    uint8_t lo_cmp, hi_cmp;
    MqValue lo, hi;
} MqFeature;

typedef enum { MQC_FEATURE = 0, MQC_NOT, MQC_AND, MQC_OR } MqCondOp;
typedef struct MqCond MqCond;
struct MqCond {
    MqCondOp   op;
    MqFeature  feat;                  /* MQC_FEATURE */
    MqCond   **kids;                  /* MQC_NOT (one), MQC_AND / MQC_OR (two or more) */
    int        nkids;
    bool       parenthesized;         /* `( <media-condition> )` — kept so the serialization round-trips */
};

typedef struct {
    uint8_t  qualifier;               /* 0 none, 1 `not`, 2 `only` */
    const char *type;                 /* NULL when the query is a bare `<media-condition>` */
    MqCond  *cond;                    /* NULL when the query is a bare `<media-type>` */
    bool     invalid;                 /* §3.1: replaced by `not all` */
} MqQuery;

/* `strs` owns every string the queries point at: identifiers and `<general-enclosed>` spans are copied out of
   the source at their full length while parsing, and live until the set is freed. */
struct MediaQuerySet {
    MqQuery *q;
    int      n;
    char   **strs;
    size_t   nstrs, capstrs;
};

/* A copy of `len` bytes at `p`, ASCII-lowercased when `lower`, owned by `set`. */
static const char *mq_keep(MediaQuerySet *set, const char *p, size_t len, bool lower)
{
    char *s;
    size_t i;

    if (set->nstrs == set->capstrs) {
        char **grown;

        set->capstrs = set->capstrs ? 2 * set->capstrs : 16;
        grown = lexbor_realloc(set->strs, set->capstrs * sizeof *grown);
        CHECK(grown != NULL, "media queries: OOM keeping a media query's text");
        set->strs = grown;
    }
    s = lexbor_malloc(len + 1);
    CHECK(s != NULL, "media queries: OOM keeping a media query's text");
    for (i = 0; i < len; i++) s[i] = lower && p[i] >= 'A' && p[i] <= 'Z' ? (char)(p[i] - 'A' + 'a') : p[i];
    s[len] = '\0';
    set->strs[set->nstrs++] = s;
    return s;
}

/* Frees `c` and every condition under it. The order is immaterial, so the tree is drained through a worklist
   and its nesting costs no C stack. */
static void cond_free(MqCond *c)
{
    MqCond **work = NULL, **grown;
    size_t n = 0, cap = 0;
    int i;

    if (!c) return;
    for (;;) {
        if (n + (size_t)c->nkids > cap) {
            cap = 2 * (n + (size_t)c->nkids) + 8;
            grown = realloc(work, cap * sizeof *work);
            CHECK(grown != NULL, "media queries: OOM freeing a media condition");
            work = grown;
        }
        for (i = 0; i < c->nkids; i++) work[n++] = c->kids[i];
        free(c->kids);
        free(c);
        if (n == 0) break;
        c = work[--n];
    }
    free(work);
}

/* A depth-first walk over a condition tree on a heap stack, so the author's nesting costs no C stack. `next`
   is the next child to visit and `acc` the running fold over the children visited. */
typedef struct {
    const MqCond *c;
    int           next;
    unsigned      acc;
} MqWalkFrame;

typedef struct {
    MqWalkFrame *v;
    size_t       n, cap;
} MqWalk;

static void mq_walk_push(MqWalk *w, const MqCond *c)
{
    DCHECK(c->op == MQC_FEATURE ? c->nkids == 0 : (c->op == MQC_NOT ? c->nkids == 1 : c->nkids >= 2),
           "a media condition's operand count does not fit its operator: the parser builds `not` over one, "
           "`and`/`or` over two or more, and a feature over none");
    if (w->n == w->cap) {
        MqWalkFrame *grown;

        w->cap = w->cap ? 2 * w->cap : 16;
        grown = lexbor_realloc(w->v, w->cap * sizeof *grown);
        CHECK(grown != NULL, "media queries: OOM walking a media condition");
        w->v = grown;
    }
    w->v[w->n].c = c;
    w->v[w->n].next = 0;
    w->v[w->n].acc = 0;
    w->n++;
}

/* `root` folded bottom up: `leaf` answers a feature, and `join` folds child `i`'s answer into its parent's
   running `acc`, which is 0 before the first child. */
static unsigned cond_fold(const MqCond *root, unsigned (*leaf)(const MqCond *, const void *),
                          unsigned (*join)(const MqCond *, int, unsigned, unsigned), const void *ctx)
{
    MqWalk w = { NULL, 0, 0 };
    MqWalkFrame *f;
    unsigned v;

    mq_walk_push(&w, root);
    for (;;) {
        f = &w.v[w.n - 1];
        if (f->next < f->c->nkids) {
            mq_walk_push(&w, f->c->kids[f->next++]);
            continue;
        }
        v = f->c->op == MQC_FEATURE ? leaf(f->c, ctx) : f->acc;
        if (--w.n == 0) break;
        f = &w.v[w.n - 1];
        f->acc = join(f->c, f->next - 1, f->acc, v);
    }
    free(w.v);
    return v;
}

void media_query_free(MediaQuerySet *set)
{
    int i;

    if (!set) return;
    for (i = 0; i < set->n; i++) cond_free(set->q[i].cond);
    for (size_t k = 0; k < set->nstrs; k++) lexbor_free(set->strs[k]);
    lexbor_free(set->strs);
    free(set->q);
    free(set);
}

/* ---- the media features — MQ4 §4 ----------------------------------------------------------------------------
 *
 * THE UA's ANSWERS, IN ONE TABLE. Every one of them is a question the spec asks the user agent and that a
 * headless run can still answer: §Headless's missing piece is a physical device, and "does this output device
 * support hover" has a defined answer for a UA that is not driving one. What is NOT modelled here is anything
 * this engine genuinely does not have — there is no such feature in Level 4, which is why the table has no
 * holes and an unknown NAME is the page's, not ours.
 *
 * A DISCRETE FEATURE DECLARES ITS LEGAL VALUES, and that is load-bearing rather than tidy: MQ4 §3.2 makes a
 * KNOWN feature with an unacceptable value send its whole `<media-query>` to `not all`, while an UNKNOWN
 * feature is `<general-enclosed>` and merely unknown. Those two produce different answers under `or`, so
 * the table is what tells them apart.
 * THIS PARAGRAPH USED TO CLAIM THE SECOND HALF OF THAT AS THIS FILE’S BEHAVIOUR — "`(orientation: sideways)`
 * is `not all`" — AND IT IS NOT. A value this table rejects fails `parse_feature_body`, which reports one
 * `false` for every refusal, so `parse_in_parens` cannot tell it from an unknown NAME and hands it to
 * `<general-enclosed>`: the answer is unknown AT THE LEAF, not `not all`. The table still tells the two
 * apart — that much was always true, and is what `value_ok` is for — but nothing downstream carries the
 * distinction yet. It is recorded with its three clauses at `parse_in_parens`, and is the reason a wrong
 * value in this table is not cosmetic. */
typedef enum { MFK_LENGTH, MFK_RATIO, MFK_RESOLUTION, MFK_INTEGER, MFK_DISCRETE } MfKind;
typedef struct {
    const char *name;
    MfKind      kind;
    const char *ua;        /* MFK_DISCRETE: the value this user agent reports */
    const char *legal;     /* MFK_DISCRETE: every value the IDL/grammar allows, space separated */
    uint8_t     bool_ctx;  /* MFK_DISCRETE: §2.4.2's boolean-context answer (false only for `none`/`0` kinds) */
} MfDef;

static const MfDef MQ_FEATURES[] = {
    /* §4.1-4.4 — the viewport's own dimensions — and APPENDIX A "Deprecated Media Features"'s device-* twins,
       which report the OUTPUT DEVICE rather than the viewport and are kept because pages still ship them. */
    { "width",                MFK_LENGTH },
    { "height",               MFK_LENGTH },
    { "aspect-ratio",         MFK_RATIO },
    { "device-width",         MFK_LENGTH },
    { "device-height",        MFK_LENGTH },
    { "device-aspect-ratio",  MFK_RATIO },
    { "orientation",          MFK_DISCRETE, NULL, "portrait landscape", 1 },   /* computed — see mf_discrete_ua */
    /* §5 "Display Quality Media Features" and §6 "Color Media Features" — the display. Two of these rows are
       LEVEL 5's alone: `dynamic-range` is its §6.5 and `video-dynamic-range` its §8.2 "Video Prefixed
       Features", and Level 4 defines neither. */
    { "resolution",           MFK_RESOLUTION },
    { "scan",                 MFK_DISCRETE, "progressive", "interlace progressive", 1 },
    { "grid",                 MFK_INTEGER },
    { "update",               MFK_DISCRETE, "fast", "none slow fast", 1 },
    /* `optional-paged` STOOD HERE AS A FOURTH VALUE AND IS ONE IN NEITHER LEVEL. MQ4’s own "Changes"
       section is the evidence in one sentence — "Dropped the optional-paged value of overflow-block due
       to a lack of current UAs having the behavior that it described" — and MQ4 and MQ5 both give
       `Value: none | scroll | paged`. The list is not decoration: `value_ok` reads it, so this row is
       what decided whether `(overflow-block: optional-paged)` named a feature at all. */
    { "overflow-block",       MFK_DISCRETE, "scroll", "none scroll paged", 1 },
    { "overflow-inline",      MFK_DISCRETE, "scroll", "none scroll", 1 },
    { "color",                MFK_INTEGER },
    { "color-index",          MFK_INTEGER },
    { "monochrome",           MFK_INTEGER },
    { "color-gamut",          MFK_DISCRETE, "srgb", "srgb p3 rec2020", 1 },
    { "dynamic-range",        MFK_DISCRETE, "standard", "standard high", 1 },
    { "video-dynamic-range",  MFK_DISCRETE, "standard", "standard high", 1 },
    /* §7 "Interaction Media Features" — the input mechanisms. A headless agent is not a touch device and has
       no pointer that hovers less precisely than a mouse, which is what `fine` and `hover` say. */
    { "pointer",              MFK_DISCRETE, "fine", "none coarse fine", 1 },
    { "any-pointer",          MFK_DISCRETE, "fine", "none coarse fine", 1 },
    { "hover",                MFK_DISCRETE, "hover", "none hover", 1 },
    { "any-hover",            MFK_DISCRETE, "hover", "none hover", 1 },
    /* LEVEL 5's USER PREFERENCES. Each has a `no-preference`/`none` default that is exactly what a UA with no
       user to have expressed one reports, so these are the spec's own answers rather than choices. */
    { "prefers-color-scheme",          MFK_DISCRETE, "light", "light dark", 1 },
    { "prefers-reduced-motion",        MFK_DISCRETE, "no-preference", "no-preference reduce", 0 },
    { "prefers-reduced-transparency",  MFK_DISCRETE, "no-preference", "no-preference reduce", 0 },
    { "prefers-reduced-data",          MFK_DISCRETE, "no-preference", "no-preference reduce", 0 },
    { "prefers-contrast",              MFK_DISCRETE, "no-preference", "no-preference more less custom", 0 },
    { "forced-colors",                 MFK_DISCRETE, "none", "none active", 0 },
    { "inverted-colors",               MFK_DISCRETE, "none", "none inverted", 0 },
    /* LEVEL 5 §9.1 "Scripting Support: the scripting feature" — Level 4 defines no such feature at all. This
       engine RUNS the page's scripts, in the document's own realm, which is the whole of what `enabled`
       asserts. */
    { "scripting",                     MFK_DISCRETE, "enabled", "none initial-only enabled", 1 },
    /* Viewport segments (Level 5) — a device with one continuous screen has one of each. */
    { "horizontal-viewport-segments",  MFK_INTEGER },
    { "vertical-viewport-segments",    MFK_INTEGER },
};
#define MQ_NFEATURES ((int)(sizeof(MQ_FEATURES) / sizeof(MQ_FEATURES[0])))

/* CSS Conditional 5 §6.1 "Size Container Features": "The syntax of a <size-feature> is the same as for a media
   feature", over §6.1.1 through §6.1.6's six. `orientation` is "portrait" when the height is greater than or
   equal to the width, as §4.4 computes it for the viewport. A name in both tables has one kind in both. */
static const MfDef CQ_FEATURES[] = {
    { "width",        MFK_LENGTH },
    { "height",       MFK_LENGTH },
    { "inline-size",  MFK_LENGTH },
    { "block-size",   MFK_LENGTH },
    { "aspect-ratio", MFK_RATIO },
    { "orientation",  MFK_DISCRETE, NULL, "portrait landscape", 1 },
};
#define CQ_NFEATURES ((int)(sizeof(CQ_FEATURES) / sizeof(CQ_FEATURES[0])))

static const MfDef *mf_lookup_in(const MfDef *table, int n, const char *name)
{
    int i;

    for (i = 0; i < n; i++)
        if (!strcmp(table[i].name, name)) return &table[i];
    return NULL;
}

/* A parsed feature's row: the parse admitted it from one of the two tables, and a name both carry has one kind. */
static const MfDef *mf_lookup(const char *name)
{
    const MfDef *d = mf_lookup_in(MQ_FEATURES, MQ_NFEATURES, name);

    return d != NULL ? d : mf_lookup_in(CQ_FEATURES, CQ_NFEATURES, name);
}

static bool mf_legal_value(const MfDef *d, const char *ident)
{
    const char *p = d->legal;
    size_t n = strlen(ident);

    DCHECK(d->kind == MFK_DISCRETE, "a range media feature was asked whether an IDENT is one of its values");
    while (*p) {
        const char *sp = strchr(p, ' ');
        size_t len = sp ? (size_t)(sp - p) : strlen(p);

        if (len == n && !memcmp(p, ident, n)) return true;
        if (!sp) break;
        p = sp + 1;
    }
    return false;
}

/* ---- the environment ---------------------------------------------------------------------------------------- */

typedef struct {
    double width, height;      /* the viewport, in CSS pixels */
    double dev_width, dev_height;
    double dppx;
    double font_size;          /* css-values-4 §6.1.1's "initial values of the font ... properties" */
    double ascent;             /* CSS 2.1 §10.8.1's `A` at that size, of the initial family's first face */
    FontFallbackList faces;    /* the initial `font-family`'s faces (core/fonts/font_matching.h) */
    double line_height;        /* §6.1.1's `lh` base — the same clause's "line-height" half, `normal` resolved */
    int    color_bits;
    /* A container query's: `width`/`height` above are the query container's content box, these its inline and
       block sizes, and every length resolves through `length` on the container's computed values (CSS
       Conditional 5 §6.1). NULL `length` for a media query. */
    double inline_size, block_size;
    bool (*length)(void *ctx, double n, const char *unit, double *px);
    void  *length_ctx;
} MqEnv;

/* THE ENVIRONMENT AS `double`s — THE EXAMPLE — AND THAT IS WHERE THE TWO PATHS AGREE. viewport.c answers the
   modelled viewport as a number and mints the concolic at the JS boundary (`viewport_env_value`); screen.c does
   the same for the output device. This file evaluates the real predicate against those numbers, and
   media_query_list.c wraps the RESULT. So one fact is opaque for control flow through
   `matchMedia('(max-width: 768px)').matches` and through `innerWidth < 768` alike, and neither path ever puts a
   concolic in front of a C `if`. A value read here that was already concolic would be the seam on the wrong
   side of the boundary — see media_query.h for why the mint belongs to the reader and not to the language. */
static void mq_env(JSContext *ctx, MqEnv *e)
{
    e->width = viewport_width(ctx);
    e->height = viewport_height(ctx);
    e->dppx = viewport_device_pixel_ratio(ctx);
    /* Media Queries 5 Appendix A (Deprecated Media Features)'s `device-width` is, "for continuous media, the
       width of the Web-exposed screen area", which CSSOM View §2.3 (Web-exposed screen information) measures
       in CSS pixels: the display's screen area as it stands, with no division by the ratio. */
    e->dev_width = display_screen().width;
    e->dev_height = display_screen().height;
    /* css-values-4 §6.1.1 (Font-relative Lengths: the em, rem, ex, rex, cap, rcap, ch, rch, ic, ric, lh, rlh
       units): "when used OUTSIDE THE CONTEXT OF AN ELEMENT (such as in media queries), the font-relative
       lengths units refer to the metrics corresponding to the INITIAL VALUES of the font and line-height
       properties." So a media query's `em` is the initial `font-size` — css-fonts-4 §2.5's `medium` — and this
       file held its own literal 16 for it, which is the same fact answered from two places exactly as the
       1920/1080 two lines up was. core/css/font_size_functions.h picks the number; what is read here is its
       EXAMPLE, for the reason stated above this function: the comparison below is a C `if`. */
    e->font_size = css_default_font_size(ctx).px;
    /* §6.1.1's `cap` falls back to "the font's ascent", and the clause quoted above sends the face to the
       initial values too, since `font-family` is one of "the font ... properties": the initial family's first
       available font. Its EXAMPLE is read here for the reason stated above this function, exactly as the font size's is: the
       comparison below is a C `if`, and core/css/font_metrics.c is where the fact behind the number is minted
       for the readers that cross to a page. */
    css_initial_font_fallback_list(&e->faces);
    e->ascent = font_metrics_ascent_px(ctx, font_matching_first_available(&e->faces), css_px(e->font_size)).px;
    /* §6.1.1's clause quoted above names TWO initial values, not one — "the initial values of the font AND
       LINE-HEIGHT properties" — and the second is what `lh` is a multiple of. css-inline-3 §5.1 "Line Spacing:
       the line-height property" gives `Initial: normal`, and §6.1.1 states the conversion for exactly that
       keyword: `lh` is "equal to the computed value of the line-height property of the element on which it is
       used, CONVERTING NORMAL TO AN ABSOLUTE LENGTH BY USING ONLY THE METRICS OF THE FIRST AVAILABLE FONT".
       That is one number core/css/font_metrics.h already owns under CSS 2.1 §10.8.1's name for it, `AD`, and
       it is READ here rather than re-derived for the reason the two lines above are: the ratio would then be
       one fact in two places, and a page could read two different answers for `line-height: normal` through
       `getComputedStyle` and through `1lh`. */
    e->line_height = font_metrics_normal_line_height_px(ctx, font_matching_first_available(&e->faces),
                                                        css_px(e->font_size)).px;
    /* A child navigable's viewport is its container's content box, which can have no width or no height and has
       neither while the container has no box (core/frame/viewport.h). */
    DCHECK(e->width >= 0.0 && e->width * 0.0 == 0.0 && e->height >= 0.0 && e->height * 0.0 == 0.0,
           "a viewport's width or height is negative or no finite number of CSS pixels, and every css-values-4 "
           "§6.1.2 viewport-percentage length is a fraction of it");
    /* Media Queries 5 §6.1 (Color Depth: the color feature) is the bits per colour component of the output
       device, whose depth the display states. */
    e->color_bits = display_screen_depth() / 3;
    /* No media feature is a logical size, and a media query's lengths resolve through the table below. */
    e->inline_size = e->block_size = NAN;
    e->length = NULL;
    e->length_ctx = NULL;
}

/* The UA's value for a discrete feature, which for `orientation` is COMPUTED from the viewport rather than
   chosen — §4.4 defines it as portrait when height >= width. A table entry with a NULL `ua` is one of those. */
static const char *mf_discrete_ua(const MfDef *d, const MqEnv *e)
{
    if (d->ua) return d->ua;
    DCHECK(!strcmp(d->name, "orientation"),
           "a discrete media feature declared no user-agent value and is not one this file computes");
    return e->height >= e->width ? "portrait" : "landscape";
}

/* ---- the tokenizer ------------------------------------------------------------------------------------------
   CSS Syntax §4's tokens, narrowed to what §3's grammar can contain. It is a scanner over the source rather
   than a token array because the grammar is LL(2) at worst and a `<general-enclosed>` needs the raw span. */
enum { TK_EOF = 0, TK_IDENT, TK_NUM, TK_DIM, TK_COLON, TK_COMMA, TK_LPAREN, TK_RPAREN,
       TK_LT, TK_LE, TK_GT, TK_GE, TK_EQ, TK_SLASH, TK_JUNK };

typedef struct {
    const char *s;      /* the whole source, so a span can be taken */
    const char *end;    /* one past its last byte — CSS Syntax §4.2 is asked of a CODE POINT, and reading one
                           out of UTF-8 needs an extent; this text is NUL-terminated, so it is computed once
                           at init rather than re-measured per token */
    const char *p;      /* the cursor, at the START of `kind` */
    const char *next;   /* just past `kind` */
    int         kind;
    double      num;
    const char *ident;                 /* TK_IDENT: lowercased; TK_DIM: the unit, lowercased; "" otherwise */
    MediaQuerySet *owner;              /* the set whose strings `ident` and every kept span live in */
    const MfDef *features;             /* the feature table names are admitted from */
    int          nfeatures;
} MqLex;

static bool mq_is_space(char c) { return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f'; }
static bool mq_is_digit(char c) { return c >= '0' && c <= '9'; }

/* WHAT MAY OPEN A `<media-feature>` NAME OR A `<dimension>` UNIT — CSS Syntax §4.2's ident-start code point,
 * plus §4.3.9 "Check if three code points would start an ident sequence"'s leading hyphen, which the caller's
 * own `-5` guard is the rest of.
 *
 * IT ASKS ABOUT A CODE POINT AND NOT A BYTE, AND THAT IS THE WHOLE OF THE CHANGE HERE. What stood in its place
 * ended in `(unsigned char)c >= 0x80`, which is not CSS Syntax §4.2 "Definitions"'s set: that section
 * enumerates the non-ASCII ident code points and leaves U+00D7, U+00F7, U+037E, U+FFFE and U+FFFF outside it,
 * while every byte of each of their
 * UTF-8 encodings is >= 0x80. One question asked in one wrong way at three sites — core/css/css_code_point.h
 * is the one answer all three now route to. */
static bool mq_is_name_start(uint32_t cp) { return cp == '-' || css_cp_is_ident_start(cp); }
/* No hyphen arm here, and that asymmetry is CSS Syntax §4.2 "Definitions"'s: its ident code point is "An
   ident-start code point, a digit, or U+002D HYPHEN-MINUS (-)", which already contains the hyphen, so only
   the START of a name needs one added. */
static bool mq_is_name(uint32_t cp) { return css_cp_is_ident(cp); }
static char mq_lower(char c) { return (c >= 'A' && c <= 'Z') ? (char)(c - 'A' + 'a') : c; }

/* THE BYTES of the ident sequence at `p`, which is what the two scans below copy. A LENGTH rather than a walk
   that copies as it goes, because the copy is over BYTES — `mq_lower` touches only ASCII, so a multi-byte code
   point is carried through it unchanged — and only the END of the sequence is a §4.2 question. */
static size_t mq_ident_len(const MqLex *L, const char *p)
{
    size_t k = 0, n;

    while (mq_is_name(css_cp_at(p + k, L->end, &n))) k += n;
    return k;
}

static void mq_scan(MqLex *L)
{
    const char *p = L->next;

    while (mq_is_space(*p)) p++;
    L->p = p;
    L->ident = "";
    L->num = 0;
    if (!*p) { L->kind = TK_EOF; L->next = p; return; }
    if (mq_is_name_start(css_cp_at(p, L->end, NULL)) && !(*p == '-' && mq_is_digit(p[1]))) {
        size_t got = mq_ident_len(L, p);

        L->ident = mq_keep(L->owner, p, got, true);
        L->kind = TK_IDENT;
        L->next = p + got;
        return;
    }
    if (mq_is_digit(*p) || ((*p == '-' || *p == '+' || *p == '.') && (mq_is_digit(p[1]) ||
                            (p[1] == '.' && mq_is_digit(p[2]))))) {
        char *end = NULL;
        L->num = strtod(p, &end);
        p = end;
        if (mq_is_name_start(css_cp_at(p, L->end, NULL))) {   /* a `<dimension>`: the unit rides the number */
            size_t got = mq_ident_len(L, p);

            L->ident = mq_keep(L->owner, p, got, true);
            L->kind = TK_DIM;
            L->next = p + got;
        } else {
            L->kind = TK_NUM;
            L->next = p;
        }
        return;
    }
    L->next = p + 1;
    switch (*p) {
    case ':': L->kind = TK_COLON; return;
    case ',': L->kind = TK_COMMA; return;
    case '(': L->kind = TK_LPAREN; return;
    case ')': L->kind = TK_RPAREN; return;
    case '/': L->kind = TK_SLASH; return;
    case '=': L->kind = TK_EQ; return;
    case '<': if (p[1] == '=') { L->next = p + 2; L->kind = TK_LE; } else L->kind = TK_LT; return;
    case '>': if (p[1] == '=') { L->next = p + 2; L->kind = TK_GE; } else L->kind = TK_GT; return;
    default:  L->kind = TK_JUNK; return;
    }
}

static void mq_lex_init(MqLex *L, const char *s, MediaQuerySet *owner)
{
    L->owner = owner;
    L->features = MQ_FEATURES;
    L->nfeatures = MQ_NFEATURES;
    L->s = s;
    L->end = s + strlen(s);
    L->next = s;
    mq_scan(L);
}

static bool tk_is_ident(const MqLex *L, const char *w) { return L->kind == TK_IDENT && !strcmp(L->ident, w); }

/* ---- the parser ---------------------------------------------------------------------------------------------
   §3's grammar, recursive descent. A production that fails returns false and the QUERY becomes `not all`; there
   is no error to report and no partial tree to keep, which is why every failure path frees what it built. */

static MqCond *cond_new(MqCondOp op)
{
    MqCond *c = lexbor_calloc(1, sizeof *c);

    CHECK(c != NULL, "media queries: OOM building a media condition");
    c->op = op;
    return c;
}

static void cond_add(MqCond *c, MqCond *kid)
{
    MqCond **k = lexbor_realloc(c->kids, (size_t)(c->nkids + 1) * sizeof *k);

    CHECK(k != NULL, "media queries: OOM extending a media condition");
    c->kids = k;
    c->kids[c->nkids++] = kid;
}

static bool parse_condition(MqLex *L, bool allow_or, MqCond **out);

/* `<mf-value> = <number> | <dimension> | <ident> | <ratio>`. A `<ratio>` is `<number> [ / <number> ]?`, so a
   bare number that is followed by a slash becomes one here rather than in the caller. */
static bool parse_value(MqLex *L, MqValue *v)
{
    memset(v, 0, sizeof *v);
    if (L->kind == TK_IDENT) {
        v->ident = L->ident;
        v->kind = MV_IDENT;
        mq_scan(L);
        return true;
    }
    if (L->kind == TK_DIM) {
        v->kind = MV_DIMENSION;
        v->a = L->num;
        v->unit = L->ident;
        mq_scan(L);
        return true;
    }
    if (L->kind == TK_NUM) {
        v->kind = MV_NUMBER;
        v->a = L->num;
        v->b = 1;
        mq_scan(L);
        if (L->kind == TK_SLASH) {
            mq_scan(L);
            if (L->kind != TK_NUM) return false;
            v->kind = MV_RATIO;
            v->b = L->num;
            mq_scan(L);
        }
        return true;
    }
    return false;
}

static int parse_cmp(MqLex *L)
{
    switch (L->kind) {
    case TK_LT: mq_scan(L); return MQ_CMP_LT;
    case TK_LE: mq_scan(L); return MQ_CMP_LE;
    case TK_GT: mq_scan(L); return MQ_CMP_GT;
    case TK_GE: mq_scan(L); return MQ_CMP_GE;
    case TK_EQ: mq_scan(L); return MQ_CMP_EQ;
    default: return MQ_CMP_NONE;
    }
}

/* Is this value acceptable for this feature? §3 makes a KNOWN feature with an unacceptable value a syntax
   error, which is the difference between `not all` and merely-unknown. */
static bool value_ok(const MfDef *d, const MqValue *v)
{
    if (d->kind == MFK_DISCRETE)
        return v->kind == MV_IDENT && mf_legal_value(d, v->ident);
    if (v->kind == MV_IDENT) return false;
    switch (d->kind) {
    case MFK_LENGTH:
        /* §4: a length, and ZERO may be written unitless — which is CSS's rule for lengths everywhere. */
        return v->kind == MV_DIMENSION || (v->kind == MV_NUMBER && v->a == 0);
    case MFK_RATIO:
        return v->kind == MV_RATIO || v->kind == MV_NUMBER;
    case MFK_RESOLUTION:
        return v->kind == MV_DIMENSION;
    case MFK_INTEGER:
        return v->kind == MV_NUMBER && v->a == floor(v->a);
    default:
        DFAIL("a media feature declared a kind media_query.c does not evaluate");
        return false;
    }
}

/* `<media-feature>` — everything between the parentheses, which the caller has already consumed. The whole
   §3 shape is here because the three spellings (`<mf-boolean>`, `<mf-plain>`, `<mf-range>`) are distinguished
   only by what follows the first token. */
static bool parse_feature_body(MqLex *L, MqFeature *f)
{
    const MfDef *d;
    MqValue first;

    memset(f, 0, sizeof *f);
    if (L->kind == TK_IDENT) {
        const char *n = L->ident;

        /* `min-`/`max-` are §4's other spelling of a bound, so they normalise into one. */
        if (!strncmp(n, "min-", 4)) { f->prefix = 1; n += 4; }
        else if (!strncmp(n, "max-", 4)) { f->prefix = 2; n += 4; }
        f->name = n;
        d = mf_lookup_in(L->features, L->nfeatures, f->name);
        if (!d) return false;                              /* not a feature: the caller retries as enclosed */
        /* A PREFIX IS A RANGE FEATURE’S SPELLING AND ONLY A RANGE FEATURE’S.
           MQ4 §2.4.1 "Media Feature Types: “range” and “discrete”" — "The only significant difference
           between the two types is that “range” media features can be evaluated in a range context and
           accept “min-” and “max-” prefixes on their name."
           MQ4 §3.2 "Error Handling" settles this exact input — "The orientation feature does not accept
           prefixes, so this is considered an unknown media feature, and turned into not all".
           IT IS REFUSED AT THE NAME RATHER THAN LEFT TO THE EVALUATOR, because the `<mf-plain>` arm below
           moves a prefixed value into `lo`/`hi` and CLEARS `eq`: `(min-orientation: portrait)` therefore
           PARSED, reached eval_feature’s discrete arm carrying no `eq`, and fired that arm’s DCHECK. A
           media query prelude is PAGE BYTES, so that abort was a switch any stylesheet could hold — an
           assert may stand only over what this codebase computed, never over what a parse found in
           somebody else’s document. */
        if (f->prefix && d->kind == MFK_DISCRETE) return false;
        mq_scan(L);
        if (L->kind == TK_RPAREN) {                        /* `<mf-boolean>` */
            /* §4: the min-/max- prefixed forms take a value, so they have no boolean context. */
            if (f->prefix) return false;
            f->boolean = true;
            return true;
        }
        if (L->kind == TK_COLON) {                         /* `<mf-plain>` */
            mq_scan(L);
            if (!parse_value(L, &f->eq)) return false;
            if (!value_ok(d, &f->eq)) return false;
            if (f->prefix == 1) { f->lo_cmp = MQ_CMP_GE; f->lo = f->eq; f->eq.kind = MV_ABSENT; }
            else if (f->prefix == 2) { f->hi_cmp = MQ_CMP_LE; f->hi = f->eq; f->eq.kind = MV_ABSENT; }
            return L->kind == TK_RPAREN;
        }
        /* `<mf-range>` in its `name <cmp> value` form. A prefixed name may not carry one, and a DISCRETE
           feature has no ordering to compare with — both are syntax errors, not unknowns. */
        {
            int cmp = parse_cmp(L);

            if (cmp == MQ_CMP_NONE || f->prefix || d->kind == MFK_DISCRETE) return false;
            if (!parse_value(L, &f->hi)) return false;
            if (!value_ok(d, &f->hi)) return false;
            if (cmp == MQ_CMP_EQ) { f->eq = f->hi; f->hi.kind = MV_ABSENT; }
            else if (cmp == MQ_CMP_LT || cmp == MQ_CMP_LE) f->hi_cmp = (uint8_t)cmp;
            else { f->lo = f->hi; f->hi.kind = MV_ABSENT; f->lo_cmp = (uint8_t)(cmp == MQ_CMP_GT ? MQ_CMP_GT : MQ_CMP_GE); }
            return L->kind == TK_RPAREN;
        }
    }
    /* `<mf-range>` in its `value <cmp> name [ <cmp> value ]?` forms. */
    if (!parse_value(L, &first)) return false;
    {
        int cmp1 = parse_cmp(L), cmp2;

        if (cmp1 == MQ_CMP_NONE || cmp1 == MQ_CMP_EQ || L->kind != TK_IDENT) return false;
        f->name = L->ident;
        d = mf_lookup_in(L->features, L->nfeatures, f->name);
        if (!d || d->kind == MFK_DISCRETE) return false;
        if (!value_ok(d, &first)) return false;
        mq_scan(L);
        /* `600px < width` bounds the feature from BELOW: the operator is read left to right, so it inverts. */
        if (cmp1 == MQ_CMP_LT || cmp1 == MQ_CMP_LE) {
            f->lo_cmp = (uint8_t)(cmp1 == MQ_CMP_LT ? MQ_CMP_GT : MQ_CMP_GE);
            f->lo = first;
        } else {
            f->hi_cmp = (uint8_t)(cmp1 == MQ_CMP_GT ? MQ_CMP_LT : MQ_CMP_LE);
            f->hi = first;
        }
        if (L->kind == TK_RPAREN) return true;
        cmp2 = parse_cmp(L);
        if (cmp2 == MQ_CMP_NONE || cmp2 == MQ_CMP_EQ) return false;
        /* §3: the two comparisons of a two-sided range must point the SAME way. */
        if ((cmp1 == MQ_CMP_LT || cmp1 == MQ_CMP_LE) != (cmp2 == MQ_CMP_LT || cmp2 == MQ_CMP_LE)) return false;
        if (cmp2 == MQ_CMP_LT || cmp2 == MQ_CMP_LE) {
            if (f->hi_cmp) return false;
            f->hi_cmp = (uint8_t)cmp2;
            if (!parse_value(L, &f->hi) || !value_ok(d, &f->hi)) return false;
        } else {
            if (f->lo_cmp) return false;
            f->lo_cmp = (uint8_t)(cmp2 == MQ_CMP_GT ? MQ_CMP_GT : MQ_CMP_GE);
            if (!parse_value(L, &f->lo) || !value_ok(d, &f->lo)) return false;
        }
        return L->kind == TK_RPAREN;
    }
}

/* Consume a balanced `( … )` starting at the current `(`, recording its text — §3's `<general-enclosed>`, which
   is how forward compatibility works: a construct this UA does not understand is still SYNTAX, so it parses and
   evaluates to unknown rather than poisoning the query. */
static bool parse_enclosed(MqLex *L, MqFeature *f)
{
    const char *start = L->p;
    int depth = 0;
    size_t len;

    memset(f, 0, sizeof *f);
    f->unknown = true;
    for (;;) {
        if (L->kind == TK_EOF) return false;
        if (L->kind == TK_LPAREN) depth++;
        else if (L->kind == TK_RPAREN && --depth == 0) { mq_scan(L); break; }
        mq_scan(L);
    }
    len = (size_t)(L->p - start);
    while (len && mq_is_space(start[len - 1])) len--;
    f->raw = mq_keep(L->owner, start, len, false);
    return true;
}

/* One `<media-condition>` being parsed, as a frame of parse_condition's walk. */
typedef enum {
    MQP_BEGIN,    /* nothing read yet */
    MQP_WANT,     /* a `<media-in-parens>` is next */
    MQP_INNER,    /* the frame above parses this one's `( <media-condition> )` */
    MQP_GOT,      /* `term` is the `<media-in-parens>` just read */
    MQP_REFUSE    /* a `<media-in-parens>` did not parse */
} MqParseState;

typedef struct {
    MqParseState state;
    bool         allow_or, neg, is_and;
    MqCond      *combined, *term;
    MqLex        save;    /* the lexer at the `(` of the `<media-in-parens>` being read */
} MqParseFrame;

/* `<media-in-parens> = ( <media-condition> ) | <media-feature> | <general-enclosed>`

   RESIDUAL — A FEATURE BRANCH REFUSED OVER ITS VALUE LANDS ON `<general-enclosed>`, WHERE MQ4 §3.2 SENDS
   THE WHOLE `<media-query>` TO `not all`.
   NOT COVERED: any input the `<media-feature>` branch refuses for a reason OTHER than an unknown NAME — a
   value outside a known discrete feature’s own set, a range comparison on one, a min-/max- prefix on one.
   The GRAMMAR is satisfied: MQ4 §3 says "the `<general-enclosed>` branch must only be chosen if the input
   does not match either of the preceding branches", and it does not. MQ4 §3.2 "Error Handling" is a SECOND
   rule over that same input and is the one unbuilt — "An unknown `<mf-name>` or `<mf-value>`, or a feature
   value which does not match the value syntax for that media feature, results in the value “unknown”", and
   "A `<media-query>` whose value is “unknown” must be replaced with not all". Unknown AT THE LEAF is
   strictly narrower: the two agree for a bare query, and Kleene parts them as soon as the leaf sits under
   an `or` whose other branch is true.
   WHAT THE NEXT DIFF BUILDS: `parse_feature_body` reporting WHICH of the two it hit instead of one `false`
   for both — it knows at each `return` — so the refusal can reach the QUERY and set the `invalid` flag
   `query_matches` and `out_query` already read as `not all`. That flag exists; only the route to it here
   does not.
   HOW ITS ABSENCE WOULD SHOW: a `<media-condition>` one of whose `or` branches is true applying its rules
   to a document a browser leaves unstyled, for a prelude naming a value its feature’s own table omits.
   RETIREMENT: this record goes when a refused feature branch carries WHY it was refused. */
/* The `<media-in-parens>` whose `(` is at `f->save`, once its first branch has been tried: `inner_ok` and
   `inner` are the `( <media-condition> )` the frame above parsed (`inner` is owned here). The lexer is restored
   for each later branch, in the grammar's order. False is "none of the three". */
static bool parse_in_parens_rest(MqLex *L, MqParseFrame *f, bool inner_ok, MqCond *inner)
{
    MqFeature feat;

    if (inner_ok && L->kind == TK_RPAREN) {
        mq_scan(L);
        inner->parenthesized = true;
        f->term = inner;
        return true;
    }
    cond_free(inner);
    *L = f->save;
    mq_scan(L);
    if (parse_feature_body(L, &feat) && L->kind == TK_RPAREN) {
        mq_scan(L);
        f->term = cond_new(MQC_FEATURE);
        f->term->feat = feat;
        return true;
    }
    *L = f->save;
    if (!parse_enclosed(L, &feat)) return false;
    f->term = cond_new(MQC_FEATURE);
    f->term->feat = feat;
    return true;
}

typedef enum { MQP_STEP_NEST, MQP_STEP_DONE, MQP_STEP_REFUSED } MqParseStep;

/* `<media-condition>` (§3), with `allow_or` false expressing `<media-condition-without-or>` — the production a
   media query's `<media-type> and …` tail uses, because `screen and (a) or (b)` is ambiguous and the grammar
   forbids it rather than picking a precedence. Runs frame `f` until it ends (DONE, its condition in
   `combined`; REFUSED, having freed what it built) or until its next `<media-in-parens>` opens with `(`, whose
   `<media-condition>` branch is tried first (NEST). */
static MqParseStep parse_condition_step(MqLex *L, MqParseFrame *f)
{
    for (;;) {
        switch (f->state) {
        case MQP_BEGIN:
            if (tk_is_ident(L, "not")) {
                mq_scan(L);
                f->neg = true;
            }
            f->state = MQP_WANT;
            break;
        case MQP_WANT:
            if (L->kind != TK_LPAREN) {
                f->state = MQP_REFUSE;
                break;
            }
            f->save = *L;
            mq_scan(L);
            f->state = MQP_INNER;
            return MQP_STEP_NEST;
        case MQP_INNER:
            DFAIL("a `<media-condition>` frame was stepped while the frame above it still parses its "
                  "parenthesized term; parse_condition steps only the top frame");
            f->state = MQP_REFUSE;
            break;
        case MQP_REFUSE:
            cond_free(f->combined);
            f->combined = NULL;
            return MQP_STEP_REFUSED;
        case MQP_GOT:
            if (f->neg) {
                f->combined = cond_new(MQC_NOT);
                cond_add(f->combined, f->term);
                return MQP_STEP_DONE;
            }
            if (f->combined == NULL) {
                if (!tk_is_ident(L, "and") && !tk_is_ident(L, "or")) {
                    f->combined = f->term;
                    return MQP_STEP_DONE;
                }
                f->is_and = tk_is_ident(L, "and");
                if (!f->is_and && !f->allow_or) {
                    cond_free(f->term);
                    return MQP_STEP_REFUSED;
                }
                f->combined = cond_new(f->is_and ? MQC_AND : MQC_OR);
            }
            cond_add(f->combined, f->term);
            f->term = NULL;
            if (tk_is_ident(L, f->is_and ? "and" : "or")) {
                mq_scan(L);
                f->state = MQP_WANT;
                break;
            }
            /* §3: `and` and `or` may not be mixed at one level without parentheses. */
            if (tk_is_ident(L, "and") || tk_is_ident(L, "or")) {
                f->state = MQP_REFUSE;
                break;
            }
            return MQP_STEP_DONE;
        }
    }
}

/* §3's `<media-condition>` at the cursor. The author's parenthesis nesting is walked on a heap stack of
   frames, one per `( <media-condition> )` being tried, so its depth costs no C stack. On false `*out` is
   untouched and nothing is left allocated. */
static bool parse_condition(MqLex *L, bool allow_or, MqCond **out)
{
    MqParseFrame *v = NULL, *f;
    size_t n = 0, cap = 0;
    bool push = true, or_ok = allow_or, ok;
    MqParseStep r;
    MqCond *node;

    for (;;) {
        if (push) {
            if (n == cap) {
                MqParseFrame *grown;

                cap = cap ? 2 * cap : 8;
                grown = lexbor_realloc(v, cap * sizeof *grown);
                CHECK(grown != NULL, "media queries: OOM growing the media-condition parse");
                v = grown;
            }
            memset(&v[n], 0, sizeof v[n]);
            v[n].state = MQP_BEGIN;
            v[n].allow_or = or_ok;
            n++;
        }
        f = &v[n - 1];
        r = parse_condition_step(L, f);
        push = r == MQP_STEP_NEST;
        if (push) {
            or_ok = true;   /* `( <media-condition> )` is the full production, `or` included */
            continue;
        }
        ok = r == MQP_STEP_DONE;
        node = ok ? f->combined : NULL;
        if (--n == 0) break;
        f = &v[n - 1];
        DCHECK(f->state == MQP_INNER,
               "a nested `<media-condition>` ended into a frame that was not parsing a parenthesized term");
        f->state = parse_in_parens_rest(L, f, ok, node) ? MQP_GOT : MQP_REFUSE;
    }
    free(v);
    if (ok) *out = node;
    return ok;
}

/* Is this ident usable as a `<media-type>`? §3 excludes the keywords the grammar around it needs. */
static bool is_media_type_ident(const char *s)
{
    return strcmp(s, "not") && strcmp(s, "only") && strcmp(s, "and") && strcmp(s, "or") && strcmp(s, "layer");
}

/* `<media-query> = <media-condition> | [ not | only ]? <media-type> [ and <media-condition-without-or> ]?` */
static void parse_query(MqLex *L, MqQuery *q)
{
    MqLex save = *L;

    memset(q, 0, sizeof *q);
    if (parse_condition(L, true, &q->cond) && (L->kind == TK_COMMA || L->kind == TK_EOF))
        return;
    cond_free(q->cond);
    q->cond = NULL;
    *L = save;
    if (tk_is_ident(L, "not")) { q->qualifier = 1; mq_scan(L); }
    else if (tk_is_ident(L, "only")) { q->qualifier = 2; mq_scan(L); }
    if (L->kind != TK_IDENT || !is_media_type_ident(L->ident)) { q->invalid = true; return; }
    q->type = L->ident;
    mq_scan(L);
    if (L->kind == TK_COMMA || L->kind == TK_EOF) return;
    if (!tk_is_ident(L, "and")) { q->invalid = true; return; }
    mq_scan(L);
    if (!parse_condition(L, false, &q->cond) || (L->kind != TK_COMMA && L->kind != TK_EOF)) {
        cond_free(q->cond);
        q->cond = NULL;
        q->invalid = true;
    }
}

MediaQuerySet *media_query_parse(const char *text)
{
    MediaQuerySet *set = lexbor_calloc(1, sizeof *set);
    MqLex L;

    CHECK(set != NULL, "media queries: OOM parsing a media query list");
    if (!text) text = "";
    mq_lex_init(&L, text, set);
    /* §3.1: an EMPTY list is a list of no queries and it matches everything — `matchMedia("").matches` is true.
       That is not a special case here, it is what evaluating an empty disjunction means, so it needs only that
       nothing is appended. */
    if (L.kind == TK_EOF) return set;
    for (;;) {
        MqQuery *grown = lexbor_realloc(set->q, (size_t)(set->n + 1) * sizeof *grown);

        CHECK(grown != NULL, "media queries: OOM extending a media query list");
        set->q = grown;
        parse_query(&L, &set->q[set->n]);
        if (set->q[set->n].invalid) {
            /* Skip to the next top-level comma: the OFFENDING QUERY is replaced by `not all`, and the rest of
               the list survives. */
            int depth = 0;
            while (L.kind != TK_EOF && !(L.kind == TK_COMMA && depth == 0)) {
                if (L.kind == TK_LPAREN) depth++;
                else if (L.kind == TK_RPAREN && depth > 0) depth--;
                mq_scan(&L);
            }
        }
        set->n++;
        if (L.kind != TK_COMMA) break;
        mq_scan(&L);
    }
    return set;
}

/* ---- serialization — CSSOM "serialize a media query list" ---------------------------------------------------- */

typedef struct { char *s; size_t len, cap; } MqOut;

static void out_put(MqOut *o, const char *s)
{
    size_t n = strlen(s);

    if (o->len + n + 1 > o->cap) {
        size_t cap = o->cap ? o->cap * 2 : 64;
        char *grown;

        while (cap < o->len + n + 1) cap *= 2;
        grown = lexbor_realloc(o->s, cap);
        CHECK(grown != NULL, "media queries: OOM serializing a media query list");
        o->s = grown;
        o->cap = cap;
    }
    memcpy(o->s + o->len, s, n + 1);
    o->len += n;
}

/* CSSOM §4.2.1 "Serializing Media Feature Values": a <number> or a <length> serializes as CSSOM §6.7.2's. */
static void out_num(MqOut *o, double d, const char *unit)
{
    char *s = css_length_serialize_number(d, unit);

    out_put(o, s);
    free(s);
}

static void out_value(MqOut *o, const MqValue *v)
{
    switch (v->kind) {
    case MV_IDENT: out_put(o, v->ident); return;
    case MV_NUMBER: out_num(o, v->a, ""); return;
    case MV_DIMENSION: out_num(o, v->a, v->unit); return;
    case MV_RATIO: out_num(o, v->a, ""); out_put(o, " / "); out_num(o, v->b, ""); return;
    default: DFAIL("a media feature value with no kind reached the serializer"); return;
    }
}

static const char *cmp_text(int cmp)
{
    switch (cmp) {
    case MQ_CMP_LT: return " < ";
    case MQ_CMP_LE: return " <= ";
    case MQ_CMP_GT: return " > ";
    case MQ_CMP_GE: return " >= ";
    default: DFAIL("a media feature bound with no comparison reached the serializer"); return " ";
    }
}

static void out_feature(MqOut *o, const MqFeature *f)
{
    if (f->unknown) { out_put(o, f->raw); return; }
    out_put(o, "(");
    /* The min-/max- spellings serialize as themselves: they are what the page wrote, and CSSOM's serialization
       is of the query it parsed rather than of a canonical rewrite of it. */
    if (f->prefix) {
        out_put(o, f->prefix == 1 ? "min-" : "max-");
        out_put(o, f->name);
        out_put(o, ": ");
        out_value(o, f->prefix == 1 ? &f->lo : &f->hi);
        out_put(o, ")");
        return;
    }
    if (f->lo_cmp && f->hi_cmp) {           /* the two-sided range keeps its `value op name op value` shape */
        out_value(o, &f->lo);
        out_put(o, cmp_text(f->lo_cmp == MQ_CMP_GT ? MQ_CMP_LT : MQ_CMP_LE));
        out_put(o, f->name);
        out_put(o, cmp_text(f->hi_cmp));
        out_value(o, &f->hi);
    } else if (f->lo_cmp) {
        out_put(o, f->name);
        out_put(o, cmp_text(f->lo_cmp));
        out_value(o, &f->lo);
    } else if (f->hi_cmp) {
        out_put(o, f->name);
        out_put(o, cmp_text(f->hi_cmp));
        out_value(o, &f->hi);
    } else if (f->boolean) {
        out_put(o, f->name);
    } else {
        out_put(o, f->name);
        out_put(o, ": ");
        out_value(o, &f->eq);
    }
    out_put(o, ")");
}

/* What a condition writes before its children: its parenthesis, and a feature's whole text or `not `. */
static void out_cond_open(MqOut *o, const MqCond *c)
{
    if (c->parenthesized) out_put(o, "(");
    if (c->op == MQC_FEATURE) out_feature(o, &c->feat);
    else if (c->op == MQC_NOT) out_put(o, "not ");
}

static void out_cond(MqOut *o, const MqCond *root)
{
    MqWalk w = { NULL, 0, 0 };
    MqWalkFrame *f;
    const MqCond *k;

    mq_walk_push(&w, root);
    out_cond_open(o, root);
    while (w.n) {
        f = &w.v[w.n - 1];
        if (f->next < f->c->nkids) {
            k = f->c->kids[f->next];
            if (f->next && f->c->op != MQC_NOT) out_put(o, f->c->op == MQC_AND ? " and " : " or ");
            f->next++;
            out_cond_open(o, k);
            mq_walk_push(&w, k);
            continue;
        }
        if (f->c->parenthesized) out_put(o, ")");
        w.n--;
    }
    free(w.v);
}

/* CSSOM §4.2's SERIALIZE A MEDIA QUERY, for ONE query.
   ITS FOURTH STEP IS THE ONE THAT IS EASY TO MISS AND THE ONE A PAGE SEES: "if type is not `all` OR the media
   query is negated, append type, followed by ` and `" — so `all and (color)` serializes as `(color)` and
   `not all and (color)` keeps its type, which is the spec's own example table and what
   css/cssom/serialize-media-rule.html asserts byte for byte. `only` is not a negation and is not `all`'s
   omission either: §2.2 makes it a no-op for evaluation, and every engine keeps it in the serialization, so it
   holds the type the way a non-`all` type does. */
static void out_query(MqOut *o, const MqQuery *q)
{
    bool keep_type;

    if (q->invalid) { out_put(o, "not all"); return; }     /* §3.1: the replacement IS the serialization */
    if (q->qualifier) out_put(o, q->qualifier == 1 ? "not " : "only ");
    if (!q->type) {
        DCHECK(q->cond != NULL, "a media query with neither a type nor a condition survived the parser");
        out_cond(o, q->cond);
        return;
    }
    /* Step 3 first: "if the media query does not contain media features append type, then return." */
    if (!q->cond) { out_put(o, q->type); return; }
    keep_type = strcmp(q->type, "all") != 0 || q->qualifier != 0;
    if (keep_type) {
        out_put(o, q->type);
        out_put(o, " and ");
    }
    out_cond(o, q->cond);
}

char *media_query_serialize(const MediaQuerySet *set)
{
    MqOut o = { NULL, 0, 0 };
    int i;

    out_put(&o, "");
    for (i = 0; i < set->n; i++) {
        if (i) out_put(&o, ", ");
        out_query(&o, &set->q[i]);
    }
    return o.s;
}

int media_query_count(const MediaQuerySet *set)
{
    DCHECK(set != NULL, "a media query list was counted after it was freed");
    return set->n;
}

char *media_query_serialize_at(const MediaQuerySet *set, int i)
{
    MqOut o = { NULL, 0, 0 };

    DCHECK(set != NULL, "a media query was serialized out of a list that was freed");
    if (i < 0 || i >= set->n) return NULL;      /* §4.4's `item`: null at or past the count */
    out_put(&o, "");
    out_query(&o, &set->q[i]);
    return o.s;
}

MediaQuerySet *media_query_parse_one(const char *text)
{
    MediaQuerySet *set = media_query_parse(text);

    /* §3.1's forward-compatible rule is about a query IN A LIST; a single query that does not match the grammar
       has no `not all` to become, it simply does not parse — which is the null both §4.4 methods return on.
       A comma makes it a LIST rather than a query, so more than one is a failure here too. */
    if (set->n == 1 && !set->q[0].invalid) return set;
    media_query_free(set);
    return NULL;
}

/* ---- evaluation — MQ4 §3 and §4 ------------------------------------------------------------------------------ */

/* css-writing-modes-4 §6.1 "Abstract Dimensions"'s INLINE and BLOCK AXES, resolved to the PHYSICAL ones. §6.1
   defines each relative to a writing mode — "inline axis: The axis in the inline dimension, i.e. the horizontal
   axis in horizontal writing modes and the vertical axis in vertical writing modes", and the block axis is
   "the axis in the block dimension, i.e. the vertical axis in horizontal writing modes and the horizontal axis
   in vertical writing modes". WHICH writing mode is not a choice made here: a media query is evaluated OUTSIDE
   THE CONTEXT OF AN ELEMENT, so there is no box whose `writing-mode` could be read and the property's initial
   value applies — css-writing-modes-4 §3.2 "Block Flow Direction: the writing-mode property" gives
   `Initial: horizontal-tb`, whose typographic mode is horizontal.
   IT IS ONE FUNCTION rather than a `?:` at each reader because the abstract axes are asked for by BOTH families
   below — css-values-4 §6.1.2.2's `vi` and `vb` in each of their four spellings, and CSS Conditional 5 §7's
   `cqi` and `cqb` plus the pair §7 defines OVER them — so the day this engine models a vertical writing mode
   there is one place that answers, and no two of those readers can disagree about it in the meantime. */
typedef enum { MQ_AXIS_INLINE = 0, MQ_AXIS_BLOCK } MqAxis;

static double mq_axis_size(MqAxis axis, const MqEnv *e)
{
    DCHECK(axis == MQ_AXIS_INLINE || axis == MQ_AXIS_BLOCK,
           "css-writing-modes-4 §6.1's abstract dimensions were asked for an axis that is neither the inline "
           "one nor the block one — §6.1 defines exactly that pair, so a third value is a caller that composed "
           "an axis out of arithmetic instead of naming one");
    return axis == MQ_AXIS_BLOCK ? e->height : e->width;
}

/* THE EXTENT ONE PERCENT IS TAKEN OF, for each of css-values-4 §6.1.2.2's six viewport-percentage unit names —
   `u` is the name with §6.1.2.1's variant letter already stripped. FALSE for anything else, which is what makes
   this a lookup the caller can ask about a candidate rather than a table it must first know the answer for.
   §6.1.2.2 states each of the six in its own words and they are NOT one rule with six spellings: `*vw` and
   `*vh` are "1% of the width" and "1% of the height"; `*vi` and `*vb` are "1% of the size ... in the box's
   inline axis" and "... in the box's block axis", which is the abstract pair above and not the physical one;
   and `*vmin` and `*vmax` are "the smaller of *vw or *vh" and "the larger of *vw or *vh" — THE WIDTH AND HEIGHT
   PAIR, never the inline and block one. That last sentence is the whole reason §7's `cqmin` below cannot share
   this function: §7 pairs its own minimum over `cqi` and `cqb` instead, so reading the two out of one table
   would be four coincident spellings standing in for two different definitions. */
static bool mq_viewport_extent(const char *u, const MqEnv *e, double *extent)
{
    if (!strcmp(u, "vw"))   { *extent = e->width;  return true; }
    if (!strcmp(u, "vh"))   { *extent = e->height; return true; }
    if (!strcmp(u, "vi"))   { *extent = mq_axis_size(MQ_AXIS_INLINE, e); return true; }
    if (!strcmp(u, "vb"))   { *extent = mq_axis_size(MQ_AXIS_BLOCK, e);  return true; }
    if (!strcmp(u, "vmin")) { *extent = e->width < e->height ? e->width : e->height; return true; }
    if (!strcmp(u, "vmax")) { *extent = e->width > e->height ? e->width : e->height; return true; }
    return false;
}

/* The extent one percent is taken of, for each of CSS Conditional 5 §7 "Container Relative Lengths: the cqw,
   cqh, cqi, cqb, cqmin, cqmax units"' six. §7 selects a query container "for each element" from its ancestors,
   and a media query is evaluated outside the context of any element, so no container is ever eligible here and
   §7's fallback is the whole answer: "If no eligible query container is available, then use the small viewport
   size for that axis." An element's own container units are core/css/css_length.c's, through
   core/css/container_selector.h. The small viewport size is this rectangle, for the reason the `sv*` arm below
   rests on. */
static bool mq_container_extent(const char *u, const MqEnv *e, double *extent)
{
    double inl = mq_axis_size(MQ_AXIS_INLINE, e), blk = mq_axis_size(MQ_AXIS_BLOCK, e);

    if (!strcmp(u, "cqw")) { *extent = e->width;  return true; }   /* §7: "1% of a query container's width"  */
    if (!strcmp(u, "cqh")) { *extent = e->height; return true; }   /* §7: "1% of a query container's height" */
    if (!strcmp(u, "cqi")) { *extent = inl; return true; }         /* §7: "... inline size" */
    if (!strcmp(u, "cqb")) { *extent = blk; return true; }         /* §7: "... block size"  */
    /* §7's own table: `cqmin` is "The smaller value of cqi or cqb" and `cqmax` "The larger value of cqi or
       cqb" — the INLINE and BLOCK pair, which is the pairing §6.1.2.2 does NOT use for `vmin`/`vmax`. */
    if (!strcmp(u, "cqmin")) { *extent = inl < blk ? inl : blk; return true; }
    if (!strcmp(u, "cqmax")) { *extent = inl > blk ? inl : blk; return true; }
    return false;
}

/* A `<length>` in CSS pixels — css-values-4 §6's three families and CSS Conditional 5 §7's, over the modelled
   environment above.
   THIS IS AN ABSOLUTIZATION TABLE AND `css_length_is_length_unit` IS §6's `<length>` PRODUCTION. They answer
   different questions and the production is necessarily the wider one: it admits every unit any specification
   defines as a length precisely so that one this engine cannot absolutize is a MISSING COMPONENT rather than a
   syntax error. So the two sets part again the day a specification defines a new length unit, and a census of
   today's difference written here would be wrong the moment somebody drained it. WHAT THE DIFFERENCE IS IS
   DERIVED, and one command lists each side. `grep -o 'strcmp(u, "[a-z]*")' core/css/media_query.c` is THIS
   side — the rows of this function and of the two family helpers above, of which `mq_viewport_extent`'s six
   each stand for four spellings under §6.1.2.1's variant letter. `css_len_unit_known`'s four tables in
   core/css/css_length.c are the other — `CSS_ABSOLUTE`, `CSS_FONT_RELATIVE`, `CSS_VIEWPORT_RELATIVE` under
   that same variant-letter rule, and `CSS_CONTAINER_RELATIVE`. Count with `grep -o`, never with `grep -c`,
   which counts LINES and answers a smaller number than there are rows.
   WHAT REACHES `*ok = false` IS THEREFORE NOT A LENGTH AT ALL: `value_ok` admits every DIMENSION for a
   `<length>` feature, so `(min-width: 3deg)` arrives here and leaves through that arm, which `eval_feature`
   turns into MQ_FALSE. A unit that IS a `<length>` and has no row is a missing component and is the crash
   core/html/image_source_set.c states, in the one place a `sizes` attribute can distinguish the two.
   §6.1.1'S OWN LAST CLAUSE IS WHY THE FONT-RELATIVE UNITS RESOLVE AGAINST INITIAL VALUES and not computed
   ones: a media query is evaluated outside the context of an element, so there is no element whose `font-size`
   an `em` could be — "when used outside the context of an element (such as in media queries), the font-relative
   lengths units refer to the metrics corresponding to the initial values of the font and line-height
   properties". The `r`-prefixed twins are the same numbers by the SENTENCE THAT FOLLOWS that one, rather than
   by an entailment this file draws for itself: "Similarly, when specified in a document with no root element,
   the root font-relative lengths are resolved assuming the initial values of the font and line-height
   properties."
   THE METRIC RATIOS ARE READ FROM core/css/font_metrics.h AND ARE NOT WRITTEN HERE. They used to be two
   literal halves with §6.1.1's two sentences quoted beside them, which is the same fact answered from two
   places that css_length.h opens by naming and that core/css/font_size_functions.h was created to end for the
   default font size — and it is the shape this file's own next paragraph complains about one level up ("the
   copy is what would go on being wrong"). The initial `writing-mode` is `horizontal-tb`, which css-writing-
   modes-4 §5.1 "Orienting Text: the text-orientation property" makes a horizontal typographic mode — the
   property "has no effect in horizontal typographic modes" — so both advance measures below are taken in the
   HORIZONTAL direction and no orientation has to be resolved to know it.
   THIS TABLE ANSWERS THE VIEWPORT VARIANTS AND THE CONTAINER UNITS WHERE core/css/css_length.c's
   `css_len_unit_px` CRASHES FOR THEM, AND THAT IS NOT ONE OF THE TWO BEING BEHIND — the two seams differ in
   what the number they produce CARRIES. Here the answer is an EXAMPLE consumed by a C `if`, and the fork is
   minted below by `mq_source`, which keys a query list's answer on its OWN SERIALIZATION — the unit text
   included, because `out_value` writes a dimension's unit into it. So `(min-height: 100dvh)` and
   `(min-height: 100lvh)` are two source keys, two predicates and two independent forks, and a flow that pinned
   one has said nothing that could decide the other: the arm where the dynamic and large viewport sizes differ
   survives answering both from one rectangle. In the COMPUTED-VALUE chain it does not — a length crosses to the
   page there through `viewport_env_derived`'s JOINT over `CssEnvFact`s, where all four spellings would carry
   the one ICB fact — so that file answers it THERE, and has: §6.1.2.1's SMALL and DYNAMIC sizes are picked
   facts of their own in core/frame/viewport.c, and its LARGE size is the ICB pair because §6.1.2.1 defines
   that one size for `lv*` and the default `v*` together. THE ROWS BELOW WERE STILL NOT COPIED ACROSS, which is
   the point: two seams, two kinds of key, and this one stays keyed on the serialized query.
   THE TABLE IS SPLIT FROM THE `MqValue` WALK because it has a SECOND caller with no MqValue to hand it, and
   that caller's rule is HTML §4.8.4.3 "Processing model" in one sentence: a source size's units other than the
   viewport-relative ones "must be interpreted THE SAME AS IN MEDIA QUERIES". So `media_query_length_px` below
   is this same table asked from outside, and not a copy of it — the copy is what would go on being wrong. */
static double mq_unit_px(const char *u, double n, const MqEnv *e, bool *ok)
{
    double extent = 0.0;

    *ok = true;
    if (!strcmp(u, "px")) return n;
    /* CSS Conditional 5 §6.1: "Relative length units (including container query length units) and custom
       properties in container query conditions are evaluated based on the computed values of the query
       container." */
    if (e->length != NULL) {
        double px = 0.0;

        *ok = e->length(e->length_ctx, n, u, &px);
        return px;
    }
    if (!strcmp(u, "em") || !strcmp(u, "rem")) return n * e->font_size;
    if (!strcmp(u, "ex") || !strcmp(u, "rex"))
        return n * e->font_size * font_metrics_x_height_em(font_matching_first_available(&e->faces));
    /* §6.1.1's `ch`/`ic` ENTRY rather than the general advance measure: outside the context of an element the
       units still mean what the section says they mean, including its assumed values for a face that cannot
       supply the glyph. The direction is horizontal because there is no element to read `writing-mode` off, so
       its initial value applies: css-writing-modes-4 §3.2 "Block Flow Direction: the writing-mode property"
       gives `Initial: horizontal-tb`, whose typographic mode is horizontal, and §6.1.1's advance measure is
       then the glyph's advance WIDTH. */
    if (!strcmp(u, "ch") || !strcmp(u, "rch"))
        return n * e->font_size *
               font_metrics_typical_advance_measure_em(font_matching_font_for_character(&e->faces, 0x0030, NULL),
                                                       0x0030, FONT_METRICS_ADVANCE_HORIZONTAL);
    if (!strcmp(u, "ic") || !strcmp(u, "ric"))
        return n * e->font_size *
               font_metrics_typical_advance_measure_em(font_matching_font_for_character(&e->faces, 0x6C34, NULL),
                                                       0x6C34, FONT_METRICS_ADVANCE_HORIZONTAL);
    if (!strcmp(u, "cap") || !strcmp(u, "rcap")) return n * e->ascent;
    if (!strcmp(u, "cm")) return n * 96.0 / 2.54;
    if (!strcmp(u, "mm")) return n * 96.0 / 25.4;
    if (!strcmp(u, "q"))  return n * 96.0 / 101.6;
    if (!strcmp(u, "in")) return n * 96.0;
    if (!strcmp(u, "pt")) return n * 96.0 / 72.0;
    if (!strcmp(u, "pc")) return n * 16.0;
    /* §6.1.1's twelfth pair, on the base the clause above resolves for it — `line-height: normal` at the
       initial `font-size`, which `mq_env` reads from the one component that owns CSS 2.1 §10.8.1's `AD`. */
    if (!strcmp(u, "lh") || !strcmp(u, "rlh")) return n * e->line_height;
    /* §6.1.2.1's FOUR VARIANTS, resolved by stripping the one letter that names WHICH of its three viewport
       sizes the unit is a percentage of. The strip is the spec's own naming rule and not a coincidence of
       spelling: §6.1.2.1 introduces the `lv*`, `sv*` and `dv*` prefixes as the large, small and dynamic
       families of the same six names, and §6.1.2.2 then writes every definition once over a `*` standing for
       all four. Tabulating them a second time is what would let one spelling fall out of step.
       ALL FOUR ANSWER THE ONE MODELLED RECTANGLE, AND THAT IS §6.1.2.1's OWN ARM RATHER THAN A ROUNDING OF IT.
       It opens by saying there are "four variants of the viewport-percentage length units, corresponding to
       three (possibly identical) notions of the viewport size", and it then defines the three by what they
       assume about ONE thing: the large size assumes "any UA interfaces that are dynamically expanded and
       retracted to be retracted", the small size assumes them "to be expanded", and the dynamic size is "sized
       with dynamic consideration of" them. core/frame/viewport.h models one viewport and NO dynamically
       expanded and retracted interface, so the three antecedents are satisfied by the same rectangle and
       "possibly identical" is the case this engine is in. It is also what CSS Conditional 5 §7's fallback
       above asks for by name — §7 wants "the small viewport size for that axis", which is this rectangle by
       this same paragraph, so the coincidence is stated here once and read there rather than argued twice.
       WHAT MAKES THIS SAFE FOR THE SEARCH rather than a collapsed fork is the source key, which is the
       serialized query and not the viewport: see the note above this function. */
    if ((u[0] == 's' || u[0] == 'l' || u[0] == 'd') && mq_viewport_extent(u + 1, e, &extent))
        return n * extent / 100.0;
    if (mq_viewport_extent(u, e, &extent)) return n * extent / 100.0;
    if (mq_container_extent(u, e, &extent)) return n * extent / 100.0;
    *ok = false;
    return 0;
}

static double length_px(const MqValue *v, const MqEnv *e, bool *ok)
{
    *ok = true;
    if (v->kind == MV_NUMBER) return v->a;          /* a unitless zero */
    return mq_unit_px(v->unit, v->a, e, ok);
}

bool media_query_length_px(JSContext *ctx, double n, const char *unit, size_t unit_len, double *px)
{
    char *u;
    MqEnv e;
    size_t i;
    bool ok = false;

    DCHECK(px != NULL, "a `<length>` was resolved against the media query unit table with nowhere to put it");
    DCHECK(unit != NULL || unit_len == 0,
           "a `<length>`'s unit was given as no bytes with a non-zero length — a dimension token's unit is a "
           "span of its own source and an absent one is the UNITLESS case, which is a length of length zero");
    /* css-values-4 §6: the unit may be omitted for ZERO and for nothing else, which is the whole of what a bare
       `<number>` can be where a `<length>` is wanted. Answered here rather than by the table, which is a table
       of UNITS and has no row for the absence of one. */
    if (unit_len == 0) { *px = n; return n == 0.0; }
    u = lexbor_malloc(unit_len + 1);
    CHECK(u != NULL, "media queries: OOM lowercasing a `<length>`'s unit");
    for (i = 0; i < unit_len; i++) u[i] = mq_lower(unit[i]);
    u[unit_len] = '\0';
    mq_env(ctx, &e);
    *px = mq_unit_px(u, n, &e, &ok);
    font_fallback_list_free(&e.faces);
    lexbor_free(u);
    return ok;
}

MediaQuerySet *media_query_parse_condition(const char *text)
{
    MediaQuerySet *set;
    MqCond *cond = NULL;
    MqLex L;

    DCHECK(text != NULL, "a `<media-condition>` was parsed from no text — an absent condition is a caller that "
                         "never had one, and the EMPTY string is a condition that does not match the grammar");
    set = lexbor_calloc(1, sizeof *set);
    CHECK(set != NULL, "media queries: OOM holding a parsed media condition");
    mq_lex_init(&L, text, set);
    /* §3's `<media-condition>`, with `or` allowed — the production HTML §4.8.4.3.11 step 3.5 names, which is
       NOT `<media-query>`: a bare `<media-type>` (`screen`) is a valid media query and is not a condition, so
       parsing this as a query would accept a sizes entry no browser accepts. It must consume the WHOLE text;
       a trailing token is a condition with something after it, which is not one. */
    if (!parse_condition(&L, true, &cond) || L.kind != TK_EOF) {
        cond_free(cond);
        media_query_free(set);
        return NULL;
    }
    set->q = lexbor_calloc(1, sizeof *set->q);
    CHECK(set->q != NULL, "media queries: OOM holding a parsed media condition's query");
    set->n = 1;
    /* A bare `<media-condition>` IS §3's first arm of `<media-query>`, so it is held as a query with no
       `<media-type>` — which is exactly the shape parse_query produces for one, and is what makes
       `media_query_matches` and its concolic-carrying twin answer this without a second evaluator. */
    set->q[0].cond = cond;
    return set;
}

/* §4's `resolution` operand as the number `e->dppx` is measured in. The four unit identifiers and the two
   ratios are CSS Values §7.4's, answered by the component that owns them — this file used to carry its own
   copy of the same list, which is one fact in two places and is what disagrees about `x`. */
static double resolution_dppx(const MqValue *v, bool *ok)
{
    double dppx = 0.0;

    *ok = css_resolution_dppx(v->unit, strlen(v->unit), v->a, &dppx);
    return dppx;
}

/* The feature's own value and the comparison operand as one comparable number each. A ratio is compared by cross
   multiplication, since a viewport can have no height: Chrome 159.0.8154.112 matches every ratio, and none strictly,
   against one with no width and no height, and reads css-values-4 §5.7's `0/0` as `1/0`. */
static bool feature_numbers(const MfDef *d, const MqEnv *e, const MqValue *v, double *pactual, double *pwanted)
{
    bool ok = true;

    switch (d->kind) {
    case MFK_LENGTH:
        *pactual = !strcmp(d->name, "width") ? e->width
                 : !strcmp(d->name, "height") ? e->height
                 : !strcmp(d->name, "inline-size") ? e->inline_size
                 : !strcmp(d->name, "block-size") ? e->block_size
                 : !strcmp(d->name, "device-width") ? e->dev_width : e->dev_height;
        DCHECKF(*pactual == *pactual, "the `%s` feature was evaluated on an axis its query container does not "
                "accept, which selection (core/css/container_selector.h) rules out", d->name);
        *pwanted = length_px(v, e, &ok);
        return ok;
    case MFK_RATIO:
    {
        const bool viewport = !strcmp(d->name, "aspect-ratio");
        const double den = v->kind == MV_RATIO ? v->b : 1, num = den == 0 && v->a == 0 ? 1 : v->a;

        *pactual = (viewport ? e->width : e->dev_width) * den;
        *pwanted = (viewport ? e->height : e->dev_height) * num;
        return true;
    }
    case MFK_RESOLUTION:
        *pactual = e->dppx;
        *pwanted = resolution_dppx(v, &ok);
        return ok;
    case MFK_INTEGER:
        *pactual = !strcmp(d->name, "color") ? e->color_bits
                 : !strcmp(d->name, "color-index") ? 0
                 : !strcmp(d->name, "monochrome") ? 0
                 : !strcmp(d->name, "grid") ? 0 : 1;   /* the two viewport-segment counts */
        *pwanted = v->a;
        return true;
    default:
        DFAIL("a discrete media feature reached the numeric comparison");
        return false;
    }
}

/* §4.6's `color-gamut` is discrete but ORDERED — a value matches when the device supports that gamut OR MORE —
   so it is the one discrete feature whose comparison is not string equality. Stating it here rather than
   giving every entry a comparator keeps the table what it is: the UA's answers. */
static int gamut_rank(const char *s)
{
    if (!strcmp(s, "srgb")) return 0;
    if (!strcmp(s, "p3")) return 1;
    DCHECK(!strcmp(s, "rec2020"), "an unlisted color-gamut value survived the feature table's own legal set");
    return 2;
}

static int eval_feature(const MqFeature *f, const MqEnv *e)
{
    const MfDef *d;
    double actual, wanted;

    if (f->unknown) return MQ_UNKNOWN;
    d = mf_lookup(f->name);
    DCHECK(d != NULL, "a parsed media feature names something the feature table does not have — the parser "
                      "admits a name only after looking it up in that same table");
    if (d->kind == MFK_DISCRETE) {
        const char *ua = mf_discrete_ua(d, e);

        if (f->boolean) return d->bool_ctx ? MQ_TRUE : MQ_FALSE;
        DCHECK(f->eq.kind == MV_IDENT,
               "a discrete media feature reached evaluation with something other than an identifier — the "
               "parser rejects a non-ident value, a range comparison AND a min-/max- prefix on one, so "
               "nothing else can arrive");
        if (!strcmp(d->name, "color-gamut"))
            return gamut_rank(ua) >= gamut_rank(f->eq.ident) ? MQ_TRUE : MQ_FALSE;
        return !strcmp(ua, f->eq.ident) ? MQ_TRUE : MQ_FALSE;
    }
    if (f->boolean) {
        MqValue zero = { MV_NUMBER, 0, 1, "", "" };

        if (d->kind == MFK_RATIO) return MQ_TRUE;   /* Chrome's answer, whatever the extents */
        if (!feature_numbers(d, e, &zero, &actual, &wanted)) return MQ_FALSE;
        return actual != 0 ? MQ_TRUE : MQ_FALSE;   /* §2.4.2: true unless the value is zero */
    }
    if (f->eq.kind != MV_ABSENT) {
        if (!feature_numbers(d, e, &f->eq, &actual, &wanted)) return MQ_FALSE;
        return actual == wanted ? MQ_TRUE : MQ_FALSE;
    }
    if (f->lo_cmp) {
        if (!feature_numbers(d, e, &f->lo, &actual, &wanted)) return MQ_FALSE;
        if (f->lo_cmp == MQ_CMP_GT ? !(actual > wanted) : !(actual >= wanted)) return MQ_FALSE;
    }
    if (f->hi_cmp) {
        if (!feature_numbers(d, e, &f->hi, &actual, &wanted)) return MQ_FALSE;
        if (f->hi_cmp == MQ_CMP_LT ? !(actual < wanted) : !(actual <= wanted)) return MQ_FALSE;
    }
    DCHECK(f->lo_cmp || f->hi_cmp,
           "a media feature reached evaluation with no boolean form, no value and no bound — the parser "
           "produces one of those three or it produces a syntax error");
    return MQ_TRUE;
}

static unsigned eval_leaf(const MqCond *c, const void *e)
{
    return (unsigned)eval_feature(&c->feat, e);
}

static unsigned eval_join(const MqCond *c, int i, unsigned acc, unsigned kid)
{
    switch (c->op) {
    case MQC_NOT: return (unsigned)mq_not((int)kid);
    case MQC_AND: return (unsigned)mq_and(i ? (int)acc : MQ_TRUE, (int)kid);
    case MQC_OR:  return (unsigned)mq_or(i ? (int)acc : MQ_FALSE, (int)kid);
    case MQC_FEATURE: break;
    }
    DFAIL("a media feature was folded as the parent of another condition in evaluation");
    return MQ_FALSE;
}

static int eval_cond(const MqCond *c, const MqEnv *e)
{
    return (int)cond_fold(c, eval_leaf, eval_join, e);
}

/* MQ4 §2.3 "Media Types": this user agent's media type. It renders a document for a screen — every geometric answer it gives is
   a viewport's — so `screen` is what it IS, and `print` is a different rendering it does not perform. `all`
   matches every type by definition. The types §2.3 deprecates (`tty`, `tv`, `projection`, `handheld`,
   `braille`, `embossed`, `aural`, `speech`) "must never match", which is the same answer an unknown type gets
   and is why there is no list of them here. */
static bool type_matches(const char *type)
{
    return !strcmp(type, "all") || !strcmp(type, "screen");
}

static bool query_matches(const MqQuery *q, const MqEnv *e)
{
    int r;

    if (q->invalid) return false;                         /* `not all` */
    r = q->type ? (type_matches(q->type) ? MQ_TRUE : MQ_FALSE) : MQ_TRUE;
    if (q->cond) r = mq_and(r, eval_cond(q->cond, e));
    if (q->qualifier == 1) r = mq_not(r);                 /* `only` is not an operator: §2.2 makes it a no-op */
    return r == MQ_TRUE;                                  /* §3.1: unknown does not match */
}

bool media_query_matches(JSContext *ctx, const MediaQuerySet *set)
{
    MqEnv e;
    int i;

    DCHECK(set != NULL, "a media query list was evaluated after it was freed");
    if (set->n == 0) return true;                         /* the empty list matches everything */
    mq_env(ctx, &e);
    for (i = 0; i < set->n && !query_matches(&set->q[i], &e); i++) { }
    font_fallback_list_free(&e.faces);
    return i < set->n;
}

/* ---- CSS Conditional 5 §5.4's `<container-query>` over §6.1's size features -------------------------------- */

MediaQuerySet *media_query_parse_container(const char *text)
{
    MediaQuerySet *set;
    MqCond *cond = NULL;
    MqLex L;

    DCHECK(text != NULL && text[0] != '\0',
           "a `<container-query>` was parsed from no text — a condition that declares none selects by name alone "
           "and is never parsed");
    set = lexbor_calloc(1, sizeof *set);
    CHECK(set != NULL, "container queries: OOM holding a parsed container query");
    mq_lex_init(&L, text, set);
    /* The first token is scanned; the table is first read at a feature name. */
    L.features = CQ_FEATURES;
    L.nfeatures = CQ_NFEATURES;
    /* §5.4's `<container-query>` is `<media-condition>`'s grammar with `or` admitted, and it must consume the
       whole text, as the `sizes` condition above must. */
    if (!parse_condition(&L, true, &cond) || L.kind != TK_EOF) {
        cond_free(cond);
        media_query_free(set);
        return NULL;
    }
    set->q = lexbor_calloc(1, sizeof *set->q);
    CHECK(set->q != NULL, "container queries: OOM holding a parsed container query");
    set->n = 1;
    set->q[0].cond = cond;
    return set;
}

/* The axes one leaf reads, or 1 << 31 for a `<general-enclosed>`. */
#define MQ_AXES_UNKNOWN (1u << 31)
static unsigned axes_leaf(const MqCond *c, const void *ctx)
{
    const char *n = c->feat.name;

    (void)ctx;
    if (c->feat.unknown) return MQ_AXES_UNKNOWN;
    if (!strcmp(n, "width")) return MEDIA_QUERY_AXIS_HORIZONTAL;
    if (!strcmp(n, "height")) return MEDIA_QUERY_AXIS_VERTICAL;
    if (!strcmp(n, "inline-size")) return MEDIA_QUERY_AXIS_INLINE;
    if (!strcmp(n, "block-size")) return MEDIA_QUERY_AXIS_BLOCK;
    DCHECKF(!strcmp(n, "aspect-ratio") || !strcmp(n, "orientation"),
            "`%s` is not one of CSS Conditional 5 §6.1's six size features", n);
    return MEDIA_QUERY_AXIS_HORIZONTAL | MEDIA_QUERY_AXIS_VERTICAL;
}

static unsigned axes_join(const MqCond *c, int i, unsigned acc, unsigned kid)
{
    (void)c;
    return i ? acc | kid : kid;
}

bool media_query_container_axes(const MediaQuerySet *set, unsigned *axes)
{
    unsigned a;

    DCHECK(set != NULL && set->n == 1 && set->q[0].cond != NULL && axes != NULL,
           "the axes of something other than one parsed `<container-query>` were asked for");
    a = cond_fold(set->q[0].cond, axes_leaf, axes_join, NULL);
    if (a & MQ_AXES_UNKNOWN) return false;
    *axes = a;
    return true;
}

int media_query_container_matches(JSContext *ctx, const MediaQuerySet *set, const MediaQueryContainer *c)
{
    MqEnv e;
    int r;

    DCHECK(set != NULL && set->n == 1 && set->q[0].cond != NULL && c != NULL && c->length != NULL,
           "a container query was evaluated that is not one parsed `<container-query>`, or with no container");
    mq_env(ctx, &e);
    e.width = c->width;
    e.height = c->height;
    e.inline_size = c->inline_size;
    e.block_size = c->block_size;
    e.length = c->length;
    e.length_ctx = c->length_ctx;
    r = eval_cond(set->q[0].cond, &e);
    font_fallback_list_free(&e.faces);
    return r == MQ_TRUE ? 1 : r == MQ_FALSE ? 0 : -1;
}

/* Which of MQ4 §3.1 "Evaluating Media Queries"' three answers a condition can give over every environment,
   as a mask of `1 << MQ_*`: an understood feature is an environment question and can give either truth
   value, and `<general-enclosed>` is unknown in all of them. Two leaves are taken as independent, which can
   only widen the mask. */
static unsigned mq_range_lift(int (*op)(int, int), unsigned a, unsigned b)
{
    unsigned r = 0;
    int x, y;

    for (x = MQ_FALSE; x <= MQ_UNKNOWN; x++)
        for (y = MQ_FALSE; y <= MQ_UNKNOWN; y++)
            if ((a & (1u << x)) && (b & (1u << y))) r |= 1u << op(x, y);
    return r;
}

static unsigned mq_range_not(unsigned a)
{
    unsigned r = 0;
    int x;

    for (x = MQ_FALSE; x <= MQ_UNKNOWN; x++)
        if (a & (1u << x)) r |= 1u << mq_not(x);
    return r;
}

static unsigned range_leaf(const MqCond *c, const void *ctx)
{
    (void)ctx;
    return c->feat.unknown ? 1u << MQ_UNKNOWN : (1u << MQ_FALSE) | (1u << MQ_TRUE);
}

static unsigned range_join(const MqCond *c, int i, unsigned acc, unsigned kid)
{
    switch (c->op) {
    case MQC_NOT: return mq_range_not(kid);
    case MQC_AND:
    case MQC_OR:  return i ? mq_range_lift(c->op == MQC_AND ? mq_and : mq_or, acc, kid) : kid;
    case MQC_FEATURE: break;
    }
    DFAIL("a media feature was folded as the parent of another condition in the environment-range walk");
    return 0;
}

static unsigned cond_range(const MqCond *c)
{
    return cond_fold(c, range_leaf, range_join, NULL);
}

/* `query_matches`'s answer over every environment: 1 when it matches in all of them, 0 when in none, -1 when
   the environment decides. MQ4 §2.3 "Media Types"' `screen` and `print` are the types an environment can
   switch between; `all` matches every one and every other type none. */
static int query_constant(const MqQuery *q)
{
    unsigned r;

    if (q->invalid) return 0;
    if (!q->type || !strcmp(q->type, "all")) r = 1u << MQ_TRUE;
    else if (!strcmp(q->type, "screen") || !strcmp(q->type, "print")) r = (1u << MQ_FALSE) | (1u << MQ_TRUE);
    else r = 1u << MQ_FALSE;
    if (q->cond) r = mq_range_lift(mq_and, r, cond_range(q->cond));
    if (q->qualifier == 1) r = mq_range_not(r);
    if (r == 1u << MQ_TRUE) return 1;
    return (r & (1u << MQ_TRUE)) ? -1 : 0;
}

/* The list's answer over every environment, as `query_constant` gives a member's. A list matches when any
   member does (MQ4 §2.1 "Combining Media Queries") and the empty list always does, so one member true
   everywhere decides it, and it is false everywhere only when every member is. */
static int set_constant(const MediaQuerySet *set)
{
    int i, k, r = 0;

    if (set->n == 0) return 1;
    for (i = 0; i < set->n; i++) {
        k = query_constant(&set->q[i]);
        if (k == 1) return 1;
        if (k == -1) r = -1;
    }
    return r;
}

/* ---- the CSSOM-facing answer — see media_query.h for why it is spelled HERE ---------------------------------- */

/* THE SOURCE IDENTITY of one document's answer to one query list. The DOCUMENT is part of it and that is not
   decoration: a child navigable's viewport is its container's content box and the top-level traversable's the
   display's, so `(min-width: 600px)` is a different question in each — one key would let a branch
   taken in the parent decide the iframe's. The SHAPE is the human-readable half a finding carries, so it names
   the query and not the document id. */
/* THE KEY IS SIZED FROM ITS PARTS AND NOT FROM A NUMBER, and the reason is a defect this tree has already
   measured once, one layer down, in the file that owns the mint. solver/concolic.c's `shapef` records it in
   its own words: "Every shape in this file was a fixed 192- or 224-byte buffer, and concolic_exotic_get's
   shape is ALSO the field path an @S candidate is injected at — so a chain long enough to truncate gave two
   different sources one provenance." This composed a 256-byte `src` out of `media_query_serialize`, whose
   length is the PAGE'S: `matchMedia` takes a page string and an `@media` prelude is page bytes, so two query
   lists agreeing on a long enough prefix truncated to ONE identity. That is not a display defect. `src` is
   what decide.c keys the flow's constraint by, so the second list is answered by the FIRST list's recorded
   arm and its own branch does not fork at all — an arm deleted over a predicate nothing contradicted, which
   §Solver-half admits only for a branch the flow has already fixed. An assert is the wrong instrument here
   and not merely a weaker one: the length is page-supplied, so a DCHECK on it would hand any page an abort
   switch (§Offensive-programming — assert only what this codebase computed). The state is made impossible
   instead, by the composer that measures before it writes. */
/* Whether a value is a length in a unit `mq_unit_px` resolves against the viewport's extent. */
static bool mq_value_reads_viewport(const MqValue *v)
{
    MqEnv e;
    double extent;

    if (v->kind != MV_DIMENSION) return false;
    memset(&e, 0, sizeof e);
    return ((v->unit[0] == 's' || v->unit[0] == 'l' || v->unit[0] == 'd') &&
            mq_viewport_extent(v->unit + 1, &e, &extent)) ||
           mq_viewport_extent(v->unit, &e, &extent) || mq_container_extent(v->unit, &e, &extent);
}

/* Whether one leaf reads the viewport's size: a feature over it (Media Queries 4 §4 "Viewport/Page Dimensions
   Media Features"), or a value in a viewport-relative unit. */
static unsigned viewport_leaf(const MqCond *c, const void *ctx)
{
    const MqFeature *f = &c->feat;
    const char *n = f->name;

    (void)ctx;
    if (f->unknown) return 0;
    return !strcmp(n, "width") || !strcmp(n, "height") || !strcmp(n, "aspect-ratio") || !strcmp(n, "orientation") ||
           mq_value_reads_viewport(&f->eq) || mq_value_reads_viewport(&f->lo) || mq_value_reads_viewport(&f->hi);
}

static unsigned viewport_join(const MqCond *c, int i, unsigned acc, unsigned kid)
{
    (void)c; (void)i;
    return acc | kid;
}

/* Whether any query of `set` reads the viewport's size, which the person's resize moves. */
static bool set_reads_viewport(const MediaQuerySet *set)
{
    for (int i = 0; i < set->n; i++)
        if (set->q[i].cond != NULL && cond_fold(set->q[i].cond, viewport_leaf, viewport_join, NULL)) return true;
    return false;
}

/* The answer's source key, `{media#<doc>}<query>`. A query that reads the viewport's size also names the
   current measurement of it (viewport_reading_spell), which the person's resize and a frame's layout move, as
   viewport.c's display facts do: one identity names one answer on a path. */
static void mq_source(JSContext *ctx, const MediaQuerySet *set, char **shape, char **src)
{
    JSValueConst self = document_window_proxy(ctx);
    char *text = media_query_serialize(set), reading[VIEWPORT_READING_MAX];

    DCHECK(window_proxy_is(self), "a media query was reported in a realm whose document has no WindowProxy");
    CHECK(text != NULL, "media queries: OOM keying a media query's answer on its own serialization");
    *shape = composef("{media:%s}", text);
    viewport_reading_spell(ctx, reading);
    *src = set_reads_viewport(set) ? composef("{media#%u@%s}%s", (unsigned)window_proxy_doc(self), reading, text)
                                   : composef("{media#%u}%s", (unsigned)window_proxy_doc(self), text);
    /* ALWAYS FATAL AND NOT DEV-ONLY: a mint whose `src` is absent is a value with no identity, so every
       branch over it is observed and dropped and the frontier loses the arms it would have carried —
       §Offensive-programming's allocation case, where a dropped flow corrupts the frontier. */
    CHECK(*shape != NULL && *src != NULL,
          "media queries: OOM composing the identity of a media query list's answer");
    free(text);
}

JSValue media_query_matches_value(JSContext *ctx, const MediaQuerySet *set)
{
    char *shape, *src;
    JSValue v;
    int k;

    DCHECK(set != NULL, "a media query list's CSSOM answer was asked for after it was freed");
    /* An answer no environment can change reads no environment fact, so it is no source: `(--n)` is unknown,
       and therefore false, in every user agent. */
    k = set_constant(set);
    if (k >= 0) {
        bool m = media_query_matches(ctx, set);

        DCHECKF(m == (k == 1), "the environment-range walk calls this query list %s in every environment and "
                "the evaluator answers %s in this one; the two read one AST and must agree",
                k ? "true" : "false", m ? "true" : "false");
        return JS_NewBool(ctx, m);
    }
    mq_source(ctx, set, &shape, &src);
    /* concolic_source_wrap hands back the plain boolean where no source overlay is installed (a conformance
       host), which is what keeps this component testable against the standard. */
    v = concolic_source_wrap(ctx, shape, src, idl_member_types("MediaQueryList", "matches"),
                             JS_NewBool(ctx, media_query_matches(ctx, set)));
    /* The mint COPIES both, which is what concolic_exotic_get's own `free(shape)` after its `concolic_alloc`
       already relies on; a borrow here would be a use-after-free at every later read of this value's shape. */
    free(shape);
    free(src);
    return v;
}

/* RESIDUAL — TWO QUERIES OVER ONE ENVIRONMENT FACT ARE TWO UNRELATED PREDICATES, SO A FLOW CAN STAND IN AN
   ENVIRONMENT NO USER AGENT HAS.
   NOT COVERED: the concolic above is minted over the query list's ANSWER, and `mq_env` is all `double` and
   all discrete-feature defaults — so this engine holds no fact ABOUT THE ENVIRONMENT for two queries to
   narrow in common. Pinning `(prefers-color-scheme: dark)` true records a truth about that boolean and says
   nothing whatever about `(prefers-color-scheme: light)` — and Media Queries 5 §12.5 "Detecting the desire
   for light or dark color schemes: the prefers-color-scheme feature" gives that feature `Value: light |
   dark`, two values and no third, so the two queries are exact complements and a flow standing on both is in
   an environment no user agent has. The same holds for `(min-width: 600px)` against `(min-width: 1000px)`
   over one viewport width, where the second entails the first. §Attacker-sources is the rule this fails — a
   source without its intrinsic browser constraints yields findings that do not reproduce — and the cost is
   not only soundness: N such queries cost 2^N flows against N+1 real environments, which no ordering may
   cap.
   THE PARAGRAPH ABOVE `mq_unit_px` IS CORRECT AND DOES NOT COVER THIS. It argues that `100dvh` and `100lvh`
   are rightly two forks because the dynamic and large viewport sizes genuinely differ, which is true of that
   pair and false of any two queries over ONE fact; it is one arm of the question reasoned out, not the whole.
   WHAT THE NEXT DIFF BUILDS: the key over the FACT rather than over the query text, which this engine already
   does on the computed-value side — core/css/css_length.h's `CssEnvFact`/`CssEnvSet` and
   core/frame/viewport.h's `viewport_env_derived` mint ONE joint domain over the set of facts a length reads,
   and `mq_unit_px`'s own paragraph already names that as the answer for the viewport spellings. The discrete
   features (`prefers-color-scheme`, `forced-colors`, `pointer`) have no row in that enum and need one whose
   domain is the feature's own value set — which `MQ_FEATURES` at the top of this file already holds, one
   value list per row, read off each feature's own `Value:` production.
   HOW ITS ABSENCE WOULD SHOW: a flow that has taken the true arm of one query over a feature reaching a
   second query over that same feature and FORKING there, rather than finding the arm the first decided —
   observable in the fork census as two keys over one feature name with hits on all four combinations.
   RETIRED BY: a media feature's value being a fact a length and a query both read. */

/* An answer and what it rests on: the constraint key of the branch a page takes over it, by which the running flow may
   have pinned the answer (NULL for one no environment changes, or whose identity has no spelling), and the environment's
   own answer, which stands while the flow is pinned to neither. */
typedef struct {
    char *question;   /* owned */
    bool  negated;
    bool  example;
} MqAnswer;

static MqAnswer mq_answer(JSContext *ctx, const MediaQuerySet *set)
{
    JSValue v = media_query_matches_value(ctx, set);
    MqAnswer a = { 0 };

    if (!concolic_is(v)) {
        a.example = JS_ToBool(ctx, v) != 0;
    } else {
        JSValue ex = concolic_example(ctx, v);

        a.question = decide_value_question(v, &a.negated);
        a.example = JS_ToBool(ctx, ex) != 0;
        JS_FreeValue(ctx, ex);
    }
    JS_FreeValue(ctx, v);
    return a;
}

/* The answer in the running flow: its pin where it has one, else the environment's. */
static bool mq_answer_here(const MqAnswer *a)
{
    const int arm = a->question != NULL ? decide_question_arm(a->question, a->negated) : -1;

    return arm >= 0 ? arm == 1 : a->example;
}

bool media_query_matches_now(JSContext *ctx, const MediaQuerySet *set)
{
    MqAnswer a = mq_answer(ctx, set);
    const bool r = mq_answer_here(&a);

    free(a.question);
    return r;
}

/* What every answer of one realm rests on beside the flow's pins: the document, its viewport's reading, by which the
   answers' identities are spelled, and the numbers a query is evaluated against. */
typedef struct {
    uint32_t doc;
    char     reading[VIEWPORT_READING_MAX];
    double   width, height, dppx, dev_width, dev_height, font_size, ascent, line_height;
    int      color_bits;
} MqPlace;

static MqPlace mq_place(JSContext *ctx)
{
    MqEnv e;
    MqPlace p = { 0 };

    mq_env(ctx, &e);
    p.doc = window_proxy_doc(document_window_proxy(ctx));
    viewport_reading_spell(ctx, p.reading);
    p.width = e.width;
    p.height = e.height;
    p.dppx = e.dppx;
    p.dev_width = e.dev_width;
    p.dev_height = e.dev_height;
    p.font_size = e.font_size;
    p.ascent = e.ascent;
    p.line_height = e.line_height;
    p.color_bits = e.color_bits;
    return p;
}

static bool mq_place_same(const MqPlace *a, const MqPlace *b)
{
    return a->doc == b->doc && strcmp(a->reading, b->reading) == 0 && a->width == b->width && a->height == b->height &&
           a->dppx == b->dppx && a->dev_width == b->dev_width && a->dev_height == b->dev_height &&
           a->font_size == b->font_size && a->ascent == b->ascent && a->line_height == b->line_height &&
           a->color_bits == b->color_bits;
}

struct MediaQueryMemo {
    JSContext  *ctx;
    const Flow *flow;     /* the running flow and its cascade input generation at the open */
    uint64_t    writes;
    MqPlace     place;    /* what `answer` was read in: the open's, or the last `holds`' */
    char      **key;      /* owned, `cap` slots, NULL for empty: a power-of-two open-addressed table */
    bool       *val;
    MqAnswer   *answer;
    size_t      used, cap;
};

MediaQueryMemo *media_query_memo_open(JSContext *ctx)
{
    MediaQueryMemo *m = lexbor_calloc(1, sizeof *m);

    CHECK(m != NULL, "media queries: OOM opening a memo of answers");
    DCHECK(ctx != NULL, "a media query memo was opened in no realm");
    m->ctx = ctx;
    m->flow = flow_running_cascade_writes(&m->writes);
    m->place = mq_place(ctx);
    return m;
}

/* FNV-1a over the serialization; the slot holding `key` or the first empty one. */
static size_t mq_memo_probe(char *const *tab, size_t cap, const char *key)
{
    uint32_t h = 2166136261u;
    const char *p;
    size_t i;

    for (p = key; *p; p++) { h ^= (unsigned char)*p; h *= 16777619u; }
    i = (size_t)h & (cap - 1);
    while (tab[i] != NULL && strcmp(tab[i], key) != 0) i = (i + 1) & (cap - 1);
    return i;
}

bool media_query_matches_memo(MediaQueryMemo *m, const MediaQuerySet *set)
{
    uint64_t writes;
    const Flow *flow = flow_running_cascade_writes(&writes);
    char *key;
    size_t i;
    bool r;

    DCHECK(m != NULL && set != NULL, "a media query memo was asked through nothing or about no query list");
    DCHECK(flow == m->flow && writes == m->writes,
           "a media query memo was asked after a cascade input moved or under another flow — it lives for one C "
           "activation in which no page code runs, so its holder kept it across a rest");
    key = media_query_serialize(set);
    CHECK(key != NULL, "media queries: OOM keying a memo of answers");
    if (m->used * 2 >= m->cap) {
        size_t cap = m->cap ? m->cap * 2 : 16, j;
        char **k = lexbor_calloc(cap, sizeof *k);
        bool *v = lexbor_calloc(cap, sizeof *v);
        MqAnswer *a = lexbor_calloc(cap, sizeof *a);

        CHECK(k != NULL && v != NULL && a != NULL, "media queries: OOM growing a memo of answers");
        for (j = 0; j < m->cap; j++) {
            if (m->key[j] == NULL) continue;
            i = mq_memo_probe(k, cap, m->key[j]);
            k[i] = m->key[j];
            v[i] = m->val[j];
            a[i] = m->answer[j];
        }
        free(m->key);
        free(m->val);
        free(m->answer);
        m->key = k;
        m->val = v;
        m->answer = a;
        m->cap = cap;
    }
    i = mq_memo_probe(m->key, m->cap, key);
    if (m->key[i] != NULL) {
        free(key);
        return m->val[i];
    }
    m->answer[i] = mq_answer(m->ctx, set);
    r = mq_answer_here(&m->answer[i]);
    m->key[i] = key;
    m->val[i] = r;
    m->used++;
    return r;
}

bool media_query_memo_holds(MediaQueryMemo *m, JSContext *ctx)
{
    const MqPlace here = mq_place(ctx);
    const bool same = mq_place_same(&here, &m->place);
    bool holds = true;

    for (size_t i = 0; i < m->cap; i++) {
        if (m->key[i] == NULL) continue;
        if (!same) {
            MediaQuerySet *set = media_query_parse(m->key[i]);

            DCHECK(set != NULL, "a media query list's serialization does not parse");
            free(m->answer[i].question);
            m->answer[i] = mq_answer(ctx, set);
            media_query_free(set);
        }
        holds = holds && mq_answer_here(&m->answer[i]) == m->val[i];
        if (same && !holds) break;
    }
    m->place = here;
    return holds;
}

uint64_t media_query_memo_digest(const MediaQueryMemo *m)
{
    uint64_t sum = 0;

    for (size_t i = 0; i < m->cap; i++) {
        uint64_t h = 0xcbf29ce484222325ull;

        if (m->key[i] == NULL) continue;
        for (const char *p = m->key[i]; *p; p++) h = (h ^ (unsigned char)*p) * 0x100000001b3ull;
        sum += (h ^ (m->val[i] ? 1 : 2)) * 0x9e3779b97f4a7c15ull;
    }
    return sum;
}

void media_query_memo_close(MediaQueryMemo *m)
{
    size_t i;

    DCHECK(m != NULL, "a media query memo was closed through nothing");
    for (i = 0; i < m->cap; i++) {
        free(m->key[i]);
        free(m->answer[i].question);
    }
    free(m->key);
    free(m->val);
    free(m->answer);
    free(m);
}
