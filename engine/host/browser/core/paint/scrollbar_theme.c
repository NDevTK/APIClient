/* See scrollbar_theme.h. */
#include <math.h>
#include <string.h>

#include "check.h"
#include "core/paint/scrollbar_theme.h"

/* native_theme_fluent.h's kScrollbarThickness and kScrollbarButtonSideLength, GetVerticalScrollbarThumbSize and GetArrowRect's
   side. */
enum { ST_THICKNESS = 15, ST_BUTTON = 18, ST_THUMB_THICKNESS = 9, ST_THUMB_MINIMUM = 17, ST_ARROW = 9 };

/* ScrollbarTheme::Proportion. */
static float st_proportion(bool thin) { return thin ? 2.0f / 3.0f : 1.0f; }

/* base::ClampRound of a theme's length. */
static int st_scaled(int length, double ratio, bool thin)
{
    return (int)lroundf((float)length * st_proportion(thin) * (float)ratio);
}

int scrollbar_theme_thickness(double ratio, bool thin) { return st_scaled(ST_THICKNESS, ratio, thin); }

int scrollbar_thumb_offset(const ScrollbarThumb *t, double scroll)
{
    float pos;

    DCHECKF(t->ratio > 0.0 && t->range > 0.0 && t->travel >= 0.0 && isfinite(t->start),
            "a thumb of (%g, %g, %g, %g) moves nowhere",
            t->ratio, t->start, t->range, t->travel);
    /* ScrollbarTheme::ThumbPosition. */
    pos = (float)(fmin(fmax(scroll * t->ratio - t->start, 0.0), t->range) * t->travel / t->range);
    return pos > 0.0f && pos < 1.0f ? 1 : (int)pos;
}

int scrollbar_theme_minimum_thumb(double ratio, bool thin)
{
    return (int)((float)ST_THUMB_MINIMUM * st_proportion(thin) * (float)ratio);
}

/* cc::ScrollUtils::CalculateScrollbarThumbLength. */
int scrollbar_theme_thumb_length(int track, int visible, int total, int minimum)
{
    int length = total > 0 ? (int)lroundf((float)visible / (float)total * (float)track) : 0;

    if (length < minimum) length = minimum;
    return length > track ? track : length;
}

ScrollbarParts scrollbar_theme_parts(int length, double ratio, bool thin, int visible, int total)
{
    ScrollbarParts p;

    memset(&p, 0, sizeof p);
    DCHECKF(length >= 0 && visible >= 0 && total >= 0, "a bar %d long over %d pixels of %d", length, visible, total);
    p.length = length;
    p.thickness = scrollbar_theme_thickness(ratio, thin);
    p.before = st_scaled(ST_BUTTON, ratio, thin);
    if (length < 2 * p.before) p.before = length / 2;
    p.track_at = p.after = p.before;
    p.track = length - 2 * p.before;
    if (total > visible)
        p.thumb = scrollbar_theme_thumb_length(p.track, visible, total, scrollbar_theme_minimum_thumb(ratio, thin));
    p.thumb_thickness = st_scaled(ST_THUMB_THICKNESS, ratio, thin);
    p.thumb_thickness -= (p.thickness - p.thumb_thickness) % 2;
    return p;
}

void scrollbar_theme_arrow(int across, int along, bool forward, ScrollbarArrow *out)
{
    const int small = across < along ? across : along, large = across < along ? along : across;
    const float scale = (float)large / (float)ST_BUTTON;
    int side = (int)ceilf((float)ST_ARROW * scale), height;
    double left, top;

    memset(out, 0, sizeof *out);
    side += (small - side) % 2;
    if (side > small) side = small;
    if (side <= 0) return;
    /* GetArrowRect's square in the middle of the button, a pixel towards the bar's end it is at; measured from the edge the arrow
       points at, so the arrow at either end is the same one. */
    left = floor((across - side) / 2.0);
    top = floor((along - side) / 2.0) - lroundf(scale);
    if (forward) top = along - (floor((along - side) / 2.0) + lroundf(scale)) - side;
    height = side / 2 + 1;
    /* The triangle's point and its base are `height` apart, the base at the square's far side less half of that. */
    {
        const double base = top + side - height / 2 + 1, point = base - height;

        out->first = (int)floor(point);
        for (int y = out->first; y < (int)ceil(base) && out->rows < SCROLLBAR_ARROW_ROWS; y++) {
            const double half = (y + 0.5 - point) / height * side / 2.0, middle = left + side / 2.0;
            const int x0 = (int)ceil(middle - half - 0.5), x1 = (int)floor(middle + half - 0.5) + 1;

            out->at[out->rows][0] = x0;
            out->at[out->rows++][1] = x1 > x0 ? x1 - x0 : 0;
        }
    }
}

/* kColorWebNativeControlScrollbarTrack, its button and corner twins, and the thumb's and the arrows' colour, which has a
   contrast of 1.8 with it. */
uint32_t scrollbar_theme_track_color(bool dark) { return dark ? 0x2c2c2c : 0xfcfcfc; }
uint32_t scrollbar_theme_thumb_color(bool dark, bool active)
{
    return active ? (dark ? 0xd1d1d1 : 0x636363) : dark ? 0x9f9f9f : 0x8b8b8b;
}

/* color_utils::GetRelativeLuminance. */
static double st_luminance(uint32_t rgb)
{
    static const double WEIGHT[3] = { 0.2126, 0.7152, 0.0722 };
    double sum = 0.0;

    for (int k = 0; k < 3; k++) {
        const double c = (rgb >> (16 - 8 * k) & 0xff) / 255.0;

        sum += WEIGHT[k] * (c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4));
    }
    return sum;
}

static double st_contrast(uint32_t a, uint32_t b)
{
    const double x = st_luminance(a) + 0.05, y = st_luminance(b) + 0.05;

    return x > y ? x / y : y / x;
}

/* color_utils::BlendForMinContrast towards GetColorWithMaxContrast: the least 255th of white or of kGoogleGrey900, whichever
   `ground` is further from, that `color` needs to have a contrast of `least` with it. */
static uint32_t st_blend_for_min_contrast(uint32_t color, uint32_t ground, double least)
{
    const uint32_t target = st_luminance(ground) < 0.211692036 ? 0xffffff : 0x202124;
    uint32_t best = target;

    if (st_contrast(color, ground) >= least) return color;
    for (int low = 0, high = 256; low < high;) {
        const int alpha = (low + high) / 2;
        uint32_t mixed = 0;

        for (int k = 16; k >= 0; k -= 8)
            mixed |= (uint32_t)floor(((target >> k & 0xff) * alpha + (color >> k & 0xff) * (255 - alpha)) / 255.0 + 0.5) << k;
        if (st_contrast(mixed, ground) >= least) {
            best = mixed;
            high = alpha;
        } else {
            low = alpha + 1;
        }
    }
    return best;
}

/* NativeThemeBase::GetContrastingColorForScrollbarPart with NativeThemeFluent's ratio, and kMinimumVisibleContrastRatio. */
uint32_t scrollbar_theme_contrasting_color(uint32_t thumb, uint32_t track)
{
    return st_blend_for_min_contrast(st_blend_for_min_contrast(thumb, thumb, 1.8), track, 3.0);
}
