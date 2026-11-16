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
/* The bytes the live block `p` occupies in c_alloc_live's unit (0 for NULL), so a census that sums its owners'
   blocks through it is conserved against c_alloc_live in one sample. `p` is a block the malloc family handed out
   and has not taken back. */
size_t c_alloc_block(const void *p);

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

/* A span of allocations its caller measures: c_alloc_span_take answers how far the footprint or the live bytes
   rose above their values at c_alloc_span_open, whichever rose more, plus the largest request refused inside it —
   what the span asked for beyond what the allocator already held, every entry of the family counted — and stores that request in `refused` (0
   for none) when it is not NULL. One span at a time (asserted). Under a sanitizer, which owns
   malloc, the span is not measured and c_alloc_span_take is a DFAIL. */
void   c_alloc_span_open(void);
size_t c_alloc_span_take(size_t *refused);
/* Whether this build measures a span: not under a sanitizer. */
int    c_alloc_span_measured(void);

/* A watch over the largest single block asked of the family, served or refused. c_alloc_block_watch_open starts one
   at zero and answers what the watch it stands inside had seen; c_alloc_block_watch_take(outer) answers this watch's
   largest request and hands the enclosing watch back with that request folded in, so watches nest. Measured exactly
   where a span is (c_alloc_span_measured); elsewhere both answer 0. */
size_t c_alloc_block_watch_open(void);
size_t c_alloc_block_watch_take(size_t outer);

/* Whether the allocator holds `n` bytes in page-sized blocks (solver/paged.h's BUCKET_PAGE_BYTES) now: they are
   allocated and freed at once, through the allocator underneath. A composition at rest asks only for pages, so
   this is the question its funding asks. */
int c_alloc_probe_pages(size_t n);

/* Gives the free pages inside the allocator's arena back to the platform where it can, answering whether any went:
   glibc's malloc_trim releases them (MADV_DONTNEED), so a memory cgroup stops charging them while the address space
   stays mapped. 0 in wasm, whose linear memory never shrinks, and under a sanitizer, which owns malloc. */
int c_alloc_trim(void);

typedef struct CAllocCensus {
    size_t    arena;
    long long residue;
} CAllocCensus;
void c_alloc_census(CAllocCensus *out);

#endif
