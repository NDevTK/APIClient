/* What xml_markup_unittest.c lends the other XML self-tests. */
#ifndef ENGINE_HOST_BROWSER_CORE_XML_XML_MARKUP_UNITTEST_H
#define ENGINE_HOST_BROWSER_CORE_XML_XML_MARKUP_UNITTEST_H

#include "core/xml/xml_markup.h"

/* Reads the character data `t` measured both ways (its raw slice through the reader, and the normalized copy)
   and aborts, naming `why`, unless the two produce the same code points with no #xD left in the copy. */
void xml_markup_text_selftest(const XmlMarkupText *t, const char *why);

#endif /* ENGINE_HOST_BROWSER_CORE_XML_XML_MARKUP_UNITTEST_H */
