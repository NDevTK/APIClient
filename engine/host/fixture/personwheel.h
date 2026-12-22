/* The person-wheel document: a scrolling box, a box whose wheel listener cancels, and a tall page. The exploring session
   is told it re-executes the person's presented world (solver/act_replay.h), and the person's wheels and arrow key are
   relayed to it as that world stated them. The questions are whether each wheel dispatches its trusted event and then
   scrolls the box, nothing where a listener canceled, or the page; whether a key scrolls after its keydown; and whether
   a world forked at the scroll event keeps its own scroll position. Values as Chrome 159.0.8154.112 gives them: a
   passive wheel's event is not cancelable, `wheelDelta` has the sign opposite to `deltaY`, `mousewheel` fires where no
   `wheel` listener stands, and an arrow scrolls 40 pixels.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERSONWHEEL_H
#define ENGINE_HOST_FIXTURE_PERSONWHEEL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* In the parse's order after html, head and body: #pwBox is `parse#4`, #pwIn `parse#5`, #pwNo `parse#6`, #pwTall
   `parse#7`. */
static const char HTML_PERSONWHEEL[] =
    "<!doctype html><html><body style='margin:0'>"
    "<div id=pwBox style='width:100px;height:100px;overflow:auto'><div id=pwIn style='height:400px'></div></div>"
    "<div id=pwNo style='width:100px;height:50px'></div>"
    "<div id=pwTall style='height:9000px'></div>"
    "<script>"
    "var pwB=document.getElementById('pwBox'),pwN=document.getElementById('pwNo');"
    "pwN.addEventListener('wheel',function pwOnNo(e){"
    "  e.preventDefault();"
    "  fetch('/api/pw-no?c='+e.cancelable+'&d='+e.deltaY+'&y='+scrollY);"
    "},{passive:false});"
    "addEventListener('mousewheel',function pwOnOld(e){"
    "  if(e.target===pwB.firstChild)fetch('/api/pw-old?c='+e.cancelable+'&d='+e.wheelDelta+'&t='+pwB.scrollTop);"
    "});"
    "addEventListener('keydown',function pwOnKey(e){fetch('/api/pw-key?y='+scrollY+'&b='+pwB.scrollTop);});"
    "addEventListener('keyup',function pwOnUp(e){fetch('/api/pw-up?y='+scrollY);});"
    "document.addEventListener('scroll',function pwOnScroll(e){"
    "  if(e.target!==pwB)return;"
    "  if(location.hash.length>2)pwB.scrollTop=5;"
    "  fetch('/api/pw-fork?b='+pwB.scrollTop);"
    "},true);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's acts as the person's world states them (`person.act`'s fields), after the document completed, due on no
   reply: a wheel down over #pwIn, over #pwNo and over #pwTall, and the down arrow pressed and released. */
#define TF_PERSONWHEEL_AT(target, delta) \
    "wheel\t\t" target "\t{\"clientX\":7,\"clientY\":9,\"screenX\":7,\"screenY\":9,\"deltaX\":0,\"deltaY\":" delta \
    ",\"modifiers\":0}\tnone\tcomplete"
#define TF_PERSONWHEEL_KEY(pressed) \
    "key\t\tdocument\t{\"pressed\":" pressed ",\"repeat\":false,\"key\":\"ArrowDown\",\"code\":\"ArrowDown\",\"text\":" \
    "\"\",\"location\":0,\"keyCode\":40,\"modifiers\":0}\tnone\tcomplete"
static const char *const TF_PERSONWHEEL_ACTS[] = {
    TF_PERSONWHEEL_AT("parse#5", "37"), TF_PERSONWHEEL_AT("parse#6", "41"), TF_PERSONWHEEL_AT("parse#7", "53"),
    TF_PERSONWHEEL_KEY("true"), TF_PERSONWHEEL_KEY("false"),
};

#endif
