/* The document of a form control's `auto` width where its box is block-level (HTML §15.5.3 "Button layout",
   core/layout/used_value.h's used_value_auto_width_fits_content): buttons, inputs, selects and a textarea that are
   blocks, flex or grid containers; their margins, limits and box sizing; a percentage and a ratio; a control in the band
   beside a float; controls that are flex or grid items, whose container stretches them; and a list box and a fieldset. Each value is the control's
   x, y, width and height in its container, as Chrome for Testing 159.0.8154.112 answers.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FITCONTROL_H
#define ENGINE_HOST_FIXTURE_FITCONTROL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FITCONTROL[] =
    "<!doctype html><html><head><meta charset=utf-8><style>body{margin:0;font:16px/20px sans-serif}.c{wid"
    "th:300px;margin-bottom:10px;overflow:hidden}button,input,select,textarea{font:16px/20px sans-serif}<"
    "/style></head><body><div class=c id=bk><button style=\"display:block\">ab cd</button></div><div clas"
    "s=c id=bf><button style=\"display:flex\">ab cd</button></div><div class=c id=bg><button style=\"disp"
    "lay:grid\">ab cd</button></div><div class=c id=is><input type=submit value=\"ab cd\" style=\"display"
    ":block\"></div><div class=c id=ib><input type=button value=\"ab cd\" style=\"display:flex\"></div><d"
    "iv class=c id=it><input style=\"display:block\"></div><div class=c id=ic><input type=checkbox style="
    "\"display:block\"></div><div class=c id=ta><textarea style=\"display:block\"></textarea></div><div c"
    "lass=c id=sm><select style=\"display:block\"><option>ab cd</select></div><div class=c id=sl><select "
    "multiple style=\"display:block\"><option>ab cd</select></div><div class=c id=xt><input value=ab styl"
    "e=\"display:flex\"></div><div class=c id=xp><input placeholder=ab style=\"display:flex;width:100%;he"
    "ight:40px\"></div><div class=c id=xs><select style=\"display:grid\"><option>ab cd</select></div><div"
    " class=c id=xa><textarea style=\"display:flex\">ab</textarea></div><div class=c id=xc><input type=fi"
    "le style=\"display:grid\"></div><div class=c id=xi><input value=ab style=\"display:inline-flex\"></d"
    "iv><div class=c id=xb><input type=submit value=\"ab cd\" style=\"display:inline-grid;width:120px\"><"
    "/div><div class=c id=ce><button style=\"display:block;margin:0 auto\">ab cd</button></div><div class"
    "=c id=ml><button style=\"display:block;margin-left:auto\">ab cd</button></div><div class=c id=mn><bu"
    "tton style=\"display:block;min-width:150px\">ab cd</button></div><div class=c id=mx><button style=\""
    "display:block;max-width:30px\">ab cd</button></div><div class=c id=nr><button style=\"display:block;"
    "margin:0 270px 0 0\">ab cd</button></div><div class=c id=bb><button style=\"display:block;box-sizing"
    ":content-box;padding:0 10px\">ab cd</button></div><div class=c id=pc><button style=\"display:block;p"
    "adding:0\"><i style=\"display:block;width:50%;height:5px\"></i>ab cd</button></div><div class=c id=r"
    "a><button style=\"display:block;aspect-ratio:3;height:60px\">ab cd</button></div><div class=c id=dv>"
    "<div>ab</div></div><div class=c id=fs><fieldset style=\"margin:0\">ab</fieldset></div><div class=c i"
    "d=fl><p style=\"float:left;width:200px;height:30px\"></p><button style=\"display:block\">ab cd</butt"
    "on></div><div class=c id=fn><p style=\"float:left;width:255px;height:30px\"></p><button style=\"disp"
    "lay:block\">ab cd</button></div><div class=c id=fw><p style=\"float:left;width:290px;height:30px\"><"
    "/p><button style=\"display:block\">ab cd</button></div><div class=c id=ifc style=\"display:flex;flex"
    "-direction:column\"><button>ab cd</button></div><div class=c id=ifs style=\"display:flex;flex-direct"
    "ion:column;align-items:flex-start\"><button style=\"display:block\">ab cd</button></div><div class=c"
    " id=igr style=\"display:grid\"><button>ab cd</button></div><div class=c id=igs style=\"display:grid\""
    "><select><option>ab cd</select></div><div class=c id=igt style=\"display:grid\"><input></div><div cl"
    "ass=c id=iga style=\"display:grid;height:80px\"><button style=\"display:block\">ab cd</button></div>"
    "<script>function m(k,t){fetch('/api/fitc/'+k+'?v='+t.map(function(i){var d=document.getElementById(i"
    "),r=d.lastElementChild.getBoundingClientRect(),q=d.getBoundingClientRect();return[r.x-q.x,r.y-q.y,r."
    "width,r.height].join('_')}).join('|'))}m('controls',['bk','bf','bg','is','ib','it','ic','ta','sm']);"
    "m('inner',['xt','xp','xs','xa','xc','xi','xb']);m('margins',['ce','ml','mn','mx','nr','bb']);m('cont"
    "ent',['pc','ra','dv']);m('fine',['sl','fs']);m('floats',['fl','fn','fw']);m('items',['ifc','ifs','ig"
    "r','igs','igt','iga'])</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
