# The C stack is not a limit — trampolining and hooking

- All calls trampoline onto the heap stack; overflow on an unhooked path crashes loudly.
- The engine's own C keeps the same rule: no function reaches itself over structure a page can grow (nodes, rules, boxes, a value's nested functions, a nested object), because the page then chooses the C stack's depth and overflows it. A walk keeps its position on the heap. `engine/recgate.mjs` lists the cycles in a built binary, and the count of the project's own only falls.
- Call-site-resolved builtins (`.bind/.call/.apply`, spread, Proxy traps with their invariants) are resolved at the operator site.
- Continuation-holding builtins (array callbacks, `replace`, `stringify`, getters, reactions) are step machines declared at their definition (`JS_CFUNC_STEP_DEF`) and driven from the one C-function invocation point. The legacy `JS_Call` loop body is deleted in the same diff. No recognizer, allowlist or per-call-site predicate; an unconverted path is a `@WHY`. Widen one consumer at a time and build what the failures name.
- A step state is complete before anything can throw; a callback frame owns its arguments; exercise callbacks with a rest parameter. No data pointer in `JSCFunctionType`. A caller-supplied sentinel is supplied by a definition macro, not by convention.
- Generator/async drivers self-resume through `async_func_resume_run` on a preempt. Boot is the first forking flow over a pre-boot baseline.
