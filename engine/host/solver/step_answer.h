/* What one scheduler step (engine_sched_step, and qjs_step over it) answers its host. A host keeps the answers
   apart: a yield and a stall ask for opposite things, and only the engine knows which it meant. This header is
   the one statement of them; the engine (solver/engine.h) and a host that includes no engine header (host/)
   both read it. */
#ifndef APICLIENT_STEP_ANSWER_H
#define APICLIENT_STEP_ANSWER_H

/* The frontier is empty and the session's hooks are uninstalled. */
#define ENGINE_STEP_DONE   0
/* The session is live and every flow is where it was. */
#define ENGINE_STEP_YIELD  2
/* Every flow has run as far as it can, but some are parked on something only the host can supply (a reply the
   sandbox cannot fetch). The session stays live and parked flows keep their snapshots; the host supplies what is
   owed (engine_host_owes) and steps again. A stall is a bill: stepping again without paying converts nothing into
   work, so a driver treats an unpaid stall as its terminator, never a step count. */
#define ENGINE_STEP_STALLED 3
/* The frontier is being written down (engine_request_park, or a session ending over members that rest on refusals)
   and the pass rested. Nothing runs and nothing may arrive: a record handed now could be for a member already
   written. The host reads the step's notices, hands the instance nothing and steps again, until DONE. */
#define ENGINE_STEP_PARKING 4

#endif
