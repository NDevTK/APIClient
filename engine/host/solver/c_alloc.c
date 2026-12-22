/* The malloc family, replaced so the C heap's live bytes are a running total (solver/c_alloc.h). Every entry that
 * hands out or takes back a block is here, because a block allocated through an entry this file does not own and
 * freed through one it does would be subtracted without having been added. glibc supports replacing the family
 * from the executable, and its own internal callers then reach these; emscripten's dlmalloc exports the family as
 * weak aliases for the same purpose. Blocks the C library takes through the allocator's own names (glibc's internal
 * mmap, emscripten's `emscripten_builtin_*` callers) are paired within the library and stay outside the total. A
 * sanitizer owns malloc itself, so under one nothing is replaced. */
#include <errno.h>
#include <malloc.h>
#include <stdint.h>
#include <unistd.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/c_alloc.h"
#include "solver/heap_sampler.h"   /* the sampled blocks' sites, for the owner census's unnamed bytes */
#include "quickjs.h"   /* JSRecordAllocator, which c_record_allocator is */
#include "solver/paged.h"   /* BUCKET_PAGE_BYTES: the block a composition at rest asks for */
#include "core/json_buf.h"  /* JSON_BUF_PAGE, the rest page's tenant */

_Static_assert(JSON_BUF_PAGE == BUCKET_PAGE_BYTES, "a JSON buffer's chunk is not the rest page it is written into");
#include "solver/static_guard.h"   /* static_guard_record_open: a fresh record is its creator's */
#include "solver/reclaim.h"   /* a record the platform refuses asks the refusal edge first */
#if !defined(__EMSCRIPTEN__)
#include <dlfcn.h>   /* dladdr: a watched request's caller, named as an offset in its object */
/* The code that asked the family for a block: the entry's return address. */
#define C_ALLOC_CALLER() __builtin_return_address(0)
#else
/* A WASM build has no code address to name; the abort's stack names the caller. */
#define C_ALLOC_CALLER() NULL
#endif

#if defined(__SANITIZE_ADDRESS__) || defined(__SANITIZE_THREAD__)
#define C_ALLOC_SANITIZED 1
#endif
#if defined(__has_feature)
#if __has_feature(address_sanitizer) || __has_feature(memory_sanitizer) || __has_feature(thread_sanitizer) || \
    __has_feature(leak_sanitizer)
#ifndef C_ALLOC_SANITIZED
#define C_ALLOC_SANITIZED 1
#endif
#endif
#endif

#if defined(C_ALLOC_SANITIZED)

size_t __sanitizer_get_current_allocated_bytes(void);
size_t __sanitizer_get_allocated_size(const void *p);

size_t c_alloc_live(void) { return __sanitizer_get_current_allocated_bytes(); }

size_t c_alloc_block(const void *p) { return p ? __sanitizer_get_allocated_size(p) : 0; }

size_t c_alloc_footprint(void)
{
    struct mallinfo2 m = mallinfo2();
    return m.arena + m.hblkhd;
}

void c_alloc_census(CAllocCensus *out)
{
    struct mallinfo2 m = mallinfo2();
    DCHECK(out != NULL, "the allocator census was asked to fill nothing");
    out->arena = m.arena + m.hblkhd;
    out->residue = -1;
    out->page_pool = 0;
}

/* The sanitizer owns malloc, so no rest page is kept here. */
size_t c_alloc_page_pool(void) { return 0; }
void *c_alloc_rest_page(void) { return malloc(BUCKET_PAGE_BYTES); }
void c_free_rest_page(void *p) { free(p); }

void c_alloc_span_open(void) { }
int c_alloc_span_measured(void) { return 0; }
CAllocBlockWatch c_alloc_block_watch_open(size_t ceiling, const char *what)
{
    return (CAllocBlockWatch){ 0, ceiling, what };
}
size_t c_alloc_block_watch_take(CAllocBlockWatch outer) { (void)outer; return 0; }

int c_alloc_probe_pages(size_t n)
{
    void *head = NULL;
    int held = 1;

    for (size_t got = 0; got < n; got += BUCKET_PAGE_BYTES) {
        void **p = malloc(BUCKET_PAGE_BYTES);
        if (!p) { held = 0; break; }
        *p = head;   /* the store into the block keeps the allocation the compiler could delete */
        head = p;
    }
    while (head) {
        void *next = *(void **)head;
        free(head);
        head = next;
    }
    return held;
}

size_t c_alloc_largest(size_t below)
{
    size_t lo = 0, hi = below;

    while (lo + 1 < hi) {
        size_t mid = lo + (hi - lo) / 2;
        void *p = malloc(mid);

        if (p) { *(volatile char *)p = 0; free(p); lo = mid; } else hi = mid;
    }
    return lo;
}

size_t c_alloc_span_take(size_t *refused)
{
    if (refused) *refused = 0;
    DFAIL("an allocation span was measured under a sanitizer, which owns malloc, so nothing here saw the span's "
          "blocks — build the span on the sanitizer's allocator hooks to run the RAM floor under one");
    return 0;
}

#else

/* The allocator underneath, by the names each C library exports for a replacement to forward to: glibc's `__libc_*`,
   and emscripten's `emscripten_builtin_*` (its dlmalloc's own entries are static). */
#if defined(__EMSCRIPTEN__)
#include <emscripten/heap.h>
#define C_ALLOC_MALLOC(n)      emscripten_builtin_malloc(n)
#define C_ALLOC_CALLOC(k, n)   emscripten_builtin_calloc((k), (n))
#define C_ALLOC_REALLOC(p, n)  emscripten_builtin_realloc((p), (n))
#define C_ALLOC_FREE(p)        emscripten_builtin_free(p)
#define C_ALLOC_MEMALIGN(a, n) emscripten_builtin_memalign((a), (n))
#else
extern void *__libc_malloc(size_t n);
extern void *__libc_calloc(size_t k, size_t n);
extern void *__libc_realloc(void *p, size_t n);
extern void  __libc_free(void *p);
extern void *__libc_memalign(size_t align, size_t n);
#define C_ALLOC_MALLOC(n)      __libc_malloc(n)
#define C_ALLOC_CALLOC(k, n)   __libc_calloc((k), (n))
#define C_ALLOC_REALLOC(p, n)  __libc_realloc((p), (n))
#define C_ALLOC_FREE(p)        __libc_free(p)
#define C_ALLOC_MEMALIGN(a, n) __libc_memalign((a), (n))
#endif

/* The running total in the allocator's own unit, the chunk, a relaxed atomic so a thread the runtime may start
   keeps it whole. An in-use chunk is its usable size plus one word on both allocators (glibc's musable, dlmalloc's
   CHUNK_OVERHEAD without FOOTERS), and neither maps a chunk on its own (c_alloc.h). It is what c_alloc_live answers:
   the bytes the allocator holds for live blocks, headers included, since a heap of small blocks spends a word on
   each. */
static size_t g_heap_chunks;
/* The part of that total the component-record arena holds (c_alloc_record), which is no glibc chunk, so the census
   compares glibc's in-use bytes with the rest. */
static size_t g_rec_chunks;

/* The open span (c_alloc.h): the footprint and the live bytes at its open, the most each has reached since, and
   the largest refused request. Both, because a block freed inside the span can leave a hole the next, larger
   block does not fit, so the address space a span takes can grow faster than what it holds, while the blocks it
   takes from free chunks raise the live bytes and no footprint. Read and written on the engine's thread only, as
   every span is opened and taken there. */
static int    g_span_open;
static size_t g_span_base, g_span_peak, g_span_live_base, g_span_live_peak, g_span_refused;

/* A request of `n` bytes came back NULL inside the span: the span asked for at least that much. */
static void c_alloc_span_refused(size_t n)
{
    if (g_span_open && n > g_span_refused) g_span_refused = n;
}

/* The open block watches (c_alloc.h): how many stand, the largest request any entry was asked since the innermost
   opened, and the smallest ceiling an open watch set with that watch's `what`. Engine thread only, as the span. */
static int    g_block_watches;
static size_t g_block_max;
static size_t g_block_ceiling = C_ALLOC_NO_CEILING;
static const char *g_block_what;

/* A request of `n` bytes from `caller` passed the binding watch's ceiling. The report's own allocations are no
   watched code's, so the ceiling is lifted until that watch is taken; the release arm serves the request. */
__attribute__((noinline, cold)) static void c_alloc_block_over(size_t n, const void *caller)
{
    const size_t ceiling = g_block_ceiling;

    g_block_ceiling = C_ALLOC_NO_CEILING;
#if defined(__EMSCRIPTEN__)
    (void)caller;
    DFAILF("one block of %zu bytes was asked of the allocator past the ceiling of %zu bytes set by %s", n, ceiling,
           g_block_what);
#else
    Dl_info at = { 0 };
    const int found = dladdr(caller, &at);

    DCHECKF(found != 0 && at.dli_fname != NULL, "the allocator's caller %p lies in no loaded object", caller);
    DFAILF("one block of %zu bytes was asked of the allocator, from %s+%#lx, past the ceiling of %zu bytes set by %s",
           n, at.dli_fname, (unsigned long)((uintptr_t)caller - (uintptr_t)at.dli_fbase), ceiling, g_block_what);
#endif
}

/* A request of `n` bytes was asked of the family by `caller`, whatever its answer. */
static void c_alloc_block_seen(size_t n, const void *caller)
{
    if (!g_block_watches) return;
    if (n > g_block_max) g_block_max = n;
    if (n > g_block_ceiling) c_alloc_block_over(n, caller);
}

#if !defined(__EMSCRIPTEN__)
/* glibc configured as the shipped build's dlmalloc (c_alloc.h), before the first allocation: no block is mmapped on
   its own, so a large block is carved from the main arena and its freed chunk serves the next request it fits, and
   the arena's freed top is never trimmed, so the footprint only grows. */
__attribute__((constructor)) static void c_alloc_configure(void)
{
    CHECK(mallopt(M_MMAP_MAX, 0) == 1 && mallopt(M_TRIM_THRESHOLD, -1) == 1,
          "the allocator refused the shipped build's configuration (no mmapped chunks, no trim), so the native "
          "build's footprint and refusals would not measure what ships");
}

/* glibc's chunk header: the size word before the block, whose bit 1 marks a chunk mmapped on its own. */
static int c_alloc_mmapped(const void *p) { return (((const size_t *)p)[-1] & 2) != 0; }

/* glibc's tcache control block, which the allocator takes for itself inside a thread's first allocation and holds in
   use for the thread's life whatever the tcache tunables say. Measured as `uordblks`' rise across the process's
   first allocation less that allocation's own chunk, so the census can name it apart. 0 before the first entry,
   1 inside it, 2 once measured. The program break before that allocation is where glibc's main arena starts, so
   the arena's extent is the break's distance from it (c_alloc_footprint). */
static int       g_first;
static size_t    g_first_before, g_tcache_block;
static uintptr_t g_brk0;
#define C_ALLOC_ENTER() \
    do { if (g_first == 0) { g_first = 1; g_first_before = mallinfo2().uordblks; g_brk0 = (uintptr_t)sbrk(0); } } \
    while (0)
#else
#define C_ALLOC_ENTER() do { } while (0)
#endif

/* The chunk `p` occupies. */
static size_t c_alloc_chunk(const void *p)
{
#if !defined(__EMSCRIPTEN__)
    DCHECK(!c_alloc_mmapped(p), "glibc handed out a chunk mapped on its own although c_alloc_configure turned "
                                "mmapped chunks off, so the native heap no longer measures the shipped build's");
#endif
    return malloc_usable_size((void *)p) + sizeof(size_t);
}

static void c_alloc_add(void *p)
{
    size_t c;
#if !defined(__EMSCRIPTEN__)
    if (g_first == 1) {
        size_t own = p ? c_alloc_chunk(p) : 0;
        g_first = 2;
        g_tcache_block = mallinfo2().uordblks - g_first_before - own;
    }
#endif
    if (!p) return;
    c = c_alloc_chunk(p);
    __atomic_add_fetch(&g_heap_chunks, c, __ATOMIC_RELAXED);
    heap_sampler_alloc(p, c);
    if (g_span_open) {
        size_t fp = c_alloc_footprint(), live = c_alloc_live();
        if (fp > g_span_peak) g_span_peak = fp;
        if (live > g_span_live_peak) g_span_live_peak = live;
    }
}

static void c_alloc_sub(void *p)
{
    size_t c;
    if (!p) return;
    c = c_alloc_chunk(p);
    CHECK(__atomic_load_n(&g_heap_chunks, __ATOMIC_RELAXED) >= c,
          "the C heap's running total would fall below zero — a block freed here was handed out by an entry this "
          "file does not replace, so the total no longer describes the heap and RAM pressure reads it");
    __atomic_sub_fetch(&g_heap_chunks, c, __ATOMIC_RELAXED);
    heap_sampler_free(p);
}

/* The rest pages (c_alloc.h): the free ones, linked through their first word, and their bytes in c_alloc_live's
   unit, under a lock, since every entry of the family may drain them. */
#define C_PAGE_BYTES BUCKET_PAGE_BYTES
static void  *g_page_free;
static size_t g_page_free_n, g_page_free_bytes;
static char   g_page_lock;

static void c_page_lock(void) { while (__atomic_test_and_set(&g_page_lock, __ATOMIC_ACQUIRE)) { } }
static void c_page_unlock(void) { __atomic_clear(&g_page_lock, __ATOMIC_RELEASE); }

/* A free page, off the class's list, or NULL with none. The caller counts it live. */
static void *c_page_take(void)
{
    void *p;

    c_page_lock();
    p = g_page_free;
    if (p) {
        g_page_free = *(void **)p;
        g_page_free_n--;
        g_page_free_bytes -= c_alloc_chunk(p);
    }
    c_page_unlock();
    return p;
}

/* A page no one holds, onto the class's list. */
static void c_page_put(void *p)
{
    c_page_lock();
    *(void **)p = g_page_free;
    g_page_free = p;
    g_page_free_n++;
    g_page_free_bytes += c_alloc_chunk(p);
    c_page_unlock();
}

/* Gives every free rest page back to the allocator underneath, for a request it refused: 1 when there was one. */
static int c_page_drain(void)
{
    void *p;

    c_page_lock();
    p = g_page_free;
    g_page_free = NULL;
    g_page_free_n = 0;
    g_page_free_bytes = 0;
    c_page_unlock();
    if (!p) return 0;
    while (p) {
        void *next = *(void **)p;
        C_ALLOC_FREE(p);
        p = next;
    }
    return 1;
}

size_t c_alloc_page_pool(void)
{
    size_t b;

    c_page_lock();
    b = g_page_free_bytes;
    c_page_unlock();
    return b;
}

void *malloc(size_t n)
{
    void *p;
    C_ALLOC_ENTER();
    c_alloc_block_seen(n, C_ALLOC_CALLER());
    p = C_ALLOC_MALLOC(n);
    if (!p && c_page_drain()) p = C_ALLOC_MALLOC(n);
    if (!p) c_alloc_span_refused(n);
    c_alloc_add(p);
    return p;
}

void *calloc(size_t k, size_t n)
{
    void *p;
    C_ALLOC_ENTER();
    if (!n || k <= SIZE_MAX / n) c_alloc_block_seen(k * n, C_ALLOC_CALLER());
    p = C_ALLOC_CALLOC(k, n);
    if (!p && c_page_drain()) p = C_ALLOC_CALLOC(k, n);
    if (!p && n && k <= SIZE_MAX / n) c_alloc_span_refused(k * n);
    c_alloc_add(p);
    return p;
}
void free(void *p) { c_alloc_sub(p); C_ALLOC_FREE(p); }

void *c_alloc_rest_page(void)
{
    void *p = c_page_take();

    if (!p) return malloc(C_PAGE_BYTES);
    c_alloc_add(p);
    return p;
}

void c_free_rest_page(void *p)
{
    if (!p) return;
    DCHECKF(malloc_usable_size(p) >= C_PAGE_BYTES, "a block of %zu usable bytes was given back as a rest page",
            malloc_usable_size(p));
    c_alloc_sub(p);
    c_page_put(p);
}

void *realloc(void *p, size_t n)
{
    void *q;
    if (!p) return malloc(n);
    c_alloc_block_seen(n, C_ALLOC_CALLER());
    /* While the call is in flight both blocks may be mapped (glibc's malloc-copy-free fallback), so an open span
       takes the footprint plus the new size as its peak first: exact for that fallback, an upper bound for an
       in-place grow or an mremap. */
    if (g_span_open && n) {
        size_t fp = c_alloc_footprint() + n, live = c_alloc_live() + n;
        if (fp > g_span_peak) g_span_peak = fp;
        if (live > g_span_live_peak) g_span_live_peak = live;
    }
    c_alloc_sub(p);
    q = C_ALLOC_REALLOC(p, n);
    if (!q && n != 0 && c_page_drain()) q = C_ALLOC_REALLOC(p, n);
    /* A failed growth leaves `p` standing, so it is counted again; a zero-size realloc that freed it is not. */
    if (q) c_alloc_add(q);
    else if (n != 0) { c_alloc_span_refused(n); c_alloc_add(p); }
    return q;
}

void *reallocarray(void *p, size_t k, size_t n)
{
    if (n && k > SIZE_MAX / n) { errno = ENOMEM; return NULL; }
    return realloc(p, k * n);
}

void *memalign(size_t align, size_t n)
{
    void *p;
    C_ALLOC_ENTER();
    c_alloc_block_seen(n, C_ALLOC_CALLER());
    p = C_ALLOC_MEMALIGN(align, n);
    if (!p && c_page_drain()) p = C_ALLOC_MEMALIGN(align, n);
    if (!p) c_alloc_span_refused(n);
    c_alloc_add(p);
    return p;
}
void *aligned_alloc(size_t align, size_t n) { return memalign(align, n); }

int posix_memalign(void **out, size_t align, size_t n)
{
    void *p;
    if (align < sizeof(void *) || (align & (align - 1))) return EINVAL;
    p = memalign(align, n);
    if (!p && n) return ENOMEM;
    *out = p;
    return 0;
}

void *valloc(size_t n) { return memalign(4096, n); }
void *pvalloc(size_t n) { return memalign(4096, (n + 4095) & ~(size_t)4095); }

#if defined(__EMSCRIPTEN__)
/* emscripten's dlmalloc exports no in-place resize to forward to, and its contract lets it decline any request, so
   it declines every one here rather than let its weak alias resize a block behind the total. */
void *realloc_in_place(void *p, size_t n) { (void)p; (void)n; return NULL; }
#endif

size_t c_alloc_live(void)
{
    return __atomic_load_n(&g_heap_chunks, __ATOMIC_RELAXED);
}

size_t c_alloc_block(const void *p)
{
    size_t rec = c_alloc_record_size(p);   /* an arena record carries no allocator header */

    if (!rec) heap_sampler_named(p);
    return rec ? rec : p ? c_alloc_chunk(p) : 0;
}

int c_alloc_span_measured(void) { return 1; }

int c_alloc_probe_pages(size_t n)
{
    const size_t want = n / C_PAGE_BYTES + (n % C_PAGE_BYTES != 0);

    C_ALLOC_ENTER();
    for (;;) {
        void *p;

        c_page_lock();
        p = g_page_free_n >= want ? g_page_free : NULL;
        c_page_unlock();
        if (p || want == 0) return 1;
        if (!(p = C_ALLOC_MALLOC(C_PAGE_BYTES))) return 0;
        c_page_put(p);
    }
}

size_t c_alloc_largest(size_t below)
{
    size_t lo = 0, hi = below;

    C_ALLOC_ENTER();
    while (lo + 1 < hi) {
        size_t mid = lo + (hi - lo) / 2;
        void *p = C_ALLOC_MALLOC(mid);

        if (p) { *(volatile char *)p = 0; C_ALLOC_FREE(p); lo = mid; } else hi = mid;
    }
    return lo;
}

void c_alloc_span_open(void)
{
    DCHECK(!g_span_open, "an allocation span was opened inside another — the inner open would reset the outer's "
                         "base and its caller would read a peak measured from the wrong live bytes");
    g_span_open = 1;
    g_span_base = g_span_peak = c_alloc_footprint();
    g_span_live_base = g_span_live_peak = c_alloc_live();
    g_span_refused = 0;
}

CAllocBlockWatch c_alloc_block_watch_open(size_t ceiling, const char *what)
{
    const CAllocBlockWatch outer = { g_block_max, g_block_ceiling, g_block_what };

    DCHECK(what != NULL, "a block watch was opened naming no watcher, so a request past its ceiling names nothing");
    g_block_watches++;
    g_block_max = 0;
    if (ceiling < g_block_ceiling) {
        g_block_ceiling = ceiling;
        g_block_what = what;
    }
    return outer;
}

size_t c_alloc_block_watch_take(CAllocBlockWatch outer)
{
    size_t got = g_block_max;

    DCHECK(g_block_watches > 0, "a block watch was taken that was never opened");
    g_block_watches--;
    g_block_max = got > outer.max ? got : outer.max;
    g_block_ceiling = outer.ceiling;
    g_block_what = outer.what;
    return got;
}

size_t c_alloc_span_take(size_t *refused)
{
    DCHECK(g_span_open, "an allocation span was taken that was never opened");
    g_span_open = 0;
    if (refused) *refused = g_span_refused;
    return (g_span_peak - g_span_base > g_span_live_peak - g_span_live_base ? g_span_peak - g_span_base
                                                                            : g_span_live_peak - g_span_live_base) +
           g_span_refused;
}

#if defined(__EMSCRIPTEN__)
size_t malloc_footprint(void);   /* emscripten's dlmalloc exports it as a weak alias of dlmalloc_footprint */
size_t c_alloc_footprint(void) { return malloc_footprint(); }
#else
size_t c_alloc_footprint(void)
{
    DCHECK(g_first == 2, "the allocator's footprint was asked for before anything was allocated through it");
    return (size_t)((uintptr_t)sbrk(0) - g_brk0);
}
#endif

void c_alloc_census(CAllocCensus *out)
{
    size_t heap = __atomic_load_n(&g_heap_chunks, __ATOMIC_RELAXED);
    size_t rec = __atomic_load_n(&g_rec_chunks, __ATOMIC_RELAXED);
#if defined(__EMSCRIPTEN__)
    /* dlmalloc's mallinfo walks every chunk of the heap, which a census may not cost, so the wasm build states its
       footprint and no residue. */
    DCHECK(out != NULL, "the allocator census was asked to fill nothing");
    (void)heap;
    (void)rec;
    out->arena = c_alloc_footprint();
    out->residue = -1;
    out->page_pool = c_alloc_page_pool();
#else
    struct mallinfo2 m = mallinfo2();
    const char *tun = getenv("GLIBC_TUNABLES");
    int exact = tun && strstr(tun, "glibc.malloc.tcache_count=0") != NULL;

    DCHECK(out != NULL, "the allocator census was asked to fill nothing");
    DCHECK(g_first == 2, "the allocator was asked for its census before anything was allocated through it");
    DCHECKF(rec <= heap, "the record arena's live bytes (%zu) exceed the C heap's running total (%zu), which counts "
            "them", rec, heap);
    heap -= rec;
    out->page_pool = c_alloc_page_pool();
    heap += out->page_pool;   /* the free rest pages are chunks glibc holds in use */
    DCHECKF(m.hblkhd == 0, "glibc holds %zu bytes in chunks mapped on their own although c_alloc_configure turned "
            "them off", m.hblkhd);
    DCHECKF(heap + g_tcache_block <= m.uordblks,
            "the C heap's running total of heap chunks with the free rest pages (%zu) and glibc's tcache "
            "control block (%zu) exceed what "
            "glibc holds in use (%zu) — a block was counted twice, or freed without being taken off the total",
            heap, g_tcache_block, m.uordblks);
    DCHECKF(!exact || heap + g_tcache_block == m.uordblks,
            "with glibc's tcache off, the C heap's running total of heap chunks with the free rest pages (%zu) "
            "and glibc's tcache control block (%zu) are not what glibc holds in use (%zu) — a block was handed out by an entry "
            "solver/c_alloc.c does not replace, or a second thread took a control block of its own",
            heap, g_tcache_block, m.uordblks);
    DCHECKF(c_alloc_footprint() == m.arena,
            "the allocator's footprint read from the program break (%zu) is not glibc's own arena (%zu) — a second "
            "arena (a thread's) or a main arena extended by mmap when the break could not move, neither of which the "
            "break measures", c_alloc_footprint(), m.arena);
    out->arena = m.arena;
    out->residue = (long long)(m.uordblks - heap - g_tcache_block);
#endif
}

#endif

/* The component-record arena (c_alloc.h). Blocks are grains of 16 bytes in size classes, each class carving its
   own pages, so a block's class is its page's and needs no header inside the arena; every piece of the allocator's
   own state lives outside it, because the arena is read-only while a step is open and a free inside one must
   write nothing there. A freed block goes on its class's list and is the next one handed out. */
#if APICLIENT_DEV && !defined(__EMSCRIPTEN__) && defined(__linux__) && defined(__x86_64__) && \
    !defined(C_ALLOC_SANITIZED)
#include <sys/mman.h>

#define C_REC_PAGE    ((size_t)4096)
#define C_REC_GRAIN   ((size_t)16)
#define C_REC_CLASSES (C_REC_PAGE / C_REC_GRAIN)
/* Address space only: the reserve is mapped PROT_NONE, and each page becomes writable when a class carves it. It
   is a shared mapping, so no page of it is private writable memory, which RLIMIT_DATA and statm's data count: the
   static guard's read-only arming inside a step and its writable re-arming after it change nothing those count,
   where a private page's re-arming is new data the limit can refuse after the step's heap took the room. */
#define C_REC_RESERVE ((size_t)1 << 32)

static uint8_t  *g_rec_base;
static size_t    g_rec_pages;                    /* pages handed to a class, from the base up */
static uint16_t *g_rec_page_class;               /* per page handed out: its class */
static size_t    g_rec_page_class_cap;
static uint8_t  *g_rec_cur[C_REC_CLASSES], *g_rec_end[C_REC_CLASSES];   /* each class's carving page */
static void    **g_rec_free[C_REC_CLASSES];      /* each class's freed blocks, room for every block carved: a free
                                                    runs inside a sale, which may ask the allocator for nothing */
static size_t    g_rec_free_n[C_REC_CLASSES], g_rec_free_cap[C_REC_CLASSES];
static size_t    g_rec_blocks[C_REC_CLASSES];    /* blocks each class's pages hold */

static void c_rec_reserve(void)
{
    void *m = mmap(NULL, C_REC_RESERVE, PROT_NONE, MAP_SHARED | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
    CHECK(m != MAP_FAILED, "the component-record arena's address space could not be reserved");
    CHECK(((uintptr_t)m % C_REC_PAGE) == 0, "the component-record arena is not page-aligned");
    g_rec_base = m;
}

/* One block of class `*(size_t *)kp`, carving the class a fresh page when its own is full: NULL when the page
   table cannot grow or the kernel refuses the page writable (its mapping limits), with no block handed out, so
   reclaim_attempt can ask again after a sale, which may itself have carved pages or freed blocks. */
static void *c_rec_take(void *kp)
{
    const size_t k = *(const size_t *)kp, sz = (k + 1) * C_REC_GRAIN;
    uint8_t *b;

    if (g_rec_free_n[k]) return g_rec_free[k][--g_rec_free_n[k]];
    if (g_rec_cur[k] + sz > g_rec_end[k]) {
        uint8_t *page = g_rec_base + g_rec_pages * C_REC_PAGE;

        CHECK((g_rec_pages + 1) * C_REC_PAGE <= C_REC_RESERVE, "the component-record arena is exhausted");
        if (g_rec_pages == g_rec_page_class_cap) {
            size_t cap = g_rec_page_class_cap ? g_rec_page_class_cap * 2 : 256;
            uint16_t *t = realloc(g_rec_page_class, cap * sizeof *t);

            if (!t) return NULL;
            g_rec_page_class = t;
            g_rec_page_class_cap = cap;
        }
        if (g_rec_free_cap[k] < g_rec_blocks[k] + C_REC_PAGE / sz) {
            size_t cap = g_rec_free_cap[k] * 2 + C_REC_PAGE / sz;
            void **t = realloc(g_rec_free[k], cap * sizeof *t);

            if (!t) return NULL;
            g_rec_free[k] = t;
            g_rec_free_cap[k] = cap;
        }
        /* Writable inside a step too: every block on a page carved now is made in this step, the running flow's
           own, and the guard's next arming protects the carved extent with the rest. */
        if (mprotect(page, C_REC_PAGE, PROT_READ | PROT_WRITE) != 0) {
            CHECKF(errno == ENOMEM, "the component-record arena's next page could not be made writable (errno %d)",
                   errno);
            return NULL;
        }
        g_rec_page_class[g_rec_pages] = (uint16_t)k;
        g_rec_cur[k] = page;
        g_rec_end[k] = page + C_REC_PAGE;
        g_rec_pages++;
        g_rec_blocks[k] += C_REC_PAGE / sz;
    }
    b = g_rec_cur[k];
    g_rec_cur[k] += sz;
    return b;
}

void *c_alloc_record(size_t n)
{
    size_t k = (n ? n - 1 : 0) / C_REC_GRAIN, sz = (k + 1) * C_REC_GRAIN;
    uint8_t *b;

    CHECKF(n <= C_REC_PAGE, "a component record of %zu bytes is larger than the record arena's page", n);
    if (!g_rec_base) c_rec_reserve();
    b = reclaim_attempt(c_rec_take, &k, C_REC_PAGE);
    CHECK(b != NULL, "a component record could not be allocated, and the refusal edge had nothing left to sell");
    static_guard_record_open(b, sz);   /* a record made inside a step is the running flow's own */
    memset(b, 0, sz);
    __atomic_add_fetch(&g_heap_chunks, sz, __ATOMIC_RELAXED);
    __atomic_add_fetch(&g_rec_chunks, sz, __ATOMIC_RELAXED);
    return b;
}

void c_free_record(void *p)
{
    size_t pg, k;

    if (!p) return;
    DCHECK((uint8_t *)p >= g_rec_base && (uint8_t *)p < g_rec_base + g_rec_pages * C_REC_PAGE,
           "a block that is not the record arena's was freed as a component record");
    pg = (size_t)((uint8_t *)p - g_rec_base) / C_REC_PAGE;
    k = g_rec_page_class[pg];
    DCHECK(((size_t)((uint8_t *)p - g_rec_base) % C_REC_PAGE) % ((k + 1) * C_REC_GRAIN) == 0,
           "a component record was freed at an address inside a block rather than at its start");
    DCHECK(g_rec_free_n[k] < g_rec_free_cap[k], "a class's free list holds as many blocks as its pages do and one more "
                                                "is freed — a block was freed twice");
    g_rec_free[k][g_rec_free_n[k]++] = p;
    __atomic_sub_fetch(&g_heap_chunks, (k + 1) * C_REC_GRAIN, __ATOMIC_RELAXED);
    __atomic_sub_fetch(&g_rec_chunks, (k + 1) * C_REC_GRAIN, __ATOMIC_RELAXED);
}

int c_alloc_record_arena(uintptr_t *lo, uintptr_t *hi)
{
    if (!g_rec_base) c_rec_reserve();
    *lo = (uintptr_t)g_rec_base;
    *hi = (uintptr_t)g_rec_base + g_rec_pages * C_REC_PAGE;
    return 1;
}

size_t c_alloc_record_size(const void *p)
{
    uintptr_t a = (uintptr_t)p;

    if (!g_rec_base || a < (uintptr_t)g_rec_base || a >= (uintptr_t)g_rec_base + g_rec_pages * C_REC_PAGE) return 0;
    return ((size_t)g_rec_page_class[(a - (uintptr_t)g_rec_base) / C_REC_PAGE] + 1) * C_REC_GRAIN;
}

const void *c_alloc_record_block(const void *p)
{
    uintptr_t a = (uintptr_t)p, page = a & ~(uintptr_t)(C_REC_PAGE - 1);
    size_t size = c_alloc_record_size(p);

    return size ? (const void *)(page + (a - page) / size * size) : NULL;
}

#else

void *c_alloc_record(size_t n)
{
    void *p = reclaim_calloc(1, n ? n : 1);
    CHECK(p != NULL, "a component record could not be allocated, and the refusal edge had nothing left to sell");
    return p;
}
void c_free_record(void *p) { free(p); }
int c_alloc_record_arena(uintptr_t *lo, uintptr_t *hi) { *lo = *hi = 0; return 0; }
size_t c_alloc_record_size(const void *p) { (void)p; return 0; }
const void *c_alloc_record_block(const void *p) { (void)p; return NULL; }

#endif

const JSRecordAllocator c_record_allocator = { c_alloc_record, c_free_record };
