/* THE PERSON-RESIZE DOCUMENT: a resize listener fetches with the viewport's width and a width media query's answer,
   which the page also reads before the resize. The exploring session is told it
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
    "fetch('/api/prz-loaded?m=' + matchMedia('(max-width: 800px)').matches);"
    "addEventListener('resize', function przOnResize() {"
    "  fetch('/api/prz-resized?w=' + innerWidth + '&m=' + matchMedia('(max-width: 800px)').matches);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The display's second reading, as the zone states it with the resize, and the person's resize as the person's world
   states it (`person.act`'s fields): to reading 1, once the document is interactive. A person's resize reaches a
   document before it is revealed (HTML §7.4.6.3 Revealing the document), and the first rendering update fires
   `resize` for it (CSSOM View §13.1 Resizing viewports; Chrome 155.0.8059.84, measured), so its due point names no
   rendering opportunity. */
#define TF_PERSONRESIZE_READING "viewport-size 1 777,555\nwindow-rect 1 0,0,777,629\n"
#define TF_PERSONRESIZE_ACT "resize\t\twindow\t{\"displayCall\":1}\tnone\tinteractive"

#endif
