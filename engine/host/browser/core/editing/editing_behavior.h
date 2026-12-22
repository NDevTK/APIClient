/* The editing commands, by Blink's names, and the keys that give them: Blink's EditingBehavior table for Linux
 * (Chromium 159.0.8154.112's editing_behavior.cc). A command does nothing by itself: core/editing/editor.h runs it. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_EDITING_BEHAVIOR_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_EDITING_BEHAVIOR_H

#include <stdint.h>

/* Each move is followed by the one that extends the selection. */
#define EDITOR_MOVES(X) \
    X(MOVE_LEFT, "MoveLeft") \
    X(MOVE_RIGHT, "MoveRight") \
    X(MOVE_WORD_LEFT, "MoveWordLeft") \
    X(MOVE_WORD_RIGHT, "MoveWordRight") \
    X(MOVE_UP, "MoveUp") \
    X(MOVE_DOWN, "MoveDown") \
    X(MOVE_PAGE_UP, "MovePageUp") \
    X(MOVE_PAGE_DOWN, "MovePageDown") \
    X(MOVE_PARAGRAPH_BACKWARD, "MoveParagraphBackward") \
    X(MOVE_PARAGRAPH_FORWARD, "MoveParagraphForward") \
    X(MOVE_TO_BEGINNING_OF_LINE, "MoveToBeginningOfLine") \
    X(MOVE_TO_END_OF_LINE, "MoveToEndOfLine") \
    X(MOVE_TO_BEGINNING_OF_DOCUMENT, "MoveToBeginningOfDocument") \
    X(MOVE_TO_END_OF_DOCUMENT, "MoveToEndOfDocument")
#define EDITOR_EDITS(X) \
    X(SELECT_ALL, "SelectAll") \
    X(INSERT_TEXT, "InsertText") \
    X(INSERT_LINE_BREAK, "InsertLineBreak") \
    X(INSERT_PARAGRAPH, "InsertNewline") \
    X(DELETE_BACKWARD, "DeleteBackward") \
    X(DELETE_FORWARD, "DeleteForward") \
    X(DELETE_WORD_BACKWARD, "DeleteWordBackward") \
    X(DELETE_WORD_FORWARD, "DeleteWordForward") \
    X(DELETE_TO_BEGINNING_OF_LINE, "DeleteToBeginningOfLine") \
    X(COPY, "Copy") \
    X(CUT, "Cut") \
    X(PASTE, "Paste") \
    X(PASTE_AND_MATCH_STYLE, "PasteAndMatchStyle") \
    X(PASTE_GLOBAL_SELECTION, "PasteGlobalSelection") \
    X(UNDO, "Undo") \
    X(REDO, "Redo")

typedef enum {
    EDITOR_NONE = 0,
#define X(id, name) EDITOR_##id, EDITOR_##id##_AND_MODIFY_SELECTION,
    EDITOR_MOVES(X)
#undef X
#define X(id, name) EDITOR_##id,
    EDITOR_EDITS(X)
#undef X
} EditorCommand;

/* The command the press of `key`, a UI Events key value, gives with the ENGINE_KEY_* `modifiers` held. */
EditorCommand editing_behavior_command(const char *key, uint32_t modifiers);
/* The command of a name, EDITOR_NONE for one that is not here. */
EditorCommand editing_behavior_command_named(const char *name);

#endif
