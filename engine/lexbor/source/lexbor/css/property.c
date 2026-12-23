/*
 * Copyright (C) 2021-2023 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#include "lexbor/css/css.h"
#include "lexbor/css/property.h"
#include "lexbor/css/parser.h"
#include "lexbor/css/stylesheet.h"
#include "lexbor/css/property/state.h"
#include "lexbor/css/property/res.h"
#include "lexbor/css/serialize.h"
#include "lexbor/css/math/parse.h"
#include "lexbor/core/serialize.h"
#include "lexbor/core/conv.h"

#include "check.h"


const lxb_css_entry_data_t *
lxb_css_property_by_name(const lxb_char_t *name, size_t length)
{
    const lexbor_shs_entry_t *entry;

    entry = lexbor_shs_entry_get_lower_static(lxb_css_property_shs,
                                              name, length);
    if (entry == NULL) {
        return NULL;
    }

    return entry->value;
}

const lxb_css_entry_data_t *
lxb_css_property_by_id(uintptr_t id)
{
    return &lxb_css_property_data[id];
}

const lxb_css_data_t *
lxb_css_property_alias_at(size_t i)
{
    if (i >= sizeof(lxb_css_property_aliases) / sizeof(lxb_css_property_aliases[0])) {
        return NULL;
    }

    return &lxb_css_property_aliases[i];
}

const void *
lxb_css_property_initial_by_id(uintptr_t id)
{
    if (id >= LXB_CSS_PROPERTY__LAST_ENTRY) {
        return NULL;
    }

    return lxb_css_property_data[id].initial;
}

void *
lxb_css_property_destroy(lxb_css_memory_t *memory, void *style,
                         lxb_css_property_type_t type, bool self_destroy)
{
    const lxb_css_entry_data_t *data;

    data = lxb_css_property_by_id(type);
    if (data == NULL) {
        return style;
    }

    return data->destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_serialize(const void *style, lxb_css_property_type_t type,
                           lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_entry_data_t *data;

    data = lxb_css_property_by_id(type);
    if (data == NULL) {
        return LXB_STATUS_ERROR_NOT_EXISTS;
    }

    return data->serialize(style, cb, ctx);
}

lxb_status_t
lxb_css_property_serialize_str(const void *style, lxb_css_property_type_t type,
                               lexbor_mraw_t *mraw, lexbor_str_t *str)
{
    const lxb_css_entry_data_t *data;

    data = lxb_css_property_by_id(type);
    if (data == NULL) {
        return LXB_STATUS_ERROR_NOT_EXISTS;
    }

    return lxb_css_serialize_str_handler(style, str, mraw, data->serialize);
}

lxb_status_t
lxb_css_property_serialize_name(const void *style, lxb_css_property_type_t type,
                                lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_entry_data_t *data;

    switch (type) {
        case LXB_CSS_PROPERTY__UNDEF:
            return lxb_css_property__undef_serialize_name(style, cb, ctx);

        case LXB_CSS_PROPERTY__CUSTOM:
            return lxb_css_property__custom_serialize_name(style, cb, ctx);

        default:
            break;
    }

    data = lxb_css_property_by_id(type);
    if (data == NULL) {
        return LXB_STATUS_ERROR_NOT_EXISTS;
    }

    return cb(data->name, data->length, ctx);
}

lxb_status_t
lxb_css_property_serialize_name_str(const void *style, lxb_css_property_type_t type,
                                    lexbor_mraw_t *mraw, lexbor_str_t *str)
{
    const lxb_css_entry_data_t *data;

    switch (type) {
        case LXB_CSS_PROPERTY__UNDEF:
            return lxb_css_serialize_str_handler(style, str, mraw,
                                       lxb_css_property__undef_serialize_name);

        case LXB_CSS_PROPERTY__CUSTOM:
            return lxb_css_serialize_str_handler(style, str, mraw,
                                      lxb_css_property__custom_serialize_name);

        default:
            break;
    }

    data = lxb_css_property_by_id(type);
    if (data == NULL) {
        return LXB_STATUS_ERROR_NOT_EXISTS;
    }

    if (str->data == NULL) {
        lexbor_str_init(str, mraw, data->length);
        if (str->data == NULL) {
            return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
        }
    }

    (void) lexbor_str_append(str, mraw, data->name, data->length);

    return LXB_STATUS_OK;
}

/* True for a CSS-wide keyword's value id (css-cascade-5 §7.3 "Explicit Defaulting"). */
static bool
lxb_css_property_value_is_wide(lxb_css_value_type_t type)
{
    return type == LXB_CSS_VALUE_INITIAL || type == LXB_CSS_VALUE_INHERIT
           || type == LXB_CSS_VALUE_UNSET || type == LXB_CSS_VALUE_REVERT;
}

/* Whether a two-longhand shorthand has a value setting its longhands to `a` and `b`. A CSS-wide keyword is a
   shorthand's whole value, so it composes only when both longhands hold the same one. */
static bool
lxb_css_property_values_compose(lxb_css_value_type_t a, lxb_css_value_type_t b)
{
    return a == b || (!lxb_css_property_value_is_wide(a)
                      && !lxb_css_property_value_is_wide(b));
}

/* A keyword row. */

LXB_API void *
lxb_css_property__keyword_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property__keyword_t));
}

LXB_API void *
lxb_css_property__keyword_destroy(lxb_css_memory_t *memory,
                                  void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property__keyword_serialize(const void *style,
                                    lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property__keyword_t *kw = style;

    return lxb_css_value_serialize(kw->type, cb, ctx);
}

/* Whether two <length-percentage> values are one value, for a serializer omitting a repeated one. */
static bool
lxb_css_property_length_percentage_equal(const lxb_css_value_length_percentage_t *a,
                              const lxb_css_value_length_percentage_t *b)
{
    if (a->type != b->type) {
        return false;
    }

    switch (a->type) {
        case LXB_CSS_VALUE__LENGTH:
        case LXB_CSS_VALUE__NUMBER:
            return a->u.length.num == b->u.length.num && a->u.length.unit == b->u.length.unit;

        case LXB_CSS_VALUE__PERCENTAGE:
            return a->u.percentage.num == b->u.percentage.num;

        case LXB_CSS_VALUE__MATH:
            return lxb_css_math_node_equal(a->u.math, b->u.math);

        default:
            return true;
    }
}

/* _undef. */

void *
lxb_css_property__undef_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property__undef_t));
}

void *
lxb_css_property__undef_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy)
{
    if (style == NULL) {
        return NULL;
    }

    if (self_destroy) {
        return lexbor_mraw_free(memory->mraw, style);
    }

    return style;
}

lxb_status_t
lxb_css_property__undef_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property__undef_t *undef = style;

    return cb(undef->value.data, undef->value.length, ctx);
}

lxb_status_t
lxb_css_property__undef_serialize_name(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property__undef_t *undef = style;
    const lxb_css_entry_data_t *data;

    if (undef->type == LXB_CSS_PROPERTY__UNDEF) {
        return LXB_STATUS_OK;
    }

    data = lxb_css_property_by_id(undef->type);
    if (data == NULL) {
        return LXB_STATUS_ERROR_NOT_EXISTS;
    }

    return cb(data->name, data->length, ctx);
}

lxb_status_t
lxb_css_property__undef_serialize_value(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property__undef_t *undef = style;

    if (undef->type == LXB_CSS_PROPERTY__UNDEF) {
        return cb(undef->value.data, undef->value.length, ctx);
    }

    return LXB_STATUS_OK;
}

/* _custom. */

void *
lxb_css_property__custom_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property__custom_t));
}

void *
lxb_css_property__custom_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy)
{
    if (style == NULL) {
        return NULL;
    }

    if (self_destroy) {
        return lexbor_mraw_free(memory->mraw, style);
    }

    return style;
}

lxb_status_t
lxb_css_property__custom_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property__custom_t *custom = style;

    if (custom->value.data == NULL) {
        return LXB_STATUS_OK;
    }

    return cb(custom->value.data, custom->value.length, ctx);
}

lxb_status_t
lxb_css_property__custom_serialize_name(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property__custom_t *custom = style;

    return cb(custom->name.data, custom->name.length, ctx);
}

lxb_status_t
lxb_css_property__custom_serialize_value(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property__custom_t *custom = style;

    if (custom->value.data == NULL) {
        return LXB_STATUS_OK;
    }

    return cb(custom->value.data, custom->value.length, ctx);
}

/* Display. */

void *
lxb_css_property_display_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_display_t));
}

void *
lxb_css_property_display_destroy(lxb_css_memory_t *memory,
                                 void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_display_serialize(const void *property,
                                   lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_data_t *data;
    const lxb_css_property_display_t *display = property;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    data = lxb_css_value_by_id(display->a);
    if (data == NULL) {
        return LXB_STATUS_ERROR_NOT_EXISTS;
    }

    lexbor_serialize_write(cb, data->name, data->length, ctx, status);

    if (display->b == LXB_CSS_PROPERTY__UNDEF) {
        return LXB_STATUS_OK;
    }

    lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

    data = lxb_css_value_by_id(display->b);
    if (data == NULL) {
        return LXB_STATUS_ERROR_NOT_EXISTS;
    }

    lexbor_serialize_write(cb, data->name, data->length, ctx, status);

    if (display->c == LXB_CSS_PROPERTY__UNDEF) {
        return LXB_STATUS_OK;
    }

    lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

    data = lxb_css_value_by_id(display->c);
    if (data == NULL) {
        return LXB_STATUS_ERROR_NOT_EXISTS;
    }

    lexbor_serialize_write(cb, data->name, data->length, ctx, status);

    return LXB_STATUS_OK;
}

/* Order. */

void *
lxb_css_property_order_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_order_t));
}

void *
lxb_css_property_order_destroy(lxb_css_memory_t *memory,
                               void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_order_serialize(const void *style,
                                 lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_integer_type_sr(style, cb, ctx);
}

/* Visibility. */

void *
lxb_css_property_visibility_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_visibility_t));
}

void *
lxb_css_property_visibility_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_visibility_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_visibility_t *vb = style;

    return lxb_css_value_serialize(vb->type, cb, ctx);
}

/* Width. */

void *
lxb_css_property_width_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_width_t));
}

void *
lxb_css_property_width_destroy(lxb_css_memory_t *memory,
                               void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_width_serialize(const void *property,
                                 lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_width_t *width = property;

    switch (width->type) {
        case LXB_CSS_VALUE__LENGTH:
        case LXB_CSS_VALUE__NUMBER:
            return lxb_css_value_length_sr(&width->u.length, cb, ctx);

        case LXB_CSS_VALUE__PERCENTAGE:
        case LXB_CSS_VALUE__MATH:
            return lxb_css_value_length_percentage_sr(width, cb, ctx);

        case LXB_CSS_VALUE__UNDEF:
            /* FIXME: ???? */
            break;

        default:
            return lxb_css_value_serialize(width->type, cb, ctx);
    }

    return LXB_STATUS_OK;
}

/* Height. */

void *
lxb_css_property_height_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_height_t));
}

void *
lxb_css_property_height_destroy(lxb_css_memory_t *memory,
                                void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_height_serialize(const void *property,
                                  lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_width_serialize(property, cb, ctx);
}

/* css-logical-1's inline-size, a `<'width'>`. */

void *
lxb_css_property_inline_size_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_inline_size_t));
}

void *
lxb_css_property_inline_size_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_inline_size_serialize(const void *property,
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_width_serialize(property, cb, ctx);
}

/* css-logical-1's block-size, a `<'width'>`. */

void *
lxb_css_property_block_size_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_block_size_t));
}

void *
lxb_css_property_block_size_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_block_size_serialize(const void *property,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_width_serialize(property, cb, ctx);
}

/* css-logical-1's min-inline-size, a `<'min-width'>`. */

void *
lxb_css_property_min_inline_size_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_min_inline_size_t));
}

void *
lxb_css_property_min_inline_size_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_min_inline_size_serialize(const void *property,
                                           lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_width_serialize(property, cb, ctx);
}

/* css-logical-1's min-block-size, a `<'min-width'>`. */

void *
lxb_css_property_min_block_size_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_min_block_size_t));
}

void *
lxb_css_property_min_block_size_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_min_block_size_serialize(const void *property,
                                          lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_width_serialize(property, cb, ctx);
}

/* css-logical-1's max-inline-size, a `<'max-width'>`. */

void *
lxb_css_property_max_inline_size_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_max_inline_size_t));
}

void *
lxb_css_property_max_inline_size_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_max_inline_size_serialize(const void *property,
                                           lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_width_serialize(property, cb, ctx);
}

/* css-logical-1's max-block-size, a `<'max-width'>`. */

void *
lxb_css_property_max_block_size_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_max_block_size_t));
}

void *
lxb_css_property_max_block_size_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_max_block_size_serialize(const void *property,
                                          lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_width_serialize(property, cb, ctx);
}

/* Box-sizing. */

void *
lxb_css_property_box_sizing_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_box_sizing_t));
}

void *
lxb_css_property_box_sizing_destroy(lxb_css_memory_t *memory,
                                    void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_box_sizing_serialize(const void *property,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_box_sizing_t *bsize = property;

    return lxb_css_value_serialize(bsize->type, cb, ctx);
}

/* Min-width. */

void *
lxb_css_property_min_width_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_min_width_t));
}

void *
lxb_css_property_min_width_destroy(lxb_css_memory_t *memory,
                                   void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_min_width_serialize(const void *property,
                                     lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_width_serialize(property, cb, ctx);
}

/* Min-height. */

void *
lxb_css_property_min_height_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_min_height_t));
}

void *
lxb_css_property_min_height_destroy(lxb_css_memory_t *memory,
                                    void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_min_height_serialize(const void *property,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_width_serialize(property, cb, ctx);
}

/* Max-width. */

void *
lxb_css_property_max_width_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_max_width_t));
}

void *
lxb_css_property_max_width_destroy(lxb_css_memory_t *memory,
                                   void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_max_width_serialize(const void *property,
                                     lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_width_serialize(property, cb, ctx);
}

/* Max-height. */

void *
lxb_css_property_max_height_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_max_height_t));
}

void *
lxb_css_property_max_height_destroy(lxb_css_memory_t *memory,
                                    void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_max_height_serialize(const void *property,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_width_serialize(property, cb, ctx);
}

/* Margin. */

void *
lxb_css_property_margin_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_margin_t));
}

void *
lxb_css_property_margin_destroy(lxb_css_memory_t *memory,
                                void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_margin_serialize(const void *property,
                                  lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_margin_t *margin = property;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    /* Top. */

    status = lxb_css_value_length_percentage_sr(&margin->top, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    if (margin->right.type == LXB_CSS_VALUE__UNDEF) {
        return LXB_STATUS_OK;
    }

    /* Right. */

    lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

    status = lxb_css_value_length_percentage_sr(&margin->right, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    if (margin->bottom.type == LXB_CSS_VALUE__UNDEF) {
        return LXB_STATUS_OK;
    }

    /* Bottom. */

    lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

    status = lxb_css_value_length_percentage_sr(&margin->bottom, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    if (margin->left.type == LXB_CSS_VALUE__UNDEF) {
        return LXB_STATUS_OK;
    }

    /* Left. */

    lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

    return lxb_css_value_length_percentage_sr(&margin->left, cb, ctx);
}

/* Margin-top. */

void *
lxb_css_property_margin_top_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_margin_top_t));
}

void *
lxb_css_property_margin_top_destroy(lxb_css_memory_t *memory,
                                    void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_margin_top_serialize(const void *property,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* Margin-right. */

void *
lxb_css_property_margin_right_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_margin_right_t));
}

void *
lxb_css_property_margin_right_destroy(lxb_css_memory_t *memory,
                                      void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_margin_right_serialize(const void *property,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* Margin-bottom. */

void *
lxb_css_property_margin_bottom_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_margin_bottom_t));
}

void *
lxb_css_property_margin_bottom_destroy(lxb_css_memory_t *memory,
                                       void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_margin_bottom_serialize(const void *property,
                                         lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* Margin-left. */

void *
lxb_css_property_margin_left_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_margin_left_t));
}

void *
lxb_css_property_margin_left_destroy(lxb_css_memory_t *memory,
                                     void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_margin_left_serialize(const void *property,
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* Padding. */

void *
lxb_css_property_padding_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_padding_t));
}

void *
lxb_css_property_padding_destroy(lxb_css_memory_t *memory,
                                 void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_padding_serialize(const void *property,
                                   lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_margin_serialize(property, cb, ctx);
}

/* css-box-4 §3.2 "Margin Shorthand: the margin property" and §4.2 "Padding Shorthand: the padding property":
   "If there is only one component value, it applies to all sides. If there are two values, the top and bottom
   margins are set to the first value and the right and left margins are set to the second. If there are
   three values, the top is set to the first value, the left and right are set to the second, and the bottom
   is set to the third." An omitted side is __UNDEF in the parsed value; `index` is top, right, bottom, left. */
static const lxb_css_value_length_percentage_t *
lxb_css_property_side(const lxb_css_value_length_percentage_t *top,
                      const lxb_css_value_length_percentage_t *right,
                      const lxb_css_value_length_percentage_t *bottom,
                      const lxb_css_value_length_percentage_t *left, size_t index)
{
    if (right->type == LXB_CSS_VALUE__UNDEF) {
        right = top;
    }

    switch (index) {
        case 0:
            return top;

        case 1:
            return right;

        case 2:
            return bottom->type == LXB_CSS_VALUE__UNDEF ? top : bottom;

        default:
            DCHECK(index == 3, "a four-side shorthand was asked for a fifth longhand");
            return left->type == LXB_CSS_VALUE__UNDEF ? right : left;
    }
}

/* The four sides `v` (top, right, bottom, left) as the shorthand's shortest value, CSSOM §6.7.2 "Serializing
   CSS Values": a side the rotation above would give is omitted. False where no value sets them: a CSS-wide
   keyword is the whole value, so it composes only when all four hold the same one. */
static bool
lxb_css_property_sides_compose(const void *const *values, lxb_css_value_length_percentage_t *top,
                               lxb_css_value_length_percentage_t *right,
                               lxb_css_value_length_percentage_t *bottom,
                               lxb_css_value_length_percentage_t *left)
{
    size_t i;
    const lxb_css_value_length_percentage_t *v[4];

    for (i = 0; i < 4; i++) {
        v[i] = values[i];

        if (!lxb_css_property_values_compose(v[0]->type, v[i]->type)) {
            return false;
        }
    }

    *top = *v[0];
    *right = *v[1];
    *bottom = *v[2];
    *left = *v[3];

    if (lxb_css_property_length_percentage_equal(left, right)) {
        left->type = LXB_CSS_VALUE__UNDEF;

        if (lxb_css_property_length_percentage_equal(bottom, top)) {
            bottom->type = LXB_CSS_VALUE__UNDEF;

            if (lxb_css_property_length_percentage_equal(right, top)) {
                right->type = LXB_CSS_VALUE__UNDEF;
            }
        }
    }

    return true;
}

LXB_API void *
lxb_css_property_margin_longhand(lxb_css_memory_t *memory, const void *style, size_t index)
{
    const lxb_css_property_margin_t *m = style;
    lxb_css_property_margin_top_t *side = lxb_css_property_margin_top_create(memory);

    if (side != NULL) {
        *side = *lxb_css_property_side(&m->top, &m->right, &m->bottom, &m->left, index);
    }

    return side;
}

LXB_API lxb_status_t
lxb_css_property_margin_compose(lxb_css_memory_t *memory, const void *const *values, void **out)
{
    lxb_css_property_margin_t m;

    *out = NULL;

    if (!lxb_css_property_sides_compose(values, &m.top, &m.right, &m.bottom, &m.left)) {
        return LXB_STATUS_OK;
    }

    *out = lxb_css_property_margin_create(memory);
    if (*out == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    *(lxb_css_property_margin_t *) *out = m;

    return LXB_STATUS_OK;
}

LXB_API void *
lxb_css_property_padding_longhand(lxb_css_memory_t *memory, const void *style, size_t index)
{
    const lxb_css_property_padding_t *p = style;
    lxb_css_property_padding_top_t *side = lxb_css_property_padding_top_create(memory);

    if (side != NULL) {
        *side = *lxb_css_property_side(&p->top, &p->right, &p->bottom, &p->left, index);
    }

    return side;
}

LXB_API lxb_status_t
lxb_css_property_padding_compose(lxb_css_memory_t *memory, const void *const *values, void **out)
{
    lxb_css_property_padding_t p;

    *out = NULL;

    if (!lxb_css_property_sides_compose(values, &p.top, &p.right, &p.bottom, &p.left)) {
        return LXB_STATUS_OK;
    }

    *out = lxb_css_property_padding_create(memory);
    if (*out == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    *(lxb_css_property_padding_t *) *out = p;

    return LXB_STATUS_OK;
}

/* Font-variant and its longhands: css-fonts-4 §6.4 to §6.11. */

void *
lxb_css_property_font_variant_ligatures_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_font_variant_ligatures_t));
}

void *
lxb_css_property_font_variant_ligatures_destroy(lxb_css_memory_t *memory, void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

void *
lxb_css_property_font_variant_numeric_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_font_variant_numeric_t));
}

void *
lxb_css_property_font_variant_numeric_destroy(lxb_css_memory_t *memory, void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

void *
lxb_css_property_font_variant_east_asian_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_font_variant_east_asian_t));
}

void *
lxb_css_property_font_variant_east_asian_destroy(lxb_css_memory_t *memory, void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

void *
lxb_css_property_font_variant_alternates_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_font_variant_alternates_t));
}

void *
lxb_css_property_font_variant_alternates_destroy(lxb_css_memory_t *memory, void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

void *
lxb_css_property_font_variant_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_font_variant_t));
}

void *
lxb_css_property_font_variant_destroy(lxb_css_memory_t *memory, void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

/* `value`, after a space unless it is the first written. */
static lxb_status_t
lxb_css_property_font_variant_term(lxb_css_value_type_t value, bool *any, lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;

    if (*any) {
        lexbor_serialize_write(cb, " ", 1, ctx, status);
    }

    *any = true;

    return lxb_css_value_serialize(value, cb, ctx);
}

/* The keywords of a list as they are held; nothing for `normal`. */
static lxb_status_t
lxb_css_property_font_variant_terms(const lxb_css_property__terms_t *t, bool *any, lexbor_serialize_cb_f cb, void *ctx)
{
    size_t i;
    lxb_status_t status = LXB_STATUS_OK;

    for (i = 0; t->type == LXB_CSS_VALUE__LIST && t->terms[i] != LXB_CSS_VALUE__UNDEF; i++) {
        status = lxb_css_property_font_variant_term(t->terms[i], any, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    return status;
}

static lxb_status_t
lxb_css_property_font_variant_terms_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    bool any = false;
    const lxb_css_property__terms_t *t = property;

    return t->type == LXB_CSS_VALUE__LIST ? lxb_css_property_font_variant_terms(t, &any, cb, ctx)
                                          : lxb_css_value_serialize(t->type, cb, ctx);
}

lxb_status_t
lxb_css_property_font_variant_ligatures_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_font_variant_terms_serialize(property, cb, ctx);
}

lxb_status_t
lxb_css_property_font_variant_numeric_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_font_variant_terms_serialize(property, cb, ctx);
}

lxb_status_t
lxb_css_property_font_variant_east_asian_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_font_variant_terms_serialize(property, cb, ctx);
}

/* In the order Chrome 159 writes them: stylistic(), historical-forms, then the other functions. */
const lxb_css_value_type_t lxb_css_font_variant_alternates_functions[LXB_CSS_FONT_VARIANT_ALTERNATES] = {
    LXB_CSS_VALUE_STYLISTIC, LXB_CSS_VALUE_STYLESET, LXB_CSS_VALUE_CHARACTER_VARIANT, LXB_CSS_VALUE_SWASH,
    LXB_CSS_VALUE_ORNAMENTS, LXB_CSS_VALUE_ANNOTATION
};

static lxb_status_t
lxb_css_property_font_variant_alternates_terms(const lxb_css_property_font_variant_alternates_t *a, bool *any,
                                               lexbor_serialize_cb_f cb, void *ctx)
{
    size_t i, k;
    lxb_status_t status;
    const lxb_css_property_font_variant_alternate_t *f;

    for (i = 0; a->type == LXB_CSS_VALUE__LIST && i < LXB_CSS_FONT_VARIANT_ALTERNATES; i++) {
        if (i == 1 && a->historical_forms) {
            status = lxb_css_property_font_variant_term(LXB_CSS_VALUE_HISTORICAL_FORMS, any, cb, ctx);
            if (status != LXB_STATUS_OK) {
                return status;
            }
        }

        f = &a->functions[i];
        if (f->length == 0) {
            continue;
        }

        status = lxb_css_property_font_variant_term(lxb_css_font_variant_alternates_functions[i], any, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        for (k = 0; k < f->length; k++) {
            lexbor_serialize_write(cb, k == 0 ? "(" : ", ", k == 0 ? 1 : 2, ctx, status);
            status = lxb_css_serialize_identifier(f->names[k].data, f->names[k].length, cb, ctx);
            if (status != LXB_STATUS_OK) {
                return status;
            }
        }

        lexbor_serialize_write(cb, ")", 1, ctx, status);
    }

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_property_font_variant_alternates_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    bool any = false;
    const lxb_css_property_font_variant_alternates_t *a = property;

    return a->type == LXB_CSS_VALUE__LIST ? lxb_css_property_font_variant_alternates_terms(a, &any, cb, ctx)
                                          : lxb_css_value_serialize(a->type, cb, ctx);
}

/* The longhands that are not `normal`, in the shorthand's order, or `normal` when all are. */
lxb_status_t
lxb_css_property_font_variant_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    bool any = false;
    lxb_status_t status;
    const lxb_css_property_font_variant_t *fv = property;

    if (lxb_css_property_value_is_wide(fv->ligatures.type) || fv->ligatures.type == LXB_CSS_VALUE_NONE) {
        return lxb_css_value_serialize(fv->ligatures.type, cb, ctx);
    }

    status = lxb_css_property_font_variant_terms(&fv->ligatures, &any, cb, ctx);
    if (status == LXB_STATUS_OK && fv->caps != LXB_CSS_VALUE_NORMAL) {
        status = lxb_css_property_font_variant_term(fv->caps, &any, cb, ctx);
    }
    if (status == LXB_STATUS_OK) {
        status = lxb_css_property_font_variant_alternates_terms(&fv->alternates, &any, cb, ctx);
    }
    if (status == LXB_STATUS_OK) {
        status = lxb_css_property_font_variant_terms(&fv->numeric, &any, cb, ctx);
    }
    if (status == LXB_STATUS_OK) {
        status = lxb_css_property_font_variant_terms(&fv->east_asian, &any, cb, ctx);
    }
    if (status == LXB_STATUS_OK && fv->position != LXB_CSS_VALUE_NORMAL) {
        status = lxb_css_property_font_variant_term(fv->position, &any, cb, ctx);
    }
    if (status == LXB_STATUS_OK && fv->emoji != LXB_CSS_VALUE_NORMAL) {
        status = lxb_css_property_font_variant_term(fv->emoji, &any, cb, ctx);
    }

    return status != LXB_STATUS_OK || any ? status : lxb_css_value_serialize(LXB_CSS_VALUE_NORMAL, cb, ctx);
}

/* `index` counts the row's longhands: ligatures, caps, alternates, numeric, east-asian, position, emoji. */
LXB_API void *
lxb_css_property_font_variant_longhand(lxb_css_memory_t *memory, const void *style, size_t index)
{
    size_t size;
    const void *from;
    void *value;
    lxb_css_property__keyword_t *kw;
    const lxb_css_property_font_variant_t *fv = style;

    DCHECK(index < 7, "the font-variant shorthand was asked for an eighth longhand");

    if (index == 1 || index > 4) {
        kw = lxb_css_property__keyword_create(memory);
        if (kw != NULL) {
            kw->type = index == 1 ? fv->caps : index == 5 ? fv->position : fv->emoji;
        }

        return kw;
    }

    from = index == 0 ? (const void *) &fv->ligatures : index == 2 ? (const void *) &fv->alternates
           : index == 3 ? (const void *) &fv->numeric : (const void *) &fv->east_asian;
    size = index == 2 ? sizeof(fv->alternates) : sizeof(fv->numeric);
    value = lexbor_mraw_alloc(memory->mraw, size);
    if (value != NULL) {
        memcpy(value, from, size);
    }

    return value;
}

/* A CSS-wide keyword composes only when all seven hold it, and `font-variant-ligatures: none` only beside six
   `normal`s, since the shorthand's `none` stands alone. */
LXB_API lxb_status_t
lxb_css_property_font_variant_compose(lxb_css_memory_t *memory, const void *const *values, void **out)
{
    const lxb_css_property_font_variant_ligatures_t *lig = values[0];
    const lxb_css_property__keyword_t *caps = values[1], *position = values[5], *emoji = values[6];
    const lxb_css_property_font_variant_alternates_t *alt = values[2];
    const lxb_css_property_font_variant_numeric_t *num = values[3];
    const lxb_css_property_font_variant_east_asian_t *ea = values[4];
    const lxb_css_value_type_t types[7] = {lig->type, caps->type, alt->type, num->type, ea->type, position->type,
                                           emoji->type};
    lxb_css_property_font_variant_t *fv;
    size_t i;

    *out = NULL;

    for (i = 1; i < 7; i++) {
        if (!lxb_css_property_values_compose(types[0], types[i])
            || (types[0] == LXB_CSS_VALUE_NONE && types[i] != LXB_CSS_VALUE_NORMAL))
        {
            return LXB_STATUS_OK;
        }
    }

    fv = lxb_css_property_font_variant_create(memory);
    if (fv == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    fv->ligatures = *lig;
    fv->caps = caps->type;
    fv->alternates = *alt;
    fv->numeric = *num;
    fv->east_asian = *ea;
    fv->position = position->type;
    fv->emoji = emoji->type;
    *out = fv;

    return LXB_STATUS_OK;
}

/* Font-synthesis: css-fonts-4 §2.8.5, over the three longhands Chrome 155 implements. */

void *
lxb_css_property_font_synthesis_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_font_synthesis_t));
}

void *
lxb_css_property_font_synthesis_destroy(lxb_css_memory_t *memory,
                                        void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

/* §2.8.5's table run backwards, as Chrome 155 writes it: the terms whose longhand is `auto` in canonical order,
   or `none` when none is. A CSS-wide keyword is the whole value. */
lxb_status_t
lxb_css_property_font_synthesis_serialize(const void *property,
                                          lexbor_serialize_cb_f cb, void *ctx)
{
    size_t i;
    bool any = false;
    lxb_status_t status;
    const lxb_css_property_font_synthesis_t *fs = property;
    const lxb_css_value_type_t set[3] = {fs->weight, fs->style, fs->small_caps};

    static const lxb_css_value_type_t terms[3] = {LXB_CSS_VALUE_WEIGHT, LXB_CSS_VALUE_STYLE,
                                                  LXB_CSS_VALUE_SMALL_CAPS};
    static const lexbor_str_t str_ws = lexbor_str(" ");

    if (lxb_css_property_value_is_wide(fs->weight)) {
        return lxb_css_value_serialize(fs->weight, cb, ctx);
    }

    for (i = 0; i < 3; i++) {
        DCHECK(set[i] == LXB_CSS_VALUE_AUTO || set[i] == LXB_CSS_VALUE_NONE,
               "a font-synthesis longhand holds neither `auto` nor `none` beside a value that is no CSS-wide keyword");

        if (set[i] != LXB_CSS_VALUE_AUTO) {
            continue;
        }

        if (any) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        status = lxb_css_value_serialize(terms[i], cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        any = true;
    }

    return any ? LXB_STATUS_OK : lxb_css_value_serialize(LXB_CSS_VALUE_NONE, cb, ctx);
}

/* `index` 0, 1 and 2 are font-synthesis-weight, -style and -small-caps, each a keyword row. */
LXB_API void *
lxb_css_property_font_synthesis_longhand(lxb_css_memory_t *memory, const void *style, size_t index)
{
    const lxb_css_property_font_synthesis_t *fs = style;
    lxb_css_property__keyword_t *kw = lxb_css_property__keyword_create(memory);

    DCHECK(index < 3, "the font-synthesis shorthand was asked for a fourth longhand");

    if (kw != NULL) {
        kw->type = index == 0 ? fs->weight : index == 1 ? fs->style : fs->small_caps;
    }

    return kw;
}

/* Every pair of `auto`/`none` longhands is some `font-synthesis` value; a CSS-wide keyword composes only when all
   three hold the same one. */
LXB_API lxb_status_t
lxb_css_property_font_synthesis_compose(lxb_css_memory_t *memory, const void *const *values, void **out)
{
    const lxb_css_property__keyword_t *w = values[0], *s = values[1], *sc = values[2];
    lxb_css_property_font_synthesis_t *fs;

    *out = NULL;

    if (!lxb_css_property_values_compose(w->type, s->type)
        || !lxb_css_property_values_compose(w->type, sc->type)
        || !lxb_css_property_values_compose(s->type, sc->type))
    {
        return LXB_STATUS_OK;
    }

    fs = lxb_css_property_font_synthesis_create(memory);
    if (fs == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    fs->weight = w->type;
    fs->style = s->type;
    fs->small_caps = sc->type;
    *out = fs;

    return LXB_STATUS_OK;
}

/* Row-gap and column-gap: CSS Gaps 1 §2.1, `normal | <length-percentage [0,∞]>`. */

void *
lxb_css_property_row_gap_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_row_gap_t));
}

void *
lxb_css_property_row_gap_destroy(lxb_css_memory_t *memory,
                                 void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_row_gap_serialize(const void *property,
                                   lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

void *
lxb_css_property_column_gap_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_column_gap_t));
}

void *
lxb_css_property_column_gap_destroy(lxb_css_memory_t *memory,
                                    void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_column_gap_serialize(const void *property,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* Gap: CSS Gaps 1 §2.2, `<'row-gap'> <'column-gap'>?`. */

void *
lxb_css_property_gap_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_gap_t));
}

void *
lxb_css_property_gap_destroy(lxb_css_memory_t *memory,
                             void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_gap_serialize(const void *property,
                               lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_gap_t *gap = property;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    status = lxb_css_value_length_percentage_sr(&gap->row, cb, ctx);
    if (status != LXB_STATUS_OK || gap->column.type == LXB_CSS_VALUE__UNDEF) {
        return status;
    }

    lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

    return lxb_css_value_length_percentage_sr(&gap->column, cb, ctx);
}

/* §2.2: "If <'column-gap'> is omitted, it's set to the same value as <'row-gap'>." `index` 0 is row-gap. */
LXB_API void *
lxb_css_property_gap_longhand(lxb_css_memory_t *memory, const void *style, size_t index)
{
    const lxb_css_property_gap_t *gap = style;
    lxb_css_property_row_gap_t *one = lxb_css_property_row_gap_create(memory);

    DCHECK(index < 2, "the gap shorthand was asked for a third longhand");

    if (one != NULL) {
        *one = (index == 0 || gap->column.type == LXB_CSS_VALUE__UNDEF) ? gap->row : gap->column;
    }

    return one;
}

/* The two gaps as CSSOM §6.7.2's shortest `gap`, the column omitted when it equals the row. Chrome 155 writes
   an `initial` longhand beside any value that is no other CSS-wide keyword (`row-gap: initial; column-gap: 1px`
   reads back `gap: initial 1px`), though no `gap` value sets that pair; the other CSS-wide keywords compose
   only when both longhands hold the same one, as for every shorthand. */
LXB_API lxb_status_t
lxb_css_property_gap_compose(lxb_css_memory_t *memory, const void *const *values, void **out)
{
    const lxb_css_property_row_gap_t *row = values[0];
    const lxb_css_property_column_gap_t *column = values[1];
    lxb_css_property_gap_t *gap;

    *out = NULL;

    if (row->type != column->type
        && ((row->type != LXB_CSS_VALUE_INITIAL && lxb_css_property_value_is_wide(row->type))
            || (column->type != LXB_CSS_VALUE_INITIAL && lxb_css_property_value_is_wide(column->type))))
    {
        return LXB_STATUS_OK;
    }

    gap = lxb_css_property_gap_create(memory);
    if (gap == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    gap->row = *row;
    gap->column = *column;

    if (lxb_css_property_length_percentage_equal(&gap->row, &gap->column)) {
        gap->column.type = LXB_CSS_VALUE__UNDEF;
    }

    *out = gap;

    return LXB_STATUS_OK;
}

/* Padding-top. */

void *
lxb_css_property_padding_top_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_padding_top_t));
}

void *
lxb_css_property_padding_top_destroy(lxb_css_memory_t *memory,
                                     void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_padding_top_serialize(const void *property,
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* Padding-right. */

void *
lxb_css_property_padding_right_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_padding_right_t));
}

void *
lxb_css_property_padding_right_destroy(lxb_css_memory_t *memory,
                                       void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_padding_right_serialize(const void *property,
                                         lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* Padding-bottom. */

void *
lxb_css_property_padding_bottom_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_padding_bottom_t));
}

void *
lxb_css_property_padding_bottom_destroy(lxb_css_memory_t *memory,
                                        void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_padding_bottom_serialize(const void *property,
                                          lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* Padding-left. */

void *
lxb_css_property_padding_left_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_padding_left_t));
}

void *
lxb_css_property_padding_left_destroy(lxb_css_memory_t *memory,
                                      void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_padding_left_serialize(const void *property,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* css-logical-1's margin-block-start, a `<'margin-top'>`. */

void *
lxb_css_property_margin_block_start_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_margin_block_start_t));
}

void *
lxb_css_property_margin_block_start_destroy(lxb_css_memory_t *memory,
                                            void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_margin_block_start_serialize(const void *property,
                                              lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* css-logical-1's margin-block-end, a `<'margin-top'>`. */

void *
lxb_css_property_margin_block_end_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_margin_block_end_t));
}

void *
lxb_css_property_margin_block_end_destroy(lxb_css_memory_t *memory,
                                          void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_margin_block_end_serialize(const void *property,
                                            lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* css-logical-1's margin-inline-start, a `<'margin-top'>`. */

void *
lxb_css_property_margin_inline_start_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_margin_inline_start_t));
}

void *
lxb_css_property_margin_inline_start_destroy(lxb_css_memory_t *memory,
                                             void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_margin_inline_start_serialize(const void *property,
                                               lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* css-logical-1's margin-inline-end, a `<'margin-top'>`. */

void *
lxb_css_property_margin_inline_end_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_margin_inline_end_t));
}

void *
lxb_css_property_margin_inline_end_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_margin_inline_end_serialize(const void *property,
                                             lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* css-logical-1's padding-block-start, a `<'padding-top'>`. */

void *
lxb_css_property_padding_block_start_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_padding_block_start_t));
}

void *
lxb_css_property_padding_block_start_destroy(lxb_css_memory_t *memory,
                                             void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_padding_block_start_serialize(const void *property,
                                               lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* css-logical-1's padding-block-end, a `<'padding-top'>`. */

void *
lxb_css_property_padding_block_end_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_padding_block_end_t));
}

void *
lxb_css_property_padding_block_end_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_padding_block_end_serialize(const void *property,
                                             lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* css-logical-1's padding-inline-start, a `<'padding-top'>`. */

void *
lxb_css_property_padding_inline_start_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_padding_inline_start_t));
}

void *
lxb_css_property_padding_inline_start_destroy(lxb_css_memory_t *memory,
                                              void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_padding_inline_start_serialize(const void *property,
                                                lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* css-logical-1's padding-inline-end, a `<'padding-top'>`. */

void *
lxb_css_property_padding_inline_end_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_padding_inline_end_t));
}

void *
lxb_css_property_padding_inline_end_destroy(lxb_css_memory_t *memory,
                                            void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_padding_inline_end_serialize(const void *property,
                                              lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(property, cb, ctx);
}

/* Border. */

void *
lxb_css_property_border_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_border_t));
}

void *
lxb_css_property_border_destroy(lxb_css_memory_t *memory,
                                void *property, bool self_destroy)
{
    if (property != NULL) {
        lxb_css_value_color_destroy(memory->mraw, &((lxb_css_property_border_t *) property)->color);
    }
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_border_serialize(const void *property,
                                  lexbor_serialize_cb_f cb, void *ctx)
{
    bool ws_print;
    lxb_status_t status;
    const lxb_css_property_border_t *border = property;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    ws_print = false;

    if (border->width.type != LXB_CSS_VALUE__UNDEF) {
        status = lxb_css_value_length_type_sr(&border->width, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        ws_print = true;
    }

    if (border->style != LXB_CSS_VALUE__UNDEF) {
        if (ws_print) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        status = lxb_css_value_serialize(border->style, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        ws_print = true;
    }

    if (border->color.type != LXB_CSS_VALUE__UNDEF) {
        if (ws_print) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        return lxb_css_value_color_serialize(&border->color, cb, ctx);
    }

    return LXB_STATUS_OK;
}

/* Border-top. */

void *
lxb_css_property_border_top_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_border_top_t));
}

void *
lxb_css_property_border_top_destroy(lxb_css_memory_t *memory,
                                    void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_border_top_serialize(const void *property,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_border_serialize(property, cb, ctx);
}

/* Border-right. */

void *
lxb_css_property_border_right_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_border_right_t));
}

void *
lxb_css_property_border_right_destroy(lxb_css_memory_t *memory,
                                      void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_border_right_serialize(const void *property,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_border_serialize(property, cb, ctx);
}

/* Border-bottom. */

void *
lxb_css_property_border_bottom_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_border_bottom_t));
}

void *
lxb_css_property_border_bottom_destroy(lxb_css_memory_t *memory,
                                       void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_border_bottom_serialize(const void *property,
                                         lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_border_serialize(property, cb, ctx);
}

/* Border-left. */

void *
lxb_css_property_border_left_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_border_left_t));
}

void *
lxb_css_property_border_left_destroy(lxb_css_memory_t *memory,
                                     void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_border_left_serialize(const void *property,
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_border_serialize(property, cb, ctx);
}

void *
lxb_css_property_border_top_color_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_border_top_color_t));
}

void *
lxb_css_property_border_top_color_destroy(lxb_css_memory_t *memory,
                                          void *style, bool self_destroy)
{
    lxb_css_value_color_destroy(memory->mraw, style);
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_border_top_color_serialize(const void *style,
                                            lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_color_serialize(style, cb, ctx);
}

void *
lxb_css_property_border_right_color_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_border_right_color_t));
}

void *
lxb_css_property_border_right_color_destroy(lxb_css_memory_t *memory,
                                            void *style, bool self_destroy)
{
    lxb_css_value_color_destroy(memory->mraw, style);
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_border_right_color_serialize(const void *style,
                                              lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_color_serialize(style, cb, ctx);
}

void *
lxb_css_property_border_bottom_color_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_border_bottom_color_t));
}

void *
lxb_css_property_border_bottom_color_destroy(lxb_css_memory_t *memory,
                                             void *style, bool self_destroy)
{
    lxb_css_value_color_destroy(memory->mraw, style);
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_border_bottom_color_serialize(const void *style,
                                               lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_color_serialize(style, cb, ctx);
}

void *
lxb_css_property_border_left_color_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_border_left_color_t));
}

void *
lxb_css_property_border_left_color_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy)
{
    lxb_css_value_color_destroy(memory->mraw, style);
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_border_left_color_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_color_serialize(style, cb, ctx);
}

/* Outline-color. */

LXB_API void *
lxb_css_property_outline_color_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_outline_color_t));
}

LXB_API void *
lxb_css_property_outline_color_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy)
{
    lxb_css_value_color_destroy(memory->mraw, style);
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_outline_color_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_color_serialize(style, cb, ctx);
}

/* Outline-width. */

LXB_API void *
lxb_css_property_outline_width_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_outline_width_t));
}

LXB_API void *
lxb_css_property_outline_width_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_outline_width_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_type_sr(style, cb, ctx);
}

/* Outline-offset. */

LXB_API void *
lxb_css_property_outline_offset_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_outline_offset_t));
}

LXB_API void *
lxb_css_property_outline_offset_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_outline_offset_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_type_sr(style, cb, ctx);
}

/* Border-radius: css-backgrounds-3 §4.1 "Curve Radii: the border-radius properties". */


/* CSSOM §6.7.2 "Serializing CSS Values": a longhand's vertical radius is omitted when it equals the horizontal,
   which the grammar would copy it from. */
static lxb_status_t
lxb_css_property_radius_corner_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_border_radius_corner_t *c = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    status = lxb_css_value_length_percentage_sr(&c->h, cb, ctx);
    if (status != LXB_STATUS_OK || lxb_css_property_value_is_wide(c->h.type)
        || lxb_css_property_length_percentage_equal(&c->h, &c->v))
    {
        return status;
    }

    lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

    return lxb_css_value_length_percentage_sr(&c->v, cb, ctx);
}

void *
lxb_css_property_border_top_left_radius_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_border_top_left_radius_t));
}

void *
lxb_css_property_border_top_left_radius_destroy(lxb_css_memory_t *memory,
                                                void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_border_top_left_radius_serialize(const void *style,
                                                  lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_radius_corner_serialize(style, cb, ctx);
}

void *
lxb_css_property_border_top_right_radius_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_border_top_right_radius_t));
}

void *
lxb_css_property_border_top_right_radius_destroy(lxb_css_memory_t *memory,
                                                 void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_border_top_right_radius_serialize(const void *style,
                                                   lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_radius_corner_serialize(style, cb, ctx);
}

void *
lxb_css_property_border_bottom_right_radius_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_border_bottom_right_radius_t));
}

void *
lxb_css_property_border_bottom_right_radius_destroy(lxb_css_memory_t *memory,
                                                    void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_border_bottom_right_radius_serialize(const void *style,
                                                      lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_radius_corner_serialize(style, cb, ctx);
}

void *
lxb_css_property_border_bottom_left_radius_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_border_bottom_left_radius_t));
}

void *
lxb_css_property_border_bottom_left_radius_destroy(lxb_css_memory_t *memory,
                                                   void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_border_bottom_left_radius_serialize(const void *style,
                                                     lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_radius_corner_serialize(style, cb, ctx);
}

void *
lxb_css_property_border_radius_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_border_radius_t));
}

void *
lxb_css_property_border_radius_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

/* One axis of the shorthand, shortest first as css-backgrounds-3 §4.1's omission rule reads it back: the
   bottom-left is dropped when it equals the top-right, then the bottom-right when it equals the top-left, then
   the top-right when it equals the top-left. */
static lxb_status_t
lxb_css_property_radius_axis_serialize(const lxb_css_value_length_percentage_t r[4],
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    size_t i, n = 4;
    lxb_status_t status = LXB_STATUS_OK;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    if (lxb_css_property_length_percentage_equal(&r[3], &r[1])) {
        n = 3;

        if (lxb_css_property_length_percentage_equal(&r[2], &r[0])) {
            n = 2;

            if (lxb_css_property_length_percentage_equal(&r[1], &r[0])) {
                n = 1;
            }
        }
    }

    for (i = 0; i < n; i++) {
        if (i != 0) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        status = lxb_css_value_length_percentage_sr(&r[i], cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    return status;
}

/* The vertical radii and their slash are omitted when they equal the horizontal ones, which "If there is no
   slash, then the values set the radii in both axes equally" would copy them from. */
lxb_status_t
lxb_css_property_border_radius_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx)
{
    size_t i;
    lxb_status_t status;
    const lxb_css_property_border_radius_t *br = style;

    static const lexbor_str_t str_slash = lexbor_str(" / ");

    if (lxb_css_property_value_is_wide(br->h[0].type)) {
        return lxb_css_value_serialize(br->h[0].type, cb, ctx);
    }

    status = lxb_css_property_radius_axis_serialize(br->h, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    for (i = 0; i < 4; i++) {
        if (!lxb_css_property_length_percentage_equal(&br->h[i], &br->v[i])) {
            break;
        }
    }

    if (i == 4) {
        return LXB_STATUS_OK;
    }

    lexbor_serialize_write(cb, str_slash.data, str_slash.length, ctx, status);

    return lxb_css_property_radius_axis_serialize(br->v, cb, ctx);
}

void *
lxb_css_property_border_radius_longhand(lxb_css_memory_t *memory, const void *style,
                                        size_t index)
{
    const lxb_css_property_border_radius_t *br = style;
    lxb_css_property_border_radius_corner_t *c;

    c = lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_border_radius_corner_t));
    if (c != NULL) {
        c->h = br->h[index];
        c->v = br->v[index];
    }

    return c;
}

/* A CSS-wide keyword is the shorthand's whole value, so it composes only when all four corners hold the same
   one; mixed with radii it has no shorthand spelling. */
lxb_status_t
lxb_css_property_border_radius_compose(lxb_css_memory_t *memory,
                                       const void *const *values, void **out)
{
    size_t i;
    size_t globals = 0;
    const lxb_css_property_border_radius_corner_t *c;
    lxb_css_property_border_radius_t *br;

    *out = NULL;

    for (i = 0; i < 4; i++) {
        c = values[i];
        globals += lxb_css_property_value_is_wide(c->h.type);
    }

    if (globals != 0) {
        for (i = 1; i < 4; i++) {
            c = values[i];
            if (c->h.type != ((const lxb_css_property_border_radius_corner_t *) values[0])->h.type) {
                return LXB_STATUS_OK;
            }
        }
    }

    br = lxb_css_property_border_radius_create(memory);
    if (br == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    for (i = 0; i < 4; i++) {
        c = values[i];
        br->h[i] = c->h;
        br->v[i] = c->v;
    }

    *out = br;

    return LXB_STATUS_OK;
}

void *
lxb_css_property_background_color_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_background_color_t));
}

void *
lxb_css_property_background_color_destroy(lxb_css_memory_t *memory,
                                          void *style, bool self_destroy)
{
    lxb_css_value_color_destroy(memory->mraw, style);
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_background_color_serialize(const void *style,
                                            lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_color_serialize(style, cb, ctx);
}

/* Color. */

void *
lxb_css_property_color_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_color_t));
}

void *
lxb_css_property_color_destroy(lxb_css_memory_t *memory,
                               void *property, bool self_destroy)
{
    lxb_css_value_color_destroy(memory->mraw, property);
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_color_serialize(const void *property,
                                 lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_color_serialize(property, cb, ctx);
}

void *
lxb_css_property_opacity_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_opacity_t));
}

void *
lxb_css_property_opacity_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_opacity_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_percentage_sr(style, cb, ctx);
}

void *
lxb_css_property_position_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_position_t));
}

void *
lxb_css_property_position_destroy(lxb_css_memory_t *memory,
                                  void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_position_serialize(const void *style,
                                    lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_position_t *position = style;

    return lxb_css_value_serialize(position->type, cb, ctx);
}

void *
lxb_css_property_top_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_top_t));
}

void *
lxb_css_property_top_destroy(lxb_css_memory_t *memory,
                             void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_top_serialize(const void *style,
                               lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(style, cb, ctx);
}

void *
lxb_css_property_right_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_right_t));
}

void *
lxb_css_property_right_destroy(lxb_css_memory_t *memory,
                               void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_right_serialize(const void *style,
                                 lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_top_serialize(style, cb, ctx);
}

void *
lxb_css_property_bottom_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_bottom_t));
}

void *
lxb_css_property_bottom_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_bottom_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_top_serialize(style, cb, ctx);
}

void *
lxb_css_property_left_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_left_t));
}

void *
lxb_css_property_left_destroy(lxb_css_memory_t *memory,
                              void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_left_serialize(const void *style,
                                lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_top_serialize(style, cb, ctx);
}

void *
lxb_css_property_inset_block_start_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_inset_block_start_t));
}

void *
lxb_css_property_inset_block_start_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_inset_block_start_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_top_serialize(style, cb, ctx);
}

void *
lxb_css_property_inset_inline_start_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_inset_inline_start_t));
}

void *
lxb_css_property_inset_inline_start_destroy(lxb_css_memory_t *memory,
                                            void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_inset_inline_start_serialize(const void *style,
                                              lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_top_serialize(style, cb, ctx);
}

void *
lxb_css_property_inset_block_end_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_inset_block_end_t));
}

void *
lxb_css_property_inset_block_end_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_inset_block_end_serialize(const void *style,
                                           lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_top_serialize(style, cb, ctx);
}

void *
lxb_css_property_inset_inline_end_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_inset_inline_end_t));
}

void *
lxb_css_property_inset_inline_end_destroy(lxb_css_memory_t *memory,
                                          void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_inset_inline_end_serialize(const void *style,
                                            lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_top_serialize(style, cb, ctx);
}

/* Column-width, column-count, column-height and columns: css-multicol-2 §4. */

void *
lxb_css_property_column_width_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_column_width_t));
}

void *
lxb_css_property_column_width_destroy(lxb_css_memory_t *memory, void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_column_width_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_type_sr(property, cb, ctx);
}

void *
lxb_css_property__webkit_box_flex_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property__webkit_box_flex_t));
}

void *
lxb_css_property__webkit_box_flex_destroy(lxb_css_memory_t *memory, void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property__webkit_box_flex_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_type_sr(property, cb, ctx);
}

void *
lxb_css_property__webkit_box_ordinal_group_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property__webkit_box_ordinal_group_t));
}

void *
lxb_css_property__webkit_box_ordinal_group_destroy(lxb_css_memory_t *memory, void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property__webkit_box_ordinal_group_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_integer_type_sr(property, cb, ctx);
}

void *
lxb_css_property__webkit_line_clamp_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property__webkit_line_clamp_t));
}

void *
lxb_css_property__webkit_line_clamp_destroy(lxb_css_memory_t *memory, void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property__webkit_line_clamp_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_integer_type_sr(property, cb, ctx);
}

void *
lxb_css_property_column_count_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_column_count_t));
}

void *
lxb_css_property_column_count_destroy(lxb_css_memory_t *memory, void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_column_count_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_integer_type_sr(property, cb, ctx);
}

void *
lxb_css_property_column_height_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_column_height_t));
}

void *
lxb_css_property_column_height_destroy(lxb_css_memory_t *memory, void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

lxb_status_t
lxb_css_property_column_height_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_type_sr(property, cb, ctx);
}

void *
lxb_css_property_columns_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_columns_t));
}

void *
lxb_css_property_columns_destroy(lxb_css_memory_t *memory, void *property, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, property, self_destroy);
}

/* `[ <'column-width'> || <'column-count'> ] [ / <'column-height'> ]?`, each component that is `auto` omitted. */
lxb_status_t
lxb_css_property_columns_serialize(const void *property, lexbor_serialize_cb_f cb, void *ctx)
{
    static const lexbor_str_t str_ws = lexbor_str(" ");
    static const lexbor_str_t str_height = lexbor_str(" / ");
    const lxb_css_property_columns_t *columns = property;
    bool width = columns->width.type != LXB_CSS_VALUE_AUTO;
    lxb_status_t status;

    if (width || columns->count.type == LXB_CSS_VALUE_AUTO) {
        status = lxb_css_value_length_type_sr(&columns->width, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    if (columns->count.type != LXB_CSS_VALUE_AUTO && columns->count.type != LXB_CSS_VALUE__UNDEF) {
        if (width) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        status = lxb_css_value_integer_type_sr(&columns->count, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    if (columns->height.type != LXB_CSS_VALUE_AUTO && columns->height.type != LXB_CSS_VALUE__UNDEF) {
        lexbor_serialize_write(cb, str_height.data, str_height.length, ctx, status);

        return lxb_css_value_length_type_sr(&columns->height, cb, ctx);
    }

    return LXB_STATUS_OK;
}

LXB_API void *
lxb_css_property_columns_longhand(lxb_css_memory_t *memory, const void *style, size_t index)
{
    const lxb_css_property_columns_t *columns = style;
    bool wide = lxb_css_property_value_is_wide(columns->width.type)
                && columns->count.type == LXB_CSS_VALUE__UNDEF;
    lxb_css_property_column_width_t *width;
    lxb_css_property_column_count_t *count;
    lxb_css_property__keyword_t *wrap;

    DCHECK(index < 4, "the columns shorthand was asked for a fifth longhand");

    switch (index) {
        case 1:
            count = lxb_css_property_column_count_create(memory);
            if (count != NULL) {
                *count = columns->count;
                if (wide) {
                    count->type = columns->width.type;
                }
            }
            return count;

        case 3:
            wrap = lxb_css_property__keyword_create(memory);
            if (wrap != NULL) {
                wrap->type = wide ? columns->width.type : LXB_CSS_VALUE_AUTO;
            }
            return wrap;

        default:
            width = lxb_css_property_column_width_create(memory);
            if (width != NULL) {
                *width = index == 0 || wide ? columns->width : columns->height;
            }
            return width;
    }
}

/* Chrome 159.0.8154.112 writes `columns` whatever `column-wrap` holds beside it, and an `initial` longhand beside
   others that are no CSS-wide keyword (`columns: 2; column-width: initial` reads back `initial 2`), as it does for
   `gap`; any other CSS-wide keyword composes only when every longhand holds it. */
LXB_API lxb_status_t
lxb_css_property_columns_compose(lxb_css_memory_t *memory, const void *const *values, void **out)
{
    const lxb_css_property_column_width_t *width = values[0];
    const lxb_css_property_column_count_t *count = values[1];
    const lxb_css_property_column_height_t *height = values[2];
    const lxb_css_property__keyword_t *wrap = values[3];
    const lxb_css_value_type_t types[4] = { width->type, count->type, height->type, wrap->type };
    lxb_css_property_columns_t *columns;
    bool same = true, wide = false;
    size_t i;

    *out = NULL;

    for (i = 0; i < 4; i++) {
        same = same && types[i] == types[0];
        wide = wide || (types[i] != LXB_CSS_VALUE_INITIAL && lxb_css_property_value_is_wide(types[i]));
    }

    if (wide && !same) {
        return LXB_STATUS_OK;
    }

    columns = lxb_css_property_columns_create(memory);
    if (columns == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    columns->width = *width;
    if (!same || !lxb_css_property_value_is_wide(types[0])) {
        columns->count = *count;
        columns->height = *height;
    }

    *out = columns;

    return LXB_STATUS_OK;
}

/* Text-justify. */

LXB_API void *
lxb_css_property_text_justify_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_text_justify_t));
}

LXB_API void *
lxb_css_property_text_justify_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_text_justify_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_text_justify_t *tj = style;

    return lxb_css_value_serialize(tj->type, cb, ctx);
}

/* Text-indent. */

LXB_API void *
lxb_css_property_text_indent_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_text_indent_t));
}

LXB_API void *
lxb_css_property_text_indent_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_text_indent_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_text_indent_t *ti = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    if (ti->type == LXB_CSS_VALUE__LENGTH) {
        status = lxb_css_value_length_percentage_sr(&ti->length, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }
    else if (ti->type != LXB_CSS_VALUE__UNDEF) {
        status = lxb_css_value_serialize(ti->type, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    if (ti->hanging != LXB_CSS_VALUE__UNDEF) {
        lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

        status = lxb_css_value_serialize(ti->hanging, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    if (ti->each_line != LXB_CSS_VALUE__UNDEF) {
        lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

        return lxb_css_value_serialize(ti->each_line, cb, ctx);
    }

    return LXB_STATUS_OK;
}

/* White-space. */

LXB_API void *
lxb_css_property_white_space_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_white_space_t));
}

LXB_API void *
lxb_css_property_white_space_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_white_space_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    lxb_css_value_type_t type;
    const lxb_css_property_white_space_t *ws = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    if (lxb_css_property_value_is_wide(ws->collapse)) {
        return lxb_css_value_serialize(ws->collapse, cb, ctx);
    }

    if (ws->wrap == LXB_CSS_VALUE_NOWRAP) {
        type = ws->collapse == LXB_CSS_VALUE_COLLAPSE ? LXB_CSS_WHITE_SPACE_NOWRAP
             : ws->collapse == LXB_CSS_VALUE_PRESERVE ? LXB_CSS_WHITE_SPACE_PRE
                                                      : LXB_CSS_VALUE__UNDEF;
    }
    else {
        type = ws->collapse == LXB_CSS_VALUE_COLLAPSE ? LXB_CSS_WHITE_SPACE_NORMAL
             : ws->collapse == LXB_CSS_VALUE_PRESERVE ? LXB_CSS_WHITE_SPACE_PRE_WRAP
             : ws->collapse == LXB_CSS_VALUE_PRESERVE_BREAKS ? LXB_CSS_WHITE_SPACE_PRE_LINE
                                                             : LXB_CSS_WHITE_SPACE_BREAK_SPACES;
    }

    if (type != LXB_CSS_VALUE__UNDEF) {
        return lxb_css_value_serialize(type, cb, ctx);
    }

    status = lxb_css_value_serialize(ws->collapse, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

    return lxb_css_value_serialize(ws->wrap, cb, ctx);
}

/* A keyword row's value holding `type`. */
static void *
lxb_css_property_keyword_of(lxb_css_memory_t *memory, lxb_css_value_type_t type)
{
    lxb_css_property__keyword_t *k = lxb_css_property__keyword_create(memory);

    if (k != NULL) {
        k->type = type;
    }

    return k;
}

LXB_API void *
lxb_css_property_white_space_longhand(lxb_css_memory_t *memory,
                                      const void *style, size_t index)
{
    const lxb_css_property_white_space_t *ws = style;

    return lxb_css_property_keyword_of(memory, index == 0 ? ws->collapse
                                                          : ws->wrap);
}

LXB_API lxb_status_t
lxb_css_property_white_space_compose(lxb_css_memory_t *memory,
                                     const void *const *values, void **out)
{
    const lxb_css_property__keyword_t *collapse = values[0];
    const lxb_css_property__keyword_t *wrap = values[1];
    lxb_css_property_white_space_t *ws;

    *out = NULL;

    if (!lxb_css_property_values_compose(collapse->type, wrap->type)) {
        return LXB_STATUS_OK;
    }

    ws = lxb_css_property_white_space_create(memory);
    if (ws == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    ws->collapse = collapse->type;
    ws->wrap = wrap->type;
    *out = ws;

    return LXB_STATUS_OK;
}

/* Text-wrap. */

LXB_API void *
lxb_css_property_text_wrap_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_text_wrap_t));
}

LXB_API void *
lxb_css_property_text_wrap_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_text_wrap_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_text_wrap_t *tw = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    if (lxb_css_property_value_is_wide(tw->mode)
        || tw->style == LXB_CSS_VALUE_AUTO)
    {
        return lxb_css_value_serialize(tw->mode, cb, ctx);
    }

    if (tw->mode != LXB_CSS_VALUE_WRAP) {
        status = lxb_css_value_serialize(tw->mode, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
    }

    return lxb_css_value_serialize(tw->style, cb, ctx);
}

LXB_API void *
lxb_css_property_text_wrap_longhand(lxb_css_memory_t *memory,
                                    const void *style, size_t index)
{
    const lxb_css_property_text_wrap_t *tw = style;

    return lxb_css_property_keyword_of(memory, index == 0 ? tw->mode
                                                          : tw->style);
}

LXB_API lxb_status_t
lxb_css_property_text_wrap_compose(lxb_css_memory_t *memory,
                                   const void *const *values, void **out)
{
    const lxb_css_property__keyword_t *mode = values[0];
    const lxb_css_property__keyword_t *wrap_style = values[1];
    lxb_css_property_text_wrap_t *tw;

    *out = NULL;

    if (!lxb_css_property_values_compose(mode->type, wrap_style->type)) {
        return LXB_STATUS_OK;
    }

    tw = lxb_css_property_text_wrap_create(memory);
    if (tw == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    tw->mode = mode->type;
    tw->style = wrap_style->type;
    *out = tw;

    return LXB_STATUS_OK;
}

/* Tab-size. */

LXB_API void *
lxb_css_property_tab_size_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_tab_size_t));
}

LXB_API void *
lxb_css_property_tab_size_destroy(lxb_css_memory_t *memory,
                                  void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_tab_size_serialize(const void *style,
                                    lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_length_sr(style, cb, ctx);
}

/* Word-break. */

LXB_API void *
lxb_css_property_word_break_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_word_break_t));
}

LXB_API void *
lxb_css_property_word_break_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_word_break_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_word_break_t *wb = style;

    return lxb_css_value_serialize(wb->type, cb, ctx);
}

/* Line-break. */

LXB_API void *
lxb_css_property_line_break_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_line_break_t));
}

LXB_API void *
lxb_css_property_line_break_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_line_break_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_line_break_t *lb = style;

    return lxb_css_value_serialize(lb->type, cb, ctx);
}

/* Hyphens. */

LXB_API void *
lxb_css_property_hyphens_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_hyphens_t));
}

LXB_API void *
lxb_css_property_hyphens_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_hyphens_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_hyphens_t *hpns = style;

    return lxb_css_value_serialize(hpns->type, cb, ctx);
}

/* Overflow-wrap. */

LXB_API void *
lxb_css_property_overflow_wrap_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_overflow_wrap_t));
}

LXB_API void *
lxb_css_property_overflow_wrap_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_overflow_wrap_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_overflow_wrap_t *ow = style;

    return lxb_css_value_serialize(ow->type, cb, ctx);
}

/* Word-spacing. */

LXB_API void *
lxb_css_property_word_spacing_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_word_spacing_t));
}

LXB_API void *
lxb_css_property_word_spacing_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_word_spacing_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(style, cb, ctx);
}

/* Letter-spacing. */

LXB_API void *
lxb_css_property_letter_spacing_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_letter_spacing_t));
}

LXB_API void *
lxb_css_property_letter_spacing_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_letter_spacing_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(style, cb, ctx);
}

/* Hanging-punctuation. */

LXB_API void *
lxb_css_property_hanging_punctuation_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_hanging_punctuation_t));
}

LXB_API void *
lxb_css_property_hanging_punctuation_destroy(lxb_css_memory_t *memory,
                                             void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_hanging_punctuation_serialize(const void *style,
                                               lexbor_serialize_cb_f cb, void *ctx)
{
    bool ws_print;
    lxb_status_t status;
    const lxb_css_property_hanging_punctuation_t *hp = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    ws_print = false;

    if (hp->type_first != LXB_CSS_VALUE__UNDEF) {
        status = lxb_css_value_serialize(hp->type_first, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        ws_print = true;
    }

    if (hp->force_allow != LXB_CSS_VALUE__UNDEF) {
        if (ws_print) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        status = lxb_css_value_serialize(hp->force_allow, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        ws_print = true;
    }

    if (hp->last != LXB_CSS_VALUE__UNDEF) {
        if (ws_print) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        return lxb_css_value_serialize(hp->last, cb, ctx);
    }

    return LXB_STATUS_OK;
}

/* Font-family. */

void *
lxb_css_property_font_family_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_font_family_t));
}

void *
lxb_css_property_font_family_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy)
{
    lxb_css_property_font_family_t *ff = style;
    lxb_css_property_family_name_t *name, *next;

    name = ff->first;

    while (name != NULL) {
        next = name->next;

        if (!name->generic) {
            (void) lexbor_str_destroy(&name->u.str, memory->mraw, false);
        }

        lexbor_mraw_free(memory->mraw, name);

        name = next;
    }

    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_font_family_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_font_family_t *ff = style;
    const lxb_css_property_family_name_t *name;

    static const lexbor_str_t str_comma = lexbor_str(", ");

    name = ff->first;

    while (name != NULL) {
        if (name->generic) {
            status = lxb_css_value_serialize(name->u.type, cb, ctx);
        }
        else {
            status = lxb_css_syntax_ident_or_string_serialize(name->u.str.data,
                                                              name->u.str.length,
                                                              cb, ctx);
        }

        if (status != LXB_STATUS_OK) {
            return status;
        }

        name = name->next;

        if (name != NULL) {
            lexbor_serialize_write(cb, str_comma.data, str_comma.length,
                                   ctx, status);
        }
    }

    return LXB_STATUS_OK;
}

/* Font-weight. */

void *
lxb_css_property_font_weight_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_font_weight_t));
}

void *
lxb_css_property_font_weight_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_font_weight_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_type_sr(style, cb, ctx);
}

/* Font-stretch. */

void *
lxb_css_property_font_stretch_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_font_stretch_t));
}

void *
lxb_css_property_font_stretch_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_font_stretch_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_percentage_type_sr(style, cb, ctx);
}

/* Font-style. */

void *
lxb_css_property_font_style_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_font_style_t));
}

void *
lxb_css_property_font_style_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_font_style_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_font_style_t *fs = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    status = lxb_css_value_serialize(fs->type, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    if (fs->angle.unit != (lxb_css_unit_angle_t) LXB_CSS_UNIT__UNDEF) {
        lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

        status = lxb_css_value_angle_sr(&fs->angle, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    return LXB_STATUS_OK;
}

/* Font-size. */

LXB_API void *
lxb_css_property_font_size_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_font_size_t));
}

LXB_API void *
lxb_css_property_font_size_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_font_size_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_type_sr(style, cb, ctx);
}

/* Flex-direction. */

LXB_API void *
lxb_css_property_flex_direction_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_flex_direction_t));
}

LXB_API void *
lxb_css_property_flex_direction_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_flex_direction_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_flex_direction_t *fd = style;

    return lxb_css_value_serialize(fd->type, cb, ctx);
}

/* Flex-wrap. */

LXB_API void *
lxb_css_property_flex_wrap_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_flex_wrap_t));
}

LXB_API void *
lxb_css_property_flex_wrap_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_flex_wrap_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_flex_wrap_t *fw = style;

    return lxb_css_value_serialize(fw->type, cb, ctx);
}

/* Flex-flow. */

LXB_API void *
lxb_css_property_flex_flow_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_flex_flow_t));
}

LXB_API void *
lxb_css_property_flex_flow_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

/* CSSOM §6.7.2 "Serializing CSS Values": a term at its longhand's initial value is omitted, and `flex-direction`
   is kept when both are, since the value cannot be empty. */
LXB_API lxb_status_t
lxb_css_property_flex_flow_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_flex_flow_t *ff = style;
    bool direction, wrap;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    if (lxb_css_property_value_is_wide(ff->type_direction)) {
        return lxb_css_value_serialize(ff->type_direction, cb, ctx);
    }

    wrap = ff->wrap != LXB_CSS_FLEX_WRAP_NOWRAP;
    direction = ff->type_direction != LXB_CSS_FLEX_DIRECTION_ROW || !wrap;

    if (direction) {
        status = lxb_css_value_serialize(ff->type_direction, cb, ctx);
        if (status != LXB_STATUS_OK || !wrap) {
            return status;
        }

        lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
    }

    return lxb_css_value_serialize(ff->wrap, cb, ctx);
}

LXB_API void *
lxb_css_property_flex_flow_longhand(lxb_css_memory_t *memory, const void *style,
                                    size_t index)
{
    const lxb_css_property_flex_flow_t *ff = style;
    lxb_css_property_flex_direction_t *fd;
    lxb_css_property_flex_wrap_t *fw;

    if (index == 0) {
        fd = lxb_css_property_flex_direction_create(memory);
        if (fd != NULL) {
            fd->type = ff->type_direction;
        }

        return fd;
    }

    fw = lxb_css_property_flex_wrap_create(memory);
    if (fw != NULL) {
        fw->type = ff->wrap;
    }

    return fw;
}

LXB_API lxb_status_t
lxb_css_property_flex_flow_compose(lxb_css_memory_t *memory,
                                   const void *const *values, void **out)
{
    const lxb_css_property_flex_direction_t *fd = values[0];
    const lxb_css_property_flex_wrap_t *fw = values[1];
    lxb_css_property_flex_flow_t *ff;

    *out = NULL;

    if (!lxb_css_property_values_compose(fd->type, fw->type)) {
        return LXB_STATUS_OK;
    }

    ff = lxb_css_property_flex_flow_create(memory);
    if (ff == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    ff->type_direction = fd->type;
    ff->wrap = fw->type;
    *out = ff;

    return LXB_STATUS_OK;
}

/* Flex. */

LXB_API void *
lxb_css_property_flex_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_flex_t));
}

LXB_API void *
lxb_css_property_flex_destroy(lxb_css_memory_t *memory,
                              void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_flex_serialize(const void *style,
                                lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_flex_t *flex = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    if (flex->type != LXB_CSS_VALUE__UNDEF) {
        return lxb_css_value_serialize(flex->type, cb, ctx);
    }

    if (flex->grow.type != LXB_CSS_VALUE__UNDEF) {
        status = lxb_css_value_number_sr(&flex->grow.number, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        if (flex->shrink.type != LXB_CSS_VALUE__UNDEF) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

            status = lxb_css_value_number_sr(&flex->shrink.number, cb, ctx);
            if (status != LXB_STATUS_OK) {
                return status;
            }
        }
    }

    if (flex->basis.type == LXB_CSS_VALUE__UNDEF) {
        return LXB_STATUS_OK;
    }

    if (flex->grow.type != LXB_CSS_VALUE__UNDEF) {
        lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
    }

    return lxb_css_property_flex_basis_serialize(&flex->basis, cb, ctx);
}

/* Flex-grow. */

LXB_API void *
lxb_css_property_flex_grow_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_flex_grow_t));
}

LXB_API void *
lxb_css_property_flex_grow_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_flex_grow_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_type_sr(style, cb, ctx);
}

/* Flex-shrink. */

LXB_API void *
lxb_css_property_flex_shrink_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_flex_shrink_t));
}

LXB_API void *
lxb_css_property_flex_shrink_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_flex_shrink_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_type_sr(style, cb, ctx);
}

/* Flex-basis. */

LXB_API void *
lxb_css_property_flex_basis_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_flex_basis_t));
}

LXB_API void *
lxb_css_property_flex_basis_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_flex_basis_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_width_serialize(style, cb, ctx);
}

/* css-align-3's alignment value as CSSOM §6.7.2 "Serializing CSS Values" writes it: §4.2's Note makes
   `first baseline` `baseline`, and `legacy` precedes its position. */
static lxb_status_t
lxb_css_property_alignment_serialize(const lxb_css_property_alignment_t *a,
                                     lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    lxb_css_value_type_t prefix = LXB_CSS_VALUE__UNDEF;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    if (a->type == LXB_CSS_VALUE_BASELINE && a->baseline == LXB_CSS_VALUE_LAST) {
        prefix = LXB_CSS_VALUE_LAST;
    }
    else if (a->legacy) {
        prefix = LXB_CSS_VALUE_LEGACY;
    }
    else if (a->overflow != LXB_CSS_VALUE__UNDEF) {
        prefix = a->overflow;
    }

    if (prefix != LXB_CSS_VALUE__UNDEF) {
        status = lxb_css_value_serialize(prefix, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
    }

    return lxb_css_value_serialize(a->type, cb, ctx);
}

static bool
lxb_css_property_alignment_eq(const lxb_css_property_alignment_t *a,
                              const lxb_css_property_alignment_t *b)
{
    return a->type == b->type && a->overflow == b->overflow
           && a->baseline == b->baseline && a->legacy == b->legacy;
}

/* A place-* value: the justify-* value is omitted when it equals the align-* one. */
static lxb_status_t
lxb_css_property_place_serialize(const void *style,
                                 lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_place_t *pl = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    status = lxb_css_property_alignment_serialize(&pl->align, cb, ctx);
    if (status != LXB_STATUS_OK
        || lxb_css_property_alignment_eq(&pl->align, &pl->justify))
    {
        return status;
    }

    lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

    return lxb_css_property_alignment_serialize(&pl->justify, cb, ctx);
}

static void *
lxb_css_property_place_longhand(lxb_css_memory_t *memory, const void *style,
                                size_t index)
{
    const lxb_css_property_place_t *pl = style;
    lxb_css_property_alignment_t *a;

    a = lexbor_mraw_alloc(memory->mraw, sizeof(lxb_css_property_alignment_t));
    if (a != NULL) {
        *a = (index == 0) ? pl->align : pl->justify;
    }

    return a;
}

/* Any pair of the two longhands' values is a place-* value, except a CSS-wide keyword beside anything else. */
static lxb_status_t
lxb_css_property_place_compose(lxb_css_memory_t *memory,
                               const void *const *values, void **out)
{
    const lxb_css_property_alignment_t *align = values[0];
    const lxb_css_property_alignment_t *justify = values[1];
    lxb_css_property_place_t *pl;

    *out = NULL;

    if (!lxb_css_property_values_compose(align->type, justify->type)) {
        return LXB_STATUS_OK;
    }

    pl = lexbor_mraw_alloc(memory->mraw, sizeof(lxb_css_property_place_t));
    if (pl == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    pl->align = *align;
    pl->justify = *justify;
    *out = pl;

    return LXB_STATUS_OK;
}

/* Align-content. */

LXB_API void *
lxb_css_property_align_content_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_alignment_t));
}

LXB_API void *
lxb_css_property_align_content_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_align_content_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_alignment_serialize(style, cb, ctx);
}

/* Justify-content. */

LXB_API void *
lxb_css_property_justify_content_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_alignment_t));
}

LXB_API void *
lxb_css_property_justify_content_destroy(lxb_css_memory_t *memory,
                                  void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_justify_content_serialize(const void *style,
                                    lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_alignment_serialize(style, cb, ctx);
}

/* Align-self. */

LXB_API void *
lxb_css_property_align_self_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_alignment_t));
}

LXB_API void *
lxb_css_property_align_self_destroy(lxb_css_memory_t *memory,
                             void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_align_self_serialize(const void *style,
                               lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_alignment_serialize(style, cb, ctx);
}

/* Justify-self. */

LXB_API void *
lxb_css_property_justify_self_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_alignment_t));
}

LXB_API void *
lxb_css_property_justify_self_destroy(lxb_css_memory_t *memory,
                               void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_justify_self_serialize(const void *style,
                                 lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_alignment_serialize(style, cb, ctx);
}

/* Align-items. */

LXB_API void *
lxb_css_property_align_items_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_alignment_t));
}

LXB_API void *
lxb_css_property_align_items_destroy(lxb_css_memory_t *memory,
                              void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_align_items_serialize(const void *style,
                                lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_alignment_serialize(style, cb, ctx);
}

/* Justify-items. */

LXB_API void *
lxb_css_property_justify_items_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_alignment_t));
}

LXB_API void *
lxb_css_property_justify_items_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_justify_items_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_alignment_serialize(style, cb, ctx);
}

/* Place-content. */

LXB_API void *
lxb_css_property_place_content_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_place_t));
}

LXB_API void *
lxb_css_property_place_content_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_place_content_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_place_serialize(style, cb, ctx);
}

LXB_API void *
lxb_css_property_place_content_longhand(lxb_css_memory_t *memory, const void *style,
                                 size_t index)
{
    return lxb_css_property_place_longhand(memory, style, index);
}

LXB_API lxb_status_t
lxb_css_property_place_content_compose(lxb_css_memory_t *memory,
                                const void *const *values, void **out)
{
    return lxb_css_property_place_compose(memory, values, out);
}

/* Place-self. */

LXB_API void *
lxb_css_property_place_self_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_place_t));
}

LXB_API void *
lxb_css_property_place_self_destroy(lxb_css_memory_t *memory,
                             void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_place_self_serialize(const void *style,
                               lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_place_serialize(style, cb, ctx);
}

LXB_API void *
lxb_css_property_place_self_longhand(lxb_css_memory_t *memory, const void *style,
                              size_t index)
{
    return lxb_css_property_place_longhand(memory, style, index);
}

LXB_API lxb_status_t
lxb_css_property_place_self_compose(lxb_css_memory_t *memory,
                             const void *const *values, void **out)
{
    return lxb_css_property_place_compose(memory, values, out);
}

/* Place-items. */

LXB_API void *
lxb_css_property_place_items_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_place_t));
}

LXB_API void *
lxb_css_property_place_items_destroy(lxb_css_memory_t *memory,
                              void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_place_items_serialize(const void *style,
                                lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_place_serialize(style, cb, ctx);
}

LXB_API void *
lxb_css_property_place_items_longhand(lxb_css_memory_t *memory, const void *style,
                               size_t index)
{
    return lxb_css_property_place_longhand(memory, style, index);
}

LXB_API lxb_status_t
lxb_css_property_place_items_compose(lxb_css_memory_t *memory,
                              const void *const *values, void **out)
{
    return lxb_css_property_place_compose(memory, values, out);
}

/* Dominant-baseline. */

LXB_API void *
lxb_css_property_dominant_baseline_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_dominant_baseline_t));
}

LXB_API void *
lxb_css_property_dominant_baseline_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_dominant_baseline_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_dominant_baseline_t *db = style;

    return lxb_css_value_serialize(db->type, cb, ctx);
}

/* Vertical-align. */

LXB_API void *
lxb_css_property_vertical_align_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_vertical_align_t));
}

LXB_API void *
lxb_css_property_vertical_align_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_vertical_align_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx)
{
    bool is;
    lxb_status_t status;
    const lxb_css_property_vertical_align_t *va = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    is = false;

    if (va->type != LXB_CSS_VALUE__UNDEF) {
        status = lxb_css_value_serialize(va->type, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        is = true;
    }

    if (va->alignment.type != LXB_CSS_VALUE__UNDEF) {
        if (is) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        status = lxb_css_value_serialize(va->alignment.type, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        is = true;
    }

    if (va->shift.type != LXB_CSS_VALUE__UNDEF) {
        if (is) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        status = lxb_css_value_length_percentage_sr(&va->shift, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    return LXB_STATUS_OK;
}

/* Baseline-source. */

LXB_API void *
lxb_css_property_baseline_source_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_baseline_source_t));
}

LXB_API void *
lxb_css_property_baseline_source_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_baseline_source_serialize(const void *style,
                                           lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_baseline_source_t *bs = style;

    return lxb_css_value_serialize(bs->type, cb, ctx);
}

/* Alignment-baseline. */

LXB_API void *
lxb_css_property_alignment_baseline_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_alignment_baseline_t));
}

LXB_API void *
lxb_css_property_alignment_baseline_destroy(lxb_css_memory_t *memory,
                                            void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_alignment_baseline_serialize(const void *style,
                                              lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_alignment_baseline_t *ab = style;

    return lxb_css_value_serialize(ab->type, cb, ctx);
}

/* Baseline-shift. */

LXB_API void *
lxb_css_property_baseline_shift_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_baseline_shift_t));
}

LXB_API void *
lxb_css_property_baseline_shift_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_baseline_shift_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(style, cb, ctx);
}

/* Line-height. */

LXB_API void *
lxb_css_property_line_height_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_line_height_t));
}

LXB_API void *
lxb_css_property_line_height_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_line_height_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_length_percentage_type_sr(style, cb, ctx);
}

/* Z-index. */

LXB_API void *
lxb_css_property_z_index_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_z_index_t));
}

LXB_API void *
lxb_css_property_z_index_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_z_index_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_integer_type_sr(style, cb, ctx);
}

/* Direction. */

LXB_API void *
lxb_css_property_direction_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_direction_t));
}

LXB_API void *
lxb_css_property_direction_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_direction_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_direction_t *dr = style;

    return lxb_css_value_serialize(dr->type, cb, ctx);
}

/* Unicode-bidi. */

LXB_API void *
lxb_css_property_unicode_bidi_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_unicode_bidi_t));
}

LXB_API void *
lxb_css_property_unicode_bidi_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_unicode_bidi_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_unicode_bidi_t *ub = style;

    return lxb_css_value_serialize(ub->type, cb, ctx);
}

/* Writing-mode. */

LXB_API void *
lxb_css_property_writing_mode_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_writing_mode_t));
}

LXB_API void *
lxb_css_property_writing_mode_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_writing_mode_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_writing_mode_t *wm = style;

    return lxb_css_value_serialize(wm->type, cb, ctx);
}

/* Text-orientation. */

LXB_API void *
lxb_css_property_text_orientation_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_text_orientation_t));
}

LXB_API void *
lxb_css_property_text_orientation_destroy(lxb_css_memory_t *memory,
                                          void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_text_orientation_serialize(const void *style,
                                            lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_text_orientation_t *to = style;

    return lxb_css_value_serialize(to->type, cb, ctx);
}

/* Text-combine-upright. */

LXB_API void *
lxb_css_property_text_combine_upright_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_text_combine_upright_t));
}

LXB_API void *
lxb_css_property_text_combine_upright_destroy(lxb_css_memory_t *memory,
                                              void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_text_combine_upright_serialize(const void *style,
                                                lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_text_combine_upright_t *tcu = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    if (tcu->type == LXB_CSS_TEXT_COMBINE_UPRIGHT_DIGITS) {
        status = lxb_css_value_serialize(tcu->type, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        if (tcu->digits.num != 0) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

            return lxb_css_value_integer_sr(&tcu->digits, cb, ctx);
        }

        return LXB_STATUS_OK;
    }

    return lxb_css_value_serialize(tcu->type, cb, ctx);
}

/* Overflow. */

LXB_API void *
lxb_css_property_overflow_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_overflow_t));
}

LXB_API void *
lxb_css_property_overflow_destroy(lxb_css_memory_t *memory,
                                  void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

/* CSSOM §6.7.2 "Serializing CSS Values": the second value is omitted when it equals the first, which the
   shorthand's grammar would copy it from. */
LXB_API lxb_status_t
lxb_css_property_overflow_serialize(const void *style,
                                    lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_overflow_t *of = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    status = lxb_css_value_serialize(of->x, cb, ctx);
    if (status != LXB_STATUS_OK || of->y == of->x) {
        return status;
    }

    lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

    return lxb_css_value_serialize(of->y, cb, ctx);
}

LXB_API void *
lxb_css_property_overflow_longhand(lxb_css_memory_t *memory, const void *style,
                                   size_t index)
{
    const lxb_css_property_overflow_t *of = style;
    lxb_css_property_overflow_x_t *ox;
    lxb_css_property_overflow_y_t *oy;

    if (index == 0) {
        ox = lxb_css_property_overflow_x_create(memory);
        if (ox != NULL) {
            ox->type = of->x;
        }

        return ox;
    }

    oy = lxb_css_property_overflow_y_create(memory);
    if (oy != NULL) {
        oy->type = of->y;
    }

    return oy;
}

LXB_API lxb_status_t
lxb_css_property_overflow_compose(lxb_css_memory_t *memory,
                                  const void *const *values, void **out)
{
    const lxb_css_property_overflow_x_t *ox = values[0];
    const lxb_css_property_overflow_y_t *oy = values[1];
    lxb_css_property_overflow_t *of;

    *out = NULL;

    if (!lxb_css_property_values_compose(ox->type, oy->type)) {
        return LXB_STATUS_OK;
    }

    of = lxb_css_property_overflow_create(memory);
    if (of == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    of->x = ox->type;
    of->y = oy->type;
    *out = of;

    return LXB_STATUS_OK;
}

/* Overflow-x. */

LXB_API void *
lxb_css_property_overflow_x_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_overflow_x_t));
}

LXB_API void *
lxb_css_property_overflow_x_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_overflow_x_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_overflow_x_t *ox = style;

    return lxb_css_value_serialize(ox->type, cb, ctx);
}

/* Overflow-y. */

LXB_API void *
lxb_css_property_overflow_y_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_overflow_y_t));
}

LXB_API void *
lxb_css_property_overflow_y_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_overflow_y_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_overflow_y_t *oy = style;

    return lxb_css_value_serialize(oy->type, cb, ctx);
}

/* Overflow-block. */

LXB_API void *
lxb_css_property_overflow_block_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_overflow_block_t));
}

LXB_API void *
lxb_css_property_overflow_block_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_overflow_block_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_overflow_block_t *ob = style;

    return lxb_css_value_serialize(ob->type, cb, ctx);
}

/* Overflow-inline. */

LXB_API void *
lxb_css_property_overflow_inline_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_overflow_inline_t));
}

LXB_API void *
lxb_css_property_overflow_inline_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_overflow_inline_serialize(const void *style,
                                           lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_overflow_inline_t *oi = style;

    return lxb_css_value_serialize(oi->type, cb, ctx);
}

/* Text-overflow. */

LXB_API void *
lxb_css_property_text_overflow_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_text_overflow_t));
}

LXB_API void *
lxb_css_property_text_overflow_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy)
{
    lxb_css_property_text_overflow_t *to = style;

    if (to != NULL && to->string.data != NULL) {
        (void) lexbor_str_destroy(&to->string, memory->mraw, false);
    }

    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_text_overflow_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_text_overflow_t *to = style;

    if (to->type == LXB_CSS_VALUE__STRING) {
        return lxb_css_serialize_string(to->string.data, to->string.length, cb, ctx);
    }

    return lxb_css_value_serialize(to->type, cb, ctx);
}

/* Text-decoration-line. */

LXB_API void *
lxb_css_property_text_decoration_line_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_text_decoration_line_t));
}

LXB_API void *
lxb_css_property_text_decoration_line_destroy(lxb_css_memory_t *memory,
                                              void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_text_decoration_line_serialize(const void *style,
                                                lexbor_serialize_cb_f cb, void *ctx)
{
    bool itis;
    lxb_status_t status;
    const lxb_css_property_text_decoration_line_t *tdl = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    itis = false;

    if (tdl->underline != LXB_CSS_VALUE__UNDEF) {
        status = lxb_css_value_serialize(tdl->underline, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        itis = true;
    }

    if (tdl->overline != LXB_CSS_VALUE__UNDEF) {
        if (itis) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        status = lxb_css_value_serialize(tdl->overline, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        itis = true;
    }

    if (tdl->line_through != LXB_CSS_VALUE__UNDEF) {
        if (itis) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        status = lxb_css_value_serialize(tdl->line_through, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        itis = true;
    }

    if (tdl->blink != LXB_CSS_VALUE__UNDEF) {
        if (itis) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        return lxb_css_value_serialize(tdl->blink, cb, ctx);
    }

    if (itis) {
        return LXB_STATUS_OK;
    }

    return lxb_css_value_serialize(tdl->type, cb, ctx);
}

/* Text-decoration-style. */

LXB_API void *
lxb_css_property_text_decoration_style_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_text_decoration_style_t));
}

LXB_API void *
lxb_css_property_text_decoration_style_destroy(lxb_css_memory_t *memory,
                                               void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_text_decoration_style_serialize(const void *style,
                                                 lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_text_decoration_style_t *tds = style;

    return lxb_css_value_serialize(tds->type, cb, ctx);
}

/* Text-decoration-color. */

LXB_API void *
lxb_css_property_text_decoration_color_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_text_decoration_color_t));
}

LXB_API void *
lxb_css_property_text_decoration_color_destroy(lxb_css_memory_t *memory,
                                               void *style, bool self_destroy)
{
    lxb_css_value_color_destroy(memory->mraw, style);
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_text_decoration_color_serialize(const void *style,
                                                 lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_color_serialize(style, cb, ctx);
}

LXB_API void *
lxb_css_property_text_decoration_thickness_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_text_decoration_thickness_t));
}

LXB_API void *
lxb_css_property_text_decoration_thickness_destroy(lxb_css_memory_t *memory, void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_text_decoration_thickness_serialize(const void *style, lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(style, cb, ctx);
}

LXB_API void *
lxb_css_property_text_underline_offset_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_text_underline_offset_t));
}

LXB_API void *
lxb_css_property_text_underline_offset_destroy(lxb_css_memory_t *memory, void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_text_underline_offset_serialize(const void *style, lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_length_percentage_sr(style, cb, ctx);
}

LXB_API void *
lxb_css_property__webkit_text_fill_color_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property__webkit_text_fill_color_t));
}

LXB_API void *
lxb_css_property__webkit_text_fill_color_destroy(lxb_css_memory_t *memory, void *style, bool self_destroy)
{
    lxb_css_value_color_destroy(memory->mraw, style);
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property__webkit_text_fill_color_serialize(const void *style, lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_color_serialize(style, cb, ctx);
}

/* Text-decoration. */

LXB_API void *
lxb_css_property_text_decoration_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw,
                              sizeof(lxb_css_property_text_decoration_t));
}

LXB_API void *
lxb_css_property_text_decoration_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy)
{
    if (style != NULL) {
        lxb_css_value_color_destroy(memory->mraw, &((lxb_css_property_text_decoration_t *) style)->color);
    }
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_text_decoration_serialize(const void *style,
                                           lexbor_serialize_cb_f cb, void *ctx)
{
    bool itis;
    lxb_status_t status;
    const lxb_css_property_text_decoration_t *td = style;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    itis = false;

    if (td->line.type != LXB_CSS_VALUE__UNDEF
        || td->line.underline != LXB_CSS_VALUE__UNDEF
        || td->line.overline != LXB_CSS_VALUE__UNDEF
        || td->line.line_through != LXB_CSS_VALUE__UNDEF
        || td->line.blink != LXB_CSS_VALUE__UNDEF)
    {
        status = lxb_css_property_text_decoration_line_serialize(&td->line,
                                                                 cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        itis = true;
    }

    if (td->thickness.type != LXB_CSS_VALUE__UNDEF) {
        if (itis) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        status = lxb_css_property_text_decoration_thickness_serialize(&td->thickness, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        itis = true;
    }

    if (td->style.type != LXB_CSS_VALUE__UNDEF) {
        if (itis) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        status = lxb_css_property_text_decoration_style_serialize(&td->style,
                                                                  cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        itis = true;
    }

    if (td->color.type != LXB_CSS_VALUE__UNDEF) {
        if (itis) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        return lxb_css_property_text_decoration_color_serialize(&td->color,
                                                                cb, ctx);
    }

    return LXB_STATUS_OK;
}

/* css-text-decor-4 §2.5 "Text Decoration Shorthand: the text-decoration property" sets text-decoration-line, -thickness,
   -style and -color; "omitted values are set to their initial values". A CSS-wide keyword, held in `line.type`, sets all
   four. */
LXB_API void *
lxb_css_property_text_decoration_longhand(lxb_css_memory_t *memory, const void *style,
                                          size_t index)
{
    const lxb_css_property_text_decoration_t *td = style;
    bool wide = lxb_css_property_value_is_wide(td->line.type);
    lxb_css_property_text_decoration_line_t *line;
    lxb_css_property_text_decoration_thickness_t *thickness;
    lxb_css_property_text_decoration_style_t *st;
    lxb_css_property_text_decoration_color_t *color;

    if (index == 0) {
        line = lxb_css_property_text_decoration_line_create(memory);
        if (line == NULL) {
            return NULL;
        }

        *line = td->line;
        if (line->type == LXB_CSS_VALUE__UNDEF && line->underline == LXB_CSS_VALUE__UNDEF
            && line->overline == LXB_CSS_VALUE__UNDEF && line->line_through == LXB_CSS_VALUE__UNDEF
            && line->blink == LXB_CSS_VALUE__UNDEF)
        {
            line->type = LXB_CSS_TEXT_DECORATION_LINE_NONE;
        }

        return line;
    }

    if (index == 1) {
        thickness = lxb_css_property_text_decoration_thickness_create(memory);
        if (thickness != NULL) {
            *thickness = td->thickness;
            if (wide || thickness->type == LXB_CSS_VALUE__UNDEF) {
                thickness->type = wide ? td->line.type : LXB_CSS_VALUE_AUTO;
            }
        }

        return thickness;
    }

    if (index == 2) {
        st = lxb_css_property_text_decoration_style_create(memory);
        if (st != NULL) {
            st->type = wide ? td->line.type
                       : td->style.type == LXB_CSS_VALUE__UNDEF ? LXB_CSS_TEXT_DECORATION_STYLE_SOLID
                       : td->style.type;
        }

        return st;
    }

    color = lxb_css_property_text_decoration_color_create(memory);
    if (color != NULL) {
        if (lxb_css_value_color_copy(memory->mraw, color, &td->color) != LXB_STATUS_OK) {
            return lxb_css_property_text_decoration_color_destroy(memory, color, true);
        }
        if (wide) {
            color->type = td->line.type;
        }
        else if (color->type == LXB_CSS_VALUE__UNDEF) {
            color->type = LXB_CSS_COLOR_CURRENTCOLOR;
        }
    }

    return color;
}

/* The shorthand holding the four longhands' values, each omitted where it holds its initial value, which the
   shorthand would set it to; `none` when all four do. A CSS-wide keyword composes only when all four hold
   the same one. */
LXB_API lxb_status_t
lxb_css_property_text_decoration_compose(lxb_css_memory_t *memory,
                                         const void *const *values, void **out)
{
    const lxb_css_property_text_decoration_line_t *line = values[0];
    const lxb_css_property_text_decoration_thickness_t *thickness = values[1];
    const lxb_css_property_text_decoration_style_t *st = values[2];
    const lxb_css_property_text_decoration_color_t *color = values[3];
    lxb_css_property_text_decoration_t *td;

    *out = NULL;

    if (lxb_css_property_value_is_wide(line->type) || lxb_css_property_value_is_wide(st->type)
        || lxb_css_property_value_is_wide(color->type) || lxb_css_property_value_is_wide(thickness->type))
    {
        if (line->type != st->type || line->type != color->type || line->type != thickness->type) {
            return LXB_STATUS_OK;
        }
    }

    td = lxb_css_property_text_decoration_create(memory);
    if (td == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    td->line = *line;
    td->thickness.type = LXB_CSS_VALUE__UNDEF;
    td->style.type = LXB_CSS_VALUE__UNDEF;
    td->color.type = LXB_CSS_VALUE__UNDEF;

    if (!lxb_css_property_value_is_wide(line->type)) {
        if (thickness->type != LXB_CSS_VALUE_AUTO) {
            td->thickness = *thickness;
        }

        if (st->type != LXB_CSS_TEXT_DECORATION_STYLE_SOLID) {
            td->style = *st;
        }

        if (color->type != LXB_CSS_COLOR_CURRENTCOLOR
            && lxb_css_value_color_copy(memory->mraw, &td->color, color) != LXB_STATUS_OK)
        {
            (void) lxb_css_property_text_decoration_destroy(memory, td, true);
            return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
        }

        if (line->type == LXB_CSS_TEXT_DECORATION_LINE_NONE
            && (td->style.type != LXB_CSS_VALUE__UNDEF || td->color.type != LXB_CSS_VALUE__UNDEF
                || td->thickness.type != LXB_CSS_VALUE__UNDEF))
        {
            td->line.type = LXB_CSS_VALUE__UNDEF;
        }
    }

    *out = td;

    return LXB_STATUS_OK;
}

/* SVG 2 §13.2 "Specifying paint"'s `<paint>`, serialized as Chrome 155 does: a URL by CSSOM §2.1's serialize a
   URL and its fallback after one space. */

static lxb_status_t
lxb_css_property_paint_serialize(const lxb_css_property_fill_t *paint,
                                 lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    switch (paint->type) {
        case LXB_CSS_VALUE__COLOR:
            return lxb_css_value_color_serialize(&paint->color, cb, ctx);

        case LXB_CSS_VALUE__URL:
            status = lxb_css_serialize_url(paint->url.data, paint->url.length, cb, ctx);
            if (status != LXB_STATUS_OK) {
                return status;
            }

            if (paint->fallback == LXB_CSS_VALUE__UNDEF) {
                return LXB_STATUS_OK;
            }

            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

            if (paint->fallback == LXB_CSS_VALUE__COLOR) {
                return lxb_css_value_color_serialize(&paint->color, cb, ctx);
            }

            return lxb_css_value_serialize(paint->fallback, cb, ctx);

        default:
            return lxb_css_value_serialize(paint->type, cb, ctx);
    }
}

static void *
lxb_css_property_paint_destroy(lxb_css_memory_t *memory, void *style, bool self_destroy)
{
    lxb_css_property_fill_t *paint = style;

    if (paint == NULL) {
        return NULL;
    }

    if (paint->url.data != NULL) {
        (void) lexbor_str_destroy(&paint->url, memory->mraw, false);
    }

    lxb_css_value_color_destroy(memory->mraw, &paint->color);

    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

/* Fill. */

LXB_API void *
lxb_css_property_fill_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_fill_t));
}

LXB_API void *
lxb_css_property_fill_destroy(lxb_css_memory_t *memory,
                              void *style, bool self_destroy)
{
    return lxb_css_property_paint_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_fill_serialize(const void *style,
                                lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_paint_serialize(style, cb, ctx);
}

/* Stroke. */

LXB_API void *
lxb_css_property_stroke_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_stroke_t));
}

LXB_API void *
lxb_css_property_stroke_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy)
{
    return lxb_css_property_paint_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_stroke_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_paint_serialize(style, cb, ctx);
}

/* Fill-opacity. */

LXB_API void *
lxb_css_property_fill_opacity_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_fill_opacity_t));
}

LXB_API void *
lxb_css_property_fill_opacity_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_fill_opacity_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_percentage_sr(style, cb, ctx);
}

/* Stroke-opacity. */

LXB_API void *
lxb_css_property_stroke_opacity_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_stroke_opacity_t));
}

LXB_API void *
lxb_css_property_stroke_opacity_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_stroke_opacity_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_percentage_sr(style, cb, ctx);
}

/* Stop-color. */

LXB_API void *
lxb_css_property_stop_color_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_stop_color_t));
}

LXB_API void *
lxb_css_property_stop_color_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy)
{
    lxb_css_value_color_destroy(memory->mraw, style);
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_stop_color_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_color_serialize(style, cb, ctx);
}

/* Stop-opacity. */

LXB_API void *
lxb_css_property_stop_opacity_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_stop_opacity_t));
}

LXB_API void *
lxb_css_property_stop_opacity_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_stop_opacity_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_percentage_sr(style, cb, ctx);
}

/* Stroke-width. */

LXB_API void *
lxb_css_property_stroke_width_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_stroke_width_t));
}

LXB_API void *
lxb_css_property_stroke_width_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_stroke_width_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_length_percentage_type_sr(style, cb, ctx);
}

/* Stroke-miterlimit. */

LXB_API void *
lxb_css_property_stroke_miterlimit_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_stroke_miterlimit_t));
}

LXB_API void *
lxb_css_property_stroke_miterlimit_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_stroke_miterlimit_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_type_sr(style, cb, ctx);
}

/* Stroke-dashoffset. */

LXB_API void *
lxb_css_property_stroke_dashoffset_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_stroke_dashoffset_t));
}

LXB_API void *
lxb_css_property_stroke_dashoffset_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_stroke_dashoffset_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_value_number_length_percentage_type_sr(style, cb, ctx);
}

/* Stroke-dasharray, serialized as Chrome 155 does: the items joined by a comma and a space. */

LXB_API void *
lxb_css_property_stroke_dasharray_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_stroke_dasharray_t));
}

LXB_API void *
lxb_css_property_stroke_dasharray_destroy(lxb_css_memory_t *memory,
                                          void *style, bool self_destroy)
{
    lxb_css_property_stroke_dasharray_t *da = style;

    if (da != NULL && da->items != NULL) {
        (void) lexbor_mraw_free(memory->mraw, da->items);
        da->items = NULL;
    }

    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_stroke_dasharray_serialize(const void *style,
                                            lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_stroke_dasharray_t *da = style;

    static const lexbor_str_t str_sep = lexbor_str(", ");

    if (da->type != LXB_CSS_VALUE__LIST) {
        return lxb_css_value_serialize(da->type, cb, ctx);
    }

    for (size_t i = 0; i < da->length; i++) {
        if (i > 0) {
            lexbor_serialize_write(cb, str_sep.data, str_sep.length, ctx, status);
        }

        status = lxb_css_value_number_length_percentage_type_sr(&da->items[i], cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    return LXB_STATUS_OK;
}

/* Color-scheme, serialized as Chrome 155 does: the schemes in the order written, then `only`. */

LXB_API void *
lxb_css_property_color_scheme_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_color_scheme_t));
}

LXB_API void *
lxb_css_property_color_scheme_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy)
{
    lxb_css_property_color_scheme_t *cs = style;

    if (cs != NULL && cs->items != NULL) {
        for (size_t i = 0; i < cs->length; i++) {
            if (cs->items[i].ident.data != NULL) {
                (void) lexbor_str_destroy(&cs->items[i].ident, memory->mraw, false);
            }
        }

        (void) lexbor_mraw_free(memory->mraw, cs->items);
        cs->items = NULL;
    }

    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_color_scheme_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_color_scheme_t *cs = style;
    const lxb_css_property_color_scheme_entry_t *e;

    static const lexbor_str_t str_ws = lexbor_str(" ");
    static const lexbor_str_t str_only = lexbor_str(" only");

    if (cs->type != LXB_CSS_VALUE__LIST) {
        return lxb_css_value_serialize(cs->type, cb, ctx);
    }

    for (size_t i = 0; i < cs->length; i++) {
        e = &cs->items[i];

        if (i > 0) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        if (e->type == LXB_CSS_VALUE__CUSTOM_IDENT) {
            status = lxb_css_serialize_identifier(e->ident.data, e->ident.length, cb, ctx);
        }
        else {
            status = lxb_css_value_serialize(e->type, cb, ctx);
        }

        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    if (cs->only) {
        lexbor_serialize_write(cb, str_only.data, str_only.length, ctx, status);
    }

    return LXB_STATUS_OK;
}

/* List-style-type, serialized as Chrome 155 writes it (css8-chrome/ls-chrome155.txt). */

LXB_API void *
lxb_css_property_list_style_type_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_list_style_type_t));
}

LXB_API void *
lxb_css_property_list_style_type_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy)
{
    lxb_css_property_list_style_type_t *lst = style;

    if (lst != NULL) {
        lxb_css_value_counter_style_destroy(memory->mraw, &lst->counter_style);

        if (lst->string.data != NULL) {
            (void) lexbor_str_destroy(&lst->string, memory->mraw, false);
        }
    }

    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

LXB_API lxb_status_t
lxb_css_property_list_style_type_serialize(const void *style,
                                           lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_list_style_type_t *lst = style;

    switch (lst->type) {
        case LXB_CSS_VALUE__COUNTER_STYLE:
            return lxb_css_value_counter_style_serialize(&lst->counter_style, cb, ctx);

        case LXB_CSS_VALUE__STRING:
            return lxb_css_serialize_string(lst->string.data, lst->string.length, cb, ctx);

        default:
            return lxb_css_value_serialize(lst->type, cb, ctx);
    }
}

/* Content: CSS Generated Content 3 §1. */

void *
lxb_css_property_content_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_content_t));
}

void *
lxb_css_property_content_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

/* One item as CSSOM §6.7.2 "Serializing CSS Values" writes it: a string and a URL quoted, counter() and
   counters() with their style omitted where it is css-lists-3's default `decimal` (Chrome 155 measured:
   `counter(c,decimal)` reads back `counter(c)`). */
static lxb_status_t
lxb_css_property_content_item_serialize(const lxb_css_property_content_item_t *item,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    bool counters = item->type == LXB_CSS_VALUE_COUNTERS;

    switch (item->type) {
        case LXB_CSS_VALUE__STRING:
            return lxb_css_serialize_string(item->str.data, item->str.length, cb, ctx);

        case LXB_CSS_VALUE__URL:
            return lxb_css_serialize_url(item->str.data, item->str.length, cb, ctx);

        case LXB_CSS_VALUE_COUNTER:
        case LXB_CSS_VALUE_COUNTERS:
            lexbor_serialize_write(cb, counters ? "counters(" : "counter(", counters ? 9 : 8, ctx, status);
            status = lxb_css_serialize_identifier(item->str.data, item->str.length, cb, ctx);
            if (status != LXB_STATUS_OK) {
                return status;
            }

            if (counters) {
                lexbor_serialize_write(cb, ", ", 2, ctx, status);
                status = lxb_css_serialize_string(item->separator.data, item->separator.length, cb, ctx);
                if (status != LXB_STATUS_OK) {
                    return status;
                }
            }

            if (item->style.type != LXB_CSS_VALUE__UNDEF && item->style.type != LXB_CSS_VALUE_DECIMAL) {
                lexbor_serialize_write(cb, ", ", 2, ctx, status);
                status = item->style.type == LXB_CSS_VALUE_NONE
                         ? lxb_css_value_serialize(LXB_CSS_VALUE_NONE, cb, ctx)
                         : lxb_css_value_counter_style_serialize(&item->style, cb, ctx);
                if (status != LXB_STATUS_OK) {
                    return status;
                }
            }

            lexbor_serialize_write(cb, ")", 1, ctx, status);
            return LXB_STATUS_OK;

        default:
            return lxb_css_value_serialize(item->type, cb, ctx);
    }
}

lxb_status_t
lxb_css_property_content_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_content_t *c = style;
    size_t i;

    if (c->type != LXB_CSS_VALUE__LIST) {
        return lxb_css_value_serialize(c->type, cb, ctx);
    }

    for (i = 0; i < c->length; i++) {
        if (i != 0) {
            lexbor_serialize_write(cb, " ", 1, ctx, status);
        }

        status = lxb_css_property_content_item_serialize(&c->items[i], cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    if (c->alt_length != 0) {
        lexbor_serialize_write(cb, " /", 2, ctx, status);
    }

    for (i = 0; i < c->alt_length; i++) {
        lexbor_serialize_write(cb, " ", 1, ctx, status);

        status = lxb_css_property_content_item_serialize(&c->alt[i], cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    return LXB_STATUS_OK;
}

/* Counter-reset, counter-increment and counter-set: css-lists-3 §4.1 and §4.2, one list type. */

static void *
lxb_css_property_counter_list_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_counter_list_t));
}

/* CSSOM §6.7.2 "Serializing CSS Values"' space-separated list, each item its name as an identifier and its
   <integer>, which Chrome 155 always writes (css15-chrome/ctr1-chrome155.txt: `c d 4` reads `c 0 d 4`). */
static lxb_status_t
lxb_css_property_counter_list_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_counter_list_t *list = style;
    size_t i;

    if (list->type != LXB_CSS_VALUE__LIST) {
        return lxb_css_value_serialize(list->type, cb, ctx);
    }

    for (i = 0; i < list->length; i++) {
        if (i != 0) {
            lexbor_serialize_write(cb, " ", 1, ctx, status);
        }

        status = lxb_css_serialize_identifier(list->items[i].name.data, list->items[i].name.length, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        lexbor_serialize_write(cb, " ", 1, ctx, status);

        status = lxb_css_value_integer_type_sr(&list->items[i].value, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    return LXB_STATUS_OK;
}

void *
lxb_css_property_counter_reset_create(lxb_css_memory_t *memory)
{
    return lxb_css_property_counter_list_create(memory);
}

void *
lxb_css_property_counter_reset_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_counter_reset_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_counter_list_serialize(style, cb, ctx);
}

void *
lxb_css_property_counter_increment_create(lxb_css_memory_t *memory)
{
    return lxb_css_property_counter_list_create(memory);
}

void *
lxb_css_property_counter_increment_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_counter_increment_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_counter_list_serialize(style, cb, ctx);
}

void *
lxb_css_property_counter_set_create(lxb_css_memory_t *memory)
{
    return lxb_css_property_counter_list_create(memory);
}

void *
lxb_css_property_counter_set_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_counter_set_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx)
{
    return lxb_css_property_counter_list_serialize(style, cb, ctx);
}

/* Quotes: css-content-3 §4.1. */

void *
lxb_css_property_quotes_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_quotes_t));
}

void *
lxb_css_property_quotes_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

/* CSSOM §6.7.2 "Serializing CSS Values"' space-separated list of strings. */
lxb_status_t
lxb_css_property_quotes_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_quotes_t *q = style;
    size_t i;

    if (q->type != LXB_CSS_VALUE__LIST) {
        return lxb_css_value_serialize(q->type, cb, ctx);
    }

    for (i = 0; i < q->length; i++) {
        if (i != 0) {
            lexbor_serialize_write(cb, " ", 1, ctx, status);
        }

        status = lxb_css_serialize_string(q->marks[i].data, q->marks[i].length, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    return LXB_STATUS_OK;
}

/* Perspective-origin: css-transforms-2 §9, `<position>`. */

void *
lxb_css_property_perspective_origin_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_perspective_origin_t));
}

void *
lxb_css_property_perspective_origin_destroy(lxb_css_memory_t *memory,
                                            void *style, bool self_destroy)
{
    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

lxb_status_t
lxb_css_property_perspective_origin_serialize(const void *style,
                                              lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_property_perspective_origin_t *po = style;

    if (po->type != LXB_CSS_VALUE__POSITION) {
        return lxb_css_value_serialize(po->type, cb, ctx);
    }

    return lxb_css_value_position_sr(&po->position, cb, ctx);
}

/* Background-position: css-backgrounds-3 §2.6, `<bg-position>#`. */

void *
lxb_css_property_background_position_create(lxb_css_memory_t *memory)
{
    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_background_position_t));
}

void *
lxb_css_property_background_position_destroy(lxb_css_memory_t *memory,
                                             void *style, bool self_destroy)
{
    lxb_css_property_background_position_t *bp = style;

    if (bp != NULL && bp->items != NULL) {
        lexbor_mraw_free(memory->mraw, bp->items);
        bp->items = NULL;
        bp->length = 0;
    }

    return lxb_css_property__undef_destroy(memory, style, self_destroy);
}

/* CSSOM §6.7.2 "Serializing CSS Values"' comma-separated list, each item by css-values-4 §8.3.2. */
lxb_status_t
lxb_css_property_background_position_serialize(const void *style,
                                               lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;
    const lxb_css_property_background_position_t *bp = style;

    static const lexbor_str_t str_comma = lexbor_str(", ");

    if (bp->type != LXB_CSS_VALUE__LIST) {
        return lxb_css_value_serialize(bp->type, cb, ctx);
    }

    DCHECK(bp->length > 0, "a background-position list holds no item; §2.6's `#` admits one or more");

    for (size_t i = 0; i < bp->length; i++) {
        if (i > 0) {
            lexbor_serialize_write(cb, str_comma.data, str_comma.length, ctx, status);
        }

        status = lxb_css_value_position_sr(&bp->items[i], cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    return LXB_STATUS_OK;
}
