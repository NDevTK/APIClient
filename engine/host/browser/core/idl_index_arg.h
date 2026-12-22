/* An `unsigned long` argument that names a position in a collection, as `list.item(i)` has, when it is known
   and when it is unknown input. The indexed property behind `list[3]` is core/idl_indexed.h's.

   An argument belongs here when the algorithm tells `npositions` of its values apart and gives all the others
   one answer: an index with a past-the-end world, or a CharacterData count with everything past the end of the
   data. A bitmask does not. The caller states the answer for the others (null, an empty string, an
   IndexSizeError). */
#ifndef ENGINE_HOST_BROWSER_CORE_IDL_INDEX_ARG_H
#define ENGINE_HOST_BROWSER_CORE_IDL_INDEX_ARG_H
#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/idl_name_chain.h"

/* What one link asks, and the operation half of its constraint key: the value is exactly this position. The
   other half is the value's own identity. No member's name is in it, because two members asked over one value
   ask one question: with two keys a flow could answer `index == 0` to one and `index == 3` to the other. */
#define IDL_INDEX_PREDICATE "Web IDL §3.2.4.6 unsigned long (index is"
IDL_NAME_CHAIN_SPELLS(IDL_INDEX_PREDICATE, IDL_NAME_CHAIN_U32_BYTES);

/* The state of a member that asks. `next` is the position the next link asks about, which a park keeps; `key`
   is core/idl_name_chain.h's. It holds no JSValue. A member with more state embeds this first. */
typedef struct {
    uint32_t        next;
    IdlNameChainKey key;
} IdlIndexChain;

/* The state's visit, which names nothing. A machine without a visit is refused at registration, since it could
   not be forked. */
void idl_index_chain_visit(JSContext *ctx, void *state, JSStepVisit *v);

/* Which position an unknown index is, asked as a chain of two-armed forks: `index == 0`, then 1, and so on. A
   chain exhausted is the past-the-end answer. Each link forks one sibling, and completion 0 is "no", so a flow
   with no example walks to the end and never claims a position.

   `npositions` is what the algorithm admits: the length where the bound is `index >= length`, the length + 1
   where it is `index > length`. With 0, nothing is asked. A position is a number and not a rank in the
   collection, so an answer stays true when the page changes the collection, and across a park.

   `algorithm` names the member in the asserts and never reaches the key.

   Returns 0 when answered: *ppast_end true, or false with *pindex the position. Any other value is a step code
   the caller returns. `index_v` is unknown input. */
int idl_index_chain_run(JSContext *ctx, JSStepHdr *hdr, IdlIndexChain *c, JSValueConst index_v,
                        uint32_t npositions, const char *algorithm, uint32_t *pindex, bool *ppast_end);

/* The number a converted index denotes, for an index that is not unknown. */
uint32_t idl_index_arg_known(JSContext *ctx, JSValueConst index_v, const char *algorithm);

#endif
