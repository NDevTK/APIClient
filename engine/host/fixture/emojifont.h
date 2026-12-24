/* A colour font's pictures as text (host/images's glyph.rs, core/image/image_host.h). The font is made for it: two characters, each
   a picture of four colours at 10 and at 20 pixels, whose strikes state other advances than 'hmtx' does. Rows of it at a strike's size
   and at others, slanted and transparent; and U+2764, which DejaVu Sans before it in the list draws black, but not where a
   variation selector asks for the emoji nor in a sequence with a character DejaVu Sans has not. The widths are Chrome
   159.0.8154.112's, and the painted frame is sampled at the pictures' corners, a pixel beside them and inside, by its screenshot.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_EMOJIFONT_H
#define ENGINE_HOST_FIXTURE_EMOJIFONT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_EMOJIFONT[] =
    "<!doctype html><html><head><style>@font-face{font-family:Pics;src:url(data:font/ttf;base64,AAEAAAAKAIAAAwAgQ0JEV"
    "F2S27AAAACsAAABo0NCTENSH4CnAAACUAAAAKBPUy8yXkVa4wAAAvAAAABgY21hcAATRRwAAANQAAAAQGhlYWRi/0M9AAADkAAAADZoaGVhBwoDJ"
    "QAAA8gAAAAkaG10eArwAAAAAAPsAAAAEG1heHAABFAAAAAD/AAAAAZuYW1lBAAUXAAABAQAAABccG9zdP+4ADIAAARgAAAAIAADAAAKCgEIDAAAA"
    "FmJUE5HDQoaCgAAAA1JSERSAAAACgAAAAoIBgAAAI0yz70AAAAgSURBVHjaY/jPwPAfHTMswIKHgkIs6v7/v8OAgYeCQgBJR9NudPeKpwAAAABJR"
    "U5ErkJgggoKAQgMAAAAW4lQTkcNChoKAAAADUlIRFIAAAAKAAAACggGAAAAjTLPvQAAACJJREFUeNpjYDhx4j86PsGAiRmGgsL/dxj+Y2AGTDwUF"
    "AIA3lb5BxGoY7wAAAAASUVORK5CYIIUFAEQFgAAAGOJUE5HDQoaCgAAAA1JSERSAAAAFAAAABQIBgAAAI2JHQ0AAAAqSURBVHjaY/jPwPCfGMywg"
    "Eg8auCogcPSQCLN+///DgNReNTAUQOHpYEA5fpN4m6HplcAAAAASUVORK5CYIIUFAEQFgAAAGSJUE5HDQoaCgAAAA1JSERSAAAAFAAAABQIBgAAA"
    "I2JHQ0AAAArSURBVHja7cwxEQAADAKx968MEfVCLTBzDFkDkhMiw8KFlaEPR8gsXFgZPr0P5EbjWW+cAAAAAElFTkSuQmCCAAADAAAAAAACAAAAa"
    "AAAABwAAAABAAAAAAj+CgEAAAAAAAAAAAj+CgEAAAAAAAAAAAACAAMKCiABAAAAhAAAABwAAAABAAAAABD8FAEAAAAAAAAAABD8FAEAAAAAAAAAA"
    "AACAAMUFCABAAIAAwAAAAgAAQARAAAABAAAAAAAAABiAAAAxgACAAMAAAAIAAEAEQAAAMoAAAAAAAAAbAAAANkABAK8AZAABQAAAooCWAAAAEsCi"
    "gJYAAABXgAyASwAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAATk9ORQBAACD//wMg/zgAAAMgAMgAAAABAAAAAAH0ArwAAAAgAAIAAAABAAMAC"
    "gAAAAwADAAAAAAANAAAAAAAAAADAAAAIAAAACAAAAABAAAnZAAAJ2QAAAACAAH64AAB+uAAAAADAAEAAAABAAAAAAAAXw889QADA+gAAAAAAAAAA"
    "AAAAAAAAAAAAAD/OAPoAyAAAAAIAAIAAAAAAAAAAQAAAyD/OAAAA+gAAAAAA+gAAQAAAAAAAAAAAAAAAAAAAAQB9AAAASwAAAPoAAAD6AAAAABQA"
    "AAEAAAAAAAEADYAAwABBAkAAQAIAAAAAwABBAkAAgAOAAgAAwABBAkABAAIABYAAwABBAkABgAIAB4AUABpAGMAcwBSAGUAZwB1AGwAYQByAFAAa"
    "QBjAHMAUABpAGMAcwADAAAAAAAA/7UAMgAAAAAAAAAAAAAAAAAAAAAAAAAA) format('truetype')}body{margin:0;background:#00ff00"
    "}div{position:absolute;white-space:nowrap;line-height:1}</style></head><body><div id=a style=\"left:10px;top:10p"
    "x;font:20px Pics;line-height:50px\">&#x1FAE0;</div><div id=b style=\"left:80px;top:10px;font:10px Pics;line-heig"
    "ht:50px\">&#x1FAE0;</div><div id=c style=\"left:150px;top:10px;font:15px Pics;line-height:50px\">&#x1FAE0;</div>"
    "<div id=d style=\"left:220px;top:10px;font:40px Pics;line-height:50px\">&#x1FAE0;</div><div id=e style=\"left:29"
    "0px;top:10px;font:20px 'DejaVu Sans',Pics;line-height:50px\">&#x2764;</div><div id=f style=\"left:360px;top:10px"
    ";font:20px 'DejaVu Sans',Pics;line-height:50px\">&#x2764;&#xFE0F;</div><div id=g style=\"left:430px;top:10px;fon"
    "t:20px 'DejaVu Sans',Pics;line-height:50px\">&#x2764;&#x200D;&#x1FAE0;</div><div id=h style=\"left:500px;top:10p"
    "x;font:20px 'DejaVu Sans',Pics;line-height:50px\">&#x2764;&#x1FAE0;</div><div id=t style=\"left:10px;top:80px;fo"
    "nt:20px Pics;line-height:50px;color:rgba(0,0,0,0)\">&#x1FAE0;</div><div id=u style=\"left:80px;top:80px;font:ita"
    "lic 40px Pics;line-height:50px\">&#x1FAE0;</div><script>addEventListener('load',function(){requestAnimationFrame"
    "(function(){requestAnimationFrame(function(){setTimeout(function(){var w=[],b=[];document.querySelectorAll('div'"
    ").forEach(function(e){w.push(e.getBoundingClientRect().width)});fetch('/api/emoji?w='+w.join());'11,25,00c8c8 30"
    ",44,ff0000 11,44,ffdc00 30,25,c800c8 10,25,00ff00 31,44,00ff00 14,27,00c8c8 27,42,ff0000 14,42,ffdc00 27,27,c800"
    "c8 81,30,00c8c8 90,39,ff0000 81,39,ffdc00 90,30,c800c8 80,30,00ff00 91,39,00ff00 84,32,00c8c8 87,37,ff0000 84,37"
    ",ffdc00 87,32,c800c8 151,27,00c8c8 165,41,ff0000 151,41,ffdc00 165,27,c800c8 150,27,00ff00 166,41,00ff00 154,29,"
    "00c8c8 162,39,ff0000 154,39,ffdc00 162,29,c800c8 222,15,00c8c8 261,54,ff0000 222,54,ffdc00 261,15,c800c8 221,15,"
    "00ff00 262,54,00ff00 225,17,00c8c8 258,52,ff0000 225,52,ffdc00 258,17,c800c8 361,26,ff0000 380,45,ffdc00 361,45,"
    "0000ff 380,26,00a000 360,26,00ff00 381,45,00ff00 364,28,ff0000 377,43,ffdc00 364,43,0000ff 377,28,00a000 431,26,"
    "ff0000 472,45,ff0000 431,45,0000ff 472,26,c800c8 430,26,00ff00 473,45,00ff00 434,28,ff0000 469,43,ff0000 434,43,"
    "0000ff 469,28,c800c8 20,105,00ff00 80,85,00ff00 129,124,00ff00 80,124,ffdc00 129,85,c800c8 79,85,00ff00 130,124,"
    "00ff00 83,87,00ff00 126,122,00ff00 83,122,ffdc00 126,87,c800c8'.split(' ').forEach(function(t){var v=t.split(','"
    "),c=paintedFramePixel(+v[0],+v[1]);if(c!==v[2])b.push(t+'=>'+c)});fetch('/api/emojipx?v='+(b.length?'BAD'+b.leng"
    "th+':'+b.slice(0,20).join(';'):'OK'))},0)})})})</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
