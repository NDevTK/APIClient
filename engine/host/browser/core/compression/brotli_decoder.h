/* RFC 7932 "Brotli Compressed Data Format": a decoder over a whole compressed stream held in memory, for the fonts WOFF2
 * packs in one. Written from the RFC, with its constant tables and dictionary as brotli's c/common states them; the
 * decoder of Content-Encoding is the network process's own (host/net_stack/src/brotli), whose corpus is this one's.
 *
 * Decoding rests: a step decodes until it has done the work it was given, so a large stream is spread over activations. */
#ifndef ENGINE_HOST_BROWSER_CORE_COMPRESSION_BROTLI_DECODER_H
#define ENGINE_HOST_BROWSER_CORE_COMPRESSION_BROTLI_DECODER_H

#include <stddef.h>
#include <stdint.h>

typedef struct BrotliDecoder BrotliDecoder;
typedef enum { BROTLI_DECODING = 0, BROTLI_DECODED, BROTLI_INVALID } BrotliStatus;

/* A decoder of the stream `in[0, len)`, which is borrowed until it is freed. An output longer than `limit` is an invalid
   stream, so that a few bytes cannot ask for a memory of any size. */
BrotliDecoder *brotli_decoder_new(const uint8_t *in, size_t len, size_t limit);
void brotli_decoder_free(BrotliDecoder *d);
/* Decodes on for about `work` bytes of output or table entries. The answer after the first that is not BROTLI_DECODING
   stays. */
BrotliStatus brotli_decoder_step(BrotliDecoder *d, size_t work);
/* The output so far, `*len` bytes borrowed from the decoder, whole after BROTLI_DECODED. */
const uint8_t *brotli_decoder_output(const BrotliDecoder *d, size_t *len);
/* The output of a decoded stream, handed to the caller (lexbor_free). */
uint8_t *brotli_decoder_take(BrotliDecoder *d, size_t *len);

#endif
