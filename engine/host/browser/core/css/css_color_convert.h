/* CSS Color 4 §11 "Converting Colors" between every colour space a `<color>` or a `<color-space>` names: the
 * §10 predefined spaces, §9's Lab family, and §7/§8's HSL and HWB. Arithmetic over parsed numbers only;
 * css_color.c owns the strings.
 *
 * CIE XYZ relative to D65 is the pivot: each space declares its conversion to and from it, and a Bradford
 * adaptation runs only for the D50 spaces (prophoto-rgb, xyz-d50, lab, lch). A cylindrical space converts
 * through its rectangular partner (hsl and hwb through srgb, lch through lab, oklch through oklab).
 *
 * Out of gamut is preserved, not mapped: §11.2 gamut maps only "if dest is a physical output color space", and
 * a computed or used colour is a value, so each transfer function is extended over the real line and no
 * component is clipped. A serialization that needs a range clips there. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_COLOR_CONVERT_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_COLOR_CONVERT_H

/* Named residual. Not covered: three differences of Chrome 159.0.8154.112 from §11 and §16.5, which it follows here: its sRGB
   and Oklab matrices (red is `lab(54.29 80.8198 69.8997)`), a hue powerless where a conversion into lch or oklch leaves a
   chroma up to 0.02, and in no other case, and components written with six significant digits. Next diff builds: Chromium's
   matrices over its D50 pivot, that threshold and that number form. Absence shows as: a relative colour or a color-mix() of a
   grey reading back other digits than Chrome's, or a different hue. */

/* Every colour space a CssColor can be in. The first nine are §10's predefined spaces (`xyz` and `xyz-d65` are
   one space: §10.9 gives both the D65 white). The rest are §13.3's `<color-space>` members that are not
   predefined: lab and oklab (§9), and the cylindrical hsl, hwb, lch and oklch. */
typedef enum {
    CSS_COLOR_SPACE_SRGB = 0,
    CSS_COLOR_SPACE_SRGB_LINEAR,
    CSS_COLOR_SPACE_DISPLAY_P3,
    CSS_COLOR_SPACE_DISPLAY_P3_LINEAR,
    CSS_COLOR_SPACE_A98_RGB,
    CSS_COLOR_SPACE_PROPHOTO_RGB,
    CSS_COLOR_SPACE_REC2020,
    CSS_COLOR_SPACE_XYZ_D50,
    CSS_COLOR_SPACE_XYZ_D65,
    CSS_COLOR_SPACE_LAB,
    CSS_COLOR_SPACE_OKLAB,
    CSS_COLOR_SPACE_HSL,
    CSS_COLOR_SPACE_HWB,
    CSS_COLOR_SPACE_LCH,
    CSS_COLOR_SPACE_OKLCH,
    CSS_COLOR_SPACE__COUNT
} CssColorSpace;

/* A CssColor's `missing` bit for component `i` (CSS Color 4 §4.4's `none`); css_color.h adds the alpha's. */
#define CSS_COLOR_MISSING_COMPONENT(i)  (1u << (unsigned)(i))

/* The components of each space, in the units §19's sample code uses: hue in degrees; hsl's saturation and
   lightness, hwb's whiteness and blackness, and lab's and lch's lightness in their 0-100 reference ranges;
   oklab's and oklch's lightness in 0-1. */

/* The hue's component index in a cylindrical space (0 for hsl and hwb, 2 for lch and oklch), or -1 for a
   rectangular one: CSS Color 4 §13.5 does not premultiply it and §13.6 fixes it up before interpolating. */
int css_color_space_hue_index(CssColorSpace space);

/* CSS Color 4 §4.4's powerless components of `c` in `space`, made missing: a cylindrical space's hue where its
   colourfulness is within the space's ε (hsl S <= 0.001, lch C <= 0.0015, oklch C <= 0.000004, hwb
   W + B >= 99.999), written zero with the colourfulness adjusted as §4.4 says. `missing` is `c`'s existing
   missing bits, which §4.4's hwb steps read. Answers the bits it made missing. */
unsigned css_color_space_powerless(CssColorSpace space, double c[3], unsigned missing);

/* §11.2's two halves over the D65 pivot. `c` and `xyz` are three components each, unclamped. A missing
   component must already be zero (§11.2 "Replace any missing component with zero"). The second answers the
   components css_color_space_powerless marks in its result: §4.4 makes a powerless component that a
   conversion produced missing. */
void css_color_space_to_xyz_d65(CssColorSpace space, const double c[3], double xyz[3]);
unsigned css_color_space_from_xyz_d65(CssColorSpace space, const double xyz[3], double c[3]);

#endif
