/* THE PERSON-RESIZE DOCUMENT: a resize listener fetches with the viewport's width. The exploring session is told it
   re-executes the person's presented world (solver/act_replay.h); the person's window is resized to a second display
   reading, which the zone relays to the session as the reading (qjs_person_display) and then as the act the person's
   world states; the question is whether the forking session shows that reading at the act's due point, so the resize
   event CSSOM View §13.1 Resizing viewports fires leads to a request that reads as the page's own (undriven) and
   carries the new width, where the tool's listener act calls the listener and reads driven. One of
   test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERSONRESIZE_H
#define ENGINE_HOST_FIXTURE_PERSONRESIZE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PERSONRESIZE[] =
    "<!doctype html><html><body>"
    "<script>"
    "requestAnimationFrame(function przPainted() { fetch('/api/prz-painted'); });"
    "addEventListener('resize', function przOnResize() {"
    "  fetch('/api/prz-resized?w=' + innerWidth);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The display's second reading, as the zone states it with the resize, and the person's resize as the person's world
   states it (`person.act`'s fields): to reading 1, after the document completed, due after the reply to the fetch the
   page's first animation frame callback made. A person resizes a window showing the page, so the person's world
   performed it after the first rendering opportunity (HTML §8.1.7.3 Processing model), whose resize steps (CSSOM View
   §13.1 Resizing viewports) latch the first reading; a resize due before it would fire no event. */
#define TF_PERSONRESIZE_READING "viewport-size 1 777,555\nwindow-rect 1 0,0,777,629\n"
#define TF_PERSONRESIZE_ACT \
    "resize\t\twindow\t{\"displayCall\":1}\tR 0 GET https://x.test/api/prz-painted\tcomplete"

#endif
