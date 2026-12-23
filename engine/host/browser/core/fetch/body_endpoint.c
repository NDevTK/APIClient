/* See body_endpoint.h. */
#include "check.h"
#include "core/fetch/body_endpoint.h"
#include "solver/reclaim.h"

EndpointBody body_state_endpoint(const BodyState *b, const char *mime, EndpointBodySpan **spans)
{
    EndpointBody eb = endpoint_body(mime, NULL, 0, EPB_UNSTATED);
    const BodyContent content = body_state_content(b, &eb.bytes, &eb.len);
    const BodySpan *s = body_state_spans(b, &eb.nspan);

    DCHECK(content == BODY_BYTES || content == BODY_SHAPE, "an endpoint's body was asked of a body with no bytes to state");
    *spans = NULL;
    if (eb.nspan > 0) {
        *spans = reclaim_malloc((size_t)eb.nspan * sizeof **spans);
        CHECK(*spans, "body: OOM stating which bytes of a request body are unknown input");
        for (int i = 0; i < eb.nspan; i++)
            (*spans)[i] = (EndpointBodySpan){ s[i].off, s[i].len, s[i].known, s[i].text, s[i].shape, s[i].root,
                                              s[i].ident, s[i].read, s[i].member };
    }
    eb.span = *spans;
    eb.kind = content == BODY_SHAPE ? EPB_SHAPE : eb.nspan > 0 ? EPB_EXAMPLE : EPB_SENT;
    eb.text = b->unknown;
    return eb;
}
