/* See clip_path.h. */
#include "core/paint/clip_path.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/dom/element_view.h"
#include "core/layout/used_value.h"
#include "core/paint/clip_chain.h"

/* The `<geometry-box>` keyword `name` (`n` bytes, NULL for the default border box) of `el`, whose border box is `border`, as a
   rectangle with its corners. */
static void cp_reference_box(lxb_dom_element_t *el, const char *name, size_t n, const CssPx border[4], CssBasicShapeUsed *out)
{
    static const char *const PAD[4] = { "padding-top", "padding-right", "padding-bottom", "padding-left" };
    static const char *const MARGIN[4] = { "margin-top", "margin-right", "margin-bottom", "margin-left" };
    bool content = false, padding = false, margin = false;
    CssPx in[4], radii[4][2];

    /* css-masking-1 §5.1: a box in the CSS layout takes its content box for `fill-box`, and its border box for `stroke-box` and
       `view-box`. */
    if (name != NULL) {
        content = strncasecmp(name, "content-box", n) == 0 || strncasecmp(name, "fill-box", n) == 0;
        padding = strncasecmp(name, "padding-box", n) == 0;
        margin = strncasecmp(name, "margin-box", n) == 0;
    }
    for (int k = 0; k < 4; k++) in[k] = css_px(0);
    if (content || padding) used_value_border_widths_px(el, in);
    for (int k = 0; k < 4; k++) {
        if (content) in[k] = css_px_add(in[k], used_value_px(el, PAD[k]));
        if (margin) in[k] = css_px_sub(css_px(0), used_value_px(el, MARGIN[k]));
    }
    out->rect[0] = border[0].px + in[3].px;
    out->rect[1] = border[1].px + in[0].px;
    out->rect[2] = fmax(0.0, border[2].px - in[1].px - in[3].px);
    out->rect[3] = fmax(0.0, border[3].px - in[0].px - in[2].px);
    if (margin) return;
    used_value_inner_radii_px(el, border[2], border[3], in, radii);
    for (int c = 0; c < 4; c++)
        for (int k = 0; k < 2; k++) out->radii[c][k] = radii[c][k].px;
}

bool clip_path_used(const ElementViewFrame *frame, lxb_dom_element_t *el, CssBasicShapeUsed *out, const char *asker)
{
    char *v = css_computed_value(el, "clip-path");
    CssClipPathParts parts;
    CssBasicShapeUsed box = { 0 };
    CssPx border[4];
    bool clips = false;

    DCHECK(v != NULL, "css-masking-1 §5.1's computed `clip-path` came back as no value; its row derives one");
    if (strcasecmp(v, "none") == 0) {
        free(v);
        return false;
    }
    css_clip_path_parts(v, &parts);
    if (parts.url) {
        DFAIL("css-masking-1 §5.1's reference to a `clipPath` element clips nothing: BUILD the element's shapes as the path");
    } else {
        element_view_bounding_box_served_px(frame, el, border, asker);
        cp_reference_box(el, parts.box, parts.box_n, border, &box);
        if (parts.shape != NULL) {
            clips = css_basic_shape_used(el, parts.shape, parts.shape_n, box.rect, out);
        } else {
            *out = box;
            raster_path_init(&out->path);
            clips = true;
        }
    }
    free(v);
    return clips;
}

void clip_path_free(CssBasicShapeUsed *shape)
{
    raster_path_free(&shape->path);
}

/* The path's winding number at (x, y), its crossings of the ray to the right. */
static int cp_winding(const RasterPath *p, double x, double y)
{
    RasterEdges e;
    int winding = 0;

    raster_edges_init(&e);
    raster_path_flatten(p, RASTER_FLATTEN_TOLERANCE_PX, &e);
    for (size_t i = 0; i < e.n; i++) {
        const RasterEdge *s = &e.v[i];

        if ((s->y0 <= y) == (s->y1 <= y)) continue;
        if (s->x0 + (y - s->y0) * (s->x1 - s->x0) / (s->y1 - s->y0) > x) winding += s->y0 <= y ? 1 : -1;
    }
    raster_edges_free(&e);
    return winding;
}

bool clip_path_contains(const CssBasicShapeUsed *shape, double x, double y)
{
    ClipRRect r;
    int winding;

    if (shape->is_path) {
        winding = cp_winding(&shape->path, x, y);
        return shape->evenodd ? (winding & 1) != 0 : winding != 0;
    }
    for (int k = 0; k < 4; k++) {
        r.rect[k] = css_px(shape->rect[k]);
        r.radii[k][0] = css_px(shape->radii[k][0]);
        r.radii[k][1] = css_px(shape->radii[k][1]);
    }
    return clip_rrect_contains(&r, x, y);
}
