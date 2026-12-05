/*
 * CSS Typed OM 1 §4.3.2 Numeric Value Typing: the type of a numeric value and the three operations over it.
 * css-values-4 §10.9 Type Checking types every calculation with them, and CSS Typed OM 1 §4.3.4 types every
 * CSSMathValue with them, so both standards read this one copy.
 */

#ifndef LXB_CSS_MATH_TYPE_H
#define LXB_CSS_MATH_TYPE_H

#ifdef __cplusplus
extern "C" {
#endif

#include "lexbor/css/base.h"


/* §4.3.2's base types, in that section's order, which is the order of a type's entries. */
typedef enum {
    LXB_CSS_MATH_BASE_LENGTH = 0,
    LXB_CSS_MATH_BASE_ANGLE,
    LXB_CSS_MATH_BASE_TIME,
    LXB_CSS_MATH_BASE_FREQUENCY,
    LXB_CSS_MATH_BASE_RESOLUTION,
    LXB_CSS_MATH_BASE_FLEX,
    LXB_CSS_MATH_BASE_PERCENT,
    LXB_CSS_MATH_BASE__LAST_ENTRY
}
lxb_css_math_base_t;

/* A percent hint is null or a base type (§4.3.2). Failure is the third answer add and multiply give ("return
   failure"); it is stored in the hint so a type has one representation of it, and CSS Typed OM 1 §4.3.1's
   toSum hands such a type back to script rather than refusing. */
#define LXB_CSS_MATH_HINT_NULL    (-1)
#define LXB_CSS_MATH_HINT_FAILURE (-2)

/* §4.3.2's type: a map of base types to exponents and a percent hint. The map is dense because an absent key
   and a zero exponent are the same fact in every rule §4.3.2 states. The exponents of a failure are zero and
   mean nothing; a caller asks lxb_css_math_type_is_failure before reading anything else. */
typedef struct {
    int exp[LXB_CSS_MATH_BASE__LAST_ENTRY];
    int hint;
}
lxb_css_math_type_t;


/* The production a caller wants, which is both css-values-4 §10.9.1's calculation context and §10.9's last
   rule's question: a math function "always inherit[s] the calculation context from wherever [it's] used", so
   the place that decides whether `25%` may be written decides whether the answer is a `<length>`. `<integer>`
   stands beside `<number>` because "math functions that resolve to <number> can be used in any place that only
   accepts <integer>". The two mixed productions are contexts, not a third alternative: in an
   `<angle-percentage>` position `calc(25% + 10deg)` types its `25%` as an angle, while asking `<angle>` types it
   "percent" and the sum fails. */
typedef enum {
    LXB_CSS_MATH_PRODUCTION_NUMBER = 0,
    LXB_CSS_MATH_PRODUCTION_INTEGER,
    LXB_CSS_MATH_PRODUCTION_PERCENTAGE,
    LXB_CSS_MATH_PRODUCTION_LENGTH,
    LXB_CSS_MATH_PRODUCTION_ANGLE,
    LXB_CSS_MATH_PRODUCTION_TIME,
    LXB_CSS_MATH_PRODUCTION_FREQUENCY,
    LXB_CSS_MATH_PRODUCTION_RESOLUTION,
    LXB_CSS_MATH_PRODUCTION_FLEX,
    LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE,
    LXB_CSS_MATH_PRODUCTION_ANGLE_PERCENTAGE
}
lxb_css_math_production_t;


/* §4.3.2 create a type: "unit is "number"" gives the empty map; a unit of base type `base` gives
   «[ base → 1 ]». In both the percent hint is null. */
LXB_API lxb_css_math_type_t
lxb_css_math_type_number(void);

LXB_API lxb_css_math_type_t
lxb_css_math_type_of(lxb_css_math_base_t base);

LXB_API lxb_css_math_type_t
lxb_css_math_type_failure(void);

LXB_API bool
lxb_css_math_type_is_failure(const lxb_css_math_type_t *type);

/* css-values-4 §10.9 Type Checking's rule for a dimension: the registry row of its unit, matched ASCII
   case-insensitively over lexbor's unit registry (lexbor/css/unit), with the base type that row names in
   `*base`. NULL is §10.9's "anything else", whose type is failure. The span is not NUL-terminated. */
LXB_API const lxb_css_data_t *
lxb_css_math_type_base_by_unit(const lxb_char_t *name, size_t length,
                               lxb_css_math_base_t *base);

/* §4.3.2 "To add two types" and "To multiply two types". False is "return failure", and `*out` is then
   unwritten. A failure operand answers false: §4.3.2 states these over types only, and §4.3.4's CSSMathInvert
   constructor has no type step, so a failure reaches them and propagates here rather than at each caller.
   Addition is not associative under the percent-hint arm, so a caller folding a list adds left to right, as
   §4.3.4 states its own fold. */
LXB_API bool
lxb_css_math_type_add(const lxb_css_math_type_t *type1,
                      const lxb_css_math_type_t *type2,
                      lxb_css_math_type_t *out);

LXB_API bool
lxb_css_math_type_mul(const lxb_css_math_type_t *type1,
                      const lxb_css_math_type_t *type2,
                      lxb_css_math_type_t *out);

/* css-values-4 §10.9's propagation: "At a + or - sub-expression, attempt to add the types of the left and right
   arguments. If this returns failure, the entire calculation's type is failure", and the same at `*` and `/`.
   So a calculation's type is total: §10.8's grammar decides whether bytes are a math function, and its type,
   failure included, decides whether that function is valid. */
LXB_API lxb_css_math_type_t
lxb_css_math_type_added(const lxb_css_math_type_t *a, const lxb_css_math_type_t *b);

LXB_API lxb_css_math_type_t
lxb_css_math_type_multiplied(const lxb_css_math_type_t *a, const lxb_css_math_type_t *b);

/* §10.9 "To make a type base consistent with another type input", by which a function whose result type is
   fixed (`sin()` a `<number>`, `atan()` an `<angle>`) carries its argument's percent hint. `*base` becomes
   failure when either operand is one or the hints differ. */
LXB_API void
lxb_css_math_type_make_consistent(lxb_css_math_type_t *base,
                                  const lxb_css_math_type_t *input);

/* §10.9's `<percentage>` terminal rule in the context `want` names: the base type a percentage resolves
   against there, or "percent" itself where it resolves against no other type. */
LXB_API lxb_css_math_base_t
lxb_css_math_type_percent_base(lxb_css_math_production_t want);

/* §4.3.2's two shapes a match reads: "its only non-zero entry is «[ base → 1 ]»", and no non-zero entries
   (a `<number>`). Neither reads the percent hint. */
LXB_API bool
lxb_css_math_type_only(const lxb_css_math_type_t *type, lxb_css_math_base_t base);

LXB_API bool
lxb_css_math_type_no_entries(const lxb_css_math_type_t *type);

/* §4.3.2 "A type is said to match a CSS production", over `want`, with its percent-hint clauses. `type` is not
   failure: §10.9 makes a failure invalid before any production is matched. */
LXB_API bool
lxb_css_math_type_matches(const lxb_css_math_type_t *type,
                          lxb_css_math_production_t want);

/* §10.9's last rule with no caller's production in hand: "A math function resolves to <number>, <length>,
   <angle>, <time>, <frequency>, <resolution>, <flex>, or <percentage> according to which of those productions
   its type matches ... If it can't match any of these, the math function is invalid." Those eight are matched
   under §4.3.2's rule for a context mixing no percentages, so `ctx` must be one whose percent base is
   "percent"; a caller in a mixing context has a production and asks lxb_css_math_type_matches. */
LXB_API bool
lxb_css_math_type_is_valid(const lxb_css_math_type_t *type,
                           lxb_css_math_production_t ctx);

/* §4.3.2 "To invert a type": every exponent negated and the percent hint kept, so a failure inverts to a
   failure. */
LXB_API lxb_css_math_type_t
lxb_css_math_type_invert(const lxb_css_math_type_t *type);


#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LXB_CSS_MATH_TYPE_H */
