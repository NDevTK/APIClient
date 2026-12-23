/*
 * css-values-4 §10.8 Syntax into §10.10 Internal Representation's calculation tree. See parse.h.
 */

#include <math.h>

#include "lexbor/css/math/parse.h"
#include "lexbor/css/parser.h"
#include "lexbor/css/state.h"
#include "lexbor/css/syntax/parser.h"
#include "lexbor/css/syntax/token.h"
#include "lexbor/core/str.h"

#include "check.h"


typedef struct {
    const char *name;
    size_t     length;
}
lxb_css_math_name_t;

static const lxb_css_math_name_t lxb_css_math_function_names[] = {
    {"", 0}, {"calc", 4}, {"min", 3}, {"max", 3}, {"clamp", 5}, {"round", 5},
    {"mod", 3}, {"rem", 3}, {"sin", 3}, {"cos", 3}, {"tan", 3}, {"asin", 4},
    {"acos", 4}, {"atan", 4}, {"atan2", 5}, {"pow", 3}, {"sqrt", 4},
    {"hypot", 5}, {"log", 3}, {"exp", 3}, {"abs", 3}, {"sign", 4}
};

static const lxb_css_math_name_t lxb_css_math_rounding_names[] = {
    {"nearest", 7}, {"up", 2}, {"down", 4}, {"to-zero", 7}, {"line-width", 10}
};

/* §10.8's argument lists, as the walk counts them. round()'s <rounding-strategy> precedes its list. */
typedef enum {
    LXB_CSS_MATH_ARGS_ONE = 0,
    LXB_CSS_MATH_ARGS_TWO,
    LXB_CSS_MATH_ARGS_ONE_OR_TWO,
    LXB_CSS_MATH_ARGS_LIST,
    LXB_CSS_MATH_ARGS_CLAMP
}
lxb_css_math_args_t;

/* Nodes being collected: a function's arguments, or a Sum's or a Product's children. The array is owned. */
typedef struct {
    lxb_css_math_node_t **item;
    size_t              length;
    size_t              size;
}
lxb_css_math_list_t;

/* One nesting level: a math function being read (`function` set), or a <calc-sum> inside parentheses
   (`paren`) or as an argument of the function frame below it. */
typedef struct {
    lxb_css_math_function_t function;
    lxb_css_math_rounding_t rounding;
    lxb_css_math_list_t     args;
    bool                    paren;
    bool                    minus;   /* the Product being read follows a `-` */
    bool                    divide;  /* the value being read follows a `/` */
    lxb_css_math_list_t     sum;
    lxb_css_math_list_t     product;
}
lxb_css_math_frame_t;

typedef struct {
    lxb_css_parser_t     *parser;
    lxb_css_math_base_t  percent;    /* §10.9.1's calculation context: what a percentage types as */
    const char           *const *channels;   /* a relative colour's keywords, or NULL */
    bool                 ws_before;  /* whitespace immediately precedes the current token */
    size_t               depth;
    lxb_css_math_frame_t *frame;
    size_t               length;
    size_t               size;
}
lxb_css_math_walk_t;

typedef enum {
    LXB_CSS_MATH_ARG_READ = 0,
    LXB_CSS_MATH_ARG_FILLED,
    LXB_CSS_MATH_ARG_DONE,
    LXB_CSS_MATH_ARG_REFUSED
}
lxb_css_math_arg_t;


static bool
lxb_css_math_name_is(const lxb_char_t *data, size_t length, const lxb_css_math_name_t *name)
{
    return length == name->length
           && lexbor_str_data_ncasecmp(data, (const lxb_char_t *) name->name, length);
}

lxb_css_math_function_t
lxb_css_math_function_by_name(const lxb_char_t *name, size_t length)
{
    DCHECK(name != NULL || length == 0,
           "a math function name was looked up through a NULL span with a non-zero length");

    for (size_t i = LXB_CSS_MATH_FUNCTION_CALC; i < LXB_CSS_MATH_FUNCTION__LAST_ENTRY; i++) {
        if (lxb_css_math_name_is(name, length, &lxb_css_math_function_names[i])) {
            return (lxb_css_math_function_t) i;
        }
    }

    return LXB_CSS_MATH_FUNCTION__UNDEF;
}

const lxb_char_t *
lxb_css_math_function_name(lxb_css_math_function_t function, size_t *length)
{
    DCHECKF(function > LXB_CSS_MATH_FUNCTION__UNDEF && function < LXB_CSS_MATH_FUNCTION__LAST_ENTRY,
            "math function %d has no name; the enum's members are §10.8's twenty-one", (int) function);

    *length = lxb_css_math_function_names[function].length;
    return (const lxb_char_t *) lxb_css_math_function_names[function].name;
}

const lxb_char_t *
lxb_css_math_rounding_name(lxb_css_math_rounding_t rounding, size_t *length)
{
    DCHECKF((unsigned) rounding < (unsigned) LXB_CSS_MATH_ROUNDING__LAST_ENTRY,
            "rounding strategy %d has no name; §10.8's <rounding-strategy> has five", (int) rounding);

    *length = lxb_css_math_rounding_names[rounding].length;
    return (const lxb_char_t *) lxb_css_math_rounding_names[rounding].name;
}

static lxb_css_math_args_t
lxb_css_math_args(lxb_css_math_function_t function)
{
    switch (function) {
        case LXB_CSS_MATH_FUNCTION_CALC:
        case LXB_CSS_MATH_FUNCTION_SIN:
        case LXB_CSS_MATH_FUNCTION_COS:
        case LXB_CSS_MATH_FUNCTION_TAN:
        case LXB_CSS_MATH_FUNCTION_ASIN:
        case LXB_CSS_MATH_FUNCTION_ACOS:
        case LXB_CSS_MATH_FUNCTION_ATAN:
        case LXB_CSS_MATH_FUNCTION_SQRT:
        case LXB_CSS_MATH_FUNCTION_EXP:
        case LXB_CSS_MATH_FUNCTION_ABS:
        case LXB_CSS_MATH_FUNCTION_SIGN:
            return LXB_CSS_MATH_ARGS_ONE;

        case LXB_CSS_MATH_FUNCTION_MOD:
        case LXB_CSS_MATH_FUNCTION_REM:
        case LXB_CSS_MATH_FUNCTION_ATAN2:
        case LXB_CSS_MATH_FUNCTION_POW:
            return LXB_CSS_MATH_ARGS_TWO;

        case LXB_CSS_MATH_FUNCTION_ROUND:
        case LXB_CSS_MATH_FUNCTION_LOG:
            return LXB_CSS_MATH_ARGS_ONE_OR_TWO;

        case LXB_CSS_MATH_FUNCTION_MIN:
        case LXB_CSS_MATH_FUNCTION_MAX:
        case LXB_CSS_MATH_FUNCTION_HYPOT:
            return LXB_CSS_MATH_ARGS_LIST;

        case LXB_CSS_MATH_FUNCTION_CLAMP:
            return LXB_CSS_MATH_ARGS_CLAMP;

        case LXB_CSS_MATH_FUNCTION__UNDEF:
        case LXB_CSS_MATH_FUNCTION__LAST_ENTRY:
            break;
    }

    DFAILF("math function %d has no argument list; the walk opens only a name §10.8 lists", (int) function);

    return LXB_CSS_MATH_ARGS_ONE;
}

static bool
lxb_css_math_list_push(lxb_css_math_walk_t *w, lxb_css_math_list_t *list, lxb_css_math_node_t *node)
{
    size_t size;
    lxb_css_math_node_t **grown;

    if (node == NULL) {
        return false;
    }

    if (list->length == list->size) {
        size = list->size != 0 ? 2 * list->size : 4;
        grown = lexbor_realloc(list->item, size * sizeof(*grown));

        if (grown == NULL) {
            w->parser->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
            return false;
        }

        list->item = grown;
        list->size = size;
    }

    list->item[list->length++] = node;

    return true;
}

static lxb_css_math_node_t *
lxb_css_math_node(lxb_css_math_walk_t *w, lxb_css_math_node_kind_t kind, lxb_css_math_type_t type)
{
    lxb_css_math_node_t *node;

    node = lexbor_mraw_calloc(w->parser->memory->mraw, sizeof(*node));
    if (node == NULL) {
        w->parser->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
        return NULL;
    }

    node->kind = kind;
    node->type = type;

    return node;
}

/* An operator node over `length` children, copied into the parser's memory. */
static lxb_css_math_node_t *
lxb_css_math_branch(lxb_css_math_walk_t *w, lxb_css_math_node_kind_t kind, lxb_css_math_type_t type,
                    lxb_css_math_node_t **child, size_t length)
{
    lxb_css_math_node_t *node;

    node = lxb_css_math_node(w, kind, type);
    if (node == NULL) {
        return NULL;
    }

    node->child = lexbor_mraw_alloc(w->parser->memory->mraw, length * sizeof(*node->child));
    if (node->child == NULL) {
        w->parser->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
        return NULL;
    }

    memcpy(node->child, child, length * sizeof(*node->child));
    node->length = length;

    return node;
}

/* §10.9 at a run of `+`/`-` (`product` false) or of `*`/`/`: the types of the operands, folded left to right
   (type.h states why the order matters). A Negate's type is its child's, an Invert's its child's inverted. */
static lxb_css_math_type_t
lxb_css_math_fold(const lxb_css_math_list_t *list, bool product)
{
    lxb_css_math_type_t type = list->item[0]->type;

    for (size_t i = 1; i < list->length; i++) {
        type = product ? lxb_css_math_type_multiplied(&type, &list->item[i]->type)
                       : lxb_css_math_type_added(&type, &list->item[i]->type);
    }

    return type;
}

/* A <calc-sum> or <calc-product> run of one item is that item (§10.10's "If values has only one item"). */
static lxb_css_math_node_t *
lxb_css_math_run(lxb_css_math_walk_t *w, lxb_css_math_node_kind_t kind, lxb_css_math_list_t *list)
{
    lxb_css_math_node_t *node;

    DCHECK(list->length != 0, "a <calc-sum> or <calc-product> closed with no operand; §10.8 gives neither "
                              "an empty arm and the walk closes one only after a value");

    if (list->length == 1) {
        node = list->item[0];
    }
    else {
        node = lxb_css_math_branch(w, kind, lxb_css_math_fold(list, kind == LXB_CSS_MATH_NODE_PRODUCT),
                                   list->item, list->length);
    }

    list->length = 0;

    return node;
}

/* §10.10's Negate or Invert over `child`. */
static lxb_css_math_node_t *
lxb_css_math_wrap(lxb_css_math_walk_t *w, lxb_css_math_node_kind_t kind, lxb_css_math_node_t *child)
{
    lxb_css_math_type_t type;

    if (child == NULL) {
        return NULL;
    }

    type = kind == LXB_CSS_MATH_NODE_INVERT ? lxb_css_math_type_invert(&child->type) : child->type;

    return lxb_css_math_branch(w, kind, type, &child, 1);
}

/* css-values-4 §10.9's types of the math functions. Each function's own constraint on its arguments, stated in
   its section, is answered as a failure type, which §10.9 makes invalid: "For each of the above, if the type is
   failure, the math function is invalid". */
static lxb_css_math_type_t
lxb_css_math_function_type(const lxb_css_math_frame_t *f)
{
    bool have = false;
    lxb_css_math_type_t type = lxb_css_math_type_number(), sum;
    lxb_css_math_node_t **arg = f->args.item;
    size_t n = f->args.length;

    switch (f->function) {
        /* "The type of its contained calculation." */
        case LXB_CSS_MATH_FUNCTION_ABS:
            return arg[0]->type;

        /* "The result of adding the types of its comma-separated calculations"; clamp()'s `none` is no
           calculation. */
        case LXB_CSS_MATH_FUNCTION_MIN:
        case LXB_CSS_MATH_FUNCTION_MAX:
        case LXB_CSS_MATH_FUNCTION_CLAMP:
        case LXB_CSS_MATH_FUNCTION_HYPOT:
        case LXB_CSS_MATH_FUNCTION_ROUND:
        case LXB_CSS_MATH_FUNCTION_MOD:
        case LXB_CSS_MATH_FUNCTION_REM:
            for (size_t i = 0; i < n; i++) {
                if (arg[i]->kind != LXB_CSS_MATH_NODE_NONE) {
                    type = have ? lxb_css_math_type_added(&type, &arg[i]->type) : arg[i]->type;
                    have = true;
                }
            }

            DCHECK(have, "a math function closed with no calculation among its arguments; only clamp()'s "
                         "first and third admit `none`");

            if (f->function != LXB_CSS_MATH_FUNCTION_ROUND) {
                return type;
            }

            /* §10.3: "If <rounding-strategy> is line-width, the type of A must match <length>. If the type of
               A matches <number>, then B may be omitted ... In all other cases, omitting B is invalid." */
            if (f->rounding == LXB_CSS_MATH_ROUNDING_LINE_WIDTH
                && !lxb_css_math_type_only(&arg[0]->type, LXB_CSS_MATH_BASE_LENGTH))
            {
                return lxb_css_math_type_failure();
            }

            if (n == 1 && f->rounding != LXB_CSS_MATH_ROUNDING_LINE_WIDTH
                && !lxb_css_math_type_no_entries(&arg[0]->type))
            {
                return lxb_css_math_type_failure();
            }

            return type;

        /* §10.4: sin/cos/tan "contain a single calculation which must resolve to either a <number> or an
           <angle>"; the result is a <number> made consistent with it. */
        case LXB_CSS_MATH_FUNCTION_SIN:
        case LXB_CSS_MATH_FUNCTION_COS:
        case LXB_CSS_MATH_FUNCTION_TAN:
            if (!lxb_css_math_type_only(&arg[0]->type, LXB_CSS_MATH_BASE_ANGLE)
                && !lxb_css_math_type_no_entries(&arg[0]->type))
            {
                return lxb_css_math_type_failure();
            }

            lxb_css_math_type_make_consistent(&type, &arg[0]->type);
            return type;

        /* §10.4: the arc functions' calculation "must resolve to a <number>", giving an <angle> "with the
           return type made consistent with the input calculation's type". */
        case LXB_CSS_MATH_FUNCTION_ASIN:
        case LXB_CSS_MATH_FUNCTION_ACOS:
        case LXB_CSS_MATH_FUNCTION_ATAN:
            if (!lxb_css_math_type_no_entries(&arg[0]->type)) {
                return lxb_css_math_type_failure();
            }

            type = lxb_css_math_type_of(LXB_CSS_MATH_BASE_ANGLE);
            lxb_css_math_type_make_consistent(&type, &arg[0]->type);
            return type;

        /* §10.4: atan2's A and B "must have a consistent type"; the result is an <angle> made consistent. */
        case LXB_CSS_MATH_FUNCTION_ATAN2:
            sum = lxb_css_math_type_added(&arg[0]->type, &arg[1]->type);
            type = lxb_css_math_type_of(LXB_CSS_MATH_BASE_ANGLE);
            lxb_css_math_type_make_consistent(&type, &sum);
            return type;

        /* §10.5: each calculation "must resolve to a <number>"; the result is a <number> made consistent. */
        case LXB_CSS_MATH_FUNCTION_POW:
        case LXB_CSS_MATH_FUNCTION_SQRT:
        case LXB_CSS_MATH_FUNCTION_LOG:
        case LXB_CSS_MATH_FUNCTION_EXP:
            for (size_t i = 0; i < n; i++) {
                if (!lxb_css_math_type_no_entries(&arg[i]->type)) {
                    return lxb_css_math_type_failure();
                }

                lxb_css_math_type_make_consistent(&type, &arg[i]->type);
            }

            return type;

        /* §10.6: sign()'s "return type is a <number>, made consistent with the input calculation's type". */
        case LXB_CSS_MATH_FUNCTION_SIGN:
            lxb_css_math_type_make_consistent(&type, &arg[0]->type);
            return type;

        case LXB_CSS_MATH_FUNCTION_CALC:
        case LXB_CSS_MATH_FUNCTION__UNDEF:
        case LXB_CSS_MATH_FUNCTION__LAST_ENTRY:
            break;
    }

    DFAILF("math function %d reached §10.9's function types; calc() is its argument and the walk opens no "
           "other name", (int) f->function);

    return lxb_css_math_type_failure();
}

static lxb_css_math_frame_t *
lxb_css_math_push(lxb_css_math_walk_t *w)
{
    size_t size;
    lxb_css_math_frame_t *frame;

    if (w->length == w->size) {
        size = w->size != 0 ? 2 * w->size : 8;
        frame = lexbor_realloc(w->frame, size * sizeof(*frame));

        if (frame == NULL) {
            w->parser->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
            return NULL;
        }

        w->frame = frame;
        w->size = size;
    }

    frame = &w->frame[w->length++];
    memset(frame, 0, sizeof(*frame));

    return frame;
}

static void
lxb_css_math_pop(lxb_css_math_walk_t *w)
{
    lxb_css_math_frame_t *frame;

    DCHECK(w->length != 0, "the math walk popped a nesting level it never pushed");

    frame = &w->frame[--w->length];

    lexbor_free(frame->args.item);
    lexbor_free(frame->sum.item);
    lexbor_free(frame->product.item);
}

/* Skips whitespace, recording it in `ws_before`, which §10.8's rule for `+` and `-` reads ("whitespace is
   required on both sides of the + and - operators"). The flag is carried because the <calc-product> step
   skips the whitespace before an operator the <calc-sum> step then judges. */
static const lxb_css_syntax_token_t *
lxb_css_math_ws(lxb_css_math_walk_t *w)
{
    const lxb_css_syntax_token_t *token;

    token = lxb_css_syntax_parser_token(w->parser);

    while (token != NULL && token->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE) {
        w->ws_before = true;
        lxb_css_syntax_parser_consume(w->parser);
        token = lxb_css_syntax_parser_token(w->parser);
    }

    return token;
}

/* Consumes the current token, `token`, which is not whitespace: lxb_css_math_ws is the one place whitespace
   is consumed, so the flag it sets is never lost. */
static void
lxb_css_math_take(lxb_css_math_walk_t *w, const lxb_css_syntax_token_t *token)
{
    DCHECK(token->type != LXB_CSS_SYNTAX_TOKEN_WHITESPACE,
           "the math walk consumed whitespace outside lxb_css_math_ws, which loses §10.8's record of it");

    lxb_css_syntax_parser_consume(w->parser);
    w->ws_before = false;
}

static bool
lxb_css_math_is_delim(const lxb_css_syntax_token_t *token, lxb_codepoint_t c)
{
    return token->type == LXB_CSS_SYNTAX_TOKEN_DELIM && lxb_css_syntax_token_delim_char(token) == c;
}

/* §10.8's <calc-value> leaves at `token`: a <number>, <percentage>, <dimension> or <calc-keyword>. NULL with
   the status OK is a token none of them is. */
static lxb_css_math_node_t *
lxb_css_math_leaf(lxb_css_math_walk_t *w, const lxb_css_syntax_token_t *token)
{
    double number;
    lxb_css_math_base_t base;
    lxb_css_math_type_t type;
    lxb_css_math_node_t *node;
    const lxb_css_data_t *unit;
    const lxb_css_syntax_token_string_t *str;

    static const struct {
        lxb_css_math_name_t name;
        double              number;
    }
    keywords[] = {
        {{"e", 1}, LXB_CSS_MATH_E}, {{"pi", 2}, LXB_CSS_MATH_PI}, {{"infinity", 8}, INFINITY},
        {{"-infinity", 9}, -INFINITY}, {{"nan", 3}, NAN}
    };

    switch (token->type) {
        /* §10.9: "<number> / <integer>: the type is «[ ]» (empty map)". */
        case LXB_CSS_SYNTAX_TOKEN_NUMBER:
            node = lxb_css_math_node(w, LXB_CSS_MATH_NODE_NUMBER, lxb_css_math_type_number());
            number = lxb_css_syntax_token_number(token)->num;
            break;

        /* §10.9's <percentage> rule in §10.9.1's context: the base type percentages resolve against there,
           hinted with it, or «[ "percent" → 1 ]» hinted "percent". */
        case LXB_CSS_SYNTAX_TOKEN_PERCENTAGE:
            type = lxb_css_math_type_of(w->percent);
            type.hint = (int) w->percent;
            node = lxb_css_math_node(w, LXB_CSS_MATH_NODE_PERCENTAGE, type);
            number = lxb_css_syntax_token_percentage(token)->num;
            break;

        /* A dimension's unit names its base type; one naming none is §10.9's "anything else". */
        case LXB_CSS_SYNTAX_TOKEN_DIMENSION:
            str = lxb_css_syntax_token_dimension_string(token);
            unit = lxb_css_math_type_base_by_unit(str->data, str->length, &base);
            type = unit != NULL ? lxb_css_math_type_of(base) : lxb_css_math_type_failure();
            node = lxb_css_math_node(w, LXB_CSS_MATH_NODE_DIMENSION, type);
            number = lxb_css_syntax_token_dimension(token)->num.num;

            if (node != NULL) {
                node->unit = unit;
            }

            break;

        /* §10.7: "e", "pi", "infinity", "-infinity" and "NaN" are <number>s that resolve at parse time,
           ASCII case-insensitively. */
        case LXB_CSS_SYNTAX_TOKEN_IDENT:
            str = lxb_css_syntax_token_ident(token);

            for (size_t i = 0; i < sizeof(keywords) / sizeof(keywords[0]); i++) {
                if (lxb_css_math_name_is(str->data, str->length, &keywords[i].name)) {
                    node = lxb_css_math_node(w, LXB_CSS_MATH_NODE_NUMBER, lxb_css_math_type_number());
                    number = keywords[i].number;
                    goto done;
                }
            }

            for (unsigned i = 0; w->channels != NULL && i < LXB_CSS_MATH_CHANNELS; i++) {
                lxb_css_math_name_t name = {w->channels[i], strlen(w->channels[i])};

                if (lxb_css_math_name_is(str->data, str->length, &name)) {
                    node = lxb_css_math_node(w, LXB_CSS_MATH_NODE_CHANNEL, lxb_css_math_type_number());
                    if (node != NULL) {
                        node->channel = i;
                        node->name = w->channels[i];
                    }
                    return node;
                }
            }

            return NULL;

        default:
            return NULL;
    }

done:

    if (node != NULL) {
        node->number = number;
    }

    return node;
}

/* What precedes argument `f->args.length`: clamp()'s `none`, which is the whole argument and its separator
   (FILLED, or DONE when it closed the list), or round()'s optional <rounding-strategy>. */
static lxb_css_math_arg_t
lxb_css_math_before_arg(lxb_css_math_walk_t *w, lxb_css_math_frame_t *f)
{
    size_t i = f->args.length;
    lxb_css_math_node_t *none;
    const lxb_css_syntax_token_string_t *str;
    const lxb_css_syntax_token_t *token;

    static const lxb_css_math_name_t none_name = {"none", 4};

    if (f->function != LXB_CSS_MATH_FUNCTION_CLAMP
        && !(f->function == LXB_CSS_MATH_FUNCTION_ROUND && i == 0))
    {
        return LXB_CSS_MATH_ARG_READ;
    }

    token = lxb_css_math_ws(w);
    if (token == NULL || token->type != LXB_CSS_SYNTAX_TOKEN_IDENT) {
        return token != NULL ? LXB_CSS_MATH_ARG_READ : LXB_CSS_MATH_ARG_REFUSED;
    }

    str = lxb_css_syntax_token_ident(token);

    if (f->function == LXB_CSS_MATH_FUNCTION_ROUND) {
        for (size_t r = 0; r < LXB_CSS_MATH_ROUNDING__LAST_ENTRY; r++) {
            if (lxb_css_math_name_is(str->data, str->length, &lxb_css_math_rounding_names[r])) {
                f->rounding = (lxb_css_math_rounding_t) r;
                lxb_css_math_take(w, token);

                token = lxb_css_math_ws(w);
                if (token == NULL || token->type != LXB_CSS_SYNTAX_TOKEN_COMMA) {
                    return LXB_CSS_MATH_ARG_REFUSED;
                }

                lxb_css_math_take(w, token);
                break;
            }
        }

        return LXB_CSS_MATH_ARG_READ;
    }

    if ((i != 0 && i != 2) || !lxb_css_math_name_is(str->data, str->length, &none_name)) {
        return LXB_CSS_MATH_ARG_READ;
    }

    lxb_css_math_take(w, token);

    none = lxb_css_math_node(w, LXB_CSS_MATH_NODE_NONE, lxb_css_math_type_number());
    if (!lxb_css_math_list_push(w, &f->args, none)) {
        return LXB_CSS_MATH_ARG_REFUSED;
    }

    token = lxb_css_math_ws(w);
    if (token == NULL || token->type != (i == 0 ? LXB_CSS_SYNTAX_TOKEN_COMMA
                                                : LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS))
    {
        return LXB_CSS_MATH_ARG_REFUSED;
    }

    lxb_css_math_take(w, token);

    return i == 0 ? LXB_CSS_MATH_ARG_FILLED : LXB_CSS_MATH_ARG_DONE;
}

/* After an argument whose separator was `)` when `last`: whether another follows (`*more`). False is a list
   §10.8's grammar for `f` refuses. */
static bool
lxb_css_math_next(const lxb_css_math_frame_t *f, bool last, bool *more)
{
    size_t n = f->args.length;

    switch (lxb_css_math_args(f->function)) {
        case LXB_CSS_MATH_ARGS_ONE:
            *more = false;
            return last;

        case LXB_CSS_MATH_ARGS_TWO:
            *more = n < 2;
            return last == (n == 2);

        case LXB_CSS_MATH_ARGS_ONE_OR_TWO:
            *more = n < 2 && !last;
            return n < 2 || last;

        case LXB_CSS_MATH_ARGS_LIST:
            *more = !last;
            return true;

        case LXB_CSS_MATH_ARGS_CLAMP:
            *more = n < 3;
            return last == (n == 3);
    }

    DFAIL("a math function's argument list is none of the five lxb_css_math_args assigns");

    return false;
}

/* The math function at `token` and its nesting (§10.1's parentheses and nested functions, bounded only by
   LXB_CSS_MATH_NESTING_SUPPORTED), walked on a heap stack of frames, so it costs no C stack. A refusal
   refuses the whole function: the grammar has no alternative to back up to. */
lxb_css_math_node_t *
lxb_css_math_parse(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                   lxb_css_math_production_t want)
{
    return lxb_css_math_parse_channels(parser, token, want, NULL);
}

lxb_css_math_node_t *
lxb_css_math_parse_channels(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token,
                            lxb_css_math_production_t want, const lxb_css_math_channels_t channels)
{
    bool last, more, spaced;
    lxb_css_math_frame_t *f;
    lxb_css_math_node_t *value = NULL;
    lxb_css_math_walk_t w;

    enum {
        LXB_CSS_MATH_STEP_OPEN, LXB_CSS_MATH_STEP_ARG, LXB_CSS_MATH_STEP_VALUE,
        LXB_CSS_MATH_STEP_GOT_VALUE, LXB_CSS_MATH_STEP_GOT_PAREN, LXB_CSS_MATH_STEP_GOT_ARG,
        LXB_CSS_MATH_STEP_CLOSE
    }
    step = LXB_CSS_MATH_STEP_OPEN;

    DCHECK(token != NULL && token->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION,
           "a math function was parsed from a token that is no FUNCTION token");
    DCHECK(parser->memory != NULL, "a math function was parsed with no memory to hold its tree");

    memset(&w, 0, sizeof(w));
    w.parser = parser;
    w.percent = lxb_css_math_type_percent_base(want);
    w.channels = channels;

    for (;;) {
        switch (step) {
            case LXB_CSS_MATH_STEP_OPEN:
                f = lxb_css_math_push(&w);
                if (f == NULL) {
                    goto failed;
                }

                f->function = lxb_css_math_function_by_name(lxb_css_syntax_token_function(token)->data,
                                                            lxb_css_syntax_token_function(token)->length);

                if (f->function == LXB_CSS_MATH_FUNCTION__UNDEF
                    || w.depth >= LXB_CSS_MATH_NESTING_SUPPORTED)
                {
                    goto failed;
                }

                w.depth++;
                lxb_css_math_take(&w, token);
                step = LXB_CSS_MATH_STEP_ARG;
                break;

            case LXB_CSS_MATH_STEP_ARG:
                switch (lxb_css_math_before_arg(&w, &w.frame[w.length - 1])) {
                    case LXB_CSS_MATH_ARG_READ:
                        if (lxb_css_math_push(&w) == NULL) {
                            goto failed;
                        }

                        step = LXB_CSS_MATH_STEP_VALUE;
                        break;

                    case LXB_CSS_MATH_ARG_FILLED:
                        break;

                    case LXB_CSS_MATH_ARG_DONE:
                        step = LXB_CSS_MATH_STEP_CLOSE;
                        break;

                    case LXB_CSS_MATH_ARG_REFUSED:
                        goto failed;
                }

                break;

            case LXB_CSS_MATH_STEP_VALUE:
                token = lxb_css_math_ws(&w);
                if (token == NULL) {
                    goto failed;
                }

                if (token->type == LXB_CSS_SYNTAX_TOKEN_FUNCTION) {
                    step = LXB_CSS_MATH_STEP_OPEN;
                    break;
                }

                if (token->type == LXB_CSS_SYNTAX_TOKEN_L_PARENTHESIS) {
                    if (w.depth >= LXB_CSS_MATH_NESTING_SUPPORTED) {
                        goto failed;
                    }

                    w.depth++;
                    lxb_css_math_take(&w, token);

                    f = lxb_css_math_push(&w);
                    if (f == NULL) {
                        goto failed;
                    }

                    f->paren = true;
                    break;
                }

                value = lxb_css_math_leaf(&w, token);
                if (value == NULL) {
                    goto failed;
                }

                lxb_css_math_take(&w, token);
                step = LXB_CSS_MATH_STEP_GOT_VALUE;
                break;

            /* §10.8's <calc-product> = <calc-value> [ [ '*' | / ] <calc-value> ]*, then <calc-sum> =
               <calc-product> [ [ '+' | '-' ] <calc-product> ]*. */
            case LXB_CSS_MATH_STEP_GOT_VALUE:
                f = &w.frame[w.length - 1];

                DCHECK(f->function == LXB_CSS_MATH_FUNCTION__UNDEF,
                       "a <calc-value> was handed to a function frame rather than to the sum it is in");

                if (f->divide) {
                    value = lxb_css_math_wrap(&w, LXB_CSS_MATH_NODE_INVERT, value);
                }

                if (!lxb_css_math_list_push(&w, &f->product, value)) {
                    goto failed;
                }

                token = lxb_css_math_ws(&w);
                if (token == NULL) {
                    goto failed;
                }

                if (lxb_css_math_is_delim(token, '*') || lxb_css_math_is_delim(token, '/')) {
                    f->divide = lxb_css_math_is_delim(token, '/');
                    lxb_css_math_take(&w, token);
                    step = LXB_CSS_MATH_STEP_VALUE;
                    break;
                }

                f->divide = false;
                value = lxb_css_math_run(&w, LXB_CSS_MATH_NODE_PRODUCT, &f->product);

                if (f->minus) {
                    value = lxb_css_math_wrap(&w, LXB_CSS_MATH_NODE_NEGATE, value);
                }

                if (!lxb_css_math_list_push(&w, &f->sum, value)) {
                    goto failed;
                }

                if (lxb_css_math_is_delim(token, '+') || lxb_css_math_is_delim(token, '-')) {
                    f->minus = lxb_css_math_is_delim(token, '-');
                    spaced = w.ws_before;
                    lxb_css_math_take(&w, token);

                    token = lxb_css_math_ws(&w);
                    if (token == NULL || !spaced || !w.ws_before) {
                        goto failed;
                    }

                    step = LXB_CSS_MATH_STEP_VALUE;
                    break;
                }

                value = lxb_css_math_run(&w, LXB_CSS_MATH_NODE_SUM, &f->sum);
                if (value == NULL) {
                    goto failed;
                }

                step = f->paren ? LXB_CSS_MATH_STEP_GOT_PAREN : LXB_CSS_MATH_STEP_GOT_ARG;
                lxb_css_math_pop(&w);
                break;

            case LXB_CSS_MATH_STEP_GOT_PAREN:
                token = lxb_css_math_ws(&w);
                if (token == NULL || token->type != LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
                    goto failed;
                }

                lxb_css_math_take(&w, token);
                w.depth--;
                step = LXB_CSS_MATH_STEP_GOT_VALUE;
                break;

            case LXB_CSS_MATH_STEP_GOT_ARG:
                token = lxb_css_math_ws(&w);
                if (token == NULL) {
                    goto failed;
                }

                if (token->type == LXB_CSS_SYNTAX_TOKEN_COMMA) {
                    last = false;
                }
                else if (token->type == LXB_CSS_SYNTAX_TOKEN_R_PARENTHESIS) {
                    last = true;
                }
                else {
                    goto failed;
                }

                lxb_css_math_take(&w, token);
                f = &w.frame[w.length - 1];

                DCHECK(f->function != LXB_CSS_MATH_FUNCTION__UNDEF,
                       "a math function's argument ended into a frame that is not its function");

                if (!lxb_css_math_list_push(&w, &f->args, value) || !lxb_css_math_next(f, last, &more)) {
                    goto failed;
                }

                step = more ? LXB_CSS_MATH_STEP_ARG : LXB_CSS_MATH_STEP_CLOSE;
                break;

            /* §10.10: "The internal representation of a calc() function is the result of parsing a
               calculation from its argument"; any other is "an operator node with the same name as the
               function, whose children are the result of parsing a calculation from each of the function's
               arguments, in the order they appear". */
            case LXB_CSS_MATH_STEP_CLOSE:
                f = &w.frame[w.length - 1];

                if (f->function == LXB_CSS_MATH_FUNCTION_CALC) {
                    value = f->args.item[0];
                }
                else {
                    value = lxb_css_math_branch(&w, LXB_CSS_MATH_NODE_FUNCTION, lxb_css_math_function_type(f),
                                                f->args.item, f->args.length);
                    if (value == NULL) {
                        goto failed;
                    }

                    value->function = f->function;
                    value->rounding = f->rounding;
                }

                lxb_css_math_pop(&w);
                w.depth--;

                if (w.length == 0) {
                    lexbor_free(w.frame);
                    return value;
                }

                step = LXB_CSS_MATH_STEP_GOT_VALUE;
                break;
        }
    }

failed:

    while (w.length != 0) {
        lxb_css_math_pop(&w);
    }

    lexbor_free(w.frame);

    return NULL;
}


typedef struct {
    lxb_css_math_production_t want;
    lxb_css_math_node_t       *root;
}
lxb_css_math_value_t;

/* The value's one component: whitespace around it is discarded, and anything else fails the rule. */
static bool
lxb_css_math_value_state(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token, void *ctx)
{
    lxb_css_math_value_t *value = ctx;

    if (token->type == LXB_CSS_SYNTAX_TOKEN_WHITESPACE) {
        lxb_css_syntax_parser_consume(parser);
        return true;
    }

    if (token->type != LXB_CSS_SYNTAX_TOKEN_FUNCTION) {
        return lxb_css_parser_failed(parser);
    }

    value->root = lxb_css_math_parse(parser, token, value->want);

    if (value->root == NULL) {
        if (parser->status != LXB_STATUS_OK) {
            return lxb_css_parser_fail(parser, parser->status);
        }

        return lxb_css_parser_failed(parser);
    }

    return lxb_css_parser_success(parser);
}

static lxb_status_t
lxb_css_math_value_end(lxb_css_parser_t *parser, const lxb_css_syntax_token_t *token, void *ctx,
                       bool failed)
{
    lxb_css_math_value_t *value = ctx;

    (void) parser;
    (void) token;

    if (failed) {
        value->root = NULL;
    }

    return LXB_STATUS_OK;
}

static const lxb_css_syntax_cb_components_t lxb_css_math_value_cb = {
    .prelude = lxb_css_math_value_state,
    .cb.failed = lxb_css_state_failed,
    .cb.end = lxb_css_math_value_end
};

lxb_status_t
lxb_css_math_parse_value(lxb_css_parser_t *parser, const lxb_char_t *data, size_t length,
                         lxb_css_math_production_t want, lxb_css_math_node_t **out)
{
    lxb_css_math_value_t value = {want, NULL};
    lxb_css_syntax_rule_t *rule;

    *out = NULL;

    if (parser->memory == NULL) {
        return LXB_STATUS_ERROR_WRONG_ARGS;
    }

    if (lxb_css_parser_is_running(parser)) {
        return LXB_STATUS_ERROR_WRONG_STAGE;
    }

    lxb_css_parser_clean(parser);
    lxb_css_parser_buffer_set(parser, data, length);

    rule = lxb_css_syntax_parser_components_push(parser, &lxb_css_math_value_cb, NULL, &value,
                                                 LXB_CSS_SYNTAX_TOKEN_UNDEF);
    if (rule == NULL) {
        parser->stage = LXB_CSS_PARSER_END;
        return parser->status;
    }

    parser->tkz->with_comment = false;
    parser->stage = LXB_CSS_PARSER_RUN;

    parser->status = lxb_css_syntax_parser_run(parser);
    parser->stage = LXB_CSS_PARSER_END;

    DCHECK(parser->status != LXB_STATUS_SUSPENDED,
           "a math value parse yielded; it keeps its result on this frame, so its parser takes no yield hook");

    if (parser->status != LXB_STATUS_OK) {
        return parser->status;
    }

    *out = value.root;

    return LXB_STATUS_OK;
}


/* The node pair one level of lxb_css_math_node_equal compares, on a heap stack so nesting costs no C stack. */
typedef struct {
    const lxb_css_math_node_t *a;
    const lxb_css_math_node_t *b;
}
lxb_css_math_pair_t;

static bool
lxb_css_math_node_same(const lxb_css_math_node_t *a, const lxb_css_math_node_t *b)
{
    return a->kind == b->kind && a->unit == b->unit && a->function == b->function
           && a->rounding == b->rounding && a->length == b->length && a->channel == b->channel
           && (a->number == b->number || (isnan(a->number) && isnan(b->number)));
}

bool
lxb_css_math_node_equal(const lxb_css_math_node_t *a, const lxb_css_math_node_t *b)
{
    bool equal = true;
    size_t i, length = 0, size = 0;
    lxb_css_math_pair_t pair, *stack = NULL, *grown;

    DCHECK(a != NULL && b != NULL, "a calculation tree was compared with no tree");

    pair.a = a;
    pair.b = b;

    for (;;) {
        if (pair.a != pair.b) {
            if (!lxb_css_math_node_same(pair.a, pair.b)) {
                equal = false;
                break;
            }

            for (i = 0; i < pair.a->length; i++) {
                if (length == size) {
                    size = size != 0 ? 2 * size : 16;
                    grown = lexbor_realloc(stack, size * sizeof(*stack));
                    CHECK(grown != NULL, "lexbor: OOM comparing two calculation trees");
                    stack = grown;
                }

                stack[length].a = pair.a->child[i];
                stack[length].b = pair.b->child[i];
                length++;
            }
        }

        if (length == 0) {
            break;
        }

        pair = stack[--length];
    }

    lexbor_free(stack);

    return equal;
}
