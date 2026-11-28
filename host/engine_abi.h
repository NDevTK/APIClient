/* The instance engine_abi.c routes qjs_abi.h's entries to. One per host process in this member. */
#ifndef APICLIENT_HOST_ENGINE_ABI_H
#define APICLIENT_HOST_ENGINE_ABI_H

#include "engine_instance.h"

void engine_abi_bind(EngineInstance *inst);
void engine_abi_unbind(void);

#endif
