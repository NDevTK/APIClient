/* css-ui-4 §6.1's `user-select`. See css_user_select.h. */
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_user_select.h"

char *css_user_select_specified(const char *value)
{
    static const char *const KW[] = { "auto", "text", "none", "all" };
    const char *w[2];
    size_t wl[2], i;

    DCHECK(value != NULL, "a user-select value was parsed with no text");
    if (css_shorthand_components(value, w, wl, 2) != 1) return NULL;
    for (i = 0; i < sizeof KW / sizeof KW[0]; i++)
        if (wl[0] == strlen(KW[i]) && strncasecmp(w[0], KW[i], wl[0]) == 0) {
            char *out = strdup(KW[i]);

            CHECK(out != NULL, "css-ui-4 §6.1: OOM copying a user-select keyword");
            return out;
        }
    return NULL;
}
