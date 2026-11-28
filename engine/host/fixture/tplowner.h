/* THE TEMPLATE-OWNER DOCUMENT: the template contents owner of HTML §4.12.3, read off a parsed `<template>`, one
   createElement made, and one made in a document with no browsing context. "When a template element is created,
   the user agent must run the following steps to establish the template contents: Let document be the template
   element's node document's appropriate template contents owner document", so every template's contents name an
   inert document with no browsing context, shared by the templates of one document and empty itself. The parsed
   template holds an `<img>`: its node document has no browsing context, so nothing fetches it.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TPLOWNER_H
#define ENGINE_HOST_FIXTURE_TPLOWNER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TPLOWNER[] =
    "<!doctype html><html><body>"
    "<template id=toParsed><img src=/api/to-inert-img><b></b></template>"
    "<script>"
    "var toC = document.createElement('template'), toP = document.getElementById('toParsed');"
    "var toOC = toC.content.ownerDocument, toOP = toP.content.ownerDocument;"
    "var toD = document.implementation.createHTMLDocument(''), toT = toD.createElement('template');"
    "fetch('/api/to-owner?c=' + (toOC !== document ? 1 : 0) + '&p=' + (toOP !== document ? 1 : 0) +"
    "      '&s=' + (toOC === toOP ? 1 : 0) + '&v=' + (toOC.defaultView === null ? 1 : 0) +"
    "      '&e=' + (toOC.documentElement === null ? 1 : 0) +"
    "      '&b=' + (toP.content.firstChild.ownerDocument === toOP ? 1 : 0) +"
    "      '&n=' + (toT.content.ownerDocument !== toD && toT.content.ownerDocument !== toOC ? 1 : 0));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
