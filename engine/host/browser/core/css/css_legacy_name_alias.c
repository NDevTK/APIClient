/* Compatibility Standard §3.4.1 "Legacy name aliases". See css_legacy_name_alias.h. */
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

const char *css_legacy_name_alias_at(size_t i, const char **target)
{
    if (i >= sizeof LEGACY_NAME_ALIASES / sizeof LEGACY_NAME_ALIASES[0]) return NULL;
    *target = LEGACY_NAME_ALIASES[i].target;
    return LEGACY_NAME_ALIASES[i].alias;
}

const char *css_legacy_name_alias_target(const char *name)
{
    size_t i;

    for (i = 0; i < sizeof LEGACY_NAME_ALIASES / sizeof LEGACY_NAME_ALIASES[0]; i++)
        if (strcasecmp(LEGACY_NAME_ALIASES[i].alias, name) == 0) return LEGACY_NAME_ALIASES[i].target;
    return NULL;
}
