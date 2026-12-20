#include "solver/mint_count.h"

#include "check.h"
#include "test_forced_selftest.h"

static void mint_count_sum(void *ud, uint64_t stem, uint32_t ordinals) {
    (void)stem;
    *(uint64_t *)ud += ordinals;
}

/* A stem's ordinals count its own mints only, a fork's two arms count apart from the point they share, and a written
   count re-entered holds what it held. Stems that share their low levels split the trie below its root. */
static void mint_count_selftest(void) {
    MintCount *a = NULL, *b, *c = NULL;
    const uint64_t s1 = 0x11, s2 = 0x11 | (1ull << 40), s3 = 0x22;
    uint64_t sum = 0;

    CHECK(mint_count_next(&a, s1) == 1 && mint_count_next(&a, s2) == 1 && mint_count_next(&a, s1) == 2,
          "a stem's ordinal moved with another stem's mint");
    b = mint_count_ref(a);   /* a fork: both arms stand on the shared count */
    CHECK(mint_count_next(&a, s3) == 1 && mint_count_next(&b, s3) == 1 && mint_count_next(&b, s1) == 3,
          "a fork's arm did not count from the point it shares");
    CHECK(mint_count_of(a, s1) == 2 && mint_count_of(b, s1) == 3 && mint_count_total(a) == 4 &&
              mint_count_total(b) == 5,
          "one arm's mint reached the other's count");
    mint_count_each(b, mint_count_sum, &sum);
    CHECK(sum == mint_count_total(b), "a count's stems do not sum to its total");
    mint_count_enter(&c, s1, 3);
    mint_count_enter(&c, s2, 1);
    mint_count_enter(&c, s3, 1);
    CHECK(mint_count_next(&c, s2) == 2 && mint_count_of(c, s1) == 3 && mint_count_total(c) == 6,
          "a re-entered count does not continue where the written one stood");
    mint_count_release(a);
    mint_count_release(b);
    mint_count_release(c);
}

TF_SELFTEST(mint_count_selftest);
