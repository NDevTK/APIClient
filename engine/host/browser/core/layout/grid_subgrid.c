/* See grid_subgrid.h. */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_display.h"
#include "core/css/css_grid_template_areas.h"
#include "core/layout/box_tree.h"
#include "core/layout/containment.h"
#include "core/layout/grid_subgrid.h"
#include "core/layout/grid_track.h"
#include "core/layout/intrinsic_size.h"
#include "core/layout/item_edges.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/used_value.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

static bool gs_is_grid(CssDisplay d)
{
    return css_display_spells(d, CSS_KEYWORD_GRID) || css_display_spells(d, CSS_KEYWORD_INLINE_GRID);
}

lxb_dom_element_t *grid_subgrid_parent(lxb_dom_element_t *container, bool vertical)
{
    CssDisplay parent;

    if (!css_computed_grid_is_subgrid(container, vertical) || !gs_is_grid(css_computed_display(container))) return NULL;
    if (css_computed_keyword_is(container, "position", CSS_KEYWORD_ABSOLUTE) ||
        css_computed_keyword_is(container, "position", CSS_KEYWORD_FIXED) || containment_layout(container))
        return NULL;
    if (!css_box_parent_display(lxb_dom_interface_node(container), &parent) || !gs_is_grid(parent)) return NULL;
    return box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(container)));
}

/* `container`'s `<line-name-list>`. */
static void gs_own(lxb_dom_element_t *container, bool vertical, CssGridTrackList *out)
{
    const bool any = css_computed_grid_track_list(container, vertical ? "grid-template-rows" : "grid-template-columns", out);

    DCHECK(any && out->subgrid, "a subgrid's line names were asked of a grid that is none");
    (void)any;
}

size_t grid_subgrid_automatic_span(lxb_dom_element_t *container, bool vertical)
{
    CssGridTrackList own;
    size_t lines;

    gs_own(container, vertical, &own);
    lines = own.n - own.auto_n;
    css_grid_track_list_free(&own);
    return lines > 2 ? lines - 1 : 1;
}

static char *gs_dup(const char *s)
{
    char *out = lexbor_malloc(strlen(s) + 1);

    CHECK(out != NULL, "css-grid-2 §9: out of memory holding a subgrid's line name");
    return strcpy(out, s);
}

static void gs_name(CssGridTrackList *l, size_t *cap, size_t line, const char *name)
{
    if (l->nnames == *cap) {
        *cap = *cap ? *cap * 2 : 8;
        l->names = lexbor_realloc(l->names, *cap * sizeof *l->names);
        CHECK(l->names != NULL, "css-grid-2 §9: out of memory holding a subgrid's line names");
    }
    l->names[l->nnames++] = (CssGridLineName){ line, gs_dup(name) };
}

/* The part of an area from line `start` to `end` of the parent that is in the `span` tracks from `at`. */
static void gs_area(GridExplicitTracks *out, size_t *cap, const char *name, size_t start, size_t end, size_t at, size_t span)
{
    if (start >= at + span || end <= at) return;
    if (out->nareas == *cap) {
        *cap = *cap ? *cap * 2 : 8;
        out->areas = lexbor_realloc(out->areas, *cap * sizeof *out->areas);
        CHECK(out->areas != NULL, "css-grid-2 §9: out of memory holding a subgrid's named areas");
    }
    out->areas[out->nareas++] = (GridNamedSpan){ gs_dup(name), start > at ? start - at : 0, (end < at + span ? end : at + span) - at };
}

void grid_subgrid_tracks(lxb_dom_element_t *container, bool vertical, bool intrinsic, GridExplicitTracks *out)
{
    lxb_dom_element_t *parent = grid_subgrid_parent(container, vertical);
    GridExplicitTracks up;
    CssGridTrackList autos, own;
    CssGridTemplateAreas areas;
    size_t at, span, ncap = 0, acap = 0;

    grid_item_tracks(parent, container, vertical, &intrinsic, &at, &span);
    (void)grid_explicit_tracks(parent, vertical, intrinsic, &up);
    css_computed_grid_auto_tracks(parent, vertical ? "grid-auto-rows" : "grid-auto-columns", &autos);
    out->subgrid = true;
    out->list.n = span;
    out->list.tracks = lexbor_malloc(span * sizeof *out->list.tracks);
    CHECK(out->list.tracks != NULL, "css-grid-2 §9: out of memory holding a subgrid's tracks");
    for (size_t t = 0; t < span; t++) out->list.tracks[t] = *grid_track_size_at(&up, &autos, at + t);
    gs_own(container, vertical, &own);
    for (size_t line = 0; line <= span; line++) {
        const size_t set = css_grid_subgrid_line(&own, span + 1, line);

        for (size_t i = 0; i < up.list.nnames; i++)
            if (up.list.names[i].line == at + line) gs_name(&out->list, &ncap, line, up.list.names[i].name);
        for (size_t i = 0; set != SIZE_MAX && i < own.nnames; i++)
            if (own.names[i].line == set) gs_name(&out->list, &ncap, line, own.names[i].name);
    }
    (void)css_computed_grid_template_areas(parent, &areas);
    for (size_t i = 0; i < areas.n; i++) {
        const CssGridArea *a = &areas.areas[i];

        gs_area(out, &acap, a->name, vertical ? a->row_start : a->col_start, vertical ? a->row_end : a->col_end, at, span);
    }
    for (size_t i = 0; i < up.nareas; i++) gs_area(out, &acap, up.areas[i].name, up.areas[i].start, up.areas[i].end, at, span);
    css_grid_template_areas_free(&areas);
    css_grid_track_list_free(&own);
    css_grid_track_list_free(&autos);
    grid_explicit_tracks_free(&up);
}

void grid_subgrid_edges(lxb_dom_element_t *container, bool vertical, bool intrinsic, CssPx out[2])
{
    static const char *const MARGIN[2][2] = { { "margin-left", "margin-right" }, { "margin-top", "margin-bottom" } };
    static const char *const PADDING[2][2] = { { "padding-left", "padding-right" }, { "padding-top", "padding-bottom" } };
    const bool rtl = !vertical && css_computed_keyword_is(container, "direction", CSS_KEYWORD_RTL);
    CssPx border[4];

    used_value_border_widths_px(container, border);
    for (int k = 0; k < 2; k++) {
        const CssLength margin = css_computed_length(container, MARGIN[vertical][k]);
        const int side = vertical ? k * 2 : k == 0 ? 3 : 1;
        CssPx sum = border[side];

        /* An `auto` margin has no free space to take. */
        if (margin.kind == CSS_LENGTH_ABSOLUTE) sum = css_px_add(sum, margin.px);
        else if (margin.kind != CSS_LENGTH_KEYWORD && !intrinsic)
            sum = css_px_add(sum, css_length_resolve_pct(margin, used_value_containing_block_width(container)));
        if (!intrinsic) {
            sum = css_px_add(sum, used_value_px(container, PADDING[vertical][k]));
        } else {
            const CssLength padding = css_computed_length(container, PADDING[vertical][k]);

            if (padding.kind == CSS_LENGTH_ABSOLUTE) sum = css_px_add(sum, padding.px);
        }
        out[rtl ? 1 - k : k] = sum;
    }
    out[1] = css_px_add(out[1], scroll_bars_forced_px(container, vertical));
}
