/* The lazy image document (`lazyimg`): HTML §2.5.7 "Lazy loading attributes" for `<img loading=lazy>` on a
 * 1280x720 viewport with both scroll bars, whose lazy load intersection observer dilates it by Chrome 155's 1250px top and
 * bottom and 625px left and right. Ten-pixel images at absolute positions: `in` in view, `near` at top 1945 and `far` at
 * 1960 (the dilated bottom is 1955), `xin` at left 1875 and `xout` at 1895 (the dilated right is 1890), `below`
 * at top 5000, `eager` at 5000 whose `loading` a task sets to eager, `plain` at 5000 with no attribute, and `none`
 * with `display: none`. In Chrome for Testing 159.0.8154.112 a load requests in, near, xin, eager and plain and no
 * other; scrolling to the bottom adds below. One of test_forced.c's exploring documents (its TF_DOCS table); it
 * ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LAZYIMG_H
#define ENGINE_HOST_FIXTURE_LAZYIMG_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LAZYIMG[] =
    "<!doctype html><html><head><style>"
    "body { margin: 0; height: 6000px; width: 3000px; position: relative; }"
    "img { position: absolute; width: 10px; height: 10px; }"
    "</style></head><body>"
    "<img loading=\"lazy\" src=\"/img/lz-in.png\" style=\"left:100px;top:100px\">"
    "<img loading=\"lazy\" src=\"/img/lz-near.png\" style=\"left:100px;top:1945px\">"
    "<img loading=\"lazy\" src=\"/img/lz-far.png\" style=\"left:200px;top:1960px\">"
    "<img loading=\"lazy\" src=\"/img/lz-xin.png\" style=\"left:1875px;top:100px\">"
    "<img loading=\"lazy\" src=\"/img/lz-xout.png\" style=\"left:1895px;top:200px\">"
    "<img loading=\"lazy\" src=\"/img/lz-below.png\" style=\"left:100px;top:5000px\">"
    "<img id=\"lzEager\" loading=\"lazy\" src=\"/img/lz-eager.png\" style=\"left:200px;top:5000px\">"
    "<img src=\"/img/lz-plain.png\" style=\"left:300px;top:5000px\">"
    "<img loading=\"lazy\" src=\"/img/lz-none.png\" style=\"display:none\">"
    "<script>"
    "setTimeout(function () { document.getElementById('lzEager').loading = 'eager'; fetch('/api/lz-done'); }, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
