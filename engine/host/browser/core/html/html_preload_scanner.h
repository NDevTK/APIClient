/* HTML §13.2.8 "Speculative HTML parsing"'s speculative parser, the role Blink's HTMLPreloadScanner plays, run over
 * a document's decoded bytes before its own parse: "The state of the normal HTML parser and the document itself
 * must not be affected." What it answers is the document's bundle id (core/loader/document_scripts.h), the
 * cross-session frontier key's document half, which the host reads before the boot flow parses the document.
 *
 * It tokenizes (§13.2.5 "Tokenization") and switches the tokenizer's state as §13.2.6 "Tree construction" does for
 * an element whose content is not markup, so it sees the script elements the parse puts in the tree, in tree order:
 * a `<template>`'s contents are skipped (a separate tree) and foreign content switches nothing (§13.2.6.5).
 * Named residual. Not covered: the rest of the tree builder's rules ("the tree builder rules apply"), such as an
 * HTML integration point inside foreign content or a `<script>` the "in frameset" mode ignores. Next diff builds:
 * those rules where a page reaches them. How its absence shows: two documents whose parses run the same scripts
 * keying different frontiers, or one whose scan counts a script its parse never prepares. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_PRELOAD_SCANNER_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_PRELOAD_SCANNER_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/core/base.h>

typedef struct HtmlPreloadScan HtmlPreloadScan;

/* Begin a scan of `len` decoded bytes at `bytes`, which the caller keeps alive until the scan is freed. */
HtmlPreloadScan *html_preload_scan_begin(const lxb_char_t *bytes, size_t len);
/* Tokenize one rest unit of input bytes (solver/rest_unit.h's REST_UNIT_INPUT_BYTES), charged as HTML parse work. */
void html_preload_scan_step(HtmlPreloadScan *scan);
/* Whether every byte has been tokenized, end of file included. */
bool html_preload_scan_ended(const HtmlPreloadScan *scan);
/* The bundle id of the scripts the scan saw; the scan must have ended. */
unsigned html_preload_scan_bundle_id(const HtmlPreloadScan *scan);
void html_preload_scan_free(HtmlPreloadScan *scan);

#endif
