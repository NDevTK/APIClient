/* The allocators a solver file may name (solver/reclaim.h): included last, it takes the C library's away from the rest
   of the file, so a new allocation of page-grown size chooses between the refusal edge and a reclaim_never_* that says
   it does not ask. free() stays: a release re-enters no sale. */
#ifndef ENGINE_HOST_SOLVER_RECLAIM_ONLY_H
#define ENGINE_HOST_SOLVER_RECLAIM_ONLY_H

#include <stdlib.h>
#include <string.h>

#include "solver/reclaim.h"

#pragma GCC poison malloc calloc realloc strdup strndup

#endif
