//! The functions against what the Math object of Chrome gave. chrome.mjs writes the arguments and the results; with CASES the file of
//! that name is read instead.
//!
//! All but one are the same to the last bit. Chrome takes `pow` from the C library of the system it runs on, so another
//! system's gives another last digit now and then, and that is what is let through here; `exact.rs` says that ours is right.

fn number(text: &str) -> f64 {
    match text {
        "nan" => f64::NAN,
        _ => f64::from_bits(u64::from_str_radix(text, 16).expect("the bits of a double")),
    }
}

fn result(name: &str, of: &[f64]) -> f64 {
    let one: fn(f64) -> f64 = match name {
        "pow" => return math::pow(of[0], of[1]),
        "atan2" => return math::atan2(of[0], of[1]),
        "exp" => math::exp,
        "expm1" => math::expm1,
        "log" => math::log,
        "log2" => math::log2,
        "log10" => math::log10,
        "log1p" => math::log1p,
        "cbrt" => math::cbrt,
        "sin" => math::sin,
        "cos" => math::cos,
        "tan" => math::tan,
        "asin" => math::asin,
        "acos" => math::acos,
        "atan" => math::atan,
        "sinh" => math::sinh,
        "cosh" => math::cosh,
        "tanh" => math::tanh,
        "asinh" => math::asinh,
        "acosh" => math::acosh,
        "atanh" => math::atanh,
        _ => panic!("no function is called {name}"),
    };
    one(of[0])
}

#[test]
fn results_are_those_of_chrome() {
    let own = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/chrome.txt").to_owned();
    let all = std::fs::read_to_string(std::env::var("CASES").unwrap_or(own)).expect("cases");
    let (mut wrong, mut count) = (Vec::new(), 0);
    for line in all.lines().skip(1) {
        let mut words = line.split(' ');
        let name = words.next().expect("a name");
        let mut of: Vec<f64> = words.map(number).collect();
        let expected = of.pop().expect("a result");
        let found = result(name, &of);
        count += 1;
        let is_next = name == "pow" && found.to_bits().abs_diff(expected.to_bits()) == 1;
        let is_same = found.to_bits() == expected.to_bits() || found.is_nan() && expected.is_nan();
        if !is_same && !is_next {
            wrong.push(format!("{name} {of:?}: {found:?}, not {expected:?}"));
        }
    }
    let some: Vec<_> = wrong.iter().take(40).collect();
    assert!(wrong.is_empty(), "{} of {count}\n{some:#?}", wrong.len());
    assert!(count > 0);
}
