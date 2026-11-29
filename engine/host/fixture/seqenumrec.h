/* The sequence-of-enumeration document: Web IDL §3.2.21's `sequence<KeyUsage>` given a reply member, the shape
   the booking.com challenge reaches with an orphan drive's argument. The conversion builds the list over the
   unknown, each element through §3.2.18, and importKey reads it: the key's usages are Web Cryptography §9's
   normalized value, in the recognized order. Chrome for Testing 155.0.8059.84, headless, over the same parsed
   object: u=sign.verify. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SEQENUMREC_H
#define ENGINE_HOST_FIXTURE_SEQENUMREC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SEQENUMREC[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var rec = await (await fetch('/api/seqenumrec')).json();"
    "  var k = await crypto.subtle.importKey('raw', new Uint8Array([1, 2, 3, 4]),"
    "                                        {name: 'HMAC', hash: 'SHA-256'}, false, rec.usages);"
    "  fetch('/api/seqenum-set?u=' + k.usages.join('.'));"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
