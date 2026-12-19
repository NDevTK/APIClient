/* The host's seam for a document's own host behaviour: the hooks a fixture/<doc>.c registers with TF_HOST, which
   test_forced.c's host asks at fixed points of a run, and the host facts those hooks read. Only the fixture files
   that register hooks include it, so a change to one document's host behaviour recompiles that document's file
   rather than every document's rows. */
#ifndef ENGINE_HOST_TEST_FORCED_HOST_H
#define ENGINE_HOST_TEST_FORCED_HOST_H

#include "quickjs.h"

/* One line of the zone's bill as fixture_provide splits it (engine_pending_split): `abs` its URL resolved
   against the document's address and serialized, `line` the line whole, and `key` the identity a reply is
   delivered under, in PendRequestKey's order (method, mode, referrer policy, referrer, headers, body, occurrence,
   URL as listed). */
typedef struct TfAsk {
    const char *abs, *line, *method, *destination, *provenance, *driven, *mode, *occurrence;
    const char *key[8];
} TfAsk;

/* One document's host hooks. A field left NULL is a point the document does not act at. A process runs one
   document, and the host asks only the hooks whose `doc` names it. */
typedef struct TfHost {
    const char *doc;                    /* the TF_DOCS member these hooks serve */
    void (*begin)(void);                /* once, after the park hook is installed and before the engine runs */
    void (*asked)(const TfAsk *a);      /* each line of a payment's bill, once its address is resolved */
    int (*hold)(const TfAsk *a);        /* 1 when the document's host owes the line's answer rather than writing
                                           it now; `pay` writes it */
    void (*answered)(const TfAsk *a);   /* after the host served the line its reply */
    int (*pay)(JSContext *ctx);         /* after each payment's bill: writes the answers owed and due, and returns
                                           the records they filled */
    int (*holds)(const char *line);     /* whether a bill line names a request the document's host owes */
    void (*consult)(JSContext *ctx);    /* each consultation of the park hook that answers the document's
                                           statements, before its sampling gate; `ctx` is the fixture's realm */
} TfHost;

/* Enters `h` into the table the host walks. Called before main, by the constructor TF_HOST defines. */
void tf_host_register(const TfHost *h);
/* Registers a document's host hooks from the file that defines them. */
#define TF_HOST(name, ...)                                                                                \
    static const TfHost tf_host_##name = { __VA_ARGS__ };                                                 \
    __attribute__((constructor)) static void tf_host_register_##name(void) { tf_host_register(&tf_host_##name); }

/* Whether this run's session is the exploring one (SESS_EXPLORE). */
int tf_exploring(void);
/* The result document flattened for a fixture's string reads, owned by the caller; NULL when the composition at
   rest was refused. */
char *tf_result_text(JSContext *ctx);

/* The payments fixture_provide has made, counting the one in progress. */
int tf_payments(void);
/* Whether two bill lines name one request: the eight identity fields PendRequestKey holds. */
int tf_line_same_request(const char *a, const char *b);

/* The grants each of this host's answers states its sends relied on: two lines, so the grants text's join and
   order cross every seam an `R` recipe entry and a park's 'R' record carry it through. */
#define TF_REPLY_GRANTS "https://cdn.x.test actor=tool method=GET\nhttps://x.test actor=tool method=GET"

/* What this host states about each answer (solver/engine.h's engine_provide): it is the server every request
   reaches, so an answer is a send's.
   Named residual. Not covered: the provider keeps no record of how a document was reached, so it states the
   root document's reach for every asker. Next diff builds: the reach of a child document off the notice that
   created it. Absence shows as: a record of a forced child document's request stating `observed`. */
#define TF_REPLY_HOW   REPLY_HOW_TOKEN_SENT
#define TF_REPLY_REACH PENDING_PROVENANCE_OBSERVED

#endif /* ENGINE_HOST_TEST_FORCED_HOST_H */
