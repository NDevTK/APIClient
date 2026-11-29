/* See run_segmenter.h. */
#include <stdint.h>

#include <unicode/uscript.h>

#include "check.h"
#include "core/fonts/run_segmenter.h"

void run_segmenter_begin(RunSegmenter *s)
{
    DCHECK(s != NULL, "a script segmentation was begun with nowhere to keep it");
    s->open = USCRIPT_COMMON;
    s->pending = SIZE_MAX;
    s->next = 0;
}

bool run_segmenter_done(const RunSegmenter *s, size_t n)
{
    return s->next == n;
}

void run_segmenter_step(RunSegmenter *s, const uint32_t *cps, size_t n, UScriptCode *out)
{
    UErrorCode err = U_ZERO_ERROR;
    size_t k = s->next++;
    UScriptCode sc;

    DCHECKF(k < n, "a script segmentation was stepped at code point %zu of %zu", k, n);
    sc = uscript_getScript((UChar32)cps[k], &err);
    CHECKF(U_SUCCESS(err), "ICU's uscript_getScript failed on U+%04X (%s)", (unsigned)cps[k], u_errorName(err));
    if (sc == USCRIPT_COMMON || sc == USCRIPT_INHERITED) {
        if (s->open == USCRIPT_COMMON && s->pending == SIZE_MAX) s->pending = k;
        out[k] = s->open;
        return;
    }
    if (s->open != USCRIPT_COMMON && (sc == s->open || uscript_hasScript((UChar32)cps[k], s->open))) {
        out[k] = s->open;
        return;
    }
    s->open = sc;
    out[k] = sc;
    if (s->pending != SIZE_MAX) {
        size_t j;

        for (j = s->pending; j < k; j++) out[j] = sc;
        s->pending = SIZE_MAX;
    }
}
