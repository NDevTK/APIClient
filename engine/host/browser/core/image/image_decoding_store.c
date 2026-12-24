/* The process's image decodes. See image_decoding_store.h. */
#include "core/image/image_decoding_store.h"

#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/timing/thread_work.h"
#include "solver/metrics.h"
#include "solver/rest_unit.h"

typedef struct Decoding {
    struct Decoding *next;
    uint8_t         *bytes;     /* its content, a copy (owned) */
    size_t           n;
    ImageDecodeGoal  goal;
    ImageDecoder    *decoder;   /* owned, until it ends */
    ThreadWorkKind   kind;
    uint32_t        *costs;     /* what each step taken costs, in `kind`'s input (owned) */
    uint32_t         steps, cap;
    uint8_t         *rgba;      /* `out`'s (owned) */
    ImageDecoding    out;       /* once `decoder` is NULL */
} Decoding;

/* Chained by content length, which seldom is two images'. */
#define DECODING_LISTS 64u
static Decoding *g_lists[DECODING_LISTS];

static Decoding *decoding_of(const uint8_t *bytes, size_t n, ImageDecodeGoal goal)
{
    Decoding **list = &g_lists[n % DECODING_LISTS], *d;

    for (d = *list; d != NULL; d = d->next)
        if (d->n == n && d->goal == goal && (n == 0 || memcmp(d->bytes, bytes, n) == 0)) return d;
    d = calloc(1, sizeof *d);
    CHECK(d != NULL && (d->bytes = malloc(n ? n : 1)) != NULL, "image decoding store: OOM beginning a decode");
    if (n) memcpy(d->bytes, bytes, n);
    d->n = n;
    d->goal = goal;
    d->decoder = image_decoder_new(d->bytes, n, goal);
    d->kind = image_decoder_work_kind(d->decoder);
    d->next = *list;
    *list = d;
    return d;
}

static void decoding_advance(Decoding *d)
{
    ImageDecoder *dec = d->decoder;
    ImageHeader *hdr = &d->out.header;
    size_t cost, len = 0;

    CHECK(dec != NULL, "an image decode was stepped past its end: a path counts only the steps it has");
    if (d->steps == d->cap) {
        d->cap = d->cap ? d->cap * 2 : 4;
        d->costs = realloc(d->costs, d->cap * sizeof *d->costs);
        CHECK(d->costs != NULL, "image decoding store: OOM pricing a decode");
    }
    d->out.status = image_decoder_step(dec, &cost);
    CHECK(cost <= UINT32_MAX, "an image decode's step took more work than its rest unit");
    d->costs[d->steps++] = (uint32_t)cost;
    if (d->out.status == IMAGE_DECODE_MORE) return;
    if (image_decoder_size(dec, &hdr->width, &hdr->height)) {
        hdr->orientation = image_decoder_orientation(dec);
        hdr->has_preferred = image_decoder_density_corrected_size(dec, &hdr->preferred_width, &hdr->preferred_height);
    }
    d->out.rgba = d->rgba = image_decoder_take_rgba(dec, &len);
    CHECK(d->rgba == NULL || len == (size_t)hdr->width * hdr->height * 4, "an image's frame is not of its header's size");
    image_decoder_free(dec);
    d->decoder = NULL;
}

/* What a path pays for step `i`. */
static void decoding_charge(const Decoding *d, uint32_t i)
{
    if (d->costs[i] > 0) thread_work_charge(d->kind, d->costs[i]);
}

/* Makes again what a path has paid for and the store dropped: its first `steps` steps, or for UINT32_MAX all. */
static void decoding_rederive(Decoding *d, uint32_t steps)
{
    if (d->steps >= steps || d->decoder == NULL) return;
    thread_work_residency_begin();
    while (d->steps < steps && d->decoder != NULL) {
        decoding_advance(d);
        decoding_charge(d, d->steps - 1);
    }
    thread_work_residency_end();
    METRIC_ADD(image_decodes_rederived, 1);
}

const ImageDecoding *image_decoding_step(const uint8_t *bytes, size_t n, ImageDecodeGoal goal, uint32_t *steps)
{
    Decoding *d = decoding_of(bytes, n, goal);

    decoding_rederive(d, *steps);
    if (d->steps == *steps) decoding_advance(d);
    decoding_charge(d, (*steps)++);
    return d->decoder == NULL && *steps == d->steps ? &d->out : NULL;
}

const ImageDecoding *image_decoding_of(const uint8_t *bytes, size_t n, ImageDecodeGoal goal)
{
    Decoding *d = decoding_of(bytes, n, goal);

    decoding_rederive(d, UINT32_MAX);
    return &d->out;
}

ImageHeaderAnswer image_decoding_header_step(const uint8_t *bytes, size_t n, uint32_t *steps, ImageHeader *hdr)
{
    const ImageDecoding *d;

    rest_unit_begin(REST_UNIT_IMAGE_DECODE_BYTES);
    d = image_decoding_step(bytes, n, IMAGE_DECODE_HEADER, steps);
    rest_unit_end();
    if (d == NULL) return IMAGE_HEADER_RESTS;
    if (d->status != IMAGE_DECODE_DONE || d->header.width == 0) return IMAGE_HEADER_NONE;
    *hdr = d->header;
    return IMAGE_HEADER_SIZED;
}

void image_decoding_store_shed(void)
{
    size_t i;

    for (i = 0; i < DECODING_LISTS; i++) {
        while (g_lists[i] != NULL) {
            Decoding *d = g_lists[i];

            g_lists[i] = d->next;
            image_decoder_free(d->decoder);
            free(d->bytes);
            free(d->costs);
            free(d->rgba);
            free(d);
        }
    }
}
