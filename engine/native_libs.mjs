/* The libraries a native link of the engine's host takes after its objects, in link order: the pinned libwebp,
 * libjpeg-turbo, libpng (with its zlib), Wuffs and skcms archives for the image decoder (engine/libwebp.mjs's,
 * engine/libjpeg_turbo.mjs's, engine/libpng.mjs's, engine/wuffs.mjs's and engine/skcms.mjs's trees), the pinned HarfBuzz archive for
 * the text shaper (engine/harfbuzz.mjs's tree), which reads ICU and so links before it, the pinned ICU4C's
 * archives for the Intl host (engine/icu.mjs's tree, engine/host/browser/core/intl/intl_host_icu.c) and the C++
 * runtime they need, then libm and pthreads. One list, so every native link of the host (build.mjs, wpt.mjs)
 * links the same program. */
export const nativeHostLibs = (icuTree, wuffsTree, harfbuzzTree, webpTree, jpegTree, pngTree, skcmsTree) =>
  [...webpTree.libs, ...jpegTree.libs, ...pngTree.libs, ...wuffsTree.libs, ...skcmsTree.libs, ...harfbuzzTree.libs,
   ...icuTree.libs, "-lstdc++", "-lm",
   "-lpthread"];
