# Layout as a step machine

Layout is a pass over page-grown input, so it yields at the work quantum and parks and resumes hot or cold like
every other pass. This file states the design. The contracts are in `engine/host/browser/core/layout/layout_job.h`,
and what is not built yet is in that file's named residuals (`engine/residuals.mjs` lists them).

## The invariant

Layout never recurses on the C stack over the box tree. Its frames are layout questions on the job's heap stack.
A question is a kind, an element and a parameter (`layout_question.h`), asked in the grid and flex sizing context
that is open. Every kind has one body, in the table `BF_BODIES` (`block_flow.c`), and a body runs only from the drive
loop, `block_flow_drive_deferred`. So the C stack holds a driver, one body and that body's own functions, whatever the
depth of the tree.

The job (`layout_job.c`) holds the stack, a memo of answers keyed by question and sizing context, and the records whose
parts a pass fills in steps: line boxes, intrinsic sizes, the cascade and placement.

## Asks and reads

A body gets another box's number in one of two ways.

- An **ask** (`*_ask`) answers true with the value, or false for "not yet", and every caller up to the body returns
  the false. A step machine under a resting drive uses asks, since it returns to its own step.
- A **read** (`LAYOUT_READ`) answers a value. Where the memo holds none, the question is pushed and the run ends
  there: `layout_job_miss` takes the C stack back to the drive loop with one `longjmp`.

The drive loop then computes the top question and runs the body again. Every answer the body already met is served
from the memo, so the second run reaches the read that missed and passes it. Nothing runs after a miss, and no
value is made up for one. Code between a body and a read therefore needs no "not yet" path, and an operand list
beside a read, which would have to name exactly what the read reads, does not exist.

### Why it ends

A run ends with an answer, with a question pushed that the memo does not hold, or with the drive's allowance spent. The
questions of one document are finitely many (`layout_job.h` says why, contexts included), each is answered once, and an
answer is never withdrawn while its body's asker is on the stack. So each run that misses is followed by a run that
gets further. A question already on the stack is its own input and has no answer; the ask names the cycle in a `DFAIL`,
whose release arm answers zero or "none", so a release run neither loops nor ends the instance. The memo slot holds the
"on the stack" bit, so the test costs one probe. There is no cap on runs, questions or depth.

### What a run may hold

A `longjmp` runs no cleanup, so each thing a body holds is declared to the job in one of four ways.

| Held | Declared by | At a miss |
| --- | --- | --- |
| A temporary block | `layout_job_scratch_alloc`, freed by its frame | the drive loop frees it |
| Another component's object | `layout_job_hold_begin` | its `release` runs |
| A record's step | `layout_job_commit_begin`, around the writes | a miss inside is a `DFAIL` |
| The contexts a held pass read | `layout_job_reads_begin` | they are added to the pass's record |

Every run ends with a check in a dev build: the C heap grew by what the commits kept, and by nothing else. An
allocation outside the table above is reported with its body. The sizing context, the drive and the thread-work span
are the drive loop's to restore, and a miss with no body running is a `CHECK`.

## Work stays linear

A body whose work is one box's runs again from its start. A body with a page-grown loop (a child list, a line's
items, a table's cells) would make each miss cost the loop again, so it holds its place:

- a §9.4.1 stack stages a cursor at each step boundary (`LayoutBfCursor`);
- a line box fill and an intrinsic measurement keep a held record, one step at a time.

A held step reads everything it needs and then writes. The writes are one commit, so a miss leaves the record at the
step's start, and the step runs again whole. A cursor and a record name DOM nodes. They stay valid across a rest
because no DOM write happens while a driven job is alive in its flow's member call, which `solver/dom_cow.c` asserts.

## Rests and the quantum

A step machine enters its job and opens a resting drive. The drive stops when the activation's engine work reaches the
rest unit, `REST_UNIT_LAYOUT_WORK` in `solver/rest_unit.c`. Layout runs no opcodes, so that work is its host work,
charged in the opcode unit by its input as it happens (`thread_work_charge`): a body by the box, a line box fill by its
items and box metrics, a scan by one style ask per element, a cascade build by its selector tests. A served read charges
nothing, so a body that runs again adds no work for what it reads again. A body, a fill or a scan reads
`layout_job_allowance_spent` before each step and holds its place where it answers true. No count of boxes, items or
elements decides a rest, so a rest falls at the same work on every page and every host.

The unit's ceiling is one activation plus what its driver cannot interrupt, kept under the scheduler's slice: a quarter
of the slice in force (`quantum_slice_work`). Its floor is a rest's cost, a yield and a re-entry whose bodies re-run
their reads against the memo, which the currency does not see; so the unit is the ceiling's. The cascade's rule and emit
counts (`REST_UNIT_CASCADE_RULES`, `REST_UNIT_CASCADE_EMITS`) also stop an activation.

At a rest `layout_job_leave` asserts that the job holds only suspended entries, so a rest carries no C state.

## Per flow, fork and park

The job lives in its step machine's state (`layout_job_step_ops`), never in module state. A fork's clone is the empty
job plus a kept selector decline, and both arms derive again. A hot park keeps the job in the parked step state.

A job may shed its answers under memory pressure and keep which questions were paid for. An ask of a paid question
derives it again in a residency span, uncharged, on a drive nested at the ask, one level deep, since inside the span a
paid question is pushed like any other. So a flow that shed keeps the work clock of one that did not.

A cold park writes no job: `layout_job_step_ops` has no `write` or `read`, and a flow parked in the middle of layout is
rebuilt from its recipe. Layout reads no nondeterministic input, so the re-execution reaches the same rest, in the same
build or another. `engine/replaygate.mjs` checks it by parking each document halfway.

## How it is measured

`engine/recgate.mjs` counts the cycles of the call graph in a dev binary, with `BF_BODIES`' entries as the drive loop's
edges. A cycle that crosses the table is a frame that opens a drive of its own above a body. A cycle that does not is
direct recursion, and `--why=NAME` prints the chain to cut: the box whose number closes it becomes a question.
