/* `message` listeners that eval the data behind a RegExp match of the origin. mrOpen's expression has no end anchor,
   so a host under the attacker's own site meets it; mrDot's leaves its dots unescaped between anchors, so a
   registrable domain with a letter in the dot's place does; mrExact's admits the one origin it was written for, which
   no sender the attacker owns presents. Each reports that its check passed. */
#ifndef ENGINE_HOST_FIXTURE_MSGREGEXP_H
#define ENGINE_HOST_FIXTURE_MSGREGEXP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MSGREGEXP[] =
    "<!doctype html><html><body><script>"
    "window.addEventListener('message', function mrOpen(e) {"
    "  if (e.origin.match(/https?:\\/\\/www.open.example/)) { fetch('/api/mr-open'); eval(e.data); }"
    "});"
    "window.addEventListener('message', function mrDot(e) {"
    "  if (/^https:\\/\\/www.dot.example$/.test(e.origin)) { fetch('/api/mr-dot'); eval(e.data); }"
    "});"
    "window.addEventListener('message', function mrExact(e) {"
    "  if (/^https:\\/\\/www\\.exact\\.example$/.test(e.origin)) { fetch('/api/mr-exact'); eval(e.data); }"
    "});"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
