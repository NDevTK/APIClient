/* The kept layout documents (core/layout/layout_job.h): a hundred reads of one box's getBoundingClientRect() below sixty
   5px rows in one task, with no write between them (`keptread`) and with one before each, its margin (`keptwrite`), and
   ten such reads each in a task of its own (`keptstep`), which the person's world runs. The box is at 300px, so the reads
   sum to 30000, to 30000 and 0 + 1 + ... + 99, and to 3000. Three of test_forced.c's exploring documents (its TF_DOCS
   table). */
#ifndef ENGINE_HOST_FIXTURE_KEPTLAYOUT_H
#define ENGINE_HOST_FIXTURE_KEPTLAYOUT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define KL_4(x) x x x x
#define KL_ROW "<p style=\"margin:0;height:5px\"></p>"
#define KL_DOC(script)                                                                                             \
    "<!doctype html><html><body style=\"margin:0\">" KL_4(KL_ROW KL_ROW KL_ROW KL_ROW KL_ROW) KL_4(KL_ROW KL_ROW   \
    KL_ROW KL_ROW KL_ROW) KL_4(KL_ROW KL_ROW KL_ROW KL_ROW KL_ROW) "<div id=e style=\"height:10px\"></div>"        \
    "<script>var e = document.getElementById('e'), s = 0, i = 0;" script "</script>" TF_CANVAS_INK "</body></html>"
static const char HTML_KEPTREAD[] = KL_DOC(
    "for (; i < 100; i++) s += e.getBoundingClientRect().top;"
    "fetch('/api/keptread?s=' + s);");
static const char HTML_KEPTWRITE[] = KL_DOC(
    "for (; i < 100; i++) { e.style.marginTop = i + 'px'; s += e.getBoundingClientRect().top; }"
    "fetch('/api/keptwrite?s=' + s);");
static const char HTML_KEPTSTEP[] = KL_DOC(
    "(function next() {"
    "  s += e.getBoundingClientRect().top;"
    "  if (++i < 10) setTimeout(next, 0); else fetch('/api/keptstep?s=' + s);"
    "})();");
#undef KL_DOC
#undef KL_ROW
#undef KL_4

#endif
