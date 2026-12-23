/* css-grid-1 §7.2.6's track listing. See grid_track_listing.h. */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_serialize.h"
#include "core/json_buf.h"
#include "core/layout/grid_explicit_tracks.h"
#include "core/layout/grid_subgrid.h"
#include "core/layout/grid_track.h"
#include "core/layout/grid_track_listing.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

bool grid_track_listing_ask(lxb_dom_element_t *container, bool vertical)
{
    const CssPx *sizes;
    size_t n;

    return grid_track_sizes_ask(container, vertical, &sizes, &n);
}

/* `s` on both of the listing's texts, after a space where something is before it. */
static void gtl_word(JsonBuf *text, JsonBuf *form, const char *s, bool spaced)
{
    json_buf_raw(text, spaced ? " " : "");
    json_buf_raw(form, spaced ? " " : "");
    json_buf_raw(text, s);
    json_buf_raw(form, s);
}

/* The names of line `line`, from `*at` on in `list`'s line order, as one bracketed set. */
static void gtl_line(JsonBuf *text, JsonBuf *form, const CssGridTrackList *list, size_t *at, size_t line)
{
    bool open = false;

    for (; *at < list->nnames && list->names[*at].line == line; ++*at) {
        const char *name = list->names[*at].name;
        char *ident = css_serialize_identifier(name, strlen(name));

        if (!open) gtl_word(text, form, "[", line > 0);
        gtl_word(text, form, ident, open);
        open = true;
        free(ident);
    }
    if (open) gtl_word(text, form, "]", false);
}

/* css-grid-2 §7.2.6 "Resolved Value of a Subgridded Track Listing": `subgrid`, and "a list representing each of its lines as a
   line name set of all the line's names explicitly defined on the subgrid (not including those adopted from the parent grid),
   without using the repeat() notation". */
static void gtl_subgrid(lxb_dom_element_t *container, bool vertical, size_t tracks, JsonBuf *text, JsonBuf *form)
{
    CssGridTrackList own;

    (void)css_computed_grid_track_list(container, vertical ? "grid-template-rows" : "grid-template-columns", &own);
    gtl_word(text, form, "subgrid", false);
    for (size_t line = 0; line <= tracks; line++) {
        const size_t set = css_grid_subgrid_line(&own, tracks + 1, line);
        bool open = false;

        gtl_word(text, form, "[", true);
        for (size_t i = 0; set != SIZE_MAX && i < own.nnames; i++) {
            char *ident;

            if (own.names[i].line != set) continue;
            ident = css_serialize_identifier(own.names[i].name, strlen(own.names[i].name));
            gtl_word(text, form, ident, open);
            open = true;
            free(ident);
        }
        gtl_word(text, form, "]", false);
    }
    css_grid_track_list_free(&own);
}

void grid_track_listing(lxb_dom_element_t *container, bool vertical, CssGridTrackListing *out)
{
    GridExplicitTracks ex;
    JsonBuf text = { 0 }, form = { 0 };
    const CssPx *sizes;
    size_t t, at = 0;

    DCHECK(container != NULL && out != NULL, "a track listing was asked for with no container or nowhere to put it");
    memset(out, 0, sizeof *out);
    grid_track_sizes(container, vertical, &sizes, &out->n);
    if (grid_subgrid_parent(container, vertical) != NULL) {
        gtl_subgrid(container, vertical, out->n, &text, &form);
        out->n = 0;
    } else if (out->n == 0 || css_computed_grid_is_subgrid(container, vertical)) {
        /* `subgrid` on a grid that cannot be one is `none`, whose implicit tracks Chrome 159.0.8154.112 lists for `none` alone. */
        out->n = 0;
        gtl_word(&text, &form, "none", false);
    } else {
        out->sizes = lexbor_malloc(out->n * sizeof *out->sizes);
        CHECK(out->sizes != NULL, "css-grid-1 §7.2.6: out of memory holding a listing's track sizes");
        for (t = 0; t < out->n; t++) out->sizes[t] = css_unscaled_px(container, sizes[t]);
        (void)grid_explicit_tracks(container, vertical, false, &ex);
        DCHECK(ex.list.n <= out->n, "a grid was laid out with fewer tracks than its track list declares");
        for (t = 0; t < out->n; t++) {
            char *px = css_length_serialize_px(out->sizes[t].px);

            gtl_line(&text, &form, &ex.list, &at, t);
            json_buf_raw(&text, text.n > 0 ? " " : "");
            json_buf_raw(&form, form.n > 0 ? " " : "");
            json_buf_raw(&text, px);
            json_buf_raw(&form, "<number>px");
            free(px);
        }
        gtl_line(&text, &form, &ex.list, &at, out->n);
        DCHECK(at == ex.list.nnames, "a track list names a line past the end of the grid laid out from it");
        grid_explicit_tracks_free(&ex);
    }
    out->text = json_buf_take(&text);
    out->form = json_buf_take(&form);
}
