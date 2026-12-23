
# Generates lexbor's CSS name tables (css/{at_rule,property,value,unit}/const.h and res.h, and
# css/property/types.h) from the data below. Run: python3 engine/lexbor/utils/lexbor/css/names.py
import sys, re, os

# Find and append run script run dir to module search path
ABS_PATH = os.path.dirname(os.path.abspath(__file__))
sys.path.append("{}/../lexbor/".format(ABS_PATH))
sys.dont_write_bytecode = True
# The templates (tmp/) and the output (../../../source/) are named relative to this directory.
os.chdir(ABS_PATH)

import LXB

# The year the generated files' copyright line states. A constant, so that running this script twice
# writes the same bytes.
COPYRIGHT_YEAR = "2026"

# css-values-4 §8.3 "2D Positioning: the <position> type": its five keywords and a <length-percentage>.
position_values = ["left", "center", "right", "top", "bottom", "_position", "_length", "_percentage", "_math"]

# A <position> initializer whose two axes are the offset `pct`%.
def position_initial(pct):
    axis = "{.keyword = LXB_CSS_VALUE__UNDEF, .offset = {.type = LXB_CSS_VALUE__PERCENTAGE, .u = {.percentage = {.num = " + pct + ", .is_float = false}}}}"
    return "{.horizontal = " + axis + ", .vertical = " + axis + "}"

# CSS StyleSheet entries

at_rules = {
    "media": {"initial": "NULL"},
    "namespace": {"initial": "NULL"},
    "font-face": {"initial": "NULL"}
}

# css-sizing-3 §3.2 "Sizing Values: the <length-percentage>, auto | none, stretch, min-content, max-content,
# and fit-content values".
min_max = ["min-content", "max-content", "fit-content", "_length", "_percentage", "_number", "_angle", "_math"]
margin_padding = ["auto", "_length", "_percentage", "_math"]
border_values = ["thin", "medium", "thick",
                 "none", "hidden", "dotted", "dashed", "solid", "double",
                 "groove", "ridge", "inset", "outset", "_length"]

color_named = ["aliceblue", "antiquewhite", "aqua", "aquamarine", "azure",
               "beige", "bisque", "black", "blanchedalmond", "blue",
               "blueviolet", "brown", "burlywood", "cadetblue",
               "chartreuse", "chocolate", "coral", "cornflowerblue",
               "cornsilk", "crimson", "cyan", "darkblue", "darkcyan",
               "darkgoldenrod", "darkgray", "darkgreen", "darkgrey",
               "darkkhaki", "darkmagenta", "darkolivegreen", "darkorange",
               "darkorchid", "darkred", "darksalmon", "darkseagreen",
               "darkslateblue", "darkslategray", "darkslategrey",
               "darkturquoise", "darkviolet", "deeppink", "deepskyblue",
               "dimgray", "dimgrey", "dodgerblue", "firebrick", "floralwhite",
               "forestgreen", "fuchsia", "gainsboro", "ghostwhite", "gold",
               "goldenrod", "gray", "green", "greenyellow", "grey", "honeydew",
               "hotpink", "indianred", "indigo", "ivory", "khaki", "lavender",
               "lavenderblush", "lawngreen", "lemonchiffon", "lightblue",
               "lightcoral", "lightcyan", "lightgoldenrodyellow", "lightgray",
               "lightgreen", "lightgrey", "lightpink", "lightsalmon",
               "lightseagreen", "lightskyblue", "lightslategray",
               "lightslategrey", "lightsteelblue", "lightyellow", "lime",
               "limegreen", "linen", "magenta", "maroon", "mediumaquamarine",
               "mediumblue", "mediumorchid", "mediumpurple", "mediumseagreen",
               "mediumslateblue", "mediumspringgreen", "mediumturquoise",
               "mediumvioletred", "midnightblue", "mintcream", "mistyrose",
               "moccasin", "navajowhite", "navy", "oldlace", "olive",
               "olivedrab", "orange", "orangered", "orchid", "palegoldenrod",
               "palegreen", "paleturquoise", "palevioletred", "papayawhip",
               "peachpuff", "peru", "pink", "plum", "powderblue", "purple",
               "rebeccapurple", "red", "rosybrown", "royalblue", "saddlebrown",
               "salmon", "sandybrown", "seagreen", "seashell", "sienna",
               "silver", "skyblue", "slateblue", "slategray", "slategrey",
               "snow", "springgreen", "steelblue", "tan", "teal", "thistle",
               "tomato", "turquoise", "violet", "wheat", "white", "whitesmoke",
               "yellow", "yellowgreen"]

# Lower case, because CSS Color 4 §15.5 "Resolving other colors" makes a system colour's declared value "itself,
# converted to ASCII lowercase".
color_system = ["canvas", "canvastext", "linktext", "visitedtext", "activetext",
                "buttonface", "buttontext", "buttonborder", "field", "fieldtext",
                "highlight", "highlighttext", "selecteditem", "selecteditemtext",
                "mark", "marktext", "graytext", "accentcolor", "accentcolortext"]

color_function = ["rgb", "rgba",
                  "hsl", "hsla", "hwb",
                  "lab", "lch", "oklab", "oklch",
                  "color",
                  # css-color-5 §7 "Reacting to the used color-scheme: the light-dark() Function"
                  "light-dark",
                  # css-color-5 §3 "Mixing Colors: the color-mix() Function"
                  "color-mix"]

# CSS Color 4 §10.1's `<predefined-rgb>` and `<xyz-space>`, the colour spaces a color() names.
color_spaces = ["srgb", "srgb-linear", "display-p3", "display-p3-linear", "a98-rgb", "prophoto-rgb", "rec2020",
                "xyz", "xyz-d50", "xyz-d65"]

# CSS Color 4 §13.3's `<color-interpolation-method>` and §13.6's `<hue-interpolation-method>` keywords.
color_interpolation = ["in", "shorter", "longer", "increasing", "decreasing", "hue"]

color_values = ["currentcolor", "transparent", "hex"] + color_named + color_system + color_function + color_spaces \
               + color_interpolation

# css-counter-styles-3 §2.1 "Counter Style Names": "the names defined in this specification are ASCII lowercased on
# parse wherever they are used as counter styles". The set is the one Chrome 155.0.8059.84 lowercases
# (css8-chrome/names-chrome155.txt): §6's and §7's names without §7.3's nko-ordinal, which Chrome keeps as
# written, plus Chrome's own ethiopic-halehame, -am, -ti-er, -ti-et, hangul, hangul-consonant and urdu.
counter_style_names = ["arabic-indic", "armenian", "bengali", "cambodian", "circle", "cjk-decimal",
                       "cjk-earthly-branch", "cjk-heavenly-stem", "cjk-ideographic", "decimal",
                       "decimal-leading-zero", "devanagari", "disc", "disclosure-closed", "disclosure-open",
                       "ethiopic-halehame", "ethiopic-halehame-am", "ethiopic-halehame-ti-er",
                       "ethiopic-halehame-ti-et", "ethiopic-numeric", "georgian", "gujarati", "gurmukhi", "hangul",
                       "hangul-consonant", "hebrew", "hiragana", "hiragana-iroha", "japanese-formal",
                       "japanese-informal", "kannada", "katakana", "katakana-iroha", "khmer", "korean-hangul-formal",
                       "korean-hanja-formal", "korean-hanja-informal", "lao", "lower-alpha", "lower-armenian",
                       "lower-greek", "lower-latin", "lower-roman", "malayalam", "mongolian", "myanmar", "oriya",
                       "persian", "simp-chinese-formal", "simp-chinese-informal", "square", "tamil", "telugu", "thai",
                       "tibetan", "trad-chinese-formal", "trad-chinese-informal", "upper-alpha", "upper-armenian",
                       "upper-latin", "upper-roman", "urdu"]

# css-counter-styles-3 §4 "Defining Anonymous Counter Styles: the symbols() function"'s `<symbols-type>`.
symbols_type = ["cyclic", "numeric", "alphabetic", "symbolic", "fixed"]

# Value sets a production asks membership of: each is written to value/const.h as an X-macro over its
# LXB_CSS_VALUE_* names, so the list here is the only copy.
value_sets = {"counter_style_name": counter_style_names}

# A zero `<length>` is held as 0px, which is how Chrome 155 serializes a unitless zero (css6-chrome/zero-chrome155.txt).
length_0 = ".u.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}"
length_percentage_0 = "{.type = LXB_CSS_VALUE__LENGTH, %s}" % (length_0)
radius_0 = "{.h = %s, .v = %s}" % (length_percentage_0, length_percentage_0)
radius4_0 = ", ".join([length_percentage_0] * 4)
length_percentage_auto = "{.type = LXB_CSS_VALUE_AUTO, %s}" % (length_0)
border_init = "{.style = LXB_CSS_BORDER_NONE, .width = {.type = LXB_CSS_BORDER_MEDIUM}, .color = {.type = LXB_CSS_COLOR_CURRENTCOLOR}}"

styles = {
    # https://drafts.csswg.org/css-display/

    "display": {
        "values": [
            # <display-outside>
            "block", "inline", "run-in",
            # <display-inside>
            "flow", "flow-root", "table", "flex", "grid", "ruby",
            # <display-listitem>
            "list-item",
            # <display-internal>
            "table-row-group", "table-header-group", "table-footer-group",
            "table-row", "table-cell", "table-column-group", "table-column",
            "table-caption", "ruby-base", "ruby-text", "ruby-base-container",
            "ruby-text-container",
            # <display-box>
            "contents", "none",
            # <display-legacy>
            "inline-block", "inline-table", "inline-flex", "inline-grid",
            # Chrome's first flexible box, which css-overflow-4 §5.1 keeps for `-webkit-line-clamp`
            "-webkit-box", "-webkit-inline-box"
        ],
        "initial": "&(lxb_css_property_display_t) {.a = LXB_CSS_DISPLAY_INLINE, .b = LXB_CSS_PROPERTY__UNDEF, .c = LXB_CSS_PROPERTY__UNDEF}"
    },

    "order": {"values": ["_integer", "_math"], "initial": "&(lxb_css_property_order_t) {.type = LXB_CSS_ORDER__INTEGER, .integer = {.num = 0}}"},
    "visibility": {"values": ["visible", "hidden", "collapse"], "initial": "&(lxb_css_property_visibility_t) {.type = LXB_CSS_VISIBILITY_VISIBLE}"},

    # https://drafts.csswg.org/css-sizing-3/

    "box-sizing": {
        "values": ["content-box", "border-box"],
        "initial": "&(lxb_css_property_box_sizing_t) {.type = LXB_CSS_BOX_SIZING_CONTENT_BOX}"
    },

    "width": {"values": ["auto"] + min_max, "initial": "&(lxb_css_property_width_t) {.type = LXB_CSS_WIDTH_AUTO, %s}" % (length_0)},
    "height": {"values": ["auto"] + min_max, "initial": "&(lxb_css_property_height_t) {.type = LXB_CSS_HEIGHT_AUTO, %s}" % (length_0)},
    "min-width": {"values": ["auto"] + min_max, "initial": "&(lxb_css_property_min_width_t) {.type = LXB_CSS_MIN_WIDTH_AUTO, %s}" % (length_0)},
    "min-height": {"values": ["auto"] + min_max, "initial": "&(lxb_css_property_min_height_t) {.type = LXB_CSS_MIN_HEIGHT_AUTO, %s}" % (length_0)},
    "max-width": {"values": ["none"] + min_max, "initial": "&(lxb_css_property_max_width_t) {.type = LXB_CSS_MAX_WIDTH_NONE, %s}" % (length_0)},
    "max-height": {"values": ["none"] + min_max, "initial": "&(lxb_css_property_max_height_t) {.type = LXB_CSS_MAX_HEIGHT_NONE, %s}" % (length_0)},
    # css-logical-1 §4.1: each flow-relative size is its physical twin's `<'width'>`, `<'min-width'>` or `<'max-width'>`.
    "inline-size": {"values": ["auto"] + min_max, "initial": "&(lxb_css_property_inline_size_t) {.type = LXB_CSS_INLINE_SIZE_AUTO, %s}" % (length_0)},
    "block-size": {"values": ["auto"] + min_max, "initial": "&(lxb_css_property_block_size_t) {.type = LXB_CSS_BLOCK_SIZE_AUTO, %s}" % (length_0)},
    "min-inline-size": {"values": ["auto"] + min_max, "initial": "&(lxb_css_property_min_inline_size_t) {.type = LXB_CSS_MIN_INLINE_SIZE_AUTO, %s}" % (length_0)},
    "min-block-size": {"values": ["auto"] + min_max, "initial": "&(lxb_css_property_min_block_size_t) {.type = LXB_CSS_MIN_BLOCK_SIZE_AUTO, %s}" % (length_0)},
    "max-inline-size": {"values": ["none"] + min_max, "initial": "&(lxb_css_property_max_inline_size_t) {.type = LXB_CSS_MAX_INLINE_SIZE_NONE, %s}" % (length_0)},
    "max-block-size": {"values": ["none"] + min_max, "initial": "&(lxb_css_property_max_block_size_t) {.type = LXB_CSS_MAX_BLOCK_SIZE_NONE, %s}" % (length_0)},

    # https://drafts.csswg.org/css-box-3/

    "margin": {"values": margin_padding, "longhands": ["margin-top", "margin-right", "margin-bottom", "margin-left"], "initial": "&(lxb_css_property_margin_t) {.top = %s, .right = %s, .bottom = %s, .left = %s}" % (length_percentage_0, length_percentage_0, length_percentage_0, length_percentage_0)},
    "margin-top": {"values": margin_padding, "initial": "&(lxb_css_property_margin_top_t) " + length_percentage_0},
    "margin-right": {"values": margin_padding, "initial": "&(lxb_css_property_margin_right_t) " + length_percentage_0},
    "margin-bottom": {"values": margin_padding, "initial": "&(lxb_css_property_margin_bottom_t) " + length_percentage_0},
    "margin-left": {"values": margin_padding, "initial": "&(lxb_css_property_margin_left_t) " + length_percentage_0},

    "padding": {"values": margin_padding, "longhands": ["padding-top", "padding-right", "padding-bottom", "padding-left"], "initial": "&(lxb_css_property_padding_t) {.top = %s, .right = %s, .bottom = %s, .left = %s}" % (length_percentage_0, length_percentage_0, length_percentage_0, length_percentage_0)},
    "padding-top": {"values": margin_padding, "initial": "&(lxb_css_property_padding_top_t) " + length_percentage_0},
    "padding-right": {"values": margin_padding, "initial": "&(lxb_css_property_padding_right_t) " + length_percentage_0},
    "padding-bottom": {"values": margin_padding, "initial": "&(lxb_css_property_padding_bottom_t) " + length_percentage_0},
    "padding-left": {"values": margin_padding, "initial": "&(lxb_css_property_padding_left_t) " + length_percentage_0},
    # css-logical-1 §4.2 and §4.4: each flow-relative margin is `<'margin-top'>` and each padding `<'padding-top'>`.
    "margin-block-start": {"values": margin_padding, "initial": "&(lxb_css_property_margin_block_start_t) " + length_percentage_0},
    "margin-block-end": {"values": margin_padding, "initial": "&(lxb_css_property_margin_block_end_t) " + length_percentage_0},
    "margin-inline-start": {"values": margin_padding, "initial": "&(lxb_css_property_margin_inline_start_t) " + length_percentage_0},
    "margin-inline-end": {"values": margin_padding, "initial": "&(lxb_css_property_margin_inline_end_t) " + length_percentage_0},
    "padding-block-start": {"values": margin_padding, "initial": "&(lxb_css_property_padding_block_start_t) " + length_percentage_0},
    "padding-block-end": {"values": margin_padding, "initial": "&(lxb_css_property_padding_block_end_t) " + length_percentage_0},
    "padding-inline-start": {"values": margin_padding, "initial": "&(lxb_css_property_padding_inline_start_t) " + length_percentage_0},
    "padding-inline-end": {"values": margin_padding, "initial": "&(lxb_css_property_padding_inline_end_t) " + length_percentage_0},

    # https://drafts.csswg.org/css-backgrounds/

    "border": {"values": border_values, "initial": "&(lxb_css_property_border_t) " + border_init},
    "border-top": {"values": border_values, "initial": "&(lxb_css_property_border_top_t) " + border_init},
    "border-right": {"values": border_values, "initial": "&(lxb_css_property_border_right_t) " + border_init},
    "border-bottom": {"values": border_values, "initial": "&(lxb_css_property_border_bottom_t) " + border_init},
    "border-left": {"values": border_values, "initial": "&(lxb_css_property_border_left_t) " + border_init},

    # css-backgrounds-3 §4.1 "Curve Radii: the border-radius properties": four longhands of a horizontal and a
    # vertical radius each, and the `border-radius` shorthand over them in top-left, top-right, bottom-right,
    # bottom-left order.
    "border-top-left-radius": {"values": ["_length", "_percentage", "_math"], "initial": "&(lxb_css_property_border_top_left_radius_t) " + radius_0},
    "border-top-right-radius": {"values": ["_length", "_percentage", "_math"], "initial": "&(lxb_css_property_border_top_right_radius_t) " + radius_0},
    "border-bottom-right-radius": {"values": ["_length", "_percentage", "_math"], "initial": "&(lxb_css_property_border_bottom_right_radius_t) " + radius_0},
    "border-bottom-left-radius": {"values": ["_length", "_percentage", "_math"], "initial": "&(lxb_css_property_border_bottom_left_radius_t) " + radius_0},
    "border-radius": {"values": [], "longhands": ["border-top-left-radius", "border-top-right-radius", "border-bottom-right-radius", "border-bottom-left-radius"], "initial": "&(lxb_css_property_border_radius_t) {.h = {%s}, .v = {%s}}" % (radius4_0, radius4_0)},

    "border-top-color": {"values": [], "initial": "&(lxb_css_property_border_top_color_t) {.type = LXB_CSS_COLOR_CURRENTCOLOR}"},
    "border-right-color": {"values": [], "initial": "&(lxb_css_property_border_right_color_t) {.type = LXB_CSS_COLOR_CURRENTCOLOR}"},
    "border-bottom-color": {"values": [], "initial": "&(lxb_css_property_border_bottom_color_t) {.type = LXB_CSS_COLOR_CURRENTCOLOR}"},
    "border-left-color": {"values": [], "initial": "&(lxb_css_property_border_left_color_t) {.type = LXB_CSS_COLOR_CURRENTCOLOR}"},

    # css-ui-4 §3.2 "Outline Thickness: the outline-width property", §3.4 "Outline Colors: the outline-color
    # property" and §3.5 "Offsetting the Outline: the outline-offset property", as Chrome 155 parses them:
    # outline-color is `<color> | -webkit-focus-ring-color` with `auto` refused and initial `currentcolor`, and
    # outline-offset is `<length>` with `inset` refused. outline-style is a keyword row below.
    "outline-color": {"values": ["-webkit-focus-ring-color"], "initial": "&(lxb_css_property_outline_color_t) {.type = LXB_CSS_COLOR_CURRENTCOLOR}"},
    "outline-width": {"values": ["thin", "medium", "thick", "_length", "_math"], "initial": "&(lxb_css_property_outline_width_t) {.type = LXB_CSS_VALUE_MEDIUM}"},
    "outline-offset": {"values": ["_length", "_math"], "initial": "&(lxb_css_property_outline_offset_t) {.type = LXB_CSS_VALUE__LENGTH, .length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}"},

    "background-color": {"values": [], "initial": "&(lxb_css_property_background_color_t) {.type = LXB_CSS_COLOR_TRANSPARENT}"},
    # css-backgrounds-3 §2.6 "Positioning Images: the background-position property": `<bg-position>#`, each item
    # css-values-4 §8.3 "2D Positioning: the <position> type" or §2.6's three-value form. `Initial: 0% 0%`.
    "background-position": {"values": position_values + ["_list"], "initial": "&(lxb_css_property_background_position_t) {.type = LXB_CSS_VALUE__LIST, .items = (lxb_css_value_position_t[]) {" + position_initial("0") + "}, .length = 1}"},

    # https://drafts.csswg.org/css-color/

    # CSS Color 4 §3.2: `Initial: CanvasText`.
    "color": {"values": color_values, "initial": "&(lxb_css_value_color_t) {.type = LXB_CSS_COLOR_CANVASTEXT}"},
    # css-color-adjust-1 §2.2 "Overriding the Page Color Scheme: the color-scheme property".
    "color-scheme": {"values": ["normal", "light", "dark", "only", "_custom_ident", "_list"], "initial": "&(lxb_css_property_color_scheme_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "opacity": {"values": ["_number", "_percentage"], "initial": "&(lxb_css_property_opacity_t) {.type = LXB_CSS_OPACITY__NUMBER, .u = {.number = {.num = 1, .is_float = false}}}"},

    # https://drafts.csswg.org/css-position-3/

    "position": {"values": ["static", "relative", "absolute", "sticky", "fixed"], "initial": "&(lxb_css_property_position_t) {.type = LXB_CSS_POSITION_STATIC}"},

    "top": {"values": margin_padding, "initial": "&(lxb_css_property_top_t) " + length_percentage_auto},
    "right": {"values": margin_padding, "initial": "&(lxb_css_property_right_t) " + length_percentage_auto},
    "bottom": {"values": margin_padding, "initial": "&(lxb_css_property_bottom_t) " + length_percentage_auto},
    "left": {"values": margin_padding, "initial": "&(lxb_css_property_left_t) " + length_percentage_auto},

    "inset-block-start": {"values": margin_padding, "initial": "&(lxb_css_property_inset_block_start_t) " + length_percentage_auto},
    "inset-inline-start": {"values": margin_padding, "initial": "&(lxb_css_property_inset_inline_start_t) " + length_percentage_auto},
    "inset-block-end": {"values": margin_padding, "initial": "&(lxb_css_property_inset_block_end_t) " + length_percentage_auto},
    "inset-inline-end": {"values": margin_padding, "initial": "&(lxb_css_property_inset_inline_end_t) " + length_percentage_auto},

    # https://drafts.csswg.org/css-text-3/

    "text-transform": {"values": ["none", "capitalize", "uppercase", "lowercase", "math-auto"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NONE}"},
    # css-text-4 §7.1 "Text Alignment: the text-align shorthand" makes text-align a shorthand of text-align-all
    # and text-align-last, with match-parent and justify-all. Chrome 155 (Chrome for Testing 155.0.8059.84,
    # measured with CSS.supports and style.textAlign) has no text-align-all, keeps text-align-last as its own
    # longhand, refuses match-parent and justify-all, and accepts five -webkit- keywords; a page observes all
    # of it, so text-align is Chrome's longhand.
    "text-align": {"values": ["start", "end", "left", "right", "center", "justify", "-webkit-left", "-webkit-right", "-webkit-center", "-webkit-match-parent", "-webkit-auto"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_START}"},
    "text-align-last": {"values": ["auto", "start", "end", "left", "right", "center", "justify"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    # css-text-4 §7.5: `distribute` is a legacy value alias of `inter-character`. Chrome 159.0.8154.112 refuses `ruby`.
    "text-justify": {"values": ["auto", "none", "inter-word", "inter-character"], "aliases": ["distribute"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    "text-indent": {"values": ["_length", "_percentage", "_math", "hanging", "each-line"], "initial": "&(lxb_css_property_text_indent_t) {.type = LXB_CSS_VALUE__LENGTH, .length = {.type = LXB_CSS_VALUE__LENGTH, .u = {.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}}"},
    "white-space": {"values": ["normal", "pre", "nowrap", "pre-wrap", "break-spaces", "pre-line"], "longhands": ["white-space-collapse", "text-wrap-mode"], "initial": "&(lxb_css_property_white_space_t) {.collapse = LXB_CSS_VALUE_COLLAPSE, .wrap = LXB_CSS_VALUE_WRAP}"},
    # Chrome 159.0.8154.112 takes no `preserve-spaces` or `discard`, and no `avoid-orphans`.
    "white-space-collapse": {"values": ["collapse", "preserve", "preserve-breaks", "break-spaces"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_COLLAPSE}"},
    "text-wrap-mode": {"values": ["wrap", "nowrap"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_WRAP}"},
    "text-wrap-style": {"values": ["auto", "balance", "stable", "pretty"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    "text-wrap": {"values": [], "longhands": ["text-wrap-mode", "text-wrap-style"], "initial": "&(lxb_css_property_text_wrap_t) {.mode = LXB_CSS_VALUE_WRAP, .style = LXB_CSS_VALUE_AUTO}"},
    "tab-size": {"values": ["_number", "_length"], "initial": "&(lxb_css_property_tab_size_t) {.type = LXB_CSS_VALUE__NUMBER, .u = {.number = {.num = 8, .is_float = false}}}"},
    "word-break": {"values": ["normal", "keep-all", "break-all", "break-word", "auto-phrase"], "initial": "&(lxb_css_property_word_break_t) {.type = LXB_CSS_WORD_BREAK_NORMAL}"},
    "line-break": {"values": ["auto", "loose", "normal", "strict", "anywhere"], "initial": "&(lxb_css_property_line_break_t) {.type = LXB_CSS_LINE_BREAK_AUTO}"},
    "hyphens": {"values": ["none", "manual", "auto"], "initial": "&(lxb_css_property_hyphens_t) {.type = LXB_CSS_HYPHENS_MANUAL}"},
    "overflow-wrap": {"values": ["normal", "break-word", "anywhere"], "initial": "&(lxb_css_property_overflow_wrap_t) {.type = LXB_CSS_OVERFLOW_WRAP_NORMAL}"},
    "word-spacing": {"values": ["normal", "_length", "_percentage", "_math"], "initial": "&(lxb_css_property_word_spacing_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "letter-spacing": {"values": ["normal", "_length", "_percentage", "_math"], "initial": "&(lxb_css_property_letter_spacing_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "hanging-punctuation": {"values": ["none", "first", "force-end", "allow-end", "last"], "initial": "&(lxb_css_property_hanging_punctuation_t) {.type_first = LXB_CSS_HANGING_PUNCTUATION_NONE}"},

    # https://drafts.csswg.org/css-fonts/

    "font-family": {"values": ["serif", "sans-serif", "cursive", "fantasy", "monospace", "system-ui", "emoji", "math", "fangsong", "ui-serif", "ui-sans-serif", "ui-monospace", "ui-rounded"], "initial": "NULL"},
    "font-weight": {"values": ["normal", "bold", "_number", "bolder", "lighter"], "initial": "&(lxb_css_property_font_weight_t) {.type = LXB_CSS_FONT_WEIGHT_NORMAL}"},
    "font-stretch": {"values": ["normal", "_percentage", "ultra-condensed", "extra-condensed", "condensed", "semi-condensed", "semi-expanded", "expanded", "extra-expanded", "ultra-expanded"], "initial": "&(lxb_css_property_font_stretch_t) {.type = LXB_CSS_FONT_STRETCH_NORMAL}"},
    "font-style": {"values": ["normal", "italic", "oblique"], "initial": "&(lxb_css_property_font_style_t) {.type = LXB_CSS_FONT_STYLE_NORMAL}"},
    "font-size": {"values": ["xx-small", "x-small", "small", "medium", "large", "x-large", "xx-large", "xxx-large", "larger", "smaller", "math", "_length", "_math"], "initial": "&(lxb_css_property_font_size_t) {.type = LXB_CSS_FONT_SIZE_MEDIUM}"},

    # https://drafts.csswg.org/css-page-floats/ — Chrome 155.0.8059.84 implements none of its float-reference,
    # float-defer and float-offset, nor css-exclusions' wrap-flow and wrap-through (CSS.supports false, no style
    # member; css8-chrome/fd-chrome155.txt), so lexbor has no row for them.

    # css-logical-1 §2.2 "Flow-Relative Values for the float and clear Properties" over CSS 2 §9.5.1 and §9.5.2.
    # A measured difference from css-page-floats: Chrome 155.0.8059.84 parses `float` as `left | right | none |
    # inline-start | inline-end` and `clear` as those and `both`, and refuses the draft's block-axis, snap and
    # top/bottom values (CSS.supports false; css8-chrome/fl-chrome155.txt).
    "float": {"values": ["left", "right", "none", "inline-start", "inline-end"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NONE}"},
    "clear": {"values": ["left", "right", "both", "none", "inline-start", "inline-end"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NONE}"},


    # Keyword rows: each `Value:` line is one keyword; they share lxb_css_property_state__keyword.
    # css-backgrounds-3 §3.2 "Line Patterns: the border-style properties": <line-style>.
    "border-top-style": {"values": ["none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NONE}"},
    "border-right-style": {"values": ["none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NONE}"},
    "border-bottom-style": {"values": ["none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NONE}"},
    "border-left-style": {"values": ["none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NONE}"},
    # css-ui-4 §3.3 "Outline Patterns: the outline-style property": `auto | <outline-line-style>`, which is
    # <line-style> without `hidden`.
    "outline-style": {"values": ["auto", "none", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NONE}"},
    # css-tables-3 §3.5.3, §3.5.1 and §3.5.2.
    "caption-side": {"values": ["top", "bottom"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_TOP}"},
    "table-layout": {"values": ["auto", "fixed"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    "border-collapse": {"values": ["separate", "collapse"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_SEPARATE}"},
    # css-ui-4 §6.2 "Exclusion from Hit-testing: the pointer-events property", with SVG 2 §15.6 "The 'pointer-events'
    # property"'s values.
    "pointer-events": {"values": ["auto", "none", "bounding-box", "visiblepainted", "visiblefill", "visiblestroke", "visible", "painted", "fill", "stroke", "all"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    # css-fonts-4 §6.3 "Kerning: the font-kerning property".
    "font-kerning": {"values": ["auto", "normal", "none"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    # css-fonts-4 §6.4 "Ligatures: the font-variant-ligatures property" to §6.10 and its font-variant-emoji, and §6.11 "Overall shorthand for font
    # rendering: the font-variant property" over them.
    "font-variant-ligatures": {"values": ["normal", "none", "common-ligatures", "no-common-ligatures", "discretionary-ligatures", "no-discretionary-ligatures", "historical-ligatures", "no-historical-ligatures", "contextual", "no-contextual", "_list"], "initial": "&(lxb_css_property_font_variant_ligatures_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "font-variant-caps": {"values": ["normal", "small-caps", "all-small-caps", "petite-caps", "all-petite-caps", "unicase", "titling-caps"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "font-variant-numeric": {"values": ["normal", "lining-nums", "oldstyle-nums", "proportional-nums", "tabular-nums", "diagonal-fractions", "stacked-fractions", "ordinal", "slashed-zero", "_list"], "initial": "&(lxb_css_property_font_variant_numeric_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "font-variant-east-asian": {"values": ["normal", "jis78", "jis83", "jis90", "jis04", "simplified", "traditional", "full-width", "proportional-width", "ruby", "_list"], "initial": "&(lxb_css_property_font_variant_east_asian_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "font-variant-alternates": {"values": ["normal", "stylistic", "historical-forms", "styleset", "character-variant", "swash", "ornaments", "annotation", "_list"], "initial": "&(lxb_css_property_font_variant_alternates_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "font-variant-position": {"values": ["normal", "sub", "super"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "font-variant-emoji": {"values": ["normal", "text", "emoji", "unicode"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "font-variant": {"values": ["normal", "none"], "longhands": ["font-variant-ligatures", "font-variant-caps", "font-variant-alternates", "font-variant-numeric", "font-variant-east-asian", "font-variant-position", "font-variant-emoji"], "initial": "&(lxb_css_property_font_variant_t) {.ligatures = {.type = LXB_CSS_VALUE_NORMAL}, .caps = LXB_CSS_VALUE_NORMAL, .alternates = {.type = LXB_CSS_VALUE_NORMAL}, .numeric = {.type = LXB_CSS_VALUE_NORMAL}, .east_asian = {.type = LXB_CSS_VALUE_NORMAL}, .position = LXB_CSS_VALUE_NORMAL, .emoji = LXB_CSS_VALUE_NORMAL}"},
    # css-fonts-4 §2.8.1-§2.8.3's synthesis longhands and §2.8.5's `font-synthesis` shorthand over them. A measured
    # difference from §2.8.4 and §2.8.2: Chrome 155.0.8059.84 has no font-synthesis-position (no style member,
    # CSS.supports false, `font-synthesis: position` dropped) and drops `oblique-only` in the longhand and the
    # shorthand, so these rows refuse both.
    "font-synthesis-weight": {"values": ["auto", "none"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    "font-synthesis-style": {"values": ["auto", "none"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    "font-synthesis-small-caps": {"values": ["auto", "none"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    "font-synthesis": {"values": ["none", "weight", "style", "small-caps"], "longhands": ["font-synthesis-weight", "font-synthesis-style", "font-synthesis-small-caps"], "initial": "&(lxb_css_property_font_synthesis_t) {.weight = LXB_CSS_VALUE_AUTO, .style = LXB_CSS_VALUE_AUTO, .small_caps = LXB_CSS_VALUE_AUTO}"},
    # compositing-2 §3.4.1 "The mix-blend-mode property" and §3.4.2 "The isolation property".
    "mix-blend-mode": {"values": ["normal", "multiply", "screen", "overlay", "darken", "lighten", "color-dodge", "color-burn", "hard-light", "soft-light", "difference", "exclusion", "hue", "saturation", "color", "luminosity", "plus-lighter"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "isolation": {"values": ["auto", "isolate"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    # css-images-3 §5.1: `from-image | none | [ <angle> || flip ]`; Chrome 155 parses only the two keywords.
    "image-orientation": {"values": ["from-image", "none"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_FROM_IMAGE}"},
    # css-images-3 §5.2 "Determining How To Scale an Image: the image-rendering property": Chrome 159's values.
    "image-rendering": {"values": ["auto", "crisp-edges", "pixelated", "-webkit-optimize-contrast"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    # css-images-3 §4.5 "Sizing Objects: the object-fit property".
    "object-fit": {"values": ["fill", "contain", "cover", "none", "scale-down"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_FILL}"},
    # css-scrollbars-1 §3 "Scrollbar Thickness: the scrollbar-width property".
    "scrollbar-width": {"values": ["auto", "thin", "none"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    # css-ui-4 §4.1 "Resizing Boxes: the resize property", with Chrome 155's `auto`.
    "resize": {"values": ["none", "both", "horizontal", "vertical", "block", "inline", "auto"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NONE}"},
    # SVG 2 §13.10.2 "The 'text-rendering' property".
    "text-rendering": {"values": ["auto", "optimizespeed", "optimizelegibility", "geometricprecision"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},

    # https://drafts.csswg.org/css-flexbox/

    "flex-direction": {"values": ["row", "row-reverse", "column", "column-reverse"], "initial": "&(lxb_css_property_flex_direction_t) {.type = LXB_CSS_FLEX_DIRECTION_ROW}"},
    "flex-wrap": {"values": ["nowrap", "wrap", "wrap-reverse"], "initial": "&(lxb_css_property_flex_wrap_t) {.type = LXB_CSS_FLEX_WRAP_NOWRAP}"},
    "flex-flow": {"values": [], "longhands": ["flex-direction", "flex-wrap"], "initial": "&(lxb_css_property_flex_flow_t) {.type_direction = LXB_CSS_FLEX_DIRECTION_ROW, .wrap = LXB_CSS_FLEX_WRAP_NOWRAP}"},
    "flex": {"values": ["none"], "initial": "&(lxb_css_property_flex_t) {.type = LXB_CSS_VALUE__UNDEF, .grow = {.type = LXB_CSS_FLEX_GROW__NUMBER, .number = {.num = 0, .is_float = false}}, .shrink = {.type = LXB_CSS_FLEX_SHRINK__NUMBER, .number = {.num = 1, .is_float = false}}, .basis = {.type = LXB_CSS_WIDTH_AUTO, %s}}" % (length_0)},
    "flex-grow": {"values": ["_number", "_math"], "initial": "&(lxb_css_property_flex_grow_t) {.type = LXB_CSS_FLEX_GROW__NUMBER, .number = {.num = 0, .is_float = false}}"},
    "flex-shrink": {"values": ["_number", "_math"], "initial":  "&(lxb_css_property_flex_shrink_t) {.type = LXB_CSS_FLEX_SHRINK__NUMBER, .number = {.num = 1, .is_float = false}}"},
    "flex-basis": {"values": ["content"], "initial": "&(lxb_css_property_flex_basis_t) {.type = LXB_CSS_WIDTH_AUTO, %s}" % length_0},

    # https://drafts.csswg.org/css-align/ §5.1, §6.1, §6.2, §7.1, §7.2: the six alignment longhands, each
    # listing every keyword its `Value:` line names; their state is one grammar over
    # lxb_css_property_alignment_t. §5.2, §6.3 and §7.3's place-* shorthands set them in pairs.

    "align-content": {"values": ["normal", "baseline", "first", "last", "space-between", "space-around", "space-evenly", "stretch", "center", "start", "end", "flex-start", "flex-end", "safe", "unsafe"], "initial": "&(lxb_css_property_align_content_t) {.type = LXB_CSS_ALIGN_CONTENT_NORMAL}"},
    "justify-content": {"values": ["normal", "space-between", "space-around", "space-evenly", "stretch", "center", "start", "end", "flex-start", "flex-end", "left", "right", "safe", "unsafe"], "initial": "&(lxb_css_property_justify_content_t) {.type = LXB_CSS_JUSTIFY_CONTENT_NORMAL}"},
    "align-self": {"values": ["auto", "normal", "stretch", "baseline", "first", "last", "center", "start", "end", "self-start", "self-end", "flex-start", "flex-end", "safe", "unsafe"], "initial": "&(lxb_css_property_align_self_t) {.type = LXB_CSS_ALIGN_SELF_AUTO}"},
    "justify-self": {"values": ["auto", "normal", "stretch", "baseline", "first", "last", "center", "start", "end", "self-start", "self-end", "flex-start", "flex-end", "left", "right", "safe", "unsafe"], "initial": "&(lxb_css_property_justify_self_t) {.type = LXB_CSS_JUSTIFY_SELF_AUTO}"},
    "align-items": {"values": ["normal", "stretch", "baseline", "first", "last", "center", "start", "end", "self-start", "self-end", "flex-start", "flex-end", "safe", "unsafe"], "initial": "&(lxb_css_property_align_items_t) {.type = LXB_CSS_ALIGN_ITEMS_NORMAL}"},
    "justify-items": {"values": ["normal", "stretch", "baseline", "first", "last", "center", "start", "end", "self-start", "self-end", "flex-start", "flex-end", "left", "right", "legacy", "safe", "unsafe"], "initial": "&(lxb_css_property_justify_items_t) {.type = LXB_CSS_JUSTIFY_ITEMS_LEGACY}"},
    "place-content": {"values": [], "longhands": ["align-content", "justify-content"], "initial": "&(lxb_css_property_place_content_t) {.align = {.type = LXB_CSS_ALIGN_CONTENT_NORMAL}, .justify = {.type = LXB_CSS_JUSTIFY_CONTENT_NORMAL}}"},
    "place-self": {"values": [], "longhands": ["align-self", "justify-self"], "initial": "&(lxb_css_property_place_self_t) {.align = {.type = LXB_CSS_ALIGN_SELF_AUTO}, .justify = {.type = LXB_CSS_JUSTIFY_SELF_AUTO}}"},
    "place-items": {"values": [], "longhands": ["align-items", "justify-items"], "initial": "&(lxb_css_property_place_items_t) {.align = {.type = LXB_CSS_ALIGN_ITEMS_NORMAL}, .justify = {.type = LXB_CSS_JUSTIFY_ITEMS_LEGACY}}"},

    # https://drafts.csswg.org/css-gaps-1/ §2.1 "Row and Column Gutters: the row-gap and column-gap properties"
    # and §2.2 "Gap Shorthand: the gap property". §2.1's <line-width> alternative is left out because Chrome
    # 155 refuses it in all four names. §2.4 "Legacy Gap Properties" makes each grid-* name a legacy name alias
    # (css-cascade-5 §3.1 "Property Aliasing"), which the table read below holds.
    "row-gap": {"values": ["normal", "_length", "_percentage", "_math"], "initial": "&(lxb_css_property_row_gap_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "column-width": {"values": ["auto", "_length", "_math"], "initial": "&(lxb_css_property_column_width_t) {.type = LXB_CSS_VALUE_AUTO}"},
    # Chrome's properties of its first flexible box (display: -webkit-box) and the legacy form of css-overflow-4 §5.1's
    # line-clamp, `none | <integer [1,∞]>`.
    "-webkit-box-orient": {"values": ["horizontal", "vertical", "inline-axis", "block-axis"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_HORIZONTAL}"},
    "-webkit-box-direction": {"values": ["normal", "reverse"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "-webkit-box-align": {"values": ["stretch", "start", "end", "center", "baseline"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_STRETCH}"},
    "-webkit-box-pack": {"values": ["start", "end", "center", "justify"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_START}"},
    "-webkit-box-flex": {"values": ["_number", "_math"], "initial": "&(lxb_css_property_flex_grow_t) {.type = LXB_CSS_FLEX_GROW__NUMBER, .number = {.num = 0, .is_float = false}}"},
    "-webkit-box-ordinal-group": {"values": ["_integer", "_math"], "initial": "&(lxb_css_property_column_count_t) {.type = LXB_CSS_VALUE__INTEGER, .integer = {.num = 1}}"},
    "-webkit-line-clamp": {"values": ["none", "_integer", "_math"], "initial": "&(lxb_css_property_column_count_t) {.type = LXB_CSS_VALUE_NONE}"},
    "column-count": {"values": ["auto", "_integer", "_math"], "initial": "&(lxb_css_property_column_count_t) {.type = LXB_CSS_VALUE_AUTO}"},
    "column-height": {"values": ["auto", "_length", "_math"], "initial": "&(lxb_css_property_column_height_t) {.type = LXB_CSS_VALUE_AUTO}"},
    "column-wrap": {"values": ["auto", "wrap", "nowrap"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    "columns": {"values": ["auto"], "longhands": ["column-width", "column-count", "column-height", "column-wrap"], "initial": "&(lxb_css_property_columns_t) {.width = {.type = LXB_CSS_VALUE_AUTO}, .count = {.type = LXB_CSS_VALUE_AUTO}, .height = {.type = LXB_CSS_VALUE_AUTO}}"},
    "column-span": {"values": ["none", "all"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NONE}"},
    "column-fill": {"values": ["balance", "auto"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_BALANCE}"},
    "column-gap": {"values": ["normal", "_length", "_percentage", "_math"], "initial": "&(lxb_css_property_column_gap_t) {.type = LXB_CSS_VALUE_NORMAL}"},
    "gap": {"values": [], "longhands": ["row-gap", "column-gap"], "initial": "&(lxb_css_property_gap_t) {.row = {.type = LXB_CSS_VALUE_NORMAL}, .column = {.type = LXB_CSS_VALUE_NORMAL}}"},

    # https://drafts.csswg.org/css-inline/

    "dominant-baseline": {"values": ["auto", "text-bottom", "alphabetic", "ideographic", "middle", "central", "mathematical", "hanging", "text-top"], "initial": "&(lxb_css_property_dominant_baseline_t) {.type = LXB_CSS_DOMINANT_BASELINE_AUTO}"},
    "vertical-align": {"values": ["first", "last"], "initial": "&(lxb_css_property_vertical_align_t) {.type = LXB_CSS_ALIGNMENT_BASELINE_BASELINE}"},
    "baseline-source": {"values": ["auto", "first", "last"], "initial": "&(lxb_css_property_baseline_source_t) {.type = LXB_CSS_BASELINE_SOURCE_AUTO}"},
    "alignment-baseline": {"values": ["baseline", "text-bottom", "alphabetic", "ideographic", "middle", "central", "mathematical", "text-top"], "initial": "&(lxb_css_property_alignment_baseline_t) {.type = LXB_CSS_ALIGNMENT_BASELINE_BASELINE}"},
    "baseline-shift": {"values": ["_length", "_percentage", "_math", "sub", "super", "top", "center", "bottom"], "initial": "&(lxb_css_property_baseline_shift_t) {.type = LXB_CSS_VALUE__LENGTH, .u = {.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}"},
    "line-height": {"values": ["normal", "_number", "_length", "_percentage"], "initial": "&(lxb_css_property_line_height_t) {.type = LXB_CSS_LINE_HEIGHT_NORMAL}"},

    # https://drafts.csswg.org/css2/#z-index

    "z-index": {"values": ["auto", "_integer", "_math"], "initial": "&(lxb_css_property_z_index_t) {.type = LXB_CSS_Z_INDEX_AUTO}"},

    # https://drafts.csswg.org/css-writing-modes/

    "direction": {"values": ["ltr", "rtl"], "initial": "&(lxb_css_property_direction_t) {.type = LXB_CSS_DIRECTION_LTR}"},
    "unicode-bidi": {"values": ["normal", "embed", "isolate", "bidi-override", "isolate-override", "plaintext"], "initial": "&(lxb_css_property_unicode_bidi_t) {.type = LXB_CSS_UNICODE_BIDI_NORMAL}"},
    "writing-mode": {"values": ["horizontal-tb", "vertical-rl", "vertical-lr", "sideways-rl", "sideways-lr"], "initial": "&(lxb_css_property_writing_mode_t) {.type = LXB_CSS_WRITING_MODE_HORIZONTAL_TB}"},
    "text-orientation": {"values": ["mixed", "upright", "sideways"], "initial": "&(lxb_css_property_text_orientation_t) {.type = LXB_CSS_TEXT_ORIENTATION_MIXED}"},
    "text-combine-upright": {"values": ["none", "all", "digits"], "initial": "&(lxb_css_property_text_combine_upright_t) {.type = LXB_CSS_TEXT_COMBINE_UPRIGHT_NONE}"},

    # css-transforms-2 §9 "The perspective-origin Property": `<position>`, `Initial: 50% 50%`.
    "perspective-origin": {"values": position_values, "initial": "&(lxb_css_property_perspective_origin_t) {.type = LXB_CSS_VALUE__POSITION, .position = " + position_initial("50") + "}"},

    # https://drafts.csswg.org/css-lists-3/ §3.5 "Positioning Markers: The list-style-position property".
    "list-style-position": {"values": ["inside", "outside"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_OUTSIDE}"},
    # css-lists-3 §3.4 "Text-based Markers: the list-style-type property":
    # `<counter-style> | <string> | none`, with css-counter-styles-3 §5's `<counter-style>`.
    "list-style-type": {"values": ["none", "_string", "_counter_style", "_custom_ident", "symbols"] + counter_style_names + symbols_type, "initial": "&(lxb_css_property_list_style_type_t) {.type = LXB_CSS_VALUE__COUNTER_STYLE, .counter_style = {.type = LXB_CSS_VALUE_DISC}}"},

    # https://drafts.csswg.org/css-content-3/ §1 "Inserting and Replacing Content: the content property":
    # `normal | none | [ <content-replacement> | <content-list> ] [/ <alt-text> ]?`, over the items Chrome 155
    # accepts: <string>, <url>, counter(), counters() and the four quote keywords.
    "content": {"values": ["normal", "none", "open-quote", "close-quote", "no-open-quote", "no-close-quote", "counter", "counters", "_string", "_url", "_list"], "initial": "&(lxb_css_property_content_t) {.type = LXB_CSS_VALUE_NORMAL}"},

    # css-lists-3 §4.1 "Creating Counters: the counter-reset property" and §4.2 "Manipulating Counter Values: the
    # counter-increment and counter-set properties": `[ <counter-name> <integer>? ]+ | none`, without §4.1's
    # reversed(), which Chrome 155 refuses (css15-chrome/ctr1-chrome155.txt).
    "counter-reset": {"values": ["none", "_list"], "initial": "&(lxb_css_property_counter_reset_t) {.type = LXB_CSS_VALUE_NONE}"},
    "counter-increment": {"values": ["none", "_list"], "initial": "&(lxb_css_property_counter_increment_t) {.type = LXB_CSS_VALUE_NONE}"},
    "counter-set": {"values": ["none", "_list"], "initial": "&(lxb_css_property_counter_set_t) {.type = LXB_CSS_VALUE_NONE}"},
    # css-content-3 §4.1 "Quotation Mark System: the quotes property": `auto | none | [ <string> <string> ]+`, the
    # grammar Chrome 155 parses (no `bikeshed-this` and no `match-parent`; css16-chrome/qt1-chrome155.txt).
    "quotes": {"values": ["auto", "none", "_list"], "initial": "&(lxb_css_property_quotes_t) {.type = LXB_CSS_VALUE_AUTO}"},

    # https://drafts.csswg.org/css-overflow/

    # css-overflow-3 §3.1 "Managing Overflow: the overflow-x, overflow-y, and overflow properties": `overlay`
    # is a legacy value alias of `auto`, and `overflow` is a shorthand of overflow-x and overflow-y.
    "overflow-x": {"values": ["visible", "hidden", "clip", "scroll", "auto"], "aliases": ["overlay"], "initial": "&(lxb_css_property_overflow_x_t) {.type = LXB_CSS_OVERFLOW_X_VISIBLE}"},
    "overflow-y": {"values": ["visible", "hidden", "clip", "scroll", "auto"], "aliases": ["overlay"], "initial": "&(lxb_css_property_overflow_y_t) {.type = LXB_CSS_OVERFLOW_Y_VISIBLE}"},
    "overflow": {"values": [], "longhands": ["overflow-x", "overflow-y"], "initial": "&(lxb_css_property_overflow_t) {.x = LXB_CSS_OVERFLOW_X_VISIBLE, .y = LXB_CSS_OVERFLOW_Y_VISIBLE}"},
    "overflow-block": {"values": ["visible", "hidden", "clip", "scroll", "auto"], "initial": "&(lxb_css_property_overflow_block_t) {.type = LXB_CSS_OVERFLOW_BLOCK_VISIBLE}"},
    "overflow-inline": {"values": ["visible", "hidden", "clip", "scroll", "auto"], "initial": "&(lxb_css_property_overflow_inline_t) {.type = LXB_CSS_OVERFLOW_INLINE_VISIBLE}"},

    "text-overflow": {"values": ["clip", "ellipsis", "_string"], "initial": "&(lxb_css_property_text_overflow_t) {.type = LXB_CSS_TEXT_OVERFLOW_CLIP}"},

    # https://drafts.csswg.org/css-text-decor/

    "text-decoration-line": {"values": ["none", "underline", "overline", "line-through", "blink"], "initial": "&(lxb_css_property_text_decoration_line_t) {.type = LXB_CSS_TEXT_DECORATION_LINE_NONE}"},
    "text-decoration-style": {"values": ["solid", "double", "dotted", "dashed", "wavy"], "initial": "&(lxb_css_property_text_decoration_style_t) {.type = LXB_CSS_TEXT_DECORATION_STYLE_SOLID}"},
    "text-decoration-color": {"values": [], "initial": "&(lxb_css_property_text_decoration_color_t) {.type = LXB_CSS_COLOR_CURRENTCOLOR}"},
    # css-text-decor-4 §2.4 "Text Decoration Line Thickness: the text-decoration-thickness property" and §2.8 "Text Underline
    # Offset: the text-underline-offset property", with Chrome's `-webkit-text-fill-color`.
    "text-decoration-thickness": {"values": ["auto", "from-font", "_length", "_percentage", "_math"], "initial": "&(lxb_css_property_text_decoration_thickness_t) {.type = LXB_CSS_VALUE_AUTO}"},
    "text-underline-offset": {"values": ["auto", "_length", "_percentage", "_math"], "initial": "&(lxb_css_property_text_underline_offset_t) {.type = LXB_CSS_VALUE_AUTO}"},
    "text-decoration-skip-ink": {"values": ["auto", "none", "all"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_AUTO}"},
    "-webkit-text-fill-color": {"values": [], "initial": "&(lxb_css_property__webkit_text_fill_color_t) {.type = LXB_CSS_COLOR_CURRENTCOLOR}"},
    "text-decoration": {"values": [], "longhands": ["text-decoration-line", "text-decoration-thickness", "text-decoration-style", "text-decoration-color"], "initial": "&(lxb_css_property_text_decoration_t) {.line = {.type = LXB_CSS_TEXT_DECORATION_LINE_NONE}, .thickness = {.type = LXB_CSS_VALUE_AUTO}, .style = {.type = LXB_CSS_TEXT_DECORATION_STYLE_SOLID}, .color = {.type = LXB_CSS_COLOR_CURRENTCOLOR}}"},

    # https://svgwg.org/svg2-draft/painting.html — SVG 2 §13.4 "Fill properties" and §13.5 "Stroke properties".
    # stroke-linejoin keeps the three keywords Chrome 155 parses (`miter-clip` and `arcs` fail CSS.supports).

    "fill": {"values": ["none", "context-fill", "context-stroke", "_color", "_url"], "initial": "&(lxb_css_property_fill_t) {.type = LXB_CSS_FILL__COLOR, .color = {.type = LXB_CSS_VALUE_BLACK}}"},
    "fill-rule": {"values": ["nonzero", "evenodd"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NONZERO}"},
    "fill-opacity": {"values": ["_number", "_percentage"], "initial": "&(lxb_css_property_fill_opacity_t) {.type = LXB_CSS_VALUE__NUMBER, .u = {.number = {.num = 1, .is_float = false}}}"},
    "stroke": {"values": ["none", "context-fill", "context-stroke", "_color", "_url"], "initial": "&(lxb_css_property_stroke_t) {.type = LXB_CSS_VALUE_NONE}"},
    "stroke-opacity": {"values": ["_number", "_percentage"], "initial": "&(lxb_css_property_stroke_opacity_t) {.type = LXB_CSS_VALUE__NUMBER, .u = {.number = {.num = 1, .is_float = false}}}"},
    "stroke-width": {"values": ["_number", "_length", "_percentage"], "initial": "&(lxb_css_property_stroke_width_t) {.type = LXB_CSS_VALUE__LENGTH, .u = {.length = {.num = 1, .is_float = false, .unit = (lxb_css_unit_t) LXB_CSS_UNIT_PX}}}"},
    "stroke-linecap": {"values": ["butt", "round", "square"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_BUTT}"},
    "stroke-linejoin": {"values": ["miter", "round", "bevel"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_MITER}"},
    "stroke-miterlimit": {"values": ["_number", "_math"], "initial": "&(lxb_css_property_stroke_miterlimit_t) {.type = LXB_CSS_VALUE__NUMBER, .number = {.num = 4, .is_float = false}}"},
    "stroke-dasharray": {"values": ["none", "_list"], "initial": "&(lxb_css_property_stroke_dasharray_t) {.type = LXB_CSS_VALUE_NONE}"},
    "stroke-dashoffset": {"values": ["_number", "_length", "_percentage"], "initial": "&(lxb_css_property_stroke_dashoffset_t) {.type = LXB_CSS_VALUE__LENGTH, .u = {.length = {.num = 0, .is_float = false, .unit = LXB_CSS_UNIT_PX}}}"},

    # https://svgwg.org/svg2-draft/pservers.html — SVG 2 §14.2.4.2 "Properties" of a gradient stop.

    "stop-color": {"values": [], "initial": "&(lxb_css_property_stop_color_t) {.type = LXB_CSS_COLOR_BLACK}"},
    "stop-opacity": {"values": ["_number", "_percentage"], "initial": "&(lxb_css_property_stop_opacity_t) {.type = LXB_CSS_VALUE__NUMBER, .u = {.number = {.num = 1, .is_float = false}}}"},

    # css-ui-4 §6.1 "Switching appearance: the appearance property". Chrome 155.0.8059.84 parses none, auto,
    # base-select, textfield, menulist-button and the <compat-auto> keywords, and refuses `base` and the
    # non-standard push-button, square-button, slider-horizontal, inner-spin-button, media-* and searchfield-cancel-button (CSS.supports false under both
    # names; paint11-chrome/appkw-chrome155.txt, lane scratchpad).
    "appearance": {"values": ["none", "auto", "base-select", "textfield", "menulist-button", "searchfield", "textarea", "checkbox", "radio", "menulist", "listbox", "meter", "progress-bar", "button"], "keyword": True, "initial": "&(lxb_css_property__keyword_t) {.type = LXB_CSS_VALUE_NONE}"}
}

# css-cascade-5 §3.1 "Property Aliasing": the legacy names of the properties above, which are further keys of the row's one
# property. engine/csspropgen.mjs writes the table they are read from, the followed Chrome's own.
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)),
                       "../../../../host/browser/core/css/css_legacy_name_alias.c")) as aliases_c:
    for alias, target in re.findall(r'\{ "([a-z-]+)", "([a-z-]+)" \}', aliases_c.read()):
        if target in styles:
            styles[target].setdefault("name_aliases", []).append(alias)

compiles = [
    ["at_rule", at_rules, False],
    ["property", styles, True]
]

global_values = {
    "initial": [], "inherit": [], "unset": [], "revert": []
}

# Units

unit_absolute = {
    "cm": [], "mm": [], "q": [], "in": [], "pc": [],
    "pt": [], "px": []
}

# css-values-4 §6.1.1 "Font-relative Lengths: the em, rem, ex, rex, cap, rcap, ch, rch, ic, ric, lh, rlh
# units"; §6.1.2 "Viewport-percentage Lengths: the *vw, *vh, *vi, *vb, *vmin, *vmax units" in the default
# family and in §6.1.2.1 "The Large, Small, and Dynamic Viewport Sizes"' three, each its own unit, since a page
# compares `100dvh` with `100lvh`; css-conditional-5 §7 "Container Relative Lengths: the cqw, cqh, cqi, cqb,
# cqmin, cqmax units".
unit_relative = {
    "cap": [], "ch": [], "em": [], "ex": [], "ic": [], "lh": [],
    "rcap": [], "rch": [], "rem": [], "rex": [], "ric": [], "rlh": [],
    "vb": [], "vh": [], "vi": [], "vmax": [], "vmin": [], "vw": [],
    "svb": [], "svh": [], "svi": [], "svmax": [], "svmin": [], "svw": [],
    "lvb": [], "lvh": [], "lvi": [], "lvmax": [], "lvmin": [], "lvw": [],
    "dvb": [], "dvh": [], "dvi": [], "dvmax": [], "dvmin": [], "dvw": [],
    "cqb": [], "cqh": [], "cqi": [], "cqmax": [], "cqmin": [], "cqw": []
}

unit_angle = {
    "deg": [],
    "grad": [],
    "rad": [],
    "turn": []
}

unit_frequency = {
    "Hz": [], "kHz": []
}

unit_resolution = {
    "dpi": [], "dpcm": [], "dppx": [], "x": []
}

unit_duration = {
    "s": [], "ms": []
}

# css-grid-2 §7.2.4 "Flexible Lengths: the fr unit": "A flexible length or <flex> is a dimension with the fr
# unit". Last in `units`, so the ids of every earlier group are unchanged.
unit_flex = {
    "fr": []
}

units = [
    ["absolute", unit_absolute],
    ["relative", unit_relative],
    ["angle", unit_angle],
    ["frequency", unit_frequency],
    ["resolution", unit_resolution],
    ["duration", unit_duration],
    ["flex", unit_flex]
]

class Pseudo:
    prefix = "LXB_CSS_"
    const_tmp = "tmp/const.h"
    res_tmp = "tmp/res.h"
    types_tmp = "tmp/types.h"
    value_const_tmp = "tmp/value_const.h"
    value_res_tmp = "tmp/value_res.h"

    def make(self, prefix, values, is_at_rule):
        idx = 0
        entries = []
        callbacks = []
        longhand_arrays = []
        aliases = []
        data_name = "lxb_css_{}_data".format(prefix)

        arr = list(values.keys())
        arr.sort()
        arr.insert(0, "_undef")
        arr.insert(1, "_custom")

        res = LXB.Res("lxb_css_entry_data_t", data_name, False,
                      self.make_enum_name(prefix, "_LAST_ENTRY"))

        if is_at_rule:
            res = LXB.Res("lxb_css_entry_at_rule_data_t", data_name, False,
                          self.make_enum_name(prefix, "_LAST_ENTRY"))

        frmt_enum = LXB.FormatEnum("{}{}_type_t".format(self.prefix.lower(),
                                                        self.make_name(prefix)))

        for name in arr:
            origin = name
            name = self.make_name(name)
            enum_name = self.make_enum_name(prefix, name)
            func_name = "lxb_css_{}_state_{}".format(prefix, name)

            if is_at_rule:
                func_name = "&lxb_css_{}_{}_cb".format(prefix, name)

            if origin not in values or "hide" not in values[origin] or values[origin]["hide"] == False:
                frmt_enum.append(enum_name, "0x{0:04x}".format(idx))
                idx += 1

            create = "lxb_css_{}_{}_create".format(prefix, name)
            destroy = "lxb_css_{}_{}_destroy".format(prefix, name)
            serialize = "lxb_css_{}_{}_serialize".format(prefix, name)
            # A keyword row ("keyword": True) is one keyword of its "values"; it shares one state and one value
            # type, lxb_css_property__keyword_t, and its entry lists the keywords' value ids.
            keyword = not is_at_rule and origin in values and values[origin].get("keyword", False)
            keyword_c = ", NULL, 0"
            if keyword:
                func_name = "lxb_css_{}_state__keyword".format(prefix)
                create = "lxb_css_{}__keyword_create".format(prefix)
                destroy = "lxb_css_{}__keyword_destroy".format(prefix)
                serialize = "lxb_css_{}__keyword_serialize".format(prefix)
                kw = values[origin]["values"]
                arr_name = "lxb_css_{}_{}_keywords".format(prefix, name)
                longhand_arrays.append("static const uintptr_t {}[{}] = {{\n    {}\n}};\n".format(
                    arr_name, len(kw), ",\n    ".join(self.make_enum_name("value", v) for v in kw)))
                keyword_c = ",\n     {}, {}".format(arr_name, len(kw))
            # An at-rule entry (lxb_css_entry_at_rule_data_t) has no serialize callback; a property entry
            # (lxb_css_entry_data_t) does. A shorthand also names its longhands and the callbacks between its
            # value and theirs.
            callbacks_c = "{}, {}".format(create, destroy)
            if not is_at_rule:
                callbacks_c += ", {}".format(serialize)

            shorthand_c = ""
            if not is_at_rule:
                longhands = values[origin].get("longhands") if origin in values else None
                if longhands:
                    arr_name = "lxb_css_{}_{}_longhands".format(prefix, name)
                    longhand_arrays.append("static const uintptr_t {}[{}] = {{\n    {}\n}};\n".format(
                        arr_name, len(longhands),
                        ",\n    ".join(self.make_enum_name(prefix, self.make_name(lh)) for lh in longhands)))
                    shorthand_c = ",\n     {}, {}, lxb_css_{}_{}_longhand, lxb_css_{}_{}_compose".format(
                        arr_name, len(longhands), prefix, name, prefix, name)
                else:
                    shorthand_c = ", NULL, 0, NULL, NULL"
                shorthand_c += keyword_c

            if name == "_undef":
                res.append("{{(lxb_char_t *) \"#undef\", 6, {}, {},\n"
                           "     {}, {}{}}}".format(
                               enum_name, func_name, callbacks_c,
                               "(void *) (uintptr_t) " + enum_name, shorthand_c
                            ))
            elif name == "_custom":
                res.append("{{(lxb_char_t *) \"#сustom\", 7, {}, {},\n"
                           "     {}, {}{}}}".format(
                               enum_name, func_name, callbacks_c,
                               "(void *) (uintptr_t) " + enum_name, shorthand_c
                            ))
            elif "hide" not in values[origin] or values[origin]["hide"] == False:
                res.append("{{(lxb_char_t *) \"{}\", {}, {}, {},\n"
                           "     {},\n"
                           "     {}{}}}".format(origin, len(name),
                                enum_name, func_name, callbacks_c,
                                values[origin]["initial"], shorthand_c
                            ))

                entries.append({"key": origin,
                                "value": "(void *) &{}[{}]".format(data_name, enum_name)})

                # A legacy name alias is one more key of the name hash onto the same entry, and a row of
                # the alias table, which names it for the spellings a CSSOM installer enumerates.
                for alias in values[origin].get("name_aliases", []):
                    entries.append({"key": alias,
                                    "value": "(void *) &{}[{}]".format(data_name, enum_name)})
                    aliases.append("{{(lxb_char_t *) \"{}\", {}, {}}}".format(alias, len(alias), enum_name))

            if is_at_rule:
                func_name = re.sub(r'^\&', '', func_name)

                cb = "static const lxb_css_syntax_cb_at_rule_t {} = {{\n".format(func_name)

                func_name = re.sub(r'_cb$', '', func_name)

                cb += "    .prelude = {}_prelude,\n".format(func_name)
                cb += "    .prelude_end = {}_prelude_end,\n".format(func_name)
                cb += "    .block = {}_block,\n".format(func_name)
                cb += "    .cb.failed = {}_prelude_failed,\n".format(func_name)
                cb += "    .cb.end = {}_end\n".format(func_name)
                cb += "};\n"

                callbacks.append(cb)

        frmt_enum.append(self.make_enum_name(prefix, "_LAST_ENTRY"),
                                             "0x{0:04x}".format(idx))

        shs = LXB.SHS(entries, 0, False)
        test = shs.make_test(5, 256)
        shs.table_size_set(test[0][2])

        result_enum = frmt_enum.build(typedef = "uintptr_t")
        result_res = res.create(rate = 1, is_const = True)
        if longhand_arrays:
            result_res = "\n".join(longhand_arrays) + "\n" + "".join(result_res)
        if aliases:
            result_res = "".join(result_res) + "\nstatic const lxb_css_data_t {}_aliases[{}] = {{\n    {}\n}};\n".format(
                "lxb_css_{}".format(prefix), len(aliases), ",\n    ".join(aliases))
        result_sh = shs.create("lxb_css_{}_shs".format(prefix), rate = 1)

        print(self.shs_stat(shs))

        return [result_enum, result_res, result_sh, callbacks]

    def make_value(self, values):
        vals_hash = []
        all_vals = {}
        results = []

        arr = list(values.keys())
        arr.sort()

        res = LXB.Res("lxb_css_data_t", "lxb_css_value_data", False,
                      self.make_enum_name("VALUE", "_LAST_ENTRY"))

        all_props_enum = LXB.FormatEnum("{}{}_type_t".format(self.prefix.lower(),
                                                             "value"))
        all_vals["_undef"] = 0
        values_idx = 1

        base_name = self.make_enum_name("value", "_undef")
        all_props_enum.append(base_name, "0x{0:04x}".format(all_vals["_undef"]))
        res.append("{{(lxb_char_t *) \"{}\", {}, {}}}".format("_undef", len("_undef"), base_name))

        for val in global_values:
            all_vals[val] = values_idx
            values_idx += 1

            base_name = self.make_enum_name("value", val)
            all_props_enum.append(base_name, "0x{0:04x}".format(all_vals[val]))
            vals_hash.append({"key": val.lower(), "value": "(void *) {}".format(base_name)})
            res.append("{{(lxb_char_t *) \"{}\", {}, {}}}".format(val, len(val), base_name))

        for name in arr:
            if "values" not in values[name]:
                continue

            vals = values[name]["values"]
            origin = name
            name = self.make_name(name)

            prop_enum = LXB.FormatEnum("{}{}_type_t".format(self.prefix.lower(),
                                                             self.make_name(name)))

            for val in vals:
                base_name = self.make_enum_name("value", val)

                if val not in all_vals:
                    all_vals[val] = values_idx
                    values_idx += 1

                    all_props_enum.append(base_name, "0x{0:04x}".format(all_vals[val]))
                    vals_hash.append({"key": val.lower(), "value": "(void *) {}".format(base_name)})

                    res.append("{{(lxb_char_t *) \"{}\", {}, {}}}".format(val, len(val), base_name))

                enum_name = self.make_enum_name(name, val)
                prop_enum.append(enum_name, base_name)

            # A legacy value alias (css-cascade-5 §4.1.1 "Value Aliasing") is a value the property's state
            # parses and stores as another of its values, so it has a value id and no member of the
            # property's own enum.
            for val in values[origin].get("aliases", []):
                if val not in all_vals:
                    base_name = self.make_enum_name("value", val)
                    all_vals[val] = values_idx
                    values_idx += 1

                    all_props_enum.append(base_name, "0x{0:04x}".format(all_vals[val]))
                    vals_hash.append({"key": val.lower(), "value": "(void *) {}".format(base_name)})

                    res.append("{{(lxb_char_t *) \"{}\", {}, {}}}".format(val, len(val), base_name))

            result_enum = prop_enum.build(typedef = "unsigned int")
            results.append(result_enum)

            print("\n".join(result_enum))

        all_vals["_last_entry"] = values_idx
        base_name = self.make_enum_name("value", "_last_entry")
        all_props_enum.append(base_name, "0x{0:04x}".format(all_vals["_last_entry"]))

        result_all_enum = all_props_enum.build(typedef = "unsigned int")
        print("\n".join(result_all_enum))

        result_res = res.create(rate = 1, is_const = True)

        vals_shs = LXB.SHS(vals_hash, 0, False)
        test = vals_shs.make_test(5, 256)
        vals_shs.table_size_set(test[0][2])

        values_sh = vals_shs.create("lxb_css_{}_shs".format("value"), rate = 1)

        print(self.shs_stat(vals_shs))

        return [result_all_enum, results, values_sh, result_res]

    def make_units(self, prefix, values):
        result = []
        abre = []
        idx = 1
        data_name = "lxb_css_{}_data".format(prefix)
        enum_name = self.make_enum_name(prefix, "_undef")

        res = LXB.Res("lxb_css_data_t", data_name, False,
                      self.make_enum_name(prefix, "_LAST_ENTRY"))

        res.append("{{(lxb_char_t *) \"#undef\", 6, {}}}".format(enum_name))

        for (title, arr) in values:
            entries = []
            unit_name = "{}_{}".format(prefix, title)

            frmt_enum = LXB.FormatEnum("{}{}_{}_t".format(self.prefix.lower(),
                                                        self.make_name(prefix), title))
            arr = list(arr.keys())
            arr.sort()

            arr.insert(0,"_undef")

            for name in arr:
                enum_name = self.make_enum_name(prefix, name)

                if name == "_undef":
                    undef_name = self.make_enum_name("{}_{}".format(prefix, title), "_begin")
                    frmt_enum.append(undef_name, "0x{0:04x}".format(idx))

                    continue
                else:
                    frmt_enum.append(enum_name, "0x{0:04x}".format(idx))
                    idx += 1

                    res.append("{{(lxb_char_t *) \"{}\", {}, {}}}".format(name, len(name),
                                                                          enum_name))

                    entries.append({"key": name.lower(),
                                    "value": "(void *) &{}[{}]".format(data_name, enum_name)})

                    if title == "absolute" or title == "relative":
                        abre.append({"key": name.lower(),
                                     "value": "(void *) &{}[{}]".format(data_name, enum_name)})

            frmt_enum.append(self.make_enum_name(unit_name, "_LAST_ENTRY"),
                                                 "0x{0:04x}".format(idx))

            shs = LXB.SHS(entries, 0, False)
            test = shs.make_test(5, 256)
            shs.table_size_set(test[0][2])

            result_enum = frmt_enum.build()
            result_sh = shs.create("lxb_css_{}_{}_shs".format(prefix, title), rate = 1)

            result.append([result_enum, result_sh])

            print(self.shs_stat(shs))


        shs = LXB.SHS(abre, 0, False)
        test = shs.make_test(5, 256)
        shs.table_size_set(test[0][2])
        result_sh = shs.create("lxb_css_{}_{}_shs".format(prefix, "absolute_relative"), rate = 1)

        frmt_enum = LXB.FormatEnum("{}{}_t".format(self.prefix.lower(),
                                                   self.make_name(prefix)))
        name = self.make_enum_name(prefix, "_undef")
        frmt_enum.append(name, "0x{0:04x}".format(0))
        name = self.make_enum_name(prefix, "_LAST_ENTRY")
        frmt_enum.append(name, "0x{0:04x}".format(idx))

        result.insert(0, [frmt_enum.build(), []])

        result_res = res.create(rate = 1, is_const = True)

        result_enum = []
        result_sh = [''.join(result_sh)]

#        print(''.join(result_res));

        for arr in result:
            result_enum.append('\n'.join(arr[0]))
            result_enum.append('')
            result_sh.append(''.join(arr[1]))
            result_sh.append('\n\n')

#        print('\n'.join(result_enum))
#        print('\n'.join(result_sh))

        return [result_enum, result_res, result_sh]

    def make_enum_name(self, prefix, name):
        name = re.sub(r"[^a-zA-Z0-9_]", "_", name)
        prefix = re.sub(r"[^a-zA-Z0-9_]", "_", prefix)
        return "{}{}_{}".format(self.prefix, prefix.upper(), name.upper())

    def make_name(self, name):
        return re.sub("[^a-zA-Z0-9]", "_", name)

    def shs_stat(self, shs):
       return "Max deep {}; Used {} of {}".format(shs.max, shs.used, shs.table_size)

    def save(self, prefix, res, save_to, results = [], values = False):

        path = "{}{}".format(save_to, prefix)

        const_save_to = "{}/const.h".format(path)
        res_save_to = "{}/res.h".format(path)
        types_save_to = "{}/types.h".format(path)
        header = "lexbor/css/{}/const.h".format(prefix)

        if os.path.isdir(path) == False:
            os.mkdir(path, 0o755)

        body = ['\n'.join(res[0])]

        if values:
            for lines in results:
                body.append('\n'.join(lines))

        lxb_temp = LXB.Temp(self.const_tmp, const_save_to)

        lxb_temp.pattern_append("%%YEAR%%", COPYRIGHT_YEAR)
        lxb_temp.pattern_append("%%PREFIX%%", prefix.upper())
        lxb_temp.pattern_append("%%BODY%%", '\n\n'.join(body))

        lxb_temp.build()
        lxb_temp.save()

        if len(res) > 3:
            callbacks = '\n'.join(res[3])

            lxb_temp = LXB.Temp(self.types_tmp, types_save_to)

            lxb_temp.pattern_append("%%YEAR%%", COPYRIGHT_YEAR)
            lxb_temp.pattern_append("%%PREFIX%%", prefix.upper())
            lxb_temp.pattern_append("%%BODY%%", callbacks)

            lxb_temp.build()
            lxb_temp.save()

        print("Const saved to {}".format(const_save_to))

        # res
        lxb_temp = LXB.Temp(self.res_tmp, res_save_to)

        lxb_temp.pattern_append("%%YEAR%%", COPYRIGHT_YEAR)
        lxb_temp.pattern_append("%%PREFIX%%", prefix.upper())
        lxb_temp.pattern_append("%%HEADER%%", header.lower())
        lxb_temp.pattern_append("%%SHS_DATA%%", ''.join(res[1]))
        lxb_temp.pattern_append("%%SHS%%", ''.join(res[2]))

        lxb_temp.build()
        lxb_temp.save()

        print("Res saved to {}".format(res_save_to))

    def save_value(self, prefix, res, save_to):

        path = "{}{}".format(save_to, prefix)

        const_save_to = "{}/const.h".format(path)
        res_save_to = "{}/res.h".format(path)
        header = "lexbor/css/{}/const.h".format(prefix)

        if os.path.isdir(path) == False:
            os.mkdir(path, 0o755)

        body = ['\n'.join(res[0])]

        for set_name in sorted(value_sets):
            members = " \\\n    ".join("X({})".format(self.make_enum_name("value", v)) for v in value_sets[set_name])
            body.append("#define {}(X) \\\n    {}".format(self.make_enum_name("value_set", set_name), members))

        # for lines in res[1]:
        #     body.append('\n'.join(lines))

        lxb_temp = LXB.Temp(self.value_const_tmp, const_save_to)

        lxb_temp.pattern_append("%%YEAR%%", COPYRIGHT_YEAR)
        lxb_temp.pattern_append("%%PREFIX%%", prefix.upper())
        lxb_temp.pattern_append("%%BODY%%", '\n\n'.join(body))

        lxb_temp.build()
        lxb_temp.save()

        print("Const saved to {}".format(const_save_to))

        # res
        lxb_temp = LXB.Temp(self.value_res_tmp, res_save_to)

        lxb_temp.pattern_append("%%YEAR%%", COPYRIGHT_YEAR)
        lxb_temp.pattern_append("%%PREFIX%%", prefix.upper())
        lxb_temp.pattern_append("%%HEADER%%", header.lower())
        lxb_temp.pattern_append("%%SHS_DATA%%", ''.join(res[3]))
        lxb_temp.pattern_append("%%SHS%%", ''.join(res[2]))

        lxb_temp.build()
        lxb_temp.save()

        print("Res saved to {}".format(res_save_to))

    def print_cds(self, values):
        arr = list(values.keys())
        headers = []
        sources = []
        state_headers = []
        state_sources = []
        typedef = []

        for name in arr:
            origin = name.capitalize()
            name = self.make_name(name)

            headers.append("/* {}. */\n".format(origin))
            headers.append("LXB_API void *")
            headers.append("lxb_css_property_{}_create(lxb_css_memory_t *memory);\n".format(name))
            headers.append("LXB_API void *")
            headers.append("lxb_css_property_{}_destroy(lxb_css_memory_t *memory,".format(name))
            headers.append("                            void *style, bool self_destroy);\n")
            headers.append("LXB_API lxb_status_t")
            headers.append("lxb_css_property_{}_serialize(const void *style,".format(name))
            headers.append("                              lexbor_serialize_cb_f cb, void *ctx);\n")

            sources.append("/* {}. */\n".format(origin))
            sources.append("LXB_API void *")
            sources.append("lxb_css_property_{}_create(lxb_css_memory_t *memory)\n{{".format(name))
            sources.append("    return lexbor_mraw_calloc(memory->mraw, sizeof(lxb_css_property_{}_t));".format(name))
            sources.append("}\n")
            sources.append("LXB_API void *")
            sources.append("lxb_css_property_{}_destroy(lxb_css_memory_t *memory,".format(name))
            sources.append("                            void *style, bool self_destroy)\n{")
            sources.append("    return lxb_css_property__undef_destroy(memory, style, self_destroy);")
            sources.append("}\n")
            sources.append("LXB_API lxb_status_t")
            sources.append("lxb_css_property_{}_serialize(const void *style,".format(name))
            sources.append("                              lexbor_serialize_cb_f cb, void *ctx)\n{")
            sources.append("    return LXB_STATUS_ERROR;")
            sources.append("}\n")

            state_headers.append("LXB_API bool")
            state_headers.append("lxb_css_property_state_{}(lxb_css_parser_t *parser,".format(name))
            state_headers.append("                          const lxb_css_syntax_token_t *token, void *ctx);")

            state_sources.append("bool")
            state_sources.append("lxb_css_property_state_{}(lxb_css_parser_t *parser,".format(name))
            state_sources.append("                          const lxb_css_syntax_token_t *token, void *ctx)\n{")
            state_sources.append("    return lxb_css_parser_failed(parser);")
            state_sources.append("}\n")

            typedef.append("lxb_css_property_{}_t    *{};".format(name, name))

        print('\n'.join(headers))
        print("\n\n")
        print('\n'.join(sources))

        print("\n\n\n\n\n\n")

        print('\n'.join(state_headers))
        print("\n\n")
        print('\n'.join(state_sources))

        print("\n\n\n\n\n\n")

        print('\n'.join(typedef))

if __name__ == "__main__":
    ps = Pseudo()

    vals_res = ps.make_value(styles)
    ps.save_value("value", vals_res, "../../../source/lexbor/css/")

    for entry in compiles:
        print("Compile {}:".format(entry[0]))

        lw = entry[0].lower()
        res = ps.make(lw, entry[1], (entry[1] == at_rules))
        ps.save(lw, res, "../../../source/lexbor/css/", vals_res[1], entry[2])

    res = ps.make_units("unit", units)
    ps.save("unit", res, "../../../source/lexbor/css/")

    print("Done")

    # ps.print_cds(styles)
