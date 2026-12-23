# native fixture documents
revision: e7bbca84b4a92d7c46f6833ba2017e2e83647bb4
run: https://github.com/NDevTK/APIClient/actions/runs/51346795196 attempt 1

- plain ABORT(134): 6
- plain FAIL: 1
- plain PASS: 15
- plain TIMEOUT: 2

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:framemoves ABORT(134)
* plain:framescroll ABORT(134)
* plain:ioclip TIMEOUT
* plain:listbox TIMEOUT
* plain:personscroll ABORT(134)
* plain:scrollbars ABORT(134)
* plain:scrollbarwidth ABORT(134)
* plain:scrollicb FAIL
* plain:scrollrest ABORT(134)

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | framemoves | ABORT(134) | 4 | @WHY {"phase":"assert","cond":"costs","at":"engine/host/browser/core/layout/layout_job.c:1172","reason":"CSS 2.1 §6.1.3 \"Used values\"' used box-model length `height` of <html> (display `block`), served, costs what it does not where nothing else was asked before: a charge its computation makes depends on what the job held already, or is made in no account of its own (core/layout/layout_cost.h)"} |
| plain | framescroll | ABORT(134) | 6 | @WHY {"phase":"assert","cond":"(mark->kind == DISPLAY_MARK_FILL_RECT    mark->kind == DISPLAY_MARK_BORDER    mark->kind == DISPLAY_MARK_GRADIENT    mark->kind == DISPLAY_MARK_SHADOW    mark->tile != 0    mark->kind == DISPLAY_MARK_SURFACE    mark->kind == DISPLAY_MARK_BACKDROP) ? dl_radii_fit(mark) : dl_radii_are_zero(mark)","at":"engine/host/browser/core/paint/display_list.c:978","reason":"a display mark of kind 0 carries corner radii that are negative, non-finite or past §4.5's scaling for a 9 x 1 box, or radii on a kind that has no corners. used_value_border_radii_px derives them"} |
| plain | ioclip | TIMEOUT | 420 | @H io-scroll-margin=0 io-content-clip=0 io-root-rect=1 io-table-clip=0 io-no-box=1 => INCOMPLETE |
| plain | listbox | TIMEOUT | 420 | @H listbox-size=0 listbox-style=0 listbox-items=0 listbox-drop=1 listbox-look=1 listbox-parse=1 listbox-fork-size=1 listbox-fork-item=1 => INCOMPLETE |
| plain | personscroll | ABORT(134) | 5 | @WHY {"phase":"assert","cond":"costs","at":"engine/host/browser/core/layout/layout_job.c:1172","reason":"CSS 2.1 §6.1.3 \"Used values\"' used box-model length `height` of <html> (display `block`), served, costs what it does not where nothing else was asked before: a charge its computation makes depends on what the job held already, or is made in no account of its own (core/layout/layout_cost.h)"} |
| plain | scrollbars | ABORT(134) | 6 | @WHY {"phase":"assert","cond":"r != NULL","at":"engine/host/browser/core/css/css_cascade_pass.c:87","reason":"the cascade record was asked with none held — every ask is made inside an entered layout job"} |
| plain | scrollbarwidth | ABORT(134) | 3 | @E {"phase":"assert","cond":"row != NULL && row->consumer == CSS_CONSUMER_NONE_YET","at":"engine/host/browser/core/css/css_property_consumer.c:303","reason":"a test declares `scrollbar-width` as a property nothing applies yet, and its row says otherwise; take the excuse out"} |
| plain | scrollicb | FAIL | 5 | @H scrolling-area-icb-excluded=0 => FAIL |
| plain | scrollrest | ABORT(134) | 16 | @E {"phase":"assert","cond":"v != NULL","at":"engine/host/browser/core/layout/sizing_context.c:73","reason":"a layout job's sizing contexts could not grow"} |

passes, with seconds:
plain:personwheel(7) plain:scrollextent(7) plain:scrollarea(15) plain:clientextent(16) plain:pointercap(5) plain:fixedscroll(5) plain:controlpaint(5) plain:personpointer(5) plain:domscroll(6) plain:sticky(7) plain:cssclip(6) plain:overflowclip(9) plain:formcontrols(7) plain:mouseselect(7) plain:iothreshold(5) 
