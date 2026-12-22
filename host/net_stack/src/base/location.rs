//! base/location.h at 159.0.8154.112: where a task was posted from, as FROM_HERE records it. A Location is its
//! function, file and line; the program counter, which Chrome compares Locations by, is not kept, so two Locations
//! are equal when the three are.
//!
//! Not ported: the program counter, CurrentWithoutFunctionName, ToString and WriteIntoTrace, which nothing here
//! reads.

/// base::Location.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location {
    function_name: &'static str,
    file_name: &'static str,
    line_number: u32,
}

impl Location {
    /// Current, given what FROM_HERE expands to at its site.
    pub const fn current(
        function_name: &'static str,
        file_name: &'static str,
        line_number: u32,
    ) -> Self {
        Self {
            function_name,
            file_name,
            line_number,
        }
    }

    /// The name of the function the Location is in, without its path, as __builtin_FUNCTION gives it.
    pub fn function_name(&self) -> &'static str {
        self.function_name
    }

    pub fn file_name(&self) -> &'static str {
        self.file_name
    }

    pub fn line_number(&self) -> u32 {
        self.line_number
    }
}

/// The unqualified name of the function enclosing the item `f`, given `f`'s type name: the path's last segment
/// that is not a closure.
#[doc(hidden)]
pub fn enclosing_function_name(item_type_name: &'static str) -> &'static str {
    let path = item_type_name
        .strip_suffix("::f")
        .expect("the type name of the item `f`");
    path.rsplit("::")
        .find(|segment| *segment != "{{closure}}")
        .expect("the item is in a function")
}

/// FROM_HERE: the Location of the macro's site.
#[macro_export]
macro_rules! from_here {
    () => {{
        fn f() {}
        fn type_name_of<T>(_: T) -> &'static str {
            ::std::any::type_name::<T>()
        }
        $crate::base::location::Location::current(
            $crate::base::location::enclosing_function_name(type_name_of(f)),
            file!(),
            line!(),
        )
    }};
}

#[cfg(test)]
mod tests {
    //! base/location_unittest.cc. CurrentYieldsCorrectValue reads the Location where WhereAmI's default argument
    //! would be taken, the call site, and keeps no program counter to compare. Not ported: TracingSupport
    //! (WriteIntoTrace).

    #[test]
    fn current_yields_correct_value() {
        let previous_line = line!();
        let here = crate::from_here!();
        assert!(here.file_name().ends_with("location.rs"));
        assert_eq!(here.line_number(), previous_line + 1);
        assert_eq!("current_yields_correct_value", here.function_name());
    }
}
