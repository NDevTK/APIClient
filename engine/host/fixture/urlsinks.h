/* Addresses of the fragment an element navigates to or loads its script from, one element a document: a base element ahead of
   a relative script, a frame, an SVG link and an SVG script.
   Four of test_forced.c's exploring documents (its TF_DOCS table). Each ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_URLSINKS_H
#define ENGINE_HOST_FIXTURE_URLSINKS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_URLBASE[] =
    "<!doctype html><html><head></head><body><script>"
    "var ubBase = document.createElement('base'); ubBase.href = location.hash.slice(1); document.head.appendChild(ubBase);"
    "var ubScript = document.createElement('script'); ubScript.src = 'ub.js'; document.body.appendChild(ubScript);"
    "</script>" TF_CANVAS_INK "</body></html>";
static const char HTML_URLFRAME[] =
    "<!doctype html><html><body><script>"
    "var ufFrame = document.createElement('frame'); ufFrame.src = location.hash.slice(1); document.body.appendChild(ufFrame);"
    "</script>" TF_CANVAS_INK "</body></html>";
static const char HTML_URLSVGA[] =
    "<!doctype html><html><body><script>"
    "var uaNS = 'http://www.w3.org/2000/svg', uaSvg = document.createElementNS(uaNS, 'svg');"
    "uaSvg.setAttribute('width', 500); uaSvg.setAttribute('height', 500);"
    "var uaLink = document.createElementNS(uaNS, 'a'), uaText = document.createElementNS(uaNS, 'text');"
    "uaLink.setAttributeNS('http://www.w3.org/1999/xlink', 'xlink:href', location.hash.slice(1));"
    "uaText.textContent = 'a link in a picture'; uaText.setAttribute('x', 60); uaText.setAttribute('y', 21);"
    "uaLink.appendChild(uaText); uaSvg.appendChild(uaLink); document.body.appendChild(uaSvg);"
    "</script>" TF_CANVAS_INK "</body></html>";
static const char HTML_URLSVGSCRIPT[] =
    "<!doctype html><html><body><script>"
    "var usNS = 'http://www.w3.org/2000/svg', usSvg = document.createElementNS(usNS, 'svg');"
    "var usScript = document.createElementNS(usNS, 'script');"
    "usScript.setAttributeNS('http://www.w3.org/1999/xlink', 'xlink:href', location.hash.slice(1));"
    "usSvg.appendChild(usScript); document.body.appendChild(usSvg);"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
