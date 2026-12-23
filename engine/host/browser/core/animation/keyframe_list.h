/* Web Animations Level 1 §5.3 "Keyframe effects"' keyframes as an animation's effect holds them: a list ordered by offset, whose
 * values are declared CSS text. An effect keeps the list as one text (the effect record's `frames`), so a world that parks
 * carries it and elements with one animation share the string. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_KEYFRAME_LIST_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_KEYFRAME_LIST_H

#include <stdbool.h>
#include <stddef.h>

/* §5.4.4 "Effect composition"' composite operations; AUTO is a keyframe that has the effect's own. */
typedef enum { KEYFRAME_COMPOSITE_AUTO = 0, KEYFRAME_COMPOSITE_REPLACE, KEYFRAME_COMPOSITE_ADD, KEYFRAME_COMPOSITE_ACCUMULATE }
    KeyframeComposite;

/* `replace`, `add`, `accumulate` or `auto`. */
KeyframeComposite keyframe_composite_of(const char *keyword);

typedef struct {
    double            offset;      /* the computed keyframe offset, in [0, 1] */
    char             *easing;      /* a computed <easing-function>, applied from this keyframe to the next */
    KeyframeComposite composite;
    char            **decl;        /* a longhand or custom property name, its value, and so on */
    size_t            n, cap;      /* the strings in it */
    bool              automatic;   /* no keyframe offset was given: `offset` is the one computed */
} Keyframe;

typedef struct {
    Keyframe *v;
    size_t    n, cap;
    char     *easing;     /* of the keyframe §5.3.4 generates at offset 0; NULL is `linear` */
    bool      computed;   /* every value is a computed value already, as a transition's two are */
} KeyframeList;

/* Appends a keyframe with no declarations, borrowed until the next append. */
Keyframe *keyframe_list_add(KeyframeList *l, double offset, const char *easing, KeyframeComposite composite);
void keyframe_declare(Keyframe *k, const char *name, const char *value);
/* The value `k` declares for `name`, borrowed, or NULL. */
const char *keyframe_value(const Keyframe *k, const char *name);
/* Whether a keyframe of `l` declares `name`. */
bool keyframe_list_animates(const KeyframeList *l, const char *name);
/* Orders the keyframes by offset, those of one offset as they were added. */
void keyframe_list_sort(KeyframeList *l);

/* The list as one text, OWNED, and the list of such a text, whose storage the caller releases. */
char *keyframe_list_text(const KeyframeList *l);
void keyframe_list_parse(const char *text, KeyframeList *out);
void keyframe_list_free(KeyframeList *l);

#endif
