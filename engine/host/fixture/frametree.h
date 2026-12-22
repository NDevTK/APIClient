/* `window[i]` and `window.length` list a document's frames in the order their navigables were created, wherever each
   stands in the tree: an insertion between two, before all and inside a wrapper, a removal, a wrapper moved with its
   frames by insertBefore (which creates them anew) and by moveBefore (which keeps them), and a frame in a shadow tree,
   which is not listed. One world removes a frame that the other keeps. Every value is Chrome 159.0.8154.112's.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FRAMETREE_H
#define ENGINE_HOST_FIXTURE_FRAMETREE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMETREE[] =
    "<!doctype html><html><body><iframe name=a></iframe><div id=ftW><iframe name=b></iframe><p></p></div>"
    "<iframe name=c></iframe><div id=ftH></div><script>"
    "var ftO = [];"
    "function ftSay() { var s = ''; for (var i = 0; i < window.length; i++) s += window[i].name; ftO.push(s); }"
    "function ftNew(n) { var f = document.createElement('iframe'); f.name = n; return f; }"
    "ftSay();"
    "ftW.append(ftNew('d')); ftSay();"
    "document.body.prepend(ftNew('e')); ftSay();"
    "ftW.querySelector('p').append(ftNew('f')); ftSay();"
    "document.querySelector('[name=c]').remove(); ftSay();"
    "document.body.append(ftNew('g')); ftSay();"
    "document.body.insertBefore(ftW, document.body.firstChild); ftSay();"
    "var ftB = window[3]; document.body.moveBefore(ftW, null); ftSay(); ftO.push(ftB === window[3]);"
    "ftW.moveBefore(ftW.querySelector('[name=d]'), ftW.firstChild); ftSay();"
    "ftH.attachShadow({ mode: 'open' }).append(ftNew('s')); ftSay();"
    "if (navigator.language === 'de') document.querySelector('[name=a]').remove();"
    "ftSay(); fetch('/api/ft?o=' + ftO.join('.') + '&n=' + window.length);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
