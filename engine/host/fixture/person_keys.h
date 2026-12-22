/* A person's key presses in a document whose exploring run is the person's world (TfHost.person_world), and the page's half
   of it. A fixture file's own, not a document. */
#ifndef ENGINE_HOST_FIXTURE_PERSON_KEYS_H
#define ENGINE_HOST_FIXTURE_PERSON_KEYS_H

#include <ctype.h>
#include <stdio.h>
#include <string.h>

#include "check.h"
#include "test_forced_rows.h"
#include "core/dom/document.h"
#include "solver/engine.h"

/* The page's half: `tfNext()` asks for the next key of the document's list, which the host presses at the payment after the
   one that showed it the ask. The page calls it once it stands ready for the first key and after each keyup it has read. */
#define TF_PERSON_KEYS_JS(name) \
    "var tfK=0;function tfNext(){var k=tfK++;fetch('/api/" name "-next/'+k).then(function(){fetch('/api/" name "-held/'+k)})}"

static inline void person_keys_event(bool pressed, const char *key, const char *text, uint32_t key_code, uint32_t modifiers)
{
    const EngineKey k = { .pressed = pressed, .key = key, .code = "", .text = pressed ? text : "", .key_code = key_code,
                          .modifiers = modifiers };

    engine_person_key(&k);
}

/* The mouse's act `name`, "MouseDown 30,12,2" (its click count, 1 where left out), "MouseMove 40,20" or "MouseUp 40,20", of
   the first button with `modifiers` held, and "MiddleDown 30,12" or "RightDown 30,12" of the others. False for another name. */
static inline bool person_keys_mouse(uint32_t doc, const char *name, uint32_t modifiers)
{
    static const char *const BUTTONS[] = { "Mouse", "Middle", "Right" };
    static int clicks, button;
    static uint32_t act;
    static double was_x, was_y;
    EnginePointer p = { .modifiers = modifiers };
    const char *what;
    int x, y, b;

    for (b = 0; b < 3 && strncmp(name, BUTTONS[b], strlen(BUTTONS[b])) != 0; b++) {}
    if (b == 3) return false;
    what = name + strlen(BUTTONS[b]);
    p.kind = *what == 'D' ? ENGINE_POINTER_PRESS : *what == 'U' ? ENGINE_POINTER_RELEASE : ENGINE_POINTER_MOVE;
    if (p.kind == ENGINE_POINTER_PRESS) clicks = 1, button = b;
    CHECK(sscanf(strchr(name, ' '), " %d,%d,%d", &x, &y, &clicks) >= 2, "a fixture's mouse act names no point");
    p.client_x = p.screen_x = x;
    p.client_y = p.screen_y = y;
    if (p.kind == ENGINE_POINTER_MOVE) {
        p.movement_x = x - was_x;
        p.movement_y = y - was_y;
    }
    was_x = x;
    was_y = y;
    p.button = p.kind == ENGINE_POINTER_MOVE ? 0 : button;
    p.buttons = p.kind != ENGINE_POINTER_RELEASE && clicks > 0 ? button == 0 ? 1 : button == 1 ? 4 : 2 : 0;
    p.clicks = p.kind == ENGINE_POINTER_MOVE ? 0 : clicks;
    p.act = ++act;
    if (p.kind == ENGINE_POINTER_RELEASE) clicks = 0;
    engine_person_pointer(doc, &p);
    return true;
}

/* The keys of `name`, "x" or "Control+Shift+ArrowLeft", pressed in order and released in reverse. A character enters its
   text unless Control is held, Enter "\r", and a Space is spelled so. */
static inline void person_keys_tap(uint32_t doc, const char *name)
{
    static const struct { const char *name; uint32_t modifier, key_code; } M[] = {
        { "Control+", ENGINE_KEY_CONTROL, 17 }, { "Shift+", ENGINE_KEY_SHIFT, 16 },
    };
    static const struct { const char *name; uint32_t key_code; } K[] = {
        { "Backspace", 8 }, { "Tab", 9 }, { "Enter", 13 }, { "Escape", 27 }, { "PageUp", 33 }, { "PageDown", 34 }, { "End", 35 },
        { "Home", 36 }, { "ArrowLeft", 37 }, { "ArrowUp", 38 }, { "ArrowRight", 39 }, { "ArrowDown", 40 }, { "Insert", 45 },
        { "Delete", 46 },
    };
    uint32_t held = 0, code = 0;
    const char *key = name, *text = "";
    char mod[2][8];
    int n = 0;

    for (size_t i = 0; i < sizeof M / sizeof M[0]; i++) {
        size_t len = strlen(M[i].name);

        if (strncmp(key, M[i].name, len) != 0) continue;
        held |= M[i].modifier;
        memcpy(mod[n], M[i].name, len - 1);
        mod[n][len - 1] = '\0';
        person_keys_event(true, mod[n++], "", M[i].key_code, held);
        key += len;
    }
    if (strcmp(key, "Space") == 0) key = " ";
    for (size_t i = 0; i < sizeof K / sizeof K[0]; i++)
        if (strcmp(key, K[i].name) == 0) code = K[i].key_code;
    if (code == 13) text = "\r";
    if (code == 0 && !person_keys_mouse(doc, key, held)) {
        CHECK(key[1] == '\0', "a fixture named a key person_keys_tap does not spell");
        code = (uint32_t)toupper((unsigned char)key[0]);
        if (!(held & ENGINE_KEY_CONTROL)) text = key;
    }
    if (code != 0) {
        person_keys_event(true, key, text, code, held);
        person_keys_event(false, key, "", code, held);
    }
    while (n-- > 0) {
        bool ctrl = strcmp(mod[n], "Control") == 0;

        held &= ~(ctrl ? ENGINE_KEY_CONTROL : ENGINE_KEY_SHIFT);
        person_keys_event(false, mod[n], "", ctrl ? 17 : 16, held);
    }
}

/* The host's half, at each payment (TfHost.act): presses keys[*handed] once the page has asked for it. */
static inline void person_keys_hand(JSContext *ctx, const char *name, const char *const *keys, size_t n, size_t *handed)
{
    char asked[64];

    snprintf(asked, sizeof asked, "https://x.test/api/%s-next/%zu", name, *handed);
    if (*handed < n && tf_seen_line(asked, PENDING_PINNED_NO, NULL))
        person_keys_tap(document_doc(ctx), keys[(*handed)++]);
}

#endif
