/* A text for the tests a path passed of one value: the domain of what it decided, by example. See input_text.c. */
#ifndef ENGINE_HOST_SOLVER_INPUT_TEXT_H
#define ENGINE_HOST_SOLVER_INPUT_TEXT_H

#include <stdbool.h>

/* What a decision was about: the String itself, the number it spells, or its length. */
typedef enum { INPUT_TEXT, INPUT_NUMBER, INPUT_LENGTH } InputRead;
/* What a path decided of one value: `truth`, its ToBoolean, -1 undecided; `equals`, what it was equal to, NULL for none;
   `not_equal`, the texts it was not; and the interval an ordering left it. Its
   strings are borrowed. */
typedef struct {
    InputRead read;
    int truth;
    const char *equals;
    const char *const *not_equal;
    int n_not_equal;
    bool has_lo, lo_incl, has_hi, hi_incl;
    double lo, hi;
} InputFact;

/* Whether every one of the `n` facts holds of the String `text`. */
bool input_facts_hold(const InputFact *f, int n, const char *text);
/* A String that begins with `lead` (0 for none; the empty one has none) and of which every fact holds, malloc'd; NULL where
   none was found. */
char *input_text_of(const InputFact *f, int n, char lead);

#endif
