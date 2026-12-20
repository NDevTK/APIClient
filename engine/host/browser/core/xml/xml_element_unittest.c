#include "core/xml/xml_element.h"

#include "check.h"
#include "test_forced_selftest.h"
#include "core/xml/xml_markup_unittest.h"

/* XML 1.0 (Fifth Edition) §3 Logical Structures' [39] `element` over §3.1's [43] `content` —
 * core/xml/xml_element.h, the element stack and the one place [WFC: Element Type Match] is decided.
 *
 * THE FIXTURE COMPARES AN ITEM STREAM AND NOT A TREE, because the walk builds no tree — so the rows that carry
 * it are the ones where two DIFFERENT documents must produce the SAME stream, and the ones where a stream must
 * have MORE items than a tree would have nodes.
 *   `<a/>` and `<a></a>` are the first: XML §3.1 "Start-Tags, End-Tags, and Empty-Element Tags" says "The
 * representation of an empty element is either a start-tag
 * immediately followed by an end-tag, or an empty-element tag", so [44]'s single construct reports a START and
 * then an END, and the two documents are byte-for-byte the same stream. A walk that reported [44] as one item
 * would push the difference into every consumer, which is exactly the sentence core/xml/xml_tag.h says belongs
 * to whoever holds the stack.
 *   `x&amp;y` is the second: THREE items, because [43] writes `CharData` and `Reference` as different
 * alternatives. One Text node holding `x&y` is what the DOM's own rule about adjacent text makes of them, and
 * a walk that merged them here would be answering the consumer's question with the producer's information.
 *
 * THE `]]>` ROWS ARE THE ONES A SCANNER WRITTEN FROM THE PRODUCTION'S FIRST HALF GETS WRONG. [14] `CharData
 * ::= [^<&]* - ([^<&]* ']]>' [^<&]*)` is a SUBTRACTION, so `]]>` in content is not a run that stops early —
 * it is a document that does not match [43] at all, and §2.4 says the `>` "MUST, for compatibility, be escaped
 * using either &gt; or a character reference when it appears in the string ]]> in content, when that string is
 * not marking the end of a CDATA section". `]]` alone and `a]b` are the contrast that makes the rule about the
 * three-character string rather than about the bracket.
 *
 * AND THE ROUTING ROWS ARE THE ONES THAT PROVE THE FIVE PEEKS COVER [43]. `<!DOCTYPE` inside content is
 * XML_ELEMENT_ERR_CONTENT and not a construct skipped to reach the element — §2.8 puts [28] doctypedecl in
 * [22] prolog, before the first element. `<?xml v?>` inside content is §2.6's reserved-target error, which is
 * core/xml/xml_markup.h's stated answer for anywhere [23] XMLDecl is not permitted. A `&foo;` is [WFC: Entity
 * Declared] rather than a resolved entity, which is the same closed external-entity surface xml_tag_selftest
 * checks from the attribute-value side: nothing in this build reads a DTD, so no entity outside §4.6's five
 * resolves in EITHER position. */
static void xml_element_selftest(void)
{
    /* ONE EXPECTED ITEM. `s` is the element type for the two element kinds, the BORROWED run for the three
       text kinds, [17]'s PITarget for a processing instruction, and NULL for a reference — whose whole payload
       is the character §4.1 resolved it to. `nat` is meaningful for a start alone; the attribute LIST is
       xml_tag_selftest's contract and is not restated here. */
    typedef struct { XmlContentKind kind; const char *s; size_t nat; uint32_t cp; } XmlItemExp;
    static const XmlItemExp E_EMPTY[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_TEXT[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_CHARDATA, "hi", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    /* A DOCUMENT WITH THE SAME SHAPE AS E_TEXT AND DIFFERENT BYTES GETS ITS OWN ARRAY. Sharing one is the
       ASSERTION only where the two streams being identical is the thing under test — E_EMPTY below is shared
       by `<a/>` and `<a></a>` precisely because §3.1 makes them one element written two ways. Sharing it
       anywhere else is an accident that tests the wrong document, and this row is where that happened: it
       reused E_TEXT and asserted this document's `x` against that document's `hi`. */
    static const XmlItemExp E_STOPS[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_CHARDATA, "x", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_ATTS[] = {
        { XML_CONTENT_ELEMENT_START, "a", 2, 0 }, { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_NEST[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_ELEMENT_START, "b", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "b", 0, 0 },   { XML_CONTENT_ELEMENT_START, "c", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "c", 0, 0 },   { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_DEEP[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_ELEMENT_START, "b", 0, 0 },
        { XML_CONTENT_ELEMENT_START, "c", 0, 0 }, { XML_CONTENT_ELEMENT_END, "c", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "b", 0, 0 },   { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_MIXED[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_CHARDATA, "x", 0, 0 },
        { XML_CONTENT_ELEMENT_START, "b", 0, 0 }, { XML_CONTENT_CHARDATA, "y", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "b", 0, 0 },   { XML_CONTENT_CHARDATA, "z", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_REF[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_REFERENCE, NULL, 0, 0x26 },
        { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_SPLIT[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_CHARDATA, "x", 0, 0 },
        { XML_CONTENT_REFERENCE, NULL, 0, 0x26 }, { XML_CONTENT_CHARDATA, "y", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_TAB[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_REFERENCE, NULL, 0, 0x09 },
        { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_COMMENT[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_COMMENT, "c", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_PI[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_PI, "t", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_STYLESHEET[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_PI, "xml-stylesheet", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_CDATA[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_CDSECT, "<b>&amp;", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_BRACKETS[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_CHARDATA, "]]", 0, 0 },
        { XML_CONTENT_REFERENCE, NULL, 0, 0x3E }, { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_BRACKET2[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_CHARDATA, "a]b]]", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_EOL[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_CHARDATA, "x\r\ny", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "a", 0, 0 } };
    static const XmlItemExp E_ONE[] = { { XML_CONTENT_ELEMENT_START, "a", 0, 0 } };
    static const XmlItemExp E_CHILD[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_ELEMENT_START, "b", 0, 0 },
        { XML_CONTENT_ELEMENT_END, "b", 0, 0 } };
    static const XmlItemExp E_TWO[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0, 0 }, { XML_CONTENT_ELEMENT_START, "b", 0, 0 } };
    static const XmlItemExp E_NONE[] = { { XML_CONTENT_ELEMENT_START, "a", 0, 0 } };

    static const struct { const char *in; const XmlItemExp *exp; size_t n_exp; size_t after;
                          XmlElementError err; XmlTagError tag; XmlMarkupError markup; XmlRefError ref;
                          const char *why; } DOC[] = {
        { "<a/>", E_EMPTY, 2, 4, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "[44] EmptyElemTag is ONE construct and TWO items — §3.1 makes the empty-element tag a representation "
          "of the same element a start-tag and an end-tag represent, and the second item is the one that "
          "consumes nothing because the first consumed the whole tag" },
        { "<a></a>", E_EMPTY, 2, 7, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "AND THE OTHER SPELLING PRODUCES THE IDENTICAL STREAM, which is the whole point of [39] owning the "
          "pair: a consumer pushes on the start and pops on the end and never learns which of §3.1's two "
          "representations the author wrote" },
        { "<a i=\"1\" j=\"2\"/>", E_ATTS, 2, 16, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "the start item carries §3.1's whole tag, attribute list and all — the LIST is core/xml/xml_tag.h's "
          "contract and is not re-checked here, but that it arrives at all is this component's" },
        { "<a>hi</a>", E_TEXT, 3, 9, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "[43]'s `CharData?` in its first position" },
        { "<a><b/><c></c></a>", E_NEST, 6, 18, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "[43] contains [39], so two siblings are two push/pop pairs inside one" },
        { "<a><b><c/></b></a>", E_DEEP, 6, 18, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "and nesting is the HEAP stack rather than C recursion — the same three C frames at depth three and "
          "at the depth a page's own markup chooses, which is §C-stack's rule and not a style" },
        { "<a>x<b>y</b>z</a>", E_MIXED, 7, 17, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "[43]'s `CharData? ((element | …) CharData?)*` in full: a run before the child, one inside it and "
          "one after" },
        { "<a>&amp;</a>", E_REF, 3, 12, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "§4.6's predefined entity resolves to its character and the item carries that character, not the "
          "five bytes the entity was written with" },
        { "<a>x&amp;y</a>", E_SPLIT, 5, 14, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "THREE items and not one: [43] lists `CharData` and `Reference` as different alternatives, and the "
          "single Text node holding `x&y` is what the DOM's rule about adjacent text makes of them — a walk "
          "that merged them would have to allocate to answer a question its consumer answers for free" },
        { "<a>&#x9;</a>", E_TAB, 3, 12, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "a [66] CharRef in CONTENT is the character it names and nothing else — §3.3.3's white-space rule is "
          "written over [10] AttValue and has no counterpart here, so the contrast that fixture draws does not "
          "exist in this position" },
        { "<a><!--c--></a>", E_COMMENT, 3, 15, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "§2.5's comment is one of [43]'s five alternatives and its body is a borrowed run" },
        { "<a><?t d?></a>", E_PI, 3, 14, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "and so is §2.6's processing instruction, whose target and data are the two halves a DOM "
          "ProcessingInstruction node is built from" },
        { "<a><?xml-stylesheet h=\"x\"?></a>", E_STYLESHEET, 3, 31, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK,
          XML_REF_OK,
          "the single most common processing instruction on the web, and [17] subtracts only the "
          "THREE-character spellings of `xml` — a routing that treated every `<?xml` prefix as a declaration "
          "would reject it" },
        { "<a><![CDATA[<b>&amp;]]></a>", E_CDATA, 3, 27, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "§2.7: inside a CDATA section `only the CDEnd string is recognized as markup`, so the `<b>` is "
          "character data and the `&amp;` is five characters — the routing hands the whole run to §2.7's scan "
          "and never to §4.1's" },
        { "<a>]]&gt;</a>", E_BRACKETS, 4, 13, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "§2.4's own remedy: the `>` escaped as `&gt;` makes the same three characters legal, and the run "
          "before it ends at the `&` with two brackets in it" },
        { "<a>a]b]]</a>", E_BRACKET2, 3, 12, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "[14]'s subtraction is about the three-character STRING and not about the bracket, so a `]` and a "
          "trailing `]]` are ordinary character data" },
        { "<a>x\r\ny</a>", E_EOL, 3, 11, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "THE RUN IS BYTES AND THE PRODUCTION MATCHED CHARACTERS. §2.11 End-of-Line Handling makes `x #xD #xA "
          "y` three characters and the borrowed slice four bytes — a consumer that memcpy'd it into a Text "
          "node would ship a carriage return the parser had already removed, which is why the slice is read "
          "back through core/xml/xml_char.h's own spelling of §2.11 on every row here" },
        { "<a>x</a>trailing", E_STOPS, 3, 8, XML_ELEMENT_OK, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "the walk stops the moment its stack empties, leaving [1] document's own `Misc*` for whoever walks "
          "that production" },

        /* The shapes that are not [39]/[43], one row per sentence. */
        { "<a></b>", E_ONE, 1, 0, XML_ELEMENT_ERR_ELEMENT_TYPE_MATCH, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "§3 [WFC: Element Type Match]. The end-tag is a well-formed [42] — core/xml/xml_tag.h scans it "
          "without complaint — so this constraint is decided by the STACK and by nothing else, which is why it "
          "is written on [39] in §3 and not on [42] in §3.1" },
        { "<a><b></a>", E_TWO, 2, 0, XML_ELEMENT_ERR_ELEMENT_TYPE_MATCH, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "and it is the INNERMOST open element the end-tag must match, not any element still open — HTML "
          "§13.2.6.3's `generate implied end tags` closes elements that XML does not" },
        { "<a>", E_ONE, 1, 0, XML_ELEMENT_ERR_UNCLOSED, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "[39] needs the [42] ETag its [40] STag opened, and the entity ended first" },
        { "<a><b/>", E_CHILD, 3, 0, XML_ELEMENT_ERR_UNCLOSED, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "and a completed child does not close its parent" },
        { "<a>]]></a>", E_ONE, 1, 0, XML_ELEMENT_ERR_CDATA_SECTION_CLOSE, XML_TAG_OK, XML_MARKUP_OK,
          XML_REF_OK,
          "[14] CharData SUBTRACTS `]]>` from its own run, so this is a document that does not match [43] "
          "rather than a run that stops early — and the report names the character data, which is the "
          "construct, rather than a position inside it" },
        { "<a><!DOCTYPE b></a>", E_ONE, 1, 0, XML_ELEMENT_ERR_CONTENT, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "§2.8: `The document type declaration MUST appear before the first element in the document`, and "
          "[43] has no alternative it could match — a routing that skipped it to reach the element would be "
          "reading a construct this build must not read at all" },
        { "<a><!x></a>", E_ONE, 1, 0, XML_ELEMENT_ERR_CONTENT, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "and the same for any other `<!` form, which is the arm the four peeks leave behind" },
        { "<a>&foo;</a>", E_ONE, 1, 0, XML_ELEMENT_ERR_ENTITY_UNDECLARED, XML_TAG_OK, XML_MARKUP_OK,
          XML_REF_OK,
          "§4.1 [WFC: Entity Declared] IN CONTENT, decided here and separately in core/xml/xml_tag.c for a "
          "value — §4.4's table gives `Reference in Content` and `Reference in Attribute Value` different "
          "rows and §4.4.4 Forbidden's third bullet makes an EXTERNAL entity fatal in a value while content "
          "includes it, so one site cannot answer for both. With no DTD read, neither site resolves anything "
          "outside §4.6's five and there is no path from markup to a fetch" },
        { "<a>&#x0;</a>", E_ONE, 1, 0, XML_ELEMENT_ERR_REFERENCE, XML_TAG_OK, XML_MARKUP_OK,
          XML_REF_ERR_LEGAL_CHARACTER,
          "§4.1's [WFC: Legal Character] comes back through the detail rather than being transcribed into this "
          "component's enum" },
        { "<a b></a>", E_NONE, 0, 0, XML_ELEMENT_ERR_TAG, XML_TAG_ERR_EQ, XML_MARKUP_OK, XML_REF_OK,
          "§3.1's layer reported it, on the very first item, and the detail names which of its sentences" },
        { "<a></a b>", E_ONE, 1, 0, XML_ELEMENT_ERR_TAG, XML_TAG_ERR_ETAG_ATTRIBUTE, XML_MARKUP_OK, XML_REF_OK,
          "and an end-tag's own sentence arrives the same way — [WFC: Element Type Match] is never reached, "
          "because there is no Name to match against yet" },
        { "<a><!--x</a>", E_ONE, 1, 0, XML_ELEMENT_ERR_MARKUP, XML_TAG_OK,
          XML_MARKUP_ERR_UNTERMINATED_COMMENT, XML_REF_OK,
          "§2.5's layer reported it: a comment ends at `-->` and nowhere else, so the `</a>` inside one is "
          "comment content" },
        { "<a><?xml v?></a>", E_ONE, 1, 0, XML_ELEMENT_ERR_MARKUP, XML_TAG_OK,
          XML_MARKUP_ERR_PI_TARGET_RESERVED, XML_REF_OK,
          "a `<?xml` in CONTENT is [17]'s reserved target, which core/xml/xml_markup.h states is the correct "
          "report anywhere §2.8's [23] XMLDecl is not permitted — and [22] prolog is the only place it is" },
        { "<a>x\001y</a>", E_ONE, 1, 0, XML_ELEMENT_ERR_CHARACTER, XML_TAG_OK, XML_MARKUP_OK, XML_REF_OK,
          "§2.2: U+0001 is below [2] Char's first alternative, so the character layer latches its own fatal "
          "error inside the run — and THAT answer must not be rewound, because restoring a saved reader would "
          "restore the §1.2 latch to OK and un-report it" },
    };
    static const XmlElementError ALL[] = {
        XML_ELEMENT_OK, XML_ELEMENT_ERR_ELEMENT_TYPE_MATCH, XML_ELEMENT_ERR_UNCLOSED,
        XML_ELEMENT_ERR_CDATA_SECTION_CLOSE, XML_ELEMENT_ERR_CONTENT, XML_ELEMENT_ERR_ENTITY_UNDECLARED,
        XML_ELEMENT_ERR_TAG, XML_ELEMENT_ERR_MARKUP, XML_ELEMENT_ERR_REFERENCE, XML_ELEMENT_ERR_CHARACTER
    };
    size_t i, a, b;

    for (i = 0; i < sizeof(DOC) / sizeof(DOC[0]); i++) {
        XmlElementWalk *w = xml_element_walk_create();
        XmlCharReader r, before;
        size_t n = 0, len = strlen(DOC[i].in);
        XmlElementError e = XML_ELEMENT_OK;

        CHECK(xml_element_depth(w) == 0, "a fresh XML element walk has an open element");
        xml_char_reader_init(&r, DOC[i].in, len);
        for (;;) {
            XmlContentItem it;
            XmlElementDetail d;

            before = r;
            memset(&it, 0, sizeof it);
            e = xml_element_next(w, &r, &it, &d);
            if (e != XML_ELEMENT_OK) break;
            /* EVERY LAYER ANSWERS OK ON A SUCCESSFUL ITEM, which is a positive statement and not a field a
               consumer defaults past. */
            CHECK(d.tag == XML_TAG_OK && d.markup == XML_MARKUP_OK && d.ref == XML_REF_OK,
                  "a successful XML content item carries a layer's error report");
            CHECK(n < DOC[i].n_exp, DOC[i].why);
            CHECK(it.kind == DOC[i].exp[n].kind, DOC[i].why);
            switch (it.kind) {
            case XML_CONTENT_ELEMENT_START:
                CHECK(it.tag.name_len == strlen(DOC[i].exp[n].s)
                          && memcmp(it.tag.name, DOC[i].exp[n].s, it.tag.name_len) == 0, DOC[i].why);
                CHECK(it.tag.att_n == DOC[i].exp[n].nat, DOC[i].why);
                break;
            case XML_CONTENT_ELEMENT_END:
                CHECK(it.name_len == strlen(DOC[i].exp[n].s)
                          && memcmp(it.name, DOC[i].exp[n].s, it.name_len) == 0, DOC[i].why);
                break;
            case XML_CONTENT_CHARDATA:
            case XML_CONTENT_CDSECT:
            case XML_CONTENT_COMMENT:
                CHECK(it.text.raw_len == strlen(DOC[i].exp[n].s)
                          && memcmp(it.text.raw, DOC[i].exp[n].s, it.text.raw_len) == 0, DOC[i].why);
                /* The run is BORROWED from the entity and is not §2.11-normalized — the same contract every
                   content run in this family carries, held to core/xml/xml_char.h's own spelling of §2.11. */
                CHECK(it.text.raw > DOC[i].in && it.text.raw + it.text.raw_len <= DOC[i].in + len,
                      "a content run does not point inside the entity it was scanned from");
                xml_markup_text_selftest(&it.text, DOC[i].why);
                break;
            case XML_CONTENT_PI:
                CHECK(it.pi.target_len == strlen(DOC[i].exp[n].s)
                          && memcmp(it.pi.target, DOC[i].exp[n].s, it.pi.target_len) == 0, DOC[i].why);
                break;
            case XML_CONTENT_REFERENCE:
                CHECK(it.ref.cp == DOC[i].exp[n].cp, DOC[i].why);
                CHECK(it.ref.kind != XML_REF_ENTITY, DOC[i].why);
                break;
            case XML_CONTENT_DOCTYPE:
                CHECK_FAIL("§2.8's [28] doctypedecl came out of the [39] element walk — [28] stands in [22] "
                           "prolog, before the first element, and [43] content has no alternative it could "
                           "match, so only core/xml/xml_document.h may produce one");
            }
            n++;
            if (xml_element_depth(w) == 0) break;
        }
        CHECK(e == DOC[i].err, DOC[i].why);
        CHECK(n == DOC[i].n_exp, DOC[i].why);
        if (e == XML_ELEMENT_OK) {
            CHECK(xml_element_depth(w) == 0,
                  "an XML element walk answered its last item with elements still open — the stack emptying "
                  "IS the end of [39], so the two cannot disagree");
            CHECK((size_t)(r.p - r.start) == DOC[i].after, DOC[i].why);
            CHECK(r.fatal == XML_CHAR_OK, "a completed XML element walk left the reader's §1.2 latch set");
        } else {
            CHECK(strcmp(xml_element_error_message(e), xml_element_error_message(XML_ELEMENT_OK)) != 0,
                  DOC[i].why);
            if (r.fatal != XML_CHAR_OK) {
                /* THE ONE ANSWER THAT DOES NOT REWIND, and the LATCH is what says so rather than the cursor.
                   core/xml/xml_char.h does not advance on a fatal error — that is what makes line/column name
                   the offending character — so a failing call can legitimately end where it began, and a
                   check for a moved cursor would be testing the wrong thing. What must be true is that the
                   §1.2 latch SURVIVED: restoring a saved reader would put it back to XML_CHAR_OK and
                   un-report the error the character layer just detected. */
                CHECK(r.p >= before.p, DOC[i].why);
            } else {
                /* THE STRUCTURAL PROMISE, whose unit is the ITEM: a failed call leaves the reader at the
                   failing construct's first byte, which is the position a `parsererror` has to quote. */
                CHECK(r.p == before.p && r.line == before.line && r.column == before.column
                          && r.fatal == before.fatal,
                      "an XML content scan that reported an error did not restore the reader it was handed — a "
                      "caller reporting the mistake would quote a position inside the failed construct");
            }
        }
        /* THE TEARDOWN IS THE FIXTURE'S OWN STATEMENT ABOUT WHICH ROW THIS WAS, and the two entries are
           exercised by the SAME table because the table already holds both shapes — the OK rows broke out of
           the loop at depth 0, and every error row above stopped somewhere inside [39] element. A fixture
           that sent both through one entry would be the caller reading the operation off the object, which is
           the defect core/xml/xml_element.c's destroy assertion names. */
        if (e == XML_ELEMENT_OK) xml_element_walk_destroy(w);
        else                     xml_element_walk_abandon(w);
    }

    /* THE DETAIL IS CHECKED ON A SECOND PASS so that the loop above can stop at the first item that fails,
       which is where the layers' answers are. */
    for (i = 0; i < sizeof(DOC) / sizeof(DOC[0]); i++) {
        XmlElementWalk *w = xml_element_walk_create();
        XmlCharReader r;
        XmlContentItem it;
        XmlElementDetail d;
        XmlElementError e;

        xml_char_reader_init(&r, DOC[i].in, strlen(DOC[i].in));
        do {
            memset(&it, 0, sizeof it);
            e = xml_element_next(w, &r, &it, &d);
        } while (e == XML_ELEMENT_OK && xml_element_depth(w) > 0);
        CHECK(d.tag == DOC[i].tag && d.markup == DOC[i].markup && d.ref == DOC[i].ref, DOC[i].why);
        if (e == XML_ELEMENT_OK) xml_element_walk_destroy(w);
        else                     xml_element_walk_abandon(w);
    }

    /* ONE MESSAGE PER SENTENCE — a report that merged two would send an author to the wrong one. */
    for (a = 0; a < sizeof(ALL) / sizeof(ALL[0]); a++)
        for (b = a + 1; b < sizeof(ALL) / sizeof(ALL[0]); b++)
            CHECK(strcmp(xml_element_error_message(ALL[a]), xml_element_error_message(ALL[b])) != 0,
                  "two XML content errors share one message, so a `parsererror` would name the wrong sentence "
                  "for one of them");

    /* A WALK RESUMED FROM A READER RESTORED OUT OF A COPY MUST PRODUCE THE SAME REST OF THE STREAM. The reader
       is the POD position core/xml/xml_char.h documents, so a copy is both the peek and the park — and the
       element STACK is the state that copy does not carry, which is exactly why the walk asserts its owner
       rather than pretending a byte copy of it would do. Rewinding the reader alone inside one walk is the
       operation a forked arm performs on its own stack, and it must be lossless. */
    {
        static const char SRC[] = "<a><b>x</b></a>";
        XmlElementWalk *w = xml_element_walk_create();
        XmlCharReader r, saved;
        XmlContentItem it;
        XmlElementDetail d;

        xml_char_reader_init(&r, SRC, sizeof SRC - 1);
        CHECK(xml_element_next(w, &r, &it, &d) == XML_ELEMENT_OK
                  && it.kind == XML_CONTENT_ELEMENT_START, "the root's start");
        saved = r;
        CHECK(xml_element_next(w, &r, &it, &d) == XML_ELEMENT_OK
                  && it.kind == XML_CONTENT_ELEMENT_START && xml_element_depth(w) == 2, "the child's start");
        /* The stack now holds two, so re-reading the child's start-tag from the saved reader must be refused
           by nothing and must push a THIRD — this is a rewind of the READER and not of the walk, and the two
           being different things is what the owner assertion is about. */
        r = saved;
        CHECK(xml_element_next(w, &r, &it, &d) == XML_ELEMENT_OK
                  && it.kind == XML_CONTENT_ELEMENT_START && it.tag.name_len == 1
                  && it.tag.name[0] == 'b' && xml_element_depth(w) == 3,
              "a start-tag re-scanned from a reader restored out of a copy produced a different item — peeking "
              "and parking ARE that copy, so a walk that cannot rewind across a construct can neither fork an "
              "arm nor suspend inside one");
        /* Unwind what this probe pushed, so the walk is destroyed the way a completed one is. */
        CHECK(xml_element_next(w, &r, &it, &d) == XML_ELEMENT_OK && it.kind == XML_CONTENT_CHARDATA, "the run");
        CHECK(xml_element_next(w, &r, &it, &d) == XML_ELEMENT_OK
                  && it.kind == XML_CONTENT_ELEMENT_END && xml_element_depth(w) == 2, "the child's end");
        CHECK(xml_element_next(w, &r, &it, &d) == XML_ELEMENT_ERR_ELEMENT_TYPE_MATCH,
              "and the duplicated push is what [WFC: Element Type Match] then reports, which is the "
              "constraint doing its job on a stack this probe deliberately unbalanced");
        /* This probe ends INSIDE [39] by construction — the duplicated push is what [WFC: Element Type Match]
           reported on — so its teardown is an abandonment and says so. */
        xml_element_walk_abandon(w);
    }
}

TF_SELFTEST(xml_element_selftest);
