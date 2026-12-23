/* See pointer_cursor.h. The choice is Chrome 159.0.8154.112's, measured through the X server's cursor:
 *   - `auto` is `text` over a character that can be selected or is a link's, over all of what is edited, and while a drag
 *     selects; `vertical-text` where the lines are vertical; else `default`.
 *   - a corner a box is resized by (core/layout/box_resizer.h) has the cursor of the ways it goes, whatever `cursor` says.
 *   - an image that has not loaded, or is over 128 CSS pixels a side, is passed over for the next one of the list; so is one
 *     over 32 a side that would reach out of the viewport, which a page could draw over the browser's own surfaces with.
 *   - a hot spot outside the image is the image's nearest pixel, and one not given is its first pixel.
 * Named residual. Not covered: the pointer that rests while the page moves or restyles under it, a `::before` or `::after` with
 * a cursor of its own, an SVG image (passed over, as one that failed), and a `.cur` file's own hot spot. Next: the choice made
 * again at the rendering opportunity after a layout, with the boundary events core/input/mouse_event_manager.c owes there.
 * Absence shows as a cursor that changes only once the mouse moves. */
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_cursor.h"
#include "core/css/style_image.h"
#include "core/dom/document.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/editing/page_place.h"
#include "core/frame/viewport.h"
#include "core/html/global_attributes.h"
#include "core/html/hyperlink.h"
#include "core/image/bitmap_image.h"
#include "core/input/element_resize.h"
#include "core/input/scrollbar_press.h"
#include "core/input/pointer_cursor.h"
#include "core/layout/box_resizer.h"
#include "core/json_buf.h"
#include "solver/engine.h"
#include "solver/rest_unit.h"
#include "solver/world.h"
#include <lexbor/core/base.h>

/* The document's internal slot of the cursor the zone was told last. */
#define PC_TOLD "pointerCursor"

#define PC_LARGEST 128.0            /* of an image, in CSS pixels a side */
#define PC_LARGEST_ANYWHERE 32.0    /* of one that may reach out of the viewport */

void pointer_cursor_init(PointerCursorRun *r)
{
    *r = (PointerCursorRun){ .keyword = JS_UNDEFINED, .image = JS_UNDEFINED, .bitmap = JS_UNDEFINED };
}

static void pc_decoder_free(JSContext *ctx, void *p)
{
    (void)ctx;
    image_decoder_free(p);
}

void pointer_cursor_visit(JSContext *ctx, PointerCursorRun *r, JSStepVisit *v)
{
    v->tree(ctx, (void **)&r->job, NULL, 0, &layout_job_step_ops);
    v->val(ctx, &r->keyword);
    v->val(ctx, &r->image);
    v->val(ctx, &r->bitmap);
    v->cache(ctx, (void **)&r->decoder, pc_decoder_free);
}

static void pc_set_string(JSContext *ctx, JSValue *slot, const char *s)
{
    JS_FreeValue(ctx, *slot);
    *slot = JS_NewString(ctx, s);
    CHECK(!JS_IsException(*slot), "pointer cursor: OOM keeping a choice");
}

/* ---- the choice ------------------------------------------------------------------------------------------------ */

static bool pc_on_link(JSContext *ctx, lxb_dom_node_t *n)
{
    for (; n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT; n = flat_tree_parent(n)) {
        JSValue el = node_wrap(ctx, n);
        const bool link = hyperlink_has_activation(ctx, el);

        JS_FreeValue(ctx, el);
        if (link) return true;
    }
    return false;
}

/* Blink's SelectAutoCursor, its layout asked. */
static bool pc_auto_ask(JSContext *ctx, lxb_dom_element_t *hit, double x, double y, bool selecting, const char **out)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(hit);
    const lxb_dom_node_t *over = NULL;
    const char *beam;
    PagePlace at;

    beam = css_computed_keyword_is(hit, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB) ? "text" : "vertical-text";
    *out = beam;
    if (selecting || html_editing_host_of(n) != NULL) return true;
    if (!page_place_from_point_ask(hit, x, y, &at, &over)) return false;
    if (over == NULL || (!page_place_selectable(over) && !pc_on_link(ctx, n))) *out = "default";
    return true;
}

/* Whether the image of `r->image`, w by h CSS pixels, may be the cursor at client point (x, y), its hot spot put within it. */
static bool pc_fits(JSContext *ctx, PointerCursorRun *r, double w, double h, double x, double y)
{
    if (w < 1.0 || h < 1.0 || w > PC_LARGEST || h > PC_LARGEST) return false;
    r->x = r->x < 0 ? 0 : r->x >= w ? (int)ceil(w) - 1 : r->x;
    r->y = r->y < 0 ? 0 : r->y >= h ? (int)ceil(h) - 1 : r->y;
    if (w <= PC_LARGEST_ANYWHERE && h <= PC_LARGEST_ANYWHERE) return true;
    x -= r->x;
    y -= r->y;
    return x >= 0.0 && y >= 0.0 && x + w <= viewport_width(ctx) && y + h <= viewport_height(ctx);
}

static bool pc_choose_ask(JSContext *ctx, PointerCursorRun *r, JSValueConst target, double x, double y, bool selecting)
{
    lxb_dom_element_t *hit = lxb_dom_interface_element(node_of(target)), *resizer;
    const char *at, *keyword;
    CssCursorImage image;
    char *computed;
    bool done = true;

    if (!element_view_box_tests_ask(lxb_dom_interface_node(hit))) return false;
    if (!element_resize_at_ask(hit, x, y, &resizer)) return false;
    if (!scrollbar_press_at_ask(hit, x, y, &r->bar)) return false;
    if (resizer == NULL && r->bar != 0) {
        pc_set_string(ctx, &r->keyword, "default");
        return true;
    }
    if (resizer != NULL) {
        const BoxResizerAxes axes = box_resizer_axes(resizer);

        pc_set_string(ctx, &r->keyword, !axes.horizontal ? "ns-resize" : !axes.vertical ? "ew-resize"
                                        : box_resizer_on_left(resizer) ? "sw-resize" : "se-resize");
        return true;
    }
    computed = css_computed_value(hit, "cursor");
    CHECK(computed != NULL, "pointer cursor: OOM reading `cursor`");
    for (at = computed; css_cursor_next_image(&at, &image);) {
        char *url = JS_IsUndefined(r->image) ? style_image_url(ctx, image.item, &r->dppx) : NULL;
        JSValue bitmap = url != NULL ? style_image_bitmap(ctx, url) : JS_UNDEFINED;

        if (!JS_IsUndefined(bitmap)) {
            uint32_t w, h;

            bitmap_image_size(ctx, bitmap, &w, &h);
            r->x = image.x;
            r->y = image.y;
            if (pc_fits(ctx, r, w / r->dppx, h / r->dppx, x, y)) {
                pc_set_string(ctx, &r->image, url);
                JS_FreeValue(ctx, r->bitmap);
                r->bitmap = JS_DupValue(ctx, bitmap);
            }
            JS_FreeValue(ctx, bitmap);
        }
        free(url);
        free(image.item);
    }
    keyword = at;
    if (strcmp(at, "auto") == 0) done = pc_auto_ask(ctx, hit, x, y, selecting, &keyword);
    if (done) pc_set_string(ctx, &r->keyword, keyword);
    free(computed);
    return done;
}

/* ---- the notice ------------------------------------------------------------------------------------------------ */

/* The frame `rgba`, w by h, at tw by th pixels: each the mean of the source pixels it covers, or the nearest one's where it
   covers less than one, weighted by their opacity. Owned. */
static uint8_t *pc_scaled(const uint8_t *rgba, uint32_t w, uint32_t h, uint32_t tw, uint32_t th)
{
    uint8_t *out = lexbor_malloc((size_t)tw * th * 4);

    CHECK(out != NULL, "pointer cursor: OOM scaling an image");
    for (uint32_t y = 0; y < th; y++) {
        const uint32_t y0 = (uint32_t)((uint64_t)y * h / th), y1 = (uint32_t)((uint64_t)(y + 1) * h / th);

        for (uint32_t x = 0; x < tw; x++) {
            const uint32_t x0 = (uint32_t)((uint64_t)x * w / tw), x1 = (uint32_t)((uint64_t)(x + 1) * w / tw);
            uint64_t sum[4] = { 0 }, n = 0;

            for (uint32_t sy = y0; sy < (y1 > y0 ? y1 : y0 + 1); sy++)
                for (uint32_t sx = x0; sx < (x1 > x0 ? x1 : x0 + 1); sx++, n++) {
                    const uint8_t *p = rgba + ((size_t)sy * w + sx) * 4;

                    for (int c = 0; c < 3; c++) sum[c] += (uint64_t)p[c] * p[3];
                    sum[3] += p[3];
                }
            for (int c = 0; c < 3; c++) out[((size_t)y * tw + x) * 4 + c] = (uint8_t)(sum[3] ? sum[c] / sum[3] : 0);
            out[((size_t)y * tw + x) * 4 + 3] = (uint8_t)(sum[3] / n);
        }
    }
    return out;
}

/* The member `"image":{…}` of the decoded `r->bitmap`; false where its decode gave no frame. */
static bool pc_write_image(JSContext *ctx, const PointerCursorRun *r, JsonBuf *b)
{
    const double ratio = viewport_device_pixel_ratio(ctx), scale = ratio / r->dppx;
    const uint8_t *rgba = NULL;
    uint8_t *drawn;
    uint32_t w = 0, h = 0, tw, th;
    size_t n;
    char *text;

    if (!bitmap_image_frame(ctx, r->bitmap, &rgba, &w, &h) || rgba == NULL) return false;
    tw = (uint32_t)fmax(1.0, round(w * scale));
    th = (uint32_t)fmax(1.0, round(h * scale));
    drawn = pc_scaled(rgba, w, h, tw, th);
    n = (size_t)tw * th * 4;
    text = lexbor_malloc(JS_Base64EncodedSize(n) + 1);
    CHECK(text != NULL, "pointer cursor: OOM writing an image");
    text[JS_Base64Encode(text, JS_Base64EncodedSize(n) + 1, drawn, n)] = '\0';
    json_buf_printf(b, "{\"width\":%u,\"height\":%u,\"x\":%u,\"y\":%u,", (unsigned)tw, (unsigned)th,
                    (unsigned)fmin(tw - 1, floor(r->x * ratio)), (unsigned)fmin(th - 1, floor(r->y * ratio)));
    json_buf_key(b, "rgba");
    json_buf_str(b, text);
    json_buf_raw(b, "}");
    free(text);
    free(drawn);
    return true;
}

/* Tells the zone of the choice where it is not the one it was told last. */
static void pc_tell(JSContext *ctx, const PointerCursorRun *r)
{
    lxb_dom_node_t *document = lxb_dom_interface_node(document_associated(ctx));
    const char *keyword = JS_ToCString(ctx, r->keyword), *image = JS_ToCString(ctx, r->image);
    JsonBuf b = { 0 }, key = { 0 };
    char *record, *op, *name;
    JSValue told, now;
    const char *fields[1];
    bool same;

    CHECK(keyword != NULL && image != NULL, "pointer cursor: OOM reading a choice");
    json_buf_printf(&key, "%s %s %d %d %.17g", keyword, image, r->x, r->y, viewport_device_pixel_ratio(ctx));
    name = json_buf_take(&key);
    told = node_internal_slot(document, PC_TOLD);
    now = JS_NewString(ctx, name);
    CHECK(!JS_IsException(now), "pointer cursor: OOM keeping what the zone was told");
    same = JS_IsString(told) && JS_IsStrictEqual(ctx, told, now);
    JS_FreeValue(ctx, told);
    if (!same) {
        node_internal_slot_set(ctx, document, PC_TOLD, now);
        json_buf_raw(&b, "{");
        json_buf_key(&b, "document");
        json_buf_str(&b, world_doc_seed_path(document_doc(ctx)));
        json_buf_raw(&b, ",");
        json_buf_key(&b, "cursor");
        json_buf_str(&b, keyword);
        json_buf_raw(&b, ",");
        json_buf_key(&b, "image");
        if (JS_IsUndefined(r->bitmap) || !pc_write_image(ctx, r, &b)) json_buf_raw(&b, "null");
        json_buf_raw(&b, "}");
        fields[0] = record = json_buf_take(&b);
        op = engine_notice_build("cursor", fields, 1);
        engine_host_notify(ctx, op);
        free(op);
        free(record);
    }
    JS_FreeValue(ctx, now);
    free(name);
    JS_FreeCString(ctx, keyword);
    JS_FreeCString(ctx, image);
}

int pointer_cursor_run(JSContext *ctx, JSStepHdr *hdr, PointerCursorRun *r, JSValueConst target, double x, double y,
                       bool selecting)
{
    LayoutJobDrive d;
    bool done;
    int rc;

    if (engine_session_forks() || !engine_presented() || !document_fully_active(ctx) || !JS_IsObject(target) ||
        !node_is_connected(node_of(target)))
        return 0;
    if (JS_IsUndefined(r->keyword)) {
        if (r->job == NULL) r->job = layout_job_take();
        if ((rc = layout_job_fork(ctx, hdr, r->job))) return rc;
        /* What a declined activation chose is chosen again. */
        JS_FreeValue(ctx, r->image);
        JS_FreeValue(ctx, r->bitmap);
        r->image = r->bitmap = JS_UNDEFINED;
        rest_unit_begin(REST_UNIT_LAYOUT_WORK);
        layout_job_enter(r->job);
        done = layout_job_drive_begin_resting(&d) && pc_choose_ask(ctx, r, target, x, y, selecting);
        layout_job_drive_end(&d);
        layout_job_leave(r->job);
        rest_unit_end();
        if (layout_job_declined(r->job)) {
            JS_FreeValue(ctx, r->keyword);
            r->keyword = JS_UNDEFINED;
            rc = layout_job_fork(ctx, hdr, r->job);
            return rc ? rc : JS_STEP_YIELD;
        }
        if (!done) {
            layout_job_rested(r->job);
            return JS_STEP_YIELD;
        }
        layout_job_release(r->job);
        r->job = NULL;
    }
    if (!JS_IsUndefined(r->bitmap) && !bitmap_image_decode_step(ctx, r->bitmap, &r->decoder)) return JS_STEP_YIELD;
    pc_tell(ctx, r);
    scrollbar_press_over(ctx, target, r->bar);
    JS_FreeValue(ctx, r->keyword);
    JS_FreeValue(ctx, r->image);
    JS_FreeValue(ctx, r->bitmap);
    pointer_cursor_init(r);
    return 0;
}
