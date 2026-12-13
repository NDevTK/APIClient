/* The C heap's live bytes, kept where they move: this process's malloc family is replaced (c_alloc.c) by entries
 * that forward to the allocator underneath (glibc's __libc_* natively, emscripten's dlmalloc in the wasm build) and
 * keep a running total of the chunk every live block occupies, so the total is O(1) to read on both builds rather
 * than a walk of the allocator's bins or chunks. Under a sanitizer, which owns malloc itself, the sanitizer's own
 * O(1) counter answers. */
#ifndef APICLIENT_SOLVER_C_ALLOC_H
#define APICLIENT_SOLVER_C_ALLOC_H

#include <stddef.h>
#include <stdint.h>

/* The chunk bytes (usable size plus header) of every live block the malloc family handed out, quickjs's js_malloc
   and Lexbor's arenas included, since both route to malloc. A gauge. */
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
   running total's chunks (usable plus one header word each) and the free rest pages, checked here: never
   negative; on glibc it is net of
   the tcache control block, so with its tcache off (GLIBC_TUNABLES=glibc.malloc.tcache_count=0) it is exact. What remains is glibc's
   tcache-held chunks. -1 under a sanitizer, which keeps no such reading, and in wasm, where dlmalloc's reading is a
   walk of every chunk. */
/* The address space the allocator has taken from the system now, free chunks included, O(1): emscripten's dlmalloc
   footprint, or glibc's main arena as the program break's distance from where it started (checked against
   mallinfo2 per census); neither shrinks. */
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

/* A watch over the single blocks asked of the family, served or refused, nesting. c_alloc_block_watch_open starts one
   at zero under `ceiling` and answers the enclosing watch's state; c_alloc_block_watch_take(outer) answers this
   watch's largest request and hands the enclosing watch back with that request folded in. A request over the
   smallest ceiling an open watch set is a DFAIL at the request itself, naming that watch's `what` and the request's
   caller, so the code that sized the block is named where it asked; C_ALLOC_NO_CEILING only measures. Measured
   exactly where a span is (c_alloc_span_measured); elsewhere nothing is watched and take answers 0. */
#define C_ALLOC_NO_CEILING SIZE_MAX
typedef struct {
    size_t max, ceiling;
    const char *what;
} CAllocBlockWatch;
CAllocBlockWatch c_alloc_block_watch_open(size_t ceiling, const char *what);
size_t c_alloc_block_watch_take(CAllocBlockWatch outer);

/* The rest pages: the pages (solver/paged.h's BUCKET_PAGE_BYTES) a composition between steps is written into
   (core/json_buf.h's JSON_BUF_AT_REST chunks). A freed one is kept for the next composition rather than given
   to the allocator underneath, whose next small requests would carve it: the holes a sale leaves are smaller
   than a page, so the pages the last composition freed are the free space the next one fits. The free ones are
   no live bytes and stay in the footprint, as many as one composition's peak; a request the allocator underneath
   refuses gives them back to it and is asked again. c_alloc_rest_page answers NULL when refused. */
void  *c_alloc_rest_page(void);
void   c_free_rest_page(void *p);
/* The bytes of the free rest pages, in c_alloc_live's unit. */
size_t c_alloc_page_pool(void);
/* Whether the allocator holds `n` bytes in pages now: the free rest pages, and those they lack allocated into them
   from the allocator underneath, so the composition that asks next takes them. A composition at rest asks only
   for pages, so this is the question its funding asks. */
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
    size_t    page_pool;   /* c_alloc_page_pool at the census */
} CAllocCensus;
void c_alloc_census(CAllocCensus *out);

#endif
