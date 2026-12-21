/* The blocking style sheet document: HTML §4.2.7 "Interactions of styling and scripting"'s script-blocking style
   sheet set and what the parser waits for on it (core/html/script_blocking_style_sheet.h). `sbo` is the order: the
   script after a `style`, which does not wait (S); a timer (T); a head sheet, the inline script it blocks (A) with
   the message task that script queued (M), its `load` (a), and the next script (B); a sheet answered 404 (e) and the
   script that waits for it (C); then a written sheet in the body, which no speculative parse has asked for before, a
   timer that runs while it loads and reports whether the markup after it is parsed (P), and the last script (D).
   Each script reads the root's color, and the last one whether the `style` has had its `load`.
   Chrome 159.0.8154.112, the sheets answered 100 ms after they are asked for: `S1.T.A2.a.M.B2.C2.e.P0.D3`. No frame
   runs while a head sheet blocks rendering, so the first one finds the body (`/api/sbframe?b=1`). One of
   test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_SHEETBLOCK_H
#define ENGINE_HOST_FIXTURE_SHEETBLOCK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SHEETBLOCK[] =
    "<!doctype html><html><head>"
    "<script>var sbo = [], sbs = 0;"
    "function sbc(x) { sbo.push(x + getComputedStyle(document.documentElement).color.slice(4, 5)); }"
    "setTimeout(function () { sbo.push('T'); }, 0);"
    "var sbm = new MessageChannel(); sbm.port1.onmessage = function () { sbo.push('M'); };"
    "requestAnimationFrame(function () { fetch('/api/sbframe?b=' + (document.body ? 1 : 0)); });</script>"
    "<style onload=\"sbs = 1\">html { color: rgb(1, 1, 1) }</style>"
    "<script>sbc('S');</script>"
    "<link rel=stylesheet href=\"/sheet/sb2.css\" onload=\"sbo.push('a')\">"
    "<script>sbc('A'); sbm.port2.postMessage(0);</script>"
    "<script>sbc('B');</script>"
    "<link rel=stylesheet href=\"/sheet/sbmissing.css\" onerror=\"sbo.push('e')\">"
    "<script>sbc('C');</script>"
    "</head><body>"
    "<script>setTimeout(function () { sbo.push('P' + (document.getElementById('sbafter') ? 1 : 0)); }, 0);"
    " document.write('<link rel=stylesheet href=\"/sheet/sb3.css\">');</script><p id=sbafter></p>"
    "<script>sbc('D'); fetch('/api/sborder?seq=' + sbo.join('.') + '&style=' + sbs);</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The same set per flow. A timer that runs while the head sheet blocks the script after it removes the sheet's link
   where the fragment asks for it, so that world's script runs without the sheet, and the other world's waits for it.
   Chrome 159.0.8154.112 reads `c=rgb(0, 0, 0)` with `#drop` and `c=rgb(1, 2, 3)` without. */
static const char HTML_SHEETFORK[] =
    "<!doctype html><html><head>"
    "<script>var sfd = 0; setTimeout(function () {"
    " if (location.hash === '#drop') { document.getElementById('sfk').remove(); sfd = 1; } }, 0);</script>"
    "<link id=sfk rel=stylesheet href=\"/sheet/sf.css\">"
    "<script>fetch('/api/sheetfork' + sfd + '?c=' + getComputedStyle(document.documentElement).color"
    " + '&n=' + document.styleSheets.length);</script>"
    "</head><body>" TF_CANVAS_INK "</body></html>";

/* A script-created parser that waits (core/html/script_created_parser.h): the write returns before its external
   script runs, a second write only inserts, and close() leaves the readiness "loading". `dpo`: w and the markup
   after the script (w0), the same after the second write (v0) and the readiness, a timer (T), the external script
   (X) with the markup it sees, the written inline script after it (I) and the frame's load (L).
   Chrome 159.0.8154.112: `w0.v0.loading.T.X0.I1.L`. */
static const char HTML_DWPAUSE[] =
    "<!doctype html><html><body><iframe id=dpf></iframe>"
    "<script>var dpo = [];"
    "addEventListener('load', function () { setTimeout(function () {"
    " var f = document.getElementById('dpf'), d = f.contentDocument;"
    " d.open(); d.write('<script src=\"/chunk/dp.js\"><\\/script><i></i>');"
    " dpo.push('w' + d.getElementsByTagName('i').length);"
    " setTimeout(function () { dpo.push('T'); }, 0);"
    " d.write('<u></u><script>parent.dpo.push(\"I\" + document.getElementsByTagName(\"u\").length)<\\/script>');"
    " dpo.push('v' + d.getElementsByTagName('u').length); d.close(); dpo.push(d.readyState);"
    " f.onload = function () { dpo.push('L'); fetch('/api/dwpause?seq=' + dpo.join('.')); };"
    "}, 0); });</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
