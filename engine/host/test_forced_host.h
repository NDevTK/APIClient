/* The host's seam for a document's own host behaviour: the hooks a fixture/<doc>.c registers with TF_HOST, which
   test_forced.c's host asks at fixed points of a run, and the host facts those hooks read. Only the fixture files
   that register hooks include it, so a change to one document's host behaviour recompiles that document's file
   rather than every document's rows. */
#ifndef ENGINE_HOST_TEST_FORCED_HOST_H
#define ENGINE_HOST_TEST_FORCED_HOST_H

#include "quickjs.h"
#include "solver/flow.h"
#include "solver/cold.h"

/* One line of the zone's bill as fixture_provide splits it (engine_pending_split): `abs` its URL resolved
   against the document's address and serialized, `line` the line whole, and `key` the identity a reply is
   delivered under, in PendRequestKey's order (method, mode, referrer policy, referrer, headers, body, occurrence,
   URL as listed). */
typedef struct TfAsk {
    const char *abs, *line, *method, *destination, *provenance, *driven, *credentials, *mode, *occurrence;
    const char *key[8];
} TfAsk;

/* A fixture file's host hooks. A field left NULL is a point its documents do not act at. A process runs one
   document, and the host asks only the hooks whose `docs` name it. */
typedef struct TfHost {
    const char *const *docs;            /* the TF_DOCS members or flag-selected pages these hooks serve
                                           (TF_HOST_DOCS) */
    bool person_world;                  /* the exploring run is the person's world: it forks nothing and holds no unknown */
    void (*begin)(void);                /* once, after the park hook is installed and before the engine runs */
    void (*act)(JSContext *ctx);        /* at each payment, before its notices and its bill are read */
    void (*asked)(const TfAsk *a);      /* each line of a payment's bill, once its address is resolved */
    int (*hold)(const TfAsk *a);        /* 1 when the document's host owes the line's answer rather than writing
                                           it now; `pay` writes it */
    JSValue (*reply)(JSContext *ctx, const TfAsk *a);   /* the reply the host serves the line, or JS_UNINITIALIZED
                                                           for the host's own */
    void (*answered)(const TfAsk *a);   /* after the host served the line its reply */
    int (*pay)(JSContext *ctx);         /* after each payment's bill: writes the answers owed and due, and returns
                                           the records they filled */
    int (*holds)(const char *line);     /* whether a bill line names a request the document's host owes */
    void (*host_request)(const char *op, size_t len);   /* each host request answered, by its `op` field and
                                                           what follows it in the record (`len` bytes) */
    int (*holds_host_request)(const char *op);   /* whether the document's host holds a host request rather than
                                                    answering it now, by its `op` field onwards */
    void (*notice)(const char *nz, size_t len);  /* each engine notice the host drains (`len` bytes) */
    void (*consult)(JSContext *ctx);    /* each consultation of the park hook that answers the document's
                                           statements, before its sampling gate; `ctx` is the fixture's realm */
} TfHost;

/* The NULL-terminated list of document names a TfHost's `docs` holds. */
#define TF_HOST_DOCS(...) ((const char *const[]){ __VA_ARGS__, NULL })

/* Enters `h` into the table the host walks. Called before main, by the constructor TF_HOST defines. */
void tf_host_register(const TfHost *h);
/* Registers a document's host hooks from the file that defines them. */
#define TF_HOST(name, ...)                                                                                \
    static const TfHost tf_host_##name = { __VA_ARGS__ };                                                 \
    __attribute__((constructor)) static void tf_host_register_##name(void) { tf_host_register(&tf_host_##name); }

/* The source the host mints the injected application state as (`state` in a document's program); the braces
   are part of the name, and every reader of the fork census composes its keys from this one literal. */
#define FIXTURE_STATE_SRC "{state}"

/* Whether this run explores the TF_DOCS member `name`. */
int tf_doc_is(const char *name);
/* Whether this run's session is the exploring one (SESS_EXPLORE). */
int tf_exploring(void);
/* Whether this run's session is a resume, of either build (SESS_RESUME_SAME or SESS_RESUME_OTHER). */
int tf_resuming(void);
/* Whether that residue is read as another build's, which its recipes alone rebuild. */
int tf_resuming_other_build(void);
/* The result document flattened for a fixture's string reads, owned by the caller; NULL when the composition at
   rest was refused. */
char *tf_result_text(JSContext *ctx);

/* How many times this host answered the TF_SERVED address `abs`, one per request it was shown. */
int tf_served_answers(const char *abs);
/* The payments fixture_provide has made, counting the one in progress. */
int tf_payments(void);
/* Whether two bill lines name one request: the eight identity fields PendRequestKey holds. */
int tf_line_same_request(const char *a, const char *b);

/* The session this process runs (SESS_*), set once in main before the scheduler runs. */
extern int g_sess;
/* The cold page's host facts its rows read (fixture/cold.c), written by main's session machinery: the park and
   resume censuses, filled after the run (an exploring session leaves them at zero); the build verdicts of the
   residue session TWO resumed under three writer records (cold_resume_build): the host's own, a different binary
   while the residue claims this one, and a different binary the residue also claims; whether the park moment
   was met; whether the window that requested a park ever closed; and whether a resumed member's lineage is
   the whole run's (`emitting` its members that emit, `why` the first difference). */
extern ColdParked g_cp;
extern ColdResumed g_cr, g_cr_writer_own, g_cr_writer_forged, g_cr_writer_other;
int fixture_cold_moment_met(void);
int fixture_op_asked(void);
int fixture_whole_same(long *emitting, const char **why);
/* The members tagged at the park moment, -1 before the tag; the stubs a re-parking session's frontier held at
   its park, restoring and unwritten, -1 before it; and the exploring members on the arm of the document's
   memory.grow that went against its example, at the moment's tag and at a resume's first consultation. */
extern int g_moment_tagged, g_repark_restoring, g_repark_unwritten, g_moment_grow_assumed, g_resume_grow_assumed;
/* The zone's sends of the cold page's in-flight request: fixture/cold.c holds and pays them, test_forced.c keeps
   them across a park and answers a resume's awaits from them, and the rows read the counts. */
#define TF_COLD_LATE_CAP 8
typedef struct {
    char *line[TF_COLD_LATE_CAP], *abs[TF_COLD_LATE_CAP];   /* the distinct lines held and their URLs, owned */
    int n;
    char *kept[TF_COLD_LATE_CAP], *kept_abs[TF_COLD_LATE_CAP];   /* a resume's: the park session's, owned */
    int kept_n;
    long shown, paid, resent, kept_served;
} TfColdLate;
extern TfColdLate g_tf_late;
/* Provides the reply a held send's line `line` (split here) lands with under its pair, for the URL `abs`, and
   answers the records it filled. */
int tf_cold_late_answer(JSContext *ctx, char *line, const char *abs);

/* `--pressure-act none`: the run takes no forced pressure act, so a document whose act relocates its members runs
   as its own no-pressure twin (engine/build.mjs's pressure parity stage compares the two). */
extern int g_tf_pressure_none;
/* The allocator at its floor: tf_floor_place lowers the limit on what it may take from the system to what it holds
   and takes every free chunk, so each allocation is refused until memory is given back or tf_floor_lift gives the
   chunks back. Answers 1 once an allocation is seen refused, 0 if one still succeeds, 2 on a sanitized build.
   tf_floor_soak, with the floor placed, takes every free chunk since. */
int tf_floor_place(void);
void tf_floor_lift(void);
void tf_floor_soak(void);
/* The members a sale could still take (resident and not held), and the written stubs whose bytes are here rather
   than on the disk tier. */
int tf_sellable(void);
int tf_bytes_resident(void);

/* A sale's record (tf_sale_at): `listed` once a bill has named an owed request, `gave` the members
   the reclaim edge then gave back, `relisted` whether the bill still named the request after them, `moved` the
   asks `salefloor`'s floor then answered by moving a stub's bytes or a frozen segment to the disk tier (asked
   while either is here), `shed` the asks past them it answered before the floor (a snapshot shed, a trim, the
   sale's block), `wide` that `salewide`'s act ran, `unfunded` that `saleunfunded`'s did, `unfunded_vars` the
   compiles that act's releases dropped with pass 2 parked part-way (JS_FlowCodegenVarsAbandonedLife), counted from
   the floor's placing to its lift. */
typedef struct { int listed; long gave; int relisted; int floor; long moved, shed; int wide, unfunded;
                uint64_t unfunded_vars; } TfSaleState;
/* How a sale is taken: at the allocator's floor, as `salewide`'s, as `saleunfunded`'s. */
enum { TF_SALE_FLOOR = 1, TF_SALE_WIDE = 2, TF_SALE_UNFUNDED = 4 };
const char *tf_sale_at(TfSaleState *s, const char *owed, unsigned how, void (*first)(void));
/* `sellInStep()`'s record (fixture/sale.h's salestep); the global is installed in every realm. */
typedef struct { int calls, sold; long head0, head1; int dom0, dom1; uint32_t gen0, gen1; } TfStepState;
extern TfStepState g_tf_step;
/* The frontier's census, taken once per probe table (probes_eval) and read by probe_frontier_state. */
extern WfqCensus g_probe_frontier;
/* The host's records the navigation document's rows read: route declarations (`document.seed` notices) drained,
   and whether one named FIXTURE_DECLARED_ROUTE stating `derived`; and document loads asked for a cross-site
   address. Kept for every document, since the drain asserts each declaration's grammar. */
extern int g_seed_route_derived;
extern int g_seed_second_page;   /* the page `secondpage` navigates to was declared (fixture/secondpage.h) */
extern int g_seed_declarations;
extern int g_docfetch_cross_site;
/* The DOM walk charged when the engine run began (THREAD_WORK_DOM_WALK). */
extern long g_tf_walk_at_run;
/* The sources each routed post mints, written when it is routed and read by the rows; empty before. */
#define TF_DELIVERY_SRC_CAP 64
/* Drains the engine's notices, each shown to the document's `notice` hook; rows that count notices drain
   before reading. */
void tf_notices_drain(void);
/* The segment table's vector for the peer document `peer_doc`. */
const char *tf_peer_vector(JSContext *ctx, const char *peer_doc);
/* Routes a post from the peer document `peer_doc` to this instance, due at `due` (0: now); `data_src` and
   `origin_src`, when given, receive the delivery's attacker sources. */
void fixture_post_from_peer(JSContext *ctx, const char *peer_doc, const char *message, const char *origin,
                            char *data_src, char *origin_src, int64_t due);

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
