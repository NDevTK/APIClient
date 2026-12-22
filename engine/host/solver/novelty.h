/* Novelty against the product: what an emission is worth to the WFQ ledger.
 *
 * Every credit site names what it emitted as an identity, one digest per emission kind, computed here and only
 * here. The trusted zone keeps the union of the identities every instance of a cluster has emitted, in every
 * session, and hands it back (novelty_learn); a site pays 1 only for an identity absent from both its own table
 * and that set. A known fact is still recorded and merged; it is paid 0. The zone never computes an identity: it
 * stores the strings this file emits, so the two sides cannot disagree about a spelling.
 *
 * The set is scheduler state, not page state: it is not COW-captured, and a resumed flow reads the current set.
 */
#ifndef ENGINE_HOST_SOLVER_NOVELTY_H
#define ENGINE_HOST_SOLVER_NOVELTY_H

#include "core/json_buf.h"   /* JsonBuf: the composers below write into the caller's */
#include <stddef.h>
#include <stdint.h>

/* What an identity's kind is for: one credit site pays for it; or it counts, its line carrying a count after the digest,
   a fact the scheduler reads and no credit; or it only names a row, and no set holds it. */
typedef enum { NOVELTY_CREDIT = 0, NOVELTY_COUNTED, NOVELTY_NAME } NoveltyUse;

/* The emission kinds. The token is the wire spelling of the kind on a set line and is part of the digested spelling. */
#define NOVELTY_KINDS(X)                                                                                              \
    X(NOVELTY_ENDPOINT, "endpoint", NOVELTY_NAME)     /* solver/endpoint.c's record identity, scoped */               \
    X(NOVELTY_GROUP,    "group",    NOVELTY_CREDIT)   /* an endpoint: a method, a path template and an operation */    \
    X(NOVELTY_PARAM,    "param",    NOVELTY_CREDIT)   /* a query or body parameter's name on one endpoint */          \
    X(NOVELTY_HEADER,   "header",   NOVELTY_CREDIT)   /* a header name on one endpoint */                             \
    X(NOVELTY_SCRIPT,   "script",   NOVELTY_CREDIT)   /* a program the page loads, by its address's template */       \
    X(NOVELTY_SINK,     "sink",     NOVELTY_CREDIT)   /* solver/solve.c's search identity: sink class and source */   \
    X(NOVELTY_FINDING,  "finding",  NOVELTY_CREDIT)   /* a fire-verified PoC for that same (class, source) */         \
    X(NOVELTY_SENDER,   "sender",   NOVELTY_CREDIT)   /* a sender row a pinned detection demands of that search */    \
    X(NOVELTY_ENTRY,    "entry",    NOVELTY_CREDIT)   /* solver/entry_point.c's: an act and the listener it runs */   \
    X(NOVELTY_DRIVE,    "drive",    NOVELTY_COUNTED)  /* a drive of uncalled code: quickjs's locator of the body */
typedef enum {
#define NOVELTY_KIND_ENUM(id, token, use) id,
    NOVELTY_KINDS(NOVELTY_KIND_ENUM)
#undef NOVELTY_KIND_ENUM
    NOVELTY_KIND_N
} NoveltyKind;

/* The first 128 bits of SHA-256 over the canonical spelling. Wide enough that a collision is not a practical
   concern at any population this product can hold: a collision makes a novel emission read as known and costs
   it its point, and the birthday bound n^2 / 2^(w+1) at ten million identities is about 1.5e-25 for w = 128
   and 2.7e-6 for w = 64, a lost reward nothing could detect. */
typedef struct { uint64_t hi, lo; } NoveltyId;

/* The text a set line starts with, and the first field of every digested spelling: a change to any kind's
   fields is a new spelling, so a set persisted under an older one matches nothing rather than the wrong thing. */
#define NOVELTY_SPELLING "novelty/3"   /* 3: an endpoint is paid by its template */

/* The scope every identity of this instance is qualified by: the serialization of the root document address's
   origin (URL §4 "URL serializing" over its tuple origin), set once per agent before any credit site runs. An
   instance is one agent cluster, so a relative address spelled the same way in two of its documents names one
   resource only within the scope. Borrowed and copied. */
void novelty_set_scope(const char *scope);

/* One identity: `kind`, the scope, then `n` fields, each length-prefixed so that no byte a field holds can
   impersonate a separator. The fields are the kind's own table identity, in that table's order. */
NoveltyId novelty_id(NoveltyKind kind, const char *const *fields, int n);

/* `id` of `kind` as a set line spells it, `<kind token> <32 lowercase hex digits>`, into `out` of `n` bytes (at
   least NOVELTY_ID_TEXT); answers its length. The one speller, which every surface naming an identity calls. */
enum { NOVELTY_ID_TEXT = 48 };
int novelty_id_spell(char *out, size_t n, NoveltyKind kind, NoveltyId id);

/* Files `id` as one this instance has emitted and answers whether it is novel: absent from the known set. The
   caller's own table has just answered "new" for it, so an identity already filed here means that table's
   identity and this one disagree, which is asserted at `file`/`line`, the caller's. */
int  novelty_note_at(NoveltyKind kind, NoveltyId id, const char *file, int line);
#define novelty_note(kind, id) novelty_note_at((kind), (id), __FILE__, __LINE__)

/* Files `id` where this instance has not and answers whether it is new to it and to the product: for a kind several
   records share an identity of, so no table of the caller's has answered for it. */
int  novelty_file(NoveltyKind kind, NoveltyId id);

/* The credit site's one ask: pays the running flow 1.0 through flow_credit_emit when `novel`, and counts the
   ask as paid or known-unpaid under `kind` either way. Every novel identity is worth the same: the kinds are
   what an identity is, never a weight on it. */
void novelty_credit(NoveltyKind kind, int novel);
/* Lifetime counts of the paid credits of credit kind `kind`: `paid` every novel ask, `landed` those credited to the
   flow holding the thread (flow_credit_emit). Never reset (novelty_free leaves them), so a difference across an
   interval of one instance is that interval's. Read by the pick ledger only; nothing ranks by them. */
typedef struct { long paid, landed; } NoveltyCreditLife;
NoveltyCreditLife novelty_credit_life(NoveltyKind kind);
/* The wire token of `kind` ("endpoint", …), and whether a credit site pays for it. */
const char *novelty_kind_name(NoveltyKind kind);
int novelty_kind_is_credit(NoveltyKind kind);
/* The novel value that reached an account: 1.0 per novelty_credit paid ask whose flow_credit_emit paid a flow,
   which is the document's novel value as Level 1 ranks it. A novel emission on host time (no flow holds the
   thread) is counted paid in the census and is not in this sum. */
double novelty_landed_value(void);

/* How many drives of uncalled code under `id` (NOVELTY_DRIVE) were explored before a drive seeded now: the
   product's, which the zone hands this instance less its own (novelty_learn's text), plus this instance's
   explored ones. That is the count the drive's optimism term reads (solver/flow.h's `orphan_seen`). A read; a
   drive minted and never dispatched explored nothing and is not counted. */
unsigned novelty_drive_seen(NoveltyId id);
/* Files a drive under `id` at its first dispatch, the start of its exploration, with the count `seen` it read at
   its seed and its completed units `visits` there, for the census. One identity may be filed more than once: it
   names a script's content and a position, and each compile of the same bytes (a chunk each flow fetches and
   runs) makes a body of its own. The set's count column carries how many. */
void novelty_drive_explored(NoveltyId id, unsigned seen, int64_t visits);

/* The zone's known identities, as serialized typed text: the line NOVELTY_SPELLING, then one line per identity,
   `<kind token> <32 lowercase hex digits>`, and for a counted kind ` <count>` after it, newline-terminated; a
   counted line raises the known count to its own, never lowers it. Additive; may be called any number of times,
   including before the agent's document exists. A text under another spelling is refused whole and counted. */
void novelty_learn(const char *text);

/* The identities this instance filed since the take last reached the end, as one page of set text (the line
   NOVELTY_SPELLING, then lines in filing order, a counted one with this instance's own count at the take), or ""
   once every filed identity was taken. The trusted zone asks after each step until "", so it folds what grew in
   time proportional to the growth. The page is this file's until the next call. */
const char *novelty_take(void);

/* The `_novelty` member of the result document (owned): the spelling, the scope, the per-kind census of asks
   (paid + knownUnpaid) and the set sizes, `identities`, every identity this instance filed, as set lines without
   their newline (a counted one with this instance's own count), and `drives`, each drive filed with the count it
   read. */
int novelty_json(JsonBuf *b);   /* written at the end of `b`; 0 when `b` was lost */

/* Releases both sets and the census; the agent's release column calls it beside endpoint_free. */
void novelty_free(void);

#endif
