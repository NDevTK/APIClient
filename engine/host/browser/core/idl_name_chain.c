/* One link of a name-keyed elimination chain; the contract is in idl_name_chain.h. The caller keeps the
   enumeration, the comparison with the operand's example and the remainder's answer: each is a fact about its
   own set or its operand's type. */
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "solver/concolic.h"
#include "core/idl_name_chain.h"

/* The key's one spelling, for both storages. Recorded answers are filed under it, so one question must not have
   two. */
#define NAME_CHAIN_FMT "%s %s)"

/* What both entries ask of a caller. `has_key` and `has_answer` say that it gave them its storage. */
static void chain_ask_checks(JSValueConst over, const char *predicate, const char *member, int real,
                             const char *algorithm, bool has_key, bool has_answer)
{
    DCHECK(algorithm != NULL && algorithm[0] != '\0',
           "a name-keyed elimination link was asked for a member that did not name itself — the name is the "
           "ADDRESS every assert in this file reports, so an unnamed one aborts naming no site and sends its "
           "reader to a shared component instead of to the member that reached it");
    DCHECKF(predicate != NULL && predicate[0] != '\0',
            "%s asked an elimination link with no predicate — the predicate is half the composed constraint "
            "key, and an empty one files this question under a key that is the member name alone, which every "
            "other asker over the same unknown would collide with",
            algorithm);
    /* A page's name may be the empty string (`console.count("")`), so only an absent one is refused here. */
    DCHECKF(member != NULL,
            "%s asked an elimination link about a member that has no name — the whole of what this component "
            "is for is that a completion carries its NAME and never its rank, so an absent name is the one "
            "input for which there is nothing to compose and nothing sound to fall back on",
            algorithm);
    DCHECKF(has_key && has_answer,
            "%s asked an elimination link with nowhere to spell its key or nowhere to put its answer — the "
            "key's storage must be on the machine's state because step_fork_run keeps a BORROWED pointer to "
            "it that the driver reads after this returns",
            algorithm);
    /* A converted value names one member and is read directly; a link over one would fork on what is known. */
    DCHECKF(concolic_is(over),
            "%s ran a name-keyed elimination link over an operand that is NOT unknown external input — a "
            "converted value names exactly one member and is read directly, so a known value here means the "
            "caller routed the wrong arm and is about to fork over something it already knows",
            algorithm);
    DCHECKF(real == 0 || real == 1 || real == JS_OUTCOME_REAL_UNSTATED,
            "%s stated an example arm that is neither of this link's two nor the sentinel for having no "
            "example — a link is a two-armed question, and JS_OUTCOME_REAL_UNSTATED is what says the operand "
            "carries no example rather than a third completion",
            algorithm);
}

/* The fork, once the key is spelled. `op` is borrowed from the machine's state. */
static int chain_ask_fork(JSContext *ctx, JSStepHdr *hdr, JSValueConst over, const char *op, int real,
                          const char *algorithm, bool *pyes)
{
    int arm = 0, rc;

    rc = step_fork_run(ctx, hdr, over, op, 2, real, &arm);
    if (rc)
        return rc;   /* parked at the ask */
    DCHECKF(arm == 0 || arm == 1,
            "%s asked a two-armed outcome fork and was answered with an arm that is neither of them",
            algorithm);
    /* outcome 0 is "no" */
    *pyes = (arm == 1);
    return 0;
}

int idl_name_chain_ask(JSContext *ctx, JSStepHdr *hdr, IdlNameChainKey *key, JSValueConst over,
                       const char *predicate, const char *member, int real, const char *algorithm,
                       bool *pyes)
{
    int wrote;

    chain_ask_checks(over, predicate, member, real, algorithm, key != NULL, pyes != NULL);
    /* A decimal is never empty, so an empty name here is a buffer the caller did not write. */
    DCHECKF(member[0] != '\0',
            "%s spelled an EMPTY member name into an inline elimination key — this entry point's callers "
            "derive a name from the operand's own type (a uint32 always spells at least one digit), so an "
            "empty one is a name buffer nothing wrote and every call that reached here that way would file "
            "one question under one key",
            algorithm);
    wrote = snprintf(key->op, sizeof key->op, NAME_CHAIN_FMT, predicate, member);
    /* For a caller whose names are wider than it declared to IDL_NAME_CHAIN_SPELLS. The name ends the key, so a
       cut key would be another member's question. */
    DCHECKF(wrote > 0 && (size_t)wrote < sizeof key->op,
            "%s could not spell the member its question is about — the name is the tail of the constraint key, "
            "so a truncated one merges two members' questions into one and lets one link's record decide "
            "another's; declare this asker's widest name with IDL_NAME_CHAIN_SPELLS, and if it has none "
            "because the page supplies it, move this asker to IdlNameChainSuppliedKey, whose buffer is grown "
            "to the composition instead of being sized against a literal",
            algorithm);
    return chain_ask_fork(ctx, hdr, over, key->op, real, algorithm, pyes);
}

void idl_name_chain_supplied_visit(JSContext *ctx, IdlNameChainSuppliedKey *key, JSStepVisit *v)
{
    DCHECK(key != NULL && v != NULL, "a machine named a supplied elimination key with no key or no visitor — "
                                     "the visit is how a fork COPIES the buffer, so a machine that skips it "
                                     "hands its sibling a pointer into storage the parent's discharge frees");
    /* the visit copies `cap` bytes of `op` */
    DCHECK((key->op != NULL) == (key->cap != 0),
           "a supplied elimination key holds a buffer with no allocation size, or a size with no buffer — the "
           "two are written together by idl_name_chain_ask_supplied and the zeroed state a machine arrives in "
           "is NULL and 0, so a half-set pair means something wrote one of them directly");
    v->buf(ctx, (void **)&key->op, key->cap);
}

int idl_name_chain_ask_supplied(JSContext *ctx, JSStepHdr *hdr, IdlNameChainSuppliedKey *key, JSValueConst over,
                                const char *predicate, const char *member, int real, const char *algorithm,
                                bool *pyes)
{
    int need, wrote;

    chain_ask_checks(over, predicate, member, real, algorithm, key != NULL, pyes != NULL);
    /* Measured with the format that writes it (C11 §7.21.6.5: a null buffer with size 0 returns the length),
       then grown, so the key is never cut. */
    need = snprintf(NULL, 0, NAME_CHAIN_FMT, predicate, member);
    CHECKF(need > 0, "%s could not measure the constraint key its elimination link is about", algorithm);
    if ((size_t)need + 1 > key->cap) {
        /* Never shrinks, so `cap` stays the allocation the visit copies. */
        char *grown = js_realloc(ctx, key->op, (size_t)need + 1);

        CHECKF(grown != NULL, "%s could not allocate the constraint key its elimination link is about",
               algorithm);
        key->op = grown;
        key->cap = (size_t)need + 1;
    }
    wrote = snprintf(key->op, key->cap, NAME_CHAIN_FMT, predicate, member);
    DCHECKF(wrote == need,
            "%s spelled a different constraint key than it measured — the measure and the write are one format "
            "over one pair of arguments, so a difference means the member's bytes changed between them",
            algorithm);
    return chain_ask_fork(ctx, hdr, over, key->op, real, algorithm, pyes);
}
