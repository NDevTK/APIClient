/* See parse_url.h. */
#include <string.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/html/parse_url.h"
#include "solver/concolic.h"

/* A document with no address has no base, so its parse is of an absolute URL only. */
static bool parse_against(const char *base_url, int encoding, const char *url, size_t len, UrlRecord *out)
{
    UrlRecord base;
    bool have_base, ok;

    url_record_init(&base);
    url_record_init(out);
    have_base = base_url && *base_url && url_parse(&base, base_url, strlen(base_url), NULL);
    ok = url_parse_in_encoding(out, url, len, have_base ? &base : NULL, encoding);
    url_record_free(&base);
    return ok;
}

static char *serialize_parsed(bool parsed, UrlRecord *rec)
{
    char *out = parsed ? url_serialize(rec, /*exclude_fragment*/ false) : NULL;

    CHECK(!parsed || out != NULL, "HTML §2.4.2: OOM serializing a parsed URL");
    url_record_free(rec);
    return out;
}

bool html_encoding_parse_url(JSContext *ctx, const char *url, size_t len, UrlRecord *out)
{
    return parse_against(document_base_url(ctx), document_encoding(ctx), url, len, out);
}

bool html_encoding_parse_url_of(const lxb_dom_document_t *doc, const char *url, size_t len, UrlRecord *out)
{
    return parse_against(document_base_url_of(doc), document_encoding_of(doc), url, len, out);
}

static JSValue parse_unknown_against(JSContext *ctx, const char *base_url, int encoding, JSValueConst input)
{
    JSValue filled = concolic_rederive(ctx, input), ex = concolic_example_string(ctx, filled), r;
    UrlRecord rec;
    bool ok = false;

    url_record_init(&rec);
    if (JS_IsString(ex)) {
        size_t len;
        const char *s = JS_ToCStringLen(ctx, &len, ex);

        CHECK(s != NULL, "HTML §2.4.2: OOM reading an unknown URL's example");
        ok = parse_against(base_url, encoding, s, len, &rec);
        JS_FreeCString(ctx, s);
    }
    r = url_parse_unknown(ctx, concolic_is(filled) ? filled : input, base_url, encoding, ok ? &rec : NULL);
    url_record_free(&rec);
    JS_FreeValue(ctx, ex);
    JS_FreeValue(ctx, filled);
    return r;
}

JSValue html_encoding_parse_unknown_url(JSContext *ctx, JSValueConst input)
{
    return parse_unknown_against(ctx, document_base_url(ctx), document_encoding(ctx), input);
}

JSValue html_encoding_parse_unknown_url_of(JSContext *ctx, const lxb_dom_document_t *doc, JSValueConst input)
{
    return parse_unknown_against(ctx, document_base_url_of(doc), document_encoding_of(doc), input);
}

char *html_encoding_parse_and_serialize_url(JSContext *ctx, const char *url, size_t len)
{
    UrlRecord rec;
    bool ok = html_encoding_parse_url(ctx, url, len, &rec);

    return serialize_parsed(ok, &rec);
}

char *html_encoding_parse_and_serialize_url_of(const lxb_dom_document_t *doc, const char *url, size_t len)
{
    UrlRecord rec;
    bool ok = html_encoding_parse_url_of(doc, url, len, &rec);

    return serialize_parsed(ok, &rec);
}
