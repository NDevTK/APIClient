//! The properties that Chrome 159.0.8154.112 has, one row each: a name, the initial value and the syntax, by the standards' own
//! tables and by what that Chrome takes. `absent.txt` names what of the standards' syntaxes it does not have.

/// A property that has a computed value.
pub struct Longhand {
    pub name: &'static str,
    /// css-cascade-5 §7.2 Inheritance: whether an element without a value has its parent's.
    pub inherited: bool,
    pub initial: &'static str,
    pub syntax: &'static str,
}

/// How a shorthand's value fills its longhands. What it does not fill has its initial value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fill {
    /// Each by the part of the syntax that names it.
    Parts,
    /// Likewise, and what is not named is `initial`.
    Greedy,
    /// Likewise, a list for each, of as many as the shorthand's has.
    Layers,
    /// One to four values for the top, the right, the bottom and the left.
    Sides,
    /// The second as the first where there is one.
    Pair,
    Insets,
    Background,
    Transition,
    /// The end of each range as its start where that names a range.
    Ranges,
    Radius,
    Flex,
    Font,
    Synthesis,
    /// css-grid-2 §8.4: a line that is left out is that of the other side where it is a name.
    Lines,
    Grid,
}

pub struct Shorthand {
    pub name: &'static str,
    pub longhands: &'static [&'static str],
    pub fill: Fill,
    /// The longhands are so many rows of the same kind, and the value fills each row alike. What stands behind the rows is reset.
    pub times: u8,
    pub syntax: &'static str,
}

const fn own(name: &'static str, initial: &'static str, syntax: &'static str) -> Longhand {
    Longhand {
        name,
        inherited: false,
        initial,
        syntax,
    }
}

const fn inherited(name: &'static str, initial: &'static str, syntax: &'static str) -> Longhand {
    Longhand {
        name,
        inherited: true,
        initial,
        syntax,
    }
}

impl Shorthand {
    /// Its longhands, by their places.
    pub fn longhands(&self) -> Vec<u16> {
        self.longhands.iter().map(|name| longhand(name)).collect()
    }
}

/// In the order of their names.
#[rustfmt::skip]
pub const LONGHANDS: &[Longhand] = &[
    inherited("-webkit-border-horizontal-spacing", "0", "<length [0,∞]>"),
    own("-webkit-border-image", "none", "none | <webkit-border-image>"),
    inherited("-webkit-border-vertical-spacing", "0", "<length [0,∞]>"),
    own("-webkit-box-align", "stretch", "stretch | start | end | center | baseline"),
    own("-webkit-box-decoration-break", "slice", "slice | clone"),
    own("-webkit-box-direction", "normal", "normal | reverse"),
    own("-webkit-box-flex", "0", "<number>"),
    own("-webkit-box-ordinal-group", "1", "<integer [1,∞]>"),
    own("-webkit-box-orient", "horizontal", "horizontal | vertical | inline-axis | block-axis"),
    own("-webkit-box-pack", "start", "start | end | center | justify"),
    own("-webkit-box-reflect", "none", "none | <box-reflect>"),
    inherited("-webkit-font-smoothing", "auto", "auto | none | antialiased | subpixel-antialiased"),
    inherited("-webkit-line-break", "auto", "auto | loose | normal | strict | after-white-space"),
    own("-webkit-line-clamp", "none", "none | <integer [1,∞]>"),
    inherited("-webkit-locale", "auto", "auto | <string>"),
    own("-webkit-mask-box-image-outset", "0", "[ <number [0,∞]> | <length [0,∞]> ]{1,4}="),
    own("-webkit-mask-box-image-repeat", "stretch", "[ stretch | repeat | round | space ]{1,2}="),
    own("-webkit-mask-box-image-slice", "0 fill", "[ <number [0,∞]> | <percentage [0,∞]> ]{1,4}= && fill?"),
    own("-webkit-mask-box-image-source", "none", "none | <image>"),
    own("-webkit-mask-box-image-width", "auto", "[ <number [0,∞]> | <length-percentage [0,∞]> | auto ]{1,4}="),
    own("-webkit-mask-position-x", "0%", "<position-x>#"),
    own("-webkit-mask-position-y", "0%", "<position-y>#"),
    own("-webkit-perspective-origin-x", "50%", "<origin-x>"),
    own("-webkit-perspective-origin-y", "50%", "<origin-y>"),
    inherited("-webkit-rtl-ordering", "logical", "logical | visual"),
    inherited("-webkit-ruby-position", "before", "before | after"),
    inherited("-webkit-tap-highlight-color", "rgba(0, 0, 0, 0.18)", "<color>"),
    inherited("-webkit-text-combine", "none", "none | horizontal"),
    inherited("-webkit-text-decorations-in-effect", "none", "none | [ underline || overline || line-through || blink ] | spelling-error | grammar-error"),
    inherited("-webkit-text-fill-color", "currentcolor", "<color>"),
    inherited("-webkit-text-orientation", "vertical-right", "sideways | sideways-right | vertical-right | upright"),
    inherited("-webkit-text-security", "none", "none | disc | circle | square"),
    inherited("-webkit-text-stroke-color", "currentcolor", "<color>"),
    inherited("-webkit-text-stroke-width", "0", "<line-width>"),
    own("-webkit-transform-origin-x", "50%", "<origin-x>"),
    own("-webkit-transform-origin-y", "50%", "<origin-y>"),
    own("-webkit-transform-origin-z", "0", "<length>"),
    own("-webkit-user-drag", "auto", "auto | none | element"),
    inherited("-webkit-user-modify", "read-only", "read-only | read-write | read-write-plaintext-only"),
    inherited("-webkit-writing-mode", "horizontal-tb", "horizontal-tb | vertical-rl | vertical-lr"),
    inherited("accent-color", "auto", "auto | <color>"),
    own("align-content", "normal", "normal | <baseline-position> | <content-distribution> | <overflow-position>? <content-position>"),
    own("align-items", "normal", "normal | stretch | <baseline-position> | <last-baseline> | <overflow-position>? <self-position>"),
    own("align-self", "auto", "auto | normal | <overflow-position>? <self-position> | stretch | <baseline-position> | <last-baseline> | anchor-center"),
    own("alignment-baseline", "auto", "auto | baseline | before-edge | text-before-edge | middle | central | after-edge | text-after-edge | ideographic | alphabetic | hanging | mathematical"),
    own("anchor-name", "none", "none | <anchor-name>#"),
    own("anchor-scope", "none", "none | all | <anchor-name>#"),
    own("animation-composition", "replace", "<single-animation-composition>#"),
    own("animation-delay", "0s", "<time>#"),
    own("animation-direction", "normal", "<single-animation-direction>#"),
    own("animation-duration", "auto", "[ auto | <time [0,∞]> ]#"),
    own("animation-fill-mode", "none", "<single-animation-fill-mode>#"),
    own("animation-iteration-count", "1", "<single-animation-iteration-count>#"),
    own("animation-name", "none", "[ none | <keyframes-name> ]#"),
    own("animation-play-state", "running", "<single-animation-play-state>#"),
    own("animation-range-end", "normal", "[ normal | <length-percentage> | <timeline-range-name> [ <length-percentage> ]=end? ]#"),
    own("animation-range-start", "normal", "[ normal | <length-percentage> | <timeline-range-name> [ <length-percentage> ]=start? ]#"),
    own("animation-timeline", "auto", "<single-animation-timeline>#"),
    own("animation-timing-function", "ease", "<easing-function>#"),
    own("animation-trigger", "none", "[ none | <dashed-ident> [ none | <animation-action>{1,2} ] ]#"),
    inherited("app-region", "none", "none | drag | no-drag"),
    own("appearance", "none", "none | auto | base-select | <compat-auto> | textfield | menulist-button"),
    own("aspect-ratio", "auto", "auto || <ratio>"),
    own("backdrop-filter", "none", "none | <filter-value-list>"),
    own("backface-visibility", "visible", "visible | hidden"),
    own("background-attachment", "scroll", "<attachment>#"),
    own("background-blend-mode", "normal", "<blend-mode>#"),
    own("background-clip", "border-box", "<bg-clip>#"),
    own("background-color", "transparent", "<color>"),
    own("background-image", "none", "<bg-image>#"),
    own("background-origin", "padding-box", "<visual-box>#"),
    own("background-position-x", "0%", "<position-x>#"),
    own("background-position-y", "0%", "<position-y>#"),
    own("background-repeat", "repeat", "<repeat-style>#"),
    own("background-size", "auto", "<bg-size>#"),
    own("baseline-shift", "0", "baseline | sub | super | <number> | <length-percentage>"),
    own("baseline-source", "auto", "auto | first | last"),
    own("block-size", "auto", "auto | <length-percentage [0,∞] anchor-size> | <box-size>"),
    own("border-block-end-color", "currentcolor", "<color>"),
    own("border-block-end-style", "none", "<line-style>"),
    own("border-block-end-width", "medium", "<line-width>"),
    own("border-block-start-color", "currentcolor", "<color>"),
    own("border-block-start-style", "none", "<line-style>"),
    own("border-block-start-width", "medium", "<line-width>"),
    own("border-bottom-color", "currentcolor", "<color>"),
    own("border-bottom-left-radius", "0", "<length-percentage [0,∞]>{1,2}="),
    own("border-bottom-right-radius", "0", "<length-percentage [0,∞]>{1,2}="),
    own("border-bottom-style", "none", "<line-style>"),
    own("border-bottom-width", "medium", "<line-width>"),
    inherited("border-collapse", "separate", "separate | collapse"),
    own("border-end-end-radius", "0", "<length-percentage [0,∞]>{1,2}="),
    own("border-end-start-radius", "0", "<length-percentage [0,∞]>{1,2}="),
    own("border-image-outset", "0", "[ <number [0,∞]> | <length [0,∞]> ]{1,4}="),
    own("border-image-repeat", "stretch", "[ stretch | repeat | round | space ]{1,2}="),
    own("border-image-slice", "100%", "[ <number [0,∞]> | <percentage [0,∞]> ]{1,4}= && fill?"),
    own("border-image-source", "none", "none | <image>"),
    own("border-image-width", "1", "[ <number [0,∞]> | <length-percentage [0,∞]> | auto ]{1,4}="),
    own("border-inline-end-color", "currentcolor", "<color>"),
    own("border-inline-end-style", "none", "<line-style>"),
    own("border-inline-end-width", "medium", "<line-width>"),
    own("border-inline-start-color", "currentcolor", "<color>"),
    own("border-inline-start-style", "none", "<line-style>"),
    own("border-inline-start-width", "medium", "<line-width>"),
    own("border-left-color", "currentcolor", "<color>"),
    own("border-left-style", "none", "<line-style>"),
    own("border-left-width", "medium", "<line-width>"),
    own("border-right-color", "currentcolor", "<color>"),
    own("border-right-style", "none", "<line-style>"),
    own("border-right-width", "medium", "<line-width>"),
    own("border-shape", "none", "none | [ <basic-shape> [ <geometry-box> | half-border-box ]? ]{1,2}"),
    own("border-start-end-radius", "0", "<length-percentage [0,∞]>{1,2}="),
    own("border-start-start-radius", "0", "<length-percentage [0,∞]>{1,2}="),
    own("border-top-color", "currentcolor", "<color>"),
    own("border-top-left-radius", "0", "<length-percentage [0,∞]>{1,2}="),
    own("border-top-right-radius", "0", "<length-percentage [0,∞]>{1,2}="),
    own("border-top-style", "none", "<line-style>"),
    own("border-top-width", "medium", "<line-width>"),
    own("bottom", "auto", "auto | <length-percentage anchor anchor-size>"),
    own("box-decoration-break", "slice", "slice | clone"),
    own("box-shadow", "none", "none | <spread-shadow>#"),
    own("box-sizing", "content-box", "content-box | border-box"),
    own("break-after", "auto", "auto | avoid | avoid-page | page | left | right | recto | verso | avoid-column | column"),
    own("break-before", "auto", "auto | avoid | avoid-page | page | left | right | recto | verso | avoid-column | column"),
    own("break-inside", "auto", "auto | avoid | avoid-page | avoid-column"),
    own("buffered-rendering", "auto", "auto | dynamic | static"),
    inherited("caption-side", "top", "top | bottom"),
    inherited("caret-animation", "auto", "auto | manual"),
    inherited("caret-color", "auto", "auto | <color>"),
    inherited("caret-shape", "auto", "auto | bar | block | underscore"),
    own("clear", "none", "inline-start | inline-end | left | right | both | none"),
    own("clip", "auto", "rect( [ <length> | auto ] , [ <length> | auto ] , [ <length> | auto ] , [ <length> | auto ] ) | rect( [ <length> | auto ] +, [ <length> | auto ] +, [ <length> | auto ] +, [ <length> | auto ] ) | auto"),
    own("clip-path", "none", "none | <url> | <basic-shape> ~border-box | ~border-box <basic-shape> | <basic-shape> || <geometry-box>"),
    inherited("clip-rule", "nonzero", "nonzero | evenodd"),
    inherited("color", "canvastext", "<color>"),
    inherited("color-interpolation", "sRGB", "auto | sRGB | linearRGB"),
    inherited("color-interpolation-filters", "linearRGB", "auto | sRGB | linearRGB"),
    inherited("color-rendering", "auto", "auto | optimizespeed | optimizequality"),
    inherited("color-scheme", "normal", "normal | [ light | dark | <custom-ident !only !normal> ]+ && only?"),
    own("column-count", "auto", "auto | <integer [1,∞]>"),
    own("column-fill", "balance", "auto | balance"),
    own("column-gap", "normal", "normal | <length-percentage [0,∞]>"),
    own("column-height", "auto", "auto | <length [0,∞]>"),
    own("column-rule-break", "normal", "none | normal | intersection"),
    own("column-rule-color", "currentcolor", "<line-color-list> | <auto-line-color-list>"),
    own("column-rule-inset-cap-end", "0", "<inset-value>"),
    own("column-rule-inset-cap-start", "0", "<inset-value>"),
    own("column-rule-inset-junction-end", "0", "<inset-value>"),
    own("column-rule-inset-junction-start", "0", "<inset-value>"),
    own("column-rule-style", "none", "<line-style-list> | <auto-line-style-list>"),
    own("column-rule-visibility-items", "normal", "all | around | between | normal"),
    own("column-rule-width", "medium", "<line-width-list> | <auto-line-width-list>"),
    own("column-span", "none", "none | all"),
    own("column-width", "auto", "auto | <length [0,∞]>"),
    own("column-wrap", "auto", "auto | nowrap | wrap"),
    own("contain", "none", "none | strict | content | [ [ size | inline-size ] || layout || style || paint ]"),
    own("contain-intrinsic-block-size", "none", "auto? [ none | <length [0,∞]> ]"),
    own("contain-intrinsic-height", "none", "auto? [ none | <length [0,∞]> ]"),
    own("contain-intrinsic-inline-size", "none", "auto? [ none | <length [0,∞]> ]"),
    own("contain-intrinsic-width", "none", "auto? [ none | <length [0,∞]> ]"),
    own("container-name", "none", "none | <custom-ident !none !and !not !or>+"),
    own("container-type", "normal", "normal | [ [ size | inline-size ] || scroll-state ]"),
    own("content", "normal", "normal | none | <content-list> [ / <alt-text> ]?"),
    own("content-visibility", "visible", "visible | auto | hidden"),
    own("corner-bottom-left-shape", "round", "<corner-shape-value>"),
    own("corner-bottom-right-shape", "round", "<corner-shape-value>"),
    own("corner-end-end-shape", "round", "<corner-shape-value>"),
    own("corner-end-start-shape", "round", "<corner-shape-value>"),
    own("corner-start-end-shape", "round", "<corner-shape-value>"),
    own("corner-start-start-shape", "round", "<corner-shape-value>"),
    own("corner-top-left-shape", "round", "<corner-shape-value>"),
    own("corner-top-right-shape", "round", "<corner-shape-value>"),
    own("counter-increment", "none", "[ <counter-name> <integer> | <counter-name> +1 ]+ | none"),
    own("counter-reset", "none", "[ <counter-name> <integer> | <counter-name> +0 ]+ | none"),
    own("counter-set", "none", "[ <counter-name> <integer> | <counter-name> +0 ]+ | none"),
    inherited("cursor", "auto", "[ <cursor-image> , ]* <cursor-predefined>"),
    own("cx", "0", "<length-percentage> | <number>"),
    own("cy", "0", "<length-percentage> | <number>"),
    own("d", "none", "none | path( <path-data> )"),
    inherited("direction", "ltr", "ltr | rtl"),
    own("display", "inline", "<display>"),
    inherited("dominant-baseline", "auto", "auto | alphabetic | central | hanging | ideographic | mathematical | middle | text-after-edge | text-before-edge"),
    inherited("dynamic-range-limit", "no-limit", "standard | no-limit | constrained | <dynamic-range-limit-mix()>"),
    inherited("empty-cells", "show", "show | hide"),
    own("field-sizing", "fixed", "fixed | content"),
    inherited("fill", "black", "<paint>"),
    inherited("fill-opacity", "1", "<opacity-value>"),
    inherited("fill-rule", "nonzero", "nonzero | evenodd"),
    own("filter", "none", "none | <filter-value-list>"),
    own("flex-basis", "auto", "auto | content | <length-percentage [0,∞]> | min-content | max-content | fit-content | stretch | <calc-size()>"),
    own("flex-direction", "row", "row | row-reverse | column | column-reverse"),
    own("flex-grow", "0", "<number [0,∞]>"),
    own("flex-line-count", "1", "<integer [1,∞]>"),
    own("flex-shrink", "1", "<number [0,∞]>"),
    own("flex-wrap", "nowrap", "nowrap | wrap | ~wrap? && balance | wrap-reverse && balance?"),
    own("float", "none", "inline-start | inline-end | left | right | none"),
    own("flood-color", "black", "<color>"),
    own("flood-opacity", "1", "<opacity-value>"),
    inherited("font-family", r#""Times New Roman""#, "[ <generic-font-family> | <family> ]#"),
    inherited("font-feature-settings", "normal", "normal | <feature-tag-value>#"),
    inherited("font-kerning", "auto", "auto | normal | none"),
    inherited("font-language-override", "normal", "normal | <string>"),
    inherited("font-optical-sizing", "auto", "auto | none"),
    inherited("font-palette", "normal", "normal | light | dark | <palette-identifier> | <palette-mix()>"),
    inherited("font-size", "medium", "<absolute-size> | <relative-size> | <length-percentage [0,∞]> | math"),
    inherited("font-size-adjust", "none", "none | [ ~ex-height | cap-height | ch-width | ic-width | ic-height ]? [ from-font | <number [0,∞]> ]"),
    inherited("font-stretch", "100%", "normal | <percentage [0,∞]> | ultra-condensed | extra-condensed | condensed | semi-condensed | semi-expanded | expanded | extra-expanded | ultra-expanded"),
    inherited("font-style", "normal", "normal | italic | oblique <angle [-90,90]>?"),
    inherited("font-synthesis-small-caps", "auto", "auto | none"),
    inherited("font-synthesis-style", "auto", "auto | none"),
    inherited("font-synthesis-weight", "auto", "auto | none"),
    inherited("font-variant-alternates", "normal", "normal | [ stylistic( <font-feature-value-name> ) || historical-forms || styleset( <font-feature-value-name># ) || character-variant( <font-feature-value-name># ) || swash( <font-feature-value-name> ) || ornaments( <font-feature-value-name> ) || annotation( <font-feature-value-name> ) ]"),
    inherited("font-variant-caps", "normal", "normal | small-caps | all-small-caps | petite-caps | all-petite-caps | unicase | titling-caps"),
    inherited("font-variant-east-asian", "normal", "normal | [ <east-asian-variant-values> || <east-asian-width-values> || ruby ]"),
    inherited("font-variant-emoji", "normal", "normal | text | emoji | unicode"),
    inherited("font-variant-ligatures", "normal", "normal | none | [ <common-lig-values> || <discretionary-lig-values> || <historical-lig-values> || <contextual-alt-values> ]=written"),
    inherited("font-variant-numeric", "normal", "normal | [ <numeric-figure-values> || <numeric-spacing-values> || <numeric-fraction-values> || ordinal || slashed-zero ]=written"),
    inherited("font-variant-position", "normal", "normal | sub | super"),
    inherited("font-variation-settings", "normal", "normal | [ <opentype-tag> <number> ]#"),
    inherited("font-weight", "normal", "<font-weight-absolute> | bolder | lighter"),
    inherited("forced-color-adjust", "auto", "auto | none | preserve-parent-color"),
    own("frame-sizing", "auto", "auto | content-width | content-height | content-block-size | content-inline-size"),
    own("grid-auto-columns", "auto", "<track-size>+"),
    own("grid-auto-flow", "row", "~row? && dense | row | column && dense?"),
    own("grid-auto-rows", "auto", "<track-size>+"),
    own("grid-column-end", "auto", "<grid-line>"),
    own("grid-column-start", "auto", "<grid-line>"),
    own("grid-row-end", "auto", "<grid-line>"),
    own("grid-row-start", "auto", "<grid-line>"),
    own("grid-template-areas", "none", "none | <string>+"),
    own("grid-template-columns", "none", "none | <track-list> | <auto-track-list> | subgrid <line-name-list>?"),
    own("grid-template-rows", "none", "none | <track-list> | <auto-track-list> | subgrid <line-name-list>?"),
    own("height", "auto", "auto | <length-percentage [0,∞] anchor-size> | <box-size>"),
    inherited("hyphenate-character", "auto", "auto | <string>"),
    inherited("hyphenate-limit-chars", "auto", "[ auto | <integer [1,∞]> ]{1,3}"),
    inherited("hyphens", "manual", "none | manual | auto"),
    inherited("image-orientation", "from-image", "from-image | none"),
    inherited("image-rendering", "auto", "auto | -webkit-optimize-contrast | pixelated | crisp-edges"),
    own("initial-letter", "normal", "normal | <number [1,∞]> <integer [1,∞]> | <number [1,∞]> && [ drop | raise ]?"),
    own("inline-size", "auto", "auto | <length-percentage [0,∞] anchor-size> | <box-size>"),
    own("inset-block-end", "auto", "auto | <length-percentage anchor anchor-size>"),
    own("inset-block-start", "auto", "auto | <length-percentage anchor anchor-size>"),
    own("inset-inline-end", "auto", "auto | <length-percentage anchor anchor-size>"),
    own("inset-inline-start", "auto", "auto | <length-percentage anchor anchor-size>"),
    inherited("interactivity", "auto", "auto | inert"),
    inherited("interest-delay-end", "normal", "normal | <time [0,∞]>"),
    inherited("interest-delay-start", "normal", "normal | <time [0,∞]>"),
    inherited("interpolate-size", "numeric-only", "numeric-only | allow-keywords"),
    own("isolation", "auto", "<isolation-mode>"),
    own("justify-content", "normal", "normal | <content-distribution> | <overflow-position>? [ <content-position> | left | right ]"),
    own("justify-items", "legacy", "normal | stretch | <baseline-position> | <last-baseline> | <overflow-position>? [ <self-position> | left | right ] | legacy | legacy && [ left | right | center ]"),
    own("justify-self", "auto", "auto | normal | <overflow-position>? [ <self-position> | left | right ] | stretch | <baseline-position> | <last-baseline> | anchor-center"),
    own("left", "auto", "auto | <length-percentage anchor anchor-size>"),
    inherited("letter-spacing", "normal", "normal | <length-percentage>"),
    own("lighting-color", "white", "<color>"),
    inherited("line-break", "auto", "auto | loose | normal | strict | anywhere"),
    inherited("line-height", "normal", "normal | <number [0,∞]> | <length-percentage [0,∞]>"),
    inherited("list-style-image", "none", "<image> | none"),
    inherited("list-style-position", "outside", "inside | outside"),
    inherited("list-style-type", "disc", "<counter-style> | <string> | none"),
    own("margin-block-end", "0", "<length-percentage anchor-size> | auto"),
    own("margin-block-start", "0", "<length-percentage anchor-size> | auto"),
    own("margin-bottom", "0", "<length-percentage anchor-size> | auto"),
    own("margin-inline-end", "0", "<length-percentage anchor-size> | auto"),
    own("margin-inline-start", "0", "<length-percentage anchor-size> | auto"),
    own("margin-left", "0", "<length-percentage anchor-size> | auto"),
    own("margin-right", "0", "<length-percentage anchor-size> | auto"),
    own("margin-top", "0", "<length-percentage anchor-size> | auto"),
    own("margin-trim", "none", "none | block | ~block-start ~block-end +block | ~block-end ~block-start +block | block-start | block-end"),
    inherited("marker-end", "none", "none | <url>"),
    inherited("marker-mid", "none", "none | <url>"),
    inherited("marker-start", "none", "none | <url>"),
    own("mask-clip", "border-box", "[ <coord-box> | no-clip ]#"),
    own("mask-composite", "add", "<compositing-operator>#"),
    own("mask-image", "none", "<mask-reference>#"),
    own("mask-mode", "match-source", "<masking-mode>#"),
    own("mask-origin", "border-box", "<coord-box>#"),
    own("mask-repeat", "repeat", "<repeat-style>#"),
    own("mask-size", "auto", "<bg-size>#"),
    own("mask-type", "luminance", "luminance | alpha"),
    inherited("math-depth", "0", "auto-add | add( <integer> ) | <integer>"),
    inherited("math-shift", "normal", "normal | compact"),
    inherited("math-style", "normal", "normal | compact"),
    own("max-block-size", "none", "none | <length-percentage [0,∞] anchor-size> | <box-size-most>"),
    own("max-height", "none", "none | <length-percentage [0,∞] anchor-size> | <box-size-most>"),
    own("max-inline-size", "none", "none | <length-percentage [0,∞] anchor-size> | <box-size-most>"),
    own("max-width", "none", "none | <length-percentage [0,∞] anchor-size> | <box-size-most>"),
    own("min-block-size", "auto", "auto | <length-percentage [0,∞] anchor-size> | <box-size>"),
    own("min-height", "auto", "auto | <length-percentage [0,∞] anchor-size> | <box-size>"),
    own("min-inline-size", "auto", "auto | <length-percentage [0,∞] anchor-size> | <box-size>"),
    own("min-width", "auto", "auto | <length-percentage [0,∞] anchor-size> | <box-size>"),
    own("mix-blend-mode", "normal", "<blend-mode> | plus-lighter"),
    own("object-fit", "fill", "fill | none | contain | cover | scale-down"),
    own("object-position", "50% 50%", "<position>"),
    own("object-view-box", "none", "none | <basic-shape-rect>"),
    own("offset-anchor", "auto", "auto | <position>"),
    own("offset-distance", "0", "<length-percentage>"),
    own("offset-path", "none", "none | <offset-path> ~border-box | ~border-box <offset-path> | <offset-path> || <coord-box>"),
    own("offset-position", "normal", "normal | auto | <position>"),
    own("offset-rotate", "auto", "[ auto | reverse ] || <angle>"),
    own("opacity", "1", "<opacity-value>"),
    own("order", "0", "<integer>"),
    inherited("orphans", "2", "<integer [1,∞]>"),
    own("outline-color", "currentcolor", "-webkit-focus-ring-color | <color>"),
    own("outline-offset", "0", "<length>"),
    own("outline-style", "none", "auto | <outline-line-style>"),
    own("outline-width", "medium", "<line-width>"),
    own("overflow-anchor", "auto", "auto | visible | none"),
    own("overflow-block", "visible", "visible | hidden | clip | scroll | auto | overlay"),
    own("overflow-clip-margin", "0px", "~padding-box && <length> | ~padding-box +0px | [ border-box | content-box ] && [ <length> ]=zeros? | <length>"),
    own("overflow-inline", "visible", "visible | hidden | clip | scroll | auto | overlay"),
    inherited("overflow-wrap", "normal", "normal | break-word | anywhere"),
    own("overflow-x", "visible", "visible | hidden | clip | scroll | auto | overlay"),
    own("overflow-y", "visible", "visible | hidden | clip | scroll | auto | overlay"),
    own("overlay", "none", "none | auto"),
    own("overscroll-behavior-block", "auto", "contain | none | auto | chain"),
    own("overscroll-behavior-inline", "auto", "contain | none | auto | chain"),
    own("overscroll-behavior-x", "auto", "contain | none | auto | chain"),
    own("overscroll-behavior-y", "auto", "contain | none | auto | chain"),
    own("padding-block-end", "0", "<length-percentage [0,∞]>"),
    own("padding-block-start", "0", "<length-percentage [0,∞]>"),
    own("padding-bottom", "0", "<length-percentage [0,∞]>"),
    own("padding-inline-end", "0", "<length-percentage [0,∞]>"),
    own("padding-inline-start", "0", "<length-percentage [0,∞]>"),
    own("padding-left", "0", "<length-percentage [0,∞]>"),
    own("padding-right", "0", "<length-percentage [0,∞]>"),
    own("padding-top", "0", "<length-percentage [0,∞]>"),
    own("page", "auto", "auto | <custom-ident>"),
    own("page-margin-safety", "none", "none | add"),
    own("page-orientation", "upright", "upright | rotate-left | rotate-right"),
    inherited("paint-order", "normal", "normal | [ fill || stroke || markers ]=written"),
    own("perspective", "none", "none | <length [0,∞]>"),
    own("perspective-origin", "50% 50%", "<position>"),
    inherited("pointer-events", "auto", "auto | bounding-box | visiblePainted | visibleFill | visibleStroke | visible | painted | fill | stroke | all | none"),
    own("position", "static", "static | relative | absolute | sticky | fixed"),
    own("position-anchor", "normal", "normal | none | auto | <anchor-name>"),
    own("position-area", "none", "none | <position-area>"),
    own("position-try-fallbacks", "none", "none | [ <dashed-ident> || <try-tactic> | <position-area> ]#"),
    own("position-try-order", "normal", "normal | <try-size>"),
    own("position-visibility", "anchor-visible", "always | [ anchor-valid || anchor-visible || no-overflow ]"),
    inherited("print-color-adjust", "economy", "economy | exact"),
    inherited("quotes", "auto", "auto | none | [ <string> <string> ]+"),
    own("r", "0", "<length-percentage [0,∞]> | <number [0,∞]>"),
    own("reading-flow", "normal", "normal | source-order | flex-visual | flex-flow | grid-rows | grid-columns | grid-order"),
    own("reading-order", "0", "<integer>"),
    own("resize", "none", "none | both | horizontal | vertical | auto | block | inline"),
    own("right", "auto", "auto | <length-percentage anchor anchor-size>"),
    own("rotate", "none", "none | <angle> | [ x | y | ~z | <number>{3} ] && <angle>"),
    own("row-gap", "normal", "normal | <length-percentage [0,∞]>"),
    own("row-rule-break", "normal", "none | normal | intersection"),
    own("row-rule-color", "currentcolor", "<line-color-list> | <auto-line-color-list>"),
    own("row-rule-inset-cap-end", "0", "<inset-value>"),
    own("row-rule-inset-cap-start", "0", "<inset-value>"),
    own("row-rule-inset-junction-end", "0", "<inset-value>"),
    own("row-rule-inset-junction-start", "0", "<inset-value>"),
    own("row-rule-style", "none", "<line-style-list> | <auto-line-style-list>"),
    own("row-rule-visibility-items", "normal", "all | around | between | normal"),
    own("row-rule-width", "medium", "<line-width-list> | <auto-line-width-list>"),
    inherited("ruby-align", "space-around", "start | center | space-between | space-around"),
    inherited("ruby-overhang", "auto", "auto | spaces | none:spaces"),
    inherited("ruby-position", "over", "over | under"),
    own("rule-overlap", "row-over-column", "row-over-column | column-over-row"),
    own("rx", "auto", "auto | <length-percentage [0,∞]> | <number [0,∞]>"),
    own("ry", "auto", "auto | <length-percentage [0,∞]> | <number [0,∞]>"),
    own("scale", "none", "none | <number-or-percentage>{1,2}= | <number-or-percentage>{2} [ <number-or-percentage> ]=one"),
    own("scroll-axis-lock", "auto", "auto | none"),
    own("scroll-behavior", "auto", "auto | smooth"),
    own("scroll-initial-target", "none", "none | nearest"),
    own("scroll-margin-block-end", "0", "<length>"),
    own("scroll-margin-block-start", "0", "<length>"),
    own("scroll-margin-bottom", "0", "<length>"),
    own("scroll-margin-inline-end", "0", "<length>"),
    own("scroll-margin-inline-start", "0", "<length>"),
    own("scroll-margin-left", "0", "<length>"),
    own("scroll-margin-right", "0", "<length>"),
    own("scroll-margin-top", "0", "<length>"),
    own("scroll-marker-group", "none", "none | [ before | after ] [ links | tabs ]?"),
    own("scroll-padding-block-end", "auto", "auto | <length-percentage [0,∞]>"),
    own("scroll-padding-block-start", "auto", "auto | <length-percentage [0,∞]>"),
    own("scroll-padding-bottom", "auto", "auto | <length-percentage [0,∞]>"),
    own("scroll-padding-inline-end", "auto", "auto | <length-percentage [0,∞]>"),
    own("scroll-padding-inline-start", "auto", "auto | <length-percentage [0,∞]>"),
    own("scroll-padding-left", "auto", "auto | <length-percentage [0,∞]>"),
    own("scroll-padding-right", "auto", "auto | <length-percentage [0,∞]>"),
    own("scroll-padding-top", "auto", "auto | <length-percentage [0,∞]>"),
    own("scroll-snap-align", "none", "[ none | start | end | center ]{1,2}="),
    own("scroll-snap-stop", "normal", "normal | always"),
    own("scroll-snap-type", "none", "none | [ x | y | block | inline | both | pair ] [ mandatory | ~proximity ]?"),
    own("scroll-target-group", "none", "none | auto"),
    own("scroll-timeline-axis", "block", "[ block | inline | x | y ]#"),
    own("scroll-timeline-name", "none", "[ none | <dashed-ident> ]#"),
    inherited("scrollbar-color", "auto", "auto | <color>{2}"),
    own("scrollbar-gutter", "auto", "auto | stable && both-edges?"),
    own("scrollbar-width", "auto", "auto | thin | none"),
    own("shape-image-threshold", "0", "<opacity-value>"),
    own("shape-margin", "0", "<length-percentage [0,∞]>"),
    own("shape-outside", "none", "none | <basic-shape> ~margin-box | ~margin-box <basic-shape> | <basic-shape> || <shape-box> | <image>"),
    inherited("shape-rendering", "auto", "auto | optimizeSpeed | crispEdges | geometricPrecision"),
    own("size", "auto", "auto | <length [0,∞]>{1,2} | <page-size> ~portrait? | ~portrait <page-size> | <page-size> && landscape | portrait | landscape"),
    inherited("speak", "normal", "none | normal | spell-out | digits | literal-punctuation | no-punctuation"),
    own("stop-color", "black", "<color>"),
    own("stop-opacity", "1", "<opacity-value>"),
    inherited("stroke", "none", "<paint>"),
    inherited("stroke-dasharray", "none", "none | [ <number [0,∞]> | <length-percentage [0,∞]> ] [ [ , | +, ] [ <number [0,∞]> | <length-percentage [0,∞]> ] ]*"),
    inherited("stroke-dashoffset", "0", "<number> | <length-percentage>"),
    inherited("stroke-linecap", "butt", "butt | round | square"),
    inherited("stroke-linejoin", "miter", "miter | bevel | round"),
    inherited("stroke-miterlimit", "4", "<number [0,∞]>"),
    inherited("stroke-opacity", "1", "<opacity-value>"),
    inherited("stroke-width", "1px", "<number [0,∞]> | <length-percentage [0,∞]>"),
    inherited("tab-size", "8", "<number [0,∞]> | <length [0,∞]>"),
    own("table-layout", "auto", "auto | fixed"),
    inherited("text-align", "start", "start | end | left | right | center | justify | -webkit-auto | -webkit-left | -webkit-right | -webkit-center | -webkit-match-parent"),
    inherited("text-align-last", "auto", "auto | start | end | left | right | center | justify"),
    inherited("text-anchor", "start", "start | middle | end"),
    inherited("text-autospace", "no-autospace", "normal | <autospace>"),
    inherited("text-box-edge", "auto", "auto | <text-edge>"),
    own("text-box-trim", "none", "none | trim-start | trim-end | trim-both"),
    inherited("text-combine-upright", "none", "none | all"),
    own("text-decoration-color", "currentcolor", "<color>"),
    own("text-decoration-inset", "0", "auto | <length-percentage>{1,2}="),
    own("text-decoration-line", "none", "none | [ underline || overline || line-through || blink ] | spelling-error | grammar-error"),
    inherited("text-decoration-skip-ink", "auto", "auto | none | all"),
    own("text-decoration-style", "solid", "solid | double | dotted | dashed | wavy"),
    own("text-decoration-thickness", "auto", "auto | from-font | <length-percentage>"),
    inherited("text-emphasis-color", "currentcolor", "<color>"),
    inherited("text-emphasis-position", "over right", "[ over | under ] && [ right | left ]?"),
    inherited("text-emphasis-style", "none", "none | [ [ filled | open ] || [ dot | circle | double-circle | triangle | sesame ] ] | <string>"),
    inherited("text-fit", "none", "[ none | grow | shrink ] [ consistent | per-line | per-line-all ]? <percentage [0,∞]>?"),
    inherited("text-indent", "0", "<length-percentage> && hanging? && each-line?"),
    inherited("text-justify", "auto", "auto | none | inter-word | inter-character | distribute:inter-character"),
    inherited("text-orientation", "mixed", "mixed | upright | sideways | sideways-right"),
    own("text-overflow", "clip", "clip | ellipsis | <string>"),
    inherited("text-rendering", "auto", "auto | optimizeSpeed | optimizeLegibility | geometricPrecision"),
    inherited("text-shadow", "none", "none | <shadow>#"),
    inherited("text-size-adjust", "auto", "auto | none | <percentage [0,∞]>"),
    inherited("text-spacing-trim", "normal", "<spacing-trim>"),
    inherited("text-transform", "none", "none | [ capitalize | uppercase | lowercase ] | math-auto"),
    inherited("text-underline-offset", "auto", "auto | <length-percentage>"),
    inherited("text-underline-position", "auto", "auto | [ from-font | under ] || [ left | right ]"),
    inherited("text-wrap-mode", "wrap", "wrap | nowrap"),
    inherited("text-wrap-style", "auto", "auto | balance | stable | pretty"),
    own("timeline-scope", "none", "none | <dashed-ident>#"),
    own("timeline-trigger-activation-range-end", "normal", "[ normal | <length-percentage> | <timeline-range-name> [ <length-percentage> ]=end? ]#"),
    own("timeline-trigger-activation-range-start", "normal", "[ normal | <length-percentage> | <timeline-range-name> [ <length-percentage> ]=start? ]#"),
    own("timeline-trigger-active-range-end", "auto", "[ auto | normal | <length-percentage> | <timeline-range-name> [ <length-percentage> ]=end? ]#"),
    own("timeline-trigger-active-range-start", "auto", "[ auto | normal | <length-percentage> | <timeline-range-name> [ <length-percentage> ]=start? ]#"),
    own("timeline-trigger-name", "none", "none | <dashed-ident>#"),
    own("timeline-trigger-source", "auto", "[ none | auto | <dashed-ident> | <scroll()> | <view()> ]#"),
    own("top", "auto", "auto | <length-percentage anchor anchor-size>"),
    own("touch-action", "auto", "auto | none | [ [ pan-x | pan-left | pan-right ] || [ pan-y | pan-up | pan-down ] || pinch-zoom ] | manipulation"),
    own("transform", "none", "none | <transform-list>"),
    own("transform-box", "view-box", "content-box | border-box | fill-box | stroke-box | view-box"),
    own("transform-origin", "50% 50%", "<transform-origin>"),
    own("transform-style", "flat", "flat | preserve-3d"),
    own("transition-behavior", "normal", "<transition-behavior-value>#"),
    own("transition-delay", "0s", "<time>#"),
    own("transition-duration", "0s", "<time [0,∞]>#"),
    own("transition-property", "all", "none | <single-transition-property>#"),
    own("transition-timing-function", "ease", "<easing-function>#"),
    own("translate", "none", "none | <length-percentage> [ <length-percentage> [ <length> ]=zeros? ]=zeros?"),
    own("trigger-scope", "none", "none | all | <dashed-ident>#"),
    own("unicode-bidi", "normal", "normal | embed | isolate | bidi-override | isolate-override | plaintext | -webkit-isolate | -webkit-isolate-override | -webkit-plaintext"),
    inherited("user-select", "auto", "auto | text | none | all"),
    own("vector-effect", "none", "none | non-scaling-stroke"),
    own("vertical-align", "baseline", "baseline | sub | super | top | text-top | middle | bottom | text-bottom | <length-percentage> | -webkit-baseline-middle"),
    own("view-timeline-axis", "block", "[ block | inline | x | y ]#"),
    own("view-timeline-inset", "auto", "[ [ auto | <length-percentage> ]{1,2}= ]#"),
    own("view-timeline-name", "none", "[ none | <dashed-ident> ]#"),
    own("view-transition-class", "none", "none | <custom-ident !none>+"),
    own("view-transition-group", "normal", "normal | contain | nearest | <custom-ident>"),
    own("view-transition-name", "none", "none | <custom-ident !auto>"),
    own("view-transition-scope", "none", "none | all"),
    inherited("visibility", "visible", "visible | hidden | collapse"),
    inherited("white-space-collapse", "collapse", "collapse | preserve | preserve-breaks | break-spaces"),
    inherited("widows", "2", "<integer [1,∞]>"),
    own("width", "auto", "auto | <length-percentage [0,∞] anchor-size> | <box-size>"),
    own("will-change", "auto", "auto | <animateable-feature>#"),
    inherited("window-drag", "none", "none | move"),
    inherited("word-break", "normal", "normal | break-all | keep-all | auto-phrase | break-word"),
    inherited("word-spacing", "normal", "normal | <length-percentage>"),
    inherited("writing-mode", "horizontal-tb", "horizontal-tb | vertical-rl | vertical-lr | sideways-rl | sideways-lr | lr-tb | rl-tb | tb-rl | lr | rl | tb"),
    own("x", "0", "<length-percentage> | <number>"),
    own("y", "0", "<length-percentage> | <number>"),
    own("z-index", "auto", "auto | <integer>"),
    own("zoom", "1", "normal | <number [0,∞]> | <percentage [0,∞]>"),
];

use Fill::{
    Background, Flex, Font, Greedy, Grid, Insets, Layers, Lines, Pair, Parts, Radius, Ranges,
    Sides, Synthesis, Transition,
};

const fn shorthand(
    name: &'static str,
    fill: Fill,
    times: u8,
    syntax: &'static str,
    longhands: &'static [&'static str],
) -> Shorthand {
    Shorthand {
        name,
        longhands,
        fill,
        times,
        syntax,
    }
}

/// In the order of their names.
#[rustfmt::skip]
pub const SHORTHANDS: &[Shorthand] = &[
    shorthand("-webkit-border-radius", Radius, 1, "<radii>", &[
        "border-top-left-radius", "border-top-right-radius", "border-bottom-right-radius", "border-bottom-left-radius",
    ]),
    shorthand("-webkit-mask-box-image", Greedy, 1, "<'-webkit-mask-box-image-source'> || <'-webkit-mask-box-image-slice'> [ / <'-webkit-mask-box-image-width'> [ / <'-webkit-mask-box-image-outset'> ]? | / / <'-webkit-mask-box-image-outset'> ]? || <'-webkit-mask-box-image-repeat'>", &[
        "-webkit-mask-box-image-source", "-webkit-mask-box-image-slice", "-webkit-mask-box-image-width",
        "-webkit-mask-box-image-outset", "-webkit-mask-box-image-repeat",
    ]),
    shorthand("-webkit-text-stroke", Greedy, 1, "<'-webkit-text-stroke-width'> || <'-webkit-text-stroke-color'>", &[
        "-webkit-text-stroke-width", "-webkit-text-stroke-color",
    ]),
    // css-cascade-5 §3.2: its longhands are all but `direction` and `unicode-bidi`, and only a CSS-wide keyword is its value.
    shorthand("all", Parts, 1, "initial", &[]),
    shorthand("animation", Layers, 1, "[ <'animation-duration'#> || <'animation-timing-function'#> || <'animation-delay'#> || <'animation-iteration-count'#> || <'animation-direction'#> || <'animation-fill-mode'#> || <'animation-play-state'#> || <'animation-name'#> ]#", &[
        "animation-duration", "animation-timing-function", "animation-delay", "animation-iteration-count",
        "animation-direction", "animation-fill-mode", "animation-play-state", "animation-name", "animation-timeline",
        "animation-range-start", "animation-range-end",
    ]),
    shorthand("animation-range", Ranges, 1, "[ <'animation-range-start'#> <'animation-range-end'#>? ]#", &[
        "animation-range-start", "animation-range-end",
    ]),
    shorthand("background", Background, 1, "[ <'background-image'#> || <background-place> [ / <'background-size'#> ]? || <'background-repeat'#> || <'background-attachment'#> || <'background-origin'#> || <'background-clip'#> || <'background-color'> ]#", &[
        "background-image", "background-position-x", "background-position-y", "background-size", "background-repeat",
        "background-attachment", "background-origin", "background-clip", "background-color",
    ]),
    shorthand("background-position", Layers, 1, "<background-place>#", &[
        "background-position-x", "background-position-y",
    ]),
    shorthand("border", Parts, 4, "<'border-top-width'> || <'border-top-style'> || <'border-top-color'>", &[
        "border-top-width", "border-top-style", "border-top-color", "border-right-width", "border-right-style",
        "border-right-color", "border-bottom-width", "border-bottom-style", "border-bottom-color",
        "border-left-width", "border-left-style", "border-left-color", "border-image-source", "border-image-slice",
        "border-image-width", "border-image-outset", "border-image-repeat",
    ]),
    shorthand("border-block", Parts, 2, "<'border-block-start-width'> || <'border-block-start-style'> || <'border-block-start-color'>", &[
        "border-block-start-width", "border-block-start-style", "border-block-start-color", "border-block-end-width",
        "border-block-end-style", "border-block-end-color",
    ]),
    shorthand("border-block-color", Pair, 1, "<'border-block-start-color'> <'border-block-end-color'>?", &[
        "border-block-start-color", "border-block-end-color",
    ]),
    shorthand("border-block-end", Greedy, 1, "<'border-block-end-width'> || <'border-block-end-style'> || <'border-block-end-color'>", &[
        "border-block-end-width", "border-block-end-style", "border-block-end-color",
    ]),
    shorthand("border-block-start", Greedy, 1, "<'border-block-start-width'> || <'border-block-start-style'> || <'border-block-start-color'>", &[
        "border-block-start-width", "border-block-start-style", "border-block-start-color",
    ]),
    shorthand("border-block-style", Pair, 1, "<'border-block-start-style'> <'border-block-end-style'>?", &[
        "border-block-start-style", "border-block-end-style",
    ]),
    shorthand("border-block-width", Pair, 1, "<'border-block-start-width'> <'border-block-end-width'>?", &[
        "border-block-start-width", "border-block-end-width",
    ]),
    shorthand("border-bottom", Parts, 1, "<'border-bottom-width'> || <'border-bottom-style'> || <'border-bottom-color'>", &[
        "border-bottom-width", "border-bottom-style", "border-bottom-color",
    ]),
    shorthand("border-color", Sides, 1, "<'border-top-color'>{1,4}", &[
        "border-top-color", "border-right-color", "border-bottom-color", "border-left-color",
    ]),
    shorthand("border-image", Parts, 1, "<'border-image-source'> || <'border-image-slice'> [ / <'border-image-width'> [ / <'border-image-outset'> ]? | / / <'border-image-outset'> ]? || <'border-image-repeat'>", &[
        "border-image-source", "border-image-slice", "border-image-width", "border-image-outset",
        "border-image-repeat",
    ]),
    shorthand("border-inline", Parts, 2, "<'border-inline-start-width'> || <'border-inline-start-style'> || <'border-inline-start-color'>", &[
        "border-inline-start-width", "border-inline-start-style", "border-inline-start-color",
        "border-inline-end-width", "border-inline-end-style", "border-inline-end-color",
    ]),
    shorthand("border-inline-color", Pair, 1, "<'border-inline-start-color'> <'border-inline-end-color'>?", &[
        "border-inline-start-color", "border-inline-end-color",
    ]),
    shorthand("border-inline-end", Greedy, 1, "<'border-inline-end-width'> || <'border-inline-end-style'> || <'border-inline-end-color'>", &[
        "border-inline-end-width", "border-inline-end-style", "border-inline-end-color",
    ]),
    shorthand("border-inline-start", Greedy, 1, "<'border-inline-start-width'> || <'border-inline-start-style'> || <'border-inline-start-color'>", &[
        "border-inline-start-width", "border-inline-start-style", "border-inline-start-color",
    ]),
    shorthand("border-inline-style", Pair, 1, "<'border-inline-start-style'> <'border-inline-end-style'>?", &[
        "border-inline-start-style", "border-inline-end-style",
    ]),
    shorthand("border-inline-width", Pair, 1, "<'border-inline-start-width'> <'border-inline-end-width'>?", &[
        "border-inline-start-width", "border-inline-end-width",
    ]),
    shorthand("border-left", Parts, 1, "<'border-left-width'> || <'border-left-style'> || <'border-left-color'>", &[
        "border-left-width", "border-left-style", "border-left-color",
    ]),
    shorthand("border-radius", Radius, 1, "<radii>", &[
        "border-top-left-radius", "border-top-right-radius", "border-bottom-right-radius", "border-bottom-left-radius",
    ]),
    shorthand("border-right", Parts, 1, "<'border-right-width'> || <'border-right-style'> || <'border-right-color'>", &[
        "border-right-width", "border-right-style", "border-right-color",
    ]),
    shorthand("border-spacing", Pair, 1, "<'-webkit-border-horizontal-spacing'> <'-webkit-border-vertical-spacing'>?", &[
        "-webkit-border-horizontal-spacing", "-webkit-border-vertical-spacing",
    ]),
    shorthand("border-style", Sides, 1, "<'border-top-style'>{1,4}", &[
        "border-top-style", "border-right-style", "border-bottom-style", "border-left-style",
    ]),
    shorthand("border-top", Parts, 1, "<'border-top-width'> || <'border-top-style'> || <'border-top-color'>", &[
        "border-top-width", "border-top-style", "border-top-color",
    ]),
    shorthand("border-width", Sides, 1, "<'border-top-width'>{1,4}", &[
        "border-top-width", "border-right-width", "border-bottom-width", "border-left-width",
    ]),
    shorthand("column-rule", Layers, 1, "[ 'column-rule-width'[ <line-width> ] || 'column-rule-style'[ <line-style> ] || 'column-rule-color'[ <color> ] ]#", &[
        "column-rule-width", "column-rule-style", "column-rule-color",
    ]),
    shorthand("column-rule-inset", Insets, 1, "<'column-rule-inset-cap-start'> <'column-rule-inset-cap-end'>? [ / <'column-rule-inset-junction-start'> <'column-rule-inset-junction-end'>? ]?", &[
        "column-rule-inset-cap-start", "column-rule-inset-cap-end", "column-rule-inset-junction-start",
        "column-rule-inset-junction-end",
    ]),
    shorthand("column-rule-inset-cap", Pair, 1, "<'column-rule-inset-cap-start'> <'column-rule-inset-cap-end'>?", &[
        "column-rule-inset-cap-start", "column-rule-inset-cap-end",
    ]),
    shorthand("column-rule-inset-end", Pair, 1, "<'column-rule-inset-cap-end'>", &[
        "column-rule-inset-cap-end", "column-rule-inset-junction-end",
    ]),
    shorthand("column-rule-inset-junction", Pair, 1, "<'column-rule-inset-junction-start'> <'column-rule-inset-junction-end'>?", &[
        "column-rule-inset-junction-start", "column-rule-inset-junction-end",
    ]),
    shorthand("column-rule-inset-start", Pair, 1, "<'column-rule-inset-cap-start'>", &[
        "column-rule-inset-cap-start", "column-rule-inset-junction-start",
    ]),
    shorthand("columns", Parts, 1, "[ <'column-width'> || <'column-count'> ] [ / <'column-height'> ]?", &[
        "column-width", "column-count", "column-height", "column-wrap",
    ]),
    shorthand("contain-intrinsic-size", Pair, 1, "<'contain-intrinsic-width'> <'contain-intrinsic-height'>?", &[
        "contain-intrinsic-width", "contain-intrinsic-height",
    ]),
    shorthand("container", Parts, 1, "<'container-name'> [ / <'container-type'> ]?", &[
        "container-name", "container-type",
    ]),
    shorthand("corner-block-end-shape", Pair, 1, "<'corner-end-start-shape'> <'corner-end-end-shape'>?", &[
        "corner-end-start-shape", "corner-end-end-shape",
    ]),
    shorthand("corner-block-start-shape", Pair, 1, "<'corner-start-start-shape'> <'corner-start-end-shape'>?", &[
        "corner-start-start-shape", "corner-start-end-shape",
    ]),
    shorthand("corner-bottom-shape", Pair, 1, "<'corner-bottom-left-shape'> <'corner-bottom-right-shape'>?", &[
        "corner-bottom-left-shape", "corner-bottom-right-shape",
    ]),
    shorthand("corner-inline-end-shape", Pair, 1, "<'corner-start-end-shape'> <'corner-end-end-shape'>?", &[
        "corner-start-end-shape", "corner-end-end-shape",
    ]),
    shorthand("corner-inline-start-shape", Pair, 1, "<'corner-start-start-shape'> <'corner-end-start-shape'>?", &[
        "corner-start-start-shape", "corner-end-start-shape",
    ]),
    shorthand("corner-left-shape", Pair, 1, "<'corner-top-left-shape'> <'corner-bottom-left-shape'>?", &[
        "corner-top-left-shape", "corner-bottom-left-shape",
    ]),
    shorthand("corner-right-shape", Pair, 1, "<'corner-top-right-shape'> <'corner-bottom-right-shape'>?", &[
        "corner-top-right-shape", "corner-bottom-right-shape",
    ]),
    shorthand("corner-shape", Sides, 1, "<'corner-top-left-shape'>{1,4}", &[
        "corner-top-left-shape", "corner-top-right-shape", "corner-bottom-right-shape", "corner-bottom-left-shape",
    ]),
    shorthand("corner-top-shape", Pair, 1, "<'corner-top-left-shape'> <'corner-top-right-shape'>?", &[
        "corner-top-left-shape", "corner-top-right-shape",
    ]),
    shorthand("flex", Flex, 1, "none | [ <'flex-grow'> <'flex-shrink'>? || <'flex-basis'> ]", &[
        "flex-grow", "flex-shrink", "flex-basis",
    ]),
    shorthand("flex-flow", Parts, 1, "<'flex-direction'> || <'flex-wrap'>", &[
        "flex-direction", "flex-wrap",
    ]),
    shorthand("font", Font, 1, "[ <'font-style'> || 'font-variant-caps'[ normal | small-caps ] || <'font-weight'> || 'font-stretch'[ normal | ultra-condensed | extra-condensed | condensed | semi-condensed | semi-expanded | expanded | extra-expanded | ultra-expanded ] ]? <'font-size'> [ / <'line-height'> ]? <'font-family'> | caption | icon | menu | message-box | small-caption | status-bar | -webkit-mini-control | -webkit-small-control | -webkit-control", &[
        "font-style", "font-variant-ligatures", "font-variant-caps", "font-variant-numeric",
        "font-variant-east-asian", "font-variant-alternates", "font-variant-position", "font-variant-emoji",
        "font-weight", "font-stretch", "font-size", "line-height", "font-family", "font-optical-sizing",
        "font-size-adjust", "font-kerning", "font-feature-settings", "font-variation-settings",
        "font-language-override",
    ]),
    shorthand("font-synthesis", Synthesis, 1, "none | [ weight || style || small-caps ]", &[
        "font-synthesis-weight", "font-synthesis-style", "font-synthesis-small-caps",
    ]),
    shorthand("font-variant", Parts, 1, "normal | 'font-variant-ligatures'[ none ] | [ 'font-variant-ligatures'[ <common-lig-values> ] || 'font-variant-ligatures'[ <discretionary-lig-values> ] || 'font-variant-ligatures'[ <historical-lig-values> ] || 'font-variant-ligatures'[ <contextual-alt-values> ] || 'font-variant-caps'[ small-caps | all-small-caps | petite-caps | all-petite-caps | unicase | titling-caps ] || 'font-variant-alternates'[ stylistic( <custom-ident> ) ] || 'font-variant-alternates'[ historical-forms ] || 'font-variant-alternates'[ styleset( <custom-ident># ) ] || 'font-variant-alternates'[ character-variant( <custom-ident># ) ] || 'font-variant-alternates'[ swash( <custom-ident> ) ] || 'font-variant-alternates'[ ornaments( <custom-ident> ) ] || 'font-variant-alternates'[ annotation( <custom-ident> ) ] || 'font-variant-numeric'[ <numeric-figure-values> ] || 'font-variant-numeric'[ <numeric-spacing-values> ] || 'font-variant-numeric'[ <numeric-fraction-values> ] || 'font-variant-numeric'[ ordinal ] || 'font-variant-numeric'[ slashed-zero ] || 'font-variant-east-asian'[ <east-asian-variant-values> ] || 'font-variant-east-asian'[ <east-asian-width-values> ] || 'font-variant-east-asian'[ ruby ] || 'font-variant-position'[ sub | super ] || 'font-variant-emoji'[ text | emoji | unicode ] ]", &[
        "font-variant-ligatures", "font-variant-numeric", "font-variant-east-asian", "font-variant-caps",
        "font-variant-alternates", "font-variant-position", "font-variant-emoji",
    ]),
    shorthand("gap", Pair, 1, "<'row-gap'> <'column-gap'>?", &[
        "row-gap", "column-gap",
    ]),
    shorthand("grid", Grid, 1, "none | <'grid-template-rows'> / <'grid-template-columns'> | 'grid-template-rows'[ [ [ <line-names> ]=empty? <string> <track-size>? [ <line-names> ]=empty? ]+ ] [ / 'grid-template-columns'[ [ [ <line-names> ]=empty? <track-size> ]+ [ <line-names> ]=empty? ] ]? | <'grid-template-rows'> / 'grid-auto-flow'[ auto-flow:column && dense? ] <'grid-auto-columns'>? | 'grid-auto-flow'[ auto-flow:row && dense? ] <'grid-auto-rows'>? / <'grid-template-columns'>", &[
        "grid-template-rows", "grid-template-columns", "grid-template-areas", "grid-auto-flow", "grid-auto-columns",
        "grid-auto-rows",
    ]),
    shorthand("grid-area", Lines, 1, "<'grid-row-start'> [ / <'grid-column-start'> [ / <'grid-row-end'> [ / <'grid-column-end'> ]? ]? ]?", &[
        "grid-row-start", "grid-column-start", "grid-row-end", "grid-column-end",
    ]),
    shorthand("grid-column", Lines, 1, "<'grid-column-start'> [ / <'grid-column-end'> ]?", &[
        "grid-column-start", "grid-column-end",
    ]),
    shorthand("grid-row", Lines, 1, "<'grid-row-start'> [ / <'grid-row-end'> ]?", &[
        "grid-row-start", "grid-row-end",
    ]),
    shorthand("grid-template", Grid, 1, "none | <'grid-template-rows'> / <'grid-template-columns'> | 'grid-template-rows'[ [ [ <line-names> ]=empty? <string> <track-size>? [ <line-names> ]=empty? ]+ ] [ / 'grid-template-columns'[ [ [ <line-names> ]=empty? <track-size> ]+ [ <line-names> ]=empty? ] ]?", &[
        "grid-template-rows", "grid-template-columns", "grid-template-areas",
    ]),
    shorthand("inset", Sides, 1, "<'top'>{1,4}", &[
        "top", "right", "bottom", "left",
    ]),
    shorthand("inset-block", Pair, 1, "<'inset-block-start'> <'inset-block-end'>?", &[
        "inset-block-start", "inset-block-end",
    ]),
    shorthand("inset-inline", Pair, 1, "<'inset-inline-start'> <'inset-inline-end'>?", &[
        "inset-inline-start", "inset-inline-end",
    ]),
    shorthand("interest-delay", Pair, 1, "<'interest-delay-start'> <'interest-delay-end'>?", &[
        "interest-delay-start", "interest-delay-end",
    ]),
    shorthand("list-style", Greedy, 1, "<'list-style-position'> || <'list-style-type'> || <'list-style-image'>", &[
        "list-style-position", "list-style-image", "list-style-type",
    ]),
    shorthand("margin", Sides, 1, "<'margin-top'>{1,4}", &[
        "margin-top", "margin-right", "margin-bottom", "margin-left",
    ]),
    shorthand("margin-block", Pair, 1, "<'margin-block-start'> <'margin-block-end'>?", &[
        "margin-block-start", "margin-block-end",
    ]),
    shorthand("margin-inline", Pair, 1, "<'margin-inline-start'> <'margin-inline-end'>?", &[
        "margin-inline-start", "margin-inline-end",
    ]),
    shorthand("marker", Sides, 1, "<'marker-start'>", &[
        "marker-start", "marker-mid", "marker-end",
    ]),
    shorthand("mask", Background, 1, "[ <'mask-image'#> || <mask-place> [ / <'mask-size'#> ]? || <'mask-repeat'#> || <'mask-origin'#> || <'mask-clip'#> || <'mask-composite'#> || <'mask-mode'#> ]#", &[
        "mask-image", "-webkit-mask-position-x", "-webkit-mask-position-y", "mask-size", "mask-repeat", "mask-origin",
        "mask-clip", "mask-composite", "mask-mode",
    ]),
    shorthand("mask-position", Layers, 1, "<mask-position-place>#", &[
        "-webkit-mask-position-x", "-webkit-mask-position-y",
    ]),
    shorthand("offset", Parts, 1, "[ <'offset-position'>? <'offset-path'> [ <'offset-distance'> || <'offset-rotate'> ]? | <'offset-position'> ] [ / <'offset-anchor'> ]?", &[
        "offset-position", "offset-path", "offset-distance", "offset-rotate", "offset-anchor",
    ]),
    shorthand("outline", Greedy, 1, "<'outline-width'> || <'outline-style'> || <'outline-color'>", &[
        "outline-width", "outline-style", "outline-color",
    ]),
    shorthand("overflow", Pair, 1, "<'overflow-x'> <'overflow-y'>?", &[
        "overflow-x", "overflow-y",
    ]),
    shorthand("overscroll-behavior", Pair, 1, "<'overscroll-behavior-x'> <'overscroll-behavior-y'>?", &[
        "overscroll-behavior-x", "overscroll-behavior-y",
    ]),
    shorthand("padding", Sides, 1, "<'padding-top'>{1,4}", &[
        "padding-top", "padding-right", "padding-bottom", "padding-left",
    ]),
    shorthand("padding-block", Pair, 1, "<'padding-block-start'> <'padding-block-end'>?", &[
        "padding-block-start", "padding-block-end",
    ]),
    shorthand("padding-inline", Pair, 1, "<'padding-inline-start'> <'padding-inline-end'>?", &[
        "padding-inline-start", "padding-inline-end",
    ]),
    shorthand("place-content", Pair, 1, "<'align-content'> <'justify-content'>?", &[
        "align-content", "justify-content",
    ]),
    shorthand("place-items", Pair, 1, "<'align-items'> <'justify-items'>?", &[
        "align-items", "justify-items",
    ]),
    shorthand("place-self", Pair, 1, "<'align-self'> <'justify-self'>?", &[
        "align-self", "justify-self",
    ]),
    shorthand("position-try", Parts, 1, "<'position-try-order'>? <'position-try-fallbacks'>", &[
        "position-try-order", "position-try-fallbacks",
    ]),
    shorthand("row-rule", Layers, 1, "[ 'row-rule-width'[ <line-width> ] || 'row-rule-style'[ <line-style> ] || 'row-rule-color'[ <color> ] ]#", &[
        "row-rule-width", "row-rule-style", "row-rule-color",
    ]),
    shorthand("row-rule-inset", Insets, 1, "<'row-rule-inset-cap-start'> <'row-rule-inset-cap-end'>? [ / <'row-rule-inset-junction-start'> <'row-rule-inset-junction-end'>? ]?", &[
        "row-rule-inset-cap-start", "row-rule-inset-cap-end", "row-rule-inset-junction-start",
        "row-rule-inset-junction-end",
    ]),
    shorthand("row-rule-inset-cap", Pair, 1, "<'row-rule-inset-cap-start'> <'row-rule-inset-cap-end'>?", &[
        "row-rule-inset-cap-start", "row-rule-inset-cap-end",
    ]),
    shorthand("row-rule-inset-end", Pair, 1, "<'row-rule-inset-cap-end'>", &[
        "row-rule-inset-cap-end", "row-rule-inset-junction-end",
    ]),
    shorthand("row-rule-inset-junction", Pair, 1, "<'row-rule-inset-junction-start'> <'row-rule-inset-junction-end'>?", &[
        "row-rule-inset-junction-start", "row-rule-inset-junction-end",
    ]),
    shorthand("row-rule-inset-start", Pair, 1, "<'row-rule-inset-cap-start'>", &[
        "row-rule-inset-cap-start", "row-rule-inset-junction-start",
    ]),
    shorthand("rule", Layers, 2, "[ 'column-rule-width'[ <line-width> ] || 'column-rule-style'[ <line-style> ] || 'column-rule-color'[ <color> ] ]#", &[
        "column-rule-width", "column-rule-style", "column-rule-color", "row-rule-width", "row-rule-style",
        "row-rule-color",
    ]),
    shorthand("rule-break", Parts, 2, "<'column-rule-break'>", &[
        "column-rule-break", "row-rule-break",
    ]),
    shorthand("rule-color", Parts, 2, "<'column-rule-color'>", &[
        "column-rule-color", "row-rule-color",
    ]),
    shorthand("rule-inset", Insets, 2, "<'column-rule-inset-cap-start'> <'column-rule-inset-cap-end'>? [ / <'column-rule-inset-junction-start'> <'column-rule-inset-junction-end'>? ]?", &[
        "column-rule-inset-cap-start", "column-rule-inset-cap-end", "column-rule-inset-junction-start",
        "column-rule-inset-junction-end", "row-rule-inset-cap-start", "row-rule-inset-cap-end",
        "row-rule-inset-junction-start", "row-rule-inset-junction-end",
    ]),
    shorthand("rule-inset-cap", Pair, 2, "<'row-rule-inset-cap-start'> <'row-rule-inset-cap-end'>?", &[
        "row-rule-inset-cap-start", "row-rule-inset-cap-end", "column-rule-inset-cap-start",
        "column-rule-inset-cap-end",
    ]),
    shorthand("rule-inset-end", Pair, 2, "<'column-rule-inset-cap-end'>", &[
        "column-rule-inset-cap-end", "column-rule-inset-junction-end", "row-rule-inset-cap-end",
        "row-rule-inset-junction-end",
    ]),
    shorthand("rule-inset-junction", Pair, 2, "<'row-rule-inset-junction-start'> <'row-rule-inset-junction-end'>?", &[
        "row-rule-inset-junction-start", "row-rule-inset-junction-end", "column-rule-inset-junction-start",
        "column-rule-inset-junction-end",
    ]),
    shorthand("rule-inset-start", Pair, 2, "<'column-rule-inset-cap-start'>", &[
        "column-rule-inset-cap-start", "column-rule-inset-junction-start", "row-rule-inset-cap-start",
        "row-rule-inset-junction-start",
    ]),
    shorthand("rule-style", Parts, 2, "<'column-rule-style'>", &[
        "column-rule-style", "row-rule-style",
    ]),
    shorthand("rule-visibility-items", Parts, 2, "<'column-rule-visibility-items'>", &[
        "column-rule-visibility-items", "row-rule-visibility-items",
    ]),
    shorthand("rule-width", Parts, 2, "<'column-rule-width'>", &[
        "column-rule-width", "row-rule-width",
    ]),
    shorthand("scroll-margin", Sides, 1, "<'scroll-margin-top'>{1,4}", &[
        "scroll-margin-top", "scroll-margin-right", "scroll-margin-bottom", "scroll-margin-left",
    ]),
    shorthand("scroll-margin-block", Pair, 1, "<'scroll-margin-block-start'> <'scroll-margin-block-end'>?", &[
        "scroll-margin-block-start", "scroll-margin-block-end",
    ]),
    shorthand("scroll-margin-inline", Pair, 1, "<'scroll-margin-inline-start'> <'scroll-margin-inline-end'>?", &[
        "scroll-margin-inline-start", "scroll-margin-inline-end",
    ]),
    shorthand("scroll-padding", Sides, 1, "<'scroll-padding-top'>{1,4}", &[
        "scroll-padding-top", "scroll-padding-right", "scroll-padding-bottom", "scroll-padding-left",
    ]),
    shorthand("scroll-padding-block", Pair, 1, "<'scroll-padding-block-start'> <'scroll-padding-block-end'>?", &[
        "scroll-padding-block-start", "scroll-padding-block-end",
    ]),
    shorthand("scroll-padding-inline", Pair, 1, "<'scroll-padding-inline-start'> <'scroll-padding-inline-end'>?", &[
        "scroll-padding-inline-start", "scroll-padding-inline-end",
    ]),
    shorthand("scroll-timeline", Layers, 1, "[ <'scroll-timeline-name'#> <'scroll-timeline-axis'#>? ]#", &[
        "scroll-timeline-name", "scroll-timeline-axis",
    ]),
    shorthand("text-box", Parts, 1, "normal | <'text-box-trim'> || <'text-box-edge'>", &[
        "text-box-trim", "text-box-edge",
    ]),
    shorthand("text-decoration", Greedy, 1, "<'text-decoration-line'> || <'text-decoration-thickness'> || <'text-decoration-style'> || <'text-decoration-color'>", &[
        "text-decoration-line", "text-decoration-thickness", "text-decoration-style", "text-decoration-color",
    ]),
    shorthand("text-emphasis", Greedy, 1, "<'text-emphasis-style'> || <'text-emphasis-color'>", &[
        "text-emphasis-style", "text-emphasis-color",
    ]),
    shorthand("text-wrap", Greedy, 1, "<'text-wrap-mode'> || <'text-wrap-style'>", &[
        "text-wrap-mode", "text-wrap-style",
    ]),
    shorthand("timeline-trigger", Ranges, 1, "none | [ 'timeline-trigger-name'[ <dashed-ident> ] <'timeline-trigger-source'#> [ <'timeline-trigger-activation-range-start'#> <'timeline-trigger-activation-range-end'#>? [ / <'timeline-trigger-active-range-start'#> <'timeline-trigger-active-range-end'#>? ]? ]? ]#", &[
        "timeline-trigger-name", "timeline-trigger-source", "timeline-trigger-activation-range-start",
        "timeline-trigger-activation-range-end", "timeline-trigger-active-range-start",
        "timeline-trigger-active-range-end",
    ]),
    shorthand("timeline-trigger-activation-range", Ranges, 1, "[ <'timeline-trigger-activation-range-start'#> <'timeline-trigger-activation-range-end'#>? ]#", &[
        "timeline-trigger-activation-range-start", "timeline-trigger-activation-range-end",
    ]),
    shorthand("timeline-trigger-active-range", Ranges, 1, "[ <'timeline-trigger-active-range-start'#> <'timeline-trigger-active-range-end'#>? ]#", &[
        "timeline-trigger-active-range-start", "timeline-trigger-active-range-end",
    ]),
    shorthand("transition", Transition, 1, "[ <'transition-behavior'#> || <'transition-duration'#> || <'transition-timing-function'#> || <'transition-delay'#> || 'transition-property'[ none | <single-transition-property> ] ]#", &[
        "transition-behavior", "transition-duration", "transition-timing-function", "transition-delay",
        "transition-property",
    ]),
    shorthand("view-timeline", Layers, 1, "[ <'view-timeline-name'#> [ <'view-timeline-axis'#> || <'view-timeline-inset'#> ]? ]#", &[
        "view-timeline-name", "view-timeline-axis", "view-timeline-inset",
    ]),
    shorthand("white-space", Parts, 1, "'white-space-collapse'[ normal:collapse ] 'text-wrap-mode'[ +wrap ] | 'white-space-collapse'[ pre:preserve ] 'text-wrap-mode'[ +nowrap ] | 'white-space-collapse'[ pre-wrap:preserve ] 'text-wrap-mode'[ +wrap ] | 'white-space-collapse'[ pre-line:preserve-breaks ] 'text-wrap-mode'[ +wrap ] | <'white-space-collapse'> || <'text-wrap-mode'>", &[
        "white-space-collapse", "text-wrap-mode",
    ]),
];

/// Names that stand for another property's.
#[rustfmt::skip]
pub const ALIASES: &[(&str, &str)] = &[
    ("-epub-caption-side", "caption-side"),
    ("-epub-text-combine", "-webkit-text-combine"),
    ("-epub-text-emphasis", "text-emphasis"),
    ("-epub-text-emphasis-color", "text-emphasis-color"),
    ("-epub-text-emphasis-style", "text-emphasis-style"),
    ("-epub-text-orientation", "-webkit-text-orientation"),
    ("-epub-text-transform", "text-transform"),
    ("-epub-word-break", "word-break"),
    ("-epub-writing-mode", "-webkit-writing-mode"),
    ("-webkit-align-content", "align-content"),
    ("-webkit-align-items", "align-items"),
    ("-webkit-align-self", "align-self"),
    ("-webkit-animation", "animation"),
    ("-webkit-animation-delay", "animation-delay"),
    ("-webkit-animation-direction", "animation-direction"),
    ("-webkit-animation-duration", "animation-duration"),
    ("-webkit-animation-fill-mode", "animation-fill-mode"),
    ("-webkit-animation-iteration-count", "animation-iteration-count"),
    ("-webkit-animation-name", "animation-name"),
    ("-webkit-animation-play-state", "animation-play-state"),
    ("-webkit-animation-timing-function", "animation-timing-function"),
    ("-webkit-app-region", "app-region"),
    ("-webkit-appearance", "appearance"),
    ("-webkit-backface-visibility", "backface-visibility"),
    ("-webkit-background-clip", "background-clip"),
    ("-webkit-background-origin", "background-origin"),
    ("-webkit-background-size", "background-size"),
    ("-webkit-border-after", "border-block-end"),
    ("-webkit-border-after-color", "border-block-end-color"),
    ("-webkit-border-after-style", "border-block-end-style"),
    ("-webkit-border-after-width", "border-block-end-width"),
    ("-webkit-border-before", "border-block-start"),
    ("-webkit-border-before-color", "border-block-start-color"),
    ("-webkit-border-before-style", "border-block-start-style"),
    ("-webkit-border-before-width", "border-block-start-width"),
    ("-webkit-border-bottom-left-radius", "border-bottom-left-radius"),
    ("-webkit-border-bottom-right-radius", "border-bottom-right-radius"),
    ("-webkit-border-end", "border-inline-end"),
    ("-webkit-border-end-color", "border-inline-end-color"),
    ("-webkit-border-end-style", "border-inline-end-style"),
    ("-webkit-border-end-width", "border-inline-end-width"),
    ("-webkit-border-start", "border-inline-start"),
    ("-webkit-border-start-color", "border-inline-start-color"),
    ("-webkit-border-start-style", "border-inline-start-style"),
    ("-webkit-border-start-width", "border-inline-start-width"),
    ("-webkit-border-top-left-radius", "border-top-left-radius"),
    ("-webkit-border-top-right-radius", "border-top-right-radius"),
    ("-webkit-box-shadow", "box-shadow"),
    ("-webkit-box-sizing", "box-sizing"),
    ("-webkit-clip-path", "clip-path"),
    ("-webkit-column-break-after", "break-after"),
    ("-webkit-column-break-before", "break-before"),
    ("-webkit-column-break-inside", "break-inside"),
    ("-webkit-column-count", "column-count"),
    ("-webkit-column-gap", "column-gap"),
    ("-webkit-column-rule", "column-rule"),
    ("-webkit-column-rule-color", "column-rule-color"),
    ("-webkit-column-rule-style", "column-rule-style"),
    ("-webkit-column-rule-width", "column-rule-width"),
    ("-webkit-column-span", "column-span"),
    ("-webkit-column-width", "column-width"),
    ("-webkit-columns", "columns"),
    ("-webkit-filter", "filter"),
    ("-webkit-flex", "flex"),
    ("-webkit-flex-basis", "flex-basis"),
    ("-webkit-flex-direction", "flex-direction"),
    ("-webkit-flex-flow", "flex-flow"),
    ("-webkit-flex-grow", "flex-grow"),
    ("-webkit-flex-shrink", "flex-shrink"),
    ("-webkit-flex-wrap", "flex-wrap"),
    ("-webkit-font-feature-settings", "font-feature-settings"),
    ("-webkit-hyphenate-character", "hyphenate-character"),
    ("-webkit-justify-content", "justify-content"),
    ("-webkit-logical-height", "block-size"),
    ("-webkit-logical-width", "inline-size"),
    ("-webkit-margin-after", "margin-block-end"),
    ("-webkit-margin-before", "margin-block-start"),
    ("-webkit-margin-end", "margin-inline-end"),
    ("-webkit-margin-start", "margin-inline-start"),
    ("-webkit-mask", "mask"),
    ("-webkit-mask-clip", "mask-clip"),
    ("-webkit-mask-composite", "mask-composite"),
    ("-webkit-mask-image", "mask-image"),
    ("-webkit-mask-origin", "mask-origin"),
    ("-webkit-mask-position", "mask-position"),
    ("-webkit-mask-repeat", "mask-repeat"),
    ("-webkit-mask-size", "mask-size"),
    ("-webkit-max-logical-height", "max-block-size"),
    ("-webkit-max-logical-width", "max-inline-size"),
    ("-webkit-min-logical-height", "min-block-size"),
    ("-webkit-min-logical-width", "min-inline-size"),
    ("-webkit-opacity", "opacity"),
    ("-webkit-order", "order"),
    ("-webkit-padding-after", "padding-block-end"),
    ("-webkit-padding-before", "padding-block-start"),
    ("-webkit-padding-end", "padding-inline-end"),
    ("-webkit-padding-start", "padding-inline-start"),
    ("-webkit-perspective", "perspective"),
    ("-webkit-perspective-origin", "perspective-origin"),
    ("-webkit-print-color-adjust", "print-color-adjust"),
    ("-webkit-shape-image-threshold", "shape-image-threshold"),
    ("-webkit-shape-margin", "shape-margin"),
    ("-webkit-shape-outside", "shape-outside"),
    ("-webkit-text-emphasis", "text-emphasis"),
    ("-webkit-text-emphasis-color", "text-emphasis-color"),
    ("-webkit-text-emphasis-position", "text-emphasis-position"),
    ("-webkit-text-emphasis-style", "text-emphasis-style"),
    ("-webkit-text-size-adjust", "text-size-adjust"),
    ("-webkit-transform", "transform"),
    ("-webkit-transform-origin", "transform-origin"),
    ("-webkit-transform-style", "transform-style"),
    ("-webkit-transition", "transition"),
    ("-webkit-transition-delay", "transition-delay"),
    ("-webkit-transition-duration", "transition-duration"),
    ("-webkit-transition-property", "transition-property"),
    ("-webkit-transition-timing-function", "transition-timing-function"),
    ("-webkit-user-select", "user-select"),
    ("grid-column-gap", "column-gap"),
    ("grid-gap", "gap"),
    ("grid-row-gap", "row-gap"),
    ("page-break-after", "break-after"),
    ("page-break-before", "break-before"),
    ("page-break-inside", "break-inside"),
    ("word-wrap", "overflow-wrap"),
];

/// The descriptors of at-rules that Chrome 159 has as attributes of every declaration block.
#[rustfmt::skip]
const DESCRIPTORS: &[&str] = &[
    "additive-symbols", "ascent-override", "base-palette", "descent-override", "fallback", "font-display", "inherits",
    "initial-value", "line-gap-override", "navigation", "negative", "override-colors", "pad", "prefix", "range",
    "result", "size-adjust", "speak-as", "src", "suffix", "symbols", "syntax", "system", "types", "unicode-range",
];

/// cssom-1 §6.6.1 "CSS property to IDL attribute".
fn camel(name: &str) -> String {
    let mut camel = String::new();
    let mut up = false;
    for c in name.trim_start_matches('-').chars() {
        if c == '-' {
            up = true;
        } else {
            camel.push(if std::mem::take(&mut up) {
                c.to_ascii_uppercase()
            } else {
                c
            });
        }
    }
    camel
}

/// The name of the property or the descriptor that an attribute of a declaration block is: a dashed name as it is, or a camel-cased
/// one. `webkit` stands for `-webkit`; no other vendor's name does so, though Chrome 159 lists `epubTextTransform` and its like.
fn dashed(attribute: &str) -> Option<String> {
    let mut name = String::new();
    let capitals = attribute.contains(|c: char| c.is_ascii_uppercase());
    if capitals && attribute.contains('-') {
        return None;
    }
    for (i, c) in attribute.char_indices() {
        if c.is_ascii_uppercase() {
            if i == 0 && !attribute.starts_with("Webkit") {
                return None;
            }
            name.push('-');
        }
        name.push(c.to_ascii_lowercase());
    }
    if name.starts_with("webkit-") {
        name.insert(0, '-');
    }
    Some(name)
}

pub fn is_descriptor(attribute: &str) -> bool {
    dashed(attribute).is_some_and(|name| DESCRIPTORS.contains(&name.as_str()))
}

/// The camel-cased attributes of a declaration block, in the order of the alphabet.
pub fn attribute_names() -> Vec<String> {
    let names = (LONGHANDS.iter().map(|p| p.name))
        .chain(SHORTHANDS.iter().map(|p| p.name))
        .chain(ALIASES.iter().map(|a| a.0))
        .chain(DESCRIPTORS.iter().copied());
    let mut names: Vec<String> = names.map(camel).collect();
    names.sort_unstable();
    names
}

/// A property by its name: its place in `LONGHANDS`, or behind them its place in `SHORTHANDS`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Property(pub u16);

impl Property {
    /// The name is in lower case.
    pub fn of(name: &str) -> Option<Property> {
        let name = match ALIASES.binary_search_by_key(&name, |a| a.0) {
            Ok(at) => ALIASES[at].1,
            Err(_) => name,
        };
        let long = LONGHANDS.binary_search_by_key(&name, |p| p.name).ok();
        let short = || {
            let at = SHORTHANDS.binary_search_by_key(&name, |p| p.name).ok()?;
            Some(at + LONGHANDS.len())
        };
        Some(Property(long.or_else(short)? as u16))
    }

    /// The property that an attribute of a declaration block is of.
    pub fn of_attribute(attribute: &str) -> Option<Property> {
        Property::of(&dashed(attribute)?)
    }

    pub fn longhand(self) -> Option<&'static Longhand> {
        LONGHANDS.get(usize::from(self.0))
    }

    pub fn shorthand(self) -> Option<&'static Shorthand> {
        SHORTHANDS.get(usize::from(self.0).checked_sub(LONGHANDS.len())?)
    }

    /// The longhands that it sets, by their places.
    pub fn longhands(self) -> Vec<u16> {
        let Some(shorthand) = self.shorthand() else {
            return vec![self.0];
        };
        if shorthand.longhands.is_empty() {
            let own = |name: &str| matches!(name, "direction" | "unicode-bidi");
            return (0..LONGHANDS.len() as u16)
                .filter(|at| !own(LONGHANDS[usize::from(*at)].name))
                .collect();
        }
        shorthand
            .longhands
            .iter()
            .map(|name| longhand(name))
            .collect()
    }

    pub fn name(self) -> &'static str {
        match self.longhand() {
            Some(longhand) => longhand.name,
            None => self.shorthand().expect("it is one of the two").name,
        }
    }
}

/// Up to eight bytes of a name from a place on, as a number.
#[inline(always)]
const fn word(name: &[u8], from: usize) -> u64 {
    let (mut word, mut at) = (0, 0);
    while at < 8 && from + at < name.len() {
        word |= (name[from + at] as u64) << (8 * at);
        at += 1;
    }
    word
}

const PLACES: usize = 4096;

/// Where a name is looked for first in `PLACES_OF`. The name is a constant where this is asked, and so is this then.
#[inline(always)]
const fn first_place(name: &[u8]) -> usize {
    const MIX: u64 = 0x9E37_79B9_7F4A_7C15;
    let long = name.len();
    let end = long.saturating_sub(8);
    let middle = word(name, long / 2);
    let mixed = word(name, 0).wrapping_mul(MIX) ^ word(name, end).rotate_left(29);
    let mixed = (mixed ^ middle.wrapping_mul(MIX) ^ long as u64).wrapping_mul(MIX);
    (mixed >> 52) as usize
}

/// Marks a place that the name of one longhand alone gives, and that has this one.
const SOLE: u16 = 1 << 15;

/// The place of each longhand, and one more, from the place on that its name gives: styles are asked for them more than for anything else.
static PLACES_OF: [u16; PLACES] = {
    let (mut all, mut first, mut at) = ([0; PLACES], [0_u16; PLACES], 0);
    while at < LONGHANDS.len() {
        first[first_place(LONGHANDS[at].name.as_bytes())] += 1;
        at += 1;
    }
    at = 0;
    while at < LONGHANDS.len() {
        let mut place = first_place(LONGHANDS[at].name.as_bytes());
        let is_sole = first[place] == 1 && all[place] == 0;
        while all[place] != 0 {
            place = (place + 1) % PLACES;
        }
        all[place] = (at as u16 + 1) | if is_sole { SOLE } else { 0 };
        at += 1;
    }
    all
};

/// The place of a longhand that the tables name: a release build does not see that it is none.
#[inline(always)]
pub fn longhand(name: &str) -> u16 {
    let first = first_place(name.as_bytes());
    let at = PLACES_OF[first];
    if at & SOLE == 0 {
        return place_of(name, first);
    }
    let at = (at & !SOLE) - 1;
    debug_assert_eq!(LONGHANDS[usize::from(at)].name, name, "it is a longhand");
    at
}

fn place_of(name: &str, first: usize) -> u16 {
    for place in (first..PLACES).chain(0..first) {
        let Some(at) = (PLACES_OF[place] & !SOLE).checked_sub(1) else {
            break;
        };
        if LONGHANDS[usize::from(at)].name == name {
            return at;
        }
    }
    panic!("{name} is no longhand")
}
