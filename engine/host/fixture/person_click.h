/* The person's click as the person's world states it (`person.act`'s fields, solver/act_replay.h): the primary button's
   press and its release at one point of the element `target`, after the document completed and due on no reply. The
   arguments are string literals: the client point, the screen point, and the numbers the zone gives the two acts. */
#ifndef ENGINE_HOST_FIXTURE_PERSON_CLICK_H
#define ENGINE_HOST_FIXTURE_PERSON_CLICK_H

#define TF_PERSON_POINTER_DETAIL(cx, cy, sx, sy, buttons, act)                                             \
    "{\"clientX\":" cx ",\"clientY\":" cy ",\"screenX\":" sx ",\"screenY\":" sy                          \
    ",\"movementX\":0,\"movementY\":0,\"button\":0,\"buttons\":" buttons                                \
    ",\"modifiers\":0,\"clicks\":1,\"act\":" act "}"
#define TF_PERSON_CLICK(target, cx, cy, sx, sy, press, release)                                            \
    "press\t\t" target "\t" TF_PERSON_POINTER_DETAIL(cx, cy, sx, sy, "1", press) "\tnone\tcomplete",       \
    "release\t\t" target "\t" TF_PERSON_POINTER_DETAIL(cx, cy, sx, sy, "0", release) "\tnone\tcomplete"

#endif
