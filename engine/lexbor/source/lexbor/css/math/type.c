/*
 * CSS Typed OM 1 §4.3.2 Numeric Value Typing. See type.h for the record and the contract of each operation.
 */

#include "lexbor/css/math/type.h"
#include "lexbor/css/unit.h"

#include "check.h"


lxb_css_math_type_t
lxb_css_math_type_number(void)
{
    lxb_css_math_type_t type;

    memset(&type, 0, sizeof(type));
    type.hint = LXB_CSS_MATH_HINT_NULL;

    return type;
}

lxb_css_math_type_t
lxb_css_math_type_of(lxb_css_math_base_t base)
{
    lxb_css_math_type_t type = lxb_css_math_type_number();

    DCHECKF((unsigned) base < (unsigned) LXB_CSS_MATH_BASE__LAST_ENTRY,
            "a numeric type was built over base %d, outside CSS Typed OM 1 §4.3.2's %d base types",
            (int) base, (int) LXB_CSS_MATH_BASE__LAST_ENTRY);

    type.exp[base] = 1;

    return type;
}

lxb_css_math_type_t
lxb_css_math_type_failure(void)
{
    lxb_css_math_type_t type;

    memset(&type, 0, sizeof(type));
    type.hint = LXB_CSS_MATH_HINT_FAILURE;

    return type;
}

bool
lxb_css_math_type_is_failure(const lxb_css_math_type_t *type)
{
    DCHECK(type != NULL, "a numeric type was asked whether it is §4.3.2's failure through a NULL pointer");

    return type->hint == LXB_CSS_MATH_HINT_FAILURE;
}

bool
lxb_css_math_type_base_by_unit(const lxb_char_t *name, size_t length,
                               lxb_css_math_base_t *base)
{
    static const struct {
        const lxb_css_data_t *(*by_name)(const lxb_char_t *, size_t);
        lxb_css_math_base_t  base;
    }
    groups[] = {
        {lxb_css_unit_absolute_relative_by_name, LXB_CSS_MATH_BASE_LENGTH},
        {lxb_css_unit_angle_by_name, LXB_CSS_MATH_BASE_ANGLE},
        {lxb_css_unit_duration_by_name, LXB_CSS_MATH_BASE_TIME},
        {lxb_css_unit_frequency_by_name, LXB_CSS_MATH_BASE_FREQUENCY},
        {lxb_css_unit_resolution_by_name, LXB_CSS_MATH_BASE_RESOLUTION},
        {lxb_css_unit_flex_by_name, LXB_CSS_MATH_BASE_FLEX}
    };

    DCHECK(name != NULL || length == 0,
           "a dimension's unit was asked for its base type through a NULL span with a non-zero length");
    DCHECK(base != NULL, "a dimension's base type was asked for with nowhere to put it");

    /* The empty string names no unit, and the registry's hash reads a key's first and last bytes. */
    if (length == 0) {
        return false;
    }

    for (size_t i = 0; i < sizeof(groups) / sizeof(groups[0]); i++) {
        if (groups[i].by_name(name, length) != NULL) {
            *base = groups[i].base;
            return true;
        }
    }

    return false;
}

/* §4.3.2 "To apply the percent hint hint to a type without a percent hint". */
static void
lxb_css_math_type_apply_hint(lxb_css_math_type_t *type, int hint)
{
    DCHECKF(type->hint == LXB_CSS_MATH_HINT_NULL,
            "§4.3.2's apply-the-percent-hint ran over a type whose hint is %d; it is stated over a type "
            "without one, and a second application would fold the percent exponent twice", type->hint);
    DCHECKF(hint >= 0 && hint < (int) LXB_CSS_MATH_BASE__LAST_ENTRY,
            "the percent hint %d was applied; §4.3.2 applies only a base type", hint);

    type->hint = hint;

    if (hint != LXB_CSS_MATH_BASE_PERCENT) {
        type->exp[hint] += type->exp[LXB_CSS_MATH_BASE_PERCENT];
        type->exp[LXB_CSS_MATH_BASE_PERCENT] = 0;
    }
}

/* §4.3.2's "all the entries of type1 with non-zero values are contained in type2 with the same value, and
   vice-versa", which over a dense map is equality. */
static bool
lxb_css_math_type_entries_equal(const lxb_css_math_type_t *a,
                                const lxb_css_math_type_t *b)
{
    for (unsigned i = 0; i < LXB_CSS_MATH_BASE__LAST_ENTRY; i++) {
        if (a->exp[i] != b->exp[i]) {
            return false;
        }
    }

    return true;
}

/* §4.3.2's first two steps of both add and multiply: refuse two different non-null hints, then apply one
   operand's hint to the other. The failure test stands first because every later test reads a hint. */
static bool
lxb_css_math_type_share_hint(lxb_css_math_type_t *t1, lxb_css_math_type_t *t2)
{
    if (lxb_css_math_type_is_failure(t1) || lxb_css_math_type_is_failure(t2)) {
        return false;
    }

    if (t1->hint != LXB_CSS_MATH_HINT_NULL && t2->hint != LXB_CSS_MATH_HINT_NULL) {
        return t1->hint == t2->hint;
    }

    if (t1->hint != LXB_CSS_MATH_HINT_NULL) {
        lxb_css_math_type_apply_hint(t2, t1->hint);
    }
    else if (t2->hint != LXB_CSS_MATH_HINT_NULL) {
        lxb_css_math_type_apply_hint(t1, t2->hint);
    }

    return true;
}

bool
lxb_css_math_type_add(const lxb_css_math_type_t *type1,
                      const lxb_css_math_type_t *type2,
                      lxb_css_math_type_t *out)
{
    bool percent, other;
    lxb_css_math_type_t t1 = *type1, t2 = *type2, p1, p2;

    if (!lxb_css_math_type_share_hint(&t1, &t2)) {
        return false;
    }

    if (lxb_css_math_type_entries_equal(&t1, &t2)) {
        *out = t1;
        return true;
    }

    /* "If type1 and/or type2 contain "percent" with a non-zero value, and type1 and/or type2 contain a key
       other than "percent" with a non-zero value", each other base type is tried as the hint. */
    percent = t1.exp[LXB_CSS_MATH_BASE_PERCENT] != 0 || t2.exp[LXB_CSS_MATH_BASE_PERCENT] != 0;
    other = false;

    for (unsigned i = 0; i < LXB_CSS_MATH_BASE__LAST_ENTRY; i++) {
        if (i != LXB_CSS_MATH_BASE_PERCENT && (t1.exp[i] != 0 || t2.exp[i] != 0)) {
            other = true;
        }
    }

    if (!percent || !other) {
        return false;
    }

    for (int hint = 0; hint < (int) LXB_CSS_MATH_BASE__LAST_ENTRY; hint++) {
        if (hint == LXB_CSS_MATH_BASE_PERCENT) {
            continue;
        }

        /* "Provisionally apply": a per-iteration copy, so a hint that fails reverts by being discarded. An
           operand whose hint the first step set keeps it. */
        p1 = t1;
        p2 = t2;

        if (p1.hint == LXB_CSS_MATH_HINT_NULL) {
            lxb_css_math_type_apply_hint(&p1, hint);
        }

        if (p2.hint == LXB_CSS_MATH_HINT_NULL) {
            lxb_css_math_type_apply_hint(&p2, hint);
        }

        if (lxb_css_math_type_entries_equal(&p1, &p2)) {
            *out = p1;
            out->hint = hint;
            return true;
        }
    }

    return false;
}

bool
lxb_css_math_type_mul(const lxb_css_math_type_t *type1,
                      const lxb_css_math_type_t *type2,
                      lxb_css_math_type_t *out)
{
    lxb_css_math_type_t t1 = *type1, t2 = *type2;

    if (!lxb_css_math_type_share_hint(&t1, &t2)) {
        return false;
    }

    *out = t1;

    for (unsigned i = 0; i < LXB_CSS_MATH_BASE__LAST_ENTRY; i++) {
        out->exp[i] = t1.exp[i] + t2.exp[i];
    }

    return true;
}

lxb_css_math_type_t
lxb_css_math_type_invert(const lxb_css_math_type_t *type)
{
    lxb_css_math_type_t out = *type;

    /* No failure arm: failure lives in the hint, which this algorithm keeps ("a percent hint matching that of
       type"), and a failure's exponents are zero. */
    for (unsigned i = 0; i < LXB_CSS_MATH_BASE__LAST_ENTRY; i++) {
        out.exp[i] = -type->exp[i];
    }

    return out;
}
