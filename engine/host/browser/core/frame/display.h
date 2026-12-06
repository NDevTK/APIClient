/* The output device and the client window a document is presented in, as the environment record states them
 * (solver/env_record.h): the person's display when a window presents the instance, which the zone states before
 * qjs_init, and otherwise the modelled display the record draws, as it draws the wall clock. Every length is in
 * CSS pixels. Each read below is a read of its environment API by the running flow's path (or, with no flow
 * running, by the host on every path's behalf), so the value enters the recipe of every flow that observed it. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_DISPLAY_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_DISPLAY_H

#include <stdint.h>

/* A rectangle with its origin at the top left, x and y growing rightwards and downwards (CSSOM View §2.3
   Web-exposed screen information's convention). */
typedef struct {
    double x, y, width, height;
} DisplayRect;

/* The top-level traversable's viewport size (`viewport-size`, `width,height`) at reading `call` (env_record.h; the
   traversable's WindowProxy record names the reading its documents see): the origin is (0, 0). */
DisplayRect display_viewport(uint32_t call);
/* CSSOM View §4's device pixel ratio of the output device (`device-scale-factor`). */
double display_device_scale_factor(void);
/* The client window's rectangle in the screen's coordinates (`window-rect`, `x,y,width,height`) at reading `call`,
   as display_viewport's. */
DisplayRect display_window(uint32_t call);
/* The output device's area (`screen-rect`) and its available area (`screen-available-rect`), in one coordinate
   space with the window's. */
DisplayRect display_screen(void);
DisplayRect display_screen_available(void);
/* The output device's colour depth in bits per pixel, alpha excluded (`screen-depth`). */
int display_screen_depth(void);

/* The environment record's rows for the six APIs above: each value's form (NULL when `v` has it, else why
   not) and the modelled display's draw (an owned string, for an instance no window presents). */
const char *display_size_form(const char *v);
const char *display_rect_form(const char *v);
const char *display_scale_form(const char *v);
const char *display_depth_form(const char *v);
char *display_draw_viewport_size(void);
char *display_draw_device_scale_factor(void);
char *display_draw_window_rect(void);
char *display_draw_screen_rect(void);
char *display_draw_screen_available_rect(void);
char *display_draw_screen_depth(void);

#endif
