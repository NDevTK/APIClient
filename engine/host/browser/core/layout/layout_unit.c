/* Blink's LayoutUnit conversions. See layout_unit.h. */
#include <math.h>

#include "core/css/css_length.h"
#include "core/layout/layout_unit.h"

CssPx layout_unit_round(CssPx x)
{
    return css_px_atom_enclosed("Blink LayoutUnit::FromDoubleRound: round(x * 64) / 64", x, -1.0 / 128.0,
                                1.0 / 128.0, round(x.px * 64.0) / 64.0);
}

CssPx layout_unit_truncate(CssPx x)
{
    return css_px_atom_enclosed("Blink LayoutUnit(double): trunc(x * 64) / 64", x, -1.0 / 64.0, 1.0 / 64.0,
                                trunc(x.px * 64.0) / 64.0);
}
