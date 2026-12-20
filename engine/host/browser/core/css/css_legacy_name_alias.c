/* Compatibility Standard §3.4.1 "Legacy name aliases" and §3.4.2 "Prefixed legacy name aliases". See
   css_legacy_name_alias.h. */
#include <strings.h>

#include "core/css/css_legacy_name_alias.h"

/* §3.4.1's table, in its own order. `-webkit-background-size` is omitted: the section marks it "Not really a legacy
   name alias", since its one-value form differs from `background-size`'s. */
static const struct { const char *alias, *target; } LEGACY_NAME_ALIASES[] = {
    { "-webkit-align-items", "align-items" }, { "-webkit-align-content", "align-content" },
    { "-webkit-align-self", "align-self" }, { "-webkit-animation-name", "animation-name" },
    { "-webkit-animation-duration", "animation-duration" },
    { "-webkit-animation-timing-function", "animation-timing-function" },
    { "-webkit-animation-iteration-count", "animation-iteration-count" },
    { "-webkit-animation-direction", "animation-direction" },
    { "-webkit-animation-play-state", "animation-play-state" }, { "-webkit-animation-delay", "animation-delay" },
    { "-webkit-animation-fill-mode", "animation-fill-mode" }, { "-webkit-animation", "animation" },
    { "-webkit-backface-visibility", "backface-visibility" }, { "-webkit-background-clip", "background-clip" },
    { "-webkit-background-origin", "background-origin" },
    { "-webkit-border-bottom-left-radius", "border-bottom-left-radius" },
    { "-webkit-border-bottom-right-radius", "border-bottom-right-radius" },
    { "-webkit-border-top-left-radius", "border-top-left-radius" },
    { "-webkit-border-top-right-radius", "border-top-right-radius" }, { "-webkit-border-radius", "border-radius" },
    { "-webkit-box-shadow", "box-shadow" }, { "-webkit-box-sizing", "box-sizing" }, { "-webkit-flex", "flex" },
    { "-webkit-flex-basis", "flex-basis" }, { "-webkit-flex-direction", "flex-direction" },
    { "-webkit-flex-flow", "flex-flow" }, { "-webkit-flex-grow", "flex-grow" },
    { "-webkit-flex-shrink", "flex-shrink" }, { "-webkit-flex-wrap", "flex-wrap" }, { "-webkit-filter", "filter" },
    { "-webkit-justify-content", "justify-content" }, { "-webkit-mask", "mask" },
    { "-webkit-mask-box-image", "mask-border" }, { "-webkit-mask-box-image-outset", "mask-border-outset" },
    { "-webkit-mask-box-image-repeat", "mask-border-repeat" },
    { "-webkit-mask-box-image-slice", "mask-border-slice" },
    { "-webkit-mask-box-image-source", "mask-border-source" },
    { "-webkit-mask-box-image-width", "mask-border-width" }, { "-webkit-mask-clip", "mask-clip" },
    { "-webkit-mask-composite", "mask-composite" }, { "-webkit-mask-image", "mask-image" },
    { "-webkit-mask-origin", "mask-origin" }, { "-webkit-mask-position", "mask-position" },
    { "-webkit-mask-repeat", "mask-repeat" }, { "-webkit-mask-size", "mask-size" }, { "-webkit-order", "order" },
    { "-webkit-perspective", "perspective" }, { "-webkit-perspective-origin", "perspective-origin" },
    { "-webkit-transform-origin", "transform-origin" }, { "-webkit-transform-style", "transform-style" },
    { "-webkit-transform", "transform" }, { "-webkit-transition-delay", "transition-delay" },
    { "-webkit-transition-duration", "transition-duration" },
    { "-webkit-transition-property", "transition-property" },
    { "-webkit-transition-timing-function", "transition-timing-function" }, { "-webkit-transition", "transition" },
};

/* §3.4.2 "Prefixed legacy name aliases": its one row, whose unprefixed property this engine ships. */
static const struct { const char *alias, *target; } PREFIXED_NAME_ALIASES[] = {
    { "-webkit-text-size-adjust", "text-size-adjust" },
};

/* Chrome 155's legacy name aliases outside §3.4.1's table (core/css/css_user_select.h states the reading). */
static const struct { const char *alias, *target; } CHROME_NAME_ALIASES[] = {
    { "-webkit-user-select", "user-select" },
};

#define N_LEGACY (sizeof LEGACY_NAME_ALIASES / sizeof LEGACY_NAME_ALIASES[0])
#define N_CHROME (sizeof CHROME_NAME_ALIASES / sizeof CHROME_NAME_ALIASES[0])
#define N_PREFIXED (sizeof PREFIXED_NAME_ALIASES / sizeof PREFIXED_NAME_ALIASES[0])

const char *css_legacy_name_alias_at(size_t i, const char **target)
{
    if (i < N_LEGACY) {
        *target = LEGACY_NAME_ALIASES[i].target;
        return LEGACY_NAME_ALIASES[i].alias;
    }
    i -= N_LEGACY;
    if (i < N_PREFIXED) {
        *target = PREFIXED_NAME_ALIASES[i].target;
        return PREFIXED_NAME_ALIASES[i].alias;
    }
    i -= N_PREFIXED;
    if (i >= N_CHROME) return NULL;
    *target = CHROME_NAME_ALIASES[i].target;
    return CHROME_NAME_ALIASES[i].alias;
}

const char *css_legacy_name_alias_target(const char *name)
{
    const char *alias, *target;
    size_t i;

    for (i = 0; (alias = css_legacy_name_alias_at(i, &target)) != NULL; i++)
        if (strcasecmp(alias, name) == 0) return target;
    return NULL;
}
