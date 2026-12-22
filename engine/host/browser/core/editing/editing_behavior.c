/* See editing_behavior.h. */
#include <ctype.h>
#include <string.h>

#include "core/editing/editing_behavior.h"
#include "solver/engine.h"

#define C ENGINE_KEY_CONTROL
#define S ENGINE_KEY_SHIFT
#define MOVES(key, mods, id) { key, mods, EDITOR_##id }, { key, (mods) | S, EDITOR_##id##_AND_MODIFY_SELECTION }

EditorCommand editing_behavior_command(const char *key, uint32_t modifiers)
{
    static const struct { const char *key; uint32_t modifiers; EditorCommand command; } KEYS[] = {
        MOVES("ArrowLeft", 0, MOVE_LEFT),              MOVES("ArrowLeft", C, MOVE_WORD_LEFT),
        MOVES("ArrowRight", 0, MOVE_RIGHT),            MOVES("ArrowRight", C, MOVE_WORD_RIGHT),
        MOVES("ArrowUp", 0, MOVE_UP),                  MOVES("ArrowUp", C, MOVE_PARAGRAPH_BACKWARD),
        MOVES("ArrowDown", 0, MOVE_DOWN),              MOVES("ArrowDown", C, MOVE_PARAGRAPH_FORWARD),
        MOVES("PageUp", 0, MOVE_PAGE_UP),              MOVES("PageDown", 0, MOVE_PAGE_DOWN),
        MOVES("Home", 0, MOVE_TO_BEGINNING_OF_LINE),   MOVES("Home", C, MOVE_TO_BEGINNING_OF_DOCUMENT),
        MOVES("End", 0, MOVE_TO_END_OF_LINE),          MOVES("End", C, MOVE_TO_END_OF_DOCUMENT),
        { "Backspace", 0, EDITOR_DELETE_BACKWARD },    { "Backspace", S, EDITOR_DELETE_BACKWARD },
        { "Backspace", C, EDITOR_DELETE_WORD_BACKWARD }, { "Backspace", C | S, EDITOR_DELETE_TO_BEGINNING_OF_LINE },
        { "Delete", 0, EDITOR_DELETE_FORWARD },        { "Delete", C, EDITOR_DELETE_WORD_FORWARD },
        { "a", C, EDITOR_SELECT_ALL },
        { "c", C, EDITOR_COPY },                       { "Insert", C, EDITOR_COPY },
        { "x", C, EDITOR_CUT },                        { "Delete", S, EDITOR_CUT },
        { "v", C, EDITOR_PASTE },                      { "Insert", S, EDITOR_PASTE },
        { "v", C | S, EDITOR_PASTE_AND_MATCH_STYLE },
        { "z", C, EDITOR_UNDO },                       { "z", C | S, EDITOR_REDO },
        { "y", C, EDITOR_REDO },
    };
    char letter[2] = { 0, 0 };

    /* A lock and AltGraph are no part of a key binding, as Blink's EditingBehavior masks them. */
    modifiers &= C | S | ENGINE_KEY_ALT | ENGINE_KEY_META;
    /* Blink matches the key code, which Caps Lock leaves as it is. */
    if (key[0] != '\0' && key[1] == '\0') {
        letter[0] = (char)tolower((unsigned char)key[0]);
        key = letter;
    }
    for (size_t i = 0; i < sizeof KEYS / sizeof KEYS[0]; i++)
        if (KEYS[i].modifiers == modifiers && strcmp(KEYS[i].key, key) == 0) return KEYS[i].command;
    return EDITOR_NONE;
}

EditorCommand editing_behavior_command_named(const char *name)
{
    static const struct { const char *name; EditorCommand command; } NAMES[] = {
#define X(id, name) { name, EDITOR_##id }, { name "AndModifySelection", EDITOR_##id##_AND_MODIFY_SELECTION },
        EDITOR_MOVES(X)
#undef X
#define X(id, name) { name, EDITOR_##id },
        EDITOR_EDITS(X)
#undef X
    };

    for (size_t i = 0; i < sizeof NAMES / sizeof NAMES[0]; i++)
        if (strcmp(NAMES[i].name, name) == 0) return NAMES[i].command;
    return EDITOR_NONE;
}
