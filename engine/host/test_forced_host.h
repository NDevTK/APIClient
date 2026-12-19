/* The host's seam for a document's own host behaviour: the hooks a fixture/<doc>.c registers with TF_HOST, which
   test_forced.c's host asks at fixed points of a run, and the host facts those hooks read. Only the fixture files
   that register hooks include it, so a change to one document's host behaviour recompiles that document's file
   rather than every document's rows. */
#ifndef ENGINE_HOST_TEST_FORCED_HOST_H
#define ENGINE_HOST_TEST_FORCED_HOST_H

#include "quickjs.h"

/* One document's host hooks. A field left NULL is a point the document does not act at. A process runs one
   document, and the host asks only the hooks whose `doc` names it. */
typedef struct TfHost {
    const char *doc;                    /* the TF_DOCS member these hooks serve */
    void (*begin)(void);                /* once, after the park hook is installed and before the engine runs */
    void (*consult)(JSContext *ctx);    /* each consultation of the park hook that answers the document's
                                           statements, before its sampling gate; `ctx` is the fixture's realm */
} TfHost;

/* Enters `h` into the table the host walks. Called before main, by the constructor TF_HOST defines. */
void tf_host_register(const TfHost *h);
/* Registers a document's host hooks from the file that defines them. */
#define TF_HOST(name, ...)                                                                                \
    static const TfHost tf_host_##name = { __VA_ARGS__ };                                                 \
    __attribute__((constructor)) static void tf_host_register_##name(void) { tf_host_register(&tf_host_##name); }

/* Whether this run's session is the exploring one (neither a park, a resume nor a whole run of HTML_COLD). */
int tf_exploring(void);
/* The result document flattened for a fixture's string reads, owned by the caller; NULL when the composition at
   rest was refused. */
char *tf_result_text(JSContext *ctx);

/* The grants each of this host's answers states its sends relied on: two lines, so the grants text's join and
   order cross every seam an `R` recipe entry and a park's 'R' record carry it through. */
#define TF_REPLY_GRANTS "https://cdn.x.test actor=tool method=GET\nhttps://x.test actor=tool method=GET"

#endif /* ENGINE_HOST_TEST_FORCED_HOST_H */
