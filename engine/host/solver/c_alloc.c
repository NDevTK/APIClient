/* The malloc family, replaced so the C heap's live bytes are a running total (solver/c_alloc.h). Every entry that
 * hands out or takes back a block is here, because a block allocated through an entry this file does not own and
 * freed through one it does would be subtracted without having been added. glibc supports replacing the family
 * from the executable, and its own internal callers then reach these; emscripten's dlmalloc exports the family as
 * weak aliases for the same purpose. Blocks the C library takes through the allocator's own names (glibc's internal
 * mmap, emscripten's `emscripten_builtin_*` callers) are paired within the library and stay outside the total. A
 * sanitizer owns malloc itself, so under one nothing is replaced. The replacement also serves small requests from
 * size classes over the allocator underneath (c_alloc.h), so malloc_usable_size is replaced with the family. */
#include <errno.h>
#include <malloc.h>
#include <stdint.h>
#include <unistd.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/c_alloc.h"
#include "quickjs.h"   /* JSRecordAllocator, which c_record_allocator is */
#include "solver/paged.h"   /* BUCKET_PAGE_BYTES: the block a composition at rest asks for */
#include "core/json_buf.h"  /* JSON_BUF_PAGE, the composition's block */

_Static_assert(JSON_BUF_PAGE == BUCKET_PAGE_BYTES, "a JSON buffer's chunk is not the page c_alloc_probe_pages "
               "holds for it");
#include "solver/static_guard.h"   /* static_guard_record_open: a fresh record is its creator's */
#include "solver/reclaim.h"   /* a record the platform refuses asks the refusal edge first */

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
    out->class_free = 0;   /* the sanitizer owns malloc, so no size class holds anything here */
}

void c_alloc_span_open(void) { }
int c_alloc_span_measured(void) { return 0; }
size_t c_alloc_block_watch_open(void) { return 0; }
size_t c_alloc_block_watch_take(size_t outer) { (void)outer; return 0; }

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

/* The open block watches (c_alloc.h): how many stand, and the largest request any entry was asked since the
   innermost opened. Engine thread only, as the span. */
static int    g_block_watches;
static size_t g_block_max;

/* A request of `n` bytes was asked of the family, whatever its answer. */
static void c_alloc_block_seen(size_t n)
{
    if (g_block_watches && n > g_block_max) g_block_max = n;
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

/* The chunk the allocator underneath holds for its block `p`, read from the size word before the block less its
   flag bits: both allocators keep it there for an in-use chunk (glibc's mchunk_size, dlmalloc's head), and the
   chunk is the block's usable size plus that word. Read rather than asked, because malloc_usable_size is this
   file's and answers for slots too. */
static size_t c_alloc_chunk(const void *p)
{
#if !defined(__EMSCRIPTEN__)
    DCHECK(!c_alloc_mmapped(p), "glibc handed out a chunk mapped on its own although c_alloc_configure turned "
                                "mmapped chunks off, so the native heap no longer measures the shipped build's");
#endif
    return ((const size_t *)p)[-1] & ~(size_t)7;
}

/* The size classes (c_alloc.h). A slab is one block of the allocator underneath: a header, then C_SLAB_SLOTS bytes
   of one class's slots. One slab size for every class, so a released slab's chunk is the exact fit of the next
   slab whichever class asks; 256 KiB of slots gives the largest class eight slots. The classes are 16 bytes apart
   up to 256 and eight to a doubling above, so a slot rounds its request up by at most 15 bytes or an eighth, near
   what a dlmalloc chunk's header and alignment cost. */
#define C_CLASS_MAX    ((size_t)32768)
#define C_PAGE_BYTES   BUCKET_PAGE_BYTES   /* the block a composition at rest asks for */
#define C_CLASSES      72
#define C_SLAB_HDR     ((size_t)64)
#define C_SLAB_SLOTS   ((size_t)256 << 10)
#define C_SLAB_BYTES   (C_SLAB_HDR + C_SLAB_SLOTS)
/* The slab map: per 64 KiB granule of the address space, the slabs overlapping it, in leaves of a GiB of address
   allocated from the allocator underneath when a slab first lands in one. A slab is longer than a granule, so at
   most one slab starts inside a granule and at most two overlap it. */
#define C_GRANULE_SHIFT 16
#define C_LEAF_SHIFT    14
#define C_ADDR_BITS     48

typedef struct CSlab {
    struct CSlab *prev, *next;   /* its class's list of slabs with a free slot */
    void    *free;               /* its freed slots, linked through their first word */
    uint8_t *fresh, *end;        /* its next slot never handed out, and one past its last slot */
    uint32_t live;               /* its slots handed out */
    uint16_t cls;
    uint8_t  listed;             /* on its class's list: it has a free slot */
} CSlab;
_Static_assert(sizeof(CSlab) <= C_SLAB_HDR && C_SLAB_HDR % 16 == 0, "a slab's header overruns its first slot");

typedef struct CClass {
    CSlab *head, *tail;   /* the slabs with a free slot; a request takes the head's */
    size_t free_slots;    /* slots no live block holds, over every slab of the class */
    size_t empty;         /* slabs of the class with no slot handed out */
} CClass;

typedef CSlab *CGranule[2];
static CClass    g_class[C_CLASSES];
static CGranule *g_map[(size_t)1 << (C_ADDR_BITS - C_GRANULE_SHIFT - C_LEAF_SHIFT)];
/* The bytes the classes hold from the allocator underneath (their slabs' and the map leaves' chunks) and the bytes
   of the slots handed out, which c_alloc_live counts; both under the class lock, as every slab and list is, since
   any entry of the family may run on a thread the runtime starts. */
static size_t g_class_held, g_class_live;
static char   g_class_lock;

static void c_class_lock(void) { while (__atomic_test_and_set(&g_class_lock, __ATOMIC_ACQUIRE)) { } }
static void c_class_unlock(void) { __atomic_clear(&g_class_lock, __ATOMIC_RELEASE); }

/* The class a request of `n` bytes, at most C_CLASS_MAX, is a slot of. */
static unsigned c_class_of(size_t n)
{
    unsigned k;
    size_t q;

    if (n <= 256) return n ? (unsigned)((n - 1) >> 4) : 0;
    k = 63u - (unsigned)__builtin_clzll((unsigned long long)(n - 1));   /* 2^k < n <= 2^(k+1) */
    q = (size_t)1 << (k - 3);
    return 16u + (k - 8u) * 8u + (unsigned)((n - ((size_t)1 << k) + q - 1) / q) - 1u;
}

/* The slot size of class `c`. */
static size_t c_class_size(unsigned c)
{
    unsigned k;

    if (c < 16) return (size_t)(c + 1) * 16;
    k = 8u + (c - 16u) / 8u;
    return ((size_t)1 << k) + (size_t)((c - 16u) % 8u + 1u) * ((size_t)1 << (k - 3));
}
_Static_assert(C_CLASS_MAX == ((size_t)1 << 14) + 8 * ((size_t)1 << 11) && C_CLASSES == 16 + (14 - 8 + 1) * 8,
               "the largest class is not C_CLASS_MAX, or the class count does not reach it");

/* The slab whose slots hold `p`, NULL for a block of the allocator underneath. Class lock held. */
static CSlab *c_slab_find(const void *p)
{
    uintptr_t a = (uintptr_t)p, g = a >> C_GRANULE_SHIFT;
    CGranule *leaf;

    if ((a >> C_ADDR_BITS) != 0 || !(leaf = g_map[g >> C_LEAF_SHIFT])) return NULL;
    for (int i = 0; i < 2; i++) {
        CSlab *s = leaf[g & (((uintptr_t)1 << C_LEAF_SHIFT) - 1)][i];
        if (s && a >= (uintptr_t)s && a < (uintptr_t)s + C_SLAB_BYTES) return s;
    }
    return NULL;
}

/* Enters slab `s` in, or with `s` NULL takes `old` out of, every granule `old` overlaps. Class lock held; the leaves
   exist (c_map_leaves). */
static void c_map_set(CSlab *old, CSlab *s)
{
    uintptr_t a = (uintptr_t)old;

    for (uintptr_t g = a >> C_GRANULE_SHIFT; g <= (a + C_SLAB_BYTES - 1) >> C_GRANULE_SHIFT; g++) {
        CSlab **e = g_map[g >> C_LEAF_SHIFT][g & (((uintptr_t)1 << C_LEAF_SHIFT) - 1)];
        int i = s ? (e[0] == NULL ? 0 : 1) : (e[0] == old ? 0 : 1);

        DCHECKF(e[i] == (s ? NULL : old), "slab map granule %#lx has no room for slab %p (it holds %p and %p) or "
                "lacks the slab leaving it — two slabs overlap, or one was entered twice",
                (unsigned long)g, (void *)old, (void *)e[0], (void *)e[1]);
        e[i] = s;
    }
}

/* Allocates the map leaves the slab at `s` lands in: 0 when the allocator underneath refuses one. Class lock held. */
static int c_map_leaves(const void *s)
{
    uintptr_t a = (uintptr_t)s;

    CHECKF(((a + C_SLAB_BYTES) >> C_ADDR_BITS) == 0, "a slab at %p lies past the slab map's %d-bit address space",
           s, C_ADDR_BITS);
    for (uintptr_t l = a >> (C_GRANULE_SHIFT + C_LEAF_SHIFT); l <= (a + C_SLAB_BYTES - 1) >> (C_GRANULE_SHIFT +
                                                                                             C_LEAF_SHIFT); l++) {
        if (g_map[l]) continue;
        if (!(g_map[l] = C_ALLOC_CALLOC((size_t)1 << C_LEAF_SHIFT, sizeof(CGranule)))) return 0;
        g_class_held += c_alloc_chunk(g_map[l]);
    }
    return 1;
}

static void c_list_unlink(CClass *k, CSlab *s)
{
    DCHECK(s->listed, "a slab was taken off its class's list while not on it");
    if (s->prev) s->prev->next = s->next; else k->head = s->next;
    if (s->next) s->next->prev = s->prev; else k->tail = s->prev;
    s->prev = s->next = NULL;
    s->listed = 0;
}

static void c_list_push(CClass *k, CSlab *s, int at_head)
{
    DCHECK(!s->listed, "a slab was put on its class's list twice");
    s->listed = 1;
    if (at_head) {
        s->prev = NULL;
        s->next = k->head;
        if (k->head) k->head->prev = s; else k->tail = s;
        k->head = s;
    } else {
        s->next = NULL;
        s->prev = k->tail;
        if (k->tail) k->tail->next = s; else k->head = s;
        k->tail = s;
    }
}

/* A fresh slab of class `c` from the allocator underneath, empty and on no list, or NULL with nothing changed when
   the allocator refuses it or a map leaf for it. Class lock held. */
static CSlab *c_slab_new(unsigned c)
{
    CSlab *s = C_ALLOC_MALLOC(C_SLAB_BYTES);
    size_t size = c_class_size(c);

    if (!s) return NULL;
    if (!c_map_leaves(s)) { C_ALLOC_FREE(s); return NULL; }
    c_map_set(s, s);
    memset(s, 0, sizeof *s);
    s->cls = (uint16_t)c;
    s->fresh = (uint8_t *)s + C_SLAB_HDR;
    s->end = s->fresh + C_SLAB_SLOTS / size * size;
    g_class[c].free_slots += C_SLAB_SLOTS / size;
    g_class[c].empty++;
    g_class_held += c_alloc_chunk(s);
    return s;
}

/* Gives the empty slab `s` back to the allocator underneath. Class lock held. */
static void c_slab_release(CSlab *s)
{
    CClass *k = &g_class[s->cls];

    DCHECKF(s->live == 0, "slab %p was released with %u slots still handed out", (void *)s, s->live);
    if (s->listed) c_list_unlink(k, s);
    c_map_set(s, NULL);
    k->free_slots -= C_SLAB_SLOTS / c_class_size(s->cls);
    k->empty--;
    g_class_held -= c_alloc_chunk(s);
    C_ALLOC_FREE(s);
}

/* Gives every empty slab of every class but `keep` back to the allocator underneath, for a request it refused:
   1 when there was one. Class lock held. */
static int c_class_drain(unsigned keep)
{
    int gave = 0;

    for (unsigned c = 0; c < C_CLASSES; c++) {
        CSlab *s, *next;

        if (c == keep || !g_class[c].empty) continue;
        for (s = g_class[c].head; s; s = next) {
            next = s->next;
            if (s->live == 0) { c_slab_release(s); gave = 1; }
        }
    }
    return gave;
}

/* A slot of class `c`: the head slab's freed slot, else its next fresh one, else a fresh slab's, the allocator
   underneath asked again after the other classes' empty slabs are given back when it refuses. NULL when it refuses
   again. Class lock held. */
static void *c_class_take(unsigned c)
{
    CClass *k = &g_class[c];
    CSlab *s = k->head;
    size_t size = c_class_size(c);
    uint8_t *p;

    if (!s) {
        if (!(s = c_slab_new(c)) && c_class_drain(c)) s = c_slab_new(c);
        if (!s) return NULL;
        c_list_push(k, s, 1);
    }
    if (s->free) {
        p = s->free;
        s->free = *(void **)p;
        DCHECKF(s->free == NULL || ((uint8_t *)s->free >= (uint8_t *)s + C_SLAB_HDR && (uint8_t *)s->free < s->fresh),
                "slab %p's free list leads to %p, outside its handed-out slots — a freed slot was written",
                (void *)s, s->free);
    } else {
        p = s->fresh;
        s->fresh += size;
    }
    if (s->live++ == 0) k->empty--;
    k->free_slots--;
    g_class_live += size;
    if (!s->free && s->fresh == s->end) c_list_unlink(k, s);
    return p;
}

/* Takes back slot `p` of slab `s`. A slab that gains a free slot joins its list's tail, so the head fills first; a
   slab left empty is given back to the allocator underneath when its class holds another empty slab, and otherwise
   waits at the tail for the class's next slab, so a class whose blocks come and go reuses one slab rather than
   carving and giving back one per cycle. Class lock held. */
static void c_class_give(CSlab *s, void *p)
{
    CClass *k = &g_class[s->cls];
    size_t size = c_class_size(s->cls);

    DCHECKF((uint8_t *)p >= (uint8_t *)s + C_SLAB_HDR && (uint8_t *)p < s->fresh &&
            ((size_t)((uint8_t *)p - ((uint8_t *)s + C_SLAB_HDR))) % size == 0 && s->live > 0,
            "%p was freed into slab %p (slots of %zu bytes, %u handed out) but is no slot it handed out", p,
            (void *)s, size, s->live);
    *(void **)p = s->free;
    s->free = p;
    s->live--;
    k->free_slots++;
    g_class_live -= size;
    if (!s->listed) c_list_push(k, s, 0);
    if (s->live == 0 && ++k->empty > 1) c_slab_release(s);
    else if (s->live == 0) { c_list_unlink(k, s); c_list_push(k, s, 0); }
}

/* The bytes block `p` occupies in c_alloc_live's unit: its slot, or its chunk of the allocator underneath. */
static size_t c_alloc_bytes(const void *p)
{
    CSlab *s;
    size_t b;

    c_class_lock();
    s = c_slab_find(p);
    b = s ? c_class_size(s->cls) : 0;
    c_class_unlock();
    return s ? b : c_alloc_chunk(p);
}

/* Counts block `p` of `bytes` (c_alloc_bytes) live; `p` NULL counts nothing. */
static void c_alloc_add(void *p, size_t bytes)
{
#if !defined(__EMSCRIPTEN__)
    if (g_first == 1) {
        size_t held;
        int slot;

        c_class_lock();
        held = g_class_held;
        slot = p && c_slab_find(p);
        c_class_unlock();
        g_first = 2;
        /* The first entry raised glibc's in-use bytes by its block when that is the allocator underneath's, by the
           slabs and leaves the classes took, and by the control block. */
        g_tcache_block = mallinfo2().uordblks - g_first_before - held - (p && !slot ? bytes : 0);
    }
#endif
    if (!p) return;
    __atomic_add_fetch(&g_heap_chunks, bytes, __ATOMIC_RELAXED);
    if (g_span_open) {
        size_t fp = c_alloc_footprint(), live = c_alloc_live();
        if (fp > g_span_peak) g_span_peak = fp;
        if (live > g_span_live_peak) g_span_live_peak = live;
    }
}

static void c_alloc_sub(size_t bytes)
{
    CHECK(__atomic_load_n(&g_heap_chunks, __ATOMIC_RELAXED) >= bytes,
          "the C heap's running total would fall below zero — a block freed here was handed out by an entry this "
          "file does not replace, so the total no longer describes the heap and RAM pressure reads it");
    __atomic_sub_fetch(&g_heap_chunks, bytes, __ATOMIC_RELAXED);
}

/* A block of `n` bytes, a slot when its class serves it, and the bytes it occupies in `*bytes`; NULL when the
   allocator underneath refuses, with the request it refused in `*asked` (a slab for a slot). */
static void *c_alloc_get(size_t n, size_t *bytes, size_t *asked)
{
    void *p;

    if (n <= C_CLASS_MAX) {
        unsigned c = c_class_of(n);

        c_class_lock();
        p = c_class_take(c);
        c_class_unlock();
        *bytes = c_class_size(c);
        *asked = C_SLAB_BYTES;
        return p;
    }
    p = C_ALLOC_MALLOC(n);
    if (!p) {
        int gave;

        c_class_lock();
        gave = c_class_drain(C_CLASSES);
        c_class_unlock();
        if (gave) p = C_ALLOC_MALLOC(n);
    }
    *bytes = p ? c_alloc_chunk(p) : 0;
    *asked = n;
    return p;
}

void *malloc(size_t n)
{
    size_t bytes, asked;
    void *p;

    C_ALLOC_ENTER();
    c_alloc_block_seen(n);
    p = c_alloc_get(n, &bytes, &asked);
    if (!p) c_alloc_span_refused(asked);
    c_alloc_add(p, bytes);
    return p;
}

void *calloc(size_t k, size_t n)
{
    size_t m, bytes, asked;
    void *p;

    C_ALLOC_ENTER();
    if (n && k > SIZE_MAX / n) { errno = ENOMEM; return NULL; }
    m = k * n;
    c_alloc_block_seen(m);
    if (m <= C_CLASS_MAX) {
        if ((p = c_alloc_get(m, &bytes, &asked))) memset(p, 0, m);
    } else {
        p = C_ALLOC_CALLOC(k, n);
        if (!p) {
            int gave;

            c_class_lock();
            gave = c_class_drain(C_CLASSES);
            c_class_unlock();
            if (gave) p = C_ALLOC_CALLOC(k, n);
        }
        bytes = p ? c_alloc_chunk(p) : 0;
        asked = m;
    }
    if (!p) c_alloc_span_refused(asked);
    c_alloc_add(p, bytes);
    return p;
}

void free(void *p)
{
    CSlab *s;

    if (!p) return;
    c_class_lock();
    s = c_slab_find(p);
    if (s) {
        size_t size = c_class_size(s->cls);

        c_class_give(s, p);
        c_class_unlock();
        c_alloc_sub(size);
        return;
    }
    c_class_unlock();
    c_alloc_sub(c_alloc_chunk(p));
    C_ALLOC_FREE(p);
}

size_t malloc_usable_size(void *p)
{
    CSlab *s;
    size_t b = 0;

    if (!p) return 0;
    c_class_lock();
    s = c_slab_find(p);
    if (s) b = c_class_size(s->cls);
    c_class_unlock();
    return s ? b : c_alloc_chunk(p) - sizeof(size_t);
}

void *realloc(void *p, size_t n)
{
    size_t old;
    int slot;
    void *q;

    if (!p) return malloc(n);
    if (n == 0) { free(p); return NULL; }
    c_alloc_block_seen(n);
    /* While the call is in flight both blocks may be held (a move), so an open span takes the footprint plus the
       new size as its peak first: exact for a move, an upper bound for an in-place resize. */
    if (g_span_open) {
        size_t fp = c_alloc_footprint() + n, live = c_alloc_live() + n;
        if (fp > g_span_peak) g_span_peak = fp;
        if (live > g_span_live_peak) g_span_live_peak = live;
    }
    c_class_lock();
    {
        CSlab *s = c_slab_find(p);

        slot = s != NULL;
        old = s ? c_class_size(s->cls) : 0;
        if (s && n <= C_CLASS_MAX && c_class_of(n) == s->cls) { c_class_unlock(); return p; }
    }
    c_class_unlock();
    if (!slot) old = c_alloc_chunk(p);
    /* A slot, or a request a class serves, moves: a class's block is a slot, and no slot grows into another. */
    if (slot || n <= C_CLASS_MAX) {
        size_t have = slot ? old : old - sizeof(size_t);

        if (!(q = malloc(n))) return NULL;   /* `p` stands, and malloc counted the refusal */
        memcpy(q, p, have < n ? have : n);
        free(p);
        return q;
    }
    c_alloc_sub(old);
    q = C_ALLOC_REALLOC(p, n);
    if (!q) {
        int gave;

        c_class_lock();
        gave = c_class_drain(C_CLASSES);
        c_class_unlock();
        if (gave) q = C_ALLOC_REALLOC(p, n);
    }
    /* A refused resize leaves `p` standing, so it is counted again. */
    if (q) c_alloc_add(q, c_alloc_chunk(q));
    else { c_alloc_span_refused(n); c_alloc_add(p, old); }
    return q;
}

void *reallocarray(void *p, size_t k, size_t n)
{
    if (n && k > SIZE_MAX / n) { errno = ENOMEM; return NULL; }
    return realloc(p, k * n);
}

/* An alignment malloc's own blocks meet is malloc's; a stricter one is the allocator underneath's block, since a
   slot is aligned only to its slab's base. */
void *memalign(size_t align, size_t n)
{
    void *p;

    if (align <= _Alignof(max_align_t)) return malloc(n);
    C_ALLOC_ENTER();
    c_alloc_block_seen(n);
    p = C_ALLOC_MEMALIGN(align, n);
    if (!p) {
        int gave;

        c_class_lock();
        gave = c_class_drain(C_CLASSES);
        c_class_unlock();
        if (gave) p = C_ALLOC_MEMALIGN(align, n);
    }
    if (!p) c_alloc_span_refused(n);
    c_alloc_add(p, p ? c_alloc_chunk(p) : 0);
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

    return rec ? rec : p ? c_alloc_bytes(p) : 0;
}

int c_alloc_span_measured(void) { return 1; }

int c_alloc_probe_pages(size_t n)
{
    const unsigned c = c_class_of(C_PAGE_BYTES);
    CClass *k = &g_class[c];

    DCHECK(c_class_size(c) == C_PAGE_BYTES, "the page is no class's slot size, so the probe's slots are not the "
                                            "blocks a composition at rest asks for");
    C_ALLOC_ENTER();
    c_class_lock();
    while (k->free_slots * C_PAGE_BYTES < n) {
        CSlab *s = c_slab_new(c);

        if (!s && c_class_drain(c)) s = c_slab_new(c);
        if (!s) { c_class_unlock(); return 0; }
        c_list_push(k, s, 0);
    }
    c_class_unlock();
    return 1;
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

size_t c_alloc_block_watch_open(void)
{
    size_t outer = g_block_max;

    g_block_watches++;
    g_block_max = 0;
    return outer;
}

size_t c_alloc_block_watch_take(size_t outer)
{
    size_t got = g_block_max;

    DCHECK(g_block_watches > 0, "a block watch was taken that was never opened");
    g_block_watches--;
    g_block_max = got > outer ? got : outer;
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
    c_class_lock();
    out->class_free = g_class_held - g_class_live;
    c_class_unlock();
#else
    struct mallinfo2 m = mallinfo2();
    const char *tun = getenv("GLIBC_TUNABLES");
    size_t held, slots;
    int exact = tun && strstr(tun, "glibc.malloc.tcache_count=0") != NULL;

    DCHECK(out != NULL, "the allocator census was asked to fill nothing");
    DCHECK(g_first == 2, "the allocator was asked for its census before anything was allocated through it");
    DCHECKF(rec <= heap, "the record arena's live bytes (%zu) exceed the C heap's running total (%zu), which counts "
            "them", rec, heap);
    heap -= rec;
    c_class_lock();
    held = g_class_held;
    slots = g_class_live;
    c_class_unlock();
    DCHECKF(slots <= heap, "the size classes' handed-out slots (%zu) exceed the C heap's running total of heap "
            "blocks (%zu), which counts them", slots, heap);
    out->class_free = held - slots;
    heap = heap - slots + held;   /* glibc holds the classes' slabs and map leaves in use, not their slots */
    DCHECKF(m.hblkhd == 0, "glibc holds %zu bytes in chunks mapped on their own although c_alloc_configure turned "
            "them off", m.hblkhd);
    DCHECKF(heap + g_tcache_block <= m.uordblks,
            "the C heap's running total of heap chunks with the size classes' free bytes (%zu) and glibc's "
            "tcache control block (%zu) exceed what glibc holds in use (%zu) — a block was counted twice, or "
            "freed without being taken off the total",
            heap, g_tcache_block, m.uordblks);
    DCHECKF(!exact || heap + g_tcache_block == m.uordblks,
            "with glibc's tcache off, the C heap's running total of heap chunks with the size classes' free bytes "
            "(%zu) and glibc's tcache control block (%zu) are not what glibc holds in use (%zu) — a block was "
            "handed out by an entry solver/c_alloc.c does not replace, or a second thread took a control block "
            "of its own",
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
static void    **g_rec_free[C_REC_CLASSES];      /* each class's freed blocks */
static size_t    g_rec_free_n[C_REC_CLASSES], g_rec_free_cap[C_REC_CLASSES];

static void c_rec_reserve(void)
{
    void *m = mmap(NULL, C_REC_RESERVE, PROT_NONE, MAP_SHARED | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
    CHECK(m != MAP_FAILED, "the component-record arena's address space could not be reserved");
    CHECK(((uintptr_t)m % C_REC_PAGE) == 0, "the component-record arena is not page-aligned");
    g_rec_base = m;
}

/* One block of class `*(size_t *)kp`, carving the class a fresh page when its own is full: NULL when the page
   table cannot grow or the kernel refuses the page writable (its mapping limits), with no state changed, so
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
    if (g_rec_free_n[k] == g_rec_free_cap[k]) {
        size_t cap = g_rec_free_cap[k] ? g_rec_free_cap[k] * 2 : 64;
        void **t = realloc(g_rec_free[k], cap * sizeof *t);
        CHECK(t != NULL, "the component-record arena's free list could not grow");
        g_rec_free[k] = t;
        g_rec_free_cap[k] = cap;
    }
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
