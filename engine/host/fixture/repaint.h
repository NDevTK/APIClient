/* The repaint document: writes that change what a document shows and are neither an attribute nor a child of it, one in each
   of six child documents that ask no animation frame. HTML §8.1.7.3 Processing model's update the rendering updates the
   documents something changed in, so each is painted only where its own write asked for it, and a timer 100 ms on finds
   the new colour through the embedder's frame. The colours are the page's own but the list box's, which is Chrome's.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REPAINT_H
#define ENGINE_HOST_FIXTURE_REPAINT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REPAINT[] =
    "<!doctype html><html><style>body{margin:0}iframe{position:absolute;left:0;width:60px;height:30px;border:0}</style><body>"
    "<script>"
    "var rpA='position:absolute;left:0;top:0;width:60px;height:30px;box-sizing:border-box;border:0;padding:0;background:#fff;',"
    "rpW=[[\"<style>button:focus{background:#010203!important;outline:none}</style><button id=e style='\"+rpA+\"'></button>\","
    "function(e){e.focus()}],"
    "[\"<input id=e type=color value=#ffffff style='\"+rpA+\"'>\",function(e){e.value='#040506'}],"
    "[\"<canvas id=e width=60 height=30 style='\"+rpA+\"'></canvas>\","
    "function(e){var c=e.getContext('2d');c.fillStyle='#0d0e0f';c.fillRect(0,0,60,30)}],"
    "[\"<div id=e style='\"+rpA+\"overflow:hidden'><div style='height:30px'></div><div style='height:30px;background:#070809'>"
    "</div></div>\",function(e){e.scrollTop=30}],"
    "[\"<div id=e style='\"+rpA+\"background:#0a0b0c'><div style='height:30px;background:#fff'></div></div>\","
    "function(e){e.attachShadow({mode:'open'})}],"
    "[\"<select id=e size=2 style='\"+rpA+\"'><option style='height:30px'></option><option></option></select>\","
    "function(e){e.selectedIndex=0}]],"
    "rpD=rpW.map(function(w,i){var f=document.createElement('iframe');f.style.top=i*40+'px';document.body.appendChild(f);"
    "f.contentDocument.body.innerHTML=w[0];return f.contentDocument});"
    "function rpRead(){return rpW.map(function(w,i){return paintedFramePixel(30,i*40+15)}).join('_')}"
    "setTimeout(function(){var v=rpRead();rpW.forEach(function(w,i){w[1](rpD[i].getElementById('e'))});"
    "setTimeout(function(){fetch('/api/repaint?a='+v+'&b='+rpRead())},100)},100);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
