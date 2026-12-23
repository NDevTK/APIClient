/* Two pages that put a stored string into the class of `<html>`, as a page with a colour theme does, under a style sheet
   with many class rules. On `themeclass` no code reads a style, so what the frames paint asks nothing of the path and
   the page makes few worlds, however many rules there are. On `themeread` the code reads a colour one rule sets, which it
   can only have where the stored string holds that class. Two of test_forced.c's exploring documents (its TF_DOCS table);
   they end with TF_CANVAS_INK, which test_forced.c defines before including this file. */
#ifndef ENGINE_HOST_FIXTURE_THEMECLASS_H
#define ENGINE_HOST_FIXTURE_THEMECLASS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define TF_THEME_RULES10(n) \
    ".tc" n "0{left:1px}.tc" n "1{left:2px}.tc" n "2{left:3px}.tc" n "3{left:4px}.tc" n "4{left:5px}" \
    ".tc" n "5 p{top:1px}.tc" n "6 p{top:2px}.tc" n "7 p{top:3px}.tc" n "8 p{top:4px}.tc" n "9 p{top:5px}"

static const char HTML_THEMECLASS[] =
    "<!doctype html><html><head><style>"
    TF_THEME_RULES10("0") TF_THEME_RULES10("1") TF_THEME_RULES10("2") TF_THEME_RULES10("3")
    "p{transition:top 1s}</style>"
    "<script>var tct = localStorage.getItem('tc-theme');"
    "if (tct) document.documentElement.classList.add(tct);</script></head><body><p>a</p>"
    "<script>var tcn = 0; (function tcf() { if (++tcn < 4) requestAnimationFrame(tcf);"
    "  else fetch('/api/thc-' + (tct ? 'stored' : 'none')); })();</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_THEMEREAD[] =
    "<!doctype html><html><head><style>.tr-dark p{color:rgb(1, 2, 3)}</style>"
    "<script>var trt = localStorage.getItem('tr-theme');"
    "if (trt) document.documentElement.className = trt;</script></head><body><p id=trp>a</p>"
    "<script>requestAnimationFrame(function () {"
    "  var c = getComputedStyle(document.getElementById('trp')).color;"
    "  fetch('/api/thr-' + (c === 'rgb(1, 2, 3)' ? 'dark' : trt ? 'other' : 'none')); });</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
