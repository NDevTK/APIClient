/* css-syntax-3 §5.5.8 "Consume a component value" over the properties whose values are lists: a function, a string or a
 * url ends where it closes, so a minifier that drops the space after one has written the same value. Each row sets one
 * declaration with and without those spaces and says whether the two resolve alike, as Chrome 159.0.8154.112 answers. */
#ifndef ENGINE_HOST_FIXTURE_TIGHTVALUES_H
#define ENGINE_HOST_FIXTURE_TIGHTVALUES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TIGHTVALUES[] =
    "<!doctype html><html><body>"
    "<script>"
    "var T=['transform:translate(1px)~rotate(2deg)~scale(2)','filter:blur(1px)~brightness(2)','backdrop-filter:blur(1px)~br"
    "ightness(2)','background:url(a.png)~no-repeat,linear-gradient(red,blue)~50% 50%/10px 10px','background:linear-gradient"
    "(red,blue)~repeat-x','background:rgb(1,2,3)~url(a.png)','background-position:calc(1px + 1%)~calc(2px)','background-siz"
    "e:calc(10px)~calc(20px)','background-image:linear-gradient(rgb(1,2,3)~10%,blue)','background-image:radial-gradient(cir"
    "cle at calc(10px)~calc(20px),red,blue)','background-image:conic-gradient(from calc(10deg)~at 10px 10px,red,blue)','bac"
    "kground-image:linear-gradient(calc(10deg),rgb(1,2,3)~calc(1px)~calc(2px),blue)','box-shadow:rgb(1,2,3)~0 1px 2px','box"
    "-shadow:0 1px 2px rgba(0,0,0,.5)~inset','box-shadow:calc(1px)~calc(2px)~rgb(1,2,3)','text-shadow:rgb(1,2,3)~1px 1px','"
    "border:calc(1px)~solid rgb(1,2,3)','border-top:rgb(1,2,3)~solid 1px','outline:rgb(1,2,3)~solid 1px','margin:calc(1px)~"
    "calc(2px)','padding:calc(1px)~calc(2px)~calc(3px)','border-radius:calc(1px)~calc(2px)/calc(3px)','border-top-left-radi"
    "us:calc(1px)~calc(2px)','border-radius:1px calc(2px + 1px)~3px','border:3px solid;border-color:rgb(1,2,3)~red','border"
    ":3px solid;border-width:calc(1px)~2px','font:bold calc(10px)~\"A b\",serif','font:12px~\"A b\"','transition:opacity ca"
    "lc(1s)~cubic-bezier(0,0,1,1)~calc(2s)','transition:all 1s steps(2)~2s','animation:steps(2)~x 1s','animation:1s cubic-b"
    "ezier(0,0,1,1)~x 2s','clip-path:inset(calc(1px)~calc(2px)~round 3px)','clip-path:circle(calc(1px)~at 10px 10px)','clip"
    "-path:inset(1px)~padding-box','flex:2 1 calc(10px)','transform-origin:calc(1px)~calc(2px)','perspective-origin:calc(1p"
    "x)~calc(2px)','grid-template-areas:\"a b\"~\"c d\"','grid-template-rows:minmax(1px,2px)~minmax(3px,4px)','grid-auto-ro"
    "ws:minmax(1px,2px)~minmax(3px,4px)','gap:calc(1px)~calc(2px)','quotes:\"a\"~\"b\"','list-style:url(a)~inside','cursor:"
    "url(a.png)~1 2,auto','translate:calc(1px)~calc(2px)','aspect-ratio:calc(1)/calc(2)','mask-image:linear-gradient(red,bl"
    "ue),url(a)','mask:linear-gradient(red,blue)~no-repeat','border-spacing:calc(1px)~calc(2px)','columns:calc(10px)~2','te"
    "xt-decoration:rgb(1,2,3)~underline','text-indent:calc(1px)~hanging','font-variation-settings:\"wght\"~400,\"wdth\"~75'"
    ",'font-feature-settings:\"liga\"~0','will-change:transform,opacity','stroke-dasharray:calc(1px)~calc(2px)','color:colo"
    "r-mix(in srgb,rgb(1,2,3)~50%,blue)','counter-reset:a calc(1)~b','inset:calc(1px)~calc(2px)','fill:url(#a)~rgb(1,2,3)',"
    "'animation-name:\"a\",b','grid-area:a/b','clip:rect(1px,2px,3px,4px)','font-family:\"A\",\"B\"'];var z=document.create"
    "Element('p');document.body.appendChild(z);z.style.cssText='position:absolute;';function V(d,t){var e=document.createEl"
    "ement('p');e.style.cssText='position:absolute;;'+d.replace(/~/g,t);document.body.appendChild(e);var k=getComputedStyle"
    "(e),s='';for(var i=0;i<e.style.length;i++)s+=e.style[i]+':'+k.getPropertyValue(e.style[i])+';';e.remove();return s}var"
    " n=V('','');T.forEach(function(d,i){var a=V(d,''),b=V(d,' ');fetch('/api/tgv/'+i+'?v='+encodeURIComponent(d.split(':')"
    "[0]+(a===b&&a!==n?' ok':' no')))});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
