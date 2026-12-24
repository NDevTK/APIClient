/* Images that do not come (core/layout/image_fallback.h): what box each has, and how high it makes the line it stands on. With an
   `alt`, a `title`, neither, one or both sizes, by attribute and by style, as a block and out of the flow, and the same without a `src`.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_IMGFALLBACK_H
#define ENGINE_HOST_FIXTURE_IMGFALLBACK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_IMGFALLBACK[] =
    "<!doctype html><html><head><style>body{margin:8px;font:16px serif}p{margin:0;width:200px}</style></head><body><p"
    ">x<img src=data:image/png;base64,AAAA >y</p><p>x<img src=data:image/png;base64,AAAA alt=\"words here\">y</p><p>x"
    "<img src=data:image/png;base64,AAAA height=40>y</p><p>x<img src=data:image/png;base64,AAAA width=40 height=40>y<"
    "/p><p>x<img src=data:image/png;base64,AAAA width=40 height=40 alt=\"words here\">y</p><p>x<img src=data:image/pn"
    "g;base64,AAAA width=40 height=40 alt=\"\">y</p><p>x<img src=data:image/png;base64,AAAA height=40 alt=\"\">y</p><"
    "p>x<img src=data:image/png;base64,AAAA title=tip>y</p><p>x<img src=data:image/png;base64,AAAA alt=\" \">y</p><p>"
    "x<img src=data:image/png;base64,AAAA style=\"display:block\" alt=\"words here\">y</p><p>x<img src=data:image/png"
    ";base64,AAAA style=\"display:block;width:100%\">y</p><p>x<img src=data:image/png;base64,AAAA style=\"display:blo"
    "ck;width:100%;height:50px\" alt=\"words here\">y</p><p>x<img src=data:image/png;base64,AAAA style=\"width:100%;h"
    "eight:50px\">y</p><p>x<img src=data:image/png;base64,AAAA style=\"width:100%;height:auto\" alt=\"words here\">y<"
    "/p><p>x<img src=data:image/png;base64,AAAA style=\"max-width:100%;height:auto\">y</p><p>x<img src=data:image/png"
    ";base64,AAAA style=\"aspect-ratio:2;width:80px\">y</p><p>x<img src=data:image/png;base64,AAAA style=\"aspect-rat"
    "io:2;width:80px\" alt=\"words here\">y</p><p>x<img src=data:image/png;base64,AAAA width=40 height=30 style=\"wid"
    "th:100px;height:auto\">y</p><p>x<img src=data:image/png;base64,AAAA style=\"padding:5px;border:2px solid red\" a"
    "lt=\"words here\">y</p><p>x<img src=data:image/png;base64,AAAA style=\"position:absolute;width:60px\">y</p><p>x<"
    "img src=data:image/png;base64,AAAA style=\"vertical-align:middle\">y</p><p>x<img src=data:image/png;base64,AAAA "
    "alt=\"some words that are longer than the box is and wrap\">y</p><p>x<img src=data:image/png;base64,AAAA style="
    "\"display:inline-block;width:50px\" alt=\"words here\">y</p><p>x<img >y</p><p>x<img alt=words>y</p><p>x<img heig"
    "ht=40>y</p><p>x<img width=40 height=30>y</p><p>x<img height=40 alt=w>y</p><script>addEventListener('load',functi"
    "on(){setTimeout(function(){var r=[].map.call(document.querySelectorAll('img'),function(e){var b=e.getBoundingCli"
    "entRect(),p=e.parentNode.getBoundingClientRect();return Math.round(b.width*100)/100+'x'+Math.round(b.height*100)"
    "/100+'@'+(b.left-p.left)+'/'+Math.round(p.height*100)/100});for(var i=0;i<r.length;i+=7)fetch('/api/imgfall/'+i/"
    "7+'?v='+r.slice(i,i+7).join())},300)})</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
