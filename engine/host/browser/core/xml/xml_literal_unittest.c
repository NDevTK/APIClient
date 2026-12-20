#include "core/xml/xml_literal.h"

#include "check.h"
#include "core/xml/xml_markup.h"
#include "test_forced_selftest.h"
#include "core/xml/xml_markup_unittest.h"

/* XML 1.0 (Fifth Edition) §2.3 Common Syntactic Constructs' [11] `SystemLiteral`, [12] `PubidLiteral` and
 * [13] `PubidChar` — core/xml/xml_literal.h, the two quoted strings an external identifier is made of.
 *
 * TWO HALVES AND NEITHER SUBSUMES THE OTHER. [13]'s class is swept over the whole of ASCII against a SECOND,
 * independently written copy of the same set, because a nineteen-character punctuation list copied by hand out
 * of a bracket is wrong at one character if it is wrong anywhere and no compiler can say so; the literals are
 * then driven as whole entities, because the delimiter rule, the empty run and §2.11's borrowed slice exist
 * only there.
 *
 * THE ROWS THAT CARRY THE COMPONENT ARE THE ASYMMETRIC ONES. [11]'s content is any character but the
 * delimiter, so `<`, `&` and `%` are ordinary characters of a system identifier — which is §2.3's own note
 * that "a SystemLiteral can be parsed without scanning for markup" and §4.4's table naming SystemLiteral among
 * the contexts its "Reference in DTD" row is defined outside of. [12]'s two alternatives are NOT symmetrical:
 * `"O'Reilly"` is a public identifier because the apostrophe IS a [13] PubidChar, while `'O'Reilly'` is the
 * public identifier `O` and then characters that are not part of it — the same bytes read two ways by two
 * alternatives of one production. And the quotation mark is in NEITHER alternative, because [13]'s set has no
 * quotation mark in it at all, which is why `'a"b'` reports the class rather than the delimiter. */
static void xml_literal_selftest(void)
{
    /* [13]'s FOUR ALTERNATIVES WRITTEN OUT AS A SET — a second spelling of the same production, against which
       the component's own transcription is swept. It is deliberately not the same arrangement as the file
       under test: that one keeps the bracket's own order so a reader can diff it against the spec by eye, and
       this one groups by alternative, so the two can only agree by both being right. */
    static const char PUBID_ALL[] =
        " \r\n"
        "0123456789"
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
        "abcdefghijklmnopqrstuvwxyz"
        "-'()+,./:=?;!*#@$_%";
    static const struct { const char *in; size_t n; bool pubid; XmlLiteralError err;
                          const char *raw; size_t after; const char *why; } LIT[] = {
        /* [11] SystemLiteral ::= ('"' [^"]* '"') | ("'" [^']* "'") */
        { "\"hello.dtd\"", 11, false, XML_LITERAL_OK, "hello.dtd", 11,
          "§2.8's own example — the system identifier `hello.dtd` gives the address (a URI reference) of a "
          "DTD for the document" },
        { "'hello.dtd'", 11, false, XML_LITERAL_OK, "hello.dtd", 11,
          "[11]'s two alternatives are one delimited by quotation marks and one by apostrophes, and they name "
          "the same identifier" },
        { "\"\"", 2, false, XML_LITERAL_OK, "", 2,
          "the content run is zero or more, so an empty system identifier is a literal — and its slice still "
          "stands AT a position in the entity, which is why the pointer is never null" },
        { "\"a'b\"", 5, false, XML_LITERAL_OK, "a'b", 5,
          "§2.3: literal data is `any quoted string not containing the quotation mark used as a delimiter for "
          "that string` — the OTHER delimiter character is ordinary content" },
        { "'a\"b'", 5, false, XML_LITERAL_OK, "a\"b", 5, "and the same in the other direction" },
        { "\"a&b<c%d\"", 9, false, XML_LITERAL_OK, "a&b<c%d", 9,
          "THE ROW §2.3's NOTE IS ABOUT: `a SystemLiteral can be parsed without scanning for markup`. §2.8 "
          "says the same from the other side — parameter entity references are recognized anywhere in the DTD "
          "`except in literals, processing instructions, comments` — and §4.4's table defines its `Reference "
          "in DTD` row as being OUTSIDE a SystemLiteral. So none of these three characters is markup here" },
        { "\"http://www.xml.com/iso/isolat2-xml.entities\"", 45, false, XML_LITERAL_OK,
          "http://www.xml.com/iso/isolat2-xml.entities", 45,
          "§4.1's own printed example of a parameter entity's system identifier, colons, slashes and all" },
        { "\"a\r\nb\"", 6, false, XML_LITERAL_OK, "a\r\nb", 6,
          "THE SLICE IS BYTES AND THE PRODUCTION MATCHED CHARACTERS. §2.11 End-of-Line Handling makes this "
          "four-byte run three characters, so the borrowed slice and the identifier a caller materializes are "
          "not the same length — which is the whole reason every successful row here is read both ways" },
        { "\"unterminated", 13, false, XML_LITERAL_ERR_UNTERMINATED, NULL, 0,
          "the character that opened a literal is the one that MUST close it, and this entity ended first" },
        { "\"a\x01" "b\"", 5, false, XML_LITERAL_ERR_CHARACTER, NULL, 0,
          "§2.2: U+0001 is below [2] Char's first alternative, so the character layer latches its own fatal "
          "error inside the literal — and THAT return must not be rewound, because restoring a saved reader "
          "would restore the §1.2 latch to OK and un-report it" },
        { "\"caf\xC3\xA9\"", 7, false, XML_LITERAL_OK, "caf\xC3\xA9", 7,
          "[11]'s content run admits every [2] Char, so a system identifier is not restricted to ASCII — "
          "§4.2.2 has a whole paragraph on escaping `all characters above #x7F` when the identifier is "
          "converted to a URI reference, which would name nothing if they could not appear" },

        /* [12] PubidLiteral ::= '"' PubidChar* '"' | "'" (PubidChar - "'")* "'" */
        { "\"-//W3C//DTD XHTML 1.0 Strict//EN\"", 34, true, XML_LITERAL_OK,
          "-//W3C//DTD XHTML 1.0 Strict//EN", 34,
          "a formal public identifier of the shape the web is full of — hyphen, solidus, space, letters and "
          "digits are all [13] PubidChars" },
        { "\"O'Reilly\"", 10, true, XML_LITERAL_OK, "O'Reilly", 10,
          "THE APOSTROPHE IS A PubidChar. [12]'s quotation-mark alternative is `PubidChar*` with nothing "
          "subtracted, and [13]'s punctuation set has an apostrophe in it" },
        { "'O'Reilly'", 10, true, XML_LITERAL_OK, "O", 3,
          "AND THE SAME BYTES UNDER THE OTHER ALTERNATIVE ARE A DIFFERENT LITERAL. The apostrophe-delimited "
          "alternative subtracts the apostrophe, so this literal is the single character `O` and the scan "
          "stops after the delimiter that closed it — a scanner that took the LAST apostrophe would be "
          "reading a production the standard does not have" },
        { "''", 2, true, XML_LITERAL_OK, "", 2, "`PubidChar*` is zero or more here as well" },
        { "\"a b\"", 5, true, XML_LITERAL_OK, "a b", 5, "[13]'s first alternative is #x20" },
        { "\"a\r\nb\"", 6, true, XML_LITERAL_OK, "a\r\nb", 6,
          "and its second and third are #xD and #xA — which §2.11 has already collapsed into ONE character "
          "before this class is ever asked, so the transcribed #xD row is complete and unreachable" },
        { "\"a<b\"", 5, true, XML_LITERAL_ERR_PUBID_CHAR, NULL, 0,
          "there is no `<` in [13], which is the difference between a public identifier and a system one" },
        { "\"a&b\"", 5, true, XML_LITERAL_ERR_PUBID_CHAR, NULL, 0, "and no `&`" },
        { "\"a[b\"", 5, true, XML_LITERAL_ERR_PUBID_CHAR, NULL, 0,
          "and no bracket — the punctuation set is nineteen characters and every one of them is listed" },
        { "'a\"b'", 5, true, XML_LITERAL_ERR_PUBID_CHAR, NULL, 0,
          "AND NO QUOTATION MARK IN EITHER ALTERNATIVE, which is why [12] subtracts the apostrophe and says "
          "nothing about the other delimiter: it is not a PubidChar at all, so this is the class's report and "
          "not an unterminated literal" },
        { "\"caf\xC3\xA9\"", 7, true, XML_LITERAL_ERR_PUBID_CHAR, NULL, 0,
          "and [13] stops at ASCII — the same bytes that are a perfectly good system identifier above are not "
          "a public one, which is the boundary a class test written over BYTES would get wrong" },
        { "'abc", 4, true, XML_LITERAL_ERR_UNTERMINATED, NULL, 0,
          "an entity that ends inside a public identifier is the delimiter's report and not the class's — the "
          "characters it did contain were all PubidChars" },
    };
    static const struct { const char *in; size_t n; bool at; const char *why; } PEEK[] = {
        { "\"x\"", 3, true, "both productions open with a quotation mark" },
        { "'x'", 3, true, "or an apostrophe" },
        { "", 0, false, "an entity that has ended stands at no literal, and the peek answers without reading "
                        "past its own end" },
        { "SYSTEM \"x\"", 10, false,
          "§4.2.2's [75] ExternalID is `'SYSTEM' S SystemLiteral`, so the keyword and the [3] S before the "
          "literal are ITS to consume — the peek is about the delimiter and nothing else" },
        { "x", 1, false, "and an unquoted run is not literal data" },
    };
    static const XmlLiteralError ALL[] = {
        XML_LITERAL_OK, XML_LITERAL_ERR_UNTERMINATED, XML_LITERAL_ERR_PUBID_CHAR, XML_LITERAL_ERR_CHARACTER,
    };
    size_t i, a, b, listed = 0;
    uint32_t cp;

    /* [13] SWEPT AGAINST ITS SECOND SPELLING, over every code point ASCII has and a little way past it. The
       COUNT is checked as well as the membership: a set that agreed character for character with a list that
       had lost a character would pass every membership test there was. */
    CHECK(sizeof PUBID_ALL - 1 == 3 + 10 + 26 + 26 + 19,
          "[13] PubidChar's second spelling in this fixture is not the 84 characters its four alternatives "
          "have — three white space characters, ten digits, fifty-two letters and nineteen punctuation marks");
    for (cp = 0; cp < 0x200; cp++) {
        bool want = cp <= 0x7F && memchr(PUBID_ALL, (int)cp, sizeof PUBID_ALL - 1) != NULL;

        CHECK(xml_literal_is_pubid_char(cp) == want,
              "a code point's [13] PubidChar membership disagrees with the production's four alternatives "
              "written out as a set — the class under test keeps the bracket's own order so it can be diffed "
              "against the spec by eye, and this one groups by alternative, so the two can only agree by "
              "both being right");
        if (want) listed++;
    }
    CHECK(listed == sizeof PUBID_ALL - 1,
          "the number of code points this component calls [13] PubidChars is not the number the set has — a "
          "duplicated character in either spelling would otherwise be invisible");
    CHECK(!xml_literal_is_pubid_char(XML_CHAR_EOF),
          "the end of the entity is a [13] PubidChar — the sentinel is above [2] Char's ceiling precisely so "
          "that no class predicate can confuse it with a character the document contained");

    for (i = 0; i < sizeof(LIT) / sizeof(LIT[0]); i++) {
        XmlCharReader r, start;
        const char *raw = NULL;
        size_t raw_len = 0;
        XmlLiteralError e;

        /* THE DECLARED LENGTH IS MACHINE-CHECKED AGAINST THE LITERAL — core/xml/xml_markup.c's fixture rule.
           Every row here is NUL-free, so `strlen` and the number beside it answer about the same bytes. */
        CHECK(LIT[i].n == strlen(LIT[i].in), "a literal row's declared byte length is not its literal's");
        xml_char_reader_init(&r, LIT[i].in, LIT[i].n);
        start = r;
        CHECK(xml_literal_at(&r),
              "a literal row does not begin at an apostrophe or a quotation mark — every row in this table is "
              "a construct the scan is permitted to be handed");
        e = LIT[i].pubid ? xml_literal_scan_pubid(&r, &raw, &raw_len)
                         : xml_literal_scan_system(&r, &raw, &raw_len);
        CHECK(e == LIT[i].err, LIT[i].why);
        if (e == XML_LITERAL_OK) {
            XmlMarkupText t;

            CHECK(raw != NULL && raw_len == strlen(LIT[i].raw)
                      && memcmp(raw, LIT[i].raw, raw_len) == 0, LIT[i].why);
            CHECK((size_t)(r.p - r.start) == LIT[i].after, LIT[i].why);
            CHECK(r.fatal == XML_CHAR_OK, "a successful literal scan left the reader's §1.2 latch set");
            CHECK(raw > LIT[i].in && raw + raw_len < LIT[i].in + LIT[i].n,
                  "a literal's content does not lie strictly inside the entity it was scanned from — the "
                  "delimiters stand on either side of it, so a slice reaching either end was measured "
                  "against something else");
            /* §2.11's CROSS-CHECK, through the SAME helper core/xml/xml_markup.h's three constructs use: the
               slice is BYTES and the production matched CHARACTERS, and a component that measured the extent
               correctly and normalized it wrongly would pass every row above. */
            t.raw = raw;
            t.raw_len = raw_len;
            xml_markup_text_selftest(&t, LIT[i].why);
        } else if (e == XML_LITERAL_ERR_CHARACTER) {
            CHECK(r.fatal != XML_CHAR_OK && r.p != start.p,
                  "a literal scan reported the character layer's fatal error and either rewound past it or "
                  "left the §1.2 latch clear — the caller is told to ask the reader which sentence was "
                  "violated, and a rewind would have cleared the answer");
        } else {
            CHECK(r.p == start.p && r.line == start.line && r.column == start.column
                      && r.fatal == start.fatal,
                  "a literal scan that reported a §2.3 error did not restore the reader it was handed — the "
                  "position a `parsererror` quotes has to name the construct and not some place inside the "
                  "one that failed");
            CHECK(strcmp(xml_literal_error_message(e), xml_literal_error_message(XML_LITERAL_OK)) != 0,
                  LIT[i].why);
        }
    }
    for (i = 0; i < sizeof(PEEK) / sizeof(PEEK[0]); i++) {
        XmlCharReader r;

        CHECK(PEEK[i].n == strlen(PEEK[i].in),
              "a literal peek row's declared byte length is not its literal's");
        xml_char_reader_init(&r, PEEK[i].in, PEEK[i].n);
        CHECK(xml_literal_at(&r) == PEEK[i].at, PEEK[i].why);
    }
    for (a = 0; a < sizeof(ALL) / sizeof(ALL[0]); a++)
        for (b = a + 1; b < sizeof(ALL) / sizeof(ALL[0]); b++)
            CHECK(strcmp(xml_literal_error_message(ALL[a]), xml_literal_error_message(ALL[b])) != 0,
                  "two of this component's answers carry one message — a literal nobody closed, one holding "
                  "a character [13] does not have and one the character layer stopped inside are three "
                  "different places to look");
    /* THE SCAN IS A READER OPERATION, so the peek-and-park copy the parse above it will fork and suspend on
       has to survive one — and §4.2.2's [75] ExternalID's `'PUBLIC' S PubidLiteral S SystemLiteral` is the
       arrangement that reads TWO of these in a row, which is what this drives. */
    {
        static const char SRC[] = "\"-//W3C//DTD XHTML 1.0 Strict//EN\" \"xhtml1-strict.dtd\"";
        XmlCharReader r, saved;
        const char *raw = NULL;
        size_t raw_len = 0;
        uint32_t sp = 0;

        xml_char_reader_init(&r, SRC, sizeof SRC - 1);
        CHECK(xml_literal_scan_pubid(&r, &raw, &raw_len) == XML_LITERAL_OK && raw_len == 32,
              "the public identifier of a known external identifier");
        CHECK(xml_char_read(&r, &sp) == XML_CHAR_OK && xml_char_is_s(sp),
              "[75] ExternalID's `'PUBLIC' S PubidLiteral S SystemLiteral` puts a required [3] S between the "
              "two literals, and it is the caller's to consume");
        saved = r;
        CHECK(xml_literal_scan_system(&r, &raw, &raw_len) == XML_LITERAL_OK && raw_len == 17
                  && r.p == r.end, "and the system identifier after it, read to the end");
        r = saved;
        raw = NULL;
        raw_len = 0;
        CHECK(xml_literal_at(&r) && xml_literal_scan_system(&r, &raw, &raw_len) == XML_LITERAL_OK
                  && raw_len == 17 && memcmp(raw, "xhtml1-strict.dtd", 17) == 0,
              "a literal scanned again from a reader restored out of a copy did not produce the same literal "
              "— peeking and parking ARE that copy, so a parse that cannot rewind across an external "
              "identifier can neither fork an arm nor suspend inside a document type declaration");
    }
}

TF_SELFTEST(xml_literal_selftest);
