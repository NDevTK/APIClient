/* What a tested value is made of, seen by running the page on a probe: which unit of an address component each unit of the
 * value came from. A route whose path passed tests of values computed from a component (concolic_path_asks) runs its first
 * candidates with input_probe as that component's example, still unknown to the page, so the path's own arms are taken while
 * the real operations compute each tested value from the probe. The units they left say where the text a test asks for goes in
 * the component. No operation is named: one that is no map of units shows by its value, and the ask has no answer. */
#ifndef ENGINE_HOST_SOLVER_INPUT_MAP_H
#define ENGINE_HOST_SOLVER_INPUT_MAP_H

#include <stdbool.h>
#include <stddef.h>

#include "solver/concolic.h"
#include "solver/hash_index.h"
#include "solver/input_text.h"

/* One tested value: its identity, the place in the program that tested it (`site`, the call path's hash), whether an arm over
   it went `against` the visit's own, what the path decided of it (`f`, its strings owned here), and where a program or a search
   was asked of it (`searched`) the text its string domain composed (`composed`, NULL for none, or not yet; `compose`, still to
   run). Then what the probe's run made of the value tested there: its text (`seen`) or its number, and the longest text it was
   computed from (`held`); `matched`, 2 where that value has this very identity and 1 where the place alone is the same, since
   what a value is made of may depend on the path. Owned. */
typedef struct {
    char *ident;
    uint64_t site;
    bool against, searched;
    InputFact f;
    ConcolicCompose *compose;
    char *composed;
    char *seen, *held;
    bool is_number;
    double number;
    int matched;
} InputPiece;
/* The tests of one component: its base source, the source its read answers (the base where no getter reads it), and the
   delimiter that read begins with (0 for none). */
struct InputAsk { char *base, *src; char lead; InputPiece *p; int n; };
/* The asks of one route, and every value its probes' runs computed, by identity: its text or its number, and the longest text
   among what it was computed from. Owned. */
typedef struct { char *ident, *text, *held; bool is_number; double number; } InputSeen;
struct InputProbe { InputAsk *ask; int n; InputSeen *v; int nv, vcap; HashIndex by_ident; bool settled; };

/* The component's text the probe runs with, without its delimiter: every letter and digit once, a run of them first, then
   the separators pages split at between the rest, the commonest repeated. */
extern const char INPUT_PROBE[];
/* What a component that begins with `lead` (0 for none) reads as under the probe, malloc'd, and whether `read` is that. */
char *input_probe_read(char lead);
bool input_is_probe(const char *read);
/* In a probe's run: a value was given the identity `ident`, composed of `fields`; one was computed, its String `text` or NULL
   and its `number`; and the value `ident`, computed from the component `base`, was tested at `site`. */
void input_probe_composed(InputProbe *p, const char *ident, const char *const *fields, int n);
void input_probe_made(InputProbe *p, const char *ident, const char *text, double number);
void input_probe_tested(InputProbe *p, const char *base, const char *ident, uint64_t site);
/* What the component's read must answer for the tests of `a`, malloc'd: for all of them, else for those against the visit
   alone, since the write may be reached over the others' other arm. A test whose value the probe's run shows as no text (a
   Boolean, a list) is passed over. NULL where nothing shows such a text. It is a proposal: a candidate delivers it, and its
   run takes the arms the page takes. */
char *input_ask_solve(const InputAsk *a);
void input_probe_add(InputProbe *p, InputAsk a);   /* owns `a` */
/* The asks are answered: forgets the values computed, and takes no more. The worlds that read the probe read it on. */
void input_probe_settle(InputProbe *p);
void input_probe_free(InputProbe *p);   /* what it holds, for one the caller allocated or NULL */
/* Copies the strings of `f` into the piece, which borrows nothing after. */
void input_piece_own(InputPiece *p);

#endif
