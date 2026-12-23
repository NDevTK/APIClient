/* See display_list_places.h. */
#include <limits.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/graphics/filter_surface.h"
#include "core/graphics/raster_warp.h"
#include "core/paint/display_list_places.h"

size_t display_sequence_marks(const DisplaySequence *seq)
{
    size_t n = 0;

    for (size_t i = 0; i < seq->piece_n; i++) n += seq->piece[i].to - seq->piece[i].from;
    return n;
}

const DisplayMark *display_sequence_next(DisplaySequenceWalk *w)
{
    for (; w->piece < w->seq->piece_n; w->piece++, w->at = 0) {
        const DisplayPiece *p = &w->seq->piece[w->piece];

        DCHECKF(p->list < w->seq->list_n && p->from <= p->to && p->to <= w->seq->list[p->list].dl->n,
                "piece %zu is marks %u to %u of list %u", w->piece, p->from, p->to, p->list);
        if (w->at == p->to - p->from) continue;
        w->list = p->list;
        w->dl = w->seq->list[p->list].dl;
        w->i = w->taken++;
        return &w->dl->v[p->from + w->at++];
    }
    return NULL;
}

double (*display_list_ref_scroll(const DisplayListRef *ref, const double (*scroll)[2]))[2]
{
    double (*own)[2];

    if (scroll == NULL) return NULL;
    own = malloc((ref->dl->scroller_n + 1) * sizeof *own);
    CHECK(own != NULL, "out of memory placing a display list");
    memcpy(own[0], scroll[0], sizeof own[0]);
    if (ref->dl->scroller_n > 0) memcpy(own + 1, scroll + ref->scroller_from + 1, ref->dl->scroller_n * sizeof *own);
    return own;
}

const PlaneMap *display_list_plane_map(const DisplayList *dl, const DisplayMark *m)
{
    return m->plane != 0 ? &dl->matrix[dl->place[m->plane - 1].matrix - 1].map : NULL;
}

const double *display_list_group_map(const DisplayList *dl, const DisplayMark *m)
{
    return m->plane != 0 ? display_list_plane_map(dl, m)->m : NULL;
}

bool display_list_shares_3d(const DisplayList *dl, const DisplayMark *m, const DisplayMark *around)
{
    return around != NULL && m->plane != 0 && m->clip == 0 && dl->place[m->plane - 1].in_3d && around->plane == dl->place[m->plane - 1].parent;
}

double display_matrix_even_scale(const double m[9])
{
    if (m[2] != 0.0 || m[5] != 0.0 || m[6] != 0.0 || m[7] != 0.0 || m[8] != 1.0) return 0.0;
    if (m[1] == 0.0 && m[3] == 0.0 && fabs(m[0]) == fabs(m[4])) return fabs(m[0]);
    if (m[0] == 0.0 && m[4] == 0.0 && fabs(m[1]) == fabs(m[3])) return fabs(m[1]);
    return 0.0;
}

/* The pixels ink of place `p` is drawn at for a CSS one, where that of `parent` is drawn at `outer`. */
static double dlp_scale(const DisplayList *dl, const DisplayPlace *p, double outer)
{
    return p->matrix == 0 ? outer : outer * display_matrix_even_scale(dl->matrix[p->matrix - 1].map.m);
}

/* How far its own scroll container, or its own rule where it is sticky or a thumb, has moved place `i` (an index) on axis
   `k`, in CSS pixels. `stuck` holds how far each sticky place before it, by number, is shifted inside its scroll container,
   and takes `i`'s. */
static double dlp_moved(const DisplayList *dl, size_t i, const double (*scroll)[2], double (*stuck)[2], int k)
{
    const DisplayPlace *p = &dl->place[i];
    const DisplaySticky *s;
    double base, own;

    if (scroll == NULL || p->matrix != 0) return 0.0;
    if (p->thumb != 0) {
        const DisplayThumb *t = &dl->thumb[p->thumb - 1];

        return t->vertical == (uint32_t)k ? -(scrollbar_thumb_offset(&t->rule, scroll[t->scroller][k]) / t->rule.ratio) - p->at[k]
                                        : 0.0;
    }
    if (p->sticky == 0) return scroll[p->scroller][k] - p->at[k];
    s = &dl->sticky[p->sticky - 1];
    base = s->outer[k] != 0 ? stuck[s->outer[k]][k] : 0.0;
    own = sticky_axis_shift(&s->axis[k], s->scroller[k] == DISPLAY_STICKY_UNMOVED ? 0.0 : scroll[s->scroller[k]][k], base);
    stuck[i + 1][k] = base + own;
    return -own - p->at[k];
}

bool display_list_draws_scroll(const DisplayList *dl, double s, const double (*scroll)[2])
{
    double *scale = malloc((dl->place_n + 1) * sizeof *scale), (*stuck)[2] = calloc(dl->place_n + 1, sizeof *stuck);
    bool draws = true;

    CHECK(scale != NULL && stuck != NULL, "out of memory placing a display list");
    scale[0] = s;
    for (size_t i = 0; i < dl->place_n && draws; i++) {
        const DisplayPlace *p = &dl->place[i];

        scale[i + 1] = dlp_scale(dl, p, scale[p->parent]);
        for (int k = 0; k < 2; k++) {
            const double moved = dlp_moved(dl, i, scroll, stuck, k), d = moved * scale[i + 1];

            if (moved == 0.0) continue;
            /* Between pixels the ink is another: its edges and its glyphs are placed on them. */
            draws = draws && !p->bound && d != 0.0 && d == rint(d) && fabs(d) < INT_MAX / 4;
        }
    }
    free(scale);
    free(stuck);
    return draws;
}

bool display_list_lays_beside(const DisplayList *dl, const double (*scroll)[2])
{
    double (*stuck)[2] = calloc(dl->place_n + 1, sizeof *stuck);
    bool planes = false, moved = false;

    CHECK(stuck != NULL, "out of memory placing a display list");
    for (size_t i = 0; i < dl->place_n; i++) {
        planes = planes || dl->place[i].matrix != 0;
        for (int k = 0; k < 2; k++) moved = dlp_moved(dl, i, scroll, stuck, k) != 0.0 || moved;
    }
    free(stuck);
    return !planes || !moved;
}

DisplayStand *display_list_stands(const DisplayList *dl, double s, const double (*scroll)[2])
{
    DisplayStand *stand = calloc(dl->place_n + 1, sizeof *stand);
    double (*stuck)[2] = calloc(dl->place_n + 1, sizeof *stuck);

    CHECK(stand != NULL && stuck != NULL, "out of memory placing a display list");
    stand[0].scale = s;
    for (size_t i = 0; i < dl->place_n; i++) {
        const DisplayPlace *p = &dl->place[i];
        const DisplayStand *in = &stand[p->parent];
        DisplayStand *at = &stand[i + 1];

        at->scale = dlp_scale(dl, p, in->scale);
        at->plane = p->matrix != 0 ? (uint32_t)i + 1 : in->plane;
        for (int k = 0; p->matrix == 0 && k < 2; k++) {
            const double moved = dlp_moved(dl, i, scroll, stuck, k);

            at->moved[k] = in->moved[k] + moved;
            at->shift[k] = in->shift[k] + (int)lround(moved * at->scale);
            at->page[k] = in->page[k] + (int)lround(p->at[k] * at->scale);
        }
        /* What a plane's ink is aligned to is its box's corner, which every scroll moves it by. */
        for (int k = 0; p->matrix != 0 && k < 2; k++) at->page[k] = -(int)lround(p->at[k] * at->scale);
    }
    free(stuck);
    return stand;
}

DisplayMover *display_list_movers(const DisplayList *dl)
{
    DisplayMover *v = calloc(dl->place_n + 1, sizeof *v);

    CHECK(v != NULL, "out of memory placing a display list");
    v[0].flat = true;
    for (size_t i = 0; i < dl->place_n; i++) {
        const DisplayPlace *p = &dl->place[i];
        DisplayMover *m = &v[i + 1];

        *m = v[p->parent];
        if (p->matrix != 0) {
            m->flat = false;
        } else if (p->thumb != 0) {
            const DisplayThumb *t = &dl->thumb[p->thumb - 1];

            if (t->scroller != 0) m->scroller = t->scroller;
            else if (t->vertical) {
                m->kind = m->kind == DISPLAY_MOVER_STILL && m->flat ? DISPLAY_MOVER_THUMB : DISPLAY_MOVER_REPAINTS;
                m->by = (uint32_t)i + 1;
                m->thumb = t->rule;
            }
        } else if (p->sticky != 0) {
            const DisplaySticky *s = &dl->sticky[p->sticky - 1];
            const StickyAxis *a = &s->axis[1];

            if (s->scroller[1] == 0 && (a->start > -HUGE_VAL || a->end < HUGE_VAL)) {
                m->kind = m->kind == DISPLAY_MOVER_SCROLLS && m->flat ? DISPLAY_MOVER_STICKS : DISPLAY_MOVER_REPAINTS;
                m->by = (uint32_t)i + 1;
                m->rule = *a;
            }
        } else if (p->scroller != 0) {
            m->scroller = p->scroller;
        } else {
            m->kind = m->kind == DISPLAY_MOVER_STILL && m->flat ? DISPLAY_MOVER_SCROLLS : DISPLAY_MOVER_REPAINTS;
        }
        if (p->bound && m->kind != DISPLAY_MOVER_STILL) m->kind = DISPLAY_MOVER_REPAINTS;
    }
    return v;
}

bool display_mover_moves_with(const DisplayMover *a, const DisplayMover *b)
{
    return a->kind == b->kind && ((a->kind != DISPLAY_MOVER_STICKS && a->kind != DISPLAY_MOVER_THUMB) || a->by == b->by);
}

/* Unites `r` into the box `b`, which is of none where `*any` is false. */
static void dlp_unite(double b[4], bool *any, const double r[4])
{
    DCHECKF(isfinite(r[0]) && isfinite(r[1]) && isfinite(r[2]) && isfinite(r[3]) && r[0] <= r[2] && r[1] <= r[3],
            "a visual rect (%g, %g)-(%g, %g) is not a finite box", r[0], r[1], r[2], r[3]);
    if (!(r[2] > r[0] && r[3] > r[1])) return;
    for (int k = 0; k < 4; k++) b[k] = !*any ? r[k] : k < 2 ? fmin(b[k], r[k]) : fmax(b[k], r[k]);
    *any = true;
}

/* The box `r` around where `map` shows `g`'s rectangle: whether it inks, with `*unbounded` where it has no box. */
static bool dlp_mapped(const DisplayGroupBounds *g, const double *map, double r[4], bool *unbounded)
{
    double back[9];

    *unbounded = g->unbounded;
    memcpy(r, g->rect, sizeof g->rect);
    if (!g->any || map == NULL) return g->any;
    /* A plane seen edge on shows nothing. */
    if (!raster_warp_invert(map, back)) return *unbounded = false;
    if (raster_warp_bounds(map, g->rect, r)) return true;
    *unbounded = true;
    return false;
}

DisplayGroupBounds *display_sequence_group_bounds(const DisplaySequence *seq, DisplayStand *const *stand)
{
    /* The open groups, innermost last: each one's mark, its place in the answer, the number of the one that is the outermost of its
       3D rendering context (0 for none, 1 for the first) and the map to what is around that. */
    struct { const DisplayMark *mark; const DisplayList *dl; uint32_t list; size_t at, context; PlaneMap map; } *open = NULL;
    DisplayGroupBounds *v = NULL;
    size_t n = 0, cap = 0, depth = 0, open_cap = 0;
    DisplaySequenceWalk w = { .seq = seq };

    for (const DisplayMark *m; (m = display_sequence_next(&w)) != NULL;) {
        const DisplayMark *in;
        const DisplayStand *from, *into;
        double r[4] = { 0 };
        uint32_t place = m->place;
        CssEnvSet env;
        bool unbounded = false, ink;

        if (m->kind == DISPLAY_MARK_GROUP_BEGIN) {
            if (n == cap) {
                cap = cap ? cap * 2 : 8;
                v = realloc(v, cap * sizeof *v);
                CHECK(v != NULL, "out of memory bounding a paint's groups");
            }
            if (depth == open_cap) {
                open_cap = open_cap ? open_cap * 2 : 8;
                open = realloc(open, open_cap * sizeof *open);
                CHECK(open != NULL, "out of memory bounding a paint's groups");
            }
            v[n] = (DisplayGroupBounds){ .any = false };
            open[depth].context = 0;
            if (m->plane != 0) open[depth].map = *display_list_plane_map(w.dl, m);
            if (depth > 0 && open[depth - 1].list == w.list && display_list_shares_3d(w.dl, m, open[depth - 1].mark)) {
                if (open[depth - 1].context == 0) {
                    open[depth - 1].context = depth;
                    v[open[depth - 1].at].context = true;
                }
                open[depth].context = open[depth - 1].context;
                open[depth].map = plane_map_multiply(&open[depth - 1].map, &open[depth].map);
            }
            open[depth].mark = m;
            open[depth].dl = w.dl;
            open[depth].list = w.list;
            open[depth++].at = n++;
            continue;
        }
        if (depth == 0) continue;
        if (m->kind == DISPLAY_MARK_GROUP_END) {
            DisplayGroupBounds *g = &v[open[--depth].at];

            DCHECKF(open[depth].list == w.list, "display mark %zu closes a group another list opened", w.i);
            m = open[depth].mark;
            /* A filtered group's image reaches past its marks, and its bounds are the image's. */
            if (m->effect_n > 0 && g->any) {
                const double out = filter_surface_outset(w.dl->effect + m->effect, m->effect_n);

                for (int k = 0; k < 4; k++) g->rect[k] += k < 2 ? -out : out;
            }
            ink = dlp_mapped(g, m->plane != 0 ? open[depth].map.m : NULL, r, &unbounded);
            if (open[depth].context != 0) {
                DisplayGroupBounds *c = &v[open[open[depth].context - 1].at];

                if (ink) dlp_unite(c->shown, &c->shown_any, r);
                c->shown_unbounded = c->shown_unbounded || unbounded;
                if (c != g) continue;
                memcpy(r, c->shown, sizeof r);
                ink = c->shown_any;
                unbounded = c->shown_unbounded;
            }
            if (depth == 0) continue;
            place = m->place;
        } else {
            ink = display_mark_visual_rect(m, r, &env, &unbounded);
        }
        in = open[depth - 1].mark;
        from = &stand[w.list][place];
        into = &stand[open[depth - 1].list][in->plane != 0 ? in->plane : in->place];
        DCHECKF(open[depth - 1].list != w.list ? (from->plane == 0) == (into->plane == 0) : from->plane == into->plane,
                "display mark %zu is on plane %u in a group whose marks are on %u", w.i, from->plane, into->plane);
        for (int k = 0; ink && k < 4; k++) r[k] += into->moved[k & 1] - from->moved[k & 1];
        if (ink) dlp_unite(v[open[depth - 1].at].rect, &v[open[depth - 1].at].any, r);
        v[open[depth - 1].at].unbounded = v[open[depth - 1].at].unbounded || unbounded;
    }
    DCHECKF(depth == 0, "%zu groups of a list that is drawn are still open", depth);
    free(open);
    return v;
}
