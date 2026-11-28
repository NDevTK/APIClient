/* THE TEMPLATE-OWNER DOCUMENT: the template contents owner of HTML §4.12.3, read off a parsed `<template>`, one
   createElement made, and one made in a document with no browsing context. "When a template element is created,
   the user agent must run the following steps to establish the template contents: Let document be the template
   element's node document's appropriate template contents owner document", so every template's contents name an
   inert document with no browsing context, shared by the templates of one document and empty itself. The parsed
   template holds an `<img>`: its node document has no browsing context, so nothing fetches it.
   HTML §13.2.6.1 "Creating and inserting nodes" creates each parsed node in its target parent's node document, so
   the element, Text and comment children of a parsed template, and a template nested in one, name the inert
   document (`/api/to-tree`). DOM §4.5's importNode and adoptNode, §4.12.3's cloning and adopting steps and an
   innerHTML assignment move contents between documents (`/api/to-adopt`). Chrome 155 answers 1 for every key.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TPLOWNER_H
#define ENGINE_HOST_FIXTURE_TPLOWNER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TPLOWNER[] =
    "<!doctype html><html><body>"
    "<template id=toParsed><img src=/api/to-inert-img><b>t</b><!--c--><template><i></i></template></template>"
    "<template id=toA><b>a</b></template>"
    "<script>"
    "var toC = document.createElement('template'), toP = document.getElementById('toParsed');"
    "var toOC = toC.content.ownerDocument, toOP = toP.content.ownerDocument;"
    "var toD = document.implementation.createHTMLDocument(''), toT = toD.createElement('template');"
    "fetch('/api/to-owner?c=' + (toOC !== document ? 1 : 0) + '&p=' + (toOP !== document ? 1 : 0) +"
    "      '&s=' + (toOC === toOP ? 1 : 0) + '&v=' + (toOC.defaultView === null ? 1 : 0) +"
    "      '&e=' + (toOC.documentElement === null ? 1 : 0) +"
    "      '&b=' + (toP.content.firstChild.ownerDocument === toOP ? 1 : 0) +"
    "      '&n=' + (toT.content.ownerDocument !== toD && toT.content.ownerDocument !== toOC ? 1 : 0));"
    "var toK = toP.content.childNodes, toIn = toOP !== document;"
    "fetch('/api/to-tree?t=' + (toIn && toK[1].firstChild.ownerDocument === toOP ? 1 : 0) +"
    "      '&m=' + (toIn && toK[2].nodeType === 8 && toK[2].ownerDocument === toOP ? 1 : 0) +"
    "      '&q=' + (toIn && toK[3].content.ownerDocument === toOP &&"
    "               toK[3].content.firstChild.ownerDocument === toOP ? 1 : 0) +"
    "      '&i=' + (toIn && toOP.createElement('template').content.ownerDocument === toOP ? 1 : 0));"
    "var toA = document.getElementById('toA'), toIm = document.importNode(toA.content, true);"
    "var toI = toIm.ownerDocument === document && toIm.firstChild.ownerDocument === document;"
    "var toCl = toA.cloneNode(true);"
    "var toL = toIn && toCl.content.ownerDocument === toOP && toCl.content.firstChild.ownerDocument === toOP;"
    "var toTO = toT.content.ownerDocument; toD.adoptNode(toC);"
    "var toJ = toC.ownerDocument === toD && toC.content.ownerDocument === toTO;"
    "toC.innerHTML = '<u></u>x';"
    "var toH = toC.content.firstChild.ownerDocument === toTO && toC.content.lastChild.ownerDocument === toTO;"
    "var toF = document.adoptNode(toA.content);"
    "var toG = toF === toA.content && toA.content.ownerDocument === document &&"
    "          toA.content.firstChild.ownerDocument === document;"
    "fetch('/api/to-adopt?i=' + (toI ? 1 : 0) + '&l=' + (toL ? 1 : 0) + '&j=' + (toJ ? 1 : 0) +"
    "      '&h=' + (toH ? 1 : 0) + '&g=' + (toG ? 1 : 0));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
