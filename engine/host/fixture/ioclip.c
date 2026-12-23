#include "test_forced_rows.h"

/* The rows of the `ioclip` document (fixture/ioclip.h): each target's first entry, isIntersecting, the ratio in
   thousandths and three rectangles WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_ioclip(const char *js, Probe *tab, int *n) {
    static const struct { const char *group, *key, *want, *why; } ROWS[] = {
        { "io-scroll-margin", "a", "T200,i50x10@0_100,r1280x300@0_0,t50x50@0_100",
          "a 10px scroll margin does not dilate a scroll container's clip rect" },
        { "io-scroll-margin", "b", "T200,i50x10@0_400,r1280x300@0_300,t50x50@0_400",
          "a percentage scroll margin is not resolved against the clip rect" },
        { "io-scroll-margin", "c", "T200,i50x10@0_700,r1280x300@0_600,t50x50@0_700",
          "a four-value scroll margin does not dilate each edge by its own value" },
        { "io-scroll-margin", "d", "T200,i50x10@0_1000,r1280x300@0_900,t50x50@0_1000",
          "nested scroll containers do not each clip with their scroll margin" },
        { "io-scroll-margin", "e", "T400,i50x20@0_1320,r1280x300@0_1200,t50x50@0_1320",
          "an outer scroll container's dilated clip does not cut an inner one's" },
        { "io-scroll-margin", "f", "T200,i50x10@10_1610,r1280x300@0_1500,t50x50@10_1610",
          "a scroll container's clip rect is not its padding box inside a border" },
        { "io-scroll-margin", "g", "T200,i10x50@100_1800,r1280x300@0_1800,t50x50@100_1800",
          "a flex scroll container's clip is not dilated on the inline axis" },
        { "io-scroll-margin", "k", "T100,i50x5@0_3105,r1280x300@0_3000,t50x50@0_3105",
          "a scrolled scroll container's clip does not stay at its scrollport" },
        { "io-scroll-margin", "l", "T300,i50x15@13_3409,r1280x300@0_3300,t50x50@13_3409",
          "a scroll container's clip rect is not its padding box inside padding and border" },
        { "io-scroll-margin", "q", "T200,i50x10@0_4900,r1280x300@0_4800,t50x50@0_4900",
          "a percentage scroll margin is not resolved against the height for the top and bottom edges" },
        { "io-scroll-margin", "s", "T200,i50x10@0_5500,r1280x330@0_5400,t50x50@0_5500",
          "bottom-only percentage margins dilate the wrong edge or basis" },
        { "io-scroll-margin", "x", "T100,i50x5@0_7000,r1280x300@0_6900,t50x50@0_7000",
          "an absolutely positioned target is not clipped by its positioned scroll container" },
        { "io-content-clip", "h", "T0,i50x0@0_2200,r1280x300@0_2100,t50x50@0_2200",
          "`overflow: clip` takes a scroll margin or does not clip edge-inclusively" },
        { "io-content-clip", "i", "T1000,i50x50@0_2500,r1280x300@0_2400,t50x50@0_2500",
          "`overflow-x: clip` clipped the block axis" },
        { "io-content-clip", "j", "T0,i50x0@0_2800,r1280x300@0_2700,t50x50@0_2800",
          "paint containment takes a scroll margin or does not clip" },
        { "io-content-clip", "p", "T0,i20x0@80_4600,r1280x300@0_4500,t50x50@80_4600",
          "a one-axis scrollable value does not clip both axes" },
        { "io-content-clip", "v", "F0,i0x0@0_0,r1280x300@0_6300,t50x50@0_6500",
          "a target a scroll container clips away is reported intersecting or with a nonzero rectangle" },
        { "io-content-clip", "w", "F0,i0x0@0_0,r1280x300@0_6600,t50x50@0_6800",
          "`overflow: clip` took a 200px scroll margin" },
        { "io-content-clip", "y", "F0,i0x0@0_0,r1280x300@0_7200,t50x50@0_7260",
          "an inner `overflow: clip` that excludes the target is not decisive" },
        { "io-root-rect", "m", "T300,i50x15@13_3709,r114x112@2_3602,t50x50@13_3709",
          "an element root's rect is not its padding area, or its scroll margin is not applied to the intersection" },
        { "io-root-rect", "n", "T440,i50x22@0_4000,r120x120@-10_3890,t50x50@0_4000",
          "a scrollable root's scroll margin is not resolved against its root-margin-dilated rectangle" },
        { "io-root-rect", "o", "T80,i50x4@7_4307,r108x108@3_4203,t50x50@7_4307",
          "a clipping, non-scrollable root took a scroll margin or is not its padding area" },
        { "io-root-rect", "r", "T440,i50x22@0_5200,r240x120@-20_5090,t50x50@0_5200",
          "a percentage root margin is not resolved against the height for the top and bottom edges" },
        { "io-root-rect", "t", "T440,i50x22@10_5810,r220x126@0_5700,t50x50@10_5810",
          "a percentage scroll margin is not truncated to whole pixels" },
        { "io-root-rect", "u", "T160,i50x8@8_6108,r116x116@0_6000,t50x50@8_6108",
          "a root clipping one axis is not reported at its border box" },
        { "io-root-rect", "th", "T363,i37x98@1_9601,r66x90@5_9605,t50x200@-12_9558",
          "a hidden table root is not its padding box, or its scroll margin is not applied" },
        { "io-table-clip", "ta", "T456,i38x120@0_7500,r1280x300@0_7500,t50x200@-12_7478",
          "a hidden table with a caption does not clip at its wrapper box" },
        { "io-table-clip", "tb", "T297,i33x90@5_7805,r1280x300@0_7800,t50x200@-12_7758",
          "a hidden table without a caption does not clip at its table box's padding box" },
        { "io-table-clip", "tc", "T456,i38x120@0_8100,r1280x300@0_8100,t50x200@-12_8078",
          "a clipping table with a caption does not clip at its wrapper box" },
        { "io-table-clip", "td", "T297,i33x90@5_8405,r1280x300@0_8400,t50x200@-12_8358",
          "a clipping table without a caption does not clip at its table box's padding box" },
        { "io-table-clip", "te", "T600,i38x158@0_8700,r1280x300@0_8700,t50x200@-12_8658",
          "`overflow: scroll` on a table was not treated as visible (css-tables-3 §3.6.1)" },
        { "io-table-clip", "tf", "T456,i38x120@0_9000,r1280x300@0_9000,t50x200@-12_8958",
          "a table with a bottom caption does not clip at its wrapper box" },
        { "io-table-clip", "tg", "T483,i38x127@0_9300,r1280x300@0_9300,t50x200@-12_9285",
          "a caption's margin is not inside the table's wrapper clip" },
        { "io-no-box", "na", "F0,i0x0@0_0,r0x0@0_0,t0x0@0_0",
          "a `display: none` target is not reported with zero rectangles and not intersecting" },
        { "io-no-box", "nb", "F0,i0x0@0_0,r0x0@0_0,t0x0@0_0",
          "a target outside the root's containing block chain is not reported with zero rectangles" },
        { "io-no-box", "nc", "F0,i0x0@0_0,r0x0@0_0,t0x0@0_0",
          "a `display: contents` target is not reported with zero rectangles and not intersecting" },
    };
    static const char *const GROUPS[] = { "io-scroll-margin", "io-content-clip", "io-root-rect", "io-table-clip",
                                          "io-no-box" };
    const char *why[COUNTOF(GROUPS)];
    int tt[COUNTOF(GROUPS)];
    Probe rows[COUNTOF(GROUPS)];
    unsigned g, i;

    for (g = 0; g < COUNTOF(GROUPS); g++) {
        why[g] = NULL;
        tt[g] = !!strstr(js, "\"/api/ioclip\"");
        fold_row(&tt[g], &why[g], tt[g],
                 "NOT REACHED: there is no /api/ioclip record at all, so the document aborted before its fetch");
        for (i = 0; i < COUNTOF(ROWS); i++)
            if (strcmp(ROWS[i].group, GROUPS[g]) == 0)
                fold_row(&tt[g], &why[g], param_value_is(js, "/api/ioclip", ROWS[i].key, ROWS[i].want),
                         ROWS[i].why);
        rows[g] = (Probe){ .name = GROUPS[g], .ok = tt[g], .key = "/api/ioclip", .sess = SESS_EXPLORE, .why = why[g] };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ioclip);
