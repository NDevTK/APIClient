# Layout as a step machine

Layout is a pass over page-grown input, so it yields at the work quantum and parks and resumes hot or cold like
every other pass. This file states how. `engine/host/browser/core/layout/layout_job.h` holds the mechanism's
contract. The code's named residuals there and in `engine/residuals.mjs` hold what is not built yet.

## The invariant

Layout never recurses on the C stack. Its frames are layout questions held on the job's heap stack. A body runs
only from the drive loop (`block_flow_drive_deferred`). The drive loop runs only under the owning step machine's
resting drive. No body calls the drive loop, and no ask runs a body. So during layout the C stack holds the
step machine, its resting drive, one body and that body's asks. Each ask is a memo probe or a push. The depth is
the same whatever the box tree.

The static form of the invariant is `engine/recgate.mjs`: no layout function reaches itself through direct calls.
Each conversion below removes the direct call it replaces. Its progress is read as recgate's cycle count, and as
the member count of the component holding `bf_box`. That component is one cycle, so the count falls only when
the component dissolves.

## The frame

A frame is one stacked question: kind, element, parameter and the grid/flex sizing context it was asked in.

- **Body with a page-grown loop.** This covers a child list, a line's items, a table's cells and a flex line's
  members. The entry or the formatting context's record holds a cursor at the step the body stopped at. Today
  that is `LayoutBfCursor` for a §9.4.1 stack, `IsHeld` for an intrinsic measurement, and the line box record's
  fills. A body resumes at its cursor.
- **Body whose own work is one box's.** It re-runs from its start, and the memo serves its finished asks.

So the resumable state of a formatting context is the question that lays it out, plus its record in the job.
A cursor names DOM nodes. It stays valid across a rest because no DOM write happens while a driven job is alive
in its flow's member call. `solver/dom_cow.c` asserts this.

## Suspend and the quantum

1. An ask that misses pushes its question as suspended and answers "not yet".
2. The asker propagates "not yet" to its own body.
3. That body stages its cursor and suspends (`layout_job_suspend`).
4. The drive loop computes the topmost suspended question.

The resting drive stops when the activation's engine work reaches the rest unit, `REST_UNIT_LAYOUT_WORK` in
`solver/rest_unit.c`. Layout runs no opcodes, so that work is its host work, charged in the opcode unit by its
input as it happens (`thread_work_charge`): a question body by the box, a line box fill by its items and box
metrics, a scan by one style ask per element whose match it closes, a cascade build by its selector tests. A
served read charges nothing, so a body re-run after a rest, which reads again what it read before, adds no work. A body, a fill
or a scan reads `layout_job_allowance_spent` before each step and holds its place where it answers true. No count
of boxes, items or elements decides a rest, so a rest falls at the same work on every page and on every host.

The unit is chosen in work as every rest unit is. Its ceiling is bound (2): one activation, plus the body past
its last check, which the drive cannot interrupt, plus its driver's own reads, stays under the scheduler's
slice; a quarter of the slice in force (`quantum_slice_work`) leaves the other three quarters for those, so a
driver that states a smaller slice (test_forced's `--slice-work`) gets layout rests at its scale. Its floor is a rest's cost: a
yield, a re-rank and a re-entry whose suspended bodies re-run their asks against the memo. That cost is not
work, so a finer unit buys a nearer offer the ceiling already bounds with CPU the currency does not see; the
unit is the ceiling's. The cascade's rule and emit counts (`REST_UNIT_CASCADE_RULES`, `REST_UNIT_CASCADE_EMITS`)
still stop an activation beside the work; they are the cascade's to move into work.

At a rest, `layout_job_leave` asserts the job holds only suspended entries, so a rest carries no C state.

## What is converted, in order of the cut it makes

Every converted path deletes its old direct call in the same diff. The greedy vertex cut of recgate's component
names the hubs: `used_value_content_px`, `uv_operands_ask`, the drive loop, `used_value_px`, `th_heights`,
`get_place_through`, `flow_border_box_origin_ask`, `intrinsic_inline_sizes`, `uv_pass_size` and
`block_flow_auto_height_ask`.

1. **Held asks that call a child's ask directly** become stacked kinds, and the child's ask pushes. Examples:
   - intrinsic sizes: `intrinsic_inline_sizes_ask` with `is_block_context_steps`, `is_table_steps`,
     `is_run_steps` and the flex measurement;
   - the origin arms of `flow_border_box_origin_ask`;
   - `uv_operands_ask` with `container_selector_extents_ask`;
   - table heights;
   - float placement.

   Their callers already answer "not yet". Their held records already resume.
2. **Open-chain kinds** become stacked kinds whose answer the memo holds, and their reader a served read of that
   answer. `LAYOUT_Q_USED_VALUE_PX` is one: its body asks the length's exact operands, one question per
   ancestor on the containing-block chain, and each reader inside layout asks the lengths it reads before
   `used_value_px` reads them. `LAYOUT_Q_UV_SIZED` is still computed per read.
3. **Read twins** are readers with a nested synchronous drive, such as `block_flow_auto_height`,
   `intrinsic_inline_run_sizes`, `block_flow_establishes_inline_context` and `flow_border_box_origin`. Inside
   layout, the caller takes the answer from its ask through an out parameter, so no separate read can be reached
   unasked. The synchronous drive stays only at entries outside layout. Each of those entries moves under a
   step machine's resting drive: rendering's measure, Intersection Observer's read, `scrollTop`/`scrollLeft`,
   the focus-area test and the intrinsic label width.
4. **Residency re-derivation** of a shed answer (`lj_rederive`, `intrinsic_inline_run_sizes_ask`'s `rederive`)
   runs a nested drive at the ask. It becomes a paid question that is pushed like a miss, and its body runs
   uncharged under the same drive.
5. **Diagnostics.** `box_subject` and `layout_question_ask` format from values already held and never build a
   cascade, so an abort message never lays out.

## Per flow, fork and park

**The job.** The job lives in its step machine's state (`layout_job_step_ops`). It is never module state.
A fork's clone is the empty job plus a kept selector decline, and both arms re-derive (`lj_restart`). A hot park
keeps the job in the parked step state.

**Cold park.** `layout_job_step_ops` has no `write`/`read` today, so a flow parked mid-layout is a
`stepField tree` gap, and it is rebuilt by re-execution from its recipe. The write to build is the job's shed form
(`layout_job_shed`):
- the paid keys;
- the suspended entries with their cursors;
- the sizing contexts;
- the in-progress parts of the placement, cascade, line box and intrinsic records.

Nodes are named as the flow graph names DOM nodes. The read rebuilds the job, and a paid key is re-derived in a
residency span, uncharged. So the resumed flow's work clock and rest points are the hot flow's.

**Across builds** only the recipe applies. Layout reads no nondeterministic input, so a re-execution reaches the
same rest.
