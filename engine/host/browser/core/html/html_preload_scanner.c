/* See html_preload_scanner.h. */
#include "core/html/html_preload_scanner.h"

#include <lexbor/html/tokenizer.h>
#include <lexbor/html/token.h>
#include <lexbor/tag/const.h>
#include <lexbor/ns/const.h>
#include <lexbor/dom/interfaces/attr_const.h>

#include "check.h"
#include "core/loader/document_scripts.h"
#include "core/timing/thread_work.h"
#include "solver/rest_unit.h"

struct HtmlPreloadScan {
    lxb_html_tokenizer_t *tkz;
    const lxb_char_t     *bytes;
    size_t                len, off;
    size_t                foreign;    /* open `svg`/`math` start tags: §13.2.6.5's foreign content */
    size_t                templates;  /* open HTML `template` start tags: a separate tree */
    BundleId              id;
    bool                  ended;
};

/* The token's attribute named `id`, or NULL. The tokenizer has removed any duplicate, as §13.2.5.33 "Attribute name
   state" says ("the new attribute must be removed from the token"). */
static const lxb_html_token_attr_t *scan_attr(const lxb_html_token_t *token, lxb_dom_attr_id_t id)
{
    const lxb_html_token_attr_t *a;

    for (a = token->attr_first; a; a = a->next)
        if (a->name != NULL && a->name->attr_id == id) return a;
    return NULL;
}

static lxb_html_token_t *scan_token_done(lxb_html_tokenizer_t *tkz, lxb_html_token_t *token, void *ctx)
{
    HtmlPreloadScan *scan = ctx;
    bool close = (token->type & LXB_HTML_TOKEN_TYPE_CLOSE) != 0;
    bool self_close = (token->type & LXB_HTML_TOKEN_TYPE_CLOSE_SELF) != 0;

    DCHECK(scan != NULL && scan->tkz == tkz, "a preload scan's token reached a callback for another tokenizer");
    switch (token->tag_id) {
    case LXB_TAG_SVG:
    case LXB_TAG_MATH:
        if (close) { if (scan->foreign) scan->foreign--; }
        else if (!self_close) scan->foreign++;
        return token;
    case LXB_TAG_TEMPLATE:
        if (scan->foreign) return token;
        if (close) { if (scan->templates) scan->templates--; }
        else scan->templates++;
        return token;
    default:
        break;
    }
    if (close || token->tag_id == LXB_TAG__TEXT || token->tag_id == LXB_TAG__EM_COMMENT ||
        token->tag_id == LXB_TAG__EM_DOCTYPE || token->tag_id == LXB_TAG__END_OF_FILE)
        return token;
    if (token->tag_id == LXB_TAG_SCRIPT && !scan->templates) {
        const lxb_html_token_attr_t *src = scan_attr(token, LXB_DOM_ATTR_SRC);
        const lxb_html_token_attr_t *type = scan_attr(token, LXB_DOM_ATTR_TYPE);

        bundle_id_script(&scan->id, src != NULL, src ? src->value : NULL, src ? src->value_size : 0,
                         script_type_of(type ? type->value : NULL, type ? type->value_size : 0));
    }
    /* §13.2.6.4.4's and §13.2.6.4.7's tokenizer switches for an element whose content is not markup, with the
       scripting flag set, as the document's own parse has it. In foreign content §13.2.6.5 switches nothing. */
    lxb_html_tokenizer_set_state_by_tag(tkz, /*scripting*/ true, token->tag_id,
                                        scan->foreign ? LXB_NS_SVG : LXB_NS_HTML);
    return token;
}

HtmlPreloadScan *html_preload_scan_begin(const lxb_char_t *bytes, size_t len)
{
    HtmlPreloadScan *scan = lexbor_calloc(1, sizeof *scan);

    CHECK(scan != NULL, "OOM beginning a document's preload scan");
    DCHECK(bytes != NULL || len == 0, "a preload scan was handed a length with no bytes");
    scan->tkz = lxb_html_tokenizer_create();
    CHECK(scan->tkz != NULL && lxb_html_tokenizer_init(scan->tkz) == LXB_STATUS_OK,
          "OOM creating a preload scan's tokenizer");
    lxb_html_tokenizer_callback_token_done_set(scan->tkz, scan_token_done, scan);
    CHECK(lxb_html_tokenizer_begin(scan->tkz) == LXB_STATUS_OK, "OOM beginning a preload scan's tokenizer");
    scan->bytes = bytes;
    scan->len = len;
    bundle_id_begin(&scan->id);
    return scan;
}

void html_preload_scan_step(HtmlPreloadScan *scan)
{
    size_t n;
    lxb_status_t st;

    DCHECK(scan != NULL && !scan->ended, "a preload scan was stepped after it ended");
    n = rest_unit_items(REST_UNIT_INPUT_BYTES);
    if (n > scan->len - scan->off) n = scan->len - scan->off;
    rest_unit_begin(REST_UNIT_INPUT_BYTES);
    st = n ? lxb_html_tokenizer_chunk(scan->tkz, scan->bytes + scan->off, n) : LXB_STATUS_OK;
    thread_work_charge(THREAD_WORK_HTML_PARSE, n);
    rest_unit_end();
    CHECK(st == LXB_STATUS_OK, "a preload scan's tokenizer failed — §13.2.5 rejects no input, so this is memory");
    scan->off += n;
    if (scan->off == scan->len) {
        CHECK(lxb_html_tokenizer_end(scan->tkz) == LXB_STATUS_OK,
              "a preload scan's end of file failed — §13.2.5 rejects no input, so this is memory");
        scan->ended = true;
    }
}

bool html_preload_scan_ended(const HtmlPreloadScan *scan)
{
    DCHECK(scan != NULL, "a preload scan's end was asked of no scan");
    return scan->ended;
}

unsigned html_preload_scan_bundle_id(const HtmlPreloadScan *scan)
{
    DCHECK(scan != NULL && scan->ended, "a preload scan's bundle id was asked before it tokenized its last byte");
    return bundle_id_value(&scan->id);
}

void html_preload_scan_free(HtmlPreloadScan *scan)
{
    if (!scan) return;
    lxb_html_tokenizer_destroy(scan->tkz);
    lexbor_free(scan);
}
