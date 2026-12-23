/* An attack over two pages of one origin, joined by a piece of browser state: one page's own code stores an attacker's
   input in it, and another page's code uses it. Two facts are proposed for a join, and execution decides: a page that
   writes a piece (state_chain_note_write), which this instance states to the zone, and a page that reads it, which the
   zone hands to an instance of the first (state_chain_set_readers). No trace of the value joins them: the member that
   wrote the piece goes on to the reader's page (engine.c's engine_open_reader), whose code runs there. See state_chain.c. */
#ifndef ENGINE_HOST_SOLVER_STATE_CHAIN_H
#define ENGINE_HOST_SOLVER_STATE_CHAIN_H

#include <stdbool.h>
#include <stdint.h>
#include "quickjs.h"

struct Flow;

/* The running flow's code stored `value` in the piece of state named `name`, as a read of it names it
   (`localStorage["k"]`, `sessionStorage["k"]`, `document.cookie`). A value no attacker's input is in is none of this
   component's; one stored on a path an attacker reaches (attack_reaches) is a row of state_chain_take. */
void state_chain_note_write(const char *name, JSValueConst value);

/* The pages that read a piece of state this instance's root page writes, stated by the zone before the frontier is seeded:
   pages of this origin whose load it holds, one `R<TAB>name<TAB>address` line each and after it an
   `H<TAB>name<TAB>sent<TAB>opened<TAB>framed` line for each header its server answers by (attack_set_seen). */
void state_chain_set_readers(const char *lines);

typedef struct { char *name, *address, *seen; } StateReader;
/* Whether the zone stated any. */
bool state_chain_readers(void);

/* The next reader the path of `f` can open: one whose piece `f`'s own code stored an attacker's input in since `f` was last
   asked about it, which this takes off. NULL for none. `*key` names the question, and `*window` is whether the attacker's page moves the window it
   opened there, since a session store is that window's own; otherwise it opens another. Borrowed. */
const StateReader *state_chain_reader_next(struct Flow *f, uint64_t *key, bool *window);

/* The headers the server of the reader's page at `address` answers by, as stated, or NULL where none is or no such page was
   stated to this instance. Borrowed. */
const char *state_chain_seen(const char *address);

/* The writes filed since the zone's take last reached them: the line STATE_TAKE_SPELLING and then one JSON row per line,
   `{"name":N,"source":S}`, S the attacker's sources in the value; "" for none. Whose page writes it is the zone's to say. The page is this file's until the next call. */
#define STATE_TAKE_SPELLING "state-writes/1"
const char *state_chain_take(void);
void state_chain_free(void);

#endif
