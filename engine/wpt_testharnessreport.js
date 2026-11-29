/* This project's testharness.js vendor hook: engine/wptserve.py serves it at /resources/testharnessreport.js, as
 * wptrunner's environment.py serves a vendor's, so every testharness document loads it right after
 * testharness.js and its callbacks are first in every list. notify_complete is a bare forEach over the
 * completion callbacks, so one that throws skips every later one, and registered first this one always runs.
 *
 * Each report line is one console.log, which the engine's Console Printer writes as an @LOG record (Servo's
 * testharnessreport-servo.js reports the same way). apiclient-host --run-web-tests prints the top-level
 * document's lines of the observed world and ends the session at the verdict (host/src/web_test.rs).
 *
 * It streams: a subtest is announced when registered (@WPTSTART) and printed when its result is known (@WPT),
 * so a file that never completes still reports, and "none reported" differs from "none exist". The completion
 * callback prints the subtests the harness forced complete without a result (its timeout path) and the verdict
 * (@WPTDONE). `i` is the harness's `tests` index, so a re-announced or re-reported subtest is one fact. A
 * nested document's harness is not the file's, so only the top-level document reports. */
(function () {
  if (window.top !== window) return;
  var announced = [], reported = [], verdict = null;
  function emit(t) {
    reported[t.index] = 1;
    console.log("@WPT " + JSON.stringify({ i: t.index, name: t.name, status: t.status, message: t.message }));
  }
  /* The harness notifies test state at push and again at start; one line per subtest. */
  add_test_state_callback(function (t) {
    if (announced[t.index]) return;
    announced[t.index] = 1;
    console.log("@WPTSTART " + JSON.stringify({ i: t.index, name: t.name }));
  });
  add_result_callback(emit);
  add_completion_callback(function (tests, status) {
    for (var i = 0; i < tests.length; i++) if (!reported[tests[i].index]) emit(tests[i]);
    var v = JSON.stringify({ status: status.status, message: status.message, count: tests.length });
    /* testharness does not promise one completion (Tests.prototype.complete returns early only once phase is
       COMPLETE, which all_complete assigns asynchronously), so a second completion with the same verdict is
       the harness re-notifying, and one with a different verdict is reported beside the first. */
    if (verdict !== null && verdict !== v)
      console.log("@WPTERR the harness completed again with a different verdict than the one already printed: " +
                  verdict);
    else if (verdict === null) console.log("@WPTDONE " + v);
    verdict = v;
  });
})();
