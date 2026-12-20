#include "core/xml/xml_tag.h"

#include "check.h"
#include "test_forced_selftest.h"

/* XML 1.0 (Fifth Edition) §3.1 Start-Tags, End-Tags, and Empty-Element Tags with §3.3.3 Attribute-Value
 * Normalization — core/xml/xml_tag.h, the first GRAMMAR RULE of that component set rather than another leaf.
 *
 * THE ROW THIS FIXTURE IS BUILT AROUND IS THE ONE PAIR §3.3.3'S OWN NOTE DISTINGUISHES, and it is the one a
 * normalizer written from memory has backwards: "if the unnormalized attribute value contains a character
 * reference to a white space character other than space (#x20), the normalized value contains the referenced
 * character itself (#xD, #xA or #x9). This contrasts with the case where the unnormalized value contains a
 * white space character (not a reference), which is replaced with a space character (#x20)." So one attribute
 * value holding BOTH — `x&#x9;y` then a literal tab then `z` — must come out `x` #x9 `y` #x20 `z`, and a scan
 * that ran its white-space arm over the reference's result, or its literal arm over the reference's, produces
 * five characters that differ from the standard's answer in ONE byte each way. Neither mistake changes a
 * length, neither throws, and both are invisible to every other row here — which is why the pair is written
 * as one value rather than as two documents.
 *   §3.3.3's own PRINTED TABLE supplies the other two, in its CDATA column, which is the only column this
 * build can reach (§3.3.3: "All attributes for which no declaration has been read SHOULD be treated by a
 * non-validating processor as if declared CDATA", and nothing here reads §2.8's [28] doctypedecl). Its first
 * row is two literal line feeds before `xyz` and normalizes to `#x20 #x20 x y z`; its third is
 * `&#xd;&#xd;A&#xa;&#xa;B&#xd;&#xa;` and normalizes to `#xD #xD A #xA #xA B #xD #xA` UNCHANGED — the row that
 * proves §2.11 End-of-Line Handling is not applied to a reference's result, since a second §2.11 pass over the
 * built value would collapse that final `#xD #xA` to one #xA. The standard's SECOND row is deliberately absent
 * and its absence is the point: it is written over `<!ENTITY d "&#xD;">`, so reaching it needs a §2.8 [28]
 * doctypedecl, and this build answers a reference to any entity outside §4.6's five with [WFC: Entity
 * Declared] — which for a document with no DTD is the standard's answer and not a shortcut.
 *
 * THE EXTERNAL-ENTITY SURFACE IS A ROW HERE BECAUSE ITS CLOSURE IS A PROPERTY THAT CAN BE LOST QUIETLY.
 * `<e a="&foo;">` is XML_TAG_ERR_ENTITY_UNDECLARED and NOT a value, so no attribute value in this build can be
 * built out of anything a document names — which is what makes an XXE unreachable rather than filtered. A
 * later increment that reads [28] and forgets §3.1's [WFC: No External Entity References] would turn this row
 * green while turning the parser into one that fetches what a page's markup tells it to. */
static void xml_tag_selftest(void)
{
#define XML_TAG_FIXTURE_ATTS 3
    static const struct { const char *in; size_t n; XmlTagError err; XmlRefError ref;
                          const char *name; bool empty;
                          const char *att[XML_TAG_FIXTURE_ATTS][2];   /* [0] Name, [1] normalized value */
                          size_t after; const char *why; } ST[] = {
        /* [40] STag ::= '<' Name (S Attribute)* S? '>' and [44] EmptyElemTag ::= '<' Name (S Attribute)* S? '/>' */
        { "<e>", 3, XML_TAG_OK, XML_REF_OK, "e", false, { { NULL, NULL } }, 3,
          "[40]'s shortest form — a Name and nothing else, and `empty` false says [39] element took its `STag "
          "content ETag` alternative" },
        { "<e/>", 4, XML_TAG_OK, XML_REF_OK, "e", true, { { NULL, NULL } }, 4,
          "[44] is the SAME production with a different ending, and which ending was found is a fact the scan "
          "reports rather than a shape a caller recognised first" },
        { "<e />", 5, XML_TAG_OK, XML_REF_OK, "e", true, { { NULL, NULL } }, 5,
          "[44]'s `S? '/>'` — the optional white space is shared with [40] and cannot decide between them" },
        { "<e >", 4, XML_TAG_OK, XML_REF_OK, "e", false, { { NULL, NULL } }, 4, "and the same for [40]" },
        { "<e/>x", 5, XML_TAG_OK, XML_REF_OK, "e", true, { { NULL, NULL } }, 4,
          "the scan stops immediately after the delimiter it found, leaving the rest for whoever walks [43] "
          "content" },
        { "<termdef id=\"dt-dog\" term=\"dog\">", 32, XML_TAG_OK, XML_REF_OK, "termdef", false,
          { { "id", "dt-dog" }, { "term", "dog" }, { NULL, NULL } }, 32,
          "§3.1's own printed example of a start-tag" },
        { "<IMG align=\"left\" src=\"http://www.w3.org/Icons/WWW/w3c_home\" />", 63, XML_TAG_OK, XML_REF_OK,
          "IMG", true, { { "align", "left" }, { "src", "http://www.w3.org/Icons/WWW/w3c_home" }, { NULL, NULL } },
          63, "§3.1's own printed example of an empty element, with the `S? '/>'` the standard writes it with" },
        { "<e a = \"1\" >", 12, XML_TAG_OK, XML_REF_OK, "e", false, { { "a", "1" }, { NULL, NULL } }, 12,
          "[25] Eq ::= S? '=' S? — white space on BOTH sides of the equals sign is the production and not a "
          "tolerance" },
        { "<e a='1'>", 9, XML_TAG_OK, XML_REF_OK, "e", false, { { "a", "1" }, { NULL, NULL } }, 9,
          "[10] AttValue's second alternative is delimited by apostrophes" },
        { "<e a=\"it's\">", 12, XML_TAG_OK, XML_REF_OK, "e", false, { { "a", "it's" }, { NULL, NULL } }, 12,
          "§2.4: `To allow attribute values to contain both single and double quotes` — the delimiter that did "
          "not open the value is ordinary content inside it" },
        { "<e a='say \"x\"'>", 15, XML_TAG_OK, XML_REF_OK, "e", false, { { "a", "say \"x\"" }, { NULL, NULL } },
          15, "and the same in the other direction" },
        { "<e a=\"\">", 8, XML_TAG_OK, XML_REF_OK, "e", false, { { "a", "" }, { NULL, NULL } }, 8,
          "[10]'s content is zero or more, so the empty value is a value — and the pointer is never null, "
          "because an empty string and no string are different facts" },
        { "<e:f a:b=\"1\"/>", 14, XML_TAG_OK, XML_REF_OK, "e:f", true, { { "a:b", "1" }, { NULL, NULL } }, 14,
          "§2.3's [4] NameStartChar HAS the colon in it — XML 1.0 5e keeps it as a name character and leaves "
          "what it MEANS to Namespaces in XML, so this layer scans a qualified name without deciding one" },
        { "<caf\xC3\xA9 a=\"\xC3\xA9\"/>", 15, XML_TAG_OK, XML_REF_OK, "caf\xC3\xA9", true,
          { { "a", "\xC3\xA9" }, { NULL, NULL } }, 15,
          "a Name and a value are [2] Char runs and not ASCII ones, so the borrowed name and the BUILT value "
          "both carry a two-byte character — the value through §4.3.3's encode, which is the one place this "
          "component turns a code point back into bytes" },

        /* §3.3.3 Attribute-Value Normalization — the four arms of its step 3. */
        { "<e a=\"x&#x9;y\tz\"/>", 18, XML_TAG_OK, XML_REF_OK, "e", true,
          { { "a", "x\ty z" }, { NULL, NULL } }, 18,
          "THE PAIR §3.3.3's NOTE DISTINGUISHES, IN ONE VALUE: `&#x9;` takes step 3's FIRST bullet (`for a "
          "character reference, append the referenced character`) and survives as a #x9, while the literal tab "
          "beside it takes the THIRD (`for a white space character (#x20, #xD, #xA, #x9), append a space "
          "character (#x20)`). A scan with the two arms the other way round produces a five-character value of "
          "the same length that differs in one byte at each end" },
        { "<e a=\"\n\nxyz\"/>", 14, XML_TAG_OK, XML_REF_OK, "e", true, { { "a", "  xyz" }, { NULL, NULL } }, 14,
          "§3.3.3's own printed table, first row, CDATA column: two literal line feeds normalize to `#x20 "
          "#x20` and the rest is unchanged" },
        { "<e a=\n\"&#xd;&#xd;A&#xa;&#xa;B&#xd;&#xa;\"/>", 42, XML_TAG_OK, XML_REF_OK, "e", true,
          { { "a", "\r\rA\n\nB\r\n" }, { NULL, NULL } }, 42,
          "§3.3.3's own printed table, THIRD row, whose two columns agree: `#xD #xD A #xA #xA B #xD #xA`. It "
          "is the row that proves §2.11 End-of-Line Handling is not applied to what a reference produced — a "
          "second §2.11 pass over the built value would collapse that closing `#xD #xA` to one #xA, and "
          "core/xml/xml_char.h says in as many words that its encode does not carry that rule" },
        { "<e a=\"\r\n\"/>", 11, XML_TAG_OK, XML_REF_OK, "e", true, { { "a", " " }, { NULL, NULL } }, 11,
          "and the contrast from the other side: a LITERAL #xD #xA is ONE character by the time the grammar "
          "sees it (§2.11 ran in the reader), so step 3's white-space arm appends ONE space — two bytes in, "
          "one byte out, where the row above is twelve bytes in and two out" },
        { "<e a=\"&lt;&amp;&gt;&apos;&quot;\"/>", 34, XML_TAG_OK, XML_REF_OK, "e", true,
          { { "a", "<&>'\"" }, { NULL, NULL } }, 34,
          "§4.6's five predefined entities, which `All XML processors MUST recognize ... whether they are "
          "declared or not`. The `<` in the RESULT is not [WFC: No < in Attribute Values]: that constraint is "
          "about the replacement TEXT holding one, and §4.6 requires lt to be declared as a character "
          "reference precisely so that it cannot" },
        { "<e a=\"&#38;#60;\"/>", 18, XML_TAG_OK, XML_REF_OK, "e", true, { { "a", "&#60;" }, { NULL, NULL } },
          18,
          "§4.4.2 Included's own example read as a value: the result of a reference is character DATA and is "
          "never re-scanned, so `&#38;` yields an ampersand and the `#60;` after it stays five characters. A "
          "scan that fed its own output back would produce a `<` here" },

        /* The shapes that are not [40]/[44], one row per sentence. */
        { "<e a=\"<\"/>", 10, XML_TAG_ERR_LT_IN_ATTRIBUTE_VALUE, XML_REF_OK, NULL, false, { { NULL, NULL } }, 0,
          "[10] AttValue excludes the left angle bracket from both of its character alternatives, and §2.4 "
          "makes a literal one outside markup a fatal error" },
        { "<e a=\"&foo;\"/>", 14, XML_TAG_ERR_ENTITY_UNDECLARED, XML_REF_OK, NULL, false, { { NULL, NULL } }, 0,
          "THE ROW THAT KEEPS THE EXTERNAL-ENTITY SURFACE CLOSED. §4.1's [WFC: Entity Declared] for a document "
          "with no DTD: the Name MUST match a declaration `except ... amp, lt, gt, apos, quot`. Nothing here "
          "reads §2.8's [28] doctypedecl, so no entity outside those five can resolve and no attribute value "
          "can be built out of a [11] SystemLiteral — the classic external-entity read is unreachable because "
          "there is nothing to widen, and this row is what says so" },
        { "<e a=\"1\" a=\"2\">", 15, XML_TAG_ERR_UNIQUE_ATT_SPEC, XML_REF_OK, NULL, false, { { NULL, NULL } },
          0, "§3.1 [WFC: Unique Att Spec]: `An attribute name MUST NOT appear more than once in the same "
             "start-tag or empty-element tag`" },
        { "<e a=\"1\"b=\"2\">", 14, XML_TAG_ERR_ATTRIBUTE_SEPARATOR, XML_REF_OK, NULL, false,
          { { NULL, NULL } }, 0,
          "[40]'s group is `(S Attribute)*`, so the S inside it is REQUIRED — it is not the `S?` the two "
          "endings share, and its absence is a violation rather than a shape" },
        { "<e a>", 5, XML_TAG_ERR_EQ, XML_REF_OK, NULL, false, { { NULL, NULL } }, 0,
          "[41] Attribute ::= Name Eq AttValue — XML has no attribute with no value, which is where it and "
          "HTML §13.2.5.32 part company" },
        { "<e a=1>", 7, XML_TAG_ERR_ATTVALUE_QUOTE, XML_REF_OK, NULL, false, { { NULL, NULL } }, 0,
          "[10] AttValue is delimited by a matched pair of quotation marks or apostrophes, and an unquoted "
          "value is neither alternative" },
        { "<e a=\"1>", 8, XML_TAG_ERR_ATTVALUE_UNTERMINATED, XML_REF_OK, NULL, false, { { NULL, NULL } }, 0,
          "the entity ends before the value's own delimiter, which is a DIFFERENT mistake from the tag ending "
          "early and sends an author to a different place" },
        { "<e a=\"1\"", 8, XML_TAG_ERR_UNTERMINATED, XML_REF_OK, NULL, false, { { NULL, NULL } }, 0,
          "the entity ends inside the tag, after a complete attribute specification" },
        { "<e", 2, XML_TAG_ERR_UNTERMINATED, XML_REF_OK, NULL, false, { { NULL, NULL } }, 0,
          "and after nothing but the Name" },
        { "<e /", 4, XML_TAG_ERR_UNTERMINATED, XML_REF_OK, NULL, false, { { NULL, NULL } }, 0,
          "a `/` with nothing after it can only have been [44]'s, and the `>` that completes it is not there" },
        { "<>", 2, XML_TAG_ERR_NAME, XML_REF_OK, NULL, false, { { NULL, NULL } }, 0,
          "[40] is `'<' Name`, and `>` is in neither [4] NameStartChar nor [4a] NameChar" },
        { "<e 1=\"x\">", 9, XML_TAG_ERR_ATTRIBUTE_NAME, XML_REF_OK, NULL, false, { { NULL, NULL } }, 0,
          "a digit is [4a] NameChar and NOT [4] NameStartChar, so `1` opens no [5] Name — the element type "
          "and the attribute name are the same production and this is the attribute one" },
        { "<e a=\"&#x0;\"/>", 14, XML_TAG_ERR_REFERENCE, XML_REF_ERR_LEGAL_CHARACTER, NULL, false,
          { { NULL, NULL } }, 0,
          "§4.1's [WFC: Legal Character] — U+0000 is not §2.2's [2] Char. The sentence is the REFERENCE "
          "layer's, so it comes back through the `ref` out-parameter rather than being transcribed into this "
          "component's enum, which is the one place two spellings of one rule could drift apart" },
        { "<e a=\"&#x9\"/>", 13, XML_TAG_ERR_REFERENCE, XML_REF_ERR_UNTERMINATED, NULL, false,
          { { NULL, NULL } }, 0,
          "[66] CharRef closes with a `;` and this one does not — a second sentence of the same layer, which "
          "is why the out-parameter carries a value and not a bool" },
        { "<e a=\"x\001y\"/>", 12, XML_TAG_ERR_CHARACTER, XML_REF_OK, NULL, false, { { NULL, NULL } }, 0,
          "§2.2: U+0001 is below [2] Char's first alternative, so the character layer latches its own fatal "
          "error INSIDE the value — and that is the one answer this scan must not rewind, because restoring a "
          "saved reader would restore the §1.2 latch to OK and un-report it" },
    };
    static const struct { const char *in; size_t n; XmlTagError err; const char *name; size_t after;
                          const char *why; } ET[] = {
        /* [42] ETag ::= '</' Name S? '>' */
        { "</e>", 4, XML_TAG_OK, "e", 4, "[42]'s shortest form" },
        { "</termdef>", 10, XML_TAG_OK, "termdef", 10, "§3.1's own printed example of an end-tag" },
        { "</e >", 5, XML_TAG_OK, "e", 5, "[42]'s `S?` between the Name and the `>`" },
        { "</e>x", 5, XML_TAG_OK, "e", 4, "and the scan stops at the delimiter, leaving [43] content's rest" },
        { "</e", 3, XML_TAG_ERR_UNTERMINATED, NULL, 0, "the entity ends before the tag does" },
        { "</>", 3, XML_TAG_ERR_NAME, NULL, 0, "[42] is `'</' Name` and `>` opens no [5] Name" },
        { "</e a=\"1\">", 10, XML_TAG_ERR_ETAG_ATTRIBUTE, NULL, 0,
          "[42] has no `(S Attribute)*` — an end-tag carries no attribute specifications, and §3.3 says "
          "attribute specifications MUST NOT appear outside start-tags and empty-element tags. It is a "
          "different report from `the entity ends before this tag does`, which would be a false sentence "
          "about this document" },
        { "</e/>", 5, XML_TAG_ERR_ETAG_ATTRIBUTE, NULL, 0,
          "and so is a `/` where the `>` belongs — [42] has no empty-element ending" },
    };
    static const struct { const char *in; bool stag, etag; const char *why; } AT[] = {
        { "<e>", true, false, "a `<` that opens neither an end-tag nor a `<!`/`<?` form is [40]/[44]'s" },
        { "</e>", false, true, "and `</` is [42]'s" },
        { "<!--a-->", false, false, "§2.5's comment is neither" },
        { "<![CDATA[a]]>", false, false, "nor §2.7's CDATA section" },
        { "<?x?>", false, false, "nor §2.6's processing instruction" },
        { "<?xml version=\"1.0\"?>", false, false, "nor §2.8's [23] XMLDecl, which opens with the same two" },
        { "<!DOCTYPE e>", false, false,
          "nor §2.8's [28] doctypedecl — which in [43] content is a construct the grammar has no place for, "
          "and the peek saying so is what lets a content walk report that rather than scan a tag" },
        { "<1>", true, false,
          "THE PEEK ROUTES AND THE SCAN DECIDES: a `<` followed by something that is no [5] Name still answers "
          "true here, so XML_TAG_ERR_NAME is a sentence about the document rather than a shape the caller had "
          "to recognise before it asked" },
        { "<", true, false, "and a `<` at the very end of the entity is left to the scan for the same reason" },
        { "a", false, false, "character data stands at no tag" },
        { "", false, false, "and an entity that has ended stands at no construct at all" },
    };
    static const XmlTagError ALL[] = {
        XML_TAG_OK, XML_TAG_ERR_NAME, XML_TAG_ERR_ATTRIBUTE_SEPARATOR, XML_TAG_ERR_ATTRIBUTE_NAME,
        XML_TAG_ERR_EQ, XML_TAG_ERR_ATTVALUE_QUOTE, XML_TAG_ERR_ATTVALUE_UNTERMINATED,
        XML_TAG_ERR_LT_IN_ATTRIBUTE_VALUE, XML_TAG_ERR_UNIQUE_ATT_SPEC, XML_TAG_ERR_ENTITY_UNDECLARED,
        XML_TAG_ERR_UNTERMINATED, XML_TAG_ERR_ETAG_ATTRIBUTE, XML_TAG_ERR_REFERENCE, XML_TAG_ERR_CHARACTER
    };
    size_t i, a, b;

    for (i = 0; i < sizeof(ST) / sizeof(ST[0]); i++) {
        XmlCharReader r, start;
        XmlTag got;
        XmlRefError ref = XML_REF_ERR_NOT_A_REFERENCE;   /* a value no row expects, so a write is visible */
        XmlTagError e;
        size_t k;

        /* THE DECLARED LENGTH IS MACHINE-CHECKED AGAINST THE LITERAL — every row is NUL-free, and a row whose
           count is one out would silently test a different entity than the one its `why` describes. */
        CHECK(ST[i].n == strlen(ST[i].in), "a start-tag row's declared byte length is not its literal's");
        xml_char_reader_init(&r, ST[i].in, ST[i].n);
        start = r;
        CHECK(xml_tag_at_stag(&r), "a start-tag row does not stand where xml_tag_at_stag is true");
        memset(&got, 0, sizeof got);
        e = xml_tag_scan_stag(&r, &got, &ref);
        CHECK(e == ST[i].err, ST[i].why);
        /* `*ref` IS WRITTEN ALWAYS, which is a positive statement that §4.1's layer found nothing to report
           and not a field a caller has to default past. */
        CHECK(ref == ST[i].ref, ST[i].why);
        if (e == XML_TAG_OK) {
            CHECK(got.name != NULL && got.name_len == strlen(ST[i].name)
                      && memcmp(got.name, ST[i].name, got.name_len) == 0, ST[i].why);
            CHECK(got.empty == ST[i].empty, ST[i].why);
            CHECK((size_t)(r.p - r.start) == ST[i].after, ST[i].why);
            CHECK(r.fatal == XML_CHAR_OK, "a successful start-tag scan left the reader's §1.2 latch set");
            /* The element type BORROWS the entity; the values do not, and both halves are asserted because
               either one becoming the other is a defect the header forbids by name. */
            CHECK(got.name > ST[i].in && got.name + got.name_len <= ST[i].in + ST[i].n,
                  "a tag's element type does not point inside the entity it was scanned from — it is a "
                  "borrowed slice and not a copy");
            for (k = 0; k < XML_TAG_FIXTURE_ATTS && ST[i].att[k][0] != NULL; k++) ;
            CHECK(got.att_n == k, ST[i].why);
            /* A tag with no attributes has NO ARRAY — a positive statement, not a hole a caller iterates. */
            CHECK((got.atts == NULL) == (got.att_n == 0),
                  "a scanned tag's attribute array and its attribute count disagree about whether there are "
                  "any attributes");
            for (k = 0; k < got.att_n; k++) {
                size_t vlen = strlen(ST[i].att[k][1]);

                CHECK(got.atts[k].name_len == strlen(ST[i].att[k][0])
                          && memcmp(got.atts[k].name, ST[i].att[k][0], got.atts[k].name_len) == 0, ST[i].why);
                CHECK(got.atts[k].value != NULL && got.atts[k].value_len == vlen
                          && memcmp(got.atts[k].value, ST[i].att[k][1], vlen) == 0, ST[i].why);
                CHECK(got.atts[k].name >= ST[i].in && got.atts[k].name + got.atts[k].name_len
                          <= ST[i].in + ST[i].n,
                      "an attribute name does not point inside the entity it was scanned from");
                CHECK(got.atts[k].value < ST[i].in || got.atts[k].value >= ST[i].in + ST[i].n,
                      "an attribute value points INTO the entity — §3.3.3 PRODUCES text rather than selecting "
                      "a slice of it (`&lt;` is four characters of the entity and one of the value), so a "
                      "borrowed value would be a different string than the standard's answer");
                CHECK(got.atts[k].value[got.atts[k].value_len] == '\0'
                          && memchr(got.atts[k].value, '\0', got.atts[k].value_len) == NULL,
                      "an attribute value is not NUL-terminated or holds an interior NUL — U+0000 is not "
                      "§2.2's [2] Char, so the terminator is unambiguous and that is a fact to assert rather "
                      "than assume");
            }
            xml_tag_free(&got);
            /* The header promises a second free is a no-op and that a record no scan ever filled may be
               freed, which is what makes an error path's cleanup unconditional. */
            xml_tag_free(&got);
            CHECK(got.atts == NULL && got.att_n == 0 && got.name == NULL,
                  "xml_tag_free left a record a second free would act on");
        } else {
            CHECK(strcmp(xml_tag_error_message(e), xml_tag_error_message(XML_TAG_OK)) != 0, ST[i].why);
            if (r.fatal != XML_CHAR_OK) {
                /* THE ONE ANSWER THAT DOES NOT REWIND, and the carve-out is keyed on the LATCH rather than on
                   the error value — §4.1's layer sets the same latch and this component reports THAT as
                   XML_TAG_ERR_REFERENCE, so a guard written over the enum would rewind past a fatal error. */
                CHECK(e == XML_TAG_ERR_CHARACTER || e == XML_TAG_ERR_REFERENCE,
                      "a start-tag scan left the character layer's §1.2 latch set while reporting a failure "
                      "that is neither its own nor the reference layer's");
                CHECK(r.p != start.p, ST[i].why);
            } else {
                CHECK(r.p == start.p && r.line == start.line && r.column == start.column
                          && r.fatal == start.fatal,
                      "a start-tag scan that reported a §3.1 error did not restore the reader it was handed — "
                      "a caller reporting the mistake would quote a position inside the failed construct, and "
                      "a caller that recovered would resume in the middle of one");
            }
        }
    }

    for (i = 0; i < sizeof(ET) / sizeof(ET[0]); i++) {
        XmlCharReader r, start;
        const char *name = NULL;
        size_t name_len = 0;
        XmlTagError e;

        CHECK(ET[i].n == strlen(ET[i].in), "an end-tag row's declared byte length is not its literal's");
        xml_char_reader_init(&r, ET[i].in, ET[i].n);
        start = r;
        CHECK(xml_tag_at_etag(&r), "an end-tag row does not stand where xml_tag_at_etag is true");
        e = xml_tag_scan_etag(&r, &name, &name_len);
        CHECK(e == ET[i].err, ET[i].why);
        if (e == XML_TAG_OK) {
            CHECK(name != NULL && name_len == strlen(ET[i].name)
                      && memcmp(name, ET[i].name, name_len) == 0, ET[i].why);
            CHECK((size_t)(r.p - r.start) == ET[i].after, ET[i].why);
            CHECK(r.fatal == XML_CHAR_OK, "a successful end-tag scan left the reader's §1.2 latch set");
            CHECK(name > ET[i].in && name + name_len <= ET[i].in + ET[i].n,
                  "an end-tag's element type does not point inside the entity it was scanned from");
        } else {
            CHECK(strcmp(xml_tag_error_message(e), xml_tag_error_message(XML_TAG_OK)) != 0, ET[i].why);
            CHECK(r.p == start.p && r.line == start.line && r.column == start.column
                      && r.fatal == start.fatal,
                  "an end-tag scan that reported a §3.1 error did not restore the reader it was handed");
        }
    }

    for (i = 0; i < sizeof(AT) / sizeof(AT[0]); i++) {
        XmlCharReader r;

        xml_char_reader_init(&r, AT[i].in, strlen(AT[i].in));
        CHECK(xml_tag_at_stag(&r) == AT[i].stag, AT[i].why);
        CHECK(xml_tag_at_etag(&r) == AT[i].etag, AT[i].why);
        /* THE TWO PEEKS ARE MUTUALLY EXCLUSIVE, which is what makes a [43] content walk's routing total
           rather than ordered: `</` is [42]'s and every other `<` that is not a `<!`/`<?` form is [40]/[44]'s,
           so no reader can stand at both and a walk that asked them in the other order would answer the same. */
        CHECK(!(xml_tag_at_stag(&r) && xml_tag_at_etag(&r)), AT[i].why);
    }

    /* ONE MESSAGE PER SENTENCE — a report that merged two would send an author to the wrong one, which is
       core/xml/xml_char.c's argument for its own two and this component's for its thirteen. */
    for (a = 0; a < sizeof(ALL) / sizeof(ALL[0]); a++)
        for (b = a + 1; b < sizeof(ALL) / sizeof(ALL[0]); b++)
            CHECK(strcmp(xml_tag_error_message(ALL[a]), xml_tag_error_message(ALL[b])) != 0,
                  "two XML tag errors share one message, so a `parsererror` would name the wrong sentence of "
                  "§3.1 for one of them");

    /* A TAG SCANNED AGAIN FROM A READER RESTORED OUT OF A COPY MUST PRODUCE THE SAME TAG. Peeking and parking
       ARE that copy (core/xml/xml_char.h: the reader is a POD position), so a start-tag that cannot be
       re-scanned from a saved reader is one a forked arm cannot re-enter and a suspended flow cannot resume
       inside — and it is the ONE construct here that allocates, so a second scan is also where a value the
       first scan owned would be handed out twice. */
    {
        static const char SRC[] = "<e a=\"x&#x9;y\tz\"/>";
        XmlCharReader r, saved;
        XmlTag first, again;
        XmlRefError ref = XML_REF_OK;

        xml_char_reader_init(&r, SRC, sizeof SRC - 1);
        saved = r;
        memset(&first, 0, sizeof first);
        memset(&again, 0, sizeof again);
        CHECK(xml_tag_scan_stag(&r, &first, &ref) == XML_TAG_OK && first.att_n == 1, "the first scan");
        r = saved;
        CHECK(xml_tag_scan_stag(&r, &again, &ref) == XML_TAG_OK && again.att_n == 1, "and the second");
        CHECK(again.atts[0].value != first.atts[0].value,
              "two scans of one start-tag handed back the SAME value pointer — §3.3.3's value is OWNED, so "
              "sharing it would make the second xml_tag_free a double free");
        CHECK(again.atts[0].value_len == first.atts[0].value_len
                  && memcmp(again.atts[0].value, first.atts[0].value, again.atts[0].value_len) == 0,
              "a start-tag re-scanned from a reader restored out of a copy produced a different value — "
              "peeking and parking ARE that copy, so a parse that cannot rewind across a tag can neither fork "
              "an arm nor suspend inside one");
        xml_tag_free(&first);
        xml_tag_free(&again);
    }
#undef XML_TAG_FIXTURE_ATTS
}

TF_SELFTEST(xml_tag_selftest);
