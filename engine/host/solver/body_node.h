/* A request body as the structure the page composed it from: the `body` member of an endpoint record
   (solver/endpoint.h), `{"encoding":…,"nodes":[NODE,…]}`. The nodes stand in one list, a container before what it holds,
   since the page decides how deep they nest. */
/* A node's keys. `name`, on an object's member and a form's entry, with `nameSpans` where it is no one determined string.
   `type`:
     `object`, `array`, `fields` (a form's entries), `message` (a Protocol Buffers message's records) and `frames` (gRPC's
       length-prefixed messages), with `members`, how many nodes it holds, in the order sent
     `string`, `number`, `boolean`, `null`, `file` or `unknown`, a leaf with `spans`, its text in order; `exampleType`, the
       type an unknown's example has where the path proved none; `domain`; and `others`, the texts other sightings sent
     `bytes`, a body composed in a buffer or a part of one, with `spans`; and what else its bytes may be and cannot say
       they are: `text`, and `packed`, the numbers of a packed list.
   A form's entry states `submitter`, `filename` and `contentType` where it has them. A message's record has no name and
   states its `field` number and `wire` type (`varint`, `i64`, `len`, `group`, `i32`), a frame its `flags`.
   `member`, on a leaf with no name: the name of the member the page read its unknown from. */
/* A span is the page's own as {"text"}, or an unknown's as {"text"?,"root","attackerSource","shape"}, its text the
   example, absent where there is none, and its shape its display spelling. A span of bytes has `length` and `base64` for
   `text`, and its own `domain`. `domain` is what the composing path proved of the unknown (the keys `params` uses) and a
   form control's own constraints. */
#ifndef ENGINE_HOST_SOLVER_BODY_NODE_H
#define ENGINE_HOST_SOLVER_BODY_NODE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"
#include "core/json_buf.h"

typedef enum {
    BODY_ENCODING_UNSTATED,   /* no structure is stated */
    BODY_ENCODING_JSON, BODY_ENCODING_FORM, BODY_ENCODING_MULTIPART, BODY_ENCODING_TEXT, BODY_ENCODING_BYTES,
    BODY_ENCODING_PROTOBUF,     /* a message */
    BODY_ENCODING_GRPC,         /* frames */
    BODY_ENCODING_GRPC_TEXT     /* frames in base64 */
} BodyEncoding;

typedef struct BodyNode BodyNode;

/* An empty container. Every tree is one reference, which body_node_free gives back and body_node_ref adds to. */
BodyNode *body_node_object(void);
BodyNode *body_node_array(void);
BodyNode *body_node_fields(void);
BodyNode *body_node_message(void);
BodyNode *body_node_frames(void);
BodyNode *body_node_ref(BodyNode *node);
void body_node_free(BodyNode *node);

/* A leaf over the primitive `v`, or over an unknown. Reads the running flow's constraint for its domain. */
BodyNode *body_node_leaf(JSContext *ctx, JSValueConst v);
/* The same where the body writes `v` as text, whatever type it has: in a JSON string's quotes, or in a form. */
BodyNode *body_node_text(JSContext *ctx, JSValueConst v);
/* A leaf for a file, whose bytes the record does not hold. */
BodyNode *body_node_file(void);
/* An unknown some bytes are of: its spelling, its delivery root, the identity its domain is read under and the name of the
   member it was read from (concolic_read_name_c), each but the first NULL for none. */
typedef struct { const char *shape, *root, *ident, *member; } BodyUnknown;
/* A leaf of bytes, of text or of a number's digits, made of runs. */
BodyNode *body_node_bytes(void);
BodyNode *body_node_string(void);
BodyNode *body_node_digits(void);
/* The next `len` bytes of such a leaf, NULL for ones nobody wrote: the page's own where `u` is NULL. */
void body_node_run_add(BodyNode *leaf, const uint8_t *bytes, size_t len, const BodyUnknown *u);
/* The numbers of the packed list a leaf of bytes may be, as JSON strings with commas between, taken; and the text it may
   be, `len` bytes of it. */
void body_node_packed(BodyNode *leaf, char *numbers);
void body_node_may_be_text(BodyNode *leaf, const uint8_t *text, size_t len);
/* Whether `node` holds others. */
bool body_node_container(const BodyNode *node);
/* The name of an object's member or a form's entry `i`, or NULL past the last and for any other node. Borrowed. */
const char *body_node_name(const BodyNode *node, int i);
/* What an array, an object or a form holds at `i`, or NULL past the last and for any other node. Borrowed. */
const BodyNode *body_node_item(const BodyNode *node, int i);
/* The message a body of one is, or its first frame's, else NULL; and the field number of a message's record `i`, 0 past the
   last. */
const BodyNode *body_node_message_of(const BodyNode *node);
uint32_t body_node_number(const BodyNode *message, int i);
/* The value of the member or entry `name`, the last one of it as a JSON parse takes it, or NULL. Borrowed. */
const BodyNode *body_node_get(const BodyNode *node, const char *name);
/* The text of a string leaf the page's own bytes determine, or NULL where an unknown stands in it. Borrowed. */
const char *body_node_known(const BodyNode *node);

/* What a form control states about the value it holds (HTML §4.10.5.3 Common input element attributes), each absent where
   NULL, negative or false. Borrowed for the call. */
typedef struct {
    const char *input_type, *pattern;
    long min_length, max_length;
    bool required;
    const char *const *option_values, *const *option_labels;   /* `options` of each, for a select */
    int options;
} BodyControl;
void body_node_control(BodyNode *leaf, const BodyControl *control);

/* `child`, taken, added to an array; under `name`, a String or an unknown, to an object; and with a form entry's own
   facts to a list of fields, `filename` and `content_type` NULL where the entry has none. */
void body_node_push(BodyNode *array, BodyNode *child);
void body_node_member(JSContext *ctx, BodyNode *object, JSValueConst name, BodyNode *child);
void body_node_field(JSContext *ctx, BodyNode *fields, JSValueConst name, BodyNode *child, bool submitter,
                     const char *filename, const char *content_type);

/* `child`, taken, added to a message as the record of field `number`, `wire` its type's word, which is static; and to a
   list of frames as the message under `flags`. */
void body_node_wire_field(BodyNode *message, uint32_t number, const char *wire, BodyNode *child);
void body_node_frame(BodyNode *frames, uint8_t flags, BodyNode *child);

/* Another sighting's body, borrowed, folded into the record's: a text a leaf does not hold yet joins its `others`, and a
   domain the two do not share is dropped, being no fact about every path. A body of another structure is left out.
   Answers whether `into` changed. */
bool body_node_merge(BodyNode *into, const BodyNode *from);

/* The `body` member's value. */
void body_node_json(JsonBuf *b, BodyEncoding encoding, const BodyNode *node);

#endif
