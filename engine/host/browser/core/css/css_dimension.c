/* CSS Values and Units 4 §7 "Other Quantities". See css_dimension.h for why the three families that need no
 * realm live apart from §6's `<length>`, and why every entry takes a span. The unit identifiers are lexbor's
 * unit registry (lexbor/css/unit); this file holds each family's ratios to its canonical unit. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/css/unit.h>
#include <lexbor/css/unit/const.h>

#include "check.h"
#include "core/css/css_dimension.h"

typedef const lxb_css_data_t *(*CssDimUnitGroup)(const lxb_char_t *name, size_t length);

/* The registry row of a dimension token's unit in one of lexbor's unit groups, or NULL when the unit is not in
   that group. Lexbor matches ASCII case-insensitively, as CSS compares unit identifiers. The empty span names
   no unit and is answered here, because the registry's hash reads a key's first and last bytes. */
static const lxb_css_data_t *css_dim_unit(const char *unit, size_t unit_len, CssDimUnitGroup group)
{
    DCHECK(unit != NULL || unit_len == 0,
           "a CSS dimension's unit was asked about through a NULL span with a non-zero length — a dimension "
           "token names its unit inside the buffer it was tokenized from, so an absent pointer is a caller "
           "that lost the buffer");
    if (unit_len == 0) return NULL;
    return group((const lxb_char_t *)unit, unit_len);
}

/* css-values-4 §10.7.1 "Numeric Constants: e, pi" prints pi to the digits below and §7.1 states the radian in
   terms of it ("There are 2π radians in a full circle"), so the two agree by construction rather than by a
   platform's `M_PI`. */
#define CSS_DIM_PI 3.1415926535897932

bool css_angle_unit(const char *unit, size_t unit_len)
{
    return css_dim_unit(unit, unit_len, lxb_css_unit_angle_by_name) != NULL;
}

bool css_angle_deg(const char *unit, size_t unit_len, double n, double *deg)
{
    const lxb_css_data_t *u;

    DCHECK(deg != NULL, "§7.1's canonical angle was asked for with nowhere to put it");
    u = css_dim_unit(unit, unit_len, lxb_css_unit_angle_by_name);
    if (u == NULL) return false;
    switch (u->unique) {
    case LXB_CSS_UNIT_DEG:  *deg = n; return true;
    case LXB_CSS_UNIT_GRAD: *deg = n * 360.0 / 400.0; return true;
    case LXB_CSS_UNIT_RAD:  *deg = n * 180.0 / CSS_DIM_PI; return true;
    case LXB_CSS_UNIT_TURN: *deg = n * 360.0; return true;
    }
    DFAIL("lexbor's angle unit group holds a unit §7.1's conversion has no ratio for; add its ratio here");
    return false;
}

bool css_time_unit(const char *unit, size_t unit_len)
{
    return css_dim_unit(unit, unit_len, lxb_css_unit_duration_by_name) != NULL;
}

bool css_time_s(const char *unit, size_t unit_len, double n, double *s)
{
    const lxb_css_data_t *u;

    DCHECK(s != NULL, "§7.2's canonical duration was asked for with nowhere to put it");
    u = css_dim_unit(unit, unit_len, lxb_css_unit_duration_by_name);
    if (u == NULL) return false;
    switch (u->unique) {
    case LXB_CSS_UNIT_S:  *s = n; return true;
    case LXB_CSS_UNIT_MS: *s = n / 1000.0; return true;
    }
    DFAIL("lexbor's duration unit group holds a unit §7.2's conversion has no ratio for; add its ratio here");
    return false;
}

bool css_frequency_unit(const char *unit, size_t unit_len)
{
    return css_dim_unit(unit, unit_len, lxb_css_unit_frequency_by_name) != NULL;
}

bool css_frequency_hz(const char *unit, size_t unit_len, double n, double *hz)
{
    const lxb_css_data_t *u;

    DCHECK(hz != NULL, "§7.3's canonical frequency was asked for with nowhere to put it");
    u = css_dim_unit(unit, unit_len, lxb_css_unit_frequency_by_name);
    if (u == NULL) return false;
    switch (u->unique) {
    case LXB_CSS_UNIT_HZ:  *hz = n; return true;
    case LXB_CSS_UNIT_KHZ: *hz = n * 1000.0; return true;
    }
    DFAIL("lexbor's frequency unit group holds a unit §7.3's conversion has no ratio for; add its ratio here");
    return false;
}

bool css_resolution_unit(const char *unit, size_t unit_len)
{
    return css_dim_unit(unit, unit_len, lxb_css_unit_resolution_by_name) != NULL;
}

bool css_resolution_dppx(const char *unit, size_t unit_len, double n, double *dppx)
{
    const lxb_css_data_t *u;

    DCHECK(dppx != NULL, "§7.4's canonical resolution was asked for with nowhere to put it");
    u = css_dim_unit(unit, unit_len, lxb_css_unit_resolution_by_name);
    if (u == NULL) return false;
    switch (u->unique) {
    case LXB_CSS_UNIT_DPPX:
    case LXB_CSS_UNIT_X:    *dppx = n; return true;
    case LXB_CSS_UNIT_DPI:  *dppx = n / 96.0; return true;
    case LXB_CSS_UNIT_DPCM: *dppx = n * 2.54 / 96.0; return true;
    }
    DFAIL("lexbor's resolution unit group holds a unit §7.4's conversion has no ratio for; add its ratio here");
    return false;
}
