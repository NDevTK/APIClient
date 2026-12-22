/* The document of a menu list under an author's background, border or shadow (core/layout/layout_theme.h): either of its
   native appearances resets its line height, and only appearance none takes the select's own, as Chrome for Testing
   159.0.8154.112 answers its size and baseline.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CONTROLSTYLED_H
#define ENGINE_HOST_FIXTURE_CONTROLSTYLED_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CONTROLSTYLED[] =
    "<!doctype html><html><body><style>*{font:15px/20px Liberation Sans}body{margin:0}:root{--x:1px solid red"
    "}select{line-height:40px}.k{border:1px solid red}@layer a{.l{border-color:red}}</style><div id=d></div><"
    "script>"
    "function bx(h){var d=document.getElementById('d'),e,r,b;d.innerHTML='<span style=\"display:inline-block;w"
    "idth:5px;height:0\"></span>'+h;e=d.lastChild;r=e.getBoundingClientRect();b=d.firstChild.getBoundingClient"
    "Rect().bottom;return[r.width,r.height,b-r.top].join()}"
    "var d=document.getElementById('d');function ck(k,t){fetch('/api/cstyled/'+k+'?v='+t.join('_'))}"
    "ck('border',[bx('<select><option>ab</select>'),bx('<select style=\"border:1px solid red\"><option>ab</sele"
    "ct>'),bx('<select style=\"border:none\"><option>ab</select>'),bx('<select style=\"border-color:red\"><option"
    ">ab</select>'),bx('<select style=\"border-top-left-radius:4px\"><option>ab</select>')]);"
    "ck('background',[bx('<select style=\"background-color:red\"><option>ab</select>'),bx('<select style=\"backg"
    "round:none\"><option>ab</select>'),bx('<select style=\"background-size:auto\"><option>ab</select>'),bx('<se"
    "lect style=\"background-position:0 0\"><option>ab</select>'),bx('<select style=\"background-repeat:repeat\">"
    "<option>ab</select>')]);"
    "ck('other',[bx('<select style=\"box-shadow:0 0 1px red\"><option>ab</select>'),bx('<select style=\"box-shad"
    "ow:none\"><option>ab</select>'),bx('<select style=\"color:red\"><option>ab</select>'),bx('<select style=\"pa"
    "dding:2px\"><option>ab</select>'),bx('<select style=\"outline:1px solid red\"><option>ab</select>')]);"
    "ck('origin',[bx('<select style=\"border:revert\"><option>ab</select>'),bx('<select style=\"border:initial\">"
    "<option>ab</select>'),bx('<select style=\"border:inherit\"><option>ab</select>'),bx('<select style=\"border"
    ":var(--x)\"><option>ab</select>'),bx('<select style=\"border:var(--none)\"><option>ab</select>'),bx('<selec"
    "t class=k><option>ab</select>'),bx('<select class=l><option>ab</select>'),bx('<select class=k style=\"bor"
    "der:revert-layer\"><option>ab</select>'),bx('<select class=k style=\"border:revert\"><option>ab</select>')]"
    ");"
    "ck('look',[bx('<select style=\"appearance:none\"><option>ab</select>'),bx('<select style=\"appearance:none;"
    "border:1px solid red\"><option>ab</select>'),bx('<select style=\"appearance:menulist-button\"><option>ab</s"
    "elect>'),bx('<select style=\"appearance:button\"><option>ab</select>')]);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
