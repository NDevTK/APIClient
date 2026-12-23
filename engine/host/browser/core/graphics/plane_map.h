/* A map from one plane to another inside a 3D rendering context (css-transforms-2 §4.1.2 "3D Rendering Contexts"): a 4x4 matrix in
 * parts, so that what a flat plane is drawn by stands by itself. `m`, row by row, is core/graphics/raster_warp.h's 3x3 of x, y
 * and w; `z` is the row of a point's depth, by its x, y, depth and w; and `by_z` is the column of what its depth adds to x, y and
 * w. Of two points shown at one place, the one of the greater depth over w is the nearer. */
#ifndef ENGINE_HOST_BROWSER_CORE_GRAPHICS_PLANE_MAP_H
#define ENGINE_HOST_BROWSER_CORE_GRAPHICS_PLANE_MAP_H

#include <stdbool.h>

typedef struct { double m[9], z[4], by_z[3]; } PlaneMap;

/* The least difference of depth, in CSS pixels, that puts one plane before another. Nearer than that they are ordered as planes
   that coincide, by their painting order. */
#define PLANE_DEPTH_EPSILON 1e-4

/* The map of `inner` and then `outer`. */
PlaneMap plane_map_multiply(const PlaneMap *outer, const PlaneMap *inner);

/* css-transforms-2 §4.1.5 "Backface Visibility": whether the plane shows its back under `map`. A plane seen edge on shows neither. */
bool plane_map_faces_away(const PlaneMap *map);

/* The depth of the plane's point shown at (x, y), as out[0] x + out[1] y + out[2]. False where the plane is seen edge on. */
bool plane_map_depth(const PlaneMap *map, double out[3]);

#endif
