/* INDEXED DATABASE §2.5's KEY PATH — the ADDRESS of a key inside a value — and §7.1's walk of one.
 *
 * WHY THIS IS NOT idb_key.c. A KEY is a value: §2.4 says which values are keys, how two of them order, and how
 * one crosses to and from the page. A KEY PATH is an ADDRESS: §2.5 says which addresses exist and §7.1 resolves
 * one against a value the page supplied. Those are two contracts, and they meet at exactly one sentence — the
 * walk splits the string into the same segments the validity accepts, so a validity that accepted a segment the
 * walk cannot address, or a walk that addressed one the validity refuses, would be a silent disagreement
 * between two files. In one file it is a disagreement between two functions that sit twelve lines apart. The
 * key path's whole surface is here: §2.5's validity, §7.1's evaluate and §7.1's extract, and §7.2's inject and
 * its injectability check — the two the key generator drives.
 *
 * WHAT §7.1 IS FOR. It is the algorithm behind IN-LINE KEYS: a store created with a key path files each record
 * under a key read OUT of the value itself, so `store.put({id: 7, ...})` is a `put` with no key argument at all.
 * §4.5's `add or put` runs it, §6.1's index step runs it per index, and §4.8's cursor `update` runs it to check
 * the page has not moved the key — one algorithm, three callers, and the two that do not exist yet are §2.6's
 * index and §5.12's cursor rather than anything about this.
 *
 * THE VALUE IT WALKS IS THE PAGE'S, WHICH IS WHERE THE SOLVER MEETS IT. A bundle stores what it received —
 * `store.put(await res.json())`, `store.put(JSON.parse(location.hash.slice(1)))` — so the value, or a field of
 * it, is routinely a CONCOLIC: unknown external input carrying a source identity. §7.1's ordinary arm asks two
 * questions of it — HasOwnProperty and Get, which are its own two steps and are NAMED here rather than
 * paraphrased inside quotation marks, because a paraphrase in quotation marks under a § reads as the standard's
 * own sentence and cannot be checked against it — and the honest answer to both for an unknown is another
 * unknown. Answering `failure` instead would be FORCING A BRANCH on unknown input — and forcing it toward the
 * arm that takes the record out of the store entirely, which loses the code path and the taint together. So a
 * concolic answers with the DERIVED concolic its own exotic [[Get]] mints ("{reply}.id"),
 * the record is filed under a key that carries the fact an attacker chose it, and every later comparison on
 * that key forks as it should. Nothing here is de-tainted and nothing here concretizes. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "cutils.h"       /* utf8_decode_len / utf8_decode_buf16 — the engine's own UTF-8 reader */
#include "libunicode.h"   /* lre_is_id_start / lre_is_id_continue — the table the JS lexer asks */
#include "core/file/blob.h"
#include "core/indexeddb/idb_key.h"
#include "core/indexeddb/idb_key_path.h"
#include "solver/concolic.h"

/* ---- §2.5's VALID KEY PATH ----------------------------------------------------------------------------------
 *
 * "An empty string. An identifier, which is a string matching the IdentifierName production from the ECMAScript
 * Language Specification [ECMA-262]. A string consisting of two or more identifiers separated by periods (U+002E
 * FULL STOP)."
 *
 * THE IDENTIFIER IS ECMASCRIPT'S OWN AND SO IS THE TEST. IdentifierName is IdentifierStart IdentifierPart*, and
 * both are UNICODE properties (ID_Start / ID_Continue, plus `$`, `_`, and ZWNJ/ZWJ in the continue set) — so the
 * question is asked of the same table the JS lexer asks, `lre_is_id_start`/`lre_is_id_continue`, rather than of
 * an ASCII range that would refuse `store.createObjectStore("x",{keyPath:"café"})` a browser accepts. The
 * standard's own note — "spaces are not allowed within a key path" — is not a separate rule here: a space is
 * neither an IdentifierStart nor an IdentifierPart, so it is refused by the production itself.
 *
 * The `\uXXXX` UnicodeEscapeSequence arm of IdentifierName is NOT accepted, and that is the production being
 * followed rather than trimmed: §2.5's key path is compared against real property names by §7.1 below, and an
 * escape would name a property whose characters are the escaped ones — which is a DIFFERENT string from the one
 * the page wrote. No browser accepts one either.
 *
 * A LEADING OR TRAILING PERIOD, AND AN EMPTY SEGMENT, are refused because "two or more identifiers separated by
 * periods" means every segment is an identifier and an empty string is not one — while the WHOLE path being
 * empty IS valid, which is the standard's first arm and is why the empty case is answered before the walk. */
bool idb_key_path_is_valid(const char *path, size_t len)
{
    const uint8_t *p = (const uint8_t *)path, *end = p + len;
    bool at_segment_start = true;

    DCHECK(path != NULL, "§2.5's valid key path was asked of no string — a key path is a string, and the empty "
                         "string is one while a null pointer is not");
    if (len == 0)
        return true;   /* "An empty string." */
    while (p < end) {
        uint32_t c = utf8_decode_len(p, (size_t)(end - p), &p);

        if (c == '.') {
            /* A separator only ever follows a COMPLETE identifier, so a period at a segment's start is either
               a leading one or an empty segment between two periods. */
            if (at_segment_start)
                return false;
            at_segment_start = true;
            continue;
        }
        if (at_segment_start) {
            if (!(c == '$' || c == '_' || lre_is_id_start(c)))
                return false;
            at_segment_start = false;
            continue;
        }
        /* IdentifierPart, which the lexer's own table answers including the two zero-width joiners. */
        if (!(c == '$' || c == '_' || c == 0x200C || c == 0x200D || lre_is_id_continue(c)))
            return false;
    }
    /* A trailing period leaves the walk expecting an identifier that never arrived. */
    return !at_segment_start;
}

/* ONE STRING OF A KEY PATH, read back as bytes for the walk above. The string is the one §3.2.25's conversion
   produced, so it is engine-owned and cannot run anything — a failure here is an allocation failure. */
static bool idb_key_path_string_is_valid(JSContext *ctx, JSValueConst v)
{
    size_t len = 0;
    const char *s = JS_ToCStringLen(ctx, &len, v);
    bool ok;

    CHECK(s != NULL, "IndexedDB: §2.5's key path could not be read back as a string");
    ok = idb_key_path_is_valid(s, len);
    JS_FreeCString(ctx, s);
    return ok;
}

/* HOW MANY ENTRIES A KEY PATH LIST HAS. The list is the one §3.2.25's union built, so it is the engine's own
   Array of strings with no getters to run and no hole to skip — a malformed one is this engine disagreeing with
   itself and crashes rather than reporting. */
static uint32_t idb_key_path_list_len(JSContext *ctx, JSValueConst path)
{
    JSValue len = JS_GetPropertyStr(ctx, path, "length");
    uint32_t n = 0;
    int r;

    DCHECK(!JS_IsException(len), "reading the length of the sequence §3.2.25 built threw — it is the engine's "
                                 "own Array and has no getters to run");
    r = JS_ToUint32(ctx, &n, len);
    DCHECK(r >= 0, "the sequence §3.2.25 built had a length that is not a number");
    (void)r;
    JS_FreeValue(ctx, len);
    return n;
}

bool idb_key_path_value_is_valid(JSContext *ctx, JSValueConst path)
{
    uint32_t i, n;

    if (JS_IsString(path))
        return idb_key_path_string_is_valid(ctx, path);
    DCHECK(JS_IsArray(path),
           "§2.5's validity was asked of a key path that is neither a string nor a sequence. Its declared type "
           "is §3.2.25's `(DOMString or sequence<DOMString>)`, which answers with exactly those two — and the "
           "IDL null a member may also be handed means the store has NO key path, which is a question its "
           "caller answers before it reaches this");
    n = idb_key_path_list_len(ctx, path);
    /* "A NON-EMPTY list" — see the header for why this is the list's own rule and not the loop's. */
    if (n == 0)
        return false;
    for (i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, path, i);
        bool ok;

        DCHECK(JS_IsString(e), "the sequence §3.2.25 built held something that is not a string — §3.2.20's "
                               "create-a-sequence-from-an-iterable converts every entry to its element type, "
                               "so `['a', ['b','c']]` arrives here as `['a', 'b,c']` and is refused for the "
                               "comma rather than crossing this line as a nested list");
        ok = idb_key_path_string_is_valid(ctx, e);
        JS_FreeValue(ctx, e);
        if (!ok)
            return false;
    }
    return true;
}

bool idb_key_path_has_unknown(JSContext *ctx, JSValueConst path)
{
    uint32_t i, n;

    if (concolic_is(path)) return true;
    if (!JS_IsArray(path)) return false;
    n = idb_key_path_list_len(ctx, path);
    for (i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, path, i);
        bool unknown = concolic_is(e);

        JS_FreeValue(ctx, e);
        if (unknown) return true;
    }
    return false;
}

/* §2.5's language of valid key path strings, as the language facet names it. */
static const ConcolicLang IDB_KEY_PATH_LANG = { idb_key_path_is_valid, "a", "a..b" };

/* One string of a key path. An unknown one forks, outcome 0 valid; `real` is §2.5 run on its example. Each arm
   files its membership of §2.5's language. The string is borrowed from the converted argument the machine
   holds. */
static int idb_key_path_string_valid_run(JSContext *ctx, JSStepHdr *hdr, JSValueConst v, uint32_t *decided,
                                         uint32_t *seen, bool *pvalid)
{
    JSValue ex;
    int real = JS_OUTCOME_REAL_UNSTATED, arm = 0, r;

    if (!concolic_is(v)) {
        *pvalid = idb_key_path_string_is_valid(ctx, v);
        return 0;
    }
    if ((*seen)++ < *decided) {
        *pvalid = true;
        return 0;
    }
    ex = concolic_example_string(ctx, v);
    if (JS_IsString(ex))
        real = idb_key_path_string_is_valid(ctx, ex) ? 0 : 1;
    JS_FreeValue(ctx, ex);
    r = step_fork_run(ctx, hdr, v, "Indexed Database §2.5 valid key path", 2, real, &arm);
    if (r) return r;
    concolic_lang_file(v, &IDB_KEY_PATH_LANG, arm == 0);
    *pvalid = arm == 0;
    if (arm == 0) (*decided)++;
    return 0;
}

int idb_key_path_valid_run(JSContext *ctx, JSStepHdr *hdr, JSValueConst path, uint32_t *decided, bool *pvalid)
{
    uint32_t seen = 0, i, n;

    if (JS_IsString(path) || concolic_is(path))
        return idb_key_path_string_valid_run(ctx, hdr, path, decided, &seen, pvalid);
    DCHECK(JS_IsArray(path), "§2.5's validity was asked of a key path that is neither a string, unknown input nor "
                             "a sequence — §3.2.25's union answers with those, and the IDL null is the caller's");
    n = idb_key_path_list_len(ctx, path);
    *pvalid = n > 0;                                   /* a list is valid only when it is non-empty */
    for (i = 0; i < n && *pvalid; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, path, i);
        int r;

        DCHECK(JS_IsString(e) || concolic_is(e), "the sequence §3.2.25 built held something that is neither a "
                                                  "string nor unknown input");
        r = idb_key_path_string_valid_run(ctx, hdr, e, decided, &seen, pvalid);
        JS_FreeValue(ctx, e);
        if (r) return r;
    }
    return 0;
}

/* ---- §7.1's EVALUATE A KEY PATH ON A VALUE ------------------------------------------------------------------ */

/* ONE SEGMENT OF THE PATH against `value`. `ident` is a byte range of the key path string and NOT a C string —
   it is a slice of one, so it has no terminator and every comparison below is against its length too. */
static bool idb_segment_is(const char *ident, size_t len, const char *lit)
{
    return strlen(lit) == len && memcmp(ident, lit, len) == 0;
}

/* §7.1's "for each identifier of identifiers, jump to the appropriate step below" — ONE identifier, whose arms
 * are a CASCADE in the standard's own order. False is the algorithm's `failure`; on true `*pnext` is OWNED and
 * is the value the next identifier is resolved against.
 *
 * THE ARMS BEFORE "OTHERWISE" ARE WHY THIS IS NOT A PROPERTY READ. A String's `length`, an Array's `length`, a
 * Blob's `size` and `type` and a File's `name` and `lastModified` are read as the INTERNAL VALUES they are and
 * never through [[Get]], so a page that shadows `Blob.prototype.size` cannot change the key a record is filed
 * under, and the walk works on a primitive string, which has no [[Get]] of its own to make. The four Blob and
 * File arms are absent for the reason stated where the DCHECK that guards their absence stands. */
static bool idb_key_path_step(JSContext *ctx, JSValueConst value, const char *ident, size_t len, JSValue *pnext)
{
    JSAtom atom;
    int has;

    *pnext = JS_UNDEFINED;
    /* "If Type(value) is String, and identifier is 'length': let value be a Number equal to the NUMBER OF
       ELEMENTS in value." The elements of a JS string are UTF-16 CODE UNITS, which is not the number of bytes
       the engine holds it as — they disagree for every string with a non-ASCII character in it, and a key that
       counted bytes would file a record in the wrong place in §2.2's sorted list. So the units are counted with
       the engine's own decoder, the same one idb_key.c's code-unit comparison materialises with. */
    if (JS_IsString(value) && idb_segment_is(ident, len, "length")) {
        size_t blen = 0;
        const char *s = JS_ToCStringLen(ctx, &blen, value);

        CHECK(s != NULL, "IndexedDB: §7.1 could not read a string value's bytes");
        *pnext = JS_NewInt64(ctx, (int64_t)utf8_decode_buf16(NULL, 0, s, blen));
        JS_FreeCString(ctx, s);
        return true;
    }
    /* "If value is an Array and identifier is 'length': let value be ! ToLength(! Get(value, 'length'))." An
       Array exotic object's `length` is its own non-configurable data property, so the Get is a slot read and
       ToLength is the identity on the uint32 it holds — which is what the assertion below states. A Proxy is
       not an Array exotic object and JS_IsArray is the test that says so. */
    if (!JS_IsConcolic(value) && JS_IsArray(value) && idb_segment_is(ident, len, "length")) {
        JSValue n = JS_GetPropertyStr(ctx, value, "length");

        DCHECK(JS_IsNumber(n), "an Array's own `length` is not a number — §7.1's ToLength is the identity on "
                               "what an Array exotic object holds there, and this value is the output of "
                               "StructuredDeserialize, so nothing can have redefined it");
        *pnext = n;
        return true;
    }
    /* THE CONCOLIC ARM, first among what the standard calls "Otherwise" because a concolic IS an Object and
       every test in that arm would answer for the wrapper instead of for the unknown it stands for. The two
       steps that arm performs are HasOwnProperty and Get, and an unknown answers both the way it answers them
       everywhere else in this engine: it has any key (solver/concolic.c's exotic [[HasProperty]] states that
       rule for membership gates) and reading one yields a DERIVED concolic carrying the field path. See the
       file header for why `failure` would be the wrong answer rather than the conservative one. */
    if (concolic_is(value)) {
        atom = JS_NewAtomLen(ctx, ident, len);
        *pnext = JS_GetProperty(ctx, value, atom);
        JS_FreeAtom(ctx, atom);
        CHECK(!JS_IsException(*pnext), "IndexedDB: §7.1's read of a concolic field threw — a concolic's exotic "
                                       "[[Get]] mints a derived value and has nothing to throw with");
        return true;
    }
    /* "Otherwise: if Type(value) is not Object, return failure." */
    if (!JS_IsObject(value))
        return false;
    /* §7.1's FOUR PLATFORM-OBJECT ARMS HAVE NOTHING TO READ FROM, and that is a fact about this engine rather
       than a step skipped: a Blob cannot reach a value this walks. Every caller of §7.1 hands it the output of
       StructuredDeserialize, and this engine's serializer is quickjs's own writer, which refuses an object of a
       host class outright ("unsupported object class", re-reported by core/structured_clone.c as §2.7's
       DataCloneError) — so `store.put(new Blob([...]))` throws at the CLONE and never arrives. The arms are
       "value is a Blob and identifier is size / type" and "value is a File and identifier is name /
       lastModified", each an internal value core/file/blob.h already exposes, and they land in this cascade
       with HTML §2.7's Blob serialization steps. This asserts that rather than answering `failure` for a Blob,
       which is what the arm below would silently do — `size` is an accessor on the prototype, so the own-slot
       read misses it and the record would go missing instead of being filed under its length. */
    DCHECK(!blob_is(value), "Indexed Database §7.1's Blob and File arms are not built, and a Blob has reached "
                            "the walk — so HTML §2.7's Blob serialization steps now exist and the four arms "
                            "they were waiting for are owed: `size` and `type` for a Blob, `name` and "
                            "`lastModified` for a File, each read as the internal value blob.h exposes and "
                            "never through [[Get]]");
    /* "Let hop be ! HasOwnProperty(value, identifier). If hop is false, return failure. Let value be
       ! Get(value, identifier)." ONE slot read answers both, and it is a SLOT read and not an operation because
       of the standard's own note: this algorithm only ever runs on the output of StructuredDeserialize and only
       accesses own properties, so neither a Proxy nor an accessor is reachable — which is exactly the pair
       JS_GetOwnSlot asserts, so the note is enforced at the read rather than restated as a comment. */
    atom = JS_NewAtomLen(ctx, ident, len);
    has = JS_GetOwnSlot(ctx, pnext, value, atom);
    JS_FreeAtom(ctx, atom);
    CHECK(has >= 0, "IndexedDB: §7.1's own-property read threw — the value is the output of "
                    "StructuredDeserialize and holds nothing that can run");
    if (has == 0)
        return false;
    /* "If value is undefined, return failure." An own property holding `undefined` is not a key and is not an
       address to keep walking from, which is the same answer as an absent one and a DIFFERENT statement. */
    if (JS_IsUndefined(*pnext))
        return false;
    return true;
}

static bool idb_key_path_evaluate(JSContext *ctx, JSValueConst value, JSValueConst key_path, JSValue *pout);

/* §7.1's STRING ARM: "if keyPath is the empty string, return value ... let identifiers be the result of
   STRICTLY SPLITTING keyPath on U+002E FULL STOP", then one step per identifier.
   The split is performed IN PLACE. Infra's strictly split produces the tokens between the separators including
   empty ones, and §2.5's validity has already refused every path that would produce an empty one — a leading
   period, a trailing period, and two periods in a row — which is the assertion in the loop. */
static bool idb_key_path_evaluate_string(JSContext *ctx, JSValueConst value, JSValueConst key_path, JSValue *pout)
{
    size_t len = 0, i = 0;
    const char *path = JS_ToCStringLen(ctx, &len, key_path);
    JSValue cur;

    CHECK(path != NULL, "IndexedDB: §7.1 could not read a key path back as a string");
    /* "If keyPath is the empty string, return value and skip the remaining steps." It is stated BEFORE the
       split because the split of "" is one EMPTY identifier and not none, so a walk that reached it would look
       for a property named "" instead of answering with the value itself. WPT's keypath.any.js is the case:
       "[''] uses value as [key]". */
    if (len == 0) {
        JS_FreeCString(ctx, path);
        *pout = JS_DupValue(ctx, value);
        return true;
    }
    cur = JS_DupValue(ctx, value);
    while (i < len) {
        const char *seg = path + i;
        size_t n = 0;
        JSValue next;

        while (i + n < len && seg[n] != '.')
            n++;
        i += n + 1;   /* past the separator; on the last segment this passes `len` and ends the walk */
        DCHECK(n > 0, "§7.1 split a key path into an EMPTY identifier — §2.5's validity refuses a leading "
                      "period, a trailing period and an empty segment, and idb_key_path_precondition asserts "
                      "at both of §7.1's entries that every path reaching this walk passed it");
        if (!idb_key_path_step(ctx, cur, seg, n, &next)) {
            JS_FreeValue(ctx, cur);
            JS_FreeCString(ctx, path);
            return false;
        }
        JS_FreeValue(ctx, cur);
        cur = next;
    }
    JS_FreeCString(ctx, path);
    *pout = cur;
    return true;
}

/* §7.1's LIST ARM, its steps 1.1 to 1.3.7 unelided: "Let result be a new Array object created as if by the
   expression []. Let i be 0. For each item of keyPath: Let key be the result of recursively evaluating a key
   path on a value with item and value. Assert: key is not an abrupt completion. If key is failure, abort the
   overall algorithm and return failure. Let p be ! ToString(i). Let status be CreateDataProperty(result, p,
   key). Assert: status is true. Increase i by 1."
   The whole point of the arm is the abort: a compound key is the tuple of ALL its parts, so a value missing one
   of them has no key at all — not a shorter one, and not one with a hole.
   BOTH OF THE STANDARD'S ASSERTIONS ARE MADE, AND ONE OF THEM IS NOT MADE HERE. Step 1.3.2's `key is not an
   abrupt completion` is discharged at the READS rather than at this loop: `idb_key_path_evaluate` answers in a
   bool, so there is no third channel an abrupt completion could arrive in, and every operation under it that
   could throw is a CHECK at the throwing call itself. Step 1.3.6's `status is true` has nowhere lower to go and
   is made below. The unelided quotation above is why that gap was visible at all: the sentence this comment
   used to carry dropped 1.3.2 without a mark and read as the standard's whole loop. */
static bool idb_key_path_evaluate_list(JSContext *ctx, JSValueConst value, JSValueConst key_path, JSValue *pout)
{
    JSValue result = JS_NewArray(ctx);
    uint32_t i, n = idb_key_path_list_len(ctx, key_path);

    CHECK(!JS_IsException(result), "IndexedDB: §7.1's list arm could not allocate its Array");
    DCHECK(n > 0, "§7.1 was asked to evaluate an EMPTY list key path — §2.5's last bullet is a NON-EMPTY list "
                  "and §4.4's createObjectStore reports the empty one as a SyntaxError before a store exists");
    for (i = 0; i < n; i++) {
        JSValue item = JS_GetPropertyUint32(ctx, key_path, i), key;
        bool ok;
        int status;

        /* "This will only ever 'recurse' one level since key path sequences can't ever be nested" — the
           standard's own note, asserted rather than repeated: §3.2.20's sequence conversion has already
           ToString'd every entry, so a nested list arrives as a string with a comma in it and §2.5 refused it
           at createObjectStore. The recursion below therefore always takes the string arm. */
        DCHECK(JS_IsString(item), "§7.1's list arm holds something that is not a string — a key path sequence "
                                  "cannot nest, which is what makes this recursion exactly one level deep");
        ok = idb_key_path_evaluate(ctx, value, item, &key);
        JS_FreeValue(ctx, item);
        if (!ok) {
            JS_FreeValue(ctx, result);
            return false;
        }
        /* STEPS 1.3.4-1.3.6. CreateDataProperty and not [[Set]]: an index accessor a page put on
           Array.prototype would otherwise swallow the entry, and the assembled key would be missing a part
           nothing reported. THE STATUS IS THE THING THAT REPORTS IT, so it is read and not discarded — a
           discarded status leaves that whole sentence unenforced, which is the shape of the defect it names.
           IT IS TWO FACTS AND NOT ONE, so it is two predicates over the one bit rather than a single
           `status == 1` that would be decided by the stricter of them and silently charge the other. The
           define answers -1 when it THREW, which is an allocation failure and is fatal in release: the key is
           truncated AND a pending exception rides out past this function's `return true` into a caller that
           was told the walk succeeded. It answers 0 when it was REFUSED, which cannot happen to a fresh
           extensible Array step 1.1 made three lines up and so is this engine disagreeing with itself. Either
           way the record reaches §2.2's sorted list under a key SHORTER than its key path — a truncated
           compound key no later read can tell from a key the value genuinely had. */
        status = JS_DefinePropertyValueUint32(ctx, result, i, key, JS_PROP_C_W_E);
        CHECK(status >= 0, "IndexedDB: §7.1 step 1.3.5's CreateDataProperty THREW while writing a part of a "
                           "compound key into the Array step 1.1 created — an allocation failure, which leaves "
                           "the key short and an exception pending on a walk that reports success");
        DCHECK(status == 1, "IndexedDB: §7.1 step 1.3.6's `Assert: status is true` does not hold — the define "
                            "was REFUSED on the Array step 1.1 created three lines up, which this engine made "
                            "and no page has reached, so nothing can have made it non-extensible");
    }
    *pout = result;
    return true;
}

static bool idb_key_path_evaluate(JSContext *ctx, JSValueConst value, JSValueConst key_path, JSValue *pout)
{
    *pout = JS_UNDEFINED;
    if (idb_key_path_has_unknown(ctx, key_path))
        return false;   /* the release arm beneath idb_key_path_precondition's DFAIL: the walk's failure */
    if (JS_IsArray(key_path))
        return idb_key_path_evaluate_list(ctx, value, key_path, pout);
    DCHECK(JS_IsString(key_path),
           "§7.1 was asked to evaluate a key path that is neither a string nor a list of strings — §2.2 stores "
           "the value §3.2.25's union answered with, and a store with NO key path is a question §4.5's `put` "
           "answers before it reaches this");
    return idb_key_path_evaluate_string(ctx, value, key_path, pout);
}

/* ---- §7.1's EXTRACT A KEY FROM A VALUE USING A KEY PATH ----------------------------------------------------- */

/* THE PRECONDITION BOTH ENTRIES ASSERT, and it is asserted rather than tested because §2.5's validity is what
   §4.4's createObjectStore already reported a SyntaxError for. */
static void idb_key_path_precondition(JSContext *ctx, JSValueConst key_path)
{
    if (idb_key_path_has_unknown(ctx, key_path)) {
        DFAIL("Indexed Database §7.1's or §7.2's C entry was asked to walk a key path holding unknown input. "
              "Every member reaches these through a step machine's stage (idb_key_path_walk_start and "
              "idb_key_path_inject_run), which can fork over the path; route the caller onto one");
        return;
    }
    DCHECK(idb_key_path_value_is_valid(ctx, key_path),
           "§7.1 was asked to walk a key path §2.5 does not accept. Every key path in this engine reaches a "
           "store through §4.4's createObjectStore, which reports an invalid one as a SyntaxError, and the walk "
           "splits exactly the segments that validity accepts — so a path arriving here that would not pass it "
           "is a member that stored one without asking");
    (void)ctx; (void)key_path;
}

/* §7.1's STEPS 4-5 over §7.4's answer: "if key is 'invalid value' or 'invalid type', return invalid. Return
   key." The two invalid answers are exactly where this algorithm collapses them, which is why idb_key.h keeps
   them apart up to here and not past it. `key` is CONSUMED (it is JS_UNDEFINED on either refusal). */
static IdbKeyPathResult idb_key_path_answer(IdbKeyResult k, JSValue key, JSValue *pkey)
{
    if (k != IDB_KEY_OK) {
        DCHECK(JS_IsUndefined(key), "§7.4 answered `invalid` and left a key behind");
        *pkey = JS_UNDEFINED;
        return IDB_KEY_PATH_INVALID;   /* STEP 4 */
    }
    *pkey = key;
    return IDB_KEY_PATH_KEY;           /* STEP 5 */
}

IdbKeyPathResult idb_key_path_extract(JSContext *ctx, JSValueConst value, JSValueConst key_path, JSValue *pkey)
{
    JSValue r, key = JS_UNDEFINED;
    IdbKeyResult k;

    *pkey = JS_UNDEFINED;
    idb_key_path_precondition(ctx, key_path);
    /* "Let r be the result of evaluating a key path on a value with value and keyPath. Rethrow any exceptions.
       If r is failure, return failure." */
    if (!idb_key_path_evaluate(ctx, value, key_path, &r))
        return IDB_KEY_PATH_FAILURE;
    k = idb_key_convert(ctx, r, &key);   /* STEP 3, whose ARRAY arm crashes at that C entry */
    JS_FreeValue(ctx, r);
    return idb_key_path_answer(k, key, pkey);
}

/* The members one level of §7.1's walk can name, as [path, member] pairs: a String member's `length` (§7.1's
   first arm) and an Object member's own string-keyed properties whose names are identifiers (its "Otherwise"
   arm reads own properties only, and §2.5 admits no other name). `path` is the level's own path ("" at the
   value), and `member` is a StructuredDeserialize output, so the reads run no page code. A new Array (owned),
   in property order. */
static JSValue idb_kp_children(JSContext *ctx, JSValueConst path, JSValueConst member)
{
    JSValue out = JS_NewArray(ctx);
    const char *p = JS_ToCString(ctx, path);
    JSPropertyEnum *keys = NULL;
    uint32_t count = 0, i, n = 0;

    CHECK(!JS_IsException(out) && p != NULL, "IndexedDB: OOM listing a key path level's members");
    if (JS_IsString(member)) {
        JSValue pair = JS_NewArray(ctx), len;
        char *joined = malloc(strlen(p) + sizeof ".length");
        bool ok = idb_key_path_step(ctx, member, "length", 6, &len);   /* §7.1's String arm */

        CHECK(joined != NULL, "IndexedDB: OOM composing a candidate key path");
        DCHECK(ok, "§7.1's String `length` arm answered failure");
        sprintf(joined, "%s%slength", p, *p ? "." : "");
        JS_DefinePropertyValueUint32(ctx, pair, 0, JS_NewString(ctx, joined), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, pair, 1, len, JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, out, n++, pair, JS_PROP_C_W_E);
        free(joined);
    } else if (JS_IsObject(member)) {
        CHECK(JS_GetOwnPropertyNames(ctx, &keys, &count, member, JS_GPN_STRING_MASK) == 0,
              "IndexedDB: a StructuredDeserialize output's own properties could not be enumerated");
        for (i = 0; i < count; i++) {
            const char *k = JS_AtomToCString(ctx, keys[i].atom);

            CHECK(k != NULL, "IndexedDB: OOM reading a property name");
            if (*k && !strchr(k, '.') && idb_key_path_is_valid(k, strlen(k))) {
                JSValue pair = JS_NewArray(ctx);
                char *joined = malloc(strlen(p) + strlen(k) + 2);

                CHECK(joined != NULL, "IndexedDB: OOM composing a candidate key path");
                sprintf(joined, "%s%s%s", p, *p ? "." : "", k);
                JS_DefinePropertyValueUint32(ctx, pair, 0, JS_NewString(ctx, joined), JS_PROP_C_W_E);
                JS_DefinePropertyValueUint32(ctx, pair, 1, JS_GetProperty(ctx, member, keys[i].atom), JS_PROP_C_W_E);
                JS_DefinePropertyValueUint32(ctx, out, n++, pair, JS_PROP_C_W_E);
                free(joined);
            }
            JS_FreeCString(ctx, k);
        }
        for (i = 0; i < count; i++) JS_FreeAtom(ctx, keys[i].atom);
        js_free(ctx, keys);
    }
    JS_FreeCString(ctx, p);
    return out;
}

/* ONE UNKNOWN KEY PATH STRING `unknown`, against `value`, one level of §7.1's split at a time: the path is "" or
   begins with one of the level's members, so the worlds at each level are, per member path c, "the path is c"
   (it names that member) and "the path begins with c and a full stop" (it names something below it), and the
   world past the level's last member, where it names no member and §7.1 answers failure. Both questions are
   the predicates a page's own `===` and `startsWith` mint over the path, so the two are one constraint entry.
   *pc receives the resolved path (owned) or JS_NULL for the failure world. Returns 0, or a step code the
   caller returns. */
static int idb_kp_resolve_one(JSContext *ctx, JSStepHdr *hdr, IdbKeyWalk *w, JSValueConst value,
                              JSValueConst unknown, JSValue *pc)
{
    static const char *const OP = "Indexed Database §7.1 evaluate a key path on a value (the key path names "
                                  "this member of value, or a member below it)";
    int r, arm;

    if (w->kp_phase == 0) {
        JSValue root = JS_NewString(ctx, "");

        w->kp_queue = idb_kp_children(ctx, root, value);
        w->kp_pred = JS_UNINITIALIZED;
        w->kp_cand = 0;
        w->kp_sub = 0;
        w->kp_phase = 1;                                   /* "the key path is the empty string" is asked first */
        JS_FreeValue(ctx, root);
    }
    for (;;) {
        JSValue pair = JS_UNDEFINED, path, member;

        if (w->kp_phase == 1) {
            path = JS_NewString(ctx, "");
        } else {
            if (w->kp_cand >= idb_key_path_list_len(ctx, w->kp_queue)) {
                *pc = JS_NULL;                             /* past the level's last member: no member is named */
                break;
            }
            pair = JS_GetPropertyUint32(ctx, w->kp_queue, w->kp_cand);
            path = JS_GetPropertyUint32(ctx, pair, 0);
        }
        if (JS_IsUninitialized(w->kp_pred)) {
            if (w->kp_sub == 0) {
                w->kp_pred = concolic_strict_equal(ctx, unknown, path);
            } else {
                const char *ps = JS_ToCString(ctx, path);
                char *buf = ps ? malloc(strlen(ps) + 2) : NULL;
                JSValue dotted;

                CHECK(buf != NULL, "IndexedDB: OOM composing a key path prefix");
                sprintf(buf, "%s.", ps);
                JS_FreeCString(ctx, ps);
                dotted = JS_NewString(ctx, buf);
                free(buf);
                CHECK(!JS_IsException(dotted), "IndexedDB: OOM composing a key path prefix");
                w->kp_pred = concolic_starts_with(ctx, unknown, dotted);
                JS_FreeValue(ctx, dotted);
            }
        }
        r = step_tobool_run(ctx, hdr, w->kp_pred, OP, &arm);
        if (r) {
            JS_FreeValue(ctx, path);
            JS_FreeValue(ctx, pair);
            return r;
        }
        JS_FreeValue(ctx, w->kp_pred);
        w->kp_pred = JS_UNINITIALIZED;
        if (w->kp_sub == 0 && arm) {                       /* the key path is this member's path */
            *pc = path;
            JS_FreeValue(ctx, pair);
            break;
        }
        if (w->kp_phase == 1) {                            /* not "": walk the value's own members */
            w->kp_phase = 2;
        } else if (w->kp_sub == 0) {
            w->kp_sub = 1;                                 /* not this member: below it, or a later one */
        } else if (arm) {                                  /* below this member: its members are the next level */
            member = JS_GetPropertyUint32(ctx, pair, 1);
            JS_FreeValue(ctx, w->kp_queue);
            w->kp_queue = idb_kp_children(ctx, path, member);
            JS_FreeValue(ctx, member);
            w->kp_cand = 0;
            w->kp_sub = 0;
        } else {
            w->kp_cand++;
            w->kp_sub = 0;
        }
        JS_FreeValue(ctx, path);
        JS_FreeValue(ctx, pair);
    }
    JS_FreeValue(ctx, w->kp_queue);
    w->kp_queue = JS_UNDEFINED;
    w->kp_pred = JS_UNDEFINED;
    w->kp_cand = 0;
    w->kp_sub = 0;
    w->kp_phase = 0;
    return 0;
}

/* A key path holding unknown input, made concrete in this flow: each unknown string resolved against `value`
   (idb_kp_resolve_one), a list's entries in order. *ppath receives the concrete key path (owned) or JS_NULL
   where one entry names no member, which is §7.1's failure. Returns 0, or a step code the caller returns. */
static int idb_key_path_resolve_run(JSContext *ctx, JSStepHdr *hdr, IdbKeyWalk *w, JSValueConst value,
                                    JSValueConst key_path, JSValue *ppath)
{
    uint32_t n;
    int r;

    if (concolic_is(key_path))
        return idb_kp_resolve_one(ctx, hdr, w, value, key_path, ppath);
    DCHECK(JS_IsArray(key_path), "§7.1 resolved a key path holding unknown input that is neither unknown itself "
                                 "nor a list — idb_key_path_has_unknown answers false for a plain string");
    if (w->kp_item == 0 && w->kp_phase == 0) w->kp_list = JS_NewArray(ctx);
    n = idb_key_path_list_len(ctx, key_path);
    for (; w->kp_item < n; w->kp_item++) {
        JSValue e = JS_GetPropertyUint32(ctx, key_path, w->kp_item), c = JS_UNDEFINED;

        if (concolic_is(e)) {
            r = idb_kp_resolve_one(ctx, hdr, w, value, e, &c);
            JS_FreeValue(ctx, e);
            if (r) return r;
            if (JS_IsNull(c)) break;
        } else {
            c = e;
        }
        JS_DefinePropertyValueUint32(ctx, w->kp_list, w->kp_item, c, JS_PROP_C_W_E);
    }
    *ppath = w->kp_item < n ? JS_NULL : w->kp_list;
    if (w->kp_item < n) JS_FreeValue(ctx, w->kp_list);
    w->kp_list = JS_UNDEFINED;
    w->kp_item = 0;
    return 0;
}

int idb_key_path_walk_start(JSContext *ctx, JSStepHdr *hdr, IdbKeyWalk *w, IdbKeyPathResult *pres,
                            JSValueConst value, JSValueConst key_path, bool multi_entry, int base, int after)
{
    JSValue r, resolved = JS_UNDEFINED;
    bool ok;

    if (idb_key_path_has_unknown(ctx, key_path)) {
        int rc = idb_key_path_resolve_run(ctx, hdr, w, value, key_path, &resolved);

        if (rc) return rc;   /* a fork over which member the key path names; the caller's stage re-enters */
        if (JS_IsNull(resolved)) {
            *pres = IDB_KEY_PATH_FAILURE;   /* the key path names no member of value */
            hdr->stage = (uint16_t)after;
            return 0;
        }
        key_path = resolved;
    }
    idb_key_path_precondition(ctx, key_path);
    ok = idb_key_path_evaluate(ctx, value, key_path, &r);    /* STEPS 1-2 */
    JS_FreeValue(ctx, resolved);
    if (!ok) {
        *pres = IDB_KEY_PATH_FAILURE;
        hdr->stage = (uint16_t)after;
        return 0;
    }
    /* THE CONVERSION IS WHAT ANSWERS FROM HERE, which is what this records: `failure` is the one answer the walk
       cannot report, because on that arm it was never begun. STEP 3 picks its conversion by the flag. */
    *pres = IDB_KEY_PATH_KEY;
    if (multi_entry)
        idb_key_walk_start_multi_entry(ctx, hdr, w, r, base, after);   /* STEP 3, multiEntry */
    else
        idb_key_walk_start(ctx, hdr, w, r, base, after);               /* STEP 3 */
    JS_FreeValue(ctx, r);
    return 0;
}

IdbKeyPathResult idb_key_path_walk_take(JSContext *ctx, IdbKeyWalk *w, IdbKeyPathResult res, JSValue *pkey)
{
    JSValue key = JS_UNDEFINED;
    IdbKeyResult k;

    *pkey = JS_UNDEFINED;
    if (res == IDB_KEY_PATH_FAILURE)
        return IDB_KEY_PATH_FAILURE;   /* STEP 2, recorded by `start` */
    DCHECK(res == IDB_KEY_PATH_KEY, "§7.1's answer was taken with a `res` its own start never wrote — the two "
                                    "states start records are `failure` and \"the conversion decides\", and "
                                    "`invalid` is not one of them: it is what step 4 answers HERE");
    /* SEQUENCED, and not one nested call: C leaves argument evaluation order unspecified, so `key` read as an
       argument beside the call that WRITES it can be the stale undefined — which loses the key and leaks it. */
    k = idb_key_walk_result(ctx, w, &key);
    return idb_key_path_answer(k, key, pkey);
}

/* ---- §7.2's INJECT A KEY INTO A VALUE -----------------------------------------------------------------------
 *
 * §7.2's OWN NOTE IS WHY BOTH ALGORITHMS BELOW TAKE A STRING and not §2.5's union: "the key paths used in this
 * section are always strings and never sequences, since it is not possible to create a object store which has a
 * key generator and also has a key path that is a sequence." §4.4's `createObjectStore` is what makes that true
 * — it reports an "InvalidAccessError" for `autoIncrement` with a sequence OR with the empty string — so it is
 * ASSERTED here rather than tested, and the empty string is asserted with it because these steps remove the LAST
 * identifier and the empty path has none to remove.
 *
 * NEITHER RUNS THE PAGE'S CODE, which is why both are plain C entries where §7.1's extract has a walk beside it.
 * §7.1's step 3 is §7.4, whose array arm is the page's own index accessors; §7.2 converts no page value at all —
 * it reads OWN SLOTS of a StructuredDeserialize output, and the key it injects goes through §7.3, which is a C
 * walk over key records this engine built.
 *
 * THE READS AND THE WRITES BOTH BYPASS THE PROTOTYPE CHAIN, and that is the behaviour rather than an
 * optimisation. WPT's bindings-inject-values-bypass puts `a` on Object.prototype and a SETTER on `id`, and
 * asserts the stored value ends up with OWN properties and that the setter never fires: the standard says
 * `! HasOwnProperty` and `CreateDataProperty`, which are an own-slot read and a [[DefineOwnProperty]], so both
 * hold by construction here and there is nothing for a page to intercept.
 *
 * §7.2 HOLDS TWO ALGORITHMS, SO A BARE STEP NUMBER NAMES NOTHING — the convention is stated once here rather
 * than re-derived at each site. A `STEP n` in `idb_key_path_can_inject` is a step of §7.2's "check that a key
 * could be injected into a value", whose top-level list is FIVE steps; a `STEP n` in `idb_key_path_inject` is a
 * step of §7.2's "inject a key into a value using a key path", whose top-level list is EIGHT: 1 strictly split,
 * 2 assert the identifiers are not empty, 3 take and remove `last`, 4 the walk over what remains, 5 "Assert:
 * value is an Object or an Array", 6 convert the key to a value, 7 the CreateDataProperty of it, 8 "Assert:
 * status is true".
 * BOTH COUNTS TRACK LIST DEPTH: step 4 of each is ONE step that HOLDS a nested list, so counting its sub-items
 * as peers promotes them and renumbers everything after. Step 5 of the inject is the step a reader walks past,
 * because this file makes it as a precondition of the write below it rather than as a numbered action — count
 * the standard's top-level list items, never this file's statements, or 6, 7 and 8 all read one too low. */

/* §7.2's SPLIT AND ITS NEXT STEP AT ONCE — "let identifiers be the result of strictly splitting keyPath on
   U+002E FULL STOP", then "remove the last item of identifiers" / "let last be the last item of identifiers and
   remove it from the list". This cursor IS that pair: it answers each identifier BUT THE LAST, in order, so a
   caller's loop is the standard's "for each remaining identifier", and it leaves `*pi` ON the last one, which is
   `last`. The split is in place over §2.5's own segments, exactly as §7.1's walk splits them. */
static bool idb_path_next_before_last(const char *path, size_t len, size_t *pi, const char **pseg, size_t *pn)
{
    const char *seg = path + *pi;
    size_t n = 0;

    while (*pi + n < len && seg[n] != '.')
        n++;
    if (*pi + n >= len)
        return false;   /* this identifier is `last`: removed from the list, never walked */
    DCHECK(n > 0, "§7.2 split a key path into an EMPTY identifier — §2.5's validity refuses a leading period, a "
                  "trailing period and an empty segment, and idb_key_path_precondition asserts that every path "
                  "reaching these steps passed it");
    *pseg = seg;
    *pn = n;
    *pi += n + 1;   /* past the separator */
    return true;
}

/* §7.2's NOTE, ASSERTED, AND THE STRING READ BACK WITH IT — one function because the note is what makes reading
   the key path as a plain string legitimate at all. */
static const char *idb_inject_path(JSContext *ctx, JSValueConst key_path, size_t *plen)
{
    const char *path;

    DCHECK(JS_IsString(key_path),
           "IndexedDB §7.2 was given a SEQUENCE key path. Its own note is that this cannot happen — \"it is "
           "not possible to create a object store which has a key generator and also has a key path that is "
           "a sequence\" — "
           "and §4.4's createObjectStore is what makes it true, reporting an \"InvalidAccessError\" for "
           "autoIncrement with one before the store exists");
    idb_key_path_precondition(ctx, key_path);
    path = JS_ToCStringLen(ctx, plen, key_path);
    CHECK(path != NULL, "IndexedDB: §7.2 could not read a key path back as a string");
    DCHECK(*plen > 0, "§7.2 was given the EMPTY key path, which names the value ITSELF and therefore has no "
                      "last identifier to remove — §4.4's createObjectStore reports autoIncrement with one as "
                      "an \"InvalidAccessError\", for exactly this reason");
    return path;
}

/* THE ONE VALUE THESE STEPS CANNOT MEET, asserted at every level of both walks. §7.1's concolic arm never
   answers `failure` — an unknown HAS any own property and reading one mints a derived unknown — so a walk that
   met a concolic ran to the end and produced a key, and neither of these algorithms is reached: the check is
   §4.5 step 11.4.2, which sits under "otherwise (kpk is FAILURE)", and the inject is §6.1 step 1.1.3, which runs
   only where that check passed. A concolic here means §7.1's arm changed or a third caller arrived, and the
   honest answer for it — whether a generated key can be written into an unknown — is a FORK rather than either
   of these two answers. */
static void idb_inject_not_concolic(JSContext *ctx, JSValueConst value)
{
    DCHECK(!concolic_is(value),
           "Indexed Database §7.2 reached a CONCOLIC on the way to the identifier it writes. It cannot: §7.1's "
           "concolic arm answers HasOwnProperty with true and Get with a derived concolic, so a key path that "
           "meets one never answers `failure` — and `failure` is the only arm from which §4.5 step 11.4.2's "
           "check and §6.1 step 1.1.3's inject are reached. Building the fork this needs comes before routing "
           "an unknown here");
    (void)ctx; (void)value;
}

/* The truth this flow decided for `pred` (a predicate value, or the Boolean a determined operand answers), or -1
   when it decided nothing. Consumes `pred`. */
static int idb_kp_truth(JSContext *ctx, JSValue pred)
{
    int t;

    if (JS_IsBool(pred)) {
        t = JS_ToBool(ctx, pred);
    } else {
        t = concolic_value_truth(concolic_branch_ident_c(pred));
        if (t >= 0 && concolic_branch_neg(pred)) t = !t;
    }
    JS_FreeValue(ctx, pred);
    return t;
}

/* §7.2's walk over the leading identifiers of an unknown key path `unknown`, in the world where §7.1 decided it
   names no member of `value`: the questions idb_kp_resolve_one asked, read back rather than asked, descending
   through each member the path begins with. *pm (owned) is the deepest member it names and *pdepth how many
   identifiers name it; *pprefix (owned, when asked for) is their path. A question this flow never decided means
   §7.1's walk did not run over this pair. */
static void idb_kp_stop(JSContext *ctx, JSValueConst value, JSValueConst unknown, JSValue *pm, uint32_t *pdepth,
                        JSValue *pprefix)
{
    JSValue cur = JS_DupValue(ctx, value), root = JS_NewString(ctx, ""), level, prefix = JS_NewString(ctx, "");
    uint32_t depth = 0;

    level = idb_kp_children(ctx, root, value);
    JS_FreeValue(ctx, root);
    for (;;) {
        uint32_t i, n = idb_key_path_list_len(ctx, level);
        JSValue next_level = JS_UNDEFINED;

        for (i = 0; i < n && JS_IsUndefined(next_level); i++) {
            JSValue pair = JS_GetPropertyUint32(ctx, level, i), path = JS_GetPropertyUint32(ctx, pair, 0);
            const char *ps = JS_ToCString(ctx, path);
            char *buf = ps ? malloc(strlen(ps) + 2) : NULL;
            JSValue dotted;
            int eq, below;

            CHECK(buf != NULL, "IndexedDB: OOM composing a key path prefix");
            sprintf(buf, "%s.", ps);
            JS_FreeCString(ctx, ps);
            dotted = JS_NewString(ctx, buf);
            free(buf);
            eq = idb_kp_truth(ctx, concolic_strict_equal(ctx, unknown, path));
            below = idb_kp_truth(ctx, concolic_starts_with(ctx, unknown, dotted));
            JS_FreeValue(ctx, dotted);
            DCHECK(eq == 0 && below >= 0,
                   "§7.2 walked an unknown key path over a value §7.1's resolution did not decide it names no "
                   "member of: the key path equals a member path here, or this flow never asked whether it "
                   "begins with one — §4.5 step 11.4 reaches §7.2 only on §7.1's failure arm over this pair");
            if (below == 1) {
                JSValue member = JS_GetPropertyUint32(ctx, pair, 1);

                next_level = idb_kp_children(ctx, path, member);
                JS_FreeValue(ctx, cur);
                cur = member;
                JS_FreeValue(ctx, prefix);
                prefix = JS_DupValue(ctx, path);
                depth++;
            }
            JS_FreeValue(ctx, path);
            JS_FreeValue(ctx, pair);
        }
        JS_FreeValue(ctx, level);
        if (JS_IsUndefined(next_level)) break;
        level = next_level;
    }
    *pm = cur;
    *pdepth = depth;
    if (pprefix) *pprefix = prefix;
    else JS_FreeValue(ctx, prefix);
}

bool idb_key_path_can_inject(JSContext *ctx, JSValueConst value, JSValueConst key_path)
{
    size_t len = 0, i = 0, n = 0;
    const char *path, *seg = NULL;
    JSValue cur;
    bool answer;

    /* An unknown key path: steps 4-5's walk ends at the deepest member the path names, since every identifier
       past it is one that member does not hold (step 4.3, "return true") or the last (step 5); either way the
       answer is whether that member is an Object or an Array. */
    if (concolic_is(key_path)) {
        JSValue m;
        uint32_t depth;

        idb_kp_stop(ctx, value, key_path, &m, &depth, NULL);
        answer = JS_IsObject(m);
        JS_FreeValue(ctx, m);
        return answer;
    }
    path = idb_inject_path(ctx, key_path, &len);
    cur = JS_DupValue(ctx, value);

    /* STEPS 1-3 are the cursor: split, assert non-empty, remove the last item. */
    while (idb_path_next_before_last(path, len, &i, &seg, &n)) {   /* STEP 4 */
        JSValue next;
        JSAtom atom;
        int has;

        /* "If value is not an Object or an Array, return false." */
        if (!JS_IsObject(cur)) {                                   /* STEP 4.1 */
            answer = false;
            goto out;
        }
        idb_inject_not_concolic(ctx, cur);
        /* "Let hop be ! HasOwnProperty(value, identifier)" and "let value be ! Get(value, identifier)" — ONE
           slot read answers both, for §7.1's reason: this algorithm runs only on the output of
           StructuredDeserialize and accesses only own properties, which JS_GetOwnSlot asserts at the read. */
        atom = JS_NewAtomLen(ctx, seg, n);
        has = JS_GetOwnSlot(ctx, &next, cur, atom);                /* STEPS 4.2, 4.4 */
        JS_FreeAtom(ctx, atom);
        CHECK(has >= 0, "IndexedDB: §7.2's own-property read threw — the value is the output of "
                        "StructuredDeserialize and holds nothing that can run");
        JS_FreeValue(ctx, cur);
        cur = next;                                                /* JS_UNDEFINED when hop is false */
        if (has == 0) {                                            /* STEP 4.3 — "if hop is false, return true" */
            answer = true;
            goto out;
        }
    }
    /* "Return true if value is an Object or an Array, or false otherwise." A single-identifier key path removes
       its only item at step 3 and walks nothing, so THIS is the whole of the answer for `store.put(123)` with
       the key path "id": 123 is not an Object, and §4.5 step 11.4.2 reports the "DataError". */
    answer = JS_IsObject(cur);                                     /* STEP 5 */
out:
    JS_FreeValue(ctx, cur);
    JS_FreeCString(ctx, path);
    return answer;
}

void idb_key_path_inject(JSContext *ctx, JSValueConst value, JSValueConst key, JSValueConst key_path)
{
    size_t len = 0, i = 0, n = 0;
    const char *path = idb_inject_path(ctx, key_path, &len), *seg = NULL;
    JSValue cur = JS_DupValue(ctx, value), key_value;
    JSAtom atom;
    int status;

    while (idb_path_next_before_last(path, len, &i, &seg, &n)) {   /* STEP 4 */
        JSValue next;
        int has;

        /* "Assert: value is an Object or an Array." It is an ASSERTION and not a refusal because §4.5 step
           11.4.2 has already run the check above over this same value and this same key path and it answered
           true — which is the standard's own note here, and is why the two algorithms are one file. */
        DCHECK(JS_IsObject(cur),                                   /* STEP 4.1 */
               "IndexedDB §7.2's inject reached a value that is not an Object at an identifier of the key "
               "path. \"Check that a key could be injected into a value\" answered TRUE for this pair at §4.5 "
               "step 11.4.2, "
               "so either it was never run or it was run against a DIFFERENT value than the one §6.1 step "
               "1.1.3 handed this — and §4.5 step 10's clone is the only value either may see");
        idb_inject_not_concolic(ctx, cur);
        atom = JS_NewAtomLen(ctx, seg, n);
        has = JS_GetOwnSlot(ctx, &next, cur, atom);                /* STEPS 4.2, 4.4 */
        CHECK(has >= 0, "IndexedDB: §7.2's own-property read threw — the value is the output of "
                        "StructuredDeserialize and holds nothing that can run");
        if (has == 0) {                                            /* STEP 4.3 */
            /* STEPS 4.3.1-4.3.3. "Let o be a new Object created as if by the expression ({}). Let status be
               CreateDataProperty(value, identifier, o). Assert: status is true." A DEFINE, so the `a` a page
               left on Object.prototype is neither read nor written — WPT's bindings-inject-values-bypass.
               THE STATUS IS TWO FACTS AND NOT ONE, exactly as it is in §7.1's list arm above, so it is two
               predicates over the one bit: a single `status == 1` is decided by the STRICTER of them and
               charges the other to nothing, which is what a discarded status then hides.
               -1 is THREW — an allocation failure inside the define, and it is fatal in RELEASE because this
               algorithm returns `void` and has no channel to report anything: the object §7.2 step 4.3.1 made
               never reaches `value`, `cur` walks on into an object reachable from nothing, §7.2 step 7 writes
               the generated key THERE, and §4.5 stores a record whose in-line key path resolves to NOTHING while a
               pending exception rides out into a caller that was told the inject happened. A record with no
               key at the address its own key path names is not a shorter answer, it is a WRONG one, and no
               later read can tell it from a value the page genuinely stored.
               0 is REFUSED, which is this engine disagreeing with itself and so is the DCHECK. */
            next = JS_NewObject(ctx);
            CHECK(!JS_IsException(next),
                  "IndexedDB: §7.2 could not allocate the object it inserts on the way to the last identifier");
            status = JS_DefinePropertyValue(ctx, cur, atom, JS_DupValue(ctx, next), JS_PROP_C_W_E);
            CHECK(status >= 0, "IndexedDB: §7.2 step 4.3.2's CreateDataProperty THREW while inserting the "
                               "object its step 4.3.1 made — an allocation failure, which leaves the rest of "
                               "the key path writing into an object unreachable from the value, and an "
                               "exception pending on an inject that reports nothing to anyone");
            DCHECK(status == 1, "IndexedDB: §7.2 step 4.3.3's `Assert: status is true` does not hold — the "
                                "define was REFUSED on the way to the key path's last identifier, and the "
                                "value is §4.5 step 10's clone, which this engine built and no page has "
                                "reached, so nothing can have made it non-extensible");
        }
        JS_FreeAtom(ctx, atom);
        JS_FreeValue(ctx, cur);
        cur = next;
    }
    DCHECK(JS_IsObject(cur),                                       /* STEP 5 */
           "§7.2's inject has no Object to write the key into at the key path's last "
           "identifier — see the assertion inside the walk, which is the same fact");
    DCHECK(i < len, "§7.2's key path ended in a separator, so the `last` its steps remove is the empty string "
                    "— §2.5's validity refuses a trailing period and idb_key_path_precondition asserts it");
    /* STEPS 6-8. "Let keyValue be the result of converting a key to a value with key. Let status be
       CreateDataProperty(value, last, keyValue). Assert: status is true."
       THE SAME TWO FACTS AS §7.2 STEP 4.3.2, AND THIS IS THE SITE WHERE THEY COST THE MOST: the define here IS the
       inject. -1 is an allocation failure, so the generated key §6.1's key generator produced is written
       NOWHERE, the record is stored with its key path resolving to nothing, and the exception rides out of a
       `void` return into a caller told the key was injected. 0 is a refusal the check above already excluded —
       it proved this identifier is either absent or an own data property of a clone this engine built. */
    key_value = idb_key_to_value(ctx, key);                        /* STEP 6 */
    atom = JS_NewAtomLen(ctx, path + i, len - i);
    status = JS_DefinePropertyValue(ctx, cur, atom, key_value, JS_PROP_C_W_E);   /* STEP 7 */
    JS_FreeAtom(ctx, atom);
    CHECK(status >= 0, "IndexedDB: §7.2 step 7's CreateDataProperty of the generated key THREW — an "
                       "allocation failure, which stores the record with NO key at the address its key path "
                       "names, and leaves an exception pending on an inject that reports nothing to anyone");
    DCHECK(status == 1, "IndexedDB: §7.2 step 8's `Assert: status is true` does not hold — the "
                        "CreateDataProperty of the generated key was REFUSED, and the value is §4.5 step "
                        "10's clone while the identifier is one the check above proved is either absent or an "
                        "own data property");
    JS_FreeValue(ctx, cur);
    JS_FreeCString(ctx, path);
}

void idb_inject_walk_visit(JSContext *ctx, IdbInjectWalk *iw, JSStepVisit *v)
{
    v->val(ctx, &iw->segs);
    v->val(ctx, &iw->seg_len);
}

/* `name` (an identifier of the key path, unknown or not) as the property key it denotes: an unknown's identity
   name (concolic_key_name_hook), so two different unknowns never share a key and one read twice is one key. */
static JSAtom idb_inject_atom(JSContext *ctx, JSValueConst name)
{
    JSValue s = concolic_is(name) ? concolic_key_name_hook(ctx, name) : JS_DupValue(ctx, name);
    JSAtom a;

    DCHECK(JS_IsString(s), "an identifier of a key path denotes no String property key");
    a = JS_ValueToAtom(ctx, s);
    JS_FreeValue(ctx, s);
    CHECK(a != JS_ATOM_NULL, "IndexedDB: OOM interning an injected identifier");
    return a;
}

/* CreateDataProperty(target, atom, v), which §7.2 steps 4.3.2 and 7 are: a define, so a name equal to
   `__proto__` or to an accessor on Object.prototype makes an own data property and runs no page code. `target`
   is the object step 4.3.1 made or a StructuredDeserialize output's own member, so it is an ordinary object
   holding no own property under the name. Consumes `v`. */
static void idb_inject_define(JSContext *ctx, JSValueConst target, JSAtom atom, JSValue v)
{
    JSValue had = JS_UNDEFINED;
    int has, status;

    DCHECK(JS_GetClassID(target) == JS_CLASS_OBJECT || JS_IsArray(target),
           "§7.2 is about to create a property on something that is neither an ordinary object nor an Array");
    has = JS_GetOwnSlot(ctx, &had, target, atom);
    JS_FreeValue(ctx, had);
    DCHECK(has == 0, "§7.2 is about to create a property its own walk found the target already holds");
    status = JS_DefinePropertyValue(ctx, target, atom, v, JS_PROP_C_W_E);
    CHECK(status >= 0, "IndexedDB: §7.2's CreateDataProperty threw — an allocation failure");
    DCHECK(status == 1, "IndexedDB: §7.2's `Assert: status is true` does not hold");
}

/* The split's first `depth` elements are the identifiers of `prefix`, the path of the deepest member the key
   path names: each decided "begins with c." entails the element under it, so each is filed as that equality
   holding (concolic_entail) and every later read of it, the page's own included, answers the real name. */
static void idb_inject_pin_prefix(JSContext *ctx, JSValueConst segs, JSValueConst prefix, uint32_t depth)
{
    const char *p = JS_ToCString(ctx, prefix), *seg;
    uint32_t j;

    CHECK(p != NULL, "IndexedDB: OOM reading a key path prefix");
    seg = p;
    for (j = 0; j < depth; j++) {
        const char *dot = strchr(seg, '.');
        size_t n = dot ? (size_t)(dot - seg) : strlen(seg);
        JSValue e = JS_GetPropertyUint32(ctx, segs, j), lit = JS_NewStringLen(ctx, seg, n), eq;

        DCHECK(n > 0, "a member path the resolver descended through has an empty identifier");
        if (concolic_is(e)) {
            eq = concolic_strict_equal(ctx, e, lit);
            concolic_entail(eq);
            JS_FreeValue(ctx, eq);
        }
        JS_FreeValue(ctx, lit);
        JS_FreeValue(ctx, e);
        seg = dot ? dot + 1 : seg + n;
    }
    DCHECK(*seg == '\0', "a key path prefix holds more identifiers than the depth it was reached at");
    JS_FreeCString(ctx, p);
}

int idb_key_path_inject_run(JSContext *ctx, JSStepHdr *hdr, IdbInjectWalk *iw, JSValueConst value,
                            JSValueConst key, JSValueConst key_path)
{
    JSValue cur;
    uint32_t j;

    if (!concolic_is(key_path)) {
        idb_key_path_inject(ctx, value, key, key_path);
        return 0;
    }
    if (iw->phase == 0) {
        JSValue m;

        JSValue prefix;

        idb_kp_stop(ctx, value, key_path, &m, &iw->depth, &prefix);
        JS_FreeValue(ctx, m);
        iw->segs = concolic_split(ctx, key_path, '.');
        idb_inject_pin_prefix(ctx, iw->segs, prefix, iw->depth);
        JS_FreeValue(ctx, prefix);
        iw->seg_len = JS_GetPropertyStr(ctx, iw->segs, "length");
        iw->n = iw->depth + 1;   /* the path names no member, so it has an identifier past the deepest one */
        iw->phase = 1;
    }
    /* STEPS 1-3's split over unknown input: how many identifiers there are is the chain LengthOfArrayLike asks
       over the split's `length` (one fork per position, the same key a page's own walk of that list asks), from
       the position the walk above already established. */
    while (concolic_is(iw->seg_len)) {
        JSValue ex = concolic_example(ctx, iw->seg_len);
        int real = JS_OUTCOME_REAL_UNSTATED, arm = 0, r;
        double len;

        if (JS_IsNumber(ex) && JS_ToFloat64(ctx, &len, ex) == 0)
            real = iw->n < len ? 1 : iw->n == len ? 0 : JS_OUTCOME_REAL_UNSTATED;
        JS_FreeValue(ctx, ex);
        snprintf(iw->op, sizeof iw->op, "LengthOfArrayLike>%u", iw->n);
        r = step_fork_run(ctx, hdr, iw->seg_len, iw->op, 2, real, &arm);
        if (r) return r;
        if (arm == 0) break;     /* the path has exactly n identifiers */
        iw->n++;
    }
    if (!concolic_is(iw->seg_len)) {
        uint32_t len = 0;

        CHECK(JS_ToUint32(ctx, &len, iw->seg_len) == 0, "IndexedDB: a determined split's length is not a number");
        iw->n = len;
    }
    DCHECK(iw->n > iw->depth, "§7.2's injection over an unknown key path has no identifier past the deepest member "
                              "the path names, which §7.1's failure arm for this pair rules out");
    /* STEPS 4-8 from the deepest member the path names (step 4.3's "hop is false" holds for every identifier
       past it): an object per identifier but the last, then the key at the last. */
    {
        JSValue m;
        uint32_t depth;

        idb_kp_stop(ctx, value, key_path, &m, &depth, NULL);
        DCHECK(depth == iw->depth, "§7.2's walk over one key path and one value reached two different depths");
        cur = m;
    }
    for (j = iw->depth; j + 1 < iw->n; j++) {                      /* STEP 4.3 */
        JSValue name = JS_GetPropertyUint32(ctx, iw->segs, j), o = JS_NewObject(ctx);
        JSAtom a = idb_inject_atom(ctx, name);

        CHECK(!JS_IsException(o), "IndexedDB: §7.2 could not allocate the object it inserts");
        idb_inject_define(ctx, cur, a, JS_DupValue(ctx, o));      /* STEPS 4.3.1-4.3.3 */
        JS_FreeAtom(ctx, a);
        JS_FreeValue(ctx, name);
        JS_FreeValue(ctx, cur);
        cur = o;                                                   /* STEP 4.4 */
    }
    {
        JSValue name = JS_GetPropertyUint32(ctx, iw->segs, iw->n - 1);
        JSAtom a = idb_inject_atom(ctx, name);

        idb_inject_define(ctx, cur, a, idb_key_to_value(ctx, key));   /* STEPS 6-8 */
        JS_FreeAtom(ctx, a);
        JS_FreeValue(ctx, name);
    }
    JS_FreeValue(ctx, cur);
    JS_FreeValue(ctx, iw->segs);
    JS_FreeValue(ctx, iw->seg_len);
    iw->segs = iw->seg_len = JS_UNDEFINED;
    iw->phase = 0;
    return 0;
}
