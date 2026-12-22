/* THE KEY-ROOM DOCUMENTS: one large object every world adds keys to, under a RAM limit the run reaches. The object
   holds 14000 keys and the page asks eleven unknown parameters in turn, adding a key to it on each arm, with a
   microtask between two questions, so 2048 worlds stand on one key order and each holds a list a few keys longer. The
   `room_mib` of each document's TF_DOCS row is what the run may add to the process's private memory. A world's cost is
   its own keys, so the run ends in every room with members sold and every arm's request recorded; a switch, a sale or
   a restore that copies the object's key list, or allocates where no sale is open to it, aborts in the tight ones.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_KEYROOM_H
#define ENGINE_HOST_FIXTURE_KEYROOM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define KEYROOM_PAGE(url)                                                                                 \
    "<!doctype html><html><body>"                                                                         \
    "<script>"                                                                                            \
    "var krBig = {};"                                                                                     \
    "for (var i = 0; i < 14000; i++) krBig['m' + i] = 1;"                                                 \
    "(async function () {"                                                                                \
    "  var q = new URLSearchParams(location.search), arms = 0;"                                           \
    "  for (var i = 0; i < 11; i++) {"                                                                    \
    "    if (q.get('k' + i) === 'a') { krBig['x' + i] = 1; arms++; } else krBig['y' + i] = 2;"            \
    "    await 0;"                                                                                        \
    "  }"                                                                                                 \
    "  fetch('" url "?a=' + arms + '&n=' + Object.keys(krBig).length);"                                   \
    "})();"                                                                                               \
    "</script>"                                                                                           \
    TF_CANVAS_INK                                                                                         \
    "</body></html>"

static const char HTML_KEYROOM[] = KEYROOM_PAGE("/api/keyroom/wide");
static const char HTML_KEYROOMTIGHT[] = KEYROOM_PAGE("/api/keyroom/tight");

#endif
