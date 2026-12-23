/* The JavaScript entry points a page registers — see entry_point.h. */
#include "solver/entry_point.h"
#include "core/json_buf.h"
#include "solver/act_list.h"
#include "solver/concolic.h"
#include "solver/flow.h"
#include "solver/novelty.h"
#include "solver/reclaim.h"
#include "check.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* One distinct path a finished flow reached an entry point on: `cls`, its row's `nsrc` ConcolicInputClass values
   in the order of the sources (NULL for none), and the acts that flow performed to reach it (act_list_json_upto,
   NULL where a member has no act a person performs) with what refused a message's composition (NULL for none),
   each owned. */
typedef struct { int *cls; char *acts; char *refused; } EntryPath;

/* The rows in filing order and an open-addressed index of their identities at a load factor of at most one half,
   so a sighting is answered in O(1) expected at any size. A row is its fixed members as JSON text (`head`, the
   object unclosed), whether an attacker reaches it (entry_point_note's `reached`, monotone) and its paths; `queued` while it changed since the zone's take last reached it. */
typedef struct { NoveltyId id; char *head; int nsrc; EntryPath *paths; int npaths; int queued; int reached; } EntryRow;
static EntryRow *g_rows; static int g_rows_n, g_rows_cap;
static int *g_queue; static int g_queue_n, g_queue_cap;   /* the rows queued, in queueing order */
static int *g_index; static int g_index_cap;   /* row index + 1, 0 for an empty slot */
static char *g_take_page;

static uint64_t index_hash(NoveltyId id) { return id.hi ^ (id.lo * 0x9e3779b97f4a7c15ull); }

/* The slot `id` is in, or the empty slot it would take. */
static int *index_slot(NoveltyId id) {
    size_t mask = (size_t)g_index_cap - 1, at = (size_t)index_hash(id) & mask;

    for (;; at = (at + 1) & mask) {
        int k = g_index[at];

        if (!k || (g_rows[k - 1].id.hi == id.hi && g_rows[k - 1].id.lo == id.lo)) return &g_index[at];
    }
}

static void index_grow(void) {
    int *old = g_index, old_cap = g_index_cap;

    g_index_cap = old_cap ? 2 * old_cap : 64;
    g_index = reclaim_calloc((size_t)g_index_cap, sizeof *g_index);
    CHECK(g_index, "entry point: OOM growing the identity index");
    for (int i = 0; i < old_cap; i++)
        if (old[i]) *index_slot(g_rows[old[i] - 1].id) = old[i];
    free(old);
}

/* The §6.1 language types of facet `types`, as typeof spells them with Null apart, into `b` as a JSON array. */
static void types_json(JsonBuf *b, int types) {
    static const struct { int bit; const char *name; } T[] = {
        { CONCOLIC_TYF_UNDEFINED, "undefined" }, { CONCOLIC_TYF_NULL, "null" },
        { CONCOLIC_TYF_BOOLEAN, "boolean" },     { CONCOLIC_TYF_STRING, "string" },
        { CONCOLIC_TYF_SYMBOL, "symbol" },       { CONCOLIC_TYF_NUMBER, "number" },
        { CONCOLIC_TYF_BIGINT, "bigint" },       { CONCOLIC_TYF_OBJECT, "object" },
        { CONCOLIC_TYF_FUNCTION, "function" },
    };
    int m = 0;

    DCHECK(types != 0 && (types & ~CONCOLIC_TYF_ALL) == 0,
           "an entry point's source states a type facet that is empty or outside §6.1's language types");
    json_buf_raw(b, "[");
    for (size_t i = 0; i < sizeof T / sizeof *T; i++)
        if (types & T[i].bit) {
            if (m++) json_buf_raw(b, ",");
            json_buf_str(b, T[i].name);
        }
    json_buf_raw(b, "]");
}

static char *row_json(NoveltyId id, const char *act, uint64_t listener, const char *origin, EntryBy by,
                      const EntrySource *src, int n) {
    JsonBuf b = { 0 };
    char spelled[NOVELTY_ID_TEXT], hex[17], *row;

    novelty_id_spell(spelled, sizeof spelled, NOVELTY_ENTRY, id);
    snprintf(hex, sizeof hex, "%016llx", (unsigned long long)listener);
    json_buf_raw(&b, "{"); json_buf_key(&b, "identity"); json_buf_str(&b, spelled);
    json_buf_raw(&b, ","); json_buf_key(&b, "act"); json_buf_raw(&b, act);
    json_buf_raw(&b, ","); json_buf_key(&b, "listener"); json_buf_str(&b, hex);
    json_buf_raw(&b, ","); json_buf_key(&b, "origin"); json_buf_str(&b, origin);
    json_buf_raw(&b, ","); json_buf_key(&b, "by"); json_buf_str(&b, by == ENTRY_BY_ATTACKER ? "attacker" : "victim");
    json_buf_raw(&b, ","); json_buf_key(&b, "sources"); json_buf_raw(&b, "[");
    for (int i = 0; i < n; i++) {
        json_buf_raw(&b, i ? ",{" : "{");
        json_buf_key(&b, "name"); json_buf_str(&b, src[i].name);
        json_buf_raw(&b, ","); json_buf_key(&b, "value"); json_buf_str(&b, src[i].bytes ? "bytes" : "js");
        if (!src[i].bytes) { json_buf_raw(&b, ","); json_buf_key(&b, "types"); types_json(&b, src[i].types); }
        json_buf_raw(&b, "}");
    }
    json_buf_raw(&b, "]");
    row = json_buf_take(&b);
    CHECK(row, "entry point: OOM composing a row");
    return row;
}

static void row_queue(int i) {
    if (g_rows[i].queued) return;
    if (g_queue_n == g_queue_cap) {
        int cap = g_queue_cap ? 2 * g_queue_cap : 16;
        int *grown = realloc(g_queue, (size_t)cap * sizeof *grown);

        CHECK(grown, "entry point: OOM growing the take queue");
        g_queue = grown;
        g_queue_cap = cap;
    }
    g_rows[i].queued = 1;
    g_queue[g_queue_n++] = i;
}

/* `path` (`nsrc` classes) added to row `r` where no equal path stands, with the acts the running flow `f` performs
   to reach its chain's member `member`. Answers whether it was added. */
static int row_path_add(EntryRow *r, const int *path, const struct Flow *f, int member) {
    EntryPath *grown, *p;
    int no_act, unsolved;
    char *dl;

    for (int k = 0; k < r->npaths; k++)
        if (!r->nsrc || !memcmp(r->paths[k].cls, path, (size_t)r->nsrc * sizeof *path)) return 0;
    grown = realloc(r->paths, (size_t)(r->npaths + 1) * sizeof *grown);
    CHECK(grown, "entry point: OOM recording a path");
    r->paths = grown;
    p = &r->paths[r->npaths++];
    p->cls = NULL;
    if (r->nsrc) {
        p->cls = malloc((size_t)r->nsrc * sizeof *p->cls);
        CHECK(p->cls, "entry point: OOM recording a path");
        memcpy(p->cls, path, (size_t)r->nsrc * sizeof *path);
    }
    p->acts = act_list_json_upto(f, member + 1, &no_act, &unsolved, &p->refused, &dl);
    DCHECK(!p->acts == no_act, "an act list stated acts for a chain one of whose members has no act, or none for one "
                               "whose members all have one");
    free(dl);
    return 1;
}

/* Row `r` as its whole JSON line, owned. */
static char *row_line(const EntryRow *r) {
    JsonBuf b = { 0 };
    char *line;

    json_buf_raw(&b, r->head);
    json_buf_raw(&b, ","); json_buf_key(&b, "reached"); json_buf_raw(&b, r->reached ? "true" : "false");
    json_buf_raw(&b, ","); json_buf_key(&b, "paths"); json_buf_raw(&b, "[");
    for (int p = 0; p < r->npaths; p++) {
        const EntryPath *e = &r->paths[p];

        json_buf_raw(&b, p ? ",{" : "{");
        json_buf_key(&b, "classes"); json_buf_raw(&b, "[");
        for (int k = 0; k < r->nsrc; k++) {
            if (k) json_buf_raw(&b, ",");
            json_buf_str(&b, concolic_input_token((ConcolicInputClass)e->cls[k]));
        }
        json_buf_raw(&b, "],"); json_buf_key(&b, "acts"); json_buf_raw(&b, e->acts ? e->acts : "null");
        if (e->refused) { json_buf_raw(&b, ","); json_buf_key(&b, "composeRefused"); json_buf_str(&b, e->refused); }
        json_buf_raw(&b, "}");
    }
    json_buf_raw(&b, "]}");
    line = json_buf_take(&b);
    CHECK(line, "entry point: OOM composing a row");
    return line;
}

/* Named residual. Not covered: a path's delivery verified by re-running to the listener; and a sink an attacker
   source reaches is a search (solve.c), not an entry point row. Next diff builds the verification: the path's
   composed messages (the deliveries act_list_json_upto hands back) queued as a witness's are
   (solver/witness_verify.h), with a key naming the entry point and the path, and observed at this note in the
   verifying flow. Its absence shows as an entry point row whose paths state acts and no verification. */
void entry_point_note(const char *act, uint64_t listener, bool dispatched, const char *origin, EntryBy by,
                      const EntrySource *src, int n, bool reached, const int *path, const struct Flow *f, int member) {
    char hex[17];
    const char *fields[2] = { act, hex };
    NoveltyId id;
    int *slot;

    DCHECK(act && *act == '{' && origin && *origin && n >= 0 && (n == 0 || src),
           "an entry point was noted with no act object, no origin or a source count with no sources");
    DCHECK(!path == !f && (!f || (f == flow_running() && member >= 0)),
           "an entry point's path was noted without the finishing flow that ran it, or that flow is not running, or "
           "a flow was named at the act");
    DCHECK(!path || reached, "an entry point's path was noted off a flow no attacker reaches");
    DCHECK((by == ENTRY_BY_ATTACKER) == (strstr(act, "\"kind\":\"message\"") != NULL),
           "an entry point's performer disagrees with its act: the attacker's document performs exactly the "
           "message act, and the victim every other");
    snprintf(hex, sizeof hex, "%016llx", (unsigned long long)listener);
    id = novelty_id(NOVELTY_ENTRY, fields, dispatched ? 1 : 2);
    if (2 * (g_rows_n + 1) > g_index_cap) index_grow();
    slot = index_slot(id);
    if (*slot) {
        EntryRow *r = &g_rows[*slot - 1];

        DCHECKF(r->nsrc == n, "an entry point was noted with %d sources, and its row states %d", n, r->nsrc);
        if (reached && !r->reached) { r->reached = 1; row_queue(*slot - 1); }
        if (path && row_path_add(r, path, f, member)) row_queue(*slot - 1);
        if (!path) novelty_credit(NOVELTY_ENTRY, 0);
        return;
    }
    if (g_rows_n == g_rows_cap) {
        int cap = g_rows_cap ? 2 * g_rows_cap : 16;
        EntryRow *grown = realloc(g_rows, (size_t)cap * sizeof *g_rows);

        CHECK(grown, "entry point: OOM growing the table");
        g_rows = grown;
        g_rows_cap = cap;
    }
    g_rows[g_rows_n] = (EntryRow){ id, row_json(id, act, listener, origin, by, src, n), n, NULL, 0, 0, reached };
    if (path) row_path_add(&g_rows[g_rows_n], path, f, member);
    *slot = ++g_rows_n;
    row_queue(g_rows_n - 1);
    novelty_credit(NOVELTY_ENTRY, novelty_note(NOVELTY_ENTRY, id));
}

/* A take page's target size: rows are added until the page holds this many bytes, and a page holds at least one
   row, whatever its size. */
enum { ENTRY_TAKE_PAGE = 64 * 1024 };

const char *entry_point_take(void) {
    JsonBuf page = { 0 };
    int rows = 0;

    free(g_take_page);
    g_take_page = NULL;
    if (g_queue_n == 0) return "";
    json_buf_raw(&page, ENTRY_TAKE_SPELLING "\n");
    while (rows < g_queue_n && (page.n < ENTRY_TAKE_PAGE || rows == 0)) {
        EntryRow *r = &g_rows[g_queue[rows++]];
        char *line = row_line(r);

        json_buf_raw(&page, line);
        json_buf_raw(&page, "\n");
        free(line);
        r->queued = 0;
    }
    memmove(g_queue, g_queue + rows, (size_t)(g_queue_n - rows) * sizeof *g_queue);
    g_queue_n -= rows;
    g_take_page = json_buf_take(&page);
    CHECK(g_take_page, "entry point: OOM composing the zone's take page");
    return g_take_page;
}

void entry_point_free(void) {
    for (int i = 0; i < g_rows_n; i++) {
        for (int p = 0; p < g_rows[i].npaths; p++) {
            free(g_rows[i].paths[p].cls);
            free(g_rows[i].paths[p].acts);
            free(g_rows[i].paths[p].refused);
        }
        free(g_rows[i].head);
        free(g_rows[i].paths);
    }
    free(g_rows);
    free(g_index);
    free(g_take_page);
    free(g_queue);
    g_queue = NULL; g_queue_n = g_queue_cap = 0;
    g_rows = NULL; g_rows_n = g_rows_cap = 0;
    g_index = NULL; g_index_cap = 0;
    g_take_page = NULL;
}
