/* A binary request body read as the fields its encoder wrote, into the structure of solver/body_node.h: the Protocol
   Buffers wire format ("Encoding", protobuf.dev), and gRPC's Length-Prefixed-Message frames of it ("gRPC over HTTP2"),
   which gRPC-Web and Connect's streaming calls send too.
   The content type names the format and the bytes never do. The wire states a field's number and how many bytes it has,
   not its type or its name, so what one reading does not settle stays bytes, and a name comes only from the member the
   page's encoder read the value from (concolic_read_name_c).
   Every reading reproduces its bytes: a tag, a length or a number written longer than it need be is no reading, since
   whoever edits one field has the rest written again.
   Named residual. Not covered: an unknown a page put into the base64 text of a gRPC-Web-Text body, frames of JSON, and a
   body read to its end inside the call (solver/body_text.h's residual). Next diff builds: base64's image of an unknown
   as a codec's, and JSON's reader over a range of the bytes. Absence shows as: such a body stated as text or bytes. */
#ifndef ENGINE_HOST_SOLVER_BODY_WIRE_H
#define ENGINE_HOST_SOLVER_BODY_WIRE_H

#include "core/mime/mime_type.h"
#include "solver/body_node.h"
#include "solver/endpoint.h"

typedef enum {
    WIRE_NONE,          /* the type names no format read here */
    WIRE_MESSAGE,       /* one message */
    WIRE_FRAMES,        /* length-prefixed messages */
    WIRE_FRAMES_TEXT    /* the same in base64 */
} WireFormat;
WireFormat wire_format_of(const MimeType *type);

/* The structure of `body`, whose type names `format`, and its encoding. NULL where the bytes are not wholly that. The
   answer is the caller's. */
BodyNode *body_wire_read(const EndpointBody *body, WireFormat format, BodyEncoding *encoding);

#endif
