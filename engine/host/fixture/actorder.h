/* The acts beside a starved frame and ready tasks (solver/engine.c's engine_act_turn). A reply's reaction is busy for 110 ms
   and posts messages of 60 ms each, so at the boundary after it a press, a release and a move over the button, a starved
   frame and the messages are all due. The page notes each: `d`, `u`, `m`, `f` for a frame, `t` for a message. The press and
   the release go first, then the frame, and each move goes just before the frame the messages starve next, after the second
   of them past 100 ms. `actorder` is the person's own world, whose acts, two moves among them, are handed while the reaction
   is busy. `actorderrelay` re-executes that world from the acts it states, with one move, due on that reply. What had come
   when the press ended is none of that record, so there the release comes after the press's frame and has its own. Two of
   test_forced.c's exploring documents (its TF_DOCS table). They end with TF_CANVAS_INK, which test_forced.c defines before
   including this file. */
#ifndef ENGINE_HOST_FIXTURE_ACTORDER_H
#define ENGINE_HOST_FIXTURE_ACTORDER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif
#include "fixture/person_click.h"

/* The page of the document whose requests begin with `name`, `held` what its reaction does before it is busy, `count` its messages.
   The button is the parse's fourth element. No frame is due before the reply, so none races it. */
#define TF_ACTORDER_PAGE(name, held, count)                                                                \
    "<!doctype html><html><body style='margin:0'>"                                                         \
    "<button style='position:absolute;left:20px;top:20px;width:100px;height:40px'>b</button>"              \
    "<script>var L=[],N=0,B=document.querySelector('button');"                                             \
    "function say(w){if(L.length)L.push(w)}"                                                               \
    "function busy(ms){for(var t=performance.now();performance.now()-t<ms;);}"                             \
    "function tick(){say('f');if(N<" count ")requestAnimationFrame(tick)}"                               \
    "B.addEventListener('mousedown',say.bind(null,'d'));B.addEventListener('mouseup',say.bind(null,'u'));" \
    "B.addEventListener('mousemove',say.bind(null,'m'));"                                                  \
    "onmessage=function(){say('t');busy(60);if(++N==" count ")fetch('/api/" name "?v='+L.join(''))};"    \
    "onload=function(){fetch('/api/" name "-in').then(function(){L.push('r');" held                        \
    "requestAnimationFrame(tick);busy(110);for(var i=0;i<" count ";i++)postMessage(i,'*')})};"           \
    "</script>" TF_CANVAS_INK "</body></html>"
static const char HTML_ACTORDER[] = TF_ACTORDER_PAGE("aow", "fetch('/api/aow-held');", "5");
static const char HTML_ACTORDERRELAY[] = TF_ACTORDER_PAGE("aor", "", "3");

#define TF_ACTORDER_LOG "rdufttmfttmft"
#define TF_ACTORDERRELAY_LOG "rdfufttmft"

/* The acts as the person's world states them (`person.act`'s fields). */
#define TF_ACTORDER_MOVE(y, act, after)                                                                    \
    "move\t\tparse#4\t{\"clientX\":50,\"clientY\":" y ",\"screenX\":50,\"screenY\":" y                     \
    ",\"movementX\":0,\"movementY\":1,\"button\":0,\"buttons\":0,\"modifiers\":0,\"clicks\":0,\"act\":" act \
    "}\t" after "\tcomplete"
#define TF_ACTORDER_ACTS                                                                                   \
    "press\t\tparse#4\t" TF_PERSON_POINTER_DETAIL("50", "40", "50", "40", "1", "1")                       \
    "\tR 0 GET https://x.test/api/aor-in\tcomplete",                                                      \
    "release\t\tparse#4\t" TF_PERSON_POINTER_DETAIL("50", "40", "50", "40", "0", "2") "\tA 0\tcomplete",  \
    TF_ACTORDER_MOVE("41", "3", "A 1")

#endif
