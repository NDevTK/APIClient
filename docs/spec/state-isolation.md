# State isolation — per-flow COW delta

This file holds rules moved verbatim from CLAUDE.md, which points here. They bind every change in this area; read this file before working in it.

- Each flow owns the heap slots and DOM nodes it wrote, layered over a shared baseline. Context switches swap deltas; any number of flows interleave mid-write. The delta captures mutations and creations across the JS heap and the Lexbor DOM — one primitive for isolation, snapshot, eviction and resume.
- The document is per-flow. The browser owns the DOM API; the solver (`solver/dom_cow.c`) owns time-travel state, captured at writes.
- A component's own C record time-travels via `cow_capture_host_record` in its accessor, whose layout matches its finalizer. Raw byte capture is for POD latches only.
- Platform data a flow queues is a JS value, never malloc'd C.
- Only shared baseline state is captured; flow-local creations are skipped. Iterations over opaque input fork per iteration. Large shared accumulation is a chain of per-iteration flows. Async state rides the delta.
- A flow torn down while it is not switched in (a sale, a shed, a release) frees what it owns and writes into no world; a flag a spec algorithm raises is lowered on that algorithm's own exits.
- A record as old as its holder that the first flow to ask materializes (a lazy wrapper, a per-node or per-document side record, a shared inert document) is a realization: it is made inside `JS_FlowRealizeBegin`/`JS_FlowRealizeEnd`, so its births retire no flow's work and take no creation ordinal, since which flow asked first is no fact of any path.
- A derived cache is legitimate when its lifetime cannot see a write that would invalidate it — scoped to a job that holds the thread, or captured per flow. A re-derivable cache is shed on fork and cold park, never copied.
