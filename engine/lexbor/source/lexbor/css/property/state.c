/*
 * Copyright (C) 2021-2026 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#include "lexbor/css/property.h"
#include "lexbor/css/parser.h"
#include "lexbor/css/rule.h"
#include "lexbor/css/value.h"
#include "lexbor/css/unit.h"
#include "lexbor/css/property/state.h"
#include "lexbor/css/property/res.h"
#include "lexbor/css/math/parse.h"

#include "check.h"


#ifndef LEXBOR_DISABLE_INTERNAL_EXTERN
    LXB_EXTERN const lxb_char_t lexbor_str_res_map_hex[256];
    LXB_EXTERN const lxb_char_t lexbor_str_res_map_lowercase[256];
#endif

#include "lexbor/core/conv.h"


#define lxb_css_property_state_check_token(parser, token)                     \
    if ((token) == NULL) {                                                    \
        return lxb_css_parser_memory_fail(parser);                            \
    }

#define lxb_css_property_state_get_type(parser, token, type)                  \
    do {                                                                      \
        lxb_css_syntax_parser_consume(parser);                                \
                                                                              \
        token = lxb_css_syntax_parser_token_wo_ws(parser);                    \
        lxb_css_property_state_check_token(parser, token);                    \
                                                                              \
        if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {                      \
            return lxb_css_parser_success(parser);                            \
        }                                                                     \
                                                                              \
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data, \
                                  lxb_css_syntax_token_ident(token)->length); \
    }                                                                         \
    while (false)

#define LXB_CSS_PROPERTY_STATE_HEX_MASK(n)                                    \
    ((((uint32_t) 1 << (32 - (n))) - 1) << (n))


/* True when `token` is a CSS-wide keyword lexbor's value table carries (css-cascade-5 §7.3 "Explicit
   Defaulting"), with `*type` its value id. A CSS-wide keyword is a property's whole value. */
static bool
lxb_css_property_state_global(const lxb_css_syntax_token_t *token,
                              lxb_css_value_type_t *type)
{
    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return false;
    }

    *type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                  lxb_css_syntax_token_ident(token)->length);

    return *type == LXB_CSS_VALUE_INITIAL || *type == LXB_CSS_VALUE_INHERIT
           || *type == LXB_CSS_VALUE_UNSET || *type == LXB_CSS_VALUE_REVERT;
}


static bool
lxb_css_property_state_color_rgba_old(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token,
                                      lxb_css_value_color_t *color);
static bool
lxb_css_property_state_color_hsla_old(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token,
                                      lxb_css_value_color_hsla_t *hsl);

static bool
lxb_css_property_state_length(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token,
                              lxb_css_value_length_t *length)
{
    const lxb_css_data_t *unit;

    switch (token->type) {
        case LXB_CSS_SYNTAX_TOKEN_DIMENSION:
            unit = lxb_css_unit_absolute_relative_by_name(lxb_css_syntax_token_dimension(token)->str.data,
                                                          lxb_css_syntax_token_dimension(token)->str.length);
            if (unit == NULL) {
                return false;
            }

            length->num = lxb_css_syntax_token_dimension(token)->num.num;
            length->is_float = lxb_css_syntax_token_dimension(token)->num.is_float;
            length->unit = (lxb_css_unit_t) unit->unique;
            break;

        case LXB_CSS_SYNTAX_TOKEN_NUMBER:
            if (lxb_css_syntax_token_number(token)->num != 0) {
                return false;
            }

            /* css-values-4 §6: a unitless zero is a `<length>`; it is held as 0px, which Chrome 155 writes. */
            length->num = lxb_css_syntax_token_number(token)->num;
            length->is_float = lxb_css_syntax_token_number(token)->is_float;
            length->unit = LXB_CSS_UNIT_PX;
            break;

        default:
            return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

/* css-values-4 §10: a math function "can be used wherever such a value would be valid", so a FUNCTION token
   naming one is a value of `production` when §10.9's type of its tree, typed in that calculation context
   (§10.9.1), matches it: the tree, in the declaration's memory. NULL without consuming for a function that is
   no math function. The parse consumes a math function through its closing parenthesis, so refusing one fails
   the rule here: the stream is past the token the caller holds, and no grammar calling this takes a math
   function by another branch.
   Named residual: the border widths' <length>, the <percentage> state and the `flex` row's numbers do not read
   a math function yet. The next diff gives each this arm with its own production. Until then a math function there makes the declaration `__UNDEF`, which the host's
   cssd_undef_is_declaration re-judges. */
static lxb_css_math_node_t *
lxb_css_property_state_math(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                            lxb_css_math_production_t production)
{
    lxb_css_math_node_t *root;

    if (lxb_css_math_function_by_name(lxb_css_syntax_token_function(token)->data,
                                      lxb_css_syntax_token_function(token)->length)
        == LXB_CSS_MATH_FUNCTION__UNDEF)
    {
        return NULL;
    }

    root = lxb_css_math_parse(parser, token, production);

    if (root == NULL || lxb_css_math_type_is_failure(&root->type)
        || !lxb_css_math_type_matches(&root->type, production))
    {
        (void) lxb_css_parser_failed(parser);
        return NULL;
    }

    return root;
}

static bool
lxb_css_property_state_length_percentage_math(lxb_css_parser_t *parser,
                                              const lxb_css_syntax_token_t *token,
                                              lxb_css_value_length_percentage_t *lp)
{
    lxb_css_math_node_t *root = lxb_css_property_state_math(parser, token,
                                                            LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE);

    if (root == NULL) {
        return false;
    }

    lp->type = LXB_CSS_VALUE__MATH;
    lp->u.math = root;

    return true;
}

/* A whole-value math function of `production` for a row holding one <number> or <integer> (§10.12 checks a
   range on the result, so a negative one is taken where a literal is not): stores the tree in `*math` and
   LXB_CSS_VALUE__MATH in `*type`, and answers the rule's outcome when `token` is a FUNCTION; false for any
   other token, which the row's own arms read. */
static bool
lxb_css_property_state_value_math(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                                  lxb_css_math_production_t production, lxb_css_value_type_t *type,
                                  lxb_css_math_node_t **math, bool *outcome)
{
    if (token->type != LXB_CSS_SYNTAX_TOKEN_FUNCTION) {
        return false;
    }

    *math = lxb_css_property_state_math(parser, token, production);
    if (*math == NULL) {
        *outcome = lxb_css_parser_failed(parser);
        return true;
    }

    *type = LXB_CSS_VALUE__MATH;
    *outcome = lxb_css_parser_success(parser);

    return true;
}

static bool
lxb_css_property_state_length_percentage(lxb_css_parser_t *parser,
                                         const lxb_css_syntax_token_t *token,
                                         lxb_css_value_length_percentage_t *lp)
{
    const lxb_css_data_t *unit;

    switch (token->type) {
        case LXB_CSS_SYNTAX_TOKEN_FUNCTION:
            return lxb_css_property_state_length_percentage_math(parser, token, lp);

        case LXB_CSS_SYNTAX_TOKEN_DIMENSION:
            unit = lxb_css_unit_absolute_relative_by_name(lxb_css_syntax_token_dimension(token)->str.data,
                                                          lxb_css_syntax_token_dimension(token)->str.length);
            if (unit == NULL) {
                return false;
            }

            lp->type = LXB_CSS_VALUE__LENGTH;
            lp->u.length.num = lxb_css_syntax_token_dimension(token)->num.num;
            lp->u.length.is_float = lxb_css_syntax_token_dimension(token)->num.is_float;
            lp->u.length.unit = (lxb_css_unit_t) unit->unique;
            break;

        case LXB_CSS_SYNTAX_TOKEN_NUMBER:
            if (lxb_css_syntax_token_number(token)->num != 0) {
                return false;
            }

            /* css-values-4 §6: a unitless zero is a `<length>`, held as 0px as Chrome 155 writes it. */
            lp->type = LXB_CSS_VALUE__LENGTH;
            lp->u.length.num = lxb_css_syntax_token_number(token)->num;
            lp->u.length.is_float = lxb_css_syntax_token_number(token)->is_float;
            lp->u.length.unit = LXB_CSS_UNIT_PX;
            break;

        case LXB_CSS_SYNTAX_TOKEN_PERCENTAGE:
            lp->type = LXB_CSS_VALUE__PERCENTAGE;
            lp->u.percentage.num = lxb_css_syntax_token_percentage(token)->num;
            lp->u.percentage.is_float = lxb_css_syntax_token_percentage(token)->is_float;
            break;

        default:
            return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_number_length_percentage(lxb_css_parser_t *parser,
                                                const lxb_css_syntax_token_t *token,
                                                lxb_css_value_number_length_percentage_t *nlp)
{
    const lxb_css_data_t *unit;

    switch (token->type) {
        case LXB_CSS_SYNTAX_TOKEN_FUNCTION:
            /* css-values-4 §10.9.1: a position taking `<length-percentage> | <number>` is a <length-percentage>
               calculation context, and a math function there is a value of the position when §10.9's type of
               it matches either production. */
            if (lxb_css_math_function_by_name(lxb_css_syntax_token_function(token)->data,
                                              lxb_css_syntax_token_function(token)->length)
                == LXB_CSS_MATH_FUNCTION__UNDEF)
            {
                return false;
            }

            nlp->u.math = lxb_css_math_parse(parser, token, LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE);
            if (nlp->u.math == NULL || lxb_css_math_type_is_failure(&nlp->u.math->type)
                || (!lxb_css_math_type_matches(&nlp->u.math->type, LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE)
                    && !lxb_css_math_type_matches(&nlp->u.math->type, LXB_CSS_MATH_PRODUCTION_NUMBER)))
            {
                (void) lxb_css_parser_failed(parser);
                return false;
            }

            nlp->type = LXB_CSS_VALUE__MATH;
            return true;

        case LXB_CSS_SYNTAX_TOKEN_DIMENSION:
            unit = lxb_css_unit_absolute_relative_by_name(lxb_css_syntax_token_dimension(token)->str.data,
                                                          lxb_css_syntax_token_dimension(token)->str.length);
            if (unit == NULL) {
                return false;
            }

            nlp->type = LXB_CSS_VALUE__LENGTH;
            nlp->u.length.num = lxb_css_syntax_token_dimension(token)->num.num;
            nlp->u.length.is_float = lxb_css_syntax_token_dimension(token)->num.is_float;
            nlp->u.length.unit = (lxb_css_unit_t) unit->unique;
            break;

        case LXB_CSS_SYNTAX_TOKEN_NUMBER:
            nlp->type = LXB_CSS_VALUE__NUMBER;
            nlp->u.number.num = lxb_css_syntax_token_number(token)->num;
            nlp->u.number.is_float = lxb_css_syntax_token_number(token)->is_float;
            break;

        case LXB_CSS_SYNTAX_TOKEN_PERCENTAGE:
            nlp->type = LXB_CSS_VALUE__PERCENTAGE;
            nlp->u.percentage.num = lxb_css_syntax_token_percentage(token)->num;
            nlp->u.percentage.is_float = lxb_css_syntax_token_percentage(token)->is_float;
            break;

        default:
            return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_number_length(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token,
                                     lxb_css_value_number_length_t *nl)
{
    const lxb_css_data_t *unit;

    switch (token->type) {
        case LXB_CSS_SYNTAX_TOKEN_DIMENSION:
            unit = lxb_css_unit_absolute_relative_by_name(lxb_css_syntax_token_dimension(token)->str.data,
                                                          lxb_css_syntax_token_dimension(token)->str.length);
            if (unit == NULL) {
                return false;
            }

            nl->type = LXB_CSS_VALUE__LENGTH;
            nl->u.length.num = lxb_css_syntax_token_dimension(token)->num.num;
            nl->u.length.is_float = lxb_css_syntax_token_dimension(token)->num.is_float;
            nl->u.length.unit = (lxb_css_unit_t) unit->unique;
            break;

        case LXB_CSS_SYNTAX_TOKEN_NUMBER:
            nl->type = LXB_CSS_VALUE__NUMBER;
            nl->u.number.num = lxb_css_syntax_token_number(token)->num;
            nl->u.number.is_float = lxb_css_syntax_token_number(token)->is_float;
            break;

        default:
            return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_number(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token,
                              lxb_css_value_number_t *number)
{
    if (token->type != LXB_CSS_SYNTAX_TOKEN_NUMBER) {
        return false;
    }

    number->num = lxb_css_syntax_token_number(token)->num;
    number->is_float = lxb_css_syntax_token_number(token)->is_float;

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_integer(lxb_css_parser_t *parser,
                               const lxb_css_syntax_token_t *token,
                               lxb_css_value_integer_t *intg)
{
    long ln;
    double num;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_NUMBER) {
        return false;
    }

    num = lxb_css_syntax_token_number(token)->num;
    ln = lexbor_conv_double_to_long(num);

    num = num - (double) ln;

    if (num < 0.0 || num > 0.0) {
        return false;
    }

    intg->num = ln;

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_percentage(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token,
                                  lxb_css_value_percentage_t *perc)
{
    if (token->type != LXB_CSS_SYNTAX_TOKEN_PERCENTAGE) {
        return false;
    }

    perc->num = lxb_css_syntax_token_percentage(token)->num;
    perc->is_float = lxb_css_syntax_token_percentage(token)->is_float;

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_number_percentage_none(lxb_css_parser_t *parser,
                                              const lxb_css_syntax_token_t *token,
                                              lxb_css_value_number_percentage_t *np)
{
    double num;
    lxb_css_value_type_t type;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_NUMBER) {
        np->type = LXB_CSS_VALUE__NUMBER;
    }
    else if (token->type == LXB_CSS_SYNTAX_TOKEN_PERCENTAGE) {
        np->type = LXB_CSS_VALUE__PERCENTAGE;
    }
    else if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        if (type != LXB_CSS_VALUE_NONE) {
            return false;
        }

        np->type = LXB_CSS_VALUE_NONE;

        lxb_css_syntax_parser_consume(parser);

        return true;
    }
    else {
        return false;
    }

    num = lxb_css_syntax_token_number(token)->num;

    np->u.number.num = num;
    np->u.number.is_float = lxb_css_syntax_token_number(token)->is_float;

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_percentage_none(lxb_css_parser_t *parser,
                                       const lxb_css_syntax_token_t *token,
                                       lxb_css_value_percentage_type_t *np)
{
    double num;
    lxb_css_value_type_t type;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_PERCENTAGE) {
        np->type = LXB_CSS_VALUE__PERCENTAGE;
    }
    else if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        if (type != LXB_CSS_VALUE_NONE) {
            return false;
        }

        np->type = LXB_CSS_VALUE_NONE;

        lxb_css_syntax_parser_consume(parser);

        return true;
    }
    else {
        return false;
    }

    num = lxb_css_syntax_token_number(token)->num;

    np->percentage.num = num;
    np->percentage.is_float = lxb_css_syntax_token_number(token)->is_float;

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_number_percentage(lxb_css_parser_t *parser,
                                         const lxb_css_syntax_token_t *token,
                                         lxb_css_value_number_percentage_t *np)
{
    double num;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_NUMBER) {
        np->type = LXB_CSS_VALUE__NUMBER;
    }
    else if (token->type == LXB_CSS_SYNTAX_TOKEN_PERCENTAGE) {
        np->type = LXB_CSS_VALUE__PERCENTAGE;
    }
    else {
        return false;
    }

    num = lxb_css_syntax_token_number(token)->num;

    np->u.number.num = num;
    np->u.number.is_float = lxb_css_syntax_token_number(token)->is_float;

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_angle(lxb_css_parser_t *parser,
                             const lxb_css_syntax_token_t *token,
                             lxb_css_value_angle_t *angle)
{
    const lxb_css_data_t *unit;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_DIMENSION) {
        return false;
    }

    unit = lxb_css_unit_angle_by_name(lxb_css_syntax_token_dimension(token)->str.data,
                                      lxb_css_syntax_token_dimension(token)->str.length);
    if (unit == NULL) {
        return false;
    }

    angle->num = lxb_css_syntax_token_dimension(token)->num.num;
    angle->is_float = lxb_css_syntax_token_dimension(token)->num.is_float;
    angle->unit = (lxb_css_unit_angle_t) unit->unique;

    lxb_css_syntax_parser_consume(parser);

    return true;
}

bool
lxb_css_property_state_width_handler(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token,
                                     lxb_css_property_width_t *width)
{
    lxb_css_value_type_t type;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        switch (type) {
            case LXB_CSS_VALUE_AUTO:
            case LXB_CSS_VALUE_MIN_CONTENT:
            case LXB_CSS_VALUE_MAX_CONTENT:
            case LXB_CSS_VALUE_FIT_CONTENT:
                width->type = type;
                break;

            default:
                return false;
        }

        lxb_css_syntax_parser_consume(parser);

        return true;
    }

    return lxb_css_property_state_length_percentage(parser, token,
                                   (lxb_css_value_length_percentage_t *)width);
}

static bool
lxb_css_property_state_hue(lxb_css_parser_t *parser,
                           const lxb_css_syntax_token_t *token,
                           lxb_css_value_hue_t *hue)
{
    const lxb_css_data_t *unit;

    switch (token->type) {
        case LXB_CSS_SYNTAX_TOKEN_DIMENSION:
            unit = lxb_css_unit_angle_by_name(lxb_css_syntax_token_dimension(token)->str.data,
                                              lxb_css_syntax_token_dimension(token)->str.length);
            if (unit == NULL) {
                return false;
            }

            hue->type = LXB_CSS_VALUE__ANGLE;
            hue->u.angle.num = lxb_css_syntax_token_dimension(token)->num.num;
            hue->u.angle.is_float = lxb_css_syntax_token_dimension(token)->num.is_float;
            hue->u.angle.unit = (lxb_css_unit_angle_t) unit->unique;
            break;

        case LXB_CSS_SYNTAX_TOKEN_NUMBER:
            hue->type = LXB_CSS_VALUE__NUMBER;
            hue->u.number.num = lxb_css_syntax_token_number(token)->num;
            hue->u.number.is_float = lxb_css_syntax_token_number(token)->is_float;
            break;

        default:
            return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

lxb_inline bool
lxb_css_property_state_hue_none(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token,
                                lxb_css_value_hue_t *hue)
{
    lxb_css_value_type_t type;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_property_state_hue(parser, token, hue);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    if (type != LXB_CSS_VALUE_NONE) {
        return false;
    }

    hue->type = LXB_CSS_VALUE_NONE;

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_color_hex(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token,
                                 lxb_css_value_color_t *color)
{
    size_t length;
    uint32_t chex;
    lxb_char_t ch;
    const lxb_char_t *end, *p;
    lxb_css_value_color_hex_rgba_t *rgba;

    length = token->types.hash.length;

    if (length > 8) {
        return false;
    }

    p = token->types.hash.data;
    end = p + length;

    chex = 0;

    while (p < end) {
        ch = lexbor_str_res_map_lowercase[lexbor_str_res_map_hex[*p]];

        if (ch == 0xff) {
            return false;
        }

        chex = chex << 4 | ch;

        p++;
    }

    rgba = &color->u.hex.rgba;

    switch (length) {
        case 3:
            rgba->r = chex >> 8;
            rgba->g = chex >> 4 & ~LXB_CSS_PROPERTY_STATE_HEX_MASK(4);
            rgba->b = chex & ~LXB_CSS_PROPERTY_STATE_HEX_MASK(4);
            rgba->a = 0xff;

            color->u.hex.type = LXB_CSS_PROPERTY_COLOR_HEX_TYPE_3;
            break;

        case 4:
            rgba->r = chex >> 12;
            rgba->g = chex >> 8 & ~LXB_CSS_PROPERTY_STATE_HEX_MASK(4);
            rgba->b = chex >> 4 & ~LXB_CSS_PROPERTY_STATE_HEX_MASK(4);
            rgba->a = chex & ~LXB_CSS_PROPERTY_STATE_HEX_MASK(4);

            color->u.hex.type = LXB_CSS_PROPERTY_COLOR_HEX_TYPE_4;
            break;

        case 6:
            rgba->r = chex >> 16;
            rgba->g = chex >> 8 & ~LXB_CSS_PROPERTY_STATE_HEX_MASK(8);
            rgba->b = chex & ~LXB_CSS_PROPERTY_STATE_HEX_MASK(8);
            rgba->a = 0xff;

            color->u.hex.type = LXB_CSS_PROPERTY_COLOR_HEX_TYPE_6;
            break;

        case 8:
            rgba->r = chex >> 24;
            rgba->g = chex >> 16 & ~LXB_CSS_PROPERTY_STATE_HEX_MASK(8);
            rgba->b = chex >> 8 & ~LXB_CSS_PROPERTY_STATE_HEX_MASK(8);
            rgba->a = chex & ~LXB_CSS_PROPERTY_STATE_HEX_MASK(8);

            color->u.hex.type = LXB_CSS_PROPERTY_COLOR_HEX_TYPE_8;
            break;

        default:
            return false;
    }

    color->type = LXB_CSS_COLOR_HEX;

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_color_rgba(lxb_css_parser_t *parser,
                                  lxb_css_value_color_t *color)
{
    bool res;
    lxb_css_color_type_t type;
    lxb_css_value_color_rgba_t *rgb;
    const lxb_css_syntax_token_t *token;

    rgb = &color->u.rgb;

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_number_percentage_none(parser, token, &rgb->r);
    if (res == false) {
        return false;
    }

    type = rgb->r.type;

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN_COMMA) {
        /* Deprecated format. */

        if (type == LXB_CSS_VALUE_NONE) {
            return false;
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        rgb->old = true;

        return lxb_css_property_state_color_rgba_old(parser, token, color);
    }

    res = lxb_css_property_state_number_percentage_none(parser, token, &rgb->g);
    if (res == false) {
        return false;
    }

    if (type != rgb->g.type) {
        if (type == LXB_CSS_VALUE_NONE) {
            type = rgb->g.type;
        }
        else if (rgb->g.type != LXB_CSS_VALUE_NONE) {
            return false;
        }
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_number_percentage_none(parser, token, &rgb->b);
    if (res == false) {
        return false;
    }

    if (type != rgb->b.type && type != LXB_CSS_VALUE_NONE
        && rgb->b.type != LXB_CSS_VALUE_NONE)
    {
            return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN_DELIM) {
        if (lxb_css_syntax_token_delim(token)->character != '/') {
            return false;
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }
    else if (token->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        lxb_css_syntax_parser_consume(parser);
        return true;
    }
    else {
        return false;
    }

    res = lxb_css_property_state_number_percentage_none(parser, token, &rgb->a);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_color_rgba_old(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token,
                                      lxb_css_value_color_t *color)
{
    bool res;
    lxb_css_value_color_rgba_t *rgb;

    rgb = &color->u.rgb;

    res = lxb_css_property_state_number_percentage(parser, token, &rgb->g);
    if (res == false) {
        return false;
    }

    if (rgb->r.type != rgb->g.type) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type != LXB_CSS_SYNTAX_TOKEN_COMMA) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_number_percentage(parser, token, &rgb->b);
    if (res == false) {
        return false;
    }

    if (rgb->r.type != rgb->b.type) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        lxb_css_syntax_parser_consume(parser);
        return true;
    }
    else if (token->type != LXB_CSS_SYNTAX_TOKEN_COMMA) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_number_percentage(parser, token, &rgb->a);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_color_hsla(lxb_css_parser_t *parser,
                                  lxb_css_value_color_t *color)
{
    bool res;
    lxb_css_value_color_hsla_t *hsl;
    const lxb_css_syntax_token_t *token;

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    hsl = &color->u.hsl;

    res = lxb_css_property_state_hue_none(parser, token, &hsl->h);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN_COMMA) {
        /* Deprecated format. */

        if (hsl->h.type == LXB_CSS_VALUE_NONE) {
            return false;
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        hsl->old = true;

        return lxb_css_property_state_color_hsla_old(parser, token, hsl);
    }

    res = lxb_css_property_state_percentage_none(parser, token, &hsl->s);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_percentage_none(parser, token, &hsl->l);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN_DELIM) {
        if (lxb_css_syntax_token_delim(token)->character != '/') {
            return false;
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }
    else if (token->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        lxb_css_syntax_parser_consume(parser);
        return true;
    }

    res = lxb_css_property_state_number_percentage_none(parser, token, &hsl->a);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_color_hsla_old(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token,
                                      lxb_css_value_color_hsla_t *hsl)
{
    bool res;

    res = lxb_css_property_state_percentage(parser, token, &hsl->s.percentage);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type != LXB_CSS_SYNTAX_TOKEN_COMMA) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_percentage(parser, token, &hsl->l.percentage);
    if (res == false) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        goto done;
    }
    else if (token->type != LXB_CSS_SYNTAX_TOKEN_COMMA) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_number_percentage(parser, token, &hsl->a);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        return false;
    }

done:

    lxb_css_syntax_parser_consume(parser);

    hsl->s.type = LXB_CSS_VALUE__PERCENTAGE;
    hsl->l.type = LXB_CSS_VALUE__PERCENTAGE;

    return true;
}

static bool
lxb_css_property_state_color_lab(lxb_css_parser_t *parser,
                                 lxb_css_value_color_t *color)
{
    bool res;
    lxb_css_value_color_lab_t *lab;
    const lxb_css_syntax_token_t *token;

    lab = &color->u.lab;

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_number_percentage_none(parser, token, &lab->l);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_number_percentage_none(parser, token, &lab->a);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_number_percentage_none(parser, token, &lab->b);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN_DELIM) {
        if (lxb_css_syntax_token_delim(token)->character != '/') {
            return false;
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }
    else if (token->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        lxb_css_syntax_parser_consume(parser);
        return true;
    }
    else {
        return false;
    }

    res = lxb_css_property_state_number_percentage_none(parser, token,
                                                        &lab->alpha);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static bool
lxb_css_property_state_color_lch(lxb_css_parser_t *parser,
                                 lxb_css_value_color_t *color)
{
    bool res;
    lxb_css_value_color_lch_t *lch;
    const lxb_css_syntax_token_t *token;

    lch = &color->u.lch;

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_number_percentage_none(parser, token, &lch->l);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_number_percentage_none(parser, token, &lch->c);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_hue_none(parser, token, &lch->h);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN_DELIM) {
        if (lxb_css_syntax_token_delim(token)->character != '/') {
            return false;
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }
    else if (token->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        lxb_css_syntax_parser_consume(parser);
        return true;
    }
    else {
        return false;
    }

    res = lxb_css_property_state_number_percentage_none(parser, token, &lch->a);
    if (res == false) {
        return false;
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

/* CSS Color 4 §10.1: `color( <colorspace-params> [ / [ <alpha-value> | none ] ]? )`, each colorspace's three
   components `<number> | <percentage> | none`, where every space's percent reference range is 0% = 0.0, 100% =
   1.0 (§10.2 to §10.9). A comma is an error. The alpha is clamped at parse time (§16.1.2). */
static bool
lxb_css_property_state_color_function(lxb_css_parser_t *parser,
                                      lxb_css_value_color_t *color)
{
    lxb_css_value_color_function_t *fn = &color->u.function;
    const lxb_css_syntax_token_t *token;
    lxb_css_value_number_percentage_t np;
    double v;

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return false;
    }

    fn->space = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                      lxb_css_syntax_token_ident(token)->length);
    switch (fn->space) {
        case LXB_CSS_VALUE_SRGB:
        case LXB_CSS_VALUE_SRGB_LINEAR:
        case LXB_CSS_VALUE_DISPLAY_P3:
        case LXB_CSS_VALUE_DISPLAY_P3_LINEAR:
        case LXB_CSS_VALUE_A98_RGB:
        case LXB_CSS_VALUE_PROPHOTO_RGB:
        case LXB_CSS_VALUE_REC2020:
        case LXB_CSS_VALUE_XYZ_D50:
        case LXB_CSS_VALUE_XYZ_D65:
            break;

        /* §10.8: "xyz is an alias for xyz-d65". */
        case LXB_CSS_VALUE_XYZ:
            fn->space = LXB_CSS_VALUE_XYZ_D65;
            break;

        default:
            return false;
    }

    lxb_css_syntax_parser_consume(parser);
    fn->none = 0;
    fn->alpha = 1.0;

    for (unsigned i = 0; i < 4; i++) {
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        if (i == 3) {
            if (token->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
                break;
            }

            if (token->type != LXB_CSS_SYNTAX_TOKEN_DELIM
                || lxb_css_syntax_token_delim(token)->character != '/')
            {
                return false;
            }

            lxb_css_syntax_parser_consume(parser);
            token = lxb_css_syntax_parser_token_wo_ws(parser);
            lxb_css_property_state_check_token(parser, token);
        }

        if (!lxb_css_property_state_number_percentage_none(parser, token, &np)) {
            return false;
        }

        v = np.type == LXB_CSS_VALUE__PERCENTAGE ? np.u.number.num / 100.0
            : np.type == LXB_CSS_VALUE__NUMBER ? np.u.number.num : 0.0;
        if (np.type == LXB_CSS_VALUE_NONE) {
            fn->none |= 1u << i;
        }

        if (i < 3) {
            fn->c[i] = v;
        }
        else {
            fn->alpha = v < 0.0 ? 0.0 : (v > 1.0 ? 1.0 : v);
            token = lxb_css_syntax_parser_token_wo_ws(parser);
            lxb_css_property_state_check_token(parser, token);
        }
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

/* One `<color>` that holds no other colour. Returns as lxb_css_property_state_color_handler does. */
static bool
lxb_css_property_state_color_leaf(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token,
                                  lxb_css_value_color_t *color,
                                  lxb_status_t *status)
{
    bool res;
    lxb_css_value_type_t type;

    *status = LXB_STATUS_OK;

    switch (token->type) {
        case LXB_CSS_SYNTAX_TOKEN_HASH:
            color->type = LXB_CSS_VALUE_HEX;

            return lxb_css_property_state_color_hex(parser, token, color);

        case LXB_CSS_SYNTAX_TOKEN_FUNCTION:
            type = lxb_css_value_by_name(lxb_css_syntax_token_function(token)->data,
                                         lxb_css_syntax_token_function(token)->length);
            color->type = type;

            switch (type) {
                /* <color> */
                case LXB_CSS_VALUE_RGB:
                case LXB_CSS_VALUE_RGBA:
                    res = lxb_css_property_state_color_rgba(parser, color);
                    break;

                case LXB_CSS_VALUE_HSL:
                case LXB_CSS_VALUE_HSLA:
                case LXB_CSS_VALUE_HWB:
                    res = lxb_css_property_state_color_hsla(parser, color);
                    break;

                case LXB_CSS_VALUE_LAB:
                case LXB_CSS_VALUE_OKLAB:
                    res = lxb_css_property_state_color_lab(parser, color);
                    break;

                case LXB_CSS_VALUE_LCH:
                case LXB_CSS_VALUE_OKLCH:
                    res = lxb_css_property_state_color_lch(parser, color);
                    break;

                case LXB_CSS_VALUE_COLOR:
                    res = lxb_css_property_state_color_function(parser, color);
                    break;

                default:
                    *status = LXB_STATUS_OK;
                    return false;
            }

            if (!res) {
                *status = LXB_STATUS_ERROR_UNEXPECTED_DATA;
            }

            return res;

        case LXB_CSS_SYNTAX_TOKEN_IDENT:
            type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                         lxb_css_syntax_token_ident(token)->length);
            switch (type) {
                /* <color> */
                case LXB_CSS_VALUE_CURRENTCOLOR:
                /* <system-color> */
                case LXB_CSS_VALUE_CANVAS:
                case LXB_CSS_VALUE_CANVASTEXT:
                case LXB_CSS_VALUE_LINKTEXT:
                case LXB_CSS_VALUE_VISITEDTEXT:
                case LXB_CSS_VALUE_ACTIVETEXT:
                case LXB_CSS_VALUE_BUTTONFACE:
                case LXB_CSS_VALUE_BUTTONTEXT:
                case LXB_CSS_VALUE_BUTTONBORDER:
                case LXB_CSS_VALUE_FIELD:
                case LXB_CSS_VALUE_FIELDTEXT:
                case LXB_CSS_VALUE_HIGHLIGHT:
                case LXB_CSS_VALUE_HIGHLIGHTTEXT:
                case LXB_CSS_VALUE_SELECTEDITEM:
                case LXB_CSS_VALUE_SELECTEDITEMTEXT:
                case LXB_CSS_VALUE_MARK:
                case LXB_CSS_VALUE_MARKTEXT:
                case LXB_CSS_VALUE_GRAYTEXT:
                case LXB_CSS_VALUE_ACCENTCOLOR:
                case LXB_CSS_VALUE_ACCENTCOLORTEXT:
                /* <absolute-color-base> */
                case LXB_CSS_VALUE_TRANSPARENT:
                /* <named-color> */
                case LXB_CSS_VALUE_ALICEBLUE:
                case LXB_CSS_VALUE_ANTIQUEWHITE:
                case LXB_CSS_VALUE_AQUA:
                case LXB_CSS_VALUE_AQUAMARINE:
                case LXB_CSS_VALUE_AZURE:
                case LXB_CSS_VALUE_BEIGE:
                case LXB_CSS_VALUE_BISQUE:
                case LXB_CSS_VALUE_BLACK:
                case LXB_CSS_VALUE_BLANCHEDALMOND:
                case LXB_CSS_VALUE_BLUE:
                case LXB_CSS_VALUE_BLUEVIOLET:
                case LXB_CSS_VALUE_BROWN:
                case LXB_CSS_VALUE_BURLYWOOD:
                case LXB_CSS_VALUE_CADETBLUE:
                case LXB_CSS_VALUE_CHARTREUSE:
                case LXB_CSS_VALUE_CHOCOLATE:
                case LXB_CSS_VALUE_CORAL:
                case LXB_CSS_VALUE_CORNFLOWERBLUE:
                case LXB_CSS_VALUE_CORNSILK:
                case LXB_CSS_VALUE_CRIMSON:
                case LXB_CSS_VALUE_CYAN:
                case LXB_CSS_VALUE_DARKBLUE:
                case LXB_CSS_VALUE_DARKCYAN:
                case LXB_CSS_VALUE_DARKGOLDENROD:
                case LXB_CSS_VALUE_DARKGRAY:
                case LXB_CSS_VALUE_DARKGREEN:
                case LXB_CSS_VALUE_DARKGREY:
                case LXB_CSS_VALUE_DARKKHAKI:
                case LXB_CSS_VALUE_DARKMAGENTA:
                case LXB_CSS_VALUE_DARKOLIVEGREEN:
                case LXB_CSS_VALUE_DARKORANGE:
                case LXB_CSS_VALUE_DARKORCHID:
                case LXB_CSS_VALUE_DARKRED:
                case LXB_CSS_VALUE_DARKSALMON:
                case LXB_CSS_VALUE_DARKSEAGREEN:
                case LXB_CSS_VALUE_DARKSLATEBLUE:
                case LXB_CSS_VALUE_DARKSLATEGRAY:
                case LXB_CSS_VALUE_DARKSLATEGREY:
                case LXB_CSS_VALUE_DARKTURQUOISE:
                case LXB_CSS_VALUE_DARKVIOLET:
                case LXB_CSS_VALUE_DEEPPINK:
                case LXB_CSS_VALUE_DEEPSKYBLUE:
                case LXB_CSS_VALUE_DIMGRAY:
                case LXB_CSS_VALUE_DIMGREY:
                case LXB_CSS_VALUE_DODGERBLUE:
                case LXB_CSS_VALUE_FIREBRICK:
                case LXB_CSS_VALUE_FLORALWHITE:
                case LXB_CSS_VALUE_FORESTGREEN:
                case LXB_CSS_VALUE_FUCHSIA:
                case LXB_CSS_VALUE_GAINSBORO:
                case LXB_CSS_VALUE_GHOSTWHITE:
                case LXB_CSS_VALUE_GOLD:
                case LXB_CSS_VALUE_GOLDENROD:
                case LXB_CSS_VALUE_GRAY:
                case LXB_CSS_VALUE_GREEN:
                case LXB_CSS_VALUE_GREENYELLOW:
                case LXB_CSS_VALUE_GREY:
                case LXB_CSS_VALUE_HONEYDEW:
                case LXB_CSS_VALUE_HOTPINK:
                case LXB_CSS_VALUE_INDIANRED:
                case LXB_CSS_VALUE_INDIGO:
                case LXB_CSS_VALUE_IVORY:
                case LXB_CSS_VALUE_KHAKI:
                case LXB_CSS_VALUE_LAVENDER:
                case LXB_CSS_VALUE_LAVENDERBLUSH:
                case LXB_CSS_VALUE_LAWNGREEN:
                case LXB_CSS_VALUE_LEMONCHIFFON:
                case LXB_CSS_VALUE_LIGHTBLUE:
                case LXB_CSS_VALUE_LIGHTCORAL:
                case LXB_CSS_VALUE_LIGHTCYAN:
                case LXB_CSS_VALUE_LIGHTGOLDENRODYELLOW:
                case LXB_CSS_VALUE_LIGHTGRAY:
                case LXB_CSS_VALUE_LIGHTGREEN:
                case LXB_CSS_VALUE_LIGHTGREY:
                case LXB_CSS_VALUE_LIGHTPINK:
                case LXB_CSS_VALUE_LIGHTSALMON:
                case LXB_CSS_VALUE_LIGHTSEAGREEN:
                case LXB_CSS_VALUE_LIGHTSKYBLUE:
                case LXB_CSS_VALUE_LIGHTSLATEGRAY:
                case LXB_CSS_VALUE_LIGHTSLATEGREY:
                case LXB_CSS_VALUE_LIGHTSTEELBLUE:
                case LXB_CSS_VALUE_LIGHTYELLOW:
                case LXB_CSS_VALUE_LIME:
                case LXB_CSS_VALUE_LIMEGREEN:
                case LXB_CSS_VALUE_LINEN:
                case LXB_CSS_VALUE_MAGENTA:
                case LXB_CSS_VALUE_MAROON:
                case LXB_CSS_VALUE_MEDIUMAQUAMARINE:
                case LXB_CSS_VALUE_MEDIUMBLUE:
                case LXB_CSS_VALUE_MEDIUMORCHID:
                case LXB_CSS_VALUE_MEDIUMPURPLE:
                case LXB_CSS_VALUE_MEDIUMSEAGREEN:
                case LXB_CSS_VALUE_MEDIUMSLATEBLUE:
                case LXB_CSS_VALUE_MEDIUMSPRINGGREEN:
                case LXB_CSS_VALUE_MEDIUMTURQUOISE:
                case LXB_CSS_VALUE_MEDIUMVIOLETRED:
                case LXB_CSS_VALUE_MIDNIGHTBLUE:
                case LXB_CSS_VALUE_MINTCREAM:
                case LXB_CSS_VALUE_MISTYROSE:
                case LXB_CSS_VALUE_MOCCASIN:
                case LXB_CSS_VALUE_NAVAJOWHITE:
                case LXB_CSS_VALUE_NAVY:
                case LXB_CSS_VALUE_OLDLACE:
                case LXB_CSS_VALUE_OLIVE:
                case LXB_CSS_VALUE_OLIVEDRAB:
                case LXB_CSS_VALUE_ORANGE:
                case LXB_CSS_VALUE_ORANGERED:
                case LXB_CSS_VALUE_ORCHID:
                case LXB_CSS_VALUE_PALEGOLDENROD:
                case LXB_CSS_VALUE_PALEGREEN:
                case LXB_CSS_VALUE_PALETURQUOISE:
                case LXB_CSS_VALUE_PALEVIOLETRED:
                case LXB_CSS_VALUE_PAPAYAWHIP:
                case LXB_CSS_VALUE_PEACHPUFF:
                case LXB_CSS_VALUE_PERU:
                case LXB_CSS_VALUE_PINK:
                case LXB_CSS_VALUE_PLUM:
                case LXB_CSS_VALUE_POWDERBLUE:
                case LXB_CSS_VALUE_PURPLE:
                case LXB_CSS_VALUE_REBECCAPURPLE:
                case LXB_CSS_VALUE_RED:
                case LXB_CSS_VALUE_ROSYBROWN:
                case LXB_CSS_VALUE_ROYALBLUE:
                case LXB_CSS_VALUE_SADDLEBROWN:
                case LXB_CSS_VALUE_SALMON:
                case LXB_CSS_VALUE_SANDYBROWN:
                case LXB_CSS_VALUE_SEAGREEN:
                case LXB_CSS_VALUE_SEASHELL:
                case LXB_CSS_VALUE_SIENNA:
                case LXB_CSS_VALUE_SILVER:
                case LXB_CSS_VALUE_SKYBLUE:
                case LXB_CSS_VALUE_SLATEBLUE:
                case LXB_CSS_VALUE_SLATEGRAY:
                case LXB_CSS_VALUE_SLATEGREY:
                case LXB_CSS_VALUE_SNOW:
                case LXB_CSS_VALUE_SPRINGGREEN:
                case LXB_CSS_VALUE_STEELBLUE:
                case LXB_CSS_VALUE_TAN:
                case LXB_CSS_VALUE_TEAL:
                case LXB_CSS_VALUE_THISTLE:
                case LXB_CSS_VALUE_TOMATO:
                case LXB_CSS_VALUE_TURQUOISE:
                case LXB_CSS_VALUE_VIOLET:
                case LXB_CSS_VALUE_WHEAT:
                case LXB_CSS_VALUE_WHITE:
                case LXB_CSS_VALUE_WHITESMOKE:
                case LXB_CSS_VALUE_YELLOW:
                case LXB_CSS_VALUE_YELLOWGREEN:
                    color->type = type;
                    break;

                default:
                    return false;
            }

            break;

        default:
            return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

static lxb_css_value_type_t
lxb_css_property_state_color_function_type(const lxb_css_syntax_token_t *token)
{
    if (token->type != LXB_CSS_SYNTAX_TOKEN_FUNCTION) {
        return LXB_CSS_VALUE__UNDEF;
    }

    return lxb_css_value_by_name(lxb_css_syntax_token_function(token)->data,
                                 lxb_css_syntax_token_function(token)->length);
}

static lxb_css_value_type_t
lxb_css_property_state_ident_type(const lxb_css_syntax_token_t *token)
{
    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return LXB_CSS_VALUE__UNDEF;
    }

    return lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
}

/* css-color-5 §3's `<percentage [0,100]>` of a color-mix() argument: a percentage token in range ("Negative
   percentages are specifically disallowed"), or a math function of the <percentage> type (css-values-4
   §10.12 clamps its result where it is used). 1 parsed and consumed, 0 not a percentage, -1 refused. */
static int
lxb_css_property_state_color_mix_pct(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                                     lxb_css_value_color_mix_percentage_t *pct)
{
    lxb_css_math_node_t *root;
    double num;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_PERCENTAGE) {
        num = lxb_css_syntax_token_percentage(token)->num;
        if (!(num >= 0.0 && num <= 100.0)) {
            return -1;
        }

        pct->type = LXB_CSS_VALUE__PERCENTAGE;
        pct->num = num;
        lxb_css_syntax_parser_consume(parser);
        return 1;
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_FUNCTION
        || lxb_css_math_function_by_name(lxb_css_syntax_token_function(token)->data,
                                         lxb_css_syntax_token_function(token)->length)
           == LXB_CSS_MATH_FUNCTION__UNDEF)
    {
        return 0;
    }

    root = lxb_css_math_parse(parser, token, LXB_CSS_MATH_PRODUCTION_PERCENTAGE);
    if (root == NULL || lxb_css_math_type_is_failure(&root->type)
        || !lxb_css_math_type_matches(&root->type, LXB_CSS_MATH_PRODUCTION_PERCENTAGE))
    {
        return -1;
    }

    pct->type = LXB_CSS_VALUE__MATH;
    pct->math = root;
    return 1;
}

/* CSS Color 4 §13.3's `<color-interpolation-method>` and its comma at the front of a color-mix(), when the first
   token is `in`: `in <rectangular-color-space>` or `in <polar-color-space> <hue-interpolation-method>?`, where
   §13.6's method is `[ shorter | longer | increasing | decreasing ] hue`. `*token` is advanced past the comma.
   False for a method this grammar refuses. */
static bool
lxb_css_property_state_color_mix_method(lxb_css_parser_t *parser, const lxb_css_syntax_token_t **token,
                                        lxb_css_value_color_mix_t *mix)
{
    const lxb_css_syntax_token_t *t = *token;
    bool polar;

    mix->space = LXB_CSS_VALUE__UNDEF;
    mix->hue = LXB_CSS_VALUE__UNDEF;

    if (lxb_css_property_state_ident_type(t) != LXB_CSS_VALUE_IN) {
        return true;
    }

    lxb_css_syntax_parser_consume(parser);
    t = lxb_css_syntax_parser_token_wo_ws(parser);
    if (t == NULL) {
        return false;
    }

    mix->space = lxb_css_property_state_ident_type(t);
    switch (mix->space) {
        case LXB_CSS_VALUE_SRGB: case LXB_CSS_VALUE_SRGB_LINEAR: case LXB_CSS_VALUE_DISPLAY_P3:
        case LXB_CSS_VALUE_DISPLAY_P3_LINEAR: case LXB_CSS_VALUE_A98_RGB: case LXB_CSS_VALUE_PROPHOTO_RGB:
        case LXB_CSS_VALUE_REC2020: case LXB_CSS_VALUE_LAB: case LXB_CSS_VALUE_OKLAB:
        case LXB_CSS_VALUE_XYZ_D50: case LXB_CSS_VALUE_XYZ_D65:
            polar = false;
            break;

        case LXB_CSS_VALUE_XYZ:
            mix->space = LXB_CSS_VALUE_XYZ_D65;
            polar = false;
            break;

        case LXB_CSS_VALUE_HSL: case LXB_CSS_VALUE_HWB: case LXB_CSS_VALUE_LCH: case LXB_CSS_VALUE_OKLCH:
            polar = true;
            break;

        default:
            return false;
    }

    lxb_css_syntax_parser_consume(parser);
    t = lxb_css_syntax_parser_token_wo_ws(parser);
    if (t == NULL) {
        return false;
    }

    if (polar && t->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        mix->hue = lxb_css_property_state_ident_type(t);
        if (mix->hue != LXB_CSS_VALUE_SHORTER && mix->hue != LXB_CSS_VALUE_LONGER
            && mix->hue != LXB_CSS_VALUE_INCREASING && mix->hue != LXB_CSS_VALUE_DECREASING)
        {
            return false;
        }

        lxb_css_syntax_parser_consume(parser);
        t = lxb_css_syntax_parser_token_wo_ws(parser);
        if (t == NULL || lxb_css_property_state_ident_type(t) != LXB_CSS_VALUE_HUE) {
            return false;
        }

        lxb_css_syntax_parser_consume(parser);
        t = lxb_css_syntax_parser_token_wo_ws(parser);
        if (t == NULL) {
            return false;
        }
    }

    if (t->type != LXB_CSS_SYNTAX_TOKEN_COMMA) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);
    *token = lxb_css_syntax_parser_token_wo_ws(parser);
    return *token != NULL;
}

/* After a percentage this state consumed, the next token, or NULL for the allocation floor. */
#define lxb_css_property_state_color_after_pct(took, parser, token)                       \
    ((took) > 0 ? ((token) = lxb_css_syntax_parser_token_wo_ws(parser)) != NULL : true)

/*
 * A `<color>`, including css-color-5 §7's `light-dark( <color>, <color> )` and §3's `color-mix(
 * <color-interpolation-method>? , [ <color> && <percentage [0,100]>? ]#{2} )` at any depth, walked with a heap
 * stack of the functions still open, so nesting costs no C stack. Each child colour is in mraw. color-mix()
 * takes exactly two colours, as Chrome 155 does (one and three are refused, css6-chrome/fn-light-pref.txt).
 * Return:
 *     true  and status always LXB_STATUS_OK — token consumed, ok.
 *     false and status != LXB_STATUS_OK     — token consumed, not ok.
 *     false and status == LXB_STATUS_OK     — token not consumed, not ok.
 */
static bool
lxb_css_property_state_color_handler(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token,
                                     lxb_css_value_color_t *color,
                                     lxb_status_t *status)
{
    lxb_css_value_color_t **open = NULL, **grown, *fn, *kids[2];
    unsigned *arg = NULL, *grown_arg;
    size_t n = 0, cap = 0;
    lxb_css_value_type_t type;
    lxb_css_value_color_mix_percentage_t *pct;
    lexbor_mraw_t *mraw = parser->memory->mraw;
    int took;

    *status = LXB_STATUS_OK;

    type = lxb_css_property_state_color_function_type(token);
    if (type != LXB_CSS_VALUE_LIGHT_DARK && type != LXB_CSS_VALUE_COLOR_MIX) {
        return lxb_css_property_state_color_leaf(parser, token, color, status);
    }

    for (;;) {
        /* Open every light-dark() and color-mix() at the front of this argument, descending into its first
           colour. */
        for (;;) {
            type = lxb_css_property_state_color_function_type(token);
            if (type != LXB_CSS_VALUE_LIGHT_DARK && type != LXB_CSS_VALUE_COLOR_MIX) {
                break;
            }

            if (n == cap) {
                cap = cap ? cap * 2 : 8;
                grown = lexbor_realloc(open, cap * sizeof(*open));
                if (grown == NULL) {
                    goto memory;
                }
                open = grown;
                grown_arg = lexbor_realloc(arg, cap * sizeof(*arg));
                if (grown_arg == NULL) {
                    goto memory;
                }
                arg = grown_arg;
            }

            kids[0] = lexbor_mraw_calloc(mraw, sizeof(lxb_css_value_color_t));
            kids[1] = lexbor_mraw_calloc(mraw, sizeof(lxb_css_value_color_t));
            color->type = type;
            if (type == LXB_CSS_VALUE_LIGHT_DARK) {
                color->u.light_dark.light = kids[0];
                color->u.light_dark.dark = kids[1];
            }
            else {
                memset(&color->u.mix, 0, sizeof(color->u.mix));
                color->u.mix.color[0] = kids[0];
                color->u.mix.color[1] = kids[1];
            }
            if (kids[0] == NULL || kids[1] == NULL) {
                goto memory;
            }

            lxb_css_syntax_parser_consume(parser);
            token = lxb_css_syntax_parser_token_wo_ws(parser);
            if (token == NULL) {
                goto memory;
            }

            if (type == LXB_CSS_VALUE_COLOR_MIX) {
                if (!lxb_css_property_state_color_mix_method(parser, &token, &color->u.mix)) {
                    goto failed;
                }

                /* `<percentage>? <color>`: a percentage may lead the first argument. */
                took = lxb_css_property_state_color_mix_pct(parser, token, &color->u.mix.pct[0]);
                if (took < 0) {
                    goto failed;
                }
                if (!lxb_css_property_state_color_after_pct(took, parser, token)) {
                    goto memory;
                }
            }

            open[n] = color;
            arg[n++] = 0;
            color = kids[0];
        }

        if (!lxb_css_property_state_color_leaf(parser, token, color, status)) {
            goto failed;
        }

        /* Close each function whose last colour this was; move to the next colour of the innermost other. */
        for (;;) {
            if (n == 0) {
                lexbor_free(open);
                lexbor_free(arg);
                return true;
            }

            fn = open[n - 1];

            token = lxb_css_syntax_parser_token_wo_ws(parser);
            if (token == NULL) {
                goto memory;
            }

            /* `<color> <percentage>?`: a percentage may follow the colour, unless one led it. */
            if (fn->type == LXB_CSS_VALUE_COLOR_MIX) {
                pct = &fn->u.mix.pct[arg[n - 1]];
                if (pct->type == LXB_CSS_VALUE__UNDEF) {
                    took = lxb_css_property_state_color_mix_pct(parser, token, pct);
                    if (took < 0) {
                        goto failed;
                    }
                    if (!lxb_css_property_state_color_after_pct(took, parser, token)) {
                        goto memory;
                    }
                }
            }

            if (arg[n - 1] == 0) {
                if (token->type != LXB_CSS_SYNTAX_TOKEN_COMMA) {
                    goto failed;
                }

                lxb_css_syntax_parser_consume(parser);
                token = lxb_css_syntax_parser_token_wo_ws(parser);
                if (token == NULL) {
                    goto memory;
                }

                arg[n - 1] = 1;
                color = fn->type == LXB_CSS_VALUE_LIGHT_DARK ? fn->u.light_dark.dark : fn->u.mix.color[1];

                if (fn->type == LXB_CSS_VALUE_COLOR_MIX) {
                    took = lxb_css_property_state_color_mix_pct(parser, token, &fn->u.mix.pct[1]);
                    if (took < 0) {
                        goto failed;
                    }
                    if (!lxb_css_property_state_color_after_pct(took, parser, token)) {
                        goto memory;
                    }
                }
                break;
            }

            if (token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
                goto failed;
            }

            lxb_css_syntax_parser_consume(parser);
            color = fn;
            n--;
        }
    }

memory:

    lexbor_free(open);
    lexbor_free(arg);
    *status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    return false;

failed:

    lexbor_free(open);
    lexbor_free(arg);
    if (*status == LXB_STATUS_OK) {
        *status = LXB_STATUS_ERROR_UNEXPECTED_DATA;
    }
    return false;
}

/* A keyword row's value: one keyword of its entry's `keywords` (the property's `Value:` line), or a CSS-wide
   keyword. */
bool
lxb_css_property_state__keyword(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    size_t i;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    const lxb_css_entry_data_t *entry = lxb_css_property_by_id(declar->type);

    if (!lxb_css_property_state_global(token, &type)) {
        if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
            return lxb_css_parser_failed(parser);
        }

        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);

        for (i = 0; i < entry->keywords_length; i++) {
            if (entry->keywords[i] == type) {
                break;
            }
        }

        if (i == entry->keywords_length) {
            return lxb_css_parser_failed(parser);
        }
    }

    ((lxb_css_property__keyword_t *) declar->u.user)->type = type;

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state__undef(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_parser_failed(parser);
}

/* A declaration lexbor's registry does not type, a custom property among them: its value is the declared text,
   from the first token that is not whitespace to the end of the last such token, so comments inside it, its
   whitespace and its escapes stay as written, and leading and trailing comments do not. Chrome 155 reads
   `--a: url( a ) ;` back as `url( a )`, and `a` followed by a comment as `a`
   (css6-chrome/custom-chrome155.txt). A token's base span is its source bytes in the tokenizer's input, which
   outlives this state. */
bool
lxb_css_property_state__custom(lxb_css_parser_t *parser,
                               const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property__custom_t *custom = declar->u.custom;
    const lxb_char_t *first = NULL, *last = NULL;
    const lxb_css_syntax_token_base_t *base;

    while (token != NULL && token->type != LXB_CSS_SYNTAX_TOKEN__END) {
        if (token->type != LXB_CSS_SYNTAX_TOKEN_WHITESPACE) {
            base = lxb_css_syntax_token_base(token);
            if (first == NULL) {
                first = base->begin;
            }
            last = base->begin + base->length;
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token(parser);
    }

    if (token == NULL) {
        return lxb_css_parser_memory_fail(parser);
    }

    (void) lexbor_str_init(&custom->value, parser->memory->mraw, first != NULL ? (size_t) (last - first) : 0);
    if (custom->value.data == NULL) {
        return lxb_css_parser_memory_fail(parser);
    }

    if (first != NULL) {
        memcpy(custom->value.data, first, (size_t) (last - first));
        custom->value.length = (size_t) (last - first);
        custom->value.data[custom->value.length] = '\0';
    }

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_display(lxb_css_parser_t *parser,
                               const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_property_display_t *display;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    display = declar->u.display;

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);

    switch (type) {
        /* <display-outside> */
        case LXB_CSS_DISPLAY_BLOCK:
        case LXB_CSS_DISPLAY_INLINE:
        case LXB_CSS_DISPLAY_RUN_IN:
            display->a = type;
            goto inside_listitem;

        /* <display-inside> */
        case LXB_CSS_DISPLAY_FLOW:
        case LXB_CSS_DISPLAY_FLOW_ROOT:
            display->a = type;
            goto outside_listitem;

        case LXB_CSS_DISPLAY_TABLE:
        case LXB_CSS_DISPLAY_FLEX:
        case LXB_CSS_DISPLAY_GRID:
        case LXB_CSS_DISPLAY_RUBY:
            display->a = type;
            goto outside;

        /* <display-internal> */
        case LXB_CSS_DISPLAY_LIST_ITEM:
            display->a = type;
            goto listitem_only;

        /* <display-internal> */
        case LXB_CSS_DISPLAY_TABLE_ROW_GROUP:
        case LXB_CSS_DISPLAY_TABLE_HEADER_GROUP:
        case LXB_CSS_DISPLAY_TABLE_FOOTER_GROUP:
        case LXB_CSS_DISPLAY_TABLE_ROW:
        case LXB_CSS_DISPLAY_TABLE_CELL:
        case LXB_CSS_DISPLAY_TABLE_COLUMN_GROUP:
        case LXB_CSS_DISPLAY_TABLE_COLUMN:
        case LXB_CSS_DISPLAY_TABLE_CAPTION:
        case LXB_CSS_DISPLAY_RUBY_BASE:
        case LXB_CSS_DISPLAY_RUBY_TEXT:
        case LXB_CSS_DISPLAY_RUBY_BASE_CONTAINER:
        case LXB_CSS_DISPLAY_RUBY_TEXT_CONTAINER:
        /* <display-box> */
        case LXB_CSS_DISPLAY_CONTENTS:
        case LXB_CSS_DISPLAY_NONE:
        /* <display-legacy> */
        case LXB_CSS_DISPLAY_INLINE_BLOCK:
        case LXB_CSS_DISPLAY_INLINE_TABLE:
        case LXB_CSS_DISPLAY_INLINE_FLEX:
        case LXB_CSS_DISPLAY_INLINE_GRID:
        case LXB_CSS_DISPLAY__WEBKIT_BOX:
        case LXB_CSS_DISPLAY__WEBKIT_INLINE_BOX:
            display->a = type;
            goto done;

        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            display->a = type;
            goto done;

        default:
            return lxb_css_parser_failed(parser);
    }

inside_listitem:

    lxb_css_property_state_get_type(parser, token, type);

    switch (type) {
        /* <display-inside> */
        case LXB_CSS_DISPLAY_FLOW:
        case LXB_CSS_DISPLAY_FLOW_ROOT:
            display->b = type;
            break;

        case LXB_CSS_DISPLAY_TABLE:
        case LXB_CSS_DISPLAY_FLEX:
        case LXB_CSS_DISPLAY_GRID:
        case LXB_CSS_DISPLAY_RUBY:
            display->b = type;
            goto done;

        case LXB_CSS_DISPLAY_LIST_ITEM:
            display->b = type;
            goto flow_only;

        default:
            return lxb_css_parser_failed(parser);
    }

listitem:

    lxb_css_property_state_get_type(parser, token, type);

    if (type == LXB_CSS_DISPLAY_LIST_ITEM) {
        display->c = type;
        goto done;
    }

    return lxb_css_parser_failed(parser);

outside:

    lxb_css_property_state_get_type(parser, token, type);

    switch (type) {
        /* <display-outside> */
        case LXB_CSS_DISPLAY_BLOCK:
        case LXB_CSS_DISPLAY_INLINE:
        case LXB_CSS_DISPLAY_RUN_IN:
            if (display->b == LXB_CSS_PROPERTY__UNDEF) {
                display->b = type;
            }
            else {
                display->c = type;
            }

            goto done;

        default:
            return lxb_css_parser_failed(parser);
    }

outside_listitem:

    lxb_css_property_state_get_type(parser, token, type);

    switch (type) {
        /* <display-outside> */
        case LXB_CSS_DISPLAY_BLOCK:
        case LXB_CSS_DISPLAY_INLINE:
        case LXB_CSS_DISPLAY_RUN_IN:
            display->b = type;
            goto listitem;

        case LXB_CSS_DISPLAY_LIST_ITEM:
            display->b = type;
            goto outside;

        default:
            return lxb_css_parser_failed(parser);
    }

listitem_only:

    lxb_css_property_state_get_type(parser, token, type);

    switch (type) {
        /* <display-outside> */
        case LXB_CSS_DISPLAY_BLOCK:
        case LXB_CSS_DISPLAY_INLINE:
        case LXB_CSS_DISPLAY_RUN_IN:
            display->b = type;
            break;

        /* <display-listitem> */
        case LXB_CSS_DISPLAY_FLOW:
        case LXB_CSS_DISPLAY_FLOW_ROOT:
            display->b = type;
            goto outside;

        default:
            return lxb_css_parser_failed(parser);
    }

flow_only:

    lxb_css_property_state_get_type(parser, token, type);

    switch (type) {
        /* <display-listitem> */
        case LXB_CSS_DISPLAY_FLOW:
        case LXB_CSS_DISPLAY_FLOW_ROOT:
            display->c = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

done:

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_order(lxb_css_parser_t *parser,
                             const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (lxb_css_property_state_value_math(parser, token, LXB_CSS_MATH_PRODUCTION_INTEGER, &declar->u.order->type,
                                          &declar->u.order->math, &res)) {
        return res;
    }

    res = lxb_css_property_state_integer(parser, token,
                                         &declar->u.order->integer);
    if (res) {
        declar->u.order->type = LXB_CSS_ORDER__INTEGER;

        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            declar->u.order->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_visibility(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_VISIBILITY_VISIBLE:
        case LXB_CSS_VISIBILITY_HIDDEN:
        case LXB_CSS_VISIBILITY_COLLAPSE:
            declar->u.visibility->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

static bool
lxb_css_property_state_negative(const lxb_css_value_length_percentage_t *lp);

/* css-sizing-3 §3.2's `<length-percentage [0,∞]>`: a negative size is not in the grammar. */
bool
lxb_css_property_state_width(lxb_css_parser_t *parser,
                             const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        switch (type) {
            case LXB_CSS_VALUE_INITIAL:
            case LXB_CSS_VALUE_INHERIT:
            case LXB_CSS_VALUE_UNSET:
            case LXB_CSS_VALUE_REVERT:
            case LXB_CSS_VALUE_AUTO:
            case LXB_CSS_VALUE_MIN_CONTENT:
            case LXB_CSS_VALUE_MAX_CONTENT:
            case LXB_CSS_VALUE_FIT_CONTENT:
                declar->u.width->type = type;
                break;

            default:
                return lxb_css_parser_failed(parser);
        }

        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    if (!lxb_css_property_state_length_percentage(parser, token,
                                                  declar->u.user)
        || lxb_css_property_state_negative(declar->u.user))
    {
        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_height(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_width(parser, token, ctx);
}

bool
lxb_css_property_state_box_sizing(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        case LXB_CSS_VALUE_CONTENT_BOX:
        case LXB_CSS_VALUE_BORDER_BOX:
            declar->u.box_sizing->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_min_width(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_width(parser, token, ctx);
}

bool
lxb_css_property_state_min_height(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_width(parser, token, ctx);
}

bool
lxb_css_property_state_max_width(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        switch (type) {
            case LXB_CSS_VALUE_INITIAL:
            case LXB_CSS_VALUE_INHERIT:
            case LXB_CSS_VALUE_UNSET:
            case LXB_CSS_VALUE_REVERT:
            case LXB_CSS_VALUE_NONE:
            case LXB_CSS_VALUE_MIN_CONTENT:
            case LXB_CSS_VALUE_MAX_CONTENT:
            case LXB_CSS_VALUE_FIT_CONTENT:
                declar->u.width->type = type;
                break;

            default:
                return lxb_css_parser_failed(parser);
        }

        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    if (!lxb_css_property_state_length_percentage(parser, token,
                                                  declar->u.user)
        || lxb_css_property_state_negative(declar->u.user))
    {
        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_max_height(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_max_width(parser, token, ctx);
}

/* css-box-4 §4.1: "Negative values for padding properties are invalid." A math function's range is checked
   on its result (css-values-4 §10.12). */
static bool
lxb_css_property_state_negative(const lxb_css_value_length_percentage_t *lp)
{
    switch (lp->type) {
        case LXB_CSS_VALUE__LENGTH:
        case LXB_CSS_VALUE__NUMBER:
            return lp->u.length.num < 0;

        case LXB_CSS_VALUE__PERCENTAGE:
            return lp->u.percentage.num < 0;

        default:
            return false;
    }
}

static bool
lxb_css_property_state_mp(lxb_css_parser_t *parser,
                          const lxb_css_syntax_token_t *token,
                          lxb_css_rule_declaration_t *declar, bool with_auto)
{
    unsigned int state;
    lxb_css_value_type_t type;
    lxb_css_property_margin_top_t *top;

    state = 1;

next:

    switch (state) {
        case 1:
            top = &declar->u.margin->top;
            break;

        case 2:
            top = &declar->u.margin->right;
            break;

        case 3:
            top = &declar->u.margin->bottom;
            break;

        case 4:
            top = &declar->u.margin->left;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        switch (type) {
            /* A CSS-wide keyword is the whole value (css-cascade-5 §7.3 "Explicit Defaulting"). */
            case LXB_CSS_VALUE_INITIAL:
            case LXB_CSS_VALUE_INHERIT:
            case LXB_CSS_VALUE_UNSET:
            case LXB_CSS_VALUE_REVERT:
                if (state != 1) {
                    return lxb_css_parser_failed(parser);
                }

                top->type = type;
                lxb_css_syntax_parser_consume(parser);

                token = lxb_css_syntax_parser_token_wo_ws(parser);
                lxb_css_property_state_check_token(parser, token);

                return token->type == LXB_CSS_SYNTAX_TOKEN__END ? lxb_css_parser_success(parser)
                                                                : lxb_css_parser_failed(parser);

            case LXB_CSS_VALUE_AUTO:
                if (with_auto) {
                    top->type = type;
                    break;
                }

                /* Fall through. */

            default:
                return lxb_css_parser_failed(parser);
        }

        lxb_css_syntax_parser_consume(parser);
    }
    else if (!lxb_css_property_state_length_percentage(parser, token,
                                    (lxb_css_value_length_percentage_t *) top)
             || (!with_auto && lxb_css_property_state_negative(top)))
    {
        return lxb_css_parser_failed(parser);
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
        return lxb_css_parser_success(parser);
    }

    state++;

    goto next;
}

static bool
lxb_css_property_state_mp_top(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token,
                              lxb_css_rule_declaration_t *declar, bool with_auto)
{
    lxb_css_value_type_t type;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        switch (type) {
            case LXB_CSS_VALUE_INITIAL:
            case LXB_CSS_VALUE_INHERIT:
            case LXB_CSS_VALUE_UNSET:
            case LXB_CSS_VALUE_REVERT:
                declar->u.margin_top->type = type;
                break;

            case LXB_CSS_VALUE_AUTO:
                if (with_auto) {
                    declar->u.margin_top->type = type;
                    break;
                }

                /* Fall through. */

            default:
                return lxb_css_parser_failed(parser);
        }

        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    if (!lxb_css_property_state_length_percentage(parser, token,
                                                  declar->u.user)
        || (!with_auto && lxb_css_property_state_negative(declar->u.user)))
    {
        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_margin(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_mp(parser, token, ctx, true);
}

bool
lxb_css_property_state_margin_top(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_mp_top(parser, token, ctx, true);
}

bool
lxb_css_property_state_margin_right(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_mp_top(parser, token, ctx, true);
}

bool
lxb_css_property_state_margin_bottom(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_mp_top(parser, token, ctx, true);
}

bool
lxb_css_property_state_margin_left(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_mp_top(parser, token, ctx, true);
}

bool
lxb_css_property_state_padding(lxb_css_parser_t *parser,
                               const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_mp(parser, token, ctx, false);
}

bool
lxb_css_property_state_padding_top(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_mp_top(parser, token, ctx, false);
}

bool
lxb_css_property_state_padding_right(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_mp_top(parser, token, ctx, false);
}

bool
lxb_css_property_state_padding_bottom(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_mp_top(parser, token, ctx, false);
}

bool
lxb_css_property_state_padding_left(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_mp_top(parser, token, ctx, false);
}

static bool
lxb_css_property_state_line_width_style_color(lxb_css_parser_t *parser,
                                              const lxb_css_syntax_token_t *token,
                                              lxb_css_property_border_t *border)
{
    lxb_status_t status;
    lxb_css_value_type_t type;
    const lxb_css_data_t *unit;
    lxb_css_value_length_t *length;
    lxb_css_syntax_token_string_t *str;

    switch (token->type) {
        case LXB_CSS_SYNTAX_TOKEN_DIMENSION:
            if (border->width.type != LXB_CSS_VALUE__UNDEF) {
                return false;
            }

            str = &lxb_css_syntax_token_dimension(token)->str;

            unit = lxb_css_unit_absolute_relative_by_name(str->data,
                                                          str->length);
            if (unit == NULL) {
                return false;
            }

            length = &border->width.length;

            border->width.type = LXB_CSS_VALUE__LENGTH;
            length->num = lxb_css_syntax_token_dimension(token)->num.num;
            length->is_float = lxb_css_syntax_token_dimension(token)->num.is_float;
            length->unit = (lxb_css_unit_t) unit->unique;
            break;

        case LXB_CSS_SYNTAX_TOKEN_NUMBER:
            if (border->width.type != LXB_CSS_VALUE__UNDEF) {
                return false;
            }

            length = &border->width.length;

            border->width.type = LXB_CSS_VALUE__NUMBER;
            length->num = lxb_css_syntax_token_number(token)->num;
            length->is_float = lxb_css_syntax_token_number(token)->is_float;
            break;

        case LXB_CSS_SYNTAX_TOKEN_IDENT:
            type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                         lxb_css_syntax_token_ident(token)->length);
            switch (type) {
                case LXB_CSS_VALUE_THIN:
                case LXB_CSS_VALUE_MEDIUM:
                case LXB_CSS_VALUE_THICK:
                    if (border->width.type != LXB_CSS_VALUE__UNDEF) {
                        return false;
                    }

                    border->width.type = type;
                    break;

                case LXB_CSS_VALUE_NONE:
                case LXB_CSS_VALUE_HIDDEN:
                case LXB_CSS_VALUE_DOTTED:
                case LXB_CSS_VALUE_DASHED:
                case LXB_CSS_VALUE_SOLID:
                case LXB_CSS_VALUE_DOUBLE:
                case LXB_CSS_VALUE_GROOVE:
                case LXB_CSS_VALUE_RIDGE:
                case LXB_CSS_VALUE_INSET:
                case LXB_CSS_VALUE_OUTSET:
                    if (border->style != LXB_CSS_VALUE__UNDEF) {
                        return false;
                    }

                    border->style = type;
                    break;

                default:
                    goto color;
            }

            break;

        default:
            goto color;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;

color:

    if (border->color.type != LXB_CSS_VALUE__UNDEF) {
        return false;
    }

    return lxb_css_property_state_color_handler(parser, token, &border->color,
                                                &status);
}

bool
lxb_css_property_state_border(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        switch (type) {
            case LXB_CSS_VALUE_INITIAL:
            case LXB_CSS_VALUE_INHERIT:
            case LXB_CSS_VALUE_UNSET:
            case LXB_CSS_VALUE_REVERT:
                declar->u.border->style = type;

                lxb_css_syntax_parser_consume(parser);
                return lxb_css_parser_success(parser);

            default:
                break;
        }
    }

    res = lxb_css_property_state_line_width_style_color(parser, token,
                                                        declar->u.border);
    if (!res) {
        return lxb_css_parser_failed(parser);
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
        return lxb_css_parser_success(parser);
    }

    res = lxb_css_property_state_line_width_style_color(parser, token,
                                                        declar->u.border);
    if (!res) {
        return lxb_css_parser_failed(parser);
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
        return lxb_css_parser_success(parser);
    }

    res = lxb_css_property_state_line_width_style_color(parser, token,
                                                        declar->u.border);
    if (!res) {
        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_border_top(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_border(parser, token, ctx);
}

bool
lxb_css_property_state_border_right(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_border(parser, token, ctx);
}

bool
lxb_css_property_state_border_bottom(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_border(parser, token, ctx);
}

bool
lxb_css_property_state_border_left(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_border(parser, token, ctx);
}

bool
lxb_css_property_state_border_top_color(lxb_css_parser_t *parser,
                                        const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_color(parser, token, ctx);
}

bool
lxb_css_property_state_border_right_color(lxb_css_parser_t *parser,
                                          const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_color(parser, token, ctx);
}

bool
lxb_css_property_state_border_bottom_color(lxb_css_parser_t *parser,
                                           const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_color(parser, token, ctx);
}

bool
lxb_css_property_state_border_left_color(lxb_css_parser_t *parser,
                                         const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_color(parser, token, ctx);
}

/* css-ui-4 §3.4's outline-color as Chrome 155 parses it: a <color>, or its -webkit-focus-ring-color keyword,
   which Chrome admits in this property and not in `color`. */
bool
lxb_css_property_state_outline_color(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT
        && lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length)
           == LXB_CSS_OUTLINE_COLOR__WEBKIT_FOCUS_RING_COLOR)
    {
        declar->u.outline_color->type = LXB_CSS_OUTLINE_COLOR__WEBKIT_FOCUS_RING_COLOR;

        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    return lxb_css_property_state_color(parser, token, ctx);
}

/* css-ui-4 §3.2's outline-width (`<line-width>`, css-backgrounds-3 §3.3: "Negative values are invalid") when
   `line_width`, else §3.5's outline-offset as Chrome 155 parses it (`<length>`). A math function's result is
   clamped to the range at computed-value time. */
static bool
lxb_css_property_state_outline_length(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                                      lxb_css_value_length_type_t *lt, bool line_width)
{
    bool res;
    lxb_css_value_type_t type;

    if (lxb_css_property_state_value_math(parser, token, LXB_CSS_MATH_PRODUCTION_LENGTH,
                                          &lt->type, &lt->math, &res)) {
        return res;
    }

    if (lxb_css_property_state_length(parser, token, &lt->length)) {
        if (line_width && lt->length.num < 0) {
            return lxb_css_parser_failed(parser);
        }

        lt->type = LXB_CSS_VALUE__LENGTH;
        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            break;

        case LXB_CSS_VALUE_THIN:
        case LXB_CSS_VALUE_MEDIUM:
        case LXB_CSS_VALUE_THICK:
            if (line_width) {
                break;
            }
            /* fall through */

        default:
            return lxb_css_parser_failed(parser);
    }

    lt->type = type;
    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_outline_width(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_outline_length(parser, token, declar->u.outline_width, true);
}

bool
lxb_css_property_state_outline_offset(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_outline_length(parser, token, declar->u.outline_offset, false);
}

bool
lxb_css_property_state_background_color(lxb_css_parser_t *parser,
                                        const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_color(parser, token, ctx);
}

bool
lxb_css_property_state_color(lxb_css_parser_t *parser,
                             const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_status_t status;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        switch (type) {
            /* Global. */
            case LXB_CSS_VALUE_INITIAL:
            case LXB_CSS_VALUE_INHERIT:
            case LXB_CSS_VALUE_UNSET:
            case LXB_CSS_VALUE_REVERT:
                declar->u.color->type = type;

                lxb_css_syntax_parser_consume(parser);
                return lxb_css_parser_success(parser);

            default:
                break;
        }
    }

    res = lxb_css_property_state_color_handler(parser, token,
                                    (lxb_css_value_color_t *) declar->u.color,
                                    &status);
    if (!res) {
        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_opacity(lxb_css_parser_t *parser,
                               const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_opacity_t *opacity = declar->u.opacity;

    res = lxb_css_property_state_number_percentage(parser, token,
                                (lxb_css_value_number_percentage_t *) opacity);
    if (res) {
        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            opacity->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_position(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_POSITION_STATIC:
        case LXB_CSS_POSITION_RELATIVE:
        case LXB_CSS_POSITION_ABSOLUTE:
        case LXB_CSS_POSITION_STICKY:
        case LXB_CSS_POSITION_FIXED:
            declar->u.position->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_top(lxb_css_parser_t *parser,
                           const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_mp_top(parser, token, ctx, true);
}

bool
lxb_css_property_state_right(lxb_css_parser_t *parser,
                             const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_top(parser, token, ctx);
}

bool
lxb_css_property_state_bottom(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_top(parser, token, ctx);
}

bool
lxb_css_property_state_left(lxb_css_parser_t *parser,
                            const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_top(parser, token, ctx);
}

bool
lxb_css_property_state_inset_block_start(lxb_css_parser_t *parser,
                                         const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_top(parser, token, ctx);
}

bool
lxb_css_property_state_inset_inline_start(lxb_css_parser_t *parser,
                                          const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_top(parser, token, ctx);
}

bool
lxb_css_property_state_inset_block_end(lxb_css_parser_t *parser,
                                       const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_top(parser, token, ctx);
}

bool
lxb_css_property_state_inset_inline_end(lxb_css_parser_t *parser,
                                        const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_top(parser, token, ctx);
}

bool
lxb_css_property_state_margin_block_start(lxb_css_parser_t *parser,
                                          const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_margin_top(parser, token, ctx);
}

bool
lxb_css_property_state_margin_block_end(lxb_css_parser_t *parser,
                                        const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_margin_top(parser, token, ctx);
}

bool
lxb_css_property_state_margin_inline_start(lxb_css_parser_t *parser,
                                           const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_margin_top(parser, token, ctx);
}

bool
lxb_css_property_state_margin_inline_end(lxb_css_parser_t *parser,
                                         const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_margin_top(parser, token, ctx);
}

bool
lxb_css_property_state_padding_block_start(lxb_css_parser_t *parser,
                                           const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_padding_top(parser, token, ctx);
}

bool
lxb_css_property_state_padding_block_end(lxb_css_parser_t *parser,
                                         const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_padding_top(parser, token, ctx);
}

bool
lxb_css_property_state_padding_inline_start(lxb_css_parser_t *parser,
                                            const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_padding_top(parser, token, ctx);
}

bool
lxb_css_property_state_padding_inline_end(lxb_css_parser_t *parser,
                                          const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_padding_top(parser, token, ctx);
}

bool
lxb_css_property_state_inline_size(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_width(parser, token, ctx);
}

bool
lxb_css_property_state_block_size(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_width(parser, token, ctx);
}

bool
lxb_css_property_state_min_inline_size(lxb_css_parser_t *parser,
                                       const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_width(parser, token, ctx);
}

bool
lxb_css_property_state_min_block_size(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_width(parser, token, ctx);
}

bool
lxb_css_property_state_max_inline_size(lxb_css_parser_t *parser,
                                       const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_max_width(parser, token, ctx);
}

bool
lxb_css_property_state_max_block_size(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_max_width(parser, token, ctx);
}

bool
lxb_css_property_state_text_justify(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_TEXT_JUSTIFY_AUTO:
        case LXB_CSS_TEXT_JUSTIFY_NONE:
        case LXB_CSS_TEXT_JUSTIFY_INTER_WORD:
        case LXB_CSS_TEXT_JUSTIFY_INTER_CHARACTER:
            declar->u.text_justify->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_text_indent(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_text_indent_t *text_indent;

    text_indent = declar->u.text_indent;

    res = lxb_css_property_state_length_percentage(parser, token,
                                                   &text_indent->length);
    if (res) {
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        text_indent->type = LXB_CSS_VALUE__LENGTH;
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        if (!res) {
            return lxb_css_parser_failed(parser);
        }

        return lxb_css_parser_success(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            if (res) {
                return lxb_css_parser_failed(parser);
            }

            text_indent->type = type;
            break;

        /* Local. */
        case LXB_CSS_TEXT_INDENT_HANGING:
            text_indent->hanging = type;
            goto next;

        case LXB_CSS_TEXT_INDENT_EACH_LINE:
            text_indent->each_line = type;
            goto next;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);

next:

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_length_percentage(parser, token,
                                                   &text_indent->length);
    if (res) {
        if (text_indent->type != LXB_CSS_VALUE__UNDEF) {
            return lxb_css_parser_failed(parser);
        }

        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        text_indent->type = LXB_CSS_VALUE__LENGTH;
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        if (text_indent->type == LXB_CSS_VALUE__UNDEF) {
            return lxb_css_parser_failed(parser);
        }

        return lxb_css_parser_success(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);

    switch (type) {
        case LXB_CSS_TEXT_INDENT_HANGING:
            if (text_indent->hanging != LXB_CSS_VALUE__UNDEF) {
                return lxb_css_parser_failed(parser);
            }

            text_indent->hanging = type;
            goto next;

        case LXB_CSS_TEXT_INDENT_EACH_LINE:
            if (text_indent->each_line != LXB_CSS_VALUE__UNDEF) {
                return lxb_css_parser_failed(parser);
            }

            text_indent->each_line = type;
            goto next;

        default:
            return lxb_css_parser_failed(parser);
    }
}

/* css-text-4 §3 "White Space and Wrapping: the white-space property": the six values of CSS 2.1, or
   `<'white-space-collapse'> || <'text-wrap-mode'>`, a term left out being its longhand's initial value. */
bool
lxb_css_property_state_white_space(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_white_space_t *ws = declar->u.white_space;

    if (lxb_css_property_state_global(token, &type)) {
        ws->collapse = type;
        ws->wrap = type;

        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    ws->collapse = LXB_CSS_VALUE__UNDEF;
    ws->wrap = LXB_CSS_VALUE__UNDEF;

    do {
        if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
            return lxb_css_parser_failed(parser);
        }

        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        switch (type) {
            case LXB_CSS_WHITE_SPACE_NORMAL:
            case LXB_CSS_WHITE_SPACE_PRE:
            case LXB_CSS_WHITE_SPACE_PRE_WRAP:
            case LXB_CSS_WHITE_SPACE_PRE_LINE:
                if (ws->collapse != LXB_CSS_VALUE__UNDEF
                    || ws->wrap != LXB_CSS_VALUE__UNDEF)
                {
                    return lxb_css_parser_failed(parser);
                }

                ws->collapse = type == LXB_CSS_WHITE_SPACE_NORMAL ? LXB_CSS_VALUE_COLLAPSE
                             : type == LXB_CSS_WHITE_SPACE_PRE_LINE ? LXB_CSS_VALUE_PRESERVE_BREAKS
                                                                    : LXB_CSS_VALUE_PRESERVE;
                ws->wrap = type == LXB_CSS_WHITE_SPACE_PRE ? LXB_CSS_VALUE_NOWRAP
                                                           : LXB_CSS_VALUE_WRAP;
                break;

            case LXB_CSS_VALUE_COLLAPSE:
            case LXB_CSS_VALUE_PRESERVE:
            case LXB_CSS_VALUE_PRESERVE_BREAKS:
            case LXB_CSS_VALUE_BREAK_SPACES:
                if (ws->collapse != LXB_CSS_VALUE__UNDEF) {
                    return lxb_css_parser_failed(parser);
                }

                ws->collapse = type;
                break;

            case LXB_CSS_VALUE_WRAP:
            case LXB_CSS_VALUE_NOWRAP:
                if (ws->wrap != LXB_CSS_VALUE__UNDEF) {
                    return lxb_css_parser_failed(parser);
                }

                ws->wrap = type;
                break;

            default:
                return lxb_css_parser_failed(parser);
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }
    while (token->type != LXB_CSS_SYNTAX_TOKEN__END);

    if (ws->collapse == LXB_CSS_VALUE__UNDEF) {
        ws->collapse = LXB_CSS_VALUE_COLLAPSE;
    }

    if (ws->wrap == LXB_CSS_VALUE__UNDEF) {
        ws->wrap = LXB_CSS_VALUE_WRAP;
    }

    return lxb_css_parser_success(parser);
}

/* css-text-4 §5.5 "Joint Wrapping Control: the text-wrap shorthand property":
   `<'text-wrap-mode'> || <'text-wrap-style'>`. */
bool
lxb_css_property_state_text_wrap(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_text_wrap_t *tw = declar->u.text_wrap;

    if (lxb_css_property_state_global(token, &type)) {
        tw->mode = type;
        tw->style = type;

        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    tw->mode = LXB_CSS_VALUE__UNDEF;
    tw->style = LXB_CSS_VALUE__UNDEF;

    do {
        lxb_css_value_type_t *term;

        if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
            return lxb_css_parser_failed(parser);
        }

        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        switch (type) {
            case LXB_CSS_VALUE_WRAP:
            case LXB_CSS_VALUE_NOWRAP:
                term = &tw->mode;
                break;

            case LXB_CSS_VALUE_AUTO:
            case LXB_CSS_VALUE_BALANCE:
            case LXB_CSS_VALUE_STABLE:
            case LXB_CSS_VALUE_PRETTY:
                term = &tw->style;
                break;

            default:
                return lxb_css_parser_failed(parser);
        }

        if (*term != LXB_CSS_VALUE__UNDEF) {
            return lxb_css_parser_failed(parser);
        }

        *term = type;

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }
    while (token->type != LXB_CSS_SYNTAX_TOKEN__END);

    if (tw->mode == LXB_CSS_VALUE__UNDEF) {
        tw->mode = LXB_CSS_VALUE_WRAP;
    }

    if (tw->style == LXB_CSS_VALUE__UNDEF) {
        tw->style = LXB_CSS_VALUE_AUTO;
    }

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_tab_size(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    res = lxb_css_property_state_number_length(parser, token,
                         (lxb_css_value_number_length_t *) declar->u.tab_size);
    if (res) {
        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            declar->u.tab_size->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_word_break(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_WORD_BREAK_NORMAL:
        case LXB_CSS_WORD_BREAK_KEEP_ALL:
        case LXB_CSS_WORD_BREAK_BREAK_ALL:
        case LXB_CSS_WORD_BREAK_BREAK_WORD:
        case LXB_CSS_WORD_BREAK_AUTO_PHRASE:
            declar->u.word_break->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_line_break(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_LINE_BREAK_AUTO:
        case LXB_CSS_LINE_BREAK_LOOSE:
        case LXB_CSS_LINE_BREAK_NORMAL:
        case LXB_CSS_LINE_BREAK_STRICT:
        case LXB_CSS_LINE_BREAK_ANYWHERE:
            declar->u.line_break->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_hyphens(lxb_css_parser_t *parser,
                               const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_HYPHENS_NONE:
        case LXB_CSS_HYPHENS_MANUAL:
        case LXB_CSS_HYPHENS_AUTO:
            declar->u.hyphens->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_overflow_wrap(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_OVERFLOW_WRAP_NORMAL:
        case LXB_CSS_OVERFLOW_WRAP_BREAK_WORD:
        case LXB_CSS_OVERFLOW_WRAP_ANYWHERE:
            declar->u.overflow_wrap->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_hanging_punctuation(lxb_css_parser_t *parser,
                                           const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_hanging_punctuation_t *hp;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    hp = declar->u.hanging_punctuation;

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
            /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            /* Local. */
        case LXB_CSS_HANGING_PUNCTUATION_NONE:
            hp->type_first = type;
            break;

        case LXB_CSS_HANGING_PUNCTUATION_FIRST:
            hp->type_first = type;
            goto next;

        case LXB_CSS_HANGING_PUNCTUATION_FORCE_END:
        case LXB_CSS_HANGING_PUNCTUATION_ALLOW_END:
            hp->force_allow = type;
            goto next;

        case LXB_CSS_HANGING_PUNCTUATION_LAST:
            hp->last = type;
            goto next;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);

next:

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_success(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);

    switch (type) {
        case LXB_CSS_HANGING_PUNCTUATION_FIRST:
            if (hp->type_first != LXB_CSS_VALUE__UNDEF) {
                return lxb_css_parser_failed(parser);
            }

            hp->type_first = type;
            goto next;

        case LXB_CSS_HANGING_PUNCTUATION_FORCE_END:
        case LXB_CSS_HANGING_PUNCTUATION_ALLOW_END:
            if (hp->force_allow != LXB_CSS_VALUE__UNDEF) {
                return lxb_css_parser_failed(parser);
            }

            hp->force_allow = type;
            goto next;

        case LXB_CSS_HANGING_PUNCTUATION_LAST:
            if (hp->last != LXB_CSS_VALUE__UNDEF) {
                return lxb_css_parser_failed(parser);
            }

            hp->last = type;
            goto next;

        default:
            return lxb_css_parser_failed(parser);
    }
}

bool
lxb_css_property_state_font_family(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)
{
    size_t length;
    const lxb_char_t *data;
    lexbor_str_t *str;
    lexbor_mraw_t *mraw;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_font_family_t *ff;
    lxb_css_property_family_name_t *name;

    mraw = parser->memory->mraw;
    ff = declar->u.font_family;

    while (token != NULL) {
        name = lexbor_mraw_alloc(mraw, sizeof(lxb_css_property_family_name_t));
        if (name == NULL) {
            return lxb_css_parser_memory_fail(parser);
        }

        if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
            data = lxb_css_syntax_token_ident(token)->data;
            length = lxb_css_syntax_token_ident(token)->length;

            type = lxb_css_value_by_name(data, length);
            if (type != LXB_CSS_VALUE__UNDEF) {
                name->generic = true;
                name->u.type = type;

                goto next;
            }
        }
        else if (token->type == LXB_CSS_SYNTAX_TOKEN_STRING) {
            data = lxb_css_syntax_token_string(token)->data;
            length = lxb_css_syntax_token_string(token)->length;
        }
        else {
            return lxb_css_parser_failed(parser);
        }

        name->generic = false;

        str = &name->u.str;

        (void) lexbor_str_init(str, mraw, length);
        if (name->u.str.data == NULL) {
            return lxb_css_parser_memory_fail(parser);
        }

        memcpy(str->data, data, length);

        str->data[length] = '\0';
        str->length = length;

    next:

        if (ff->first == NULL) {
            ff->first = name;
        }
        else {
            ff->last->next = name;
        }

        name->next = NULL;
        name->prev = ff->last;
        ff->last = name;

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        if (token->type != LXB_CSS_SYNTAX_TOKEN_COMMA) {
            if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
                return lxb_css_parser_success(parser);
            }

            return lxb_css_parser_failed(parser);
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
    }

    lxb_css_property_state_check_token(parser, token);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_font_weight(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)\
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_font_weight_t *fw = declar->u.font_weight;

    res = lxb_css_property_state_number(parser, token, &fw->number);

    if (res) {
        if (fw->number.num < 1 || fw->number.num > 1000) {
            return lxb_css_parser_failed(parser);
        }

        fw->type = LXB_CSS_FONT_WEIGHT__NUMBER;
        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_FONT_WEIGHT_NORMAL:
        case LXB_CSS_FONT_WEIGHT_BOLD:
        case LXB_CSS_FONT_WEIGHT_BOLDER:
        case LXB_CSS_FONT_WEIGHT_LIGHTER:
            fw->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_font_stretch(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_font_stretch_t *fs = declar->u.font_stretch;

    res = lxb_css_property_state_percentage(parser, token, &fs->percentage);

    if (res) {
        if (fs->percentage.num < 0) {
            return lxb_css_parser_failed(parser);
        }

        fs->type = LXB_CSS_FONT_STRETCH__PERCENTAGE;
        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_FONT_STRETCH_NORMAL:
        case LXB_CSS_FONT_STRETCH_ULTRA_CONDENSED:
        case LXB_CSS_FONT_STRETCH_EXTRA_CONDENSED:
        case LXB_CSS_FONT_STRETCH_CONDENSED:
        case LXB_CSS_FONT_STRETCH_SEMI_CONDENSED:
        case LXB_CSS_FONT_STRETCH_SEMI_EXPANDED:
        case LXB_CSS_FONT_STRETCH_EXPANDED:
        case LXB_CSS_FONT_STRETCH_EXTRA_EXPANDED:
        case LXB_CSS_FONT_STRETCH_ULTRA_EXPANDED:
            fs->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_font_style(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_font_style_t *fs = declar->u.font_style;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
            /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            /* Local. */
        case LXB_CSS_FONT_STYLE_NORMAL:
        case LXB_CSS_FONT_STYLE_ITALIC:
            fs->type = type;
            break;

        case LXB_CSS_FONT_STYLE_OBLIQUE:
            fs->type = type;

            lxb_css_syntax_parser_consume(parser);
            token = lxb_css_syntax_parser_token_wo_ws(parser);
            lxb_css_property_state_check_token(parser, token);

            res = lxb_css_property_state_angle(parser, token, &fs->angle);

            if (res) {
                if (fs->angle.num < -90 || fs->angle.num > 90) {
                    return lxb_css_parser_failed(parser);
                }

                return lxb_css_parser_success(parser);
            }
            else {
                fs->angle.unit = (lxb_css_unit_angle_t) LXB_CSS_UNIT__UNDEF;
            }

            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_font_size(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_font_size_t *fs = declar->u.font_size;

    res = lxb_css_property_state_length_percentage(parser, token, &fs->length);

    if (res) {
        /* css-values-4 §10.12: a math function's range is checked on its result, not its text. */
        if (fs->length.type != LXB_CSS_VALUE__MATH && fs->length.u.length.num < 0) {
            return lxb_css_parser_failed(parser);
        }

        fs->type = LXB_CSS_FONT_SIZE__LENGTH;

        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_FONT_SIZE_XX_SMALL:
        case LXB_CSS_FONT_SIZE_X_SMALL:
        case LXB_CSS_FONT_SIZE_SMALL:
        case LXB_CSS_FONT_SIZE_MEDIUM:
        case LXB_CSS_FONT_SIZE_LARGE:
        case LXB_CSS_FONT_SIZE_X_LARGE:
        case LXB_CSS_FONT_SIZE_XX_LARGE:
        case LXB_CSS_FONT_SIZE_XXX_LARGE:
        case LXB_CSS_FONT_SIZE_MATH:
        case LXB_CSS_FONT_SIZE_LARGER:
        case LXB_CSS_FONT_SIZE_SMALLER:
            fs->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_flex_direction(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_FLEX_DIRECTION_ROW:
        case LXB_CSS_FLEX_DIRECTION_ROW_REVERSE:
        case LXB_CSS_FLEX_DIRECTION_COLUMN:
        case LXB_CSS_FLEX_DIRECTION_COLUMN_REVERSE:
            declar->u.flex_direction->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_flex_wrap(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
            /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            /* Local. */
        case LXB_CSS_FLEX_WRAP_NOWRAP:
        case LXB_CSS_FLEX_WRAP_WRAP:
        case LXB_CSS_FLEX_WRAP_WRAP_REVERSE:
            declar->u.flex_wrap->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

/* css-flexbox-1 §5.3 "Flex Direction and Wrap: the flex-flow shorthand": `<'flex-direction'> || <'flex-wrap'>`.
   css-values-4 §2.2's `||` takes each term at most once, in either order, and an omitted term is its longhand's
   initial value (css-cascade-5 §3 "Shorthand Properties"). A CSS-wide keyword is the whole value and sets both. */
bool
lxb_css_property_state_flex_flow(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_flex_flow_t *ff = declar->u.flex_flow;

    if (lxb_css_property_state_global(token, &type)) {
        ff->type_direction = type;
        ff->wrap = type;

        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    ff->type_direction = LXB_CSS_VALUE__UNDEF;
    ff->wrap = LXB_CSS_VALUE__UNDEF;

    do {
        if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
            return lxb_css_parser_failed(parser);
        }

        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        switch (type) {
            case LXB_CSS_FLEX_DIRECTION_ROW:
            case LXB_CSS_FLEX_DIRECTION_ROW_REVERSE:
            case LXB_CSS_FLEX_DIRECTION_COLUMN:
            case LXB_CSS_FLEX_DIRECTION_COLUMN_REVERSE:
                if (ff->type_direction != LXB_CSS_VALUE__UNDEF) {
                    return lxb_css_parser_failed(parser);
                }

                ff->type_direction = type;
                break;

            case LXB_CSS_FLEX_WRAP_NOWRAP:
            case LXB_CSS_FLEX_WRAP_WRAP:
            case LXB_CSS_FLEX_WRAP_WRAP_REVERSE:
                if (ff->wrap != LXB_CSS_VALUE__UNDEF) {
                    return lxb_css_parser_failed(parser);
                }

                ff->wrap = type;
                break;

            default:
                return lxb_css_parser_failed(parser);
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }
    while (token->type != LXB_CSS_SYNTAX_TOKEN__END);

    if (ff->type_direction == LXB_CSS_VALUE__UNDEF) {
        ff->type_direction = LXB_CSS_FLEX_DIRECTION_ROW;
    }

    if (ff->wrap == LXB_CSS_VALUE__UNDEF) {
        ff->wrap = LXB_CSS_FLEX_WRAP_NOWRAP;
    }

    return lxb_css_parser_success(parser);
}

lxb_inline bool
lxb_css_property_state_flex_grow_shrink(lxb_css_parser_t *parser,
                                        const lxb_css_syntax_token_t *token,
                                        lxb_css_property_flex_t *flex)
{
    bool res;

    res = lxb_css_property_state_number(parser, token, &flex->grow.number);
    if (!res) {
        return false;
    }

    flex->grow.type = LXB_CSS_FLEX_GROW__NUMBER;

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    res = lxb_css_property_state_number(parser, token, &flex->shrink.number);
    if (res) {
        flex->shrink.type = LXB_CSS_FLEX_SHRINK__NUMBER;
    }

    return true;
}

lxb_inline bool
lxb_css_property_state_flex_grow_basis(lxb_css_parser_t *parser,
                                       const lxb_css_syntax_token_t *token,
                                       lxb_css_property_flex_t *flex)
{
    bool res;
    lxb_css_value_type_t type;

    res = lxb_css_property_state_width_handler(parser, token,
                               (lxb_css_property_flex_basis_t *) &flex->basis);
    if (res) {
        return true;
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return false;
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);

    if (type == LXB_CSS_FLEX_BASIS_CONTENT) {
        flex->basis.type = type;

        lxb_css_syntax_parser_consume(parser);
        return true;
    }

    return false;
}

bool
lxb_css_property_state_flex(lxb_css_parser_t *parser,
                            const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_flex_t *flex = declar->u.flex;

    res = lxb_css_property_state_flex_grow_shrink(parser, token, flex);

    if (res) {
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        res = lxb_css_property_state_flex_grow_basis(parser, token, flex);

        if (!res && token->type != LXB_CSS_SYNTAX_TOKEN__END) {
            flex->basis.type = LXB_CSS_VALUE__NUMBER;
            flex->basis.u.length.num = flex->grow.number.num;
            flex->basis.u.length.unit = LXB_CSS_UNIT__UNDEF;
            flex->basis.u.length.is_float = flex->grow.number.is_float;

            flex->grow.type = LXB_CSS_VALUE__UNDEF;

            if (flex->shrink.type != LXB_CSS_VALUE__UNDEF) {
                flex->grow = flex->shrink;
                flex->shrink.type = LXB_CSS_VALUE__UNDEF;

                goto try_shrink_last;
            }

            res = lxb_css_property_state_flex_grow_shrink(parser, token, flex);
            if (!res) {
                return lxb_css_parser_failed(parser);
            }
        }

        return lxb_css_parser_success(parser);
    }
    else {
        res = lxb_css_property_state_flex_grow_basis(parser, token, flex);

        if (res) {
            token = lxb_css_syntax_parser_token_wo_ws(parser);
            lxb_css_property_state_check_token(parser, token);

            (void) lxb_css_property_state_flex_grow_shrink(parser, token, flex);

            return lxb_css_parser_success(parser);
        }
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_FLEX_NONE:
            flex->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);

try_shrink_last:

    res = lxb_css_property_state_number(parser, token, &flex->shrink.number);
    if (res) {
        flex->shrink.type = LXB_CSS_FLEX_SHRINK__NUMBER;
    }

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_flex_grow(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_flex_grow_t *fg = declar->u.flex_grow;

    if (lxb_css_property_state_value_math(parser, token, LXB_CSS_MATH_PRODUCTION_NUMBER, &fg->type, &fg->math,
                                          &res)) {
        return res;
    }

    res = lxb_css_property_state_number(parser, token, &fg->number);
    if (res) {
        if (fg->number.num < 0) {
            return lxb_css_parser_failed(parser);
        }

        fg->type = LXB_CSS_FLEX_GROW__NUMBER;

        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            fg->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_flex_shrink(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_flex_grow_t *fs = declar->u.flex_shrink;

    if (lxb_css_property_state_value_math(parser, token, LXB_CSS_MATH_PRODUCTION_NUMBER, &fs->type, &fs->math,
                                          &res)) {
        return res;
    }

    res = lxb_css_property_state_number(parser, token, &fs->number);
    if (res) {
        if (fs->number.num < 0) {
            return lxb_css_parser_failed(parser);
        }

        fs->type = LXB_CSS_FLEX_SHRINK__NUMBER;

        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            fs->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_flex_basis(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_flex_basis_t *fb = declar->u.flex_basis;

    res = lxb_css_property_state_width_handler(parser, token,
                                               (lxb_css_property_width_t *) fb);
    if (res) {
        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        case LXB_CSS_FLEX_BASIS_CONTENT:
            fb->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

/* css-align-3's productions a property's `Value:` line admits besides `<overflow-position>? <content-position>`. */
enum {
    LXB_CSS_ALIGN_AUTO         = 1 << 0,  /* auto */
    LXB_CSS_ALIGN_NORMAL       = 1 << 1,  /* normal */
    LXB_CSS_ALIGN_SAFE_NORMAL  = 1 << 2,  /* normal after an <overflow-position> */
    LXB_CSS_ALIGN_STRETCH      = 1 << 3,  /* stretch */
    LXB_CSS_ALIGN_BASELINE     = 1 << 4,  /* §4.2 <baseline-position> */
    LXB_CSS_ALIGN_DISTRIBUTION = 1 << 5,  /* §4.3 <content-distribution>, which holds stretch */
    LXB_CSS_ALIGN_SELF         = 1 << 6,  /* §4.1 <self-position> in place of <content-position> */
    LXB_CSS_ALIGN_LEFT_RIGHT   = 1 << 7,  /* left | right beside the position */
    LXB_CSS_ALIGN_LEGACY       = 1 << 8   /* §7.1 legacy | legacy && [ left | right | center ] */
};

/* §5.1 "The justify-content and align-content Properties", §6.2, §6.1, §7.2 and §7.1's `Value:` lines. */
#define LXB_CSS_ALIGN_CONTENT_GRAMMAR                                         \
    (LXB_CSS_ALIGN_NORMAL | LXB_CSS_ALIGN_BASELINE | LXB_CSS_ALIGN_DISTRIBUTION)
#define LXB_CSS_JUSTIFY_CONTENT_GRAMMAR                                       \
    (LXB_CSS_ALIGN_NORMAL | LXB_CSS_ALIGN_DISTRIBUTION | LXB_CSS_ALIGN_LEFT_RIGHT)
#define LXB_CSS_ALIGN_SELF_GRAMMAR                                            \
    (LXB_CSS_ALIGN_AUTO | LXB_CSS_ALIGN_NORMAL | LXB_CSS_ALIGN_SAFE_NORMAL    \
     | LXB_CSS_ALIGN_STRETCH | LXB_CSS_ALIGN_BASELINE | LXB_CSS_ALIGN_SELF)
#define LXB_CSS_JUSTIFY_SELF_GRAMMAR                                          \
    (LXB_CSS_ALIGN_SELF_GRAMMAR | LXB_CSS_ALIGN_LEFT_RIGHT)
#define LXB_CSS_ALIGN_ITEMS_GRAMMAR                                           \
    (LXB_CSS_ALIGN_NORMAL | LXB_CSS_ALIGN_STRETCH | LXB_CSS_ALIGN_BASELINE    \
     | LXB_CSS_ALIGN_SELF)
#define LXB_CSS_JUSTIFY_ITEMS_GRAMMAR                                         \
    (LXB_CSS_ALIGN_ITEMS_GRAMMAR | LXB_CSS_ALIGN_LEFT_RIGHT | LXB_CSS_ALIGN_LEGACY)

typedef enum {
    LXB_CSS_ALIGN_CONSUMED = 0,
    LXB_CSS_ALIGN_MISMATCH,
    LXB_CSS_ALIGN_MEMORY
}
lxb_css_align_consume_t;

static lxb_css_value_type_t
lxb_css_property_align_ident(const lxb_css_syntax_token_t *token)
{
    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return LXB_CSS_VALUE__UNDEF;
    }

    return lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
}

/* §4.1's <content-position>, or <self-position> under LXB_CSS_ALIGN_SELF, plus left and right where the
   grammar names them. Named residual: §4.1's flow-start and flow-end, and css-anchor-position-1's
   anchor-center for the self properties, are not parsed (Chrome 155 accepts all three); the next diff adds
   them here with their layout in core/layout; their absence shows as such a declaration being dropped. */
static bool
lxb_css_property_align_position(lxb_css_value_type_t type, unsigned grammar)
{
    switch (type) {
        case LXB_CSS_VALUE_CENTER:
        case LXB_CSS_VALUE_START:
        case LXB_CSS_VALUE_END:
        case LXB_CSS_VALUE_FLEX_START:
        case LXB_CSS_VALUE_FLEX_END:
            return true;

        case LXB_CSS_VALUE_SELF_START:
        case LXB_CSS_VALUE_SELF_END:
            return (grammar & LXB_CSS_ALIGN_SELF) != 0;

        case LXB_CSS_VALUE_LEFT:
        case LXB_CSS_VALUE_RIGHT:
            return (grammar & LXB_CSS_ALIGN_LEFT_RIGHT) != 0;

        default:
            return false;
    }
}

/* Consumes the current token and moves `*token` to the next non-whitespace one. */
static bool
lxb_css_property_align_next(lxb_css_parser_t *parser,
                            const lxb_css_syntax_token_t **token)
{
    lxb_css_syntax_parser_consume(parser);
    *token = lxb_css_syntax_parser_token_wo_ws(parser);

    return *token != NULL;
}

/* One alignment value of `grammar`, read from `*token` on into `a`, leaving `*token` at the first token past
   it. The longest run of tokens the grammar admits is taken, which is how a place-* shorthand finds where its
   first component ends. */
static lxb_css_align_consume_t
lxb_css_property_align_consume(lxb_css_parser_t *parser,
                               const lxb_css_syntax_token_t **token,
                               unsigned grammar, lxb_css_property_alignment_t *a)
{
    lxb_css_value_type_t type, next;

    a->type = LXB_CSS_VALUE__UNDEF;
    a->overflow = LXB_CSS_VALUE__UNDEF;
    a->baseline = LXB_CSS_VALUE__UNDEF;
    a->legacy = false;

    type = lxb_css_property_align_ident(*token);

    /* §4.2: `<baseline-position> = [ first | last ]? && baseline`; a bare `baseline` is `first baseline`.
       Chrome 155 (measured: `align-items: baseline last` sets nothing) takes the preference before `baseline`
       only, which a page can observe, so that order alone is parsed. */
    if ((grammar & LXB_CSS_ALIGN_BASELINE)
        && (type == LXB_CSS_VALUE_FIRST || type == LXB_CSS_VALUE_LAST))
    {
        if (!lxb_css_property_align_next(parser, token)) {
            return LXB_CSS_ALIGN_MEMORY;
        }

        if (lxb_css_property_align_ident(*token) != LXB_CSS_VALUE_BASELINE) {
            return LXB_CSS_ALIGN_MISMATCH;
        }

        a->type = LXB_CSS_VALUE_BASELINE;
        a->baseline = type;

        return lxb_css_property_align_next(parser, token)
               ? LXB_CSS_ALIGN_CONSUMED : LXB_CSS_ALIGN_MEMORY;
    }

    if ((grammar & LXB_CSS_ALIGN_BASELINE) && type == LXB_CSS_VALUE_BASELINE) {
        a->type = LXB_CSS_VALUE_BASELINE;
        a->baseline = LXB_CSS_VALUE_FIRST;

        return lxb_css_property_align_next(parser, token)
               ? LXB_CSS_ALIGN_CONSUMED : LXB_CSS_ALIGN_MEMORY;
    }

    /* §7.1: `legacy | legacy && [ left | right | center ]`. */
    if ((grammar & LXB_CSS_ALIGN_LEGACY) && type == LXB_CSS_VALUE_LEGACY) {
        a->type = LXB_CSS_VALUE_LEGACY;

        if (!lxb_css_property_align_next(parser, token)) {
            return LXB_CSS_ALIGN_MEMORY;
        }

        next = lxb_css_property_align_ident(*token);
        if (next != LXB_CSS_VALUE_LEFT && next != LXB_CSS_VALUE_RIGHT
            && next != LXB_CSS_VALUE_CENTER)
        {
            return LXB_CSS_ALIGN_CONSUMED;
        }

        a->type = next;
        a->legacy = true;

        return lxb_css_property_align_next(parser, token)
               ? LXB_CSS_ALIGN_CONSUMED : LXB_CSS_ALIGN_MEMORY;
    }

    /* §4.4: `<overflow-position> = unsafe | safe`, before a position (or `normal`, for the self properties). */
    if (type == LXB_CSS_VALUE_SAFE || type == LXB_CSS_VALUE_UNSAFE) {
        a->overflow = type;

        if (!lxb_css_property_align_next(parser, token)) {
            return LXB_CSS_ALIGN_MEMORY;
        }

        type = lxb_css_property_align_ident(*token);
        if (!lxb_css_property_align_position(type, grammar)
            && !((grammar & LXB_CSS_ALIGN_SAFE_NORMAL) && type == LXB_CSS_VALUE_NORMAL))
        {
            return LXB_CSS_ALIGN_MISMATCH;
        }

        a->type = type;

        return lxb_css_property_align_next(parser, token)
               ? LXB_CSS_ALIGN_CONSUMED : LXB_CSS_ALIGN_MEMORY;
    }

    switch (type) {
        case LXB_CSS_VALUE_AUTO:
            if (!(grammar & LXB_CSS_ALIGN_AUTO)) {
                return LXB_CSS_ALIGN_MISMATCH;
            }
            break;

        case LXB_CSS_VALUE_NORMAL:
            if (!(grammar & LXB_CSS_ALIGN_NORMAL)) {
                return LXB_CSS_ALIGN_MISMATCH;
            }
            break;

        case LXB_CSS_VALUE_STRETCH:
            if (!(grammar & (LXB_CSS_ALIGN_STRETCH | LXB_CSS_ALIGN_DISTRIBUTION))) {
                return LXB_CSS_ALIGN_MISMATCH;
            }
            break;

        case LXB_CSS_VALUE_SPACE_BETWEEN:
        case LXB_CSS_VALUE_SPACE_AROUND:
        case LXB_CSS_VALUE_SPACE_EVENLY:
            if (!(grammar & LXB_CSS_ALIGN_DISTRIBUTION)) {
                return LXB_CSS_ALIGN_MISMATCH;
            }
            break;

        default:
            if (!lxb_css_property_align_position(type, grammar)) {
                return LXB_CSS_ALIGN_MISMATCH;
            }

            a->type = type;

            if (!lxb_css_property_align_next(parser, token)) {
                return LXB_CSS_ALIGN_MEMORY;
            }

            /* §7.1's `legacy && [ left | right | center ]` in its other order. */
            if ((grammar & LXB_CSS_ALIGN_LEGACY)
                && (type == LXB_CSS_VALUE_LEFT || type == LXB_CSS_VALUE_RIGHT
                    || type == LXB_CSS_VALUE_CENTER)
                && lxb_css_property_align_ident(*token) == LXB_CSS_VALUE_LEGACY)
            {
                a->legacy = true;

                return lxb_css_property_align_next(parser, token)
                       ? LXB_CSS_ALIGN_CONSUMED : LXB_CSS_ALIGN_MEMORY;
            }

            return LXB_CSS_ALIGN_CONSUMED;
    }

    a->type = type;

    return lxb_css_property_align_next(parser, token)
           ? LXB_CSS_ALIGN_CONSUMED : LXB_CSS_ALIGN_MEMORY;
}

/* A longhand's value: a CSS-wide keyword alone, or one alignment value of `grammar` and nothing after it. */
static bool
lxb_css_property_state_alignment(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token,
                                 lxb_css_property_alignment_t *a, unsigned grammar)
{
    lxb_css_value_type_t type;

    if (lxb_css_property_state_global(token, &type)) {
        *a = (lxb_css_property_alignment_t) {.type = type};

        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    switch (lxb_css_property_align_consume(parser, &token, grammar, a)) {
        case LXB_CSS_ALIGN_MEMORY:
            return lxb_css_parser_memory_fail(parser);

        case LXB_CSS_ALIGN_MISMATCH:
            return lxb_css_parser_failed(parser);

        case LXB_CSS_ALIGN_CONSUMED:
            break;
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN__END) {
        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

/* §5.2 "Content-Distribution Shorthand: the place-content property", §6.3 "Self-Alignment Shorthand: the
   place-self property" and §7.3 "Default Alignment Shorthand: the place-items property": `<'align-X'>
   <'justify-X'>?`. "If omitted, it is copied from the first value", except §5.2's: "unless that value is a
   <baseline-position> in which case it is defaulted to start". A CSS-wide keyword is the whole value. */
static bool
lxb_css_property_state_place(lxb_css_parser_t *parser,
                             const lxb_css_syntax_token_t *token,
                             lxb_css_property_place_t *pl, unsigned align,
                             unsigned justify)
{
    lxb_css_value_type_t type;
    lxb_css_align_consume_t res;

    if (lxb_css_property_state_global(token, &type)) {
        pl->align = (lxb_css_property_alignment_t) {.type = type};
        pl->justify = pl->align;

        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    res = lxb_css_property_align_consume(parser, &token, align, &pl->align);

    if (res == LXB_CSS_ALIGN_CONSUMED) {
        if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
            pl->justify = pl->align;

            if (align == LXB_CSS_ALIGN_CONTENT_GRAMMAR
                && pl->align.type == LXB_CSS_VALUE_BASELINE)
            {
                pl->justify = (lxb_css_property_alignment_t) {.type = LXB_CSS_VALUE_START};
            }

            return lxb_css_parser_success(parser);
        }

        res = lxb_css_property_align_consume(parser, &token, justify, &pl->justify);
    }

    switch (res) {
        case LXB_CSS_ALIGN_MEMORY:
            return lxb_css_parser_memory_fail(parser);

        case LXB_CSS_ALIGN_MISMATCH:
            return lxb_css_parser_failed(parser);

        case LXB_CSS_ALIGN_CONSUMED:
            break;
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN__END) {
        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_align_content(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_alignment(parser, token, declar->u.align_content,
                                            LXB_CSS_ALIGN_CONTENT_GRAMMAR);
}

bool
lxb_css_property_state_justify_content(lxb_css_parser_t *parser,
                                       const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_alignment(parser, token, declar->u.justify_content,
                                            LXB_CSS_JUSTIFY_CONTENT_GRAMMAR);
}

bool
lxb_css_property_state_align_self(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_alignment(parser, token, declar->u.align_self,
                                            LXB_CSS_ALIGN_SELF_GRAMMAR);
}

bool
lxb_css_property_state_justify_self(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_alignment(parser, token, declar->u.justify_self,
                                            LXB_CSS_JUSTIFY_SELF_GRAMMAR);
}

bool
lxb_css_property_state_align_items(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_alignment(parser, token, declar->u.align_items,
                                            LXB_CSS_ALIGN_ITEMS_GRAMMAR);
}

bool
lxb_css_property_state_justify_items(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_alignment(parser, token, declar->u.justify_items,
                                            LXB_CSS_JUSTIFY_ITEMS_GRAMMAR);
}

bool
lxb_css_property_state_place_content(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_place(parser, token, declar->u.place_content,
                                        LXB_CSS_ALIGN_CONTENT_GRAMMAR,
                                        LXB_CSS_JUSTIFY_CONTENT_GRAMMAR);
}

bool
lxb_css_property_state_place_self(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_place(parser, token, declar->u.place_self,
                                        LXB_CSS_ALIGN_SELF_GRAMMAR,
                                        LXB_CSS_JUSTIFY_SELF_GRAMMAR);
}

bool
lxb_css_property_state_place_items(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_place(parser, token, declar->u.place_items,
                                        LXB_CSS_ALIGN_ITEMS_GRAMMAR,
                                        LXB_CSS_JUSTIFY_ITEMS_GRAMMAR);
}

bool
lxb_css_property_state_dominant_baseline(lxb_css_parser_t *parser,
                                         const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_DOMINANT_BASELINE_AUTO:
        case LXB_CSS_DOMINANT_BASELINE_TEXT_BOTTOM:
        case LXB_CSS_DOMINANT_BASELINE_ALPHABETIC:
        case LXB_CSS_DOMINANT_BASELINE_IDEOGRAPHIC:
        case LXB_CSS_DOMINANT_BASELINE_MIDDLE:
        case LXB_CSS_DOMINANT_BASELINE_CENTRAL:
        case LXB_CSS_DOMINANT_BASELINE_MATHEMATICAL:
        case LXB_CSS_DOMINANT_BASELINE_HANGING:
        case LXB_CSS_DOMINANT_BASELINE_TEXT_TOP:
            declar->u.dominant_baseline->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_alignment_baseline_h(lxb_css_parser_t *parser,
                                            const lxb_css_syntax_token_t *token,
                                            lxb_css_property_alignment_baseline_t *ab)
{
    lxb_css_value_type_t type;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return false;
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        case LXB_CSS_ALIGNMENT_BASELINE_BASELINE:
        case LXB_CSS_ALIGNMENT_BASELINE_TEXT_BOTTOM:
        case LXB_CSS_ALIGNMENT_BASELINE_ALPHABETIC:
        case LXB_CSS_ALIGNMENT_BASELINE_IDEOGRAPHIC:
        case LXB_CSS_ALIGNMENT_BASELINE_MIDDLE:
        case LXB_CSS_ALIGNMENT_BASELINE_CENTRAL:
        case LXB_CSS_ALIGNMENT_BASELINE_MATHEMATICAL:
        case LXB_CSS_ALIGNMENT_BASELINE_TEXT_TOP:
            ab->type = type;

            lxb_css_syntax_parser_consume(parser);
            return true;

        default:
            return false;
    }
}

bool
lxb_css_property_state_baseline_shift_h(lxb_css_parser_t *parser,
                                        const lxb_css_syntax_token_t *token,
                                        lxb_css_property_baseline_shift_t *bs)
{
    bool res;
    lxb_css_value_type_t type;

    res = lxb_css_property_state_length_percentage(parser, token, bs);

    if (res) {
        return true;
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return false;
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        case LXB_CSS_BASELINE_SHIFT_SUB:
        case LXB_CSS_BASELINE_SHIFT_SUPER:
        case LXB_CSS_BASELINE_SHIFT_TOP:
        case LXB_CSS_BASELINE_SHIFT_CENTER:
        case LXB_CSS_BASELINE_SHIFT_BOTTOM:
            bs->type = type;

            lxb_css_syntax_parser_consume(parser);
            return true;

        default:
            return false;
    }
}

bool
lxb_css_property_state_vertical_align(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    uint8_t maps;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_vertical_align_t *va = declar->u.vertical_align;

    maps = 0;

again:

    res = lxb_css_property_state_alignment_baseline_h(parser, token,
                                                      &va->alignment);
    if (res) {
        if (maps & 1 << 1) {
            return lxb_css_parser_failed(parser);
        }

        maps |= 1 << 1;

        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        res = lxb_css_property_state_baseline_shift_h(parser, token,
                                                      &va->shift);
        if (res) {
            if (maps & 1 << 2) {
                return lxb_css_parser_failed(parser);
            }

            maps |= 1 << 2;

            token = lxb_css_syntax_parser_token_wo_ws(parser);
            lxb_css_property_state_check_token(parser, token);
        }
    }
    else {
        res = lxb_css_property_state_baseline_shift_h(parser, token,
                                                      &va->shift);
        if (res) {
            if (maps & 1 << 2) {
                return lxb_css_parser_failed(parser);
            }

            maps |= 1 << 2;

            token = lxb_css_syntax_parser_token_wo_ws(parser);
            lxb_css_property_state_check_token(parser, token);

            res = lxb_css_property_state_alignment_baseline_h(parser, token,
                                                              &va->alignment);
            if (res) {
                if (maps & 1 << 1) {
                    return lxb_css_parser_failed(parser);
                }

                maps |= 1 << 1;

                token = lxb_css_syntax_parser_token_wo_ws(parser);
                lxb_css_property_state_check_token(parser, token);
            }
        }
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        if (maps != 0) {
            return lxb_css_parser_success(parser);
        }

        return lxb_css_parser_failed(parser);
    }

    if (maps & 1 << 3) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_VERTICAL_ALIGN_FIRST:
        case LXB_CSS_VERTICAL_ALIGN_LAST:
            va->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    maps = 1 << 3;

    goto again;
}

bool
lxb_css_property_state_baseline_source(lxb_css_parser_t *parser,
                                       const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_BASELINE_SOURCE_AUTO:
        case LXB_CSS_BASELINE_SOURCE_FIRST:
        case LXB_CSS_BASELINE_SOURCE_LAST:
            declar->u.baseline_source->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_alignment_baseline(lxb_css_parser_t *parser,
                                          const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_ALIGNMENT_BASELINE_BASELINE:
        case LXB_CSS_ALIGNMENT_BASELINE_TEXT_BOTTOM:
        case LXB_CSS_ALIGNMENT_BASELINE_ALPHABETIC:
        case LXB_CSS_ALIGNMENT_BASELINE_IDEOGRAPHIC:
        case LXB_CSS_ALIGNMENT_BASELINE_MIDDLE:
        case LXB_CSS_ALIGNMENT_BASELINE_CENTRAL:
        case LXB_CSS_ALIGNMENT_BASELINE_MATHEMATICAL:
        case LXB_CSS_ALIGNMENT_BASELINE_TEXT_TOP:
            declar->u.alignment_baseline->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_baseline_shift(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    res = lxb_css_property_state_length_percentage(parser, token,
                                                   declar->u.baseline_shift);
    if (res) {
        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_BASELINE_SHIFT_SUB:
        case LXB_CSS_BASELINE_SHIFT_SUPER:
        case LXB_CSS_BASELINE_SHIFT_TOP:
        case LXB_CSS_BASELINE_SHIFT_CENTER:
        case LXB_CSS_BASELINE_SHIFT_BOTTOM:
            declar->u.baseline_shift->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_line_height(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    res = lxb_css_property_state_number_length_percentage(parser, token,
                                                          declar->u.line_height);
    if (res) {
        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_LINE_HEIGHT_NORMAL:
            declar->u.line_height->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_z_index(lxb_css_parser_t *parser,
                               const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (lxb_css_property_state_value_math(parser, token, LXB_CSS_MATH_PRODUCTION_INTEGER, &declar->u.z_index->type,
                                          &declar->u.z_index->math, &res)) {
        return res;
    }

    res = lxb_css_property_state_integer(parser, token,
                                         &declar->u.z_index->integer);
    if (res) {
        declar->u.z_index->type = LXB_CSS_VALUE__INTEGER;
        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_Z_INDEX_AUTO:
            declar->u.z_index->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_direction(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_DIRECTION_LTR:
        case LXB_CSS_DIRECTION_RTL:
            declar->u.direction->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_unicode_bidi(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_UNICODE_BIDI_NORMAL:
        case LXB_CSS_UNICODE_BIDI_EMBED:
        case LXB_CSS_UNICODE_BIDI_ISOLATE:
        case LXB_CSS_UNICODE_BIDI_BIDI_OVERRIDE:
        case LXB_CSS_UNICODE_BIDI_ISOLATE_OVERRIDE:
        case LXB_CSS_UNICODE_BIDI_PLAINTEXT:
            declar->u.unicode_bidi->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_writing_mode(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_WRITING_MODE_HORIZONTAL_TB:
        case LXB_CSS_WRITING_MODE_VERTICAL_RL:
        case LXB_CSS_WRITING_MODE_VERTICAL_LR:
        case LXB_CSS_WRITING_MODE_SIDEWAYS_RL:
        case LXB_CSS_WRITING_MODE_SIDEWAYS_LR:
            declar->u.writing_mode->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_text_orientation(lxb_css_parser_t *parser,
                                        const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_TEXT_ORIENTATION_MIXED:
        case LXB_CSS_TEXT_ORIENTATION_UPRIGHT:
        case LXB_CSS_TEXT_ORIENTATION_SIDEWAYS:
            declar->u.text_orientation->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_text_combine_upright(lxb_css_parser_t *parser,
                                            const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_text_combine_upright_t *tcu = declar->u.text_combine_upright;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_TEXT_COMBINE_UPRIGHT_NONE:
        case LXB_CSS_TEXT_COMBINE_UPRIGHT_ALL:
            tcu->type = type;
            break;

        case LXB_CSS_TEXT_COMBINE_UPRIGHT_DIGITS:
            tcu->type = type;

            lxb_css_syntax_parser_consume(parser);
            token = lxb_css_syntax_parser_token_wo_ws(parser);
            lxb_css_property_state_check_token(parser, token);

            res = lxb_css_property_state_integer(parser, token,
                                                 &tcu->digits);
            if (res) {
                if (tcu->digits.num != 2 && tcu->digits.num != 4) {
                    return lxb_css_parser_failed(parser);
                }
            }

            return lxb_css_parser_success(parser);

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

/* One `<'overflow-x'>` keyword (overflow-y's set is the same values), with css-overflow-3 §3.1's `overlay`, "a
   legacy value alias of auto", converted at parse time as css-cascade-5 §4.1.1 "Value Aliasing" says.
   LXB_CSS_VALUE__UNDEF for any other token. */
static lxb_css_value_type_t
lxb_css_property_overflow_keyword(const lxb_css_syntax_token_t *token)
{
    lxb_css_value_type_t type;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return LXB_CSS_VALUE__UNDEF;
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        case LXB_CSS_VALUE_OVERLAY:
            return LXB_CSS_OVERFLOW_X_AUTO;

        case LXB_CSS_OVERFLOW_X_VISIBLE:
        case LXB_CSS_OVERFLOW_X_HIDDEN:
        case LXB_CSS_OVERFLOW_X_CLIP:
        case LXB_CSS_OVERFLOW_X_SCROLL:
        case LXB_CSS_OVERFLOW_X_AUTO:
            return type;

        default:
            return LXB_CSS_VALUE__UNDEF;
    }
}

bool
lxb_css_property_state_overflow_x(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (!lxb_css_property_state_global(token, &type)) {
        type = lxb_css_property_overflow_keyword(token);
        if (type == LXB_CSS_VALUE__UNDEF) {
            return lxb_css_parser_failed(parser);
        }
    }

    declar->u.overflow_x->type = type;

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

/* css-overflow-3 §3.1: `overflow: <'overflow-block'>{1,2}` "sets the specified values of overflow-x and
   overflow-y in that order. If the second value is omitted, it is copied from the first." A CSS-wide keyword
   is the whole value and sets both. */
bool
lxb_css_property_state_overflow(lxb_css_parser_t *parser,
                                const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_overflow_t *of = declar->u.overflow;

    if (lxb_css_property_state_global(token, &type)) {
        of->x = type;
        of->y = type;

        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    of->x = lxb_css_property_overflow_keyword(token);
    if (of->x == LXB_CSS_VALUE__UNDEF) {
        return lxb_css_parser_failed(parser);
    }

    of->y = of->x;

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
        return lxb_css_parser_success(parser);
    }

    of->y = lxb_css_property_overflow_keyword(token);
    if (of->y == LXB_CSS_VALUE__UNDEF) {
        return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_overflow_y(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_overflow_x(parser, token, ctx);
}

bool
lxb_css_property_state_overflow_block(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_overflow_x(parser, token, ctx);
}

bool
lxb_css_property_state_overflow_inline(lxb_css_parser_t *parser,
                                       const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_overflow_x(parser, token, ctx);
}

bool
lxb_css_property_state_text_overflow(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_STRING) {
        const lxb_css_syntax_token_string_t *str = lxb_css_syntax_token_string(token);

        if (lexbor_str_init_append(&declar->u.text_overflow->string, parser->memory->mraw,
                                   str->data, str->length) == NULL)
        {
            return lxb_css_parser_memory_fail(parser);
        }

        declar->u.text_overflow->type = LXB_CSS_VALUE__STRING;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_TEXT_OVERFLOW_CLIP:
        case LXB_CSS_TEXT_OVERFLOW_ELLIPSIS:
            declar->u.text_overflow->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

lxb_status_t
lxb_css_property_state_text_decoration_line_h(lxb_css_parser_t *parser,
                                              const lxb_css_syntax_token_t *token,
                                              lxb_css_property_text_decoration_line_t *tdl)
{
    lxb_css_value_type_t type;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return LXB_STATUS_NEXT;
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        case LXB_CSS_TEXT_DECORATION_LINE_NONE:
            tdl->type = type;

            lxb_css_syntax_parser_consume(parser);
            return LXB_STATUS_OK;

        default:
            goto first;
    }

next:

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    if (token == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return LXB_STATUS_OK;
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);

first:

    switch (type) {
        case LXB_CSS_TEXT_DECORATION_LINE_UNDERLINE:
            if (tdl->underline != LXB_CSS_VALUE__UNDEF) {
                return LXB_STATUS_STOP;
            }

            tdl->underline = type;
            goto next;

        case LXB_CSS_TEXT_DECORATION_LINE_OVERLINE:
            if (tdl->overline != LXB_CSS_VALUE__UNDEF) {
                return LXB_STATUS_STOP;
            }

            tdl->overline = type;
            goto next;

        case LXB_CSS_TEXT_DECORATION_LINE_LINE_THROUGH:
            if (tdl->line_through != LXB_CSS_VALUE__UNDEF) {
                return LXB_STATUS_STOP;
            }

            tdl->line_through = type;
            goto next;

        case LXB_CSS_TEXT_DECORATION_LINE_BLINK:
            if (tdl->blink != LXB_CSS_VALUE__UNDEF) {
                return LXB_STATUS_STOP;
            }

            tdl->blink = type;
            goto next;

        default:
            if (tdl->underline != LXB_CSS_VALUE__UNDEF
                || tdl->overline != LXB_CSS_VALUE__UNDEF
                || tdl->line_through != LXB_CSS_VALUE__UNDEF
                || tdl->blink != LXB_CSS_VALUE__UNDEF)
            {
                return LXB_STATUS_OK;
            }

            return LXB_STATUS_NEXT;
    }
}

bool
lxb_css_property_state_text_decoration_line(lxb_css_parser_t *parser,
                                            const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_status_t status;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_text_decoration_line_t *tdl = declar->u.text_decoration_line;

    status = lxb_css_property_state_text_decoration_line_h(parser, token, tdl);

    if (status == LXB_STATUS_OK) {
        return lxb_css_parser_success(parser);
    }
    else if (status == LXB_STATUS_STOP) {
        return lxb_css_parser_failed(parser);
    }
    else if (status != LXB_STATUS_NEXT) {
        return lxb_css_parser_memory_fail(parser);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            tdl->type = type;

            lxb_css_syntax_parser_consume(parser);
            return lxb_css_parser_success(parser);

        default:
            return lxb_css_parser_failed(parser);
    }
}

bool
lxb_css_property_state_text_decoration_style_h(lxb_css_parser_t *parser,
                            const lxb_css_syntax_token_t *token,
                            lxb_css_property_text_decoration_style_t *tds)
{
    lxb_css_value_type_t type;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return false;
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        case LXB_CSS_TEXT_DECORATION_STYLE_SOLID:
        case LXB_CSS_TEXT_DECORATION_STYLE_DOUBLE:
        case LXB_CSS_TEXT_DECORATION_STYLE_DOTTED:
        case LXB_CSS_TEXT_DECORATION_STYLE_DASHED:
        case LXB_CSS_TEXT_DECORATION_STYLE_WAVY:
            tds->type = type;

            lxb_css_syntax_parser_consume(parser);
            return true;

        default:
            return false;
    }
}

bool
lxb_css_property_state_text_decoration_style(lxb_css_parser_t *parser,
                                             const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
        /* Local. */
        case LXB_CSS_TEXT_DECORATION_STYLE_SOLID:
        case LXB_CSS_TEXT_DECORATION_STYLE_DOUBLE:
        case LXB_CSS_TEXT_DECORATION_STYLE_DOTTED:
        case LXB_CSS_TEXT_DECORATION_STYLE_DASHED:
        case LXB_CSS_TEXT_DECORATION_STYLE_WAVY:
            declar->u.text_decoration_style->type = type;
            break;

        default:
            return lxb_css_parser_failed(parser);
    }

    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_text_decoration_color(lxb_css_parser_t *parser,
                                             const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_color(parser, token, ctx);
}

bool
lxb_css_property_state__webkit_text_fill_color(lxb_css_parser_t *parser,
                                               const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_color(parser, token, ctx);
}

/* `auto`, `from_font` where it is asked for, or a `<length-percentage>`. False without consuming for another token. */
static bool
lxb_css_property_state_text_line_length(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token, bool from_font,
                                        lxb_css_value_length_percentage_t *length)
{
    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        lxb_css_value_type_t type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                                          lxb_css_syntax_token_ident(token)->length);

        if (type != LXB_CSS_VALUE_AUTO && !(from_font && type == LXB_CSS_VALUE_FROM_FONT)) {
            return false;
        }

        length->type = type;
        lxb_css_syntax_parser_consume(parser);

        return true;
    }

    return lxb_css_property_state_length_percentage(parser, token, length);
}

bool
lxb_css_property_state_text_decoration(lxb_css_parser_t *parser,
                                       const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res, line, style, color, thickness;
    lxb_status_t status;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_text_decoration_t *td = declar->u.text_decoration;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        goto lsc;
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        /* Global. */
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            td->line.type = type;

            lxb_css_syntax_parser_consume(parser);
            return lxb_css_parser_success(parser);

        default:
            break;
    }

lsc:

    line = false;
    style = false;
    color = false;
    thickness = false;

    for (size_t i = 0; i < 4; i++) {
        if (!line) {
            status = lxb_css_property_state_text_decoration_line_h(parser, token,
                                                                   &td->line);
            if (status == LXB_STATUS_OK) {
                token = lxb_css_syntax_parser_token_wo_ws(parser);
                lxb_css_property_state_check_token(parser, token);

                line = true;
            }
            else if (status == LXB_STATUS_STOP) {
                return lxb_css_parser_failed(parser);
            }
            else if (status != LXB_STATUS_NEXT) {
                return lxb_css_parser_memory_fail(parser);
            }
        }

        if (!thickness && lxb_css_property_state_text_line_length(parser, token, true, &td->thickness)) {
            token = lxb_css_syntax_parser_token_wo_ws(parser);
            lxb_css_property_state_check_token(parser, token);

            thickness = true;
        }

        if (!style) {
            res = lxb_css_property_state_text_decoration_style_h(parser, token,
                                                                 &td->style);
            if (res) {
                token = lxb_css_syntax_parser_token_wo_ws(parser);
                lxb_css_property_state_check_token(parser, token);

                style = true;
            }
        }

        if (!color) {
            res = lxb_css_property_state_color_handler(parser, token,
                                         (lxb_css_value_color_t *) &td->color,
                                         &status);
            if (res) {
                token = lxb_css_syntax_parser_token_wo_ws(parser);
                lxb_css_property_state_check_token(parser, token);

                color = true;
            }
            else {
                if (status != LXB_STATUS_OK) {
                    return lxb_css_parser_failed(parser);
                }
            }
        }
    }

    if (!line && !style && !color && !thickness) {
        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

/* Border-radius. */

/* One `<length-percentage [0,∞]>` of css-backgrounds-3 §4.1 "Curve Radii: the border-radius properties", whose
   "Negative values are invalid". False without consuming for a token that is no length-percentage. */
static bool
lxb_css_property_state_radius(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token,
                              lxb_css_value_length_percentage_t *lp)
{
    if (!lxb_css_property_state_length_percentage(parser, token, lp)) {
        return false;
    }

    if (lp->type == LXB_CSS_VALUE__PERCENTAGE) {
        return lp->u.percentage.num >= 0;
    }

    /* css-values-4 §10.12: a math function's range is checked on its result, not its text. */
    if (lp->type == LXB_CSS_VALUE__MATH) {
        return true;
    }

    return lp->u.length.num >= 0;
}

static bool
lxb_css_property_state_is_length_percentage(const lxb_css_syntax_token_t *token)
{
    return token->type == LXB_CSS_SYNTAX_TOKEN_DIMENSION
           || token->type == LXB_CSS_SYNTAX_TOKEN_NUMBER
           || token->type == LXB_CSS_SYNTAX_TOKEN_PERCENTAGE;
}

/* §4.1's longhand: `<length-percentage [0,∞]>{1,2}`, the horizontal radius then the vertical; "If the second
   value is omitted it is copied from the first." A CSS-wide keyword is the whole value. */
static bool
lxb_css_property_state_radius_corner(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token,
                                     lxb_css_property_border_radius_corner_t *corner)
{
    lxb_css_value_type_t type;

    if (lxb_css_property_state_global(token, &type)) {
        corner->h.type = type;
        corner->v.type = type;

        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    if (!lxb_css_property_state_radius(parser, token, &corner->h)) {
        return lxb_css_parser_failed(parser);
    }

    corner->v = corner->h;

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
        return lxb_css_parser_success(parser);
    }

    if (!lxb_css_property_state_radius(parser, token, &corner->v)) {
        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_border_top_left_radius(lxb_css_parser_t *parser,
                                              const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_radius_corner(parser, token, declar->u.border_top_left_radius);
}

bool
lxb_css_property_state_border_top_right_radius(lxb_css_parser_t *parser,
                                               const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_radius_corner(parser, token, declar->u.border_top_right_radius);
}

bool
lxb_css_property_state_border_bottom_right_radius(lxb_css_parser_t *parser,
                                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_radius_corner(parser, token, declar->u.border_bottom_right_radius);
}

bool
lxb_css_property_state_border_bottom_left_radius(lxb_css_parser_t *parser,
                                                 const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_radius_corner(parser, token, declar->u.border_bottom_left_radius);
}

/* Up to four radii of one axis of the shorthand, then §4.1's omission rule: "If bottom-left is omitted it is
   the same as top-right. If bottom-right is omitted it is the same as top-left. If top-right is omitted it is
   the same as top-left." Answers the first token after them, or NULL when a radius is invalid or none is
   given; `*memory` is false when the token read failed for lack of memory. */
static const lxb_css_syntax_token_t *
lxb_css_property_state_radius_axis(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token,
                                   lxb_css_value_length_percentage_t r[4], bool *memory)
{
    size_t n = 0;

    *memory = true;

    while (n < 4 && lxb_css_property_state_is_length_percentage(token)) {
        if (!lxb_css_property_state_radius(parser, token, &r[n])) {
            return NULL;
        }

        n++;

        token = lxb_css_syntax_parser_token_wo_ws(parser);
        if (token == NULL) {
            *memory = false;
            return NULL;
        }
    }

    if (n == 0) {
        return NULL;
    }

    if (n < 2) {
        r[1] = r[0];
    }

    if (n < 3) {
        r[2] = r[0];
    }

    if (n < 4) {
        r[3] = r[1];
    }

    return token;
}

/* §4.1's shorthand: `<length-percentage [0,∞]>{1,4} [ / <length-percentage [0,∞]>{1,4} ]?`. "If there is no
   slash, then the values set the radii in both axes equally." A CSS-wide keyword is the whole value. */
bool
lxb_css_property_state_border_radius(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    size_t i;
    bool memory;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_border_radius_t *br = declar->u.border_radius;

    if (lxb_css_property_state_global(token, &type)) {
        for (i = 0; i < 4; i++) {
            br->h[i].type = type;
            br->v[i].type = type;
        }

        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    token = lxb_css_property_state_radius_axis(parser, token, br->h, &memory);
    if (token == NULL) {
        return memory ? lxb_css_parser_failed(parser) : lxb_css_parser_memory_fail(parser);
    }

    for (i = 0; i < 4; i++) {
        br->v[i] = br->h[i];
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_DELIM || lxb_css_syntax_token_delim_char(token) != '/') {
        return lxb_css_parser_success(parser);
    }

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    token = lxb_css_property_state_radius_axis(parser, token, br->v, &memory);
    if (token == NULL) {
        return memory ? lxb_css_parser_failed(parser) : lxb_css_parser_memory_fail(parser);
    }

    return lxb_css_parser_success(parser);
}

/* SVG 2 §13 "Painting: Filling, Stroking and Marker Symbols". */

static lxb_css_value_type_t
lxb_css_property_state_css_wide(const lxb_css_syntax_token_t *token)
{
    lxb_css_value_type_t type;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return LXB_CSS_VALUE__UNDEF;
    }

    type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length);
    switch (type) {
        case LXB_CSS_VALUE_INITIAL:
        case LXB_CSS_VALUE_INHERIT:
        case LXB_CSS_VALUE_UNSET:
        case LXB_CSS_VALUE_REVERT:
            return type;

        default:
            return LXB_CSS_VALUE__UNDEF;
    }
}

/* A `<url>` (css-values-4 §4.5 "Resource Locators: the <url> type"): an unquoted url token, or `url(` followed by
   a string and `)`. The string is copied into `paint->url` before its token is consumed. */
static bool
lxb_css_property_state_paint_url(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token,
                                 lxb_css_property_fill_t *paint)
{
    bool function;
    const lxb_css_syntax_token_string_t *str;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_URL) {
        function = false;
        str = lxb_css_syntax_token_url(token);
    }
    else if (token->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION
             && lxb_css_syntax_token_function(token)->length == 3
             && lexbor_str_data_ncasecmp(lxb_css_syntax_token_function(token)->data,
                                         (const lxb_char_t *) "url", 3))
    {
        function = true;
        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        if (token == NULL || token->type != LXB_CSS_SYNTAX_TOKEN_STRING) {
            return false;
        }

        str = lxb_css_syntax_token_string(token);
    }
    else {
        return false;
    }

    (void) lexbor_str_init(&paint->url, parser->memory->mraw, str->length);
    if (paint->url.data == NULL) {
        return false;
    }

    memcpy(paint->url.data, str->data, str->length);
    paint->url.data[str->length] = '\0';
    paint->url.length = str->length;

    lxb_css_syntax_parser_consume(parser);

    if (function) {
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        if (token == NULL || token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
            return false;
        }

        lxb_css_syntax_parser_consume(parser);
    }

    paint->type = LXB_CSS_VALUE__URL;
    paint->fallback = LXB_CSS_VALUE__UNDEF;

    return true;
}

/* SVG 2 §13.2 "Specifying paint": `<paint> = none | <color> | <url> [none | <color>]? | context-fill |
   context-stroke`. */
static bool
lxb_css_property_state_paint(lxb_css_parser_t *parser,
                             const lxb_css_syntax_token_t *token,
                             lxb_css_property_fill_t *paint)
{
    lxb_status_t status;
    lxb_css_value_type_t type;

    type = lxb_css_property_state_css_wide(token);
    if (type != LXB_CSS_VALUE__UNDEF) {
        paint->type = type;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        switch (type) {
            case LXB_CSS_VALUE_NONE:
            case LXB_CSS_VALUE_CONTEXT_FILL:
            case LXB_CSS_VALUE_CONTEXT_STROKE:
                paint->type = type;
                lxb_css_syntax_parser_consume(parser);
                return lxb_css_parser_success(parser);

            default:
                break;
        }
    }

    if (lxb_css_property_state_paint_url(parser, token, paint)) {
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
            return lxb_css_parser_success(parser);
        }

        if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT
            && lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length) == LXB_CSS_VALUE_NONE)
        {
            paint->fallback = LXB_CSS_VALUE_NONE;
            lxb_css_syntax_parser_consume(parser);
            return lxb_css_parser_success(parser);
        }

        if (!lxb_css_property_state_color_handler(parser, token, &paint->color, &status)) {
            return lxb_css_parser_failed(parser);
        }

        paint->fallback = LXB_CSS_VALUE__COLOR;
        return lxb_css_parser_success(parser);
    }

    if (!lxb_css_property_state_color_handler(parser, token, &paint->color, &status)) {
        return lxb_css_parser_failed(parser);
    }

    paint->type = LXB_CSS_VALUE__COLOR;

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_fill(lxb_css_parser_t *parser,
                            const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_paint(parser, token, declar->u.fill);
}

bool
lxb_css_property_state_stroke(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_paint(parser, token, declar->u.stroke);
}

/* SVG 2 §13.4.3 and §13.5.2: `<'opacity'>`, a number or a percentage, which computed value time clamps. A
   percentage is held as its number, which is how Chrome 155 serializes the specified value (`50%` reads back
   `0.5`). */
static bool
lxb_css_property_state_paint_opacity(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token,
                                     lxb_css_value_number_percentage_t *np)
{
    lxb_css_value_type_t type;

    if (lxb_css_property_state_number_percentage(parser, token, np)) {
        if (np->type == LXB_CSS_VALUE__PERCENTAGE) {
            np->type = LXB_CSS_VALUE__NUMBER;
            np->u.number.num = np->u.percentage.num / 100.0;
            np->u.number.is_float = true;
        }

        return lxb_css_parser_success(parser);
    }

    type = lxb_css_property_state_css_wide(token);
    if (type == LXB_CSS_VALUE__UNDEF) {
        return lxb_css_parser_failed(parser);
    }

    np->type = type;
    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_fill_opacity(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_paint_opacity(parser, token, declar->u.fill_opacity);
}

bool
lxb_css_property_state_stroke_opacity(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_paint_opacity(parser, token, declar->u.stroke_opacity);
}

/* SVG 2 §14.2.4.2's stop-color, `<'color'>`. */
bool
lxb_css_property_state_stop_color(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    return lxb_css_property_state_color(parser, token, ctx);
}

/* SVG 2 §14.2.4.2's stop-opacity, `<'opacity'>`, read as fill-opacity is. */
bool
lxb_css_property_state_stop_opacity(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_paint_opacity(parser, token, declar->u.stop_opacity);
}

/* `<length-percentage> | <number>`, refused below zero when `non_negative` (SVG 2 §13.5.3's stroke-width: "A
   negative value is invalid"). */
static bool
lxb_css_property_state_svg_length(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token,
                                  lxb_css_value_number_length_percentage_t *nlp,
                                  bool non_negative)
{
    lxb_css_value_type_t type;

    if (lxb_css_property_state_number_length_percentage(parser, token, nlp)) {
        if (non_negative
            && ((nlp->type == LXB_CSS_VALUE__NUMBER && nlp->u.number.num < 0)
                || (nlp->type == LXB_CSS_VALUE__LENGTH && nlp->u.length.num < 0)
                || (nlp->type == LXB_CSS_VALUE__PERCENTAGE && nlp->u.percentage.num < 0)))
        {
            return lxb_css_parser_failed(parser);
        }

        return lxb_css_parser_success(parser);
    }

    type = lxb_css_property_state_css_wide(token);
    if (type == LXB_CSS_VALUE__UNDEF) {
        return lxb_css_parser_failed(parser);
    }

    nlp->type = type;
    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

bool
lxb_css_property_state_stroke_width(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_svg_length(parser, token, declar->u.stroke_width, true);
}

/* SVG 2 §13.5.6's stroke-dashoffset: `<length-percentage> | <number>`, negative values allowed. */
bool
lxb_css_property_state_stroke_dashoffset(lxb_css_parser_t *parser,
                                         const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_svg_length(parser, token, declar->u.stroke_dashoffset, false);
}

/* SVG 2 §13.5.5's stroke-miterlimit: a non-negative `<number>` (Chrome 155 takes 0 and 0.5 and refuses -1). */
bool
lxb_css_property_state_stroke_miterlimit(lxb_css_parser_t *parser,
                                         const lxb_css_syntax_token_t *token, void *ctx)
{
    bool res;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_stroke_miterlimit_t *ml = declar->u.stroke_miterlimit;

    if (lxb_css_property_state_value_math(parser, token, LXB_CSS_MATH_PRODUCTION_NUMBER, &ml->type, &ml->math,
                                          &res)) {
        return res;
    }

    if (lxb_css_property_state_number(parser, token, &ml->number)) {
        if (ml->number.num < 0) {
            return lxb_css_parser_failed(parser);
        }

        ml->type = LXB_CSS_VALUE__NUMBER;
        return lxb_css_parser_success(parser);
    }

    type = lxb_css_property_state_css_wide(token);
    if (type == LXB_CSS_VALUE__UNDEF) {
        return lxb_css_parser_failed(parser);
    }

    ml->type = type;
    lxb_css_syntax_parser_consume(parser);

    return lxb_css_parser_success(parser);
}

/* SVG 2 §13.5.6's stroke-dasharray: `none | [ <length-percentage> | <number> ]+#`, items separated by whitespace,
   a comma or both (Chrome 155 takes `1 2 3`, `1,2,3` and `1 , 2`, and refuses `1,,2` and a negative item). */
bool
lxb_css_property_state_stroke_dasharray(lxb_css_parser_t *parser,
                                        const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_stroke_dasharray_t *da = declar->u.stroke_dasharray;
    lxb_css_value_number_length_percentage_t item;
    size_t cap = 0;

    type = lxb_css_property_state_css_wide(token);
    if (type == LXB_CSS_VALUE__UNDEF && token->type == LXB_CSS_SYNTAX_TOKEN_IDENT
        && lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length) == LXB_CSS_VALUE_NONE)
    {
        type = LXB_CSS_VALUE_NONE;
    }
    if (type != LXB_CSS_VALUE__UNDEF) {
        da->type = type;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    da->type = LXB_CSS_VALUE__LIST;
    da->items = NULL;
    da->length = 0;

    for (;;) {
        /* A negative literal is refused; a math function's range is checked on its result (css-values-4
           §10.12 "Range Checking"). */
        if (!lxb_css_property_state_number_length_percentage(parser, token, &item)
            || (item.type != LXB_CSS_VALUE__MATH && item.u.number.num < 0))
        {
            return lxb_css_parser_failed(parser);
        }

        if (da->length == cap) {
            size_t ncap = cap ? cap * 2 : 4;
            void *v = da->items == NULL
                      ? lexbor_mraw_alloc(parser->memory->mraw, ncap * sizeof item)
                      : lexbor_mraw_realloc(parser->memory->mraw, da->items, ncap * sizeof item);

            if (v == NULL) {
                return lxb_css_parser_memory_fail(parser);
            }

            da->items = v;
            cap = ncap;
        }

        da->items[da->length++] = item;

        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
            return lxb_css_parser_success(parser);
        }

        if (token->type == LXB_CSS_SYNTAX_TOKEN_COMMA) {
            lxb_css_syntax_parser_consume(parser);
            token = lxb_css_syntax_parser_token_wo_ws(parser);
            lxb_css_property_state_check_token(parser, token);
        }
    }
}

/* The value of an ident or function token (its name, unescaped, without the `(`) as a string. A cast of the token
   to lexbor_str_t would read its leading `base`, the token's source span, instead. */
static lexbor_str_t
lxb_css_property_state_token_str(const lxb_css_syntax_token_string_t *token)
{
    return (lexbor_str_t) {.data = (lxb_char_t *) token->data, .length = token->length};
}

/* css-values-4 §4.2 "Unprefixed Author-defined Identifiers: the <custom-ident> type": "The CSS-wide keywords are not
   valid <custom-ident>s. The default keyword is reserved and is also not a valid <custom-ident>", in any ASCII case.
   The CSS-wide keywords are css-cascade-5 §7.3 "Explicit Defaulting"'s. */
static bool
lxb_css_property_state_custom_ident_excluded(const lexbor_str_t *name)
{
    static const char *const excluded[] = {
        "initial", "inherit", "unset", "revert", "revert-layer", "revert-rule", "default"
    };

    for (size_t i = 0; i < sizeof(excluded) / sizeof(excluded[0]); i++) {
        if (name->length == strlen(excluded[i])
            && lexbor_str_data_ncasecmp(name->data, (const lxb_char_t *) excluded[i], name->length))
        {
            return true;
        }
    }

    return false;
}

/* css-color-adjust-1 §2.2's color-scheme: `normal | [ light | dark | <custom-ident> ]+ && only?`. `normal`, `light`,
   `dark` and `only` are not <custom-ident>s here, and css-values-4 §4.2 excludes the CSS-wide keywords and
   `default` in every case permutation; a CSS-wide keyword is a value only alone. */
bool
lxb_css_property_state_color_scheme(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_color_scheme_t *cs = declar->u.color_scheme;
    lxb_css_property_color_scheme_entry_t *e;
    lexbor_str_t name_str;
    const lexbor_str_t *name;
    size_t cap = 0;
    bool only_seen = false;

    type = lxb_css_property_state_css_wide(token);
    if (type == LXB_CSS_VALUE__UNDEF && token->type == LXB_CSS_SYNTAX_TOKEN_IDENT
        && lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length) == LXB_CSS_VALUE_NORMAL)
    {
        type = LXB_CSS_VALUE_NORMAL;
    }
    if (type != LXB_CSS_VALUE__UNDEF) {
        cs->type = type;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    cs->type = LXB_CSS_VALUE__LIST;
    cs->items = NULL;
    cs->length = 0;
    cs->only = false;

    for (;;) {
        if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
            return lxb_css_parser_failed(parser);
        }

        name_str = lxb_css_property_state_token_str(lxb_css_syntax_token_ident(token));
        name = &name_str;
        type = lxb_css_value_by_name(name->data, name->length);

        if (type == LXB_CSS_VALUE_ONLY) {
            if (only_seen) {
                return lxb_css_parser_failed(parser);
            }
            only_seen = true;
        }
        else if (type == LXB_CSS_VALUE_NORMAL) {
            return lxb_css_parser_failed(parser);
        }
        else {
            if (type != LXB_CSS_VALUE_LIGHT && type != LXB_CSS_VALUE_DARK) {
                if (lxb_css_property_state_custom_ident_excluded(name)) {
                    return lxb_css_parser_failed(parser);
                }
                type = LXB_CSS_VALUE__CUSTOM_IDENT;
            }

            if (cs->length == cap) {
                size_t ncap = cap ? cap * 2 : 4;
                void *v = cs->items == NULL
                          ? lexbor_mraw_alloc(parser->memory->mraw, ncap * sizeof(*e))
                          : lexbor_mraw_realloc(parser->memory->mraw, cs->items, ncap * sizeof(*e));

                if (v == NULL) {
                    return lxb_css_parser_memory_fail(parser);
                }

                cs->items = v;
                cap = ncap;
            }

            e = &cs->items[cs->length++];
            e->type = type;
            e->ident.data = NULL;
            e->ident.length = 0;

            if (type == LXB_CSS_VALUE__CUSTOM_IDENT) {
                (void) lexbor_str_init(&e->ident, parser->memory->mraw, name->length);
                if (e->ident.data == NULL) {
                    return lxb_css_parser_memory_fail(parser);
                }

                memcpy(e->ident.data, name->data, name->length);
                e->ident.data[name->length] = '\0';
                e->ident.length = name->length;
            }
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
            if (cs->length == 0) {
                return lxb_css_parser_failed(parser);
            }

            cs->only = only_seen;
            return lxb_css_parser_success(parser);
        }
    }
}

/* css-counter-styles-3 §4 "Defining Anonymous Counter Styles: the symbols() function": `symbols( <symbols-type>?
   [ <string> | <image> ]+ )`, from the token after the function token. "If the system is alphabetic or numeric,
   there must be at least two <string>s or <image>s, or else the function is invalid." Chrome 155.0.8059.84 refuses
   every <image> argument (css8-chrome/ls2-chrome155.txt: `symbols(url(a.png))`, `symbols(fixed url(a.png))`), so
   the arguments are strings. CSS Syntax §5.5.10 "Consume a function" ends a function at its `)` or at EOF. */
static bool
lxb_css_property_state_symbols(lxb_css_parser_t *parser,
                               lxb_css_value_counter_style_t *cs)
{
    size_t cap = 0;
    lexbor_str_t *grown;
    lxb_css_value_type_t type;
    const lxb_css_syntax_token_t *token;
    const lxb_css_syntax_token_string_t *str;

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    cs->type = LXB_CSS_VALUE_SYMBOLS;
    cs->system = LXB_CSS_VALUE_SYMBOLIC;
    cs->symbols = NULL;
    cs->length = 0;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        switch (type) {
            case LXB_CSS_VALUE_CYCLIC:
            case LXB_CSS_VALUE_NUMERIC:
            case LXB_CSS_VALUE_ALPHABETIC:
            case LXB_CSS_VALUE_SYMBOLIC:
            case LXB_CSS_VALUE_FIXED:
                cs->system = type;
                break;

            default:
                return false;
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }

    while (token->type == LXB_CSS_SYNTAX_TOKEN_STRING) {
        if (cs->length == cap) {
            cap = cap ? cap * 2 : 4;
            grown = cs->symbols == NULL
                    ? lexbor_mraw_alloc(parser->memory->mraw, cap * sizeof(lexbor_str_t))
                    : lexbor_mraw_realloc(parser->memory->mraw, cs->symbols, cap * sizeof(lexbor_str_t));
            if (grown == NULL) {
                return lxb_css_parser_memory_fail(parser);
            }

            cs->symbols = grown;
        }

        str = lxb_css_syntax_token_string(token);
        if (lexbor_str_init_append(&cs->symbols[cs->length], parser->memory->mraw, str->data, str->length) == NULL) {
            return lxb_css_parser_memory_fail(parser);
        }

        cs->length++;

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }

    if (token->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        lxb_css_syntax_parser_consume(parser);
    }
    else if (token->type != LXB_CSS_SYNTAX_TOKEN__END) {
        return false;
    }

    if (cs->system == LXB_CSS_VALUE_ALPHABETIC || cs->system == LXB_CSS_VALUE_NUMERIC) {
        return cs->length >= 2;
    }

    return cs->length >= 1;
}

bool
lxb_css_property_state_counter_style(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token,
                                     lxb_css_value_counter_style_t *cs)
{
    lxb_css_value_type_t type;
    lexbor_str_t name_str;
    const lexbor_str_t *name;

    memset(cs, 0, sizeof(*cs));

    if (token->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION) {
        name_str = lxb_css_property_state_token_str(lxb_css_syntax_token_function(token));
        name = &name_str;
        if (name->length != 7
            || !lexbor_str_data_ncasecmp(name->data, (const lxb_char_t *) "symbols", 7))
        {
            return false;
        }

        return lxb_css_property_state_symbols(parser, cs);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return false;
    }

    /* §2.1 "Counter Style Names": a <counter-style-name> is a <custom-ident>, "The keyword none (including any
       ASCII case-insensitive permutation of it) is not a valid <counter-style-name>", and "the names defined in
       this specification are ASCII lowercased on parse". The ident's value is already unescaped, so Chrome 155's
       `DIS\43` is `disc`. */
    name_str = lxb_css_property_state_token_str(lxb_css_syntax_token_ident(token));
    name = &name_str;
    type = lxb_css_value_by_name(name->data, name->length);

    if (type == LXB_CSS_VALUE_NONE || lxb_css_property_state_custom_ident_excluded(name)) {
        return false;
    }

    if (lxb_css_value_counter_style_name_is_predefined(type)) {
        cs->type = type;
    }
    else {
        cs->type = LXB_CSS_VALUE__CUSTOM_IDENT;
        if (lexbor_str_init_append(&cs->name, parser->memory->mraw, name->data, name->length) == NULL) {
            return lxb_css_parser_memory_fail(parser);
        }
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

/* css-lists-3 §3.4 "Text-based Markers: the list-style-type property": `<counter-style> | <string> | none`. */
bool
lxb_css_property_state_list_style_type(lxb_css_parser_t *parser,
                                       const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_list_style_type_t *lst = declar->u.list_style_type;
    const lxb_css_syntax_token_string_t *str;

    if (lxb_css_property_state_global(token, &type)) {
        lst->type = type;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    if (token->type == LXB_CSS_SYNTAX_TOKEN_STRING) {
        str = lxb_css_syntax_token_string(token);
        if (lexbor_str_init_append(&lst->string, parser->memory->mraw, str->data, str->length) == NULL) {
            return lxb_css_parser_memory_fail(parser);
        }

        lst->type = LXB_CSS_VALUE__STRING;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT
        && lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length) == LXB_CSS_VALUE_NONE)
    {
        lst->type = LXB_CSS_VALUE_NONE;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    lst->type = LXB_CSS_VALUE__COUNTER_STYLE;
    if (!lxb_css_property_state_counter_style(parser, token, &lst->counter_style)) {
        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

/* Copy `str`'s `length` bytes into `out`, in the parser's mraw. */
static bool
lxb_css_property_state_content_str(lxb_css_parser_t *parser, lexbor_str_t *out,
                                   const lxb_char_t *data, size_t length)
{
    return lexbor_str_init_append(out, parser->memory->mraw, data, length) != NULL;
}

/* css-lists-3 §4.8 "Counters in Generated Content"' counter() and counters(), after the function token:
   `counter( <counter-name>, <counter-style>? )` and `counters( <counter-name>, <string>, <counter-style>? )`, the
   style also `none`. Consumes through the `)`. */
static bool
lxb_css_property_state_content_counter(lxb_css_parser_t *parser,
                                       lxb_css_property_content_item_t *item)
{
    const lxb_css_syntax_token_t *token;
    lexbor_str_t name;

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);
    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return false;
    }

    name = lxb_css_property_state_token_str(lxb_css_syntax_token_ident(token));
    if (lxb_css_property_state_custom_ident_excluded(&name)
        || !lxb_css_property_state_content_str(parser, &item->str, name.data, name.length))
    {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);
    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (item->type == LXB_CSS_VALUE_COUNTERS) {
        if (token->type != LXB_CSS_SYNTAX_TOKEN_COMMA) {
            return false;
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
        if (token->type != LXB_CSS_SYNTAX_TOKEN_STRING
            || !lxb_css_property_state_content_str(parser, &item->separator,
                                                   lxb_css_syntax_token_string(token)->data,
                                                   lxb_css_syntax_token_string(token)->length))
        {
            return false;
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }

    item->style.type = LXB_CSS_VALUE__UNDEF;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_COMMA) {
        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT
            && lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length) == LXB_CSS_VALUE_NONE)
        {
            item->style.type = LXB_CSS_VALUE_NONE;
            lxb_css_syntax_parser_consume(parser);
        }
        else if (!lxb_css_property_state_counter_style(parser, token, &item->style)) {
            return false;
        }

        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);

    return true;
}

/* One item of CSS Generated Content 3 §1's <content-list> (or, `alt`, of its <alt-text>) at `token`, consumed
   into `item`. A <url> is an unquoted url token or `url(` <string> `)`.
   Named residual. Not covered: the <image> functions (css-images-4's gradients and image-set()), which
   <content-list> admits and Chrome 155 accepts, and attr(), which css-values-5 makes an arbitrary substitution
   function (core/css/css_var.h names it). Next diff: an <image> item over the host's css-images grammar, and
   attr() beside var() in that substitution. Its absence shows as a `content` declaration holding one of them
   being dropped, so a ::before it names generates no box. */
static bool
lxb_css_property_state_content_item(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token,
                                    lxb_css_property_content_item_t *item, bool alt)
{
    lexbor_str_t name;
    lxb_css_value_type_t type;
    const lxb_css_syntax_token_string_t *str;

    memset(item, 0, sizeof(*item));

    switch (token->type) {
        case LXB_CSS_SYNTAX_TOKEN_STRING:
            str = lxb_css_syntax_token_string(token);
            item->type = LXB_CSS_VALUE__STRING;
            if (!lxb_css_property_state_content_str(parser, &item->str, str->data, str->length)) {
                return lxb_css_parser_memory_fail(parser);
            }

            lxb_css_syntax_parser_consume(parser);
            return true;

        case LXB_CSS_SYNTAX_TOKEN_URL:
            if (alt) {
                return false;
            }

            str = lxb_css_syntax_token_url(token);
            item->type = LXB_CSS_VALUE__URL;
            if (!lxb_css_property_state_content_str(parser, &item->str, str->data, str->length)) {
                return lxb_css_parser_memory_fail(parser);
            }

            lxb_css_syntax_parser_consume(parser);
            return true;

        case LXB_CSS_SYNTAX_TOKEN_IDENT:
            type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                         lxb_css_syntax_token_ident(token)->length);
            if (alt || (type != LXB_CSS_VALUE_OPEN_QUOTE && type != LXB_CSS_VALUE_CLOSE_QUOTE
                        && type != LXB_CSS_VALUE_NO_OPEN_QUOTE && type != LXB_CSS_VALUE_NO_CLOSE_QUOTE))
            {
                return false;
            }

            item->type = type;
            lxb_css_syntax_parser_consume(parser);
            return true;

        case LXB_CSS_SYNTAX_TOKEN_FUNCTION:
            name = lxb_css_property_state_token_str(lxb_css_syntax_token_function(token));

            if (name.length == 7 && lexbor_str_data_ncasecmp(name.data, (const lxb_char_t *) "counter", 7)) {
                item->type = LXB_CSS_VALUE_COUNTER;
                return lxb_css_property_state_content_counter(parser, item);
            }

            if (name.length == 8 && lexbor_str_data_ncasecmp(name.data, (const lxb_char_t *) "counters", 8)) {
                item->type = LXB_CSS_VALUE_COUNTERS;
                return lxb_css_property_state_content_counter(parser, item);
            }

            if (!alt && name.length == 3 && lexbor_str_data_ncasecmp(name.data, (const lxb_char_t *) "url", 3)) {
                lxb_css_syntax_parser_consume(parser);
                token = lxb_css_syntax_parser_token_wo_ws(parser);
                lxb_css_property_state_check_token(parser, token);
                if (token->type != LXB_CSS_SYNTAX_TOKEN_STRING) {
                    return false;
                }

                str = lxb_css_syntax_token_string(token);
                item->type = LXB_CSS_VALUE__URL;
                if (!lxb_css_property_state_content_str(parser, &item->str, str->data, str->length)) {
                    return lxb_css_parser_memory_fail(parser);
                }

                lxb_css_syntax_parser_consume(parser);
                token = lxb_css_syntax_parser_token_wo_ws(parser);
                lxb_css_property_state_check_token(parser, token);
                if (token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
                    return false;
                }

                lxb_css_syntax_parser_consume(parser);
                return true;
            }

            return false;

        default:
            return false;
    }
}

/* Append `item` to the `*length` items at `*items`, growing them in mraw. */
static bool
lxb_css_property_state_content_push(lxb_css_parser_t *parser, lxb_css_property_content_item_t **items,
                                    size_t *length, size_t *cap, const lxb_css_property_content_item_t *item)
{
    void *grown;

    if (*length == *cap) {
        *cap = *cap ? *cap * 2 : 4;
        grown = *items == NULL
                ? lexbor_mraw_alloc(parser->memory->mraw, *cap * sizeof(**items))
                : lexbor_mraw_realloc(parser->memory->mraw, *items, *cap * sizeof(**items));
        if (grown == NULL) {
            return false;
        }

        *items = grown;
    }

    (*items)[(*length)++] = *item;

    return true;
}

/* CSS Generated Content 3 §1 "Inserting and Replacing Content: the content property": `normal | none |
   <content-list> [/ <alt-text>]?`, every item one of lxb_css_property_state_content_item's. */
bool
lxb_css_property_state_content(lxb_css_parser_t *parser,
                               const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_content_t *content = declar->u.content;
    lxb_css_property_content_item_t item;
    size_t cap = 0, alt_cap = 0;
    bool alt = false;

    if (lxb_css_property_state_global(token, &type)) {
        content->type = type;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        if (type == LXB_CSS_VALUE_NORMAL || type == LXB_CSS_VALUE_NONE) {
            content->type = type;
            lxb_css_syntax_parser_consume(parser);
            return lxb_css_parser_success(parser);
        }
    }

    content->type = LXB_CSS_VALUE__LIST;

    for (;;) {
        if (!lxb_css_property_state_content_item(parser, token, &item, alt)) {
            return lxb_css_parser_failed(parser);
        }

        if (!(alt ? lxb_css_property_state_content_push(parser, &content->alt, &content->alt_length,
                                                         &alt_cap, &item)
                  : lxb_css_property_state_content_push(parser, &content->items, &content->length,
                                                         &cap, &item)))
        {
            return lxb_css_parser_memory_fail(parser);
        }

        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
            return lxb_css_parser_success(parser);
        }

        if (!alt && token->type == LXB_CSS_SYNTAX_TOKEN_DELIM && lxb_css_syntax_token_delim_char(token) == '/') {
            alt = true;
            lxb_css_syntax_parser_consume(parser);
            token = lxb_css_syntax_parser_token_wo_ws(parser);
            lxb_css_property_state_check_token(parser, token);
        }
    }
}

/* css-lists-3 §4.1 "Creating Counters: the counter-reset property" and §4.2 "Manipulating Counter Values: the
   counter-increment and counter-set properties": `[ <counter-name> <integer>? ]+ | none`, an omitted <integer>
   stored as `dflt`. A <counter-name> is a <custom-ident> that "cannot match the keyword none" (§4). Chrome
   155.0.8059.84 departs where a page observes it, and is followed (css15-chrome/ctr1-chrome155.txt and
   css16-chrome/ctr2-chrome155.txt in the lane scratchpad): §4.1's reversed() is refused, a literal <integer>
   (CSS Syntax §4.3.3's integer type flag, so `2.0` and `1e1` are refused) is clamped to a 32-bit signed integer,
   and a math function in the <integer> context is kept. */
static bool
lxb_css_property_state_counter_list(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                                    lxb_css_property_counter_list_t *list, long dflt)
{
    size_t cap = 0;
    double num;
    void *grown;
    lexbor_str_t name;
    lxb_css_value_type_t type;
    lxb_css_property_counter_t *item;

    type = lxb_css_property_state_css_wide(token);
    if (type == LXB_CSS_VALUE__UNDEF && token->type == LXB_CSS_SYNTAX_TOKEN_IDENT
        && lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length) == LXB_CSS_VALUE_NONE)
    {
        type = LXB_CSS_VALUE_NONE;
    }
    if (type != LXB_CSS_VALUE__UNDEF) {
        list->type = type;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    list->type = LXB_CSS_VALUE__LIST;
    list->items = NULL;
    list->length = 0;

    for (;;) {
        if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
            return lxb_css_parser_failed(parser);
        }

        name = lxb_css_property_state_token_str(lxb_css_syntax_token_ident(token));
        if (lxb_css_property_state_custom_ident_excluded(&name)
            || (name.length == 4 && lexbor_str_data_ncasecmp(name.data, (const lxb_char_t *) "none", 4)))
        {
            return lxb_css_parser_failed(parser);
        }

        if (list->length == cap) {
            cap = cap ? cap * 2 : 4;
            grown = list->items == NULL
                    ? lexbor_mraw_alloc(parser->memory->mraw, cap * sizeof(*list->items))
                    : lexbor_mraw_realloc(parser->memory->mraw, list->items, cap * sizeof(*list->items));
            if (grown == NULL) {
                return lxb_css_parser_memory_fail(parser);
            }

            list->items = grown;
        }

        item = &list->items[list->length++];
        memset(item, 0, sizeof(*item));
        if (!lxb_css_property_state_content_str(parser, &item->name, name.data, name.length)) {
            return lxb_css_parser_memory_fail(parser);
        }

        item->value.type = LXB_CSS_VALUE__INTEGER;
        item->value.integer.num = dflt;

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        if (token->type == LXB_CSS_SYNTAX_TOKEN_NUMBER) {
            if (lxb_css_syntax_token_number(token)->is_float) {
                return lxb_css_parser_failed(parser);
            }

            num = lxb_css_syntax_token_number(token)->num;
            item->value.integer.num = num >= 2147483647.0 ? 2147483647L
                                      : num <= -2147483648.0 ? -2147483648L : (long) num;

            lxb_css_syntax_parser_consume(parser);
            token = lxb_css_syntax_parser_token_wo_ws(parser);
            lxb_css_property_state_check_token(parser, token);
        }
        else if (token->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION) {
            item->value.math = lxb_css_property_state_math(parser, token, LXB_CSS_MATH_PRODUCTION_INTEGER);
            if (item->value.math == NULL) {
                return lxb_css_parser_failed(parser);
            }

            item->value.type = LXB_CSS_VALUE__MATH;
            token = lxb_css_syntax_parser_token_wo_ws(parser);
            lxb_css_property_state_check_token(parser, token);
        }

        if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
            return lxb_css_parser_success(parser);
        }
    }
}

bool
lxb_css_property_state_counter_reset(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_counter_list(parser, token, declar->u.counter_reset, 0);
}

bool
lxb_css_property_state_counter_increment(lxb_css_parser_t *parser,
                                         const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_counter_list(parser, token, declar->u.counter_increment, 1);
}

bool
lxb_css_property_state_counter_set(lxb_css_parser_t *parser,
                                   const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_counter_list(parser, token, declar->u.counter_set, 0);
}

/* css-content-3 §4.1 "Quotation Mark System: the quotes property": `auto | none | [ <string> <string> ]+`. */
bool
lxb_css_property_state_quotes(lxb_css_parser_t *parser,
                              const lxb_css_syntax_token_t *token, void *ctx)
{
    size_t cap = 0;
    void *grown;
    lxb_css_value_type_t type;
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_quotes_t *q = declar->u.quotes;
    const lxb_css_syntax_token_string_t *str;

    type = lxb_css_property_state_css_wide(token);
    if (type == LXB_CSS_VALUE__UNDEF && token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                     lxb_css_syntax_token_ident(token)->length);
        if (type != LXB_CSS_VALUE_AUTO && type != LXB_CSS_VALUE_NONE) {
            return lxb_css_parser_failed(parser);
        }
    }
    if (type != LXB_CSS_VALUE__UNDEF) {
        q->type = type;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    q->type = LXB_CSS_VALUE__LIST;
    q->marks = NULL;
    q->length = 0;

    while (token->type == LXB_CSS_SYNTAX_TOKEN_STRING) {
        if (q->length == cap) {
            cap = cap ? cap * 2 : 4;
            grown = q->marks == NULL
                    ? lexbor_mraw_alloc(parser->memory->mraw, cap * sizeof(*q->marks))
                    : lexbor_mraw_realloc(parser->memory->mraw, q->marks, cap * sizeof(*q->marks));
            if (grown == NULL) {
                return lxb_css_parser_memory_fail(parser);
            }

            q->marks = grown;
        }

        str = lxb_css_syntax_token_string(token);
        memset(&q->marks[q->length], 0, sizeof(*q->marks));
        if (!lxb_css_property_state_content_str(parser, &q->marks[q->length], str->data, str->length)) {
            return lxb_css_parser_memory_fail(parser);
        }
        q->length++;

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN__END || q->length == 0 || q->length % 2 != 0) {
        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

/* CSS Gaps 1 §2.1 "Row and Column Gutters: the row-gap and column-gap properties": one gap, `normal |
   <length-percentage [0,∞]>`, consumed into `gap`. §2.1 also admits <line-width>, which Chrome 155 refuses in
   all four names, so this does too. A negative literal is refused; a math function's range is checked on its
   result (css-values-4 §10.12), as for padding. */
static bool
lxb_css_property_state_gap_value(lxb_css_parser_t *parser,
                                 const lxb_css_syntax_token_t *token,
                                 lxb_css_value_length_percentage_t *gap)
{
    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        if (lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                  lxb_css_syntax_token_ident(token)->length) != LXB_CSS_VALUE_NORMAL)
        {
            return false;
        }

        gap->type = LXB_CSS_VALUE_NORMAL;
        lxb_css_syntax_parser_consume(parser);

        return true;
    }

    return lxb_css_property_state_length_percentage(parser, token, gap)
           && !lxb_css_property_state_negative(gap);
}

/* A gap longhand's value: a CSS-wide keyword alone (css-cascade-5 §7.3 "Explicit Defaulting") or one gap. */
static bool
lxb_css_property_state_gap_longhand(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token,
                                    lxb_css_value_length_percentage_t *gap)
{
    lxb_css_value_type_t type = lxb_css_property_state_css_wide(token);

    if (type != LXB_CSS_VALUE__UNDEF) {
        gap->type = type;
        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    return lxb_css_property_state_gap_value(parser, token, gap) ? lxb_css_parser_success(parser)
                                                                : lxb_css_parser_failed(parser);
}

bool
lxb_css_property_state_row_gap(lxb_css_parser_t *parser,
                               const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_gap_longhand(parser, token, declar->u.row_gap);
}

bool
lxb_css_property_state_column_gap(lxb_css_parser_t *parser,
                                  const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_gap_longhand(parser, token, declar->u.column_gap);
}

/* One component of css-multicol-2 §4's `columns`, consumed into `width` or `count`: `<length [0,∞]> | auto` or
   `<integer [1,∞]> | auto`, either one NULL where the grammar does not take it. Answers which was set, `*is_auto`
   for the keyword, which sets neither. */
typedef enum { LXB_CSS_COLUMNS_PART_NONE = 0, LXB_CSS_COLUMNS_PART_AUTO, LXB_CSS_COLUMNS_PART_WIDTH, LXB_CSS_COLUMNS_PART_COUNT }
lxb_css_columns_part_t;

static lxb_css_columns_part_t
lxb_css_property_state_columns_part(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                                    lxb_css_value_length_type_t *width, lxb_css_value_integer_type_t *count)
{
    lxb_css_math_node_t *root;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
        if (lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                  lxb_css_syntax_token_ident(token)->length) != LXB_CSS_VALUE_AUTO)
        {
            return LXB_CSS_COLUMNS_PART_NONE;
        }
        lxb_css_syntax_parser_consume(parser);
        return LXB_CSS_COLUMNS_PART_AUTO;
    }

    if (token->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION) {
        if (lxb_css_math_function_by_name(lxb_css_syntax_token_function(token)->data,
                                          lxb_css_syntax_token_function(token)->length)
            == LXB_CSS_MATH_FUNCTION__UNDEF)
        {
            return LXB_CSS_COLUMNS_PART_NONE;
        }
        root = lxb_css_math_parse(parser, token, LXB_CSS_MATH_PRODUCTION_LENGTH);
        if (root == NULL || lxb_css_math_type_is_failure(&root->type)) {
            return LXB_CSS_COLUMNS_PART_NONE;
        }
        if (width != NULL && lxb_css_math_type_matches(&root->type, LXB_CSS_MATH_PRODUCTION_LENGTH)) {
            width->type = LXB_CSS_VALUE__MATH;
            width->math = root;
            return LXB_CSS_COLUMNS_PART_WIDTH;
        }
        if (count != NULL && lxb_css_math_type_matches(&root->type, LXB_CSS_MATH_PRODUCTION_INTEGER)) {
            count->type = LXB_CSS_VALUE__MATH;
            count->math = root;
            return LXB_CSS_COLUMNS_PART_COUNT;
        }
        return LXB_CSS_COLUMNS_PART_NONE;
    }

    /* `0` is a <length> and no <integer [1,∞]>. */
    if (width != NULL && lxb_css_property_state_length(parser, token, &width->length)) {
        width->type = LXB_CSS_VALUE__LENGTH;
        return width->length.num < 0 ? LXB_CSS_COLUMNS_PART_NONE : LXB_CSS_COLUMNS_PART_WIDTH;
    }

    if (count != NULL && lxb_css_property_state_integer(parser, token, &count->integer)) {
        count->type = LXB_CSS_VALUE__INTEGER;
        return count->integer.num < 1 ? LXB_CSS_COLUMNS_PART_NONE : LXB_CSS_COLUMNS_PART_COUNT;
    }

    return LXB_CSS_COLUMNS_PART_NONE;
}

/* A longhand's value: a CSS-wide keyword or one component. */
static bool
lxb_css_property_state_columns_longhand(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                                        lxb_css_value_length_type_t *width, lxb_css_value_integer_type_t *count,
                                        lxb_css_value_type_t *type)
{
    lxb_css_value_type_t wide = lxb_css_property_state_css_wide(token);

    if (wide != LXB_CSS_VALUE__UNDEF) {
        *type = wide;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    switch (lxb_css_property_state_columns_part(parser, token, width, count)) {
        case LXB_CSS_COLUMNS_PART_NONE:
            return lxb_css_parser_failed(parser);
        case LXB_CSS_COLUMNS_PART_AUTO:
            *type = LXB_CSS_VALUE_AUTO;
            return lxb_css_parser_success(parser);
        default:
            return lxb_css_parser_success(parser);
    }
}

bool
lxb_css_property_state_column_width(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_columns_longhand(parser, token, declar->u.column_width, NULL,
                                                   &declar->u.column_width->type);
}

bool
lxb_css_property_state_column_count(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_columns_longhand(parser, token, NULL, declar->u.column_count,
                                                   &declar->u.column_count->type);
}

bool
lxb_css_property_state_column_height(lxb_css_parser_t *parser,
                                     const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_columns_longhand(parser, token, declar->u.column_height, NULL,
                                                   &declar->u.column_height->type);
}

/* css-multicol-2 §4.5 "The column-width, column-count, and column-height Shorthand: The columns Property":
   `[ <'column-width'> || <'column-count'> ] [ / <'column-height'> ]?`. */
bool
lxb_css_property_state_columns(lxb_css_parser_t *parser,
                               const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_columns_t *columns = declar->u.columns;
    lxb_css_value_type_t wide = lxb_css_property_state_css_wide(token);
    unsigned parts = 0;

    if (wide != LXB_CSS_VALUE__UNDEF) {
        columns->width.type = wide;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    columns->width.type = columns->count.type = columns->height.type = LXB_CSS_VALUE_AUTO;
    while (token->type != LXB_CSS_SYNTAX_TOKEN__END && token->type != LXB_CSS_SYNTAX_TOKEN_DELIM) {
        if (parts++ == 2
            || lxb_css_property_state_columns_part(parser, token,
                                                   columns->width.type == LXB_CSS_VALUE_AUTO ? &columns->width : NULL,
                                                   columns->count.type == LXB_CSS_VALUE_AUTO ? &columns->count : NULL)
               == LXB_CSS_COLUMNS_PART_NONE)
        {
            return lxb_css_parser_failed(parser);
        }
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }

    if (parts == 0) {
        return lxb_css_parser_failed(parser);
    }

    if (token->type == LXB_CSS_SYNTAX_TOKEN_DELIM) {
        if (lxb_css_syntax_token_delim(token)->character != '/') {
            return lxb_css_parser_failed(parser);
        }
        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
        if (lxb_css_property_state_columns_part(parser, token, &columns->height, NULL) == LXB_CSS_COLUMNS_PART_NONE) {
            return lxb_css_parser_failed(parser);
        }
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }

    return token->type == LXB_CSS_SYNTAX_TOKEN__END ? lxb_css_parser_success(parser)
                                                    : lxb_css_parser_failed(parser);
}

/* css-text-4 §8.1 "Word Spacing: the word-spacing property" and §8.2 "Tracking: the letter-spacing property":
   `normal | <length-percentage>`, negative values included. */
static bool
lxb_css_property_state_spacing(lxb_css_parser_t *parser,
                               const lxb_css_syntax_token_t *token,
                               lxb_css_value_length_percentage_t *spacing)
{
    lxb_css_value_type_t type = lxb_css_property_state_css_wide(token);

    if (type == LXB_CSS_VALUE__UNDEF && token->type == LXB_CSS_SYNTAX_TOKEN_IDENT
        && lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length) == LXB_CSS_VALUE_NORMAL)
    {
        type = LXB_CSS_VALUE_NORMAL;
    }

    if (type != LXB_CSS_VALUE__UNDEF) {
        spacing->type = type;
        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    return lxb_css_property_state_length_percentage(parser, token, spacing) ? lxb_css_parser_success(parser)
                                                                            : lxb_css_parser_failed(parser);
}

bool
lxb_css_property_state_word_spacing(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_spacing(parser, token, declar->u.word_spacing);
}

bool
lxb_css_property_state_letter_spacing(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_spacing(parser, token, declar->u.letter_spacing);
}

/* css-text-decor-4 §2.4's text-decoration-thickness and §2.8's text-underline-offset. */
static bool
lxb_css_property_state_text_line_length_only(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                                             bool from_font, lxb_css_value_length_percentage_t *length)
{
    lxb_css_value_type_t wide = lxb_css_property_state_css_wide(token);

    if (wide != LXB_CSS_VALUE__UNDEF) {
        length->type = wide;
        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    return lxb_css_property_state_text_line_length(parser, token, from_font, length) ? lxb_css_parser_success(parser)
                                                                                      : lxb_css_parser_failed(parser);
}

bool
lxb_css_property_state_text_decoration_thickness(lxb_css_parser_t *parser,
                                                 const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_text_line_length_only(parser, token, true, declar->u.text_decoration_thickness);
}

bool
lxb_css_property_state_text_underline_offset(lxb_css_parser_t *parser,
                                             const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_text_line_length_only(parser, token, false, declar->u.text_underline_offset);
}

/* CSS Gaps 1 §2.2 "Gap Shorthand: the gap property": `<'row-gap'> <'column-gap'>?`. A CSS-wide keyword is the
   whole value (Chrome 155 refuses `gap: inherit 1px`) and is held in the row gap alone, as an omitted column gap
   is, so the declaration serializes as the keyword and parses back. */
bool
lxb_css_property_state_gap(lxb_css_parser_t *parser,
                           const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_gap_t *gap = declar->u.gap;
    lxb_css_value_type_t type = lxb_css_property_state_css_wide(token);

    if (type != LXB_CSS_VALUE__UNDEF) {
        gap->row.type = type;
        gap->column.type = LXB_CSS_VALUE__UNDEF;
        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    if (!lxb_css_property_state_gap_value(parser, token, &gap->row)) {
        return lxb_css_parser_failed(parser);
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    if (token->type == LXB_CSS_SYNTAX_TOKEN__END) {
        gap->column.type = LXB_CSS_VALUE__UNDEF;

        return lxb_css_parser_success(parser);
    }

    if (!lxb_css_property_state_gap_value(parser, token, &gap->column)) {
        return lxb_css_parser_failed(parser);
    }

    token = lxb_css_syntax_parser_token_wo_ws(parser);
    lxb_css_property_state_check_token(parser, token);

    return token->type == LXB_CSS_SYNTAX_TOKEN__END ? lxb_css_parser_success(parser)
                                                    : lxb_css_parser_failed(parser);
}

/* css-fonts-4 §2.8.5 "Controlling synthetic faces: the font-synthesis shorthand": `none | [ weight || style ||
   small-caps ]`, as Chrome 155 implements it (no `position`, no `oblique-only`). A named longhand is `auto` and
   an omitted one `none`; a CSS-wide keyword is the whole value. */
bool
lxb_css_property_state_font_synthesis(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_font_synthesis_t *fs = declar->u.font_synthesis;
    lxb_css_value_type_t type = lxb_css_property_state_css_wide(token);
    lxb_css_value_type_t *slot;

    if (type != LXB_CSS_VALUE__UNDEF) {
        fs->weight = fs->style = fs->small_caps = type;
        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    fs->weight = fs->style = fs->small_caps = LXB_CSS_VALUE_NONE;

    if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return lxb_css_parser_failed(parser);
    }

    if (lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                              lxb_css_syntax_token_ident(token)->length) == LXB_CSS_VALUE_NONE)
    {
        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        return token->type == LXB_CSS_SYNTAX_TOKEN__END ? lxb_css_parser_success(parser)
                                                        : lxb_css_parser_failed(parser);
    }

    while (token->type != LXB_CSS_SYNTAX_TOKEN__END) {
        if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
            return lxb_css_parser_failed(parser);
        }

        switch (lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                      lxb_css_syntax_token_ident(token)->length))
        {
            case LXB_CSS_VALUE_WEIGHT:
                slot = &fs->weight;
                break;

            case LXB_CSS_VALUE_STYLE:
                slot = &fs->style;
                break;

            case LXB_CSS_VALUE_SMALL_CAPS:
                slot = &fs->small_caps;
                break;

            default:
                return lxb_css_parser_failed(parser);
        }

        /* `||` admits each term once. */
        if (*slot == LXB_CSS_VALUE_AUTO) {
            return lxb_css_parser_failed(parser);
        }

        *slot = LXB_CSS_VALUE_AUTO;
        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }

    return lxb_css_parser_success(parser);
}

/* Is `type` a css-values-4 §8.3 keyword of the horizontal (`horizontal`) or vertical axis? `center` is both. */
static bool
lxb_css_property_state_position_axis_kw(lxb_css_value_type_t type, bool horizontal)
{
    switch (type) {
        case LXB_CSS_VALUE_CENTER:
            return true;

        case LXB_CSS_VALUE_LEFT:
        case LXB_CSS_VALUE_RIGHT:
            return horizontal;

        case LXB_CSS_VALUE_TOP:
        case LXB_CSS_VALUE_BOTTOM:
            return !horizontal;

        default:
            return false;
    }
}

/* One axis group of §8.3's fourth arm and css-backgrounds-3 §2.6's three-value arm over the `k` components at
   `c`: `k` 1 is `center` or a keyword of the axis (§2.6's `<length-percentage>?` omitted), `k` 2 is an edge
   keyword of the axis and its offset. */
static bool
lxb_css_property_state_position_group(const lxb_css_value_position_axis_t *c, unsigned k, bool horizontal,
                                      lxb_css_value_position_axis_t *axis)
{
    if (k == 1) {
        if (!lxb_css_property_state_position_axis_kw(c[0].keyword, horizontal)) {
            return false;
        }

        *axis = c[0];

        return true;
    }

    DCHECK(k == 2, "a <position> axis group was asked for more than an edge and its offset");

    if (c[0].keyword == LXB_CSS_VALUE_CENTER
        || !lxb_css_property_state_position_axis_kw(c[0].keyword, horizontal)
        || c[1].keyword != LXB_CSS_VALUE__UNDEF)
    {
        return false;
    }

    axis->keyword = c[0].keyword;
    axis->offset = c[1].offset;

    return true;
}

/* The `&&` of two axis groups of `a` and `b` components, in either order. */
static bool
lxb_css_property_state_position_pair(const lxb_css_value_position_axis_t *c, unsigned a, unsigned b,
                                     lxb_css_value_position_t *pos)
{
    return (lxb_css_property_state_position_group(c, a, true, &pos->horizontal)
            && lxb_css_property_state_position_group(c + a, b, false, &pos->vertical))
           || (lxb_css_property_state_position_group(c, a, false, &pos->vertical)
               && lxb_css_property_state_position_group(c + a, b, true, &pos->horizontal));
}

/* §8.3's run of `n` components into `pos`: the one-component arm with §8.3.2's implied `center`, the positional
   two-component arm, the two-keyword `&&` arm, §2.6's three-component arm where `three_value`, and the
   four-component arm. */
static bool
lxb_css_property_state_position_classify(const lxb_css_value_position_axis_t *c, unsigned n, bool three_value,
                                         lxb_css_value_position_t *pos)
{
    static const lxb_css_value_position_axis_t center = {.keyword = LXB_CSS_VALUE_CENTER,
                                                         .offset = {.type = LXB_CSS_VALUE__UNDEF}};

    switch (n) {
        case 1:
            /* A lone `<length-percentage>` is horizontal, as the arm lists it first. */
            if (lxb_css_property_state_position_axis_kw(c[0].keyword, false)
                && c[0].keyword != LXB_CSS_VALUE_CENTER)
            {
                pos->horizontal = center;
                pos->vertical = c[0];
            }
            else {
                pos->horizontal = c[0];
                pos->vertical = center;
            }

            return true;

        case 2:
            if ((c[0].keyword == LXB_CSS_VALUE__UNDEF
                 || lxb_css_property_state_position_axis_kw(c[0].keyword, true))
                && (c[1].keyword == LXB_CSS_VALUE__UNDEF
                    || lxb_css_property_state_position_axis_kw(c[1].keyword, false)))
            {
                pos->horizontal = c[0];
                pos->vertical = c[1];

                return true;
            }

            return lxb_css_property_state_position_pair(c, 1, 1, pos);

        case 3:
            /* css-values-4 §8.3's Note refuses the three-value form outside background-position, which is the
               one grammar that asks for it. */
            return three_value
                   && (lxb_css_property_state_position_pair(c, 2, 1, pos)
                       || lxb_css_property_state_position_pair(c, 1, 2, pos));

        case 4:
            return lxb_css_property_state_position_pair(c, 2, 2, pos);

        default:
            return false;
    }
}

bool
lxb_css_property_state_position_value(lxb_css_parser_t *parser,
                                      const lxb_css_syntax_token_t *token,
                                      lxb_css_value_position_t *pos, bool three_value)
{
    unsigned n;
    lxb_css_value_type_t type;
    lxb_css_value_position_axis_t c[4];

    /* §8.3.1 "Parsing <position>": the parse "consumes as many components as possible". Every component is one
       of §8.3's five keywords or a `<length-percentage>`, so the run ends at the first token that is neither,
       and at four, the longest arm. */
    for (n = 0; n < 4; n++) {
        if (n > 0) {
            token = lxb_css_syntax_parser_token_wo_ws(parser);
            if (token == NULL) {
                return false;
            }
        }

        if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
            type = lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                         lxb_css_syntax_token_ident(token)->length);
            if (!lxb_css_property_state_position_axis_kw(type, true)
                && !lxb_css_property_state_position_axis_kw(type, false))
            {
                break;
            }

            c[n].keyword = type;
            c[n].offset.type = LXB_CSS_VALUE__UNDEF;
            lxb_css_syntax_parser_consume(parser);

            continue;
        }

        c[n].keyword = LXB_CSS_VALUE__UNDEF;

        if (!lxb_css_property_state_length_percentage(parser, token, &c[n].offset)) {
            /* A math function that is not a `<length-percentage>` has failed the declaration already. */
            if (token->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION
                && lxb_css_math_function_by_name(lxb_css_syntax_token_function(token)->data,
                                                 lxb_css_syntax_token_function(token)->length)
                   != LXB_CSS_MATH_FUNCTION__UNDEF)
            {
                return false;
            }

            break;
        }
    }

    return n > 0 && lxb_css_property_state_position_classify(c, n, three_value, pos);
}

/* css-transforms-2 §9 "The perspective-origin Property": `<position>`. */
bool
lxb_css_property_state_perspective_origin(lxb_css_parser_t *parser,
                                          const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_perspective_origin_t *po = declar->u.perspective_origin;
    lxb_css_value_type_t type = lxb_css_property_state_css_wide(token);

    if (type != LXB_CSS_VALUE__UNDEF) {
        po->type = type;
        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    po->type = LXB_CSS_VALUE__POSITION;

    return lxb_css_property_state_position_value(parser, token, &po->position, false)
           ? lxb_css_parser_success(parser) : lxb_css_parser_failed(parser);
}

/* css-backgrounds-3 §2.6 "Positioning Images: the background-position property": `<bg-position>#`, each item
   css-values-4 §8.3's `<position>` or §2.6's three-value form. */
bool
lxb_css_property_state_background_position(lxb_css_parser_t *parser,
                                           const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_background_position_t *bp = declar->u.background_position;
    lxb_css_value_type_t type = lxb_css_property_state_css_wide(token);
    lxb_css_value_position_t *items;

    if (type != LXB_CSS_VALUE__UNDEF) {
        bp->type = type;
        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    bp->type = LXB_CSS_VALUE__LIST;

    for (;;) {
        /* lexbor_mraw_realloc reads the block's header, so the first item is an alloc. */
        items = bp->items == NULL
                ? lexbor_mraw_alloc(parser->memory->mraw, sizeof(lxb_css_value_position_t))
                : lexbor_mraw_realloc(parser->memory->mraw, bp->items,
                                      (bp->length + 1) * sizeof(lxb_css_value_position_t));
        if (items == NULL) {
            return lxb_css_parser_memory_fail(parser);
        }

        bp->items = items;

        if (!lxb_css_property_state_position_value(parser, token, &bp->items[bp->length], true)) {
            return lxb_css_parser_failed(parser);
        }

        bp->length++;

        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);

        if (token->type != LXB_CSS_SYNTAX_TOKEN_COMMA) {
            return lxb_css_parser_success(parser);
        }

        lxb_css_syntax_parser_consume(parser);

        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }
}

/* The group of css-fonts-4 §6.4's, §6.7's and §6.10's `||` lists a keyword is of, each group giving one keyword; -1 for
   a keyword of none. */
static int
lxb_css_property_state_ligatures_group(lxb_css_value_type_t value)
{
    switch (value) {
        case LXB_CSS_VALUE_COMMON_LIGATURES:
        case LXB_CSS_VALUE_NO_COMMON_LIGATURES:
            return 0;
        case LXB_CSS_VALUE_DISCRETIONARY_LIGATURES:
        case LXB_CSS_VALUE_NO_DISCRETIONARY_LIGATURES:
            return 1;
        case LXB_CSS_VALUE_HISTORICAL_LIGATURES:
        case LXB_CSS_VALUE_NO_HISTORICAL_LIGATURES:
            return 2;
        case LXB_CSS_VALUE_CONTEXTUAL:
        case LXB_CSS_VALUE_NO_CONTEXTUAL:
            return 3;
        default:
            return -1;
    }
}

static int
lxb_css_property_state_numeric_group(lxb_css_value_type_t value)
{
    switch (value) {
        case LXB_CSS_VALUE_LINING_NUMS:
        case LXB_CSS_VALUE_OLDSTYLE_NUMS:
            return 0;
        case LXB_CSS_VALUE_PROPORTIONAL_NUMS:
        case LXB_CSS_VALUE_TABULAR_NUMS:
            return 1;
        case LXB_CSS_VALUE_DIAGONAL_FRACTIONS:
        case LXB_CSS_VALUE_STACKED_FRACTIONS:
            return 2;
        case LXB_CSS_VALUE_ORDINAL:
            return 3;
        case LXB_CSS_VALUE_SLASHED_ZERO:
            return 4;
        default:
            return -1;
    }
}

static int
lxb_css_property_state_east_asian_group(lxb_css_value_type_t value)
{
    switch (value) {
        case LXB_CSS_VALUE_JIS78:
        case LXB_CSS_VALUE_JIS83:
        case LXB_CSS_VALUE_JIS90:
        case LXB_CSS_VALUE_JIS04:
        case LXB_CSS_VALUE_SIMPLIFIED:
        case LXB_CSS_VALUE_TRADITIONAL:
            return 0;
        case LXB_CSS_VALUE_FULL_WIDTH:
        case LXB_CSS_VALUE_PROPORTIONAL_WIDTH:
            return 1;
        case LXB_CSS_VALUE_RUBY:
            return 2;
        default:
            return -1;
    }
}

typedef int
(*lxb_css_property_state_group_f)(lxb_css_value_type_t value);

/* `value` added to the list: true, or false for a keyword of none of its groups or of one it already has. The list
   keeps the written order, but font-variant-east-asian's its groups', as Chrome 159 writes it back. */
static bool
lxb_css_property_state_terms_add(lxb_css_property__terms_t *t, lxb_css_property_state_group_f group,
                                 lxb_css_value_type_t value)
{
    int g = group(value);
    size_t n;

    if (g < 0) {
        return false;
    }

    for (n = 0; t->type == LXB_CSS_VALUE__LIST && t->terms[n] != LXB_CSS_VALUE__UNDEF; n++) {
        if (group(t->terms[n]) == g) {
            return false;
        }
    }

    DCHECK(n < LXB_CSS_FONT_VARIANT_TERMS, "a font-variant list has more groups than its value holds");

    if (t->type != LXB_CSS_VALUE__LIST) {
        t->type = LXB_CSS_VALUE__LIST;
    }

    for (; group == lxb_css_property_state_east_asian_group && n > 0 && group(t->terms[n - 1]) > g; n--) {
        t->terms[n] = t->terms[n - 1];
    }

    t->terms[n] = value;

    return true;
}

static lxb_css_value_type_t
lxb_css_property_state_ident_value(const lxb_css_syntax_token_t *token)
{
    return token->type == LXB_CSS_SYNTAX_TOKEN_IDENT
           ? lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data, lxb_css_syntax_token_ident(token)->length)
           : LXB_CSS_VALUE__UNDEF;
}

/* `normal`, `none` where the property has it, or one keyword of each group in any order. */
static bool
lxb_css_property_state_terms(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                             lxb_css_property__terms_t *t, lxb_css_property_state_group_f group, bool none)
{
    lxb_css_value_type_t type = lxb_css_property_state_css_wide(token);

    if (type == LXB_CSS_VALUE__UNDEF) {
        type = lxb_css_property_state_ident_value(token);
        if (type != LXB_CSS_VALUE_NORMAL && (!none || type != LXB_CSS_VALUE_NONE)) {
            type = LXB_CSS_VALUE__UNDEF;
        }
    }

    if (type != LXB_CSS_VALUE__UNDEF) {
        t->type = type;
        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    do {
        if (!lxb_css_property_state_terms_add(t, group, lxb_css_property_state_ident_value(token))) {
            return lxb_css_parser_failed(parser);
        }

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }
    while (token->type != LXB_CSS_SYNTAX_TOKEN__END);

    return lxb_css_parser_success(parser);
}

/* css-fonts-4 §6.4 "Ligatures: the font-variant-ligatures property". */
bool
lxb_css_property_state_font_variant_ligatures(lxb_css_parser_t *parser,
                                              const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_terms(parser, token, declar->u.font_variant_ligatures,
                                        lxb_css_property_state_ligatures_group, true);
}

/* css-fonts-4 §6.7 "Numerical formatting: the font-variant-numeric property". */
bool
lxb_css_property_state_font_variant_numeric(lxb_css_parser_t *parser,
                                            const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_terms(parser, token, declar->u.font_variant_numeric,
                                        lxb_css_property_state_numeric_group, false);
}

/* css-fonts-4 §6.10 "East Asian text rendering: the font-variant-east-asian property". */
bool
lxb_css_property_state_font_variant_east_asian(lxb_css_parser_t *parser,
                                               const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state_terms(parser, token, declar->u.font_variant_east_asian,
                                        lxb_css_property_state_east_asian_group, false);
}

/* css-fonts-4 §6.8's next component: `historical-forms`, or a function of <font-feature-value-name>s, each a
   <custom-ident>; styleset() and character-variant() take a list. Consumed through its last token; false for another
   token, a repeated function or an argument that is no name. */
static bool
lxb_css_property_state_alternates_add(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                                      lxb_css_property_font_variant_alternates_t *a)
{
    size_t i;
    void *grown;
    lexbor_str_t name;
    lxb_css_value_type_t value;
    lxb_css_property_font_variant_alternate_t *f = NULL;

    if (lxb_css_property_state_ident_value(token) == LXB_CSS_VALUE_HISTORICAL_FORMS) {
        a->type = LXB_CSS_VALUE__LIST;
        a->historical_forms = true;
        lxb_css_syntax_parser_consume(parser);
        return true;
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_FUNCTION) {
        return false;
    }

    name = lxb_css_property_state_token_str(lxb_css_syntax_token_function(token));
    value = lxb_css_value_by_name(name.data, name.length);
    for (i = 0; i < LXB_CSS_FONT_VARIANT_ALTERNATES; i++) {
        if (lxb_css_font_variant_alternates_functions[i] == value) {
            f = &a->functions[i];
        }
    }

    if (f == NULL || f->length != 0) {
        return false;
    }

    a->type = LXB_CSS_VALUE__LIST;

    do {
        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
        if (token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
            return false;
        }

        name = lxb_css_property_state_token_str(lxb_css_syntax_token_ident(token));
        if (lxb_css_property_state_custom_ident_excluded(&name)
            || (f->length != 0 && value != LXB_CSS_VALUE_STYLESET && value != LXB_CSS_VALUE_CHARACTER_VARIANT))
        {
            return false;
        }

        grown = f->names == NULL
                ? lexbor_mraw_alloc(parser->memory->mraw, sizeof(*f->names))
                : lexbor_mraw_realloc(parser->memory->mraw, f->names, (f->length + 1) * sizeof(*f->names));
        if (grown == NULL) {
            return lxb_css_parser_memory_fail(parser);
        }

        f->names = grown;
        memset(&f->names[f->length], 0, sizeof(*f->names));
        if (!lxb_css_property_state_content_str(parser, &f->names[f->length], name.data, name.length)) {
            return lxb_css_parser_memory_fail(parser);
        }
        f->length++;

        lxb_css_syntax_parser_consume(parser);
        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }
    while (token->type == LXB_CSS_SYNTAX_TOKEN_COMMA);

    if (token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
        return false;
    }

    lxb_css_syntax_parser_consume(parser);
    return true;
}

bool
lxb_css_property_state_font_variant_alternates(lxb_css_parser_t *parser,
                                               const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_font_variant_alternates_t *a = declar->u.font_variant_alternates;
    lxb_css_value_type_t type = lxb_css_property_state_css_wide(token);

    if (type == LXB_CSS_VALUE__UNDEF && lxb_css_property_state_ident_value(token) == LXB_CSS_VALUE_NORMAL) {
        type = LXB_CSS_VALUE_NORMAL;
    }

    if (type != LXB_CSS_VALUE__UNDEF) {
        a->type = type;
        lxb_css_syntax_parser_consume(parser);

        return lxb_css_parser_success(parser);
    }

    do {
        if (!lxb_css_property_state_alternates_add(parser, token, a)) {
            return lxb_css_parser_failed(parser);
        }

        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }
    while (token->type != LXB_CSS_SYNTAX_TOKEN__END);

    return lxb_css_parser_success(parser);
}

/* css-fonts-4 §6.11 "Overall shorthand for font rendering: the font-variant property": `normal`, `none` (which is
   `font-variant-ligatures: none` beside six `normal`s), or the longhands' components in any order, each longhand
   without one `normal`. */
bool
lxb_css_property_state_font_variant(lxb_css_parser_t *parser,
                                    const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property_font_variant_t *fv = declar->u.font_variant;
    lxb_css_value_type_t type = lxb_css_property_state_css_wide(token), value, *slot;
    bool wide = type != LXB_CSS_VALUE__UNDEF;

    if (!wide) {
        type = LXB_CSS_VALUE_NORMAL;
    }

    fv->ligatures.type = fv->alternates.type = fv->numeric.type = fv->east_asian.type = type;
    fv->caps = fv->position = fv->emoji = type;

    value = lxb_css_property_state_ident_value(token);
    if (wide || value == LXB_CSS_VALUE_NORMAL || value == LXB_CSS_VALUE_NONE) {
        if (value == LXB_CSS_VALUE_NONE) {
            fv->ligatures.type = LXB_CSS_VALUE_NONE;
        }

        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    do {
        value = lxb_css_property_state_ident_value(token);
        slot = NULL;

        switch (value) {
            case LXB_CSS_VALUE_SMALL_CAPS:
            case LXB_CSS_VALUE_ALL_SMALL_CAPS:
            case LXB_CSS_VALUE_PETITE_CAPS:
            case LXB_CSS_VALUE_ALL_PETITE_CAPS:
            case LXB_CSS_VALUE_UNICASE:
            case LXB_CSS_VALUE_TITLING_CAPS:
                slot = &fv->caps;
                break;

            case LXB_CSS_VALUE_SUB:
            case LXB_CSS_VALUE_SUPER:
                slot = &fv->position;
                break;

            case LXB_CSS_VALUE_TEXT:
            case LXB_CSS_VALUE_EMOJI:
            case LXB_CSS_VALUE_UNICODE:
                slot = &fv->emoji;
                break;

            default:
                break;
        }

        if (slot != NULL) {
            if (*slot != LXB_CSS_VALUE_NORMAL) {
                return lxb_css_parser_failed(parser);
            }

            *slot = value;
        }

        if (slot != NULL
            || lxb_css_property_state_terms_add(&fv->ligatures, lxb_css_property_state_ligatures_group, value)
            || lxb_css_property_state_terms_add(&fv->numeric, lxb_css_property_state_numeric_group, value)
            || lxb_css_property_state_terms_add(&fv->east_asian, lxb_css_property_state_east_asian_group, value))
        {
            lxb_css_syntax_parser_consume(parser);
        }
        else if (!lxb_css_property_state_alternates_add(parser, token, &fv->alternates)) {
            return lxb_css_parser_failed(parser);
        }

        token = lxb_css_syntax_parser_token_wo_ws(parser);
        lxb_css_property_state_check_token(parser, token);
    }
    while (token->type != LXB_CSS_SYNTAX_TOKEN__END);

    return lxb_css_parser_success(parser);
}

/* A number of either sign: `-webkit-box-flex`, whose value is flex-grow's but for the range. */
bool
lxb_css_property_state__webkit_box_flex(lxb_css_parser_t *parser,
                                        const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;
    lxb_css_property__webkit_box_flex_t *flex = declar->u._webkit_box_flex;
    lxb_css_value_type_t wide = lxb_css_property_state_css_wide(token);
    bool res;

    if (wide != LXB_CSS_VALUE__UNDEF) {
        flex->type = wide;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    if (lxb_css_property_state_value_math(parser, token, LXB_CSS_MATH_PRODUCTION_NUMBER, &flex->type, &flex->math,
                                          &res)) {
        return res;
    }

    if (!lxb_css_property_state_number(parser, token, &flex->number)) {
        return lxb_css_parser_failed(parser);
    }

    flex->type = LXB_CSS_VALUE__NUMBER;

    return lxb_css_parser_success(parser);
}

/* `<integer [1,∞]>`, column-count's component, or a CSS-wide keyword; an identifier `auto` is none of them. */
static bool
lxb_css_property_state__webkit_count(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                                     lxb_css_value_integer_type_t *count)
{
    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT
        && lxb_css_property_state_css_wide(token) == LXB_CSS_VALUE__UNDEF)
    {
        return lxb_css_parser_failed(parser);
    }

    return lxb_css_property_state_columns_longhand(parser, token, NULL, count, &count->type);
}

bool
lxb_css_property_state__webkit_box_ordinal_group(lxb_css_parser_t *parser,
                                                 const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    return lxb_css_property_state__webkit_count(parser, token, declar->u._webkit_box_ordinal_group);
}

bool
lxb_css_property_state__webkit_line_clamp(lxb_css_parser_t *parser,
                                          const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_rule_declaration_t *declar = ctx;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_IDENT
        && lxb_css_value_by_name(lxb_css_syntax_token_ident(token)->data,
                                 lxb_css_syntax_token_ident(token)->length) == LXB_CSS_VALUE_NONE)
    {
        declar->u._webkit_line_clamp->type = LXB_CSS_VALUE_NONE;
        lxb_css_syntax_parser_consume(parser);
        return lxb_css_parser_success(parser);
    }

    return lxb_css_property_state__webkit_count(parser, token, declar->u._webkit_line_clamp);
}
