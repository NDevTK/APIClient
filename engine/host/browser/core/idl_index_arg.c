/* An `unsigned long` argument that names a position, known and unknown. See idl_index_arg.h. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "solver/concolic.h"
#include "core/idl_args.h"
#include "core/idl_name_chain.h"
#include "core/idl_index_arg.h"

void idl_index_chain_visit(JSContext *ctx, void *state, JSStepVisit *v)
{
    (void)ctx; (void)state; (void)v;
}

int idl_index_chain_run(JSContext *ctx, JSStepHdr *hdr, IdlIndexChain *c, JSValueConst index_v,
                        uint32_t npositions, const char *algorithm, uint32_t *pindex, bool *ppast_end)
{
    double num = 0;
    int have;

    DCHECK(algorithm != NULL && algorithm[0] != '\0',
           "an index elimination chain was run for a member that did not name itself — the name is the "
           "operation half of the constraint key AND the address every assert in this file reports, so an "
           "unnamed one files its questions under a key no member owns and aborts naming no site");
    DCHECKF(pindex != NULL && ppast_end != NULL,
            "%s ran the index elimination chain with nowhere to put its answer — the chain has TWO answers "
            "and both are out-parameters, so a missing one is a world this member would never be told about",
            algorithm);
    DCHECKF(concolic_is(index_v),
            "%s ran the index elimination chain over an index that is NOT unknown external input — a "
            "converted `unsigned long` is idl_index_arg_known's to read and reaches its position directly, so "
            "a known value here means the caller routed the wrong arm and would fork over a number it has",
            algorithm);
    /* The example, read once per entry so every link below is decided against one reading. `have` is 0 for an
       unknown with no example, which leaves the real arm unstated. */
    have = idl_number_of(ctx, IDL_UNSIGNED_LONG, index_v, &num);

    for (;;) {
        uint32_t k = c->next;
        /* A position in decimal, the bound IDL_NAME_CHAIN_SPELLS checks in the header. */
        char name[IDL_NAME_CHAIN_U32_BYTES + 1];
        int real, rc;
        bool yes = false;

        /* Every position is eliminated. Web IDL §3.2.4.6 admits nothing below 0, so this is the past-the-end
           world, and it is the whole answer for an empty collection. */
        if (k >= npositions) {
            *ppast_end = true;
            return 0;
        }
        /* The conversion has run on the example, so the cast is exact. */
        real = have ? ((uint32_t)num == k) : JS_OUTCOME_REAL_UNSTATED;
        /* Named residual. Not covered: a link's fact reaches the flow's decisions and not the value's domain.
           Next diff builds: the pin and the exclusion solver/decide.c takes at a bytecode equality, taken over
           this operand's identity, as core/timing/timer.c's chain needs too. Absence shows as: `if (i === 3)`
           after an `item(i)` that answered position 3 forking both arms. */
        snprintf(name, sizeof name, "%u", (unsigned)k);
        rc = idl_name_chain_ask(ctx, hdr, &c->key, index_v, IDL_INDEX_PREDICATE, name, real, algorithm, &yes);
        if (rc)
            return rc;
        if (yes) {
            /* Nothing ran since the caller read its collection, so this position is in it. */
            *pindex = k;
            *ppast_end = false;
            return 0;
        }
        /* Advanced after the answer: a sibling was taken with the cursor here, and asks this position again. */
        c->next = k + 1;
    }
}

uint32_t idl_index_arg_known(JSContext *ctx, JSValueConst index_v, const char *algorithm)
{
    double d = 0;
    int have;

    DCHECK(algorithm != NULL && algorithm[0] != '\0',
           "a converted `unsigned long index` was read for a member that did not name itself — the name is "
           "the address the asserts below report, and without it a wrong conversion aborts naming no site");
    DCHECKF(!concolic_is(index_v),
            "%s read its `index` as a converted number when it is UNKNOWN external input — this is the read "
            "that owes C a real number and cannot have one, and the fork it needs instead is "
            "idl_index_chain_run",
            algorithm);
    have = idl_number_of(ctx, IDL_UNSIGNED_LONG, index_v, &d);
    DCHECKF(have,
            "%s got no number for an `index` this arm has already established is NOT unknown external input "
            "— idl_number_of answers 0 only for an unknown carrying no example, so a 0 here is a value that "
            "is neither a Number nor a concolic reaching a body whose declaration converts its index",
            algorithm);
    /* Web IDL §3.2.4.9's ConvertToInt gives an integer modulo 2**32, and +0 for NaN and the infinities. */
    DCHECKF(d >= 0 && d <= 4294967295.0 && d == (double)(uint32_t)d,
            "%s was given something that is not an `unsigned long` — §3.2.4.6's conversion result is the "
            "integer part taken modulo 2**32, so a value outside that range, or one with a fraction, means "
            "this argument was never converted by anything",
            algorithm);
    return (uint32_t)d;
}
