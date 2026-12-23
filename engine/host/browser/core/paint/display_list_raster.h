/* THE INK BECOMING PIXELS — the JOIN between core/paint/display_list.h's marks and core/graphics/
 * raster_surface.h's bitmap, and the component that answers WHERE a display list's ink is drawn.
 *
 * THE EXTENT IS AN OPERAND AND IS NOT A FIELD ON A LIST, AND THAT IS THE DECISION THIS COMPONENT EXISTS TO
 * MAKE. The design a reader arrives with is that a `DisplayList` should carry the size of the image it comes
 * to, and THREE separate things refuse it.
 *   - core/paint/display_list.h says so in its own words while arguing the opposite point: "a region is the
 *     SURFACE's and a list is not a surface". What it goes on to argue is why the CANVAS MARK carries a
 *     rectangle — for `display_list_env`'s union and for the world the ink belongs to — and it says in the
 *     same breath that the rectangle is "never the extent of the fill".
 *   - A LIST MAY HOLD SEVERAL STACKING CONTEXTS' INK. core/paint/box_paint.h's entry appends rather than
 *     replaces, expressly "so a caller composing several contexts into one surface keeps the order it
 *     composed them in" — so an extent field would be written once per context and which of those writes
 *     wins is a question nothing answers.
 *   - AND DERIVING ONE FROM THE MARKS IS WRONG RATHER THAN MERELY ABSENT. An extent that is the union of the
 *     ink makes the IMAGE SIZE a function of the INK, so two documents with different ink rasterize at two
 *     sizes and their checksums are not comparable — which destroys the one oracle core/graphics/
 *     rasterizer.h names: "this document must render identically to that one, a comparison inside one
 *     engine". The region is a fact about the DOCUMENT and not about what happens to be painted on it.
 * A LIST WITH NO CANVAS MARK CARRIES NO REGION AT ALL, which is the case that makes this concrete rather
 * than theoretical: a document whose root background is transparent lays no `DISPLAY_MARK_FILL_CANVAS`, and
 * its rendered region is the same one every other document on this medium has. So the region is CSS 2.1
 * §2.3.1 "The canvas"'s, it is answered by the ONE derivation that already answers it —
 * `viewport_canvas_region` — and it arrives here as a SURFACE the caller has already sized. There is
 * deliberately no entry here that reads a viewport.
 *
 * THE CANVAS KIND'S RECTANGLE IS READ BY NOTHING BELOW, AND THAT IS THE DESIGN. CSS 2.1 §2.3.1 says "The
 * canvas is infinite for each dimension of the space, but rendering generally occurs within a finite region
 * of the canvas, established by the user agent according to the target medium", and CSS 2.1 §E.2 "Painting
 * order"'s step 1 asks for "background color of element over the entire canvas" — so the AREA is unbounded
 * and the intersection of an unbounded area with a finite surface is THE WHOLE SURFACE. A canvas mark
 * therefore fills every pixel, whatever its rectangle says, which is core/paint/display_list.h's own rule
 * that "A rasterizer whose own region is larger must EXTEND a canvas fill and must NOT extend a rectangle
 * fill". A reader who "fixes" this by filling the mark's rectangle has made a surface larger than the
 * region come out with an unpainted border, and one smaller come out identical — so the defect is invisible
 * at the one size this host currently establishes.
 *
 * A RECTANGLE IS FILLED THROUGH THE PATH ROAD AND NOT BY A SCANLINE LOOP OF THIS COMPONENT'S OWN, which is
 * the one place a reader is invited to save an allocation and must not. core/graphics/rasterizer.h states
 * the reason about its own two fill rules and it is the same reason here: "Two implementations would be two
 * answers to one question, free to disagree about the pixel where it matters most". A rectangle whose edges
 * do not land on pixel boundaries has FRACTIONAL COVERAGE at every edge pixel, and a coverage written here
 * would be a second answer to the question core/graphics/rasterizer.c already answers analytically. What
 * makes the reuse free is that `raster_path_rect` takes four doubles and no realm — core/graphics/
 * raster_path.h names exactly this consumer, "The display-list consumer has NO JS PATH AT ALL" — so the
 * rectangle is stated directly and the fill is the engine's one fill.
 * THE RULE IS `RASTER_FILL_NONZERO` AND THE CHOICE IS NOT OBSERVABLE HERE: a single rectangle has a crossing
 * count of 0 or ±1 at every point, which HTML §4.12.5.1 "The 2D rendering context"'s two rules answer
 * identically. It is named rather than picked because it is that section's `CanvasFillRule` default.
 * AND THE ARC RESIDUAL core/graphics/raster_path.c CARRIES DOES NOT REACH THIS ROAD. That record narrows the
 * byte-for-byte agreement of two HOSTS to paths with no `CANVAS_PATH_OP_ARC` in them, because a vertex off
 * `cos` and `sin` is a function of the platform's math library. Every shape this component draws is MOVE,
 * three LINEs and a CLOSE — `raster_path_rect`'s own spelling for the two fill kinds, and the same four
 * vertices stated directly for each of a border's mitred wedges — and `raster_path_flatten` takes those three
 * opcodes to `rp_emit` alone, where the `cos`, `sin`, `hypot` and `sqrt` calls sit in `rp_flatten_arc`,
 * `rp_quad_segments` and `rp_bezier_segments`. That is why a BORDER SIDE IS A QUADRILATERAL RATHER THAN AN
 * OUTLINE, and why the first `<border-style>` that needs a curve — css-backgrounds-3 §3.2 "Line Patterns: the
 * border-style properties"' `dotted`, "A series of round dots" — is the first that does not land here.
 *
 * THE SCALE IS AN OPERAND FOR core/graphics/raster_path.h's OWN REASON. That header says "EVERY COORDINATE
 * HERE IS A DEVICE PIXEL AND NOTHING HERE APPLIES A MATRIX ... There is exactly one transform in the road and
 * it is at the rendering context" — and this road has no rendering context, so this is where the one
 * transform is. A display list's rectangles are CSS pixels in CSSOM VIEW §6 "Extensions to the Element
 * Interface"' client coordinates and a surface is device pixels, and the ratio between them is
 * core/frame/viewport.h's `devicePixelRatio`. It is passed rather than read for the reason
 * core/paint/display_list.h gives about the region: a rasterizer that asked a realm for an environment fact
 * would read whichever world it happened to be standing in, when two arms of one fork have two viewports.
 *
 * THE COUNT IS REQUIRED AND NOT OPTIONAL, which is core/paint/box_paint.h's argument for its own `offers`
 * one component over. A surface with no ink on it means three different things a caller must tell apart —
 * the list was empty, every mark was transparent, or every mark fell outside the surface — and those take
 * opposite work. A caller handed only the bitmap cannot separate them, and a number that cannot separate an
 * ABSENCE from a ZERO is the shape CLAUDE.md names by hand. So the entry crashes rather than accepting
 * nowhere to put it.
 *
 * A BORDER'S FOUR SIDES ARE MITRED WEDGES AND THE CORNER IS WHY. Four side RECTANGLES overlap in a square at
 * every corner, so a box with two border colours comes out with one painted over the other in a square whose
 * winner is whichever loop ran last — WRONG ink rather than narrow ink, and the reason the rect-only shortcut
 * could not draw a border at all. A wedge runs from a side's own outer edge to the padding edge and meets its
 * two neighbours on the DIAGONAL through the padding-edge corner, which partitions the border area with no
 * overlap and no gap. THE STANDARD LEAVES THE SHAPE AND SAYS SO: css-backgrounds-3 §3.2 "Line Patterns: the
 * border-style properties" ends "Note: This specification does not define how borders of different styles
 * should be joined in the corner", which is the note that reaches a corner with NO RADIUS and is therefore
 * this component's; css-backgrounds-3 §4.4 "Color and Style Transitions" sits inside §4 "Rounded Corners" and
 * constrains the region for a corner that has radii, then leaves the shape in the same terms — "However it is
 * not defined what these transitions look like or what function maps from this ratio to a point on the
 * curve". At a zero radius §4.4's "smallest rectangle that contains both border radii as well as the center
 * of the inner curve" IS the square between the border-box corner and the padding-edge corner, and the
 * diagonal lies inside it, so the mitre satisfies §4.4's MUST as well. THE PARTITION IS ASSERTED rather than
 * argued: the four wedges' shoelace areas are held to `w*h - (w-l-r)*(h-t-b)`, a number written out of the
 * EXTENTS and sharing no term with the vertices, and four rectangles fail it by exactly (l+r)(t+b).
 *
 * Named residual: `dotted` and `dashed` are not drawn; each needs a rhythm css-backgrounds-3 §3.2 "Line
 * Patterns: the border-style properties" leaves to the agent ("There is no control over the spacing of the dots
 * and dashes, nor over the length of the dashes"), and `dotted`'s round dots are the first ink here that needs
 * `cos` and `sin`. Next diff builds `dashed` as Blink's DrawDashedOrDottedBoxSide spaces it, each dash cut by
 * `dlr_border_subwedge`'s neighbour in the other axis. Absence shows as a dev build aborting at the first
 * dotted or dashed side and a release build leaving that side unpainted. The other eight values are drawn:
 * `none`/`hidden` have no width, `solid` and `double` are bands, and the four 3-D styles are bands in the tones
 * Blink's BoxBorderPainter derives (core/css/css_color.h's Dark and Light). */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_DISPLAY_LIST_RASTER_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_DISPLAY_LIST_RASTER_H

#include <stdbool.h>
#include <stddef.h>

#include "core/css/css_length.h"
#include "core/graphics/raster_surface.h"
#include "core/paint/display_list.h"
#include "core/paint/display_list_places.h"

/* THE DEVICE DIMENSIONS OF A SURFACE THAT RENDERS `region`, which is the one place the CSS-pixel-to-device-
   pixel rounding is decided. Only `region[2]` and `region[3]` are read: the extent of a rectangle is the same
   number wherever its origin is, and CSS 2.1 §10.1 "Definition of "containing block"" puts this particular
   one at the canvas origin anyway.
   IT ROUNDS UP. A surface that COVERS the region loses no ink at its right and bottom edges, where one that
   truncated would drop a partly-covered column and a partly-covered row — and the ink that lands there is
   exactly CSS 2.1 §E.2's step 1 fill, which reaches every pixel of the region by construction. */
void display_list_raster_region_size(const DisplayPx region[4], double device_px_per_css_px,
                                     int *width, int *height);

/* WHAT A RASTERIZATION DID, in three numbers that separate the states a bitmap cannot. `marks` is the marks
   composited, `spans` the runs core/graphics/rasterizer.h's fill emitted over all of them, and `pixels` the
   pixels those runs HANDED to the surface — which is core/graphics/raster_surface.h's own meaning for that
   word and counts a pixel once per mark that covers it, so a list whose marks overlap reports more pixels
   than the surface has. */
typedef struct {
    size_t marks;
    size_t spans;
    size_t pixels;
} DisplayListRasterCount;

/* COMPOSITE EVERY MARK OF `dl` ONTO `surface`, in the order CSS 2.1 §E.2 "Painting order" offered them, at
   `device_px_per_css_px` device pixels per CSS pixel, writing what it did to `count`.
   `surface` IS APPENDED TO RATHER THAN CLEARED — nothing here calls `raster_surface_init` — so a caller
   composing several stacking contexts' lists onto one bitmap gets CSS 2.1 §E.2's sequence across all of
   them, which is the same property core/paint/box_paint.h's entry has over the list itself.
   `count` IS REQUIRED for the reason the header gives, and is written even when nothing is drawn. */
void display_list_raster(const DisplayList *dl, double device_px_per_css_px, RasterSurface *surface,
                         DisplayListRasterCount *count);

/* Where a `DISPLAY_MARK_SURFACE`'s picture comes from, as Chromium's SurfaceAggregator resolves an embedded
   surface when it composites rather than when the embedder paints. A mark names a child navigable, and
   `document` answers its active document now (0 for none), since the child can navigate without its embedder
   painting again. `foreign` answers whether another instance paints child document `doc`, so only the zone may
   composite it. Otherwise `picture` rasterizes the child's rendering at `s` device pixels per CSS pixel into
   `out`, which it initialises at the device origin and the caller frees on every arm, and answers false where
   the child has no picture in this world. */
typedef struct DisplaySurfaceSource DisplaySurfaceSource;
struct DisplaySurfaceSource {
    uint32_t (*document)(const DisplaySurfaceSource *src, uint32_t navigable);
    bool (*foreign)(const DisplaySurfaceSource *src, uint32_t doc);
    bool (*picture)(const DisplaySurfaceSource *src, uint32_t doc, double s, RasterSurface *out);
    void *cx;
};

/* A list rasterized as layers for the zone to compose, as Blink's PaintArtifactCompositor cuts paint chunks into
   layers around a foreign layer: each foreign surface ends the picture before it, and an opacity group holding one
   becomes a GROUP_BEGIN/GROUP_END pair the zone blends, since the instance cannot hold the child's pixels. */
typedef enum {
    DISPLAY_LAYER_PICTURE = 0,  /* `picture`: the ink between two cuts, over the whole target */
    DISPLAY_LAYER_SURFACE,      /* `doc`'s picture, its origin on device pixel (ox, oy), clipped to `clip`/`radii` */
    DISPLAY_LAYER_GROUP_BEGIN,  /* the layers up to the matching end composite as one image at `opacity` */
    DISPLAY_LAYER_GROUP_END
} DisplayLayerKind;

/* A clip over a layer that moves with other things than it does: device x0, y0, x1, y1, infinite where it does not cut. */
typedef struct {
    DisplayMover mover;
    double       rect[4];
} DisplayLayerClip;

typedef struct {
    DisplayLayerKind kind;
    RasterSurface    picture;
    uint32_t         doc;
    int              ox, oy;
    double           clip[4];      /* device x0, y0, x1, y1 */
    double           radii[4][2];  /* device corner radii, top-left first, each horizontal then vertical */
    double           opacity;
    DisplayMover     mover;        /* of a layer of display_list_raster_ahead */
    DisplayLayerClip *apart;       /* …and the `apart_n` clips over it that move apart from it, owned */
    size_t           apart_n;
} DisplayLayer;

/* The layers in paint order, owned. A zeroed struct is an empty sequence. */
typedef struct {
    DisplayLayer *v;
    size_t        n, cap;
} DisplayLayers;

void display_layers_free(DisplayLayers *layers);

/* `seq` rasterized into `layers` (empty on entry), each picture a surface of `width` x `height` device pixels at
   (x, y); with no foreign surface the result is one picture, the image `display_list_raster_embedding` draws. `scroll` is
   where the window and each scroll container of its lists are scrolled to, which display_list_draws_scroll answered for, or
   NULL for where they were when it was painted (core/paint/display_list_places.h). */
void display_list_raster_layers(const DisplaySequence *seq, double device_px_per_css_px, const double (*scroll)[2],
                                const DisplaySurfaceSource *surfaces, int x, int y, int width, int height,
                                DisplayLayers *layers, DisplayListRasterCount *count);

/* A picture of more of the page than the window shows, which whoever shows it scrolls before the page is painted again, as
   Chromium's compositor scrolls the tiles beyond a layer's visible rectangle. Its layers are cut also where the marks change
   what they move with (DisplayMover), each picture no larger than its ink. A `held` rectangle, device x0, y0, x1, y1 moving
   with `mover`, is where a wheel may scroll something other than the window: a scroll container with somewhere to go, or a child
   navigable. */
typedef struct {
    DisplayMover mover;
    uint32_t     list, scroller;   /* whose it is; scroller 0 for a child navigable */
    double       rect[4];
} DisplayHeld;
typedef struct {
    DisplayLayers layers;
    DisplayHeld  *held;
    size_t        held_n, held_cap;
    const char   *why;   /* of a page that cannot be scrolled so, what of it cannot */
} DisplayAhead;
void display_ahead_free(DisplayAhead *ahead);

/* `seq` rasterized into `out` (empty on entry) for a window of `width` x `height` device pixels, with `above` and `below` of the
   page past its edges. `scroll_end` is how far the person's input scrolls the window and each scroll container, as `scroll` is
   numbered. False, nothing drawn and `out->why` stated, where a mark's ink is another at another scroll position of the window.
   Named residual. Not covered: a group whose marks move apart, a rounded clip that moves apart from what it cuts, a backdrop
   filter or a blend mode over what a layer before it holds, and a layer group. Next diff builds: groups and backdrops on the
   layers, which the zone composes. Absence shows as: a page with a blurred sticky header scrolling only as fast as it is
   painted. */
bool display_list_raster_ahead(const DisplaySequence *seq, double device_px_per_css_px, const double (*scroll)[2],
                               const double *scroll_end, const DisplaySurfaceSource *surfaces, int width, int height,
                               int above, int below, DisplayAhead *out, DisplayListRasterCount *count);

/* `display_list_raster` over lists that may embed surfaces, each resolved through `surfaces` and composited at
   its mark's place in the order. `display_list_raster` is this with no source, for a list that holds none. */
void display_list_raster_embedding(const DisplaySequence *seq, double device_px_per_css_px, const double (*scroll)[2],
                                   const DisplaySurfaceSource *surfaces, RasterSurface *surface,
                                   DisplayListRasterCount *count);

#endif /* ENGINE_HOST_BROWSER_CORE_PAINT_DISPLAY_LIST_RASTER_H */
