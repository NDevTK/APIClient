// Put first into each HTML page of a picture test and its references (wpt serve --inject-script): says, as an error that nobody catches,
// which the host logs (@THREW), when a picture of the page is to be taken, as wptrunner's test-wait.js decides it: the page and its fonts
// are there, two frames are drawn, and its root is not or no longer of the class reftest-wait. Two more frames go by, as
// some do before a driver of Chrome has its picture: what ends with the class is seen by then. WPT-WAITS says that it is
// of that class.
if (self === top) {
  const root = document.documentElement, frame = requestAnimationFrame, later = setTimeout;
  let watch = null;
  const drawn = () => frame(() => frame(() => later(() => {
    if (!root.classList.contains('reftest-wait')) { watch?.disconnect(); frame(() => frame(() => later(() => { throw 'WPT-READY'; }))); return; }
    if (watch) return;
    watch = new MutationObserver(drawn);
    watch.observe(root, { attributes: true });
    root.dispatchEvent(new Event('TestRendered', { bubbles: true }));
  })));
  addEventListener('load', () => {
    if (root.classList.contains('reftest-wait')) later(() => { throw 'WPT-WAITS'; });
    document.fonts.ready.then(drawn);
  }, { once: true });
}
