/* css-grid-1 §7.1 "The Explicit Grid"'s tracks on one axis of a grid container: the computed track list
 * (core/css/css_grid_track_list.h) with its `<auto-repeat>` expanded by §7.2.3.2 "Repeat-to-fill: auto-fill and
 * auto-fit repetitions"' count, which reads the container's size. core/layout/grid_placement.h sizes the
 * explicit grid from it and core/layout/grid_track.h sizes its tracks, so the two see one count. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_EXPLICIT_TRACKS_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_GRID_EXPLICIT_TRACKS_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_grid_track_list.h"

/* A named grid area on one axis, by its first and last line. `name` is owned by its list. */
typedef struct { char *name; size_t start, end; } GridNamedSpan;

/* `list` holds every explicit track, its `auto_n` 0. The repeated tracks are `[repeat_lo, repeat_hi)`, an empty
   range for a list without an `<auto-repeat>`; `auto_fit` is `auto-fit`, whose empty repeated tracks the track
   sizing collapses after placement. A subgrid's (core/layout/grid_subgrid.h), where `subgrid`, are the tracks of its parent that
   it spans, whose names it has beside its own, and `areas` the named areas of its parents that overlap it, cut to it. Owned,
   released by `grid_explicit_tracks_free`. */
typedef struct {
    CssGridTrackList list;
    size_t           repeat_lo, repeat_hi;
    bool             auto_fit, subgrid;
    GridNamedSpan   *areas;
    size_t           nareas;
} GridExplicitTracks;

/* The sizing functions of track `t` of an axis whose track list `ex` sizes its first tracks, past which css-grid-1 §7.6's
   `autos` (`grid-auto-columns` or `grid-auto-rows`) sizes it: "If multiple track sizes are given, the pattern is repeated as
   necessary to find the size of the affected tracks. The first track after the last explicitly-sized track receives the first
   specified size, and so on forwards". Placement adds no track before the explicit grid (core/layout/grid_placement.h), so the
   backward half of that sentence has no track to size. */
const CssGridTrackSize *grid_track_size_at(const GridExplicitTracks *ex, const CssGridTrackList *autos, size_t t);

/* The explicit tracks of `container`'s columns (`vertical` false) or rows. `intrinsic` is a run sizing the
   container under a min-/max-content constraint, in which a size that depends on its containing block is
   indefinite. False, with `out` empty, for a `none` list. */
bool grid_explicit_tracks(lxb_dom_element_t *container, bool vertical, bool intrinsic, GridExplicitTracks *out);
void grid_explicit_tracks_free(GridExplicitTracks *t);

/* Whether `container`'s block size is indefinite while its rows are sized: its height behaves as auto and is neither
   css-sizing-4 §4.2's ratio-dependent one, which its width makes definite, nor one its container gives it
   (used_value.h's `used_value_height_is_container_sized`). */
bool grid_explicit_tracks_height_is_indefinite(lxb_dom_element_t *container);

#endif
