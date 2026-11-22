/* The reach recorder: the SanitizerCoverage runtime of engine/build.mjs's `native reach` program, which is
 * compiled with clang's -fsanitize-coverage=func,inline-bool-flag,pc-table. The compiler gives every function
 * that survives inlining one flag byte in the __sancov_bools section and stores 1 into it at the function's
 * entry; __sancov_pcs holds the entry address of each flag's function in the same order.
 *
 * With APICLIENT_REACH_FILE set, the flag pages are mapped MAP_SHARED onto that file before main() runs, so the
 * file holds every flag the process set however the process ends (exit, abort, a signal, a kill at a budget).
 * The reach link places __sancov_bools in its own page-aligned output section, so the mapping replaces flag
 * bytes and nothing else. Unset, the flags stay in the process and nothing is written, which is how the build
 * runs this program to stamp it.
 *
 * The file is one page of ReachHeader, then one byte per flag padded to a page. engine/reach_table.mjs names
 * each flag's function from the binary, and checks a row file's header against the binary's GNU build ID. */
#include <elf.h>
#include <fcntl.h>
#include <link.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

#include "check.h"

#define REACH_MAGIC "APIREACH"
#define REACH_VERSION 1u
#define REACH_HEADER_BYTES 4096u

/* The header page's leading bytes; the rest of the page is zero. Little-endian, as the reader assumes. */
typedef struct ReachHeader {
    char magic[8];
    uint32_t version;
    uint32_t guards;        /* flag bytes that follow the header page */
    uint32_t build_id_len;  /* bytes of build_id that hold the program's NT_GNU_BUILD_ID note */
    uint8_t build_id[64];
} ReachHeader;

void __sanitizer_cov_bool_flag_init(uint8_t *start, uint8_t *stop);
void __sanitizer_cov_pcs_init(const uintptr_t *pcs_beg, const uintptr_t *pcs_end);

static uint8_t *g_reach_start, *g_reach_stop;
static size_t g_reach_pcs = SIZE_MAX;

/* The main program's NT_GNU_BUILD_ID note (the reach link passes --build-id), found through the loader's own
   program-header walk: the first object dl_iterate_phdr reports is the executable. */
static int reach_build_id_of_main(struct dl_phdr_info *info, size_t size, void *out) {
    ReachHeader *h = out;

    (void)size;
    for (ElfW(Half) i = 0; i < info->dlpi_phnum; i++) {
        const ElfW(Phdr) *ph = &info->dlpi_phdr[i];
        const uint8_t *p, *end;

        if (ph->p_type != PT_NOTE) continue;
        p = (const uint8_t *)(info->dlpi_addr + ph->p_vaddr);
        end = p + ph->p_memsz;
        while (p + sizeof(ElfW(Nhdr)) <= end) {
            const ElfW(Nhdr) *n = (const ElfW(Nhdr) *)p;
            const uint8_t *name = p + sizeof(*n), *desc = name + ((n->n_namesz + 3u) & ~3u);

            if (n->n_type == NT_GNU_BUILD_ID && n->n_namesz == 4 && !memcmp(name, "GNU", 4)) {
                CHECK(n->n_descsz <= sizeof(h->build_id), "the GNU build ID note is longer than the reach header holds");
                memcpy(h->build_id, desc, n->n_descsz);
                h->build_id_len = n->n_descsz;
                return 1;
            }
            p = desc + ((n->n_descsz + 3u) & ~3u);
        }
    }
    return 1;
}

/* Called by the coverage module constructor of every instrumented object, each with the whole section. */
void __sanitizer_cov_bool_flag_init(uint8_t *start, uint8_t *stop) {
    const char *path = getenv("APICLIENT_REACH_FILE");
    const uintptr_t page = (uintptr_t)sysconf(_SC_PAGESIZE);
    ReachHeader h = { .magic = REACH_MAGIC, .version = REACH_VERSION };
    size_t len;
    int fd;

    if (g_reach_start != NULL) {
        CHECK(start == g_reach_start && stop == g_reach_stop,
              "two coverage module constructors named different __sancov_bools ranges in one program");
        return;
    }
    CHECK(start != NULL && stop > start, "the reach program's __sancov_bools section is empty");
    g_reach_start = start;
    g_reach_stop = stop;
    CHECK(g_reach_pcs == SIZE_MAX || g_reach_pcs == (size_t)(stop - start),
          "__sancov_pcs and __sancov_bools disagree about how many functions carry a flag");
    if (path == NULL) return;
    CHECK(((uintptr_t)start & (page - 1)) == 0,
          "__sancov_bools does not start on a page, so the reach link's section script did not place it");
    len = ((size_t)(stop - start) + page - 1) & ~(page - 1);
    h.guards = (uint32_t)(stop - start);
    dl_iterate_phdr(reach_build_id_of_main, &h);
    CHECK(h.build_id_len > 0, "the reach program carries no GNU build ID, so a row file could not name its program");
    fd = open(path, O_RDWR | O_CREAT | O_TRUNC | O_CLOEXEC, 0644);
    CHECK(fd >= 0, "APICLIENT_REACH_FILE could not be created");
    CHECK(ftruncate(fd, (off_t)(REACH_HEADER_BYTES + len)) == 0, "the reach file could not be sized");
    CHECK(pwrite(fd, &h, sizeof(h), 0) == (ssize_t)sizeof(h), "the reach header could not be written");
    /* Flags a constructor already set are carried into the file before the file's pages replace them. */
    CHECK(pwrite(fd, start, len, REACH_HEADER_BYTES) == (ssize_t)len, "the reach flags could not be written");
    CHECK(mmap(start, len, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_FIXED, fd, REACH_HEADER_BYTES) == start,
          "the reach file could not be mapped over __sancov_bools");
    close(fd);
}

/* Called beside the flag constructor; the table itself is read from the binary by engine/reach_table.mjs. */
void __sanitizer_cov_pcs_init(const uintptr_t *pcs_beg, const uintptr_t *pcs_end) {
    const size_t n = (size_t)(pcs_end - pcs_beg) / 2;

    CHECK(g_reach_pcs == SIZE_MAX || g_reach_pcs == n,
          "two coverage module constructors named different __sancov_pcs ranges in one program");
    g_reach_pcs = n;
    CHECK(g_reach_start == NULL || n == (size_t)(g_reach_stop - g_reach_start),
          "__sancov_pcs and __sancov_bools disagree about how many functions carry a flag");
}
