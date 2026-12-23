/* Sinks fed by the browser's own state: a cookie picked out of `document.cookie` by a check of its name, a whole storage
   item, and a member of a storage item's JSON. Each proof states the whole value the state must hold, which every check of
   the page's ran on, and who can put it there. The last sink takes the fragment and runs only where the application set a
   global no step sets, so its search is reached and not proven. */
#ifndef ENGINE_HOST_FIXTURE_STATEATTACK_H
#define ENGINE_HOST_FIXTURE_STATEATTACK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_STATEATTACK[] =
    "<!doctype html><html><body><div id='saOut'></div><script>"
    "function saCookie(name) {"
    "  var parts = document.cookie.split(/\\s*;\\s*/), eq = name + '=';"
    "  for (var i = 0; i < parts.length; i++) if (parts[i].indexOf(eq) == 0) return parts[i].substr(eq.length);"
    "}"
    "var saC = saCookie('saTheme'); if (saC) eval(saC);"
    "var saItem = localStorage.getItem('saItem'); if (saItem) document.getElementById('saOut').innerHTML = saItem;"
    "var saText = localStorage.getItem('saJson'); if (saText) { var saJson = JSON.parse(saText); setTimeout(saJson.run, 0); }"
    "if (window.SA_STAFF) eval(location.hash.slice(1));"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
