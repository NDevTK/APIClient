/* The memory this instance may hold (solver/ram_limit.h). */
#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>

#include "check.h"
#include "solver/ram_limit.h"

#if defined(__EMSCRIPTEN__)
#include <emscripten.h>
#include <emscripten/heap.h>
#else
#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <unistd.h>
#endif

const char *ram_limit_source_json(RamLimitSource source)
{
    switch (source) {
    case RAM_LIMIT_NONE:          return "{\"none\":1}";
    case RAM_LIMIT_WASM_HEAP_MAX: return "{\"wasm-heap-max\":1}";
    case RAM_LIMIT_RLIMIT_AS:     return "{\"rlimit-as\":1}";
    case RAM_LIMIT_MEMCG:         return "{\"memcg\":1}";
    case RAM_LIMIT_GROWTH_REFUSED: return "{\"growth-refused\":1}";
    case RAM_LIMIT_PLATFORM_ROOM: return "{\"platform-room\":1}";
    case RAM_LIMIT_RLIMIT_DATA:   return "{\"rlimit-data\":1}";
    }
    DFAIL("a RAM limit source this file does not enumerate was asked for its census arm");
    return "{\"none\":1}";
}

/* What the platform had granted at its last refusal of growth the stated ceiling allowed (ram_limit_refused), in
   rl_granted's unit, 0 before the first. */
static uint64_t g_rl_refused_at;

/* What the platform has granted now, in the unit its refusal of growth below the stated ceiling is read in: the
   wasm build's linear memory, or natively the private writable mappings (statm's data), which RLIMIT_DATA counts,
   since a refusal RLIMIT_AS explains is no reading. Whether the stated ceiling explains a refusal of `request`. */
static uint64_t rl_granted(void);
static bool rl_ceiling_explains(uint64_t request);

/* What is asked of the host for `request` bytes where the instance holds `now`: a sixteenth of that beside them, so one that
   grows by small pieces asks a few times over its life and not at each. */
static uint64_t rl_want_bytes(uint64_t request, uint64_t now) { return request + now / 16; }

void ram_limit_refused(uint64_t request)
{
    if (!rl_ceiling_explains(request)) g_rl_refused_at = rl_granted();
}

/* The stated limit `out` lowered to the refusal reading when that leaves the heap less room, with `granted` what
   rl_granted answers now and `nonheap` the part of it no heap block uses. The platform has granted `granted` since
   the refusal, so the reading is at least that. */
static void rl_refused_bound(RamLimit *out, uint64_t granted, uint64_t nonheap)
{
    uint64_t at = granted > g_rl_refused_at ? granted : g_rl_refused_at;

    if (g_rl_refused_at == 0) return;
    CHECK(nonheap < at, "the platform refused to grow an address space its non-heap part already fills, so no heap "
                        "block could be allocated");
    if (out->source != RAM_LIMIT_NONE && at - nonheap >= out->bytes - out->nonheap) return;
    out->source = RAM_LIMIT_GROWTH_REFUSED;
    out->bytes = at;
    out->nonheap = nonheap;
}

#if defined(__EMSCRIPTEN__)

/* The bytes the platform would still commit beside everything this process holds, at most `cap`, as the host
   measures them now (ram_limit_platform_room_state), or minus a lower bound on them when they are more than the
   host's probe can say. */
EM_JS(double, rl_platform_room_js, (double cap), { return Module.platformRoom(cap); });
EM_JS(int, rl_platform_room_stated, (void), { return typeof Module.platformRoom === "function"; });
/* The room above, once the host made what it can of `bytes` more. */
EM_JS(void, rl_room_want_js, (double bytes), { Module.platformRoomWant(bytes); });

/* Whether the host measures the room, and its last reading: the heap size it was taken at and the room then, with
   `g_rl_room_known` false for a room above what the probe can say, which bounds nothing below the maximum, and
   `g_rl_room` then the bound the probe could say. */
static bool g_rl_room_on, g_rl_room_known;
static uint64_t g_rl_room_heap, g_rl_room;

void ram_limit_platform_room_state(void)
{
    CHECK(rl_platform_room_stated(), "a host stated that it measures the platform's room and its realm states no "
                                     "Module.platformRoom to measure it with");
    g_rl_room_on = true;
}

/* The heap size the platform would grant now, at most `max`, with `now` the heap's size: read again once the heap
   has outgrown the last reading's sixteenth of its room, since the heap's own growth is the part of the room's
   fall this file sees. A heap that grew by `d` since a reading has `d` less room, so the size it may reach is
   unchanged in between. */
static uint64_t rl_platform_ceiling(uint64_t now, uint64_t max)
{
    DCHECKF(now >= g_rl_room_heap && now <= max, "the heap is %llu bytes, below the %llu of the last room reading or "
            "above its maximum %llu — linear memory only grows, and never past its maximum",
            (unsigned long long)now, (unsigned long long)g_rl_room_heap, (unsigned long long)max);
    if (g_rl_room_heap == 0 || now - g_rl_room_heap >= g_rl_room / 16) {
        double room = rl_platform_room_js((double)(max - now));

        CHECKF(fabs(room) <= (double)(max - now) && room == trunc(room),
               "the host measured %.0f bytes of the platform's room, outside the %llu it was asked for either way",
               room, (unsigned long long)(max - now));
        g_rl_room_known = room >= 0;
        g_rl_room_heap = now;
        g_rl_room = (uint64_t)fabs(room);
    }
    return g_rl_room_known ? g_rl_room_heap + g_rl_room : max;
}

void ram_limit_want(uint64_t request)
{
    const uint64_t now = (uint64_t)emscripten_get_heap_size();

    if (!g_rl_room_on || rl_ceiling_explains(request)) return;   /* more than its memory may ever hold */
    rl_room_want_js((double)rl_want_bytes(request, now));
    g_rl_refused_at = 0;   /* the refusal was of another room */
    g_rl_room_heap = 0;    /* read again */
}

void ram_limit_want_host(void (*ask)(uint64_t bytes))
{
    (void)ask;
    DFAIL("a native host's ask for room was stated in the wasm build, whose host states Module.platformRoomWant");
}

void ram_limit_read(RamLimit *out, uint64_t heap_footprint)
{
    extern unsigned char __heap_base;
    uint64_t max = (uint64_t)emscripten_get_heap_max();

    (void)heap_footprint;
    out->source = RAM_LIMIT_WASM_HEAP_MAX;
    out->bytes = max;
    if (g_rl_room_on) {
        uint64_t grant = rl_platform_ceiling((uint64_t)emscripten_get_heap_size(), max);

        if (grant < max) {
            out->source = RAM_LIMIT_PLATFORM_ROOM;
            out->bytes = grant;
        }
    }
    out->nonheap = (uint64_t)(uintptr_t)&__heap_base;
    out->ceiling = out->bytes;
    CHECK(out->nonheap < out->bytes,
          "the instance's static data and stack already fill its linear memory, so no heap block could be allocated");
    rl_refused_bound(out, rl_granted(), out->nonheap);
}

static uint64_t rl_granted(void)
{
    return (uint64_t)emscripten_get_heap_size();
}

static bool rl_ceiling_explains(uint64_t request)
{
    uint64_t now = rl_granted(), max = (uint64_t)emscripten_get_heap_max();

    return now > max || request > max - now;
}

uint64_t ram_limit_host_ceiling(uint64_t bytes)
{
    (void)bytes;
    return 0;
}

void ram_sizes_read(RamSizes *out)
{
    uint64_t now = (uint64_t)emscripten_get_heap_size(), max = (uint64_t)emscripten_get_heap_max();

    /* The last room reading, not a new one: this is read at the floor, between two of its probes. */
    if (g_rl_room_on && g_rl_room_known && g_rl_room_heap + g_rl_room < max) max = g_rl_room_heap + g_rl_room;

    out->mapped = out->resident = now;
    out->untouched = 0;
    out->room = max > now ? max - now : 0;
    out->ceiling = max;
}

#else

#if defined(__SANITIZE_ADDRESS__) || defined(__SANITIZE_THREAD__)
#define RL_SANITIZED 1
#elif defined(__has_feature)
#if __has_feature(address_sanitizer) || __has_feature(memory_sanitizer) || __has_feature(thread_sanitizer) || \
    __has_feature(leak_sanitizer)
#define RL_SANITIZED 1
#endif
#endif

/* `dir`/`file` (or `file` alone when `dir` is NULL) read whole into `buf`, NUL-terminated, false when it does not
   exist. These reads run at the RAM floor, where the allocator refuses, so they allocate nothing: no stdio. */
static bool rl_read_file(const char *dir, const char *file, char *buf, size_t cap)
{
    char fn[1200];
    size_t n = 0;
    int fd;

    snprintf(fn, sizeof fn, "%s%s%s", dir ? dir : "", dir ? "/" : "", file);
    if ((fd = open(fn, O_RDONLY | O_CLOEXEC)) < 0) return false;
    for (;;) {
        ssize_t r = read(fd, buf + n, cap - 1 - n);

        if (r < 0 && errno == EINTR) continue;
        CHECKF(r >= 0, "the native host could not read %s (errno %d), which its RAM limit is read from", fn, errno);
        if (r == 0) break;
        n += (size_t)r;
        CHECKF(n < cap - 1, "%s is longer than the %zu bytes ram_limit.c reads it into", fn, cap);
    }
    close(fd);
    buf[n] = '\0';
    return true;
}

/* The memory cgroups on this process's path, innermost first: each directory and whether it is cgroup v2's
   unified hierarchy. Read once per process from /proc/self/cgroup, since a process stays in its cgroup. A level
   whose files do not exist (a hybrid mount's unified root, which has no memory controller) states no limit. */
#define RL_LEVELS_MAX 32
static struct { char dir[1100]; bool v2; } g_rl_levels[RL_LEVELS_MAX];
static int g_rl_n = -1;

static void rl_levels_read(void)
{
    char text[8192], *save = NULL;

    g_rl_n = 0;
    if (!rl_read_file(NULL, "/proc/self/cgroup", text, sizeof text)) return;
    for (char *line = strtok_r(text, "\n", &save); line; line = strtok_r(NULL, "\n", &save)) {
        char *c1 = strchr(line, ':'), *c2 = c1 ? strchr(c1 + 1, ':') : NULL;
        const char *root;
        bool v2;

        if (!c2) continue;
        *c2 = '\0';
        if (strcmp(c1 + 1, "") == 0) { root = "/sys/fs/cgroup"; v2 = true; }
        else if (strstr(c1 + 1, "memory")) { root = "/sys/fs/cgroup/memory"; v2 = false; }
        else continue;
        for (char *path = c2 + 1;;) {
            CHECK(g_rl_n < RL_LEVELS_MAX, "this process's cgroup path is deeper than the levels ram_limit.c holds");
            snprintf(g_rl_levels[g_rl_n].dir, sizeof g_rl_levels[g_rl_n].dir, "%s%s", root,
                     strcmp(path, "/") == 0 ? "" : path);
            g_rl_levels[g_rl_n++].v2 = v2;
            char *slash = strrchr(path, '/');
            if (!slash || slash == path) { if (path[0] && path[1]) { path[1] = '\0'; continue; } break; }
            *slash = '\0';
        }
    }
}

/* The first unsigned number in `dir`/`file`, or false when the file is absent or states none (v2's "max"). */
static bool rl_read_u64(const char *dir, const char *file, uint64_t *out)
{
    char text[64], *end;
    unsigned long long v;

    if (!rl_read_file(dir, file, text, sizeof text)) return false;
    v = strtoull(text, &end, 10);
    if (end == text) return false;
    *out = v;
    return true;
}

/* The value of `key` in a memory.stat's text, 0 when the key is absent (a hierarchy that keeps no such count). */
static uint64_t rl_stat_key(const char *stat, const char *key)
{
    size_t kn = strlen(key);

    for (const char *line = stat; *line; ) {
        const char *nl = strchr(line, '\n');

        if (strncmp(line, key, kn) == 0 && line[kn] == ' ') return strtoull(line + kn + 1, NULL, 10);
        if (!nl) break;
        line = nl + 1;
    }
    return 0;
}

/* The least headroom over every level that states a limit: the limit less what the level is charged and would
   not reclaim first. That is its usage less its file cache, both hierarchical, except the shared memory the
   cache counts (tmpfs and shmem, which only swap could take) and the dirty and writeback pages, which reclaim
   cannot take before they are written back. The active list is reclaimed too: the kernel deactivates its pages
   before it kills. False when no level states one. */
static bool rl_cgroup_headroom(uint64_t *out)
{
    bool any = false;
    int i;

    if (g_rl_n < 0) rl_levels_read();
    for (i = 0; i < g_rl_n; i++) {
        const char *d = g_rl_levels[i].dir;
        bool v2 = g_rl_levels[i].v2;
        char stat[16384];
        uint64_t limit, usage, cache = 0, kept = 0, charged, room;

        if (!rl_read_u64(d, v2 ? "memory.max" : "memory.limit_in_bytes", &limit)) continue;
        CHECK(rl_read_u64(d, v2 ? "memory.current" : "memory.usage_in_bytes", &usage),
              "a memory cgroup states a limit and no usage, so its headroom cannot be read");
        if (rl_read_file(d, "memory.stat", stat, sizeof stat)) {
            cache = rl_stat_key(stat, v2 ? "file" : "total_cache");
            kept = v2 ? rl_stat_key(stat, "shmem") + rl_stat_key(stat, "file_dirty") +
                            rl_stat_key(stat, "file_writeback")
                      : rl_stat_key(stat, "total_shmem") + rl_stat_key(stat, "total_dirty") +
                            rl_stat_key(stat, "total_writeback");
        }
        cache = cache > kept ? cache - kept : 0;
        charged = usage > cache ? usage - cache : 0;
        room = limit > charged ? limit - charged : 0;
        if (!any || room < *out) *out = room;
        any = true;
    }
    return any;
}

/* The bytes of one page-table entry, which maps a page: the leaf entry of x86-64's and AArch64's tables. */
#define RL_PTE_BYTES 8u

/* /proc/self/statm's fields this file reads, in bytes: the mapped size, the resident size, its file-backed part,
   and the private writable mappings plus stack (fields 0, 1, 2 and 5). */
typedef struct { uint64_t mapped, resident, shared, data; } RlStatm;

static void rl_statm(RlStatm *out)
{
    char text[256];
    unsigned long f[6];
    uint64_t page = (uint64_t)sysconf(_SC_PAGESIZE);

    CHECK(rl_read_file(NULL, "/proc/self/statm", text, sizeof text) &&
          sscanf(text, "%lu %lu %lu %lu %lu %lu", &f[0], &f[1], &f[2], &f[3], &f[4], &f[5]) == 6,
          "the native host could not read its sizes from /proc/self/statm, which RAM pressure's limit subtracts");
    out->mapped = f[0] * page;
    out->resident = f[1] * page;
    out->shared = f[2] * page;
    out->data = f[5] * page;
}

void ram_sizes_read(RamSizes *out)
{
    struct rlimit rl;
    RlStatm sm;
    uint64_t anon;

    CHECK(getrlimit(RLIMIT_AS, &rl) == 0, "the native host could not read its address-space limit");
    rl_statm(&sm);
    anon = sm.resident - sm.shared;
    out->mapped = sm.mapped;
    out->resident = sm.resident;
    out->untouched = sm.data > anon ? sm.data - anon : 0;
    if (!rl_cgroup_headroom(&out->room)) out->room = UINT64_MAX;
    out->ceiling = rl.rlim_cur == RLIM_INFINITY ? 0 : (uint64_t)rl.rlim_cur;
}

/* The soft RLIMIT_AS the process stood under at the first read, before this file armed one: its host's own
   ceiling (test_forced.c's native_ceiling_arm) or none, or what the host stated since (ram_limit_host_ceiling). */
static bool g_rl_as_read;
static rlim_t g_rl_as_given;

void ram_limit_platform_room_state(void)
{
    DFAIL("a native host stated the WASM renderer's measure of the platform's room — the native limit is read from "
          "its address-space limit and memory cgroups");
}

static void (*g_rl_want)(uint64_t bytes);

void ram_limit_want_host(void (*ask)(uint64_t bytes))
{
    CHECK(ask != NULL && g_rl_want == NULL, "a native host stated its ask for room twice, or stated none");
    g_rl_want = ask;
}

void ram_limit_want(uint64_t request)
{
    if (g_rl_want == NULL) return;
    g_rl_want(rl_want_bytes(request, rl_granted()));
    g_rl_refused_at = 0;   /* the refusal was of another room */
}

uint64_t ram_limit_host_ceiling(uint64_t bytes)
{
    struct rlimit rl;
    rlim_t was;

    CHECK(getrlimit(RLIMIT_AS, &rl) == 0, "the native host could not read its address-space limit");
    was = g_rl_as_read ? g_rl_as_given : rl.rlim_cur;
    g_rl_as_read = true;
    g_rl_as_given = bytes ? (rlim_t)bytes : RLIM_INFINITY;
    rl.rlim_cur = g_rl_as_given;
    CHECK(setrlimit(RLIMIT_AS, &rl) == 0, "the native host could not set the address-space limit its host stated");
    return was == RLIM_INFINITY ? 0 : (uint64_t)was;
}

void ram_limit_read(RamLimit *out, uint64_t heap_footprint)
{
    struct rlimit rl;
    RlStatm sm;
    uint64_t room;

    CHECK(getrlimit(RLIMIT_AS, &rl) == 0, "the native host could not read its address-space limit");
    if (!g_rl_as_read) {
        g_rl_as_read = true;
        g_rl_as_given = rl.rlim_cur;
    }
    rl_statm(&sm);
    out->source = RAM_LIMIT_NONE;
    out->bytes = 0;
    out->nonheap = 0;
    out->ceiling = g_rl_as_given == RLIM_INFINITY ? 0 : (uint64_t)g_rl_as_given;
    if (g_rl_as_given != RLIM_INFINITY) {
        DCHECKF(sm.mapped >= heap_footprint, "the process maps %llu bytes and its allocator's footprint is %llu — "
                "the footprint is the break's extent plus mmapped chunks, all of them mapped",
                (unsigned long long)sm.mapped, (unsigned long long)heap_footprint);
        out->source = RAM_LIMIT_RLIMIT_AS;
        out->bytes = (uint64_t)g_rl_as_given;
        out->nonheap = sm.mapped - heap_footprint;
        CHECK(out->nonheap < out->bytes,
              "the process's non-heap mappings already fill its address-space limit, so no heap block could be "
              "allocated");
    }
    CHECK(getrlimit(RLIMIT_DATA, &rl) == 0, "the native host could not read its data-segment limit");
    if (rl.rlim_cur != RLIM_INFINITY) {
        /* The private writable mappings outside the heap's footprint, which RLIMIT_DATA counts beside it. */
        uint64_t nonheap = sm.data > heap_footprint ? sm.data - heap_footprint : 0;

        CHECK(nonheap < (uint64_t)rl.rlim_cur, "the process's private writable mappings outside its heap already "
                                               "fill its data-segment limit, so no heap block could be allocated");
        if (out->source == RAM_LIMIT_NONE || (uint64_t)rl.rlim_cur - nonheap < out->bytes - out->nonheap) {
            out->source = RAM_LIMIT_RLIMIT_DATA;
            out->bytes = (uint64_t)rl.rlim_cur;
            out->nonheap = nonheap;
        }
    }
    CHECK(getrlimit(RLIMIT_AS, &rl) == 0, "the native host could not read its address-space limit");
    if (rl_cgroup_headroom(&room)) {
        /* The resident bytes outside the heap's footprint; none while part of the footprint is not yet resident,
           since then the resident size cannot be split and the footprint is charged as if it were. */
        uint64_t nonheap = sm.resident > heap_footprint ? sm.resident - heap_footprint : 0;

        /* The cgroup binds when it leaves the heap less room than the address space does. */
        if (out->source == RAM_LIMIT_NONE || sm.resident + room - nonheap < out->bytes - out->nonheap) {
            out->source = RAM_LIMIT_MEMCG;
            out->bytes = sm.resident + room;
            out->nonheap = nonheap;
        }
#if !defined(RL_SANITIZED)
        {
            /* The kernel refuses a mapping past the address-space ceiling, which the refusal edge sees, and kills
               past the cgroup's limit, which nothing sees. So the ceiling is lowered to what the cgroup leaves:
               the address space mapped now plus the headroom, less the anonymous mappings not yet resident, which
               are charged when first touched. A page newly charged to this process is then one newly mapped. A
               touched page is charged with its page-table entry too (the page-table pages are the cgroup's kernel
               memory), so the headroom pays for RL_PTE_BYTES more per page than the page. */
            uint64_t anon = sm.resident - sm.shared, untouched = sm.data > anon ? sm.data - anon : 0;
            uint64_t page = (uint64_t)sysconf(_SC_PAGESIZE), paid = room / (page + RL_PTE_BYTES) * page;
            uint64_t ceiling = sm.mapped + (paid > untouched ? paid - untouched : 0);

            if (out->ceiling == 0 || ceiling < out->ceiling) {
                rl.rlim_cur = (rlim_t)ceiling;
                out->ceiling = ceiling;
            } else {
                rl.rlim_cur = g_rl_as_given;
            }
            CHECK(setrlimit(RLIMIT_AS, &rl) == 0,
                  "the native host could not set its address-space limit to what its memory cgroup leaves");
        }
#endif
    }
    rl_refused_bound(out, sm.data, sm.data > heap_footprint ? sm.data - heap_footprint : 0);
}

static uint64_t rl_granted(void)
{
    RlStatm sm;

    rl_statm(&sm);
    return sm.data;
}

static bool rl_ceiling_explains(uint64_t request)
{
    RamSizes z;

    ram_sizes_read(&z);
    return z.ceiling != 0 && (z.mapped > z.ceiling || request > z.ceiling - z.mapped);
}

#endif
