/* A JSON WRITER FOR STRINGS THE ENGINE ITSELF OWNS — see json_buf.c.
 *
 * WHY THIS IS NOT `JS_JSONStringify`. quickjs.h deletes that entry point on purpose: serializing a JS VALUE
 * runs the page's code (`toJSON`, the replacer, every member read, a Proxy's ownKeys trap), so it is a step
 * machine reached through the flow machinery and a C entry beside it would be a second implementation of the
 * same algorithm. This is the other thing: a writer over C strings the engine BUILT, where there is no value to
 * read and nothing of the page's to run. The @H endpoint surface and the @S sink report are both written with
 * it, and so is the request record XHR hands the trusted zone.
 *
 * WHY IT LIVES HERE. `engine/build.mjs` compiles what it WALKS — `host/solver` and `host/browser` — so a
 * shared file at `host/` itself would be a translation unit no gate compiles, which this file's own standard
 * calls unverified rather than unused. Both halves reach it: the include path carries `host/browser`, which is
 * how solver/engine.h already reaches core/fetch/fetch.h.
 *
 * WHY IT IS ONE FILE. It was written TWICE — `solver/endpoint.c` and `solver/solve.c` each carried a private
 * `Buf`/`buf_puts`/`buf_json_str` — and the two had already drifted in their OOM message while agreeing on
 * everything that matters. A third copy is what this deletes rather than adds. */
#ifndef ENGINE_HOST_BROWSER_CORE_JSON_BUF_H
#define ENGINE_HOST_BROWSER_CORE_JSON_BUF_H
#include <stddef.h>
#include <stdio.h>

#include "check.h"   /* APICLIENT_PRINTF */

/* The page a buffer is made of: the largest block a buffer asks the allocator for. It is solver/paged.h's
   BUCKET_PAGE_BYTES (asserted in solver/c_alloc.c), so a composition sized by the frontier asks only for pages: a
   JSON_BUF_AT_REST buffer's are the allocator's rest pages (solver/c_alloc.h), which the last composition freed. */
#define JSON_BUF_PAGE ((size_t)4096)

/* One page of a buffer's bytes. A chunk never ends inside a UTF-8 sequence and keeps one byte past its `n` for a
   NUL, so each chunk is a C string a host can decode on its own and the concatenation is the document. */
typedef struct JsonChunk {
    struct JsonChunk *next;
    size_t n;
    char b[];
} JsonChunk;

/* A byte buffer held as a list of page-sized chunks. Zero-initialise one (`JsonBuf b = { 0 };`) and release it
   with json_buf_free, or flatten its bytes with json_buf_take. Its chunks come from lexbor's allocator, which is the
   C allocator plus the RAM floor's refusal edge (solver/reclaim.h). */
typedef struct {
    JsonChunk *head, *tail;
    size_t n;      /* bytes across every chunk */
    int at_rest;   /* a refusal makes the composition absent instead of fatal (JSON_BUF_AT_REST) */
    int lost;      /* the allocator refused this buffer; every write is a no-op and json_buf_take answers NULL */
} JsonBuf;

/* A buffer composed between steps, where the safepoint is closed and a refusal cannot sell a flow: a refusal
   releases it and json_buf_take answers NULL, which the composer passes on as an absent composition and the
   caller answers by selling at rest and composing again (engine_census_emit, result.c's result_json_at_rest). */
#define JSON_BUF_AT_REST { .at_rest = 1 }

/* A FIELD NAME, written as `"name":`.
 *
 * THE ARGUMENT IS A STRING LITERAL AND THE COMPILER IS WHAT SAYS SO. The macro concatenates it with the quotes
 * and the colon, and adjacent string-literal concatenation (C17 §6.4.5p5) is the only construct that
 * participates: a `const char *` in that position is a SYNTAX ERROR, not a runtime complaint. So a computed
 * field name is not something this seam can express, and every field name the engine emits is a fact readable
 * off the source — which is what makes the producer's half of the contract auditable at all.
 *
 * WHY THAT IS A SPLIT AND NOT A CONVENIENCE, and the defect shape worth keeping. ONE entry used to write both
 * halves of a JSON object — the NAME and the raw bytes around it — so at a call site the two were the same
 * construct with the same spelling, and which one a call was could be decided only by reading what its argument
 * happened to hold. That is undecidable the moment the argument is not a literal, and a reader that cannot
 * decide it must refuse EVERY non-literal: one shared entry turned every ordinary computed VALUE into an
 * unreadable construct, and the producer's field names became something an auditor had to rule out rather than
 * something it could enumerate. Splitting moves the question from "what is in this string" to "which function
 * was called", which the compiler answers and a scan can read. */
#define json_buf_key(b, name) json_buf_key_((b), "\"" name "\":")
void  json_buf_key_(JsonBuf *b, const char *quoted_name_colon);   /* json_buf_key's implementation */

/* RAW BYTES, appended verbatim. Three things arrive here and none of them is a field name: JSON structure
   (`{`, `,`, `[`), a JSON value a caller already formatted (a number out of snprintf, `null`), and — where the
   buffer is doing the growing-byte-buffer job it is, with no JSON anywhere near it — ordinary text. A field
   name reaches the buffer through json_buf_key alone, and engine/fieldgate.mjs reports a `"name":` inside a
   json_buf_raw LITERAL as a defect: the compiler forbids the computed key, the gate forbids the literal one. */
void  json_buf_raw(JsonBuf *b, const char *s);
/* json_buf_raw over the first `n` bytes of `s`, for a slice of a larger string, so the slice is not copied. */
void  json_buf_raw_n(JsonBuf *b, const char *s, size_t n);
/* One JSON STRING VALUE, quotes included: `"` and `\` escaped, the three named control characters written as
   their escapes and every other C0 byte as `\u00xx`. Bytes above 0x7F are passed through, which is correct
   because everything written here is already UTF-8 and JSON is a UTF-8 format.
   IT IS ALSO THE ONE ENTRY THAT MAY WRITE A COMPUTED KEY, and exactly once: a record whose keys are DATA — the
   endpoint surface's headers, keyed by header name — is not a contract a reader could audit and never was.
   Writing it through the value entry is what keeps it visibly a different construct from a field name. */
void  json_buf_str(JsonBuf *b, const char *s);
/* json_buf_str over the first `n` bytes of `s`, which may hold no NUL among them. */
void  json_buf_str_n(JsonBuf *b, const char *s, size_t n);
/* json_buf_str_n's escaped bytes without the two quotes, for a string whose first bytes the caller writes. */
void  json_buf_str_body(JsonBuf *b, const char *s, size_t n);
/* Bytes formatted as printf would, written into the buffer's chunks: no block is asked beyond a chunk, whatever the
   format's length. A conversion the formatter does not perform (`%n`, a width on `%s`) is a DFAIL. */
void  json_buf_printf(JsonBuf *b, const char *fmt, ...) APICLIENT_PRINTF(2, 3);
/* json_buf_printf where each `%s` whose argument is JSON_BUF_PIECE copies the next of the `n` buffers in `pieces`
   instead, so a document whose members are themselves compositions is written without flattening one. Every piece
   is consumed (asserted); a lost piece loses `b`. */
extern const char JSON_BUF_PIECE[];
void  json_buf_printf_pieces(JsonBuf *b, const JsonBuf *const *pieces, size_t n, const char *fmt, ...)
    APICLIENT_PRINTF(4, 5);
/* Moves every byte of `src` to the end of `dst` without copying; `src` is empty afterwards. A lost `src` loses
   `dst`. */
void  json_buf_splice(JsonBuf *dst, JsonBuf *src);
/* Copies the bytes of `src` from offset `from` to the end of `dst`, a chunk at a time. */
void  json_buf_append(JsonBuf *dst, const JsonBuf *src, size_t from);
/* The byte at offset `i` (i < n), and the last byte of a non-empty buffer. */
char  json_buf_at(const JsonBuf *b, size_t i);
char  json_buf_last(const JsonBuf *b);
/* Writes the bytes from offset `from` to `f`, chunk by chunk. */
void  json_buf_write(const JsonBuf *b, size_t from, FILE *f);
/* The bytes, NUL-terminated, in one block transferred to the caller (who frees them); the buffer is empty
   afterwards. NULL only for a JSON_BUF_AT_REST buffer the allocator refused. One block of the whole length, so a
   composition sized by the frontier hands its buffer on instead (json_buf_splice, json_buf_write). */
char *json_buf_take(JsonBuf *b);
void  json_buf_free(JsonBuf *b);
/* Makes a JSON_BUF_AT_REST buffer absent, as a refusal would: its bytes are released and it is lost. For a
   composer whose own allocation outside the buffer was refused. */
void  json_buf_lose(JsonBuf *b);
/* An output block of `n` bytes for a composer that writes its bytes itself; the caller owns and frees it. NULL on
   allocation failure, which the caller answers. */
char *json_buf_block(size_t n);

#endif
