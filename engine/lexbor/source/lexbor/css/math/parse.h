/*
 * css-values-4 §10.8 Syntax, read from lexbor's tokens into the calculation tree §10.10 Internal Representation
 * describes, each node typed by §10.9 Type Checking. Simplification (§10.10.1) is the reader's.
 */

#ifndef LXB_CSS_MATH_PARSE_H
#define LXB_CSS_MATH_PARSE_H

#ifdef __cplusplus
extern "C" {
#endif

#include "lexbor/css/base.h"
#include "lexbor/css/math/type.h"


/* §10.8: "UAs must support ... at least 32 levels of nesting (parentheses and/or functions)", and a calculation
   nested deeper "must be treated as if it were invalid". The levels supported, the outermost function one. */
#define LXB_CSS_MATH_NESTING_SUPPORTED 256

/* §10.7.1 Numeric Constants: e, pi, to the digits that section prints. */
#define LXB_CSS_MATH_E  2.7182818284590452354
#define LXB_CSS_MATH_PI 3.1415926535897932

/* §10.8's twenty-one functional notations, in that section's order. */
typedef enum {
    LXB_CSS_MATH_FUNCTION__UNDEF = 0,
    LXB_CSS_MATH_FUNCTION_CALC,
    LXB_CSS_MATH_FUNCTION_MIN,
    LXB_CSS_MATH_FUNCTION_MAX,
    LXB_CSS_MATH_FUNCTION_CLAMP,
    LXB_CSS_MATH_FUNCTION_ROUND,
    LXB_CSS_MATH_FUNCTION_MOD,
    LXB_CSS_MATH_FUNCTION_REM,
    LXB_CSS_MATH_FUNCTION_SIN,
    LXB_CSS_MATH_FUNCTION_COS,
    LXB_CSS_MATH_FUNCTION_TAN,
    LXB_CSS_MATH_FUNCTION_ASIN,
    LXB_CSS_MATH_FUNCTION_ACOS,
    LXB_CSS_MATH_FUNCTION_ATAN,
    LXB_CSS_MATH_FUNCTION_ATAN2,
    LXB_CSS_MATH_FUNCTION_POW,
    LXB_CSS_MATH_FUNCTION_SQRT,
    LXB_CSS_MATH_FUNCTION_HYPOT,
    LXB_CSS_MATH_FUNCTION_LOG,
    LXB_CSS_MATH_FUNCTION_EXP,
    LXB_CSS_MATH_FUNCTION_ABS,
    LXB_CSS_MATH_FUNCTION_SIGN,
    LXB_CSS_MATH_FUNCTION__LAST_ENTRY
}
lxb_css_math_function_t;

/* §10.8's <rounding-strategy>; nearest first, because §10.3 makes it the default. */
typedef enum {
    LXB_CSS_MATH_ROUNDING_NEAREST = 0,
    LXB_CSS_MATH_ROUNDING_UP,
    LXB_CSS_MATH_ROUNDING_DOWN,
    LXB_CSS_MATH_ROUNDING_TO_ZERO,
    LXB_CSS_MATH_ROUNDING_LINE_WIDTH,
    LXB_CSS_MATH_ROUNDING__LAST_ENTRY
}
lxb_css_math_rounding_t;

/* §10.10's node kinds. NUMBER also holds a <calc-keyword>, since §10.7 resolves each at parse time; NONE is
   clamp()'s `none` argument. CHANNEL is a css-color-5 §4.1 "Relative Color Syntax" keyword, a <number> known only with
   the origin colour: `channel` names which of the function's it is. */
typedef enum {
    LXB_CSS_MATH_NODE_NUMBER = 0,
    LXB_CSS_MATH_NODE_PERCENTAGE,
    LXB_CSS_MATH_NODE_DIMENSION,
    LXB_CSS_MATH_NODE_NONE,
    LXB_CSS_MATH_NODE_CHANNEL,
    LXB_CSS_MATH_NODE_SUM,
    LXB_CSS_MATH_NODE_PRODUCT,
    LXB_CSS_MATH_NODE_NEGATE,
    LXB_CSS_MATH_NODE_INVERT,
    LXB_CSS_MATH_NODE_FUNCTION
}
lxb_css_math_node_kind_t;

typedef struct lxb_css_math_node lxb_css_math_node_t;

/* One node of a calculation tree, as "parse a calculation" builds it: a Sum's children are Products, values or
   Negates of them, a Product's are values or Inverts of them, and a Sum or Product holds at least two children
   (a run of one is its item). calc() is its argument's tree; every other math function is a FUNCTION node over
   its arguments in order. `type` is §10.9's, failure included, in the calculation context the parse was given.
   Nodes and child arrays live in the parser's memory. */
struct lxb_css_math_node {
    lxb_css_math_node_kind_t kind;
    lxb_css_math_type_t      type;
    double                   number;    /* a leaf's value; a percentage's is its number of percent */
    const lxb_css_data_t     *unit;     /* DIMENSION: the unit's registry row, NULL where none names it */
    lxb_css_math_function_t  function;  /* FUNCTION */
    lxb_css_math_rounding_t  rounding;  /* FUNCTION round() */
    unsigned                 channel;   /* CHANNEL: its index in the channel table, and `name` its spelling */
    const char               *name;
    lxb_css_math_node_t      **child;
    size_t                   length;
};

/* A relative colour's channel keywords (css-color-5 §4.1), its three components' and `alpha`, static storage. */
#define LXB_CSS_MATH_CHANNELS 4
typedef const char *lxb_css_math_channels_t[LXB_CSS_MATH_CHANNELS];


/* The math function a FUNCTION token's name spells, ASCII case-insensitively; __UNDEF for any other name. */
LXB_API lxb_css_math_function_t
lxb_css_math_function_by_name(const lxb_char_t *name, size_t length);

/* The lowercase name of `function` and of `rounding`, for serialization. */
LXB_API const lxb_char_t *
lxb_css_math_function_name(lxb_css_math_function_t function, size_t *length);

LXB_API const lxb_char_t *
lxb_css_math_rounding_name(lxb_css_math_rounding_t rounding, size_t *length);

/* Whether the trees `a` and `b` are one calculation: the same node kinds, values, units, functions and
   rounding strategies in the same shape. Neither is simplified first, so `calc(1px)` and `calc(0.5px * 2)`
   differ. */
LXB_API bool
lxb_css_math_node_equal(const lxb_css_math_node_t *a, const lxb_css_math_node_t *b);

/* Parses the math function whose FUNCTION token `token` is the parser's current token, through its closing
   parenthesis, typing percentages in the calculation context `want` names (§10.9.1). NULL with the status OK
   is text §10.8's grammar refuses; the token stream is then mid-value and the caller fails its rule. */
LXB_API lxb_css_math_node_t *
lxb_css_math_parse(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                   lxb_css_math_production_t want);

/* The same inside a relative colour, where the keywords of `channels` are <number>s. */
LXB_API lxb_css_math_node_t *
lxb_css_math_parse_channels(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                            lxb_css_math_production_t want, const lxb_css_math_channels_t channels);

/* CSS Syntax 3 §5.4.8 Parse a component value over `data`, which must be one math function: `*out` is its
   tree, or NULL where the text is anything else. The parser must have memory set and not be running. */
LXB_API lxb_status_t
lxb_css_math_parse_value(lxb_css_parser_t *parser, const lxb_char_t *data, size_t length,
                         lxb_css_math_production_t want, lxb_css_math_node_t **out);


#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LXB_CSS_MATH_PARSE_H */
