/* The sampling heap profiler — see heap_sampler.h. */
#include "solver/heap_sampler.h"

#include "check.h"

#if APICLIENT_DEV && !defined(__EMSCRIPTEN__) && defined(__linux__) && defined(__x86_64__)
#include <math.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/resource.h>

#define HS_FRAMES 12
#define HS_BLOCKS_CAP (1u << 18)   /* sampled live blocks, open addressing; rebuilt when tombstones crowd it */
#define HS_SITES_CAP (1u << 14)    /* distinct sites; site 0 collects the samples a full table cannot name */

typedef struct { uintptr_t p; uint32_t site; uint32_t mark; double w; } HsBlock;   /* p 0: empty, 1: tombstone */
typedef struct { uint64_t hash; uintptr_t frames[HS_FRAMES]; int n_frames; double live_w; long live_n;
                 double unnamed_w; long unnamed_n; } HsSite;

static double g_mean;              /* the sampling interval's mean in bytes; 0 when off */
static double g_until;             /* bytes left before the next sample point */
static uint64_t g_rng = 0x9e3779b97f4a7c15ULL;
static HsBlock *g_blocks;
static uint32_t g_blocks_live, g_blocks_tomb;
static HsSite *g_sites;
static uint32_t g_sites_n;
static uint32_t g_mark_serial, g_marking;
static uintptr_t g_stack_lo, g_stack_hi, g_base;
static __thread int t_main, t_in;
static char g_lock;
extern char __executable_start;
extern void *__libc_stack_end;

static void hs_lock(void) { while (__atomic_test_and_set(&g_lock, __ATOMIC_ACQUIRE)) { } }
static void hs_unlock(void) { __atomic_clear(&g_lock, __ATOMIC_RELEASE); }

static void *hs_map(size_t n)
{
    void *m = mmap(NULL, n, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);

    CHECK(m != MAP_FAILED, "heap sampler: the system refused its table's mapping");
    return m;
}

/* An exponential draw with the interval's mean, from a seeded xorshift64*. */
static double hs_draw(void)
{
    double u;

    g_rng ^= g_rng >> 12; g_rng ^= g_rng << 25; g_rng ^= g_rng >> 27;
    u = (double)((g_rng * 2685821657736338717ULL) >> 11) * (1.0 / 9007199254740992.0);
    return -log(1.0 - u) * g_mean;
}

__attribute__((constructor)) static void hs_configure(void)
{
    const char *e = getenv("APICLIENT_HEAP_SAMPLE");
    struct rlimit rl;
    size_t span;

    t_main = 1;
    if (!e || !*e || (g_mean = strtod(e, NULL)) <= 0) { g_mean = 0; return; }
    g_blocks = hs_map(sizeof *g_blocks * HS_BLOCKS_CAP);
    g_sites = hs_map(sizeof *g_sites * HS_SITES_CAP);
    g_sites_n = 1;   /* site 0: the overflow */
    g_base = (uintptr_t)&__executable_start;
    /* The main thread's stack: from where the kernel started it down by its limit, so a frame pointer outside it
       (a frame of code built without one) ends the walk rather than being read. */
    g_stack_hi = (uintptr_t)__libc_stack_end;
    CHECK(getrlimit(RLIMIT_STACK, &rl) == 0, "heap sampler: the stack limit could not be read");
    span = rl.rlim_cur == RLIM_INFINITY || rl.rlim_cur > (64u << 20) ? (64u << 20) : (size_t)rl.rlim_cur;
    g_stack_lo = g_stack_hi - span;
    g_until = hs_draw();
}

int heap_sampler_on(void) { return g_mean > 0; }

static uint32_t hs_slot(uintptr_t p) { return (uint32_t)((p >> 4) * 0x9e3779b97f4a7c15ULL >> 46) & (HS_BLOCKS_CAP - 1); }

/* The table with its tombstones dropped, in place through a scratch mapping. */
static void hs_rebuild(void)
{
    HsBlock *old = g_blocks;

    g_blocks = hs_map(sizeof *g_blocks * HS_BLOCKS_CAP);
    for (uint32_t i = 0; i < HS_BLOCKS_CAP; i++) {
        uint32_t j;

        if (old[i].p <= 1) continue;
        for (j = hs_slot(old[i].p); g_blocks[j].p; j = (j + 1) & (HS_BLOCKS_CAP - 1)) { }
        g_blocks[j] = old[i];
    }
    g_blocks_tomb = 0;
    munmap(old, sizeof *old * HS_BLOCKS_CAP);
}

static HsBlock *hs_find(uintptr_t p)
{
    for (uint32_t j = hs_slot(p); g_blocks[j].p; j = (j + 1) & (HS_BLOCKS_CAP - 1))
        if (g_blocks[j].p == p) return &g_blocks[j];
    return NULL;
}

static uint32_t hs_site(const uintptr_t *frames, int n)
{
    uint64_t h = 14695981039346656037ULL;
    uint32_t i, m = HS_SITES_CAP - 1;

    for (int k = 0; k < n; k++) { h ^= frames[k]; h *= 1099511628211ULL; }
    for (i = (uint32_t)(h >> 40) & m; i && g_sites[i].hash; i = (i + 1) & m)
        if (g_sites[i].hash == h && g_sites[i].n_frames == n && !memcmp(g_sites[i].frames, frames, sizeof *frames * (size_t)n))
            return i;
    if (i == 0 || g_sites_n * 4 >= HS_SITES_CAP * 3) return 0;
    g_sites[i].hash = h;
    g_sites[i].n_frames = n;
    memcpy(g_sites[i].frames, frames, sizeof *frames * (size_t)n);
    g_sites_n++;
    return i;
}

void heap_sampler_alloc(void *p, size_t chunk)
{
    uintptr_t frames[HS_FRAMES], *fp;
    int n = 0;
    double prob, w;
    uint32_t j, site;

    if (g_mean <= 0 || !t_main || t_in || !p) return;
    g_until -= (double)chunk;
    if (g_until > 0) return;
    while (g_until <= 0) g_until += hs_draw();
    t_in = 1;
    for (fp = __builtin_frame_address(0); n < HS_FRAMES; n++) {
        uintptr_t *next;

        if ((uintptr_t)fp < g_stack_lo || (uintptr_t)fp + 2 * sizeof *fp > g_stack_hi || ((uintptr_t)fp & 7)) break;
        frames[n] = fp[1] - g_base;
        next = (uintptr_t *)fp[0];
        if (next <= fp) { n++; break; }
        fp = next;
    }
    prob = 1.0 - exp(-(double)chunk / g_mean);
    w = (double)chunk / prob;
    hs_lock();
    if ((g_blocks_live + g_blocks_tomb + 1) * 4 > HS_BLOCKS_CAP * 3) hs_rebuild();
    if ((g_blocks_live + 1) * 4 <= HS_BLOCKS_CAP * 3) {
        site = hs_site(frames, n);
        for (j = hs_slot((uintptr_t)p); g_blocks[j].p > 1; j = (j + 1) & (HS_BLOCKS_CAP - 1)) { }
        if (g_blocks[j].p == 1) g_blocks_tomb--;
        g_blocks[j] = (HsBlock){ (uintptr_t)p, site, 0, w };
        g_blocks_live++;
        g_sites[site].live_w += w;
        g_sites[site].live_n++;
    }
    hs_unlock();
    t_in = 0;
}

void heap_sampler_free(void *p)
{
    HsBlock *b;

    if (g_mean <= 0 || !p) return;
    hs_lock();
    b = hs_find((uintptr_t)p);
    if (b) {
        g_sites[b->site].live_w -= b->w;
        g_sites[b->site].live_n--;
        b->p = 1;
        g_blocks_live--;
        g_blocks_tomb++;
    }
    hs_unlock();
}

void heap_sampler_named(const void *p)
{
    HsBlock *b;

    if (!g_marking || !p) return;
    hs_lock();
    b = hs_find((uintptr_t)p);
    if (b) b->mark = g_mark_serial;
    hs_unlock();
}

void heap_sampler_mark_begin(void)
{
    if (g_mean <= 0) return;
    DCHECK(!g_marking, "the owner census's walk was bracketed twice");
    g_mark_serial++;
    g_marking = 1;
}

void heap_sampler_mark_end(void)
{
    if (g_mean <= 0) return;
    DCHECK(g_marking, "the owner census's walk was closed without being opened");
    g_marking = 0;
}

void heap_sampler_print(FILE *out, int top)
{
    double live = 0, unnamed = 0;
    uint32_t pick[64];
    int n_pick = 0;

    DCHECK(top > 0 && top <= 64, "the heap sampler was asked for a number of sites it does not print");
    if (g_mean <= 0) { fprintf(out, "\"meanBytes\":0"); return; }
    hs_lock();
    for (uint32_t i = 0; i < HS_SITES_CAP; i++) {
        g_sites[i].unnamed_w = 0;
        g_sites[i].unnamed_n = 0;
    }
    for (uint32_t j = 0; j < HS_BLOCKS_CAP; j++) {
        const HsBlock *b = &g_blocks[j];

        if (b->p <= 1) continue;
        live += b->w;
        if (b->mark == g_mark_serial) continue;
        unnamed += b->w;
        g_sites[b->site].unnamed_w += b->w;
        g_sites[b->site].unnamed_n++;
    }
    for (int k = 0; k < top; k++) {
        uint32_t best = UINT32_MAX;

        for (uint32_t i = 0; i < HS_SITES_CAP; i++) {
            int taken = 0;

            if (g_sites[i].unnamed_n == 0) continue;
            for (int q = 0; q < n_pick; q++) taken |= pick[q] == i;
            if (!taken && (best == UINT32_MAX || g_sites[i].unnamed_w > g_sites[best].unnamed_w)) best = i;
        }
        if (best == UINT32_MAX) break;
        pick[n_pick++] = best;
    }
    fprintf(out, "\"meanBytes\":%.0f,\"markSerial\":%u,\"sampledLive\":%u,\"sites\":%u,\"estLiveKiB\":%.0f,"
                 "\"estUnnamedKiB\":%.0f,\"top\":[", g_mean, g_mark_serial, g_blocks_live, g_sites_n,
            live / 1024, unnamed / 1024);
    for (int q = 0; q < n_pick; q++) {
        const HsSite *s = &g_sites[pick[q]];

        fprintf(out, "%s{\"unnamedKiB\":%.0f,\"unnamedBlocks\":%ld,\"liveKiB\":%.0f,\"liveBlocks\":%ld,\"frames\":[",
                q ? "," : "", s->unnamed_w / 1024, s->unnamed_n, s->live_w / 1024, s->live_n);
        for (int k = 0; k < s->n_frames; k++) fprintf(out, "%s\"0x%lx\"", k ? "," : "", (unsigned long)s->frames[k]);
        fprintf(out, "]}");
    }
    fprintf(out, "]");
    hs_unlock();
}

#else

int  heap_sampler_on(void) { return 0; }
void heap_sampler_alloc(void *p, size_t chunk) { (void)p; (void)chunk; }
void heap_sampler_free(void *p) { (void)p; }
void heap_sampler_named(const void *p) { (void)p; }
void heap_sampler_mark_begin(void) { }
void heap_sampler_mark_end(void) { }
void heap_sampler_print(FILE *out, int top) { (void)top; fprintf(out, "\"meanBytes\":0"); }

#endif
