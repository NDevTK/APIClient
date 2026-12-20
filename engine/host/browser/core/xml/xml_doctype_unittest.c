#include "core/xml/xml_doctype.h"

#include "check.h"
#include "test_forced_selftest.h"

/* XML 1.0 (Fifth Edition) §2.8 Prolog and Document Type Declaration's [28] `doctypedecl` over §4.2.2 External
 * Entities' [75] `ExternalID` — core/xml/xml_doctype.h and core/xml/xml_external_id.h.
 *
 * WHAT THIS FIXTURE IS FOR THAT THE DOCUMENT FIXTURE IS NOT. That one asks whether a declaration becomes an
 * ITEM in the right position; this one asks what the declaration SAID, which is the two identifiers, and those
 * are exactly what a document-level row cannot see. Every member of DOM §4.6's `DocumentType` comes from here:
 * `name` from [28]'s [5] `Name`, `publicId` and `systemId` from [75]'s two literals.
 *
 * THE ASYMMETRY BETWEEN [75]'s TWO ALTERNATIVES IS THE POINT OF HALF THESE ROWS. `'SYSTEM' S SystemLiteral`
 * has no [12] in it AT ALL, so its public identifier is ABSENT — a NULL — while `PUBLIC "" "x"` is a public
 * identifier of zero characters standing at a position in the entity, which is a non-NULL pointer with a zero
 * length. Collapsing those two would make an absent identifier indistinguishable from an empty one at every
 * consumer, which is the defaulted-field defect performed by a producer.
 *
 * §2.8's [28b] `intSubset` HAS NO ROW AND CANNOT HAVE ONE: it is a CHECK_FAIL, and a row for it would be a row
 * for an abort. The boundary beside it is checkable and is checked — a declaration with no bracket group is a
 * WHOLE reading of [28] and is scanned end to end. */
static void xml_doctype_selftest(void)
{
    static const struct { const char *in; XmlDoctypeError err; const char *name; bool has_ext;
                          const char *pub; const char *sys; const char *why; } DT[] = {
        { "<!DOCTYPE html>", XML_DOCTYPE_OK, "html", false, NULL, NULL,
          "the declaration the overwhelming majority of XML documents on the web carry, and §2.8's own note "
          "that a doctypedecl \"neither points to an external subset nor contains an internal subset\" can "
          "still be well-formed" },
        { "<!DOCTYPE greeting SYSTEM \"hello.dtd\">", XML_DOCTYPE_OK, "greeting", true, NULL, "hello.dtd",
          "§2.8's own printed example. The SYSTEM alternative has no [12] PubidLiteral in it at all, so the "
          "public identifier is ABSENT and not empty — DOM §4.6's `publicId` answers \"\" for both, which is "
          "exactly why the distinction has to survive up to the node rather than being made there" },
        { "<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"svg11.dtd\">", XML_DOCTYPE_OK, "svg", true,
          "-//W3C//DTD SVG 1.1//EN", "svg11.dtd",
          "[75]'s PUBLIC alternative carries BOTH literals, in that order, and [13] PubidChar's punctuation "
          "set is what admits the slashes and the hyphens of a real public identifier" },
        { "<!DOCTYPE a PUBLIC '' 'x'>", XML_DOCTYPE_OK, "a", true, "", "x",
          "AN EMPTY PUBLIC IDENTIFIER IS NOT AN ABSENT ONE. [12] admits a zero-character run, so this is a "
          "[12] standing AT a position in the entity — the SYSTEM row above is the absence" },
        { "<!DOCTYPE a >", XML_DOCTYPE_OK, "a", false, NULL, NULL,
          "[28]'s `S?` before the '>' — one run of [3] S after the Name serves both `(S ExternalID)?` and "
          "that `S?` when no identifier stands there" },
        { "<!DOCTYPEa>", XML_DOCTYPE_ERR_SPACE, NULL, false, NULL, NULL,
          "[28] writes `S` and not `S?` between the delimiter and the Name" },
        { "<!DOCTYPE 1a>", XML_DOCTYPE_ERR_NAME, NULL, false, NULL, NULL,
          "[5] Name ::= NameStartChar (NameChar)* and [4] NameStartChar has no digit in it, though [4a] "
          "NameChar does — which is why the first character is asked a different question from the rest" },
        { "<!DOCTYPE a SYSTEM>", XML_DOCTYPE_ERR_EXTERNAL_ID, NULL, false, NULL, NULL,
          "[75] writes `'SYSTEM' S SystemLiteral` — the space is required and so is the literal" },
        { "<!DOCTYPE a PUBLIC \"p\">", XML_DOCTYPE_ERR_EXTERNAL_ID, NULL, false, NULL, NULL,
          "and the PUBLIC alternative's SECOND literal is not optional either, which is the whole difference "
          "between [75] and §4.7's [83] PublicID" },
        { "<!DOCTYPE a system \"x\">", XML_DOCTYPE_ERR_COMPONENT, NULL, false, NULL, NULL,
          "§1.2 Terminology's `match` performs no case folding, so `system` is not [75]'s keyword — and once "
          "it is not, what stands here is neither the '[' nor the '>' [28] admits" },
        { "<!DOCTYPE a", XML_DOCTYPE_ERR_UNTERMINATED, NULL, false, NULL, NULL,
          "[28] closes with '>' and the entity ends first, which is a different sentence from \"what stands "
          "here is not one of the two constructs admitted\"" },
    };
    size_t i;

    for (i = 0; i < sizeof(DT) / sizeof(DT[0]); i++) {
        XmlCharReader    r;
        XmlDoctype       dt;
        XmlDoctypeDetail d;
        XmlDoctypeError  e;
        size_t           len = strlen(DT[i].in);

        xml_char_reader_init(&r, DT[i].in, len);
        CHECK(xml_doctype_at(&r), DT[i].why);
        memset(&dt, 0, sizeof dt);
        e = xml_doctype_scan(&r, &dt, &d);
        CHECK(e == DT[i].err, DT[i].why);
        if (e != XML_DOCTYPE_OK) {
            /* A FAILED SCAN CONSUMES NOTHING — the family's contract, and the reader is the whole of it. */
            CHECK(r.p == r.start, DT[i].why);
            CHECK(strcmp(xml_doctype_error_message(e), xml_doctype_error_message(XML_DOCTYPE_OK)) != 0,
                  "every XmlDoctypeError names a different sentence and XML_DOCTYPE_OK is one of them");
            continue;
        }
        CHECK(r.p == r.end, "a successful [28] scan left bytes of the declaration unread");
        CHECK(dt.name_len == strlen(DT[i].name)
                  && memcmp(dt.name, DT[i].name, dt.name_len) == 0, DT[i].why);
        CHECK(dt.has_external == DT[i].has_ext, DT[i].why);
        CHECK((dt.external.public_id != NULL) == (DT[i].pub != NULL), DT[i].why);
        if (DT[i].pub != NULL)
            CHECK(dt.external.public_id_len == strlen(DT[i].pub)
                      && memcmp(dt.external.public_id, DT[i].pub, dt.external.public_id_len) == 0, DT[i].why);
        CHECK((dt.external.system_id != NULL) == (DT[i].sys != NULL), DT[i].why);
        if (DT[i].sys != NULL)
            CHECK(dt.external.system_id_len == strlen(DT[i].sys)
                      && memcmp(dt.external.system_id, DT[i].sys, dt.external.system_id_len) == 0, DT[i].why);
        /* EVERY SLICE BORROWS THE ENTITY — core/xml/xml_doctype.h's contract, and the one thing a consumer
           that outlives the entity would get wrong without anybody noticing. */
        CHECK(dt.name > DT[i].in && dt.name + dt.name_len <= DT[i].in + len, DT[i].why);
    }

    /* §1.2 Terminology's `match` PERFORMS NO CASE FOLDING, ASKED AT THE PEEK RATHER THAN AT THE SCAN — a
       `<!doctype` is not this delimiter at all, so it never reaches the production and [22] answers it "matches
       none of its constructs" instead. */
    {
        XmlCharReader r;

        xml_char_reader_init(&r, "<!doctype html>", 15);
        CHECK(!xml_doctype_at(&r), "`<!doctype` is not `<!DOCTYPE` and §1.2's match does not fold case");
        xml_char_reader_init(&r, "<!DOCTYP", 8);
        CHECK(!xml_doctype_at(&r), "a prefix of the delimiter is not the delimiter, and the peek must not read "
                                   "past the end of the entity to decide that");
        xml_char_reader_init(&r, "system \"x\"", 10);
        CHECK(!xml_external_id_at(&r), "§1.2 Terminology's `match` performs no case folding, so `system` is "
                                       "not [75]'s keyword");
        xml_char_reader_init(&r, "SYSTE", 5);
        CHECK(!xml_external_id_at(&r), "a prefix of [75]'s keyword is not the keyword, and the peek must not "
                                       "read past the end of the entity to decide that");
    }

    /* ONE SENTENCE PER VALUE, HELD PAIRWISE — the family's rule, and the one thing that stops two values
       becoming two names for one report. Both enums, because a caller follows the chain across them. */
    {
        static const XmlDoctypeError DE[] = {
            XML_DOCTYPE_OK, XML_DOCTYPE_ERR_SPACE, XML_DOCTYPE_ERR_NAME, XML_DOCTYPE_ERR_EXTERNAL_ID,
            XML_DOCTYPE_ERR_COMPONENT, XML_DOCTYPE_ERR_UNTERMINATED, XML_DOCTYPE_ERR_CHARACTER };
        static const XmlExternalIdError XE[] = {
            XML_EXTERNAL_ID_OK, XML_EXTERNAL_ID_ERR_SPACE, XML_EXTERNAL_ID_ERR_QUOTE,
            XML_EXTERNAL_ID_ERR_LITERAL, XML_EXTERNAL_ID_ERR_CHARACTER };
        size_t a, b;

        for (a = 0; a < sizeof(DE) / sizeof(DE[0]); a++)
            for (b = a + 1; b < sizeof(DE) / sizeof(DE[0]); b++)
                CHECK(strcmp(xml_doctype_error_message(DE[a]), xml_doctype_error_message(DE[b])) != 0,
                      "two XmlDoctypeErrors report the same sentence, so one of them names no constraint of "
                      "its own");
        for (a = 0; a < sizeof(XE) / sizeof(XE[0]); a++)
            for (b = a + 1; b < sizeof(XE) / sizeof(XE[0]); b++)
                CHECK(strcmp(xml_external_id_error_message(XE[a]),
                             xml_external_id_error_message(XE[b])) != 0,
                      "two XmlExternalIdErrors report the same sentence, so one of them names no constraint "
                      "of its own");
    }
}

TF_SELFTEST(xml_doctype_selftest);
