/* The font-variant document: css-fonts-4 §6.4 to §6.11 and §9.3's `font-variant` and its seven longhands as Chrome for
   Testing 159.0.8154.112 parses, serializes and computes them, each group comparing the specified value, the computed
   value and the declaration count of its values against Chrome's (the shorthand's group its longhands and the `font`
   the block composes as well), then a fork on the fragment that declares the shorthand under each arm.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FONTVARIANT_H
#define ENGINE_HOST_FIXTURE_FONTVARIANT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FONTVARIANT[] =
    "<!doctype html><html><body><script>"
    "var L=['ligatures','caps','alternates','numeric','east-asian','position','emoji'];function fv(p,v){var e"
    "=document.createElement('div'),s=e.style,o;document.body.appendChild(e);s.cssText=p+':'+v;o=[s.getProper"
    "tyValue(p),getComputedStyle(e).getPropertyValue(p),s.length];if(p=='font-variant')o.push(L.map(function("
    "x){return s.getPropertyValue(p+'-'+x)}).join(),s.font);e.remove();return o.join('|')}"
    "function ck(k,p,t){var b=[],i;for(i=0;i<t.length;i+=2){var g=fv(p,t[i]);if(g!==t[i+1])b.push(t[i]+'=>'+g"
    ")}fetch('/api/fv/'+k+'?v='+(b.length?'BAD:'+b.join(';'):'OK'+t.length/2))}"
    "ck('ligatures','font-variant-ligatures',['normal','normal|normal|1','NONE','none|none|1','historical-lig"
    "atures discretionary-ligatures','historical-ligatures discretionary-ligatures|discretionary-ligatures hi"
    "storical-ligatures|1','contextual no-common-ligatures','contextual no-common-ligatures|no-common-ligatur"
    "es contextual|1','no-contextual no-historical-ligatures no-discretionary-ligatures no-common-ligatures',"
    "'no-contextual no-historical-ligatures no-discretionary-ligatures no-common-ligatures|none|1','common-li"
    "gatures no-common-ligatures','|normal|0','none contextual','|normal|0']);"
    "ck('caps','font-variant-caps',['normal','normal|normal|1','Small-Caps','small-caps|small-caps|1','all-sm"
    "all-caps','all-small-caps|all-small-caps|1','petite-caps','petite-caps|petite-caps|1','all-petite-caps',"
    "'all-petite-caps|all-petite-caps|1','unicase','unicase|unicase|1','titling-caps','titling-caps|titling-c"
    "aps|1','small-caps unicase','|normal|0','none','|normal|0']);"
    "ck('numeric','font-variant-numeric',['normal','normal|normal|1','oldstyle-nums tabular-nums','oldstyle-n"
    "ums tabular-nums|oldstyle-nums tabular-nums|1','ordinal slashed-zero diagonal-fractions proportional-num"
    "s lining-nums','ordinal slashed-zero diagonal-fractions proportional-nums lining-nums|lining-nums propor"
    "tional-nums diagonal-fractions ordinal slashed-zero|1','stacked-fractions','stacked-fractions|stacked-fr"
    "actions|1','lining-nums oldstyle-nums','|normal|0','ordinal ordinal','|normal|0','none','|normal|0']);"
    "ck('eastasian','font-variant-east-asian',['normal','normal|normal|1','ruby jis78','jis78 ruby|jis78 ruby"
    "|1','full-width traditional ruby','traditional full-width ruby|traditional full-width ruby|1','proportio"
    "nal-width jis04','jis04 proportional-width|jis04 proportional-width|1','jis78 jis83','|normal|0','ruby r"
    "uby','|normal|0']);"
    "ck('alternates','font-variant-alternates',['normal','normal|normal|1','historical-forms','historical-for"
    "ms|historical-forms|1','styleset(a,b) historical-forms','historical-forms styleset(a, b)|historical-form"
    "s styleset(a, b)|1','annotation(z) swash(q) stylistic(foo) character-variant(x,y) ornaments(w) styleset("
    "c) historical-forms','stylistic(foo) historical-forms styleset(c) character-variant(x, y) swash(q) ornam"
    "ents(w) annotation(z)|stylistic(foo) historical-forms swash(q) ornaments(w) annotation(z) styleset(c) ch"
    "aracter-variant(x, y)|1','stylistic(foo) stylistic(bar)','|normal|0','historical-forms historical-forms'"
    ",'historical-forms|historical-forms|1','stylistic()','|normal|0','stylistic(foo,bar)','|normal|0','styli"
    "stic(1)','|normal|0','STYLISTIC( Foo )','stylistic(Foo)|stylistic(Foo)|1','stylistic(inherit)','|normal|"
    "0']);"
    "ck('position','font-variant-position',['normal','normal|normal|1','sub','sub|sub|1','super','super|super"
    "|1','sub super','|normal|0']);"
    "ck('emoji','font-variant-emoji',['normal','normal|normal|1','text','text|text|1','emoji','emoji|emoji|1'"
    ",'unicode','unicode|unicode|1','text emoji','|normal|0']);"
    "ck('shorthand','font-variant',['normal','normal|normal|7|normal,normal,normal,normal,normal,normal,norma"
    "l|','none','none|none|7|none,normal,normal,normal,normal,normal,normal|','small-caps','small-caps|small-"
    "caps|7|normal,small-caps,normal,normal,normal,normal,normal|','inherit','inherit|normal|7|inherit,inheri"
    "t,inherit,inherit,inherit,inherit,inherit|','sub ruby lining-nums small-caps common-ligatures','common-l"
    "igatures small-caps lining-nums ruby sub|common-ligatures small-caps lining-nums ruby sub|7|common-ligat"
    "ures,small-caps,normal,lining-nums,ruby,sub,normal|','text stylistic(foo) jis78','stylistic(foo) jis78 t"
    "ext|stylistic(foo) jis78 text|7|normal,normal,stylistic(foo),normal,jis78,normal,text|','oldstyle-nums n"
    "ormal','|normal|0|,,,,,,|','none small-caps','|normal|0|,,,,,,|','normal normal','|normal|0|,,,,,,|','hi"
    "storical-forms small-caps no-common-ligatures','no-common-ligatures small-caps historical-forms|no-commo"
    "n-ligatures small-caps historical-forms|7|no-common-ligatures,small-caps,historical-forms,normal,normal,"
    "normal,normal|','petite-caps contextual ordinal full-width super text swash(x)','contextual petite-caps "
    "swash(x) ordinal full-width super text|contextual petite-caps swash(x) ordinal full-width super text|7|c"
    "ontextual,petite-caps,swash(x),ordinal,full-width,super,text|','small-caps, sub','|normal|0|,,,,,,|','',"
    "'|normal|0|,,,,,,|','small-caps;font-variant-ligatures:none','||7|none,small-caps,normal,normal,normal,n"
    "ormal,normal|','normal;font:small-caps 12px x','small-caps|small-caps|19|normal,small-caps,normal,normal"
    ",normal,normal,normal|small-caps 12px x','small-caps lining-nums;font:12px x','normal|normal|19|normal,n"
    "ormal,normal,normal,normal,normal,normal|12px x','super !important','super|super|7|normal,normal,normal,"
    "normal,normal,super,normal|','var(--x)','var(--x)|normal|7|,,,,,,|']);"
    "var d=document.body;d.style.fontVariant=location.hash.length>4?'none':'sub';"
    "fetch('/api/fvFork/'+getComputedStyle(d).fontVariantLigatures+'?v='+getComputedStyle(d).fontVariant);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
