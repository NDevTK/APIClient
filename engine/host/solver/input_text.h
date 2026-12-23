/* The text a candidate delivers at an attacker's source so that the tests a path passed of its pieces hold. See input_text.c. */
#ifndef ENGINE_HOST_SOLVER_INPUT_TEXT_H
#define ENGINE_HOST_SOLVER_INPUT_TEXT_H

#include <stdbool.h>

/* What one test read of the source: a String, the number a String spells, or a String's length. */
typedef enum { INPUT_TEXT, INPUT_NUMBER, INPUT_LENGTH } InputRead;
/* What a path decided of one value it computed from a source: `of`, that value's display (`{location.search}.slice(1)`);
   `truth`, its ToBoolean, -1 undecided; `equals`, the text it was equal to, NULL for none; `not_equal`, the texts it was not;
   and the interval an ordering left it. `lead` is how many units of the source's delimiter the value holds before the
   component. Borrowed. */
typedef struct {
    const char *of;
    InputRead read;
    int lead, truth;
    const char *equals;
    const char *const *not_equal;
    int n_not_equal;
    bool has_lo, lo_incl, has_hi, hi_incl;
    double lo, hi;
} InputFact;

/* The component's text under which every fact of `f` would hold, malloc'd: empty where the component left empty passes them
   all, NULL where none was found. An element of a list the page split by a separator is put in its place among fillers, and
   every other operation is taken to leave the text as it is. It is a guess, since an operation's name is not what it does;
   the candidate's run decides (concolic_path_asks). `lead` is the delimiter the source's read begins with, 0 for none. */
char *input_text_for(const InputFact *f, int n, char lead);
/* What value `src`, a source's or a derivation's display (`{location.search}.slice(1)`), reads of its source. */
InputRead input_read_of(const char *src);

#endif
