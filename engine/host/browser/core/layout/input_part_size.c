/* The sizes of the controls made of parts. See input_part_size.h. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/font_metrics.h"
#include "core/dom/document.h"
#include "core/fonts/font_matching.h"
#include "core/fonts/harfbuzz_shaper.h"
#include "core/html/date_time_microsyntax.h"
#include "core/html/input_number.h"
#include "core/html/number_microsyntax.h"
#include "core/layout/control_text.h"
#include "core/layout/input_part_size.h"
#include "core/layout/layout_job.h"
#include "core/layout/layout_unit.h"

bool input_part_state(HtmlInputState state)
{
    switch (state) {
    case INPUT_STATE_RANGE: case INPUT_STATE_COLOR: case INPUT_STATE_FILE: case INPUT_STATE_DATE: case INPUT_STATE_MONTH:
    case INPUT_STATE_WEEK: case INPUT_STATE_TIME: case INPUT_STATE_DATETIME_LOCAL:
        return true;
    default:
        return false;
    }
}

/* A length of a control's own sheet or theme, at `el`'s effective zoom. */
static CssPx ip_px(lxb_dom_element_t *el, double px)
{
    return css_px(px * css_effective_zoom(el));
}

/* ---- text ----------------------------------------------------------------------------------------------------- */

/* The width of the code points `cp`, zero-terminated, shaped in `el`'s font as the control's text is: a run a face. */
static CssPx ip_advance(lxb_dom_element_t *el, const uint32_t *cp)
{
    FontFallbackList faces;
    CssPx size = css_font_size_px(el);
    double em = 0.0;
    size_t n = 0, lo, hi, i, count;

    css_font_fallback_list(el, &faces);
    while (cp[n] != 0) n++;
    for (lo = 0; lo < n && size.px != 0.0; lo = hi) {
        HarfBuzzShapeRequest q = { .face = font_matching_font_for_character(&faces, cp[lo], NULL), .font_size_px = size.px,
                                   .script = USCRIPT_LATIN };
        LayoutJobCommit commit;
        HarfBuzzGlyph *g;

        for (hi = lo + 1; hi < n && font_matching_font_for_character(&faces, cp[hi], NULL) == q.face; hi++) {}
        /* HarfBuzz keeps a face's shaping plans, which outlive the job. */
        layout_job_commit_begin(&commit, NULL, NULL);
        count = harfbuzz_shaper_shape(&q, cp, n, lo, hi - lo, &g);
        for (i = 0; i < count; i++) em += g[i].x_advance / 65536.0 / size.px;
        free(g);
        layout_job_commit_end(&commit);
    }
    font_fallback_list_free(&faces);
    return css_px_scale(size, em);
}

static CssPx ip_ascii(lxb_dom_element_t *el, const char *s)
{
    uint32_t cp[16];
    size_t n = strlen(s), i;

    DCHECK(n < sizeof cp / sizeof cp[0], "a date or time field's text is longer than any its locale has");
    for (i = 0; i <= n; i++) cp[i] = (unsigned char)s[i];
    return ip_advance(el, cp);
}

/* Where a line `line` tall puts the baseline of a font of ascent `a` and descent `d`: its floored half-leading and ascent
   (Blink's CalculateLeadingSpace). */
static CssPx ip_line_baseline(CssPx line, CssPx a, CssPx d)
{
    CssPx lead = css_px_sub(line, css_px_add(a, d));

    return css_px_add(a, css_px_atom("Blink CalculateLeadingSpace: floor(leading / 2)", &lead, 1, floor(lead.px / 2.0)));
}

/* ---- the file button and its label ------------------------------------------------------------------------------ */

/* The button's border box about its line, 2px of border and 1px of padding on each side, in the small control font's
   family at the control's size, and the label's line beside it: `*ascent` and `*descent` of the line box the two make. */
static void ip_file_line(lxb_dom_element_t *el, CssPx *ascent, CssPx *descent)
{
    JSContext *realm = document_active_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document));
    FontFallbackFace face;
    CssPx size = css_font_size_px(el), line, button_line, button_ascent;

    /* The small control font's family is Arial, which a machine may lack. */
    if (!font_matching_installed_family(NULL, "Arial", NULL, 0, FONT_REQUEST_NORMAL, &face)) face.id = css_first_available_font(el);
    button_line = font_metrics_normal_line_height_px(realm, face.id, size);
    button_ascent = css_px_add(ip_px(el, 3.0), ip_line_baseline(button_line, font_metrics_ascent_px(realm, face.id, size),
                                                             font_metrics_descent_px(realm, face.id, size)));
    line = css_used_line_height_px(el);
    *ascent = ip_line_baseline(line, css_font_ascent_px(el), css_font_descent_px(el));
    *descent = css_px_max(css_px_sub(line, *ascent),
                          css_px_sub(css_px_add(button_line, ip_px(el, 6.0)), button_ascent));
    *ascent = css_px_max(*ascent, button_ascent);
}

/* ---- the date and time fields ----------------------------------------------------------------------------------- */

/* One field's width: 1px of padding on each side of the wider of its placeholder and its greatest value. */
static CssPx ip_field(lxb_dom_element_t *el, const char *placeholder, const char *greatest)
{
    return css_px_add(css_px_max(ip_ascii(el, placeholder), ip_ascii(el, greatest)), ip_px(el, 2.0));
}

static const char *ip_attribute(lxb_dom_element_t *el, const char *name, size_t *len)
{
    *len = 0;
    return (const char *)lxb_dom_element_get_attribute(el, (const lxb_char_t *)name, strlen(name), len);
}

/* The year field, whose greatest value is the `max` attribute's year, or 275760, the last year of ECMAScript's time range
   (HTML §4.10.5.1.7 "Date state" and its siblings convert through it). */
static CssPx ip_year(lxb_dom_element_t *el, HtmlInputState state)
{
    size_t len;
    const char *max = ip_attribute(el, "max", &len);
    char greatest[8] = "275760";
    int64_t year = 0;
    HtmlDate d;
    HtmlMonth m;
    HtmlWeek w;
    HtmlDateTime dt;

    if (max != NULL) {
        if (state == INPUT_STATE_DATE && html_parse_date_string(max, len, &d)) year = d.year;
        else if (state == INPUT_STATE_MONTH && html_parse_month_string(max, len, &m)) year = m.year;
        else if (state == INPUT_STATE_WEEK && html_parse_week_string(max, len, &w)) year = w.year;
        else if (state == INPUT_STATE_DATETIME_LOCAL && html_parse_local_date_and_time_string(max, len, &dt))
            year = dt.date.year;
    }
    if (year > 0 && year < 275760) snprintf(greatest, sizeof greatest, "%d", (int)year);
    return ip_field(el, state == INPUT_STATE_DATE || state == INPUT_STATE_DATETIME_LOCAL ? "yyyy" : "----", greatest);
}

static CssPx ip_date(lxb_dom_element_t *el, HtmlInputState state)
{
    CssPx slash = ip_ascii(el, "/");

    return css_px_add(css_px_add(ip_field(el, "mm", "12"), css_px_add(slash, ip_field(el, "dd", "31"))),
                      css_px_add(slash, ip_year(el, state)));
}

/* Takes into `*seconds` and `*millis` whether time `t` has seconds and a fraction to show. */
static void ip_time_shows(const HtmlTime *t, bool *seconds, bool *millis)
{
    if (t->second != 0.0) *seconds = true;
    if (t->second != floor(t->second) || t->fraction_digits > 0) *seconds = *millis = true;
}

/* Which of the second and millisecond fields a time shows: those that the value, the `min` attribute (the step base) or
   the step (HTML §4.10.5.3.8 "The step attribute") can make other than zero. */
static void ip_time_fields(lxb_dom_element_t *el, HtmlInputState state, bool *seconds, bool *millis)
{
    size_t len, vlen;
    const char *min = ip_attribute(el, "min", &len), *step;
    lxb_char_t *value = control_shown_value(el, &vlen);
    HtmlDateTime dt;
    HtmlTime t;
    double s;

    *seconds = *millis = false;
    if (state == INPUT_STATE_TIME) {
        if (html_parse_time_string((const char *)value, vlen, &t)) ip_time_shows(&t, seconds, millis);
        if (min != NULL && html_parse_time_string(min, len, &t)) ip_time_shows(&t, seconds, millis);
    } else {
        if (html_parse_local_date_and_time_string((const char *)value, vlen, &dt)) ip_time_shows(&dt.time, seconds, millis);
        if (min != NULL && html_parse_local_date_and_time_string(min, len, &dt)) ip_time_shows(&dt.time, seconds, millis);
    }
    lexbor_free(value);
    step = ip_attribute(el, "step", &len);
    if (step != NULL && html_parse_floating_point(step, len, &s, NULL) && s > 0.0) {
        if (fmod(s, 60.0) != 0.0) *seconds = true;
        if (s != floor(s)) *millis = true;
    }
}

static CssPx ip_time(lxb_dom_element_t *el, HtmlInputState state)
{
    static const uint32_t NARROW_NO_BREAK_SPACE[] = { 0x202F, 0 };
    CssPx colon = ip_ascii(el, ":"), w = css_px_add(ip_field(el, "--", "12"), css_px_add(colon, ip_field(el, "--", "59")));
    bool seconds, millis;

    ip_time_fields(el, state, &seconds, &millis);
    if (seconds) w = css_px_add(w, css_px_add(colon, ip_field(el, "--", "59")));
    if (millis) w = css_px_add(w, css_px_add(ip_ascii(el, "."), ip_field(el, "---", "999")));
    w = css_px_add(w, ip_advance(el, NARROW_NO_BREAK_SPACE));
    return css_px_add(w, css_px_max(ip_field(el, "--", "AM"), ip_field(el, "--", "PM")));
}

static CssPx ip_month_name(lxb_dom_element_t *el)
{
    static const char *const NAME[] = { "January", "February", "March", "April", "May", "June", "July", "August",
                                        "September", "October", "November", "December" };
    CssPx w = ip_field(el, "---------", "");
    size_t i;

    for (i = 0; i < sizeof NAME / sizeof NAME[0]; i++) w = css_px_max(w, ip_field(el, "", NAME[i]));
    return w;
}

/* The picker's indicator beside the fields: 1em square with 2px about it, and a time's 1.05em with 3px and 8px before it. */
static void ip_indicator(lxb_dom_element_t *el, HtmlInputState state, CssPx *inline_size, CssPx *block_size)
{
    CssPx size = css_font_size_px(el);

    if (state == INPUT_STATE_TIME) {
        *block_size = css_px_add(layout_unit_truncate(css_px_scale(size, 1.05)), ip_px(el, 6.0));
        *inline_size = css_px_add(*block_size, ip_px(el, 8.0));
    } else {
        *inline_size = *block_size = css_px_add(layout_unit_truncate(size), ip_px(el, 4.0));
    }
}

/* The fields' line, 1px of padding above and below it. */
static CssPx ip_fields_block(lxb_dom_element_t *el)
{
    return css_px_add(css_used_line_height_px(el), ip_px(el, 2.0));
}

static void ip_fields_size(lxb_dom_element_t *el, HtmlInputState state, CssPx *inline_size, CssPx *block_size)
{
    CssPx w, picker_w, picker_h;

    switch (state) {
    case INPUT_STATE_DATE: w = ip_date(el, state); break;
    case INPUT_STATE_TIME: w = ip_time(el, state); break;
    case INPUT_STATE_MONTH:
        w = css_px_add(ip_month_name(el), css_px_add(ip_ascii(el, " "), ip_year(el, state)));
        break;
    case INPUT_STATE_WEEK:
        w = css_px_add(css_px_add(ip_ascii(el, "Week "), ip_field(el, "--", "53")),
                       css_px_add(ip_ascii(el, ", "), ip_year(el, state)));
        break;
    default:
        DCHECK(state == INPUT_STATE_DATETIME_LOCAL, "date and time fields were sized for another control");
        w = css_px_add(ip_date(el, state), css_px_add(ip_ascii(el, ", "), ip_time(el, state)));
        break;
    }
    ip_indicator(el, state, &picker_w, &picker_h);
    *inline_size = css_px_add(css_px_atom("Blink DateTimeEditElement: ceil(width)", &w, 1, ceil(w.px)), picker_w);
    *block_size = css_px_max(ip_fields_block(el), picker_h);
}

/* ---- the entries -------------------------------------------------------------------------------------------------- */

void input_part_default_size(lxb_dom_element_t *el, HtmlInputState state, CssPx *inline_size, CssPx *block_size)
{
    CssPx zero, descent;

    switch (state) {
    case INPUT_STATE_RANGE:
        *inline_size = ip_px(el, 129.0);
        *block_size = ip_px(el, 16.0);
        return;
    case INPUT_STATE_COLOR:
        /* The swatch's border inside its wrapper's 4px and 2px of padding; the sheet gives the control's own size. */
        *inline_size = ip_px(el, 6.0);
        *block_size = ip_px(el, 10.0);
        return;
    case INPUT_STATE_FILE:
        zero = css_px_scale(ip_ascii(el, "0"), 34.0);
        *inline_size = css_px_atom("Blink LayoutFileUploadControl: ceil(34 zeros)", &zero, 1, ceil(zero.px));
        ip_file_line(el, block_size, &descent);
        *block_size = css_px_add(*block_size, descent);
        return;
    default:
        DCHECK(input_part_state(state), "a control with no parts was asked for their size");
        ip_fields_size(el, state, inline_size, block_size);
        return;
    }
}

CssPx input_part_baseline(lxb_dom_element_t *el, HtmlInputState state, CssPx content, CssPx border_end)
{
    CssPx ascent, descent, block, offset;

    switch (state) {
    case INPUT_STATE_RANGE:
        return border_end;
    case INPUT_STATE_COLOR:
        return css_px_sub(content, ip_px(el, 4.0));
    case INPUT_STATE_FILE:
        ip_file_line(el, &ascent, &descent);
        return ascent;
    default:
        DCHECK(input_part_state(state), "a control with no parts was asked for their baseline");
        block = ip_fields_block(el);
        offset = layout_unit_truncate(css_px_scale(css_px_max(css_px_sub(content, block), css_px(0.0)), 0.5));
        ascent = ip_line_baseline(css_used_line_height_px(el), css_font_ascent_px(el), css_font_descent_px(el));
        return css_px_add(offset, css_px_add(ip_px(el, 1.0), ascent));
    }
}

double input_part_slider_position(lxb_dom_element_t *el)
{
    size_t len;
    lxb_char_t *value = control_shown_value(el, &len);
    InputStepRange r;
    double v;
    bool parsed = html_parse_floating_point((const char *)value, len, &v, NULL);

    lexbor_free(value);
    input_step_range_of(el, INPUT_STATE_RANGE, &r);
    if (!parsed || r.max <= r.min) return 0.0;
    return fmin(fmax((v - r.min) / (r.max - r.min), 0.0), 1.0);
}

uint32_t input_part_color(lxb_dom_element_t *el)
{
    size_t len;
    lxb_char_t *value = control_shown_value(el, &len);
    uint32_t rgb = len == 7 && value[0] == '#' ? (uint32_t)strtoul((const char *)value + 1, NULL, 16) : 0;

    lexbor_free(value);
    return rgb & 0xffffff;
}
