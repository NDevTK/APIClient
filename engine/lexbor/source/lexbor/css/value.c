/*
 * Copyright (C) 2022-2026 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#include <math.h>
#include <stdio.h>

#include "lexbor/css/css.h"
#include "lexbor/css/value/res.h"
#include "lexbor/css/math/serialize.h"
#include "lexbor/css/serialize.h"

#include "lexbor/core/serialize.h"
#include "lexbor/core/conv.h"

#include "check.h"


static const lexbor_str_t lxb_css_value_str_ws = lexbor_str(" ");
static const lexbor_str_t lxb_str_comma = lexbor_str(", ");
static const lexbor_str_t lxb_str_alpha = lexbor_str(" / ");
static const lexbor_str_t lxb_str_rp = lexbor_str(")");


const lxb_css_data_t *
lxb_css_value_by_id(uintptr_t id)
{
    if (id < LXB_CSS_VALUE__LAST_ENTRY) {
        return &lxb_css_value_data[id];
    }

    return NULL;
}

lxb_css_value_type_t
lxb_css_value_by_name(const lxb_char_t *name, size_t length)
{
    const lexbor_shs_entry_t *entry;

    entry = lexbor_shs_entry_get_lower_static(lxb_css_value_shs, name, length);
    if (entry == NULL) {
        return LXB_CSS_VALUE__UNDEF;
    }

    return (lxb_css_value_type_t) (uintptr_t) entry->value;
}

lxb_status_t
lxb_css_value_serialize(lxb_css_value_type_t type,
                        lexbor_serialize_cb_f cb, void *ctx)
{
    const lxb_css_data_t *data;

    if (type >= LXB_CSS_VALUE__LAST_ENTRY) {
        return LXB_STATUS_ERROR_WRONG_ARGS;
    }

    data = &lxb_css_value_data[type];

    return cb(data->name, data->length, ctx);
}

/* CSSOM §6.7.2 "Serializing CSS Values"' <number>, as Chrome 155.0.8059.84 writes every CSS number: printf's
   `%.6g` (six significant digits, an exponent below 1e-4 and from 1e6 on) with no sign on zero, where §6.7.2
   rounds to six decimals and uses no exponent (css16-chrome/num1.html, num2.html and num3.html in the lane
   scratchpad: 21.34375 is `21.3438`, 1234567 is `1.23457e+06`). That form is what a page reads; the exact form
   is lexbor_dtoa's round-trip digits, which parse back to `num` itself, for text the engine carries a value in
   and parses again (Chrome keeps the double: `height: 10.015625px` reads `10.0156px` and lays out 10.015625px). */
size_t
lxb_css_value_number_to_data(double num, lxb_css_number_form_t form, lxb_char_t *buf, size_t len)
{
    int n;

    DCHECK(len >= 32, "a CSS number was serialized into a buffer narrower than its widest form");
    if (form == LXB_CSS_NUMBER_FORM_EXACT) {
        DCHECK(isfinite(num), "a number that is not finite reached the exact CSS number form");
        return lexbor_conv_float_to_data(num == 0.0 ? 0.0 : num, buf, len);
    }
    DCHECK(form == LXB_CSS_NUMBER_FORM_CSSOM, "a CSS number was asked for in a form that is not one");
    n = snprintf((char *) buf, len, "%.6g", num == 0.0 ? 0.0 : num);
    CHECK(n > 0 && (size_t) n < len, "a finite double's `%.6g` form did not fit 32 bytes");

    return (size_t) n;
}

lxb_status_t
lxb_css_number_exact_cb(const lxb_char_t *data, size_t len, void *ctx)
{
    const lxb_css_number_exact_sink_t *sink = ctx;

    return sink->cb(data, len, sink->ctx);
}

lxb_css_number_form_t
lxb_css_number_form_of(lexbor_serialize_cb_f cb)
{
    return cb == lxb_css_number_exact_cb ? LXB_CSS_NUMBER_FORM_EXACT : LXB_CSS_NUMBER_FORM_CSSOM;
}

lxb_status_t
lxb_css_value_percentage_sr(const lxb_css_value_percentage_t *percent,
                               lexbor_serialize_cb_f cb, void *ctx)
{
    size_t length;
    lxb_char_t buf[128];
    lxb_status_t status;

    static const lexbor_str_t str_per = lexbor_str("%");

    length = lxb_css_value_number_to_data(percent->num, lxb_css_number_form_of(cb), buf, sizeof(buf));

    lexbor_serialize_write(cb, buf, length, ctx, status);
    lexbor_serialize_write(cb, str_per.data, str_per.length, ctx, status);

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_length_sr(const lxb_css_value_length_t *len,
                        lexbor_serialize_cb_f cb, void *ctx)
{
    size_t length;
    lxb_char_t buf[128];
    lxb_status_t status;
    const lxb_css_data_t *unit;

    length = lxb_css_value_number_to_data(len->num, lxb_css_number_form_of(cb), buf, sizeof(buf));

    lexbor_serialize_write(cb, buf, length, ctx, status);

    if (len->unit == LXB_CSS_UNIT__UNDEF) {
        return LXB_STATUS_OK;
    }

    unit = lxb_css_unit_by_id(len->unit);
    if (unit == NULL) {
        return LXB_STATUS_OK;
    }

    lexbor_serialize_write(cb, unit->name, unit->length, ctx, status);

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_number_sr(const lxb_css_value_number_t *number,
                        lexbor_serialize_cb_f cb, void *ctx)
{
    size_t length;
    lxb_char_t buf[128];
    lxb_status_t status;

    length = lxb_css_value_number_to_data(number->num, lxb_css_number_form_of(cb), buf, sizeof(buf));

    lexbor_serialize_write(cb, buf, length, ctx, status);

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_integer_sr(const lxb_css_value_integer_t *integer,
                         lexbor_serialize_cb_f cb, void *ctx)
{
    size_t length;
    lxb_char_t buf[128];
    lxb_status_t status;

    /* FIXME: If length != sizeof(buf)? */
    length = lexbor_conv_long_to_data(integer->num, buf, sizeof(buf));

    lexbor_serialize_write(cb, buf, length, ctx, status);

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_length_percentage_sr(const lxb_css_value_length_percentage_t *lp,
                                   lexbor_serialize_cb_f cb, void *ctx)
{
    switch (lp->type) {
        case LXB_CSS_VALUE__LENGTH:
        case LXB_CSS_VALUE__NUMBER:
            return lxb_css_value_length_sr(&lp->u.length, cb, ctx);

        case LXB_CSS_VALUE__PERCENTAGE:
            return lxb_css_value_percentage_sr(&lp->u.percentage, cb, ctx);

        case LXB_CSS_VALUE__MATH:
            return lxb_css_math_serialize(lp->u.math, cb, ctx);

        case LXB_CSS_VALUE__UNDEF:
            /* FIXME: ???? */
            break;

        default:
            return lxb_css_value_serialize(lp->type, cb, ctx);
    }

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_number_length_sr(const lxb_css_value_number_length_t *nl,
                               lexbor_serialize_cb_f cb, void *ctx)
{
    switch (nl->type) {
        case LXB_CSS_VALUE__LENGTH:
        case LXB_CSS_VALUE__NUMBER:
            return lxb_css_value_length_sr(&nl->u.length, cb, ctx);

        default:
            return lxb_css_value_serialize(nl->type, cb, ctx);
    }

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_number_percentage_sr(const lxb_css_value_number_percentage_t *np,
                                   lexbor_serialize_cb_f cb, void *ctx)
{
    switch (np->type) {
        case LXB_CSS_VALUE__NUMBER:
            return lxb_css_value_number_sr(&np->u.number, cb, ctx);

        case LXB_CSS_VALUE__PERCENTAGE:
            return lxb_css_value_percentage_sr(&np->u.percentage, cb, ctx);

        case LXB_CSS_VALUE__UNDEF:
            /* FIXME: ???? */
            break;

        default:
            return lxb_css_value_serialize(np->type, cb, ctx);
    }

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_length_type_sr(const lxb_css_value_length_type_t *lt,
                             lexbor_serialize_cb_f cb, void *ctx)
{
    switch (lt->type) {
        case LXB_CSS_VALUE__LENGTH:
        case LXB_CSS_VALUE__NUMBER:
            return lxb_css_value_length_sr(&lt->length, cb, ctx);

        case LXB_CSS_VALUE__MATH:
            return lxb_css_math_serialize(lt->math, cb, ctx);

        case LXB_CSS_VALUE__UNDEF:
            /* FIXME: ???? */
            break;

        default:
            return lxb_css_value_serialize(lt->type, cb, ctx);
    }

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_percentage_type_sr(const lxb_css_value_percentage_type_t *pt,
                                 lexbor_serialize_cb_f cb, void *ctx)
{
    switch (pt->type) {
        case LXB_CSS_VALUE__PERCENTAGE:
            return lxb_css_value_percentage_sr(&pt->percentage, cb, ctx);

        case LXB_CSS_VALUE__UNDEF:
            /* FIXME: ???? */
            break;

        default:
            return lxb_css_value_serialize(pt->type, cb, ctx);
    }

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_number_type_sr(const lxb_css_value_number_type_t *num,
                             lexbor_serialize_cb_f cb, void *ctx)
{
    switch (num->type) {
        case LXB_CSS_VALUE__NUMBER:
            return lxb_css_value_number_sr(&num->number, cb, ctx);

        case LXB_CSS_VALUE__MATH:
            return lxb_css_math_serialize(num->math, cb, ctx);

        default:
            return lxb_css_value_serialize(num->type, cb, ctx);
    }

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_integer_type_sr(const lxb_css_value_integer_type_t *num,
                              lexbor_serialize_cb_f cb, void *ctx)
{
    switch (num->type) {
        case LXB_CSS_VALUE__INTEGER:
            return lxb_css_value_integer_sr(&num->integer, cb, ctx);

        case LXB_CSS_VALUE__MATH:
            return lxb_css_math_serialize(num->math, cb, ctx);

        default:
            return lxb_css_value_serialize(num->type, cb, ctx);
    }

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_length_percentage_type_sr(const lxb_css_value_length_percentage_type_t *lpt,
                                        lexbor_serialize_cb_f cb, void *ctx)
{
    switch (lpt->type) {
        case LXB_CSS_VALUE__LENGTH:
            return lxb_css_value_length_percentage_sr(&lpt->length, cb, ctx);

        default:
            return lxb_css_value_serialize(lpt->type, cb, ctx);
    }

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_number_length_percentage_type_sr(const lxb_css_value_number_length_percentage_t *nlp,
                                               lexbor_serialize_cb_f cb, void *ctx)
{
    switch (nlp->type) {
        case LXB_CSS_VALUE__MATH:
            return lxb_css_math_serialize(nlp->u.math, cb, ctx);

        case LXB_CSS_VALUE__NUMBER:
            return lxb_css_value_number_sr(&nlp->u.number, cb, ctx);

        case LXB_CSS_VALUE__LENGTH:
            return lxb_css_value_length_sr(&nlp->u.length, cb, ctx);

        case LXB_CSS_VALUE__PERCENTAGE:
            return lxb_css_value_percentage_sr(&nlp->u.percentage, cb, ctx);

        default:
            return lxb_css_value_serialize(nlp->type, cb, ctx);
    }

    return LXB_STATUS_OK;
}

lxb_status_t
lxb_css_value_angle_sr(const lxb_css_value_angle_t *angle,
                       lexbor_serialize_cb_f cb, void *ctx)
{
    size_t length;
    lxb_char_t buf[128];
    lxb_status_t status;
    const lxb_css_data_t *data;

    length = lxb_css_value_number_to_data(angle->num, lxb_css_number_form_of(cb), buf, sizeof(buf));

    lexbor_serialize_write(cb, buf, length, ctx, status);

    data = lxb_css_unit_by_id(angle->unit);

    return cb(data->name, data->length, ctx);
}

lxb_status_t
lxb_css_value_hue_sr(const lxb_css_value_hue_t *hue,
                     lexbor_serialize_cb_f cb, void *ctx)
{
    switch (hue->type) {
        case LXB_CSS_VALUE__NUMBER:
            return lxb_css_value_number_sr(&hue->u.number, cb, ctx);

        case LXB_CSS_VALUE__ANGLE:
            return lxb_css_value_angle_sr(&hue->u.angle, cb, ctx);

        case LXB_CSS_VALUE__UNDEF:
            /* FIXME: ???? */
            break;

        default:
            return lxb_css_value_serialize(hue->type, cb, ctx);
    }

    return LXB_STATUS_OK;
}

/* A hex colour's declared value is its sRGB colour (CSS Color 4 §15.1), serialized as §16.2 "Serializing sRGB
   values" writes one: `rgb(r, g, b)`, or `rgba(r, g, b, a)` where the alpha is not 1. The alpha is written as
   Chrome 155 writes an 8-bit one: to two decimals where those round-trip the byte, else three (`#f008` is
   `rgba(255, 0, 0, 0.533)`, `#ff000080` `rgba(255, 0, 0, 0.5)`; css6-chrome/hex-chrome155.txt). */
static lxb_status_t
lxb_css_value_color_hex_sr(const lxb_css_value_color_hex_t *hex,
                           lexbor_serialize_cb_f cb, void *ctx)
{
    static const lexbor_str_t str_rgb = lexbor_str("rgb(");
    static const lexbor_str_t str_rgba = lexbor_str("rgba(");

    lxb_status_t status;
    lxb_css_value_number_t num;
    const lxb_css_value_color_hex_rgba_t *rgba = &hex->rgba;
    bool nibbles = hex->type == LXB_CSS_PROPERTY_COLOR_HEX_TYPE_3
                   || hex->type == LXB_CSS_PROPERTY_COLOR_HEX_TYPE_4;
    unsigned byte[4], i;
    double a;

    byte[0] = nibbles ? rgba->r * 17u : rgba->r;
    byte[1] = nibbles ? rgba->g * 17u : rgba->g;
    byte[2] = nibbles ? rgba->b * 17u : rgba->b;
    byte[3] = hex->type == LXB_CSS_PROPERTY_COLOR_HEX_TYPE_4 ? rgba->a * 17u
              : hex->type == LXB_CSS_PROPERTY_COLOR_HEX_TYPE_8 ? rgba->a : 255u;

    if (byte[3] == 255u) {
        lexbor_serialize_write(cb, str_rgb.data, str_rgb.length, ctx, status);
    }
    else {
        lexbor_serialize_write(cb, str_rgba.data, str_rgba.length, ctx, status);
    }

    num.is_float = false;

    for (i = 0; i < 4; i++) {
        if (i == 3 && byte[3] == 255u) {
            break;
        }

        if (i > 0) {
            lexbor_serialize_write(cb, lxb_str_comma.data, lxb_str_comma.length, ctx, status);
        }

        if (i < 3) {
            num.num = byte[i];
        }
        else {
            a = byte[3] / 255.0;
            num.num = round(a * 100.0) / 100.0;
            if ((unsigned) round(num.num * 255.0) != byte[3]) {
                num.num = round(a * 1000.0) / 1000.0;
            }
            num.is_float = true;
        }

        status = lxb_css_value_number_sr(&num, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    return cb(lxb_str_rp.data, lxb_str_rp.length, ctx);
}

static lxb_status_t
lxb_css_value_color_rgb_sr(const lxb_css_value_color_rgba_t *rgb,
                           lexbor_serialize_cb_f cb, void *ctx,
                           lxb_css_value_type_t type)
{
    lxb_status_t status;
    const lexbor_str_t *sep;
    static const lexbor_str_t str_rgb = lexbor_str("rgb(");
    static const lexbor_str_t str_rgba = lexbor_str("rgba(");

    if (type == LXB_CSS_COLOR_RGB) {
        lexbor_serialize_write(cb, str_rgb.data, str_rgb.length, ctx, status);
    }
    else {
        lexbor_serialize_write(cb, str_rgba.data, str_rgba.length, ctx, status);
    }

    sep = (rgb->old) ? &lxb_str_comma : &lxb_css_value_str_ws;

    status = lxb_css_value_number_percentage_sr(&rgb->r, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    lexbor_serialize_write(cb, sep->data, sep->length, ctx, status);

    status = lxb_css_value_number_percentage_sr(&rgb->g, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    lexbor_serialize_write(cb, sep->data, sep->length, ctx, status);

    status = lxb_css_value_number_percentage_sr(&rgb->b, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    if (rgb->a.type == LXB_CSS_VALUE__UNDEF) {
        return cb(lxb_str_rp.data, lxb_str_rp.length, ctx);
    }

    sep = (rgb->old) ? &lxb_str_comma : &lxb_str_alpha;

    lexbor_serialize_write(cb, sep->data, sep->length, ctx, status);

    status = lxb_css_value_number_percentage_sr(&rgb->a, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    return cb(lxb_str_rp.data, lxb_str_rp.length, ctx);
}

static lxb_status_t
lxb_css_value_color_hsl_sr(const lxb_css_value_color_hsla_t *hsl,
                           lexbor_serialize_cb_f cb, void *ctx,
                           lxb_css_value_type_t type)
{
    lxb_status_t status;
    const lexbor_str_t *sep;
    static const lexbor_str_t str_hsl = lexbor_str("hsl(");
    static const lexbor_str_t str_hsla = lexbor_str("hsla(");
    static const lexbor_str_t str_hwb = lexbor_str("hwb(");

    switch (type) {
        case LXB_CSS_COLOR_HSL:
            status = cb(str_hsl.data, str_hsl.length, ctx);
            break;

        case LXB_CSS_COLOR_HSLA:
            status = cb(str_hsla.data, str_hsla.length, ctx);
            break;

        case LXB_CSS_COLOR_HWB:
            status = cb(str_hwb.data, str_hwb.length, ctx);
            break;

        default:
            return LXB_STATUS_ERROR_WRONG_ARGS;
    }

    if (status != LXB_STATUS_OK) {
        return status;
    }

    sep = (hsl->old) ? &lxb_str_comma : &lxb_css_value_str_ws;

    status = lxb_css_value_hue_sr(&hsl->h, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    lexbor_serialize_write(cb, sep->data, sep->length, ctx, status);

    status = lxb_css_value_percentage_type_sr(&hsl->s, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    lexbor_serialize_write(cb, sep->data, sep->length, ctx, status);

    status = lxb_css_value_percentage_type_sr(&hsl->l, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    if (hsl->a.type == LXB_CSS_VALUE__UNDEF) {
        return cb(lxb_str_rp.data, lxb_str_rp.length, ctx);
    }

    sep = (hsl->old) ? &lxb_str_comma : &lxb_str_alpha;

    lexbor_serialize_write(cb, sep->data, sep->length, ctx, status);

    status = lxb_css_value_number_percentage_sr(&hsl->a, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    return cb(lxb_str_rp.data, lxb_str_rp.length, ctx);
}

static lxb_status_t
lxb_css_value_color_lab_sr(const lxb_css_value_color_lab_t *lab,
                           lexbor_serialize_cb_f cb, void *ctx,
                           lxb_css_value_type_t type)
{
    lxb_status_t status;
    static const lexbor_str_t str_lab = lexbor_str("lab(");
    static const lexbor_str_t str_oklab = lexbor_str("oklab(");

    switch (type) {
        case LXB_CSS_COLOR_LAB:
            status = cb(str_lab.data, str_lab.length, ctx);
            break;

        case LXB_CSS_COLOR_OKLAB:
            status = cb(str_oklab.data, str_oklab.length, ctx);
            break;

        default:
            return LXB_STATUS_ERROR_WRONG_ARGS;
    }

    if (status != LXB_STATUS_OK) {
        return status;
    }

    status = lxb_css_value_number_percentage_sr(&lab->l, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    lexbor_serialize_write(cb, lxb_css_value_str_ws.data,
                           lxb_css_value_str_ws.length, ctx, status);

    status = lxb_css_value_number_percentage_sr(&lab->a, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    lexbor_serialize_write(cb, lxb_css_value_str_ws.data,
                           lxb_css_value_str_ws.length, ctx, status);

    status = lxb_css_value_number_percentage_sr(&lab->b, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    if (lab->alpha.type == LXB_CSS_VALUE__UNDEF) {
        return cb(lxb_str_rp.data, lxb_str_rp.length, ctx);
    }

    lexbor_serialize_write(cb, lxb_str_alpha.data, lxb_str_alpha.length,
                           ctx, status);

    status = lxb_css_value_number_percentage_sr(&lab->alpha, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    return cb(lxb_str_rp.data, lxb_str_rp.length, ctx);
}

static lxb_status_t
lxb_css_value_color_lch_sr(const lxb_css_value_color_lch_t *lch,
                           lexbor_serialize_cb_f cb, void *ctx,
                           lxb_css_value_type_t type)
{
    lxb_status_t status;
    static const lexbor_str_t str_lch = lexbor_str("lch(");
    static const lexbor_str_t str_oklch = lexbor_str("oklch(");

    switch (type) {
        case LXB_CSS_COLOR_LCH:
            status = cb(str_lch.data, str_lch.length, ctx);
            break;

        case LXB_CSS_COLOR_OKLCH:
            status = cb(str_oklch.data, str_oklch.length, ctx);
            break;

        default:
            return LXB_STATUS_ERROR_WRONG_ARGS;
    }

    if (status != LXB_STATUS_OK) {
        return status;
    }

    status = lxb_css_value_number_percentage_sr(&lch->l, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    lexbor_serialize_write(cb, lxb_css_value_str_ws.data,
                           lxb_css_value_str_ws.length, ctx, status);

    status = lxb_css_value_number_percentage_sr(&lch->c, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    lexbor_serialize_write(cb, lxb_css_value_str_ws.data,
                           lxb_css_value_str_ws.length, ctx, status);

    status = lxb_css_value_hue_sr(&lch->h, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    if (lch->a.type == LXB_CSS_VALUE__UNDEF) {
        return cb(lxb_str_rp.data, lxb_str_rp.length, ctx);
    }

    lexbor_serialize_write(cb, lxb_str_alpha.data, lxb_str_alpha.length,
                           ctx, status);

    status = lxb_css_value_number_percentage_sr(&lch->a, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    return cb(lxb_str_rp.data, lxb_str_rp.length, ctx);
}

/* A heap stack of colours with a step each, so a walk over nested colours takes no C stack per level. */
typedef struct {
    const lxb_css_value_color_t *color;
    lxb_css_value_color_t       *dst;
    unsigned                    step;
}
lxb_css_value_color_frame_t;

typedef struct {
    lxb_css_value_color_frame_t *v;
    size_t                      n, cap;
}
lxb_css_value_color_stack_t;

static bool
lxb_css_value_color_push(lxb_css_value_color_stack_t *s, const lxb_css_value_color_t *color,
                         lxb_css_value_color_t *dst)
{
    lxb_css_value_color_frame_t *v;

    if (s->n == s->cap) {
        s->cap = s->cap ? s->cap * 2 : 8;
        v = lexbor_realloc(s->v, s->cap * sizeof(*v));
        if (v == NULL) {
            return false;
        }
        s->v = v;
    }

    s->v[s->n].color = color;
    s->v[s->n].dst = dst;
    s->v[s->n].step = 0;
    s->n++;

    return true;
}

static lxb_status_t
lxb_css_value_color_leaf_sr(const lxb_css_value_color_t *color,
                            lexbor_serialize_cb_f cb, void *ctx);

/* The colours `color` holds: light-dark()'s two, or color-mix()'s two, in argument order. */
static unsigned
lxb_css_value_color_children(const lxb_css_value_color_t *color, lxb_css_value_color_t *kids[2])
{
    switch (color->type) {
        case LXB_CSS_VALUE_LIGHT_DARK:
            kids[0] = color->u.light_dark.light;
            kids[1] = color->u.light_dark.dark;
            return 2;

        case LXB_CSS_VALUE_COLOR_MIX:
            kids[0] = color->u.mix.color[0];
            kids[1] = color->u.mix.color[1];
            return 2;

        default:
            return 0;
    }
}

/* color-mix()'s interpolation method as Chrome 155 writes it: none for the default `in oklab`, and no
   `shorter hue`, which is the default hue interpolation method. */
static lxb_status_t
lxb_css_value_color_mix_method_sr(const lxb_css_value_color_mix_t *mix,
                                  lexbor_serialize_cb_f cb, void *ctx)
{
    static const lexbor_str_t str_in = lexbor_str("in ");
    static const lexbor_str_t str_hue = lexbor_str(" hue");

    lxb_status_t status;

    if (mix->space == LXB_CSS_VALUE__UNDEF
        || (mix->space == LXB_CSS_VALUE_OKLAB
            && (mix->hue == LXB_CSS_VALUE__UNDEF || mix->hue == LXB_CSS_VALUE_SHORTER)))
    {
        return LXB_STATUS_OK;
    }

    lexbor_serialize_write(cb, str_in.data, str_in.length, ctx, status);

    status = lxb_css_value_serialize(mix->space, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    if (mix->hue != LXB_CSS_VALUE__UNDEF && mix->hue != LXB_CSS_VALUE_SHORTER) {
        lexbor_serialize_write(cb, lxb_css_value_str_ws.data, lxb_css_value_str_ws.length, ctx, status);

        status = lxb_css_value_serialize(mix->hue, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        lexbor_serialize_write(cb, str_hue.data, str_hue.length, ctx, status);
    }

    return cb(lxb_str_comma.data, lxb_str_comma.length, ctx);
}

/* Argument `i`'s percentage, after its colour, as Chrome 155 writes it: two literal percentages (an omitted one
   being what the other leaves of 100%) are both written unless both are 50%; with a math function each is
   written as specified. */
static lxb_status_t
lxb_css_value_color_mix_pct_sr(const lxb_css_value_color_mix_t *mix, unsigned i,
                               lexbor_serialize_cb_f cb, void *ctx)
{
    static const lexbor_str_t str_pct = lexbor_str("%");

    lxb_status_t status;
    lxb_css_value_number_t num;
    double p[2];
    unsigned k;

    if (mix->pct[0].type == LXB_CSS_VALUE__MATH || mix->pct[1].type == LXB_CSS_VALUE__MATH) {
        if (mix->pct[i].type == LXB_CSS_VALUE__UNDEF) {
            return LXB_STATUS_OK;
        }

        lexbor_serialize_write(cb, lxb_css_value_str_ws.data, lxb_css_value_str_ws.length, ctx, status);

        if (mix->pct[i].type == LXB_CSS_VALUE__MATH) {
            return lxb_css_math_serialize(mix->pct[i].math, cb, ctx);
        }

        num.num = mix->pct[i].num;
    }
    else {
        for (k = 0; k < 2; k++) {
            p[k] = mix->pct[k].type == LXB_CSS_VALUE__UNDEF ? -1.0 : mix->pct[k].num;
        }

        if (p[0] < 0.0 && p[1] < 0.0) {
            return LXB_STATUS_OK;
        }

        for (k = 0; k < 2; k++) {
            if (p[k] < 0.0) {
                p[k] = 100.0 - p[1 - k];
            }
        }

        if (p[0] == 50.0 && p[1] == 50.0) {
            return LXB_STATUS_OK;
        }

        lexbor_serialize_write(cb, lxb_css_value_str_ws.data, lxb_css_value_str_ws.length, ctx, status);
        num.num = p[i];
    }

    num.is_float = true;

    status = lxb_css_value_number_sr(&num, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    return cb(str_pct.data, str_pct.length, ctx);
}

/* css-color-5 §7's light-dark() serializes as `light-dark(a, b)` and §3's color-mix() as `color-mix(` its method,
   then each colour and its percentage `)`, as Chrome 155 writes them, by a heap-stack walk. */
lxb_status_t
lxb_css_value_color_serialize(const lxb_css_value_color_t *color,
                              lexbor_serialize_cb_f cb, void *ctx)
{
    static const lexbor_str_t str_ld = lexbor_str("light-dark(");
    static const lexbor_str_t str_mix = lexbor_str("color-mix(");

    lxb_status_t status = LXB_STATUS_OK;
    lxb_css_value_color_stack_t s = {NULL, 0, 0};
    lxb_css_value_color_frame_t *f;
    lxb_css_value_color_t *kids[2];
    const lxb_css_value_color_t *c;
    unsigned step;
    bool mix;

    if (lxb_css_value_color_children(color, kids) == 0) {
        return lxb_css_value_color_leaf_sr(color, cb, ctx);
    }

    if (!lxb_css_value_color_push(&s, color, NULL)) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    while (s.n > 0 && status == LXB_STATUS_OK) {
        f = &s.v[s.n - 1];
        c = f->color;

        if (lxb_css_value_color_children(c, kids) == 0) {
            status = lxb_css_value_color_leaf_sr(c, cb, ctx);
            s.n--;
            continue;
        }

        mix = c->type == LXB_CSS_VALUE_COLOR_MIX;
        step = f->step++;

        if (step == 0) {
            status = mix ? cb(str_mix.data, str_mix.length, ctx) : cb(str_ld.data, str_ld.length, ctx);
            if (status == LXB_STATUS_OK && mix) {
                status = lxb_css_value_color_mix_method_sr(&c->u.mix, cb, ctx);
            }
        }
        else {
            if (mix) {
                status = lxb_css_value_color_mix_pct_sr(&c->u.mix, step - 1, cb, ctx);
            }
            if (status == LXB_STATUS_OK) {
                status = step == 1 ? cb(lxb_str_comma.data, lxb_str_comma.length, ctx)
                                   : cb(lxb_str_rp.data, lxb_str_rp.length, ctx);
            }
        }

        if (status != LXB_STATUS_OK) {
            break;
        }

        if (step < 2) {
            if (!lxb_css_value_color_push(&s, kids[step], NULL)) {
                status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
            }
        }
        else {
            s.n--;
        }
    }

    lexbor_free(s.v);

    return status;
}

void
lxb_css_value_color_destroy(lexbor_mraw_t *mraw, lxb_css_value_color_t *color)
{
    lxb_css_value_color_stack_t s = {NULL, 0, 0};
    lxb_css_value_color_t *c, *kids[2];
    unsigned n, i;

    if (color == NULL || (n = lxb_css_value_color_children(color, kids)) == 0) {
        return;
    }

    /* A failed push leaks the subtree into mraw, which frees it with the stylesheet's memory. */
    for (i = 0; i < n; i++) {
        (void) lxb_css_value_color_push(&s, NULL, kids[i]);
    }
    color->type = LXB_CSS_VALUE__UNDEF;

    while (s.n > 0) {
        c = s.v[--s.n].dst;
        if (c == NULL) {
            continue;
        }

        n = lxb_css_value_color_children(c, kids);
        for (i = 0; i < n; i++) {
            (void) lxb_css_value_color_push(&s, NULL, kids[i]);
        }

        (void) lexbor_mraw_free(mraw, c);
    }

    lexbor_free(s.v);
}

lxb_status_t
lxb_css_value_color_copy(lexbor_mraw_t *mraw, lxb_css_value_color_t *dst,
                         const lxb_css_value_color_t *src)
{
    lxb_css_value_color_stack_t s = {NULL, 0, 0};
    const lxb_css_value_color_t *from;
    lxb_css_value_color_t *to, *kids[2], *copies[2];
    lxb_status_t status = LXB_STATUS_OK;
    unsigned n, i;

    if (!lxb_css_value_color_push(&s, src, dst)) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    while (s.n > 0 && status == LXB_STATUS_OK) {
        s.n--;
        from = s.v[s.n].color;
        to = s.v[s.n].dst;
        *to = *from;

        n = lxb_css_value_color_children(from, kids);
        for (i = 0; i < n; i++) {
            copies[i] = lexbor_mraw_calloc(mraw, sizeof(lxb_css_value_color_t));
        }
        if (to->type == LXB_CSS_VALUE_LIGHT_DARK) {
            to->u.light_dark.light = copies[0];
            to->u.light_dark.dark = copies[1];
        }
        else if (to->type == LXB_CSS_VALUE_COLOR_MIX) {
            to->u.mix.color[0] = copies[0];
            to->u.mix.color[1] = copies[1];
        }

        /* A math percentage's tree is shared: trees live in mraw and are never freed one by one. What was
           copied so far is owned by `dst`; a calloc'd child is a colour of type _UNDEF. */
        for (i = 0; i < n && status == LXB_STATUS_OK; i++) {
            if (copies[i] == NULL || !lxb_css_value_color_push(&s, kids[i], copies[i])) {
                status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
            }
        }
    }

    lexbor_free(s.v);

    return status;
}

/* CSS Color 4 §16.5's `color(<space> c0 c1 c2 [ / alpha ])`, the alpha written only where it is not 1. */
static lxb_status_t
lxb_css_value_color_function_sr(const lxb_css_value_color_function_t *fn,
                                lexbor_serialize_cb_f cb, void *ctx)
{
    static const lexbor_str_t str_color = lexbor_str("color(");
    static const lexbor_str_t str_none = lexbor_str("none");

    lxb_status_t status;
    lxb_css_value_number_t num;

    lexbor_serialize_write(cb, str_color.data, str_color.length, ctx, status);

    status = lxb_css_value_serialize(fn->space, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    for (unsigned i = 0; i < 4; i++) {
        if (i == 3 && !(fn->none & (1u << 3)) && fn->alpha == 1.0) {
            break;
        }

        if (i == 3) {
            lexbor_serialize_write(cb, lxb_str_alpha.data, lxb_str_alpha.length, ctx, status);
        }
        else {
            lexbor_serialize_write(cb, lxb_css_value_str_ws.data, lxb_css_value_str_ws.length, ctx, status);
        }

        if (fn->none & (1u << i)) {
            lexbor_serialize_write(cb, str_none.data, str_none.length, ctx, status);
            continue;
        }

        num.num = i == 3 ? fn->alpha : fn->c[i];
        num.is_float = true;

        status = lxb_css_value_number_sr(&num, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    return cb(lxb_str_rp.data, lxb_str_rp.length, ctx);
}

static lxb_status_t
lxb_css_value_color_leaf_sr(const lxb_css_value_color_t *color,
                            lexbor_serialize_cb_f cb, void *ctx)
{
    switch (color->type) {
        case LXB_CSS_VALUE_COLOR:
            return lxb_css_value_color_function_sr(&color->u.function, cb, ctx);

        case LXB_CSS_COLOR_HEX:
            return lxb_css_value_color_hex_sr(&color->u.hex, cb, ctx);

        case LXB_CSS_COLOR_RGB:
        case LXB_CSS_COLOR_RGBA:
            return lxb_css_value_color_rgb_sr(&color->u.rgb, cb, ctx,
                                              color->type);

        case LXB_CSS_COLOR_HSL:
        case LXB_CSS_COLOR_HSLA:
        case LXB_CSS_COLOR_HWB:
            return lxb_css_value_color_hsl_sr(&color->u.hsl, cb, ctx,
                                              color->type);

        case LXB_CSS_COLOR_LAB:
        case LXB_CSS_COLOR_OKLAB:
            return lxb_css_value_color_lab_sr(&color->u.lab, cb, ctx,
                                              color->type);

        case LXB_CSS_COLOR_LCH:
        case LXB_CSS_COLOR_OKLCH:
            return lxb_css_value_color_lch_sr(&color->u.lch, cb, ctx,
                                              color->type);

        case LXB_CSS_VALUE__UNDEF:
            break;

        default:
            return lxb_css_value_serialize(color->type, cb, ctx);
    }

    return LXB_STATUS_OK;
}


bool
lxb_css_value_counter_style_name_is_predefined(lxb_css_value_type_t type)
{
    switch (type) {
#define LXB_CSS_VALUE_COUNTER_STYLE_CASE(v) case v:
        LXB_CSS_VALUE_SET_COUNTER_STYLE_NAME(LXB_CSS_VALUE_COUNTER_STYLE_CASE)
#undef LXB_CSS_VALUE_COUNTER_STYLE_CASE
            return true;

        default:
            return false;
    }
}

lxb_status_t
lxb_css_value_counter_style_serialize(const lxb_css_value_counter_style_t *cs,
                                      lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;

    static const lexbor_str_t str_symbols = lexbor_str("symbols(");
    static const lexbor_str_t str_ws = lexbor_str(" ");
    static const lexbor_str_t str_close = lexbor_str(")");

    if (cs->type == LXB_CSS_VALUE__CUSTOM_IDENT) {
        return lxb_css_serialize_identifier(cs->name.data, cs->name.length, cb, ctx);
    }

    if (cs->type != LXB_CSS_VALUE_SYMBOLS) {
        return lxb_css_value_serialize(cs->type, cb, ctx);
    }

    lexbor_serialize_write(cb, str_symbols.data, str_symbols.length, ctx, status);

    /* §4 makes `symbolic` the system "if the system was omitted", and Chrome 155 writes `symbols(symbolic "a")`
       back as `symbols("a")`. */
    if (cs->system != LXB_CSS_VALUE_SYMBOLIC) {
        status = lxb_css_value_serialize(cs->system, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }

        lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
    }

    for (size_t i = 0; i < cs->length; i++) {
        if (i > 0) {
            lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
        }

        status = lxb_css_serialize_string(cs->symbols[i].data, cs->symbols[i].length, cb, ctx);
        if (status != LXB_STATUS_OK) {
            return status;
        }
    }

    lexbor_serialize_write(cb, str_close.data, str_close.length, ctx, status);

    return LXB_STATUS_OK;
}

void
lxb_css_value_counter_style_destroy(lexbor_mraw_t *mraw, lxb_css_value_counter_style_t *cs)
{
    if (cs->name.data != NULL) {
        (void) lexbor_str_destroy(&cs->name, mraw, false);
    }

    for (size_t i = 0; i < cs->length; i++) {
        (void) lexbor_str_destroy(&cs->symbols[i], mraw, false);
    }

    if (cs->symbols != NULL) {
        (void) lexbor_mraw_free(mraw, cs->symbols);
        cs->symbols = NULL;
    }

    cs->length = 0;
}

/* One axis of §8.3.2: the keyword, then the offset. */
static lxb_status_t
lxb_css_value_position_axis_sr(const lxb_css_value_position_axis_t *axis,
                               lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    DCHECK(axis->keyword != LXB_CSS_VALUE__UNDEF || axis->offset.type != LXB_CSS_VALUE__UNDEF,
           "a <position> axis reached §8.3.2's serialization with neither a keyword nor an offset; the parse "
           "fills an omitted axis with `center`");

    if (axis->keyword != LXB_CSS_VALUE__UNDEF) {
        status = lxb_css_value_serialize(axis->keyword, cb, ctx);
        if (status != LXB_STATUS_OK || axis->offset.type == LXB_CSS_VALUE__UNDEF) {
            return status;
        }

        lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);
    }

    return lxb_css_value_length_percentage_sr(&axis->offset, cb, ctx);
}

lxb_status_t
lxb_css_value_position_sr(const lxb_css_value_position_t *pos,
                          lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;

    static const lexbor_str_t str_ws = lexbor_str(" ");

    status = lxb_css_value_position_axis_sr(&pos->horizontal, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    lexbor_serialize_write(cb, str_ws.data, str_ws.length, ctx, status);

    return lxb_css_value_position_axis_sr(&pos->vertical, cb, ctx);
}
