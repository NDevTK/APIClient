/* The C heap's live bytes, kept where they move: this process's malloc family is replaced (c_alloc.c) by entries
 * over the allocator underneath (glibc's __libc_* natively, emscripten's dlmalloc in the wasm build) that keep a
 * running total of the bytes every live block occupies, so the total is O(1) to read on both builds rather than a
 * walk of the allocator's bins or chunks. Under a sanitizer, which owns malloc itself, the sanitizer's own O(1)
 * counter answers.
 *
 * The size classes: a request of at most 32 KiB is a slot of its class, carved from slabs that are blocks of the
 * allocator underneath, and a freed slot serves only its class's next request; a larger request is the allocator
 * underneath's own block. Without them, dlmalloc hands a small request its designated victim, the rest of the last
 * chunk it split, before the smaller free chunks that fit it, so the small requests after a large transient's
 * release carve that transient's space while the holes a sale leaves among live blocks wait, and every transient
 * after takes the top: the footprint grows while the live bytes stand still, and wasm memory never shrinks. Every
 * entry serves both builds alike, so the native footprint measures the shipped one. */
#ifndef APICLIENT_SOLVER_C_ALLOC_H
#define APICLIENT_SOLVER_C_ALLOC_H

#include <stddef.h>
#include <stdint.h>

/* The bytes of every live block the malloc family handed out, quickjs's js_malloc and Lexbor's arenas included,
   since both route to malloc: a slot's size for a size class's block, the chunk (usable size plus header) for the
   allocator underneath's. A gauge. */
size_t c_alloc_live(void);
/* The bytes the live block `p` occupies in c_alloc_live's unit (0 for NULL), so a census that sums its owners'
   blocks through it is conserved against c_alloc_live in one sample. `p` is a block the malloc family handed out
   and has not taken back. */
size_t c_alloc_block(const void *p);

/* The shipped engine's allocator is emscripten's dlmalloc over linear memory: one heap grown by sbrk, no mmap, and
   no trim, so freed chunks stay in the heap for the next allocation and the footprint is the run's high-water mark.
   The native build configures glibc the same way (no mmapped chunks, no top trim), so the development host's
   footprint, fragmentation and refusals measure what ships. */
/* The allocator's own reading, one walk of it, asked per census only. `arena` is the address space the allocator
   has taken from the system (in wasm, linear memory, which only grows). `residue` is its in-use bytes beyond the
   running total's chunks (usable plus one header word each) and the size classes' free bytes, checked here: never
   negative; on glibc it is net of the tcache control block, so with its tcache off
   (GLIBC_TUNABLES=glibc.malloc.tcache_count=0) it is exact. What remains is glibc's tcache-held chunks. -1 under a
   sanitizer, which keeps no such reading, and in wasm, where dlmalloc's reading is a walk of every chunk.
   `class_free` is the bytes the size classes hold from the allocator underneath that no live block occupies: their
   slabs' free slots, which only each slab's class reuses, and the slab map. */
/* The address space the allocator has taken from the system now, free chunks included, O(1): emscripten's dlmalloc
   footprint, or glibc's main arena as the program break's distance from where it started (checked against
   mallinfo2 per census); neither shrinks. */
size_t c_alloc_footprint(void);

/* A span of allocations its caller measures: c_alloc_span_take answers how far the footprint or the live bytes
   rose above their values at c_alloc_span_open, whichever rose more, plus the largest request the allocator
   underneath refused inside it (a slab, for a slot) —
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

/* Whether the allocator holds `n` bytes in pages (solver/paged.h's BUCKET_PAGE_BYTES) now: the page class's free
   slots, and the slabs they lack allocated from the allocator underneath, so the composition that asks next takes
   them. A composition at rest asks only for pages, so this is the question its funding asks. */
int c_alloc_probe_pages(size_t n);

/* The largest block under `below` bytes the allocator answers now, to the byte, by bisection: each probe is
   allocated and freed at once, through the allocator underneath. At the RAM floor it is how far the free chunks
   are from serving a refused request, which their total cannot say. */
size_t c_alloc_largest(size_t below);

/* A component record's block (a record solver/cow.h's cow_capture_host_record captures before a flow writes it):
   zeroed, at most a page, and freed with c_free_record. In the native dev build the blocks are carved from one
   mapped arena that solver/static_guard.c maps read-only inside a step, so a flow's write to a record it did not
   open through the capture faults; elsewhere they are calloc's. Either way a block the platform refuses asks the
   refusal edge (solver/reclaim.h) before the CHECK answers. Counted in c_alloc_live either way. */
void *c_alloc_record(size_t n);
void  c_free_record(void *p);
/* The arena's carved extent [*lo, *hi), the pages handed to a class so far, answering 1, or 0 for a build without
   one. The extent only grows; the reserve past it is mapped inaccessible. */
int   c_alloc_record_arena(uintptr_t *lo, uintptr_t *hi);
/* The block size of the arena record holding `p`, 0 when no handed-out arena page holds it. */
size_t c_alloc_record_size(const void *p);
/* The start of the arena record holding `p` (a page carves blocks of its class from its base), NULL when no
   handed-out arena page holds it. */
const void *c_alloc_record_block(const void *p);
/* c_alloc_record and c_free_record as a quickjs record layout's allocator (quickjs.h's JSRecordAllocator), for a
   component record the runtime frees and the flow graph reader rebuilds. */
struct JSRecordAllocator;
extern const struct JSRecordAllocator c_record_allocator;

typedef struct CAllocCensus {
    size_t    arena;
    long long residue;
    size_t    class_free;
} CAllocCensus;
void c_alloc_census(CAllocCensus *out);

#endif
