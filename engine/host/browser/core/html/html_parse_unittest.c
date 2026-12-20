#include "core/html/html_parse.h"

#include "check.h"
#include "core/dom/node_interface.h"
#include "test_forced_selftest.h"

/* HTML §13.2.4.5 "Other parsing state flags"' SCRIPTING FLAG, exercised through the one place it is OBSERVABLE
   in a tree: §13.2.6.4.7 'The "in body" insertion mode', whose rule is `A start tag whose tag name is
   "noscript", if scripting mode is not Disabled — Follow the generic raw text element parsing algorithm`.
   WHAT THIS ASSERTS IS THE DESIGN EXPECTATION AND NOT ONE CRASH. A `<noscript>` in a SCRIPTED document holds
   exactly one child and it is a Text node — that is the whole of what RAWTEXT means here, it is what real
   Chrome answers (`noscript.children.length === 0`, `firstChild.nodeType === 3`), and it stays true however
   the parser is later rewritten. The regression it happens to guard is deliberately NOT what is written down:
   a guard against one document gets deleted after use (CLAUDE.md §Testing), and this outlives it.
   THE UNSCRIPTED HALF IS ASSERTED BESIDE IT, because a test that only pins the Enabled arm passes just as well
   for a parser that ignores the flag entirely — the two arms differing IS the flag existing. */
static lxb_dom_node_t *scripting_find_noscript(lxb_dom_node_t *n)
{
    lxb_dom_node_t *c, *hit;
    size_t len;
    const lxb_char_t *name;

    for (c = n->first_child; c; c = c->next) {
        if (c->type == LXB_DOM_NODE_TYPE_ELEMENT) {
            name = lxb_dom_element_local_name(lxb_dom_interface_element(c), &len);
            if (len == 8 && memcmp(name, "noscript", 8) == 0)
                return c;
        }
        hit = scripting_find_noscript(c);
        if (hit != NULL)
            return hit;
    }
    return NULL;
}

static void html_scripting_flag_selftest(void)
{
    /* The `</Link>` is not a typo: it is what a React `<Link>` component serializes into a `<noscript>`
       fallback, it is a BOGUS END TAG per §13.2.6.4.7, and it is why the `<a>` before it never closes. Under
       the Disabled arm that open `<a>` enters the list of active formatting elements and the SECOND `<a>`
       below then runs §13.2.6.4.7's adoption agency algorithm over it. */
    static const char *SRC =
        "<html><body>"
        "<noscript><a href=\"https://x.example\">t</Link></noscript>"
        "<div><h1><a href=\"/\">R</a></h1>"
        "</body></html>";
    lxb_html_document_t *on = dom_document_create();
    lxb_html_document_t *off = dom_document_create();
    lxb_dom_node_t *ns, *c;
    unsigned elems;

    CHECK(on != NULL && off != NULL, "the scripting-flag fixture could not allocate its two documents");

    html_parse_document(on, DOM_PARSE_ROOT_PRIVATE, HTML_SCRIPTING_ENABLED,
                        (const lxb_char_t *)SRC, strlen(SRC));
    ns = scripting_find_noscript(lxb_dom_interface_node(on));
    CHECK(ns != NULL, "§13.2.6.4.7's `noscript` start tag produced no element at all in a scripted document — "
                      "the generic raw text element parsing algorithm still INSERTS the element and only its "
                      "CONTENT is text");
    CHECK(ns->first_child != NULL && ns->first_child->next == NULL &&
          ns->first_child->type == LXB_DOM_NODE_TYPE_TEXT,
          "a `<noscript>` in a SCRIPTED document does not hold exactly one Text node — §13.2.6.4.7 sends its "
          "contents through the generic raw text element parsing algorithm when scripting mode is not "
          "Disabled, so markup inside it is CHARACTERS. An element child here is this engine running the "
          "scripting-Disabled arm for a document whose scripts it executes, which is what left an unclosed "
          "`<a>` in the list of active formatting elements and drove the adoption agency over it");

    html_parse_document(off, DOM_PARSE_ROOT_PRIVATE, HTML_SCRIPTING_DISABLED,
                        (const lxb_char_t *)SRC, strlen(SRC));
    ns = scripting_find_noscript(lxb_dom_interface_node(off));
    CHECK(ns != NULL, "the unscripted arm produced no `noscript` element");
    elems = 0;
    for (c = ns->first_child; c; c = c->next)
        if (c->type == LXB_DOM_NODE_TYPE_ELEMENT) elems++;
    CHECK(elems > 0,
          "a `<noscript>` in an UNSCRIPTED document holds no element children — §13.2.6.4.7 takes the raw "
          "text arm only when scripting mode is not Disabled, so with it Disabled this markup is a TREE. The "
          "two arms answering alike is a parser that does not read §13.2.4.5's flag at all, which every "
          "assertion above would still pass for");
    dom_document_destroy(off);
    dom_document_destroy(on);
}

TF_SELFTEST(html_scripting_flag_selftest);

/* ---- BEGIN tree-construction-write lane: HTML §13.2.6's DOM writes ------------------------------------------
 *
 * HTML §13.2.6.1 "Creating and inserting nodes" puts parsed characters into the Text node immediately before
 * the insertion location when there is one, which is lexbor's own merge (it captures through
 * lexbor/dom/capture.h). A merge that appends the wrong bytes corrupts every document while the tree's shape
 * stays right, so the fixture is over the bytes.
 *
 * A character reference is tokenized as its own run, so `a&amp;b` is three character tokens and one Text node,
 * and `&#65;&#66;` is two references that must coalesce to `AB`: the merge is reached only by several tokens. */
static void tree_construction_write_selftest(void)
{
    static const char *SRC = "<html><body><p>a&amp;b &#65;&#66; c</p></body></html>";
    static const char *WANT = "a&b AB c";
    lxb_html_document_t *dom = dom_document_create();
    lxb_dom_node_t *p, *text;
    lxb_dom_character_data_t *cd;
    size_t want_len = strlen(WANT);

    CHECK(dom != NULL, "the tree-construction fixture could not create a document");
    html_parse_document(dom, DOM_PARSE_ROOT_PRIVATE, HTML_SCRIPTING_DISABLED, (const lxb_char_t *)SRC, strlen(SRC));

    p = lxb_dom_interface_node(lxb_html_document_body_element(dom))->first_child;
    CHECK(p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT,
          "the tree-construction fixture's <p> was not parsed into body");
    text = p->first_child;
    CHECK(text != NULL && text->type == LXB_DOM_NODE_TYPE_TEXT,
          "the tree-construction fixture's <p> has no Text child — §13.2.6.1's insert-a-character built none");
    /* One Text node, not five: a merge that failed to write into the existing node would create a sibling per
       token with every byte still present somewhere in the tree. */
    CHECK(text->next == NULL,
          "§13.2.6.1's insert-a-character did not coalesce its character tokens into one Text node — the "
          "merge is creating a node per token instead of appending to the previous one");
    cd = lxb_dom_interface_character_data(text);
    CHECK(cd->data.length == want_len && !memcmp(cd->data.data, WANT, want_len),
          "§13.2.6.1's character merge produced the wrong bytes, so every parsed document's text is corrupt");

    dom_document_destroy(dom);
}

TF_SELFTEST(tree_construction_write_selftest);
