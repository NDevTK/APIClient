/* The reply record store and the reply trail (solver/reply_record.h). */
#include "solver/reply_record.h"

#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/crypto/secure_hash.h"
#include "solver/buckets.h"
#include "solver/pending.h"   /* the PROV_ values a record's reach and grade are stated in */
#include "solver/reclaim.h"

const char *reply_how_token(ReplyHow how) {
    switch (how) {
    case REPLY_HOW_SENT:             return REPLY_HOW_TOKEN_SENT;
    case REPLY_HOW_ANSWERED_LOCALLY: return REPLY_HOW_TOKEN_ANSWERED_LOCALLY;
    case REPLY_HOW_UNKNOWN:          return REPLY_HOW_TOKEN_UNKNOWN;
    }
    CHECK_FAILF("engine: a reply record states the answer kind %d, which is none of sent, answered-locally and "
                "unknown", (int)how);
}

ReplyHow reply_how_of_token(const char *token) {
    CHECK(token != NULL, "engine: a reply was provided without the zone's statement of how it was answered");
    if (!strcmp(token, REPLY_HOW_TOKEN_SENT)) return REPLY_HOW_SENT;
    if (!strcmp(token, REPLY_HOW_TOKEN_ANSWERED_LOCALLY)) return REPLY_HOW_ANSWERED_LOCALLY;
    if (!strcmp(token, REPLY_HOW_TOKEN_UNKNOWN)) return REPLY_HOW_UNKNOWN;
    CHECK_FAILF("engine: a reply was provided with the answer kind `%s`, which is none of sent, "
                "answered-locally and unknown — the zone is writing another vocabulary", token);
}

/* One word of a grant line: at least one printable ASCII octet other than the space and `stop`; answers the octet
   after it, or NULL for an empty word. */
static const char *grant_word(const char *s, char stop) {
    const char *w = s;

    while (*s > ' ' && *s < 0x7f && *s != stop) s++;
    return s > w ? s : NULL;
}

/* Whether the `an` octets at `a` sort strictly before the `bn` octets at `b`. */
static int octets_before(const char *a, size_t an, const char *b, size_t bn) {
    int c = memcmp(a, b, an < bn ? an : bn);

    return c < 0 || (c == 0 && an < bn);
}

int reply_grants_well_formed(const char *text) {
    const char *line = text, *prev = NULL;
    size_t prev_n = 0;

    if (!text) return 0;
    if (!*text) return 1;
    for (;;) {
        const char *s = grant_word(line, '\0'), *name = NULL;
        size_t name_n = 0;

        if (!s || *s != ' ') return 0;
        while (*s == ' ') {
            const char *eq = grant_word(s + 1, '='), *end;
            size_t n;

            end = eq && *eq == '=' ? grant_word(eq + 1, '=') : NULL;
            if (!end || (*end != ' ' && *end != '\n' && *end != '\0')) return 0;
            n = (size_t)(eq - s - 1);
            if (name && !octets_before(name, name_n, s + 1, n)) return 0;
            name = s + 1;
            name_n = n;
            s = end;
        }
        if (prev && !octets_before(prev, prev_n, line, (size_t)(s - line))) return 0;
        prev = line;
        prev_n = (size_t)(s - line);
        if (!*s) return 1;
        line = s + 1;
    }
}

void reply_record_key_body(ReplyRecordKey *k, const uint8_t *body, size_t n) {
    SecureHash h;

    DCHECK(k != NULL, "a request body was digested into no key");
    memset(k->body_digest, 0, sizeof k->body_digest);
    k->has_body = body != NULL;
    if (!body) {
        DCHECK(n == 0, "a null request body states a length");
        return;
    }
    secure_hash_init(&h, SECURE_HASH_SHA256);
    secure_hash_update(&h, body, n);
    secure_hash_finish(&h, k->body_digest, sizeof k->body_digest);
}

/* The records of one key, in arrival order. */
typedef struct ReplyKeyNode {
    struct ReplyKeyNode *hnext;
    uint32_t hash;
    char *method, *mode, *referrer_policy, *referrer, *url, *credentials;
    int has_body;
    uint8_t body_digest[REPLY_BODY_DIGEST_LEN];
    ReplyRecord **recs;
    long n, cap;
} ReplyKeyNode;

/* Named residual. Not covered: a record's reply stays resident for the life of the instance (the cold tier's 'R'
   record crosses it to another session, solver/cold.c). Next diff builds: the store's relocation of a record's
   bytes under RAM pressure. Absence shows as: instance memory that grows with the bytes of every distinct reply
   body answered (solver/reply_bytes.h shares a body's bytes between records). */
typedef struct ReplyAnswer {
    struct ReplyAnswer *next;
    uint32_t hash;
    uint64_t first;           /* the oldest record that holds it */
    ReplyKeyNode *key;
    char *askers;
    int reach, prov, driven;
    ReplyHow how;
    char *grants;
    JSValue reply;
} ReplyAnswer;
BUCKETS_DEFINE(ReplyAnswerBuckets, ReplyAnswer, reclaim_calloc)

struct ReplyRecord {
    uint64_t id;
    long seq;
    const ReplyAnswer *a;
};

/* Records by id: `g_recs[id - 1]`. */
static ReplyRecord **g_recs;
static uint64_t g_recs_n, g_recs_cap;
static ReplyKeyNode **g_keys;
static uint32_t g_key_buckets, g_key_n;
static ReplyAnswerBuckets g_answers;
static size_t g_answers_n;

static uint32_t reply_hash_bytes(const char *s, size_t n, uint32_t h) {
    for (size_t i = 0; i < n; i++) { h ^= (unsigned char)s[i]; h *= 16777619u; }
    return h;
}

/* FNV-1a over the six strings, each followed by a TAB so a field boundary is part of the key, then the body
   mark and digest. */
static uint32_t reply_key_hash(const ReplyRecordKey *k) {
    const char *f[] = { k->method, k->mode, k->referrer_policy, k->referrer, k->url, k->credentials };
    uint32_t h = 2166136261u;
    char mark = k->has_body ? '1' : '0';

    for (size_t i = 0; i < sizeof f / sizeof f[0]; i++) {
        h = reply_hash_bytes(f[i], strlen(f[i]), h);
        h = reply_hash_bytes("\t", 1, h);
    }
    h = reply_hash_bytes(&mark, 1, h);
    return reply_hash_bytes((const char *)k->body_digest, sizeof k->body_digest, h);
}

static int reply_key_whole(const ReplyRecordKey *k) {
    return k && k->method && k->mode && k->referrer_policy && k->referrer && k->url && k->credentials;
}

static int reply_node_is(const ReplyKeyNode *n, uint32_t h, const ReplyRecordKey *k) {
    return n->hash == h && n->has_body == (k->has_body != 0) &&
           !memcmp(n->body_digest, k->body_digest, sizeof n->body_digest) && !strcmp(n->method, k->method) &&
           !strcmp(n->mode, k->mode) && !strcmp(n->referrer_policy, k->referrer_policy) &&
           !strcmp(n->referrer, k->referrer) && !strcmp(n->url, k->url) &&
           !strcmp(n->credentials, k->credentials);
}

static ReplyKeyNode *reply_node_find(const ReplyRecordKey *k, uint32_t h) {
    ReplyKeyNode *n;

    if (!g_key_buckets) return NULL;
    for (n = g_keys[h & (g_key_buckets - 1)]; n; n = n->hnext)
        if (reply_node_is(n, h, k)) return n;
    return NULL;
}

/* Doubles the key table once it holds a node per bucket. The bucket count stays a power of two. */
static void reply_keys_grow(void) {
    uint32_t nb = g_key_buckets ? g_key_buckets * 2 : 64;
    ReplyKeyNode **tab;

    if (g_key_buckets && g_key_n < g_key_buckets) return;
    tab = reclaim_calloc(nb, sizeof *tab);
    CHECK(tab != NULL, "engine: OOM growing the reply record store's key table");
    for (uint32_t i = 0; i < g_key_buckets; i++)
        while (g_keys[i]) {
            ReplyKeyNode *n = g_keys[i];

            g_keys[i] = n->hnext;
            n->hnext = tab[n->hash & (nb - 1)];
            tab[n->hash & (nb - 1)] = n;
        }
    free(g_keys);
    g_keys = tab;
    g_key_buckets = nb;
}

static char *reply_copy(const char *s) {
    char *c = reclaim_strdup(s);

    CHECK(c != NULL, "engine: OOM copying a reply record's key");
    return c;
}

/* Whether two replies are one value: the network error, or one record of the host's. */
static int reply_same(JSValueConst a, JSValueConst b) {
    if (JS_IsNull(a) || JS_IsNull(b)) return JS_IsNull(a) && JS_IsNull(b);
    return JS_VALUE_GET_PTR(a) == JS_VALUE_GET_PTR(b);
}

/* Doubles the answers' table once it holds one per bucket. */
static void reply_answers_grow(void) {
    ReplyAnswerBuckets t = { 0 };

    if (g_answers_n < g_answers.cap) return;
    CHECK(ReplyAnswerBuckets_make(&t, g_answers.cap ? 2 * g_answers.cap : 64), "engine: OOM growing the reply answers");
    for (size_t i = 0; i < g_answers.cap; i++) {
        ReplyAnswer **from = ReplyAnswerBuckets_at(&g_answers, i), *a;

        while ((a = *from) != NULL) {
            ReplyAnswer **to = ReplyAnswerBuckets_at(&t, a->hash & (t.cap - 1));

            *from = a->next;
            a->next = *to;
            *to = a;
        }
    }
    ReplyAnswerBuckets_free(&g_answers);
    g_answers = t;
}

/* The answer these state to `node`'s request, made for the record `id` where no record held it. */
static const ReplyAnswer *reply_answer_of(JSContext *ctx, ReplyKeyNode *node, uint64_t id, const char *askers, int reach,
                                          int prov, int driven, ReplyHow how, const char *grants, JSValueConst reply) {
    const uintptr_t of[] = { (uintptr_t)node, JS_IsNull(reply) ? 0 : (uintptr_t)JS_VALUE_GET_PTR(reply) };
    uint32_t h = reply_hash_bytes((const char *)of, sizeof of, 2166136261u);
    ReplyAnswer *a, **at;

    reply_answers_grow();
    at = ReplyAnswerBuckets_at(&g_answers, h & (g_answers.cap - 1));
    for (a = *at; a; a = a->next)
        if (a->key == node && reply_same(a->reply, reply) && a->reach == reach && a->prov == prov &&
            a->driven == driven && a->how == how && !strcmp(a->askers, askers) && !strcmp(a->grants, grants))
            return a;
    a = reclaim_calloc(1, sizeof *a);
    CHECK(a != NULL, "engine: OOM recording a reply");
    *a = (ReplyAnswer){ .hash = h, .first = id, .key = node, .askers = reply_copy(askers), .reach = reach,
                        .prov = prov, .driven = driven, .how = how, .grants = reply_copy(grants),
                        .reply = JS_DupValue(ctx, reply) };
    at = ReplyAnswerBuckets_at(&g_answers, h & (g_answers.cap - 1));
    a->next = *at;
    *at = a;
    g_answers_n++;
    return a;
}

uint64_t reply_record_add(JSContext *ctx, const ReplyRecordKey *k, const char *askers, int reach, int prov,
                          int driven, ReplyHow how, const char *grants, JSValueConst reply) {
    ReplyKeyNode *node;
    ReplyRecord *r;
    uint32_t h;

    DCHECK(reply_key_whole(k), "a reply was recorded under a key missing one of its six strings");
    DCHECK(askers != NULL && *askers, "a reply was recorded with no asking document");
    DCHECK(reach >= PROV_OBSERVED && reach <= PROV_FORCED && prov >= PROV_OBSERVED && prov <= PROV_FORCED,
           "a reply was recorded with a reach or a grade outside the three provenances");
    DCHECK(driven == 0 || driven == 1, "a reply was recorded with a drive mark that is not a bit");
    DCHECK(JS_IsObject(reply) || JS_IsNull(reply),
           "a reply was recorded that is neither the host's record nor the network error");
    (void)reply_how_token(how);
    CHECK(reply_grants_well_formed(grants),
          "engine: a reply was recorded with a grants text that is not origin and signal=value lines in canonical "
          "order — the zone is writing another grammar");
    h = reply_key_hash(k);
    node = reply_node_find(k, h);
    if (!node) {
        reply_keys_grow();
        node = reclaim_calloc(1, sizeof *node);
        CHECK(node != NULL, "engine: OOM recording a reply's key");
        node->hash = h;
        node->method = reply_copy(k->method);
        node->mode = reply_copy(k->mode);
        node->referrer_policy = reply_copy(k->referrer_policy);
        node->referrer = reply_copy(k->referrer);
        node->url = reply_copy(k->url);
        node->credentials = reply_copy(k->credentials);
        node->has_body = k->has_body != 0;
        memcpy(node->body_digest, k->body_digest, sizeof node->body_digest);
        node->hnext = g_keys[h & (g_key_buckets - 1)];
        g_keys[h & (g_key_buckets - 1)] = node;
        g_key_n++;
    }
    r = reclaim_calloc(1, sizeof *r);
    CHECK(r != NULL, "engine: OOM recording a reply");
    r->id = g_recs_n + 1;
    r->seq = node->n;
    r->a = reply_answer_of(ctx, node, r->id, askers, reach, prov, driven, how, grants, reply);
    if (node->n == node->cap) {
        node->cap = node->cap ? node->cap * 2 : 2;
        node->recs = reclaim_realloc(node->recs, (size_t)node->cap * sizeof *node->recs);
        CHECK(node->recs != NULL, "engine: OOM growing a key's reply records");
    }
    node->recs[node->n++] = r;
    if (g_recs_n == g_recs_cap) {
        g_recs_cap = g_recs_cap ? g_recs_cap * 2 : 64;
        g_recs = reclaim_realloc(g_recs, (size_t)g_recs_cap * sizeof *g_recs);
        CHECK(g_recs != NULL, "engine: OOM growing the reply record store");
    }
    g_recs[g_recs_n++] = r;
    return r->id;
}

uint64_t reply_record_last_id(void) { return g_recs_n; }

const ReplyRecord *reply_record_by_id(uint64_t id) {
    CHECKF(id >= 1 && id <= g_recs_n,
           "engine: a reply record was asked for by the id %llu and the store has issued %llu",
           (unsigned long long)id, (unsigned long long)g_recs_n);
    return g_recs[id - 1];
}

long reply_record_key_count(const ReplyRecordKey *k) {
    ReplyKeyNode *node;

    DCHECK(reply_key_whole(k), "the reply record store was asked about a key missing one of its six strings");
    node = reply_node_find(k, reply_key_hash(k));
    return node ? node->n : 0;
}

const ReplyRecord *reply_record_by_key(const ReplyRecordKey *k, long seq) {
    ReplyKeyNode *node;

    DCHECK(reply_key_whole(k) && seq >= 0,
           "the reply record store was asked for a negative answer ordinal, or by a key missing a string");
    node = reply_node_find(k, reply_key_hash(k));
    return node && seq < node->n ? node->recs[seq] : NULL;
}

uint64_t    reply_record_id(const ReplyRecord *r)     { return r->id; }
uint64_t    reply_record_first(const ReplyRecord *r)  { return r->a->first; }
size_t      reply_record_answers(void)                { return g_answers_n; }
long        reply_record_seq(const ReplyRecord *r)    { return r->seq; }
const char *reply_record_askers(const ReplyRecord *r) { return r->a->askers; }
int         reply_record_reach(const ReplyRecord *r)  { return r->a->reach; }
int         reply_record_prov(const ReplyRecord *r)   { return r->a->prov; }
int         reply_record_driven(const ReplyRecord *r) { return r->a->driven; }
ReplyHow    reply_record_how(const ReplyRecord *r)    { return r->a->how; }
const char *reply_record_grants(const ReplyRecord *r) { return r->a->grants; }
JSValue     reply_record_reply(JSContext *ctx, const ReplyRecord *r) { return JS_DupValue(ctx, r->a->reply); }
void reply_record_key(const ReplyRecord *r, ReplyRecordKey *k) {
    const ReplyKeyNode *n = r->a->key;

    *k = (ReplyRecordKey){ n->method, n->mode, n->referrer_policy, n->referrer, n->url, n->credentials, n->has_body,
                           { 0 } };
    memcpy(k->body_digest, n->body_digest, sizeof k->body_digest);
}

struct ReplyTrailRow {
    ReplyTrailRow *up;
    uint64_t serial;
    long refs;
    int64_t slot;
    uint64_t id;
    int64_t clock;
    int64_t due;
};

static long g_trail_total, g_trail_now;

ReplyTrailRow *reply_trail_push(ReplyTrailRow *head, int64_t slot, uint64_t id, int64_t clock, int64_t due) {
    ReplyTrailRow *row;

    DCHECK(slot > 0, "a trail row names no park — a park's ordinal on its path starts at 1");
    DCHECK(due >= 0, "a trail row's due point is negative — a reply clock only climbs from 0");
    DCHECK(id >= 1 && id <= g_recs_n, "a trail row names a reply record the store never issued");
    /* One answered send fills every park of its line, and a path may hold several (a module two modules import),
       so rows of one id are that record's parks on this path, in slot order. */
    DCHECK(!head || ((id > head->id || (id == head->id && slot > head->slot)) && clock >= head->clock),
           "a trail row is older than the row it follows, or names a park the row before it names — a flow takes "
           "its records in arrival order and a record's parks in slot order, at coordinates that do not fall");
    row = reclaim_calloc(1, sizeof *row);
    CHECK(row != NULL, "engine: OOM appending a reply trail row");
    row->up = head;
    row->refs = 1;
    row->slot = slot;
    row->id = id;
    row->clock = clock;
    row->due = due;
    row->serial = (uint64_t)++g_trail_total;
    g_trail_now++;
    return row;
}

ReplyTrailRow *reply_trail_cut(ReplyTrailRow *head, int64_t last) {
    const ReplyTrailRow **row;
    ReplyTrailRow *cut = NULL;
    long n = 0, past = 0;

    for (const ReplyTrailRow *r = head; r; r = r->up, n++) past += r->slot > last;
    if (!past) return head;
    row = reclaim_malloc((size_t)n * sizeof *row);
    CHECK(row != NULL, "engine: OOM cutting a reply trail");
    n = 0;
    for (const ReplyTrailRow *r = head; r; r = r->up) row[n++] = r;
    while (n-- > 0)
        if (row[n]->slot <= last) cut = reply_trail_push(cut, row[n]->slot, row[n]->id, row[n]->clock, row[n]->due);
    free(row);
    reply_trail_release(head);
    return cut;
}

ReplyTrailRow *reply_trail_share(ReplyTrailRow *head) {
    if (head) head->refs++;
    return head;
}

void reply_trail_release(ReplyTrailRow *head) {
    while (head) {
        ReplyTrailRow *up = head->up;

        DCHECK(head->refs > 0, "a reply trail row was released more often than it was held");
        if (--head->refs > 0) return;
        free(head);
        g_trail_now--;
        head = up;
    }
}

int reply_trail_holds(const ReplyTrailRow *head, int64_t slot, uint64_t id) {
    for (const ReplyTrailRow *r = head; r && r->id >= id; r = r->up)
        if (r->id == id && r->slot == slot) return 1;
    return 0;
}

const ReplyTrailRow *reply_trail_row_of(const ReplyTrailRow *head, int64_t slot) {
    DCHECK(slot > 0, "a trail was asked about no park — a park's ordinal on its path starts at 1");
    for (const ReplyTrailRow *r = head; r; r = r->up)
        if (r->slot == slot) return r;
    return NULL;
}

const ReplyTrailRow *reply_trail_up(const ReplyTrailRow *row) { return row->up; }
uint64_t reply_trail_serial(const ReplyTrailRow *row)         { return row->serial; }
int64_t  reply_trail_slot(const ReplyTrailRow *row)           { return row->slot; }
uint64_t reply_trail_id(const ReplyTrailRow *row)             { return row->id; }
int64_t  reply_trail_clock(const ReplyTrailRow *row)      { return row->clock; }
int64_t  reply_trail_due(const ReplyTrailRow *row)        { return row->due; }

long reply_trail_rows_total(void) { return g_trail_total; }
long reply_trail_rows_now(void)   { return g_trail_now; }

void reply_record_reset(JSContext *ctx) {
    DCHECK(g_trail_now == 0,
           "a reply trail row outlived the frontier — every flow releases its trail when it is released");
    for (uint64_t i = 0; i < g_recs_n; i++) free(g_recs[i]);
    for (size_t i = 0; i < g_answers.cap; i++) {
        ReplyAnswer **from = ReplyAnswerBuckets_at(&g_answers, i), *a;

        while ((a = *from) != NULL) {
            *from = a->next;
            JS_FreeValue(ctx, a->reply);
            free(a->askers);
            free(a->grants);
            free(a);
        }
    }
    ReplyAnswerBuckets_free(&g_answers);
    g_answers_n = 0;
    for (uint32_t i = 0; i < g_key_buckets; i++)
        while (g_keys[i]) {
            ReplyKeyNode *n = g_keys[i];

            g_keys[i] = n->hnext;
            free(n->method); free(n->mode); free(n->referrer_policy); free(n->referrer); free(n->url);
            free(n->credentials); free(n->recs); free(n);
        }
    free(g_recs);
    free(g_keys);
    g_recs = NULL; g_recs_n = g_recs_cap = 0;
    g_keys = NULL; g_key_buckets = g_key_n = 0;
    g_trail_total = 0;
}
