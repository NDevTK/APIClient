//! The keywords and the names of functions that a value can hold, each a number: first those that code asks for by name, then
//! the others as the definitions of the properties bring them.

use renderer_base::hash::Seeded;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Keyword(pub u16);

macro_rules! keywords {
    ($($constant:ident $name:literal,)*) => {
        /// Those that code asks for.
        pub mod kw {
            use super::Keyword;
            #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
            #[repr(u16)]
            enum Place { $($constant),* }
            $(pub const $constant: Keyword = Keyword(Place::$constant as u16);)*
        }

        const NAMED: &[&str] = &[$($name),*];
    };
}

#[rustfmt::skip]
keywords! {
    INHERIT "inherit", INITIAL "initial", UNSET "unset", REVERT "revert", REVERT_LAYER "revert-layer", REVERT_RULE "revert-rule",
    DEFAULT "default",
    // css-values-4 §10, §11: the functions of a calculation, in the order of `calc::Function`.
    CALC "calc", MIN "min", MAX "max", CLAMP "clamp", ROUND "round", MOD "mod", REM "rem", SIN "sin", COS "cos", TAN "tan",
    ASIN "asin", ACOS "acos", ATAN "atan", ATAN2 "atan2", POW "pow", SQRT "sqrt", HYPOT "hypot", LOG "log", EXP "exp",
    ABS "abs", SIGN "sign", PROGRESS "progress", SIBLING_INDEX "sibling-index", SIBLING_COUNT "sibling-count",
    ANCHOR "anchor", ANCHOR_SIZE "anchor-size", WEBKIT_CALC "-webkit-calc",
    NEAREST "nearest", UP "up", DOWN "down", TO_ZERO "to-zero", NONE "none", SIZE "size",
    E "e", PI "pi", INFINITY "infinity", MINUS_INFINITY "-infinity", NAN "nan",
    RGB "rgb", RGBA "rgba", HSL "hsl", HSLA "hsla", FROM "from", CURRENTCOLOR "currentcolor", TRANSPARENT "transparent",
    // The sides and the sizes of an anchor.
    INSIDE "inside", OUTSIDE "outside", TOP "top", LEFT "left", RIGHT "right", BOTTOM "bottom", START "start", END "end",
    SELF_START "self-start", SELF_END "self-end", CENTER "center",
    WIDTH "width", HEIGHT "height", BLOCK "block", INLINE "inline", SELF_BLOCK "self-block", SELF_INLINE "self-inline",
    WEBKIT_IMAGE_SET "-webkit-image-set", IMAGE_SET "image-set", COLOR_MIX "color-mix", PALETTE_MIX "palette-mix",
    LIGHT_DARK "light-dark", CONTRAST_COLOR "contrast-color",
    HWB "hwb", LAB "lab", LCH "lch", OKLAB "oklab", OKLCH "oklch", COLOR "color", SRGB "srgb", XYZ "xyz", XYZ_D65 "xyz-d65",
    INTERNAL_CENTER "-internal-center", LINEAR "linear", CUBIC_BEZIER "cubic-bezier", SPAN_ALL "span-all",
    // The channels of a colour.
    R "r", G "g", B "b", H "h", S "s", L "l", W "w", C "c", A "a", X "x", Y "y", Z "z", ALPHA "alpha",
}

/// css-cascade-5 §7.3 CSS-wide keywords, by its name in whatever case.
pub fn wide(name: &str) -> Option<Keyword> {
    let all = &NAMED[..usize::from(kw::DEFAULT.0)];
    let at = all
        .iter()
        .position(|word| name.eq_ignore_ascii_case(word))?;
    Some(Keyword(at as u16))
}

/// css-values-4 §4.2 `<custom-ident>`: whether a name can be none that an author chooses, since it is a wide keyword or `default`.
pub fn is_reserved(name: &str) -> bool {
    wide(name).is_some() || name.eq_ignore_ascii_case(NAMED[usize::from(kw::DEFAULT.0)])
}

/// All of them, once the definitions are read.
#[derive(Debug)]
pub struct Keywords {
    names: Vec<Box<str>>,
    places: HashMap<Box<str>, Keyword, Seeded>,
}

impl Default for Keywords {
    fn default() -> Keywords {
        let mut keywords = Keywords {
            names: Vec::new(),
            places: HashMap::default(),
        };
        for name in NAMED {
            keywords.put(name);
        }
        keywords
    }
}

impl Keywords {
    pub(crate) fn put(&mut self, name: &str) -> Keyword {
        let name = name.to_ascii_lowercase().into_boxed_str();
        if let Some(keyword) = self.places.get(&name) {
            return *keyword;
        }
        let keyword = Keyword(self.names.len() as u16);
        self.names.push(name.clone());
        self.places.insert(name, keyword);
        keyword
    }

    /// A function's name, which is written with its capital letters.
    pub(crate) fn put_function(&mut self, name: &str) -> Keyword {
        let keyword = self.put(name);
        self.names[usize::from(keyword.0)] = name.into();
        keyword
    }

    /// The keyword of an ident or a function's name, an ASCII one in lower case.
    pub fn find(&self, name: &str) -> Option<Keyword> {
        self.places.get(name).copied()
    }

    pub fn name(&self, keyword: Keyword) -> &str {
        &self.names[usize::from(keyword.0)]
    }
}
