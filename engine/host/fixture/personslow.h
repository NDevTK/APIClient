/* The slow-answer documents: one page, whose load asks for three things, read by the person while two of them are out.
   `personslow` is the person's own world, paced to real time: past those answers' due point the page still takes a click, a
   key and the Stop button, and an answer the host gives in between arrives where it is given. `personslowrelay` re-executes
   that world from the acts it states: each answer due at once, it takes them where the recorded acts stood among them.
   Two of test_forced.c's exploring documents (its TF_DOCS table). They end with TF_CANVAS_INK, which test_forced.c
   defines before including this file. */
#ifndef ENGINE_HOST_FIXTURE_PERSONSLOW_H
#define ENGINE_HOST_FIXTURE_PERSONSLOW_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif
#include "fixture/person_click.h"

/* The page of the document whose names begin with `name`. The field is the parse's fourth element. Its `ticks` timers carry
   a paced page's clock past the due point of the three answers; an unpaced one's moves there by itself. Every function has
   run once before a task of the page's ends, so the exploring session finds none left to call. */
#define TF_PERSONSLOW_PAGE(name, ticks)                                                                    \
    "<!doctype html><html><body style='margin:0'>"                                                         \
    "<input id=" name "I style='position:absolute;left:20px;top:20px;width:100px;height:40px'>"            \
    "<script>var L=[],N=0,I=document.querySelector('input');"                                              \
    "function say(w,e){if(!w)return;L.push(e&&e.data?w+'_'+e.data:w);"                                     \
    "if(w=='slow'||w=='last')fetch('/api/" name "-'+w+'-log?v='+L.join('~'))}say();"                       \
    "function tick(){if(N++<" ticks ")setTimeout(tick,20)}tick();"                                         \
    "I.addEventListener('click',say.bind(null,'click'),{once:true});"                                      \
    "I.addEventListener('input',say.bind(null,'input'),{once:true});"                                      \
    "fetch('/api/" name "-fast').then(say.bind(null,'fast'));"                                             \
    "fetch('/api/" name "-slow').then(say.bind(null,'slow'));"                                             \
    "fetch('/api/" name "-last').then(say.bind(null,'last'))</script>"                                     \
    TF_CANVAS_INK                                                                                          \
    "</body></html>"
static const char HTML_PERSONSLOW[] = TF_PERSONSLOW_PAGE("psw", "30");
static const char HTML_PERSONSLOWRELAY[] = TF_PERSONSLOW_PAGE("psr", "0");

/* What the page tells in both worlds once it read the second answer. It reads no third: Stop ended that request. */
#define TF_PERSONSLOW_LOG "fast~click~input_h~slow"

/* The acts as the person's world states them (`person.act`'s fields): the click and the key after the first answer, the
   Stop button after the second. */
#define TF_PERSONSLOW_KEY(pressed, text)                                                                   \
    "key\t\tdocument\t{\"pressed\":" pressed ",\"repeat\":false,\"key\":\"h\",\"code\":\"\",\"text\":\"" text \
    "\",\"location\":0,\"keyCode\":72,\"modifiers\":0}\t"
#define TF_PERSONSLOW_ACTS(name)                                                                           \
    "press\t\tparse#4\t" TF_PERSON_POINTER_DETAIL("50", "40", "50", "40", "1", "1")                       \
    "\tR 0 GET https://x.test/api/" name "-fast\tcomplete",                                               \
    "release\t\tparse#4\t" TF_PERSON_POINTER_DETAIL("50", "40", "50", "40", "0", "2") "\tA 0\tcomplete",  \
    TF_PERSONSLOW_KEY("true", "h") "A 1\tcomplete",                                                        \
    TF_PERSONSLOW_KEY("false", "") "A 2\tcomplete",                                                        \
    "command\t\tdocument\t{\"command\":\"Stop\"}\tR 0 GET https://x.test/api/" name "-slow\tcomplete"

#endif
