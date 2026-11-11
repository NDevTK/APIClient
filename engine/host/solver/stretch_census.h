/* The stretch census: every stretch of work a turn ran between two suspend-point offers (or between the turn's
 * bracket and its first or last offer), attributed to the arm the turn declared (solver/step_unit.h) and to the
 * pass that retired most of the stretch's work. A pass is one of quickjs.h's JSFlowWorkLedger shares or one of
 * core/timing/thread_work.h's kinds, so a wide stretch names the C component that held the thread. Work only:
 * the population, the attribution and both thresholds are functions of the flow's path. A report; nothing
 * reads it to decide.
 *
 * A stretch narrower than a hundredth of ENGINE_QUANTUM_WORK is counted nowhere: the census answers which
 * passes run without rest, and that is far below any stretch the question is about. */
#ifndef ENGINE_HOST_SOLVER_STRETCH_CENSUS_H
#define ENGINE_HOST_SOLVER_STRETCH_CENSUS_H

#include <stdint.h>

#include "solver/step_unit.h"

/* The turn's bracket opens: the ledger is read as the first stretch's opening. */
void stretch_turn_open(void);
/* A stretch of `work` units closes at a suspend-point offer, or at the turn's close (stretch_turn_close). */
void stretch_close(int64_t work);
/* The turn ends in `arm` with its tail stretch of `tail` units: the tail is closed and the turn's stretches are
   folded under the arm. */
void stretch_turn_close(int64_t tail, StepUnit arm);

/* The census's two rows, composed on the heap (composef's NULL contract): `stretchPassWidest`,
   {arm:{pass:widest}}, and `stretchPassOverruns`, {arm:{pass:[over the quantum, over a tenth of it]}}, each
   holding only the cells a stretch was attributed to. */
char *stretch_widest_json(void);
char *stretch_overruns_json(void);

#endif
