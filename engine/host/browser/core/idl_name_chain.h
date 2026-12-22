/* One link of a name-keyed elimination chain. An unknown reaches an algorithm that must decide which member of
   a set it names (a timer identifier, a collection position, a table key): one world for each member and one in
   which it names none. The caller asks a two-armed fork per member, in the order of its own enumeration, and
   this component spells and asks each one.

   A link's constraint key holds the member's own name and never its rank. The page changes these sets, so a
   rank replayed after a change names another member and nothing would notice: at a second `clearTimeout(id)`
   the map is one entry shorter. */
#ifndef ENGINE_HOST_BROWSER_CORE_IDL_NAME_CHAIN_H
#define ENGINE_HOST_BROWSER_CORE_IDL_NAME_CHAIN_H
#include <stdbool.h>
#include <stddef.h>

#include "quickjs.h"
#include "quickjs-step.h"

/* The composed key of an asker whose names have a bounded width. step_fork_run borrows the string and the
   driver reads it after the machine has returned, so the key lives in the machine's state. It is an inline
   array, which a fork copies with the state, so the machine's visit does not name it. IDL_NAME_CHAIN_SPELLS
   refuses a caller that does not fit; raise this size for it. */
#define IDL_NAME_CHAIN_OP_MAX 128

/* Embedded in the machine's step state. */
typedef struct {
    char op[IDL_NAME_CHAIN_OP_MAX];
} IdlNameChainKey;

/* The same key for an asker whose names the page supplies, which have no width to declare: the buffer grows to
   each composition, so no name is cut. `op` is owned and `cap` is its allocation; both are zero until the first
   question. The machine's visit names it through idl_name_chain_supplied_visit, or a fork's sibling reads a
   buffer its parent frees. */
typedef struct {
    char  *op;
    size_t cap;
} IdlNameChainSuppliedKey;

/* Names the supplied key's buffer in the embedding machine's visit. */
void idl_name_chain_supplied_visit(JSContext *ctx, IdlNameChainSuppliedKey *key, JSStepVisit *v);

/* the digits of 4294967295 */
#define IDL_NAME_CHAIN_U32_BYTES 10

/* Asserts at compile time, at file scope beside the predicate, that a caller's widest question fits the inline
   key. A cut key is another member's question, whose recorded answer would then decide this one. `predicate` is
   a string literal and `max_name_bytes` the widest spelling of a member's name; the 2 is the space and the
   closing parenthesis. */
#define IDL_NAME_CHAIN_SPELLS(predicate, max_name_bytes)                                                      \
    _Static_assert(sizeof (predicate) + (max_name_bytes) + 2 <= IDL_NAME_CHAIN_OP_MAX,                        \
                   predicate " plus the widest member name this asker can be handed does not fit "            \
                   "IdlNameChainKey::op — a truncated key names a DIFFERENT member's question and the flow "  \
                   "answers it with this one's record, so raise IDL_NAME_CHAIN_OP_MAX, or move this asker to " \
                   "IdlNameChainSuppliedKey if its member names have no width at all because the page "       \
                   "supplies them")

/* Asks whether the unknown `over` is the member named `member`. Returns 0 with `*pyes` written, or a step code
   that the caller returns unchanged: the flow is parked at the fork, whose sibling was copied there, so the
   caller's state is complete at the call.

   The key is `"<predicate> <member>)"`. A parked flow's answers are filed under it, so a caller's spelling is
   fixed once it lands: a new one orphans the answers recorded under the old. `predicate` names the question,
   and the caller decides whether the interface is part of it.

   `real` is the arm the operand's example takes, found by running the comparison, or JS_OUTCOME_REAL_UNSTATED
   for an operand with no example. `algorithm` is the member's spec identity, which every assert here reports.
   Outcome 0 is "no", the ordinary completion. */
int idl_name_chain_ask(JSContext *ctx, JSStepHdr *hdr, IdlNameChainKey *key, JSValueConst over,
                       const char *predicate, const char *member, int real, const char *algorithm,
                       bool *pyes);

/* The same link for a name the page supplies. `member` is borrowed for the call, since its bytes are copied
   into the key, and it may be the empty string. The key's format, the other parameters and the result are
   idl_name_chain_ask's.

   Named residual. Not covered: a name with U+0000 in it, which a C string cuts there. Next diff builds: a
   length beside `member` and an escape for that character in the key, which leaves every other key's spelling
   as it is. Absence shows as: `console.count(unknown)` with entries "a" and "a\0b" asking one question for
   both, so the world that names the second is missing. */
int idl_name_chain_ask_supplied(JSContext *ctx, JSStepHdr *hdr, IdlNameChainSuppliedKey *key, JSValueConst over,
                                const char *predicate, const char *member, int real, const char *algorithm,
                                bool *pyes);

#endif
