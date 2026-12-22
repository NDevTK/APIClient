/* The attacker sources HTML §7.2.4 "The Location interface" owns, each spelled once as two strings that agree: the
   provenance concolic_declare_source registers and every @S record names (`location.hash`), and the display shape the
   @H surface reports a param's value as (`{location.hash}`). The shape is composed from the provenance here, and
   solver/concolic.c asserts that composition at the mint for every declared source. A consumer uses these, never a
   literal of its own. This header includes nothing, so a file that needs only the names (a fixture's rows) does
   not depend on the Location component. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_LOCATION_SOURCE_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_LOCATION_SOURCE_H

#define LOCATION_HASH_SRC     "location.hash"
#define LOCATION_HASH_SHAPE   "{" LOCATION_HASH_SRC "}"
#define LOCATION_SEARCH_SRC   "location.search"
#define LOCATION_SEARCH_SHAPE "{" LOCATION_SEARCH_SRC "}"
#define LOCATION_PATHNAME_SRC   "location.pathname"
#define LOCATION_PATHNAME_SHAPE "{" LOCATION_PATHNAME_SRC "}"
/* The components those getters are transforms of (URL §4.1 "URL representation"), declared as the base rows a delivery
   lands on: the query and the fragment, each null or an ASCII string, and the path serialized without its first `/`,
   which every HTTP(S) URL has. The getters are rows derived from them, so a record keeps naming the getter the page
   read while the attacker's act is the URL serializer over the component. */
#define LOCATION_PATH_SRC      "url.path"
#define LOCATION_PATH_SHAPE    "{" LOCATION_PATH_SRC "}"
#define LOCATION_QUERY_SRC     "url.query"
#define LOCATION_QUERY_SHAPE   "{" LOCATION_QUERY_SRC "}"
#define LOCATION_FRAGMENT_SRC  "url.fragment"
#define LOCATION_FRAGMENT_SHAPE "{" LOCATION_FRAGMENT_SRC "}"

#endif /* ENGINE_HOST_BROWSER_CORE_FRAME_LOCATION_SOURCE_H */
