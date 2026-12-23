/* WHICH DECODER A RESPONSE'S BYTES NEED — HTML §13.2.3.2 "Determining the character encoding", and the
   Encoding §6.1 "Legacy hooks for standards" decode that answer names. See document_load_decode.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_LOADER_DOCUMENT_LOAD_DECODE_H
#define ENGINE_HOST_BROWSER_CORE_LOADER_DOCUMENT_LOAD_DECODE_H

#include <stdbool.h>
#include <stddef.h>

#include "core/fetch/headers.h"

/* The encoding of a response's `body_len` bytes, an id of core/encoding/encoding.h, and in `*out` those bytes decoded by it: UTF-8,
 * NUL-terminated, `*out_len` long, malloc'd for the caller to free. Every entry that builds a Document from a response asks this
 * one, so no parser is handed bytes in an encoding nobody determined.
 *
 * `response_headers` is the list and not a `Content-Type` value: §13.2.3.2 reads Fetch §2.2.2's `get`, which joins the values,
 * where MIME Sniffing §5.1 takes the last alone (core/loader/document_load_type.h). `xml` is whether the response is one HTML
 * §7.4.5 sends to §7.5.3 "Loading XML documents", whose encoding RFC 7303 and XML give. `parent_encoding` is §13.2.3.2's
 * container-document step, that document's encoding or -1 (core/html/html_encoding_sniff.h); no XML document has the step.
 * `body` is never NULL and may be empty: an initial about:blank has no response to ask about. */
int document_load_decode(char **out, size_t *out_len,
                         const HeaderList *response_headers,
                         const void *body, size_t body_len,
                         bool xml, int parent_encoding);

#endif
