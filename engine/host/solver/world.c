/* The world registry — see world.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/world.h"
#include "solver/decide.h"   /* decide_history_name: what a minted document name is identified by */
#include "solver/flow.h"     /* flow_running: which timeline, if any, is creating */
#include "solver/reclaim.h"
#include "solver/paged.h"

/* A LOCALLY MINTED WORLD and the fork edge that produced it. Kept as a flat array indexed by serial-1, because
   serials are dense and monotonic: a world's parent is one load, and the ancestry walk is a pointer chase over
   contiguous memory on the hottest path in the engine.
 *
 * `forked` AND `sent` ARE TWO FACTS ABOUT A WORLD'S LIFE, and each of them is what makes one of this file's
 * answers correct rather than nearly correct.
 *   - `forked` — a child was minted from it, so NO FLOW HOLDS IT any more (world.h, world_mint_child): a fork
 *     retires the fork point and mints a child for EACH arm. It is what makes an ancestry a chain of DEAD
 *     worlds, which is the whole reason a peer may fork an ancestor's segment: a segment nothing will write to
 *     again cannot leak one arm's later writes into the other's.
 *   - `sent` — this world has itself crossed the seam as the HEAD of a vector, which is the only way a peer can
 *     come to hold a segment keyed by it. An ancestor that never crossed is therefore an ancestor no peer can
 *     be holding, and naming it in a vector is a field every reader scans past. Retiring the fork point makes a
 *     flow's world change at EVERY branch it takes, so the unfiltered chain would grow with the number of
 *     branches rather than with the fork depth at birth — thousands of fields on a page whose boot flow forks
 *     freely, past the 512-byte record every sender writes into. Filtering is not a size optimisation: it is
 *     what keeps the chain O(this flow's cross-instance history), which is the only part of it that carries
 *     information.
 *   - `held` AND `live_kids` — the two facts a DEATH is decided from, and they are two rather than one because
 *     a world is reachable at a peer for two different reasons. `held` is "a live flow's world is this one",
 *     true from the mint and false the instant either the flow leaves the frontier or a fork retires it (a
 *     fork mints a child for BOTH arms, so a live flow's world is never a retired one). `live_kids` is how
 *     many of its children are still live, which is what makes a RETIRED world reachable: world_segment
 *     materializes a descendant by FORKING the nearest ancestor present, so an ancestor with a live
 *     descendant is a segment some future arrival will fork. A world is dead when neither holds, and its
 *     death releases one from its parent — the collapse in world_flow_gone, which is O(depth) and never a
 *     refcount on the segment itself. */
typedef struct {
    WorldId  parent;    /* WORLD_NONE for a root */
    bool     sent;      /* a peer may hold a segment keyed by it: it crossed as the head of a vector, and its
                           death has not been announced yet */
    bool     forked;    /* a child was minted from it: it is a retired fork point and names no flow */
    bool     held;      /* a live flow's world is this one */
    bool     parked;    /* minted again for a world of the session a resume read (world_mint_parked) */
    bool     unborn;    /* parked, and no flow of this session has stood at or below it yet */
    uint32_t live_kids; /* children that are still live */
    uint32_t depth;     /* fork edges between it and its root */
    uint32_t jump;      /* serial of an ancestor (itself for a root), placed by mint's skew-binary rule */
    int64_t  branch_at; /* the branching flow's reply clock at the branch that minted it; WORLD_AT_NONE for a root
                           and for a world that continues a parked one, neither of which is a branch */
} MintedWorld;

/* A SEGMENT this instance holds for a world minted somewhere ELSE. Sparse — only worlds that actually reached
   this instance appear — so a linear table indexed by nothing in particular is the right shape, and its length
   is the number of foreign worlds that touched this document rather than the sender's frontier size.
   `vector` IS ITS CROSS-TIER NAME — the wire form it was materialized from, kept because that is the segment's
   whole recipe (world.h, world_segments_park) and because the WorldId beside it cannot be written down: `doc`
   is this instance's handle into its own table and names a different document in a peer's. Kept at
   materialization rather than rebuilt at the park, so what crosses is the vector that actually built this
   segment and not one re-derived from edges only the MINTING instance holds.
   THE TABLE IS ORDERED BY MATERIALIZATION, which is a topological order over the fork edges: a segment forks
   the nearest ancestor PRESENT when it is built, so an ancestor is always earlier. The park emits in that
   order and the resume's forward pass then finds every ancestor already there — which is why world_release
   removes in place rather than swapping the tail down. */
typedef struct {
    WorldId   id;
    CowDelta *delta;
    char     *vector;
} ForeignSegment;

static uint32_t g_doc;
static uint32_t g_next_serial;
/* THIS SESSION'S GENERATION — see world.h. Zero is a real value (a document nobody has parked), which is why
   nothing here tests it for presence: what a name needs is that no OTHER session of this document mints it. */
static uint32_t g_session;

/* THE DOCUMENT NAME TABLE. A handle is an index+1, so 0 stays the NONE value; the table is append-only for the
   life of the instance because a handle already stored in a WindowProxy or a WorldId must never come to mean a
   different document. It is small by construction — one entry per document this instance has ever named. */
/* NO `JSContext *realm` COLUMN — see the record below, which is the whole of why and the only thing
   standing between the next reader and re-adding one. */
/* `minter` is the timeline whose creation first minted the name here (WORLD_NONE for the pre-boot baseline),
   read by world_mint_doc's assert; `minted` says the name was minted here at all, and not only interned. */
typedef struct { char *name; bool hosted; bool minted; WorldId minter; } DocEntry;
/* The pre-boot baseline's creations so far: its ordinal, since it has no decision history to count under. */
static int g_baseline_mints;
static DocEntry *g_docs;
static uint32_t g_docs_n, g_docs_cap;

uint32_t world_doc_intern(const char *name)
{
    uint32_t i;

    DCHECK(name != NULL && *name, "a document with no name was interned — the name is what crosses the seam, so "
                                  "an empty one names every document at once");
    for (i = 0; i < g_docs_n; i++)
        if (!strcmp(g_docs[i].name, name)) return i + 1;
    if (g_docs_n == g_docs_cap) {
        uint32_t cap = g_docs_cap ? g_docs_cap * 2 : 8;
        DocEntry *g = reclaim_realloc(g_docs, cap * sizeof *g);
        CHECK(g != NULL, "world registry: OOM recording a document name — a document whose name is lost can "
                         "never be routed to, so every read through it would park its flow forever");
        g_docs = g;
        g_docs_cap = cap;
    }
    memset(&g_docs[g_docs_n], 0, sizeof g_docs[g_docs_n]);
    g_docs[g_docs_n].name = reclaim_strdup(name);
    CHECK(g_docs[g_docs_n].name != NULL, "world registry: OOM recording a document name");
    return ++g_docs_n;
}

const char *world_doc_name(uint32_t doc)
{
    DCHECK(doc != 0 && doc <= g_docs_n, "a document handle that names no document was serialized — a handle is "
                                        "this instance's index into its own name table and means nothing else");
    return g_docs[doc - 1].name;
}

bool world_doc_hosted(uint32_t doc)
{
    DCHECK(doc != 0 && doc <= g_docs_n, "whether this instance holds a document was asked of a handle that "
                                        "names no document");
    return g_docs[doc - 1].hosted;
}

/* THE MESSAGES BELOW SAID `a realm was built` AND THIS ENTRY DOES NOT BUILD ONE, which the block below makes
   load-bearing rather than pedantic: a document has one realm PER TIMELINE, so `a document has ONE realm, and a
   second would give the same name two globals with two object graphs` — the retired second message, kept in its
   own words — is a rule this engine does not obey and is exactly what a reader re-derives from the word `twice`.
   What is instance-global and may be said once is HOSTING: whether this agent, rather than a peer, holds the
   document named `doc`. No timeline can disagree about that, which is why it stays here and the realm did not. */
void world_doc_adopt(uint32_t doc)
{
    DCHECK(doc != 0 && doc <= g_docs_n, "this agent was said to HOLD a document handle that names no document");
    /* Every timeline whose history creates the document says so, and a name is shared by all of them
       (world_mint_doc), so a second statement from another timeline is the same fact. One timeline cannot make
       it twice: its own ordinal makes each of its creations a different name. */
    g_docs[doc - 1].hosted = true;
}

/* THERE IS NO (document -> realm) ROW HERE, AND THIS RECORD IS WHAT STOPS ONE BEING RE-ADDED. Two entries
   stood at this line — `world_doc_realm_set(uint32_t doc, JSContext *realm)` writing `g_docs[doc - 1].realm`
   and `world_doc_realm(uint32_t doc)` returning it — with a `JSContext *realm` column on `DocEntry` above.
 *
 * THE ARGUMENT FOR THE ROW WAS SOUND AS FAR AS IT WENT, WHICH IS WHY A READER RE-DERIVES IT. A realm IS a
 * document (core/dom/document.c), so which realm `doc` is is a fact about the document and belongs on the
 * document's own row rather than in a table of its own; and the two edges that keep such a row honest are the
 * document's own — `document_install` is the moment a realm becomes the realm OF a document, and
 * `document_free`, reached from the realm's own teardown hook, is the moment it stops being one. A row written
 * and cleared at those two edges needs no walk and can never answer for a realm that is GONE.
 *
 * AND THAT IS THE ONLY HAZARD A PAIR OF EDGES CAN CLOSE. No pair of edges can make ONE value right while TWO
 * realms are LIVE, and two are the ordinary case rather than an edge: a realm is PER-FLOW state.
 * `ProxyData`'s own `realm` is a POD field inside the bytes proxy_of captures (core/frame/window_proxy.c), so a
 * navigable's initial about:blank Document is materialized once per TIMELINE that reads through it, and each
 * arm's materialization rides its own delta where no other arm can observe it. ANY TWO FLOWS SUFFICE and no
 * fork relationship is needed — a flow and the LOAD JOB it enqueued read that field as NULL independently,
 * which is why the smoke run that fired this abort reads 0 fork(s) and an EMPTY fork table. The row was keyed
 * by DOCUMENT where the binding is (document, WORLD), so it did not merely answer imprecisely: it ABORTED on
 * the second write, and that crash was doing PROTECTIVE work rather than being over-strict, because holding the
 * LATEST or the FIRST would have handed a cross-instance read the wrong arm's realm — the one failure the
 * per-flow delta exists to prevent.
 *
 * AND NEITHER REMEDY THAT CRASH NAMED WAS AVAILABLE, kept here because a reader who re-derives the row will
 * re-derive them with it. They were `either the built realm is state the flow's delta carries, or the navigable
 * is materialized once for all of its timelines`. The FIRST was ALREADY TRUE when it was written — the field
 * named above rides PROXY_REC — so it sent its one reader to build what was standing, which is WHY two arms
 * each reached the write. The SECOND is unbuildable at a LAZY materialization: solver/cow.c makes an object a
 * flow creates after its last fork flow-PRIVATE and never captured, so a realm built by a non-boot arm cannot
 * be a sibling's baseline, and materializing EAGERLY at creation is the realm-per-navigable cost
 * core/frame/navigable.h's deferral exists to avoid.
 *
 * SO THE ANSWER IS NOT A BETTER ROW, IT IS NO ROW. core/frame/window_proxy.c's
 * `window_proxy_realm_of_document` scans this agent's live navigables and reads the match's PER-FLOW `realm`,
 * so the answer is the ASKING TIMELINE's and two timelines holding two realms for one name is a question with
 * two answers rather than a collision. A column re-added here would be a SECOND COPY of a field that already
 * rides the delta, kept in the one place where no world can be named — and `g_docs` is reachable from host
 * entries with no flow of their own, which is exactly what makes it look like the right home and exactly why
 * it is not.
 *
 * WHAT STAYS HERE IS THE PAIR OF STATEMENTS THAT REALLY ARE INSTANCE-GLOBAL: minting a NAME and HOSTING it,
 * neither of which any timeline can disagree about. Building the realm was the third, and it was never the
 * registry's. */

/* A NAME HAS NO MAXIMUM LENGTH, AND THE FIXED BUFFER THAT USED TO STAND HERE WAS A CAP IN §scheduler's SENSE.
 * It was `char buf[64]` with a DCHECK refusing anything longer, and the refusal's own advice was "the fix is to
 * grow it" — which is the answer a bound always offers and never the right one. A larger constant is the same
 * constant. `engine.c`'s two notice writers already size from the name and say why in as many words ("a
 * document name nests one component per navigable depth, so a constant here is a cap on the frame tree"); this
 * minter, which is where every one of those names is BORN, did not get the same treatment.
 *
 * AND THE MESSAGE MISDIAGNOSED WHAT MAKES A NAME GROW, which is worse than the cap: it sent the reader to look
 * for a deep frame tree. Names nest per COMPONENT, and there are TWO callers that add one. §7.3.1.3's create
 * adds a component per navigable DEPTH (navigable.c's create-a-new-child-navigable, `world_mint_doc(
 * document_doc(ctx))`) — that is the reading the old text described. But a NAVIGATION of an already-
 * materialized navigable also mints, under that navigable's CURRENT document (`world_mint_doc(
 * window_proxy_doc(proxy))`), so the name of a navigable's Nth document carries all N-1 before it and the
 * length tracks how many times ONE navigable has been navigated. That is the growth a forced-execution
 * frontier actually produces, and it is unbounded by construction because §scheduler says a flow count is: the
 * file that first exceeded 64 bytes has every one of its frames at depth ONE, so a reader following the old
 * message would have hunted a seventeen-deep tree that is not there and concluded the crash was spurious.
 *
 * WHETHER A NAVIGATION SHOULD NEST AT ALL IS A REAL QUESTION AND IS NOT SETTLED HERE. A navigable's successive
 * documents are siblings in TIME, not descendants, so nesting makes the name encode history. What the nesting
 * buys is uniqueness by induction with no allocator and no round trip, which is what navigable.h says makes
 * creation synchronous — so the alternative has to keep that property and this is not the diff that finds one.
 * What is settled is that the LENGTH must not be a limit, whichever way that question goes. */
uint32_t world_mint_doc(uint32_t parent)
{
    const char *self;
    char *buf;
    size_t cap;
    uint32_t doc;
    uint64_t history;
    int ordinal;
    Flow *f;

    DCHECK(parent != 0 && parent <= g_docs_n, "a document was created by a parent that names no document");
    DCHECK(g_doc != 0, "a document was created before world_registry_init named the one creating it");
    self = world_doc_name(parent);
    /* "<parent>.<ordinal>-<history>": the creating timeline's consumed decisions and its count of creations
       at them (decide_history_name), so a replay of that history re-mints the name and two timelines that
       diverged at a recorded branch mint two. Unique within a timeline by the ordinal, and synchronous. The 30
       is the '.', a `int`'s ten digits, the '-', sixteen hex digits and the NUL. */
    f = flow_running();
    if (f) decide_history_name(&history, &ordinal);
    else {
        /* The pre-boot baseline, which every flow stands on and no flow made: a parse-created frame. Its history
           is one slot under question 0, which dec_append refuses to record, so no flow's history starts with it
           and no flow's creation shares its name. A new session's install re-mints the same names in order. */
        history = (1469598103934665603ULL ^ 0) * 1099511628211ULL;
        ordinal = ++g_baseline_mints;
        CHECK(ordinal > 0, "world registry: the baseline's creation ordinal wrapped — the next name collides");
    }
    cap = strlen(self) + 30;
    buf = reclaim_malloc(cap);
    CHECK(buf != NULL, "world registry: OOM minting a document name — a document that cannot be named can "
                       "never be routed to, so every read through it would park its flow forever");
    snprintf(buf, cap, "%s.%d-%016llx", self, ordinal, (unsigned long long)history);
    doc = world_doc_intern(buf);   /* interning COPIES; this buffer is ours to release */
    free(buf);
    /* A name minted again is the same creation in another timeline (siblings over one history), or in this one
       re-executed: a rebuilt member keeps its world and replays its path below its recorded coordinate, and its
       sale gave back the document the first execution created. Any other re-mint is one the creating timeline
       already sees: the baseline's, or its own ancestry's. */
    if (g_docs[doc - 1].minted)
        DCHECK(!world_is_none(g_docs[doc - 1].minter) &&
                   (f == NULL || flow_in_prefix(f) || !world_descends_from(f->world, g_docs[doc - 1].minter)),
               "a creation minted the name of a document its own timeline already sees — the baseline's, or one "
               "its ancestry made — so two documents of one timeline share one identity");
    else {
        g_docs[doc - 1].minted = true;
        g_docs[doc - 1].minter = f ? f->world : WORLD_NONE;
    }
    return doc;
}

const char *world_doc_seed_path(uint32_t doc)
{
    const char *name = world_doc_name(doc);

    return name + strcspn(name, ".");
}

uint32_t world_doc_of_seed_path(const char *path)
{
    const char *seed = world_doc_name(g_doc);
    size_t n = strcspn(seed, "."), m;
    uint32_t doc;
    char *buf;

    DCHECK(path != NULL && (*path == '\0' || *path == '.'),
           "a document was named by a seed path that is not one — a recipe's reader refuses any other spelling");
    m = strlen(path);
    buf = reclaim_malloc(n + m + 1);
    CHECK(buf != NULL, "world registry: OOM naming a recipe's document");
    memcpy(buf, seed, n);
    memcpy(buf + n, path, m + 1);
    doc = world_doc_intern(buf);
    free(buf);
    return doc;
}

static void world_segment_counts_reset(void);   /* defined with the counters it clears */
static void world_gone_reset(void);             /* defined with the buffer it empties */

/* The minted worlds: serial `i + 1` is MINTED_AT(i), held in a Paged array (solver/paged.h), so a mint asks the
   allocator for at most a page at every count, never one block the size of every world this document has minted,
   which at the RAM floor only new address space could answer. A row's address is stable for the registry's life. */
static Paged g_minted = PAGED_INIT(MintedWorld, reclaim_calloc);
#define MINTED_AT(i) (*(MintedWorld *)paged_at(&g_minted, (size_t)(i)))
static uint32_t     g_minted_n;
static WorldAncestryCensus g_ancestry;

static ForeignSegment *g_segs;
static int             g_segs_n, g_segs_cap;

/* THE TWO GROWABLE BUFFERS THIS FILE OWNS — one per DIRECTION of the wire form, and neither has a capacity a
   caller states. A fixed cap on either is a bound §scheduler forbids and it is not the harmless kind: the write
   side truncates a chain (the peer forks a more distant ancestor and silently loses every write in between) and
   the read side used to DFAIL, which is a crash on a page whose flow simply branched more times than a stack
   array had room for. They grow and are freed with the registry. */
static WorldId *g_anc;      static int g_anc_n, g_anc_cap;
static WorldId *g_parsed;   static int g_parsed_cap;
/* Each ancestor's coordinate (world.h's WORLD_AT_NONE), parallel to the two buffers above and grown with them. */
static int64_t *g_anc_at;   static int g_anc_at_cap;
static int64_t *g_parsed_at; static int g_parsed_at_cap;
/* AND A PAIR MORE FOR THE ONE QUESTION THAT IS ABOUT TWO VECTORS AT ONCE (world_vec_relate). The published
   parse borrows g_parsed to its caller until the next call, so answering a relation out of it would have handed
   the comparison ONE ancestry twice — the second parse moving the buffer the first result names. Two buffers,
   no capacity, freed with the registry like every other one here. */
static WorldId *g_rel_a, *g_rel_b;   static int g_rel_a_cap, g_rel_b_cap;
static int64_t *g_rel_a_at, *g_rel_b_at; static int g_rel_a_at_cap, g_rel_b_at_cap;
/* AND THE OUTBOUND HALF OF A DEATH. A collapse can free a whole chain at once and a park
   frees every world a session ever sent, so the count is the session's history and not a number a caller can
   state — the same reason neither buffer above takes a capacity. Each entry is owned here and freed at the
   start of the next call, which is what makes the borrow window in world.h a statement rather than a hope. */
static char **g_gone;       static int g_gone_n, g_gone_cap;
/* …AND THE FOURTH, WHICH OWNS NOTHING. world_segments_park hands out the vectors the SEGMENTS own, so this is
   an array of borrowed pointers and only the array is freed — one entry per foreign segment held, which is a
   number the park is about to write a record for each of anyway. */
static const char **g_carried; static int g_carried_cap;

void world_registry_init(const char *doc_name)
{
    uint32_t doc;

    DCHECK(doc_name != NULL && *doc_name, "the world registry was given no document name — the host names the "
                                          "root document because only it knows there is more than one");
    doc = world_doc_intern(doc_name);
    DCHECK(g_doc == 0 || g_doc == doc, "the world registry was re-initialised with a different document name "
                                       "— one instance is one document, and its worlds are named by it");
    g_doc = doc;
    /* THE ROOT'S REALM IS THIS INSTANCE'S, by definition: the host named this document because it is the one it
       built the agent for. Every other document is hosted only once a realm has been built for it. */
    if (!g_docs[doc - 1].hosted) world_doc_adopt(doc);
    g_next_serial = 1;
    /* THE GENERATION IS NOT ASSIGNED HERE, AND THAT IS THE STATEMENT. A document reaching this line for the
       first time is generation 0 — the host minted its name for THIS load, so it can collide with nothing —
       and a RESUMED one is handed its namespace later, by the residue (world_session_resume). Re-initialising
       after that would silently put it back to the ended session's names, so it is asserted rather than set. */
    DCHECK(g_session == 0,
           "the world registry was re-initialised after a resumed session had installed its generation — every "
           "world minted from here would carry the names of the session that parked, which a peer that never "
           "left memory already keys its segments on");
}

uint32_t world_session(void)
{
    DCHECK(g_doc != 0, "this instance's generation was asked for before world_registry_init named its document "
                       "— a generation is one coordinate of a name and there is nothing here yet to name");
    return g_session;
}

void world_session_resume(uint32_t prev)
{
    DCHECK(g_doc != 0, "a resumed generation was installed before world_registry_init named this document");
    DCHECK(g_minted_n == 0,
           "a generation was installed after this session had already minted a world — every name minted "
           "before it carries the ENDED session's generation, so a peer that never left memory answers those "
           "flows out of segments the session that parked already owns. The generation record is the FIRST in "
           "a park document precisely so this cannot happen");
    DCHECK(g_session == 0, "a session's generation was installed twice — a session has one, and the second "
                           "would rename every world minted after it");
    g_session = prev + 1;
    DCHECK(g_session != 0, "the world generation counter wrapped — every name this session mints collides with "
                           "a session a peer may still hold segments for, merging two timelines");
}

void world_registry_free(JSContext *ctx)
{
    int i;
    for (i = 0; i < g_segs_n; i++) {
        cow_delta_pin(g_segs[i].delta, -1);
        cow_delta_release(ctx, g_segs[i].delta);
        free(g_segs[i].vector);   /* the segment's cross-tier name is the segment's, and dies with it */
    }
    free(g_carried); g_carried = NULL; g_carried_cap = 0;
    free(g_segs);
    g_segs = NULL;
    g_segs_n = g_segs_cap = 0;
    paged_free(&g_minted);
    g_minted_n = 0;
    /* AND THE TWO WIRE-FORM BUFFERS, which belong to the registry because the registry ALLOCATED them: they
       are malloc'd rather than GC objects, so nothing in the runtime's own walk would ever name them and this
       release column is the only thing that can give them back. The reason stated here was a host running
       several documents in one process carrying "one instance's scratch into the next", and that is wrong
       twice — no host reaches a second one of these registries (the counts at the end of this function carry
       the derivation and its retirement condition), and CONTENT COULD NOT CROSS ONE ANYWAY, because every
       reader rewrites before it reads: world_ancestry sets `g_anc_n` to 0 at its head, and world_parse_into
       fills its out-buffer and returns the count. What survives a carry is CAPACITY, which is what these
       buffers are for. */
    free(g_anc);    g_anc = NULL;    g_anc_n = g_anc_cap = 0;
    free(g_parsed); g_parsed = NULL; g_parsed_cap = 0;
    free(g_anc_at); g_anc_at = NULL; g_anc_at_cap = 0;
    free(g_parsed_at); g_parsed_at = NULL; g_parsed_at_cap = 0;
    /* …AND THE RELATION'S PAIR, by the same sentence. They are a THIRD and FOURTH buffer rather than a second
       use of g_parsed because the question they answer is about two vectors at once — world_vec_relate parses
       into both in adjacent statements and then reads the FIRST answer, so one buffer would have the second
       parse overwrite it. The clause about a host carrying "one instance's interned handles into the next
       instance's comparison" went with the one above, for the two reasons given there. */
    free(g_rel_a);  g_rel_a = NULL;  g_rel_a_cap = 0;
    free(g_rel_b);  g_rel_b = NULL;  g_rel_b_cap = 0;
    free(g_rel_a_at); g_rel_a_at = NULL; g_rel_a_at_cap = 0;
    free(g_rel_b_at); g_rel_b_at = NULL; g_rel_b_at_cap = 0;
    world_gone_reset();
    free(g_gone);   g_gone = NULL;   g_gone_cap = 0;
    for (i = 0; i < (int)g_docs_n; i++) free(g_docs[i].name);
    free(g_docs);
    g_docs = NULL;
    g_docs_n = g_docs_cap = 0;
    g_baseline_mints = 0;
    g_doc = 0;
    g_next_serial = 0;
    g_session = 0;
    /* THE COUNTS GO WITH THE REGISTRY, because they say what THIS instance's seam did — and this reset is
       what makes them the AGENT's rather than the PROCESS's.
       THE HOST NAMED HERE WAS THE WRONG ONE, and the sentence was false when it was written rather than
       overtaken: it said "a host that runs several documents in one process (the native WPT runner) would
       otherwise report the previous one's", and that runner builds exactly ONE top-level document per process
       — `main` and `wpt_child_main` each reach `wpt_build_document` once, its cross-origin child is a FORKED
       process re-executed with `--document`, and its same-origin child is `wpt_child_realm`, which calls no
       `_init`. The host that does take a second document in one process is the extension's, through
       `qjs_join`, and that path reaches neither an init nor a release — so those two documents SHARE these
       counts by construction, which is the opposite of what the retired sentence promised.
       READ OFF THE CALLS: `world_registry_free` has one caller, `flow_registry_free`, and `qjs_init` refuses
       a second rooting with an always-fatal `CHECK(g_dom == NULL)`. This line is also the ONLY thing that
       could ever let a second, differently-named document name this registry, because world_registry_init
       asserts `g_doc == 0 || g_doc == doc` and `g_doc` is cleared just above — so the counts reset is bound
       to that same event rather than to any host's habits.
       RETIRED BY a world_registry_init reached after this free within one process, which is one grep
       (`git grep -n 'flow_registry_init\|world_registry_init' -- engine/host`) and would show as
       `_worldSegmentsMade`/`_worldSegmentsForked` FALLING between two `qjs_result` calls of one instance. */
    world_segment_counts_reset();
}

static WorldId mint(WorldId parent, bool parked, int64_t at)
{
    WorldId w;

    DCHECK(g_doc != 0, "a world was minted before world_registry_init named this document");
    CHECK(paged_grow(&g_minted, (size_t)g_minted_n + 1),
          "world registry: OOM recording a world — a world whose ancestry is lost can never be materialized by a "
          "peer, which silently drops that flow's writes in another document");
    memset(&MINTED_AT(g_minted_n), 0, sizeof MINTED_AT(g_minted_n));
    /* A reply clock only climbs along the chain that holds it, so an edge's coordinate is at or after its parent's
       (a root's, WORLD_AT_NONE, being before every clock); world_at's climb relies on it. Only a root, or the
       continuation of one (world_mint_resumed), has none. */
    DCHECKF(at >= WORLD_AT_NONE && (world_is_none(parent) || at >= MINTED_AT(parent.serial - 1).branch_at),
            "a world was minted at coordinate %lld below a world entered at %lld — an edge's coordinate is the "
            "reply clock its chain left the parent at, which climbs along the chain", (long long)at,
            (long long)(world_is_none(parent) ? WORLD_AT_NONE : MINTED_AT(parent.serial - 1).branch_at));
    MINTED_AT(g_minted_n).parent = parent;
    MINTED_AT(g_minted_n).branch_at = at;
    /* The jump pointer of Myers' skew-binary random-access list ("An applicative random-access stack", 1983):
       a child jumps two of its parent's jumps when those two span equal depths, and to its parent otherwise, so
       the jumps from any world span the skew-binary decomposition of its depth and world_level_ancestor reaches
       any depth above it in O(log depth) steps. A root jumps to itself. */
    MINTED_AT(g_minted_n).jump = g_minted_n + 1;
    if (!world_is_none(parent)) {
        const MintedWorld *p = &MINTED_AT(parent.serial - 1), *j = &MINTED_AT(p->jump - 1);

        MINTED_AT(g_minted_n).depth = p->depth + 1;
        MINTED_AT(g_minted_n).jump =
            p->depth - j->depth == j->depth - MINTED_AT(j->jump - 1).depth ? j->jump : parent.serial;
        if (MINTED_AT(g_minted_n).depth > g_ancestry.depth_max) g_ancestry.depth_max = MINTED_AT(g_minted_n).depth;
    }
    /* A row is minted for a flow and born HELD (flow_add, the fork's re-mint of the arm that keeps running), and
       world_flow_gone is the only thing that clears that without retiring the row; or it is minted again for a
       world of the session a resume read, which that session had retired at a branch or at its park, so it is
       born retired and unborn and lives once a flow is minted below it. */
    MINTED_AT(g_minted_n).held = !parked;
    MINTED_AT(g_minted_n).forked = parked;
    MINTED_AT(g_minted_n).parked = parked;
    MINTED_AT(g_minted_n).unborn = parked;
    g_minted_n++;
    /* THE PARENT IS RETIRED BY ITS FIRST CHILD. Said here rather than in world_mint_child because this is the
       one place a fork edge is recorded, and the fact is about the EDGE: a world with a child is a world some
       flow branched at, and both arms of that branch are children of it (world.h). A root has no parent. A
       parked row's parent is parked too, and an unborn child is no live one. */
    if (!world_is_none(parent) && parked) {
        DCHECK(MINTED_AT(parent.serial - 1).parked,
               "a parked world was minted below a world of this session — the parked session's edges end in its "
               "own worlds");
    } else if (!world_is_none(parent)) {
        MintedWorld *p = &MINTED_AT(parent.serial - 1);
        /* A DEAD WORLD CANNOT BE BRANCHED AT. The flow doing the branching holds `parent`, so this is the same
           statement world_flow_gone makes from the other side, asserted where the edge is built: a fork off a
           world whose death was already announced would hand every peer a child whose nearest ancestor is a
           segment they have already released. An unborn parked world is not dead: nothing has stood below it. */
        DCHECK(p->held || p->live_kids > 0 || p->unborn,
               "a world was forked from a DEAD one — the flow that branched does not hold it and no descendant "
               "of it is live, so its death has already been announced and every peer has released the segment "
               "this child's ancestry tells them to fork");
        p->forked = true;
        p->held = false;   /* retired: it names no flow, and both arms of the branch are children of it */
        p->live_kids++;
        /* An unborn world this child makes live gives its own parent a live child, up to the first that was. */
        for (MintedWorld *u = p; u->unborn;) {
            u->unborn = false;
            if (world_is_none(u->parent)) break;
            u = &MINTED_AT(u->parent.serial - 1);
            u->live_kids++;
        }
    }

    w.doc = g_doc;
    /* THE GENERATION IS STAMPED HERE and nowhere else, for the reason the document is: a name is composed at
       the one point a name is made, so a session cannot mint under another session's namespace. */
    w.session = g_session;
    w.serial = g_next_serial++;
    /* A REUSED SERIAL IS A MERGED TIMELINE. A peer keys its segment by this name, so a wrapped counter hands
       one flow another flow's writes in another document — silently, and only in the multi-document case. */
    DCHECK(g_next_serial != 0, "the world serial counter wrapped — every id it mints from here collides with a "
                               "world a peer already holds a segment for, merging two flows' timelines");
    DCHECK(w.serial == g_minted_n, "the world serial and the minted table disagree — the ancestry walk indexes "
                                   "the table by serial, so they are the same number by construction");
    return w;
}

uint32_t world_local_doc(void)
{
    DCHECK(g_doc != 0, "this document's id was asked for before world_registry_init named it — a component that "
                       "needs to know whether a navigable is remote cannot be answered before then");
    return g_doc;
}

WorldId world_mint(void) { return mint(WORLD_NONE, false, WORLD_AT_NONE); }

WorldId world_mint_parked(WorldId parent, int64_t at)
{
    DCHECK(world_is_none(parent) || (parent.doc == g_doc && parent.session == g_session && parent.serial != 0 &&
                                     parent.serial <= g_minted_n),
           "a parked world was minted below a name this session did not mint");
    return mint(parent, true, at);
}

bool world_is_parked(WorldId w)
{
    DCHECK(w.doc == g_doc && w.session == g_session && w.serial != 0 && w.serial <= g_minted_n,
           "a world this session did not mint was asked whether it is parked");
    return MINTED_AT(w.serial - 1).parked;
}

WorldId world_mint_child(WorldId parent, int64_t at)
{
    DCHECK(parent.doc == g_doc,
           "a world minted in ANOTHER document was forked here — a fork mirrors into the instance that owns the "
           "parent, so the peer holding that world is the one that must mint the child and send it back");
    DCHECK(parent.session == g_session,
           "a world minted in a PREVIOUS session of this document was forked here — that name belongs to a "
           "timeline that ended with its session, and a peer still keys a segment on it, so the child would "
           "inherit a dead flow's writes at every peer that has one");
    DCHECK(parent.serial != 0 && parent.serial <= g_minted_n, "a world was forked from a name never minted here");
    /* A peer reads a record of the parent as in the child's history iff the record's point is at or before the
       child's coordinate, which mint's climb keeps true of every ancestor above the parent. */
    DCHECKF(at >= 0, "a world was branched at reply clock %lld — a branch is at a clock", (long long)at);
    return mint(parent, false, at);
}

WorldId world_mint_resumed(WorldId parked)
{
    DCHECK(parked.doc == g_doc && parked.session == g_session && parked.serial != 0 && parked.serial <= g_minted_n &&
               MINTED_AT(parked.serial - 1).parked,
           "a restored member's world was minted below a world this session did not mint as a parked one");
    return mint(parked, false, MINTED_AT(parked.serial - 1).branch_at);
}

int64_t world_branch_at(WorldId w)
{
    DCHECK(w.doc == g_doc && w.session == g_session && w.serial != 0 && w.serial <= g_minted_n,
           "the branch coordinate of a world this session did not mint was asked for — only the minting instance "
           "holds its edges");
    return MINTED_AT(w.serial - 1).branch_at;
}

static int64_t *world_at_room(int64_t **buf, int *cap, int n)
{
    if (n == *cap) {
        int c = *cap ? *cap * 2 : 16;
        int64_t *g = realloc(*buf, (size_t)c * sizeof *g);
        CHECK(g != NULL, "world registry: OOM growing a world vector's coordinates");
        *buf = g;
        *cap = c;
    }
    return *buf;
}

static WorldId *world_buf_room(WorldId **buf, int *cap, int n)
{
    if (n == *cap) {
        int c = *cap ? *cap * 2 : 16;
        WorldId *g = realloc(*buf, (size_t)c * sizeof *g);
        CHECK(g != NULL, "world registry: OOM growing a world vector — a vector that loses an ancestor makes "
                         "the peer fork a more distant one and silently drops every write in between");
        *buf = g;
        *cap = c;
    }
    return *buf;
}

/* THE ANCESTRY OF A LOCALLY-MINTED WORLD, nearest first, borrowed into `*out` and valid until the next call;
   returns how many were written. Asserts the world was minted here — a world minted elsewhere has an ancestry
   only its own instance can answer for. INTERNAL: world_serialize is the one writer of the wire form (world.h),
   so this is its input and never a second way to produce one.
 *
 * TWO INVARIANTS ARE STATED HERE BECAUSE THIS IS WHERE THE CHAIN IS WALKED, and each of them was silently false
 * for as long as a fork left the primary arm holding the fork point's name:
 *   - THE HEAD NAMES A LIVE FLOW. A retired fork point is a world no flow holds, so serializing one means a
 *     flow's world was never re-minted at its branch and a peer is about to be handed the name of a timeline
 *     that ended at the branch.
 *   - EVERY ANCESTOR IS RETIRED. A world becomes a parent only by being forked, so this holds by construction —
 *     and it is the whole reason world_segment may FORK an ancestor's segment. A live ancestor would keep
 *     receiving writes after the peer forked it, and whether those writes reached the other arm would depend on
 *     the order the two arms happened to arrive: two timelines wearing one name, which is exactly what this
 *     registry exists to prevent. */
static int world_ancestry(WorldId w, WorldId **out, int64_t **at)
{
    WorldId child;

    DCHECK(w.doc == g_doc, "the ancestry of a world minted in another document was asked for here — only the "
                           "minting instance holds its fork edges, so the request must carry it");
    DCHECK(w.session == g_session,
           "the ancestry of a world minted in a PREVIOUS session of this document was asked for here — the "
           "fork edges below are this session's table, so the chain would be one session's edges walked under "
           "another session's name");
    DCHECK(w.serial != 0 && w.serial <= g_minted_n, "the ancestry of a world never minted here was asked for");
    DCHECK(!MINTED_AT(w.serial - 1).forked,
           "a RETIRED FORK POINT was serialized as a flow's world — a fork mints a child for BOTH arms and "
           "leaves this name naming neither, so whatever holds it stopped existing at that branch, and the peer "
           "would key a segment on a timeline that ended");
    /* AND A DEAD WORLD IS NEVER READ AGAIN, which is the invariant the release exists inside. A world whose
       flow has left the frontier had its death ANNOUNCED to every peer (world_flow_gone), so a peer has
       released the segment this name keys — and serializing it again would make that peer materialize a
       SECOND, empty segment under a name it has been told is gone, silently losing every write the first one
       held. It is a different failure from the retired one above and so a different assert: retired means the
       flow branched, this means the flow ended. */
    DCHECK(MINTED_AT(w.serial - 1).held,
           "a world NO LIVE FLOW HOLDS was serialized — the flow that held it left the frontier, so its death "
           "has been announced and every peer has released its segment; a vector naming it now makes them "
           "materialize a fresh empty one under a name that is gone");
    /* AND THIS WORLD HAS NOW CROSSED, which is the fact the filter below reads. Recorded at the one point a
       vector is produced, so a world can only be called `sent` by having been sent. */
    MINTED_AT(w.serial - 1).sent = true;
    g_anc_n = 0;
    /* NEAREST FIRST, which is the order world_segment's scan depends on: the parent, then the grandparent, so
       a peer holding both forks the parent and keeps its writes. `child` is the world below `w` on the chain,
       whose branch coordinate is the point the chain left `w` at. */
    for (child = w, w = MINTED_AT(w.serial - 1).parent; !world_is_none(w);
         child = w, w = MINTED_AT(w.serial - 1).parent) {
        DCHECK(w.doc == g_doc && w.serial <= g_minted_n, "a fork edge names a world outside this document's "
                                                         "minted table — the chain is corrupt");
        DCHECK(MINTED_AT(w.serial - 1).forked,
               "an ANCESTOR of a world is not a retired fork point — a world becomes a parent only by being "
               "forked, so this chain was built by something that is not mint()");
        /* …AND IT IS ALIVE, which is what makes it safe to name. An ancestor of a live world has a live
           descendant BY CONSTRUCTION — the one this chain is being walked for — so a dead one here means the
           collapse in world_flow_gone released a link it should not have, and the peer is about to be told to
           fork a segment it has already dropped. */
        DCHECK(MINTED_AT(w.serial - 1).live_kids > 0,
               "an ANCESTOR named in a world vector is DEAD — the world being serialized is its descendant, so "
               "it has a live descendant by construction; a dead one means a death was announced for a world "
               "still on a live flow's chain and the peer has released the segment this vector forks from");
        /* A WORLD THAT NEVER CROSSED CANNOT BE HELD BY ANY PEER, so naming it would put a field in the vector
           that every reader scans past. Dropping it loses nothing: world_segment keys its table on the HEAD of
           a vector it received, and a head is a world this instance called `sent`. */
        if (!MINTED_AT(w.serial - 1).sent) continue;
        /* A named ancestor is a branch point, so its edge has a coordinate: a resumed member's edge to its parked
           world has none, and a parked world is never sent in this session (world_mint_resumed). Coordinates
           only fall from near to far, as the mint asserts them climb. */
        DCHECKF(MINTED_AT(child.serial - 1).branch_at != WORLD_AT_NONE &&
                    (g_anc_n == 0 || MINTED_AT(child.serial - 1).branch_at <= g_anc_at[g_anc_n - 1]),
                "an ancestor named on the wire was left at coordinate %lld, after the nearer one's %lld — a sent "
                "ancestor is a branch point, and a chain's coordinates climb toward its head",
                (long long)MINTED_AT(child.serial - 1).branch_at, (long long)(g_anc_n ? g_anc_at[g_anc_n - 1] : -1));
        /* THE ROOM AND THE STORE ARE TWO STATEMENTS, because `room(&b,&c,n)[n++] = w` leaves the read of `n`
           inside the call unsequenced against the increment beside it. */
        {
            WorldId *buf = world_buf_room(&g_anc, &g_anc_cap, g_anc_n);
            int64_t *ats = world_at_room(&g_anc_at, &g_anc_at_cap, g_anc_n);
            buf[g_anc_n] = w;
            ats[g_anc_n++] = MINTED_AT(child.serial - 1).branch_at;
        }
    }
    *out = g_anc;
    *at = g_anc_at;
    return g_anc_n;
}

/* ONE FIELD OF THE WIRE FORM — "<document name>:<generation>:<serial>" — AND THE ONE PLACE IT IS WRITTEN. The
   head of a vector, each of its ancestors and the name a DEATH announces all go through here, so a world has
   exactly one spelling; the alternative is the defect world_parse's own comment names from the other side, two
   readers of one grammar being two grammars. The DOCUMENT is named rather than numbered because a `uint32_t
   doc` is this instance's handle into its own table and means a different document in a peer's. */
static int world_name_write(WorldId w, char *dst, size_t cap)
{
    int n = snprintf(dst, cap, "%s:%u:%u", world_doc_name(w.doc), w.session, w.serial);
    CHECK(n > 0 && (size_t)n < cap, "a world NAME did not fit its buffer — a truncated name is a different "
                                    "world, so the peer keys a segment on a timeline nobody is in");
    return n;
}

/* THE VECTOR ITSELF — a head and an ancestry, in the grammar world_name_write spells one field of. It is split
   out of world_serialize because a vector is produced from an ancestry this instance WALKED (a local flow's,
   below) and from one it was HANDED (a foreign segment's, kept as that segment's cross-tier name), and two
   spellings of the join would be two grammars — the defect world_parse's own comment names from the other
   side. The walk stays inside world_serialize, which is what keeps world.h's "the ancestry walk is not
   exported" true. */
static int world_vector_write(WorldId w, const WorldId *anc, const int64_t *at, int n_anc, char *dst, size_t cap)
{
    int k, n;

    DCHECK(dst != NULL && cap > 0, "a world was serialized into no buffer");
    DCHECK(n_anc == 0 || (anc != NULL && at != NULL),
           "a world vector was written with an ancestor count and no ancestors or no coordinates");
    n = world_name_write(w, dst, cap);
    for (k = 0; k < n_anc; k++) {
        int m;

        CHECK((size_t)n + 1 < cap,
              "the world vector did not fit its buffer — a truncated vector makes the peer fork a more distant "
              "ancestor and silently lose the nearer writes");
        dst[n++] = ',';
        n += world_name_write(anc[k], dst + n, cap - (size_t)n);
        DCHECKF(at[k] >= 0, "an ancestor was written with coordinate %lld — every named edge is a branch",
                (long long)at[k]);
        m = snprintf(dst + n, cap - (size_t)n, "@%lld", (long long)at[k]);
        CHECK(m > 0 && (size_t)m < cap - (size_t)n,
              "the world vector did not fit its buffer — a truncated coordinate names a different history point");
        n += m;
    }
    return n;
}

/* …AND THE SAME VECTOR INTO A BUFFER THIS FILE OWNS, sized from the NAMES rather than from a constant, for
   world_gone_push's reason: a document name nests one component per navigable depth, so any constant here is a
   cap on the frame tree. The rest of a field is two colons, two full-width uint32 decimals, the separating
   comma and the NUL, and an ancestor's `@` with a full-width int64 decimal. */
static char *world_vector_alloc(WorldId w, const WorldId *anc, const int64_t *at, int n_anc)
{
    size_t cap = strlen(world_doc_name(w.doc)) + 23;
    int i;
    char *s;

    for (i = 0; i < n_anc; i++) cap += strlen(world_doc_name(anc[i].doc)) + 24 + 20;
    s = reclaim_malloc(cap);
    CHECK(s != NULL, "world registry: OOM naming a foreign segment — a segment whose NAME is lost cannot cross "
                     "the cold tier, so the instance holding it can never park and the peer flow's state in "
                     "this document is stranded here for the rest of the process");
    world_vector_write(w, anc, at, n_anc, s, cap);
    return s;
}

/* See world.h. */
int world_serialize(WorldId w, char *dst, size_t cap)
{
    WorldId *anc;
    int64_t *at;
    int n_anc = world_ancestry(w, &anc, &at);

    return world_vector_write(w, anc, at, n_anc, dst, cap);
}

/* See world.h. THE ANCESTRY WALK IS NOT REACHED AND THAT IS THE ENTIRE ENTRY: `world_ancestry` is where a
   world is marked `sent`, so naming a head through it would tell this registry that a world had crossed to a
   peer because somebody printed it. The sizing is `world_vector_alloc`'s own arithmetic with the ancestry
   term dropped — the document NAME, two colons, two full-width uint32 decimals and the NUL — and
   `world_name_write`'s CHECK is what proves it, so the constant is two-sided against the writer rather than
   asserted about. */
char *world_name(WorldId w)
{
    size_t cap = strlen(world_doc_name(w.doc)) + 23;
    char  *s   = reclaim_malloc(cap);

    CHECK(s != NULL, "world registry: OOM naming a world — the name is how a reader says WHICH timeline an "
                     "artifact is of, and an artifact that cannot say so is one nothing downstream can "
                     "attribute");
    world_name_write(w, s, cap);
    return s;
}

/* THE INVERSE, AND IT LIVES HERE BECAUSE A FORMAT WITH TWO READERS HAS TWO FORMATS. Every host that received a
   world vector used to take it apart by hand — strchr for the comma, strrchr for the colon, strtoul for the
   serial — which is the serializer's grammar restated somewhere it cannot be checked against the writer. The
   document NAME is what crosses (a handle means nothing to a peer), so interning is part of reading it, and the
   nearest-first ORDER is load-bearing: the reader forks the first ancestor it holds, so an order this function
   got wrong would silently fork a more distant one and lose the nearer writes. Destructive on a copy of its own
   making, so the caller's record is untouched. */
/* THE WALK ITSELF, OVER A BUFFER THE CALLER NAMES — the one reader of the grammar, so that a SECOND vector can
   be held open beside the first without the two moving each other. world_parse publishes into the registry's
   own buffer and that buffer is borrowed until the next call (world.h), which is exactly right for its callers
   and exactly wrong for a question ABOUT TWO VECTORS: the relation below has to hold both ancestries at once,
   and a second call to the published entry point would have handed it one ancestry twice. Splitting the walk
   out is what keeps that from becoming a second parser — the failure world_parse's own comment names. */
/* `at` is the parse's coordinate buffer: `*at->buf` grows with the ancestry and `*at->out` publishes it. */
typedef struct { int64_t **buf; int *cap; const int64_t **out; } WorldAtBuf;
static int world_parse_into(const char *s, WorldId *out, WorldId **buf_p, int *cap_p, const WorldId **ancestry,
                            WorldAtBuf at)
{
    char *dup, *q;
    int n_anc = 0;

    DCHECK(s != NULL && *s, "a world vector was parsed from nothing — the answer would be true in no timeline");
    DCHECK(out != NULL && ancestry != NULL, "a world vector was parsed into no world");
    *out = WORLD_NONE;
    dup = reclaim_strdup(s);
    CHECK(dup != NULL, "world: OOM parsing a world vector");
    q = dup;
    while (q && *q) {
        char *comma = strchr(q, ','), *colon, *gen, *mark = NULL;
        if (comma) *comma = 0;
        /* An ancestor field ends in `@<coordinate>`; the head does not (world_vec_well_formed accepted it). */
        if (!world_is_none(*out)) {
            mark = strrchr(q, '@');
            DCHECK(mark != NULL, "an accepted world vector's ancestor field carried no coordinate");
            if (mark) *mark = 0;
        }
        /* THE LAST TWO colons: a document name is minted as "<parent>.<k>" and a host may name the root
           anything, so only the serial's and the generation's separators are known to be final. */
        colon = strrchr(q, ':');
        /* EVERY FIELD THE WRITER WROTE IS A WORLD, so a field with no serial is not one to skip — skipping it
           drops an ancestor, which is the same silent loss a truncated vector causes: the reader forks
           the next ancestor it holds and every write in between goes with it. world_serialize emits
           "<doc>:<session>:<serial>" for the head and for each ancestor, so there is no field this can
           legitimately be. */
        DCHECK(colon != NULL, "a world vector field carried no serial — world_serialize writes "
                              "<doc>:<session>:<serial> for every field, so this vector was not written by it, "
                              "and reading past the field would silently drop the ancestor it names");
        {
            WorldId id;
            *colon = 0;
            /* THE GENERATION IS READ WHERE THE SERIAL IS, because it is part of the name rather than a header
               (world.h). A field short of one is a vector from a writer that does not have generations — and
               its names would land on THIS session's, which is the exact collision they exist to prevent. */
            gen = strrchr(q, ':');
            DCHECK(gen != NULL, "a world vector field carried no GENERATION — a name without one belongs to "
                                "every session of the document that minted it at once, so this instance would "
                                "key a segment for a parked session's flow on a live one's name");
            id.session = gen ? (uint32_t)strtoul(gen + 1, NULL, 10) : 0;
            if (gen) *gen = 0;
            id.doc = world_doc_intern(q);
            id.serial = (uint32_t)strtoul(colon + 1, NULL, 10);
            if (world_is_none(*out)) {
                *out = id;
            } else {
                WorldId *buf = world_buf_room(buf_p, cap_p, n_anc);
                int64_t *ats = world_at_room(at.buf, at.cap, n_anc);
                buf[n_anc] = id;
                ats[n_anc++] = mark ? strtoll(mark + 1, NULL, 10) : WORLD_AT_NONE;
            }
        }
        q = comma ? comma + 1 : NULL;
    }
    free(dup);
    /* PUBLISHED AFTER THE WALK, because the buffer MOVES: every push may realloc, so a pointer handed out
       before the last field names freed memory. */
    *ancestry = *buf_p;
    *at.out = *at.buf;
    /* A VECTOR THAT NAMES NO WORLD IS TRUE IN NO TIMELINE — asserted where the name arrives rather than where
       the answer is used, because by then it is indistinguishable from whatever was last installed. */
    DCHECK(!world_is_none(*out), "a world vector named no world — its segment would come from whatever this "
                                 "instance last installed, which is a different timeline wearing one name");
    {
        int k;
        for (k = 0; k < n_anc; k++)
            DCHECK((*ancestry)[k].doc == out->doc && (*ancestry)[k].session == out->session,
                   "a world vector's ancestry names a world from another document or another SESSION than its "
                   "own — world_ancestry walks only the edges the minting instance holds, and those are one "
                   "session's, so a mixed chain means the vector was mis-parsed and this instance would fork "
                   "the wrong segment");
    }
    return n_anc;
}

/* See world.h. The registry's own buffer, borrowed by every caller until the next call. */
int world_parse(const char *s, WorldId *out, const WorldId **ancestry, const int64_t **at)
{
    const int64_t *ignored;

    return world_parse_into(s, out, &g_parsed, &g_parsed_cap, ancestry,
                            (WorldAtBuf){ &g_parsed_at, &g_parsed_at_cap, at ? at : &ignored });
}

/* Whether `q[0..n)` is a nonempty decimal of at most `max_digits` digits whose value is at most `max`. */
static bool vec_decimal(const char *q, size_t n, size_t max_digits, unsigned long long max)
{
    unsigned long long v = 0;

    if (n == 0 || n > max_digits) return false;
    for (size_t i = 0; i < n; i++) {
        if (q[i] < '0' || q[i] > '9') return false;
        v = v * 10 + (unsigned long long)(q[i] - '0');
    }
    return v <= max;
}

/* See world.h. The nearest ancestor's coordinate is the largest, since they fall from near to far. */
bool world_vec_point_ok(const char *s, int64_t at)
{
    const char *first, *stop, *mark = NULL;

    if (!world_vec_well_formed(s) || at < 0) return false;
    first = strchr(s, ',');
    if (first == NULL) return true;
    first++;
    stop = strchr(first, ',');
    if (stop == NULL) stop = first + strlen(first);
    for (const char *c = first; c < stop; c++) if (*c == '@') mark = c;
    return mark != NULL && strtoll(mark + 1, NULL, 10) <= at;
}

/* See world.h. */
char *world_point_write(const char *vec, int64_t at)
{
    size_t cap = strlen(vec) + 22;
    char *s = reclaim_malloc(cap);
    int n;

    DCHECKF(at >= 0 && world_vec_point_ok(vec, at),
            "a history point was written at %lld for <%s>, which it cannot name", (long long)at, vec);
    CHECK(s != NULL, "world registry: OOM naming a history point");
    n = snprintf(s, cap, "%lld@%s", (long long)at, vec);
    CHECK(n > 0 && (size_t)n < cap, "a history point did not fit its buffer");
    return s;
}

/* See world.h. The point is the digits before the first `@`, so a document name holding one is read as the
   vector's. */
bool world_point_parse(const char *s, int64_t *at, const char **vec)
{
    const char *mark;

    if (s == NULL) return false;
    for (mark = s; *mark >= '0' && *mark <= '9'; mark++)
        ;
    if (*mark != '@' || !vec_decimal(s, (size_t)(mark - s), 19, INT64_MAX)) return false;
    *at = strtoll(s, NULL, 10);
    *vec = mark + 1;
    return world_vec_point_ok(*vec, *at);
}

/* See world.h. A field is `<doc>:<session>:<serial>`, read from its last two colons as world_parse_into reads it;
   an ancestor's adds `@<coordinate>`, read from its last `@`. */
bool world_vec_well_formed(const char *s)
{
    const char *q = s, *head_scope = NULL;
    size_t head_scope_n = 0;
    long long prev_at = -1;
    bool head = true;

    if (s == NULL || *s == 0) return false;
    for (;;) {
        const char *end = strchr(q, ',');
        size_t n = end ? (size_t)(end - q) : strlen(q), name_n = n;
        const char *colon = NULL, *gen = NULL;

        if (!head) {
            const char *mark = NULL;
            unsigned long long at = 0;

            for (size_t i = 0; i < n; i++) if (q[i] == '@') mark = q + i;
            if (mark == NULL || !vec_decimal(mark + 1, n - (size_t)(mark + 1 - q), 19, INT64_MAX)) return false;
            for (const char *d = mark + 1; d < q + n; d++) at = at * 10 + (unsigned long long)(*d - '0');
            /* Nearest first, so the coordinates fall toward the root. */
            if (prev_at >= 0 && (long long)at > prev_at) return false;
            prev_at = (long long)at;
            name_n = (size_t)(mark - q);
        }
        for (size_t i = 0; i < name_n; i++) if (q[i] == ':') { gen = colon; colon = q + i; }
        if (colon == NULL || gen == NULL || gen == q) return false;
        if (!vec_decimal(gen + 1, (size_t)(colon - gen - 1), 10, UINT32_MAX)) return false;
        if (!vec_decimal(colon + 1, name_n - (size_t)(colon + 1 - q), 10, UINT32_MAX)) return false;
        if (strtoul(colon + 1, NULL, 10) == 0) return false;
        /* One document and one session for every field: a chain is one minting instance's edges. */
        if (head) {
            head_scope = q;
            head_scope_n = (size_t)(colon - q);
        } else if ((size_t)(colon - q) != head_scope_n || memcmp(q, head_scope, head_scope_n) != 0) {
            return false;
        }
        head = false;
        if (end == NULL) return true;
        q = end + 1;
    }
}

/* Where `needle` stands in `anc`, or -1. The ancestry is a chain of names and this is the only test taken over it,
   written once so the two directions below cannot spell it differently. */
static int world_anc_index(const WorldId *anc, int n, WorldId needle)
{
    int k;

    for (k = 0; k < n; k++) if (world_eq(anc[k], needle)) return k;
    return -1;
}

/* The serial of the ancestor-or-self of the world at serial `v` that stands at depth `d`, which is at most v's
   depth. Each step takes v's jump when it does not pass `d` and v's parent otherwise; mint's rule bounds the
   steps by 3 ceil(log2(depth + 1)), asserted here. */
static uint32_t world_level_ancestor(uint32_t v, uint32_t d)
{
    const uint32_t d0 = MINTED_AT(v - 1).depth;
    uint32_t steps = 0;

    DCHECK(d <= d0, "a level ancestor was asked for below the world it climbs from");
    while (MINTED_AT(v - 1).depth > d) {
        const MintedWorld *m = &MINTED_AT(v - 1);

        DCHECK(m->jump != 0 && m->jump < v && m->parent.doc == g_doc && m->parent.serial != 0 &&
               m->parent.serial < v,
               "a fork edge or jump pointer names a world not minted before its child — the chain is corrupt");
        v = MINTED_AT(m->jump - 1).depth >= d ? m->jump : m->parent.serial;
        steps++;
    }
#if APICLIENT_DEV
    {
        uint32_t lg = 0;

        while ((1ull << lg) < (uint64_t)d0 + 1) lg++;
        DCHECKF(steps <= 3 * lg, "a level-ancestor climb from depth %u to %u took %u steps, over 3 "
                "ceil(log2(%u + 1)) = %u: mint placed a jump pointer off the skew-binary rule",
                d0, d, steps, d0, 3 * lg);
    }
#endif
    g_ancestry.steps += steps;
    if (steps > g_ancestry.steps_max) g_ancestry.steps_max = steps;
    return v;
}

bool world_descends_from(WorldId w, WorldId a)
{
    if (world_eq(w, a)) return true;
    if (w.doc != g_doc || w.session != g_session || a.doc != g_doc || a.session != g_session) return false;
    DCHECK(w.serial != 0 && w.serial <= g_minted_n && a.serial != 0 && a.serial <= g_minted_n,
           "a world never minted here was asked about its ancestry — the climb indexes the minted table by serial");
    g_ancestry.asks++;
    return MINTED_AT(a.serial - 1).depth <= MINTED_AT(w.serial - 1).depth &&
           world_level_ancestor(w.serial, MINTED_AT(a.serial - 1).depth) == a.serial;
}

/* See world.h. Coordinates climb along a chain (mint), so the rows entered after `p` are a prefix of the climb from
   `w`, and a jump is taken exactly when the row it lands on is still entered after `p`: the level-ancestor climb to
   one below the answer, then a parent step, bounded as world_level_ancestor's is. It writes nothing, so a DCHECK may
   ask it. */
WorldId world_at(WorldId w, int64_t p)
{
    const uint32_t d0 = (w.doc == g_doc && w.session == g_session && w.serial != 0 && w.serial <= g_minted_n)
                            ? MINTED_AT(w.serial - 1).depth : 0;
    uint32_t v = w.serial, steps = 0;

    DCHECK(w.doc == g_doc && w.session == g_session && w.serial != 0 && w.serial <= g_minted_n,
           "the world a flow held at a reply clock was asked of a world this session did not mint");
    DCHECKF(p >= 0, "the world a flow held was asked at reply clock %lld — a clock is never negative", (long long)p);
    while (MINTED_AT(v - 1).branch_at > p) {
        const MintedWorld *m = &MINTED_AT(v - 1);

        DCHECK(!world_is_none(m->parent) && m->jump != 0 && m->jump < v,
               "a row entered after a reply clock has no parent — a root is entered before every clock");
        v = MINTED_AT(m->jump - 1).branch_at > p ? m->jump : m->parent.serial;
        steps++;
    }
#if APICLIENT_DEV
    {
        uint32_t lg = 0;

        while ((1ull << lg) < (uint64_t)d0 + 1) lg++;
        DCHECKF(steps <= 3 * lg + 1, "the world held at reply clock %lld was found in %u steps from depth %u, over "
                "3 ceil(log2(%u + 1)) + 1 = %u: a jump pointer is off the skew-binary rule or the coordinates do not "
                "climb", (long long)p, steps, d0, d0, 3 * lg + 1);
    }
#endif
    (void)d0;
    return (WorldId){ g_doc, v, g_session };
}

WorldAncestryCensus world_ancestry_census(void) { return g_ancestry; }

uint32_t world_chain_to(WorldId w, bool (*held)(uint32_t serial), const uint32_t **serials)
{
    static uint32_t *buf;
    static uint32_t cap;
    uint32_t n = 0, v;

    DCHECK(w.doc == g_doc && w.session == g_session && w.serial != 0 && w.serial <= g_minted_n,
           "the chain of a world this instance did not mint in this session was asked for — its edges are another "
           "table's");
    for (v = w.serial; v != 0; v = MINTED_AT(v - 1).parent.serial) {
        if (n == cap) {
            uint32_t c = cap ? cap * 2 : 64;
            uint32_t *g = realloc(buf, (size_t)c * sizeof *g);

            CHECK(g != NULL, "world registry: OOM growing a world chain");
            buf = g;
            cap = c;
        }
        buf[n++] = v;
        if (held != NULL && held(v)) break;
    }
    DCHECK(n == MINTED_AT(w.serial - 1).depth - (v != 0 ? MINTED_AT(v - 1).depth : 0) + 1,
           "a world's chain is not as long as the depths of its ends apart — the depth recorded at mint and the fork "
           "edges disagree");
    *serials = buf;
    return n;
}

uint32_t world_chain(WorldId w, const uint32_t **serials) { return world_chain_to(w, NULL, serials); }

WorldRel world_vec_relate(const char *a, int64_t a_at, const char *b, int64_t b_at)
{
    const WorldId *anc_a, *anc_b;
    const int64_t *at_a, *at_b;
    WorldId wa, wb;
    int na, nb, k;

    DCHECK(a != NULL && *a && b != NULL && *b,
           "two sending timelines were compared and one of them named no world — the answer would decide "
           "which messages a receiving timeline may hold out of a vector nobody wrote");
    na = world_parse_into(a, &wa, &g_rel_a, &g_rel_a_cap, &anc_a,
                          (WorldAtBuf){ &g_rel_a_at, &g_rel_a_at_cap, &at_a });
    nb = world_parse_into(b, &wb, &g_rel_b, &g_rel_b_cap, &anc_b,
                          (WorldAtBuf){ &g_rel_b_at, &g_rel_b_at_cap, &at_b });
    DCHECKF(a_at >= 0 && b_at >= 0, "two history points were compared at %lld and %lld — a point is a reply clock "
            "the edge accepted, never WORLD_AT_NONE", (long long)a_at, (long long)b_at);
    /* TWO FORESTS, ASKED FIRST, because everything below it is a statement about ONE. `mint` stamps `g_doc`
       and `g_session` on every world an instance makes, so a pair that disagrees about either was never one
       tree and neither of them is the other's arm. */
    if (wa.doc != wb.doc || wa.session != wb.session) return WORLD_REL_INDEPENDENT;
    if (world_eq(wa, wb)) return WORLD_REL_SAME;
    /* An ancestor's record is in the descendant's history iff its point is at or before the coordinate at which the
       descendant's chain left it; one emitted after is the other child's, which is a different arm of that world. */
    if ((k = world_anc_index(anc_b, nb, wa)) >= 0) return a_at <= at_b[k] ? WORLD_REL_ANCESTOR : WORLD_REL_CONTRADICT;
    if ((k = world_anc_index(anc_a, na, wb)) >= 0) return b_at <= at_a[k] ? WORLD_REL_DESCENDANT : WORLD_REL_CONTRADICT;
    /* NEITHER IS ABOVE THE OTHER IN ONE FOREST, WHICH IS THE WHOLE OF WHAT "CONTRADICT" MEANS HERE. A fork
       retires the point it branched at and mints a child for BOTH arms, so a live world's chain names every
       branch it came through; two live worlds that name each other nowhere came through different arms of
       one of them. */
    return WORLD_REL_CONTRADICT;
}

/* See world.h. THE WALK IS THIS TABLE'S AND NEITHER SIDE'S TRANSMITTED CHAIN IS READ — `world_ancestry` is
   not reached, which is what keeps this free of the `sent` mark that entry exists to record, and it is also
   what makes the two directions below exact where a filtered chain would answer CONTRADICT for an ancestor
   that never crossed. */
WorldRel world_vec_relate_held(const char *vec, int64_t at, WorldId w)
{
    const WorldId *anc;
    WorldId a;

    DCHECK(vec != NULL && *vec,
           "a live timeline was compared against a peer's addressee with no vector — the answer decides "
           "whether this flow is offered a cross-instance operation at all, and a name nobody wrote would "
           "refuse it or admit it by whatever the parse last left behind");
    DCHECK(w.doc == g_doc,
           "a world minted in ANOTHER document was compared as a LIVE one here — only the minting instance "
           "holds the fork edges this walk reads, so the chain would be one document's edges walked under "
           "another's name");
    DCHECK(w.session == g_session,
           "a world minted in a PREVIOUS session of this document was compared as a live one — the edges "
           "below are this session's table and the name belongs to a timeline that ended with its session");
    DCHECK(w.serial != 0 && w.serial <= g_minted_n,
           "a world never minted here was compared as a live one — the ancestry walk indexes the minted "
           "table by serial");
    DCHECK(MINTED_AT(w.serial - 1).held,
           "a world NO LIVE FLOW HOLDS was compared as a live one — this entry exists to decide which of "
           "this instance's LIVE timelines a peer addressed, so a retired fork point or a departed flow's "
           "name here is a caller asking about a timeline that is not on the frontier");
    /* TWO FORESTS, ASKED FIRST AND BEFORE ANY TABLE IS TOUCHED, exactly as world_vec_relate asks it: `mint`
       stamps `g_doc` and `g_session` on every world an instance makes, so a head that disagrees about either
       was never one tree with this one — a different agent's timeline, or a generation of this document that
       a park ended. Neither is a contradiction and neither may refuse anything. */
    {
        const int64_t *at;

        world_parse_into(vec, &a, &g_rel_a, &g_rel_a_cap, &anc, (WorldAtBuf){ &g_rel_a_at, &g_rel_a_at_cap, &at });
        (void)anc; (void)at;
    }
    if (a.doc != w.doc || a.session != w.session) return WORLD_REL_INDEPENDENT;
    /* AND A HEAD THAT CLAIMS THIS DOCUMENT AND THIS GENERATION IS INDEXED, so it is bounded HERE and with a
       CHECK. The text came off a record another instance wrote, and the release build has no DCHECK to catch
       it — it would read `g_minted` past its end and answer this question out of whatever is there. */
    CHECK(a.serial != 0 && a.serial <= g_minted_n,
          "a cross-instance record addressed a timeline of THIS document and THIS generation whose serial "
          "this instance has never minted — a world is named by the instance that minted it, so a name in "
          "our own namespace that our own table does not hold was composed somewhere else");
    if (world_eq(a, w)) return WORLD_REL_SAME;
    /* IS THE ADDRESSEE ABOVE THIS FLOW — the COMMON case and the whole reason the criterion is not identity.
       A fork retires the point it branched at and mints a child for both arms, so the world a peer answered
       from stops naming any flow the first time that timeline branches; its descendants are that answering
       timeline CONTINUED and are exactly the flows the addressee still speaks for, up to the coordinate at which
       this flow's chain left it: the edge of `w`'s ancestor one level below `a`. A point after that edge names
       the addressee's other child. An edge with no coordinate (a resumed member's) is no branch. */
    if (world_descends_from(w, a)) {
        const int64_t left = MINTED_AT(world_level_ancestor(w.serial, MINTED_AT(a.serial - 1).depth + 1) - 1).branch_at;

        return left == WORLD_AT_NONE || at <= left ? WORLD_REL_ANCESTOR : WORLD_REL_CONTRADICT;
    }
    /* AND THE OTHER DIRECTION, ANSWERED RATHER THAN ASSUMED AWAY. A live world is a LEAF — an ancestor is a
       retired fork point by construction — so this is expected to answer false, and it is asked anyway
       because "expected to find nothing" is a claim about the caller's operand and not about this table: a
       relation that quietly reported CONTRADICT where the table says DESCENDANT would refuse a flow on a
       reading nothing had made. */
    if (world_descends_from(a, w)) return WORLD_REL_DESCENDANT;
    return WORLD_REL_CONTRADICT;
}

char *world_vec_fork_point(const char *vec)
{
    const WorldId *anc;
    WorldId w;
    char *dst;
    size_t cap;
    int n;

    DCHECK(vec != NULL && *vec, "the fork point of a world vector was asked for with no vector");
    {
        const int64_t *at;

        n = world_parse_into(vec, &w, &g_rel_a, &g_rel_a_cap, &anc, (WorldAtBuf){ &g_rel_a_at, &g_rel_a_at_cap, &at });
        (void)at;
    }
    if (n == 0) return NULL;
    /* SIZED FROM THE VECTOR, which is always enough and needs no arithmetic about name components: the field
       this writes is one of the fields that vector is made of. */
    cap = strlen(vec) + 1;
    dst = reclaim_malloc(cap);
    CHECK(dst != NULL, "world registry: OOM naming the branch a sending timeline came through — without it a "
                       "receiver cannot tell whether it has already taken a side at that branch");
    /* NEAREST FIRST IS THE ANCESTRY'S ORDER (world_ancestry), so the first field IS the branch this world came
       through most recently — the one a receiver that has committed to nothing yet forks at. Written as a
       vector with no ancestry of its own: the relation above reads a head and an ancestry, and what this is
       asked about it ("is this fork point an ancestor of that commitment?") needs only the head. */
    world_name_write(anc[0], dst, cap);
    return dst;
}

/* DOES THIS HANDLE NAME A DOCUMENT — the range every `WorldId.doc` is inside by construction, asked as a
   PREDICATE so an arrival can state it about a whole ancestry without going through an accessor that aborts.
   Side-effect-free, which is what lets a DCHECK take it. */
static bool doc_named(uint32_t doc) { return doc != 0 && doc <= g_docs_n; }

static ForeignSegment *find_segment(WorldId w)
{
    int i;
    for (i = 0; i < g_segs_n; i++)
        if (world_eq(g_segs[i].id, w))
            return &g_segs[i];
    return NULL;
}

bool world_has_segment(WorldId w) { return find_segment(w) != NULL; }

static int g_seg_made, g_seg_forked;
void world_segment_stats(int *materialized, int *forked)
{
    if (materialized) *materialized = g_seg_made;
    if (forked) *forked = g_seg_forked;
}
static void world_segment_counts_reset(void) { g_seg_made = g_seg_forked = 0; }

int world_segments_held(void)
{
    /* HELD IS BOUNDED BY MATERIALIZED, which is the one relation the two numbers have and the only thing that
       can be checked about a table against its own history. Every entry is put here by world_segment, which
       counts as it does so, and world_release only ever removes one — so a table that has outgrown the count of
       times anything was put in it was written by something that is not this file. */
    DCHECK(g_segs_n <= g_seg_made,
           "this instance holds more foreign world segments than it has ever materialized — the table is grown "
           "in exactly one place and counted there, so a live count above the history means a segment was "
           "installed by something other than world_segment and nothing owns it");
    return g_segs_n;
}

#if APICLIENT_DEV
void world_segments_mark_resident(void) {
    for (int i = 0; i < g_segs_n; i++)
        if (g_segs[i].delta) cow_chain_mark_resident(g_segs[i].delta);
}
#endif

CowDelta *world_segment(JSContext *ctx, WorldId w, const WorldId *ancestry, const int64_t *at, int n_anc)
{
    ForeignSegment *s = find_segment(w);
    CowDelta *d;
    int i;

    DCHECK(g_doc != 0, "a foreign world's segment was asked for before world_registry_init named this document");
    /* A LOCAL FLOW USES ITS OWN DELTA, not this table. Routing one through here would give it two segments in
       one instance, and the one the scheduler swaps would not be the one a cross-document write captured into. */
    DCHECK(w.doc != g_doc, "a world minted in THIS document was looked up as a foreign one — a local flow's "
                           "delta is the flow's own, and a second segment for it is a second timeline");
    DCHECK(!world_is_none(w), "the NONE world was asked for a segment");
    /* EVERY HANDLE IN THIS ARRIVAL NAMES A DOCUMENT, ASSERTED WHERE THE ARRIVAL IS AND NOT WHERE THE NAME IS
     * READ. A `WorldId.doc` is this instance's INDEX into its own name table (world.h), so the only way to
     * obtain one is to intern a NAME — which is exactly what world_parse does with the wire form every real
     * arrival carries. A fabricated number is in range or it is not, and out of range it reads past the table.
     * IT WAS UNCHECKED FOR AS LONG AS NOTHING ASKED THE HANDLE WHAT IT NAMED, and that is the whole reason it
     * belongs here now: this table used to store the WorldId and never resolve it, so a handle naming no
     * document sat in the segment table indefinitely and surfaced — if ever — three frames away inside
     * world_doc_name, under a message about SERIALIZING. The park made the question real (a segment keeps the
     * vector it was materialized from, and writing one resolves every handle in it), and the first thing it
     * found was a fixture inventing `doc = 7` against a one-document table. Asked before the early return
     * below, because an arrival naming nothing is wrong whether or not its segment already exists, and asked
     * of the ANCESTRY too, which nothing has ever checked: a bad ancestor handle silently fails to match any
     * segment and the world materializes from the baseline, losing every write the real ancestor held. */
    DCHECK(doc_named(w.doc),
           "a foreign world's segment was asked for under a document handle that names no document — a handle "
           "is this instance's index into its own name table, so the only way to have one is to have interned "
           "a NAME (world_parse does it for every arrival); a number chosen by a caller reads past the table");
    for (i = 0; i < n_anc; i++)
        DCHECK(doc_named(ancestry[i].doc),
               "a world vector's ANCESTOR names no document in this instance's table — the scan below would "
               "simply fail to match it and materialize this world from the baseline, silently dropping every "
               "write the ancestor's segment holds");
    if (s) return s->delta;

    /* MATERIALIZE. The nearest ancestor present wins; the scan relies on world_ancestry's nearest-first order,
       which is why that order is asserted where it is produced rather than assumed here. */
    d = NULL;
    for (i = 0; i < n_anc; i++) {
        ForeignSegment *a = find_segment(ancestry[i]);
        if (a) {
            /* O(1): the parent's head freezes into a shared immutable base segment both now reference. Whether
               that ancestor is the delta the heap is showing depends on the host — a routed delivery arrives
               with the RECEIVING document's own timeline applied, while the WPT host's read loop leaves the
               previously-read world's segment installed and the ancestor may be exactly it — so the fork asks
               rather than being told. Told, one of those two callers would be wrong every time, silently. */
            d = cow_delta_fork(ctx, a->delta);
            g_seg_forked++;
            break;
        }
    }
    /* NONE OF THE ANCESTRY IS HERE, so this world has never written in this document and starts from its
       baseline. That is the truth, not a fallback: an empty delta over the baseline IS what "wrote nothing
       here" means, and inventing anything else would fabricate state the flow never produced. */
    if (!d) d = cow_delta_new();
    CHECK(d != NULL, "world registry: OOM materializing a segment — a dropped segment silently reverts another "
                     "document's writes for this flow");

    if (g_segs_n == g_segs_cap) {
        int cap = g_segs_cap ? g_segs_cap * 2 : 16;
        ForeignSegment *g = realloc(g_segs, (size_t)cap * sizeof *g);
        /* WHAT THIS TABLE IS SIZED BY, NAMED WHERE THE ALLOCATION IS. One entry per foreign world that has a
           LIVE flow behind it — a sender announces each of its worlds as it dies and the announcement is what
           removes the entry (world.h) — so the length here is the peers' live cross-instance frontier, per
           SESSION of the sender, and not the history of everything that ever arrived. A reader standing at
           this allocation needs that, because "OOM" alone sends them looking at the page. */
        CHECK(g != NULL, "world registry: OOM growing the segment table — one entry per foreign world with a "
                         "live flow behind it, per SESSION of the sender; a dropped entry silently reverts "
                         "another document's writes for that flow");
        g_segs = g;
        g_segs_cap = cap;
    }
    g_segs[g_segs_n].id = w;
    g_segs[g_segs_n].delta = d;
    /* A delivery switches the segment in, so its chain is pinned while the table holds it (cow_delta_pin). */
    cow_delta_pin(d, 1);
    /* ITS CROSS-TIER NAME, TAKEN HERE BECAUSE HERE IS WHERE IT IS TRUE. The vector this segment was
       materialized from is the operation that produced it, and world_segment is a pure function of it — so
       keeping it is keeping the recipe (world.h). Re-deriving it at the park is not available: the ancestry
       belongs to the MINTING instance's fork edges and this one holds none of them. */
    g_segs[g_segs_n].vector = world_vector_alloc(w, ancestry, at, n_anc);
    g_segs_n++;
    g_seg_made++;
    return d;
}

/* See world.h. */
int world_segments_park(const char *const **vectors)
{
    int i;

    DCHECK(vectors != NULL, "the foreign segments this instance carries across the tier were asked for into "
                            "nothing");
    if (g_segs_n > g_carried_cap) {
        const char **g = realloc(g_carried, (size_t)g_segs_n * sizeof *g);
        CHECK(g != NULL, "world registry: OOM naming the foreign segments a park has to carry — a name dropped "
                         "here is a peer flow's state in this document dropped at the boundary that was to "
                         "save it");
        g_carried = g;
        g_carried_cap = g_segs_n;
    }
    for (i = 0; i < g_segs_n; i++) {
        /* THE ONE THING THE VECTOR CANNOT SAY, ASSERTED WHERE THE VECTOR IS HANDED OVER. A segment's writes are
           produced by page code this instance ran UNDER a foreign world, which is the JOIN engine.c names at
           all four arrival sites and which does not exist yet — so today a segment IS its vector and the
           replay rebuilds it exactly. The day the join lands, those writes came from the peer's RECORDS and
           the recipe is the ordered log of them; this line is where that has to be built rather than where a
           park quietly writes a name and loses the state under it. */
        DCHECK(cow_delta_empty(g_segs[i].delta),
               "a foreign world's segment holds WRITES, and a park would carry only its NAME — the vector "
               "rebuilds an EMPTY segment in the resumed session, so everything this instance did under that "
               "peer's world is dropped at the tier that exists to save it. The writes came from the peer's "
               "records (the JOIN engine_route names is what puts them here), so the recipe is the ordered LOG "
               "of the records performed under this world, re-performed at resume — build that, and carry it "
               "beside the vector");
        DCHECK(g_segs[i].vector != NULL && *g_segs[i].vector,
               "a foreign segment has no cross-tier name — it is taken at materialization, which is the only "
               "moment the ancestry that built it is in this instance's hands");
        g_carried[i] = g_segs[i].vector;
    }
    *vectors = (const char *const *)g_carried;
    return g_segs_n;
}

static void world_gone_push(WorldId w)
{
    /* SIZED FROM THE NAME, never from a fixed buffer: a document name is "<root>.<k>" nested one component per
       navigable depth over whatever the host called the root, so any constant here is a cap on the frame tree.
       The rest of a field is two colons, two full-width uint32 decimals and the NUL — 2 + 20 + 1 = 23 — and
       world_name_write's own CHECK is what makes that arithmetic checkable rather than eyeballed. */
    const char *dn = world_doc_name(w.doc);
    size_t cap = strlen(dn) + 23;
    char *s = reclaim_malloc(cap);

    CHECK(s != NULL, "world registry: OOM naming a world that has died — a death no peer is told about is a "
                     "segment that instance holds for the rest of its process, for a flow that is gone");
    world_name_write(w, s, cap);
    if (g_gone_n == g_gone_cap) {
        int c = g_gone_cap ? g_gone_cap * 2 : 16;
        char **g = realloc(g_gone, (size_t)c * sizeof *g);
        CHECK(g != NULL, "world registry: OOM collecting the worlds that have died");
        g_gone = g;
        g_gone_cap = c;
    }
    g_gone[g_gone_n++] = s;
    /* AND IT IS NO LONGER SENT, which is what `sent` means: a peer MAY hold a segment keyed by this name. Once
       the death is on its way, none does. It is what makes the two entry points below unable to announce one
       world twice — a park announces every live sent world, and the teardown that follows it then finds
       nothing left to say. */
    MINTED_AT(w.serial - 1).sent = false;
}

static void world_gone_reset(void)
{
    int i;
    for (i = 0; i < g_gone_n; i++) free(g_gone[i]);
    g_gone_n = 0;
}

/* See world.h. */
int world_flow_gone(WorldId w, const char *const **names)
{
    DCHECK(names != NULL, "the worlds a departing flow killed were asked for into nothing");
    DCHECK(w.doc == g_doc, "a flow of ANOTHER document left this frontier — a world is minted by the instance "
                           "that created the flow, so a flow here holds a world named by this document");
    DCHECK(w.session == g_session,
           "a flow holding a world of a PREVIOUS session left this frontier — the fork edges below are this "
           "session's table, so the collapse would walk one session's chain under another session's name");
    DCHECK(w.serial != 0 && w.serial <= g_minted_n, "a flow held a world never minted here");
    world_gone_reset();

    DCHECK(MINTED_AT(w.serial - 1).held,
           "the world of a departing flow is not HELD — either the flow's world was retired under it (a fork "
           "retires the fork point and re-mints BOTH arms, so a live flow never holds a retired name) or this "
           "flow has already been released once and the collapse below would free a second link off its "
           "ancestors' counts");
    MINTED_AT(w.serial - 1).held = false;

    /* THE COLLAPSE. A world dies when no flow holds it and no child of it is live; its death releases exactly
       one link from its parent, which may then die too. It runs up the chain and stops at the first ancestor
       that is still alive — which is the ordinary case, since the other arm of the branch is usually still
       running — so this is O(the dead prefix) and not a walk of the table. */
    for (;;) {
        MintedWorld *m = &MINTED_AT(w.serial - 1);
        WorldId parent;

        if (m->held || m->live_kids > 0) break;
        if (m->sent) world_gone_push(w);
        parent = m->parent;
        if (world_is_none(parent)) break;
        DCHECK(MINTED_AT(parent.serial - 1).live_kids > 0,
               "a dying world's parent has no live children to lose — the child being collapsed IS one of "
               "them, so the count and the edges disagree and some other descendant's death has already been "
               "announced twice");
        MINTED_AT(parent.serial - 1).live_kids--;
        w = parent;
    }
    *names = (const char *const *)g_gone;
    return g_gone_n;
}

/* See world.h. */
int world_session_gone(const char *const **names)
{
    uint32_t i;

    DCHECK(names != NULL, "the worlds a parked session killed were asked for into nothing");
    DCHECK(g_doc != 0, "a session announced its worlds before world_registry_init named its document");
    world_gone_reset();
    /* EVERY WORLD THAT CROSSED, whatever its liveness here: a park makes the whole GENERATION unusable, so a
       world with live flows behind it is exactly as unreachable as one whose flow finished. `held` and
       `live_kids` are deliberately left alone — the flows still exist until the teardown, and their own
       release then finds nothing left to announce because world_gone_push cleared `sent`. */
    for (i = 0; i < g_minted_n; i++) {
        if (!MINTED_AT(i).sent) continue;
        {
            WorldId w;
            w.doc = g_doc;
            w.session = g_session;
            w.serial = i + 1;
            world_gone_push(w);
        }
    }
    *names = (const char *const *)g_gone;
    return g_gone_n;
}

void world_release(JSContext *ctx, WorldId w)
{
    ForeignSegment *s;

    /* THE SAME STATEMENT world_segment MAKES AT THE OTHER END: this table holds FOREIGN worlds only. A local
       flow's delta is the flow's own, so a release naming one would be a peer claiming a timeline of this
       document had ended — which nothing but this instance can know. */
    DCHECK(w.doc != g_doc, "a world minted in THIS document was released as a foreign one — a local flow's "
                           "delta belongs to the flow, and this table has never held it");
    DCHECK(!world_is_none(w), "the NONE world was released");
    s = find_segment(w);
    /* A WORLD THAT NEVER WROTE HERE NEVER HAD A SEGMENT, and the sender cannot know which peers a flow reached
       — it would have to track that to avoid telling one, which is state kept only to avoid a no-op. It is
       also what makes the BROADCAST the trusted zone performs free: every instance but the one holding a
       segment does nothing. */
    if (!s) return;
    cow_delta_pin(s->delta, -1);
    cow_delta_release(ctx, s->delta);
    free(s->vector);
    /* REMOVED IN PLACE, NOT SWAPPED DOWN FROM THE TAIL. The table's order is MATERIALIZATION order and that is
       load-bearing now that a park emits it: a segment forks the nearest ancestor present when it is built, so
       an ancestor is always earlier, and a swap-remove would move a descendant above its own ancestor. The
       resumed session's forward pass would then rebuild the descendant from the baseline — silently, with the
       ancestor's writes lost — which is the same loss a truncated vector causes, arriving from the other side.
       memmove and not a swap costs one linear pass on a table every lookup already scans linearly. */
    memmove(s, s + 1, (size_t)(&g_segs[g_segs_n] - (s + 1)) * sizeof *s);
    g_segs_n--;
}
