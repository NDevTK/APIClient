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

/* css-values-4 §10.9 Type Checking's rule for a dimension: the base type its unit names, matched ASCII
   case-insensitively over lexbor's unit registry (lexbor/css/unit). False is §10.9's "anything else", whose
   type is failure. The span is the dimension token's own unit, not NUL-terminated. */
LXB_API bool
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

/* §4.3.2 "To invert a type": every exponent negated and the percent hint kept, so a failure inverts to a
   failure. */
LXB_API lxb_css_math_type_t
lxb_css_math_type_invert(const lxb_css_math_type_t *type);


#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LXB_CSS_MATH_TYPE_H */
