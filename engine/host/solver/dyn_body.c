/* solver/dyn_body.c — the shared immutable source text of a queued program. See dyn_body.h for what it is for
   and why it is a C allocation rather than a JS string. */
#include <stdlib.h>
#include <stdio.h>
#include <string.h>

#include "check.h"
#include "solver/dyn_body.h"
#include "solver/reclaim.h"
#include "core/encoding/encoding.h"

struct DynBody {
    long   refs;   /* holders; the text is freed with the last one */
    size_t len;    /* strlen(text), kept so the census does not walk every byte of every bundle */
    char  *text;   /* NUL-terminated, never written through */
    /* CENSUS ONLY, AND NEITHER OF THESE IS EVER READ TO DECIDE ANYTHING — see dyn_body.h for what they are
       for and CLAUDE.md §NO BOUNDS for why that sentence is here rather than only there. `parsed` is
       monotone: it is set by the first parse of these bytes that finishes and never cleared, so it cannot
       become a fixpoint or a seen-set gating work. `own_decode` is written once at creation from WHICH ENTRY
       made the body and is a fact about the buffer's provenance rather than about any flow. */
    char   parsed;      /* some flow of this process has finished parsing these bytes */
    char   own_decode;  /* the body came from `dyn_body_read_reply` — one flow's own reply */
    uint64_t digest;    /* FNV-1a 64 over `text[0 .. len)`, taken at the wrap; the bytes never change after it */
    /* THE PARSE OF `text`, AND THE KEY IT WAS COMPILED UNDER — see dyn_body.h for the whole contract. Unlike
       the two census bytes above, this IS read to decide something: whether a timeline reaching these bytes
       spends a parse on them. It decides no WORK (no program is skipped and no arm is chosen), which is the
       distinction CLAUDE.md §NO BOUNDS draws and the reason both sentences are here.
       `parse_realm` IS THE HELD/NOT-HELD PREDICATE and the two are asserted to agree at every read: a closure
       is an object, so a held parse is never JS_UNDEFINED, and the pair is written by separate statements and
       can therefore come apart. It is also the whole of the free path — see dyn_body_unref. */
    JSValue    parse;        /* JS_UNDEFINED when none is held */
    JSContext *parse_realm;  /* NULL when none is held; the realm the bytecode names and this file frees through */
    char      *parse_name;   /* the program NAME it was compiled under, owned here; NULL is a distinct key */
    int        parse_flags;  /* the eval flags it was compiled under */
    /* The compile in flight (dyn_body.h). `compile` is the parked carrier, NULL when none is parked;
       `compile_realm` is non-NULL from the stint that begins a compile to the stint that ends it, holds a
       reference on the realm, and is the predicate for the three fields after it. */
    void      *compile;
    JSContext *compile_realm;
    char      *compile_name;    /* the name the parse borrows across stints, owned here; NULL for a nameless row */
    int        compile_flags;
    char       compile_module;  /* which entry began it */
    /* The compile's record (dyn_body.h's payment entries): its marks, as the compile's own work from its start,
       strictly increasing (`marks_n` of them, owned); the furthest work any compile of these bytes ran
       (`done`); the work of the compile in flight (`at`, 0 with none); and whether the record is whole
       (`ended`), ending in a SyntaxError (`failed`). `id` names the body in a flow's payments. */
    uint64_t   id;
    uint64_t  *marks;
    uint32_t   marks_n, marks_cap;
    uint64_t   done, at;
    char       ended, failed;
    /* The decode a reply's body owes before it has text (dyn_body_read_reply): the reply's bytes (`raw`,
       `raw_n`), the storage of the immutable buffer `raw_hold` this body holds a reference on through `raw_rt`, and
       the run reading them (`run`, owned). All are NULL/0/undefined once the decode has ended, which is when
       `text`, `len` and `digest` are written; `run` is the predicate. */
    const char  *raw;
    size_t       raw_n;
    JSValue      raw_hold;
    JSRuntime   *raw_rt;
    EncHookRun  *run;
    EncHook      raw_hook;       /* the hook and fallback encoding the run began with */
    int          raw_fallback;
    uint64_t     decode_read;   /* the bytes the ended decode read, its record's end */
    /* Its place in the store (dyn_body_intern): the realm serial it is stored under, 0 for a body not stored, and
       the next body of its bucket; and, for a body stored with its compile key (dyn_body_intern_keyed), that key's
       name (owned) and flags. */
    uint64_t     scope;
    DynBody     *store_next;
    char         store_keyed;
    char        *store_name;
    int          store_flags;
};

/* THE INSTANCE'S TOTAL, kept incrementally rather than walked, because the walk that would answer it is the
   per-flow one this file exists to stop paying: the store below owns no body and covers only stored ones, and
   an owning registry would be a second owner of every program in the engine. */
static long g_dyn_body_bytes;
static long g_dyn_body_live;
/* …AND HOW MANY OF THOSE BODIES ARE HOLDING A PARSE, WHICH IS A GAUGE AND NOT A TOTAL — see
   dyn_body_parses_held. It is kept here for g_dyn_body_live's reason exactly: there is no list of live bodies
   and there must not be one, so a walk that would answer it does not exist. */
static long g_dyn_body_parses;
/* The last body id issued, so no two bodies of the process share one. */
static uint64_t g_dyn_body_ids;
/* The store (dyn_body_intern): stored bodies chained by digest into `g_store_cap` buckets, a power of two, kept at
   no more bodies than buckets. It holds no reference; dyn_body_unref unlinks a body with its last release. */
static DynBody **g_store;
static size_t    g_store_cap, g_store_n;
/* The body whose compile stint is running, which the stint's marks are recorded on (dyn_body_compile_mark), and
   whether that hook is installed (dyn_body_marks_begin). */
static DynBody *g_mark_body;
static int      g_marks_on;

/* FNV-1a 64 over `text[0 .. len)`, the body's content digest. */
static uint64_t dyn_body_fold(const char *text, size_t len)
{
    uint64_t h = 0xcbf29ce484222325ULL;

    for (size_t i = 0; i < len; i++) { h ^= (unsigned char)text[i]; h *= 0x100000001b3ULL; }
    return h;
}

/* `own_decode` IS A PARAMETER AND NOT A DEFAULT THE ENTRIES OVERWRITE, because the two entries are the two
   values and a default would make ONE of them the one a later entry silently inherits. It is the only field
   here whose value depends on which entry was used, so it is the one field this helper may not choose. */
static DynBody *dyn_body_wrap(char *text, size_t len, int own_decode)
{
    DynBody *b = (DynBody *)reclaim_malloc(sizeof(DynBody));

    if (!b) { free(text); return NULL; }
    b->refs = 1;
    b->len = len;
    b->text = text;
    b->parsed = 0;
    b->own_decode = (char)(own_decode != 0);
    b->digest = dyn_body_fold(text, len);
    /* NO PARSE YET, AND THE PAIR IS WRITTEN TOGETHER at the one site that mints a body, so the predicate
       (`parse_realm`) and the value it guards cannot begin life disagreeing. */
    b->parse = JS_UNDEFINED;
    b->parse_realm = NULL;
    b->parse_name = NULL;
    b->parse_flags = 0;
    b->compile = NULL;
    b->compile_realm = NULL;
    b->compile_name = NULL;
    b->compile_flags = 0;
    b->compile_module = 0;
    b->id = ++g_dyn_body_ids;
    b->marks = NULL;
    b->marks_n = b->marks_cap = 0;
    b->done = b->at = 0;
    b->ended = b->failed = 0;
    b->raw = NULL;
    b->raw_n = 0;
    b->raw_hold = JS_UNDEFINED;
    b->raw_rt = NULL;
    b->run = NULL;
    b->raw_hook = ENC_HOOK_DECODE;
    b->raw_fallback = 0;
    b->decode_read = 0;
    b->scope = 0;
    b->store_next = NULL;
    b->store_keyed = 0;
    b->store_name = NULL;
    b->store_flags = 0;
    g_dyn_body_bytes += (long)len + 1;
    g_dyn_body_live++;
    return b;
}

DynBody *dyn_body_new(const char *text, size_t len)
{
    char *copy;

    DCHECK(text != NULL,
           "a program was queued with no source text — every row of a flow's sequence is a program or the "
           "ADDRESS of one, and both are strings, so a NULL here is a caller that has neither");
    copy = (char *)reclaim_malloc(len + 1);
    if (!copy) return NULL;
    memcpy(copy, text, len);
    /* THE GUARD, WRITTEN HERE AND NOT COPIED FROM THE SOURCE. `text` is `len` bytes and this call makes no
       claim about what — if anything — follows them, so reading a terminator out of the caller's buffer would
       be a read past the range it handed over. */
    copy[len] = '\0';
    /* A COPY THE CALLER MADE, WHICH SEVERAL ROWS MAY REFERENCE — the seed table's body is one of these and
       every flow of the document holds it, which is exactly the population dyn_body.h's `note_parsed` answer
       has its force over. */
    return dyn_body_wrap(copy, len, /*own_decode*/0);
}

/* Doubles the store's buckets and rechains every stored body. A plain allocation: reclaim_malloc may sell a flow,
   whose releases unlink bodies from the chains this walks. */
static void dyn_body_store_grow(void)
{
    size_t cap = g_store_cap ? g_store_cap * 2 : 64;
    DynBody **next = calloc(cap, sizeof *next);

    CHECK(next != NULL, "dyn_body: OOM growing the program store");
    for (size_t i = 0; i < g_store_cap; i++) {
        for (DynBody *b = g_store[i], *n; b != NULL; b = n) {
            n = b->store_next;
            b->store_next = next[b->digest & (cap - 1)];
            next[b->digest & (cap - 1)] = b;
        }
    }
    free(g_store);
    g_store = next;
    g_store_cap = cap;
}

static int dyn_body_name_eq(const char *a, const char *b);

/* The two entries' one lookup and insert. A body stored keyed answers only a keyed caller with its key, and an
   unkeyed one only an unkeyed caller its world does not hold, so a row and a parser-executed script never share a
   body: a row's key is decided at its compile. */
static DynBody *dyn_body_store(uint64_t scope, int keyed, const char *name, int flags, const char *text, size_t len,
                               int (*held)(const DynBody *, void *), void *arg)
{
    uint64_t digest;
    char *own = NULL;
    DynBody *b;

    DCHECK(scope != 0 && text != NULL && (keyed || held != NULL),
           "a program was stored under no realm, with no text, or unkeyed with no question about the asking world");
    digest = dyn_body_fold(text, len);
    /* The digest picks the bucket and the bytes decide: FNV-1a is no defence against a page that chose two bodies
       to collide, and a collision answered by digest alone would run one program's closure for another. */
    for (b = g_store_cap ? g_store[digest & (g_store_cap - 1)] : NULL; b != NULL; b = b->store_next) {
        if (b->scope != scope || b->store_keyed != (char)(keyed != 0) || b->digest != digest || b->len != len ||
            memcmp(b->text, text, len) != 0)
            continue;
        if (keyed ? dyn_body_name_eq(b->store_name, name) && b->store_flags == flags : !held(b, arg))
            return dyn_body_ref(b);
    }
    if (keyed && name != NULL) {
        own = reclaim_strdup(name);
        if (own == NULL) return NULL;
    }
    b = dyn_body_new(text, len);
    if (!b) { free(own); return NULL; }
    if (g_store_n + 1 > g_store_cap) dyn_body_store_grow();
    b->scope = scope;
    b->store_keyed = (char)(keyed != 0);
    b->store_name = own;
    b->store_flags = flags;
    b->store_next = g_store[digest & (g_store_cap - 1)];
    g_store[digest & (g_store_cap - 1)] = b;
    g_store_n++;
    return b;
}

DynBody *dyn_body_intern(uint64_t scope, const char *text, size_t len, int (*held)(const DynBody *, void *),
                         void *arg)
{
    return dyn_body_store(scope, /*keyed*/0, NULL, 0, text, len, held, arg);
}

DynBody *dyn_body_intern_keyed(uint64_t scope, const char *name, int flags, const char *text, size_t len)
{
    return dyn_body_store(scope, /*keyed*/1, name, flags, text, len, NULL, NULL);
}

int dyn_body_store_key(const DynBody *b, const char **name, int *flags)
{
    DCHECK(b != NULL && b->refs > 0 && name != NULL && flags != NULL,
           "a stored compile key was asked of no body, after its last release, or with nowhere to put it");
    *name = b->store_name;
    *flags = b->store_flags;
    return b->store_keyed;
}

uint64_t dyn_body_scope(const DynBody *b)
{
    DCHECK(b != NULL && b->refs > 0, "a body's store scope was asked of no body, or after its last release");
    return b->scope;
}

DynBody *dyn_body_new_decoded(const char *text, size_t len, uint64_t decode_read)
{
    DynBody *b = dyn_body_new(text, len);

    if (b) b->decode_read = decode_read;
    return b;
}

/* Gives back the reply buffer an ended or abandoned decode read. */
static void dyn_body_raw_release(DynBody *b)
{
    if (b->raw_rt != NULL) JS_FreeValueRT(b->raw_rt, b->raw_hold);
    b->raw_hold = JS_UNDEFINED;
    b->raw_rt = NULL;
    b->raw = NULL;
    b->raw_n = 0;
}

DynBody *dyn_body_read_reply(JSRuntime *rt, JSValue held, EncHook hook, int fallback_encoding)
{
    char *none = (char *)reclaim_malloc(1);
    uint32_t n = 0;
    const uint8_t *bytes = JS_GetBufferBytes(held, &n);
    DynBody *b;

    DCHECK(rt != NULL && JS_IsImmutableArrayBuffer(held) == 1,
           "a reply's body was read in place from something that is not an immutable ArrayBuffer — only a buffer "
           "nothing can write keeps its bytes for the whole of a decode in stints (solver/reply_bytes.h)");
    if (!none) { JS_FreeValueRT(rt, held); return NULL; }
    none[0] = '\0';
    b = dyn_body_wrap(none, 0, /*own_decode*/1);
    if (!b) { JS_FreeValueRT(rt, held); return NULL; }
    b->raw = bytes ? (const char *)bytes : "";
    b->raw_n = n;
    b->raw_hold = held;
    b->raw_rt = rt;
    b->raw_hook = hook;
    b->raw_fallback = fallback_encoding;
    b->run = encoding_hook_run_new(hook, fallback_encoding, b->raw, n);
    return b;
}

const char *dyn_body_reply(const DynBody *b, size_t *n, EncHook *hook, int *fallback_encoding)
{
    DCHECK(n != NULL && hook != NULL && fallback_encoding != NULL, "a body's reply was asked with nowhere to put it");
    DCHECK(!dyn_body_decoded(b), "a body's reply bytes were asked after its decode ended and released them");
    *n = b->raw_n;
    *hook = b->raw_hook;
    *fallback_encoding = b->raw_fallback;
    return b->raw;
}

int dyn_body_decoded(const DynBody *b)
{
    DCHECK(b != NULL && b->refs > 0, "a decode was asked of no body, or after its last holder released it");
    DCHECK((b->run != NULL) == (b->raw != NULL), "a body's decode run and the bytes it reads disagree");
    return b->run == NULL;
}

uint64_t dyn_body_decode_done(const DynBody *b)
{
    DCHECK(b != NULL && b->refs > 0, "a decode record was asked of no body, or after its last holder released it");
    return b->run != NULL ? encoding_hook_run_read(b->run) : b->decode_read;
}

int dyn_body_decode_stint(DynBody *b, size_t max)
{
    size_t n = 0;
    char *text;

    DCHECK(!dyn_body_decoded(b), "a decode stint was asked of a body that has its text");
    if (!encoding_hook_run_stint(b->run, b->raw, b->raw_n, max)) return 0;
    b->decode_read = encoding_hook_run_read(b->run);
    text = encoding_hook_run_take(b->run, &n);
    b->run = NULL;
    g_dyn_body_bytes -= (long)b->len + 1;
    dyn_body_raw_release(b);
    free(b->text);
    b->text = text;
    b->len = n;
    b->digest = dyn_body_fold(text, n);
    g_dyn_body_bytes += (long)n + 1;
    return 1;
}

/* Gives back what a compile in flight held: the realm reference and the name copy. */
static void dyn_body_compile_key_release(DynBody *b)
{
    JSContext *realm = b->compile_realm;

    DCHECK(realm != NULL && b->compile == NULL,
           "a compile's key was released with none recorded, or with the compile still parked under it");
    free(b->compile_name);
    b->compile_name = NULL;
    b->compile_realm = NULL;
    JS_FreeContext(realm);
}

DynBody *dyn_body_ref(DynBody *b)
{
    DCHECK(b != NULL,
           "a reference was taken on no program text — a row of a flow's sequence always holds one, so a fork "
           "or a queue reaching here with NULL is inheriting a row that was never filled");
    DCHECK(b->refs > 0,
           "a reference was taken on a program text whose last holder has already released it — the buffer is "
           "freed with that release, so this reference names memory the allocator has given away");
    b->refs++;
    return b;
}

void dyn_body_unref(DynBody *b)
{
    DCHECK(b != NULL,
           "a reference was released on no program text — every row of a flow's sequence holds one from the "
           "moment it is queued, so a free walk reaching NULL is walking a row that was never filled");
    DCHECK(b->refs > 0,
           "a program text was released more times than it was referenced — the row that holds it takes one "
           "reference and gives one back, so a second release here is a second owner of one buffer");
    if (--b->refs > 0) return;
    if (b->scope != 0) {
        DynBody **at = &g_store[b->digest & (g_store_cap - 1)];

        while (*at != b) {
            DCHECK(*at != NULL, "a stored program text is missing from its bucket — only this release unlinks one");
            at = &(*at)->store_next;
        }
        *at = b->store_next;
        g_store_n--;
        free(b->store_name);
        b->store_name = NULL;
    }
    /* THE HELD PARSE GOES BACK FIRST, THROUGH THE REALM RECORDED BESIDE IT — dyn_body.h states why that
       pointer cannot dangle: the bytecode holds a counted reference on its realm, so the realm outlives every
       closure compiled in it and there is a valid context to free through for exactly as long as there is
       something to free. This entry therefore takes no `JSContext` argument and none of its callers has one.
       ASSERTED BOTH WAYS, because the predicate and the value are two fields written by separate statements: a
       closure is an object, so a held parse is never JS_UNDEFINED and an unheld one is never anything else.
       Either disagreement is a reference this file would then leak or free twice. */
    DCHECK((b->parse_realm != NULL) == !JS_IsUndefined(b->parse),
           "a program text's held parse and the realm it names disagree about whether one is held — the two "
           "are written together at the mint and at the hold, so a body carrying one without the other is a "
           "closure this release either leaks or frees through nothing");
    if (b->parse_realm != NULL) {
        int module = JS_IsModule(b->parse);

        JS_FreeValue(b->parse_realm, b->parse);
        if (module) JS_FreeContext(b->parse_realm);   /* the reference the hold took for a record */
        b->parse = JS_UNDEFINED;
        b->parse_realm = NULL;
        g_dyn_body_parses--;
        DCHECK(g_dyn_body_parses >= 0,
               "the held-parse gauge went negative — a body holds at most one parse and gives it back once, "
               "so a negative count is a release performed by something that is not this file");
    }
    free(b->parse_name);
    b->parse_name = NULL;
    /* A compile nobody will finish: no world stands at these bytes any more. */
    DCHECK(b->compile == NULL || b->compile_realm != NULL,
           "a program text holds a parked compile and no realm to drop it through");
    if (b->compile_realm != NULL) {
        JS_FlowCompileDrop(b->compile_realm, &b->compile);
        dyn_body_compile_key_release(b);
    }
    g_dyn_body_bytes -= (long)b->len + 1;
    g_dyn_body_live--;
    DCHECK(g_dyn_body_bytes >= 0 && g_dyn_body_live >= 0,
           "the program-text census went negative — every body adds its bytes once when it is made and "
           "removes them once when its last holder releases it, so a negative total is a body freed by "
           "something that is not this file");
    free(b->marks);
    encoding_hook_run_free(b->run);
    dyn_body_raw_release(b);
    free(b->text);
    free(b);
}

const char *dyn_body_text(const DynBody *b)
{
    DCHECK(b != NULL,
           "a program's source text was read off no body — the cursor only ever names a row that was queued, "
           "and a queued row holds one");
    DCHECK(b->refs > 0,
           "a program's source text was read after its last holder released it — the buffer is freed with "
           "that release, so this read is of memory the allocator has given away");
    DCHECK(b->run == NULL, "a program's source text was read before its reply's decode ended");
    return b->text;
}

uint64_t dyn_body_digest_of(const char *text, size_t len) { return dyn_body_fold(text, len); }

uint64_t dyn_body_digest(const DynBody *b)
{
    DCHECK(b != NULL && b->refs > 0, "a program's digest was asked of no body, or after its last holder released it");
    DCHECK(b->run == NULL, "a program's digest was asked before its reply's decode ended");
    return b->digest;
}

size_t dyn_body_len(const DynBody *b)
{
    DCHECK(b != NULL, "a program's length was asked of no body");
    DCHECK(b->refs > 0, "a program's length was asked after its last holder released it");
    DCHECK(b->run == NULL, "a program's length was asked before its reply's decode ended");
    return b->len;
}

/* See dyn_body.h. THE ANSWER AND THE MARK ARE ONE CALL, which is what makes the row it feeds honest: a
   caller that could read the bit without setting it would report every later parse of these bytes as a
   first, and a caller that set it without reading would report the first parse as a repeat. */
int dyn_body_note_parsed(DynBody *b)
{
    int was;

    DCHECK(b != NULL,
           "a parse was recorded against no program text — the cursor only ever names a row that was queued, "
           "and a queued row holds one");
    DCHECK(b->refs > 0,
           "a parse was recorded against a program text whose last holder has already released it — the "
           "buffer is freed with that release, so this write is to memory the allocator has given away");
    was = b->parsed != 0;
    b->parsed = 1;
    return was;
}

int dyn_body_is_own_decode(const DynBody *b)
{
    DCHECK(b != NULL, "a program text's provenance was asked of no body");
    DCHECK(b->refs > 0, "a program text's provenance was asked after its last holder released it");
    return b->own_decode != 0;
}

/* THE KEY'S NAME HALF, WHICH IS NULL-SAFE BECAUSE A PROGRAM NAME LEGITIMATELY MAY BE NEITHER SET NOR EMPTY.
   `document_base_url` answers a document's address and `flow_dyn_url` a row's own, and neither is this file's
   to promise non-NULL — so NULL is a DISTINCT key rather than a wildcard, and a body compiled under no name
   answers only a caller that also has none. Treating it as a wildcard is the one reading that would hand a
   closure to a program whose `import()` base is not the one it was compiled against. */
static int dyn_body_name_eq(const char *a, const char *b)
{
    if (a == NULL || b == NULL) return a == b;
    return strcmp(a, b) == 0;
}

/* See dyn_body.h. Answers 1 with `*pfn` holding ONE MORE REFERENCE the caller frees; 0 with `*pfn`
   JS_UNDEFINED, which is the caller parsing the program itself. */
int dyn_body_parse_ref(const DynBody *b, JSContext *realm, const char *name, int flags, JSValue *pfn)
{
    int agrees;

    DCHECK(b != NULL,
           "a held parse was asked of no program text — the cursor only ever names a row that was queued, and "
           "a queued row holds one");
    DCHECK(b->refs > 0,
           "a held parse was asked of a program text whose last holder has already released it — the closure "
           "went back with that release, so this read is of memory the allocator has given away");
    DCHECK(realm != NULL,
           "a held parse was asked for with no realm to compare against — the realm is half the key and "
           "JS_CallInternal takes the running realm from the BYTECODE, so a caller with none cannot say which "
           "global the program it is about to start would run against");
    DCHECK(pfn != NULL, "a held parse was asked for with nowhere to put the reference it answers");
    *pfn = JS_UNDEFINED;
    DCHECK((b->parse_realm != NULL) == !JS_IsUndefined(b->parse),
           "a program text's held parse and the realm it names disagree about whether one is held — the two "
           "are written together, so this read would answer a closure through a realm that is not its own");
    if (b->parse_realm == NULL) return 0;
    /* THE KEY, ASKED ONCE AND THEN ASSERTED AND ACTED ON, which is the shape CLAUDE.md §Offensive-programming
       prescribes for a state that is a defect HERE and must still be DEFINED in release: a disagreement is an
       engine invariant violation (dyn_body.h derives why every reference to one body names one realm, one name
       and one flag set), so dev ABORTS at it, and the release arm answers 0 — the caller parses the program
       itself, which costs one parse and is a wrong-nothing answer rather than a frame built over a foreign
       realm's closure. It is not a fallback by §C-stack's test: delete the hold side entirely and this
       question still has to be asked, because it is this entry's own precondition. */
    agrees = (b->parse_realm == realm)
             && dyn_body_name_eq(b->parse_name, name)
             && (b->parse_flags == flags);
    DCHECK(agrees,
           "a program text holds a parse compiled under a DIFFERENT realm, name or flag set than the row now "
           "asking for it — all three are baked into the bytecode (the running realm JS_CallInternal takes "
           "from it, the module-map key and import base, the inline-script and strictness flags), and every "
           "reference to one body is derived from rows of ONE document, so a disagreement is two rows sharing "
           "a program they do not agree about");
    if (!agrees) return 0;
    *pfn = JS_DupValue(realm, b->parse);
    return 1;
}

/* See dyn_body.h. Takes ONE MORE reference; the caller still owns the one it passed. */
void dyn_body_parse_hold(DynBody *b, JSContext *realm, const char *name, int flags, JSValueConst fn)
{
    char *own = NULL;

    DCHECK(b != NULL, "a parse was held against no program text");
    DCHECK(b->refs > 0,
           "a parse was held against a program text whose last holder has already released it — the release "
           "is what frees a held closure, so this reference would never be given back");
    DCHECK(realm != NULL,
           "a parse was held with no realm named — the realm is half the key AND the whole of the free path, "
           "so a body holding a closure without one is a reference nothing can release");
    DCHECK(JS_IsObject(fn) || JS_IsModule(fn),
           "a parse was held that is neither a classic program's closure nor a module record — what this slot "
           "answers is instantiated into a frame or evaluated as a record, so anything else is a program with no "
           "bytecode");
#if APICLIENT_DEV
    /* A later world takes this closure rather than building it, so it is no world's creation (quickjs.c's
       compile stint): a world's stamp or ordinal on it would be read by a replay that never made it. */
    if (JS_FunctionHasBody(fn)) {
        char cn[JS_CREATION_NAME_MAX];

        DCHECK(JS_FunctionTimeline(fn) == 0 && JS_CreationName(realm, fn, cn, sizeof cn) < 0,
               "a held program closure carries a world's timeline stamp or creation name — a later world takes it "
               "instead of compiling, so its orphan take would see it, and its ordinals count, by which world "
               "compiled first");
    }
#endif
    /* THE MARK AND THE HOLD ARE TWO STATEMENTS ABOUT ONE EVENT, ASSERTED ACROSS THE FILES THAT MAKE THEM. The
       compile site raises `dyn_body_note_parsed` and then holds, on adjacent lines of one straight-line block;
       a hold against an unmarked body is therefore a caller that shared a parse the repeat census does not
       know happened, which would make every later timeline's reuse of it invisible to the one row that reports
       on this mechanism. */
    DCHECK(b->parsed,
           "a parse was held against a program text no finished parse has been recorded against — the mark and "
           "the hold are raised at one event by one block, so a body holding a closure it was never marked for "
           "is a share the repeat census cannot see");
    DCHECK((b->parse_realm != NULL) == !JS_IsUndefined(b->parse),
           "a program text's held parse and the realm it names disagree about whether one is held — the two "
           "are written together, so this hold would overwrite a closure without releasing it");
    /* One compile per body, and a stint is refused over a held parse (dyn_body_compile_stint), so nothing is held
       when a finished parse is offered. The release arm keeps the first; either closure is right for the bytes. */
    DCHECK(b->parse_realm == NULL,
           "a second finished parse of one program text was offered — a body runs one compile at a time and none "
           "once a parse is held, so two worlds compiled these bytes apart");
    if (b->parse_realm != NULL) return;
    DCHECK(b->ended && !b->failed, "a parse was held against a body whose compile record does not end in one");
    /* THE NAME IS COPIED BEFORE ANYTHING IS TAKEN, so a failure to copy it leaves the body exactly as it was.
       A KEY THIS FILE CANNOT STATE IS A KEY IT MAY NOT COMPARE, so the parse is simply not shared: that costs
       one re-parse per later timeline and truncates nothing, because a parse is RE-DERIVABLE from the text this
       body is holding (CLAUDE.md §OOM's third category). It is not a CHECK for that reason — an allocator
       refusing a program's NAME is not a dropped flow, and aborting the instance over a memo would trade a
       recomputation for the whole document's findings. */
    if (name != NULL) {
        own = reclaim_strdup(name);
        if (own == NULL) return;
    }
    b->parse = JS_DupValue(realm, fn);
    /* A closure's bytecode keeps its realm alive; a module record does not, so the hold does. */
    if (JS_IsModule(fn)) (void)JS_DupContext(realm);
    b->parse_name = own;
    b->parse_flags = flags;
    /* THE PREDICATE LAST, so that a body is never observable as holding a parse whose key is half written. */
    b->parse_realm = realm;
    g_dyn_body_parses++;
}

int dyn_body_compile_parked(const DynBody *b)
{
    DCHECK(b != NULL && b->refs > 0, "a parked compile was asked of no body, or after its last holder released it");
    return b->compile != NULL;
}

/* See dyn_body.h. */
static void dyn_body_compile_mark(uint64_t at);

int dyn_body_compile_stint(DynBody *b, JSContext *realm, const char *name, int flags, int module, JSValue *pout)
{
    uint64_t p0;
    int r;

    DCHECK(b != NULL && b->refs > 0, "a compile stint was asked of no body, or after its last holder released it");
    DCHECK(realm != NULL && pout != NULL, "a compile stint was asked with no realm, or nowhere to put its result");
    DCHECK(b->parse_realm == NULL,
           "a compile stint was asked of a body that holds a finished parse — the row asks for the held parse "
           "first, so this stint would parse bytes whose parse every world can already take");
    DCHECK((b->compile != NULL) == (b->compile_realm != NULL),
           "a body's parked compile and its recorded key disagree — the key is recorded by the stint that begins "
           "a compile and released by the stint that ends it");
    if (b->compile_realm == NULL) {
        if (name != NULL) {
            b->compile_name = reclaim_strdup(name);
            CHECK(b->compile_name != NULL, "dyn_body: OOM copying the name a compile borrows across its stints");
        }
        b->compile_flags = flags;
        b->compile_module = (char)(module != 0);
        b->compile_realm = JS_DupContext(realm);
    }
    DCHECK(b->compile_realm == realm && dyn_body_name_eq(b->compile_name, name) && b->compile_flags == flags &&
               b->compile_module == (char)(module != 0),
           "a world continued a body's compile under a different realm, name, flag set or entry than the compile "
           "began under — every row holding one body computes one key (dyn_body_parse_ref)");
    DCHECK(g_mark_body == NULL, "a compile stint began inside another body's stint");
    DCHECK(g_marks_on, "a body's compile stint ran with the mark hook not installed (dyn_body_marks_begin), so its "
                       "record would hold no marks and a world paying it would rest elsewhere than the stint did");
    p0 = JS_FlowCompileProgressLife();
    g_mark_body = b;
    r = module ? JS_FlowCompileModule(realm, b->text, b->len, b->compile_name, flags, pout, &b->compile)
               : JS_FlowCompileStep(realm, b->text, b->len, b->compile_name, flags, pout, &b->compile);
    g_mark_body = NULL;
    DCHECK((r == 0) == (b->compile != NULL),
           "a compile stint's answer and the body's carrier disagree about whether the compile is parked");
    b->at += JS_FlowCompileProgressLife() - p0;
    DCHECKF(!b->ended || b->at <= b->done,
            "a re-run of these bytes' ended compile ran %llu units past its record's %llu — a compile's work is a "
            "function of its bytes", (unsigned long long)b->at, (unsigned long long)b->done);
    if (b->at > b->done) b->done = b->at;
    if (r != 0) {
        DCHECK(!b->ended || ((r < 0) == b->failed && b->at == b->done),
               "a re-run of these bytes' compile ended elsewhere than its record, or with another answer");
        b->ended = 1;
        b->failed = (char)(r < 0);
        b->at = 0;
    }
    if (b->compile == NULL) dyn_body_compile_key_release(b);
    return r;
}

/* JSCompileMarkFunc for the running stint's body: a mark of a compile in flight is appended to the record; one
   of a re-run is one the record holds. A compile that is no body's (an event handler's body, a timer's string,
   `eval`) keeps no record, so its marks are nobody's. */
static void dyn_body_compile_mark(uint64_t at)
{
    DynBody *b = g_mark_body;

    if (b == NULL) return;
    if (b->ended) {
#if APICLIENT_DEV
        uint32_t lo = 0, hi = b->marks_n;

        while (lo < hi) {
            uint32_t mid = lo + (hi - lo) / 2;

            if (b->marks[mid] < at) lo = mid + 1; else hi = mid;
        }
        DCHECKF(lo < b->marks_n && b->marks[lo] == at,
                "a re-run of these bytes' compile marked a unit at %llu that the record does not hold",
                (unsigned long long)at);
#endif
        return;
    }
    DCHECKF(b->marks_n == 0 || at > b->marks[b->marks_n - 1],
            "a compile marked a unit at %llu, not past its last mark %llu", (unsigned long long)at,
            (unsigned long long)(b->marks_n ? b->marks[b->marks_n - 1] : 0));
    if (b->marks_n == b->marks_cap) {
        uint32_t cap = b->marks_cap ? b->marks_cap * 2 : 16;
        uint64_t *grown = reclaim_realloc(b->marks, (size_t)cap * sizeof *grown);

        CHECK(grown != NULL, "dyn_body: OOM recording a compile's mark");
        b->marks = grown;
        b->marks_cap = cap;
    }
    b->marks[b->marks_n++] = at;
}

/* Installed once per session, outside every flow: the hook is one value for the thread, and a body's stint may
   run inside a flow's code (a script an inserted element or document.write runs), where installing one is
   refused. */
void dyn_body_marks_begin(void)
{
    DCHECK(!g_marks_on && g_mark_body == NULL, "the compile mark hook was installed twice, or inside a stint");
    JS_SetCompileMarkHook(dyn_body_compile_mark);
    g_marks_on = 1;
}

void dyn_body_marks_end(void)
{
    DCHECK(g_marks_on && g_mark_body == NULL, "the compile mark hook was removed uninstalled, or inside a stint");
    JS_SetCompileMarkHook(NULL);
    g_marks_on = 0;
}

uint64_t dyn_body_id(const DynBody *b)
{
    DCHECK(b != NULL && b->refs > 0, "a body's id was asked of no body, or after its last holder released it");
    return b->id;
}

uint64_t dyn_body_compile_done(const DynBody *b)
{
    DCHECK(b != NULL && b->refs > 0, "a compile record was asked of no body, or after its last holder released it");
    return b->done;
}

int dyn_body_compile_ended(const DynBody *b)
{
    DCHECK(b != NULL && b->refs > 0, "a compile record was asked of no body, or after its last holder released it");
    return b->ended;
}

const uint64_t *dyn_body_compile_record(const DynBody *b, uint32_t *n, int *failed)
{
    DCHECK(b != NULL && b->refs > 0 && n != NULL && failed != NULL,
           "a compile record was asked of no body, after its last release, or with nowhere to put it");
    DCHECK(b->ended, "a compile record was asked for a park before its compile ended — only an ended record is a "
                     "fact about the bytes, and a parked compile's carrier does not cross the tier");
    *n = b->marks_n;
    *failed = b->failed;
    return b->marks;
}

/* The record is park input: a malformed one is refused with CHECK, as the tier's other readers refuse. */
void dyn_body_compile_record_put(DynBody *b, uint64_t done, int failed, const uint64_t *marks, uint32_t n)
{
    DCHECK(b != NULL && b->refs > 0 && (marks != NULL || n == 0),
           "an ended compile record was put on no body, after its last release, or with no marks to hold");
    for (uint32_t i = 0; i < n; i++)
        CHECK(marks[i] <= done && (i == 0 || marks[i] > marks[i - 1]),
              "dyn_body: a compile record's marks are not strictly increasing up to its end");
    CHECK(b->marks_n <= n && b->done <= done && b->at <= done &&
              (b->marks_n == 0 || !memcmp(b->marks, marks, (size_t)b->marks_n * sizeof *marks)),
          "dyn_body: a compile record read back is not an extension of the record these bytes already hold");
    CHECK(!b->ended || (b->done == done && b->marks_n == n && b->failed == (char)(failed != 0)),
          "dyn_body: a compile record read back ends elsewhere than the ended record these bytes hold");
    if (n > b->marks_cap) {
        uint64_t *grown = reclaim_realloc(b->marks, (size_t)n * sizeof *grown);

        CHECK(grown != NULL, "dyn_body: OOM holding a compile record read back");
        b->marks = grown;
        b->marks_cap = n;
    }
    if (n) memcpy(b->marks, marks, (size_t)n * sizeof *marks);
    b->marks_n = n;
    b->done = done;
    b->ended = 1;
    b->failed = (char)(failed != 0);
}

uint64_t dyn_body_compile_next(const DynBody *b, uint64_t paid, int *mark)
{
    uint32_t lo = 0, hi;

    DCHECK(b != NULL && b->refs > 0 && mark != NULL, "a payment point was asked of no body or with nowhere to say "
           "whether it is a mark");
    DCHECKF(paid < b->done, "a payment point past %llu was asked of a record that ends at %llu",
            (unsigned long long)paid, (unsigned long long)b->done);
    hi = b->marks_n;
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2;

        if (b->marks[mid] <= paid) lo = mid + 1; else hi = mid;
    }
    *mark = lo < b->marks_n;
    return *mark ? b->marks[lo] : b->done;
}

long dyn_body_total_bytes(void) { return g_dyn_body_bytes; }
long dyn_body_live_count(void)  { return g_dyn_body_live; }
long dyn_body_parses_held(void) { return g_dyn_body_parses; }
