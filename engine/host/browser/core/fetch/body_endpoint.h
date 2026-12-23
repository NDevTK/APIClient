/* A request's extracted body (core/fetch/body.h) as the surface takes one (solver/endpoint.h). */
#ifndef ENGINE_HOST_BROWSER_CORE_FETCH_BODY_ENDPOINT_H
#define ENGINE_HOST_BROWSER_CORE_FETCH_BODY_ENDPOINT_H

#include "core/fetch/body.h"
#include "solver/endpoint.h"

/* The body, of content type `mime`: the bytes the request sends, or an unknown's
   display shape with the unknown; a body with unknown ranges is an example, since a byte with none is one nobody wrote.
   Borrowed from the state but for `*spans`, which the caller frees. Never a stream-backed or an absent one. */
EndpointBody body_state_endpoint(const BodyState *b, const char *mime, EndpointBodySpan **spans);

#endif
