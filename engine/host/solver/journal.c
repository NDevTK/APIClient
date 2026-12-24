/* A path's input journal (solver/journal.h). */
#include "solver/journal.h"

#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/reclaim.h"

/* `n` is the row's count from the first. `jump` names a row below by Myers' skew-binary rule ("An applicative
   random-access stack", IPL 17(5), 1983), the first row's own being itself; `up` keeps it alive. `lo` and `hi` bound the
   names from this row down to the one before `jump`. */
struct JournalRow {
    JournalEntry e;
    JournalRow *up, *jump;
    uint64_t lo, hi;
    long refs;
    int n;
};

static long g_rows, g_bytes;

static size_t row_bytes(const JournalRow *r)
{
    size_t n = sizeof *r;

    for (int i = 0; i < 2; i++) n += r->e.text[i] ? strlen(r->e.text[i]) + 1 : 0;
    return n;
}

static void row_span(JournalRow *r, const JournalRow *of)
{
    if (of->lo < r->lo) r->lo = of->lo;
    if (of->hi > r->hi) r->hi = of->hi;
}

void journal_push(Journal *j, JournalKind k, JournalEntry e)
{
    JournalRow *r, *up = j->newest[k];

    DCHECK(k < JOURNAL_KINDS && e.due >= 0, "a journal entry is of no kind, or due before the path began");
    r = reclaim_calloc(1, sizeof *r);
    CHECK(r != NULL, "journal: OOM recording an input of a path");
    r->e = e;
    for (int i = 0; i < 2; i++)
        if (e.text[i]) {
            r->e.text[i] = reclaim_strdup(e.text[i]);
            CHECK(r->e.text[i] != NULL, "journal: OOM recording an input of a path");
        }
    /* Read again: an allocation can page members out, which releases rows and pushes none. */
    DCHECK(up == j->newest[k], "a journal grew while one of its entries was being made");
    r->refs = 1;
    r->up = up;
    r->n = up ? up->n + 1 : 1;
    r->lo = r->hi = e.name;
    if (!up) {
        r->jump = r;
    } else if (up->n - up->jump->n == up->jump->n - up->jump->jump->n && up->jump != up) {
        r->jump = up->jump->jump;
        row_span(r, up);
        row_span(r, up->jump);
    } else {
        r->jump = up;
    }
    j->newest[k] = r;
    g_rows++;
    g_bytes += (long)row_bytes(r);
}

static void rows_release(JournalRow *r)
{
    while (r) {
        JournalRow *up = r->up;

        DCHECK(r->refs > 0, "a journal's entry was given back more often than it was held");
        if (--r->refs > 0) return;
        g_rows--;
        g_bytes -= (long)row_bytes(r);
        free((char *)r->e.text[0]);
        free((char *)r->e.text[1]);
        free(r);
        r = up;
    }
}

void journal_share_kind(Journal *dst, const Journal *src, JournalKind k)
{
    JournalRow *old = dst->newest[k];

    if (src->newest[k]) src->newest[k]->refs++;
    dst->newest[k] = src->newest[k];
    rows_release(old);
}

void journal_share(Journal *dst, const Journal *src)
{
    for (int k = 0; k < JOURNAL_KINDS; k++) journal_share_kind(dst, src, k);
    dst->foreign = src->foreign;
    dst->left = src->left;
}

void journal_cut(Journal *j, JournalKind k, uint64_t last)
{
    JournalRow *old = j->newest[k];
    const int n = journal_n(j, k);
    Journal kept = { 0 };

    for (const JournalRow *r = old; r; r = r->up)
        if (r->e.name > last) {
            for (int i = 0; i < n; i++)
                if (journal_at(j, k, i)->name <= last) journal_push(&kept, k, *journal_at(j, k, i));
            j->newest[k] = kept.newest[k];
            rows_release(old);
            return;
        }
}

void journal_release(Journal *j)
{
    for (int k = 0; k < JOURNAL_KINDS; k++) rows_release(j->newest[k]);
    *j = (Journal){ 0 };
}

int journal_n(const Journal *j, JournalKind k)
{
    return j->newest[k] ? j->newest[k]->n : 0;
}

const JournalEntry *journal_at(const Journal *j, JournalKind k, int i)
{
    const JournalRow *r = j->newest[k];

    DCHECKF(i >= 0 && i < journal_n(j, k), "entry %d was asked of a journal that holds %d of its kind", i,
            journal_n(j, k));
    while (r->n != i + 1) r = r->jump->n >= i + 1 ? r->jump : r->up;
    return &r->e;
}

const JournalEntry *journal_find(const Journal *j, JournalKind k, uint64_t name)
{
    const JournalRow *r = j->newest[k];

    while (r) {
        if (r->e.name == name) return &r->e;
        r = name >= r->lo && name <= r->hi ? r->up : r->jump != r ? r->jump : NULL;
    }
    return NULL;
}

void journal_census(long *rows, long *bytes)
{
    DCHECK(rows != NULL && bytes != NULL, "the journals' census was asked for with nowhere to put it");
    *rows = g_rows;
    *bytes = g_bytes;
}
