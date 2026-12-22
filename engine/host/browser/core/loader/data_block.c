/* HTML §4.12.1 "The script element"'s data blocks; see data_block.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/frame/window_proxy.h"
#include "core/loader/data_block.h"
#include "core/loader/document_scripts.h"
#include "core/html/html_script.h"
#include "core/realm.h"
#include "solver/concolic.h"
#include "solver/world.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

int data_block_is(lxb_dom_element_t *el)
{
    /* script_block_type answers for any element's `type` attribute, an `<input type=x>`'s included. */
    if (!el || !html_script_is(lxb_dom_interface_node(el)))
        return 0;
    return script_block_type(el) == SCRIPT_TYPE_NONE;
}

/* Whether an id can stand in a hole: a shape names its unknown between braces, which endpoint.c's reader matches with
   `{[^{}]+}`, so a brace in a name would end it early. */
static int id_is_spellable(const lxb_char_t *s, size_t n)
{
    size_t i;

    if (n == 0)
        return 0;
    for (i = 0; i < n; i++) {
        lxb_char_t c = s[i];
        if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9'))
            continue;
        if (c == '_' || c == '-' || c == '.' || c == '$')
            continue;
        return 0;
    }
    return 1;
}

/* A data block's slot: what its child text content is, where the page's own program did not write it. A String is
   the name of a served block (data_block_served); an unknown is that text's own value, a derivation of the unknown
   markup it was parsed from (data_block_parsed). Undefined, and absent, is a text the page composed. */
static JSAtom    g_atom_text = JS_ATOM_NULL;
/* The realm's served `script` elements so far, {n: their count, "#<id>": a block named by that id}. */
static JSClassID g_slot = JS_INVALID_CLASS_ID;

static void data_block_set(JSContext *ctx, lxb_dom_node_t *script, JSValue v)
{
    JSValue wrap = node_wrap(ctx, script);

    CHECK(JS_IsObject(wrap), "data_block: OOM wrapping a data block");
    CHECK(JS_DefinePropertyValue(ctx, wrap, g_atom_text, v, JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE) >= 0,
          "data_block: OOM recording a data block's text");
    JS_FreeValue(ctx, wrap);
}

/* The slot's value, owned, or JS_UNDEFINED. */
static JSValue data_block_text_of(JSContext *ctx, const lxb_dom_node_t *script)
{
    JSValueConst wrap = node_wrap_peek(script);
    JSValue v;

    if (!JS_IsObject(wrap) || JS_GetOwnSlot(ctx, &v, wrap, g_atom_text) <= 0) return JS_UNDEFINED;
    return v;
}

/* The name of the served `script` element at `i` among the document's: `script#<id>`, or `script[<i>]` where it has
   no id a hole can spell, or one an earlier block took. A child document's scripts are numbered apart, so its
   names end in its own (`@<name>`). Owned (lexbor_free). */
static char *data_block_name(JSContext *ctx, JSValueConst rec, lxb_dom_element_t *el, int32_t i)
{
    JSValueConst self = document_window_proxy(ctx);
    const char *frame = window_proxy_is(self) && !window_proxy_is_top_level(self) ? world_doc_name(document_doc(ctx))
                                                                                  : "";
    size_t idl = 0, cap;
    const lxb_char_t *id = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"id", 2, &idl);
    char *out;

    if (!id) idl = 0;
    cap = strlen(frame) + idl + sizeof "script[]@" + 20;
    out = (char *)lexbor_malloc(cap);
    CHECK(out != NULL, "data_block: OOM naming a data block");
    if (id && id_is_spellable(id, idl)) {
        JSValue taken;

        snprintf(out, cap, "#%.*s", (int)idl, (const char *)id);
        taken = JS_GetPropertyStr(ctx, rec, out);
        if (JS_IsUndefined(taken)) {
            CHECK(JS_SetPropertyStr(ctx, rec, out, JS_TRUE) >= 0, "data_block: OOM recording a data block's id");
            snprintf(out, cap, "script#%.*s%s%s", (int)idl, (const char *)id, *frame ? "@" : "", frame);
            return out;
        }
        JS_FreeValue(ctx, taken);
    }
    snprintf(out, cap, "script[%d]%s%s", (int)i, *frame ? "@" : "", frame);
    return out;
}

void data_block_served(JSContext *ctx, lxb_dom_node_t *script)
{
    JSValue rec = realm_value_get(ctx, g_slot), n = JS_GetPropertyStr(ctx, rec, "n"), v;
    int32_t i = 0;
    char *name;

    CHECK(JS_ToInt32(ctx, &i, n) == 0, "data_block: the count of a document's scripts is no number");
    CHECK(JS_SetPropertyStr(ctx, rec, "n", JS_NewInt32(ctx, i + 1)) >= 0, "data_block: OOM counting a script");
    if (data_block_is(lxb_dom_interface_element(script))) {
        name = data_block_name(ctx, rec, lxb_dom_interface_element(script), i);
        v = JS_NewString(ctx, name);
        CHECK(!JS_IsException(v), "data_block: OOM recording a data block's name");
        lexbor_free(name);
        data_block_set(ctx, script, v);
    }
    JS_FreeValue(ctx, rec);
}

void data_block_parsed(JSContext *ctx, lxb_dom_node_t *script, JSValueConst markup, int i)
{
    lxb_char_t *text;
    size_t len = 0;
    char op[48];

    if (!concolic_is(markup) || !data_block_is(lxb_dom_interface_element(script))) return;
    text = lxb_dom_node_text_content(script, &len);
    snprintf(op, sizeof op, "data block %d", i);
    data_block_set(ctx, script, concolic_builtin_hook(ctx, markup, op,
                                                      JS_NewStringLen(ctx, text ? (const char *)text : "", len)));
    if (text) lxb_dom_document_destroy_text(script->owner_document, text);
}

/* DOM §4.2.3's children changed steps, which a write of the text runs too: the text is the page's from here on. */
static void data_block_children_changed(JSContext *ctx, lxb_dom_node_t *parent)
{
    JSValue v;

    if (!html_script_is(parent)) return;
    v = data_block_text_of(ctx, parent);
    if (!JS_IsUndefined(v)) data_block_set(ctx, parent, JS_UNDEFINED);
    JS_FreeValue(ctx, v);
}

JSValue data_block_wrap_text(JSContext *ctx, lxb_dom_element_t *el, JSValue text)
{
    const char *src;
    char *shape;
    size_t n;
    JSValue r, of;

    if (!data_block_is(el)) return text;
    of = data_block_text_of(ctx, lxb_dom_interface_node(el));
    if (JS_IsUndefined(of)) return text;
    DCHECK(JS_IsString(text), "a data block's child text content is not a string");
    if (concolic_is(of)) {
        JS_FreeValue(ctx, text);
        return of;
    }
    src = JS_ToCString(ctx, of);
    CHECK(src != NULL, "data_block: OOM reading a data block's name");
    n = strlen(src) + 3;
    shape = (char *)lexbor_malloc(n);
    CHECK(shape != NULL, "data_block: OOM spelling the provenance of a data block's content");
    snprintf(shape, n, "{%s}", src);
    /* Served and minted unknown: the bytes stand in the document, and a gate over them forks. */
    r = concolic_new(ctx, shape, src, CONCOLIC_WHOSE_SERVED, CONCOLIC_TYF_STRING, text);
    lexbor_free(shape);
    JS_FreeCString(ctx, src);
    JS_FreeValue(ctx, of);
    return r;
}

void data_block_init(JSContext *ctx)
{
    DCHECK(g_atom_text == JS_ATOM_NULL, "data_block_init ran twice — its slots are declared once per agent");
    g_atom_text = JS_NewPrivateAtom(ctx, "dataBlockText");
    CHECK(g_atom_text != JS_ATOM_NULL, "data_block: the slot key could not be interned");
    g_slot = realm_value_declare(ctx, "the document's count of served script elements, and their data blocks' ids");
    agent_state_realm_slot("document", &g_slot, "the per-realm record of served script elements");
    node_add_children_changed_hook(data_block_children_changed);
}

void data_block_install_document(JSContext *ctx)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(rec) && JS_SetPropertyStr(ctx, rec, "n", JS_NewInt32(ctx, 0)) >= 0,
          "data_block: this realm's record of served scripts could not be allocated");
    realm_value_set(ctx, g_slot, rec);
}

void data_block_free(JSRuntime *rt)
{
    DCHECK(g_atom_text != JS_ATOM_NULL, "data blocks were released in an agent that never declared them");
    JS_FreeAtomRT(rt, g_atom_text);
    g_atom_text = JS_ATOM_NULL;
    agent_state_reached("document");
}
