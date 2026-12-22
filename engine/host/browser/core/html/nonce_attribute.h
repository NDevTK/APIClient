/* HTML §2.5.6 "Nonce attributes" — the `[[CryptographicNonce]]` internal slot, and the four algorithms that
 * write it. See nonce_attribute.c.
 *
 * ONE PROBLEM: `element.nonce` IS NOT A REFLECTION, AND IT WAS DECLARED AS ONE. §2.5.6 states the member in a
 * single sentence — "The nonce IDL attribute must, on getting, return the value of this element's
 * [[CryptographicNonce]]; and on setting, set this element's [[CryptographicNonce]] to the given value" — and
 * then says the quiet part in a note: "Note how the setter for the nonce IDL attribute does not update the
 * corresponding content attribute." A `REFLECT_STRING` row is wrong in BOTH directions against that, which is
 * rarer than the usual wrong-kind defect and is why this file exists rather than a new kind in the reflection
 * enum. The getter answered the content attribute, so an element whose nonce a browser hands back reads as the
 * empty string the moment §2.5.6's own hiding step has blanked that attribute; and the setter WROTE the content
 * attribute, which is precisely the exfiltration channel §2.5.6 exists to close — "meant to prevent
 * exfiltration of the nonce value through mechanisms that can easily read content attributes, such as
 * selectors". A page that does `s.nonce = n` under a CSP got a `[nonce=…]` attribute selector could read.
 *
 * WHY IT MATTERS TO A SOLVER RATHER THAN ONLY TO A CONFORMANCE RUN. The nonce is what decides whether a
 * `<script>` a flow injects RUNS: §@S measures every breakout against the document's CSP, and a `script-src
 * 'nonce-…'` policy admits exactly the elements carrying that value. So which bytes `el.nonce` answers with is
 * the difference between a PoC this engine reports as blocked and one a browser executes, and it is a value an
 * attacker string can be stashed in (`s.nonce = location.hash.slice(1)`), which is why the slot holds a JS
 * VALUE and not bytes: the triple has to survive the round trip like every other DOM string slot's does.
 *
 * Where the slot lives: in the element's internal-slot record (core/dom/node.h's node_internal_slot), the same
 * place §4.10.5.1's element's value lives, and for the same three reasons: the value is a STRING a source can be
 * stashed in, it must TIME-TRAVEL so a forked arm's assignment is that arm's alone, and the record needs no
 * wrapper, so the attribute change steps below can write it with only the element in hand. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_NONCE_ATTRIBUTE_H
#define ENGINE_HOST_BROWSER_CORE_HTML_NONCE_ATTRIBUTE_H

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"

/* Once per AGENT — the `nonce` setter's step id. */
void nonce_attribute_init(JSContext *ctx);
/* Onto ONE realm's prototype of an interface that includes HTMLOrSVGOrMathMLElement (HTMLElement's and
   SVGElement's; MathMLElement is absent), through html_or_svg_or_mathml_element_install. */
void nonce_attribute_install(JSContext *ctx, JSValueConst proto);
void nonce_attribute_free(void);

/* §2.5.6's ATTRIBUTE CHANGE STEPS — "If element does not include HTMLOrSVGOrMathMLElement, then return. If
   localName is not nonce or namespace is not null, then return. If value is null, then set element's
   [[CryptographicNonce]] to the empty string. Otherwise, set element's [[CryptographicNonce]] to value."
   Registered on core/dom/element.c's element_attr_changed beside html_script_attr_changed, and there rather
   than in the member's own setter for the reason every one of its neighbours is: a content attribute has more
   than one spelling (`setAttribute('nonce', n)`, `attributes.nonce.value = n`) and an IDL setter answers for
   exactly one of them — and here for NONE of them, because §2.5.6's setter deliberately does not touch the
   attribute at all.
   THEY ARE NOT THE ROAD FROM THE MARKUP, AND THIS SENTENCE USED TO SAY THEY WERE THE ONLY ONE. It listed "the
   parser's own write" among the spellings that reach here, and no parsed attribute has ever reached here:
   HTML tree construction writes through Lexbor's own primitives, which reach a document's
   `lxb_dom_document_attr_mutation_cb_t` and never solver/dom_cow.h's mutation chokepoint, so element_attr_changed
   does not fire for one attribute the parser sets. The claim was load-bearing in the worst way — it is why the
   gap was invisible, since a reader checking whether markup reached the slot found a file saying it did. The
   markup's value is answered at the READ instead (nonce_attribute.c's nonce_get_slot states the whole
   argument), which is right for every road at once rather than for the ones a walk remembers; these steps stay
   because they are what a WRITE runs, and because §2.5.6's hiding step is defined in terms of them. */
void nonce_attribute_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local);

/* §2.5.6's CLONING STEPS — "The cloning steps for elements that include HTMLOrSVGOrMathMLElement given node,
   copy, and subtree are to set copy's [[CryptographicNonce]] to node's [[CryptographicNonce]]." Run from DOM
   DOM §4.4 clone a node's step 3, beside html_script_cloned, which is where every node of a clone passes.
   THEY ARE NOT REDUNDANT WITH THE ATTRIBUTE COPY. A clone copies the content attribute, so the change steps
   above would give the copy the ATTRIBUTE's bytes — and the whole point of §2.5.6 is that those two stop
   agreeing: after the hiding step the attribute is the empty string while the slot holds the nonce, and after
   any `el.nonce = v` the slot holds v while the attribute holds whatever the markup said. Without this the
   copy's nonce is the stale attribute, which under a `script-src 'nonce-…'` policy is the difference between a
   cloned script that runs and one that does not.
   `src` and `copy` may be any node kind; a pair that is not two elements including the mixin is a no-op, for
   the same reason HTML §4.12.1.1's cloning steps beside it tolerate one. */
void nonce_attribute_cloned(JSContext *ctx, lxb_dom_node_t *src, lxb_dom_node_t *copy);

/* The element's nonce as CSP reads it, for its inline content and as the cryptographic nonce metadata that HTML
   §4.12.1.1 and §4.2.4.3's create a link request put on a request: the slot's value as a String (owned), which is the
   content attribute's only until the page writes one of the two. Chrome 159.0.8154.112 strips its white space, and
   ignores the nonce of a script that is not nonceable (CSP §6.7.3.1), a `<script src>`'s too. The empty
   string for an element with no slot, and for an unknown nonce, which the write asked against every nonce-source of
   the document's policies (NonceAskWork) and which is none of them. */
JSValue nonce_attribute_metadata(JSContext *ctx, lxb_dom_element_t *el);

/* CSP §6.7.2.3 "Does nonce match source list?" compares a request's nonce with each nonce-source for identity. For an
   unknown one that is asked where the page writes it: a write on an element whose document's policies hold a
   nonce-source records the element (core/dom/element.h's element_attribute_change_record), and the member that wrote
   drives this before it returns, one fork per source. An arm that is one holds that string from then on. */
typedef struct {
    size_t  i;       /* the nonce-source asked about */
    bool    asked;
    JSValue pred;    /* its question, held across the fork (owned) */
} NonceAskWork;
void nonce_ask_start(NonceAskWork *w);
void nonce_ask_visit(JSContext *ctx, NonceAskWork *w, JSStepVisit *v);
/* JS_STEP_FORK for the caller to return, or 0 when every question is answered, with `w` back at its start. */
int nonce_ask_run(JSContext *ctx, NonceAskWork *w, lxb_dom_node_t *n, JSStepHdr *h);

#endif
