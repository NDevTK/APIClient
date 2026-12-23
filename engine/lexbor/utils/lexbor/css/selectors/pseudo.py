# Generates lexbor's selector pseudo-class and pseudo-element tables (css/selectors/pseudo_const.h and
# pseudo_res.h) from the data below. Run: python3 -I engine/lexbor/utils/lexbor/css/selectors/pseudo.py
import sys, re, os

ABS_PATH = os.path.dirname(os.path.abspath(__file__))
sys.path.append("{}/../../lexbor/".format(ABS_PATH))
sys.dont_write_bytecode = True
# The templates (tmp/) and the output (../../../../source/) are named relative to this directory.
os.chdir(ABS_PATH)

import LXB

lxb_css_selectors_state_function_end = "lxb_css_selectors_state_function_end"
# The argument is one compound selector.
lxb_css_selectors_state_function_compound = "lxb_css_selectors_state_function_compound"

# Which pseudo-elements a pseudo-class may follow, as the pseudo-element families of `pseudo_elements`
# below (`follow`). Selectors 4 §3.6.3 "Pseudo-classing Pseudo-elements" lets "any pseudo-element be followed
# by any combination of the logical combination pseudo-classes and the user action pseudo-classes"; Chrome
# 155.0.8059.84 admits fewer, per family, and the engine follows it: `::before:hover` and `::marker:hover` are
# invalid there, `::file-selector-button:hover` and `::-webkit-scrollbar:hover` are valid (measured with
# CSSStyleSheet.insertRule and querySelector, $S/css13-pe-matrix-chrome155.txt and css13-pe-classes-chrome155.txt).
USER_ACTION = ["USER_ACTION", "ELEMENT_BACKED", "SCROLL_MARKER", "SCROLL_BUTTON"]
ELEMENT_BACKED = ["ELEMENT_BACKED"]

pseudo_classes = {
    # https://drafts.csswg.org/selectors-4/#overview
    "any-link": ELEMENT_BACKED, "link": ELEMENT_BACKED,
    "visited": ELEMENT_BACKED, "target": ELEMENT_BACKED,
    "scope": [], "current": ["SEARCH_TEXT"],
    "past": ELEMENT_BACKED, "future": ELEMENT_BACKED,
    "active": USER_ACTION + ["SCROLLBAR"], "hover": USER_ACTION + ["SCROLLBAR", "SCROLL_MARKER_GROUP"],
    "focus": USER_ACTION, "focus-within": USER_ACTION + ["SCROLL_MARKER_GROUP"],
    "focus-visible": USER_ACTION,
    "enabled": ["ELEMENT_BACKED", "SCROLLBAR", "SCROLL_BUTTON"],
    "disabled": ["ELEMENT_BACKED", "SCROLLBAR", "SCROLL_BUTTON"],
    "read-write": ELEMENT_BACKED, "read-only": ELEMENT_BACKED,
    "placeholder-shown": ELEMENT_BACKED, "default": ELEMENT_BACKED,
    "checked": ELEMENT_BACKED, "indeterminate": ELEMENT_BACKED, "valid": ELEMENT_BACKED,
    "invalid": ELEMENT_BACKED, "in-range": ELEMENT_BACKED, "out-of-range": ELEMENT_BACKED,
    "required": ELEMENT_BACKED, "optional": ELEMENT_BACKED,
    "user-valid": ELEMENT_BACKED, "user-invalid": ELEMENT_BACKED, "root": [], "empty": [], "first-child": [],
    "last-child": [], "only-child": ["VIEW_TRANSITION"], "first-of-type": [],
    "last-of-type": [], "only-of-type": [],

    # https://drafts.csswg.org/css-shadow-1/#host-selector
    "host": [],

    # https://fullscreen.spec.whatwg.org/#index
    "fullscreen": ELEMENT_BACKED,

    # https://html.spec.whatwg.org/multipage/semantics-other.html#pseudo-classes
    "defined": ELEMENT_BACKED, "popover-open": ELEMENT_BACKED, "modal": ELEMENT_BACKED,
    "open": ELEMENT_BACKED,
    "playing": ELEMENT_BACKED, "paused": ELEMENT_BACKED, "muted": ELEMENT_BACKED, "seeking": ELEMENT_BACKED,
    "stalled": ELEMENT_BACKED, "buffering": ELEMENT_BACKED, "volume-locked": ELEMENT_BACKED,
    "autofill": ELEMENT_BACKED, "picture-in-picture": ELEMENT_BACKED, "active-view-transition": ELEMENT_BACKED,
    "xr-overlay": ELEMENT_BACKED,

    # https://drafts.csswg.org/css-overflow-5/
    "target-current": ELEMENT_BACKED, "target-before": ELEMENT_BACKED, "target-after": ELEMENT_BACKED,

    # Chrome's own names, `-webkit-any-link`, `-webkit-autofill` and `-webkit-full-screen` being second ones; the last lines are
    # the states of a scrollbar's parts, valid and matching nothing on an element.
    "-webkit-any-link": ELEMENT_BACKED, "-webkit-autofill": ELEMENT_BACKED,
    "-webkit-full-screen": ELEMENT_BACKED, "-webkit-full-screen-ancestor": ELEMENT_BACKED,
    "-webkit-full-page-media": ELEMENT_BACKED, "-webkit-drag": ELEMENT_BACKED,
    "window-inactive": ["SCROLLBAR", "SELECTION"] + ELEMENT_BACKED, "horizontal": ["SCROLLBAR"], "vertical": ["SCROLLBAR"],
    "start": ["SCROLLBAR"], "end": ["SCROLLBAR"], "increment": ["SCROLLBAR"], "decrement": ["SCROLLBAR"],
    "single-button": ["SCROLLBAR"], "double-button": ["SCROLLBAR"], "no-button": ["SCROLLBAR"],
    "corner-present": ["SCROLLBAR"]
}

pseudo_class_functions_dict = {
    # [callback end function, can empty, combinator, forgiving, comma, the families it may follow]
    # The logical combinations (:is, :where, :not) follow any pseudo-element and pass the restriction to
    # their arguments; :has follows none. :is() and :where() may be empty: Selectors 4 §16.1's forgiving
    # list "might be empty" once its invalid items are removed.
    #
    # https://drafts.csswg.org/selectors-4/#overview
    "not": [lxb_css_selectors_state_function_end, False, "CLOSE", False, True, ["LOGICAL"]],
    "is": ["lxb_css_selectors_state_function_forgiving", True, "CLOSE", True, True, ["LOGICAL"]],
    "where": ["lxb_css_selectors_state_function_forgiving", True, "CLOSE", True, True, ["LOGICAL"]],
    "has": ["lxb_css_selectors_state_function_forgiving_relative", False, "DESCENDANT", True, True, []],
    "dir": [lxb_css_selectors_state_function_end, False, "CLOSE", False, False, ELEMENT_BACKED],
    "lang": [lxb_css_selectors_state_function_end, False, "CLOSE", False, False, ELEMENT_BACKED],
    # What Chrome keeps of Selectors 4's :is() under its first name: an invalid item fails the whole.
    "-webkit-any": ["lxb_css_selectors_state_function_any", False, "CLOSE", False, True, ["LOGICAL"]],
    "current": [lxb_css_selectors_state_function_end, False, "CLOSE", False, True, []],
    # https://drafts.csswg.org/css-shadow-1/#host-selector
    "host": [lxb_css_selectors_state_function_compound, False, "CLOSE", False, False, []],
    "host-context": [lxb_css_selectors_state_function_compound, False, "CLOSE", False, False, []],
    "nth-child": [lxb_css_selectors_state_function_end, False, "CLOSE", False, True, []],
    "nth-last-child": [lxb_css_selectors_state_function_end, False, "CLOSE", False, True, []],
    "nth-of-type": [lxb_css_selectors_state_function_end, False, "CLOSE", False, False, []],
    "nth-last-of-type": [lxb_css_selectors_state_function_end, False, "CLOSE", False, False, []],
    "nth-col": [lxb_css_selectors_state_function_end, False, "CLOSE", False, False, []],
    "nth-last-col": [lxb_css_selectors_state_function_end, False, "CLOSE", False, False, []]
}


# Each pseudo-element: whether CSS 2's one-colon spelling names it (Selectors 4 §3.6.1 "Syntax": "::before,
# ::after, ::first-line, and ::first-letter"), the family of pseudo-classes that may follow it (above), the
# sub-pseudo-elements it may be followed by (Selectors 4 §3.6.4 "Sub-pseudo-elements"), and which of those
# sets it belongs to. The population and the three sets are Chrome 155.0.8059.84's, measured as the
# pseudo-classes are; css-pseudo-4's ::inactive-selection, ::prefix and ::suffix are invalid there.
#   [legacy, follow family, sub-pseudo-elements it is followed by, sets it is a sub-pseudo-element of]
TREE_ABIDING = ["SLOTTED", "PART"]

pseudo_elements = {
    # https://drafts.csswg.org/css-pseudo-4/#index
    "after": [True, None, "GENERATED", TREE_ABIDING],
    "before": [True, None, "GENERATED", TREE_ABIDING],
    "first-letter": [True, None, None, ["PART"]],
    "first-line": [True, None, None, ["PART"]],
    "grammar-error": [False, None, None, ["PART"]],
    "marker": [False, None, None, ["GENERATED"] + TREE_ABIDING],
    "placeholder": [False, None, None, TREE_ABIDING],
    "selection": [False, "SELECTION", None, ["PART"]],
    "search-text": [False, "SEARCH_TEXT", None, ["PART"]],
    "spelling-error": [False, None, None, ["PART"]],
    "target-text": [False, None, None, ["PART"]],
    "file-selector-button": [False, "USER_ACTION", None, TREE_ABIDING],
    "details-content": [False, "ELEMENT_BACKED", "PART", TREE_ABIDING],
    "interest-button": [False, None, None, TREE_ABIDING],

    # https://fullscreen.spec.whatwg.org/#index
    "backdrop": [False, None, None, TREE_ABIDING],

    # https://drafts.csswg.org/css-forms-1/
    "checkmark": [False, None, None, TREE_ABIDING],
    "picker-icon": [False, None, None, TREE_ABIDING],

    # https://drafts.csswg.org/css-overflow-5/
    "column": [False, None, "COLUMN", ["PART"]],
    "scroll-marker": [False, "SCROLL_MARKER", None, ["PART", "COLUMN"]],
    "scroll-marker-group": [False, "SCROLL_MARKER_GROUP", None, ["PART"]],

    # https://drafts.csswg.org/css-view-transitions-1/
    "view-transition": [False, None, None, TREE_ABIDING],

    # https://w3c.github.io/webvtt/#the-cue-pseudo-element
    "cue": [False, "USER_ACTION", None, ["PART"]],

    # Chrome's prefixed names: the scrollbar parts, and the two that alias ::placeholder and
    # ::file-selector-button. Every other `-webkit-` name is `_unknown_webkit`.
    "-webkit-scrollbar": [False, "SCROLLBAR", None, ["PART"]],
    "-webkit-scrollbar-button": [False, "SCROLLBAR", None, ["PART"]],
    "-webkit-scrollbar-corner": [False, "SCROLLBAR", None, ["PART"]],
    "-webkit-scrollbar-thumb": [False, "SCROLLBAR", None, ["PART"]],
    "-webkit-scrollbar-track": [False, "SCROLLBAR", None, ["PART"]],
    "-webkit-scrollbar-track-piece": [False, "SCROLLBAR", None, ["PART"]],
    "-webkit-resizer": [False, "SCROLLBAR", None, ["PART"]],
    "-webkit-input-placeholder": [False, "USER_ACTION", None, ["PART"]],
    "-webkit-file-upload-button": [False, "USER_ACTION", None, ["PART"]]
}

# Chrome parses any other `::-webkit-` name as a pseudo-element of the user-action family that matches
# nothing; it has the row `_unknown_webkit`, which no name in the hash table reaches.
unknown_webkit = [False, "USER_ACTION", None, ["PART"]]

pseudo_element_functions_dict = {
    # https://drafts.csswg.org/css-shadow-1/#slotted-pseudo, which only a tree-abiding pseudo-element may follow
    # (state.c's lxb_css_selectors_state_pseudo_slotted).
    "slotted": [lxb_css_selectors_state_function_compound, False, "CLOSE", False, False, []],
    # https://drafts.csswg.org/css-shadow-parts-1/#part, which what may follow ::details-content may (state.c's
    # lxb_css_selectors_state_pseudo_part)
    "part": [lxb_css_selectors_state_function_end, False, "CLOSE", False, False, []]
}

FAMILIES = ["LOGICAL", "USER_ACTION", "ELEMENT_BACKED", "SCROLLBAR", "SELECTION", "SEARCH_TEXT",
            "SCROLL_MARKER", "SCROLL_MARKER_GROUP", "SCROLL_BUTTON", "VIEW_TRANSITION"]
SUB_SETS = ["GENERATED", "SLOTTED", "PART", "COLUMN"]

def mask(prefix, names, known):
    for n in names:
        assert n in known, n
    if not names:
        return "0"
    return " | ".join("LXB_CSS_SELECTOR_{}_{}".format(prefix, n) for n in names)

def sorted_names(names, specials):
    return specials + sorted(names)

class Pseudo:
    prefix = "LXB_CSS_SELECTOR_"

    def make(self, pseude_name, arr, kind, data):
        idx = 0
        entries = []
        data_name = "lxb_css_selectors_pseudo_data_{}".format(pseude_name)
        type_data_name = {"class": "lxb_css_selectors_pseudo_data_t",
                          "func": "lxb_css_selectors_pseudo_data_func_t",
                          "element": "lxb_css_selectors_pseudo_element_data_t"}[kind]

        res = LXB.Res(type_data_name, data_name, False,
                      self.make_enum_name(pseude_name, "_LAST_ENTRY"))

        frmt_enum = LXB.FormatEnum("{}{}_id_t".format(self.prefix.lower(),
                                                      self.make_name(pseude_name)))

        for name in arr:
            enum_name = self.make_enum_name(pseude_name, name)

            frmt_enum.append(enum_name, "0x{0:04x}".format(idx))
            idx += 1

            text = {"_undef": "#undef", "_unknown_webkit": "-webkit-"}.get(name, name)
            head = "{{(lxb_char_t *) \"{}\", {}, {}".format(text, len(text), enum_name)

            if kind == "func":
                state = "lxb_css_selectors_state_{}_{}".format(self.make_name(pseude_name),
                                                               self.make_name(name))
                success, can_empty, combinator = lxb_css_selectors_state_function_end, False, "CLOSE"
                forgiving, comma, after = False, False, []

                if name in data:
                    success, can_empty, combinator, forgiving, comma, after = data[name]

                res.append("{},\n     {}, {},\n     "
                           "{{.value = {},\n      .cb.failed = {}, .cb.end = {}}}, {}, {},\n     {}}}".format(
                               head, str(can_empty).lower(), self.make_combinator_name(combinator),
                               state, "lxb_css_state_failed", success, str(forgiving).lower(),
                               str(comma).lower(), mask("FOLLOW", after, FAMILIES)))
            elif kind == "class":
                res.append("{}, {}}}".format(head, mask("FOLLOW", data.get(name, []), FAMILIES)))
            else:
                legacy, family, subs, member = data.get(name, [False, None, None, []])
                follow = ["LOGICAL"] + ([family] if family else []) if name != "_undef" else []
                res.append("{}, {},\n     {}, {}, {}}}".format(
                    head, str(legacy).lower(), mask("FOLLOW", follow, FAMILIES),
                    mask("SUB", [subs] if subs else [], SUB_SETS), mask("SUB", member, SUB_SETS)))

            if name.startswith("_"):
                continue

            entries.append({"key": name,
                            "value": "(void *) &{}[{}]".format(data_name,  enum_name)})

        frmt_enum.append(self.make_enum_name(pseude_name, "_LAST_ENTRY"),
                                             "0x{0:04x}".format(idx))

        shs = LXB.SHS(entries, 0, False)
        test = shs.make_test(5, 256)
        shs.table_size_set(test[0][2])

        result_enum = frmt_enum.build()
        result_res = res.create(rate = 1, is_const = True)
        result_sh = shs.create("lxb_css_selectors_{}_shs".format(pseude_name), rate = 1)

        print(self.shs_stat(shs))

        return [result_enum, result_res, result_sh]

    def make_combinator_name(self, name):
        name = re.sub(r"[^a-zA-Z0-9_]", "_", name)
        return "{}COMBINATOR_{}".format(self.prefix, name.upper())

    def make_enum_name(self, pseudo_name, name):
        name = re.sub(r"[^a-zA-Z0-9_]", "_", name)
        pseudo_name = re.sub(r"[^a-zA-Z0-9_]", "_", pseudo_name)
        return "{}{}_{}".format(self.prefix, pseudo_name.upper(), name.upper())

    def make_name(self, name):
        return re.sub("[^a-zA-Z0-9]", "_", name)

    def shs_stat(self, shs):
       return "Max deep {}; Used {} of {}".format(shs.max, shs.used, shs.table_size)

    def save(self, const_temp_file, const_save_to, res_temp_file, res_save_to):
        res_class = self.make("pseudo_class", sorted_names(pseudo_classes, ["_undef"]),
                              "class", pseudo_classes)
        res_class_function = self.make("pseudo_class_function",
                                       sorted_names(pseudo_class_functions_dict, ["_undef"]),
                                       "func", pseudo_class_functions_dict)
        res_element = self.make("pseudo_element",
                                sorted_names(pseudo_elements, ["_undef", "_unknown_webkit"]),
                                "element", dict(pseudo_elements, _unknown_webkit = unknown_webkit))
        res_element_function = self.make("pseudo_element_function",
                                         sorted_names(pseudo_element_functions_dict, ["_undef"]),
                                         "func", pseudo_element_functions_dict)

        lxb_temp = LXB.Temp(const_temp_file, const_save_to)

        lxb_temp.pattern_append("%%BODY%%",
                                "{}\n\n{}\n\n{}\n\n{}".format('\n'.join(res_class[0]),
                                                        '\n'.join(res_class_function[0]),
                                                        '\n'.join(res_element[0]),
                                                        '\n'.join(res_element_function[0])))

        lxb_temp.build()
        lxb_temp.save()

        print("Const saved to {}".format(const_save_to))

        lxb_temp = LXB.Temp(res_temp_file, res_save_to)

        lxb_temp.pattern_append("%%SHS_DATA%%",
                                "{}\n\n{}\n\n{}\n\n{}".format(''.join(res_class[1]),
                                                        ''.join(res_class_function[1]),
                                                        ''.join(res_element[1]),
                                                        ''.join(res_element_function[1])))
        lxb_temp.pattern_append("%%SHS%%",
                                "{}\n\n{}\n\n{}\n\n{}".format(''.join(res_class[2]),
                                                        ''.join(res_class_function[2]),
                                                        ''.join(res_element[2]),
                                                        ''.join(res_element_function[2])))

        lxb_temp.build()
        lxb_temp.save()

        print("Res saved to {}".format(res_save_to))

if __name__ == "__main__":
    Pseudo().save("tmp/const.h", "../../../../source/lexbor/css/selectors/pseudo_const.h",
                  "tmp/res.h", "../../../../source/lexbor/css/selectors/pseudo_res.h")
