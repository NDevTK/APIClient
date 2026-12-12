/* A query container whose content width is a layout question (`cqdrive`): a CSS Conditional 5 §5.4 `@container`
 * rule over the descendants of an `inline-size` query container that is a flex item, whose width is css-flexbox-1
 * §9.7's used main size. Every resting step that asks a descendant's style first asks that container's content
 * width, which a resting drive defers as a suspended question rather than spending an allowance: the img's
 * §4.8.4.3.5 selection asks its box tests in its microtask, getAnimations({ subtree: true }) walks the subtree's
 * styles (Web Animations §6.8), and the rAF callback reads offsetWidth. `w` is the img's width the rule gives,
 * `s` the span's, `c` the container's and `n` the animation count. Chrome for Testing 155.0.8059.84
 * (FONTCONFIG_FILE=paint6-chrome/fonts.conf) gives every value expected; no row reads a font metric.
 * One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c
 * defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CQDRIVE_H
#define ENGINE_HOST_FIXTURE_CQDRIVE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CQDRIVE[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>cqdrive</title><style>body { margin: 0; } .f { displa"
    "y: flex; width: 400px; } .c { container-type: inline-size; flex: 1; } @container (width > 100px) { .c img { widt"
    "h: 50px; } .c span { display: inline-block; width: 7px; } }</style></head><body><div class=\"f\"><div class=\"c"
    "\" id=\"c\"><img id=\"i\" width=\"20\" height=\"30\"><span id=\"s\"></span></div><div style=\"width:100px\"></di"
    "v></div><script>var i=document.getElementById('i'),c=document.getElementById('c'),n=c.getAnimations({subtree:tr"
    "ue}).length;requestAnimationFrame(function(){fetch('/api/cqdrive?w='+i.offsetWidth+'&s='+document.getElementByI"
    "d('s').offsetWidth+'&c='+c.offsetWidth+'&n='+n);});</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
