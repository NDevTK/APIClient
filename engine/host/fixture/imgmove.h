/* The moved image document: HTML §4.8.4.3.2 "Reacting to DOM mutations" as Chrome 159.0.8154.112 counts the `load` events of an
   `img` put into the document by its own handler, moved about in it, put into a `picture`, made by a parse and adopted from a
   template's contents. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_IMGMOVE_H
#define ENGINE_HOST_FIXTURE_IMGMOVE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_IMGMOVE[] =
    "<!doctype html><html><body><div id=a></div><div id=b></div><script>"
    "var P = 'data:image/gif;base64,R0lGODlhAQABAIAAAP///wAAACwAAAAAAQABAAACAkQBADs=', n = [0, 0, 0, 0, 0];"
    "function img(k, then) {"
    "  var im = new Image(); im.onload = function () { n[k]++; if (then && n[k] < 5) then(im); }; im.src = P; return im;"
    "}"
    "img(0, function (im) { document.body.appendChild(im); });"
    "var m = img(1); a.appendChild(m); b.appendChild(m); a.appendChild(m);"
    "img(2, function (im) {"
    "  if (n[2] == 1) { var p = document.createElement('picture'); document.body.appendChild(p); p.appendChild(im); }"
    "});"
    "b.innerHTML = '<img src=\"' + P + '\" onload=\"n[3]++\">';"
    "var t = document.createElement('template'); t.innerHTML = '<img src=\"' + P + '\" onload=\"n[4]++\">';"
    "var d = document.adoptNode(t.content.firstChild);"
    "setTimeout(function () { fetch('/api/imgmove?n=' + n.join()); }, 400);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
