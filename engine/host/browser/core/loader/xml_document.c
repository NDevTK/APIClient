/* HTML §7.5.3 "Loading XML documents", and nothing else. See core/loader/xml_document.h.
 *
 * WHY §14.2's SCRIPT STEP IS ASKED HERE AND NOT IN THE PARSER. HTML §14.2 "Parsing XML documents" is the
 * section that says what an XML parser does about a `script` element, and it says it does something only for a
 * parser invoked with XML SCRIPTING SUPPORT ENABLED. Of the three entries that parse XML in this engine, two
 * run with that support DISABLED and say so in their own standards (HTML §8.5.1 "DOMParser" creates its parser
 * "with XML scripting support disabled"; XMLHttpRequest §3.6.6 "set a document response" runs no script), so
 * the step is only ever owed HERE. A scripting FLAG in core/xml/ would give a grammar walk an opinion about a
 * document's scripting state that it has no way to be right about, and a `script` test there would make that
 * walk decide which elements matter. What core/xml/xml_tree.h reports instead is the bare boundary — the
 * element whose end tag the last step parsed — which is a fact about XML §3's [39] `element` and about nothing
 * else. So the parse is one question and this is another, asked by the one caller that has to ask it.
 *
 * WHAT §14.2 SAYS, IN ITS OWN WORDS, AND WHICH HALF LANDS WHERE. "When an XML parser with XML scripting
 * support enabled creates a script element, it must have its parser document and intended document set to the
 * Document with which the parser is associated, and its force async set to false. [...] When the user agent
 * finishes parsing the children of the script element because its end tag was parsed or because it is
 * represented by an empty-element tag, the user agent must perform a microtask checkpoint, and then prepare
 * the script element."
 *   `force async` IS ALREADY WRITTEN AND NOT BY THIS FILE — HTML §4.12.1.1 "Processing model" states that flag
 * of BOTH parsers in one sentence ("It is set to false by the HTML parser and the XML parser on script
 * elements they insert"), and core/html/html_script.h's `html_script_parsed` is the one walk that applies it,
 * run from `document_install` over the finished tree of every document this engine installs, XML included and
 * with a realm in hand. A second writer here would be one fact answered from two places.
 *   `parser document` IS EXPRESSED AND NOT STORED, which core/html/html_script.h argues at length: the flag has
 * exactly two readers and each of them IS one of the two ways an element can arrive, so it is a PARAMETER at
 * the preparation rather than a slot. This route states it TRUE, because this route is a parser.
 *   THE FRAGMENT ARM HAS NO PARSER TO STAMP: §14.4 "Parsing XML fragments" is not built in this engine, and
 * §7.5.3 is a DOCUMENT parse, so the arm is not narrowed here — it is absent one component over.
 *   THE END TAG IS THIS FILE'S, and it is the substantive difference from HTML §13.2's parser. There is no
 * raw-text tokenizer state in XML, so a `script` body is ordinary XML §3.1's [43] `content` and a `<![CDATA[`
 * inside one is §2.7's [18] `CDSect` and NOT program text — core/xml/ already reads it that way, and the
 * element's script text is the character data of its children.
 *
 * AND THE PREPARATION IS THE ONE THAT ALREADY EXISTS. HTML §13.2.6.4.8 'The "text" insertion mode' and §14.2
 * state the SAME action for the SAME reason — a parser reached a `script` element's end tag, so prepare it,
 * parser-inserted — so `html_script_parser_inserted` serves both and there is no second script-running path
 * beside it. Two sections, one body: an XML document's script joins the flow's program sequence through the
 * identical door an HTML document's does, which is what keeps HTML §4.12.1.1's type steps, its `already started` and
 * its five destinations from having to be right twice.
 */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "core/html/html_script.h"   /* HTML §4.12.1's `script` test and §4.12.1.1's ONE preparation both parsers reach */
#include "core/loader/document_load_type.h"
#include "core/loader/xml_document.h"
#include "core/mime/mime_type.h"
#include "core/xml/xml_parse.h"
#include "core/dom/node.h"            /* HTML §4.12.3's template contents, which the discard empties first */
#include "core/timing/thread_work.h"
#include "solver/dom_cow.h"
#include "solver/rest_unit.h"   /* how many items the parse phase rests after */
#include "check.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* The three things an HTML §7.5.3 load can be doing, in the order it can reach them. Two are a loop over
   something the response controls, so each is a phase with a bounded step: the constructs of [1] `document`,
   whose rest unit is solver/rest_unit.h's, and the nodes of the partial tree a failed parse left, one per
   step. A phase list is what lets a driver stand in the middle of the loader's own state.
   §14.2's SCRIPT STEP IS NOT A PHASE OF ITS OWN AND MUST NOT BECOME ONE. It happens AT AN END TAG, in the
   middle of [1] `document`, which is precisely what distinguishes it from HTML §13.2's `script` handling and
   is the whole reason a post-parse walk over the finished tree was the wrong shape: a walk gets the document
   ORDER right and the parse-then-execute ORDER wrong, and CLAUDE.md §ORDER-and-NARROW names parse-then-execute
   script order as the spec rather than a detail. So it lives inside XML_LOAD_PARSE, as a step the parse phase
   owes before it reads its next construct. */
enum { XML_LOAD_PARSE = 0,   /* REST_UNIT_XML_CONSTRUCTS items of core/xml/xml_parse.h's walk, and §14.2's
                                end-tag step for each `script` element that closes among them */
       XML_LOAD_DISCARD,     /* one node of the partial tree a failed parse left, per step */
       XML_LOAD_ERRDOC,      /* §7.5.3's inline report, which is one element and one text node — no unit */
       XML_LOAD_DONE };

/* WHAT A §7.5.3 LOAD IS BETWEEN TWO ITEMS. `parse` is live exactly while the phase is XML_LOAD_PARSE and is
   destroyed by the finish that assembles `report`.
   `script_pending` IS §14.2's OWN STATE AND NOTHING ELSE'S: the section puts TWO actions at a `script`
   element's end tag — "the user agent must perform a microtask checkpoint, and then prepare the script
   element" — with the checkpoint FIRST, so between them the load is standing at a position that has to be
   expressible. It holds the element whose end tag the parse has just read and whose preparation is still owed.
   It is a borrowed node of the tree this load is building. Between the step that sets it and the step that
   consumes it only the driver's checkpoint runs, in this flow, and a microtask that removes the element leaves
   it allocated (a node is freed with the delta that created it); no phase that removes nodes (XML_LOAD_DISCARD)
   can be reached while it is non-NULL — asserted at both transitions. */
struct XmlDocumentLoad {
    lxb_html_document_t *document;
    lxb_dom_node_t      *root;
    DomParseRootKind     root_kind;
    HtmlScriptingMode    scripting;
    XmlParse            *parse;
    lxb_dom_node_t      *script_pending;
    lxb_dom_node_t      *discard;   /* XML_LOAD_DISCARD's cursor: a node of the partial tree, or its root */
    XmlParseReport       report;
    uint8_t              phase;
    bool                 unclaimed;   /* a fork's copy whose walks name no flow until its first step */
};

XmlDocumentLoad *xml_document_load_begin(lxb_html_document_t *document, DomParseRootKind root_kind,
                                         HtmlScriptingMode scripting,
                                         const MimeType *type, const lxb_char_t *xml, size_t size)
{
    XmlDocumentLoad *l;

    DCHECK(document != NULL,
           "HTML §7.5.3 was reached with no Document — its own step creates one and hands it to the XML "
           "parser, so a loader with nothing to load into never ran that step");
    DCHECK(xml != NULL,
           "HTML §7.5.3 was handed a NULL pointer for the response's bytes — an empty XML entity is a zero "
           "SIZE over a real pointer, and XML §2.1's [1] `document` has an answer about one (there is no "
           "element, which is a well-formedness error and not an absent response)");
    DCHECK(document_load_type_of(type) == DOC_LOAD_XML,
           "XML's parser was reached with a response HTML §7.4.5's load-a-document sends to some other §7.5 "
           "subsection — the arm is a fact about the COMPUTED TYPE and this loader re-asks it, so this is a "
           "route into the XML parse that never asked what it fetched");

    l = lexbor_malloc(sizeof(*l));
    CHECK(l != NULL,
          "OOM opening an HTML §7.5.3 document load — the DOM this parse produces is what every flow of this "
          "instance reads, so a load that cannot even begin is not a document with no endpoints");
    l->document  = document;
    l->root      = lxb_dom_interface_node(document);
    l->root_kind = root_kind;
    l->scripting = scripting;
    l->script_pending = NULL;
    l->discard   = NULL;
    l->phase     = XML_LOAD_PARSE;
    l->unclaimed = false;
    memset(&l->report, 0, sizeof(l->report));
    l->parse = xml_parse_begin(lxb_dom_interface_document(document), l->root, root_kind,
                               (const char *)xml, size);
    return l;
}

bool xml_document_load_ended(const XmlDocumentLoad *load)
{
    DCHECK(load != NULL, "xml_document_load_ended was asked of no load");
    return load->phase == XML_LOAD_DONE;
}

bool xml_document_load_at_script(const XmlDocumentLoad *load)
{
    DCHECK(load != NULL, "xml_document_load_at_script was asked of no load");
    return load->script_pending != NULL;
}

/* A fork's copy names no flow until the flow holding it first acts on it. */
static void xml_document_load_claim(XmlDocumentLoad *load)
{
    if (!load->unclaimed) return;
    if (load->parse) xml_parse_claim(load->parse);
    load->unclaimed = false;
}

/* One item. `script` is the driver's report of §14.2's preparation (empty on entry), or NULL for a load with no
   driver to run what a preparation owes (html_script_parser_inserted's pause then names that driver). */
static void xml_document_load_item(XmlDocumentLoad *load, ScriptImmediate *script)
{
    size_t n;

    DCHECK(load != NULL, "xml_document_load_step was asked of no load");
    DCHECK(load->phase != XML_LOAD_DONE,
           "an HTML §7.5.3 load was stepped after it had nothing left to do — xml_document_load_ended is what "
           "a driver's loop tests, and asking past it is a driver that did not");
    xml_document_load_claim(load);

    switch (load->phase) {
    case XML_LOAD_PARSE:
        /* §14.2's end-tag step, second action: "the user agent must perform a microtask checkpoint, and then
           prepare the script element." The step that set `script_pending` returned, and the driver performed
           the checkpoint between the two steps (xml_document_load_at_script asks it), as it does before HTML
           §13.2.6.4.8's preparation; this component holds no queue and runs no microtask. */
        if (load->script_pending != NULL) {
            lxb_dom_node_t *script_node = load->script_pending;

            load->script_pending = NULL;
            /* HTML §13.2.6.4.8 'The "text" insertion mode' AND §14.2 REACH THE SAME BODY, because they state
               the same action: a parser is at a `script` element's end tag, so HTML §4.12.1.1 "Processing model"'s
               "prepare the script element" runs with `parser document` non-null. One capability, one
               implementation — core/html/html_script.h owns which of HTML §4.12.1.1's five destinations the element
               takes, and an XML document's script must not answer that question in a second place.
               A driver whose Document has its realm (core/loader/document_parse_task.h) takes the immediate
               execution the preparation owes in `script` and runs it before the next item. */
            if (script) html_script_parser_prepare(script_node, script);
            else        html_script_parser_inserted(script_node);
            return;
        }
        if (!xml_parse_ended(load->parse)) {
            /* THE UNIT IS ASKED FOR EVEN WHERE THE ANSWER IS ONE. Writing the `1` here instead would put a
               granularity decision back inside the component that rests, which is where nobody can see it
               beside the others — and the day core/xml/'s walk gains a pull of its own for [14] `CharData`
               (whose unbounded length is the reason this answer is 1) the number to move is in one file rather
               than in this loop. */
            n = rest_unit_items(REST_UNIT_XML_CONSTRUCTS);
            rest_unit_begin(REST_UNIT_XML_CONSTRUCTS);
            while (n-- > 0 && !xml_parse_ended(load->parse)) {
                lxb_dom_node_t *closed;

                xml_parse_step(load->parse);
                /* §14.2 ASKED IN ITS OWN ORDER: the scripting mode is the parser's ("when an XML parser with
                   XML scripting support enabled…"), the element's kind is HTML §4.12.1's, and the boundary is the
                   grammar's. This is the only place the first of those three is known — see the head comment
                   on why core/xml/ is not told it. */
                if (load->scripting != HTML_SCRIPTING_ENABLED) continue;
                closed = xml_parse_closed_element(load->parse);
                if (closed == NULL || !html_script_is(closed)) continue;
                /* THE BATCH ENDS HERE, which is the microtask checkpoint being taken rather than a rest point
                   being offered. §14.2 puts the checkpoint BEFORE the preparation, so the parse may not read
                   another construct first — that is an ordering the standard states, not a granularity this
                   file may tune, which is why it breaks the loop instead of asking solver/rest_unit.h. */
                load->script_pending = closed;
                break;
            }
            rest_unit_end();
            return;
        }
        DCHECK(load->script_pending == NULL,
               "an XML parse reached the end of [1] `document` with §14.2's preparation still owed for a "
               "`script` element — the step that records one RETURNS immediately and the next step consumes "
               "it, so the two can never be outstanding at once unless a driver stepped the parse from "
               "somewhere other than the branch above");
        if (xml_parse_finish(load->parse, &load->report)) {
            load->parse = NULL;
            /* A WELL-FORMED PARSE, so the tree stands and §14.2's steps have already run at the end tags they
               belong to — there is nothing left for this load to do. */
            load->phase = XML_LOAD_DONE;
            return;
        }
        load->parse = NULL;
        /* Named residual. Not covered: Chrome for Testing 155.0.8059.84 keeps the tree an ill-formed document
           built up to its first fatal error, for a top-level document and an SVG resource document alike (Blink's
           XMLDocumentParser: the partial tree stays, an `svg` root is wrapped in an XHTML `html` and `body`, and a
           `parsererror` block goes before it), where this load discards it. Next diff builds: the load keeps the
           partial tree and inserts Blink's report beside it. Absence shows as an ill-formed document rendering
           only the report, and an element parsed before the error being absent from it. */
        load->discard = load->root;
        load->phase = XML_LOAD_DISCARD;
        return;

    case XML_LOAD_DISCARD: {
        /* HTML §7.5.3 "Loading XML documents": "Error messages from the parse process (e.g., XML namespace
           well-formedness errors) may be reported inline by mutating the Document." The partial tree is
           discarded first, last descendant first: each step moves the cursor one link down or frees one
           childless node, charged as one DOM-walk unit, so the walk rests at every node of a tree whose size
           and depth the response chose. A `<template>`'s contents (HTML §14.2 appends there) go before it. */
        lxb_dom_node_t *at = load->discard, *contents = node_template_content(at), *host;

        thread_work_charge(THREAD_WORK_DOM_WALK, 1);
        if (contents != NULL && contents->last_child != NULL) {
            load->discard = contents->last_child;
            return;
        }
        if (at->last_child != NULL) {
            load->discard = at->last_child;
            return;
        }
        if (at == load->root) {
            load->discard = NULL;
            load->phase = XML_LOAD_ERRDOC;
            return;
        }
        host = node_template_content_host(at);
        if (host != NULL) {   /* emptied template contents: they die with their element */
            load->discard = host;
            return;
        }
        load->discard = at->parent;
        dom_cow_parse_discard(at, load->root_kind);
        return;
    }

    case XML_LOAD_ERRDOC:
        /* ONE ELEMENT AND ONE TEXT NODE — the description is the layer's own sentence, see
           core/xml/xml_parse.h — so this phase is a single step and never a loop. */
        xml_parse_error_document(lxb_dom_interface_document(load->document), load->root, load->root_kind,
                                 &load->report);
        load->phase = XML_LOAD_DONE;
        return;
    }
    /* NOT A `default:` ARM — the switch is exhaustive over the phases above, so a phase added without a body
       does not compile rather than falling into a generic crash. XML_LOAD_DONE is refused by the DCHECK at the
       top, which is where a step past the end belongs. */
    DFAIL("an HTML §7.5.3 load stepped in a phase this loader does not define — the phase enum and this "
          "switch are one list and something wrote a value that is in neither");
}

void xml_document_load_step(XmlDocumentLoad *load)
{
    xml_document_load_item(load, NULL);
}

void xml_document_load_step_to_script(XmlDocumentLoad *load, ScriptImmediate *script)
{
    DCHECK(script != NULL && !html_script_immediate_owed(script), "an XML load's pausable step was handed no empty report");
    xml_document_load_item(load, script);
}

XmlDocumentLoad *xml_document_load_clone(const XmlDocumentLoad *load)
{
    XmlDocumentLoad *c;

    DCHECK(load != NULL && load->phase != XML_LOAD_DONE, "a fork copied an HTML §7.5.3 load that had ended");
    c = lexbor_malloc(sizeof *c);
    CHECK(c != NULL, "OOM copying an HTML §7.5.3 load for a fork's sibling arm");
    *c = *load;
    c->parse = load->parse ? xml_parse_clone(load->parse) : NULL;
    c->unclaimed = true;
    return c;
}

void xml_document_load_release(XmlDocumentLoad *load)
{
    DCHECK(load != NULL, "xml_document_load_release was asked of no load");
    if (load->parse) xml_parse_release(load->parse);
    free(load);
}

lxb_status_t xml_document_load_finish(XmlDocumentLoad *load)
{
    DCHECK(load != NULL, "xml_document_load_finish was asked of no load");
    DCHECK(load->phase == XML_LOAD_DONE,
           "an HTML §7.5.3 load was finished with work left — the parse, the discard of a failed parse's "
           "partial tree and §7.5.3's inline error report are each a phase, and finishing inside one leaves a "
           "Document the caller will read as complete");
    DCHECK(load->parse == NULL,
           "an HTML §7.5.3 load reached its end still holding an open XML parse — xml_parse_finish is what "
           "destroys the build, so a live one here is a tree build leaked with the load");
    DCHECK(load->script_pending == NULL,
           "an HTML §7.5.3 load was finished with HTML §14.2 \"Parsing XML documents\"' preparation still owed "
           "for a `script` element — the element's end tag was parsed and the code the document shipped was "
           "never prepared, which is a page that loads with its own script silently not running");
    free(load);
    /* §7.5.3 HAS NO FAILURE STATUS. An ill-formed document is not a load that failed — it is a load whose
       Document is the inline report the standard permits, which the phases above have already built. */
    return LXB_STATUS_OK;
}

void xml_document_load_abort(XmlDocumentLoad *load)
{
    DCHECK(load != NULL, "xml_document_load_abort was asked of no load");
    xml_document_load_claim(load);
    /* THE PHASES AFTER THE PARSE HAVE NOTHING TO ABANDON — the discard and §7.5.3's inline report each act on
       the TREE, which this does not touch, so the only thing an abandoned §7.5.3 load still holds is an open
       tree build. §14.2's owed preparation is DROPPED WITH THE LOAD AND THAT IS THE CORRECT END: the flow that
       was driving this parse is gone, so there is no world for that script to be a program of — running it
       here would run a page's code on behalf of a flow that no longer exists. */
    if (load->parse) {
        xml_parse_abort(load->parse);
        load->parse = NULL;
    }
    free(load);
}
