/* The assert family's audit regime, compiled with -DAPICLIENT_DCHECK_AUDIT=1 by engine/build.mjs `native audit`, never
   linked or run. Each expression a release build does not evaluate (a DCHECK's or DCHECKF's condition and
   message, a DFAILF's arguments) is compiled between two marker calls carrying one site id, so the gate reads
   in the program's own IR, after LLVM infers every function's memory effects, what that expression writes.
   The markers are `const`: they add no memory effect to the function that holds them. A CHECK's failure arm and
   an `abort()` are unreachable here, so an aborting path adds none either and an accessor that CHECKs still infers
   as a reader. Both check headers include <stdlib.h> before this one.
   A DFAIL's message is evaluated in release too (quickjs-gap.h), so it is evaluated here outside any region. */
#ifndef QUICKJS_DCHECK_AUDIT_H
#define QUICKJS_DCHECK_AUDIT_H

__attribute__((const, nothrow)) int apiclient_dcheck_audit_enter(const char *file, int line, int id);
__attribute__((const, nothrow)) int apiclient_dcheck_audit_leave(int id, ...);

#define APICLIENT_DCHECK_AUDIT_SITE(id, ...) \
  do { if (apiclient_dcheck_audit_enter(__FILE__, __LINE__, id)) \
         (void) apiclient_dcheck_audit_leave(id, __VA_ARGS__); } while (0)

#define DCHECK(cond, msg)  APICLIENT_DCHECK_AUDIT_SITE(__COUNTER__, !!(cond), (msg))
#define DCHECKF(cond, ...) APICLIENT_DCHECK_AUDIT_SITE(__COUNTER__, !!(cond), __VA_ARGS__)
#define DFAIL(msg)         ((void) (msg))
#define DFAILF(...)        APICLIENT_DCHECK_AUDIT_SITE(__COUNTER__, 1, __VA_ARGS__)
#define DCHECK_PRICED(msg) ((void) 0)

#define abort() __builtin_unreachable()

#define CHECK(cond, msg)   do { if (!(cond)) { (void) (msg); __builtin_unreachable(); } } while (0)
#define CHECK_FAIL(msg)    do { (void) (msg); __builtin_unreachable(); } while (0)
#define CHECKF(cond, ...)  do { if (!(cond)) { (void) sizeof (__VA_ARGS__); __builtin_unreachable(); } } while (0)
#define CHECK_FAILF(...)   do { (void) sizeof (__VA_ARGS__); __builtin_unreachable(); } while (0)

#endif /* QUICKJS_DCHECK_AUDIT_H */
