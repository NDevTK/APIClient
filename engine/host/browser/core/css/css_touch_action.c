/* Pointer Events 4 §7.1's `touch-action`. See css_touch_action.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_touch_action.h"

/* The keywords that stand alone, and the three groups `||` combines: a horizontal pan, a vertical pan and
   Chrome's pinch-zoom. */
static const char *const TA_ALONE[] = { "auto", "none", "manipulation" };
static const char *const TA_GROUP[3][3] = {
    { "pan-x", "pan-left", "pan-right" },
    { "pan-y", "pan-up", "pan-down" },
    { "pinch-zoom", NULL, NULL },
};

static bool ta_word_is(const char *w, size_t n, const char *kw)
{
    return kw != NULL && n == strlen(kw) && strncasecmp(w, kw, n) == 0;
}

static char *ta_strdup(const char *s)
{
    char *out = strdup(s);

    CHECK(out != NULL, "Pointer Events 4 §7.1: OOM copying a touch-action value");
    return out;
}

char *css_touch_action_specified(const char *value)
{
    const char *w[4], *pick[3] = { NULL, NULL, NULL };
    size_t wl[4];
    int n, i, g, k;
    char out[64] = "";

    DCHECK(value != NULL, "a touch-action value was parsed with no text");
    n = css_shorthand_components(value, w, wl, 3);
    if (n < 1) return NULL;
    if (n == 1)
        for (k = 0; k < 3; k++)
            if (ta_word_is(w[0], wl[0], TA_ALONE[k])) return ta_strdup(TA_ALONE[k]);
    /* `||`: each term from a group not yet used, at least one term. */
    for (i = 0; i < n; i++) {
        bool placed = false;

        for (g = 0; g < 3 && !placed; g++)
            for (k = 0; k < 3; k++)
                if (ta_word_is(w[i], wl[i], TA_GROUP[g][k])) {
                    if (pick[g] != NULL) return NULL;
                    pick[g] = TA_GROUP[g][k];
                    placed = true;
                    break;
                }
        if (!placed) return NULL;
    }
    for (g = 0; g < 3; g++)
        if (pick[g] != NULL) {
            if (out[0] != '\0') strcat(out, " ");
            strcat(out, pick[g]);
        }
    return ta_strdup(out);
}

char *css_touch_action_computed(const char *specified)
{
    DCHECK(specified != NULL && specified[0] != '\0',
           "a touch-action computed value was asked of no specified value, where the grammar writes one term or more");
    return ta_strdup(strcmp(specified, "pan-x pan-y pinch-zoom") == 0 ? "manipulation" : specified);
}
