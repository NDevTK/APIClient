/* The scroll restoration documents: HTML §7.4.6.5 "Persisted history entry state" over a same-document traversal, as
   Chrome 159.0.8154.112 reads each of them. One of test_forced.c's exploring documents each (its TF_DOCS table).
   Chrome keeps the outgoing entry's position at a push as well, a step the text lacks: HTML §7.4.6.1 saves persisted
   state in activate history entry alone, which `pushState` does not reach.
   `scrollrestore` scrolls to 400, pushes an entry, scrolls to 900 and goes back: the first entry holds the 400 of the
   push, which is restored after popstate (r1=400; the text restores nothing and leaves 900).
   `scrollclamp` pushes at 1500 and shrinks the document before going back: the kept 1500 lies outside the document's
   scrolling area, and it lands at 0 (r2=0).
   `scrollfwd` goes back from 900, scrolls to 200 in that popstate and asks to go forward. Step 6.4.4 of §7.4.6.2
   restores the first entry's 400 after that popstate, over the 200, so the second popstate reads 400 (p=400; 200 under
   the text, whose first entry holds nothing). Then the pushed entry's 900 is restored (r3=900). `scrollfwdclamp` shrinks
   the document to 100px inside the second popstate, so the 900 clamps into an empty scrolling area (r4=0).
   Each ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SCROLLRESTORE_H
#define ENGINE_HOST_FIXTURE_SCROLLRESTORE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCROLLRESTORE[] =
    "<!doctype html><html>"
    "<body style=\"margin:0\"><div style=\"height:3000px\"></div>"
    "<script>"
    "scrollTo(0,400);history.pushState({a:1},'','#b');scrollTo(0,900);"
    "addEventListener('popstate',function(){var p=scrollY;"
    "setTimeout(function(){fetch('/api/scrollrestore?p='+p+'&r1='+scrollY);},200);});"
    "history.back();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_SCROLLCLAMP[] =
    "<!doctype html><html>"
    "<body style=\"margin:0\"><div id=t style=\"height:3000px\"></div>"
    "<script>"
    "scrollTo(0,1500);history.pushState({a:1},'','#b');scrollTo(0,0);"
    "document.getElementById('t').style.height='100px';"
    "addEventListener('popstate',function(){"
    "setTimeout(function(){fetch('/api/scrollclamp?r2='+scrollY);},200);});"
    "history.back();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_SCROLLFWD[] =
    "<!doctype html><html>"
    "<body style=\"margin:0\"><div style=\"height:3000px\"></div>"
    "<script>"
    "scrollTo(0,400);history.pushState({a:1},'','#b');scrollTo(0,900);var n=0;"
    "addEventListener('popstate',function(){n++;if(n==1){scrollTo(0,200);history.forward();return;}var p=scrollY;"
    "setTimeout(function(){fetch('/api/scrollfwd?p='+p+'&r3='+scrollY);},200);});"
    "history.back();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_SCROLLFWDCLAMP[] =
    "<!doctype html><html>"
    "<body style=\"margin:0\"><div id=t style=\"height:3000px\"></div>"
    "<script>"
    "scrollTo(0,400);history.pushState({a:1},'','#b');scrollTo(0,900);var n=0;"
    "addEventListener('popstate',function(){n++;if(n==1){scrollTo(0,200);history.forward();return;}var p=scrollY;"
    "document.getElementById('t').style.height='100px';"
    "setTimeout(function(){fetch('/api/scrollfwdclamp?p='+p+'&r4='+scrollY);},200);});"
    "history.back();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
