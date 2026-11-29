/* The bookkeeping census — see bookkeeping.h. */
#include "solver/bookkeeping.h"

#if APICLIENT_DEV
#include <time.h>

typedef struct { long calls, units, units_max; int64_t ns; } BookRow;
static BookRow g_book[BOOK_SITES];
static const char *const g_book_name[BOOK_SITES] = {
    "decRead", "decScan", "decHistory", "consEach", "consWitnessed", "witness", "actList", "cowInstall",
    "domInstall", "cowWait", "decDigest",
};

/* This thread's CPU clock in nanoseconds; on emscripten every clock answers the wall clock (solver/quantum.c). */
static int64_t book_now_ns(void) {
    struct timespec t;

    CHECK(clock_gettime(CLOCK_THREAD_CPUTIME_ID, &t) == 0, "bookkeeping: this thread has no CPU clock");
    return (int64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

static void book_add(BookSite site, long units, int64_t ns) {
    BookRow *r;

    DCHECK(site >= 0 && site < BOOK_SITES, "a bookkeeping count named no site of the census");
    DCHECK(units >= 0, "a bookkeeping call walked a negative number of units");
    r = &g_book[site];
    r->calls++;
    r->units += units;
    if (units > r->units_max) r->units_max = units;
    r->ns += ns;
}

void book_begin(BookSpan *s, BookSite site) {
    s->site = site;
    s->units = 0;
    s->t0 = book_now_ns();
}

void book_end(BookSpan *s) { book_add(s->site, s->units, book_now_ns() - s->t0); }

void book_count(BookSite site, long units) { book_add(site, units, 0); }

void book_census_print(FILE *out, int64_t work) {
    fprintf(out, "{\"workRetired\":%lld,\"threadCpuNs\":%lld", (long long)work, (long long)book_now_ns());
    for (int i = 0; i < BOOK_SITES; i++)
        fprintf(out, ",\"%s\":{\"calls\":%ld,\"units\":%ld,\"unitsMax\":%ld,\"cpuNs\":%lld}", g_book_name[i],
                g_book[i].calls, g_book[i].units, g_book[i].units_max, (long long)g_book[i].ns);
    fprintf(out, "}");
}
#endif
