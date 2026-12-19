/* Time-travel points before a source read: a held snapshot of a flow standing at its first read of a declared
 * attacker source, which an @S candidate of that source forks from instead of re-running the document from the
 * pre-boot baseline.
 *
 * The cut-point rule is the delivery rule read backwards: a candidate's world answers every read of its source
 * with one delivered value, and an answer that has flowed into state cannot be re-answered, so a snapshot serves a
 * source only if it precedes that source's first read on its path. The reading machine parks before such a read
 * (source_cut_ask), flow_step forks a sibling at the same call site and holds it (flow_set_held), and the parent
 * reads and runs on; every flow forked from it afterwards references the cut.
 *
 * `refs` counts the lineage members carrying a cut and the searches holding it; at zero the standby is shed at the
 * next pick. A standby is re-derivable (its path replayed from the baseline is the same state), so RAM pressure, a
 * park and an exhausted frontier shed it unwritten, and a search holding a shed cut seeds from the baseline. */
#ifndef ENGINE_HOST_SOLVER_SOURCE_CUT_H
#define ENGINE_HOST_SOLVER_SOURCE_CUT_H

#include "solver/flow.h"

typedef struct SourceCut SourceCut;

/* The running flow has read declared source `src` (concolic_source_wrap's door): its history now holds a read a
   later delivery could not re-answer. No-op with no flow running or a flow already holding the read. */
void source_read_note(const char *src);
/* Whether `f`'s history read `src` before this instant. */
int  source_read_has(const Flow *f, const char *src);

/* Asked by a reading machine before it reads `srcs`: 1 when the running flow must park so a snapshot can be taken
   first (the machine returns JS_STEP_YIELD and asks again on re-entry), 0 to read now. A flow that cannot open a
   search (a candidate, a drive, a snapshot) or that holds work a held member must not carry is answered 0, as is a
   source already read or already cut on this path. A re-entry that finds its own ask still standing was not
   parked, and is answered 0 with the ask withdrawn (counted in source_cut_census). */
int  source_cut_ask(const char *const *srcs, int n);

/* The sources the running flow is parked to cut before, read by flow_step's ladder. */
int  source_cut_due(const Flow *f);
/* flow_step's half, after it assembled `standby` at `f`'s call site: make the cut, hold the standby, give `f` its
   reference and clear the ask. */
void source_cut_leave(Flow *f, Flow *standby);

/* The routed record `record`, stamped with the sender origin `origin`, due at `due` on the running flow's reply
   clock and emitted at the sender's point `sent`, was delivered on that flow (engine.c's flow_deliver, at the take):
   its log holds it with its occurrence, and the take lands an arrival slot named by record, origin and occurrence
   (decide_arrival_landed), where a replay delivers it again. */
void source_cut_note_delivery(const char *record, const char *origin, int64_t due, int64_t sent);
/* A frozen copy of `f`'s delivery log, taken with a search's route (solve.c's cand_learn_path); owned by the
   caller, freed with source_cut_log_free. */
struct SourceCutLog *source_cut_log_freeze(const Flow *f);
void source_cut_log_free(struct SourceCutLog *log);
/* An arm of `standby` on a frozen path of `path_len` decisions whose log is `log`: the arm holds each routed
   record the path delivered after the snapshot until its replay reaches the arrival slot the path's take landed,
   and any other until the replay has walked the whole path. */
void source_cut_hold_install(Flow *arm, const Flow *standby, const struct SourceCutLog *log, int path_len);
/* A stub about to be rebuilt by re-executing its recorded path of `path_len` decisions from the baseline: the
   messages its history delivered come from no code the replay runs, so they are returned for the caller to queue
   again ahead of the stub's undelivered ones, in delivery order, and each is held until the replay reaches the
   arrival slot its history's take landed; any other waits until the replay has walked the whole path. The stub keeps
   no log, which its replay writes again as it delivers. Answers NULL, and changes nothing, for a stub whose
   history delivered none; the caller owns and frees the log. */
struct SourceCutLog *source_cut_rebuild_hold(Flow *f, int path_len);
/* Whether the running flow `f` may deliver `record` from `origin`, the head of its delivery queue, now, as far as
   its recorded path decides: an arm of a snapshot by its hold, any other flow where its record took the delivery
   (decide_arrival_ahead), which a flow past its record's end takes at once. */
int  source_cut_delivery_ready(const Flow *f, const char *record, const char *origin);
/* The key the next delivery of `record` from `origin` lands its arrival slot under on `f`'s path (the take's
   decide_arrival_landed): its sender origin, text and occurrence. */
uint64_t source_cut_routed_key(const Flow *f, const char *record, const char *origin);

/* A fork's half (engine_sibling_assemble): `sib` inherits `parent`'s read sources, and its references to the
   lineage's cuts when it can still open a search. */
void source_cut_fork(Flow *sib, const Flow *parent);
/* flow_release's half: the read sources, the references, an outstanding ask, and a standby's place in its cut. */
void source_cut_flow_release(Flow *f);
/* A sale's half (flow_sale_end): the stub drops an outstanding ask, which its replay asks again at its parked
   coordinate, and keeps its references on its history's cuts, which its replay's prefix answers its reads from
   (source_cut_ask), its read sources, its delivery log and an open hold. A cut's standby is shed under RAM pressure
   whatever references it. */
void source_cut_flow_cold(Flow *f);
/* An unwritten stub's rebuild (flow_rebuild_begin): its read sources go, since its replay reads them again from the
   baseline; its cuts, its delivery log and an open hold stay, since the replay reads and delivers by them. */
void source_cut_flow_rebuild(Flow *f);

/* The cut on `f`'s path that precedes every read of `src`, or NULL. */
SourceCut *source_cut_of(const Flow *f, const char *src);
void source_cut_hold(SourceCut *c);
/* A search's reference (solve.c's cand_learn_path): source_cut_hold, and the cut is counted as served once. */
void source_cut_hold_search(SourceCut *c);
void source_cut_drop(SourceCut *c);
/* The held member, or NULL once shed. */
Flow *source_cut_standby(const SourceCut *c);

/* A standby to shed other than `keep`: one no lineage member or search refers to, or with `all` any. NULL when
   none is left. The caller releases it (engine.c), which detaches it from its cut. */
Flow *source_cut_next_shed(int all, const Flow *keep);

/* The cold tier's reads (cold.c's 'z' and 't' records): a cut's serial, unique for the process's life, whether a
   search has held it, and its sources (borrowed); a log's entries in delivery order, each with its sender origin,
   due point, sender's point and occurrence. */
uint64_t source_cut_serial(const SourceCut *c);
int source_cut_served(const SourceCut *c);
int source_cut_srcs(const SourceCut *c, char *const **srcs);
int source_cut_log_n(const struct SourceCutLog *l);
const char *source_cut_log_rec(const struct SourceCutLog *l, int i);
int source_cut_log_occ(const struct SourceCutLog *l, int i);
const char *source_cut_log_org(const struct SourceCutLog *l, int i);
int64_t source_cut_log_due(const struct SourceCutLog *l, int i);
int64_t source_cut_log_sent(const struct SourceCutLog *l, int i);

/* The cold tier's restore (cold.c): a cut whose standby was shed, rebuilt from its 'z' record with one reference
   the caller holds; and a restored member's read sources, cuts (each held once more), parked asks, delivery log
   and hold, onto a member holding none. */
SourceCut *source_cut_rebuilt(char *const *srcs, int n, int served);
void source_cut_restore(Flow *f, char *const *read, int nr, SourceCut *const *cuts, int nc, char *const *due, int nd,
                        const char *const *log, const char *const *log_org, const int64_t *log_due,
                        const int64_t *log_sent, const int *log_occ, int nl, int hold_on, int hold_end,
                        const char *const *held, const char *const *held_org, const int64_t *held_due,
                        const int64_t *held_sent, const int *held_occ, int nh);

/* An arm was forked off a standby for a candidate (engine_cut_arm). */
void source_cut_count_arm(void);
/* Lifetime counts: cuts taken, asks withdrawn because the read was re-entered unparked, standbys shed, candidate
   arms forked off a standby, and cuts a search ever held (`served`); and the high-water of standbys held at once
   (`heldPeak`), whose live count is taken minus shed; and routed records an arm delivered where its frozen path
   did (`holdsMet`). */
typedef struct { long taken, unparked, shed, arms, served, held_peak, holds_met; } SourceCutCensus;
SourceCutCensus source_cut_census(void);

#endif
