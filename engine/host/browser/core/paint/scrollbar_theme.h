/* What a platform's classic scroll bars look like and how they are divided: Blink's ScrollbarThemeFluent over Chromium's
 * ui::NativeThemeFluent, both at 159.0.8154.112, which desktop Linux and Windows show. This is the one place a platform's looks
 * and sizes are stated; layout takes the thickness from it, the painter the parts, and a person's press the part it is on.
 * Lengths are whole device pixels at `ratio` of them to a CSS one.
 * Named residual. Not covered: macOS, whose overlay bars take no room, and Windows' arrows, which are glyphs of Segoe Fluent
 * Icons; and the smaller arrow while it is pressed. Next diff builds: a theme for each platform chosen by the host, and the
 * arrow's size by the part that is held. Absence shows as: a page on macOS 15px narrower than Chrome's. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_SCROLLBAR_THEME_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_SCROLLBAR_THEME_H

#include <stdbool.h>
#include <stdint.h>

/* Where on a bar a point is: Blink's ScrollbarPart. SCROLLBAR_PART_BAR is on it and on none of its parts. */
typedef enum {
    SCROLLBAR_PART_NONE = 0, SCROLLBAR_PART_BACK_BUTTON_START, SCROLLBAR_PART_FORWARD_BUTTON_START,
    SCROLLBAR_PART_BACK_BUTTON_END, SCROLLBAR_PART_FORWARD_BUTTON_END, SCROLLBAR_PART_BACK_TRACK, SCROLLBAR_PART_FORWARD_TRACK,
    SCROLLBAR_PART_THUMB, SCROLLBAR_PART_BAR
} ScrollbarPart;

/* The thickness of a bar, or of a `scrollbar-width: thin` one. */
int scrollbar_theme_thickness(double ratio, bool thin);

/* Where a thumb is along its track: the bar's own scroll position, `start` pixels where the thumb is at the track's
   beginning, moves it over `travel` pixels while the box scrolls `range`. */
typedef struct { double ratio, start, range, travel; } ScrollbarThumb;
/* How far the thumb is from its track's beginning at `scroll`, a scroll position in CSS pixels; in device pixels. */
int scrollbar_thumb_offset(const ScrollbarThumb *t, double scroll);

/* A bar `length` long, over a box that shows `visible` pixels of `total`: a button `before` long at its beginning and one `after`
   at its end, the track of `track` from `track_at` between them (none where the buttons leave no room), and the thumb, `thumb`
   long and `thumb_thickness` across in the middle of the bar; none where nothing is out of view or the track is too short. */
typedef struct { int length, thickness, before, after, track_at, track, thumb, thumb_thickness; } ScrollbarParts;
ScrollbarParts scrollbar_theme_parts(int length, double ratio, bool thin, int visible, int total);
/* The thumb's length on a track of `track`, no less than `minimum`, which is the theme's for its own, and no more than the
   track. */
int scrollbar_theme_thumb_length(int track, int visible, int total, int minimum);
int scrollbar_theme_minimum_thumb(double ratio, bool thin);

/* The arrow on a button `across` by `along` pixels: NativeThemeBase::PathForArrow drawn without smoothing, whose lines are
   `rows` pixels, the k-th of `at[k][1]` pixels from `at[k][0]`, `first` from the button's edge towards the arrow's point.
   `forward` is the arrow at the bar's end. Both are measured along and across the bar, so one serves the four directions. */
#define SCROLLBAR_ARROW_ROWS 64
typedef struct { int first, rows, at[SCROLLBAR_ARROW_ROWS][2]; } ScrollbarArrow;
void scrollbar_theme_arrow(int across, int along, bool forward, ScrollbarArrow *out);

/* The colours, 0xRRGGBB, of the track, the buttons and the corner between two bars, and of the thumb and the arrows, resting and
   `active`, which one under the pointer or held is. */
uint32_t scrollbar_theme_track_color(bool dark);
uint32_t scrollbar_theme_thumb_color(bool dark, bool active);
/* The active one of a page's own thumb colour, over its own track's. */
uint32_t scrollbar_theme_contrasting_color(uint32_t thumb, uint32_t track);

#endif
