//! quiche/http2/test_tools/verify_macros.h at 0b2bc13f: checks inside a function returning AssertionResult,
//! which return a failure naming the file, line and expression instead of failing the test where they stand,
//! so a caller can expect a failure. An extra format string and arguments are appended to the message.

/// gtest's AssertionResult: Ok, or the failure's message.
pub type AssertionResult = Result<(), String>;

macro_rules! http2_verify_core {
    ($cond:expr, $text:expr, $detail:expr $(, $($msg:tt)+)?) => {
        if !($cond) {
            #[allow(unused_mut)]
            let mut m = format!("{}:{} Failed to verify that '{}'{}", file!(), line!(), $text, $detail);
            $(m.push_str(&format!($($msg)+));)?
            return Err(m);
        }
    };
}

macro_rules! http2_verify_true {
    ($v:expr $(, $($msg:tt)+)?) => {
        $crate::quiche::http2::test_tools::verify_macros::http2_verify_core!($v, stringify!($v), "" $(, $($msg)+)?)
    };
}

macro_rules! http2_verify_false {
    ($v:expr $(, $($msg:tt)+)?) => {
        $crate::quiche::http2::test_tools::verify_macros::http2_verify_core!(
            !($v), concat!("!", stringify!($v)), "" $(, $($msg)+)?
        )
    };
}

/// Propagates a failed AssertionResult, prefixing this site to its message.
macro_rules! http2_verify_success {
    ($v:expr $(, $($msg:tt)+)?) => {
        if let Err(e) = $v {
            #[allow(unused_mut)]
            let mut m = format!("{}:{} Failed to verify that '{}': {}", file!(), line!(), stringify!($v), e);
            $(m.push_str(&format!($($msg)+));)?
            return Err(m);
        }
    };
}

macro_rules! http2_verify_cmp {
    ($a:expr, $op:tt, $b:expr $(, $($msg:tt)+)?) => {{
        let (a, b) = (&$a, &$b);
        $crate::quiche::http2::test_tools::verify_macros::http2_verify_core!(
            *a $op *b,
            concat!(stringify!($a), stringify!($op), stringify!($b)),
            format!(" ({:?} vs {:?})", a, b)
            $(, $($msg)+)?
        )
    }};
}

macro_rules! http2_verify_eq {
    ($a:expr, $b:expr $(, $($msg:tt)+)?) => {
        $crate::quiche::http2::test_tools::verify_macros::http2_verify_cmp!($a, ==, $b $(, $($msg)+)?)
    };
}
macro_rules! http2_verify_ne {
    ($a:expr, $b:expr $(, $($msg:tt)+)?) => {
        $crate::quiche::http2::test_tools::verify_macros::http2_verify_cmp!($a, !=, $b $(, $($msg)+)?)
    };
}
macro_rules! http2_verify_le {
    ($a:expr, $b:expr $(, $($msg:tt)+)?) => {
        $crate::quiche::http2::test_tools::verify_macros::http2_verify_cmp!($a, <=, $b $(, $($msg)+)?)
    };
}
macro_rules! http2_verify_lt {
    ($a:expr, $b:expr $(, $($msg:tt)+)?) => {
        $crate::quiche::http2::test_tools::verify_macros::http2_verify_cmp!($a, <, $b $(, $($msg)+)?)
    };
}
macro_rules! http2_verify_gt {
    ($a:expr, $b:expr $(, $($msg:tt)+)?) => {
        $crate::quiche::http2::test_tools::verify_macros::http2_verify_cmp!($a, >, $b $(, $($msg)+)?)
    };
}

/// Fails the test where it stands when `r` is a failure, as gtest's EXPECT_TRUE/ASSERT_TRUE of an
/// AssertionResult does.
#[track_caller]
pub fn expect_success(r: AssertionResult) {
    if let Err(e) = r {
        panic!("{e}");
    }
}

pub(crate) use {
    http2_verify_cmp, http2_verify_core, http2_verify_eq, http2_verify_false, http2_verify_gt,
    http2_verify_le, http2_verify_lt, http2_verify_ne, http2_verify_success, http2_verify_true,
};
