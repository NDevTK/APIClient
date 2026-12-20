#include "core/file/file_reader.h"

#include "check.h"
#include "test_forced_selftest.h"

/* FILE API §6.3 Packaging data — the one part of the FileReader that is a PURE FUNCTION of four values, and
 * therefore the part a fixture can hold to a known answer without an event loop under it. The event ORDER
 * §6.2 produces is exercised by wpt/FileAPI/reading-data-section; what is checked here is what those tests
 * cannot separate from the sequence — the BYTES each of §6.3's four arms returns.
 *
 * The rows are the standard's own switch, and the two that are not obvious carry their reason:
 * the empty-mimeType Data URL is `application/octet-stream` because §6.3's own text flags that step as
 * unspecified ("Better specify how the DataURL is generated. [Issue #104]") and the corpus pins the
 * interoperable answer; and the BOM row is Encoding §6.1 Legacy hooks for standards' `decode`, whose BOM
 * sniff overrules the label and the charset parameter alike. */
static void file_reader_package_selftest(JSContext *ctx)
{
    static const char UTF16BE_H[] = { (char)0xFE, (char)0xFF, 0x00, 'h' };
    static const char WIN1252_EURO[] = { (char)0x80 };
    static const char UTF8_HELLO[] = { 'h', 'e', 'l', 'l', (char)0xC3, (char)0xB6 };
    static const char RAW[] = { 0x00, 'A', (char)0xFF };
    static const struct {
        const char  *bytes;
        size_t       len;
        FileReadType type;
        const char  *mime;
        const char  *label;
        /* THE ANSWER AND ITS LENGTH, AS ONE `WANT(...)` — never two values a reader can disagree about.
           The length is here at all only because the BinaryString row's answer carries an EMBEDDED NUL, so
           strlen cannot serve; written as a NUMBER BESIDE the literal it is a value that is true when written
           and can simply be wrong, and it WAS: `application/octet-stream` is 24 bytes and both rows that
           substitute it were hand-counted as though it were 23. The row with a real mimeType passed, so the
           two wrong numbers read as a defect in the empty-mimeType SUBSTITUTION rather than in the fixture.
           `sizeof(literal) - 1` is computed by the compiler, counts the NUL-carrying row correctly, and
           cannot be miscounted — so the class of error goes with the numbers. */
        const char  *want;      /* the answer, as its UTF-8 bytes */
        size_t       want_len;
        const char  *why;
    } ROWS[] = {
#define WANT(s) s, sizeof(s) - 1
        { "TEST", 4, FILE_READ_DATA_URL, "text/plain", NULL,
          WANT("data:text/plain;base64,VEVTVA=="),
          "§6.3's DataURL arm uses mimeType when it is not the empty string" },
        { "TEST", 4, FILE_READ_DATA_URL, "", NULL,
          WANT("data:application/octet-stream;base64,VEVTVA=="),
          "§6.3's DataURL arm with no media type is the interoperable application/octet-stream (Issue #104)" },
        { "", 0, FILE_READ_DATA_URL, "", NULL,
          WANT("data:application/octet-stream;base64,"),
          "§6.3's DataURL arm over an empty byte sequence is the header and nothing after it" },
        { UTF8_HELLO, sizeof UTF8_HELLO, FILE_READ_TEXT, "", NULL,
          WANT("hell\xc3\xb6"),
          "§6.3's Text arm step 4: no label and no charset parameter is UTF-8" },
        { WIN1252_EURO, sizeof WIN1252_EURO, FILE_READ_TEXT, "", "windows-1252",
          WANT("\xe2\x82\xac"),
          "§6.3's Text arm step 2: the encodingLabel decides, and 0x80 in windows-1252 is U+20AC" },
        { WIN1252_EURO, sizeof WIN1252_EURO, FILE_READ_TEXT, "text/plain;charset=windows-1252", NULL,
          WANT("\xe2\x82\xac"),
          "§6.3's Text arm step 3: with no label the mimeType's charset parameter decides" },
        { WIN1252_EURO, sizeof WIN1252_EURO, FILE_READ_TEXT, "text/plain;charset=windows-1252", "UTF-8",
          WANT("\xef\xbf\xbd"),
          "§6.3's Text arm step 2 beats step 3: an explicit label overrides the type's charset" },
        { UTF16BE_H, sizeof UTF16BE_H, FILE_READ_TEXT, "text/plain;charset=windows-1252", NULL,
          WANT("h"),
          "Encoding §6.1's decode: the BOM overrules the charset parameter the row above obeyed" },
        { RAW, sizeof RAW, FILE_READ_BINARY_STRING, "", NULL,
          WANT("\x00" "A\xc3\xbf"),
          "§6.3's BinaryString arm: every byte is one code unit of equal value, NUL and 0xFF included" },
#undef WANT
    };
    size_t i;

    for (i = 0; i < sizeof ROWS / sizeof ROWS[0]; i++) {
        JSValue v = file_reader_package_data(ctx, ROWS[i].bytes, ROWS[i].len, ROWS[i].type,
                                             ROWS[i].mime, ROWS[i].label);
        size_t n = 0;
        const char *got;

        CHECK(!JS_IsException(v), ROWS[i].why);
        got = JS_ToCStringLen(ctx, &n, v);
        CHECK(got != NULL, ROWS[i].why);
        /* TWO ASSERTS AND NOT ONE CONJUNCTION. The abort prints the CONDITION, so a length that disagrees and
           bytes that disagree have to be different sentences or the report cannot say which — and this row's
           first failure was a wrong length read as wrong bytes, which pointed at the arm instead of at the
           fixture. Length FIRST, which is also what makes the memcmp below safe to write over `n`. */
        CHECK(n == ROWS[i].want_len, ROWS[i].why);
        CHECK(!memcmp(got, ROWS[i].want, n), ROWS[i].why);
        JS_FreeCString(ctx, got);
        JS_FreeValue(ctx, v);
    }
    {
        /* §6.3's ArrayBuffer arm: "Return a new ArrayBuffer whose contents are bytes." Its own row, because
           the answer is not a string and cannot be compared as one — which is the whole of what makes it the
           one arm the source overlay must not wrap. */
        JSValue v = file_reader_package_data(ctx, "TEST", 4, FILE_READ_ARRAY_BUFFER, "", NULL);
        size_t n = 0;
        const uint8_t *p = JS_GetArrayBuffer(ctx, &n, v);

        CHECK(p != NULL && n == 4 && !memcmp(p, "TEST", 4),
              "§6.3's ArrayBuffer arm did not answer with an ArrayBuffer over the byte sequence it was given");
        JS_FreeValue(ctx, v);
    }
}

TF_SELFTEST_CTX(file_reader_package_selftest);
