/* THE Blob AND File INTERFACES — W3C File API §3 and §4. See blob.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_FILE_BLOB_H
#define ENGINE_HOST_BROWSER_CORE_FILE_BLOB_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"

void blob_init(JSContext *ctx);
/* File API §3 "The Blob Interface and Binary Data"' and §4 "The File Interface"' prototypes AND their two
   interface objects, for ONE realm — Web IDL §3.8 "Platform objects implementing interfaces" is given a realm
   and names no Document, and both sections are `[Exposed=(Window,Worker)]`, so both names are owed by a realm
   that reaches no per-document install. */
void blob_install_protos(JSContext *ctx);
/* THE AGENT'S — core/platform.h's release column, which is why it takes a JSRuntime rather than the
   JSContext it used to: §8's store and the two keys it is read by are runtime-lifetime values, and
   JS_FreeValueRT/JS_FreeAtomRT are what release those. It reaches file_list_free, so §5 is released with §3
   and §4 and the three are one row. */
void blob_free(JSRuntime *rt);

/* BUILD ONE from bytes the host already holds — Fetch's `blob()` reader, and every other spec that answers with
   a Blob it did not receive. `type` is the MIME type as the caller's own rules produced it, "" for none; it is
   stored as given, because the §3.1 lowercasing is the CONSTRUCTOR's step and not the interface's. */
JSValue blob_new(JSContext *ctx, const char *bytes, size_t len, const char *type);
/* The same with the type's LENGTH, for a caller holding it as a JS string: §3.1's check covers NUL, which a C
   string has already truncated at. */
JSValue blob_new_len(JSContext *ctx, const char *bytes, size_t len, const char *type, size_t type_len);
/* Build one whose byte sequence is unknown external input: the UTF-8 encoding of `unknown` (borrowed, a
   concolic), the value text() over the same bytes answers. Fetch §5.3 Body mixin's blob() over a body of
   unknown bytes. The Blob holds no bytes; its readers answer from the unknown (core/byte_reader.h). */
JSValue blob_new_unknown(JSContext *ctx, JSValueConst unknown, const char *type);
/* That unknown (borrowed), for a Blob built over one or from parts holding one (§3.1's constructor), or
   JS_UNDEFINED where the Blob's bytes are known. */
JSValueConst blob_unknown_of(JSValueConst v);
/* The bytes of a Blob over the examples of its unknown parts, an unknown with no example contributing none: for a
   reader that answers from blob_unknown_of and needs a length or a type besides. */
const char *blob_example_bytes(JSValueConst v, size_t *plen, const char **ptype);
/* A File of Blob `v`'s byte sequence, type and last modified time, named `name` (HTML §4.10.22.4 "Constructing
   the entry list", create an entry step 2). */
JSValue file_new_from_blob(JSContext *ctx, JSValueConst v, const char *name, size_t name_len);

/* §4.1's File: a Blob wearing File.prototype and carrying a name. Fetch's multipart parser builds one for a
   part that names a filename, which is what a form's file control submits. */
JSValue file_new(JSContext *ctx, const char *bytes, size_t len, const char *type, size_t type_len,
                 const char *name, size_t name_len, int64_t last_modified);

/* THE BLOB A VALUE IS, or NULL. The brand test Web IDL's unions perform — BlobPart's `Blob` arm, BodyInit's,
   and FormData's `append` overload all ask exactly this. `*plen` and `*ptype` may be NULL. Asking a Blob whose
   byte sequence is unknown (blob_unknown_of) for its length crashes naming the caller, which owes that Blob an
   answer of its own; a release answers its example bytes. */
const char *blob_bytes_of_at(JSValueConst v, size_t *plen, const char **ptype, const char *file, int line);
#define blob_bytes_of(v, plen, ptype) blob_bytes_of_at((v), (plen), (ptype), __FILE__, __LINE__)
bool        blob_is(JSValueConst v);
/* THE FILE NAME one carries, or NULL when it is a plain Blob — which is the whole of what distinguishes the
   two, so this is also the "is it a File" test. */
const char *blob_file_name_of(JSValueConst v);
int64_t     blob_last_modified_of(JSValueConst v);
/* The class a `Blob blob` IDL position brands against (idl_iface_brand). §4's File wears this SAME id — a File
   IS a Blob, so every position that accepts one accepts the other, which is what the inheritance means — so
   there is one id here and not two. File API §6.2's four read methods are declared over it. */
JSClassID   blob_class_id(void);

/* RECORD WHERE THIS BLOB'S BYTE SEQUENCE CAME FROM — the source identity of external input this engine did not
   compute, which for a File read off the virtual filesystem is the file itself. `shape` is the @H/@S display
   form and `src` is what a flow's path constraint and an @S candidate delivery are keyed by, exactly as
   core/frame/location.c declares them for the two URL sources.
   IT CHANGES NO BYTE. §3.3's `text()` mints the concolic AT THE READ (per read, so a candidate substitution can
   reach it), and every other reader answers with the real bytes. Called once, at the mint, by the component
   that knows the provenance; a second call is a byte sequence claiming two origins. */
void blob_set_source(JSContext *ctx, JSValueConst v, const char *shape, const char *src);
/* READ THAT IDENTITY BACK, for the OTHER readers of the same byte sequence. §3.3's `text()` is not the only
   algorithm that turns these bytes into a value the page computes with — File API §6.2's read operation is the
   one a real upload handler uses — and each such read mints the source itself, per read, for the reason
   blob_set_source states. The pair is the record's own storage and dies with it; false means this byte sequence
   is the page's own and carries no source, which is a POSITIVE statement and not a hole. */
bool blob_source_of(JSValueConst v, const char **shape, const char **src);

/* ---- File API §8's BLOB URL STORE ------------------------------------------------------------------------
 *
 * `URL.createObjectURL` and `URL.revokeObjectURL` are declared on the URL interface and defined by File API, so
 * url.c installs them and this owns them: the store is a map from a `blob:` URL to the Blob it names, and only
 * the component that knows what a Blob is can hold one alive.
 * `create` returns a malloc'd URL string, or NULL with a TypeError live when the argument is not a Blob. */
char *blob_url_create(JSContext *ctx, JSValueConst obj);
void  blob_url_revoke(JSContext *ctx, const char *url, size_t len);
/* THE BLOB A `blob:` URL NAMES, or JS_UNDEFINED — what a fetch of one resolves through. OWNED: the store is a
   per-flow heap Array, so an entry a borrowed reference named could be freed by the next revoke or the next
   context switch. */
JSValue blob_url_lookup(JSContext *ctx, const char *url, size_t len);

#endif
