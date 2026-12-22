/* A request body as the structure the page composed it from: the `body` member of an endpoint record
   (solver/endpoint.h), `{"encoding":…,"value":NODE}`, where NODE is one of
     {"type":"object","members":[{"name","value":NODE},…]}, in the order sent
     {"type":"array","items":[NODE,…]}
     {"type":"fields","fields":[{"name","value":NODE,"submitter":true?,"filename"?,"contentType"?},…]}, a form's
       entries in the order encoded, a repeated name standing once per entry
     a leaf {"type":"string"|"number"|"boolean"|"null"|"file"|"unknown","spans":[…],"domain"?,"others":[text,…]?}.
   A leaf's spans are its text in order: the page's own bytes as {"text"}, and an unknown's as {"text"?,"root",
   "attackerSource"}, whose text is its example and is absent where it has none. A name that is no one determined string
   takes `nameSpans` beside `name`, its display spelling. `domain` states what the composing path proved of the leaf's
   unknown (the keys `params` uses) and a form control's own constraints; `others` the texts other sightings sent.
   One producer builds the tree, for a form's entry list or a JSON value; one record holds it. */
#ifndef ENGINE_HOST_SOLVER_BODY_NODE_H
#define ENGINE_HOST_SOLVER_BODY_NODE_H

#include <stdbool.h>
#include <stddef.h>

#include "quickjs.h"
#include "core/json_buf.h"

typedef enum {
    BODY_ENCODING_UNSTATED,   /* no structure is stated */
    BODY_ENCODING_JSON, BODY_ENCODING_FORM, BODY_ENCODING_MULTIPART, BODY_ENCODING_TEXT, BODY_ENCODING_BYTES
} BodyEncoding;

typedef struct BodyNode BodyNode;

/* An empty container. Every tree is one reference, which body_node_free gives back and body_node_ref adds to. */
BodyNode *body_node_object(void);
BodyNode *body_node_array(void);
BodyNode *body_node_fields(void);
BodyNode *body_node_ref(BodyNode *node);
void body_node_free(BodyNode *node);

/* A leaf over the primitive `v`, or over an unknown. Reads the running flow's constraint for its domain. */
BodyNode *body_node_leaf(JSContext *ctx, JSValueConst v);
/* A leaf for a file, whose bytes the record does not hold. */
BodyNode *body_node_file(void);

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

/* Another sighting's body, borrowed, folded into the record's: a text a leaf does not hold yet joins its `others`, and a
   domain the two do not share is dropped, being no fact about every path. A body of another structure is left out.
   Answers whether `into` changed. */
bool body_node_merge(BodyNode *into, const BodyNode *from);

/* The `body` member's value. */
void body_node_json(JsonBuf *b, BodyEncoding encoding, const BodyNode *node);

#endif
