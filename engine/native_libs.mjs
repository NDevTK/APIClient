/* The libraries a native link of the engine's host takes after its objects, in link order: the pinned libwebp,
 * libjpeg-turbo and Wuffs archives for the image decoder (engine/libwebp.mjs's, engine/libjpeg_turbo.mjs's and
 * engine/wuffs.mjs's trees), Chromium's zlib for the WOFF decoder (engine/zlib.mjs's), the pinned HarfBuzz archive for
 * the text shaper (engine/harfbuzz.mjs's tree), which reads ICU and so links before it, the pinned ICU4C's
 * archives for the Intl host (engine/icu.mjs's tree, engine/host/browser/core/intl/intl_host_icu.c) and the C++
 * runtime they need, then libm and pthreads. One list, so every native link of the host (build.mjs, wpt.mjs)
 * links the same program. */
export const nativeHostLibs = (icuTree, wuffsTree, harfbuzzTree, webpTree, jpegTree, zlibTree) =>
  [...webpTree.libs, ...jpegTree.libs, ...wuffsTree.libs, ...zlibTree.libs, ...harfbuzzTree.libs, ...icuTree.libs, "-lstdc++", "-lm",
   "-lpthread"];
