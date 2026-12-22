/* The web font document (core/css/css_font_selector.h, core/fonts/font_container.h): text in faces its `@font-face` rules load
   from `data:` URLs, as WOFF2, WOFF and a bare OpenType file, a file that is no font before one that is, a local face, a
   unicode-range, a pair told apart by weight, the metrics lines and `ch` take from a face, and a canvas's text. Each is
   measured before the load, so a layout that keeps the fallback's answer fails. The two fonts are made for it (five
   rectangles each, whose advances differ), and a world the address forks loads the other one. Values as Chrome
   159.0.8154.112 answers them.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_WEBFONT_H
#define ENGINE_HOST_FIXTURE_WEBFONT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_WEBFONT[] =
    "<!doctype html><html><body><style>@font-face{font-family:One;src:url(data:font/woff2;base64,d09GMgABAAAAAAFgAA"
    "oAAAAAAuQAAAEXAAEAAAAAAAAAAAAAAAAAAAAAAAAAAAAABmAARAp4ZAE2AiQDFAsMAAQgBVQHLBsVAmCuCsyzeUdkpek6HMb9sYgRfK199pvZ"
    "PUDwpwiFIVDIIaNibIz8zkQl5YmaBZJXWA/wYBFKLVzn5jDE9VXB1LY8/SIJDKIwsC5rPhCbDebzAAc4OxntphiB8pYLxYtyfAiVCioBWmmFEe"
    "v5f13kA4D4kioYAQkZHbJAh8IUatRIGDFl/f//Emu3/3/8/z8BAEpQhxId6AUUIBCSKOD1ZaNQ81Bf7NdTN4ihShXO1Cvvz31h8BgEgjd/Pzpu"
    "9mtNzp/h08bvYm2INJ9ClkBA31JrDG0IAEAZXwwFnPT7ZSg2JFCqkUACAEBhWoCQESCplmVR1ApV6popadKy8XT5d+oXNjy5tO3StXcenHotSS"
    "2J5YRJ7QAAAA==) format('woff2')}@font-face{font-family:Zlib;src:url(data:font/woff;base64,d09GRgABAAAAAAKkAAoA"
    "AAAAAuAAAQAAAAAAAAAAAAAAAAAAAAAAAAAAAABPUy8yAAABZAAAADEAAABgSOhFdmNtYXAAAAGsAAAANQAAAEQAQwDOZ2x5ZgAAAfAAAABQAA"
    "AAcjg8NCZoZWFkAAAA9AAAADYAAAA2MA47DGhoZWEAAAEsAAAAHwAAACQGQgFQaG10eAAAAZgAAAAUAAAAFAg0AHhsb2NhAAAB5AAAAAwAAAAM"
    "ADkAYG1heHAAAAFMAAAAFwAAACAACAAKbmFtZQAAAkAAAABJAAAAVN0JIIhwb3N0AAACjAAAABYAAAAsAC8ANwABAAAAAQAAas7qaV8PPPUAAw"
    "PoAAAAAOdP+7gAAAAA50/7uAAeAAACOgK8AAAAAwACAAAAAAAAeJxjYGRgYG75d4UhhSmCQY5BjsmKASiCAlgBY3cDlwB4nGNgZGBgYGXgYGBi"
    "AAEIiQQAAd4AEwB4nGNgZlzCOIGBlYGFgTBgRObYAwGQUmBwYm75d4UhhbmFUQeu8AvTHrAcAwAF+gfmAAAAAfQAHgEsAAACWAAeAPoAHgHCAB"
    "54nGNgYGBiYGBgBmIRIMkIplkYDIA0BxCC5BSAPKf//6Esx////z/8f+X/QbBaMAAA12ULCwAAAAAAAA0ADQAaACwAOXicY2BkkGNgYLzGtIeB"
    "mYHBWFBRUI5xB9Oevy5AQZAMkxWSDJMMRIYJJMNwByzDDpIzFlQ3FlSW29cTFQVSkcL4BaKbcQmyuW1g3QBf8hW+eJwtiMEJwCAQBOdUEpKHpJ"
    "q0IdiBj8OP+BDs3zNkYJfZBQIvwkbwX28cpy2PhMueg/t3R+RJXbPW2cog0VGypTJpFMYCrYoIiAAAAHicY2BiwA9YgZiZQYVBlUEYAAIEAGcA"
    "AA==)}@font-face{font-family:Bare;src:url(data:font/ttf;base64,AAEAAAAKAIAAAwAgT1MvMkjoRXYAAAEoAAAAYGNtYXAAQwD"
    "OAAABnAAAAERnbHlmODw0JgAAAewAAAByaGVhZDAOOwwAAACsAAAANmhoZWEGQgFQAAAA5AAAACRobXR4CDQAeAAAAYgAAAAUbG9jYQA5AGAAA"
    "AHgAAAADG1heHAACAAKAAABCAAAACBuYW1l3QkgiAAAAmAAAABUcG9zdAAvADcAAAK0AAAALAABAAAAAQAAas7qaV8PPPUAAwPoAAAAAOdP+7g"
    "AAAAA50/7uAAeAAACOgK8AAAAAwACAAAAAAAAAAEAAAOE/tQAZAJYAB4AHgI6AAEAAAAAAAAAAAAAAAAAAAAFAAEAAAAFAAgAAgAAAAAAAgAAA"
    "AAAAAAAAAAAAAAAAAAAAwGkAZAABQAEAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAPz8/PwAAACAAQgO"
    "E/tQAZAOEASwAAAAAAAAAAAH0ArwAAAAgAAAB9AAeASwAAAJYAB4A+gAeAcIAHgAAAAIAAAADAAAAFAADAAEAAAAUAAQAMAAAAAgACAACAAAAI"
    "AAwAEL//wAAACAAMABB////4f/U/8EAAQAAAAAAAAAAAAAADQANABoALAA5AAEAHgAAAdYCvAADAAAzESERHgG4Arz9RAAAAQAeAAACOgK8AAM"
    "AADMRIREeAhwCvP1EAAACAB4AAADcArwAAwAHAAAzETMRJzMRIx6+jFpaArz9RGQB9AABAB4AAAGkArwAAwAAMxEhER4BhgK8/UQAAAAAAAAEA"
    "DYAAQAAAAAAAQADAAAAAQAAAAAAAgAHAAMAAwABBAkAAQAGAAoAAwABBAkAAgAOABBPbmVSZWd1bGFyAE8AbgBlAFIAZQBnAHUAbABhAHIAAgA"
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAFAAAAAwAkACUAEw==)}@font-face{font-family:Bad;src:url(data:font/woff2;"
    "base64,d09GMgABAAAAAA==),url(data:font/woff2;base64,d09GMgABAAAAAAFYAAoAAAAAAugAAAESAAEAAAAAAAAAAAAAAAAAAAAAAA"
    "AAAAAABmAARAp8ZAE2AiQDFAsMAAQgBVQHLBsVAgieB7atJn1Ns9BL8yEe/pv7vG8mWQDIskcoqDogCcAWHUuR41e51gG7X777+R+OW8HU607/"
    "n+DABzzz1zywlpUHgOGtLc8DDDC9YcsjEqUdbnk+L8rpVHxWKqgE8NBVmHY0Tzc2ydMOAOJ3qjENEjIGZIEBhUW0aJEwbdHRBgJHTruxQQCAEr"
    "ShxABGAQUIhCQK5PayW7C36yzOtec2Xqr6Zc3pWDtbf7viN4P/2yAQ3H53YeNC9+6flpy/wpfjy1hFvp5qZAkEJ6y+VanydQEAKFOtcjCcxHlV"
    "XlUJlJE0SxfWBXCOQdIsy6JoFZq0sSHp0nPmxYP/qV8444UHTrnmhmfuuuSxpHi5r85b0A8=)}@font-face{font-family:Part;src:url("
    "data:font/woff2;base64,d09GMgABAAAAAAFYAAoAAAAAAugAAAESAAEAAAAAAAAAAAAAAAAAAAAAAAAAAAAABmAARAp8ZAE2AiQDFAsMAAQ"
    "gBVQHLBsVAgieB7atJn1Ns9BL8yEe/pv7vG8mWQDIskcoqDogCcAWHUuR41e51gG7X777+R+OW8HU607/n+DABzzz1zywlpUHgOGtLc8DDDC9Y"
    "csjEqUdbnk+L8rpVHxWKqgE8NBVmHY0Tzc2ydMOAOJ3qjENEjIGZIEBhUW0aJEwbdHRBgJHTruxQQCAErShxABGAQUIhCQK5PayW7C36yzOtec"
    "2Xqr6Zc3pWDtbf7viN4P/2yAQ3H53YeNC9+6flpy/wpfjy1hFvp5qZAkEJ6y+VanydQEAKFOtcjCcxHlVXlUJlJE0SxfWBXCOQdIsy6JoFZq0s"
    "SHp0nPmxYP/qV8444UHTrnmhmfuuuSxpHi5r85b0A8=);unicode-range:U+41}@font-face{font-family:Pair;src:url(data:font/"
    "woff2;base64,d09GMgABAAAAAAFgAAoAAAAAAuQAAAEXAAEAAAAAAAAAAAAAAAAAAAAAAAAAAAAABmAARAp4ZAE2AiQDFAsMAAQgBVQHLBsVA"
    "mCuCsyzeUdkpek6HMb9sYgRfK199pvZPUDwpwiFIVDIIaNibIz8zkQl5YmaBZJXWA/wYBFKLVzn5jDE9VXB1LY8/SIJDKIwsC5rPhCbDebzAAc"
    "4OxntphiB8pYLxYtyfAiVCioBWmmFEev5f13kA4D4kioYAQkZHbJAh8IUatRIGDFl/f//Emu3/3/8/z8BAEpQhxId6AUUIBCSKOD1ZaNQ81Bf7"
    "NdTN4ihShXO1Cvvz31h8BgEgjd/Pzpu9mtNzp/h08bvYm2INJ9ClkBA31JrDG0IAEAZXwwFnPT7ZSg2JFCqkUACAEBhWoCQESCplmVR1ApV6po"
    "padKy8XT5d+oXNjy5tO3StXcenHotSS2J5YRJ7QAAAA==)}@font-face{font-family:Pair;font-weight:700;src:url(data:font/w"
    "off2;base64,d09GMgABAAAAAAFYAAoAAAAAAugAAAESAAEAAAAAAAAAAAAAAAAAAAAAAAAAAAAABmAARAp8ZAE2AiQDFAsMAAQgBVQHLBsVAg"
    "ieB7atJn1Ns9BL8yEe/pv7vG8mWQDIskcoqDogCcAWHUuR41e51gG7X777+R+OW8HU607/n+DABzzz1zywlpUHgOGtLc8DDDC9YcsjEqUdbnk+"
    "L8rpVHxWKqgE8NBVmHY0Tzc2ydMOAOJ3qjENEjIGZIEBhUW0aJEwbdHRBgJHTruxQQCAErShxABGAQUIhCQK5PayW7C36yzOtec2Xqr6Zc3pWD"
    "tbf7viN4P/2yAQ3H53YeNC9+6flpy/wpfjy1hFvp5qZAkEJ6y+VanydQEAKFOtcjCcxHlVXlUJlJE0SxfWBXCOQdIsy6JoFZq0sSHp0nPmxYP/"
    "qV8444UHTrnmhmfuuuSxpHi5r85b0A8=)}@font-face{font-family:Loc;src:local('Liberation Sans Bold')}body{margin:0;f"
    "ont:40px Liberation Sans}#d span{white-space:pre}</style><div id=d><section id=format><div><span style=\"font-"
    "family:One;\">AABA0 A</span></div><div><span style=\"font-family:Zlib;\">AABA0 A</span></div><div><span style="
    "\"font-family:Bare;\">AABA0 A</span></div></section><section id=source><div><span style=\"font-family:Bad;\">A"
    "ABA0 A</span></div><div><span style=\"font-family:Loc;\">Hamburg</span></div></section><section id=range><div>"
    "<span style=\"font-family:Part,One;\">AB0</span></div><div><span style=\"font-family:One,Part;\">AB0</span></d"
    "iv><div><span style=\"font-family:One,Liberation Sans;\">AxB</span></div></section><section id=weight><div><sp"
    "an style=\"font-family:One;font-weight:700\">AB0</span></div><div><span style=\"font-family:Pair;\">AB0</span>"
    "</div><div><span style=\"font-family:Pair;font-weight:700\">AB0</span></div><div><span style=\"font-family:Pai"
    "r;font-weight:600\">AB0</span></div></section><section id=metrics><div><div style=\"font-family:One\">A</div><"
    "/div><div><div style=\"font-family:Bad\">A</div></div><div><div style=\"font-family:Liberation Sans,One\">A</d"
    "iv></div><div><div style=\"font-family:One;font-size:62.5px;width:10ch;height:1em\">A</div></div><div><p style"
    "=\"font-family:Part;margin:0\">B</p></div></section></div><div><span id=fork>AAB</span></div><script>var wfD=d"
    "ocument,wfS=wfD.getElementById('fork');wfS.style.fontFamily=location.hash.length>2?'Bad':'One';function wfM(k)"
    "{return[].map.call(wfD.querySelectorAll('#'+k+'>div>*'),function(e){var r=e.getBoundingClientRect();return r.w"
    "idth+','+r.height}).join('_')}var wfK=['format','source','range','weight','metrics'];wfK.forEach(wfM);function"
    " wfC(f){var c=wfD.createElement('canvas').getContext('2d');c.font=f;var m=c.measureText('AABA0');return m.widt"
    "h+','+m.fontBoundingBoxAscent+','+m.fontBoundingBoxDescent}wfC('20px One');addEventListener('load',function wf"
    "OnLoad(){wfK.forEach(function(k){fetch('/api/wf/'+k+'?v='+wfM(k))});fetch('/api/wf/canvas?v='+wfC('20px One')+"
    "'_'+wfC('bold 20px Pair'));fetch('/api/wf-fork?w='+wfS.getBoundingClientRect().width)});</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
