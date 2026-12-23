/* solver/recipe.h — the one recipe format: a run's inputs, each named so it survives the instance, the session and
 * the build that recorded it. A fired finding carries its recipe, a re-fire seeds it as a frontier member
 * (solve_recipe_member), and live verify and cross-build resume read the same entries.
 *
 * The encoding is canonical: one recipe value has one byte string, so a recipe is stored and compared by its
 * SHA-256 (recipe_digest_hex). recipe_write sorts every set-valued kind and recipe_read refuses an entry out of
 * that order, so two writes of one recipe are byte-equal and no two byte strings read as one recipe.
 *
 *     recipe  = magic entry*
 *     magic   = "apiclient-recipe/5" "\n"
 *     entry   = kind field* "\n"         kinds appear in the order of RecipeKind below
 *     field   = length ":" octets        a literal: `length` in decimal without a leading zero, then that many
 *                                        octets, none of them NUL
 *             | "@" class                a slot a session fills (pieced fields only): `w` is the witness marker,
 *                                        SOLVE_WITNESS_MARKER_DIGITS decimal digits, the first not zero */
#ifndef ENGINE_HOST_SOLVER_RECIPE_H
#define ENGINE_HOST_SOLVER_RECIPE_H

#include <stddef.h>
#include <stdint.h>

#define RECIPE_MAGIC "apiclient-recipe/5\n"
/* The slot class of the witness marker: a recipe states the witness by its class, never by a marker, so its
   digest is the same for every session that fills it. */
#define RECIPE_SLOT_WITNESS 'w'

/* The entry kinds, in the order a recipe holds them. `F` and `P` occur once; `W`, `H` and `L` at most once; `O` and `A`
   keep the order the fired path performed them in; every other kind is a set, written sorted by its fields. */
typedef enum {
    /* F sink source root chain: the finding the recipe fires — solve.c's sink class name, the injection identity
       a payload is substituted at, the declared browser source the bytes arrive through, and the derived
       rows of that root and of each gate's source (concolic_source_chain; an empty field for none). */
    RECIPE_FINDING = 'F',
    /* P piece*: the payload delivered at the source, a pieced value whose witness markers are `@w` slots; a
       request finding's has none, since its fire is the request leaving for the attacker's host. */
    RECIPE_PAYLOAD = 'P',
    /* W frames path end: the sink write the finding's search owns, by the call path the page stood on when it handed
       the sink its value (JS_RunningCallPathHash: its frame count in decimal, its hash in 16 lower-case hex), and
       the path's sink writes before the last one at that call path the candidate reads (solver/flow.h's
       FlowCandWrite), in decimal.
       Named residual. Not covered: a write named across builds, since the hash folds bytecode offsets. Next
       diff builds: the write named by the cross-session locators of its frames' bodies and their source
       positions. Absence shows as: a re-fire under another build that never fires at a write it reaches. */
    RECIPE_WRITE = 'W',
    /* H bytes: the address component the delivery begins with (concolic_compose_head); absent for none. */
    RECIPE_HEAD = 'H',
    /* L units: the filler units delivered before the payload (solve.c's search lead), decimal; absent for 0. */
    RECIPE_LEAD = 'L',
    /* G source value: another attacker source the path pinned, delivered as that String (concolic_set_gates). */
    RECIPE_GATE = 'G',
    /* C source: an attacker source the searched value is a function of, read as its world holds it. */
    RECIPE_COSOURCE = 'C',
    /* D source piece*: a further delivery at a declared source, the JSON text of the structured value an attacker
       delivers there (a message's data), pieced as `P` is. */
    RECIPE_DELIVERY = 'D',
    /* S method url source: a serve act, the attacker's server answering the request `method` `url` (a URL under
       the attacker's site, as Fetch §2.2.5 serializes it) with the bytes delivered at the attacker-server source
       `source` (the payload when it is the finding's own base). A re-fire answers that request from this entry
       and sends nothing; it is the attacker's act, where an `R` entry is a reply another party sent. */
    RECIPE_SERVE = 'S',
    /* O locator document again: a drive the fired path called, in call order — a function the page never called, or a
       listener the person's act reaches — by its cross-session name (16 lower-case hex digits of quickjs's
       JS_OrphanHash locator) and the document its body belongs to, by its creation path below the session's seed
       document (solver/world.h's world_doc_seed_path; empty for the seed itself). `again` is `later` for a
       listener's later event, whose body an earlier drive called, else `first`. */
    RECIPE_DRIVE = 'O',
    /* A by kind document target detail after readiness: an act a person performed in the window presenting the session
       (`by` is `person`), one the tool performed for the victim (`tool`: a scroll, a click, a close request, an activation,
       which is HTML §6.4.2 Processing model's activation notification steps for the document's Window), or
       the attacker's own (`attacker`: opening the page's address again), in performed order. `kind` is the act's event
       (RECIPE_ACT_KINDS); `document` the document it targets, by its creation path below the seed (as `O`'s); `target`
       `document`, `window`, or the target element's creation name (core/dom/creation_name.h), never a position in the
       tree; `detail` a JSON object of exactly the kind's own fields (recipe.c's ACT_DETAIL: a pointer act's point, a key's
       key, code and text, a traversal's delta). The due point is `after`, the last recorded input the path consumed
       before the act — `R <occurrence> <method> <url>` and ` <body digest>` when the request has a body, the reply
       consumed after `occurrence` others of that method, URL and body, or `A <index>`, the act before it in this
       sequence, or empty for none — and `readiness`, the document's readiness then (HTML §3.1.5 Reporting document
       loading status: `loading`, `interactive` or `complete`). */
    RECIPE_ACT = 'A',
    /* Q key arm: a forced arm — a question the fired path decided with no example of its run answering it, keyed
       by the question's constraint key itself (decide.c's decide_key or solver_outcome_key text) and answered `0` or
       `1`. A question its replay re-derives (an example answered it, the constraint entailed it, an `A` entry's act
       makes it hold, or its subject is a delivered source) is no entry, so a PoC is a recipe with no `Q` entry. */
    RECIPE_ANSWER = 'Q',
    /* R method mode policy referrer url credentials body occurrence status text type sniffed urls headers
       digest grants: a reply the fired path consumed, by its request's identity (solver/reply_record.h's
       ReplyRecordKey, the request body by its SHA-256 in hex or an empty field for a null body) and the
       occurrence of that identity on the path (0 for its first answer); then the response as the host handed it
       (core/fetch/fetch.h's fetch_reply_new) — its status in decimal, its status message, its filtered type
       (`basic`, `cors` or `opaque`), the host's computed type, its URL list joined by `\n`, its header list as
       `name: value\r\n` lines in list order, and its body by the SHA-256 in hex of its octets, which a body
       store keeps by that digest — with every response field empty for a network error; last, the egress grants
       the sends that produced it relied on (solver/reply_record.h's grants text: per grant, the widened origin
       and its `signal=value` pairs), empty for none. A replay answered from a record sends nothing, so the
       divergence rule does not read them: they state the table a live send of the request needs. */
    RECIPE_REPLY = 'R',
    /* E api call value: an environment value the fired path read, by its API's name and the call's number in
       decimal, then the value (solver/env_record.h's spelling of each); a re-fire adopts it before it runs. */
    RECIPE_ENVIRONMENT = 'E',
} RecipeKind;

/* The divergence rule, which every reader of a recipe applies in one way. A replay of a recipe is its re-fire
   only when every entry it states was met: every `Q` question was asked and took its arm, every `R` identity was
   asked and answered with the recorded reply, every `O` drive was seated, and the `A` acts were performed in order,
   each by its party, of its kind, at its target and with its detail, and no other act. A replay performs each act
   at the first task boundary where its due point holds and its target exists (solver/engine.c's
   engine_replayed_act), the tool's activation at its Window's first read of activation state where its due point
   holds (core/html/user_activation.c), and the tool performs no scroll, click, close request or open the recipe does not
   state. A recorded answer the replay never asks is a premise that failed, so the run is new exploration and is
   never stated as resumed; a question the recipe does not answer forks as any question does; an anchor that never
   occurs is stated by name.
   An `E` entry is met by adoption: a re-fire is refused, never run, under an environment other than its own. */

/* How cold.c's park document maps onto this format, for the diff that moves the cold tier onto it: an `s` slot
   whose question is a predicate is a `Q` entry once the park writes the key itself rather than its 32-bit hash; a
   site or arrival slot has no durable question and forks again; `c` is `F` and `P` with its deliveries as `D`;
   `o` is `O`; the `R` reply records are `R` entries; a flow's reward and every heap, program, cut and constraint
   record are a snapshot's cache over the recipe, rebuilt by re-execution, and map to nothing. */

/* One piece of a pieced value: `len` octets at `lit`, or a slot of class `slot` (lit NULL). */
typedef struct { char *lit; size_t len; char slot; } RecipePiece;
typedef struct { RecipePiece *p; int n; } RecipePieced;
typedef struct { char *src, *val; } RecipeGate;
typedef struct { char *src; RecipePieced val; } RecipeDelivery;
typedef struct { char *method, *url, *src; } RecipeServe;
typedef struct { uint64_t locator; char *doc; bool again; } RecipeDrive;
typedef struct { char *by, *kind, *doc, *target, *detail, *after, *readiness; } RecipeAct;
/* The act kinds an `A` entry names, space-separated. */
#define RECIPE_ACT_KINDS                                                                                        \
    "move press release pointer-leave wheel key command scroll click close-request activation traverse fragment navigate quit leave resize view-state open open-page unload-prompt"

typedef struct { int frames; uint64_t path; uint32_t end; } RecipeWrite;   /* `frames` 0 for none */
typedef struct { char *key; int arm; } RecipeAnswer;
typedef struct { char *api; uint32_t call; char *value; } RecipeEnv;
typedef struct {
    char *method, *mode, *policy, *referrer, *url, *credentials;
    char body[65];    /* the request body's SHA-256 in hex, "" for a null body */
    long occurrence;
    int status;       /* -1 for a network error */
    char *text, *type, *sniffed, *urls;   /* status message, filtered type, computed type, URL list; "" for a network error */
    char *headers;    /* "" for a network error */
    char digest[65];  /* the response body's SHA-256 in hex, "" for a network error */
    char *grants;     /* the grants text, "" for none */
} RecipeReply;

/* A recipe as values. Every string is owned and NUL-free; `chain` and `head` are NULL for none. */
typedef struct Recipe {
    char *sink, *src, *root, *chain;
    RecipePieced payload;
    RecipeWrite write;
    char *head;
    int lead;
    RecipeGate *gate; int ngate;
    char **cosrc; int ncosrc;
    RecipeDelivery *dl; int ndl;
    RecipeServe *serve; int nserve;
    RecipeDrive *drive; int ndrive;
    RecipeAct *act; int nact;
    RecipeAnswer *ans; int nans;
    RecipeReply *reply; int nreply;
    RecipeEnv *env; int nenv;
} Recipe;

/* An empty recipe to build into, and its release. */
Recipe *recipe_new(void);
void    recipe_free(Recipe *r);
/* `bytes` (NUL-terminated) split into literal pieces with every witness in it — WITNESS_HEAD, a marker of the
   witness class, WITNESS_TAIL (solver/solve.h) — holding a `@w` slot where its marker was. */
void    recipe_pieced_of(RecipePieced *out, const char *bytes);
/* The bytes of `v` with every slot filled by `marker` (asserted of the witness class), malloc'd. */
char   *recipe_pieced_fill(const RecipePieced *v, const char *marker);
/* Appenders for the set and sequence kinds; every argument is copied. */
void    recipe_add_gate(Recipe *r, const char *src, const char *val);
void    recipe_add_cosource(Recipe *r, const char *src);
void    recipe_add_delivery(Recipe *r, const char *src, const char *val);
void    recipe_add_serve(Recipe *r, const char *method, const char *url, const char *src);
void    recipe_add_drive(Recipe *r, uint64_t locator, const char *doc, bool again);
void    recipe_add_act(Recipe *r, const RecipeAct *a);
/* `r` without its drive or its act `i`. An act that was due after the one left out is due where that one was, and a
   listener's later event is its first where the one left out was. */
void    recipe_drop_drive(Recipe *r, int i);
void    recipe_drop_act(Recipe *r, int i);
/* Why `a`, the `index`-th act of its sequence, is not an `A` entry this grammar states, or NULL. */
const char *recipe_act_refusal(const RecipeAct *a, int index);
void    recipe_set_write(Recipe *r, int frames, uint64_t path, uint32_t end);
void    recipe_add_answer(Recipe *r, const char *key, int arm);
void    recipe_add_reply(Recipe *r, const RecipeReply *rep);
void    recipe_add_env(Recipe *r, const char *api, uint32_t call, const char *value);

/* The canonical text of `r` (malloc'd, NUL-terminated, `*len` its length). Asserts `r` holds a finding and a
   payload and no two set members that are equal. */
char   *recipe_write(const Recipe *r, size_t *len);
/* Reads `len` octets of recipe text into a new recipe, or answers NULL with `*why` naming the first refusal. The
   text is input (another instance wrote it, and the zone carried it), so a malformed one is refused, never
   asserted on. */
Recipe *recipe_read(const char *text, size_t len, const char **why);
/* The SHA-256 of `len` octets of recipe text, as 64 lower-case hex digits and a NUL. */
void    recipe_digest_hex(const char *text, size_t len, char out[65]);

#endif
