#include "egress_policy.h"

#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "egress_url.h"

#define MAX_VALUES 8

typedef enum { CERTAIN, STATED, PARTIAL, UNDETERMINED, INTENT } Certainty;

/* A signal's declaration: its name, whether a grant can name it, how far its value is established, its value
   space, the values no setting permits (`never`) and the values only a default arm admits (`default_only`). */
typedef struct SignalDecl {
    const char *name;
    bool gates;
    Certainty certainty;
    const char *values[MAX_VALUES];
    int nvalues;
    const char *never[MAX_VALUES];
    const char *default_only[MAX_VALUES];
} SignalDecl;

/* The registry, in the order a refusal names rows the deciding rule does not. Each value's meaning is the one
   safe-fetch.js's `_SIGNALS` states at its declaration; the values are computed in signal_vector below. */
static const SignalDecl SIGNALS[EGRESS_SIGNAL_COUNT] = {
    [EGRESS_SIGNAL_DESTINATION] = { "destination", true, STATED, { "program", "subresource", "value" }, 3, { 0 }, { 0 } },
    [EGRESS_SIGNAL_ACTOR] = { "actor", true, CERTAIN, { "page", "tool", "drive" }, 3, { 0 }, { 0 } },
    [EGRESS_SIGNAL_PROVENANCE] = { "provenance", true, STATED, { "observed", "derived", "forced" }, 3, { 0 }, { 0 } },
    [EGRESS_SIGNAL_DOC_REACH] = { "doc-reach", true, STATED, { "observed", "derived", "forced" }, 3, { 0 }, { 0 } },
    [EGRESS_SIGNAL_COOKIES] = { "cookies", true, CERTAIN, { "yes", "no" }, 2, { 0 }, { 0 } },
    [EGRESS_SIGNAL_HEADER_AUTHORITY] = { "header-authority", true, CERTAIN, { "none", "unknown" }, 2, { 0 }, { 0 } },
    [EGRESS_SIGNAL_WITNESS] = { "witness", true, STATED, { "pinned", "unpinned", "unstated" }, 3, { 0 }, { 0 } },
    /* A request with a part that has no bytes is refused before any arm is asked. */
    [EGRESS_SIGNAL_BYTES] = { "bytes", true, STATED, { "concrete", "example", "unknown", "unstated" }, 4,
                              { "unknown" }, { 0 } },
    [EGRESS_SIGNAL_URL_AUTHORITY] = { "url-authority", true, PARTIAL, { "present", "unknown" }, 2, { 0 }, { 0 } },
    /* Named residual. Not covered: credential lineage, so every request reads `unknown`. Next diff: a
       `credentialed` bit on the response the engine ingests, carried into the concolic value's source identity
       and stated beside the provenance word. Its absence shows as every request at an origin reading
       `lineage=unknown`, including addresses built from a logged-in reply. */
    [EGRESS_SIGNAL_LINEAGE] = { "lineage", true, UNDETERMINED, { "unknown" }, 1, { 0 }, { 0 } },
    [EGRESS_SIGNAL_REACHES] = { "reaches", true, CERTAIN, { "attacker-site", "another-party" }, 2, { 0 }, { 0 } },
    /* Only a default arm admits a non-GET: this tool never sends one of its own (RFC 9110 §9.2.1 Safe Methods). */
    [EGRESS_SIGNAL_METHOD] = { "method", true, STATED,
                               { "GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "other" }, 8, { 0 },
                               { "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "other" } },
    [EGRESS_SIGNAL_INVALIDITY] = { "invalidity", false, INTENT, { "unstated" }, 1, { 0 }, { 0 } },
};

static int value_index(const SignalDecl *s, const char *value) {
    for (int i = 0; i < s->nvalues; i++)
        if (strcmp(s->values[i], value) == 0) return i;
    return -1;
}

/* Whether `value` is in `list`, which ends at its first NULL or at MAX_VALUES entries. */
static bool listed(const char *const *list, const char *value) {
    for (int i = 0; i < MAX_VALUES && list[i] != NULL; i++)
        if (strcmp(list[i], value) == 0) return true;
    return false;
}

/* Whether `d` is in the NULL-terminated destination set `set`. */
static bool destination_in(const char *const *set, const char *d) {
    for (int i = 0; set[i] != NULL; i++)
        if (strcmp(set[i], d) == 0) return true;
    return false;
}

/* The default arms: permissions only, each a conjunction of signal conditions. `decides` marks the rule a
   refusal is read against. The attacker-site arm reaches no other party; the tool arm is the load a person
   asked for; the deciding arm is the page's own act on its own unforced run, and each of its conjuncts refuses
   one population, so none may be dropped. */
typedef struct ArmCondition { EgressSignal signal; const char *values[MAX_VALUES]; } ArmCondition;
typedef struct DefaultArm {
    bool decides;
    ArmCondition when[4];
    int nwhen;
    const char *why;
} DefaultArm;

static const DefaultArm ARMS[] = {
    { false, { { EGRESS_SIGNAL_REACHES, { "attacker-site" } } }, 1,
      "the request reaches the attacker site, which this zone answers itself as the attacker's server, and "
      "no other party's state" },
    { false, { { EGRESS_SIGNAL_ACTOR, { "tool" } }, { EGRESS_SIGNAL_PROVENANCE, { "observed" } },
               { EGRESS_SIGNAL_DOC_REACH, { "observed" } } }, 3,
      "the person named this address, or their own browser made exactly this request, in a document it "
      "navigated to — so loading it is this browser being a browser" },
    { true, { { EGRESS_SIGNAL_PROVENANCE, { "observed", "derived" } },
              { EGRESS_SIGNAL_DOC_REACH, { "observed", "derived" } },
              { EGRESS_SIGNAL_ACTOR, { "page" } }, { EGRESS_SIGNAL_WITNESS, { "unpinned" } } }, 4,
      "the analysed page's own code made this request on its own unforced run, from a document that run "
      "reached, with an address resting on nothing this engine chose — what a browser loading the page "
      "sends" },
};
#define NARMS ((int) (sizeof ARMS / sizeof *ARMS))

/* Each arm condition's values as a mask over its signal's value space, resolved once at zone creation. */
static uint32_t arm_masks[NARMS][4];

/* The per-site settings the table holds beside the signals, keyed by a site's serialization; no firing question
   reads them. */
static const char *const THIRD_PARTY_COOKIES = "third-party-cookies";
static const char *const THIRD_PARTY_COOKIES_VALUES[] = { "allow", "block" };

typedef struct OriginRow {
    char *origin;
    uint32_t grant[EGRESS_SIGNAL_COUNT];   /* bit v: the signal's value v is permitted */
    uint32_t named;                        /* bit s: a grant names signal s, even with every value withdrawn */
    int third_party_cookies;               /* an index into THIRD_PARTY_COOKIES_VALUES, or -1 */
} OriginRow;

struct EgressZone {
    OriginRow *rows;
    size_t nrows, caprows;
    bool stated;
    char *attacker_site;
};

/* Asserts the registry and the arms against each other: what a grant is keyed by, and what a refusal names. */
static void registry_check(void) {
    int deciding = 0;
    for (int i = 0; i < EGRESS_SIGNAL_COUNT; i++) {
        const SignalDecl *s = &SIGNALS[i];
        CHECK(s->name != NULL && s->nvalues >= 1 && s->nvalues <= MAX_VALUES,
              "an egress signal declares no name or no value space, so no grant can name it");
        for (int j = 0; j < i; j++)
            CHECK(strcmp(SIGNALS[j].name, s->name) != 0, "an egress signal is declared twice; a grant is keyed by name");
        CHECK(s->gates || s->nvalues == 1,
              "an egress signal that does not gate has more than one value, so every grant would permit all of them");
        for (int k = 0; k < MAX_VALUES && s->never[k] != NULL; k++)
            CHECK(s->gates && value_index(s, s->never[k]) >= 0, "a never-permitted value is outside its signal's space");
        for (int k = 0; k < MAX_VALUES && s->default_only[k] != NULL; k++)
            CHECK(s->gates && value_index(s, s->default_only[k]) >= 0,
                  "a default-only value is outside its signal's space");
    }
    for (int a = 0; a < NARMS; a++) {
        deciding += ARMS[a].decides;
        CHECK(ARMS[a].nwhen >= 1, "a default egress arm states no condition, so it would admit every request");
        for (int c = 0; c < ARMS[a].nwhen; c++) {
            const ArmCondition *w = &ARMS[a].when[c];
            uint32_t mask = 0;
            for (int k = 0; k < MAX_VALUES && w->values[k] != NULL; k++) {
                int v = value_index(&SIGNALS[w->signal], w->values[k]);
                CHECK(v >= 0, "a default egress arm names a value outside its signal's space, so it never holds");
                mask |= 1u << v;
            }
            CHECK(mask != 0, "a default egress arm condition names no value");
            arm_masks[a][c] = mask;
        }
    }
    CHECK(deciding == 1, "the default egress arms name no deciding rule, or more than one");
}

EgressZone *egress_zone_create(void) {
    registry_check();
    EgressZone *z = calloc(1, sizeof *z);
    CHECK(z != NULL, "out of memory creating the egress zone");
    return z;
}

void egress_zone_destroy(EgressZone *z) {
    for (size_t i = 0; i < z->nrows; i++) free(z->rows[i].origin);
    free(z->rows);
    free(z->attacker_site);
    free(z);
}

void egress_zone_set_attacker_site(EgressZone *z, const char *site) {
    free(z->attacker_site);
    z->attacker_site = site != NULL ? strdup(site) : NULL;
    CHECK(site == NULL || z->attacker_site != NULL, "out of memory recording the attacker site");
}

static OriginRow *row_of(const EgressZone *z, const char *origin) {
    for (size_t i = 0; i < z->nrows; i++)
        if (strcmp(z->rows[i].origin, origin) == 0) return &z->rows[i];
    return NULL;
}

static OriginRow *row_made(EgressZone *z, const char *origin) {
    OriginRow *r = row_of(z, origin);
    if (r != NULL) return r;
    if (z->nrows == z->caprows) {
        z->caprows = z->caprows ? z->caprows * 2 : 8;
        z->rows = realloc(z->rows, z->caprows * sizeof *z->rows);
        CHECK(z->rows != NULL, "out of memory growing the egress table");
    }
    r = &z->rows[z->nrows++];
    memset(r, 0, sizeof *r);
    r->origin = strdup(origin);
    r->third_party_cookies = -1;
    CHECK(r->origin != NULL, "out of memory recording an egress origin");
    return r;
}

static int signal_named(const char *name) {
    for (int i = 0; i < EGRESS_SIGNAL_COUNT; i++)
        if (strcmp(SIGNALS[i].name, name) == 0) return i;
    return -1;
}

const char *egress_signal_usable(const char *signal, const char *value) {
    int s = signal_named(signal);
    if (s < 0) return "not-a-signal";
    if (!SIGNALS[s].gates) return "does-not-gate";
    if (value_index(&SIGNALS[s], value) < 0) return "not-a-value";
    if (listed(SIGNALS[s].never, value)) return "never-permitted";
    return listed(SIGNALS[s].default_only, value) ? "default-only" : NULL;
}

void egress_zone_state_row(EgressZone *z, const char *origin, const char *name, const char *const *values, size_t n) {
    CHECK(!z->stated, "a host stated its per-origin egress table a second time, which would replace standing grants");
    const char *why = egress_url_widenable(origin);
    CHECK(why == NULL, "a host stated a permitted origin that is not one; its store is corrupt");
    if (strcmp(name, THIRD_PARTY_COOKIES) == 0) {
        /* A site setting holds one value; a stored row holding another count, or a value this build does not
           know, is dropped. */
        if (n != 1) return;
        for (int v = 0; v < 2; v++)
            if (strcmp(values[0], THIRD_PARTY_COOKIES_VALUES[v]) == 0) row_made(z, origin)->third_party_cookies = v;
        return;
    }
    /* A stored value this build no longer knows permits nothing and is dropped, never asserted: this is the one
       place the zone reads its own store as input. */
    for (size_t i = 0; i < n; i++) {
        if (egress_signal_usable(name, values[i]) != NULL) continue;
        int s = signal_named(name);
        OriginRow *r = row_made(z, origin);
        r->grant[s] |= 1u << value_index(&SIGNALS[s], values[i]);
        r->named |= 1u << s;
    }
}

void egress_zone_stated(EgressZone *z) {
    CHECK(!z->stated, "a host stated its per-origin egress table a second time, which would replace standing grants");
    z->stated = true;
}

void egress_zone_permit(EgressZone *z, const char *origin, const char *signal, const char *value, bool allow) {
    CHECK(z->stated, "an egress permission was changed before the host stated its table, whose restore would undo it");
    CHECK(egress_url_widenable(origin) == NULL, "an egress permission was asked for at something that is not an origin");
    CHECK(egress_signal_usable(signal, value) == NULL, "an egress permission names a signal value no grant may name");
    int s = signal_named(signal);
    uint32_t bit = 1u << value_index(&SIGNALS[s], value);
    if (allow) {
        OriginRow *r = row_made(z, origin);
        r->grant[s] |= bit;
        r->named |= 1u << s;
        return;
    }
    OriginRow *r = row_of(z, origin);
    if (r != NULL) r->grant[s] &= ~bit;
}

void egress_zone_widen(EgressZone *z, const char *origin) {
    for (int s = 0; s < EGRESS_SIGNAL_COUNT; s++) {
        if (!SIGNALS[s].gates) continue;
        for (int v = 0; v < SIGNALS[s].nvalues; v++)
            if (egress_signal_usable(SIGNALS[s].name, SIGNALS[s].values[v]) == NULL)
                egress_zone_permit(z, origin, SIGNALS[s].name, SIGNALS[s].values[v], true);
    }
}

bool egress_zone_unwiden(EgressZone *z, const char *origin) {
    CHECK(z->stated, "an egress permission was revoked before the host stated its table, whose restore would undo it");
    OriginRow *r = row_of(z, origin);
    bool had = false;
    if (r == NULL) return false;
    had = r->named != 0;
    memset(r->grant, 0, sizeof r->grant);
    r->named = 0;
    return had;
}

/* Fetch §2.2.5 Requests: "A request's destination is script-like if it is audioworklet, paintworklet, script,
   serviceworker, sharedworker, or worker." */
static bool destination_script_like(const char *d) {
    static const char *const SET[] = { "audioworklet", "paintworklet", "script", "serviceworker", "sharedworker",
                                       "worker", NULL };
    return destination_in(SET, d);
}

/* Fetch §2.2.5's subresource request destinations minus the empty string, which is what a fetch() and an XHR
   carry: the positive list, because §2.2.5's sets do not partition its enumeration.
   Named residual. Not covered: a subresource the page's markup or code names whose destination is the empty
   string. Next diff: the park kind on the pending line beside the destination, saying whose algorithm is owed
   the reply. Its absence shows as a `destination=value` refusal for an address the document's markup declares. */
static bool destination_subresource(const char *d) {
    static const char *const SET[] = { "audio", "audioworklet", "font", "image", "json", "manifest", "paintworklet",
                                       "script", "style", "text", "track", "video", "xslt", NULL };
    return destination_in(SET, d);
}

static EgressVector signal_vector(const EgressZone *z, const EgressFacts *f, EgressUrl *url) {
    EgressVector v;
    CHECK(f->url != NULL && f->destination != NULL && f->method != NULL && f->method[0] != '\0' &&
          (f->header_count == 0 || f->has_headers),
          "a signal vector was asked for without the facts that decide it; an omitted fact would be answered by "
          "whichever arm its predicate reaches first");
    CHECK(f->doc.reach != EGRESS_REACH_OBSERVED || (!f->doc.driven && !f->doc.pinned),
          "a document record states `observed` with a drive or witness mark");
    CHECK(egress_url_read(f->url, url), "the egress decision was asked about an address the URL parser refuses");
    v.value[EGRESS_SIGNAL_DESTINATION] = destination_script_like(f->destination) ? 0
                                       : destination_subresource(f->destination) ? 1 : 2;
    v.value[EGRESS_SIGNAL_ACTOR] = f->actor == EGRESS_ACTOR_PAGE && (f->driven == EGRESS_DRIVE_DRIVEN || f->doc.driven)
                                 ? 2 : (int) f->actor;
    v.value[EGRESS_SIGNAL_PROVENANCE] = (int) f->provenance;
    v.value[EGRESS_SIGNAL_DOC_REACH] = (int) f->doc.reach;
    v.value[EGRESS_SIGNAL_COOKIES] = f->credentialed ? 0 : 1;
    v.value[EGRESS_SIGNAL_HEADER_AUTHORITY] = f->has_headers ? 1 : 0;
    v.value[EGRESS_SIGNAL_WITNESS] = f->doc.pinned ? 0 : (int) f->pinned;
    /* The weakest class over every part: unknown, then unstated, then example, then concrete. */
    bool part[4] = { false };
    part[f->address] = true;
    for (size_t i = 0; i < f->header_count; i++) {
        CHECK(f->header_classes[i] != EGRESS_BYTES_UNSTATED, "a header value's class is concrete, example or unknown");
        part[f->header_classes[i]] = true;
    }
    if (f->body != EGRESS_BODY_NONE) part[f->body == EGRESS_BODY_CONCRETE ? 0 : f->body == EGRESS_BODY_EXAMPLE ? 1 : 2] = true;
    v.value[EGRESS_SIGNAL_BYTES] = part[EGRESS_BYTES_UNKNOWN] ? 2 : part[EGRESS_BYTES_UNSTATED] ? 3
                                 : part[EGRESS_BYTES_EXAMPLE] ? 1 : 0;
    v.value[EGRESS_SIGNAL_URL_AUTHORITY] = url->authority != NULL ? 0 : 1;
    v.value[EGRESS_SIGNAL_LINEAGE] = 0;
    bool attacker = false;
    if (z->attacker_site != NULL) {
        size_t h = strlen(url->hostname), s = strlen(z->attacker_site);
        attacker = strcmp(url->hostname, z->attacker_site) == 0 ||
                   (h > s && url->hostname[h - s - 1] == '.' && strcmp(url->hostname + h - s, z->attacker_site) == 0);
    }
    v.value[EGRESS_SIGNAL_REACHES] = attacker ? 0 : 1;
    int m = value_index(&SIGNALS[EGRESS_SIGNAL_METHOD], f->method);
    v.value[EGRESS_SIGNAL_METHOD] = m >= 0 && strcmp(f->method, "other") != 0 ? m : 7;
    v.value[EGRESS_SIGNAL_INVALIDITY] = 0;
    for (int s = 0; s < EGRESS_SIGNAL_COUNT; s++)
        DCHECK(v.value[s] >= 0 && v.value[s] < SIGNALS[s].nvalues,
               "an egress signal computed a value outside its declared space, which no grant can permit");
    return v;
}

static bool arm_admits(int a, const EgressVector *v) {
    for (int c = 0; c < ARMS[a].nwhen; c++)
        if (!(arm_masks[a][c] & (1u << v->value[ARMS[a].when[c].signal]))) return false;
    return true;
}

EgressDecision egress_decide(const EgressZone *z, const EgressFacts *f) {
    EgressDecision d = { .admitted = EGRESS_ADMIT_NONE, .arm = -1 };
    EgressUrl url;
    d.vector = signal_vector(z, f, &url);
    /* A value no setting permits refuses before any arm is asked. */
    for (int s = 0; s < EGRESS_SIGNAL_COUNT; s++) {
        if (listed(SIGNALS[s].never, SIGNALS[s].values[d.vector.value[s]])) {
            d.refused = (EgressSignal) s;
            egress_url_release(&url);
            return d;
        }
    }
    for (int a = 0; a < NARMS; a++) {
        if (!arm_admits(a, &d.vector)) continue;
        d.admitted = EGRESS_ADMIT_DEFAULT;
        d.arm = a;
        d.why = ARMS[a].why;
        egress_url_release(&url);
        return d;
    }
    DCHECK(z->stated, "the firing question was asked before the host stated its per-origin egress table, so this "
                      "refusal would read as a policy the person set");
    const OriginRow *r = row_of(z, url.origin);
    bool unpermitted[EGRESS_SIGNAL_COUNT] = { false };
    int first = -1;
    for (int s = 0; s < EGRESS_SIGNAL_COUNT; s++) {
        if (!SIGNALS[s].gates) continue;
        if (r != NULL && (r->grant[s] & (1u << d.vector.value[s]))) continue;
        unpermitted[s] = true;
        if (first < 0) first = s;
    }
    egress_url_release(&url);
    if (first < 0) {
        d.admitted = EGRESS_ADMIT_WIDENED;
        d.origin = r->origin;
        return d;
    }
    /* The refusal names the first condition of the deciding rule this request fails whose value the origin does
       not permit either; where the person permitted every such fact, the first unanswered row in registry order. */
    d.refused = (EgressSignal) first;
    for (int a = 0; a < NARMS; a++) {
        if (!ARMS[a].decides) continue;
        for (int c = 0; c < ARMS[a].nwhen; c++) {
            EgressSignal s = ARMS[a].when[c].signal;
            if (!(arm_masks[a][c] & (1u << d.vector.value[s])) && unpermitted[s]) {
                d.refused = s;
                return d;
            }
        }
    }
    return d;
}

EgressDecision egress_decide_cross_document(const EgressZone *z, const char *target_origin, const char *marks,
                                            EgressDocRecord doc) {
    char m0[16], m1[16], m2[16], url[2048];
    CHECK(target_origin != NULL && marks != NULL && sscanf(marks, "%15[a-z],%15[a-z],%15[a-z]", m0, m1, m2) == 3 &&
          (strcmp(m0, "derived") == 0 || strcmp(m0, "forced") == 0) &&
          (strcmp(m1, "driven") == 0 || strcmp(m1, "undriven") == 0) &&
          (strcmp(m2, "pinned") == 0 || strcmp(m2, "unpinned") == 0),
          "a cross-document act's marks are not the word engine_record_head writes");
    /* It carries no address, so its URL is the receiving document's origin; an opaque origin, which no widening
       can name, is asked as about:blank's. */
    bool real = strstr(target_origin, "://") != NULL;
    CHECK(!real || strlen(target_origin) + 2 <= sizeof url, "a cross-document act's target origin is too long");
    snprintf(url, sizeof url, "%s", real ? target_origin : "about:blank");
    if (real) strcat(url, "/");
    EgressFacts f = {
        .url = url, .destination = "", .provenance = strcmp(m0, "forced") == 0 ? EGRESS_REACH_FORCED : EGRESS_REACH_DERIVED,
        .doc = doc, .pinned = strcmp(m2, "pinned") == 0 ? EGRESS_PIN_PINNED : EGRESS_PIN_UNPINNED,
        .actor = EGRESS_ACTOR_PAGE, .driven = strcmp(m1, "driven") == 0 ? EGRESS_DRIVE_DRIVEN : EGRESS_DRIVE_UNDRIVEN,
        .address = EGRESS_BYTES_CONCRETE, .body = EGRESS_BODY_NONE, .method = "GET", .credentialed = false,
        .has_headers = false,
    };
    return egress_decide(z, &f);
}

const char *egress_signal_name(EgressSignal s) {
    DCHECK((int) s >= 0 && s < EGRESS_SIGNAL_COUNT, "an egress signal index is out of range");
    return SIGNALS[s].name;
}

const char *egress_signal_value_name(EgressSignal s, int value) {
    DCHECK((int) s >= 0 && s < EGRESS_SIGNAL_COUNT && value >= 0 && value < SIGNALS[s].nvalues,
           "an egress signal value index is out of range");
    return SIGNALS[s].values[value];
}
