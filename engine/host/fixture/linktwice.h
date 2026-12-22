/* One attacker source written to one sink class twice on a path, where one of the two writes has no way out of its
   context: a link into the site's own search page and a link to the source itself (`linktwice`, in both orders, each
   over its own source), and one call path writing both in a loop (`writeloop`: links over the window's name, with a
   question between the two, and markup over the decoded fragment). Chrome 159.0.8154.112 runs the `javascript:` URL of
   each second link. Every link targets a frame of its own, since a navigation of a navigable cancels the one before it.
   Two of test_forced.c's exploring documents (its TF_DOCS table). Each ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LINKTWICE_H
#define ENGINE_HOST_FIXTURE_LINKTWICE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LINKTWICE[] =
    "<!doctype html><html><body>"
    "<iframe name='ltA'></iframe><iframe name='ltB'></iframe><iframe name='ltC'></iframe><iframe name='ltD'></iframe>"
    "<a id='lta' target='ltA'>a</a><a id='ltb' target='ltB'>b</a><a id='ltc' target='ltC'>c</a>"
    "<a id='ltd' target='ltD'>d</a>"
    "<script>"
    "var ltHash = location.hash.slice(1), ltSearch = location.search.slice(1);"
    "lta.href = '/api/lt/page?q=' + ltHash; lta.click();"
    "ltb.href = ltHash; ltb.click();"
    "ltc.href = ltSearch; ltc.click();"
    "ltd.href = '/api/lt/page?q=' + ltSearch; ltd.click();"
    "fetch('/api/lt/ran?r=ran');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_WRITELOOP[] =
    "<!doctype html><html><body><iframe name='wl0'></iframe><iframe name='wl1'></iframe>"
    "<a id='wla' target='wl0'>a</a><a id='wlb' target='wl1'>b</a><div id='wlc'></div><div id='wld'></div>"
    "<script>"
    "var wlArm = 'plain';"
    "[[wla, '/api/wl/page?q=' + window.name], [wlb, window.name]].forEach(function (w, i) {"
    "  if (i === 1 && document.referrer.length > 40) wlArm = 'far';"
    "  w[0].href = w[1]; w[0].click();"
    "});"
    "var wlText = decodeURIComponent(location.hash.slice(1));"
    "[[wlc, '<plaintext>' + wlText], [wld, '<b>' + wlText + '</b>']].forEach(function (w) { w[0].innerHTML = w[1]; });"
    "fetch('/api/wl/ran?arm=' + wlArm);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
