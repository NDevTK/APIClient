/* THE PAINTER — CSS 2.1 §E.2 "Painting order"'s offers turned into core/paint/display_list.h's marks. See
   box_paint.h for the seam, for why the offer count is an answer rather than an instrument, and for the two
   residuals that name the steps this file counts and does not paint. */
#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>   /* lxb_html_tree_node_is — the ELEMENT TYPE test CSS 2.1 §14.2 is stated over */

#include "check.h"
#include "core/html/focus.h"
#include "core/html/global_attributes.h"
#include "core/dom/node.h"
#include "core/dom/selection.h"
#include "core/editing/page_place.h"
#include "core/dom/flat_tree.h"
#include "core/css/css_computed_style.h"
#include "core/css/css_color.h"
#include "core/css/css_color_scheme.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_image.h"
#include "core/css/css_length.h"
#include "core/css/css_shadow.h"
#include "core/css/css_transform_matrix.h"
#include "core/css/style_image.h"
#include "core/css/font_metrics.h"   /* a face's underline position, from its 'post' table */
#include "core/fonts/font_data.h"
#include "core/fonts/installed_font.h"
#include "core/fonts/open_type_metrics.h"
#include "core/dom/document.h"       /* document_active_realm_of — CSS 2.1 §10.1's initial containing block is
                                        the ELEMENT's document's, never the running realm's */
#include "core/dom/element.h"        /* element_wrap: a canvas's bitmap is reached through its wrapper */
#include "core/dom/element_scroll_position.h"
#include "core/dom/element_view.h"
#include "core/canvas/canvas_flush.h"
#include "core/frame/viewport.h"
#include "core/frame/window_proxy.h"
#include "core/html/html_canvas_element.h" /* canvas_bitmap_get — HTML §15.4.1's "the contents of such
                                              elements are the element's bitmap, if any" */
#include "core/graphics/composite_operator.h"
#include "core/html/html_form.h"
#include "core/html/input_checkedness.h"
#include "core/html/html_iframe.h"    /* iframe_navigable — HTML §4.8.5's content navigable */
#include "core/html/html_image.h"    /* html_image_bitmap — CSS 2.1 §E.2's "the replaced content", for
                                        an `img` */
#include "core/html/image_input_type.h"   /* image_input_bitmap — an Image Button's image */
#include "core/image/bitmap_image.h"      /* an image's decoded frame, and the decode a paint steps */
#include "core/image/image_host.h"
#include "core/image/image_resource.h"
#include "core/svg/svg_image.h"
#include "core/layout/box_resizer.h"
#include "core/layout/box_baseline.h"
#include "core/dom/pseudo_element.h"
#include "core/graphics/raster_path.h"
#include "core/graphics/rasterizer.h"
#include "core/layout/list_marker.h"
#include "core/layout/block_flow.h"  /* CSS 2.2 §9.2.1.1's TWO shapes of one inline formatting context */
#include "core/layout/box_subject.h"
#include "core/layout/box_tree.h"   /* css-display-3 §2.5's spliced child sequence — the range this walk steps */
#include "core/layout/containment.h"
#include "core/layout/flex_item.h"
#include "core/layout/flex_line.h"
#include "core/layout/flex_position.h"
#include "core/layout/control_text.h"
#include "core/layout/input_part_size.h"
#include "core/layout/layout_text_control.h"
#include "core/layout/layout_theme.h"
#include "core/layout/flow_position.h"
#include "core/layout/sticky_position.h"
#include "core/layout/grid_anonymous_item.h"
#include "core/layout/grid_placement.h"
#include "core/layout/object_fit.h"
#include "core/layout/line_box.h"    /* line_box_text — CSS 2.1 §E.2 step 7.2.1's "the text", placed */
#include "core/layout/scroll_container.h"
#include "core/layout/table_box.h"
#include "core/paint/table_border_paint.h"
#include "core/layout/table_height.h"
#include "core/layout/table_column_box.h"
#include "core/layout/table_border_collapse.h"
#include "core/layout/table_grid.h"
#include "core/layout/table_width.h"
#include "core/layout/phrasing_break.h"
#include "core/layout/replaced_element.h" /* the `replaced` bit that separates item 4's THIRD arm from
                                            its second — an inline-block is atomic and is not replaced */
#include "core/layout/used_value.h"   /* used_value_border_widths_px — CSS 2.1 §8.5's four USED widths, which
                                         the cascade does not hold for a table box under either border model */
#include "core/paint/box_paint.h"
#include "core/graphics/composite_operator.h"
#include "core/graphics/filter_effect.h"
#include "core/paint/text_decoration.h"
#include "core/paint/clip_chain.h"
#include "core/paint/clip_path.h"
#include "core/paint/paint_layer_scrollable_area.h"
#include "core/paint/paint_property_tree_builder.h"
#include "core/paint/display_list.h"
#include "core/paint/svg_paint.h"
#include "core/paint/paint_order.h"
#include "core/paint/scrollable_area_painter.h"
#include "core/paint/native_theme.h"
#include "core/layout/layout_job.h"   /* the resting drive the next offer's asks are made under */
#include "core/timing/thread_work.h"
#include "solver/reclaim.h"
#include "solver/metrics.h"
#include "solver/rest_unit.h"
#include <lexbor/core/base.h>   /* lexbor_calloc: the allocator the engine gives its refusal edge */
#include "quickjs.h"

/* The offer's element's client rectangles are asked by box_paint_ready before its step reads them. */
#define BP_ASKER "core/paint/box_paint.c's box_paint_ready"

/* A mark laid before its pixels exist: the bitmap slot it names, filled once the element's image decodes or its canvas is
   painted (box_paint_ready), as Blink's paint records an image that raster decodes. */
typedef struct {
    uint32_t           bitmap;
    lxb_dom_element_t *el;
    bool               canvas;
    char              *url;      /* an image `el`'s style names (core/css/style_image.h), owned; NULL for the element's own */
} BpPendingImage;

/* A style image this walk has laid a mark of: every further mark names the same bitmap. `url` is owned. */
typedef struct { char *url; uint32_t bitmap; } BpStyleImage;

typedef struct {
    JSContext      *ctx;
    DisplayList    *out;
    PaintPropertyTreeBuilder *tree;   /* owned: the places and the clips of `out` */
    BoxPaintCensus *census;
    BpPendingImage *pending;    /* owned, `npending` of `pending_cap`, in the order the marks were laid */
    size_t          npending, pending_cap;
    BpStyleImage   *style;      /* owned, `nstyle` of `style_cap` */
    size_t          nstyle, style_cap;
    /* WHY THE OFFER BEING SERVED RIGHT NOW LAID NOTHING — a bitmask over core/paint/box_paint.h's
       `BoxPaintDecline`, cleared by `bp_visit` at each offer and read by `bp_offer_done` at that same offer's
       tail. IT IS A MASK AND NOT A SINGLE VALUE because one offer is one of CSS 2.1 §E.2 "Painting order"'s
       STEPS and a step's sub-list holds several items: its step 2 block arm is a background AND a border, so
       a box that declares neither meets two reasons and a field holding one of them would report whichever
       producer happened to run last. The header states the same thing from the consumer's side. */
    unsigned        why;
    bool  selected;   /* the text is laid as Chrome lays a selected one, in white */
    lxb_dom_element_t *only;    /* the inline box step 6 is laying (paint_order_is_inline_context), or NULL at step 7 */
    bool  has_selection;        /* the document's own text is selected, as `selection` */
    SelectionPoints selection;
    bool  has_caret;            /* a caret the person edits at stands at the start of `selection` */
} BpState;

/* How far inline box `box` stands from its place on the lines of `style`: the relative translations and the sticky shifts of it
   and of the inline boxes around it. */
static void bp_inline_shift(lxb_dom_element_t *box, lxb_dom_element_t *style, CssPx out[2])
{
    CssPx in[2], at[2];
    lxb_dom_element_t *between = box;

    flow_inline_shift(box, style, out);
    /* `style`'s own shift is the content's origin's; only a sticky inline box between the two adds to it. */
    while (between != NULL && between != style && !sticky_position_is(between)) between = css_parent_element(between);
    if (between == NULL || between == style) return;
    sticky_position_shift(box, in);
    sticky_position_shift(style, at);
    for (int a = 0; a < 2; a++) out[a] = css_px_add(out[a], css_px_sub(in[a], at[a]));
}

/* The plane marks are being laid on, NULL for the client coordinates. */
static const ElementViewFrame *bp_frame(const BpState *st) { return paint_property_tree_frame(st->tree); }

/* States to the list the plane marks are being laid on. */
static void bp_plane_stand(BpState *st)
{
    const ElementViewFrame *f = bp_frame(st);

    display_list_set_plane(st->out, f != NULL ? f->corner : NULL, viewport_device_pixel_ratio(st->ctx));
}

/* ONE REASON THIS OFFER LAID NOTHING, RECORDED WHERE THE DECISION IS MADE. Every caller is a producer that
   has just decided NOT to append, and each states its own reason in the one place holding the operand it
   decided on — a census taken at the END of the walk could see only that nothing was appended, which is the
   number this whole mechanism exists to break apart.
   RECORDING THE SAME REASON TWICE IN ONE OFFER COUNTS ONCE, which is what a bitmask buys and is the answer a
   reader wants: `bp_line_boxes` runs CSS 2.1 §E.2's step 7.2.1 once per anonymous block box of a mixed
   container, so a container with four runs of text and no ink in any of them met ONE reason and not four.
   The denominator these are read against is the OFFER count, so a reason able to exceed it would be a
   numerator over the wrong population. */
static void bp_decline(BpState *st, BoxPaintDecline why)
{
    DCHECK(st != NULL, "a CSS 2.1 §E.2 \"Painting order\" producer stated why it laid no mark with no painter "
                       "state to record it against");
    DCHECKF((unsigned)why < (unsigned)BOX_PAINT_DECLINES,
            "a CSS 2.1 §E.2 \"Painting order\" producer stated reason %u, which is outside "
            "core/paint/box_paint.h's `BoxPaintDecline`. That enum is a CLOSED list this engine writes and "
            "every caller names a member of it by name, so a value here is this engine's own memory rather "
            "than a reason somebody added", (unsigned)why);
    st->why |= 1u << (unsigned)why;
}

/* The reason that makes an offer BOX_PAINT_UNBUILT rather than BOX_PAINT_SILENT: a replaced element whose content this agent
   cannot composite. Every other one is a fact about the document. */
#define BP_WHY_UNBUILT (1u << (unsigned)BOX_PAINT_DECLINE_UNBUILT_REPLACED)

/* css-display-4 §6 "Invisibility: the visibility property": the boxes of an element whose used `visibility` is not `visible`
   are laid out and lay no ink of their own, while a visible descendant's inside them do. True with the decline stated. The
   canvas takes a hidden root's or body's background all the same, as Chrome 159.0.8154.112's does. */
static bool bp_hidden(BpState *st, lxb_dom_element_t *el)
{
    if (css_computed_keyword_is(el, "visibility", CSS_KEYWORD_VISIBLE)) return false;
    bp_decline(st, BOX_PAINT_DECLINE_HIDDEN);
    return true;
}

/* "The root element", asked of the document: DOM §4.2.1 "Document tree"'s document element, "the element whose
   parent is that document, if it exists; otherwise null", which core/dom/document.h computes from the tree. */
static bool bp_is_root_element(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    DCHECK(n->owner_document != NULL, "a box was painted out of a node with no owner document — every node a "
                                      "tree walk reaches was minted by a Document and carries it");
    return document_document_element_of(lxb_dom_interface_node(n->owner_document)) == n;
}

/* CSS 2.1 §14.2 "The background"'s FIRST `body` ELEMENT CHILD of a root, which is the element CSS 2.1 §14.2
   names: "that element's first" HTML or XHTML `body` element child. A second `body` under one root is
   therefore not the element the rule reaches. The walk is over ELEMENT children because CSS 2.1 §14.2's own
   words are element child; a text node between the root and its body is not one. NULL when the root has no
   such child. */
static lxb_dom_element_t *bp_first_body_child(lxb_dom_element_t *root)
{
    lxb_dom_node_t *child;

    for (child = lxb_dom_interface_node(root)->first_child; child != NULL; child = child->next)
        if (child->type == LXB_DOM_NODE_TYPE_ELEMENT && lxb_html_tree_node_is(child, LXB_TAG_BODY))
            return lxb_dom_interface_element(child);
    return NULL;
}

/* CSS 2.1 §14.2's CANVAS PROPAGATION AS ONE FACT — WHICH ELEMENT'S BACKGROUND PROPERTIES PAINT THE CANVAS.
 * Two of CSS 2.1 §E.2 "Painting order"'s steps turn on this and they ask OPPOSITE questions: step 1 asks
 * WHOSE colour goes on the canvas, and steps 2 and 4 ask whether THIS box's background has been moved off it.
 * They are ONE FACT and two questions asked of it, so the fact is derived here once and each question is a
 * predicate over the answer. A second derivation would be a second answer free to disagree with the first,
 * and two answers disagreeing is a page whose background is painted twice or painted nowhere.
 *
 * CSS 2.1 §14.2's SENTENCE AND ITS TWO CONJUNCTS. The rule is that the root element's background becomes the
 * canvas's and "covers the entire canvas", and that "The root element does not paint this background again".
 * The condition that moves it names a root that is an HTML or XHTML `html` element "that has computed values
 * of 'transparent' for 'background-color' and 'none' for 'background-image'", and its consequence is that
 * user agents "must instead use the computed value of the background properties from that element's first"
 * HTML or XHTML `body` element child when painting backgrounds for the canvas, "and must not paint a
 * background for that child element".
 *
 * THE SECOND CONJUNCT IS READ THROUGH CSSOM §9 "Resolved Values" RATHER THAN THROUGH THE COMPUTED-VALUE
 * ENTRY. `css_computed_value` does not model `background-image` and crashes when asked for it;
 * `css_resolved_value` answers, and what it answers IS the computed value, because CSSOM §9's own last row is
 * "Any other property: the resolved value is the computed value" and `background-image` is in none of
 * CSSOM §9's special lists. So the conjunct is asked of the entry that has it.
 *
 * WHAT THE ANSWER RESTS ON IS ONE LAYER DOWN AND IS NOT THIS COMPONENT'S TO ASSERT. `background-image` is in
 * no property registry lexbor carries; what makes the cascade answer at all is that css-backgrounds-3 §2.3's
 * `Initial:` line is reachable through core/css/css_background_shorthand.c, so CSS Cascade §7.1's last
 * defaulting layer has something to fall to. Whether a DECLARED `url()` survives that route to be seen here
 * is a question about the CASCADE, and a painter that held its own crash for it would be asserting on a
 * neighbouring component's answer rather than on anything it computed — which is the assert CLAUDE.md forbids
 * standing on a page's own bytes, one layer removed. This file asks the question and takes the answer.
 *
 * ANSWERS THE ROOT wherever CSS 2.1 §14.2's condition does not hold, and also where it holds and the root has
 * no `body` element child at all — CSS 2.1 §14.2 names "that element's first" such child, so with none there
 * is nothing for the rule to use. NEVER NULL. */
static lxb_dom_element_t *bp_canvas_background_element(JSContext *ctx, lxb_dom_element_t *root)
{
    lxb_dom_element_t *body;
    CssColor root_bg;
    JSValue image;
    const char *image_text;
    bool is_none;

    DCHECK(root != NULL, "CSS 2.1 §14.2's canvas background was derived for a document with no root "
                         "element. CSS 2.1 §E.2's step 1 is offered only FOR a root element, and CSS 2.1 "
                         "§E.2's steps 2 and 4 reach this through a box whose own document answered one");
    if (!lxb_html_tree_node_is(lxb_dom_interface_node(root), LXB_TAG_HTML)) return root;
    /* css-contain-2 §2: containment active on `html` or `body` disables propagation from the body "to the
       initial containing block, the viewport, or the canvas background". */
    if (containment_disables_body_propagation(
            lxb_dom_interface_node(lxb_dom_interface_node(root)->owner_document)))
        return root;
    /* THE FIRST CONJUNCT. A false answer from the derivation is not a third state here: its own crash has
       already named the absence in a dev build, and a root whose used colour this engine cannot derive is one
       whose background it cannot paint either — so the rule that moves the background onto the canvas may as
       well have applied. This is the arm this file already took before CSS 2.1 §E.2's step 1 laid any ink, kept
       deliberately rather than re-decided: it is reachable only in a release build, no gate here can exercise
       it, and what it now does with the `body`'s colour is strictly more than the nothing it used to do. */
    if (!css_used_color(root, "background-color", &root_bg)) {
        body = bp_first_body_child(root);
        return body != NULL ? body : root;
    }
    /* CSS Color 4 §6.3 "The transparent keyword" — "transparent specifies a transparent black" — so §14.2's
       first conjunct is an alpha of exactly zero, and the comparison is exact rather than approximate because
       the zero is the PARSE's and not arithmetic's: nothing between the declaration and here multiplies it. */
    if (root_bg.a != 0.0) return root;
    /* THE SECOND CONJUNCT, and the string is released on every arm including the one that cannot read it. */
    image = css_resolved_value(ctx, root, "background-image");
    DCHECK(JS_IsString(image),
           "CSSOM §9's resolved value of `background-image` is not a string. §9's last row makes it the "
           "COMPUTED value, and every arm of this engine's computed-value road answers text — an exception "
           "here is this engine's own allocation failing rather than anything the document declared");
    image_text = JS_ToCString(ctx, image);
    is_none = image_text != NULL && strcmp(image_text, "none") == 0;
    if (image_text != NULL) JS_FreeCString(ctx, image_text);
    JS_FreeValue(ctx, image);
    if (!is_none) return root;
    body = bp_first_body_child(root);
    return body != NULL ? body : root;
}

/* CSS 2.1 §14.2's RULE READ FROM THE BOX'S SIDE — HAS THIS ELEMENT'S BACKGROUND BEEN MOVED OFF IT? It has
   exactly when CSS 2.1 §14.2's consequence names this element: the canvas takes its background properties,
   and it is not the root, whose own clause is a different sentence and is performed by the step 2 arm below.
   THE `body` TEST IN FRONT IS A PRECONDITION AND NOT A SECOND ANSWER. `bp_canvas_background_element` answers
   either the root or a `body` element and the root is excluded on the line under it, so an element that is
   not a `body` is one that derivation cannot name — the test decides nothing, and what it buys is keeping a
   resolved-value query on the root off the path of every ordinary box the walk offers. THE CALLER HAS ALREADY
   ESTABLISHED THAT THIS ELEMENT HAS INK TO LAY — a background colour whose alpha is not zero — because for a
   transparent box CSS 2.1 §14.2's whole question is moot: it paints nothing under either answer. */
static bool bp_background_propagates_to_canvas(JSContext *ctx, lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    lxb_dom_element_t *root;

    if (!lxb_html_tree_node_is(n, LXB_TAG_BODY)) return false;
    /* THE ROOT IS THE DOCUMENT'S OWN ANSWER, for `bp_is_root_element`'s reason above. */
    root = n->owner_document != NULL ?
        lxb_dom_interface_element(document_document_element_of(lxb_dom_interface_node(n->owner_document))) :
        NULL;
    if (root == NULL || root == el) return false;
    return bp_canvas_background_element(ctx, root) == el;
}

/* CSS 2.1 §2.3.1 "The canvas"'s RENDERED REGION FOR THIS DOCUMENT, in the CLIENT coordinates every rectangle
 * in a display list is stated in. core/paint/display_list.h holds the argument for why a canvas mark carries
 * this rectangle at all rather than leaving it to whoever rasterizes.
 *
 * THE FOUR NUMBERS ARE core/frame/viewport.h's AND THIS FILE ASSEMBLES NONE OF THEM, which is what this
 * function is for: every operand of CSS 2.1 §2.3.1's region — CSS 2.1 §10.1's initial containing block and
 * the origin it is anchored at — belongs to the component that owns the viewport, and a second assembly of
 * them here would be a second answer free to disagree with what `innerWidth` reports about the same
 * viewport. What is left is the one part that is a PAINTER's question and not a frame's: WHICH REALM to ask.
 * That is also why a rasterizing caller holding a `JSContext` asks `viewport_canvas_region` directly rather
 * than reaching through an element for it.
 *
 * THE REALM IS THE DOCUMENT'S AND NOT THE WALK'S. core/frame/viewport.h states why they differ — a child
 * navigable's viewport is 300 CSS pixels wide where the top-level traversable's is 1280 — so the ICB is asked
 * per the document the element is in, which is the road core/layout/used_value.c already takes for the same
 * fact.
 *
 * ANSWERS FALSE where that document is presented by no navigable. CSS 2.1 §10.1's ICB "has the dimensions of
 * the VIEWPORT", and a DOMParser document, an XHR `responseXML` or the document of a destroyed navigable has
 * none — so no region was ever established, and there is no rectangle to fill rather than a rectangle this
 * file could pick. That is core/paint/box_paint.h's own contract for an operand this painter cannot compute,
 * and it is not a second copy of core/layout/used_value.c's crash for the same absence: reaching that crash
 * requires a BOX, and CSS 2.1 §E.2's step 1 is offered before any box is. */
static bool bp_canvas_region(lxb_dom_element_t *root, CssPx out[4])
{
    lxb_dom_node_t *n = lxb_dom_interface_node(root);
    JSContext *dctx;

    DCHECK(n->owner_document != NULL, "CSS 2.1 §2.3.1's rendered region was asked for a root element whose "
                                      "node has no owner document — every node this engine mints belongs to "
                                      "the document that created it");
    dctx = document_active_realm_of(lxb_dom_interface_node(n->owner_document));
    if (dctx == NULL) return false;
    return viewport_canvas_region(dctx, out);
}

/* CSS 2.1 §E.2's STEP 1, FIRST ITEM — "background color of element over the entire canvas", where WHICH
   element is CSS 2.1 §14.2's answer above and WHAT AREA is CSS 2.1 §2.3.1's. `root` is the element
   CSS 2.1 §E.2's step 1 was offered for, which core/paint/paint_order.c offers only when it is the
   document's root.
   AN ALPHA OF ZERO IS NO INK AND NOT A SMALL AMOUNT OF IT, exactly as it is for a box: a canvas whose colour
   is `transparent` is CSS 2.1 §E.2's own "The canvas is transparent if contained within another", and a fill
   that changes no pixel is a mark nothing downstream could distinguish from its absence. */
/* The longhands a layer is read from: css-backgrounds-3's, or css-masking-1's over the same grammar and geometry. */
typedef struct { const char *image, *position, *size, *repeat, *origin, *clip, *attachment; } BpLayerProperties;
static const BpLayerProperties BP_BACKGROUND = { "background-image", "background-position", "background-size",
                                                 "background-repeat", "background-origin", "background-clip",
                                                 "background-attachment" };
static const BpLayerProperties BP_MASK = { "mask-image", "mask-position", "mask-size", "mask-repeat", "mask-origin",
                                           "mask-clip", NULL };
static bool bp_background_images(BpState *st, lxb_dom_element_t *src, lxb_dom_element_t *box, const CssPx rect[4],
                                 const CssPx *canvas);

static bool bp_canvas_background(BpState *st, lxb_dom_element_t *root)
{
    DisplayMark mark;
    CssColor color;
    CssPx region[4];

    lxb_dom_element_t *src = bp_canvas_background_element(st->ctx, root);
    CssPx box[4];
    char *images;
    bool no_images;

    memset(&mark, 0, sizeof mark);   /* a published frame writes its marks by value, padding included */
    if (!css_used_color(src, "background-color", &color)) return false;
    /* A canvas with no colour and no image layer paints nothing, so it asks for no region: a document no
       navigable presents has none, and its walk goes on to the root's own steps. */
    images = css_computed_value(src, "background-image");
    DCHECK(images != NULL, "the computed `background-image` came back as no value; its row has an initial value");
    no_images = images != NULL && strcmp(images, "none") == 0;
    free(images);
    if (color.a == 0.0 && no_images) {
        bp_decline(st, BOX_PAINT_DECLINE_TRANSPARENT);
        return true;
    }
    if (!bp_canvas_region(root, region)) return false;
    if (color.a == 0.0) {
        bp_decline(st, BOX_PAINT_DECLINE_TRANSPARENT);
    } else {
        for (int i = 0; i < 4; i++) mark.rect[i] = display_px(region[i]);
        mark.kind = DISPLAY_MARK_FILL_CANVAS;
        mark.color = color;
        display_list_append(st->out, &mark);
    }
    /* css-backgrounds-3 §2.11.2: the canvas's image layers are positioned as for the root element. */
    element_view_bounding_box_served_px(bp_frame(st), root, box, "core/paint/box_paint.c's box_paint_ready");
    /* Named residual. Not covered: a canvas with an image, whose tiles are cut to the region here. Next diff builds: the
       canvas's tiles laid over an unbounded area, as its colour is, and cut by the rasterizer. Absence shows as: a page
       with a background image on its root painting all its boxes at each scroll of the window. */
    if (!no_images) display_list_bind_scroll(st->out, paint_property_tree_page(st->tree));
    return bp_background_images(st, src, root, box, region);
}

/* css-backgrounds-3 §4's used outer radii of the box whose border box is `rect`, onto a FILL_RECT or BORDER mark. */
static void bp_radii(lxb_dom_element_t *el, const CssPx rect[4], DisplayMark *mark)
{
    CssPx radii[4][2];

    used_value_border_radii_px(el, rect[2], rect[3], radii);
    for (int c = 0; c < 4; c++) {
        mark->radii[c][0] = display_px(radii[c][0]);
        mark->radii[c][1] = display_px(radii[c][1]);
    }
}

/* CSS 2.1 §E.2's FIRST MARK for a block-level box — its step 2 block arm opens "background color of element
   unless it is the root element" and its step 4 block arm opens "background color of element", which are the
   same mark under two steps and are therefore one function.
   THE RECTANGLE IS THE BORDER BOX, which is CSS 2.1 §14.2's own sentence: "in terms of the box model,
   background refers to the background of the content, padding and border areas", followed by "margins are
   always transparent". core/dom/element_view.h's `element_view_bounding_box_px` answers exactly that area in
   CSSOM VIEW §6 "Extensions to the Element Interface"'s client coordinates, which is why the mark takes it
   whole rather than assembling four edges here: a second derivation of one rectangle is a second answer free
   to disagree with what `getBoundingClientRect` reports about the same box. */
/* The `n`th of `list`'s top-level comma-separated items (parentheses and quotes nest), cycled when `n` passes the
   last, trimmed into `out` (`cap` bytes); answers the item count. */
static size_t bp_list_item(const char *list, size_t n, char *out, size_t cap)
{
    size_t count = 0, depth = 0, i, start = 0, end = 0, want, items = 1;
    char quote = 0;

    for (i = 0; list[i]; i++) {
        if (quote) { if (list[i] == quote) quote = 0; continue; }
        if (list[i] == '"' || list[i] == '\'') quote = list[i];
        else if (list[i] == '(') depth++;
        else if (list[i] == ')' && depth > 0) depth--;
        else if (list[i] == ',' && depth == 0) items++;
    }
    want = n % items;
    for (i = 0, depth = 0, quote = 0;; i++) {
        if (quote) { if (list[i] == quote) quote = 0; continue; }
        if (list[i] == '"' || list[i] == '\'') quote = list[i];
        else if (list[i] == '(') depth++;
        else if (list[i] == ')' && depth > 0) depth--;
        else if (list[i] == '\0' || (list[i] == ',' && depth == 0)) {
            if (count++ == want) { end = i; break; }
            start = i + 1;
        }
    }
    while (list[start] == ' ') start++;
    while (end > start && list[end - 1] == ' ') end--;
    snprintf(out, cap, "%.*s", (int)(end - start), list + start);
    return items;
}

/* css-backgrounds-3 §2.7 "Painting Area: the background-clip property": "The background color is clipped
   according to the background-clip value associated with the bottom-most background image layer", and §2.2's
   layer count is background-image's, the other lists' values cycling or truncated to it (Chrome 155 clips the
   colour of a box with no image to the first of `border-box, padding-box`: paint2-chrome/bgclip.html #i). The
   answer is how far inside the border box the colour starts: 0 the border box, 1 the padding box, 2 the content
   box. */
static int bp_background_clip(lxb_dom_element_t *el)
{
    char *images = css_computed_value(el, "background-image"), *clips = css_computed_value(el, "background-clip");
    char probe[2], clip[32];
    size_t layers;
    int area = 0;

    DCHECK(images != NULL && clips != NULL, "a background list came back as no value; §2.10's rows derive one");
    layers = bp_list_item(images, 0, probe, sizeof probe);
    bp_list_item(clips, layers - 1, clip, sizeof clip);
    if (strcmp(clip, "padding-box") == 0) area = 1;
    else if (strcmp(clip, "content-box") == 0) area = 2;
    else if (strcmp(clip, "border-box") != 0)
        DFAILF("`background-clip: %s`: css-backgrounds-4's `text` and `border-area` are not painted. BUILD the "
               "glyph clip (text) and the border clip (border-area)", clip);
    free(images);
    free(clips);
    return area;
}

/* Moves a mark laid at the border box `rect`, with its outer radii, in to background-clip area `area` (0 the
   border box, 1 the padding box, 2 the content box): css-backgrounds-3 §4.3 "Corner Clipping"'s inner curves,
   each radius less its side's inset, never below zero. */
static void bp_clip_to_area(lxb_dom_element_t *el, const CssPx rect[4], int area, DisplayMark *mark)
{
    static const char *const PAD[4] = { "padding-top", "padding-right", "padding-bottom", "padding-left" };
    CssPx in[4];

    if (area == 0) return;
    used_value_border_widths_px(el, in);
    if (area == 2)
        for (int k = 0; k < 4; k++) in[k] = css_px_add(in[k], used_value_px(el, PAD[k]));
    mark->rect[0] = display_px(css_px_add(rect[0], in[3]));
    mark->rect[1] = display_px(css_px_add(rect[1], in[0]));
    mark->rect[2] = display_px(css_px_max(css_px(0), css_px_sub(rect[2], css_px_add(in[1], in[3]))));
    mark->rect[3] = display_px(css_px_max(css_px(0), css_px_sub(rect[3], css_px_add(in[0], in[2]))));
    /* corners top-left, top-right, bottom-right, bottom-left; each horizontal radius less its vertical side's
       inset, each vertical radius less its horizontal side's */
    for (int c = 0; c < 4; c++) {
        double h = mark->radii[c][0].px - (c == 0 || c == 3 ? in[3].px : in[1].px);
        double v = mark->radii[c][1].px - (c < 2 ? in[0].px : in[2].px);

        mark->radii[c][0].px = h > 0 ? h : 0;
        mark->radii[c][1].px = v > 0 ? v : 0;
        if (mark->radii[c][0].px == 0 || mark->radii[c][1].px == 0) mark->radii[c][0].px = mark->radii[c][1].px = 0;
    }
}

static bool bp_background_color_at(BpState *st, lxb_dom_element_t *el, const CssPx rect[4], bool whole_box)
{
    DisplayMark mark;
    CssColor color;

    memset(&mark, 0, sizeof mark);   /* a published frame writes its marks by value, padding included */
    if (!css_used_color(el, "background-color", &color)) return false;
    /* AN ALPHA OF ZERO IS NO INK AND NOT A SMALL AMOUNT OF IT, so skipping the mark is exact rather than an
       approximation — compositing a fully transparent fill changes no pixel. It is also what makes §14.2's
       question below moot for the common case: a box with nothing to lay has nothing for that rule to move. */
    if (color.a == 0.0) { bp_decline(st, BOX_PAINT_DECLINE_TRANSPARENT); return true; }
    if (bp_background_propagates_to_canvas(st->ctx, el)) {
        bp_decline(st, BOX_PAINT_DECLINE_PROPAGATED_TO_CANVAS);
        return true;
    }
    mark.kind = DISPLAY_MARK_FILL_RECT;
    mark.whole_px = 1;
    for (int i = 0; i < 4; i++) mark.rect[i] = display_px(rect[i]);
    mark.color = color;
    /* css-backgrounds-3 §4.3 "Corner Clipping": "backgrounds clip to the curve specified by background-clip", the
       padding and content edges' curves being §4.2's outer radius less the border width (and the padding),
       never below zero.
       Named residual: an inline box's fragment keeps the border box, since its split sides carry no border or
       padding (css-break-4 §5.4's `slice`) and the fragment does not say which sides those are. The next diff
       has core/layout/line_box.h report each fragment's sides; its absence shows as a split inline box with
       `background-clip: padding-box` painting its colour under its border. */
    bp_radii(el, rect, &mark);
    if (whole_box) bp_clip_to_area(el, rect, bp_background_clip(el), &mark);
    display_list_append(st->out, &mark);
    return true;
}

/* The `n`th item of `src`'s computed `property` list, cycled (css-backgrounds-3 §2.2: each list repeats to the
   number of image layers). OWNED. */
static char *bp_layer_value(lxb_dom_element_t *src, const char *property, size_t n)
{
    char *list = css_computed_value(src, property), *out;
    size_t cap;

    DCHECK(list != NULL, "a background list came back as no value; §2.10's rows derive one");
    cap = strlen(list) + 1;
    out = malloc(cap);
    CHECK(out != NULL, "paint: OOM reading a background layer");
    bp_list_item(list, n, out, cap);
    free(list);
    return out;
}

/* css-backgrounds-3 §2.4's `<repeat-style>` per axis, horizontal then vertical, from its computed keywords:
   `repeat-x` and `repeat-y` expand to two, and one keyword names both axes. */
static void bp_repeat_axes(const char *repeat, char kw[2][16])
{
    int n;

    if (!strcmp(repeat, "repeat-x") || !strcmp(repeat, "repeat-y")) {
        bool x = repeat[7] == 'x';

        strcpy(kw[0], x ? "repeat" : "no-repeat");
        strcpy(kw[1], x ? "no-repeat" : "repeat");
        return;
    }
    n = sscanf(repeat, "%15s %15s", kw[0], kw[1]);
    DCHECKF(n == 1 || n == 2, "`background-repeat` item `%s` is no <repeat-style>", repeat);
    if (n == 1) strcpy(kw[1], kw[0]);
}

/* A computed <length-percentage> (a `background-size` or `background-position` component) at used-value time
   against `basis`: an absolute length is its own used value, and a percentage or a calculation holding one is
   resolved against the basis (css-values-4 §10.11 "Computed Value"'s used-time simplification). */
static double bp_length_percentage_px(CssLength len, double basis)
{
    if (len.kind == CSS_LENGTH_ABSOLUTE) return len.px.px;
    DCHECKF(len.kind == CSS_LENGTH_PERCENTAGE || len.kind == CSS_LENGTH_CALCULATED,
            "a computed <length-percentage> is of kind %d, neither a length nor a percentage", (int)len.kind);
    return css_length_resolve_pct(len, css_px(basis)).px;
}

/* §2.4 and §2.6 along one axis: the tile's offset in the positioning area of extent `area`, its extent `*tile`
   (rounded for `round`) and the step between tiles (0 where it does not repeat). */
static void bp_layer_axis(lxb_dom_element_t *src, const char *repeat, const char *pos, double area, double *tile,
                          double *offset, double *step)
{
    CssLength len;
    double n;
    bool ok;

    if (!strcmp(repeat, "round") && *tile > 0.0) {
        /* §2.4 `round`: "the image is scaled so that it fits a whole number of times", X' = D / round(D / X). */
        n = round(area / *tile);
        *tile = area / (n < 1.0 ? 1.0 : n);
    }
    ok = css_computed_length_text_on(src, pos, &len);
    DCHECKF(ok, "a computed background-position offset `%s` is not a <length-percentage>", pos);
    *offset = ok ? bp_length_percentage_px(len, area - *tile) : 0.0;
    *step = 0.0;
    if (!strcmp(repeat, "repeat") || !strcmp(repeat, "round")) {
        *step = *tile;
    } else if (!strcmp(repeat, "space") && *tile > 0.0) {
        /* §2.4 `space`: as many whole tiles as fit, the first and last touching the area's edges; with room for
           fewer than two, one tile placed by background-position. */
        n = floor(area / *tile);
        if (n >= 2.0) {
            *step = *tile + (area - n * *tile) / (n - 1.0);
            *offset = 0.0;
        }
    } else {
        DCHECKF(!strcmp(repeat, "no-repeat") || !strcmp(repeat, "space"), "`%s` is not a §2.4 repeat keyword",
                repeat);
    }
}

/* The bitmap slot of `w` by `h` that box_paint_ready fills with `el`'s pixels. */
static uint32_t bp_pend(BpState *st, lxb_dom_element_t *el, uint32_t w, uint32_t h, bool canvas, const char *url)
{
    BpPendingImage *p;

    if (st->npending == st->pending_cap) {
        size_t cap = st->pending_cap ? st->pending_cap * 2 : 4;
        BpPendingImage *v = lexbor_realloc(st->pending, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM growing the images a walk waits to decode");
        st->pending = v;
        st->pending_cap = cap;
    }
    p = &st->pending[st->npending++];
    p->bitmap = display_list_reserve_bitmap(st->out, w, h);
    p->el = el;
    p->canvas = canvas;
    p->url = url != NULL ? reclaim_strdup(url) : NULL;
    CHECK(url == NULL || p->url != NULL, "paint: OOM naming an image a walk waits to decode");
    return p->bitmap;
}

/* The bitmap this walk laid under `name`, a style image's url or an SVG image's drawing. */
static bool bp_style_held(const BpState *st, const char *name, uint32_t *out)
{
    for (size_t i = 0; i < st->nstyle; i++)
        if (!strcmp(st->style[i].url, name)) { *out = st->style[i].bitmap; return true; }
    return false;
}

static void bp_style_hold(BpState *st, const char *name, uint32_t bitmap)
{
    char *held = reclaim_strdup(name);

    if (st->nstyle == st->style_cap) {
        size_t cap = st->style_cap ? st->style_cap * 2 : 4;
        BpStyleImage *v = lexbor_realloc(st->style, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM recording a style image a walk laid");
        st->style = v;
        st->style_cap = cap;
    }
    CHECK(held != NULL, "paint: OOM recording a style image a walk laid");
    st->style[st->nstyle++] = (BpStyleImage){ held, bitmap };
}

/* The bitmap of the style image at `url`, `w` by `h`, whose record is `img`: the one this walk already laid, else its decoded
   frame or a slot the decode fills. False where the decoder produced no frame. */
static bool bp_style_bitmap(BpState *st, lxb_dom_element_t *el, const char *url, JSValueConst img, uint32_t w, uint32_t h,
                            uint32_t *out)
{
    const uint8_t *rgba = NULL;
    uint32_t fw = 0, fh = 0;

    if (bp_style_held(st, url, out)) return true;
    if (bitmap_image_frame(st->ctx, img, &rgba, &fw, &fh)) {
        if (rgba == NULL) return false;
        *out = display_list_add_bitmap(st->out, rgba, fw, fh, (size_t)fw * fh * 4);
    } else {
        *out = bp_pend(st, el, w, h, false, url);
    }
    bp_style_hold(st, url, *out);
    return true;
}

/* A bitmap of the SVG image `img` at `url` drawn at `w` by `h` CSS pixels at the device's resolution, one for each size a walk
   draws it at. False where it is empty. */
static bool bp_svg_tile(BpState *st, const char *url, JSValueConst img, double w, double h, uint32_t *out)
{
    const double dpr = viewport_device_pixel_ratio(st->ctx);
    const int pw = (int)fmax(1.0, round(w * dpr)), ph = (int)fmax(1.0, round(h * dpr));
    size_t n = strlen(url) + 32;
    char *name = lexbor_malloc(n);
    uint8_t *rgba;
    bool held;

    CHECK(name != NULL, "paint: OOM naming an SVG image's drawing");
    snprintf(name, n, "%dx%d %s", pw, ph, url);
    held = bp_style_held(st, name, out);
    if (!held && (rgba = svg_image_raster(st->ctx, img, w, h, pw, ph)) != NULL) {
        *out = display_list_add_bitmap(st->out, rgba, (uint32_t)pw, (uint32_t)ph, (size_t)pw * (size_t)ph * 4);
        bp_style_hold(st, name, *out);
        free(rgba);
        held = true;
    }
    free(name);
    return held;
}

/* The one or two components of a computed `background-size` or `background-position` item into `w`, `*n` of them, split at
   the space outside every function. They point into the copy answered, which the caller frees. */
static char *bp_components(const char *text, const char *w[2], int *n)
{
    char *copy = reclaim_strdup(text), *p;
    int depth = 0;

    CHECK(copy != NULL, "paint: OOM reading a background layer");
    w[0] = copy;
    *n = 1;
    for (p = copy; *p; p++) {
        depth += (*p == '(') - (*p == ')');
        if (*p != ' ' || depth != 0) continue;
        DCHECKF(*n < 2, "a computed background item `%s` has more than two components", text);
        if (*n == 2) break;
        *p = '\0';
        w[(*n)++] = p + 1;
    }
    return copy;
}

/* css-backgrounds-3 §2.9 "Sizing Images: the background-size property": the concrete size of an image of natural dimensions
   `nat` in a positioning area of extents `area`, from `size`'s computed text. */
static void bp_layer_size(lxb_dom_element_t *src, const char *size, const double area[2], const ImageNaturalSize *nat,
                          double out[2])
{
    bool set[2] = { false, false };
    double spec[2] = { 0.0, 0.0 };
    const char *w[2];
    char *held;
    int n, k;

    if (!strcmp(size, "cover") || !strcmp(size, "contain")) {
        image_constrain_size(nat, area, !strcmp(size, "cover"), out);
        return;
    }
    held = bp_components(size, w, &n);
    for (k = 0; k < n; k++) {
        CssLength len;

        if (!strcmp(w[k], "auto") || !css_computed_length_text_on(src, w[k], &len)) continue;
        spec[k] = fmax(0.0, bp_length_percentage_px(len, area[k]));
        set[k] = true;
    }
    free(held);
    /* css-images-3 §4.4: the default object size of a background image is the positioning area. */
    image_concrete_size(nat, set, spec, area, out);
}

/* How many of a layer's tiles of extent `size`, `step` apart (0 for one tile), touch [from, from + extent) of an axis, where
   one lies at `at`, which is moved to the first of them. */
static double bp_visible_tiles(double from, double extent, double *at, double size, double step)
{
    double first, last;

    if (!(step > 0.0)) return 1.0;
    first = floor((from - *at - size) / step + 1e-6) + 1.0;
    last = ceil((from + extent - *at) / step - 1e-6) - 1.0;
    *at += first * step;
    return last - first + 1.0;
}

/* The layer `mark` (its clip area) of the SVG image `img` at `url`, whose first tile is `tile`, `step` apart: a lone tile is the
   document's own marks, and more of them repeat one drawing of it at the device's resolution. */
static void bp_layer_svg(BpState *st, DisplayMark *mark, const char *url, JSValueConst img, double zoom, const double tile[4],
                         const double step[2])
{
    double at[2] = { tile[0], tile[1] };
    DisplayTile t;
    int k;

    if (bp_visible_tiles(mark->rect[0].px, mark->rect[2].px, &at[0], tile[2], step[0]) <= 1.0 &&
        bp_visible_tiles(mark->rect[1].px, mark->rect[3].px, &at[1], tile[3], step[1]) <= 1.0) {
        const CssPx box[4] = { css_px(at[0]), css_px(at[1]), css_px(tile[2]), css_px(tile[3]) };
        const DisplayState prior = st->out->state;
        ImageNaturalSize natural = svg_image_natural_size(st->ctx, img);
        DisplayRRect edge;

        memcpy(edge.rect, mark->rect, sizeof edge.rect);
        memcpy(edge.radii, mark->radii, sizeof edge.radii);
        display_list_narrow_clip(st->out, &edge);
        svg_paint_image(svg_image_root(st->ctx, img), &natural, zoom, box, st->out);
        (void)display_list_set_state(st->out, prior);
        return;
    }
    if (!bp_svg_tile(st, url, img, tile[2], tile[3], &mark->image.bitmap)) return;
    for (k = 0; k < 4; k++) t.tile[k] = display_px(css_px(tile[k]));
    for (k = 0; k < 2; k++) t.step[k] = display_px(css_px(step[k]));
    mark->kind = DISPLAY_MARK_IMAGE;
    mark->image.orientation = IMAGE_ORIENTATION_TOP_LEFT;
    mark->image.filter = DISPLAY_IMAGE_FILTER_LINEAR;
    mark->tile = display_list_add_tile(st->out, &t);
    display_list_append(st->out, mark);
}

/* §2.5 "Affixing Images: the background-attachment property": the positioning area `area` of a `fixed` layer is the
   viewport, and a `local` one's moves with the contents of the box that scrolls. False where no viewport presents. */
static bool bp_layer_attach(BpState *st, lxb_dom_element_t *box, const char *attach, double area[4])
{
    CssPx region[4];
    uint32_t inside;

    if (!strcmp(attach, "fixed") && bp_frame(st) != NULL) return true;   /* css-transforms-1 §2: "treated as if it had a value of scroll" */
    if (!strcmp(attach, "fixed")) {
        if (!bp_canvas_region(box, region)) return false;
        for (int k = 0; k < 4; k++) area[k] = region[k].px;
        for (uint32_t p = st->out->state.place; p != 0; p = st->out->place[p - 1].parent) display_list_bind_scroll(st->out, p);
    } else if (!strcmp(attach, "local")) {
        /* Named residual. Not covered: a `local` layer is positioned in the box's padding box, not in its scrollable
           overflow area. Next: core/layout/scrolling_area.h's extents, asked in box_paint_ready. Absence shows as: a
           `local` image sized or placed by a percentage of the visible box where Chrome takes the contents'. */
        area[0] -= element_scroll_position(box, /*vertical*/ false);
        area[1] -= element_scroll_position(box, /*vertical*/ true);
        inside = paint_property_tree_state(st->tree, box, CLIP_CHAIN_CONTENTS, BP_ASKER).place;
        if (inside != st->out->state.place) display_list_bind_scroll(st->out, inside);
    } else {
        DCHECKF(!strcmp(attach, "scroll"), "`%s` is not a §2.5 attachment keyword", attach);
    }
    return true;
}

/* css-images-3 §5.2 "Determining How To Scale an Image: the image-rendering property" over `el`'s images. Chrome
   159.0.8154.112 draws `crisp-edges` as `pixelated`, and a canvas element's bitmap from no smaller copy of it. */
static DisplayImageFilter bp_image_filter(lxb_dom_element_t *el)
{
    CssKeyword k = css_computed_keyword(el, "image-rendering");

    if (k == CSS_KEYWORD_PIXELATED || k == CSS_KEYWORD_CRISP_EDGES) return DISPLAY_IMAGE_FILTER_NEAREST;
    return lxb_html_tree_node_is(lxb_dom_interface_node(el), LXB_TAG_CANVAS) ? DISPLAY_IMAGE_FILTER_LINEAR
                                                                             : DISPLAY_IMAGE_FILTER_MIPMAP;
}

/* The box a layer's origin or clip keyword names: 0 the border box, 1 the padding box, 2 the content box. A CSS box has its
   content box for `fill-box` and its border box for `stroke-box` and `view-box` (css-masking-1 §7.5); a mask's `no-clip` cuts at
   the border box, as Chrome 159.0.8154.112 does. */
static int bp_box_area(const char *box)
{
    if (!strcmp(box, "padding-box")) return 1;
    return !strcmp(box, "content-box") || !strcmp(box, "fill-box") ? 2 : 0;
}

/* css-backgrounds-3 §2's image layer `i` of `src`, read from `p`, positioned in the boxes of `box` (whose border box is `rect`)
   and painted inside the layer's clip area, or over `canvas` where it is non-NULL (§2.11.2: the root's background covers the
   canvas and is positioned against the root element). An image that is loading or failed paints nothing. */
static void bp_layer_image(BpState *st, const BpLayerProperties *p, size_t i, lxb_dom_element_t *src, lxb_dom_element_t *box,
                           const CssPx rect[4], const CssPx *canvas)
{
    JSContext *realm = document_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(src)->owner_document));
    char *computed = bp_layer_value(src, p->image, i), *item, *url = NULL, *origin, *clip, *size, *repeat,
         *position, *attach, *placed, axes[2][16];
    const char *pos[2];
    double area[4], tile[4], step[2], ins[4] = { 0, 0, 0, 0 };
    ImageNaturalSize nat = { false, false, false, 0.0, 0.0, 0.0 };
    CssImageKind kind;
    double dppx = 1.0;
    ImageOrientation orientation = IMAGE_ORIENTATION_TOP_LEFT;
    JSValue img = JS_UNDEFINED;
    uint32_t nw = 0, nh = 0;
    CssGradient g;
    DisplayMark mark;
    int area_kind = 0, clip_kind = 0, k;
    bool paints;

    item = realm != NULL ? style_image_used(realm, computed, &dppx) : NULL;
    kind = item != NULL ? css_image_kind(item, strlen(item)) : CSS_IMAGE_NOT_AN_IMAGE;
    free(computed);
    if (kind == CSS_IMAGE_URL && (url = css_image_url(item, strlen(item))) != NULL) {
        if (p == &BP_MASK) {
            char *address = url;

            url = style_image_mask_key(address);
            free(address);
        }
        img = style_image_bitmap(realm, url);
    }
    if (kind == CSS_IMAGE_NOT_AN_IMAGE || (kind == CSS_IMAGE_URL && !JS_IsObject(img))) {
        free(url);
        free(item);
        return;
    }
    if (kind == CSS_IMAGE_URL) {
        bool respect = !css_computed_keyword_is(src, "image-orientation", CSS_KEYWORD_NONE);

        bitmap_image_size(st->ctx, img, &nw, &nh);
        orientation = bitmap_image_drawn_orientation(st->ctx, img, respect);
        nat = image_resource_natural_size(st->ctx, img, respect);
        nat.width *= css_effective_zoom(src) / dppx;
        nat.height *= css_effective_zoom(src) / dppx;
    }
    origin = bp_layer_value(src, p->origin, i);
    clip = bp_layer_value(src, p->clip, i);
    size = bp_layer_value(src, p->size, i);
    repeat = bp_layer_value(src, p->repeat, i);
    position = bp_layer_value(src, p->position, i);
    attach = p->attachment != NULL ? bp_layer_value(src, p->attachment, i) : reclaim_strdup("scroll");
    area_kind = bp_box_area(origin);
    clip_kind = bp_box_area(clip);
    if (p == &BP_BACKGROUND && strcmp(clip, "border-box") && clip_kind == 0)
        DFAILF("`background-clip: %s`: css-backgrounds-4's `text` and `border-area` are not painted. BUILD the "
               "glyph clip (text) and the border clip (border-area)", clip);
    if (area_kind > 0) {
        static const char *const PAD[4] = { "padding-top", "padding-right", "padding-bottom", "padding-left" };
        CssPx bw[4];

        used_value_border_widths_px(box, bw);
        for (k = 0; k < 4; k++)
            ins[k] = bw[k].px + (area_kind == 2 ? used_value_px(box, PAD[k]).px : 0.0);
    }
    area[0] = rect[0].px + ins[3];
    area[1] = rect[1].px + ins[0];
    area[2] = fmax(0.0, rect[2].px - ins[1] - ins[3]);
    area[3] = fmax(0.0, rect[3].px - ins[0] - ins[2]);
    paints = bp_layer_attach(st, box, attach, area);
    bp_layer_size(src, size, area + 2, &nat, tile + 2);
    placed = bp_components(position, pos, &k);
    DCHECKF(k == 2, "a computed background-position item `%s` is not two offsets", position);
    bp_repeat_axes(repeat, axes);
    /* §2.9: "If background-repeat is round for one dimension only and if background-size is auto for the other
       dimension, then there is a third step: that other dimension is scaled so that the original aspect ratio is
       restored." */
    if (nat.has_ratio && !strcmp(axes[0], "round") != !strcmp(axes[1], "round") && strcmp(size, "cover") &&
        strcmp(size, "contain")) {
        int r = !strcmp(axes[0], "round") ? 0 : 1, words;
        const char *w[2];
        char *held = bp_components(size, w, &words);

        if (words == 1) w[1] = "auto";
        if ((!strcmp(size, "auto") || !strcmp(w[1 - r], "auto")) && tile[2 + r] > 0.0) {
            double n = round(area[2 + r] / tile[2 + r]);

            tile[2 + r] = area[2 + r] / (n < 1.0 ? 1.0 : n);
            tile[3 - r] = r == 0 ? tile[2] / nat.ratio : tile[3] * nat.ratio;
        }
        free(held);
    }
    bp_layer_axis(src, axes[0], pos[0], area[2], &tile[2], &tile[0], &step[0]);
    bp_layer_axis(src, axes[1], pos[1], area[3], &tile[3], &tile[1], &step[1]);
    free(placed);
    tile[0] += area[0];
    tile[1] += area[1];
    /* §2.9: an image whose used extent is zero on either axis is not displayed. */
    paints = paints && tile[2] > 0.0 && tile[3] > 0.0;
    memset(&mark, 0, sizeof mark);   /* a published frame writes its marks by value, padding included */
    if (canvas != NULL) {
        for (k = 0; k < 4; k++) mark.rect[k] = display_px(canvas[k]);
    } else {
        mark.whole_px = 1;
        for (k = 0; k < 4; k++) mark.rect[k] = display_px(rect[k]);
        bp_radii(box, rect, &mark);
        bp_clip_to_area(box, rect, clip_kind, &mark);
    }
    if (paints && kind == CSS_IMAGE_URL && svg_image_is(st->ctx, img)) {
        bp_layer_svg(st, &mark, url, img, css_effective_zoom(src), tile, step);
    } else if (paints && kind == CSS_IMAGE_URL) {
        DisplayTile t;

        for (k = 0; k < 4; k++) t.tile[k] = display_px(css_px(tile[k]));
        for (k = 0; k < 2; k++) t.step[k] = display_px(css_px(step[k]));
        mark.kind = DISPLAY_MARK_IMAGE;
        mark.image.orientation = orientation;
        mark.image.filter = bp_image_filter(src);
        if (bp_style_bitmap(st, src, url, img, nw, nh, &mark.image.bitmap)) {
            mark.tile = display_list_add_tile(st->out, &t);
            display_list_append(st->out, &mark);
        }
    } else if (paints && css_computed_gradient(src, p->image, item, strlen(item), &g)) {
        DisplayGradient gr;

        memset(&gr, 0, sizeof gr);
        css_gradient_used(&g, tile[2], tile[3], &gr.g);
        css_gradient_free(&g);
        for (k = 0; k < 4; k++) gr.tile[k] = display_px(css_px(tile[k]));
        gr.step[0] = display_px(css_px(step[0]));
        gr.step[1] = display_px(css_px(step[1]));
        mark.kind = DISPLAY_MARK_GRADIENT;
        mark.gradient = display_list_add_gradient(st->out, &gr);
        display_list_append(st->out, &mark);
    }
    JS_FreeValue(st->ctx, img);
    free(url);
    free(item);
    free(origin);
    free(clip);
    free(size);
    free(repeat);
    free(position);
    free(attach);
}

/* How many layers `property`, an image list, of `src` has. */
static size_t bp_layer_count(lxb_dom_element_t *src, const char *property)
{
    char *images = css_computed_value(src, property), probe[2];
    size_t n;

    DCHECKF(images != NULL, "`%s` came back as no value; its row derives one", property);
    n = bp_list_item(images, 0, probe, sizeof probe);
    free(images);
    return n;
}

/* The background's image layers, bottom layer first. */
static bool bp_background_images(BpState *st, lxb_dom_element_t *src, lxb_dom_element_t *box, const CssPx rect[4],
                                 const CssPx *canvas)
{
    for (size_t i = bp_layer_count(src, BP_BACKGROUND.image); i-- > 0;) bp_layer_image(st, &BP_BACKGROUND, i, src, box, rect, canvas);
    return true;
}

/* css-borders-4 §3 "Corners"' adjusted radius dimension: a radius under an outset, sharper the smaller it is. */
static double bp_outset_radius(double coverage, double radius, double outset)
{
    double k;

    if (radius <= 0.0) return 0.0;
    if (radius > outset || coverage > 1.0) return radius + outset;
    k = 1.0 - radius / outset;
    return radius + outset * (1.0 - k * k * k * (1.0 - coverage * coverage * coverage));
}

/* `r`, whose radii are used ones, moved by (`dx`, `dy`) and grown `by` on every side, a negative growth flooring its
   extents and radii at zero. */
static void bp_rrect_grow(DisplayRRect *r, double dx, double dy, double by)
{
    double w = r->rect[2].px, h = r->rect[3].px, nw = w + 2.0 * by, nh = h + 2.0 * by;

    for (int c = 0; c < 4; c++) {
        double rx = r->radii[c][0].px, ry = r->radii[c][1].px;
        double coverage = w > 0.0 && h > 0.0 ? 2.0 * fmin(rx / w, ry / h) : 0.0;

        r->radii[c][0].px = by > 0.0 ? bp_outset_radius(coverage, rx, by) : fmax(0.0, rx + by);
        r->radii[c][1].px = by > 0.0 ? bp_outset_radius(coverage, ry, by) : fmax(0.0, ry + by);
        if (r->radii[c][0].px == 0.0 || r->radii[c][1].px == 0.0) r->radii[c][0].px = r->radii[c][1].px = 0.0;
    }
    r->rect[0].px += dx - by + (nw < 0.0 ? nw * 0.5 : 0.0);
    r->rect[1].px += dy - by + (nh < 0.0 ? nh * 0.5 : 0.0);
    r->rect[2].px = fmax(nw, 0.0);
    r->rect[3].px = fmax(nh, 0.0);
}

/* The outer or the inset shadows of the box whose border box is `rect` (css-backgrounds-3 §6.1.1 "Shadow Shape, Spread,
   and Knockout"), the last of the list first: "the first shadow is on top" (§6.1.3). A shape with no area casts nothing;
   an inset one's opening with none leaves the whole padding box in shadow.
   Named residual. Not covered: an inline box broken across lines, each fragment of which casts and is cut out alone where
   css-break-4 §5.4's `slice` gives the unbroken box one shadow. Next: the fragments' sides from core/layout/line_box.h.
   Absence shows as: a shadow between two lines' pieces of one inline box, at the ends they were cut at. */
static bool bp_shadows(BpState *st, lxb_dom_element_t *el, const CssPx rect[4], bool inset)
{
    char *text = css_computed_value(el, "box-shadow");
    CssShadow *v = NULL;
    CssColor current;
    size_t n = 0;
    /* §6.1.3: "Outer shadows have no effect on internal table elements in the collapsing border model." */
    bool none = !inset && css_computed_keyword_is(el, "border-collapse", CSS_KEYWORD_COLLAPSE) &&
                css_display_spells(css_computed_display(el), CSS_KEYWORD_TABLE_CELL);

    DCHECK(text != NULL, "box-shadow came back as no value; css-backgrounds-3 §6.1 gives it an initial one");
    if (!none && !css_shadow_is_none(text)) {
        if (!css_used_color(el, "color", &current)) {
            free(text);
            return false;
        }
        n = css_shadow_used(text, CSS_SHADOW_BOX, &current, &v);
    }
    free(text);
    while (n > 0) {
        const CssShadow *s = &v[--n];
        DisplayMark mark;
        DisplayRRect box, shape;

        if (s->inset != inset || s->color.a == 0.0) continue;
        memset(&mark, 0, sizeof mark);   /* a published frame writes its marks by value, padding included */
        for (int i = 0; i < 4; i++) mark.rect[i] = display_px(rect[i]);
        bp_radii(el, rect, &mark);
        if (inset) bp_clip_to_area(el, rect, 1, &mark);
        memcpy(box.rect, mark.rect, sizeof box.rect);
        memcpy(box.radii, mark.radii, sizeof box.radii);
        shape = box;
        bp_rrect_grow(&shape, s->x, s->y, inset ? -s->spread : s->spread);
        if (box.rect[2].px <= 0.0 || box.rect[3].px <= 0.0 ||
            (!inset && (shape.rect[2].px <= 0.0 || shape.rect[3].px <= 0.0)))
            continue;
        mark.kind = DISPLAY_MARK_SHADOW;
        mark.whole_px = 1;
        mark.color = s->color;
        mark.blur = (DisplayPx){ s->blur, mark.rect[2].env };
        mark.shadow_inset = inset;
        memcpy(mark.rect, inset ? box.rect : shape.rect, sizeof mark.rect);
        memcpy(mark.radii, inset ? box.radii : shape.radii, sizeof mark.radii);
        mark.shadow_box = display_list_add_shadow_box(st->out, inset ? &shape : &box);
        display_list_append(st->out, &mark);
    }
    free(v);
    return true;
}

/* THE SAME MARK AT THE BOX'S OWN BORDER BOX, which is every block-level caller's rectangle. It is a second
   ENTRY and emphatically not a second MARK: an inline box is laid at a FRAGMENT rectangle instead (see
   `bp_inline_box_marks`), and CSS 2.1 §E.2's step 7.2.1 item 1 and its step 2 and step 4 item 1 are one item
   under three steps, so one function builds the mark and the callers differ only in where it goes. */
static bool bp_background_color(BpState *st, lxb_dom_element_t *el)
{
    CssPx rect[4];

    element_view_border_box_served_px(bp_frame(st), el, rect, BP_ASKER);
    /* css-backgrounds-3 §6.1.3: "the outer box-shadows of an element are drawn immediately below the background of that
       element, and the inner shadows of an element are drawn immediately above the background". */
    if (!bp_shadows(st, el, rect, false) || !bp_background_color_at(st, el, rect, true)) return false;
    /* §2.11.2: a body whose background the canvas took paints no image layers of its own either. */
    if (!bp_background_propagates_to_canvas(st->ctx, el) && !bp_background_images(st, el, el, rect, NULL)) return false;
    return bp_shadows(st, el, rect, true);
}

/* css-backgrounds-3 §3.2 "Line Patterns: the border-style properties"' computed keyword for one side, as the
   ink vocabulary's enumerator. The keyword is typed by its row's `<line-style>` set, so the switch is total
   over what the cascade can answer and its default arm is a guard. */
DisplayBorderStyle box_paint_border_style(lxb_dom_element_t *el, int side)
{
    static const char *const NAMES[4] = {
        "border-top-style", "border-right-style", "border-bottom-style", "border-left-style",
    };
    CssKeyword k;

    DCHECK(side >= 0 && side < 4, "a line style was asked for a box side outside CSS 2.1 §8.1 \"Box "
                                  "dimensions\"' four");
    k = css_computed_keyword(el, NAMES[side < 0 ? 0 : side]);
    switch (k) {
    case CSS_KEYWORD_NONE:   return DISPLAY_BORDER_STYLE_NONE;
    case CSS_KEYWORD_HIDDEN: return DISPLAY_BORDER_STYLE_HIDDEN;
    case CSS_KEYWORD_DOTTED: return DISPLAY_BORDER_STYLE_DOTTED;
    case CSS_KEYWORD_DASHED: return DISPLAY_BORDER_STYLE_DASHED;
    case CSS_KEYWORD_SOLID:  return DISPLAY_BORDER_STYLE_SOLID;
    case CSS_KEYWORD_DOUBLE: return DISPLAY_BORDER_STYLE_DOUBLE;
    case CSS_KEYWORD_GROOVE: return DISPLAY_BORDER_STYLE_GROOVE;
    case CSS_KEYWORD_RIDGE:  return DISPLAY_BORDER_STYLE_RIDGE;
    case CSS_KEYWORD_INSET:  return DISPLAY_BORDER_STYLE_INSET;
    case CSS_KEYWORD_OUTSET: return DISPLAY_BORDER_STYLE_OUTSET;
    default:
        DFAILF("a `border-*-style` computed to keyword %u, outside the row's `<line-style>` set", (unsigned)k);
        return DISPLAY_BORDER_STYLE_NONE;
    }
}

/* css-ui-4 §3.3's computed `outline-style` as the ink vocabulary's enumerator; `auto`'s ring is solid. */
static DisplayBorderStyle bp_outline_style(CssKeyword k)
{
    switch (k) {
    case CSS_KEYWORD_AUTO:
    case CSS_KEYWORD_SOLID:  return DISPLAY_BORDER_STYLE_SOLID;
    case CSS_KEYWORD_DOTTED: return DISPLAY_BORDER_STYLE_DOTTED;
    case CSS_KEYWORD_DASHED: return DISPLAY_BORDER_STYLE_DASHED;
    case CSS_KEYWORD_DOUBLE: return DISPLAY_BORDER_STYLE_DOUBLE;
    case CSS_KEYWORD_GROOVE: return DISPLAY_BORDER_STYLE_GROOVE;
    case CSS_KEYWORD_RIDGE:  return DISPLAY_BORDER_STYLE_RIDGE;
    case CSS_KEYWORD_INSET:  return DISPLAY_BORDER_STYLE_INSET;
    case CSS_KEYWORD_OUTSET: return DISPLAY_BORDER_STYLE_OUTSET;
    default:
        DFAILF("`outline-style` computed to keyword %u, outside the row's set less `none`", (unsigned)k);
        return DISPLAY_BORDER_STYLE_NONE;
    }
}

/* CSS 2.1 §E.2's "border of element" — the THIRD item of its step 2 and step 4 block arms, and ONE mark for
 * the whole box. core/paint/display_list.h holds the argument for why it is one and not four.
 * THE RECTANGLE IS THE BORDER BOX, the same four numbers the background mark above takes, because
 * CSS 2.1 §8.1 "Box dimensions"' border edge is the outer edge of both areas — the background covers "the
 * content, padding and border areas" and the border is drawn inward from that same edge. Taking it from
 * `element_view_bounding_box_px` rather than assembling it here is the background mark's own reason: a second
 * derivation of one rectangle is a second answer free to disagree with what `getBoundingClientRect` reports.
 * THE WIDTHS COME FROM core/layout/used_value.h AND NOT FROM THE CASCADE, which is that entry's whole reason
 * for existing: CSS 2.1 §17.6.1 "The separated borders model" makes a row, row group, column or column group
 * box's border widths zero and CSS 2.1 §17.6.2 "The collapsing border model" replaces a table's and a cell's
 * with halves of resolved edges, and none of those is a value `border-*-width` holds.
 * A BOX WHOSE FOUR USED WIDTHS ARE ALL ZERO GETS NO MARK, which is the same rule `bp_background_color` applies
 * to an alpha of zero and is exact rather than an approximation: a border area of zero extent on every side
 * covers no pixel, so a mark for it is one nothing downstream could distinguish from its absence. A single
 * zero side is NOT that case and is stated positively beside its three siblings — that is what one mark per
 * box buys, and display_list.h says why.
 * A TRANSPARENT SIDE IS STILL A SIDE, deliberately, and the asymmetry with the background is CSS 2.1 §8.5.3's
 * own: it says of `groove`, `ridge`, `inset` and `outset` that their colour "depends on the element's border
 * color properties, but UAs may choose their own algorithm to calculate the actual colors used". So an alpha
 * of zero on a border side does not settle whether that side paints, and dropping ink on it here would be this
 * component answering a question CSS 2.1 leaves to whoever rasterizes. */
static bool bp_border_at(BpState *st, lxb_dom_element_t *el, const CssPx rect[4])
{
    static const char *const COLORS[4] = {
        "border-top-color", "border-right-color", "border-bottom-color", "border-left-color",
    };
    DisplayMark mark;
    CssPx width[4];
    int i;
    bool any = false;

    memset(&mark, 0, sizeof mark);   /* a published frame writes its marks by value, padding included */
    used_value_border_widths_px(el, width);
    for (i = 0; i < 4; i++)
        if (width[i].px != 0.0) any = true;
    if (!any) { bp_decline(st, BOX_PAINT_DECLINE_NO_BORDER_AREA); return true; }
    for (i = 0; i < 4; i++) {
        mark.side[i].width = display_px(width[i]);
        mark.side[i].style = box_paint_border_style(el, i);
        /* CSSOM §9 puts all four `border-*-color` longhands in its unconditional used-value list, so this is a
           question that entry answers rather than one it crashes on; a FALSE is this engine having no used
           colour for the property at all, and its own crash at the site says which absence that is. */
        if (!css_used_color(el, COLORS[i], &mark.side[i].color)) return false;
    }
    mark.kind = DISPLAY_MARK_BORDER;
    mark.whole_px = 1;
    for (int i = 0; i < 4; i++) mark.rect[i] = display_px(rect[i]);
    bp_radii(el, rect, &mark);
    display_list_append(st->out, &mark);
    return true;
}

/* Whether `el` has an outline to draw: `outline-style` is not `none` and the drawn width is not zero (`auto`'s is
   2px whatever `outline-width` is). An outline that is not drawn reads no geometry, so its offer asks none. The
   style is asked first: the widths are snapped to device pixels, a question for presented documents only. */
static bool bp_outline_drawn(lxb_dom_element_t *el)
{
    CssKeyword style = css_computed_keyword(el, "outline-style");
    CssLength width;

    if (style == CSS_KEYWORD_NONE) return false;
    if (style == CSS_KEYWORD_AUTO) return true;
    width = css_computed_length(el, "outline-width");
    DCHECKF(width.kind == CSS_LENGTH_ABSOLUTE, "an outline's width computed to kind %u, not an absolute length",
            (unsigned)width.kind);
    return width.px.px != 0.0;
}

static bool bp_resizer_drawn(lxb_dom_element_t *el)
{
    const BoxResizerAxes axes = box_resizer_axes(el);

    return axes.horizontal || axes.vertical;
}

/* The corner `el` is resized by, over its contents.
   Named residual. Not covered: its positioned descendants, which CSS 2.1 §E.2 paints after this step and Chrome under the
   corner. Next diff builds: the corner at the end of the painting layer. Absence shows as: a corner hidden by a positioned
   child. */
static void bp_resizer(BpState *st, lxb_dom_element_t *el)
{
    CssPx rect[4];
    double left, top;

    if (!bp_resizer_drawn(el)) return;
    element_view_bounding_box_served_px(bp_frame(st), el, rect, BP_ASKER);
    box_resizer_corner(el, rect, &left, &top);
    native_theme_paint_resizer(st->out, left, top, box_resizer_on_left(el));
}

/* css-ui-4 §3 "Outline properties"' outline of `el` as Chrome 155 draws it, one BORDER mark (measured,
   css23-chrome/ord-chrome155.png and ord2-chrome155.png, lane scratchpad). A styled outline is the ring outside
   the border box at the used `outline-offset`, `outline-width` thick, its outer radii the border radii grown by
   the offset and the width (a zero radius stays square). `auto` is Chrome's focus ring: a 2px stroke centred on
   the border box grown by the offset, whose radii are the border radii grown by the offset with a 2px floor;
   §3.3: "The outline-width property is ignored when outline-style is auto". A border box with no area has no focus
   ring (159.0.8154.112), where a styled outline is drawn round it. §3.5's floor keeps each outer
   dimension at least twice the width.
   Named residual: an inline box broken across lines is outlined as one rectangle round its fragments; Chrome
   draws one connected outline along them. The next diff takes the fragments' rectangles from
   core/layout/line_box.h. Absence shows as a multi-line inline outline drawn as one rectangle. */
static bool bp_outline(BpState *st, lxb_dom_element_t *el)
{
    CssKeyword style = css_computed_keyword(el, "outline-style");
    bool ring = style == CSS_KEYWORD_AUTO;
    CssLength width, offset;
    CssPx rect[4], radii[4][2], w, grow, g[2], outer[2];
    DisplayMark mark;
    int i, c;

    if (!bp_outline_drawn(el)) { bp_decline(st, BOX_PAINT_DECLINE_NO_OUTLINE); return true; }
    width = css_computed_length(el, "outline-width");
    offset = css_computed_length(el, "outline-offset");
    DCHECKF(width.kind == CSS_LENGTH_ABSOLUTE && offset.kind == CSS_LENGTH_ABSOLUTE, "an outline's width (kind %u) "
            "or offset (kind %u) computed to other than an absolute length", (unsigned)width.kind,
            (unsigned)offset.kind);
    w = ring ? css_px(2.0) : width.px;
    memset(&mark, 0, sizeof mark);   /* a published frame writes its marks by value, padding included */
    element_view_bounding_box_served_px(bp_frame(st), el, rect, BP_ASKER);
    if (ring && (rect[2].px == 0.0 || rect[3].px == 0.0)) { bp_decline(st, BOX_PAINT_DECLINE_NO_OUTLINE); return true; }
    used_value_border_radii_px(el, rect[2], rect[3], radii);
    grow = ring ? css_px_add(offset.px, css_px(1.0)) : css_px_add(offset.px, w);
    /* §3.5: the outer width and height are each at least twice the width, so each axis grows by at least
       `w - size / 2`. */
    for (i = 0; i < 2; i++) g[i] = css_px_max(grow, css_px_sub(w, css_px_scale(rect[2 + i], 0.5)));
    for (c = 0; c < 4; c++)
        for (i = 0; i < 2; i++) {
            CssPx r = radii[c][i];

            /* Chrome's ring takes the border radius grown by the offset, floored at 2px, out by half the stroke;
               a styled outline's non-zero radius grows by the whole outset. A zero radius stays square. */
            if (ring) r = css_px_add(css_px_max(r.px > 0.0 ? css_px_max(css_px_add(r, offset.px), css_px(0.0))
                                                           : css_px(0.0), css_px(2.0)), css_px(1.0));
            else if (r.px > 0.0) r = css_px_max(css_px_add(r, g[i]), css_px(0.0));
            radii[c][i] = r;
        }
    mark.kind = DISPLAY_MARK_BORDER;
    mark.whole_px = 1;
    for (i = 0; i < 2; i++) {
        mark.rect[i] = display_px(css_px_sub(rect[i], g[i]));
        outer[i] = css_px_add(rect[2 + i], css_px_add(g[i], g[i]));
        mark.rect[2 + i] = display_px(outer[i]);
    }
    /* A ring round a box thinner than its own curves. */
    used_value_fit_radii_px(outer[0], outer[1], radii);
    for (c = 0; c < 4; c++)
        for (i = 0; i < 2; i++) mark.radii[c][i] = display_px(radii[c][i]);
    for (i = 0; i < 4; i++) {
        mark.side[i].width = display_px(w);
        mark.side[i].style = bp_outline_style(style);
        if (!css_used_color(el, "outline-color", &mark.side[i].color)) return false;
    }
    display_list_append(st->out, &mark);
    return true;
}

/* THE SAME MARK AT THE BOX'S OWN BORDER BOX — `bp_background_color`'s split, one item over and for the same
   reason: CSS 2.1 §E.2's step 7.2.1 item 3 and its step 2 and step 4 item 3 are one item under three steps. */
static bool bp_border(BpState *st, lxb_dom_element_t *el)
{
    CssPx rect[4];

    element_view_border_box_served_px(bp_frame(st), el, rect, BP_ASKER);
    return bp_border_at(st, el, rect);
}

static NativeThemeState bp_theme_state(BpState *st, lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    NativeThemeState s = { 0 };
    bool kind = false;

    s.zoom = css_effective_zoom(el);
    s.disabled = html_element_actually_disabled(st->ctx, n, &kind);
    s.dark = css_element_color_scheme(el) == CSS_COLOR_SCHEME_DARK;
    return s;
}

/* A box's background and border, items 1 to 3 of its step's list, or in their place the native theme's part for a form
   control whose appearance an author has not styled away, as Blink's BoxPainterBase asks ThemePainter first. A list box and
   the appearances the theme does not paint yet take the CSS arm. */
static bool bp_box_background_and_border(BpState *st, lxb_dom_element_t *el)
{
    LayoutThemeAppearance appearance = layout_theme_effective_appearance(el);
    NativeThemeState s;
    CssPx rect[4], border[4];
    CssColor color;
    bool rtl;

    switch (appearance) {
    case LAYOUT_THEME_APPEARANCE_CHECKBOX: case LAYOUT_THEME_APPEARANCE_RADIO:
    case LAYOUT_THEME_APPEARANCE_PUSH_BUTTON: case LAYOUT_THEME_APPEARANCE_SQUARE_BUTTON:
    case LAYOUT_THEME_APPEARANCE_BUTTON: case LAYOUT_THEME_APPEARANCE_TEXT_FIELD:
    case LAYOUT_THEME_APPEARANCE_TEXT_AREA: case LAYOUT_THEME_APPEARANCE_SEARCH_FIELD:
    case LAYOUT_THEME_APPEARANCE_MENULIST:
        break;
    /* The slider is the control's content, over whatever box an author gives it. A vertical one is not painted
       (core/paint/native_theme.h). */
    case LAYOUT_THEME_APPEARANCE_SLIDER_HORIZONTAL:
        if (!bp_background_color(st, el) || !bp_border(st, el)) return false;
        if (!css_computed_keyword_is(el, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB)) return true;
        break;
    case LAYOUT_THEME_APPEARANCE_MENULIST_BUTTON:
        if (!bp_background_color(st, el) || !bp_border(st, el)) return false;
        break;
    default:
        return bp_background_color(st, el) && bp_border(st, el);
    }
    element_view_bounding_box_served_px(bp_frame(st), el, rect, BP_ASKER);
    s = bp_theme_state(st, el);
    if (rect[2].px < 1 || rect[3].px < 1) bp_decline(st, BOX_PAINT_DECLINE_NO_BORDER_AREA);
    /* The theme's part stands for the background and border, over the shadow; the two appearances above laid their own. */
    if (appearance != LAYOUT_THEME_APPEARANCE_SLIDER_HORIZONTAL && appearance != LAYOUT_THEME_APPEARANCE_MENULIST_BUTTON &&
        !bp_shadows(st, el, rect, false)) return false;
    switch (appearance) {
    case LAYOUT_THEME_APPEARANCE_CHECKBOX:
        s.checked = html_form_input_checkedness(el);
        s.indeterminate = input_indeterminateness(el);
        native_theme_paint_checkbox(st->out, rect, &s);
        return true;
    case LAYOUT_THEME_APPEARANCE_RADIO:
        s.checked = html_form_input_checkedness(el);
        native_theme_paint_radio(st->out, rect, &s);
        return true;
    case LAYOUT_THEME_APPEARANCE_SLIDER_HORIZONTAL:
        native_theme_paint_slider(st->out, rect, input_part_slider_position(el),
                                  css_computed_keyword_is(el, "direction", CSS_KEYWORD_RTL), &s);
        return true;
    case LAYOUT_THEME_APPEARANCE_MENULIST: case LAYOUT_THEME_APPEARANCE_MENULIST_BUTTON:
        if (appearance == LAYOUT_THEME_APPEARANCE_MENULIST) native_theme_paint_text_field(st->out, rect, &s);
        if (!css_used_color(el, "color", &color)) return false;
        used_value_border_widths_px(el, border);
        rtl = css_computed_keyword_is(el, "direction", CSS_KEYWORD_RTL);
        native_theme_paint_menu_list_arrow(st->out, rect, border[3].px, border[1].px, rtl, s.zoom, &color);
        return true;
    case LAYOUT_THEME_APPEARANCE_TEXT_FIELD: case LAYOUT_THEME_APPEARANCE_TEXT_AREA:
    case LAYOUT_THEME_APPEARANCE_SEARCH_FIELD:
        native_theme_paint_text_field(st->out, rect, &s);
        return true;
    default:
        native_theme_paint_button(st->out, rect, &s);
        return true;
    }
}

/* Whether `el` may have scroll bars. A box of no element holds no scroll position (element_scroll_position reads zero of it). */
static bool bp_scrolls(lxb_dom_element_t *el)
{
    return scroll_container_is(el) && !replaced_element_is(el) && pseudo_element_from(el) == NULL;
}

/* A part of a bar, or the corner, of a page's own drawing at `at` device pixels of `set`'s: the box ObjectPainter paints of a
   LayoutCustomScrollbarPart. */
static void bp_scrollbar_part(BpState *st, const ScrollbarSet *set, lxb_dom_element_t *part, const int at[4])
{
    CssPx rect[4];

    if (at[2] <= 0 || at[3] <= 0 || !css_computed_keyword_is(part, "visibility", CSS_KEYWORD_VISIBLE)) return;
    for (int k = 0; k < 4; k++) rect[k] = css_px((at[k] + (k < 2 ? set->at[k] : 0.0)) / set->ratio);
    (void)(bp_shadows(st, part, rect, false) && bp_background_color_at(st, part, rect, true) &&
           bp_background_images(st, part, part, rect, NULL) && bp_shadows(st, part, rect, true) && bp_border_at(st, part, rect));
}

/* The bars of `set` in state `s`, which stands after them (scrollable_area_paint). */
static void bp_scrollbar_set(BpState *st, const ScrollbarSet *set, DisplayState s, uint32_t scroller, const double scroll[2])
{
    if (!set->custom) {
        scrollable_area_paint(st->out, set, s, scroller, scroll);
        return;
    }
    (void)display_list_set_state(st->out, s);
    for (int k = 0; k < 2; k++) {
        const Scrollbar *b = &set->bar[k];
        const CustomScrollbar *c = &set->drawn[k];
        int at[4], moved;

        if (!b->shown) continue;
        memcpy(at, b->frame, sizeof at);
        for (int i = 0; i < c->n; i++) {
            at[k] = b->frame[k] + c->part[i].along;
            at[k + 2] = c->part[i].length;
            bp_scrollbar_part(st, set, c->part[i].style, at);
        }
        if (c->thumb == 0 || c->thumb_style == NULL) continue;
        (void)display_list_set_state(st->out, scrollable_area_thumb_state(st->out, set, k == 1, s, scroller, scroll[k], &moved));
        at[k] = b->frame[k] + c->track_at + moved;
        at[k + 2] = c->thumb;
        bp_scrollbar_part(st, set, c->thumb_style, at);
        (void)display_list_set_state(st->out, s);
    }
    if (set->corner_style != NULL) bp_scrollbar_part(st, set, set->corner_style, set->corner);
}

/* `el`'s scroll bars, over its background and border and beside its contents. */
static void bp_scroll_bars(BpState *st, lxb_dom_element_t *el)
{
    CssPx rect[4];
    ScrollbarSet bars;
    double scroll[2];

    if (!bp_scrolls(el)) return;
    element_view_bounding_box_served_px(bp_frame(st), el, rect, BP_ASKER);
    LAYOUT_READ(paint_layer_scrollbars_ask(el, lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document), rect,
                                           bp_frame(st) != NULL, &bars));
    if (!bars.bar[0].shown && !bars.bar[1].shown) return;
    for (int k = 0; k < 2; k++) scroll[k] = element_scroll_position(el, k == 1);
    bp_scrollbar_set(st, &bars, paint_property_tree_state(st->tree, el, CLIP_CHAIN_BOX, BP_ASKER),
                     paint_property_tree_scroller(st->tree, el, BP_ASKER), scroll);
}

static bool bp_box_decoration(BpState *st, lxb_dom_element_t *el)
{
    if (!bp_box_background_and_border(st, el)) return false;
    bp_scroll_bars(st, el);
    return true;
}

/* What bp_scroll_bars reads, asked for a step that paints a box. */
static bool bp_scroll_bars_ask(PaintStep step, lxb_dom_element_t *el)
{
    const CssPx box[4] = { css_px(0.0), css_px(0.0), css_px(0.0), css_px(0.0) };
    ScrollbarSet unused;

    return (step != PAINT_STEP_CONTEXT_BOX && step != PAINT_STEP_DESCENDANT_BOX) || !bp_scrolls(el) ||
           paint_layer_scrollbars_ask(el, lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document), box, false,
                                      &unused);
}

/* CSS 2 §8.1 "Box dimensions"' CONTENT BOX ORIGIN of `el`, in CLIENT COORDINATES — the border box corner
   `element_view_bounding_box_px` answers, moved inward by the leading BORDER and the leading PADDING on each
   axis and by nothing else. §8.1 nests the four boxes in that order, so this is the section read forward
   rather than a coordinate derived a second way: core/layout/flow_position.h answers a padding box origin in
   the INITIAL CONTAINING BLOCK's space and every rectangle a mark carries is in CLIENT space, which
   core/dom/element_view.c reaches by subtracting the window scroll — so composing the two spaces here would
   be this file re-deriving that subtraction. */
static void bp_content_box_origin(const BpState *st, lxb_dom_element_t *el, CssPx *x, CssPx *y)
{
    CssPx box[4], width[4];

    element_view_bounding_box_served_px(bp_frame(st), el, box, BP_ASKER);
    used_value_border_widths_px(el, width);
    *x = css_px_add(box[0], css_px_add(width[3], used_value_px(el, "padding-left")));
    *y = css_px_add(box[1], css_px_add(width[0], used_value_px(el, "padding-top")));
}

/* Where `el`'s in-flow content starts, which its line boxes and the fragments they hold are measured from: its
   border box moved inward by core/layout/flow_position.h's content inset. */
static void bp_in_flow_content_origin(const BpState *st, lxb_dom_element_t *el, CssPx *x, CssPx *y)
{
    CssPx box[4];

    element_view_bounding_box_served_px(bp_frame(st), el, box, BP_ASKER);
    *x = css_px_add(box[0], flow_content_inset(el, false));
    *y = css_px_add(box[1], flow_content_inset(el, true));
}

/* ONE BITMAP, COMPOSITED INTO `el`'s CONTENT BOX — the single place CSS 2.1 §E.2 "Painting order"'s replaced
 * content becomes ink, whatever kind of element produced the pixels.
 *
 * THE RECTANGLE IS css-images-3 §4.5's CONCRETE OBJECT RECTANGLE (core/layout/object_fit.h) inside the content
 * box: `bp_content_box_origin` and `used_value_content_px` give the box, and `object-fit` sizes and places the
 * object in it from its natural dimensions. The object may exceed the box (`cover`, `none`), and §4.5 clips
 * replaced content to the content box, so the mark is laid under that clip intersected with the offer's. `w`
 * and `h` are the bitmap's own pixels, which `image-orientation` turns a quarter for the EXIF values that swap
 * the axes; they are the own size `scale-down` compares against.
 *
 * The pixels are borrowed and the list takes a copy (display_list.h's DisplayImage says why it owns them). Every caller
 * has a nonzero extent: a decoded image has one, and a canvas with none lays no mark.
 *
 * Named residual. Not covered: css-overflow-4's `overflow` on a replaced element, by which Chrome 155 paints an
 * `img`'s object outside its content box under `overflow: visible` (its UA sheet's `overflow: clip` with
 * `overflow-clip-margin: content-box` is the clip here). Next diff builds: `overflow-clip-margin` and the UA
 * rule, with this clip read from them. How its absence would show: an object under `overflow: visible` cut at
 * its content box. */
static void bp_object_box(const BpState *st, lxb_dom_element_t *el, const double own[2], CssPx obj[4], DisplayRRect *edge)
{
    static const char *const PAD[4] = { "padding-top", "padding-right", "padding-bottom", "padding-left" };
    CssPx box[4], border[4], in[4], radii[4][2];

    bp_content_box_origin(st, el, &box[0], &box[1]);
    box[2] = used_value_content_px(el, false);
    box[3] = used_value_content_px(el, true);
    object_fit_rect(el, box, css_px(own[0]), css_px(own[1]), obj);
    /* css-backgrounds-3 §4.3 "Corner Clipping": replaced content is "always trimmed to the content edge curve". */
    element_view_bounding_box_served_px(bp_frame(st), el, border, BP_ASKER);
    used_value_border_widths_px(el, in);
    for (int k = 0; k < 4; k++) in[k] = css_px_add(in[k], used_value_px(el, PAD[k]));
    used_value_inner_radii_px(el, border[2], border[3], in, radii);
    for (int k = 0; k < 4; k++) {
        edge->rect[k] = display_px(box[k]);
        edge->radii[k][0] = display_px(radii[k][0]);
        edge->radii[k][1] = display_px(radii[k][1]);
    }
}

static void bp_image_mark(BpState *st, lxb_dom_element_t *el, uint32_t bitmap, uint32_t w, uint32_t h,
                          ImageOrientation orientation)
{
    const bool swap = orientation >= IMAGE_ORIENTATION_LEFT_TOP;
    const double own[2] = { swap ? h : w, swap ? w : h };
    const DisplayState prior = st->out->state;
    DisplayRRect edge;
    DisplayMark m;
    CssPx obj[4];

    memset(&m, 0, sizeof m);
    m.kind = DISPLAY_MARK_IMAGE;
    m.whole_px = 1;
    bp_object_box(st, el, own, obj, &edge);
    for (int k = 0; k < 4; k++) m.rect[k] = display_px(obj[k]);
    /* THE PIXELS ENTER THE LIST BEFORE THE MARK THAT NAMES THEM, which is the order core/paint/display_list.h
       forces and the only one that works: `display_list_add_bitmap` ANSWERS the index, so a mark built first
       would carry a promise about a bitmap that had not arrived, and `display_list_append` asserts against
       exactly that. */
    m.image.bitmap = bitmap;
    m.image.orientation = orientation;
    m.image.filter = bp_image_filter(el);
    display_list_narrow_clip(st->out, &edge);
    display_list_append(st->out, &m);
    (void)display_list_set_state(st->out, prior);
}

static void bp_composite_content_box(BpState *st, lxb_dom_element_t *el, const uint8_t *rgba, uint32_t w,
                                     uint32_t h, ImageOrientation orientation)
{
    bp_image_mark(st, el, display_list_add_bitmap(st->out, rgba, w, h, (size_t)w * (size_t)h * 4), w, h,
                  orientation);
}

/* The image data of `el`, an `img` or an Image Button: core/image/bitmap_image.h's record (owned), or JS_UNDEFINED
   when it has none to composite. */
static JSValue bp_image_record(JSContext *ctx, lxb_dom_element_t *el)
{
    return lxb_html_tree_node_is(lxb_dom_interface_node(el), LXB_TAG_IMG) ? html_image_bitmap(ctx, el)
                                                                          : image_input_bitmap(ctx, el);
}

/* The orientation `el`'s image is drawn with: css-images-3 §5.1 "Orienting an Image on the Page: the
   image-orientation property"'s `from-image` or `none`, as the image record forces it. */
static ImageOrientation bp_image_orientation(JSContext *ctx, lxb_dom_element_t *el, JSValueConst img)
{
    return bitmap_image_drawn_orientation(ctx, img, !css_computed_keyword_is(el, "image-orientation",
                                                                             CSS_KEYWORD_NONE));
}

/* SVG image `img` as the marks of its document in `el`'s object rectangle. False where it lays none. */
static bool bp_svg_image(BpState *st, lxb_dom_element_t *el, JSValueConst img)
{
    const ImageNaturalSize natural = svg_image_natural_size(st->ctx, img);
    const double zoom = css_effective_zoom(el);
    ImageNaturalSize scaled = natural;
    const DisplayState prior = st->out->state;
    const bool none[2] = { false, false };
    const double content[2] = { used_value_content_px(el, false).px, used_value_content_px(el, true).px };
    DisplayRRect edge;
    double own[2];
    CssPx obj[4];
    size_t marks;

    scaled.width *= zoom;
    scaled.height *= zoom;
    image_concrete_size(&scaled, none, content, content, own);
    bp_object_box(st, el, own, obj, &edge);
    if (!(obj[2].px > 0) || !(obj[3].px > 0)) return false;
    display_list_narrow_clip(st->out, &edge);
    marks = svg_paint_image(svg_image_root(st->ctx, img), &natural, zoom, obj, st->out);
    (void)display_list_set_state(st->out, prior);
    return marks > 0;
}

/* An image's ink: its decoded frame, or, before its first decode in this flow, a slot of its natural size that
   box_paint_ready fills once the decode has run at the rest unit. A decode that produced no frame lays no mark. */
static void bp_composite_image(BpState *st, lxb_dom_element_t *el)
{
    JSValue img = bp_image_record(st->ctx, el);
    const uint8_t *rgba = NULL;
    uint32_t w = 0, h = 0;

    if (JS_IsUndefined(img)) {
        bp_decline(st, BOX_PAINT_DECLINE_NO_REPLACED_CONTENT);
        return;
    }
    if (svg_image_is(st->ctx, img)) {
        if (!bp_svg_image(st, el, img)) bp_decline(st, BOX_PAINT_DECLINE_NO_REPLACED_CONTENT);
    } else if (bitmap_image_frame(st->ctx, img, &rgba, &w, &h)) {
        if (rgba != NULL) bp_composite_content_box(st, el, rgba, w, h, bp_image_orientation(st->ctx, el, img));
        else bp_decline(st, BOX_PAINT_DECLINE_NO_REPLACED_CONTENT);
    } else {
        bitmap_image_size(st->ctx, img, &w, &h);
        bp_image_mark(st, el, bp_pend(st, el, w, h, false, NULL), w, h, bp_image_orientation(st->ctx, el, img));
    }
    JS_FreeValue(st->ctx, img);
}

/* HTML §15.4.2 "Images"' first rule — "If the element represents an image, the user agent is expected to treat
 * the element as a replaced element and render the image according to the rules for doing so defined in CSS" —
 * for an `img`, and for an `input` in HTML §4.10.5.1.19 "Image Button state (type=image)".
 * An element with no image data (no request, no reply, `broken`) lays no mark, which is a document's or a server's
 * doing and never an abort. The brand test is `bp_replaced_content`'s dispatch.
 * Named residual. Not covered: an Image Button's rule 5 button content, the alt text. Next diff builds: the
 * text_run measure over a supplied string that rule 5's size needs, then a glyph run here. Absence shows as: an
 * Image Button with an alt attribute and no image laying no ink inside its box. */
static bool bp_replaced_image(BpState *st, lxb_dom_element_t *el)
{
    bp_composite_image(st, el);
    return true;
}

/* HTML §15.4.1 "Embedded content": "the contents of such elements are the element's bitmap, if any, or else a transparent
 * black bitmap with the same natural dimensions as the element", which composites nothing: a canvas in context mode none,
 * and one whose bitmap is clear. The mark's slot is filled where the operations recorded on the bitmap are painted
 * (bp_paint_pending), so a canvas that is not on the page is painted for nobody. The origin-clean flag restricts what the
 * page may read back and not what the user agent composites. */
static bool bp_replaced_canvas(BpState *st, lxb_dom_element_t *el)
{
    JSValue wrapper = element_wrap(st->ctx, el);
    CanvasBitmap bm;

    if (!JS_IsNull(wrapper) && canvas_bitmap_get(st->ctx, wrapper, &bm) && canvas_bitmap_is_backed(&bm) &&
        (!bm.painted || bm.premultiplied != NULL || bm.opaque))
        bp_image_mark(st, el, bp_pend(st, el, bm.width, bm.height, true, NULL), bm.width, bm.height, IMAGE_ORIENTATION_TOP_LEFT);
    else
        bp_decline(st, BOX_PAINT_DECLINE_NO_REPLACED_CONTENT);
    JS_FreeValue(st->ctx, wrapper);
    return true;
}

/* HTML §15.4.1 "Embedded content": "The iframe element is expected to be treated as a replaced element", its
 * contents its content navigable's rendering. The mark names that navigable (its active document is resolved at
 * the composite, so a child that navigates shows its new document without this paint running again) in the content
 * box, clipped to the content edge's curve (css-backgrounds-3 §4.3 "Corner Clipping"); the composite reads the
 * child's own frame, or, for a child a peer instance paints, the zone composes the child's picture there. An iframe with no content navigable in this flow (removed, or never connected to a document
 * with a browsing context) represents nothing. */
static bool bp_replaced_iframe(BpState *st, lxb_dom_element_t *el)
{
    JSValue wrapper = element_wrap(st->ctx, el), proxy;
    DisplayMark mark;
    CssPx rect[4];

    if (JS_IsNull(wrapper) || !iframe_has_navigable(st->ctx, wrapper)) {
        JS_FreeValue(st->ctx, wrapper);
        bp_decline(st, BOX_PAINT_DECLINE_NO_REPLACED_CONTENT);
        return true;
    }
    proxy = iframe_navigable(st->ctx, wrapper);
    JS_FreeValue(st->ctx, wrapper);
    DCHECK(window_proxy_is(proxy), "an iframe with a content navigable answered no WindowProxy for it");
    memset(&mark, 0, sizeof mark);   /* a published frame writes its marks by value, padding included */
    mark.kind = DISPLAY_MARK_SURFACE;
    mark.surface = window_proxy_navigable_document(proxy);
    JS_FreeValue(st->ctx, proxy);
    element_view_bounding_box_served_px(bp_frame(st), el, rect, BP_ASKER);
    for (int i = 0; i < 4; i++) mark.rect[i] = display_px(rect[i]);
    bp_radii(el, rect, &mark);
    bp_clip_to_area(el, rect, 2, &mark);
    display_list_append(st->out, &mark);
    return true;
}

/* An ellipse in the box (`x`, `y`, `w`, `h`) as four cubic curves, whose control points stand 4(√2-1)/3 of a radius out. */
static void bp_ellipse_path(RasterPath *p, double x, double y, double w, double h)
{
    const double rx = w / 2, ry = h / 2, cx = x + rx, cy = y + ry, k = 0.5522847498307936;

    raster_path_move_to(p, cx + rx, cy);
    raster_path_bezier_curve_to(p, cx + rx, cy + k * ry, cx + k * rx, cy + ry, cx, cy + ry);
    raster_path_bezier_curve_to(p, cx - k * rx, cy + ry, cx - rx, cy + k * ry, cx - rx, cy);
    raster_path_bezier_curve_to(p, cx - rx, cy - k * ry, cx - k * rx, cy - ry, cx, cy - ry);
    raster_path_bezier_curve_to(p, cx + k * rx, cy - ry, cx + rx, cy - k * ry, cx + rx, cy);
    raster_path_close_path(p);
}

/* The image of ::marker record `marker` at `left`, on the baseline at `baseline`. */
static void bp_marker_image(BpState *st, lxb_dom_element_t *marker, const ListMarkerImage *image, CssPx left, CssPx baseline)
{
    JSContext *realm = document_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(marker)->owner_document));
    JSValue img = style_image_bitmap(realm, image->url);
    uint32_t w = 0, h = 0;
    DisplayMark m;

    if (!JS_IsObject(img)) {
        bp_decline(st, BOX_PAINT_DECLINE_NO_REPLACED_CONTENT);
    } else if (svg_image_is(st->ctx, img)) {
        const CssPx box[4] = { left, css_px_sub(baseline, image->height), image->width, image->height };
        ImageNaturalSize natural = svg_image_natural_size(st->ctx, img);

        svg_paint_image(svg_image_root(st->ctx, img), &natural, css_effective_zoom(marker), box, st->out);
    } else {
        memset(&m, 0, sizeof m);
        m.kind = DISPLAY_MARK_IMAGE;
        m.whole_px = 1;
        bitmap_image_size(st->ctx, img, &w, &h);
        m.image.orientation = bitmap_image_drawn_orientation(
            st->ctx, img, !css_computed_keyword_is(marker, "image-orientation", CSS_KEYWORD_NONE));
        m.image.filter = bp_image_filter(marker);
        m.rect[0] = display_px(left);
        m.rect[1] = display_px(css_px_sub(baseline, image->height));
        m.rect[2] = display_px(image->width);
        m.rect[3] = display_px(image->height);
        if (bp_style_bitmap(st, pseudo_element_from(marker)->originating, image->url, img, w, h, &m.image.bitmap))
            display_list_append(st->out, &m);
    }
    JS_FreeValue(st->ctx, img);
}

/* The symbol of ::marker record `marker`, whose box runs from `left` to `right` with its text's baseline at `baseline`
   (Blink's TextFragmentPainter::PaintSymbol and list_marker.h's symbol box): on whole pixels, in the marker's colour; a circle
   is stroked one pixel wide, and a disclosure triangle points down or to the line's end. */
static bool bp_marker_symbol(BpState *st, lxb_dom_element_t *marker, CssPx left, CssPx right, CssPx baseline)
{
    static const double DOWN[3][2] = { { 0, 0.07 }, { 0.5, 0.93 }, { 1, 0.07 } };
    static const double ASIDE[3][2] = { { 0, 0 }, { 0.86, 0.5 }, { 0, 1 } };
    const ListMarkerSymbol symbol = list_marker_symbol(marker);
    const ListMarkerSymbolBox b = list_marker_symbol_box(marker);
    const bool rtl = css_computed_keyword_is(marker, "direction", CSS_KEYWORD_RTL);
    CssPx at = rtl ? css_px_sub(right, css_px_add(b.start, b.size)) : css_px_add(left, b.start);
    double x = floor(at.px + 0.5), y = floor(baseline.px - b.above.px + 0.5);
    double w = floor(at.px + b.size.px + 0.5) - x, h = floor(baseline.px - b.above.px + b.size.px + 0.5) - y;
    DisplayPath dp;
    DisplayMark m;
    RasterPath p;

    if (bp_hidden(st, marker)) return true;
    memset(&m, 0, sizeof m);
    if (!css_used_color(marker, "-webkit-text-fill-color", &m.color)) return false;
    m.kind = symbol == LIST_MARKER_SYMBOL_SQUARE ? DISPLAY_MARK_FILL_RECT : DISPLAY_MARK_PATH;
    m.rect[0] = display_px(css_px(x - 1));
    m.rect[1] = display_px(css_px(y - 1));
    m.rect[2] = display_px(css_px(w + 2));
    m.rect[3] = display_px(css_px(h + 2));
    if (symbol == LIST_MARKER_SYMBOL_SQUARE) {
        m.rect[0] = display_px(css_px(x));
        m.rect[1] = display_px(css_px(y));
        m.rect[2] = display_px(css_px(w));
        m.rect[3] = display_px(css_px(h));
        display_list_append(st->out, &m);
        return true;
    }
    raster_path_init(&p);
    if (symbol == LIST_MARKER_SYMBOL_DISC || symbol == LIST_MARKER_SYMBOL_CIRCLE) {
        bp_ellipse_path(&p, x, y, w, h);
    } else {
        for (int i = 0; i < 3; i++) {
            const double *v = symbol == LIST_MARKER_SYMBOL_DISCLOSURE_OPEN ? DOWN[i] : ASIDE[i];
            /* Blink's GetCanonicalDisclosurePath is over the box before it is snapped to pixels. */
            double px = at.px + b.size.px * (rtl ? 1 - v[0] : v[0]), py = baseline.px - b.above.px + b.size.px * v[1];

            if (i == 0) raster_path_move_to(&p, px, py);
            else raster_path_line_to(&p, px, py);
        }
        raster_path_close_path(&p);
    }
    memset(&dp, 0, sizeof dp);
    dp.v = p.v;
    dp.ops = (uint32_t)p.n;
    dp.m[0] = dp.m[3] = 1;
    dp.stroke = symbol == LIST_MARKER_SYMBOL_CIRCLE;
    dp.width = 1;
    dp.miter_limit = 4;
    dp.fill_rule = RASTER_FILL_NONZERO;
    m.path = display_list_add_path(st->out, &dp);
    display_list_append(st->out, &m);
    raster_path_free(&p);
    return true;
}

/* CSS 2.1 §E.2 "Painting order"'s TWO "the replaced content, atomically" ITEMS, WHICH ARE ONE PRODUCER UNDER
 * TWO STEPS — its step 7.1, "If the element is a block-level replaced element, then: the replaced content,
 * atomically", and the third arm of its step 7.2.1 item 4, "For inline-level replaced elements: the replaced
 * content, atomically".
 *
 * WHY ONE PRODUCER. core/paint/paint_order.c's `po_offer_content` asks `po_is_inline_level` ONCE and sends the
 * box to `PAINT_STEP_REPLACED_CONTENT` or to `PAINT_STEP_LINE_BOXES` on the answer, so the two items PARTITION
 * the replaced elements and cannot both reach one box. What each of them wants is the same rectangle over the
 * same operand, which is why this is one function with two callers — the shape `bp_background_color_at`
 * already has for three items of §E.2.
 * THIS FUNCTION'S HEADER USED TO SAY THE BLOCK-LEVEL ITEM WAS "a `used_value_content_px` and a rectangle away
 * and is deliberately not done here: it is offered through a different step, it is reached for a different
 * set of boxes, and a producer written at both at once would have one failure with two possible causes". That
 * was right about the ORDER and this diff is the next one it described: the inline item landed alone and was
 * exercised, and the block-level item is now that producer reached from a second arm.
 *
 * "ATOMICALLY" IS DISCHARGED BY THE MARK BEING ONE MARK. §E.2 gives the replaced content as a single item of
 * its sub-list and core/paint/paint_order.h's own paragraph reads that as making the box a UNIT; a
 * `DISPLAY_MARK_IMAGE` is one mark carrying one rectangle and one bitmap, so there is no interior for another
 * step's ink to land inside and nothing here has to arrange that.
 *
 * THE DISPATCH IS ON WHAT THE ELEMENT REPRESENTS, AND IT IS THE WHOLE OF THIS FUNCTION'S JOB. "The replaced
 * content" is a different thing for each replaced element and HTML states each one separately — §15.4.2
 * "Images"' first rule for an `img`, §15.4.1 "Embedded content"'s canvas sentence for a `canvas` — so a
 * producer that asked ONE of them for every box would be reading the wrong resource. WHAT USED TO BE HERE DID
 * EXACTLY THAT: it called `html_image_bitmap` for every box `replaced_element_of(el).replaced` answered
 * true for, and that entry's FIRST act is a DCHECK that its element is an HTML `img` — so an inline-level
 * `<canvas>`, `<iframe>`, `<video>` or `<embed>` on a line ABORTED THE PAINT, in a dev build, on markup the
 * DOCUMENT chose. That is CLAUDE.md's line between what may be asserted and what must be dispatched, arriving
 * at a caller rather than at the assert: the contract inside `html_image_bitmap` is sound and it was
 * the CALL that had no right to be made.
 *
 * THE TAIL IS A GUARD AND NOT A GAP. The set of elements that reach here is core/layout/replaced_element.c's
 * `replaced_element_of`, a closed list of HTML tags plus the outermost `svg` — an `audio`, an `object`
 * and every `input` but §4.10.5.1.19's image button answer `rep_not` there — so the seven arms above are
 * total at this revision and an eighth is that component gaining a row. The crash therefore names THAT file, because the remedy is an arm here written
 * against whatever sentence made the new element replaced.
 *
 * IT RETURNS TRUE ON A REFUSAL, which is this file's own convention and is worth saying because the opposite
 * reading is available: a `false` return here means AN OPERAND THIS PAINTER COULD NOT COMPUTE, which stops
 * the walk and keeps the prefix, and an image nobody fetched is not that — it is a box that contributed no
 * ink, exactly as a `background-color: transparent` does.
 *
 * Named residual. Not covered: a `video`'s poster frame or frame of video (HTML §15.4.1 "Embedded content")
 * and an `embed`'s plugin. Next diff builds the `video` arm: its `poster` names an image fetched as an `img`'s
 * is. Absence shows as: such an element painting its border and background and nothing inside, its offer
 * declined `BOX_PAINT_DECLINE_UNBUILT_REPLACED`. */
static bool bp_replaced_content(BpState *st, lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    CssPx rect[4];

    DCHECK(replaced_element_of(el).replaced,
           "CSS 2.1 §E.2 \"Painting order\"'s replaced content was asked of an element core/layout/"
           "replaced_element.h does not call replaced. Both of §E.2's two items open with the word REPLACED, "
           "and both of this function's callers test it — core/paint/paint_order.c for step 7.1 and the "
           "step 7.2.1 enumeration for item 4's third arm — so an element here is those two tests and that "
           "component having come apart");
    /* An svg's own shapes answer for themselves (core/paint/svg_paint.c), one of them visible in a hidden svg. */
    if (n->ns != LXB_NS_SVG && bp_hidden(st, el)) return true;
    if (pseudo_element_from(el) != NULL) {   /* an inside marker drawn as a symbol, whose box lies on the baseline */
        ListMarkerImage image;
        CssPx right, bottom;

        element_view_bounding_box_served_px(bp_frame(st), el, rect, BP_ASKER);
        right = css_px_add(rect[0], rect[2]);
        bottom = css_px_add(rect[1], rect[3]);
        if (!list_marker_image(el, &image)) return bp_marker_symbol(st, el, rect[0], right, bottom);
        bp_marker_image(st, el, &image,
                        css_computed_keyword_is(el, "direction", CSS_KEYWORD_RTL) ? css_px_sub(right, image.width) : rect[0], bottom);
        free(image.url);
        return true;
    }
    if (lxb_html_tree_node_is(n, LXB_TAG_IMG)) return bp_replaced_image(st, el);
    if (lxb_html_tree_node_is(n, LXB_TAG_CANVAS)) return bp_replaced_canvas(st, el);
    if (lxb_html_tree_node_is(n, LXB_TAG_INPUT)) return bp_replaced_image(st, el);
    if (lxb_html_tree_node_is(n, LXB_TAG_IFRAME)) return bp_replaced_iframe(st, el);
    /* The two that represent nothing this agent can composite (the residual above). They are spelled out rather
       than folded into the tail so that the tail stays a statement about `replaced_element_of` growing a row. */
    if (lxb_html_tree_node_is(n, LXB_TAG_VIDEO) || lxb_html_tree_node_is(n, LXB_TAG_EMBED)) {
        bp_decline(st, BOX_PAINT_DECLINE_UNBUILT_REPLACED);
        return true;
    }
    /* An outermost `svg` (SVG 2 §8.12): its content is SVG's own rendering model, core/paint/svg_paint.h's. */
    if (n->ns == LXB_NS_SVG) {
        const double own[2] = { used_value_content_px(el, false).px, used_value_content_px(el, true).px };
        const DisplayState prior = st->out->state;
        DisplayRRect edge;
        CssPx box[4], unused[4];

        bp_content_box_origin(st, el, &box[0], &box[1]);
        box[2] = used_value_content_px(el, false);
        box[3] = used_value_content_px(el, true);
        if (scroll_container_content_clip_is(el)) {
            bp_object_box(st, el, own, unused, &edge);
            display_list_narrow_clip(st->out, &edge);
        }
        if (svg_paint_outermost(el, box, st->out) == 0) bp_decline(st, BOX_PAINT_DECLINE_NO_REPLACED_CONTENT);
        (void)display_list_set_state(st->out, prior);
        return true;
    }
    DFAIL("CSS 2.1 §E.2 \"Painting order\"'s \"the replaced content, atomically\" was offered for an element "
          "this painter has no arm for. The arms here are the closed list core/layout/replaced_element.c's "
          "`replaced_element_of` answers `replaced` for — `img`, `canvas`, an Image Button `input`, `iframe`, "
          "`video`, `embed` and the outermost `svg` — so "
          "reaching this line means THAT file gained a row and this one did not. BUILD the arm here, against "
          "the sentence that made the new element replaced: HTML §15.4.1 \"Embedded content\" states one per "
          "element and names what each one's contents ARE, which is the operand the arm needs");
    /* THE RELEASE ARM LAYS NO INK AND THAT IS A COMPLETE ANSWER RATHER THAN A SILENT FAILURE, which is worth
       stating because CLAUDE.md rates a `DFAIL` whose release arm returns successfully as a hazard. It is one
       where the next component is handed a state it will not test for, and there is no next component here: a
       replaced element that composites nothing is exactly what the three arms above already are, and what a
       release build then paints is that box's chrome without its content. Returning FALSE instead would stop
       the walk and lose every later box's ink for one element this painter has not been taught yet.
       AND IT SAYS SO IN THE CENSUS, which is what stops a compiled-out crash from becoming a silent zero. A
       release build reaching this line paints that box's chrome without its content, exactly as the three
       tags above do, so it states the SAME reason they state rather than leaving the offer
       `BOX_PAINT_SILENT` — which would report a box this engine cannot paint as a box with nothing to
       paint. */
    bp_decline(st, BOX_PAINT_DECLINE_UNBUILT_REPLACED);
    return true;
}

/* THE OFFER TAIL, DECLARED HERE BECAUSE CSS 2.1 §E.2's STEP 7.2.1 MAKES AN OFFER OF ITS OWN. `bp_step_7_2_1`
   below counts a sub-offer for an inline-level replaced element — the argument is at that site — and an offer
   this component counts is an offer this component owes an outcome for, so the enumeration reaches the same
   tail `bp_visit` does rather than a second one. See the definition for the four outcomes and their order. */
static bool bp_offer_done(BpState *st, PaintStep step, size_t marks_before, bool ok);
static void bp_scrolled_content_origin(const BpState *st, lxb_dom_element_t *el, CssPx *x, CssPx *y);

/* ---- CSS 2.1 §E.2's STEP 7.2.1 — THE BOXES IN A LINE BOX, AND THE MARKS EACH OF THEM LAYS ------------------ */

/* ONE CHARACTER, LAID AS A MARK. `origin_x` and `origin_y` are where the box holding this formatting context
   has its CONTENT BOX ORIGIN in CSSOM VIEW §6 "Extensions to the Element Interface"' CLIENT COORDINATES, and
   core/layout/line_box.h reports each character as an offset from exactly that corner — so the composition is
   one addition per axis and never a second derivation.
   The colour is read from the character's own element, not from the box that establishes the
   context. CSS 2.1 §14.1 "Foreground color: the 'color' property" makes `color` "the foreground color of an
   element's text content" and it is an INHERITED property, so `<p>plain <b style="color:red">red</b></p>` is
   one formatting context whose characters have two colours. `LineBoxGlyph.style` is the inline box each character is in for precisely this reason. */
/* The picture a colour font has of `g`, whose own mark would be `of`, laid as an image; false where it has none. Skia places a pen
   at the nearest quarter of a pixel along the line and the nearest pixel across it, and enlarges what it has of a glyph past 256
   pixels wide, which 200 of an em stand for here.
   Named residual. Not covered: a picture drawn at the size a transform gives it, and its shadow. Next diff builds: the glyph mark
   itself drawn as a picture by the raster, which knows the scale. Absence shows as: an emoji under `scale(3)` blurred where
   Chrome's is sharp, and no shadow of one. */
static bool bp_glyph_picture(BpState *st, const LineBoxGlyph *g, const DisplayMark *of)
{
    size_t len, n;
    unsigned index;
    const uint8_t *font = font_data_pictures(g->face, &len, &index);
    const double x = of->glyph.origin_x.px + 0.125, y = floor(of->glyph.origin_y.px + 0.5), left = floor(x);
    const double large = fmax(1.0, of->glyph.em.px / 200.0);
    uint32_t picture, place = (uint32_t)((x - left) * 4.0) | (g->synthesis.italic ? 4 : 0);
    ImageHostGlyph p;
    DisplayMark m;
    uint8_t *rgba;

    if (font == NULL || !((float)of->glyph.em.px > 0)) return false;
    picture = image_host_glyph(g->face, font, len, index, g->glyph, (float)(of->glyph.em.px / large), place, &p);
    if (picture == 0) return false;
    thread_work_charge(THREAD_WORK_IMAGE_MADE, p.work);
    n = (size_t)p.width * p.height * 4;
    rgba = lexbor_malloc(n);
    CHECK(rgba != NULL, "out of memory drawing a glyph's picture");
    image_host_glyph_draw(picture, (uint32_t)lround(of->color.a * 255.0), rgba, n);
    memset(&m, 0, sizeof m);
    m.kind = DISPLAY_MARK_IMAGE;
    m.rect[0] = (DisplayPx){ left + p.left * large, of->glyph.origin_x.env };
    m.rect[1] = (DisplayPx){ y + p.top * large, of->glyph.origin_y.env };
    m.rect[2] = display_px(css_px(p.width * large));
    m.rect[3] = display_px(css_px(p.height * large));
    m.image.bitmap = display_list_add_bitmap(st->out, rgba, p.width, p.height, n);
    m.image.orientation = IMAGE_ORIENTATION_TOP_LEFT;
    m.image.filter = large > 1.0 ? DISPLAY_IMAGE_FILTER_LINEAR : DISPLAY_IMAGE_FILTER_NEAREST;
    display_list_append(st->out, &m);
    lexbor_free(rgba);
    return true;
}

/* One glyph, or one shadow of it. */
static bool bp_glyph(BpState *st, const LineBoxGlyph *g, CssPx origin_x, CssPx origin_y, const CssShadow *shadow)
{
    DisplayMark mark;

    memset(&mark, 0, sizeof mark);   /* a published frame writes its marks by value, padding included */
    mark.kind = DISPLAY_MARK_GLYPH;
    mark.glyph.glyph = g->glyph;
    mark.glyph.face = g->face;
    mark.glyph.synthesis = g->synthesis;
    mark.glyph.origin_x = display_px_sum(origin_x, g->origin_x);
    mark.glyph.origin_y = display_px_sum(origin_y, g->baseline_y);
    mark.glyph.em = display_px(g->font_size);
    if (shadow != NULL) {
        if (shadow->color.a == 0.0) return true;
        mark.glyph.origin_x.px += shadow->x;
        mark.glyph.origin_y.px += shadow->y;
        mark.blur = (DisplayPx){ shadow->blur, mark.glyph.em.env };
        mark.color = shadow->color;
        display_list_append(st->out, &mark);
        return true;
    }
    /* CSSOM §9 puts `color` in its unconditional used-value list, so this is a question that entry answers
       rather than one it crashes on; a FALSE is this engine having no used colour for the property at all, and
       its own crash at the site says which absence that is. It is the same read `bp_border` makes for each of
       CSS 2.1 §8.5's four, one property over. */
    if (!st->selected && control_text_is_placeholder(g->style) &&
        css_computed_color(g->style, "-webkit-text-fill-color").currentcolor)
        mark.color = css_color_make(CSS_COLOR_SPACE_SRGB, 0x75 / 255.0, 0x75 / 255.0, 0x75 / 255.0, 1, 0, true);
    else if (st->selected) mark.color = css_color_make(CSS_COLOR_SPACE_SRGB, 1, 1, 1, 1, 0, true);
    else if (!css_used_color(g->style, "-webkit-text-fill-color", &mark.color)) return false;
    if (!bp_glyph_picture(st, g, &mark)) display_list_append(st->out, &mark);
    return true;
}

/* CSS 2.1 §E.2's STEP 7.2.1 ITEMS 1 AND 3 FOR ONE INLINE BOX — "background color of element" and "border of
 * element", laid ONCE PER FRAGMENT.
 *
 * ONE MARK PER FRAGMENT AND NOT ONE PER BOX, WHICH IS THE WHOLE DIFFERENCE FROM EVERY OTHER CALLER OF THESE
 * TWO MARKS. CSS 2.2 §9.4.2 "Inline formatting contexts" SPLITS an inline box across the line boxes it spans,
 * and CSS 2.1 §E.2 says so in its own note — "Some of the boxes may have been generated by line splitting or
 * the Unicode bidirectional algorithm". `element_view_bounding_box_px` answers CSSOM VIEW §6's
 * get-the-bounding-box, which is the UNION of those fragments, so painting a two-line `<span>`'s background
 * there would fill the rectangle spanning BOTH lines INCLUDING the gap between them and including whatever
 * sits to the left of the second line's start. That is ink in a place CSS 2.1 §14.2 "The background" does not
 * put it — WRONG rather than narrow, which is the one thing a painter may not be — so the rectangle comes from
 * §6's `getClientRects()` instead, whose step 3 is "one for each box fragment" and which
 * core/layout/line_box.h answers as `LineBoxFragment` in that section's own words.
 *
 * THE FRAME IS THE ESTABLISHING CONTAINER'S CONTENT BOX AND IS ASKED FOR HERE RATHER THAN PASSED IN, and that
 * is a correctness requirement and not a convenience. `LineBoxFragment` is measured from the content box origin
 * of the block container `line_box_inline_fragments` reports, and that entry states it "ADDS that origin to the
 * coordinates it measures inside the box" for CSS 2.2 §9.2.1.1's anonymous block boxes — so a fragment is
 * already in the CONTAINER's frame, while a glyph is in the ANONYMOUS BOX's and its caller adds that box's own
 * offset. The two frames differ by exactly that offset, so taking the glyph caller's origin here would move
 * every fragment of a MIXED container by one anonymous box's position.
 *
 * THE GEOMETRY IS ASKED FOR ONLY WHERE THERE IS A MARK TO PUT IN IT, which is the same rule
 * core/layout/scrolling_area.c states for its origin read: `line_box_inline_fragments` ABORTS for the writing
 * modes and box types it does not place, so asking it about a box that lays no ink would raise a crash at an
 * element this walk has nothing to draw for. */
static bool bp_inline_box_marks(BpState *st, lxb_dom_element_t *el)
{
    lxb_dom_element_t *establishing = NULL;
    LineBoxFragment *frag = NULL;
    CssColor color;
    char *shadow;
    CssPx width[4], shift[2], ox, oy;
    size_t n, i;
    int side;
    bool ink = false, ok = true;

    /* A `br`'s or `wbr`'s own box properties reach nothing (core/layout/text_run.h's phrasing breaks). */
    if (phrasing_break_of(el) != PHRASING_BREAK_NONE) {
        bp_decline(st, BOX_PAINT_DECLINE_NO_BORDER_AREA);
        return true;
    }
    if (bp_hidden(st, el)) return true;
    if (!css_used_color(el, "background-color", &color)) return false;
    if (color.a != 0.0) ink = true;
    shadow = css_computed_value(el, "box-shadow");
    if (!css_shadow_is_none(shadow)) ink = true;
    free(shadow);
    used_value_border_widths_px(el, width);
    for (side = 0; side < 4; side++)
        if (width[side].px != 0.0) ink = true;
    /* BOTH REASONS, BECAUSE BOTH WERE TESTED HERE AND BOTH WERE EMPTY. This short-circuit stands in for
       CSS 2.1 §E.2's step 7.2.1 items 1 and 3, which the two producers below would otherwise each decline in
       their own words — it exists because the geometry those producers need is a CRASH SURFACE for a box that
       lays no ink, which is the paragraph above. Reporting one reason would under-count whichever of the two
       a reader happened to be asking about. */
    if (!ink) {
        bp_decline(st, BOX_PAINT_DECLINE_TRANSPARENT);
        bp_decline(st, BOX_PAINT_DECLINE_NO_BORDER_AREA);
        return true;
    }

    n = line_box_inline_fragments(el, &establishing, &frag);
    DCHECK(establishing != NULL,
           "core/layout/line_box.h reported an inline box's fragments with no block container to measure them "
           "from — its own contract is that `*establishing` receives that container in both of CSS 2.2 "
           "§9.2.1.1's shapes, so a NULL here is that entry and this caller disagreeing about the frame");
    bp_scrolled_content_origin(st, establishing, &ox, &oy);
    bp_inline_shift(el, establishing, shift);
    ox = css_px_add(ox, shift[0]);
    oy = css_px_add(oy, shift[1]);
    for (i = 0; i < n && ok; i++) {
        CssPx rect[4];

        rect[0] = css_px_add(ox, frag[i].inline_start);
        rect[1] = css_px_add(oy, frag[i].block_start);
        rect[2] = css_px_sub(frag[i].inline_end, frag[i].inline_start);
        rect[3] = css_px_sub(frag[i].block_end, frag[i].block_start);
        ok = bp_shadows(st, el, rect, false) && bp_background_color_at(st, el, rect, false) &&
             bp_shadows(st, el, rect, true) && bp_border_at(st, el, rect);
    }
    layout_job_scratch_free(frag);
    return ok;
}

/* WHAT ONE RUN'S ENUMERATION CARRIES ACROSS ITS DEPTHS — core/layout/line_box.c's `LbRun` for the PAINT side
 * of the same walk. The FILL and this walk are two readings of ONE formatting context, which is what
 * `bp_context_step_7_2_1`'s cursor assert is about, so the members are that walk's: the characters, how many of
 * them have been laid, the run's exclusive end and whether it has been met.
 * IT IS A STRUCT AND NOT FOUR MORE PARAMETERS because every one of them is threaded through a recursion whose
 * depth is the inline box nesting, and a member one recursive call forwarded differently from another is two
 * enumerations of one run with nothing saying so — which is the defect the paragraph on `r->end` below records
 * this walk actually having had. */
typedef struct {
    const LineBoxGlyph *g;     /* the characters core/layout/line_box.h placed on this context's lines */
    size_t n;                  /* how many of them there are */
    size_t cursor;             /* how many this walk has laid — ONE monotone pass, interleaved with the boxes */
    lxb_dom_node_t *end;       /* §9.2.1.1's next in-flow block-level box: the run's EXCLUSIVE end */
    bool past_end;             /* whether the walk has met it, AT ANY DEPTH */
    bool mute;                 /* the walk is in a box another offer lays, and only counts its characters */
    CssPx origin_x, origin_y;  /* the CONTENT BOX ORIGIN of the box holding this context, in CLIENT coords, moved by the
                                  translation of the inline boxes the walk is in (bp_inline_shift) */
    CssPx content_x, content_y;   /* that origin unmoved */
    lxb_dom_element_t *style;  /* the establishing box, its run and the width its lines were filled at */
    BlockFlowRun run;
    LineBoxAvailableWidth avail;
    lxb_dom_element_t *const *hidden;   /* the atomic inlines a cut line leaves out (line_box.h's LineBoxText) */
    size_t hidden_n;
} BpRun;

static bool bp_cut_off(const BpRun *r, const lxb_dom_element_t *box)
{
    for (size_t i = 0; i < r->hidden_n; i++)
        if (r->hidden[i] == box) return true;
    return false;
}

/* Decorating box `a`'s `line` over the run's glyphs [from, to), once for each line box they are on, or one shadow of it. */
static bool bp_decoration(BpState *st, const BpRun *r, lxb_dom_element_t *a, size_t from, size_t to, TextDecorationLine line,
                          const CssShadow *shadow)
{
    while (from < to) {
        const LineBoxGlyph *g = &r->g[from];
        TextDecorationSpan span = { .g = g, .x0 = g->left, .x1 = g->right, .origin_x = r->origin_x, .origin_y = r->origin_y };

        for (; from < to && r->g[from].line == g->line; from++, span.n++) {
            if (r->g[from].left.px < span.x0.px) span.x0 = r->g[from].left;
            if (r->g[from].right.px > span.x1.px) span.x1 = r->g[from].right;
        }
        span.x0 = css_px_add(r->origin_x, span.x0);
        span.x1 = css_px_add(r->origin_x, span.x1);
        span.baseline = css_px_add(r->origin_y, line_box_text_baseline(r->style, r->run, r->avail, g->line, a));
        /* The text's line-over edge is its own face's rounded ascent above its baseline. */
        span.line_over = css_px_sub(css_px_add(r->origin_y, g->baseline_y),
                                    css_px(round(font_metrics_ascent_em(g->face) * css_font_size_px(g->style).px)));
        if (!text_decoration_paint(st->out, a, line, &span, shadow)) return false;
    }
    return true;
}

/* Whether decorations stop propagating at `a`: css-text-decor-3 §2's "text decorations are not propagated to any
   out-of-flow descendants, nor to the contents of atomic inline-level descendants". `a`'s own still apply. */
static bool bp_decorations_stop_at(lxb_dom_element_t *a)
{
    CssKeyword p = css_computed_keyword(a, "position");
    char *f = css_computed_value(a, "float");
    bool floated = f != NULL && strcmp(f, "none") != 0;

    free(f);
    return floated || p == CSS_KEYWORD_ABSOLUTE || p == CSS_KEYWORD_FIXED ||
           paint_order_inline_kind(a) == PAINT_INLINE_ATOMIC;
}

/* The decorations every decorating box of `el` lays on glyphs [from, to), its text, or one shadow of them: `el`'s own and
   those propagated to it from its ancestors. CSS 2.1 §E.2's step 7.2.1 item 4 paints underlines and overlines before the
   text and line-through after it, which `after_text` selects. */
static bool bp_decorations(BpState *st, const BpRun *r, lxb_dom_element_t *el, size_t from, size_t to,
                           bool after_text, const CssShadow *shadow)
{
    lxb_dom_element_t *a;

    if (from == to) return true;
    for (a = el; a != NULL; a = css_parent_element(a)) {
        char *line;

        /* css-display-3 §2.5: an element with `display: contents` generates no box, so it decorates nothing and
           the walk goes on to the box its contents are in. */
        if (css_display_is_box(css_computed_display(a), CSS_KEYWORD_CONTENTS)) continue;
        line = css_computed_value(a, "text-decoration-line");
        bool under = line != NULL && strstr(line, "underline") != NULL;
        bool over = line != NULL && strstr(line, "overline") != NULL;
        bool through = line != NULL && strstr(line, "line-through") != NULL;

        free(line);
        if (!after_text && under && !bp_decoration(st, r, a, from, to, TEXT_DECORATION_UNDERLINE, shadow)) return false;
        if (!after_text && over && !bp_decoration(st, r, a, from, to, TEXT_DECORATION_OVERLINE, shadow)) return false;
        if (after_text && through && !bp_decoration(st, r, a, from, to, TEXT_DECORATION_LINE_THROUGH, shadow)) return false;
        if (bp_decorations_stop_at(a)) break;
    }
    return true;
}

/* The text of `parent` on glyphs [from, to) over its underlines and overlines, or one shadow of both. */
static bool bp_text_layer(BpState *st, const BpRun *r, lxb_dom_element_t *parent, size_t from, size_t to,
                          const CssShadow *shadow)
{
    if (!bp_decorations(st, r, parent, from, to, false, shadow)) return false;
    for (size_t i = from; i < to; i++)
        if (!bp_glyph(st, &r->g[i], r->origin_x, r->origin_y, shadow)) return false;
    return true;
}

/* The shadows of `style`'s text (css-text-decor-4 §4 "Text Shadows: the text-shadow property"), OWNED: "the first shadow is on
   top". A selection's text has none. */
static bool bp_text_shadows(BpState *st, lxb_dom_element_t *style, CssShadow **v, size_t *n)
{
    char *text;
    CssColor current;
    bool ok;

    *v = NULL;
    *n = 0;
    if (st->selected) return true;
    text = css_computed_value(style, "text-shadow");
    DCHECK(text != NULL, "text-shadow came back as no value; css-text-decor-4 §4 gives it an initial one");
    ok = css_shadow_is_none(text) || css_used_color(style, "color", &current);
    if (ok && !css_shadow_is_none(text)) *n = css_shadow_used(text, CSS_SHADOW_TEXT, &current, v);
    free(text);
    return ok;
}

static bool bp_text(BpState *st, const BpRun *r, lxb_dom_element_t *parent, lxb_dom_element_t *own, size_t from, size_t to)
{
    CssShadow *shadow;
    size_t n, i;
    bool ok;

    if (from == to) return true;
    ok = bp_text_shadows(st, own, &shadow, &n);
    for (i = n; ok && i > 0; i--) ok = bp_text_layer(st, r, parent, from, to, &shadow[i - 1]);
    ok = ok && bp_text_layer(st, r, parent, from, to, NULL);
    /* Chrome 159.0.8154.112 draws a line-through's shadow with the line, over the text. */
    for (i = n; ok && i > 0; i--) ok = bp_decorations(st, r, parent, from, to, true, &shadow[i - 1]);
    free(shadow);
    return ok && bp_decorations(st, r, parent, from, to, true, NULL);
}

/* CSS 2.1 §E.2's STEP 7.2.1, OVER THE BOXES THAT ARE CHILDREN OF `parent` IN THIS FORMATTING CONTEXT — "For
 * each box that is a child of that element, in that line box, in tree order:" and, for an inline box, its own
 * item 4 recursion, which §E.2 spells "Otherwise, jump to 7.2.1 for that element."
 *
 * `from` IS A POSITION IN `parent`'s OWN BOX-TREE SEQUENCE AND THE RUN'S EXCLUSIVE END IS `r->end`, which is
 * `BlockFlowRun` read as core/layout/block_flow.h defines it and is why the top-level call cannot simply walk
 * every child. §9.2.1.1 puts a MIXED container's inline content in one anonymous block box PER MAXIMAL RUN, so
 * a container's child list holds the boxes of SEVERAL contexts; a walk that took the whole list would lay every
 * inline box's background once per run. The recursion passes the nested box's own FIRST BOX-TREE CHILD, and the
 * end travels in `r` rather than as a second bound because of the paragraph below.
 *
 * THE END IS A FLAG TESTED AT EVERY DEPTH AND NOT A SIBLING BOUND TESTED AT ONE, AND THE BREAK CSS 2.2
 * §9.2.1.1 "Anonymous block boxes" DESCRIBES IS WHY.
 * "When an inline box contains an in-flow block-level box, the inline box (and its inline ancestors within the
 * same line box) is broken around the block-level box …, splitting the inline box into two boxes (even if
 * either side is empty), one on each side of the block-level box(es). The line boxes before the break and after
 * the break are enclosed in anonymous block boxes, and the block-level box becomes a sibling of those anonymous
 * boxes." So the box that ENDS a run is a sibling of the run's box and is STILL a child of the inline box it
 * broke — the end is met at a DEPTH the container's own sequence never visits, and a loop comparing `child`
 * against it at depth 0 alone walks out of the run and into the next one. What that cost, before this was a
 * flag: `<div><a>t<div>x</div><b>B</b></a></div>` had the FIRST run descend into `<a>`, step over the `<div>`
 * that ends it and lay `<b>`'s background — and then the SECOND run, which is where `<b>` actually is, lay it
 * again. `r->past_end` is core/layout/line_box.c's `LbRun` member of the same name, set where `lb_child` sets
 * it and propagated back up the recursion, which is what keeps the FILL and this walk two readings of ONE
 * formatting context rather than two ranges that happen to agree.
 *
 * THE RANGE IS STEPPED OVER core/layout/box_tree.h's SPLICED SEQUENCE AND NOT WITH `->next`, which is
 * css-display-3 §2.5 "Box Generation: the none and contents keywords" and is load-bearing for the cursor
 * assert below rather than cosmetic: the FILL this walk is re-tracing steps the same sequence, so a `contents`
 * child whose children this walk did not reach would leave characters `line_box_text` placed with no box to
 * lay them under, and the two enumerations of one context would differ by exactly that subtree.
 *
 * THE GLYPH CURSOR IS THE SECOND HALF OF THE ENUMERATION AND IS WHY THIS IS ONE WALK AND NOT TWO. §E.2's item 4
 * interleaves BOXES with RUNS OF TEXT — "all the element's in-flow, non-positioned, inline-level children that
 * are in this line box, AND ALL RUNS OF TEXT INSIDE THE ELEMENT that is on this line box, in tree order" — so a
 * nested box's background goes down BETWEEN two of its parent's runs of text, and a walk that laid the boxes
 * and the text in two passes could not place it. `line_box_text` reports the context's characters in CONTENT
 * order, which IS Appendix E §E.1's tree order over the same nodes, so ONE monotone cursor over that array
 * interleaves correctly with this tree walk and no character is measured a second time —
 * core/layout/text_run.h's own rule that "two sums of one line hand a caller a fragment whose left edge and
 * width describe different text".
 *
 * A TEXT NODE IS §9.2.2.1's ANONYMOUS INLINE BOX AND LAYS ONLY ITEM 4. CSS 2.2 §9.2.2.1 "Anonymous inline
 * boxes" makes "any text that is directly contained inside a block container element ... an anonymous inline
 * element", so such a box IS one of the boxes item 7.2.1 enumerates — and CSS 2.2 §9.2.1.1 gives it "the
 * properties of anonymous boxes are inherited from the enclosing non-anonymous box … Non-inherited properties
 * have their initial value", of which `background-color` and `border-style` are two. Its items 1 and 3 are
 * therefore derivably no ink, which is why the walk lays its text and asks for no geometry: an anonymous box
 * has no element for `element_view_bounding_box_px` to be asked about.
 *
 * EVERY ELEMENT CHILD IS DESCENDED INTO AND ONLY A NON-ATOMIC INLINE BOX GETS MARKS, which is two rules and
 * not one loose one. The MARKS are item 7.2.1's and are stated over the boxes item 4 names — "in-flow,
 * non-positioned, inline-level" — so `paint_order_inline_kind` decides them. The DESCENT is about the glyph
 * cursor: a character whose box this walk stepped over would leave the cursor standing on it, and every later
 * character of the context would be laid at the wrong point in the sequence. Descending into a box that lays
 * no marks therefore keeps the CHARACTERS where they were while adding ink for the boxes §E.2 gives ink to,
 * and a box that contributes no character (an atomic inline reaches the line as one U+FFFC item, which
 * `line_box_text` does not emit) consumes nothing and costs nothing. */
static bool bp_visit(PaintStep step, lxb_dom_element_t *el, void *user);

/* The clips over the marks `step` lays for its element (core/paint/clip_chain.h). A replaced element's object is cut to
   its content box where it is laid. */
static ClipChain bp_clip_chain(PaintStep step, lxb_dom_element_t *el)
{
    if (step == PAINT_STEP_GROUP_BEGIN) return css_transform_paints_apart(el) ? CLIP_CHAIN_PLANE : CLIP_CHAIN_BOX;
    /* A group's end lays its clipping path and mask, which a descendant's box is under wherever it is. */
    if (step == PAINT_STEP_GROUP_END) return CLIP_CHAIN_CSS;
    return step == PAINT_STEP_LINE_BOXES ? CLIP_CHAIN_CONTENTS : CLIP_CHAIN_BOX;
}

/* One offer painted where its box stands, under its clips. A nested offer, of an atomic inline-level box in the open offer's
   line boxes, leaves the open one's as it found them. */
static bool bp_offer(PaintStep step, lxb_dom_element_t *el, BpState *st)
{
    const DisplayState prior =
        display_list_set_state(st->out, paint_property_tree_state(st->tree, el, bp_clip_chain(step, el), BP_ASKER));
    const bool ok = bp_visit(step, el, st);

    (void)display_list_set_state(st->out, prior);
    return ok;
}

/* CSS 2.1 §E.2 step 7.2.1 item 4's second list for `box`, a non-replaced atomic inline-level box: its
   pseudo-context's offers (core/paint/paint_order.h's paint_order_begin_atomic_inline), each served as an offer
   nested inside the line box offer being painted, at the box's place in tree order, as the replaced sub-offer is.
   The outer offer's decline mask is restored after them. box_paint_ready asked every operand they read. */
static bool bp_atomic_inline_context(BpState *st, lxb_dom_element_t *box)
{
    PaintOrderCursor *c = paint_order_begin_atomic_inline(box);
    unsigned outer_why = st->why;
    PaintStep step;
    lxb_dom_element_t *el;
    bool ok = true;

    while (ok && paint_order_next(c, &step, &el)) ok = bp_offer(step, el, st);
    paint_order_free(c);
    st->why = outer_why;
    return ok;
}

/* The walk is in inline box `box`, or at the lines' own box. */
static void bp_run_shift(BpRun *r, lxb_dom_element_t *box)
{
    CssPx shift[2];

    bp_inline_shift(box, r->style, shift);
    r->origin_x = css_px_add(r->content_x, shift[0]);
    r->origin_y = css_px_add(r->content_y, shift[1]);
}

static bool bp_step_7_2_1(BpState *st, BpRun *r, lxb_dom_element_t *parent, BoxTreeChild from)
{
    BoxTreeChild member;

    for (member = from; box_tree_child_exists(member); member = block_flow_run_next(parent, member)) {
        lxb_dom_node_t *child;

        /* THE RUN'S END, TESTED AT THIS DEPTH AND BEFORE ANYTHING ELSE — core/layout/line_box.c's `lb_child`
           tests it in exactly this position, and the two walks agreeing about where a run stops is the whole
           of what the cursor assert below is able to check. */
        if (box_tree_child_is_at(member, r->end)) {
            r->past_end = true;
            return true;
        }
        if (box_tree_child_is_table(member)) {
            char nbuf[160];

            DFAILF("%s: an anonymous 'inline-table' on a line. BUILD its step 7.2.1 offer over a TableRef",
                   box_subject_node(member.node, nbuf, sizeof nbuf));
            (void) nbuf;
            continue;
        }
        /* css-lists-3 §3.5's outside marker box "is placed outside the principal block box", so it is not a box
           "in that line box" and step 7.2.1 lays nothing for it — the arm core/layout/line_box.c's fill takes.
           Its marks are bp_outside_marker's. */
        if (box_tree_child_is_marker(member)) {
            DCHECK(block_flow_child_kind(parent, member) == BLOCK_FLOW_CHILD_OUTSIDE_MARKER,
                   "a pseudo-element member of a list item's inline formatting context was classified as "
                   "something other than css-lists-3 §3.5's outside marker, which is the one arm "
                   "core/layout/block_flow.h answers for it");
            continue;
        }
        child = member.node;
        /* A text node and a text sequence are both runs of text whose box is `parent`. A text's glyphs carry its
           flat-tree parent (core/layout/text_run.h) and a sequence's its element, which is `parent` unless that
           element is spliced out of the box tree, where it is the run's anonymous inline wrapper. */
        if (box_tree_child_is_text(member) || child->type == LXB_DOM_NODE_TYPE_TEXT) {
            lxb_dom_element_t *own = box_tree_child_is_text(member)
                                         ? lxb_dom_interface_element(child)
                                         : box_tree_text_style(child);
            size_t to = r->cursor;

            while (to < r->n && r->g[to].style == own) to++;
            size_t from = r->cursor;

            if (to > from && !r->mute && !bp_hidden(st, own) && !bp_text(st, r, parent, own, from, to)) return false;
            r->cursor = to;
            continue;
        }
        if (child->type == LXB_DOM_NODE_TYPE_ELEMENT) {
            lxb_dom_element_t *box = lxb_dom_interface_element(child);
            PaintInlineKind kind;
            const bool mute = r->mute;
            bool context;

            /* A CHILD THAT CONTRIBUTES NO BOX IS NOT A MEMBER OF THIS LINE AND IS NOT ASKED ANYTHING ELSE.
               The paragraph above says every element child is descended into and only a non-atomic inline box
               gets marks, and those two rules are both about a child that HAS a box — the question of whether
               there is one at all was never asked here, so the classification below was put to elements CSS 2
               §9.2 generates nothing for. `paint_order_inline_kind` answers it through CSS 2.1 §9.9.1's
               partition, and that partition is stated over BOXES: core/paint/stacking_order.c aborts by name
               for an element that generates none ("the seven layers are a partition of a stacking context's
               BOXES, so there is no member here to place"), which is the correct crash asked the wrong
               question. MEASURED on a frozen build: `<body>hello<script>…</script></body>` — an ordinary
               block container with inline content and a `<script>` element child — aborted at that DCHECK,
               with the `<script>` named as the subject, before a single mark was laid.
               IT ROUTES TO core/layout/block_flow.h RATHER THAN ASKING `display` HERE, which is that entry's
               own contract: "This is those three questions' ONE answer for one child, and every walk over a
               block container's children needs it before it can do anything else". A second reading of
               css-display-3 §2.5 in this file would be a third copy of a predicate core/paint/document_paint.h
               already records as having no public home yet, and it would go on to disagree with the one the
               glyph fill uses.
               `BLOCK_FLOW_CHILD_NO_BOX` IS EXACTLY WHAT THE GLYPH FILL ALREADY EXCLUDED, which is what keeps
               `bp_context_step_7_2_1`'s `cursor == n` assert true rather than merely unbroken by luck. That
               kind folds CSS 2 §9.2's box generation together with §9.3.1's out-of-flow, and
               core/layout/line_box.c's own child walk — which runs FIRST, at the `line_box_text` call
               above this walk — returns for `position: absolute` and `position: fixed` and returns for
               `display: none`, so it placed no character for any child this test now skips. §9.5's FLOAT is
               deliberately not folded into that kind and does not need to be: line_box.c aborts on one before
               any cursor exists. So the set skipped here is the set that contributed nothing to `g`. */
            if (block_flow_child_kind(parent, member) == BLOCK_FLOW_CHILD_NO_BOX) continue;
            kind = paint_order_inline_kind(box);
            /* ITEMS 1-3, which CSS 2.1 §E.2 states for every box in the line box: an inline box's over each of
               its fragments, an atomic box's over its one border box. */
            /* The text of a selection laid again is laid alone. */
            if ((r->mute || st->selected || bp_cut_off(r, box)) && kind == PAINT_INLINE_ATOMIC) continue;
            context = kind == PAINT_INLINE_NONE && paint_order_is_inline_context(box);
            if (context) r->mute = st->only != box;
            if (context && r->mute) bp_decline(st, BOX_PAINT_DECLINE_NO_CHARACTERS);
            if ((kind == PAINT_INLINE_NON_ATOMIC || context) && !r->mute && !st->selected && !bp_inline_box_marks(st, box))
                return false;
            if (kind == PAINT_INLINE_ATOMIC && !bp_hidden(st, box) && !bp_box_decoration(st, box)) return false;
            /* ITEM 4's SECOND LIST: a non-replaced atomic box is painted as its own pseudo-context, whose text is
               its own formatting context's, so the walk does not descend into it with this run's cursor. */
            if (kind == PAINT_INLINE_ATOMIC && !replaced_element_of(box).replaced) {
                if (!bp_atomic_inline_context(st, box)) return false;
                continue;
            }
            /* ITEM 4's THIRD LIST. `PAINT_INLINE_ATOMIC` is the second and third lists together —
               core/paint/paint_order.c answers it for an inline-block and an inline-table as well as for a
               replaced element — so the `replaced` test separates the two.
               THE OFFER IS COUNTED HERE AND NOT INSIDE THE PRODUCER, which is where it used to be and is a
               move rather than a change: `bp_visit` counts every box core/paint/paint_order.c OFFERS, and a
               box on a line is not one of those — this enumeration is box_paint.c's own, so its sub-offer has
               to be counted by whoever makes it. Leaving the count inside `bp_replaced_content` would now
               DOUBLE-count a block-level replaced element, whose step 7.1 offer `bp_visit` has already
               tallied, and box_paint.h states that the count is an ANSWER rather than an instrument — a
               figure that says how many boxes this painter was asked about cannot be one some boxes are in
               twice. */
            /* AND IT IS AN OFFER WITH AN OUTCOME LIKE ANY OTHER, WHICH IS WHY THE MASK IS SAVED ACROSS IT.
               This sub-offer sits INSIDE the `PAINT_STEP_LINE_BOXES` offer `bp_visit` is still serving, so
               the two are the only nested pair in this component and each owns its own answer: the outer
               one's reasons are the ones ITS producers stated, and an image whose pixels are absent is a
               fact about this box rather than about the container's line boxes. Restoring rather than
               merging is what keeps each reason's count a count of OFFERS — merged, one absent image would
               be charged to every enclosing offer as well as to its own.
               `sub_before` IS ITS OWN READING OF THE LIST, taken here rather than inherited, because the
               outer offer's reading was taken before every character on every line of this container: an
               image credited with the ink of the text around it would report `BOX_PAINT_INKED` for a
               replaced element that composited nothing. */
            if (kind == PAINT_INLINE_ATOMIC) {
                unsigned outer_why = st->why;
                size_t   sub_before = st->out->n;
                bool     sub_ok;

                st->census->offers++;
                st->why = 0u;
                sub_ok = bp_offer_done(st, PAINT_STEP_REPLACED_CONTENT, sub_before,
                                       bp_replaced_content(st, box));
                st->why = outer_why;
                if (!sub_ok) return false;
            }
            /* An atomic box in a positioned layer (stacking_order.h) is painted whole at that layer's step, and its
               characters are in no run of this context. */
            if (kind == PAINT_INLINE_NONE && !css_computed_display_is(box, CSS_KEYWORD_INLINE)) continue;
            if (!context) {
                if (!bp_step_7_2_1(st, r, box, box_tree_first_child(box))) return false;
            } else {
                const CssPx x = r->origin_x, y = r->origin_y;

                bp_run_shift(r, box);
                if (!bp_step_7_2_1(st, r, box, box_tree_first_child(box))) return false;
                r->origin_x = x;
                r->origin_y = y;
            }
            r->mute = mute;
            /* THE END MET INSIDE THIS BOX ENDS THE WALK AT EVERY DEPTH ABOVE IT TOO. §9.2.1.1 makes the
               block-level box that ends a run "a sibling of those anonymous boxes" while leaving it a child of
               the inline box it broke, so the node that stops this run is reached BELOW the depth the run was
               entered at and the ancestor loops have no bound of their own to stop on. */
            if (r->past_end) return true;
        }
    }
    return true;
}

/* ONE FORMATTING CONTEXT, PAINTED AS CSS 2.1 §E.2's STEP 7.2.1. `origin_x` and `origin_y` are the CONTENT BOX
   ORIGIN of the box holding this context, in CLIENT COORDINATES.
   THE CURSOR IS ASSERTED TO REACH THE END, which is this engine's own two-sided invariant and not a statement
   about any document: `line_box_text` and this tree walk are two readings of ONE formatting context that
   this codebase computed, so a character the fill placed and the walk never reached is those two components
   disagreeing about which nodes the context holds. It is checked only on a TRUE return, because a painter that
   stopped at an operand it could not compute is meant to keep its prefix. */
/* The nearest box that lays its own lines (paint_order_is_inline_context) of `el` and its box ancestors below `style`, the
   container of those lines, or NULL. */
static lxb_dom_element_t *bp_inline_context_of(lxb_dom_element_t *el, lxb_dom_element_t *style)
{
    for (; el != NULL && el != style; el = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(el))))
        if (paint_order_is_inline_context(el)) return el;
    return NULL;
}

static bool bp_context_text(BpState *st, lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail,
                            CssPx origin_x, CssPx origin_y)
{
    LineBoxText text;
    size_t n;
    /* A context that placed no character is a reason the offer met, stated below before the walk, and never the offer's
       outcome: CSS 2.1 §E.2's step 7.2.1 items 1 and 3 lay an inline box's background and border whether or not it holds
       text. It tells an empty document's frame from one whose ink is elsewhere. */
    /* WHERE THE RUN BEGINS, ASKED OF THE RUN TYPE'S OWN OWNER RATHER THAN COMPOSED HERE — this was the fourth
       copy of `after`'s NEXT SIBLING, and core/layout/block_flow.h states why the copies had to become one:
       css-display-3 §2.5 "Box Generation: the none and contents keywords"' splice makes a DOM next sibling the
       wrong position, and the walk that FILLS this context, the two that MEASURE it and this one that PAINTS it
       would each have had to be taught that separately.
       AND THE `open` HALF IS READ HERE NOW, WHICH IS WHAT THE RESIDUAL THIS REPLACES WAS ABOUT. That record
       said this walk `takes the container as its own style operand` and enumerates from the run's first
       position downward, and CSS 2.2 §9.2.1.1 "Anonymous block boxes" is why that is wrong for a run that
       follows a break: the section splits an inline box "into two boxes (even if either side is empty), one on
       each side of the block-level box(es)", so such a run BEGINS INSIDE the inline box, `open` is that box
       rather than `style`, and this walk both laid the run's characters under the container's style —
       `line_box_text` reports them under the fragment's own element, so the `style == parent` test matched
       nothing — and stepped the CONTAINER's sequence from a position that is not in it.
       THE RESIDUAL'S REMEDY CLAUSE WAS SHORT BY THE UNWIND, AND IT IS WRITTEN OUT HERE RATHER THAN DELETED
       BECAUSE IT IS THE REMEDY A READER RE-DERIVES FROM THE PAIR. It said to take the `open` half of the pair
       `as the box it enumerates and as the style its own marks carry`, and `open` alone paints a run that
       CONTINUES a fragment and loses every position AFTER that fragment closes: `<div><a>t<div>x</div>more</a>
       tail</div>` has `tail` in the same run as `more` and in the CONTAINER's sequence, so a walk that only
       re-based itself on `open` would have traded core/layout/box_tree.h's membership refusal for this
       function's own cursor assert. The second half of that clause has no referent at all — this walk carries
       no marks of its own, `bp_inline_box_marks` lays them per CHILD, and `parent` is the operand of the glyph
       test and of the box-tree step and of nothing else.
       SO THE LOOP BELOW IS core/layout/line_box.c's `lb_fill` ONE FOR ONE, and that is the point rather than a
       resemblance: the FILL is the reading this walk is asserted against. It enumerates `open`'s own sequence,
       and where that sequence ends it STEPS OUT to `open`'s box parent and continues AFTER `open` there — never
       AT it, which would re-offer a fragment whose marks the earlier run already laid, since
       `line_box_inline_fragments` reports EVERY fragment of an element in one call.
       THE OPENING FRAGMENT'S OWN MARKS ARE THEREFORE LAID EXACTLY ONCE, by the run in which the broken inline
       box is first reached as a CHILD — which §9.2.1.1 guarantees exists, "one on each side of the block-level
       box(es)" — and a continuing run lays none of them. */
    BlockFlowRunStart start = block_flow_run_start(style, run);
    lxb_dom_element_t *open = start.open;
    BoxTreeChild at = start.at;
    BpRun r;
    bool ok = true;

    line_box_text(style, run, avail, &text);
    n = text.n;
    r.g = text.glyphs;
    r.style = style;
    r.run = run;
    r.avail = avail;
    r.hidden = text.hidden;
    r.hidden_n = text.hidden_n;
    r.n = n;
    r.cursor = 0;
    r.end = run.end;
    r.past_end = false;
    r.mute = bp_inline_context_of(open, style) != st->only;
    r.content_x = origin_x;
    r.content_y = origin_y;
    bp_run_shift(&r, open);
    if (n == 0) bp_decline(st, BOX_PAINT_DECLINE_NO_CHARACTERS);

    for (;;) {
        lxb_dom_node_t *open_node;
        lxb_dom_element_t *up;

        ok = bp_step_7_2_1(st, &r, open, at);
        if (!ok || r.past_end) break;
        /* THE CONTAINER IS WHERE THE UNWIND STOPS, because the box ancestors of every position in a
           container's content are inline boxes up to the container itself and the container brackets the run
           rather than being a member of it. */
        if (open == style) break;
        open_node = lxb_dom_interface_node(open);
        up = box_tree_parent(box_tree_child_of_node(open_node));
        DCHECK(up != NULL,
               "CSS 2.2 §9.2.1.1's run was inside a box with no BOX parent, so CSS 2.1 §E.2's step 7.2.1 "
               "cannot leave it — the box ancestors of every position in a container's content are inline "
               "boxes up to the container itself, and this chain does not reach it");
        at = box_tree_next_sibling(up, box_tree_child_of_node(open_node));
        open = up;
        bp_run_shift(&r, open);
        r.mute = bp_inline_context_of(open, style) != st->only;
    }

    DCHECKF(!ok || r.cursor == n,
            "CSS 2.1 §E.2 \"Painting order\"'s step 7.2.1 walked one inline formatting context's boxes in tree "
            "order and laid %zu of the %zu characters core/layout/line_box.h placed on its lines. Both numbers "
            "are this engine's own readings of ONE context — the fill's items and this walk's child lists — so "
            "a character the walk never reached is a node `line_box_text` collected and this walk's own "
            "enumeration of `BlockFlowRun` does not cover",
            r.cursor, n);
    /* AND THE OTHER HALF OF THE SAME PAIR: the walk MET the run's end. The assert above is about the
       CHARACTERS and is silent about the MARKS, so a walk that ran off the end of its run — into the next
       anonymous block box, or into a block-level box's own formatting context — would lay an inline box's
       background in a context that box is not on and still count every character. `lb_fill` asserts the
       identical thing about the FILL; this is the same invariant owed by the second reading, not a copy of the
       first one's answer. */
    DCHECK(!ok || run.end == NULL || r.past_end,
           "CSS 2.1 §E.2 \"Painting order\"'s step 7.2.1 walked one of CSS 2.2 §9.2.1.1's anonymous block "
           "boxes to the end of its container's content without ever meeting the in-flow block-level box that "
           "ENDS that run — so the boxes it offered marks for are some SUPERSET of the ones on this context's "
           "line boxes, and the extra ones get their own offers as well. The run's end is a node "
           "core/layout/block_flow.h's own content order produced, so either that order and this walk descend "
           "differently or the tree changed under the walk");
    if (ok && st->only == NULL && text.ellipses_n > 0 && !bp_hidden(st, style)) {
        CssShadow *shadow;
        size_t shadows;

        ok = bp_text_shadows(st, style, &shadow, &shadows);
        for (size_t k = shadows + 1; ok && k > 0; k--)
            for (size_t i = 0; ok && i < text.ellipses_n; i++)
                ok = bp_glyph(st, &text.ellipses[i], origin_x, origin_y, k > 1 ? &shadow[k - 2] : NULL);
        free(shadow);
    }
    line_box_text_free(&text);
    return ok;
}

/* The colour Chrome for Testing 159.0.8154.112 paints a selection in on Linux. */
static CssColor bp_selection_color(void)
{
    return css_color_make(CSS_COLOR_SPACE_SRGB, 0x33 / 255.0, 0x67 / 255.0, 0xD1 / 255.0, 1, 0, true);
}

/* The box character `c` is in. */
static lxb_dom_element_t *bp_char_box(const LineBoxCharacter *c)
{
    return box_tree_parent(box_tree_child_of_node((lxb_dom_node_t *)c->node));
}

/* The part of the document's selection on the lines of one inline formatting context: over each stretch of characters a box
   as tall as its line, and the text again in white. Where the selection goes on after a line's break or the context's end,
   the stretch is a space wider. The residual at bp_selection is this one's too. */
static bool bp_page_selection(BpState *st, lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail,
                              CssPx origin_x, CssPx origin_y)
{
    const DisplayState prior = st->out->state;
    const SelectionPoints *p = &st->selection;
    LineBoxCharacter *v;
    size_t n, i, j;
    bool *in, ok = true;

    if (!st->has_selection || st->selected || control_text_kind(style) != CONTROL_TEXT_NONE) return true;
    n = line_box_run_characters(style, run, avail, &v);
    in = layout_job_scratch_calloc(n + 1, sizeof *in);
    if (page_place_selected(p, v, n, in) == 0) n = 0;
    for (i = 0; i < n; i++)
        if (in[i] && (bp_hidden(st, lxb_dom_interface_element(flat_tree_parent(v[i].node))) ||
                      bp_inline_context_of(bp_char_box(&v[i]), style) != st->only))
            in[i] = false;
    for (i = 0; i < n && ok; i = j) {
        CssPx left = v[i].left, right = v[i].right, shift[2];
        DisplayRRect edge;
        DisplayMark m;

        for (j = i + 1; j < n && in[j] == in[i] && v[j].line == v[i].line &&
                        bp_inline_context_of(bp_char_box(&v[j]), style) == bp_inline_context_of(bp_char_box(&v[i]), style) &&
                        (fabs(v[j].left.px - right.px) < 1.0 / 64 || fabs(v[j].right.px - left.px) < 1.0 / 64); j++) {
            left = css_px_min(left, v[j].left);
            right = css_px_max(right, v[j].right);
        }
        if (!in[i]) continue;
        if (v[j - 1].forced_break || (j == n && page_place_goes_on(p, &v[n - 1])))
            right = css_px_add(right, css_font_space_px(style));
        bp_inline_shift(bp_char_box(&v[i]), style, shift);
        memset(&m, 0, sizeof m);
        m.kind = DISPLAY_MARK_FILL_RECT;
        m.color = bp_selection_color();
        m.rect[0] = display_px(css_px_add(css_px_add(origin_x, shift[0]), left));
        m.rect[1] = display_px(css_px_add(css_px_add(origin_y, shift[1]), v[i].top));
        m.rect[2] = display_px(css_px_sub(right, left));
        m.rect[3] = display_px(css_px_sub(v[i].bottom, v[i].top));
        display_list_append(st->out, &m);
        memset(&edge, 0, sizeof edge);
        memcpy(edge.rect, m.rect, sizeof edge.rect);
        display_list_narrow_clip(st->out, &edge);
        st->selected = true;
        ok = bp_context_text(st, style, run, avail, origin_x, origin_y);
        st->selected = false;
        (void)display_list_set_state(st->out, prior);
    }
    layout_job_scratch_free(in);
    layout_job_scratch_free(v);
    return ok;
}

/* A caret one pixel wide at (`x`, `baseline`), as tall as `el`'s font and in its text's colour (css-ui-4 §5.2.1 "Coloring the
   insertion caret: the caret-color property", `auto`). */
static bool bp_caret_mark(BpState *st, lxb_dom_element_t *el, CssPx x, CssPx baseline)
{
    CssPx a = css_font_ascent_px(el);
    DisplayMark m;

    memset(&m, 0, sizeof m);
    m.kind = DISPLAY_MARK_FILL_RECT;
    if (!css_used_color(el, "color", &m.color)) return false;
    m.rect[0] = display_px(x);
    m.rect[1] = display_px(css_px_sub(baseline, a));
    m.rect[2] = display_px(css_px(1));
    m.rect[3] = display_px(css_px_add(a, css_font_descent_px(el)));
    display_list_append(st->out, &m);
    return true;
}

/* The caret in an editing host, where it stands beside a character of one inline formatting context. */
static bool bp_host_caret(BpState *st, lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail,
                          CssPx origin_x, CssPx origin_y)
{
    const PagePlace at = { st->selection.start_node, st->selection.start };
    LineBoxCharacter *v;
    const LineBoxCharacter *c;
    size_t n, i;
    CssPx x;
    bool ok = true;

    if (!st->has_caret || st->selected || !node_is_inclusive_ancestor(lxb_dom_interface_node(style), at.node)) return true;
    n = line_box_run_characters(style, run, avail, &v);
    i = page_place_index(v, n, at);
    if (n > 0 && i <= n) {
        c = &v[i < n ? i : n - 1];
        x = (i < n) != c->rtl ? c->left : c->right;
        ok = bp_caret_mark(st, lxb_dom_interface_element(flat_tree_parent(c->node)), css_px_add(origin_x, x),
                           css_px_add(origin_y, c->baseline));
    }
    layout_job_scratch_free(v);
    return ok;
}

static bool bp_context_step_7_2_1(BpState *st, lxb_dom_element_t *style, BlockFlowRun run, LineBoxAvailableWidth avail,
                                  CssPx origin_x, CssPx origin_y)
{
    return bp_context_text(st, style, run, avail, origin_x, origin_y) &&
           bp_page_selection(st, style, run, avail, origin_x, origin_y) &&
           bp_host_caret(st, style, run, avail, origin_x, origin_y);
}


/* CSS 2.1 §E.2's STEP 7.2 OVER ONE BLOCK-LEVEL BOX — every inline formatting context inside it, in tree
 * order, with each context's step 7.2.1 performed at the position CSS 2.2 §9.4.1's stack put its box.
 *
 * IT IS TWO SHAPES BECAUSE CSS 2.2 §9.2.1 GIVES ONE CONTEXT TWO, which core/layout/block_flow.h states and
 * core/layout/scrolling_area.c already walks exactly this way — a container CSS 2.2 §9.4.2 "Inline formatting
 * contexts" describes as one "that contains no block-level boxes" establishes ONE context that its own
 * ELEMENT names, and a MIXED container's inline-level children
 * sit inside §9.2.1.1's anonymous block boxes, one per maximal run, none of which the element tree contains.
 * A box that is neither — one holding only block-level boxes — has no context and lays no mark here, which is
 * a positive answer and not a skip: its descendants get their own offers, because §E.2's step 7 is stated
 * "first for the element, then for all its in-flow, non-positioned, block-level descendants in tree order".
 * THE ANONYMOUS BOX'S OWN OFFSET IS ADDED AND NOT ASSUMED AWAY. `BlockFlowAnonBox` reports it and its inline
 * component is derivably zero — §9.2.1.1's initial values with CSS 2.1 §10.3.3's constraint equation — but the
 * enumeration REPORTS it, and a consumer that dropped a reported field would be reading one of two numbers and
 * trusting the other, which is core/layout/line_box.c's own words about the same pair.
 *
 * RETIRED CLAUSE — THIS ARM'S OWN NEXT-DIFF HALF SENT ITS READER TO THE WRONG COMPONENT, AND IT IS KEPT
 * BECAUSE THE REASONING THAT PRODUCED IT IS THE REASONING A READER RE-DERIVES. It read, in one run:
 * `core/paint/paint_order.h's own residual (b) — that component sequences step 7.2.1, offering each box in a line box in tree order instead of offering the block once, at which point this arm becomes one offer per box and the three items ahead of the text are three arms beside this one.`
 * Its SPEC half is exact and is what landed: §E.2's step 7.2.1 IS an enumeration over the boxes in a line box
 * in tree order, and the items ahead of the text are the three this file now lays two of. Its MECHANISM half —
 * that `paint_order_next` performs it — is not buildable, on THREE independent grounds, each checkable without
 * running anything.
 * FIRST, AN OFFER (`paint_order_next`) NAMES AN ELEMENT AND THIS ENUMERATION'S MEMBERS ARE NOT ALL ELEMENTS. Appendix E
 * §E.1 "Definitions" says outright that in §E.2 "'element' refers to actual elements, pseudo-elements, and
 * ANONYMOUS BOXES", and CSS 2.2 §9.2.2.1 "Anonymous inline boxes" makes every run of text directly inside a
 * block container one of them. So the boxes step 7.2.1 enumerates for `<p>A <span>B</span></p>` are an
 * anonymous inline box and the `span`, and offering the first is a call that component's visitor has no
 * argument for — which is the shape paint_order.h's own third residual already records for an anonymous TABLE
 * box. Replacing the block's single offer with one per box, as the clause says, would therefore have made
 * every run of text directly inside a block unreachable.
 * SECOND, THE ENUMERATION INTERLEAVES BOXES WITH RUNS OF TEXT, AND A RUN OF TEXT IS NOT A BOX EITHER. §E.2's
 * item 4 is stated over "all the element's in-flow, non-positioned, inline-level children that are in this line
 * box, AND ALL RUNS OF TEXT INSIDE THE ELEMENT that is on this line box, in tree order", so a nested box's
 * background goes down BETWEEN two of its parent's runs — and one element has as many runs as it has text
 * children, which a `(step, element)` pair cannot tell apart. An order component that offered only the boxes
 * would hand this file a sequence with no place to put the text.
 * THIRD, "FOR EACH LINE BOX" IS LINE-BREAKING GEOMETRY, WHICH paint_order.h's OWN OPERAND CRITERION EXCLUDES:
 * that header's argument for why it can be complete while no ink exists is that "every operand of the first is
 * a computed `display`, `position`, `float` and `z-index` plus tree order and NOTHING ELSE", with "colour,
 * geometry, font, table grid and image decoding appear only inside the sub-lists". Which fragment landed on
 * which line is geometry by that sentence's own classification.
 * WHAT LANDED is the enumeration HERE, in `bp_step_7_2_1`, walking the child lists §9.2.1.1's run delimits and
 * carrying ONE monotone cursor over `line_box_text`' characters so the boxes and the runs of text interleave
 * in one pass. `paint_order_next` still offers the block once, and what it gained is the CLASSIFICATION
 * `paint_order_inline_kind` — which is a question about a computed `display` and a `position`, so it is that
 * component's by the same criterion that keeps the enumeration out of it.
 *
 * NAMED RESIDUAL — STEP 7.2.1's ITEM 2 IS THE BACKGROUND IMAGE, WHICH NO STEP OF §E.2 CAN LAY.
 * WHAT IS NOT COVERED: `bp_inline_box_marks` lays items 1 and 3 — "background color of element" and "border of
 * element" — and not item 2, "background image of element". It is the same ONE gap box_paint.h's first
 * residual names for the canvas, and it is now ONE gap rather than two: this clause used to say that no mark
 * kind in core/paint/display_list.h held an image AND that nothing in this engine turned a `<url>` into
 * pixels, and the first half stopped being true when `DISPLAY_MARK_IMAGE` landed — it is the kind
 * `bp_replaced_content` appends for both of §E.2's "replaced content" items. WHAT REMAINS IS THE SECOND HALF AND IT IS EXACT: this
 * engine turns an `<img>` ELEMENT into pixels through HTML §4.8.4.3 "Processing model"'s image request, which
 * is a record on that element's own JS object, and a background image is named by a COMPUTED VALUE and has no
 * element request to hang one on. So every image item of every step of §E.2 still waits on one diff and this
 * item is not a step-7.2.1 absence at all.
 * WHAT THE NEXT DIFF BUILDS: not this component's — see box_paint.h's first residual, which names the `<image>`
 * road that ends at core/css/css_image.h's validity test.
 * HOW ITS ABSENCE WOULD BE OBSERVED: a `<span>` whose background is declared as an image alone paints no
 * background, while the same span declaring a colour beside the image paints the colour and none of the image.
 * RETIREMENT: this record goes when `bp_inline_box_marks` appends a mark for §E.2's step 7.2.1 item 2.
 *
 * Named residual. Not covered: `LineBoxGlyph.style` is the only delimiter between two runs of text, so two runs of one
 * parent with an inline box between them that places no character (`<p>A <span style="background:yellow"><img></span> B</p>`)
 * are laid together at the first, and that box's background and border after both. Next diff builds: the text node on
 * LineBoxGlyph, which core/layout/text_run.h's items hold. Absence shows as: the span's background over the parent's later
 * text where a negative margin makes the two overlap. */
/* The origin `el`'s own line boxes are laid from: where its in-flow content starts, less its own scroll position,
   because a scroll container's content scrolls within it (CSS Overflow 3 §2.3 "Scrolling Overflow"). An element
   that is not a scroll container holds no position and reads zero. */
static void bp_scrolled_content_origin(const BpState *st, lxb_dom_element_t *el, CssPx *x, CssPx *y)
{
    bp_in_flow_content_origin(st, el, x, y);
    *x = css_px_sub(*x, css_px(element_scroll_position(el, /*vertical*/ false)));
    *y = css_px_sub(*y, css_px(element_scroll_position(el, /*vertical*/ true)));
}

static bool bp_is_table_part(lxb_dom_element_t *el)
{
    return table_box_kind_is_tabular_container(table_box_kind(css_computed_display(el)));
}

/* css-flexbox-1 §4: each child text sequence of flex container `el` "is wrapped in an anonymous block container flex
   item", whose line boxes are CSS 2.1 §E.2 step 7.2.1's at the place core/layout/flex_position.h gives it. An element
   item has offers of its own: §4.3 "Flex Item Z-Ordering" paints it "exactly the same as inline blocks". */
static bool bp_anon_flex_line_boxes_ask(lxb_dom_element_t *el)
{
    FlexLineMember *m = NULL;
    size_t n = 0, i;
    CssPx x, y, w, h;
    bool ready = true;

    if (!flex_position_operands_ask(el) || !flex_line_members_ask(el, &m, &n)) return false;
    for (i = 0; i < n && ready; i++) {
        if (!m[i].anonymous) continue;
        flex_position_anonymous_box(el, m[i].first, &x, &y, &w, &h);
        ready = line_box_text_ask(el, flex_item_text_sequence_run(el, m[i].first), line_box_available_width_stated(w));
    }
    layout_job_scratch_free(m);
    return ready;
}

static bool bp_anon_flex_line_boxes(BpState *st, lxb_dom_element_t *el)
{
    FlexLineMember *m = NULL;
    size_t n, i;
    CssPx x0, y0, x, y, w, h;
    bool ok = true, any = false;

    LAYOUT_READ(bp_anon_flex_line_boxes_ask(el));
    bp_scrolled_content_origin(st, el, &x0, &y0);
    n = flex_line_members(el, &m);
    for (i = 0; i < n && ok; i++) {
        if (!m[i].anonymous) continue;
        any = true;
        flex_position_anonymous_box(el, m[i].first, &x, &y, &w, &h);
        ok = bp_context_step_7_2_1(st, el, flex_item_text_sequence_run(el, m[i].first), line_box_available_width_stated(w),
                                   css_px_add(x0, x), css_px_add(y0, y));
    }
    layout_job_scratch_free(m);
    if (!any) bp_decline(st, BOX_PAINT_DECLINE_NO_INLINE_CONTEXT);
    return ok;
}

static bool bp_is_grid_container(lxb_dom_element_t *el)
{
    return css_computed_display_is(el, CSS_KEYWORD_GRID) || css_computed_display_is(el, CSS_KEYWORD_INLINE_GRID);
}

/* css-grid-1 §6 "Grid Items"' anonymous items of grid container `el`, the same way, at the place core/layout/
   grid_anonymous_item.h gives each. */
static bool bp_anon_grid_line_boxes_ask(lxb_dom_element_t *el)
{
    lxb_dom_node_t *c, *item;
    CssPx x, y, w, h;

    if (!box_tree_children_style_ask(el)) return false;
    c = flex_container_first_child(el);
    while ((item = grid_item_next(el, &c)) != NULL)
        if (grid_item_element(el, item) == NULL &&
            (!grid_anonymous_item_box_ask(el, item, &x, &y, &w, &h) ||
             !line_box_text_ask(el, flex_item_text_sequence_run(el, item), line_box_available_width_stated(w))))
            return false;
    return true;
}

static bool bp_anon_grid_line_boxes(BpState *st, lxb_dom_element_t *el)
{
    lxb_dom_node_t *c, *item;
    CssPx x0, y0, x, y, w, h;
    bool ok = true, any = false;

    LAYOUT_READ(bp_anon_grid_line_boxes_ask(el));
    c = flex_container_first_child(el);
    bp_scrolled_content_origin(st, el, &x0, &y0);
    while (ok && (item = grid_item_next(el, &c)) != NULL) {
        if (grid_item_element(el, item) != NULL) continue;
        any = true;
        LAYOUT_READ(grid_anonymous_item_box_ask(el, item, &x, &y, &w, &h));
        ok = bp_context_step_7_2_1(st, el, flex_item_text_sequence_run(el, item), line_box_available_width_stated(w),
                                   css_px_add(x0, x), css_px_add(y0, y));
    }
    if (!any) bp_decline(st, BOX_PAINT_DECLINE_NO_INLINE_CONTEXT);
    return ok;
}

/* `bp_line_boxes` over block container, flex container or grid container `el`. */
static bool bp_container_line_boxes(BpState *st, lxb_dom_element_t *el)
{
    BlockFlowAnonBox *v;
    CssPx x, y;
    size_t n, i;
    bool ok = true;

    if (flex_item_display_is_flex_container(css_computed_display(el))) return bp_anon_flex_line_boxes(st, el);
    if (bp_is_grid_container(el)) return bp_anon_grid_line_boxes(st, el);

    if (block_flow_establishes_inline_context_served(el, "core/paint/box_paint.c's box_paint_ready")) {
        BlockFlowRun whole;

        /* §9.4.2's context with an ELEMENT to name it is the WHOLE of this container's content — the run with
           no break on either side of it, which is the shape core/layout/block_flow.h's enumeration yields for
           a container that holds no block-level box, and the two offsets between the frames are then zero
           because there is no box between them. */
        whole.after = NULL;
        whole.end = NULL;
        bp_scrolled_content_origin(st, el, &x, &y);
        return bp_context_step_7_2_1(st, el, whole, line_box_available_width_derived(), x, y);
    }
    n = block_flow_anonymous_boxes(el, &v);
    /* THE CONTAINER'S OWN CONTENT ORIGIN IS ASKED FOR ONLY WHERE THERE IS A BOX TO MEASURE FROM IT, which is
       a crash surface and not a saving — core/layout/scrolling_area.c states the identical reason for the
       identical read: core/layout/flow_position.h ABORTS for every positioning scheme it does not implement,
       so reading an origin for a container that generates none of §9.2.1.1's boxes would raise a float's or
       an out-of-flow box's crash at an element this walk has nothing to lay. */
    /* CSS 2.2 §9.2.1's THIRD SHAPE, STATED RATHER THAN SKIPPED — a block container holding only block-level
       boxes establishes no inline formatting context at all, so CSS 2.1 §E.2's step 7.2 has nothing to
       enumerate for it and its descendants get their own offers. That is a POSITIVE answer and it is the
       reason `html` and `body` lay nothing on a document whose whole content is one `div`: the reader of a
       frame needs it told apart from a context that ran and found no ink, which `BOX_PAINT_DECLINE_
       NO_CHARACTERS` is. */
    if (n == 0) { layout_job_scratch_free(v); bp_decline(st, BOX_PAINT_DECLINE_NO_INLINE_CONTEXT); return true; }
    bp_scrolled_content_origin(st, el, &x, &y);
    for (i = 0; i < n && ok; i++)
        ok = bp_context_step_7_2_1(st, el, v[i].run, line_box_available_width_derived(), css_px_add(x, v[i].content_x),
                                   css_px_add(y, v[i].content_y));
    layout_job_scratch_free(v);
    return ok;
}

/* The box whose line boxes inline box `el` is on. */
static lxb_dom_element_t *bp_lines_container(lxb_dom_element_t *el)
{
    lxb_dom_element_t *box = el;

    do {
        box = box_tree_parent(box_tree_child_of_node(lxb_dom_interface_node(box)));
        DCHECK(box != NULL, "an inline box has no box ancestor that holds its line boxes; the root element is blockified");
    } while (css_computed_display_is(box, CSS_KEYWORD_INLINE));
    return box;
}

/* A table part's line boxes are its anonymous cells' (CSS 2.1 §17.2.1), which paint_order.c offers the part for. */
static bool bp_line_boxes(BpState *st, lxb_dom_element_t *el)
{
    lxb_dom_element_t **cells;
    size_t n, i;
    bool ok = true;

    if (!bp_is_table_part(el)) return bp_container_line_boxes(st, el);
    n = table_box_anonymous_cells(el, &cells);
    DCHECK(n != 0, "core/paint/paint_order.c offered a table part for step 7 with no anonymous cell in its sequence");
    for (i = 0; i < n && ok; i++) ok = bp_container_line_boxes(st, cells[i]);
    layout_job_scratch_free(cells);
    return ok;
}

/* The marker of list item `el`, where it is outside: a box beside the item's border edge, whose baseline is the item's first
   one, or whose top is the item's where it has none (Blink's UnpositionedListMarker).
   Named residual. Not covered: a float at the item's first line, which Chrome 159 moves the marker past. Next diff: the
   line's band (core/layout/float_placement.h) added to the marker's place. Absence shows as the bullets of a list beside a
   left float lying over it. */
static bool bp_outside_marker(BpState *st, lxb_dom_element_t *el)
{
    const BlockFlowRun whole = { NULL, NULL };
    lxb_dom_element_t *marker;
    LineBoxAvailableWidth fits;
    CssPx rect[4], baseline, width, text_baseline, unused, rise, lead, edge, out;
    ListMarkerImage image;
    bool rtl;

    if (st->selected || !list_marker_is_outside(el)) return true;
    marker = list_marker_pseudo_element(el);
    if (bp_hidden(st, marker)) return true;
    element_view_bounding_box_served_px(bp_frame(st), el, rect, BP_ASKER);
    rtl = css_computed_keyword_is(el, "direction", CSS_KEYWORD_RTL);
    /* It is laid out inside the item, and scrolls with what the item holds. */
    for (int k = 0; k < 2; k++) rect[k] = css_px_sub(rect[k], css_px(element_scroll_position(el, k == 1)));
    edge = rtl ? css_px_add(rect[0], rect[2]) : rect[0];
    rise = css_font_ascent_px(marker);
    lead = css_px_sub(css_used_line_height_px(marker), css_px_add(rise, css_font_descent_px(marker)));
    rise = css_px_add(rise, css_px_atom("Blink CalculateLeadingSpace: floor(leading / 2)", &lead, 1, floor(lead.px / 2.0)));
    baseline = css_px_add(rect[1], box_first_baseline(el, &baseline) ? baseline : rise);
    if (list_marker_image(marker, &image)) {
        out = list_marker_outside_offset(marker, image.width);
        bp_marker_image(st, marker, &image, rtl ? css_px_add(edge, css_px_sub(out, image.width)) : css_px_sub(edge, out), baseline);
        free(image.url);
        return true;
    }
    if (list_marker_symbol(marker) != LIST_MARKER_SYMBOL_NONE) {
        out = list_marker_outside_offset(marker, css_px(0));
        return rtl ? bp_marker_symbol(st, marker, edge, css_px_add(edge, out), baseline)
                   : bp_marker_symbol(st, marker, css_px_sub(edge, out), edge, baseline);
    }
    /* The text is laid out in the width its box shrinks to fit, so a right to left one overflows no line's left edge. */
    width = used_value_content_px(marker, false);
    fits = line_box_available_width_stated(width);
    if (!line_box_sequence_caret(marker, whole, fits, 0, false, &unused, &text_baseline)) return true;
    out = list_marker_outside_offset(marker, width);
    return bp_context_text(st, marker, whole, fits, rtl ? css_px_add(edge, css_px_sub(out, width)) : css_px_sub(edge, out),
                           css_px_sub(baseline, text_baseline));
}

/* What the painter above reads of `el`. False ("not yet") at the first that parked. */
static bool bp_outside_marker_ask(lxb_dom_element_t *el)
{
    const BlockFlowRun whole = { NULL, NULL };
    lxb_dom_element_t *marker;
    CssPx unused;
    bool has;

    if (!list_marker_ask(el)) return false;
    if (!list_marker_is_outside(el)) return true;
    marker = list_marker_pseudo_element(el);
    return box_first_baseline_ask(el, &has, &unused) &&
           (list_marker_symbol(marker) != LIST_MARKER_SYMBOL_NONE ||
            (used_value_content_ask(marker, false, &unused) &&
             line_box_text_ask(marker, whole, line_box_available_width_stated(unused))));
}

/* The caret of the editing host `el` where it has no content, on the line it has all the same. */
static bool bp_empty_host_caret(BpState *st, lxb_dom_element_t *el)
{
    CssPx x, y, a, lead;

    if (!st->has_caret || st->selection.start_node != lxb_dom_interface_node(el) || el->node.first_child != NULL) return true;
    a = css_font_ascent_px(el);
    lead = css_px_sub(css_used_line_height_px(el), css_px_add(a, css_font_descent_px(el)));
    bp_scrolled_content_origin(st, el, &x, &y);
    y = css_px_add(y, css_px_atom("Blink CalculateLeadingSpace: floor(leading / 2)", &lead, 1, floor(lead.px / 2.0)));
    return bp_caret_mark(st, el, x, css_px_add(y, a));
}

/* The caret of a text control being edited, at its insertion point. */
static bool bp_caret(BpState *st, lxb_dom_element_t *el)
{
    CssPx x, y, dx, dy, a = css_font_ascent_px(el);
    BlockFlowRun whole = { 0 };
    size_t at;
    bool upstream;

    if (!control_text_caret(st->ctx, el, &at, &upstream)) return true;
    bp_scrolled_content_origin(st, el, &x, &y);
    if (block_flow_establishes_inline_context_served(el, "core/paint/box_paint.c's box_paint_ready") &&
        line_box_sequence_caret(el, whole, line_box_available_width_derived(), at, upstream, &dx, &dy)) {
        x = css_px_add(x, dx);
        y = css_px_add(y, dy);
    } else if (layout_text_control_baseline(el, &dy)) {
        bp_content_box_origin(st, el, &x, &y);
        y = css_px_add(y, dy);
    } else {
        y = css_px_add(y, a);   /* an empty textarea's first line */
    }
    return bp_caret_mark(st, el, x, y);
}

/* The selection of a text control that has the focus: over the text it selects, line by line, a box in Chrome's colour and
   the text again in white (Chrome for Testing 159.0.8154.112). A line whose forced break is selected shows a space more.
   Named residual. Not covered: `::selection`'s own colours, and the two boxes a selection has on a line of both directions.
   Next diff builds: `::selection` as a highlight pseudo-element (css-pseudo-4 §3.2). Absence shows as: a page's own
   selection colours ignored in a field. */
static bool bp_selection(BpState *st, lxb_dom_element_t *el)
{
    const DisplayState prior = st->out->state;
    BlockFlowRun whole = { 0 };
    LineBoxAvailableWidth avail = line_box_available_width_derived();
    LineBoxSequenceLine *v;
    size_t from, to, n, i;
    CssPx x, y, x0, x1, baseline;
    bool ok = true;

    if (!control_text_selected(st->ctx, el, &from, &to) ||
        !block_flow_establishes_inline_context_served(el, "core/paint/box_paint.c's box_paint_ready"))
        return true;
    bp_scrolled_content_origin(st, el, &x, &y);
    n = line_box_sequence_lines(el, whole, avail, &v);
    for (i = 0; i < n && ok; i++) {
        size_t lo = from > v[i].from ? from : v[i].from, hi = to < v[i].to ? to : v[i].to;
        bool breaks = v[i].broken && from <= v[i].to && to > v[i].to;
        DisplayRRect edge;
        DisplayMark m;

        if (lo > hi || (lo == hi && !breaks)) continue;
        if (!line_box_sequence_caret(el, whole, avail, lo, false, &x0, &baseline) ||
            !line_box_sequence_caret(el, whole, avail, hi, hi > lo, &x1, &baseline))
            continue;
        if (breaks) x1 = css_px_add(x1, css_font_space_px(el));
        memset(&m, 0, sizeof m);
        m.kind = DISPLAY_MARK_FILL_RECT;
        m.color = bp_selection_color();
        m.rect[0] = display_px(css_px_add(x, css_px_min(x0, x1)));
        m.rect[1] = display_px(css_px_add(y, v[i].top));
        m.rect[2] = display_px(css_px_sub(css_px_max(x0, x1), css_px_min(x0, x1)));
        m.rect[3] = display_px(css_px_sub(v[i].bottom, v[i].top));
        display_list_append(st->out, &m);
        memset(&edge, 0, sizeof edge);
        memcpy(edge.rect, m.rect, sizeof edge.rect);
        display_list_narrow_clip(st->out, &edge);
        st->selected = true;
        ok = bp_line_boxes(st, el);
        st->selected = false;
        (void)display_list_set_state(st->out, prior);
    }
    layout_job_scratch_free(v);
    return ok;
}

/* A colour well's swatch, the control's value in a 1px #777777 border, inside its wrapper's 4px and 2px of padding (Chrome
   for Testing 159.0.8154.112), as marks over its content box. */
static bool bp_color_swatch(BpState *st, lxb_dom_element_t *el)
{
    double zoom = css_effective_zoom(el), line = fmax(1.0, floor(zoom));
    CssPx x, y, w = css_px_sub(used_value_content_px(el, false), css_px(4.0 * zoom));
    CssPx h = css_px_sub(used_value_content_px(el, true), css_px(8.0 * zoom));
    uint32_t rgb = input_part_color(el);
    DisplayMark m;
    int i;

    if (w.px <= 0 || h.px <= 0) return true;
    bp_content_box_origin(st, el, &x, &y);
    for (i = 0; i < 2; i++) {
        memset(&m, 0, sizeof m);
        m.kind = DISPLAY_MARK_FILL_RECT;
        m.color = css_color_make(CSS_COLOR_SPACE_SRGB, (rgb >> 16) / 255.0, (rgb >> 8 & 0xff) / 255.0,
                                 (rgb & 0xff) / 255.0, 1, 0, true);
        if (i == 0) m.color = css_color_make(CSS_COLOR_SPACE_SRGB, 0x77 / 255.0, 0x77 / 255.0, 0x77 / 255.0, 1, 0, true);
        m.rect[0] = display_px(css_px_add(x, css_px(2.0 * zoom + line * i)));
        m.rect[1] = display_px(css_px_add(y, css_px(4.0 * zoom + line * i)));
        m.rect[2] = display_px(css_px_max(css_px_sub(w, css_px(2.0 * line * i)), css_px(0.0)));
        m.rect[3] = display_px(css_px_max(css_px_sub(h, css_px(2.0 * line * i)), css_px(0.0)));
        display_list_append(st->out, &m);
    }
    return true;
}

/* CSS 2.1 §E.2's step 7.2 for any box. A control that shows a text clips it, as its inner editor's `overflow` does: to the
   content box, or in a textarea, which is a scroll container, to the padding box. */
static bool bp_content(BpState *st, lxb_dom_element_t *el)
{
    ControlTextKind kind = control_text_kind(el);
    bool well = html_form_input_state(lxb_dom_interface_node(el)) == INPUT_STATE_COLOR;
    /* The control's box, whose clip cuts its contents and does not scroll with them. */
    const DisplayState contents = st->out->state, box = paint_property_tree_state(st->tree, el, CLIP_CHAIN_BOX, BP_ASKER);
    DisplayRRect edge;
    CssPx rect[4];
    DisplayMark area;
    bool ok;

    if (kind == CONTROL_TEXT_NONE && !well)
        return bp_outside_marker(st, el) && bp_line_boxes(st, el) && bp_empty_host_caret(st, el);
    if (bp_hidden(st, el)) return true;   /* a control's content is its own */
    if (well) return bp_color_swatch(st, el);
    memset(&area, 0, sizeof area);
    memset(&edge, 0, sizeof edge);
    element_view_bounding_box_served_px(bp_frame(st), el, rect, BP_ASKER);
    for (int k = 0; k < 4; k++) area.rect[k] = display_px(rect[k]);
    bp_clip_to_area(el, rect, kind == CONTROL_TEXT_AREA ? 1 : 2, &area);
    memcpy(edge.rect, area.rect, sizeof edge.rect);
    (void)display_list_set_state(st->out, (DisplayState){ box.place, contents.clip });
    display_list_narrow_clip(st->out, &edge);
    (void)display_list_set_state(st->out, (DisplayState){ contents.place, st->out->state.clip });
    ok = bp_line_boxes(st, el) && bp_selection(st, el) && bp_caret(st, el);
    (void)display_list_set_state(st->out, contents);
    return ok;
}

/* WHAT ONE OFFER CAME TO, RECORDED AT THE OFFER'S OWN TAIL AND NOWHERE ELSE. Every arm of `bp_visit` routes
 * its answer through here, which is what makes core/paint/box_paint.h's four-way partition sum to the offer
 * count rather than being a remainder somebody computed.
 *
 * THE THREE INPUTS ARE THREE DIFFERENT MECHANISMS AND THAT IS WHAT MAKES THE SUM CHECKABLE. `ok` is the
 * producer's own answer; the mark delta is the DISPLAY LIST's own length, which this file does not maintain;
 * and `why` is a mask the producers wrote. An offer whose arm returned without coming through here would
 * leave `offers` risen and no outcome recorded, and `box_paint_end`'s assert is what says so —
 * which is exactly the editing mistake a switch of twelve `return` statements invites.
 *
 * THE ORDER OF THE FOUR IS NOT A PREFERENCE, IT IS A CONTAINMENT. A walk that STOPPED left its prefix in the
 * list and may well have appended at this very offer (`PAINT_STEP_DESCENDANT_BOX` lays a background and then
 * fails on a border colour), so the stopped arm is asked FIRST — a stopped offer counted as inked would make
 * `BOX_PAINT_STOPPED` read zero for a walk that stopped. INK outranks a reason for the same reason: an offer
 * that laid a background and declined a border is a box with ink on it, and the border's reason is recorded
 * beside it in the decline tally rather than instead of it.
 *
 * AND AN OFFER THAT LAID NOTHING AND SAID NOTHING IS A CRASH, WHICH IS THE FORCING FUNCTION THIS WHOLE
 * MECHANISM RESTS ON. Without it a producer added later declines silently, the offer lands in
 * `BOX_PAINT_SILENT`, and the census goes on looking complete while the one number it exists to break apart
 * quietly re-forms inside it. The assert names the STEP because that is what a reader needs to find the
 * producer. It is a DCHECK and not a CHECK because every operand is this engine's own arithmetic and the
 * release arm is a census whose silent bucket is one offer wide of the truth — a wrong number rather than a
 * wrong picture. */
static bool bp_offer_done(BpState *st, PaintStep step, size_t marks_before, bool ok)
{
    BoxPaintOutcome outcome;
    unsigned r;

    DCHECKF(st->out->n >= marks_before,
            "CSS 2.1 §E.2 \"Painting order\"'s display list SHRANK across one offer — %zu marks before it and "
            "%zu after. core/paint/display_list.h only ever appends, so a list that lost a mark is this "
            "painter having been handed a different list part way through one walk",
            marks_before, st->out->n);
    if (!ok) outcome = BOX_PAINT_STOPPED;
    else if (st->out->n > marks_before) outcome = BOX_PAINT_INKED;
    else if ((st->why & BP_WHY_UNBUILT) != 0u) outcome = BOX_PAINT_UNBUILT;
    else outcome = BOX_PAINT_SILENT;
    DCHECKF(outcome != BOX_PAINT_SILENT || st->why != 0u,
            "CSS 2.1 §E.2 \"Painting order\"'s step %u was offered, appended nothing, did not stop the walk "
            "and stated no reason — so this painter declined and said why nowhere. Every producer that "
            "returns without appending calls `bp_decline` with the reason it decided on; a producer added "
            "since carries none, and the offer it served has just disappeared into `BOX_PAINT_SILENT`, which "
            "is the bucket meaning a box was looked at and correctly had no ink. BUILD the `bp_decline` call "
            "at whichever early return this step reaches, or add a `BoxPaintDecline` member for it if no "
            "existing reason is the one that applies", (unsigned)step);
    st->census->outcome[outcome]++;
    for (r = 0; r < (unsigned)BOX_PAINT_DECLINES; r++)
        if ((st->why & (1u << r)) != 0u) st->census->decline[r]++;
    return ok;
}

/* A mask's group, or one layer's in it, opened with operator `op` or closed. */
static void bp_mask_group(BpState *st, bool open, DisplayGroupOp op, bool luminance)
{
    DisplayMark mark;

    memset(&mark, 0, sizeof mark);   /* a published frame writes its marks by value, padding included */
    mark.kind = open ? DISPLAY_MARK_GROUP_BEGIN : DISPLAY_MARK_GROUP_END;
    if (open) {
        mark.opacity = 1.0;
        mark.group_op = (uint8_t)op;
        mark.group_luminance = luminance;
    }
    display_list_append(st->out, &mark);
}

/* css-masking-1 §7.8's operator, or the legacy one -webkit-mask-composite names. */
static DisplayGroupOp bp_mask_op(const char *composite)
{
    static const struct { const char *name; DisplayGroupOp op; } OP[] = {
        { "add", DISPLAY_GROUP_MASK_ADD }, { "source-over", DISPLAY_GROUP_MASK_ADD }, { "destination-over", DISPLAY_GROUP_MASK_ADD },
        { "subtract", DISPLAY_GROUP_MASK_SUBTRACT }, { "source-out", DISPLAY_GROUP_MASK_SUBTRACT },
        { "intersect", DISPLAY_GROUP_MASK_INTERSECT }, { "source-in", DISPLAY_GROUP_MASK_INTERSECT },
        { "destination-in", DISPLAY_GROUP_MASK_INTERSECT }, { "exclude", DISPLAY_GROUP_MASK_EXCLUDE },
        { "xor", DISPLAY_GROUP_MASK_EXCLUDE },
    };

    for (size_t i = 0; i < COUNTOF(OP); i++)
        if (strcmp(OP[i].name, composite) == 0) return OP[i].op;
    DFAILF("`-webkit-mask-composite: %s`: BUILD the legacy operator in RasterAlphaOp", composite);
    return DISPLAY_GROUP_MASK_ADD;
}

/* css-masking-1 §7.10 "The Mask Image Rendering Model": the layers of `el`'s mask, the bottom one first, each joined to those
   below it by its own operator, and of the open group what they cover together. A layer whose image is `none`, loading or failed
   covers nothing.
   Named residual. Not covered: a layer that names an SVG `mask` element, which covers nothing. Next diff builds: that element's
   content painted into the layer's group, by its luminance. Absence shows as: a box masked by `url(#m)` missing from its page. */
static void bp_mask(BpState *st, lxb_dom_element_t *el)
{
    size_t n = bp_layer_count(el, BP_MASK.image);
    CssPx rect[4];

    element_view_bounding_box_served_px(bp_frame(st), el, rect, BP_ASKER);
    bp_mask_group(st, true, DISPLAY_GROUP_MASK, false);
    for (size_t i = n; i-- > 0;) {
        char *composite = bp_layer_value(el, "mask-composite", i), *mode = bp_layer_value(el, "mask-mode", i),
             *image = bp_layer_value(el, BP_MASK.image, i);
        DisplayGroupOp op = i + 1 < n ? bp_mask_op(composite) : DISPLAY_GROUP_MASK_ADD;
        bool luminance = strcmp(mode, "luminance") == 0, group = op != DISPLAY_GROUP_MASK_ADD || luminance;

        if (strncmp(image, "url(\"#", 6) == 0)
            DFAIL("css-masking-1 §7.1's <mask-source> that names a `mask` element of the document is not painted: BUILD its "
                  "content as the layer's marks");
        if (group) bp_mask_group(st, true, op, luminance);
        bp_layer_image(st, &BP_MASK, i, el, el, rect, NULL);
        if (group) bp_mask_group(st, false, op, luminance);
        free(composite);
        free(mode);
        free(image);
    }
    bp_mask_group(st, false, DISPLAY_GROUP_MASK, false);
}

/* css-masking-1 §5.1's clipping region of `el` over the open group: the region as opaque marks in a mask group, whose coverage
   cuts the group's own. */
static void bp_clip_path(BpState *st, lxb_dom_element_t *el)
{
    CssBasicShapeUsed shape;
    DisplayMark m;
    DisplayPath path;

    if (!clip_path_used(bp_frame(st), el, &shape, BP_ASKER)) return;
    memset(&m, 0, sizeof m);
    m.color.space = CSS_COLOR_SPACE_SRGB;
    m.color.a = 1.0;
    bp_mask_group(st, true, DISPLAY_GROUP_MASK, false);
    if (!shape.is_path) {
        m.kind = DISPLAY_MARK_FILL_RECT;
        for (int k = 0; k < 4; k++) {
            m.rect[k] = display_px(css_px(shape.rect[k]));
            m.radii[k][0] = display_px(css_px(shape.radii[k][0]));
            m.radii[k][1] = display_px(css_px(shape.radii[k][1]));
        }
        display_list_append(st->out, &m);
    } else if (shape.path.n > 0) {
        double b[4];

        memset(&path, 0, sizeof path);
        path.v = shape.path.v;
        path.ops = (uint32_t)shape.path.n;
        path.m[0] = path.m[3] = 1.0;
        path.fill_rule = shape.evenodd ? RASTER_FILL_EVENODD : RASTER_FILL_NONZERO;
        if (raster_path_control_bounds(&shape.path, b)) {
            m.kind = DISPLAY_MARK_PATH;
            m.rect[0] = display_px(css_px(b[0]));
            m.rect[1] = display_px(css_px(b[1]));
            m.rect[2] = display_px(css_px(b[2] - b[0]));
            m.rect[3] = display_px(css_px(b[3] - b[1]));
            m.path = display_list_add_path(st->out, &path);
            display_list_append(st->out, &m);
        }
    }
    bp_mask_group(st, false, DISPLAY_GROUP_MASK, false);
    clip_path_free(&shape);
}

/* Whether `el` paints a background: CSS 2.1 §17.5.1's layers beneath the cells are transparent in most tables. */
static bool bp_has_background(lxb_dom_element_t *el)
{
    CssColor color;
    char *images;
    bool image;

    if (css_used_color(el, "background-color", &color) && color.a > 0.0) return true;
    images = css_computed_value(el, "background-image");
    image = images != NULL && strcmp(images, "none") != 0;
    free(images);
    return image;
}

/* The grid `el`, a box inside a table or the table, is laid out in. Released by the caller. */
static TableRef bp_table_grid(lxb_dom_element_t *el, TableGrid *grid)
{
    TableRef table = table_box_kind_generates_table_box(table_box_kind(css_computed_display(el))) ? table_ref_of_element(el)
                                                                                                    : table_box_table_of(el);

    table_grid_build(table, grid);
    return table;
}

/* CSS 2.1 §17.5.1's cells of level `el`, a column, column group, row or row group of the table `grid` is of: those that
   originate in it. `boxes` is that table's column boxes. */
static bool bp_table_level_holds(const TableGrid *grid, const TableColumnBoxMap *boxes, const TableGridCell *cell,
                                 lxb_dom_element_t *el)
{
    if (grid->rows[cell->row] == el) return true;
    if (cell->col < boxes->ncols && (boxes->cols[cell->col].column == el || boxes->cols[cell->col].column_group == el))
        return true;
    for (size_t i = 0; i < grid->ngroups; i++)
        if (grid->groups[i].element == el)
            return cell->row >= grid->groups[i].first && cell->row < grid->groups[i].first + grid->groups[i].nrows;
    return false;
}

/* The boxes a table step other than a cell's reads, asked under the caller's drive: the cells of the level or of the table. */
static bool bp_table_step_ask(PaintStep step, lxb_dom_element_t *el, LayoutJobDrive *d)
{
    const bool borders = step == PAINT_STEP_TABLE_BORDERS;
    TableGrid grid;
    bool ready = true;

    if (!borders && step != PAINT_STEP_COLUMN_GROUP_BACKGROUND && step != PAINT_STEP_COLUMN_BACKGROUND &&
        step != PAINT_STEP_ROW_GROUP_BACKGROUND && step != PAINT_STEP_ROW_BACKGROUND)
        return true;
    if (borders ? table_box_kind(css_computed_display(el)) == TABLE_BOX_CELL ||
                      !css_computed_keyword_is(el, "border-collapse", CSS_KEYWORD_COLLAPSE)
                : !bp_has_background(el))
        return true;
    bp_table_grid(el, &grid);
    for (size_t i = 0; i < grid.ncells && ready; i++)
        ready = grid.cells[i].box.element == NULL || element_view_client_rects_ask(grid.cells[i].box.element, d);
    table_grid_release(&grid);
    return ready;
}

/* CSS 2.1 §17.5.1 "Table layers and transparency": the background of `el`, a column, column group, row or row group, over
   "exactly the full area of all cells that originate in" it, its images positioned in the level's own box. */
static bool bp_table_level(BpState *st, lxb_dom_element_t *el)
{
    TableColumnBoxMap boxes;
    CssPx level[4], cell[4];
    TableGrid grid;
    CssColor color;
    bool any = false, colored;

    if (!bp_has_background(el)) {
        bp_decline(st, BOX_PAINT_DECLINE_TRANSPARENT);
        return true;
    }
    colored = css_used_color(el, "background-color", &color) && color.a > 0.0;
    table_column_boxes_build(bp_table_grid(el, &grid), grid.ncols, &boxes);
    for (int pass = 0; pass < 2; pass++)
        for (size_t i = 0; i < grid.ncells; i++) {
            const TableGridCell *k = &grid.cells[i];

            if (k->box.element == NULL || !bp_table_level_holds(&grid, &boxes, k, el)) continue;
            element_view_bounding_box_served_px(bp_frame(st), k->box.element, cell, BP_ASKER);
            if (pass == 0) {
                /* The level's box: the cells' it holds, of which a spanning one reaches outside it. */
                if (!any) memcpy(level, cell, sizeof level);
                for (int a = 0; a < 2 && any; a++) {
                    CssPx end = css_px_max(css_px_add(level[a], level[a + 2]), css_px_add(cell[a], cell[a + 2]));

                    level[a] = css_px_min(level[a], cell[a]);
                    level[a + 2] = css_px_sub(end, level[a]);
                }
                any = true;
            } else {
                const DisplayState prior = st->out->state;
                DisplayRRect edge;
                DisplayMark m;

                memset(&edge, 0, sizeof edge);
                memset(&m, 0, sizeof m);
                m.kind = DISPLAY_MARK_FILL_RECT;
                m.whole_px = 1;
                m.color = color;
                for (int a = 0; a < 4; a++) m.rect[a] = edge.rect[a] = display_px(cell[a]);
                if (colored) display_list_append(st->out, &m);
                display_list_narrow_clip(st->out, &edge);
                for (size_t l = bp_layer_count(el, BP_BACKGROUND.image); l-- > 0;)
                    bp_layer_image(st, &BP_BACKGROUND, l, el, el, level, NULL);
                (void)display_list_set_state(st->out, prior);
            }
        }
    table_column_boxes_release(&boxes);
    table_grid_release(&grid);
    return true;
}

/* The client coordinate of each grid line of `table` into `x` and `y` (table_border_paint.h), from its first cell's box. False
   where it has no cell. */
static bool bp_grid_lines(const BpState *st, TableRef table, const TableGrid *grid, double *x, double *y)
{
    const double dir = css_computed_keyword_is(table_ref_inherited_style(table), "direction", CSS_KEYWORD_RTL) ? -1.0 : 1.0;
    const TableGridCell *k = NULL;
    TableUsedWidths widths;
    TableUsedHeights heights;
    CssPx r[4];
    double dx, dy;

    for (size_t i = 0; i < grid->ncells && k == NULL; i++)
        if (grid->cells[i].box.element != NULL) k = &grid->cells[i];
    if (k == NULL) return false;
    element_view_bounding_box_served_px(bp_frame(st), k->box.element, r, BP_ASKER);
    table_widths(table, grid, &widths);
    table_heights(table, grid, &heights);
    x[0] = y[0] = 0.0;
    for (size_t c = 0; c < grid->ncols; c++) x[c + 1] = x[c] + dir * widths.columns[c].px;
    for (size_t i = 0; i < grid->nrows; i++) y[i + 1] = y[i] + heights.rows[i].px;
    dx = (dir > 0.0 ? r[0].px : r[0].px + r[2].px) - x[k->col];
    dy = r[1].px - y[k->row];
    for (size_t c = 0; c <= grid->ncols; c++) x[c] += dx;
    for (size_t i = 0; i <= grid->nrows; i++) y[i] += dy;
    table_heights_release(&heights);
    table_widths_release(&widths);
    return true;
}

/* CSS 2.1 §E.2's "all table borders (in tree order for separated borders)", as paint_order.h offers them. */
static bool bp_table_borders(BpState *st, lxb_dom_element_t *el)
{
    TableCollapsedBorders borders;
    double *x, *y;
    TableGrid grid;
    TableRef table;
    bool ok = true;

    if (bp_hidden(st, el)) return true;
    if (table_box_kind(css_computed_display(el)) == TABLE_BOX_CELL ||
        !css_computed_keyword_is(el, "border-collapse", CSS_KEYWORD_COLLAPSE))
        return bp_border(st, el);
    table = bp_table_grid(el, &grid);
    x = lexbor_malloc((grid.ncols + 1) * sizeof *x);
    y = lexbor_malloc((grid.nrows + 1) * sizeof *y);
    CHECK(x != NULL && y != NULL, "paint: OOM placing a table's grid lines");
    if (bp_grid_lines(st, table, &grid, x, y)) {
        table_collapsed_borders(table, &grid, &borders);
        ok = table_border_paint(&borders, x, y, st->out);
        table_collapsed_borders_release(&borders);
    }
    free(x);
    free(y);
    table_grid_release(&grid);
    return ok;
}

/* filter-effects-1 §5 "Graphic filters: the filter property": "first any filter effect is applied, then any clipping, masking and opacity". So a filtered context is two
   groups, the inner one's image filtered. The backdrop's image (filter-effects-2 §2.1 "Filtering and Clipping") is under the content in
   the outer one, cut to the border box's curve. */
static bool bp_group_begin(BpState *st, lxb_dom_element_t *el)
{
    CssKeyword mode = css_computed_keyword(el, "mix-blend-mode");
    FilterEffect *effects;
    DisplayMark m;
    CssPx rect[4];
    uint32_t n = 0;

    memset(&m, 0, sizeof m);
    m.kind = DISPLAY_MARK_GROUP_BEGIN;
    m.opacity = css_computed_opacity(el);
    if (mode != CSS_KEYWORD_NORMAL) {
        const char *blend = css_keyword_name(mode);
        CompositeOperator op = strcmp(blend, "plus-lighter") == 0 ? COMPOSITE_LIGHTER : composite_operator_of(blend, strlen(blend));

        DCHECKF(op != COMPOSITE_OPERATOR_COUNT, "`mix-blend-mode: %s` is no compositing operator", blend);
        m.blend = op != COMPOSITE_OPERATOR_COUNT ? (uint8_t)op : COMPOSITE_SOURCE_OVER;
    }
    if (css_transform_paints_apart(el)) m.plane = paint_property_tree_plane_enter(st->tree, el, BP_ASKER);
    display_list_append(st->out, &m);
    if (m.plane != 0) {
        (void)display_list_set_state(st->out, (DisplayState){ m.plane, 0 });
        bp_plane_stand(st);
    }
    if (!css_computed_filter_is_none(el, "backdrop-filter") && css_computed_keyword_is(el, "visibility", CSS_KEYWORD_VISIBLE)) {
        effects = css_computed_filter_effects(el, "backdrop-filter", &n);
        memset(&m, 0, sizeof m);
        m.kind = DISPLAY_MARK_BACKDROP;
        element_view_bounding_box_served_px(bp_frame(st), el, rect, BP_ASKER);
        for (int k = 0; k < 4; k++) m.rect[k] = display_px(rect[k]);
        bp_radii(el, rect, &m);
        m.effect = display_list_add_effects(st->out, effects, n);
        m.effect_n = n;
        lexbor_free(effects);
        if (rect[2].px > 0.0 && rect[3].px > 0.0) display_list_append(st->out, &m);
    }
    if (!css_computed_filter_is_none(el, "filter")) {
        effects = css_computed_filter_effects(el, "filter", &n);
        memset(&m, 0, sizeof m);
        m.kind = DISPLAY_MARK_GROUP_BEGIN;
        m.opacity = 1.0;
        m.effect = display_list_add_effects(st->out, effects, n);
        m.effect_n = n;
        lexbor_free(effects);
        display_list_append(st->out, &m);
    }
    return true;
}

/* Whether `step` lays its element's own box and nothing a descendant could answer for. */
static bool bp_step_is_own_box(PaintStep step)
{
    return step == PAINT_STEP_CONTEXT_BOX || step == PAINT_STEP_DESCENDANT_BOX || step == PAINT_STEP_OUTLINES ||
           step == PAINT_STEP_CONTEXT_TABLE_BACKGROUND || step == PAINT_STEP_DESCENDANT_TABLE_BACKGROUND ||
           step == PAINT_STEP_CELL_BACKGROUND;
}

static bool bp_visit(PaintStep step, lxb_dom_element_t *el, void *user)
{
    BpState *st = user;
    CssPx root_box[4];
    size_t before;

    DCHECK(st != NULL, "CSS 2.1 §E.2's walk offered a box to this painter with no state behind it");
    DCHECK(el != NULL, "CSS 2.1 §E.2's walk offered a box with no element — paint_order.h asserts that every "
                       "offer names an element of the document the walk was started in");
    st->census->offers++;
    /* CLEARED HERE AND READ AT THIS OFFER'S TAIL, so a reason one step stated cannot be counted against the
       next one. The pair is the whole of the mask's lifetime and there is no arm between them. */
    st->why = 0u;
    before = st->out->n;
    if (bp_step_is_own_box(step) && bp_hidden(st, el)) return bp_offer_done(st, step, before, true);
    switch (step) {
    /* CSS 2.1 §E.2's STEP 1 — THE CANVAS. Its FIRST item only; the second is the canvas's background IMAGE
       and is box_paint.h's first residual, which is the same missing mark kind every other step's image item
       waits on. CSS 2.1 §E.2 offers this step for the root element, and CSS 2.1 §14.2 decides whether the
       root's own background properties or its first `body` child's are the ones the canvas takes. */
    case PAINT_STEP_ROOT_BACKGROUND:
        return bp_offer_done(st, step, before, bp_canvas_background(st, el));
    /* CSS 2.1 §E.2's STEP 2, BOTH ARMS — and the ROOT CLAUSE, which is the sub-list's and therefore this
       file's. Step 2's block arm reads "background color of element UNLESS IT IS THE ROOT ELEMENT" and its
       table arm's first item carries the same clause; core/paint/paint_order.h offers step 2 for the root like
       any other context element, because the clause is a statement about the MARK and that component states
       order. CSS 2.1 §14.2 "The background" is the same sentence from the other side — "The root element does
       not paint this background again" — so painting here would be ink at the root's border box that no
       browser lays, which is WRONG rather than narrow and is the one thing a painter may not be. */
    case PAINT_STEP_CONTEXT_BOX:
        /* AND THE ROOT CLAUSE REACHES THE BACKGROUND AND NOT THE BORDER, which is why this member no longer
           shares an arm with the table one. CSS 2.1 §E.2's step 2 block arm is three items and the clause is
           written on TWO of them — "background color of element unless it is the root element", "background
           image of element unless it is the root element", "border of element" — so a root element paints no
           background here and DOES paint its border. CSS 2.1 §14.2 "The background" is the same sentence from
           the other side and is about the background alone: it moves "the background properties" onto the
           canvas and says "The root element does not paint this background again", naming nothing of §8.5's
           twelve. An arm that returned early for the root would therefore suppress ink CSS 2.1 §E.2 lays for
           every bordered root in every document. */
        /* THE CLAUSE IS A DECLINE AND IS STATED AS ONE. A root's background is not absent and is not
           unpaintable — CSS 2.1 §14.2 "The background" has already moved it onto the canvas, where
           `PAINT_STEP_ROOT_BACKGROUND` paints it — so an offer that suppresses it here has a REASON, and a
           reader who cannot see it is left to read the suppression as a transparent box. */
        if (bp_is_root_element(el)) {
            bp_decline(st, BOX_PAINT_DECLINE_ROOT_BACKGROUND);
            element_view_bounding_box_served_px(bp_frame(st), el, root_box, BP_ASKER);
            return bp_offer_done(st, step, before, bp_shadows(st, el, root_box, false) &&
                                                   bp_shadows(st, el, root_box, true) && bp_border(st, el));
        }
        return bp_offer_done(st, step, before, bp_box_decoration(st, el));
    /* CSS 2.1 §E.2's step 2 TABLE arm item 1, which carries the clause on the item itself — "table
       backgrounds (color then image) unless it is the root element". That arm's borders are its item 7 and are
       `PAINT_STEP_TABLE_BORDERS` below, offered separately with five background levels between them. */
    case PAINT_STEP_CONTEXT_TABLE_BACKGROUND:
        if (bp_is_root_element(el)) {
            bp_decline(st, BOX_PAINT_DECLINE_ROOT_BACKGROUND);
            return bp_offer_done(st, step, before, true);
        }
        return bp_offer_done(st, step, before, bp_background_color(st, el));
    /* CSS 2.1 §E.2's STEP 4, BOTH ARMS. Neither carries the root clause and neither needs one: step 4 walks a
       context's DESCENDANTS and the root element is nothing's descendant. */
    case PAINT_STEP_DESCENDANT_BOX:
        return bp_offer_done(st, step, before, bp_box_decoration(st, el));
    case PAINT_STEP_DESCENDANT_TABLE_BACKGROUND:
    /* CSS 2.1 §17.5.1 "Table layers and transparency"' SIXTH LAYER — the cells. A cell's background is its own
       box's, which is what makes it the one internal level this mark can place; the four between it and the
       table box are box_paint.h's third residual. */
    case PAINT_STEP_CELL_BACKGROUND:
        return bp_offer_done(st, step, before, bp_background_color(st, el));
    case PAINT_STEP_COLUMN_GROUP_BACKGROUND:
    case PAINT_STEP_COLUMN_BACKGROUND:
    case PAINT_STEP_ROW_GROUP_BACKGROUND:
    case PAINT_STEP_ROW_BACKGROUND:
        return bp_offer_done(st, step, before, bp_table_level(st, el));
    case PAINT_STEP_TABLE_BORDERS:
        return bp_offer_done(st, step, before, bp_table_borders(st, el));
    /* CSS 2.1 §E.2's step 6: "For each line box that the element is in: Jump to 7.2.1 for the box(es) of the element in that
       line box (in tree order)", over the lines of the container that holds them. */
    case PAINT_STEP_INLINE_LINE_BOXES: {
        bool ok;

        st->only = el;
        ok = bp_line_boxes(st, bp_lines_container(el));
        st->only = NULL;
        return bp_offer_done(st, step, before, ok);
    }
    /* CSS 2.1 §E.2's STEP 7.1 — "If the element is a block-level replaced element, then: the replaced
       content, atomically". The ONE producer `bp_replaced_content` is also what item 4's third arm of step
       7.2.1 reaches for an INLINE-level replaced element, and core/paint/paint_order.c's `po_offer_content`
       asks `po_is_inline_level` once and sends each box to exactly one of the two — so the offer is counted
       by `bp_visit` above and never a second time. */
    case PAINT_STEP_REPLACED_CONTENT:
        return bp_offer_done(st, step, before, bp_replaced_content(st, el));
    /* CSS 2.1 §E.2's STEP 7.2 — "Otherwise, for each line box of that element", whose sub-list is step 7.2.1's
       enumeration over the boxes in each of those line boxes. See `bp_line_boxes` for the two shapes of one
       formatting context and `bp_step_7_2_1` for the enumeration and for why it is performed here. */
    case PAINT_STEP_LINE_BOXES:
        return bp_offer_done(st, step, before, bp_content(st, el));
    /* css-color-4 §3.3 "Transparency: the opacity property": the context's marks go into an offscreen image the
       rasterizer composites at the computed opacity, which paint_order offered the group for being below 1. */
    case PAINT_STEP_GROUP_BEGIN:
    case PAINT_STEP_GROUP_END: {
        DisplayMark mark;

        memset(&mark, 0, sizeof mark);   /* a published frame writes its marks by value, padding included */
        if (step == PAINT_STEP_GROUP_BEGIN) return bp_offer_done(st, step, before, bp_group_begin(st, el));
        mark.kind = DISPLAY_MARK_GROUP_END;
        if (!css_computed_filter_is_none(el, "filter")) display_list_append(st->out, &mark);
        bp_clip_path(st, el);
        /* A hidden box paints no mask, and one that is not painted masks nothing (Chrome 159.0.8154.112). */
        if (css_computed_has_mask(el) && css_computed_keyword_is(el, "visibility", CSS_KEYWORD_VISIBLE)) bp_mask(st, el);
        if (bp_frame(st) != NULL && bp_frame(st)->root == el) {
            (void)display_list_set_state(st->out, paint_property_tree_plane_leave(st->tree, el));
            bp_plane_stand(st);
        }
        display_list_append(st->out, &mark);
        return bp_offer_done(st, step, before, true);
    }
    case PAINT_STEP_OUTLINES:
        bp_resizer(st, el);
        return bp_offer_done(st, step, before, bp_outline(st, el));
    }
    /* THE COMPILER IS THE REAL GUARD AND THIS IS ITS BACKSTOP. The switch above carries no `default:` label, so
       `-Wswitch` names THIS FILE at the moment core/paint/paint_order.h grows a step — which is how the eight
       table steps arrived here rather than being discovered by a document that painted nothing where a table
       was. A value that reaches this line is therefore not a step somebody added; it is a `PaintStep` outside
       the closed enum this engine writes, which is this engine's own memory. */
    DFAIL("CSS 2.1 §E.2 \"Painting order\" offered a step whose value is outside core/paint/paint_order.h's "
          "`PaintStep`. A step this painter has no arm for is caught at COMPILE time by -Wswitch, so what "
          "reaches here is not a new step but an out-of-range value");
    /* AND IT REACHES THE TAIL TOO, for the reason the release arm above states: this line is reachable in a
       release build, and an offer counted at the top of this function with no outcome recorded for it is the
       one state `box_paint_end`'s own assert cannot distinguish from a missing `bp_offer_done`
       call. There is deliberately no `default:` label on the switch — `-Wswitch` is the real guard and a
       label would silence it — so this line is where an out-of-range value lands. */
    return bp_offer_done(st, step, before, false);
}

struct BoxPaintWalk {
    BpState           st;
    PaintOrderCursor *order;    /* owned; NULL where the offers are `kept`'s, of which `at` were taken */
    KeptPaint        *kept;
    size_t            at;
    size_t            before;   /* the list's length when the walk began */
    size_t            from;     /* …and before the last offer */
    bool              ok;       /* false once an offer stopped the painter */
    bool              held;     /* `step` and `el` are the next offer, taken from `order` and not yet painted */
    PaintStep         step;
    lxb_dom_element_t *el;
    size_t            decoded;   /* how many of `st.pending` have been decoded and filled, in order */
    ImageDecodingHint *hint;     /* where the decode of `st.pending[decoded]` is, a re-derivable cache */
    CanvasFlush       *flush;    /* …and where it is a canvas's mark, the walk painting it (canvas_flush.h) */
    bool              barred;    /* the window's scroll bars are laid, as the marks from `bars[0]` to `bars[1]` */
    uint32_t          bars[2];
};

static BoxPaintWalk *bp_begin(JSContext *ctx, DisplayList *out, BoxPaintCensus *census)
{
    BoxPaintWalk *w;

    DCHECK(out != NULL, "CSS 2.1 §E.2's ink was asked for with no display list to lay it in");
    DCHECK(census != NULL,
           "CSS 2.1 §E.2's ink was asked for with nowhere to report what the walk did. A list of zero marks "
           "means two things a caller must tell apart — the walk ran and every box it offered was transparent, "
           "or the walk reached no box at all — and the census is the only thing that separates them, which is "
           "why it is required rather than optional");
    w = lexbor_calloc(1, sizeof *w);
    CHECK(w != NULL, "paint: OOM allocating CSS 2.1 §E.2's painter");
    memset(census, 0, sizeof *census);
    w->st.ctx = ctx;
    if (selection_points(ctx, node_of(document_object(ctx)), &w->st.selection)) {
        lxb_dom_element_t *host = html_editing_host_of(w->st.selection.start_node);

        w->st.has_selection = w->st.selection.start_node != w->st.selection.end_node ||
                              w->st.selection.start != w->st.selection.end;
        w->st.has_caret = !w->st.has_selection && host != NULL &&
                          focus_element_has_the_focus(ctx, lxb_dom_interface_node(host));
    }
    w->st.out = out;
    w->st.tree = paint_property_tree_builder_begin(ctx, out);
    w->st.census = census;
    w->st.why = 0u;
    w->before = out->n;
    w->ok = true;
    return w;
}

BoxPaintWalk *box_paint_begin(JSContext *ctx, lxb_dom_element_t *context_el, DisplayList *out, BoxPaintCensus *census)
{
    BoxPaintWalk *w = bp_begin(ctx, out, census);

    /* `context_el` is asserted by paint_order_begin, which owns its precondition. */
    w->order = paint_order_begin(context_el);
    return w;
}

BoxPaintWalk *box_paint_begin_kept(JSContext *ctx, KeptPaint *kept, DisplayList *out, BoxPaintCensus *census)
{
    BoxPaintWalk *w = bp_begin(ctx, out, census);

    kept_paint_index(kept);
    w->kept = kept;
    return w;
}

/* Takes the next offer from the order into the walk, once; false when the sequence is complete. box_paint_ready has passed over
   the kept ones that stand. */
static bool bp_hold_next(BoxPaintWalk *w)
{
    if (w->held) return true;
    if (w->kept == NULL) {
        w->held = paint_order_next(w->order, &w->step, &w->el);
    } else if (w->at < w->kept->n) {
        const KeptOffer *o = &w->kept->v[w->at++];

        w->held = true;
        w->step = o->step;
        w->el = o->el;
    }
    return w->held;
}

/* Passes over the kept offers that stand, one rest unit of them. False where the next is another such. */
static bool bp_pass_standing(BoxPaintWalk *w)
{
    size_t n = rest_unit_items(REST_UNIT_PAINT_KEPT_OFFERS);

    if (w->held || w->kept == NULL) return true;
    while (w->at < w->kept->n && kept_paint_stands(w->kept, w->kept->v[w->at].el)) {
        w->at++;
        if (--n == 0) return false;
    }
    return true;
}

/* CSS 2.1 §E.2's step 7.2 over `el`'s line boxes, asked before `bp_line_boxes` reads them: which shape of
   §9.4.2's context `el` holds and, for each of its runs, what line_box_text reads. */
static bool bp_container_line_boxes_ask(lxb_dom_element_t *el)
{
    BlockFlowAnonBox *v = NULL;
    BlockFlowRun whole;
    size_t n = 0, i;
    bool establishes, ready = true;

    if (!bp_outside_marker_ask(el)) return false;
    if (flex_item_display_is_flex_container(css_computed_display(el))) return bp_anon_flex_line_boxes_ask(el);
    if (bp_is_grid_container(el)) return bp_anon_grid_line_boxes_ask(el);

    if (!block_flow_establishes_inline_context_ask(el, &establishes)) return false;
    if (establishes) {
        whole.after = NULL;
        whole.end = NULL;
        return line_box_text_ask(el, whole, line_box_available_width_derived());
    }
    if (!block_flow_anonymous_boxes_ask(el, &v, &n)) return false;
    for (i = 0; i < n && ready; i++) ready = line_box_text_ask(el, v[i].run, line_box_available_width_derived());
    layout_job_scratch_free(v);
    return ready;
}

static bool bp_line_boxes_ask(lxb_dom_element_t *el)
{
    lxb_dom_element_t **cells;
    size_t n, i;
    bool ready = true;

    if (!bp_is_table_part(el)) return bp_container_line_boxes_ask(el);
    if (!box_tree_children_style_ask(el)) return false;
    n = table_box_anonymous_cells(el, &cells);
    for (i = 0; i < n && ready; i++) ready = bp_container_line_boxes_ask(cells[i]);
    layout_job_scratch_free(cells);
    return ready;
}

/* What the nested offers inside `el`'s line boxes read before bp_visit serves them: the border box of each atomic
   inline-level box on a line (CSS 2.1 §E.2 step 7.2.1 items 1-3), and for a non-replaced one every operand its
   pseudo-context's offers read. The walk follows the in-flow inline-level members bp_step_7_2_1 reaches. */
static bool bp_atomic_inlines_ask(lxb_dom_element_t *el, LayoutJobDrive *d);

/* What step 6's offer of inline box `el` reads. */
static bool bp_inline_line_boxes_ask(lxb_dom_element_t *el, LayoutJobDrive *d)
{
    lxb_dom_element_t *container = bp_lines_container(el);

    return element_view_client_rects_ask(container, d) && bp_line_boxes_ask(container) && bp_atomic_inlines_ask(el, d);
}

/* `bp_atomic_inlines_ask`'s question for member `m` of `el`'s sequence. */
static bool bp_atomic_inline_member_ask(lxb_dom_element_t *el, BoxTreeChild m, LayoutJobDrive *d)
{
    lxb_dom_element_t *box;

    /* An anonymous 'inline-table' is refused where step 7.2.1 meets it (bp_step_7_2_1). */
    if (box_tree_child_is_text(m) || box_tree_child_is_marker(m) || box_tree_child_is_table(m) ||
        m.node->type != LXB_DOM_NODE_TYPE_ELEMENT || block_flow_child_kind(el, m) != BLOCK_FLOW_CHILD_INLINE)
        return true;
    box = lxb_dom_interface_element(m.node);
    if (paint_order_inline_kind(box) != PAINT_INLINE_ATOMIC) return bp_atomic_inlines_ask(box, d);
    if (!element_view_client_rects_ask(box, d)) return false;
    if (!replaced_element_of(box).replaced) {
        PaintOrderCursor *c = paint_order_begin_atomic_inline(box);
        PaintStep step;
        lxb_dom_element_t *o;
        bool ready = true;

        while (ready && paint_order_next(c, &step, &o))
            ready = element_view_client_rects_ask(o, d) && clip_chain_ask(o, bp_clip_chain(step, o), d) &&
                    bp_table_step_ask(step, o, d) &&
                    (step != PAINT_STEP_LINE_BOXES || (bp_line_boxes_ask(o) && bp_atomic_inlines_ask(o, d))) &&
                    (step != PAINT_STEP_INLINE_LINE_BOXES || bp_inline_line_boxes_ask(o, d));
        paint_order_free(c);
        if (!ready) return false;
    }
    return true;
}

/* `bp_atomic_inlines_ask`'s question over the members of `el`'s own sequence. */
static bool bp_atomic_inline_members_ask(lxb_dom_element_t *el, LayoutJobDrive *d)
{
    BoxTreeChild m;

    for (m = box_tree_first_child(el); box_tree_child_exists(m); m = box_tree_next_sibling(el, m))
        if (!bp_atomic_inline_member_ask(el, m, d)) return false;
    return true;
}

static bool bp_atomic_inlines_ask(lxb_dom_element_t *el, LayoutJobDrive *d)
{
    lxb_dom_element_t **cells;
    size_t n, i;
    bool ready = true;

    if (!bp_is_table_part(el)) return bp_atomic_inline_members_ask(el, d);
    /* A table part's line boxes are its anonymous cells'. */
    n = table_box_anonymous_cells(el, &cells);
    for (i = 0; i < n && ready; i++) ready = bp_atomic_inline_members_ask(cells[i], d);
    layout_job_scratch_free(cells);
    return ready;
}

/* One step of painting the canvas the next pending mark waits on (core/html/html_canvas_element.h), whose straight pixels
   fill the mark's slot at the end. True then. */
static bool bp_paint_pending_canvas(BoxPaintWalk *w, const BpPendingImage *p)
{
    JSValue wrapper = element_wrap(w->st.ctx, p->el);
    CanvasBitmap b;
    uint8_t *rgba;
    size_t n, i;
    bool ended = canvas_bitmap_paint_step(w->st.ctx, wrapper, &w->flush);

    if (ended) {
        CHECK(canvas_bitmap_get(w->st.ctx, wrapper, &b) && b.painted, "a canvas's walk ended with its bitmap unpainted");
        n = (size_t)b.width * b.height;
        rgba = lexbor_calloc(n, 4);
        CHECK(rgba != NULL, "paint: OOM copying a canvas's pixels");
        for (i = 0; i < n; i++) {
            if (b.premultiplied != NULL) composite_unpremultiply(rgba + i * 4, b.premultiplied + i * 4);
            else rgba[i * 4 + 3] = 255;
        }
        thread_work_charge(THREAD_WORK_CANVAS_RASTER, n / 8);
        display_list_fill_bitmap(w->st.out, p->bitmap, rgba, n * 4);
        lexbor_free(rgba);
    }
    JS_FreeValue(w->st.ctx, wrapper);
    return ended;
}

/* One rest unit of the decode the next pending image mark waits on, filling its slot once the decode has ended
   with the frame, or leaving it empty when the decoder produced none. True when no image is left to decode. The
   elements and their records are unchanged since the walk laid the marks, by layout_job.h's memo validity. */
static bool bp_decode_pending(BoxPaintWalk *w)
{
    BpPendingImage *p;
    JSValue img;
    const uint8_t *rgba = NULL;
    uint32_t iw = 0, ih = 0;
    bool ended;

    if (w->decoded == w->st.npending) return true;
    p = &w->st.pending[w->decoded];
    if (p->canvas) {
        if (bp_paint_pending_canvas(w, p)) w->decoded++;
        if (w->decoded == w->st.npending) return true;
        METRIC_ADD(paint_decode_rests, 1);
        return false;
    }
    img = p->url != NULL
              ? style_image_bitmap(document_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(p->el)->owner_document)), p->url)
              : bp_image_record(w->st.ctx, p->el);
    DCHECK(JS_IsObject(img), "an image mark's element lost its image data while the walk that laid it rested");
    rest_unit_begin(REST_UNIT_IMAGE_DECODE_BYTES);
    ended = bitmap_image_decode_step(w->st.ctx, img, &w->hint);
    rest_unit_end();
    if (ended) {
        CHECK(bitmap_image_frame(w->st.ctx, img, &rgba, &iw, &ih), "bitmap image: an ended decode holds no frame");
        if (rgba != NULL) display_list_fill_bitmap(w->st.out, p->bitmap, rgba, (size_t)iw * ih * 4);
        w->decoded++;
    }
    JS_FreeValue(w->st.ctx, img);
    if (w->decoded == w->st.npending) return true;
    METRIC_ADD(paint_decode_rests, 1);
    return false;
}

bool box_paint_ended(BoxPaintWalk *w) { return !bp_hold_next(w); }

/* The window's scroll bars, over the page, which nothing of it reaches: Chrome clips it to what is beside them. They are laid after
   the last offer and are none, so a walk of kept offers lays its own. */
static bool bp_window_bars(BoxPaintWalk *w)
{
    JSContext *ctx = w->st.ctx;
    lxb_dom_node_t *doc = lxb_dom_interface_node(document_associated(ctx));
    const CssPx window[4] = { css_px(0.0), css_px(0.0), viewport_icb_width(ctx), viewport_icb_height(ctx) };
    const double scroll[2] = { viewport_window_scroll(ctx, false), viewport_window_scroll(ctx, true) };
    LayoutJobDrive d;
    ScrollbarSet bars;
    bool ready;

    if (w->barred) return true;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    ready = layout_job_drive_begin_resting(&d) && paint_layer_scrollbars_ask(NULL, doc, window, false, &bars);
    layout_job_drive_end(&d);
    rest_unit_end();
    if (!ready) return false;
    w->bars[0] = (uint32_t)w->st.out->n;
    bp_scrollbar_set(&w->st, &bars, (DisplayState){ 0, 0 }, 0, scroll);
    w->bars[1] = (uint32_t)w->st.out->n;
    return w->barred = true;
}

void box_paint_window_bars(const BoxPaintWalk *w, uint32_t *from, uint32_t *to)
{
    *from = w->bars[0];
    *to = w->bars[1];
}

bool box_paint_ready(BoxPaintWalk *w)
{
    LayoutJobDrive d;
    bool ready;

    DCHECK(w != NULL && w->ok, "CSS 2.1 §E.2's next offer was asked of a painter that stopped");
    DCHECK(css_cascade_record_is_held(),
           "CSS 2.1 §E.2's next offer was asked with no cascade record held — its caller asks inside the layout "
           "job the walk paints on");
    if (!bp_pass_standing(w)) return false;
    if (!bp_hold_next(w)) return bp_window_bars(w) && bp_decode_pending(w);
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    /* The offer's own reads: an outline that is not drawn reads no rectangle (bp_outline declines it first). */
    ready = layout_job_drive_begin_resting(&d) &&
            ((w->step == PAINT_STEP_OUTLINES && !bp_outline_drawn(w->el) && !bp_resizer_drawn(w->el)) ||
             element_view_client_rects_ask(w->el, &d)) &&
            clip_chain_ask(w->el, bp_clip_chain(w->step, w->el), &d) &&
            bp_table_step_ask(w->step, w->el, &d) &&
            bp_scroll_bars_ask(w->step, w->el) &&
            (w->step != PAINT_STEP_LINE_BOXES || (bp_line_boxes_ask(w->el) && bp_atomic_inlines_ask(w->el, &d))) &&
            (w->step != PAINT_STEP_INLINE_LINE_BOXES || bp_inline_line_boxes_ask(w->el, &d));
    layout_job_drive_end(&d);
    rest_unit_end();
    return ready;
}

bool box_paint_step(BoxPaintWalk *w)
{

    DCHECK(w != NULL && w->ok, "CSS 2.1 §E.2's painter was stepped after it stopped");
    /* Every element's cascade and computed values are held by the caller's record across the walk, so each is
       derived once per paint and an ancestor's inherited value is held when a descendant reads it. */
    DCHECK(css_cascade_record_is_held(),
           "CSS 2.1 §E.2's painter was stepped with no cascade record held — its caller paints inside a layout job "
           "or a computed style hold that spans the walk");
    if (!bp_hold_next(w)) {
        DCHECKF(w->decoded == w->st.npending, "a walk reached its end with %zu of its %zu image marks undecoded; "
                "box_paint_ready decodes them before it answers that the sequence is complete",
                w->st.npending - w->decoded, w->st.npending);
        return false;
    }
    w->held = false;
    w->from = w->st.out->n;
    w->ok = bp_offer(w->step, w->el, &w->st);
    return w->ok;
}

KeptOffer box_paint_offer(const BoxPaintWalk *w, size_t *at)
{
    DCHECK(!w->held && w->el != NULL, "a painter was asked which offer it painted before the first or with the next one held");
    CHECKF(w->st.out->n <= UINT32_MAX, "a paint laid %zu marks, past a kept offer's numbers", w->st.out->n);
    *at = w->at - (w->kept != NULL);
    return (KeptOffer){ w->el, w->step, (uint32_t)w->from, (uint32_t)w->st.out->n };
}

lxb_dom_element_t *const *box_paint_scrollers(const BoxPaintWalk *w, size_t *n)
{
    return paint_property_tree_scrollers(w->st.tree, n);
}

bool box_paint_end(BoxPaintWalk *w)
{
    unsigned i, sum = 0;
    bool ok;

    DCHECK(w != NULL, "CSS 2.1 §E.2's painter was ended through nothing");
    /* THE PARTS SUM TO THE TOTAL, AND THE TWO SIDES ARE WRITTEN AT DIFFERENT SITES, which is the whole of
       what makes this a check rather than a restatement. `offers` rises at the TOP of `bp_visit`, before the
       switch; an outcome is recorded at `bp_offer_done`, which every arm must route through. A `case` added
       later that returns its producer's answer directly — the shape eleven of the twelve arms here already
       look like, and therefore the shape the next one will be copied from — raises the first and not the
       second, and this is the line that says so. It is a DCHECK because both operands are this engine's own
       arithmetic and the release arm is a census that is short, which is a wrong NUMBER and not a wrong
       picture. */
    for (i = 0; i < (unsigned)BOX_PAINT_OUTCOMES; i++) sum += w->st.census->outcome[i];
    DCHECKF(sum == w->st.census->offers,
            "CSS 2.1 §E.2 \"Painting order\"'s walk made %u offer(s) and recorded %u outcome(s) for them. "
            "core/paint/box_paint.h's four outcomes PARTITION the offers, so a shortfall is an arm of "
            "`bp_visit` that answered its caller without going through `bp_offer_done` — the offer was "
            "counted and what became of it was not",
            w->st.census->offers, sum);

    /* AND THE OFFER CENSUS AGAINST THE LIST'S OWN LENGTH, WHICH IS THE ONE OPERAND THIS FILE DOES NOT
       MAINTAIN. `BOX_PAINT_INKED` is counted by comparing that length across one offer; the length itself is
       core/paint/display_list.h's. So a mark appended OUTSIDE an offer — by a producer reached from
       somewhere other than the visitor — raises one and not the other, and an offer credited with ink that
       appended none raises the other and not the one. Neither is reachable today and neither is asserted
       anywhere else. */
    /* IT IS THE ZERO-IFF-ZERO FORM AND NOT `inked <= marks`, WHICH IS FALSE AND WAS WRITTEN HERE FIRST.
       CSS 2.1 §E.2's step 7.2.1 nests a sub-offer for an inline-level replaced element INSIDE the
       `PAINT_STEP_LINE_BOXES` offer that is still open, so ONE `DISPLAY_MARK_IMAGE` is ink for two offers and
       an inequality over the whole walk is off by one per composited inline image. The biconditional
       survives the nesting exactly — a mark inside a nested offer is a mark inside its parent — and it is
       the half that catches the state this census exists for. */
    DCHECKF((w->st.out->n - (w->bars[1] - w->bars[0]) > w->before) == (w->st.census->outcome[BOX_PAINT_INKED] > 0u),
            "CSS 2.1 §E.2 \"Painting order\"'s walk laid %zu mark(s) and credited %u offer(s) with ink, and "
            "exactly one of those two is zero. Every append this component makes happens inside an offer, so "
            "ink with no inked offer is a mark laid outside the walk and an inked offer with no ink is an "
            "offer credited for a length that did not move",
            w->st.out->n - w->before, w->st.census->outcome[BOX_PAINT_INKED]);

    /* AND EVERY REASON IS BOUNDED BY THE OFFER COUNT, which is the ONE arithmetic statement the decline tally
       admits — they are NOT a partition and do not sum to anything, because one offer is one §E.2 step and a
       step's sub-list can decline twice. A reason above the offer count would be `bp_decline` having been
       counted per ITEM somewhere, which is a different population wearing this one's denominator. */
    for (i = 0; i < (unsigned)BOX_PAINT_DECLINES; i++)
        DCHECKF(w->st.census->decline[i] <= w->st.census->offers,
                "CSS 2.1 §E.2 \"Painting order\"'s walk made %u offer(s) and recorded reason %u against %u "
                "of them. Each reason counts the OFFERS that met it at least once — `bp_decline` sets a bit "
                "on a mask `bp_visit` clears per offer — so a count above the offers is that mask having "
                "been read more than once for one offer",
                w->st.census->offers, i, w->st.census->decline[i]);
    ok = w->ok;
    if (w->order != NULL) paint_order_free(w->order);
    paint_property_tree_builder_free(w->st.tree);
    free(w->hint);
    canvas_flush_destroy(w->st.ctx, w->flush);
    for (size_t k = 0; k < w->st.npending; k++) free(w->st.pending[k].url);
    free(w->st.pending);
    for (size_t k = 0; k < w->st.nstyle; k++) free(w->st.style[k].url);
    free(w->st.style);
    free(w);
    return ok;
}
