/* Two pages of one site joined by state: `chainwrite` stores its fragment, once in localStorage and once in the
   sessionStorage of its window, and uses neither; the page at /chainread uses both and takes nothing from its own address.
   The document's host hands the first the second as the reader of both items, as the zone does for a page the person has
   been to. A third item holds a constant, so its reader is no page to open. */
#ifndef ENGINE_HOST_FIXTURE_CHAINWRITE_H
#define ENGINE_HOST_FIXTURE_CHAINWRITE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CHAINWRITE[] =
    "<!doctype html><html><body><script>"
    "if (location.hash.length > 1) {"
    "  localStorage.setItem('chNote', decodeURIComponent(location.hash.slice(1)));"
    "  sessionStorage.setItem('chTab', decodeURIComponent(location.hash.slice(1)));"
    "}"
    "localStorage.setItem('chFixed', 'plain');"
    "fetch('/api/ch-wrote');"
    "</script>" TF_CANVAS_INK "</body></html>";

/* The document at /chainread. */
static const char CHAINREAD[] =
    "<!doctype html><html><body><div id='chOut'></div><script>"
    "var chNote = localStorage.getItem('chNote'), chTab = sessionStorage.getItem('chTab');"
    "if (chNote !== null) document.getElementById('chOut').innerHTML = chNote;"
    "if (chTab !== null) eval(chTab);"
    "fetch('/api/ch-read?h=' + location.hash.length + '&r=' + document.referrer.length);"
    "</script></body></html>";

#endif
