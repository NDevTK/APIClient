#ifndef ENGINE_HOST_FIXTURE_MIN_H
#define ENGINE_HOST_FIXTURE_MIN_H

/* MINIMAL ASan fixture (APICLIENT_ASAN_MIN=1) — the memory-sensitive CLONE/COW/verify paths ONLY, with tiny
   loops and few branches so the full ASan smoke's ~3-4x fork-tree blowup is avoided. This is the per-change
   memory gate (seconds under native ASan): forEach-callback deep clone (CONT_ARRAY_ITER), array-element COW
   capture, the generator-body fork + its dedup-REPLACE re-fork, and the @S candidate re-fire flows. Correctness
   /breadth is the emcc full smoke's job (node engine/build.mjs cow); this is purely "does the clone/free path
   corrupt memory." Keep it SMALL — every added branch multiplies the flow count and the ASan wall-clock. */
static const char HTML_MIN[] =
    "<!doctype html><html><body>"
    /* THE BASELINES ARE MINTED IN THIS <script> AND NOT BESIDE THEIR OWN `if`, for the reason the full
       document's first <script> spells out: a second `if (cfg.admin)` is REFINED rather than forked
       (solver/decide.c's `decide_arm` asks `concolic_branch_decided` first), so an object minted after the
       forEach branch below is flow-PRIVATE in every arm and the capture under it never runs. DECLARATIONS
       ONLY — this fixture is the ASan gate and an added BRANCH would multiply its flow count. */
    "<script>var cfg = { admin: state.admin };"
    " var owa = ['ow1B', 'ow2B']; var _sad = new Set();"
    " var _mm = new Map([['mmk1', 'base'], ['mmk2', 'base']]);"
    " var _sgi = (function*(){ yield 'sg1'; yield 'sg2'; })(); _sgi.next();"
    " var _agi = (async function*(){ yield 'ag1'; yield 'ag2'; })(); _agi.next();</script>"
    "<script>"
    "[1,2].forEach(function(e){ var w = cfg.admin ? 'feADMIN' : 'fePUBLIC'; fetch('/api/fefork?e=' + e + w); });"   /* forEach callback deep clone */
    /* array-element COW. Each arm overwrites its OWN slot and the read renders BOTH — see the full
       document's statement for why reading back only the slot you wrote makes a leak invisible. */
    "if (cfg.admin) { owa[0] = 'owA'; } else { owa[1] = 'owP'; } fetch('/api/owfork?a=' + owa[0] + '-' + owa[1]);"
    /* A generator suspended across a fork outside its body: `_sgi` is the baseline above, already past its first
       yield, so each arm's one `.next()` reads `sg2`. An arm resuming a record its sibling already advanced
       reads `undefined`. */
    "fetch('/api/genshare?v=' + _sgi.next().value + (cfg.admin ? 'A' : 'P'));"
    /* The same for an async generator: each arm's `.next()` enqueues on, and resumes, the baseline record. */
    "_agi.next().then(function(r){ fetch('/api/agenshare?v=' + r.value + (cfg.admin ? 'A' : 'P')); });"
    "delete globalThis.gdGone; globalThis.gdTag = cfg.admin ? 'gdADMIN' : 'gdPUBLIC';"   /* slot removal on the EXOTIC global — see the full document */
    " fetch('/api/gdel?v=' + globalThis.gdTag + (globalThis.gdGone === undefined ? 'gdSOLE' : 'gdLEAK'));"
    " delete globalThis.gdTag;"
    "eval(\"'\" + state.code + \"'\");"                    /* @S eval re-fire flow */
    "document.body.appendChild(document.createElement('div')).innerHTML = '<div>' + state.html + '</div>';"   /* @S innerHTML re-fire flow */
    "location.href = state.next;"                           /* @S location re-fire flow */
    "function* ggf(){ if (cfg.admin) { yield 'ggADMIN'; } else { yield 'ggPUBLIC'; } } var ggi = ggf(); fetch('/api/genfork?v=' + ggi.next().value);"   /* generator-body fork */
    "function* g2f(){ var a = cfg.admin ? 'A' : 'P'; var b = state.beta ? 'X' : 'Y'; yield 'g2:'+a+b; } var g2i = g2f(); fetch('/api/gen2fork?v=' + g2i.next().value);"   /* gen dedup-REPLACE re-fork */
    "function* gof(){ if (cfg.admin) { yield 'ofA'; } else { yield 'ofP'; } } var ofr=''; for (const x of gof()) { ofr += x; } fetch('/api/genofork?v=' + ofr);"   /* FOR-OF generator-body fork */
    "function* aff(){ if (cfg.admin) { yield 'afA'; } else { yield 'afP'; } } fetch('/api/afromfork?v=' + Array.from(aff())[0]);"   /* Array.from(GEN) consumer fork: the gen body branches while CONSUMED by Array.from on the tramp (CONT_ITER_CONSUME), so clone_deep_flow's gen-branch clones the JSIterConsume state -> both afA and afP */
    "function* spf(){ if (cfg.admin) { yield 'spA'; } else { yield 'spP'; } } fetch('/api/spreadfork?v=' + [...spf()][0]);"   /* [...GEN] spread consumer fork: same CONT_ITER_CONSUME machinery, SPREAD sink (append to the literal's array), forks mid-consume -> both spA and spP */
    /* OPAQUE ITERATION: `state.items` is unknown injected state, so LengthOfArrayLike over it has no answer -
       every length is a world, and the walk's bound is a CHAIN of per-position outcome forks
       (step_length_unknown). THIS STATEMENT IS RED, and each thing it has been red FOR is measured, because a
       row that names the wrong cause is what makes the next reader fix the wrong thing.
       FIXED: the constraint map's whole-map deep copy. Every fork copied the running flow's ENTIRE path
       constraint, so n positions cost O(n^2) bytes and the run died at the FIRST script in concolic.c's own
       CHECK. concolic.c is now a mutable head over refcounted immutable segments (cow.c's CowSeg pattern), so a
       fork costs O(1) - measured: the first script now completes and the walk runs.
       NOT the cause, though it was named as one: the per-position ask DOES return to the scheduler. The driver
       consults the preempt hook at every outcome fork (JS_PREEMPT_FORK, quickjs.c), so a yield is offered per
       position and the seam assertion's `asked == 0` never holds here.
       FIXED, and it was the reason this row read 227 seconds: the WALKING FLOW WAS NEVER OUTRANKED. flow_weight
       is reward + optimism - aging; the walker's reward is every endpoint it emitted EARLIER in this document
       while a fresh sibling starts at zero, and the aging that §scheduler says must sink "a monopolizer that
       burns CPU without emitting" was 1e-6 per SCHEDULER STEP - about 10^7 steps to give back ONE emission's
       worth of rank, and denominated in something the reward was not. So the scheduler was offered the yield,
       declined it, and re-picked the walker: 227 seconds of run with `switches` still at 1 and nothing else in
       the frontier ever dispatched. The charge is now MICROSECONDS OF THREAD TIME at the same 1e-6, i.e. one
       emitted finding per second held without emitting, so a flow that has emitted V findings and then stops
       falls below a never-run sibling after V + 1 seconds - and flow_best asserts that crossing rather than
       claiming it, so a rate that stops being commensurate crashes here instead of reading as a slow run. The
       227 seconds is the PRE-FIX measurement and is kept as the thing the unit is judged against; what the row
       costs now has not been re-measured, and the number to look at when it is is `switches`, which was 1.
       AND BEHIND THAT, the walk is unbounded by design (§NO BOUNDS: every length is a world and the walker
       takes the "longer" arm forever), so the frontier NEVER DRAINS. That was measured as this harness hanging,
       because its completion condition WAS that the frontier drains - a condition no document is obliged to
       meet. It is now the probe table (see it): the run ends when every statement this document makes has been
       answered, and the residue that is left over is real and is reported rather than waited on. What the tail
       needs after that is the mechanism engine.c already names at its own flow-compile OOM - a cold tier paging
       the lowest-value tail out of the live frontier - and on a NATIVE target nothing ever asks it to, because
       nothing refuses an allocation until the machine does (solver/reclaim.h owns that edge, and `sold` in
       @PROGRESS is what reports it). */
    "var _af = Array.from(state.items); fetch('/api/optiter?n=' + _af.length + '&a=' + _af[0] + '&b=' + _af[1]);"
    "if (cfg.admin) { _sad.add('sadA'); } else { _sad.add('sadP'); } fetch('/api/setaddfork?v=' + [...(_sad)][0]);"   /* SHARED-SET record isolation over the BASELINE `_sad` above: each arm's Set.add must be COW-isolated via the map_add capture (record removed by JS_MapDeleteRecord on unapply). The read is a POSITION, so the arm that runs SECOND reads the FIRST arm's token when the capture is missing -> EXACTLY 'sadA' and 'sadP' */
    "function* sef(){ if (cfg.admin) { yield 'seA'; } else { yield 'seP'; } } fetch('/api/setfork?v=' + [...new Set(sef())][0]);"   /* new Set(GEN) consumer fork: the Set consumer (CONT_ITER_CONSUME, SET sink) forks mid-consume; now fork-SAFE via the map_add COW capture -> both seA and seP */
    "if (cfg.admin) { _mm.set('mmk1','mmA'); } else { _mm.delete('mmk2'); }"
    "fetch('/api/mapmutfork?v=' + _mm.get('mmk1') + '-' + (_mm.has('mmk2') ? 'has' : 'gone'));"   /* SHARED-MAP overwrite/delete isolation over the BASELINE `_mm` above: one arm OVERWRITES its own key, the other DELETES a different one, and the read renders BOTH — so a missing map_mutate undo-log entry composes `mmA-gone` in either ordering -> EXACTLY 'mmA-has' and 'base-gone' */
    "(async function(){ function* afsf(){ if (cfg.admin) { yield 'afsA'; } else { yield 'afsP'; } } var out=[]; for await (var x of afsf()) { out.push(x); } fetch('/api/afsfork?v=' + out[0]); })();"   /* for-await(GEN) consumer fork: the sync gen body branches while driven by the async-from-sync consumer (CONT_ASYNC_FROM_SYNC) on the tramp — clone_deep_flow clones the JSAsyncFromSync state with a FRESH wrapper promise per arm -> both afsA and afsP */
    "function* paf(){ if (cfg.admin) { yield Promise.resolve('pafA'); } else { yield Promise.resolve('pafP'); } } Promise.all(paf()).then(function(a){ fetch('/api/paffork?v=' + a[0]); });"   /* Promise.all(GEN) consumer fork at index==0: the gen branches during the FIRST .next() before any element .then is attached (CONT_PROMISE_ALL) — clone_deep_flow clones the JSPromiseAll aggregate fresh per arm -> both pafA and pafP */
    "function* paf2(){ yield Promise.resolve('p0'); if (cfg.admin) { yield Promise.resolve('pf2A'); } else { yield Promise.resolve('pf2P'); } } Promise.all(paf2()).then(function(a){ fetch('/api/paf2fork?v=' + a[0] + '-' + a[1]); });"   /* Promise.all(GEN) consumer fork at index>0: the gen yields element 0 THEN branches (fork during .next() #2, index==1). The retained pre-fork element wrapper (p0) is RE-ATTACHED to the sibling aggregate -> BOTH arms resolve a[0]=='p0' AND their own a[1] (p0-pf2A and p0-pf2P) */
    "var _rr = 'x1y2'.replace(/\\d/g, function(d){ return cfg.admin ? 'rrA'+d : 'rrP'+d; }); fetch('/api/rerepfork?v=' + _rr);"   /* @@replace CALLBACK fork (JSReRep): an OBJECT searchValue dispatches to RegExp.prototype[@@replace], whose machine holds THREE things across each callback — the collected match array, the spec's captures List in its own block, and the StringBuffer accumulator with nextSourcePosition. The replacer branches on opaque state at the FIRST of two matches, so the sibling must get its own copy of all three or the second match lands in the wrong accumulator. Pure paths xrrA1yrrA2 and xrrP1yrrP2 both present => each arm substituted BOTH matches into its OWN buffer. */
    "var _red=[1,2].reduce(function(acc,x){ return acc + (cfg.admin ? 'rA' : 'rP') + x; }, 'r:'); fetch('/api/redfork?v=' + _red);"   /* reduce ACCUMULATOR fork (CONT_ARRAY_REDUCE): the reducer branches on opaque state mid-fold, so clone_deep_flow clones the JSArrayReduce accumulator per arm. The pure paths r:rA1rA2 and r:rP1rP2 both present ⇒ each arm threaded its OWN accumulator across both elements (never a shared/contaminated acc) */
    "var _tpj={toString:function(){ return cfg.admin ? 'tpA' : 'tpP'; }}; fetch('/api/toprimfork?v=' + ['x','y'].join(_tpj));"   /* MACHINE-MODE ToPrimitive fork: 23.1.3.18 Array.prototype.join coerces its SEPARATOR, so §7.1.1 ToPrimitive runs the page's toString ON THE TRAMP with the JSArrayJoin machine as the JSToPrim's OUTER requester — a machine that owns no frame and is reachable only through `outer`. The branch is INSIDE that toString. Both pure paths xtpAy and xtpPy present ⇒ tramp_cont_relink_outer cloned the machine as well as the sequence, so each arm finished its own join with its own separator (a shared machine would leave one arm's separator in the other's buffer, or free the cursor twice) */
    "function* gcf(){ if (cfg.admin) { yield 'gcA'; } else { yield 'gcP'; } } var gci=gcf(); fetch('/api/gcallfork?v=' + gci.next.call(gci).value);"   /* generator .next() driven via .call BYPASS: gci.next.call(gci) reshapes at do_forward_call to the [this=gen, f=next] shape and is now routed onto do_generator_tramp (not the js_generator_next drive-to-completion). The body branches -> both gcA and gcP, never a DFAIL */
    "function* gapf(){ if (cfg.admin) { yield 'gapA'; } else { yield 'gapP'; } } var gapi=gapf(); fetch('/api/gapplyfork?v=' + gapi.next.apply(gapi, []).value);"   /* generator .next() via Function.prototype.apply BYPASS: reshaped at OP_call_method to [this=gen, next, arg0] and routed onto do_generator_tramp -> both gapA and gapP, never drive-to-completion */
    "function* graf(){ if (cfg.admin) { yield 'graA'; } else { yield 'graP'; } } var grai=graf(); fetch('/api/grefapplyfork?v=' + Reflect.apply(grai.next, grai, []).value);"   /* generator .next() via Reflect.apply BYPASS: [Reflect,apply,target,this,argsList] reshaped to [this=gen, next, arg0] and routed onto do_generator_tramp -> both graA and graP */
    /* A SYNCHRONOUS READ THE HOST MUST ANSWER — the shape `iframe.contentWindow.document.body` has. The value
       arrives at the CALL SITE, on the next line, with no promise anywhere: between the two the flow suspended,
       the scheduler ran other flows, the host answered, and this flow resumed. Inside a LOOP so it happens
       repeatedly, and the concatenation is what proves each answer reached the call that asked for it rather
       than an earlier or later one. */
    "var _hr=''; for (var _i=0;_i<3;_i++) { _hr += hostRead('hr'+_i); } fetch('/api/hostreq?v=' + _hr);"
    /* AND ONE ON EACH SIDE OF A FORK. A blocked flow that forks must RE-ISSUE its request under the sibling's
       own world — sharing the id would deliver one answer into two call sites in two contradictory worlds. */
    "fetch('/api/hostreqfork?v=' + hostRead(cfg.admin ? 'hrA' : 'hrP'));"
    /* HTML §7.3.1.7 step 8's popup blocker leaves a load-time `open()` null, as Chrome's default does, so the
       popups below open from a person's click (a victim act): its pointerdown notifies user activation (§6.4.2)
       and window.open consumes it, so each popup has a button of its own. */
    "function _popButton(id, f) { var b = document.createElement('button'); b.id = id;"
    " document.body.appendChild(b); b.addEventListener('click', f); }"
    "_popButton('pop1', function () {"
    /* §7.4: a child navigable. `open()` hands back a WindowProxy for a document in ANOTHER instance AT ITS OWN
       CALL SITE — the child's name is minted here, so there is nothing to ask and nothing to suspend for. */
    "var _w = open(); fetch('/api/navopen?v=' + (_w ? 'proxy' : 'null'));"
    "});"
    "_popButton('pop2', function () {"
    /* HTML §7.2.2.1 step 15 navigates the popup after the window open steps return, so the line after `open()`
       reads its initial about:blank, which is SAME origin: `name` is the empty string and `closed` is false.
       The cross-origin filter on the navigated document is peergate's (`offlist`). */
    "var _x = open('https://other.test/p'), _sop = '';"
    "try { _sop += 'name=' + _x.name; } catch (e) { _sop += e.name; }"
    "fetch('/api/sop?v=' + _sop + ':' + (_x.closed === false ? 'closedok' : 'wrong'));"
    /* §9.3.3 step 8 queues the delivery given targetWindow, the Window of the navigable's document at the post:
       here each navigable's initial about:blank. HTML §8.1.7.1 runs a task only while its document is fully
       active, so neither message reaches the document the navigation loads; the srcdoc document's own log
       says which messages it received, and only `late`, posted after its load, may be among them. */
    "var _sd = document.createElement('iframe');"
    "_sd.srcdoc = '<script>var _g = []; onmessage = function (e) { _g.push(e.data);"
    " if (e.data === \"late\") fetch(\"/api/blankpost?v=\" + _g.join(\".\")); };<\\/script>';"
    "_sd.onload = function () { _sd.contentWindow.postMessage('late', '*'); };"
    "document.body.appendChild(_sd); _sd.contentWindow.postMessage('early', '*'); _x.postMessage('early', '*');"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";
#endif /* ENGINE_HOST_FIXTURE_MIN_H */
