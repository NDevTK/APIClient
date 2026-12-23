/* THE URL RECORD AND THE BASIC URL PARSER — WHATWG URL §4. See url.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_URL_URL_H
#define ENGINE_HOST_BROWSER_CORE_URL_URL_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"

/* §4.2's HOST: not a string. A host is a domain, an IPv4 address, an IPv6 address, an opaque host or the empty
   host, and the difference is observable — `http://0x7f.1/` serializes as `http://127.0.0.1/` because the
   parser produced a NUMBER, and `http://[::1]/` re-serializes with the brackets and the compression the IPv6
   serializer applies. A char* host would have to re-derive that at every read. */
typedef enum {
    URL_HOST_NULL = 0,   /* the host is not present at all (an opaque-path URL, or a bare `file:`) */
    URL_HOST_DOMAIN,     /* an ASCII domain, already lowercased by domain-to-ASCII */
    URL_HOST_IPV4,
    URL_HOST_IPV6,
    URL_HOST_OPAQUE,     /* a non-special scheme's host: kept as written, percent-encoded, never resolved */
    URL_HOST_EMPTY,      /* the empty host, which `file:///x` has and which is NOT the same as null */
} UrlHostKind;

typedef struct {
    UrlHostKind kind;
    char       *domain;      /* URL_HOST_DOMAIN / URL_HOST_OPAQUE (owned) */
    uint32_t    ipv4;
    uint16_t    ipv6[8];
} UrlHost;

/* §4.1's URL record. `port` is -1 for the spec's null port; `query` and `fragment` are NULL for the spec's
   null, which is not the empty string — `http://x/` and `http://x/?` differ in exactly that. */
typedef struct {
    char    *scheme;         /* lowercased, without the ":" */
    char    *username;
    char    *password;
    UrlHost  host;
    int      port;
    char   **path;           /* the path's segments; `npath` of them */
    int      npath, cpath;
    char    *opaque_path;    /* §4.1: a URL has EITHER a list of segments OR one opaque string, never both */
    char    *query;
    char    *fragment;
} UrlRecord;

void url_record_init(UrlRecord *u);
void url_record_free(UrlRecord *u);
/* HTML §2.4.1's "a URL MATCHES about:blank" / "matches about:srcdoc" — `what` is "blank" or "srcdoc", and
   `query_must_be_null` is the one place the two relations differ (srcdoc's query must be null, blank's need
   not be). Two askers: HTML §7.3.2.1 "Creating browsing contexts"' determine the origin and §2.4.3's
   fallback base URL. */
bool url_matches_about(const UrlRecord *u, const char *what, bool query_must_be_null);
/* A HOST on its own — released, parsed and compared without a URL record around it, because a host is parsed
   and compared in places that have none. HTML §7.1.1's origin holds two (its host and its domain), and
   §7.1.1.2's `document.domain` setter parses one out of a bare string with no scheme and no base in sight. */
void url_host_free(UrlHost *h);
/* §3.5 Host parsing's HOST PARSER, which is what every standard means by "parsing" a bare host string;
   `is_opaque` is its own `isNotSpecial` parameter and decides between the domain parser and the opaque-host
   parser. Returns false for the spec's FAILURE. `*out` is zeroed either way and is the caller's to url_host_free. */
bool url_parse_host(UrlHost *out, const char *s, size_t len, bool is_opaque);
/* §4.2's HOST EQUALITY, by value over the parsed host — what §7.1.1 step 2, §7.1.1's same origin-domain,
   §7.2.5's can-have-its-URL-rewritten and §7.1.1.2's step 4 each mean by two hosts being "identical". */
bool url_host_equal(const UrlHost *a, const UrlHost *b);
/* A deep copy — the parser needs one because `new URL(input, base)` must not write through to `base`. */
bool url_record_copy(UrlRecord *dst, const UrlRecord *src);

/* §4.4 "basic URL parser". `base` may be NULL. Returns false for the spec's FAILURE, which is what makes the
   URL constructor throw. `out` is left initialised-and-empty on failure, so the caller frees it either way. */
bool url_parse(UrlRecord *out, const char *input, size_t len, const UrlRecord *base);
/* url_parse with §4.4's `encoding` argument, one of encoding.h's: a special URL's query, but for ws and wss, is
   percent-encoded in its output encoding, where every other parse here is UTF-8's. For HTML §2.4.2's encoding-parse
   (core/html/parse_url.h). */
bool url_parse_in_encoding(UrlRecord *out, const char *input, size_t len, const UrlRecord *base, int encoding);
/* url_parse, answering in `*from_base` which components of the record are `base`'s own, whole: URL_FROM_BASE_* bits.
   §4.4's no scheme, relative and file states copy the path where the input names none, and the query (null included)
   where it names neither. */
enum { URL_FROM_BASE_PATH = 1u, URL_FROM_BASE_QUERY = 2u };
bool url_parse_from_base(UrlRecord *out, const char *input, size_t len, const UrlRecord *base, int encoding,
                         unsigned *from_base);

/* The §4.4 state the basic URL parser is in when its pointer reaches the end of `prefix` (resolved against `base`,
   with no trailing strip, since a prefix is not the input's end): the parse context of whatever bytes follow.
   FAILED is a prefix that fails before its end, which fails whatever follows it. The host and port states are none
   of them: §4.4's authority state enters them only once the authority has ended, and until then a later `@` makes
   every byte of it credentials. */
typedef enum {
    URL_PREFIX_FAILED, URL_PREFIX_SCHEME_START, URL_PREFIX_SCHEME, URL_PREFIX_NO_SCHEME,
    URL_PREFIX_SPECIAL_RELATIVE_OR_AUTHORITY, URL_PREFIX_PATH_OR_AUTHORITY, URL_PREFIX_RELATIVE,
    URL_PREFIX_RELATIVE_SLASH, URL_PREFIX_SPECIAL_AUTHORITY_SLASHES, URL_PREFIX_SPECIAL_AUTHORITY_IGNORE_SLASHES,
    URL_PREFIX_AUTHORITY, URL_PREFIX_FILE, URL_PREFIX_FILE_SLASH,
    URL_PREFIX_FILE_HOST, URL_PREFIX_PATH_START, URL_PREFIX_PATH, URL_PREFIX_OPAQUE_PATH, URL_PREFIX_QUERY,
    URL_PREFIX_FRAGMENT,
} UrlPrefixState;
UrlPrefixState url_prefix_state(const char *prefix, size_t len, const UrlRecord *base);
/* url_prefix_state with the record the prefix's bytes built left in `out` (initialised here; the caller frees), whose
   scheme a state past the scheme state is under. */
UrlPrefixState url_prefix_record(const char *prefix, size_t len, const UrlRecord *base, UrlRecord *out);
/* Has a prefix ending in `s` decided the scheme and host? Past the authority (path start, path, opaque path,
   query, fragment) no later byte returns the machine to the scheme or host states; a failed prefix
   decides that no request is made. */
bool url_prefix_decides_host(UrlPrefixState s);

/* §4.4 with a STATE OVERRIDE — the entry every setter algorithm in every standard is one call to, named by the
   STATE its own section names rather than by a number.
   THE SEVEN ARE THE ONES OTHER STANDARDS INVOKE, and there is no eighth: §6.1's URL setters and HTML §7.2.4's
   Location setters between them reach scheme start, host, hostname, port, path start, query and fragment, each
   written out in the calling step ("Basic URL parse the given value, with copyURL as url and host state as
   state override"). Every other state §4.4 defines is an internal transition of the machine and no section
   sends a caller to one, so the enum is a CLOSED list rather than a subset someone stopped extending — the day
   a standard names an eighth, it arrives here and in the switch that maps it, together.
   THIS USED TO PUBLISH `url_parse_into` WITH A RAW `int state_override`, described in this very comment as
   the parser's own state numbering, private to url.c, which is where the setters live. Both halves were
   wrong at once: a header cannot hand out a numbering and call it private, and the setters are NOT all in url.c —
   §4.4's scheme state says so itself, "This indication of failure is used exclusively by the Location object's
   protocol setter", and that setter is core/frame/location.c's. The function had no caller outside url.c at
   all, so what the header published was an invitation to depend on a numbering nobody had agreed to.
   `base` is gone with it rather than passed as NULL: every one of the seven states is reached with the record
   ALREADY built, so a base is what a state BEFORE them would have consumed and there is no override for which
   one is meaningful.
   ON FAILURE THE RECORD IS LEFT UNTOUCHED, which is what a setter's "return" means — a setter that refuses its
   input must not also destroy the URL. FAILURE IS ONLY EVER OBSERVABLE IN THE SCHEME STATES: §4.4 returns
   failure under an override in exactly two arms, both in scheme start/scheme state, and the standard names the
   one caller that reads it. */
typedef enum {
    URL_OVERRIDE_SCHEME_START,   /* §4.4 scheme start state — the only override whose failure is observable */
    URL_OVERRIDE_HOST,           /* §4.4 host state */
    URL_OVERRIDE_HOSTNAME,       /* §4.4 hostname state — host state refusing the `:` that would start a port */
    URL_OVERRIDE_PORT,           /* §4.4 port state */
    URL_OVERRIDE_PATH_START,     /* §4.4 path start state */
    URL_OVERRIDE_QUERY,          /* §4.4 query state */
    URL_OVERRIDE_FRAGMENT,       /* §4.4 fragment state */
} UrlStateOverride;
bool url_parse_override(UrlRecord *url, const char *input, size_t len, UrlStateOverride state);

/* §4.2 "URL miscellaneous": "A URL cannot have a username/password/port if its host is null or the empty
   string, or its scheme is "file"." The preamble of §6.1's and HTML §7.2.4's port setters both, verbatim.
   THIS DECLARATION SAID "the empty host" WHERE THE STANDARD SAYS "the empty string", and its definition in
   url.c had already been repaired — one sentence quoted at two sites, one of them corrected, which is the
   state a per-site check cannot report and a diff of the siblings finds for nothing. The word matters for the
   reason recorded there: the EMPTY HOST is §4.1's own named host value, so the mis-transcription read as a
   claim about a host variant rather than about a host that serializes to nothing. */
bool url_cannot_have_username_password_port(const UrlRecord *u);

/* §4.5 "URL serializer" — the whole record, or every part of it. Each returns a malloc'd string. */
/* §4.4's ELEVEN MEMBERS, by index. Public because §4.6.3's HTMLHyperlinkElementUtils is the same eleven
   algorithms over a URL that lives in an element's href attribute rather than in a URL object. */
enum { URL_HREF = 0, URL_ORIGIN, URL_PROTOCOL, URL_USERNAME, URL_PASSWORD, URL_HOST, URL_HOSTNAME,
       URL_PORT, URL_PATHNAME, URL_SEARCH, URL_HASH };
/* Read one member. Returns an OWNED string. */
char *url_member_get(const UrlRecord *u, int member);
/* Write one member, per §4.4's setter algorithms. 0, or -1 when `href` was not a URL — every other member is a
   NO-OP on input it cannot use, which is the spec's answer rather than a throw. */
int url_member_set(UrlRecord *u, int member, const char *v, size_t vlen);

char *url_serialize(const UrlRecord *u, bool exclude_fragment);
char *url_serialize_host(const UrlHost *h);
/* `host` (the host with its port when there is one) and `port` (empty when null) as both URL and Location read
   them — one serialization, because the two interfaces state the same one. */
char *url_serialize_host_port(const UrlRecord *u);
char *url_serialize_port(const UrlRecord *u);
/* §4.7's `origin`, SERIALIZED: the tuple origin for a scheme that has one, and the string "null" for every
   other. THE BYTES, never a principal — an origin is a record with an identity (core/url/origin.h) and every
   same-origin decision is made on that record; this is what `URL.origin` and `location.origin` return. */
char *url_serialize_origin(const UrlRecord *u);
/* The path, as `pathname` reports it: the opaque path, or "/" joined segments. */
char *url_serialize_path(const UrlRecord *u);

/* §4.2's special schemes and their default ports — the whole of what "special" means. -1 when the scheme has
   no default port (which is `file`, the one special scheme with none). */
bool url_scheme_is_special(const char *scheme);
int  url_default_port(const char *scheme);

/* FETCH §2.1 "URL", verbatim: "A local scheme is `about`, `blob`, or `data`. A URL is local if its scheme is a
   local scheme." It sits beside §4.2's `special` because it is the same KIND of question — a membership test
   the parser's lowercased scheme is the only legitimate input to — and it is exported because its callers are
   not fetches at all: HTML §7.1.7's determine-navigation-params-policy-container is written over "responseURL
   is local", and that predicate is what decides whether a Document is judged under its own response's policy
   or under the CLONE of its creator's. Asking it of the raw address instead (a `strncmp(url, "about:", 6)`)
   answers `about` and misses `data:` and `blob:` — which are exactly the two schemes whose Document has an
   OPAQUE origin, and therefore exactly the case CSP §2.2's self-origin note is written about. */
bool url_scheme_is_local(const char *scheme);

/* FETCH §2.1 "URL", the next sentence: "An HTTP(S) scheme is `http` or `https`." Beside `local` because it is
   the same section and the same kind of membership test. HTML §7.2.4's protocol setter is what asks: the step
   that TERMINATES a protocol set whose result is not http(s) is why `location.protocol = "data"` changes
   nothing rather than throwing. */
bool url_scheme_is_http_s(const char *scheme);

/* §5.2 application/x-www-form-urlencoded serializing's URLENCODED SERIALIZER encode set, exported because
   URLSearchParams is the other user of it. */
char *url_percent_encode(const char *s, size_t len, int set);
/* §1.3 "percent-decode". IT ANSWERS A BYTE SEQUENCE, NOT A STRING — "let output be an empty byte sequence …
   append byte to output" — and `%XX` reaches all 256, so the result is arbitrary bytes whatever the input was.
   `*out_n` is that sequence's LENGTH, which is not strlen when the input decodes a %00.
   WHETHER A DECODE FOLLOWS IS THE CALLING STANDARD'S STEP, and both answers are live in this tree: URL §3.5's
   host parser and §5.1's urlencoded parser want a STRING and run Encoding §6's UTF-8 decode without BOM on
   this (the standard's own note here: "using anything but UTF-8 decode without BOM when input contains bytes
   that are not ASCII bytes might be insecure"), HTML §7.4.2.3.2's javascript: URL wants one and runs §6's
   UTF-8 decode, while CSP §6.7.2.12's path comparison and a data URL's body are byte sequences to their own
   standards and are DONE here. Skipping an owed decode does not fail loudly: it hands the next component bytes
   it will read as text — an overlong `%C1%A1` spelled the host `a.com` until §3.5 ran its decode. */
char *url_percent_decode(const char *s, size_t len, size_t *out_n);

/* §6.2 URLSearchParams class's update steps' last step, "Set query's URL object's URL's query to
   serializedQuery": `query` (owned, NULL for null) becomes the query of a copy of `url`'s record, which this
   flow's delta then holds. `url` must be a URL wrapper whose record is known. */
void url_query_assign(JSContext *ctx, JSValueConst url, char *query);
/* The same step where the serialized query `query` (borrowed) is unknown or `url`'s record is: `url`'s record
   becomes the unknown record derived from its record and `query`. */
void url_query_assign_unknown(JSContext *ctx, JSValueConst url, JSValueConst query);
/* Whether the URL wrapper `url`'s record is unknown. */
bool url_record_is_unknown(JSValueConst url);
/* §6.1 URL class's getter steps for URL_* `member` over the unknown URL record `unknown` (borrowed), as
   url_construct_unknown composes one: the derivation named by the getter, its example the getter run on the
   record's example. `href` is a serialization that url_construct_unknown parses back to `unknown`. Owned. */
JSValue url_member_unknown(JSContext *ctx, JSValueConst unknown, int member);
/* §4.5 URL serializing's URL serializer over the unknown URL record `unknown` (borrowed), as url_construct_unknown
   composes one: the `href` member where `exclude_fragment` is false, else the derivation of the serialization
   without the fragment, whose example is the serializer run on the record's example. Fetch §5.5 Response class's
   `url` getter asks the second. Owned. */
JSValue url_serialize_unknown(JSContext *ctx, JSValueConst unknown, bool exclude_fragment);
/* §6.1 URL class's setter steps for URL_* `member` over `url`, an unknown URL record as url_construct_unknown composes
   one or a known URL's serialization, and the assigned value `value`, either of them unknown, both borrowed: the
   derived record's href, so the members the page's bytes decide stay decided. Owned. */
JSValue url_href_set_unknown(JSContext *ctx, JSValueConst url, int member, JSValueConst value);
/* The href of the record §4.4 URL parsing makes of the unknown `input` (borrowed) with `base` (NULL for none) and
   `encoding` (one of encoding.h's), which HTML §2.4.2's encoding-parse is (core/html/parse_url.h). With UTF-8 it is
   the value `new URL(input, base).href` is. `example` is the parse of the input's example, borrowed, or NULL. Owned. */
JSValue url_parse_unknown(JSContext *ctx, JSValueConst input, const char *base, int encoding, const UrlRecord *example);
/* How the unknown address `v` (borrowed) reads where it is the href of a record url.c keeps: the bytes answered
   (malloc'd), then the spelling of `*of` (borrowed from `v`) past its first `*skip` bytes. They are the serialization
   of what the input's page bytes decide, or none ahead of an input that leaves its host open and was parsed against
   no base or `document_base`, which reads as the page wrote it. NULL for any other value.
   Named residual. Not covered: a record whose last setter wrote another component than the query. Next diff builds:
   the setter's value between the serializations of what precedes and what follows its component. Absence shows as: a
   request to `u.pathname = '/v1/' + x` recorded by its derivation. */
char *url_address_spelling(JSContext *ctx, JSValueConst v, const char *document_base, JSValueConst *of, size_t *skip);
/* HTML §7.2.4 "The Location interface"'s component setter `op` ("Location.hash=" and its six siblings) over
   unknown input: the destination record derived from this Document's address value `address` (a string, or the
   href of an unknown record url.c keeps) and the assigned value `value`, both borrowed, so the members the
   address's page bytes decide stay decided. `example` is copyURL as the setter's steps computed it on the
   operands' examples, borrowed, or NULL where `value` carries none. Answers the destination's href (owned), or
   JS_UNINITIALIZED where neither operand is unknown. */
JSValue url_location_set_unknown(JSContext *ctx, const char *op, JSValueConst address, JSValueConst value,
                                 const UrlRecord *example);
/* Whether the unknown address `address` (borrowed; the href of a record url.c keeps) is unknown in its fragment
   alone: its page bytes decide every other member. Answers URL §4.5's serialization of the record those bytes
   build with its fragment empty where the steps that wrote it make it non-null (HTML §7.2.4's hash setter), and
   null otherwise (malloc'd, the caller frees), or NULL. */
char *url_unknown_in_fragment_alone(JSContext *ctx, JSValueConst address);
/* Whether the attacker's bytes in the unknown address `address` can pick the host of its parse against `base`
   (NULL for none): the page's own bytes ahead of its first unknown byte leave §4.4 URL parsing short of
   deciding it (url_prefix_decides_host). The href of an unknown URL record is asked of that record's own
   parse, whose input and base the page gave. */
int url_unknown_host_open(JSContext *ctx, JSValueConst address, const char *base);
/* §6.1 URL class's `new URL(url, base)` over operands at least one of which is unknown: the unknown derived
   from both (`URL`, the constructor's own derivation), whose example is the real parse over the operands'
   examples. `argc` counts the operands the call has (1 or 2); both are borrowed. Fetch's §5.4 step 2 parse of
   an unknown address composes the same identity, so a page's `new URL(x, base)` and the request's current URL
   are one value. Owned. */
JSValue url_construct_unknown(JSContext *ctx, int argc, JSValueConst *argv);
/* §6.1 URL class's `URL.canParse(url, base)` over operands at least one of which is unknown: the boolean
   derived from both (`URL.canParse`), whose example is the real parse's verdict over the operands' examples
   and absent where one has none. An algorithm that branches on whether its URL parse is failure asks this
   value, so its fork and a page's own `if (URL.canParse(x, base))` are one predicate. Borrowed operands;
   owned result. */
JSValue url_can_parse_unknown(JSContext *ctx, int argc, JSValueConst *argv);
/* URL_SET_SPECIAL_PATH is a special URL's path as a reader finds it: §4.4's path state takes a `\\` for a `/`, so none
   is left in it, and a delivery writes one as `%5C`. */
enum { URL_SET_C0 = 0, URL_SET_FRAGMENT, URL_SET_QUERY, URL_SET_SPECIAL_QUERY, URL_SET_PATH, URL_SET_SPECIAL_PATH,
       URL_SET_USERINFO, URL_SET_COMPONENT, URL_SET_URLENCODED };
/* The code units a component UTF-8 percent-encoded under `set` (§1.3) can hold, as sorted inclusive pairs:
   every ASCII unit the set leaves, `%` included. 128 units hold at most 64 runs. Answers how many it wrote. */
#define URL_COMPONENT_UNIT_PAIRS 64
int url_component_units(int set, uint32_t pairs[2 * URL_COMPONENT_UNIT_PAIRS]);
/* Whether §4.4's path state keeps `path` (what follows a serialized path's first `/`) as it is written: no segment of
   it is a single-dot or a double-dot URL path segment, which the state removes. */
bool url_path_kept(const char *path);

/* The `application/x-www-form-urlencoded` LIST — the URL Standard's (§5 application/x-www-form-urlencoded),
   not URLSearchParams'. That interface is one view over it and `.formData()` is the other, so it lives with
   the spec that defines it.
   A pair carries its LENGTHS because a name or a value may contain U+0000: `?a=b%00c` is one pair whose value
   is three characters, and a strlen would make it one.
   Each half carries whether it is a hole: §6.2's members take USVStrings and this list holds their bytes, so
   a half that is unknown input is held as its display shape, a name for a value the run did not compute.
   A hole's bytes are never data: no comparison reads them and §5.2's serializer refuses a list holding one,
   because its output is a request's address or body. */
typedef struct { char *name, *value; size_t nlen, vlen; unsigned nhole : 1, vhole : 1; } UrlEncodedPair;
typedef struct { UrlEncodedPair *e; int n, cap; } UrlEncodedList;

void  url_encoded_list_free(UrlEncodedList *l);
/* `nhole`/`vhole` say that half's bytes are a display SHAPE and not data — see UrlEncodedPair. Bytes that came
   off the wire are always data, so §5.1's parser passes 0 for both and only §6.2's members ever pass 1. */
void  url_encoded_list_append(UrlEncodedList *l, const char *name, size_t nn, int nhole,
                              const char *value, size_t vn, int vhole);
/* §5.1 application/x-www-form-urlencoded parsing: split on `&`, split each sequence at its FIRST `=`, turn `+`
   into a space in BOTH halves and only then percent-decode — the other order would decode a `%2B` into a `+`
   and then into a space. */
void  url_encoded_parse(UrlEncodedList *out, const char *s, size_t len);
/* Whether any half of `l` is a hole. */
bool  url_encoded_list_has_hole(const UrlEncodedList *l);
/* §5.2 application/x-www-form-urlencoded serializing given `encoding` (an Encoding §4.2 id; UTF-8 is the
   default the section names): `name=value` joined by `&`, each half through percent-encode after encoding with
   the urlencoded set. `l` holds no hole (a CHECK). Owned. */
char *url_encoded_serialize(const UrlEncodedList *l, int encoding, size_t *out_n);
char *url_encoded_strdup(const char *s, size_t n);

/* URL §6.1 "URL class" — the `URL` interface. This line cited §5, which is "application/x-www-form-urlencoded"
   and defines a serializer over a byte sequence rather than any interface; §6 "API" is where this standard puts
   its two classes. */
void url_init(JSContext *ctx);
/* §6.1's prototype, its Web IDL §3.7.1 interface object, and the §3.8 property references for `URL` and
   `webkitURL` — for ONE realm, declared into core/realm.h's list. ONE entry because §3.8 `define the global
   property references` is given "target" and "a realm realm" and its step 1 population is "every interface
   that is exposed in realm": no Document appears in it. §6.1 declares `[Exposed=*]`, so EVERY realm owes the
   name — and while the interface object was installed from core/platform.c's per-document column, a worker
   realm, which reaches no platform_document_install, received none of it. (This declaration cited §4.4, which
   under this project's standard is URL §4.4 URL parsing — an algorithm over a string with nothing to say
   about an interface's prototype; the concept is Web IDL's and is named above.) */
void url_install_realm(JSContext *ctx);
/* THE AGENT'S — core/platform.h's release column, which is why it takes NOTHING where it used to take a
   JSContext: the first statement of the body was `(void)ctx;`. What it gives back is §6.1's class id, the
   recorded runtime and the pool indices its members were declared into — no value and no atom, so there is
   not even a JS_FreeValueRT to want the runtime for. */
void url_free(void);

#endif
