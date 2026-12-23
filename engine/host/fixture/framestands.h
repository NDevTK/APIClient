/* The standing frame document (`framestands`): a CSS animation of half a second over an element, whose keyframes move no
   computed style here, and one fetch at its `animationend`. Each rendering opportunity until then has the animation to
   update and nothing to draw again, so HTML §8.1.7.3 update the rendering step 22 leaves the last frame standing
   (`_paintFramesStanding`). It states no geometry, so no browser value is asserted. One of test_forced.c's exploring
   documents (its TF_DOCS table), run as the person's world with its frames shown. */
#ifndef ENGINE_HOST_FIXTURE_FRAMESTANDS_H
#define ENGINE_HOST_FIXTURE_FRAMESTANDS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMESTANDS[] =
    "<!doctype html><html><head><style>@keyframes k { from { opacity: 1 } to { opacity: 0.5 } }"
    "#a { animation: k 0.5s; height: 20px }</style></head><body><div id=a></div>"
    "<script>document.getElementById('a').addEventListener('animationend', function () { fetch('/api/framestands'); });"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
