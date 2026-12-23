/* The standing frame document (`framestands`): four CSS animations of half a second, and one fetch at the last `animationend`.
   One holds the value its element has, one goes in two steps, one has a plateau in its first half and jumps after it, and
   one waits out a delay. Each rendering opportunity has the animations to update, and all but the few in which a value moved
   have nothing to draw again, so HTML §8.1.7.3 update the rendering step 22 leaves the last frame standing
   (`_paintFramesStanding`). It states no geometry, so no browser value is asserted. One of test_forced.c's exploring
   documents (its TF_DOCS table), run as the person's world with its frames shown. */
#ifndef ENGINE_HOST_FIXTURE_FRAMESTANDS_H
#define ENGINE_HOST_FIXTURE_FRAMESTANDS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMESTANDS[] =
    "<!doctype html><html><head><style>@keyframes k { from { opacity: 1 } to { opacity: 1 } }"
    "@keyframes s { from { transform: rotate(0deg) } to { transform: rotate(360deg) } }"
    "@keyframes p { 0%, 50% { opacity: 0.2 } 50.01%, 100% { opacity: 0.8 } }"
    "div { height: 20px } #a { animation: k 0.5s } #b { animation: s 0.5s steps(2) } #c { animation: p 0.5s }"
    "#d { animation: s 0.01s 0.49s }</style></head><body><div id=a></div><div id=b></div><div id=c></div><div id=d></div>"
    "<script>var n = 0; document.addEventListener('animationend', function () { if (++n === 4) fetch('/api/framestands'); });"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
