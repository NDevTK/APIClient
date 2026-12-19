#include "test_forced_rows.h"

/* The rows of the `bytesimage` document (fixture/bytesimage.h). */
static void probes_bytesimage(const char *js, Probe *tab, int *n) {
    int brace = !!strstr(js, "\"/api/bimg/lead-brace\""), other = !!strstr(js, "\"/api/bimg/lead-other\"");
    int one = !!strstr(js, "\"/api/bimg/wrote-one\""), wother = !!strstr(js, "\"/api/bimg/wrote-other\"");
    const char *im_why = NULL; int im_tt = 1;
    fold_row(&im_tt, &im_why, brace || other, "NOT REACHED: neither arm of the first-byte gate emitted");
    fold_row(&im_tt, &im_why, brace && other,
             "only one arm of the first-byte gate ran: the DataView read the buffer's example byte as concrete");
    const char *wr_why = NULL; int wr_tt = 1;
    fold_row(&wr_tt, &wr_why, one, "NOT REACHED: the gate after the page's own write did not take its 1 arm");
    fold_row(&wr_tt, &wr_why, !wother,
             "the gate after the page wrote 1 over the byte forked: the image still described a byte it no "
             "longer holds");
    int llong = !!strstr(js, "\"/api/bimg/len-long\""), lshort = !!strstr(js, "\"/api/bimg/len-short\"");
    int fread_ = !!strstr(js, "\"/api/bimg/far-read\""), fthrow = !!strstr(js, "\"/api/bimg/far-range\"");
    const char *ln_why = NULL; int ln_tt = 1;
    fold_row(&ln_tt, &ln_why, llong || lshort, "NOT REACHED: neither arm of the byteLength gate emitted");
    fold_row(&ln_tt, &ln_why, llong && lshort,
             "only one arm of the byteLength gate ran: the reply's length answered as a concrete number");
    const char *fr_why = NULL; int fr_tt = 1;
    fold_row(&fr_tt, &fr_why, fread_ || fthrow, "NOT REACHED: neither arm of the far DataView read emitted");
    fold_row(&fr_tt, &fr_why, fread_ && fthrow,
             "only one arm of the far read's in-range test ran: the bounds test used the example's extent");
    int ishort = !!strstr(js, "\"/api/bimg/iter-short\""), ilong = !!strstr(js, "\"/api/bimg/iter-long\"");
    const char *it_why = NULL; int it_tt = 1;
    fold_row(&it_tt, &it_why, ishort || ilong, "NOT REACHED: neither arm of the for-of count gate emitted");
    fold_row(&it_tt, &it_why, ishort && ilong,
             "only one arm of the for-of count gate ran: the iterator stopped at the example's count in every world");
    int pundef = !!strstr(js, "\"/api/bimg/past-undef\""), pbyte = !!strstr(js, "\"/api/bimg/past-byte\"");
    const char *pe_why = NULL; int pe_tt = 1;
    fold_row(&pe_tt, &pe_why, pundef || pbyte, "NOT REACHED: neither arm of the past-the-example element read emitted");
    fold_row(&pe_tt, &pe_why, pundef && pbyte,
             "only one arm of the past-the-example element read ran: the element read used the example's count");
    const Probe rows[] = {
        { "bytes-image-fork", im_tt, "/api/bimg/lead-brace", SESS_EXPLORE, im_why },
        { "bytes-image-overwrite", wr_tt, "/api/bimg/wrote-one", SESS_EXPLORE, wr_why },
        { "bytes-length-fork", ln_tt, "/api/bimg/len-long", SESS_EXPLORE, ln_why },
        { "bytes-bounds-fork", fr_tt, "/api/bimg/far-read", SESS_EXPLORE, fr_why },
        { "bytes-past-element", pe_tt, "/api/bimg/past-undef", SESS_EXPLORE, pe_why },
        { "bytes-iter-fork", it_tt, "/api/bimg/iter-short", SESS_EXPLORE, it_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_bytesimage);
