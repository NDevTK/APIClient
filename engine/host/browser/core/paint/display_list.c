/* THE INK — the mark vocabulary and the ordered sequence. See display_list.h for why the order is the list's
   whole statement, why a rectangle carries the environment facts it is a function of, why a colour is not
   quantized here, and why the canvas is a KIND rather than a rectangle with a flag on it. */
#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_color.h"
#include "core/css/css_length.h"
#include "core/canvas/canvas_path.h"      /* the op stream a path mark's geometry is spelled in */
#include "core/css/font_metrics.h"        /* a glyph's outline, whose control points bound its ink */
#include "core/graphics/raster_warp.h"
#include "core/graphics/raster_path.h"
#include "core/graphics/rasterizer.h"     /* RasterFillRule */
#include "core/graphics/raster_stroke.h"  /* RasterLineCap, RasterLineJoin */
#include "core/paint/display_list.h"
#include "core/graphics/filter_surface.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* IS THIS ONE OF THE KINDS THIS COMPONENT DEFINES — A SWITCH AND NOT A RANGE TEST, SO THE COMPILER ASKS THE
   QUESTION FIRST. `DisplayMarkKind` is a closed vocabulary this engine writes, and a `kind <= LAST` comparison
   would silently ADMIT the next member somebody adds: the append below would take a mark whose meaning nothing
   here states, and the first thing that noticed would be a surface drawing the wrong shape. Written as a
   switch with NO `default:` label, `-Wswitch` names THIS FILE at the moment the enum grows — which is the same
   mechanism core/paint/box_paint.c relies on over `PaintStep`, and the fix is an ARM here and in every
   consumer, never a `default:`.
   IN A RELEASE BUILD THIS IS REFERENCED AND NEVER CALLED, and that is the DCHECK doing what check.h says it
   does rather than a leftover: the release spelling is `((void)sizeof(cond))`, so the condition is
   TYPE-CHECKED and not evaluated. `clang -Wall -DAPICLIENT_DEV=0` therefore reports it as not needed and not
   emitted; a reader meeting that has found the assert compiled out and not a dead predicate, and the answer
   is neither to drop the helper nor to call it outside the DCHECK — the compile-time question above is the
   whole point of it, and it is asked at every setting. */
static bool dl_kind_is_defined(DisplayMarkKind kind)
{
    switch (kind) {
    case DISPLAY_MARK_FILL_RECT:
    case DISPLAY_MARK_FILL_CANVAS:
    case DISPLAY_MARK_BORDER:
    case DISPLAY_MARK_GLYPH:
    case DISPLAY_MARK_GROUP_BEGIN:
    case DISPLAY_MARK_GROUP_END:
    case DISPLAY_MARK_PATH:
    case DISPLAY_MARK_GRADIENT:
    case DISPLAY_MARK_IMAGE:
    case DISPLAY_MARK_SHADOW:
    case DISPLAY_MARK_SURFACE:
    case DISPLAY_MARK_BACKDROP:
        return true;
    }
    return false;
}

/* WHICH COLOURS A MARK HAS IS ITS KIND'S QUESTION, so the two colour invariants below are asked over a SWITCH
   and not over the `color` field. A `DISPLAY_MARK_BORDER` does not use `color` at all — CSS 2.1 §8.5
   "Border properties" gives a border FOUR colours, one per side — so a pair of asserts written over `color`
   alone would hold for every border mark whatever its four sides carried, which is an assert whose two sides
   cannot disagree. Both switches carry no `default:`, so a kind added without saying which colours it uses is
   named HERE at compile time rather than by a surface compositing an unset one. */
static bool dl_colors_are_srgb(const DisplayMark *m)
{
    unsigned i;

    switch (m->kind) {
    case DISPLAY_MARK_FILL_RECT:
    case DISPLAY_MARK_FILL_CANVAS:
    /* CSS 2.1 §14.1 "Foreground color: the 'color' property" gives `color` as "the foreground color of an
       element's text content", so a glyph's
       one colour is this field exactly as a fill's is — one sRGB colour the painter already ran CSS Color 4
       §11 "Converting Colors" on. */
    case DISPLAY_MARK_GLYPH:
    case DISPLAY_MARK_PATH:
    case DISPLAY_MARK_SHADOW:
        return m->color.space == CSS_COLOR_SPACE_SRGB;
    case DISPLAY_MARK_BORDER:
        for (i = 0; i < 4; i++)
            if (m->side[i].color.space != CSS_COLOR_SPACE_SRGB) return false;
        return true;
    /* A `DISPLAY_MARK_IMAGE` USES NO COLOUR AT ALL and this arm is the statement of that, not an exemption
       granted to it. Its ink is the BITMAP's own samples, as core/image/image_decoder.h produces them — so a
       `color` asked of this kind would be a field no builder of it ever writes, which is the reading-unset-memory
       defect the header's own paragraph on `rect` refuses one field over. */
    case DISPLAY_MARK_GROUP_BEGIN:
    case DISPLAY_MARK_GROUP_END:
    case DISPLAY_MARK_IMAGE:
    /* A gradient's colours are its stops', converted to sRGB per pixel by css_gradient_used_color_at. */
    case DISPLAY_MARK_GRADIENT:
    /* A surface's colours are the child document's own frame's. */
    case DISPLAY_MARK_SURFACE:
    case DISPLAY_MARK_BACKDROP:
        return true;
    }
    return false;
}

static bool dl_alphas_are_in_range(const DisplayMark *m)
{
    unsigned i;

    switch (m->kind) {
    case DISPLAY_MARK_FILL_RECT:
    case DISPLAY_MARK_FILL_CANVAS:
    case DISPLAY_MARK_GLYPH:
    case DISPLAY_MARK_PATH:
    case DISPLAY_MARK_SHADOW:
        return m->color.a >= 0.0 && m->color.a <= 1.0;
    case DISPLAY_MARK_BORDER:
        for (i = 0; i < 4; i++)
            if (!(m->side[i].color.a >= 0.0 && m->side[i].color.a <= 1.0)) return false;
        return true;
    /* AND NO ALPHA EITHER, for the same reason one function up: an image's transparency is its samples' own
       fourth channel and is carried in the bitmap rather than on the mark. */
    case DISPLAY_MARK_GROUP_BEGIN:
    case DISPLAY_MARK_GROUP_END:
    case DISPLAY_MARK_IMAGE:
    /* A gradient's colours are its stops', converted to sRGB per pixel by css_gradient_used_color_at. */
    case DISPLAY_MARK_GRADIENT:
    /* A surface's colours are the child document's own frame's. */
    case DISPLAY_MARK_SURFACE:
    case DISPLAY_MARK_BACKDROP:
        return true;
    }
    return false;
}

/* THE FOUR USED WIDTHS ARE NON-NEGATIVE. This is a value core/layout/used_value.c DERIVED and not one a
   document declared — css-backgrounds-3 §3.3's `<line-width>` is a non-negative `<length>` so lexbor drops a
   negative declaration, and CSS 2.1 §17.6.2 "The collapsing border model"'s halves are halves of a
   non-negative number — so a negative here is arithmetic this engine performed, which is exactly what a
   DCHECK may stand on. */
static bool dl_border_widths_are_non_negative(const DisplayMark *m)
{
    unsigned i;

    for (i = 0; i < 4; i++)
        if (!(m->side[i].width.px >= 0.0)) return false;
    return true;
}

/* EACH OF THE FOUR STYLES IS ONE OF CSS 2.1 §8.5.3's TEN — a SWITCH for `dl_kind_is_defined`'s own reason, so
   that a `<border-style>` value added to the vocabulary is named here rather than admitted by a range test. */
/* css-backgrounds-3 §4's radii as core/layout/used_value.c derived them: finite, non-negative, and with §4.5
   "Overlapping Curves" applied, so the two radii along each side sum to no more than that side. The rounding
   slack is relative, since §4.5's factor is a quotient. */
static bool dl_radii_fit(const DisplayMark *m)
{
    static const int SIDE[4][2] = { { 0, 1 }, { 1, 2 }, { 2, 3 }, { 3, 0 } };
    unsigned i;

    for (i = 0; i < 8; i++) {
        double r = m->radii[i / 2][i % 2].px;

        if (!isfinite(r) || r < 0.0) return false;
    }
    for (i = 0; i < 4; i++) {
        int axis = (i == 0 || i == 2) ? 0 : 1;
        double l = m->rect[2 + axis].px;
        double sum = m->radii[SIDE[i][0]][axis].px + m->radii[SIDE[i][1]][axis].px;

        if (sum > l * (1.0 + 1e-12)) return false;
    }
    return true;
}

static bool dl_radii_are_zero(const DisplayMark *m)
{
    unsigned i;

    for (i = 0; i < 8; i++)
        if (m->radii[i / 2][i % 2].px != 0.0) return false;
    return true;
}

static bool dl_border_style_is_defined(DisplayBorderStyle style)
{
    switch (style) {
    case DISPLAY_BORDER_STYLE_NONE:
    case DISPLAY_BORDER_STYLE_HIDDEN:
    case DISPLAY_BORDER_STYLE_DOTTED:
    case DISPLAY_BORDER_STYLE_DASHED:
    case DISPLAY_BORDER_STYLE_SOLID:
    case DISPLAY_BORDER_STYLE_DOUBLE:
    case DISPLAY_BORDER_STYLE_GROOVE:
    case DISPLAY_BORDER_STYLE_RIDGE:
    case DISPLAY_BORDER_STYLE_INSET:
    case DISPLAY_BORDER_STYLE_OUTSET:
        return true;
    }
    return false;
}

static bool dl_border_styles_are_defined(const DisplayMark *m)
{
    unsigned i;

    for (i = 0; i < 4; i++)
        if (!dl_border_style_is_defined(m->side[i].style)) return false;
    return true;
}

/* EVERY NUMBER OF A MARK'S RECTANGLE IS FINITE. All four are arithmetic THIS ENGINE performed and none is a
   number a document stated, which is the line CLAUDE.md draws for what a DCHECK may stand on: a
   `DISPLAY_MARK_FILL_RECT`'s and a `DISPLAY_MARK_BORDER`'s come from core/dom/element_view.c's border area —
   a used extent off core/layout/used_value.h plus a box origin off core/layout/flow_position.h, less the
   window scroll — and a `DISPLAY_MARK_FILL_CANVAS`'s from core/frame/viewport.h's initial containing block. A
   page may DECLARE `width: 1e400px`; what reaches here is the used value this engine derived from it, so a
   NaN or an infinity is a derivation that lost an operand. It is asked of ALL FOUR because a position is as
   much this engine's arithmetic as an extent is. */
static bool dl_rect_is_finite(const DisplayMark *m)
{
    unsigned i;

    for (i = 0; i < 4; i++)
        if (!isfinite(m->rect[i].px)) return false;
    return true;
}

/* DOES THIS KIND USE `rect` AT ALL — a SWITCH for `dl_kind_is_defined`'s reason, and the gate the two
   rectangle invariants are asked behind. `DISPLAY_MARK_GLYPH` is the one kind that carries no rectangle:
   display_list.h states that its ink extent is a property of the FACE's own contours and that CSS 2.1 §E.2
   "Painting order"'s step 7.2.1 asks for "the text" rather than for a box around it. Asking the two
   invariants of it anyway would read four `DisplayPx` no builder of that kind ever wrote, which is the shape
   `display_list_env`'s own switch already refuses one field over, and a NaN found in them would name a
   producer that does not exist. */
static bool dl_kind_has_rect(DisplayMarkKind kind)
{
    switch (kind) {
    case DISPLAY_MARK_FILL_RECT:
    case DISPLAY_MARK_FILL_CANVAS:
    case DISPLAY_MARK_BORDER:
    /* AN IMAGE'S RECTANGLE IS THE AREA IT IS COMPOSITED INTO, which for CSS 2.1 §E.2 "Painting order"'s step
       7.2.1 "For inline-level replaced elements: the replaced content, atomically" is the element's CONTENT
       BOX — so the two invariants below are asked of it exactly as they are of a fill's. It is the DESTINATION
       and never the source: the bitmap's own `w` and `h` are its natural dimensions in css-images-3 §4.1's
       sense, and the two differ whenever a used width scaled the image. */
    case DISPLAY_MARK_IMAGE:
    /* A path's rectangle is the clip of the SVG viewport it is drawn in, a gradient's its painting area. */
    case DISPLAY_MARK_PATH:
    case DISPLAY_MARK_GRADIENT:
    case DISPLAY_MARK_SHADOW:
    /* A surface's rectangle is its container's content box, the child navigable's viewport. */
    case DISPLAY_MARK_SURFACE:
    case DISPLAY_MARK_BACKDROP:
        return true;
    case DISPLAY_MARK_GLYPH:
    case DISPLAY_MARK_GROUP_BEGIN:
    case DISPLAY_MARK_GROUP_END:
        return false;
    }
    return false;
}

/* A GLYPH'S THREE LENGTHS ARE FINITE. All three are arithmetic THIS ENGINE performed: the two coordinates are
   core/layout/line_box.h's per-character position — a sum of css-values-4 §6.1.1 advance measures and
   css-text-4 §7.3's alignment offset, plus a box origin — and the em is the computed `font-size` css-fonts-4
   §2.5's `Computed value:` line makes an absolute length. A page may DECLARE `font-size: 1e400px`; what
   reaches here is the computed value this engine derived from it, so a NaN or an infinity is a derivation
   that lost an operand. */
static bool dl_glyph_is_finite(const DisplayMark *m)
{
    return isfinite(m->glyph.origin_x.px) && isfinite(m->glyph.origin_y.px) && isfinite(m->glyph.em.px);
}

/* AND THE EM IS NON-NEGATIVE — ASKED OF THE EM ALONE, for `dl_rect_extents_are_non_negative`' reason one kind
   over: the two coordinates are CLIENT coordinates and are legitimately negative for text scrolled above the
   viewport, while an em is a LENGTH css-fonts-4 §2.5 gives the `Value:` line
   `<absolute-size> | <relative-size> | <length-percentage [0,∞]> | math` — a range restriction css-values-4
   §5.1 "Range Restrictions and Range Definition Notation" makes the parser enforce — so a negative one is
   arithmetic and never a declaration. */
static bool dl_glyph_em_is_non_negative(const DisplayMark *m)
{
    return m->glyph.em.px >= 0.0;
}

/* AND THE TWO EXTENTS ARE NON-NEGATIVE — ASKED OF THE EXTENTS ALONE, because the four numbers are TWO KINDS
   and one rule over all four would be wrong in one direction. `rect[0]` and `rect[1]` are CSSOM VIEW §6
   "Extensions to the Element Interface"' CLIENT coordinates, which core/dom/element_view.c derives by
   subtracting the window scroll from a position in the initial containing block's space — so a box scrolled
   above the viewport reports a NEGATIVE `y`, and a rule over all four would hand any page that calls
   `scrollTo` an abort switch for this engine. `rect[2]` and `rect[3]` are EXTENTS: the block arm's are
   `used_value_border_edge_px`, a content box core/layout/used_value.c asserts non-negative plus a
   non-negative surround; the inline arm's are a `FlowRect`, which core/layout/flow_position.h declares as "a
   position and the two extents that go with it" over a BORDER AREA; and the canvas kind's are the initial
   containing block's dimensions. core/dom/element_view.h states the same rule for the six §6 members that are
   also extents — they "are distances between parallel edges and cannot be negative" — and a border area's two
   are that sentence on a different code path rather than a second rule. */
static bool dl_rect_extents_are_non_negative(const DisplayMark *m)
{
    return m->rect[2].px >= 0.0 && m->rect[3].px >= 0.0;
}

void display_list_seal(DisplayList *dl)
{
    DCHECK(dl != NULL, "a display list was sealed through no list");
    DCHECKF(dl->open_group == 0, "a display list was sealed with the group opened at mark %zu still open",
            dl->open_group - 1);
    DCHECK(!dl->clip.on, "a display list was sealed with a producer's clip still set");
    if (dl->n < dl->cap) {
        DisplayMark *v = dl->n ? lexbor_realloc(dl->v, dl->n * sizeof *v) : NULL;
        CHECK(v != NULL || dl->n == 0, "a display list could not give back its spare capacity");
        if (dl->n == 0) free(dl->v);
        dl->v = v;
        dl->cap = dl->n;
    }
    if (dl->img_n < dl->img_cap) {
        DisplayBitmap *v = dl->img_n ? lexbor_realloc(dl->img, dl->img_n * sizeof *v) : NULL;
        CHECK(v != NULL || dl->img_n == 0, "a display list could not give back its spare bitmap capacity");
        if (dl->img_n == 0) free(dl->img);
        dl->img = v;
        dl->img_cap = dl->img_n;
    }
    if (dl->grad_n < dl->grad_cap) {
        DisplayGradient *v = dl->grad_n ? lexbor_realloc(dl->grad, dl->grad_n * sizeof *v) : NULL;
        CHECK(v != NULL || dl->grad_n == 0, "a display list could not give back its spare gradient capacity");
        if (dl->grad_n == 0) free(dl->grad);
        dl->grad = v;
        dl->grad_cap = dl->grad_n;
    }
    if (dl->path_n < dl->path_cap) {
        DisplayPath *v = dl->path_n ? lexbor_realloc(dl->path, dl->path_n * sizeof *v) : NULL;
        CHECK(v != NULL || dl->path_n == 0, "a display list could not give back its spare path capacity");
        if (dl->path_n == 0) free(dl->path);
        dl->path = v;
        dl->path_cap = dl->path_n;
    }
    if (dl->tile_n < dl->tile_cap) {
        DisplayTile *v = dl->tile_n ? lexbor_realloc(dl->tile, dl->tile_n * sizeof *v) : NULL;
        CHECK(v != NULL || dl->tile_n == 0, "a display list could not give back its spare tile capacity");
        if (dl->tile_n == 0) free(dl->tile);
        dl->tile = v;
        dl->tile_cap = dl->tile_n;
    }
    if (dl->effect_n < dl->effect_cap) {
        FilterEffect *v = dl->effect_n ? lexbor_realloc(dl->effect, dl->effect_n * sizeof *v) : NULL;
        CHECK(v != NULL || dl->effect_n == 0, "a display list could not give back its spare effect capacity");
        if (dl->effect_n == 0) lexbor_free(dl->effect);
        dl->effect = v;
        dl->effect_cap = dl->effect_n;
    }
    if (dl->matrix_n < dl->matrix_cap) {
        DisplayMatrix *v = dl->matrix_n ? lexbor_realloc(dl->matrix, dl->matrix_n * sizeof *v) : NULL;
        CHECK(v != NULL || dl->matrix_n == 0, "a display list could not give back its spare matrix capacity");
        if (dl->matrix_n == 0) lexbor_free(dl->matrix);
        dl->matrix = v;
        dl->matrix_cap = dl->matrix_n;
    }
    if (dl->rrect_n < dl->rrect_cap) {
        DisplayRRect *v = dl->rrect_n ? lexbor_realloc(dl->rrect, dl->rrect_n * sizeof *v) : NULL;
        CHECK(v != NULL || dl->rrect_n == 0, "a display list could not give back its spare rounded clip capacity");
        if (dl->rrect_n == 0) free(dl->rrect);
        dl->rrect = v;
        dl->rrect_cap = dl->rrect_n;
    }
}

void display_list_init(DisplayList *dl)
{
    DCHECK(dl != NULL, "a display list was initialised through no list");
    dl->v = NULL;
    dl->n = dl->cap = 0;
    dl->img = NULL;
    dl->img_n = dl->img_cap = 0;
    dl->path = NULL;
    dl->path_n = dl->path_cap = 0;
    dl->grad = NULL;
    dl->grad_n = dl->grad_cap = 0;
    dl->rrect = NULL;
    dl->rrect_n = dl->rrect_cap = 0;
    dl->tile = NULL;
    dl->tile_n = dl->tile_cap = 0;
    dl->effect = NULL;
    dl->effect_n = dl->effect_cap = 0;
    dl->matrix = NULL;
    dl->matrix_n = dl->matrix_cap = 0;
    dl->open_group = 0;
    dl->clip = (DisplayClip){ 0 };
    dl->on_plane = 0;
}

/* RELEASES BOTH ARRAYS — the marks and the PIXELS THE LIST OWNS. display_list.h's ownership paragraph says
   "freeing the list frees everything the list is", and `DisplayImage`'s says the pixels are part of what the
   list is, so a free that released only the mark array would leak one decoded image per image mark and would
   make that sentence false in the one place it is cashed. Leaves an EMPTY list in both halves rather than a
   freed one, which is the existing contract and is what makes a double free unreachable here too. */
void display_list_free(DisplayList *dl)
{
    size_t i;

    DCHECK(dl != NULL, "a display list was released through no list");
    for (i = 0; i < dl->img_n; i++) free(dl->img[i].rgba);
    free(dl->img);
    dl->img = NULL;
    dl->img_n = dl->img_cap = 0;
    for (i = 0; i < dl->path_n; i++) {
        free(dl->path[i].v);
        svg_gradient_free(&dl->path[i].server);
    }
    free(dl->path);
    dl->path = NULL;
    dl->path_n = dl->path_cap = 0;
    for (i = 0; i < dl->grad_n; i++) css_gradient_used_free(&dl->grad[i].g);
    free(dl->grad);
    dl->grad = NULL;
    dl->grad_n = dl->grad_cap = 0;
    free(dl->tile);
    dl->tile = NULL;
    dl->tile_n = dl->tile_cap = 0;
    lexbor_free(dl->effect);
    dl->effect = NULL;
    dl->effect_n = dl->effect_cap = 0;
    lexbor_free(dl->matrix);
    dl->matrix = NULL;
    dl->matrix_n = dl->matrix_cap = 0;
    free(dl->rrect);
    dl->rrect = NULL;
    dl->rrect_n = dl->rrect_cap = 0;
    free(dl->v);
    dl->v = NULL;
    dl->n = dl->cap = 0;
    dl->open_group = 0;
    dl->clip = (DisplayClip){ 0 };
}

uint32_t display_list_add_bitmap(DisplayList *dl, const uint8_t *rgba, uint32_t w, uint32_t h, size_t n)
{
    DisplayBitmap bm;

    DCHECK(dl != NULL, "image pixels were added to no display list");
    DCHECK(rgba != NULL, "a display list was handed an image with no pixels — an add is a COPY of the "
                         "caller's buffer, so there is no arm here under which the absence of one is a "
                         "statement");
    /* THE EXTENTS AND THE BYTE COUNT ARE ONE FACT AND ARE ASSERTED TO AGREE. A consumer turns `w` and `h`
       into a loop bound and walks `rgba` with it, so two numbers free to disagree is a read past the end of
       an allocation — and both are THIS ENGINE's: core/image/image_decoder.h answers them together out of one
       header it has already decoded, so a disagreement is this engine's own two halves rather than anything a
       document stated. A stranger's malformed image is REFUSED by that decoder and never reaches here, which is
       CLAUDE.md's line between what may be asserted and what must be refused. */
    DCHECK(w > 0 && h > 0,
           "a display list was handed an image with a zero extent. css-images-3 §4.1 \"Object-Sizing Terminology\"'s "
           "natural dimensions are of an image that HAS them and PNG §11.2.1 \"IHDR Image header\" says of its "
           "own two fields that \"Zero is an invalid value\", so a decoder that answered one refused instead — "
           "and a mark over no pixels is ink that cannot be drawn. A caller with nothing to composite appends "
           "NO MARK, which is the positive statement that this element contributed no ink");
    DCHECKF((size_t)w * (size_t)h * 4 == n,
            "a %ux%u image was handed over as %zu bytes where its own extents make it %zu — the two are one "
            "fact and a consumer turns the extents into a loop bound over the bytes, so a disagreement is a "
            "read past the end of the allocation. Both numbers are core/image/image_decoder.h's, answered out "
            "of ONE decoded header, so this is this engine's two halves having come apart and never a claim "
            "about a document's bytes",
            w, h, n, (size_t)w * (size_t)h * 4);
    if (dl->img_n == dl->img_cap) {
        size_t cap = dl->img_cap ? dl->img_cap * 2 : 4;
        DisplayBitmap *v = lexbor_realloc(dl->img, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM growing a display list's bitmap array — a dropped bitmap is an image "
                         "mark naming pixels the list does not hold, which is the one state "
                         "`display_list_bitmap` exists to make impossible");
        dl->img = v;
        dl->img_cap = cap;
    }
    bm.rgba = lexbor_malloc(n);
    CHECK(bm.rgba != NULL, "paint: OOM copying an image into a display list — the copy is what makes the list "
                           "self-contained, so a list that kept the caller's pointer instead would be the "
                           "borrowed lifetime display_list.h refuses outright");
    memcpy(bm.rgba, rgba, n);
    bm.w = w;
    bm.h = h;
    bm.n = n;
    dl->img[dl->img_n] = bm;
    return (uint32_t)dl->img_n++;
}

uint32_t display_list_reserve_bitmap(DisplayList *dl, uint32_t w, uint32_t h)
{
    DisplayBitmap bm;

    DCHECK(dl != NULL && w > 0 && h > 0, "an image slot was reserved in no display list, or with a zero extent");
    if (dl->img_n == dl->img_cap) {
        size_t cap = dl->img_cap ? dl->img_cap * 2 : 4;
        DisplayBitmap *v = lexbor_realloc(dl->img, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM growing a display list's bitmap array");
        dl->img = v;
        dl->img_cap = cap;
    }
    bm.rgba = NULL;
    bm.w = w;
    bm.h = h;
    bm.n = 0;
    dl->img[dl->img_n] = bm;
    return (uint32_t)dl->img_n++;
}

void display_list_fill_bitmap(DisplayList *dl, uint32_t index, const uint8_t *rgba, size_t n)
{
    DisplayBitmap *bm;

    DCHECK(dl != NULL && rgba != NULL && (size_t)index < dl->img_n, "an image slot was filled out of range or "
                                                                    "with no pixels");
    bm = &dl->img[index];
    DCHECKF(bm->rgba == NULL && (size_t)bm->w * bm->h * 4 == n, "a %ux%u image slot was filled twice or with %zu "
            "bytes; display_list_reserve_bitmap's extents and the decoded frame's are one header's",
            bm->w, bm->h, n);
    bm->rgba = lexbor_malloc(n);
    CHECK(bm->rgba != NULL, "paint: OOM copying an image into a display list");
    memcpy(bm->rgba, rgba, n);
    bm->n = n;
}

const DisplayBitmap *display_list_bitmap(const DisplayList *dl, uint32_t index)
{
    DCHECK(dl != NULL, "an image mark's pixels were asked of no display list");
    DCHECKF((size_t)index < dl->img_n,
            "an image mark names bitmap %u of a list that holds %zu. The index is the identity display_list.h "
            "accepts IN PLACE OF a pointer, and this is the invariant that makes it sound: a mark and the "
            "pixels it names enter the list through two calls, so an out-of-range index is those two halves "
            "having come apart — it is caught HERE rather than by a surface walking memory this list never "
            "owned",
            index, dl->img_n);
    return &dl->img[index];
}

/* The op stream is well formed: every op is one canvas_path.h defines but ARC, it ends on an op boundary, every
   coordinate is finite, and a drawing op follows a MOVE. */
static bool dl_path_ops_are_well_formed(const DisplayPath *p)
{
    size_t i = 0;
    bool sub = false;

    while (i < p->ops) {
        CanvasPathOp op = (CanvasPathOp)(int)p->v[i];
        int w = canvas_path_op_width(op);

        if (op == CANVAS_PATH_OP_ARC || (size_t)w > p->ops - i) return false;
        for (int k = 1; k < w; k++)
            if (!isfinite(p->v[i + k])) return false;
        if (op == CANVAS_PATH_OP_MOVE) sub = true;
        else if (!sub) return false;
        i += (size_t)w;
    }
    return true;
}

uint32_t display_list_add_path(DisplayList *dl, const DisplayPath *path)
{
    DisplayPath p = *path;
    size_t n = (size_t)path->ops + path->dash_n;

    DCHECK(dl != NULL && path != NULL && (n == 0 || path->v != NULL), "a path was added from nothing");
    DCHECK(dl_path_ops_are_well_formed(path), "a path mark's op stream is not a MOVE-led, arc-free, finite "
                                              "stream of canvas_path.h ops; svg_paint builds it so");
    for (int k = 0; k < 6; k++) DCHECK(isfinite(path->m[k]), "a path mark's matrix is not finite");
    DCHECK(path->fill_rule == RASTER_FILL_NONZERO || path->fill_rule == RASTER_FILL_EVENODD,
           "a path mark's fill rule is not one of SVG 2 §13.4.2's two");
    DCHECK(!path->stroke || (isfinite(path->width) && path->width > 0 && path->miter_limit >= 1 &&
                             isfinite(path->miter_limit) && isfinite(path->dash_offset) &&
                             path->cap <= RASTER_LINE_CAP_SQUARE && path->join <= RASTER_LINE_JOIN_BEVEL),
           "a stroke path mark carries a width, miter limit, dash offset, cap or join SVG 2 §13.5 makes invalid; "
           "a zero width strokes nothing and lays no mark");
    for (size_t k = 0; k < path->dash_n; k++)
        DCHECK(isfinite(path->v[path->ops + k]) && path->v[path->ops + k] >= 0,
               "a path mark's dash length is negative or not finite, which SVG 2 §13.5.6 makes invalid");
    DCHECK(path->server.nstops == 0 || (path->server.nstops >= 2 && path->server.stops != NULL),
           "a path mark's gradient holds one stop, which SVG 2 §14.2.4.3 paints as a solid colour");
    for (uint32_t k = 0; k < path->server.nstops; k++)
        DCHECK(path->server.stops[k].color.space == CSS_COLOR_SPACE_SRGB && path->server.stops[k].offset >= 0 &&
                   path->server.stops[k].offset <= 1 &&
                   (k == 0 || path->server.stops[k].offset >= path->server.stops[k - 1].offset),
               "a path mark's gradient stop is not an sRGB colour at a used offset in [0, 1], non-decreasing");
    p.v = n ? lexbor_malloc(n * sizeof *p.v) : NULL;
    CHECK(n == 0 || p.v != NULL, "paint: OOM copying a path into a display list");
    if (n) memcpy(p.v, path->v, n * sizeof *p.v);
    svg_gradient_copy(&path->server, &p.server);
    if (dl->path_n == dl->path_cap) {
        size_t cap = dl->path_cap ? dl->path_cap * 2 : 4;
        DisplayPath *v = lexbor_realloc(dl->path, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM growing a display list's paths");
        dl->path = v;
        dl->path_cap = cap;
    }
    dl->path[dl->path_n] = p;
    return (uint32_t)dl->path_n++;
}

const DisplayPath *display_list_path(const DisplayList *dl, uint32_t index)
{
    DCHECKF((size_t)index < dl->path_n, "a path mark names path %u of a list that holds %zu", index, dl->path_n);
    return &dl->path[index];
}

uint32_t display_list_add_gradient(DisplayList *dl, DisplayGradient *gradient)
{
    DCHECK(dl != NULL && gradient != NULL && gradient->g.nstops >= 1, "a gradient with no stops was added");
    for (int k = 0; k < 4; k++) DCHECK(isfinite(gradient->tile[k].px), "a gradient mark's tile is not finite");
    DCHECKF(gradient->tile[2].px >= 0.0 && gradient->tile[3].px >= 0.0 && gradient->step[0].px >= 0.0 &&
            gradient->step[1].px >= 0.0 && isfinite(gradient->step[0].px) && isfinite(gradient->step[1].px),
            "a gradient tile of %g x %g stepping %g, %g; css-backgrounds-3 §2.9 sizes are non-negative",
            gradient->tile[2].px, gradient->tile[3].px, gradient->step[0].px, gradient->step[1].px);
    if (dl->grad_n == dl->grad_cap) {
        size_t cap = dl->grad_cap ? dl->grad_cap * 2 : 4;
        DisplayGradient *v = lexbor_realloc(dl->grad, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM growing a display list's gradients");
        dl->grad = v;
        dl->grad_cap = cap;
    }
    dl->grad[dl->grad_n] = *gradient;
    memset(&gradient->g, 0, sizeof gradient->g);
    return (uint32_t)dl->grad_n++;
}

const DisplayGradient *display_list_gradient(const DisplayList *dl, uint32_t index)
{
    DCHECKF((size_t)index < dl->grad_n, "a gradient mark names gradient %u of a list that holds %zu", index,
            dl->grad_n);
    return &dl->grad[index];
}

size_t display_list_bitmap_count(const DisplayList *dl)
{
    DCHECK(dl != NULL, "the bitmap count of no display list was asked for");
    return dl->img_n;
}

bool display_mark_visual_rect(const DisplayMark *m, double r[4], CssEnvSet *env, bool *unbounded)
{
    const double soft = DISPLAY_SHADOW_REACH * m->blur.px;
    RasterPath p;
    bool any;

    *unbounded = false;
    *env = CSS_ENV_NONE;
    switch (m->kind) {
    case DISPLAY_MARK_FILL_CANVAS:
        *unbounded = true;
        return false;
    case DISPLAY_MARK_FILL_RECT:
    case DISPLAY_MARK_BORDER:
    case DISPLAY_MARK_IMAGE:
    case DISPLAY_MARK_GRADIENT:
    case DISPLAY_MARK_PATH:
    case DISPLAY_MARK_SURFACE:
    case DISPLAY_MARK_BACKDROP:
    case DISPLAY_MARK_SHADOW: {
        const double out = m->shadow_inset ? 0.0 : soft;

        for (int k = 0; k < 4; k++) *env |= m->rect[k].env;
        r[0] = m->rect[0].px - out;
        r[1] = m->rect[1].px - out;
        r[2] = m->rect[0].px + m->rect[2].px + out;
        r[3] = m->rect[1].px + m->rect[3].px + out;
        return m->rect[2].px > 0.0 && m->rect[3].px > 0.0;
    }
    case DISPLAY_MARK_GLYPH:
        if (!(m->glyph.em.px > 0.0)) return false;
        *env = m->glyph.origin_x.env | m->glyph.origin_y.env | m->glyph.em.env;
        raster_path_init(&p);
        font_metrics_glyph_outline(m->glyph.face, m->glyph.glyph, m->glyph.em.px, m->glyph.origin_x.px,
                                   m->glyph.origin_y.px, m->glyph.synthesis, &p);
        any = raster_path_control_bounds(&p, r);
        raster_path_free(&p);
        *env |= m->blur.env;
        for (int k = 0; any && k < 4; k++) r[k] += k < 2 ? -soft : soft;
        return any;
    case DISPLAY_MARK_GROUP_BEGIN:
    case DISPLAY_MARK_GROUP_END:
        return false;
    }
    return false;
}

/* Unites x0, y0, x1, y1 (and `env`) into group mark `g`'s bounds; a zero-area `rect` holds nothing yet. */
static void dl_group_unite(DisplayMark *g, const double r[4], CssEnvSet env)
{
    double x0 = r[0], y0 = r[1], x1 = r[2], y1 = r[3];

    DCHECKF(isfinite(x0) && isfinite(y0) && isfinite(x1) && isfinite(y1) && x0 <= x1 && y0 <= y1,
            "a visual rect (%g, %g)-(%g, %g) is not a finite box", x0, y0, x1, y1);
    if (g->rect[2].px > 0.0 && g->rect[3].px > 0.0) {
        x0 = fmin(x0, g->rect[0].px);
        y0 = fmin(y0, g->rect[1].px);
        x1 = fmax(x1, g->rect[0].px + g->rect[2].px);
        y1 = fmax(y1, g->rect[1].px + g->rect[3].px);
        env |= g->rect[0].env;
    }
    g->rect[0] = (DisplayPx){ x0, env };
    g->rect[1] = (DisplayPx){ y0, env };
    g->rect[2] = (DisplayPx){ x1 - x0, env };
    g->rect[3] = (DisplayPx){ y1 - y0, env };
}

/* The group bookkeeping of one append at index `at`: a GROUP_BEGIN opens, a GROUP_END closes the innermost
   open group and unites its bounds into its parent's, and any other mark unites its visual rect into the
   innermost open group. */
static void dl_track_groups(DisplayList *dl, size_t at)
{
    DisplayMark *m = &dl->v[at], *g;
    double r[4];
    CssEnvSet env;
    bool unbounded;

    switch (m->kind) {
    case DISPLAY_MARK_GROUP_BEGIN:
        CHECK(at < UINT32_MAX, "a display list holds more marks than a group's parent index can name");
        m->group_parent = (uint32_t)dl->open_group;
        dl->open_group = at + 1;
        return;
    case DISPLAY_MARK_GROUP_END:
        DCHECKF(dl->open_group > 0, "display mark %zu closes a paint group none opened", at);
        g = &dl->v[dl->open_group - 1];
        dl->open_group = g->group_parent;
        /* A filtered group's image reaches past its marks, and its bounds are the image's. */
        if (g->effect_n > 0 && g->rect[2].px > 0.0 && g->rect[3].px > 0.0) {
            double out = filter_surface_outset(dl->effect + g->effect, g->effect_n);

            for (int k = 0; k < 2; k++) {
                g->rect[k].px -= out;
                g->rect[k + 2].px += 2.0 * out;
            }
        }
        if (dl->open_group == 0) return;
        if (g->matrix != 0) {
            const DisplayMatrix *map = &dl->matrix[g->matrix - 1];
            const double own[4] = { g->rect[0].px, g->rect[1].px, g->rect[0].px + g->rect[2].px, g->rect[1].px + g->rect[3].px };
            double inverse[9];

            if (!(own[2] > own[0] && own[3] > own[1]) || !raster_warp_invert(map->m, inverse)) return;
            if (raster_warp_bounds(map->m, own, r)) dl_group_unite(&dl->v[dl->open_group - 1], r, g->rect[0].env | map->env);
            else dl->v[dl->open_group - 1].group_unbounded = 1;
            return;
        }
        if (g->group_unbounded) dl->v[dl->open_group - 1].group_unbounded = 1;
        if (!(g->rect[2].px > 0.0 && g->rect[3].px > 0.0)) return;
        r[0] = g->rect[0].px;
        r[1] = g->rect[1].px;
        r[2] = g->rect[0].px + g->rect[2].px;
        r[3] = g->rect[1].px + g->rect[3].px;
        dl_group_unite(&dl->v[dl->open_group - 1], r, g->rect[0].env);
        return;
    case DISPLAY_MARK_FILL_RECT:
    case DISPLAY_MARK_FILL_CANVAS:
    case DISPLAY_MARK_BORDER:
    case DISPLAY_MARK_GLYPH:
    case DISPLAY_MARK_PATH:
    case DISPLAY_MARK_GRADIENT:
    case DISPLAY_MARK_IMAGE:
    case DISPLAY_MARK_SHADOW:
    case DISPLAY_MARK_SURFACE:
    case DISPLAY_MARK_BACKDROP:
        break;
    }
    if (dl->open_group == 0) return;
    g = &dl->v[dl->open_group - 1];
    if (display_mark_visual_rect(m, r, &env, &unbounded)) dl_group_unite(g, r, env);
    if (unbounded) g->group_unbounded = 1;
}

static void dl_rrect_push(DisplayList *dl, const DisplayRRect *r)
{
    for (int k = 0; k < 4; k++)
        DCHECKF(isfinite(r->rect[k].px) && (k < 2 || r->rect[k].px >= 0.0) && r->radii[k][0].px >= 0.0 &&
                    r->radii[k][1].px >= 0.0,
                "a rounded rectangle's coordinate %d is %g with radii %g and %g: a finite rectangle of non-negative extent "
                "and radii", k, r->rect[k].px, r->radii[k][0].px, r->radii[k][1].px);
    if (dl->rrect_n == dl->rrect_cap) {
        size_t cap = dl->rrect_cap ? dl->rrect_cap * 2 : 4;
        DisplayRRect *v = lexbor_realloc(dl->rrect, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM growing a display list's rounded clips");
        dl->rrect = v;
        dl->rrect_cap = cap;
    }
    CHECK(dl->rrect_n < UINT32_MAX, "a display list holds more rounded clips than a mark can name");
    dl->rrect[dl->rrect_n++] = *r;
}

bool display_list_set_held(DisplayList *dl, bool held)
{
    const bool prior = dl->held != 0;

    dl->held = held;
    return prior;
}

void display_list_cut_to_window(DisplayList *dl) { dl->window_cut = 1; }

void display_list_set_page(DisplayList *dl, int x, int y)
{
    dl->page[0] = x;
    dl->page[1] = y;
}

bool display_list_moves(const DisplayList *dl)
{
    size_t depth = 0;
    uint8_t outer = 0;

    if (dl->window_cut) return false;
    for (size_t i = 0; i < dl->n; i++) {
        const DisplayMark *m = &dl->v[i];

        if (depth > 0 && m->held != outer && m->kind != DISPLAY_MARK_FILL_CANVAS) return false;
        if (m->kind == DISPLAY_MARK_GROUP_BEGIN && depth++ == 0) outer = m->held;
        if (m->kind == DISPLAY_MARK_GROUP_END) depth--;
    }
    return true;
}

void display_list_set_clip(DisplayList *dl, const DisplayPx rect[4], const DisplayRRect *rounded, size_t n)
{
    DCHECK(dl != NULL && rect != NULL && (n == 0 || rounded != NULL), "a clip was set with an operand missing");
    for (int k = 0; k < 4; k++) {
        DCHECKF(isfinite(rect[k].px) && (k < 2 || rect[k].px >= 0.0),
                "a display list's clip coordinate %d is %g: a clip is a finite rectangle of non-negative extent",
                k, rect[k].px);
        dl->clip.rect[k] = rect[k];
    }
    dl->clip.on = 1;
    /* Offers of one box's contents set one clip after another: a set equal to the last one laid is that one. */
    if (n > 0 && dl->rrect_n >= n && !memcmp(dl->rrect + dl->rrect_n - n, rounded, n * sizeof *rounded)) {
        dl->clip.rounded = (uint32_t)(dl->rrect_n - n);
        dl->clip.rounded_n = (uint32_t)n;
        return;
    }
    dl->clip.rounded = (uint32_t)dl->rrect_n;
    dl->clip.rounded_n = (uint32_t)n;
    for (size_t i = 0; i < n; i++) dl_rrect_push(dl, &rounded[i]);
}

/* `a` (x, y, width, height) intersected with `b` in place: each edge the inner of the two, its facts both edges'
   (a clip edge at one viewport is the other box's at another), and an empty overlap of zero extent. */
static void dl_rect_intersect(DisplayPx a[4], const DisplayPx b[4])
{
    for (int k = 0; k < 2; k++) {
        double lo = a[k].px > b[k].px ? a[k].px : b[k].px;
        double ae = a[k].px + a[k + 2].px, be = b[k].px + b[k + 2].px, hi = ae < be ? ae : be;
        CssEnvSet env = a[k].env | b[k].env | a[k + 2].env | b[k + 2].env;

        a[k] = (DisplayPx){ lo, a[k].env | b[k].env };
        a[k + 2] = (DisplayPx){ hi > lo ? hi - lo : 0.0, env };
    }
}

void display_list_narrow_clip(DisplayList *dl, const DisplayRRect *edge)
{
    bool curved = false;

    DCHECK(dl != NULL && edge != NULL, "a clip was narrowed with an operand missing");
    if (dl->clip.on) {
        dl_rect_intersect(dl->clip.rect, edge->rect);
    } else {
        dl->clip = (DisplayClip){ .on = 1 };
        memcpy(dl->clip.rect, edge->rect, sizeof dl->clip.rect);
    }
    for (int c = 0; c < 4; c++) curved = curved || edge->radii[c][0].px > 0.0;
    if (!curved) return;
    /* A clip names one run of the list's rounded rectangles, so the ones that stand are laid again before the new. */
    if (dl->clip.rounded + dl->clip.rounded_n != dl->rrect_n || dl->clip.rounded_n == 0) {
        uint32_t from = dl->clip.rounded, n = dl->clip.rounded_n;

        dl->clip.rounded = (uint32_t)dl->rrect_n;
        for (uint32_t i = 0; i < n; i++) {
            DisplayRRect r = dl->rrect[from + i];

            dl_rrect_push(dl, &r);
        }
    }
    dl_rrect_push(dl, edge);
    dl->clip.rounded_n++;
}

uint32_t display_list_add_tile(DisplayList *dl, const DisplayTile *t)
{
    DCHECK(dl != NULL && t != NULL, "a background tile was laid with an operand missing");
    DCHECKF(isfinite(t->tile[0].px) && isfinite(t->tile[1].px) && t->tile[2].px > 0.0 && t->tile[3].px > 0.0 &&
                isfinite(t->tile[2].px) && isfinite(t->tile[3].px) && t->step[0].px >= 0.0 && t->step[1].px >= 0.0 &&
                isfinite(t->step[0].px) && isfinite(t->step[1].px),
            "a tile at (%g, %g) of %g x %g stepping %g, %g is not a finite tile of some extent", t->tile[0].px,
            t->tile[1].px, t->tile[2].px, t->tile[3].px, t->step[0].px, t->step[1].px);
    if (dl->tile_n == dl->tile_cap) {
        size_t cap = dl->tile_cap ? dl->tile_cap * 2 : 4;
        DisplayTile *v = lexbor_realloc(dl->tile, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM growing a display list's tiles");
        dl->tile = v;
        dl->tile_cap = cap;
    }
    CHECK(dl->tile_n < UINT32_MAX, "a display list holds more tiles than a mark can name");
    dl->tile[dl->tile_n++] = *t;
    return (uint32_t)dl->tile_n;
}

uint32_t display_list_add_effects(DisplayList *dl, const FilterEffect *e, uint32_t n)
{
    if (dl->effect_n + n > dl->effect_cap) {
        size_t cap = (dl->effect_n + n) * 2;
        FilterEffect *v = lexbor_realloc(dl->effect, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM growing a display list's filter effects");
        dl->effect = v;
        dl->effect_cap = cap;
    }
    CHECK(dl->effect_n + n < UINT32_MAX, "a display list holds more filter effects than a mark can name");
    if (n > 0) memcpy(dl->effect + dl->effect_n, e, n * sizeof *e);
    dl->effect_n += n;
    return (uint32_t)(dl->effect_n - n);
}

void display_list_set_plane(DisplayList *dl, const double at[2], double ratio)
{
    dl->on_plane = at != NULL;
    if (at == NULL) return;
    dl->plane_at[0] = at[0];
    dl->plane_at[1] = at[1];
    dl->plane_ratio = ratio;
}

/* The edges of box mark `m` at whole pixels of its layout, which leaves the rasterizer none to move. */
static void dl_snap_to_layout(const DisplayList *dl, DisplayMark *m)
{
    const double k = dl->plane_ratio;

    for (int a = 0; a < 2 && m->kind != DISPLAY_MARK_SHADOW; a++) {
        const double lo = (m->rect[a].px - dl->plane_at[a]) * k, hi = lo + m->rect[a + 2].px * k;
        const double from = floor(lo + 0.5), to = floor(hi + 0.5);

        m->rect[a].px = from / k + dl->plane_at[a];
        m->rect[a + 2].px = (to == from && hi - lo > 4.0 / 64.0 ? 1.0 : to - from) / k;
    }
    m->whole_px = 0;
}

uint32_t display_list_add_matrix(DisplayList *dl, const DisplayMatrix *matrix)
{
    for (int k = 0; k < 9; k++)
        DCHECKF(isfinite(matrix->m[k]), "entry %d of a transformed group's matrix is %g", k, matrix->m[k]);
    if (dl->matrix_n == dl->matrix_cap) {
        size_t cap = dl->matrix_cap ? dl->matrix_cap * 2 : 4;
        DisplayMatrix *v = lexbor_realloc(dl->matrix, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM growing a display list's matrices");
        dl->matrix = v;
        dl->matrix_cap = cap;
    }
    CHECK(dl->matrix_n < UINT32_MAX, "a display list holds more matrices than a mark can name");
    dl->matrix[dl->matrix_n++] = *matrix;
    return (uint32_t)dl->matrix_n;
}

uint32_t display_list_add_shadow_box(DisplayList *dl, const DisplayRRect *box)
{
    DCHECK(dl != NULL && box != NULL, "a shadow's box was laid with an operand missing");
    dl_rrect_push(dl, box);
    return (uint32_t)dl->rrect_n;
}

DisplayClip display_list_clip(const DisplayList *dl) { return dl->clip; }

void display_list_restore_clip(DisplayList *dl, DisplayClip clip)
{
    DCHECKF((size_t)clip.rounded + clip.rounded_n <= dl->rrect_n,
            "a clip of rounded rectangles %u to %u was restored to a list that holds %zu", clip.rounded,
            clip.rounded + clip.rounded_n, dl->rrect_n);
    dl->clip = clip;
}

void display_list_append(DisplayList *dl, const DisplayMark *mark)
{
    DisplayMark *laid;

    DCHECK(dl != NULL, "a mark was appended to no display list");
    DCHECK(mark != NULL, "a display list was appended to with no mark — an append is a COPY of the caller's "
                         "mark, so there is no arm here under which the absence of one is a statement");
    DCHECK(dl_kind_is_defined(mark->kind),
           "a display mark carries a kind this component does not define. The enum is a closed VOCABULARY this "
           "engine writes and the predicate above is a switch, so a value that fails it is this engine's own "
           "uninitialised memory rather than a document's — a kind somebody ADDED would have been named at "
           "compile time by -Wswitch instead. See display_list.h's residual for which kinds CSS 2.1 §E.2 "
           "\"Painting order\"'s sub-lists still name and which diff builds each");
    /* THE SPACE AND THE ALPHA ARE THIS ENGINE'S OWN AND ARE THEREFORE ASSERTABLE, which is the line
       CLAUDE.md draws and which a colour read out of a page makes worth drawing explicitly. The page states
       the SPECIFIED colour and this engine states the used one: the space is sRGB because the painter ran CSS
       Color 4 §11 "Converting Colors" on it, and the alpha is in range because CSS Color 4 §16.1.2 puts it
       there — core/css/css_color.h records that sentence in its own words, "<alpha-value>s which were
       specified outside the valid range are clamped at parse time". Neither is a claim about what the
       document declared. */
    DCHECK(dl_colors_are_srgb(mark),
           "a display mark's colour is not in sRGB. CSS Color 4 §11 \"Converting Colors\" is the painter's to "
           "run, once, where the cascade is read; a mark whose space were free to vary would make every "
           "consumer of a list ask a question the painter already answered, and two answers to one question is "
           "the shape that drifts. For a `DISPLAY_MARK_BORDER` this is asked of all FOUR of CSS 2.1 §8.5 "
           "\"Border properties\"' colours, one per side, and not of the unused `color` field");
    DCHECK(dl_alphas_are_in_range(mark),
           "a display mark's alpha is outside [0, 1]. CSS Color 4 §16.1.2 clamps an <alpha-value> at parse "
           "time, so a value outside the range did not come from a declaration — it came from arithmetic this "
           "engine performed on one");
    DCHECK(mark->kind != DISPLAY_MARK_BORDER || dl_border_widths_are_non_negative(mark),
           "a border mark carries a NEGATIVE used border width. css-backgrounds-3 §3.3 \"Line Thickness: the "
           "border-width properties\"' `<line-width>` is a non-negative `<length>` so lexbor drops a negative "
           "declaration, and CSS 2.1 §17.6.2 \"The collapsing border model\"'s widths are halves of "
           "non-negative numbers — so a negative here is a used value core/layout/used_value.c derived rather "
           "than one an author wrote, and the border area it describes would extend OUTSIDE the box's border "
           "box");
    DCHECKF((mark->kind == DISPLAY_MARK_FILL_RECT || mark->kind == DISPLAY_MARK_BORDER ||
             mark->kind == DISPLAY_MARK_GRADIENT || mark->kind == DISPLAY_MARK_SHADOW || mark->tile != 0 ||
             mark->kind == DISPLAY_MARK_SURFACE || mark->kind == DISPLAY_MARK_BACKDROP) ? dl_radii_fit(mark)
                                                   : dl_radii_are_zero(mark),
            "a display mark of kind %d carries corner radii that are negative, non-finite or past §4.5's scaling "
            "for a %g x %g box, or radii on a kind that has no corners. used_value_border_radii_px derives them",
            (int)mark->kind, mark->rect[2].px, mark->rect[3].px);
    DCHECKF((mark->kind == DISPLAY_MARK_SURFACE) == (mark->surface != 0),
            "a display mark of kind %d names child document %u: a surface names the document it embeds and no "
            "other kind names one", (int)mark->kind, mark->surface);
    DCHECKF(mark->kind == DISPLAY_MARK_GROUP_BEGIN
                ? mark->opacity >= 0.0 && mark->opacity <= 1.0 && mark->group_op <= DISPLAY_GROUP_MASK_EXCLUDE &&
                  (mark->group_op == DISPLAY_GROUP_OVER || (mark->opacity == 1.0 && dl->open_group > 0))
                : mark->opacity == 0.0 && mark->group_op == 0 && mark->group_luminance == 0 && mark->blend == 0,
            "a display mark of kind %d carries opacity %g and group operator %d: a group's opacity is in [0, 1], a mask's "
            "group is inside the one it masks, and no other kind has either",
            (int)mark->kind, mark->opacity, (int)mark->group_op);
    DCHECKF((mark->kind == DISPLAY_MARK_GROUP_BEGIN || mark->kind == DISPLAY_MARK_BACKDROP || mark->effect_n == 0) &&
                (size_t)mark->effect + mark->effect_n <= dl->effect_n,
            "a display mark of kind %d names %u effects from %u of a list that holds %zu; display_list_add_effects answers the "
            "first", (int)mark->kind, mark->effect_n, mark->effect, dl->effect_n);
    DCHECKF(mark->matrix <= (mark->kind == DISPLAY_MARK_GROUP_BEGIN ? dl->matrix_n : 0),
            "a display mark of kind %d names matrix %u of %zu; a group names one display_list_add_matrix answered",
            (int)mark->kind, mark->matrix, dl->matrix_n);
    DCHECK(mark->kind != DISPLAY_MARK_BACKDROP || (dl->open_group > 0 && dl->open_group == dl->n),
           "a backdrop's image is not the first mark of an open group, whose own marks it would take for its backdrop");
    DCHECKF((mark->kind == DISPLAY_MARK_SHADOW) == (mark->shadow_box != 0) && mark->shadow_box <= dl->rrect_n,
            "a display mark of kind %d names shadow box %u of %zu: a shadow, and no other kind, names one "
            "display_list_add_shadow_box answered", (int)mark->kind, mark->shadow_box, dl->rrect_n);
    DCHECKF(isfinite(mark->blur.px) && mark->blur.px >= 0.0 &&
                (mark->blur.px == 0.0 || mark->kind == DISPLAY_MARK_SHADOW || mark->kind == DISPLAY_MARK_GLYPH ||
                 mark->kind == DISPLAY_MARK_PATH),
            "a display mark of kind %d is blurred by %g: a box's shadow and a text's are, by a finite radius that is not "
            "negative", (int)mark->kind, mark->blur.px);
    DCHECKF(mark->tile <= (mark->kind == DISPLAY_MARK_IMAGE ? dl->tile_n : 0), "a display mark of kind %d names tile %u of "
            "%zu; an image of a background layer names one display_list_add_tile answered", (int)mark->kind, mark->tile,
            dl->tile_n);
    DCHECK(!mark->clip.on, "a producer laid its own clip on a mark; display_list_set_clip is the one source of it");
    DCHECK(mark->kind != DISPLAY_MARK_BORDER || dl_border_styles_are_defined(mark),
           "a border mark carries a line style outside CSS 2.1 §8.5.3 \"Border style: 'border-top-style', "
           "'border-right-style', 'border-bottom-style', 'border-left-style', and 'border-style'\"' ten. That "
           "value type is a closed list and core/css/css_shorthand.c validates every declaration against it, "
           "dropping the ones that do not match — so a style here that this vocabulary does not define is this "
           "engine's grammar and this engine's vocabulary having come apart, never a keyword a document wrote");
    /* THE GEOMETRY, ASSERTED HERE BECAUSE NOTHING UPSTREAM OF THIS DOOR ASSERTS IT. The paragraph that stood
       here REFUSED these two invariants as "a second copy of one rule", naming core/dom/element_view.h's
       assert "at `ev_length_long` where §6's six extents are produced" as the first copy. It is REWRITTEN
       RATHER THAN DELETED because its reasoning is the one a reader re-derives — an invariant belongs at its
       producer — and only its PREMISE is wrong: there is no first copy on either path. `ev_length_long` has
       THREE callers and every one is a `long` IDL member, which is exactly the six extents element_view.h
       names beside it; a MARK'S RECTANGLE REACHES NONE OF THEM. `element_view_bounding_box_px` answers in
       `CssPx` through `ev_border_area_px`, and core/paint/box_paint.c's `bp_canvas_region` answers out of
       core/frame/viewport.h's initial containing block — a different member, a different type and a different
       call. WHETHER THE PREMISE WAS EVER TRUE IS NOT ESTABLISHABLE FROM THIS CHECKOUT, which is a shallow
       clone; that it is false at `origin/main` is what a reader can check, by reading who calls
       `ev_length_long`.
       THEY ARE THIS COMPONENT'S BECAUSE THIS IS THE ONE DOOR. display_list.h states that an append is "the
       ONLY way ink enters a list", so an invariant asked here covers every mark of every kind and every
       producer, present and future, where a producer-side one covers the producer somebody remembered — and
       the canvas kind's rectangle is produced by a function in another component that this one never sees.
       AND THEY ARE THE FIRST CONSUMER'S PRECONDITION rather than tidiness: a surface that turns this
       rectangle into scanlines turns `rect[2]` and `rect[3]` into a loop bound and an allocation size, where
       a NaN is UNDEFINED BEHAVIOUR at the cast to an integer and a negative extent is a byte count that is
       not one. */
    DCHECK(!dl_kind_has_rect(mark->kind) || dl_rect_is_finite(mark),
           "a display mark's rectangle carries a coordinate that is not FINITE. Every one of the four is a "
           "used value this engine derived — core/dom/element_view.c's border area for the two box kinds, "
           "core/frame/viewport.h's initial containing block for the canvas — so a NaN or an infinity is a "
           "derivation that lost an operand and never a number a document stated. FIX IT AT THE PRODUCER the "
           "mark's kind names, not here: this is the door every mark enters by and therefore the place the "
           "loss is NOTICED, which is not the place it happened");
    DCHECK(!dl_kind_has_rect(mark->kind) || dl_rect_extents_are_non_negative(mark),
           "a display mark's rectangle carries a NEGATIVE width or height. core/dom/element_view.h states the "
           "rule for CSSOM VIEW §6 \"Extensions to the Element Interface\"' six `long` extents — they \"are "
           "distances between parallel edges and cannot be negative\" — and a border area's two are the same "
           "sentence: a content box core/layout/used_value.c asserts non-negative, plus a surround CSS 2.1 "
           "§8.4 and css-backgrounds-3 §3.3 both forbid to be negative. This is asked of `rect[2]` and "
           "`rect[3]` ALONE and never of `rect[0]` or `rect[1]`, which are CLIENT coordinates and are "
           "legitimately negative for a box scrolled above the viewport");
    DCHECK(mark->kind != DISPLAY_MARK_GLYPH || dl_glyph_is_finite(mark),
           "a glyph mark carries a PEN POSITION or an EM that is not FINITE. All three are arithmetic this "
           "engine performed — core/layout/line_box.h's per-character position over CSS 2.2 §9.4.2's fill, "
           "and the computed `font-size` css-fonts-4 §2.5's `Computed value:` line makes an absolute length "
           "— so a NaN or an infinity is a derivation that lost an operand and never a number a document "
           "stated. FIX IT AT THE PRODUCER: this is the door every mark enters by and therefore the place the "
           "loss is NOTICED, which is not the place it happened");
    DCHECK(mark->kind != DISPLAY_MARK_GLYPH || dl_glyph_em_is_non_negative(mark),
           "a glyph mark carries a NEGATIVE em. css-fonts-4 §2.5 \"Font size: the font-size property\" gives "
           "the property a `<length-percentage [0,∞]>` arm, and css-values-4 §5.1 \"Range Restrictions and "
           "Range Definition Notation\" makes that restriction the PARSER's — a declaration outside the range "
           "is dropped rather than clamped — so a negative here is this engine's own arithmetic on a value "
           "that was already non-negative, and the glyph it scales would be drawn INSIDE OUT");
    /* AN IMAGE MARK NAMES PIXELS THIS LIST ALREADY HOLDS. This is the append-side half of the invariant
       `display_list_bitmap` states at the read, and it is asked HERE because this is the door display_list.h
       says every mark enters by — a mark whose index is out of range is caught when it is LAID rather than
       when it is drawn, which is the difference between naming the producer and naming the rasterizer. The
       order it forces is the right one and is the only order that works: the pixels are added first and the
       mark that names them second, so an index is never a promise about a bitmap that has not arrived. */
    DCHECKF(mark->kind != DISPLAY_MARK_IMAGE || (size_t)mark->image.bitmap < dl->img_n,
            "an image mark names bitmap %u of a list that holds %zu. `display_list_add_bitmap` answers the "
            "index a mark must carry, so a mark built with one this list has not issued was not built from "
            "that answer",
            mark->image.bitmap, dl->img_n);
    DCHECKF(mark->kind != DISPLAY_MARK_GRADIENT || (size_t)mark->gradient < dl->grad_n,
            "a gradient mark names gradient %u of a list that holds %zu; display_list_add_gradient answers the "
            "index", mark->gradient, dl->grad_n);
    DCHECKF(mark->kind != DISPLAY_MARK_PATH || (size_t)mark->path < dl->path_n,
            "a path mark names path %u of a list that holds %zu; display_list_add_path answers the index",
            mark->path, dl->path_n);
    DCHECKF(mark->kind != DISPLAY_MARK_IMAGE || image_orientation_is_valid((int)mark->image.orientation),
            "an image mark carries orientation %d; box_paint.c copies the image record's, one of EXIF's eight",
            (int)mark->image.orientation);
    DCHECK(mark->kind != DISPLAY_MARK_IMAGE || (mark->image.filter >= DISPLAY_IMAGE_FILTER_MIPMAP &&
                                                mark->image.filter <= DISPLAY_IMAGE_FILTER_NEAREST),
           "an image mark names no filter; box_paint.c's bp_image_filter answers its element's");
    if (dl->n == dl->cap) {
        size_t cap = dl->cap ? dl->cap * 2 : 8;
        DisplayMark *v = lexbor_realloc(dl->v, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM growing a display list — a dropped mark is ink that is silently absent "
                         "from a sequence whose whole statement is that it is complete and in CSS 2.1 §E.2 "
                         "\"Painting order\"'s order, and no consumer could tell that list from a document "
                         "with less in it");
        dl->v = v;
        dl->cap = cap;
    }
    DCHECKF(mark->kind != DISPLAY_MARK_GROUP_BEGIN ||
            (mark->rect[0].px == 0.0 && mark->rect[1].px == 0.0 && mark->rect[2].px == 0.0 &&
             mark->rect[3].px == 0.0 && mark->group_parent == 0 && mark->group_unbounded == 0),
            "a group mark arrived with bounds (%g, %g, %g, %g), parent %u or unbounded %d; the list computes "
            "them from the marks the group holds", mark->rect[0].px, mark->rect[1].px, mark->rect[2].px,
            mark->rect[3].px, mark->group_parent, mark->group_unbounded);
    laid = &dl->v[dl->n++];
    *laid = *mark;
    if (dl->clip.on && (mark->kind != DISPLAY_MARK_GROUP_BEGIN || mark->matrix != 0) && mark->kind != DISPLAY_MARK_GROUP_END &&
        mark->kind != DISPLAY_MARK_FILL_CANVAS)
        laid->clip = dl->clip;
    laid->held = dl->held;
    if (dl->on_plane && laid->whole_px) dl_snap_to_layout(dl, laid);
    dl_track_groups(dl, dl->n - 1);
}

CssEnvSet display_list_env(const DisplayList *dl)
{
    CssEnvSet env = CSS_ENV_NONE;
    size_t i;
    unsigned k;

    DCHECK(dl != NULL, "the environment set of no display list was asked for");
    /* THE UNION OVER EVERY COORDINATE OF EVERY MARK, which is css_length.h's own rule for a sum read over a
       sequence instead of over two operands: "the sum of two lengths derived from DIFFERENT facts is a
       function of BOTH, which is the union". The COLOUR contributes nothing — a used colour is a function of
       the cascade and of `currentcolor`'s walk up the tree, and neither is one of core/frame/viewport.h's
       picked facts — so a list of ink whose geometry is determined is a list with no arm to explore however
       many colours are in it. */
    for (i = 0; i < dl->n; i++) {
        /* AND THE LENGTHS A KIND CARRIES BESIDE ITS RECTANGLE, asked over a SWITCH so that the union cannot
           silently stop covering a mark. A border's four USED WIDTHS are such lengths and they are not
           determined in general: core/layout/used_value.h states that a `border: 1px solid` "arrives carrying
           the DEVICE PIXEL RATIO's" fact, because css-values §6 snaps a border width to a whole number of
           device pixels. A union over `rect` alone would therefore report CSS_ENV_NONE for a list whose only
           ink is a bordered box at determined coordinates — the POSITIVE statement that this ink is the same
           ink under every arm, made about ink that moves, which is the identical defect carrying the canvas
           kind's extent exists to prevent. The fill kinds are a deliberate `break` and not an omission: they
           have no length but the rectangle, and `side` is a field their kind does not use, so reading it here
           would union memory no builder of theirs wrote. */
        /* A clip moves with the box it is offset from. */
        if (dl->v[i].clip.on)
            for (k = 0; k < 4; k++) env |= dl->v[i].clip.rect[k].env;
        for (uint32_t c = 0; c < dl->v[i].clip.rounded_n; c++) {
            const DisplayRRect *rr = &dl->rrect[dl->v[i].clip.rounded + c];

            for (k = 0; k < 4; k++) env |= rr->rect[k].env | rr->radii[k][0].env | rr->radii[k][1].env;
        }
        switch (dl->v[i].kind) {
        case DISPLAY_MARK_FILL_RECT:
        case DISPLAY_MARK_FILL_CANVAS:
        /* AN IMAGE JOINS THE FILL KINDS AND NOT THE BORDER KIND, which is a claim about where its lengths are
           rather than a convenience. Its rectangle is the only length it carries: the bitmap's own extents are
           a property of the DECODED RESOURCE — css-images-3 §4.1 "Object-Sizing Terminology"' natural dimensions,
           which PNG §11.2.1 "IHDR Image header" states in the file — so they are a function of no picked fact
           this engine models and contribute CSS_ENV_NONE, exactly as a colour does. What DOES move is the area
           it is composited into, and that is `rect`. */
        case DISPLAY_MARK_IMAGE:
        /* A surface's lengths are its embedding's; the child's own ink is in the child's frame. */
        case DISPLAY_MARK_SURFACE:
        case DISPLAY_MARK_BACKDROP:
            for (k = 0; k < 4; k++) env |= dl->v[i].rect[k].env;
            for (k = 0; k < 8; k++) env |= dl->v[i].radii[k / 2][k % 2].env;
            if (dl->v[i].tile != 0) {
                const DisplayTile *t = &dl->tile[dl->v[i].tile - 1];

                for (k = 0; k < 4; k++) env |= t->tile[k].env;
                env |= t->step[0].env | t->step[1].env;
            }
            break;
        /* A gradient's tiles are placed and sized by lengths of their own (background-position and -size). */
        case DISPLAY_MARK_GRADIENT: {
            const DisplayGradient *gr = display_list_gradient(dl, dl->v[i].gradient);

            for (k = 0; k < 4; k++) env |= dl->v[i].rect[k].env | gr->tile[k].env;
            for (k = 0; k < 8; k++) env |= dl->v[i].radii[k / 2][k % 2].env;
            env |= gr->step[0].env | gr->step[1].env;
            break;
        }
        case DISPLAY_MARK_SHADOW: {
            const DisplayRRect *box = &dl->rrect[dl->v[i].shadow_box - 1];

            for (k = 0; k < 4; k++) env |= dl->v[i].rect[k].env | box->rect[k].env;
            for (k = 0; k < 8; k++) env |= dl->v[i].radii[k / 2][k % 2].env | box->radii[k / 2][k % 2].env;
            env |= dl->v[i].blur.env;
            break;
        }
        /* A path's geometry is placed by its viewport, whose box is `rect`. */
        case DISPLAY_MARK_PATH:
            for (k = 0; k < 4; k++) env |= dl->v[i].rect[k].env;
            env |= dl->v[i].blur.env;
            break;
        case DISPLAY_MARK_BORDER:
            for (k = 0; k < 4; k++) env |= dl->v[i].rect[k].env;
            for (k = 0; k < 4; k++) env |= dl->v[i].side[k].width.env;
            for (k = 0; k < 8; k++) env |= dl->v[i].radii[k / 2][k % 2].env;
            break;
        /* THE GLYPH KIND READS `glyph` AND NEVER `rect`, which is what makes the rectangle loop a member of
           this switch rather than a line above it. That kind carries no rectangle at all, so a union taken
           over `rect` for it would read four `DisplayPx` no builder wrote — and all THREE of the lengths it does
           carry move under a picked fact: the two coordinates are a sum of css-values-4 §6.1.1 advance
           measures over a line whose BREAKS are a function of CSS 2.1 §10.1's initial containing block, and
           the em is a computed `font-size` css-fonts-4 §2.5 lets a percentage make a function of the root
           element's. So a union that skipped them would report CSS_ENV_NONE for a page of text — the POSITIVE
           statement that this ink is the same ink under every arm, made about ink that re-wraps. */
        /* A group's opacity is a computed value, a function of the cascade alone. */
        case DISPLAY_MARK_GROUP_BEGIN:
            if (dl->v[i].matrix != 0) env |= dl->matrix[dl->v[i].matrix - 1].env;
            break;
        case DISPLAY_MARK_GROUP_END:
            break;
        case DISPLAY_MARK_GLYPH:
            env |= dl->v[i].glyph.origin_x.env;
            env |= dl->v[i].glyph.origin_y.env;
            env |= dl->v[i].glyph.em.env | dl->v[i].blur.env;
            break;
        }
    }
    return env;
}

#if APICLIENT_DEV
/* FNV-1a, 64 bits, over `n` bytes. */
static uint64_t dl_ink(uint64_t h, const void *p, size_t n)
{
    const uint8_t *b = p;

    for (size_t i = 0; i < n; i++) h = (h ^ b[i]) * 0x100000001b3ull;
    return h;
}

static uint64_t dl_ink_px(uint64_t h, const DisplayPx *v, size_t n)
{
    for (size_t i = 0; i < n; i++) h = dl_ink(h, &v[i].px, sizeof v[i].px);
    return h;
}

static uint64_t dl_ink_color(uint64_t h, const CssColor *c)
{
    h = dl_ink(h, &c->space, sizeof c->space);
    h = dl_ink(h, c->c, sizeof c->c);
    return dl_ink(h, &c->a, sizeof c->a);
}

uint64_t display_list_ink(const DisplayList *dl)
{
    uint64_t h = 0xcbf29ce484222325ull;

    for (size_t i = 0; i < dl->n; i++) {
        const DisplayMark *m = &dl->v[i];

        h = dl_ink(h, &m->kind, sizeof m->kind);
        h = dl_ink_px(h, m->rect, 4);
        h = dl_ink_px(h, &m->radii[0][0], 8);
        h = dl_ink_color(h, &m->color);
        h = dl_ink(h, &m->opacity, sizeof m->opacity);
        h = dl_ink(h, &m->surface, sizeof m->surface);
        h = dl_ink(h, &m->blend, sizeof m->blend);
        h = dl_ink(h, dl->effect + m->effect, m->effect_n * sizeof *dl->effect);
        h = dl_ink_px(h, &m->blur, 1);
        if (m->matrix != 0) h = dl_ink(h, dl->matrix[m->matrix - 1].m, sizeof dl->matrix[m->matrix - 1].m);
        if (m->clip.on) h = dl_ink_px(h, m->clip.rect, 4);
        if (m->kind == DISPLAY_MARK_BORDER)
            for (int k = 0; k < 4; k++) {
                h = dl_ink_px(h, &m->side[k].width, 1);
                h = dl_ink(h, &m->side[k].style, sizeof m->side[k].style);
                h = dl_ink_color(h, &m->side[k].color);
            }
        if (m->kind == DISPLAY_MARK_GLYPH) {
            h = dl_ink(h, &m->glyph.glyph, sizeof m->glyph.glyph);
            h = dl_ink_px(h, &m->glyph.origin_x, 1);
            h = dl_ink_px(h, &m->glyph.origin_y, 1);
            h = dl_ink_px(h, &m->glyph.em, 1);
        }
        if (m->kind == DISPLAY_MARK_IMAGE) {
            const DisplayBitmap *b = display_list_bitmap(dl, m->image.bitmap);

            h = dl_ink(h, b->rgba, b->n);
        }
        if (m->kind == DISPLAY_MARK_PATH) {
            const DisplayPath *p = display_list_path(dl, m->path);

            h = dl_ink(h, p->m, sizeof p->m);
            h = dl_ink(h, &p->ops, sizeof p->ops);
        }
    }
    return h;
}
#endif
