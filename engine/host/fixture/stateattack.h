/* Sinks fed by the browser's own state: cookies picked out of `document.cookie` by a RegExp, a search and a loop, a whole storage
   item, and a member of a storage item's JSON. No code of the page writes them, so each fire is a search that states the
   state it is missing, and who else than the site could write it. */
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
    "var saM = document.cookie.match(/(?:^|; )saMatch=([^;]*)/); if (saM) eval(saM[1]);"
    "var saJar = document.cookie, saAt = saJar.indexOf('saSlice=');"
    "if (saAt >= 0) eval(saJar.slice(saAt + 8).split(';')[0]);"
    "var saItem = localStorage.getItem('saItem'); if (saItem) document.getElementById('saOut').innerHTML = saItem;"
    "var saText = localStorage.getItem('saJson'); if (saText) { var saJson = JSON.parse(saText); eval(saJson.run); }"
    "var saC = saCookie('saTheme'); if (saC) eval(saC);"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
