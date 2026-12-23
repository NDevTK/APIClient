/* The two halves of a chain across pages of one origin (state_chain.h). What a path stored is path state
   (flow.h's readers_owed), so a fork's arm and a replay hold it as the path does.
   Named residual. Not covered: a piece another origin of the site reads (a cookie with a Domain attribute), an IndexedDB
   record, and a message one of the site's documents relays to another. Next diff builds: IndexedDB's writes and reads under
   one name, then a reader in another agent cluster, handed the stored text by the zone. Absence shows as: a search that
   names one of those as its missing state beside a page of the site whose code stores an attacker's input there. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/json_buf.h"
#include "solver/attack.h"
#include "solver/concolic.h"
#include "solver/flow.h"
#include "solver/hash_index.h"
#include "solver/reclaim.h"
#include "solver/state_chain.h"

static StateReader *g_readers;
static int g_readers_n;

/* The rows filed, each its whole JSON line, which is its identity; `g_taken` of them were taken. */
static char **g_rows;
static int g_rows_n, g_rows_cap, g_taken;
static char *g_page;

static void row_file(const char *name, const char *root)
{
    JsonBuf b = { 0 };
    char *line;

    json_buf_raw(&b, "{"); json_buf_key(&b, "name"); json_buf_str(&b, name);
    json_buf_raw(&b, ","); json_buf_key(&b, "source"); json_buf_str(&b, root);
    json_buf_raw(&b, "}");
    line = json_buf_take(&b);
    CHECK(line, "state chain: OOM composing a write's row");
    for (int i = 0; i < g_rows_n; i++)
        if (!strcmp(g_rows[i], line)) { free(line); return; }
    if (g_rows_n == g_rows_cap) {
        g_rows_cap = g_rows_cap ? 2 * g_rows_cap : 8;
        g_rows = realloc(g_rows, (size_t)g_rows_cap * sizeof *g_rows);
        CHECK(g_rows, "state chain: OOM growing the writes' rows");
    }
    g_rows[g_rows_n++] = line;
}

void state_chain_note_write(const char *name, JSValueConst value)
{
    Flow *f = flow_running();
    const char *root = concolic_is(value) ? concolic_root_c(value) : NULL;

    DCHECK(name && *name, "a write to browser state was noted with no name");
    /* A candidate's delivered bytes are the page's own text, so it owes a reader for any write, and opens the ones its
       recorded path did (engine.c's engine_open_reader). */
    if (!f || (!f->cand_src && !(root && concolic_root_attackers_any(root)))) return;
    for (int i = 0; i < g_readers_n; i++) if (!strcmp(g_readers[i].name, name)) flow_reader_owed(f, i);
    if (!f->cand_src && attack_reaches(f)) row_file(name, root);
}

bool state_chain_readers(void) { return g_readers_n > 0; }

/* The next field of the line at `*l`, ended by `end`, copied; `*l` stands past it. */
static char *field(const char **l, char end)
{
    size_t n = strcspn(*l, "\t\n");
    char *s;

    CHECK(n && (*l)[n] == end, "state chain: the zone stated a reader's line with an empty or a missing field");
    s = reclaim_strndup(*l, n);
    CHECK(s, "state chain: OOM keeping a reader");
    *l += n + 1;
    return s;
}

void state_chain_set_readers(const char *lines)
{
    DCHECK(g_readers == NULL, "the pages that read this page's state were stated twice");
    for (const char *l = lines; *l; ) {
        StateReader r;
        JsonBuf seen = { 0 };

        CHECK(l[0] == 'R' && l[1] == '\t', "state chain: the zone stated a line of no known kind");
        l += 2;
        r.name = field(&l, '\t');
        r.address = field(&l, '\n');
        for (; l[0] == 'H'; l += *l == '\n') {
            size_t n = strcspn(l, "\n");
            char *h;

            CHECK(l[1] == '\t', "state chain: the zone stated a line of no known kind");
            h = reclaim_strndup(l + 2, n - 2);
            CHECK(h, "state chain: OOM keeping a reader's header");
            json_buf_raw(&seen, h);
            json_buf_raw(&seen, "\n");
            free(h);
            l += n;
        }
        r.seen = json_buf_take(&seen);
        g_readers = realloc(g_readers, (size_t)(g_readers_n + 1) * sizeof *g_readers);
        CHECK(g_readers, "state chain: OOM keeping the readers");
        g_readers[g_readers_n++] = r;
    }
}

const StateReader *state_chain_reader_next(Flow *f, uint64_t *key, bool *window)
{
    const int k = flow_reader_take(f);
    const StateReader *r;

    if (k < 0) return NULL;
    DCHECK(k < g_readers_n, "a path is owed a page the zone never stated");
    r = &g_readers[k];
    *key = hash_mix_text(hash_mix_text(HASH_SEED, r->name), r->address);
    *window = !strncmp(r->name, "sessionStorage[", 15);
    return r;
}

const char *state_chain_seen(const char *address)
{
    for (int i = 0; i < g_readers_n; i++) if (!strcmp(g_readers[i].address, address)) return g_readers[i].seen;
    return NULL;
}

const char *state_chain_take(void)
{
    JsonBuf page = { 0 };

    free(g_page);
    g_page = NULL;
    if (g_taken == g_rows_n) return "";
    json_buf_raw(&page, STATE_TAKE_SPELLING "\n");
    for (; g_taken < g_rows_n; g_taken++) {
        json_buf_raw(&page, g_rows[g_taken]);
        json_buf_raw(&page, "\n");
    }
    g_page = json_buf_take(&page);
    CHECK(g_page, "state chain: OOM composing the zone's take page");
    return g_page;
}

void state_chain_free(void)
{
    for (int i = 0; i < g_readers_n; i++) {
        free(g_readers[i].name);
        free(g_readers[i].address);
        free(g_readers[i].seen);
    }
    for (int i = 0; i < g_rows_n; i++) free(g_rows[i]);
    free(g_readers); free(g_rows); free(g_page);
    g_readers = NULL; g_readers_n = 0;
    g_rows = NULL; g_rows_n = g_rows_cap = g_taken = 0;
    g_page = NULL;
}
