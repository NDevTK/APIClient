/* See html_parse.h. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/mraw.h>
#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>
/* NOT REACHED THROUGH `html.h` — the four §4.9 attribute-change steps this component composes over are named
   directly, and nothing else pulls their declarations in. */
#include <lexbor/html/attribute_steps.h>

#include "core/dom/document_name_index.h"
#include "check.h"
#include "core/dom/attr_list.h"   /* the attribute generation an append advances */
#include "core/dom/node_heap.h"
#include "core/html/html_parse.h"
/* HTML §13.2.6.4.8 'The "text" insertion mode' prepares the `script` element it just closed, and that is the
   component that owns HTML §4.12.1.1 — this file supplies only the moment. */
#include "core/html/html_script.h"
#include "core/html/html_style_element.h"   /* §4.2.6's update a style block at a parser's pop */
/* HTML §13.2.6.1 "Creating and inserting nodes"' create an element for the token step 5 reads the `is`
   attribute off the TOKEN, and the token exists only inside this component — so this file supplies the moment
   and custom_elements.c owns the value, exactly as above. */
#include "core/html/custom_elements.h"
/* §13.2.6's DOM writes are the per-flow delta's — this component owns the one place a parser is made, so it is
   where that implementation is installed. */
#include "solver/dom_cow.h"
#include "core/timing/thread_work.h"   /* the bytes an HTML parser is fed, for the thread-work census */
#include "solver/rest_unit.h"   /* how many bytes one fill is: the scheduler's number */
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* LEXBOR'S TOKEN-DONE CALLBACK IS STATIC, SO IT IS CAPTURED RATHER THAN NAMED — `lxb_html_tree_token_callback`
   has no declaration in any header, and re-writing its six lines here would be a second copy of a function
   that is already right and would drift the day lexbor's does. It is ONE function for the whole program:
   `lxb_html_tree_init` is the only thing that installs it, and it installs the same pointer for every tree. So
   one static holds it and the install ASSERTS that every parser hands over the same one — the day that stops
   being true, the inner callback has to be stored per tokenizer and this crash is what says so.
   ITS CONTEXT IS NOT STORED, deliberately: the tree pointer is passed straight through, so this component adds
   nothing to the callback's state and there is no per-tokenizer holder to allocate, hand to lexbor, and free
   when the parser dies. */
static lxb_html_tokenizer_token_f g_lxb_token_done;

/* THE TOKEN LEXBOR'S TREE BUILDER IS CONSUMING RIGHT NOW, and NULL whenever it is not consuming one — which is
   most of the program's life, and is what makes an attribute a page's own `setAttribute` appends a no-op here
   rather than a case to exclude.
   IT IS A STACK FACT AND IT IS SAVED AND RESTORED LIKE ONE. CLAUDE.md's rule against a module static is about
   one PLACE answering a per-agent question for many agents; this is the opposite shape — a C activation naming
   itself for the duration of one call, with the previous value restored on the way out, so a nested parse
   (§13.4's fragment parse reached from inside a token, which lexbor does not do today because it executes no
   script during tree construction) is exact rather than a case that silently claims the wrong token's bytes.
   The callback cannot be handed a context: `lxb_dom_element_attr_change_f` takes the attribute's element, its
   name and its bytes, and nothing else. */
STATIC_ACTIVATION static lxb_html_token_t *g_token_in_construction;

/* The load parse whose driver performs §13.2.6.4.8's checkpoint before a `script` end tag (html_parse_run's
   pausable write names it for the span of one write), and whether its tokenizer stopped before one. */
STATIC_ACTIVATION static lxb_dom_document_t *g_checkpointing;
STATIC_ACTIVATION static bool g_stopped_at_script_end;
/* The `style` that load parse popped, whose update a style block its driver steps (html_parse_run_take_popped_style). */
STATIC_ACTIVATION static lxb_dom_node_t *g_popped_style;

/* THE ADOPTION, WATCHED. `lxb_dom_element_attr_append` calls this AFTER `lxb_dom_attr_set_value_wo_copy` has
   already stored the token's own allocation in `attr->value->data`, and hands that exact pointer over as
   `value` — so a pointer match is the DOM taking ownership of those bytes, recorded by CLEARING the token's
   field, which is the same statement `lxb_dom_attr_interface_destroy` makes from the other side when it frees
   exactly that pointer into `doc->text`. Everything left on the token at token-done is then, by construction,
   unowned.
   IT MATCHES ON THE POINTER AND NOTHING ELSE. An Attr whose value is a COPY — `append_attributes_from_element`
   clones name and value for the adoption agency's fake tokens, and every `setAttribute` allocates its own —
   names an address no live token attribute holds, so it falls through without a case of its own.
   IT IS THE APPEND AND NOT THE CHANGE. `lxb_dom_attr_set_value` is the only caller of `attr_mutation->change`
   and it MEMCPYs its input into a fresh `doc->text` allocation before firing, so a token's bytes can never be
   what a change reports; `lxb_dom_attr_set_value_wo_copy`, which is what tree construction uses and what does
   hold the token's pointer, fires nothing at all. Append is therefore the one edge those bytes cross, which is
   why it is the one member the table below wraps rather than passes through. */
static lxb_status_t html_parse_attr_appended(lxb_dom_element_t *element,
                                             lxb_dom_attr_id_t local_name,
                                             const lxb_char_t *old_value, size_t old_len,
                                             const lxb_char_t *value, size_t value_len,
                                             lxb_ns_id_t ns)
{
    lxb_html_token_attr_t *ta;

    DCHECK(element != NULL, "the DOM reported an attribute append onto no element");
    dom_attr_generation_advance();   /* an attribute arrived on an element (core/dom/attr_list.h) */
    DCHECK(old_value == NULL && old_len == 0,
           "an attribute APPEND reported a previous value — an append is §4.9's \"append an attribute\", which "
           "puts an attribute that was on no element onto one, so there is nothing it could replace; a "
           "non-NULL old value means these bytes came from \"change an attribute\" and the table below wired "
           "the wrong member");
    if (g_token_in_construction != NULL && value != NULL) {
        for (ta = g_token_in_construction->attr_first; ta != NULL; ta = ta->next) {
            if (ta->value != value)
                continue;
            DCHECK(ta->value_size == value_len,
                   "an Attr took a token attribute's exact allocation and recorded a different length for it — "
                   "`lxb_dom_attr_set_value_wo_copy` is handed `token_attr->value` and `token_attr->value_size` "
                   "together, so the two disagreeing means something rewrote one of them in between and the "
                   "bytes past the shorter of the pair belong to nobody");
            /* THE DOM IS THE OWNER FROM HERE. Nothing reads a token attribute's value after tree construction
               has appended it: `lxb_html_tree_append_attributes` advances to the next attribute without
               re-reading this one, and the only two other readers of the field in lexbor run BEFORE any element
               exists — §13.2.6.4.9's `<input type=hidden>` test, which reads the token to decide whether to
               insert at all, and `lxb_html_token_doctype_parse`, which a DOCTYPE token never reaches an element
               from. */
            ta->value = NULL;
            ta->value_size = 0;
            break;
        }
    }
    /* HTML §13.2.6.1 "Creating and inserting nodes"' CREATE AN ELEMENT FOR THE TOKEN STEP 5, verbatim: "Let is
       be the value of the "is" attribute in token, if such an attribute exists; otherwise null." The value
       then rides step 10's create an element and is written by create an element internal — so this file
       supplies only the MOMENT, exactly as it does for §13.2.6.4.8's `script`, and custom_elements.c owns what
       an is value is and where it is kept.
       THIS EDGE, BECAUSE IT IS THE ONE THE TOKEN'S ATTRIBUTES CROSS. `lxb_html_tree_create_element_for_token`
       builds the element and then appends the token's attributes one at a time through
       `lxb_dom_element_attr_append`, which is what this callback IS; lexbor exposes no hook on the creation
       itself, and there is no token to read at any later point.
       THE ATTRIBUTE LIST IS NOT AN ALTERNATIVE READ. §13.2.6.1 fixes the is value at CREATION and DOM §4.9
       never lets it change again, so re-reading the `is` content attribute when a lookup wants it would answer
       a later `setAttribute("is", …)` — a different wrong answer rather than a narrower one.
       THREE CONDITIONS, AND THE THIRD IS NOT BELT-AND-BRACES. A token must be in construction, which is what
       separates the parser's appends from a page's own `setAttribute` (no script runs inside tree construction
       here — `html_parse_token_done` QUEUES a parser-inserted `script` after restoring the bracket, never
       inside it). The name must be `is`. AND THE ELEMENT MUST BE PARENTLESS, because
       `lxb_html_tree_append_attributes` has a SECOND caller that is not this algorithm at all: §13.2.6.4.7
       'The "in body" insertion mode' merges a second `<html>` or `<body>` start tag's attributes ONTO THE
       ELEMENT ALREADY IN THE TREE, creating nothing — so `<body is="x-y">` after a body exists must add an
       attribute and no is value. An element being created for a token has not been inserted yet; the merge
       target is the document element or its child, and both have parents. */
    if (g_token_in_construction != NULL && local_name == LXB_DOM_ATTR_IS &&
        lxb_dom_interface_node(element)->parent == NULL) {
        /* AN ABSENT VALUE IS THE EMPTY STRING AND NOT A NULL IS VALUE, and the two spellings do not arrive the
           same way. `<button is="">` sets the token attribute's `value_begin`, so lexbor allocates a
           zero-length value and this callback sees `value` non-NULL with `value_len` 0; `<button is>` never
           enters an attribute-value state at all, leaves `value_begin` NULL, so
           `lxb_dom_attr_set_value_wo_copy` is never called and `value` arrives NULL. Both are "such an
           attribute exists" under §13.2.6.1 step 5 and both are the empty string, which DOM §4.9 step 6.3
           counts as non-null — so the two are folded HERE rather than at the component, whose `is == NULL`
           means DOM's NULL IS VALUE and nothing else. */
        /* MARKUP HAS BYTES AND NEVER AN UNKNOWN. The token attribute's value comes off the tokenizer, so it is
           always a run of characters this parse read — an `innerHTML` assignment of unknown external input is
           resolved to the bytes that were PARSED before any token exists, and there is no road from here to an
           is value whose bytes are not known. JS_UNDEFINED is that positive statement and not an omission. */
        custom_elements_created_with_is_value(element, value ? (const char *)value : "",
                                              value ? value_len : 0, JS_UNDEFINED);
    }
    /* AND THEN LEXBOR'S OWN STEPS RUN — the composition, on EVERY path out of the bookkeeping above. The match
       ends in a `break` rather than a return for exactly that reason: a claimed token attribute is the common
       case, and returning there is how the delegation silently stops happening for it. */
    return lxb_html_attribute_steps_append(element, local_name, old_value, old_len,
                                           value, value_len, ns);
}

/* THE COMPOSITION, NAMING BOTH. Every HTML document carries lexbor's OWN §4.9 attribute change steps —
   `lxb_html_document_mutation_init` installs all four the moment `lxb_html_document_interface_create` finishes
   `lxb_dom_document_init`, so there is no such thing here as an HTML document whose table is empty. Replacing
   it wholesale would silently disable them, which is what the install below asserts against.
   SO THREE MEMBERS ARE LEXBOR'S, UNCHANGED, and only `append` is wrapped — this component has exactly one
   question and it is asked at exactly one edge. A member this component wrapped without needing to would be a
   second place the same fact is decided, and three pass-through wrappers that only delegate would be three
   chances to forget to.
   THERE IS EXACTLY ONE OTHER INSTALLER IN LEXBOR AND THIS ENGINE DOES NOT REACH IT: `lxb_style_init` calls
   `lxb_html_document_style_mutation_init`, which swaps in the STYLE module's tables (they chain to these same
   HTML steps). Nothing here calls `lxb_style_*` or `lxb_html_document_css_init`, so the table found below is
   the HTML one. The day the style module IS initialised, the install below FIRES rather than silently
   delegating to the wrong steps — which is the correct outcome, because the composition target changes and
   this file has to name the new one.
   THE NODE-MUTATION TABLE IS LEFT ALONE ENTIRELY. Attributes are not nodes to lexbor's mutation callbacks any
   more: `lxb_dom_element_attr_append` reaches `attr_mutation`, while `mutation->inserted` is now a TREE edge
   that fires over shadow-including descendants for every element §13.2.6 inserts. Wiring this component there
   would put a per-subtree walk on the hot parse path to be told about nodes it has no question about — and
   would drop `lxb_html_element_steps_*`, the same defect one table over. */
static const lxb_dom_document_attr_mutation_cb_t g_attr_cb = {
    .change  = lxb_html_attribute_steps_change,
    .append  = html_parse_attr_appended,
    .remove  = lxb_html_attribute_steps_remove,
    .replace = lxb_html_attribute_steps_replace
};

void html_parse_own_token_values(lxb_dom_document_t *doc)
{
    DCHECK(doc != NULL, "no document was given ownership of its parses' token attribute values");
    DCHECK(doc->attr_mutation != NULL,
           "a document reached this install with no attribute-mutation table at all — `lxb_dom_document_init` "
           "points every document at one before anything else, so a NULL means these bytes are not a document");
    DCHECK(doc->attr_mutation == &g_attr_cb ||
           (doc->attr_mutation->change  == lxb_html_attribute_steps_change &&
            doc->attr_mutation->append  == lxb_html_attribute_steps_append &&
            doc->attr_mutation->remove  == lxb_html_attribute_steps_remove &&
            doc->attr_mutation->replace == lxb_html_attribute_steps_replace),
           "a document already carries an attribute-mutation table that is neither lexbor's own HTML steps nor "
           "this one — the table above composes over `lxb_html_attribute_steps_*` BY NAME, so installing on a "
           "third component's table would drop whichever of the two it is not; COMPOSE them here instead, "
           "naming all three. An ALL-NULL table means this is not an HTML document: "
           "`lxb_html_document_mutation_init` runs for every one, so the steps to delegate to are missing and "
           "the wrapper above would be delegating into lexbor's DOM-level default that does nothing");
    doc->attr_mutation = &g_attr_cb;
}

bool html_parse_owns_token_values_of(const lxb_dom_document_t *doc)
{
    DCHECK(doc != NULL, "the token-value ownership question was asked of no document");
    return doc->attr_mutation == &g_attr_cb;
}

/* A CONSUMED TOKEN, RELEASED. Every attribute value still on it is an allocation out of the arena
   `lxb_html_tokenizer_attrs_mraw` names that no Attr took — see html_parse.h for why that is the whole answer
   and why it needs neither the element nor a replica of §13.2.6.4's skip rule. */
static void html_parse_release_token(lxb_html_tokenizer_t *tkz, lxb_html_token_t *token,
                                     const lxb_html_tree_t *tree)
{
    lexbor_mraw_t *arena = lxb_html_tokenizer_attrs_mraw(tkz);
    const lxb_dom_document_type_t *dt;
    lxb_html_token_attr_t *attr;

    DCHECK(tree->document != NULL,
           "a token was completed with no document attached to the tree builder — `lxb_html_tree_begin` "
           "attaches one before the first byte of every parse, the document parse and HTML §13.4's fragment "
           "parse alike, so the arena this token's bytes came out of cannot be identified");
    DCHECK(arena == tree->document->dom_document.text,
           "the tokenizer is allocating attribute values out of an arena that is not the text arena of the "
           "document being built — `lxb_html_parse_chunk_prepare` and `lxb_html_parse_fragment_chunk_begin` "
           "are the two entries that set it and both name `doc->text`, so a third entry reached this parse and "
           "the free below would hand the bytes to the wrong allocator");
    dt = lxb_dom_document_doctype(&tree->document->dom_document);

    for (attr = token->attr_first; attr != NULL; attr = attr->next) {
        /* NO VALUE, NO ALLOCATION — or one the DOM has taken, which html_parse_attr_appended records the same
           way, because they are the same statement: this field is non-NULL exactly while these bytes are the
           token's. `lxb_html_tokenizer_state_set_value_m` is the only thing that fills it, and it runs only
           where §13.2.5 reads a quoted or unquoted attribute string — so a bare `<br>` and `<!doctype html>`
           own nothing at all, and an attribute NAME is a `lxb_dom_attr_data_t` id interned in the document's
           `attrs` hash rather than bytes. Absence is the POSITIVE statement that this attribute holds no
           allocation, which is the same statement core/dom/document_type.c reads out of a `lexbor_str_t` whose
           `data` is NULL. */
        if (attr->value == NULL)
            continue;
        DCHECK(node_heap_arena_of(attr->value) == NODE_ARENA_TEXT,
               "a token's attribute value is not an allocation of the agent's TEXT arena — the tokenizer takes "
               "it from `tkz->attrs_mraw`, which core/dom/node_heap.h has made that arena for every document "
               "in this instance, so a value from anywhere else means the parse was set up by something this "
               "engine does not own");
        /* AND §4.6'S DOCTYPE REALLY COPIED IT. Its consumer is the one that takes a token attribute's bytes
           WITHOUT going through `lxb_dom_element_attr_append`, so the claim above cannot see it:
           `lxb_html_token_doctype_parse` runs `lexbor_str_init` + `lexbor_str_append` into
           `owner_document->mraw`, and the doctype node's ids are therefore a DIFFERENT address holding the
           same bytes. The day that becomes an adoption this free is a use-after-free on a live node and this
           is where it stops. A token processed in a mode that ignores it built no doctype at all, and `dt` is
           then the document's earlier one or none — either way it does not name these bytes. */
        DCHECK(token->tag_id != LXB_TAG__EM_DOCTYPE || dt == NULL ||
               (dt->public_id.data != attr->value && dt->system_id.data != attr->value),
               "the doctype node built from this token holds the TOKEN's own attribute value as one of its "
               "ids — lexbor copied it into the node arena when this component was written, so it has started "
               "adopting instead, and releasing the token's value here would free the live node's bytes");
        (void) lexbor_mraw_free(arena, attr->value);
        attr->value = NULL;
        attr->value_size = 0;
    }
}

static lxb_html_token_t *html_parse_token_done(lxb_html_tokenizer_t *tkz, lxb_html_token_t *token, void *ctx)
{
    lxb_html_tree_t *tree = (lxb_html_tree_t *)ctx;
    lxb_html_token_t *prev, *out;
    lxb_dom_node_t *script_node, *style_node;

    DCHECK(g_lxb_token_done != NULL,
           "a token reached this component before any parser handed over lexbor's own token-done callback — "
           "the capture happens at html_parse_new_parser and there is no other way to be installed");
    DCHECK(token != NULL && ctx != NULL, "a token-done callback was reached with no token or no tree builder");
    DCHECK(tree->document != NULL,
           "a token reached tree construction with no document attached to the tree builder — see the same "
           "statement in html_parse_release_token, which cannot then name the arena either");
    /* THE CLAIM HAS TO BE INSTALLED ON THE DOCUMENT THE APPEND WILL READ IT OFF, which is the one
       `lxb_dom_document_owner` resolves — §13.4's temporary fragment document is INHERITED and lexbor's init
       resets its own table to the empty default, while stamping every element and every Attr it makes with the
       real document. Asserted here rather than installed here, and on every token rather than at the parse's
       start, because this is the line that would otherwise release a LIVE Attr's bytes. */
    DCHECK(html_parse_owns_token_values_of(lxb_dom_document_owner(&tree->document->dom_document)),
           "a document is being parsed into whose node-callback table is not this component's — every "
           "adoption `lxb_html_tree_append_attributes` performs would go unseen, and the release below would "
           "hand the DOM's own attribute values back to the allocator underneath live Attr nodes; the install "
           "belongs at dom_document_create, which is the one place a Document is made");
    /* TREE CONSTRUCTION FIRST, ALWAYS. The release below is only correct AFTER lexbor has consumed the token:
       `lxb_html_tree_token_callback` runs `lxb_html_tree_insertion_mode`, whose loop reprocesses the token
       until a mode consumes it, and it is that pass which either adopts each value (claimed as it happens) or
       leaves it with nothing naming it. A failing inner callback (it returns NULL and sets `tkz->status`) has
       abandoned the token rather than freed it, so the release is right on that path too — the token's
       attributes are still exactly as the tokenizer and the claim left them. */
    /* §13.2.6.4.8's SUBJECT, TAKEN BEFORE THE POP. "Let script be the current node (which will be a script
       element). Pop the current node off the stack of open elements." — so the element is reachable as the
       current node only until tree construction runs, and the step that USES it ("prepare the script element
       script") comes after. This is the same shape as the token bracket below it and for the same reason: a
       fact that is true on one side of a call and needed on the other.
       THE CURRENT NODE BEING A `script` IS WHAT IDENTIFIES THE MODE, which is why `tree->mode` is not compared
       against anything. A `script` element is on the stack of open elements only between §13.2.6.2's generic
       raw text element parsing, which switches the insertion mode to "text", and the pop below — so a
       `</script>` token standing on one IS §13.2.6.4.8, and a stray `</script>` in any other mode is standing
       on something else and takes that mode's ignore rule. */
    script_node = style_node = NULL;
    /* HTML §4.2.6's first trigger, taken the same way: a `style` is the current node only in "text" mode
       (§13.2.6.2's generic raw text element parsing), where its end tag and end-of-file pop it. */
    if (token->tag_id == LXB_TAG_STYLE || token->tag_id == LXB_TAG__END_OF_FILE) {
        lxb_dom_node_t *cur = lxb_html_tree_current_node(tree);

        if (cur != NULL && cur->type == LXB_DOM_NODE_TYPE_ELEMENT && cur->local_name == LXB_TAG_STYLE &&
            cur->ns == LXB_NS_HTML &&
            (token->tag_id == LXB_TAG__END_OF_FILE || (token->type & LXB_HTML_TOKEN_TYPE_CLOSE)))
            style_node = cur;
    }
    if (token->tag_id == LXB_TAG_SCRIPT || token->tag_id == LXB_TAG__END_OF_FILE) {
        lxb_dom_node_t *cur = lxb_html_tree_current_node(tree);

        /* THE HTML NAMESPACE, AND THE OTHER ONE IS A DIFFERENT SECTION RATHER THAN AN OMISSION. §13.2.6.5 "The
           rules for parsing tokens in foreign content" has its own row — "An end tag whose tag name is
           `script`, if the current node is an SVG script element" — whose last step is "Process the SVG script
           element according to the SVG rules", not §4.12.1. Routing an SVG `script` through this line would be
           citing a section that does not say what the code does. */
        if (cur != NULL && cur->type == LXB_DOM_NODE_TYPE_ELEMENT && cur->local_name == LXB_TAG_SCRIPT &&
            cur->ns == LXB_NS_HTML &&
            (token->tag_id == LXB_TAG__END_OF_FILE || (token->type & LXB_HTML_TOKEN_TYPE_CLOSE)))
            script_node = cur;
    }
    /* HTML §13.2.6.4.8 'The "text" insertion mode', an end tag whose tag name is "script", step 1: "If the active
       speculative HTML parser is null and the JavaScript execution context stack is empty, then perform a
       microtask checkpoint", before the pop. A load's driver performs it, so the tokenizer stops before this
       token's tree construction and the run hands the token back once the checkpoint has run
       (html_parse_script_end_resume). */
    if (script_node != NULL && token->tag_id != LXB_TAG__END_OF_FILE &&
        g_checkpointing == lxb_dom_interface_document(tree->document)) {
        DCHECK(!lxb_html_tree_is_fragment(tree) && !g_stopped_at_script_end,
               "a fragment parse, or a second `script` end tag in one write, stopped for a load's checkpoint");
        g_stopped_at_script_end = true;
        tkz->pause = true;
        html_parse_release_token(tkz, token, tree);
        return token;
    }
    prev = g_token_in_construction;
    g_token_in_construction = token;
    out = g_lxb_token_done(tkz, token, ctx);
    DCHECK(g_token_in_construction == token,
           "the token this call published is not the one standing when tree construction returned — the "
           "publish and the restore are one bracket, so a mismatch means something unwound out of the middle "
           "of it and the next claim would clear a field belonging to another parse");
    g_token_in_construction = prev;
    html_parse_release_token(tkz, token, tree);
    /* …AND NOW §13.2.6.4.8'S REMAINING STEPS, in the section's own order: the pop, the mode restore and the
     * insertion-point save/restore have all happened inside the call above, and what is left is the one step
     * this engine has to perform for itself.
     *
     * IT IS AFTER THE TOKEN RELEASE and that is not an accident either: the release hands back attribute values
     * nothing adopted, and `prepare` reads the element's ADOPTED `src` and `type` off the DOM. Doing it the
     * other way round would have prepare running while the token still owns bytes the release is about to free,
     * which is a window with no reason to exist.
     *
     * WHY A WRITTEN `<script>` MUST REACH THIS AT ALL, given that §8.4.3 "document.write()" explicitly permits
     * the opposite ("User agents are explicitly allowed to avoid executing script elements inserted via this
     * method"): CLAUDE.md's §Boot names the case — "Code-loading async ALWAYS executes (`await import(x)`, a
     * chunk `fetch().then(eval)`, a `document.write`'d `<script>`)". The permission makes the omission
     * SPEC-LEGAL, which is exactly why nothing in this tree could ever have reported it: no crash, no failing
     * subtest, no column. A written script is conditionally-loaded JS in its purest form — code that exists
     * only if a branch reached the write — and it is the solver half that the silence costs. */
    /* A FRAGMENT PARSE MARKS ITS SCRIPTS AT THE PARSE BOUNDARY AND NOT HERE, WHICH IS WHY THE TEST IS AT THE
       CALL AND NOT INSIDE EITHER ENTRY. Whatever §13.2.4.5 "Other parsing state flags"' parser scripting mode
       is, a §13.4 fragment parse's `script` elements are stamped by `html_script_parsed` over the FINISHED
       tree — one writer, which is also what reaches the SVG `script` elements §13.2.6.5 puts outside this
       line's namespace. What this test buys is the only thing that stamp's timing could not: that the two
       entries below never run for a §13.4 tree at all, and so cannot prepare a fragment's script in the window
       before that walk. It is `lxb_html_tree_is_fragment` and not a scripting-mode test, and that is the
       point — the mode decides WHAT the stamp is, never WHO applies it.
       WHICH MODE A FRAGMENT PARSE TAKES IS THE MEMBER'S TO SAY, AND TWO OF THEM SAY FRAGMENT. This comment
       used to claim there was exactly one such site and that `createContextualFragment` was not it, quoting a
       last step — "the fragment parsing algorithm steps with element and compliantString" — that the standard
       no longer has. HTML §8.5.8 "The createContextualFragment() method" step 7 reads "Return the result of
       invoking the fragment parsing algorithm steps with element, compliantString, and Fragment", and
       §13.2.4.5 names the member outright in its own definition of the mode: "Fragment — Scripts are executed
       as soon as they are inserted into the document as part of a the HTML fragment parsing algorithm,
       ignoring async and defer attributes. THIS MODE IS USED BY createContextualFragment()." The second site
       is §8.6.4 "Sanitization algorithms"' set and filter HTML steps 5-6 ("Let scriptingMode be Inert. If
       options["runScripts"] is true: 1. Assert: safe is false. 2. Set scriptingMode to Fragment"). Both are
       carried as `scripting` on core/html/fragment_parser.h's FragmentParse, stated by the member.
       THE LESSON THAT SURVIVES IS THE ONE THE OLD TEXT DREW AND THEN FELL TO: a cited step quoted from
       recollection reads as authoritative and is worse than no citation. Verify against the section's own
       text, which is why every quotation here is verbatim. */
    /* AND NOT AT ALL IF TREE CONSTRUCTION FAILED. `lxb_html_tree_token_callback` answers NULL and sets
       `tkz->status` on an allocation failure, which leaves the element's place in the tree unfinished — the
       caller CHECKs that status and aborts, so what this test buys is that the abort happens with nothing
       queued rather than after a program was seeded out of a parse that did not complete. */
    if (script_node != NULL && out != NULL && !lxb_html_tree_is_fragment(tree)) {
        if (token->tag_id == LXB_TAG__END_OF_FILE) html_script_end_of_file(script_node);
        else                                       html_script_parser_inserted(script_node);
    }
    /* HTML §4.2.6's first trigger. A load's driver rests inside update a style block, so its tokenizer stops
       after this token and the driver steps the sheet's build; any other parse updates the block here. */
    if (style_node != NULL && out != NULL && !lxb_html_tree_is_fragment(tree)) {
        if (g_checkpointing == lxb_dom_interface_document(tree->document) &&
            html_style_element_parser_pop_updates(style_node)) {
            DCHECK(g_popped_style == NULL && !tkz->pause,
                   "a load's tokenizer stopped for a `style` pop while already stopped for another reason");
            g_popped_style = style_node;
            tkz->pause = true;
        } else {
            html_style_element_parser_popped(style_node);
        }
    }
    return out;
}

lxb_html_parser_t *html_parse_new_parser(void)
{
    lxb_html_parser_t *parser = lxb_html_parser_create();
    lxb_html_tokenizer_token_f inner;
    void *inner_ctx;

    /* HTML §13.2.6 "Tree construction"'s DOM WRITER, INSTALLED WHERE A PARSER IS MADE — the same reason the
       token-done wrapper is installed here and not at each parse: `lxb_html_document_parse` creates the parser
       it uses, so a call that reached lexbor's entry directly would get a tree builder writing the document
       through the vendor's own table, where no delta can see it. This is the one line every parse in this
       engine passes, so there is no parse left to forget. Idempotent by construction — one process-wide table
       whose address does not change — and asserted from the other side on every parse open. */
    dom_cow_install_tree_construction();
    document_name_index_install();   /* the tree a parse builds is observed from its first node */
    DCHECK(dom_cow_owns_tree_construction(),
           "installing this engine's §13.2.6 DOM writer did not take — the table is one process-wide pointer "
           "and this is the line that sets it, so a mismatch here means a second component is competing for "
           "tree construction's writes and the two have to be composed rather than one silently dropped");

    if (parser == NULL)
        return NULL;
    if (lxb_html_parser_init(parser) != LXB_STATUS_OK) {
        /* lexbor's own `lxb_html_document_parser_prepare` unwinds a failed init exactly this way, and
           `lxb_html_parser_destroy` is written for a half-built parser (each piece destroys NULL as a no-op). */
        (void) lxb_html_parser_destroy(parser);
        return NULL;
    }

    /* AFTER `lxb_html_parser_init`, WHICH IS WHERE THE CALLBACK TO WRAP COMES FROM. `lxb_html_tokenizer_init`
       leaves an identity callback on the tokenizer and `lxb_html_tree_init` — called by parser init, with the
       parser's tree — replaces it with the tree builder's. Installing before that would capture the identity
       one and then be overwritten, which is the one ordering mistake this sequence can make. */
    inner = parser->tkz->callback_token_done;
    inner_ctx = lxb_html_tokenizer_callback_token_done_ctx(parser->tkz);
    DCHECK(inner != html_parse_token_done,
           "a parser fresh out of `lxb_html_parser_init` already has this component's callback on it — the "
           "install runs exactly once, at the parser's creation, and a second would wrap this component "
           "around itself and release each token's values twice");
    DCHECK(inner_ctx == parser->tree,
           "the callback this component is about to wrap is not the tree builder's — `lxb_html_tree_init` "
           "points a tokenizer's token-done callback at the tree it initialises, so a context that is not "
           "that tree means the wrap would hand every token of this parse to a stranger");
    DCHECK(g_lxb_token_done == NULL || g_lxb_token_done == inner,
           "two different lexbor token-done callbacks reached this component — `lxb_html_tree_token_callback` "
           "is one static function that `lxb_html_tree_init` installs on every tree, so a second one means the "
           "inner callback has to be held per tokenizer instead of once for the program");
    if (g_lxb_token_done == NULL) g_lxb_token_done = inner;   /* once, at the first parser: no flow writes it */
    lxb_html_tokenizer_callback_token_done_set(parser->tkz, html_parse_token_done, inner_ctx);
    return parser;
}

bool html_parse_stream_open(const lxb_dom_document_t *doc)
{
    DCHECK(doc != NULL, "whether a parser takes bytes was asked of no document");
    /* No parser: nothing has opened a stream on this document. Otherwise lexbor's PROCESS stage is the window in
       which `lxb_html_parse_chunk_process` accepts bytes; `chunk_end` and an abort leave it, and ERROR takes none. */
    return doc->parser != NULL && ((const lxb_html_parser_t *)doc->parser)->state == LXB_HTML_PARSER_STATE_PROCESS;
}

lxb_status_t html_parse_document_open(lxb_html_document_t *document, DomParseRootKind root_kind,
                                      HtmlScriptingMode scripting, bool allow_declarative_shadow_roots,
                                      const lxb_char_t *html, size_t size)
{
    lxb_html_document_opt_t opt;
    lxb_dom_document_t *doc;
    lxb_status_t st;

    DCHECK(document != NULL, "no document was parsed");
    DCHECK(scripting == HTML_SCRIPTING_ENABLED || scripting == HTML_SCRIPTING_DISABLED,
           "an HTML parse was opened with a scripting mode that is neither of HTML §13.2.4.5's — the flag is "
           "the caller's statement about the Document it is parsing into, and a third value is a caller that "
           "never made one");
    DCHECK(html != NULL,
           "a document was parsed from a NULL pointer — an empty parse is a zero SIZE over a real pointer, "
           "which is what lexbor's chunk process takes and what every caller here already builds");
    /* ONCE PER DOCUMENT, AND THIS IS THE ONE LINE THAT CAN SAY SO. `lxb_html_document_parse` opens by cleaning
       a document whose ready state is past LOADING, and `lxb_dom_document_clean` runs `lexbor_mraw_clean` over
       `mraw` and `text` — which core/dom/node_heap.h has made the AGENT'S. A second parse of one document
       would therefore hand back every chunk of every OTHER document in this instance while their trees still
       point into them, with no crash site of its own. Upstream is safe because the arenas are the document's.
       A re-parse builds a NEW document; there is nothing to fix inside this one. */
    DCHECK(document->ready_state == LXB_HTML_DOCUMENT_READY_STATE_UNDEF ||
           document->ready_state == LXB_HTML_DOCUMENT_READY_STATE_LOADING,
           "a document that has already been parsed is being parsed again — lexbor cleans it first and that "
           "clean empties the AGENT's two DOM arenas, so every node of every other document in this instance "
           "would be returned to the allocator with its tree still naming it; parse into a new document");
    /* AN OPEN IS A PARSE THAT STARTS FROM NOTHING, and that is what this asserts — for BOTH declarations, for
       two different reasons.
       A PRIVATE parse's declaration is the caller's statement that it created this Document in the same
       uninterrupted operation, so a target that already carries a tree falsifies the declaration itself:
       somebody built that tree, and "no other flow can reach it" is then a claim about a document with a
       history. A SHARED parse's target is the ACTIVE document, and §8.4.3 "document.write()" does not reach a
       written document through here at all — its step 10 inserts into the input stream of a parse that is
       ALREADY OPEN, which is html_parse_document_write. So neither kind has a caller that opens a second parse
       over standing markup, and the day one appears it is a document being parsed twice rather than a capture
       question.
       WHAT CHANGED UNDER THIS LINE is that the capture question is no longer decided HERE. §13.2.6's writes go
       through one interposable table and solver/dom_cow.h installs itself as the implementation (asserted
       below); the parse DECLARES whose tree it builds, and dom_cow.c's members route a private parse's writes
       raw and a shared parse's through the delta. This line no longer stands in for that decision. */
    DCHECK(lxb_dom_interface_node(document)->first_child == NULL,
           "an HTML parse was OPENED on a document that already has a tree — a private parse's declaration says "
           "its caller created this Document a statement ago, which a standing tree contradicts, and the active "
           "document's own parse is re-entered through html_parse_document_write (§8.4.3 step 10) rather than "
           "opened a second time. Parse into a new document");
    doc = lxb_dom_interface_document(document);
    if (doc->parser == NULL) {
        /* THE CREATION LEXBOR WOULD HAVE MADE, MADE HERE. `lxb_html_document_parser_prepare` is static and
           does exactly this when the field is NULL — `lxb_html_parser_create` + `lxb_html_parser_init`, whose
           `keep_duplicate` it then re-sets to the value init already gave it — and having made it here, its
           `doc->parser != NULL` arm reuses this one. The document keeps ownership either way:
           `lxb_html_document_interface_destroy` unrefs the field. */
        doc->parser = html_parse_new_parser();
        CHECK(doc->parser != NULL,
              "html-parse-oom: a document's HTML parser could not be created, so the document cannot be "
              "parsed at all — every flow in this instance reads the DOM this parse produces");
    }
    /* AND THAT §13.2.6's WRITES COME TO THIS ENGINE AT ALL — asked HERE, after the parser is resolved, because
       a document that already carried one got it from somewhere and the install rides parser creation. A tree
       builder still writing through lexbor's own DOM table produces a document whose text no delta ever saw,
       and there is no later point at which that becomes visible, so it is asked before the first token rather
       than discovered from a wrong answer. */
    DCHECK(dom_cow_owns_tree_construction(),
           "an HTML parse was opened while §13.2.6 tree construction was still writing through lexbor's own "
           "DOM table — every character token this parse merges into an existing Text node is then a write the "
           "running flow's delta cannot revert; dom_cow_install_tree_construction runs at html_parse_new_parser, "
           "so something replaced the table after this component installed it");
    /* …AND WHOSE TREE THIS PARSE BUILDS, stated before its first token. The declaration is keyed on the TREE
       BUILDER, which is what every one of §13.2.6's writes carries, and it stands until §13.2.7 "The end"
       releases it in html_parse_document_close — so it survives a parse that suspends between chunks, which
       §8.4.3 "document.write()" step 11 re-enters. */
    dom_cow_parse_declare(((lxb_html_parser_t *)doc->parser)->tree,
                          lxb_dom_interface_node(document), root_kind);
    /* HTML §13.2.4.5's SCRIPTING FLAG, set before the first token because that section fixes it "when the
       parser was created" and §13.2.6's insertion modes read it per token. lexbor holds it on the document and
       DEFAULTS IT TO FALSE, which is why the absence of this line was not a hole a reader could see: every
       document this engine parsed answered §13.2.6.4.7's `noscript` rule as if scripting were Disabled, while
       the engine ran that document's scripts. core/html/html_parse.h's HtmlScriptingMode states the whole
       argument, including why this cannot be derived from `root_kind` and why the Document cannot be asked.
       IT MOVES MORE THAN ONE SECTION AND THAT IS THE POINT. §13.2.6.4.4 'The "in head" insertion mode' takes
       its `noscript` arm on this flag too, and §13.2.6.4.5 'The "in head noscript" insertion mode' is the mode
       reached only when it is Disabled — so an Enabled document no longer enters that mode at all. Both have
       been running their Disabled arms for every document this engine has ever parsed, so the first Enabled
       run is the FIRST HONEST MEASUREMENT of them rather than a regression, and a failure there is the work
       queue (CLAUDE.md §a directory that ABORTS is not better than one reporting errors).

       THERE ARE THREE PLACES CALLED `scripting` AND ONLY THIS ONE IS READ BY TREE CONSTRUCTION. The other two
       have public setters, compile clean, and do NOTHING — which is a write with no reader, the same defect
       this line exists to end, one layer down. Traced rather than assumed, in this checkout's own lexbor:
         - `document->dom_document.scripting` (what `lxb_html_document_scripting_set` writes) is read at
           tree/insertion_mode/in_body.c's `tree->document->dom_document.scripting == false` — §13.2.6.4.7's
           `noscript` rule — and at tree/insertion_mode/in_head.c's for §13.2.6.4.4. This is the flag.
         - `tree->scripting` (`lxb_html_tree_scripting_set`) is declared in tree.h and NOTHING under tree/
           reads it. Setting it changes no insertion mode.
         - `parser->tree->scripting` (`lxb_html_parser_scripting_set`) is that same field by another route,
           so it is the same nothing.
       AND TWO PLACES COPY TREE→DOCUMENT, NEITHER ON THIS PATH — both would silently overwrite what is set
       here if it were. `lxb_html_parse_chunk_begin(parser)` does it for the document IT creates, and this
       engine calls `lxb_html_document_parse_chunk_begin(document)` instead, which takes an existing document
       and reaches `lxb_html_parse_chunk_prepare` → `lxb_html_tree_begin`, whose whole body is
       `tree->document = document` plus the tokenizer begin. `lxb_html_parse_fragment_chunk_begin` does it for
       §13.4's temporary document — which is why the FRAGMENT path is Inert without anything here saying so,
       and core/dom/element.c already states that it wants exactly that. So a future switch to the
       parser-flavoured entry, or a fragment parse that starts wanting a real flag, must set
       `parser->tree->scripting` and not this — and would be silently wrong if it copied this line.
       `lxb_dom_document_clean` does not touch the field, and the ready-state DCHECK above means chunk_begin
       does not clean this document anyway.
       WRITTEN THROUGH LEXBOR'S OWN SETTER rather than by reaching into the struct: it is the established
       spelling, and it is the one that stops this line naming a member path that can move under it. */
    lxb_html_document_scripting_set(document, scripting == HTML_SCRIPTING_ENABLED);
    /* HTML §13.2.4.5's allow declarative shadow roots, per parser: a Document's parser is reused by §8.4.1's
       document open steps, whose new parser has it false, so every open writes it. */
    ((lxb_html_parser_t *)doc->parser)->tree->allow_declarative_shadow_roots = allow_declarative_shadow_roots;
    /* THE `opt` BRACKET IS LEXBOR'S OWN AND IS KEPT BYTE-FOR-BYTE. `lxb_html_document_parse` saves
       `document->opt` across the prepare and the chunk and writes it back on BOTH its exits, while
       `lxb_html_document_parse_chunk_begin` — the entry this pair is built out of — does not. Dropping it
       would make an open-then-close parse answer differently from the one-shot one it replaces, which is
       exactly the silent divergence a re-expression must not introduce. */
    opt = document->opt;
    st = lxb_html_document_parse_chunk_begin(document);
    if (st == LXB_STATUS_OK) {
        ThreadWorkSpan tw;

        thread_work_begin(&tw);
        st = lxb_html_document_parse_chunk(document, html, size);
        thread_work_end(&tw, THREAD_WORK_HTML_PARSE, size);
        thread_work_charge(THREAD_WORK_HTML_PARSE, size);
    }
    document->opt = opt;
    DCHECK(st != LXB_STATUS_OK || html_parse_stream_open(doc),
           "a document parse that lexbor reported OK left no live input stream behind it — §13.2.3.5's "
           "insertion point is the parser standing in PROCESS, which is what `lxb_html_parse_chunk_prepare` "
           "puts it in and only `chunk_end` takes it out of, so an OK status with the stream already shut "
           "means something closed this parse between the two calls above");
    /* A PARSE THAT NEVER BEGAN HAS NO END TO RELEASE AT. `html_parse_document` returns without closing on a
       non-OK status — lexbor's own `goto failed` — so the declaration made above would stand for a parse that
       is over, and the next parser allocated at this tree's address would find it and be called somebody
       else's document. The declaration is released with the parse that owns it, on both exits. */
    if (st != LXB_STATUS_OK)
        dom_cow_parse_release(((lxb_html_parser_t *)doc->parser)->tree);
    return st;
}

lxb_status_t html_parse_document_write(lxb_html_document_t *document, const lxb_char_t *text, size_t size)
{
    lxb_status_t st;

    DCHECK(document != NULL, "§8.4.3 steps 10-11 were reached with no document to write into");
    DCHECK(text != NULL,
           "§8.4.3 steps 10-11 were handed a NULL pointer — the standard's `string` is always a string, and an "
           "empty write is a zero SIZE over a real pointer exactly as an empty parse is");
    /* The callers decide the insertion point first: §8.4.3 step 9 asks the Document's parser record
       (core/html/document_open.h), and §7.5.2 and §7.5.4 fill a stream their load opened. */
    DCHECK(html_parse_stream_open(lxb_dom_interface_document(document)),
           "bytes were inserted into a document whose parser takes none — a §8.4.3 write whose step 9 did not "
           "establish an open stream, or a §7.5.4 fill whose open did not report its failure");
    {
        ThreadWorkSpan tw;
        const lxb_html_tokenizer_t *tkz =
            ((lxb_html_parser_t *)lxb_dom_interface_document(document)->parser)->tkz;
        size_t used;

        thread_work_begin(&tw);
        st = lxb_html_document_parse_chunk(document, text, size);
        /* A paused parse consumed a prefix; the rest is charged when it is written. */
        used = tkz->pause ? (size_t)(tkz->paused_at - text) : size;
        thread_work_end(&tw, THREAD_WORK_HTML_PARSE, used);
        thread_work_charge(THREAD_WORK_HTML_PARSE, used);
    }
    /* A `CHECK` and not a `DCHECK`: §13.2 tokenization and tree
       construction are error-RECOVERING and define no input they reject, so a non-OK status here is the
       allocation floor — and a markup sink that silently dropped its markup in release would be a document
       this engine reports on having never built. */
    CHECK(st == LXB_STATUS_OK,
          "html-parse-oom: the markup a document wrote into its own input stream could not be tokenized — "
          "§13.2 rejects no input, so this is memory, and continuing would analyse a document the page's own "
          "`document.write` was supposed to have built");
    return st;
}

/* The one parse whose caller runs a paused script (html_parse_document_write_to_script's span), and the script
   it paused at. A parse is not re-entered while this is set: the door that pauses runs no page code. */
STATIC_ACTIVATION static lxb_dom_document_t *g_pausable;
STATIC_ACTIVATION static ScriptImmediate g_paused_script;

void html_parse_pause_at_script(lxb_dom_node_t *script, ScriptImmediate *imm)
{
    lxb_dom_document_t *doc;

    DCHECK(script != NULL && imm != NULL && html_script_immediate_owed(imm) && imm->el == lxb_dom_interface_element(script),
           "the parser was asked to pause for a script with no report, or for a report about another element");
    doc = script->owner_document;
    if (g_pausable != doc) {
        DFAIL("HTML §13.2.6.4.8 'The \"text\" insertion mode': a parse with no caller to run the script reached "
              "a script end tag whose preparation owes an immediate execution. Give that parse's driver the "
              "pausable write (html_parse_document_write_to_script) and a stage that runs the script");
        html_script_immediate_free(imm);
        return;
    }
    DCHECK(!html_script_immediate_owed(&g_paused_script),
           "a second script paused one parse — the tokenizer stops after the state that emitted the first");
    g_paused_script = *imm;
    *imm = (ScriptImmediate)SCRIPT_IMMEDIATE_EMPTY;
    ((lxb_html_parser_t *)doc->parser)->tkz->pause = true;
}

/* The pausable write. `at_script_end` is NULL for a write inside running script (§8.4.3), and otherwise the
   load run's flag, raised when the tokenizer stopped before a `script` end tag for the driver's checkpoint;
   `popped_style` is then the run's, set when it stopped after a `style` pop for the driver's sheet build. */
static size_t html_parse_write_to_pause(lxb_html_document_t *document, const lxb_char_t *text, size_t size,
                                        ScriptImmediate *script, bool *at_script_end, lxb_dom_node_t **popped_style)
{
    lxb_dom_document_t *doc = lxb_dom_interface_document(document);
    lxb_html_tokenizer_t *tkz;
    size_t consumed;

    DCHECK(script != NULL && !html_script_immediate_owed(script), "a pausable write was handed a report that is already full");
    DCHECK(g_pausable == NULL && !html_script_immediate_owed(&g_paused_script) && g_checkpointing == NULL &&
           g_popped_style == NULL && (at_script_end == NULL) == (popped_style == NULL),
           "a pausable write began inside another — a paused script runs after its write returns, never inside it");
    g_pausable = doc;
    g_checkpointing = at_script_end ? doc : NULL;
    html_parse_document_write(document, text, size);
    g_pausable = NULL;
    g_checkpointing = NULL;
    tkz = ((lxb_html_parser_t *)doc->parser)->tkz;
    if (!tkz->pause) {
        DCHECK(!html_script_immediate_owed(&g_paused_script) && !g_stopped_at_script_end && g_popped_style == NULL,
               "a script paused the parse, a `script` end tag or a `style` pop stopped it, and the tokenizer did "
               "not stop");
        return size;
    }
    DCHECK((int)html_script_immediate_owed(&g_paused_script) + (int)g_stopped_at_script_end +
           (int)(g_popped_style != NULL) == 1 && tkz->paused_at >= text && tkz->paused_at <= text + size,
           "the tokenizer stopped for none or more than one of a paused script, a `script` end tag and a `style` "
           "pop, or outside the bytes it was handed");
    /* HTML §13.2.6.4.8's "just before the next input character" is a token boundary: the script end tag was the
       last token emitted, so the remainder resumes as a new chunk. */
    DCHECK(tkz->token->attr_first == NULL && tkz->pos == tkz->start,
           "the tokenizer paused inside a token — the pause is raised by the script end tag's own emission");
    consumed = (size_t)(tkz->paused_at - text);
    if (g_stopped_at_script_end) {
        *at_script_end = true;
        g_stopped_at_script_end = false;
    } else if (g_popped_style != NULL) {
        *popped_style = g_popped_style;
        g_popped_style = NULL;
    } else {
        *script = g_paused_script;
        memset(&g_paused_script, 0, sizeof g_paused_script);   /* SCRIPT_TYPE_NONE is 0: the empty report */
    }
    tkz->pause = false;
    return consumed;
}

size_t html_parse_document_write_to_script(lxb_html_document_t *document, const lxb_char_t *text, size_t size,
                                           ScriptImmediate *script)
{
    return html_parse_write_to_pause(document, text, size, script, NULL, NULL);
}

/* §13.2.6.4.8's "script" end tag after its step 1: the token the tokenizer stopped before goes to tree
   construction (the pop, the insertion mode, "prepare the script element"), and `script` holds the report when
   the preparation owes an immediate execution. The token is rebuilt from what a `script` end tag is: the
   tokenizer cleaned its record after the stop, and an end tag's attributes are never adopted. */
static void html_parse_script_end_resume(lxb_html_document_t *document, ScriptImmediate *script)
{
    lxb_dom_document_t *doc = lxb_dom_interface_document(document);
    lxb_html_tokenizer_t *tkz = ((lxb_html_parser_t *)doc->parser)->tkz;
    lxb_html_token_t *token = tkz->token, *out;

    DCHECK(g_pausable == NULL && !html_script_immediate_owed(&g_paused_script) && g_checkpointing == NULL,
           "a load's `script` end tag was resumed inside a pausable write");
    DCHECK(token->tag_id == LXB_TAG__UNDEF && token->attr_first == NULL && tkz->pos == tkz->start,
           "a load's `script` end tag was resumed with the tokenizer inside another token");
    token->tag_id = LXB_TAG_SCRIPT;
    token->type = LXB_HTML_TOKEN_TYPE_CLOSE;
    g_pausable = doc;
    out = tkz->callback_token_done(tkz, token, lxb_html_tokenizer_callback_token_done_ctx(tkz));
    g_pausable = NULL;
    CHECK(out != NULL, "html-parse-oom: tree construction failed on a load's `script` end tag");
    tkz->token = out;
    lxb_html_token_clean(out);
    DCHECK(tkz->pause == html_script_immediate_owed(&g_paused_script),
           "a `script` end tag's preparation paused the tokenizer with no report, or reported without pausing");
    if (tkz->pause) {
        *script = g_paused_script;
        memset(&g_paused_script, 0, sizeof g_paused_script);
        tkz->pause = false;
    }
}

lxb_status_t html_parse_document_close(lxb_html_document_t *document)
{
    lxb_dom_document_t *doc;
    lxb_status_t st;

    DCHECK(document != NULL, "§13.2.7 \"The end\" was reached with no document");
    doc = lxb_dom_interface_document(document);
    DCHECK(html_parse_stream_open(doc),
           "§13.2.7 \"The end\" was reached for a document whose input stream is not open — the close is the "
           "ONE moment the insertion point becomes undefined, so a second one would hand lexbor a parser in "
           "the END stage, which answers LXB_STATUS_ERROR_WRONG_STAGE and emits no EOF token at all");
    /* THE EOF TOKEN IS A §13.2.6 WRITE LIKE ANY OTHER — §13.2.6.4.1 'The "initial" insertion mode' onwards
       build `html`, `head` and `body` out of it when the source produced none — so the parse's declaration is
       released AFTER the close and not before it. */
    st = lxb_html_document_parse_chunk_end(document);
    dom_cow_parse_release(((lxb_html_parser_t *)doc->parser)->tree);
    return st;
}

void html_parse_document_abort(lxb_html_document_t *document)
{
    lxb_dom_document_t *doc;
    lxb_status_t st;

    DCHECK(document != NULL && html_parse_stream_open(lxb_dom_interface_document(document)),
           "a parser was aborted over a document whose input stream is not open — abort a parser asserts its "
           "parser's aborted is false, and a stream already at its end has no parser left to abort");
    doc = lxb_dom_interface_document(document);
    st = lxb_html_parse_chunk_abort((lxb_html_parser_t *)doc->parser);
    dom_cow_parse_release(((lxb_html_parser_t *)doc->parser)->tree);
    /* A pop's callbacks are this engine's element steps, which allocate and fail only at the memory floor. */
    CHECK(st == LXB_STATUS_OK, "html-parse-oom: popping an aborted parser's stack of open elements failed");
}

/* What a run is between two fills: the Document, the input, how far into it the stream has been filled, and the
   open's status (a run whose open failed has no EOF to emit). */
struct HtmlParseRun {
    lxb_html_document_t *document;
    const lxb_char_t    *html;
    size_t               len, off;
    lxb_status_t         st;
    bool                 at_script_end;   /* stopped before a `script` end tag, for the driver's checkpoint */
    lxb_dom_node_t      *popped_style;    /* stopped after this `style`'s pop, for the driver's sheet build */
};

HtmlParseRun *html_parse_run_begin(lxb_html_document_t *document, DomParseRootKind root_kind,
                                   HtmlScriptingMode scripting, bool allow_declarative_shadow_roots,
                                   const lxb_char_t *html, size_t size)
{
    HtmlParseRun *r;

    DCHECK(document != NULL && html != NULL,
           "an HTML parse run began with no Document or a NULL input; an empty input is a zero size over a "
           "real pointer");
    r = lexbor_malloc(sizeof *r);
    CHECK(r != NULL, "html-parse-oom: an HTML parse run could not be allocated");
    r->document = document;
    r->html = html;
    r->len = size;
    r->off = 0;
    r->at_script_end = false;
    r->popped_style = NULL;
    /* The stream opens holding nothing; the bytes arrive through `step`. */
    r->st = html_parse_document_open(document, root_kind, scripting, allow_declarative_shadow_roots, html, 0);
    return r;
}

bool html_parse_run_ended(const HtmlParseRun *run)
{
    DCHECK(run != NULL, "html_parse_run_ended was asked of no run");
    return run->st != LXB_STATUS_OK || (run->off == run->len && !run->at_script_end);
}

bool html_parse_run_at_script_end(const HtmlParseRun *run)
{
    DCHECK(run != NULL, "html_parse_run_at_script_end was asked of no run");
    return run->at_script_end;
}

lxb_dom_node_t *html_parse_run_take_popped_style(HtmlParseRun *run)
{
    lxb_dom_node_t *n;

    DCHECK(run != NULL, "html_parse_run_take_popped_style was asked of no run");
    n = run->popped_style;
    run->popped_style = NULL;
    return n;
}

void html_parse_run_step(HtmlParseRun *run)
{
    size_t n;

    DCHECK(run != NULL && !html_parse_run_ended(run) && !run->at_script_end,
           "an HTML parse run was stepped after its input was filled, or by a driver with no checkpoint; "
           "html_parse_run_ended is the driver's test");
    /* The last fill is short: `ended` is off == len and this runs only when it is false. */
    n = rest_unit_items(REST_UNIT_INPUT_BYTES);
    if (n > run->len - run->off)
        n = run->len - run->off;
    html_parse_document_write(run->document, run->html + run->off, n);
    run->off += n;
}

void html_parse_run_step_to_script(HtmlParseRun *run, ScriptImmediate *script)
{
    size_t n;

    DCHECK(run != NULL && !html_parse_run_ended(run) && run->popped_style == NULL,
           "an HTML parse run was stepped after its input was filled, or before its driver took the `style` it "
           "stopped after; html_parse_run_ended is the driver's test");
    if (run->at_script_end) {
        run->at_script_end = false;
        html_parse_script_end_resume(run->document, script);
        if (html_script_immediate_owed(script) || run->off == run->len) return;
    }
    n = rest_unit_items(REST_UNIT_INPUT_BYTES);
    if (n > run->len - run->off)
        n = run->len - run->off;
    run->off += html_parse_write_to_pause(run->document, run->html + run->off, n, script, &run->at_script_end,
                                          &run->popped_style);
}

size_t html_parse_run_step_input_to_script(HtmlParseRun *run, const lxb_char_t *text, size_t size,
                                           ScriptImmediate *script)
{
    size_t n;

    DCHECK(run != NULL && run->st == LXB_STATUS_OK && text != NULL && size > 0 && run->popped_style == NULL,
           "a parse run was stepped over inserted characters with no open stream, no characters, or a `style` "
           "its driver has not taken");
    if (run->at_script_end) {
        run->at_script_end = false;
        html_parse_script_end_resume(run->document, script);
        if (html_script_immediate_owed(script)) return 0;
    }
    n = rest_unit_items(REST_UNIT_INPUT_BYTES);
    if (n > size)
        n = size;
    return html_parse_write_to_pause(run->document, text, n, script, &run->at_script_end, &run->popped_style);
}

HtmlParseRun *html_parse_run_clone(const HtmlParseRun *run)
{
    HtmlParseRun *c;

    DCHECK(run != NULL && run->st == LXB_STATUS_OK && run->popped_style == NULL,
           "a fork copied an HTML parse run that is not filling an open stream, or that holds a `style` pop its "
           "driver takes in the fill that stopped at it");
    c = lexbor_malloc(sizeof *c);
    CHECK(c != NULL, "html-parse-oom: a fork's copy of an HTML parse run could not be allocated");
    *c = *run;
    return c;
}

void html_parse_run_write(const HtmlParseRun *run, JSStepTreePut *put, void *sink)
{
    DCHECK(run != NULL && run->st == LXB_STATUS_OK && run->off <= run->len && run->popped_style == NULL,
           "a flow graph wrote an HTML parse run that is not filling an open stream, or that holds a `style` pop "
           "its driver takes in the fill that stopped at it");
    put(sink, &run->document, sizeof run->document);
    put(sink, &run->html, sizeof run->html);
    put(sink, &run->len, sizeof run->len);
    put(sink, &run->off, sizeof run->off);
    put(sink, &run->at_script_end, sizeof run->at_script_end);
}

HtmlParseRun *html_parse_run_read(JSStepTreeTake *take, void *src)
{
    HtmlParseRun *r = lexbor_malloc(sizeof *r);

    CHECK(r != NULL, "html-parse-oom: an HTML parse run read from a flow graph could not be allocated");
    memcpy(&r->document, take(src, sizeof r->document), sizeof r->document);
    memcpy(&r->html, take(src, sizeof r->html), sizeof r->html);
    memcpy(&r->len, take(src, sizeof r->len), sizeof r->len);
    memcpy(&r->off, take(src, sizeof r->off), sizeof r->off);
    memcpy(&r->at_script_end, take(src, sizeof r->at_script_end), sizeof r->at_script_end);
    r->st = LXB_STATUS_OK;
    r->popped_style = NULL;
    CHECK(r->document != NULL && r->html != NULL && r->off <= r->len,
          "an HTML parse run read from a flow graph names no Document or input, or stands past its input");
    return r;
}

void html_parse_run_release(HtmlParseRun *run)
{
    DCHECK(run != NULL, "html_parse_run_release was asked of no run");
    free(run);
}

void html_parse_document_destroying(lxb_dom_document_t *doc)
{
    DCHECK(doc != NULL, "a Document's destruction was announced for no document");
    if (html_parse_stream_open(doc))
        dom_cow_parse_release(((lxb_html_parser_t *)doc->parser)->tree);
}

lxb_status_t html_parse_run_finish(HtmlParseRun *run)
{
    lxb_status_t st;

    DCHECK(run != NULL && html_parse_run_ended(run),
           "an HTML parse run was finished with input unfilled, which builds a Document out of a prefix of it");
    st = run->st;
    /* A parse that never began has no EOF to emit (`lxb_html_document_parse`'s own `goto failed`). */
    if (st == LXB_STATUS_OK)
        st = html_parse_document_close(run->document);
    free(run);
    return st;
}

void html_parse_run_abort(HtmlParseRun *run)
{
    DCHECK(run != NULL, "html_parse_run_abort was asked of no run");
    /* The stream is shut rather than left open: §13.2.7 also releases the per-flow parse declaration
       solver/dom_cow.h keyed on this parse's tree builder. */
    if (run->st == LXB_STATUS_OK)
        html_parse_document_close(run->document);
    free(run);
}

/* NAMED RESIDUAL: every caller (DOMParser, createHTMLDocument, XHR's responseXML, a navigable's initial
   document, solve_html's oracles) is a C activation that cannot park, so the run is driven to its end here.
   The next diff makes §8.5.1 parseFromString a step member that holds the run and yields between fills. Its
   absence shows as one parseFromString of a large string spanning several quanta of one flow's slice. */
lxb_status_t html_parse_document(lxb_html_document_t *document, DomParseRootKind root_kind,
                                 HtmlScriptingMode scripting, const lxb_char_t *html, size_t size)
{
    HtmlParseRun *run = html_parse_run_begin(document, root_kind, scripting, /*allow_declarative_shadow_roots*/ false,
                                             html, size);

    while (!html_parse_run_ended(run))
        html_parse_run_step(run);
    return html_parse_run_finish(run);
}

bool html_parse_owns_tokens_of(const lxb_dom_document_t *doc)
{
    const lxb_html_parser_t *parser;

    DCHECK(doc != NULL, "the token-ownership question was asked of no document");
    if (doc->parser == NULL)
        return true;
    parser = (const lxb_html_parser_t *)doc->parser;
    DCHECK(parser->tkz != NULL,
           "a document holds an HTML parser with no tokenizer — `lxb_html_parser_init` creates one before "
           "anything else and a parser that failed it is destroyed rather than stored");
    return parser->tkz->callback_token_done == html_parse_token_done;
}
