#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `cutpeer` document (fixture/cutpeer.h): the cut-source rows over location.hash, in a document a peer references. */
static void probes_cutpeer(const char *js, Probe *tab, int *n) {
    tf_cut_source_rows(js, tab, n, LOCATION_HASH_SRC, "cp-fired", "cp-from-cut", "'cpOut'", "cpAcc");
}

TF_ROWS(probes_cutpeer);
