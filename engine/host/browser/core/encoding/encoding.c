/* TextEncoder AND TextDecoder — the Encoding Standard §7.
 *
 * WHY IT IS BUILT NOW. It is what twelve of the remaining wpt Blob failures name, and it is what a bundle
 * reaches for the moment it touches bytes — `new TextDecoder().decode(await res.arrayBuffer())` is the ordinary
 * way to read a binary reply, and a page that calls it against an absent global aborts its own boot.
 *
 * EVERY SECTION NUMBER BELOW NAMES THE Encoding Standard UNLESS ANOTHER STANDARD IS WRITTEN IN FRONT OF IT,
 * and this file's numbers were SHIFTED for every legacy family until the standard gained an index row in
 * engine/citegen.mjs. The shape of the mistake is worth keeping because nothing about it is specific to this
 * file: the standard numbers utf-8 as a FAMILY — §8 "The encoding", §9 "Legacy single-byte encodings", §10 and
 * §11 "Legacy multi-byte Chinese (simplified)/(traditional) encodings", §12 "Legacy multi-byte Japanese
 * encodings", §13 "Legacy multi-byte Korean encodings", §14 "Legacy miscellaneous encodings" — so counting the
 * legacy families and forgetting that utf-8 is one of them puts every number after it one heading late, and each of
 * those wrong numbers is a REAL section of this same standard naming a DIFFERENT decoder. §11.1.1 for gb18030
 * is "Big5 decoder"; §12.1.1 for Big5 is "EUC-JP decoder"; §14.1.1 for EUC-KR is "replacement decoder". A
 * number the standard does not have is caught by a reader; a number it has, naming the neighbour, is not.
 *
 * THE DECODERS ARE THE STANDARD'S, STATE MACHINE BY STATE MACHINE. §8.1.1 "UTF-8 decoder" is written here as the
 * three-variable machine the standard writes (bytes-needed, bytes-seen, and the lower/upper bound the NEXT byte
 * must fall in) rather than as a switch over sequence lengths — because that is what makes an overlong
 * encoding, a surrogate encoded in three bytes, and a truncated sequence at the end of a STREAMING chunk each
 * come out as the error the standard says and not as a code point.
 *
 * THE MULTI-BYTE CJK DECODERS ARE BUILT — Big5, EUC-JP, EUC-KR, gb18030/GBK, ISO-2022-JP and Shift_JIS each
 * run their own algorithm over the standard's index, dispatched beside the single-byte arm below. This banner
 * once headed a paragraph naming those six as WHAT IS ABSENT, and it outlived them: the header said they were
 * unwritten while the crash at the end of that same dispatch said every encoding the standard names now has a
 * decoder, so one component stated both, and a reader who trusted the banner would have set out to write six
 * decoders that were already here.
 * THE GENERAL RULE THIS IS AN INSTANCE OF: a statement about what this tree CONTAINS is true when written and
 * wrong soon after, so when you build a capability, delete the crash that named it AND the prose that agreed
 * with it in the same diff — and before writing what such a note asks for, grep for the entry it names.
 * THE RETIRED SENTENCES ARE NOT REPRODUCED HERE, and that is the same rule one turn further on: a specimen of
 * deleted prose is a COORDINATE, it teaches nothing the shape above does not, and quoted beside a spec citation
 * it is indistinguishable — to a reader and to engine/citegen.mjs alike — from a quotation of the standard. */
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "solver/cow.h"
#include "solver/c_alloc.h"
#include "solver/concolic.h"
#include "core/encoding/encoding.h"
#include "core/encoding/encoding_table.h"
#include "core/timing/thread_work.h"
#include "core/idl_args.h"
#include "core/idl_to_js.h"
#include "core/agent_state.h"
#include "core/realm.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include <lexbor/encoding/encoding.h>   /* §9-§15's encoders, which encoding_encode drives */

/* ---- §4.2's "get an encoding" ------------------------------------------------------------------------------
 *
 * Strip leading and trailing ASCII whitespace, ASCII-lowercase, and look the result up. The table is sorted, so
 * this is a binary search rather than 228 comparisons per call. Returns -1 for failure, which is the page's
 * RangeError. */
static int encoding_get(const char *label, size_t len)
{
    char buf[64];
    size_t i, n = 0;
    int lo = 0, hi = ENCODING_LABEL_N - 1;

    while (len && (label[0] == 0x09 || label[0] == 0x0A || label[0] == 0x0C || label[0] == 0x0D ||
                   label[0] == 0x20)) { label++; len--; }
    while (len && (label[len - 1] == 0x09 || label[len - 1] == 0x0A || label[len - 1] == 0x0C ||
                   label[len - 1] == 0x0D || label[len - 1] == 0x20)) len--;
    /* The longest label the standard lists is 19 characters; anything longer cannot match, and refusing it
       here is what keeps this buffer a fixed size rather than an allocation per lookup. */
    if (len >= sizeof buf) return -1;
    for (i = 0; i < len; i++)
        buf[n++] = (label[i] >= 'A' && label[i] <= 'Z') ? (char)(label[i] - 'A' + 'a') : label[i];
    buf[n] = 0;
    while (lo <= hi) {
        int mid = (lo + hi) / 2;
        /* COMPARED WITH ITS LENGTH, not as a C string. A label may contain a NUL — wpt tests every one of the
           228 with U+0000 prepended, appended and both — and `strcmp` stops there, so `"utf-8\0"` compared
           EQUAL to `utf-8` and constructed a decoder where the standard has a RangeError. The ordering is
           still strcmp's, which is what the sorted table was built with: compare the common prefix, and the
           shorter string sorts first. */
        size_t tlen = strlen(ENCODING_LABELS[mid].label);
        size_t common = n < tlen ? n : tlen;
        int c = common ? memcmp(buf, ENCODING_LABELS[mid].label, common) : 0;
        if (c == 0) c = n < tlen ? -1 : (n > tlen ? 1 : 0);
        if (c == 0) return (int)ENCODING_LABELS[mid].id;
        if (c < 0) hi = mid - 1; else lo = mid + 1;
    }
    return -1;
}

/* ---- the output buffer -------------------------------------------------------------------------------------
 *
 * Every decoder emits SCALAR VALUES — the standard's error handling turns a lone surrogate into U+FFFD before
 * it can reach the output — so the result is always well-formed UTF-8 and JS_NewStringLen is the right way to
 * hand it over. */
/* WHO OWNS THE BYTES, WHICH IS WHAT DECIDES THE ALLOCATOR AND IS NOT A PREFERENCE. §6's hooks for standards
   run with no realm at all — the header says so in its own words, "they hold their strings as UTF-8 BYTES and
   run in C with no realm to throw into" — and they hand a libc block back to a C caller, which is the contract
   every one of their declarations states. §7.2's decode() accumulates into a STEP MACHINE'S STATE, and that
   state's buffers are the ENGINE's: quickjs.c's js_step_visit_dup_buf clones with js_malloc and
   js_step_visit_free_buf releases with js_free, so a libc block declared to a `visit` would be cloned by one
   allocator and freed by another. `ctx` NULL is the realm-less owner and non-NULL is the engine's; it is a
   field rather than two buffer types because the OUTPUT is one thing and only its owner differs. */
typedef struct { char *b; size_t n, cap; JSContext *ctx; } EncBuf;

/* RELEASE AN EncBuf THROUGH THE ALLOCATOR THAT GREW IT. One spelling, because `free(o.b)` is the intuitive
   one and is correct for exactly the realm-less owners — so a buffer that gains a `ctx` later would be freed
   by the wrong allocator at whichever of the five sites was not changed with it. */
static void dec_buf_free(EncBuf *o)
{
    if (o->ctx) js_free(o->ctx, o->b); else free(o->b);
    o->b = NULL;
    o->n = o->cap = 0;
}

static void enc_put_scalar(EncBuf *o, uint32_t cp)
{
    if (o->n + 4 > o->cap) {
        size_t want = o->cap ? o->cap * 2 : 64;
        char *g = o->ctx ? js_realloc(o->ctx, o->b, want) : lexbor_realloc(o->b, want);
        CHECK(g, "encoding: OOM decoding");
        o->b = g;
        o->cap = want;
    }
    if (cp < 0x80) {
        o->b[o->n++] = (char)cp;
    } else if (cp < 0x800) {
        o->b[o->n++] = (char)(0xC0 | (cp >> 6));
        o->b[o->n++] = (char)(0x80 | (cp & 0x3F));
    } else if (cp < 0x10000) {
        o->b[o->n++] = (char)(0xE0 | (cp >> 12));
        o->b[o->n++] = (char)(0x80 | ((cp >> 6) & 0x3F));
        o->b[o->n++] = (char)(0x80 | (cp & 0x3F));
    } else {
        o->b[o->n++] = (char)(0xF0 | (cp >> 18));
        o->b[o->n++] = (char)(0x80 | ((cp >> 12) & 0x3F));
        o->b[o->n++] = (char)(0x80 | ((cp >> 6) & 0x3F));
        o->b[o->n++] = (char)(0x80 | (cp & 0x3F));
    }
}

/* §4.1 "Encoders and decoders"' PROCESS AN ITEM, ASSERTED AT THE STANDARD'S OWN STEP. "Otherwise, if result
   is one or more items: Assert: encoderDecoder is not a decoder instance or result does not contain any
   surrogates. Push result to output." This IS that push, so this is where that assertion belongs — and a code
   point above U+10FFFF is not a code point at all, which makes the condition infra's "scalar value".
   IT REPLACES A SECOND COMPLETE DECODE DOWNSTREAM. core/loader/script_fetch.c asserted the same fact by
   running encoding_is_scalar_value_string over the FINISHED output — a whole fatal-mode pass, with its own
   allocation, over every byte of every script this engine fetches, in the DEV build that every measurement in
   this project is taken in. The two verdicts are the same verdict and the equivalence is exact in both
   directions, which is why the downstream pass could go rather than being kept beside this: enc_put_scalar
   emits the minimal UTF-8 form of whatever it is handed, so the output is ill-formed exactly when some code
   point reaching here was not a scalar value. A surrogate becomes `ED A0 80`..`ED BF BF`, which §8.1.1's
   machine refuses at its `b == 0xED` bound of 0x9F; a value in U+110000..U+13FFFF becomes an 0xF4 lead with a
   continuation above that lead's 0x8F bound; and anything higher leads with 0xF5 or more, which §8.1.1 admits
   at no lead at all. So the invariant is now true BY CONSTRUCTION at the point of production rather than
   re-measured at one of five consumers.
   A MACRO AND NOT A LINE INSIDE THE FUNCTION, because DCHECK stamps the file and line it is WRITTEN at and
   sixty-odd handler sites reach this one: expanded here, the abort names the §8/§10/§11/§12/§13/§14 handler
   that computed the value, which is the only address a reader can act on. */
#define enc_put(o_, cp_) do {                                                                              \
        const uint32_t enc_put_cp_ = (uint32_t)(cp_);                                                      \
                                                                                                           \
        DCHECK(enc_put_cp_ <= 0x10FFFFu && (enc_put_cp_ < 0xD800u || enc_put_cp_ > 0xDFFFu),               \
               "a decoder's handler answered a code point that is not a scalar value — §4.1's process an "  \
               "item asserts that a DECODER instance's result contains no surrogates, and infra admits no "  \
               "code point above U+10FFFF, so the output of this decode would not be well-formed UTF-8 and " \
               "the string it becomes is one no browser produces. Every handler in this file either pushes " \
               "a byte below 0x80, an entry of the standard's own index, or a value it computed from the "   \
               "standard's ranges — so this is one of those three computing outside the scalar values");    \
        enc_put_scalar((o_), enc_put_cp_);                                                                 \
    } while (0)

/* ---- §7.2 "Interface TextDecoder" --------------------------------------------------------------------------- */

/* §12.2.1 "ISO-2022-JP decoder"'s MODES. They are the standard's own states, named as it names them. */
enum { JIS_ASCII = 0, JIS_ROMAN, JIS_KATAKANA, JIS_LEAD, JIS_TRAIL, JIS_ESC_START, JIS_ESC };

/* THE DECODER'S STATE, which is what makes `stream: true` work: a sequence split across two calls resumes in
   the middle. THE ALGORITHM THAT DOES THAT IS NOT A FLUSH AND IS NOT §7.1's — §7.1 "Interface mixin
   TextDecoderCommon" defines "serialize I/O queue", which walks the decoded SCALAR VALUES and drops a leading
   BOM and flushes nothing at all. What holds the half-read sequence is §7.2's decode(input, options): step 2
   sets `do not flush` to options["stream"], step 1 rebuilds the decoder only when `do not flush` is false, and
   step 5.2 returns early on end-of-queue while it is true — so the incomplete tail is turned into an error by
   the first call that arrives WITHOUT `stream`, at step 5.3's "processing an item". (A prior version of this
   comment named an algorithm called "serialize stream", which occurs nowhere in the standard.) */
typedef struct EncDecoder {
    EncodingId enc;
    uint8_t fatal, ignore_bom, bom_seen;
    /* §14.1.1's "replacement error returned", which is the whole state the replacement decoder has: it answers
       ONE error for a non-empty sequence and `finished` for everything after it. */
    uint8_t rep_error_returned;
    /* §8.1.1 "UTF-8 decoder"'s machine: how many continuation bytes are still owed, how many have been seen,
       the code point so far, and the range the NEXT byte must fall in (which is what rejects an overlong
       sequence and a surrogate without a table of special cases). */
    uint32_t cp;
    uint8_t needed, seen, lo, hi;
    /* The UTF-16 machines' half-read unit and pending lead surrogate, for the same reason. */
    int16_t half;          /* -1 when no byte is held */
    int32_t lead_surrogate; /* -1 when none */
    /* §10.2.1 "gb18030 decoder"'s three held bytes. The standard names them gb18030 first/second/third and
       tests each against 0, so 0 IS the "nothing held" value rather than a separate flag — a byte of 0x00
       never reaches them because the machine only holds bytes in 0x81..0xFE and 0x30..0x39. */
    uint8_t gb_first, gb_second, gb_third;
    /* §11/§12/§13's single held LEAD byte — Big5's, EUC-JP's, Shift_JIS's and EUC-KR's — and EUC-JP's jis0212
       flag, the one bit that decides which of two indexes its pointer is looked up in. §12.2.1's ISO-2022-JP
       is the one with a state rather than a lead:
       its escape sequences switch the whole decoder between ASCII, Roman, Katakana and two-byte modes, and
       `jis_out` is the state it returns to when an escape turns out not to be one. */
    uint8_t mb_lead, jis0212;
    uint8_t jis_state, jis_out, jis_lead, jis_output_flag;
    /* THE STANDARD'S "prepend to the stream". Every decoder here has a step that re-reads a byte it has
       already taken — UTF-8 recovering from a truncated sequence, UTF-16 orphaning a lead surrogate, gb18030
       giving back a whole held sequence — and a byte's INDEX in the caller's buffer is the wrong way to say
       that: the byte may have come from a PREVIOUS decode() call, where there is no index to go back to. The
       three of them held it as `i--` / `i -= 2` and a DCHECK that a stream split would have fired. This is a
       queue, and it is where they push back to. Three bytes is gb18030's worst case, which is the platform's. */
    uint8_t back[3], nback;
} EncDecoder;
/* §7.2 TextDecoder's record: `this's decoder`, and the identity of the bytes that decoder holds. A sequence
   held across `stream: true` calls is decoded by a later call, so where it came from unknown bytes that call's
   output is derived from them. `held` is the operands (concolic_buffer_operands' spelling, in byte order) of
   every unknown input since the decoder was last fresh, or JS_UNDEFINED when it holds nothing or holds only
   known bytes; `held_example` says those inputs' bytes were their examples. */
typedef struct {
    EncDecoder dec;
    JSValue    held;
    uint8_t    held_example;
} TextDecoderRec;
/* What the record owns, for its copy-on-write capture: `held`, which gc_mark and the finalizer also walk. */
static const uint16_t TEXT_DECODER_REC_OFF[] = { offsetof(TextDecoderRec, held) };
static const CowRecord TEXT_DECODER_REC = { sizeof(TextDecoderRec), TEXT_DECODER_REC_OFF, 1 };

static JSClassID g_dec_class;
static JSClassID g_enc_class;
/* THE AGENT'S POOL ENTRIES — the OBJECTS they are installed as are each realm's. */
static int       g_id_decode = -1, g_id_encode = -1, g_id_encode_into = -1;
static JSRuntime *g_enc_rt;
static int       g_dec_ctor_stepid = -1, g_enc_ctor_stepid = -1;

/* THIS MAY NOT LOOK THE CLASS ID UP, because the collector runs AFTER core/platform.h's release column —
   every host's teardown is platform_agent_free(), JS_RunGC, JS_FreeRuntime in that order — and §7.2's class
   id is agent state the `encoding` row's release now puts back at 0. `JS_GetOpaque(val, g_dec_class)` here
   would be `JS_GetOpaque(val, 0)`, NULL for every live TextDecoder, and enc_decoder_free would be handed
   NULL: the decoder record leaks, silently in dev AND release, because a malloc'd block appears in neither of
   JS_FreeRuntime's censuses. The id is not needed — the collector dispatched here THROUGH the class, so it is
   a fact this function already has. See core/agent_state.h's closing paragraph.
   §7.4's finalizer below needs no such repair and is left alone: it reads no opaque at all, because §7.3
   makes a TextEncoder's encoding always UTF-8 and the object holds nothing. */
static void decoder_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id = 0;
    TextDecoderRec *rec = JS_GetAnyOpaque(val, &id);

    (void)id;
    JS_FreeValueRT(rt, rec->held);
    c_free_record(rec);
}

static void decoder_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID id = 0;
    TextDecoderRec *rec = JS_GetAnyOpaque(val, &id);

    (void)id;
    JS_MarkValue(rt, rec->held, mark_func);
}

static void encoder_finalizer(JSRuntime *rt, JSValue val)
{
    (void)rt; (void)val;   /* a TextEncoder holds no state: §7.3 makes its encoding always UTF-8 */
}

static void decoder_reset(EncDecoder *d)
{
    d->cp = 0;
    d->needed = d->seen = 0;
    d->lo = 0x80;
    d->hi = 0xBF;
    d->half = -1;
    d->lead_surrogate = -1;
    d->bom_seen = 0;
    d->rep_error_returned = 0;
    d->gb_first = d->gb_second = d->gb_third = 0;
    d->nback = 0;
    d->mb_lead = d->jis0212 = 0;
    d->jis_state = d->jis_out = JIS_ASCII;
    d->jis_lead = d->jis_output_flag = 0;
}

/* THE STANDARD'S "prepend to the stream", in order: the first byte pushed is the first re-read. */
static void dec_push_back(EncDecoder *d, uint8_t b)
{
    DCHECK(d->nback < sizeof d->back, "a decoder pushed back more bytes than the queue holds");
    d->back[d->nback++] = b;
}

/* §8.1.1 "UTF-8 decoder", byte by byte. Returns 0 on success; -1 means the byte was an ERROR, and `*prepeat` says
   the byte must be reprocessed after it (which is how the standard recovers from a truncated sequence without
   swallowing the byte that ended it). */
static int utf8_step(EncDecoder *d, uint8_t b, EncBuf *o, int *prepeat, int fatal)
{
    *prepeat = 0;
    if (d->needed == 0) {
        if (b <= 0x7F) { enc_put(o, b); return 0; }
        if (b >= 0xC2 && b <= 0xDF) { d->needed = 1; d->cp = b & 0x1F; return 0; }
        if (b >= 0xE0 && b <= 0xEF) {
            if (b == 0xE0) d->lo = 0xA0;         /* rejects the overlong three-byte forms */
            if (b == 0xED) d->hi = 0x9F;         /* rejects a surrogate encoded as three bytes */
            d->needed = 2;
            d->cp = b & 0x0F;
            return 0;
        }
        if (b >= 0xF0 && b <= 0xF4) {
            if (b == 0xF0) d->lo = 0x90;
            if (b == 0xF4) d->hi = 0x8F;         /* rejects anything above U+10FFFF */
            d->needed = 3;
            d->cp = b & 0x07;
            return 0;
        }
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    }
    if (b < d->lo || b > d->hi) {
        /* The sequence is broken. The standard RESTORES the machine and reprocesses this byte, so a lead byte
           that interrupts a sequence starts its own rather than being eaten by the error. */
        d->cp = 0;
        d->needed = d->seen = 0;
        d->lo = 0x80;
        d->hi = 0xBF;
        *prepeat = 1;
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    }
    d->lo = 0x80;
    d->hi = 0xBF;
    d->cp = (d->cp << 6) | (b & 0x3F);
    d->seen++;
    if (d->seen != d->needed) return 0;
    enc_put(o, d->cp);
    d->cp = 0;
    d->needed = d->seen = 0;
    return 0;
}

/* §14.2.1 "shared UTF-16 decoder". One machine, `be` deciding the byte order — which is the standard's own
   shape rather than this file's economy: §14.3.1 "UTF-16BE decoder" is one sentence saying the shared decoder
   with `is UTF-16BE decoder` set to true, and §14.4.1 "UTF-16LE decoder" is one sentence saying the shared
   decoder. */
static int utf16_step(EncDecoder *d, uint8_t b, EncBuf *o, int *prepeat, int fatal, int be)
{
    uint32_t unit;
    uint8_t first;

    *prepeat = 0;
    if (d->half < 0) { d->half = b; return 0; }
    first = (uint8_t)d->half;
    unit = be ? (uint32_t)(((uint32_t)first << 8) | b) : (uint32_t)(((uint32_t)b << 8) | (uint32_t)first);
    d->half = -1;
    if (d->lead_surrogate >= 0) {
        int32_t lead = d->lead_surrogate;
        d->lead_surrogate = -1;
        if (unit >= 0xDC00 && unit <= 0xDFFF) {
            enc_put(o, 0x10000 + ((uint32_t)(lead - 0xD800) << 10) + (unit - 0xDC00));
            return 0;
        }
        /* A lead with no trail: the standard emits an error for the LEAD and reprocesses these two bytes —
           BOTH of them, which is why they are pushed back here, where they are still known. The caller used to
           un-index them instead, and a unit split across two decode() calls has no index to go back to. */
        dec_push_back(d, first);
        dec_push_back(d, b);
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    }
    if (unit >= 0xD800 && unit <= 0xDBFF) { d->lead_surrogate = (int32_t)unit; return 0; }
    if (unit >= 0xDC00 && unit <= 0xDFFF) {
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    }
    enc_put(o, unit);
    return 0;
}

/* §5's "index gb18030 ranges code point". The ranges are walked in the standard's own order, which is what
   makes the two special cases in front of the walk the standard's rather than an optimisation: a pointer inside
   the hole between the BMP and the astral ranges maps to nothing, and 7457 is the one entry the ranges
   themselves get wrong. Returns 0 for "maps to nothing" — U+0000 is not a value this can answer. */
static uint32_t gb18030_ranges_code_point(uint32_t pointer)
{
    uint32_t offset = 0, cp_offset = 0;
    int i;

    if ((pointer > 39419 && pointer < 189000) || pointer > 1237575) return 0;
    if (pointer == 7457) return 0xE7C7;
    for (i = 0; i < ENCODING_GB18030_RANGES_N; i++) {
        if (ENCODING_GB18030_RANGES[i].pointer > pointer) break;
        offset = ENCODING_GB18030_RANGES[i].pointer;
        cp_offset = ENCODING_GB18030_RANGES[i].code_point;
    }
    return cp_offset + pointer - offset;
}

/* §10.2.1 "gb18030 decoder", byte by byte — and the one in this file whose state is THREE held bytes, because
 * the four-byte form is a range lookup that cannot be recognised until its fourth byte.
 *
 * Bytes the machine held but then finds do not belong to a sequence are PUSHED BACK rather than swallowed, so
 * a truncated sequence followed by an ASCII byte emits an error AND that byte. Returns -1 for an error. */
static int gb18030_step(EncDecoder *d, uint8_t b, EncBuf *o, bool fatal)
{
    uint32_t pointer, cp;
    uint8_t lead, offset;

    if (d->gb_third != 0) {
        if (b < 0x30 || b > 0x39) {
            dec_push_back(d, d->gb_second);   /* §10.2.1 prepends second, third and this byte */
            dec_push_back(d, d->gb_third);
            dec_push_back(d, b);
            d->gb_first = d->gb_second = d->gb_third = 0;
            if (!fatal) enc_put(o, 0xFFFD);
            return -1;
        }
        pointer = ((uint32_t)(d->gb_first - 0x81)) * (10u * 126u * 10u)
                + ((uint32_t)(d->gb_second - 0x30)) * (10u * 126u)
                + ((uint32_t)(d->gb_third - 0x81)) * 10u
                + (uint32_t)(b - 0x30);
        d->gb_first = d->gb_second = d->gb_third = 0;
        cp = gb18030_ranges_code_point(pointer);
        if (!cp) { if (!fatal) enc_put(o, 0xFFFD); return -1; }
        enc_put(o, cp);
        return 0;
    }
    if (d->gb_second != 0) {
        if (b >= 0x81 && b <= 0xFE) { d->gb_third = b; return 0; }
        dec_push_back(d, d->gb_second);   /* §10.2.1 prepends second and this byte */
        dec_push_back(d, b);
        d->gb_first = d->gb_second = 0;
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    }
    if (d->gb_first != 0) {
        if (b >= 0x30 && b <= 0x39) { d->gb_second = b; return 0; }
        lead = d->gb_first;
        d->gb_first = 0;
        offset = b < 0x7F ? 0x40 : 0x41;
        if ((b >= 0x40 && b <= 0x7E) || (b >= 0x80 && b <= 0xFE)) {
            pointer = ((uint32_t)(lead - 0x81)) * 190u + (uint32_t)(b - offset);
            if ((int)pointer < ENCODING_GB18030_N && ENCODING_GB18030[pointer]) {
                enc_put(o, ENCODING_GB18030[pointer]);
                return 0;
            }
        }
        /* §10.2.1: an ASCII byte that ended a truncated sequence is RE-READ, so `\x81a` is an error followed
           by `a` rather than an error that ate it. */
        if (b < 0x80) dec_push_back(d, b);
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    }
    if (b < 0x80) { enc_put(o, b); return 0; }
    if (b == 0x80) { enc_put(o, 0x20AC); return 0; }   /* §10.2.1: the euro sign, which is not in the index */
    if (b >= 0x81 && b <= 0xFE) { d->gb_first = b; return 0; }
    if (!fatal) enc_put(o, 0xFFFD);
    return -1;
}

/* An index lookup that answers 0 for "maps to nothing", which is what every one of these indexes writes an
   absent pointer as — U+0000 is not an entry in any of them. `n` is the index's own length, so a pointer past
   its end is absent rather than a read off the end. */
#define ENC_INDEX_CP(tbl, n, ptr) ((ptr) < (uint32_t)(n) ? (uint32_t)(tbl)[(ptr)] : 0u)

/* §11.1.1 "Big5 decoder". Four pointers answer TWO code points each — the standard writes them out rather than
   putting them in the index, because an index maps a pointer to one — so this is the only decoder here that
   emits twice from one step. */
static int big5_step(EncDecoder *d, uint8_t b, EncBuf *o, bool fatal)
{
    uint32_t pointer, cp;
    uint8_t lead, offset;

    if (d->mb_lead != 0) {
        lead = d->mb_lead;
        d->mb_lead = 0;
        offset = b < 0x7F ? 0x40 : 0x62;
        if ((b >= 0x40 && b <= 0x7E) || (b >= 0xA1 && b <= 0xFE)) {
            pointer = ((uint32_t)(lead - 0x81)) * 157u + (uint32_t)(b - offset);
            switch (pointer) {
            case 1133: enc_put(o, 0x00CA); enc_put(o, 0x0304); return 0;
            case 1134: enc_put(o, 0x00CA); enc_put(o, 0x030C); return 0;
            case 1135: enc_put(o, 0x00EA); enc_put(o, 0x0304); return 0;
            case 1136: enc_put(o, 0x00EA); enc_put(o, 0x030C); return 0;
            default: break;
            }
            cp = ENC_INDEX_CP(ENCODING_BIG5, ENCODING_BIG5_N, pointer);
            if (cp) { enc_put(o, cp); return 0; }
        }
        if (b < 0x80) dec_push_back(d, b);
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    }
    if (b < 0x80) { enc_put(o, b); return 0; }
    if (b >= 0x81 && b <= 0xFE) { d->mb_lead = b; return 0; }
    if (!fatal) enc_put(o, 0xFFFD);
    return -1;
}

/* §12.1.1 "EUC-JP decoder". Its 0x8F lead selects the OTHER index for the pair that follows, which is what
   `jis0212` carries: one flag, cleared by the step that reads it, exactly as the standard clears it. */
static int euc_jp_step(EncDecoder *d, uint8_t b, EncBuf *o, bool fatal)
{
    uint32_t pointer = 0, cp = 0;
    uint8_t lead;

    if (d->mb_lead == 0x8E && b >= 0xA1 && b <= 0xDF) {
        d->mb_lead = 0;
        enc_put(o, 0xFF61u - 0xA1u + b);   /* the half-width katakana block */
        return 0;
    }
    if (d->mb_lead == 0x8F && b >= 0xA1 && b <= 0xFE) {
        d->jis0212 = 1;
        d->mb_lead = b;
        return 0;
    }
    if (d->mb_lead != 0) {
        lead = d->mb_lead;
        d->mb_lead = 0;
        if (lead >= 0xA1 && lead <= 0xFE && b >= 0xA1 && b <= 0xFE) {
            pointer = ((uint32_t)(lead - 0xA1)) * 94u + (uint32_t)(b - 0xA1);
            cp = d->jis0212 ? ENC_INDEX_CP(ENCODING_JIS0212, ENCODING_JIS0212_N, pointer)
                            : ENC_INDEX_CP(ENCODING_JIS0208, ENCODING_JIS0208_N, pointer);
        }
        d->jis0212 = 0;
        if (b < 0xA1 || b > 0xFE) dec_push_back(d, b);
        if (cp) { enc_put(o, cp); return 0; }
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    }
    if (b < 0x80) { enc_put(o, b); return 0; }
    if (b == 0x8E || b == 0x8F || (b >= 0xA1 && b <= 0xFE)) { d->mb_lead = b; return 0; }
    if (!fatal) enc_put(o, 0xFFFD);
    return -1;
}

/* §12.3.1 "Shift_JIS decoder". Its pointers 8836..10715 are the private use area rather than an index entry,
   which is why that range is answered before the lookup rather than filled into the table. */
static int shift_jis_step(EncDecoder *d, uint8_t b, EncBuf *o, bool fatal)
{
    uint32_t pointer, cp;
    uint8_t lead, offset, lead_offset;

    if (d->mb_lead != 0) {
        lead = d->mb_lead;
        d->mb_lead = 0;
        offset = b < 0x7F ? 0x40 : 0x41;
        lead_offset = lead < 0xA0 ? 0x81 : 0xC1;
        if ((b >= 0x40 && b <= 0x7E) || (b >= 0x80 && b <= 0xFC)) {
            pointer = ((uint32_t)(lead - lead_offset)) * 188u + (uint32_t)(b - offset);
            if (pointer >= 8836 && pointer <= 10715) {
                enc_put(o, 0xE000u - 8836u + pointer);
                return 0;
            }
            cp = ENC_INDEX_CP(ENCODING_JIS0208, ENCODING_JIS0208_N, pointer);
            if (cp) { enc_put(o, cp); return 0; }
        }
        if (b < 0x80) dec_push_back(d, b);
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    }
    if (b < 0x80 || b == 0x80) { enc_put(o, b); return 0; }
    if (b >= 0xA1 && b <= 0xDF) { enc_put(o, 0xFF61u - 0xA1u + b); return 0; }
    if ((b >= 0x81 && b <= 0x9F) || (b >= 0xE0 && b <= 0xFC)) { d->mb_lead = b; return 0; }
    if (!fatal) enc_put(o, 0xFFFD);
    return -1;
}

/* §13.1.1 "EUC-KR decoder" — the simplest of the five: one lead, one pointer, one index. */
static int euc_kr_step(EncDecoder *d, uint8_t b, EncBuf *o, bool fatal)
{
    uint32_t pointer, cp = 0;
    uint8_t lead;

    if (d->mb_lead != 0) {
        lead = d->mb_lead;
        d->mb_lead = 0;
        if (b >= 0x41 && b <= 0xFE) {
            pointer = ((uint32_t)(lead - 0x81)) * 190u + (uint32_t)(b - 0x41);
            cp = ENC_INDEX_CP(ENCODING_EUC_KR, ENCODING_EUC_KR_N, pointer);
        }
        if (!cp && b < 0x80) dec_push_back(d, b);
        if (cp) { enc_put(o, cp); return 0; }
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    }
    if (b < 0x80) { enc_put(o, b); return 0; }
    if (b >= 0x81 && b <= 0xFE) { d->mb_lead = b; return 0; }
    if (!fatal) enc_put(o, 0xFFFD);
    return -1;
}

/* §12.2.1 "ISO-2022-JP decoder" — the one encoding here that is a MODE MACHINE rather than a lead byte. Its
 * escape sequences switch the whole decoder, and an escape that turns out not to be one has to unwind to the
 * mode it interrupted, which is what `jis_out` holds. The `output` flag is the standard's own: an escape that
 * lands on the mode already in force with nothing emitted since is an error, which is how it rejects
 * `ESC ( B ESC ( B` while accepting the same pair around real text. */
static int iso2022jp_step(EncDecoder *d, uint8_t b, EncBuf *o, bool fatal)
{
    uint32_t pointer, cp;

    switch (d->jis_state) {
    case JIS_ASCII:
        if (b == 0x1B) { d->jis_state = JIS_ESC_START; return 0; }
        if (b < 0x80 && b != 0x0E && b != 0x0F) { d->jis_output_flag = 0; enc_put(o, b); return 0; }
        d->jis_output_flag = 0;
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    case JIS_ROMAN:
        if (b == 0x1B) { d->jis_state = JIS_ESC_START; return 0; }
        if (b == 0x5C) { d->jis_output_flag = 0; enc_put(o, 0x00A5); return 0; }   /* the yen sign */
        if (b == 0x7E) { d->jis_output_flag = 0; enc_put(o, 0x203E); return 0; }   /* the overline */
        if (b < 0x80 && b != 0x0E && b != 0x0F && b != 0x1B) {
            d->jis_output_flag = 0;
            enc_put(o, b);
            return 0;
        }
        d->jis_output_flag = 0;
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    case JIS_KATAKANA:
        if (b == 0x1B) { d->jis_state = JIS_ESC_START; return 0; }
        if (b >= 0x21 && b <= 0x5F) { d->jis_output_flag = 0; enc_put(o, 0xFF61u - 0x21u + b); return 0; }
        d->jis_output_flag = 0;
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    case JIS_LEAD:
        if (b == 0x1B) { d->jis_state = JIS_ESC_START; return 0; }
        if (b == 0x24 || (b >= 0x21 && b <= 0x7E)) {
            d->jis_output_flag = 0;
            d->jis_lead = b;
            d->jis_state = JIS_TRAIL;
            return 0;
        }
        d->jis_output_flag = 0;
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    case JIS_TRAIL:
        if (b == 0x1B) {
            d->jis_state = JIS_ESC_START;
            if (!fatal) enc_put(o, 0xFFFD);
            return -1;
        }
        d->jis_state = JIS_LEAD;
        if (b >= 0x21 && b <= 0x7E) {
            pointer = ((uint32_t)(d->jis_lead - 0x21)) * 94u + (uint32_t)(b - 0x21);
            cp = ENC_INDEX_CP(ENCODING_JIS0208, ENCODING_JIS0208_N, pointer);
            if (cp) { enc_put(o, cp); return 0; }
            if (!fatal) enc_put(o, 0xFFFD);
            return -1;
        }
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    case JIS_ESC_START:
        if (b == 0x24 || b == 0x28) { d->jis_lead = b; d->jis_state = JIS_ESC; return 0; }
        dec_push_back(d, b);
        d->jis_output_flag = 0;
        d->jis_state = d->jis_out;
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    default: {
        uint8_t lead = d->jis_lead;
        uint8_t state = 0xFF;
        DCHECK(d->jis_state == JIS_ESC, "the ISO-2022-JP decoder ran in a state it does not have");
        d->jis_lead = 0;
        if (lead == 0x28 && b == 0x42) state = JIS_ASCII;
        else if (lead == 0x28 && b == 0x4A) state = JIS_ROMAN;
        else if (lead == 0x28 && b == 0x49) state = JIS_KATAKANA;
        else if (lead == 0x24 && (b == 0x40 || b == 0x42)) state = JIS_LEAD;
        if (state != 0xFF) {
            d->jis_state = d->jis_out = state;
            /* The standard's `output` flag: two escapes in a row with nothing between them is an error. */
            if (d->jis_output_flag) {
                d->jis_output_flag = 0;
                if (!fatal) enc_put(o, 0xFFFD);
                return -1;
            }
            d->jis_output_flag = 1;
            return 0;
        }
        dec_push_back(d, lead);
        dec_push_back(d, b);
        d->jis_output_flag = 0;
        d->jis_state = d->jis_out;
        if (!fatal) enc_put(o, 0xFFFD);
        return -1;
    }
    }
}

/* Run `len` bytes through the receiver's decoder. Returns -1 with a TypeError live in fatal mode. */
/* §4.1's "reading from input", WITH THE PUSHBACK QUEUE IN FRONT OF IT. A byte pushed back is read before the
   caller's next one, and a byte pushed back from a previous decode() call is read before this call's first —
   which is what makes a sequence split across two chunks recover the same way an unsplit one does. False is
   the standard's `end-of-queue`: there is no item to read.
   IT IS ITS OWN FUNCTION BECAUSE THE STANDARD HAS TWO LOOPS OVER IT, which is the whole shape of this file's
   §7.2 conversion — see js_decoder_decode_step. §4.1's "process a queue" is the loop below; §7.2's decode()
   writes its OWN "While true:" and does not call it. */
static bool dec_read_item(EncDecoder *d, const uint8_t *p, size_t len, size_t *pi, uint8_t *pb)
{
    if (d->nback > 0) {
        *pb = d->back[0];
        d->nback--;
        memmove(d->back, d->back + 1, d->nback);
        return true;
    }
    if (*pi < len) {
        *pb = p[(*pi)++];
        return true;
    }
    return false;
}

/* §4.1 "Encoders and decoders"' PROCESS AN ITEM — "To process an item given an item item, encoding's encoder
   or decoder instance encoderDecoder, I/O queue input, I/O queue output, and error mode mode" — whose return
   set is the standard's own three and is written as such below, because every one of them is a different thing
   for a loop to do and a bare int had the `finished` arm spelled as an early `return 0` from the middle of the
   queue loop, where it was indistinguishable from `continue`'s. */
enum { DEC_ITEM_ERROR = -1, DEC_ITEM_CONTINUE = 0, DEC_ITEM_FINISHED = 1 };

static int dec_process_item(EncDecoder *d, uint8_t b, EncBuf *o)
{
    int row = ENCODING_SINGLE_BYTE_ROW[d->enc];
    int repeat = 0, err = 0;

    {
        if (d->enc == ENC_UTF_8) {
            err = utf8_step(d, b, o, &repeat, d->fatal);
        } else if (d->enc == ENC_UTF_16LE || d->enc == ENC_UTF_16BE) {
            err = utf16_step(d, b, o, &repeat, d->fatal, d->enc == ENC_UTF_16BE);
        } else if (d->enc == ENC_X_USER_DEFINED) {
            /* §14.5.1 "x-user-defined decoder": a byte below 0x80 is itself, and everything else maps into the
               private use area. */
            enc_put(o, b < 0x80 ? b : (uint32_t)(0xF780 + b - 0x80));
        } else if (row >= 0) {
            /* §9.1: below 0x80 is ASCII, and above it is one index lookup. A 0 entry is not U+0000 — the
               standard writes an absent pointer as a missing ROW, and an absent pointer is an error. */
            if (b < 0x80) {
                enc_put(o, b);
            } else {
                uint16_t cp = ENCODING_SINGLE_BYTE[row][b - 0x80];
                if (cp) enc_put(o, cp);
                else { if (!d->fatal) enc_put(o, 0xFFFD); err = -1; }
            }
        } else if (d->enc == ENC_GB18030 || d->enc == ENC_GBK) {
            /* §10.2.1 serves BOTH: gbk is gb18030 with an encoder difference, and the standard gives it no
               decoder of its own — §10.1.1 "GBK decoder" is the one sentence "GBK's decoder is gb18030's
               decoder". */
            err = gb18030_step(d, b, o, d->fatal);
        } else if (d->enc == ENC_BIG5) {
            err = big5_step(d, b, o, d->fatal);
        } else if (d->enc == ENC_EUC_JP) {
            err = euc_jp_step(d, b, o, d->fatal);
        } else if (d->enc == ENC_SHIFT_JIS) {
            err = shift_jis_step(d, b, o, d->fatal);
        } else if (d->enc == ENC_EUC_KR) {
            err = euc_kr_step(d, b, o, d->fatal);
        } else if (d->enc == ENC_ISO_2022_JP) {
            err = iso2022jp_step(d, b, o, d->fatal);
        } else if (d->enc == ENC_REPLACEMENT) {
            /* §14.1.1: "If byte is end-of-queue, then return finished. If replacement error returned is false,
               then set replacement error returned to true and return error. Return finished." The first byte is
               ONE error — one U+FFFD under "replacement", the caller's error under "fatal" — and the read after
               it answers `finished`, at which "process a queue" RETURNS. So the bytes past the first are never
               read, and the whole sequence decodes to a single U+FFFD however long it is. That is the point of
               the encoding: §14.1 "replacement" says it "exists to prevent certain attacks that abuse a
               mismatch between encodings supported on the server and the client", and a decoder that fell
               through to a real one would be that mismatch. It is REACHABLE from a byte hook and not from
               §7.2: the constructors
               refuse the label, but Fetch §3.5's legacy extract an encoding hands `replacement` straight to
               §6.1's decode when a server labels a script `charset=iso-2022-kr`. */
            if (!d->rep_error_returned) {
                d->rep_error_returned = 1;
                if (d->fatal) return DEC_ITEM_ERROR;
                enc_put(o, 0xFFFD);
            }
            return DEC_ITEM_FINISHED;
        } else {
            DFAIL("a page asked to decode an encoding this engine has no decoder for — every one the standard "
                  "names now has one, so reaching this means a NEW encoding was added to the registry and the "
                  "decode was not");
        }
        /* §4.1's "fatal" error mode RETURNS the error to whoever is processing the queue; it does not itself
           know what a caller makes of one. §7.2's decode() makes it a TypeError, and §6's byte-sequence hooks
           below have no realm to throw into at all — reaching for a `ctx` here is the whole reason this
           function used to need one. */
        if (err && d->fatal) return DEC_ITEM_ERROR;
        if (repeat) dec_push_back(d, b);
    }
    return DEC_ITEM_CONTINUE;
}

/* §4.1's PROCESS A QUEUE: "To process a queue given an encoding's decoder or encoder instance encoderDecoder,
   I/O queue input, I/O queue output, and error mode mode: While true: Let result be the result of processing an
   item with the result of reading from input, encoderDecoder, input, output, and mode. If result is not
   continue, then return result."
   THIS LOOP IS §6's AND NOT §7.2's, AND THE STANDARD SAYS SO IN BOTH DIRECTIONS. §6 "Hooks for standards":
   "These hooks (as well as decode and encode) will block until the input I/O queue has been consumed in its
   entirety. In order to use the output tokens as they are pushed into the stream, callers are to invoke the
   hooks with an empty output I/O queue and read from it in parallel." So a hook BLOCKING is what §6 specifies,
   and the hooks are the callers with no realm, no receiver and no flow to rest on. §7.2's decode() writes a
   "While true:" of its OWN — it reads an item, tests `do not flush` against end-of-queue, and throws a
   TypeError where this returns an error — so it is a DIFFERENT ALGORITHM of the standard's and it is a step
   machine. One `process an item`, two loops, because the standard has one `process an item` and two loops.
   Answers -1 for an error, 1 when the decoder answered finished (the bytes after it are not read), and 0 once
   `p[0 .. len)` is read. */
static int decoder_run(EncDecoder *d, const uint8_t *p, size_t len, EncBuf *o)
{
    size_t i = 0;
    uint8_t b;

    while (dec_read_item(d, p, len, &i, &b)) {
        int r = dec_process_item(d, b, o);

        if (r == DEC_ITEM_ERROR) return -1;
        if (r == DEC_ITEM_FINISHED) return 1;
    }
    return 0;
}

/* THE END OF THE QUEUE, for every caller that has one — §7.2's `stream: false`, §7.5's flush, and each of §6's
   byte hooks, which are whole-sequence by construction. It is ONE function because WHICH held state means "the
   input stopped in the middle of a character" is per-decoder and the answer must not differ by caller: UTF-8's
   owed continuation bytes, UTF-16's half unit and orphaned lead surrogate, gb18030's three held bytes, a
   multi-byte lead, and §12.2.1's escape and two-byte modes (whose MODE is what is unfinished). The byte hooks
   used to test `needed` alone, which is complete for UTF-8 and for nothing else — and §6.1's decode below runs
   every decoder in the registry.
   Returns -1 in "fatal" mode, where the incompleteness is the caller's error to answer with. */
static int decoder_flush(EncDecoder *d, EncBuf *o)
{
    int incomplete = d->needed != 0 || d->half >= 0 || d->lead_surrogate >= 0 ||
                     d->gb_first != 0 || d->gb_second != 0 || d->gb_third != 0 || d->mb_lead != 0 ||
                     (d->enc == ENC_ISO_2022_JP &&
                      (d->jis_state == JIS_ESC_START || d->jis_state == JIS_ESC ||
                       d->jis_state == JIS_TRAIL));

    if (!incomplete) return 0;
    if (d->fatal) return -1;
    /* §12.2.1's escape states PREPEND what they were holding before returning the error, and the standard says
       so for the EOF byte too — so `ESC $` at the end of a stream is U+FFFD followed by the `$` it was holding,
       not U+FFFD alone. The flush is a STEP of the decoder, which means what it pushes back is then decoded. */
    if (d->enc == ENC_ISO_2022_JP) {
        if (d->jis_state == JIS_ESC) dec_push_back(d, d->jis_lead);
        d->jis_lead = 0;
        d->jis_output_flag = 0;
        d->jis_state = d->jis_out;
    }
    enc_put(o, 0xFFFD);
    if (d->nback) {
        /* This is the NON-fatal arm — the fatal one returned above — and "replacement" has no error to hand
           back, so a failure here would mean the mode was not the one this branch is. */
        int r2 = decoder_run(d, NULL, 0, o);
        DCHECK(r2 >= 0, "the flush's pushback answered a decoder error in \"replacement\" error mode, which "
                        "pushes U+FFFD and continues rather than returning one");
        (void)r2;
    }
    return 0;
}

enum { DEC_ENCODING = 0, DEC_FATAL, DEC_IGNORE_BOM };

static JSValue js_decoder_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    TextDecoderRec *rec = JS_GetOpaque(this_val, g_dec_class);
    const EncDecoder *d;

    if (!rec) return JS_ThrowTypeError(ctx, "not a TextDecoder");
    d = &rec->dec;
    /* §7.1 Interface mixin TextDecoderCommon: "return this's encoding's name, ASCII lowercased" — the
       LOWERCASED half of §4.2's name column, which is a different string from DOM §4.5's characterSet and is
       asked for by name so the two can never be confused at a call site. */
    if (magic == DEC_ENCODING) return JS_NewString(ctx, encoding_name_ascii_lowercased(d->enc));
    if (magic == DEC_FATAL) return JS_NewBool(ctx, d->fatal);
    DCHECK(magic == DEC_IGNORE_BOM, "a TextDecoder attribute was declared with a magic this component does not "
                                    "answer");
    return JS_NewBool(ctx, d->ignore_bom);
}

/* THE BYTES OF A BufferSource the declaration has already brand-tested, or -1. `*pbuf` is a value the caller
   frees. */
static int enc_buffer_source(JSContext *ctx, JSValueConst v, const uint8_t **pp, size_t *plen, JSValue *pbuf)
{
    size_t off = 0, whole = 0;
    uint8_t *base;

    *pbuf = JS_UNDEFINED;
    DCHECK(JS_IsArrayBuffer(v) || JS_GetTypedArrayType(v) >= 0 || JS_IsDataView(v),
           "a BufferSource argument reached its body as neither an ArrayBuffer nor a view — the declaration "
           "brand-tests it, and idl_concolic_rule refuses unknown input at that test, so nothing else can "
           "arrive here");
    /* WEB IDL §3.2.26 Buffer source types' `get a copy of the bytes held by the buffer source` STEP 7: "If
       IsDetachedBuffer(jsArrayBuffer) is true, then return the empty byte sequence." §7.2 Interface
       TextDecoder's decode(input, options) reaches this algorithm BY LINK — "If input is given, then push a
       copy of input to this's I/O queue", where "copy of" is the anchor for it — and §7.5's `decode and enqueue
       a chunk` pushes the same copy for the stream interface, so BOTH of this function's callers want the
       empty byte sequence and neither wants a throw. wpt encoding/textdecoder-arguments.any.js detaches the
       input's buffer inside the `stream` getter and requires decode() to answer "".
       IT IS ASKED ABOVE BOTH ARMS BECAUSE NEITHER CAN READ THE WINDOW FOR ONE: steps 5-6 read internal slots
       step 7 discards, and this engine's two routes to them both refuse a detached buffer — JS_GetArrayBuffer
       throws, and JS_GetArrayBufferView refuses an out-of-bounds view, which every view over a detached buffer
       is. So decode(detachedBuffer) returned -1 with a TypeError live and decode(viewOntoDetached) aborted on
       the brand DCHECK, which was a true sentence about a value that had passed that very test. The predicate
       answers for both arms at once: §3.2.26's underlying buffer is V for an ArrayBuffer and
       V.[[ViewedArrayBuffer]] for a view. */
    if (JS_IsDetachedBufferSource(v)) {
        *pp = (const uint8_t *)"";
        *plen = 0;
        return 0;
    }
    if (JS_IsArrayBuffer(v)) {
        *pp = JS_GetArrayBuffer(ctx, plen, (JSValue)v);
        return *pp ? 0 : -1;
    }
    *pbuf = JS_GetArrayBufferView(ctx, v, &off, plen);
    if (JS_IsException(*pbuf)) return -1;
    base = JS_GetArrayBuffer(ctx, &whole, *pbuf);
    if (!base) { JS_FreeValue(ctx, *pbuf); *pbuf = JS_UNDEFINED; return -1; }
    *pp = base + off;
    return 0;
}

/* §7.1 "Interface mixin TextDecoderCommon"'s SERIALIZE I/O QUEUE: "Let output be the empty string. While
   true: Let item be the result of reading from ioQueue. If item is end-of-queue, then return output. If
   decoder's encoding is UTF-8 or UTF-16BE/LE, and decoder's ignore BOM and BOM seen are false: Set decoder's
   BOM seen to true. If item is U+FEFF BOM, then continue. Append item to output."
   ITS PER-ITEM LOOP COLLAPSES HERE BECAUSE THE OUTPUT IS ALREADY THE BYTES THE STRING IS MADE FROM. The
   standard's ioQueue is a queue of SCALAR VALUES and this engine's `o` is the UTF-8 encoding of that queue, so
   "append item to output" is a no-op for every item — the byte is already in place — and the only per-item work
   the algorithm has is the BOM test on the FIRST item. What is left is that one test and the string the whole
   buffer becomes.
   §7.1's BOM REMOVAL IS OVER THE DECODED OUTPUT, not over the input bytes — the standard drops the first
   SCALAR VALUE when it is U+FEFF and sets the flag on the first value either way. Written as a byte-prefix
   test it was wrong for streaming: a BOM split across two chunks (`EF BB` then `BF 40`) has no three-byte
   prefix to match in either call, so it decoded as a visible U+FEFF. The output is UTF-8, so U+FEFF is
   the three bytes this drops.
   IT IS ONE FUNCTION BECAUSE TWO ALGORITHMS RETURN THROUGH IT — §7.2's decode() at both of its own return
   points, and the whole-sequence operation below that §7.5's chunk decode and XHR's text response drive — and
   a second statement of the BOM rule is how those would come to disagree about a stream whose first chunk is
   the BOM's first two bytes. It CONSUMES `o`: the buffer is freed here however the serialization ends.
   THE ENCODING CONJUNCT CANNOT BE READ OFF THE OUTPUT BYTES, which is why it tests `d->enc` and not a wider
   byte pattern: the output is UTF-8 whatever the input encoding was, so a U+FEFF this decoder PRODUCED is
   the same `EF BB BF` a UTF-8 BOM is. gb18030 decodes `84 31 95 33` to U+FEFF, and a strip that asks only
   about the bytes deletes the character the page decoded. §14.2 "Common infrastructure for UTF-16BE/LE"
   fixes the set at THREE — "UTF-16BE/LE is UTF-16BE or UTF-16LE" — so it is the registry's own ENC_UTF_8,
   ENC_UTF_16BE and ENC_UTF_16LE and never a fold of the ids some other algorithm happens to range over.
   `BOM seen` IS SET INSIDE THAT TEST because the standard sets it inside the encoding-guarded branch. For an
   excluded encoding the flag is unobservable either way — the encoding is fixed at enc_decoder_new and the
   flag is read at this one site, so a false first conjunct is false for that decoder's whole life — and the
   standard's shape makes that true by CONSTRUCTION rather than by that reachability argument, which a
   SECOND reader of the flag would silently break.
   ITS SET IS NOT encoding_bom_sniff's, which ranges over the same three ids further down this file. §6.1's
   sniff maps INPUT BYTES to an encoding for the `decode` hook; this one asks what the decoder WAS BUILT
   with. §7.1's own Note says so itself — this algorithm is "intentionally different with respect to BOM
   handling from the decode algorithm used by the rest of the platform" — so routing either through the
   other is the conflation that Note forbids. */
static JSValue dec_serialize(JSContext *ctx, EncDecoder *d, EncBuf *o)
{
    JSValue r;

    if ((d->enc == ENC_UTF_8 || d->enc == ENC_UTF_16BE || d->enc == ENC_UTF_16LE) &&
        !d->ignore_bom && !d->bom_seen && o->n) {
        if (o->n >= 3 && (unsigned char)o->b[0] == 0xEF && (unsigned char)o->b[1] == 0xBB &&
            (unsigned char)o->b[2] == 0xBF) {
            memmove(o->b, o->b + 3, o->n - 3);
            o->n -= 3;
        }
        d->bom_seen = 1;
    }
    r = JS_NewStringLen(ctx, o->b ? o->b : "", o->n);
    dec_buf_free(o);
    return r;
}

/* RUN BYTES THROUGH A DECODER — §7.2's decode() minus its arguments, which is exactly what §7.5's "decode and
   enqueue a chunk" and "flush and enqueue" are. The `stream` flag decides whether an incomplete sequence at
   the end is HELD for the next call or flushed as an error, which is the whole reason a decoder has state at
   all; the streaming interface is the same decoder driven by a TransformStream rather than by a page's calls,
   so this is one operation with two callers and not two implementations that will drift. */
JSValue enc_decoder_decode(JSContext *ctx, EncDecoder *d, const uint8_t *p, size_t len, bool stream)
{
    EncBuf o = { 0 };

    DCHECK(d != NULL, "bytes were run through a decoder that does not exist");
    if (decoder_run(d, p, len, &o) < 0) {
        /* Encoding §7.2 "Interface TextDecoder"'s decode(input, options) step 5.3.3: "Otherwise, if result is
           error, throw a TypeError." The decoder answered the error; this is the caller that has a realm to
           turn it into one. THE SENTENCE THAT STOOD HERE — `§7.1 step 4: "If … a decoder error occurs, then
           throw a TypeError."` — was WRONG IN BOTH HALVES, and it is kept as a worked example because a
           quotation is the part of a citation a reader trusts most and verifies least: §7.1 is "Interface mixin
           TextDecoderCommon" and holds no decode() at all, and the phrase "decoder error" occurs NOWHERE in the
           Encoding Standard. §7.2 holds SEVERAL lists — the constructor's and decode()'s — so the citation
           names the list in the standard's own words rather than writing a bare step number no reading fixes. */
        dec_buf_free(&o);
        decoder_reset(d);
        return JS_ThrowTypeError(ctx, "the encoded data was not valid %s", encoding_name(d->enc));
    }
    if (!stream) {
        /* THE FLUSH. An incomplete sequence held across the last chunk is an error here — a stream that ends
           mid-character is not a character, and holding it silently would drop bytes the page handed over. It is
           decoder_flush's, shared with §6's byte hooks, because the set of states that count as incomplete is a
           property of the DECODER and not of who stopped feeding it. */
        if (decoder_flush(d, &o) < 0) {
            dec_buf_free(&o);
            decoder_reset(d);
            return JS_ThrowTypeError(ctx, "the encoded data ended mid-sequence");
        }
        decoder_reset(d);
    }
    return dec_serialize(ctx, d, &o);
}

/* ---- §7.2's decode(), AS A STEP MACHINE -------------------------------------------------------------------
 *
 * WHY IT IS ONE. `new TextDecoder().decode(bigBuffer)` is the ordinary way a bundle reads a binary reply, and
 * as a plain C body it held the engine's thread for the whole decode with no rest point anywhere in it: no
 * sibling flow ran, no second document interleaved, and the cooperative quantum had nothing to expire against
 * because a C activation that declares no step boundary answers no poll however the request was raised. The
 * span is the PAGE'S size — the page chooses the buffer — so §scheduler's razor calls a body that cannot rest
 * inside it a cap, and quickjs-step.h says the same thing in its own words: running no user code is not what
 * makes a C body safe to leave un-parkable, being O(1) is.
 *
 * THE STANDARD HAD ALREADY DONE THE DECOMPOSITION, which is why this is a conversion and not a design. §7.2's
 * decode(input, options) is written as "While true:" over single ITEMS, and the item is the unit — so the rest
 * point is the standard's own back-edge and there is no granularity constant here for anyone to tune or to
 * hide. §NO BOUNDS' distinction between a bound and a granularity never arises: the unit is not chosen.
 *
 * AND IT IS §7.2's OWN LOOP, NOT §4.1's "process a queue". This is worth stating because the two are easy to
 * read as one and the difference is what makes this a machine while §6's hooks stay blocking. §7.2 reads an
 * item, tests `do not flush` against end-of-queue, and THROWS A TypeError where §4.1 returns an error to its
 * caller; §4.1's loop is what §6's hooks drive, and §6 says of them in its own words that they "will block
 * until the input I/O queue has been consumed in its entirety". One `process an item`, two loops, because the
 * standard has one `process an item` and two loops — see decoder_run.
 *
 * WHAT A SUSPENDED decode() CARRIES, and why the copy is the standard's step rather than this file's caution.
 * Step 3 is "If input is given, then push a COPY of input to this's I/O queue", and its note says
 * implementations "are strongly encouraged to use an implementation strategy that avoids this copy. When doing
 * so they will have to make sure that changes to input do not affect future calls to decode()." A machine that
 * rests between items cannot make that promise: the page runs at every rest point, and it may write the
 * ArrayBuffer or detach it. So the copy is taken, and the note's own condition is why.
 * `this's decoder` is NOT here — it is the OBJECT's, which is what makes `stream: true` work across calls —
 * and that is also why this machine's first act is to capture it (see the setup arm). */
#define DECODE_STAGES(X) \
    X(DECODE_SETUP, "Encoding §7.2 TextDecoder's decode(input, options) steps 1-4 (the decoder instance and " \
                    "I/O queue a non-streaming predecessor left reset, `do not flush` from options[\"stream\"], " \
                    "the copy of `input` pushed to this's I/O queue, and the output I/O queue)") \
    X(DECODE_ITEM,  "Encoding §7.2 TextDecoder's decode(input, options) step 5 (read one item from this's I/O " \
                    "queue; the early return §7.1's serialize I/O queue makes when it is end-of-queue and " \
                    "`do not flush` is true, and otherwise §4.1's process an item over it)") \
    X(DECODE_END,   "Encoding §7.2 TextDecoder's decode(input, options) step 5.3's end-of-queue item (the " \
                    "decoder's handler answering finished, which for a sequence the input stopped inside is " \
                    "§4.1's error and this member's TypeError)") \
    X(DECODE_SERIALIZE, "Encoding §7.1 Interface mixin TextDecoderCommon's serialize I/O queue, which §7.2's " \
                    "decode(input, options) step 5 returns the result of")
enum { IDL_STEP_STAGE_BASE(DECODE_STAGES) DECODE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DECODE_STEPS[] = { DECODE_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    /* §7.2 step 3's COPY of `input`, and how far step 5 has read into it. ENGINE-ALLOCATED, because `visit`
       below declares it and quickjs.c clones a declared buffer with js_malloc and frees it with js_free. */
    uint8_t *in;
    size_t   in_n, in_i;
    /* §7.2 step 4's `output`. Its `ctx` is what makes it the engine's too — see EncBuf. */
    EncBuf   out;
    /* §7.2 step 2's `do not flush`. */
    uint8_t  stream;
    /* The input's unknown runs as concolic_buffer_operands spells them, or JS_UNDEFINED for known input, and
       whether the input's bytes are their examples. */
    JSValue  unknown;
    uint8_t  example;
} JSDecodeState;

/* WHAT A FORKED ARM MUST NOT SHARE. Both are plain storage the two arms each go on appending to: one arm's
   remaining items are not the other's, and one arm's accumulated output is not the other's. */
static void js_decoder_decode_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSDecodeState *s = st;

    v->buf(ctx, (void **)&s->in, s->in_n);
    v->buf(ctx, (void **)&s->out.b, s->out.cap);
    v->val(ctx, &s->unknown);
}

/* Whether `d` holds nothing a previous `stream: true` call left: a reset copy of it is identical. */
static bool decoder_is_fresh(const EncDecoder *d)
{
    EncDecoder f = *d;

    decoder_reset(&f);
    return memcmp(&f, d, sizeof f) == 0;
}

/* §7.2 step 1's new decoder, which also forgets where the held bytes came from. */
static void text_decoder_reset(JSContext *ctx, TextDecoderRec *rec)
{
    decoder_reset(&rec->dec);
    JS_FreeValue(ctx, rec->held);
    rec->held = JS_UNDEFINED;
    rec->held_example = 1u;
}

/* The operand list `held` then `input` (JS_UNDEFINED for known input), in byte order. Takes `input`; borrows
   `held`, which is an array. */
static JSValue dec_operands_join(JSContext *ctx, JSValueConst held, JSValue input)
{
    JSValue out = JS_NewArray(ctx);
    int64_t n = 0, m = 0, i;

    CHECK(!JS_IsException(out), "encoding: OOM joining a decode's operand lists");
    CHECK(JS_GetLength(ctx, held, &n) == 0, "encoding: a held operand list's length could not be read");
    DCHECK(n >= 1, "a TextDecoder recorded an empty operand list as the identity of its held bytes");
    for (i = 0; i < n; i++)
        CHECK(JS_SetPropertyInt64(ctx, out, i, JS_GetPropertyInt64(ctx, held, i)) >= 0,
              "encoding: OOM joining a decode's operand lists");
    if (!JS_IsUndefined(input)) {
        CHECK(JS_GetLength(ctx, input, &m) == 0, "encoding: an input operand list's length could not be read");
        for (i = 0; i < m; i++)
            CHECK(JS_SetPropertyInt64(ctx, out, n + i, JS_GetPropertyInt64(ctx, input, i)) >= 0,
                  "encoding: OOM joining a decode's operand lists");
        JS_FreeValue(ctx, input);
    }
    return out;
}

static int js_decoder_decode_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                  JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSDecodeState *s = st;
    TextDecoderRec *rec = JS_GetOpaque(hdr->this_val, g_dec_class);
    EncDecoder *d = rec ? &rec->dec : NULL;
    uint8_t b;
    int r;

    (void)out_cb; (void)out_argc;
    /* This machine makes no request, so every re-entry carries the driver's filler; freeing it is what the
       §7.2 constructor beside it does and costs nothing for a JS_UNDEFINED. */
    JS_FreeValue(ctx, cb_result);
    /* §7.2's `this's decoder` is the object's, so the COW delta isolates it: captured at every entry, since the
       machine rests between items and each step that writes the record opens it again (solver/c_alloc.h). */
    if (rec) cow_capture_host_record(hdr->this_val, rec, &TEXT_DECODER_REC);

    STEP_DISPATCH(DECODE_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(DECODE_SETUP);
    {
        const uint8_t *p = NULL;
        size_t len = 0;
        JSValue buf = JS_UNDEFINED;

        /* WEB IDL §3.7.7 Operations' BRAND CHECK, and it is a THROW rather than an assert: a page reaches this
           off the prototype with `.call` on anything it likes, so the receiver is the PAGE's input. */
        if (!d) {
            JS_ThrowTypeError(ctx, "not a TextDecoder");
            return JS_STEP_ABRUPT;
        }
        /* Position 1 is a DICTIONARY, and the machine converts one for every call whatever the page passed, so
           this member's count is its full declared width and `options` is always there to read. */
        DCHECK(argc == 2,
               "§7.2's decode declares two positions and the second is a dictionary, which Web IDL §3.2.17 "
               "converts for every call however few arguments the page passed — so the machine hands this body "
               "exactly two, and a different count means encoding_init's argument list changed under it");

        /* Without the capture above two arms of a fork would drive one half-read sequence, across two `stream:
           true` calls and inside one, since the machine rests between items. */

        /* Step 2: "Set this's do not flush to options["stream"]." */
        s->stream = idl_dict_bool(ctx, argv[1], "stream") ? 1u : 0u;
        s->unknown = JS_UNDEFINED;
        s->example = 1u;
        /* Step 3: "If input is given, then push a copy of input to this's I/O queue." `input` is the one
           position here declared optional with NO default, so Web IDL §3.6 "Overload resolution algorithm"
           step 15.4.2's "missing" is reachable at it and `decode()` and `decode(undefined)` are the same call.
           idl_arg_given is that question; the `argc`-and-`JS_IsUndefined` pair that used to stand here restated
           §3.6's ENCODING at the site instead of asking it. */
        if (idl_arg_given(argc, argv, 0)) {
            if (enc_buffer_source(ctx, argv[0], &p, &len, &buf) < 0)
                return JS_STEP_ABRUPT;
            if (len) {
                s->in = js_malloc(ctx, len);
                if (!s->in) {
                    JS_FreeValue(ctx, buf);
                    return JS_STEP_ABRUPT;
                }
                memcpy(s->in, p, len);
                s->in_n = len;
            }
            /* Unknown input bytes make the output an unknown derived from them, whose example is this decode
               run over the bytes the block holds; what a `stream: true` call leaves held carries their identity
               to the next call (TextDecoderRec). Behind held unknown bytes the output is a function of known
               input too, so its bytes are named then as well. */
            {
                bool example = true;

                s->unknown = concolic_buffer_operands(ctx, argv[0], p, len, !JS_IsUndefined(rec->held), &example);
                s->example = example ? 1u : 0u;
            }
            /* The borrowed view goes back HERE and not at the end: past this line the bytes this machine reads
               are its own copy, which is the whole of what step 3's "copy of" buys a body that rests. */
            JS_FreeValue(ctx, buf);
        }
        /* Step 5 reads the held sequence before this input, so the output is derived from both, held first. */
        if (!JS_IsUndefined(rec->held)) {
            DCHECK(!decoder_is_fresh(d), "a TextDecoder records the identity of held unknown bytes while its "
                                         "decoder holds nothing; the record's two halves were updated apart");
            s->unknown = dec_operands_join(ctx, rec->held, s->unknown);
            s->example = s->example && rec->held_example;
        }
        if (!JS_IsUndefined(s->unknown) && d->fatal)
            DFAIL("§7.2 decode(input) with fatal set can throw over unknown bytes, and a builtin that can throw "
                  "forks its success and throw arms — build that fork here");
        /* Step 4: "Let output be the I/O queue of scalar values « end-of-queue »." */
        s->out.ctx = ctx;
        STEP_GOTO(hdr->stage, DECODE_ITEM, NULL);
        return JS_STEP_YIELD;
    }

    STEP_ARM(DECODE_ITEM);
    DCHECK(d != NULL, "§7.2's decode resumed on a receiver that is no longer a TextDecoder — the setup arm "
                      "threw for a receiver with no decoder, so a later stage reaching one means the brand "
                      "was removed from a live object between two items");
    /* Step 5.1: "Let item be the result of reading from this's I/O queue." END-OF-QUEUE IS AN ITEM LIKE ANY
       OTHER AND GETS ITS OWN TURN of step 5's loop, which is why this rests rather than running on. */
    if (!dec_read_item(d, s->in, s->in_n, &s->in_i, &b)) {
        STEP_GOTO(hdr->stage, DECODE_END, NULL);
        return JS_STEP_YIELD;
    }
    /* Step 5.3: "Let result be the result of processing an item with item, this's decoder, this's I/O queue,
       output, and this's error mode." */
    r = dec_process_item(d, b, &s->out);
    if (r == DEC_ITEM_ERROR) {
        /* Step 5.3.3: "Otherwise, if result is error, throw a TypeError." The decoder answered the error; this
           is the caller that has a realm to turn it into one. THE SENTENCE THAT STOOD AT THIS THROW — `§7.1
           step 4: "If … a decoder error occurs, then throw a TypeError."` — was WRONG IN BOTH HALVES, and it
           is kept as a worked example because a quotation is the part of a citation a reader trusts most and
           verifies least: §7.1 is "Interface mixin TextDecoderCommon" and holds no decode() at all, and the
           phrase "decoder error" occurs NOWHERE in the Encoding Standard. */
        dec_buf_free(&s->out);
        text_decoder_reset(ctx, rec);
        JS_ThrowTypeError(ctx, "the encoded data was not valid %s", encoding_name(d->enc));
        return JS_STEP_ABRUPT;
    }
    /* Step 5.3.2: "If result is finished, then return the result of running serialize I/O queue with this and
       output." §14.1.1's replacement decoder is the ONLY handler in this file that answers `finished` before
       end-of-queue — it answers it for the read after its one error, which is what makes a whole
       `replacement`-labelled sequence one U+FFFD however long it is — and §7.2's constructor REFUSES the
       `replacement` label with a RangeError, so no TextDecoder can hold one and this arm is not reachable from
       this member at all. It is routed through the end-of-queue stage rather than straight to the
       serialization so that the two agree about the decoder reset either way; §14.1.1 holds no state
       decoder_flush counts as incomplete, so the flush it crosses is a no-op for the one decoder that could
       ever arrive here. The handler reachable from §7.2 that WOULD distinguish them does not exist. */
    if (r == DEC_ITEM_FINISHED) {
        STEP_GOTO(hdr->stage, DECODE_END, NULL);
        return JS_STEP_YIELD;
    }
    /* THE STANDARD'S OWN BACK-EDGE, and the only rest point this algorithm has. The stage does not move: §7.2's
       loop re-reads, and a flow that outranks this one takes the thread here. */
    return JS_STEP_YIELD;

    STEP_ARM(DECODE_END);
    /* Step 5.2: "If item is end-of-queue and this's do not flush is true, then return the result of running
       serialize I/O queue with this and output." The note beside it is what the early return is FOR: "the way
       streaming works is to not handle end-of-queue here when this's do not flush is true and to not set it to
       false. That way in a subsequent invocation this's decoder is not set anew in the first step of the
       algorithm and its state is preserved."
       OTHERWISE THE END-OF-QUEUE ITEM IS PROCESSED LIKE ANY OTHER, which for every decoder here is
       decoder_flush: WHICH held state means "the input stopped in the middle of a character" is per-decoder,
       and it is the SAME function §6's byte hooks reach, so a hook and this member cannot come to disagree
       about what "ended mid-sequence" means. */
    if (!s->stream) {
        if (decoder_flush(d, &s->out) < 0) {
            dec_buf_free(&s->out);
            text_decoder_reset(ctx, rec);
            JS_ThrowTypeError(ctx, "the encoded data ended mid-sequence");
            return JS_STEP_ABRUPT;
        }
        text_decoder_reset(ctx, rec);
    } else {
        /* What the decoder holds now came from the bytes this call read, held ones included. */
        JS_FreeValue(ctx, rec->held);
        rec->held = decoder_is_fresh(d) ? JS_UNDEFINED : JS_DupValue(ctx, s->unknown);
        rec->held_example = s->example;
    }
    STEP_GOTO(hdr->stage, DECODE_SERIALIZE, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(DECODE_SERIALIZE);
    DCHECK(d != NULL, "§7.2's decode reached its serialization on a receiver that is no longer a TextDecoder");
    *presult = dec_serialize(ctx, d, &s->out);
    if (!JS_IsException(*presult) && !JS_IsUndefined(s->unknown)) {
        char op[96];

        /* The output is a function of this call's do not flush too: step 5.2 leaves a held tail unflushed. */
        snprintf(op, sizeof op, "TextDecoder(%s%s%s).decode%s", encoding_name_ascii_lowercased(d->enc),
                 d->fatal ? ", fatal" : "", d->ignore_bom ? ", ignoreBOM" : "", s->stream ? "(stream)" : "");
        if (!s->example) {
            JS_FreeValue(ctx, *presult);
            *presult = JS_UNDEFINED;
        }
        *presult = concolic_new_derived_list(ctx, op, s->unknown, *presult);
        DCHECK(!JS_IsUninitialized(*presult), "decode's input was recorded as holding unknown bytes and the "
                                              "derivation found none — one fact read at two stages");
    }
    /* A STEP BODY SAYS "I THREW" WITH ITS RETURN CODE AND NOT WITH ITS COMPLETION VALUE, which is the one place
       the conversion could not simply carry the plain body's convention over: a C function member returns
       JS_EXCEPTION AS its result and the caller reads the context, while a machine's completion is PLACED by
       the driver, so an exception handed back under JS_STEP_DONE would be placed as an ordinary value and the
       throw would vanish. The only thing here that can throw is the string the whole output becomes. */
    if (JS_IsException(*presult)) {
        *presult = JS_UNDEFINED;
        return JS_STEP_ABRUPT;
    }
    return JS_STEP_DONE;
}

static const IdlStepDecl js_decoder_decode_decl = {
    /* No release: the input copy and the output accumulator are both js_decoder_decode_visit's, and the
       teardown discharges that one list. No `unforkable` either — `this's decoder` is the OBJECT's state and
       the setup arm hands it to the COW delta, which is where solver/cow.h puts state a REALM owns rather than
       the machine; a declaration here would have refused the fork for a record the delta already isolates, and
       would still have left the wider pre-existing window (a fork BETWEEN two `stream: true` calls) open. */
    js_decoder_decode_step, sizeof(JSDecodeState), js_decoder_decode_visit, NULL,
    "Encoding §7.2 TextDecoder's decode(input, options)", DECODE_STEPS
};

/* ---- WHAT §7.5 AND §7.6 REACH THIS COMPONENT THROUGH ------------------------------------------------------
 *
 * The streaming interfaces are the same decoders and the same encoder, driven by a TransformStream rather than
 * by a page's calls. They live in their own component because the STREAM is the problem they solve, but the
 * codecs are this one's and are exported rather than written a second time. */

int encoding_lookup(const char *label, size_t len) { return encoding_get(label, len); }

int encoding_utf8(void) { return ENC_UTF_8; }

bool encoding_is_replacement(int enc) { return enc == ENC_REPLACEMENT; }

const char *encoding_name(int enc)
{
    DCHECK(enc >= 0 && enc < ENC_COUNT, "the name of an encoding this registry does not have was asked for");
    return ENCODING_NAMES[enc];
}

const char *encoding_name_ascii_lowercased(int enc)
{
    DCHECK(enc >= 0 && enc < ENC_COUNT, "the name of an encoding this registry does not have was asked for");
    /* §4.2 Names and labels' invariant, ASSERTED AT THE READ AND NOT ONLY AT THE GENERATOR: the row this
       indexes must be a label OF THIS ENCODING, because an index that drifted by one would answer a real
       label of a real encoding and nothing would look wrong. */
    DCHECK(ENCODING_NAME_LABEL[enc] >= 0 && ENCODING_NAME_LABEL[enc] < ENCODING_LABEL_N &&
               ENCODING_LABELS[ENCODING_NAME_LABEL[enc]].id == (EncodingId)enc,
           "an encoding's §7.1 ASCII-lowercased name indexes a label row belonging to a DIFFERENT encoding — "
           "encoding_table.h's ENCODING_NAME_LABEL is generated from the same registry as the label table and "
           "the two have gone out of step, so `encoding` would answer another encoding's label");
    return ENCODING_LABELS[ENCODING_NAME_LABEL[enc]].label;
}

/* §4.3 Output encodings' "get an output encoding": "To get an output encoding from an encoding encoding, run
   these steps: If encoding is replacement or UTF-16BE/LE, then return UTF-8. Return encoding."
   THE THIRD ID IS NOT A THIRD CASE — §14.2 Common infrastructure for UTF-16BE/LE states "UTF-16BE/LE is
   UTF-16BE or UTF-16LE", so the standard's two-name list is three registry ids and writing it as two would
   leave `<form accept-charset="utf-16be">` submitting as an encoding no form may be submitted in. */
int encoding_output_encoding(int enc)
{
    DCHECK(enc >= 0 && enc < ENC_COUNT,
           "an output encoding was asked for an id this registry does not have — §4.3 takes an ENCODING, so a "
           "caller holding a label has not run §4.2's get an encoding on it yet");
    if (enc == ENC_REPLACEMENT || enc == ENC_UTF_16BE || enc == ENC_UTF_16LE) return ENC_UTF_8;
    return enc;
}

static void decoder_init(EncDecoder *d, int enc, bool fatal, bool ignore_bom)
{
    DCHECK(enc >= 0 && enc < ENC_COUNT && enc != ENC_REPLACEMENT,
           "a decoder was asked for an encoding that has none — `replacement` is refused by the two "
           "constructors, and every other id in the registry decodes");
    d->enc = (EncodingId)enc;
    d->fatal = fatal;
    d->ignore_bom = ignore_bom;
    decoder_reset(d);
}

EncDecoder *enc_decoder_new(int enc, bool fatal, bool ignore_bom)
{
    EncDecoder *d = lexbor_calloc(1, sizeof *d);

    CHECK(d, "encoding: OOM building a decoder");
    decoder_init(d, enc, fatal, ignore_bom);
    return d;
}

void enc_decoder_free(EncDecoder *d) { free(d); }

bool enc_decoder_fatal(const EncDecoder *d) { return d->fatal != 0; }
bool enc_decoder_ignore_bom(const EncDecoder *d) { return d->ignore_bom != 0; }
int  enc_decoder_encoding(const EncDecoder *d) { return (int)d->enc; }

int encoding_buffer_source(JSContext *ctx, JSValueConst v, const uint8_t **pp, size_t *plen, JSValue *pbuf)
{
    return enc_buffer_source(ctx, v, pp, plen, pbuf);
}

/* ---- §6's HOOKS FOR STANDARDS, OVER BYTES -----------------------------------------------------------------
 *
 * Every hook is §4.1's process a queue over one decoder instance in "replacement" mode, held on an EncHookRun:
 * the hooks below drive one to its end in a single stint, and a caller whose input the page sizes drives it in
 * stints (encoding_hook_run_stint) and rests between them. */
struct EncHookRun {
    EncDecoder d;
    EncBuf o;
    size_t read;       /* bytes of the queue read, a discarded BOM included */
    size_t uncharged;  /* of those, the bytes no stint has charged yet: the BOM until the first stint */
    char ended;        /* the queue was read to its end, or the decoder answered finished, and flushed */
};

/* Steps 1-2 of the hook: which decoder, and how many BOM bytes are read and discarded. */
static void hook_run_init(EncHookRun *run, EncHook hook, int fallback_encoding, const char *p, size_t n)
{
    static const char BOM[3] = { (char)0xEF, (char)0xBB, (char)0xBF };
    int enc = ENC_UTF_8;
    size_t eat = 0;

    DCHECK(p != NULL || n == 0, "a hook was handed a null queue with a length");
    memset(run, 0, sizeof *run);
    if (hook == ENC_HOOK_DECODE) {
        /* §6.1 "Legacy hooks for standards"' decode: "Let BOMEncoding be the result of BOM sniffing ioQueue. If
           BOMEncoding is non-null: Set encoding to BOMEncoding. Read three bytes from ioQueue, if BOMEncoding
           is UTF-8; otherwise read two bytes. (Do nothing with those bytes.)" */
        int bom = encoding_bom_sniff(p, n);

        DCHECK(fallback_encoding >= 0 && fallback_encoding < ENC_COUNT,
               "a decode was given a fallback that is not an encoding in this registry — §4.2's get an encoding "
               "is what a caller turns a label into one with, and its failure is the caller's own answer");
        enc = bom >= 0 ? bom : fallback_encoding;
        eat = bom < 0 ? 0 : bom == ENC_UTF_8 ? 3u : 2u;
    } else if (hook == ENC_HOOK_UTF8_DECODE) {
        /* §6's UTF-8 decode: "Let buffer be the result of peeking three bytes from ioQueue, converted to a byte
           sequence. If buffer is 0xEF 0xBB 0xBF, then read three bytes from ioQueue. (Do nothing with those
           bytes.)" Peeking three bytes of a shorter queue answers what is there. */
        eat = n >= sizeof BOM && memcmp(p, BOM, sizeof BOM) == 0 ? sizeof BOM : 0;
    } else {
        DCHECK(hook == ENC_HOOK_UTF8_DECODE_WITHOUT_BOM, "a hook this file does not define was asked to run");
    }
    run->d.enc = (EncodingId)enc;
    run->d.fatal = 0;                  /* every hook here runs "replacement", which is what makes U+FFFD */
    decoder_reset(&run->d);
    run->read = run->uncharged = eat;
}

/* One stint of process a queue over `p[0 .. n)`, the queue the run began over: it reads to the next multiple of
   `max` bytes of the queue (a BOM counting as read) or to the end, and is charged as THREAD_WORK_DECODE by the
   bytes it read, a BOM with the first stint, so a run's charges are a function of the queue and `max`. The
   stint that reads the queue's end flushes it. Answers whether the run has ended. */
static int hook_run_stint(EncHookRun *run, const char *p, size_t n, size_t max)
{
    ThreadWorkSpan tw;
    size_t from = run->read, to, next;
    int r;

    DCHECKF(!run->ended && from <= n && max > 3,
            "a hook stint was asked of a run that ended, past its queue (%zu of %zu), or of fewer bytes than a "
            "BOM", from, n);
    next = (from / max + 1) * max;
    to = next >= n || next < from ? n : next;
    thread_work_begin(&tw);
    r = decoder_run(&run->d, (const uint8_t *)p + from, to - from, &run->o);
    DCHECK(r >= 0, "a decode in \"replacement\" error mode answered an error — that mode pushes U+FFFD and "
                   "continues, so there is nothing for it to answer with");
    run->read = to;
    if (r == 1 || to == n) {
        /* The end of the queue: an input that stops inside a sequence is one error, so a trailing `%C3` is one
           U+FFFD rather than nothing. */
        r = decoder_flush(&run->d, &run->o);
        DCHECK(r == 0, "the end-of-queue flush of a \"replacement\" decode answered an error, which only the "
                       "\"fatal\" mode can produce");
        run->ended = 1;
    }
    thread_work_end(&tw, THREAD_WORK_DECODE, to - from + run->uncharged);
    thread_work_charge(THREAD_WORK_DECODE, to - from + run->uncharged);
    run->uncharged = 0;
    return run->ended;
}

/* The ended run's output: malloc'd, NUL-terminated, well-formed UTF-8 with `*out_n` its length (not strlen when
   a U+0000 decoded; the terminator is a guard beside the length). */
static char *hook_run_take(EncHookRun *run, size_t *out_n)
{
    char *g;

    DCHECK(run->ended, "a hook's output was taken before its queue was read to its end");
    g = lexbor_realloc(run->o.b, run->o.n + 1);
    CHECK(g, "encoding: OOM terminating a decode");
    g[run->o.n] = 0;
    if (out_n) *out_n = run->o.n;
    run->o.b = NULL;
    return g;
}

static char *hook_decode_whole(EncHook hook, int fallback_encoding, const char *p, size_t n, size_t *out_n)
{
    EncHookRun run;

    hook_run_init(&run, hook, fallback_encoding, p, n);
    (void)hook_run_stint(&run, p, n, SIZE_MAX);
    return hook_run_take(&run, out_n);
}

EncHookRun *encoding_hook_run_new(EncHook hook, int fallback_encoding, const char *p, size_t n)
{
    EncHookRun *run = malloc(sizeof *run);

    CHECK(run, "encoding: OOM beginning a hook's decode");
    hook_run_init(run, hook, fallback_encoding, p, n);
    return run;
}

int encoding_hook_run_stint(EncHookRun *run, const char *p, size_t n, size_t max)
{
    DCHECK(run != NULL, "a hook stint was asked of no run");
    return hook_run_stint(run, p, n, max);
}

size_t encoding_hook_run_read(const EncHookRun *run)
{
    DCHECK(run != NULL, "a hook run's progress was asked of no run");
    return run->read;
}

char *encoding_hook_run_take(EncHookRun *run, size_t *out_n)
{
    char *text;

    DCHECK(run != NULL, "a hook's output was taken from no run");
    text = hook_run_take(run, out_n);
    free(run);
    return text;
}

void encoding_hook_run_free(EncHookRun *run)
{
    if (run == NULL) return;
    dec_buf_free(&run->o);
    free(run);
}

/* §6 "Hooks for standards"' UTF-8 decode, whole. */
char *encoding_utf8_decode(const char *p, size_t n, size_t *out_n)
{
    return hook_decode_whole(ENC_HOOK_UTF8_DECODE, 0, p, n, out_n);
}

/* §6.1's BOM SNIFF — the table, in the order the standard writes it, and -1 for its null. The 0xFF 0xFE row is
   BELOW 0xFE 0xFF and both are below the three-byte UTF-8 row, which is what "starting with the first one and
   going down" decides for a sequence that starts 0xEF 0xBB 0xBF: it is the UTF-8 BOM, not two candidates. */
int encoding_bom_sniff(const char *p, size_t n)
{
    const unsigned char *u = (const unsigned char *)p;

    /* PEEKING THREE BYTES OF A QUEUE WITH FEWER IN IT ANSWERS WHAT IS THERE — a two-byte sequence can still be
       a UTF-16 BOM and can never be the UTF-8 one, which is why each row carries its own length test. */
    if (n >= 3 && u[0] == 0xEF && u[1] == 0xBB && u[2] == 0xBF) return ENC_UTF_8;
    if (n >= 2 && u[0] == 0xFE && u[1] == 0xFF) return ENC_UTF_16BE;
    if (n >= 2 && u[0] == 0xFF && u[1] == 0xFE) return ENC_UTF_16LE;
    return -1;
}

/* §6.1 "Legacy hooks for standards"' decode, whole. */
char *encoding_decode(const char *p, size_t n, int fallback_encoding, size_t *out_n)
{
    return hook_decode_whole(ENC_HOOK_DECODE, fallback_encoding, p, n, out_n);
}

/* §6's UTF-8 decode without BOM, whole. */
char *encoding_utf8_decode_without_bom(const char *p, size_t n, size_t *out_n)
{
    return hook_decode_whole(ENC_HOOK_UTF8_DECODE_WITHOUT_BOM, 0, p, n, out_n);
}

static void enc_put_bytes(EncBuf *o, const void *b, size_t k)
{
    if (o->n + k > o->cap) {
        size_t want = o->cap ? o->cap : 64;
        char *g;

        while (want < o->n + k) want *= 2;
        g = lexbor_realloc(o->b, want);
        CHECK(g, "encoding: OOM encoding");
        o->b = g;
        o->cap = want;
    }
    memcpy(o->b + o->n, b, k);
    o->n += k;
}

/* One code point through `e`, per §4.1 process an item: its bytes onto `o`, an encoder's restore (ISO-2022-JP's
   jis0208 exit) encoding it again. Answers 0, or the error's code point (§12.2.2 reports U+FFFD for U+000E,
   U+000F and U+001B). */
static uint32_t enc_encode_item(lxb_encoding_encode_t *e, EncBuf *o, uint32_t cp)
{
    lxb_char_t buf[16], *w;
    int8_t r;

    for (;;) {
        w = buf;
        r = e->encoding_data->encode_single(e, &w, buf + sizeof buf, cp);
        enc_put_bytes(o, buf, (size_t)(w - buf));
        if (r != LXB_ENCODING_ENCODE_RESTORE) break;
    }
    DCHECK(r != LXB_ENCODING_ENCODE_SMALL_BUFFER, "an encoder needed more than 16 bytes for one code point");
    if (r >= 0) return 0;
    return e->encoding_data->encoding == LXB_ENCODING_ISO_2022_JP && (cp == 0x0E || cp == 0x0F || cp == 0x1B)
         ? 0xFFFD : cp;
}

char *encoding_encode(int enc, const char *p, size_t n, EncodeErrorMode mode, size_t *out_n)
{
    const char *name = encoding_name(enc);
    const lxb_encoding_data_t *data = lxb_encoding_data_by_name((const lxb_char_t *)name, strlen(name));
    const lxb_char_t *s = (const lxb_char_t *)p, *end = s + n;
    lxb_encoding_encode_t e;
    lxb_char_t tail[8], *w = tail;
    EncBuf o = { 0 };

    DCHECK(encoding_output_encoding(enc) == enc && data != NULL,
           "an encode was asked of an encoding that is not an output encoding (§4.3) or that Lexbor does not name");
    DCHECK(encoding_is_scalar_value_string(p, n), "an encode was handed bytes that are not a scalar value string");
    lxb_encoding_encode_init_single(&e, data);
    while (s < end) {
        uint32_t err = enc_encode_item(&e, &o, lxb_encoding_decode_valid_utf_8_single(&s, end));
        char ncr[24];
        int k;

        if (err == 0) continue;
        if (mode == ENCODE_PERCENT_REFERENCE) {
            k = snprintf(ncr, sizeof ncr, "%%26%%23%u%%3B", (unsigned)err);
            enc_put_bytes(&o, ncr, (size_t)k);
            continue;
        }
        k = snprintf(ncr, sizeof ncr, "&#%u;", (unsigned)err);
        if (mode == ENCODE_OR_FAIL) { enc_put_bytes(&o, ncr, (size_t)k); continue; }
        /* §4.1 process an item, "html" mode: the reference is prepended to the queue, so it is encoded too. */
        for (int i = 0; i < k; i++) {
            uint32_t again = enc_encode_item(&e, &o, (unsigned char)ncr[i]);

            DCHECK(again == 0, "an encoder refused an ASCII character of a numeric character reference");
            (void)again;
        }
    }
    (void)lxb_encoding_encode_finish_single(&e, &w, tail + sizeof tail);   /* end-of-queue: ISO-2022-JP's ESC ( B */
    enc_put_bytes(&o, tail, (size_t)(w - tail));
    thread_work_charge(THREAD_WORK_DECODE, n);
    *out_n = o.n;
    return o.b ? o.b : lexbor_calloc(1, 1);
}

bool encoding_is_scalar_value_string(const char *p, size_t n)
{
    EncDecoder d;
    EncBuf o = { 0 };
    int r;

    memset(&d, 0, sizeof d);
    d.enc = ENC_UTF_8;
    /* "fatal" is the mode that RETURNS the error instead of replacing it, so it is the mode a PREDICATE asks
       in — and asking the decoder is what keeps this one statement about well-formedness rather than a second
       validator that would disagree with the decoder about an overlong form. */
    d.fatal = 1;
    decoder_reset(&d);
    r = decoder_run(&d, (const uint8_t *)p, n, &o);
    /* A sequence the bytes END inside is not a scalar value either — that is the same end-of-queue error the
       decode hook above turns into U+FFFD, asked through the SAME flush so that "ended mid-sequence" is one
       statement rather than a second one that agrees only for UTF-8. In "fatal" mode the flush RETURNS that
       error instead of pushing a replacement, which is exactly what a predicate wants. */
    if (r == 0) r = decoder_flush(&d, &o);
    dec_buf_free(&o);
    return r == 0;
}

char *encoding_scalar_value_string(const char *p, size_t n, size_t *out_n)
{
    const unsigned char *u = (const unsigned char *)p;
    char *o = lexbor_malloc(n + 1);
    size_t i = 0, k = 0;

    CHECK(o != NULL, "OOM converting a string into a scalar value string");
    while (i < n) {
        /* A surrogate code point's three bytes and U+FFFD's three bytes (EF BF BD): the length never grows. */
        if (n - i >= 3 && u[i] == 0xED && u[i + 1] >= 0xA0 && u[i + 1] <= 0xBF && (u[i + 2] & 0xC0) == 0x80) {
            o[k++] = (char)0xEF;
            o[k++] = (char)0xBF;
            o[k++] = (char)0xBD;
            i += 3;
            continue;
        }
        o[k++] = p[i++];
    }
    o[k] = '\0';
    DCHECKF(encoding_is_scalar_value_string(o, k),
            "a string's C form of %zu bytes holds a malformed sequence other than a surrogate's: the engine's "
            "strings are UTF-8 apart from QuickJS's unpaired surrogates", n);
    thread_work_charge(THREAD_WORK_DECODE, n);
    *out_n = k;
    return o;
}

/* §7.2's constructor. `label` resolving to `replacement` is a RangeError as much as an unknown label is — the
   replacement encoding exists to make a hostile label decode to one error rather than to something scriptable,
   and the standard refuses to let a page name it.
   IT IS §7.2 "Interface TextDecoder" AND NOT §7.1, which is "Interface mixin TextDecoderCommon" — the mixin
   holds the associated state and the `encoding`/`fatal`/`ignoreBOM` getters and declares no constructor at
   all. This file's own later statements of the same fact already say §7.2 (the prototype pair at the end of
   this file, and the detached-buffer paragraph above), so the two numbers stood side by side in one component;
   §7.1 is a LIVE section about something else, which is the failure mode a wrong number has and a missing one
   does not. Every §7.1 left in this file is the mixin's own — the associated state, the `encoding` getter's
   "ASCII lowercased", and "serialize I/O queue"'s BOM removal — and a §7.1 that names a constructor, a
   `decode()`, a `stream` option or a TypeError is this mistake returning. */
/* WHERE THIS MACHINE RESTS. §7.2's constructor is five steps and none of them can run the page's code — the
   declaration has converted `label` to a DOMString and the options dictionary to booleans before this is
   entered — so the machine has one stage and never returns to it. */
#define DEC_CTOR_STAGES(X) \
    X(DEC_CTOR_BUILD = IDL_STEP_FIRST, \
      "Encoding §7.2 new TextDecoder(label, options) steps 1-5 (get an encoding from label, the RangeError a " \
      "failure or `replacement` is, then this's encoding, error mode and ignore BOM)")
enum { DEC_CTOR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DEC_CTOR_STEPS[] = { DEC_CTOR_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { int unused; } JSDecoderCtorState;

static void js_dec_ctor_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

static int js_dec_ctor_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSValueConst options;
    const char *label;
    size_t label_len;
    int id;
    TextDecoderRec *rec;
    JSValue obj;

    (void)st; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == DEC_CTOR_BUILD, "the TextDecoder constructor resumed at a stage §7.2 does not have");
    /* §7.2 declares `constructor(optional DOMString label = "utf-8", optional TextDecoderOptions options = {})`
       — BOTH positions carry a declared default, so Web IDL §3.6 "Overload resolution algorithm" steps 15.4.1
       and 16.1 fill both for every call and §3.6 never appends "missing" at either. The `"utf-8"` this body
       used to substitute for itself was the IDL's OWN declaration re-derived in a consumer, which is what
       core/idl_args.h's idl_arg_default exists to end: with only "absent" to say, every member declared that
       way re-derives its default again with nothing keeping the copies equal. The declaration states it now —
       see encoding_init — and the count is fixed at the member's full width for the same reason. */
    DCHECK(argc == 2,
           "§7.2's TextDecoder constructor declares two positions, one with a `= \"utf-8\"` default and one a "
           "dictionary, so Web IDL §3.6 steps 15.4.1 and 16.1 fill both for every call and this body is handed "
           "exactly two arguments — a different count means encoding_init lost its idl_arg_default or its "
           "argument list, and the label read below would be off the end");
    options = argv[1];
    label = JS_ToCStringLen(ctx, &label_len, argv[0]);
    if (!label) return -1;
    id = encoding_get(label, label_len);
    JS_FreeCString(ctx, label);
    if (id < 0 || id == ENC_REPLACEMENT)
        return JS_ThrowRangeError(ctx, "the label does not name a usable encoding"), -1;

    {
        JSValue proto = JS_GetClassProto(ctx, g_dec_class);
        DCHECK(!JS_IsNull(proto), "a TextDecoder was minted in a realm that never ran its install");
        obj = JS_NewObjectProtoClass(ctx, proto, g_dec_class);
        JS_FreeValue(ctx, proto);
    }
    if (JS_IsException(obj)) return -1;
    rec = c_alloc_record(sizeof *rec);   /* a record the capture opens to a flow's writes (solver/c_alloc.h) */
    decoder_init(&rec->dec, id, idl_dict_bool(ctx, options, "fatal"), idl_dict_bool(ctx, options, "ignoreBOM"));
    rec->held = JS_UNDEFINED;
    rec->held_example = 1u;
    JS_SetOpaque(obj, rec);
    *presult = obj;
    return 0;
}

static const IdlStepDecl js_dec_ctor_decl = {
    js_dec_ctor_step, sizeof(JSDecoderCtorState), js_dec_ctor_visit, NULL,
    "Encoding §7.2 new TextDecoder(label, options)", DEC_CTOR_STEPS
};

/* ---- §7.4 Interface TextEncoder ---------------------------------------------------------------------------
 *
 * Always UTF-8, by the standard rather than by simplification: §7.4 gives the constructor no arguments and
 * §7.3 Interface mixin TextEncoderCommon fixes `encoding` at "utf-8", because a page that wants other bytes is
 * meant to build them itself. */

static JSValue js_encoder_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    if (!JS_GetOpaque(this_val, g_enc_class) && !JS_IsObject(this_val))
        return JS_ThrowTypeError(ctx, "not a TextEncoder");
    /* §7.3 Interface mixin TextEncoderCommon: "The `encoding` getter steps are to return "utf-8"." */
    return JS_NewString(ctx, "utf-8");
}

static JSValue js_encoder_encode(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    size_t len = 0;
    const char *s;
    JSValue r;

    (void)magic;
    if (JS_GetOpaque(this_val, g_enc_class) == NULL && !JS_IsObject(this_val))
        return JS_ThrowTypeError(ctx, "not a TextEncoder");
    /* §7.4's `encode(input)` STEPS HAVE NO "IF GIVEN" IN THEM — step 1 is "Convert input to an I/O queue of
       scalar values" unconditionally — and the IDL is what makes that total: `optional USVString input = ""`
       declares a DEFAULT, so Web IDL §3.6 "Overload resolution algorithm" step 15.4.1 (the page reached the
       position and passed `undefined`) and step 16.1 (it stopped short) both append THAT value and §3.6 never
       appends "missing" here. The declaration states it — see encoding_init's idl_arg_default — so position 0
       always holds an IDL value and this body has no absence to test for. */
    DCHECK(argc == 1,
           "§7.4's `encode(optional USVString input = \"\")` declares ONE position and declares it with a "
           "default, so Web IDL §3.6 steps 15.4.1 and 16.1 fill it for every call and the machine hands this "
           "body exactly one argument — a different count means the declaration in encoding_init lost either "
           "its argument list or its idl_arg_default, and the reads below would be off the end");
    /* An unknown input is encoded as its example, and the output is recorded as this codec's image of the
       unknown (JS_NewUint8ArrayImage): its length is an unknown derived from the input, every element the page
       reads is an unknown derived from it, and a bulk consumer finds the run with JS_BufferSourceUnknowns. The
       example takes §3.2.12's USVString conversion here because the declaration crossed the unknown
       unconverted. An input with no primitive example yields the image with no example bytes: its length and
       every element are unknowns with no example. */
    if (concolic_is(argv[0])) {
        JSValue ex = concolic_example_string(ctx, argv[0]);
        const char *b;
        size_t blen = 0;

        if (JS_IsUndefined(ex))
            return JS_NewUint8ArrayImage(ctx, NULL, 0, argv[0], "TextEncoder.encode");
        ex = JS_ToScalarValueString(ctx, ex);
        if (JS_IsException(ex))
            return JS_EXCEPTION;
        b = JS_ToCStringLen(ctx, &blen, ex);
        JS_FreeValue(ctx, ex);
        if (!b)
            return JS_EXCEPTION;
        r = JS_NewUint8ArrayImage(ctx, (const uint8_t *)b, blen, argv[0], "TextEncoder.encode");
        JS_FreeCString(ctx, b);
        return r;
    }
    /* The declaration already ran the USVString conversion, so lone surrogates are U+FFFD and this is the
       string's UTF-8 — which is exactly what §7.4's encode(input) steps say to answer with. The `s ? s : ""`
       that stood here was doing TWO jobs and the second was a swallow: it stood in for the absent argument the
       declaration now supplies, AND it turned a failed conversion into an empty Uint8Array with the throw
       still pending. Only the second reader is left, and dropping a pending exception is what §Offensive
       programming forbids — so the failure propagates. */
    s = JS_ToCStringLen(ctx, &len, argv[0]);
    if (!s) return JS_EXCEPTION;
    r = JS_NewUint8ArrayCopy(ctx, (const uint8_t *)s, len);
    JS_FreeCString(ctx, s);
    return r;
}

/* `dictionary TextEncoderEncodeIntoResult { unsigned long long read; unsigned long long written; }`, the
   dictionary §7.4 returns. */
static const IdlDictMember ENCODE_INTO_RESULT_MEMBERS[] = {
    { "read",    IDL_UNSIGNED_LONG_LONG, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
    { "written", IDL_UNSIGNED_LONG_LONG, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
};
static const IdlDictDecl ENCODE_INTO_RESULT = {
    "TextEncoderEncodeIntoResult", ENCODE_INTO_RESULT_MEMBERS,
    (int)(sizeof ENCODE_INTO_RESULT_MEMBERS / sizeof *ENCODE_INTO_RESULT_MEMBERS)
};

/* §7.4's encodeInto(source, destination). It writes into the page's own buffer and reports how far it got, and
   the report is the whole point: it must never write a PARTIAL code unit sequence, so the loop stops at the
   last whole one. */
static JSValue js_encoder_encode_into(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                      int magic)
{
    size_t len = 0, dlen = 0, off = 0, whole = 0, w = 0, i = 0;
    const char *s;
    uint8_t *dst;
    JSValue view;
    uint64_t read = 0;

    (void)magic;
    if (JS_GetOpaque(this_val, g_enc_class) == NULL && !JS_IsObject(this_val))
        return JS_ThrowTypeError(ctx, "not a TextEncoder");
    /* §7.4 DECLARES `[AllowShared] Uint8Array destination`, AND THE DECLARATION IS WHAT CONVERTS IT — Web IDL
       §3.2.26 Buffer source types step 2's brand against Uint8Array's own [[TypedArrayName]], then step 4's
       refusal of a buffer that is not fixed-length ([AllowShared] is what switches step 3's off). A body's own
       `JS_GetTypedArrayType(argv[1]) != JS_TYPED_ARRAY_UINT8` stood here and got step 2 right while asking
       steps 3 and 4 nothing, which is exactly how a length-tracking view over a resized buffer reached the
       write below. So this is the two-sided half and not a second test: it states what the conversion
       guarantees at the one position that WRITES, where an assert firing anywhere further in would already be
       a defect that reached the algorithm. */
    DCHECK(argc == 2,
           "§7.4's encodeInto declares two REQUIRED arguments, so Web IDL §3.6's argument-count check throws "
           "before this body runs and there is no absent destination to answer for");
    DCHECK(JS_GetTypedArrayType(argv[1]) == JS_TYPED_ARRAY_UINT8 && JS_IsFixedLengthBufferSource(argv[1]),
           "§7.4 encodeInto's destination reached the body without §3.2.26 Buffer source types' conversion — "
           "the position is declared IDL_TYPED_ARRAY with idl_typed_array(1, JS_TYPED_ARRAY_UINT8, …), which "
           "brands it and refuses a resizable buffer, so a value that is neither means this member was "
           "installed from a mint that never ran the declaration");
    /* AN UNKNOWN SOURCE IS A DIFFERENT QUESTION FROM encode()'s, AND THIS ENGINE CANNOT ANSWER IT YET. encode()
       hands the page a NEW Uint8Array recorded as a codec image; §7.4's encodeInto WRITES
       INTO THE PAGE'S OWN BUFFER. Answering `read`/`written` while leaving the bytes untouched would report a
       write that did not happen: the page then reads real zeroes out of a buffer it believes holds the
       encoding of attacker-controlled input.
       THE CAPABILITY THIS NAMED IS BUILT, AND THE SENTENCE IT RESTED ON IS REWRITTEN RATHER THAN DELETED —
       `a Uint8Array element is a number, so there is nowhere in one to put an unknown byte` was true of the
       DATA BLOCK and never of the buffer OBJECT. A span list now sits beside the block: the block carries an
       EXAMPLE and the span is the FACT, and 10.4.5.18 TypedArraySetElement records one through the ORDINARY
       element write, so a writer reaches it by writing normally rather than by calling anything.
       SO THIS ARM IS NOW BUILDABLE AND IS THE NEXT DIFF, which is what keeps this a crash and not a residual:
       §7.4's step 5 loop would write each byte through the ordinary typed-array element store — the unknown
       where the source is unknown, the real byte where it is not — and the span records it. WHAT MUST NOT BE
       DONE WHILE BUILDING IT is the thing §@H forbids: a span is recorded even where NO byte is written,
       because an unknown may carry no example, and writing `0` there would invent a value known only to
       satisfy the loop. HOW ITS ABSENCE SHOWS, until then: `enc.encodeInto(location.hash, buf)` — an ordinary
       bundle's own spelling — aborts this engine rather than encoding. */
    DCHECK(!concolic_is(argv[0]),
           "§7.4 encodeInto(source, destination) was given an unknown SOURCE — its destination is a "
           "Uint8Array, and this engine does not yet write the unknown bytes into it, so it would report "
           "`read`/`written` over a buffer it never touched. THE STORE THIS ONCE ASKED FOR EXISTS — "
           "10.4.5.18 TypedArraySetElement keeps a span beside the data block and records one through the "
           "ORDINARY element write, with no entry to call — so what is left is §7.4's step 5 loop writing "
           "through it, and that is a diff rather than a capability");
    /* A DETACHED DESTINATION IS NOT THIS ALGORITHM'S ERROR — IT IS A WINDOW OF ZERO BYTES, AND Encoding §7.4
       STATES THAT WITHOUT A DETACH TEST OF ITS OWN. encodeInto is not one of Web IDL §3.2.26's byte-COPY
       callers. Encoding §7.4's loop asks whether "destination's byte length − written is greater than or equal
       to the number of bytes in result" and then says "Write the bytes in result into destination, with
       startingOffset set to written", which are §3.2.26's OTHER two operations. `The byte length of a buffer
       source type instance` returns
       jsBufferSource.[[ByteLength]] for a view, and ECMAScript §10.4.5.12 TypedArrayByteLength answers 0 for a
       view whose buffer is detached — so that first test is false on the very first pass,
       it breaks, and the method returns «[ "read" → 0, "written" → 0 ]». wpt
       encoding/encodeInto.any.js's "encodeInto() and a detached output buffer" requires exactly that pair, for
       both an empty and a non-empty source.
       SO THE ANSWER IS THE SAME SHAPE AS §3.2.26 STEP 7'S AND ARRIVES BY A DIFFERENT ROUTE, and the route is
       why the test has to be HERE rather than left to the read below: JS_GetArrayBufferView refuses an
       out-of-bounds view and a detached buffer makes every view over it out of bounds, so this returned a
       TypeError where the spec returns a pair. The DECLARATION cannot answer it either — §3.2.26's four
       conversions refuse a shared and a resizable buffer and say nothing whatever about a detached one.
       Nothing below runs on this path: the source coercion is over an already-converted USVString, and a
       zero-length window is a write of no bytes, so there is no COW capture to make either. */
    if (JS_IsDetachedBufferSource(argv[1]))
        goto report;
    view = JS_GetArrayBufferView(ctx, argv[1], &off, &dlen);
    DCHECK(!JS_IsException(view),
           "§7.4's destination is out of bounds with a buffer that is not detached — the detach is answered "
           "above and IDL_TYPED_ARRAY refused a resizable buffer at the conversion, so an out-of-bounds view "
           "has grown a third cause");
    if (JS_IsException(view)) return JS_EXCEPTION;
    dst = JS_GetArrayBuffer(ctx, &whole, view);
    if (!dst) { JS_FreeValue(ctx, view); return JS_EXCEPTION; }
    /* THE LOOP BELOW BOUNDS ITSELF BY `dlen` AND WRITES THROUGH `dst + off`, so the two numbers have to be one
       fact about one allocation, and until this line nothing said so. They come from two different engine
       exports — the window from JS_GetArrayBufferView, the size from JS_GetArrayBuffer — and there was a
       length-tracking view for which they disagreed: JS_GetArrayBufferView answered with the [[ByteLength]]
       slot, which typed_array_init writes once, so `enc.encodeInto("A".repeat(64), v)` after `rab.resize(8)`
       wrote 64 bytes into an 8-byte allocation and reported `written: 64`. Both exports now derive the length
       per ECMAScript §10.4.5.12 TypedArrayByteLength, so this asserts the agreement rather than creating it —
       which is what makes it a DCHECK. AND IT IS NOW THE SECOND LINE OF DEFENCE RATHER THAN THE ONLY ONE: the
       destination is declared IDL_TYPED_ARRAY, so §3.2.26 Buffer source types step 4 has already refused a
       resizable buffer at the conversion and this position can no longer be SHOWN the view whose two numbers
       disagreed. That is what the refusal belonging to the TYPE buys — this assert states an invariant about
       two engine exports instead of standing between a page and an eight-byte allocation. */
    DCHECK(off <= whole && dlen <= whole - off,
           "§7.4 encodeInto's destination window is outside its own buffer — JS_GetArrayBufferView and "
           "JS_GetArrayBuffer disagree about one allocation, and the write below is bounded by the first");
    /* forced-exec TIME-TRAVEL: THE BYTES BELOW ARE THE PAGE'S OWN BUFFER, so they are shared state and the
       running flow's delta must hold them before the first one changes. The engine routes every typed-array
       and DataView writer of its own through cow_capture_bytes, and nothing in it can see THIS write — a host
       component was handed a raw pointer, so `enc.encodeInto(s, sharedU8)` left one flow's bytes standing in
       the baseline for every sibling and standing through the unapply whose job is to take them back out. The
       unit is the BUFFER and not the view's elements for the reason cow.h gives, which is why the capture
       names `view` (JS_GetArrayBufferView answers with the buffer object, the same one the engine's hook
       passes). BEFORE the coercion below, because a `toString` that detaches this buffer must find its bytes
       already recorded. */
    cow_capture_buffer(ctx, view);
    dst += off;
    s = JS_ToCStringLen(ctx, &len, argv[0]);
    if (!s) { JS_FreeValue(ctx, view); return JS_EXCEPTION; }

    while (i < len) {
        /* One whole UTF-8 sequence at a time, so a destination that ends mid-sequence gets none of it. */
        size_t seq = 1;
        unsigned char c = (unsigned char)s[i];
        if (c >= 0xF0) seq = 4; else if (c >= 0xE0) seq = 3; else if (c >= 0xC0) seq = 2;
        if (w + seq > dlen) break;
        memcpy(dst + w, s + i, seq);
        w += seq;
        i += seq;
        /* `read` counts UTF-16 code UNITS, which is what the page's string is measured in — a sequence of four
           UTF-8 bytes is one code point and TWO units. */
        read += seq == 4 ? 2 : 1;
    }
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, view);
report:
    /* ONE report for both routes — the pair is §7.4's last step and a detached destination reaches it with the
       counters it was initialised with, which IS the pair the loop would have produced over a zero-byte
       window. A second construction here would be a second place for the two names to drift. */
    {
        JSValue vals[] = { JS_NewInt64(ctx, (int64_t)read), JS_NewInt64(ctx, (int64_t)w) };

        return idl_dict_to_js(ctx, &ENCODE_INTO_RESULT, vals);
    }
}

/* WHERE THIS MACHINE RESTS. §7.4's constructor steps "are to do nothing" — so the one stage this machine has
   is the object §3.7.1 creates, and there is nothing after it. */
#define ENC_CTOR_STAGES(X) \
    X(ENC_CTOR_BUILD = IDL_STEP_FIRST, \
      "Encoding §7.4 new TextEncoder() (the constructor steps are to do nothing; Web IDL §3.7.1's `new` " \
      "requirement and the object it creates are the whole of it)")
enum { ENC_CTOR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const ENC_CTOR_STEPS[] = { ENC_CTOR_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { int unused; } JSEncoderCtorState;

static void js_enc_ctor_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

static int js_enc_ctor_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    (void)st; (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == ENC_CTOR_BUILD, "the TextEncoder constructor resumed at a stage §7.4 does not have");
    {
        JSValue proto = JS_GetClassProto(ctx, g_enc_class);
        DCHECK(!JS_IsNull(proto), "a TextEncoder was minted in a realm that never ran its install");
        *presult = JS_NewObjectProtoClass(ctx, proto, g_enc_class);
        JS_FreeValue(ctx, proto);
    }
    return JS_IsException(*presult) ? -1 : 0;
}

static const IdlStepDecl js_enc_ctor_decl = {
    js_enc_ctor_step, sizeof(JSEncoderCtorState), js_enc_ctor_visit, NULL,
    "Encoding §7.4 new TextEncoder()", ENC_CTOR_STEPS
};

/* ---- install ---------------------------------------------------------------------------------------------- */

static const IdlDictMember DECODER_OPTIONS[] = {
    { "fatal",     IDL_BOOLEAN },
    { "ignoreBOM", IDL_BOOLEAN },
};
static const IdlDictMember DECODE_OPTIONS[] = {
    { "stream", IDL_BOOLEAN },
};

/* THE REGISTRY'S TWO COLUMNS, CHECKED AGAINST EACH OTHER IN THE BINARY THAT SHIPPED THEM. §4.2 Names and
   labels states the relation — "For each encoding, ASCII-lowercasing its name yields one of its labels" — and
   encgen.mjs refuses to emit a table that violates it, which is a fact about the GENERATOR and says nothing
   about the header a given build compiled. This is that sentence run against these bytes: every name in the
   Name column lowercases to a label, "get an encoding" resolves that label back to the encoding it names, and
   the index §7.1's getter reads points at exactly that row. It walks 40 rows once per runtime and observes
   nothing the program can see, which is what lets it be a DCHECK's condition. */
static bool encoding_registry_consistent(void)
{
    int i;

    for (i = 0; i < ENC_COUNT; i++) {
        const char *name = ENCODING_NAMES[i];
        size_t n = strlen(name), k;
        char lower[64];

        if (n == 0 || n >= sizeof lower) return false;
        for (k = 0; k < n; k++)
            lower[k] = (name[k] >= 'A' && name[k] <= 'Z') ? (char)(name[k] - 'A' + 'a') : name[k];
        if (encoding_get(lower, n) != i) return false;
        if (ENCODING_NAME_LABEL[i] < 0 || ENCODING_NAME_LABEL[i] >= ENCODING_LABEL_N) return false;
        if (ENCODING_LABELS[ENCODING_NAME_LABEL[i]].id != (EncodingId)i) return false;
        if (strlen(ENCODING_LABELS[ENCODING_NAME_LABEL[i]].label) != n ||
            memcmp(ENCODING_LABELS[ENCODING_NAME_LABEL[i]].label, lower, n) != 0) return false;
    }
    return true;
}

void encoding_init(JSContext *ctx)
{
    JSClassDef dec_def = { "TextDecoder", .finalizer = decoder_finalizer, .gc_mark = decoder_gc_mark };
    JSClassDef enc_def = { "TextEncoder", .finalizer = encoder_finalizer };
    JSRuntime *rt = JS_GetRuntime(ctx);
    static const IdlArgType DEC_CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
    static const IdlArgType DECODE_ARGS[2] = { IDL_BUFFERSOURCE, IDL_DICT };
    static const IdlArgType ENCODE_ARGS[1] = { IDL_USVSTRING };
    static const IdlArgType ENCODE_INTO_ARGS[2] = { IDL_USVSTRING, IDL_TYPED_ARRAY };

    DCHECK(g_enc_rt == NULL || g_enc_rt == rt,
           "the Encoding components were installed into a second runtime — their class ids and step ids belong "
           "to the first, and one WASM instance is one document");
    if (g_enc_rt == rt)
        return;
    idl_dict_declare(ctx, &ENCODE_INTO_RESULT);   /* the dictionary encodeInto returns, converted by idl_dict_to_js */
    DCHECK(encoding_registry_consistent(),
           "the Encoding registry's §4.2 Name column and its label table disagree — a name does not "
           "ASCII-lowercase to one of its own encoding's labels, or the index §7.1's `encoding` getter reads "
           "points at another encoding's row; encoding_table.h is generated by engine/encgen.mjs from the "
           "standard's own encodings.json and the two columns must be regenerated together");
    g_enc_rt = rt;
    JS_NewClassID(rt, &g_dec_class);
    JS_NewClass(rt, g_dec_class, &dec_def);
    JS_NewClassID(rt, &g_enc_class);
    JS_NewClass(rt, g_enc_class, &enc_def);
    /* THE AGENT STATE THOSE FOUR LINES JUST CREATED, DECLARED BESIDE THEM. `encoding` is this file's own row
       on core/platform.c's list, and the row could declare nothing at all until it had a release column: a
       row with agent state and an EMPTY release is what platform_check_agent_state fires on. Both ids are
       inside the window that file's declare column brackets with `minted == declared`. */
    agent_state_class("encoding", &g_dec_class,
                      "Encoding §7.2's TextDecoder class — the brand its three members' receivers are checked "
                      "against and the per-realm prototype slot");
    agent_state_class("encoding", &g_enc_class,
                      "Encoding §7.4's TextEncoder class — the per-realm prototype slot; §7.3 makes the "
                      "encoding always UTF-8, so the object it brands holds nothing");

    g_id_decode = idl_method_id_step(ctx, DECODE_ARGS, 2, DECODE_OPTIONS,
                                     (int)(sizeof DECODE_OPTIONS / sizeof DECODE_OPTIONS[0]),
                                     &js_decoder_decode_decl, 0);
    /* §7.2 "Interface TextDecoder":
       `USVString decode(optional AllowSharedBufferSource input, optional TextDecodeOptions options = {})`.
       Position 0 carries NO default, which is what makes §7.2's own step 3 read "If input is given, then push
       a copy of input to this's I/O queue" — the one arm of this component where Web IDL §3.6 step 15.4.2's
       "missing" is reachable, and the machine's setup arm is what asks it. Position 1's `= {}` needs no
       idl_arg_default: a DICTIONARY position is converted for every call whatever the page passed, which is
       what §3.2.17 makes converting `undefined` to a dictionary produce. */
    idl_optional_from(0);
    g_id_encode = idl_method_id(ctx, ENCODE_ARGS, 1, js_encoder_encode, 0);
    /* §7.4 "Interface TextEncoder": `[NewObject] Uint8Array encode(optional USVString input = "")`. THE
       DEFAULT IS DECLARED, so Web IDL §3.6 step 15.4.1 (`encode(undefined)`) and step 16.1 (`encode()`) both
       append the empty string and neither reaches 15.4.2's "missing" — which is what makes §7.4's step 1,
       "Convert input to an I/O queue of scalar values", total. It was omitted here and js_encoder_encode
       substituted the empty string for itself; the IDL's own declaration re-derived in a consumer is the
       shape idl_arg_default exists to end. */
    idl_optional_from(0);
    idl_arg_default(0, IDL_DEFAULT_STRING, "");
    g_id_encode_into = idl_method_id(ctx, ENCODE_INTO_ARGS, 2, js_encoder_encode_into, 0);
    /* §7.4: `encodeInto(USVString source, [AllowShared] Uint8Array destination)` — Web IDL §3.2.26 Buffer
       source types step 1's T, and the ONE §3.3 attribute that IDL writes. [AllowShared] switches step 3's
       refusal off at this position and leaves step 4's standing, which is what keeps a length-tracking view
       over a resizable buffer out of the write below: that view reports a byte length recomputed at every
       read, and the body bounds its memcpy by the one it was handed. Both arguments are REQUIRED — the IDL
       writes no `optional` — so no idl_optional_from follows and §3.6's count check throws for a call with
       fewer than two. */
    idl_typed_array(1, JS_TYPED_ARRAY_UINT8, /*allow_shared*/ true, /*allow_resizable*/ false);

    g_dec_ctor_stepid = idl_method_id_step(ctx, DEC_CTOR_ARGS, 2, DECODER_OPTIONS,
                                           (int)(sizeof DECODER_OPTIONS / sizeof DECODER_OPTIONS[0]),
                                           &js_dec_ctor_decl, 0);
    /* §7.2 "Interface TextDecoder":
       `constructor(optional DOMString label = "utf-8", optional TextDecoderOptions options = {})`. THE LABEL'S
       DEFAULT IS DECLARED, so Web IDL §3.6 steps 15.4.1 and 16.1 place "utf-8" and js_dec_ctor_step reads a
       string at position 0 for every call — it used to read `undefined` and substitute the same five bytes
       itself. `options`'s `= {}` needs no declaration for the reason `decode`'s does not. */
    idl_optional_from(0);
    idl_arg_default(0, IDL_DEFAULT_STRING, "utf-8");
    g_enc_ctor_stepid = idl_method_id_step(ctx, NULL, 0, NULL, 0, &js_enc_ctor_decl, 0);
    realm_declare_intrinsic(encoding_install_realm);
}

/* ENCODING §7.2 Interface TextDecoder's AND §7.4 Interface TextEncoder's INTERFACE PROTOTYPE OBJECTS, THEIR
   Web IDL §3.7.1 Interface object's INTERFACE OBJECTS, AND Web IDL §3.8's PROPERTY REFERENCES FOR THEM — FOR
   ONE REALM.
   THE INTERFACE OBJECTS ARE HERE BECAUSE Web IDL §3.8 IS GIVEN A REALM. Web IDL §3.8 Platform objects
   implementing interfaces' `define the global property references` is "To define the global property
   references on target, given realm realm", step 1 being "Let interfaces be a list that contains every
   interface that is exposed in realm" — the population is a REALM's and the algorithm names no Document.
   Encoding §7.2 and §7.4 both declare `[Exposed=*]`, so EVERY realm owes both names — and while they were
   placed from core/platform.c's per-document column, a worker realm, which reaches no
   platform_document_install, got neither the objects nor the names. Each prototype is in hand at the point
   its interface object is minted, so the separate per-document entry's two JS_GetClassProto re-reads are
   gone. */
void encoding_install_realm(JSContext *ctx)
{
    JSValue dec_p, enc_p, prev, global, ctor;

    DCHECK(g_dec_class != 0, "a realm asked for TextDecoder.prototype before the class was declared");
    DCHECK(g_dec_ctor_stepid >= 0, "a realm asked for the Encoding globals before encoding_init declared them");
    prev = JS_GetClassProto(ctx, g_dec_class);
    DCHECK(JS_IsNull(prev), "encoding_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);
    global = JS_GetGlobalObject(ctx);

    dec_p = JS_NewObject(ctx);
    CHECK(!JS_IsException(dec_p), "TextDecoder.prototype could not be allocated");
    idl_interface_tag(ctx, dec_p, "TextDecoder");
    idl_install_accessor(ctx, dec_p, "encoding", js_decoder_get, DEC_ENCODING, -1);
    idl_install_accessor(ctx, dec_p, "fatal", js_decoder_get, DEC_FATAL, -1);
    idl_install_accessor(ctx, dec_p, "ignoreBOM", js_decoder_get, DEC_IGNORE_BOM, -1);
    idl_install_method(ctx, dec_p, "decode", g_id_decode);
    ctor = idl_step_constructor(ctx, "TextDecoder", g_dec_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the TextDecoder interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, dec_p);
    /* THE EXPOSURE IS THE DOOR'S ANSWER, NOT A CONDITION HERE: idl_define_global_property_reference asks
       Web IDL §3.3.7 [Exposed] step 1 against this realm's Web IDL §3.3.8 [Global] global names, keyed by the
       identifier it is already handed, so nothing at this site re-derives what the corpus states. */
    idl_define_global_property_reference(ctx, global, "TextDecoder", ctor);
    JS_SetClassProto(ctx, g_dec_class, dec_p);   /* the realm owns it from here */

    enc_p = JS_NewObject(ctx);
    CHECK(!JS_IsException(enc_p), "TextEncoder.prototype could not be allocated");
    idl_interface_tag(ctx, enc_p, "TextEncoder");
    idl_install_accessor(ctx, enc_p, "encoding", js_encoder_get, 0, -1);
    idl_install_method(ctx, enc_p, "encode", g_id_encode);
    idl_install_method(ctx, enc_p, "encodeInto", g_id_encode_into);
    ctor = idl_step_constructor(ctx, "TextEncoder", g_enc_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the TextEncoder interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, enc_p);
    idl_define_global_property_reference(ctx, global, "TextEncoder", ctor);
    JS_SetClassProto(ctx, g_enc_class, enc_p);   /* the realm owns it from here */

    JS_FreeValue(ctx, global);
}

/* THE AGENT'S — core/platform.h's release column. IT TAKES NOTHING, and no line of the old body read the
   JSContext it used to take: §7.2's and §7.4's per-realm prototypes and their interface objects are the
   REALMS' and went with their contexts. core/platform.h says the test is WHAT A RELEASE GIVES BACK — here
   two class ids, a runtime handle and two step ids, with no JSValue and no JSAtom, so unlike `blob` there is
   not even a JS_FreeValueRT to want a runtime for. */
void encoding_free(void)
{
    if (!g_enc_rt)
        return;
    /* the prototypes are the REALMS' — released with their contexts */
    g_enc_rt = NULL;
    /* §7.2'S AND §7.4'S CLASS IDS GO BACK AT 0 — core/agent_state.h's ONE policy for a class id, and not a
       preference: a carried id names a class in a RUNTIME THAT IS GONE, and JS_NewClassID in this fork
       RETURNS a non-zero id it is handed rather than minting, so every TextDecoder and TextEncoder a second
       agent minted would be branded with a number the live runtime never gave out. */
    g_dec_class = g_enc_class = 0;
    g_dec_ctor_stepid = g_enc_ctor_stepid = -1;
}
