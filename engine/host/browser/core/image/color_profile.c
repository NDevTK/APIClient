/* An embedded colour profile and its conversion to sRGB. See color_profile.h. */
#include "core/image/color_profile.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#include <skcms.h>   /* the pinned store tree, engine/skcms.mjs */

#include "check.h"

/* An SkColorSpace: a parametric curve and a gamut, or the sRGB singleton. */
typedef struct {
    bool srgb;
    skcms_TransferFunction tf;
    skcms_Matrix3x3 to_xyzd50;
} SkSpace;

struct ColorProfile {
    uint8_t *icc;               /* owned copy of the ICC bytes `profile` points into; NULL for a built profile */
    skcms_ICCProfile profile;
    SkSpace space;              /* ColorProfile::ComputeSkColorSpace's sk_color_space_ */
    bool exact;                 /* is_sk_color_space_exact_: paint converts the frame without a decode-time pass */
};

/* SkNamedTransferFn and SkNamedGamut (include/core/SkColorSpace.h). */
static const skcms_TransferFunction TF_SRGB = { 2.4f, (float)(1 / 1.055), (float)(0.055 / 1.055), (float)(1 / 12.92),
                                                0.04045f, 0.0f, 0.0f };
static const skcms_TransferFunction TF_2DOT2 = { 2.2f, 1.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f };
static const skcms_TransferFunction TF_LINEAR = { 1.0f, 1.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f };
static const skcms_TransferFunction TF_REC709 = { 2.4f, 1.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f };
static const skcms_Matrix3x3 GAMUT_SRGB = { {
    { 0x6FA2 / 65536.0f, 0x6299 / 65536.0f, 0x24A0 / 65536.0f },
    { 0x38F5 / 65536.0f, 0xB785 / 65536.0f, 0x0F84 / 65536.0f },
    { 0x0390 / 65536.0f, 0x18DA / 65536.0f, 0xB6CF / 65536.0f },
} };
static const skcms_Matrix3x3 GAMUT_DISPLAY_P3 = { {
    { 0.515102f, 0.291965f, 0.157153f },
    { 0.241182f, 0.692236f, 0.0665819f },
    { -0.00104941f, 0.0418818f, 0.784378f },
} };
static const skcms_Matrix3x3 GAMUT_REC2020 = { {
    { 0.673459f, 0.165661f, 0.125100f },
    { 0.279033f, 0.675338f, 0.0456288f },
    { -0.00193139f, 0.0299794f, 0.797162f },
} };

/* SkNamedPrimaries' ITU-T H.273 table 2 rows (rx, ry, gx, gy, bx, by, wx, wy), with the gamut Skia uses in place of
   the primaries where it names one. */
static const struct {
    uint8_t id;
    float p[8];
    const skcms_Matrix3x3 *gamut;
} CICP_PRIMARIES[] = {
    { 1, { 0.64f, 0.33f, 0.3f, 0.6f, 0.15f, 0.06f, 0.3127f, 0.329f }, &GAMUT_SRGB },
    { 4, { 0.67f, 0.33f, 0.21f, 0.71f, 0.14f, 0.08f, 0.31f, 0.316f }, NULL },
    { 5, { 0.64f, 0.33f, 0.29f, 0.60f, 0.15f, 0.06f, 0.3127f, 0.3290f }, NULL },
    { 6, { 0.630f, 0.340f, 0.310f, 0.595f, 0.155f, 0.070f, 0.3127f, 0.3290f }, NULL },
    { 7, { 0.630f, 0.340f, 0.310f, 0.595f, 0.155f, 0.070f, 0.3127f, 0.3290f }, NULL },
    { 8, { 0.681f, 0.319f, 0.243f, 0.692f, 0.145f, 0.049f, 0.310f, 0.316f }, NULL },
    { 9, { 0.708f, 0.292f, 0.170f, 0.797f, 0.131f, 0.046f, 0.3127f, 0.3290f }, &GAMUT_REC2020 },
    { 10, { 1.f, 0.f, 0.f, 1.f, 0.f, 0.f, 1.f / 3.f, 1.f / 3.f }, NULL },
    { 11, { 0.680f, 0.320f, 0.265f, 0.690f, 0.150f, 0.060f, 0.314f, 0.351f }, NULL },
    { 12, { 0.680f, 0.320f, 0.265f, 0.690f, 0.150f, 0.060f, 0.3127f, 0.3290f }, &GAMUT_DISPLAY_P3 },
    { 22, { 0.630f, 0.340f, 0.295f, 0.605f, 0.155f, 0.077f, 0.3127f, 0.3290f }, NULL },
};

/* SkNamedTransferFn's ITU-T H.273 table 3 rows. */
static const struct {
    uint8_t id;
    skcms_TransferFunction tf;
} CICP_TRANSFERS[] = {
    { 1, { 2.4f, 1.f, 0.f, 0.f, 0.f, 0.f, 0.f } },
    { 4, { 2.2f, 1.f, 0.f, 0.f, 0.f, 0.f, 0.f } },
    { 5, { 2.8f, 1.f, 0.f, 0.f, 0.f, 0.f, 0.f } },
    { 6, { 2.4f, 1.f, 0.f, 0.f, 0.f, 0.f, 0.f } },
    { 7, { 2.222222222222f, 0.899626676224f, 0.100373323776f, 0.25f, 0.091286342118f, 0.f, 0.f } },
    { 8, { 1.0f, 1.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f } },
    { 11, { 2.4f, 1.f, 0.f, 0.f, 0.f, 0.f, 0.f } },
    { 13, { 2.4f, (float)(1 / 1.055), (float)(0.055 / 1.055), (float)(1 / 12.92), 0.04045f, 0.0f, 0.0f } },
    { 14, { 2.4f, 1.f, 0.f, 0.f, 0.f, 0.f, 0.f } },
    { 15, { 2.4f, 1.f, 0.f, 0.f, 0.f, 0.f, 0.f } },
    { 16, { -5.0f, 203.f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f } },
    { 17, { 2.6f, 1.034080527699f, 0.f, 0.f, 0.f, 0.f, 0.f } },
    { 18, { -6.0f, 203.f, 1000.0f, 1.2f, 0.0f, 0.0f, 0.0f } },
};

/* H.273's "unspecified" value 2, which SkColorSpace::Make leaves to the profile's own tags. */
#define CICP_APPLICATION_DEFINED 2u
#define CICP_PQ 16u
#define CICP_HLG 18u

/* SkNamedPrimaries::GetCicp. */
static bool cicp_gamut(uint8_t id, skcms_Matrix3x3 *out)
{
    for (size_t i = 0; i < sizeof CICP_PRIMARIES / sizeof CICP_PRIMARIES[0]; i++) {
        const float *p = CICP_PRIMARIES[i].p;

        if (CICP_PRIMARIES[i].id != id) continue;
        if (CICP_PRIMARIES[i].gamut) {
            *out = *CICP_PRIMARIES[i].gamut;
            return true;
        }
        return skcms_PrimariesToXYZD50(p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7], out);
    }
    return false;
}

/* SkNamedTransferFn::GetCicp. */
static bool cicp_transfer(uint8_t id, skcms_TransferFunction *out)
{
    for (size_t i = 0; i < sizeof CICP_TRANSFERS / sizeof CICP_TRANSFERS[0]; i++)
        if (CICP_TRANSFERS[i].id == id) {
            *out = CICP_TRANSFERS[i].tf;
            return true;
        }
    return false;
}

/* SkColorSpacePriv.h's tolerances. */
static bool tf_near(float a, float b) { return fabsf(a - b) < 0.001f; }

static bool tf_almost_srgb(const skcms_TransferFunction *t)
{
    return tf_near(TF_SRGB.a, t->a) && tf_near(TF_SRGB.b, t->b) && tf_near(TF_SRGB.c, t->c) &&
           tf_near(TF_SRGB.d, t->d) && tf_near(TF_SRGB.e, t->e) && tf_near(TF_SRGB.f, t->f) &&
           tf_near(TF_SRGB.g, t->g);
}

static bool tf_almost_2dot2(const skcms_TransferFunction *t)
{
    return tf_near(1.0f, t->a) && tf_near(0.0f, t->b) && tf_near(0.0f, t->e) && tf_near(2.2f, t->g) && t->d <= 0.0f;
}

static bool tf_almost_linear(const skcms_TransferFunction *t)
{
    bool exp = tf_near(1.0f, t->a) && tf_near(0.0f, t->b) && tf_near(0.0f, t->e) && tf_near(1.0f, t->g) &&
               t->d <= 0.0f;
    bool fn = tf_near(1.0f, t->c) && tf_near(0.0f, t->f) && t->d >= 1.0f;

    return exp || fn;
}

static bool gamut_almost_srgb(const skcms_Matrix3x3 *m)
{
    for (int r = 0; r < 3; r++)
        for (int c = 0; c < 3; c++)
            if (!(fabsf(m->vals[r][c] - GAMUT_SRGB.vals[r][c]) < 0.01f)) return false;
    return true;
}

/* SkColorSpace::MakeRGB: a curve near a named one is snapped to it, and sRGB's curve over sRGB's gamut is sRGB. */
static bool space_rgb(const skcms_TransferFunction *tf, const skcms_Matrix3x3 *to_xyzd50, SkSpace *out)
{
    memset(out, 0, sizeof *out);
    if (skcms_TransferFunction_getType(tf) == skcms_TFType_Invalid) return false;
    out->to_xyzd50 = *to_xyzd50;
    out->tf = *tf;
    if (tf_almost_srgb(tf)) {
        if (gamut_almost_srgb(to_xyzd50)) out->srgb = true;
        out->tf = TF_SRGB;
    } else if (tf_almost_2dot2(tf)) {
        out->tf = TF_2DOT2;
    } else if (tf_almost_linear(tf)) {
        out->tf = TF_LINEAR;
    }
    return true;
}

static bool space_cicp(uint8_t primaries, uint8_t transfer, SkSpace *out)
{
    skcms_TransferFunction tf;
    skcms_Matrix3x3 m;

    return cicp_transfer(transfer, &tf) && cicp_gamut(primaries, &m) && space_rgb(&tf, &m, out);
}

/* SkColorSpace::Make(const skcms_ICCProfile&): CICP code points first, then the matrix and one parametric curve
   shared by the three channels, or curves close enough to sRGB's. */
static bool space_from_profile(const skcms_ICCProfile *p, SkSpace *out)
{
    bool cicp = p->has_CICP && p->CICP.matrix_coefficients == 0 && p->CICP.video_full_range_flag == 1;
    skcms_Matrix3x3 m, inv;
    skcms_TransferFunction tf;
    bool have_m = false, have_tf = false;

    memset(out, 0, sizeof *out);
    if ((cicp && p->CICP.color_primaries == 1 && p->CICP.transfer_characteristics == 11) ||
        skcms_ApproximatelyEqualProfiles(p, skcms_sRGB_profile())) {
        out->srgb = true;
        out->tf = TF_SRGB;
        out->to_xyzd50 = GAMUT_SRGB;
        return true;
    }
    if (cicp) {
        if (cicp_gamut(p->CICP.color_primaries, &m)) have_m = true;
        else if (p->CICP.color_primaries != CICP_APPLICATION_DEFINED) return false;
    }
    if (p->has_toXYZD50 && !have_m) {
        m = p->toXYZD50;
        if (skcms_Matrix3x3_invert(&m, &inv)) have_m = true;
    }
    if (!have_m) return false;
    if (cicp) {
        if (cicp_transfer(p->CICP.transfer_characteristics, &tf)) have_tf = true;
        else if (p->CICP.transfer_characteristics != CICP_APPLICATION_DEFINED) return false;
    }
    if (p->has_trc && !have_tf) {
        const skcms_Curve *trc = p->trc;

        if (trc[0].table_entries == 0 && trc[1].table_entries == 0 && trc[2].table_entries == 0 &&
            memcmp(&trc[0].parametric, &trc[1].parametric, sizeof trc[0].parametric) == 0 &&
            memcmp(&trc[0].parametric, &trc[2].parametric, sizeof trc[0].parametric) == 0) {
            tf = trc[0].parametric;
            have_tf = true;
        } else if (skcms_TRCs_AreApproximateInverse(p, skcms_sRGB_Inverse_TransferFunction())) {
            tf = TF_SRGB;
            have_tf = true;
        }
    }
    return have_tf && space_rgb(&tf, &m, out);
}

/* SkColorSpace::toProfile: the curve and gamut, with the CICP transfer code point Skia states for PQ and HLG. */
static void space_profile(const SkSpace *s, skcms_ICCProfile *out)
{
    skcms_TFType type;

    skcms_Init(out);
    skcms_SetTransferFunction(out, &s->tf);
    skcms_SetXYZD50(out, &s->to_xyzd50);
    type = skcms_TransferFunction_getType(&s->tf);
    if (type != skcms_TFType_PQ && type != skcms_TFType_PQish && type != skcms_TFType_HLG &&
        type != skcms_TFType_HLGish)
        return;
    out->has_CICP = true;
    out->CICP.transfer_characteristics = type == skcms_TFType_PQ || type == skcms_TFType_PQish ? CICP_PQ : CICP_HLG;
    out->CICP.matrix_coefficients = 0;
    out->CICP.video_full_range_flag = 1;
    out->CICP.color_primaries = CICP_APPLICATION_DEFINED;
    for (size_t i = 0; i < sizeof CICP_PRIMARIES / sizeof CICP_PRIMARIES[0]; i++) {
        const float *p = CICP_PRIMARIES[i].p;
        skcms_Matrix3x3 m;
        bool near = skcms_PrimariesToXYZD50(p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7], &m);

        for (int r = 0; r < 3 && near; r++)
            for (int c = 0; c < 3 && near; c++) near = fabsf(m.vals[r][c] - s->to_xyzd50.vals[r][c]) < 0.01f;
        if (near) {
            out->CICP.color_primaries = CICP_PRIMARIES[i].id;
            break;
        }
    }
}

/* skia/ext/cicp.cc's CICPGetSkColorSpace with prefer_srgb_trfn, as ComputeSkColorSpace calls it. */
static bool space_profile_cicp(const skcms_ICCProfile *p, SkSpace *out)
{
    uint8_t transfer = p->CICP.transfer_characteristics;

    if (p->CICP.matrix_coefficients != 0 || p->CICP.video_full_range_flag != 1) return false;
    if (transfer == 1 || transfer == 6 || transfer == 11) transfer = 13;
    return space_cicp(p->CICP.color_primaries, transfer, out);
}

/* ColorProfile::ComputeSkColorSpace: the CICP code points, else the profile's exact SkColorSpace (inexact when an
   A2B transform takes precedence over it), else its gamut with sRGB's curve, else sRGB. */
static ColorProfile *cp_computed(ColorProfile *cp)
{
    skcms_ICCProfile with_srgb;

    if (cp->profile.has_CICP && space_profile_cicp(&cp->profile, &cp->space)) {
        cp->exact = true;
        return cp;
    }
    if (space_from_profile(&cp->profile, &cp->space)) {
        cp->exact = !cp->profile.has_A2B;
        return cp;
    }
    cp->exact = false;
    if (cp->profile.has_toXYZD50) {
        with_srgb = cp->profile;
        skcms_SetTransferFunction(&with_srgb, skcms_sRGB_TransferFunction());
        if (space_from_profile(&with_srgb, &cp->space)) return cp;
    }
    memset(&cp->space, 0, sizeof cp->space);
    cp->space.srgb = true;
    cp->space.tf = TF_SRGB;
    cp->space.to_xyzd50 = GAMUT_SRGB;
    return cp;
}

static ColorProfile *cp_alloc(void)
{
    ColorProfile *cp = calloc(1, sizeof *cp);

    CHECK(cp != NULL, "color profile: OOM allocating its state");
    return cp;
}

ColorProfile *color_profile_from_icc(const uint8_t *icc, size_t n)
{
    ColorProfile *cp;

    DCHECK(icc != NULL || n == 0, "an ICC profile was handed a length with no bytes");
    if (n == 0) return NULL;
    cp = cp_alloc();
    cp->icc = malloc(n);
    CHECK(cp->icc != NULL, "color profile: OOM copying an ICC profile");
    memcpy(cp->icc, icc, n);
    if (!skcms_Parse(cp->icc, n, &cp->profile)) {
        color_profile_free(cp);
        return NULL;
    }
    return cp_computed(cp);
}

ColorProfile *color_profile_from_cicp(uint8_t primaries, uint8_t transfer, uint8_t matrix, bool full_range)
{
    SkSpace s;
    ColorProfile *cp;

    if (matrix != 0 || !full_range || !space_cicp(primaries, transfer, &s)) return NULL;
    /* SkCodecs::ColorProfile::Make(sk_sp<SkColorSpace>) holds the space's own profile. */
    cp = cp_alloc();
    space_profile(&s, &cp->profile);
    return cp_computed(cp);
}

ColorProfile *color_profile_from_gamma(float gamma, const float chrm[8])
{
    skcms_TransferFunction tf = { 1.0f / gamma, 1.0f, 0.0f, 0.0f, 0.0f, 0.0f, 0.0f };
    skcms_Matrix3x3 m = GAMUT_SRGB;
    ColorProfile *cp;

    DCHECKF(gamma > 0, "a PNG profile was built from a gamma of %g; the PNG reader takes no gAMA of 0", (double)gamma);
    /* SkColorSpacePrimaries::toXYZD50 over (rx, ry, gx, gy, bx, by, wx, wy). */
    if (chrm != NULL && !skcms_PrimariesToXYZD50(chrm[2], chrm[3], chrm[4], chrm[5], chrm[6], chrm[7], chrm[0],
                                                 chrm[1], &m))
        return NULL;
    cp = cp_alloc();
    skcms_Init(&cp->profile);
    skcms_SetTransferFunction(&cp->profile, &tf);
    skcms_SetXYZD50(&cp->profile, &m);
    return cp_computed(cp);
}

ColorProfileDataSpace color_profile_data_space(const ColorProfile *p)
{
    DCHECK(p != NULL, "a colour profile's data space was asked of nothing");
    switch (p->profile.data_color_space) {
    case skcms_Signature_RGB: return COLOR_PROFILE_RGB;
    case skcms_Signature_Gray: return COLOR_PROFILE_GRAY;
    case skcms_Signature_CMYK: return COLOR_PROFILE_CMYK;
    default: return COLOR_PROFILE_OTHER;
    }
}

bool color_profile_converts(const ColorProfile *p)
{
    DCHECK(p != NULL, "a colour profile's conversion was asked of nothing");
    return !p->exact || !p->space.srgb;
}

/* One skcms_Transform of the pixels in place. skcms refuses a destination whose curve it cannot invert before it
   writes a pixel, and the page's profile chose that curve, so a refusal leaves the samples as they were, as
   ColorProfile::TransformInPlace's release build does. */
static void cp_transform(uint8_t *rgba, size_t pixels, const skcms_ICCProfile *src, const skcms_ICCProfile *dst)
{
    (void)skcms_Transform(rgba, skcms_PixelFormat_RGBA_8888, skcms_AlphaFormat_Unpremul, src, rgba,
                          skcms_PixelFormat_RGBA_8888, skcms_AlphaFormat_Unpremul, dst, pixels);
}

void color_profile_to_srgb(const ColorProfile *p, uint8_t *rgba, size_t pixels)
{
    skcms_ICCProfile space;

    DCHECK(p != NULL && (rgba != NULL || pixels == 0), "a colour conversion was handed no profile or no pixels");
    if (pixels == 0) return;
    if (p->space.srgb) space = *skcms_sRGB_profile();
    else space_profile(&p->space, &space);
    /* ImageDecoder::DoDecodeTimeColorTransformIfNeeded, then paint's conversion of the tagged frame. */
    if (!p->exact) cp_transform(rgba, pixels, &p->profile, &space);
    if (!p->space.srgb) cp_transform(rgba, pixels, &space, skcms_sRGB_profile());
}

void color_profile_free(ColorProfile *p)
{
    if (p == NULL) return;
    free(p->icc);
    free(p);
}
