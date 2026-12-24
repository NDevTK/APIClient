/* The document of the names a page reads a value's type by: ECMAScript §20.1.3.6 Object.prototype.toString and §21.1.2.2 to
   §21.1.2.5's Number.is*, Object.is and ArrayBuffer.isView, over unknowns. One of test_forced.c's exploring documents (TF_DOCS). */
#ifndef ENGINE_HOST_FIXTURE_TYPETAG_H
#define ENGINE_HOST_FIXTURE_TYPETAG_H

static const char HTML_TYPETAG[] =
    "<!doctype html><html><body>"
    "<script>"
    "var tgOf = function (v) { return Object.prototype.toString.call(v); };"
    "var tgT = Date.now() + 1;"
    "fetch('/api/ty-time?tag=' + encodeURIComponent(tgOf(tgT)));"
    "if (Number.isInteger(tgT) && Number.isSafeInteger(tgT) && Number.isFinite(tgT) && !Number.isNaN(tgT)) fetch('/api/ty-int');"
    "var tgV = new URLSearchParams(location.search).get('v');"
    "if (tgV) { if (Number.isInteger(tgV) || tgOf(tgV) !== '[object String]') fetch('/api/ty-strno'); else fetch('/api/ty-str'); }"
    "if (tgV && Object.is(tgV, 'a')) fetch('/api/ty-is?v=' + tgV); else if (tgV) fetch('/api/ty-isnot');"
    "if (Object.is(tgT, NaN) || ArrayBuffer.isView(tgT) || !Object.is(tgT, tgT)) fetch('/api/ty-wrong'); else fetch('/api/ty-right');"
    "try {"
    " var tgJ = JSON.parse(location.hash.slice(1)), tgG = tgOf(tgJ);"
    " if (tgG === '[object Function]') fetch('/api/ty-fn');"
    " if (Number.isInteger(tgJ)) fetch('/api/ty-yes?is=' + (typeof tgJ === 'number' ? 'number' : 'other'));"
    " if (tgG === '[object Array]') fetch('/api/ty-arr?is=' + typeof tgJ);"
    " else if (tgG === '[object Number]') fetch('/api/ty-num?is=' + (typeof tgJ === 'string' ? 'string' : 'other'));"
    " else if (typeof tgJ === 'number') fetch('/api/ty-numno');"
    " else fetch('/api/ty-rest');"
    "} catch (e) { fetch('/api/ty-threw'); }"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
