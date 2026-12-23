/* solver/attack.c — a fire-verified PoC's attack, composed from the candidate world the fire ran in.
 *
 * The record is what a reproduction performs, and both reproductions read it: the bytes of each step are the
 * bytes the engine's own reads of that source answered when the candidate fired, so live verify opens the address
 * the engine proved, posts the messages it delivered, and composes nothing of its own.
 *
 * A finding is a proof only where these steps and the person's acts alone perform it (attack_missing). */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/frame/location.h"
#include "core/frame/window_proxy.h"
#include "core/json_buf.h"
#include "core/loader/cookie_jar.h"
#include "core/url/url.h"
#include "solver/act_list.h"
#include "solver/attack.h"
#include "solver/attacker_window.h"
#include "solver/concolic.h"
#include "solver/flow.h"
#include "solver/reclaim.h"
#include "solver/solve.h"

/* The open step's fields the delivered sources compose: the address; for a window-name delivery, the name
   HTML §7.2.2.1 "Opening and closing windows"' window open steps take as the target the victim is opened under;
   and for a referrer delivery, the address of the attacker document the victim is opened from, the bytes
   `document.referrer` answered (HTML §3.1.4 "Resource metadata management"). All owned; `name` and `referrer`
   NULL where no source delivers one. */
typedef struct { char *address; char *name; char *referrer; JsonBuf serve, given; } AttackOpen;

static void attack_place(void *ud, const char *src, const char *kind, const char *read)
{
    AttackOpen *o = ud;
    char *next;

    if (!strcmp(kind, "navigable-name")) {
        DCHECK(o->name == NULL, "two delivered sources each name the window the attack opens");
        o->name = reclaim_strdup(read);
        CHECK(o->name != NULL, "attack: OOM composing a PoC's window name");
        return;
    }
    if (!strcmp(kind, "referring-address")) {
        DCHECK(o->referrer == NULL, "two delivered sources each name the document the attack opens the victim from");
        o->referrer = reclaim_strdup(read);
        CHECK(o->referrer != NULL, "attack: OOM composing a PoC's referrer");
        return;
    }
    if (!strcmp(kind, "attacker-server")) {
        const char *method = NULL, *url = solve_attacker_serve_url(src, &method);

        /* A search at the attacker's answer seeds only once linked to the request class's fire, whose gate
           points the request at the attacker's host (solve.c's search_link), so its world holds the act. */
        CHECK(url != NULL, "attack: a world delivered the attacker's answer with no serve act naming its request");
        json_buf_raw(&o->serve, "{");
        json_buf_key(&o->serve, "step"); json_buf_str(&o->serve, "serve");
        json_buf_raw(&o->serve, ","); json_buf_key(&o->serve, "method"); json_buf_str(&o->serve, method);
        json_buf_raw(&o->serve, ","); json_buf_key(&o->serve, "url"); json_buf_str(&o->serve, url);
        json_buf_raw(&o->serve, ","); json_buf_key(&o->serve, "body"); json_buf_str(&o->serve, read);
        json_buf_raw(&o->serve, "},");
        return;
    }
    DCHECKF(strcmp(kind, "state") && strcmp(kind, "user-input"),
            "an attack was composed for a world that put `%s` in place itself, or had a person type a payload there", src);
    if (!strcmp(kind, "user-file")) {
        json_buf_raw(&o->given, ",{");
        json_buf_key(&o->given, "step"); json_buf_str(&o->given, "file");
        json_buf_raw(&o->given, ","); json_buf_key(&o->given, "source"); json_buf_str(&o->given, src);
        json_buf_raw(&o->given, ","); json_buf_key(&o->given, "text"); json_buf_str(&o->given, read);
        json_buf_raw(&o->given, "}");
        return;
    }
    if (strcmp(kind, "address")) return;
    next = location_attack_address(o->address, src, read);
    free(o->address);
    o->address = next;
}

/* One post step: HTML §9.3.3 "Posting messages" from the attacker window on `route`, after `after` of the
   person's acts. */
static void attack_post(void *ud, int after, const char *route, const char *origin, const char *owned,
                        const char *data, const char *frames, const char *windows)
{
    JsonBuf *b = ud;

    json_buf_raw(b, ",{");
    json_buf_key(b, "step"); json_buf_str(b, "post");
    if (frames) { json_buf_raw(b, ","); json_buf_key(b, "frames"); json_buf_printf(b, "[%s]", frames); }
    if (windows) { json_buf_raw(b, ","); json_buf_key(b, "windows"); json_buf_printf(b, "[%s]", windows); }
    json_buf_raw(b, ","); json_buf_key(b, "route"); json_buf_str(b, route);
    if (origin) {
        json_buf_raw(b, ","); json_buf_key(b, "origin"); json_buf_raw(b, origin);
        json_buf_raw(b, ","); json_buf_key(b, "originOwned"); json_buf_str(b, owned);
    }
    if (data) { json_buf_raw(b, ","); json_buf_key(b, "data"); json_buf_raw(b, data); }
    json_buf_raw(b, ","); json_buf_key(b, "after"); json_buf_printf(b, "%d", after);
    json_buf_raw(b, "}");
}

/* Whether `a` and `b`, one part of two addresses, differ. A run of digits in `a` where `b` holds `marker` is no
   difference: the witness marker is a number each session draws, so a document loaded at an attack's address with
   another session's marker was fetched by that attack's own request. Consumes both. */
static bool attack_part_differs(char *a, char *b, const char *marker)
{
    const char *p = a, *q = b;
    bool differs;

    while (*p) {
        if (marker && !strncmp(q, marker, SOLVE_WITNESS_MARKER_DIGITS) &&
            strspn(p, "0123456789") == SOLVE_WITNESS_MARKER_DIGITS) {
            p += SOLVE_WITNESS_MARKER_DIGITS;
            q += SOLVE_WITNESS_MARKER_DIGITS;
            continue;
        }
        if (*p != *q) break;
        p++;
        q++;
    }
    differs = *p || *q;
    free(a);
    free(b);
    return differs;
}

/* attack_set_seen's statement, or NULL. Owned, written once before a flow runs. */
static char *g_seen;

void attack_set_seen(const char *seen)
{
    DCHECK(g_seen == NULL, "how the server tells the root document's load from an attack's was stated twice");
    g_seen = strdup(seen);
    CHECK(g_seen != NULL, "attack: OOM keeping how the server tells a load from an attack's");
}

void attack_free(void)
{
    free(g_seen);
    g_seen = NULL;
}

/* The tab-separated field `k` of the line at `line`, its length in `*n`. */
static const char *seen_field(const char *line, int k, size_t *n)
{
    for (; k > 0; k--) {
        line += strcspn(line, "\t\n");
        CHECK(*line == '\t', "attack: the zone's line of a header has too few fields");
        line++;
    }
    *n = strcspn(line, "\t\n");
    return line;
}

/* `key`, a member's key with the comma before it, and its value `v` of `n` bytes, null for none. */
static void seen_member(JsonBuf *b, const char *key, const char *v, size_t n)
{
    char *s = reclaim_strndup(v, n);

    CHECK(s, "attack: OOM reading a header");
    json_buf_raw(b, key);
    if (n) json_buf_str(b, s); else json_buf_raw(b, "null");
    free(s);
}

/* The headers of `seen` the attacker's page sends otherwise than the load had them, framing the page where `framed` and
   opening it where not, as objects appended to `rows`; answers how many. */
static int attack_headers_differ(const char *seen, bool framed, JsonBuf *rows)
{
    int n = 0;

    for (const char *l = seen ? seen : ""; *l; l += strcspn(l, "\n"), l += *l == '\n') {
        size_t nn, ns, na;
        const char *name = seen_field(l, 0, &nn), *sent = seen_field(l, 1, &ns);
        const char *attack = seen_field(l, framed ? 3 : 2, &na);

        CHECK(nn > 0, "attack: the zone stated a header with no name");
        if (ns == na && !memcmp(sent, attack, ns)) continue;
        json_buf_raw(rows, n++ ? ",{" : "{");
        seen_member(rows, "\"name\":", name, nn);
        seen_member(rows, ",\"sent\":", sent, ns);
        seen_member(rows, ",\"opened\":", attack, na);
        json_buf_raw(rows, "}");
    }
    return n;
}

/* The `headers` entry of a `notAsked` list, of the rows `headers`, consumed. */
static void attack_headers_entry(JsonBuf *b, JsonBuf *headers)
{
    json_buf_raw(b, "{");
    json_buf_key(b, "what"); json_buf_str(b, "headers");
    json_buf_raw(b, ","); json_buf_key(b, "headers"); json_buf_raw(b, "[");
    json_buf_splice(b, headers);
    json_buf_raw(b, "]}");
}

void attack_seen_not_asked(JsonBuf *b, const char *seen)
{
    JsonBuf headers = { 0 };

    if (!attack_headers_differ(seen, false, &headers)) return;
    json_buf_raw(b, ","); json_buf_key(b, "notAsked"); json_buf_raw(b, "[");
    attack_headers_entry(b, &headers);
    json_buf_raw(b, "]");
}

/* `,"notAsked":[...]` where the request for `to`, the address an attack whose candidate carries `payload` opens,
   differs from the one that fetched the document at `from`, the page being framed where `framed`. Answers whether it
   does. */
static bool attack_not_asked(JsonBuf *b, const char *from, const char *to, const char *payload, bool framed)
{
    const char *marker = strstr(payload, WITNESS_HEAD);
    const char *what[2];
    JsonBuf headers = { 0 };
    int n = 0, nh = attack_headers_differ(g_seen, framed, &headers);

    if (marker) marker += sizeof WITNESS_HEAD - 1;
    if (attack_part_differs(location_address_path(from), location_address_path(to), marker)) what[n++] = "path";
    if (attack_part_differs(location_address_query(from), location_address_query(to), marker)) what[n++] = "query";
    if (!n && !nh) return false;
    json_buf_raw(b, ","); json_buf_key(b, "notAsked"); json_buf_raw(b, "[");
    for (int i = 0; i < n; i++) {
        json_buf_raw(b, i ? ",{" : "{");
        json_buf_key(b, "what"); json_buf_str(b, what[i]);
        json_buf_raw(b, "}");
    }
    if (nh) {
        if (n) json_buf_raw(b, ",");
        attack_headers_entry(b, &headers);
    }
    json_buf_raw(b, "]");
    return true;
}

int attack_reaches(Flow *f)
{
    DCHECK(f != NULL, "whether an attacker reaches a path was asked of no flow");
    return act_list_drivable(f) && !f->path_supposed && flow_assumed(f) == 0 && !flow_against_env_chosen(f);
}

/* A priced decision (flow_priced_set's text, split at its separator) that a world delivers, or that is an order of events. */
static bool priced_is_no_ones(const char *kind, const char *name)
{
    static const char ABSENT[] = "absent-arm";

    return strcmp(kind, ABSENT) ? !strncmp(name, FLOW_ORDER_NAME, sizeof FLOW_ORDER_NAME - 1)
                                : concolic_absent_state_delivered(name);
}

typedef struct { int rests, inputs; } RestsCount;
static void rests_condition(void *ud, const char *kind, const char *name)
{
    RestsCount *c = ud;

    (void)name;
    if (!strcmp(kind, "input-arm")) c->inputs++;
    else c->rests++;
}

int attack_rests(const Flow *f, int *inputs)
{
    RestsCount c = { 0, 0 };
    int npriced = 0;
    char **priced;

    DCHECK(f != NULL && f == flow_running(), "what a path rests on was asked of one that is not switched in");
    for (int k = 0; k < flow_drives_called(f); k++) c.rests += !f->orphan_acts[k];
    priced = flow_priced_set(f, &npriced);
    for (int i = 0; i < npriced; i++) {
        char *sep = strchr(priced[i], '\x1f');

        CHECK(sep, "attack: a priced decision has no kind");
        *sep = 0;
        c.rests += !priced_is_no_ones(priced[i], sep + 1);
        free(priced[i]);
    }
    free(priced);
    concolic_conditions_each(rests_condition, &c);
    c.rests += (f->path_supposed & FLOW_SUPPOSED_PEER) != 0;
    *inputs = c.inputs;
    return c.rests;
}

/* Whether a message act of the world is posted to the page by a frame's route, so that the attacker's page frames it. */
static void attack_frames(void *ud, int after, const char *route, const char *origin, const char *owned,
                          const char *data, const char *frames, const char *windows)
{
    (void)after; (void)origin; (void)owned; (void)data; (void)frames; (void)windows;
    if (!strcmp(route, "frame")) *(bool *)ud = true;
}

/* The address the attacker opens to reach `ctx`'s document: the one the traversable was opened at, not that of a document
   the run navigated it to, which the recorded acts reach. Borrowed. */
static const char *attack_opened_address(JSContext *ctx)
{
    JSContext *window = attacker_window_opened(ctx);
    const char *opened = window_proxy_opened_address(document_window_proxy(window));

    return opened ? opened : document_creation_url(window);
}

typedef struct { AttackMissing *e; int n; const UrlRecord *opened; JSContext *ctx; } MissingList;
static AttackMissing *missing_push(MissingList *l, const char *kind, const char *name)
{
    AttackMissing *g = reclaim_realloc(l->e, (size_t)(l->n + 1) * sizeof *g);

    CHECK(g, "attack: OOM listing what a fire rests on");
    l->e = g;
    g += l->n++;
    *g = (AttackMissing){ reclaim_strdup(kind), reclaim_strdup(name), 0 };
    CHECK(g->kind && g->name, "attack: OOM listing what a fire rests on");
    return g;
}
static void missing_condition(void *ud, const char *kind, const char *name) { (void)missing_push(ud, kind, name); }
static void missing_state(void *ud, const char *src, const char *kind, const char *read)
{
    MissingList *l = ud;
    AttackMissing *m;

    if (!strcmp(kind, "user-input")) (void)missing_push(l, "typed", src);
    if (strcmp(kind, "state")) return;
    m = missing_push(l, "state", src);
    if (!strcmp(src, "document.cookie")) m->by = cookie_jar_string_setters(l->ctx, l->opened, read);
}

AttackMissing *attack_missing(JSContext *ctx, Flow *f, const char *root, int *n)
{
    const char *answered = attack_opened_address(ctx);
    UrlRecord opened;
    MissingList l = { NULL, 0, &opened, ctx };
    char **priced;
    int npriced = 0;

    DCHECK(f == flow_running() && f->cand_src, "a fire was judged for a flow that is not the candidate world switched in");
    url_record_init(&opened);
    CHECK(url_parse(&opened, answered, strlen(answered), NULL), "attack: a document's address does not parse");
    if (!concolic_candidate_stated()) (void)missing_push(&l, "state", root);
    concolic_delivered_each(missing_state, &l);
    for (int k = 0; k < flow_drives_called(f); k++) {
        char hash[17];

        if (f->orphan_acts[k]) continue;
        snprintf(hash, sizeof hash, "%016llx", (unsigned long long)f->orphan_chain[k]);
        (void)missing_push(&l, "caller", hash);
    }
    /* A decision over state the world put in place is that state's entry, and an order is no one's. */
    priced = flow_priced_set(f, &npriced);
    for (int i = 0; i < npriced; i++) {
        char *sep = strchr(priced[i], '\x1f');

        CHECK(sep, "attack: a priced decision has no kind");
        *sep = 0;
        if (!priced_is_no_ones(priced[i], sep + 1)) (void)missing_push(&l, priced[i], sep + 1);
        free(priced[i]);
    }
    free(priced);
    concolic_conditions_each(missing_condition, &l);
    if (f->path_supposed & FLOW_SUPPOSED_PEER) (void)missing_push(&l, "peer", answered);
    if (!url_scheme_is_http_s(opened.scheme)) (void)missing_push(&l, "address", answered);
    url_record_free(&opened);
    DCHECK(l.n > 0 || attack_reaches(f),
           "a fire rests on nothing an attacker does not do and its path is none an attacker reaches: a decision raised "
           "the path's mark and was noted under no condition (concolic_conditions_each)");
    *n = l.n;
    return l.e;
}

void attack_missing_free(AttackMissing *m, int n)
{
    for (int i = 0; i < n; i++) { free(m[i].kind); free(m[i].name); }
    free(m);
}

void attack_missing_json(JsonBuf *b, const AttackMissing *m, int n)
{
    json_buf_raw(b, "[");
    for (int i = 0; i < n; i++) {
        json_buf_raw(b, i ? ",{" : "{");
        json_buf_key(b, "kind"); json_buf_str(b, m[i].kind);
        json_buf_raw(b, ","); json_buf_key(b, "name"); json_buf_str(b, m[i].name);
        if (m[i].by) {
            json_buf_raw(b, ","); json_buf_key(b, "by"); json_buf_raw(b, "[");
            if (m[i].by & COOKIE_SET_BY_SUBDOMAIN) json_buf_str(b, "sibling-subdomain");
            if (m[i].by & COOKIE_SET_BY_PLAIN_HTTP) {
                if (m[i].by & COOKIE_SET_BY_SUBDOMAIN) json_buf_raw(b, ",");
                json_buf_str(b, "plain-http");
            }
            json_buf_raw(b, "]");
        }
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]");
}

char *attack_json(JSContext *ctx, const Flow *f, char **claimed)
{
    JsonBuf b = { 0 };
    bool framed = false;
    const char *answered = attack_opened_address(ctx);
    AttackOpen o = { .address = reclaim_strdup(answered) };
    char *out;

    CHECK(o.address != NULL, "attack: OOM composing a PoC's address");
    DCHECK(concolic_candidate_delivered(), "an attack was composed for a world whose candidate has not delivered");
    DCHECK(f == flow_running(), "an attack was composed from a flow that is not the world switched in");
    concolic_delivered_each(attack_place, &o);
    if (claimed) *claimed = NULL;
    json_buf_raw(&b, "[");
    json_buf_splice(&b, &o.serve);
    json_buf_raw(&b, "{");
    json_buf_key(&b, "step"); json_buf_str(&b, "open");
    json_buf_raw(&b, ","); json_buf_key(&b, "address"); json_buf_str(&b, o.address);
    act_list_each_post(f, attack_frames, &framed);
    if (attack_not_asked(&b, answered, o.address, f->cand_payload, framed) && claimed) {
        *claimed = reclaim_strdup(o.address);
        CHECK(*claimed != NULL, "attack: OOM keeping the address a PoC claims the server answers");
    }
    if (o.name) { json_buf_raw(&b, ","); json_buf_key(&b, "name"); json_buf_str(&b, o.name); }
    if (o.referrer) { json_buf_raw(&b, ","); json_buf_key(&b, "referrer"); json_buf_str(&b, o.referrer); }
    json_buf_raw(&b, "}");
    json_buf_splice(&b, &o.given);
    act_list_each_post(f, attack_post, &b);
    json_buf_raw(&b, "]");
    free(o.address);
    free(o.name);
    free(o.referrer);
    out = json_buf_take(&b);
    CHECK(out != NULL, "attack: OOM composing a PoC's attack");
    return out;
}
