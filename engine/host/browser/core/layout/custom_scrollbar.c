/* See custom_scrollbar.h. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/css/selectors/pseudo_const.h>
#include <lexbor/selectors/selectors.h>

#include "check.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/css/css_style_declaration.h"
#include "core/layout/custom_scrollbar.h"

#define CS_ID(name) LXB_CSS_SELECTOR_PSEUDO_ELEMENT__WEBKIT_SCROLLBAR##name
#define CS_STATE(name) LXB_SELECTORS_SCROLLBAR_##name

/* Whether `el` has a rule for `id`: a part's own where it is the part. Its style is read first, which builds the match. */
static bool cs_styled(lxb_dom_element_t *el, lxb_css_selector_pseudo_element_id_t id)
{
    (void)css_computed_display(el);
    return css_cascade_pass_pseudo_styled(el, id);
}

/* ComputedStyle::UsesStandardScrollbarStyle. */
static bool cs_is_standard(lxb_dom_element_t *el)
{
    char *color;
    bool standard;

    if (!css_computed_keyword_is(el, "scrollbar-width", CSS_KEYWORD_AUTO)) return true;
    color = css_computed_value(el, "scrollbar-color");
    standard = color != NULL && strcmp(color, "auto") != 0;
    free(color);
    return standard;
}

/* ComputedStyle::HasCustomScrollbarStyle. */
static bool cs_is(lxb_dom_element_t *el)
{
    return !cs_is_standard(el) && cs_styled(el, LXB_CSS_SELECTOR_PSEUDO_ELEMENT__WEBKIT_SCROLLBAR);
}

lxb_dom_element_t *custom_scrollbar_source(lxb_dom_element_t *el, lxb_dom_element_t *root, lxb_dom_element_t *body)
{
    if (el != NULL) return cs_is(el) ? el : NULL;
    if (cs_is_standard(root)) return NULL;
    if (body != NULL && cs_is(body)) return body;
    return cs_is(root) ? root : NULL;
}

/* SelectorChecker::CheckScrollbarPseudoClass's `:hover` and `:active` of `part`, SCROLLBAR_PART_NONE for the track. */
static uint32_t cs_pointed(ScrollbarPart part, ScrollbarPart over, ScrollbarPart held)
{
    const ScrollbarPart at[2] = { over, held };
    static const uint32_t STATE[2] = { CS_STATE(HOVER), CS_STATE(ACTIVE) };
    uint32_t state = 0;

    for (int k = 0; k < 2; k++)
        if (part == SCROLLBAR_PART_BAR ? at[k] != SCROLLBAR_PART_NONE
            : part == SCROLLBAR_PART_NONE ? at[k] >= SCROLLBAR_PART_BACK_TRACK && at[k] <= SCROLLBAR_PART_THUMB : at[k] == part)
            state |= STATE[k];
    return state;
}

/* The part, and whether it is there. */
static bool cs_part_ask(lxb_dom_element_t *source, lxb_css_selector_pseudo_element_id_t id, uint32_t state, lxb_dom_element_t **out)
{
    lxb_dom_element_t *part = css_cascade_pass_scrollbar_part(source, id, state);

    if (!cssom_style_ask(part)) return false;
    *out = cs_styled(part, id) && !css_computed_display_is(part, CSS_KEYWORD_NONE) ? part : NULL;
    return true;
}

/* LayoutCustomScrollbarPart::ComputeSize: `automatic` for `auto` and the intrinsic keywords. */
static int cs_length(CssLength len, double ratio, int container, int automatic)
{
    if (len.kind == CSS_LENGTH_KEYWORD) return automatic;
    if (len.kind == CSS_LENGTH_ABSOLUTE) return (int)(len.px.px * ratio);
    return (int)(css_length_resolve_pct(len, css_px(container / ratio)).px * ratio);
}

/* ComputeWidth and ComputeHeight. */
static int cs_size(lxb_dom_element_t *part, bool vertical, double ratio, int container, int automatic)
{
    const CssLength least = css_computed_length(part, vertical ? "min-height" : "min-width");
    const CssLength most = css_computed_length(part, vertical ? "max-height" : "max-width");
    int size = cs_length(css_computed_length(part, vertical ? "height" : "width"), ratio, container, automatic);

    if (!css_length_is_keyword(most, CSS_KEYWORD_NONE)) size = (int)fmin(size, cs_length(most, ratio, container, automatic));
    if (!css_length_is_keyword(least, CSS_KEYWORD_AUTO)) size = (int)fmax(size, cs_length(least, ratio, container, automatic));
    return size;
}

/* A margin of `part`, which ToInt cuts; an `auto` one is none. */
static int cs_margin(lxb_dom_element_t *part, const char *name, double ratio)
{
    const CssLength len = css_computed_length(part, name);

    return len.kind == CSS_LENGTH_KEYWORD ? 0 : cs_length(len, ratio, 0, 0);
}

static uint32_t cs_axis(bool side) { return side ? CS_STATE(VERTICAL) : CS_STATE(HORIZONTAL); }

bool custom_scrollbar_thickness_ask(lxb_dom_element_t *source, bool side, double ratio, int *out)
{
    lxb_dom_element_t *bar;

    /* Whether it has anything to scroll is not told while the room it takes is found out, nor is it in Chrome. */
    if (!cs_part_ask(source, LXB_CSS_SELECTOR_PSEUDO_ELEMENT__WEBKIT_SCROLLBAR, cs_axis(side) | CS_STATE(ENABLED), &bar))
        return false;
    *out = bar == NULL ? 0 : cs_size(bar, !side, ratio, 0, scrollbar_theme_thickness(ratio, false));
    return true;
}

/* A button is there under any `display` where the platform's bars have one there, and else under `block` alone; no platform
   Chrome runs on has the two that point the other way. */
static bool cs_button_ask(lxb_dom_element_t *source, uint32_t state, bool platform, lxb_dom_element_t **out)
{
    if (platform) state |= CS_STATE(SINGLE_BUTTON);
    if (!cs_part_ask(source, CS_ID(_BUTTON), state, out)) return false;
    if (*out != NULL && !platform && !css_computed_display_is(*out, CSS_KEYWORD_BLOCK)) *out = NULL;
    return true;
}

/* BackButtonStart, ForwardButtonStart, BackButtonEnd and ForwardButtonEnd, from the bar's beginning on, and the pieces of the track
   before the thumb and after it. */
static const uint32_t CS_BUTTON[4] = { CS_STATE(DECREMENT) | CS_STATE(START), CS_STATE(INCREMENT) | CS_STATE(START),
                                       CS_STATE(DECREMENT) | CS_STATE(END), CS_STATE(INCREMENT) | CS_STATE(END) };
static const uint32_t CS_PIECE[2] = { CS_STATE(DECREMENT) | CS_STATE(START) | CS_STATE(SINGLE_BUTTON),
                                      CS_STATE(INCREMENT) | CS_STATE(END) | CS_STATE(SINGLE_BUTTON) };

static void cs_add(CustomScrollbar *b, lxb_dom_element_t *style, int along, int length)
{
    if (style == NULL || length <= 0) return;
    DCHECK(b->n < CUSTOM_SCROLLBAR_PARTS, "a scroll bar has more parts than CustomScrollbarTheme paints");
    b->part[b->n++] = (CustomScrollbarPart){ style, along, length };
}

bool custom_scrollbar_ask(lxb_dom_element_t *source, bool side, double ratio, int length, int visible, int total, bool corner,
                          ScrollbarPart over, ScrollbarPart held, CustomScrollbar *out)
{
    const uint32_t state = cs_axis(side) | (total > visible ? CS_STATE(ENABLED) : CS_STATE(DISABLED)) |
                           (corner ? CS_STATE(CORNER_PRESENT) : 0);
    const char *const begin = side ? "margin-top" : "margin-left", *const end = side ? "margin-bottom" : "margin-right";
    const int thick = scrollbar_theme_thickness(ratio, false);
    lxb_dom_element_t *bar, *button[4], *track, *piece[2], *thumb;
    int *const size = out->button;

    memset(out, 0, sizeof *out);
    if (!cs_part_ask(source, LXB_CSS_SELECTOR_PSEUDO_ELEMENT__WEBKIT_SCROLLBAR,
                     state | cs_pointed(SCROLLBAR_PART_BAR, over, held), &bar) ||
        !cs_part_ask(source, CS_ID(_TRACK), state | cs_pointed(SCROLLBAR_PART_NONE, over, held), &track) ||
        !cs_part_ask(source, CS_ID(_THUMB), state | cs_pointed(SCROLLBAR_PART_THUMB, over, held), &thumb))
        return false;
    for (int k = 0; k < 4; k++) {
        if (!cs_button_ask(source, state | CS_BUTTON[k] | cs_pointed((ScrollbarPart)(SCROLLBAR_PART_BACK_BUTTON_START + k), over, held),
                           k == 0 || k == 3, &button[k]))
            return false;
        size[k] = button[k] == NULL ? 0 : cs_size(button[k], side, ratio, length, thick);
    }
    for (int k = 0; k < 2; k++)
        if (!cs_part_ask(source, CS_ID(_TRACK_PIECE),
                         state | CS_PIECE[k] | cs_pointed((ScrollbarPart)(SCROLLBAR_PART_BACK_TRACK + k), over, held), &piece[k]))
            return false;
    out->before = size[0] + size[1];
    out->after = size[2] + size[3];
    cs_add(out, bar, 0, length);
    out->track = length;
    /* CustomScrollbarTheme::HasButtons and TrackRect: where the buttons have no room there are none, and the track is the bar. */
    if (out->before + out->after <= length) {
        cs_add(out, button[0], 0, size[0]);
        cs_add(out, button[2], length - out->after, size[2]);
        cs_add(out, button[1], size[0], size[1]);
        cs_add(out, button[3], length - size[3], size[3]);
        out->track_at = out->before + (track != NULL ? cs_margin(track, begin, ratio) : 0);
        out->track = length - out->track_at - out->after - (track != NULL ? cs_margin(track, end, ratio) : 0);
    } else {
        out->before = out->after = 0;
        memset(out->button, 0, sizeof out->button);
    }
    cs_add(out, track, out->track_at, out->track);
    /* ConstrainTrackRectToTrackPieces. */
    for (int k = 0; k < 2; k++) {
        const int margin = piece[k] != NULL ? cs_margin(piece[k], k == 0 ? begin : end, ratio) : 0;

        out->track -= margin;
        if (k == 0) out->track_at += margin;
    }
    if (out->track < 0) out->track = 0;
    cs_add(out, piece[0], out->track_at, out->track);
    if (total > visible)
        out->thumb = scrollbar_theme_thumb_length(out->track, visible, total,
                                                  thumb != NULL ? cs_size(thumb, side, ratio, length,
                                                                          scrollbar_theme_minimum_thumb(ratio, false)) : 0);
    out->thumb_style = thumb;
    return true;
}

bool custom_scrollbar_corner_ask(lxb_dom_element_t *source, lxb_dom_element_t **out)
{
    return cs_part_ask(source, CS_ID(_CORNER), 0, out);
}

bool custom_scrollbar_styles_ask(lxb_dom_element_t *el, lxb_dom_element_t *out[CUSTOM_SCROLLBAR_STYLES], int *n)
{
    static const lxb_css_selector_pseudo_element_id_t WHOLE[3] = { LXB_CSS_SELECTOR_PSEUDO_ELEMENT__WEBKIT_SCROLLBAR, CS_ID(_TRACK),
                                                                   CS_ID(_THUMB) };
    lxb_dom_element_t *part;

    *n = 0;
    if (!cs_is(el)) return true;
    for (int side = 0; side < 2; side++) {
        const uint32_t state = cs_axis(side == 1) | CS_STATE(ENABLED);

        for (int k = 0; k < 9; k++) {
            if (!(k < 3   ? cs_part_ask(el, WHOLE[k], state, &part)
                  : k < 7 ? cs_button_ask(el, state | CS_BUTTON[k - 3], k == 3 || k == 6, &part)
                          : cs_part_ask(el, CS_ID(_TRACK_PIECE), state | CS_PIECE[k - 7], &part)))
                return false;
            if (part != NULL) out[(*n)++] = part;
        }
    }
    if (!custom_scrollbar_corner_ask(el, &part)) return false;
    if (part != NULL) out[(*n)++] = part;
    return true;
}
