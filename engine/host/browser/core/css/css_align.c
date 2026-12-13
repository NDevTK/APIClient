/* css-align-3's alignment value — see core/css/css_align.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/css/css.h>

#include "check.h"
#include "core/css/css_align.h"
#include "core/css/css_value_parse.h"

bool css_align_property(CssPropertyId id)
{
    return id == CSS_PROPERTY_ALIGN_CONTENT || id == CSS_PROPERTY_JUSTIFY_CONTENT ||
           id == CSS_PROPERTY_ALIGN_ITEMS || id == CSS_PROPERTY_JUSTIFY_ITEMS || id == CSS_PROPERTY_ALIGN_SELF ||
           id == CSS_PROPERTY_JUSTIFY_SELF;
}

/* A lexbor value id of the alignment grammar as the keyword of the same spelling; INVALID for an absent part.
   Both enumerations are this engine's own, so a value id with no keyword is a table that came apart. */
static CssKeyword css_align_keyword(lxb_css_value_type_t type)
{
    const lxb_css_data_t *v;
    CssKeyword k;

    if (type == LXB_CSS_VALUE__UNDEF) return CSS_KEYWORD_INVALID;
    v = lxb_css_value_by_id(type);
    DCHECKF(v != NULL, "lexbor's alignment grammar stored value id %u, which its value table lacks", (unsigned)type);
    k = css_keyword_of((const char *)v->name, v->length);
    DCHECKF(k != CSS_KEYWORD_INVALID, "lexbor's alignment value `%s` has no core/css/css_keyword.h keyword",
            (const char *)v->name);
    return k;
}

static lxb_css_value_type_t css_align_value_id(CssKeyword k)
{
    const char *name;
    lxb_css_value_type_t type;

    if (k == CSS_KEYWORD_INVALID) return LXB_CSS_VALUE__UNDEF;
    name = css_keyword_name(k);
    type = lxb_css_value_by_name((const lxb_char_t *)name, strlen(name));
    DCHECKF(type != LXB_CSS_VALUE__UNDEF, "alignment keyword `%s` has no lexbor value id", name);
    return type;
}

bool css_align_parse(CssPropertyId id, const char *text, CssAlign *out)
{
    const lxb_css_rule_declaration_t *d;
    const lxb_css_property_alignment_t *a;
    CssValueParse vp;
    bool ok = false;

    DCHECKF(css_align_property(id) && css_property_lexbor_id(id) != LXB_CSS_PROPERTY__UNDEF && text != NULL &&
            out != NULL,
            "an alignment value was parsed for row %u, which is none of css-align-3's six registry rows, or from "
            "no text", (unsigned)id);
    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, css_property_lexbor_id(id), text, strlen(text));
    a = d != NULL ? (const lxb_css_property_alignment_t *)d->u.user : NULL;
    /* A CSS-wide keyword is a value of every property and no alignment; CSS Cascade §7's defaulting answers it
       before a computed alignment is asked for. */
    if (a != NULL && a->type != LXB_CSS_VALUE_INITIAL && a->type != LXB_CSS_VALUE_INHERIT &&
        a->type != LXB_CSS_VALUE_UNSET && a->type != LXB_CSS_VALUE_REVERT) {
        out->value = css_align_keyword(a->type);
        out->overflow = css_align_keyword(a->overflow);
        out->baseline = css_align_keyword(a->baseline);
        out->legacy = a->legacy;
        ok = true;
    }
    css_value_parse_end(&vp);
    return ok;
}

char *css_align_serialize(CssPropertyId id, CssAlign a)
{
    lxb_css_property_alignment_t v;
    CssValueParse vp;
    char *out;

    DCHECKF(css_align_property(id) && a.value != CSS_KEYWORD_INVALID,
            "an alignment value with no keyword, or for row %u, which is none of the six, was serialized",
            (unsigned)id);
    v.type = css_align_value_id(a.value);
    v.overflow = css_align_value_id(a.overflow);
    v.baseline = css_align_value_id(a.baseline);
    v.legacy = a.legacy;
    css_value_parse_begin(&vp);
    out = css_value_parse_serialize(&vp, &v, css_property_lexbor_id(id), LXB_CSS_NUMBER_FORM_CSSOM);
    css_value_parse_end(&vp);
    return out;
}
