#include "core/frame/window_message.h"

#include "check.h"
#include "solver/concolic.h"
#include "test_forced_selftest.h"

/* The one pin a message selftest step made: exactly one principal carrying exactly one pin, whose origin, kind,
   algorithm and compared identity are the step's. */
typedef struct { const char *principal; const ConcolicPrincipalPin *pin; } MessagePinTake;

static void message_pin_take(void *user, const char *src, const ConcolicPrincipalPin *pin, int n)
{
    MessagePinTake *out = user;

    CHECK(!strcmp(src, out->principal) && n == 1 && out->pin == NULL,
          "a message selftest step filed its pin under a principal other than its delivery's origin source, or "
          "filed more than one");
    out->pin = pin;
}

static void message_principal_pin_is(const char *principal, const char *subject, int loose, const char *why)
{
    MessagePinTake take = { principal, NULL };
    const ConcolicPrincipalPin *pin;

    CHECK(concolic_principal_pins(message_pin_take, &take) == 1 && take.pin != NULL, why);
    pin = take.pin;
    CHECK(!strcmp(pin->tok, "https://trusted.test") && pin->kind == (signed char)CONCOLIC_LIT_STRING &&
              pin->loose == loose && pin->subject && !strcmp(pin->subject, subject),
          why);
}

static void message_source_selftest(void)
{
    static const char REC1[] = "windowproxy.post\ttfdoc\ttfworld\t*\tAAAA";
    static const char REC2[] = "windowproxy.post\ttfdoc\ttfworld\t*\tAAAB";
    const char *kind = NULL, *enc;
    char prefix = 1;
    char dsrc[64], osrc[64], d2[64], o2[64], d3[64], o3[64], dsrc_again[64], osrc_again[64], derived[96];

    /* Each delivery's data is its own source, named by its record: the same record names the same pair, so
       every timeline and a cold resume agree, and a different record names different data, so one message's
       pin cannot decide another's value. Its origin is its sender's: two records one document posts share it,
       and another document's record does not. */
    window_message_delivery_sources(REC1, NULL, "tfdoc", dsrc, osrc, sizeof dsrc);
    window_message_delivery_sources(REC1, NULL, "tfdoc", dsrc_again, osrc_again, sizeof dsrc_again);
    window_message_delivery_sources(REC2, NULL, "tfdoc", d2, o2, sizeof d2);
    window_message_delivery_sources(REC2, NULL, "tfpeer", d3, o3, sizeof d3);
    CHECK(!strcmp(dsrc, dsrc_again) && !strcmp(osrc, osrc_again),
          "one routed record named two different source pairs — the timelines admitting it and a cold resume "
          "rebuilding it would hold one message under several names");
    CHECK(strcmp(dsrc, d2) && strcmp(dsrc, osrc),
          "two routed records, or a delivery's data and origin, share a source name — a pin on one decides the "
          "other");
    CHECK(!strcmp(osrc, o2) && strcmp(osrc, o3),
          "the origin source of a message is not its sending document's — two posts of one document would read "
          "two origins, or two documents' posts one");
    CHECK(!strncmp(dsrc, MESSAGE_DATA_SRC ":", strlen(MESSAGE_DATA_SRC) + 1) &&
              !strncmp(osrc, MESSAGE_ORIGIN_SRC ":", strlen(MESSAGE_ORIGIN_SRC) + 1),
          "a delivery's source names do not carry this component's stems");
    snprintf(derived, sizeof derived, "String({%s})", osrc);

    /* THE DECLARATION, BOTH HALVES. A mechanism and an address component that disagree is a reproduction
       nobody can build from, and `cross-document-message` is the one mechanism whose payload rides no address
       at all: the attacker holds a second document open beside the victim rather than writing its URL. */
    CHECK(concolic_source_delivery(osrc, &kind, &prefix) && kind
          && !strcmp(kind, "cross-document-message") && prefix == 0,
          "§9.3.3's `message.origin` does not declare the cross-document-message delivery — every @S finding "
          "rooted there would report as an exploit no navigation reaches, which is the silence §S(d)'s "
          "reproduction envelope reserves for a source no component carries");
    kind = NULL; prefix = 1;
    CHECK(concolic_source_delivery(dsrc, &kind, &prefix) && kind
          && !strcmp(kind, "cross-document-message") && prefix == 0,
          "§9.3.3's `message.data` does not declare the cross-document-message delivery — the two members a "
          "handler reads are one mechanism, and a `data` finding that could not state it would be the exact "
          "envelope-less PoC an orphan drive of the same handler already produced");
    /* AN EMPTY ENCODE SET IS A MEASUREMENT, AND ONLY THE DECLARED/UNDECLARED PAIR TELLS IT FROM AN ABSENT ROW
       — `concolic_source_encodes` answers NULL for a source that declared no delivery at all, and "" for one
       that declared a delivery which transforms nothing. §9.3.3 step 7's StructuredSerializeWithTransfer and
       step 8.4's StructuredDeserializeWithTransfer round-trip a string unchanged, which is why a postMessage
       breakout reproduces where the same candidate through a fragment dies on `<`. */
    enc = concolic_source_encodes(dsrc);
    CHECK(enc != NULL && *enc == 0,
          "§9.3.3's structured clone was declared to percent-encode the attacker's bytes, or to declare "
          "nothing at all — the first is false of steps 7 and 8.4 and the second is the shape a report reads "
          "as `no component carries these bytes`");

    /* A flow that has narrowed nothing has demanded nothing. Asserted first because every check below is a
       transition from this state, and a rule that answered a pin here would park every @S finding on a sender. */
    CHECK(concolic_principal_pins(NULL, NULL) == 0,
          "the principal rule answered a pin for a constraint that holds nothing — every @S search would wait "
          "on a sender at detection and the tool would emit no PoC at all");
    /* A pin on a source the attacker writes is not a demand on a principal: `location.hash === "admin"` is the
       ordinary solved case, and a rule that caught it would park the findings this half of the tool exists for. */
    concolic_pin_store("{location.hash}", "location.hash", CONCOLIC_LIT_STRING, "admin", JS_CONCOLIC_EQ_STRICT);
    CHECK(concolic_principal_pins(NULL, NULL) == 0,
          "the principal rule read an ordinary equality pin as a demand on an attacker's own principal — a "
          "value the attacker WRITES is solved, and parking it on a sender drops a real PoC");
    /* …and a pin rooted at the principal is one, in the spelling every bundle writes, carrying the origin the
       sender must have. */
    concolic_pin_store(osrc, osrc, CONCOLIC_LIT_STRING, "https://trusted.test", JS_CONCOLIC_EQ_STRICT);
    message_principal_pin_is(osrc, osrc, 0,
                             "an exact equality against `event.origin` did not record the pinned origin as the "
                             "sender a delivery must present");
    concolic_clear_pins();
    CHECK(concolic_principal_pins(NULL, NULL) == 0,
          "a demand survived the constraint being cleared — the rule reads the RUNNING flow's own narrowing, "
          "so one flow's origin check would park every other flow's findings");
    /* …and a loose equality is the same demand. `if (e.origin == TRUSTED)` is a spelling real handlers write;
       two Strings go through §7.2.13 IsLooselyEqual ( x, y ) step 1 to §7.2.14, so the sender it demands is
       the one `===` demands. concolic_pin refuses the loose value and must not refuse this pin. */
    concolic_pin_store(osrc, osrc, CONCOLIC_LIT_STRING, "https://trusted.test", JS_CONCOLIC_EQ_LOOSE);
    message_principal_pin_is(osrc, osrc, 1,
                             "a LOOSE equality against `event.origin` did not record the pinned origin — §7.2.13 "
                             "step 1 sends two Strings to §7.2.14, so a delivery from any other origin cannot fire");
    concolic_clear_pins();
    /* The derived spelling is the same demand. `String(e.origin) === X` pins the derived identity and not the
       source, so the pin is filed under the root and names the derived identity as its subject. */
    concolic_pin_store(derived, osrc, CONCOLIC_LIT_STRING, "https://trusted.test", JS_CONCOLIC_EQ_STRICT);
    message_principal_pin_is(osrc, derived, 0,
                             "an equality against a DERIVATION of `event.origin` did not record a pin on the "
                             "principal — the demand is about whose bytes these are, which no derivation changes");
    concolic_clear_pins();
}

TF_SELFTEST(message_source_selftest);
