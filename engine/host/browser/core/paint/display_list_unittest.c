#include "core/paint/display_list.h"

#include <limits.h>

#include "check.h"
#include "core/graphics/raster_surface.h"
#include "core/paint/display_list_raster.h"
#include "core/image/image_decoder.h"
#include "test_forced_selftest.h"

/* @IMGMARK — CSS 2.1 §E.2 "Painting order"'s IMAGE mark, from a PNG's bytes to the surface it lands on.
 * It stands AFTER image_decoder_selftest: this row's operand is that decoder's output, so a broken decoder
 * fails at its own row first.
 *
 * WHAT IT PINS THAT NO OTHER ROW CAN. core/paint/display_list.h answers the ownership question an image kind
 * poses — the pixels are the LIST's and a mark carries an INDEX — and that answer is only worth anything if
 * the copy actually happens: the decoded buffer is FREED here while the list is still read, so a list that had
 * borrowed it reads released memory at the line below rather than in some document a
 * session later.
 *
 * THE FIXTURE IS CONSTANTS AND THE SCALES ARE THE THREE THAT DIFFER. A 1:1 composite and an INTEGER scale
 * cannot see the half-pixel sample offset — both spellings floor to the same index, which a mutation run
 * established rather than argued — so the 3-wide destination is here because it is the ONLY shape that does.
 * Its columns sample source 0,1,1 with the offset and 0,0,1 without. */
static void display_image_mark_selftest(void)
{
    /* 2x2, PNG §6.1 Table 9's colour type 2 at bit depth 8, no interlace: RED GREEN over BLUE WHITE. */
    static const uint8_t PNG_2x2[] = {
        0x89,0x50,0x4e,0x47,0x0d,0x0a,0x1a,0x0a,0x00,0x00,0x00,0x0d,
        0x49,0x48,0x44,0x52,0x00,0x00,0x00,0x02,0x00,0x00,0x00,0x02,
        0x08,0x02,0x00,0x00,0x00,0xfd,0xd4,0x9a,0x73,0x00,0x00,0x00,
        0x12,0x49,0x44,0x41,0x54,0x78,0xda,0x63,0xf8,0xcf,0xc0,0xc0,
        0x00,0xc2,0x0c,0xff,0x81,0x00,0x00,0x1f,0xee,0x05,0xfb,0xf1,
        0xab,0xba,0x77,0x00,0x00,0x00,0x00,0x49,0x45,0x4e,0x44,0xae,
        0x42,0x60,0x82
    };
    DisplayList dl;
    DisplayMark m;
    RasterSurface surf;
    DisplayListRasterCount cnt;
    uint8_t *rgba;
    uint32_t w = 0, h = 0;
    size_t n;
    uint32_t idx;
    uint8_t q[4];
    int i;
    /* THE WITNESS'S OWN COUNTERS. Every one is a plain C `size_t` this function accumulated off the
       rasterizer's own out-parameter over bytes committed above it — nothing here is read back out of the
       engine, so none of them can become concolic and silently never be written, which is the one way a
       witness fails exactly when the thing it witnesses is working. */
    size_t img_pixels = 0, img_spans = 0, clip_pixels = 0;
    /* x, destination width, and the source column the sample must land in. The 3-wide row is the
       discriminating one; the other two agree under both spellings and are here as the ordinary cases. */
    static const struct { int dw, x, want; } SAMPLE[] = {
        { 2, 0, 0 }, { 2, 1, 1 },
        { 3, 0, 0 }, { 3, 1, 1 }, { 3, 2, 1 },
        { 4, 0, 0 }, { 4, 1, 0 }, { 4, 2, 1 }, { 4, 3, 1 }
    };

    {
        ImageDecoder *d = image_decoder_new(PNG_2x2, sizeof PNG_2x2, IMAGE_DECODE_FIRST_FRAME);

        while (image_decoder_step(d) == IMAGE_DECODE_MORE) {}
        rgba = image_decoder_take_rgba(d, &n);
        if (!image_decoder_size(d, &w, &h)) w = h = 0;
        image_decoder_free(d);
    }
    CHECK(rgba != NULL && w == 2 && h == 2,
          "@IMGMARK's committed 2x2 PNG did not decode to the 2x2 its own IHDR states — this row's fixture is "
          "bytes this tree holds, so a refusal is core/image/image_decoder.c disagreeing with it");
    n = (size_t)w * h * 4;

    display_list_init(&dl);
    CHECK(display_list_bitmap_count(&dl) == 0, "a fresh display list already owns bitmaps");
    idx = display_list_add_bitmap(&dl, rgba, w, h, n);
    CHECK(idx == 0 && display_list_bitmap_count(&dl) == 1,
          "the first bitmap a list is handed did not become index 0");
    CHECK(display_list_bitmap(&dl, 0)->rgba != rgba,
          "a display list KEPT the caller's pixel pointer instead of copying it — display_list.h's "
          "`DisplayImage` refuses a borrowed lifetime outright, and the free below would make it a "
          "use-after-free in whatever document next painted an image");
    free(rgba);                 /* the decoded buffer goes FIRST — the list must still be whole below */
    CHECK(display_list_bitmap(&dl, 0)->rgba[0] == 0xff && display_list_bitmap(&dl, 0)->n == 16,
          "a display list's copy of an image did not survive its decoder being freed, which is the one thing "
          "the copy exists for");

    /* EVERY DESTINATION WIDTH IN ONE LOOP, so the three scales are one statement rather than three. */
    for (i = 0; i < (int)(sizeof SAMPLE / sizeof SAMPLE[0]); i++) {
        static const uint8_t WANT[2][3] = { { 0xff, 0x00, 0x00 }, { 0x00, 0xff, 0x00 } };
        DisplayList one;

        display_list_init(&one);
        CHECK(display_list_add_bitmap(&one, display_list_bitmap(&dl, 0)->rgba, 2, 2, 16) == 0,
              "@IMGMARK's per-width list did not issue index 0");
        memset(&m, 0, sizeof m);
        m.kind = DISPLAY_MARK_IMAGE;
        m.image.orientation = IMAGE_ORIENTATION_TOP_LEFT;
        m.rect[2].px = SAMPLE[i].dw;
        /* THE DESTINATION IS TWO ROWS TALL AND NOT ONE, which is not a detail: a 1-row destination makes the
           vertical sample `(0 + 0.5) * 2 / 1`, which is 1 and reads the source's SECOND row — so a fixture
           written a row shorter would compare row 0's colours against row 1's pixels and fail a correct
           sampler. Two rows put the sample at 0.5, which floors into row 0. */
        m.rect[3].px = 2;
        display_list_append(&one, &m);
        raster_surface_init(&surf, SAMPLE[i].dw, 2);
        cnt.marks = 0; cnt.spans = 0; cnt.pixels = 0;
        display_list_raster(&one, 1.0, &surf, &cnt);
        CHECKF(cnt.marks == 1 && cnt.pixels == (size_t)SAMPLE[i].dw * 2,
               "@IMGMARK composited %zu pixels into a %dx2 destination", cnt.pixels, SAMPLE[i].dw);
        img_pixels += cnt.pixels;
        img_spans += cnt.spans;
        raster_surface_get(&surf, SAMPLE[i].x, 0, q);
        CHECKF(q[0] == WANT[SAMPLE[i].want][0] && q[1] == WANT[SAMPLE[i].want][1]
               && q[2] == WANT[SAMPLE[i].want][2] && q[3] == 0xff,
               "@IMGMARK: 2 source pixels into a %d-wide destination put %02x%02x%02x at column %d where "
               "source column %d says %02x%02x%02x. A whole row shifted toward the origin is the HALF-PIXEL "
               "SAMPLE OFFSET missing from core/paint/display_list_raster.c's sampler — it is invisible at "
               "1:1 and at any integer scale, so the 3-wide row above is the one that catches it",
               SAMPLE[i].dw, q[0], q[1], q[2], SAMPLE[i].x, SAMPLE[i].want,
               WANT[SAMPLE[i].want][0], WANT[SAMPLE[i].want][1], WANT[SAMPLE[i].want][2]);
        raster_surface_free(&surf);
        display_list_free(&one);
        CHECK(one.img == NULL && one.img_n == 0 && one.v == NULL,
              "display_list_free left a list holding one of its two arrays — display_list.h's contract is "
              "that freeing the list frees EVERYTHING the list is, and the pixels are part of that");
    }

    /* Each EXIF orientation draws the 2x2 red, green / blue, white bitmap as Blink's TransformFromDefault does:
       the four drawn pixels, top row first, name these source colours. */
    {
        static const uint8_t COLOUR[4][3] = { { 0xff, 0, 0 }, { 0, 0xff, 0 }, { 0, 0, 0xff }, { 0xff, 0xff, 0xff } };
        static const int DRAWN[8][4] = { { 0, 1, 2, 3 }, { 1, 0, 3, 2 }, { 3, 2, 1, 0 }, { 2, 3, 0, 1 },
                                         { 0, 2, 1, 3 }, { 2, 0, 3, 1 }, { 3, 1, 2, 0 }, { 1, 3, 0, 2 } };

        for (i = 0; i < 8; i++) {
            DisplayList one;

            display_list_init(&one);
            CHECK(display_list_add_bitmap(&one, display_list_bitmap(&dl, 0)->rgba, 2, 2, 16) == 0,
                  "@IMGMARK's orientation list did not issue index 0");
            memset(&m, 0, sizeof m);
            m.kind = DISPLAY_MARK_IMAGE;
            m.image.orientation = (ImageOrientation)(i + 1);
            m.rect[2].px = 2;
            m.rect[3].px = 2;
            display_list_append(&one, &m);
            raster_surface_init(&surf, 2, 2);
            cnt.marks = 0; cnt.spans = 0; cnt.pixels = 0;
            display_list_raster(&one, 1.0, &surf, &cnt);
            for (int k = 0; k < 4; k++) {
                const uint8_t *want = COLOUR[DRAWN[i][k]];

                raster_surface_get(&surf, k % 2, k / 2, q);
                CHECKF(q[0] == want[0] && q[1] == want[1] && q[2] == want[2] && q[3] == 0xff,
                       "@IMGMARK: orientation %d drew %02x%02x%02x at %d,%d where TransformFromDefault puts "
                       "%02x%02x%02x", i + 1, q[0], q[1], q[2], k % 2, k / 2, want[0], want[1], want[2]);
            }
            raster_surface_free(&surf);
            display_list_free(&one);
        }
    }

    /* A MARK OUTSIDE ITS RECTANGLE WRITES NOTHING, which is the fill's clipping and not this sampler's — the
       row is here because an image sink that ignored coverage would pass every colour test above. */
    {
        DisplayList off;

        display_list_init(&off);
        CHECK(display_list_add_bitmap(&off, display_list_bitmap(&dl, 0)->rgba, 2, 2, 16) == 0,
              "@IMGMARK's clipping list did not issue index 0");
        memset(&m, 0, sizeof m);
        m.kind = DISPLAY_MARK_IMAGE;
        m.image.orientation = IMAGE_ORIENTATION_TOP_LEFT;
        m.rect[0].px = 2; m.rect[1].px = 2; m.rect[2].px = 2; m.rect[3].px = 2;
        display_list_append(&off, &m);
        raster_surface_init(&surf, 6, 6);
        cnt.marks = 0; cnt.spans = 0; cnt.pixels = 0;
        display_list_raster(&off, 1.0, &surf, &cnt);
        clip_pixels = cnt.pixels;
        raster_surface_get(&surf, 0, 0, q);
        CHECKF(q[3] == 0, "@IMGMARK wrote alpha %u at (0,0) for a mark whose rectangle starts at (2,2)", q[3]);
        raster_surface_get(&surf, 2, 2, q);
        CHECK(q[3] == 0xff, "@IMGMARK left the first pixel of its own rectangle untouched");
        raster_surface_free(&surf);
        display_list_free(&off);
    }

    /* THE WITNESS, ON STDOUT THE BUILD LOG CAPTURES — the one row this arc did not have, and the reason it
       did not is worth stating because it is the reason it was owed. Every number this fixture can derive is
       PINNED by a CHECK above, so there was no document-dependent residue to print and no row got written;
       and a witness is not for the residue. Without one, a run in which all thirteen assertions above hold
       and a run in which this function was never called are THE SAME SILENCE, which is the weakest evidence a
       fix can produce — every sibling arc in this file says so at its own row and this one alone could not be
       scored. ON AN ARTIFACT BUILT BEFORE THIS ROW EXISTED IT IS ABSENT ENTIRELY: `grep -c '@IMGMARK samples'`
       over a run's output answers 0 rather than a row of zeros, which is this row's own control and is the
       same one every `@PAINT` row in this file carries. THE FIRST TOKEN IS PART OF THAT CONTROL and a bare
       `grep -c '@IMGMARK'` is NOT it — this marker is also the NAME every assertion above puts in front of
       its own message, so a bare count answers 1 for a clean run and 1 for a crashed one, which is the two
       states a control exists to separate.
       `pixels` AND `bitmaps` ARE ASSERTED ABOVE AND ARE PRINTED ANYWAY, for the reason `@PAINT tail` gives
       about `strays`: a reader sees the number the CHECK stands on rather than inferring it from the absence
       of a crash. `spans` AND `clip_pixels` ARE THE RESIDUE — the rasterizer decides how many spans a scaled
       image costs and how many pixels a clipped mark covers, and nothing here asserts either, so those two
       are what a comparison across two artifacts of this one fixture actually reads. */
    printf("@IMGMARK samples=%d pixels=%zu spans=%zu bitmaps=%zu clip_pixels=%zu\n",
           (int)(sizeof SAMPLE / sizeof SAMPLE[0]), img_pixels, img_spans,
           display_list_bitmap_count(&dl), clip_pixels);

    display_list_free(&dl);
    display_list_free(&dl);     /* display_list.h: a double free is not reachable */
}

TF_SELFTEST(display_image_mark_selftest);

/* A SHADOW mark's green channel over white, at pixels of Chrome for Testing 159.0.8154.112's screenshot of the same boxes:
   an outer shadow of a square box, one of a box with 30px corners at half alpha, and an inset one with an offset and a
   spread, whose opening and padding box are given as the painter gives them, and one of a small blur. */
static void display_shadow_mark_selftest(void)
{
    static const struct {
        double area[5], box[5], blur, color[4];     /* x, y, width, height and radius */
        int inset, at[7][3];
    } T[] = {
        { { 60, 60, 100, 60, 0 }, { 60, 60, 100, 60, 0 }, 20, { 0, 0, 0, 1 }, 0,
          { { 110, 40, 251 }, { 110, 50, 213 }, { 110, 59, 133 }, { 110, 60, 255 }, { 50, 50, 248 }, { 0, 0, 255 }, { 219, 179, 255 } } },
        { { 60, 70, 100, 60, 30 }, { 60, 60, 100, 60, 30 }, 40, { 0, 0, 0, 0.5 }, 0,
          { { 110, 65, 255 }, { 110, 130, 194 }, { 70, 125, 212 }, { 50, 115, 232 }, { 110, 119, 255 }, { 0, 0, 255 }, { 219, 0, 255 } } },
        { { 63, 63, 94, 54, 9 }, { 68, 70, 90, 50, 7 }, 10, { 1, 0, 0, 1 }, 1,
          { { 110, 64, 30 }, { 110, 68, 96 }, { 110, 72, 179 }, { 110, 115, 213 }, { 65, 90, 76 }, { 155, 90, 179 }, { 70, 69, 65 } } },
        { { 60, 60, 100, 60, 9 }, { 60, 60, 100, 60, 9 }, 2, { 0, 0, 0, 1 }, 0,
          { { 110, 59, 188 }, { 110, 58, 242 }, { 110, 57, 255 }, { 59, 90, 188 }, { 110, 120, 188 }, { 110, 121, 242 }, { 110, 60, 255 } } },
    };

    for (size_t i = 0; i < sizeof T / sizeof T[0]; i++) {
        DisplayListRasterCount count = { 0 };
        RasterSurface surf;
        DisplayRRect box;
        DisplayList dl;
        DisplayMark m;
        uint8_t q[4];

        memset(&m, 0, sizeof m);
        memset(&box, 0, sizeof box);
        display_list_init(&dl);
        for (int k = 0; k < 4; k++) {
            m.rect[k].px = T[i].area[k];
            box.rect[k].px = T[i].box[k];
            m.radii[k][0].px = m.radii[k][1].px = T[i].area[4];
            box.radii[k][0].px = box.radii[k][1].px = T[i].box[4];
        }
        m.kind = DISPLAY_MARK_SHADOW;
        m.shadow_inset = (uint8_t)T[i].inset;
        m.whole_px = 1;
        m.blur.px = T[i].blur;
        m.color = css_color_make(CSS_COLOR_SPACE_SRGB, T[i].color[0], T[i].color[1], T[i].color[2], T[i].color[3], 0, true);
        m.shadow_box = display_list_add_shadow_box(&dl, &box);
        display_list_append(&dl, &m);
        raster_surface_init(&surf, 220, 180);
        memset(surf.px, 255, raster_surface_bytes(&surf));
        display_list_raster(&dl, 1.0, &surf, &count);
        for (int k = 0; k < 7; k++) {
            raster_surface_get(&surf, T[i].at[k][0], T[i].at[k][1], q);
            CHECKF(abs(q[1] - T[i].at[k][2]) <= 1, "shadow %zu is %u at (%d, %d), where Chrome 159 paints %d", i, q[1],
                   T[i].at[k][0], T[i].at[k][1], T[i].at[k][2]);
        }
        raster_surface_free(&surf);
        display_list_free(&dl);
    }
}

TF_SELFTEST(display_shadow_mark_selftest);

/* Where a box's edges are drawn: the first and one past the last inked column and row of Chrome for Testing
   159.0.8154.112's screenshot of a background, a border and a shadow of hard edges at fractional positions. */
static void display_whole_px_selftest(void)
{
    static const struct { DisplayMarkKind kind; double rect[4]; int want[4]; } T[] = {
        { DISPLAY_MARK_FILL_RECT, { 10.5, 10.25, 40.296875, 20.390625 }, { 11, 10, 51, 31 } },
        { DISPLAY_MARK_BORDER, { 70.390625, 10.59375, 40, 20 }, { 70, 11, 110, 31 } },
        { DISPLAY_MARK_SHADOW, { 70.5, 50.5, 40.5, 20.5 }, { 74, 54, 114, 74 } },
        { DISPLAY_MARK_FILL_RECT, { 10.4, 10.4, 0.2, 0.05 }, { 10, 0, 11, 0 } },
    };

    for (size_t i = 0; i < sizeof T / sizeof T[0]; i++) {
        DisplayListRasterCount count = { 0 };
        int got[4] = { INT_MAX, INT_MAX, 0, 0 };
        RasterSurface surf;
        DisplayRRect box;
        DisplayList dl;
        DisplayMark m;

        memset(&m, 0, sizeof m);
        memset(&box, 0, sizeof box);
        display_list_init(&dl);
        for (int k = 0; k < 4; k++) m.rect[k].px = box.rect[k].px = T[i].rect[k];
        m.kind = T[i].kind;
        m.whole_px = 1;
        m.color = css_color_make(CSS_COLOR_SPACE_SRGB, 0, 0, 0, 1, 0, true);
        for (int k = 0; k < 4; k++) {
            m.side[k].color = m.color;
            m.side[k].style = DISPLAY_BORDER_STYLE_SOLID;
            m.side[k].width.px = 2;
        }
        if (m.kind == DISPLAY_MARK_SHADOW) {
            m.rect[0].px += 3;
            m.rect[1].px += 3;
            m.shadow_box = display_list_add_shadow_box(&dl, &box);
        }
        display_list_append(&dl, &m);
        raster_surface_init(&surf, 130, 90);
        display_list_raster(&dl, 1.0, &surf, &count);
        for (int y = 0; y < 90; y++)
            for (int x = 0; x < 130; x++) {
                uint8_t q[4];

                raster_surface_get(&surf, x, y, q);
                if (q[3] == 0) continue;
                CHECKF(q[3] == 255, "box %zu's pixel (%d, %d) is partly covered, %u", i, x, y, q[3]);
                if (x < got[0]) got[0] = x;
                if (y < got[1]) got[1] = y;
                if (x >= got[2]) got[2] = x + 1;
                if (y >= got[3]) got[3] = y + 1;
            }
        if (got[2] == 0) got[0] = got[1] = 0;
        if (T[i].want[1] == T[i].want[3]) CHECKF(got[2] == 0, "box %zu has no height and drew to row %d", i, got[3]);
        else CHECKF(!memcmp(got, T[i].want, sizeof got), "box %zu covers (%d, %d) to (%d, %d), where Chrome 159 covers (%d, %d) "
                    "to (%d, %d)", i, got[0], got[1], got[2], got[3], T[i].want[0], T[i].want[1], T[i].want[2], T[i].want[3]);
        raster_surface_free(&surf);
        display_list_free(&dl);
    }
}

TF_SELFTEST(display_whole_px_selftest);
