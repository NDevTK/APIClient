/* The C heap's live bytes, kept where they move: this process's malloc family is replaced (c_alloc.c) by entries
 * that forward to the allocator underneath (glibc's __libc_* natively, emscripten's dlmalloc in the wasm build) and
 * keep a running total of the chunk every live block occupies, so the total is O(1) to read on both builds rather
 * than a walk of the allocator's bins or chunks. Under a sanitizer, which owns malloc itself, the sanitizer's own
 * O(1) counter answers. */
#ifndef APICLIENT_SOLVER_C_ALLOC_H
#define APICLIENT_SOLVER_C_ALLOC_H

#include <stddef.h>

/* The chunk bytes (usable size plus header) of every live block the malloc family handed out, quickjs's js_malloc
   and Lexbor's arenas included, since both route to malloc. A gauge. */
size_t c_alloc_live(void);

/* The allocator's own reading, one walk of it, asked per census only. `arena` is the address space the allocator
   has taken from the system (in wasm, linear memory, which only grows). `residue` is its in-use bytes beyond the
   running total's chunks (usable plus one header word each), checked here: never negative; on glibc the mmapped
   chunks (usable plus two words) equal `hblkhd` exactly, and the heap half is net of glibc's tcache control block,
   so with its tcache off (GLIBC_TUNABLES=glibc.malloc.tcache_count=0) it is exact. What remains is glibc's
   tcache-held chunks. -1 under a sanitizer, which keeps no such reading, and in wasm, where dlmalloc's reading is a
   walk of every chunk. */
/* The address space the allocator has taken from the system now, free chunks included, O(1): emscripten's dlmalloc
   footprint (which never shrinks), or glibc's main arena as the program break's distance from where it started,
   plus the mmapped chunks (checked against mallinfo2 per census). */
size_t c_alloc_footprint(void);

/* A span of allocations its caller measures: c_alloc_span_take answers how far the footprint rose above its value
   at c_alloc_span_open, plus the largest request refused inside it — the address space the span asked for beyond
   what the allocator already held, every entry of the family counted — and stores that request in `refused` (0
   for none) when it is not NULL. One span at a time (asserted). Under a sanitizer, which owns
   malloc, the span is not measured and c_alloc_span_take is a DFAIL. */
void   c_alloc_span_open(void);
size_t c_alloc_span_take(size_t *refused);
/* Whether this build measures a span: not under a sanitizer. */
int    c_alloc_span_measured(void);

/* While `on`, the allocator answers every request from its free chunks or by extending its arena, never with a
   mapping of the block's own: what a sale or a move at rest gives back is free chunks inside the arena, and a
   mapped block grows only by new address space, so a composition funded by them must take its blocks where they
   are. Natively glibc's M_MMAP_MAX, 0 while on; emscripten's dlmalloc maps nothing, so there it changes nothing.
   Not nested (asserted). */
void c_alloc_arena_only(int on);

typedef struct CAllocCensus {
    size_t    arena;
    long long residue;
} CAllocCensus;
void c_alloc_census(CAllocCensus *out);

#endif
