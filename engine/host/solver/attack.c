/* solver/attack.c — a fire-verified PoC's attack, composed from the candidate world the fire ran in.
 *
 * The record is what a reproduction performs, and both reproductions read it: the bytes of each step are the
 * bytes the engine's own reads of that source answered when the candidate fired, so live verify opens the address
 * the engine proved, posts the messages it delivered, and composes nothing of its own.
 *
 * A finding is a proof only where these steps and the person's acts alone perform it (attack_unstated). */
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
typedef struct { char *address; char *name; char *referrer; const char *answered; JsonBuf state, serve, given; }
    AttackOpen;

static void attack_state(AttackOpen *o, const char *src, const char *value)
{
    JsonBuf *b = &o->state;
    unsigned by = 0;
    int n = 0;

    if (!strcmp(src, "document.cookie")) {
        UrlRecord u;

        url_record_init(&u);
        CHECK(url_parse(&u, o->answered, strlen(o->answered), NULL), "attack: a document's address does not parse");
        by = cookie_jar_string_setters(&u.host, value);
        url_record_free(&u);
    }
    json_buf_raw(b, "{");
    json_buf_key(b, "step"); json_buf_str(b, "state");
    json_buf_raw(b, ","); json_buf_key(b, "source"); json_buf_str(b, src);
    json_buf_raw(b, ","); json_buf_key(b, "value"); json_buf_str(b, value);
    json_buf_raw(b, ","); json_buf_key(b, "by"); json_buf_raw(b, "[");
    if (by & COOKIE_SET_BY_SUBDOMAIN) { json_buf_str(b, "sibling-subdomain"); n++; }
    if (by & COOKIE_SET_BY_PLAIN_HTTP) { json_buf_raw(b, n ? "," : ""); json_buf_str(b, "plain-http"); }
    json_buf_raw(b, "]},");
}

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
    if (!strcmp(kind, "state")) { attack_state(o, src, read); return; }
    if (!strcmp(kind, "user-input") || !strcmp(kind, "user-file")) {
        json_buf_raw(&o->given, ",{");
        json_buf_key(&o->given, "step"); json_buf_str(&o->given, !strcmp(kind, "user-file") ? "file" : "type");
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

/* Whether the attack at `to`, whose candidate carries `payload`, opens another path than the document at `from`
   answered, so that the server must answer it with this document. The witness marker is a number each
   session draws, so a document loaded at this attack's path with another session's marker is the attack's own. */
static bool attack_moves_path(const char *from, const char *to, const char *payload)
{
    const char *marker = strstr(payload, WITNESS_HEAD);
    char *pa = location_address_path(from), *pb = location_address_path(to);
    const char *a = pa, *b = pb;
    bool moves;

    if (marker) marker += sizeof WITNESS_HEAD - 1;
    while (*a) {
        if (marker && !strncmp(b, marker, SOLVE_WITNESS_MARKER_DIGITS) &&
            strspn(a, "0123456789") == SOLVE_WITNESS_MARKER_DIGITS) {
            a += SOLVE_WITNESS_MARKER_DIGITS;
            b += SOLVE_WITNESS_MARKER_DIGITS;
            continue;
        }
        if (*a != *b) break;
        a++;
        b++;
    }
    moves = *a || *b;
    free(pa);
    free(pb);
    return moves;
}

/* A cookie-string no store holds, of the delivered states. */
static void attack_state_check(void *ud, const char *src, const char *kind, const char *read)
{
    char **what = ud;

    if (*what || strcmp(kind, "state") || strcmp(src, "document.cookie") || cookie_jar_string_holds(read)) return;
    *what = reclaim_strdup(src);
    CHECK(*what, "attack: OOM naming a state no store holds");
}

/* An arm over an attacker's source this world does not deliver. */
static void attack_input_check(void *ud, const char *kind, const char *name)
{
    char **what = ud;

    if (*what || strcmp(kind, "input-arm")) return;
    *what = reclaim_strdup(name);
    CHECK(*what, "attack: OOM naming an input no step sets");
}

/* attack_set_seen's statement, or NULL. Owned, written once before a flow runs. */
static char *g_seen;

void attack_set_seen(const char *seen)
{
    DCHECK(g_seen == NULL, "how the root document was asked for was stated twice");
    g_seen = strdup(seen);
    CHECK(g_seen != NULL, "attack: OOM keeping how the root document was asked for");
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

/* The headers of g_seen the attacker's page sends otherwise than the load had them, framing the page where `framed` and
   opening it where not, as `answeredTo`'s members onto `rows`. Whether the server's word for the page is a claim: such a
   header, or the attack's open being asked of the server. */
static bool attack_seen_otherwise(bool framed, JsonBuf *rows)
{
    bool claim = false, any = false;

    for (const char *l = g_seen ? g_seen : ""; *l; l += strcspn(l, "\n") + 1) {
        size_t nn, ns, na;
        const char *name, *sent, *attack;
        char *own;

        if (*l == 'O') { claim = true; continue; }
        CHECK(l[0] == 'H' && l[1] == '\t', "attack: the zone stated a line of no known kind");
        name = seen_field(l, 1, &nn);
        sent = seen_field(l, 2, &ns);
        attack = seen_field(l, framed ? 4 : 3, &na);
        if (ns == na && !memcmp(sent, attack, ns)) continue;
        claim = true;
        own = reclaim_strndup(name, nn);
        CHECK(own, "attack: OOM reading a header");
        json_buf_raw(rows, any ? ",{" : "{"); json_buf_key(rows, "name"); json_buf_str(rows, own);
        seen_member(rows, ",\"sent\":", sent, ns);
        seen_member(rows, ",\"opened\":", attack, na);
        json_buf_raw(rows, "}");
        any = true;
        free(own);
    }
    return claim;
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

const char *attack_unstated(JSContext *ctx, const Flow *f, const char *root, char **what)
{
    const char *answered = attack_opened_address(ctx), *colon = strchr(answered, ':');
    char *scheme;
    bool opens;

    DCHECK(f == flow_running(), "an attack was judged for a flow that is not the world switched in");
    *what = concolic_candidate_stated() ? NULL : reclaim_strdup(root);
    CHECK(*what || concolic_candidate_stated(), "attack: OOM naming a state no step sets");
    if (!*what) concolic_delivered_each(attack_state_check, what);
    if (*what) return "state-not-stated";
    concolic_conditions_each(attack_input_check, what);
    if (*what) return "input-not-stated";
    scheme = colon ? reclaim_strndup(answered, (size_t)(colon - answered)) : reclaim_strdup("");
    CHECK(scheme, "attack: OOM reading an address's scheme");
    opens = url_scheme_is_http_s(scheme);
    free(scheme);
    if (opens) return NULL;
    *what = reclaim_strdup(answered);
    CHECK(*what, "attack: OOM naming an address no attacker opens");
    return "address-not-openable";
}

char *attack_json(JSContext *ctx, const Flow *f, char **claimed)
{
    JsonBuf b = { 0 }, headers = { 0 };
    bool framed = false, claim;
    const char *answered = attack_opened_address(ctx);
    AttackOpen o = { .address = reclaim_strdup(answered), .answered = answered };
    char *out;

    CHECK(o.address != NULL, "attack: OOM composing a PoC's address");
    DCHECK(concolic_candidate_delivered(), "an attack was composed for a world whose candidate has not delivered");
    DCHECK(f == flow_running(), "an attack was composed from a flow that is not the world switched in");
    concolic_delivered_each(attack_place, &o);
    if (claimed) *claimed = NULL;
    json_buf_raw(&b, "[");
    json_buf_splice(&b, &o.state);
    json_buf_splice(&b, &o.serve);
    json_buf_raw(&b, "{");
    json_buf_key(&b, "step"); json_buf_str(&b, "open");
    json_buf_raw(&b, ","); json_buf_key(&b, "address"); json_buf_str(&b, o.address);
    act_list_each_post(f, attack_frames, &framed);
    claim = attack_seen_otherwise(framed, &headers);
    if (g_seen) { json_buf_raw(&b, ","); json_buf_key(&b, "opening"); json_buf_str(&b, "untried"); }
    if (claim || attack_moves_path(answered, o.address, f->cand_payload)) {
        json_buf_raw(&b, ","); json_buf_key(&b, "serverClaim"); json_buf_str(&b, "same-document");
        if (claimed) {
            *claimed = reclaim_strdup(o.address);
            CHECK(*claimed != NULL, "attack: OOM keeping the address a PoC claims the server answers");
        }
    }
    if (claim) {
        json_buf_raw(&b, ","); json_buf_key(&b, "answeredTo");
        json_buf_raw(&b, "["); json_buf_splice(&b, &headers); json_buf_raw(&b, "]");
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
