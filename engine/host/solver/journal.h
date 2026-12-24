/* solver/journal.h — a path's input journal: what it was handed that its own code did not compute, so that a
 * re-execution is handed the same.
 *
 * An entry is written when the path is handed the input, and states the point of the path's reply clock the input is
 * due at. Where the path takes it follows from that point, its clock and its decision record, all of which a replay
 * computes again, so no entry says it. Entries of one kind stand in the order they came.
 *
 * The rows are shared: a fork's arm, a search's route and a candidate on it name one immutable list, which a further
 * entry extends for its writer alone.
 *
 * Named residual. Not covered: a reply (Flow's `trail`), a message (`deliv_log`), a peer's operation (`op_log`) and an
 * act of the person's (`person`), which stand in logs of their own that state where the path took them. Next diff
 * builds: the reply's entry. Absence shows as: a log of inputs on the Flow beside this one. */
#ifndef ENGINE_HOST_SOLVER_JOURNAL_H
#define ENGINE_HOST_SOLVER_JOURNAL_H

#include <stdbool.h>
#include <stdint.h>

typedef enum {
    /* A document joined the path's agent (engine.c's engine_join_document_parse): `name` its world-registry handle. */
    JOURNAL_JOIN,
    /* The trusted zone refused a request the path parked: `name` the park slot, `text` the request as `method url`
       and the zone's reason. */
    JOURNAL_REFUSAL,
    JOURNAL_KINDS
} JournalKind;

/* `due` is the reply clock the input lands at. `text` is NULL where the kind states none; a push copies it. */
typedef struct JournalEntry {
    uint64_t name;
    int64_t due;
    const char *text[2];
} JournalEntry;

typedef struct JournalRow JournalRow;
/* `foreign`: another build's run recorded the path, or one on another baseline, so a replay finds an entry by what it
   says and not by where the recording stood (engine.c's refusal_answer), and may leave the path (flow_resume_leave).
   `left`: the path, or one it was forked from, did, so it may be one another member stands on. */
typedef struct Journal {
    JournalRow *newest[JOURNAL_KINDS];
    bool foreign, left;
} Journal;

void journal_push(Journal *j, JournalKind k, JournalEntry e);
/* `dst` names `src`'s entries of kind `k` in place of its own; of every kind. */
void journal_share_kind(Journal *dst, const Journal *src, JournalKind k);
void journal_share(Journal *dst, const Journal *src);
/* Leaves out the entries of kind `k` whose name is past `last`, which a path that left its recording never meets. */
void journal_cut(Journal *j, JournalKind k, uint64_t last);
/* Gives every entry back and leaves an empty journal. */
void journal_release(Journal *j);

int  journal_n(const Journal *j, JournalKind k);
/* Entry `i` of kind `k`, 0 the first that came; borrowed while `j` holds it. In the logarithm of the count. */
const JournalEntry *journal_at(const Journal *j, JournalKind k, int i);
/* The entry of kind `k` named `name`, or NULL. In the logarithm of the count where names come nearly in order. */
const JournalEntry *journal_find(const Journal *j, JournalKind k, uint64_t name);

/* The rows standing now and the bytes they hold, every journal's. */
void journal_census(long *rows, long *bytes);

#endif
