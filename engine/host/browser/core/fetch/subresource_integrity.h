/* Subresource Integrity §3.3.2 "Parse metadata": a request's integrity metadata (Fetch §2.2.5 "Requests") as a stream of the hash
 * expressions it names, for CSP §6.7.2.4 "Does integrity metadata match source list?". The bytes each names are slices of the
 * caller's string, and one may come twice where §3.3.2 returns a set. Any string is input: an item that is no hash expression is
 * passed over (step 2.6). A response's bytes are compared with the metadata in the zone (host/zone/src/subresource_integrity.rs),
 * which has them first.
 *
 * Named residual. Not covered: a `data:` or `blob:` response, which the engine answers itself (Fetch §4.3 "Scheme fetch"). Next diff
 * builds: §3.3.4 "Do bytes match metadataList?" at that answer. Absence shows as: a script at a `data:` URL whose `integrity` names
 * other bytes runs, where Chrome 159.0.8154.112 fails it, and a fetch() of a `data:` or a `blob:` URL that states such an
 * `integrity` too. */
#ifndef ENGINE_HOST_BROWSER_CORE_FETCH_SUBRESOURCE_INTEGRITY_H
#define ENGINE_HOST_BROWSER_CORE_FETCH_SUBRESOURCE_INTEGRITY_H
#include <stdbool.h>
#include <stddef.h>

/* SRI §3.3.2's step 2.8 ordered map, whose two entries are the first two pieces of information SRI §3.1
   "Integrity metadata" lists: the cryptographic hash function, keyed `alg`, and the digest, keyed `val`. The
   third piece SRI §3.1 lists — options, keyed `opt` — is NOT here and its absence is the standard's: the note
   under that step says that since no options are defined a corresponding entry is not set in metadata, and
   SRI §3.3.2's step 2.1 splits them off so that a future version can read them.
   BOTH SPANS ARE SLICES of the string handed to sri_parse_metadata and live exactly as long as it does.
   `alg` is the token AS WRITTEN, in the author's own case — step 2.5 keeps `algorithm-and-value[0]` and it is
   §2's ASCII-lowercase rule that decides validity, not a fold applied to the stored bytes. `val` MAY BE EMPTY:
   step 2.3 initializes base64-value to the empty string and step 2.7 only overwrites it "If
   algorithm-and-value[1] exists", so a bare `sha256` parses to a real expression naming no digest. */
typedef struct {
    const char *alg;
    size_t      alg_len;
    const char *val;
    size_t      val_len;
} SriHashExpression;

/* The cursor. Its fields are this component's and no caller reads them; it is spelled here rather than behind
   an opaque pointer so that it lives on the reader's stack and the parse allocates nothing. */
typedef struct {
    const char *p;
    size_t      n;
    size_t      i;
} SriMetadataParse;

/* §3.3.2's step 1, over `metadata` — Fetch §2.2.5's integrity metadata of some request. The bytes are BORROWED
   and are not required to be NUL-terminated. `len` may be 0, which is the field's own initial value and the
   state every caller that never set it is in. */
void sri_parse_metadata(SriMetadataParse *it, const char *metadata, size_t len);

/* §3.3.2's step 2, ONE TURN OF ITS LOOP — true when `out` was filled with the next expression, false when the
   loop has ended, which is its step 3. Items step 2.6 skips are consumed inside this call, so a `false` means
   there are no more VALID expressions and never that an invalid one is waiting. */
bool sri_parse_metadata_next(SriMetadataParse *it, SriHashExpression *out);

#endif
