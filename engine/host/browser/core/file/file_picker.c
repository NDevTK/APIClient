/* FILE SYSTEM ACCESS §3 — the three local file system handle factories. See file_picker.h for what a picker
 * returns and which half of it is concolic.
 *
 * §3.1's VERIFICATION, AS THE STANDARD WRITES IT:
 *
 *   To verify that an environment is allowed to show a file picker, run these steps:
 *     1. If environment's origin is an opaque origin, return a promise rejected with a "SecurityError"
 *        DOMException.
 *     2. If environment's origin is not same origin with environment's top-level origin, return a promise
 *        rejected with a "SecurityError" DOMException.
 *     3. Let global be environment's global object.
 *     4. If global does not have transient activation, then throw a "SecurityError" DOMException.
 *
 * THREE CHECKS, AND ONE OF THEM IS A REQUEST. Steps 1 and 2 read this document's own origin and its position
 * in the navigable tree — facts this engine holds, computed, nothing to fork over — while step 4 asks whether
 * a user has interacted, which is unknown external state and therefore a FORK. Steps 1 and 2 are ONE stage and
 * step 4 is another, and the reason is not that the first two run none of the page's code: core/idl_args.h and
 * quickjs-step.h now state that the page decides nothing about where this engine may park, because what parks
 * a flow is RAM pressure, a cold-tier eviction, a cross-session resume or a flow that outranks it. Steps 1 and
 * 2 share a stage because they are TWO O(1) engine actions and nothing can park between them. They were ONE,
 * on the reading that an opaque origin is same origin with nothing so §7.2.1's comparison decided both —
 * which was an artifact of comparing SERIALIZATIONS. §7.1.1 step 1 makes an origin same origin with ITSELF,
 * opaque included, so step 2 says nothing about step 1's case and each is asked as itself (core/url/origin.h).
 * Every other step of these algorithms has a stage of its own.
 *
 * THE ASYMMETRY IN THOSE FOUR STEPS IS THE STANDARD'S AND IT IS NOT OBSERVABLE. Steps 1 and 2 say "return a
 * promise rejected with", step 4 says "throw" — and the callers invoke this at their own step 5, BEFORE the
 * step 6 that creates their promise. Web IDL §3.7.7 settles it: an operation whose return type is a promise
 * has an abrupt completion turned into a rejected promise, so all three failures reach the page the same way.
 * This file creates the capability before the first thing that can fail and settles every one of them on it,
 * which is what makes `showOpenFilePicker().catch(f)` run f for all three.
 *
 * §3.3's, §3.4's and §3.5's STEP 7 IN PARALLEL, AND WHAT EACH SELECTS. The three algorithms agree from step 1
 * to step 7.4 and diverge in exactly what "the selected files or directories" are: showOpenFilePicker takes
 * the file entries of the starting directory this control's filter admits (at most one unless
 * `multiple`), showDirectoryPicker takes one of its directory entries, and showSaveFilePicker takes one file
 * entry and CLEARS it — an existing one, or one created under `suggestedName` where the page suggested a name,
 * because a name the page did not suggest and the device does not hold is one only a user could have typed. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/file/file_device.h"
#include "core/file/file_picker.h"
#include "core/file/file_system.h"
#include "core/file/file_system_access.h"
#include "core/file/file_system_handle.h"
#include "core/mime/mime_type.h"   /* File System Access §3.2.1 step 2.1.1's MIME parse, and 2.2.2's essence */
#include "core/dom/document.h"        /* §3.1's verify step 1 reads THIS document's navigable's origin */
#include "core/frame/window_proxy.h"
#include "core/html/user_activation.h"
#include "solver/concolic.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* THE DIALOG'S OUTCOME — step 7.4's `dismissed`, the same unknown core/html/input_picker.c's file dialog is
   and declared the same way, because it IS the same dialog one standard over. The EXAMPLE is "not dismissed",
   which is what the modelled device produces, and that is also why outcome 0 is that arm. */
#define PICKER_DIALOG_SHAPE "{file picker dismissed}"
#define PICKER_DIALOG_SRC   "showFilePicker().dismissed"
#define PICKER_DIALOG_OP    "File System Access §3.3 step 7.4 (WebDriver BiDi file dialog opened)"

enum { M_OPEN = 0, M_SAVE, M_DIRECTORY };

/* §3.2.2's WellKnownDirectory, in the IDL's order. "The exact paths the various values of this enum map to is
   implementation-defined (and in some cases these might not even represent actual paths on disk)" — this agent
   maps each to a directory of that name under the local file system root, which is a path whether or not the
   device holds such a directory. A picker started in one the device does not hold shows nothing, which is the
   same answer a real user agent gives for a directory that is not there. */
static const char *const WELL_KNOWN_DIRECTORY[] = {
    "desktop", "documents", "downloads", "music", "pictures", "videos", NULL
};

/* §2.2's `FileSystemPermissionMode`, which DirectoryPickerOptions also takes. */
IDL_ENUM_VALUES(FS_MODE_VALUES, "read", "readwrite");

static int g_id_open = -1, g_id_save = -1, g_id_directory = -1;
/* §3.2.2's RECENTLY PICKED DIRECTORY MAP — "a map of origins to path id maps". An instance is ONE origin
   (SECURITY.md), so the outer map has exactly one entry and this IS its value: a path id map, from valid path
   ids to paths. It is a JS object built at the pre-boot baseline so a flow that remembers a directory writes
   into its own COW delta and its sibling still sees the map as it was — a malloc'd table would be one timeline
   for every flow. §3.2.2 asks user agents to "implement some mechanism to limit how many recently picked
   directories will be remembered"; this engine implements none, because a cap on remembered entries is a cap
   on distinct work and the map's size is bounded by the ids the page itself writes. */
static JSValue g_recent;
static JSRuntime *g_rt;

/* ---- File System Access §3.2.1's ACCEPT TYPES ---------------------------------------------------------- *
 *
 * File System Access §3.2.1 "Accepted file types" holds TWO named algorithms — *process accept types* and
 * *validate a suffix* — so every citation below names the one it means. Both were counted off the fetched text
 * with LIST DEPTH TRACKED: *process accept types* has FIVE top-level steps and *validate a suffix* has four.
 * THE NUMBERS THAT STOOD HERE WERE 1 AND 5-7 AND WERE WRONG BY TWO, in the direction a flat `<li>` count
 * produces: step 2 holds a nested list, so counting its sub-items as peers promotes 2.1 and 2.2 to top level
 * and pushes everything after them along. The all-files condition is step 3, the empty-list TypeError is step
 * 4 and the return is step 5.
 *
 * WHAT THIS ENGINE'S PROMPT DOES WITH THE OPTIONS, STATED ONCE. File System Access §3.3 step 7.6 says "The displayed prompt
 * should let the user pick one of the accepts options to filter the list of displayed files" — the choice is
 * the USER'S, and this agent has no user. So the modelled prompt offers a file that ANY option would admit,
 * which is the union over the options the page declared. It is the faithful reading of a user who may pick
 * any of them, and it is also the one that explores more rather than less: a file the page's own types admit
 * is a file some real user could select. It preserves today's answer exactly where the all-files option is
 * appended (step 3), since that option admits everything, and it differs only where the page asked it to —
 * `excludeAcceptAllOption: true` with a non-empty `types`.
 */

/* File System Access §2.1 "Concepts" defines a VALID SUFFIX CODE POINT as a code point that is ASCII
   alphanumeric, U+002B (+), or U+002E (.). It is defined in File System Access §2.1 and USED by
   File System Access §3.2.1's *validate a suffix* step 2, which is why the term is cited to the section that
   mints it rather than to the one that reads it. Every member of the set is ASCII,
   so a non-ASCII byte fails it without being decoded. */
static bool picker_valid_suffix_byte(unsigned char c)
{
    return (c >= '0' && c <= '9') || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
           c == '+' || c == '.';
}

/* File System Access §3.2.1's *validate a suffix*, all four steps in order, each of them a TypeError: NULL for a
 * valid suffix, or the TypeError's message.
 *
 * THEY ARE TypeErrors AND NOT ASSERTS, and that is the rule rather than a preference: a dictionary member is
 * PAGE-SUPPLIED INPUT, so a `DCHECK` here would hand any page an abort switch for the whole engine. This
 * codebase asserts only what it COMPUTED; what a page stated it refuses.
 * `sx` is a USVString's UTF-8 by the time it arrives — §3.2.12 has already
 * replaced any unpaired surrogate — so its UTF-8 form round-trips and step 4's "length is more than 16" is
 * counted in CODE POINTS off it, which is what File System Access §2.1's own note about extensions being
 * limited to a length of sixteen code points means, and what a UTF-16 unit count would get wrong for a suffix
 * holding an astral character. */
static const char *picker_suffix_refusal(const char *sx, size_t len)
{
    size_t i, cps = 0;

    if (len == 0 || sx[0] != '.')                                     /* step 1 */
        return "a file picker suffix does not start with '.'";
    for (i = 0; i < len; i++) {                                       /* step 2 */
        if (!picker_valid_suffix_byte((unsigned char)sx[i]))
            return "a file picker suffix contains a code point that is not ASCII alphanumeric, '+' or '.'";
        /* A CONTINUATION BYTE IS NOT A CODE POINT. Every valid suffix byte is ASCII, so by this line no
           multi-byte sequence has survived step 2 — the test is kept anyway because it makes the count
           correct on its own terms rather than correct only because the loop above happens to run first. */
        if (((unsigned char)sx[i] & 0xC0) != 0x80) cps++;
    }
    if (sx[len - 1] == '.')                                           /* step 3 */
        return "a file picker suffix ends with '.'";
    if (cps > 16)                                                     /* step 4 */
        return "a file picker suffix is longer than 16 code points";
    return NULL;
}

/* The languages the valid arms below decide membership of, as concolic_lang_file's recognizers: *validate a
   suffix*'s, and step 2.1.1's parse with and without step 2.1.3's parameter test. */
static bool picker_suffix_valid(const char *s, size_t len)
{
    return !picker_suffix_refusal(s, len);
}

static bool picker_mime_parse_paramless(const char *s, size_t len, bool want_paramless)
{
    MimeType m;
    bool ok;

    mime_type_init(&m);
    ok = mime_type_parse(&m, s, len) && (!want_paramless || m.nparams == 0);
    mime_type_free(&m);
    return ok;
}

static bool picker_mime_parses(const char *s, size_t len) { return picker_mime_parse_paramless(s, len, false); }
static bool picker_mime_paramless(const char *s, size_t len) { return picker_mime_parse_paramless(s, len, true); }

static const ConcolicLang PICKER_SUFFIX_LANG = { picker_suffix_valid, ".txt", "txt" };
static const ConcolicLang PICKER_MIME_LANG = { picker_mime_parses, "text/plain", "text" };
static const ConcolicLang PICKER_PARAMLESS_LANG = { picker_mime_paramless, "text/plain", "text/plain;a=b" };

/* The unknown keys and suffixes one pass of process accept types has met, in order, against how many this flow
   already decided valid: the pass re-runs from step 1 on every entry of its stage, so one decided on an earlier
   entry is answered from `decided` rather than asked again, and a refusal ends the pass. `decided` lives on the
   machine's state. */
typedef struct {
    JSStepHdr *hdr;
    uint32_t  *decided;
    uint32_t   seen;
} PickerAsk;

/* *validate a suffix* over unknown input: its four steps are tests of bytes the input does not hold, so the
   valid world and the TypeError world are forked, outcome 0 valid; `real` is the four steps run on the
   suffix's example. Each arm files its membership of the valid-suffix language. The suffix is borrowed from
   the converted options the machine holds. */
static int picker_validate_unknown_suffix(JSContext *ctx, PickerAsk *ask, JSValueConst suffix)
{
    JSValue ex;
    int real = JS_OUTCOME_REAL_UNSTATED, arm = 0, r;

    if (ask->seen++ < *ask->decided) return 0;
    ex = concolic_example_string(ctx, suffix);
    if (JS_IsString(ex)) {
        size_t len = 0;
        const char *sx = JS_ToCStringLen(ctx, &len, ex);

        CHECK(sx != NULL, "file picker: OOM reading an unknown suffix's example");
        real = picker_suffix_refusal(sx, len) ? 1 : 0;
        JS_FreeCString(ctx, sx);
    }
    JS_FreeValue(ctx, ex);
    r = step_fork_run(ctx, ask->hdr, suffix, "File System Access §3.2.1 validate a suffix", 2, real, &arm);
    if (r) return r;
    concolic_lang_file(suffix, &PICKER_SUFFIX_LANG, arm == 0);
    if (arm == 1) {
        JS_ThrowTypeError(ctx, "a file picker suffix is not a valid suffix");
        return -1;
    }
    (*ask->decided)++;
    return 0;
}

/* Steps 2.1.1-2.1.3 over an unknown `accept` key (a record of unknown keys): parse a MIME type is a reading of
   bytes the key does not hold, so its three worlds are forked, outcome 0 a parameterless type, 1 step 2.1.2's
   parse failure and 2 step 2.1.3's parameters; `real` is the parse run on the key's example. Each arm files
   what it decided of the two languages, parsing and parsing with no parameters. The key is borrowed from the
   converted options the machine holds. */
static int picker_validate_unknown_key(JSContext *ctx, PickerAsk *ask, JSValueConst key)
{
    JSValue ex;
    int real = JS_OUTCOME_REAL_UNSTATED, arm = 0, r;

    if (ask->seen++ < *ask->decided) return 0;
    ex = concolic_example_string(ctx, key);
    if (JS_IsString(ex)) {
        size_t len = 0;
        const char *ks = JS_ToCStringLen(ctx, &len, ex);
        MimeType m;

        CHECK(ks != NULL, "file picker: OOM reading an unknown accept key's example");
        mime_type_init(&m);
        real = !mime_type_parse(&m, ks, len) ? 1 : m.nparams != 0 ? 2 : 0;
        mime_type_free(&m);
        JS_FreeCString(ctx, ks);
    }
    JS_FreeValue(ctx, ex);
    r = step_fork_run(ctx, ask->hdr, key, "File System Access §3.2.1 process accept types steps 2.1.1-2.1.3 "
                      "(parse a MIME type from the accept key)", 3, real, &arm);
    if (r) return r;
    if (arm == 1) {
        concolic_lang_file(key, &PICKER_MIME_LANG, 0);
    } else {
        concolic_lang_file(key, &PICKER_MIME_LANG, 1);
        concolic_lang_file(key, &PICKER_PARAMLESS_LANG, arm == 0);
    }
    if (arm == 1) {
        JS_ThrowTypeError(ctx, "a file picker accept key is not a valid MIME type");
        return -1;
    }
    if (arm == 2) {
        JS_ThrowTypeError(ctx, "a file picker accept key is a MIME type with parameters");
        return -1;
    }
    (*ask->decided)++;
    return 0;
}

/* Returns 0, -1 with the throw live, or a step code the caller returns (an unknown suffix's fork). */
static int picker_validate_suffix(JSContext *ctx, PickerAsk *ask, JSValueConst suffix)
{
    size_t len = 0;
    const char *sx, *why;

    if (concolic_is(suffix)) return picker_validate_unknown_suffix(ctx, ask, suffix);
    sx = JS_ToCStringLen(ctx, &len, suffix);
    if (!sx) return -1;
    why = picker_suffix_refusal(sx, len);
    if (why) JS_ThrowTypeError(ctx, "%s", why);
    JS_FreeCString(ctx, sx);
    return why ? -1 : 0;
}

/* File System Access §3.2.1's *process accept types* step 2.1, over ONE `typeString → suffixes` entry of a type's `accept` map:
   parse the MIME type (2.1.1), refuse a failure (2.1.2), refuse parameters (2.1.3), and validate the suffix or
   every suffix of the sequence (2.1.4 / 2.1.5). Returns 0, -1 with a throw live, or an unknown suffix's step
   code. */
static int picker_check_accept_entry(JSContext *ctx, PickerAsk *ask, JSValueConst type_string,
                                     JSValueConst suffixes)
{
    MimeType m;
    size_t tlen = 0;
    const char *ts;
    bool ok;

    if (concolic_is(type_string)) {
        int r = picker_validate_unknown_key(ctx, ask, type_string);

        if (r) return r;
        goto suffixes;
    }
    ts = JS_ToCStringLen(ctx, &tlen, type_string);
    if (!ts) return -1;
    mime_type_init(&m);
    ok = mime_type_parse(&m, ts, tlen);                               /* step 2.1.1 */
    JS_FreeCString(ctx, ts);
    if (!ok) {                                                        /* step 2.1.2 */
        mime_type_free(&m);
        JS_ThrowTypeError(ctx, "a file picker accept key is not a valid MIME type");
        return -1;
    }
    if (m.nparams != 0) {                                             /* step 2.1.3 */
        mime_type_free(&m);
        JS_ThrowTypeError(ctx, "a file picker accept key is a MIME type with parameters");
        return -1;
    }
    mime_type_free(&m);
suffixes:
    /* §3.2.23 gave the value ONE of the union's two arms, so "is a string" is the arm and not a guess: the
       sequence arm produced an Array and the string arm a String, and nothing else can be here. */
    if (JS_IsConcolic(suffixes) || !JS_IsArray(suffixes))                                        /* step 2.1.4 */
        return picker_validate_suffix(ctx, ask, suffixes);
    {                                                                 /* step 2.1.5 */
        uint32_t n = 0, i;
        JSValue lv = JS_GetPropertyStr(ctx, suffixes, "length");

        if (JS_ToUint32(ctx, &n, lv) < 0) { JS_FreeValue(ctx, lv); return -1; }
        JS_FreeValue(ctx, lv);
        for (i = 0; i < n; i++) {
            JSValue sx = JS_GetPropertyUint32(ctx, suffixes, i);
            int r;

            if (JS_IsException(sx)) return -1;
            r = picker_validate_suffix(ctx, ask, sx);
            JS_FreeValue(ctx, sx);
            if (r) return r;
        }
    }
    return 0;
}

/* One run of the prompt's selection (§3.3 step 7.6's filtering) over the unknown accept keys and suffixes it
   meets. Each question is an equality the filter's step decides, asked through the branch seam so a page's own
   `k === "text/plain"` is the same constraint entry. The run re-starts from the first candidate on every entry
   of its stage, so `arms` (the machine's) records every answer in question order and replays them; `held`
   (this run's, owned) is each unknown's literal once an equality held, which decides its later questions.
   `pending` is the machine's slot for the predicate a parked question is waiting on. */
typedef struct {
    JSStepHdr *hdr;
    JSValue    arms;
    JSValue   *pending;
    uint32_t   q;
    JSValue    held;
} PickerSel;

#define PICKER_FILTER_OP "File System Access §3.2.1 process accept types step 2.2 (the filter, given a filename " \
                         "and a type)"

static uint32_t picker_list_len(JSContext *ctx, JSValueConst list)
{
    uint32_t n = 0;
    JSValue lv = JS_GetPropertyStr(ctx, list, "length");

    JS_ToUint32(ctx, &n, lv);
    JS_FreeValue(ctx, lv);
    return n;
}

/* Whether the unknown `subject`'s value is `lit`, as `compared` (`subject` itself, or a value derived from it)
   decides it: answered from `held`, replayed from `arms`, or asked. Returns 0 with *holds set, or the step
   code of the ask, on which the run is abandoned and the stage re-enters. */
static int picker_sel_equal(JSContext *ctx, PickerSel *sel, JSValueConst subject, JSValueConst compared,
                            const char *lit, bool *holds)
{
    uint32_t i, n = picker_list_len(ctx, sel->held), na = picker_list_len(ctx, sel->arms);
    int arm = 0;

    for (i = 0; i < n; i += 2) {
        JSValue k = JS_GetPropertyUint32(ctx, sel->held, i);
        bool same = JS_IsSameValue(ctx, k, subject);

        JS_FreeValue(ctx, k);
        if (same) {
            JSValue v = JS_GetPropertyUint32(ctx, sel->held, i + 1);
            const char *h = JS_ToCString(ctx, v);

            CHECK(h != NULL, "file picker: OOM reading a decided literal");
            *holds = !strcmp(h, lit);
            JS_FreeCString(ctx, h);
            JS_FreeValue(ctx, v);
            return 0;
        }
    }
    if (sel->q < na) {
        JSValue a = JS_GetPropertyUint32(ctx, sel->arms, sel->q);

        arm = JS_ToBool(ctx, a);
        JS_FreeValue(ctx, a);
    } else {
        JSValue l = JS_NewString(ctx, lit), pred;

        DCHECK(sel->q == na, "the selection met more questions than it recorded answers for, with none parked");
        pred = concolic_strict_equal(ctx, compared, l);
        JS_FreeValue(ctx, l);
        if (JS_IsBool(pred)) {
            arm = JS_ToBool(ctx, pred);
            JS_FreeValue(ctx, pred);
        } else {
            int r;

            DCHECK(JS_IsUndefined(*sel->pending), "a selection question was asked with another still parked");
            *sel->pending = pred;
            r = step_tobool_run(ctx, sel->hdr, pred, PICKER_FILTER_OP, &arm);
            DCHECK(r != 0, "an unknown equality was answered without a fork ask — the stage that re-enters "
                           "consumes the answer, so this one would be recorded twice");
            return r;
        }
        JS_DefinePropertyValueUint32(ctx, sel->arms, na, JS_NewBool(ctx, arm), JS_PROP_C_W_E);
    }
    sel->q++;
    if (arm) {
        JS_DefinePropertyValueUint32(ctx, sel->held, n, JS_DupValue(ctx, subject), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, sel->held, n + 1, JS_NewString(ctx, lit), JS_PROP_C_W_E);
    }
    *holds = arm;
    return 0;
}

/* Step 2.2.2's three tests over an unknown key in the world step 2.1 decided it a parameterless MIME type: its
   essence is the all-types wildcard, is `type`'s type with a "*" subtype, or is `type`'s essence. The essence is derived from the
   key, its example the parse run on the key's example. Returns 0 or a step code. */
static int picker_unknown_key_hit(JSContext *ctx, PickerSel *sel, JSValueConst key, const MimeType *type,
                                  bool *hit)
{
    static const char *const OP = "File System Access §3.2.1 process accept types step 2.2.2 (parsedType's "
                                  "essence)";
    JSValue ex = concolic_example_string(ctx, key), example = JS_UNDEFINED, essence;
    int r = 0;

    if (JS_IsString(ex)) {
        size_t len = 0;
        const char *ks = JS_ToCStringLen(ctx, &len, ex);
        MimeType m;

        CHECK(ks != NULL, "file picker: OOM reading an unknown accept key's example");
        mime_type_init(&m);
        if (mime_type_parse(&m, ks, len)) {
            char *e = mime_type_essence(&m);

            CHECK(e != NULL, "file picker: OOM composing an accept key example's essence");
            example = JS_NewString(ctx, e);
            free(e);
        }
        mime_type_free(&m);
        JS_FreeCString(ctx, ks);
    }
    JS_FreeValue(ctx, ex);
    essence = concolic_new_derived(ctx, OP, &key, 1, example);
    r = picker_sel_equal(ctx, sel, key, essence, "*/*", hit);                       /* step 2.2.2.1.1 */
    if (!r && !*hit && type) {
        size_t tl = strlen(type->type);
        char *star = malloc(tl + 3);

        CHECK(star != NULL, "file picker: OOM composing a type's wildcard");
        memcpy(star, type->type, tl);
        memcpy(star + tl, "/*", 3);
        r = picker_sel_equal(ctx, sel, key, essence, star, hit);                    /* step 2.2.2.1.2 */
        free(star);
    }
    if (!r && !*hit && type) {
        char *te = mime_type_essence(type);

        CHECK(te != NULL, "file picker: OOM composing a candidate type's essence");
        r = picker_sel_equal(ctx, sel, key, essence, te, hit);                      /* step 2.2.2.2 */
        free(te);
    }
    JS_FreeValue(ctx, essence);
    return r;
}

/* Step 2.2.2.4's "filename ends with suffix" over an unknown suffix in the world *validate a suffix* decided
   valid: it holds exactly when the suffix is one of the filename's tails that are valid suffixes, asked
   shortest first. Returns 0 or a step code. */
static int picker_unknown_suffix_hit(JSContext *ctx, PickerSel *sel, JSValueConst suffix, const char *filename,
                                     bool *hit)
{
    size_t fl = filename ? strlen(filename) : 0, sl;
    int r = 0;

    *hit = false;
    for (sl = 1; sl <= fl && !r && !*hit; sl++) {
        const char *tail = filename + fl - sl;

        if (!picker_suffix_refusal(tail, sl))
            r = picker_sel_equal(ctx, sel, suffix, suffix, tail, hit);
    }
    return r;
}

/* File System Access §3.2.1's *process accept types* step 2.2 — "Let filter be these steps, given a filename (a
   string) and a type (a MIME type)" — asked of ONE candidate file. `accept` is the record's pair list, which is
   the map the spec's closure captures. Returns 0 with *phit set, or a step code (an unknown's question).
   The spec's step 2.2 says `type["accept"]` while `type` is also the filter's own MIME-type parameter: the
   captured FilePickerAcceptType carries the map and the parameter is the candidate's type, as every
   implementation reads it. Step 2.2.2.2 is missing its "If" in the fetched text and reads as its siblings do. */
static int picker_filter_matches(JSContext *ctx, PickerSel *sel, JSValueConst accept, const char *filename,
                                 const MimeType *type, bool *phit)
{
    uint32_t n = picker_list_len(ctx, accept), i;
    bool hit = false;
    int r = 0;

    for (i = 0; i < n && !hit && !r; i++) {                           /* step 2.2.1 */
        JSValue pair = JS_GetPropertyUint32(ctx, accept, i);
        JSValue key = JS_GetPropertyUint32(ctx, pair, 0);
        JSValue suffixes = JS_GetPropertyUint32(ctx, pair, 1);

        if (concolic_is(key)) {
            r = picker_unknown_key_hit(ctx, sel, key, type, &hit);
        } else {
            size_t klen = 0;
            const char *ks = JS_ToCStringLen(ctx, &klen, key);
            MimeType m;
            bool parsed;

            CHECK(ks != NULL, "file picker: OOM reading an accept key");
            mime_type_init(&m);
            parsed = mime_type_parse(&m, ks, klen);
            DCHECK(parsed, "an accept key step 2.1 admitted does not parse in step 2.2.2");
            if (parsed && !strcmp(m.subtype, "*")) {                  /* step 2.2.2.1 */
                if (!strcmp(m.type, "*")) hit = true;                 /* step 2.2.2.1.1 */
                else if (type && !strcmp(m.type, type->type)) hit = true;   /* step 2.2.2.1.2 */
            }
            if (parsed && !hit && type) {                             /* step 2.2.2.2 */
                char *a = mime_type_essence(&m), *b = mime_type_essence(type);

                CHECK(a && b, "file picker: OOM composing a MIME essence");
                hit = !strcmp(a, b);
                free(a);
                free(b);
            }
            mime_type_free(&m);
            JS_FreeCString(ctx, ks);
        }
        if (!hit && !r) {
            /* steps 2.2.2.3 and 2.2.2.4 — a lone string is treated as a one-element list, so the two arms
               share the tail rather than spelling `ends with` twice. */
            bool one = JS_IsConcolic(suffixes) || !JS_IsArray(suffixes);
            uint32_t sn = one ? 1 : picker_list_len(ctx, suffixes), k;

            for (k = 0; k < sn && !hit && !r; k++) {
                JSValue sv = one ? JS_DupValue(ctx, suffixes) : JS_GetPropertyUint32(ctx, suffixes, k);

                if (concolic_is(sv)) {
                    r = picker_unknown_suffix_hit(ctx, sel, sv, filename, &hit);
                } else {
                    size_t sl = 0, fl = filename ? strlen(filename) : 0;
                    const char *sx = JS_ToCStringLen(ctx, &sl, sv);

                    CHECK(sx != NULL, "file picker: OOM reading a suffix");
                    if (sl <= fl && !memcmp(filename + fl - sl, sx, sl)) hit = true;
                    JS_FreeCString(ctx, sx);
                }
                JS_FreeValue(ctx, sv);
            }
        }
        JS_FreeValue(ctx, suffixes);
        JS_FreeValue(ctx, key);
        JS_FreeValue(ctx, pair);
    }
    *phit = hit;                                                      /* step 2.2.3 */
    return r;
}

/* THE ACCEPTS OPTIONS, ASKED OF ONE CANDIDATE — the union described in this section's banner. An option whose
   filter is the all-files one (step 3's "an algorithm that returns true") is stored as JS_NULL, so a list
   holding it admits everything without the matcher being asked. `type` is NULL for a directory, which has no
   MIME type; a suffix can still match one, which is what a real picker does with a folder named `x.app`.
   Returns 0 with *phit set, or a step code. */
static int picker_accepts_admits(JSContext *ctx, PickerSel *sel, JSValueConst accepts, const char *filename,
                                 const char *type_str, bool *phit)
{
    uint32_t n, i;
    MimeType m;
    bool have_type = false, hit = false;
    int r = 0;

    *phit = true;
    if (JS_IsUndefined(accepts) || JS_IsNull(accepts)) return 0;
    n = picker_list_len(ctx, accepts);
    mime_type_init(&m);
    if (type_str && *type_str) have_type = mime_type_parse(&m, type_str, strlen(type_str));
    for (i = 0; i < n && !hit && !r; i++) {
        JSValue opt = JS_GetPropertyUint32(ctx, accepts, i);
        JSValue filter = JS_GetPropertyUint32(ctx, opt, 1);

        if (JS_IsNull(filter)) hit = true;
        else r = picker_filter_matches(ctx, sel, filter, filename, have_type ? &m : NULL, &hit);
        JS_FreeValue(ctx, filter);
        JS_FreeValue(ctx, opt);
    }
    mime_type_free(&m);
    *phit = hit;
    return r;
}

/* File System Access §3.2.1's *process accept types*, all five steps.
 *
 * `options` is the CONVERTED dictionary, so `types` is already `sequence<FilePickerAcceptType>` and each
 * element's `accept` is already `record<USVString, (USVString or sequence<USVString>)>` — Web IDL converted
 * both, in §3.2.17's own member order, before this algorithm's step 1. That is why nothing here reads a page
 * property: everything it walks is an engine-built list.
 * `*out` takes the accepts options (owned). Returns 0, -1 with a throw live, or an unknown suffix's step code,
 * on which the stage re-runs the whole pass from step 1 (see PickerAsk). */
static int picker_process_accept_types(JSContext *ctx, PickerAsk *ask, JSValueConst options, JSValue *out)
{
    JSValue accepts = JS_NewArray(ctx);                               /* step 1 */
    JSValue types = idl_dict_get(ctx, options, "types");
    JSValue excl = idl_dict_get(ctx, options, "excludeAcceptAllOption");
    uint32_t n = 0, i, taken = 0;

    *out = JS_UNDEFINED;
    if (JS_IsException(accepts)) goto fail;
    if (!JS_IsUndefined(types)) {                                     /* step 2 */
        JSValue lv = JS_GetPropertyStr(ctx, types, "length");

        if (JS_ToUint32(ctx, &n, lv) < 0) { JS_FreeValue(ctx, lv); goto fail; }
        JS_FreeValue(ctx, lv);
    }
    for (i = 0; i < n; i++) {
        JSValue type = JS_GetPropertyUint32(ctx, types, i);
        JSValue accept = idl_dict_get(ctx, type, "accept");
        JSValue desc = idl_dict_get(ctx, type, "description");
        JSValue opt;
        uint32_t an = 0, k;
        JSValue alv;

        JS_FreeValue(ctx, type);
        /* `accept` IS NOT REQUIRED IN THE IDL, so a type that omits it has no entries to walk and step 2.1's
           loop runs zero times — which is a filter that matches nothing, and an option the page is entitled
           to declare. It is left absent rather than defaulted to an empty map: the two are the same walk
           here, and inventing a value the IDL does not write is what §Consumer-defaults forbids. */
        alv = JS_IsUndefined(accept) ? JS_UNDEFINED : JS_GetPropertyStr(ctx, accept, "length");
        if (!JS_IsUndefined(alv)) { JS_ToUint32(ctx, &an, alv); JS_FreeValue(ctx, alv); }
        for (k = 0; k < an; k++) {                                    /* step 2.1 */
            JSValue pair = JS_GetPropertyUint32(ctx, accept, k);
            JSValue key = JS_GetPropertyUint32(ctx, pair, 0);
            JSValue sfx = JS_GetPropertyUint32(ctx, pair, 1);
            int r = picker_check_accept_entry(ctx, ask, key, sfx);

            JS_FreeValue(ctx, sfx);
            JS_FreeValue(ctx, key);
            JS_FreeValue(ctx, pair);
            if (r) {
                JS_FreeValue(ctx, accept);
                JS_FreeValue(ctx, desc);
                if (r < 0) goto fail;
                JS_FreeValue(ctx, accepts);
                JS_FreeValue(ctx, types);
                JS_FreeValue(ctx, excl);
                return r;
            }
        }
        /* steps 2.2 to 2.5 — the filter is the `accept` map itself, which is what step 2.2's closure captures,
           and step 2.4's "some user understandable string describing filter" for an empty description is left
           to whatever surface displays one: this agent has no prompt to render it in, and inventing a
           sentence here would be a value no algorithm reads. */
        opt = JS_NewArray(ctx);
        if (JS_IsException(opt)) { JS_FreeValue(ctx, accept); JS_FreeValue(ctx, desc); goto fail; }
        JS_DefinePropertyValueUint32(ctx, opt, 0, desc, JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, opt, 1, JS_IsUndefined(accept) ? JS_NewArray(ctx) : accept, JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, accepts, taken++, opt, JS_PROP_C_W_E);
    }
    /* step 3 — "If either accepts options is empty, or options['excludeAcceptAllOption'] is false". The
       member's IDL default is `false`, so an absent one is that; the first disjunct is what makes the
       all-files option appear for every call that declares no `types` at all. */
    if (taken == 0 || !JS_ToBool(ctx, excl)) {
        JSValue opt = JS_NewArray(ctx);

        if (JS_IsException(opt)) goto fail;
        JS_DefinePropertyValueUint32(ctx, opt, 0, JS_NewString(ctx, "all files"), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, opt, 1, JS_NULL,
                                     JS_PROP_C_W_E);   /* step 3's "an algorithm that returns true" */
        JS_DefinePropertyValueUint32(ctx, accepts, taken++, opt, JS_PROP_C_W_E);
    }
    if (taken == 0) {                                                 /* step 4 */
        JS_ThrowTypeError(ctx, "a file picker's accepts options are empty");
        goto fail;
    }
    JS_FreeValue(ctx, types);
    JS_FreeValue(ctx, excl);
    *out = accepts;                                                   /* step 5 */
    return 0;
fail:
    JS_FreeValue(ctx, accepts);
    JS_FreeValue(ctx, types);
    JS_FreeValue(ctx, excl);
    return -1;
}

/* ---- §3.2.2's STARTING DIRECTORY --------------------------------------------------------------------------- */

/* "A valid path id is a string where each character is ASCII alphanumeric or '_' or '-'." */
static bool picker_valid_path_id(const char *id, size_t len)
{
    size_t i;

    for (i = 0; i < len; i++) {
        char c = id[i];

        if (!((c >= '0' && c <= '9') || (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') ||
              c == '_' || c == '-'))
            return false;
    }
    return true;
}

/* A PATH, as this component carries one: a JS array of strings, because a picker's starting directory is held
   across the dialog's fork and everything a flow holds across one has to PARK. */
static JSValue picker_path_new(JSContext *ctx, const char *const *items, int n)
{
    JSValue a = JS_NewArray(ctx);
    int i;

    CHECK(!JS_IsException(a), "file picker: a path could not be allocated");
    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, a, (uint32_t)i, JS_NewString(ctx, items[i]), JS_PROP_C_W_E);
    return a;
}

/* THE SAME PATH AS THE C VECTOR core/file/file_system.h's locate and fs_handle_new take. The strings are the
   array's own, so `free_path` releases both the vector and every string in it. Returns the item count. */
static int picker_path_c(JSContext *ctx, JSValueConst path, const char ***pout)
{
    JSValue len_v = JS_GetPropertyStr(ctx, path, "length");
    uint32_t n = 0, i;
    const char **out;

    JS_ToUint32(ctx, &n, len_v);
    JS_FreeValue(ctx, len_v);
    DCHECK(n >= 1, "a file picker path with no items — File System Access §2.1's path is a list of ONE OR "
                   "MORE strings and its first item names the root");
    out = lexbor_calloc(n ? n : 1, sizeof *out);
    CHECK(out != NULL, "file picker: OOM building a path vector");
    for (i = 0; i < n; i++) {
        JSValue v = JS_GetPropertyUint32(ctx, path, i);

        out[i] = JS_ToCString(ctx, v);
        JS_FreeValue(ctx, v);
        CHECK(out[i] != NULL, "file picker: a path item could not be read as a string");
    }
    *pout = out;
    return (int)n;
}

static void picker_path_c_free(JSContext *ctx, const char **v, int n)
{
    int i;

    for (i = 0; i < n; i++) JS_FreeCString(ctx, v[i]);
    free((void *)v);
}

/* §3.2.2's DETERMINE THE DIRECTORY THE PICKER WILL START IN, in the standard's own order — the `startIn`
   handle arm takes precedence over the id, which is what "these take precedence even if an explicit id is also
   passed in" says. Returns the path (OWNED), or JS_UNINITIALIZED with a TypeError pending. */
static JSValue picker_starting_directory(JSContext *ctx, JSValueConst id_v, JSValueConst start_in)
{
    static const char *const LOCAL_ROOT[] = { FS_ROOT_LOCAL };
    const char *id = NULL;
    size_t id_len = 0;
    JSValue out;

    if (!JS_IsUndefined(id_v)) {
        id = JS_ToCStringLen(ctx, &id_len, id_v);
        CHECK(id != NULL, "file picker: `id` could not be read back after its declared DOMString conversion");
        /* STEPS 1-2, both TypeErrors and both about the id ALONE — they are checked even when `startIn` is
           going to decide the answer, because the standard checks them first. */
        if (!picker_valid_path_id(id, id_len)) {
            JS_ThrowTypeError(ctx, "a file picker `id` may contain only ASCII alphanumerics, '_' and '-'");
            JS_FreeCString(ctx, id);
            return JS_UNINITIALIZED;
        }
        if (id_len > 32) {
            JS_ThrowTypeError(ctx, "a file picker `id` is longer than 32 code points");
            JS_FreeCString(ctx, id);
            return JS_UNINITIALIZED;
        }
    }
    /* STEP 4: "If startIn is a FileSystemHandle and startIn is not in a bucket file system: let entry be the
       result of locating an entry given startIn's locator; if entry is a file entry, return the path of
       entry's parent in the local file system; if entry is a directory entry, return entry's path." A file
       entry's PARENT is its locator's path without its last item, which is what makes a path a list. */
    {
        bool directory;
        const char *root;
        const char *const *path;
        int npath;

        if (fs_handle_locator(start_in, &directory, &root, &path, &npath) && path[0][0] != '\0') {
            JSValue entry = file_system_locate(ctx, root, path, npath);
            bool is_dir = !JS_IsNull(entry) && file_system_is_directory(entry);
            bool is_file = !JS_IsNull(entry) && file_system_is_file(entry);

            JS_FreeValue(ctx, entry);
            /* An entry that is NEITHER is one the locator no longer names — the page kept a handle to a file
               another flow removed. The algorithm's two arms are both about an entry that EXISTS, so this
               falls through to steps 5-8 with the id intact, exactly as a `startIn` that is not a handle
               does. */
            if (is_dir) {
                if (id) JS_FreeCString(ctx, id);
                return picker_path_new(ctx, path, npath);
            }
            if (is_file) {
                DCHECK(npath >= 2, "File System Access §3.2.2 step 4 located a FILE entry whose locator's path "
                                   "is one item — the first item of a path names the root, and a root is a "
                                   "directory entry, so a file at that position is a locator this model "
                                   "cannot hold");
                if (id) JS_FreeCString(ctx, id);
                return picker_path_new(ctx, path, npath - 1);
            }
        }
    }
    /* STEP 5: a non-empty id that the map remembers. */
    if (id && id_len > 0) {
        out = JS_GetPropertyStr(ctx, g_recent, id);
        if (!JS_IsUndefined(out)) {
            JS_FreeCString(ctx, id);
            return out;
        }
        JS_FreeValue(ctx, out);
    }
    /* STEP 6: a WellKnownDirectory. The value has already been checked against the enumeration by the caller,
       so what arrives here is one of the six or nothing. */
    if (JS_IsString(start_in)) {
        const char *w = JS_ToCString(ctx, start_in);
        const char *items[2];

        CHECK(w != NULL, "file picker: `startIn` could not be read back after its enumeration check");
        items[0] = FS_ROOT_LOCAL;
        items[1] = w;
        out = picker_path_new(ctx, items, 2);
        JS_FreeCString(ctx, w);
        if (id) JS_FreeCString(ctx, id);
        return out;
    }
    /* STEP 7: no id, or the empty one. */
    if (!id || id_len == 0) {
        out = JS_GetPropertyStr(ctx, g_recent, "");
        if (!JS_IsUndefined(out)) {
            if (id) JS_FreeCString(ctx, id);
            return out;
        }
        JS_FreeValue(ctx, out);
    }
    if (id) JS_FreeCString(ctx, id);
    /* STEP 8: "Return a default path in a user agent specific manner." This agent's is the LOCAL FILE SYSTEM
       ROOT — the storage a picker chooses from and the one place a host puts a file — so the ordinary
       `showOpenFilePicker()` offers the device's files. */
    return picker_path_new(ctx, LOCAL_ROOT, 1);
}

/* §3.2.2's REMEMBER A PICKED DIRECTORY: "if id is not specified, let id be an empty string; set recently
   picked directory map[origin][id] to the path on the local file system corresponding to entry". The origin is
   this instance's, so the outer map is g_recent itself. `entry_path` is the path of the picked ENTRY, and what
   is remembered is the DIRECTORY it was picked from — which for a file is its parent. */
static void picker_remember(JSContext *ctx, JSValueConst id_v, JSValueConst entry_path, bool entry_is_directory)
{
    const char *id = JS_IsUndefined(id_v) ? NULL : JS_ToCString(ctx, id_v);
    const char **items;
    int n = picker_path_c(ctx, entry_path, &items);
    int keep = n;
    JSValue dir;

    if (!entry_is_directory) {
        DCHECK(n >= 2, "File System Access §3.2.2's remember a picked directory was given a FILE whose path "
                       "is one item");
        keep = n - 1;
    }
    dir = picker_path_new(ctx, items, keep);
    picker_path_c_free(ctx, items, n);
    JS_SetPropertyStr(ctx, g_recent, id ? id : "", dir);
    if (id) JS_FreeCString(ctx, id);
}

/* ---- the prompt's answer ------------------------------------------------------------------------------------
 *
 * "Let entries be a list of file entries representing the selected files or directories." The list this agent
 * offers is the starting directory's children of the kind the factory selects, filtered by the accepts options
 * — which with no `types` admits everything — and bounded by `multiple` exactly as §4.10.5.1.17 bounds a file
 * control's. `*pout` takes the list of handles (owned array), empty when nothing is selectable, and `*ppath` the
 * picked entry's PATH (owned) for the LAST entry, which is what §3.3 step 7.10 remembers a directory from.
 * Returns 0, or the step code of an unknown's question, with nothing taken. */
static int picker_select(JSContext *ctx, PickerSel *sel, JSValueConst start_path, JSValueConst accepts,
                         int magic, bool multiple, JSValue *pout, JSValue *ppath)
{
    JSValue out = JS_NewArray(ctx);
    const char **items;
    int n = picker_path_c(ctx, start_path, &items), i, count, r = 0;
    JSValue dir = file_system_locate(ctx, items[0], items, n);
    bool want_directory = (magic == M_DIRECTORY);
    uint32_t taken = 0;

    CHECK(!JS_IsException(out), "file picker: a selection list could not be allocated");
    *ppath = JS_UNDEFINED;
    *pout = JS_UNDEFINED;
    if (JS_IsNull(dir) || !file_system_is_directory(dir)) {
        /* The starting directory is not there — a WellKnownDirectory this device does not hold, or a remembered
           path whose directory another flow removed. Nothing is selectable, which is the same answer a real
           prompt gives a user looking at an empty folder. */
        JS_FreeValue(ctx, dir);
        picker_path_c_free(ctx, items, n);
        *pout = out;
        return 0;
    }
    count = file_system_child_count(ctx, dir);
    for (i = 0; i < count && (multiple || taken == 0) && !r; i++) {
        JSValue name_v = JS_UNDEFINED;
        JSValue child = file_system_child_at(ctx, dir, i, &name_v);
        const char *name, *type;
        const char **child_path;
        bool ok;
        int k;

        if (file_system_is_directory(child) != want_directory) {
            JS_FreeValue(ctx, name_v);
            JS_FreeValue(ctx, child);
            continue;
        }
        name = file_system_name_cstr(ctx, child);
        /* A DIRECTORY HAS NO MIME TYPE and the accept filter is about files, so a directory picker offers every
           directory — which is what §3.5's prompt ("pick a directory") says and why its options carry no
           `types` at all. */
        type = want_directory ? NULL : file_system_type_cstr(ctx, child);
        /* File System Access §3.3 step 7.6's filtering of the list of displayed files, over the accepts
           options step 2 built. A DIRECTORY still asks, because File System Access §3.2.1's filter takes a
           filename and a suffix can match one — what a
           directory has no answer for is the MIME half, which is why its `type` is NULL rather than "". */
        r = picker_accepts_admits(ctx, sel, accepts, name, type, &ok);
        if (r) ok = false;
        child_path = lexbor_malloc(sizeof *child_path * (size_t)(n + 1));
        CHECK(child_path != NULL, "file picker: OOM building a selected entry's locator path");
        for (k = 0; k < n; k++) child_path[k] = items[k];
        child_path[n] = name;
        if (ok) {
            JS_FreeValue(ctx, *ppath);
            *ppath = picker_path_new(ctx, child_path, n + 1);
            /* §2.3/§2.4's create a new FileSystemFileHandle / FileSystemDirectoryHandle given a root and a
               path in a Realm — this realm, because a handle wears its realm's prototype. */
            JS_DefinePropertyValueUint32(ctx, out, taken++,
                                         fs_handle_new(ctx, want_directory, items[0], child_path, n + 1),
                                         JS_PROP_C_W_E);
        }
        free((void *)child_path);
        if (type) JS_FreeCString(ctx, type);
        JS_FreeCString(ctx, name);
        JS_FreeValue(ctx, name_v);
        JS_FreeValue(ctx, child);
    }
    JS_FreeValue(ctx, dir);
    picker_path_c_free(ctx, items, n);
    if (r) {
        JS_FreeValue(ctx, out);
        JS_FreeValue(ctx, *ppath);
        *ppath = JS_UNDEFINED;
        return r;
    }
    DCHECK(multiple || taken <= 1, "a file picker selected more than one entry for a call whose `multiple` is "
                                   "false — File System Access §3.3 step 7.5 allows no more than one file "
                                   "selected in that case");
    *pout = out;
    return 0;
}

/* §3.4's SELECTION, which is the one that may CREATE. "Let entry be a file entry representing the selected
   file ... Set entry's binary data to an empty byte sequence." A save picker's user either picks a file that
   is there or types a name, and the only name this engine can know is the one the PAGE suggested — so a
   suggestion is taken when there is one, and otherwise an existing file is. `suggested` is the sanitized name
   or NULL. `*phandle` takes the handle (owned) and `*ppath` its path, or JS_UNINITIALIZED when nothing is
   selectable. Returns 0, or the step code of an unknown's question, with nothing selected or created. */
static int picker_select_save(JSContext *ctx, PickerSel *sel, JSValueConst start_path, JSValueConst accepts,
                              const char *suggested, JSValue *phandle, JSValue *ppath)
{
    const char **items;
    int n = picker_path_c(ctx, start_path, &items), r = 0;
    JSValue dir = file_system_locate(ctx, items[0], items, n);
    JSValue handle = JS_UNINITIALIZED;

    *ppath = JS_UNDEFINED;
    *phandle = handle;
    if (JS_IsNull(dir) || !file_system_is_directory(dir)) {
        JS_FreeValue(ctx, dir);
        picker_path_c_free(ctx, items, n);
        return 0;
    }
    if (suggested) {
        JSValue entry = file_system_child(ctx, dir, suggested);
        const char **path = lexbor_malloc(sizeof *path * (size_t)(n + 1));
        int k;

        CHECK(path != NULL, "file picker: OOM building the saved file's locator path");
        for (k = 0; k < n; k++) path[k] = items[k];
        path[n] = suggested;
        if (JS_IsNull(entry)) {
            JS_FreeValue(ctx, entry);
            entry = file_system_create_file(ctx, dir, suggested);
        } else if (file_system_is_directory(entry)) {
            /* A directory of that name is not a file the picker can save over, and the standard's prompt would
               never have offered it. Nothing is selectable under the suggestion. */
            JS_FreeValue(ctx, entry);
            free((void *)path);
            JS_FreeValue(ctx, dir);
            picker_path_c_free(ctx, items, n);
            return 0;
        }
        /* "Set entry's binary data to an empty byte sequence" — which is the whole of what makes a save picker
           different from an open picker over an existing file, and it happens whether the entry was created
           here or was already there. */
        file_system_set_data(ctx, entry, file_system_bytes_value(ctx, "", 0));
        file_system_touch(ctx, entry);
        JS_FreeValue(ctx, entry);
        *ppath = picker_path_new(ctx, path, n + 1);
        handle = fs_handle_new(ctx, /*directory*/ false, items[0], path, n + 1);
        free((void *)path);
    } else {
        JSValue list, first;

        r = picker_select(ctx, sel, start_path, accepts, M_OPEN, /*multiple*/ false, &list, ppath);
        first = r ? JS_UNDEFINED : JS_GetPropertyUint32(ctx, list, 0);
        JS_FreeValue(ctx, list);
        if (JS_IsUndefined(first)) {
            JS_FreeValue(ctx, first);
        } else {
            const char **path;
            int np = picker_path_c(ctx, *ppath, &path);
            JSValue entry = file_system_locate(ctx, path[0], path, np);

            DCHECK(!JS_IsNull(entry) && file_system_is_file(entry),
                   "File System Access §3.4's selection located something that is not a file entry at the path "
                   "picker_select just took it from — the two walk the same model in the same flow");
            file_system_set_data(ctx, entry, file_system_bytes_value(ctx, "", 0));
            file_system_touch(ctx, entry);
            JS_FreeValue(ctx, entry);
            picker_path_c_free(ctx, path, np);
            handle = first;
        }
    }
    JS_FreeValue(ctx, dir);
    picker_path_c_free(ctx, items, n);
    *phandle = handle;
    return r;
}

/* ---- the machine ------------------------------------------------------------------------------------------ */

/* ONE SPEC STEP PER STAGE, AND THE ENGINE IS ASKED AT EVERY ONE OF THEM.
 *
 * This was four stages, and the first of them named "§3.3/§3.4/§3.5 steps 1-3 and §3.1's verify steps 1-2" on
 * the ground that the checks in it run none of the page's code "and neither of which can therefore rest". That
 * is the reasoning core/idl_args.h and quickjs-step.h now forbid, and this member is where it was written down:
 * what makes a rest point necessary is the ENGINE — RAM pressure paging the low-value tail to the IDB cold
 * tier, a cross-session resume, a flow that outranks this one — and none of those events consult the page. A
 * span of four spec steps the engine cannot park inside is a cap, and the page being quiet across it changes
 * nothing about that.
 *
 * So the stages are the algorithm's steps, and each of them RETURNS: a machine that sets its stage and falls
 * through into the next `if` has crossed a boundary the driver never saw, so the label said "rest point" where
 * there was none. JS_STEP_YIELD is what hands the decision back — the scheduler parks the flow if something
 * outranks it and re-enters immediately if nothing does, which costs one predicted call per stage. The switch
 * is what makes the fall-through impossible to write again; there is no arm that runs two stages' bodies. */
#define FPK_STAGES(X)                                                                                          \
    X(FPK_ACCEPTS,   "File System Access §3.3/§3.4 step 2 (accepts options is the result of PROCESS ACCEPT "    \
                     "TYPES given options; §3.5 declares no `types` and its steps do not perform it)")          \
    X(FPK_STARTDIR,  "File System Access §3.3/§3.4/§3.5 step 3 (starting directory is DETERMINE THE DIRECTORY " \
                     "THE PICKER WILL START IN, given options[\"id\"], options[\"startIn\"] and environment — " \
                     "§3.2.25's union over `startIn` is that step's own input, which this member's declaration " \
                     "cannot express and which is therefore read here)")                                        \
    X(FPK_SUGGESTED, "File System Access §3.4's sanitization of `suggestedName` (\"If the suggestedName is "    \
                     "deemed too dangerous, user agents should ignore or sanitize the suggested file name\") — " \
                     "a walk of a string whose length the page chose")                                          \
    X(FPK_VERIFY,    "File System Access §3.3/§3.4/§3.5 step 5 -> §3.1's verify steps 1-2 (environment's "      \
                     "origin is not opaque, and is same origin with its top-level origin) — TWO O(1) engine "   \
                     "actions with no park between them, and two because §7.1.1 step 1 makes an origin same "   \
                     "origin with itself, so step 2 cannot answer step 1's case")                                \
    X(FPK_ACTIVE,    "File System Access §3.1's verify step 4 (global has TRANSIENT ACTIVATION — unknown "      \
                     "external state, so the SecurityError arm and the picker arm are two worlds and this is "  \
                     "where the flow forks)")                                                                   \
    X(FPK_DIALOG,    "File System Access §3.3/§3.5 step 7.4 and §3.4 step 7.3 (the file dialog's outcome — the " \
                     "USER'S decision, so the AbortError arm and the selection arm fork here)")                 \
    X(FPK_SELECT,    "File System Access §3.3/§3.4/§3.5 steps 7.5-7.9 (the prompt's selection over this "       \
                     "device's entries, the sensitivity judgement the standard leaves to the user agent, and "  \
                     "the handles it creates)")                                                                 \
    X(FPK_REMEMBER,  "File System Access §3.3/§3.4/§3.5 step 7.10 (REMEMBER A PICKED DIRECTORY, given "         \
                     "options[\"id\"], entries[0] and environment)")                                            \
    X(FPK_GRANT,     "File System Access §3.1's grant (\"at the time the promise ... resolves, permission "     \
                     "state for a descriptor with handle set to the returned handle, and mode set to read "     \
                     "should be granted\"), over every handle the selection produced")                          \
    X(FPK_NOTIFY,    "File System Access §3.3/§3.4/§3.5 step 7.11 (PERFORM THE ACTIVATION NOTIFICATION STEPS "  \
                     "in global's browsing context)")                                                           \
    X(FPK_SETTLE,    "File System Access §3.3/§3.4/§3.5 step 7.12's resolve, or the reject step 7.6 and §3.1 "  \
                     "reach (27.5.1.3 step 2.f's `then` read is the page's)")
enum { IDL_STEP_STAGE_BASE(FPK_STAGES) FPK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const FPK_STEPS[] = { FPK_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint8_t cphase;
    uint8_t ua_phase;
    uint8_t reject;
    uint8_t started;
    JSValue promise;     /* owned */
    JSValue funcs[2];    /* the capability's [resolve, reject] (owned) */
    JSValue value;       /* what it settles with (owned) */
    JSValue start_path;  /* §3.2.2's answer, held across the dialog's fork (owned) */
    /* §3.2.1's ACCEPTS OPTIONS — step 2 of §3.3/§3.4 computes them BEFORE the in-parallel steps and step 7.6
       consumes them inside those steps, so they cross the dialog's fork exactly as `start_path` does and are
       owned here for the same reason: a value that survives a rest point cannot live in a C local. */
    JSValue accepts;
    JSValue id;          /* options["id"] as read, carried for step 7.10 (owned) */
    JSValue suggested;   /* §3.4's sanitized suggestedName, or undefined (owned) */
    JSValue dismissed;   /* step 7.4's unknown (owned) */
    /* THE PICKED ENTRY'S PATH, held from step 7.9's selection to step 7.10's remember. It became a field when
       those two stopped being one stage: a value that survives a rest point cannot live in a C local, and it is
       owned here, so it is in `visit` — the one list a fork copies and a teardown discharges. */
    JSValue picked;
    JSValue cb[3];
    uint32_t sfx_valid;   /* unknown accept keys and suffixes this flow decided valid (PickerAsk) */
    JSValue sel_arms;     /* the selection's answers in question order (PickerSel), owned */
    JSValue sel_pred;     /* the predicate a parked selection question waits on, owned */
} PickerState;

static void fpk_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    PickerState *s = st;
    int k;

    if (!s->started)
        return;
    v->val(ctx, &s->promise);
    v->val(ctx, &s->funcs[0]);
    v->val(ctx, &s->funcs[1]);
    v->val(ctx, &s->value);
    v->val(ctx, &s->start_path);
    v->val(ctx, &s->accepts);
    v->val(ctx, &s->id);
    v->val(ctx, &s->suggested);
    v->val(ctx, &s->dismissed);
    v->val(ctx, &s->picked);
    v->val(ctx, &s->sel_arms);
    v->val(ctx, &s->sel_pred);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static JSValue fpk_dom_error(JSContext *ctx, const char *name, const char *msg)
{
    JSValue e;

    JS_ThrowDOMException(ctx, name, "%s", msg);
    e = JS_GetException(ctx);
    CHECK(!JS_IsUndefined(e), "file picker: a DOMException was built and no exception was live");
    return e;
}

/* §3.4's "If the suggestedName is deemed too dangerous, user agents should ignore or sanitize the suggested
   file name, similar to the sanitization done when fetching something as a download." HTML §4.10.5.1.17's
   sanitization is to drop PATH COMPONENTS, which is what core/file/file_system.c does at the device's own
   edge; the same rule here, and a name that is still not a §2.1 VALID FILE NAME afterwards is IGNORED — the
   standard's own first option, and the only one that keeps this model's invariant that every entry is
   reachable by name from its parent. OWNED (JS_FreeCString), or NULL. */
static const char *picker_sanitize_suggested(JSContext *ctx, JSValueConst v)
{
    const char *raw, *base;
    size_t len;

    if (!JS_IsString(v)) return NULL;
    raw = JS_ToCStringLen(ctx, &len, v);
    CHECK(raw != NULL, "file picker: `suggestedName` could not be read back after its declared conversion");
    base = strrchr(raw, '/');
    base = base ? base + 1 : raw;
    {
        const char *b2 = strrchr(base, '\\');

        if (b2) base = b2 + 1;
    }
    if (!file_system_valid_name(base, strlen(base))) {
        JS_FreeCString(ctx, raw);
        return NULL;
    }
    if (base != raw) {
        JSValue trimmed = JS_NewString(ctx, base);
        const char *out = JS_ToCString(ctx, trimmed);

        JS_FreeValue(ctx, trimmed);
        JS_FreeCString(ctx, raw);
        return out;
    }
    return raw;
}

static int fpk_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                    JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    PickerState *s = st;
    int magic = idl_step_magic(hdr);
    JSValueConst options = argc > 0 ? argv[0] : JS_UNDEFINED;
    bool ok = false;
    int rc;

    *presult = JS_UNDEFINED;

    if (!s->started) {
        int k;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->promise = s->funcs[0] = s->funcs[1] = s->value = JS_UNDEFINED;
        s->start_path = s->id = s->suggested = s->dismissed = s->picked = JS_UNDEFINED;
        s->accepts = s->sel_arms = s->sel_pred = JS_UNDEFINED;
        s->sfx_valid = 0;
        s->cphase = s->ua_phase = s->reject = 0;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        s->started = 1;
        /* THE CAPABILITY BEFORE THE FIRST THING THAT CAN FAIL — see the file header: Web IDL §3.7.7 makes an
           abrupt completion of a promise-returning operation a rejection, so every failure below settles this
           promise rather than throwing past the `.catch` the page wrote. */
        s->promise = JS_NewPromiseCapability(ctx, s->funcs);
        if (JS_IsException(s->promise)) return -1;
    }

    /* ONE STAGE'S BODY PER ENTRY. Every arm below ends in a return, so the driver is between any two of this
       algorithm's steps — which is what makes each of them a rest point rather than a label claiming to be
       one. FPK_SETTLE is the one arm reached by an ordinary fall-out (`goto reject`), and it too is entered on
       its own invocation. */
    switch (hdr->stage) {
    case FPK_ACCEPTS:
        /* NO STAGE BELOW BUT FPK_SETTLE IS A CALL-RESUME, so an incoming result belongs to nothing in them and
           is released rather than carried to the settle — the settle has its own stage and its own entry.
           Releasing JS_UNDEFINED is a no-op, which is what this is on every entry but a re-entry after an
           abandoned request. */
        JS_FreeValue(ctx, cb_result);
        /* STEP 2 — process accept types, which showDirectoryPicker does not perform (DirectoryPickerOptions
           declares no `types` and §3.5's steps do not list it).
           IT IS THE FIRST STEP OF THIS ALGORITHM THAT CAN THROW, and §3.7.7 makes that a REJECTION rather than
           a throw past the page's `.catch` — which is why the capability above is minted before this line and
           why every one of §3.2.1's TypeErrors lands in `reject` like any other failure. */
        if (magic != M_DIRECTORY) {
            PickerAsk ask = { hdr, &s->sfx_valid, 0 };

            rc = picker_process_accept_types(ctx, &ask, options, &s->accepts);
            if (rc > 0) return rc;   /* an unknown suffix's fork; the stage re-runs the pass */
            if (rc < 0) {
                s->value = JS_GetException(ctx);
                goto reject;
            }
        }
        STEP_GOTO(hdr->stage, FPK_STARTDIR, &s->cphase, &s->ua_phase, NULL);
        return JS_STEP_YIELD;

    case FPK_STARTDIR: {
        JSValue id_v, start_in;

        JS_FreeValue(ctx, cb_result);
        id_v = idl_dict_get(ctx, options, "id");
        /* `StartInDirectory` was converted with the options (IDL_ENUM_UNLESS_IFACE): a FileSystemHandle, one
           of the six WellKnownDirectory strings, or absent. */
        start_in = idl_dict_get(ctx, options, "startIn");
        DCHECK(JS_IsUndefined(start_in) || fs_handle_is(start_in) || JS_IsString(start_in),
               "File System Access §3.2.2's `startIn` reached the picker as neither a FileSystemHandle nor a "
               "WellKnownDirectory string — Web IDL §3.2.25 over the options member places only those");
        /* STEP 3 — determine the directory the picker will start in. */
        s->start_path = picker_starting_directory(ctx, id_v, start_in);
        JS_FreeValue(ctx, start_in);
        if (JS_IsUninitialized(s->start_path)) {
            s->start_path = JS_UNDEFINED;
            JS_FreeValue(ctx, id_v);
            s->value = JS_GetException(ctx);
            goto reject;
        }
        s->id = id_v;
        STEP_GOTO(hdr->stage, FPK_SUGGESTED, &s->cphase, &s->ua_phase, NULL);
        return JS_STEP_YIELD;
    }

    case FPK_SUGGESTED:
        JS_FreeValue(ctx, cb_result);
        if (magic == M_SAVE) {
            JSValue suggested_v = idl_dict_get(ctx, options, "suggestedName");
            const char *sug = picker_sanitize_suggested(ctx, suggested_v);

            JS_FreeValue(ctx, suggested_v);
            if (sug) {
                s->suggested = JS_NewString(ctx, sug);
                JS_FreeCString(ctx, sug);
            }
        }
        STEP_GOTO(hdr->stage, FPK_VERIFY, &s->cphase, &s->ua_phase, NULL);
        return JS_STEP_YIELD;

    case FPK_VERIFY:
        JS_FreeValue(ctx, cb_result);
        /* STEP 5 — §3.1's VERIFY, AND ITS STEPS 1 AND 2 ARE TWO CHECKS. "If environment's origin is an opaque
           origin, return a promise rejected with a SecurityError"; "if environment's origin is not same origin
           with environment's top-level origin, return a promise rejected with a SecurityError." They were one
           test here, and only by accident: while an origin was a serialization, same-origin-with-top answered
           false for an opaque origin, so step 2's predicate covered step 1's case. §7.1.1 step 1 makes an
           origin same origin with ITSELF — opaque included — so step 2 now answers TRUE for a top-level
           document with an opaque origin, and step 1 is the one that must refuse it. */
        if (origin_is_opaque(window_proxy_origin(document_window_proxy(ctx))) ||
            !window_proxy_same_origin_with_top(ctx)) {
            s->value = fpk_dom_error(ctx, "SecurityError",
                                     "a file picker may be shown only by a document whose origin is not opaque "
                                     "and is same origin with its top-level origin");
            goto reject;
        }
        STEP_GOTO(hdr->stage, FPK_ACTIVE, &s->cphase, &s->ua_phase, NULL);
        return JS_STEP_YIELD;

    case FPK_ACTIVE:
        JS_FreeValue(ctx, cb_result);
        /* §3.1's VERIFY step 4. */
        rc = user_activation_transient_run(ctx, hdr, &s->ua_phase, &ok);
        if (rc) return rc;
        if (!ok) {
            s->value = fpk_dom_error(ctx, "SecurityError",
                                     "showing a file picker requires transient user activation");
            goto reject;
        }
        /* STEP 7.4's `dismissed`, minted here so the fork at the next stage has an operand the SNAPSHOT
           carries. A starting directory with NOTHING SELECTABLE is not a second unknown but a decided one:
           there is nothing for step 7.5's prompt to offer, so no selection is reachable and the dismissal is
           the only completion — forking it would park a sibling flow that does what this one does. */
        s->dismissed = concolic_source_wrap(ctx, PICKER_DIALOG_SHAPE, PICKER_DIALOG_SRC, CONCOLIC_TYF_BOOLEAN,
                                            JS_FALSE);
        CHECK(!JS_IsException(s->dismissed), "file picker: the dialog's outcome could not be allocated");
        STEP_GOTO(hdr->stage, FPK_DIALOG, &s->cphase, &s->ua_phase, NULL);
        return JS_STEP_YIELD;

    case FPK_DIALOG: {
        int arm = 0;

        JS_FreeValue(ctx, cb_result);
        if (concolic_is(s->dismissed)) {
            rc = step_fork_run(ctx, hdr, s->dismissed, PICKER_DIALOG_OP, 2, JS_OUTCOME_REAL_UNSTATED, &arm);
            if (rc) return rc;
        } else {
            /* A host with no source overlay (a conformance run) gets the plain example back, so there is one
               completion and it is the one the modelled device produces. */
            arm = JS_ToBool(ctx, s->dismissed) ? 1 : 0;
        }
        if (arm != 0) {
            /* STEP 7.6 — "If dismissed is true ... reject p with an AbortError DOMException and abort." */
            s->value = fpk_dom_error(ctx, "AbortError", "the file picker was dismissed");
            goto reject;
        }
        STEP_GOTO(hdr->stage, FPK_SELECT, &s->cphase, &s->ua_phase, NULL);
        return JS_STEP_YIELD;
    }

    case FPK_SELECT: {
        JSValue result = JS_UNDEFINED;
        PickerSel sel;
        bool empty;

        JS_FreeValue(ctx, cb_result);
        if (JS_IsUndefined(s->sel_arms)) {
            s->sel_arms = JS_NewArray(ctx);
            CHECK(!JS_IsException(s->sel_arms), "file picker: OOM allocating the selection's answers");
        }
        if (!JS_IsUndefined(s->sel_pred)) {
            /* The answer to the question the last run parked on, recorded where the run will replay it. */
            int arm = 0;

            rc = step_tobool_run(ctx, hdr, s->sel_pred, PICKER_FILTER_OP, &arm);
            if (rc) return rc;
            JS_DefinePropertyValueUint32(ctx, s->sel_arms, picker_list_len(ctx, s->sel_arms), JS_NewBool(ctx, arm),
                                         JS_PROP_C_W_E);
            JS_FreeValue(ctx, s->sel_pred);
            s->sel_pred = JS_UNDEFINED;
        }
        sel = (PickerSel){ hdr, s->sel_arms, &s->sel_pred, 0, JS_NewArray(ctx) };
        CHECK(!JS_IsException(sel.held), "file picker: OOM allocating the selection's decided literals");
        /* STEPS 7.5-7.9. "If entry is deemed too sensitive or dangerous to be exposed to this website by the
           user agent" is a judgement this user agent makes for no entry: everything on this device was put
           there by the host through core/file/file_system.c's one edge, or written by the page itself, so
           there is no notion of sensitivity here to consult — and inventing one would suppress exactly the
           attacker-chosen file the device exists to deliver. */
        if (magic == M_SAVE) {
            const char *sug = JS_IsString(s->suggested) ? JS_ToCString(ctx, s->suggested) : NULL;

            rc = picker_select_save(ctx, &sel, s->start_path, s->accepts, sug, &result, &s->picked);
            if (sug) JS_FreeCString(ctx, sug);
            JS_FreeValue(ctx, sel.held);
            if (rc) return rc;   /* an unknown's question; the stage re-runs the selection */
            empty = JS_IsUninitialized(result);
            if (empty) result = JS_UNDEFINED;
        } else {
            bool multiple = (magic == M_OPEN && idl_dict_bool(ctx, options, "multiple"));
            JSValue list;

            rc = picker_select(ctx, &sel, s->start_path, s->accepts, magic, multiple, &list, &s->picked);
            JS_FreeValue(ctx, sel.held);
            if (rc) return rc;   /* an unknown's question; the stage re-runs the selection */
            empty = picker_list_len(ctx, list) == 0;
            if (magic == M_DIRECTORY) {
                /* §3.5 resolves with ONE FileSystemDirectoryHandle rather than with a list. */
                result = empty ? JS_UNDEFINED : JS_GetPropertyUint32(ctx, list, 0);
                JS_FreeValue(ctx, list);
            } else {
                result = list;
            }
        }
        if (empty) {
            /* STEP 7.6's other half — "or if the user dismissed the prompt without making a selection". */
            JS_FreeValue(ctx, result);
            JS_FreeValue(ctx, s->picked);
            s->picked = JS_UNDEFINED;
            s->value = fpk_dom_error(ctx, "AbortError",
                                     "the file picker was dismissed without a selection being made");
            goto reject;
        }
        s->value = result;                                        /* step 7.12's `result`, settled at the end */
        STEP_GOTO(hdr->stage, FPK_REMEMBER, &s->cphase, &s->ua_phase, NULL);
        return JS_STEP_YIELD;
    }

    case FPK_REMEMBER:
        JS_FreeValue(ctx, cb_result);
        /* STEP 7.10 — remember a picked directory, given options["id"], entries[0] and environment. */
        DCHECK(!JS_IsUndefined(s->picked),
               "a file picker made a selection and recorded no path for it — File System Access §3.3 step "
               "7.10 remembers the directory entries[0] was picked from, and the path is the only thing that "
               "names it");
        picker_remember(ctx, s->id, s->picked, magic == M_DIRECTORY);
        JS_FreeValue(ctx, s->picked);
        s->picked = JS_UNDEFINED;
        STEP_GOTO(hdr->stage, FPK_GRANT, &s->cphase, &s->ua_phase, NULL);
        return JS_STEP_YIELD;

    case FPK_GRANT:
        JS_FreeValue(ctx, cb_result);
        /* FILE SYSTEM ACCESS §3.1's GRANT, which is the sentence that makes the returned handle usable: "at
           the time the promise ... resolves, permission state for a descriptor with handle set to the returned
           handle, and mode set to read should be granted", and additionally readwrite for showSaveFilePicker. */
        if (magic == M_OPEN) {
            uint32_t i, n = 0;
            JSValue len_v = JS_GetPropertyStr(ctx, s->value, "length");

            JS_ToUint32(ctx, &n, len_v);
            JS_FreeValue(ctx, len_v);
            for (i = 0; i < n; i++) {
                JSValue h = JS_GetPropertyUint32(ctx, s->value, i);

                fs_access_grant(ctx, h, /*readwrite*/ false);
                JS_FreeValue(ctx, h);
            }
        } else {
            fs_access_grant(ctx, s->value, /*readwrite*/ magic == M_SAVE);
        }
        STEP_GOTO(hdr->stage, FPK_NOTIFY, &s->cphase, &s->ua_phase, NULL);
        return JS_STEP_YIELD;

    case FPK_NOTIFY:
        JS_FreeValue(ctx, cb_result);
        /* STEP 7.11 — "Perform the activation notification steps in global's browsing context." Its own note
           says what it is for: "this lets a website immediately perform operations on the returned handles
           that might require user activation, such as requesting more permissions" — which in this engine is
           §2.3.2's requestPermission, whose step 6 is the very transient-activation gate this restores. */
        user_activation_notify(ctx);
        STEP_GOTO(hdr->stage, FPK_SETTLE, &s->cphase, &s->ua_phase, NULL);
        return JS_STEP_YIELD;

    case FPK_SETTLE: {
        JSValue settled = JS_UNDEFINED;

        rc = step_call_run(ctx, &s->cphase, STEP_CB(s->cb), s->funcs[s->reject], JS_UNDEFINED, 1,
                           (JSValueConst *)&s->value, cb_result, &settled, out_cb, out_argc);
        if (rc > 0) return rc;
        JS_FreeValue(ctx, settled);
        *presult = s->promise;
        s->promise = JS_UNDEFINED;
        return JS_STEP_DONE;
    }
    }
    DFAIL("a file picker was stepped at a stage File System Access §3.3 through File System Access §3.5 does "
          "not declare");
    return -1;

reject:
    s->reject = 1;
    STEP_GOTO(hdr->stage, FPK_SETTLE, &s->cphase, &s->ua_phase, NULL);
    return JS_STEP_YIELD;
}

static const IdlStepDecl FPK_DECL = {
    /* No release. This WAS fpk_visit's list a second time, ending in `started = 0` — which lowered the very
       condition the visit reads, so the discharge that runs next walked away from a state holding all of it.
       The declaration is the one list; the teardown reads it after the completion is stated. */
    fpk_step, sizeof(PickerState), fpk_visit, NULL,
    "File System Access §3.3-§3.5 the local file system handle factories", FPK_STEPS
};

/* ---- the three option dictionaries -------------------------------------------------------------------------
 *
 * WEB IDL §3.2.17's READ ORDER IS THE DECLARATION'S ORDER: a dictionary's INHERITED members are read first and
 * each dictionary's own members LEXICOGRAPHICALLY among themselves. `OpenFilePickerOptions : FilePickerOptions`
 * therefore reads excludeAcceptAllOption, id, startIn, types (the base's four, sorted) and then multiple — an
 * order no single sorted list produces, which is what the `level` column exists to express.
 * `startIn` is `(WellKnownDirectory or FileSystemHandle)`, IDL_ENUM_UNLESS_IFACE.
 *   `types` WAS IDL_ANY AND IS NOW ITS DECLARED TYPE. It was declared at all — rather than left out — so that
 * a page passing one was SEEN rather than silently ignored, and the crash that saw it named what was missing.
 * What that crash named was wrong about this tree, and the correction is worth keeping because the METHOD is
 * what produced it: it said to BUILD `record<K, V>` over step_ownkeys_run and step_getownprop_run, and
 * core/idl_iter.c's RecordCursor already WAS that algorithm, with two live consumers. The clause was derived
 * from the submodule header's exports looking unused HERE, and never from a grep of the tree for a consumer of
 * them — a question asked about one file and written down as a claim about the whole checkout. It was wrong on
 * the day it was written and not merely stale, which is the reading that matters: nothing had moved, so the
 * enumeration was faulty rather than overtaken. */
/* `dictionary FilePickerAcceptType { USVString description = ""; record<USVString, (USVString or
   sequence<USVString>)> accept; };` — NEITHER MEMBER IS `required`, which the IDL says by writing neither
   keyword and which §3.2.1 relies on: a type carrying no `accept` has no entries for step 2.1 to walk and is
   an option that admits nothing, and a type carrying no `description` reaches step 2.4's "some user
   understandable string". Two members, lexicographically `accept` then `description` — which is the order
   §3.2.17 reads them in and therefore the order a page's getters observe.
   `description`'s `= ""` IS ITS IDL DEFAULT and is stated as one rather than left to the absent-member path,
   because §3.2.1 step 2.4 tests the description against the EMPTY STRING and an absent member would answer
   that test as undefined. */
/* §3.2.15's `I` for `StartInDirectory`'s interface arm. */
static bool picker_is_handle(JSContext *ctx, JSValueConst v)
{
    (void)ctx;
    return fs_handle_is(v);
}

static const IdlDictMember FILE_PICKER_ACCEPT_TYPE_MEMBERS[] = {
    { "accept",      IDL_RECORD_USVSTRING_STRING_OR_SEQUENCE, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
    { "description", IDL_USVSTRING, false, NULL, 0, NULL, IDL_DEFAULT_STRING, "" },
};
static const IdlDictDecl FILE_PICKER_ACCEPT_TYPE_DECL = {
    "FilePickerAcceptType", FILE_PICKER_ACCEPT_TYPE_MEMBERS,
    (int)(sizeof FILE_PICKER_ACCEPT_TYPE_MEMBERS / sizeof *FILE_PICKER_ACCEPT_TYPE_MEMBERS)
};

static const IdlDictMember OPEN_OPTIONS[] = {
    { "excludeAcceptAllOption", IDL_BOOLEAN, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
    { "id",                     IDL_DOMSTRING, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
    { "startIn",                IDL_ENUM_UNLESS_IFACE, false, WELL_KNOWN_DIRECTORY, 0, NULL, IDL_DEFAULT_NONE,
                                NULL, 0, NULL, picker_is_handle, "FileSystemHandle" },
    { "types",                  IDL_SEQUENCE_DICT, false, NULL, 0, &FILE_PICKER_ACCEPT_TYPE_DECL,
                                                                       IDL_DEFAULT_NONE, NULL },
    { "multiple",               IDL_BOOLEAN,  false, NULL, 1, NULL, IDL_DEFAULT_NONE, NULL }
};
static const IdlDictMember SAVE_OPTIONS[] = {
    { "excludeAcceptAllOption", IDL_BOOLEAN, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
    { "id",                     IDL_DOMSTRING, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
    { "startIn",                IDL_ENUM_UNLESS_IFACE, false, WELL_KNOWN_DIRECTORY, 0, NULL, IDL_DEFAULT_NONE,
                                NULL, 0, NULL, picker_is_handle, "FileSystemHandle" },
    { "types",                  IDL_SEQUENCE_DICT, false, NULL, 0, &FILE_PICKER_ACCEPT_TYPE_DECL,
                                                                       IDL_DEFAULT_NONE, NULL },
    { "suggestedName",          IDL_USVSTRING_NULLABLE, false, NULL, 1, NULL, IDL_DEFAULT_NONE, NULL }
};
/* DirectoryPickerOptions inherits from nothing, so its three are one lexicographic list. `mode` is read and
   converted here even though §3.5's steps never consult it: the conversion is OBSERVABLE — `mode: "bogus"` is
   a TypeError before the picker is shown — and its effect on what the returned handle may do is §3.5's own
   note that "the user agent can combine read and write permission requests on this handle into one subsequent
   prompt", which is a prompt this agent does not combine. */
static const IdlDictMember DIRECTORY_OPTIONS[] = {
    { "id",      IDL_DOMSTRING, false, NULL,           0, NULL, IDL_DEFAULT_NONE,   NULL },
    { "mode",    IDL_ENUM,      false, FS_MODE_VALUES, 0, NULL, IDL_DEFAULT_STRING, "read" },
    { "startIn", IDL_ENUM_UNLESS_IFACE, false, WELL_KNOWN_DIRECTORY, 0, NULL, IDL_DEFAULT_NONE, NULL, 0, NULL,
                 picker_is_handle, "FileSystemHandle" }
};

static void file_picker_install_realm(JSContext *ctx)
{
    JSValue global = JS_GetGlobalObject(ctx);

    DCHECK(g_id_open >= 0, "File System Access §3's factories were installed before file_picker_init declared "
                           "them");
    /* The whole partial interface is `[SecureContext]`, and Web IDL §3.3.13 REMOVES a member in a non-secure
       realm rather than making it throw — `'showOpenFilePicker' in window` is what a bundle feature-detects
       with, and the three answers (absent, throwing, undefined) are three different branches. It is also what
       keeps this consistent with the handles themselves, which core/file/file_system_handle.c does not build
       in such a realm at all. */
    idl_install_method_exposed(ctx, global, "showOpenFilePicker", g_id_open, IDL_SECURE_CONTEXT);
    idl_install_method_exposed(ctx, global, "showSaveFilePicker", g_id_save, IDL_SECURE_CONTEXT);
    idl_install_method_exposed(ctx, global, "showDirectoryPicker", g_id_directory, IDL_SECURE_CONTEXT);
    JS_FreeValue(ctx, global);
}

void file_picker_init(JSContext *ctx)
{
    static const IdlArgType OPTS_ONLY[] = { IDL_DICT };

    DCHECK(g_id_open < 0, "file_picker_init ran twice — the three members' pool ids and File System Access "
                          "§3.2.2's map are the AGENT's");
    g_rt = JS_GetRuntime(ctx);
    /* §3.2.2's MAP, BUILT AT THE PRE-BOOT BASELINE. A map allocated lazily inside a flow would be that flow's
       own object and no sibling would ever see what it remembered. */
    g_recent = JS_NewObject(ctx);
    CHECK(!JS_IsException(g_recent),
          "File System Access §3.2.2's recently picked directory map could not be allocated");
    /* ALL THREE RETURN A PROMISE TYPE, so Web IDL §3.7.7 Operations' create an operation function turns EVERY
       abrupt completion of the call into a rejection — the receiver check, the arity, the dictionary
       conversion and the algorithm alike. The body already mints its capability before its own first failure
       and settles rather than throws (see fpk_step); what it cannot reach is everything BEFORE it runs, and
       `showOpenFilePicker(5)` is exactly that — Web IDL §3.2.17 Dictionary types: "If jsDict is not an Object
       and jsDict is neither undefined nor null, then throw a TypeError", a throw the page must instead see
       through the `.catch` it wrote. */
    g_id_open = idl_method_id_step(ctx, OPTS_ONLY, 1, OPEN_OPTIONS,
                                   (int)(sizeof OPEN_OPTIONS / sizeof OPEN_OPTIONS[0]), &FPK_DECL, M_OPEN);
    idl_optional_from(0);
    idl_returns_promise();   /* §3.3: `Promise<sequence<FileSystemFileHandle>> showOpenFilePicker(…)` */
    g_id_save = idl_method_id_step(ctx, OPTS_ONLY, 1, SAVE_OPTIONS,
                                   (int)(sizeof SAVE_OPTIONS / sizeof SAVE_OPTIONS[0]), &FPK_DECL, M_SAVE);
    idl_optional_from(0);
    idl_returns_promise();   /* §3.4: `Promise<FileSystemFileHandle> showSaveFilePicker(…)` */
    g_id_directory = idl_method_id_step(ctx, OPTS_ONLY, 1, DIRECTORY_OPTIONS,
                                        (int)(sizeof DIRECTORY_OPTIONS / sizeof DIRECTORY_OPTIONS[0]),
                                        &FPK_DECL, M_DIRECTORY);
    idl_optional_from(0);
    idl_returns_promise();   /* §3.5: `Promise<FileSystemDirectoryHandle> showDirectoryPicker(…)` */
    /* THE SECTION NUMBERS THESE THREE LABELS CARRIED WERE §3.1/§3.2/§3.3, WHICH ARE Local File System
       Permissions, File picker options AND showOpenFilePicker — off by two in one direction, which is what a
       renumbered living draft looks like from inside a file that recorded the number and not the title. The
       titles are here so the next such move is visible instead of silent. */
    agent_state_id("file_picker", &g_id_open,
                   "§3.3 The showOpenFilePicker() method's machine, and the declaration latch");
    agent_state_id("file_picker", &g_id_save, "§3.4 The showSaveFilePicker() method's machine");
    agent_state_id("file_picker", &g_id_directory, "§3.5 The showDirectoryPicker() method's machine");
    agent_state_value("file_picker", &g_recent, "§3.2.2's recently-picked directory map");
    agent_state_ptr("file_picker", &g_rt, "the runtime §3.2.2's map was allocated in");
    /* THE THREE MEMBERS ARE `partial interface Window`'s AND EVERY REALM IS A WINDOW, so they are declared
       into core/realm.h's one list rather than installed by each host: a `file_picker_install` line hand-copied
       into each host's realm builder is exactly the list that file exists to abolish, and a realm missing from
       one copy would silently have no pickers with nothing to say so. */
    realm_declare_intrinsic(file_picker_install_realm);
}

void file_picker_free(void)
{
    if (g_id_open < 0)
        return;
    DCHECK(g_rt != NULL,
           "File System Access §3.2.2's map was built without recording the runtime that owns it");
    JS_FreeValueRT(g_rt, g_recent);
    g_recent = JS_UNDEFINED;
    g_id_open = g_id_save = g_id_directory = -1;
    g_rt = NULL;
}
