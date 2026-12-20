/* The Headers interface — WHATWG Fetch §5, and the HEADER LIST behind it. See headers.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_FETCH_HEADERS_H
#define ENGINE_HOST_BROWSER_CORE_FETCH_HEADERS_H
#include <stdbool.h>
#include <stddef.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/idl_iter.h"

/* §5.1's header list: (name, value) pairs, each name spelled as §2.2.2 append spells it and compared
   byte-case-insensitively, never combined into one entry —
   `Set-Cookie` is the reason the spec keeps them separate, and `getSetCookie` is the member that reads them
   back. It is public because two things need to build one without a JS object in sight: the Headers interface
   itself, and `fetch`'s conversion of an `init.headers` bag into the set an endpoint requires. */
/* A header list in C states bytes: a response's list, and the statement of a page-written list a host is shown
   (header_pairs_state). A list a page writes is not this one: it is the pairs below, which hold an unknown
   value as itself.
   What a stated value is where it is the display shape of an unknown and not bytes. `root` is that unknown's
   delivery root (solver/concolic.h's concolic_root_c), the provenance the @H surface marks a request by, NULL
   for an unknown with none. `example` is the value on the unknown's example, normalized and valid as a header
   value, NULL where the run holds no such bytes. Both are borrowed by the appends, which copy them. */
typedef struct { const char *root; const char *example; } HeaderUnknown;
/* `shape` says `value` is an unknown's display shape, the form the @H surface reports; `root` and `example`
   are then HeaderUnknown's facts, owned. For bytes `shape` is false and both are NULL. */
typedef struct { char *name; char *value; char *root; char *example; bool shape; } HeaderEntry;
typedef struct { HeaderEntry *e; int n, cap; } HeaderList;

/* §5.1: "A Headers object also has an associated guard" — WHICH of the page's writes the object refuses, and how.
   "none" refuses nothing (a page's own `new Headers()`); "immutable" THROWS on every write (a Response the
   engine handed the page); "request"/"request-no-cors" and "response" SILENTLY drop the names the browser
   owns. The three answers are distinct in the spec and must stay distinct here. */
typedef enum {
    HEADERS_GUARD_NONE = 0,
    HEADERS_GUARD_IMMUTABLE,
    HEADERS_GUARD_REQUEST,
    HEADERS_GUARD_REQUEST_NO_CORS,
    HEADERS_GUARD_RESPONSE,
} HeadersGuard;


/* §5.1's GRAMMAR, exported because a SECOND standard performs the same three tests and throws DIFFERENT
   errors for them: XHR §3.5.2 setRequestHeader() answers a bad name or value with a "SyntaxError"
   DOMException where §5.1's own members answer with a TypeError, and it answers a forbidden request-header
   with a silent return. So the grammar is stated once and the error stays each standard's own — a second copy
   of "what a header name is" is a second thing to keep in step with RFC 7230.
     `header_name_valid` is `a header name is a NAME` (a token).
     `header_value_normalize_valid` is "normalize a header value" followed by `a header value is a VALUE`: it
   strips leading and trailing HTTP whitespace and then refuses NUL/CR/LF, returning the normalized value
   (caller frees, `*pn` is its length) or NULL for a value that is not one.
     `header_forbidden_request` is "forbidden request-header", over a LOWERCASED name. */
bool  header_name_valid(const char *name, size_t len);
char *header_value_normalize_valid(const char *value, size_t len, size_t *pn);
bool  header_forbidden_request(const char *lower_name, const char *value);
/* `a header name` over an unknown name, as an outcome fork (quickjs-step.h's step_fork_run): HEADER_NAME_OP is
   its `op` and header_name_real its `real`, the completion the test reaches on the name's example (0 a header
   name, 1 not) or JS_OUTCOME_REAL_UNSTATED where the example is no String. §5.1's validate and XHR §3.5.2's
   step 4 ask it, so one unknown answers both alike; each throws its own error on completion 1. */
#define HEADER_NAME_OP "Fetch §2.2.2 Headers, a header name (it matches the field-name token production)"
int   header_name_real(JSContext *ctx, JSValueConst name);
/* Fetch §2.2.2 Headers' "CORS-safelisted request-header" over a lowercased name and its value, for an algorithm
   outside this component that asks it of a header it builds (Beacon §3 step 6.3.2's Content-Type). */
bool  header_cors_safelisted(const char *lower_name, const char *value);
/* Fetch §2.2.2 Headers' comparison of two header names: a byte-case-insensitive match. */
bool  header_name_match(const char *a, const char *b);

void  header_list_free(HeaderList *l);
/* §2.2.2 append: the name takes the spelling of the first header of that name, and the pair is kept. Both
   strings are COPIED. */
void  header_list_append(HeaderList *l, const char *name, const char *value);
/* …the same for a value that states an unknown's display shape: `unk` states its facts, NULL for bytes. */
void  header_list_append_unknown(HeaderList *l, const char *name, const char *value, const HeaderUnknown *unk);
/* An entry's facts in the form the appends take, for a copy of it: NULL for bytes, else `tmp` filled. */
const HeaderUnknown *header_entry_unknown(const HeaderEntry *e, HeaderUnknown *tmp);
/* The value an unknown header value has on its example: §7.1.19 ToString of the example `unknown` holds, where
   that runs no page code, normalized (Fetch §2.2.2) and accepted as a ByteString and a header value. NULL where
   the run holds no such bytes. Owned by the caller (free()); asserts `unknown` is a concolic.
   Named residual. Not covered: an example that is no header value leaves the entry with no bytes, where a
   session with that input throws from the write (§5.1 validate). Next diff: the write forks its two completions
   over an unknown value, real on the example. Absence shows as a request whose header value is such an unknown
   read `unknown`, with no arm in which the write threw. */
char *header_value_example(JSContext *ctx, JSValueConst unknown);
/* What an entry's value is for a host that would send it, in core/fetch/fetch.h's address-class words:
   `concrete` for bytes, `example` for a shape with example bytes, `unknown` for a shape with none. */
const char *header_value_class_token(const HeaderEntry *e);
/* The bytes a host sends for an entry that has them: the value, or the example of a shape. For a shape with no
   example it is the shape, which is shown and never sent. BORROWED from the entry. */
const char *header_entry_wire_value(const HeaderEntry *e);
/* The header list a page writes: a JS Array of [name, value] pairs, each value the normalized value's String
   or the unknown it was written from (headers.c says why it is a JS value). A step machine that builds one
   holds it as a declared value slot. Owned. */
JSValue header_pairs_new(JSContext *ctx);
/* Fetch §2.2.2 get over the pairs as bytes for a C reader: the values of every header named `name`, joined by
   0x2C 0x20, an unknown value spelled as its display shape. malloc'd; NULL when the list has none. */
char   *header_pairs_get(JSContext *ctx, JSValueConst pairs, const char *name);
/* §2.2.2 append of bytes this engine computed (a body's extracted Content-Type), under no guard. Copied. */
void    header_pairs_append(JSContext *ctx, JSValueConst pairs, const char *name, const char *value);
/* §5.1 "append a header" for each pair of the list `from`, in order, to `pairs` under `guard`: Fetch §5.4
   Request class, new Request(input, init) step 33.4's "for each header of its header list, append header to
   this's headers", which is where a `no-cors` mode drops what it drops. 0 for written or silently refused, and -1 with a
   TypeError live, which only the "immutable" guard produces. */
int     header_pairs_append_guarded(JSContext *ctx, JSValueConst pairs, HeadersGuard guard, JSValueConst from);
/* The pairs as a host is shown them, appended to `out`: bytes as bytes, and an unknown as its display shape
   with its root and the example it has now (header_value_example). */
void    header_pairs_state(JSContext *ctx, JSValueConst pairs, HeaderList *out);
/* Fetch §2.2.2 "get a header name name from a header list list": the values of EVERY header with this
   name, joined by 0x2C 0x20 in order (malloc'd; NULL when the list has none, which is what `get` returns
   null for). The join is not a convenience — it is what makes two
   `Cross-Origin-Embedder-Policy: require-corp` headers a LIST that an ITEM parse rejects, which is the row
   HTML §7.1.4.1 prints its table for. */
char *header_list_get(const HeaderList *l, const char *name);
/* Fetch §2.2.2 "Headers"' get, decode, and split a header name from a header list: NULL when the list has no
   header with this name, otherwise the values in order, with a quoted string kept whole, count in `*n`. The
   bytes are not re-encoded (isomorphic decoding maps each byte to one code point). Owned: header_values_free. */
char **header_list_get_decode_split(const HeaderList *l, const char *name, size_t *n);
void   header_values_free(char **values, size_t n);
/* THE VALUE OF THE LAST HEADER WITH THIS NAME, UNJOINED — MIME Sniffing §5.1's "Set supplied-type to the value
   of the last `Content-Type` header associated with the resource", where THE LAST is the whole point: it is a
   DIFFERENT algorithm from Fetch's `get` above and not a shortcut through it. The join makes a string that
   is a LIST; §5.1 then sets its check-for-apache-bug flag only when the value is EXACTLY one of four
   literals, and a joined list is never any of them, so passing the join would silently answer a question
   nobody asked.
   The returned string is the LIST's own and dies with it — unlike `get`, which mallocs. NULL is `the list has
   no header with this name`, which for §5.1 is a resource whose supplied MIME type is undefined. */
const char *header_list_get_last(const HeaderList *l, const char *name);
/* Fetch §3.6 "`X-Content-Type-Options` header"'s DETERMINE NOSNIFF, over a response's header list: "If
   values[0] is an ASCII case-insensitive match for `nosniff`, then return true." It is here rather than at its
   caller because it is a question about a HEADER LIST and about nothing else, and because its answer is MIME
   Sniffing §5's no-sniff flag — the input a second standard's algorithm is stated on, which is exactly the
   kind of fact that must have one implementation. `host/zone/src/egress_policy.rs` states it a second time in
   JavaScript and that is not this duplicated: SECURITY.md puts the CORB gate in the trusted zone, which shares
   no code with this sandbox, and the two answer for different responses at different times. */
bool header_list_determine_nosniff(const HeaderList *l);

/* A RESPONSE'S HEADER LIST, FROM THE ONE FORM IT CAN CROSS AN ABI IN — `name: value`, one per LF-separated
 * line, exactly the HTTP field lines the response delivered.
 *
 * IT IS A LIST AND NOT A MAP, AND THE ABI SHAPE IS WHY THIS FUNCTION EXISTS AT ALL. A response's headers reach
 * this engine from the trusted zone, and the obvious shape — a JS object keyed by name — is a MAP: it cannot
 * express the repeat that §7.1.4.1's table turns on, and it silently answers `require-corp` for a response
 * that a browser reads as `unsafe-none`. Lines can express it, so lines are what cross. `block` may be NULL or
 * empty, which is a response that carried no headers; `l` must be an EMPTY list, because a response has one
 * header list and building it twice would make `get` join two responses' values together. */
void header_list_parse_field_lines(HeaderList *l, const char *block);

/* THE INVERSE, for a host that HOLDS a header list and has to hand it across that same ABI — the C runners
   answering §7.4 step 14's document fetch out of their own HTTP. It is stated here beside the parse rather
   than open-coded at each caller because the two are one format: a serializer that disagreed with the parse
   above by one byte would deliver headers no server sent, and the callers that would notice are the ones that
   decide a Document's policy container, its opener policy and its agent cluster key.
   Returns a malloc'd NUL-terminated block the caller frees. An EMPTY list serializes to the empty string,
   which is what the parse reads as "a response that carried no headers" — the same statement from both ends. */
char *header_list_field_lines(const HeaderList *l);

/* §5.1 "fill", AS A SUB-SEQUENCE. Converting a `HeadersInit` is [[OwnPropertyKeys]] and then a [[Get]] and a
   ToString per key — every one of them the page's code on a Proxy or an accessor, so every one of them a
   request. It lives outside the Headers constructor because `fetch(u, {headers: ...})` performs the SAME
   conversion and the spec states it once; a machine performing it embeds this cursor, declares it in its own
   `visit` (headers_fill_visit); the driver's teardown discharges that one declaration.
     Returns >0 (the caller returns it), 0 when the list is filled, or -1 with a throw live. */

typedef struct {
    uint8_t     phase;
    JSValue     name, value;    /* owned: the pair being converted */
    IterCursor  outer, inner;   /* the sequence arm: the init's pairs, and the two items of one pair */
    RecordCursor rec;           /* the record arm */
    JSValue     item[2];        /* owned: the pair's items as they arrive */
    int         nitem;
} HeadersFill;
void headers_fill_init(HeadersFill *f);
void headers_fill_visit(JSContext *ctx, HeadersFill *f, JSStepVisit *v);
int  headers_fill_run(JSContext *ctx, JSStepHdr *h, HeadersFill *f, JSValueConst init, JSValueConst out,
                      HeadersGuard guard, JSValue in, JSValue **out_cb, int *out_argc);

void    headers_init(JSContext *ctx);                       /* register the class + its machines (install time) */
/* Fetch §5.1 "Headers class"' prototype AND its interface object, for ONE realm — Web IDL §3.8 "Platform
   objects implementing interfaces" is given a realm and names no Document, and §5.1 is
   `[Exposed=(Window,Worker)]`, so the name is owed by a realm that reaches no per-document install. */
void    headers_install_proto(JSContext *ctx);
/* THE AGENT'S half of §5.1, run from core/platform.c's RELEASE COLUMN — it takes no JSContext because it
   reads none: the prototype and the interface object are the REALMS' and go with their contexts. See the
   entry's own comment for what a host-teardown line cost this component. */
void    headers_free(void);
/* A Headers over a list of bytes this engine built (a response's); the object takes a copy. */
JSValue headers_new(JSContext *ctx, const HeaderList *src, HeadersGuard guard);
/* A Headers over a copy of `pairs`, so the page's writes to the object reach nothing else. */
JSValue headers_new_pairs(JSContext *ctx, JSValueConst pairs, HeadersGuard guard);
/* The pairs behind a Headers object, which is the header list of whatever holds the object: a Request's
   headers object's list is the request's header list (Fetch §5.4). Borrowed; asserts `v` is a Headers. */
JSValueConst headers_pairs_of(JSValueConst v);
/* The GUARD of a Headers object — what a clone of the thing holding it must give its own copy. It is the
   object's state, so it cannot be recovered from the list. */
HeadersGuard headers_guard_of(JSValueConst v);

#endif
