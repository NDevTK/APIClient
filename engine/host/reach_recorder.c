/* The reach recorder: the SanitizerCoverage runtime of engine/build.mjs's `native reach` program, which is
 * compiled with clang's -fsanitize-coverage=func,inline-bool-flag,pc-table. The compiler gives every function
 * that survives inlining one flag byte in the __sancov_bools section and stores 1 into it at the function's
 * entry; __sancov_pcs holds the entry address of each flag's function in the same order.
 *
 * reach_record_document maps the flag pages MAP_SHARED onto a row file in the reach store, so the file holds every
 * flag the process set however the process ends (exit, abort, a signal, a kill at a budget). The program's link
 * places __sancov_bools in its own page-aligned output section, so the mapping replaces flag bytes and nothing
 * else. The store is REACH_STORE, an absolute path engine/build.mjs compiles this file with when the build was
 * given one (APICLIENT_REACH_STORE); the build installs the program's table there too, so every row in a store
 * has its table beside it. A program built without a store records nothing.
 *
 * A row is one page of ReachHeader, then one byte per flag padded to a page. engine/reach_table.mjs owns the
 * store's layout on the reading side, names each flag's function from the binary, and checks a row's header
 * against the table's GNU build ID. */
#include <elf.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <link.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

#include "check.h"
#include "reach_recorder.h"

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

#ifdef REACH_STORE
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
#endif

/* Called by the coverage module constructor of every instrumented object, each with the whole section. */
void __sanitizer_cov_bool_flag_init(uint8_t *start, uint8_t *stop) {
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
}

void reach_record_document(const char *doc) {
#ifdef REACH_STORE
    static int recording;
    static const char hex[] = "0123456789abcdef";
    const uintptr_t page = (uintptr_t)sysconf(_SC_PAGESIZE);
    ReachHeader h = { .magic = REACH_MAGIC, .version = REACH_VERSION };
    char rows[PATH_MAX], row[PATH_MAX], tmp[PATH_MAX], id[2 * sizeof(h.build_id) + 1];
    size_t len;
    int fd;

    DCHECK(!recording, "reach_record_document was called twice in one process; one run is one document's row");
    recording = 1;
    DCHECK(doc != NULL && doc[0] != '\0' && strspn(doc, "abcdefghijklmnopqrstuvwxyz0123456789-") == strlen(doc),
           "reach_record_document was handed a name that is not a TF_DOCS document name");
    CHECK(g_reach_start != NULL, "no coverage constructor named __sancov_bools before main, so the recorder was "
                                 "linked into a program compiled without SanitizerCoverage");
    CHECK(((uintptr_t)g_reach_start & (page - 1)) == 0,
          "__sancov_bools does not start on a page, so the link's reach section script did not place it");
    len = ((size_t)(g_reach_stop - g_reach_start) + page - 1) & ~(page - 1);
    h.guards = (uint32_t)(g_reach_stop - g_reach_start);
    dl_iterate_phdr(reach_build_id_of_main, &h);
    CHECK(h.build_id_len > 0, "the reach program carries no GNU build ID, so a row could not name it");
    for (uint32_t i = 0; i < h.build_id_len; i++) {
        id[2 * i] = hex[h.build_id[i] >> 4];
        id[2 * i + 1] = hex[h.build_id[i] & 15];
    }
    id[2 * h.build_id_len] = '\0';
    /* <store>/rows/<doc>@<build ID>.reach, the name engine/reach_table.mjs reads. The row is written under a
       private name and renamed over that one, so a concurrent run of the same document never truncates a file
       another process has mapped. */
    CHECK(snprintf(rows, sizeof(rows), "%s/rows", REACH_STORE) < (int)sizeof(rows),
          "the reach store's path is too long");
    CHECK(snprintf(row, sizeof(row), "%s/%s@%s.reach", rows, doc, id) < (int)sizeof(row),
          "a reach row's path is too long");
    CHECK(snprintf(tmp, sizeof(tmp), "%s/.%s@%s.%ld.tmp", rows, doc, id, (long)getpid()) < (int)sizeof(tmp),
          "a reach row's path is too long");
    CHECKF(mkdir(REACH_STORE, 0755) == 0 || errno == EEXIST, "the reach store %s could not be made: %s", REACH_STORE,
           strerror(errno));
    CHECKF(mkdir(rows, 0755) == 0 || errno == EEXIST, "%s could not be made: %s", rows, strerror(errno));
    fd = open(tmp, O_RDWR | O_CREAT | O_EXCL | O_CLOEXEC, 0644);
    CHECKF(fd >= 0, "the reach row %s could not be created: %s", tmp, strerror(errno));
    CHECKF(ftruncate(fd, (off_t)(REACH_HEADER_BYTES + len)) == 0, "%s could not be sized: %s", tmp, strerror(errno));
    CHECKF(pwrite(fd, &h, sizeof(h), 0) == (ssize_t)sizeof(h), "%s's header could not be written: %s", tmp,
           strerror(errno));
    /* Writing every flag page allocates the row's blocks now, so a later store through the mapping never needs
       space a full disk could refuse; and it carries the flags already set into the file before its pages replace
       them. */
    CHECKF(pwrite(fd, g_reach_start, len, REACH_HEADER_BYTES) == (ssize_t)len, "%s's flags could not be written: %s",
           tmp, strerror(errno));
    CHECK(mmap(g_reach_start, len, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_FIXED, fd, REACH_HEADER_BYTES) ==
              g_reach_start,
          "the reach row could not be mapped over __sancov_bools");
    close(fd);
    CHECKF(rename(tmp, row) == 0, "the reach row %s could not be named %s: %s", tmp, row, strerror(errno));
#else
    (void)doc;
#endif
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
