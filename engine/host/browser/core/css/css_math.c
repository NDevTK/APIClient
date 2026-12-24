/* CSS Values and Units 4 §10 "Mathematical Expressions". See css_math.h for why this is a component, what
 * lexbor supplied and what is ported, why the type algebra is not arithmetic on numbers, and where §10.10.1's
 * simplification stops. */
#include <ctype.h>
#include <math.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/css/math/parse.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/css/css_dimension.h"
#include "core/css/css_length.h"
#include "core/css/css_math.h"
#include "core/css/css_value_parse.h"
#include "core/layout/layout_job.h"   /* layout_job_commit_begin */
#include "core/realm.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */


/* ---- what a calculation has simplified to (see css_math.h) ----------------------------------------------- */

/* §10.10's calc-operator nodes and the function node, kept where §10.10.1 stops. */
typedef enum { MTH_NODE_SUM, MTH_NODE_NEGATE, MTH_NODE_PRODUCT, MTH_NODE_INVERT, MTH_NODE_FUNCTION } MthNodeOp;

/* A simplified calculation: a Sum of at most two numeric terms, or (`node`) an operator node over such values.
   `num_term` records that the Sum has a non-percentage term even when its number is zero, which §10.13's
   serialization of a node's operands reads (`min(50%, 200px)` against `min(50% + 0px, 200px)`). */
typedef struct {
    lxb_css_math_type_t  type;
    CssPx                num;      /* the non-percentage term, in §5.4.1's canonical unit for `type` */
    double               pct;      /* the `<percentage>` term, as a number of percent */
    bool                 pct_term; /* §10.10.1: a zero-valued Sum term is not removable, so this is not `pct != 0` */
    bool                 num_term;
    /* Non-empty only at specified-value time: `num` is in this relative `<length>` unit, lowercased, because
       §10.10.1 converts a dimension to its canonical unit only "if there is enough information available". */
    char                 unit[8];
    /* §10.10.1 cannot run this function's operation yet (a Min whose children "might resolve against a
       negative basis"), so mth_function_apply keeps it as a node; no value leaves that function carrying it. */
    bool                 live;
    struct CssMathTree  *node;     /* non-NULL: the value is this operator node; the four fields above unused */
} MthVal;

static MthVal mth_val(lxb_css_math_type_t type, double n)
{
    MthVal v;

    v.type = type;
    v.num = css_px(n);
    v.pct = 0.0;
    v.pct_term = false;
    v.num_term = true;
    v.unit[0] = '\0';
    v.live = false;
    v.node = NULL;
    return v;
}

/* ---- §10.10.1's simplification over lexbor's calculation tree (lexbor/css/math/parse.h) ------------------ */

typedef struct {
    const CssMathResolver *res;
    /* Every operator node this simplification made, freed when it ends; a tree that survives it is interned
       first. */
    struct CssMathTree    *arena;
    /* The specified value is asked for: a relative length keeps its unit (MthVal.unit). */
    bool                   specified;
} Mth;

/* An operator node: a Sum or Product over `n` children, a Negate or Invert over one, or a math function over
   its arguments in order (`fn`, its rounding strategy and its `none` arms). Each child is a simplified Sum of
   numeric terms or another node. A simplification's nodes are owned by its arena (`arena_next`); an interned
   tree's by its realm's table, children included. */
struct CssMathTree {
    MthNodeOp               op;
    lxb_css_math_type_t     type;
    MthVal                 *kid;
    unsigned                n;
    lxb_css_math_function_t fn;
    lxb_css_math_rounding_t how;
    bool                    none[3];
    JSContext              *realm;        /* an interned tree's owning realm; NULL in an arena */
    struct CssMathTree     *arena_next;
};

struct MthFn;
static MthVal mth_node(Mth *m, MthNodeOp op, lxb_css_math_type_t type, const MthVal *kids, unsigned n,
                       const struct MthFn *fn);

/* §10.10.1's "express the resulting numeric value in the appropriate canonical unit", for the four families
   whose conversion is an exact ratio (§7.1 deg, §7.2 s, §7.3 hz, §7.4 dppx). §6's `<length>` is the caller's
   (see css_math.h). */
static CssPx mth_canonical(const Mth *m, lxb_css_math_base_t base, double n, const char *unit, size_t len)
{
    double out = 0.0;

    switch (base) {
    case LXB_CSS_MATH_BASE_LENGTH:     return m->res->length_px(m->res->ctx, n, unit, len);
    case LXB_CSS_MATH_BASE_ANGLE:      if (css_angle_deg(unit, len, n, &out))     return css_px(out); break;
    case LXB_CSS_MATH_BASE_TIME:       if (css_time_s(unit, len, n, &out))        return css_px(out); break;
    case LXB_CSS_MATH_BASE_FREQUENCY:  if (css_frequency_hz(unit, len, n, &out))  return css_px(out); break;
    case LXB_CSS_MATH_BASE_RESOLUTION: if (css_resolution_dppx(unit, len, n, &out)) return css_px(out); break;
    case LXB_CSS_MATH_BASE_FLEX:
        DFAIL("a valid math function holds a `<flex>` leaf and this engine has no grid track sizer to give it a "
              "number. css-grid-2 §7.2.4 'Flexible Lengths: the fr unit' makes `1fr` \"a fraction of the "
              "leftover space in the grid container\", so its value exists only inside css-grid-2 §12 'Grid "
              "Sizing'. Build that track sizing algorithm and resolve an `fr` from the free space it computes");
        return css_px(0.0);
    case LXB_CSS_MATH_BASE_PERCENT:
    case LXB_CSS_MATH_BASE__LAST_ENTRY:
        DFAIL("a `<percentage>` reached the dimension canonical-unit conversion; lexbor's tree keeps a "
              "percentage as its own leaf kind, which carries no unit");
        break;
    }
    DFAIL("a dimension whose unit lexbor's unit registry puts in one of css-values-4 §7's families has no "
          "ratio to that family's canonical unit in core/css/css_dimension.h: the registry gained a unit its "
          "conversion lacks; add the ratio there");
    return css_px(0.0);
}

/* The base type a dimension leaf's type names: lexbor types it «[ base → 1 ]» from its unit's registry row. */
static lxb_css_math_base_t mth_leaf_base(const lxb_css_math_node_t *leaf)
{
    unsigned i;

    for (i = 0; i < LXB_CSS_MATH_BASE__LAST_ENTRY; i++)
        if (lxb_css_math_type_only(&leaf->type, (lxb_css_math_base_t)i)) return (lxb_css_math_base_t)i;
    DFAIL("a dimension leaf of a valid calculation tree has a type that is not one base type to the power one");
    return LXB_CSS_MATH_BASE_LENGTH;
}

/* §10.10.1's first steps over one leaf: a dimension is converted to its canonical unit where the information is
   available, and a percentage stays a percentage term, because css-values-4 §10.11 says "Where percentages
   are not resolved at computed-value time, they are not resolved in math functions". */
static MthVal mth_leaf(const Mth *m, const lxb_css_math_node_t *leaf)
{
    MthVal out = mth_val(leaf->type, 0.0);
    const char *unit;
    size_t i, len;
    double px;

    switch (leaf->kind) {
    case LXB_CSS_MATH_NODE_NUMBER:
        out.num = css_px(leaf->number);
        return out;
    case LXB_CSS_MATH_NODE_PERCENTAGE:
        out.pct = leaf->number;
        out.pct_term = true;
        out.num_term = false;
        return out;
    case LXB_CSS_MATH_NODE_NONE:
        return out;
    case LXB_CSS_MATH_NODE_CHANNEL:
        CHECK(m->res->channel != NULL, "a channel keyword was evaluated with no origin colour; lexbor reads one only in a "
                                       "relative colour, whose reader gives its channels");
        out.num = css_px(m->res->channel[leaf->channel]);
        return out;
    case LXB_CSS_MATH_NODE_DIMENSION:
        break;
    default:
        DFAIL("an operator node of lexbor's calculation tree was read as a leaf");
        return out;
    }
    DCHECK(leaf->unit != NULL, "a dimension leaf whose unit names no base type reached simplification; its type "
                               "is failure, which §10.9 makes invalid before any value is asked");
    unit = (const char *)leaf->unit->name;
    len = leaf->unit->length;
    if (m->specified && mth_leaf_base(leaf) == LXB_CSS_MATH_BASE_LENGTH) {
        if (css_length_absolute_px(unit, len, leaf->number, &px)) {
            out.num = css_px(px);
            return out;
        }
        DCHECK(len < sizeof out.unit, "a `<length>` unit outgrew MthVal's unit field; §6's longest is five bytes");
        for (i = 0; i < len; i++) out.unit[i] = (char)tolower((unsigned char)unit[i]);
        out.unit[len] = '\0';
        out.num = css_px(leaf->number);
        return out;
    }
    out.num = mth_canonical(m, mth_leaf_base(leaf), leaf->number, unit, len);
    return out;
}

/* ---- §10.10.1's operator reductions ---------------------------------------------------------------------- */

/* §10.10.1's Sum: "For each set of root's children that are numeric values with identical units, remove those
   children and replace them with a single numeric value containing the sum of the removed nodes." Once the
   TYPES have added, both operands are the same type and both terms are addable in that type's canonical unit —
   which is why the type check is the whole of the validity question and the arithmetic below has none. */
static void mth_add(Mth *m, const MthVal *a, const MthVal *b, MthVal *out)
{
    if (a->node != NULL || b->node != NULL || strcmp(a->unit, b->unit) != 0) {
        MthVal kids[2] = { *a, *b };

        *out = mth_node(m, MTH_NODE_SUM, lxb_css_math_type_added(&a->type, &b->type), kids, 2, NULL);
        return;
    }
    out->type = lxb_css_math_type_added(&a->type, &b->type);
    out->num = css_px_add(a->num, b->num);
    out->pct = a->pct + b->pct;
    out->pct_term = a->pct_term || b->pct_term;
    out->num_term = a->num_term || b->num_term;
    memcpy(out->unit, a->unit, sizeof out->unit);
    out->live = a->live || b->live;
    out->node = NULL;
}

/* §10.10.1's Negate over an already-simplified Sum: "If root's child is a numeric value, return an equivalent
   numeric value, but with the value negated (0 - value)", applied to each surviving term. */
static MthVal mth_negate(Mth *m, const MthVal *a)
{
    MthVal out = *a;

    if (a->node != NULL && a->node->op == MTH_NODE_SUM) {
        /* §10.10.1's Negate over a Sum: "Return a Sum node with negated grandchildren as its children". */
        const struct CssMathTree *sum = a->node;
        MthVal *neg = lexbor_malloc(sum->n * sizeof *neg);
        unsigned i;

        CHECK(neg != NULL, "css_math: OOM negating a calculation node's children");
        for (i = 0; i < sum->n; i++) neg[i] = mth_negate(m, &sum->kid[i]);
        out = mth_node(m, MTH_NODE_SUM, a->type, neg, sum->n, NULL);
        free(neg);
        return out;
    }
    if (a->node != NULL) return mth_node(m, MTH_NODE_NEGATE, a->type, a, 1, NULL);
    out.num = css_px_sub(css_px(0.0), a->num);
    out.pct = 0.0 - a->pct;
    return out;
}

/* §10.10.1's Product. The two arms that reduce are that section's own: its last Product rule ("If root
   contains only numeric values and/or Invert nodes containing numeric values, and multiplying the types ...")
   and the rule above it ("If root contains only two children, one of which is a number ... and the other of
   which is a Sum whose children are all numeric values, multiply all of the Sum's children by the number").
   Anything else leaves a live Product node. */
static void mth_multiply(Mth *m, const MthVal *a, const MthVal *b, MthVal *out)
{
    lxb_css_math_type_t ty = lxb_css_math_type_multiplied(&a->type, &b->type);
    MthVal kids[2] = { *a, *b };

    /* A specified value keeps a product of two dimensions as written, as Chrome 159.0.8154.112 does (`calc(10px * 1em)`):
       their units have no one canonical unit to be folded into. */
    if (m->specified && a->node == NULL && b->node == NULL && !lxb_css_math_type_no_entries(&a->type) &&
        !lxb_css_math_type_no_entries(&b->type)) {
        *out = mth_node(m, MTH_NODE_PRODUCT, ty, kids, 2, NULL);
        return;
    }
    if (a->node != NULL || b->node != NULL) {
        const MthVal *sum = a->node != NULL ? a : b;
        const MthVal *k = a->node != NULL ? b : a;
        bool numeric = k->node == NULL && k->unit[0] == '\0' && !k->pct_term &&
                       lxb_css_math_type_no_entries(&k->type) &&
                       sum->node->op == MTH_NODE_SUM;
        unsigned i;

        for (i = 0; numeric && i < sum->node->n; i++)
            if (sum->node->kid[i].node != NULL) numeric = false;
        /* §10.10.1: "If root contains only two children, one of which is a number (not a percentage or
           dimension) and the other of which is a Sum whose children are all numeric values, multiply all of
           the Sum's children by the number, then return the Sum." */
        if (numeric) {
            MthVal *scaled = lexbor_malloc(sum->node->n * sizeof *scaled);

            CHECK(scaled != NULL, "css_math: OOM distributing a number over a Sum");
            for (i = 0; i < sum->node->n; i++) mth_multiply(m, &sum->node->kid[i], k, &scaled[i]);
            *out = mth_node(m, MTH_NODE_SUM, ty, scaled, sum->node->n, NULL);
            free(scaled);
            return;
        }
        *out = mth_node(m, MTH_NODE_PRODUCT, ty, kids, 2, NULL);
        return;
    }
    /* A relative length times a plain number keeps its unit (§10.10.1's number-times-Sum rule); with anything
       else the product waits for the unit's value. */
    if (a->unit[0] != '\0' || b->unit[0] != '\0') {
        const MthVal *d = a->unit[0] != '\0' ? a : b;
        const MthVal *k = a->unit[0] != '\0' ? b : a;

        if (k->unit[0] == '\0' && !k->pct_term && lxb_css_math_type_no_entries(&k->type)) {
            *out = *d;
            out->type = ty;
            out->num = css_px_mul(d->num, k->num);
            out->live = a->live || b->live;
            return;
        }
        *out = mth_node(m, MTH_NODE_PRODUCT, ty, kids, 2, NULL);
        return;
    }
    out->type = ty;
    out->live = a->live || b->live;
    out->node = NULL;
    out->num_term = true;
    out->unit[0] = '\0';
    if (!a->pct_term && !b->pct_term) {
        out->num = css_px_mul(a->num, b->num);
        out->pct = 0.0;
        out->pct_term = false;
        return;
    }
    /* The percentage-carrying operand keeps its shape only when the other is a pure `<number>` with no surviving
       percentage of its own — which is exactly §10.10.1's number-times-Sum rule. Both operands' environment
       facts reach the result, because a `calc(2 * 50%)` whose 2 came from `100vw / 50px` is a function of the
       viewport as much as any term that still spells a unit. */
    {
        const MthVal *sum = a->pct_term ? a : b;
        const MthVal *k   = a->pct_term ? b : a;

        if (!k->pct_term && lxb_css_math_type_no_entries(&k->type)) {
            out->num = css_px_mul(sum->num, k->num);
            out->pct = sum->pct * k->num.px;
            out->pct_term = true;
            out->num_term = sum->num_term;
            return;
        }
    }
    /* Anything else is a live Product node, which the used-value simplification runs once its percentages
       have a basis. */
    *out = mth_node(m, MTH_NODE_PRODUCT, ty, kids, 2, NULL);
}

/* A function's result value: css_length.h's atom for the function `name` (`nlen` bytes, the notation as written)
   over `args`, with `qual` naming what else picks the function (a strategy, an argument's unit) or NULL. It
   carries every operand's facts, the union a sum carries, for the reason css_length.h gives for `css_px_max`. */
static CssPx mth_atom(const char *name, size_t nlen, const char *qual, const CssPx *args, int nargs, double px)
{
    char op[64];
    int w = snprintf(op, sizeof op, "%.*s%s%s", (int)nlen, name, qual ? ":" : "", qual ? qual : "");

    DCHECK(w > 0 && (size_t)w < sizeof op, "a math function's atom name outgrew its buffer");
    return css_px_atom(op, args, nargs, px);
}

/* §10.10.1's Invert: "If root's child is a number (not a percentage or dimension) return the reciprocal of the
   child's value". Any other child leaves a live Invert node, which a Product over it then keeps. */
static MthVal mth_invert(Mth *m, const MthVal *b)
{
    MthVal inv = *b;

    inv.type = lxb_css_math_type_invert(&b->type);
    if (b->pct_term || b->node != NULL || (m->specified && !lxb_css_math_type_no_entries(&b->type)))
        return mth_node(m, MTH_NODE_INVERT, inv.type, b, 1, NULL);
    /* The reciprocal is taken raw and not through `css_px_div`, which asserts a non-zero divisor: §10.9.2
       defines division by zero ("Dividing a value by zero produces either +∞ or −∞, according to the standard
       sign rules"). The environment facts still ride the operand. */
    inv.num = mth_atom("inv", 3, NULL, &b->num, 1, 1.0 / b->num.px);
    inv.pct = 0.0;
    inv.pct_term = false;
    return inv;
}

/* ---- §10.2 to §10.6's functions ------------------------------------------------------------------------- */

/* §10.5.1's note: "NaN is 'infectious' in every function, forcing the function to return NaN if any argument
   calculation is NaN." Asked before every ordering and every libm call, because C's own library does not have
   that property (`Math.hypot(Infinity, NaN)` is the example the note itself gives). */
static bool mth_is_nan(const MthVal *v) { return v->num.px != v->num.px; }

/* §10.3's round(), with §10.3.1 "Argument Ranges"'s degenerate cases first because that section says they come
   first ("If A is infinite but B is finite, the result is the same infinity"). */
static double mth_round_value(lxb_css_math_rounding_t how, double a, double b)
{
    double lower, upper, c1, c2;

    if (a != a || b != b) return NAN;
    if (b == 0.0) return NAN;                              /* §10.3.1: "if B is 0, the result is NaN" */
    if (isinf(a) && isinf(b)) return NAN;                  /* "If A and B are both infinite, the result is NaN" */
    if (isinf(a)) return a;                                /* "the result is the same infinity" */
    if (isinf(b)) {
        /* §10.3.1's table for a finite A and an infinite B, which depends on the strategy and the sign of A. */
        switch (how) {
        case LXB_CSS_MATH_ROUNDING_UP:
            if (a > 0.0) return INFINITY;
            return (a == 0.0 && !signbit(a)) ? 0.0 : -0.0;
        case LXB_CSS_MATH_ROUNDING_DOWN:
            if (a < 0.0) return -INFINITY;
            return (a == 0.0 && signbit(a)) ? -0.0 : 0.0;
        default:
            /* nearest and to-zero: "If A is positive or 0⁺, return 0⁺. Otherwise, return 0⁻." `line-width` is
               not in §10.3.1's table; it is `nearest` with a zero excluded, and no non-zero multiple of an
               infinite B exists, so it lands on the same answer. */
            return (a > 0.0 || (a == 0.0 && !signbit(a))) ? 0.0 : -0.0;
        }
    }
    /* §10.3: "If A is exactly equal to an integer multiple of B, round() resolves to A exactly (preserving
       whether A is 0⁻ or 0⁺, if relevant)." */
    if (fmod(a, b) == 0.0) return a;
    /* "there are two integer multiples of B that are potentially 'closest' to A, lower B which is closer to −∞
       and upper B which is closer to +∞" — derived from both roundings of the quotient so a NEGATIVE B cannot
       swap them. */
    c1 = floor(a / b) * b;
    c2 = ceil(a / b) * b;
    lower = c1 < c2 ? c1 : c2;
    upper = c1 < c2 ? c2 : c1;
    /* "If lower B would be zero, it is specifically equal to 0⁺; if upper B would be zero, it is specifically
       equal to 0⁻." Written through `fabs` rather than as an assignment of the literal, because `x = 0.0` after
       `x == 0.0` reads to a compiler as a no-op while the two zeroes differ in exactly the bit this line is
       about — and §10.9.2 makes that bit observable (`calc(1 / (-5 * 0))` is −∞ and `calc(1 / (5 * 0))` is +∞). */
    if (lower == 0.0) lower = fabs(lower);
    if (upper == 0.0) upper = -fabs(upper);
    switch (how) {
    case LXB_CSS_MATH_ROUNDING_UP:      return upper;
    case LXB_CSS_MATH_ROUNDING_DOWN:    return lower;
    case LXB_CSS_MATH_ROUNDING_TO_ZERO: return fabs(lower) <= fabs(upper) ? lower : upper;
    case LXB_CSS_MATH_ROUNDING_LINE_WIDTH:
        /* "if one of lower B or upper B is zero, the non-zero one is chosen" — the snap itself is applied by
           the caller, which is the half that needs a device pixel and therefore a realm. */
        if (lower == 0.0) return upper;
        if (upper == 0.0) return lower;
        break;
    case LXB_CSS_MATH_ROUNDING_NEAREST: break;
    case LXB_CSS_MATH_ROUNDING__LAST_ENTRY:
        DFAIL("a rounding strategy outside §10.8's five reached round()'s value");
        break;
    }
    /* nearest: "Choose whichever of lower B and upper B that has the smallest absolute difference from A. If
       both have an equal difference (A is exactly between the two values), choose upper B." */
    return (a - lower) < (upper - a) ? lower : upper;
}

/* §10.3's mod(): "the value of the function is equal to the value of A shifted by the integer multiple of B
   that brings the value between zero and B", which guarantees the result "will either be zero or share the
   sign of B, not A". */
static double mth_mod_value(double a, double b)
{
    double r;

    if (a != a || b != b) return NAN;
    if (b == 0.0 || isinf(a)) return NAN;             /* §10.3.1's two shared NaN cases */
    /* §10.3.1: "In mod(A, B) only, if B is infinite and A has opposite sign to B (including an oppositely-
       signed zero), the result is NaN." Every other infinite-B case "just returns A immediately". */
    if (isinf(b)) return (signbit(a) != signbit(b)) ? NAN : a;
    r = fmod(a, b);
    if (r != 0.0 && signbit(r) != signbit(b)) r += b;
    return r;
}

/* §10.3's rem(), which "chooses the integer multiple of B that puts the value between zero and -B, avoiding
   changing the sign of the value" — which is C's own `fmod`. */
static double mth_rem_value(double a, double b)
{
    if (a != a || b != b) return NAN;
    if (b == 0.0 || isinf(a)) return NAN;
    if (isinf(b)) return a;
    return fmod(a, b);
}

/* §10.4's sin/cos/tan, "interpreting the result of their argument as radians". An `<angle>` operand has been
   canonicalized to DEGREES (§7.1: "All <angle> units are compatible, and deg is their canonical unit"), so the
   conversion is here and the argument's own type says whether it is needed. */
static double mth_to_radians(const MthVal *a, bool is_angle)
{
    return is_angle ? a->num.px * LXB_CSS_MATH_PI / 180.0 : a->num.px;
}

/* §10.5's pow(), with §10.5.1's tables. C's `pow` IS IEEE-754 `pow` and agrees with every row of them; what it
   does not have is §10.5.1's note that NaN is infectious, which is where `pow(NaN, 0)`, `pow(1, ∞)` and
   `pow(-1, ∞)` diverge — JS answers 1 for all three and CSS answers NaN. */
static double mth_pow_value(double a, double b)
{
    if (a != a || b != b) return NAN;
    if ((a == 1.0 || a == -1.0) && isinf(b)) return NAN;
    return pow(a, b);
}

/* §10.5's log(A, B?), with §10.5.1's cases. C has no base-B logarithm and a quotient of logarithms answers an
   infinity where §10.5.1 wants NaN, so the guards are the spec's own words. */
static double mth_log_value(double a, double b, bool have_b)
{
    if (a != a || (have_b && b != b)) return NAN;
    if (have_b && (b < 0.0 || b == 1.0)) return NAN;   /* "if B is 1 or negative, the result is NaN" */
    if (a < 0.0) return NAN;                           /* "If A is negative, the result is NaN" */
    if (a == 0.0) return -INFINITY;                    /* "If A is 0⁺ or 0⁻, the result is −∞" */
    if (a == 1.0) return 0.0;                          /* "If A is 1, the result is 0⁺" */
    if (isinf(a)) return INFINITY;                     /* "If A is +∞, the result is +∞" */
    return have_b ? log(a) / log(b) : log(a);
}

/* ---- the math functions' values ---------------------------------------------------------------------- */

/* One math function node of lexbor's tree being simplified: its notation, round()'s strategy, its arguments'
   values in order (`arg`, borrowed), and which of clamp()'s arguments are `none`. */
typedef struct MthFn {
    lxb_css_math_function_t fn;
    lxb_css_math_rounding_t how;
    const MthVal           *arg;
    unsigned                n;
    bool                    none[3];
} MthFn;

/* ---- §10.10's calculation tree, where §10.10.1 stops ------------------------------------------------------ */

static void mth_kids_push(MthVal **v, unsigned *n, unsigned *cap, MthVal x)
{
    if (*n == *cap) {
        unsigned c = *cap ? 2 * *cap : 4;
        MthVal *grown = lexbor_realloc(*v, c * sizeof *grown);

        CHECK(grown != NULL, "css_math: OOM keeping a calculation node's children");
        *v = grown;
        *cap = c;
    }
    (*v)[(*n)++] = x;
}

/* §10.10.1's operator node `op` over `kids`, in the arena: a Sum's and a Product's children that are the same
   operation are replaced by their children ("For each of root's children that are Sum nodes, replace them with
   their children", and the Product rule's twin), a Sum's numeric children are combined into one ("For each set
   of root's children that are numeric values with identical units ... a single numeric value containing the
   sum"), a Negate of a Negate is its grandchild, and a node left with one child is that child. */
static MthVal mth_node(Mth *m, MthNodeOp op, lxb_css_math_type_t type, const MthVal *kids, unsigned n, const MthFn *fn)
{
    struct CssMathTree *t;
    MthVal *v = NULL, out;
    unsigned cnt = 0, cap = 0, i, j;
    int linear = -1;

    if (op == MTH_NODE_NEGATE && kids[0].node != NULL && kids[0].node->op == MTH_NODE_NEGATE)
        return kids[0].node->kid[0];
    for (i = 0; i < n; i++) {
        const struct CssMathTree *k = kids[i].node;

        if ((op == MTH_NODE_SUM || op == MTH_NODE_PRODUCT) && k != NULL && k->op == op) {
            for (j = 0; j < k->n; j++) mth_kids_push(&v, &cnt, &cap, k->kid[j]);
            continue;
        }
        mth_kids_push(&v, &cnt, &cap, kids[i]);
    }
    if (op == MTH_NODE_SUM) {
        unsigned w = 0;

        for (i = 0; i < cnt; i++) {
            linear = -1;
            for (j = 0; v[i].node == NULL && j < w && linear < 0; j++)
                if (v[j].node == NULL && strcmp(v[j].unit, v[i].unit) == 0) linear = (int)j;
            if (linear >= 0) {
                MthVal sum;

                mth_add(m, &v[linear], &v[i], &sum);
                v[linear] = sum;
                continue;
            }
            v[w++] = v[i];
        }
        cnt = w;
    }
    if (cnt == 1 && (op == MTH_NODE_SUM || op == MTH_NODE_PRODUCT)) {
        out = v[0];
        free(v);
        return out;
    }
    t = lexbor_calloc(1, sizeof *t);
    CHECK(t != NULL, "css_math: OOM making a calculation node");
    t->op = op;
    t->type = type;
    t->kid = v;
    t->n = cnt;
    if (fn != NULL) {
        t->fn = fn->fn;
        t->how = fn->how;
        memcpy(t->none, fn->none, sizeof t->none);
    }
    t->arena_next = m->arena;
    m->arena = t;
    out = mth_val(type, 0.0);
    out.node = t;
    return out;
}

static void mth_tree_free(struct CssMathTree *t)
{
    unsigned i;

    for (i = 0; i < t->n; i++)
        if (t->kid[i].node != NULL && t->realm != NULL) mth_tree_free(t->kid[i].node);
    free(t->kid);
    free(t);
}

/* mth_variadic's value over its `n` operands. */
static CssPx mth_variadic_result(int kind, const CssPx *args, int n, bool saw_nan, bool saw_inf, double fold,
                                 CssPx best)
{
    /* §10.5.1: "In hypot(A, …), if any of the inputs are infinite, the result is +∞" — after the NaN rule, which
       §10.5.1's note makes strictly stronger ("Math.hypot(Infinity, NaN) will return Infinity" is named there as
       the JS behavior CSS does not share). */
    if (kind == 2) return mth_atom("hypot", 5, NULL, args, n, saw_nan ? NAN : (saw_inf ? INFINITY : sqrt(fold)));
    if (saw_nan) return mth_atom(kind == 0 ? "min" : "max", 3, NULL, args, n, NAN);
    return best;
}

/* §10.2's min()/max() and §10.5's hypot(), which share one shape: "one or more comma-separated calculations"
   and a fold over the values. `kind` is 0 for min, 1 for max, 2 for hypot. */
static void mth_variadic(int kind, const MthVal *argv, unsigned argc, MthVal *out)
{
    unsigned n;
    bool saw_nan = false, saw_inf = false, any_pct = false;
    double fold = 0.0;
    CssPx best = css_px(0.0), *args;

    DCHECK(argc > 0, "a variadic math function was folded with no arguments; §10.8 gives min(), max() and hypot() "
                     "a `<calc-sum>#` argument, whose `#` has no zero-length arm");
    args = lexbor_malloc(argc * sizeof *args);
    CHECK(args != NULL, "css_math: OOM keeping a math function's operands");
    for (n = 0; n < argc; n++) {
        const MthVal *a = &argv[n];

        if (a->pct_term) any_pct = true;
        args[n] = a->num;
        if (mth_is_nan(a)) saw_nan = true;
        else if (isinf(a->num.px)) saw_inf = true;
        if (kind == 2) fold += a->num.px * a->num.px;
        /* §10.5.1's note makes NaN infectious in every function, so once one is seen no ordering is asked: the
           ordering asserts it never sees one, and `min(1px, calc(NaN * 1px))` is a page's own value. */
        else if (saw_nan) { /* the result below is superseded by §10.5.1's NaN */ }
        /* The length's own extreme, which keeps the winner's form where the facts' ranges decide it. */
        else if (n == 0) best = a->num;
        else best = kind == 0 ? css_px_min(best, a->num) : css_px_max(best, a->num);
    }
    *out = argv[0];
    /* §10.10.1: a percentage "will usually block simplification of the node ... This includes operations such
       as "min", since percentages might resolve against a negative basis". min()/max() of one argument are
       that section's "If root has only one child, return the child"; hypot() of one is an absolute value
       (§10.5), a sign question a percentage cannot answer either. */
    if (any_pct) {
        free(args);
        if (argc > 1 || kind == 2) out->live = true;
        return;
    }
    out->pct = 0.0;
    out->pct_term = false;
    out->num = mth_variadic_result(kind, args, (int)argc, saw_nan, saw_inf, fold, best);
    free(args);
}

/* §10.2's clamp(MIN, VAL, MAX), whose min/max arms may each be the keyword `none`: §10.8 gives it
   `clamp( [ <calc-sum> | none ], <calc-sum>, [ <calc-sum> | none ] )`. */
static void mth_clamp(const MthVal *arg, const bool *none, MthVal *out)
{
    bool present[3] = { !none[0], !none[1], !none[2] };

    DCHECK(present[1], "clamp()'s central argument is `none`; §10.8 admits the keyword only first and third");
    *out = arg[1];
    /* §10.2: "clamp(MIN, VAL, MAX) ... represents exactly the same value as max(MIN, min(VAL, MAX))", so the
       minimum wins over the maximum when the two are in the wrong order ("clamp(100px, ..., 50px) will resolve
       to 100px, exceeding its stated 'max' value"). */
    if (arg[1].pct_term || (present[0] && arg[0].pct_term) || (present[2] && arg[2].pct_term)) {
        if (present[0] || present[2]) out->live = true;
        return;
    }
    {
        bool nan = mth_is_nan(&arg[1]);
        CssPx ops[3] = { arg[1].num }, v = arg[1].num;
        int nops = 1;

        /* §10.2's max(MIN, min(VAL, MAX)), over the lengths' own extremes and after §10.5.1's NaN. */
        if (present[2]) {
            ops[nops++] = arg[2].num;
            nan = nan || mth_is_nan(&arg[2]);
            if (!nan) v = css_px_min(v, arg[2].num);
        }
        if (present[0]) {
            ops[nops++] = arg[0].num;
            nan = nan || mth_is_nan(&arg[0]);
            if (!nan) v = css_px_max(arg[0].num, v);
        }
        out->num = nan ? mth_atom("clamp", 5, NULL, ops, nops, NAN) : v;
        out->pct = 0.0;
        out->pct_term = false;
    }
}

/* §10.3's round(<rounding-strategy>?, A, B?). Which arguments may be omitted is §10.3's type rule, which lexbor
   answers as failure, so a tree reaching here satisfies it. */
static void mth_round(Mth *m, lxb_css_math_rounding_t how, const MthVal *argv, unsigned argc, MthVal *out)
{
    MthVal a = argv[0];
    MthVal b = argc == 2 ? argv[1] : mth_val(lxb_css_math_type_number(), 0.0);
    bool have_b = argc == 2;

    *out = a;
    if (a.pct_term || (have_b && b.pct_term)) {
        out->live = true;
        return;
    }
    /* §10.3's `line-width` strategy: "If B is omitted, A is snapped as a line width", and otherwise "the final
       result is snapped as a line width", by §6's snap a length as a line width. The snap is over the device
       pixel, which core/frame/viewport.h makes a per-realm environment fact, so only this production needs a
       realm. */
    if (how == LXB_CSS_MATH_ROUNDING_LINE_WIDTH && m->res->realm == NULL)
        DFAIL("`round(line-width, ...)` was evaluated through a resolver carrying no realm. css-values-4 §10.3 "
              "'Stepped Value Functions: round(), mod(), and rem()' ends that strategy in css-values-4 §6's "
              "snap a length as a line width, which is defined over the device pixel, a per-realm environment "
              "fact. Give the CssMathResolver the realm whose document this declaration belongs to, which every "
              "caller inside a cascade already holds");
    if (how == LXB_CSS_MATH_ROUNDING_LINE_WIDTH && !have_b) {
        out->num = css_length_snap_line_width(m->res->realm, a.num);
    } else {
        CssPx ab[2] = { a.num, b.num };
        char qual[16];

        snprintf(qual, sizeof qual, "%d", (int)how);
        out->num = mth_atom("round", 5, qual, ab, have_b ? 2 : 1,
                            mth_round_value(how, a.num.px, have_b ? b.num.px : 1.0));
        if (how == LXB_CSS_MATH_ROUNDING_LINE_WIDTH) out->num = css_length_snap_line_width(m->res->realm, out->num);
    }
    out->pct = 0.0;
    out->pct_term = false;
}

/* The value of math function `fn` over its arguments' simplified values, whose §10.9 type is `type`. lexbor's
   tree has typed every function, its argument constraints included, and only a valid tree is simplified, so
   each arm computes a value and never refuses. A percentage argument leaves `live` set where the operation
   needs the basis first. */
static void mth_function_value(Mth *m, const MthFn *fn, const lxb_css_math_type_t *type, MthVal *out)
{
    const MthVal *arg = fn->arg;
    size_t nlen;
    const char *name = (const char *)lxb_css_math_function_name(fn->fn, &nlen);
    bool have_b = fn->n == 2;
    double v, r;

    switch (fn->fn) {
    case LXB_CSS_MATH_FUNCTION_MIN:   mth_variadic(0, arg, fn->n, out); break;
    case LXB_CSS_MATH_FUNCTION_MAX:   mth_variadic(1, arg, fn->n, out); break;
    case LXB_CSS_MATH_FUNCTION_HYPOT: mth_variadic(2, arg, fn->n, out); break;
    case LXB_CSS_MATH_FUNCTION_CLAMP: mth_clamp(arg, fn->none, out); break;
    case LXB_CSS_MATH_FUNCTION_ROUND: mth_round(m, fn->how, arg, fn->n, out); break;
    case LXB_CSS_MATH_FUNCTION_MOD:
    case LXB_CSS_MATH_FUNCTION_REM:
    case LXB_CSS_MATH_FUNCTION_ATAN2:
    case LXB_CSS_MATH_FUNCTION_POW:
    case LXB_CSS_MATH_FUNCTION_LOG:
        *out = arg[0];
        if (arg[0].pct_term || (have_b && arg[1].pct_term)) { out->live = true; break; }
        {
            CssPx ab[2] = { arg[0].num, have_b ? arg[1].num : css_px(0.0) };
            double a = arg[0].num.px, b = ab[1].px;

            /* §10.3's mod()/rem(), §10.4's atan2() (whose §10.4.1 table is C's own `atan2`, in §7.1's canonical
               `deg`), and §10.5's pow()/log() with §10.5.1's cases. */
            if (fn->fn == LXB_CSS_MATH_FUNCTION_MOD) r = mth_mod_value(a, b);
            else if (fn->fn == LXB_CSS_MATH_FUNCTION_REM) r = mth_rem_value(a, b);
            else if (fn->fn == LXB_CSS_MATH_FUNCTION_ATAN2) r = (a != a || b != b) ? NAN : atan2(a, b) * 180.0 / LXB_CSS_MATH_PI;
            else if (fn->fn == LXB_CSS_MATH_FUNCTION_POW) r = mth_pow_value(a, b);
            else r = mth_log_value(a, b, have_b);
            out->num = mth_atom(name, nlen, NULL, ab, have_b ? 2 : 1, r);
        }
        out->pct = 0.0;
        out->pct_term = false;
        break;
    case LXB_CSS_MATH_FUNCTION_SIN:
    case LXB_CSS_MATH_FUNCTION_COS:
    case LXB_CSS_MATH_FUNCTION_TAN: {
        /* §10.4: sin/cos/tan interpret "the result of their argument as radians"; an `<angle>` argument is in
           §7.1's canonical `deg`. §10.4.1: "if A is infinite, the result is NaN", which C's own functions give
           too; the guard keeps the rule where the reader looks for it. */
        bool is_angle = lxb_css_math_type_only(&arg[0].type, LXB_CSS_MATH_BASE_ANGLE);

        *out = arg[0];
        if (arg[0].pct_term) { out->live = true; break; }
        r = mth_to_radians(&arg[0], is_angle);
        if (r != r || isinf(r)) r = NAN;
        else if (fn->fn == LXB_CSS_MATH_FUNCTION_SIN) r = sin(r);
        else if (fn->fn == LXB_CSS_MATH_FUNCTION_COS) r = cos(r);
        else r = tan(r);
        out->num = mth_atom(name, nlen, is_angle ? "angle" : "number", &arg[0].num, 1, r);
        out->pct = 0.0;
        out->pct_term = false;
        break;
    }
    case LXB_CSS_MATH_FUNCTION_ASIN:
    case LXB_CSS_MATH_FUNCTION_ACOS:
    case LXB_CSS_MATH_FUNCTION_ATAN:
    case LXB_CSS_MATH_FUNCTION_SQRT:
    case LXB_CSS_MATH_FUNCTION_EXP:
    case LXB_CSS_MATH_FUNCTION_ABS:
    case LXB_CSS_MATH_FUNCTION_SIGN:
        *out = arg[0];
        /* §10.6's own note on abs() and sign(): "an expression like 10% might be positive or negative once it's
           resolved", so a surviving percentage blocks every one of these. */
        if (arg[0].pct_term) { out->live = true; break; }
        v = arg[0].num.px;
        switch (fn->fn) {
        /* §10.4: the arc functions' result is "a number of radians, representing an <angle>", in §7.1's `deg`;
           §10.4.1's |A| > 1 NaN and atan(±∞) = ±90deg are C's own. */
        case LXB_CSS_MATH_FUNCTION_ASIN: r = v != v ? NAN : asin(v) * 180.0 / LXB_CSS_MATH_PI; break;
        case LXB_CSS_MATH_FUNCTION_ACOS: r = v != v ? NAN : acos(v) * 180.0 / LXB_CSS_MATH_PI; break;
        case LXB_CSS_MATH_FUNCTION_ATAN: r = v != v ? NAN : atan(v) * 180.0 / LXB_CSS_MATH_PI; break;
        /* §10.5.1's sqrt() and exp() cases are IEEE-754's own, so C's functions unchanged. */
        case LXB_CSS_MATH_FUNCTION_SQRT: r = sqrt(v); break;
        case LXB_CSS_MATH_FUNCTION_EXP:  r = exp(v); break;
        case LXB_CSS_MATH_FUNCTION_ABS:  r = fabs(v); break;
        /* §10.6: "-1 if A's numeric value is negative, +1 if ... positive, 0⁺ if ... 0⁺, and 0⁻ if ... 0⁻". */
        case LXB_CSS_MATH_FUNCTION_SIGN: r = v != v ? NAN : v < 0.0 ? -1.0 : v > 0.0 ? 1.0 : signbit(v) ? -0.0 : 0.0;
                                         break;
        default:
            DFAIL("a math function outside the one-argument arm reached its inner dispatch");
            r = NAN;
        }
        out->num = mth_atom(name, nlen, NULL, &arg[0].num, 1, r);
        out->pct = 0.0;
        out->pct_term = false;
        break;
    case LXB_CSS_MATH_FUNCTION_CALC:
    case LXB_CSS_MATH_FUNCTION__UNDEF:
    case LXB_CSS_MATH_FUNCTION__LAST_ENTRY:
        DFAILF("math function %d reached the value dispatch; lexbor's tree makes calc() its argument and holds "
               "no other id", (int)fn->fn);
        *out = arg[0];
        break;
    }
    out->type = *type;
}

/* A math function over its arguments, or its operator node where §10.10.1 cannot run it yet: an argument that is
   itself a node ("If root is an operator node that's not one of the calc-operator nodes, and all of its
   calculation children are numeric values with enough information to compute the operation root represents,
   return the result"; a node child is not one), or an operation a percentage argument blocks. */
static void mth_function_apply(Mth *m, const MthFn *fn, const lxb_css_math_type_t *type, MthVal *out)
{
    bool live = false;
    const char *unit = NULL;
    unsigned i, first = 0;

    /* At specified-value time a function of relative lengths runs only when every argument is in one unit —
       then each is the same multiple of one unknown, and every function §10.8 defines over a `<length>` is
       homogeneous in it. Any other mix waits for the units' values, as a node. */
    for (i = 0; i < fn->n; i++) {
        if (i < 3 && fn->none[i]) continue;
        if (fn->arg[i].node != NULL) live = true;
        if (unit == NULL) { unit = fn->arg[i].unit; first = i; }
        else if (strcmp(unit, fn->arg[i].unit) != 0) live = true;
    }
    if (live) {
        *out = mth_node(m, MTH_NODE_FUNCTION, *type, fn->arg, fn->n, fn);
        return;
    }
    mth_function_value(m, fn, type, out);
    if (unit != NULL && unit[0] != '\0' && out->node == NULL) {
        bool same = true;

        for (i = 0; i < LXB_CSS_MATH_BASE__LAST_ENTRY; i++)
            if (out->type.exp[i] != fn->arg[first].type.exp[i]) same = false;
        /* A result of the arguments' own type is in their unit; sign() and atan2() answer a ratio. */
        if (same) memcpy(out->unit, fn->arg[first].unit, sizeof out->unit);
        else out->unit[0] = '\0';
    }
    if (out->live) *out = mth_node(m, MTH_NODE_FUNCTION, *type, fn->arg, fn->n, fn);
    else if (out->node == NULL && !out->pct_term) out->num_term = true;
}

/* ---- §10.10.1 over lexbor's tree, children before parents --------------------------------------------- */

/* One node of lexbor's tree being simplified, with the values of its first `next` children. */
typedef struct {
    const lxb_css_math_node_t *node;
    size_t                     next;
    MthVal                    *kid;   /* `node->length` long; owned */
} MthStep;

/* `node` simplified by §10.10.1, its children's simplified values being `kid`. A Sum folds its children with
   §10.10.1's Sum rule and a Product with its Product rule; a Negate and an Invert reduce where their child is a
   number. */
static MthVal mth_reduce(Mth *m, const lxb_css_math_node_t *node, const MthVal *kid)
{
    MthVal acc, out;
    MthFn fn;
    size_t i;

    DCHECK(!lxb_css_math_type_is_failure(&node->type),
           "a calculation tree node whose type is failure reached simplification; §10.9 carries a failure to "
           "the root, which makes the math function invalid before any value is asked of it");
    switch (node->kind) {
    case LXB_CSS_MATH_NODE_NUMBER:
    case LXB_CSS_MATH_NODE_PERCENTAGE:
    case LXB_CSS_MATH_NODE_DIMENSION:
    case LXB_CSS_MATH_NODE_NONE:
    case LXB_CSS_MATH_NODE_CHANNEL:
        return mth_leaf(m, node);
    case LXB_CSS_MATH_NODE_SUM:
    case LXB_CSS_MATH_NODE_PRODUCT:
        acc = kid[0];
        for (i = 1; i < node->length; i++) {
            if (node->kind == LXB_CSS_MATH_NODE_SUM) mth_add(m, &acc, &kid[i], &out);
            else mth_multiply(m, &acc, &kid[i], &out);
            acc = out;
        }
        return acc;
    case LXB_CSS_MATH_NODE_NEGATE:
        return mth_negate(m, &kid[0]);
    case LXB_CSS_MATH_NODE_INVERT:
        return mth_invert(m, &kid[0]);
    case LXB_CSS_MATH_NODE_FUNCTION:
        memset(&fn, 0, sizeof fn);
        fn.fn = node->function;
        fn.how = node->rounding;
        fn.arg = kid;
        fn.n = (unsigned)node->length;
        for (i = 0; i < node->length && i < 3; i++) fn.none[i] = node->child[i]->kind == LXB_CSS_MATH_NODE_NONE;
        mth_function_apply(m, &fn, &node->type, &out);
        return out;
    }
    DFAILF("lexbor's calculation tree holds node kind %d, outside lxb_css_math_node_kind_t", (int)node->kind);
    return mth_val(node->type, 0.0);
}

static void mth_step_push(MthStep **stack, size_t *n, size_t *cap, const lxb_css_math_node_t *node)
{
    MthStep *s;

    if (*n == *cap) {
        *cap = *cap ? 2 * *cap : 16;
        s = lexbor_realloc(*stack, *cap * sizeof *s);
        CHECK(s != NULL, "css_math: OOM growing a calculation tree's simplification stack");
        *stack = s;
    }
    s = &(*stack)[(*n)++];
    s->node = node;
    s->next = 0;
    s->kid = NULL;
    if (node->length != 0) {
        s->kid = lexbor_malloc(node->length * sizeof *s->kid);
        CHECK(s->kid != NULL, "css_math: OOM keeping a calculation node's simplified children");
    }
}

/* §10.10.1 over the valid tree `root`, walked on a heap stack, so the tree's depth costs no C stack. */
static MthVal mth_simplify(Mth *m, const lxb_css_math_node_t *root)
{
    MthStep *stack = NULL, *top;
    size_t n = 0, cap = 0;
    MthVal v;

    DCHECK(m->res != NULL, "a calculation tree was simplified with no resolver for its `<length>` leaves");
    mth_step_push(&stack, &n, &cap, root);
    for (;;) {
        top = &stack[n - 1];
        if (top->next < top->node->length) {
            mth_step_push(&stack, &n, &cap, top->node->child[top->next]);
            continue;
        }
        v = mth_reduce(m, top->node, top->kid);
        free(top->kid);
        if (--n == 0) {
            free(stack);
            return v;
        }
        top = &stack[n - 1];
        top->kid[top->next++] = v;
    }
}

/* Which of §10's questions a caller asks: §10.8's grammar alone, then §10.9's validity ("if the type is
   failure, the math function is invalid" and "If it can't match any of these, the math function is
   invalid"), or that last rule against the caller's production. One lexbor parse answers all three, so the
   rungs cannot drift apart; they nest within one calculation context (§10.9.1), and only there. */
typedef enum {
    MTH_GATE_SYNTAX = 0,   /* §10.8 alone */
    MTH_GATE_VALID,        /* ... and §10.9's validity */
    MTH_GATE_PRODUCTION    /* ... and §10.9's last rule against `want` */
} MthGate;

/* ---- the per-realm table of interned calculation trees --------------------------------------------------
   A computed value is copied freely (core/css/css_length.h's CssLength carries no destructor), so the tree it
   holds is immutable and interned: one copy per distinct tree per realm, keyed by its whole content, owned by
   the realm and freed with it. A tree's leaves name the realm's environment facts, which is why the realm and
   no wider scope owns it. */

typedef struct {
    char               **key;    /* open-addressed, a power of two long, at most half full; NULL is empty */
    struct CssMathTree **tree;   /* beside `key`; both OWNED */
    size_t               cap, n;
} MthTreeTable;

static JSClassID g_mth_tree_table_class;
static JSClassID g_mth_tree_table_slot;

/* Reached through JS_GetAnyOpaque: a realm's table is finalized with its context, after the agent's release
   (css_math_free) has given the class id back. */
static void mth_tree_table_finalizer(JSRuntime *rt, JSValue v)
{
    JSClassID id = 0;
    MthTreeTable *t = JS_GetAnyOpaque(v, &id);
    size_t i;

    (void)rt;
    DCHECK(t != NULL, "a realm's calculation tree table was finalized with no record — its one mint attaches "
                      "the record before anything can collect");
    for (i = 0; i < t->cap; i++) {
        if (t->key[i] == NULL) continue;
        free(t->key[i]);
        mth_tree_free(t->tree[i]);
    }
    free(t->key);
    free(t->tree);
    free(t);
}

static void mth_install_realm(JSContext *ctx)
{
    JSValue obj = JS_NewObjectClass(ctx, (int)g_mth_tree_table_class);
    MthTreeTable *t;

    CHECK(!JS_IsException(obj), "css_math: OOM creating a realm's calculation tree table");
    t = lexbor_calloc(1, sizeof *t);
    CHECK(t != NULL, "css_math: OOM creating a realm's calculation tree table");
    JS_SetOpaque(obj, t);
    realm_value_set(ctx, g_mth_tree_table_slot, obj);
}

void css_math_init(JSContext *ctx)
{
    JSClassDef def = { "CssMathTreeTable", .finalizer = mth_tree_table_finalizer };
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(g_mth_tree_table_slot == JS_INVALID_CLASS_ID, "css_math_init ran twice — the tree table's class and "
                                                         "slot are the agent's");
    JS_NewClassID(rt, &g_mth_tree_table_class);
    CHECK(JS_NewClass(rt, g_mth_tree_table_class, &def) == 0, "css_math: the tree table's class could not be "
                                                               "declared");
    g_mth_tree_table_slot = realm_value_declare(ctx, "css_math.h's per-realm table of interned calculation trees");
    agent_state_class("css_math", &g_mth_tree_table_class, "the per-realm calculation tree table's class");
    agent_state_realm_slot("css_math", &g_mth_tree_table_slot, "the per-realm calculation tree table's slot");
    realm_declare_intrinsic(mth_install_realm);
}

void css_math_free(void)
{
    g_mth_tree_table_slot = JS_INVALID_CLASS_ID;
    g_mth_tree_table_class = 0;
}

typedef struct {
    char                 *p;
    size_t               n, cap;
    /* The form its numbers are written in; zero-initialized, it is CSSOM's. */
    lxb_css_number_form_t form;
} MthBuf;

static void mth_buf_put(MthBuf *b, const char *s, size_t n)
{
    if (b->n + n + 1 > b->cap) {
        size_t cap = b->cap ? b->cap : 64;
        char *grown;

        while (b->n + n + 1 > cap) cap *= 2;
        grown = lexbor_realloc(b->p, cap);
        CHECK(grown != NULL, "css_math: OOM composing a calculation tree's text");
        b->p = grown;
        b->cap = cap;
    }
    memcpy(b->p + b->n, s, n);
    b->n += n;
    b->p[b->n] = '\0';
}

static void mth_buf_puts(MthBuf *b, const char *s) { mth_buf_put(b, s, strlen(s)); }

static void mth_buf_printf(MthBuf *b, const char *fmt, ...) __attribute__((format(printf, 2, 3)));
static void mth_buf_printf(MthBuf *b, const char *fmt, ...)
{
    char tmp[256];
    va_list ap;
    int w;

    va_start(ap, fmt);
    w = vsnprintf(tmp, sizeof tmp, fmt, ap);
    va_end(ap);
    CHECK(w >= 0 && (size_t)w < sizeof tmp, "css_math: a calculation tree's key field outgrew its buffer");
    mth_buf_put(b, tmp, (size_t)w);
}

/* A value's identity over every field a resolution or a serialization reads, a node's children included. The
   environment facts are named by their interned form and realm, which identify them within the realm. */
static void mth_key(MthBuf *b, const MthVal *v)
{
    unsigned i;

    mth_buf_puts(b, "{");
    for (i = 0; i < LXB_CSS_MATH_BASE__LAST_ENTRY; i++) mth_buf_printf(b, "%d,", v->type.exp[i]);
    mth_buf_printf(b, "h%d;", v->type.hint);
    if (v->node == NULL) {
        DCHECK(v->unit[0] == '\0', "a calculation tree with a relative-unit term was interned as a computed value");
        mth_buf_printf(b, "%a,%llx:%llx,%p,%p,%a,%d%d}", v->num.px, (unsigned long long)(v->num.env >> 64),
                       (unsigned long long)v->num.env, (void *)v->num.realm,
                       (const void *)v->num.form, v->pct, v->pct_term, v->num_term);
        return;
    }
    mth_buf_printf(b, "o%d,%d,%d,%d%d%d,%u:", (int)v->node->op, (int)v->node->fn, (int)v->node->how,
                   v->node->none[0], v->node->none[1], v->node->none[2], v->node->n);
    for (i = 0; i < v->node->n; i++) mth_key(b, &v->node->kid[i]);
    mth_buf_puts(b, "}");
}

static uint64_t mth_key_hash(const char *k)
{
    uint64_t h = 1469598103934665603ull;

    for (; *k; k++) h = (h ^ (unsigned char)*k) * 1099511628211ull;
    return h;
}

/* A deep copy of the arena node `src` into storage `realm` owns. */
static struct CssMathTree *mth_tree_copy(const struct CssMathTree *src, JSContext *realm)
{
    struct CssMathTree *t = lexbor_malloc(sizeof *t);
    unsigned i;

    CHECK(t != NULL, "css_math: OOM interning a calculation tree");
    *t = *src;
    t->realm = realm;
    t->arena_next = NULL;
    t->kid = lexbor_malloc((src->n ? src->n : 1) * sizeof *t->kid);
    CHECK(t->kid != NULL, "css_math: OOM interning a calculation tree");
    for (i = 0; i < src->n; i++) {
        t->kid[i] = src->kid[i];
        if (src->kid[i].node != NULL) t->kid[i].node = mth_tree_copy(src->kid[i].node, realm);
    }
    return t;
}

/* `realm`'s one copy of the tree whose root is `v`, a node of a parse's arena. */
static const CssMathTree *mth_tree_intern(JSContext *realm, const MthVal *v)
{
    MthBuf b = { NULL, 0, 0 };
    JSValue obj;
    LayoutJobCommit commit;
    MthTreeTable *t;
    size_t i;

    DCHECK(v->node != NULL, "a value that is no calculation node was interned as a tree");
    /* The table is the realm's and outlives a layout job that parses a value. */
    layout_job_commit_begin(&commit, NULL, NULL);
    mth_key(&b, v);
    obj = realm_value_get(realm, g_mth_tree_table_slot);
    t = JS_GetOpaque(obj, g_mth_tree_table_class);
    JS_FreeValue(realm, obj);
    CHECK(t != NULL, "css_math: a realm's calculation tree table is missing — its install runs at every realm's "
                     "creation");
    if (2 * (t->n + 1) > t->cap) {
        size_t cap = t->cap ? 2 * t->cap : 32, j;
        char **keys = lexbor_calloc(cap, sizeof *keys);
        struct CssMathTree **trees = lexbor_calloc(cap, sizeof *trees);

        CHECK(keys != NULL && trees != NULL, "css_math: OOM growing a realm's calculation tree table");
        for (j = 0; j < t->cap; j++) {
            if (t->key[j] == NULL) continue;
            for (i = mth_key_hash(t->key[j]) & (cap - 1); keys[i]; i = (i + 1) & (cap - 1)) {}
            keys[i] = t->key[j];
            trees[i] = t->tree[j];
        }
        free(t->key);
        free(t->tree);
        t->key = keys;
        t->tree = trees;
        t->cap = cap;
    }
    for (i = mth_key_hash(b.p) & (t->cap - 1); t->key[i]; i = (i + 1) & (t->cap - 1))
        if (strcmp(t->key[i], b.p) == 0) {
            free(b.p);
            layout_job_commit_end(&commit);
            return t->tree[i];
        }
    t->key[i] = b.p;
    t->tree[i] = mth_tree_copy(v->node, realm);
    t->n++;
    layout_job_commit_end(&commit);
    return t->tree[i];
}

/* ---- §10.11's used-value simplification ------------------------------------------------------------------ */

static CssPx mth_tree_no_unit(void *ctx, double n, const char *unit, size_t unit_len)
{
    (void)ctx; (void)n; (void)unit; (void)unit_len;
    DFAIL("a calculation tree's leaf was converted to its canonical unit at used-value time. Every dimension leaf "
          "was canonicalized when the tree was made, so only percentages are left to resolve");
    return css_px(0.0);
}

/* `v` with every percentage resolved against `basis` and every operator node run: a Sum of one numeric term. */
static MthVal mth_tree_value(Mth *m, const MthVal *v, CssPx basis)
{
    const struct CssMathTree *t = v->node;
    MthVal *r, out, acc;
    MthFn f;
    unsigned i;

    if (t == NULL) {
        DCHECK(v->unit[0] == '\0', "a computed calculation tree holds a relative-unit term");
        out = *v;
        if (out.pct_term) out.num = css_px_add(css_px_scale(basis, out.pct / 100.0), out.num);
        out.pct = 0.0;
        out.pct_term = false;
        out.num_term = true;
        return out;
    }
    r = lexbor_malloc((t->n ? t->n : 1) * sizeof *r);
    CHECK(r != NULL, "css_math: OOM resolving a calculation tree");
    for (i = 0; i < t->n; i++) r[i] = mth_tree_value(m, &t->kid[i], basis);
    switch (t->op) {
    case MTH_NODE_SUM:
    case MTH_NODE_PRODUCT:
        acc = r[0];
        for (i = 1; i < t->n; i++) {
            if (t->op == MTH_NODE_SUM) mth_add(m, &acc, &r[i], &out);
            else mth_multiply(m, &acc, &r[i], &out);
            acc = out;
        }
        out = acc;
        break;
    case MTH_NODE_NEGATE:
        out = mth_negate(m, &r[0]);
        break;
    case MTH_NODE_INVERT:
        out = mth_invert(m, &r[0]);
        break;
    case MTH_NODE_FUNCTION:
        memset(&f, 0, sizeof f);
        f.fn = t->fn;
        f.how = t->how;
        memcpy(f.none, t->none, sizeof f.none);
        f.arg = r;
        f.n = t->n;
        mth_function_value(m, &f, &t->type, &out);
        break;
    default:
        DFAIL("a calculation node carries an operation §10.10 does not define");
        out = r[0];
        break;
    }
    free(r);
    DCHECK(out.node == NULL && !out.pct_term && !out.live,
           "a calculation tree did not simplify to a single numeric value at used-value time, though §10.11 says "
           "\"with used value time information, a math function always simplifies down to a single numeric "
           "value\" and every percentage leaf has just been resolved");
    return out;
}

CssPx css_math_tree_resolve(const CssMathTree *tree, CssPx basis)
{
    CssMathResolver res = { mth_tree_no_unit, NULL, NULL };
    Mth m;
    MthVal root;
    CssPx px;

    DCHECK(tree != NULL && tree->realm != NULL, "a calculation tree was resolved that no realm interned");
    memset(&m, 0, sizeof m);
    res.realm = tree->realm;
    m.res = &res;
    root = mth_val(tree->type, 0.0);
    root.node = (struct CssMathTree *)tree;
    px = mth_tree_value(&m, &root, basis).num;
    DCHECK(m.arena == NULL, "the used-value simplification made a calculation node");
    /* §10.9.2's top-level censoring, as mth_top applies it to a function reduced at parse time. */
    if (px.px != px.px) px = mth_atom("nan-censor", 10, NULL, &px, 1, 0.0);
    if (px.px == 0.0) px = css_px_add(px, css_px(0.0));
    return px;
}

CssEnvSet css_math_tree_env(const CssMathTree *tree)
{
    CssEnvSet env = CSS_ENV_NONE;
    unsigned i;

    for (i = 0; i < tree->n; i++)
        env |= tree->kid[i].node != NULL ? css_math_tree_env(tree->kid[i].node) : tree->kid[i].num.env;
    return env;
}

/* ---- §10.13's serialization ------------------------------------------------------------------------------ */

static const char *mth_canonical_unit(const lxb_css_math_type_t *t)
{
    if (lxb_css_math_type_only(t, LXB_CSS_MATH_BASE_LENGTH)) return "px";
    if (lxb_css_math_type_only(t, LXB_CSS_MATH_BASE_ANGLE)) return "deg";
    if (lxb_css_math_type_only(t, LXB_CSS_MATH_BASE_TIME)) return "s";
    if (lxb_css_math_type_only(t, LXB_CSS_MATH_BASE_FREQUENCY)) return "hz";
    if (lxb_css_math_type_only(t, LXB_CSS_MATH_BASE_RESOLUTION)) return "dppx";
    if (lxb_css_math_type_no_entries(t)) return "";
    DFAIL("a calculation tree's numeric leaf has a type no canonical unit serializes — §10.9's last rule admits "
          "only the eight productions, so a leaf of another type is a tree built over an invalid function");
    return "";
}

/* One child of §10.13's "sort a calculation's children nodes": a number, a percentage, a dimension (`unit`), or
   any other node, which sorts last in its own order. */
typedef enum { MTH_TERM_NUMBER, MTH_TERM_PERCENT, MTH_TERM_DIMENSION, MTH_TERM_OTHER } MthTermKind;

typedef struct {
    MthTermKind   kind;
    const char   *unit;
    double        v;
    const MthVal *other;   /* MTH_TERM_OTHER */
    unsigned      at;      /* position before sorting, which keeps the sort stable */
} MthTerm;

static int mth_term_cmp(const void *pa, const void *pb)
{
    const MthTerm *a = pa, *b = pb;
    int c;

    if (a->kind != b->kind) return (int)a->kind - (int)b->kind;
    if (a->kind == MTH_TERM_DIMENSION && (c = strcasecmp(a->unit, b->unit)) != 0) return c;
    return a->at < b->at ? -1 : a->at > b->at;
}

/* A numeric value's text: CSSOM §6.7.2's number and its unit, or, for one §10.13 calls infinite or NaN, the
   keyword times one canonical unit ("Serialize the keyword infinity, -infinity, or NaN ... If fn's type is
   anything other than «[ ]» ... append " * " to s", then the unit value 1). */
static void mth_ser_number(MthBuf *b, double v, const char *unit)
{
    char *t;

    if (v != v || isinf(v)) {
        mth_buf_puts(b, v != v ? "NaN" : v > 0 ? "infinity" : "-infinity");
        if (unit[0] != '\0') {
            mth_buf_puts(b, " * 1");
            mth_buf_puts(b, unit);
        }
        return;
    }
    t = css_length_serialize_number_in(v, unit, b->form);
    mth_buf_puts(b, t);
    free(t);
}

static void mth_ser(MthBuf *b, const MthVal *v);

/* The terms of a linear value (a Sum of at most two numeric children), appended to `t` from `*n`. */
static void mth_terms_of(const MthVal *v, MthTerm *t, unsigned *n)
{
    unsigned at = *n;

    DCHECK(v->node == NULL, "an operator node was read as numeric terms");
    if (v->pct_term) {
        t[at] = (MthTerm){ MTH_TERM_PERCENT, "%", v->pct, NULL, at };
        at++;
    }
    if (v->num_term || !v->pct_term) {
        const char *unit = v->unit[0] != '\0' ? v->unit : mth_canonical_unit(&v->type);

        t[at] = (MthTerm){ unit[0] != '\0' ? MTH_TERM_DIMENSION : MTH_TERM_NUMBER, unit, v->num.px, NULL, at };
        at++;
    }
    *n = at;
}

/* A sorted Sum's children (§10.13's Sum branch): the first as it is, each later one after " - " when it is a
   Negate node or a negative numeric value (written negated), and after " + " otherwise. */
static void mth_ser_sum_terms(MthBuf *b, MthTerm *t, unsigned n)
{
    unsigned i;

    qsort(t, n, sizeof *t, mth_term_cmp);
    for (i = 0; i < n; i++) {
        if (t[i].kind == MTH_TERM_OTHER) {
            const MthVal *c = t[i].other;
            bool neg = i > 0 && c->node->op == MTH_NODE_NEGATE;

            if (i > 0) mth_buf_puts(b, neg ? " - " : " + ");
            mth_ser(b, neg ? &c->node->kid[0] : c);
            continue;
        }
        if (i > 0 && (t[i].v < 0.0 || (t[i].v == 0.0 && signbit(t[i].v)))) {
            mth_buf_puts(b, " - ");
            mth_ser_number(b, -t[i].v, t[i].unit);
        } else {
            if (i > 0) mth_buf_puts(b, " + ");
            mth_ser_number(b, t[i].v, t[i].unit);
        }
    }
}

static void mth_ser_stripped(MthBuf *b, const MthVal *v)
{
    MthBuf in = { NULL, 0, 0, b->form };

    mth_ser(&in, v);
    if (in.n >= 2 && in.p[0] == '(' && in.p[in.n - 1] == ')') mth_buf_put(b, in.p + 1, in.n - 2);
    else mth_buf_puts(b, in.p);
    free(in.p);
}

/* §10.13's "serialize a calculation tree". A linear value of two terms is the Sum it stands for. */
static void mth_ser(MthBuf *b, const MthVal *v)
{
    const struct CssMathTree *t = v->node;
    MthTerm *terms;
    unsigned i, n = 0;

    if (t == NULL) {
        MthTerm two[2];

        mth_terms_of(v, two, &n);
        if (n == 1) { mth_ser_number(b, two[0].v, two[0].unit); return; }
        mth_buf_puts(b, "(");
        mth_ser_sum_terms(b, two, n);
        mth_buf_puts(b, ")");
        return;
    }
    switch (t->op) {
    case MTH_NODE_NEGATE:
        mth_buf_puts(b, "(-1 * ");
        mth_ser(b, &t->kid[0]);
        mth_buf_puts(b, ")");
        return;
    case MTH_NODE_INVERT:
        mth_buf_puts(b, "(1 / ");
        mth_ser(b, &t->kid[0]);
        mth_buf_puts(b, ")");
        return;
    case MTH_NODE_SUM:
        terms = lexbor_malloc(2 * t->n * sizeof *terms);
        CHECK(terms != NULL, "css_math: OOM serializing a Sum");
        for (i = 0; i < t->n; i++) {
            if (t->kid[i].node == NULL) mth_terms_of(&t->kid[i], terms, &n);
            else { terms[n] = (MthTerm){ MTH_TERM_OTHER, "", 0.0, &t->kid[i], n }; n++; }
        }
        mth_buf_puts(b, "(");
        mth_ser_sum_terms(b, terms, n);
        mth_buf_puts(b, ")");
        free(terms);
        return;
    case MTH_NODE_PRODUCT:
        /* A child that is a Sum of two terms sorts with the other nodes. */
        terms = lexbor_malloc(t->n * sizeof *terms);
        CHECK(terms != NULL, "css_math: OOM serializing a Product");
        for (i = 0; i < t->n; i++) {
            const MthVal *c = &t->kid[i];
            unsigned k = 0;
            MthTerm one[2];

            if (c->node == NULL) mth_terms_of(c, one, &k);
            if (c->node == NULL && k == 1) { one[0].at = n; terms[n] = one[0]; }
            else terms[n] = (MthTerm){ MTH_TERM_OTHER, "", 0.0, c, n };
            terms[n].other = c;
            n++;
        }
        qsort(terms, n, sizeof *terms, mth_term_cmp);
        mth_buf_puts(b, "(");
        for (i = 0; i < n; i++) {
            const MthVal *c = terms[i].other;
            bool inv = i > 0 && c->node != NULL && c->node->op == MTH_NODE_INVERT;

            if (i > 0) mth_buf_puts(b, inv ? " / " : " * ");
            mth_ser(b, inv ? &c->node->kid[0] : c);
        }
        mth_buf_puts(b, ")");
        free(terms);
        return;
    case MTH_NODE_FUNCTION: {
        size_t len;
        const char *name = (const char *)lxb_css_math_function_name(t->fn, &len);

        mth_buf_put(b, name, len);
        mth_buf_puts(b, "(");
        if (t->how != LXB_CSS_MATH_ROUNDING_NEAREST && t->fn == LXB_CSS_MATH_FUNCTION_ROUND) {
            name = (const char *)lxb_css_math_rounding_name(t->how, &len);
            mth_buf_put(b, name, len);
            mth_buf_puts(b, ", ");
        }
        for (i = 0; i < t->n; i++) {
            if (i > 0) mth_buf_puts(b, ", ");
            if (i < 3 && t->none[i]) mth_buf_puts(b, "none");
            else mth_ser_stripped(b, &t->kid[i]);
        }
        mth_buf_puts(b, ")");
        return;
    }
    }
    DFAIL("a calculation node carries an operation §10.13 does not serialize");
}

/* §10.13's serialize a math function whose root is `root`: a function node writes its own name, and any other
   root — a calc-operator node, or a numeric value in a specified value — writes `calc(`. */
static char *mth_ser_root(const MthVal *root, lxb_css_number_form_t form)
{
    MthBuf b = { NULL, 0, 0, form };

    if (root->node != NULL && root->node->op == MTH_NODE_FUNCTION) {
        mth_ser(&b, root);
        return b.p;
    }
    mth_buf_puts(&b, "calc(");
    mth_ser_stripped(&b, root);
    mth_buf_puts(&b, ")");
    return b.p;
}

char *css_math_tree_serialize(const CssMathTree *tree)
{
    MthVal root;

    DCHECK(tree != NULL, "a calculation tree was serialized that does not exist");
    root = mth_val(tree->type, 0.0);
    root.node = (struct CssMathTree *)tree;
    return mth_ser_root(&root, LXB_CSS_NUMBER_FORM_CSSOM);
}

/* ---- the three public questions -------------------------------------------------------------------------- */

/* `text` as one math function, parsed by lexbor with percentages typed in the calculation context `want` names
   (§10.9.1), answered at the rung `gate` names; then, where `res` is given, §10.10.1 simplified. The syntax
   rung's answer does not depend on `want`: §10.9's algebra is total over failure, so no type stops the parse. */
static bool mth_tree(const lxb_css_math_node_t *root, const CssMathResolver *res, lxb_css_math_production_t want,
                     MthGate gate, CssMathValue *out, char **specified, lxb_css_number_form_t form);

static bool mth_top(const char *text, size_t len, const CssMathResolver *res, lxb_css_math_production_t want,
                    MthGate gate, CssMathValue *out, char **specified, lxb_css_number_form_t form)
{
    CssValueParse vp;
    lxb_css_math_node_t *root = NULL;
    lxb_status_t status;
    bool ok = false;

    DCHECK(text != NULL || len == 0,
           "a math function was read from a NULL span with a non-zero length; the caller lost the value's buffer");
    DCHECK(res == NULL || res->length_px != NULL,
           "a math function was evaluated through a resolver with no `<length>` conversion, the one question "
           "css_math.h asks its caller; the first `2em` would call through a NULL");
    DCHECK(specified == NULL || (res != NULL && out == NULL),
           "a specified value was asked for with no resolver for its absolute units, or with a computed one");
    css_value_parse_begin(&vp);
    lxb_css_parser_memory_set(vp.parser, vp.mem);
    status = lxb_css_math_parse_value(vp.parser, (const lxb_char_t *)text, len, want, &root);
    lxb_css_parser_memory_set(vp.parser, NULL);
    CHECK(status == LXB_STATUS_OK, "css math: lexbor's math function parse failed as a run (memory, stage or "
                                   "arguments), which is not text that is no math function");
    if (root != NULL) ok = mth_tree(root, res, want, gate, out, specified, form);
    css_value_parse_end(&vp);
    return ok;
}

/* mth_top's answer for the calculation tree `root` lexbor already parsed. */
static bool mth_tree(const lxb_css_math_node_t *root, const CssMathResolver *res, lxb_css_math_production_t want,
                     MthGate gate, CssMathValue *out, char **specified, lxb_css_number_form_t form)
{
    Mth m = { res, NULL, specified != NULL };
    MthVal v;
    bool ok = false;

    /* §10.9: "For each of the above, if the type is failure, the math function is invalid", which precedes
       every match because lxb_css_math_type_matches is never handed a failure. */
    if (gate != MTH_GATE_SYNTAX && lxb_css_math_type_is_failure(&root->type)) goto done;
    /* §10.9's last rule, asked once and in the context the caller named: against `want` where a production is
       named, over §10.9's own eight where none is (lxb_css_math_type_is_valid asserts that context). */
    if (gate == MTH_GATE_VALID && !lxb_css_math_type_is_valid(&root->type, want)) goto done;
    if (gate == MTH_GATE_PRODUCTION && !lxb_css_math_type_matches(&root->type, want)) goto done;
    ok = true;
    if (specified == NULL && (res == NULL || out == NULL)) goto done;
    v = mth_simplify(&m, root);
    if (specified != NULL) {
        *specified = mth_ser_root(&v, form);
        goto done;
    }
    DCHECK(!v.live, "a math function's top-level value carries a block its function node was meant to absorb");
    out->tree = NULL;
    if (v.node != NULL) {
        /* §10.11: the calculation tree is the computed value until used-value time supplies the basis. */
        DCHECK(res->realm != NULL, "a math function that keeps its calculation tree was evaluated through a "
                                   "resolver with no realm to own the tree");
        out->type = root->type;
        out->num = css_px(0.0);
        out->pct = 0.0;
        out->pct_term = false;
        out->tree = mth_tree_intern(res->realm, &v);
        goto done;
    }
    out->type = root->type;
    out->num = v.num;
    out->pct = v.pct;
    out->pct_term = v.pct_term;
    /* §10.9.2's TOP-LEVEL CENSORING, the context-free half: "NaN does not escape a top-level calculation; it's
       censored into a zero value" and "Signed zeroes do not escape a top-level calculation; they're censored
       into the 'unsigned' zero." An INFINITY is left alone — §10.9.2 clamps it "to the minimum or maximum value
       allowed in the context, as defined in §10.12 Range Checking", and the context is the caller's property. */
    if (out->num.px != out->num.px) out->num = mth_atom("nan-censor", 10, NULL, &out->num, 1, 0.0);
    /* Adding 0⁺ is the zero's censoring and keeps its form: under round-to-nearest, 0⁻ + 0⁺ is 0⁺. */
    if (out->num.px == 0.0) out->num = css_px_add(out->num, css_px(0.0));
    if (out->pct != out->pct) out->pct = 0.0;
    if (out->pct == 0.0) out->pct = fabs(out->pct);
    DCHECK(out->num.px == out->num.px && out->pct == out->pct,
           "a NaN escaped a top-level math function. css-values-4 §10.9.2 'Infinities, NaN, and Signed Zero' "
           "makes that impossible by definition — \"NaN does not escape a top-level calculation; it's censored "
           "into a zero value\" — so one here is the censoring above having been skipped, and every caller "
           "would go on to compare it and take the wrong arm silently");
    DCHECK(!signbit(out->num.px) || out->num.px != 0.0,
           "a NEGATIVE ZERO escaped a top-level math function. §10.9.2: \"Signed zeroes do not escape a "
           "top-level calculation; they're censored into the 'unsigned' zero\", and 0⁻ is observable — "
           "`calc(1 / calc(-5 * 0))` is −∞ while `calc(1 / (0))` is +∞ — so one that leaks decides a later "
           "division's sign on a fact the spec says was erased");
    /* §10.9: "math functions that resolve to <number> can be used in any place that only accepts <integer>; the
       value is rounded to the nearest integer as it resolves." */
    if (gate == MTH_GATE_PRODUCTION && want == LXB_CSS_MATH_PRODUCTION_INTEGER)
        out->num = mth_atom("integer", 7, NULL, &out->num, 1,
                            mth_round_value(LXB_CSS_MATH_ROUNDING_NEAREST, out->num.px, 1.0));

done:
    while (m.arena != NULL) {
        struct CssMathTree *next = m.arena->arena_next;

        free(m.arena->kid);
        free(m.arena);
        m.arena = next;
    }
    return ok;
}

bool css_math_matches(const char *text, size_t len, lxb_css_math_production_t want)
{
    return mth_top(text, len, NULL, want, MTH_GATE_PRODUCTION, NULL, NULL, LXB_CSS_NUMBER_FORM_CSSOM);
}

bool css_math_is_valid_function(const char *text, size_t len)
{
    /* `want` NAMES §10.9.1's CALCULATION CONTEXT, which decides the TYPE the validity question is then asked
       of AND which of §4.3.2's matching bullets that question may be read through — the two are one fact, so
       `lxb_css_math_type_is_valid` asserts this context rather than taking any.
       `LXB_CSS_MATH_PRODUCTION_NUMBER` is the context
       whose percentages resolve against nothing, which is §10.9's own "Otherwise" arm and the only honest
       answer for a caller that holds no property grammar: a bare `calc(50%)` is a valid `<percentage>` under
       it, and `calc(25% + 10deg)` is INVALID under it and valid in a position that states an
       `<angle-percentage>`. A caller that knows the position asks `css_math_matches` for it instead, and gets
       §10.9's last rule read against that position rather than against this one. */
    return mth_top(text, len, NULL, LXB_CSS_MATH_PRODUCTION_NUMBER, MTH_GATE_VALID, NULL, NULL,
                   LXB_CSS_NUMBER_FORM_CSSOM);
}

bool css_math_is_lone_function(const char *text, size_t len)
{
    /* The answer does not depend on the context named: §10.9's algebra is total over failure, so no type stops
       lexbor's parse. `<number>`'s context is the one whose percentages resolve against nothing. */
    return mth_top(text, len, NULL, LXB_CSS_MATH_PRODUCTION_NUMBER, MTH_GATE_SYNTAX, NULL, NULL,
                   LXB_CSS_NUMBER_FORM_CSSOM);
}

bool css_math_eval(const char *text, size_t len, const CssMathResolver *res, lxb_css_math_production_t want,
                   CssMathValue *out)
{
    DCHECK(res != NULL && out != NULL,
           "a math function was evaluated with no resolver or nowhere to write the result — the TYPE question "
           "needs neither and is `css_math_matches`, so an absent one here is a caller that meant to ask that "
           "one instead");
    return mth_top(text, len, res, want, MTH_GATE_PRODUCTION, out, NULL, LXB_CSS_NUMBER_FORM_CSSOM);
}

static CssPx mth_specified_length(void *ctx, double n, const char *unit, size_t unit_len)
{
    (void)ctx; (void)n; (void)unit; (void)unit_len;
    DFAIL("a `<length>` was converted through the specified-value resolver. The specified simplification "
          "converts §6.2's absolute units itself and keeps every other unit, so nothing asks this");
    return css_px(0.0);
}

bool css_math_eval_tree(const lxb_css_math_node_t *root, const CssMathResolver *res, lxb_css_math_production_t want,
                        CssMathValue *out)
{
    DCHECK(root != NULL && res != NULL && out != NULL,
           "a calculation tree was evaluated with no tree, no resolver or nowhere to write the result");
    return mth_tree(root, res, want, MTH_GATE_PRODUCTION, out, NULL, LXB_CSS_NUMBER_FORM_CSSOM);
}

char *css_math_specified_serialize(const char *text, size_t len, lxb_css_math_production_t want,
                                   lxb_css_number_form_t form)
{
    CssMathResolver res = { mth_specified_length, NULL, NULL };
    char *s = NULL;

    return mth_top(text, len, &res, want, MTH_GATE_PRODUCTION, NULL, &s, form) ? s : NULL;
}
