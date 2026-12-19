#include "test_forced_rows.h"

/* The rows of the `buttonlayout` document (fixture/buttonlayout.h): each box's border box in the viewport,
   WxH@X_Y, and the click page label's offset from its button's top and its height; Chrome for Testing
   155.0.8059.84 gives every value they expect. */
static void probes_buttonlayout(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "20x10@40_20", "an inline-block button's content is not centred on its block axis" },
        { "b", "20x10@40_120", "a block button's content is not centred" },
        { "c", "20x10@0_200", "a flex button's content was moved; flex layout places it" },
        { "d", "20x10@40_320", "`align-content: start` moved a button's centred content" },
        { "e", "20x10@40_420", "`align-content: end` moved a button's centred content" },
        { "f", "20x40@40_500", "content taller than its button does not start at the top" },
        { "g", "114x64@0_600", "a button with padding and border is not 114x64" },
        { "gi", "20x10@47_627", "content is not centred in the content box inside padding and border" },
        { "h", "20x10@0_715", "two block children are not centred as one" },
        { "i", "100x10@0_800", "an auto-height button is not as tall as its content" },
        { "ii", "20x10@40_800", "an auto-height button's content is not at its top" },
        { "j", "20x10@40_920", "a `min-height` button's content is not centred" },
        { "k", "20x10@0_1000", "a grid button's content was moved; grid layout places it" },
        { "l", "20x10@0_1125", "an absolutely positioned child's static position is not centred" },
        { "m", "20x10@0_1220", "a float is not centred with the content it belongs to" },
        { "n", "20x10.015625@40_1319.984375", "the centring half is not truncated to 1/64 px" },
        { "o", "20x10@0_1425", "a block child's top margin is not inside the centred content" },
        { "p", "20x10@40_1520.5", "an odd slack is not halved" },
        { "q", "20x10@40_1620", "an `overflow: hidden` button's content is not centred" },
        { "r", "20x10@40_1720", "a size-contained button does not centre its laid-out content" },
        { "s", "20x10@40_1820", "a layout-contained button's content is not centred" },
        { "t", "20x10@100_1920", "a sibling is not aligned to the button's centred baseline" },
        { "u", "20x10@100_2000", "an inline-block's baseline control moved" },
        { "v", "20x10@100_2120", "a flex container's baseline does not come from the centred line" },
        { "z", "13.5x20", "the click page's label is not 13.5px below its button's top and 20px tall" },
    };
    const char *bl_why = NULL; int bl_tt = !!strstr(js, "\"/api/buttonlayout\"");
    unsigned i;

    fold_row(&bl_tt, &bl_why, bl_tt,
             "NOT REACHED: there is no /api/buttonlayout record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&bl_tt, &bl_why, param_value_is(js, "/api/buttonlayout", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "button-layout", bl_tt, "/api/buttonlayout", SESS_EXPLORE, bl_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_buttonlayout);
