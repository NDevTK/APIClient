/* The reach recorder's entry, which the fixture's main calls for a document run (reach_recorder.c). */
#ifndef ENGINE_HOST_REACH_RECORDER_H
#define ENGINE_HOST_REACH_RECORDER_H

/* Whether this translation unit belongs to the reach program (engine/build.mjs's `native reach`): the build
   compiles that program's sources, and no other program's, with SanitizerCoverage and links reach_recorder.c into
   it alone, so clang's coverage feature test answers the question. */
#if defined(__has_feature)
#if __has_feature(coverage_sanitizer)
#define REACH_RECORDED 1
#endif
#endif
#ifndef REACH_RECORDED
#define REACH_RECORDED 0
#endif

/* Writes the row of this run of the fixture document `doc`, a TF_DOCS name, into the reach store this program
   was built with: <store>/rows/<doc>@<build ID>.reach, replacing that name atomically, so the file holds every
   flag the process sets from here on however it ends. A program built with no store records nothing. Call once,
   before the document's first flow runs. */
void reach_record_document(const char *doc);

#endif
