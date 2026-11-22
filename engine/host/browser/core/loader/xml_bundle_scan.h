/* The bundle id (core/loader/document_scripts.h) of an XML document, answered before its load: the cross-session
 * frontier key's document half, which the host reads before the document's timelines parse it, as
 * core/html/html_preload_scanner.h answers it for an HTML document.
 *
 * XML has no speculative parser, and which elements are script elements is a namespace fact (Namespaces in XML
 * §6 "Applying Namespaces to Elements and Attributes") a tokenizer cannot answer, so the scan runs the XML parser
 * itself (core/xml/xml_parse.h) into a private Document that nothing else reads, and feeds the hash each script
 * element as its end tag closes it: the moment HTML §14.2 "Parsing XML documents" prepares it, so the scripts are
 * fed in the order they run. One inside a `template` element's contents is skipped, since its contents' Document
 * has no browsing context to run it. */
#ifndef ENGINE_HOST_BROWSER_CORE_LOADER_XML_BUNDLE_SCAN_H
#define ENGINE_HOST_BROWSER_CORE_LOADER_XML_BUNDLE_SCAN_H

#include <stdbool.h>
#include <stddef.h>

typedef struct XmlBundleScan XmlBundleScan;

/* Begin a scan of the `len` bytes of an XML entity at `xml`; the parse copies them, so nothing is borrowed. */
XmlBundleScan *xml_bundle_scan_begin(const char *xml, size_t len);
/* One rest unit of constructs (solver/rest_unit.h's REST_UNIT_XML_CONSTRUCTS), charged as XML parse work. */
void xml_bundle_scan_step(XmlBundleScan *scan);
/* Whether the parse has ended, at the end of the entity or at a fatal error. */
bool xml_bundle_scan_ended(const XmlBundleScan *scan);
/* The bundle id of the script elements the scan closed; the scan must have ended. */
unsigned xml_bundle_scan_bundle_id(const XmlBundleScan *scan);
/* Frees the scan and its private Document. */
void xml_bundle_scan_free(XmlBundleScan *scan);

#endif
