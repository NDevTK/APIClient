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

const lxb_css_data_t *
lxb_css_math_type_base_by_unit(const lxb_char_t *name, size_t length,
                               lxb_css_math_base_t *base)
{
    const lxb_css_data_t *row;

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
        return NULL;
    }

    for (size_t i = 0; i < sizeof(groups) / sizeof(groups[0]); i++) {
        row = groups[i].by_name(name, length);

        if (row != NULL) {
            *base = groups[i].base;
            return row;
        }
    }

    return NULL;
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

lxb_css_math_type_t
lxb_css_math_type_added(const lxb_css_math_type_t *a, const lxb_css_math_type_t *b)
{
    lxb_css_math_type_t out;

    return lxb_css_math_type_add(a, b, &out) ? out : lxb_css_math_type_failure();
}

lxb_css_math_type_t
lxb_css_math_type_multiplied(const lxb_css_math_type_t *a, const lxb_css_math_type_t *b)
{
    lxb_css_math_type_t out;

    return lxb_css_math_type_mul(a, b, &out) ? out : lxb_css_math_type_failure();
}

void
lxb_css_math_type_make_consistent(lxb_css_math_type_t *base,
                                  const lxb_css_math_type_t *input)
{
    /* The algorithm reads both percent hints, and a failure has none, so failure propagates before it. */
    if (lxb_css_math_type_is_failure(base) || lxb_css_math_type_is_failure(input)) {
        *base = lxb_css_math_type_failure();
        return;
    }

    if (base->hint != LXB_CSS_MATH_HINT_NULL && input->hint != LXB_CSS_MATH_HINT_NULL
        && base->hint != input->hint)
    {
        *base = lxb_css_math_type_failure();
        return;
    }

    if (base->hint == LXB_CSS_MATH_HINT_NULL) {
        base->hint = input->hint;
    }
}

lxb_css_math_base_t
lxb_css_math_type_percent_base(lxb_css_math_production_t want)
{
    switch (want) {
        /* "If, in the context in which the math function containing this calculation is placed,
           <percentage>s are resolved relative to another type of value (such as in width, where <percentage>
           is resolved against a <length>), and that other type is not <number>, the type is determined as the
           other type, but with a percent hint set to that other type." */
        case LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE:
            return LXB_CSS_MATH_BASE_LENGTH;

        case LXB_CSS_MATH_PRODUCTION_ANGLE_PERCENTAGE:
            return LXB_CSS_MATH_BASE_ANGLE;

        /* "Otherwise, the type is «["percent" → 1]», with a percent hint of "percent"." Whether that type then
           matches is lxb_css_math_type_matches's question. */
        default:
            return LXB_CSS_MATH_BASE_PERCENT;
    }
}

bool
lxb_css_math_type_only(const lxb_css_math_type_t *type, lxb_css_math_base_t base)
{
    for (unsigned i = 0; i < LXB_CSS_MATH_BASE__LAST_ENTRY; i++) {
        if (type->exp[i] != (i == (unsigned) base ? 1 : 0)) {
            return false;
        }
    }

    return true;
}

bool
lxb_css_math_type_no_entries(const lxb_css_math_type_t *type)
{
    for (unsigned i = 0; i < LXB_CSS_MATH_BASE__LAST_ENTRY; i++) {
        if (type->exp[i] != 0) {
            return false;
        }
    }

    return true;
}

/* A dimension `base` in a context that resolves percentages against it may carry that base as its hint
   (§4.3.2: "the percent hint must match the other type"); anywhere else its hint must be null. */
static bool
lxb_css_math_type_only_hinted(const lxb_css_math_type_t *type, lxb_css_math_base_t base,
                              bool mixes)
{
    return lxb_css_math_type_only(type, base)
           && (type->hint == LXB_CSS_MATH_HINT_NULL || (mixes && type->hint == (int) base));
}

bool
lxb_css_math_type_matches(const lxb_css_math_type_t *type,
                          lxb_css_math_production_t want)
{
    DCHECK(!lxb_css_math_type_is_failure(type),
           "§10.9's last rule was asked to match §4.3.2's failure against a production; §10.9 makes a failure "
           "invalid before any production is matched, so the caller skipped that rule");

    switch (want) {
        case LXB_CSS_MATH_PRODUCTION_NUMBER:
        case LXB_CSS_MATH_PRODUCTION_INTEGER:
            return lxb_css_math_type_no_entries(type) && type->hint == LXB_CSS_MATH_HINT_NULL;

        /* "A type matches <percentage> if its only non-zero entry is «[ "percent" → 1 ]», and its percent hint
           is either null or "percent"." */
        case LXB_CSS_MATH_PRODUCTION_PERCENTAGE:
            return lxb_css_math_type_only_hinted(type, LXB_CSS_MATH_BASE_PERCENT, true);

        case LXB_CSS_MATH_PRODUCTION_LENGTH:
            return lxb_css_math_type_only_hinted(type, LXB_CSS_MATH_BASE_LENGTH, false);

        case LXB_CSS_MATH_PRODUCTION_ANGLE:
            return lxb_css_math_type_only_hinted(type, LXB_CSS_MATH_BASE_ANGLE, false);

        case LXB_CSS_MATH_PRODUCTION_TIME:
            return lxb_css_math_type_only_hinted(type, LXB_CSS_MATH_BASE_TIME, false);

        case LXB_CSS_MATH_PRODUCTION_FREQUENCY:
            return lxb_css_math_type_only_hinted(type, LXB_CSS_MATH_BASE_FREQUENCY, false);

        case LXB_CSS_MATH_PRODUCTION_RESOLUTION:
            return lxb_css_math_type_only_hinted(type, LXB_CSS_MATH_BASE_RESOLUTION, false);

        case LXB_CSS_MATH_PRODUCTION_FLEX:
            return lxb_css_math_type_only_hinted(type, LXB_CSS_MATH_BASE_FLEX, false);

        /* "A type matches <length-percentage> if it matches <length> or matches <percentage>. Same for
           <angle-percentage>, <time-percentage>, etc." */
        case LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE:
            return lxb_css_math_type_only_hinted(type, LXB_CSS_MATH_BASE_LENGTH, true)
                   || lxb_css_math_type_only_hinted(type, LXB_CSS_MATH_BASE_PERCENT, true);

        case LXB_CSS_MATH_PRODUCTION_ANGLE_PERCENTAGE:
            return lxb_css_math_type_only_hinted(type, LXB_CSS_MATH_BASE_ANGLE, true)
                   || lxb_css_math_type_only_hinted(type, LXB_CSS_MATH_BASE_PERCENT, true);
    }

    DFAILF("a math type was matched against production %d, outside lxb_css_math_production_t", (int) want);

    return false;
}

bool
lxb_css_math_type_is_valid(const lxb_css_math_type_t *type,
                           lxb_css_math_production_t ctx)
{
    static const lxb_css_math_production_t of[] = {
        LXB_CSS_MATH_PRODUCTION_NUMBER, LXB_CSS_MATH_PRODUCTION_PERCENTAGE,
        LXB_CSS_MATH_PRODUCTION_LENGTH, LXB_CSS_MATH_PRODUCTION_ANGLE,
        LXB_CSS_MATH_PRODUCTION_TIME, LXB_CSS_MATH_PRODUCTION_FREQUENCY,
        LXB_CSS_MATH_PRODUCTION_RESOLUTION, LXB_CSS_MATH_PRODUCTION_FLEX
    };

    DCHECKF(lxb_css_math_type_percent_base(ctx) == LXB_CSS_MATH_BASE_PERCENT,
            "§10.9's validity rule was asked in context %d, which resolves percentages against a dimension; "
            "its eight productions match under §4.3.2's no-mixing rule and would refuse every hinted type "
            "there, so that caller asks lxb_css_math_type_matches for its production", (int) ctx);
    DCHECK(!lxb_css_math_type_is_failure(type),
           "§10.9's validity rule was handed §4.3.2's failure; its preceding rule makes a failure invalid and "
           "the caller answers that first");

    for (size_t i = 0; i < sizeof(of) / sizeof(of[0]); i++) {
        if (lxb_css_math_type_matches(type, of[i])) {
            return true;
        }
    }

    return false;
}
