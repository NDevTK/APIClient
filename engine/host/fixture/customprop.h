/* The custom property document: css-variables-1 §2 and §3, CSS Properties and Values API 1's `@property` and css-env-1's env(),
   read by getComputedStyle on an element and its parent. Each value is Chrome 159.0.8154.112's for this page's own bytes.
   - `scope`: whose var()s an inherited value's are, and the CSS-wide keywords.
   - `cycle`: dependency cycles, by way of a fallback, a registration and a font-relative length.
   - `text`: what substitution writes between two tokens, an empty value and an escaped name.
   - `typed`: a registered value's computed form for each syntax component, and a value outside its syntax.
   - `env`: the environment variables, their fallbacks and the grammar.
   - `font`: the resolved `font` shorthand.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CUSTOMPROP_H
#define ENGINE_HOST_FIXTURE_CUSTOMPROP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CUSTOMPROP[] =
    "<!doctype html><html><head><style>"
    "@property --len{syntax:'<length>';inherits:true;initial-value:3px}@property --ni{syntax:'<length>';inherits:false;init"
    "ial-value:3px}@property --col{syntax:'<color>';inherits:true;initial-value:red}@property --num{syntax:'<number>';inher"
    "its:true;initial-value:1}@property --int{syntax:'<integer>';inherits:true;initial-value:1}@property --pct{syntax:'<per"
    "centage>';inherits:true;initial-value:1%}@property --lp{syntax:'<length-percentage>';inherits:true;initial-value:1%}@p"
    "roperty --ang{syntax:'<angle>';inherits:true;initial-value:1deg}@property --tm{syntax:'<time>';inherits:true;initial-v"
    "alue:1s}@property --res{syntax:'<resolution>';inherits:true;initial-value:1dppx}@property --lst{syntax:'<length>#';inh"
    "erits:true;initial-value:1px, 2px}@property --sp{syntax:'<length>+';inherits:true;initial-value:1px 2px}@property --id"
    "{syntax:'big | small | <length>';inherits:true;initial-value:big}@property --ci{syntax:'<custom-ident>';inherits:true;"
    "initial-value:big}@property --tl{syntax:'<transform-list>';inherits:true;initial-value:scale(2)}@property --tf{syntax:"
    "'<transform-function>';inherits:true;initial-value:scale(2)}@property --url{syntax:'<url>';inherits:true;initial-value"
    ":url(https://x.test/a)}@property --img{syntax:'<image>';inherits:true;initial-value:url(https://x.test/a)}@property --"
    "str{syntax:'<string>';inherits:true;initial-value:'a'}@property --uni{syntax:'*';inherits:false;initial-value:q}@prope"
    "rty --un2{syntax:'*';inherits:true}"
    "</style></head><body><div id=p><div id=c></div></div>"
    "<script>"
    "var D=document,U='/api/cpp/',P=D.getElementById('p'),C=D.getElementById('c'),G={\"scope\":[[\"--a:var(--b);--b:1\",\"--b:2\""
    ",\"--a,--b\"],[\"--a:var(--b);--b:7\",\"--b:var(--a)\",\"--a,--b\"],[\"--a:5\",\"--a:initial;--b:var(--a,x)\",\"--a,--b\"],[\"--a:5\","
    "\"--a:inherit\",\"--a\"],[\"--a:5\",\"--a:unset\",\"--a\"],[\"--a:5\",\"--a:revert\",\"--a\"],[\"--a:5\",\"--a:var(--z,inherit)\",\"--a\"],["
    "\"--a:5\",\"--a:var(--z,initial)\",\"--a\"],[\"--a:5\",\"--a:var(--z,unset)\",\"--a\"],[\"--a:1\",\"--A:2\",\"--a,--A\"],[\"--a:var(--b,b"
    "lue)\",\"--b:red;color:var(--a)\",\"color\"],[\"--s:14px;--f:400 var(--s)/20px serif\",\"--s:13px;font:var(--f)\",\"font-size,--"
    "f\"],[\"font-size:20px;--a:2em\",\"font-size:10px;width:var(--a)\",\"width,--a\"]],\"cycle\":[[\"\",\"--a:var(--b,1);--b:var(--a,2"
    ");--c:var(--a,3)\",\"--a,--b,--c\"],[\"\",\"--a:var(--c,var(--b));--c:1;--b:var(--a)\",\"--a,--b\"],[\"\",\"--a:var(--c,var(--b));"
    "--b:var(--a)\",\"--a,--b\"],[\"--a:5\",\"--a:var(--a,1)\",\"--a\"],[\"--a:5\",\"--b:var(--a);--a:var(--b)\",\"--a,--b\"],[\"--uni:1\",\""
    "--uni:var(--uni)\",\"--uni\"],[\"\",\"font-size:var(--len);--len:2em\",\"--len,font-size\"],[\"\",\"font-size:var(--x);--x:2em\",\"-"
    "-x,font-size\"],[\"\",\"font-size:var(--len);--len:2rem\",\"--len,font-size\"],[\"\",\"--len:var(--b);--b:var(--len)\",\"--len,--b"
    "\"]],\"text\":[[\"\",\"--a:;--b:var(--a);--c:x var(--a) y;--d:var(--a,z)\",\"--a,--b,--c,--d\"],[\"\",\"--a:1;--b:var(--a)px;--c:v"
    "ar(--a)var(--a);--d:-var(--a);--e:a/\\u002a*/b;--f:var( --a );--g:x/\\u002a*/var(--a)\",\"--b,--c,--d,--e,--f,--g\"],[\"\",\"-"
    "-a:var(--z);--b:var(--a,2)\",\"--a,--b\"],[\"\",\"--b:var(--z,);--c:var(--z,  a  b )x;--d:var(--z,a,b)\",\"--b,--c,--d\"],[\"\",\""
    "--a:\\\"x\\\";--b:var(--a)y;--c:var(--a)var(--a)\",\"--b,--c\"],[\"\",\"--a:{x:y};--b:var(--a)\",\"--b\"],[\"\",\"--\\\\61:3;--b:var(--\\"
    "\\61)\",\"--a,--b\"],[\"\",\"--a:3;--b:var(--a)-1;--c:var(--a)%;--d:var(--a)+1;--e:.var(--a);--f:var(--a)/var(--a)\",\"--b,--c,"
    "--d,--e,--f\"],[\"\",\"--a:a;--b:var(--a)(x);--c:var(--a)#fff;--d:var(--a)-->;--e:url(x)var(--a)\",\"--b,--c,--d,--e\"],[\"\",\""
    "--a:#q;--b:var(--a)--x;--c:5px;--d:var(--c)-x\",\"--b,--d\"],[\"\",\"width:var(--a)px;--a:1;height:var(--h)var(--k);--h:4px;"
    "--k:\",\"width,height\"],[\"\",\"margin:var(--a)var(--b);--a:1px;--b:2px\",\"margin-left,margin-top\"]],\"typed\":[[\"--len:9px;--"
    "ni:9px\",\"--len:1in;--ni:2em\",\"--len,--ni\"],[\"--len:9px;--ni:9px\",\"--len:calc(1px + 2em);--ni:1\",\"--len,--ni\"],[\"--len:"
    "9px;--ni:9px\",\"--len:1;--ni:inherit\",\"--len,--ni\"],[\"--len:9px;--ni:9px\",\"--len:initial;--ni:unset\",\"--len,--ni\"],[\"--"
    "len:9px;--ni:9px\",\"--len:var(--z);--ni:var(--z,1cm)\",\"--len,--ni\"],[\"--len:9px;--ni:9px\",\"--q:4pt;--len:var(--q);--ni:"
    "10%\",\"--len,--ni\"],[\"--len:9px;--ni:9px\",\"--len:max(1px,2px);--ni:0\",\"--len,--ni\"],[\"--len:9px;--ni:9px\",\"--len:-1px;-"
    "-ni:1rem\",\"--len,--ni\"],[\"--len:9px;--ni:9px\",\"\",\"--len,--ni\"],[\"--len:9px;--ni:9px\",\"--len:var(--q);--q:2em;font-size"
    ":10px\",\"--len,--ni\"],[\"--len:2em\",\"font-size:10px\",\"--len\"],[\"color:green\",\"--col:blue\",\"--col\"],[\"color:green\",\"--col"
    ":#fff\",\"--col\"],[\"color:green\",\"--col:currentcolor\",\"--col\"],[\"color:green\",\"--col:rgb(1 2 3 / 50%)\",\"--col\"],[\"color:"
    "green\",\"--col:hsl(120 100% 50%)\",\"--col\"],[\"color:green\",\"--col:color(srgb 1 0 0)\",\"--col\"],[\"color:green\",\"--col:x\",\""
    "--col\"],[\"\",\"--num:1.50;--int:7;--pct:5.0%;--lp:calc(1em + 5%)\",\"--num,--int,--pct,--lp\"],[\"\",\"--num:calc(1/3);--int:c"
    "alc(7.5);--pct:calc(1% + 2%);--lp:2em\",\"--num,--int,--pct,--lp\"],[\"\",\"--int:1.5;--num:1px\",\"--int,--num\"],[\"\",\"--num:1"
    "e3;--int:+5\",\"--num,--int\"],[\"\",\"--ang:.5turn;--tm:500ms;--res:96dpi\",\"--ang,--tm,--res\"],[\"\",\"--ang:1rad;--tm:calc(1s"
    " + 1ms);--res:2x\",\"--ang,--tm,--res\"],[\"\",\"--lst:1em, 2em;--sp:1em   2em;--id:small;--ci:Foo\",\"--lst,--sp,--id,--ci\"],"
    "[\"\",\"--id:SMALL;--ci:inherit\",\"--id,--ci\"],[\"\",\"--id:1em;--ci:default\",\"--id,--ci\"],[\"\",\"--tl:translate(1em,2%)  rotat"
    "e(.5turn);--tf:scale(calc(1 + 1))\",\"--tl,--tf\"],[\"\",\"--url:url(https://x.test/b);--img:url(https://x.test/c)\",\"--url,-"
    "-img\"],[\"--uni:1;--un2:2\",\"\",\"--uni,--un2\"],[\"--un2:4\",\"--un2:var(--z)\",\"--un2\"],[\"--un2:4\",\"--un2:initial;--a:var(--u"
    "n2,y)\",\"--un2,--a\"]],\"env\":[[\"\",\"--b:env(safe-area-inset-top,q);--c:env(keyboard-inset-height);--d:env(preferred-text-"
    "scale);--e:env(titlebar-area-x,q);--f:env(SAFE-AREA-INSET-TOP,q)\",\"--b,--c,--d,--e,--f\"],[\"\",\"padding-left:calc(5px + "
    "env(safe-area-inset-left));width:env(q,10px)\",\"padding-left,width\"],[\"\",\"width:7px;width:env()\",\"width\"],[\"\",\"width:en"
    "v(q 1,3px)\",\"width\"],[\"\",\"width:7px;width:env(q x,3px)\",\"width\"],[\"\",\"width:env(q,var(--x));--x:7px\",\"width\"],[\"\",\"wid"
    "th:var(--x);--x:env(q,8px)\",\"width\"],[\"\",\"width:max(3px,env(safe-area-inset-top))\",\"width\"],[\"\",\"padding:env(safe-area"
    "-inset-top) env(q,4px)\",\"padding-top,padding-left\"]],\"font\":[[\"\",\"font:italic bold 12px/30px Georgia, serif\",\"font\"],["
    "\"\",\"font:12px x\",\"font\"],[\"\",\"font:12px x;font-variant:small-caps\",\"font\"],[\"\",\"font:12px x;font-variant-ligatures:non"
    "e\",\"font\"],[\"\",\"font:12px x;font-kerning:none\",\"font\"],[\"\",\"font:12px x;font-stretch:condensed\",\"font\"],[\"\",\"font:12px"
    " x;font-stretch:77%\",\"font\"],[\"\",\"font-size:2em\",\"font\"],[\"\",\"font:12px x;font-variant-caps:all-small-caps\",\"font\"],[\""
    "\",\"font:12px x;font-optical-sizing:none\",\"font\"],[\"\",\"font:12px x;line-height:2\",\"font\"],[\"\",\"font:12px x;font-weight:"
    "450\",\"font\"],[\"\",\"font:oblique 10deg 12px x\",\"font\"],[\"\",\"font:12px x;font-synthesis:none\",\"font\"],[\"\",\"\",\"font\"],[\"\","
    "\"font:12px x;font-variant-position:sub\",\"font\"]]};for(var g in G){var o=[];G[g].forEach(function(t){P.style.cssText='w"
    "idth:200px;font-size:20px;'+t[0];C.style.cssText=t[1];var c=getComputedStyle(C);o.push(t[2].split(',').map(function(n)"
    "{return c.getPropertyValue(n)}).join('~'))});fetch(U+g+'?v='+encodeURIComponent(o.join('|')))}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
