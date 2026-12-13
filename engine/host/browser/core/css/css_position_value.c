/* css-values-4 §8.3 "2D Positioning: the <position> type" over lexbor's production — see css_position_value.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_length.h"
#include "core/css/css_position_value.h"
#include "core/css/css_value_parse.h"

/* The one position `text` holds, typed in `vp`'s session: `perspective-origin`'s `<position>`, or
   `background-position`'s `<bg-position>#` with exactly one item. NULL where it is no such position. */
static const lxb_css_value_position_t *pos_parse(CssValueParse *vp, const char *text, size_t len, bool bg)
{
    const lxb_css_rule_declaration_t *d;

    DCHECK(text != NULL, "a <position> was asked of no text");
    d = css_value_parse(vp, bg ? LXB_CSS_PROPERTY_BACKGROUND_POSITION : LXB_CSS_PROPERTY_PERSPECTIVE_ORIGIN, text,
                        len);
    if (d == NULL) return NULL;
    if (bg) {
        const lxb_css_property_background_position_t *bp = d->u.background_position;

        return bp->type == LXB_CSS_VALUE__LIST && bp->length == 1 ? &bp->items[0] : NULL;
    }
    return d->u.perspective_origin->type == LXB_CSS_VALUE__POSITION ? &d->u.perspective_origin->position : NULL;
}

bool css_position_is(const char *text, size_t len, bool bg)
{
    CssValueParse vp;
    bool is;

    css_value_parse_begin(&vp);
    is = pos_parse(&vp, text, len, bg) != NULL;
    css_value_parse_end(&vp);
    return is;
}

char *css_position_specified(const char *text, size_t len, bool bg)
{
    CssValueParse vp;
    const lxb_css_value_position_t *p;
    lxb_css_property_perspective_origin_t one;
    char *out = NULL;

    css_value_parse_begin(&vp);
    p = pos_parse(&vp, text, len, bg);
    if (p != NULL) {
        /* One item of either grammar serializes as the `<position>` row does: §8.3.2 per item. */
        one.type = LXB_CSS_VALUE__POSITION;
        one.position = *p;
        out = css_value_parse_serialize(&vp, &one, LXB_CSS_PROPERTY_PERSPECTIVE_ORIGIN, LXB_CSS_NUMBER_FORM_CSSOM);
    }
    css_value_parse_end(&vp);
    return out;
}

bool css_position_compute_text(const char *text, size_t len, bool bg, JSContext *realm, const CssFontMetrics *font,
                               CssLength out[2])
{
    CssValueParse vp;
    const lxb_css_value_position_t *p;
    bool ok;

    css_value_parse_begin(&vp);
    p = pos_parse(&vp, text, len, bg);
    ok = p != NULL && css_position_compute(p, realm, font, out);
    css_value_parse_end(&vp);
    return ok;
}

static CssLength pos_pct(double pct)
{
    CssLength l;

    memset(&l, 0, sizeof l);
    l.kind = CSS_LENGTH_PERCENTAGE;
    l.px = css_px(0.0);
    l.pct = pct;
    l.keyword = CSS_KEYWORD_INVALID;
    return l;
}

static lxb_status_t pos_offset_text(const lxb_char_t *data, size_t len, void *ctx)
{
    char **buf = ctx;
    size_t have = *buf != NULL ? strlen(*buf) : 0;
    char *grown = realloc(*buf, have + len + 1);

    CHECK(grown != NULL, "css position: OOM serializing an offset");
    memcpy(grown + have, data, len);
    grown[have + len] = '\0';
    *buf = grown;
    return LXB_STATUS_OK;
}

/* One axis of a computed <position>: a keyword is a percentage, an offset from the near edge is the offset, and
   one from the far edge is 100% less it. The offset is resolved by core/css/css_length.h from lexbor's
   serialization of it, which is the one owner of a length's resolution. */
static bool pos_axis(JSContext *realm, const CssFontMetrics *font, const lxb_css_value_position_axis_t *axis,
                     CssLength *out)
{
    bool far = axis->keyword == LXB_CSS_VALUE_RIGHT || axis->keyword == LXB_CSS_VALUE_BOTTOM;
    char *text = NULL;
    CssLength len;
    bool ok;

    if (axis->offset.type == LXB_CSS_VALUE__UNDEF) {
        DCHECK(axis->keyword != LXB_CSS_VALUE__UNDEF, "a <position> axis with neither a keyword nor an offset");
        *out = pos_pct(axis->keyword == LXB_CSS_VALUE_CENTER ? 50.0 : far ? 100.0 : 0.0);
        return true;
    }
    CHECK(lxb_css_value_length_percentage_sr(&axis->offset, pos_offset_text, &text) == LXB_STATUS_OK && text,
          "css position: lexbor could not serialize an offset it parsed");
    ok = css_length_parse(realm, font, text, CSS_KEYWORDS_NONE, &len);
    DCHECKF(ok || strchr(text, '(') != NULL, "lexbor's <length-percentage> `%s` is no css_length value", text);
    free(text);
    if (!ok) return false;
    if (far) {
        switch (len.kind) {
        case CSS_LENGTH_PERCENTAGE:
            len.pct = 100.0 - len.pct;
            break;
        case CSS_LENGTH_ABSOLUTE:
            len.kind = CSS_LENGTH_CALCULATED;
            len.pct = 100.0;
            len.px = css_px_scale(len.px, -1.0);
            break;
        case CSS_LENGTH_CALCULATED:
            if (len.tree != NULL) {
                DFAIL("a far-edge <position> offset is a calculation tree; subtracting it from 100% needs "
                      "css_math.h to build a Sum node over the tree");
                return false;
            }
            len.pct = 100.0 - len.pct;
            len.px = css_px_scale(len.px, -1.0);
            break;
        case CSS_LENGTH_KEYWORD:
            DFAIL("css_length_parse answered a keyword with CSS_KEYWORDS_NONE");
            return false;
        }
    }
    *out = len;
    return true;
}

bool css_position_compute(const lxb_css_value_position_t *p, JSContext *realm, const CssFontMetrics *font,
                          CssLength out[2])
{
    DCHECK(p != NULL && font != NULL && out != NULL, "css position: a computed value of no position");
    return pos_axis(realm, font, &p->horizontal, &out[0]) && pos_axis(realm, font, &p->vertical, &out[1]);
}
