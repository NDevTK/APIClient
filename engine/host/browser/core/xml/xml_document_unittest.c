#include "core/xml/xml_document.h"

#include "check.h"
#include "test_forced_selftest.h"

/* XML 1.0 (Fifth Edition) §2.1 Well-Formed XML Documents' [1] `document` with §2.8's [22] `prolog` and [27]
 * `Misc` — core/xml/xml_document.h, the whole of what an XML entity is.
 *
 * THE ROWS THAT CARRY IT ARE THE ONES WHERE THE SAME BYTES MEAN DIFFERENT THINGS IN DIFFERENT POSITIONS.
 * `<?xml version="1.0"?>` at offset zero is §2.8's [23] XMLDecl and becomes no node; the same string anywhere
 * else is §2.6's [16] PI whose [17] PITarget is the subtracted `xml`, so it is the reserved-target fatal
 * error — which is why `<a/><?xml v?>` is a row. `<?xml?>` is the boundary from the third side: [23]'s next
 * component begins with a REQUIRED [3] S, so a `<?xml` with none is never a declaration however early it
 * stands, and §2.6 then answers it. And `<?xml-stylesheet ...?>` in the prolog is an ordinary processing
 * instruction, because [17] subtracts only the THREE-character spellings of `xml`.
 *
 * WHAT IS AN ITEM AND WHAT IS MERELY CONSUMED IS THE OTHER HALF. [27]'s `S` outside the document element
 * becomes no node in any tree an XML parser builds, so `  <a/>  ` has exactly the stream `<a/>` has; [27]'s
 * Comment and PI DO become Document children, so they are items on both sides of the root. The declaration is
 * neither: it is asked for by name, and a document with none answers NULL — which is a question this fixture
 * asks on every row, because "there is no declaration" and "nobody has looked yet" would otherwise be the same
 * NULL and the walk asserts they are not.
 *
 * THE `<a/>\001` ROW IS THE ONE A LOOKAHEAD GETS WRONG. After the root closes, the walk reads [1]'s trailing
 * `Misc*` to decide whether the document is over — and reading [3] S goes through §2.2's [2] Char, so it can
 * latch §1.2's fatal error. A lookahead that latched the CALLER's reader would make the element's own close
 * unreportable, discarding a construct the document really contains because of a byte after it. Here the close
 * IS delivered and the next call reports the character where it stands.
 *
 * §2.8's [28] doctypedecl HAS ROWS AND ITS INTERNAL SUBSET STILL CANNOT. The declaration with no `[' … ]'`
 * group is a whole reading of [28] and is scanned end to end, so it is an ordinary item here — and the
 * distinction the rows are for is that it becomes a NODE while [23] does not, which is DOM's doing and not the
 * grammar's. What remains a CHECK_FAIL is [28b] intSubset, and a fixture row for that would be a fixture row
 * for an abort. Two boundaries beside it are checkable and are checked: a `<!` in the prolog that is NOT
 * `<!DOCTYPE` is a document's own mistake (§2.8 puts every markup declaration inside [28]'s intSubset), so
 * `<!ENTITY x "y">` standing loose is XML_DOCUMENT_ERR_PROLOG; and [22] writes `(doctypedecl Misc*)?` with no
 * star, so a SECOND declaration is not a declaration at all and gets the same answer. */
static void xml_document_selftest(void)
{
    typedef struct { XmlContentKind kind; const char *s; uint32_t cp; } XmlDocItemExp;
    static const XmlDocItemExp D_ROOT[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0 }, { XML_CONTENT_ELEMENT_END, "a", 0 } };
    static const XmlDocItemExp D_LEAD[] = {
        { XML_CONTENT_COMMENT, "c", 0 },
        { XML_CONTENT_ELEMENT_START, "a", 0 }, { XML_CONTENT_ELEMENT_END, "a", 0 } };
    static const XmlDocItemExp D_TRAIL[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0 }, { XML_CONTENT_ELEMENT_END, "a", 0 },
        { XML_CONTENT_COMMENT, "c", 0 } };
    static const XmlDocItemExp D_STYLE[] = {
        { XML_CONTENT_PI, "xml-stylesheet", 0 },
        { XML_CONTENT_ELEMENT_START, "a", 0 }, { XML_CONTENT_ELEMENT_END, "a", 0 } };
    static const XmlDocItemExp D_FULL[] = {
        { XML_CONTENT_COMMENT, "c", 0 },
        { XML_CONTENT_ELEMENT_START, "a", 0 }, { XML_CONTENT_CHARDATA, "x", 0 },
        { XML_CONTENT_ELEMENT_END, "a", 0 },
        { XML_CONTENT_PI, "pi", 0 } };
    static const XmlDocItemExp D_NEST[] = {
        { XML_CONTENT_ELEMENT_START, "a", 0 }, { XML_CONTENT_ELEMENT_START, "b", 0 },
        { XML_CONTENT_ELEMENT_END, "b", 0 },   { XML_CONTENT_ELEMENT_END, "a", 0 } };
    static const XmlDocItemExp D_COMMENT[] = { { XML_CONTENT_COMMENT, "c", 0 } };
    static const XmlDocItemExp D_START[] = { { XML_CONTENT_ELEMENT_START, "a", 0 } };
    static const XmlDocItemExp D_DTD[] = {
        { XML_CONTENT_DOCTYPE, "a", 0 },
        { XML_CONTENT_ELEMENT_START, "a", 0 }, { XML_CONTENT_ELEMENT_END, "a", 0 } };
    static const XmlDocItemExp D_DTD_GREET[] = {
        { XML_CONTENT_DOCTYPE, "greeting", 0 },
        { XML_CONTENT_ELEMENT_START, "greeting", 0 }, { XML_CONTENT_CHARDATA, "Hello, world!", 0 },
        { XML_CONTENT_ELEMENT_END, "greeting", 0 } };

    static const struct { const char *in; const XmlDocItemExp *exp; size_t n_exp; XmlDocumentError err;
                          const char *version; const char *encoding; XmlStandalone standalone;
                          XmlDeclError d_decl; XmlMarkupError d_misc; XmlElementError d_element;
                          const char *why; } DOC[] = {
        { "<a/>", D_ROOT, 2, XML_DOCUMENT_OK, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "§2.8's own second printed example, `<greeting>Hello, world!</greeting>`, is a complete document "
          "with no declaration at all — [22] writes `XMLDecl?` and NULL is that absence rather than a record "
          "of defaults nobody wrote" },
        { "<?xml version=\"1.0\"?><a/>", D_ROOT, 2, XML_DOCUMENT_OK, "1.0", NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "§2.8's FIRST printed example, and the declaration is not an item: it is a statement about the "
          "entity and becomes no node, so it is asked for by name" },
        { "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><a/>", D_ROOT, 2, XML_DOCUMENT_OK,
          "1.0", "UTF-8", XML_STANDALONE_YES, XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "[23] with all three components. `standalone='yes'` is the third alternative of §4.1's [WFC: Entity "
          "Declared], so this is the fact that constraint will need the day §2.8's [28] is read" },
        { "<!--c--><a/>", D_LEAD, 3, XML_DOCUMENT_OK, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "[22]'s `Misc*` before the element — a comment there is a Document child and therefore an item" },
        { "<a/><!--c-->", D_TRAIL, 3, XML_DOCUMENT_OK, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "and [1]'s own `Misc*` after it, which is a different production in the same standard and admits "
          "the same three" },
        { "  <a/>  ", D_ROOT, 2, XML_DOCUMENT_OK, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "[27] Misc ::= Comment | PI | S, and the S becomes NOTHING — white space outside the document "
          "element is in no tree an XML parser builds, so this document's stream is the bare `<a/>`'s" },
        { "<?xml-stylesheet h=\"x\"?><a/>", D_STYLE, 3, XML_DOCUMENT_OK, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "THE PROLOG PI THAT IS NOT A DECLARATION, and the most common one on the web. [17] PITarget "
          "subtracts only the three-character spellings of `xml`, so this is an ordinary [16] PI and an "
          "ordinary Document child — a prolog that treated every `<?xml` prefix as [23] would reject it" },
        { "<?xml version=\"1.0\"?><!--c--><a>x</a><?pi d?>", D_FULL, 5, XML_DOCUMENT_OK, "1.0", NULL,
          XML_STANDALONE_ABSENT, XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "[1] document ::= prolog element Misc* end to end: a declaration, a prolog comment, the root with "
          "its content, and a trailing processing instruction" },
        { "<a><b/></a>", D_NEST, 4, XML_DOCUMENT_OK, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "the element in the middle is §3's [39] delegated whole — this walk contributes nothing to what is "
          "inside the root and re-derives none of it" },

        /* The shapes that are not [1], one row per sentence. */
        { "", D_ROOT, 0, XML_DOCUMENT_ERR_NO_ELEMENT, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "§2.1: matching [1] implies \"It contains one or more elements\", so an entity with none matches no "
          "document at all — and an EMPTY entity is a thing this reader answers about rather than the absence "
          "of one" },
        { "   ", D_ROOT, 0, XML_DOCUMENT_ERR_NO_ELEMENT, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "and [27]'s `S` does not make one — the prolog may be all white space and the element is still "
          "required" },
        { "<!--c-->", D_COMMENT, 1, XML_DOCUMENT_ERR_NO_ELEMENT, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "nor does a prolog `Misc*` that ran to the end of the entity — the comment IS delivered first, "
          "because it is a construct the document really contains" },
        { "x<a/>", D_ROOT, 0, XML_DOCUMENT_ERR_PROLOG, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "§2.4 puts character data inside the document element and nowhere else, and [22] admits no "
          "alternative that could match it" },
        { "&amp;<a/>", D_ROOT, 0, XML_DOCUMENT_ERR_PROLOG, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "and §4.1's [67] Reference is [43] content's alternative, not [27] Misc's" },
        { "</a>", D_ROOT, 0, XML_DOCUMENT_ERR_PROLOG, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "AN END-TAG BEFORE ANY ELEMENT IS THE PROLOG'S REPORT AND NOT THE ELEMENT WALK'S. That walk's first "
          "call asserts it was handed a [40]/[44] start, so routing a `</` into it would crash the engine on "
          "a document's own mistake — which is why the prolog asks core/xml/xml_tag.h's two peeks rather than "
          "one" },
        { "<![CDATA[x]]><a/>", D_ROOT, 0, XML_DOCUMENT_ERR_PROLOG, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "XML §2.7 says CDATA sections \"may occur anywhere character data may occur\", and §2.4 says that is "
          "inside the document element — so a section in the prolog matches no production of [22]" },
        { "<!ENTITY x \"y\"><a/>", D_ROOT, 0, XML_DOCUMENT_ERR_PROLOG, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "THE BOUNDARY BESIDE THE ONE CONSTRUCT THAT CRASHES. §2.8 puts every markup declaration inside "
          "[28] doctypedecl's `intSubset`, so an entity declaration standing loose in the prolog is a "
          "document's own mistake and reaches no missing capability — only that subset is the unbuilt one" },
        { "<!DOCTYPE a><a/>", D_DTD, 3, XML_DOCUMENT_OK, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "§2.8's note that \"it is possible to construct a well-formed document containing a doctypedecl "
          "that neither points to an external subset nor contains an internal subset\" — and unlike [23] it "
          "IS an item, because DOM §4.6 gives it an interface and `document.doctype` answers with the node" },
        { "<!DOCTYPE a ><a/>", D_DTD, 3, XML_DOCUMENT_OK, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "[28]'s `S?` before the '>' — the ONE run of [3] S after the Name serves both `(S ExternalID)?` "
          "and that `S?` when no identifier stands there, which is why the scan reads it once and not twice" },
        { "<?xml version=\"1.0\"?><!DOCTYPE greeting SYSTEM \"hello.dtd\"><greeting>Hello, world!</greeting>",
          D_DTD_GREET, 4, XML_DOCUMENT_OK, "1.0", NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "§2.8's OWN printed example of a document with a document type declaration, verbatim. It is also "
          "the shape that makes §4.1's [WFC: Entity Declared] inapplicable — an external subset with no "
          "`standalone='yes'` — which costs nothing here because the document names no entity" },
        { "<!DOCTYPE a><!DOCTYPE a><a/>", D_DTD, 1, XML_DOCUMENT_ERR_PROLOG, NULL, NULL,
          XML_STANDALONE_ABSENT, XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "[22] writes `(doctypedecl Misc*)?` — a group with NO star — so a second declaration is not a "
          "declaration this grammar has, and the first is complete and delivered before the report" },
        { "<a/><!DOCTYPE a>", D_ROOT, 2, XML_DOCUMENT_ERR_TRAILING, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "§2.8: \"The document type declaration MUST appear before the first element in the document\" — "
          "[1]'s trailing `Misc*` admits [27]'s three and [28] is none of them" },
        { "<!DOCTYPEa><a/>", D_DTD, 0, XML_DOCUMENT_ERR_DOCTYPE, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "[28] writes `S` and not `S?` between the delimiter and the Name, and nothing else in [22] begins "
          "with those nine bytes — so this is the declaration's own mistake and not some other production" },
        { "<!DOCTYPE a PUBLIC \"p\"><a/>", D_DTD, 0, XML_DOCUMENT_ERR_DOCTYPE, NULL, NULL,
          XML_STANDALONE_ABSENT, XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "[75] ExternalID's PUBLIC alternative is `'PUBLIC' S PubidLiteral S SystemLiteral` — the system "
          "identifier is not optional on it, which is the asymmetry between the two alternatives" },
        { "<a/><b/>", D_ROOT, 2, XML_DOCUMENT_ERR_TRAILING, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "§2.1: \"There is exactly one element, called the root, or document element, no part of which "
          "appears in the content of any other element\" — a second one at the top level is not a sibling "
          "this grammar has, and the first is complete and delivered before the report" },
        { "<a/>x", D_ROOT, 2, XML_DOCUMENT_ERR_TRAILING, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "and [1]'s trailing `Misc*` admits [27]'s three and character data is none of them" },
        { "<?xml version=\"2.0\"?><a/>", D_ROOT, 0, XML_DOCUMENT_ERR_DECL, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_ERR_VERSION_NUM, XML_MARKUP_OK, XML_ELEMENT_OK,
          "[26] VersionNum ::= '1.' [0-9]+ — §2.8's own note says an XML 1.0 processor encountering a 1.x "
          "version other than 1.0 processes it as a 1.0 document, and 2.0 is not a 1.x at all" },
        { "<?xml?><a/>", D_ROOT, 0, XML_DOCUMENT_ERR_MISC, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_ERR_PI_TARGET_RESERVED, XML_ELEMENT_OK,
          "THE THIRD SIDE OF THE `<?xml` BOUNDARY. [23]'s next component is [24] VersionInfo, which begins "
          "with a REQUIRED [3] S — so there is no `<?xml?>` in the grammar however early it stands, and what "
          "it IS is §2.6's reserved target. A prolog that recognised [23] by its first five characters would "
          "report a missing VersionInfo instead" },
        { "<!--x<a/>", D_ROOT, 0, XML_DOCUMENT_ERR_MISC, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_ERR_UNTERMINATED_COMMENT, XML_ELEMENT_OK,
          "§2.5's layer reported it from inside [27] Misc — a comment ends at `-->` and the start-tag inside "
          "one is comment content" },
        { "<a/><?xml v?>", D_ROOT, 2, XML_DOCUMENT_ERR_MISC, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_ERR_PI_TARGET_RESERVED, XML_ELEMENT_OK,
          "and the same string AFTER the root is the reserved target rather than a declaration — [22] puts "
          "`XMLDecl?` at offset zero, so nowhere else is even asked the question" },
        { "<a></b>", D_START, 1, XML_DOCUMENT_ERR_ELEMENT, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_ERR_ELEMENT_TYPE_MATCH,
          "§3's [WFC: Element Type Match] comes back through the detail as the ELEMENT WALK's own sentence — "
          "flattening it into this component's enum would be that component's rules re-spelled here" },
        { "<a>", D_START, 1, XML_DOCUMENT_ERR_ELEMENT, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_ERR_UNCLOSED,
          "and so does the entity ending with the root still open" },
        { "<a/>\001", D_ROOT, 2, XML_DOCUMENT_ERR_CHARACTER, NULL, NULL, XML_STANDALONE_ABSENT,
          XML_DECL_OK, XML_MARKUP_OK, XML_ELEMENT_OK,
          "THE ROW THE END-OF-DOCUMENT LOOKAHEAD GETS WRONG IF IT READS THE CALLER'S READER. Deciding whether "
          "[1] is over means reading [1]'s trailing `Misc*`, and reading [3] S goes through §2.2's [2] Char, "
          "so it can latch §1.2's fatal error — on the caller's reader that would make the root's own close "
          "unreportable because of a byte AFTER it. Both element items arrive, and the character is reported "
          "on the call that stands at it" },
    };
    static const XmlDocumentError ALL[] = {
        XML_DOCUMENT_OK, XML_DOCUMENT_ERR_NO_ELEMENT, XML_DOCUMENT_ERR_PROLOG, XML_DOCUMENT_ERR_TRAILING,
        XML_DOCUMENT_ERR_DECL, XML_DOCUMENT_ERR_DOCTYPE, XML_DOCUMENT_ERR_MISC, XML_DOCUMENT_ERR_ELEMENT,
        XML_DOCUMENT_ERR_CHARACTER
    };
    size_t i, a, b;

    for (i = 0; i < sizeof(DOC) / sizeof(DOC[0]); i++) {
        XmlDocumentWalk *w = xml_document_walk_create();
        XmlCharReader r, before;
        XmlContentItem it;
        XmlDocumentDetail d;
        XmlDocumentError e = XML_DOCUMENT_OK;
        const XmlDecl *got;
        size_t n = 0, len = strlen(DOC[i].in);

        CHECK(!xml_document_ended(w), "a fresh XML document walk claims [1] has already matched");
        xml_char_reader_init(&r, DOC[i].in, len);
        for (;;) {
            before = r;
            memset(&it, 0, sizeof it);
            e = xml_document_next(w, &r, &it, &d);
            if (e != XML_DOCUMENT_OK) break;
            CHECK(d.decl == XML_DECL_OK && d.misc == XML_MARKUP_OK && d.element == XML_ELEMENT_OK,
                  "a successful XML document item carries a layer's error report");
            CHECK(n < DOC[i].n_exp, DOC[i].why);
            CHECK(it.kind == DOC[i].exp[n].kind, DOC[i].why);
            switch (it.kind) {
            case XML_CONTENT_ELEMENT_START:
                CHECK(it.tag.name_len == strlen(DOC[i].exp[n].s)
                          && memcmp(it.tag.name, DOC[i].exp[n].s, it.tag.name_len) == 0, DOC[i].why);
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
                break;
            case XML_CONTENT_PI:
                CHECK(it.pi.target_len == strlen(DOC[i].exp[n].s)
                          && memcmp(it.pi.target, DOC[i].exp[n].s, it.pi.target_len) == 0, DOC[i].why);
                break;
            case XML_CONTENT_REFERENCE:
                CHECK(it.ref.cp == DOC[i].exp[n].cp, DOC[i].why);
                break;
            case XML_CONTENT_DOCTYPE:
                CHECK(it.doctype.name_len == strlen(DOC[i].exp[n].s)
                          && memcmp(it.doctype.name, DOC[i].exp[n].s, it.doctype.name_len) == 0, DOC[i].why);
                /* The Name is BORROWED from the entity and byte-exact — §2.11 rewrites only #xD, which is in
                   neither [4] NameStartChar nor [4a] NameChar, so the slice cannot differ from its bytes. */
                CHECK(it.doctype.name > DOC[i].in && it.doctype.name + it.doctype.name_len <= DOC[i].in + len,
                      "a [28] doctypedecl's Name does not point inside the entity it was scanned from");
                CHECK(it.doctype.has_external == (it.doctype.external.system_id != NULL), DOC[i].why);
                break;
            }
            n++;
            if (xml_document_ended(w)) break;
        }
        CHECK(e == DOC[i].err, DOC[i].why);
        CHECK(n == DOC[i].n_exp, DOC[i].why);
        CHECK(d.decl == DOC[i].d_decl && d.misc == DOC[i].d_misc && d.element == DOC[i].d_element,
              DOC[i].why);
        /* §2.8's [28] LAYER, ASKED IN BOTH DIRECTIONS ON EVERY ROW rather than through a column of its own —
           the answer and the detail are one fact, so a row that names the doctype layer must carry its
           sentence and a row that does not must carry XML_DOCTYPE_OK, which is the positive statement that
           the layer found nothing rather than a field nobody wrote. */
        CHECK((e == XML_DOCUMENT_ERR_DOCTYPE) == (d.doctype != XML_DOCTYPE_OK), DOC[i].why);

        /* §2.8's [23], ASKED ON EVERY ROW — a declaration nobody wrote and a declaration nobody looked for
           would otherwise be the same NULL, which is the defaulted-field defect performed by a producer. */
        got = xml_document_declaration(w);
        if (DOC[i].version == NULL) {
            CHECK(got == NULL, DOC[i].why);
        } else {
            CHECK(got != NULL && got->version != NULL && got->version_len == strlen(DOC[i].version)
                      && memcmp(got->version, DOC[i].version, got->version_len) == 0, DOC[i].why);
            CHECK((got->encoding != NULL) == (DOC[i].encoding != NULL), DOC[i].why);
            CHECK(DOC[i].encoding == NULL
                      || (got->encoding_len == strlen(DOC[i].encoding)
                          && memcmp(got->encoding, DOC[i].encoding, got->encoding_len) == 0), DOC[i].why);
            CHECK(got->standalone == DOC[i].standalone, DOC[i].why);
        }

        if (e == XML_DOCUMENT_OK) {
            CHECK(xml_document_ended(w), DOC[i].why);
            /* [1] matched to the LAST BYTE — a walk that ended with input left is one that stopped reading a
               document rather than one that finished it. */
            CHECK(r.p == r.end && r.fatal == XML_CHAR_OK, DOC[i].why);
        } else {
            CHECK(!xml_document_ended(w),
                  "an XML document walk reported a fatal error and also claims [1] matched to the end of the "
                  "entity — a `parsererror` document and a parsed one are the two answers §8.5.1 chooses "
                  "between, and they cannot both be true");
            CHECK(strcmp(xml_document_error_message(e), xml_document_error_message(XML_DOCUMENT_OK)) != 0,
                  DOC[i].why);
            if (r.fatal != XML_CHAR_OK) {
                /* The latch surviving IS the check — see the element fixture above on why a moved cursor is
                   not, and note that `<a/>\001` is a row where the failing call moves nothing at all. */
                CHECK(r.p >= before.p, DOC[i].why);
            } else {
                CHECK(r.p == before.p && r.line == before.line && r.column == before.column
                          && r.fatal == before.fatal,
                      "an XML document scan that reported an error did not restore the reader it was handed — "
                      "a caller reporting the mistake would quote a position inside the failed construct");
            }
        }
        /* The OK rows broke out of the loop on `xml_document_ended`; every error row stopped somewhere short
           of the last byte, which is what abandonment is (core/xml/xml_document.h on the two teardowns). */
        if (e == XML_DOCUMENT_OK) xml_document_walk_destroy(w);
        else                      xml_document_walk_abandon(w);
    }

    /* ONE MESSAGE PER SENTENCE. */
    for (a = 0; a < sizeof(ALL) / sizeof(ALL[0]); a++)
        for (b = a + 1; b < sizeof(ALL) / sizeof(ALL[0]); b++)
            CHECK(strcmp(xml_document_error_message(ALL[a]), xml_document_error_message(ALL[b])) != 0,
                  "two XML document errors share one message, so a `parsererror` would name the wrong "
                  "sentence for one of them");
}

TF_SELFTEST(xml_document_selftest);
