/* HTML §7.4.2.2 "Beginning navigation": the one door a URL a page states goes through on its way to the navigate algorithm,
 * whichever element or member states it: Location's href, assign and replace (§7.2.4), window.open (§7.2.2.1), a link's href,
 * SVG 2 §16.2's `a` among them (§4.6.5), a form's action and a button's formaction (§4.10.22.3), and an iframe's or a frame's
 * src (§4.8.5, §16.3.3). A `javascript:` URL runs its program (§7.4.2.3.2), so the value is the solver's URL sink here, and an
 * element that navigates without it is one no finding names.
 * The navigations that run no `javascript:` URL are not among them: a declarative refresh (§4.2.5.3, core/loader/http_refresh.h),
 * Navigation's navigate (§7.2.6.8, a NotSupportedError), and an `object` or `embed`: Chrome 159.0.8154.112 loads a page in
 * either, and runs no `javascript:` URL there, in the markup or set later.
 * Named residual. Not covered: the page an `object` or `embed` shows, which is no navigable here. Next diff builds: HTML
 * §4.8.6 and §4.8.7's content navigables. Absence shows as: `frames.length` 0 beside an `<object data=page.html>`. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_NAVIGATION_URL_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_NAVIGATION_URL_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "solver/solve.h"   /* SolveWriteSite */

/* The page handed `url` over at the write `at`. Announced whatever the value, since a candidate's is a string. With `proposed`,
   a value holding no example has its holes' string domains propose first (document_address_propose), one a call. True where the
   caller yields: a proposal is pending and it asks again, or a candidate's run ends at this sink. */
bool navigation_url_handed(JSContext *ctx, JSValueConst url, SolveWriteSite at, uint32_t *proposed);

#endif
