/* HTML §4.2.4 "The link element" — ITS PROCESSING MODEL, which is the half `<link>` did not have.
 *
 * WHAT WAS HERE BEFORE: nothing. `<link>` had an interface — core/html/html_element.c's `R_LINK` reflects
 * `href`/`rel`/`type`/`media`/`as`/`crossorigin`/`integrity`/`referrerpolicy`/`disabled`, and `relList` and
 * `sizes` are installed beside them — and no algorithm anywhere ran for one. So an element that IS an external
 * resource link fetched nothing, and, decisively, FIRED NOTHING: with no processing model there is no
 * §4.2.4.3 "Fetching and processing a resource from a link element", so there is no response, so there is no
 * `load` event, so a `link.onload` handler is a listener on an event this engine could not produce.
 *
 * WHY THAT IS AN @H DEFECT AND NOT A RENDERING ONE. The dominant chunk-loading idiom of every modern bundler
 * is a `<link rel=preload as=script>` whose `load` handler INJECTS THE `<script src>`:
 *
 *     const l = document.createElement("link");
 *     l.rel = "preload"; l.as = "script"; l.href = chunkUrl;
 *     l.onload = () => { const s = document.createElement("script"); s.src = chunkUrl; head.appendChild(s); };
 *     head.appendChild(l);
 *
 * With no `load`, the `<script>` is never created, so `core/html/html_script.c` never prepares it, so the chunk
 * is never fetched, never executed, and its endpoints never learned. CLAUDE.md §What-the-tool-produces names
 * the lazy chunk as a headline target by name ("dead-but-shipped, lazy-chunk"), and §Attacker sources makes a
 * same-origin JavaScript body a thing that is "ALWAYS fetched + EXECUTED (a lazy chunk reveals real endpoints —
 * the headline moat surface)". One absent event was the whole of why that surface was unreachable: measured on
 * a live document whose only script is an inline bootstrap of exactly this shape, the engine emitted nine @H
 * records and every one of them was an `<img src>` from the static markup — not one address came from the
 * bundle's own execution.
 *
 * WHICH LINK TYPES THIS COMPONENT PROCESSES, AND WHY THAT IS ROUTING RATHER THAN AN ALLOWLIST. §4.2.4.3 states
 * the algorithms per TYPE — "Individual link types may provide their own fetch and process the linked resource
 * algorithm" — and §4.6.8 gives each type its OWN "appropriate times to fetch and process the linked resource".
 * A type whose times nothing registers is therefore not a case falling through to some other behavior; it has
 * no behavior anywhere, exactly as it had none before this file existed. What this file adds is §4.6.8.20 Link
 * type "preload", whose steps are a plain fetch and whose two events are the ones the idiom above hangs on,
 * and §4.6.8.12 Link type "modulepreload", whose steps are the module-script fetch behavior and whose events
 * are the same two. The pair is what a bundler's chunk loader chooses between, and it chooses by asking:
 * core/dom/dom_token_list.c records that `relList.supports("modulepreload")` and `.supports("preload")` are
 * how it decides which `rel` to emit, and §4.2.4 makes that answer the set of types whose processing model
 * this file implements — so building the second one is also what stops a loader being told the first is all
 * there is.
 * `link_external_type_of` names the other states rather than folding them into one, because "no keyword here
 * creates an external resource link" and "an external resource link this engine has no steps for" are
 * different facts and a single value for both is the defect CLAUDE.md counts seven of, one layer up.
 *
 * WHY THE TWO IT RUNS ARE TWO FUNCTIONS AND NOT ONE WITH A FLAG. §4.6.8.12 says of itself that it "is a
 * specialized alternative to the preload keyword, with a processing model geared toward preloading module
 * scripts", and every difference is one of those: `as` defaults to "script" where preload makes its absence an
 * error, the destination is tested against module preload destinations rather than preload destinations, the
 * request is created by §8.1.4.2's "fetch a single module script" rather than by §4.2.4.3's create a link
 * request, the parser metadata is stated rather than left at Fetch §2.2.5's initial value, three appropriate
 * times are registered rather than five, and the response steps decide on a MODULE SCRIPT — so a 404 or an
 * unlabelled body fires `error` where preload's steps fire `load`. What the two genuinely share is Fetch §4.1
 * "Main fetch" step 7 and the park, and that IS one function (link_fetch_request), because four hand-written
 * copies of step 7 is the shape core/fetch/fetch.h records going wrong.
 *
 * THE THIRD IS §4.6.8.23 Link type "stylesheet", AND THIS ENTRY USED TO BE THE ONE IT NAMED AND DID NOT RUN.
 * It read: that type needs a CSS style sheet to APPLY the response to, and core/css/css_rule.h already
 * records that there is none; building the fetch without the consumer would be a response nothing reads,
 * which is the mirror of the read-with-no-writer defect and is what §NO STUBS forbids. THE RULE WAS RIGHT AND
 * ITS PREMISE WAS WRONG, WHICH IS WHY IT IS REWRITTEN HERE RATHER THAN DELETED — a reader who re-derives it
 * from the same sentence in css_rule.h will re-reach the same conclusion. The consumer EXISTED THE WHOLE TIME:
 * `css_style_sheet_create` and the rule build of HTML §4.2.6 have built `<style>`'s sheets since that
 * component landed, CSSOM §6.2's list takes one at creation, and the author cascade reads that list. What was
 * missing was never the sheet — it was the FETCH, the CSS Syntax 3 §3.2 decode between the bytes and the
 * rules, and HTML §4.2.4.1's media gate on the cascade so that a `media=print` sheet does not paint the screen.
 * The tell that the premise had rotted is the one CLAUDE.md names for a claim of this shape: it was a sentence
 * about THIS TREE, standing in a header, checked by nobody since the day it was true.
 *
 * AND NEITHER IS §4.6.8.12's MODULE MAP, WHICH IS THE SAME RULE AGAIN AND IS A NAMED RESIDUAL AT
 * link_modulepreload: this engine's module loading is ECMAScript §16.2.1.10 HostLoadImportedModule parking
 * each specifier as the importing flow asks for it (core/loader/module_loader.c), so there is no map for
 * "fetch a single module script" to set. Its absence shows as a document that preloads `app.mjs` and then
 * `import()`s it issuing TWO requests — a preload MISS, which is a modelled behavior — while the `load` the
 * page's own handler waits for still fires and the chunk's address still reaches the @H surface.
 *
 * THE PRELOAD CACHE IS NOT BUILT, AND THAT IS THE SAME RULE APPLIED AGAIN. §4.6.8.20 commits a preload entry
 * into the Document's "map of preloaded resources", whose only reader is "consume a preloaded resource" — an
 * algorithm Fetch runs when a LATER request matches a preload key. This engine has no such consumer, so the map
 * would be a producer with no reader; core/html/html_image.c states the same rule at the same kind of site for
 * Fetch's `initiator` ("A field a producer writes and nothing reads is the mirror of the defect CLAUDE.md
 * counts seven of, so it arrives with its first consumer"). The observable of not having it is that the
 * injected `<script src>` is fetched a second time rather than served from the preload — which is what a real
 * browser does on a preload miss, and is a modelled behavior rather than an absent one.
 */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_LINK_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_LINK_H

#include <stdbool.h>
#include <stddef.h>

#include "quickjs.h"
#include <lexbor/dom/interfaces/element.h>

/* Declared once per AGENT (the queued element task's step machine and this file's state key), then reached by
   the hooks below. Mirrors core/html/html_image.c's split for the same reason: a Symbol minted twice would
   leave every element carrying its state under the first key answering as though it had none under the
   second. */
void html_link_declare(JSContext *ctx);
void html_link_free(JSRuntime *rt);
/* HTMLLinkElement's members that are not reflections. */
void html_link_install(JSContext *ctx, JSValueConst proto);

/* §4.6.8.20's "The appropriate times to fetch and process the linked resource for such a link are: … When the
   external resource link's link element becomes browsing-context connected." An HTML ELEMENT INSERTION STEPS
   entry, so it needs the INSERTED node's document realm and not the mutating one — the same seam and the same
   position core/dom/element.c gives `<script>`, `<iframe>`, `<source>` and `<img>`. Asks for itself whether
   `el` is a `link`, so the drain states no brand it would have to keep in step with this file. `by_parser`: a
   parser's insert (core/dom/node_insert.h's node_parser_insertion_steps), whose style sheet blocks scripts,
   rendering and, in the body, the parser (script_blocking_style_sheet.h). */
void html_link_inserted(JSContext *ctx, lxb_dom_element_t *el, bool by_parser);

/* A link removed from its document: a style sheet's load is cancelled and its sheet removed. */
void html_link_removing_steps(JSContext *ctx, lxb_dom_element_t *el);

/* The other three of §4.6.8.20's appropriate times, as one of §4.9's attribute change steps — the chokepoint
   every spelling of a write reaches (`l.href = u`, `setAttribute`, `attributes.href.value = u`), which is why
   it is here and not inside the reflection's setter:
     "When the external resource link is CREATED on a link element that is already browsing-context connected"
        — the `rel` attribute gaining the keyword;
     "When the href attribute … is changed";
     "When the as attribute … is changed";
   and the two conditional ones, "when the type attribute … but was PREVIOUSLY NOT OBTAINED due to the type
   attribute specifying an unsupported type for the request destination, is set, removed, or changed" and the
   same sentence for `media`. Those two carry a condition about the PAST, and this component answers it with one
   boolean rather than with the three reasons the prose distinguishes — see the derivation at `link_obtained`. */
void html_link_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                            const char *old_val, size_t old_len, const char *val, size_t val_len);

/* §4.2.4's `rel` SUPPORTED TOKENS, one keyword at a time — DOM §7.1 "Interface DOMTokenList"'s validation
   steps, reached through core/html/supported_tokens.c. The answer is this component's own classification of
   which of §4.2.4's states a keyword puts a link element in, because §4.2.4 makes the set "the tokens from
   this list that the user agent implements the processing model for" and this file is where that is decided.
   `token` is ONE keyword, already in ASCII lowercase (§7.1's validation step 2). */
bool html_link_rel_supported(const char *token, size_t len);

/* Whether a node is a `<link>`, and for CSSOM §6.2's style sheet sets (core/css/style_sheet_list.h) whether its
   `rel` has `alternate` now, and §4.2.4's explicitly enabled. */
bool html_link_is(const lxb_dom_node_t *n);
bool html_link_sheet_alternate(lxb_dom_element_t *el);
bool html_link_explicitly_enabled(JSContext *ctx, lxb_dom_element_t *el);

#endif
