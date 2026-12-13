# The C stack is not a limit — trampolining and hooking

This file holds rules moved verbatim from CLAUDE.md, which points here. They bind every change in this area; read this file before working in it.

- All calls trampoline onto the heap stack; overflow on an unhooked path crashes loudly.
- Call-site-resolved builtins (`.bind/.call/.apply`, spread, Proxy traps with their invariants) are resolved at the operator site.
- Continuation-holding builtins (array callbacks, `replace`, `stringify`, getters, reactions) are step machines declared at their definition (`JS_CFUNC_STEP_DEF`) and driven from the one C-function invocation point. The legacy `JS_Call` loop body is deleted in the same diff. No recognizer, allowlist or per-call-site predicate; an unconverted path is a `@WHY`. Widen one consumer at a time and build what the failures name.
- A step state is complete before anything can throw; a callback frame owns its arguments; exercise callbacks with a rest parameter. No data pointer in `JSCFunctionType`. A caller-supplied sentinel is supplied by a definition macro, not by convention.
- Generator/async drivers self-resume through `async_func_resume_run` on a preempt. Boot is the first forking flow over a pre-boot baseline.
