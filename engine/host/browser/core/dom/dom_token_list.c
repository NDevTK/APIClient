/* DOMTokenList — DOM §7.1.
 *
 * WHY IT MATTERS TO A SOLVER: `el.classList.contains('is-admin')` and `classList.add('open')` are how a bundle
 * gates a whole branch of its UI, and a branch is where endpoints live. It was absent, so `el.classList` was
 * undefined and the page's own `.contains` threw — every route behind it unreachable.
 *
 * THERE IS NO STORAGE HERE, AND THAT IS THE DESIGN. §7.1 defines a token list as a VIEW over a content
 * attribute: its tokens ARE the attribute's value split on whitespace, and every mutation re-serialises and
 * writes the attribute back. So this file holds no tokens. That is not a simplification — it is what makes
 * `el.className = 'a'; el.classList.contains('a')` true, and it is what makes the list per-flow for free: the
 * attribute goes through the DOM-mutation chokepoint, so a token added in one arm of a fork is invisible to its
 * sibling, and a class change runs the custom-element attribute reaction, both without a line here.
 *
 * [SameObject] IS AN IDENTITY, so the list object is cached on the element's wrapper: `el.classList ===
 * el.classList` is what the IDL states, and a page that stashes the list and mutates it later must be mutating
 * the same one. The cache rides the WRAPPER, which is per-flow like the wrapper is.
 *
 * `supports(token)` IS §7.1's ALGORITHM AND NOT ITS DATA: the validation steps run here, and the token SETS
 * come from core/html/supported_tokens.c because §7.1 says whose they are — "Specifications may define
 * supported tokens for a DOMTokenList's element and attribute name". See js_tl_supports. */
#include <string.h>
#include <stdlib.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "solver/concolic.h"   /* an unknown NAME denotes its shape — see concolic_name_cstr */
#include "quickjs.h"
#include "solver/dom_cow.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/idl_index_arg.h"   /* §7.1's `item` takes an index unknown external input crosses AS ITSELF */
#include "core/realm.h"
#include "core/idl_indexed.h"
#include "core/dom/node.h"
#include "core/dom/element.h"   /* element_is: the receiver Element's two reflections brand */
#include "core/dom/dom_token_list.h"
#include "core/html/supported_tokens.h"   /* §7.1: "Specifications may define supported tokens …" — HTML's */
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

static const IdlArgType IDL_1STR[1] = { IDL_DOMSTRING };
static const IdlArgType IDL_2STR[2] = { IDL_DOMSTRING, IDL_DOMSTRING };
/* `toggle(DOMString token, optional boolean force)` — the optional boolean is what makes the two-argument form
   mean something different from the one-argument form, so it is declared rather than sniffed. */
static const IdlArgType IDL_STR_BOOL[2] = { IDL_DOMSTRING, IDL_BOOLEAN };

/* PER REALM — §3.7 gives each its own, and here that decides ANSWERS: a C member runs in the realm that
   DEFINED it, so one shared prototype answers every document out of whichever realm built it first. Held in
   quickjs's per-context class-proto slot. */
static JSClassID g_tl_class;
/* Declared once per AGENT (the IDL pool is sealed after agent init); installed per realm. */
static int g_set_value_id = -1, g_item_id = -1, g_contains_id = -1, g_add_id = -1, g_remove_id = -1,
           g_toggle_id = -1, g_replace_id = -1, g_to_string_id = -1, g_supports_id = -1;
/* §7.1'S TOKEN-LIST REFLECTIONS — ONE LIST EXPANDED THREE TIMES: the id the engine indexes by, the IDL member
   name, and the CONTENT ATTRIBUTE that member is a view over. `classList` was the only one and its attribute
   was hardcoded inside list_owner, which is a second implementation of this file waiting to be written: a
   `relList` is the SAME object over `rel`, and `sandbox` the same over `sandbox`. A member and its attribute
   cannot drift because installing a member resolves it through this list.
   `htmlFor` IS ONE OF THESE AND WAS A `DOMString` MIRROR ON HTMLOutputElement — a wrong VALUE and not a lenient
   reading, because HTML §4.10.12 The output element declares `[SameObject, PutForwards=value, Reflect="for"]
   readonly attribute DOMTokenList htmlFor`, so `o.htmlFor.add("x")` threw a TypeError on a string and
   `o.htmlFor.contains(t)` answered by SUBSTRING where §7.1 answers by token. The two `htmlFor` members are not
   one member read twice: §4.10.4 The label element's is `[CEReactions, Reflect="for"] attribute DOMString`, a
   plain mirror over the same attribute NAME, so a table keyed on the member name alone would have to choose
   one answer for both interfaces. That is why an interface's row list is what decides, and why the label's row
   stays in core/html/html_element.c's R_LABEL.
   `part` IS THE ONE ROW WHOSE DECLARING STANDARD IS NOT HTML, and it is here for the reason the list exists
   rather than as an exception to it. CSS SHADOW MODULE LEVEL 1 §5.5 Extensions to the Element Interface
   declares `partial interface Element { [SameObject, PutForwards=value] readonly attribute DOMTokenList
   part; }` and says the getter "must return a DOMTokenList object whose associated element is the context
   object" over an attribute whose local name is `part` — which is this component's object over this
   component's attribute, with no third thing in it. IT IS `part` AND NOT `partList`: the member name and the
   content attribute are the SAME WORD here, which is what makes a hard-coded attribute in any member body a
   bug that would still pass a member-name audit. NOTE THE STANDARD'S NAME. CSS Shadow Parts Level 1 was
   MERGED into CSS Shadow Module Level 1 — drafts.csswg.org/css-shadow-parts-1/ now serves a redirect whose
   whole body is "Merged into CSS Shadow Module Level 1" — and @webref/idl publishes the member from
   `css-shadow.idl` with `Source: CSS Shadow Module Level 1`, so a citation to a Shadow Parts section number
   names a document that no longer carries one. NOT CHECKED BY engine/citegen.mjs: that tool resolves a
   citation against a committed per-standard index and this tree has none for css-shadow, so the number and
   the title above were verified by fetching the draft and reading its own heading, and a reader changing them
   must do the same rather than trusting a green citegen run. */
#define TOKEN_LIST_REFLECTIONS(X) \
    X(TL_CLASS,   "classList", "class")   \
    X(TL_REL,     "relList",   "rel")     \
    X(TL_SIZES,   "sizes",     "sizes")   \
    X(TL_SANDBOX, "sandbox",   "sandbox") \
    X(TL_FOR,     "htmlFor",   "for")     \
    X(TL_PART,    "part",      "part")
#define TL_ID(id, member, attr)     id,
#define TL_MEMBER(id, member, attr) member,
#define TL_ATTR(id, member, attr)   attr,
#define TL_UNSET(id, member, attr)  -1,
enum { TOKEN_LIST_REFLECTIONS(TL_ID) TL_N };
static const char *const TL_MEMBERS[TL_N] = { TOKEN_LIST_REFLECTIONS(TL_MEMBER) };
static const char *const TL_ATTRS[TL_N] = { TOKEN_LIST_REFLECTIONS(TL_ATTR) };
/* WEB IDL §3.3.10 [PutForwards]'s setter, ONE PER REFLECTION rather than one shared: §3.7.6 Attributes' step
   4.5.8.1 is `Let Q be ? Get(jsValue, id)` and `id` is the MEMBER'S OWN name, so a single declaration would
   forward every one of these through whichever member it happened to be declared for — `iframe.sandbox = "x"`
   reading `iframe.classList` and setting the CLASS. Sized off TL_N so the day a sixth reflection joins the list
   above there is no second count to keep in step. Declared once per AGENT, like every other id here, and it
   starts at the SAME -1 the scalar ids above do — a static int array would start at 0, which is a VALID pool
   id, so the install's "was this declared?" DCHECK would read a member declared before init ran as one that
   was. The unset row expands off the one list for the same reason the count does. */
static int g_put_forwards_id[TL_N] = { TOKEN_LIST_REFLECTIONS(TL_UNSET) };

/* ONE [SameObject] CACHE SLOT PER REFLECTION, because `a.relList === a.relList` and `a.classList ===
   a.classList` are two identities on the same element and one slot would hand the second reader the first
   one's list — a list over the wrong attribute, with nothing to say so. */
static JSValue g_key[TL_N];                /* the [SameObject] cache slot on an element's wrapper */
static JSValue g_owner_key = JS_UNDEFINED; /* the element a list is a view over */
static JSValue g_which_key = JS_UNDEFINED; /* WHICH reflection it is — the list's own attribute rides here */
static int     g_ready;

/* ---- the view ---------------------------------------------------------------------------------------------- */
/* Which content attribute this list reflects, read off the list rather than assumed. The reason USED TO BE
   written here as a prediction — "one list kind so far (`class`) … the day one lands" — and it has landed
   several times over: every row of TOKEN_LIST_REFLECTIONS above is a list over a different attribute, and a
   hard-coded "class" in this function would now be a wrong ANSWER for all but one of them rather than a
   second implementation waiting to be written. */
static lxb_dom_element_t *list_owner(JSContext *ctx, JSValueConst this_val, const char **attr)
{
    JSValue owner, which;
    JSAtom k;
    lxb_dom_node_t *n;
    int32_t w = TL_CLASS;

    if (!JS_IsObject(this_val)) return NULL;
    /* WHICH ATTRIBUTE THIS LIST IS A VIEW OVER, read off the list's own slot. Every member reads it through
       here, so there is no member left that could assume `class`. */
    k = JS_ValueToAtom(ctx, g_which_key);
    if (k == JS_ATOM_NULL) return NULL;
    if (JS_GetOwnSlot(ctx, &which, this_val, k) > 0) JS_ToInt32(ctx, &w, which);
    else which = JS_UNDEFINED;
    JS_FreeValue(ctx, which);
    JS_FreeAtom(ctx, k);
    DCHECK(w >= 0 && w < TL_N, "a DOMTokenList carries a reflection id §7.1 does not name — the id and the "
                               "attribute come from one list, so a value outside it is a list this component "
                               "did not build");
    if (attr) *attr = TL_ATTRS[w];
    k = JS_ValueToAtom(ctx, g_owner_key);
    if (k == JS_ATOM_NULL) return NULL;
    if (JS_GetOwnSlot(ctx, &owner, this_val, k) <= 0) owner = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    n = node_of(owner);
    JS_FreeValue(ctx, owner);
    return n && n->type == LXB_DOM_NODE_TYPE_ELEMENT ? lxb_dom_interface_element(n) : NULL;
}

static bool is_ws(char c) { return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f'; }

/* DOM §1.2 "Ordered sets" ordered set parser: the attribute's value split on ASCII whitespace, duplicates
   dropped. The parser is §1.2's and NOT §7.1's — §7.1 "Interface DOMTokenList" only says which string to run it
   over — and citing the consumer for the algorithm sends a reader to a section that does not contain it. The
   caller gets the value it must free and a cursor it walks with token_next. */
static const char *list_value(lxb_dom_element_t *el, const char *attr, size_t *len)
{
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)attr, strlen(attr), len);
    if (!v) { *len = 0; return ""; }
    return (const char *)v;
}

/* Advance `*p` past whitespace and report the next token's bounds. false when there is none left. */
static bool token_next(const char **p, const char *end, const char **tok, size_t *tlen)
{
    const char *s = *p;
    while (s < end && is_ws(*s)) s++;
    if (s >= end) { *p = s; return false; }
    *tok = s;
    while (s < end && !is_ws(*s)) s++;
    *tlen = (size_t)(s - *tok);
    *p = s;
    return true;
}

static bool value_has(const char *v, size_t vlen, const char *tok, size_t tlen)
{
    const char *p = v, *end = v + vlen, *t;
    size_t l;
    while (token_next(&p, end, &t, &l))
        if (l == tlen && memcmp(t, tok, tlen) == 0) return true;
    return false;
}

/* DOM §1.2 "Ordered sets"' ORDERED SET PARSER DROPS DUPLICATES — step 2 makes `tokens` an ORDERED SET and step
   3 APPENDS to it, and appending to a set that already holds the token does nothing — and that is what this
   list IS, a token SET. `class="a a b"` is
   TWO tokens, so `length` is 2 and `item(1)` is `b`; walking the attribute's raw tokens made both of them
   answer 3 and `a`, which is `contains` and `length` disagreeing about the very same list.
   The set's members are the FIRST occurrences, so a token is in the set exactly when it does not appear in the
   value BEFORE itself — which the prefix ending at this token is, and which needs no allocation and no second
   pass. Every member that counts or indexes the list walks with this rather than with token_next; the two are
   deliberately different functions because the mutation walk wants the raw tokens (it dedups into its OUTPUT,
   which is what re-serialises the set). */
static bool set_next(const char *v, const char **p, const char *end, const char **tok, size_t *tlen)
{
    while (token_next(p, end, tok, tlen))
        if (!value_has(v, (size_t)(*tok - v), *tok, *tlen))
            return true;
    return false;
}

/* DOM §7.1 Interface DOMTokenList's TOKEN SET SIZE — the §1.2 "Ordered sets" parser run for its count, and one
   implementation of it because `length` and `item`'s unknown-index assert ask the SAME question. Two walks
   would be two chances for the size a member reports and the size a should-never-happen tests against to
   disagree, which is the one way that assert could be right about a list nobody has. */
static uint32_t set_size(const char *v, size_t vlen)
{
    const char *p = v, *end = v + vlen, *t;
    size_t tlen;
    uint32_t n = 0;

    while (set_next(v, &p, end, &t, &tlen)) n++;
    return n;
}

/* THIS LIST'S TOKEN SET SIZE, ASKED OF THE LIST RATHER THAN OF A VALUE ALREADY WALKED OUT OF IT — the one door
   every consumer of that number goes through. §7.1 asks it in THREE places that must never disagree: `length`
   reports it, the supported property indices are one less than it, and `item`'s step 1 is the bound the
   elimination chain over an unknown index is drawn against. A receiver that is not a DOMTokenList, or whose
   owner element is gone, has no token set at all and answers 0 — which is a POSITIVE statement and not a
   fallback: step 1 then returns null for every index there is, and that is what the member answered for such a
   receiver before it was a machine. */
static uint32_t tl_size(JSContext *ctx, JSValueConst this_val)
{
    const char *attr, *v;
    size_t vlen = 0;
    lxb_dom_element_t *el = list_owner(ctx, this_val, &attr);

    if (!el) return 0;
    v = list_value(el, attr, &vlen);
    return set_size(v, vlen);
}

/* §7.1 "run the update steps": re-serialise the set and write it through the DOM chokepoint, so the write is
   per-flow and runs the attribute change steps exactly like a setAttribute the page wrote itself.
 *
 * STEP 1 IS AN EARLY RETURN, AND IT WAS NOT HERE. "If get an attribute by namespace and local name given null,
 * set's attribute name, and set's element returns null AND set's token set is empty, then return." So an
 * element with no `class` attribute at all, asked for a token set that ends up empty, gets NO attribute — where
 * this wrote `class=""` and thereby CREATED one. That is a visible difference: `hasAttribute("class")` flips,
 * the serialization grows an attribute, and every layer below sees a write that the standard says does not
 * happen — an attribute change step, a mutation record, a custom element's attributeChangedCallback, and an
 * entry in the running flow's DOM delta.
 *
 * AND IT IS NOT THE `value` SETTER, WHICH USED TO SHARE THIS BODY AND INHERITED STEP 1 WITH IT. §7.1's
 * "The value setter steps are to set an attribute value for this's element using this's attribute name and
 * the given value" — quoted from the fetched standard — names DOM §4.9 "set an attribute value" and gives it
 * NO early return, so `el.classList.value = ""` on an element carrying no `class` attribute must CREATE
 * `class=""`. Through this body it created nothing: the guard above is the UPDATE STEPS' step 1 and the
 * standard gives the setter none, which is the §A-QUESTION-SOME-ENTRIES-ASK shape with the guard belonging to
 * one caller of two. They are two spec algorithms and are now two call sites, for element.c's reason about
 * `setAttribute` against `setAttributeNS`: "the two can each find an attribute the other cannot, so they are
 * two functions and not one with a flag".
 *
 * THE TAINT IS THE CALLER'S AND NOT THIS FUNCTION'S, AND THAT IS THE WHOLE OF WHY IT IS A PARAMETER. Step 2
 * writes "the result of running the ordered set serializer for set's token set" — ONE value composed of
 * SEVERAL tokens — so what the attribute's provenance is, is a fact about the tokens the MUTATION decided,
 * which only the mutation holds. A taint resolved here would be resolved from the serialized bytes, which is
 * the one place the argument identities are already gone.
 *
 * `JS_UNDEFINED` IS THE POSITIVE STATEMENT THAT AN EARLIER TAINT NO LONGER DESCRIBES THIS ATTRIBUTE, which
 * dom_cow.h states for every concrete write: a mutation re-serialises the WHOLE set, so bytes an earlier
 * source supplied are not what the attribute holds afterwards. A mutation whose tokens are all concrete
 * therefore passes it, and that is a claim rather than an omission.
 *
 * AND THE NEXT-DIFF CLAUSE THAT STOOD HERE WAS WRONG, RECORDED RATHER THAN QUIETLY REPLACED BECAUSE
 * CLAUDE.md §AND-THE-"WHAT-THE-NEXT-DIFF-BUILDS"-CLAUSE SAYS A REMEDY CLAUSE IS READ ONCE, BY SOMEBODY WHO
 * HAS ALREADY DECIDED TO DO THE WORK — so a wrong one is not caught, it is EXECUTED. It read: "a per-token
 * entry in solver/dom_cow.h's (element, name) map, keyed by the token's own bytes, so `add` can hand each
 * argument's taint with the token it wrote." It is kept in its own words because a reader who re-derives it
 * from "one JSValue cannot describe several tokens" will propose it again. TWO THINGS ARE WRONG WITH IT. It
 * widens a SHARED primitive — the shadow map is every attribute's, and §4.9's own key is (namespace, local
 * name) with no token in it — for one member family's benefit, and a second key in it is a second thing
 * every read and every unapply must agree about. And it answers the wrong question: a SINK reads the WHOLE
 * attribute (`el.className`, `getAttribute("class")`), so what it needs is one value NAMING ITS SOURCES,
 * not a map a sink would have to re-join. AND THE THIRD GROUND IS THE ONE THAT MAKES IT A CATEGORY ERROR
 * RATHER THAN A WRONG SHAPE, and it is recorded because a reader re-deriving the per-token map from "one
 * JSValue cannot describe several tokens" is re-deriving A TAINT TRACKER: a hand-maintained map of which
 * source contributed which bytes, updated at each operation, is what CLAUDE.md §Every-value-is-CONCOLIC names
 * as the cardinal misread of this engine — "A separate tagged-value class whose result-note a `Combine`-style
 * hook derives at each op IS the recorded transform-expression §Re-execution forbids", which cannot see
 * interprocedural or shared-mutable state and is a WORSE tracker standing beside the sound re-execution
 * search. The shadow map therefore keeps exactly the ONE JSValue it had, and tl_mutation_taint is what makes
 * that value name every source that reached the attribute.
 *
 * AND `taint` IS dom_cow.h'S OWN FIELD NAME AND NOT WHAT THE WORD USUALLY MEANS — kept because a second
 * spelling of one field is the drift this file refuses everywhere else, and qualified here because the word
 * is what invites the tracker above. TWO TELLS, both checkable rather than rhetorical. It is NON-MONOTONE:
 * JS_UNDEFINED CLEARS an earlier entry (solver/attr_shadow.c's own first branch), because a mutation
 * re-serialises the WHOLE set and the old source does not describe those bytes any more — a tracker is
 * conservative and monotone, and this is a statement about CURRENT state. And NOTHING RECORDS WHAT TRANSFORM
 * WAS APPLIED, nor needs to, because forced execution RE-RUNS the filter and provenance rides the value's own
 * source identity. What the map holds is the CONCOLIC VALUE ITSELF, surviving a C tree that can only hold
 * bytes — CLAUDE.md §Attacker-sources sanctions exactly that, and the KEY is `attr_shadow_find`'s own
 * signature `(owner, slot-kind, namespace, local name)` rather than a field list restated here: that file's
 * header records why each field past the second exists, and a two-field spelling gives `xlink:href` and
 * `href` ONE entry between them. THIS COMMENT USED TO QUOTE THE SPEC'S `(element,name)→opaque` AS ITS
 * AUTHORITY, which was the stale form, and the quotation is what made it CODE: a `.md` a C file cites by name
 * is re-imported into the tree by reference, so the stale key arrived here wearing a citation's authority and
 * this site read as agreeing with it. The spec sentence is corrected and names this consumer's reason as the
 * ATTRIBUTE half's only — the map's PROPERTY half holds a FileList, a number and a boolean, which no byte
 * tree could hold under any encoding. `concolic_add_hook` is the right primitive for the same reason and not
 * by analogy: concolic.h
 * installs it as `JSConcolicHooks.add` through `JS_SetConcolicHooks`, so it IS the interpreter's own `+` and a
 * component calling it performs the concatenation the page's own `+` performs. That is re-execution; a
 * propagation hook deriving a result-note per op would not be. */
static void list_update_steps(lxb_dom_element_t *el, const char *attr, const char *val, size_t len,
                              JSValueConst taint)
{
    size_t have = 0;
    if (len == 0 && !lxb_dom_element_get_attribute(el, (const lxb_char_t *)attr, strlen(attr), &have))
        return;                       /* update steps, step 1 */
    dom_cow_set_attribute(el, attr, val, len, taint);
}

/* THE BYTES OF ONE TOKEN ARGUMENT, WHICH MAY BE UNKNOWN EXTERNAL INPUT — the same question `value =` and
   `supports()` already ask, asked once so a third member cannot answer it differently.
   IT IS NOT AN OPTIMISATION, IT IS THE DIFFERENCE BETWEEN A LIST AND A DEAD FLOW. An IDL_DOMSTRING position
   is IDL_CONCOLIC_CROSSES, so the declaration hands an unknown to the body AS ITSELF, and a raw
   JS_ToCStringLen on one ABORTS at the C boundary by design — js_force_tostring's DFAIL says it outright, "a
   `const char *` cannot carry a concolic". So `classList.contains(x)` and `classList.add(x)` over external
   input ended the document at the coercion, which is precisely the read this file exists for: its own banner
   names `el.classList.contains('is-admin')` as how a bundle gates a whole branch of its UI.
   An unknown denotes its SHAPE, a real string stable per source, so one source is one stable class. Anything
   else converts with its REAL length, because a token is compared as BYTES and a NUL inside one is not a
   terminator. OWNED either way: free with JS_FreeCString.
   THE TAINT IS RESOLVED HERE, AT THE BRANCH THAT DECIDES THE BYTES, which is solver/dom_cow.h's own rule for
   this pair stated one layer up: "VALUE AND TAINT ARE ONE WRITE", because "a caller that made one and not the
   other left a stale taint on a fresh value". A caller that computed the bytes here and asked `concolic_is`
   again for itself would be two answers to one question, which is the shape that drifts.
   `taint` MAY BE NULL AND THAT IS A POSITIVE STATEMENT ABOUT THE CALLER: it writes no attribute. `contains`
   and `supports` ANSWER a question and write nothing, so NULL there is deliberate rather than forgetful.
   THE MUTATION FAMILY PASSES A POINTER, AND THIS PARAGRAPH SAID IT COULD NOT — kept in its own words because
   a reader who re-derives it will write it again. It read: "the mutation family composes one attribute out of
   several tokens, for which one JSValue is the wrong shape — the named residual at the update steps above is
   exactly that, so a mutation passing NULL here is deliberate rather than forgetful." Both halves of that are
   TRUE and the conclusion does not follow: one JSValue is indeed the wrong shape for one token OF several,
   and what the shadow map holds is the shape of the WHOLE attribute — which is what
   `concolic_add_hook` mints out of several operands, so the per-token answer the mutation needs HERE is
   exactly this one and the composition is tl_mutation_taint's. */
static const char *token_bytes(JSContext *ctx, JSValueConst v, size_t *len, JSValueConst *taint)
{
    const char *s;

    if (!concolic_is(v)) {
        /* dom_cow.h: JS_UNDEFINED is what CLEARS any earlier taint — a concrete write says this attribute is
           no longer a source. */
        if (taint) *taint = JS_UNDEFINED;
        return JS_ToCStringLen(ctx, len, v);
    }
    if (taint) *taint = v;
    s = concolic_name_cstr(ctx, v);
    *len = s ? strlen(s) : 0;
    return s;
}

/* §7.1: a token must be non-empty and contain no ASCII whitespace. Both are the spec's own errors, not a
   silent no-op — a page that passes "a b" to add() is asking for something the list cannot represent. */
static int token_check(JSContext *ctx, const char *tok, size_t tlen)
{
    size_t i;
    if (tlen == 0) {
        JS_ThrowDOMException(ctx, "SyntaxError", "the token is empty");
        return -1;
    }
    for (i = 0; i < tlen; i++)
        if (is_ws(tok[i])) {
            JS_ThrowDOMException(ctx, "InvalidCharacterError", "the token contains whitespace");
            return -1;
        }
    return 0;
}

/* ---- the members ------------------------------------------------------------------------------------------- */
/* §7.1 `readonly attribute unsigned long length` — "the number of tokens", which is the token set's size. It
   is minted UNSIGNED because the IDL says the type is, not because a class attribute could hold 2**31 tokens:
   a `long` spelling of an `unsigned long` is the same disagreement between a declaration and its member that
   `item` carried below, and it is worth nothing to leave one of the pair right and the other wrong. */
static JSValue js_tl_length(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    return JS_NewUint32(ctx, tl_size(ctx, this_val));
}

/* §7.1 `value` — the attribute itself, and its setter is the attribute's setter. It is the stringifier too. */
static JSValue js_tl_value(JSContext *ctx, JSValueConst this_val, int magic)
{
    const char *attr, *v;
    size_t vlen = 0;
    lxb_dom_element_t *el = list_owner(ctx, this_val, &attr);

    (void)magic;
    if (!el) return JS_NewString(ctx, "");
    v = list_value(el, attr, &vlen);
    return JS_NewStringLen(ctx, v, vlen);
}

static JSValue js_tl_to_string(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)argc; (void)argv; (void)magic;
    return js_tl_value(ctx, this_val, 0);
}

static JSValue js_tl_set_value(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const char *attr, *s;
    size_t slen = 0;
    JSValueConst taint = JS_UNDEFINED;
    lxb_dom_element_t *el = list_owner(ctx, this_val, &attr);

    (void)magic;
    if (!el) return JS_UNDEFINED;
    /* the declaration passes UNKNOWN input through as itself; an unknown denotes its SHAPE, so
       `el.classList.value = x` writes one stable value per source instead of ending the document at the
       coercion — token_bytes, the same answer `contains`, `supports` and every mutation give. A CONCRETE value
       arrives with its real length there, which a strlen here did not: `class` may legitimately carry a NUL.
       AND IT CARRIES THE SOURCE, which is the whole of this attribute's provenance for this one caller: §7.1
       says the setter steps "set an attribute value for this's element using this's attribute name and THE
       GIVEN VALUE", so every byte written is that one DOMString's and the ONE argument IS the shadow map's one
       JSValue with nothing to compose. The mutation family reaches the same shape by composing its arguments
       through `concolic_add_hook` (tl_mutation_taint), which is why there is one taint per attribute at both
       call sites and only one of them has a composition in front of it.
       §4.9's PLAIN SET AND NOT THE UPDATE STEPS, which is why this no longer routes through
       list_update_steps: the setter has no early return, so `classList.value = ""` on an element with no
       `class` attribute CREATES one, where the update steps' step 1 would have returned. */
    s = token_bytes(ctx, val, &slen, &taint);
    if (!s) return JS_EXCEPTION;
    dom_cow_set_attribute(el, attr, s, slen, taint);   /* chokepoint: capture-then-mutate, per flow */
    JS_FreeCString(ctx, s);
    return JS_UNDEFINED;
}

/* §7.1's TOKEN SET AT A POSITION — "this's token set[index]", the §1.2 "Ordered sets" walk stopped at `i`, and
   JS_UNDEFINED when the set is not that long. It is ONE implementation because §7.1 gives it two readings and
   they must never disagree: the indexed property getter's supported property indices "are the numbers in the
   range zero to object's token set's size − 1", so absence there IS "the property is not there", and the
   OPERATION's step 1 turns that same absence into null. Two walks would be two chances for `list[3]` and
   `list.item(3)` to name different tokens of one list.
   IT ANSWERS THE GETTER'S SPELLING and the operation folds it, rather than the other way round, because
   idl_indexed.c's contract is the one that cannot be restated: JS_NULL from a backing would be a token whose
   value is null, not a missing one, and `3 in el.classList` would answer true. */
static JSValue tl_token_at(JSContext *ctx, JSValueConst this_val, uint32_t i)
{
    const char *attr, *v, *p, *end, *t;
    size_t vlen = 0, tlen;
    lxb_dom_element_t *el = list_owner(ctx, this_val, &attr);
    uint32_t n = 0;

    if (!el) return JS_UNDEFINED;
    v = list_value(el, attr, &vlen);
    p = v; end = v + vlen;
    while (set_next(v, &p, end, &t, &tlen)) {
        if (n == i) return JS_NewStringLen(ctx, t, tlen);
        n++;
    }
    return JS_UNDEFINED;
}

/* §7.1's `item(index)` method steps, quoted whole: "If index is equal to or greater than this's token set's
 * size, then return null. Return this's token set[index]." That null past the end is what makes the OPERATION
 * different from the indexed property getter over the same token set — §7.1's supported property indices "are
 * the numbers in the range zero to object's token set's size − 1", so `list[size]` is undefined where
 * `list.item(size)` is null.
 *
 * THE INDEX IS `unsigned long`, AND THE BODY NO LONGER RE-STATES THAT. §7.1 writes `getter DOMString?
 * item(unsigned long index)` — the comment above tl_item already quoted that line while the declaration below
 * said `long`, which is how the disagreement was readable at all. This read used to be `JS_ToInt64` plus `if
 * (want < 0) return JS_NULL`: Web IDL §3.2.4.5 long converts with §3.2.4.9 Abstract operations' ConvertToInt(V,
 * 32, "signed"), whose final step is "If signedness is 'signed' and x ≥ 2^(bitLength−1), then return x −
 * 2^bitLength", so `item(2**31)` denoted −2147483648 where §3.2.4.6 unsigned long's ConvertToInt(V, 32,
 * "unsigned") denotes 2147483648 — and the body's negative branch is what turned that back into the null a
 * browser answers. THE COMPENSATION IS WHY THE WRONG TYPE SURVIVED: a token set cannot hold 2**31 tokens, so
 * every value at or past 2**31 is past the end under either sign and nothing a page can write observes the
 * difference. The declaration is the spec of the conversion; a body re-deriving the sign is the second copy of
 * §3.2.4.9 Abstract operations' arithmetic that idl_args.c exists to prevent.
 *
 * IT IS A STEP MACHINE BECAUSE ITS ONE ARGUMENT CAN BE UNKNOWN, and the DCHECK that used to refuse an unknown
 * index into a NON-EMPTY list is gone with the arm it guarded. That check was honest and was still this member
 * answering nothing: `el.classList.item(location.hash.length)` on any element carrying a class took the
 * document down, and a bundle's feature switch reading one token of `relList` is exactly the shape that does
 * it. core/idl_index_arg.h's elimination chain is the answer, and asking it is what a plain C activation has
 * nowhere to park for.
 *
 * ITS SECOND CALLER IS GONE RATHER THAN CONVERTED, WHICH IS WHY THE SIGNATURE COULD CHANGE AT ALL. The indexed
 * property getter used to reach the token set by CALLING this member with a JS_NewUint32 it had just built —
 * one algorithm wearing the other's argument list, and the reason this body could not become a machine while
 * it stood. It now calls tl_token_at, which is what both of them were always asking for. */
#define TL_ITEM_ALGORITHM "DOM §7.1 Interface DOMTokenList item(index)"
#define TL_ITEM_STAGES(X)                                                                                     \
    X(TL_ITEM_READ, TL_ITEM_ALGORITHM " (null when index is at or past the token set's size, otherwise the "  \
                                      "token set's indexth token)")
enum { IDL_STEP_STAGE_BASE(TL_ITEM_STAGES) TL_ITEM_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const TL_ITEM_STEPS[] = { TL_ITEM_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_tl_item(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                      JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    IdlIndexChain *s = state;
    uint32_t i = 0;
    bool past_end = false;
    JSValue r;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* this machine makes no request that delivers a value */
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == TL_ITEM_READ,
           "§7.1's item(index) resumed into a stage the algorithm does not have — it is two sentences with no "
           "boundary between them, and the chain of questions it may ask is a cursor on this machine's own "
           "state rather than a stage apiece");
    DCHECK(argc == 1,
           "§7.1's item(index) reached its body with an argument count its declaration does not produce — "
           "`index` is REQUIRED, so §3.6's argument-count check refuses a bare item() before this body runs");
    if (concolic_is(argv[0])) {
        /* THE SIZE THIS CHAIN IS DRAWN AGAINST IS STEP 1'S OWN BOUND, read through the one door tl_size is —
           so the positions this chain walks and the number `length` reports cannot come apart. */
        int rc = idl_index_chain_run(ctx, hdr, s, argv[0], tl_size(ctx, hdr->this_val),
                                     TL_ITEM_ALGORITHM, &i, &past_end);
        if (rc)
            return rc;   /* parked at the fork */
        if (past_end) {
            *presult = JS_NULL;   /* step 1's own answer */
            return JS_STEP_DONE;
        }
    } else {
        /* The declaration ran §3.2.4.6 unsigned long's ConvertToInt(V, 32, "unsigned"), which is §3.2.4.9
           Abstract operations' modulo and not a clamp — `classList.item(2**32)` is token 0. */
        i = idl_index_arg_known(ctx, argv[0], TL_ITEM_ALGORITHM);
    }
    r = tl_token_at(ctx, hdr->this_val, i);
    *presult = JS_IsUndefined(r) ? JS_NULL : r;   /* step 1's null, reached from the backing's own spelling */
    return JS_STEP_DONE;
}

static const IdlStepDecl TL_ITEM_DECL = {
    js_tl_item, sizeof(IdlIndexChain), idl_index_chain_visit, NULL,
    TL_ITEM_ALGORITHM, TL_ITEM_STEPS, 0, NULL
};

/* The DOMString an unknown token's own example converts to, owned (free with JS_FreeCString), or NULL where it
   carries no example this flow may believe. A builtin's example is its algorithm run on its operand's example
   (solver/concolic.h's concolic_builtin_hook), never on the shape token_bytes names the unknown by: that shape is
   nobody's token, so an answer computed over it is a value no world holds. */
static const char *token_example_bytes(JSContext *ctx, JSValueConst v, size_t *len)
{
    ConcolicExState st = concolic_example_state(v);
    JSValue ex;
    const char *s;

    if (st != CONCOLIC_EX_HELD && st != CONCOLIC_EX_DETERMINED) return NULL;
    ex = concolic_example(ctx, v);
    DCHECK(!JS_IsObject(ex) && !JS_IsSymbol(ex),
           "an unknown token's example is not a primitive a DOMString conversion takes without running page code");
    s = JS_ToCStringLen(ctx, len, ex);
    JS_FreeValue(ctx, ex);
    CHECK(s, "DOMTokenList: OOM converting an unknown token's example");
    return s;
}

static JSValue js_tl_contains(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    const char *attr, *v, *tok;
    size_t vlen = 0, tlen = 0;
    lxb_dom_element_t *el = list_owner(ctx, this_val, &attr);
    JSValue out;
    bool has;

    (void)magic;
    DCHECK(el != NULL && argc >= 1,
           "DOMTokenList.contains ran on a receiver that is no DOMTokenList, or with no token — its declaration "
           "states idl_this_iface(dom_token_list_is) and §3.6's arity");
    v = list_value(el, attr, &vlen);
    /* An unknown token is an unknown answer: the domain permits both, and a concrete one here would decide
       `if (el.classList.contains(x))` for the flow and delete the other arm, which is where a bundle gates its
       admin UI. Its example is §7.1's steps run on the token's own example, and absent where it has none. */
    if (concolic_is(argv[0])) {
        JSValue ops[2];

        tok = token_example_bytes(ctx, argv[0], &tlen);
        out = tok ? JS_NewBool(ctx, value_has(v, vlen, tok, tlen)) : JS_UNDEFINED;
        if (tok) JS_FreeCString(ctx, tok);
        /* The answer reads this's token set as well as the token, so the set's attribute value is the first
           operand, by value: two lists asked of one unknown token are two values. */
        ops[0] = JS_NewStringLen(ctx, v, vlen);
        CHECK(!JS_IsException(ops[0]), "DOMTokenList: OOM spelling a token set as a derivation operand");
        ops[1] = argv[0];
        out = concolic_new_derived(ctx, "DOM §7.1 DOMTokenList contains(token)", (const JSValueConst *)ops, 2, out);
        JS_FreeValue(ctx, ops[0]);
        return out;
    }
    tok = token_bytes(ctx, argv[0], &tlen, NULL);
    if (!tok) return JS_EXCEPTION;
    has = value_has(v, vlen, tok, tlen);
    JS_FreeCString(ctx, tok);
    return JS_NewBool(ctx, has);
}

/* §7.1 `boolean supports(DOMString token)` — "Let result be the return value of validation steps called with
 * token. Return result." The four validation steps are here and the TOKEN SETS ARE NOT, because §7.1 says who
 * owns them in its own sentence: "Specifications may define supported tokens for a DOMTokenList's element and
 * attribute name." So core/html/supported_tokens.c answers which set a (element, attribute name) pair has and
 * what is in it, and this body is step 1's throw, step 2's lowercasing and steps 3-4's answer.
 *
 * WHY A PAGE READS IT, AND WHY ITS ABSENCE COST MORE THAN A MEMBER. `document.createElement("link").relList
 * .supports("modulepreload")` and `.supports("preload")` are how every modern bundler's chunk loader decides
 * which `rel` it will emit for a lazy chunk — CLAUDE.md §What-the-tool-produces names the lazy chunk as a
 * headline target. With the member absent the unguarded spelling threw `supports is not a function` and ended
 * the flow, and the guarded spelling (`relList.supports && relList.supports(x)`) took the OTHER branch on a
 * CONCRETE `undefined`, so the arm was not even forked — a whole loader path lost with nothing to say so.
 *
 * STEP 1 IS A TypeError AND NOT A `false`, and the difference is the whole reason the answer below is
 * three-state: `classList.supports("x")` and `link.sizes.supports("any")` throw in a browser because no
 * specification defines supported tokens for `class` or for `sizes`, while
 * `link.relList.supports("stylesheet")` answers false. A single boolean would have to pick one of those and
 * would be wrong about the other. */
static JSValue js_tl_supports(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    const char *attr = NULL, *tok;
    size_t tlen = 0, i;
    lxb_dom_element_t *el = list_owner(ctx, this_val, &attr);
    HtmlSupportedToken supported;
    char *lower;
    JSValue out;

    (void)magic;
    DCHECK(argc >= 1, "§7.1 `supports(token)` ran with no argument — Web IDL §3.6's arity check belongs to the "
                      "declaration and throws a TypeError before the body runs, so an empty argument list here "
                      "is a member installed without the declared argument it converts");
    DCHECK(el != NULL, "a DOMTokenList operation ran on a receiver that is no DOMTokenList — its declaration states "
           "idl_this_iface(dom_token_list_is)");
    /* An unknown token denotes its SHAPE here, the rule `value =` follows, spelled once in token_bytes; it decides
       only step 1, which the token does not enter (the example below is the token's own). */
    tok = token_bytes(ctx, argv[0], &tlen, NULL);
    if (!tok) return JS_EXCEPTION;
    /* Validation step 2: "Let lowercaseToken be token, in ASCII lowercase." */
    lower = lexbor_malloc(tlen + 1);
    CHECK(lower != NULL, "DOMTokenList: OOM lowercasing a supports() token");
    for (i = 0; i < tlen; i++) {
        char c = tok[i];
        lower[i] = (c >= 'A' && c <= 'Z') ? (char)(c - 'A' + 'a') : c;
    }
    lower[tlen] = 0;
    JS_FreeCString(ctx, tok);
    supported = html_supported_token(el, attr, lower, tlen);
    free(lower);
    /* Validation step 1. It is decided by the ELEMENT and the ATTRIBUTE NAME alone, which is why it is asked
       after the conversion and not before it: §7.1 converts the argument first (Web IDL runs the declaration's
       coercion, and a `toString` that throws must throw) and only then looks at the pair. */
    if (supported == HTML_TOKENS_UNDEFINED)
        return JS_ThrowTypeError(ctx, "no supported tokens are defined for the `%s` attribute of this element",
                                 attr);
    if (!concolic_is(argv[0])) return JS_NewBool(ctx, supported == HTML_TOKENS_PRESENT);
    /* An unknown token is an unknown answer, carrying the operand's source as every builtin over unknown input
       does. Step 1 above is decided by the element and the attribute name alone, so the shape could answer it;
       steps 2 to 4 are about the token, so the example is those steps run on the token's own example, and absent
       where it has none. */
    tok = token_example_bytes(ctx, argv[0], &tlen);
    out = JS_UNDEFINED;
    if (tok) {
        lower = lexbor_malloc(tlen + 1);
        CHECK(lower != NULL, "DOMTokenList: OOM lowercasing a supports() token's example");
        for (i = 0; i < tlen; i++) {
            char c = tok[i];
            lower[i] = (c >= 'A' && c <= 'Z') ? (char)(c - 'A' + 'a') : c;
        }
        lower[tlen] = 0;
        JS_FreeCString(ctx, tok);
        out = JS_NewBool(ctx, html_supported_token(el, attr, lower, tlen) == HTML_TOKENS_PRESENT);
        free(lower);
    }
    {
        /* The supported tokens are the element's and the attribute's (HTML's, through supported_tokens.h), so
           the pair is the first operand, by value: one unknown token asked of `link.relList` and of
           `a.relList` is two values. */
        size_t ln = 0;
        const lxb_char_t *local = lxb_dom_element_local_name(el, &ln);
        char *owner = lexbor_malloc(ln + strlen(attr) + 2);
        JSValue ops[2];

        CHECK(local != NULL && owner != NULL, "DOMTokenList: OOM spelling a supports() owner as an operand");
        memcpy(owner, local, ln);
        owner[ln] = ' ';
        memcpy(owner + ln + 1, attr, strlen(attr) + 1);
        ops[0] = JS_NewString(ctx, owner);
        free(owner);
        CHECK(!JS_IsException(ops[0]), "DOMTokenList: OOM spelling a supports() owner as an operand");
        ops[1] = argv[0];
        out = concolic_new_derived(ctx, "DOM §7.1 DOMTokenList supports(token)", (const JSValueConst *)ops, 2, out);
        JS_FreeValue(ctx, ops[0]);
        return out;
    }
}

/* ONE TOKEN ARGUMENT, held as the bytes the walk compares against. A list of these is what makes `add` and
   `remove` variadic without a second mutation body.
   `taint` IS THE SAME FIELD token_bytes RESOLVES, CARRIED RATHER THAN RE-ASKED — solver/dom_cow.h's "VALUE AND
   TAINT ARE ONE WRITE" read over a list: the branch that decided these bytes is the branch that knows whether
   they are a source's shape, so a second `concolic_is` at the composition would be two answers to one
   question. JS_UNDEFINED is "these bytes are concrete", which is what makes `!JS_IsUndefined(taint)` the
   whole test and no second predicate necessary. IT HOLDS THE CONCOLIC VALUE ITSELF AND NEVER A LABEL BESIDE
   ONE — the update steps' banner says why the word `taint` is kept and why it is not what the word usually
   means. */
typedef struct { const char *s; size_t len; JSValueConst taint; } TlToken;

/* Is `tok` one of the tokens THIS CALL named? §7.1 remove's step 2 is "for each token of tokens: remove token
   from this's token set", so the walk asks the whole argument list rather than one position. */
static bool tl_named(const TlToken *a, int na, const char *tok, size_t tlen)
{
    int i;
    for (i = 0; i < na; i++)
        if (a[i].len == tlen && memcmp(a[i].s, tok, tlen) == 0) return true;
    return false;
}

/* ---- the attribute's provenance ---------------------------------------------------------------------------- */
/* ONE BYTE RANGE OF THE SERIALIZED VALUE THAT IS AN ARGUMENT'S SHAPE. The update steps write ONE value and the
   taint shadow holds ONE JSValue per attribute, so the mutation's provenance is that value NAMING EVERY SOURCE
   that reached it — which is what a concatenation through `concolic_add_hook` mints ("ONE concolic, ONE
   identity, a domain over the SET"). The decomposition is recorded first and consumed afterwards because the
   two passes answer different questions: whether the composition CAN be faithful, and then what it is. */
typedef struct { size_t off, len; JSValueConst src; } TlPiece;

/* Can the §1.2 "Ordered sets" walk over the serialized value find this argument's bytes AS ONE TOKEN? It is
   the precondition the matching below rests on and it is established by §7.1 add/remove's step 1 (toggle's and
   replace's steps 1-2), which have already thrown for an empty token and for one holding ASCII whitespace. */
static bool tl_tok_walkable(const char *s, size_t n)
{
    size_t i;
    if (n == 0) return false;
    for (i = 0; i < n; i++) if (is_ws(s[i])) return false;
    return true;
}

/* DOES A CONCRETE RUN SURVIVE THE ROUND TRIP THE COMPOSITION PUTS IT THROUGH? This is the whole of what keeps
   the composed value from reporting bytes the attribute does not hold, and it is a GUARD and not an assert
   because what it tests is PAGE BYTES: core/dom/element.c's `js_el_get_attribute` answers the taint shadow
   FIRST and hands the taint out AS THE VALUE, so a taint whose shape is not the attribute's bytes is a
   fabricated observation of the kind §RUN-DON'T-MATCH forbids — and a DCHECK over it would hand any
   page an abort switch, which §WHOSE-BYTES-STATE-THE-VALUE forbids.
   IT IS THE ROUND TRIP AND NOT A UTF-8 PREDICATE, which is the difference between one question and an
   enumeration of the ways an answer can be wrong. concolic_add_hook spells a concrete operand's shape with
   JS_ToCString and strlen, and the engine's own string constructor maps an invalid byte to one U+FFFD
   (js_new_string_len_or_null's own account of its scan) while strlen stops at an interior NUL — both of which
   a `class` attribute may legitimately hold, since §7.1 forbids only whitespace in a token. Asking the round
   trip asks all of that at once and cannot go stale against either spelling.
   AND IT RUNS BEFORE ANY HOOK CALL, which is why it is its own pass: minting a derivation and discarding it
   would spend whatever a mint costs on a composition this function has already decided not to make. */
static bool tl_run_faithful(JSContext *ctx, const char *s, size_t n)
{
    JSValue v = JS_NewStringLen(ctx, s, n);
    const char *back;
    size_t blen = 0;
    bool ok;

    if (!JS_IsString(v)) {
        /* the only refusal here is a length no JS string can hold, and it leaves a throw standing that belongs
           to no statement the page wrote — see concolic.c's own drain for the same pair. */
        JS_FreeValue(ctx, v);
        if (JS_HasException(ctx)) JS_FreeValue(ctx, JS_GetException(ctx));
        return false;
    }
    back = JS_ToCStringLen(ctx, &blen, v);
    ok = back != NULL && blen == n && strlen(back) == n && memcmp(back, s, n) == 0;
    if (back) JS_FreeCString(ctx, back);
    JS_FreeValue(ctx, v);
    return ok;
}

/* THE SHAPE THE COMPOSED TAINT CARRIES, ASKED OF THE VALUE AND NOT OF THE PLAN — a function because a DCHECK's
   condition may have no effects and reading the shape three times in one expression is the same question
   asked three ways. */
static bool tl_shape_is(JSValueConst taint, const char *out, size_t out_len)
{
    const char *sh = concolic_shape_c(taint);

    /* concolic_name_cstr's OWN fallback, so the two cannot disagree about what a shapeless concolic spells:
       token_bytes put THESE bytes in `out`, so the assertion is about the attribute's provenance rather than
       about whether a shape pointer happened to be present. */
    if (!sh) sh = "{}";
    return strlen(sh) == out_len && memcmp(sh, out, out_len) == 0;
}

/* ONE CONCATENATION, THROUGH THE ENGINE'S OWN `+`. `acc` JS_UNDEFINED means NOTHING ACCUMULATED YET and is
   unambiguous: every piece is a String or a concolic and neither is undefined. Both arguments are CONSUMED,
   which is js_add_slow's stack effect and the hook's.
   THE HOOK NEVER DECLINES HERE AND THE DFAIL ASSERTS IT RATHER THAN HANDLING IT. It returns 0 having consumed
   nothing when NEITHER operand is concolic, and `JS_ConcatString` is static in quickjs.c with no exported
   twin, so a decline would have nowhere to go. The composition is ordered so it cannot happen: the leading
   concrete run is minted as ONE string and the first hook call therefore pairs it with a source, after which
   `acc` is a derivation and every later call has a concolic operand. So an arrival names the one cause left,
   which is the value semantics not being installed in this host. */
static bool tl_taint_join(JSContext *ctx, JSValue *acc, JSValue piece)
{
    JSValue sp[2];

    if (JS_IsUndefined(*acc)) { *acc = piece; return true; }
    sp[0] = *acc;                      /* the accumulator's reference moves onto the stack */
    sp[1] = piece;
    if (!concolic_add_hook(ctx, sp + 2, JS_CONCOLIC_ADD_CONCAT)) {
        DFAIL("§7.1's update steps composed an attribute out of a token this component has already "
              "established is UNKNOWN and the concatenation declined both operands — the concolic value "
              "semantics are not installed in this host, so every operator over an unknown falls through to "
              "the ordinary-object path and the next coercion throws out of an expression the page never "
              "wrote (solver/concolic.h: concolic_install_hooks)");
        /* THE RELEASE ARM, AND IT IS NOT core/html/document_write.c's FOR §AND-THE-ARM-BENEATH-A-`DFAIL`'s
           REASON: that site's result is the MARKUP a sink must receive, so it has to answer with something,
           while this one's is a PROVENANCE the attribute may legitimately not have. A decline consumed
           neither operand, so both are still ours — and the alternative of returning the left one is the
           arm that matters, because it is a taint whose shape is a PREFIX of the attribute and a sink would
           report bytes the DOM does not hold. The caller's answer is dom_cow.h's positive statement. */
        JS_FreeValue(ctx, sp[0]);
        JS_FreeValue(ctx, sp[1]);
        *acc = JS_UNDEFINED;
        return false;
    }
    *acc = sp[0];
    return true;
}

/* ONE CONCRETE RUN AS A PIECE. tl_run_faithful has already minted these exact bytes, so an arrival at the
   CHECK is the allocator and nothing else — which is what §Offensive-programming makes an OOM. */
static JSValue tl_taint_run(JSContext *ctx, const char *s, size_t n)
{
    JSValue v = JS_NewStringLen(ctx, s, n);

    CHECK(JS_IsString(v), "DOMTokenList: OOM minting a concrete run of a token-set write's provenance");
    return v;
}

/* THE PROVENANCE OF THE VALUE §7.1's UPDATE STEPS ARE ABOUT TO WRITE — one JSValue whose SHAPE is the
   serialized token set byte for byte and whose IDENTITY names every argument that reached it. Owned; or
   JS_UNDEFINED, which dom_cow.h makes the positive statement that no source describes this attribute.
 *
 * A RANGE EQUAL TO AN ARGUMENT'S SHAPE NAMES THAT ARGUMENT, which is ONE rule over all three places the
 * mutation emits bytes — a kept token, §7.1 replace step 4's substitution, an appended token — rather than
 * three bookkeeping sites inside the two loops that could come to disagree. It is also what makes the
 * DEDUPLICATION right instead of a hole: §1.2's set semantics emit a token once, so `add(x)` over a set that
 * already spells x appends nothing, and the rule still names x because the bytes the attribute holds ARE x's
 * shape. token_bytes decided that denotation, and it is the same decision whichever loop put the bytes there.
 *
 * THE WALK IS OVER THE SERIALIZED VALUE AND IS EXHAUSTIVE OVER IT, because a token is whitespace-free (the
 * DCHECK below is that precondition) and the ordered set serializer separates tokens with one U+0020: so every
 * byte of `out` is inside exactly one token or inside a separator, the matched ranges are disjoint and in
 * order, and every gap between them is concrete BY CONSTRUCTION with nothing left to record.
 *
 * NAMED RESIDUAL — NOT COVERED: a source whose bytes are in the attribute for a reason the SERIALIZED VALUE
 * does not show. Two shapes of that: a token KEPT from the existing attribute whose bytes an earlier unknown
 * write put there and which no argument of THIS call spells, and a run whose round trip is not faithful. Both
 * are a taint the attribute does not get, never a wrong one. WHAT THE NEXT DIFF BUILDS: a derived concolic
 * whose IDENTITY may name a source its SHAPE does not contain, which is a widening of what solver/concolic.c
 * admits and not a change at this call site — the add hook cannot mint one, because its shape is a function of
 * its operands' shapes alone and the shape here must stay the attribute's own bytes. HOW ITS ABSENCE SHOWS: an
 * attribute two mutations wrote, read back through a sink, names the sources of the LAST mutation's own
 * arguments and no earlier one, so an @S search starts for one breakout where the page admits two.
 *
 * AND THE OLD TAINT CANNOT BE DECOMPOSED BACK ONTO THE TOKENS IT SPANS, which is why the first of those is a
 * bound rather than a gap in the plan: the shadow holds ONE value for the whole attribute, and which of its
 * tokens a source supplied is not recoverable from it. */
static JSValue tl_mutation_taint(JSContext *ctx, const char *out, size_t out_len, const TlToken *a, int na)
{
    const char *p = out, *end = out + out_len, *t;
    size_t tlen, prev = 0;
    TlPiece *pc;
    int npc = 0, i, any = 0;
    JSValue acc = JS_UNDEFINED;

    for (i = 0; i < na; i++) {
        if (JS_IsUndefined(a[i].taint)) continue;
        DCHECK(tl_tok_walkable(a[i].s, a[i].len),
               "§7.1 add/remove's step 1 (toggle's and replace's steps 1-2) throws for a token that is empty "
               "or holds ASCII whitespace, and this walk finds an argument's bytes only AS ONE TOKEN of the "
               "ordered set serializer's output — so a shape arriving here that the walk cannot match means "
               "that validation no longer runs ahead of the serialization, and the provenance of every "
               "mutation naming such a token would go missing with nothing to report it");
        any = 1;
    }
    if (!any) return JS_UNDEFINED;     /* no unknown reached this call: the write is concrete and CLEARS */

    /* AT MOST ONE PIECE PER ARGUMENT, asserted rather than argued from the loops: §1.2's set semantics emit a
       token once, so a second range equal to an argument's shape cannot exist in `out`. */
    pc = lexbor_calloc((size_t)na, sizeof *pc);
    CHECK(pc != NULL, "DOMTokenList: OOM recording the provenance of a token-set write");
    while (token_next(&p, end, &t, &tlen)) {
        size_t off = (size_t)(t - out);
        for (i = 0; i < na; i++)
            if (!JS_IsUndefined(a[i].taint) && a[i].len == tlen && memcmp(a[i].s, t, tlen) == 0) break;
        if (i == na) continue;
        /* A DCHECK AND A REFUSAL, NOT ONE OR THE OTHER — quickjs.c's own string constructor states the pair:
           the bound is an invariant of THIS codebase and so is assertable, and the release arm must still
           answer because §Offensive-programming's release exemption is not a licence to write past an
           allocation. */
        DCHECK(npc < na,
               "the ordered set serializer emitted more ranges equal to an argument's shape than there are "
               "arguments — DOM §1.2 \"Ordered sets\" holds each token once and the emission dedups against "
               "the value built so far, so a repeat means that set semantics no longer hold and the "
               "provenance below would be composed over a value this walk cannot describe");
        if (npc >= na) break;
        pc[npc].off = off; pc[npc].len = tlen; pc[npc].src = a[i].taint;
        npc++;
    }
    /* EVERY UNKNOWN THIS CALL NAMED WAS REMOVED OR WAS NEVER EMITTED, so the value the update steps write
       holds none of their bytes and the attribute carries no source — `remove(<an unknown>)` is exactly that
       and its write is as concrete as any other. */
    if (npc == 0) { free(pc); return JS_UNDEFINED; }

    /* THE FAITHFULNESS OF EVERY CONCRETE GAP, DECIDED BEFORE THE FIRST MINT — see tl_run_faithful. */
    prev = 0;
    for (i = 0; i <= npc; i++) {
        size_t gap_end = (i == npc) ? out_len : pc[i].off;
        if (gap_end > prev && !tl_run_faithful(ctx, out + prev, gap_end - prev)) { free(pc); return JS_UNDEFINED; }
        if (i < npc) prev = pc[i].off + pc[i].len;
    }

    prev = 0;
    for (i = 0; i < npc; i++) {
        if (pc[i].off > prev && !tl_taint_join(ctx, &acc, tl_taint_run(ctx, out + prev, pc[i].off - prev)))
            break;
        if (!tl_taint_join(ctx, &acc, JS_DupValue(ctx, pc[i].src))) break;
        prev = pc[i].off + pc[i].len;
    }
    if (i == npc && prev < out_len)
        tl_taint_join(ctx, &acc, tl_taint_run(ctx, out + prev, out_len - prev));
    free(pc);
    if (JS_IsUndefined(acc)) return JS_UNDEFINED;   /* the concatenation declined — see tl_taint_join */
    DCHECK(tl_shape_is(acc, out, out_len),
           "§7.1's update steps composed a provenance whose SHAPE is not the value they are about to write — "
           "core/dom/element.c's `js_el_get_attribute` answers the taint shadow FIRST and hands the taint out "
           "AS the attribute's value, so a shape that is not those bytes reports a value the DOM does not "
           "hold. Every byte-level reason a round trip can diverge was refused above, so an arrival here is "
           "the concatenation's own shape rule having changed (solver/concolic.c: concolic_add_hook spells it "
           "display(a) ++ display(b))");
    return acc;
}

/* THE ONE MUTATION, under four names. add/remove/toggle/replace differ only in which tokens they mean to be
   present afterwards, so they build the new value the same way: walk the existing tokens, decide each, then
   append what is newly wanted. Four bodies would be four chances to disagree about whitespace and duplicates.
   magic 0 = add, 1 = remove, 2 = toggle, 3 = replace.
 *
 * §7.1 `add(tokens…)` AND `remove(tokens…)` ARE `DOMString... tokens`, AND THEIR THREE STEPS ARE THREE PASSES
 * IN THAT ORDER — step 1 validates EVERY token, step 2 applies EVERY token, step 3 runs the update steps ONCE.
 * Both halves of that order are observable and neither is what a token-at-a-time loop produces:
 * `classList.add('a','')` must throw a "SyntaxError" DOMException having added NOTHING, and
 * `classList.add('a','b')` must produce ONE attribute change step, one mutation record and one delta entry
 * rather than two. So every token is collected, then every token is checked, and only then does the walk
 * below start. toggle and replace are the same shape at a fixed token count: toggle's steps 1-2 and replace's
 * steps 1-2 are those same two throws over the one (or two) tokens their IDL lists. */
static JSValue js_tl_mutate(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    const char *attr, *v, *p, *end, *t;
    size_t vlen = 0, tlen, tok_bytes = 0;
    lxb_dom_element_t *el = list_owner(ctx, this_val, &attr);
    char *out = NULL;
    size_t out_len = 0, out_cap = 0;
    JSValue result = JS_UNDEFINED;
    TlToken *a = NULL;
    int i, na;
    bool force_given = false, force = false, present = false, want;

    /* WHICH ARGUMENTS ARE TOKENS, read off the same IDL the declaration states rather than assumed. `add` and
       `remove` are `DOMString... tokens`, so EVERY argument is a token and how many there are is the page's
       to decide; `toggle(token, optional force)` has one token and a boolean beside it; `replace(token,
       newToken)` has two tokens. */
    na = (magic == 0 || magic == 1) ? argc : (magic == 3 ? 2 : 1);
    /* Web IDL §3.6 "Overload resolution algorithm" step 5 throws the TypeError for a call that reached fewer
       than the required positions, and it belongs to the DECLARATION — so toggle or replace arriving here with
       fewer is a member installed without the arguments it converts, not a page doing something. add and
       remove require NOTHING, because Web IDL §2.5.8 "Overloading"'s compute the effective overload set ends by
       appending the empty tuple for a final variadic argument: `classList.add()` is a legal call. */
    DCHECK(magic != 2 || argc >= 1,
           "§7.1 `toggle(token, optional force)` ran with no token — Web IDL §3.6 \"Overload resolution "
           "algorithm\" step 5's required-argument check belongs to the declaration and throws before this "
           "body runs, so an empty argument list here is a member installed without the token it converts");
    DCHECK(magic != 3 || argc >= 2,
           "§7.1 `replace(token, newToken)` ran with fewer than two arguments — Web IDL §3.6 \"Overload "
           "resolution algorithm\" step 5's required-argument check belongs to the declaration and throws "
           "before this body runs, so a short argument list here is a member installed without its positions");
    DCHECK(el != NULL, "a DOMTokenList operation ran on a receiver that is no DOMTokenList — its declaration states "
           "idl_this_iface(dom_token_list_is)");
    if (na) {
        a = lexbor_calloc((size_t)na, sizeof *a);
        CHECK(a != NULL, "DOMTokenList: OOM collecting a token-list mutation's tokens");
        /* JS_UNDEFINED IS NOT ALL-ZERO BYTES (JS_TAG_UNDEFINED is 3), so a calloc'd `taint` is no JSValue at
           all. Every one of them is written by token_bytes below before the composition reads it, and this
           line is what keeps that from being a property of where the `goto out`s happen to be. */
        for (i = 0; i < na; i++) a[i].taint = JS_UNDEFINED;
    }
    for (i = 0; i < na; i++) {
        a[i].s = token_bytes(ctx, argv[i], &a[i].len, &a[i].taint);
        if (!a[i].s) { result = JS_EXCEPTION; goto out; }
        tok_bytes += a[i].len;
    }
    /* §7.1 add/remove STEP 1, and toggle's steps 1-2 / replace's steps 1-2 — a SEPARATE PASS over the whole
       list, so a bad token in any position leaves the list untouched instead of half-mutated. */
    for (i = 0; i < na; i++)
        if (token_check(ctx, a[i].s, a[i].len) < 0) { result = JS_EXCEPTION; goto out; }
    if (magic == 2 && argc > 1 && !JS_IsUndefined(argv[1])) {
        force_given = true;
        /* §7.1 toggle's steps 3-5 branch on `force`, and this read is a plain coercion of a value that is
           ALREADY a real boolean: an IDL_BOOLEAN position is IDL_CONCOLIC_FORKS, so the conversion in
           core/idl_args.c asked §7.1.2 ToBoolean of it at the BRANCH seam before this body was entered — the
           same gate `if (flags.beta)` would ask, filed under the same key — and placed one truth value per
           world. `toggle(cls, flags.beta)` over unknown input therefore reaches here twice, in two
           flows, one adding the class and one removing it — which is what this line used to name as the
           residual it could not build. It is NOT a body's own fork and must not become one: the ask belongs to
           the boundary, where forty-odd members share it, and a second one here would fork a value that has
           already been decided. */
        force = JS_ToBool(ctx, argv[1]);
    }
    v = list_value(el, attr, &vlen);
    if (na) present = value_has(v, vlen, a[0].s, a[0].len);
    /* §7.1 toggle STEPS 3.2 AND 5 RETURN WITHOUT RUNNING THE UPDATE STEPS, and that is the whole difference
       between a no-op and a write. `toggle(t, true)` on a token that is already there answers true at step 3.2;
       `toggle(t, false)` on one that is absent answers false at step 5. Neither touches the token set, so
       neither may touch the attribute — this ran the update steps regardless, so a no-op toggle rewrote `class`
       with its own current value and produced an attribute change step, a mutation record and a delta entry a
       browser never produces. The condition is exactly "force was given and it already agrees with reality". */
    if (magic == 2 && force_given && force == present) {
        result = JS_NewBool(ctx, force);
        goto out;
    }
    /* §7.1 replace STEP 3 RETURNS WITHOUT RUNNING THE UPDATE STEPS — "If this's token set does not contain
       token, then return false" — the same shape as toggle's steps 3.2 and 5 above, and the spec says so in
       its own words a line later ("The update steps are not always run for replace() for web compatibility").
       Without it a replace naming an absent token re-serialised the attribute anyway, so `class="a  a"` became
       `class="a"` and produced an attribute change step, a mutation record, a custom element's
       attributeChangedCallback and a delta entry that a browser never produces. */
    if (magic == 3 && !present) {
        result = JS_FALSE;
        goto out;
    }
    /* §7.1 toggle's answer is whether the token is present AFTERWARDS, and with `force` it is force itself. */
    want = (magic == 0) ? true
         : (magic == 1) ? false
         : (magic == 2) ? (force_given ? force : !present)
         : true;                          /* replace: step 3 above already returned for an absent token */

    /* Every kept token costs at most its own bytes plus one separator, and the source separated it by at least
       one byte, so the existing set fits in `vlen`; the appended (or substituted) tokens cost their bytes plus
       one separator each. */
    out_cap = vlen + tok_bytes + (size_t)na + 2;
    out = lexbor_malloc(out_cap);
    CHECK(out != NULL, "DOMTokenList: OOM building the updated token set");
    p = v; end = v + vlen;
    while (token_next(&p, end, &t, &tlen)) {
        const char *keep = t;
        size_t keep_len = tlen;
        if (magic == 3) {
            if (tlen == a[0].len && memcmp(t, a[0].s, tlen) == 0) {
                keep = a[1].s; keep_len = a[1].len;   /* §7.1 replace step 4, in place */
            }
        } else if (!want && tl_named(a, na, t, tlen)) {
            continue;                     /* remove (ANY of the named tokens), or toggle to absent */
        }
        /* DOM §1.2 "Ordered sets"' set semantics: a token already emitted is not emitted twice. */
        if (value_has(out, out_len, keep, keep_len)) continue;
        if (out_len) out[out_len++] = ' ';
        memcpy(out + out_len, keep, keep_len);
        out_len += keep_len;
    }
    /* §7.1 add's step 2 (and toggle's step 4): APPEND each named token, IN THE ORDER THE PAGE WROTE THEM, to
       a SET — so `add('a','b')` with `a` already there appends `b` alone, and `add('c','c')` appends one `c`,
       because appending to a set that already holds the token does nothing. */
    if (want && magic != 3)
        for (i = 0; i < na; i++) {
            if (value_has(out, out_len, a[i].s, a[i].len)) continue;
            if (out_len) out[out_len++] = ' ';
            memcpy(out + out_len, a[i].s, a[i].len);
            out_len += a[i].len;
        }
    /* §7.1 add/remove STEP 3, ONCE — never once per token. It runs even for `classList.add()`, which names no
       token at all: step 1 and step 2 iterate an empty list and step 3 still runs the update steps, so an
       element carrying `class="a  a  b"` is re-serialised to `class="a b"`. That is the spec's own
       normalisation and not a stray write — the update steps' step 1 is what keeps it from CREATING an
       attribute on an element that has none. */
    {
        /* §7.1 add/remove STEP 3's VALUE AND ITS PROVENANCE ARE ONE WRITE — solver/dom_cow.h's rule, which is
           why the composition happens HERE rather than at the chokepoint: the serialized bytes are the one
           place the argument identities are already gone, and this is the last frame that still holds them.
           OWNED, and freed on the spot: attr_shadow_set DUPS what it is handed. */
        JSValue taint = tl_mutation_taint(ctx, out, out_len, a, na);
        list_update_steps(el, attr, out, out_len, taint);
        JS_FreeValue(ctx, taint);
    }
    if (magic == 2)      result = JS_NewBool(ctx, want);
    else if (magic == 3) result = JS_TRUE;   /* §7.1 replace step 6 — step 3 owns the absent case */
out:
    free(out);
    for (i = 0; i < na; i++)
        if (a[i].s) JS_FreeCString(ctx, a[i].s);
    free(a);
    return result;
}

/* §7.1 `getter DOMString? item(unsigned long index)` — the INDEXED PROPERTY GETTER, which is what `list[0]`
   is. Its backing is the same attribute every other member reads, so nothing here caches and nothing goes
   stale: the index is resolved against the class attribute at the moment it is asked.
   §7.1's supported property indices "are the numbers in the range zero to object's token set's size − 1", so
   this is tl_size — the same door `length` and `item`'s bound read, rather than `length`'s JSValue minted and
   converted straight back, which was a second spelling of one number with a coercion in the middle. */
static uint32_t tl_length(JSContext *ctx, JSValueConst self)
{
    return tl_size(ctx, self);
}

/* THE LOOKUP REACHES THE TOKEN SET DIRECTLY, AND USED TO REACH IT THROUGH THE MEMBER. It built a JS_NewUint32,
   called js_tl_item with a one-argument argv, and folded that member's null back into JS_UNDEFINED — one
   algorithm wearing the other's argument list, and the reason the member could not become a step machine while
   it stood. tl_token_at is what both callers were asking for, and it already answers in the spelling
   idl_indexed.c's contract requires, so there is no fold left here to get wrong.
   THE UNKNOWN-INDEX QUESTION THE MEMBER ASKS STILL DOES NOT ARISE HERE, and that is a statement about the two
   paths rather than an omission: the key reaching idl_indexed_own_property is a JSAtom, so whatever produced it
   has already been through ToPropertyKey and what arrives is a real string. */
static JSValue tl_item(JSContext *ctx, JSValueConst self, uint32_t i)
{
    return tl_token_at(ctx, self, i);   /* past the end is JS_UNDEFINED, which is "not a property" */
}

static const IdlIndexedDecl TOKEN_LIST_INDEXED = { "DOMTokenList", tl_length, tl_item, NULL };

/* Web IDL §3.7 Interfaces' implementation-check over DOMTokenList: every list is an indexed object built with
   TOKEN_LIST_INDEXED, and every such object carries its element (js_el_token_list). */
static bool dom_token_list_is(JSValueConst v)
{
    return idl_indexed_is(v, &TOKEN_LIST_INDEXED);
}

/* ---- the interface ----------------------------------------------------------------------------------------- */
/* EVERY `[SameObject] readonly attribute DOMTokenList` REFLECTION, under one getter whose MAGIC is which one —
   §4.9's `classList`, §4.6.7's `relList`, §4.2.4's `sizes`, §4.8.5's `sandbox`. They differ only in the content
   attribute the list views, which the list carries, so one getter is not a shortcut: four bodies would be four
   chances to disagree about the cache, the owner slot and the attribute.
   [SameObject] is the SAME object every time, cached on the element's wrapper (so per-flow, like the wrapper).
   A fresh list per read would make `a.relList === a.relList` false, and a page that keeps the list and mutates
   it later would be mutating a corpse. */
static JSValue js_el_token_list(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSAtom k, ok;
    JSValue list;

    DCHECK(g_ready, "a token-list reflection was read before dom_token_list_init built its prototype");
    DCHECK(magic >= 0 && magic < TL_N, "a token-list reflection was installed with a magic §7.1 does not name");
    if (!JS_IsObject(this_val)) return JS_UNDEFINED;
    k = JS_ValueToAtom(ctx, g_key[magic]);
    if (k == JS_ATOM_NULL) return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &list, this_val, k) <= 0) list = JS_UNDEFINED;
    if (!JS_IsObject(list)) {
        JS_FreeValue(ctx, list);
        JSValue tl_proto = dom_token_list_proto(ctx);
        list = idl_indexed_new(ctx, tl_proto, &TOKEN_LIST_INDEXED);
        JS_FreeValue(ctx, tl_proto);
        CHECK(!JS_IsException(list), "DOMTokenList: OOM allocating a token-list reflection");
        ok = JS_ValueToAtom(ctx, g_owner_key);
        CHECK(ok != JS_ATOM_NULL, "the DOMTokenList owner key could not be reached");
        JS_DefinePropertyValue(ctx, list, ok, JS_DupValue(ctx, this_val), 0);
        JS_FreeAtom(ctx, ok);
        ok = JS_ValueToAtom(ctx, g_which_key);
        CHECK(ok != JS_ATOM_NULL, "the DOMTokenList reflection key could not be reached");
        JS_DefinePropertyValue(ctx, list, ok, JS_NewInt32(ctx, magic), 0);
        JS_FreeAtom(ctx, ok);
        JS_DefinePropertyValue(ctx, (JSValue)this_val, k, JS_DupValue(ctx, list), 0);
    }
    JS_FreeAtom(ctx, k);
    return list;
}

/* `this_is` and `iface` are the receiver interface §3.7.6's getter brands against (idl_install_accessor_this),
   or NULL for a reflection installed with no receiver test. */
static void token_list_install(JSContext *ctx, JSValueConst proto, const char *member, IdlThisIs this_is,
                               const char *iface)
{
    int i;

    /* THE MEMBER INSTALLED IS THE ONE THE INTERFACE ASKED FOR. `TL_MEMBERS[i]` is the same bytes — strcmp just
       said so — and naming the table cell instead said, to anything reading this line, that a call installs all
       four of §7.1's reflections on whichever prototype it was handed. Which member and which prototype are
       both the CALLER's, and an install a reader cannot attribute is an install a reader cannot review. */
    /* AND IT IS INSTALLED WITH A SETTER, because every one of these is `[PutForwards=value]` and a `readonly`
       IDL attribute carrying that extended attribute HAS one — Web IDL §3.7.6 Attributes' create-an-attribute-
       setter takes its 4.5.8 branch for exactly this case. Installing `-1` made `el.classList = "a b"` a SILENT
       NO-OP on a non-strict page and a TypeError on a strict one, where a browser sets the list's `value` and
       therefore the content attribute; the same was true of `relList`, `sizes` and `sandbox`. The forwarding is
       core/idl_args.c's ONE machine parameterised by the (id, forwardId) pair — nothing about it is this
       component's algorithm — and the pair is (this member's name, "value") for all five. */
    for (i = 0; i < TL_N; i++)
        if (!strcmp(TL_MEMBERS[i], member)) {
            DCHECK(g_put_forwards_id[i] >= 0,
                   "a token-list reflection was installed before dom_token_list_init declared its "
                   "[PutForwards=value] setter — §3.7.6's 4.5.8 branch is the member's whole write half");
            if (this_is)
                idl_install_accessor_this(ctx, proto, member, js_el_token_list, i, g_put_forwards_id[i], this_is,
                                          iface);
            else
                idl_install_accessor(ctx, proto, member, js_el_token_list, i, g_put_forwards_id[i]);
            return;
        }
    DFAIL("an interface asked for a token-list reflection §7.1 does not name — the member name and the content "
          "attribute it views come from one list, and a name outside it has no attribute to be a view over");
}

void dom_token_list_install_reflection(JSContext *ctx, JSValueConst proto, const char *member)
{
    token_list_install(ctx, proto, member, NULL, NULL);
}

void dom_token_list_init(JSContext *ctx)
{
    JSClassDef d = { "DOMTokenList" };

    DCHECK(!g_ready, "dom_token_list_init ran twice — the interface is declared once per AGENT");
    idl_indexed_declare(&TOKEN_LIST_INDEXED);
    {
        int i;
        for (i = 0; i < TL_N; i++) {
            g_key[i] = JS_NewPrivateSymbol(ctx, TL_MEMBERS[i]);
            CHECK(!JS_IsException(g_key[i]), "a DOMTokenList [SameObject] slot key could not be allocated");
            /* §3.3.10 [PutForwards=value] — the pair is (this member's name, "value") and the machine is
               core/idl_args.c's. Declared in the SAME loop as the slot key so a reflection added to the list
               above cannot gain an identity slot and miss its write half. */
            g_put_forwards_id[i] = idl_setter_id_put_forwards(ctx, TL_MEMBERS[i], "value");
        }
    }
    g_owner_key = JS_NewPrivateSymbol(ctx, "tokenListOwner");
    g_which_key = JS_NewPrivateSymbol(ctx, "tokenListReflection");
    CHECK(!JS_IsException(g_which_key) && !JS_IsException(g_owner_key),
          "the DOMTokenList slot keys could not be allocated");
    JS_NewClassID(JS_GetRuntime(ctx), &g_tl_class);
    JS_NewClass(JS_GetRuntime(ctx), g_tl_class, &d);
    agent_state_class("element", &g_tl_class, "DOM §7.1 \"Interface DOMTokenList\"'s class");
    g_set_value_id = idl_setter_id(ctx, IDL_DOMSTRING, false, js_tl_set_value, 0);
    /* §7.1 writes `getter DOMString? item(unsigned long index)` and carries NO [EnforceRange], so §3.2.4.9
       Abstract operations' ConvertToInt modulo IS the specified behaviour and there is nothing here to throw.
       The type states the SIGN, which is the whole of what it decides — see js_tl_item for the negative branch
       this replaced and for why nothing could observe that it was wrong. */
    /* §7.1's `item` IS A MACHINE — a declaration and not a dispatch, since there is no second body for
       anything to select against. `index` is REQUIRED, and it can be unknown external input. */
    g_item_id = idl_method_id_step(ctx, (const IdlArgType[]){ IDL_UNSIGNED_LONG }, 1, NULL, 0, &TL_ITEM_DECL, 0);
    idl_this_iface(dom_token_list_is, "DOMTokenList");
    g_contains_id = idl_method_id(ctx, IDL_1STR, 1, js_tl_contains, 0);
    idl_this_iface(dom_token_list_is, "DOMTokenList");
    /* §7.1 `undefined add(DOMString... tokens)` and `undefined remove(DOMString... tokens)` — THE TAIL IS
       DECLARED, so the body takes as many tokens as the page passed. It declared ONE, and Web IDL §3.6
       "Overload resolution algorithm" step 3 makes argcount min(maxarg, n): `classList.add('a','b')` reached
       the body with argc == 1, the second argument was never even CONVERTED, and the class was DROPPED WITH
       NOTHING TO SAY SO — no throw, no record, and a page whose CSS selector then never matches, whose
       `contains` answers wrong, and whose gated branch the solver takes down the wrong arm.
       AND THE IDL AUDIT CANNOT SEE THIS, WHICH A COMMENT HERE ONCE SAID IT COULD. idlgen.mjs compares the
       spec's member NAMES and KINDS against what a component installs, so an installed `add` reads as present
       whatever its signature says — the interface reported "complete" for as long as the gap existed. A
       signature is checked by READING THE IDL, and the check that survives is that the declaration states the
       tail rather than that a comment describes it.
       THE ARITY FOLLOWS FROM THE SAME PLACE. Web IDL §3.7.7 "Operations" builds the function with "the length
       of the shortest argument list in the entries in S" at argument count 0, and §2.5.8 "Overloading"'s
       compute the effective overload set ends by appending the empty tuple for a final variadic argument — so
       `add.length` and `remove.length` are 0 and `classList.add()` is a legal call rather than a TypeError. */
    g_add_id = idl_method_id(ctx, IDL_1STR, 1, js_tl_mutate, 0);
    idl_this_iface(dom_token_list_is, "DOMTokenList");
    idl_variadic();
    g_remove_id = idl_method_id(ctx, IDL_1STR, 1, js_tl_mutate, 1);
    idl_this_iface(dom_token_list_is, "DOMTokenList");
    idl_variadic();
    g_toggle_id = idl_method_id(ctx, IDL_STR_BOOL, 2, js_tl_mutate, 2);
    idl_this_iface(dom_token_list_is, "DOMTokenList");
    idl_optional_from(1);   /* §7.1: `toggle(token, optional force)` */
    g_replace_id = idl_method_id(ctx, IDL_2STR, 2, js_tl_mutate, 3);
    idl_this_iface(dom_token_list_is, "DOMTokenList");
    g_supports_id = idl_method_id(ctx, IDL_1STR, 1, js_tl_supports, 0);   /* §7.1 `supports(token)` */
    idl_this_iface(dom_token_list_is, "DOMTokenList");
    /* §7.1's stringifier IS `value` — the same attribute under the operation's name, so it reads the same
       thing rather than formatting one. Its own body because a getter and a method have different shapes, and
       casting one to the other reads `magic` out of `argc`. */
    g_to_string_id = idl_method_id(ctx, IDL_1STR, 1, js_tl_to_string, 0);
    idl_this_iface(dom_token_list_is, "DOMTokenList");
    idl_optional_from(0);   /* §7.1's stringifier takes NO arguments — the declared one is `value`'s */
    g_ready = 1;
    realm_declare_intrinsic(dom_token_list_install_proto);
}

/* §7.1's INTERFACE PROTOTYPE OBJECT, FOR ONE REALM. */
void dom_token_list_install_proto(JSContext *ctx)
{
    JSValue proto, prev;

    DCHECK(g_ready, "a realm asked for DOMTokenList.prototype before the interface was declared");
    prev = JS_GetClassProto(ctx, g_tl_class);
    DCHECK(JS_IsNull(prev), "dom_token_list_install_proto ran twice in one realm");
    JS_FreeValue(ctx, prev);
    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "DOMTokenList.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "DOMTokenList");
    idl_install_accessor_no_user_code(ctx, proto, "length", js_tl_length, 0, -1);
    idl_install_accessor(ctx, proto, "value", js_tl_value, 0, g_set_value_id);
    idl_install_method(ctx, proto, "item", g_item_id);
    idl_install_method(ctx, proto, "contains", g_contains_id);
    /* 0, not 1 — §3.7.7 "Operations" takes the SHORTEST argument list in the effective overload set at
       argument count 0, and a final variadic argument puts the empty tuple in that set. */
    idl_install_method(ctx, proto, "add", g_add_id);
    idl_install_method(ctx, proto, "remove", g_remove_id);
    idl_install_method(ctx, proto, "toggle", g_toggle_id);
    idl_install_method(ctx, proto, "replace", g_replace_id);
    idl_install_method(ctx, proto, "supports", g_supports_id);
    idl_install_method(ctx, proto, "toString", g_to_string_id);
    /* Web IDL §3.7.9 Iterable declarations step 1.2: DOMTokenList declares `iterable<DOMString>`. */
    idl_indexed_install_value_iterator(ctx, proto);
    JS_SetClassProto(ctx, g_tl_class, proto);
}

JSValue dom_token_list_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_tl_class);
    DCHECK(!JS_IsNull(proto),
           "DOMTokenList.prototype was asked for in a realm that never ran its install");
    return proto;   /* OWNED */
}

void dom_token_list_install(JSContext *ctx, JSValueConst global)
{
    JSValue ctor;

    DCHECK(g_ready, "DOMTokenList was installed before its prototype was built");
    {
        JSValue proto = dom_token_list_proto(ctx);
        ctor = idl_interface_object(ctx, "DOMTokenList", proto);
        JS_FreeValue(ctx, proto);
    }
    idl_define_global_property_reference(ctx, global, "DOMTokenList", ctor);
}

/* EVERY TOKEN-LIST REFLECTION Element ITSELF DECLARES — which is two, from two standards, and they are one
   call because the INTERFACE is what owns a member list rather than the standard that wrote the member down.
   DOM §4.9 Interface Element declares `classList`; CSS SHADOW MODULE LEVEL 1 §5.5 Extensions to the Element
   Interface declares `part` on a `partial interface Element`, and Web IDL §2.2 Interfaces says of that shape
   that "all of the members that appear on each of the partial interfaces are considered to be members of the
   interface itself". So both land on Element.prototype and BOTH ARE INHERITED BY EVERY
   ELEMENT INTERFACE, which is what `part` has to be: `<my-card part="header">` is the ordinary case and an
   HTMLElement that answered `undefined` for it would leave `el.part.add("open")` throwing on a page whose
   whole theming surface is that member. Installing it on HTMLElement instead would have been the same member
   in the wrong place — invisible on an SVGElement, which §5.5 covers because §5.5 extends Element. */
void dom_token_list_install_element(JSContext *ctx, JSValueConst element_proto)
{
    DCHECK(g_ready, "an Element token-list reflection was installed before dom_token_list_init built its "
                    "prototype");
    token_list_install(ctx, element_proto, "classList", element_is, "Element");
    token_list_install(ctx, element_proto, "part", element_is, "Element");
}

void dom_token_list_free(JSRuntime *rt)
{
    if (!g_ready) return;
    {
        int i;
        /* The pool ids are ints the IDL pool owns, so nothing is handed back — they are RESET for the same
           reason core/html/html_base_element.c resets its one: a second runtime in one process would install
           a member out of a pool that no longer holds it, and -1 is what the install's DCHECK reads. */
        for (i = 0; i < TL_N; i++) {
            JS_FreeValueRT(rt, g_key[i]); g_key[i] = JS_UNDEFINED;
            g_put_forwards_id[i] = -1;
        }
    }
    JS_FreeValueRT(rt, g_owner_key);
    JS_FreeValueRT(rt, g_which_key);
    /* the prototypes are the REALMS' — released with their contexts */
    g_owner_key = g_which_key = JS_UNDEFINED;
    g_ready = 0;
    /* THE CLASS ID IS NOT RESET HERE, unlike the pool ids above: it is declared under `element`, whose
       release ends in agent_state_undo, so the one reset is computed from the registry that already holds
       its address. This line is the claim that entitles that reset — the cascade reached this file. See
       core/agent_state.h's agent_state_undo and agent_state_reached. */
    agent_state_reached("element");
}
