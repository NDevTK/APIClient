/* The libraries a native link of the engine's host takes after its objects, in link order: the pinned ICU4C's
 * archives for the Intl host (engine/icu.mjs's tree, engine/host/browser/core/intl/intl_host_icu.c) and the C++
 * runtime they need, then libm and pthreads. One list, so every native link of the host (build.mjs, wpt.mjs) links
 * the same program. */
export const nativeHostLibs = (icuTree) => [...icuTree.libs, "-lstdc++", "-lm", "-lpthread"];
