/*
 * css-values-4 §10.13 Serialization. See serialize.h.
 */

#include <math.h>
#include <string.h>

#include "lexbor/css/value.h"

#include "lexbor/css/math/serialize.h"
#include "lexbor/core/conv.h"

#include "check.h"


/* One operator or function node being written: its children in the order §10.13 writes them (`order`, owned
   by the frame for a Sum or Product, which "sort root's children"; the node's own otherwise), the next one to
   write, and whether the node's own enclosing parentheses are left out (a function argument, or calc()'s
   argument, whose "result ... starts with a "(" ... and ends with a ")"" has them removed). */
typedef struct {
    const lxb_css_math_node_t *node;
    const lxb_css_math_node_t **order;
    size_t                    next;
    bool                      strip;
}
lxb_css_math_ser_frame_t;

typedef struct {
    lxb_css_math_ser_frame_t *frame;
    size_t                   length;
    size_t                   size;
    lexbor_serialize_cb_f    cb;
    void                     *ctx;
}
lxb_css_math_ser_t;


static bool
lxb_css_math_ser_is_leaf(const lxb_css_math_node_t *node)
{
    return node->kind == LXB_CSS_MATH_NODE_NUMBER || node->kind == LXB_CSS_MATH_NODE_PERCENTAGE
           || node->kind == LXB_CSS_MATH_NODE_DIMENSION || node->kind == LXB_CSS_MATH_NODE_NONE
           || node->kind == LXB_CSS_MATH_NODE_CHANNEL;
}

static lxb_status_t
lxb_css_math_ser_write(lxb_css_math_ser_t *s, const char *data, size_t length)
{
    return s->cb((const lxb_char_t *) data, length, s->ctx);
}

/* A numeric value "per the normal rules for it" (CSSOM §6.7.2), negated where `negate` asks: §10.13's Sum
   writes a negative child as " - " and its negation. A value the tokenizer overflowed to an infinity, or a
   <calc-keyword> that names one, is written as §10.7.1's keyword, times one unit of the leaf's own unit when it
   has one, which reads back as the same value.
   Named residual: the digits are lexbor_dtoa's shortest round trip, as every lexbor value serializer writes
   them, not §6.7.2's rounding to six decimals. The next diff gives lexbor §6.7.2's number and moves the host's
   §10.13 serializer (core/css/css_math.c) onto this one. Its absence shows as a math value read back with more
   than six decimals where the host has not simplified it. */
static lxb_status_t
lxb_css_math_ser_leaf(lxb_css_math_ser_t *s, const lxb_css_math_node_t *node, bool negate, bool strip)
{
    size_t length;
    double num;
    const char *unit = "";
    size_t unit_length = 0;
    lxb_char_t buf[128];
    lxb_status_t status;

    switch (node->kind) {
        case LXB_CSS_MATH_NODE_NONE:
            DCHECK(!negate, "clamp()'s `none` argument was written as the negative child of a Sum");
            return lxb_css_math_ser_write(s, "none", 4);

        case LXB_CSS_MATH_NODE_CHANNEL:
            if (negate) {
                status = lxb_css_math_ser_write(s, "-1 * ", 5);
                if (status != LXB_STATUS_OK) {
                    return status;
                }
            }
            return lxb_css_math_ser_write(s, node->name, strlen(node->name));

        case LXB_CSS_MATH_NODE_PERCENTAGE:
            unit = "%";
            unit_length = 1;
            break;

        case LXB_CSS_MATH_NODE_DIMENSION:
            DCHECK(node->unit != NULL,
                   "a dimension that names no unit was serialized; its type is failure, which §10.9 makes "
                   "invalid before any property state keeps the tree");
            unit = (const char *) node->unit->name;
            unit_length = node->unit->length;
            break;

        case LXB_CSS_MATH_NODE_NUMBER:
            break;

        default:
            DFAIL("an operator node of a calculation tree was written as a numeric value");
            return LXB_STATUS_ERROR;
    }

    num = negate ? -node->number : node->number;

    if (isfinite(num)) {
        length = lxb_css_value_number_to_data(num, lxb_css_number_form_of(s->cb), buf, sizeof(buf));

        status = lxb_css_math_ser_write(s, (const char *) buf, length);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        return unit_length != 0 ? lxb_css_math_ser_write(s, unit, unit_length) : LXB_STATUS_OK;
    }

    if (unit_length != 0 && !strip) {
        status = lxb_css_math_ser_write(s, "(", 1);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    if (isnan(num)) {
        status = lxb_css_math_ser_write(s, "NaN", 3);
    }
    else {
        status = num > 0 ? lxb_css_math_ser_write(s, "infinity", 8)
                         : lxb_css_math_ser_write(s, "-infinity", 9);
    }

    if (status != LXB_STATUS_OK || unit_length == 0) {
        return status;
    }

    status = lxb_css_math_ser_write(s, " * 1", 4);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    status = lxb_css_math_ser_write(s, unit, unit_length);
    if (status != LXB_STATUS_OK || strip) {
        return status;
    }

    return lxb_css_math_ser_write(s, ")", 1);
}

/* §10.13 "sort a calculation's children": the number, the percentage, the dimensions, "sort them by their units,
   ordered ASCII case-insensitively", then every other node "in the same order". */
static int
lxb_css_math_ser_rank(const lxb_css_math_node_t *node)
{
    switch (node->kind) {
        case LXB_CSS_MATH_NODE_NUMBER:     return 0;
        case LXB_CSS_MATH_NODE_PERCENTAGE: return 1;
        case LXB_CSS_MATH_NODE_DIMENSION:  return 2;
        default:                           return 3;
    }
}

static int
lxb_css_math_ser_unit_cmp(const lxb_css_data_t *a, const lxb_css_data_t *b)
{
    size_t i;
    lxb_char_t ca, cb;

    for (i = 0; i < a->length && i < b->length; i++) {
        ca = a->name[i] >= 'A' && a->name[i] <= 'Z' ? a->name[i] + 0x20 : a->name[i];
        cb = b->name[i] >= 'A' && b->name[i] <= 'Z' ? b->name[i] + 0x20 : b->name[i];

        if (ca != cb) {
            return ca < cb ? -1 : 1;
        }
    }

    return a->length < b->length ? -1 : a->length > b->length;
}

static bool
lxb_css_math_ser_before(const lxb_css_math_node_t *a, const lxb_css_math_node_t *b)
{
    int ra = lxb_css_math_ser_rank(a), rb = lxb_css_math_ser_rank(b);

    if (ra != rb) {
        return ra < rb;
    }

    return ra == 2 && lxb_css_math_ser_unit_cmp(a->unit, b->unit) < 0;
}

/* A stable insertion sort, which keeps "the same order" among nodes the rule does not order. */
static const lxb_css_math_node_t **
lxb_css_math_ser_sort(const lxb_css_math_node_t *node)
{
    size_t i, j;
    const lxb_css_math_node_t *x, **order;

    order = lexbor_malloc(node->length * sizeof(*order));
    if (order == NULL) {
        return NULL;
    }

    for (i = 0; i < node->length; i++) {
        x = node->child[i];

        for (j = i; j > 0 && lxb_css_math_ser_before(x, order[j - 1]); j--) {
            order[j] = order[j - 1];
        }

        order[j] = x;
    }

    return order;
}

/* Opens `node` on the stack and writes its prefix: "(-1 * ", "(1 / ", "(", or the function's name and "(". */
static lxb_status_t
lxb_css_math_ser_open(lxb_css_math_ser_t *s, const lxb_css_math_node_t *node, bool strip)
{
    size_t size, length;
    const char *name;
    lxb_status_t status;
    lxb_css_math_ser_frame_t *frame;

    DCHECK(!lxb_css_math_ser_is_leaf(node), "a numeric value was opened as an operator node");
    DCHECK(node->length != 0, "a calculation operator or function node holds no children");

    if (s->length == s->size) {
        size = s->size != 0 ? 2 * s->size : 8;
        frame = lexbor_realloc(s->frame, size * sizeof(*frame));
        if (frame == NULL) {
            return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
        }

        s->frame = frame;
        s->size = size;
    }

    frame = &s->frame[s->length++];
    frame->node = node;
    frame->order = NULL;
    frame->next = 0;
    frame->strip = strip;

    switch (node->kind) {
        case LXB_CSS_MATH_NODE_NEGATE:
            DCHECK(node->length == 1, "a Negate node holds other than one child");
            return strip ? lxb_css_math_ser_write(s, "-1 * ", 5)
                         : lxb_css_math_ser_write(s, "(-1 * ", 6);

        case LXB_CSS_MATH_NODE_INVERT:
            DCHECK(node->length == 1, "an Invert node holds other than one child");
            return strip ? lxb_css_math_ser_write(s, "1 / ", 4)
                         : lxb_css_math_ser_write(s, "(1 / ", 5);

        case LXB_CSS_MATH_NODE_SUM:
        case LXB_CSS_MATH_NODE_PRODUCT:
            frame->order = lxb_css_math_ser_sort(node);
            if (frame->order == NULL) {
                return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
            }

            return strip ? LXB_STATUS_OK : lxb_css_math_ser_write(s, "(", 1);

        case LXB_CSS_MATH_NODE_FUNCTION:
            name = (const char *) lxb_css_math_function_name(node->function, &length);

            status = lxb_css_math_ser_write(s, name, length);
            if (status != LXB_STATUS_OK) {
                return status;
            }

            status = lxb_css_math_ser_write(s, "(", 1);
            if (status != LXB_STATUS_OK) {
                return status;
            }

            /* §10.3's default strategy is nearest, so writing it would only repeat the default. */
            if (node->function != LXB_CSS_MATH_FUNCTION_ROUND
                || node->rounding == LXB_CSS_MATH_ROUNDING_NEAREST)
            {
                return LXB_STATUS_OK;
            }

            name = (const char *) lxb_css_math_rounding_name(node->rounding, &length);

            status = lxb_css_math_ser_write(s, name, length);
            if (status != LXB_STATUS_OK) {
                return status;
            }

            return lxb_css_math_ser_write(s, ", ", 2);

        default:
            break;
    }

    DFAIL("a calculation node of a kind §10.10 does not name was serialized");

    return LXB_STATUS_ERROR;
}

/* One step of §10.13's "serialize a calculation tree" over the top frame: the separator before its next child
   and that child, or the frame's closing parenthesis once every child is written. */
static lxb_status_t
lxb_css_math_ser_step(lxb_css_math_ser_t *s)
{
    bool first, negate = false, strip = false;
    const char *sep = NULL;
    lxb_status_t status;
    lxb_css_math_ser_frame_t *frame = &s->frame[s->length - 1];
    const lxb_css_math_node_t *node = frame->node, *child;

    if (frame->next == node->length) {
        /* A function's parentheses are its own and never stripped; an operator node's are. */
        strip = frame->strip && node->kind != LXB_CSS_MATH_NODE_FUNCTION;

        lexbor_free(frame->order);
        s->length--;

        return strip ? LXB_STATUS_OK : lxb_css_math_ser_write(s, ")", 1);
    }

    first = frame->next == 0;
    child = frame->order != NULL ? frame->order[frame->next] : node->child[frame->next];
    frame->next++;

    switch (node->kind) {
        case LXB_CSS_MATH_NODE_FUNCTION:
            sep = first ? NULL : ", ";
            strip = true;
            break;

        case LXB_CSS_MATH_NODE_SUM:
            if (first) {
                break;
            }

            if (child->kind == LXB_CSS_MATH_NODE_NEGATE) {
                sep = " - ";
                child = child->child[0];
            }
            else if (lxb_css_math_ser_is_leaf(child) && child->kind != LXB_CSS_MATH_NODE_NONE
                     && signbit(child->number) && !isnan(child->number))
            {
                sep = " - ";
                negate = true;
            }
            else {
                sep = " + ";
            }

            break;

        case LXB_CSS_MATH_NODE_PRODUCT:
            if (first) {
                break;
            }

            if (child->kind == LXB_CSS_MATH_NODE_INVERT) {
                sep = " / ";
                child = child->child[0];
            }
            else {
                sep = " * ";
            }

            break;

        default:
            break;
    }

    if (sep != NULL) {
        status = lxb_css_math_ser_write(s, sep, strlen(sep));
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    if (lxb_css_math_ser_is_leaf(child)) {
        return lxb_css_math_ser_leaf(s, child, negate, strip);
    }

    return lxb_css_math_ser_open(s, child, strip);
}

lxb_status_t
lxb_css_math_serialize(const lxb_css_math_node_t *root, lexbor_serialize_cb_f cb, void *ctx)
{
    bool is_function;
    lxb_status_t status;
    lxb_css_math_ser_t s = {NULL, 0, 0, cb, ctx};

    DCHECK(root != NULL && cb != NULL, "a calculation tree was serialized with no tree or no writer");

    /* "If the calculation tree's root node is a numeric value, or a calc-operator node, let s be ... "calc(".
       Otherwise ... the name of the root node". The root's own parentheses are then calc()'s. */
    is_function = root->kind == LXB_CSS_MATH_NODE_FUNCTION;

    if (!is_function) {
        status = lxb_css_math_ser_write(&s, "calc(", 5);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    if (lxb_css_math_ser_is_leaf(root)) {
        status = lxb_css_math_ser_leaf(&s, root, false, true);
    }
    else {
        status = lxb_css_math_ser_open(&s, root, !is_function);

        while (status == LXB_STATUS_OK && s.length != 0) {
            status = lxb_css_math_ser_step(&s);
        }
    }

    while (s.length != 0) {
        lexbor_free(s.frame[--s.length].order);
    }

    lexbor_free(s.frame);

    if (status != LXB_STATUS_OK || is_function) {
        return status;
    }

    return lxb_css_math_ser_write(&s, ")", 1);
}
