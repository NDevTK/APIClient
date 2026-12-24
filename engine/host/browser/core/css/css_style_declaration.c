/* CSSOM §6.6 — the CSS DECLARATION BLOCK, its two interfaces, and getComputedStyle().
 *
 * WHAT WAS HERE BEFORE: nothing. `el.style.display = 'none'` wrote an ordinary JS property on an object that
 * did not exist, and getComputedStyle was absent, so a page reading a computed value threw. Both are named in
 * this project's own rules as the shape of a fidelity gap — a getter returning opaque where the SPEC COMPUTES A
 * REAL VALUE — and both matter to what this engine is for: a bundle that branches on
 * `getComputedStyle(el).display === 'none'` routes differently on each side, and each side has its own
 * endpoints.
 *
 * THE CITATION CONVENTION, AND IT IS A RULE THIS FILE BROKE RATHER THAN ONE IT LACKED. A bare `§N` here means
 * CSSOM: the line above says so, and engine/citegen.mjs reads it the same way, resolving a citation that names
 * no standard by the file's DOMINANT ANCHOR. That convention is safe only where CSSOM is the only standard this
 * file cites that HAS an §N — and it is not. The cascade this file resolves lives in css-cascade-5, and these
 * eight numbers are two documents each:
 *   css-cascade-5 §6.1   Cascade Sorting Order        CSSOM §6.1   CSS Style Sheets
 *   css-cascade-5 §6.2   Cascading Origins            CSSOM §6.2   CSS Style Sheet Collections
 *   css-cascade-5 §6.3   Important Declarations       CSSOM §6.3   Style Sheet Association
 *   css-cascade-5 §6.4   Cascade Layers               CSSOM §6.4   CSS Rules
 *   css-cascade-5 §6.4.2 Layer Naming and Nesting     CSSOM §6.4.2 The CSSRule Interface
 *   css-cascade-5 §6.4.3 Layer Ordering               CSSOM §6.4.3 The CSSStyleRule Interface
 *   css-cascade-5 §7.1   Initial Values               CSSOM §7.1   The ElementCSSInlineStyle Mixin
 *   css-cascade-5 §7.2   Inheritance                  CSSOM §7.2   Extensions to the Window Interface
 * Both meanings of §6.1 and of §6.4 appear in the ONE paragraph below. So a `§` that is not CSSOM's NAMES ITS
 * STANDARD, and names it WITHIN THE FORTY CHARACTERS BEFORE THE `§` — the window citegen reads — which means
 * the name goes AT THE CITATION and not at the head of the sentence, and a LIST carries the name on every row
 * rather than once above it.
 * A SECOND CITATION IN ONE SENTENCE NEEDS ITS OWN NAME. The prose between two `§`s is exactly what pushes the
 * first name out of the second's window, so naming the standard once per sentence leaves the second citation
 * unanchored and the file vote answers it — which is how `css-values-4 §10.9 "Type Checking" ... §10's opening
 * sentence`, one correct claim about one document, filed its second half under CSSOM §10 IANA Considerations
 * inside a DCHECK message that a crash prints.
 *
 * A BLOCK IS THE FIVE THINGS CSSOM §6.6 SAYS IT IS, AND THAT IS WHAT DECIDES EVERY MEMBER'S ANSWER: the
 * COMPUTED FLAG, the READONLY FLAG, the DECLARATIONS, the PARENT CSS RULE and the OWNER NODE. Three creators
 * differ only in what they set those to — CSSOM §7.1's `element.style` (owner node this, no parent rule,
 * neither flag), CSSOM §7.2's getComputedStyle (owner node the element, both flags) and CSSOM §6.4.3's
 * `rule.style` (NO owner node, parent rule the rule, neither flag).
 * They used to be a two-valued `mode`, which could express the first two and had no
 * room for the third, and whose "no element" arm answered the empty string for every member — so a block with
 * no owner node, which is exactly what a rule's is, would have read as an empty declaration block rather than
 * as the rule's own declarations.
 *
 * LEXBOR OWNS THE CSS, and that is the point of binding to it rather than hand-rolling. It has the real
 * property registry — which is CSSOM §2 Terminology's "supported CSS property" set for this engine, so CSSOM
 * §6.6.1's three per-property partial interfaces are GENERATED FROM IT rather than typed here — a real declaration
 * parser, real value serializers, and a real selector matcher that answers
 * for a SINGLE node. Every layer below is Lexbor doing the parsing and this file doing the cascade.
 *
 * THE DECLARATIONS ARE THE BACKING'S OWN TEXT, which is the design decision the rest follows from. CSSOM §6.6
 * models them as a list the block object holds and pushes back to the `style` attribute through "update style
 * attribute"; this engine keeps the BACKING authoritative and derives the list per read, because the backing is
 * what time-travels. For an element that backing is the `style` CONTENT ATTRIBUTE: lexbor can also hold parsed
 * styles on the element (an AVL keyed by property), and using that would have been faster and WRONG — it lives
 * outside the per-flow DOM delta, so a `style.color` written by one forked arm would be visible to its sibling,
 * while the attribute IS captured. For a rule it is the rule record's block TEXT, captured by the same per-flow
 * COW delta through the record's accessor, so two flows can disagree about `rule.style.color` exactly as they
 * can about an inline style. Nothing is cached in between, for the reason the cascade caches nothing.
 *
 * THE CASCADE IS RESOLVED LIVE, per read, from THE RUNNING FLOW'S OWN OBJECTS: the author rules of the CSS
 * STYLE SHEETS in CSSOM §6.2's list for this element's root — the sheet objects a page holds, whose rules it
 * inserts, deletes and retargets — the element's own style attribute, css-cascade-5 §6.5's AUTHOR
 * PRESENTATIONAL HINT ORIGIN (core/css/css_presentational_hints.h, which is where HTML's own markup enters the
 * cascade and why it is an origin of its own rather than a row of the UA table), and the UA default. THEY ARE
 * COLLECTED, NOT ASKED IN TURN: each contributes its declarations into ONE list and core/css/css_cascade.h
 * sorts that list by css-cascade-5 §6.1's six criteria, because the criteria are LEXICOGRAPHIC and asking the
 * origins in sequence silently reorders them (it puts css-cascade-5 §6.1's Element-Attached criterion above its
 * Origin-and-Importance one, and it cannot express css-cascade-5 §6.4's Layers criterion at all, which sits
 * above Specificity). Nothing is cached across a read, because a cache would be shared state that the flow
 * machinery does not swap; and reading the OBJECTS rather than re-parsing each `<style>` element's text is what
 * makes the objects load-bearing instead of inert, which is the whole of why CSSOM §6.1 CSS Style Sheets,
 * CSSOM §6.2 CSS Style Sheet Collections and CSSOM §6.4 CSS Rules exist. THE SAME TWO NUMBERS, THE OTHER
 * DOCUMENT, THREE SENTENCES APART — which is the convention paragraph above stated as a measurement.
 *
 * AND THE CASCADE IS WHERE THIS FILE STOPS. What it produces is the SPECIFIED value — the declaration that won
 * — which is neither the computed value a spec algorithm reads nor the resolved value getComputedStyle
 * returns; core/css/css_computed_value.h owns both of those steps and reads the cascade through the one entry
 * below. On the way IN, a declaration reaches the cascade through core/css/css_shorthand.h, because a shorthand
 * declaration sets its longhands and the cascade is over longhands only. */
#include <string.h>
#include <stdlib.h>
#include <ctype.h>
#include <stdbool.h>
#include <stdint.h>

#include <lexbor/css/css.h>
#include <lexbor/css/math/parse.h>
#include <lexbor/css/math/serialize.h>
#include <lexbor/css/serialize.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/idl_slots.h"
#include "core/idl_args.h"
#include "core/idl_index_arg.h"   /* §6.6.1's `item` index, known and unknown — the ARGUMENT half */
#include "core/idl_indexed.h"   /* §6.6.1's `getter CSSOMString item(unsigned long index)` — the getter half */
#include "quickjs-step.h"
#include "core/realm.h"
#include "core/dom/attr_list.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/element_view.h"   /* the box tests a resolved used value asks first */
#include "core/dom/pseudo_element.h"   /* a cascade subject that is a pseudo-element of an element */
#include "core/dom/selector_match.h"
#include "core/html/popover.h"   /* HTML §15.3.3's `:popover-open` display rules */
#include "core/html/directionality.h"
#include "core/html/html_form.h"   /* html_form_input_state, for §15.3.5's plaintext rows */   /* HTML §3.2.6's directionality, which `:dir()` matches */
#include "core/html/integer_microsyntax.h"   /* §4.3.11.1's `headingoffset` runs §2.3.4.2's rules for parsing non-negative integers */
#include "core/css/style_attribute.h"
#include "core/css/css_author_sheets.h"   /* css-cascade-5 §6.2's author origin, one set per root */
#include "core/css/container_query.h"
#include "core/css/container_selector.h"
#include "core/css/css_cascade.h"
#include "core/animation/effect_stack.h"   /* CSS Transitions Level 1 §4's transition origin */
#include "core/animation/style_change_event.h"   /* the style change event a computed value read runs first */
#include "core/css/css_cascade_pass.h"   /* the cascade's per-element answers, held by a layout job */
#include "core/css/css_cascaded_style.h"   /* css-cascade-5 §4.2's values, one resolution per element */
#include "core/css/css_computed_style.h"   /* the hold every ask is made inside */
#include "core/css/css_font_shorthand.h"   /* css-fonts-4 §2.7: a system font leaves `font` pending */
#include "core/css/css_computed_value.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_font_family.h"
#include "core/css/css_font_feature_values.h"   /* css-fonts-4 §6.9.1's seven feature value blocks, which are not property bodies */
#include "core/css/css_font_face_descriptors.h"
#include "core/css/css_font_src.h"
#include "core/css/css_unicode_range.h"
#include "core/css/css_keyframes.h"
#include "core/css/css_logical.h"
#include "core/css/css_match_result.h"   /* the author origin's matched declarations, one result per element */
#include "core/html/html_option.h"
#include "core/html/html_select.h"
#include "core/layout/layout_theme.h"
#include "core/layout/block_flow.h"   /* the drive a resolved used value's deferred layout is computed under */
#include "core/layout/layout_cost.h"
#include "core/layout/layout_job.h"   /* the resting drive a build takes its rules from */
#include "core/css/css_pending_substitution.h"
#include "core/css/css_math.h"
#include "core/css/css_value_parse.h"
#include "core/css/css_page.h"
#include "core/css/css_property_numeric.h"
#include "core/css/css_flow_hints.h"
#include "core/css/css_presentational_hints.h"
#include "core/css/css_rule.h"
#include "core/css/css_scope.h"
#include "core/css/css_sheet_parse.h"
#include "core/css/css_animation_shorthand.h"
#include "core/css/css_legacy_name_alias.h"
#include "core/css/css_transition_shorthand.h"
#include "core/css/css_background_shorthand.h"
#include "core/css/css_mask_shorthand.h"
#include "core/css/css_shipped_property.h"
#include "core/css/css_property_consumer.h"
#include "core/css/css_serialize.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_var.h"   /* css-variables-1 §3's var(), for the parse-time rule below */
#include "core/css/css_counter_style_descriptors.h"
#include "core/css/css_view_transition_descriptors.h"
#include "core/timing/thread_work.h"
#include "core/css/css_color.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_style_sheet.h"
#include "core/css/element_rule_collector.h"
#include "core/css/rule_set.h"
#include "core/css/selector_filter.h"
#include "core/dom/shadow_root.h"
#include "core/dom/slot.h"
#include "core/css/style_sheet_list.h"
#include "solver/concolic.h"   /* §6.6.1's `item` takes an index unknown external input crosses AS ITSELF */
#include "solver/dom_cow.h"
#include "solver/flow.h"   /* the parse units the running flow's path paid for */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"
#include "solver/rest_unit.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION, STATIC_REGISTRY */

/* TWO PRIVATE KEYS, BOTH SYMBOLS, AND THEY ARE TWO BECAUSE A SLOT IS A BRAND. `g_decl_key` hangs a block's own
   §6.6 record off the block; `g_inline_key` hangs CSSOM §7.1's [SameObject] block off the ELEMENT's wrapper. One key
   served both, which made an element pass the block's brand check — `CSSStyleDeclaration.prototype.item.call(el,
   0)` found the declaration object where the record belongs and read a field out of it — the same defect
   style_sheet_list.c records for its own two keys. */
static JSValue g_decl_key = JS_UNDEFINED, g_inline_key = JS_UNDEFINED;
/* PER REALM — Web IDL §3.7 Interfaces, and here it decides ANSWERS: a C member runs in the realm that DEFINED
   it. Every block this engine builds is a CSSOM §6.6.1 CSSStyleProperties (all three creators say so), so THAT
   is the class, and CSSStyleDeclaration.prototype — the base nothing is an instance of — is a per-realm value
   slot beside it, which is the same shape CSSOM §6.1.1's StyleSheet and CSSOM §6.4.2's CSSRule take. */
static JSClassID g_cssd_class;
static JSClassID g_declaration_proto_slot = JS_INVALID_CLASS_ID;
/* CSS Fonts 5 §9.1 The CSSFontFaceRule interface's CSSFontFaceDescriptors.prototype, the same way and for the
   same reason. THE LEVEL IS PART OF THIS CITATION: CSS Fonts 4 numbers the same-titled section §12.1 and declares
   the interface with SIX names fewer, so a bare "CSS Fonts §12.1" sends a reader to an edition that does not
   carry what this file installs — the title is identical across both, which is exactly why the number alone
   cannot be checked. It is a THIRD
   prototype over the SAME class and the same record: an `@font-face` block's declarations are kept where
   CSSOM §6.4.3's are (the rule's own text, through core/css/css_rule.h), so what differs is only which member names
   the interface answers to. */
static JSClassID g_font_face_proto_slot = JS_INVALID_CLASS_ID;
/* CSSOM §6.4.7 The CSSPageRule Interface's CSSPageDescriptors.prototype, the same way and for the same
   reason — a FOURTH prototype over
   the one class and the one record. A `@page` rule's descriptors are kept where CSSOM §6.4.3's declarations are (the
   rule's own text, through core/css/css_rule.h), so what differs is only which member names the interface
   answers to and, through core/css/css_page.h, which declarations the block admits at all. */
static JSClassID g_page_proto_slot = JS_INVALID_CLASS_ID;
/* CSS Anchor Positioning 1 §8.1's CSSPositionTryDescriptors.prototype, a fifth prototype over the one record. */
static JSClassID g_position_try_proto_slot = JS_INVALID_CLASS_ID;
/* Declared once per AGENT (the IDL pool is sealed after agent init); installed per realm. §6.6.1's per-property
   attributes are GENERATED from Lexbor's property registry, so their setter ids are an array indexed the same
   way the registry is — one entry per property, declared once, installed into every realm, and SHARED by that
   property's camel-cased, webkit-cased and dashed spellings because §6.6.1 gives the three one set of setter
   steps. A row CSSOM §2 Terminology excludes holds -1, which is `no setter`: an installer reaching one would make an
   attribute silently read-only, so it is DCHECKed at the install rather than left to be discovered. */
static int g_set_css_text_id = -1, g_get_prop_id = -1, g_remove_prop_id = -1, g_get_priority_id = -1,
           g_set_prop_id = -1, g_item_id = -1, g_put_forwards_id = -1;
/* The bound on this engine's OWN supported properties — the half of the id space below that the vendored
   registry does not provide. Declared here because the setter-id array spans the whole space; the list itself
   and why it exists are at `cssd_own_init`. */
#define CSSD_OWN_MAX 192
static int g_property_set_id[LXB_CSS_PROPERTY__LAST_ENTRY + CSSD_OWN_MAX];
static int g_property_get_id[LXB_CSS_PROPERTY__LAST_ENTRY + CSSD_OWN_MAX];
/* CSSOM §6.6.1's id space resolved to ONE name — defined beside the list it reads, forward-declared here
   because the two per-property accessors above it are what `idl_setter_id` is handed. */
static const char *cssd_property_name_of(uintptr_t id);
static int g_id_gcs;   /* getComputedStyle — declared once per agent, installed on each realm's window */
static int     g_ready;

/* ---- the text buffer every serializer writes into ------------------------------------------------------- */
typedef struct { char *s; size_t n, cap; } CssBuf;

static lxb_status_t css_buf_cb(const lxb_char_t *data, size_t len, void *ctx)
{
    CssBuf *b = ctx;
    if (b->n + len + 1 > b->cap) {
        size_t c = b->cap ? b->cap * 2 : 128;
        while (c < b->n + len + 1) c *= 2;
        b->s = lexbor_realloc(b->s, c);
        CHECK(b->s != NULL, "cssom: OOM serializing a declaration — a dropped value would read as unset");
        b->cap = c;
    }
    memcpy(b->s + b->n, data, len);
    b->n += len;
    b->s[b->n] = 0;
    return LXB_STATUS_OK;
}

static void css_buf_free(CssBuf *b) { free(b->s); b->s = NULL; b->n = b->cap = 0; }

static void css_buf_add(CssBuf *b, const char *s) { css_buf_cb((const lxb_char_t *)s, strlen(s), b); }

/* ---- §6.6's five associated properties, as the record every member reads ---------------------------------- */

/* The block's own record, BRAND-CHECKED. Every member of both interfaces is on a PROTOTYPE, so a page can apply
   one to anything at all, and the answer is a TypeError — Web IDL §3.7.6 Attributes' "if jsValue does not
   implement target, then ... throw a TypeError" for the accessors, Web IDL §3.7.7 Operations' for `item`,
   `getPropertyValue` and the rest — which a page tells apart from the empty string the "no element" arm used to
   hand back. THE NUMBER HERE WAS Web IDL §3.7.5, WHICH IS "Constants": a real section of the right standard, about
   something else entirely, and nothing could catch it because a brand check is not a term any index files.
   Returns JS_EXCEPTION with the error already thrown. OWNED. */
static JSValue cssd_block(JSContext *ctx, JSValueConst v)
{
    JSAtom k;
    JSValue slots = JS_UNDEFINED;

    DCHECK(g_ready, "a CSS declaration block's record was asked for before cssom_init ran");
    if (JS_IsObject(v)) {
        k = JS_ValueToAtom(ctx, g_decl_key);
        CHECK(k != JS_ATOM_NULL, "the CSS declaration block key could not be interned");
        if (JS_GetOwnSlot(ctx, &slots, v, k) <= 0)   /* an own SLOT, never a lookup — see event.c */
            slots = JS_UNDEFINED;
        JS_FreeAtom(ctx, k);
        if (JS_IsObject(slots)) return slots;
        JS_FreeValue(ctx, slots);
    }
    return JS_ThrowTypeError(ctx, "not a CSSStyleDeclaration");
}

/* The record of `obj`, a block this file minted, or JS_UNDEFINED for anything else; nothing is thrown. OWNED. */
static JSValue cssd_block_peek(JSContext *ctx, JSValueConst obj)
{
    JSAtom k;
    JSValue slots = JS_UNDEFINED;

    if (!JS_IsObject(obj)) return JS_UNDEFINED;
    k = JS_ValueToAtom(ctx, g_decl_key);
    CHECK(k != JS_ATOM_NULL, "the CSS declaration block key could not be interned");
    if (JS_GetOwnSlot(ctx, &slots, obj, k) <= 0) slots = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    return slots;
}

/* §6.6's COMPUTED FLAG and READONLY FLAG. Both are written once by the creator and never change, so they are
   read as the booleans they are rather than inferred from which other field is set. */
static bool cssd_flag(JSContext *ctx, JSValueConst block, const char *name)
{
    JSValue f = JS_GetPropertyStr(ctx, block, name);
    bool set = JS_ToBool(ctx, f) != 0;

    JS_FreeValue(ctx, f);
    return set;
}

/* §6.6's OWNER NODE, as the element it is. NULL is a REAL state and not a failure: CSSOM §6.4.3's block has
   none. */
static lxb_dom_element_t *cssd_owner_element(JSContext *ctx, JSValueConst block)
{
    JSValue owner = JS_GetPropertyStr(ctx, block, "ownerNode");
    lxb_dom_node_t *n = node_of(owner);

    JS_FreeValue(ctx, owner);
    if (!n) return NULL;
    DCHECK(n->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "§6.6 types a CSS declaration block's owner node as an Element, and a creator handed over a node "
           "that is not one");
    return lxb_dom_interface_element(n);
}

/* CSSOM §7.2 Extensions to the Window Interface's getComputedStyle step 3's `obj`, as a computed block records it
   beside its element `elt`: 0 for `elt` itself, a pseudo-element id for the given pseudo-element of `elt`, and
   CSSD_OBJ_NULL for null. */
#define CSSD_OBJ_NULL (-1)
static int32_t cssd_computed_pseudo(JSContext *ctx, JSValueConst block)
{
    JSValue v = JS_GetPropertyStr(ctx, block, "pseudoElement");
    int32_t id = 0;

    DCHECK(JS_IsNumber(v), "a declaration block has no pseudoElement slot; cssd_new writes one on every block");
    JS_ToInt32(ctx, &id, v);
    JS_FreeValue(ctx, v);
    DCHECKF(id >= CSSD_OBJ_NULL && id < LXB_CSS_SELECTOR_PSEUDO_ELEMENT__LAST_ENTRY,
            "a computed block's pseudoElement slot holds %d, which is no pseudo-element id", (int)id);
    return id;
}

/* CSSOM §7.2 Extensions to the Window Interface's getComputedStyle step 5: decls is every supported longhand's
   resolved value only "if obj is not null, and elt is connected, part of the flat tree, and its
   shadow-including root has a browsing context which either doesn't have a browsing context container, or
   whose browsing context container is being rendered"; otherwise it is the empty list. The block is live, so
   the condition is asked at each read of its declarations. A document no navigable presents has no active
   realm, which is its having no browsing context. */
/* Named residual. Not covered: "being rendered", an iframe container that renders nothing. Next diff: the container's own box.
   Absence shows as: a resolved value read for an element step 5 gives no declarations. */
static bool cssd_computed_has_declarations(JSContext *ctx, JSValueConst block)
{
    lxb_dom_element_t *el = cssd_owner_element(ctx, block);
    lxb_dom_node_t *n;

    DCHECK(el != NULL, "a computed declaration block has no owner element — getComputedStyle's step 6 sets it");
    if (cssd_computed_pseudo(ctx, block) == CSSD_OBJ_NULL) return false;
    n = lxb_dom_interface_node(el);
    if (!node_is_connected(n) || n->owner_document == NULL) return false;
    /* Part of the flat tree: its parents there lead to the document. */
    for (const lxb_dom_node_t *p = n; p->type != LXB_DOM_NODE_TYPE_DOCUMENT;)
        if ((p = flat_tree_parent(p)) == NULL) return false;
    return document_active_realm_of(lxb_dom_interface_node(n->owner_document)) != NULL;
}

/* §6.6's PARENT CSS RULE — JS_NULL for the two element-backed blocks. OWNED. */
static JSValue cssd_parent_rule(JSContext *ctx, JSValueConst block)
{
    return JS_GetPropertyStr(ctx, block, "parentRule");
}

/* ---- the parser, and the declaration list of a chunk of CSS text ---------------------------------------- */
static lxb_css_parser_t *g_parser;

/* Parse `text` as a declaration BLOCK (the contents of a style="" attribute). The returned list owns a memory
   arena that the caller destroys — one arena per parse, so nothing outlives the read that asked for it, which
   is what keeps this free of state the flow machinery would have to swap. */
static lxb_css_rule_declaration_list_t *cssd_parse_block(const char *text, size_t len, lxb_css_memory_t **pmem)
{
    lxb_css_memory_t *mem = lxb_css_memory_create();
    lxb_css_rule_declaration_list_t *list;

    CHECK(mem != NULL, "cssom: the CSS arena allocation failed");
    if (lxb_css_memory_init(mem, 64) != LXB_STATUS_OK) {
        lxb_css_memory_destroy(mem, true);
        *pmem = NULL;
        return NULL;
    }
    /* The ARENA IS THE PARSER'S, and it is swapped per parse rather than shared: lexbor moved the memory from
       an argument onto the parser, and a parser-lifetime arena would accumulate every declaration this engine
       ever parsed — a leak the whole point of one arena per read was to avoid. Set it, parse, take it back. */
    lxb_css_parser_memory_set(g_parser, mem);
    list = lxb_css_declaration_list_parse(g_parser, (const lxb_char_t *)text, len);
    lxb_css_parser_memory_set(g_parser, NULL);
    *pmem = mem;
    return list;
}

/* A declaration's PROPERTY NAME, serialized. Comparing by name rather than by the registry id is what makes a
   CUSTOM property (`--brand`) work through exactly the same path as a known one — it has no id to compare, and
   neither does a SHORTHAND lexbor's registry does not carry. OWNED. */
static char *cssd_decl_name(const lxb_css_rule_declaration_t *d)
{
    CssBuf b = { 0 };

    lxb_css_property_serialize_name(d->u.user, d->type, css_buf_cb, &b);
    return b.s ? b.s : NULL;
}

/* A declaration's VALUE, serialized. CSS Syntax's CONSUME A DECLARATION ends with "while the last token in
   value is a <whitespace-token>, remove that token", and this is where that step lands. A declaration lexbor's
   registry TYPES is serialized back out of that typed value and carries no surrounding whitespace at all; one
   it does NOT — every `__CUSTOM`, which is every property outside the registry, including the `border-width`
   and `border-*-style` spellings — is the RAW TOKEN STREAM with the whitespace tokens in it. `border-top-
   style: solid ;` would otherwise reach its grammar as "solid " and match no keyword in it, and the failure
   would be a silent initial value rather than a crash. Leading whitespace is already gone: the parser consumes
   it between the colon and the first value token. Numbers a registry row types are written in `form`. OWNED. */
static char *cssd_decl_value(const lxb_css_rule_declaration_t *d, lxb_css_number_form_t form)
{
    CssBuf b = { 0 };
    lxb_css_number_exact_sink_t exact = { css_buf_cb, &b };
    size_t n;

    if (form == LXB_CSS_NUMBER_FORM_EXACT)
        lxb_css_property_serialize(d->u.user, d->type, lxb_css_number_exact_cb, &exact);
    else
        lxb_css_property_serialize(d->u.user, d->type, css_buf_cb, &b);
    if (!b.s) return NULL;
    for (n = b.n; n > 0 && isspace((unsigned char)b.s[n - 1]); n--) { }
    b.s[n] = '\0';
    return b.s;
}

/* A declaration's value AS THE PAGE SPELLED IT — the slice of the parsed text between the offsets lexbor
   recorded for it, rather than the value its registry TYPED. It is what a property whose grammar this engine
   owns has to be asked about, because lexbor's typed value is downstream of a parse that may have refused the
   declaration outright (`__UNDEF`, where the value is a raw span) or accepted it under a NARROWER grammar and
   re-spelled it (where the serialization above is its own answer and not the page's). Both are wrong inputs to
   a second parse: the first is right only by accident of the arena copy, and the second re-parses text one
   grammar already normalized, which loses exactly what the two grammars disagree about.
   THE OFFSETS INDEX THE TOKENIZER'S INPUT BUFFER — the very string handed to `lxb_css_declaration_list_parse`
   or `lxb_css_stylesheet_parse` — which is the same invariant `cssd_at_prelude` asserts one function along and
   for the same reason. THAT IS A DCHECK AND NOT A REFUSAL BECAUSE IT IS ABOUT THIS FILE'S OWN PLUMBING AND NOT
   ABOUT THE PAGE'S BYTES: no declaration a page can write moves an offset outside the text it was parsed from,
   so a violation is a caller that passed a buffer other than the one it parsed.
   `!important` IS NOT IN THE SLICE. lexbor closes `value_end` at the whitespace before the `!` and records the
   important run in offsets of its own, so the span is the value and nothing else.
   OWNED, NULL for a span the offsets do not describe. */
static char *cssd_decl_source_value(const lxb_css_rule_declaration_t *d, const char *text, size_t len)
{
    size_t begin, end;
    char *out;

    DCHECK(d != NULL && text != NULL, "a declaration's source value was asked for with no declaration or no "
                                      "text — the text IS where the offsets point, so there is nothing to "
                                      "slice without it");
    begin = d->offset.value_begin;
    end = d->offset.value_end;
    DCHECK(begin <= end && end <= len,
           "a declaration's value offsets fall outside the text that was parsed — they index the tokenizer's "
           "input buffer, which is the very string handed to the parse that produced this rule, so a caller "
           "reading a rule against a DIFFERENT buffer is the only way this can be false");
    if (begin > end || end > len) return NULL;
    out = lexbor_malloc(end - begin + 1);
    CHECK(out != NULL, "cssom: OOM copying a declaration's source value");
    memcpy(out, text + begin, end - begin);
    out[end - begin] = '\0';
    return out;
}

/* A declaration's NAME AS THE PAGE SPELLED IT — the slice between the offsets lexbor recorded for it, rather
   than the name its registry canonicalised. `cssd_decl_name` above answers the REGISTRY's spelling, which for
   every name the registry holds has been ASCII-lowercased by a case-insensitive lookup; that is right for a
   property (CSS Syntax makes a property name case-insensitive) and wrong for the one declaration kind whose
   name is not a property: css-fonts-4 §6.9.1 "Basic syntax" says a feature value name is "case-sensitive (so
   foo: 1; and FOO: 2 define two different features)", so `@styleset { COLOR: 1 }` must declare `COLOR` and the
   registry would answer `color`.
   THE OFFSETS INDEX THE TOKENIZER'S INPUT BUFFER, exactly as cssd_decl_source_value's do and asserted for the
   same reason: a caller reading a rule against a DIFFERENT buffer is the only way the bound can be false, which
   is this file's own plumbing and not the page's bytes. OWNED, NULL for a span the offsets do not describe. */
static char *cssd_decl_source_name(const lxb_css_rule_declaration_t *d, const char *text, size_t len)
{
    size_t begin, end;
    char *out;

    DCHECK(d != NULL && text != NULL, "a declaration's source name was asked for with no declaration or no "
                                      "text — the text IS where the offsets point");
    begin = d->offset.name_begin;
    end = d->offset.name_end;
    DCHECK(begin <= end && end <= len,
           "a declaration's name offsets fall outside the text that was parsed — they index the tokenizer's "
           "input buffer, which is the very string handed to the parse that produced this rule");
    if (begin > end || end > len) return NULL;
    out = lexbor_malloc(end - begin + 1);
    CHECK(out != NULL, "cssom: OOM copying a declaration's source name");
    memcpy(out, text + begin, end - begin);
    out[end - begin] = '\0';
    return out;
}

/* ---- §6.6's DECLARATIONS: the LONGHAND list, and the ONE place a block's is built -------------------------
 *
 * §6.6's declarations are LONGHANDS, AT MOST ONE PER PROPERTY, and both halves are the spec's own words.
 * "A CSS declaration block is an ordered collection of CSS PROPERTIES with their associated values" is one
 * entry per property; §6.6's parse-a-CSS-declaration-block parses each declaration "according to the
 * appropriate CSS specifications", which for a shorthand is css-cascade-5 §3 "Shorthand Properties"' "sets all of
 * its longhand sub-properties, exactly as if expanded in place". So `style="margin:1px"` holds FOUR
 * declarations, `length` is 4, and `item(0)` is `margin-top`. This engine's block used to hold the author's
 * shorthand unexpanded, which is why `length` crashed rather than answering 1.
 *
 * THE DUPLICATE COLLAPSE IS THE EXPANSION'S PREREQUISITE, because `margin:1px; margin-top:2px` expands to five
 * declarations for four properties. IT DOES NOT BELONG IN THE SERIALIZER, and the reading that put it there
 * misreads §6.6's own loop: the serializer's `already serialized` set is the SHORTHAND loop's bookkeeping —
 * what it skips is a declaration a shorthand already absorbed — and a duplicate reaching it is skipped because
 * the FIRST of the pair was written, which is the cascade's LOSER. No engine does that, and nothing could: the
 * block that reaches the serializer already holds one declaration per property, because that is what a block
 * IS. §6.6.1's set a CSS declaration states the invariant outright ("Exactly one CSS declaration whose property
 * name is a case-sensitive match of property must exist in declarations") and it is the only place CSSOM states
 * it, so the collapse belongs where the declarations are COLLECTED — here.
 *
 * THE SURVIVOR TAKES THE LATER DECLARATION'S PLACE, NOT THE EARLIER ONE'S, AND THAT IS A CASCADE FACT rather
 * than a serialization preference. CSS Logical §4 pairs a flow-relative property with a physical one and makes
 * them "share a computed value ... determined by cascading the declarations of both properties together as
 * one", and then says in its own note that this "requires implementations to maintain relative order of
 * declarations within a CSS declaration block". Collapsing `margin: 10px; …; margin-bottom: 10px` into the
 * EARLIER slot moves `margin-bottom` back in front of a `margin-block-end` that was declared after it, and the
 * pair's shared value flips to the wrong declaration. Removing the earlier entry and APPENDING is also §6.6.1's
 * own "simplest way to conform with the constraints", and it satisfies that section's logical-group constraint
 * ("target declaration must be at an index after all of those") unconditionally.
 * MEASURED, because the two readings disagree on a real test: on `css/cssom/cssstyledeclaration-csstext.html`'s
 * "Shorthands aren't serialized ..." subtest, Firefox (which removes and appends) PASSES, while Chrome 153 and
 * Safari 250 FAIL with `margin: 10px; margin-inline: 10px; margin-block: 10px;` — exactly the string an
 * in-place collapse produces, because Blink's parse path replaces a declaration where it stands and only its
 * CSSOM path relocates. The spec text and the passing browser agree; the two failing ones are the outlier.
 *
 * AND AN EARLIER `!important` DECLARATION IS NOT REPLACED AT ALL. CSS Cascade's sorting order puts importance
 * ahead of order of appearance, so in `padding: 10px !important; padding-left: 20px` the important declaration
 * wins and the later one never enters the block — which is what
 * `css/cssom/cssstyledeclaration-csstext-important.html` asserts and every engine does. */
typedef struct {
    char *name;
    char *value;   /* numbers in CSSOM's form, which a page reads */
    /* The same value with its numbers exact (LXB_CSS_NUMBER_FORM_EXACT), which is what the cascade parses again
       (Chrome lays out `height: 10.015625px` at 10.015625px and reads it back as `10.0156px`). NULL exactly when
       `value` is. */
    char *exact;
    bool important;
} CssDecl;

/* WHICH RULE'S BLOCK is being collected — css_style_declaration.h's `CssomBlockContext`, which states the three
   restrictions and why the question belongs to the rule rather than to any reader. This is the one place a
   block's declarations are built, which is why it is asked here and nowhere else, and CSSOM_BLOCK_UNRESTRICTED
   is ZERO so that the `{ 0 }` every collector starts from states it. */
typedef struct {
    CssDecl *v;
    unsigned n, cap;
    CssomBlockContext context;
    /* The text is a rule's block as this engine stored it, not a declaration list a page wrote: a context's
       refusal of `!important` is a rule about parsing a declaration list (CSS Animations 1 §3, CSS Anchor
       Positioning 1 §6.4), so it does not reach a flag §6.6.1's setProperty set from its `priority`. */
    bool stored;
    /* The block holds an at-rule's descriptors outside any context's list (CSS Properties and Values API 1 §3's
       `@property` body, as the sheet builds it and as its descriptors are read), so a name outside the property
       set is kept. */
    bool descriptors;
    /* The text is a feature query's declaration, which asks what this engine supports and applies to nothing, so a
       property it names crosses no gap. */
    bool query;
} CssDecls;

static void cssd_decls_free(CssDecls *d)
{
    unsigned i;

    for (i = 0; i < d->n; i++) { free(d->v[i].name); free(d->v[i].value); free(d->v[i].exact); }
    free(d->v);
    d->v = NULL;
    d->n = d->cap = 0;
}

/* Takes ownership of `name`, `value` and `exact`, the one value in its two number forms. `value` may be NULL: CSS Syntax
   admits a declaration whose value is empty, which is why §6.6's step 4 is conditional. */
static void cssd_decls_append(CssDecls *d, char *name, char *value, char *exact, bool important)
{
    DCHECK((value == NULL) == (exact == NULL),
           "a declaration entered its block with a value in one number form and none in the other");
    if (d->n == d->cap) {
        d->cap = d->cap ? d->cap * 2 : 8;
        d->v = lexbor_realloc(d->v, d->cap * sizeof(*d->v));
        CHECK(d->v != NULL, "cssom: OOM collecting a declaration block's declarations — a dropped one reads as "
                            "a property the block never declared");
    }
    d->v[d->n].name = name;
    d->v[d->n].value = value;
    d->v[d->n].exact = exact;
    d->v[d->n].important = important;
    d->n++;
}

/* WHERE THE BLOCK DECLARES `name`, or -1. There is at most one, which is the invariant the collapse below
   maintains and every reader depends on. */
static int cssd_decls_index(const CssDecls *d, const char *name)
{
    unsigned i;

    for (i = 0; i < d->n; i++)
        if (strcmp(d->v[i].name, name) == 0) return (int)i;
    return -1;
}

static void cssd_decls_remove_at(CssDecls *d, unsigned at)
{
    DCHECK(at < d->n, "a declaration was removed from past the end of its own block");
    free(d->v[at].name);
    free(d->v[at].value);
    free(d->v[at].exact);
    memmove(d->v + at, d->v + at + 1, (d->n - at - 1) * sizeof(*d->v));
    d->n--;
}

static char *cssd_strdup(const char *s)
{
    char *out = reclaim_strdup(s);

    CHECK(out != NULL, "cssom: OOM copying a declaration's property name — a dropped one reads as a property "
                       "the block never declared");
    return out;
}

static bool cssd_has_math_function(const char *value);

typedef struct {
    char *s;
    size_t len, cap;
} CssdBuf;

static lxb_status_t cssd_buf_put(const lxb_char_t *data, size_t len, void *ctx)
{
    CssdBuf *b = ctx;

    if (b->len + len + 1 > b->cap) {
        size_t cap = (b->len + len + 1) * 2;
        char *grown = lexbor_realloc(b->s, cap);

        CHECK(grown != NULL, "cssom: OOM serializing a counter declaration");
        b->s = grown;
        b->cap = cap;
    }
    memcpy(b->s + b->len, data, len);
    b->len += len;
    b->s[b->len] = '\0';
    return LXB_STATUS_OK;
}

/* css-lists-3 §4.1 and §4.2's counter properties with a math function as an item's <integer>: each such
   function written as css-values-4 §10.13 "Serialization" writes its specified value (`c calc(1 + 2)` is
   `c calc(3)`, `calc(1/0)` is `calc(infinity)`, unrounded: `calc(1.5)` stays, as Chrome 155 serializes them,
   css16-chrome/ctr2-chrome155.txt in the lane scratchpad), the rest as lexbor's row writes it, numbers in
   `form`. Takes and returns ownership of `value`. */
static char *cssd_counter_specified(const char *name, char *value, lxb_css_number_form_t form)
{
    CssPropertyId id = css_property_id_of(name);
    const lxb_css_rule_declaration_t *d;
    const lxb_css_property_counter_list_t *list;
    CssdBuf b = { NULL, 0, 0 };
    CssValueParse vp;
    size_t i;

    if ((id != CSS_PROPERTY_COUNTER_RESET && id != CSS_PROPERTY_COUNTER_INCREMENT && id != CSS_PROPERTY_COUNTER_SET) ||
        !cssd_has_math_function(value))
        return value;
    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, css_property_lexbor_id(id), value, strlen(value));
    list = d != NULL ? d->u.user : NULL;
    if (list == NULL || list->type != LXB_CSS_VALUE__LIST) {
        css_value_parse_end(&vp);
        return value;
    }
    cssd_buf_put((const lxb_char_t *)"", 0, &b);
    for (i = 0; i < list->length; i++) {
        char *calc;
        CssdBuf m = { NULL, 0, 0 };
        lxb_css_number_exact_sink_t exact = { cssd_buf_put, &m };   /* the tree's text is parsed again */

        if (i > 0) cssd_buf_put((const lxb_char_t *)" ", 1, &b);
        lxb_css_serialize_identifier(list->items[i].name.data, list->items[i].name.length, cssd_buf_put, &b);
        cssd_buf_put((const lxb_char_t *)" ", 1, &b);
        if (list->items[i].value.type != LXB_CSS_VALUE__MATH) {
            lxb_css_value_integer_type_sr(&list->items[i].value, cssd_buf_put, &b);
            continue;
        }
        cssd_buf_put((const lxb_char_t *)"", 0, &m);
        lxb_css_math_serialize(list->items[i].value.math, lxb_css_number_exact_cb, &exact);
        calc = css_math_specified_serialize(m.s, m.len, LXB_CSS_MATH_PRODUCTION_NUMBER, form);
        DCHECKF(calc != NULL, "`%s: %s`: an <integer> math function lexbor typed does not serialize as one", name,
                value);
        cssd_buf_put((const lxb_char_t *)(calc != NULL ? calc : m.s), strlen(calc != NULL ? calc : m.s), &b);
        free(calc);
        lexbor_free(m.s);
    }
    css_value_parse_end(&vp);
    free(value);
    return b.s;
}

/* SVG 2's stroke-dasharray with a math function as an item: each such item written as css-values-4 §10.13
   "Serialization" writes its specified value (`calc(1px + 2px)` is `calc(3px)`, `max(3, 4)` is `calc(4)`), the
   list as lexbor's row writes it, items joined by `, `: Chrome 155's specified values (css17-chrome/da1 in the lane
   scratchpad), numbers in `form`. Takes and returns ownership of `value`. */
static char *cssd_dasharray_specified(const char *name, char *value, lxb_css_number_form_t form)
{
    const lxb_css_rule_declaration_t *d;
    const lxb_css_property_stroke_dasharray_t *da;
    CssdBuf b = { NULL, 0, 0 };
    lxb_css_number_exact_sink_t item = { cssd_buf_put, &b };
    CssValueParse vp;
    size_t i;

    if (css_property_id_of(name) != CSS_PROPERTY_STROKE_DASHARRAY || !cssd_has_math_function(value)) return value;
    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_STROKE_DASHARRAY, value, strlen(value));
    da = d != NULL ? d->u.stroke_dasharray : NULL;
    if (da == NULL || da->type != LXB_CSS_VALUE__LIST) {
        css_value_parse_end(&vp);
        return value;
    }
    cssd_buf_put((const lxb_char_t *)"", 0, &b);
    for (i = 0; i < da->length; i++) {
        CssdBuf m = { NULL, 0, 0 };
        lxb_css_number_exact_sink_t exact = { cssd_buf_put, &m };   /* the tree's text is parsed again */
        char *calc;

        if (i > 0) cssd_buf_put((const lxb_char_t *)", ", 2, &b);
        if (da->items[i].type != LXB_CSS_VALUE__MATH) {
            if (form == LXB_CSS_NUMBER_FORM_EXACT)
                lxb_css_value_number_length_percentage_type_sr(&da->items[i], lxb_css_number_exact_cb, &item);
            else
                lxb_css_value_number_length_percentage_type_sr(&da->items[i], cssd_buf_put, &b);
            continue;
        }
        cssd_buf_put((const lxb_char_t *)"", 0, &m);
        lxb_css_math_serialize(da->items[i].u.math, lxb_css_number_exact_cb, &exact);
        calc = css_math_specified_serialize(m.s, m.len, LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE, form);
        if (calc == NULL) calc = css_math_specified_serialize(m.s, m.len, LXB_CSS_MATH_PRODUCTION_NUMBER, form);
        DCHECKF(calc != NULL, "`%s: %s`: a dash item math function lexbor typed serializes as neither a "
                "<length-percentage> nor a <number>", name, value);
        cssd_buf_put((const lxb_char_t *)(calc != NULL ? calc : m.s), strlen(calc != NULL ? calc : m.s), &b);
        free(calc);
        lexbor_free(m.s);
    }
    css_value_parse_end(&vp);
    free(value);
    return b.s;
}

/* A lone math function's value under a property this engine types, as css-values-4 §10.13 "Serialization"
   writes its specified value (`calc(50% * 2 - 10px)` is `calc(100% - 10px)`), in place of the text as
   written, numbers in `form`; any other value unchanged. Takes and returns ownership of `value`. */
static char *cssd_math_specified(const char *name, char *value, lxb_css_number_form_t form)
{
    unsigned prods, p;
    size_t len;

    if (value == NULL || (name[0] == '-' && name[1] == '-') || css_pending_is(value) ||
        css_var_references(value))
        return value;
    if (css_property_value_is_color(name)) {
        char *color = css_color_specified_serialize(value, form);

        if (color == NULL) return value;
        free(value);
        return color;
    }
    value = cssd_counter_specified(name, value, form);
    value = cssd_dasharray_specified(name, value, form);
    if (!css_property_numeric_audited(name)) return value;
    len = strlen(value);
    if (!css_math_is_lone_function(value, len)) return value;
    (void)css_property_numeric(name, &prods);
    for (p = 0; (prods >> p) != 0; p++) {
        char *s;

        if ((prods & CSS_NUMERIC_BIT(p)) == 0) continue;
        s = css_math_specified_serialize(value, len, (lxb_css_math_production_t)p, form);
        if (s != NULL) {
            free(value);
            return s;
        }
    }
    return value;
}

/* ONE PARSED LONGHAND DECLARATION joining the block's, under the collapse rule the note above states: an
   earlier important declaration is not replaced, and any other earlier one is REMOVED so the survivor takes
   this declaration's place. Takes ownership of `value` and `exact`, its two number forms. */
static void cssd_decls_collect(CssDecls *d, const char *name, char *value, char *exact, bool important)
{
    int at = cssd_decls_index(d, name);

    if ((d->context == CSSOM_BLOCK_UNRESTRICTED || d->context == CSSOM_BLOCK_KEYFRAME) && !d->descriptors && !d->query)
        css_property_consumer_declared(name, value);

    /* THE ONE POINT EVERY DECLARATION ENTERING A BLOCK CONVERGES ON, which is why the math-function invariant
       is asserted here and not at any of the three call sites. A longhand arrives from the declaration as
       written, from a shorthand's expansion, or from a `__UNDEF` this file re-judged, and each of those has its
       own reason to believe the value is valid — so the ASSERTION that they agree belongs where they meet.
       WHAT IT CATCHES is a math function reaching the cascade under a property whose grammar does not name its
       type: `border-top-width: calc(50% + 2px)` produced by an expansion that asked `<length-percentage>` where
       css-backgrounds-3 §3.3's `<line-width>` is `<length [0,∞]>`. That is not a dropped declaration and not a
       crash downstream — it is a value that flows all the way to a used value and answers a layout question
       with a number the page never wrote, which is the failure this whole path exists to end.
       IT IS A LONE MATH FUNCTION ONLY, because a longer value's components are the owning grammar's to split
       and this file holds no splitter; the crash for the case that needs one stands in
       cssd_undef_is_declaration, where the value is still whole.
       AND IT IS SCOPED TO THE PROPERTIES SOMETHING IN THIS ENGINE ACTUALLY VALIDATES, which is what
       `css_property_numeric_audited` answers. The invariant is that a producer which VALIDATED a value asked
       the right production, so it says nothing about a value no producer ever judged — and most of CSS is in
       that state here, because lexbor's registry stops well short of it: `border-radius: calc(4px)` and
       `gap: calc(1rem)` are typed by nothing, collected as raw tokens, and reach the cascade unexamined (which
       is why they have always worked). Asserting over those would abort on two of the commonest declarations
       on the web while proving nothing. A custom property is outside it for the stronger reason that CSS
       Properties and Values API 1 owns its grammar — `--x: calc(1s)` is a valid declaration whatever it says.
       AND IT IS SCOPED TO A *VALID* MATH FUNCTION, which is a narrower gate than "is a math function at all"
       and is the one this assertion may stand on. Its subject is a PRODUCER that asked the wrong production,
       so the value has to be one css-values-4 §10.9 "Type Checking" RESOLVES: `calc(1px + 1s)` is §4.3.2's
       failure and `calc(50% * 50%)` types to «["percent" -> 2]», and neither names a production any
       property could have asked for — they are the PAGE's mistake, and CLAUDE.md forbids an assert standing
       on bytes a page wrote. The two are told apart by core/css/css_math.h's middle rung, not by this file. */
#if APICLIENT_DEV
    /* …AND IT IS SCOPED AWAY FROM A VALUE NO PRODUCER HAS JUDGED YET, which is what an unsubstituted
       arbitrary substitution function is. css-values-5 makes such a value "assumed to be valid at parse time"
       and "only syntax-checked at computed-value time, after … functions have been substituted", so there is
       no producer here to have asked the wrong production of and the invariant this assert states is not yet
       about anything. `calc(var(--gap) + 1px)` is the shape: §10.9 cannot type an unsubstituted reference, so
       `css_math_is_valid_function` already answers false for it and this conjunct changes no verdict today —
       it is written because that is a fact about ANOTHER component's typing rather than about this rule, and
       a value admitted by the arm above must not depend on it to stay out of an abort. */
    if (value != NULL && !(name[0] == '-' && name[1] == '-') && !css_var_references(value) &&
        css_property_numeric_audited(name) && css_math_is_valid_function(value, strlen(value))) {
        unsigned prods, p;
        bool ok = false;

        (void)css_property_numeric(name, &prods);
        for (p = 0; !ok && (prods >> p) != 0; p++)
            ok = (prods & CSS_NUMERIC_BIT(p)) != 0 &&
                 css_math_matches(value, strlen(value), (lxb_css_math_production_t)p);
        DCHECK(ok,
               "a MATH FUNCTION is entering a declaration block under a property whose grammar names no "
               "numeric production its css-values-4 §10.9 'Type Checking' type matches. css-values-4 §10 "
               "'Mathematical Expressions' opens with the invariant — a math function \"can be used wherever "
               "such a value would be valid\", and "
               "nowhere else — so this is a producer that asked the WRONG production, and the answer it "
               "produced is a plausible number rather than a dropped declaration. The productions are per "
               "property and the neighbours disagree (core/css/css_property_numeric.h): whoever validated this "
               "value asked `<length-percentage>` for a `<line-width>`, or `<number>` for a `<percentage>`. "
               "Find the producer — the shorthand expansion in core/css/css_shorthand.c, or the `__UNDEF` "
               "re-judge in this file — and make it ask this property's own production");
    }
#endif
    value = cssd_math_specified(name, value, LXB_CSS_NUMBER_FORM_CSSOM);
    exact = cssd_math_specified(name, exact, LXB_CSS_NUMBER_FORM_EXACT);
    if (at >= 0) {
        if (d->v[at].important && !important) { free(value); free(exact); return; }
        cssd_decls_remove_at(d, (unsigned)at);
    }
    cssd_decls_append(d, cssd_strdup(name), value, exact, important);
}

/* ---- css-values-4 §10's MATH FUNCTIONS AS A DECLARATION'S VALUE -------------------------------------------
 *
 * css-values-4 §10: a math function "can be used wherever such a value would be valid". lexbor's
 * `<length-percentage>` state reads one (lexbor/css/math/parse.h); its other numeric states do not yet (the
 * named residual at lxb_css_property_state_length_percentage_math), so a math function there makes the
 * declaration `__UNDEF` and it is re-judged here. CSS 2.1 §4.2 "Rules for handling parsing errors" is the
 * warrant: it exists so "new values for existing properties can be added", and a math function is one.
 *
 * A declaration whose value carries no math function keeps lexbor's verdict (`display: bogus` is dropped), and
 * so does a math function whose §10.9 "Type Checking" type does not match the production the property's
 * grammar names: both are CSS Syntax 3 §5.5.6's "return nothing", a page's error and no engine gap. The
 * production is core/css/css_property_numeric.h's and it is per property: `font-size: calc(50% + 2px)` is a
 * declaration and css-backgrounds-3 §3.3's `<line-width>` makes `border-top-width: calc(50% + 2px)` none. */

/* Does `value` contain a math function at all? CSS Syntax 3 §4.3.4 "Consume an ident-like token" is the whole
   rule — a FUNCTION token is an ident sequence "immediately followed by a U+0028 LEFT PARENTHESIS" — so the
   name is the ident run ending at a `(`, and WHICH names are math functions is core/css/css_math.h's closed
   list of css-values-4 §10.8 "Syntax"'s twenty-one notations rather than a second one written here.
   IT IS DELIBERATELY NOT A PARSE. The question this answers is only "is a math function why lexbor refused
   this", which decides whether to ASK the grammar at all; the grammar itself then decides validity, and a
   false yes here costs one refused `css_math_matches` rather than an accepted declaration. */
static bool cssd_has_math_function(const char *value)
{
    const char *p;

    if (!value) return false;
    for (p = value; *p; p++) {
        const char *start;

        if (*p != '(') continue;
        start = p;
        /* css-syntax-3 §4.3.4's ident sequence, scanned backwards from the parenthesis. `-` and `_` are ident code points
           and a digit is one after the first, which is why the run is taken by CHARACTER CLASS and not by an
           `isalpha` that would cut `atan2` in half and ask about `atan`. */
        while (start > value &&
               (isalnum((unsigned char)start[-1]) || start[-1] == '-' || start[-1] == '_')) start--;
        if (start < p && lxb_css_math_function_by_name((const lxb_char_t *)start, (size_t)(p - start)) !=
                         LXB_CSS_MATH_FUNCTION__UNDEF)
            return true;
    }
    return false;
}

/* IS THIS A DECLARATION AFTER ALL — asked only of a declaration lexbor's own grammar refused, and answering
   TRUE only for a value a LATER LEVEL OF CSS defines than the grammar that refused it. Two forms qualify and
   each is named by a specification rather than recognised by a pattern; anything else keeps lexbor's verdict.
   THE SECOND ARM IS SPLIT BY WHERE THE NUMERIC PRODUCTION STANDS IN THE GRAMMAR, because that is what decides
   whether this file can judge the value. A CSS_NUMERIC_WHOLE property's grammar makes the numeric production
   the ENTIRE value, so `css_math_matches` — which parses one math function and requires the stream to end
   after it — decides it in full. A CSS_NUMERIC_COMPONENT property's value is a SEQUENCE of component values
   whose grammar says which position is which, and that grammar lives in the component that owns the shorthand;
   a value that is nonetheless one lone math function is still decided here, because a `{1,4}` repetition or an
   omitted optional makes the one-component spelling legal (`border-image-width: calc(1px)`). */
/* The longhands whose whole `Value:` line is `<color>`: css-color-4 §3.2 "Foreground
   Color: the color property", css-backgrounds-3 §2.2 "Base Color: the background-color property" and §3.1
   "Line Colors: the border-color properties" with css-logical-1 §4.5.3's of the flow-relative sides, css-text-decor-4 §2.3 "Text Decoration Color: the
   text-decoration-color property", SVG 2 §14.2.4.2 "Properties"' stop-color, and css-ui-4 §3.4 "Outline
   Colors: the outline-color property".
   Named residual: this is a hand list, so a `<color>`-valued longhand not on it (column-rule-color,
   caret-color) is not covered. The next diff generates a value-type column into lexbor's
   property registry from engine/lexbor/utils/lexbor/css/names.py and reads it here. Its absence shows as
   css_used_color's DCHECK firing when a painter reads such a property. */
bool css_property_value_is_color(const char *name)
{
    static const char *const COLOR_LONGHANDS[] = {
        "color", "background-color", "border-top-color", "border-right-color", "border-bottom-color",
        "border-left-color", "text-decoration-color", "stop-color", "outline-color", "-webkit-text-fill-color",
        "border-block-start-color", "border-block-end-color", "border-inline-start-color", "border-inline-end-color",
    };
    size_t i;

    for (i = 0; i < sizeof COLOR_LONGHANDS / sizeof COLOR_LONGHANDS[0]; i++)
        if (strcmp(name, COLOR_LONGHANDS[i]) == 0) return true;
    return false;
}

static bool cssd_undef_is_declaration(const char *name, const char *value)
{
    CssNumericShape shape;
    unsigned prods, p;

    DCHECK(name != NULL && value != NULL,
           "a refused declaration was re-judged with no property name or no value — lexbor keeps both on the "
           "`__UNDEF` it converts one into (the real property id, and the raw source span of the value), so an "
           "absent one is a caller that lost it rather than a declaration that never had it");
    /* css-cascade-5 §7.3 "Explicit Defaulting": "As specified in CSS Values and Units, all CSS properties can
       accept these values." The vendored grammar carries `initial`/`inherit`/`unset` and css-cascade-5 §7.3.4
       "Rolling Back Cascade Origins: the revert keyword"'s `revert`, and predates css-cascade-5 §7.3.5
       "Rolling Back Cascade Layers: the revert-layer keyword" and css-cascade-5 §7.3.6 "Rolling Back Rules:
       the revert-rule keyword", so which CSS-wide keywords survive its parse depends on which properties it
       happens to type — a wrong answer per property rather than a missing capability. */
    if (css_wide_keyword(value)) return true;
    /* A keyword of Chrome's that lexbor's grammar of the property has not. */
    if (css_shorthand_is_own_keyword(name, value)) return true;
    /* css-values-5: "If a property value contains one or more arbitrary substitution functions, and all of
       those functions are themselves syntactically valid according to their argument grammars, THE ENTIRE
       VALUE'S GRAMMAR MUST BE ASSUMED TO BE VALID AT PARSE TIME." That is the same question the two arms
       around it ask — is this a value a LATER LEVEL OF CSS defines than the grammar that refused it — and
       `var()` is its widest member yet: the vendored grammar predates css-variables-1 entirely, so EVERY
       declaration whose value references a custom property arrived here and was dropped, on every property
       and at every site. MEASURED before this arm, reading a rule's own style block back through CSSOM:
       `background-color: var(--x)` and `margin-top: var(--pad)` were both absent from it while their literal
       twins were present, and an inline `style="color:var(--x)"` was absent too — so the substitution step
       core/css/css_computed_value.c performs was correct, was reached, and was handed nothing, because the
       cascade had no declaration to substitute into.
       NO NUMERIC SHAPE IS ASKED, UNLIKE THE MATH ARM BELOW, and that asymmetry is the standard's: a math
       function has a TYPE, so it is a value of a property only where the grammar names a numeric production,
       while an arbitrary substitution function may resolve to anything at all and the sentence above is
       therefore unconditional on the property. Asking a shape here would re-impose at parse time exactly the
       judgement the standard defers to computed-value time.
       THE SCAN IS core/css/css_var.h's OWN, which is what keeps this arm and the substitution that follows it
       from disagreeing about what a function token is: a `var(` inside a string is not one, and neither is
       the `(` of an ident that merely ends in `var`. Two spellings of that question would let a declaration
       be admitted here and then substituted into by a step that cannot see the function.
       A SHORTHAND IS ADMITTED TOO, AND WHAT SPLITS IT IS NOT THIS TEST. A residual stood here saying a
       shorthand must be refused because this engine had no pending-substitution value to fill its longhands
       with; core/css/css_pending_substitution.h is that value, so the refusal is retired and the standard's
       own split moves one function along to `cssd_decls_collect_property`, which fills each longhand with a
       pending-substitution value instead of asking core/css/css_shorthand.h for a component it cannot yet
       compute. The question THIS function answers is only whether a refused declaration is a declaration at
       all, and css-values-5's sentence above makes a shorthand's value as valid at parse time as a
       longhand's: both are "assumed to be valid" until substitution has run. Refusing one here would answer
       a different question — which longhand gets which component — in the one place that has no way to.
       (The retired residual's next-diff clause named exactly what this diff built, which is the mechanism
       working. Its QUOTATION carried straight apostrophes where css-values-5 writes curly ones; the clause
       was right and the transcription was a typo, and core/css/css_pending_substitution.h now holds the
       sentence checked against the fetched draft.) */
    if (css_var_references(value)) return true;
    if (!cssd_has_math_function(value)) return false;
    shape = css_property_numeric(name, &prods);
    /* The grammar names no numeric production anywhere, so a math function is not a value of this property and
       css-syntax-3 §5.5.6 drops the declaration. This is a real answer and not an absence — see the table. */
    if (shape == CSS_NUMERIC_NONE) return false;
    /* lexbor's own row read each math function in its numeric positions and refused the value anyway. */
    if (shape == CSS_NUMERIC_COMPONENT_PARSED) return false;
    /* A shorthand core/css/css_shorthand.h expands: its own grammar splits the value into component values and
       validates each against the longhand it sets, which is the judgement this file cannot make. It is routed
       there whole, and a component outside its grammar drops the declaration exactly as one that carried no
       math function does. */
    if (shape == CSS_NUMERIC_COMPONENT && css_shorthand_is_shorthand(name)) return true;
    /* css-values-4 §10.9's last rule asked once per production the grammar names, because a grammar spelled
       with `|` names as many as it has numeric branches and a math function is valid there when its type
       matches ANY of them (css-inline-3 §5.1's `line-height` is a `<number>` OR a `<length-percentage>`, and
       CSS Typed OM 1 §4.3.2 "Numeric Value Typing"'s algebra — which css-values-4 §10.9 links to by name —
       makes those disjoint). The loop is bounded by the MASK rather than by the last enum member, so a production
       added to lxb_css_math_production_t after `LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE` cannot silently fall
       outside it. */
    for (p = 0; (prods >> p) != 0; p++)
        if ((prods & CSS_NUMERIC_BIT(p)) && css_math_matches(value, strlen(value), (lxb_css_math_production_t)p))
            return true;
    /* THE VALUE CARRIES A MATH FUNCTION AND IS NOT ONE THAT MATCHES, and the two reasons for that are a page's
       mistake and an engine gap — so they are told apart rather than sharing an answer.
       For a CSS_NUMERIC_WHOLE property there is only the first: its grammar makes the numeric production the
       ENTIRE value, so a second component value, or a type css-values-4 §10.9 resolves to a production the
       property does not name, is out of the grammar and css-syntax-3 §5.5.6 drops it.
       For a CSS_NUMERIC_COMPONENT property, a value that IS one lone math function is likewise just invalid —
       `text-indent: calc(1s)` is a math function whose type is a `<time>`, and no position in that grammar
       takes one. It is only a value that is NOT a lone math function, and yet contains one, that this file
       cannot judge; that is the crash below, and `css_math_is_lone_function` is what keeps a page's typo out of
       it (it answers TRUE for a math function whose type is FAILURE, which `css_math_matches` cannot). */
    if (shape == CSS_NUMERIC_WHOLE || css_math_is_lone_function(value, strlen(value))) return false;
    if (strncmp(name, "border-", 7) == 0 && strcmp(name + strlen(name) - 7, "-radius") == 0)
        return css_shorthand_corner_radius_valid(value);
    DFAIL("a declaration lexbor refused carries a MATH FUNCTION as ONE COMPONENT of a multi-component value, "
          "for a property whose grammar puts a numeric production in a component position and which "
          "core/css/css_shorthand.h does not expand — `font-style: oblique calc(10deg)` "
          "(css-fonts-4 §2.4), `flex: 1 1 calc(100% - 10px)` (css-flexbox-1 §7.1), `border-image-width: "
          "calc(1px) 2px` (css-backgrounds-3 §5.3 'Drawing Areas: the border-image-width property'). Every one "
          "of those is VALID CSS and dropping it would be the "
          "same silent initial value this whole path exists to stop, so it crashes instead. WHAT IS MISSING is "
          "a split of a declaration's value into CSS Syntax 3 §5.5.8 \"Consume a component value\"'s component "
          "values, and a per-property grammar that says which production each POSITION takes — the second half "
          "is the real work, and core/css/css_shorthand.h already holds it for the shorthands it expands, "
          "which is exactly why those are routed there one branch above rather than reaching here. BUILD that "
          "positional grammar for the properties this table marks CSS_NUMERIC_COMPONENT, or expand the "
          "shorthand in css_shorthand.c so this name takes the branch above; a value whose math components "
          "match is NOT enough on its own, because the components that are NOT math functions would then "
          "enter the block with nothing having validated them");
    return false;
}

/* IS THIS DECLARATION IN THIS RULE'S BLOCK AT ALL — the three restrictions css_style_declaration.h names,
   reached through the ONE question every declaration is asked, so a rule type is either restricted here or
   restricted nowhere.
   A CUSTOM PROPERTY REACHES THE TWO SPECIFICATIONS DIFFERENTLY, and each arm says which. CSS Paged Media's
   Appendix A is a list of CSS 2.1 PROPERTIES, so it cannot name `--x` and must not be asked about one (its own
   entry asserts that); CSS Animations' refused set cannot name one either, so the name half admits it — but
   that spec's other half is about the DECLARATION's importance, which applies to a custom property like any
   other. */
static bool cssd_position_try_descriptor(const char *name);

static bool cssd_block_admits(CssomBlockContext context, const char *name, bool important)
{
    bool custom = name[0] == '-' && name[1] == '-';

    switch (context) {
    case CSSOM_BLOCK_PAGE:
        return custom || css_page_property_applies(CSS_PAGE_CONTEXT_PAGE, name);
    case CSSOM_BLOCK_MARGIN:
        return custom || css_page_property_applies(CSS_PAGE_CONTEXT_MARGIN, name);
    case CSSOM_BLOCK_KEYFRAME:
        return css_keyframes_declaration_applies(name, important);
    case CSSOM_BLOCK_FEATURE_VALUES:
        /* css-fonts-4 §6.9.1: "The feature value blocks accept ANY declaration name". So there is no
           membership question here at all — every CSS identifier is a `<font-feature-value-name>` — and this
           arm is a real closed answer rather than the unbuilt one below it. `important` is not consulted
           because §6.9.1's declaration grammar carries no `!important`: a declaration written with one is a
           value outside `<font-feature-index>+` and is refused where that grammar is read, which is the
           component that owns the rule and not this predicate. */
        return true;
    case CSSOM_BLOCK_FONT_FACE:
        /* NAMED RESIDUAL — THE MEMBERSHIP HALF OF `@font-face` IS NOT BUILT AND THIS ARM ADMITS WHAT
           UNRESTRICTED ADMITS.
           WHAT IS NOT COVERED: css-fonts-4 §4.1 "The @font-face rule" says "Like properties in a declaration
           block, declarations of any descriptors that are not supported by the user agent must be ignored",
           and `color` is not a descriptor of that rule at all — so `@font-face { color: red }` declares
           nothing in a browser and is kept here.
           WHAT THE NEXT DIFF BUILDS: this arm asked of the DESCRIPTOR SET this file already states once, the
           `FONT_FACE_DESCRIPTORS[]` table CSS Fonts 5 §9.1's CSSFontFaceDescriptors is built from, so the
           membership question has one answer rather than a second list beside it.
           HOW ITS ABSENCE WOULD SHOW: an `@font-face` rule's `style.length` counts a declaration whose name
           is a PROPERTY and not a descriptor, and that declaration serializes back out of the rule's
           `cssText`.
           IT IS SEPARATE FROM THE GRAMMAR HALF ON PURPOSE: the grammar question below is about which value
           definition a name that IS a descriptor takes, and answering both from one arm is the predicate
           CLAUDE.md warns is decided by the stricter of its two questions. */
        return true;
    case CSSOM_BLOCK_VIEW_TRANSITION:
        /* Only the rule's two descriptors, and never one carrying `!important`: CSS Syntax 3 §7.1 gives the
           flag meaning only for property declarations, and css/css-view-transitions/navigation/
           at-rule-cssom.html pins `navigation: none !important` as a declaration that fails to parse. */
        return !important && css_view_transition_descriptor(name);
    case CSSOM_BLOCK_COUNTER_STYLE:
        /* §3's descriptors only, and never with `!important`, which Chrome 155 drops as the view transition
           rule's arm above does (css17-chrome/cs1). */
        return !important && css_counter_style_descriptor_of(name) >= 0;
    case CSSOM_BLOCK_POSITION_TRY:
        /* CSS Anchor Positioning 1 §6.4: the rule "only accepts the following accepted @position-try
           properties", which are CSSPositionTryDescriptors' attributes, so a custom property and `all` are
           refused; "It is invalid to use !important on the properties in the <declaration-list>".
           Named residual: each accepted property's value goes through this engine's grammar for it, which
           does not yet hold anchor positioning's values: anchor() in the insets (§3.2), anchor-size() in the
           sizing and margin properties (§5.1), `anchor-center` (§4.2), and `position-anchor` and
           `position-area` themselves. The next diff builds those grammars with the layout that resolves them.
           Their absence shows as a declaration using one of them missing from the rule's `style` and cssText. */
        return !important && cssd_position_try_descriptor(name);
    default:
        DCHECK(context == CSSOM_BLOCK_UNRESTRICTED,
               "a declaration block was collected in a context css_style_declaration.h does not declare — the "
               "enum IS the list of specifications that restrict a block, so a fourth value is a restriction "
               "with no rule behind it");
        return true;
    }
}

/* IS THIS BLOCK A DESCRIPTOR BODY — the OTHER question the context answers, kept apart from the membership
   one above for the reason css_style_declaration.h gives. A name that reaches the walk inside an at-rule body
   that declares DESCRIPTORS takes the descriptor's value definition, which for `font-family` is css-fonts-4
   §4.2's `<font-family-name>` rather than §2.1's `[ <font-family-name> | <generic-font-family> ]#`. */
static bool cssd_block_is_descriptor_body(CssomBlockContext context)
{
    return context == CSSOM_BLOCK_FONT_FACE;
}

/* Does this block declare an at-rule's descriptors, read back by `cssom_declared_descriptor_value`? Wider than
   the question above, which is which value definition the font names take. A macro, because its one reader
   is a DCHECK, which release compiles to an unevaluated operand. */
#define CSSD_BLOCK_DECLARES_DESCRIPTORS(context_) \
    (cssd_block_is_descriptor_body(context_) || (context_) == CSSOM_BLOCK_VIEW_TRANSITION ||                  \
     (context_) == CSSOM_BLOCK_COUNTER_STYLE)

/* Whether shorthand `name` = `value` leaves its longhands a pending value, resolved at computed-value time:
   a value with an arbitrary substitution function (css-values-5 "Substitution in Shorthand Properties"), or a
   `font` system font. css-fonts-4 §2.7 sets a system font's sub-properties all at once from the platform;
   Chrome 155 keeps them pending (each longhand reads "" through CSSOM and the block serializes `font: menu`),
   and this engine matches it so the specified values a page reads are the same. */
static bool cssd_shorthand_pending(const char *name, const char *value)
{
    return css_var_references(value) || (strcmp(name, "font") == 0 && css_font_shorthand_is_system_font(value));
}

/* THE LONGHAND DECLARATIONS ONE DECLARATION PRODUCES, collected into the block. A declaration sets a longhand
   either by BEING it or by being a SHORTHAND of it, and CSS Syntax drops an INVALID declaration whole — so a
   shorthand whose value fails one component's grammar sets none of them, rather than the ones before it. `value`
   and `exact` are the declaration's value in its two number forms, each expanded in its own. */
static void cssd_decls_collect_declaration(CssDecls *d, const char *name, const char *value, const char *exact,
                                           bool important)
{
    const char *const *lh;
    char *values[CSS_SHORTHAND_MAX_LONGHANDS], *exacts[CSS_SHORTHAND_MAX_LONGHANDS];
    unsigned n, i;

    DCHECK((value == NULL) == (exact == NULL), "a declaration was collected with its value in one number form only");

    /* The rule's own restriction, asked of the DECLARATION AS WRITTEN and before the expansion below. Before
       it, because a shorthand a restriction admits expands to longhands it may not name — `text-decoration` is
       a page property and `text-decoration-line` is a CSS 3 longhand no CSS 2.1 list can carry — so filtering
       the expansion would delete the very declaration the spec admits. It runs in the other direction too:
       `animation` is refused inside a keyframe by NAME, so none of the eight longhands it expands to is ever
       reached — including the one `animation-timing-function` that css-animations-1 §3 "Declaring Keyframes"
       admits as a declaration of its own. */
    if (!cssd_block_admits(d->context, name, important && !d->stored)) return;
    /* css-fonts-4 §6.9.1's FEATURE VALUE BLOCK holds no properties, so the SHORTHAND EXPANSION below must not
       run over it: a feature named `margin` would be replaced by four declarations named after longhands and
       the value the page wrote would be gone, and `all: 1` would expand over every property in the registry.
       The name and the value arrive as the page's own spellings (see cssd_decl_take's first arm) and are
       collected verbatim, which is the whole of what this context means. */
    if (d->context == CSSOM_BLOCK_FEATURE_VALUES || d->context == CSSOM_BLOCK_VIEW_TRANSITION ||
        d->context == CSSOM_BLOCK_COUNTER_STYLE) {
        cssd_decls_collect(d, name, value ? cssd_strdup(value) : NULL, exact ? cssd_strdup(exact) : NULL, important);
        return;
    }
    /* CSS 2.1 §4.2 "Rules for handling parsing errors": "User agents must ignore a declaration with an unknown
       property." In a block of properties a name that is neither custom nor in CSSOM §2's supported set is
       dropped, as Chrome 155 drops it (lexbor hands it on as a custom declaration). cssom_cascaded_value asserts
       that nothing reads such a name. A name the followed Chrome ships is not unknown to the web: it is a property
       this engine has not built, and its drop is the gap a run reports. */
    if ((d->context == CSSOM_BLOCK_UNRESTRICTED || d->context == CSSOM_BLOCK_KEYFRAME) && !d->descriptors &&
        !(name[0] == '-' && name[1] == '-') && cssom_supported_css_property_named(name) == NULL) {
        const char *reset = css_shorthand_unsupported_value(name);

        /* A block that `border` and a side's own border wrote reads back with the longhands `border` resets, each at the one
           value it has here. */
        if (!d->query && css_shipped_property_is(name) && (reset == NULL || value == NULL || strcmp(value, reset) != 0))
            DFAILF_DETAIL(name, "a page declares `%s`, a property the followed Chrome ships and this engine has not "
                          "built, so the declaration is dropped as an unknown one. Build the property (its grammar, "
                          "computed value and every effect), or the supported property it aliases", name);
        return;
    }
    lh = css_shorthand_longhands(name, &n);
    if (!lh) {
        /* THE DECLARATION IS THE LONGHAND, and its value has been through a grammar only if lexbor's registry
           TYPES it. For the properties it does not carry, css_shorthand.h owns that grammar — the same one its
           shorthand expansion applies to each component — and an invalid value is a DROPPED declaration. */
        char *v, *ve;

        /* A css-fonts-4 §4.4 descriptor has been through its own grammar at cssd_decl_take, and the
           property grammar of the same name would refuse its ranges. */
        if (!value || !css_shorthand_validates_longhand(name) ||
            (cssd_block_is_descriptor_body(d->context) && css_font_face_property_descriptor(name))) {
            cssd_decls_collect(d, name, value ? cssd_strdup(value) : NULL, exact ? cssd_strdup(exact) : NULL,
                               important);
            return;
        }
        v = css_shorthand_longhand_value(name, value);
        ve = css_shorthand_longhand_value(name, exact);
        DCHECK((v == NULL) == (ve == NULL), "a longhand's grammar admitted its value in one number form only");
        if (v && ve) cssd_decls_collect(d, name, v, ve, important);
        else { free(v); free(ve); }
        return;
    }
    CHECK(n <= CSS_SHORTHAND_MAX_LONGHANDS,
          "cssom: a shorthand's longhand list outgrew the array its expansion is collected through");
    /* css-values-5 "Appendix A: Arbitrary Substitution Functions" / "Substitution in Shorthand Properties" —
       AN APPENDIX, so the titles are the citation and no § is written beside them. "If a shorthand property
       contains an arbitrary substitution function in its value, the longhand properties it’s associated with
       must instead be filled in with a special, unobservable-to-authors pending-substitution value that
       indicates the shorthand contains an arbitrary substitution function, and thus the longhand’s value
       can’t be determined until after substituted." (The spec's own curly marks are kept.)
       SO THE EXPANSION BELOW IS NOT MERELY SKIPPED, IT IS UNANSWERABLE HERE, which is the Note's own reason:
       "When the shorthand contains a var(), however, this can’t be done, as the var() could be substituted
       with anything." `margin: var(--g)` may resolve to one component or to four, and CSS 2.1 §8.3's
       rotation cannot say which longhand each lands in until it has bytes to rotate. The pending value
       carries the name and the ORIGINAL value to core/css/css_computed_value.c, which substitutes and then
       runs exactly the expansion below.
       IT IS THE SAME SCAN core/css/css_var.h PERFORMS — the one `cssd_undef_is_declaration` admitted this
       declaration on — so the two cannot come to disagree about what a function token is and leave a
       shorthand admitted at the gate and expanded here with a `var(` still in it. */
    if (value != NULL && cssd_shorthand_pending(name, value)) {
        for (i = 0; i < n; i++)
            cssd_decls_collect(d, lh[i], css_pending_make(name, value), css_pending_make(name, exact), important);
        return;
    }
    /* A shorthand with NO VALUE matches no shorthand's grammar — every one of them names at least one
       component — so it sets nothing, exactly as an out-of-grammar value does.
       Named residual: the shorthands whose grammar the host owns (`font`, `background`, `animation`,
       `grid-template`, ...) and css_shorthand_longhand_value write a number they re-spell in CSSOM's six-digit
       form whatever form they are asked, as do a presentational hint's values. The next diff hands those
       grammars the form. Its absence shows as a box laid out at a length rounded to six significant digits
       where the page wrote more through one of those routes. */
    for (i = 0; i < n; i++) {
        values[i] = value ? css_shorthand_component(name, value, lh[i], LXB_CSS_NUMBER_FORM_CSSOM) : NULL;
        exacts[i] = exact ? css_shorthand_component(name, exact, lh[i], LXB_CSS_NUMBER_FORM_EXACT) : NULL;
        DCHECK((values[i] == NULL) == (exacts[i] == NULL),
               "a shorthand's expansion admitted its value in one number form only");
        if (!values[i] || !exacts[i]) { free(values[i]); free(exacts[i]); break; }
    }
    if (i < n) {
        while (i > 0) { i--; free(values[i]); free(exacts[i]); }
        return;
    }
    for (i = 0; i < n; i++) cssd_decls_collect(d, lh[i], values[i], exacts[i], important);
}

/* IS THIS LEXBOR RULE A DECLARATION THIS ENGINE HOLDS, AND WHAT ARE ITS NAME AND VALUE — asked ONCE, by every
 * path that turns lexbor's output into a declaration of a block.
 *
 * IT IS A COMPONENT AND NOT AN `if` AT ONE CALLER, because the question has TWO askers and they answered it
 * DIFFERENTLY. The READ path (cssd_decls_from_list, and therefore every style="" attribute, every style rule
 * and every `cssText` assignment) re-judged a `__UNDEF` through cssd_undef_is_declaration and kept it; the
 * WRITE path (cssom_parse_a_css_value, and therefore `setProperty`, every §6.6.1 per-property IDL attribute and
 * `cssFloat`) tested `d->type != LXB_CSS_PROPERTY__UNDEF` and dropped it. Lexbor's value grammar has no math
 * functions AT ALL — no `calc` token exists in its registry — so every math function is a `__UNDEF`, and the
 * consequence was that `el.style.width = "calc(100% - 20px)"` did NOTHING while `el.setAttribute("style",
 * "width: calc(100% - 20px)")` worked. Not a dropped declaration a page could see thrown: §6.6.1's setProperty
 * step after the parse says "If component value list is null, then return", so the assignment left the block
 * ALONE and the next read answered the property's initial value. Two answers to one question is the defect;
 * one function both callers go through is the fix, and a third asker cannot now disagree because there is
 * nothing left for it to re-derive.
 *
 * WHAT IT ANSWERS IS CSSOM §6.7.1 "Parsing CSS Values"' step 3 — "If the above step failed, return null" —
 * over lexbor's output rather than over the text: false is that null, and true carries the `list` its step 4
 * returns ("Return list"), serialized.
 *
 * CSS Syntax's INVALID DECLARATION is not in the block, so it is not in the block's declarations either.
 * Lexbor keeps one in the list as a `__UNDEF` holding the property id and the RAW UNPARSED TOKENS so that a
 * serializer can round-trip the block it came from — and a cascade that read it back without this test handed
 * those tokens on as if they were a value: `display: bogus` won the cascade and
 * `getComputedStyle(el).display` answered "bogus", a string no property's grammar admits.
 * EXCEPT WHEN THOSE TOKENS ARE A CSS-WIDE KEYWORD, WHICH IS A VALID DECLARATION OF EVERY PROPERTY.
 * css-cascade-5 §7.3 "Explicit Defaulting": "As specified in CSS Values and Units, ALL CSS PROPERTIES CAN
 * ACCEPT THESE VALUES." Lexbor's value grammar carries `initial`, `inherit`, `unset` and `revert` and predates
 * css-cascade-5 §7.3.5 "Rolling Back Cascade Layers: the revert-layer keyword" and §7.3.6 "Rolling Back Rules:
 * the revert-rule keyword", so `height: revert-layer` fails that grammar and arrives here as an invalid
 * declaration while `translate: revert-layer` — a property the grammar does not type at all — arrives as a
 * value. Dropping the first would make a CSS-wide keyword mean something different depending on which
 * properties the vendored parser happens to know, which is a wrong answer per property rather than a missing
 * capability. `undef->type` carries the real property id and `undef->value` the raw source span (the
 * `!important` is a separate offset and is already on the declaration), so both halves survive.
 * AND THE SAME IS TRUE OF A MATH FUNCTION, FOR THE SAME REASON ONE LEVEL WIDER. The CSS-wide keyword arm was
 * written because a value's validity was being decided by which properties the vendored parser happens to
 * type; a `calc()` is that defect at the scale of the whole modern web, because the parser types `width`,
 * `height` and `font-size` and has no math functions at all. Both arms are one question — is this a value a
 * LATER LEVEL OF CSS defines than the grammar that refused it — and cssd_undef_is_declaration is where it is
 * asked.
 *
 * `text` AND `len` ARE THE BUFFER THIS RULE WAS PARSED FROM, and they are REQUIRED rather than optional
 * because a property whose grammar this engine owns is asked about the page's own spelling — which lives at
 * offsets into that buffer and nowhere else. A caller that lost it would not answer such a declaration
 * WRONGLY, it would drop it, and a dropped declaration reads back as one the page never wrote; so the absence
 * is asserted here rather than defaulted past.
 *
 * ON TRUE, `*pname` and `*pvalue` are OWNED by the caller. `*pvalue` may be NULL: CSS Syntax admits a
 * declaration whose value is empty, which is why §6.6's step 4 is conditional — and a `__UNDEF` can never be
 * that, because the re-judge is asked ABOUT the raw span and there is none to ask about.
 * ON FALSE NEITHER OUT-PARAMETER IS WRITTEN, so a caller cannot free what it never received. */
/* The property `name` is a legacy alias of, where that property's grammar is the engine's own, so a declaration renamed to it is
   validated by that grammar; NULL otherwise. An alias of a property lexbor types is a key of lexbor's own registry. */
static const char *cssd_host_alias_target(const char *name)
{
    const char *target = css_legacy_name_alias_target(name);

    if (target == NULL || lxb_css_property_by_name((const lxb_char_t *)target, strlen(target)) != NULL) return NULL;
    return cssom_supported_css_property_named(target);
}

static bool cssd_decl_take_in(const lxb_css_rule_declaration_t *d, const char *text, size_t len,
                              CssomBlockContext context, lxb_css_number_form_t form, char **pname, char **pvalue)
{
    char *name, *value;

    DCHECK(d != NULL && pname != NULL && pvalue != NULL,
           "CSSOM §6.7.1's parse a CSS value was asked about no declaration, or with nowhere to report the "
           "name and value it produces — this entry answers a rule lexbor already parsed, so an absent one is "
           "a caller that lost it rather than a declaration that never had it");
    /* css-fonts-4 §6.9.1 "Basic syntax"'s FEATURE VALUE BLOCK, AHEAD OF EVERY OTHER ARM AND AHEAD OF THE
       REGISTRY — see CSSOM_BLOCK_FEATURE_VALUES in css_style_declaration.h for the three mechanisms this
       suppresses and why each of them would corrupt the block. Both halves are the PAGE'S OWN SPELLINGS: the
       name because §6.9.1 makes a feature value name case-sensitive, and the value because §6.9.1's value is
       `<font-feature-index>+` and lexbor would re-spell one it has a property id for under that property's
       value definition. Nothing here judges either — §6.9.1's own grammar over the values belongs to the
       component that owns the rule, and an invalid one is that section's "the declaration is invalid and must
       be ignored" decided there. */
    if (context == CSSOM_BLOCK_FEATURE_VALUES) {
        name = cssd_decl_source_name(d, text, len);
        if (!name) return false;
        value = cssd_decl_source_value(d, text, len);
        if (!value) { free(name); return false; }
        *pname = name;
        *pvalue = value;
        return true;
    }
    name = cssd_decl_name(d);
    if (!name) return false;                       /* lexbor has no id for the property either */
    /* Compat §3.4.1's legacy name alias of a property this engine's own grammar owns: the declaration is the
       unprefixed property's, and its raw value reaches that grammar under the unprefixed name. */
    {
        const char *target = cssd_host_alias_target(name);

        if (target != NULL) {
            free(name);
            name = cssd_strdup(target);
        }
    }
    /* CSS View Transitions 2 §8.3.1's and css-counter-styles-3 §3's descriptors, ahead of every property arm:
       the name is folded as a descriptor name is (ASCII case-insensitively), and the value is the page's own
       span through the descriptor's grammar, NULL being a declaration that is ignored. */
    if (context == CSSOM_BLOCK_VIEW_TRANSITION || context == CSSOM_BLOCK_COUNTER_STYLE) {
        bool vt = context == CSSOM_BLOCK_VIEW_TRANSITION;
        char *raw;
        size_t i;

        for (i = 0; name[i]; i++)
            if (name[i] >= 'A' && name[i] <= 'Z') name[i] = (char)(name[i] - 'A' + 'a');
        raw = (vt ? css_view_transition_descriptor(name) : css_counter_style_descriptor_of(name) >= 0)
                  ? cssd_decl_source_value(d, text, len) : NULL;
        value = raw == NULL ? NULL
              : vt ? css_view_transition_descriptor_value(name, raw, strlen(raw))
                   : css_counter_style_descriptor_value(name, raw, strlen(raw));
        free(raw);
        if (!value) { free(name); return false; }
        *pname = name;
        *pvalue = value;
        return true;
    }
    /* css-fonts-4 §2.1 "Font family: the font-family property", AHEAD OF LEXBOR ON THE READ PATH TOO.
       `cssom_parse_a_css_value` takes this grammar back from the registry for every WRITE, and this is the
       same branch for every READ — a `style=""` attribute, a style rule's block, an `@font-face` descriptor
       body and every `cssText` — because they are not two questions. THE BLOCK'S DECLARATIONS ARE TEXT, which
       is what makes them one: a write serializes its answer back into that text and the very next read
       re-parses it, so one grammar for the write and another for the read is not a disagreement a page has to
       construct — it is one a page reaches by writing a value and reading it back.
       `"New Century Schoolbook", serif` IS THE WHOLE CASE IN ONE VALUE. The write answers the unquoted
       `<custom-ident>+` join of css-fonts-4 §2.1.1 "Syntax of <font-family-name>", and lexbor's `font-family`
       state accepts exactly ONE token per list item — after the first it asks for a comma or the end — so it
       REFUSES the three idents it is handed back and the declaration is dropped as invalid. The value a page
       stored through `style.fontFamily` therefore read back as the EMPTY STRING.
       THE SOURCE SLICE AND NOT `cssd_decl_value` IS WHAT IS ASKED, for the reason that function's own note
       gives: for a refused declaration lexbor hands back the raw span (which would be right here by accident),
       and for an accepted one it hands back ITS OWN SERIALIZATION under a narrower grammar, re-spelled by a
       BYTE test over a Latin-1 map where the one css-fonts-4 §2.1.1 names is a code-point test over
       CSS Syntax §4.2 "Definitions"' ident set. Re-parsing that is a second parse of a value one grammar has
       already normalized, and it loses precisely what the two grammars disagree about.
       THE NAME IS COMPARED CASE-SENSITIVELY AND IT IS CANONICAL HERE, which is a different fact from the one
       `cssom_parse_a_css_value` states: this name was SERIALIZED OUT OF LEXBOR'S REGISTRY rather than supplied
       by a page, so `FONT-FAMILY` in the source has already been folded by lexbor's own case-insensitive
       property lookup and arrives spelled one way.
       A VALUE OUTSIDE css-fonts-4 §2.1's GRAMMAR IS CSS Syntax's INVALID DECLARATION and is dropped whole,
       which is the same answer this function gives a `__UNDEF` it cannot re-judge.

       THE DESCRIPTOR GRAMMAR IS A SECOND VALUE DEFINITION OVER THE SAME NAME, AND THIS SEAM SERVES BOTH.
       css-fonts-4 §4.2 "Font family: the font-family descriptor" gives an `@font-face` descriptor the value
       `<font-family-name>` — ONE name, with no `#` and no `<generic-font-family>` alternative — where the
       PROPERTY of css-fonts-4 §2.1 is `[ <font-family-name> | <generic-font-family> ]#`. A descriptor body
       reaches this arm under the same property name as a style rule's declaration, so WHICH BODY THIS IS has
       to be an argument: it is the one thing the text cannot say.
       THE RESIDUAL THIS REPLACES NAMED THE TWO PRODUCTIONS `<family-name>` AND `<generic-family>`, WHICH ARE
       NOT css-fonts-4's SPELLINGS, and the correction is recorded rather than quietly applied because the
       clause's SUBSTANCE was exactly right and only its transcription was stale — the routine half of
       CLAUDE.md's mis-transcription rule. Its `WHAT THE NEXT DIFF BUILDS` clause named a DESCRIPTOR member of
       `CssomBlockContext` threaded to this arm, which is what landed; its `HOW ITS ABSENCE WOULD SHOW` clause
       — an `@font-face` whose `font-family` names several families or a generic serializing back out of that
       rule's `cssText` — is the observation that retires it.
       WHAT DOES NOT MOVE IS THE PROPERTY'S OWN ANSWER. Lexbor's registry carries no descriptor grammar at all,
       so an `@font-face` body's `font-family` reached the SAME property state of css-fonts-4 §2.1 before this
       and a style rule's still does. */
    if (strcmp(name, "font-family") == 0) {
        char *raw = cssd_decl_source_value(d, text, len);

        value = raw ? (cssd_block_is_descriptor_body(context) ? css_font_family_descriptor_value(raw)
                       : css_var_references(raw)              ? cssd_strdup(raw)
                                                              : css_font_family_value(raw))
                    : NULL;
        free(raw);
        if (!value) { free(name); return false; }
        *pname = name;
        *pvalue = value;
        return true;
    }
    /* css-fonts-4 §4.3 "Font reference: the src descriptor", WHICH IS A DESCRIPTOR AND NOT A PROPERTY — so
       unlike the `font-family` arm above, the CONTEXT decides whether this grammar is asked AT ALL rather
       than which of two grammars it is. There is no `src` property in any specification, so outside an
       `@font-face` body the name keeps the answer it has always had.
       IT IS ASKED AHEAD OF LEXBOR BECAUSE LEXBOR HAS NO OPINION TO TAKE BACK. Its registry does not carry
       `src`, so `lxb_css_declaration_create` falls to `LXB_CSS_PROPERTY__CUSTOM` — the same arm a `--x`
       takes — and the declaration reached the block with its RAW TEXT stored verbatim and nothing anywhere
       having judged it. Verbatim is a defensible answer for a descriptor nothing reads; it stops being one
       the moment a consumer has to resolve urls out of it, which is what
       core/css/css_font_selector.h does to load a face, and it is why an `@font-face`
       carrying `src: url(should be quoted.ttf)` read back as a declaration where a browser drops it.
       THE SOURCE SLICE AND NOT `cssd_decl_value` IS WHAT IS ASKED, for the reason the `font-family` arm above
       gives at length: the page's own spelling lives at offsets into the text and nowhere else, and a url is
       exactly the value whose spelling the grammar is about.
       `css_shorthand_validates_longhand` GOES ON ANSWERING FALSE FOR `src` AND THAT IS NOT A GAP — the value
       has been through its grammar HERE, so `cssd_decls_collect_declaration` stores the answer verbatim and
       a second entry in that component would be a second grammar over one descriptor. */
    if (strcmp(name, "src") == 0 && cssd_block_is_descriptor_body(context)) {
        char *raw = cssd_decl_source_value(d, text, len);

        value = raw ? css_font_src_descriptor_value(raw) : NULL;
        free(raw);
        if (!value) { free(name); return false; }
        *pname = name;
        *pvalue = value;
        return true;
    }
    /* css-fonts-4 §4.5 "Character range: the unicode-range descriptor", a descriptor like `src` above: asked
       only in a descriptor body, and a value outside its grammar is an invalid declaration, dropped whole. */
    if (strcmp(name, "unicode-range") == 0 && cssd_block_is_descriptor_body(context)) {
        char *raw = cssd_decl_source_value(d, text, len);

        value = raw ? css_unicode_range_descriptor_value(raw) : NULL;
        free(raw);
        if (!value) { free(name); return false; }
        *pname = name;
        *pvalue = value;
        return true;
    }
    /* css-fonts-4 §4.4 "Font property descriptors: the font-style, font-weight, and font-width descriptors":
       in a descriptor body these three names (and `font-stretch`, the legacy alias) take the descriptor's
       range grammar and not the property's, so `font-weight: 100 900` is a declaration there. */
    if (cssd_block_is_descriptor_body(context) && css_font_face_property_descriptor(name)) {
        char *raw = cssd_decl_source_value(d, text, len);

        value = raw ? css_font_face_property_descriptor_value(name, raw) : NULL;
        free(raw);
        if (!value) { free(name); return false; }
        *pname = name;
        *pvalue = value;
        return true;
    }
    if (d->type == LXB_CSS_PROPERTY__UNDEF) {
        value = cssd_decl_value(d, form);
        if (value && cssd_undef_is_declaration(name, value)) {
            *pname = name;
            *pvalue = value;
            return true;
        }
        free(name);
        free(value);
        return false;
    }
    *pname = name;
    *pvalue = cssd_decl_value(d, form);   /* the trimmed value — see its note */
    return true;
}

/* The take above in both number forms: `*pvalue` in CSSOM's and `*pexact` exact, under one name. Only lexbor's
   typed serialization reads the form, so the two takes agree on the name and on whether the declaration is one. */
static bool cssd_decl_take(const lxb_css_rule_declaration_t *d, const char *text, size_t len,
                           CssomBlockContext context, char **pname, char **pvalue, char **pexact)
{
    char *ename = NULL;
    bool took = cssd_decl_take_in(d, text, len, context, LXB_CSS_NUMBER_FORM_CSSOM, pname, pvalue);
    bool etook = cssd_decl_take_in(d, text, len, context, LXB_CSS_NUMBER_FORM_EXACT, &ename, pexact);

    DCHECKF(took == etook && (!took || strcmp(*pname, ename) == 0),
            "a declaration was taken as `%s` in CSSOM's number form and as `%s` in the exact form",
            took ? *pname : "(none)", etook ? ename : "(none)");
    free(ename);
    if (took && etook) return true;
    if (took) { free(*pname); free(*pvalue); }
    if (etook) free(*pexact);
    return false;
}

/* §6.6's PARSE A CSS DECLARATION BLOCK, from what lexbor's parser produced: every declaration expanded to its
   longhands and collapsed to one per property. This is the ONE builder — the serialization, `length`, `item`,
   every property read and every write go through it, so no two of them can disagree about what the block
   declares. */
/* One member `r` of a declaration list into `out`: the bytes of the name and value it took, 0 for a member that
   is no declaration or that the take refused. */
static size_t cssd_decls_take_one(const lxb_css_rule_t *r, const char *text, size_t len, CssDecls *out)
{
    const lxb_css_rule_declaration_t *d;
    char *name, *value, *exact;
    size_t taken;

    if (r->type != LXB_CSS_RULE_DECLARATION) return 0;
    d = lxb_css_rule_declaration(r);
    if (!cssd_decl_take(d, text, len, out->context, &name, &value, &exact)) return 0;
    taken = strlen(name) + (value ? strlen(value) : 0);
    cssd_decls_collect_declaration(out, name, value, exact, d->important);
    free(name);
    free(value);
    free(exact);
    return taken;
}

static void cssd_decls_from_list(const lxb_css_rule_declaration_list_t *list, const char *text, size_t len,
                                 CssDecls *out)
{
    const lxb_css_rule_t *r;

    DCHECK(text != NULL,
           "a declaration list was collected without the TEXT it was parsed from. A property whose grammar "
           "this engine owns is asked about the page's own spelling, which lives at offsets into that text "
           "and nowhere else — so a caller that has lost it would silently drop every such declaration rather "
           "than answer it wrongly, and the block would read back as if the page had never written one");
    for (r = list ? list->first : NULL; r; r = r->next) cssd_decls_take_one(r, text, len, out);
}

/* The same, from the TEXT a backing keeps — which is where every block this engine has keeps its declarations,
   for the reason the file header gives: the backing is what time-travels. */
static void cssd_decls_from_text(const char *text, size_t len, CssDecls *out)
{
    lxb_css_memory_t *mem = NULL;
    lxb_css_rule_declaration_list_t *list;

    if (!text || !len) return;
    /* The list is taken into a local before the collect rather than passed inline, because the collect is also
       handed the TEXT the offsets on that list index and C fixes no order between two arguments. */
    list = cssd_parse_block(text, len, &mem);
    cssd_decls_from_list(list, text, len, out);
    if (mem) lxb_css_memory_destroy(mem, true);
}

/* THE VALUE A DECLARATION BLOCK'S TEXT GIVES ONE PROPERTY, and whether that declaration carries `!important`.
   NULL when the block declares it nowhere. `name` is a property in its own right — a longhand or a shorthand
   the table does not record — because a recorded shorthand is not IN the declarations and is answered from its
   longhands by §6.6.1's own steps one function along. The two backings differ in WHERE the text is kept and in
   nothing else, so the cascade's inline layer and §6.6.1's members share this. OWNED. */
static char *cssd_value_in_decls(const CssDecls *d, const char *name, bool *pimportant)
{
    char *out = NULL;
    int at;

    at = cssd_decls_index(d, name);
    /* THE BLOCK DECLARES A PROPERTY AT MOST ONCE, so there is no "last wins" left to do here: which of several
       declarations of one property survives is decided where they are COLLECTED, by the cascade's own two
       criteria (importance, then order), and this is the one answer that came out. */
    if (at >= 0 && d->v[at].value) {
        /* css-values-5 "Appendix A: Arbitrary Substitution Functions" / "Substitution in Shorthand
           Properties" — AN APPENDIX, so the titles are the citation: "Pending-substitution values must be
           serialized as the empty string, if an API allows them to be observed." THIS ENTRY IS EVERY SUCH
           API for a LONGHAND — §6.6.1's getPropertyValue reaches it, and so does `cssom_declared_value` —
           so the empty string is answered here rather than at each of them.
           IT IS THE EMPTY STRING AND NOT NULL, because NULL already means the block declares the property
           NOWHERE and a shorthand containing an arbitrary substitution function does declare its longhands —
           css-values-5 "Substitution in Shorthand Properties" again (the audit reports this quotation
           against cssom §6.6.1, the nearest indexed anchor above it — see
           core/css/css_pending_substitution.h, and do not repair it here): "the longhand properties it’s
           associated with must instead be filled in". Collapsing the two would
           make `margin: var(--g)` read back as a block that never mentioned `margin-top`, which is the state
           this engine was in before the pending-substitution value existed. */
        out = cssd_strdup(css_pending_is(d->v[at].value) ? "" : d->v[at].value);
        if (pimportant) *pimportant = d->v[at].important;
    }
    return out;
}

/* The same question asked of a block that is kept as TEXT and nothing else — the cascade's element-attached
   layer and `cssom_declared_value`'s callers, neither of which has a §6.6 block object to hold a store. */
static char *cssd_value_in_block(const char *text, size_t len, const char *name, bool *pimportant,
                                 bool descriptors)
{
    CssDecls d = { .descriptors = descriptors };
    char *out;

    cssd_decls_from_text(text, len, &d);
    out = cssd_value_in_decls(&d, name, pimportant);
    cssd_decls_free(&d);
    return out;
}

char *cssom_declared_value(const char *text, size_t len, const char *name)
{
    DCHECK(g_ready, "a declaration block was read before cssom_init built the parser it goes through");
    DCHECK(name != NULL, "a declaration block was asked what it declares for nothing");
    return cssd_value_in_block(text, len, name, NULL, true);
}

void cssom_declared_descriptor_values(const char *text, size_t len, CssomBlockContext context,
                                      const char *const *names, size_t n, char **out)
{
    CssDecls d = { 0 };

    DCHECK(g_ready, "a descriptor block was read before cssom_init built the parser it goes through");
    DCHECK(names != NULL && out != NULL && n > 0 && CSSD_BLOCK_DECLARES_DESCRIPTORS(context),
           "descriptors were asked for no names, or of a block whose context declares properties");
    d.context = context;
    cssd_decls_from_text(text, len, &d);
    for (size_t i = 0; i < n; i++) out[i] = cssd_value_in_decls(&d, names[i], NULL);
    cssd_decls_free(&d);
}

char *cssom_declared_descriptor_value(const char *text, size_t len, const char *name, CssomBlockContext context)
{
    char *out;

    cssom_declared_descriptor_values(text, len, context, &name, 1, &out);
    return out;
}

/* §6.6.1's GET PROPERTY VALUE over a block's text, including the step that is only reachable now that the
   longhand->shorthand direction exists: "if property is a shorthand property ... for each longhand property
   longhand that property maps to, in canonical order ... if declaration is null, then return the empty string
   ... if important flags of all declarations in list are same, then return the serialization of list."
   IT IS THE SAME WALK FOR BOTH BACKINGS AND FOR A SHORTHAND SPELLED EITHER WAY, because the declarations it
   reads are LONGHANDS whichever spelling produced them. So `border` reads back out of a block holding
   `border: 1px solid red` (all seventeen longhands answer, and consolidate to what was written) and reads back
   as the EMPTY STRING out of one holding only `border-width`/`border-style`/`border-color` (the five
   `border-image` longhands answer nothing, and css-backgrounds-3 §3.4's `border` is the shorthand that resets
   them) — which is
   exactly the split WPT's border-shorthand-serialization.html pins.
   OWNED, NULL when the block gives the property no value. */
static char *cssd_property_value(const CssDecls *d, const char *name)
{
    const char *const *lh;
    const char *values[CSS_SHORTHAND_MAX_LONGHANDS];
    unsigned n, i;
    bool important = false, ok = true;
    char *out = NULL;
    int at;

    lh = css_shorthand_longhands(name, &n);
    if (!lh) return cssd_value_in_decls(d, name, NULL);
    CHECK(n <= CSS_SHORTHAND_MAX_LONGHANDS,
          "cssom: a shorthand's longhand list outgrew the array §6.6.1's getPropertyValue sized from it");
    for (i = 0; i < n && ok; i++) {
        at = cssd_decls_index(d, lh[i]);
        /* "If declaration is null, then return the empty string", and "if important flags of all declarations
           in list are same, then return the serialization of list" — otherwise the empty string. */
        if (at < 0 || !d->v[at].value) { ok = false; break; }
        if (i == 0) important = d->v[at].important;
        else if (d->v[at].important != important) { ok = false; break; }
        values[i] = d->v[at].value;
    }
    if (ok) out = css_shorthand_serialize_value_in(name, (const char *const *)values, LXB_CSS_NUMBER_FORM_CSSOM);
    return out;
}

/* §6.6.1's GET PROPERTY PRIORITY, whose shorthand step is the same shape with the values thrown away: "for
   each longhand property longhand that property maps to, append the result of invoking getPropertyPriority()
   with longhand as argument to list. If all items in list are the string 'important', then return the string
   'important'." A longhand the block does not declare has no priority, so the answer is not "important". */
static bool cssd_property_important(const CssDecls *d, const char *name)
{
    const char *const *lh;
    unsigned n, i;
    bool all = true;

    lh = css_shorthand_longhands(name, &n);
    if (!lh) {
        bool imp = false;
        char *v = cssd_value_in_decls(d, name, &imp);
        bool got = v != NULL && imp;

        free(v);
        return got;
    }
    for (i = 0; i < n && all; i++) {
        int at = cssd_decls_index(d, lh[i]);

        all = at >= 0 && d->v[at].value != NULL && d->v[at].important;
    }
    return all;
}

static bool cssd_decls_load(JSContext *ctx, JSValueConst block, const char *cur, size_t curlen, CssDecls *out);

/* The record of the CSSOM §7.1 [SameObject] block `el.style` minted for `el`, or JS_UNDEFINED where no page asked
   for one; read off the wrapper's slot without minting either. OWNED. */
static JSValue cssd_inline_block_peek(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValueConst w = node_wrap_peek(lxb_dom_interface_node(el));
    JSValue cur = JS_UNDEFINED, block;
    JSAtom k;

    if (!JS_IsObject(w)) return JS_UNDEFINED;
    k = JS_ValueToAtom(ctx, g_inline_key);
    CHECK(k != JS_ATOM_NULL, "the inline-style slot key could not be interned");
    if (JS_GetOwnSlot(ctx, &cur, w, k) <= 0) cur = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    block = cssd_block_peek(ctx, cur);
    DCHECK(JS_IsUndefined(cur) || JS_IsObject(block),
           "an element's inline-style slot holds something that is not a declaration block this file minted");
    JS_FreeValue(ctx, cur);
    return block;
}

/* The declarations of `el`'s §7.1 block while its attribute holds `text`: its value store's where that is the projection a CSSOM
   write filed beside them, else the text's. */
static void cssd_inline_decls(lxb_dom_element_t *el, const char *text, size_t len, CssDecls *d)
{
    JSContext *ctx = document_realm_of(lxb_dom_interface_node(el));
    JSValue block = ctx != NULL ? cssd_inline_block_peek(ctx, el) : JS_UNDEFINED;

    if (!JS_IsObject(block) || !cssd_decls_load(ctx, block, text, len, d)) cssd_decls_from_text(text, len, d);
    if (ctx != NULL) JS_FreeValue(ctx, block);
}

/* css-cascade-5 §6.1's ELEMENT-ATTACHED declarations — the contents of the style attribute, which is
   per-flow because the attribute it reads is — added to `s` at Order of Appearance position `seq`, each with
   its index in the block so two members of a css-logical-1 §4 pair declared in it are ordered against each
   other. css-cascade-5 §6.1 puts them in the author origin, after every style sheet in Order of Appearance and
   in no explicit layer, and compares their importance before their attached-ness. They are the element's §7.1
   block's declarations (its value store, while the attribute holds the projection a CSSOM write filed beside
   it), else the attribute's text parsed; values carry their numbers exactly. A style rule's block is read the
   same way (cssom_block_exact_declarations). */
static void cssd_inline_collect(lxb_dom_element_t *el, CssCascadedStyle *s, CssLayerOrder *order,
                                uint32_t seq)
{
    size_t len = 0;
    const char *held, *text = style_attribute_text(el, &len, &held);
    JSContext *ctx = document_realm_of(lxb_dom_interface_node(el));
    CssDecls d = { 0 };
    uint32_t j;

    cssd_inline_decls(el, text, len, &d);
    for (j = 0; j < d.n; j++)
        if (d.v[j].exact)
            css_cascaded_style_add(s, d.v[j].name, CSS_ORIGIN_AUTHOR, d.v[j].important, true,
                                   css_layer_order_root(order), 0, seq, j, d.v[j].exact);
    cssd_decls_free(&d);
    if (held) JS_FreeCString(ctx, held);
}

/* THE AUTHOR ORIGIN's declarations, collected from THE SHEET OBJECTS of the element's root.
 *
 * IT USED TO RE-WALK THE `<style>` ELEMENTS AND RE-PARSE THEIR TEXT, AND THAT WAS TWO MECHANISMS DESCRIBING ONE
 * FACT — the one that answered questions was not the one the page mutated. CSSOM §6.1's sheets, CSSOM §6.4's
 * rules and their §6.6 declaration blocks are the document's style; the elements are where they came FROM. So
 * `insertRule('p{color:red}')` changed `cssRules` and left `getComputedStyle` alone, `deleteRule` deleted
 * nothing anybody could see, `rule.selectorText = '#other'` retargeted a rule that still matched the old
 * selector, `rule.style.color = 'red'` was inert, and `sheet.disabled = true` disabled a sheet that went on
 * styling the page. Every one of those is now a real change to what the cascade resolves, because the cascade
 * reads the objects the page holds.
 *
 * A SHEET'S TEXT IS REBUILT FROM ITS RULES, not kept beside them. The rules are the authority (css_rule.h: a
 * rule is TEXT because a lexbor arena has no cross-tier identity), so the sheet's serialization is derived
 * from them per read and handed to lexbor for the SELECTOR MATCHER — which needs a parsed selector, and which
 * is the one thing the objects cannot carry. The parse is asserted against the emission AT EVERY INDEX, so a
 * rule whose stored text does not round-trip crashes here instead of silently shifting every rule after it.
 *
 * WHAT THE TEXT CANNOT CARRY IS THE CASCADE LAYER, so the emission reports one per rule beside it.
 * css-cascade-5 §6.1 puts
 * css-cascade-5 §6.4's Layers criterion ABOVE Specificity, which is why flattening a `@layer` block's children into the
 * sheet is a WRONG answer and not an approximate one — and why the index correspondence above is load-bearing
 * rather than a tidiness check: the layer is looked up BY the rule's position in the re-parse.
 *
 * The emission is core/css/css_author_sheets.h's set, which a layout job's cascade record holds per root.
 * Reading the OBJECTS keeps it per-flow: the sheet list is an Array on the root's wrapper and the rules are an
 * Array on the sheet's record, so both are the running flow's own.
 *
 * THE MATCH ITSELF IS core/dom/selector_match.c's, which is where the agent's one lxb_selectors_t lives. This
 * file held a second one, so "does this element match this selector" had two implementations that could
 * disagree — and the arena is scratch either way: the match cleans its own pools before it returns. */

/* ---- The sheet, parsed once per content -----------------------------------------------------------------
 *
 * The match-result build re-parses each held sheet's emission (CSSOM §6.4's rules hold only lexbor's
 * serialization of themselves). This table stores one parse per sheet position (as Blink's StyleSheetContents),
 * served while the emission is byte-identical; a parse is a function of the text alone (core/css/
 * css_sheet_parse.h), so no flow is served another's parse. An unfinished parse stays in its slot with its run;
 * other bytes asked of the slot replace it. A text that does not parse is stored as an ended parse with no rules.
 * The table decides no charge. A parse runs in work units (begin, each step, the last with its finish), one
 * charge each, which the slot records; a flow pays each unit the first time its own path asks (solver/flow.h's
 * paid parses): a held unit is charged as recorded, an unheld one is run and charged, and a paid unit the
 * slot no longer holds is run again in a residency span. Each unpaid unit is taken from a resting drive's
 * allowance, so charges and rest points do not depend on which flow parsed first. A paid parse is a free hit.
 *
 * RETIREMENT: this table goes when a CSSOM §6.4 rule owns a parsed form that survives its own serialization. */
typedef struct {
    CssMatchedBlock shared;   /* first */
    CssDecls        d;
} CssdBlock;

static void cssd_block_destroy(CssMatchedBlock *b)
{
    CssdBlock *k = (CssdBlock *)b;

    cssd_decls_free(&k->d);
    lexbor_free(k);
}

/* A rule's collapsed block, one name of it the caller's. */
static CssdBlock *cssd_block_new(const lxb_css_rule_declaration_list_t *list, const char *text, size_t len)
{
    CssdBlock *k = lexbor_calloc(1, sizeof *k);

    CHECK(k != NULL, "cssom: a rule's declaration block could not be allocated");
    k->shared = (CssMatchedBlock){ 1, cssd_block_destroy };
    cssd_decls_from_list(list, text, len, &k->d);
    return k;
}

typedef struct CssdSheetParse {
    char                 *text;  /* OWNED — the emission this parse is OF, and the whole of the key */
    size_t                len;
    lxb_css_memory_t     *mem;   /* OWNED — the arena the stylesheet, its rules and its selectors live in */
    lxb_css_stylesheet_t *sst;   /* BORROWED from `mem`, which is the one owner; NULL once a failed run ended */
    lxb_css_rule_t      **rules; /* OWNED array of rules borrowed from `mem`: the top-level list, by index */
    CssdBlock           **decls; /* owned, beside `rules`: a name of a style rule's collapsed block, NULL until it first matches */
    RuleSet              *set;   /* OWNED: the style rules' selectors by what their subjects must be */
    uint32_t              nrules;
    CssSheetParse        *run;   /* OWNED while the parse of `text` into `sst` is under way, else NULL */
    uint32_t              units;   /* the work units run so far */
    uint64_t              price;   /* what they cost, in the opcode unit */
    bool                  parsed;   /* the run ended: `sst` holds the rules and `rules` indexes them, or it failed */
    struct CssdSheetParse *next;    /* its bucket's, or NULL */
    uint64_t              asked;    /* g_sheet_parse_asks at its last ask */
    CssSheetContent       digest;   /* the emission's name, which `text` was compared under */
} CssdSheetParse;

/* The parses by their text, whichever document's, root's or flow's sheet emitted it: chained under its digest's low bits, and
   compared by the whole of it, a SHA-256. The one asked longest ago goes when there are more than twice the sheets of the set being matched, so a
   set's own sheets are all held while it is.
   A registry whose members are the same in every world: an entry is the parse of its own copied text, every read
   compares that text's digest, and a parse is no path's work: a path pays for a sheet's at its first read of a style matched
   under it (css_author_sheets_owed), whatever the table holds. cssparsetwin's css-parse-twin-equal row fails when the charge
   leaks across arms. */
#define CSSD_PARSE_BUCKETS 256
#define CSSD_PARSES_LEAST 128
STATIC_REGISTRY static CssdSheetParse *g_sheet_parse[CSSD_PARSE_BUCKETS];
STATIC_REGISTRY static uint32_t        g_sheet_parse_n;
STATIC_TOKEN static uint64_t           g_sheet_parse_asks;

static void cssd_sheet_parse_drop(CssdSheetParse *e)
{
    if (e->run != NULL) css_sheet_parse_abort(e->run);
    e->run = NULL;
    if (e->mem != NULL) {
        /* The arena is destroyed outright: `lxb_css_stylesheet_create` ref-increments the memory it is handed
           and `lxb_css_stylesheet_destroy` only decrements it, so the arena the stylesheet, its rules and its
           selectors are allocated from is what releases them. */
        lxb_css_memory_destroy(e->mem, true);
    }
    free(e->text);
    for (uint32_t i = 0; i < e->nrules; i++)
        if (e->decls[i] != NULL) css_matched_block_unref(&e->decls[i]->shared);
    lexbor_free(e->decls);
    rule_set_free(e->set);
    free(e->rules);
    e->text = NULL;
    e->len = 0;
    e->mem = NULL;
    e->sst = NULL;
    e->rules = NULL;
    e->decls = NULL;
    e->set = NULL;
    e->digest = CSS_SHEET_CONTENT_NONE;
    e->nrules = 0;
    e->units = 0;
    e->price = 0;
    e->parsed = false;
}

static void cssd_sheet_parse_free(void)
{
    for (uint32_t i = 0; i < CSSD_PARSE_BUCKETS; i++)
        while (g_sheet_parse[i] != NULL) {
            CssdSheetParse *e = g_sheet_parse[i];

            g_sheet_parse[i] = e->next;
            cssd_sheet_parse_drop(e);
            lexbor_free(e);
        }
    g_sheet_parse_n = 0;
}

/* Drops the entry asked longest ago. */
static void cssd_sheet_parse_evict(void)
{
    CssdSheetParse **oldest = NULL, *e;

    for (uint32_t i = 0; i < CSSD_PARSE_BUCKETS; i++)
        for (CssdSheetParse **at = &g_sheet_parse[i]; *at != NULL; at = &(*at)->next)
            if (oldest == NULL || (*at)->asked < (*oldest)->asked) oldest = at;
    DCHECK(oldest != NULL, "a parse was dropped from a table that holds none");
    e = *oldest;
    *oldest = e->next;
    cssd_sheet_parse_drop(e);
    lexbor_free(e);
    g_sheet_parse_n--;
}

/* Runs `e`'s next work unit and adds what it charged to `e`'s price. The span counts
   the sheet's bytes once, at the unit that ends the run.
   Named residual. Not covered: that unit files every rule of the sheet in `set` without a rest. Next diff: the filing taken
   rule by rule in units of its own. Absence shows as one unit of a sheet of many rules longer than a rest's. */
static void cssd_sheet_unit_run(CssdSheetParse *e)
{
    unsigned calls;
    uint64_t before, after, last;
    ThreadWorkSpan tw;

    DCHECK(!e->parsed && (e->run == NULL) == (e->units == 0),
           "a sheet parse unit was run on an ended parse, or the slot's run and its recorded units disagree");
    thread_work_begin(&tw);
    if (e->run == NULL) {
        e->run = css_sheet_parse_begin(e->sst, e->text, e->len);
        before = 0;
        calls = css_sheet_parse_charges(e->run, &after);
    } else {
        calls = css_sheet_parse_charges(e->run, &before);
        css_sheet_parse_step(e->run);
        calls = css_sheet_parse_charges(e->run, &after) - calls;
    }
    if (!css_sheet_parse_ended(e->run)) {
        DCHECKF(calls == 1, "a sheet parse unit that suspended made %u charges; a run suspends at its one charge",
                calls);
        e->units++;
        e->price += thread_work_price(THREAD_WORK_CSS_PARSE, after - before);
        thread_work_end(&tw, THREAD_WORK_CSS_PARSE, 0);
        return;
    }
    DCHECKF(calls == 0, "the sheet parse unit that ended its run made %u charges before its finish", calls);
    e->parsed = true;
    css_sheet_parse_finish(e->run, &last);
    e->run = NULL;
    e->units++;
    e->price += thread_work_price(THREAD_WORK_CSS_PARSE, last);
    thread_work_end(&tw, THREAD_WORK_CSS_PARSE, e->len);
    if (e->sst->root != NULL && e->sst->root->type == LXB_CSS_RULE_LIST) {
        lxb_css_rule_t *r;
        uint32_t n;

        for (n = 0, r = lxb_css_rule_list(e->sst->root)->first; r; r = r->next) n++;
        e->rules = lexbor_malloc((size_t)(n ? n : 1) * sizeof *e->rules);
        CHECK(e->rules != NULL, "cssom: the per-sheet parse's rule index allocation failed");
        e->decls = lexbor_calloc(n ? n : 1, sizeof *e->decls);
        CHECK(e->decls != NULL, "cssom: the per-sheet parse's declaration blocks could not be allocated");
        e->set = rule_set_create();
        for (n = 0, r = lxb_css_rule_list(e->sst->root)->first; r; r = r->next) {
            lxb_css_rule_style_t *st = lxb_css_rule_style(r);

            if (r->type == LXB_CSS_RULE_STYLE && st->selector != NULL && st->declarations != NULL)
                rule_set_add(e->set, n, st->selector);
            e->rules[n++] = r;
        }
        rule_set_seal(e->set);
        e->nrules = n;
    }
}

/* The parse of sheet `i` of `sheets`, held in the table, borrowed and valid until the next ask, which the author walk's
   non-re-entrance keeps from happening while a caller holds one. With `rests`, each unit is first asked of the resting
   drive (layout_job_parse_take), and NULL answers a parse the drive stopped.
   Named residual. Not covered: without `rests` the parse runs to its end for a reader that cannot rest. Next
   diff: that reader answers "not yet" under a resting drive and the parse rests between steps. Its absence
   shows as a single sheet's parse charging several rest units of bytes inside one REST_UNIT_LAYOUT_WORK
   bracket. */
static const CssdSheetParse *cssd_sheet_parsed(const CssAuthorSheets *sheets, uint32_t i, bool rests)
{
    const CssAuthorSheet *sheet = css_author_sheets_at(sheets, i);
    const uint32_t n = css_author_sheets_count(sheets);
    CssdSheetParse **bucket = &g_sheet_parse[css_sheet_content_short(&sheet->digest) % CSSD_PARSE_BUCKETS], *e;

    DCHECK(sheet->len > 0,
           "a sheet was handed to the parse table with no emission to be a parse OF — the walk tests for an "
           "empty emission before it gets here, because a sheet that declares only `@layer` names emits no "
           "text and has nothing to match against");
    for (e = *bucket; e != NULL && !css_sheet_content_same(&e->digest, &sheet->digest); e = e->next) {}
    if (e == NULL) {
        while (g_sheet_parse_n >= CSSD_PARSES_LEAST && g_sheet_parse_n >= 2 * n) cssd_sheet_parse_evict();
        e = lexbor_calloc(1, sizeof *e);
        CHECK(e != NULL, "cssom: the per-sheet parse table allocation failed");
        e->next = *bucket;
        *bucket = e;
        g_sheet_parse_n++;
        /* The entry reads its own copy: an emission goes with the last set that holds it, and the run's tokenizer reads the
           text it was begun on until it ends, across rests. */
        e->text = lexbor_malloc(sheet->len + 1);
        CHECK(e->text != NULL, "cssom: the per-sheet parse key allocation failed");
        memcpy(e->text, sheet->view.text, sheet->len);
        e->text[sheet->len] = '\0';
        e->len = sheet->len;
        e->digest = sheet->digest;
        e->mem = lxb_css_memory_create();
        CHECK(e->mem != NULL && lxb_css_memory_init(e->mem, 128) == LXB_STATUS_OK,
              "cssom: the per-sheet parse arena could not be allocated");
        /* The arena is the sheet's, so the run fills it and this table owns it afterwards. */
        e->sst = lxb_css_stylesheet_create(e->mem);
        CHECK(e->sst != NULL, "cssom: the per-sheet parse's stylesheet could not be allocated");
    }
    e->asked = ++g_sheet_parse_asks;
    while (!e->parsed) {
        if (rests && !layout_job_parse_take()) return NULL;
        layout_cost_open_none();
        cssd_sheet_unit_run(e);
        layout_cost_close_none();
    }
    css_author_sheets_parse_cost(sheets, i, e->units, e->price);
    return e;
}

/* The match-result build below makes a sheet parse per slot of the parse table above, and replaces a slot when
   a sheet's emission has changed, destroying the arena the slot's previous parse lived in. css-logical-1 §4 "Flow-Relative Box Model Properties"'s pairing asks for a computed
   `writing-mode` in the middle of resolving another property, which is a second resolution and so possibly a
   second build. The bracket asserting the two do not nest is at the call, in `cssom_cascaded_value`, where the
   ordering that keeps them apart is written. */
STATIC_ACTIVATION static bool g_collecting_sheets = false;
bool cssom_match_is_building(void) { return g_collecting_sheets; }

/* The UA origin's pseudo-element rules: HTML §15.3.4 Phrasing content's `q::before { content: open-quote; }` and
   `q::after { content: close-quote; }`, which Chrome 155.0.8059.84's html.css also declares, and html.css's
   `optgroup::-internal-optgroup-label`, whose box is the ::before record (core/layout/generated_content.c). Each row is an HTML
   element's local name, the pseudo-element and one longhand declaration; a row of LXB_TAG__UNDEF is every element's, and
   styles nothing by itself. */
static const struct {
    lxb_tag_id_t tag;
    lxb_css_selector_pseudo_element_id_t id;
    const char *prop, *value;
} UA_PSEUDO[] = {
    /* css-lists-3 §3.1.1 Properties Applying to ::marker, whose `white-space: pre` Chrome 159 gives an outside marker alone. Its `font-variant-numeric: tabular-nums` is of no property
       core/css/css_property_id.h computes. */
    { LXB_TAG__UNDEF, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER, "unicode-bidi", "isolate" },
    { LXB_TAG__UNDEF, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER, "white-space-collapse", "preserve" },
    { LXB_TAG__UNDEF, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER, "text-wrap-mode", "nowrap" },
    { LXB_TAG__UNDEF, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER, "text-transform", "none" },
    { LXB_TAG_Q, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE, "content", "open-quote" },
    { LXB_TAG_Q, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER, "content", "close-quote" },
    { LXB_TAG_OPTGROUP, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE, "content", "\"\"" },
    { LXB_TAG_OPTGROUP, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE, "display", "block" },
    { LXB_TAG_OPTGROUP, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE, "padding-inline-start", "2px" },
    { LXB_TAG_OPTGROUP, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE, "padding-inline-end", "2px" },
    { LXB_TAG_OPTGROUP, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE, "padding-block-end", "1px" },
    { LXB_TAG_OPTGROUP, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE, "min-block-size", "1.2em" },
};

static bool cssd_ua_pseudo_row_matches(size_t i, const lxb_dom_element_t *origin,
                                       lxb_css_selector_pseudo_element_id_t id)
{
    const lxb_dom_node_t *n = lxb_dom_interface_node(origin);

    return UA_PSEUDO[i].id == id &&
           (UA_PSEUDO[i].tag == LXB_TAG__UNDEF || (n->ns == LXB_NS_HTML && n->local_name == UA_PSEUDO[i].tag));
}

/* Records on `m` each pseudo-element a UA_PSEUDO row styles on `origin`. */
static void cssd_ua_pseudo_styled(CssMatchResult *m, const lxb_dom_element_t *origin)
{
    size_t i;

    for (i = 0; i < sizeof UA_PSEUDO / sizeof UA_PSEUDO[0]; i++)
        if (UA_PSEUDO[i].tag != LXB_TAG__UNDEF && cssd_ua_pseudo_row_matches(i, origin, UA_PSEUDO[i].id))
            css_match_result_pseudo_styled_add(m, UA_PSEUDO[i].id);
}

/* Every UA_PSEUDO declaration on pseudo-element record `el`, added to `s` at Order of Appearance position `seq`. */
static void cssd_ua_pseudo_collect(lxb_dom_element_t *el, CssCascadedStyle *s, uint32_t seq)
{
    const PseudoElement *pe = pseudo_element_from(el);
    uint32_t k = 0;
    size_t i;

    DCHECK(pe != NULL, "the UA origin's pseudo-element rules were collected for an element of a document");
    for (i = 0; i < sizeof UA_PSEUDO / sizeof UA_PSEUDO[0]; i++)
        if (cssd_ua_pseudo_row_matches(i, pe->originating, pe->id) &&
            (pe->id != LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER ||
             (strcmp(UA_PSEUDO[i].prop, "white-space-collapse") != 0 && strcmp(UA_PSEUDO[i].prop, "text-wrap-mode") != 0) ||
             css_marker_is_outside(pe->originating)))
            css_cascaded_style_add_held(s, UA_PSEUDO[i].prop, CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++,
                                        UA_PSEUDO[i].value);
}

/* The pseudo-elements that generate boxes from their own style, whose rules css_match_result_pseudo_styled
   records on the originating element's match (css-pseudo-4 §4.1's ::before and ::after, css-lists-3 §3.1's
   ::marker), and Chrome's ::-webkit-scrollbar, which a bar of a page's own drawing needs a rule for that holds in any state. */
static const lxb_css_selector_pseudo_element_id_t CSSD_BOXED_PSEUDO[] = {
    LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER,
    LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER, LXB_CSS_SELECTOR_PSEUDO_ELEMENT__WEBKIT_SCROLLBAR,
};

static bool cssd_pseudo_is_boxed(lxb_css_selector_pseudo_element_id_t id)
{
    for (size_t i = 0; i < sizeof CSSD_BOXED_PSEUDO / sizeof CSSD_BOXED_PSEUDO[0]; i++)
        if (CSSD_BOXED_PSEUDO[i] == id) return true;
    return false;
}

/* The element whose rules style `subject`, the pseudo-element of it they name or __UNDEF, and for a use element's instance the
   root of the tree it is matched in: a pseudo-element's rules are matched on its originating element, and an instance's on the
   element it copies, inside its tree. No rule styles an anonymous box, whose tree is its parent's. */
static lxb_dom_element_t *cssd_match_origin(lxb_dom_element_t *subject, lxb_css_selector_pseudo_element_id_t *pseudo,
                                            const lxb_dom_node_t **tree_root)
{
    const PseudoElement *pe = pseudo_element_anonymous(subject);

    if (pe != NULL) subject = pe->originating;
    pe = pseudo_element_from(subject);
    *pseudo = pe != NULL ? pe->id : LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF;
    *tree_root = pe != NULL && pe->corresponding != NULL ? lxb_dom_interface_node(pe->tree_root) : NULL;
    return pe == NULL ? subject : pe->corresponding != NULL ? pe->corresponding : pe->originating;
}

/* The answer of one rule, over those of its selectors that were tested. */
typedef struct {
    bool          hit;
    uint32_t      specificity, proximity;   /* the hit that sorts last (css-cascade-6 §2.1: specificity, then proximity) */
    SelectorUndet undet;                    /* the first test that was not determined */
} CssdRuleMatch;

/* Matches one selector of a rule for `id`, which is in `state` where it is a scroll bar's part, in the scope `on` and adds its answer to `a`. With `keeps` false a test
   that is not determined ends in selector_match_node's own abort.
   Named residual. Not covered: a scoped style rule for a shadow host, a slotted element or a part, which is not matched. Next diff:
   core/css/css_scope.h's match over a SelectorTree. Absence shows as `@scope { :host { } }` of a shadow tree styling
   nothing. */
static void cssd_selector_test(const CssMatchScope *on, const CssAuthorSheet *sheet, const RuleData *d,
                               lxb_css_selector_pseudo_element_id_t id, uint32_t state, bool keeps, CssdRuleMatch *a)
{
    const CssScope *scope = sheet->view.scope[d->rule];
    lxb_css_selector_specificity_t spec = 0;
    uint32_t proximity = CSS_SCOPE_PROXIMITY_NONE;
    SelectorUndet u = { 0 };
    bool hit;

    selector_match_scrollbar_state(state);
    /* CSS Cascade 6 §3.5.3: a scoped style rule matches an element in scope, with its root as `:scope`, and carries
       §3.1's Scope Proximity. */
    if (scope != NULL)
        hit = !on->in.as_host && on->in.slotted == NULL && on->in.part == NULL &&
              css_scope_match(css_cascade_pass_scopes(), scope, lxb_dom_interface_element(on->node), id,
                              sheet->implicit_scope_root, d->selector, &spec, &proximity, keeps ? &u : NULL) == CSS_SCOPE_HIT;
    else
        hit = selector_match_in(on->node, &on->in, d->selector, id, &spec, keeps ? &u : NULL);
    selector_match_scrollbar_state(0);
    if (hit && (!a->hit || spec > a->specificity || (spec == a->specificity && proximity < a->proximity))) {
        a->hit = true;
        a->specificity = (uint32_t)spec;
        a->proximity = proximity;
    }
    if (!hit && u.undetermined && !a->undet.undetermined) a->undet = u;
}

#if APICLIENT_DEV
/* Whether every selector of `p`'s that matches the subject is one the collector answers: the buckets and the ancestor filter
   leave out no rule. Asked of each doubling count of the sheets a match ends. */
static void cssd_collected_check(ElementRuleCollector *c, const CssMatchScope *on, const CssdSheetParse *p)
{
    STATIC_INSTRUMENT static uint64_t g_checked;
    const RuleData *next;

    g_checked++;
    if ((g_checked & (g_checked - 1)) != 0) return;
    element_rule_collector_open(c, p->set, 0);
    next = element_rule_collector_next(c);
    for (uint32_t i = 0; i < rule_set_count(p->set); i++) {
        const RuleData *d = rule_set_at(p->set, i);
        lxb_css_selector_specificity_t spec;
        SelectorUndet u;

        if (d == next) {
            next = element_rule_collector_next(c);
            continue;
        }
        /* Another tree's sheet asks nothing of an element but ::slotted() at its slot and ::part() at its host. */
        if (on->in.slotted != NULL || on->in.part != NULL) continue;
        DCHECKF(!selector_match_in(on->node, &on->in, d->selector, d->pseudo, &spec, &u),
                "rule %u of a sheet matches an element its rule set does not answer it for: the key it is filed under, or an "
                "ancestor identifier it was hashed with, is one a match does not need", d->rule);
    }
    DCHECK(next == NULL, "a collector answered a sheet's selectors in another order than the sheet's");
}
#endif

/* Builds `m`, an open author match result (core/css/css_match_result.h), from its position on: every longhand
   declaration of every style rule whose selector matches its element, with the rule's position in the set's
   emission counted across sheets and the declaration's index in its rule's collapsed block, closed at the set's
   end, when the element's style has its price (core/layout/layout_cost.h): the element, each sheet opened and each
   selector tested, summed over the runs, since a price is rounded up. The declarations taken are not in it: an ink state's
   restyle leaves the price as it was and may take others. Only the rules the sheet's rule set collects for the element are tested. With `rests`, each of those and each step of
   a sheet's parse is asked of the resting drive (layout_job_rule_take, layout_job_parse_take) and the build stops where one
   is refused, its position left in `m`; the sheet's parse is found again when it continues, because another flow's asks may
   have dropped it in between. True when closed. */
static bool cssd_match_result_run(CssMatchResult *m, bool rests)
{
    lxb_dom_element_t *subject = css_match_result_element(m);
    const lxb_dom_node_t *tree_root;
    lxb_css_selector_pseudo_element_id_t pseudo;
    lxb_dom_element_t *origin = cssd_match_origin(subject, &pseudo, &tree_root);
    const bool element = pseudo_element_from(subject) == NULL;
    const uint32_t state = element ? 0 : pseudo_element_from(subject)->scrollbar_state;
    uint32_t nscopes;
    const CssMatchScope *scopes = css_match_result_scopes(m, &nscopes);
    const uint32_t matched = pseudo_element_anonymous(subject) != NULL ? 0 : nscopes;
    CssMatchPosition *at = css_match_result_position(m);
    uint64_t tested = 0, declared = 0, steps = at->begun ? 0 : THREAD_WORK_SELECTOR_STEPS_PER_ELEMENT;
    bool closed = false, collecting = false;
    ThreadWorkSpan tw;
    ElementRuleCollector c;

    layout_cost_open_none();
    thread_work_begin(&tw);
    if (!at->begun) thread_work_charge(THREAD_WORK_STYLE_ASK, 1);
    at->begun = true;
    for (; at->scope < matched; at->scope++, at->sheet = 0) {
    const CssMatchScope *on = &scopes[at->scope];
    const CssAuthorSheets *sheets = on->sheets;

    element_rule_collector_begin(&c, on->node, &on->in);
    collecting = true;
    for (; at->sheet < css_author_sheets_count(sheets); at->sheet++, at->rule = 0, at->opened = false) {
        const CssAuthorSheet *sheet = css_author_sheets_at(sheets, at->sheet);
        const CssRuleCascadeSheet *view = &sheet->view;
        const CssdSheetParse *p;
        const RuleData *d;

        /* The selector lists and declaration blocks this emission parses back to. The table's arena owns
           the stylesheet, and nothing kept here points into it: the result holds the block it borrows strings
           from, and a parked build keeps only indices. */
        p = cssd_sheet_parsed(sheets, at->sheet, rests);
        if (p == NULL) goto out;
        if (p->rules != NULL) {
            /* The round trip: each emitted rule parses back as exactly one rule at the same index, because the index names
               its cascade layer. The layer entry is NULL for exactly the non-style rules the emission writes (an
               `@namespace`), so the two answer each other. */
            DCHECKF(p->nrules == view->n,
                    "a CSS style sheet's rules did not round-trip: the rule objects serialized to a text that "
                    "parses back to %u rules where %u went in. A rule holds the serialization lexbor produced "
                    "for it, so find which rule's text does not re-parse to itself and fix the serializer that "
                    "wrote it", p->nrules, view->n);
            element_rule_collector_open(&c, p->set, at->rule);
            if (!at->opened) steps += c.keys;
            at->opened = true;
            for (d = element_rule_collector_next(&c); d != NULL && d->rule < view->n;) {
                const uint32_t rule = d->rule;
                const CssLayerNode *layer = view->layer[rule];
                CssdRuleMatch a = { 0 };
                const CssomExactDeclarations *sd;
                bool taken = !rests;
                uint32_t j;

                DCHECK(layer != NULL,
                       "a CSS style sheet's rules did not round-trip in order: the rule at this index parses "
                       "back as a different kind of rule than the one the author cascade emitted there, so "
                       "every rule after it would be cascaded in a neighbour's layer");
                at->rule = rule;
                /* A selector whose subject names a pseudo-element is that pseudo-element's: on an element's own match it
                   tells whether the pseudo-element may be styled, where an undetermined test may. */
                for (; d != NULL && d->rule == rule; d = element_rule_collector_next(&c)) {
                    if (d->pseudo != pseudo && !(element && cssd_pseudo_is_boxed(d->pseudo))) continue;
                    if (!taken && !layout_job_rule_take()) goto out;
                    taken = true;
                    tested++;
                    if (d->pseudo != pseudo) {
                        CssdRuleMatch styled = { 0 };

                        cssd_selector_test(on, sheet, d, d->pseudo, 0, true, &styled);
                        if (styled.hit || styled.undet.undetermined) css_match_result_pseudo_styled_add(m, d->pseudo);
                        continue;
                    }
                    cssd_selector_test(on, sheet, d, pseudo, state, rests, &a);
                }
                /* A resting build keeps Kleene's third answer: the job's step machine forks on the predicate
                   (layout_job_decline) and the build parks at this rule, which the next run tests again with
                   the arm settled in the flow's constraint. */
                if (!a.hit && a.undet.undetermined && a.undet.forkable) {
                    layout_job_decline(&a.undet);
                    goto out;
                }
                if (!a.hit) continue;
                if (!element && pseudo != LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF) css_match_result_pseudo_styled_add(m, pseudo);
                /* CSS Conditional 5 §5.4: "Style declarations within the @container rule are filtered by its
                   condition to only match when the container query is true for their element's query
                   container." */
                if (view->cq[rule] != NULL && !container_query_matches(view->cq[rule], subject)) continue;
                /* The rule's own §6.6 declarations, expanded to longhands and collapsed to one per property,
                   so every declaration of one rule shares `seq + rule` (css-cascade-5 §6.1's Order of
                   Appearance, and §7.3.6 `revert-rule`'s rule identity) and is ordered within it by its
                   index. css-logical-1 §4's pair is two names in one such block. Numbers are exact. */
                /* A rule whose block a CSSOM write filed declarations for answers from that store, which keeps
                   what the projection in the emission hides. */
                sd = view->decls != NULL ? view->decls[rule] : NULL;
                if (sd != NULL) {
                    declared += sd->n;
                    for (j = 0; j < sd->n; j++)
                        if (sd->value[j])
                            css_match_result_add(m, sd->name[j], sd->value[j], sd->important[j], layer, a.specificity,
                                                 a.proximity, at->seq + rule, j, sheet->location, at->scope);
                    continue;
                }
                if (p->decls[rule] == NULL)
                    p->decls[rule] = cssd_block_new(lxb_css_rule_style(p->rules[rule])->declarations, p->text, p->len);
                css_match_result_hold(m, &p->decls[rule]->shared);
                declared += p->decls[rule]->d.n;
                for (j = 0; j < p->decls[rule]->d.n; j++) {
                    const CssDecl *v = &p->decls[rule]->d.v[j];

                    if (v->exact)
                        css_match_result_add(m, v->name, v->exact, v->important, layer, a.specificity, a.proximity,
                                             at->seq + rule, j, sheet->location, at->scope);
                }
            }
#if APICLIENT_DEV
            cssd_collected_check(&c, on, p);
#endif
        }
        /* css-cascade-5 §6.1's Order of Appearance across sheets: "declarations from style sheets independently
           linked by the originating document are treated as if they were concatenated in linking order". */
        at->seq += view->n;
    }
    element_rule_collector_end(&c);
    collecting = false;
    }
    if (element) cssd_ua_pseudo_styled(m, origin);
    closed = true;
out:
    if (collecting) element_rule_collector_end(&c);
    steps += tested * THREAD_WORK_SELECTOR_STEPS_PER_TEST;
    thread_work_end(&tw, THREAD_WORK_SELECTOR_MATCH, tested);
    thread_work_charge(THREAD_WORK_SELECTOR_MATCH, steps + declared * THREAD_WORK_SELECTOR_STEPS_PER_DECLARATION);
    layout_cost_close_none();
    at->steps += steps;
    if (closed && !css_cascade_pass_style_priced(subject))
        css_cascade_pass_style_price(subject, thread_work_price(THREAD_WORK_STYLE_ASK, 1) +
                                                  thread_work_price(THREAD_WORK_SELECTOR_MATCH, at->steps));
    if (closed) css_match_result_finish(m, at->seq);
    return closed;
}

/* Every author-origin declaration in `m`, added to `s`: css-cascade-5 §6.1's sort is over the whole list and
   §7.3's roll-backs re-run it with a part removed, so none is dropped here. The author origin is first in
   Order of Appearance, and answers the position the element-attached declarations follow. */
static uint32_t cssd_author_collect(const CssMatchResult *m, CssCascadedStyle *s)
{
    uint32_t i;

    for (i = 0; i < css_match_result_count(m); i++) {
        const CssMatchedDeclaration *d = css_match_result_at(m, i);

        css_cascaded_style_add_matched(s, d);
    }
    return css_match_result_span(m);
}

/* A property's name as a declaration's text has it. A custom property's is any identifier, which the text's next parse has to
   read back as itself: Chrome 159.0.8154.112 writes `--a\/b`. */
static void cssd_put_name(CssBuf *out, const char *name)
{
    char *ident;

    if (name[0] != '-' || name[1] != '-') {
        css_buf_add(out, name);
        return;
    }
    ident = css_serialize_identifier(name, strlen(name));
    css_buf_add(out, ident);
    free(ident);
}

/* ---- CSS Syntax's "parse a stylesheet's contents", for CSSOM §6.4's rule objects --------------------------
 *
 * §6.6's SERIALIZE A CSS DECLARATION, and the BLOCK serialization its entries are joined into with a single
 * SPACE. The spec's note is the exact shape — "no whitespace appears before the first property name and no
 * whitespace appears after the final semicolon delimiter" — and it is NOT lexbor's serialization, which joins
 * with "; " and emits no trailing semicolon at all. A CSSOM member must answer CSSOM's string. */
static void cssd_append_declaration(CssBuf *out, bool *first, const char *name, const char *value,
                                    bool important)
{
    if (!*first) css_buf_add(out, " ");
    *first = false;
    cssd_put_name(out, name);
    css_buf_add(out, ": ");
    /* §6.6's step 4 is conditional — "if value contains any non-whitespace characters, append value to s" — so
       a valueless declaration serializes as `name: ;`, which is what the algorithm produces. */
    if (value) css_buf_add(out, value);
    if (important) css_buf_add(out, " !important");
    css_buf_add(out, ";");
}

/* ---- §6.6's SHORTHAND CONSOLIDATION LOOP, over the declarations built above --------------------------------
 *
 * §6.6 models a block's declarations as a LIST, and its serialization walks that list twice over: once per
 * declaration, and once per shorthand that could cover a group of them. The loop needs to look BACKWARDS and
 * FORWARDS across the whole block, since the shorthand's longhands may sit anywhere, which is one of the two
 * reasons the declarations are lifted out of lexbor's arena into a CssDecls first. The other is that they are LONGHANDS: what the arena holds is what the
 * author wrote. */

/* ONE PASS OF §6.6's SHORTHAND LOOP: can `shorthand` stand for a group of `d`'s not-yet-serialized
   declarations, and if so write it and mark them. FALSE is the spec's "continue with the steps labeled
   shorthand loop" — every one of its five refusals is below, in the order the algorithm states them. */
/* A declaration's value in number form `form`. BORROWED. */
static const char *cssd_decl_value_in(const CssDecl *v, lxb_css_number_form_t form)
{
    return form == LXB_CSS_NUMBER_FORM_EXACT ? v->exact : v->value;
}

static bool cssd_try_shorthand(const CssDecls *d, bool *done, const char *shorthand, CssBuf *out, bool *first,
                               lxb_css_number_form_t form)
{
    const char *const *lh;
    const char *values[CSS_SHORTHAND_MAX_LONGHANDS];
    unsigned at[CSS_SHORTHAND_MAX_LONGHANDS];
    unsigned n, i, j;
    bool important;
    char *value;

    lh = css_shorthand_longhands(shorthand, &n);
    /* ALWAYS FATAL, because the two failures it covers both read or write past the arrays sized from it: a
       name css_shorthand.c does not record as a shorthand answers with no longhands at all, and a longhand
       list that outgrew CSS_SHORTHAND_MAX_LONGHANDS overruns `values` and `at`. The name came out of
       css_shorthand_shorthands_of, so either one means the two readings of that table have come apart. */
    CHECK(lh != NULL && n >= 2 && n <= CSS_SHORTHAND_MAX_LONGHANDS,
          "cssom: §6.6's shorthand loop was handed a name with no usable longhand list");
    /* "Let longhands be an array consisting of all CSS declarations ... that are not in already serialized and
       have a property name that maps to one of the shorthand properties in shorthands", then "if not all
       properties that map to shorthand are present in longhands, continue". A declaration named by
       `shorthand`'s own list necessarily maps to it, so the two steps are one scan per longhand. */
    for (i = 0; i < n; i++) {
        unsigned found = 0;

        at[i] = d->n;
        for (j = 0; j < d->n; j++) {
            if (done[j] || strcmp(d->v[j].name, lh[i]) != 0) continue;
            at[i] = j;
            found++;
        }
        /* A BLOCK DECLARES A PROPERTY AT MOST ONCE — §6.6's own definition of one, maintained where the
           declarations are COLLECTED — so a second match is a list something built without the collapse, and
           the shorthand this loop would then write drops one of the two values with nothing to say which. */
        DCHECK(found <= 1, "a CSS declaration block holds TWO declarations of one property, so §6.6's shorthand "
                           "loop has two values for one slot. The collapse belongs to cssd_decls_collect, which "
                           "every builder of a CssDecls goes through — this list came from somewhere else");
        if (found != 1) return false;
        /* A longhand whose value is empty is a real declaration and not a hole (CSS Syntax admits it, which is
           why §6.6's step 4 is conditional) — and no shorthand's grammar has a component that can be empty, so
           there is no value the shorthand could carry that would mean this. */
        if (!d->v[at[i]].value) return false;
        values[i] = cssd_decl_value_in(&d->v[at[i]], form);
    }
    /* "If there are one or more CSS declarations in current longhands that have their important flag set and
       one or more with it unset, continue" — one declaration cannot carry two priorities. */
    important = d->v[at[0]].important;
    for (i = 1; i < n; i++)
        if (d->v[at[i]].important != important) return false;
    /* §6.6's next step, "If any of the intermixed properties in decls between used longhands belong to the same
       logical property group as a longhand in used longhands but have a different mapping logic, and are not in
       used longhands, continue", is not taken: Chrome 155.0.8059.84 serializes `margin-inline-start: 1px;
       margin-left: 2px; margin-inline-end: 3px` as `margin-inline: 1px 3px; margin-left: 2px;`, and Blink's
       StylePropertySerializer::AsText at that tag has no such step. */
    /* "Let value be the result of invoking serialize a CSS value with current longhands. If value is the empty
       string, continue with the steps labeled shorthand loop." */
    value = css_shorthand_serialize_value_in(shorthand, (const char *const *)values, form);
    if (!value) return false;
    cssd_append_declaration(out, first, shorthand, value, important);
    free(value);
    for (i = 0; i < n; i++) done[at[i]] = true;
    return true;
}

/* §6.6's SERIALIZE A CSS DECLARATION BLOCK, entire. OWNED, NULL for a block with no declarations — which is
   the spec's own note ("the serialization of an empty CSS declaration block is the empty string") and which
   CSSOM §6.4's serialize-a-CSS-rule reads as its "null if there are no such declarations". */
/* §6.6's serialize a CSS declaration block, held between its declaration loop's iterations: the next index, the
   already-serialized marks (owned) and the text so far (owned). */
typedef struct { CssBuf out; bool first; bool *done; unsigned i; lxb_css_number_form_t form; } CssdSerialize;

/* Values are written in number form `form`: CSSOM's for what a page reads, exact for text the engine parses
   again. */
static void cssd_serialize_begin(const CssDecls *d, CssdSerialize *z, lxb_css_number_form_t form)
{
    memset(z, 0, sizeof *z);
    z->first = true;
    z->form = form;
    if (d->n == 0) return;
    z->done = lexbor_calloc(d->n, sizeof(*z->done));
    CHECK(z->done != NULL, "cssom: OOM serializing a declaration block — a dropped already-serialized mark would "
                           "write one declaration twice");
}

/* Named residual: the longhands a pending shorthand leaves in a block. Not covered: the order Chrome lists them in (its
   property table's, `border-top-color` first), and `background-position-x`, `background-position-y` and
   `text-decoration-thickness`, which are no longhands here. Next diff builds: those three, and the table's order beside the
   grammar's. Absence shows as: `border: var(--b); border-left-color: blue` reading its empty longhands back in another
   order. */
/* Pending-substitution declaration `i` written as the shorthand it is of, with that shorthand's own value, and every
   declaration from the same one marked. §6.6 writes a pending longhand no shorthand absorbs as the empty string, which a
   text parsed again reads as no declaration: `font: var(--f); font-size: 2em` would keep the size alone. The list is in the
   order of each property's last declaration, so what overrides a part of the shorthand comes after it here too. */
static void cssd_serialize_pending(const CssDecls *d, CssdSerialize *z, unsigned i)
{
    const CssDecl *v = &d->v[i];
    const char *original;
    char *shorthand;
    unsigned j;

    if (!css_pending_split(v->exact, &shorthand, &original))
        CHECK_FAIL("cssom: a pending-substitution value holds no shorthand; its test and its split have come apart");
    cssd_append_declaration(&z->out, &z->first, shorthand, original, v->important);
    free(shorthand);
    for (j = i; j < d->n; j++)
        if (d->v[j].exact != NULL && d->v[j].important == v->important && strcmp(d->v[j].exact, v->exact) == 0)
            z->done[j] = true;
}

/* One iteration of the declaration loop: false once every declaration has been visited. */
static bool cssd_serialize_step(const CssDecls *d, CssdSerialize *z)
{
    bool *done = z->done;
    CssBuf *out = &z->out;
    bool *first = &z->first;
    unsigned i = z->i;

    if (i >= d->n) return false;
    z->i++;
    {
        const char *sh[CSS_SHORTHAND_MAX_OF];
        unsigned nsh, s;
        bool emitted = false;

        /* "If property is in already serialized, continue with the steps labeled declaration loop." */
        if (done[i]) return true;
        if (z->form == LXB_CSS_NUMBER_FORM_EXACT && d->v[i].exact != NULL && css_pending_is(d->v[i].exact)) {
            cssd_serialize_pending(d, z, i);
            return true;
        }
        /* "If property maps to one or more shorthand properties, let shorthands be an array of those shorthand
           properties, in preferred order." A property that maps to none — every shorthand, every custom
           property, and every longhand no recorded shorthand sets — answers 0 and goes straight out. */
        nsh = css_shorthand_shorthands_of(d->v[i].name, sh, CSS_SHORTHAND_MAX_OF);
        for (s = 0; s < nsh && !emitted; s++)
            emitted = cssd_try_shorthand(d, done, sh[s], out, first, z->form);
        if (emitted) return true;
        /* css-values-5 "Substitution in Shorthand Properties": "Pending-substitution values must be
           serialized as the empty string, if an API allows them to be observed." REACHED ONLY WHERE THE
           SHORTHAND ITSELF COULD NOT BE WRITTEN — `css_shorthand_serialize_value` answers the shorthand's
           own original value when every one of its longhands is pending from it, so this line is the
           standard's `Otherwise` arm: a block holding `margin: var(--g) 0; margin-top: 5px` has three
           pending longhands and one real one, no shorthand can absorb them, and each pending one goes out
           under its own name with an empty value. */
        cssd_append_declaration(out, first, d->v[i].name,
                                css_pending_is(d->v[i].value) ? "" : cssd_decl_value_in(&d->v[i], z->form),
                                d->v[i].important);
        done[i] = true;
    }
    return true;
}

/* The serialized block once the loop has visited every declaration (owned; NULL for no declaration), `z`'s
   marks freed. */
static char *cssd_serialize_end(const CssDecls *d, CssdSerialize *z)
{
    unsigned i;

    DCHECK(z->i >= d->n, "a declaration block's serialization was ended before its loop visited every declaration");
    /* EVERY DECLARATION IS IN THE STRING EXACTLY ONCE — either under its own name or inside the one shorthand
       that absorbed it. The loop marks each index it visits, and a shorthand only ever absorbs indices it
       found unmarked, so a survivor here would be a declaration silently dropped from a block's serialization
       — the one failure of this algorithm that produces a plausible string rather than a crash. */
    for (i = 0; i < d->n; i++)
        DCHECK(z->done[i], "a declaration was left out of its own block's serialization");
    free(z->done);
    z->done = NULL;
    return z->out.s;
}

static char *cssd_serialize_decls(const CssDecls *d)
{
    CssdSerialize z;

    cssd_serialize_begin(d, &z, LXB_CSS_NUMBER_FORM_CSSOM);
    while (cssd_serialize_step(d, &z)) {}
    return cssd_serialize_end(d, &z);
}

/* §6.6'S SERIALIZATION IS NO LONGER THIS BLOCK'S BACKING, AND `cssd_backing_assert_round_trip` IS RETIRED
   WITH THE STATE IT ASSERTED OVER. That check asked whether the text a write was about to STORE still NAMED
   every declaration whose value no page can spell, and answered no for a block holding `margin: var(--g) 0`
   written through `el.style.marginTop = '5px'` — measured, 3 of 3, at the abort it named. Its own stated
   retirement condition was that the record goes when the block's backing keeps its declarations as values
   rather than as their serialization, after which a serialization rule cannot reach the storage and there is
   no round trip to assert over. `cssd_declarations_put` is that backing, so the condition is met and the
   record goes with the diff that met it rather than being kept beside it.
   WHAT REPLACES IT IS IN `cssd_decls_load` AND ASKS A DIFFERENT QUESTION, which is why it is not this check
   moved: the store's declarations must SERIALIZE BACK to the projection they were filed beside, so what is
   asserted is this file's own encode against its own decode, over two `CssDecls` built by two different runs.
   The old question — does the projection still name them — is now a question about a string the block does
   not store, and its answer is NO by design for exactly the values the store exists to carry. */

/* AN AT-RULE WHOSE BODY IS DECLARATIONS, serialized — `@font-face`'s descriptors, and nothing else this build
   parses. Lexbor gives every at-rule block the same shape (a RULE LIST), and what distinguishes a descriptor
   body from a nested-rule body is what is IN it: the parser lifts a run of declarations into one
   DECLARATION_LIST child, so a body may hold several if an at-rule interrupts one run. They are ONE block —
   §6.6 says a declaration block holds one declaration per property, whichever run declared it — so all of them
   are collected before the collapse runs, rather than serialized separately and concatenated. OWNED, NULL for
   a body that declares nothing. */
static char *cssd_serialize_at_block(const lxb_css_rule_list_t *block, const char *text, size_t len,
                                     CssomBlockContext context, bool descriptors)
{
    CssDecls d = { .descriptors = descriptors };
    const lxb_css_rule_t *r;
    char *out;

    d.context = context;
    for (r = block ? block->first : NULL; r; r = r->next)
        if (r->type == LXB_CSS_RULE_DECLARATION_LIST)
            cssd_decls_from_list(lxb_css_rule_declaration_list(r), text, len, &d);
    out = cssd_serialize_decls(&d);
    cssd_decls_free(&d);
    return out;
}


char *cssom_serialize_declarations(const char *text, size_t len, CssomBlockContext context)
{
    CssDecls d = { 0 };
    char *out;

    DCHECK(g_ready, "a declaration block was serialized before cssom_init built the parser it goes through");
    d.context = context;
    cssd_decls_from_text(text, len, &d);
    out = cssd_serialize_decls(&d);
    cssd_decls_free(&d);
    return out;
}

bool cssom_supports_declaration(const char *text, size_t len)
{
    CssDecls d = { .query = true };
    unsigned i;
    bool ok;

    DCHECK(g_ready, "a feature query was answered before cssom_init built the parser it goes through");
    d.context = CSSOM_BLOCK_UNRESTRICTED;
    cssd_decls_from_text(text, len, &d);
    ok = d.n > 0;
    for (i = 0; i < d.n && ok; i++) ok = css_property_consumer_supports(d.v[i].name, d.v[i].value);
    cssd_decls_free(&d);
    return ok;
}

char *cssom_serialize_stored_declarations(const char *text, size_t len, CssomBlockContext context)
{
    CssDecls d = { 0 };
    char *out;

    DCHECK(g_ready, "a declaration block was serialized before cssom_init built the parser it goes through");
    d.context = context;
    d.stored = true;
    cssd_decls_from_text(text, len, &d);
    out = cssd_serialize_decls(&d);
    cssd_decls_free(&d);
    return out;
}

/* AN AT-RULE's OWN NAME, which is the only thing that can say WHICH at-rule this is. Lexbor recognises exactly
   three by name (`@media`, `@font-face`, `@namespace`) and every other one it parses becomes a `_CUSTOM` rule
   carrying the identifier it was written with, so the name is read from whichever of those two places holds it.
   A rule whose own grammar FAILED has been converted to `_UNDEF` and is dropped by the walk below, which never
   reaches here. Returns NULL for a type lexbor's own table has no entry for, which cannot happen.
   ASCII-LOWERCASED, AND THAT IS NOT COSMETIC. CSS Syntax makes an at-keyword ASCII case-insensitive and
   lexbor's own table lookup agrees (`lexbor_shs_entry_get_lower_static`), so `@MEDIA` arrives here as the
   table's lowercase "media" — but the `_CUSTOM` arm copies the identifier VERBATIM out of the token, so
   `@PAGE` would arrive as "PAGE" and match no builder. That was invisible while every `_CUSTOM` at-rule was
   one this engine has no interface for and crashes on anyway; it stopped being invisible when CSSOM §6.4.7's
   `@page`, which lexbor's table does not carry, became a rule. OWNED: the caller frees. */
static char *cssd_at_rule_name(const lxb_css_rule_at_t *at)
{
    const lxb_css_entry_at_rule_data_t *e;
    const char *raw;
    char *out;
    size_t i;

    if (at->type == LXB_CSS_AT_RULE__CUSTOM) raw = (const char *)at->u.custom->name.data;
    else {
        e = lxb_css_at_rule_by_id(at->type);
        raw = e ? (const char *)e->name : NULL;
    }
    if (!raw) return NULL;
    out = reclaim_strdup(raw);
    CHECK(out != NULL, "cssom: OOM copying an at-rule's name");
    for (i = 0; out[i]; i++)
        if (out[i] >= 'A' && out[i] <= 'Z') out[i] = (char)(out[i] - 'A' + 'a');
    return out;
}

/* A RULE'S PRELUDE, sliced out of the source by the offsets lexbor recorded while consuming it. It is taken
   from the text rather than from the parsed value because only `_UNDEF` and `_CUSTOM` keep a copy of it at all
   — `@media`'s parsed form is its block and nothing else — and because the offsets are exactly what
   `lxb_css_make_data` itself reads: they index the buffer handed to lxb_css_stylesheet_parse, which is `text`.
   Trimmed of ASCII whitespace, because the prelude's span runs from its first token to the `{` and the parser
   that consumes it next has no use for either edge. OWNED.
   IT IS SHARED WITH THE BAD-STYLE ARM, which keeps its own copy of exactly the same span under a different
   field name: a qualified rule whose prelude is not a selector list is reported with the RAW prelude, and a
   second slicer for it would be a second chance to disagree about the trim. */
static char *cssd_prelude_span(const char *text, size_t len, size_t begin, size_t end)
{
    char *out;

    DCHECK(begin <= end && end <= len,
           "a rule's prelude offsets fall outside the text that was parsed — they index the tokenizer's "
           "input buffer, which is the very string handed to lxb_css_stylesheet_parse");
    if (begin > end || end > len) begin = end = 0;
    while (begin < end && (text[begin] == ' ' || text[begin] == '\t' || text[begin] == '\n' ||
                           text[begin] == '\r' || text[begin] == '\f')) begin++;
    while (end > begin && (text[end - 1] == ' ' || text[end - 1] == '\t' || text[end - 1] == '\n' ||
                           text[end - 1] == '\r' || text[end - 1] == '\f')) end--;
    out = lexbor_malloc(end - begin + 1);
    CHECK(out != NULL, "cssom: OOM copying an at-rule's prelude");
    memcpy(out, text + begin, end - begin);
    out[end - begin] = '\0';
    return out;
}

/* A rule list being walked: the next rule to report, and the handle its rules are reported under. */
typedef struct {
    lxb_css_rule_t *r;
    void           *parent;
} CssdEmitFrame;

/* A style sheet's parse into the rules it reports (css_style_declaration.h). The arena is the one owner of
   every rule, selector and string the parse builds, which is why a callback is handed text. */
/* A style rule whose declaration block emit_next is building across calls: the rule and where it is reported,
   its serialized prelude (owned), the next member of its declaration list to collect, the declarations
   collected (owned) and, once the list is taken, the serialization (owned). `rule` NULL is none. */
typedef struct {
    lxb_css_rule_t                  *rule;
    void                            *parent;
    bool                             top;
    const lxb_css_rule_list_t       *kids;
    char                            *prelude;
    const lxb_css_rule_t            *next;
    CssDecls                         d;
    bool                             serializing;
    CssdSerialize                    z;
} CssdPendingBlock;

struct CssomRulesRun {
    const char           *text;    /* BORROWED until cssom_rules_run_end: the tokenizer keeps pointers into it */
    size_t                len;
    lxb_css_memory_t     *mem;
    lxb_css_stylesheet_t *sst;
    CssSheetParse        *parse;   /* the parse while it runs; NULL before its first step and after its end */
    bool                  parsed;  /* the parse has ended, and `v` holds the walk when it succeeded */
    CssdEmitFrame        *v;       /* the lists being walked, v[0] the top level; NULL for a sheet with no rule list */
    size_t                n, cap;
    unsigned              reported;   /* top-level rules reported */
    CssdPendingBlock      pend;
};

CssomRulesRun *cssom_rules_run_begin(const char *text, size_t len)
{
    CssomRulesRun *run;

    DCHECK(g_ready, "CSS text was parsed before cssom_init built the parser it goes through");
    DCHECK(text != NULL, "a stylesheet parse was asked for with no text");
    run = lexbor_calloc(1, sizeof *run);
    CHECK(run != NULL, "cssom: OOM allocating a stylesheet parse");
    run->text = text;
    run->len = len;
    run->mem = lxb_css_memory_create();
    CHECK(run->mem != NULL && lxb_css_memory_init(run->mem, 128) == LXB_STATUS_OK,
          "cssom: the CSS arena allocation failed");
    run->sst = lxb_css_stylesheet_create(run->mem);
    CHECK(run->sst != NULL, "cssom: the stylesheet allocation failed");
    return run;
}

STATIC_INSTRUMENT static uint64_t g_cssom_parse_units;
uint64_t cssom_rules_parse_units_life(void) { return g_cssom_parse_units; }

bool cssom_rules_run_parse_step(CssomRulesRun *run)
{
    ThreadWorkSpan tw;
    const uint64_t units0 = thread_work_units_of(THREAD_WORK_CSS_PARSE);

    DCHECK(!run->parsed, "a stylesheet parse was stepped after it ended");
    /* The span counts the sheet's bytes once, at the step that ends the parse. */
    thread_work_begin(&tw);
    if (run->parse == NULL) run->parse = css_sheet_parse_begin(run->sst, run->text, run->len);
    else css_sheet_parse_step(run->parse);
    if (!css_sheet_parse_ended(run->parse)) {
        thread_work_end(&tw, THREAD_WORK_CSS_PARSE, 0);
        g_cssom_parse_units += thread_work_units_of(THREAD_WORK_CSS_PARSE) - units0;
        return true;
    }
    css_sheet_parse_finish(run->parse, NULL);
    run->parse = NULL;
    run->parsed = true;
    thread_work_end(&tw, THREAD_WORK_CSS_PARSE, run->len);
    g_cssom_parse_units += thread_work_units_of(THREAD_WORK_CSS_PARSE) - units0;
    if (run->sst->root && run->sst->root->type == LXB_CSS_RULE_LIST) {
        run->cap = 8;
        run->v = lexbor_malloc(run->cap * sizeof *run->v);
        CHECK(run->v != NULL, "cssom: OOM walking a stylesheet's rules");
        run->v[0].r = lxb_css_rule_list(run->sst->root)->first;
        run->v[0].parent = NULL;
        run->n = 1;
    }
    return false;
}

bool cssom_rules_run_parsed(const CssomRulesRun *run) { return run->parsed; }

/* The stylesheet's rules, walked in document order, each rule reported and then its own nested list walked
   with the handle the callback returned. The nesting is the stylesheet's own braces, which a page chooses, so
   it is walked on a heap stack of lists and costs no C stack. One call reports one rule, so the stack and the
   handles on it persist across calls. */
/* A rule's report through `cb` and the walk into its children: `out`'s strings are the caller's, borrowed. */
static void cssd_report(CssomRulesRun *run, CssomRuleFn cb, void *ud, void *parent, bool top,
                        const lxb_css_rule_list_t *kids, const CssomRule *out)
{
    void *handle;

    if (top) run->reported++;
    handle = cb ? cb(ud, parent, out) : (void *)(uintptr_t)run->n;
    if (kids) {
        if (run->n == run->cap) {
            CssdEmitFrame *grown;

            run->cap *= 2;
            grown = lexbor_realloc(run->v, run->cap * sizeof *grown);
            CHECK(grown != NULL, "cssom: OOM walking a stylesheet's nested rules");
            run->v = grown;
        }
        run->v[run->n].r = kids->first;
        run->v[run->n].parent = handle;
        run->n++;
    }
}

static void cssd_pending_free(CssdPendingBlock *p)
{
    free(p->prelude);
    cssd_decls_free(&p->d);
    free(p->z.done);
    css_buf_free(&p->z.out);
    memset(p, 0, sizeof *p);
}

/* A style rule `r`'s report begins: `prelude` (owned, NULL for none) and the declaration `list` to build. The
   block's text is the rule's record, which the author cascade parses again, so its numbers are exact; a CSSOM
   read re-serializes it. */
static void cssd_pending_begin(CssomRulesRun *run, lxb_css_rule_t *r, void *parent, bool top,
                               const lxb_css_rule_list_t *kids, char *prelude,
                               const lxb_css_rule_declaration_list_t *list)
{
    CssdPendingBlock *p = &run->pend;

    DCHECK(p->rule == NULL, "a style rule's block was begun while another's was still being built");
    memset(p, 0, sizeof *p);
    p->rule = r;
    p->parent = parent;
    p->top = top;
    p->kids = kids;
    p->prelude = prelude;
    p->next = list ? list->first : NULL;
}

/* A parsed rule's declarations with the important ones after the others, each part in its order, which is how Chrome
   159.0.8154.112 keeps a block it parsed (`color: red !important; top: 0` reads back `top` first). */
static void cssd_decls_important_last(CssDecls *d)
{
    CssDecl *v;
    unsigned i, n = 0;

    if (d->n < 2) return;
    v = lexbor_malloc(d->n * sizeof *v);
    CHECK(v != NULL, "cssom: OOM ordering a rule's declarations");
    for (i = 0; i < d->n; i++) if (!d->v[i].important) v[n++] = d->v[i];
    for (i = 0; i < d->n; i++) if (d->v[i].important) v[n++] = d->v[i];
    memcpy(d->v, v, n * sizeof *v);
    lexbor_free(v);
}

/* The pending block's collection, then its serialization, a declaration at a time, until `*worked` reaches
   `budget` or the block is whole; a whole block reports its rule. Each declaration's work is the bytes it
   took or wrote. */
static CssomEmit cssd_pending_continue(CssomRulesRun *run, CssomRuleFn cb, void *ud, size_t budget,
                                       size_t *worked)
{
    CssdPendingBlock *p = &run->pend;
    CssomRule out = { NULL, "", true, NULL, true, true };
    char *block;

    DCHECK(p->rule != NULL && cb != NULL, "a style rule's block was continued with none pending or no report");
    while (!p->serializing) {
        if (p->next == NULL) {
            cssd_decls_important_last(&p->d);
            cssd_serialize_begin(&p->d, &p->z, LXB_CSS_NUMBER_FORM_EXACT);
            p->serializing = true;
            break;
        }
        *worked += cssd_decls_take_one(p->next, run->text, run->len, &p->d);
        p->next = p->next->next;
        if (*worked >= budget) return CSSOM_EMIT_PARTIAL;
    }
    for (;;) {
        size_t had = p->z.out.n;

        if (!cssd_serialize_step(&p->d, &p->z)) break;
        *worked += p->z.out.n - had;
        if (*worked >= budget && p->z.i < p->d.n) return CSSOM_EMIT_PARTIAL;
    }
    block = cssd_serialize_end(&p->d, &p->z);
    p->z.out.s = NULL;
    out.prelude = p->prelude ? p->prelude : "";
    out.prelude_is_selectors = p->rule->type == LXB_CSS_RULE_STYLE;
    out.nested_declarations = p->rule->type == LXB_CSS_RULE_DECLARATION_LIST;
    out.block = block ? block : "";
    cssd_report(run, cb, ud, p->parent, p->top, p->kids, &out);
    free(block);
    cssd_pending_free(p);
    return CSSOM_EMIT_RULE;
}

bool cssom_rules_run_block_pending(const CssomRulesRun *run) { return run->pend.rule != NULL; }

CssomEmit cssom_rules_run_emit_next(CssomRulesRun *run, CssomRuleFn cb, void *ud, size_t budget, size_t *worked)
{
    const char *text = run->text;
    size_t len = run->len;
    CssdEmitFrame *f;
    lxb_css_rule_t *r;

    DCHECK(run->parsed, "a rule was reported before the parse ended");
    DCHECK(budget > 0, "a rule was asked for with no work to spend on it");
    *worked = 0;
    if (run->pend.rule != NULL) {
        DCHECK(cb != NULL, "a walk passing over rules met a style rule whose block a report had begun");
        return cssd_pending_continue(run, cb, ud, budget, worked);
    }
    if (run->v == NULL) return CSSOM_EMIT_NONE;
    for (;;) {
        CssomRule out = { NULL, "", false, NULL, false };
        const lxb_css_rule_list_t *kids = NULL;
        CssBuf sel = { 0 };
        char *block = NULL, *prelude = NULL, *at_name = NULL;
        void *parent;
        bool top;

        f = &run->v[run->n - 1];
        r = f->r;
        if (r == NULL) {
            if (run->n == 1) return CSSOM_EMIT_NONE;
            run->n--;
            continue;
        }
        f->r = r->next;
        parent = f->parent;
        top = run->n == 1;
        switch (r->type) {
        case LXB_CSS_RULE_STYLE: {
            lxb_css_rule_style_t *st = lxb_css_rule_style(r);

            if (cb) {   /* a rule passed over is not serialized */
                lxb_css_selector_serialize_list_chain(st->selector, css_buf_cb, &sel);
                cssd_pending_begin(run, r, parent, top, st->child, sel.s, st->declarations);
                return cssd_pending_continue(run, cb, ud, budget, worked);
            }
            out.prelude = "";
            out.prelude_is_selectors = true;
            out.block = "";
            out.has_block = true;
            kids = st->child;                     /* CSS Nesting's own rules, which CSSOM §6.4.5 makes `cssRules` */
            break;
        }
        /* THE SAME RULE WITH A PRELUDE LEXBOR'S SELECTOR PARSER REFUSED. It is a qualified rule and it has a
           block, so everything about it is reported exactly as a style rule's is — the ONE difference is that
           `prelude` is the raw source span rather than a serialized selector list, which is what
           `prelude_is_selectors` says and what lets the BUILDER decide whether the rule is valid in the
           context it is in. Dropping it here (which is what this arm used to do beside the declaration-list
           one) decided that question in the parser layer, where the context is not known, and made
           `@keyframes foo { 0% { } }` a keyframes rule with no keyframes in it. */
        case LXB_CSS_RULE_BAD_STYLE: {
            lxb_css_rule_bad_style_t *bad = lxb_css_rule_bad_style(r);

            if (cb) {
                cssd_pending_begin(run, r, parent, top, bad->child,
                                   cssd_prelude_span(text, len, bad->prelude_begin, bad->prelude_end),
                                   bad->declarations);
                return cssd_pending_continue(run, cb, ud, budget, worked);
            }
            out.prelude = "";
            out.block = "";
            out.has_block = true;
            kids = bad->child;
            break;
        }
        case LXB_CSS_RULE_AT_RULE: {
            lxb_css_rule_at_t *at = lxb_css_rule_at(r);

            /* `_UNDEF` is what lexbor converts an at-rule to when its OWN grammar failed, and CSS Syntax says
               an invalid rule is dropped — which is what a user agent does with `@namespace { }` and why an
               invalid at-rule is not in `cssRules`. */
            if (at->type == LXB_CSS_AT_RULE__UNDEF) continue;
            at_name = cssd_at_rule_name(at);
            out.at_name = at_name;
            DCHECK(out.at_name != NULL,
                   "lexbor reported an at-rule whose own name table has no entry for its type — the name is "
                   "the only thing that can say which CSSOM §6.4 interface the rule wants");
            if (!out.at_name) continue;
            if (cb) prelude = cssd_prelude_span(text, len, at->prelude_begin, at->prelude_end);
            out.prelude = prelude ? prelude : "";
            /* Every at-rule lexbor knows keeps its block in the same place in the union, and a STATEMENT
               at-rule (`@import url(x);`) keeps a null one — which is the fact `has_block` reports. */
            kids = (at->type == LXB_CSS_AT_RULE_MEDIA) ? at->u.media->block
                 : (at->type == LXB_CSS_AT_RULE_FONT_FACE) ? at->u.font_face->block
                 : (at->type == LXB_CSS_AT_RULE__CUSTOM) ? at->u.custom->block : NULL;
            out.has_block = kids != NULL;
            /* A BODY'S DECLARATIONS ARE REPORTED FOR EVERY AT-RULE THAT HAS A BODY, and its child rules are
               walked for every at-rule too, because CSS Syntax's `<declaration-rule-list>` is a body that
               holds BOTH and CSSOM §6.4.7's `@page` is exactly one: page descriptors beside css-page-3 §4.3
               "@page rule grammar"'s margin at-rules.
               This used to name `@font-face` and take the other fork for it, which was the same statement with
               a name in it — an `@font-face`'s block simply contains no rules to walk, and a `@media`'s
               contains no declarations to report, so asking both questions of both is what makes the ANSWER
               the body's own rather than a table of at-rule names kept in the parser layer. The BUILDER
               decides which of the two a given at-rule is allowed to have; CSS Syntax drops the other. */
            if (kids && cb) {
                /* WHICH BODY THIS IS, asked of the at-rule's own NAME — the one thing the token stream can
                   say. css-fonts-4 §6.9.1 "Basic syntax"'s seven `<font-feature-value-type>` at-rules hold
                   FEATURE VALUE DECLARATIONS and not properties, and the three property mechanisms that would
                   otherwise run over them each corrupt the block (see CSSOM_BLOCK_FEATURE_VALUES).
                   IT IS ASKED WITHOUT REGARD TO THE ENCLOSING RULE, and that is sound rather than a shortcut:
                   the seven are subsidiary at-rules of `@font-feature-values` in §6.9.1's own words, so
                   outside one they are invalid IN CONTEXT and the rule builder DROPS them whole — so a body
                   serialized this way anywhere else is a body nothing ever reads. Asking the enclosing rule
                   here is not possible in any case; this walk reports a rule before its children and holds no
                   rule objects. */
                /* An `@font-face` body holds css-fonts-4 §4's descriptors, whose grammars read the page's own
                   spelling: this pass holds the text those offsets index, and a property-grammar pass would
                   re-spell `U+0-7F` from its tokens as `U0-7F` before the descriptor's parse saw it. */
                block = cssd_serialize_at_block(kids, text, len,
                                                css_font_feature_value_at_rule(out.at_name)
                                                    ? CSSOM_BLOCK_FEATURE_VALUES
                                                    : strcmp(out.at_name, "font-face") == 0
                                                        ? CSSOM_BLOCK_FONT_FACE
                                                    : strcmp(out.at_name, "view-transition") == 0
                                                        ? CSSOM_BLOCK_VIEW_TRANSITION
                                                    : strcmp(out.at_name, "counter-style") == 0
                                                        ? CSSOM_BLOCK_COUNTER_STYLE
                                                        : CSSOM_BLOCK_UNRESTRICTED,
                                                strcmp(out.at_name, "property") == 0);
                out.block = block ? block : "";
            }
            break;
        }
        /* A run of declarations among a rule's child rules: lexbor has already lifted a style rule's leading run
           into its own declarations, so this is a run after a nested rule, or one in an at-rule's body. It is
           CSS Nesting 1 §5's nested declarations rule where the enclosing rule is a nesting context, which the
           builder decides; at a sheet's top level a declaration is CSS Syntax's invalid rule and is dropped. */
        case LXB_CSS_RULE_DECLARATION_LIST:
            if (top) continue;
            if (cb) {
                cssd_pending_begin(run, r, parent, top, NULL, NULL, lxb_css_rule_declaration_list(r));
                return cssd_pending_continue(run, cb, ud, budget, worked);
            }
            out.prelude = "";
            out.block = "";
            out.has_block = true;
            out.nested_declarations = true;
            break;
        default:
            DFAIL("CSS Syntax produced a top-level rule kind this walk has no arm for — lexbor's own list is "
                  "STYLE, BAD_STYLE, AT_RULE and DECLARATION_LIST, and a fifth means the parser grew a kind "
                  "whose prelude and body split differently");
            continue;
        }
        cssd_report(run, cb, ud, parent, top, kids, &out);
        free(prelude);
        free(block);
        free(at_name);
        css_buf_free(&sel);
        return CSSOM_EMIT_RULE;
    }
}

unsigned cssom_rules_run_end(CssomRulesRun *run)
{
    unsigned reported = run->reported;

    if (run->parse) css_sheet_parse_abort(run->parse);
    cssd_pending_free(&run->pend);
    free(run->v);
    /* THE ARENA IS THE ONE OWNER and it is freed outright, for the reason the author cascade's is: creating a
       stylesheet REF-INCREMENTS the memory it is handed, so `lxb_css_stylesheet_destroy(sst, true)` only
       decrements it back and frees nothing. */
    lxb_css_memory_destroy(run->mem, true);
    free(run);
    return reported;
}

/* Named residual. Not covered: its one caller, core/css/css_rule.c's selector probe, parses the page's
   selector text to its end inside one call. Next diff: the selectorText setter holds the run in its step
   state and rests between steps. Its absence shows as a step overrunning the slice on a selectorText
   assignment of more than a quantum of text. */
unsigned cssom_parse_rules(const char *text, size_t len, CssomRuleFn cb, void *ud)
{
    CssomRulesRun *run = cssom_rules_run_begin(text, len);

    size_t worked;

    while (cssom_rules_run_parse_step(run)) {}
    while (cssom_rules_run_emit_next(run, cb, ud, SIZE_MAX, &worked) != CSSOM_EMIT_NONE) {}
    return cssom_rules_run_end(run);
}

/* LAYER 4 — the UA DEFAULT. A headless run still has a user-agent stylesheet, and `display` is the property a
 * bundle actually branches on. Modelling it is the difference between answering the spec's value and shrugging.
 *
 * WHETHER A DECLARATION THIS TABLE DOES NOT CARRY IS AN HONEST ABSENCE IS A QUESTION ABOUT THE PROPERTY AND IS
 * ASKED PER PROPERTY. This lead-in used to answer it for the whole table at once — what is not here "is
 * honestly absent and reads as the property's initial value" — and that sentence is TRUE and is not the same
 * sentence as "harmless". An initial value is a REAL value a consumer acts on, so the absence is honest only
 * where nothing can tell it apart from the declaration; the paragraph directly below is that test FAILING for
 * `display`, and it fails the same way one property along. HTML §15.3.8 Tables gives every table part
 * `vertical-align: middle` where the initial value is `baseline`, and core/layout/table_height.c reads a
 * cell's alignment to decide which arm of CSS 2.1 §17.5.3 Table height algorithms measures the row it is in —
 * so an ordinary multi-cell row was measured through a procedure no browser applies to it. The question to ask
 * of a rendering-section declaration is therefore not whether it is missing but whether anything READS the
 * property, and where something does, the row is owed rather than excused.
 *
 * A TAG THIS TABLE DOES NOT NAME IS `inline`, WHICH IS WHY A MISSING ROW IS NOT A MISSING ANSWER BUT A WRONG
 * ONE, AND WHY IT IS SILENT. `cssd_ua_collect`'s last `display` is the UA sheet's own default, so an element the
 * table forgets does not reach a crash and does not read as unset — it reads as a real value that three
 * components then act on. core/dom/element_view.c's `clientWidth`/`clientHeight` step 1, which is
 * CSSOM View §6 Extensions to the Element Interface's, is "if the element has
 * no associated box OR IF THE BOX IS INLINE, return zero", so a forgotten row makes those members answer 0 for
 * an element whose padding edge this engine can compute; `element_view_fragment_kind` reads `inline` as ONE
 * FRAGMENT PER LINE BOX, so `offsetWidth`, `offsetHeight` and `getClientRects` abort naming CSS 2 §9.4.2's
 * inline formatting context for an element that has no inline formatting context to wait on; and
 * core/layout/block_flow.c's child classification refuses to lay out any block container holding one. A zero
 * that a page compares against is CLAUDE.md §Architecture's plausible datum, and this is where it is born.
 *
 * EVERY ROW IS TRANSCRIBED FROM HTML'S RENDERING SECTION, BY NUMBER AND TITLE, AND A ROW IS ALWAYS A LONGHAND.
 * `cssom_cascaded_value` asserts that the cascade is over longhands only, and `cssd_ua_collect` declares a row
 * under its property NAME — so a row spelling a shorthand is a declaration no read can ever reach, which
 * is the write-with-no-reader shape and not a smaller transcription. A shorthand the rendering section writes
 * is transcribed as the longhands css-cascade-5 §3 "Shorthand Properties" makes it set, that section's own
 * sentence deciding the ones the shorthand omits: "each “missing” sub-property is assigned its initial value".
 * The STANDARD IS WRITTEN ON EVERY ROW rather than in this lead-in, because a citation is checkable only where
 * its standard is inside the forty characters before the `§` — see the convention at the head of this file —
 * and a list is exactly the shape where one name at
 * the top covers none of the numbers under it. The sections are:
 *   HTML §15.3.1  Hidden elements                  — the fourteen-element `display: none` rule
 *   HTML §15.3.2  The page                         — `html, body { display: block }`
 *   HTML §15.3.3  Flow content                     — the block-level flow rule, `slot { display: contents }`, and
 *                                                    its two margin rules `margin-block: 1em` / `margin-inline: 40px`
 *   HTML §15.3.6  Sections and headings            — `article, aside, :heading, hgroup, nav, section`, and its six
 *                                                    `:heading(n)` rules' font sizes and block margins
 *   HTML §15.3.7  Lists                            — `dir, dd, dl, dt, menu, ol, ul`, `li { display: list-item }`,
 *                                                    and its two unconditional inline-edge rules
 *   HTML §15.3.8  Tables                           — the nine table box types, its two `vertical-align` rules, and
 *                                                    `td, th { padding: 1px }`
 *   HTML §15.3.10 Form controls                    — `input, button { display: inline-block }`
 *   HTML §15.3.11 The hr element                   — its block margins and its `auto` inline margins
 *   HTML §15.3.12 The fieldset and legend elements — `fieldset { display: block }`, and the fieldset's and the
 *                                                    legend's margins and paddings
 *   HTML §15.5.5  The details and summary elements — `details, summary { display: block }`
 *   HTML §15.5.13 The marquee element              — `marquee { display: inline-block }`
 *   HTML §15.5.16 The select element               — `select { display: inline-block }`, `option`, `optgroup`
 *   HTML §15.5.17 The textarea element             — its prose, "expected to render as an 'inline-block' box"
 * HTML §15.3.6 selects the headings with `:heading` rather than by name; the six elements that pseudo-class matches
 * in an HTML document are the six named here, and there is no seventh element for a row to be missing.
 *
 * A rule whose selector is no single type is a row of UA_RULE, and HTML §15.3.6's `:heading(n)` rules are
 * cssd_ua_heading_font_size's and cssd_ua_heading_margin_block's, functions of HTML §4.3.11.1's heading level.
 *   THE MARGINS OF HTML §15.3.3 Flow content AND HTML §15.3.6 Sections and headings ARE HERE NOW — the first
 *   as longhand rows of the table, the second as `cssd_ua_heading_margin_block` beside the font sizes — AND
 *   THE RESIDUAL THAT NAMED THEM IS RETIRED WITH ITS REASONING REWRITTEN RATHER THAN DROPPED, TWICE OVER,
 *   because both retired reasons are ones a reader re-derives from the code in front of them.
 *   THE FIRST RETIRED REASON WAS THE LAYER, and it was retired by the diff that landed core/css/css_logical.h.
 *   It read: a row spelling `margin-block-start` is a declaration the cascade would carry and NO layout read
 *   would ever ask for — the write-with-no-reader shape — since core/layout/used_value.c carries the ten
 *   PHYSICAL box-model lengths and DFAILs by name on a logical spelling; and a row spelling `margin-top`
 *   instead would be this file deciding a writing mode on core/layout's behalf. THE SECOND HALF STILL HOLDS
 *   AND THE FIRST DOES NOT. css-logical-1 §4 "Flow-Relative Box Model Properties" pairs the two properties and
 *   makes them SHARE A COMPUTED VALUE, so a `margin-block-start` declaration is what `margin-top`'s computed
 *   value is cascaded from — `cssom_cascaded_value` reads the partner and collects BOTH members' UA rows into
 *   one cascade — and block_flow.c's `used_value_px(el, "margin-top")` therefore reads a row written
 *   logically. The layer was the whole of that error: at `used_value_px`, where the retired clause put it, the
 *   mapping would have left the COMPUTED value of `margin-top` at its initial `0`, which
 *   css-logical-1 §4's own last sentence forbids.
 *   THE SECOND RETIRED REASON WAS THE REPLACEMENT CLAUSE ITSELF, WHICH WAS WRONG WHEN WRITTEN, and that is
 *   recorded here rather than quietly corrected because a next-diff clause is read once, by somebody who has
 *   already decided to do the work. It said these rows "need the UA table to carry a row whose property is a
 *   css-logical-1 §4.2 SHORTHAND, since `margin-block` expands to two longhands and every row here states one
 *   property". THE PREMISE IS THIS BLOCK'S OWN RULE AND THE CONCLUSION INVERTS IT: the lead-in twelve lines
 *   above says a row is ALWAYS A LONGHAND and says why — `cssd_ua_collect` declares a row under its
 *   property name and `cssom_cascaded_value` asserts the cascade is over longhands only — so a shorthand row
 *   is unreachable by construction and the table needed no new capability at all. What the rows needed was the
 *   expansion the lead-in already prescribes, and css-logical-1 §4.2 states it: "If only one value is given,
 *   it applies to both the start and end edges." THE TELL WAS IN THE CLAUSE'S OWN SENTENCE — it named a
 *   mechanism ("carry a shorthand row") as the thing to build, and a clause that names a mechanism is a claim
 *   about THIS TREE written by somebody who knew what was missing and was guessing at what fills it.
 *   A rule of HTML §15 whose selector is no single type is a row of UA_RULE below, which the selector matcher
 *   answers. */
/*
 * AND HTML §15.3.4 Phrasing content's `ruby { display: ruby }` / `rt { display: ruby-text }` ARE DELIBERATELY
 * ABSENT, which is the one place adding a row would make this engine WORSE rather than more complete, and the
 * test is the one this
 * whole comment is about. Every consumer of a computed `display` reads `inline` as a box it declines to
 * measure — core/dom/element_view.c's step 1 answers zero, its fragment count aborts naming CSS 2.1 §9.4.2 — while
 * `ruby` and `ruby-text` are box types NO consumer has an arm for, and the ARGUMENT FOR OMITTING THE ROWS HAS
 * CHANGED WHILE THE CONCLUSION HAS NOT — which is worth writing down, because the old reason is the one a
 * reader would re-derive. It used to be that core/layout/used_value.c's `uv_box_kind` would classify a ruby
 * box as BLOCK FLOW and hand CSS 2.1 §10.3.3's constraint equation a box CSS 2.1 §10 does not describe, so
 * `clientWidth` would stop being zero and start being a real number computed for the wrong box. That fall no
 * longer exists: `uv_box_kind`'s tail is a closed list and a ruby value now ABORTS there, naming CSS Ruby
 * Annotation Layout Module Level 1 and the three sections that build it. So adding these rows today would not
 * produce a wrong number — it would abort on every page containing a `<ruby>`, for a module that is not built.
 * THAT IS STILL NOT A REASON TO ADD THEM, and not because a crash is unwelcome: the crash is the module's
 * forcing function and it already stands, at the site where the missing algorithm is. A UA row would only move
 * WHICH ELEMENTS reach it, from the ones an author styled to every `<ruby>` in every document, and reaching a
 * known absence from more places is not progress. These two rows land in the same diff that gives CSS Ruby a
 * box type in `uv_box_kind` and in `element_view_fragment_kind`.
 *
 * THE `@namespace "http://www.w3.org/1999/xhtml"` AT THE HEAD OF EVERY ONE OF THOSE RULES IS NOT HONOURED HERE
 * and the lookup is by LOCAL NAME alone. It is a real divergence and it is stated rather than assumed away: an
 * SVG `<title>` and an SVG `<style>` take the HTML rows above, which happens to be the answer SVG's own UA
 * sheet gives them, and no row added here collides with an SVG or MathML local name. Honouring it means adding
 * the SVG UA sheet in the same diff — a namespace test alone would take `display: none` AWAY from those two
 * and generate a box for them, which is strictly worse than the divergence it removes. */
static const struct { const char *tag; const char *prop; const char *value; } UA_DEFAULT[] = {
    /* HTML §15.3.2 The page */
    { "html", "display", "block" },  { "body", "display", "block" },
    /* HTML §15.3.3 Flow content: `address, blockquote, center, dialog, div, figure, figcaption, footer, form,
       header, hr, legend, listing, main, p, plaintext, pre, search, xmp { display: block }`. `dialog` is here
       for the box it has when it is OPEN; `dialog:not([open])` is an attribute selector and is applied with
       the other attribute-conditional rules below. */
    { "address", "display", "block" }, { "blockquote", "display", "block" },
    { "center", "display", "block" }, { "dialog", "display", "block" },
    /* "center text within themselves ... and to align descendants to the center", in Chrome's value for both. */
    { "center", "text-align", "-webkit-center" },
    { "div", "display", "block" },   { "figure", "display", "block" },
    { "figcaption", "display", "block" }, { "footer", "display", "block" },
    { "frame", "display", "block" }, { "frameset", "display", "block" },
    { "form", "display", "block" },  { "header", "display", "block" },
    { "hr", "display", "block" },    { "legend", "display", "block" },
    { "listing", "display", "block" }, { "main", "display", "block" },
    { "p", "display", "block" },     { "plaintext", "display", "block" },
    { "pre", "display", "block" },   { "search", "display", "block" },
    { "xmp", "display", "block" },
    /* HTML §15.3.3's `slot { display: contents }` — a box type, and the one in this table that generates NO
       box: css-display-3 §2.5 "Box Generation: the none and contents keywords" keeps the element's children and
       drops its own box ("the element itself does not generate any boxes, but its children ... do"), which
       core/dom/element_view.c's one box predicate and core/css/css_computed_value.c's box-parent walk both
       already read. The number here was css-display-3 §3.1, which is that module's "Reordering and
       Accessibility". */
    { "slot", "display", "contents" },
    /* HTML §15.3.3 Flow content's TWO MARGIN RULES, transcribed verbatim from that section:
         blockquote, figure, listing, p, plaintext, pre, xmp {
           margin-block: 1em;
         }

         blockquote, figure { margin-inline: 40px; }
       EACH IS FOUR LONGHAND ROWS PER TAG AND NOT ONE SHORTHAND ROW, which is the lead-in's rule and is where
       this file's own retired residual had it wrong: it named "a row whose property is a css-logical-1 §4.2
       SHORTHAND" as the thing the next diff needed, and `cssd_ua_collect` declares a row under its
       property NAME while `cssom_cascaded_value` asserts the cascade is over LONGHANDS ONLY — so a
       `margin-block` row is a declaration no read can ever reach. The expansion is the shorthand's own
       sentence, in css-logical-1 §4.2 "Flow-Relative Margins: the margin-block-start, margin-block-end,
       margin-inline-start, margin-inline-end properties and margin-block and margin-inline shorthands":
       "These two shorthand properties set the margin-block-start & margin-block-end and margin-inline-start &
       margin-inline-end, respectively. The first value represents the start edge style, and the second value
       represents the end edge style. If only one value is given, it applies to both the start and end edges."
       BOTH RULES GIVE ONE VALUE, so both edges of each pair carry it — and the emphasis is outside the
       quotation marks deliberately, because this file writes emphasis in capitals and a capitalised run
       inside a quotation is bytes the standard does not have.
       THE SPELLING IS THE SECTION'S OWN — FLOW-RELATIVE — AND THAT IS WHAT MAKES THE ROWS READABLE rather
       than a second decision about a writing mode. css-logical-1 §4 "Flow-Relative Box Model Properties"
       pairs each of these with one physical margin using the element's own computed writing mode and makes
       the pair SHARE A COMPUTED VALUE, and `cssom_cascaded_value` collects BOTH members of the pair into one
       cascade — so `used_value_px(el, "margin-top")`, which core/layout/block_flow.c asks of every block
       container, is answered by the `margin-block-start` row here in a horizontal-tb document and by the
       `margin-inline-start` row in a vertical one, with no line in this file naming an axis.
       NO PAIR HAS BOTH MEMBERS DECLARED HERE, which `cssom_cascaded_value` asserts rather than assumes: these
       are the flow-relative members and no physical margin row exists for any of these seven tags. The
       PHYSICAL margin spellings HTML §15.3.3 and HTML §15.4.2 Images do carry (`hr[align=left i]`,
       `img[align=left i]`) are presentational hints and quirks rules, which css-cascade-5 §6.5 puts in a
       different origin and which this table does not hold.
       WITHOUT THESE ROWS EVERY BLOCK-LEVEL BOX IN EVERY RENDERED DOCUMENT TOUCHED THE NEXT — a paragraph, a
       blockquote and a `<pre>` were separated from their neighbours by the line box alone, which is the
       picture the retired residual named as the way its absence would show. */
    { "blockquote", "margin-block-start", "1em" }, { "blockquote", "margin-block-end", "1em" },
    { "figure", "margin-block-start", "1em" },     { "figure", "margin-block-end", "1em" },
    { "listing", "margin-block-start", "1em" },    { "listing", "margin-block-end", "1em" },
    { "p", "margin-block-start", "1em" },          { "p", "margin-block-end", "1em" },
    { "plaintext", "margin-block-start", "1em" },  { "plaintext", "margin-block-end", "1em" },
    { "pre", "margin-block-start", "1em" },        { "pre", "margin-block-end", "1em" },
    { "xmp", "margin-block-start", "1em" },        { "xmp", "margin-block-end", "1em" },
    { "blockquote", "margin-inline-start", "40px" }, { "blockquote", "margin-inline-end", "40px" },
    { "figure", "margin-inline-start", "40px" },     { "figure", "margin-inline-end", "40px" },
    /* HTML §15.3.3's `listing, plaintext, pre, xmp { font-family: monospace; white-space: pre; }`, read by
       core/fonts/font_matching.h's family walk and core/layout/white_space.c. `pre[wrap]` is css_flow_hints.c's. */
    { "listing", "font-family", "monospace" },   { "listing", "white-space-collapse", "preserve" }, { "listing", "text-wrap-mode", "nowrap" },
    { "plaintext", "font-family", "monospace" }, { "plaintext", "white-space-collapse", "preserve" }, { "plaintext", "text-wrap-mode", "nowrap" },
    { "pre", "font-family", "monospace" },       { "pre", "white-space-collapse", "preserve" }, { "pre", "text-wrap-mode", "nowrap" },
    { "xmp", "font-family", "monospace" },       { "xmp", "white-space-collapse", "preserve" }, { "xmp", "text-wrap-mode", "nowrap" },
    { "nobr", "white-space-collapse", "collapse" }, { "nobr", "text-wrap-mode", "nowrap" },
    /* HTML §15.3.4 Phrasing content's `code, kbd, samp, tt { font-family: monospace; }` */
    { "code", "font-family", "monospace" }, { "kbd", "font-family", "monospace" },
    { "samp", "font-family", "monospace" }, { "tt", "font-family", "monospace" },
    /* HTML §15.3.6 Sections and headings */
    { "article", "display", "block" }, { "aside", "display", "block" },
    { "h1", "display", "block" },    { "h2", "display", "block" },
    { "h3", "display", "block" },    { "h4", "display", "block" },
    { "h5", "display", "block" },    { "h6", "display", "block" },
    { "hgroup", "display", "block" }, { "nav", "display", "block" },
    { "section", "display", "block" },
    /* HTML §15.3.7 Lists */
    { "dir", "display", "block" },   { "dd", "display", "block" },
    { "dl", "display", "block" },    { "dt", "display", "block" },
    { "menu", "display", "block" },  { "ol", "display", "block" },
    { "ul", "display", "block" },    { "li", "display", "list-item" },
    /* HTML §15.3.7 Lists, whose rules over a nested list are UA_RULE's. Its `li { text-align: match-parent; }` is not here:
       Chrome 159.0.8154.112 has no such rule (`<ul dir=rtl><li dir=ltr>` computes `start`, where a declared match-parent
       computes a side). */
    { "dir", "margin-block-start", "1em" },  { "dir", "margin-block-end", "1em" },
    { "dl", "margin-block-start", "1em" },   { "dl", "margin-block-end", "1em" },
    { "menu", "margin-block-start", "1em" }, { "menu", "margin-block-end", "1em" },
    { "ol", "margin-block-start", "1em" },   { "ol", "margin-block-end", "1em" },
    { "ul", "margin-block-start", "1em" },   { "ul", "margin-block-end", "1em" },
    { "ol", "list-style-type", "decimal" },  { "dir", "list-style-type", "disc" },
    { "menu", "list-style-type", "disc" },   { "ul", "list-style-type", "disc" },
    { "dd", "margin-inline-start", "40px" },
    { "dir", "padding-inline-start", "40px" }, { "menu", "padding-inline-start", "40px" },
    { "ol", "padding-inline-start", "40px" },  { "ul", "padding-inline-start", "40px" },
    /* HTML §15.3.8 Tables — all nine box types, because a `<tbody>` reading `inline` is not a table this engine
       cannot lay out, it is a box CSS 2 §9.2 says exists nowhere in a table. */
    { "table", "display", "table" }, { "caption", "display", "table-caption" },
    { "table", "box-sizing", "border-box" }, { "table", "border-spacing", "2px" }, { "table", "border-collapse", "separate" },
    { "table", "text-indent", "initial" },
    /* Chrome 159.0.8154.112's -webkit-center for the section's `caption` rule, and its `th`, which core/css/
       css_computed_value.c computes. */
    { "caption", "text-align", "-webkit-center" }, { "th", "text-align", "-internal-center" },
    { "colgroup", "display", "table-column-group" }, { "col", "display", "table-column" },
    { "thead", "display", "table-header-group" }, { "tbody", "display", "table-row-group" },
    { "tfoot", "display", "table-footer-group" }, { "tr", "display", "table-row" },
    { "td", "display", "table-cell" }, { "th", "display", "table-cell" },
    /* HTML §15.3.8 "Tables"' CELL PADDING, which that section states verbatim as `td, th { padding: 1px; }`.
       IT IS THE ONE MARGIN-OR-PADDING RULE IN HTML §15 THIS TABLE HOLDS PHYSICALLY, and that is transcription
       rather than a decision: `padding` is the PHYSICAL shorthand, so css-cascade-5 §3 "Shorthand Properties"
       makes it set `padding-top`, `padding-right`, `padding-bottom` and `padding-left` — the flow-relative
       spelling would be this file re-writing the sheet. IT ALSO COSTS NOTHING TO BE PHYSICAL HERE, which is
       why the choice is free rather than merely faithful: all four sides carry ONE value, so every
       css-writing-modes-4 §6.4 "Abstract-to-Physical Mappings" permutation of the four gives the same answer
       and no writing mode is being decided on core/layout's behalf.
       AND IT REFUTES A GENERALISATION `cssom_cascaded_value` BELOW USED TO MAKE — that "§15's rendering rules
       state every margin and padding LOGICALLY" and the physical spellings appear "only in the
       presentational-hint and quirks rules". This rule is in §15.3.8's MAIN block under neither qualifier.
       The DCHECK that sentence sits above is untouched by it and still holds: it asks whether BOTH members of
       one css-logical-1 §4 "Flow-Relative Box Model Properties" pair carry a UA row, and a cell has a physical
       padding row and no flow-relative one.
       CSS 2.1 §17.5 "Visual layout of table contents" IS WHAT MAKES THE ROW READABLE — "Cells have padding as
       well" — so core/layout/used_value.c's `uv_side` asks a cell for it under every border model but the
       collapsed table's, where §17.6.2 "The collapsing border model" removes the TABLE's padding and not the
       cell's. Without these eight rows every cell's text touched its own cell edge and its neighbour's, which
       is the one gap in a rendered table that no amount of border work closes. */
    { "td", "padding-top", "1px" },    { "td", "padding-right", "1px" },
    { "td", "padding-bottom", "1px" }, { "td", "padding-left", "1px" },
    { "th", "padding-top", "1px" },    { "th", "padding-right", "1px" },
    { "th", "padding-bottom", "1px" }, { "th", "padding-left", "1px" },
    /* HTML §15.3.8 Tables' TWO `vertical-align` RULES, which that section states verbatim as:
         thead, tbody, tfoot, table > tr { vertical-align: middle; }
         tr, td, th { vertical-align: inherit; }
       Every `<td>` in a parsed document is therefore `middle`, and it read `baseline` here — the initial value,
       which is a real value and not an absent one. core/layout/table_height.c's `th_cell_align` reads the
       alignment of every cell in a row, and CSS 2.1 §17.5.3 Table height algorithms measures a row holding two
       or more BASELINE cells through its own four-step alignment procedure, which exceeds the maximum cell box
       height whenever those cells' baselines sit at different distances from their tops. So an ordinary
       multi-cell row was measured through a procedure a browser applies to no cell in it.
       EACH RULE IS THREE ROWS BECAUSE `vertical-align` IS A SHORTHAND IN THIS CASCADE. css-inline-3 §4.2
       "Transverse Box Alignment: the vertical-align property" defines it as
       `[ first | last] || <'alignment-baseline'> || <'baseline-shift'>`, so `middle` is §4.2.2's
       `alignment-baseline` with §4.2.1's `auto` source and §4.2.3's `0` shift beside it — the two terms the
       rule omits, which css-cascade-5 §3 "Shorthand Properties" assigns their initial values. The shift's zero
       carries its unit for the reason core/css/css_shorthand.c's `VERTICAL_ALIGN_INITIAL` states at length:
       css-values-4 §6 "Distance Units: the <length> type" makes `0` and `0px` two spellings of one value ("for
       zero lengths the unit identifier is optional"), and every reader of this table produces the second.
       THE `inherit` RULE'S THREE ROWS ARE LOAD-BEARING IN A WAY THE OTHER RULE'S TWO RESET ROWS ARE NOT, because
       css-cascade-5 §3 gives a CSS-wide keyword on a shorthand the same reach — "it sets all of its
       sub-properties to that keyword, including any that are reset-only sub-properties" — and the SHIFT is the
       longhand that carries a row's own alignment down to its cells. HTML §15.3.8's `tr[valign=top i]`
       presentational hint is `vertical-align: top`, which §4.2.3 puts in `baseline-shift`, and `th_cell_align`
       reads the shift BEFORE the alignment baseline; a cell whose shift did not inherit would answer
       `baseline` for a row the markup aligned to its top.
       `table > tr` is a row of UA_RULE. */
    /* The section's `thead, tbody, tfoot, tr { border-color: inherit; }`. */
    { "thead", "border-top-color", "inherit" }, { "thead", "border-right-color", "inherit" },
    { "thead", "border-bottom-color", "inherit" }, { "thead", "border-left-color", "inherit" },
    { "tbody", "border-top-color", "inherit" }, { "tbody", "border-right-color", "inherit" },
    { "tbody", "border-bottom-color", "inherit" }, { "tbody", "border-left-color", "inherit" },
    { "tfoot", "border-top-color", "inherit" }, { "tfoot", "border-right-color", "inherit" },
    { "tfoot", "border-bottom-color", "inherit" }, { "tfoot", "border-left-color", "inherit" },
    { "tr", "border-top-color", "inherit" }, { "tr", "border-right-color", "inherit" },
    { "tr", "border-bottom-color", "inherit" }, { "tr", "border-left-color", "inherit" },
    { "thead", "baseline-source", "auto" }, { "thead", "alignment-baseline", "middle" },
    { "thead", "baseline-shift", "0px" },
    { "tbody", "baseline-source", "auto" }, { "tbody", "alignment-baseline", "middle" },
    { "tbody", "baseline-shift", "0px" },
    { "tfoot", "baseline-source", "auto" }, { "tfoot", "alignment-baseline", "middle" },
    { "tfoot", "baseline-shift", "0px" },
    { "tr", "baseline-source", "inherit" }, { "tr", "alignment-baseline", "inherit" },
    { "tr", "baseline-shift", "inherit" },
    { "td", "baseline-source", "inherit" }, { "td", "alignment-baseline", "inherit" },
    { "td", "baseline-shift", "inherit" },
    { "th", "baseline-source", "inherit" }, { "th", "alignment-baseline", "inherit" },
    { "th", "baseline-shift", "inherit" },
    /* HTML §15.3.11 "The hr element" */
    { "hr", "color", "gray" },
    { "hr", "border-top-style", "inset" }, { "hr", "border-top-width", "1px" },
    { "hr", "border-right-style", "inset" }, { "hr", "border-right-width", "1px" },
    { "hr", "border-bottom-style", "inset" }, { "hr", "border-bottom-width", "1px" },
    { "hr", "border-left-style", "inset" }, { "hr", "border-left-width", "1px" },
    { "hr", "overflow-x", "hidden" },         { "hr", "overflow-y", "hidden" },
    { "hr", "margin-block-start", "0.5em" },  { "hr", "margin-block-end", "0.5em" },
    { "hr", "margin-inline-start", "auto" },  { "hr", "margin-inline-end", "auto" },
    /* HTML §15.3.10 Form controls, HTML §15.3.12 The fieldset and legend elements, and HTML §15.5's widget sections. An
       `<input>` is the single most measured element on the web and `input.clientWidth` was zero for every one
       of them. */
    { "input", "display", "inline-block" }, { "button", "display", "inline-block" },
    /* HTML §15.3.10 Form controls' type-selector declarations of the properties this engine computes:
       `input, button { line-height: initial }`, `input, select, textarea { text-align: initial }`, and the
       `select` and `button` members of its `box-sizing:
       border-box` and `text-align: center` rules. Its `input` rules with attribute selectors, and Chrome's
       rules over the four controls, are `cssd_ua_form_control`'s. The rules over `overflow-clip-margin` and
       `field-sizing` are not here: core/css/css_property_id.h computes neither. */
    { "input", "line-height", "initial" },     { "button", "line-height", "initial" },
    { "input", "text-align", "initial" },      { "select", "text-align", "initial" },
    { "textarea", "text-align", "initial" },   { "button", "text-align", "center" },
    { "input", "text-indent", "initial" },     { "select", "text-indent", "initial" },
    { "textarea", "text-indent", "initial" },  { "button", "text-indent", "initial" },
    { "select", "box-sizing", "border-box" },  { "button", "box-sizing", "border-box" },
    { "fieldset", "display", "block" },
    { "details", "display", "block" }, { "summary", "display", "block" },
    { "marquee", "display", "inline-block" },
    { "select", "display", "inline-block" }, { "textarea", "display", "inline-block" },
    { "option", "display", "block" }, { "optgroup", "display", "block" },
    { "optgroup", "font-weight", "bolder" },
    { "option", "font-weight", "normal" }, { "option", "white-space-collapse", "collapse" }, { "option", "text-wrap-mode", "nowrap" },
    { "option", "padding-inline-start", "2px" }, { "option", "padding-inline-end", "2px" },
    { "option", "padding-block-end", "1px" }, { "option", "min-block-size", "1.2em" },
    /* HTML §15.3.12 "The fieldset and legend elements"' MARGINS AND PADDINGS, transcribed verbatim from the
       two rules that section states over bare type selectors:
         fieldset {
           display: block;
           margin-inline: 2px;
           border: groove 2px ThreeDFace;
           padding-block: 0.35em 0.625em;
           padding-inline: 0.75em;
           min-inline-size: min-content;
         }

         legend {
           padding-inline: 2px;
         }
       `padding-block: 0.35em 0.625em` IS THE TWO-VALUE FORM AND IS THE ONLY ONE IN THIS TABLE, so it is the
       one expansion the rules above did not exercise: css-logical-1 §4.4 "Flow-Relative Padding: the
       padding-block-start, padding-block-end, padding-inline-start, padding-inline-end properties and
       padding-block and padding-inline shorthands" says "The first value represents the start edge style, and
       the second value represents the end edge style", so the two edges take DIFFERENT values and the
       one-value sentence the margins above quote does not apply to it.
       WHAT IS NOT COVERED — TWO THINGS, and neither is a transcription this table declined to make.
         THE BORDER, `groove 2px ThreeDFace`, is held out at BOTH ends: core/paint/display_list_raster.c
         DFAILs on a `groove` side exactly as it does on the `<hr>`'s `inset` above, and
         core/css/css_system_color.c carries no `ThreeDFace` row, so the colour has nowhere to resolve either.
         WHAT THE NEXT DIFF BUILDS: that rasterizer's named colour derivation, and the `ThreeDFace` keyword
         beside the system colours already there — one of the deprecated ones CSS Color Module Level 4 §6.2
         "System Colors" sends to its own Appendix A.
         §15.3.12'S OWN USED-VALUE RULE, which is a LAYOUT rule and not a sheet one: the section says of a
         fieldset's box that "The used value of the 'padding-top', 'padding-right', 'padding-bottom', and
         'padding-left' properties are expected to be zero", the padding being applied instead by the
         ANONYMOUS FIELDSET CONTENT BOX, which the same section makes inherit `padding-bottom`, `padding-left`,
         `padding-right` and `padding-top` from the fieldset element. SO THE COMPUTED VALUE IS THIS TABLE'S AND
         THE USED VALUE IS core/layout's, and the row below is the thing that box would read rather than a
         stand-in for it — which is why it lands here rather than waiting: with no anonymous box the padding
         insets the content from the fieldset's own border edge, which is the picture a browser draws through
         a box this engine does not build. WHAT THE NEXT DIFF BUILDS: that anonymous content box in
         core/layout, taking the fieldset's computed padding and leaving the fieldset's own used padding at
         zero, together with §15.3.12's rendered legend. HOW ITS ABSENCE WOULD SHOW:
         `getComputedStyle(fieldset).paddingTop` answers the declared length where a browser answers `0px`,
         because CSSOM §9 "Resolved Values" makes a padding's resolved value the USED one; and `clientWidth`
         measures the fieldset's own padding edge rather than the anonymous box's.
       `min-inline-size: min-content` IS NOT A MARGIN OR A PADDING and is outside this row block's subject; it
       is css-sizing-3 §3.2 "Sizing Values: the <length-percentage [0,∞]>, auto | none, stretch,
       min-content, max-content, and fit-content values"' `min-content`, and it lands with the intrinsic
       sizing the `dialog` rule above waits on. */
    { "fieldset", "margin-inline-start", "2px" },     { "fieldset", "margin-inline-end", "2px" },
    { "fieldset", "padding-block-start", "0.35em" },  { "fieldset", "padding-block-end", "0.625em" },
    { "fieldset", "padding-inline-start", "0.75em" }, { "fieldset", "padding-inline-end", "0.75em" },
    { "legend", "padding-inline-start", "2px" },      { "legend", "padding-inline-end", "2px" },
    /* HTML §15.3.4 "Phrasing content"'s decorations, slants, colours and shifts, with §15.3.3's `address`. Its
       `line-height: normal` for `sub` and `sup` is absent, as from Chrome 159.0.8154.112's sheet: in a 40px line both
       compute 40px there. `abbr[title]` is cssd_ua_abbreviation's. */
    { "address", "font-style", "italic" }, { "cite", "font-style", "italic" }, { "dfn", "font-style", "italic" },
    { "em", "font-style", "italic" },      { "i", "font-style", "italic" },    { "var", "font-style", "italic" },
    { "ins", "text-decoration-line", "underline" },    { "u", "text-decoration-line", "underline" },
    { "del", "text-decoration-line", "line-through" }, { "s", "text-decoration-line", "line-through" },
    { "strike", "text-decoration-line", "line-through" },
    { "mark", "background-color", "yellow" }, { "mark", "color", "black" },
    { "sub", "baseline-shift", "sub" },       { "sup", "baseline-shift", "super" },
    /* HTML §15.3.1's FIRST RULE, entire: `area, base, basefont, datalist, head, link, meta, noembed, noframes,
       param, rp, script, style, template, title { display: none }`. Seven of the fourteen used to be here and
       seven were not, which is not a smaller stylesheet — it is a `<datalist>` this engine says generates a
       box, and every CSSOM View §6 Extensions to the Element Interface geometry member and HTML's `being
       rendered` reading that answer. */
    { "area", "display", "none" },   { "base", "display", "none" },
    { "basefont", "display", "none" }, { "datalist", "display", "none" },
    { "head", "display", "none" },   { "link", "display", "none" },
    { "meta", "display", "none" },   { "noembed", "display", "none" },
    { "noframes", "display", "none" }, { "param", "display", "none" },
    { "rp", "display", "none" },     { "script", "display", "none" },
    { "style", "display", "none" },  { "template", "display", "none" },
    { "title", "display", "none" },
    /* HTML §15.3.1's LAST RULE, `@media (scripting) { noscript { display: none !important } }`. It is here as an
       ordinary row and not among the conditional rules below because its condition is not about the ELEMENT:
       core/css/media_query.c answers `scripting` with `enabled`, on the ground that this engine runs the
       page's scripts in the document's own realm, so the media query is true for every document this table can
       be asked about. Its `!important` is carried by cssd_ua_important_display — a `<noscript>` whose contents
       the parser took as TEXT because scripting is enabled is exactly the element an author rule must not be
       able to make visible. */
    { "noscript", "display", "none" },
    /* HTML §15.3.4 Phrasing content's THREE `font-size` RULES, which that section states as
         big { font-size: larger; }
         small { font-size: smaller; }
         sub, sup { line-height: normal; font-size: smaller; }
       and which are TYPE selectors, so unlike §15.3.6's they are rows. Each value is css-fonts-4 §2.5 (Font size:
       the font-size property)'s `<relative-size>`, whose arm core/css/css_computed_value.c already carries —
       `css_relative_size_px` off the PARENT's computed size, which is what makes `smaller` inside `smaller`
       compound the way a browser's does.
       WITHOUT THESE THREE `<big>`, `<small>`, `<sub>` AND `<sup>` WERE LAID AND PAINTED AT BODY SIZE, which is
       the same defect as the headings' and is visible in the same picture. */
    { "big", "font-size", "larger" },   { "small", "font-size", "smaller" },
    { "sub", "font-size", "smaller" },  { "sup", "font-size", "smaller" },
    /* HTML §15.3.4 Phrasing content's `b, strong { font-weight: bolder; }` and §15.3.8 Tables' `th { font-weight:
       bold; }`, read by core/fonts/font_matching.h's face selection. */
    { "b", "font-weight", "bolder" },   { "strong", "font-weight", "bolder" },
    { "th", "font-weight", "bold" },
    /* HTML §15.4.1 "Embedded content"'s `iframe { border: 2px inset; }` and `video { object-fit: contain; }`. */
    { "iframe", "border-top-width", "2px" },    { "iframe", "border-right-width", "2px" },
    { "iframe", "border-bottom-width", "2px" }, { "iframe", "border-left-width", "2px" },
    { "iframe", "border-top-style", "inset" },    { "iframe", "border-right-style", "inset" },
    { "iframe", "border-bottom-style", "inset" }, { "iframe", "border-left-style", "inset" },
    { "video", "object-fit", "contain" },
    /* Chrome 155's html.css, where HTML's rendering section states neither: `textarea { resize:
       -internal-textarea-auto }`, which Blink computes to `both` (Resize::ApplyValue), and `input, textarea,
       select, button { text-rendering: auto }`, which stops an inherited value at a form control. */
    { "textarea", "resize", "both" },
    { "input", "text-rendering", "auto" },    { "textarea", "text-rendering", "auto" },
    { "select", "text-rendering", "auto" },   { "button", "text-rendering", "auto" },
};

/* HTML §15.3.1's `hidden` RULES, which are ATTRIBUTE selectors and therefore outrank every type selector in the
   table above — so they are asked first, and they are asked HERE rather than by each component that wants to
   know whether an element generates a box. element_view.c walked the ancestor chain for the attribute itself,
   which is the same rule implemented a second time and implemented WRONG in two ways this one is not: it read
   `hidden="until-found"` (which HTML §15.3.1 makes `content-visibility: hidden`, a rendered element) as a removed
   box, and it ignored `embed[hidden]`; and being outside the cascade it could not be overridden by the author
   rule that outranks it, so a page's own `[hidden] { display: block }` did nothing.
     [hidden]:not([hidden=until-found i]):not(embed) { display: none }
     embed[hidden] { display: inline; height: 0; width: 0 } */
/* An attribute selector's `i` FLAG, over a raw attribute value: Selectors 4 §6.3's ASCII case-insensitive match.
   `want` is lowercase ASCII and NUL-terminated; `v`/`vlen` are the attribute's own bytes and are neither. It is
   a function because four of the rules above and below carry the flag and each hand-rolled copy is one more
   place `type=HIDDEN` can be read as a different value than `type=hidden`. */
static bool cssd_attr_is_ascii_ci(const lxb_char_t *v, size_t vlen, const char *want)
{
    size_t i, n = strlen(want);

    if (v == NULL || vlen != n) return false;
    for (i = 0; i < n; i++)
        if ((char)tolower((unsigned char)v[i]) != want[i]) return false;
    return true;
}

/* AN ATTRIBUTE SELECTOR'S `[attr]` IS A PRESENCE TEST, asked with `lxb_dom_element_has_attribute`, so
   `<div hidden>` and `<div hidden="">` match it alike. Where a rule needs the VALUE as well (the `i`-flagged
   `[hidden=until-found i]` below), the presence is asked first and the value is read second. */
/* Selectors 4's `:any-link`: HTML §4.16.3 "Pseudo-classes" says "All a elements that have an href attribute, and
   all area elements that have an href attribute, must match one of :link and :visited". HTML §15.3.4 "Phrasing
   content" styles them `:link { color: LinkText; }` and `:any-link { text-decoration: underline; }`.
   Named residual: no link matches `:visited`, so every one takes `:link`'s colour. The next diff answers
   `:visited` from the session's history as Chrome's privacy rules allow it to be read. Its absence shows as a
   link the person has followed painted LinkText rather than VisitedText. */
static bool cssd_ua_any_link(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen)
{
    if (lxb_dom_interface_node(el)->ns != LXB_NS_HTML) return false;
    if (!((taglen == 1 && tag[0] == 'a') || (taglen == 4 && memcmp(tag, "area", 4) == 0))) return false;
    return lxb_dom_element_has_attribute(el, (const lxb_char_t *)"href", 4);
}

/* HTML §15.3.4's `abbr[title], acronym[title] { text-decoration: dotted underline; }`. */
static bool cssd_ua_abbreviation(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen)
{
    return lxb_dom_interface_node(el)->ns == LXB_NS_HTML &&
           ((taglen == 4 && memcmp(tag, "abbr", 4) == 0) || (taglen == 7 && memcmp(tag, "acronym", 7) == 0)) &&
           lxb_dom_element_has_attribute(el, (const lxb_char_t *)"title", 5);
}

/* Whether `el`'s `attr` attribute is present and an ASCII case-insensitive match for `want`, as an `[attr=want i]`
   selector asks. */
static bool cssd_attr_eq_ci(lxb_dom_element_t *el, const char *attr, const char *want)
{
    size_t vlen = 0;
    const lxb_char_t *v;

    if (!lxb_dom_element_has_attribute(el, (const lxb_char_t *)attr, strlen(attr))) return false;
    v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)attr, strlen(attr), &vlen);
    return cssd_attr_is_ascii_ci(v, vlen, want);
}

static bool cssd_tag_in(const lxb_char_t *tag, size_t taglen, const char *const *names)
{
    for (; *names != NULL; names++)
        if (strlen(*names) == taglen && memcmp(*names, tag, taglen) == 0) return true;
    return false;
}

/* HTML §15.3.5 "Bidirectional text"'s `direction` rows, over Selectors 4's `:dir()`, which matches HTML §3.2.6's
   directionality of the element (core/html/directionality.h):
     [dir]:dir(ltr), bdi:dir(ltr), input[type=tel i]:dir(ltr) { direction: ltr; }
     [dir]:dir(rtl), bdi:dir(rtl) { direction: rtl; }
   NULL when no row matches. */
static const char *cssd_ua_direction(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen)
{
    bool has_dir = lxb_dom_element_has_attribute(el, (const lxb_char_t *)"dir", 3);
    bool bdi = taglen == 3 && memcmp(tag, "bdi", 3) == 0;
    bool tel = taglen == 5 && memcmp(tag, "input", 5) == 0 && cssd_attr_eq_ci(el, "type", "tel");
    int d;

    if (lxb_dom_interface_node(el)->ns != LXB_NS_HTML) return NULL;   /* the sheet's `@namespace` is HTML's */
    if (!has_dir && !bdi && !tel) return NULL;
    d = directionality_of(document_realm_of(lxb_dom_interface_node(el)), el);
    if (d == DIRECTION_RTL) return has_dir || bdi ? "rtl" : NULL;
    return "ltr";
}

/* HTML §15.3.5's `unicode-bidi` rows, NULL when none matches:
     address, blockquote, ..., bdi, output, [dir=ltr i], [dir=rtl i], [dir=auto i] { unicode-bidi: isolate; }
     bdo, bdo[dir] { unicode-bidi: isolate-override; }
     input[dir=auto i]:is([type=search i], [type=tel i], [type=url i], [type=email i]), textarea[dir=auto i],
     pre[dir=auto i] { unicode-bidi: plaintext; }
   and its prose: an `input` whose `dir` is in the auto state and whose type is in the Text state is "as if it had
   a user-agent-level style sheet rule setting the 'unicode-bidi' property to 'plaintext'". The later rule wins
   where two match, as in the sheet.
   Named residual: the section's rules for a document whose character encoding is ISO-8859-8 (visual Hebrew,
   `unicode-bidi: bidi-override` on every element) are not applied. The next diff reads the document's
   encoding here. Its absence shows as an ISO-8859-8 page's Hebrew laid out in logical rather than visual
   order. */
static const char *cssd_ua_unicode_bidi(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen)
{
    static const char *const ISOLATE[] = {
        "address", "blockquote", "center", "div", "figure", "figcaption", "footer", "form", "header", "hr",
        "legend", "listing", "main", "p", "plaintext", "pre", "summary", "xmp", "article", "aside",
        "h1", "h2", "h3", "h4", "h5", "h6", "hgroup", "nav", "search", "section", "table", "caption", "colgroup",
        "col", "thead", "tbody", "tfoot", "tr", "td", "th", "dir", "dd", "dl", "dt", "menu", "ol", "ul", "li",
        "bdi", "output", NULL,
    };
    bool dir_auto = cssd_attr_eq_ci(el, "dir", "auto");

    if (lxb_dom_interface_node(el)->ns != LXB_NS_HTML) return NULL;   /* the sheet's `@namespace` is HTML's */
    if (dir_auto) {
        HtmlInputState st = html_form_input_state(lxb_dom_interface_node(el));

        if (st == INPUT_STATE_TEXT || st == INPUT_STATE_SEARCH || st == INPUT_STATE_TEL || st == INPUT_STATE_URL ||
            st == INPUT_STATE_EMAIL)
            return "plaintext";
    }
    if (dir_auto && ((taglen == 8 && memcmp(tag, "textarea", 8) == 0) || (taglen == 3 && memcmp(tag, "pre", 3) == 0)))
        return "plaintext";
    if (taglen == 3 && memcmp(tag, "bdo", 3) == 0) return "isolate-override";
    if (cssd_tag_in(tag, taglen, ISOLATE) || cssd_attr_eq_ci(el, "dir", "ltr") || cssd_attr_eq_ci(el, "dir", "rtl") ||
        dir_auto)
        return "isolate";
    return NULL;
}

static const char *cssd_ua_hidden(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen)
{
    size_t vlen = 0;
    const lxb_char_t *v;

    if (!lxb_dom_element_has_attribute(el, (const lxb_char_t *)"hidden", 6)) return NULL;
    v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"hidden", 6, &vlen);
    if (taglen == 5 && memcmp(tag, "embed", 5) == 0) return "inline";
    /* `until-found` sets content-visibility, and the box stays. A bare `hidden` is "", not `until-found`. */
    if (cssd_attr_is_ascii_ci(v, vlen, "until-found")) return NULL;
    return "none";
}

/* THE OTHER UA RULES WHOSE SELECTOR IS AN ATTRIBUTE OR AN ELEMENT STATE AND WHOSE PROPERTY IS `display`, each
 * one a box an element HAS OR HAS NOT depending on a content attribute or a state, which is why none can be a
 * row of the type-name table above and why leaving them out is a box that should not exist:
 *
 *   HTML §15.3.1 Hidden elements: `input[type=hidden i] { display: none !important }`. Its IMPORTANCE is part of the
 *   rule and is reported, not dropped — CSS Cascade §6.3 puts an important user-agent declaration above every
 *   author declaration, which is the whole point of writing it that way: a page's own `input { display: block }`
 *   must not give a hidden input a box. Reported through `*important` for that reason and because the value is
 *   the same `none` the normal rules produce, so the flag is the only thing that carries the difference.
 *
 *   HTML §15.3.3 Flow content: `dialog:not([open]) { display: none }`, at NORMAL importance, which is why a page
 *   CAN show a closed dialog with its own rule and is a real difference from the line above.
 *
 *   HTML §15.3.3 Flow content: `[popover]:not(:popover-open):not(dialog[open]) { display: none }`, (0,3,1),
 *   and `dialog:popover-open { display: block }`, (0,1,1) and later in the sheet than `dialog:not([open])`.
 *   `:popover-open` is HTML §6.12's popover visibility state (core/html/popover.h's popover_open_matches). */
static const char *cssd_ua_display_conditional(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen,
                                               bool *important)
{
    size_t vlen = 0;
    const lxb_char_t *v;
    const char *hidden;

    /* css-cascade-5 §6.3's TOP BAND FIRST — "important user agent declarations" — because these three rules can all match one
       element and the order they are asked in IS the cascade between them. `<input type=hidden hidden>` matches
       this rule AND the `[hidden]` rule below, both with the value `none`, and only the IMPORTANCE tells them
       apart: asked the other way round the answer would be a normal declaration a page's own
       `input { display: block !important }` outranks. */
    if (taglen == 5 && memcmp(tag, "input", 5) == 0) {
        v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"type", 4, &vlen);
        if (cssd_attr_is_ascii_ci(v, vlen, "hidden")) { *important = true; return "none"; }
    }
    /* Then the NORMAL rules, in css-cascade-5 §6.1's Specificity order and then Order of Appearance, the criteria
       left once the band ties: the `[popover]` rule (0,3,1), `[hidden]:not([hidden=until-found i]):not(embed)`
       (0,2,1), and the two (0,1,1) `dialog` rules, of which `dialog:popover-open` comes later in the sheet. */
    if (lxb_dom_element_has_attribute(el, (const lxb_char_t *)"popover", 7) &&
        !popover_open_matches(lxb_dom_interface_node(el)) &&
        !(taglen == 6 && memcmp(tag, "dialog", 6) == 0 &&
          lxb_dom_element_has_attribute(el, (const lxb_char_t *)"open", 4)))
        return "none";
    hidden = cssd_ua_hidden(el, tag, taglen);
    if (hidden) return hidden;
    if (taglen == 6 && memcmp(tag, "dialog", 6) == 0 && popover_open_matches(lxb_dom_interface_node(el)))
        return "block";
    /* `dialog:not([open])` is a PRESENCE test and takes `has_attribute`, as `cssd_ua_hidden` does. */
    if (taglen == 6 && memcmp(tag, "dialog", 6) == 0 &&
        !lxb_dom_element_has_attribute(el, (const lxb_char_t *)"open", 4))
        return "none";
    return NULL;
}

/* HTML §15.3.10 Form controls' `input` rules whose selectors read the `type` attribute (Selectors 4 §6.3's `i`
   flag), each outranking the type rows by css-cascade-5 §6.1's Specificity:
     input:not([type=range i], [type=checkbox i], [type=radio i]) { overflow: clip !important; }
     input:is([type=reset i], [type=button i], [type=submit i]) { text-align: center; }
     input:is([type=radio i], [type=checkbox i], [type=reset i], [type=button i], [type=submit i],
       [type=color i], [type=search i]) { box-sizing: border-box; }
   and, in quirks mode, `input:not([type=image i]), textarea { box-sizing: border-box; }`.
   Then Chrome 155's html.css rules over the four controls, which HTML §15.5 leaves to the agent and a page
   observes through getComputedStyle (lane scratchpad paint10-chrome/fontlh-chrome155.txt, types-chrome155.txt):
   applied in Specificity then sheet order, a later declaration replacing an earlier one of its property.
   html.css's `meter` and `progress` rules come first: `appearance: auto`, `box-sizing: border-box`, inline-block,
   1em by 5em (meter) or 10em (progress) and `vertical-align: -0.2em` (paint12-chrome/meter-chrome155.txt).
   Named residual. Not covered: a meter's and a progress bar's parts (the bar and its value), which their
   shadow trees lay out and the theme paints. Next diff builds the parts' boxes and their theme painting.
   Absence shows as a meter or progress laid out at its size and painting nothing. */
typedef struct { const char *prop; const char *value; bool important; } CssdUaDecl;
#define CSSD_UA_FORM_MAX 64
typedef struct { CssdUaDecl d[CSSD_UA_FORM_MAX]; unsigned n; } CssdUaForm;

/* A padding side's flow-relative and physical longhands share one slot: every padding these rules declare sets
   all four sides together, so whichever spelling comes later wins in either writing mode. */
static const char *cssd_form_slot(const char *prop)
{
    static const char *const PAIR[][2] = {
        { "padding-block-start", "padding-top" }, { "padding-block-end", "padding-bottom" },
        { "padding-inline-start", "padding-left" }, { "padding-inline-end", "padding-right" },
    };
    unsigned i;

    for (i = 0; i < sizeof PAIR / sizeof PAIR[0]; i++)
        if (strcmp(prop, PAIR[i][0]) == 0 || strcmp(prop, PAIR[i][1]) == 0) return PAIR[i][0];
    return prop;
}

static void cssd_form_set(CssdUaForm *f, const char *prop, const char *value, bool important)
{
    const char *slot = cssd_form_slot(prop);
    unsigned i;

    for (i = 0; i < f->n && strcmp(cssd_form_slot(f->d[i].prop), slot) != 0; i++) {}
    DCHECK(i < CSSD_UA_FORM_MAX, "the form-control UA rules declared more properties than their table holds");
    if (i == f->n) f->n++;
    f->d[i] = (CssdUaDecl){ prop, value, important };
}

static void cssd_form_white_space(CssdUaForm *f, const char *collapse, const char *wrap)
{
    cssd_form_set(f, "white-space-collapse", collapse, false);
    cssd_form_set(f, "text-wrap-mode", wrap, false);
}

static void cssd_form_padding(CssdUaForm *f, const char *block, const char *inline_)
{
    cssd_form_set(f, "padding-block-start", block, false);
    cssd_form_set(f, "padding-block-end", block, false);
    cssd_form_set(f, "padding-inline-start", inline_, false);
    cssd_form_set(f, "padding-inline-end", inline_, false);
}

static void cssd_form_border(CssdUaForm *f, const char *width, const char *style, const char *color)
{
    static const char *const PROP[4][3] = {
        { "border-top-width", "border-top-style", "border-top-color" },
        { "border-right-width", "border-right-style", "border-right-color" },
        { "border-bottom-width", "border-bottom-style", "border-bottom-color" },
        { "border-left-width", "border-left-style", "border-left-color" },
    };
    unsigned i;

    for (i = 0; i < 4; i++) {
        if (width) cssd_form_set(f, PROP[i][0], width, false);
        if (style) cssd_form_set(f, PROP[i][1], style, false);
        if (color) cssd_form_set(f, PROP[i][2], color, false);
    }
}

static void cssd_form_margin(CssdUaForm *f, const char *t, const char *r, const char *b, const char *l)
{
    cssd_form_set(f, "margin-top", t, false);
    cssd_form_set(f, "margin-right", r, false);
    cssd_form_set(f, "margin-bottom", b, false);
    cssd_form_set(f, "margin-left", l, false);
}

/* `type` is one of the NULL-terminated keywords, ASCII case-insensitively. */
static bool cssd_type_in(const lxb_char_t *v, size_t vlen, const char *const *types)
{
    for (; *types != NULL; types++)
        if (cssd_attr_is_ascii_ci(v, vlen, *types)) return true;
    return false;
}

/* html.css's rules over an `option`, an `optgroup` and an `hr` of a list box, and the pseudo-class rules a type row of
   UA_DEFAULT has no column for, in Specificity then sheet order (Chrome for Testing 159.0.8154.112). `:hover` and
   `:active` match nothing here, and the `-internal-auto-base()` second values are `appearance: base-select`'s, which
   layout refuses by name. The inactive selection is LayoutTheme's #c8c8c8. */
static void cssd_ua_option(lxb_dom_element_t *el, bool option, bool optgroup, CssdUaForm *f)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el), *select = n->parent, *group = NULL;
    lxb_dom_node_t *doc = lxb_dom_interface_node(n->owner_document);
    JSContext *realm = document_active_realm_of(doc);
    bool list_box, own, in_select, in_group, kind = false, checked, focus;

    while (select != NULL && !html_select_is(select)) {
        if (group == NULL && html_optgroup_is(select)) group = select;
        select = select->parent;
    }
    list_box = select != NULL && !layout_theme_select_uses_menu_list(lxb_dom_interface_element(select));
    if (!option && !optgroup) {
        if (!list_box) return;
        cssd_form_border(f, NULL, "none", NULL);
        cssd_form_set(f, "margin-block-start", "0.5em", false);
        cssd_form_set(f, "margin-block-end", "0", false);
        return;
    }
    own = html_element_actually_disabled(realm, n, &kind);
    in_select = select != NULL && html_element_actually_disabled(realm, select, &kind);
    in_group = option && group != NULL && html_element_actually_disabled(realm, group, &kind);
    if (own || in_group || (option && in_select)) cssd_form_set(f, "color", "light-dark(GrayText, #aaa)", false);
    if (!list_box) return;
    cssd_form_set(f, "line-height", "initial", true);
    if (!option) return;
    if (group != NULL) cssd_form_set(f, "padding-inline-start", "20px", false);
    checked = selector_match_element_state(n, LXB_CSS_SELECTOR_PSEUDO_CLASS_CHECKED);
    if (!checked) return;
    focus = selector_match_element_state(select, LXB_CSS_SELECTOR_PSEUDO_CLASS_FOCUS);
    if (focus) {
        cssd_form_set(f, "background-color", own ? "#c8c8c8" : "SelectedItem", true);
        cssd_form_set(f, "color", "SelectedItemText", true);
        return;
    }
    cssd_form_set(f, "background-color", "light-dark(#cecece, #545454)", false);
    cssd_form_set(f, "color", in_select || own ? "light-dark(gray, #aaa)" : "light-dark(#101010, #FFFFFF)", false);
}

static void cssd_ua_form_control(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen, CssdUaForm *f)
{
    static const char *const SIZED[] = { "radio", "checkbox", "reset", "button", "submit", "color", "search", NULL };
    static const char *const BUTTONS[] = { "button", "submit", "reset", NULL };
    static const char *const BARE[] = { "hidden", "image", "file", NULL };
    static const char *const TICK[] = { "checkbox", "radio", NULL };
    static const char *const FIELDS[] = { "date", "datetime-local", "month", "time", "week", NULL };
    static const char *const PLAIN_DISABLED[] = { "checkbox", "file", "hidden", "image", "radio", "range", NULL };
    static const char *const FIELD_BORDER = "light-dark(#767676, #858585)";
    lxb_dom_node_t *node = lxb_dom_interface_node(el);
    bool input = taglen == 5 && memcmp(tag, "input", 5) == 0;
    bool button = taglen == 6 && memcmp(tag, "button", 6) == 0;
    bool select = taglen == 6 && memcmp(tag, "select", 6) == 0;
    bool textarea = taglen == 8 && memcmp(tag, "textarea", 8) == 0;
    bool meter = taglen == 5 && memcmp(tag, "meter", 5) == 0;
    bool progress = taglen == 8 && memcmp(tag, "progress", 8) == 0;
    bool quirks = node->owner_document->compat_mode == LXB_DOM_DOCUMENT_CMODE_QUIRKS;
    bool disabled = false, kind = false;
    size_t vlen = 0;
    const lxb_char_t *v = NULL;

    f->n = 0;
    if (node->ns == LXB_NS_HTML && (meter || progress)) {
        cssd_form_set(f, "appearance", "auto", false);
        cssd_form_set(f, "box-sizing", "border-box", false);
        cssd_form_set(f, "display", "inline-block", false);
        cssd_form_set(f, "block-size", "1em", false);
        cssd_form_set(f, "inline-size", meter ? "5em" : "10em", false);
        /* `vertical-align` is a shorthand here (css_shorthand.c); a <length> sets its `baseline-shift`. */
        cssd_form_set(f, "baseline-shift", "-0.2em", false);
        return;
    }
    if (node->ns == LXB_NS_HTML && (html_option_is(node) || html_optgroup_is(node) || lxb_html_tree_node_is(node, LXB_TAG_HR))) {
        cssd_ua_option(el, html_option_is(node), html_optgroup_is(node), f);
        return;
    }
    if (node->ns != LXB_NS_HTML || !(input || button || select || textarea)) return;
    if (input) v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"type", 4, &vlen);
    disabled = html_element_actually_disabled(
        document_active_realm_of(lxb_dom_interface_node(node->owner_document)), node, &kind);
    if (textarea && quirks) cssd_form_set(f, "box-sizing", "border-box", false);
    if (input && !cssd_attr_is_ascii_ci(v, vlen, "range") && !cssd_attr_is_ascii_ci(v, vlen, "checkbox") &&
        !cssd_attr_is_ascii_ci(v, vlen, "radio")) {
        cssd_form_set(f, "overflow-x", "clip", true);
        cssd_form_set(f, "overflow-y", "clip", true);
    }
    if (input && cssd_type_in(v, vlen, BUTTONS)) cssd_form_set(f, "text-align", "center", false);
    if (input && (cssd_type_in(v, vlen, SIZED) || (quirks && !cssd_attr_is_ascii_ci(v, vlen, "image"))))
        cssd_form_set(f, "box-sizing", "border-box", false);

    /* (0,0,1): `button`, `textarea`, `input` and `select` each declare `appearance: auto`. */
    cssd_form_set(f, "appearance", "auto", false);
    /* (0,0,1): `input, textarea, select, button`'s `font: -webkit-small-control` is LayoutThemeFontProvider's
       Arial at the default size less 2pt, 13.333333px, with every other `font` longhand reset. */
    cssd_form_set(f, "font-style", "normal", false);
    cssd_form_set(f, "font-weight", "normal", false);
    cssd_form_set(f, "font-stretch", "normal", false);
    cssd_form_set(f, "font-size", "13.333333px", false);
    cssd_form_set(f, "font-family", "Arial", false);
    cssd_form_set(f, "font-kerning", "auto", false);
    cssd_form_set(f, "font-variant-ligatures", "normal", false);
    cssd_form_set(f, "font-variant-caps", "normal", false);
    cssd_form_set(f, "font-variant-alternates", "normal", false);
    cssd_form_set(f, "font-variant-numeric", "normal", false);
    cssd_form_set(f, "font-variant-east-asian", "normal", false);
    cssd_form_set(f, "font-variant-position", "normal", false);
    cssd_form_set(f, "font-variant-emoji", "normal", false);
    cssd_form_set(f, "line-height", "normal", false);
    cssd_form_set(f, "letter-spacing", "normal", false);
    cssd_form_set(f, "word-spacing", "normal", false);
    cssd_form_set(f, "text-transform", "none", false);
    cssd_form_set(f, "text-shadow", "none", false);
    cssd_form_set(f, "color", "FieldText", false);
    cssd_form_set(f, "text-align", "start", false);
    if (textarea) {
        cssd_form_white_space(f, "preserve", "wrap");
        cssd_form_set(f, "overflow-wrap", "break-word", false);
        cssd_form_set(f, "font-family", "monospace", false);
        cssd_form_border(f, "1px", "solid", FIELD_BORDER);
        cssd_form_set(f, "background-color", "Field", false);
        cssd_form_padding(f, "2px", "2px");
    }
    if (input) {
        cssd_form_border(f, "2px", "inset", FIELD_BORDER);
        cssd_form_set(f, "background-color", "Field", false);
        cssd_form_padding(f, "1px", "2px");
    }
    if (button || (input && cssd_type_in(v, vlen, BUTTONS))) {
        if (input) cssd_form_white_space(f, "preserve", "nowrap");
        cssd_form_set(f, "box-sizing", "border-box", false);
        cssd_form_set(f, "text-align", "center", false);
        cssd_form_padding(f, "1px", "6px");
        cssd_form_border(f, "2px", "outset", "ButtonBorder");
        cssd_form_set(f, "background-color", "ButtonFace", false);
        cssd_form_set(f, "color", "ButtonText", false);
    }
    if (select) {
        cssd_form_set(f, "box-sizing", "border-box", false);
        cssd_form_white_space(f, "preserve", "nowrap");
        cssd_form_set(f, "background-color", "Field", false);
        cssd_form_border(f, "1px", "solid", FIELD_BORDER);
        cssd_form_set(f, "align-items", "center", false);
    }

    /* (0,1,1), in sheet order. */
    if (select && disabled) cssd_form_set(f, "opacity", "0.7", false);
    if (select && !layout_theme_select_uses_menu_list(el)) {
        static const char *const CORNER[] = { "border-top-left-radius", "border-top-right-radius",
                                              "border-bottom-right-radius", "border-bottom-left-radius" };
        unsigned i;

        for (i = 0; i < sizeof CORNER / sizeof CORNER[0]; i++) cssd_form_set(f, CORNER[i], "2px", false);
        cssd_form_set(f, "align-items", "flex-start", false);
        cssd_form_set(f, "overflow-x", "hidden", false);
        cssd_form_set(f, "overflow-y", "scroll", false);
        cssd_form_set(f, "alignment-baseline", "text-bottom", false);
        cssd_form_white_space(f, "collapse", "nowrap");
    } else if (select) {
        cssd_form_set(f, "background-color", "ButtonFace", false);
        cssd_form_set(f, "overflow-x", "clip", true);
        cssd_form_set(f, "overflow-y", "clip", true);
    }
    if (select && disabled) {
        cssd_form_border(f, NULL, NULL, "rgba(118, 118, 118, 0.3)");
        cssd_form_set(f, "color", "light-dark(GrayText, #aaa)", false);
    }
    if (input && cssd_type_in(v, vlen, BARE)) {
        cssd_form_set(f, "appearance", "none", false);
        cssd_form_padding(f, "initial", "initial");
        cssd_form_set(f, "background-color", "initial", false);
        cssd_form_border(f, "initial", "initial", "initial");
    }
    if (input && cssd_attr_is_ascii_ci(v, vlen, "file")) {
        cssd_form_set(f, "color", "inherit", false);
        cssd_form_set(f, "text-align", "start", true);
        cssd_form_white_space(f, "preserve", "nowrap");
        cssd_form_set(f, "text-overflow", "ellipsis", false);
    }
    if (input && cssd_type_in(v, vlen, TICK)) {
        cssd_form_padding(f, "initial", "initial");
        cssd_form_set(f, "background-color", "initial", false);
        cssd_form_border(f, "initial", "initial", "initial");
    }
    if (input && cssd_attr_is_ascii_ci(v, vlen, "checkbox")) cssd_form_margin(f, "3px", "3px", "3px", "4px");
    if (input && cssd_attr_is_ascii_ci(v, vlen, "radio")) cssd_form_margin(f, "3px", "3px", "0px", "5px");
    if (input && cssd_attr_is_ascii_ci(v, vlen, "range")) {
        cssd_form_padding(f, "initial", "initial");
        cssd_form_border(f, "initial", "initial", "initial");
        cssd_form_margin(f, "2px", "2px", "2px", "2px");
        cssd_form_set(f, "color", "light-dark(#101010, #ffffff)", false);
    }
    if (input && cssd_type_in(v, vlen, FIELDS)) {
        cssd_form_set(f, "font-family", "monospace", false);
        cssd_form_padding(f, "0", "0");
        cssd_form_set(f, "padding-inline-start", "1px", false);
    }
    if (button && disabled) {
        cssd_form_set(f, "background-color", "light-dark(rgba(239, 239, 239, 0.3), rgba(19, 1, 1, 0.3))", false);
        cssd_form_border(f, NULL, NULL, "light-dark(rgba(118, 118, 118, 0.3), rgba(195, 195, 195, 0.3))");
        cssd_form_set(f, "color", "light-dark(rgba(16, 16, 16, 0.3), rgba(255, 255, 255, 0.3))", false);
    }
    if ((input || textarea) && disabled) {
        cssd_form_set(f, "background-color", "light-dark(rgba(239, 239, 239, 0.3), rgba(59, 59, 59, 0.3))", false);
        cssd_form_set(f, "color", "light-dark(#545454, #aaaaaa)", false);
    }
    if (input && cssd_attr_is_ascii_ci(v, vlen, "color")) {
        cssd_form_set(f, "box-sizing", "border-box", false);
        cssd_form_set(f, "inline-size", "50px", false);
        cssd_form_set(f, "block-size", "27px", false);
        cssd_form_border(f, "1px", "solid", "ButtonBorder");
        cssd_form_padding(f, "1px", "2px");
        cssd_form_set(f, "background-color", "ButtonFace", false);
        cssd_form_set(f, "color", "ButtonText", false);
    }
    if ((input || textarea) && disabled) cssd_form_border(f, NULL, NULL, "rgba(118, 118, 118, 0.3)");

    /* (0,2,1), in sheet order. */
    if (input && disabled && cssd_type_in(v, vlen, PLAIN_DISABLED))
        cssd_form_set(f, "background-color", "initial", false);
    if (input && disabled && cssd_attr_is_ascii_ci(v, vlen, "range")) cssd_form_set(f, "color", "#c5c5c5", false);
    if (input && disabled && (cssd_type_in(v, vlen, BUTTONS) || cssd_attr_is_ascii_ci(v, vlen, "color"))) {
        cssd_form_set(f, "background-color", "light-dark(rgba(239, 239, 239, 0.3), rgba(19, 1, 1, 0.3))", false);
        cssd_form_border(f, NULL, NULL, "light-dark(rgba(118, 118, 118, 0.3), rgba(195, 195, 195, 0.3))");
        cssd_form_set(f, "color", "light-dark(rgba(16, 16, 16, 0.3), rgba(255, 255, 255, 0.3))", false);
    }
}

/* HTML §4.3.11.1 Heading levels & offsets' COMPUTED HEADING LEVEL, or 0 for an element that has none.
 * IT IS ONE FUNCTION BECAUSE THE SECTION IS ONE ALGORITHM AND §15.3.6 STATES TWO PROPERTIES OVER IT — the
 * font sizes and the block margins are two row sets keyed by the SAME level, and a second copy of this walk
 * beside the second table is the shape where one of them ends up reading `headingoffset` and the other not.
 * THE `9` HERE IS §4.3.11.1'S OWN LAST STEP and belongs to the algorithm rather than to either table: "If
 * level is greater than 9, then return 9". Each reader below asserts its own rows against it separately,
 * because a table added or shortened without the other moving is exactly the state this split makes
 * possible and the cap cannot see.
 *
 * HTML §4.3.11.1 Heading levels & offsets IS THE LEVEL, and it is not the digit in the tag name: "Increment
 * level by the result of getting an element's computed heading offset given element", where the offset is an
 * inclusive-ancestor walk accumulating `headingoffset` and stopping at `headingreset`. Selectors 5 §8 Heading
 * Structures says the same thing from the other side — "the heading level might be different from an element's
 * type selector. Thus, a selector h1:heading(3) matches any h1 tag which has an exposed heading level of 3" —
 * so a `{"h1", "font-size", "2.00em"}` ROW WOULD BE WRONG rather than narrow, answering `2.00em` for an `<h1>`
 * inside `<article headingoffset="1">` where the spec's own example says the level is 2. Selectors 5 has no
 * committed corpus here, so that citation is counted and never checked — see the census the audit prints.
 * THE WALK IS `css_parent_element` AND NOT A RAW PARENT because §4.3.11.1's own step is "If inclusiveAncestor's
 * parent is a shadow root, then set inclusiveAncestor to that shadow root's host and continue", which is
 * exactly what that entry does, and its next step — "Set inclusiveAncestor to inclusiveAncestor's parent
 * element" — is the NULL that entry answers for a Document parent.
 */
static unsigned cssd_ua_heading_level(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen)
{
    unsigned level, offset = 0;
    lxb_dom_element_t *anc;

    /* §4.3.11.1's first six steps, verbatim: "If element's local name is h1, then set level to 1" and so on to
       h6, then "Assert: level is not 0". An element the six do not name has NO heading level, which is also
       what makes Selectors 5 §8's non-functional `:heading` exactly these six elements.
       `0` IS THAT ANSWER AND IT CANNOT COLLIDE WITH A LEVEL, which is why the readers below test it rather
       than carrying a separate found flag: §4.3.11.1 seeds level from one of the six tag names and then only
       ADDS an offset to it, and its own next step is "Assert: level is not 0" — so every level this function
       can return is at least 1 and 0 is free to mean `this element has no heading level`. */
    if (taglen != 2 || tag[0] != 'h' || tag[1] < '1' || tag[1] > '6') return 0;
    level = (unsigned)(tag[1] - '1') + 1u;
    /* §4.3.11.1's GET AN ELEMENT'S COMPUTED HEADING OFFSET. The accumulator SATURATES at 9 rather than being
       carried wide, which is not a cap on the walk: §4.3.11.1's next step is "If level is greater than 9, then
       return 9", and level is at least 1, so every offset at or above 9 names the same row. Saturating is what
       makes the addition total over an attribute whose value the rules put no upper bound on — the authoring
       requirement of "between 0 and 8, inclusive" is a conformance rule for authors and not a parse limit. */
    for (anc = el; anc != NULL; anc = css_parent_element(anc)) {
        size_t vlen = 0;
        const lxb_char_t *v;
        HtmlInteger num;

        /* "If inclusiveAncestor is an HTML element and has a headingoffset attribute" — the namespace test is
           the algorithm's own and is honoured, which is a different question from the `@namespace` on the UA
           RULES that this layer does not honour (see the table's lead-in). */
        if (lxb_dom_interface_node(anc)->ns != LXB_NS_HTML) continue;
        /* The VALUE is what is wanted here and not the presence, so this is `get_attribute` deliberately. A
           bare `<article headingoffset>` has the attribute with no value, whose DOM value is the empty string,
           and HTML §2.3.4.2 Non-negative integers' rules return an ERROR for that — so HTML §4.3.11.1's next step,
           "If the result of parsing the value is not an error, then set nextOffset to that value", leaves
           nextOffset at 0. */
        v = lxb_dom_element_get_attribute(anc, (const lxb_char_t *)"headingoffset", 13, &vlen);
        if (v != NULL && html_parse_non_negative_integer((const char *)v, vlen, &num)) {
            if (num.overflow || num.value >= 9 || offset + (unsigned)num.value >= 9) offset = 9;
            else offset += (unsigned)num.value;
        }
        /* "If inclusiveAncestor is an HTML element and has a headingreset attribute, then return offset" — a
           boolean attribute, so PRESENCE and not a non-NULL value, for the reason `cssd_ua_hidden` states. */
        if (lxb_dom_element_has_attribute(anc, (const lxb_char_t *)"headingreset", 12)) break;
    }
    level += offset;
    /* HTML §4.3.11.1 Heading levels & offsets' own last step, "If level is greater than 9, then return 9". */
    if (level > 9) level = 9;
    return level;
}

/* THE CAP AND A ROW SET ARE TWO SEPARATE NINES AND THIS IS WHERE EACH PAIR IS HELD TOGETHER. The cap is
   HTML §4.3.11.1 Heading levels & offsets' and lives in `cssd_ua_heading_level` above; a row set is
   HTML §15.3.6 Sections and headings' and carries its own length. A row added or dropped without the other
   moving is a read past the end of that table, which is a state an edit can reach and the only one it can —
   an assert over the LEVEL alone could not fail, because the seed is one of six and the cap is right above
   the return. THE SPLIT MADE THIS ASSERT LOAD-BEARING TWICE RATHER THAN ONCE: two tables now key on one
   level and each can come apart from the cap on its own, so the check is at each reader and is not hoisted
   into the level function, which has no row set to check against. The emptiness half is the same invariant
   `cssd_ua_table_check` asserts of every row of the type table: an empty string is a value the cascade
   would carry, not an absent declaration. */
#define CSSD_UA_HEADING_ROW(level, table, section)                                                          \
    DCHECK((level) - 1u < sizeof(table) / sizeof((table)[0]) &&                                             \
               (table)[(level) - 1u] != NULL && (table)[(level) - 1u][0] != '\0',                           \
           "HTML §15.3.6 (Sections and headings)'s " section " row set and HTML §4.3.11.1 (Heading levels & "  \
           "offsets)'s level range have come apart — a computed heading level selected past the last row "   \
           "transcribed here, or selected one with no value in it")

/* HTML §15.3.6 "Sections and headings"' font-size rules, whose selector is `:heading(n)`: a level is an algorithm over the
   element alone, so it is asked here as `[hidden]` is and is no row of the type table. Its `margin-block` rules are the
   function below. */
static const char *cssd_ua_heading_font_size(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen)
{
    /* §15.3.6, transcribed in the spec's own spelling. The index is the LEVEL minus one, so the table is a
       total function over §4.3.11.1's whole range: levels 1-5 are that section's five single-level rules and
       6-9 are its `:heading(6, 7, 8, 9)` rule, which exists precisely because an offset can push a level past
       the six tag names. LEVEL 4's `1.00em` IS THE IDENTITY of the inherited value and is transcribed anyway:
       it is a rule of the section, and a hole where a rule is would have to be re-derived by the next reader
       from the fact that `1em` and inheritance agree — a fact about this property, not about this table. */
    static const char *const HEADING_FONT_SIZE[9] = {
        "2.00em", "1.50em", "1.17em", "1.00em", "0.83em", "0.67em", "0.67em", "0.67em", "0.67em"
    };
    unsigned level = cssd_ua_heading_level(el, tag, taglen);

    if (level == 0) return NULL;
    CSSD_UA_HEADING_ROW(level, HEADING_FONT_SIZE, "font-size");
    return HEADING_FONT_SIZE[level - 1];
}

/* HTML §15.3.6 Sections and headings' SIX MARGIN RULES, which that section states beside the font sizes in
 * the same six declarations and in the same `:heading(n)` selector:
 *     :heading(1) { margin-block: 0.67em; font-size: 2.00em; }
 *     :heading(2) { margin-block: 0.83em; font-size: 1.50em; }
 *     :heading(3) { margin-block: 1.00em; font-size: 1.17em; }
 *     :heading(4) { margin-block: 1.33em; font-size: 1.00em; }
 *     :heading(5) { margin-block: 1.67em; font-size: 0.83em; }
 *     :heading(6, 7, 8, 9) { font-size: 0.67em; margin-block: 2.33em; }
 * SO THEY ARE A FUNCTION AND NOT ROWS FOR THE REASON THE FONT SIZES ARE, and the reason is worth not
 * re-deriving: the selector is a pseudo-class, which a `{tag, prop}` key cannot express — and the LEVEL it
 * selects on is HTML §4.3.11.1's algorithm over the element alone, so no matcher is needed either. A
 * `{"h1", "margin-block-start", "0.67em"}` ROW WOULD BE WRONG rather than narrow for exactly the reason
 * stated at the font sizes: an `<h1>` inside `<article headingoffset="1">` has level 2 and takes `0.83em`.
 * EACH RULE IS TWO LONGHANDS, by css-logical-1 §4.2's own sentence — "If only one value is given, it applies
 * to both the start and end edges" — and the two edges of one level always carry the same value, which is
 * why ONE row per level answers both and the caller asks which edge it wants.
 *   `margin-block` AND NOT `margin-top` IS WHAT MAKES THIS READABLE AT ALL: css-logical-1 §4's pairing is
 *   applied by `cssom_cascaded_value`, so the value returned here for `margin-block-start` is what
 *   `margin-top`'s computed value is cascaded from and core/layout/block_flow.c's `used_value_px(el,
 *   "margin-top")` therefore reads it.
 * WITHOUT THESE SIX EVERY HEADING ON EVERY PAGE SAT FLUSH AGAINST THE PROSE ABOVE AND BELOW IT — the same
 * defect as the font sizes', in the same picture, and visible in it even after the sizes landed. */
static const char *cssd_ua_heading_margin_block(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen)
{
    static const char *const HEADING_MARGIN_BLOCK[9] = {
        "0.67em", "0.83em", "1.00em", "1.33em", "1.67em", "2.33em", "2.33em", "2.33em", "2.33em"
    };
    unsigned level = cssd_ua_heading_level(el, tag, taglen);

    if (level == 0) return NULL;
    CSSD_UA_HEADING_ROW(level, HEADING_MARGIN_BLOCK, "margin-block");
    return HEADING_MARGIN_BLOCK[level - 1];
}

/* HTML §15.3.3 Flow content's boxes of a dialog and of a popover, as Chrome 159.0.8154.112's html.css has them, in
   Specificity order: `dialog`, `[popover]`, `dialog:modal`. Added to `f` after the element's type rules.
     dialog { position: absolute; inset-inline: 0; margin: auto; border: solid; padding: 1em; ... }
     [popover] { position: fixed; inset: 0; margin: auto; border: solid; padding: 0.25em; overflow: auto; ... }
     dialog:modal { position: fixed; inset-block: 0; overflow: auto; max-width: calc(100% - 6px - 2em); ... }
   where the first two are `fit-content` by `fit-content` in CanvasText on Canvas.
   Named residual. Not covered: `::backdrop`, which has no box. Next diff builds: its box in the top layer, under its
   element's. Absence shows as: a modal dialog over a page that is not dimmed. */
static void cssd_ua_overlay(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen, CssdUaForm *f)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    bool dialog = taglen == 6 && memcmp(tag, "dialog", 6) == 0;
    bool popover = lxb_dom_element_has_attribute(el, (const lxb_char_t *)"popover", 7);

    if (n->ns != LXB_NS_HTML || !(dialog || popover)) return;
    cssd_form_set(f, "position", popover ? "fixed" : "absolute", false);
    cssd_form_set(f, "inset-inline-start", "0", false);
    cssd_form_set(f, "inset-inline-end", "0", false);
    if (popover) {
        cssd_form_set(f, "inset-block-start", "0", false);
        cssd_form_set(f, "inset-block-end", "0", false);
        cssd_form_set(f, "overflow-x", "auto", false);
        cssd_form_set(f, "overflow-y", "auto", false);
    }
    cssd_form_set(f, "width", "fit-content", false);
    cssd_form_set(f, "height", "fit-content", false);
    cssd_form_margin(f, "auto", "auto", "auto", "auto");
    cssd_form_border(f, "medium", "solid", "currentcolor");
    cssd_form_padding(f, popover ? "0.25em" : "1em", popover ? "0.25em" : "1em");
    cssd_form_set(f, "color", "CanvasText", false);
    cssd_form_set(f, "background-color", "Canvas", false);
    if (!dialog || !selector_match_element_state(n, LXB_CSS_SELECTOR_PSEUDO_CLASS_MODAL)) return;
    cssd_form_set(f, "position", "fixed", false);
    cssd_form_set(f, "inset-block-start", "0", false);
    cssd_form_set(f, "inset-block-end", "0", false);
    cssd_form_set(f, "overflow-x", "auto", false);
    cssd_form_set(f, "overflow-y", "auto", false);
    cssd_form_set(f, "max-width", "calc(100% - 6px - 2em)", false);
    cssd_form_set(f, "max-height", "calc(100% - 6px - 2em)", false);
    cssd_form_set(f, "user-select", "text", false);
    cssd_form_set(f, "visibility", "visible", false);
}

/* The UA sheet's rules whose selector is no single type, each with its declarations as longhands, collected through one rule
   set as an author sheet's are, for which a subject is written as a list of types and not as an `:is()` of them. They enter
   the cascade at the specificity that matched, above the type rows. */
#define UA_RULE_DECLS 3
#define UA_IN_LIST ":is(dir, dl, menu, ol, ul)"
#define UA_IN_ITEMS ":is(dir, menu, ol, ul)"
static const struct {
    const char *selector;
    bool quirks;   /* in quirks mode alone */
    struct { const char *prop, *value; } decl[UA_RULE_DECLS];
} UA_RULE[] = {
    /* HTML §15.3.7 Lists */
    { UA_IN_LIST " dir," UA_IN_LIST " dl," UA_IN_LIST " menu," UA_IN_LIST " ol," UA_IN_LIST " ul", false,
      { { "margin-block-start", "0" }, { "margin-block-end", "0" } } },
    { UA_IN_ITEMS " dir," UA_IN_ITEMS " menu," UA_IN_ITEMS " ul", false, { { "list-style-type", "circle" } } },
    { UA_IN_ITEMS " " UA_IN_ITEMS " dir," UA_IN_ITEMS " " UA_IN_ITEMS " menu," UA_IN_ITEMS " " UA_IN_ITEMS " ul", false,
      { { "list-style-type", "square" } } },
    /* HTML §15.3.8 Tables, whose `vertical-align: middle` is css-inline-3 §4.2's three longhands. */
    { "table > tr", false,
      { { "baseline-source", "auto" }, { "alignment-baseline", "middle" }, { "baseline-shift", "0px" } } },
    { "table", true, { { "font-weight", "initial" }, { "font-style", "initial" }, { "font-variant-caps", "initial" } } },
    { "table", true, { { "font-size", "initial" }, { "line-height", "initial" }, { "text-align", "initial" } } },
    { "table", true, { { "white-space-collapse", "initial" }, { "text-wrap-mode", "initial" } } },
    { "li", true, { { "list-style-position", "inside" } } },
    { "li dir,li menu,li ol,li ul", true, { { "list-style-position", "outside" } } },
    { UA_IN_ITEMS " dir," UA_IN_ITEMS " menu," UA_IN_ITEMS " ol," UA_IN_ITEMS " ul," UA_IN_ITEMS " li", true,
      { { "list-style-position", "unset" } } },
    /* HTML §15.5.5 The details and summary elements */
    { "details > summary:first-of-type", false,
      { { "display", "list-item" }, { "counter-increment", "list-item 0" }, { "list-style-position", "inside" } } },
    { "details > summary:first-of-type", false, { { "list-style-type", "disclosure-closed" } } },
    { "details[open] > summary:first-of-type", false, { { "list-style-type", "disclosure-open" } } },
    /* SVG 2 §6.8 "User agent style sheet", and `foreignObject` as Chrome 159 has it. */
    { "svg:not(:root), image, marker, pattern, symbol, foreignObject", false,
      { { "overflow-x", "hidden" }, { "overflow-y", "hidden" } } },
};

/* The rules' compiled selectors, by row, and their rule set; the agent's, read only. */
static SelectorList *g_ua_rule[sizeof UA_RULE / sizeof UA_RULE[0]];
static RuleSet *g_ua_rules;

static void cssd_ua_rules_init(void)
{
    g_ua_rules = rule_set_create();
    for (size_t i = 0; i < sizeof UA_RULE / sizeof UA_RULE[0]; i++) {
        g_ua_rule[i] = selector_list_compile(UA_RULE[i].selector);
        CHECK(g_ua_rule[i] != NULL, "a selector of the UA sheet does not parse");
        rule_set_add(g_ua_rules, (uint32_t)i, g_ua_rule[i]->list);
    }
    rule_set_seal(g_ua_rules);
}

static void cssd_ua_rules_free(void)
{
    rule_set_free(g_ua_rules);
    g_ua_rules = NULL;
    for (size_t i = 0; i < sizeof UA_RULE / sizeof UA_RULE[0]; i++) {
        if (g_ua_rule[i] != NULL && --g_ua_rule[i]->refs == 0) selector_list_destroy(NULL, g_ua_rule[i]);
        g_ua_rule[i] = NULL;
    }
}

/* UA_RULE's declarations on `el`, added from declaration order `k` on; the next order. */
static uint32_t cssd_ua_rules_collect(lxb_dom_element_t *el, CssCascadedStyle *s, uint32_t seq, uint32_t k)
{
    lxb_dom_node_t *node = lxb_dom_interface_node(el);
    const bool quirks = node->owner_document->compat_mode == LXB_DOM_DOCUMENT_CMODE_QUIRKS;
    ElementRuleCollector c;
    const RuleData *d;

    element_rule_collector_begin(&c, node, NULL);
    element_rule_collector_open(&c, g_ua_rules, 0);
    while ((d = element_rule_collector_next(&c)) != NULL) {
        const size_t i = d->rule;
        lxb_css_selector_specificity_t spec = 0;

        if ((UA_RULE[i].quirks && !quirks) || !selector_match_node(node, NULL, d->selector, &spec, NULL)) continue;
        DCHECK(spec > 0, "a UA rule matched at specificity 0, where a type row's declaration of the property ties it");
        for (size_t j = 0; j < UA_RULE_DECLS && UA_RULE[i].decl[j].prop != NULL; j++)
            css_cascaded_style_add_held(s, UA_RULE[i].decl[j].prop, CSS_ORIGIN_UA, false, false, NULL, spec, seq, k++,
                                        UA_RULE[i].decl[j].value);
    }
    element_rule_collector_end(&c);
    return k;
}

/* Every UA declaration on `el`, added to `s` at Order of Appearance position `seq` with its css-cascade-5
   §6.3 importance; each property is declared once. Three rules are functions of the element and are asked
   ahead of the type table for the properties they set, which is css-cascade-5 §6.1's Specificity order
   between an attribute or `:heading(n)` rule and a type rule: HTML §15.3.1's attribute-conditional `display`
   rules (two of them `!important`, the top band of §6.3's list), and §15.3.6's `:heading(n)` font sizes and
   block margins, one value for both block edges by css-logical-1 §4.2's "If only one value is given, it
   applies to both the start and end edges". An element the table gives no `display` is `display: inline`,
   the UA sheet's own default. HTML §15.3.1's `noscript` rule is `!important` inside `@media (scripting)`,
   which a `{tag, prop, value}` row has no column for. */
/* css-transforms-1 §4 "The transform-origin Property": "For SVG elements without associated CSS layout box the
   initial used value is 0 0 as if the user agent style sheet contained:" `*:not(svg), *:not(foreignObject) > svg
   { transform-origin: 0 0; }`, whose type selectors are the SVG namespace's. So every SVG element but an `svg`,
   and an `svg` whose parent is an SVG element other than `foreignObject`. */
static const char *cssd_ua_svg_transform_origin(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen)
{
    /* The DOM parent: this is a selector match, and css-shadow-1 §4.1 says "Selectors operates on the DOM tree
       as the host language presents it". */
    lxb_dom_node_t *n = lxb_dom_interface_node(el), *p = n->parent;
    size_t plen = 0;
    const lxb_char_t *ptag;

    if (n->ns != LXB_NS_SVG) return NULL;
    if (!(taglen == 3 && memcmp(tag, "svg", 3) == 0)) return "0 0";
    if (p == NULL || p->type != LXB_DOM_NODE_TYPE_ELEMENT || p->ns != LXB_NS_SVG) return NULL;
    ptag = lxb_dom_element_local_name(lxb_dom_interface_element(p), &plen);
    return plen == 13 && memcmp(ptag, "foreignObject", 13) == 0 ? NULL : "0 0";
}

/* The `cursor` of Chrome 159.0.8154.112's own sheet, by getComputedStyle: a link's, and the controls'; NULL for no rule. */
static const char *cssd_ua_cursor(lxb_dom_element_t *el, const lxb_char_t *tag, size_t taglen)
{
    lxb_dom_node_t *node = lxb_dom_interface_node(el);
    bool text = false, kind;

    if (node->ns != LXB_NS_HTML) return NULL;
    if (cssd_ua_any_link(el, tag, taglen)) return "pointer";
    switch (node->local_name) {
    case LXB_TAG_TEXTAREA:
        text = true;
        break;
    case LXB_TAG_BUTTON:
    case LXB_TAG_SELECT:
    case LXB_TAG_LABEL:
        return "default";
    case LXB_TAG_INPUT:
        switch (html_form_input_state(node)) {
        case INPUT_STATE_IMAGE:
            return "pointer";
        case INPUT_STATE_TEXT:
        case INPUT_STATE_SEARCH:
        case INPUT_STATE_TEL:
        case INPUT_STATE_URL:
        case INPUT_STATE_EMAIL:
        case INPUT_STATE_PASSWORD:
        case INPUT_STATE_NUMBER:
            text = true;
            break;
        default:
            break;
        }
        break;
    default:
        return NULL;
    }
    return text && !html_element_actually_disabled(document_active_realm_of(lxb_dom_interface_node(node->owner_document)),
                                                   node, &kind) ? "text" : "default";
}

static void cssd_ua_collect(lxb_dom_element_t *el, CssCascadedStyle *s, uint32_t seq)
{
    size_t n = 0;
    const lxb_char_t *tag = lxb_dom_element_local_name(el, &n);
    const lxb_dom_node_t *document = lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document);
    const char *display, *font_size, *margin_block, *svg_origin, *direction, *unicode_bidi, *cursor;
    bool display_important = false, table_display = false;
    CssdUaForm form;
    uint32_t k = 0;
    unsigned i, j, nform;

    if (!tag) return;
    cssd_ua_form_control(el, tag, n, &form);
    cssd_ua_overlay(el, tag, n, &form);
    nform = form.n;
    display = cssd_ua_display_conditional(el, tag, n, &display_important);
    DCHECK(display != NULL || !display_important,
           "an attribute-conditional UA rule reported IMPORTANCE and no value — the flag is written only beside "
           "the declaration it belongs to, so one without the other is a rule that set it and then fell through");
    font_size = cssd_ua_heading_font_size(el, tag, n);
    margin_block = cssd_ua_heading_margin_block(el, tag, n);
    for (i = 0; i < sizeof(UA_DEFAULT) / sizeof(UA_DEFAULT[0]); i++) {
        const char *prop = UA_DEFAULT[i].prop;
        bool is_display;

        if (strlen(UA_DEFAULT[i].tag) != n || memcmp(UA_DEFAULT[i].tag, tag, n) != 0) continue;
        is_display = strcmp(prop, "display") == 0;
        if (is_display && display != NULL) continue;
        if (font_size != NULL && strcmp(prop, "font-size") == 0) continue;
        if (margin_block != NULL && (strcmp(prop, "margin-block-start") == 0 || strcmp(prop, "margin-block-end") == 0))
            continue;
        for (j = 0; j < nform && strcmp(cssd_form_slot(prop), cssd_form_slot(form.d[j].prop)) != 0; j++) {}
        if (j < nform) continue;
        table_display = table_display || is_display;
        css_cascaded_style_add_held(s, prop, CSS_ORIGIN_UA,
                                    is_display && strcmp(UA_DEFAULT[i].tag, "noscript") == 0, false, NULL, 0, seq,
                                    k++, UA_DEFAULT[i].value);
    }
    k = cssd_ua_rules_collect(el, s, seq, k);
    /* Blink's svg.css: `text, foreignObject { display: block }` and `text { white-space: nowrap }`. */
    if (lxb_dom_interface_node(el)->ns == LXB_NS_SVG) {
        const bool text = n == 4 && memcmp(tag, "text", 4) == 0;

        if (text || (n == 13 && memcmp(tag, "foreignObject", 13) == 0)) {
            css_cascaded_style_add_held(s, "display", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++, "block");
            table_display = true;
        }
        if (text) {
            css_cascaded_style_add_held(s, "white-space-collapse", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++, "collapse");
            css_cascaded_style_add_held(s, "text-wrap-mode", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++, "nowrap");
        }
    }
    /* The values below are the static tables' too. */
    /* The initial `inline` is declared only where no UA rule declares `display`: the table, the conditional
       rules, or the form-control rules (meter and progress, which have no table row). */
    for (j = 0; j < nform && strcmp(form.d[j].prop, "display") != 0; j++) {}
    if (display != NULL)
        css_cascaded_style_add_held(s, "display", CSS_ORIGIN_UA, display_important, false, NULL, 0, seq, k++,
                                    display);
    else if (!table_display && j == nform)
        css_cascaded_style_add_held(s, "display", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++, "inline");
    if (font_size != NULL) {
        css_cascaded_style_add_held(s, "font-size", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++, font_size);
        /* §15.3.6's `:heading { font-weight: bold; }`: the elements with a heading level are its matches. */
        css_cascaded_style_add_held(s, "font-weight", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++, "bold");
    }
    if (margin_block != NULL) {
        css_cascaded_style_add_held(s, "margin-block-start", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++,
                                    margin_block);
        css_cascaded_style_add_held(s, "margin-block-end", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++,
                                    margin_block);
    }
    /* A conditional `display` is an attribute-selector rule (`[hidden]`), more specific than the form rules'
       type selectors (`meter`, `progress`), so it wins and the form's `display` is not declared beside it. */
    for (j = 0; j < nform; j++)
        if (display == NULL || strcmp(form.d[j].prop, "display") != 0)
            css_cascaded_style_add_held(s, form.d[j].prop, CSS_ORIGIN_UA, form.d[j].important, false, NULL, 0, seq,
                                        k++, form.d[j].value);
    direction = cssd_ua_direction(el, tag, n);
    if (direction != NULL)
        css_cascaded_style_add_held(s, "direction", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++, direction);
    unicode_bidi = cssd_ua_unicode_bidi(el, tag, n);
    if (unicode_bidi != NULL)
        css_cascaded_style_add_held(s, "unicode-bidi", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++,
                                    unicode_bidi);
    /* HTML §15.3.8's quirks rule `table { color: initial; }` as Chrome 159.0.8154.112 computes it: the page's `text`. */
    if (n == 5 && memcmp(tag, "table", 5) == 0 && lxb_dom_interface_node(el)->ns == LXB_NS_HTML &&
        lxb_dom_interface_node(el)->owner_document->compat_mode == LXB_DOM_DOCUMENT_CMODE_QUIRKS) {
        char text[HTML_LEGACY_COLOR_MAX];
        const bool own = css_flow_hints_page_color(document, "text", text);

        css_cascaded_style_add(s, "color", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++, own ? text : "initial");
    }
    if (cssd_ua_any_link(el, tag, n)) {
        char link[HTML_LEGACY_COLOR_MAX];
        const bool own = css_flow_hints_page_color(document, "link", link);

        css_cascaded_style_add(s, "color", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++, own ? link : "LinkText");
        css_cascaded_style_add_held(s, "text-decoration-line", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++,
                                    "underline");
    }
    if (cssd_ua_abbreviation(el, tag, n)) {
        css_cascaded_style_add_held(s, "text-decoration-line", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++,
                                    "underline");
        css_cascaded_style_add_held(s, "text-decoration-style", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++,
                                    "dotted");
    }
    cursor = cssd_ua_cursor(el, tag, n);
    if (cursor != NULL) css_cascaded_style_add_held(s, "cursor", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++, cursor);
    svg_origin = cssd_ua_svg_transform_origin(el, tag, n);
    if (svg_origin != NULL)
        css_cascaded_style_add_held(s, "transform-origin", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++,
                                    svg_origin);
    /* Chrome 155's html.css `:focus-visible { outline: auto 1px -webkit-focus-ring-color }`, the focus indication
       HTML §15 leaves to the user agent (measured: a focused button, input and link compute `rgb(16, 16, 16)
       auto 1px`, css23-chrome/ol2-chrome155.txt, lane scratchpad). */
    if (selector_match_element_state(lxb_dom_interface_node(el), LXB_CSS_SELECTOR_PSEUDO_CLASS_FOCUS_VISIBLE)) {
        css_cascaded_style_add_held(s, "outline-style", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++, "auto");
        css_cascaded_style_add_held(s, "outline-width", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++, "1px");
        css_cascaded_style_add_held(s, "outline-color", CSS_ORIGIN_UA, false, false, NULL, 0, seq, k++,
                                    "-webkit-focus-ring-color");
    }
}

/* THE TABLE'S OWN INVARIANT, asserted once per instance beside the shorthand table's. ONE `{tag, prop}` PAIR
   HAS ONE ROW: the collector above declares every row, so a second row for a pair is a second UA declaration
   of one property with no order between the two, and which won would depend on where in the file somebody
   added it. Every value is non-empty because an empty string is a value the cascade would carry, not an absent
   declaration. */
static void cssd_ua_table_check(void)
{
#if APICLIENT_DEV
    unsigned i, j;

    for (i = 0; i < sizeof(UA_DEFAULT) / sizeof(UA_DEFAULT[0]); i++) {
        DCHECK(UA_DEFAULT[i].tag != NULL && UA_DEFAULT[i].tag[0] != '\0' &&
                   UA_DEFAULT[i].prop != NULL && UA_DEFAULT[i].prop[0] != '\0' &&
                   UA_DEFAULT[i].value != NULL && UA_DEFAULT[i].value[0] != '\0',
               "a row of the UA default stylesheet has an empty tag, property or value — a row is a whole "
               "declaration from HTML's rendering section and an empty half of one is a rule nobody wrote");
        for (j = 0; j < i; j++)
            DCHECK(strcmp(UA_DEFAULT[i].tag, UA_DEFAULT[j].tag) != 0 ||
                       strcmp(UA_DEFAULT[i].prop, UA_DEFAULT[j].prop) != 0,
                   "the UA default stylesheet declares one property TWICE for one element name. The lookup "
                   "stops at the first row, so the second is a declaration that can never win and never be "
                   "reported — which is the shape a transcription error from HTML's rendering section takes "
                   "when two of its sections name the same element");
    }
#endif
}

/* THE INITIAL VALUES LEXBOR'S REGISTRY DOES NOT CARRY. An initial value is a fact about the PROPERTY, stated
   on its own `Initial:` line, and it exists whether or not the vendored parser has a generated entry for it —
   so a property lexbor does not know still has one, and answering NULL for it is not "undeclared", it is a
   cascade that stopped a layer early. Lexbor carries no `border-*-width` longhand, so the four below have no
   entry: they are `medium` (css-backgrounds-3 §3.3). The registry is still asked FIRST for every property, and a name here that lexbor DOES
   carry would be one fact with two sources — asserted below rather than assumed. */
static const struct { const char *name; const char *initial; } CSSD_INITIAL_UNREGISTERED[] = {
    { "border-top-width", "medium" }, { "border-right-width", "medium" },
    { "border-bottom-width", "medium" }, { "border-left-width", "medium" },
    /* css-logical-1 §4.5's and §4.6's, "Initial: Same as" the physical ones'. */
    { "border-block-start-width", "medium" }, { "border-block-end-width", "medium" },
    { "border-inline-start-width", "medium" }, { "border-inline-end-width", "medium" },
    { "border-block-start-style", "none" }, { "border-block-end-style", "none" },
    { "border-inline-start-style", "none" }, { "border-inline-end-style", "none" },
    { "border-block-start-color", "currentcolor" }, { "border-block-end-color", "currentcolor" },
    { "border-inline-start-color", "currentcolor" }, { "border-inline-end-color", "currentcolor" },
    { "border-start-start-radius", "0px" }, { "border-start-end-radius", "0px" },
    { "border-end-start-radius", "0px" }, { "border-end-end-radius", "0px" },
    /* css-fonts-4 §2.7 "Shorthand font property: the font property" resets these to their `Initial:` lines before
       a `font` declaration sets anything; lexbor's registry carries none of the five.
         css-fonts-4 §2.6  Relative sizing: the font-size-adjust property                    -> none
         css-fonts-4 §6.12 Low-level font feature settings control: the font-feature-settings property -> normal
         css-fonts-4 §6.13 Font language override: the font-language-override property       -> normal
         css-fonts-4 §8.1  Optical sizing control: the font-optical-sizing property          -> auto
         css-fonts-4 §8.2  Low-level font variation settings control: the font-variation-settings property -> normal */
    { "font-feature-settings", "normal" },
    { "font-language-override", "normal" }, { "font-optical-sizing", "auto" },
    { "font-size-adjust", "none" }, { "font-variation-settings", "normal" },
    /* css-transforms-1 §3 "The transform Property" (css-transforms-1 §4 in the CR — the module renumbered when its ED dropped
       the number off "Terminology"), whose `Initial:` line is `none`. THE ROW IS WHAT MAKES "NO TRANSFORM" A
       COMPUTED VALUE RATHER THAN A SILENCE, and the difference is not pedantic: lexbor's registry carries no
       `transform` entry, so with no row here css-cascade-5 §7.1 had no initial value to fall to and the cascade answered
       NULL for every element on every page — which is not `none`, and which is why every consumer that asked
       "is this element transformed" got an answer it could not read. A DECLARED transform does reach the
       cascade already (lexbor turns a property it has no id for into a `__CUSTOM` declaration carrying the
       real name and the raw value), so this row completes the pair rather than standing in for it: declared
       values come through the cascade and undeclared ones come through here. */
    { "transform", "none" },
    /* css-contain-2 §2 "Strong Containment: the contain property", whose `Initial:` line is `none`; lexbor's
       registry carries no `contain` entry, so this row is its §7.1 initial value. */
    { "contain", "none" },
    /* CSS Conditional 5 §5.1 and §5.2, `Initial: normal` and `Initial: none`; lexbor's registry carries neither. */
    { "container-type", "normal" }, { "container-name", "none" },
    /* css-will-change-1 §2 "Hinting at Future Behavior: the will-change property", `Initial: auto`; lexbor's
       registry carries no `will-change` entry. */
    { "will-change", "auto" },
    /* css-transforms-1 §5 "Transform reference box: the transform-box property", `Initial: view-box`; lexbor's
       registry carries no `transform-box` entry. */
    { "transform-box", "view-box" },
    /* css-transforms-1 §4 "The transform-origin Property", `Initial: 50% 50%`; lexbor's registry carries no
       `transform-origin` entry. */
    { "transform-origin", "50% 50%" },
    /* css-transforms-2 §5 "Individual Transform Properties: the translate, scale, and rotate properties", each
       `Initial: none`; lexbor's registry carries none of the three. */
    { "translate", "none" }, { "rotate", "none" }, { "scale", "none" },
    /* css-transforms-2 §8 "The perspective Property", `Initial: none`; lexbor's registry carries no
       `perspective` entry. */
    { "perspective", "none" },
    /* css-transforms-2 §7 "The transform-style Property", `Initial: flat`; lexbor's registry carries none. */
    { "transform-style", "flat" },
    /* filter-effects-1 §5 "Graphic filters: the filter property" and filter-effects-2 §2 "Backdrop filters: the
       backdrop-filter property", each `Initial: none`; lexbor's registry carries neither. */
    { "filter", "none" }, { "backdrop-filter", "none" },
    /* css-masking-1 §5.1 "Clipping Shape: the clip-path property", `Initial: none`; lexbor's registry has none. */
    { "clip-path", "none" },
    /* css-masking-1 "Appendix A: The deprecated clip property", `Initial: auto`; lexbor's registry has none. */
    { "clip", "auto" },
    /* css-ui-4 §5.1.1 "Styling the Cursor: the cursor property", `Initial: auto`; lexbor's registry has none. */
    { "cursor", "auto" },
    /* css-ui-4 §6.1 "Controlling content selection", `Initial: auto`; lexbor's registry has none. */
    { "user-select", "auto" },
    /* css-size-adjust-1 §3 "Size adjustment control", `Initial: auto`; lexbor's registry has none. */
    { "text-size-adjust", "auto" },
    /* css-sizing-4 §4.1 "Preferred Aspect Ratios: the aspect-ratio property", `Initial: auto`; lexbor's registry
       has none. */
    { "aspect-ratio", "auto" },
    /* Pointer Events 4 §7.1 "The touch-action CSS property", `Initial: auto`; lexbor's registry has none. */
    { "touch-action", "auto" },
    /* css-scrollbars-1 §2's scrollbar-color and css-overflow-3 §5.2's scrollbar-gutter, each `Initial: auto`; lexbor's registry
       has neither. */
    { "scrollbar-color", "auto" }, { "scrollbar-gutter", "auto" },
    /* css-overscroll-1 §4.3 and §4.4, each `Initial: auto`; lexbor's registry has none. */
    { "overscroll-behavior-x", "auto" }, { "overscroll-behavior-y", "auto" },
    { "overscroll-behavior-inline", "auto" }, { "overscroll-behavior-block", "auto" },
    /* css-viewport-1 §4 "The zoom property", `Initial: 1`; lexbor's registry has none. */
    { "zoom", "1" },
    /* SVG 2 §11.10.1.1 "Text alignment, the ‘text-anchor’ property", `Initial: start`; lexbor's registry has none. */
    { "text-anchor", "start" },
    /* css-images-3 §4.6 "Positioning Objects: the object-position property", `Initial: 50% 50%`; lexbor's registry has
       none. */
    { "object-position", "50% 50%" },
    /* css-scroll-snap-1 §5.1 "Scroll Snapping Area: the scroll-margin property", `Initial: 0`, and
       css-scroll-snap-1 §4.2 "Scroll Snapport: the scroll-padding property", `Initial: auto`; lexbor's registry has neither. */
    { "scroll-margin-top", "0px" }, { "scroll-margin-right", "0px" },
    { "scroll-margin-bottom", "0px" }, { "scroll-margin-left", "0px" },
    { "scroll-margin-block-start", "0px" }, { "scroll-margin-block-end", "0px" },
    { "scroll-margin-inline-start", "0px" }, { "scroll-margin-inline-end", "0px" },
    { "scroll-padding-top", "auto" }, { "scroll-padding-right", "auto" },
    { "scroll-padding-bottom", "auto" }, { "scroll-padding-left", "auto" },
    { "scroll-padding-block-start", "auto" }, { "scroll-padding-block-end", "auto" },
    { "scroll-padding-inline-start", "auto" }, { "scroll-padding-inline-end", "auto" },
    /* css-backgrounds-3 §6.1 "Drop Shadows: the box-shadow property" and css-text-decor-4 §4 "Text Shadows: the
       text-shadow property", each `Initial: none`; lexbor's registry carries neither. */
    { "box-shadow", "none" }, { "text-shadow", "none" },
    /* CSS 2.1 §17.6.1 The separated borders model gives `border-spacing` `0`, a length whose unit css-values-4
       §6 "Distance Units: the <length> type" makes optional ("For zero lengths the unit identifier is
       optional"); core/css/css_computed_value.h's entry turns it into the two absolute lengths §17.6.1's
       `Computed value:` line asks for. Lexbor's registry carries no `border-spacing`. */
    { "border-spacing", "0" },
    /* css-lists-3 §3.3 "Image Markers: the list-style-image property", whose `Initial:` line is `none`. Lexbor's
       registry does not carry it (§3.4's and §3.5's longhands are registry rows), so this row is css-cascade-5
       §7.1 "Initial Values"' answer and the base case of §7.2 "Inheritance" (`Inherited: yes`;
       core/css/css_defaulting.c carries the name). core/css/css_shorthand.c owns its `Value:` grammar, and
       core/layout/list_marker.h reads it for css-lists-3 §3.2 "Generating Marker Contents". */
    { "list-style-image", "none" },
    /* css-grid-1 §7.2, §7.3, §7.6 and §7.7's `Initial:` lines: `none` for the three template longhands, `auto`
       for the two implicit track sizes and `row` for the flow. Lexbor's registry carries none of the six;
       core/css/css_grid_template.h owns their grammars and the two shorthands that set them. */
    { "grid-template-rows", "none" }, { "grid-template-columns", "none" }, { "grid-template-areas", "none" },
    { "grid-auto-rows", "auto" }, { "grid-auto-columns", "auto" }, { "grid-auto-flow", "row" },
    /* css-grid-1 §8.3's `Initial:` line, `auto`, for the four line-based placement longhands; lexbor's registry
       carries none, and core/css/css_grid_placement.h owns their grammar and §8.4's shorthands. */
    { "grid-row-start", "auto" }, { "grid-column-start", "auto" }, { "grid-row-end", "auto" },
    { "grid-column-end", "auto" },
};

/* THE UNREGISTERED-INITIAL TABLE'S OWN INVARIANT, asserted once per instance beside the UA stylesheet's and
   for two reasons where that table has one.
   ONE PROPERTY HAS ONE ROW, which is `cssd_ua_table_check`'s reason unchanged: `cssom_initial_value` scans this
   table first-match-wins, so a second row for a name is an initial value that can never be read and a
   disagreement nothing would report — and `cssd_own_add` DEDUPES, so the duplicate does not surface as a
   second member of the engine's own supported set either. Every value is non-empty for the same reason: an
   empty string is a value the cascade would carry, where `css_resolved_computed`'s guard reads a NULL as the
   absence this table exists to end.
   AND NO ROW'S NAME IS IN LEXBOR'S REGISTRY, which is the condition `cssom_initial_value` used to assert at the
   row it was looking up and could not fire for — the record at that loop says why. It is asked HERE, of every
   row, with no reference to `e->initial`, so a vendored-parser bump that gives one of these properties a
   registry entry is a crash at the table rather than a row that quietly stops being read. */
static void cssd_initial_unregistered_check(void)
{
#if APICLIENT_DEV
    unsigned i, j;

    for (i = 0; i < sizeof(CSSD_INITIAL_UNREGISTERED) / sizeof(CSSD_INITIAL_UNREGISTERED[0]); i++) {
        DCHECKF(CSSD_INITIAL_UNREGISTERED[i].name != NULL && CSSD_INITIAL_UNREGISTERED[i].name[0] != '\0' &&
                    CSSD_INITIAL_UNREGISTERED[i].initial != NULL &&
                    CSSD_INITIAL_UNREGISTERED[i].initial[0] != '\0',
                "row %u of the unregistered-initial table has an empty property name or an empty initial value "
                "— a row is a property's whole `Initial:` line, and an empty half of one is a value the "
                "cascade would carry where css-cascade-5 §7.1 \"Initial Values\" has none to fall to",
                i);
        DCHECKF(lxb_css_property_by_name((const lxb_char_t *) CSSD_INITIAL_UNREGISTERED[i].name,
                                         strlen(CSSD_INITIAL_UNREGISTERED[i].name)) == NULL,
                "`%s`: this file states an initial value for a property that IS in lexbor's property registry "
                "— one fact with two answers, and the registry's is the one every other property in CSS "
                "reads, because `cssom_initial_value` asks it FIRST and returns. So this row is already dead: "
                "DELETE it and let the registry answer, after checking that what it now says is the property's "
                "own `Initial:` line; a registry answer that disagrees with that line is corrected in "
                "engine/lexbor/utils/lexbor/css/names.py, lexbor being this project's own code",
                CSSD_INITIAL_UNREGISTERED[i].name);
        for (j = 0; j < i; j++)
            DCHECKF(strcmp(CSSD_INITIAL_UNREGISTERED[i].name, CSSD_INITIAL_UNREGISTERED[j].name) != 0,
                    "`%s`: the unregistered-initial table states one property's `Initial:` line TWICE. The scan "
                    "stops at the first row, so the second can never be read and a transcription error between "
                    "the two is invisible — and `cssd_own_add` dedupes, so it does not surface as a duplicated "
                    "supported property either",
                    CSSD_INITIAL_UNREGISTERED[i].name);
    }
#endif
}

/* CSS Cascade §7.1's INITIAL VALUE, straight out of Lexbor's registry, which is where the spec's own initial
   values live, and out of CSSD_INITIAL_UNREGISTERED for the properties it has no entry for.
   IT IS NOT A LAYER OF THE CASCADE, which is why it is no longer the last thing `cssom_cascaded_value` tries.
   css-cascade-5 §6 Cascading answers which DECLARATION won and css-cascade-5 §7 Defaulting is a separate step
   over that answer — and the difference is
   observable the moment a property is INHERITED: folding the initial value into the cascade makes "nobody
   declared it" indistinguishable from "somebody declared the initial value", and css-cascade-5 §7.2 has to
   tell those apart
   to know whether to ask the parent. So the cascade reports the absence and this is exported for the step that
   acts on it (core/css/css_defaulting.h). */
char *cssom_initial_value(const char *name)
{
    const lxb_css_entry_data_t *e = lxb_css_property_by_name((const lxb_char_t *)name, strlen(name));
    CssBuf b = { 0 };
    unsigned i;

    /* THE INITIAL VALUE NO PARSER CAN CARRY, because the property's own line does not state one:
       css-fonts-4 §2.1 "Font family: the font-family property" gives `Initial:` as "depends on user agent".
       That is why the registry's pointer is NULL here, and it is the only property whose generated row
       (engine/lexbor/utils/lexbor/css/names.py) states no initial. So the silence is correct and is not an omission to
       be filed in the table above, which is for a property lexbor does not carry at all and asserts `e == NULL`.
       This property is registered and unanswered, a state that assertion does not admit — and that is not an
       accident of the parser, it is the spec declining to state a value that belongs to the user agent.

       ANSWERING NULL IS NOT "NOT SET", AND THE DEFECT IS THE ONE THE BACKGROUND LONGHANDS BELOW ALREADY
       RECORD. core/css/css_computed_value.c's `css_resolved_computed` reads a NULL from this entry as
       CSSOM §6.6.1 "The CSSStyleDeclaration Interface"'s answer for a property that is not set — true of a
       custom property nobody registered, false of a longhand with an `Initial:` line — so
       `getComputedStyle(el).fontFamily` answered the EMPTY STRING. css-fonts-4 §2.1 gives `Inherited:` as
       `yes` and core/css/css_defaulting.c carries it, so CSS Cascade 5 §7.2 "Inheritance" had no base case
       either and the empty answer came from the root down: every element of every page that declares no
       family, which is almost every element of almost every page. HTML's rendering section does not close the
       gap — it sets `font-family` on `listing, plaintext, pre, xmp` and on `code, kbd, samp, tt` and on no
       ancestor of theirs — so the root's family is this line and nothing else.

       THE VALUE IS THE FAMILY NAME CHROME REPORTS ON THIS PROJECT'S HOSTS, `"Times New Roman"`, quoted as
       Chrome's `getComputedStyle(document.documentElement).fontFamily` reads it. css-fonts-4 §2.1's `Initial:`
       line leaves the choice to the user agent; this is Chrome's default standard font, and
       core/fonts/font_matching.c's alias table resolves it to Liberation Serif, the face Chrome renders it
       with on those hosts, so css-fonts-4 §5.2's default font and this initial value are one face.

       NAMED RESIDUAL — THE VALUE IS A PICKED ENVIRONMENT FACT AND CROSSES TO THE PAGE AS A BARE STRING.
       core/frame/viewport.h's test is whether the model PICKED one point out of a range the environment
       leaves free, and this is such a point by the argument core/css/font_size_functions.h already makes for
       `medium`: nothing in this engine determines it, the property's own line says it depends on the user
       agent, and a page reads it back.
         WHAT IS NOT COVERED: the string carries no domain, so the read is decided rather than forked. Every
         fact-carrying computed value in this engine is a LENGTH — `viewport_env_derived` takes a `CssPx`, and
         core/css/css_length.h says that struct's `env`/`realm` pair is written by `css_px_env` and by nothing
         else — so there is no seam a STRING may cross carrying a fact, and this arm cannot mint what it has
         no way to hand over.
         WHAT THE NEXT DIFF BUILDS: a member of core/css/css_length.h's fact vocabulary for this choice, and a
         seam in core/frame/viewport.h that wraps a STRING against a fact set — the same widening
         core/css/css_computed_value.c's `border-spacing` arm asks for on the other axis, where one string is
         a function of two lengths' facts and the seam takes one set.
         HOW ITS ABSENCE WOULD SHOW: a page that branches on the family it is given takes ONE arm, so that
         read never appears in the fork census, while a page branching on the reported default font size does
         appear there — two reads of one family of picked user-agent facts, one forked and one decided. */
    if (strcmp(name, "font-family") == 0) {
        char *out;

        DCHECK(e != NULL && e->initial == NULL,
               "lexbor's property registry has changed its mind about `font-family`'s initial value, which is "
               "this arm's whole expiry condition and the only thing that can make it wrong. NO ENTRY AT ALL "
               "means the property has left the registry, so the row belongs in CSSD_INITIAL_UNREGISTERED "
               "beside the other properties lexbor does not carry, whose assertion is the one it would then "
               "pass. AN ENTRY CARRYING AN INITIAL VALUE means a vendored parser is now stating a value "
               "css-fonts-4 §2.1's own `Initial:` line makes the USER AGENT's to state: read what it says, and "
               "correct names.py's row where it disagrees with that line");
        out = reclaim_strdup("\"Times New Roman\"");
        CHECK(out != NULL, "cssom: OOM copying an initial value — a dropped one reads as no value at all, "
                           "which is a cascade that stopped before its last layer");
        return out;
    }
    if (e && e->initial) {
        lxb_css_property_serialize(e->initial, e->unique, css_buf_cb, &b);
        return b.s;
    }
    for (i = 0; i < sizeof(CSSD_INITIAL_UNREGISTERED) / sizeof(CSSD_INITIAL_UNREGISTERED[0]); i++) {
        char *out;

        if (strcmp(CSSD_INITIAL_UNREGISTERED[i].name, name) != 0) continue;
        /* THE REGISTRY-COLLISION CHECK IS NOT HERE AND USED TO BE, and it is recorded rather than deleted
           because its argument is exactly right and a reader will re-derive it: a property this file states an
           initial value for that is ALSO in lexbor's registry is one fact with two answers, and the registry's
           is the one every other property in CSS reads. WHAT WAS WRONG WAS THE POSITION, which made it a check
           that could not fire for the state its own message described. `if (e && e->initial)` returns ABOVE
           this loop, so a row whose name lexbor carries WITH an initial value never reaches this line: the row
           silently goes dead, the registry answers, and the assert that exists to report the collision is
           unreachable in the one shape a registry entry normally has. It fired for `e != NULL && e->initial ==
           NULL` alone, which is the `font-family` state and is one property.
           `cssd_initial_unregistered_check` asks it at cssom_init over EVERY row rather than over the row a
           caller happened to name, and with no `e->initial` in the condition, so both halves of the state are
           covered and a dead row is a crash instead of a quietly superseded one. */
        out = reclaim_strdup(CSSD_INITIAL_UNREGISTERED[i].initial);
        CHECK(out != NULL, "cssom: OOM copying an initial value — a dropped one reads as no value at all, "
                           "which is a cascade that stopped before its last layer");
        return out;
    }
    /* css-backgrounds-3 §2.10 "Backgrounds Shorthand: the background property"'s LONGHANDS, ASKED OF THE
       COMPONENT THAT OWNS THEM rather than listed in the table above — the same seam `cssd_property_name_of`
       below already uses for their NAMES, and for the same reason: core/css/css_background_shorthand.c states
       each `Initial:` line once, beside the serializer that omits against it, so a row here would be one fact
       with two sources and the copy that drifts is the one no serializer reads.
       THE TABLE ABOVE USED TO CARRY THE ARGUMENT FOR LEAVING THEM OUT — `an initial value is a fact a property
       has whether or not anything asks for it, and nothing asks these for one` — and that was a claim about
       THIS TREE which `cssd_own_init` had already made false: it adds all eight to the engine's own supported
       set, so §6.6.1 installs `backgroundImage` and the rest as IDL attributes and a PAGE asks. What it got was
       not a refusal but the EMPTY STRING, because `css_resolved_computed`'s last line reads a NULL here as
       §6.6.1's answer for a property that is not set — true of a custom property nobody registered, false of a
       longhand whose own `Initial:` line says `none`. So `getComputedStyle(el).backgroundImage` answered `""`
       where every user agent answers `none`, and a page branching on that took the arm for an element that HAS
       a background image. NO IMAGE MACHINERY IS INVOLVED IN FIXING IT: the initial value is a KEYWORD, and the
       DECLARED `url()` path is untouched — css_background_shorthand.c has validated and serialized those all
       along. This closes the UNDECLARED half only.
       `background-color` NEVER REACHES HERE: lexbor types it and the registry is asked above, which is why the
       assert is the same one the loop above makes. It fires the day lexbor gains a row for one of the other
       seven, which is exactly when this call would become the second answer to a settled question. */
    {
        const char *bg = css_background_shorthand_initial(name);

        if (bg != NULL) {
            char *out;

            DCHECK(e == NULL,
                   "a css-backgrounds-3 §2.10 longhand this engine states the initial value of is ALSO in "
                   "lexbor's property registry — one fact with two answers, and the registry's is the one "
                   "every other property in CSS reads. The registry is asked FIRST above, so reaching this "
                   "line means lexbor has the row and no initial value on it: DELETE the value from "
                   "core/css/css_background_shorthand.c's BG_INITIAL and let the registry answer, after "
                   "checking that what it now says is the property's own `Initial:` line");
            out = reclaim_strdup(bg);
            CHECK(out != NULL, "cssom: OOM copying an initial value — a dropped one reads as no value at all, "
                               "which is a cascade that stopped before its last layer");
            return out;
        }
    }
    /* css-masking-1's eight, whose `Initial:` lines core/css/css_mask_shorthand.c states. */
    {
        const char *mk = css_mask_shorthand_initial(name);

        if (mk != NULL) {
            char *out = reclaim_strdup(mk);

            DCHECK(e == NULL, "a mask longhand is also in lexbor's property registry; delete the value from "
                              "core/css/css_mask_shorthand.c's MK_INITIAL");
            CHECK(out != NULL, "cssom: OOM copying an initial value");
            return out;
        }
    }
    /* CSS Animations 1 §4's eight, whose `Initial:` lines core/css/css_animation_shorthand.c states. */
    {
        const char *an = css_animation_shorthand_initial(name);

        if (an != NULL) {
            char *out;

            DCHECK(e == NULL, "a CSS Animations longhand is ALSO in lexbor's property registry — one fact with two "
                              "answers; delete the value from core/css/css_animation_shorthand.c's AN_INITIAL");
            out = reclaim_strdup(an);
            CHECK(out != NULL, "cssom: OOM copying an initial value");
            return out;
        }
    }
    /* CSS Transitions' five, whose `Initial:` lines core/css/css_transition_shorthand.c states. */
    {
        const char *tr = css_transition_shorthand_initial(name);

        if (tr != NULL) {
            char *out;

            DCHECK(e == NULL, "a CSS Transitions longhand is also in lexbor's property registry; delete the value "
                              "from core/css/css_transition_shorthand.c's TR_INITIAL");
            out = reclaim_strdup(tr);
            CHECK(out != NULL, "cssom: OOM copying an initial value");
            return out;
        }
    }
    return NULL;
}

/* The presentational hint origin's sink: one declaration at the origin's Order of Appearance position. */
typedef struct {
    CssCascadedStyle *s;
    uint32_t          seq, k;
} CssdHintCollect;

static void cssd_hint_add(void *ud, const char *longhand, const char *value)
{
    CssdHintCollect *c = ud;

    css_cascaded_style_add(c->s, longhand, CSS_ORIGIN_PRESENTATIONAL_HINT, false, false, NULL, 0, c->seq, c->k++,
                           value);
}

/* The author origin's sheet set for `root`, held by the record and built at its first ask. With `rests`, the
   emission takes each rule from the resting drive's allowance and NULL answers that it stopped; without, a build is
   finished here. */
static CssAuthorSheets *cssd_author_sheets(lxb_dom_node_t *root, bool rests)
{
    CssAuthorSheets *sheets = css_cascade_pass_author(root);

    if (css_author_sheets_sealed(sheets) || css_author_sheets_run(sheets, rests)) return sheets;
    DCHECK(rests, "an author origin emission built with no resting drive stopped before the last sheet — only a resting build "
                  "takes rules from an allowance");
    return NULL;
}

/* The root whose sheet set styles `el`: its own, or its originating element's for a pseudo-element, which is in
   no tree, or that of the element an instance copies (core/dom/pseudo_element.h). */
static lxb_dom_node_t *cssd_subject_root(lxb_dom_element_t *el)
{
    const PseudoElement *pe = pseudo_element_anonymous(el);

    if (pe != NULL) el = pe->originating;
    pe = pseudo_element_from(el);
    return node_root(lxb_dom_interface_node(pe == NULL ? el : pe->corresponding != NULL ? pe->corresponding : pe->originating));
}

/* The trees whose sheets an element's match asks, as css_match_result_create takes them (css-shadow-1 §3.2): its own; that of
   each slot it is assigned to after flattening, whose ::slotted() rules it is asked; the shadow tree it hosts, whose :host
   rules it is; and each tree its part names are exposed in, whose ::part() rules it is (css-shadow-parts-1 §3).
   Named residual. Not covered: `:host::part()` of the element's own tree, and part names the flow has not determined. Next
   diff builds: a scope of the own tree with the host as its node, and a fork on the names. Absence shows as
   `:host::part(a) { }` styling nothing. */
typedef struct {
    lxb_dom_element_t *el;
    CssMatchScope     *v;   /* `held`, or owned once there are more */
    uint32_t           n, cap;
    CssMatchScope      held[4];
} CssdScopes;

static void cssd_scopes_free(CssdScopes *s)
{
    for (uint32_t i = 0; i < s->n; i++) free((char *)s->v[i].in.part_names);
    if (s->v != s->held) lexbor_free(s->v);
    s->v = s->held;
    s->n = 0;
}

/* The sheet set of one of the trees, which the element's style is stated to be of; NULL where it parked. */
static CssAuthorSheets *cssd_scopes_sheets(const CssdScopes *s, lxb_dom_node_t *root, bool rests)
{
    CssAuthorSheets *sheets = cssd_author_sheets(root, rests);

    if (sheets != NULL) css_cascade_pass_style_sheets(s->el, sheets);
    return sheets;
}

static void cssd_scopes_add(CssdScopes *s, const CssAuthorSheets *sheets, lxb_dom_node_t *node, SelectorTree in)
{
    if (s->n == s->cap) {
        CssMatchScope *grown = lexbor_malloc((size_t)s->cap * 2 * sizeof *grown);

        CHECK(grown != NULL, "cssom: OOM collecting the trees whose sheets style an element");
        memcpy(grown, s->v, s->n * sizeof *grown);
        if (s->v != s->held) lexbor_free(s->v);
        s->v = grown;
        s->cap *= 2;
    }
    s->v[s->n++] = (CssMatchScope){ sheets, node, in };
}

/* The value of `el`'s attribute `name` as an owned string, or NULL where it has none or the flow has not determined it. */
static char *cssd_part_attribute(const lxb_dom_node_t *el, const char *name)
{
    const lxb_dom_attr_t *a = dom_attr_get_ns(lxb_dom_interface_element((lxb_dom_node_t *)el), NULL, name);
    const lxb_char_t *v;
    size_t n;
    char *out;

    if (a == NULL || a->value == NULL || !selector_attr_value(a, &v, &n)) return NULL;
    out = lexbor_malloc(n + 1);
    CHECK(out != NULL, "cssom: OOM reading an element's part names");
    memcpy(out, v, n);
    out[n] = '\0';
    return out;
}

/* Whether the `n` bytes at `s` are one of the white-space-separated `names`. */
static bool cssd_part_named(const char *names, const char *s, size_t n)
{
    static const char WS[] = " \t\n\f\r";

    for (names += strspn(names, WS); *names != '\0'; names += strspn(names, WS)) {
        size_t len = strcspn(names, WS);

        if (len == n && memcmp(names, s, n) == 0) return true;
        names += len;
    }
    return false;
}

/* css-shadow-parts-1 §4.2 "Exporting Parts": the names `names` of a tree are exposed under in the tree of its host, whose
   `exportparts` attribute is `map`, by the rules for parsing part mappings; or NULL for none. */
static char *cssd_part_exported(const char *names, const char *map)
{
    static const char WS[] = " \t\n\f\r";
    CssBuf out = { 0 };

    while (*map != '\0') {
        const size_t whole = strcspn(map, ",");
        const char *const end = map + whole, *inner = map + strspn(map, WS), *at, *outer;
        size_t in = strcspn(inner, " \t\n\f\r,:"), on;

        at = inner + in;
        at += strspn(at, WS);
        outer = inner;
        on = in;
        if (at < end && *at == ':') {
            outer = at + 1 + strspn(at + 1, WS);
            on = strcspn(outer, " \t\n\f\r,:");
            at = outer + on;
            at += strspn(at, WS);
        }
        if (in != 0 && on != 0 && at == end && cssd_part_named(names, inner, in)) {
            char *one = lexbor_malloc(on + 2);

            CHECK(one != NULL, "cssom: OOM mapping an exported part");
            memcpy(one, outer, on);
            memcpy(one + on, " ", 2);
            css_buf_add(&out, one);
            free(one);
        }
        map = *end == ',' ? end + 1 : end;
    }
    return out.s;
}

/* The scopes of the trees that see `node`, an element with a `part` attribute in a shadow tree; false where a sheet set
   parked. */
static bool cssd_part_scopes_ask(CssdScopes *s, lxb_dom_node_t *node, bool rests)
{
    lxb_dom_node_t *root = node_root(node);
    char *names = shadow_root_is(root) ? cssd_part_attribute(node, "part") : NULL;

    while (names != NULL) {
        lxb_dom_node_t *host = lxb_dom_interface_node(shadow_root_host(root));
        CssAuthorSheets *sheets = host != NULL ? cssd_scopes_sheets(s, node_root(host), rests) : NULL;
        char *map;

        if (sheets == NULL) {
            free(names);
            return host == NULL;
        }
        root = node_root(host);
        map = shadow_root_is(root) ? cssd_part_attribute(host, "exportparts") : NULL;
        if (css_author_sheets_count(sheets) > 0) {
            cssd_scopes_add(s, sheets, host, (SelectorTree){ .part = node, .part_names = names });
            names = map != NULL ? cssd_part_exported(names, map) : NULL;
        } else {
            char *next = map != NULL ? cssd_part_exported(names, map) : NULL;

            free(names);
            names = next;
        }
        free(map);
    }
    return true;
}

/* `s` filled with `el`'s scopes; false, with nothing held, when `rests` and a sheet set parked. A tree that has no rule is
   left out, but the element's own. */
static bool cssd_scopes_ask(CssdScopes *s, lxb_dom_element_t *el, bool rests)
{
    lxb_css_selector_pseudo_element_id_t pseudo;
    const lxb_dom_node_t *tree_root;
    lxb_dom_element_t *origin = cssd_match_origin(el, &pseudo, &tree_root);
    lxb_dom_node_t *node = lxb_dom_interface_node(origin), *slot, *shadow;
    JSContext *ctx = document_realm_of(node);
    CssAuthorSheets *sheets;

    s->el = el;
    s->v = s->held;
    s->n = 0;
    s->cap = sizeof s->held / sizeof s->held[0];
    sheets = cssd_scopes_sheets(s, cssd_subject_root(el), rests);
    if (sheets == NULL) return false;
    cssd_scopes_add(s, sheets, node, (SelectorTree){ .tree_root = tree_root });
    if (tree_root != NULL || ctx == NULL) return true;
    /* A shadow tree's slot is no flattened slottable: DOM §4.2.2.3's find flattened slottables puts its own in its place. */
    slot = slot_is(node) && shadow_root_is(node_root(node)) ? NULL : slot_assigned_slot(ctx, node);
    for (; slot != NULL; slot = slot_assigned_slot(ctx, slot)) {
        if ((sheets = cssd_scopes_sheets(s, node_root(slot), rests)) == NULL) goto parked;
        if (css_author_sheets_count(sheets) > 0) cssd_scopes_add(s, sheets, slot, (SelectorTree){ .slotted = node });
    }
    shadow = shadow_root_of_element(ctx, origin);
    if (shadow != NULL) {
        if ((sheets = cssd_scopes_sheets(s, shadow, rests)) == NULL) goto parked;
        if (css_author_sheets_count(sheets) > 0) cssd_scopes_add(s, sheets, node, (SelectorTree){ .as_host = true });
    }
    if (!cssd_part_scopes_ask(s, node, rests)) goto parked;
    return true;
parked:
    cssd_scopes_free(s);
    return false;
}

/* `el`'s match result a shed released, re-derived whole in a residency span and held. The caller asks again, so
   the asker pays the hit's price. */
static void cssd_match_rederive(lxb_dom_element_t *el, const CssdScopes *scopes)
{
    CssMatchResult *match;

    thread_work_residency_begin();
    match = css_match_result_create(el, scopes->v, scopes->n);
    if (!cssd_match_result_run(match, false))
        DFAIL("an author match re-derived with no resting drive stopped before the set's end");
    css_cascade_pass_match_hold(match);
    thread_work_residency_end();
}

/* Builds `el`'s author match, which its ancestors' are built before, and holds it; false where `rests` and a sheet set or the
   match parked. */
static bool cssd_match_run(lxb_dom_element_t *el, bool rests)
{
    CssdScopes scopes;
    CssMatchResult *match;
    bool closed;

    /* The build owns the per-sheet parse table, and an inner one could drop the entry the outer build reads its rules from:
       nothing resolved for the conditions below is resolved inside the bracket. */
    DCHECK(!g_collecting_sheets, "an author match was asked inside another element's collection");
    g_collecting_sheets = true;
    if (!cssd_scopes_ask(&scopes, el, rests)) {
        g_collecting_sheets = false;
        return false;
    }
    if (!rests && pseudo_element_anonymous(el) == NULL) {
        bool queries = false;

        /* CSS Conditional 5 §5.4's conditions read the query containers' styles and layout, which are other
           elements' collections, so they are resolved before this one begins. A resting ask has asked them
           (cssom_style_ask). */
        for (uint32_t i = 0; i < scopes.n; i++)
            queries = queries || css_author_sheets_container_queries(scopes.v[i].sheets);
        g_collecting_sheets = false;
        if (queries) container_selector_extents(el);
        g_collecting_sheets = true;
    }
    closed = css_cascade_pass_match_ask(el, scopes.v[0].sheets, &match);
    if (!closed) {
        if (match == NULL) match = css_match_result_create(el, scopes.v, scopes.n);
        closed = cssd_match_result_run(match, rests);
        DCHECK(closed || rests, "an author match built with no resting drive stopped before the set's end — only a resting "
                                "build takes rules from an allowance");
        if (closed) css_cascade_pass_match_hold(match);
        else css_cascade_pass_match_park(match);
    }
    cssd_scopes_free(&scopes);
    g_collecting_sheets = false;
    return closed;
}

/* The same for `el` and every ancestor whose match is not made, topmost first: an element's style is computed from its
   parent's (css-cascade-5 §7.2 "Inheritance"), so a path that pays for it pays for theirs. */
static bool cssd_matches_run(lxb_dom_element_t *el, bool rests)
{
    lxb_dom_element_t **chain = NULL, *e;
    size_t n = 0, cap = 0;
    bool made = true;

    for (e = pseudo_element_restyled_of(el); e != NULL && !css_cascade_pass_match_made(e); e = css_parent_element(e)) {
        if (n == cap) {
            cap = cap != 0 ? 2 * cap : 16;
            chain = lexbor_realloc(chain, cap * sizeof *chain);
            CHECK(chain != NULL, "cssom: OOM collecting the ancestors an element's style is computed from");
        }
        chain[n++] = e;
    }
    while (made && n > 0) {
        made = cssd_match_run(chain[--n], rests);
        /* A match is held as it is made, so the next activation goes on with the elements left. */
        if (rests && n > 0 && layout_job_allowance_spent()) made = false;
    }
    free(chain);
    return made;
}

/* `el`'s cascaded style: every origin's declarations collected into one list and resolved once, which
   css-cascade-5 §6.1 is — the sort decides between origins, so an origin is never asked in turn. In Order of
   Appearance: the author origin's style rules, its element-attached style attribute, css-cascade-5 §6.5's
   author presentational hint origin ("between the regular user origin and the author origin" in precedence,
   one position here), and the UA origin. Held by the record before it is resolved, because css-logical-1 §4's
   pairing asks this element's `writing-mode` and `direction` back mid-resolution. */
static CssCascadedStyle *cssd_cascaded_style_build(lxb_dom_element_t *el)
{
    /* A restyled subject has the rules of the one it restyles, whose match and query containers were asked before it. */
    const PseudoElement *restyled = pseudo_element_restyled_from(el);
    lxb_dom_element_t *ruled = pseudo_element_restyled_of(el);
    CssdScopes scopes;
    CssMatchResult *match;
    CssCascadedStyle *s;
    CssdHintCollect hints;
    CssLayerOrder *order;
    uint32_t seq;

    if (!css_cascade_pass_match_made(ruled)) {
        /* Under a resting drive a step asks every style it reads (cssom_style_ask) and rests on "not yet", so its
           read finds the match closed; a match run whole here would be a step's work no allowance counts. Off a
           resting drive, and on a release DFAIL's arm, the read finishes it. */
        if (layout_job_rests_innermost())
            DFAIL("an element's style was read under a resting drive without a cssom_style_ask that answered it, so "
                  "its author match runs whole inside one step. The reading step asks the style first (for a box "
                  "tree step, core/layout/box_tree.h's ask mode) and rests on \"not yet\"");
        (void)cssd_matches_run(ruled, false);
    }
    g_collecting_sheets = true;
    if (!cssd_scopes_ask(&scopes, ruled, false)) DFAIL("a sheet set asked with no resting drive parked");
    order = css_author_sheets_order((CssAuthorSheets *)scopes.v[0].sheets);
    if (!css_cascade_pass_match_ask(ruled, scopes.v[0].sheets, &match)) {
        cssd_match_rederive(ruled, &scopes);
        if (!css_cascade_pass_match_ask(ruled, scopes.v[0].sheets, &match))
            DFAIL("a match result re-derived in a residency span did not answer as the hit");
    }
    g_collecting_sheets = false;
    s = css_cascaded_style_create(el, scopes.v, scopes.n);
    cssd_scopes_free(&scopes);
    seq = cssd_author_collect(match, s);
    /* A pseudo-element has no style attribute and no presentational hints, which are an element's.
       Named residual. Not covered: the properties ::first-line (css-pseudo-4 §2.1.2), ::first-letter (§2.2.4),
       the highlights (§3.2), ::placeholder (§4.3) and ::marker (css-lists-3 §3.1.1) accept, which Chrome
       155.0.8059.84 enforces by dropping every other declaration (measured: `::marker { z-index: 7 }` reads
       back `auto`). Next diff: that per-pseudo-element filter on the author declarations above. Its absence
       shows as such a declaration changing a computed value Chrome leaves inherited or initial.
       Named residual. Not covered: the UA origin's pseudo-element rules other than UA_PSEUDO's (::backdrop and
       ::placeholder). Next diff: their rows in UA_PSEUDO. Its
       absence shows as a pseudo-element's UA-declared property answering its inherited or initial value. */
    if (pseudo_element_anonymous(el) != NULL) {
        if (pseudo_element_anonymous_cell(el) != NULL)
            css_cascaded_style_add_held(s, "display", CSS_ORIGIN_UA, false, false, NULL, 0, ++seq, 0, "table-cell");
    } else if (pseudo_element_from(el) != NULL && pseudo_element_from(el)->corresponding == NULL) {
        cssd_ua_pseudo_collect(el, s, ++seq);
    } else {
        const PseudoElement *pe = pseudo_element_from(el);
        lxb_dom_element_t *of = pe != NULL ? pe->corresponding : ruled;   /* whose attributes and name `el` has */

        cssd_inline_collect(of, s, order, ++seq);
        hints.s = s;
        hints.seq = ++seq;
        hints.k = 0;
        css_presentational_hints_collect(of, cssd_hint_add, &hints);
        cssd_ua_collect(of, s, ++seq);
    }
    /* css-cascade-5 §6.2 "Cascading Origins"' animation and transition origins. */
    if (pseudo_element_anonymous(el) == NULL && restyled == NULL && css_cascade_pass_animations_apply())
        effect_stack_collect(el, s, ++seq);
    for (size_t i = 0; restyled != NULL && i < restyled->declared_n; i += 2)
        css_cascaded_style_add_held(s, restyled->declared[i], CSS_ORIGIN_ANIMATION, false, false, NULL, 0, seq + 1,
                                    (uint32_t)(i / 2), restyled->declared[i + 1]);
    css_cascade_pass_cascaded_hold(s);
    css_cascaded_style_resolve(s);
    return s;
}

/* What a change of the declaration of `name` on `el` reaches. */
static CssomChangeEffect cssd_name_effect(const char *name, const lxb_dom_element_t *el)
{
    const CssPropertyReach reach = css_property_effect_reach(name, el);

    return reach == CSS_REACH_LAYOUT ? CSSOM_CHANGE_LAYOUT : reach == CSS_REACH_PLANE ? CSSOM_CHANGE_PLANE : CSSOM_CHANGE_INK;
}

/* What the declarations of rule `rule` of `view`, parsed as `p`, reach on `el`. */
static CssomChangeEffect cssd_rule_effect(const CssdSheetParse *p, const CssRuleCascadeSheet *view, uint32_t rule,
                                         const lxb_dom_element_t *el)
{
    const CssomExactDeclarations *sd = view->decls != NULL ? view->decls[rule] : NULL;
    CssomChangeEffect effect = CSSOM_CHANGE_NONE, here;
    CssdBlock *k;
    unsigned j;

    if (sd != NULL) {
        for (j = 0; j < sd->n && effect != CSSOM_CHANGE_LAYOUT; j++)
            if (sd->value[j] != NULL && (here = cssd_name_effect(sd->name[j], el)) > effect) effect = here;
        return effect;
    }
    k = cssd_block_new(lxb_css_rule_style(p->rules[rule])->declarations, p->text, p->len);
    for (j = 0; j < k->d.n && effect != CSSOM_CHANGE_LAYOUT; j++)
        if ((here = cssd_name_effect(k->d.v[j].name, el)) > effect) effect = here;
    css_matched_block_unref(&k->shared);
    return effect;
}

/* Whether no ancestor of `el` has a name the selector of feature `f` asks of one, as a match finds out (core/css/selector_filter.h).
   None of them is being written. */
static bool cssd_ancestors_reject(const CssdSheetParse *p, const RuleFeature *f, lxb_dom_element_t *el)
{
    const RuleData *d = rule_set_at(p->set, f->selector);
    SelectorFilter filter;

    if (d->hashes == 0) return false;
    selector_filter_init(&filter, lxb_dom_interface_node(el), NULL);
    return selector_filter_rejects(&filter, rule_set_hashes(p->set, d), d->hashes);
}

/* What feature `f` of a sheet reaches on `el` and below it, or on `el` alone: each element its rule's subject admits is taken into
   `reached`. `state` says that a state changes, so the names
   of every element stand; where an attribute is written, an ancestor's may be the one. */
static CssomChangeEffect cssd_subject_effect(const CssdSheetParse *p, const CssRuleCascadeSheet *view, const RuleFeature *f,
                                            lxb_dom_element_t *el, bool below, bool state, ElementTable *reached)
{
    lxb_dom_node_t *const root = lxb_dom_interface_node(el);
    CssomChangeEffect effect = CSSOM_CHANGE_NONE;

    for (lxb_dom_node_t *n = root; n != NULL; n = below ? flat_tree_next_in(n, root, false) : NULL) {
        CssomChangeEffect here;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || (below && !rule_feature_subject_admits(f, lxb_dom_interface_element(n)))) continue;
        if (state && cssd_ancestors_reject(p, f, lxb_dom_interface_element(n))) continue;
        here = cssd_rule_effect(p, view, f->rule, lxb_dom_interface_element(n));
        if (here == CSSOM_CHANGE_NONE) break;
        if (here > effect) effect = here;
        (void)element_table_put(reached, lxb_dom_interface_element(n));
    }
    return effect;
}

/* The same from an element that matches the feature's own compound. */
static CssomChangeEffect cssd_feature_effect(const CssdSheetParse *p, const CssRuleCascadeSheet *view, const RuleFeature *f,
                                            lxb_dom_element_t *el, bool state, ElementTable *reached)
{
    CssomChangeEffect effect = CSSOM_CHANGE_NONE;

    switch (f->reach) {
    case RULE_REACH_ITSELF:
        return cssd_subject_effect(p, view, f, el, false, state, reached);
    case RULE_REACH_BELOW:
        return cssd_subject_effect(p, view, f, el, true, state, reached);
    case RULE_REACH_AFTER:
        for (lxb_dom_node_t *n = lxb_dom_interface_node(el)->next; n != NULL; n = n->next) {
            CssomChangeEffect here;

            if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
            here = cssd_subject_effect(p, view, f, lxb_dom_interface_element(n), true, state, reached);
            if (here > effect) effect = here;
        }
        return effect;
    case RULE_REACH_ANY:
        break;
    }
    return cssd_subject_effect(p, view, f,
                               lxb_dom_interface_element(document_document_element_of(
                                   lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document))), true, state, reached);
}

/* The parse of sheet `at` of a set, or NULL with `*effect` stated: nothing for a sheet of no rule, and anything for one whose
   parse the path never paid for, since it read no style matched under it. */
static const CssdSheetParse *cssd_change_sheet(const CssAuthorSheets *sheets, uint32_t at, CssomChangeEffect *effect)
{
    const CssAuthorSheet *sheet = css_author_sheets_at(sheets, at);
    const CssdSheetParse *p;

    *effect = CSSOM_CHANGE_NONE;
    if (sheet->len == 0) return NULL;
    if (flow_running_paid(FLOW_PAID_SHEET_UNITS, css_sheet_content_short(&sheet->digest), sheet->len) == 0) {
        *effect = CSSOM_CHANGE_ANY;
        return NULL;
    }
    p = cssd_sheet_parsed(sheets, at, false);
    return p->rules != NULL ? p : NULL;
}

/* What a change asks of one parsed sheet. */
typedef CssomChangeEffect (*CssdSheetChange)(const CssdSheetParse *p, const CssRuleCascadeSheet *view, void *change, ElementTable *reached);

/* The most a change reaches through the author sheets of every root the entered layout job's styles were resolved under. */
static CssomChangeEffect cssd_change_effect(CssdSheetChange ask, void *change, ElementTable *reached)
{
    CssomChangeEffect effect = CSSOM_CHANGE_NONE;
    const CssAuthorSheets *sheets;

    css_computed_style_require_record();
    thread_work_residency_begin();
    for (size_t r = 0; effect != CSSOM_CHANGE_ANY && (sheets = css_cascade_pass_author_at(r)) != NULL; r++) {
        if (!css_author_sheets_sealed(sheets)) continue;
        for (uint32_t i = 0; i < css_author_sheets_count(sheets) && effect != CSSOM_CHANGE_ANY; i++) {
            const CssRuleCascadeSheet *view = &css_author_sheets_at(sheets, i)->view;
            CssomChangeEffect here;
            const CssdSheetParse *p = cssd_change_sheet(sheets, i, &here);

            /* A scope's own selectors are no rule's (core/css/css_scope.h). */
            if (p != NULL) here = view->nscope_owned != 0 ? CSSOM_CHANGE_ANY : ask(p, view, change, reached);
            if (here > effect) effect = here;
        }
    }
    thread_work_residency_end();
    return effect;
}

typedef struct {
    RuleFeatureState          state;
    lxb_dom_element_t *const *el;
    size_t                    n;
} CssdStateChange;

static CssomChangeEffect cssd_sheet_state_change(const CssdSheetParse *p, const CssRuleCascadeSheet *view, void *change,
                                                 ElementTable *reached)
{
    const CssdStateChange *c = change;
    CssomChangeEffect effect = CSSOM_CHANGE_NONE;
    uint32_t nf;
    const RuleFeature *f = rule_set_features(p->set, c->state, &nf);

    for (uint32_t i = 0; i < nf; i++)
        for (size_t j = 0; j < c->n && f[i].rule < view->n; j++) {
            CssomChangeEffect here;

            if (!rule_feature_admits(&f[i], c->el[j])) continue;
            here = cssd_feature_effect(p, view, &f[i], c->el[j], true, reached);
            if (here > effect) effect = here;
        }
    return effect;
}

CssomChangeEffect cssom_state_change_effect(RuleFeatureState state, lxb_dom_element_t *const *el, size_t n, ElementTable *reached)
{
    CssdStateChange change = { state, el, n };

    return cssd_change_effect(cssd_sheet_state_change, &change, reached);
}

typedef struct {
    lxb_dom_element_t         *el;
    const RuleAttributeChange *attr;
} CssdAttributeChange;

/* What the places of `p` that name the key `kind` and `hash` reach. */
static CssomChangeEffect cssd_named_effect(const CssdSheetParse *p, const CssRuleCascadeSheet *view, const CssdAttributeChange *c,
                                           RuleKeyKind kind, uint64_t hash, ElementTable *reached)
{
    CssomChangeEffect effect = CSSOM_CHANGE_NONE;
    uint32_t n;

    for (uint32_t i = rule_set_named(p->set, kind, hash, &n), end = i + n; i < end; i++) {
        const RuleFeature *f = rule_set_named_at(p->set, i);
        CssomChangeEffect here;

        if (f->rule >= view->n || !rule_feature_moves(f, c->el, c->attr)) continue;
        here = cssd_feature_effect(p, view, f, c->el, false, reached);
        if (here > effect) effect = here;
    }
    return effect;
}

/* The next ASCII white space separated token of `v` from `*at`, NULL past the last. */
static const lxb_char_t *cssd_next_token(const lxb_char_t *v, size_t len, size_t *at, size_t *n)
{
    size_t from;

    while (*at < len && memchr(" \t\n\f\r", v[*at], 5) != NULL) ++*at;
    for (from = *at; *at < len && memchr(" \t\n\f\r", v[*at], 5) == NULL; ++*at) {}
    *n = *at - from;
    return *n != 0 ? v + from : NULL;
}

static bool cssd_holds_token(const lxb_char_t *v, size_t len, const lxb_char_t *token, size_t n)
{
    const lxb_char_t *t;
    size_t at = 0, tn;

    while ((t = cssd_next_token(v, len, &at, &tn)) != NULL)
        if (tn == n && memcmp(t, token, n) == 0) return true;
    return false;
}

static CssomChangeEffect cssd_sheet_attribute_change(const CssdSheetParse *p, const CssRuleCascadeSheet *view, void *change,
                                                     ElementTable *reached)
{
    const CssdAttributeChange *c = change;
    const RuleAttributeChange *a = c->attr;
    CssomChangeEffect effect = cssd_named_effect(p, view, c, RULE_KEY_ATTRIBUTE,
        rule_key_hash(RULE_KEY_ATTRIBUTE, (const lxb_char_t *)a->local, strlen(a->local)), reached);

    if (strcmp(a->local, "class") != 0) return effect;
    /* The classes it has before and not after, then the others. */
    for (int side = 0; side < 2; side++) {
        const lxb_char_t *v = side ? a->now : a->was, *other = side ? a->was : a->now, *t;
        const size_t len = side ? a->now_len : a->was_len, other_len = side ? a->was_len : a->now_len;
        size_t at = 0, n;

        while (v != NULL && (t = cssd_next_token(v, len, &at, &n)) != NULL) {
            CssomChangeEffect here;

            if (other != NULL && cssd_holds_token(other, other_len, t, n)) continue;
            here = cssd_named_effect(p, view, c, RULE_KEY_CLASS, rule_key_hash(RULE_KEY_CLASS, t, n), reached);
            if (here > effect) effect = here;
        }
    }
    return effect;
}

/* The declarations a CSSOM member is writing to a block's backing, whose text does not say their exact values: what
   cssd_inline_change_effect reads of the write it is inside of. */
STATIC_ACTIVATION static const CssDecls *g_declarations_put;

/* The declaration of `d` before its `at`th in the same css-logical-1 §4 property group, NULL for none and for a property in no
   group: "the declarations of both properties" that set one side are cascaded "together as one". */
static const char *cssd_before_in_group(const CssDecls *d, unsigned at)
{
    bool physical;
    const CssLogicalGroup group = css_logical_group_of(d->v[at].name, &physical);

    while (group != CSS_LOGICAL_GROUP_NONE && at-- > 0)
        if (css_logical_group_of(d->v[at].name, &physical) == group) return d->v[at].name;
    return NULL;
}

static bool cssd_same_name(const char *a, const char *b) { return a == b || (a != NULL && b != NULL && strcmp(a, b) == 0); }

/* What the declarations of a `style` attribute that are in one of its two values and not in the other, or that follow another of
   their group in it, reach on `el`. */
static CssomChangeEffect cssd_inline_change_effect(lxb_dom_element_t *el, const RuleAttributeChange *a)
{
    CssomChangeEffect effect = CSSOM_CHANGE_NONE;
    CssDecls was = { 0 }, parsed = { 0 };
    const CssDecls *now = g_declarations_put, *of[2];

    g_declarations_put = NULL;
    thread_work_residency_begin();
    cssd_inline_decls(el, (const char *)a->was, a->was_len, &was);
    if (now == NULL) {
        cssd_decls_from_text((const char *)a->now, a->now_len, &parsed);
        now = &parsed;
    }
    thread_work_residency_end();
    of[0] = &was;
    of[1] = now;
    for (int side = 0; side < 2; side++)
        for (unsigned i = 0; i < of[side]->n && effect != CSSOM_CHANGE_ANY; i++) {
            const CssDecl *x = &of[side]->v[i];
            const int k = cssd_decls_index(of[!side], x->name);
            const CssDecl *y = k >= 0 ? &of[!side]->v[k] : NULL;
            CssomChangeEffect here = CSSOM_CHANGE_ANY;

            /* A value the block holds and has no bytes for is a source's. */
            if (x->exact != NULL && y != NULL && y->exact != NULL && y->important == x->important &&
                strcmp(y->exact, x->exact) == 0 && cssd_same_name(cssd_before_in_group(of[side], i),
                                                                  cssd_before_in_group(of[!side], (unsigned)k)))
                continue;
            if (x->exact != NULL && (y == NULL || y->exact != NULL))
                here = cssd_name_effect(x->name, el);
            if (here > effect) effect = here;
        }
    cssd_decls_free(&was);
    cssd_decls_free(&parsed);
    return effect;
}

CssomChangeEffect cssom_attribute_change_effect(lxb_dom_element_t *el, const RuleAttributeChange *change, ElementTable *reached)
{
    CssdAttributeChange c = { el, change };
    CssomChangeEffect effect = cssd_change_effect(cssd_sheet_attribute_change, &c, reached), own;

    if (effect == CSSOM_CHANGE_ANY || strcmp(change->local, "style") != 0) return effect;
    own = cssd_inline_change_effect(el, change);
    if (own != CSSOM_CHANGE_NONE) (void)element_table_put(reached, el);
    return own > effect ? own : effect;
}

typedef struct {
    lxb_dom_element_t *parent;
    lxb_dom_node_t    *node;
} CssdChildChange;

static bool cssd_has_reads(const CssdSheetParse *p, uint32_t has, lxb_dom_node_t *node)
{
    if (rule_set_has_structure(p->set, has)) return true;
    for (lxb_dom_node_t *n = node; n != NULL; n = node_next_in(n, node))
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT && rule_set_has_admits(p->set, has, lxb_dom_interface_element(n))) return true;
    return false;
}

static CssomChangeEffect cssd_sheet_child_change(const CssdSheetParse *p, const CssRuleCascadeSheet *view, void *change,
                                                 ElementTable *reached)
{
    const CssdChildChange *c = change;
    CssomChangeEffect effect = CSSOM_CHANGE_NONE, here;
    uint32_t n;
    const RuleFeature *f = rule_set_features(p->set, RULE_FEATURE_EMPTY, &n);

    for (uint32_t i = 0; i < n; i++) {
        if (f[i].rule >= view->n || !rule_feature_admits(&f[i], c->parent)) continue;
        here = cssd_feature_effect(p, view, &f[i], c->parent, false, reached);
        if (here > effect) effect = here;
    }
    f = rule_set_features(p->set, RULE_FEATURE_HAS, &n);
    for (uint32_t i = 0; i < n; i++) {
        if (f[i].rule >= view->n || !cssd_has_reads(p, i, c->node)) continue;
        /* Its argument is asked below the element it is of, or after it (selectors-4 §3.6.2 "Relative Selectors"). */
        for (lxb_dom_node_t *a = lxb_dom_interface_node(c->parent); a != NULL; a = a->parent)
            for (lxb_dom_node_t *b = a; b != NULL; b = b->prev) {
                if (b->type != LXB_DOM_NODE_TYPE_ELEMENT || !rule_feature_admits(&f[i], lxb_dom_interface_element(b))) continue;
                here = cssd_feature_effect(p, view, &f[i], lxb_dom_interface_element(b), false, reached);
                if (here > effect) effect = here;
            }
    }
    return effect;
}

CssomChangeEffect cssom_child_change_effect(lxb_dom_element_t *parent, lxb_dom_node_t *node, ElementTable *reached)
{
    CssdChildChange c = { parent, node };

    return cssd_change_effect(cssd_sheet_child_change, &c, reached);
}

CssAuthorSheets *cssom_author_sheets(lxb_dom_node_t *root)
{
    CssAuthorSheets *sheets;

    DCHECK(root != NULL && root->parent == NULL, "an author sheet set was asked for a node that is not a root");
    DCHECK(!g_collecting_sheets, "an author sheet set was asked inside an element's collection");
    g_collecting_sheets = true;
    sheets = cssd_author_sheets(root, false);
    g_collecting_sheets = false;
    layout_cost_read_sheets(sheets);
    return sheets;
}

/* A cascade build has no start to go back to: css-values-4's computed values are marked while they are derived. The
   asks of cssom_style_settle leave a derivation nothing unanswered to read, so none misses. */
static void cssd_commit_restart(void *held)
{
    (void)held;
    CHECK_FAIL("a layout question was missed inside a cascade build or a computed value's derivation, which read a "
               "query container cssom_style_settle had not asked");
}

bool cssom_match_ask(lxb_dom_element_t *el)
{
    LayoutJobCommit commit;
    bool ready;

    DCHECK(el != NULL, "an element's author match was asked for no element");
    if (!layout_job_rests_innermost() || css_cascade_pass_match_made(el)) return true;
    layout_job_commit_begin(&commit, cssd_commit_restart, NULL);
    layout_cost_open_none();
    ready = cssd_matches_run(el, true);
    layout_cost_close_none();
    layout_job_commit_end(&commit);
    return ready;
}

bool cssom_style_ask(lxb_dom_element_t *el)
{
    bool ready;

    DCHECK(el != NULL, "an element's style was asked for no element");
    if (!layout_job_rests_innermost() && !layout_job_body_open()) return true;
    ready = container_selector_extents_ask(el) && cssom_match_ask(el);
    DCHECK(ready || layout_job_allowance_spent() || layout_job_deferred() || css_cascade_pass_extent_awaited(),
           "an element's style answered \"not yet\" with no question suspended and no allowance spent, so its "
           "step's next activation would ask the same thing over the same state for ever");
    return ready;
}

bool cssom_restyled_ask(void)
{
    lxb_dom_element_t *el;

    while ((el = css_cascade_pass_let_go()) != NULL) {
        if (!cssom_style_ask(el)) return false;
        css_cascade_pass_let_go_asked();
    }
    return true;
}

void cssom_style_settle(lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent;

    if (!layout_job_body_open()) return;
    parent = css_parent_element(el);
    if (css_cascade_pass_match_made(el) && (parent == NULL || css_cascade_pass_containers_held(parent))) return;
    if (!cssom_style_ask(el)) layout_job_miss();
}

/* `el`'s cascaded style, borrowed from its cascade record and built where a shed released it. */
static CssCascadedStyle *cssd_cascaded_style_of(lxb_dom_element_t *el)
{
    CssCascadedStyle *s;

    css_computed_style_require_record();
    cssom_style_settle(el);
    s = css_cascade_pass_cascaded_ask(el);
    if (s == NULL) {
        /* A style a shed released: its collection, and any match it re-derives, is residency work. */
        bool made = css_cascade_pass_cascaded_made(el);
        LayoutJobCommit commit;

        /* What its collection walks (a select's options, for the state of one) is no answer's cost: the first of the answers
           that read the style would have it, and the others not. */
        layout_job_commit_begin(&commit, cssd_commit_restart, NULL);
        layout_cost_open_none();
        if (made) thread_work_residency_begin();
        s = cssd_cascaded_style_build(el);
        if (made) thread_work_residency_end();
        layout_cost_close_none();
        layout_job_commit_end(&commit);
    }
    layout_cost_read_style(el);
    return s;
}

/* THE CASCADE's answer for one property, from the element's cascaded style. What comes out is the cascaded
   value — the declaration that won — which is not yet the computed value and is not yet CSSOM §9's resolved
   value; css_computed_value.c owns both of those steps. NULL is "no declaration won", which css-cascade-5 §7.1
   and §7.2 are written for; §7.3's cascade-dependent keywords are discharged inside the sort. */
const char *cssom_cascaded_borrowed(lxb_dom_element_t *el, const char *name)
{
    DCHECK(g_ready, "the cascade was resolved before cssom_init built the CSS parser it parses every layer "
                    "with — the component is initialised with the DOM, so a caller reaching it first is a "
                    "component ordered ahead of the browser's own setup");
    DCHECK(el != NULL && name != NULL, "the cascade was asked to resolve with no element or no property name");
    DCHECK(!css_shorthand_is_shorthand(name),
           "a SHORTHAND was asked of the cascade, and the cascade is over LONGHANDS ONLY, so NO layer declares "
           "one: the answer would be the property's initial value with nothing to say the longhands that DID "
           "set it were never looked at. §6.6.1's getPropertyValue owns the shorthand step, and both paths that "
           "can be asked for one run it BEFORE reaching here; a third caller must run it too");
    DCHECKF((name[0] == '-' && name[1] == '-') || cssom_supported_css_property_named(name) != NULL,
            "the cascade was asked for `%s`, a name outside CSSOM §2's supported set; a block of properties drops "
            "a declaration of such a name (cssd_decls_collect_declaration), so the read can only answer NULL. "
            "Build the property, or read the supported name it stands for", name);
    return css_cascaded_style_value(cssd_cascaded_style_of(el), name);
}

char *cssom_cascaded_value(lxb_dom_element_t *el, const char *name)
{
    const char *v = cssom_cascaded_borrowed(el, name);

    return v != NULL ? cssd_strdup(v) : NULL;
}

char *cssom_cascaded_rolled_back(lxb_dom_element_t *el, const char *name, const CssRollback *replaced, unsigned n)
{
    return css_cascaded_style_rolled_back(cssd_cascaded_style_of(el), name, replaced, n);
}

bool cssom_cascaded_next(lxb_dom_element_t *el, uint32_t *at, const char **name)
{
    return css_cascaded_style_next(cssd_cascaded_style_of(el), at, name);
}

const char *cssom_cascaded_sheet(lxb_dom_element_t *el, const char *name)
{
    return css_cascaded_style_base(cssd_cascaded_style_of(el), name);
}

const char *cssom_cascaded_base(lxb_dom_element_t *el, const char *name)
{
    const char *base = cssom_cascaded_sheet(el, name);

    return base != NULL ? base : document_base_url_of(lxb_dom_interface_node(el)->owner_document);
}

bool cssom_author_declares(lxb_dom_element_t *el, const char *const *names, size_t n)
{
    CssCascadedStyle *s = cssd_cascaded_style_of(el);
    size_t i;

    for (i = 0; i < n; i++)
        if (css_cascaded_style_from_author(s, names[i])) return true;
    return false;
}

/* ---- §6.6's DECLARATIONS: where the two backings keep them, and how a member edits them ------------------- */

/* THE TEXT the block's declarations are kept as — the element's `style` content attribute, or the rule's block
   text. Both are per-flow, which is the whole reason each is where it is. OWNED, NULL for a block that declares
   nothing. */
static char *cssd_declarations_text(JSContext *ctx, JSValueConst block, size_t *plen)
{
    JSValue rule = cssd_parent_rule(ctx, block);
    lxb_dom_element_t *el;
    const char *text, *held;
    size_t len = 0;
    char *out;

    DCHECK(!cssd_flag(ctx, block, "computed"),
           "a COMPUTED declaration block's declarations were asked for as stored text, and there are none: "
           "CSSOM §7.2 states them as the resolved value of every longhand supported CSS property, which this "
           "engine "
           "computes per read (css_computed_value.h) rather than holding. Every member that can meet a computed "
           "block answers it from the resolved value before reaching here");
    *plen = 0;
    if (!JS_IsNull(rule)) {
        out = css_rule_block_text(ctx, rule, plen);
        JS_FreeValue(ctx, rule);
        return out;
    }
    JS_FreeValue(ctx, rule);
    el = cssd_owner_element(ctx, block);
    DCHECK(el != NULL,
           "a CSS declaration block has neither an owner node nor a parent CSS rule, so its declarations are "
           "kept nowhere — every creator sets exactly one of the two");
    text = style_attribute_text(el, &len, &held);
    if (!text || !len) {
        if (held) JS_FreeCString(ctx, held);
        return NULL;
    }
    out = lexbor_malloc(len + 1);
    CHECK(out != NULL, "cssom: OOM copying a declaration block's text");
    memcpy(out, text, len);
    out[len] = '\0';
    if (held) JS_FreeCString(ctx, held);
    *plen = len;
    return out;
}

/* §6.6's UPDATE STYLE ATTRIBUTE, generalized to the backing the block actually has. For an element it goes
   through setAttribute's own chokepoint, so the write is captured by the per-flow delta like every other DOM
   write; for a rule it goes through the rule record's write accessor, which is the same guarantee one component
   along. */
static void cssd_declarations_write(JSContext *ctx, JSValueConst block, const char *text, size_t len)
{
    JSValue rule = cssd_parent_rule(ctx, block);
    lxb_dom_element_t *el;

    DCHECK(!cssd_flag(ctx, block, "readOnly"),
           "a READ-ONLY declaration block was written — §6.6.1 makes every mutating member throw a "
           "NoModificationAllowedError before it reaches its steps, so a write that got here skipped that");
    if (!JS_IsNull(rule)) {
        css_rule_set_block_text(ctx, rule, text, len);
        JS_FreeValue(ctx, rule);
        return;
    }
    JS_FreeValue(ctx, rule);
    el = cssd_owner_element(ctx, block);
    DCHECK(el != NULL, "a CSS declaration block with no backing at all was written");
    style_attribute_write(ctx, el, text, len);
}

/* ---- §6.6's DECLARATIONS AS VALUES: the block's own store, over the text the two backings keep -------------
 *
 * THE BACKING ABOVE IS A SERIALIZATION, AND A SERIALIZATION IS AN OBSERVATION ALGORITHM. §6.6's serialize a
 * CSS declaration block answers what `cssText` and `getAttribute('style')` SHOW, so every rule that makes it
 * hide something makes a write that stores its output DESTROY that something — the two coincide for a
 * declaration whose value is the page's own bytes and come apart for a value no page can spell.
 *
 * THAT IS NOT A DEFECT IN THE SERIALIZER AND FIXING IT THERE IS SPEC-WRONG, which is worth stating because it
 * is the repair a reader reaches for first — emit the shorthand for the longhands that still share one
 * pending value and the overriding longhand after it, and the text round-trips. MEASURED by fetching the
 * current editor's draft of CSSOM §6.6 "CSS Declaration Blocks": the block algorithm's DECLARATION arm has no
 * skip-if-empty step at all — it serializes the declaration and appends the result to the output list
 * unconditionally, so a longhand whose value serializes to nothing is written as `name: ;`. (THE TITLE HERE
 * READ "Serializing CSS Values" AND THAT IS §6.7.2, caught by `citegen.mjs` on the first run against this
 * banner; the number was right and the title named a different section, which is the pair a reader cannot
 * check by eye and the instrument can.) And the SHORTHAND arm may not rescue it either: css-values-5's
 * "Substitution in Shorthand
 * Properties" requires a shorthand with a MIXED set of longhands to serialize as the empty string, which
 * §6.6's shorthand loop reads as "continue". Both rules are quoted in full, once, at
 * core/css/css_pending_substitution.h, which also records why an audit reports them against the wrong
 * standard; they are not re-quoted here, because N copies of one spec sentence are N chances to be stale.
 * So `margin-right: ;` is exactly what a browser writes, and the very next parse of it drops the declaration
 * whole. The standard is obeyed and the STORAGE is what must stop being that string.
 *
 * SO THE DECLARATIONS ARE KEPT AS VALUES, AND THE TEXT IS THE PROJECTION. A write serializes as before and
 * writes the backing as before — §6.6's "update style attribute" is unchanged, so `getAttribute('style')` and
 * `cssText` read byte-identically what they read before — and it additionally files the declarations
 * THEMSELVES, in both number forms, beside the bytes it wrote. The cascade's element-attached layer reads them
 * (`cssd_inline_collect`), so a lossy projection (CSSOM's six-digit numbers, Chrome's `transition: 1s` for a
 * zero duration before a delay) changes what a page reads and not what the element computes.
 *
 * IT IS A JS ARRAY ON THE BLOCK'S OWN RECORD, for the reason `cssd_taint_set`'s record states in full: an
 * ordinary property write is what the per-flow COW delta captures, so the store forks, parks and resumes for
 * free, and a malloc'd C list beside it would be state the delta does not swap.
 *
 * THE STORE IS VALIDATED BY CONTENT AND NEEDS NO INVALIDATION CALL ANYWHERE, which is the same property and
 * the same argument the unknown record below is built on. It files the PROJECTION it wrote beside the values,
 * and a read takes the values only while the backing still holds exactly those bytes. A `setAttribute('style',
 * …)`, a `cssText =` through another path, a rule's own text written elsewhere, a COW rewind that restores the
 * attribute — every one of them leaves a text the projection does not match, and the read then parses the text
 * exactly as it did before this store existed. There is no write that can leave a WRONG answer behind.
 *
 * THAT QUESTION IS ROUTING AND NOT A FALLBACK, by §C-stack's own test: delete the values store and the text
 * parse is STILL the only way to answer a block whose text the page wrote directly, because the page's own
 * `setAttribute` is a declaration list this component never saw. What a fallback would look like is a second
 * ANSWER to a question this store can answer, and there is none: where the projection matches, the text is not
 * consulted at all.
 *
 * The author cascade reads a style rule's store the same way: the emission records it per rule
 * (core/css/css_rule.h's CssRuleCascadeSheet `decls`) while the rule's block text is its projection. */
#define CSSD_DECLS_FIELD      "declarations"
/* The bytes the write that filed those declarations left in the backing — the whole of the staleness test. */
#define CSSD_DECLS_TEXT_FIELD "declarationsProjection"

/* FILE the declarations `proj` was the serialization of, or CLEAR the store when `proj` is NULL. Clearing is a
   positive statement and not an omission: a write whose bytes the backing did not keep verbatim has left a
   block this store cannot describe, and a stale array left behind would be read by the next matching
   projection. */
static void cssd_decls_store(JSContext *ctx, JSValueConst block, const CssDecls *d, const char *proj)
{
    JSValue arr;
    unsigned i;

    if (!proj) {
        JS_SetPropertyStr(ctx, block, CSSD_DECLS_FIELD, JS_UNDEFINED);
        JS_SetPropertyStr(ctx, block, CSSD_DECLS_TEXT_FIELD, JS_UNDEFINED);
        return;
    }
    arr = JS_NewArray(ctx);
    CHECK(JS_IsObject(arr),
          "cssom: the declaration block's value store could not be allocated — a dropped one would silently "
          "return the block to a backing that cannot hold a value no page can spell");
    /* Four entries per declaration rather than an object per declaration, because the four are one fact
       written in one step (as the unknown record below writes its two in one call), and because a value must
       be able to be absent: `JS_NULL` is a declaration the block holds and has no bytes for. The fourth is the
       value with its numbers exact, which the cascade reads and the CSSOM-form projection cannot give back. */
    for (i = 0; i < d->n; i++) {
        JS_DefinePropertyValueUint32(ctx, arr, i * 4u,      JS_NewString(ctx, d->v[i].name), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, arr, i * 4u + 1u,
                                     d->v[i].value ? JS_NewString(ctx, d->v[i].value) : JS_NULL, JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, arr, i * 4u + 2u, JS_NewBool(ctx, d->v[i].important), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, arr, i * 4u + 3u,
                                     d->v[i].exact ? JS_NewString(ctx, d->v[i].exact) : JS_NULL, JS_PROP_C_W_E);
    }
    JS_SetPropertyStr(ctx, block, CSSD_DECLS_FIELD, arr);
    JS_SetPropertyStr(ctx, block, CSSD_DECLS_TEXT_FIELD, JS_NewString(ctx, proj));
}

/* THE STORE, WHEN THE BACKING STILL HOLDS THE BYTES IT WAS FILED BESIDE. FALSE means the caller parses the
   text, which is every block this component has not written and every block somebody else has. */
static bool cssd_decls_load(JSContext *ctx, JSValueConst block, const char *cur, size_t curlen, CssDecls *out)
{
    JSValue arr, proj;
    const char *held;
    size_t heldlen = 0;
    uint32_t n = 0, i;
    bool same, shaped = true;

    DCHECK(out->n == 0,
           "the declaration block's value store was decoded into a list that already holds declarations — the "
           "store IS the block's declarations, so appending them to somebody else's would file one block's "
           "under another's and the round-trip check below would be asked about neither");
    proj = JS_GetPropertyStr(ctx, block, CSSD_DECLS_TEXT_FIELD);
    if (!JS_IsString(proj)) { JS_FreeValue(ctx, proj); return false; }
    held = JS_ToCStringLen(ctx, &heldlen, proj);
    JS_FreeValue(ctx, proj);
    if (!held) return false;
    /* BYTE-FOR-BYTE AND NEVER A LENGTH OR A PREFIX. The two strings are a serialization this component wrote
       and whatever the backing answers now, and the only thing that makes the store safe is that nothing but
       that exact write can produce the first. */
    same = heldlen == curlen && (curlen == 0 || memcmp(held, cur ? cur : "", curlen) == 0);
    JS_FreeCString(ctx, held);
    if (!same) return false;
    arr = JS_GetPropertyStr(ctx, block, CSSD_DECLS_FIELD);
    if (!JS_IsArray(arr)) { JS_FreeValue(ctx, arr); return false; }
    {
        JSValue len = JS_GetPropertyStr(ctx, arr, "length");

        JS_ToUint32(ctx, &n, len);
        JS_FreeValue(ctx, len);
    }
    /* THE SHAPE IS VALIDATED BEFORE ONE DECLARATION IS TAKEN, and a store that fails it is REFUSED WHOLE
       rather than read past. Refusing is a real answer and not a hole: the caller parses the backing's text,
       which is exactly what every block without a store does, so the release arm of this assert is a DEFINED
       narrower answer rather than a block with some of its declarations missing. */
    if (n % 4u != 0) shaped = false;
    for (i = 0; shaped && i + 3u < n; i += 4u) {
        JSValue jn = JS_GetPropertyUint32(ctx, arr, i);
        JSValue jv = JS_GetPropertyUint32(ctx, arr, i + 1u);
        JSValue ji = JS_GetPropertyUint32(ctx, arr, i + 2u);
        JSValue je = JS_GetPropertyUint32(ctx, arr, i + 3u);

        shaped = JS_IsString(jn) && (JS_IsString(jv) || JS_IsNull(jv)) && JS_IsBool(ji) &&
                 JS_IsString(je) == JS_IsString(jv) && (JS_IsString(je) || JS_IsNull(je));
        JS_FreeValue(ctx, jn);
        JS_FreeValue(ctx, jv);
        JS_FreeValue(ctx, ji);
        JS_FreeValue(ctx, je);
    }
    DCHECK(shaped,
           "the declaration block's value store is not a run of (name, value-or-null, important, exact value) "
           "quadruples, the exact value null exactly where the value is — "
           "the array is written in one loop by this file alone, on a record whose own slot no page can "
           "reach, so a malformed one is this component disagreeing with itself. A declaration with no NAME "
           "is one no member could ever ask for again, and a value that is neither bytes nor the stated "
           "absence of them is a third state this store has no reading for");
    if (!shaped) { JS_FreeValue(ctx, arr); return false; }
    for (i = 0; i + 3u < n; i += 4u) {
        JSValue jn = JS_GetPropertyUint32(ctx, arr, i);
        JSValue jv = JS_GetPropertyUint32(ctx, arr, i + 1u);
        JSValue ji = JS_GetPropertyUint32(ctx, arr, i + 2u);
        JSValue je = JS_GetPropertyUint32(ctx, arr, i + 3u);
        const char *name = JS_ToCString(ctx, jn);
        const char *value = JS_IsString(jv) ? JS_ToCString(ctx, jv) : NULL;
        const char *exact = JS_IsString(je) ? JS_ToCString(ctx, je) : NULL;

        CHECK(name != NULL && (value != NULL || JS_IsNull(jv)) && (exact != NULL || JS_IsNull(je)),
              "cssom: OOM reading a declaration back out of the block's value store — a dropped one would "
              "take the declaration with it, and this loop has already refused to be a partial read");
        /* APPENDED AND NOT COLLECTED, because the stored list has ALREADY been through the collapse and the
           ORDER is part of what it stores: §6.6's shorthand loop asks what sits BETWEEN two longhands, so a
           decode that re-ran the collector would answer a different serialization for the same block. */
        cssd_decls_append(out, cssd_strdup(name), value ? cssd_strdup(value) : NULL,
                          exact ? cssd_strdup(exact) : NULL, JS_ToBool(ctx, ji));
        JS_FreeCString(ctx, name);
        if (value) JS_FreeCString(ctx, value);
        if (exact) JS_FreeCString(ctx, exact);
        JS_FreeValue(ctx, jn);
        JS_FreeValue(ctx, jv);
        JS_FreeValue(ctx, ji);
        JS_FreeValue(ctx, je);
    }
    JS_FreeValue(ctx, arr);
#if APICLIENT_DEV
    /* THE ONE CHECK THIS STORE OWES AND THE ONE THAT CAN FAIL: the declarations it just handed back must
       serialize to the very projection it was filed beside. It is NOT the identity by construction — the two
       strings are produced by two different runs of `cssd_serialize_decls` over two different `CssDecls`, one
       built by a write and one decoded here — so it is exactly the encode/decode round trip, and it is asked
       where the answer is about to become a member's answer.
       IT IS TOTAL AND NOT SCOPED, AND THE COST ARGUMENT IS WHY IT CAN AFFORD TO BE: what this store REPLACED
       on every read was a full lexbor parse of the block's text, and a serialization is cheaper than that —
       so a dev read is cheaper than it was before this diff and a release read is cheaper still. A check
       scoped to blocks holding a value no page can spell would have been the population where the ANSWER is
       load-bearing and not the population where the DEFECT lives: an encode/decode disagreement is a property
       of this file's two loops and shows on any block at all.
       WHAT IT REPLACES IS `cssd_backing_assert_round_trip`, which is RETIRED and not restated: that check
       asked whether the TEXT still named every declaration, which after this diff is a question about a
       string the block does not store and whose answer is NO by design for the values the store carries. */
    {
        char *again = cssd_serialize_decls(out);
        JSValue jp = JS_GetPropertyStr(ctx, block, CSSD_DECLS_TEXT_FIELD);
        const char *want = JS_IsString(jp) ? JS_ToCString(ctx, jp) : NULL;

        DCHECKF(want != NULL && strcmp(again ? again : "", want) == 0,
                "a CSS declaration block's value store decoded to declarations that do NOT serialize back to "
                "the projection they were filed beside — `%s` against `%s`. The store and the backing are one "
                "write, so the two can only disagree if this file's encode and its decode disagree, and the "
                "store is what every §6.6.1 member now reads INSTEAD of the block's text",
                again ? again : "", want ? want : "(absent)");
        if (want) JS_FreeCString(ctx, want);
        JS_FreeValue(ctx, jp);
        free(again);
    }
#endif
    return true;
}

/* `d`'s declarations moved into `*out`. */
static void cssd_exact_declarations(CssDecls *d, CssomExactDeclarations *out)
{
    uint32_t i;

    out->n = d->n;
    if (d->n > 0) {
        out->name = calloc(d->n, sizeof *out->name);
        out->value = calloc(d->n, sizeof *out->value);
        out->important = calloc(d->n, sizeof *out->important);
        CHECK(out->name != NULL && out->value != NULL && out->important != NULL,
              "cssom: OOM handing a block's stored declarations to the cascade");
    }
    for (i = 0; i < d->n; i++) {
        out->name[i] = d->v[i].name;
        out->value[i] = d->v[i].exact;
        out->important[i] = d->v[i].important;
        d->v[i].name = d->v[i].exact = NULL;
    }
    cssd_decls_free(d);
}

bool cssom_block_exact_declarations(JSContext *ctx, JSValueConst style, const char *text, size_t len,
                                    CssomExactDeclarations *out)
{
    CssDecls d = { 0 };
    JSValue block = cssd_block_peek(ctx, style);
    bool loaded;

    DCHECK(JS_IsObject(block), "a rule's `style` is not a declaration block this file minted");
    memset(out, 0, sizeof *out);
    loaded = JS_IsObject(block) && cssd_decls_load(ctx, block, text, len, &d);
    JS_FreeValue(ctx, block);
    if (!loaded) return false;
    cssd_exact_declarations(&d, out);
    return true;
}

void cssom_text_exact_declarations(const char *text, size_t len, CssomBlockContext context, CssomExactDeclarations *out)
{
    CssDecls d = { 0 };

    DCHECK(g_ready, "a declaration block was read before cssom_init built the parser it goes through");
    memset(out, 0, sizeof *out);
    d.context = context;
    cssd_decls_from_text(text, len, &d);
    cssd_exact_declarations(&d, out);
}

void cssom_exact_declarations_free(CssomExactDeclarations *d)
{
    uint32_t i;

    for (i = 0; i < d->n; i++) { free(d->name[i]); free(d->value[i]); }
    free(d->name);
    free(d->value);
    free(d->important);
    memset(d, 0, sizeof *d);
}

/* THE BLOCK'S DECLARATIONS — the store when it still describes the backing, and a parse of the backing's text
   when it does not. Every §6.6.1 member that reads declarations goes through here, so no two of them can
   disagree about which of the two answered. */
static void cssd_declarations_read(JSContext *ctx, JSValueConst block, CssDecls *out)
{
    size_t len = 0;
    char *text = cssd_declarations_text(ctx, block, &len);

    if (!cssd_decls_load(ctx, block, text, len, out))
        cssd_decls_from_text(text, len, out);
    free(text);
}

/* THE WHOLE OF A WRITE'S STORAGE STEP: serialize, update the backing, and file the declarations beside the
   bytes that landed. THE BYTES ARE RE-READ RATHER THAN ASSUMED, because a backing may not keep what it was
   handed — `css_rule_set_block_text` re-serializes a PAGE, MARGIN or KEYFRAME rule's block through that
   context's own restriction, so what it stores is a SUBSET of what this call serialized. Filing `d` beside a
   projection the backing did not keep would make the store claim declarations the restriction removed, which
   is a wrong answer where the missing store is merely a smaller one — so a write the backing altered files
   NOTHING and that block keeps exactly the behaviour it had before this store existed. */
static void cssd_declarations_put(JSContext *ctx, JSValueConst block, const CssDecls *d)
{
    char *next = cssd_serialize_decls(d);
    size_t nlen = next ? strlen(next) : 0;
    char *back;
    size_t blen = 0;
    bool kept;

    g_declarations_put = d;
    cssd_declarations_write(ctx, block, next ? next : "", nlen);
    g_declarations_put = NULL;
    back = cssd_declarations_text(ctx, block, &blen);
    kept = blen == nlen && (nlen == 0 || memcmp(back ? back : "", next ? next : "", nlen) == 0);
    free(back);
    cssd_decls_store(ctx, block, d, kept ? (next ? next : "") : NULL);
    free(next);
}

/* §6.6.1's "let component value list be the result of parsing value for property property", asked of THE
   PARSER: the declaration `name: value` goes through exactly what a declaration in a block goes through —
   cssd_decl_take, the ONE answer to CSSOM §6.7.1 "Parsing CSS Values" — and what comes back is the canonical
   serialization of its value, or NULL.
   IT IS THE SAME FUNCTION THE READ PATH CALLS, and that is the whole of why it is not written out here. The
   version that tested `d->type != LXB_CSS_PROPERTY__UNDEF` for itself asked the same question and gave the
   other answer, so `el.style.width = "calc(100% - 20px)"` set nothing while the identical declaration in a
   `style=""` attribute set it — see cssd_decl_take for why lexbor makes every math function a `__UNDEF`.
   NULL IS "IF COMPONENT VALUE LIST IS NULL, THEN RETURN" — the whole call is abandoned and the block is left
   alone, which is what makes `style.color = 'unknown color'` leave a standing `color: red` standing. Storing
   the unparseable text instead was not a smaller version of that: the next read dropped the declaration as
   `__UNDEF` and the property came back as UNDECLARED, so the assignment silently removed a value it had no
   business touching.
   IT HAS A SECOND CALLER OUTSIDE THIS COMPONENT AND THAT IS WHY IT IS EXPORTED. CSS Conditional Rules 3
   §7.5's two-argument `CSS.supports(property, value)` ends in "and value successfully parses according to that
   property's grammar", which is this question and not a second reading of it — and its own Note pins the
   `!important` rule to the same sentence §6.7.1's Note states, so the two members must reach ONE entry or the
   second Note is obeyed in one place and not the other.
   IT ANSWERS ABOUT THE NAME IT IS GIVEN, CASE-SENSITIVELY, which is what the strcmp below is: a caller holding
   a page's spelling must resolve it through cssom_supported_css_property_named first. That is not this entry's
   business to do — §7.5 matches the property name ASCII case-insensitively against a SET before any parse, and
   folding the two into one call would make a member that failed the set test indistinguishable from one whose
   value did not parse.
   IT IS ALSO WHAT KEEPS A PROPERTY NAME FROM CARRYING A DECLARATION OF ITS OWN. This engine's block is TEXT,
   so `setProperty('a;color', 'red')` written into it would parse back as two declarations; the parse here is
   required to produce exactly ONE, named exactly `name`. §6.6.1's note that "value can not include
   !important" is the same check from the other side: a value that parsed as important is not this value.
   OWNED. In number form `form`: CSSOM's for the member's own answer, exact for the value the cascade reads. */
static char *cssd_parse_value_in(const char *name, const char *value, lxb_css_number_form_t form)
{
    lxb_css_memory_t *mem = NULL;
    lxb_css_rule_declaration_list_t *list;
    CssBuf text = { 0 };
    char *out = NULL;
    unsigned n;

    DCHECK(name != NULL && value != NULL, "a declaration's value was parsed with no property name or no value");
    /* css-fonts-4 §2.1 "Font family: the font-family property", AHEAD OF LEXBOR AND NOT AFTER IT — the one
       property in this file whose grammar is taken back from the registry, and the reason is that lexbor
       cannot express it rather than that this engine prefers its own answer.
       §2.1.1's `<font-family-name> = <string> | <custom-ident>+` admits a family name spelled as SEVERAL
       identifiers, and lexbor's `font-family` state accepts exactly ONE token per list item: after the first
       it asks for a comma or the end, so `font-family: New Century Schoolbook` is a parse failure there and a
       valid declaration in a browser. THAT IS NOT A SERIALIZATION BUG AND CANNOT BE REPAIRED DOWNSTREAM —
       `css_shorthand_validates_longhand`, the hook this file already has for a longhand grammar, runs on the
       value this call RETURNS, so it never sees a value lexbor refused. The parse is the part that has to
       move, which is why the branch is here and not there; that hook's own contract stays true, since it
       still answers FALSE for every property lexbor types.
       AND IT MUST BE THIS ENTRY RATHER THAN setProperty's, because CSSOM §6.6.1 "The CSSStyleDeclaration
       Interface"'s setProperty is not the only caller: CSS Conditional Rules 3 §7.5 "The CSS namespace, and the supports() function"'s
       two-argument `CSS.supports(property, value)` ends in "and value successfully parses according to that
       property's grammar" and asks the same question here. A branch at either caller alone would make the two
       members disagree about what a `font-family` is — and `css/css-fonts/parsing/font-family-computed.html`
       asserts both, `CSS.supports` before every one of its ten values and `getComputedStyle` after.
       THE NAME IS COMPARED CASE-SENSITIVELY BECAUSE THIS ENTRY IS, which its own paragraph below states: a
       caller holding a page's spelling has already resolved it through cssom_supported_css_property_named. */
    if (strcmp(name, "font-family") == 0) return css_var_references(value) ? cssd_strdup(value) : css_font_family_value(value);
    cssd_put_name(&text, name);
    css_buf_add(&text, ":");
    css_buf_add(&text, value);
    list = cssd_parse_block(text.s, text.n, &mem);
    if (list && list->first && list->first->next == NULL &&
        list->first->type == LXB_CSS_RULE_DECLARATION) {
        lxb_css_rule_declaration_t *d = lxb_css_rule_declaration(list->first);
        char *dname, *dvalue;

        /* §6.7.1's Note — "\"!important\" declarations are not part of the property value space and will
           therefore cause parse a CSS value to return null" — asked of the DECLARATION rather than of the
           text, because that is where lexbor records the flag and it records it for a `__UNDEF` too. */
        /* CSSOM §6.7.1 "Parsing CSS Values"' operand is a PROPERTY — this entry's own header says its one
           other caller is CSS Conditional Rules 3 §7.5's `CSS.supports(property, value)` — so the context is
           the unrestricted one and the descriptor grammar is not reachable from here. A descriptor body's
           write does not lose it: `css_rule_set_block_text` re-serializes the whole block through the rule's
           own context afterwards, which is the second of the two moments a restricted block's text is
           DECIDED. */
        if (!d->important && cssd_decl_take_in(d, text.s, text.n, CSSOM_BLOCK_UNRESTRICTED, form,
                                               &dname, &dvalue)) {
            DCHECK(dname != NULL,
                   "cssd_decl_take answered TRUE with no property name — a declaration this engine holds is "
                   "one whose name §6.6.1's set a CSS declaration compares case-sensitively, so a nameless "
                   "one could not be stored, read back or removed");
            if (strcmp(dname, name) == 0) {
                out = dvalue;
                dvalue = NULL;
            }
            free(dname);
            free(dvalue);
        }
    }
    if (mem) lxb_css_memory_destroy(mem, true);
    css_buf_free(&text);
    /* A longhand lexbor's registry does not type reached here as raw tokens; its grammar is
       core/css/css_shorthand.h's, so the value parses only if that grammar admits it. */
    if (out && css_shorthand_longhands(name, &n) == NULL && css_shorthand_validates_longhand(name)) {
        char *v = css_shorthand_longhand_value(name, out);

        free(out);
        out = v;
    } else if (out && !cssd_shorthand_pending(name, out)) {
        /* A shorthand reaches here the same way, and its grammar is its expansion's: the value parses only if
           the expansion sets its first longhand (`CSS.supports("outline", "hidden")` is false). */
        const char *const *lh = css_shorthand_longhands(name, &n);
        char *v = lh != NULL ? css_shorthand_component(name, out, lh[0], form) : NULL;

        if (lh != NULL && v == NULL) {
            free(out);
            out = NULL;
        }
        free(v);
    }
    return out;
}

char *cssom_parse_a_css_value(const char *name, const char *value)
{
    return cssd_parse_value_in(name, value, LXB_CSS_NUMBER_FORM_CSSOM);
}

char *cssom_parse_a_css_value_exact(const char *name, const char *value)
{
    return cssd_parse_value_in(name, value, LXB_CSS_NUMBER_FORM_EXACT);
}

/* §6.6.1's SET A CSS DECLARATION, over the block's declarations. Its constraints are the whole algorithm — the
   spec states no steps at all, only what must hold afterwards — and this is the second of the two algorithms
   its own note offers, which is also what both shipping engines do: the target declaration keeps the POSITION
   it had, UNLESS a declaration of the same logical property group with the other mapping logic sits after it,
   in which case it is removed and appended so that it ends up "at an index after all of those".
   That last clause is not decoration: CSS Logical §4 makes such a pair share a computed value "determined by
   cascading the declarations of both properties together as one", so leaving the target where it stood would
   set a value the very next read resolves to the other member's. Takes ownership of `value` and `exact`, its two
   number forms. */
static void cssd_decls_set(CssDecls *d, const char *name, char *value, char *exact, bool important)
{
    int at = cssd_decls_index(d, name);
    CssLogicalGroup group = CSS_LOGICAL_GROUP_NONE;
    bool physical = true, move = false;
    unsigned j;

    DCHECK(value != NULL && exact != NULL, "a write set a declaration with its value missing in a number form");
    value = cssd_math_specified(name, value, LXB_CSS_NUMBER_FORM_CSSOM);
    exact = cssd_math_specified(name, exact, LXB_CSS_NUMBER_FORM_EXACT);
    if (at >= 0) {
        group = css_logical_group_of(name, &physical);
        for (j = (unsigned)at + 1; group != CSS_LOGICAL_GROUP_NONE && j < d->n; j++) {
            bool other = true;

            if (css_logical_group_of(d->v[j].name, &other) == group && other != physical) {
                move = true;
                break;
            }
        }
        if (!move) {
            free(d->v[at].value);
            free(d->v[at].exact);
            d->v[at].value = value;
            d->v[at].exact = exact;
            d->v[at].important = important;
            return;
        }
        cssd_decls_remove_at(d, (unsigned)at);
    }
    cssd_decls_append(d, cssd_strdup(name), value, exact, important);
}

/* THE DECLARATIONS ONE WRITE DECIDED, reported back by name. §6.6.1's setProperty step 8 expands a SHORTHAND
   into its longhands, so ONE call sets N declarations and none of them is named `property` — and the caller
   that has to say something ABOUT each of them (below: which unknown the page's value left in it) cannot
   recover that list from the arguments it passed. The names are the CALLER'S OWN and the longhand table's, both
   of which outlive the call; the VALUES are read back out of the list afterwards, because `cssd_decls_set` may
   grow it and a pointer taken during the walk would dangle. */
typedef struct { const char *name[CSS_SHORTHAND_MAX_LONGHANDS]; unsigned n; } CssdSetNames;

static void cssd_set_names_add(CssdSetNames *set, const char *name)
{
    if (!set) return;
    CHECK(set->n < CSS_SHORTHAND_MAX_LONGHANDS,
          "cssom: a write set more declarations than a shorthand has longhands — the array §6.6.1's setProperty "
          "step 8 expands through is sized from that list");
    set->name[set->n++] = name;
}

/* §6.6.1's setProperty over the declarations, from its step 5 on: "Let component value list be the result of
   parsing value for property property", step 6's "If component value list is null, then return", and step 8's
   "If property is a shorthand property, then for each longhand property longhand that property maps to, in
   canonical order, follow these substeps" — whose 8.1 is "set the CSS declaration longhand with the appropriate
   value(s) from component value list". A shorthand therefore
   sets its longhands and never itself — which is the same expansion the read path does, run through the same
   two functions, so a block cannot hold a property one of them would have expanded. */
static void cssd_decls_set_property(CssDecls *d, const char *name, const char *value, bool important,
                                    CssdSetNames *set)
{
    const char *const *lh;
    char *values[CSS_SHORTHAND_MAX_LONGHANDS], *exacts[CSS_SHORTHAND_MAX_LONGHANDS];
    char *parsed, *pexact;
    unsigned n, i;

    parsed = cssd_parse_value_in(name, value, LXB_CSS_NUMBER_FORM_CSSOM);
    pexact = cssd_parse_value_in(name, value, LXB_CSS_NUMBER_FORM_EXACT);
    DCHECK((parsed == NULL) == (pexact == NULL), "a value parsed for its property in one number form only");
    if (!parsed || !pexact) { free(parsed); free(pexact); return; }
    lh = css_shorthand_longhands(name, &n);
    if (!lh) {
        cssd_decls_set(d, name, parsed, pexact, important);
        cssd_set_names_add(set, name);
        return;
    }
    CHECK(n <= CSS_SHORTHAND_MAX_LONGHANDS,
          "cssom: a shorthand's longhand list outgrew the array §6.6.1's setProperty expands through");
    /* css-values-5 "Substitution in Shorthand Properties"' pending-substitution value, on the WRITE path for
       the same reason the read path has it: §6.6.1's step 8.1 wants "the appropriate value(s) from component
       value list", and a component value list still holding an arbitrary substitution function has no
       appropriate values yet. `el.style.margin = "var(--g) 0"` and `<div style="margin: var(--g) 0">` are one
       declaration written two ways, so a branch at one of them alone would make the same bytes set four
       longhands through one door and none through the other. */
    if (cssd_shorthand_pending(name, parsed)) {
        for (i = 0; i < n; i++) {
            cssd_decls_set(d, lh[i], css_pending_make(name, parsed), css_pending_make(name, pexact), important);
            cssd_set_names_add(set, lh[i]);
        }
        free(parsed);
        free(pexact);
        return;
    }
    for (i = 0; i < n; i++) {
        values[i] = css_shorthand_component(name, parsed, lh[i], LXB_CSS_NUMBER_FORM_CSSOM);
        exacts[i] = css_shorthand_component(name, pexact, lh[i], LXB_CSS_NUMBER_FORM_EXACT);
        DCHECK((values[i] == NULL) == (exacts[i] == NULL),
               "a shorthand's expansion admitted a written value in one number form only");
        if (!values[i] || !exacts[i]) { free(values[i]); free(exacts[i]); break; }
    }
    free(parsed);
    free(pexact);
    if (i < n) {                       /* the shorthand's own grammar refused it: the call is abandoned */
        while (i > 0) { i--; free(values[i]); free(exacts[i]); }
        return;
    }
    for (i = 0; i < n; i++) {
        cssd_decls_set(d, lh[i], values[i], exacts[i], important);
        cssd_set_names_add(set, lh[i]);
    }
}

/* §6.6.1's STEPS 8 AND 9 FOR A VALUE WITH NO BYTES, which is the one write that must not go through the entry
   above: that entry's first act is step 5's parse, and an unspellable value has NOTHING TO PARSE. The world
   this runs in is the one in which that parse SUCCEEDED — the WRITE arm of the member's own fork — so asking
   the parser again would answer step 6's arm instead and the two worlds would collapse into one.
   WHAT IT STORES IS THE EMPTY STRING AND NOT NULL, AND THAT IS THE SAME ANSWER THIS BLOCK ALREADY GIVES A
   VALUE NO PAGE CAN SPELL. `cssd_value_in_decls` states the rule: NULL means the block declares the property
   NOWHERE, and this block DOES declare it. css-values-5 "Appendix A: Arbitrary Substitution Functions" /
   "Substitution in Shorthand Properties" already requires an observing API to serialize such a value as the
   empty string, and `cssd_serialize_decls` already hands `""` to the append for a pending-substitution value
   — so the empty string is this component's existing spelling of "declared, and not observable", reached by a
   second road rather than invented for one. What carries the VALUE is the block's own unknown record, keyed by
   the bytes the write stored, which is why the empty string has to be a key the record can MATCH rather than a
   value the page is told: `cssd_taint_read` compares the entry's bytes against what the block declares, and
   NULL would make that comparison refuse the very declaration it is about.
   A SHORTHAND SETS ITS LONGHANDS AND NEVER ITSELF, exactly as the entry above does and for the same reason —
   every reader of this block expands, so a block holding a shorthand is a block one of them would have
   expanded. Each longhand then carries its OWN derivation, which `cssd_write_declaration` mints per name this
   reports, and which is what keeps a branch on `marginTop` from deciding `marginLeft`. */
static void cssd_decls_set_unspellable(CssDecls *d, const char *name, bool important, CssdSetNames *set)
{
    const char *const *lh;
    unsigned n, i;

    lh = css_shorthand_longhands(name, &n);
    if (!lh) {
        cssd_decls_set(d, name, cssd_strdup(""), cssd_strdup(""), important);
        cssd_set_names_add(set, name);
        return;
    }
    CHECK(n <= CSS_SHORTHAND_MAX_LONGHANDS,
          "cssom: a shorthand's longhand list outgrew the array §6.6.1's setProperty expands through");
    for (i = 0; i < n; i++) {
        cssd_decls_set(d, lh[i], cssd_strdup(""), cssd_strdup(""), important);
        cssd_set_names_add(set, lh[i]);
    }
}

/* §6.6.1's removeProperty, steps 5 and 6: "If property is a shorthand property, for each longhand property
   longhand that property maps to" [… step 5.2 …] "Remove that CSS declaration and let removed be true", and
   step 6's "Otherwise, if property is a case-sensitive match for a property name of a CSS declaration in the
   declarations, remove that CSS declaration". The shorthand's OWN name needs no removal step, because a block
   never holds one. */
static void cssd_decls_remove_property(CssDecls *d, const char *name)
{
    const char *const *lh;
    unsigned n, i;
    int at;

    lh = css_shorthand_longhands(name, &n);
    for (i = 0; lh && i < n; i++) {
        at = cssd_decls_index(d, lh[i]);
        if (at >= 0) cssd_decls_remove_at(d, (unsigned)at);
    }
    if (lh) return;
    at = cssd_decls_index(d, name);
    if (at >= 0) cssd_decls_remove_at(d, (unsigned)at);
}

/* ---- THE UNKNOWN A DECLARATION'S VALUE CARRIES, which the declarations themselves cannot -----------------
 *
 * §6.6's DECLARATIONS ARE TEXT — the element's `style` attribute, or the rule's own block text — so a value the
 * page supplied that is UNKNOWN EXTERNAL INPUT has nowhere in them to be. Web IDL crosses one of those into a
 * `CSSOMString` argument AS ITSELF (core/idl_args.h's `idl_concolic_rule` answers IDL_CONCOLIC_CROSSES for
 * every coercing type, so opacity survives the conversion and the BODY is what owes the handling), and the body
 * that then asked C for bytes aborted at the ToString boundary. This is the side map that answers instead, and
 * it is the same decision core/dom/element.c makes one component over for an ATTRIBUTE value: Lexbor stores the
 * ToString'd bytes and the provenance is gone, so the WRITE records the unknown and the READ recovers it.
 *
 * THE BYTES ARE THE VALUE'S OWN EXAMPLE AND ARE NOT INVENTED. A concolic carries the concrete value this engine
 * COMPUTED by running the real operators on real operands (`window.innerWidth - document.documentElement.
 * clientWidth` is a real subtraction of two numbers this engine derived from CSS 2.1 §10.1 "Definition of
 * 'containing block'"'s initial containing block), so §6.6.1's step 5 parse runs on bytes the run produced
 * rather than on a placeholder — and the declaration that lands is byte-identical to the one a browser lands.
 * What would be invented is a value for an unknown with NO example, and that case does not reach here.
 *
 * THE RECORD IS KEYED BY PROPERTY NAME AND VALIDATED BY THE DECLARATION'S OWN BYTES, which is what keeps it
 * from going stale in a way no writer could be made to notice. Every entry STATES those bytes as a fact of its
 * own, written in the same call that files the unknown — so a read that finds the block no
 * longer declaring those bytes has found a record about a declaration that is gone, and answers the text. A
 * VALIDATION READ OUT OF THE UNKNOWN'S EXAMPLE IS WHAT USED TO STAND HERE AND IT WAS NOT A SECOND SPELLING OF
 * THIS ONE: `concolic_example` answers PER FLOW and withdraws itself on a path whose own branch contradicted
 * it, so the bytes went away under an entry nothing had touched — see `cssd_taint_set`. The key itself never
 * had a value component and is the same key core/dom/element.c's attribute shadow uses (the SLOT's identity,
 * nothing of what is in it); what parts the two is that an attribute has ONE writer — solver/dom_cow.h's
 * chokepoint, which fuses the value and the taint — while a declaration's text has several, so this record
 * needs a staleness test where that shadow needs none. A
 * wholesale replacement through `cssText`, through `setAttribute('style', …)` or through the rule's own text
 * therefore needs no invalidation call anywhere: there is no write that can leave a WRONG answer behind, only
 * one that leaves a silent entry. The residual is the other direction and it is SOUND: a concrete write of the
 * very same bytes through a path that does not clear (a `style` attribute rewritten to the identical string)
 * keeps an unknown alive over a value the page has since spelled out, which over-explores and never drops an
 * arm — which is the side §Solver-half's feasible-refinement rule says to err on.
 *
 * WHAT IT COVERS IS THE BLOCK THE PAGE WROTE THROUGH, AND THE CASCADE IS A NAMED RESIDUAL. §7.2's computed
 * block is a DIFFERENT block over a DIFFERENT question: its declarations are not stored anywhere, they are the
 * resolved value of every longhand, and the path to one runs `css_resolved_value` -> the computed value -> the
 * CASCADE, every step of which answers `char *`. So `el.style.setProperty('--w', w + 'px')` followed by
 * `getComputedStyle(el).getPropertyValue('--w')` answers the bytes with the domain dropped, while the same
 * read through `el.style` answers the unknown. THE NEXT DIFF makes the cascade's winning declaration able to
 * SAY it came from a block that recorded an unknown for it — `cssom_cascaded_value` reports which origin won
 * (core/css/css_cascade.h already sorts them), and the element-attached arm asks this record — after which
 * `css_resolved_value`'s "any other property" arm can derive from it exactly as its box-model arms already
 * derive from a `CssPx`'s environment facts. ITS ABSENCE SHOWS as a page whose `getComputedStyle` read of a
 * custom property it set from a viewport measurement takes one arm of a comparison where the `el.style` read
 * of the same property forks both.
 *
 * IT IS A JS OBJECT ON THE BLOCK'S OWN RECORD, so it is per-flow, snapshot-able and parkable for free: an
 * ordinary property write is what the COW delta captures, and the block itself already belongs to the flow that
 * first asked for it (both creators say so). A malloc'd C map beside it would be state the delta does not swap.
 * The record has a NULL prototype (core/idl_slots.h), which is what makes a CSS property name safe to use as a
 * key: `setProperty('__proto__', v)` would otherwise write through Object.prototype's accessor instead of
 * creating an own property. */
#define CSSD_TAINT_FIELD "declarationTaint"
/* The spec algorithm the stored bytes came out of, which solver/concolic.h requires a derivation to
   name; the LONGHAND it produced them for is appended, because one write can produce several. */
#define CSSD_TAINT_OP    "parse-a-css-value:"

static JSValue cssd_taint_record(JSContext *ctx, JSValueConst block, bool create)
{
    JSValue rec = JS_GetPropertyStr(ctx, block, CSSD_TAINT_FIELD);

    if (JS_IsObject(rec) || !create) return rec;
    JS_FreeValue(ctx, rec);
    rec = idl_slots_new(ctx);
    CHECK(JS_IsObject(rec), "cssom: the declaration block's unknown-value record could not be allocated — a "
                            "dropped one would read as a declaration whose provenance the page never supplied");
    JS_SetPropertyStr(ctx, block, CSSD_TAINT_FIELD, JS_DupValue(ctx, rec));
    return rec;
}

/* ONE ENTRY STATES TWO FACTS AND THEY ARE WRITTEN IN ONE CALL, which is solver/dom_cow.h's own rule for an
   attribute's value and its taint — "They were two calls every caller made in agreement over a key each
   computed for itself: a caller that made one and not the other left a stale taint on a fresh value". The two
   are the UNKNOWN the page's value was, and DECLARED, the bytes this write put in the block for it. */
#define CSSD_TAINT_UNKNOWN  "unknown"
#define CSSD_TAINT_DECLARED "declared"

/* Record `v` — the unknown behind the declaration named `name` — beside `declared`, THE BYTES THIS WRITE
   STORED IN THE BLOCK FOR IT. Those bytes are the entry's own fact and are NOT read back out of the unknown.
   THE BYTES USED TO BE TAKEN FROM THE UNKNOWN'S EXAMPLE AT THE READ, AND THAT WAS A LIVE DEFECT RATHER THAN
   only the thing that blocked a declaration holding an unknown with none. `concolic_example` is a PER-FLOW
   accessor: solver/concolic.h's `concolic_contradict_example` makes a value answer with NO example on a path
   whose own branch contradicted it, which is §Solver-half's forced sibling and is the central mechanism this
   engine exists to run — `decide_note_forced_arm` files it under the branched value's identity AND under its
   comparison subject's, and a value read back OUT of this record and branched on is exactly such a subject.
   So `el.style.color = x; if (el.style.color === 'blue') …` left the read on the forced arm asking a value
   that had stopped answering, after which the entry matched nothing and the member returned the BLOCK'S PLAIN
   TEXT — the example the flow had just proved wrong, handed to the page as a concrete string with the domain
   gone. The record's own header states the rule correctly ("VALIDATED BY THE DECLARATION'S OWN BYTES") and the
   mechanism read them through the one accessor entitled to withdraw them. */
static void cssd_taint_set(JSContext *ctx, JSValueConst block, const char *name, JSValueConst v,
                           const char *declared)
{
    JSValue rec, entry, bytes;
    JSAtom k;

    DCHECK(concolic_is(v),
           "a declaration's unknown was recorded with a value that is not one — this record answers "
           "§6.6.1's reads INSTEAD of the block's text, so a real string in it would be a second, "
           "unvalidated copy of a declaration the text already holds");
    DCHECK(declared != NULL,
           "a declaration's unknown was recorded without the bytes the write stored for it — those bytes are "
           "what ties the entry to THIS declaration rather than to a property name somebody has since written, "
           "so an entry without them could never be matched to the block again");
    rec = cssd_taint_record(ctx, block, true);
    entry = idl_slots_new(ctx);
    CHECK(JS_IsObject(entry),
          "cssom: a declaration's unknown-value entry could not be allocated — a dropped one would read as a "
          "declaration whose provenance the page never supplied");
    bytes = JS_NewString(ctx, declared);
    CHECK(JS_IsString(bytes),
          "cssom: OOM copying the bytes a declaration's unknown was stored as — an entry that lost them would "
          "match no declaration ever again, so the unknown would be dropped on the next read");
    JS_SetPropertyStr(ctx, entry, CSSD_TAINT_UNKNOWN, JS_DupValue(ctx, v));
    JS_SetPropertyStr(ctx, entry, CSSD_TAINT_DECLARED, bytes);
    k = JS_NewAtom(ctx, name);
    CHECK(k != JS_ATOM_NULL, "cssom: a property name could not be interned for the block's unknown record");
    JS_SetProperty(ctx, rec, k, entry);   /* consumes `entry` */
    JS_FreeAtom(ctx, k);
    JS_FreeValue(ctx, rec);
}

/* CLEAR the entry for `name`, which is what a CONCRETE write says: this declaration is no longer an unknown's.
   IT IS A SEPARATE ENTRY AND NOT A SENTINEL ARGUMENT TO THE ONE ABOVE, because the pair (no unknown, some
   declared bytes) and the pair (an unknown, no declared bytes) are both states that call would have to refuse
   at runtime, and §Fix-the-ROOT wants them unspellable instead. */
static void cssd_taint_clear(JSContext *ctx, JSValueConst block, const char *name)
{
    JSValue rec = cssd_taint_record(ctx, block, false);
    JSAtom k;

    if (!JS_IsObject(rec)) { JS_FreeValue(ctx, rec); return; }
    k = JS_NewAtom(ctx, name);
    CHECK(k != JS_ATOM_NULL, "cssom: a property name could not be interned for the block's unknown record");
    JS_DeleteProperty(ctx, rec, k, 0);
    JS_FreeAtom(ctx, k);
    JS_FreeValue(ctx, rec);
}

/* The unknown behind the declaration `name` currently declares, or JS_UNDEFINED when there is none. `declared`
   is what the BLOCK'S TEXT says that property's value is, read by the caller through its own §6.6.1 step — the
   record answers only for a declaration whose bytes are still the ones it was written about, and the bytes it
   compares are the ENTRY'S OWN, stated by the write. NOTHING HERE ASKS THE UNKNOWN ANYTHING, which is the
   property that makes the record usable by a value with no example at all; the paragraph at `cssd_taint_set`
   is why it is also a correctness rule for every value that has one. OWNED. */
static JSValue cssd_taint_read(JSContext *ctx, JSValueConst block, const char *name, const char *declared)
{
    JSValue rec = cssd_taint_record(ctx, block, false), entry, held, bytes;
    const char *stored;
    bool same;

    if (!JS_IsObject(rec) || !declared) { JS_FreeValue(ctx, rec); return JS_UNDEFINED; }
    entry = JS_GetPropertyStr(ctx, rec, name);
    JS_FreeValue(ctx, rec);
    if (!JS_IsObject(entry)) { JS_FreeValue(ctx, entry); return JS_UNDEFINED; }
    held  = JS_GetPropertyStr(ctx, entry, CSSD_TAINT_UNKNOWN);
    bytes = JS_GetPropertyStr(ctx, entry, CSSD_TAINT_DECLARED);
    JS_FreeValue(ctx, entry);
    DCHECK(concolic_is(held) && JS_IsString(bytes),
           "a declaration's unknown-value entry holds something other than an unknown and the bytes it was "
           "declared as — the entry is written in ONE call by this file alone, on a record whose own slot the "
           "page cannot reach, so a half-formed one is this component disagreeing with itself");
    stored = JS_IsString(bytes) ? JS_ToCString(ctx, bytes) : NULL;
    JS_FreeValue(ctx, bytes);
    same = stored != NULL && concolic_is(held) && strcmp(stored, declared) == 0;
    if (stored) JS_FreeCString(ctx, stored);
    if (same) return held;
    JS_FreeValue(ctx, held);
    return JS_UNDEFINED;
}

/* §6.6.1's cssText setter step 2, "Empty the declarations", applied to this record — every entry it holds is
   about a declaration that no longer exists. The reads above would already answer nothing for them; this is
   the step the spec states, run where it is stated, rather than left to the validation to absorb. */
static void cssd_taint_empty(JSContext *ctx, JSValueConst block)
{
    JSValue rec = cssd_taint_record(ctx, block, false);

    if (!JS_IsObject(rec)) { JS_FreeValue(ctx, rec); return; }
    JS_FreeValue(ctx, rec);
    JS_SetPropertyStr(ctx, block, CSSD_TAINT_FIELD, JS_UNDEFINED);
}

/* THE BYTES AND THE UNKNOWN A DECLARATION'S VALUE WRITES, which is ONE decision resolved in ONE place because
   §6.6.1's `setProperty`, its per-property IDL attributes and CSS Fonts 5 §9.1's descriptor attributes are
   three spellings of it — a second copy is a second answer to "what does a declaration store for a value the
   page could not spell". `owned` is the JS_ToCString to free. */
typedef struct { const char *bytes; JSValueConst taint; const char *owned; } CssdValue;

/* IS THIS THE ONE VALUE §6.6.1 STEP 5 HAS NO BYTES TO PARSE? — an unknown carrying NO EXAMPLE, which is a
   THIRD state of a resolved value and not a failure to resolve one. It has a name because three members ask
   it and each does something different with the answer, and because `bytes == NULL` on the resolved path used
   to be unreachable: naming the question is what keeps a reader from reading the pointer as the old "the
   resolution failed" and the two apart is what §A-PREDICATE-THAT-ANSWERS-TWO-QUESTIONS is about. A resolution
   that FAILED answers false from cssd_value and never reaches a caller holding one of these. */
static bool cssd_value_unspellable(const CssdValue *v) { return v->bytes == NULL; }

/* `member` NAMES THE §6.6.1 SPELLING THE PAGE WROTE AND `property` THE CSS PROPERTY IT WROTE IT TO, and they
   are parameters rather than anything this body could derive: THREE members answer through here, so the abort
   that used to live in this body stamped this helper's own line for all of them and named an action with no
   object. What a reader met was a correct spec claim and a remedy — "the three value writes here" — with no
   way to tell which of the three they were standing in or which property's grammar step 5 was about, and the
   property is not decoration: it is what decides whether step 5's parse is the permissive css-variables-1 §2.1
   "Custom Property Value Syntax" one or a longhand's own. Establishing it cost a lane a fetch of a third
   party's bundle.
   THE ABORT HAS MOVED OUT OF THIS BODY AND THE TWO PARAMETERS HAVE NOT, WHICH IS THE POINT RATHER THAN A
   LEFTOVER. This body now ANSWERS the no-bytes state (cssd_value_unspellable) and the MEMBER decides, so the
   crash lives at `cssd_value_unspellable_fail` and is reached only from the members that still owe the fork —
   one entry, still stamping one line, still carrying the member's own name because that is what makes the
   crash actionable from any of them. Passing them here is also what lets the DCHECK below stay: a caller that
   does not name itself cannot be told apart from one that does, whichever line the abort ends up on. */
static bool cssd_value(JSContext *ctx, JSValueConst value, const char *member, const char *property,
                       CssdValue *out)
{
    DCHECK(member != NULL && property != NULL,
           "a declaration's value was resolved without naming the §6.6.1 member that wrote it or the property "
           "it was written to — the abort this resolution feeds (cssd_value_unspellable_fail) is reached from "
           "several members and stamps one line for all of them, so a caller that does not name itself makes "
           "that crash unactionable");
    /* EVERY FIELD BEFORE THE FIRST THING THAT CAN FAIL, because the failure path is the caller's `_free`, which
       frees exactly what this struct holds and nothing else — the same rule quickjs-step.h's step states owe. */
    out->bytes = NULL;
    out->owned = NULL;
    out->taint = JS_UNDEFINED;
    if (concolic_is(value)) {
        JSValue example = concolic_example(ctx, value);

        /* AN UNKNOWN WITH NO EXAMPLE HAS NO BYTES AT ALL, and §6.6.1 step 5's "parsing value for property
           property" is over bytes — so this resolution ANSWERS that state rather than aborting on it, and the
           member decides. `bytes` stays NULL, which cssd_value_unspellable is the name of; the TAINT is the
           value itself, because the unknown is the whole of what the declaration would hold. THE ABORT THAT
           STOOD HERE IS NOT DELETED — it has moved to cssd_value_unspellable_fail below, which is the entry
           the two members that still owe this fork call, so the crash names WHICH of the three a reader is
           standing in exactly as it did before. */
        if (JS_IsUndefined(example)) {
            JS_FreeValue(ctx, example);
            out->taint = value;
            return true;
        }
        DCHECK(!JS_IsObject(example),
               "a declaration value's unknown carries an OBJECT as its concrete example — an example is the "
               "value this engine COMPUTED, so it is a primitive, and §7.1.19 ToString over an object one runs "
               "the PAGE's toString from a C activation with no flow base under it");
        out->owned = JS_ToCString(ctx, example);   /* a PRIMITIVE: §7.1.19 ToString here runs no page code */
        JS_FreeValue(ctx, example);
        if (!out->owned) return false;
        out->bytes = out->owned;
        out->taint = value;
        return true;
    }
    out->owned = JS_ToCString(ctx, value);
    DCHECK(out->owned != NULL,
           "a declaration value reached the write unconverted — its IDL declaration is what converts it, and "
           "running the page's toString from here is the drive-to-completion the flow machinery exists to "
           "avoid");
    if (!out->owned) return false;
    out->bytes = out->owned;
    return true;
}

static void cssd_value_free(JSContext *ctx, CssdValue *v) { if (v->owned) JS_FreeCString(ctx, v->owned); }

/* The crash of a member that owes §6.6.1's three-way outcome fork over a value with no bytes and is still a
   plain C activation, with nowhere to park one. `member` and `property` are parameters because an assert stamps
   the line it is written at, so the message has to name the member. In a release build it returns and the
   caller takes step 6's arm, leaving the block as it was. `shape` is borrowed (solver/concolic.h). */
static void cssd_value_unspellable_fail(JSContext *ctx, JSValueConst value, const char *member,
                                        const char *property)
{
    const char *shape = concolic_shape_c(value);

    (void)ctx;
    DFAILF("CSSOM §6.6.1 The CSSStyleDeclaration Interface's %s reached setProperty step 5, \"Let component "
           "value list be the result of parsing value for property property\", for `%s` with a value that is "
           "UNKNOWN EXTERNAL INPUT WITH NO EXAMPLE (`%s`), so there are no bytes to decide step 3's removal, "
           "step 5's parse or step 6's return. The three completions are a fork, and this member is a plain C "
           "activation with nowhere to park one. What to build: this member as a step machine asking "
           "cssd_set_run's fork over its descriptor's own name. Its absence shows as this abort "
           "at a value derived on an arm the run forced rather than observed.",
           member, property, shape ? shape : "{}");
}

/* The whole of a member's write: read the declarations, edit them, put them back — where "put them back" is
   §6.6's UPDATE STYLE ATTRIBUTE, whose step is "set an attribute value for owner node using 'style' and the
   result of SERIALIZING declaration block", generalized to the backing the block actually has.
   THE SERIALIZATION IS LOSSLESS FOR THE DECLARATIONS A PAGE CAN SPELL, AND WAS NOT BEFORE, which is why the
   block used to store an unconsolidated list instead. §6.6's serialization CONSOLIDATES — four `margin-*`
   declarations become one `margin` — and while a block held the author's shorthand unexpanded, storing that
   threw away which longhands it declared, so the very next `removeProperty('margin-top')` found nothing by that
   name. Now the declarations ARE longhands: `margin: 2px 1px 1px` parses back to exactly the four the serializer
   consolidated, so the round trip is the identity on them, and what a page reads out of `getAttribute('style')`
   is the string a browser writes there.
   THAT SENTENCE READ `LOSSLESS FOR THE DECLARATIONS` WITHOUT THE QUALIFIER AND IS REWRITTEN RATHER THAN
   DELETED, because the argument it makes is correct and a reader who re-derives it from the consolidation
   alone will re-state it unqualified. It is FALSE of a declaration whose value is one no page can spell, and
   the reason is not the consolidation at all: §6.6's serialization is an OBSERVATION algorithm and is required
   to HIDE such a value, so storing its output deletes the declaration.
   AND THE WHOLE PARAGRAPH IS NOW ABOUT THE PROJECTION RATHER THAN ABOUT THE STORAGE, which is the one thing
   that changed under it: `cssd_declarations_put` files the declarations THEMSELVES beside the bytes it wrote,
   so the serialization's faithfulness decides what a READER sees and no longer decides what the block HOLDS.
   Every sentence above stays true of `getAttribute('style')` and of `cssText`, which is what they were always
   really about; what they may no longer be read as is a claim about what survives a write. */
/* WHICH OF §6.6.1's ARMS A WRITE IS, WHICH USED TO BE A NULL POINTER ANSWERING TWO QUESTIONS. `value == NULL`
   meant REMOVE, and that is the spelling every caller reached for as `*v.bytes ? v.bytes : NULL` — correct for
   step 3, whose own words are "If value is the empty string, invoke removeProperty() with property as argument
   and return", and fatal the moment a THIRD arm existed: a declaration whose value has NO BYTES is also a call
   with no bytes to hand over, so the arm that DECLARES it and the arm that REMOVES it were one world and a
   fork over them bought nothing. The FACT (the bytes, or their absence) and the QUESTION (which arm) are now
   two things, which is §A-PREDICATE-THAT-ANSWERS-TWO-QUESTIONS' own split, and every caller states the arm it
   means. */
typedef enum {
    CSSD_WRITE_REMOVE,        /* §6.6.1 step 3, and removeProperty's own steps 5-6: the block LOSES it */
    CSSD_WRITE_VALUE,         /* §6.6.1 steps 8-9 over `value`'s bytes: step 5's parse produced them */
    CSSD_WRITE_UNSPELLABLE    /* §6.6.1 steps 8-9 over a value with NO bytes — see cssd_decls_set_unspellable */
} CssdWriteKind;

/* `taint` IS THE UNKNOWN THE PAGE'S VALUE WAS, or JS_UNDEFINED when the value was a real string — and a
   CONCRETE write is a positive statement that this declaration is nobody's unknown any more, which is why it
   clears rather than leaving the last one standing.
   EACH DECLARATION THIS WRITE DECIDED GETS ITS OWN DERIVATION AND NOT A SHARED POINTER TO THE PAGE'S VALUE.
   Step 8 expands `margin` into four longhands, and `concolic_ident_c` is what a per-flow path constraint is
   keyed by — so four declarations sharing one identity would make a branch on `marginTop` decide `marginLeft`,
   which is solver/concolic.h's own worked defect. The derivation names the algorithm that produced the bytes
   (§6.6.1 step 5's parse, and step 8's component extraction for a shorthand) TOGETHER WITH the longhand it
   produced them for, and its EXAMPLE is exactly the bytes stored — which is the record's whole validation rule
   above, so it is asserted here rather than assumed. */
/* The record for declaration `name` a write just stored as `stored`: none for a concrete `taint` (the entry is
   cleared), else a derivation over the unknown `taint` named for `name`, so two declarations one value wrote
   are two constraint keys. `unspellable` is a write that stored no bytes of the value's own. */
static void cssd_taint_file(JSContext *ctx, JSValueConst block, const char *name, const char *stored,
                            JSValueConst taint, bool unspellable)
{
    /* Measured and not capped: the operation name is half the derivation's identity, and a custom property's
       name is whatever the page wrote. */
    size_t n = sizeof CSSD_TAINT_OP - 1 + strlen(name) + 1;
    char *op;
    JSValue derived;

    if (!concolic_is(taint)) {
        cssd_taint_clear(ctx, block, name);
        return;
    }
    op = lexbor_malloc(n);
    CHECK(op != NULL, "cssom: OOM naming the derivation behind an unknown declaration value");
    memcpy(op, CSSD_TAINT_OP, sizeof CSSD_TAINT_OP - 1);
    memcpy(op + sizeof CSSD_TAINT_OP - 1, name, strlen(name) + 1);
    /* The example is the bytes the write stored, and an unspellable write stored none of the value's own:
       JS_UNDEFINED is solver/concolic.h's spelling of "no example", where the empty string the block holds
       would state a concrete value no run computed. */
    derived = concolic_builtin_hook(ctx, taint, op, unspellable ? JS_UNDEFINED : JS_NewString(ctx, stored));
    free(op);
    DCHECK(concolic_is(derived),
           "a derivation over an unknown declaration value came back as something other than an unknown — "
           "solver/concolic.h answers JS_UNINITIALIZED only for an operand that is not one, and this one was "
           "tested directly above");
    /* The stored bytes are the entry's own fact, which ties it to this declaration; the example answers per
       flow and they do not. */
    cssd_taint_set(ctx, block, name, derived, stored);
    JS_FreeValue(ctx, derived);
}

static void cssd_write_declaration(JSContext *ctx, JSValueConst block, const char *name, CssdWriteKind what,
                                   const char *value, bool important, JSValueConst taint)
{
    CssDecls d = { 0 };
    CssdSetNames set = { { NULL }, 0 };
    unsigned i;

    /* THE KIND AND THE BYTES ARE ONE STATEMENT AND THIS IS THE HALF THAT CAN GO WRONG. Exactly one of the three
       arms reads `value`, so a caller that names another and passes bytes has said two things, and a caller
       that names CSSD_WRITE_VALUE and passes none would reach the parse with nothing. */
    DCHECK((what == CSSD_WRITE_VALUE) == (value != NULL),
           "a §6.6.1 write named an arm that does not match the bytes it was given — CSSD_WRITE_VALUE is the "
           "one arm over bytes, and the other two are a declaration with none and a removal, so a kind and a "
           "value that disagree are two statements about one write");
    cssd_declarations_read(ctx, block, &d);
    switch (what) {
    case CSSD_WRITE_VALUE:       cssd_decls_set_property(&d, name, value, important, &set); break;
    case CSSD_WRITE_UNSPELLABLE: cssd_decls_set_unspellable(&d, name, important, &set);     break;
    case CSSD_WRITE_REMOVE:      cssd_decls_remove_property(&d, name);                      break;
    }
    for (i = 0; i < set.n; i++) {
        int at = cssd_decls_index(&d, set.name[i]);

        DCHECK(at >= 0 && d.v[at].value != NULL,
               "a write reported setting a declaration the list does not hold — the two are one step, and a "
               "name reported without a value is a report composed somewhere other than at the set");
        if (at < 0 || !d.v[at].value) continue;
        cssd_taint_file(ctx, block, set.name[i], d.v[at].value, taint, what == CSSD_WRITE_UNSPELLABLE);
    }
    /* §6.6.1's removeProperty steps 5 and 6 take the declaration away, so every record about it is about a
       declaration that is gone. The shorthand walk is the same one the removal made, asked of the same entry. */
    if (what == CSSD_WRITE_REMOVE) {
        const char *const *lh;
        unsigned n;

        lh = css_shorthand_longhands(name, &n);
        if (lh) for (i = 0; i < n; i++) cssd_taint_clear(ctx, block, lh[i]);
        else    cssd_taint_clear(ctx, block, name);
    }
    cssd_declarations_put(ctx, block, &d);
    cssd_decls_free(&d);
}

/* ---- the interfaces --------------------------------------------------------------------------------------- */

/* §6.6.1's NoModificationAllowedError, which every mutating member throws FIRST — before it converts anything
   and before it looks at the declarations. It is keyed on the READONLY FLAG and not on "is this computed",
   which are two different properties of a block that this engine's `mode` could not tell apart. */
static JSValue cssd_readonly_throw(JSContext *ctx)
{
    return JS_ThrowDOMException(ctx, "NoModificationAllowedError",
                                "the CSS declaration block's readonly flag is set");
}

/* magic 1 = removeProperty, 2 = getPropertyPriority; getPropertyValue is CSSD_GET_PROP_DECL */
static JSValue js_cssd_prop_op(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue block = cssd_block(ctx, this_val);
    const char *name;
    bool computed;
    JSValue r;

    if (JS_IsException(block)) return block;
    computed = cssd_flag(ctx, block, "computed");
    if (magic == 1 && cssd_flag(ctx, block, "readOnly")) {
        JS_FreeValue(ctx, block);
        return cssd_readonly_throw(ctx);
    }
    DCHECK(argc >= 1, "a §6.6.1 property member reached its body with no property name — its IDL argument is "
                      "required, so the declaration's own argument-count check should have refused the call");
    /* THE NAME, WHICH CAN BE UNKNOWN EXTERNAL INPUT. Web IDL §3.2 JavaScript type mapping crosses one into a
       `CSSOMString` argument AS ITSELF — CSSOM §3 CSSOMString makes that type "either USVString or DOMString",
       and core/idl_args.h's idl_concolic_rule answers IDL_CONCOLIC_CROSSES for every type whose conversion
       merely COERCES — so the body is what has to answer, and an unknown NAME denotes its
       own display SHAPE — a real string, stable per source. THAT IS THE HONEST ANSWER AND NOT A LUCKY ONE: all
       three members here are stated over the block's own declarations, and a shape matches no property name in
       them, so getPropertyValue reaches its last step ("Return the empty string"), getPropertyPriority reaches
       its own, and removeProperty removes nothing — which is what a browser answers for any other string that
       names no declaration. An unknown name is a question about a property this block does not have; it is not
       a question this engine failed to answer. */
    name = concolic_name_cstr(ctx, argv[0]);
    if (!name) { JS_FreeValue(ctx, block); return JS_EXCEPTION; }
    if (magic == 1) {
        /* §6.6.1's removeProperty step 3: "Let value be the return value of invoking getPropertyValue() with
           property as argument" — read BEFORE the removal, because step 8's "Return value" returns it. */
        CssDecls d = { 0 };
        char *old;
        JSValue unknown;

        cssd_declarations_read(ctx, block, &d);
        old = cssd_property_value(&d, name);
        /* The declaration's own unknown, read BEFORE the removal clears it — the value this member returns is
           the value it had, and if that value was an unknown then so is what step 8 returns. */
        unknown = cssd_taint_read(ctx, block, name, old);
        cssd_decls_free(&d);
        /* §6.6.1's step 5 — "If property is a shorthand property, for each longhand property longhand that
           property maps to" — is one edit of the declarations, made where every other edit is. The extra
           removal of the SHORTHAND'S OWN NAME that used to be here is gone with the thing that made it
           necessary: the block held the author's spelling, and now it holds the longhands §6.6 says it holds.
           THE NUMBER 4 STOOD HERE AND SO DID A TAIL READING `invoke removeProperty with longhand as argument`,
           which is a RETIRED EDITION'S WORDING — step 4 is "Let removed be false", and this step's own substeps
           now read "If longhand is not a property name of a CSS declaration in the declarations, continue" and
           "Remove that CSS declaration and let removed be true". A quotation is the half of a citation a reader
           trusts most and opens the spec for least, so one carrying words the standard no longer has is worse
           than no quotation at all. */
        cssd_write_declaration(ctx, block, name, CSSD_WRITE_REMOVE, NULL, false, JS_UNDEFINED);
        r = !JS_IsUndefined(unknown) ? unknown
          : old ? JS_NewString(ctx, old) : JS_NewStringLen(ctx, "", 0);
        free(old);
    } else if (magic == 2) {
        /* §6.6.1's getPropertyPriority. A COMPUTED block's declarations are resolved values and carry no
           important flag at all, so the answer over its whole domain is the empty string — a positive
           statement about that block, not a hole where its text would be. */
        bool important = false;

        if (!computed) {
            CssDecls d = { 0 };

            cssd_declarations_read(ctx, block, &d);
            important = cssd_property_important(&d, name);
            cssd_decls_free(&d);
        }
        r = JS_NewString(ctx, important ? "important" : "");
    } else {
        DFAIL("§6.6.1's getPropertyValue reached the plain removeProperty/getPropertyPriority body; it is "
              "CSSD_GET_PROP_DECL's step machine");
        r = JS_UNDEFINED;
    }
    JS_FreeCString(ctx, name);
    JS_FreeValue(ctx, block);
    return r;
}

/* §6.6.1's getPropertyValue over a block that is not a computed one: the declarations' own value of `name`. */
static JSValue cssd_specified_value(JSContext *ctx, JSValueConst block, const char *name)
{
    JSValue r;
    {
        CssDecls d = { 0 };
        char *v;
        JSValue unknown;

        cssd_declarations_read(ctx, block, &d);
        v = cssd_property_value(&d, name);
        /* The declaration's own unknown, when the value the page wrote was one — see the record above. It is
           asked with the bytes the block CURRENTLY declares, which is what ties the record to this declaration
           rather than to a property name that has since been written by somebody else.
           A SHORTHAND ASKED FOR BY NAME IS NOT COVERED AND THAT IS A RESIDUAL, NOT A HOLE: the block holds
           LONGHANDS (§6.6.1 step 8 expands), so each of them carries its own unknown and the shorthand `v`
           above is the four of them SERIALIZED — a value whose domain is the union of four. THE NEXT DIFF
           builds that join with solver/concolic.h's `concolic_new_derived` over the tainted longhands' values
           in canonical order, named for §6.7.2's serialize-a-CSS-value and given the assembled string as its
           example; it is the same joint the `border-spacing` arm of core/css/css_computed_value.c names from
           the read side. ITS ABSENCE SHOWS as `el.style.margin` answering a plain string while
           `el.style.marginTop` answers an unknown, on one block, after one `style.margin = w + 'px'`. */
        unknown = cssd_taint_read(ctx, block, name, v);

        cssd_decls_free(&d);
        r = !JS_IsUndefined(unknown) ? unknown
          : v ? JS_NewString(ctx, v) : JS_NewStringLen(ctx, "", 0);
        free(v);
    }
    return r;
}

/* §6.6.1's getPropertyValue and its per-property attribute getters, which "must return the result of invoking
   getPropertyValue()", as one step machine owning a layout job. A specified block answers from its
   declarations at once. A computed block answers CSSOM §9's resolved value, which for the box-model lengths and
   the insets is a used value: the element's and its ancestors' author matches (element_view_box_tests_ask) and
   then the layout the value reads (css_resolved_ask) are asked under a resting drive, one rest unit per
   activation, and the value is resolved on the same job, whose cascade record is the hold. It is a JSValue
   rather than text because a used value derived from CSS 2.1 §10.1's initial containing block carries the
   viewport's domain. */
#define CSSD_GET_STAGES(X) \
    X(CSSD_GET_MEASURE, "CSSOM §6.6.1 The CSSStyleDeclaration Interface getPropertyValue(property) and its " \
                        "attributes, over CSSOM §9's resolved value of a computed block (the box tests and the " \
                        "value's layout under a resting drive, then the value on the same job)")
enum { IDL_STEP_STAGE_BASE(CSSD_GET_STAGES) CSSD_GET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CSSD_GET_STEPS[] = { CSSD_GET_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    StyleChangeWalk *walk;   /* the style change event's walk, a cache; NULL while none is in progress */
    LayoutJob       *job;    /* owned, declared through layout_job_step_ops; NULL until a computed block is read */
} CssdGetState;

static void cssd_get_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    CssdGetState *s = st;

    v->cache(ctx, (void **)&s->walk, style_change_walk_destroy);
    v->tree(ctx, (void **)&s->job, NULL, 0, &layout_job_step_ops);
}

/* One activation of the machine for property `name`. */
static int cssd_get_run(JSContext *ctx, JSStepHdr *hdr, CssdGetState *s, const char *name, JSValue *presult)
{
    JSValue block = cssd_block(ctx, hdr->this_val);
    lxb_dom_element_t *el;
    int32_t pseudo;
    LayoutJobDrive d;
    bool matched, done = false;
    int rc;
    /* A legacy name alias reads the property it names (css-cascade-5 §3.1: "requests for the old property name
       transparently transfer to the new property name"); every other name is its own. */
    const char *canonical = cssom_supported_css_property_named(name);

    if (canonical != NULL) name = canonical;
    if (JS_IsException(block)) return JS_STEP_ABRUPT;
    if (!cssd_flag(ctx, block, "computed")) {
        *presult = cssd_specified_value(ctx, block, name);
        JS_FreeValue(ctx, block);
        return JS_STEP_DONE;
    }
    /* A computed block's declarations are the supported longhands', so any other name but a custom property's has none. */
    if ((canonical == NULL && strncmp(name, "--", 2) != 0) || !cssd_computed_has_declarations(ctx, block)) {
        JS_FreeValue(ctx, block);
        *presult = JS_NewStringLen(ctx, "", 0);
        return JS_STEP_DONE;
    }
    el = cssd_owner_element(ctx, block);
    pseudo = cssd_computed_pseudo(ctx, block);
    JS_FreeValue(ctx, block);
    /* The value is the Document's style updated by a style change event (core/animation/style_change_event.h),
       which runs before the job's first read and rests on the machine. */
    if (s->job == NULL) {
        rc = style_change_event_run_for(ctx, hdr, &s->walk, lxb_dom_interface_node(el));
        if (rc) return rc;
        s->job = layout_job_take();
    }
    /* An entry the job's fork delivers to: its arm is recorded before the drive runs again. */
    rc = layout_job_fork(ctx, hdr, s->job);
    if (rc) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(s->job);
    matched = layout_job_drive_begin_resting(&d) && element_view_box_tests_ask(lxb_dom_interface_node(el));
    /* §7.2's obj: a pseudo-element's record is the job's, so it is named again on every activation. */
    if (pseudo != 0) {
        el = css_cascade_pass_pseudo_element(el, (lxb_css_selector_pseudo_element_id_t)pseudo);
        matched = matched && cssom_match_ask(el);
    }
    while (matched && block_flow_drive_deferred(&d)) {
        if (css_resolved_ask(el, name)) {
            done = true;
            break;
        }
        DCHECK(layout_job_drive_spent(&d) || layout_job_drive_pending(&d),
               "CSSOM §9's resolved value answered \"not yet\" with no question suspended and no allowance spent, "
               "so its next activation would ask the same thing over the same state for ever");
    }
    if (done) *presult = css_resolved_value(ctx, el, name);
    layout_job_drive_end(&d);
    layout_job_leave(s->job);
    rest_unit_end();
    if (layout_job_declined(s->job)) {
        if (done) JS_FreeValue(ctx, *presult);
        *presult = JS_UNDEFINED;
        rc = layout_job_fork(ctx, hdr, s->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (!done) {
        layout_job_rested(s->job);
        return JS_STEP_YIELD;
    }
    return JS_STEP_DONE;
}

/* getPropertyValue(property). The name can be unknown external input, which crosses a CSSOMString argument as
   itself and denotes its own display shape (js_cssd_prop_op states why that is the honest answer); it is
   re-read from the invocation's own argument on every activation. */
static int js_cssd_get_property_value(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                      JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    const char *name;
    int rc;

    (void)cb_result; (void)out_cb; (void)out_argc;
    STEP_DISPATCH(CSSD_GET_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);
    STEP_ARM(CSSD_GET_MEASURE);
    DCHECK(argc >= 1, "§6.6.1's getPropertyValue reached its body with no property name — its IDL argument is "
                      "required, so the declaration's own argument-count check should have refused the call");
    name = concolic_name_cstr(ctx, argv[0]);
    if (!name) return JS_STEP_ABRUPT;
    rc = cssd_get_run(ctx, hdr, st, name, presult);
    JS_FreeCString(ctx, name);
    return rc;
}

/* A per-property attribute getter; `magic` is lexbor's property id, so the name is read back out of the
   registry rather than stored twice. */
static int js_cssd_property_get_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                     JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    const char *pname = cssd_property_name_of((uintptr_t)idl_step_magic(hdr));

    (void)argc; (void)argv; (void)cb_result; (void)out_cb; (void)out_argc;
    STEP_DISPATCH(CSSD_GET_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);
    STEP_ARM(CSSD_GET_MEASURE);
    DCHECK(pname != NULL,
           "a CSS attribute was declared with a property id the space does not have. `magic` indexes the "
           "registry's rows followed by this engine's own (cssd_property_name_of), so a NULL here is an "
           "installer and that seam disagreeing about which properties exist");
    return cssd_get_run(ctx, hdr, st, pname, presult);
}

static const IdlStepDecl CSSD_GET_PROP_DECL = {
    js_cssd_get_property_value, sizeof(CssdGetState), cssd_get_visit, NULL,
    "CSSOM §6.6.1 The CSSStyleDeclaration Interface getPropertyValue(property)", CSSD_GET_STEPS
};
static const IdlStepDecl CSSD_PROP_GET_DECL = {
    js_cssd_property_get_step, sizeof(CssdGetState), cssd_get_visit, NULL,
    "CSSOM §6.6.1 The CSSStyleDeclaration Interface camel-cased, webkit-cased and dashed attributes' getter",
    CSSD_GET_STEPS
};

/* §6.6.1's three observable completions of setProperty over a value with no bytes — read against CSSOM
 * §6.6.1 "The CSSStyleDeclaration Interface", setProperty's own list:
 *
 *   step 3 — "If value is the empty string, invoke removeProperty() with property as argument and return."
 *   step 5 — "Let component value list be the result of parsing value for property property."
 *   step 6 — "If component value list is null, then return."
 *
 * so the block gains the declaration (5 produced a list), loses it (3), or is left as it was (6); the last two
 * differ on every block that already declares the property. Outcome 0 is the declaration landing, because
 * outcome 0 is the ordinary completion (step_fork_run's numbering rule) and the page asked for the write. */
enum { CSSD_PROP_WROTE = 0, CSSD_PROP_LEFT_ALONE, CSSD_PROP_REMOVED, CSSD_PROP_OUTCOMES };

/* The predicate half of the fork's constraint key; the property is the other half, because step 5 parses "for
   property property" and one key for every property would let `el.style.height = x` decide
   `el.style.width = x`. The spelling is frozen: parked flows carry answers filed under it across sessions. */
#define CSSD_PROP_FORK_PREDICATE \
    "CSSOM §6.6.1 setProperty steps 3-6 over a value with no bytes (the property is"

/* NAMED RESIDUAL — the three completions are one property-keyed ask where step 3's is a fact about the value
 * alone. What is not covered: `el.style.height = x; el.style.width = x` asks step 3's emptiness question once
 * per property instead of once about x, so a pair of arms can hold both that x parsed as a height and that x
 * was the empty string; this keeps contradictory arms rather than dropping feasible ones. What the next diff
 * builds: two sequential binary asks — step 3's emptiness over a key naming no property, then step 5's parse
 * over this property-keyed one (core/idl_name_chain.h's shape). How its absence would show: a run's fork
 * census carries two entries whose operation strings differ only in the property name over one source
 * identity, for a document that assigned one unknown to two properties. */

/* The composed key for one property, interned in the runtime (JS_InternName), which keeps it until the runtime
   is freed. step_fork_run borrows the key until the driver reads it after the machine has returned, so it cannot
   be a C local, and a custom property's name is whatever the page wrote, so no fixed-width state field holds it.
   One interned copy spells it for every ask, so a parent's ask and its sibling's re-ask cannot differ by a
   character, and the copy is the same in every world. */
static const char *cssd_prop_fork_op(JSContext *ctx, const char *property)
{
    size_t len = sizeof CSSD_PROP_FORK_PREDICATE + strlen(property) + 2;
    char *op = malloc(len);
    const char *key;
    int wrote;

    CHECK(op != NULL, "cssom: OOM composing the constraint key of setProperty's outcome fork");
    wrote = snprintf(op, len, "%s %s)", CSSD_PROP_FORK_PREDICATE, property);
    DCHECK(wrote > 0 && (size_t)wrote == len - 1,
           "setProperty's constraint key was measured at one length and spelled at another");
    key = JS_InternName(JS_GetRuntime(ctx), op);
    free(op);
    CHECK(key != NULL, "cssom: OOM interning the constraint key of setProperty's outcome fork");
    return key;
}

/* §6.6.1 step 2: a custom property keeps the page's spelling; any other name is ASCII-lowercased and must be a
   supported CSS property, answered with the registry's own spelling (not owned). `lower` is the caller's
   buffer, at least strlen(property) + 1 bytes. NULL is step 2's "then return". */
static const char *cssd_set_property_name(const char *property, char *lower)
{
    size_t i;

    if (property[0] == '-' && property[1] == '-') return property;
    for (i = 0; property[i]; i++)
        lower[i] = (property[i] >= 'A' && property[i] <= 'Z') ? (char)(property[i] - 'A' + 'a') : property[i];
    lower[i] = '\0';
    return cssom_supported_css_property_named(lower);
}

/* §6.6.1 setProperty steps 1-10 for `property` as the caller spelled it, `value` (a converted DOMString or an
   unknown) and `priority` (NULL is the empty string). Shared by setProperty and the per-property IDL attribute
   setter, which the standard defines as "invoke setProperty() with ... no third argument". Nothing is held
   across the fork: the block, the flag, the name and the value are re-derived from own slots and this
   component's tables on every entry, and re-deriving runs none of the page's code. Returns a step code. */
static int cssd_set_run(JSContext *ctx, JSStepHdr *hdr, const char *property, JSValueConst value,
                        const char *priority, const char *member)
{
    JSValue block = cssd_block(ctx, hdr->this_val);
    char *lower;
    const char *name;
    CssdValue v;
    bool important = priority != NULL && *priority != '\0', priority_ok = true;
    int arm = CSSD_PROP_WROTE, rc;

    if (JS_IsException(block)) return JS_STEP_ABRUPT;
    if (cssd_flag(ctx, block, "readOnly")) {                      /* step 1 */
        JS_FreeValue(ctx, block);
        cssd_readonly_throw(ctx);
        return JS_STEP_ABRUPT;
    }
    lower = malloc(strlen(property) + 1);
    CHECK(lower != NULL, "cssom: OOM lowercasing a property name for setProperty step 2");
    name = cssd_set_property_name(property, lower);                /* step 2 */
    if (!name) {
        free(lower);
        JS_FreeValue(ctx, block);
        return JS_STEP_DONE;
    }
    if (!cssd_value(ctx, value, member, name, &v)) {
        free(lower);
        JS_FreeValue(ctx, block);
        return JS_HasException(ctx) ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }
    /* Step 4's "not an ASCII case-insensitive match for the string 'important'", spelled out because the
       spec's match is ASCII and a library compare is locale-dependent. It is applied after step 3 below,
       because step 3 removes whatever the priority says. */
    if (important) {
        static const char IMPORTANT[] = "important";
        size_t i;

        for (i = 0; i < sizeof(IMPORTANT); i++)
            if ((char)tolower((unsigned char)priority[i]) != IMPORTANT[i]) break;
        priority_ok = i == sizeof(IMPORTANT);
    }
    if (!cssd_value_unspellable(&v)) {
        /* Bytes decide the arm and nothing is asked. NAMED RESIDUAL: an unknown that has an example answers
           step 3 from that example, which is the arm this flow's real session takes and narrower than the
           spec. What the next diff builds: step 3's emptiness as its own binary ask (the residual above). How
           its absence would show: a block never loses a declaration to an unknown whose example is non-empty. */
        if (!*v.bytes)
            cssd_write_declaration(ctx, block, name, CSSD_WRITE_REMOVE, NULL, false, v.taint);
        else if (priority_ok)
            cssd_write_declaration(ctx, block, name, CSSD_WRITE_VALUE, v.bytes, important, v.taint);
        goto done;
    }
    /* The state is complete-or-empty at the ask: the sibling's snapshot is taken here and every local is
       re-derived on re-entry. The operand is the unknown the page assigned (cssd_value's `taint`). `real` is
       unstated because a value with no example has no bytes to run step 3 or step 5 on. */
    rc = step_fork_run(ctx, hdr, v.taint, cssd_prop_fork_op(ctx, name), CSSD_PROP_OUTCOMES, JS_OUTCOME_REAL_UNSTATED,
                       &arm);
    if (rc) {
        free(lower);
        cssd_value_free(ctx, &v);
        JS_FreeValue(ctx, block);
        return rc;
    }
    DCHECKF(arm >= 0 && arm < CSSD_PROP_OUTCOMES,
            "%s was answered with outcome %d, which is not one of setProperty's three completions — the arm "
            "comes from the flow's own decision vector, so this engine and that record disagree about how many "
            "worlds the member has",
            member, arm);
    /* Step 6's world touches nothing; so does step 5's when step 4 refused the priority, since step 4 returns
       before the parse whatever the value would have parsed as. */
    if (arm == CSSD_PROP_REMOVED)
        cssd_write_declaration(ctx, block, name, CSSD_WRITE_REMOVE, NULL, false, v.taint);
    else if (arm == CSSD_PROP_WROTE && priority_ok)
        cssd_write_declaration(ctx, block, name, CSSD_WRITE_UNSPELLABLE, NULL, important, v.taint);
done:
    free(lower);
    cssd_value_free(ctx, &v);
    JS_FreeValue(ctx, block);
    return JS_STEP_DONE;
}

/* The two members own nothing across an entry, so their state is empty and its visit names nothing. */
static void cssd_set_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

#define CSSD_SET_STAGES(X)                                                                                     \
    X(CSSD_SET_RUN, "CSSOM §6.6.1 setProperty steps 1-10 (the readonly check, the name, the value, and which "  \
                    "of step 3's, step 6's and step 8's completions this world reached)")
enum { IDL_STEP_STAGE_BASE(CSSD_SET_STAGES) CSSD_SET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CSSD_SET_STEPS[] = { CSSD_SET_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_cssd_set_property(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                                JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    const char *name, *priority = NULL;
    int rc;

    (void)state; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* this machine makes no request that delivers a value */
    *presult = JS_UNDEFINED;
    STEP_DISPATCH(CSSD_SET_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);
    STEP_ARM(CSSD_SET_RUN);
    DCHECK(argc >= 2, "§6.6.1's setProperty reached its body without the two arguments its IDL requires — Web "
                      "IDL §3.6 Overload resolution algorithm's argument count should have refused the call");
    /* The name denotes its shape when it is unknown, as at getPropertyValue. */
    name = concolic_name_cstr(ctx, argv[0]);
    if (!name) return JS_STEP_ABRUPT;
    /* The priority's unknown has nowhere to keep its domain: step 4 decides one bit on a declaration. */
    if (argc >= 3 && concolic_is(argv[2]))
        DFAILF("CSSOM §6.6.1 The CSSStyleDeclaration Interface's setProperty step 4 tests the PRIORITY argument "
               "of a write to the property `%s` against the string \"important\", and this one is UNKNOWN "
               "EXTERNAL INPUT (`%s`). The two outcomes are two worlds — the declaration is written important, "
               "or step 4 returns and the block is left as it was. What is missing is an outcome fork over the "
               "ASCII case-insensitive match, asked through quickjs-step.h's step_fork_run beside this "
               "machine's value fork. Its absence would show as a page that reads its priority out of injected "
               "state exploring neither arm.",
               name, concolic_shape_c(argv[2]) ? concolic_shape_c(argv[2]) : "{}");
    /* Web IDL §3.6 step 16.2 and step 15.4.2 both make an absent optional argument "missing", and this
       member's IDL default is "" — so a short argc and an `undefined` slot are both the empty priority, never
       the string "undefined". */
    if (argc >= 3 && !JS_IsUndefined(argv[2])) {
        priority = JS_ToCString(ctx, argv[2]);
        if (!priority) { JS_FreeCString(ctx, name); return JS_STEP_ABRUPT; }
    }
    rc = cssd_set_run(ctx, hdr, name, argv[1], priority, "setProperty");
    JS_FreeCString(ctx, name);
    if (priority) JS_FreeCString(ctx, priority);
    return rc;
}

static int js_cssd_property_set(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                                JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    const char *pname = cssd_property_name_of((uintptr_t)idl_step_magic(hdr));

    (void)state; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* this machine makes no request that delivers a value */
    *presult = JS_UNDEFINED;
    STEP_DISPATCH(CSSD_SET_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);
    STEP_ARM(CSSD_SET_RUN);
    /* Web IDL §3.7.6 Attributes' setter has no §3.6 argument-count check, so a `.set.call(el.style)` arrives
       with argc 0 and V undefined, as core/idl_args.c's plain setter path answers; more than one is the
       declaration and the dispatch disagreeing about the member's shape. */
    DCHECK(argc <= 1,
           "§6.6.1's per-property IDL attribute setter reached its body with more than one argument — a setter "
           "is declared with one position, so a longer vector is the declaration and the dispatch disagreeing");
    DCHECK(pname != NULL,
           "a CSS attribute was declared with a property id the space does not have. `magic` indexes the "
           "registry's rows followed by this engine's own (cssd_property_name_of), so a NULL here is an "
           "installer and that seam disagreeing about which properties exist");
    /* `[LegacyNullToEmptyString]` is on the type, so `el.style.color = null` arrives as the empty string. */
    return cssd_set_run(ctx, hdr, pname, argc > 0 ? argv[0] : JS_UNDEFINED, NULL,
                        "per-property IDL attribute setter");
}

static const IdlStepDecl CSSD_SET_PROPERTY_DECL = {
    js_cssd_set_property, 0, cssd_set_visit, NULL,
    "CSSOM §6.6.1 The CSSStyleDeclaration Interface setProperty(property, value, priority)", CSSD_SET_STEPS, 0, NULL
};
static const IdlStepDecl CSSD_PROP_SET_DECL = {
    js_cssd_property_set, 0, cssd_set_visit, NULL,
    "CSSOM §6.6.1 The CSSStyleDeclaration Interface's per-property IDL attribute setter", CSSD_SET_STEPS, 0, NULL
};

/* ---- CSSOM §6.6.1's THREE PER-PROPERTY PARTIAL INTERFACES ---------------------------------------------------
 *
 * §6.6.1 The CSSStyleDeclaration Interface declares THREE partial interfaces on CSSStyleProperties — one per
 * SPELLING of the same property — and this engine installed one of them, so `element.style["font-size"]` was
 * undefined in a browser that has it:
 *   - the CAMEL-CASED attribute, "for each CSS property property that is a supported CSS property", named by
 *     running the CSS property to IDL attribute algorithm for property;
 *   - the WEBKIT-CASED attribute, "for each CSS property property that is a supported CSS property and that
 *     begins with the string -webkit-", named by that same algorithm "with the lowercase first flag set";
 *   - the DASHED attribute, "for each CSS property property that is a supported CSS property, except for
 *     properties that have no "-" (U+002D) in the property name", "where dashed attribute is property".
 *
 * THREE FUNCTIONS AND NOT ONE LOOP WITH THREE `if`s, because the spec states three partial interfaces and each
 * one is a contract that can be absent on its own: an installer that is never called is a partial interface
 * this engine does not have, and one function per partial is what makes that visible from outside — to a reader
 * and to engine/idlgen.mjs's gap audit, which names these three by their own names and reports the day one of
 * them stops being called. A single loop can lose a spelling silently inside itself.
 *
 * ALL THREE ANSWER THROUGH CSSD_PROP_GET_DECL / CSSD_PROP_SET_DECL, whose `magic` is lexbor's property
 * id, which is exactly what §6.6.1 asks for and is why no inverse algorithm is written here. The getter of a
 * webkit-cased attribute must invoke getPropertyValue "with the argument being the result of running the IDL
 * attribute to CSS property algorithm ... with the dash prefix flag set" — that inverse exists to recover the
 * property name from the ATTRIBUTE name, and this engine never lost it: the id names the registry row, so the
 * property name is read back rather than reconstructed. Writing the inverse would be a second derivation free
 * to disagree with the first. */

/* CSSOM §2 Terminology: "The term supported CSS property refers to a CSS property that the user agent
   implements, INCLUDING ANY VENDOR-PREFIXED PROPERTIES, but excluding custom properties." Lexbor's registry IS
   that set for this engine, minus its two non-property rows: `LXB_CSS_PROPERTY__UNDEF` is its "no property"
   sentinel and `LXB_CSS_PROPERTY__CUSTOM` is the custom-property marker CSSOM §2 excludes by name.
   WHAT STOOD HERE WAS THE OPPOSITE OF CSSOM §2 ON BOTH COUNTS. It skipped every name beginning with "-" — a
   vendor-prefixed property, which CSSOM §2 says IS supported and CSSOM §6.6.1 gives two spellings of — and it started the
   walk at id 1, so lexbor's custom-property marker was installed as an IDL attribute literally spelled
   `#сustom` (with a Cyrillic С, and a `length` field that disagrees with its own bytes: the one row in the
   registry whose declared length is not its strlen). A member no browser has, on the prototype of every
   declaration block in the engine. */
static bool cssom_supported_css_property(uintptr_t id, const lxb_css_entry_data_t *e)
{
    DCHECK(e != NULL && e->name != NULL, "lexbor's property registry answered a row with no name");
    if (id == LXB_CSS_PROPERTY__UNDEF || id == LXB_CSS_PROPERTY__CUSTOM)
        return false;
    DCHECK(e->name[0] != '#',
           "a lexbor property row spells a MARKER rather than a property name — CSSOM §2 Terminology's two "
           "exclusions are the ids above, and this registry has grown a third that would install as a member");
    DCHECK(e->length == strlen((const char *)e->name),
           "a lexbor property row's declared length is not its own strlen, so an IDL attribute name derived "
           "from it would be truncated or would read past the row");
    /* lexbor's grammar for a property the followed Chrome does not ship (`hanging-punctuation`) supports none here. */
    return css_shipped_property_is((const char *)e->name);
}

/* CSSOM §2 Terminology's SUPPORTED CSS PROPERTY SET, ASKED BY NAME — the same question the row predicate above
 * answers, reached from the other end, and reached through it rather than beside it so this engine has ONE
 * answer to what it supports. §6.6.1's per-property IDL attributes walk the registry and ask the predicate per
 * row; CSS Conditional Rules 3 §7.5's `CSS.supports(property, value)` holds a name and asks about that one.
 * Two entries deciding the same set could disagree, and the disagreement would read as a page bug: an
 * `el.style.width` that exists beside a `CSS.supports("width","5px")` that is false.
 *
 * THE MATCH IS ASCII CASE-INSENSITIVE, which is what §7.5 asks for ("an ASCII case-insensitive match for any
 * defined CSS property that the UA supports") and what lexbor's own lookup does — its static hash is entered
 * through the lowercasing probe, so `WIDTH` and `width` reach one row. Nothing else is normalised, which is
 * the whole of §7.5's first Note: a leading space is not whitespace to be trimmed here, it is part of the name
 * being matched, so `" width"` is in no registry row and this answers NULL.
 *
 * IT RETURNS THE REGISTRY'S OWN SPELLING rather than a boolean, because the caller's next act is a parse and
 * cssom_parse_a_css_value compares the parsed declaration's name CASE-SENSITIVELY. Handing that entry the
 * page's `WIDTH` would answer false for a property this one just said is supported — the two-entry
 * disagreement above, one call apart. NOT OWNED: it points into lexbor's static registry, which outlives every
 * caller. NULL is "not a supported CSS property", which for a CUSTOM property is the right answer and not a
 * miss: §2 excludes custom properties from the set by name, and §7.5 asks about them in its own separate
 * clause. */
/* ---- CSSOM §6.6.1's PROPERTY ID SPACE, WHICH IS THIS ENGINE'S AND NOT THE REGISTRY'S -----------------------
 *
 * §6.6.1's three per-property installers walk a SPACE rather than asking about a name they hold, and every one
 * of them walked lexbor's ids — so the thirty-nine properties this engine implements and the registry does not
 * carry had no id to be installed under, and `el.style.transform` was not an accessor at all. The space is
 * therefore the registry's ids FOLLOWED BY this engine's own, and the accessors' `magic` indexes the whole of
 * it.
 *
 * WHY IDS ABOVE THE REGISTRY'S MAXIMUM ARE SAFE HERE, WHICH IS A QUESTION ABOUT BOUNDARIES AND NOT ABOUT
 * ARITHMETIC. Lexbor's `LXB_CSS_PROPERTY__LAST_ENTRY` MOVES on a vendor bump, so every engine-side id shifts
 * with it. That is harmless for an id that lives only inside one process and FATAL for one that crosses a
 * boundary whose two ends were built at different revisions — a parked flow's snapshot, a store record, a
 * mojom field, a census row a driver parses — where it would be the stale-coordinate defect with a number on
 * it. IT IS ESTABLISHED AND NOT ASSUMED, by three greps rather than by reasoning about intent:
 *   every use of a lexbor property id in `engine/host` is in THIS FILE (`git grep -n
 *     "lxb_css_property_id\|LXB_CSS_PROPERTY__LAST_ENTRY\|property_by_id" -- engine/host`);
 *   no persisted or serialized record names one (`git grep -ni "property_id\|propId\|cssPropId" --
 *     engine/host/solver` is EMPTY);
 *   and the only place an id reaches a JS object is as an accessor's `magic`, installed by
 *     `cssom_install_proto`, which is a `realm_declare_intrinsic` — so it is rebuilt from these tables at
 *     every realm creation and no two realms can disagree about it.
 * A later reader will re-ask this, which is why the commands are here rather than the conclusion alone.
 *
 * THE OWN LIST IS BUILT FROM THE OWNERS AND NEVER TYPED. Each of the three sources answers for the properties
 * IT owns the grammar of, exactly as `cssom_supported_css_property_named` asks them, so there is no fourth
 * list to drift: this array holds POINTERS to the owners' own static names and copies nothing. It is deduped
 * because a name in two sources would otherwise take two ids and install one attribute twice. */
static const char *g_own[CSSD_OWN_MAX];
static unsigned    g_own_n;

static void cssd_own_add(const char *name)
{
    unsigned i;

    /* A name the REGISTRY carries is not this engine's own, and admitting one would be one property with two
       ids — the registry is asked first everywhere, so the second would be unreachable and its attribute a
       silent duplicate. This file already asserts the same thing for its initial-value table. */
    if (lxb_css_property_by_name((const lxb_char_t *)name, strlen(name)) != NULL) return;
    for (i = 0; i < g_own_n; i++)
        if (strcmp(g_own[i], name) == 0) return;
    CHECK(g_own_n < CSSD_OWN_MAX,
          "cssom: this engine's own supported-property list outgrew its array. It is built from the components "
          "that own the grammars, so growing past the bound means a component gained properties rather than "
          "that the bound was wrong — raise it rather than dropping a member, because a dropped one is a "
          "property a page can declare and CSSOM says does not exist");
    g_own[g_own_n++] = name;
}

/* The engine's own supported properties, collected once per agent from the three components that own them. */
static void cssd_own_init(void)
{
    unsigned i;
    const char *n;

    g_own_n = 0;
    for (i = 0; i < sizeof(CSSD_INITIAL_UNREGISTERED) / sizeof(CSSD_INITIAL_UNREGISTERED[0]); i++)
        cssd_own_add(CSSD_INITIAL_UNREGISTERED[i].name);
    for (i = 0; i < CSS_BACKGROUND_SHORTHAND_N; i++)
        cssd_own_add(CSS_BACKGROUND_SHORTHAND_LONGHANDS[i]);
    for (i = 0; i < CSS_MASK_SHORTHAND_N; i++)
        cssd_own_add(CSS_MASK_SHORTHAND_LONGHANDS[i]);
    for (i = 0; i < CSS_ANIMATION_LONGHAND_N; i++)
        cssd_own_add(CSS_ANIMATION_SHORTHAND_LONGHANDS[i]);
    for (i = 0; i < CSS_TRANSITION_SHORTHAND_N; i++)
        cssd_own_add(CSS_TRANSITION_SHORTHAND_LONGHANDS[i]);
    for (i = 0; (n = css_shorthand_name_at(i)) != NULL; i++)
        cssd_own_add(n);
    css_property_consumer_assert(g_own, g_own_n);
    {
        const char *names[LXB_CSS_PROPERTY__LAST_ENTRY];
        unsigned count = 0;

        for (i = 0; i < LXB_CSS_PROPERTY__LAST_ENTRY; i++) {
            const lxb_css_entry_data_t *e = lxb_css_property_by_id(i);

            if (cssom_supported_css_property(i, e)) names[count++] = (const char *)e->name;
        }
        css_property_consumer_assert(names, count);
    }
}

/* ONE ID, ONE NAME — the seam every consumer of the space goes through, so the registry's rows and this
   engine's own are told apart in exactly one place. NULL for an id outside the space and for a registry row
   CSSOM §2 excludes, which is what the installers' `continue` reads. */
static const char *cssd_property_name_of(uintptr_t id)
{
    if (id < LXB_CSS_PROPERTY__LAST_ENTRY) {
        const lxb_css_entry_data_t *e = lxb_css_property_by_id(id);

        return cssom_supported_css_property(id, e) ? (const char *)e->name : NULL;
    }
    DCHECK(id - LXB_CSS_PROPERTY__LAST_ENTRY < g_own_n,
           "a CSS property id was resolved past the end of this engine's own list — the space is the "
           "registry's ids followed by `g_own`, and an id past both is an installer and this seam disagreeing "
           "about how many properties there are");
    return g_own[id - LXB_CSS_PROPERTY__LAST_ENTRY];
}

/* The whole space's extent. */
static uintptr_t cssd_property_id_end(void)
{
    return (uintptr_t)LXB_CSS_PROPERTY__LAST_ENTRY + g_own_n;
}

/* The `k`th spelling every §6.6.1 installer walks: each id's own name, then lexbor's css-cascade-5 §3.1 legacy
   name aliases, each under the id of the property it aliases ("requests for the old property name transparently
   transfer to the new property name"). `*id` is the property's; NULL for an excluded row, and past the last
   with `*end` set. */
static const char *cssd_property_spelling(uintptr_t k, uintptr_t *id, bool *end)
{
    const lxb_css_data_t *alias;

    *end = false;
    if (k < cssd_property_id_end()) {
        *id = k;
        return cssd_property_name_of(k);
    }
    alias = lxb_css_property_alias_at(k - cssd_property_id_end());
    if (alias == NULL) {
        size_t lexbor_n = 0, j;
        const char *row, *target, *own;

        while (lxb_css_property_alias_at(lexbor_n) != NULL) lexbor_n++;
        row = css_legacy_name_alias_at(k - cssd_property_id_end() - lexbor_n, &target);
        if (row == NULL) {
            *end = true;
            return NULL;
        }
        /* Compat §3.4.1's aliases the engine honours, each under its own property's id. */
        own = cssd_host_alias_target(row);
        if (own == NULL) return NULL;
        for (j = 0; j < g_own_n; j++)
            if (g_own[j] == own || strcmp(g_own[j], own) == 0) {
                *id = LXB_CSS_PROPERTY__LAST_ENTRY + j;
                return row;
            }
        DFAIL("a legacy name alias resolved to an engine-owned property with no id in this engine's own list");
        return NULL;
    }
    DCHECK(alias->unique > LXB_CSS_PROPERTY__CUSTOM && alias->unique < LXB_CSS_PROPERTY__LAST_ENTRY &&
               cssd_property_name_of(alias->unique) != NULL,
           "a lexbor legacy name alias names no supported property of the registry");
    *id = alias->unique;
    return (const char *)alias->name;
}

const char *cssom_supported_css_property_named(const char *name)
{
    const lxb_css_entry_data_t *e;
    const char *own;
    unsigned i;

    DCHECK(name != NULL, "CSSOM §2's supported CSS property set was asked about no name at all — the empty "
                         "string is a real question with the answer NO, and the absence of a name is a caller "
                         "that never took one");
    e = lxb_css_property_by_name((const lxb_char_t *)name, strlen(name));
    if (e != NULL && cssom_supported_css_property(e->unique, e)) {
        DCHECK(e->name != NULL, "lexbor's property registry answered a supported row with no name");
        return (const char *)e->name;
    }
    /* AND THE PROPERTIES THIS ENGINE IMPLEMENTS THAT THE VENDORED REGISTRY DOES NOT CARRY, which the registry
       alone cannot answer for and which this set is NOT allowed to exclude.
       CSSOM §2 defines the term in one sentence — "The term supported CSS property refers to a CSS property
       that the user agent implements, including any vendor-prefixed properties, but excluding custom
       properties" — and the USER AGENT IS THIS ENGINE, not the parser it embeds. Reading the set off
       `lxb_css_property_by_name` alone answered for the LIBRARY instead, which is the defect class this file
       is now the worked example of: A CAPABILITY PREDICATE DERIVED FROM A VENDORED REGISTRY ANSWERS FOR THE
       LIBRARY AND NOT FOR THE ENGINE THAT EXTENDS IT. It is worth stating in those words because the
       population it got wrong is not a corner: it is every property this engine implements itself — the four
       `border-*-width`, the four `border-*-style`, `border-spacing`, `caption-side`, `table-layout`,
       `transform`, the eight background longhands — which is the same set a
       separate hunt found holding page-held abort switches, and that coincidence is a fact about the
       architecture rather than about either defect.
       WHAT IT COST WAS A SILENT WRONG ANSWER AND NOT A REFUSAL, which is why it outranks the read it also
       breaks. §7.5's setProperty asks this set BEFORE it parses anything, so a NULL here made
       `el.style.setProperty("transform", …)` return having set nothing, and CSSOM §6.6.1's per-property IDL
       attributes are installed by walking the registry BY ID, so `el.style.transform = x` was not an accessor
       at all: it created an ordinary own property that reached no declaration block, changed nothing, and READ
       BACK AS IF IT HAD WORKED. A page that writes a style and reads it back then diverges from the browser
       with NO CRASH, so the forcing function never fires and every branch behind it explores a world the page
       is not in.
       EACH SOURCE IS ASKED OF THE COMPONENT THAT OWNS IT, and there is no fourth list here: a set assembled by
       re-typing its members is the copy that drifts, and this file already asserts that a name in its own
       table which lexbor ALSO carries is one fact with two sources. The registry is still asked FIRST, so a
       property lexbor types keeps its canonical spelling from the row that types it. */
    for (i = 0; i < sizeof(CSSD_INITIAL_UNREGISTERED) / sizeof(CSSD_INITIAL_UNREGISTERED[0]); i++)
        if (strcmp(CSSD_INITIAL_UNREGISTERED[i].name, name) == 0)
            return CSSD_INITIAL_UNREGISTERED[i].name;
    /* css-backgrounds-3 §2.10's eight, whose grammars core/css/css_background_shorthand.h owns. They are NOT
       in the table above and are asked of that component instead — so a set built from that table alone would
       have been short by exactly the eight this engine most obviously implements.
       THE REASON THIS LINE USED TO GIVE FOR THEIR ABSENCE — `an initial value is a fact a property has
       whether or not anything asks for it, and nothing asks these for one` — had a second half that was
       already false when it was written: THIS LOOP is what makes a page ask. It puts all eight in the engine's own
       supported set, so §6.6.1 installs `backgroundImage` and the rest as IDL attributes, and every one of
       those reads went to `cssom_initial_value`, got NULL, and came back as the EMPTY STRING. The initial
       values are stated now — by the owner, read through `css_background_shorthand_initial` — so the set here
       and the values there come from one place and the sentence has nothing left to be right about. */
    for (i = 0; i < CSS_BACKGROUND_SHORTHAND_N; i++)
        if (strcmp(CSS_BACKGROUND_SHORTHAND_LONGHANDS[i], name) == 0)
            return CSS_BACKGROUND_SHORTHAND_LONGHANDS[i];
    /* css-masking-1's eight, asked of the component that owns their grammars. */
    for (i = 0; i < CSS_MASK_SHORTHAND_N; i++)
        if (strcmp(CSS_MASK_SHORTHAND_LONGHANDS[i], name) == 0)
            return CSS_MASK_SHORTHAND_LONGHANDS[i];
    /* CSS Animations 1 §4's eight, asked of the component that owns their grammars. */
    for (i = 0; i < CSS_ANIMATION_LONGHAND_N; i++)
        if (strcmp(CSS_ANIMATION_SHORTHAND_LONGHANDS[i], name) == 0)
            return CSS_ANIMATION_SHORTHAND_LONGHANDS[i];
    /* CSS Transitions' five, asked of the component that owns their grammars. */
    for (i = 0; i < CSS_TRANSITION_SHORTHAND_N; i++)
        if (strcmp(CSS_TRANSITION_SHORTHAND_LONGHANDS[i], name) == 0)
            return CSS_TRANSITION_SHORTHAND_LONGHANDS[i];
    /* And the SHORTHANDS core/css/css_shorthand.h expands, asked of that component rather than listed here. */
    own = css_shorthand_property_named(name);
    if (own != NULL) return own;
    /* Compat §3.4.1's legacy name aliases of those properties answer for the property they alias. */
    return cssd_host_alias_target(name);
}

/* An IDL attribute name is bounded by the property name it comes from, since §6.6.1's algorithm only ever
   DROPS characters and the dashed spelling IS the property name. Sized well past lexbor's longest row so the
   DCHECK below states the invariant rather than guarding a real edge; the version of this loop that
   `continue`d past an over-long name would have dropped a member of a browser's surface without a word. */
#define CSSOM_IDL_ATTRIBUTE_MAX 64

/* CSSOM §6.6.1 The CSSStyleDeclaration Interface's CSS PROPERTY TO IDL ATTRIBUTE algorithm, "optionally with a
   lowercase first flag set", step for step:
     1. Let output be the empty string.        2. Let uppercase next be unset.
     3. If the lowercase first flag is set, remove the first character from property.
     4. For each character c in property: if c is "-" (U+002D), let uppercase next be set; otherwise, if
        uppercase next is set, let uppercase next be unset and append c converted to ASCII uppercase to output;
        otherwise, append c to output.
     5. Return output.
   Step 3 is what the flag's NAME describes rather than what the step does — it removes a character, and the
   lowercase first is the CONSEQUENCE, because the removed character is the "-" that would otherwise have set
   uppercase next. `-webkit-transform` is the spec's own worked example: with the flag it is `webkitTransform`,
   without it `WebkitTransform`, and §6.6.1 says a user agent supporting that property has BOTH. */
/* IT TAKES THE NAME AND NOT A REGISTRY ROW, because a property this ENGINE implements has no row — and §6.6.1
   runs "For each CSS property property that is a supported CSS property" — the doubled word is the spec's own,
   the second being its variable — and CSSOM §2 defines that set as one the USER AGENT implements rather than
   one the vendored parser types. */
static void cssom_css_property_to_idl_attribute(const char *property, bool lowercase_first,
                                                char *out, size_t cap)
{
    size_t i = 0, j = 0, len = strlen(property);
    bool uppercase_next = false;

    DCHECK(len > 0, "§6.6.1's algorithm was run for a property with no name");
    DCHECK(len < cap, "a CSS property name outgrew the IDL attribute buffer — raise "
                      "CSSOM_IDL_ATTRIBUTE_MAX rather than dropping the member");
    if (lowercase_first)
        i = 1;
    for (; i < len; i++) {
        char c = property[i];

        if (c == '-') { uppercase_next = true; continue; }
        out[j++] = uppercase_next ? (char)toupper(c) : (char)c;
        uppercase_next = false;
    }
    out[j] = 0;
    DCHECK(j > 0, "§6.6.1's algorithm produced the empty string for a supported CSS property");
}

/* THE ONE INSTALL ALL THREE SPELLINGS GO THROUGH. §6.6.1 gives the camel-cased, webkit-cased and dashed
   attributes of one property the same getter steps and the same setter steps, so what differs between them is
   the NAME and nothing else — the getter, the setter id and the magic are the PROPERTY's. */
static void cssom_install_property_attribute(JSContext *ctx, JSValueConst proto, uintptr_t id, const char *name)
{
    DCHECK(g_property_set_id[id] >= 0,
           "a §6.6.1 per-property attribute is being installed for a property cssom_init declared no setter "
           "for — the attribute would be silently read-only");
    idl_install_accessor_step(ctx, proto, name, g_property_get_id[id], g_property_set_id[id]);
}

static void cssom_install_camel_cased_attributes(JSContext *ctx, JSValueConst proto)
{
    uintptr_t k, id;
    bool end = false;

    for (k = 0; !end; k++) {
        const char *p = cssd_property_spelling(k, &id, &end);
        char name[CSSOM_IDL_ATTRIBUTE_MAX];

        if (p == NULL) continue;
        cssom_css_property_to_idl_attribute(p, false, name, sizeof name);
        cssom_install_property_attribute(ctx, proto, id, name);
    }
}

static void cssom_install_webkit_cased_attributes(JSContext *ctx, JSValueConst proto)
{
    static const char PREFIX[] = "-webkit-";
    uintptr_t k, id;
    bool end = false;

    for (k = 0; !end; k++) {
        const char *p = cssd_property_spelling(k, &id, &end);
        char name[CSSOM_IDL_ATTRIBUTE_MAX];

        if (p == NULL) continue;
        /* "and that begins with the string -webkit-" */
        if (strlen(p) < sizeof(PREFIX) - 1 || memcmp(p, PREFIX, sizeof(PREFIX) - 1) != 0) continue;
        cssom_css_property_to_idl_attribute(p, true, name, sizeof name);
        cssom_install_property_attribute(ctx, proto, id, name);
    }
}

static void cssom_install_dashed_attributes(JSContext *ctx, JSValueConst proto)
{
    uintptr_t k, id;
    bool end = false;

    for (k = 0; !end; k++) {
        const char *p = cssd_property_spelling(k, &id, &end);

        if (p == NULL) continue;
        /* "except for properties that have no "-" (U+002D) in the property name" — and "dashed attribute is
           property", so no algorithm runs here at all: the member's name IS the property's. */
        if (strchr(p, '-') == NULL) continue;
        cssom_install_property_attribute(ctx, proto, id, p);
    }
}

/* ---- THE DESCRIPTOR INTERFACES: CSS Fonts 5 §9.1's CSSFontFaceDescriptors and CSSOM §6.4.7's
 * CSSPageDescriptors -----------------------------------------------------------------------------------------
 *
 * EACH LIST IS TYPED OUT BECAUSE THERE IS NO REGISTRY TO GENERATE IT FROM, and that is the opposite of
 * §6.6.1's three per-property partial interfaces above, which are generated precisely because lexbor's
 * property table IS the "supported CSS property" set §6.6.1 states them over. A DESCRIPTOR is not a property:
 * `src` and `unicode-range` are accepted nowhere but inside an `@font-face` rule and `size` nowhere but inside an
 * `@page`, lexbor's registry has no entry for any of them, and each set is closed by the IDL rather than by
 * what this engine implements.
 *
 * BOTH SPELLINGS ARE WRITTEN OUT, because the IDL DECLARES BOTH — `fontFamily` and `font-family` are two
 * attributes of the interface, not one attribute and a convenience — and a table that carried only the dashed
 * one and ran §6.6.1's CSS-property-to-IDL-attribute algorithm over it at install time would be DERIVING a list
 * the spec STATES. The derivation is not even total for the properties it was borrowed from: §6.6.1 declares
 * `cssFloat` as its own attribute, which no dash-to-camel walk produces. A name that is already one word
 * (`src`, `size`, `marks`, `bleed`, `margin`) has ONE attribute, and its two columns say so by coinciding.
 *
 * TWO TABLES, ONE MAGIC SPACE. The attribute bodies below are shared: a descriptor is read through
 * getPropertyValue and written through setProperty whichever interface declared it, so what an install has to
 * carry is only WHICH NAME, and the magic indexes the two tables read end to end. A second pair of bodies over
 * a second table would be the same twenty lines twice, and the two copies would be free to disagree about
 * §6.6.1's own paths. Each table is nonetheless installed from ITS OWN name, never through a shared pointer
 * or a magic range: which interface declares a descriptor is exactly the fact `pageRule.style.src` being
 * undefined rests on, so the two lists must not be reachable as one.
 *
 * CSS Fonts Module Level 5 §9.1's `interface CSSFontFaceDescriptors : CSSStyleDeclaration`, whose forty-one
 * attributes are these twenty-one names. CSS Fonts 4 §12.1 declares the same interface with SIX names fewer —
 * `font-size`, `size-adjust` and the four descriptors of CSS Fonts 5 §4.6 "Superscript and subscript metrics
 * overrides" — and Level 5 is the level webref extracts, so this list is Level 5's. THOSE FOUR WERE CITED AS
 * CSS Fonts 4 §6.10, "East Asian text rendering: the font-variant-east-asian property", which is not a
 * section CSS Fonts 5 has at all; they are descriptors of `@font-face`, not properties, which is why they are
 * numbered in the descriptor chapter and not in the feature one. */
static const struct { const char *dashed; const char *camel; } FONT_FACE_DESCRIPTORS[] = {
    { "src",                            "src" },
    { "font-family",                    "fontFamily" },
    { "font-style",                     "fontStyle" },
    { "font-weight",                    "fontWeight" },
    { "font-stretch",                   "fontStretch" },
    { "font-width",                     "fontWidth" },
    { "font-size",                      "fontSize" },
    { "size-adjust",                    "sizeAdjust" },
    { "unicode-range",                  "unicodeRange" },
    { "font-feature-settings",          "fontFeatureSettings" },
    { "font-variation-settings",        "fontVariationSettings" },
    { "font-named-instance",            "fontNamedInstance" },
    { "font-display",                   "fontDisplay" },
    { "font-language-override",         "fontLanguageOverride" },
    { "ascent-override",                "ascentOverride" },
    { "descent-override",               "descentOverride" },
    { "line-gap-override",              "lineGapOverride" },
    { "superscript-position-override",  "superscriptPositionOverride" },
    { "subscript-position-override",    "subscriptPositionOverride" },
    { "superscript-size-override",      "superscriptSizeOverride" },
    { "subscript-size-override",        "subscriptSizeOverride" },
};
#define FONT_FACE_DESCRIPTOR_N ((int)(sizeof(FONT_FACE_DESCRIPTORS) / sizeof(FONT_FACE_DESCRIPTORS[0])))

/* CSSOM §6.4.7's `interface CSSPageDescriptors : CSSStyleDeclaration`, whose fourteen attributes are these
   nine names in their two spellings. It derives from CSSStyleDeclaration and NOT from CSSStyleProperties, and
   that is the interface saying what CSS Paged Media §4.3 says: a page context holds page properties, so
   `pageRule.style.transform` is not a member and `pageRule.style.cssFloat` is undefined — which is what
   css/cssom/page-descriptors.html reads directly. */
static const struct { const char *dashed; const char *camel; } PAGE_DESCRIPTORS[] = {
    { "margin",           "margin" },
    { "margin-top",       "marginTop" },
    { "margin-right",     "marginRight" },
    { "margin-bottom",    "marginBottom" },
    { "margin-left",      "marginLeft" },
    { "size",             "size" },
    { "page-orientation", "pageOrientation" },
    { "marks",            "marks" },
    { "bleed",            "bleed" },
};
#define PAGE_DESCRIPTOR_N ((int)(sizeof(PAGE_DESCRIPTORS) / sizeof(PAGE_DESCRIPTORS[0])))

/* CSS Anchor Positioning 1 §8.1's `interface CSSPositionTryDescriptors : CSSStyleDeclaration`: §6.4's accepted
   @position-try properties (the inset, margin, sizing and self-alignment properties, `position-anchor` and
   `position-area`), seventy attributes over these thirty-nine names. `group` is the IDL's grouping: it declares
   each group's camel-cased attributes and then its dashed ones, the order the install keeps. */
static const struct { const char *dashed; const char *camel; int group; } POSITION_TRY_DESCRIPTORS[] = {
    { "margin",              "margin",            0 },
    { "margin-top",          "marginTop",         0 },
    { "margin-right",        "marginRight",       0 },
    { "margin-bottom",       "marginBottom",      0 },
    { "margin-left",         "marginLeft",        0 },
    { "margin-block",        "marginBlock",       0 },
    { "margin-block-start",  "marginBlockStart",  0 },
    { "margin-block-end",    "marginBlockEnd",    0 },
    { "margin-inline",       "marginInline",      0 },
    { "margin-inline-start", "marginInlineStart", 0 },
    { "margin-inline-end",   "marginInlineEnd",   0 },
    { "inset",               "inset",             1 },
    { "inset-block",         "insetBlock",        1 },
    { "inset-block-start",   "insetBlockStart",   1 },
    { "inset-block-end",     "insetBlockEnd",     1 },
    { "inset-inline",        "insetInline",       1 },
    { "inset-inline-start",  "insetInlineStart",  1 },
    { "inset-inline-end",    "insetInlineEnd",    1 },
    { "top",                 "top",               1 },
    { "left",                "left",              1 },
    { "right",               "right",             1 },
    { "bottom",              "bottom",            1 },
    { "width",               "width",             2 },
    { "min-width",           "minWidth",          2 },
    { "max-width",           "maxWidth",          2 },
    { "height",              "height",            2 },
    { "min-height",          "minHeight",         2 },
    { "max-height",          "maxHeight",         2 },
    { "block-size",          "blockSize",         2 },
    { "min-block-size",      "minBlockSize",      2 },
    { "max-block-size",      "maxBlockSize",      2 },
    { "inline-size",         "inlineSize",        2 },
    { "min-inline-size",     "minInlineSize",     2 },
    { "max-inline-size",     "maxInlineSize",     2 },
    { "place-self",          "placeSelf",         3 },
    { "align-self",          "alignSelf",         3 },
    { "justify-self",        "justifySelf",       3 },
    { "position-anchor",     "positionAnchor",    4 },
    { "position-area",       "positionArea",      5 },
};
#define POSITION_TRY_DESCRIPTOR_N ((int)(sizeof(POSITION_TRY_DESCRIPTORS) / sizeof(POSITION_TRY_DESCRIPTORS[0])))
#define DESCRIPTOR_N (FONT_FACE_DESCRIPTOR_N + PAGE_DESCRIPTOR_N + POSITION_TRY_DESCRIPTOR_N)
static int g_desc_set_id[DESCRIPTOR_N];

/* Is `name` one of §6.4's accepted @position-try properties: the table above, which is the one statement of
   the set, so the attributes and the block's membership cannot disagree. */
static bool cssd_position_try_descriptor(const char *name)
{
    int i;

    for (i = 0; i < POSITION_TRY_DESCRIPTOR_N; i++)
        if (strcmp(POSITION_TRY_DESCRIPTORS[i].dashed, name) == 0) return true;
    return false;
}

/* The descriptor `magic` names, asserted rather than clamped: the magic is written by the install loop below
   and by nothing else, so one out of range is this file disagreeing with itself. */
static const char *cssd_descriptor(int magic)
{
    DCHECK(magic >= 0 && magic < DESCRIPTOR_N,
           "a descriptor attribute ran with a magic no descriptor table has");
    if (magic < FONT_FACE_DESCRIPTOR_N) return FONT_FACE_DESCRIPTORS[magic].dashed;
    if (magic < FONT_FACE_DESCRIPTOR_N + PAGE_DESCRIPTOR_N) return PAGE_DESCRIPTORS[magic - FONT_FACE_DESCRIPTOR_N].dashed;
    return POSITION_TRY_DESCRIPTORS[magic - FONT_FACE_DESCRIPTOR_N - PAGE_DESCRIPTOR_N].dashed;
}

/* Both halves forward exactly as §6.6.1's do — the getter is getPropertyValue and the setter is setProperty
   with no third argument — so a descriptor is read and written through the very paths a property is, and the
   block's declarations have ONE builder. There is no computed arm: a descriptor block is never a computed
   style (CSSOM §7.2's creator makes a CSSStyleProperties), which the flag asserts from the other side. */
static JSValue js_cssd_descriptor_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    const char *name = cssd_descriptor(magic);
    JSValue block = cssd_block(ctx, this_val), r, unknown;
    CssDecls d = { 0 };
    char *v;

    if (JS_IsException(block)) return block;
    DCHECK(!cssd_flag(ctx, block, "computed"),
           "a descriptor attribute was read off a COMPUTED declaration block — CSSOM §7.2's getComputedStyle "
           "is the "
           "only creator that sets that flag and it mints a CSSStyleProperties, which has no descriptor "
           "attribute for this member to have been reached through");
    cssd_declarations_read(ctx, block, &d);
    v = cssd_property_value(&d, name);
    unknown = cssd_taint_read(ctx, block, name, v);
    cssd_decls_free(&d);
    r = !JS_IsUndefined(unknown) ? unknown
      : v ? JS_NewString(ctx, v) : JS_NewStringLen(ctx, "", 0);
    free(v);
    JS_FreeValue(ctx, block);
    return r;
}

static JSValue js_cssd_descriptor_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const char *name = cssd_descriptor(magic);
    JSValue block = cssd_block(ctx, this_val);
    CssdValue v;

    if (JS_IsException(block)) return block;
    if (cssd_flag(ctx, block, "readOnly")) {
        JS_FreeValue(ctx, block);
        return cssd_readonly_throw(ctx);
    }
    /* null reached here as the setter id converted it: "" where the IDL says [LegacyNullToEmptyString] (CSS Fonts 5
       §9.1, CSSOM §6.4.7) and "null" where it does not (CSS Anchor Positioning 1 §8.1). An unknown is what
       cssd_value decides. */
    if (!cssd_value(ctx, val, "descriptor IDL attribute setter", name, &v)) {
        JS_FreeValue(ctx, block);
        return JS_HasException(ctx) ? JS_EXCEPTION : JS_UNDEFINED;
    }
    /* §6.6.1's three-way fork over a value with no bytes, which this member still owes (cssd_set_run). */
    if (cssd_value_unspellable(&v)) {
        cssd_value_unspellable_fail(ctx, val, "descriptor IDL attribute setter", name);
        cssd_value_free(ctx, &v);
        JS_FreeValue(ctx, block);
        return JS_UNDEFINED;
    }
    cssd_write_declaration(ctx, block, name, *v.bytes ? CSSD_WRITE_VALUE : CSSD_WRITE_REMOVE,
                           *v.bytes ? v.bytes : NULL, false, v.taint);
    cssd_value_free(ctx, &v);
    JS_FreeValue(ctx, block);
    return JS_UNDEFINED;
}

/* §6.6.1's cssText. Getting it is two steps and the FIRST is the computed one: "if the computed flag is set,
   then return the empty string", and only then "return the result of serializing the declarations". This used
   to hand back the element's `style` attribute BYTES for both — which is a real string belonging to a different
   question: it is not a serialization (`style="color:red"` reads back as `color: red;` in a browser), and for a
   computed block it is the inline declarations of a block that has none. */
/* Named residual. Not covered: a declaration the block's unknown record holds (cssd_taint_set) is serialized here
   as its stored bytes, so cssText reads it back as a plain string. Next diff: compose the serialization with
   concolic_string_concat, each recorded declaration's value as its unknown, through the shorthand absorption
   `cssd_serialize_decls` performs. Absence shows as `el.style.cssText` after a write of a derived value taking
   one arm of a comparison where `el.style.left` of the same declaration forks both. */
static JSValue js_cssd_css_text(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue block = cssd_block(ctx, this_val), r;
    CssDecls d = { 0 };
    char *out;

    (void)magic;
    if (JS_IsException(block)) return block;
    if (cssd_flag(ctx, block, "computed")) {
        JS_FreeValue(ctx, block);
        return JS_NewStringLen(ctx, "", 0);
    }
    /* §6.6's SERIALIZE A CSS DECLARATION BLOCK, over the block's declarations — which are now the store's
       where it has one. The answer is byte-identical to the projection the backing holds for every block
       whose store matched, and that is not a coincidence to rely on: it is the equality `cssd_decls_load`
       asserts, so this member and `getAttribute('style')` cannot come apart. */
    cssd_declarations_read(ctx, block, &d);
    out = cssd_serialize_decls(&d);
    cssd_decls_free(&d);
    r = out ? JS_NewString(ctx, out) : JS_NewStringLen(ctx, "", 0);
    free(out);
    JS_FreeValue(ctx, block);
    return r;
}

/* Setting it: throw when readonly, then "empty the declarations" and parse the given value into them. It goes
   through the same storage step every other write does, which is what drops an invalid declaration here
   rather than at every later read.
   THE SENTENCE THAT STOOD HERE SAID THE UNPARSED VALUE IS "what the backing then re-parses", and that is
   rewritten rather than deleted because it was true of a text backing and a reader who re-derives it from the
   attribute alone will re-state it. The parse happens HERE now, once, and what the block keeps is its result;
   the backing still receives the serialization, because §6.6's update-style-attribute step is unchanged. */
/* The context §6.6.1's cssText setter step 3 parses its declaration list in: the parent rule's, as that rule's
   creator parsed its body, so a restricted context refuses what a declaration list may not hold there (Chrome
   155.0.8059.84 drops `!important` written through cssText on a keyframe and an `@position-try`, pt2.html). */
static CssomBlockContext cssd_css_text_context(JSContext *ctx, JSValueConst block)
{
    JSValue rule = cssd_parent_rule(ctx, block);
    CssomBlockContext c = JS_IsNull(rule) ? CSSOM_BLOCK_UNRESTRICTED : css_rule_declarations_context(rule);

    JS_FreeValue(ctx, rule);
    return c;
}

static JSValue js_cssd_set_css_text(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue block = cssd_block(ctx, this_val);
    const char *v;

    (void)magic;
    if (JS_IsException(block)) return block;
    if (cssd_flag(ctx, block, "readOnly")) {
        JS_FreeValue(ctx, block);
        return cssd_readonly_throw(ctx);
    }
    /* An unknown cssText is a whole declaration list: step 3 parses its example, as every write parses a
       value's (cssd_value), and each declaration it produced records its own derivation over this one string
       through the one seam the value writes share (cssd_taint_file), named for that declaration. */
    if (concolic_is(val)) {
        CssdValue cv;
        CssDecls d = { 0 };
        unsigned i;

        if (!cssd_value(ctx, val, "cssText setter", "cssText", &cv)) {
            JS_FreeValue(ctx, block);
            return JS_HasException(ctx) ? JS_EXCEPTION : JS_UNDEFINED;
        }
        if (cssd_value_unspellable(&cv)) {
            cssd_value_unspellable_fail(ctx, val, "cssText setter", "cssText");
            cssd_value_free(ctx, &cv);
            JS_FreeValue(ctx, block);
            return JS_UNDEFINED;
        }
        cssd_taint_empty(ctx, block);
        d.context = cssd_css_text_context(ctx, block);
        cssd_decls_from_text(cv.bytes, strlen(cv.bytes), &d);
        cssd_declarations_put(ctx, block, &d);
        for (i = 0; i < d.n; i++)
            if (d.v[i].value != NULL) cssd_taint_file(ctx, block, d.v[i].name, d.v[i].value, cv.taint, false);
        cssd_decls_free(&d);
        cssd_value_free(ctx, &cv);
        JS_FreeValue(ctx, block);
        return JS_UNDEFINED;
    }
    v = JS_ToCString(ctx, val);
    if (!v) { JS_FreeValue(ctx, block); return JS_EXCEPTION; }
    /* §6.6.1's cssText setter step 2, "Empty the declarations" — every unknown the block recorded was about a
       declaration this write has just taken away. */
    cssd_taint_empty(ctx, block);
    /* Step 3's parse, then the ONE storage step every other write makes. It used to serialize the parse
       straight into the backing and leave the store untouched, which is the state a wholesale replacement
       must never leave: the content test would have refused the stale store anyway, so this is not a
       correctness fix but it is the difference between a block that CARRIES its declarations after a
       `cssText =` and one that has to re-parse them at the very next read. */
    {
        CssDecls d = { 0 };

        d.context = cssd_css_text_context(ctx, block);
        cssd_decls_from_text(v, strlen(v), &d);
        cssd_declarations_put(ctx, block, &d);
        cssd_decls_free(&d);
    }
    JS_FreeCString(ctx, v);
    JS_FreeValue(ctx, block);
    return JS_UNDEFINED;
}

/* A computed block's declarations are derived per read and stored nowhere: CSSOM §7.2's "resolved value of every longhand
   property that is a supported CSS property, in lexicographical order". The supported set is css_computed_models', the
   properties this engine derives a value for, from lexbor's registry and the longhands css_shorthand.c holds the grammar of.
   Named residual. Not covered: "every custom property whose computed value is not the guaranteed-invalid value", which
   Chrome 159 lists too. Next diff builds: this list as a job's ask of the element, over the names its registrations and
   the cascaded styles of it and its ancestors hold. Absence shows as: a copy of an element's style by index without its
   custom properties. */
static void cssd_computed_name(CssDecls *d, const char *name)
{
    if (!css_computed_models(name) || css_shorthand_is_shorthand(name)) return;
    /* A COMPUTED BLOCK'S DECLARATIONS ARE NOT STORED and its resolved values are derived per read, so the entry
       is the NAME alone — every member that can meet a computed block answers from css_resolved_value before it
       reaches the declarations. */
    cssd_decls_append(d, cssd_strdup(name), NULL, NULL, false);
}

static void cssd_computed_names(CssDecls *d)
{
    uintptr_t id;
    unsigned i;

    /* THE SAME QUESTION §6.6.1's installers ask, asked THROUGH THE SAME PREDICATE. This walk had its own
       spelling of it — a start index and a null/empty guard — which let lexbor's custom-property marker
       through to be filtered by whether css_computed_models happens to model a property called `#сustom`.
       One "supported CSS property" question with two answers is how the two sites drift apart. */
    for (id = 0; id < cssd_property_id_end(); id++) {
        const char *p = cssd_property_name_of(id);

        if (p == NULL) continue;
        cssd_computed_name(d, p);
    }
    /* THE HAND-ADDED BORDER LONGHANDS ARE GONE, AND THEIR ARGUMENT IS RETIRED RATHER THAN DELETED. A loop here
       walked `border-width` and `border-style`'s longhands by hand, because "lexbor's registry does not carry"
       the eight and the walk above could therefore not reach them — which was true of a walk over the
       REGISTRY'S ids and is false of one over this engine's own space. Keeping it would not be a harmless
       belt-and-braces: `cssd_computed_name` appends unconditionally, so every one of the eight would be
       enumerated TWICE and CSSOM §7.2's `length` and `item(i)` would both report the duplicates.
       IT IS THE SAME FACT THE SPACE ABOVE EXISTS FOR, which is why the compensation and the gap it compensated
       for had to go in one diff: a site that works around an absence is falsified by the diff that ends the
       absence, and a reader who finds it still standing will re-derive the reason it was there. */
    /* LEXICOGRAPHICAL ORDER, which CSSOM §7.2 states outright and which is therefore the enumeration's contract
       rather than a tidy-up: `item(i)` and `length` are the same list read two ways, and a page walking the
       indices expects the order the spec named. */
    for (i = 1; i < d->n; i++) {
        CssDecl cur = d->v[i];
        unsigned j2;

        for (j2 = i; j2 > 0 && strcmp(d->v[j2 - 1].name, cur.name) > 0; j2--) d->v[j2] = d->v[j2 - 1];
        d->v[j2] = cur;
    }
}

/* The block's declarations — CSSOM §7.2's list for a computed block, and what parsing the backing's text produces for
   the other two. Both §6.6.1 members that need them go through here. */
static void cssd_declared_decls(JSContext *ctx, JSValueConst block, CssDecls *out)
{
    if (cssd_flag(ctx, block, "computed")) {
        if (cssd_computed_has_declarations(ctx, block)) cssd_computed_names(out);
        return;
    }
    cssd_declarations_read(ctx, block, out);
}

/* §6.6.1 `readonly attribute unsigned long length` — "the number of CSS declarations in the declarations". It
   is minted UNSIGNED because the IDL says the type is, not because a block could hold 2**31 declarations: a
   `long` spelling of an `unsigned long` is the same disagreement between a declaration and its member that
   `item` carried below, and it is worth nothing to leave one of the pair right and the other wrong. */
/* THE NUMBER OF CSS DECLARATIONS, over a block already resolved — ONE implementation of it, because §6.6.1's
   `length`, its indexed getter's supported property indices and its `item`'s unknown-index assert all ask the
   SAME question. Three walks would be three chances for the size a member reports, the size a lookup is
   bounded by and the size a should-never-happen tests against to disagree, which is the one way that assert
   could be right about a block nobody has. The same reason dom_token_list.c has one set_size. */
static unsigned cssd_count(JSContext *ctx, JSValueConst block)
{
    CssDecls d = { 0 };
    unsigned n;

    cssd_declared_decls(ctx, block, &d);
    n = d.n;
    cssd_decls_free(&d);
    return n;
}

static JSValue js_cssd_length(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue block = cssd_block(ctx, this_val);
    unsigned n;

    (void)magic;
    if (JS_IsException(block)) return block;
    n = cssd_count(ctx, block);
    JS_FreeValue(ctx, block);
    return JS_NewUint32(ctx, n);
}

/* CSSOM §6.6.1 The CSSStyleDeclaration Interface: "The item(index) method must return the property name of the
   CSS declaration at position index. If there is no indexth object in the collection, then the method must
   return the empty string."

   THE INDEX IS `unsigned long`, AND THE ARRAY'S OWN LENGTH IS THEREFORE THE ONLY BOUND. §6.6.1 writes `getter
   CSSOMString item(unsigned long index)`; this was declared `long`, and under that declaration the `idx >= 0`
   half of the guard was LOAD-BEARING rather than defensive — Web IDL §3.2.4.5 long converts with §3.2.4.9
   Abstract operations' ConvertToInt(V, 32, "signed"), whose final step is "If signedness is 'signed' and x ≥
   2^(bitLength−1), then return x − 2^bitLength", so the converted value reaches −2147483648, and `d.v` is a
   REAL ARRAY of exactly `d.n` CssDecl entries. Deleting that half without fixing the type is an out-of-bounds
   READ, which is why the type and the guard move in ONE diff and neither is a separate step. §3.2.4.6 unsigned
   long's ConvertToInt(V, 32, "unsigned") produces [0, 2**32−1] and `d.n` is an `unsigned`, so `i < d.n` is a
   single unsigned comparison covering the whole converted range: the negative arm is unreachable BY TYPE, not
   by a check, and there is nothing left for a second test to catch.
   THE COMPENSATION IS WHY THE WRONG TYPE SURVIVED: a declaration block cannot hold 2**31 declarations, so
   every value at or past 2**31 is past the end under either sign and the empty string is the answer both ways
   — the declaration's error had no discriminating input through this member. The declaration is the spec of
   the conversion; a body re-deriving the sign is the second copy of §3.2.4.9 Abstract operations' arithmetic
   that idl_args.c exists to prevent. */

/* THE PROPERTY NAME OF THE CSS DECLARATION AT A POSITION — §6.6.1's "the property name of the CSS declaration
   at position index", and JS_UNDEFINED when the declarations are not that long. One implementation for the
   same reason cssd_count is one: §6.6.1 gives this walk TWO readings that must never disagree — the indexed
   property getter, where absence IS "not a supported property index", and the OPERATION, whose own sentence
   turns that absence into the empty string. It answers in the GETTER's spelling and the operation folds it,
   because idl_indexed.c's contract is the one that cannot be restated: an empty string from a backing is a
   property whose value is "", so `3 in el.style` would answer true on a three-declaration block.
   THE BLOCK IS OPENED HERE AND NOT PASSED IN, which is what keeps a CssDecls off the member's own frame. That
   array is a C allocation the step state does not name and cannot park with, so a member that held one across
   a fork would be holding it across a snapshot, an eviction and a cross-session resume. */
static JSValue cssd_name_at(JSContext *ctx, JSValueConst self, uint32_t i)
{
    JSValue block = cssd_block(ctx, self), r;
    CssDecls d = { 0 };

    DCHECK(!JS_IsException(block),
           "a CSS declaration at a position was asked for on an object with no declaration block — every "
           "caller of this establishes the brand first, the getter by the decl that only cssd_new attaches and "
           "the member by its own cssd_block, so a throw here is a caller that did neither");
    cssd_declared_decls(ctx, block, &d);
    r = i < d.n ? JS_NewString(ctx, d.v[i].name) : JS_UNDEFINED;
    cssd_decls_free(&d);
    JS_FreeValue(ctx, block);
    return r;
}

/* IT IS A STEP MACHINE BECAUSE ITS ONE ARGUMENT CAN BE UNKNOWN, and the DCHECK that used to refuse an unknown
 * index into a NON-EMPTY block is gone with the arm it guarded. That check was honest and was still this
 * member answering nothing: `el.style.item(location.hash.length)` on any element carrying a `style` attribute
 * took the document down. core/idl_index_arg.h's elimination chain is the answer, and asking it is what a
 * plain C activation has nowhere to park for.
 *
 * ITS PAST-THE-END ANSWER IS THE EMPTY STRING AND NOT NULL, WHICH CHANGES THE VALUE AND NOT THE QUESTION.
 * §6.6.1: "If there is no indexth object in the collection, then the method must return the empty string" —
 * where every `item(index)` beside it in that family answers null. The chain answers with a FLAG for exactly
 * this reason: what the past-the-end world IS belongs to the algorithm and is stated at the caller, so one
 * component does not decide every member's answer from one place.
 *
 * NOTHING IS HELD ACROSS THE FORK. `npositions` is read through cssd_count, whose CssDecls dies inside it, and
 * the name is fetched through cssd_name_at only once the chain has answered — so the C array this member's
 * body used to build around the index never spans a park. Re-reading the block on the far side is not a second
 * source of truth: idl_index_chain_run runs none of the page's code, so the count a resumed entry takes is the
 * count the link was drawn against, and a page that HAS mutated the block between two entries is answered by
 * the chain's own soundness — a flow that eliminated 0..k-1 has established `index >= k` in any world. */
#define CSSD_ITEM_ALGORITHM "CSSOM §6.6.1 The CSSStyleDeclaration Interface item(index)"
#define CSSD_ITEM_STAGES(X)                                                                                   \
    X(CSSD_ITEM_READ, CSSD_ITEM_ALGORITHM " (the property name of the CSS declaration at position index, or "  \
                                          "the empty string when there is no indexth object)")
enum { IDL_STEP_STAGE_BASE(CSSD_ITEM_STAGES) CSSD_ITEM_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CSSD_ITEM_STEPS[] = { CSSD_ITEM_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_cssd_item(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                        JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    IdlIndexChain *s = state;
    JSValue block, r;
    uint32_t i = 0, n;
    bool past_end = false;

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* this machine makes no request that delivers a value */
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == CSSD_ITEM_READ,
           "§6.6.1's item(index) resumed into a stage the algorithm does not have — it is ONE sentence, and "
           "the chain of questions it may ask is a cursor on this machine's own state rather than a stage "
           "apiece");
    DCHECK(argc == 1,
           "§6.6.1's item(index) reached its body with an argument count its declaration does not produce — "
           "`index` is REQUIRED, so §3.6's argument-count check refuses a bare item() before this body runs");
    /* Web IDL §3.7.7 Operations' BRAND CHECK, which is this member's and runs on every entry: `el.style.item`
       called on a plain object throws, and a resumed entry re-establishes it rather than trusting the one
       before. */
    block = cssd_block(ctx, hdr->this_val);
    if (JS_IsException(block))
        return JS_STEP_ABRUPT;
    n = cssd_count(ctx, block);
    JS_FreeValue(ctx, block);
    if (concolic_is(argv[0])) {
        int rc = idl_index_chain_run(ctx, hdr, s, argv[0], n, CSSD_ITEM_ALGORITHM, &i, &past_end);
        if (rc)
            return rc;   /* parked at the fork */
        if (past_end) {
            *presult = JS_NewStringLen(ctx, "", 0);   /* §6.6.1's own answer for no indexth object */
            return JS_STEP_DONE;
        }
    } else {
        /* The declaration ran §3.2.4.6 unsigned long's ConvertToInt(V, 32, "unsigned"), which is §3.2.4.9
           Abstract operations' modulo and not a clamp — `el.style.item(2**32)` is declaration 0. */
        i = idl_index_arg_known(ctx, argv[0], CSSD_ITEM_ALGORITHM);
    }
    r = cssd_name_at(ctx, hdr->this_val, i);
    *presult = JS_IsUndefined(r) ? JS_NewStringLen(ctx, "", 0) : r;
    return JS_STEP_DONE;
}

static const IdlStepDecl CSSD_ITEM_DECL = {
    js_cssd_item, sizeof(IdlIndexChain), idl_index_chain_visit, NULL,
    CSSD_ITEM_ALGORITHM, CSSD_ITEM_STEPS, 0, NULL
};

/* §6.6.1: "The parentRule attribute must return the parent CSS rule." It was a `null` DATA property on the
   prototype — the right answer for the two element-backed blocks and a wrong one for CSSOM §6.4.3's, which is the
   rule itself, and a data property is shared by every block in the realm besides. */
static JSValue js_cssd_parent_rule(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue block = cssd_block(ctx, this_val), r;

    (void)magic;
    if (JS_IsException(block)) return block;
    r = cssd_parent_rule(ctx, block);
    JS_FreeValue(ctx, block);
    return r;
}

/* ---- CSSOM §6.6.1 The CSSStyleDeclaration Interface's INDEXED PROPERTY GETTER ------------------------------
 *
 * §6.6.1 writes `getter CSSOMString item(unsigned long index)`. THE `getter` KEYWORD IS THE HALF THAT WAS
 * MISSING: an operation declared `getter` is BOTH a named method and Web IDL §3.9 Legacy platform objects'
 * indexed property getter, so `el.style.item(0)` and `el.style[0]` are two spellings of one algorithm — and
 * only the first of them existed here. `el.style[0]` fell through to an ordinary property lookup, walked the
 * three hundred per-property accessors on CSSStyleProperties.prototype without matching one, and answered
 * `undefined` for a block whose first declaration a browser names. It is the shape §NO STUBS is about from the
 * other side: not a member returning opaque, a member that is not installed at all while the object LOOKS
 * complete, because the operation half of the same line is there.
 *
 * THE SUPPORTED PROPERTY INDICES ARE §6.6.1'S OWN, quoted: "The object's supported property indices are the
 * numbers in the range zero to one less than the number of CSS declarations in the declarations. If there are
 * no such CSS declarations, then there are no supported property indices." That is idl_indexed.c's contract
 * exactly — JS_UNDEFINED past the end means the property is NOT THERE, so `el.style[0]` on an empty block is
 * undefined and `0 in el.style` is false, which is the whole difference from the OPERATION, whose §6.6.1 text
 * ("If there is no indexth object in the collection, then the method must return the empty string") makes
 * `el.style.item(0)` the empty STRING on that same block.
 *
 * AND THE UNKNOWN-INDEX QUESTION THE OPERATION ASKS DOES NOT ARISE HERE, which is a statement about the two
 * paths and not an omission. js_cssd_item can be handed a concolic because a Web IDL §3.2 conversion crosses
 * unknown external input AS ITSELF (idl_args.h's IDL_CONCOLIC_CROSSES). A property LOOKUP cannot: the key
 * reaching idl_indexed_own_property is a JSAtom, so whatever produced it has already been through ToPropertyKey
 * and what arrives is a real string. The two therefore do not disagree about one question — they are asked
 * different ones, and the elimination chain js_cssd_item runs is owed by the member alone. That clause used to
 * name a fork that a DCHECK named instead, which was true while the member REFUSED an unknown index rather
 * than forking it, and the refusal is gone. The same split dom_token_list.c records between its tl_item and
 * js_tl_item. */
static uint32_t cssd_indexed_length(JSContext *ctx, JSValueConst self)
{
    JSValue block = cssd_block(ctx, self);
    uint32_t n;

    /* THE BRAND CANNOT FAIL HERE and that is why it is asserted rather than returned past: this decl is
       attached by cssd_new and by nothing else, in the same function that hangs the §6.6 record off the
       object, so an object carrying CSSD_INDEXED carries the record. cssd_block THROWS for a stranger, and a
       throw from inside a [[GetOwnProperty]] the class declares free of the page's code is a pending exception
       nobody is standing there to take. */
    DCHECK(!JS_IsException(block),
           "§6.6.1's indexed getter was resolved against an object with no CSS declaration block — the decl is "
           "installed only by cssd_new, which writes the record in the same call");
    n = cssd_count(ctx, block);
    JS_FreeValue(ctx, block);
    return n;
}

/* §6.6.1's `item` steps, reached as a LOOKUP: the property NAME of the CSS declaration at position index.
   JS_UNDEFINED past the end is idl_indexed.c's "not a supported property index" and is NOT the operation's
   empty string — see the banner. It is cssd_name_at's own answer, which is why this is one line: the bound is
   one unsigned comparison there for the reason js_cssd_item records (Web IDL §3.2.4.6 unsigned long converts
   to [0, 2**32−1] and `d.n` is an `unsigned`, so a negative index is unreachable BY TYPE), and idl_indexed.c's
   own array-index-property-name parse has already refused `"-1"`, `"01"` and `"1.0"` before this is reached. */
static JSValue cssd_indexed_item(JSContext *ctx, JSValueConst self, uint32_t i)
{
    return cssd_name_at(ctx, self, i);
}

/* NO NAMED PROPERTY GETTER and NO INDEX CACHE, both stated rather than left blank. §6.6.1 declares one getter
   and it is the indexed one — the per-property attributes (`style.color`) are ATTRIBUTES on the prototype, not
   named properties, which is why `style.nosuch` is undefined and not a lookup this decl answers. The cache is
   0 because the two callbacks above are not an O(i) walk of a live child list, which is what idl_indexed.h's
   scratch exists for: each is one parse of the block's declarations, the same parse js_cssd_length and
   js_cssd_item already pay per call. */
static const IdlIndexedDecl CSSD_INDEXED = { "CSSStyleDeclaration", cssd_indexed_length, cssd_indexed_item,
                                             NULL, 0 };

/* §6.6.1's CSSStyleProperties.prototype FOR THIS REALM — which is the prototype every block gets, because
   every one of them is a CSSStyleProperties. OWNED. */
static JSValue cssd_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_cssd_class);

    DCHECK(!JS_IsNull(proto),
           "CSSStyleProperties.prototype was asked for in a realm that never ran its install");
    return proto;
}

/* §6.6's CSS DECLARATION BLOCK, built with the four associated properties its three creators differ in. Exactly
   one of the owner node and the parent CSS rule is non-null in every one of them, which is also what makes
   "where are the declarations kept" answerable — so it is asserted here, at the only place a block is made,
   rather than discovered by a read that finds neither. `owner_node` is an element WRAPPER, so the element
   cannot go away underneath the block and the identity table stays the one place a node is named. `indexed` is
   whether the object answers §6.6.1's indexed getter; see cssom_position_try_descriptors_for_rule for the block
   that does not. */
static JSValue cssd_new(JSContext *ctx, JSValueConst proto, JSValueConst owner_node, JSValueConst parent_rule,
                        bool computed, bool readonly, int32_t pseudo, bool indexed)
{
    JSValue obj, slots;
    JSAtom k;

    DCHECK(g_ready, "a CSS declaration block was minted before cssom_init ran");
    DCHECK(JS_IsObject(proto),
           "a CSS declaration block was minted in a realm that never ran its prototype install — WHICH "
           "interface the block is is the caller's to state, because §6.6's three creators and CSS Fonts 5 "
           "§9.1's fourth do not all make the same one");
    DCHECK(JS_IsNull(owner_node) != JS_IsNull(parent_rule),
           "§6.6's owner node and parent CSS rule are not two independent fields for this engine: one of them "
           "is where the declarations LIVE, so a block with both or with neither is a block whose declarations "
           "are kept in two places or in none");
    DCHECK(pseudo == 0 || (computed && !JS_IsNull(owner_node)),
           "a pseudo-element was named for a declaration block that is not CSSOM §7.2's computed block of an "
           "element; only getComputedStyle's step 3 resolves one");
    DCHECK(!computed || readonly,
           "a COMPUTED declaration block was minted WRITABLE. CSSOM §7.2 is the only creator that sets the "
           "computed "
           "flag and it sets the readonly flag in the same breath — a writable one would take §6.6.1's set-a-"
           "CSS-declaration path into a block whose declarations are computed per read and stored nowhere");
    /* AN INDEXED-PROPERTY OBJECT, because §6.6.1's `getter CSSOMString item(unsigned long index)` is what a
       CSSStyleDeclaration IS — see CSSD_INDEXED above. It was `JS_NewObjectProto`, a plain object, so every
       block this engine has ever minted answered `el.style[0]` with undefined. THIS IS THE ONE PLACE A BLOCK
       IS MADE (the assert directly above says so and is why it is the one place), which is what makes the
       getter reach all four prototypes — CSSStyleProperties, CSSFontFaceDescriptors, CSSPageDescriptors and
       the base — with no per-creator line to forget. */
    DCHECK(indexed || (!computed && !JS_IsNull(parent_rule)),
           "a declaration block without the indexed getter was minted for something other than a rule's block");
    obj = indexed ? idl_indexed_new(ctx, proto, &CSSD_INDEXED) : JS_NewObjectProto(ctx, proto);
    if (JS_IsException(obj)) return obj;
    slots = idl_slots_new(ctx);
    k = JS_ValueToAtom(ctx, g_decl_key);
    CHECK(!JS_IsException(slots) && k != JS_ATOM_NULL, "the CSS declaration block record allocation failed");
    JS_SetPropertyStr(ctx, slots, "ownerNode", JS_DupValue(ctx, owner_node));
    JS_SetPropertyStr(ctx, slots, "parentRule", JS_DupValue(ctx, parent_rule));
    JS_SetPropertyStr(ctx, slots, "computed", JS_NewBool(ctx, computed));
    JS_SetPropertyStr(ctx, slots, "readOnly", JS_NewBool(ctx, readonly));
    JS_SetPropertyStr(ctx, slots, "pseudoElement", JS_NewInt32(ctx, pseudo));
    JS_SetProperty(ctx, obj, k, slots);
    JS_FreeAtom(ctx, k);
    return obj;
}

/* CSSOM §6.4.3: "The style attribute must return a CSSStyleProperties object for the style rule" — computed flag
   unset, readonly flag unset, declarations the rule's own, parent CSS rule THIS, owner node null. */
JSValue cssom_style_properties_for_rule(JSContext *ctx, JSValueConst rule)
{
    JSValue proto = cssd_proto(ctx), out;

    DCHECK(css_rule_is(rule),
           "CSSOM §6.4.3's `style` was asked to back a declaration block with something that is not a CSS "
           "rule");
    out = cssd_new(ctx, proto, JS_NULL, rule, false, false, 0, true);
    JS_FreeValue(ctx, proto);
    return out;
}

/* CSS Fonts 5 §9.1's `style` — see the header. The block's PROPERTIES are CSSOM §6.4.3's exactly (computed flag unset,
   readonly flag unset, declarations the rule's own, parent CSS rule the rule, owner node null); only the
   prototype differs, which is what makes the descriptors reachable and the properties not. */
JSValue cssom_font_face_descriptors_for_rule(JSContext *ctx, JSValueConst rule)
{
    JSValue proto = realm_value_get(ctx, g_font_face_proto_slot), out;

    DCHECK(css_rule_is(rule),
           "CSS Fonts 5 §9.1's `style` was asked to back a descriptor block with something that is not a CSS "
           "rule");
    out = cssd_new(ctx, proto, JS_NULL, rule, false, false, 0, true);
    JS_FreeValue(ctx, proto);
    return out;
}

/* CSSOM §6.4.7's `style` — see the header. The block's PROPERTIES are CSSOM §6.4.3's exactly (computed flag unset,
   readonly flag unset, declarations "the declared descriptors in the rule, in specified order", parent CSS
   rule the rule, owner node null); only the prototype differs. */
JSValue cssom_page_descriptors_for_rule(JSContext *ctx, JSValueConst rule)
{
    JSValue proto = realm_value_get(ctx, g_page_proto_slot), out;

    DCHECK(css_rule_is(rule),
           "CSSOM §6.4.7's `style` was asked to back a descriptor block with something that is not a CSS "
           "rule");
    out = cssd_new(ctx, proto, JS_NULL, rule, false, false, 0, true);
    JS_FreeValue(ctx, proto);
    return out;
}

/* CSS Anchor Positioning 1 §8.1's `style`: computed flag unset, readonly flag unset, declarations "The declared
   descriptors in the rule, in specified order", parent CSS rule the rule, owner node null. The block answers no
   index: CSSStyleDeclaration's `getter item` reaches it through the IDL, and Chrome 155.0.8059.84 answers
   `style[0]` with undefined and `0 in style` with false on this interface alone, its `item(0)` naming the
   declaration (css20-chrome/pt3.html), which this engine follows. */
JSValue cssom_position_try_descriptors_for_rule(JSContext *ctx, JSValueConst rule)
{
    JSValue proto = realm_value_get(ctx, g_position_try_proto_slot), out;

    DCHECK(css_rule_is(rule),
           "CSS Anchor Positioning 1 §8.1's `style` was asked to back a block with something that is not a CSS rule");
    out = cssd_new(ctx, proto, JS_NULL, rule, false, false, 0, false);
    JS_FreeValue(ctx, proto);
    return out;
}

/* CSSOM §7.1's ElementCSSInlineStyle: "The style attribute must return a CSSStyleProperties object whose readonly
   flag is unset, whose parent CSS rule is null, and whose owner node is this." [SameObject] is why the block is
   remembered on the element rather than rebuilt: a page holds `el.style` and compares it, and a fresh object
   per read makes every such comparison false — the same rule node identity follows. It is stored as an own
   SLOT, so it is per-flow like everything else on the wrapper. */
static JSValue js_el_get_style(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);
    JSAtom k;
    JSValue cur;

    (void)magic;
    /* Web IDL §3.7.6 Attributes' brand check — "if jsValue does not implement target ... throw a TypeError",
       in the steps that create an attribute getter — and a THROW rather than an assert: the member is on a
       prototype and a page
       reaches an accessor off one with `.call` on anything at all. Web IDL §3.7.5 is "Constants", which is
       what this cited, and a page cannot tell a citation apart from a recollection.
       Without it the block below would be minted
       over an owner node that is not a node, and the first read of its declarations would crash on an engine
       invariant that the page, not the engine, had broken. */
    if (!n || n->type != LXB_DOM_NODE_TYPE_ELEMENT)
        return JS_ThrowTypeError(ctx, "the style attribute was reached on something that is not an element");
    k = JS_ValueToAtom(ctx, g_inline_key);
    CHECK(k != JS_ATOM_NULL, "the inline-style slot key could not be interned");
    if (JS_GetOwnSlot(ctx, &cur, this_val, k) <= 0)
        cur = JS_UNDEFINED;
    if (!JS_IsObject(cur)) {
        JSValue proto = cssd_proto(ctx);

        JS_FreeValue(ctx, cur);
        cur = cssd_new(ctx, proto, this_val, JS_NULL, false, false, 0, true);
        JS_FreeValue(ctx, proto);
        JS_SetProperty(ctx, (JSValue)this_val, k, JS_DupValue(ctx, cur));
    }
    JS_FreeAtom(ctx, k);
    return cur;
}

bool cssom_has_inline_style(const lxb_dom_element_t *el)
{
    const lxb_ns_id_t ns = lxb_dom_interface_node((lxb_dom_element_t *)el)->ns;

    return ns == LXB_NS_HTML || ns == LXB_NS_SVG || ns == LXB_NS_MATH;
}

/* Is `c` CSS Syntax §4.2's whitespace. */
static bool cssd_is_css_whitespace(char c) { return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f'; }

/* CSSOM §7.2 Extensions to the Window Interface's getComputedStyle step 3, over `pseudo`'s bytes: `obj` as a
   computed block records it (cssd_computed_pseudo). Chrome 155.0.8059.84 departs from the steps where a page
   can observe it, measured in getComputedStyle(el, X) for every pseudo-element name with zero, one and two
   colons (css14-chrome/gcs3.html and gcs4.html in the lane scratchpad):
   - the legacy names `before`, `after`, `first-line` and `first-letter` with no colon, in any case, answer the
     pseudo-element, where step 3 is not entered;
   - whitespace after the selector makes it a failure (`::before ` and `after ` are null), where a comment
     does not;
   - ::-webkit-file-upload-button, ::-webkit-input-placeholder, ::cue and every other ::-webkit- name answer
     `elt`, where 3.3 makes them the pseudo-element; Chrome exposes no style for those.
   Named residual. Not covered: the functional pseudo-elements, which do not parse yet, so ::part() and
   ::slotted() are null where Chrome answers `elt`, and ::highlight(), ::picker() and the view-transition ones
   are null where Chrome answers the pseudo-element. Next diff: their rows in pseudo.py's function table. Its
   absence shows as getComputedStyle(el, '::part(x)').length answering 0. */
static int32_t cssd_gcs_obj(const char *pseudo)
{
    static const char *const LEGACY[] = { "before", "after", "first-line", "first-letter" };
    char buf[64];
    const char *text = pseudo, *end;
    SelectorList *sl;
    const lxb_css_selector_list_t *l;
    lxb_css_selector_pseudo_element_id_t id;
    size_t len = strlen(pseudo), i;

    if (*pseudo != ':') {
        for (i = 0; i < sizeof LEGACY / sizeof LEGACY[0]; i++)
            if (strlen(LEGACY[i]) == len && lexbor_str_data_ncasecmp((const lxb_char_t *)pseudo,
                                                                    (const lxb_char_t *)LEGACY[i], len))
                break;
        if (i == sizeof LEGACY / sizeof LEGACY[0]) return 0;   /* step 3 not entered: obj is elt */
        snprintf(buf, sizeof buf, "::%s", LEGACY[i]);
        text = buf;
        len = strlen(buf);
    }
    /* Trailing comments are skipped before the whitespace test, as Chrome skips them. */
    for (end = text + len; end - text >= 4 && end[-1] == '/' && end[-2] == '*';) {
        const char *open = NULL, *p;

        for (p = text; p + 1 < end - 2; p++)
            if (p[0] == '/' && p[1] == '*') open = p;
        if (open == NULL) break;
        end = open;
    }
    if (end > text && cssd_is_css_whitespace(end[-1])) return CSSD_OBJ_NULL;
    /* 3.1: parse as a <pseudo-element-selector>, one simple selector that is a pseudo-element. */
    sl = selector_list_compile(text);
    if (sl == NULL) return CSSD_OBJ_NULL;
    l = sl->list;
    if (l->next != NULL || l->first != l->last || l->first->type != LXB_CSS_SELECTOR_TYPE_PSEUDO_ELEMENT) {
        sl->refs--;
        selector_list_destroy(NULL, sl);
        return CSSD_OBJ_NULL;
    }
    id = (lxb_css_selector_pseudo_element_id_t)l->first->u.pseudo.type;
    sl->refs--;
    selector_list_destroy(NULL, sl);
    switch (id) {
    case LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNKNOWN_WEBKIT:
    case LXB_CSS_SELECTOR_PSEUDO_ELEMENT__WEBKIT_FILE_UPLOAD_BUTTON:
    case LXB_CSS_SELECTOR_PSEUDO_ELEMENT__WEBKIT_INPUT_PLACEHOLDER:
    case LXB_CSS_SELECTOR_PSEUDO_ELEMENT_CUE:
        return 0;
    case LXB_CSS_SELECTOR_PSEUDO_ELEMENT_SCROLL_MARKER:
        DFAIL("getComputedStyle(el, '::scroll-marker') answers every longhand with an empty string at Chrome "
              "155.0.8059.84's full length on an element that is no scroll container (measured); BUILD "
              "css-overflow-5's scroll-marker generation and answer the empty values where it generates none");
        return (int32_t)id;
    default:
        return (int32_t)id;
    }
}

/* CSSOM §7.2 Extensions to the Window Interface's getComputedStyle(elt, pseudoElt), whose step 6 returns "a
   live CSSStyleProperties object" with the computed flag set, the readonly flag set, the parent CSS rule null
   and the owner node `obj`.
   §7.2 HAS NO THROW ANYWHERE IN IT, AND THIS MEMBER HAD ONE. What stood here answered `NotSupportedError` for
   EVERY non-empty pseudoElt, and the six steps contain no such step: step 3 is entered only "If pseudoElt is
   provided, is not the empty string, AND STARTS WITH A COLON", and its 3.2 handles a pseudo this UA cannot
   resolve by making `obj` null rather than by throwing — "If type is failure, or is a ::slotted() or ::part()
   pseudo-element, let obj be null". Three spellings a browser answers were therefore refused: an explicit
   `null` (the declared type was `IDL_DOMSTRING`, not the IDL's `CSSOMString?`, so it arrived as the four
   characters "null" and was non-empty), any COLONLESS string (`getComputedStyle(el, "foo")` is step 3's
   condition unmet, so `obj` stays `elt`), and every call whose second argument a page computed. A fabricated
   refusal is worse than a missing capability: the page cannot tell it from a real UA answer, and no gate here
   can see a member inventing a behaviour its section does not contain.
   WHAT IS GENUINELY MISSING IS STEP 3'S TWO HALVES and they crash by name below. */
static JSValue js_get_computed_style(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    lxb_dom_node_t *n;
    const char *pseudo = NULL;   /* §7.2 step 3's bytes; NULL when the argument is absent or the IDL null */
    int32_t obj;

    (void)magic; (void)this_val;
    /* `elt` is required and its type is `Element`, and BOTH are the declaration's: §3.6 step 5 throws for a
       call with no argument before any body is entered, and §3.2.15's brand test — the node class narrowed to
       an element — throws for anything that is not one. The body's copies of both were the brand written out
       by hand that a declared type exists to replace. */
    DCHECK(argc >= 1, "getComputedStyle's body ran with no `elt` — §3.6 step 5's required-argument check is the "
                      "declaration's and it did not run");
    n = node_of(argv[0]);
    DCHECK(n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "getComputedStyle's `elt` reached its body as something that is not an element — the declaration "
           "brands it against the node class and narrows it with element_is, so §3.2.15 owes the TypeError");
    /* §7.2 STEP 3'S CONDITION IS OVER BYTES, SO IT IS ASKED OF BYTES — never of the argument's TAG. The test
       that stood here was `JS_IsString(argv[1])`, and a concolic fails it BY CONSTRUCTION rather than by
       anything about the value: unknown external input crosses a `CSSOMString?` position AS ITSELF
       (core/idl_args.h's idl_concolic_rule), so `getComputedStyle(el, cfg.pseudo)` was not a string, took the
       no-pseudo arm, and answered the element's own style with nothing anywhere saying a condition had been
       decided by a type test instead of by the value. That is the silent half of §RUN-DON'T-MATCH: an arm
       chosen for a reason that is not about the page's value at all.
       ABSENCE AND NULL ARE THE DECLARATION'S ANSWER AND ARE ASKED AS SUCH. The position is `optional
       CSSOMString? pseudoElt`, so IDL_DOMSTRING_NULLABLE makes Web IDL §3.2.20's null rule convert an explicit
       `null` AND an explicit `undefined` to the IDL null before any ToString — and a concolic is neither, which
       is exactly why THESE two tests are sound where a tag test is not: they ask what the conversion produced,
       not what kind of thing the page wrote. */
    if (argc > 1 && !JS_IsNull(argv[1])) {
        JSValue example = concolic_is(argv[1]) ? concolic_example(ctx, argv[1]) : JS_UNDEFINED;

        /* AN UNKNOWN WITH NO EXAMPLE CANNOT BE ASKED STEP 3'S CONDITION AT ALL, and both of its answers are
           feasible worlds this member's steps tell apart. */
        if (concolic_is(argv[1]) && JS_IsUndefined(example)) {
            const char *shape = concolic_shape_c(argv[1]);

            JS_FreeValue(ctx, example);
            DFAILF("CSSOM §7.2 Extensions to the Window Interface's getComputedStyle was given a `pseudoElt` "
                   "that is UNKNOWN EXTERNAL INPUT WITH NO EXAMPLE (`%s`), and step 3's condition — "
                   "\"provided, is not the empty string, and starts with a colon\" — is a question about its "
                   "BYTES. Both answers are feasible and they are two different objects: step 3 unentered "
                   "leaves `obj` as `elt` and step 6 returns the ELEMENT's computed style, while step 3 entered "
                   "makes `obj` a pseudo-element or null. WHAT IS MISSING is the OUTCOME FORK at this member's "
                   "own seam — it is a plain C body, so building it means making it a step machine and asking "
                   "quickjs-step.h's step_fork_run which completion the condition reached, exactly as "
                   "§6.6.1's three value tests in this file need. ITS ABSENCE WOULD SHOW as a page reading its "
                   "pseudo out of injected state (`getComputedStyle(el, cfg.pseudo)`) exploring neither world.",
                   shape ? shape : "{}");
        }
        DCHECK(!JS_IsObject(example),
               "a `pseudoElt`'s unknown carries an OBJECT as its concrete example — an example is the value "
               "this engine COMPUTED, so it is a primitive, and §7.1.19 ToString over an object one runs the "
               "PAGE's toString from a C activation with no flow base under it");
        /* THE EXAMPLE IS THIS FLOW'S OWN ANSWER TO STEP 3, AND THAT IS A NAMED RESIDUAL. It is the value the
           run computed by running the real operators on real operands, so the arm it selects is the arm a real
           session takes — right for this flow, NARROWER than the spec, and the sibling world is what the fork
           above builds. ITS ABSENCE SHOWS as a page whose computed pseudo happens to be empty never exploring
           the world in which it names a pseudo-element. */
        pseudo = JS_IsUndefined(example) ? JS_ToCString(ctx, argv[1]) : JS_ToCString(ctx, example);
        JS_FreeValue(ctx, example);
        if (!pseudo) return JS_EXCEPTION;
    }
    obj = pseudo != NULL ? cssd_gcs_obj(pseudo) : 0;
    if (pseudo) JS_FreeCString(ctx, pseudo);
    {
        JSValue proto = cssd_proto(ctx), out = cssd_new(ctx, proto, argv[0], JS_NULL, true, true, obj, true);

        JS_FreeValue(ctx, proto);
        return out;
    }
}

void cssom_init(JSContext *ctx)
{
    uintptr_t id;
    static const char DECLARATION_PROTO[] = "CSSOM §6.6.1 CSSStyleDeclaration.prototype";
    static const char FONT_FACE_PROTO[]   = "CSS Fonts 5 §9.1 CSSFontFaceDescriptors.prototype";
    static const char PAGE_PROTO[]        = "CSSOM §6.4.7 CSSPageDescriptors.prototype";
    static const char POSITION_TRY_PROTO[] = "CSS Anchor Positioning 1 §8.1 CSSPositionTryDescriptors.prototype";

    DCHECK(!g_ready, "cssom_init ran twice — one instance is one document");
    idl_indexed_declare(&CSSD_INDEXED);
    /* The shorthand table's own invariants, asserted before anything reads it — §6.6's serialization walks it
       in both directions and the cascade walks it in one, so a row that disagrees with itself is a wrong
       string and a wrong computed value at once. */
    css_shorthand_init();
    /* @LOGICAL — css-writing-modes-4 §6.4 "Abstract-to-Physical Mappings"' table and css-logical-1 §4's
       group table, checked here for the same reason the two beside it are: both are read by a scan that
       stops at the first match, and the §6.4 one must additionally be a PERMUTATION in every column or its
       inverse — which is the direction a `margin-top` query takes — silently answers the wrong side. */
    css_logical_init();
    /* The numeric-production table's, likewise before anything reads it: it is read by BINARY SEARCH, so an
       out-of-order row is not a slow answer but a row the search never reaches — reported as a property the
       table has never heard of, two lines below the row that holds it. */
    css_property_numeric_init();
    /* The UA stylesheet's own invariants, for the same reason: it is scanned first-match-wins, so a duplicated
       row is a declaration that can never be reported and a transcription error nothing else would surface. */
    cssd_ua_table_check();
    cssd_ua_rules_init();
    /* And the table of initial values lexbor's registry does not carry, whose rows are scanned the same
       way and whose every name must still be ABSENT from that registry — a condition
       `cssom_initial_value` cannot ask at the row it is looking up, because the registry is asked and
       returned from above the scan. */
    cssd_initial_unregistered_check();
    g_parser = lxb_css_parser_create();
    CHECK(g_parser != NULL && lxb_css_parser_init(g_parser, NULL) == LXB_STATUS_OK,
          "the CSS parser could not be created");
    g_decl_key = JS_NewPrivateSymbol(ctx, "cssDeclarationBlock");
    g_inline_key = JS_NewPrivateSymbol(ctx, "elementInlineStyle");
    CHECK(!JS_IsException(g_decl_key) && !JS_IsException(g_inline_key),
          "the CSS declaration block key allocations failed");
    {
        /* THE CLASS IS A PER-REALM PROTOTYPE HOLDER AND NOTHING ELSE — no block is ever an instance of it
           (`cssd_new` builds a plain object over the prototype it is handed), which is why a THIRD interface
           over the same record costs a value slot and not a class. `[object …]` is Web IDL §3.7.3's @@toStringTag on
           the prototype, so CSSStyleProperties and CSS Fonts 5 §9.1's CSSFontFaceDescriptors are told apart by
           a page even though their records are identical. */
        JSClassDef d = { "CSSStyleProperties" };
        JS_NewClassID(JS_GetRuntime(ctx), &g_cssd_class);
        JS_NewClass(JS_GetRuntime(ctx), g_cssd_class, &d);
        agent_state_class("element", &g_cssd_class,
                          "CSSOM §6.6.1 \"The CSSStyleDeclaration Interface\"'s per-realm prototype-holder class");
    }
    /* THE TWO HALVES ASK DIFFERENT QUESTIONS AND THEREFORE NO LONGER SHARE A SPELLING, WHICH IS A RETIRED
       ARGUMENT AND NOT A REGRESSION. Each slot used to hand ONE sentence to both, for the stated reason that "the
       same sentence typed twice on two adjacent lines is a fact kept in step by whoever remembers" — true of
       a DESCRIPTION, which is what both halves then wanted. It stopped being true when the realm half became
       a class BRAND: core/realm.h's realm_proto_declare names the object for §20.1.3.6 and for the constraint
       key `%CSSStyleDeclaration.prototype%`, and core/agent_state.h names the SLOT for the assert a forgotten
       release fires. One is an interface identifier and the other is a citation; a single spelling can only
       be wrong for one of them, and it was — the citation went into `class_name` and aborted a real page.
       The clerical risk the old note names is real and is answered by the door instead: a description reaching
       realm_proto_declare is refused there by name, so the two cannot be swapped silently.
       THE NAMES ARE VERIFIED AGAINST THE MAINTAINED EDITIONS AND NOT AGAINST RECALL: CSSOM §6.6.1 "The
       CSSStyleDeclaration Interface" declares `interface CSSStyleDeclaration`; CSSOM §6.4.7 "The CSSPageRule
       Interface" declares `interface CSSPageDescriptors : CSSStyleDeclaration` — the section is titled for
       the RULE and defines the descriptors interface inside it, which is why the citation beside it names a
       section whose title is another interface's and is right anyway; CSS Fonts 5 §9.1 "The CSSFontFaceRule
       interface" declares `interface CSSFontFaceDescriptors : CSSStyleDeclaration`, the same arrangement. */
    g_declaration_proto_slot = realm_proto_declare(ctx, "CSSStyleDeclaration");
    agent_state_realm_slot("element", &g_declaration_proto_slot, DECLARATION_PROTO);
    g_font_face_proto_slot = realm_proto_declare(ctx, "CSSFontFaceDescriptors");
    agent_state_realm_slot("element", &g_font_face_proto_slot, FONT_FACE_PROTO);
    g_page_proto_slot = realm_proto_declare(ctx, "CSSPageDescriptors");
    agent_state_realm_slot("element", &g_page_proto_slot, PAGE_PROTO);
    g_position_try_proto_slot = realm_proto_declare(ctx, "CSSPositionTryDescriptors");
    agent_state_realm_slot("element", &g_position_try_proto_slot, POSITION_TRY_PROTO);
    g_ready = 1;
    {
        static const IdlArgType ONE_STR[1] = { IDL_DOMSTRING };
        /* §6.6.1 writes `getter CSSOMString item(unsigned long index)` and carries NO [EnforceRange], so
           §3.2.4.9 Abstract operations' ConvertToInt modulo IS the specified behaviour and there is nothing
           here to throw. The type states the SIGN, which is the whole of what it decides — see js_cssd_item
           for the array bound that used to be spelled twice because of it. */
        static const IdlArgType ONE_ULONG[1] = { IDL_UNSIGNED_LONG };
        static const IdlArgType THREE_STR[3] = { IDL_DOMSTRING, IDL_DOMSTRING, IDL_DOMSTRING };
        g_set_css_text_id = idl_setter_id(ctx, IDL_DOMSTRING, false, js_cssd_set_css_text, 0);
        /* Web IDL §3.3.10's [PutForwards=cssText], which BOTH `style` attributes carry — CSSOM §7.1
           ElementCSSInlineStyle's on an element and CSSOM §6.4.3 CSSStyleRule's on a style rule — plus the CSS Fonts
           and CSSOM page/margin descriptor blocks below. The five steps are Web IDL §3.7.6 Attributes' and
           are declared ONCE for the whole platform (idl_args.c); this component states only the pair. It had
           its own copy, which is how it came to write Web IDL §3.7.6 step 4.5.8.4's Throw flag as `true` where the
           standard writes `false`, and to reach the forwarded-to setter with a JS_SetPropertyStr from C. */
        g_put_forwards_id = idl_setter_id_put_forwards(ctx, "style", "cssText");
        g_get_prop_id = idl_method_id_step(ctx, ONE_STR, 1, NULL, 0, &CSSD_GET_PROP_DECL, 0);
        g_remove_prop_id = idl_method_id(ctx, ONE_STR, 1, js_cssd_prop_op, 1);
        g_get_priority_id = idl_method_id(ctx, ONE_STR, 1, js_cssd_prop_op, 2);
        g_set_prop_id = idl_method_id_step(ctx, THREE_STR, 3, NULL, 0, &CSSD_SET_PROPERTY_DECL, 0);
        /* §6.6.1: `setProperty(CSSOMString property, CSSOMString value, optional CSSOMString priority = "")` */
        idl_optional_from(2);
        /* §6.6.1's `item` IS A MACHINE — a declaration and not a dispatch, since there is no second body for
           anything to select against. `index` is REQUIRED, and it can be unknown external input. */
        g_item_id = idl_method_id_step(ctx, ONE_ULONG, 1, NULL, 0, &CSSD_ITEM_DECL, 0);
        {
            /* CSSOM §7.2 Extensions to the Window Interface: `getComputedStyle(elt, optional pseudoElt)`.
               DECLARED HERE with the rest — the member lives on the WINDOW, which is per realm, and the
               declaration is the agent's. The number here was CSSOM §7.1, which is The ElementCSSInlineStyle
               Mixin: the sentence beside it already said WINDOW, and every other getComputedStyle citation in
               this file already said CSSOM §7.2. */
            /* `Element elt` IS A DECLARED TYPE and it was IDL_ANY, so §3.2.15's brand test was the body's
               own `node_of` plus a node-type test. Every DOM node wrapper is one class, so the class says
               only "a Node" and idl_iface_narrow(element_is) is what says which kind — the pairing
               core/dom/shadow_root.h states and slot.c, element_internals.c and intersection_observer.c
               already use. */
            /* `optional CSSOMString? pseudoElt` — NULLABLE, and it was declared IDL_DOMSTRING. Web IDL
               §3.2.20's null rule converts an explicit `null` and an explicit `undefined` to the IDL null
               before ToString is ever reached, so the non-nullable spelling handed the body the four
               characters "null" and `getComputedStyle(el, null)` — which every browser answers — was refused
               as a pseudo-element. It is the same load-bearing distinction core/idl_args.h records for
               `textContent`, arriving in a second member. */
            static const IdlArgType TWO[2] = { IDL_INTERFACE, IDL_DOMSTRING_NULLABLE };
            g_id_gcs = idl_method_id(ctx, TWO, 2, js_get_computed_style, 0);
            idl_optional_from(1);
            idl_iface_brand(node_class_id());
            idl_iface_narrow(element_is);
        }
    }
    /* §6.6.1 declares all three per-property spellings `[CEReactions] attribute [LegacyNullToEmptyString]
       CSSOMString`, so `el.style.color = null` REMOVES the declaration exactly as `""` does. This declared them
       with null_to_empty FALSE, which made `null` reach the setter as the four-character string "null" and
       declare `color: null` — the descriptors beside them had it right, which is what made the disagreement
       readable. One id per property, shared by the property's camel-cased, webkit-cased and dashed attributes,
       because §6.6.1 gives all three the same setter steps. */
    /* THE OWN LIST IS BUILT BEFORE THE SETTERS ARE DECLARED, because the space's extent is what this loop
       walks and `cssd_property_id_end` is that extent. Both are per AGENT — a setter id is a runtime's, and
       the list is collected from tables that do not change while one runs. */
    cssd_own_init();
    /* BOTH HALVES ARE STEP MACHINES: the setter has a fork in it, and the getter of a computed block resolves
       a used value, whose layout rests (CSSD_PROP_GET_DECL). One machine declaration per half shared by every
       property, because §6.6.1 gives all three spellings of every property the same steps; what differs per
       property is the `magic`, which is lexbor's own property id. */
    for (id = 0; id < cssd_property_id_end(); id++) {
        const char *pname = cssd_property_name_of(id);

        if (!pname) { g_property_set_id[id] = g_property_get_id[id] = -1; continue; }
        g_property_set_id[id] = idl_setter_id_step(ctx, IDL_DOMSTRING, true, &CSSD_PROP_SET_DECL, (int)id);
        g_property_get_id[id] = idl_getter_id_step(ctx, &CSSD_PROP_GET_DECL, (int)id);
    }
    {
        /* CSS Fonts 5 §9.1 and CSSOM §6.4.7 both declare every descriptor attribute
           `[LegacyNullToEmptyString]`, so `null` reaches the setter as "" and REMOVES the descriptor rather
           than declaring the string "null". */
        int i;

        /* CSS Anchor Positioning 1 §8.1 declares its attributes plain `attribute CSSOMString`, so there `null`
           is the string "null", which no accepted property parses (Chrome 155.0.8059.84 leaves the block alone,
           css20-chrome/pt5.html). */
        for (i = 0; i < DESCRIPTOR_N; i++)
            g_desc_set_id[i] = idl_setter_id(ctx, IDL_DOMSTRING, i < FONT_FACE_DESCRIPTOR_N + PAGE_DESCRIPTOR_N,
                                             js_cssd_descriptor_set, i);
    }
    realm_declare_intrinsic(cssom_install_proto);
}

/* FOUR INTERFACE PROTOTYPE OBJECTS, FOR ONE REALM, because four specs split them. CSSOM §6.6.1 The
   CSSStyleDeclaration Interface's `interface CSSStyleProperties` carries `cssFloat`, and its three
   `partial interface CSSStyleProperties` blocks the per-property camel-cased, webkit-cased and dashed
   attributes; CSS Fonts 5 §9.1 The CSSFontFaceRule interface's
   `interface CSSFontFaceDescriptors : CSSStyleDeclaration` carries the forty-one `@font-face` DESCRIPTORS its
   twenty-one names spell, and CSSOM §6.4.7 The CSSPageRule Interface's
   `interface CSSPageDescriptors : CSSStyleDeclaration` the fourteen `@page` ones its nine names spell, which
   are different sets with a different source (see the tables above); and
   CSSStyleDeclaration carries the block's own eight members, which all three inherit. Installing all of them on
   one object made `CSSStyleProperties` an absent global — an honest ReferenceError for an interface every one
   of this engine's blocks IS — and made `Object.getOwnPropertyNames(CSSStyleDeclaration.prototype)` report
   three hundred property attributes a browser does not have there. Nothing is an instance of the base, so it
   holds no class of its own, exactly as CSSOM §6.1.1's StyleSheet and CSSOM §6.4.2's CSSRule do. */
void cssom_install_proto(JSContext *ctx)
{
    JSValue base, proto, descriptors, page, position_try, prev;
    int d;

    DCHECK(g_ready, "a realm asked for the declaration-block prototypes before the interfaces were declared");
    prev = JS_GetClassProto(ctx, g_cssd_class);
    DCHECK(JS_IsNull(prev), "cssom_install_proto ran twice in one realm");
    JS_FreeValue(ctx, prev);
    base = JS_NewObject(ctx);
    CHECK(!JS_IsException(base), "CSSStyleDeclaration.prototype could not be allocated");
    idl_interface_tag(ctx, base, "CSSStyleDeclaration");
    idl_install_accessor(ctx, base, "parentRule", js_cssd_parent_rule, 0, -1);
    idl_install_accessor(ctx, base, "length", js_cssd_length, 0, -1);
    idl_install_accessor(ctx, base, "cssText", js_cssd_css_text, 0, g_set_css_text_id);
    idl_install_method(ctx, base, "getPropertyValue", g_get_prop_id);
    idl_install_method(ctx, base, "removeProperty", g_remove_prop_id);
    idl_install_method(ctx, base, "getPropertyPriority", g_get_priority_id);
    idl_install_method(ctx, base, "setProperty", g_set_prop_id);
    idl_install_method(ctx, base, "item", g_item_id);

    proto = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(proto), "CSSStyleProperties.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "CSSStyleProperties");
    /* §6.6.1's THREE PER-PROPERTY PARTIAL INTERFACES, each generated from LEXBOR'S OWN CSS PROPERTY REGISTRY:
       §6.6.1 states each of them "for each CSS property property that is a supported CSS property", so the
       registry IS the list — typing a hundred names here would be a second copy of it that could disagree, and
       inventing them would be worse. The three are called here, side by side, because that is what the spec
       declares: three partial interfaces on this one prototype. */
    cssom_install_camel_cased_attributes(ctx, proto);
    cssom_install_webkit_cased_attributes(ctx, proto);
    cssom_install_dashed_attributes(ctx, proto);
    {
        /* §6.6.1's `cssFloat` IS A MEMBER OF `interface CSSStyleProperties` ITSELF — the IDL declares it there
           and not in any of the three partials — AND IT IS A SECOND ATTRIBUTE OVER THE SAME PROPERTY, NOT A
           RENAME OF THE FIRST. The CSS property to IDL attribute algorithm has no float case, so it produces
           `float`, and §6.6.1 then declares `cssFloat` separately, defined to invoke setProperty "with float as
           first argument". Renaming inside the generated loop DELETED `float`, so `element.style.float` was
           undefined in this engine and it is a property of every browser. */
        const lxb_css_entry_data_t *f = lxb_css_property_by_name((const lxb_char_t *)"float", 5);

        DCHECK(f != NULL && f->unique != LXB_CSS_PROPERTY__UNDEF,
               "CSSOM §6.6.1's `cssFloat` forwards to the `float` property and lexbor's registry has no such "
               "row, so the member would answer for a property that does not exist");
        cssom_install_property_attribute(ctx, proto, f->unique, "cssFloat");
    }

    /* CSS Fonts 5 §9.1's CSSFontFaceDescriptors.prototype and CSSOM §6.4.7's CSSPageDescriptors.prototype,
       each over ITS OWN table. Both spellings are installed because the IDL declares both, and the dashed one
       is exactly what css/cssom/cssstyledeclaration-cssfontrule.tentative.html reads (`"unicode-range" in
       style`) and what css/cssom/page-descriptors.html asserts as an own property of the prototype. The
       `strcmp` is not a guard against a bad name: it is the one-word case, where the IDL declares a single
       attribute and the table's two columns coincide to say so. */
    descriptors = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(descriptors), "CSSFontFaceDescriptors.prototype could not be allocated");
    idl_interface_tag(ctx, descriptors, "CSSFontFaceDescriptors");
    for (d = 0; d < FONT_FACE_DESCRIPTOR_N; d++) {
        idl_install_accessor(ctx, descriptors, FONT_FACE_DESCRIPTORS[d].dashed, js_cssd_descriptor_get, d,
                             g_desc_set_id[d]);
        if (strcmp(FONT_FACE_DESCRIPTORS[d].camel, FONT_FACE_DESCRIPTORS[d].dashed) != 0)
            idl_install_accessor(ctx, descriptors, FONT_FACE_DESCRIPTORS[d].camel, js_cssd_descriptor_get, d,
                                 g_desc_set_id[d]);
    }

    page = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(page), "CSSPageDescriptors.prototype could not be allocated");
    idl_interface_tag(ctx, page, "CSSPageDescriptors");
    for (d = 0; d < PAGE_DESCRIPTOR_N; d++) {
        int m = FONT_FACE_DESCRIPTOR_N + d;

        idl_install_accessor(ctx, page, PAGE_DESCRIPTORS[d].dashed, js_cssd_descriptor_get, m,
                             g_desc_set_id[m]);
        if (strcmp(PAGE_DESCRIPTORS[d].camel, PAGE_DESCRIPTORS[d].dashed) != 0)
            idl_install_accessor(ctx, page, PAGE_DESCRIPTORS[d].camel, js_cssd_descriptor_get, m,
                                 g_desc_set_id[m]);
    }

    /* CSS Anchor Positioning 1 §8.1's, each group's camel-cased attributes before its dashed ones as the IDL
       declares them, which is the order Chrome 155.0.8059.84 lists them in (css20-chrome/pt1.html). */
    position_try = JS_NewObjectProto(ctx, base);
    CHECK(!JS_IsException(position_try), "CSSPositionTryDescriptors.prototype could not be allocated");
    idl_interface_tag(ctx, position_try, "CSSPositionTryDescriptors");
    for (d = 0; d < POSITION_TRY_DESCRIPTOR_N;) {
        int end = d, pass, k;

        while (end < POSITION_TRY_DESCRIPTOR_N && POSITION_TRY_DESCRIPTORS[end].group == POSITION_TRY_DESCRIPTORS[d].group)
            end++;
        for (pass = 0; pass < 2; pass++)
            for (k = d; k < end; k++) {
                int m = FONT_FACE_DESCRIPTOR_N + PAGE_DESCRIPTOR_N + k;
                const char *attr = pass == 0 ? POSITION_TRY_DESCRIPTORS[k].camel : POSITION_TRY_DESCRIPTORS[k].dashed;

                if (pass == 1 && strcmp(attr, POSITION_TRY_DESCRIPTORS[k].camel) == 0) continue;
                idl_install_accessor(ctx, position_try, attr, js_cssd_descriptor_get, m, g_desc_set_id[m]);
            }
        d = end;
    }

    JS_SetClassProto(ctx, g_cssd_class, proto);
    realm_value_set(ctx, g_declaration_proto_slot, base);
    realm_value_set(ctx, g_font_face_proto_slot, descriptors);
    realm_value_set(ctx, g_page_proto_slot, page);
    realm_value_set(ctx, g_position_try_proto_slot, position_try);
}

int cssom_put_forwards_setter(void)
{
    DCHECK(g_put_forwards_id >= 0,
           "Web IDL §3.3.10's [PutForwards=cssText] setter was asked for before cssom_init declared it — the "
           "`style` attributes that carry it are installed onto prototypes this component's init runs ahead of");
    return g_put_forwards_id;
}

void cssom_install_style_attribute(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_ready, "the style attribute was installed before cssom_init ran");
    idl_install_accessor(ctx, proto, "style", js_el_get_style, 0, g_put_forwards_id);
}

void cssom_set_inline_property(JSContext *ctx, JSValueConst el, const char *name, const char *value)
{
    JSValue style = js_el_get_style(ctx, el, 0), block;

    CHECK(!JS_IsException(style), "cssom: OOM reaching an element's style attribute");
    block = cssd_block(ctx, style);
    CHECK(!JS_IsException(block), "cssom: an element's style attribute has no declaration block");
    cssd_write_declaration(ctx, block, name, CSSD_WRITE_VALUE, value, false, JS_UNDEFINED);
    JS_FreeValue(ctx, block);
    JS_FreeValue(ctx, style);
}

void cssom_install(JSContext *ctx, JSValueConst global)
{
    JSValue base = realm_value_get(ctx, g_declaration_proto_slot);
    JSValue proto = cssd_proto(ctx);

    DCHECK(g_ready, "the declaration-block interfaces were installed before cssom_init ran");
    DCHECK(JS_IsObject(base),
           "the declaration-block interfaces were installed in a realm that never ran their prototype install");
    node_install_interface(ctx, global, "CSSStyleDeclaration", base);
    node_install_interface(ctx, global, "CSSStyleProperties", proto);
    {
        JSValue descriptors = realm_value_get(ctx, g_font_face_proto_slot);

        DCHECK(JS_IsObject(descriptors),
               "CSSFontFaceDescriptors was installed in a realm that never ran its prototype install");
        node_install_interface(ctx, global, "CSSFontFaceDescriptors", descriptors);
        JS_FreeValue(ctx, descriptors);
    }
    {
        JSValue page = realm_value_get(ctx, g_page_proto_slot);

        DCHECK(JS_IsObject(page),
               "CSSPageDescriptors was installed in a realm that never ran its prototype install");
        node_install_interface(ctx, global, "CSSPageDescriptors", page);
        JS_FreeValue(ctx, page);
    }
    {
        JSValue position_try = realm_value_get(ctx, g_position_try_proto_slot);

        DCHECK(JS_IsObject(position_try),
               "CSSPositionTryDescriptors was installed in a realm that never ran its prototype install");
        node_install_interface(ctx, global, "CSSPositionTryDescriptors", position_try);
        JS_FreeValue(ctx, position_try);
    }
    JS_FreeValue(ctx, base);
    JS_FreeValue(ctx, proto);
    idl_install_method(ctx, global, "getComputedStyle", g_id_gcs);
}

void cssom_free(JSRuntime *rt)
{
    if (!g_ready) return;
    JS_FreeValueRT(rt, g_decl_key);   /* the prototypes are the REALMS' — released with their contexts */
    JS_FreeValueRT(rt, g_inline_key);
    g_decl_key = g_inline_key = JS_UNDEFINED;
    /* THE PARSE TABLE GOES BEFORE THE PARSER, because dropping a slot asserts that the parser is not
       pointing at the arena it is about to free — a check that reads `g_parser` and would read it out of
       freed memory if the parser had gone first. */
    cssd_sheet_parse_free();
    css_author_sheets_drop_kept();
    cssd_ua_rules_free();
    /* The selector state is released BY NAME: `lxb_css_parser_destroy` frees the parser's stack, rules, string
       buffer, log and tokenizer and does NOT touch `selectors`, so the record installed in cssom_init is this
       component's to free — and freeing it after the parser would read a pointer out of freed memory. */
    if (g_parser) {
        lxb_css_parser_destroy(g_parser, true);
        g_parser = NULL;
    }
    g_ready = 0;
    /* THE CLASS ID AND THE THREE PROTOTYPE SLOTS ARE NOT RESET HERE. All four are declared under
       `element`, whose release ends in agent_state_undo — one reset, computed from the registry that
       already holds their addresses and their kinds, rather than a second list kept in step with the
       declarations three hundred lines above by whoever remembered. What stays is every REFERENCE and the
       null that guards a free: the undo resets HANDLES and never references, so the two key values, the
       parse table, the selector state and the parser keep their own reset beside them.
       AND THE CASCADE REACHED THIS FILE, which is the claim that entitles element_free's last line to put
       the four back: element_free calls cssom_free, and this says so. See core/agent_state.h. */
    agent_state_reached("element");
}
