/* HTML §4.2.5.3's declarative refresh, from a `<meta>` and from a response's `Refresh` header: each frame states one, and the
   page each goes to reports its name. Where the document stays or reloads, the index of its navigation entry stands beside it;
   a new document's is the host's to know, and test_forced.c has none. The values are Chrome 159.0.8154.112's on the same pages.
   Five of test_forced.c's exploring documents (its TF_DOCS table), beside `metaredirect`, whose refresh the page's address
   decides. Each ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_METAREFRESH_H
#define ENGINE_HOST_FIXTURE_METAREFRESH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* A page of the frames named, which asks for `ask` once `n` of them have reported. A frame that must not report would do so
   before the last that does. */
#define REFRESH_PAGE(ask, n, names)                                                                                          \
    "<!doctype html><html><body><script>\n"                                                                                 \
    "var mrR = [], mrN = 0;\n"                                                                                              \
    "function mrSay(v) { if (mrR.push(v) === " n ") fetch('" ask "?r=' + mrR.sort().join()); }\n"                           \
    "[" names "].forEach(function (k) {\n"                                                                                  \
    "  var f = document.createElement('iframe'); f.src = '/refresh/' + k; document.body.appendChild(f);\n"                  \
    "});\n"                                                                                                                 \
    "</script>\n" TF_CANVAS_INK "</body></html>"
static const char HTML_METAREFRESH[] = REFRESH_PAGE("/api/mr/where", "3", "'hdr', 'both', 'now'");
static const char HTML_REFRESHSTATED[] = REFRESH_PAGE("/api/mr/stated", "4", "'ins', 'js', 'two', 'quote', 'nos'");
static const char HTML_REFRESHENDED[] = REFRESH_PAGE("/api/mr/ended", "2", "'rm', 'frag'");
static const char HTML_REFRESHSTOPPED[] = REFRESH_PAGE("/api/mr/stopped", "2", "'stop', 'later', 'nav'");
static const char HTML_REFRESHAGAIN[] = REFRESH_PAGE("/api/mr/again", "1", "'again', 'forever'");

/* The responses at /refresh/<name>, each with its Refresh field, if any, and its body; `to` is where they go. */
#define REFRESH_META(c) "<meta http-equiv=refresh content=\"" c "\">"
static const struct { const char *name, *header, *body; } REFRESH_ROWS[] = {
    { "to", NULL, "<script>parent.mrSay(location.search.slice(1))</script>" },
    { "hdr", "0;url=/refresh/to?hdr", "x" },
    { "both", "1;url=/refresh/to?bothh", "<!doctype html>" REFRESH_META("2;url=/refresh/to?bothm") },
    { "now", NULL, "<!doctype html>" REFRESH_META("0;url=/refresh/to?now") },
    { "later", NULL, "<!doctype html>" REFRESH_META("2.9; URL = /refresh/to?later") },
    { "ins", NULL, "<script>onload = function () { var m = document.createElement('meta'); m.httpEquiv = 'Refresh';"
                   " m.content = '1,/refresh/to?ins'; document.body.appendChild(m); }</script>" },
    { "js", NULL, "<!doctype html>" REFRESH_META("0;url=javascript:parent.mrSay('ran')") REFRESH_META("1;url=/refresh/to?js") },
    { "rm", NULL, "<!doctype html>" REFRESH_META("1;url=/refresh/to?rm") "<script>document.querySelector('meta').remove()</script>" },
    { "two", NULL, "<!doctype html>" REFRESH_META("3;url=/refresh/to?twoa") REFRESH_META("1;url=/refresh/to?twob") },
    { "frag", NULL, "<!doctype html>" REFRESH_META("0;url=#z") "<script>onhashchange = function () {"
                    " parent.mrSay('frag' + navigation.currentEntry.index); }</script>" },
    { "stop", NULL, "<!doctype html>" REFRESH_META("1;url=/refresh/to?stop") "<script>onload = function () { setTimeout(stop, 100); }</script>" },
    { "quote", NULL, "<!doctype html>" REFRESH_META("0;url='/refresh/to?q'x'y") },
    { "nos", NULL, "<!doctype html>" "<noscript>" REFRESH_META("0;url=/refresh/to?nos") "</noscript>" },
    { "nav", NULL, "<!doctype html>" REFRESH_META("1;url=/refresh/to?nava") "<script>setTimeout(function () { location = '/refresh/to?navb'; }, 300)</script>" },
    { "again", NULL, "<script>if (parent.mrN++ < 2) document.write('<meta http-equiv=refresh content=1>');"
                     " else parent.mrSay('again' + navigation.currentEntry.index);</script>" },
    { "forever", NULL, "<!doctype html>" REFRESH_META("1") },
};

/* Opened at a fragment, the example of what decides where the refresh goes. */
static const char HTML_METAREDIRECT[] =
    "<!doctype html><html><body><script>"
    "var mtMeta = document.createElement('meta'); mtMeta.httpEquiv = 'refresh'; mtMeta.content = '1;url=' + location.hash.slice(1);"
    "document.head.appendChild(mtMeta);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
