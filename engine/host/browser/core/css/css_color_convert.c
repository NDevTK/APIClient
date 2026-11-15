/* CSS COLOUR CONVERSION — CSS Color 4 §11's algorithm with §19's own numbers. See css_color_convert.h.
 *
 * EVERY CONSTANT BELOW IS TRANSCRIBED FROM §19 "Sample code for Color Conversions", in the form the spec
 * prints it: the white points as the quotients of their four-figure CIE x,y chromaticities, the sRGB, P3, A98
 * and Rec.2020 matrices as the exact rational fractions, and the Bradford, ProPhoto and Oklab matrices as the
 * 16- and 17-figure decimals the spec carries (those have no rational form). They are written that way ON
 * PURPOSE — a decimal rounded down from a fraction is a transcription error nothing can catch, while
 * `506752 / 1228815` either matches the spec or does not. */
#include <math.h>
#include <stdbool.h>
#include <stddef.h>

#include "check.h"
#include "core/css/css_color_convert.h"

/* §19's `multiplyMatrices(M, v)`: row i of the result is the dot product of row i of M with v. (The spec's
   prose calls its matrices column-major; its own code indexes them M[row][column], and the arithmetic below is
   what reproduces its published results — D65 white, XYZ (0.9505, 1, 1.089), comes back as linear sRGB 1 1 1.) */
static void css_mat3_mul(const double m[3][3], const double v[3], double out[3])
{
    int i;

    for (i = 0; i < 3; i++)
        out[i] = m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2];
}

/* §19: "standard white points, defined by 4-figure CIE x,y chromaticities". Only D50 appears here — it is the
   white Lab is defined against, while every matrix below already has its own white baked in. */
static const double CSS_D50[3] = {
    0.3457 / 0.3585, 1.00000, (1.0 - 0.3457 - 0.3585) / 0.3585
};

/* §19's D50_to_D65 and D65_to_D50: "Bradford chromatic adaptation". Each matrix is the composition of three
   operations — XYZ into the retinal cone domain, a per-component scale from one reference white to the other,
   and back to XYZ — which is why each is a single matrix here and not three. The two are NOT each other's
   exact inverse in these printed decimals; each is transcribed from the spec rather than derived from the
   other, so a round trip through both moves a component by the two transcriptions' own round-off. */
static const double CSS_BRADFORD_D50_TO_D65[3][3] = {
    {  0.955473421488075,    -0.02309845494876471,   0.06325924320057072  },
    { -0.0283697093338637,    1.0099953980813041,    0.021041441191917323 },
    {  0.012314014864481998, -0.020507649298898964,  1.330365926242124    }
};

static const double CSS_BRADFORD_D65_TO_D50[3][3] = {
    {  1.0479297925449969,    0.022946870601609652, -0.05019226628920524  },
    {  0.02962780877005599,   0.9904344267538799,   -0.017073799063418826 },
    { -0.009243040646204504,  0.015055191490298152,  0.7518742814281371   }
};

/* ---- §10's TRANSFER FUNCTIONS ---------------------------------------------------------------------------- */

/* §19's gam_sRGB and lin_sRGB, over the EXTENDED range: "For negative values, linear portion extends on
   reflection of axis, then uses reflected pow below that". The reflection is what makes an out-of-gamut
   component a real number rather than a NaN from a fractional power of a negative base, and it is the whole
   reason this component does not have to clip. §19's lin_P3 and gam_P3 are these two functions — "same as
   sRGB" — which is why display-p3 names them below rather than declaring a second pair. */
static double css_gam_srgb(double v)
{
    double sign = v < 0.0 ? -1.0 : 1.0;
    double abs_v = fabs(v);

    if (abs_v > 0.0031308)
        return sign * (1.055 * pow(abs_v, 1.0 / 2.4) - 0.055);
    return 12.92 * v;
}

static double css_lin_srgb(double v)
{
    double sign = v < 0.0 ? -1.0 : 1.0;
    double abs_v = fabs(v);

    if (abs_v <= 0.04045)
        return v / 12.92;
    return sign * pow((abs_v + 0.055) / 1.055, 2.4);
}

/* §19's gam_a98rgb and lin_a98rgb: a pure power curve, "close to but not exactly 1/2.2" — §10.6 states the
   exponent as the fraction 256/563, and its inverse is 563/256. Negative values are accepted by reflection. */
static double css_gam_a98(double v)
{
    double sign = v < 0.0 ? -1.0 : 1.0;

    return sign * pow(fabs(v), 256.0 / 563.0);
}

static double css_lin_a98(double v)
{
    double sign = v < 0.0 ? -1.0 : 1.0;

    return sign * pow(fabs(v), 563.0 / 256.0);
}

/* §19's gam_ProPhoto and lin_ProPhoto: gamma 1.8 with a small linear portion near black, whose two ends meet at
   different thresholds because one is stated in gamma-encoded units (Et = 1/512) and the other in linear ones
   (Et2 = 16/512 = 16 × Et). */
static double css_gam_prophoto(double v)
{
    const double et = 1.0 / 512.0;
    double sign = v < 0.0 ? -1.0 : 1.0;
    double abs_v = fabs(v);

    if (abs_v >= et)
        return sign * pow(abs_v, 1.0 / 1.8);
    return 16.0 * v;
}

static double css_lin_prophoto(double v)
{
    const double et2 = 16.0 / 512.0;
    double sign = v < 0.0 ? -1.0 : 1.0;
    double abs_v = fabs(v);

    if (abs_v <= et2)
        return v / 16.0;
    return sign * pow(abs_v, 1.8);
}

/* §19's gam_2020 and lin_2020: "Reference electro-optical transfer function from Rec. ITU-R BT.1886 Annex 1
   with b (black lift) = 0 and a (user gain) = 1, defined over the extended range, not clamped" — which with
   those two parameters is a pure gamma 2.4 curve, reflected for negative values. */
static double css_gam_2020(double v)
{
    double sign = v < 0.0 ? -1.0 : 1.0;

    return sign * pow(fabs(v), 1.0 / 2.4);
}

static double css_lin_2020(double v)
{
    double sign = v < 0.0 ? -1.0 : 1.0;

    return sign * pow(fabs(v), 2.4);
}

/* ---- §19's RGB-to-XYZ MATRIX PAIRS, one per predefined RGB space -------------------------------------------
 *
 * Each pair is relative to its OWN space's white point: D65 for sRGB, display-p3, a98-rgb and rec2020, and D50
 * for prophoto-rgb, which is why the table below carries a `d50` flag rather than folding an adaptation into
 * one of these matrices. */

static const double CSS_LIN_SRGB_TO_XYZ[3][3] = {
    { 506752.0 / 1228815.0,  87881.0 / 245763.0,   12673.0 /   70218.0 },
    {  87098.0 /  409605.0, 175762.0 / 245763.0,   12673.0 /  175545.0 },
    {   7918.0 /  409605.0,  87881.0 / 737289.0, 1001167.0 / 1053270.0 }
};

static const double CSS_XYZ_TO_LIN_SRGB[3][3] = {
    {   12831.0 /   3959.0,    -329.0 /    214.0, -1974.0 /   3959.0 },
    { -851781.0 / 878810.0, 1648619.0 / 878810.0, 36519.0 / 878810.0 },
    {     705.0 /  12673.0,   -2585.0 /  12673.0,   705.0 /    667.0 }
};

static const double CSS_LIN_P3_TO_XYZ[3][3] = {
    { 608311.0 / 1250200.0, 189793.0 / 714400.0,  198249.0 / 1000160.0 },
    {  35783.0 /  156275.0, 247089.0 / 357200.0,  198249.0 / 2500400.0 },
    {      0.0 /       1.0,  32229.0 / 714400.0, 5220557.0 / 5000800.0 }
};

static const double CSS_XYZ_TO_LIN_P3[3][3] = {
    { 446124.0 / 178915.0, -333277.0 / 357830.0, -72051.0 / 178915.0 },
    { -14852.0 /  17905.0,    63121.0 / 35810.0,    423.0 /  17905.0 },
    {  11844.0 / 330415.0,  -50337.0 / 660830.0, 316169.0 / 330415.0 }
};

static const double CSS_LIN_A98_TO_XYZ[3][3] = {
    { 573536.0 /  994567.0,  263643.0 / 1420810.0,  187206.0 /  994567.0 },
    { 591459.0 / 1989134.0, 6239551.0 / 9945670.0,  374412.0 / 4972835.0 },
    {  53769.0 / 1989134.0,  351524.0 / 4972835.0, 4929758.0 / 4972835.0 }
};

static const double CSS_XYZ_TO_LIN_A98[3][3] = {
    { 1829569.0 /  896150.0, -506331.0 /  896150.0, -308931.0 /  896150.0 },
    { -851781.0 /  878810.0, 1648619.0 /  878810.0,   36519.0 /  878810.0 },
    {   16779.0 / 1248040.0, -147721.0 / 1248040.0, 1266979.0 / 1248040.0 }
};

/* §19: "matrix cannot be expressed in rational form, but is calculated to 64 bit accuracy". D50-relative. */
static const double CSS_LIN_PROPHOTO_TO_XYZ_D50[3][3] = {
    { 0.79776664490064230, 0.13518129740053308, 0.03134773412839220 },
    { 0.28807482881940130, 0.71183523424187300, 0.00008993693872564 },
    { 0.00000000000000000, 0.00000000000000000, 0.82510460251046020 }
};

static const double CSS_XYZ_D50_TO_LIN_PROPHOTO[3][3] = {
    {  1.34578688164715830, -0.25557208737979464, -0.05110186497554526 },
    { -0.54463070512490190,  1.50824774284514680,  0.02052744743642139 },
    {  0.00000000000000000,  0.00000000000000000,  1.21196754563894520 }
};

/* §19's lin_2020_to_XYZ notes of its own leading zero: "0 is actually calculated as 4.994106574466076e-17". */
static const double CSS_LIN_2020_TO_XYZ[3][3] = {
    { 63426534.0 / 99577255.0,  20160776.0 / 139408157.0,  47086771.0 / 278816314.0 },
    { 26158966.0 / 99577255.0, 472592308.0 / 697040785.0,   8267143.0 / 139408157.0 },
    {        0.0 /        1.0,  19567812.0 / 697040785.0, 295819943.0 / 278816314.0 }
};

static const double CSS_XYZ_TO_LIN_2020[3][3] = {
    {  30757411.0 / 17917100.0, -6372589.0 / 17917100.0, -4539589.0 / 17917100.0 },
    { -19765991.0 / 29648200.0, 47925759.0 / 29648200.0,   467509.0 / 29648200.0 },
    {    792561.0 / 44930125.0, -1921689.0 / 44930125.0, 42328811.0 / 44930125.0 }
};

/* ---- the nine predefined spaces, as the three facts §11.2 asks of each --------------------------------------
 *
 * One row per §10 space: its transfer function (NULL where the space is linear-light), its matrix to and from
 * CIE XYZ relative to its own white (NULL for the two XYZ spaces, which are that pivot), and whether that white
 * is D50. The pairs are asserted to be filled in pairs at every use. */
typedef double (*CssTransferFn)(double);

typedef struct {
    const double (*to_xyz)[3];
    const double (*from_xyz)[3];
    CssTransferFn lin;
    CssTransferFn gam;
    bool d50;
} CssColorSpaceRow;

#define CSS_COLOR_PREDEFINED_COUNT (CSS_COLOR_SPACE_XYZ_D65 + 1)

static const CssColorSpaceRow CSS_COLOR_SPACE_TABLE[CSS_COLOR_PREDEFINED_COUNT] = {
    [CSS_COLOR_SPACE_SRGB]              = { CSS_LIN_SRGB_TO_XYZ, CSS_XYZ_TO_LIN_SRGB,
                                            css_lin_srgb, css_gam_srgb, false },
    [CSS_COLOR_SPACE_SRGB_LINEAR]       = { CSS_LIN_SRGB_TO_XYZ, CSS_XYZ_TO_LIN_SRGB,
                                            NULL, NULL, false },
    [CSS_COLOR_SPACE_DISPLAY_P3]        = { CSS_LIN_P3_TO_XYZ, CSS_XYZ_TO_LIN_P3,
                                            css_lin_srgb, css_gam_srgb, false },
    [CSS_COLOR_SPACE_DISPLAY_P3_LINEAR] = { CSS_LIN_P3_TO_XYZ, CSS_XYZ_TO_LIN_P3,
                                            NULL, NULL, false },
    [CSS_COLOR_SPACE_A98_RGB]           = { CSS_LIN_A98_TO_XYZ, CSS_XYZ_TO_LIN_A98,
                                            css_lin_a98, css_gam_a98, false },
    [CSS_COLOR_SPACE_PROPHOTO_RGB]      = { CSS_LIN_PROPHOTO_TO_XYZ_D50, CSS_XYZ_D50_TO_LIN_PROPHOTO,
                                            css_lin_prophoto, css_gam_prophoto, true },
    [CSS_COLOR_SPACE_REC2020]           = { CSS_LIN_2020_TO_XYZ, CSS_XYZ_TO_LIN_2020,
                                            css_lin_2020, css_gam_2020, false },
    [CSS_COLOR_SPACE_XYZ_D50]           = { NULL, NULL, NULL, NULL, true },
    [CSS_COLOR_SPACE_XYZ_D65]           = { NULL, NULL, NULL, NULL, false }
};

/* The row of a predefined space, with the two invariants a half-written row would break. */
static const CssColorSpaceRow *css_color_space_row(CssColorSpace space)
{
    DCHECKF(space >= 0 && space < CSS_COLOR_PREDEFINED_COUNT,
            "colour space %d has no §10 row: only the nine predefined spaces convert through a matrix row, and "
            "the others are routed by css_color_space_to_xyz_d65 and css_color_space_from_xyz_d65", (int)space);
    DCHECK((CSS_COLOR_SPACE_TABLE[space].to_xyz == NULL) == (CSS_COLOR_SPACE_TABLE[space].from_xyz == NULL),
           "a predefined colour space has a matrix in one direction and not the other");
    DCHECK((CSS_COLOR_SPACE_TABLE[space].lin == NULL) == (CSS_COLOR_SPACE_TABLE[space].gam == NULL),
           "a predefined colour space has a transfer function in one direction and not the other");
    return &CSS_COLOR_SPACE_TABLE[space];
}

/* Every component this file answers with is asserted finite, on the result: §16.5 allows "an
   implementation-defined limit for values approaching infinity", and this component imposes none. */
static void css_color_check_finite(const double v[3])
{
    DCHECK(isfinite(v[0]) && isfinite(v[1]) && isfinite(v[2]),
           "a colour conversion produced a non-finite component — CSS Color 4 §16.5 allows an "
           "implementation-defined limit for component values approaching infinity and this component does not "
           "impose one, so build that limit where the components are read");
}

static void css_predefined_to_xyz_d65(CssColorSpace space, const double c[3], double xyz[3])
{
    const CssColorSpaceRow *row = css_color_space_row(space);
    double lin[3], own_white[3];
    int i;

    for (i = 0; i < 3; i++)
        lin[i] = row->lin ? row->lin(c[i]) : c[i];
    if (row->to_xyz != NULL)
        css_mat3_mul(row->to_xyz, lin, own_white);
    else
        for (i = 0; i < 3; i++) own_white[i] = lin[i];
    if (row->d50)
        css_mat3_mul(CSS_BRADFORD_D50_TO_D65, own_white, xyz);
    else
        for (i = 0; i < 3; i++) xyz[i] = own_white[i];
}

static void css_predefined_from_xyz_d65(CssColorSpace space, const double xyz[3], double c[3])
{
    const CssColorSpaceRow *row = css_color_space_row(space);
    double own_white[3], lin[3];
    int i;

    if (row->d50)
        css_mat3_mul(CSS_BRADFORD_D65_TO_D50, xyz, own_white);
    else
        for (i = 0; i < 3; i++) own_white[i] = xyz[i];
    if (row->from_xyz != NULL)
        css_mat3_mul(row->from_xyz, own_white, lin);
    else
        for (i = 0; i < 3; i++) lin[i] = own_white[i];
    for (i = 0; i < 3; i++)
        c[i] = row->gam ? row->gam(lin[i]) : lin[i];
}

/* ---- §9's Lab family ---------------------------------------------------------------------------------------- */

/* §19's OKLab_to_XYZ and XYZ_to_OKLab matrices, "recalculated for consistent reference white ... recalculated
   for 64bit precision". Each direction is a matrix, a per-component cube or cube root, and a second matrix. */
static const double CSS_OKLAB_TO_LMS[3][3] = {
    { 1.0000000000000000,  0.3963377773761749,  0.2158037573099136 },
    { 1.0000000000000000, -0.1055613458156586, -0.0638541728258133 },
    { 1.0000000000000000, -0.0894841775298119, -1.2914855480194092 }
};

static const double CSS_LMS_TO_XYZ_D65[3][3] = {
    {  1.2268798758459243, -0.5578149944602171,  0.2813910456659647 },
    { -0.0405757452148008,  1.1122868032803170, -0.0717110580655164 },
    { -0.0763729366746601, -0.4214933324022432,  1.5869240198367816 }
};

static const double CSS_XYZ_D65_TO_LMS[3][3] = {
    { 0.8190224379967030, 0.3619062600528904, -0.1288737815209879 },
    { 0.0329836539323885, 0.9292868615863434,  0.0361446663506424 },
    { 0.0481771893596242, 0.2642395317527308,  0.6335478284694309 }
};

static const double CSS_LMS_TO_OKLAB[3][3] = {
    { 0.2104542683093140,  0.7936177747023054, -0.0040720430116193 },
    { 1.9779985324311684, -2.4285922420485799,  0.4505937096174110 },
    { 0.0259040424655478,  0.7827717124575296, -0.8086757549230774 }
};

/* §19's ε and κ: the CIE standard's rational 6³/29³ and 29³/3³. */
#define CSS_LAB_EPSILON (216.0 / 24389.0)
#define CSS_LAB_KAPPA   (24389.0 / 27.0)

/* §19's Lab_to_XYZ, "Convert Lab to D50-adapted XYZ". The y branch tests the lightness against κ·ε, as the
   spec's code does. */
static void css_lab_to_xyz_d50(const double lab[3], double xyz[3])
{
    double f[3], xyz_rel[3];
    int i;

    f[1] = (lab[0] + 16.0) / 116.0;
    f[0] = lab[1] / 500.0 + f[1];
    f[2] = f[1] - lab[2] / 200.0;
    xyz_rel[0] = f[0] * f[0] * f[0] > CSS_LAB_EPSILON ? f[0] * f[0] * f[0] : (116.0 * f[0] - 16.0) / CSS_LAB_KAPPA;
    xyz_rel[1] = lab[0] > CSS_LAB_KAPPA * CSS_LAB_EPSILON ? f[1] * f[1] * f[1] : lab[0] / CSS_LAB_KAPPA;
    xyz_rel[2] = f[2] * f[2] * f[2] > CSS_LAB_EPSILON ? f[2] * f[2] * f[2] : (116.0 * f[2] - 16.0) / CSS_LAB_KAPPA;
    for (i = 0; i < 3; i++)
        xyz[i] = xyz_rel[i] * CSS_D50[i];
}

/* §19's XYZ_to_Lab: "Assuming XYZ is relative to D50, convert to CIE Lab". */
static void css_xyz_d50_to_lab(const double xyz[3], double lab[3])
{
    double f[3];
    int i;

    for (i = 0; i < 3; i++) {
        double v = xyz[i] / CSS_D50[i];

        f[i] = v > CSS_LAB_EPSILON ? cbrt(v) : (CSS_LAB_KAPPA * v + 16.0) / 116.0;
    }
    lab[0] = 116.0 * f[1] - 16.0;
    lab[1] = 500.0 * (f[0] - f[1]);
    lab[2] = 200.0 * (f[1] - f[2]);
}

/* §19's OKLab_to_XYZ, "Given OKLab, convert to XYZ relative to D65". */
static void css_oklab_to_xyz_d65(const double oklab[3], double xyz[3])
{
    double lms[3], lms_lin[3];
    int i;

    css_mat3_mul(CSS_OKLAB_TO_LMS, oklab, lms);
    for (i = 0; i < 3; i++)
        lms_lin[i] = lms[i] * lms[i] * lms[i];
    css_mat3_mul(CSS_LMS_TO_XYZ_D65, lms_lin, xyz);
}

/* §19's XYZ_to_OKLab. C's cbrt is the sign-matched cube root the spec's note asks a port to keep. */
static void css_xyz_d65_to_oklab(const double xyz[3], double oklab[3])
{
    double lms[3];
    int i;

    css_mat3_mul(CSS_XYZ_D65_TO_LMS, xyz, lms);
    for (i = 0; i < 3; i++)
        lms[i] = cbrt(lms[i]);
    css_mat3_mul(CSS_LMS_TO_OKLAB, lms, oklab);
}

/* ---- the cylindrical spaces ----------------------------------------------------------------------------------- */

/* A hue in degrees normalized into [0, 360), CSS Color 4 §4.3's range for a `<hue>`. */
static double css_hue_normalize(double h)
{
    double n = fmod(h, 360.0);

    return n < 0.0 ? n + 360.0 : n;
}

/* §9.6 "Converting LCH or OkLCh colors to Lab or Oklab colors" (§19's LCH_to_Lab). */
static void css_polar_to_rect(const double lch[3], double lab[3])
{
    double rad = lch[2] * M_PI / 180.0;

    lab[0] = lch[0];
    lab[1] = lch[1] * cos(rad);
    lab[2] = lch[1] * sin(rad);
}

/* §9.5 "Converting Lab or Oklab colors to LCH or OkLCh colors" (§19's Lab_to_LCH). A chroma within the
   space's ε is css_color_space_powerless's to mark. */
static void css_rect_to_polar(const double lab[3], double lch[3])
{
    lch[0] = lab[0];
    lch[1] = sqrt(lab[1] * lab[1] + lab[2] * lab[2]);
    lch[2] = css_hue_normalize(atan2(lab[2], lab[1]) * 180.0 / M_PI);
}

/* §7.1 "Converting HSL Colors to sRGB", §19's hslToRgb. C's fmod truncates as JavaScript's `%` does. */
static void css_hsl_to_srgb(const double hsl[3], double rgb[3])
{
    static const double N[3] = { 0.0, 8.0, 4.0 };
    double sat = hsl[1] / 100.0, light = hsl[2] / 100.0, a;
    int i;

    a = sat * (light < 1.0 - light ? light : 1.0 - light);
    for (i = 0; i < 3; i++) {
        double k = fmod(N[i] + hsl[0] / 30.0, 12.0);
        double m = k - 3.0 < 9.0 - k ? k - 3.0 : 9.0 - k;

        if (m > 1.0) m = 1.0;
        if (m < -1.0) m = -1.0;
        rgb[i] = light - a * m;
    }
}

/* §8.1 "Converting HWB Colors to sRGB", §19's hwbToRgb. */
static void css_hwb_to_srgb(const double hwb[3], double rgb[3])
{
    static const double PURE[3] = { 0.0, 100.0, 50.0 };
    double white = hwb[1] / 100.0, black = hwb[2] / 100.0, hsl[3];
    int i;

    if (white + black >= 1.0) {
        rgb[0] = rgb[1] = rgb[2] = white / (white + black);
        return;
    }
    hsl[0] = hwb[0];
    hsl[1] = PURE[1];
    hsl[2] = PURE[2];
    css_hsl_to_srgb(hsl, rgb);
    for (i = 0; i < 3; i++)
        rgb[i] = rgb[i] * (1.0 - white - black) + white;
}

/* §19's rgbToHue, shared by §7.2 and §8.2: NaN where the three components are equal. */
static double css_srgb_hue(const double rgb[3])
{
    double max = fmax(rgb[0], fmax(rgb[1], rgb[2])), min = fmin(rgb[0], fmin(rgb[1], rgb[2]));
    double d = max - min, hue;

    if (d == 0.0) return NAN;
    if (max == rgb[0]) hue = (rgb[1] - rgb[2]) / d + (rgb[1] < rgb[2] ? 6.0 : 0.0);
    else if (max == rgb[1]) hue = (rgb[2] - rgb[0]) / d + 2.0;
    else hue = (rgb[0] - rgb[1]) / d + 4.0;
    return hue * 60.0;
}

/* §7.2 "Converting sRGB Colors to HSL", §19's rgbToHsl. A hue rgbToHsl leaves NaN has a saturation
   within §4.4's ε, so it is written 0 for css_color_space_powerless to mark. */
static void css_srgb_to_hsl(const double rgb[3], double hsl[3])
{
    const double epsilon = 1.0 / 100000.0;
    double max = fmax(rgb[0], fmax(rgb[1], rgb[2])), min = fmin(rgb[0], fmin(rgb[1], rgb[2]));
    double light = (min + max) / 2.0, sat = 0.0, hue = css_srgb_hue(rgb);

    if (max - min != 0.0)
        sat = (fabs(light) <= epsilon || fabs(1.0 - light) < epsilon)
            ? 0.0 : (max - light) / fmin(light, 1.0 - light);
    /* "Very out of gamut colors can produce negative saturation": rotate the hue and keep it positive. */
    if (sat < 0.0) {
        hue += 180.0;
        sat = fabs(sat);
    }
    hsl[0] = isnan(hue) ? 0.0 : css_hue_normalize(hue);
    hsl[1] = sat * 100.0;
    hsl[2] = light * 100.0;
}

/* §8.2 "Converting sRGB Colors to HWB", §19's rgbToHwb; its NaN hue is an achromatic colour that
   css_color_space_powerless marks. */
static void css_srgb_to_hwb(const double rgb[3], double hwb[3])
{
    double hue = css_srgb_hue(rgb);

    hwb[0] = isnan(hue) ? 0.0 : css_hue_normalize(hue);
    hwb[1] = fmin(rgb[0], fmin(rgb[1], rgb[2])) * 100.0;
    hwb[2] = (1.0 - fmax(rgb[0], fmax(rgb[1], rgb[2]))) * 100.0;
}

unsigned css_color_space_powerless(CssColorSpace space, double c[3], unsigned missing)
{
    double eps;

    switch (space) {
    case CSS_COLOR_SPACE_HWB:
        /* §8 "HWB Colors: hwb() function"'s table, "W + B >= 99.999", and §4.4's hwb steps for a sum
           short of 100. */
        if (c[1] + c[2] < 99.999) return 0u;
        c[0] = 0.0;
        if (c[1] + c[2] < 100.0) {
            if (missing & CSS_COLOR_MISSING_COMPONENT(1)) c[2] = 100.0;
            else if (missing & CSS_COLOR_MISSING_COMPONENT(2)) c[1] = 100.0;
            else c[2] = 100.0 - c[1];
        }
        return CSS_COLOR_MISSING_COMPONENT(0);
    case CSS_COLOR_SPACE_HSL:   eps = 0.001;    break;
    case CSS_COLOR_SPACE_LCH:   eps = 0.0015;   break;
    case CSS_COLOR_SPACE_OKLCH: eps = 0.000004; break;
    default:
        return 0u;
    }
    {
        int hue = css_color_space_hue_index(space), chroma = 1;

        if (c[chroma] > eps) return 0u;
        c[hue] = 0.0;
        /* §4.4: "this value is only set to zero when it is larger than zero but smaller or equal to ε". */
        if (!(missing & CSS_COLOR_MISSING_COMPONENT(chroma)) && c[chroma] > 0.0) c[chroma] = 0.0;
        return CSS_COLOR_MISSING_COMPONENT(hue);
    }
}

/* ---- §11.2 over the D65 pivot --------------------------------------------------------------------------------- */

int css_color_space_hue_index(CssColorSpace space)
{
    switch (space) {
    case CSS_COLOR_SPACE_HSL: case CSS_COLOR_SPACE_HWB:   return 0;
    case CSS_COLOR_SPACE_LCH: case CSS_COLOR_SPACE_OKLCH: return 2;
    default:
        DCHECKF(space >= 0 && space < CSS_COLOR_SPACE__COUNT, "colour space %d is not a CssColorSpace", (int)space);
        return -1;
    }
}

void css_color_space_to_xyz_d65(CssColorSpace space, const double c[3], double xyz[3])
{
    double rect[3], xyz_d50[3];

    switch (space) {
    case CSS_COLOR_SPACE_HSL:
        css_hsl_to_srgb(c, rect);
        css_predefined_to_xyz_d65(CSS_COLOR_SPACE_SRGB, rect, xyz);
        break;
    case CSS_COLOR_SPACE_HWB:
        css_hwb_to_srgb(c, rect);
        css_predefined_to_xyz_d65(CSS_COLOR_SPACE_SRGB, rect, xyz);
        break;
    case CSS_COLOR_SPACE_LCH:
        css_polar_to_rect(c, rect);
        css_lab_to_xyz_d50(rect, xyz_d50);
        css_mat3_mul(CSS_BRADFORD_D50_TO_D65, xyz_d50, xyz);
        break;
    case CSS_COLOR_SPACE_LAB:
        css_lab_to_xyz_d50(c, xyz_d50);
        css_mat3_mul(CSS_BRADFORD_D50_TO_D65, xyz_d50, xyz);
        break;
    case CSS_COLOR_SPACE_OKLCH:
        css_polar_to_rect(c, rect);
        css_oklab_to_xyz_d65(rect, xyz);
        break;
    case CSS_COLOR_SPACE_OKLAB:
        css_oklab_to_xyz_d65(c, xyz);
        break;
    default:
        css_predefined_to_xyz_d65(space, c, xyz);
        break;
    }
    css_color_check_finite(xyz);
}

unsigned css_color_space_from_xyz_d65(CssColorSpace space, const double xyz[3], double c[3])
{
    double rect[3], xyz_d50[3];

    switch (space) {
    case CSS_COLOR_SPACE_HSL:
        css_predefined_from_xyz_d65(CSS_COLOR_SPACE_SRGB, xyz, rect);
        css_srgb_to_hsl(rect, c);
        break;
    case CSS_COLOR_SPACE_HWB:
        css_predefined_from_xyz_d65(CSS_COLOR_SPACE_SRGB, xyz, rect);
        css_srgb_to_hwb(rect, c);
        break;
    case CSS_COLOR_SPACE_LCH:
        css_mat3_mul(CSS_BRADFORD_D65_TO_D50, xyz, xyz_d50);
        css_xyz_d50_to_lab(xyz_d50, rect);
        css_rect_to_polar(rect, c);
        break;
    case CSS_COLOR_SPACE_LAB:
        css_mat3_mul(CSS_BRADFORD_D65_TO_D50, xyz, xyz_d50);
        css_xyz_d50_to_lab(xyz_d50, c);
        break;
    case CSS_COLOR_SPACE_OKLCH:
        css_xyz_d65_to_oklab(xyz, rect);
        css_rect_to_polar(rect, c);
        break;
    case CSS_COLOR_SPACE_OKLAB:
        css_xyz_d65_to_oklab(xyz, c);
        break;
    default:
        css_predefined_from_xyz_d65(space, xyz, c);
        break;
    }
    css_color_check_finite(c);
    return css_color_space_powerless(space, c, 0u);
}
