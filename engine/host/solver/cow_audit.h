/* The copy-on-write audit: every flow's turn checked for a write to shared state that its delta did not capture.
 *
 * With every delta off, a shared heap thing reads the same before a flow's turn and after it, because the flow's
 * switch-out put back everything its delta holds. A thing that reads otherwise was written by a path that asked no
 * capture hook, and every other world now reads that write. quickjs.h's JS_CowAuditTake states what is shared, what a
 * fingerprint reads and what no audit covers. Two heap walks a turn: a mode a fixture run asks for (test_forced's
 * --audit-cow), never on by itself. */
#ifndef ENGINE_HOST_SOLVER_COW_AUDIT_H
#define ENGINE_HOST_SOLVER_COW_AUDIT_H

#include <stdint.h>

#include "quickjs.h"

#if APICLIENT_DEV
/* Turns the audit on for the session about to begin. */
void cow_audit_enable(void);
int  cow_audit_on(void);
/* The two ends of a turn, each with no flow switched in and the baseline shown. `fork_gen` is the generation of the
   entering flow's last fork (cow_delta_fork_gen); `serial` names the flow in the report. */
void cow_audit_open(JSContext *ctx, uint32_t fork_gen, uint64_t serial);
void cow_audit_close(JSContext *ctx);
/* The turn wrote `thing` as the engine's own record (cow_engine_write_begin), which every world reads by design. */
void cow_audit_engine_wrote(const void *thing);
/* Prints one `@COWLEAK` line per kind of difference met, by class, part and property, and one `@COWAUDIT` line with
   the turns and things audited, the differences that were engine records, and the classes no fingerprint reads.
   Answers how many kinds differed. */
long cow_audit_report(JSContext *ctx);
#endif

#endif
