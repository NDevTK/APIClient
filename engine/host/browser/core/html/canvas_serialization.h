/* HTML §4.12.5 "The canvas element"'s toDataURL() and toBlob(), over §4.12.5.6 "Serializing bitmaps to a file".
 * Named residual. Not covered: `image/webp`, which Chrome writes, so a request for one is answered with PNG as the
 * standard has a user agent do for a type it "does not support". Next diff builds: a VP8 encoder beside
 * core/image/jpeg_image_encoder.h. Absence shows as: `toDataURL("image/webp")` starting with `data:image/png`.
 * Named residual. Not covered: a Blob of a bitmap an unknown was painted on is its example's bytes with no source. Next diff
 * builds: a Blob whose unknown's encoding is bytes and not UTF-8 text (core/file/blob.h). Absence shows as: an upload of such
 * a Blob recorded with no attacker's source. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_CANVAS_SERIALIZATION_H
#define ENGINE_HOST_BROWSER_CORE_HTML_CANVAS_SERIALIZATION_H

#include "quickjs.h"

/* Once per agent, and the members on HTMLCanvasElement.prototype. */
void canvas_serialization_declare(JSContext *ctx);
void canvas_serialization_install(JSContext *ctx, JSValueConst canvas_proto);
void canvas_serialization_free(void);

#endif
