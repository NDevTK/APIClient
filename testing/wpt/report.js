// Stands in place of WPT's resources/testharnessreport.js: what a test page came to, said as errors that nobody catches, which the
// host logs (@THREW). So no rule of a page about what it may load keeps its result, and no server hears of it.
if (self === top) {
  const later = setTimeout, text = String, cut = (what) => text(what).replace(/\s+/g, ' ').slice(0, 180);
  const say = (what) => later(() => { throw what; });
  setup({ output: false });
  add_completion_callback((tests, status) => {
    const failed = tests.filter((test) => test.status !== test.PASS);
    failed.slice(0, 20).forEach((test, i) => say(`WPT-FAIL ${i} ${cut(test.name)}`));
    say(`WPT-DONE ${status.status} ${tests.length - failed.length} ${tests.length}`);
  });
}
