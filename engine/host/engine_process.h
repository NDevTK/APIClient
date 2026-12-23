/* The native engine program as an engine process of the native host (engine_process.c). */
#ifndef APICLIENT_ENGINE_PROCESS_H
#define APICLIENT_ENGINE_PROCESS_H

/* The switch the zone starts the native program with (host/engine/src/engine_process.rs's SWITCH). */
#define ENGINE_PROCESS_SWITCH "--type=engine"
#define ENGINE_PROCESS_CHROME_SWITCH "--type=chrome"   /* an instance of the window's own documents */

#if !defined(__EMSCRIPTEN__)
/* Serves the zone's calls on the channel at descriptor 3 until its teardown or its end of stream, and answers the
   program's exit status. Called from main before any of the fixture's state exists: the instance it serves is the
   process's one agent. */
int engine_process_main(void);
#endif

#endif
