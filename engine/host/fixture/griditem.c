#include "test_forced_rows.h"

/* The rows of the `griditem` document. */
static void probes_griditem(const char *js, Probe *tab, int *n) {
    /* css-grid-1 §6.2 "Grid Item Sizing": a `width: auto` item fills its grid area, here the container's one
       implicit column at 300px (fixture/griditem.h). */
    const char *gridiw_why = NULL; int gridiw_tt = 1;
    fold_row(&gridiw_tt, &gridiw_why, !!strstr(js, "\"/api/gridiw\""),
             "NOT REACHED: there is no /api/gridiw record at all — a document that aborted at "
             "core/layout/used_value.c's grid-item DFAIL emits nothing, and that DFAIL names what to build");
    fold_row(&gridiw_tt, &gridiw_why, param_value_is(js, "/api/gridiw", "w", "300px"),
             "css-grid-1 §6.2: the grid item's used width is not its 300px grid area");
    /* The rows: a stretched item fills its 50px row, and an `auto`-height container is its rows' sum. */
    const char *gridrow_why = NULL; int gridrow_tt = 1;
    fold_row(&gridrow_tt, &gridrow_why, param_value_is(js, "/api/gridiw", "h", "50px"),
             "css-grid-1 §6.2: the grid item's used height is not its 50px grid area");
    fold_row(&gridrow_tt, &gridrow_why, param_value_is(js, "/api/gridiw", "c", "55px"),
             "css-grid-1 §5.2: the `auto`-height grid container is not the 55px sum of its rows");
    fold_row(&gridrow_tt, &gridrow_why, param_value_is(js, "/api/gridiw", "t", "25"),
             "css-grid-1 §3.3: the second item's border box is not 25px below its container, past the first row");
    /* Explicit tracks: §7.2's fixed and flexible columns, and a fixed row before a flexible one. */
    const char *gridx_why = NULL; int gridx_tt = 1;
    fold_row(&gridx_tt, &gridx_why, param_value_is(js, "/api/gridiw", "x2", "100"),
             "css-grid-1 §11.7: the second column does not start after the 100px fixed one");
    fold_row(&gridx_tt, &gridx_why, param_value_is(js, "/api/gridiw", "w2", "100"),
             "css-grid-1 §11.7: the `1fr` column is not 100px of the 300px left");
    fold_row(&gridx_tt, &gridx_why, param_value_is(js, "/api/gridiw", "w3", "200"),
             "css-grid-1 §11.7: the `2fr` column is not 200px of the 300px left");
    fold_row(&gridx_tt, &gridx_why, param_value_is(js, "/api/gridiw", "y4", "50"),
             "css-grid-1 §7.2: the second row does not start after the 50px fixed one");
    fold_row(&gridx_tt, &gridx_why, param_value_is(js, "/api/gridiw", "h4", "150"),
             "css-grid-1 §11.7: the `1fr` row is not the 150px left of 200px");
    /* An `inline-grid` on a line beside text, aligned by css-grid-1 §10.6's first baseline. */
    const char *gridb_why = NULL; int gridb_tt = 1;
    fold_row(&gridb_tt, &gridb_why, param_value_is(js, "/api/gridiw", "t5", "7"),
             "css-grid-1 §10.6: the text beside the `inline-grid` is not aligned to its first item's first line");
    fold_row(&gridb_tt, &gridb_why, param_value_is(js, "/api/gridiw", "g5", "0"),
             "css-grid-1 §10.6: the `inline-grid` is not where its first baseline puts it on the line");
    fold_row(&gridb_tt, &gridb_why, param_value_is(js, "/api/gridiw", "l5", "43"),
             "CSS 2.2 §10.8: the line holding the `inline-grid` is not the height its baseline split gives");
    fold_row(&gridb_tt, &gridb_why, param_value_is(js, "/api/gridiw", "t6", "16"),
             "css-grid-1 §10.6: the baseline is not synthesized from the first item in grid order, as Chrome 155 "
             "synthesizes it");
    fold_row(&gridb_tt, &gridb_why, param_value_is(js, "/api/gridiw", "l6", "34"),
             "CSS 2.2 §10.8: the line holding the synthesized-baseline `inline-grid` is not its height");
    /* Items spanning several tracks: §11.5's spanning steps, §6.6's zero minimum over a flexible track, and
       §8.5's auto-placement of spans. */
    const char *grids_why = NULL; int grids_tt = 1;
    fold_row(&grids_tt, &grids_why, param_value_is(js, "/api/gridiw", "s1x", "80"),
             "css-grid-1 §11.5.1: a spanning item's extra space is not shared equally by the two `auto` columns");
    fold_row(&grids_tt, &grids_why, param_value_is(js, "/api/gridiw", "s1w", "90"),
             "css-grid-1 §11.5.1: the second `auto` column is not its item's 50px plus half the extra 80px");
    fold_row(&grids_tt, &grids_why, param_value_is(js, "/api/gridiw", "s2x", "200"),
             "css-grid-1 §6.6: an `auto`-width item spanning a flexible track does not have a zero minimum, so "
             "the `1fr` columns do not split the 200px left equally");
    fold_row(&grids_tt, &grids_why, param_value_is(js, "/api/gridiw", "s3y", "50"),
             "css-grid-1 §11.5: a 100px item spanning two `auto` rows does not make each 50px");
    fold_row(&grids_tt, &grids_why, param_value_is(js, "/api/gridiw", "s3h", "50"),
             "css-grid-1 §6.2: the stretched item in a 50px row is not 50px tall");
    fold_row(&grids_tt, &grids_why, param_value_is(js, "/api/gridiw", "s4x", "100"),
             "css-grid-1 §8.5: the single item does not follow the wrapped `span 2` item on its row");
    fold_row(&grids_tt, &grids_why, param_value_is(js, "/api/gridiw", "s4y", "10"),
             "css-grid-1 §8.5: the `span 2` item that overflows the first row does not wrap to the second");
    /* Named areas: css-grid-1 §7.3's template, §7.3.2's implicit line names, and `grid-area` placement. */
    const char *grida_why = NULL; int grida_tt = 1;
    fold_row(&grida_tt, &grida_why, param_value_is(js, "/api/gridiw", "tax", "100"),
             "css-grid-1 §8.3: `grid-area: main` does not start at the `main-start` column line");
    fold_row(&grida_tt, &grida_why, param_value_is(js, "/api/gridiw", "tay", "10"),
             "css-grid-1 §8.3: `grid-area: main` does not start at the `main-start` row line, below `head`");
    fold_row(&grida_tt, &grida_why, param_value_is(js, "/api/gridiw", "taw", "150"),
             "css-grid-1 §7.3: the `main` area is not its one 150px column");
    fold_row(&grida_tt, &grida_why, param_value_is(js, "/api/gridiw", "tnx", "290"),
             "css-grid-1 §8.3: an area the template lacks does not name the lines past the explicit grid");
    fold_row(&grida_tt, &grida_why, param_value_is(js, "/api/gridiw", "tny", "30"),
             "css-grid-1 §8.3: an area the template lacks does not name the rows past the explicit grid");
    /* Percentage heights on items in rows being sized: css-sizing-3 §5.2.1's contribution, then css-grid-1 §11's
       layout against the sized area (fixture/griditem.h's `p1` to `p3`). */
    const char *gridp_why = NULL; int gridp_tt = 1;
    fold_row(&gridp_tt, &gridp_why, param_value_is(js, "/api/gridiw", "p1ah", "15"),
             "css-grid-1 §11: the `height: 50%` item is not half its 30px row");
    fold_row(&gridp_tt, &gridp_why, param_value_is(js, "/api/gridiw", "p1cy", "30"),
             "css-sizing-3 §5.2.1: the item's `height: 50%` child is not below its 30px sibling");
    fold_row(&gridp_tt, &gridp_why, param_value_is(js, "/api/gridiw", "p1ch", "7.5"),
             "css-grid-1 §11: the `height: 50%` child is not half its 15px parent");
    fold_row(&gridp_tt, &gridp_why, param_value_is(js, "/api/gridiw", "p1by", "30"),
             "css-sizing-3 §5.2.1: the `auto` row is not the 30px its percentage item's content contributes");
    fold_row(&gridp_tt, &gridp_why, param_value_is(js, "/api/gridiw", "p1h", "70"),
             "css-grid-1 §5.2: the container is not its 30px and 40px rows");
    fold_row(&gridp_tt, &gridp_why, param_value_is(js, "/api/gridiw", "p2ah", "10"),
             "css-grid-1 §11: the `height: 50%` item is not half its 20px row");
    fold_row(&gridp_tt, &gridp_why, param_value_is(js, "/api/gridiw", "p2by", "20"),
             "css-sizing-3 §5.2.1: the `auto` row is not its percentage item's 20px of content");
    fold_row(&gridp_tt, &gridp_why, param_value_is(js, "/api/gridiw", "p2bh", "180"),
             "css-grid-1 §11.7: the `1fr` row is not the 180px left");
    fold_row(&gridp_tt, &gridp_why, param_value_is(js, "/api/gridiw", "p3ah", "40"),
             "css-grid-1 §11: the `min-height: 200%` item is not twice its 20px row");
    fold_row(&gridp_tt, &gridp_why, param_value_is(js, "/api/gridiw", "p3bh", "10"),
             "css-grid-1 §11: the `max-height: 50%` item is not clamped to half its 20px row");
    fold_row(&gridp_tt, &gridp_why, param_value_is(js, "/api/gridiw", "p3cy", "20"),
             "css-sizing-3 §5.2.1: the first row is not the 20px its items' content contributes, with the "
             "percentage minimum resolved against zero and the percentage maximum as `none`");
    fold_row(&gridp_tt, &gridp_why, param_value_is(js, "/api/gridiw", "p3h", "25"),
             "css-grid-1 §5.2: the container is not its 20px and 5px rows");
    const Probe rows[] = {
        { "grid-item-auto-width", gridiw_tt, "/api/gridiw", SESS_EXPLORE, gridiw_why },
        { "grid-rows-sized", gridrow_tt, "/api/gridiw", SESS_EXPLORE, gridrow_why },
        { "grid-explicit-tracks", gridx_tt, "/api/gridiw", SESS_EXPLORE, gridx_why },
        { "inline-grid-baseline", gridb_tt, "/api/gridiw", SESS_EXPLORE, gridb_why },
        { "grid-spanning-items", grids_tt, "/api/gridiw", SESS_EXPLORE, grids_why },
        { "grid-template-areas", grida_tt, "/api/gridiw", SESS_EXPLORE, grida_why },
        { "grid-percentage-rows", gridp_tt, "/api/gridiw", SESS_EXPLORE, gridp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_griditem);
