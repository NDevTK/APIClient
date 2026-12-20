#include "core/image/image_decoder.h"

#include "check.h"
#include "fixture/image_decode_vectors.h"
#include "core/crypto/secure_hash.h"
#include "core/compression/deflate.h"
#include "test_forced_selftest.h"

/* @IMGDEC — core/image/image_decoder.h over fixture/image_decode_vectors.h, images this tree did not encode,
 * each held to what Chrome 155 answered for it: whether its header decodes (`load` or `error`), its natural size
 * (density-corrected and drawn in its EXIF orientation, as `naturalWidth` reads it), and the digest of its
 * pixels as a canvas reads them back, which draws the frame in that orientation. The header is decoded through
 * image_decoder_header_step, as a reply's delivery decodes it, and the frame through image_decoder_step. */
static void imgdec_row(const ImageDecodeVector *v)
{
    uint32_t w = 0, h = 0, fw = 0, fh = 0, x, y, sx, sy;
    ImageDecoder *d = NULL;
    size_t revealed = 0;
    ImageHeader hdr;
    ImageHeaderAnswer answer;
    bool have;
    ImageDecodeStatus st;
    uint8_t *rgba, *drawn, digest[32];
    size_t n = 0, i;
    char hex[65];
    SecureHash sh;

    do answer = image_decoder_header_step(&d, v->bytes, v->n, &revealed, &hdr);
    while (answer == IMAGE_HEADER_RESTS);
    CHECKF(d == NULL, "@IMGDEC %s: an ended header decode left its cache behind", v->name);
    have = answer == IMAGE_HEADER_SIZED;
    if (have) image_header_size_with_config(&hdr, true, true, &w, &h);
    CHECKF(have == v->load && (!have || (w == v->width && h == v->height)),
           "@IMGDEC %s: the header decoded to %s %ux%u where Chrome 155 answered %s %ux%u", v->name,
           have ? "load" : "error", w, h, v->load ? "load" : "error", v->width, v->height);
    if (v->rgba_sha256 == NULL) return;
    d = image_decoder_new(v->bytes, v->n, IMAGE_DECODE_FIRST_FRAME);
    do st = image_decoder_step(d); while (st == IMAGE_DECODE_MORE);
    rgba = image_decoder_take_rgba(d, &n);
    CHECKF(rgba != NULL && image_decoder_size(d, &fw, &fh) && fw == hdr.width && fh == hdr.height &&
               n == (size_t)fw * fh * 4 && image_decoder_orientation(d) == hdr.orientation,
           "@IMGDEC %s: the frame decode (status %d) handed over %zu bytes for a %ux%u header", v->name, (int)st,
           n, hdr.width, hdr.height);
    image_decoder_free(d);
    /* The canvas draws at the natural size; a row whose density-corrected size differs from the frame's holds no
       digest, so the frame drawn in its orientation is that size here. */
    CHECKF(!hdr.has_preferred || (hdr.preferred_width == fw && hdr.preferred_height == fh),
           "@IMGDEC %s: a row whose density-corrected size is not its frame's holds a pixel digest", v->name);
    drawn = malloc(n);
    CHECK(drawn != NULL, "@IMGDEC: OOM orienting a frame");
    for (y = 0; y < h; y++)
        for (x = 0; x < w; x++) {
            image_orientation_source_pixel(hdr.orientation, fw, fh, x, y, &sx, &sy);
            memcpy(drawn + ((size_t)y * w + x) * 4, rgba + ((size_t)sy * fw + sx) * 4, 4);
        }
    free(rgba);
    rgba = drawn;
    /* A premultiplied canvas reads a transparent pixel back as transparent black. */
    for (i = 0; i < n; i += 4)
        if (rgba[i + 3] == 0) rgba[i] = rgba[i + 1] = rgba[i + 2] = 0;
    secure_hash_init(&sh, SECURE_HASH_SHA256);
    secure_hash_update(&sh, rgba, n);
    secure_hash_finish(&sh, digest, sizeof digest);
    for (i = 0; i < 32; i++) snprintf(hex + 2 * i, 3, "%02x", digest[i]);
    CHECKF(strcmp(hex, v->rgba_sha256) == 0, "@IMGDEC %s: the pixels hash to %s where Chrome 155's readback hashes "
           "to %s", v->name, hex, v->rgba_sha256);
    free(rgba);
}

/* The framings' checksums core/compression/deflate.c takes from Wuffs, over RFC 1950 §2.2's and the CRC-32's
   published values, split across two writes so a hasher that restarted per write disagrees: Adler-32 of
   "Wikipedia" is 0x11E60398 and of nothing is 1; CRC-32 of "123456789" is 0xCBF43926. */
static uint32_t imgdec_trailer(DeflateWrapping wr, const char *a, const char *b, bool le)
{
    Deflate z;
    DeflateOut o = { 0 };
    const uint8_t *t;
    uint32_t v;

    deflate_init(&z, wr);
    deflate_write(&z, (const uint8_t *)a, strlen(a), &o);
    deflate_write(&z, (const uint8_t *)b, strlen(b), &o);
    deflate_finish(&z, &o);
    CHECK(o.n >= (le ? 8u : 4u), "a framed deflate stream is shorter than its trailer");
    t = o.b + o.n - (le ? 8 : 4);
    v = le ? (uint32_t)t[0] | (uint32_t)t[1] << 8 | (uint32_t)t[2] << 16 | (uint32_t)t[3] << 24
           : (uint32_t)t[0] << 24 | (uint32_t)t[1] << 16 | (uint32_t)t[2] << 8 | (uint32_t)t[3];
    free(o.b);
    return v;
}

static void image_decoder_selftest(void)
{
    size_t i;
    uint32_t v;

    for (i = 0; i < COUNTOF(IMAGE_DECODE_VECTORS); i++) imgdec_row(&IMAGE_DECODE_VECTORS[i]);
    v = imgdec_trailer(DEFLATE_ZLIB, "Wiki", "pedia", false);
    CHECKF(v == 0x11E60398u, "a \"deflate\" stream of Wikipedia carries Adler-32 %08x, not 11e60398", v);
    v = imgdec_trailer(DEFLATE_ZLIB, "", "", false);
    CHECKF(v == 1u, "an empty \"deflate\" stream carries Adler-32 %08x, not RFC 1950's 1", v);
    v = imgdec_trailer(DEFLATE_GZIP, "1234", "56789", true);
    CHECKF(v == 0xCBF43926u, "a \"gzip\" stream of 123456789 carries CRC-32 %08x, not cbf43926", v);
}

TF_SELFTEST(image_decoder_selftest);
