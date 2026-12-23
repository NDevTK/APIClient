#include "core/css/css_property_consumer.h"

#include <string.h>

#include "check.h"
#include "core/css/css_supports.h"
#include "test_forced_selftest.h"

/* What a feature query answers for a property nothing applies, and that the query itself crosses no gap: a dev build aborts at
   one. */
static void css_property_consumer_selftest(void)
{
    static const struct { const char *condition; bool holds; } CASE[] = {
        { "(display: grid)", true }, { "(text-shadow: 1px 1px red)", true }, { "(cursor: pointer)", true },
        { "(mix-blend-mode: multiply)", false }, { "(backdrop-filter: blur(1px))", false },
        { "(backdrop-filter: blur(1px)) or (display: grid)", true }, { "not (mix-blend-mode: multiply)", true },
        { "(clip-path: circle())", true },
        { "(transition: opacity 1s)", true }, { "(text-shadow: bogus)", false }, { "(mask-type: bogus)", false },
    };
    size_t i;
    bool holds;

    for (i = 0; i < COUNTOF(CASE); i++)
        CHECKF(css_supports_condition(CASE[i].condition, strlen(CASE[i].condition), &holds) && holds == CASE[i].holds,
               "`@supports %s` does not answer %s", CASE[i].condition, CASE[i].holds ? "true" : "false");
    CHECK(css_property_consumer("--x") == 0 && css_property_consumer("width") == CSS_CONSUMER_LAYOUT,
          "a property's consumer is not its row's");
}

TF_SELFTEST(css_property_consumer_selftest);
