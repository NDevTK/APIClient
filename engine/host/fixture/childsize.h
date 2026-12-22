/* The document of a child navigable's size (HTML §15.3.2 "The page"; core/frame/viewport.h's viewport_size_child): frames
   that are hidden, transparent, scaled, far, empty, padded, of a fractional size, and in a container that is not rendered;
   then one narrowed and one no longer rendered. Read in a task after a frame, as Chrome for Testing 159.0.8154.112
   answers. The run paints nothing, since the document reads no frame of its own.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CHILDSIZE_H
#define ENGINE_HOST_FIXTURE_CHILDSIZE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CHILDSIZE[] =
    "<!doctype html><html><head><style>iframe{width:200px;height:100px;border:2px solid}</style></head><body>"
    "<iframe id=plain style=\"\" srcdoc=x></iframe><iframe id=hidden style=\"visibility:hidden\" srcdoc=x></ifram"
    "e><iframe id=opacity style=\"opacity:0\" srcdoc=x></iframe><iframe id=none style=\"display:none\" srcdoc=x><"
    "/iframe><iframe id=scale style=\"transform:scale(2)\" srcdoc=x></iframe><iframe id=far style=\"position:abs"
    "olute;top:9000px\" srcdoc=x></iframe><iframe id=zero style=\"width:0;height:0\" srcdoc=x></iframe><iframe i"
    "d=pad style=\"padding:10px;border:3px solid\" srcdoc=x></iframe><iframe id=frac style=\"width:200.5px;heigh"
    "t:50.4px\" srcdoc=x></iframe><iframe id=later style=\"\" srcdoc=x></iframe><div style=\"display:none\"><ifram"
    "e id=inner srcdoc=x></iframe></div><div style=\"visibility:hidden\"><iframe id=inhid srcdoc=x></iframe></d"
    "iv><script>function sz(){return [].map.call(document.querySelectorAll('iframe'),function(f){return f.con"
    "tentWindow.innerWidth+'x'+f.contentWindow.innerHeight}).join('_')}function frame(f){requestAnimationFram"
    "e(function(){setTimeout(f,0)})}addEventListener('load',function(){frame(function(){fetch('/api/childsize"
    "?v='+sz());document.getElementById('later').style.display='none';document.getElementById('plain').style."
    "width='77px';frame(function(){fetch('/api/childsize-after?v='+sz())})})})</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
