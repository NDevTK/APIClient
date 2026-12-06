/* engine/dcheckgate.mjs's controls. engine/build.mjs `native audit` compiles this file with the program's own
   audit toolchain and the gate reads it before the program on every run: each assert whose message begins
   "positive" writes what the gate must report on its line, refused or counted, and each "negative" one writes
   nothing it may report. Nothing links or runs it. */
#include <string.h>

#include "check.h"

static long control_global;

static int control_parse_ints(const char *v, int count, long *out)
{
  for (int i = 0; i < count; i++)
    out[i] = v[i];
  return 1;
}
static int control_bump(void) { return (int) ++control_global; }
static int control_read(const long *p) { return *p != 0; }
static int control_set(long *p) { *p = 1; return 1; }
static int control_own_locals(const char *v)
{
  long n[2];
  return control_parse_ints(v, 2, n) && n[0] == n[1];
}
long control_use(long v);

long dcheckgate_control(const char *v, long *heap)
{
  long n[2], k = 0, m = 0, w[2], scratch[2], q = heap[1];

  DCHECK(control_parse_ints(v, 2, n), "positive: an out-array the return reads, display.c's shape");
  DCHECK(control_set(&k), "positive: a local's address handed to a writer");
  DCHECK(m++ >= 0, "positive: an increment of a local read below");
  DCHECK(control_bump(), "positive: a condition calling a callee that writes a global");
  DCHECK(control_set(heap), "positive: a callee that writes the caller's memory");
  DCHECKF(v != NULL, "positive: a message argument that fills a local read below %d", control_parse_ints(v, 2, w));
  DCHECKF(k >= 0, "negative: a message argument that writes a global only before an abort %d", control_bump());
  DFAILF("negative: a DFAILF argument that writes a global only before an abort %d", control_bump());
  DCHECK(control_read(&k), "negative: a local's address handed to a reader");
  DCHECK(control_parse_ints(v, 2, scratch) && scratch[0] == scratch[1], "negative: the assert's own scratch");
  DCHECK(strlen(v) > 0 && memcmp(v, "a", 1) != 0, "negative: C library readers");
  DCHECK(control_own_locals(v), "negative: a callee that writes only its own locals");
  DCHECKF(q == heap[1], "negative: reads only, %ld", q);
  return control_use(n[0] + k + m + w[0]);
}
