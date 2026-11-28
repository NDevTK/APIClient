/* The trusted zone's egress decision: one rule over one computed signal vector, for every act that reaches
   another party (a fetch, a navigation, a program or subresource load, a cross-document post). A request leaves
   by a default arm (the page's own act on its unforced run, the attacker site this zone answers, or the load a
   person asked for) or because the person permitted every gating signal's value at its origin; otherwise it is
   refused, naming the fact that decided. This is the native port of extension/lib/safe-fetch.js's registry,
   default arms, per-origin table and firing walk, answering in the same vocabulary. */
#ifndef APICLIENT_HOST_EGRESS_POLICY_H
#define APICLIENT_HOST_EGRESS_POLICY_H

#include <stdbool.h>
#include <stddef.h>

/* Each fact's words, in the order the engine and this zone spell them. */
typedef enum { EGRESS_REACH_OBSERVED, EGRESS_REACH_DERIVED, EGRESS_REACH_FORCED } EgressReach;   /* provenance too */
typedef enum { EGRESS_PIN_PINNED, EGRESS_PIN_UNPINNED, EGRESS_PIN_UNSTATED } EgressPinned;
typedef enum { EGRESS_ACTOR_PAGE, EGRESS_ACTOR_TOOL } EgressActor;
typedef enum { EGRESS_DRIVE_DRIVEN, EGRESS_DRIVE_UNDRIVEN, EGRESS_DRIVE_UNSTATED } EgressDriven;
typedef enum { EGRESS_BYTES_CONCRETE, EGRESS_BYTES_EXAMPLE, EGRESS_BYTES_UNKNOWN, EGRESS_BYTES_UNSTATED } EgressBytes;
typedef enum { EGRESS_BODY_NONE, EGRESS_BODY_CONCRETE, EGRESS_BODY_EXAMPLE, EGRESS_BODY_UNKNOWN } EgressBody;

/* The zone's record of the document a request is made from: how it was reached, and whether a drive or a pin
   reached it. A record stating `observed` carries neither mark (document-record.js's docRecord). */
typedef struct EgressDocRecord {
    EgressReach reach;
    bool driven;
    bool pinned;
} EgressDocRecord;

/* The facts one request is judged on, every one stated by its caller. `header_classes` is the class of each
   header value (concrete, example or unknown); `has_headers` false is a request whose caller holds no list. */
typedef struct EgressFacts {
    const char *url;               /* absolute */
    const char *destination;       /* Fetch §2.2.5 Requests' destination */
    EgressReach provenance;
    EgressDocRecord doc;
    EgressPinned pinned;
    EgressActor actor;
    EgressDriven driven;
    EgressBytes address;
    EgressBody body;
    const char *method;
    bool credentialed;
    bool has_headers;
    const EgressBytes *header_classes;
    size_t header_count;
} EgressFacts;

typedef enum {
    EGRESS_SIGNAL_DESTINATION, EGRESS_SIGNAL_ACTOR, EGRESS_SIGNAL_PROVENANCE, EGRESS_SIGNAL_DOC_REACH,
    EGRESS_SIGNAL_COOKIES, EGRESS_SIGNAL_HEADER_AUTHORITY, EGRESS_SIGNAL_WITNESS, EGRESS_SIGNAL_BYTES,
    EGRESS_SIGNAL_URL_AUTHORITY, EGRESS_SIGNAL_LINEAGE, EGRESS_SIGNAL_REACHES, EGRESS_SIGNAL_METHOD,
    EGRESS_SIGNAL_INVALIDITY, EGRESS_SIGNAL_COUNT
} EgressSignal;

/* One request's signal vector: each signal's value, an index into that signal's value space. */
typedef struct EgressVector { int value[EGRESS_SIGNAL_COUNT]; } EgressVector;

typedef enum { EGRESS_ADMIT_NONE, EGRESS_ADMIT_DEFAULT, EGRESS_ADMIT_WIDENED } EgressAdmission;

typedef struct EgressDecision {
    EgressVector vector;
    EgressAdmission admitted;
    int arm;                       /* EGRESS_ADMIT_DEFAULT: the default arm's index */
    const char *why;               /* EGRESS_ADMIT_DEFAULT: that arm's sentence */
    const char *origin;            /* EGRESS_ADMIT_WIDENED: the widened origin, owned by the zone */
    EgressSignal refused;          /* EGRESS_ADMIT_NONE: the signal named, whose value is vector.value[refused] */
} EgressDecision;

typedef struct EgressZone EgressZone;

/* A zone with an unstated, empty table and no attacker site. Asserts the registry and the default arms. */
EgressZone *egress_zone_create(void);
void egress_zone_destroy(EgressZone *z);

/* The person's attacker site (a registrable domain), or NULL for none configured. */
void egress_zone_set_attacker_site(EgressZone *z, const char *site);

/* The table is stated once, before any question reads it: each row names an origin, a signal or site setting,
   and the values a stored grant permits. Rows a build no longer knows permit nothing and are dropped. */
void egress_zone_state_row(EgressZone *z, const char *origin, const char *name, const char *const *values, size_t n);
void egress_zone_stated(EgressZone *z);

/* One signal value at one origin, added or (allow false) withdrawn. Asserts the origin is widenable and the value
   is one a grant may name. */
void egress_zone_permit(EgressZone *z, const char *origin, const char *signal, const char *value, bool allow);
/* Every value a grant may name of every gating signal, at one origin. */
void egress_zone_widen(EgressZone *z, const char *origin);
/* Withdraws every signal grant at one origin (site settings stay); answers whether any was there. */
bool egress_zone_unwiden(EgressZone *z, const char *origin);

/* Whether a signal and value are ones a grant may name, as a reason or NULL: "not-a-signal", "does-not-gate",
   "not-a-value", "never-permitted", "default-only". */
const char *egress_signal_usable(const char *signal, const char *value);

/* The firing decision for one request. */
EgressDecision egress_decide(const EgressZone *z, const EgressFacts *f);

/* A cross-document act (HTML §9.3.3 Posting messages, a cross-agent operation), judged by the same rule as a
   fetch: the receiving instance's serialized origin, the sending timeline's `<derived|forced>,<driven|undriven>,
   <pinned|unpinned>` marks and the acting document's record. */
EgressDecision egress_decide_cross_document(const EgressZone *z, const char *target_origin, const char *marks,
                                            EgressDocRecord doc);

const char *egress_signal_name(EgressSignal s);
const char *egress_signal_value_name(EgressSignal s, int value);

#endif
