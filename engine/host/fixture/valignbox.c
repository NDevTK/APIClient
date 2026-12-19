#include "test_forced_rows.h"

/* The rows of the `valignbox` document (fixture/valignbox.h): a line's height, or a box's border box height and
   offset from its reference box, H_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_valignbox(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "d1", "41", "css-inline-3 §4.2.2: a taller `text-top` span's top is not at its parent's ascent" },
        { "a1", "36_3", "css-inline-3 §4.2.2: a taller `text-top` span's content area is misplaced" },
        { "d2", "42", "css-inline-3 §4.2.2: a taller `text-bottom` span's bottom is not at its parent's descent" },
        { "a2", "36_2", "css-inline-3 §4.2.2: a taller `text-bottom` span's content area is misplaced" },
        { "d3", "40", "CSS 2.2 §10.8.1: a `middle` inline box's midpoint is not half an x-height above the baseline" },
        { "a3", "36_2", "CSS 2.2 §10.8.1: a `middle` inline box's content area is misplaced" },
        { "d4", "56", "css-inline-3 §4.2.2: a `text-top` span's aligned subtree did not include its inline-block" },
        { "a4", "17_37", "css-inline-3 §4.2.2: a `text-top` span holding a taller inline-block is misplaced" },
        { "d5", "57", "css-inline-3 §4.2.2: a `text-bottom` span's aligned subtree did not include its inline-block" },
        { "a5", "17_36", "css-inline-3 §4.2.2: a `text-bottom` span holding a taller inline-block is misplaced" },
        { "d6", "55", "CSS 2.2 §10.8.1: a `middle` span's midpoint is not its aligned subtree's" },
        { "a6", "17_36", "CSS 2.2 §10.8.1: a `middle` span holding a taller inline-block is misplaced" },
        { "d7", "51", "css-inline-3 §4.2.2: a `text-top` inline-block's margin box top is not at the parent's ascent" },
        { "a7", "50_1", "css-inline-3 §4.2.2: a `text-top` inline-block is misplaced" },
        { "d8", "52", "css-inline-3 §4.2.2: a `text-bottom` inline-block's bottom is not at the parent's descent" },
        { "a8", "50_0", "css-inline-3 §4.2.2: a `text-bottom` inline-block is misplaced" },
        { "d9", "40", "css-inline-3 §4.2.2: a `text-top` child inside a `middle` span changed the line" },
        { "a9", "36_2", "css-inline-3 §4.2.2: a `middle` span holding a `text-top` child is misplaced" },
        { "b9", "11_0", "css-inline-3 §4.2.2: a `text-top` child is not at its `middle` parent's text top" },
        { "d10", "40", "Chrome: a declared `alignment-baseline: central` moved an inline box off the baseline" },
        { "a10", "36_2", "Chrome: a declared `alignment-baseline: central` moved an inline box's content area" },
        { "d11", "40", "css-inline-3 §4.2.2: a small `text-top` child of a large span changed the line" },
        { "a11", "11_2", "css-inline-3 §4.2.2: a small `text-top` child is not at its large parent's ascent" },
        { "d12", "40", "css-inline-3 §4.2.2: a small `text-bottom` child of a large span changed the line" },
        { "a12", "11_26", "css-inline-3 §4.2.2: a small `text-bottom` child is not at its large parent's descent" },
        { "d13", "41", "CSS 2.2 §10.8.1: a `text-top` span's padding, border or margin entered the line box" },
        { "a13", "46_-2", "CSS 2 §8.1: a `text-top` span's border box is not around its content area" },
        { "d14", "40", "css-inline-3 §4.2.2: a `text-bottom` image's margin box bottom is not at the descent" },
        { "a14", "30_2", "css-inline-3 §4.2.2: a `text-bottom` image's border box is misplaced" },
        { "d15", "20", "css-inline-3 §4.2.2: a `line-height: 0` `text-top` span changed the line" },
        { "a15", "17_-8", "css-inline-3 §4.2.2: a `line-height: 0` `text-top` span is misplaced" },
        { "d16", "45", "css-inline-3 §4.2.2: a `text-top` span's subtree did not include a lowered child" },
        { "a16", "36_3", "css-inline-3 §4.2.2: a `text-top` span holding a lowered child is misplaced" },
        { "d17", "32", "css-inline-3 §4.2.2: a `text-bottom` span's subtree did not include a raised child" },
        { "a17", "17_11", "css-inline-3 §4.2.2: a `text-bottom` span holding a raised child is misplaced" },
        { "b17", "17_1", "css-inline-3 §4.2.3: a raised child of a `text-bottom` span is not moved with it" },
        { "d18", "42", "CSS 2.2 §10.8.1: a `middle` span's subtree did not include its `text-top` inline-block" },
        { "a18", "26_2", "CSS 2.2 §10.8.1: a `middle` span holding a `text-top` inline-block is misplaced" },
        { "b18", "40_2", "css-inline-3 §4.2.2: a `text-top` inline-block in a `middle` span is misplaced" },
        { "d19", "60", "CSS 2.2 §10.8: a `top` inline-block in a `text-top` span is not aligned against the line" },
        { "a19", "17_2", "css-inline-3 §4.2.2: a `text-top` span's subtree took its `top` child" },
        { "b19", "60_1", "Chrome: a `top` inline-block is not moved by its enclosing `text-top` span" },
        { "d20", "22", "css-inline-3 §4.2.2: an empty `text-bottom` span's strut is not aligned" },
        { "a20", "17_1", "css-inline-3 §4.2.2: an empty `text-bottom` span is misplaced" },
        { "d21", "120", "CSS 2.2 §10.8.1: an enclosing span's strut is missing from a line holding only its child" },
        { "d22", "25", "css-inline-3 §4.2.3: a 5px raised span did not raise the line" },
        { "a22", "17_1", "css-inline-3 §4.2.3: a 5px raised span's own rectangle is not raised" },
        { "d23", "40", "CSS 2.2 §10.8.1: a `middle` inline-block with margins is not centred on its margin box" },
        { "a23", "30_3", "CSS 2.2 §10.8.1: a `middle` inline-block's border box is misplaced" },
        { "d24", "82", "css-inline-3 §4.2.2: a `text-top` span broken by `br` is not aligned on each line" },
        { "a24", "77_3", "css-inline-3 §4.2.2: a `text-top` span's fragments on two lines are misplaced" },
        { "d25", "98", "css-inline-3 §4.2.2: a `text-top` span's subtree is not measured per line" },
        { "a25", "94_2", "css-inline-3 §4.2.2: a `text-top` span on three lines is misplaced" },
    };
    const char *vb_why = NULL; int vb_tt = !!strstr(js, "\"/api/valignbox\"");
    unsigned i;

    fold_row(&vb_tt, &vb_why, vb_tt,
             "NOT REACHED: there is no /api/valignbox record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&vb_tt, &vb_why, param_value_is(js, "/api/valignbox", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "vertical-align-keywords", vb_tt, "/api/valignbox", SESS_EXPLORE, vb_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_valignbox);
