/* The browser statics' write guard — see static_guard.h. */
#include "solver/static_guard.h"
#include "solver/c_alloc.h"   /* the component-record arena, guarded beside the statics */
#include "check.h"

#if APICLIENT_DEV && !defined(__EMSCRIPTEN__) && defined(__linux__) && defined(__x86_64__)
#include <elf.h>
#include <execinfo.h>
#include <fcntl.h>
#include <link.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <ucontext.h>
#include <unistd.h>

/* The link's bounds (engine/build.mjs's native dev linker script). Weak, so a link without the script leaves
   them null and the guard unarmed. */
#define SG_BOUNDS(c) \
    extern char __cowguard_##c##_data_start[] __attribute__((weak)), __cowguard_##c##_data_stop[] __attribute__((weak)); \
    extern char __cowguard_##c##_bss_start[] __attribute__((weak)), __cowguard_##c##_bss_stop[] __attribute__((weak));
SG_BOUNDS(browser)
SG_BOUNDS(qjs)
SG_BOUNDS(lexbor)
#undef SG_BOUNDS
extern char __cowguard_probe_data_start[] __attribute__((weak)), __cowguard_probe_data_stop[] __attribute__((weak));
/* The STATIC_ACTIVATION statics (static_guard.h), gathered by the same script; the linker's own bounds for an
   orphan section named like an identifier. */
extern char __start_cowguard_activation[] __attribute__((weak));
extern char __stop_cowguard_activation[] __attribute__((weak));

/* A static of no browser TU that the linker script places in the guarded data, so a fixture can write a
   guarded page from inside a flow: the guard's positive control (static_guard_probe_write). */
static volatile int g_static_guard_probe __attribute__((section(".cowguard_probe"), used)) = 1;

/* And an activation-scoped one, for the idle assert's control (static_guard_activation_probe_set). */
static volatile int g_static_guard_activation_probe STATIC_ACTIVATION;

typedef struct { uintptr_t lo, hi; } SgRange;
typedef struct { uintptr_t addr; size_t size; const char *name, *file; } SgSym;
typedef struct { SgSym *v; size_t n, cap; } SgSyms;

enum { SG_UNINIT, SG_UNLINKED, SG_READY };
static int g_sg_state = SG_UNINIT;
static int g_sg_armed;
static StaticGuardMode g_sg_mode;
/* The guarded components, each a data and a bss range, and the probe's own page, which every armed mode
   protects; `on` is whether the mode arms a part. */
enum { SG_PARTS = 3, SG_PROBE = SG_PARTS, SG_RANGES = 2 * SG_PARTS + 1 };
static const char *const SG_PART_NAME[SG_PARTS + 1] = { "browser", "qjs", "lexbor", "probe" };
static SgRange g_sg_range[SG_RANGES];   /* [2 * part] data, [2 * part + 1] bss, [2 * SG_PROBE] the probe */
static int g_sg_on[SG_PARTS + 1] = { [SG_PROBE] = 1 };
/* The component-record arena's carved extent (solver/c_alloc.h) as the last protection read it, and whether the
   mode arms it (`record`). A page carved since is writable and holds only records its step made. */
static SgRange g_sg_rec;
static int g_sg_rec_on;
static uintptr_t g_sg_bias;
static SgSyms g_sg_objs, g_sg_funcs;   /* sorted by address; names point into the mapped image */
static SgRange g_sg_act;               /* the activation-scoped statics, and their idle image */
static SgSyms g_sg_act_objs;
static uint8_t *g_sg_act_idle;
static long g_sg_page;
/* The record extents opened in the open step (static_guard_record_open), kept so a re-arm inside the step (a capture
   route that went away and came back) opens their pages again; emptied when the step closes. */
static SgRange *g_sg_opened;
static size_t g_sg_opened_n, g_sg_opened_cap;
/* An opened page also holds records nobody opened, which its write protection no longer covers. Each page an armed
   window makes writable keeps its bytes as they stood at the opening, sorted by address; when the window ends,
   every byte outside the opened extents must still read the same (sg_shadow_check). */
typedef struct { uintptr_t pg; uint8_t *copy; } SgShadow;
static SgShadow *g_sg_shadow;
static size_t g_sg_shadow_n, g_sg_shadow_cap;
/* The pages a census step unprotected for the one instruction it lets retire (two when a store straddles). */
static uintptr_t g_sg_step_pages[2];
static int g_sg_step_n;
/* One census line per (static, writing instruction). */
#define SG_SEEN_CAP 16384
static struct { uintptr_t pc; size_t obj; } g_sg_seen[SG_SEEN_CAP];
static size_t g_sg_seen_n;

/* The component whose range holds `a`, or -1. */
static int sg_part_of(uintptr_t a) {
    for (int i = 0; i < SG_RANGES; i++)
        if (a >= g_sg_range[i].lo && a < g_sg_range[i].hi) return i / 2;
    return -1;
}
static int sg_in_range(uintptr_t a) { return sg_part_of(a) >= 0; }

static void sg_push(SgSyms *s, SgSym y) {
    if (s->n == s->cap) {
        s->cap = s->cap ? s->cap * 2 : 4096;
        s->v = realloc(s->v, s->cap * sizeof *s->v);
        CHECK(s->v, "static guard: OOM growing the symbol table");
    }
    s->v[s->n++] = y;
}
static int sg_cmp(const void *a, const void *b) {
    uintptr_t x = ((const SgSym *)a)->addr, y = ((const SgSym *)b)->addr;
    return x < y ? -1 : x > y;
}
/* The symbol whose [addr, addr + size) holds `a`, or NULL. */
static const SgSym *sg_find(const SgSyms *s, uintptr_t a) {
    size_t lo = 0, hi = s->n;
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        if (s->v[mid].addr <= a) lo = mid + 1; else hi = mid;
    }
    if (lo == 0) return NULL;
    const SgSym *y = &s->v[lo - 1];
    return a < y->addr + (y->size ? y->size : 1) ? y : NULL;
}

typedef struct { uintptr_t bias; uintptr_t relro_lo, relro_hi; int seen; } SgPhdr;
static int sg_phdr_cb(struct dl_phdr_info *info, size_t size, void *arg) {
    SgPhdr *p = arg;
    (void)size;
    if (p->seen++) return 1;   /* the first object is the program itself */
    p->bias = info->dlpi_addr;
    for (int i = 0; i < info->dlpi_phnum; i++)
        if (info->dlpi_phdr[i].p_type == PT_GNU_RELRO) {
            p->relro_lo = info->dlpi_addr + info->dlpi_phdr[i].p_vaddr;
            p->relro_hi = p->relro_lo + info->dlpi_phdr[i].p_memsz;
        }
    return 1;
}

/* The program's own .symtab: every data object and every function, each object with the TU its STT_FILE names.
   Also asserts the link's coverage: a TU's writable, non-TLS, non-RELRO locals are all inside the guarded range
   or all outside it, the probe aside. A TU split across the boundary is one whose input sections the linker
   script names only some of. STT_FILE carries a basename, so a TU is its STT_FILE entry, not its name; which
   objects are browser objects is the script's own list (engine/build.mjs checks their section names). */
static void sg_load_symbols(uintptr_t relro_lo, uintptr_t relro_hi) {
    int fd = open("/proc/self/exe", O_RDONLY);
    struct stat st;
    CHECK(fd >= 0 && fstat(fd, &st) == 0, "static guard: the running program's image could not be opened");
    const uint8_t *img = mmap(NULL, (size_t)st.st_size, PROT_READ, MAP_PRIVATE, fd, 0);
    close(fd);
    CHECK(img != MAP_FAILED, "static guard: the running program's image could not be mapped");
    const Elf64_Ehdr *eh = (const Elf64_Ehdr *)img;
    CHECK(!memcmp(eh->e_ident, ELFMAG, SELFMAG) && eh->e_ident[EI_CLASS] == ELFCLASS64,
          "static guard: the running program is not a 64-bit ELF image");
    const Elf64_Shdr *sh = (const Elf64_Shdr *)(img + eh->e_shoff);
    const Elf64_Shdr *symtab = NULL;
    for (int i = 0; i < eh->e_shnum; i++)
        if (sh[i].sh_type == SHT_SYMTAB) symtab = &sh[i];
    CHECK(symtab, "static guard: the program carries no .symtab, so a fault could name no static");
    const Elf64_Sym *sym = (const Elf64_Sym *)(img + symtab->sh_offset);
    const char *str = (const char *)(img + sh[symtab->sh_link].sh_offset);
    size_t n = symtab->sh_size / sizeof *sym;
    const char *file = NULL, *in_name = NULL, *out_name = NULL;
    int probe_seen = 0;

    for (size_t i = 0; i <= n; i++) {
        int type = i < n ? ELF64_ST_TYPE(sym[i].st_info) : STT_FILE;
        int bind = i < n ? ELF64_ST_BIND(sym[i].st_info) : STB_LOCAL;
        if (type == STT_FILE || (file && bind != STB_LOCAL)) {
            CHECKF(!in_name || !out_name, "static guard: the TU %s has the writable static %s inside the guarded "
                   "range and %s outside it — the native dev link's script names only some of its writable input "
                   "sections", file, in_name, out_name);
            in_name = out_name = NULL;
        }
        if (i == n) break;
        if (type == STT_FILE) { file = str + sym[i].st_name; continue; }
        if (bind != STB_LOCAL) file = NULL;   /* globals follow every local and carry no TU */
        if (sym[i].st_shndx == SHN_UNDEF || sym[i].st_shndx >= SHN_LORESERVE || sym[i].st_value == 0) continue;
        uintptr_t a = g_sg_bias + sym[i].st_value;
        if (type == STT_FUNC) {
            sg_push(&g_sg_funcs, (SgSym){ a, sym[i].st_size, str + sym[i].st_name, file });
            continue;
        }
        if (type != STT_OBJECT) continue;
        const Elf64_Shdr *in = &sh[sym[i].st_shndx];
        if (!(in->sh_flags & SHF_WRITE) || (in->sh_flags & SHF_TLS) || (a >= relro_lo && a < relro_hi)) continue;
        if (a >= g_sg_act.lo && a < g_sg_act.hi) {
            sg_push(&g_sg_act_objs, (SgSym){ a, sym[i].st_size, str + sym[i].st_name, file });
            continue;
        }
        const char *secname = (const char *)img + sh[eh->e_shstrndx].sh_offset + in->sh_name;
        if (!strcmp(secname, "cowguard_instrument") || !strcmp(secname, "cowguard_registry") ||
            !strcmp(secname, "cowguard_token")) continue;
        int guarded = sg_in_range(a);
        if (a == (uintptr_t)&g_static_guard_probe) { probe_seen = 1; CHECK(guarded, "static guard: the probe "
            "static is outside the guarded range, so the positive control would write an unguarded page"); }
        else if (file) *(guarded ? &in_name : &out_name) = str + sym[i].st_name;
        if (guarded) sg_push(&g_sg_objs, (SgSym){ a, sym[i].st_size, str + sym[i].st_name, file });
    }
    CHECK(probe_seen, "static guard: the probe static is not in the program's .symtab");
    qsort(g_sg_objs.v, g_sg_objs.n, sizeof *g_sg_objs.v, sg_cmp);
    qsort(g_sg_funcs.v, g_sg_funcs.n, sizeof *g_sg_funcs.v, sg_cmp);
    qsort(g_sg_act_objs.v, g_sg_act_objs.n, sizeof *g_sg_act_objs.v, sg_cmp);
}

/* Replaces [lo, hi) by a shared anonymous mapping holding the same bytes, at `prot`. Linux's RLIMIT_DATA account
   takes private writable mappings only, so a private page the guard arms read-only leaves it and its disarm is new
   data the limit refuses once the heap has taken the room; a shared page is never in it, as the record arena's
   are not (solver/c_alloc.c). The copy is made before mremap moves it over the old pages in one call, so the range
   is never seen unmapped or zeroed. */
static void sg_share(uintptr_t lo, uintptr_t hi, int prot) {
    size_t n = hi - lo;
    void *m = mmap(NULL, n, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);

    CHECK(m != MAP_FAILED, "static guard: no shared mapping for the guarded statics");
    memcpy(m, (const void *)lo, n);
    CHECK(prot == (PROT_READ | PROT_WRITE) || mprotect(m, n, prot) == 0,
          "static guard: protecting the guarded statics' shared copy failed");
    CHECK(mremap(m, n, n, MREMAP_MAYMOVE | MREMAP_FIXED, (void *)lo) == (void *)lo,
          "static guard: moving the shared copy over the guarded statics failed");
}
/* Every range the guard protects, shared. */
static void sg_share_ranges(int prot) {
    for (int i = 0; i < SG_RANGES; i++)
        if (g_sg_on[i / 2] && g_sg_range[i].hi > g_sg_range[i].lo) sg_share(g_sg_range[i].lo, g_sg_range[i].hi, prot);
}
/* A forked child inherits the parent's shared pages, so its statics would be the parent's: they are copied into
   mappings of its own, at the protection the guard's state gives them. */
static void sg_fork_child(void) {
    DCHECKF(g_sg_step_n == 0, "a fork happened while %d page(s) were unprotected for one retiring instruction",
            g_sg_step_n);
    sg_share_ranges(g_sg_armed ? PROT_READ : PROT_READ | PROT_WRITE);
}

static void sg_protect(int prot) {
    for (int i = 0; i < SG_RANGES; i++)
        if (g_sg_on[i / 2] && g_sg_range[i].hi > g_sg_range[i].lo)
            CHECK(mprotect((void *)g_sg_range[i].lo, g_sg_range[i].hi - g_sg_range[i].lo, prot) == 0,
                  "static guard: mprotect over the guarded statics failed");
    if (g_sg_rec_on && c_alloc_record_arena(&g_sg_rec.lo, &g_sg_rec.hi) && g_sg_rec.hi > g_sg_rec.lo)
        CHECK(mprotect((void *)g_sg_rec.lo, g_sg_rec.hi - g_sg_rec.lo, prot) == 0,
              "static guard: mprotect over the component-record arena failed");
}
static int sg_in_records(uintptr_t a) { return g_sg_rec_on && a >= g_sg_rec.lo && a < g_sg_rec.hi; }

/* "file:name+off" for a guarded address, and "func+0xoff" for an instruction, into `b`. */
static void sg_name_obj(char *b, size_t cap, uintptr_t a) {
    const SgSym *y = sg_find(&g_sg_objs, a);
    if (y) snprintf(b, cap, "%s:%s+%zu", y->file ? y->file : "(global)", y->name, (size_t)(a - y->addr));
    else snprintf(b, cap, "(unnamed guarded byte 0x%lx)", (unsigned long)(a - g_sg_bias));
}
static void sg_name_pc(char *b, size_t cap, uintptr_t pc) {
    const SgSym *y = sg_find(&g_sg_funcs, pc);
    if (y) snprintf(b, cap, "%s+0x%lx", y->name, (unsigned long)(pc - y->addr));
    else snprintf(b, cap, "?0x%lx", (unsigned long)pc);
}

/* The writer: the faulting instruction when it is the program's own, else the innermost program frame (a libc
   memcpy into a static is its caller's write). `stack` receives the program frames above it. */
static uintptr_t sg_writer(uintptr_t pc, char *stack, size_t cap) {
    void *fr[24];
    int n = backtrace(fr, 24), k = 0;
    uintptr_t w = sg_find(&g_sg_funcs, pc) ? pc : 0;
    size_t used = 0;

    stack[0] = '\0';
    /* Frames 0..1 are this handler and the signal trampoline; the interrupted pc is frame 2 or the first after. */
    for (int i = 0; i < n; i++) {
        uintptr_t f = (uintptr_t)fr[i];
        if (f == pc) { k = i + 1; break; }
    }
    for (int i = k; i < n && used + 1 < cap; i++) {
        uintptr_t f = (uintptr_t)fr[i] - 1;   /* a return address names the instruction after the call */
        const SgSym *y = sg_find(&g_sg_funcs, f);
        if (!y) continue;
        if (!w) { w = f; continue; }
        int m = snprintf(stack + used, cap - used, "%s%s", used ? "<" : "", y->name);
        if (m < 0) break;
        used += (size_t)m;
        if (used >= cap) { stack[cap - 1] = '\0'; break; }
    }
    return w ? w : pc;
}

static void sg_segv(int sig, siginfo_t *si, void *uc_) {
    ucontext_t *uc = uc_;
    uintptr_t a = (uintptr_t)si->si_addr;
    uintptr_t pc = (uintptr_t)uc->uc_mcontext.gregs[REG_RIP];
    char obj[256], fn[160], stack[512];

    int rec = sg_in_records(a);
    /* A guarded page is read-only only while the guard is armed (sg_protect, and a census step's re-protect), so
       a protection fault on one while disarmed is the guard's own state gone wrong, not the program's write. */
    CHECKF(g_sg_armed || si->si_code != SEGV_ACCERR || (!rec && !sg_in_range(a)),
           "static guard: a write to the guarded %s byte 0x%lx faulted at pc 0x%lx while the guard is disarmed, "
           "so a page the guard protected was left read-only past its arming (census step pages %d)",
           rec ? "record" : "static", (unsigned long)a, (unsigned long)(pc - g_sg_bias), g_sg_step_n);
    if (!g_sg_armed || si->si_code != SEGV_ACCERR || (!rec && !sg_in_range(a))) {
        signal(sig, SIG_DFL);   /* not a guarded write: the instruction re-faults into the default action */
        return;
    }
    uintptr_t w = sg_writer(pc, stack, sizeof stack);
    size_t rec_size = rec ? c_alloc_record_size((const void *)a) : 0;
    if (rec) {
        uintptr_t start = rec_size ? (uintptr_t)c_alloc_record_block((const void *)a) : a;
        snprintf(obj, sizeof obj, "record%zu+%zu(block 0x%lx)", rec_size, (size_t)(a - start), (unsigned long)start);
    } else
        sg_name_obj(obj, sizeof obj, a);
    sg_name_pc(fn, sizeof fn, w);
    if (rec && g_sg_mode == STATIC_GUARD_ABORT)
        DFAILF("a flow wrote the component record %s from %s (pc 0x%lx; callers %s) without opening it: a record "
               "is shared baseline state until cow_capture_host_record captures it into the writing flow's delta, "
               "so the write reaches every sibling world. Take the record through its component's for-write "
               "accessor", obj, fn, (unsigned long)(w - g_sg_bias), stack);
    if (g_sg_mode == STATIC_GUARD_ABORT)
        DFAILF("a flow wrote the browser module static %s from %s (pc 0x%lx; callers %s). A static is one value "
               "for every flow and realm: per-flow state belongs in a component record captured by "
               "cow_capture_host_record, a per-realm fact in the realm's record, a cache in the job that reads it",
               obj, fn, (unsigned long)(w - g_sg_bias), stack);
    const SgSym *y = rec ? NULL : sg_find(&g_sg_objs, a);
    size_t oi = rec ? (size_t)-2 - rec_size : y ? (size_t)(y - g_sg_objs.v) : (size_t)-1;
    size_t h = ((w * 0x9E3779B97F4A7C15ull) ^ oi) % SG_SEEN_CAP;
    int fresh = 1;
    for (size_t probes = 0; probes < SG_SEEN_CAP && g_sg_seen[h].pc; probes++, h = (h + 1) % SG_SEEN_CAP)
        if (g_sg_seen[h].pc == w && g_sg_seen[h].obj == oi) { fresh = 0; break; }
    if (fresh) {
        CHECK(g_sg_seen_n + 1 < SG_SEEN_CAP, "static guard: the census table is full");
        g_sg_seen[h].pc = w; g_sg_seen[h].obj = oi; g_sg_seen_n++;
        char line[1200];
        int m = snprintf(line, sizeof line, "@COWSTATIC part=%s static=%s writer=%s pc=0x%lx callers=%s\n",
                         rec ? "record" : SG_PART_NAME[sg_part_of(a)], obj, fn, (unsigned long)(w - g_sg_bias),
                         stack);
        if (m > 0) (void)!write(2, line, (size_t)m < sizeof line ? (size_t)m : sizeof line - 1);
    }
    /* Let the one instruction retire: unprotect its page (and the next, for a straddling store) and trap after it. */
    uintptr_t pg = a & ~(uintptr_t)(g_sg_page - 1);
    CHECK(g_sg_step_n < 2, "static guard: a single instruction faulted on a third guarded page");
    CHECK(mprotect((void *)pg, (size_t)g_sg_page, PROT_READ | PROT_WRITE) == 0, "static guard: step unprotect");
    g_sg_step_pages[g_sg_step_n++] = pg;
    uc->uc_mcontext.gregs[REG_EFL] |= 0x100;   /* EFLAGS.TF */
}

/* The index of the shadow of page `pg`, or the index it would be inserted at, with `*hit` saying which. */
static size_t sg_shadow_at(uintptr_t pg, int *hit) {
    size_t lo = 0, hi = g_sg_shadow_n;

    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        if (g_sg_shadow[mid].pg < pg) lo = mid + 1; else hi = mid;
    }
    *hit = lo < g_sg_shadow_n && g_sg_shadow[lo].pg == pg;
    return lo;
}

/* Keep the bytes of every page of [lo, hi) not kept yet in this window, before the window makes them writable. */
static void sg_shadow_pages(uintptr_t lo, uintptr_t hi) {
    for (uintptr_t pg = lo; pg < hi; pg += (uintptr_t)g_sg_page) {
        int hit;
        size_t at = sg_shadow_at(pg, &hit);
        uint8_t *copy;

        if (hit) continue;
        if (g_sg_shadow_n == g_sg_shadow_cap) {
            size_t cap = g_sg_shadow_cap ? g_sg_shadow_cap * 2 : 64;
            SgShadow *t = realloc(g_sg_shadow, cap * sizeof *t);
            CHECK(t != NULL, "static guard: OOM keeping an opened record page's bytes");
            g_sg_shadow = t;
            g_sg_shadow_cap = cap;
        }
        copy = malloc((size_t)g_sg_page);
        CHECK(copy != NULL, "static guard: OOM keeping an opened record page's bytes");
        memcpy(copy, (const void *)pg, (size_t)g_sg_page);
        memmove(g_sg_shadow + at + 1, g_sg_shadow + at, (g_sg_shadow_n - at) * sizeof *g_sg_shadow);
        g_sg_shadow[at] = (SgShadow){ pg, copy };
        g_sg_shadow_n++;
    }
}

/* The page range an extent's opening makes writable. */
static SgRange sg_pages_of(SgRange e) {
    return (SgRange){ e.lo & ~(uintptr_t)(g_sg_page - 1),
                      (e.hi + (uintptr_t)g_sg_page - 1) & ~(uintptr_t)(g_sg_page - 1) };
}

/* The end of an armed window (`edge`): a byte of a kept page that changed outside every opened extent is a write to
   a record the window never opened, which the page's protection did not stop because a neighbour opened it. The
   opened extents' own bytes are copied over the kept ones first, so a difference left is one of those writes. The
   shadows are released either way. */
static void sg_shadow_check(const char *edge) {
    for (size_t i = 0; i < g_sg_opened_n; i++) {
        SgRange e = g_sg_opened[i], pr = sg_pages_of(e);

        for (uintptr_t pg = pr.lo; pg < pr.hi; pg += (uintptr_t)g_sg_page) {
            int hit;
            size_t at = sg_shadow_at(pg, &hit);
            uintptr_t lo = e.lo > pg ? e.lo : pg, hi = e.hi < pg + (uintptr_t)g_sg_page ? e.hi : pg + (uintptr_t)g_sg_page;

            DCHECKF(hit, "static guard: the opened record page 0x%lx has no kept bytes at the %s of its window",
                    (unsigned long)pg, edge);
            memcpy(g_sg_shadow[at].copy + (lo - pg), (const void *)lo, hi - lo);
        }
    }
    for (size_t i = 0; i < g_sg_shadow_n; i++) {
        const uint8_t *now = (const uint8_t *)g_sg_shadow[i].pg;
        size_t off = 0;

        if (memcmp(now, g_sg_shadow[i].copy, (size_t)g_sg_page)) {
            uintptr_t a, start;
            size_t size;
            char obj[160];

            while (now[off] == g_sg_shadow[i].copy[off]) off++;
            a = g_sg_shadow[i].pg + off;
            size = c_alloc_record_size((const void *)a);
            start = size ? (uintptr_t)c_alloc_record_block((const void *)a) : a;
            snprintf(obj, sizeof obj, "record%zu+%zu(block 0x%lx)", size, (size_t)(a - start), (unsigned long)start);
            if (g_sg_mode == STATIC_GUARD_ABORT)
                DFAILF("a flow wrote the component record %s without opening it, found at the %s of the window in "
                       "which another record on its page was opened: the write reaches every sibling world. Take "
                       "the record through its component's for-write accessor", obj, edge);
            else {
                char line[400];
                int m = snprintf(line, sizeof line, "@COWSTATIC part=record static=%s writer=(page-shared, found at "
                                 "%s) pc=0x0 callers=\n", obj, edge);
                if (m > 0) (void)!write(2, line, (size_t)m < sizeof line ? (size_t)m : sizeof line - 1);
            }
        }
        free(g_sg_shadow[i].copy);
    }
    g_sg_shadow_n = 0;
}

static void sg_trap(int sig, siginfo_t *si, void *uc_) {
    ucontext_t *uc = uc_;
    (void)si;
    if (!g_sg_step_n) { signal(sig, SIG_DFL); raise(sig); return; }
    for (int i = 0; i < g_sg_step_n; i++)
        if (g_sg_armed)
            CHECK(mprotect((void *)g_sg_step_pages[i], (size_t)g_sg_page, PROT_READ) == 0,
                  "static guard: step re-protect");
    g_sg_step_n = 0;
    uc->uc_mcontext.gregs[REG_EFL] &= ~(greg_t)0x100;
}

static void sg_init(void) {
    SgPhdr ph = { 0 };
    struct sigaction sa;
    static char altstack[1 << 16];
    stack_t ss = { .ss_sp = altstack, .ss_size = sizeof altstack };

    if (!__cowguard_browser_data_start) { g_sg_state = SG_UNLINKED; return; }
    g_sg_page = sysconf(_SC_PAGESIZE);
#define SG_RANGE(k, c) \
    g_sg_range[2 * k] = (SgRange){ (uintptr_t)__cowguard_##c##_data_start, (uintptr_t)__cowguard_##c##_data_stop }; \
    g_sg_range[2 * k + 1] = (SgRange){ (uintptr_t)__cowguard_##c##_bss_start, (uintptr_t)__cowguard_##c##_bss_stop };
    SG_RANGE(0, browser)
    SG_RANGE(1, qjs)
    SG_RANGE(2, lexbor)
#undef SG_RANGE
    g_sg_range[2 * SG_PROBE] = (SgRange){ (uintptr_t)__cowguard_probe_data_start,
                                          (uintptr_t)__cowguard_probe_data_stop };
    for (int i = 0; i < SG_RANGES; i++)
        CHECK(g_sg_range[i].lo <= g_sg_range[i].hi && !(g_sg_range[i].lo % g_sg_page) &&
              !(g_sg_range[i].hi % g_sg_page),
              "static guard: a guarded section is not page-aligned at both ends, so protecting it would also "
              "protect (or miss) a neighbour's statics");
    if (__start_cowguard_activation)
        g_sg_act = (SgRange){ (uintptr_t)__start_cowguard_activation, (uintptr_t)__stop_cowguard_activation };
    dl_iterate_phdr(sg_phdr_cb, &ph);
    g_sg_bias = ph.bias;
    sg_load_symbols(ph.relro_lo, ph.relro_hi);
    /* `abort` (also when unset), `census` or `off`, optionally `:` and a comma list of the components to arm (all
       of them by default). */
    const char *mode = getenv("APICLIENT_STATIC_GUARD");
    const char *parts = mode ? strchr(mode, ':') : NULL;
    size_t mlen = mode ? (parts ? (size_t)(parts - mode) : strlen(mode)) : 0;
    CHECK(!mode || (mlen == 6 && !strncmp(mode, "census", 6)) || (mlen == 5 && !strncmp(mode, "abort", 5)) ||
          (mlen == 3 && !strncmp(mode, "off", 3)),
          "APICLIENT_STATIC_GUARD takes `abort`, `census` or `off`, then optionally "
          "`:browser,qjs,lexbor,record`");
    g_sg_mode = !mode ? STATIC_GUARD_ABORT : mlen == 6 ? STATIC_GUARD_CENSUS : mlen == 3 ? STATIC_GUARD_OFF
                                                                                       : STATIC_GUARD_ABORT;
    for (int k = 0; k < SG_PARTS; k++) {
        size_t n = strlen(SG_PART_NAME[k]);
        const char *at = parts;
        g_sg_on[k] = parts == NULL;
        while (at && !g_sg_on[k]) {
            at++;
            g_sg_on[k] = !strncmp(at, SG_PART_NAME[k], n) && (at[n] == ',' || at[n] == '\0');
            at = strchr(at, ',');
        }
    }
    {
        const char *at = parts;
        g_sg_rec_on = parts == NULL;
        while (at && !g_sg_rec_on) {
            at++;
            g_sg_rec_on = !strncmp(at, "record", 6) && (at[6] == ',' || at[6] == '\0');
            at = strchr(at, ',');
        }
        if (!c_alloc_record_arena(&g_sg_rec.lo, &g_sg_rec.hi)) g_sg_rec_on = 0;
    }
    sg_share_ranges(PROT_READ | PROT_WRITE);
    CHECK(pthread_atfork(NULL, NULL, sg_fork_child) == 0, "static guard: pthread_atfork");
    { void *warm[1]; (void)backtrace(warm, 1); }   /* backtrace's first call loads the unwinder; not in a handler */
    CHECK(sigaltstack(&ss, NULL) == 0, "static guard: sigaltstack");
    memset(&sa, 0, sizeof sa);
    sa.sa_sigaction = sg_segv;
    sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
    sigemptyset(&sa.sa_mask);
    CHECK(sigaction(SIGSEGV, &sa, NULL) == 0, "static guard: sigaction SIGSEGV");
    sa.sa_sigaction = sg_trap;
    CHECK(sigaction(SIGTRAP, &sa, NULL) == 0, "static guard: sigaction SIGTRAP");
    if (g_sg_act.hi > g_sg_act.lo) {
        g_sg_act_idle = malloc(g_sg_act.hi - g_sg_act.lo);
        CHECK(g_sg_act_idle, "static guard: OOM keeping the activation statics' idle image");
        memcpy(g_sg_act_idle, (const void *)g_sg_act.lo, g_sg_act.hi - g_sg_act.lo);
    }
    g_sg_state = SG_READY;
    if (g_sg_mode == STATIC_GUARD_CENSUS) {
        char line[160];
        unsigned long bytes[SG_PARTS + 1] = { 0 };
        for (int i = 0; i < SG_RANGES; i++) bytes[i / 2] += (unsigned long)(g_sg_range[i].hi - g_sg_range[i].lo);
        int m = snprintf(line, sizeof line, "@COWSTATIC-ARMED objects=%zu browser=%lu%s qjs=%lu%s lexbor=%lu%s\n",
                         g_sg_objs.n, bytes[0], g_sg_on[0] ? "" : "(off)", bytes[1], g_sg_on[1] ? "" : "(off)",
                         bytes[2], g_sg_on[2] ? "" : "(off)");
        if (m > 0) (void)!write(2, line, (size_t)m);
    }
}

static int g_sg_route, g_sg_step;
/* An activation-scoped static holds its idle value whenever no activation runs, which a step boundary is: its
   activation set it and cleared it inside one C call that cannot park. */
static void sg_check_idle(const char *edge) {
    const uint8_t *now = (const uint8_t *)g_sg_act.lo;
    size_t n = g_sg_act.hi - g_sg_act.lo;
    if (!n || !memcmp(now, g_sg_act_idle, n)) return;
    for (size_t i = 0; i < n; i++)
        if (now[i] != g_sg_act_idle[i]) {
            char obj[256];
            const SgSym *y = sg_find(&g_sg_act_objs, g_sg_act.lo + i);
            if (y) snprintf(obj, sizeof obj, "%s:%s", y->file ? y->file : "(global)", y->name);
            else snprintf(obj, sizeof obj, "(unnamed activation byte %zu)", i);
            DFAILF("the activation-scoped static %s is not idle at a step's %s: the activation that set it parked "
                   "or returned without clearing it, so its value is a flow's state and belongs in that flow's "
                   "record", obj, edge);
            return;
        }
}
static void sg_rearm(void) {
    if (g_sg_state == SG_UNINIT) sg_init();
    if (g_sg_state != SG_READY) return;
    int want = g_sg_mode != STATIC_GUARD_OFF && g_sg_route && g_sg_step;
    if (want == g_sg_armed) return;
    if (!want) sg_shadow_check(g_sg_step ? "disarming" : "close");
    DCHECKF(!want || g_sg_shadow_n == 0, "static guard: %zu opened page(s) kept their bytes past their window",
            g_sg_shadow_n);
    g_sg_armed = want;
    sg_protect(g_sg_armed ? PROT_READ : PROT_READ | PROT_WRITE);
    for (size_t i = 0; g_sg_armed && i < g_sg_opened_n; i++) {
        SgRange pr = sg_pages_of(g_sg_opened[i]);

        sg_shadow_pages(pr.lo, pr.hi);
        CHECK(mprotect((void *)pr.lo, pr.hi - pr.lo, PROT_READ | PROT_WRITE) == 0, "static guard: reopening a record failed");
    }
}
void static_guard_route(int current) { g_sg_route = !!current; sg_rearm(); }
void static_guard_step(int open) {
    if (g_sg_state == SG_READY) sg_check_idle(open ? "opening" : "close");
    g_sg_step = !!open;
    sg_rearm();   /* a close checks the window against what it opened, so the list is emptied after */
    if (!open) g_sg_opened_n = 0;   /* the step closed: what it opened is no later step's */
}

int static_guard_armed(void) { return g_sg_state == SG_READY; }

StaticGuardMode static_guard_set_mode(StaticGuardMode mode) {
    StaticGuardMode was = g_sg_mode;
    DCHECK(g_sg_state == SG_READY && !g_sg_armed,
           "the static guard's mode changed while it is not installed or while a step is open");
    g_sg_mode = mode;
    return was;
}
StaticGuardMode static_guard_mode(void) { return g_sg_mode; }

void static_guard_record_open(const void *p, size_t n) {
    uintptr_t lo, hi;

    /* A record a component still allocates outside the arena is not guarded, so there is nothing to open. The
       arena's carved extent is asked now (c_alloc_record_size), not as the last protection read it: a record on a
       page carved since is writable only until a re-arm inside the step protects that page too, and the re-arm
       reopens what this list holds. */
    if (g_sg_state != SG_READY || !g_sg_step || !n || !g_sg_rec_on || !c_alloc_record_size(p)) return;
    lo = (uintptr_t)p;
    hi = (uintptr_t)p + n;
    /* Kept for the rest of the step, also while no capture route is current, since arming re-protects the arena;
       a repeat of the last opening (a record captured at every entry of its machine) is kept once. */
    if (g_sg_opened_n && g_sg_opened[g_sg_opened_n - 1].lo == lo && g_sg_opened[g_sg_opened_n - 1].hi == hi) {
        if (g_sg_armed) {
            SgRange pr = sg_pages_of((SgRange){ lo, hi });
            CHECK(mprotect((void *)pr.lo, pr.hi - pr.lo, PROT_READ | PROT_WRITE) == 0,
                  "static guard: opening a record failed");
        }
        return;
    }
    if (g_sg_opened_n == g_sg_opened_cap) {
        size_t cap = g_sg_opened_cap ? g_sg_opened_cap * 2 : 64;
        SgRange *t = realloc(g_sg_opened, cap * sizeof *t);
        CHECK(t != NULL, "static guard: OOM keeping the records a step opened");
        g_sg_opened = t;
        g_sg_opened_cap = cap;
    }
    g_sg_opened[g_sg_opened_n++] = (SgRange){ lo, hi };
    if (g_sg_armed) {
        SgRange pr = sg_pages_of((SgRange){ lo, hi });

        sg_shadow_pages(pr.lo, pr.hi);
        CHECK(mprotect((void *)pr.lo, pr.hi - pr.lo, PROT_READ | PROT_WRITE) == 0,
              "static guard: opening a record failed");
    }
}

void static_guard_record_share(const void *p, size_t n) {
    const void *block = c_alloc_record_block(p);

    DCHECKF(n == 0 || block == c_alloc_record_block((const uint8_t *)p + n - 1),
            "a shared span of %zu bytes at %p runs past the end of its component record (block %p of %zu bytes): a "
            "share opens one record's chunk table, never its neighbour", n, p, block, c_alloc_record_size(p));
    static_guard_record_open(p, n);
}

void static_guard_probe_write(void) { g_static_guard_probe++; }
void static_guard_activation_probe_set(int v) { g_static_guard_activation_probe = v; }

#else

void static_guard_route(int current) { (void)current; }
void static_guard_step(int open) { (void)open; }
int static_guard_armed(void) { return 0; }
void static_guard_probe_write(void) {}
void static_guard_record_open(const void *p, size_t n) { (void)p; (void)n; }
void static_guard_record_share(const void *p, size_t n) { (void)p; (void)n; }
void static_guard_activation_probe_set(int v) { (void)v; }
StaticGuardMode static_guard_set_mode(StaticGuardMode mode) { (void)mode; return STATIC_GUARD_OFF; }
StaticGuardMode static_guard_mode(void) { return STATIC_GUARD_OFF; }

#endif
