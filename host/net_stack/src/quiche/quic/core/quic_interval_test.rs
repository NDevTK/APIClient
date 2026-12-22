//! quiche/quic/core/quic_interval_test.cc at ac027f30, case for case.
//! - QuicIntervalConstructorTest's Move and ImplicitConversion have no counterpart: a Rust move is not observable
//!   and Rust converts no argument implicitly.
//! - OutputReturnsOstreamRef has none either: Display writes through a Formatter and returns fmt::Result.
//! - Intersects(i, out) is `intersection`, Difference into a vector is `difference_into`, and Difference into lo
//!   and hi is `difference`, which returns them.

use super::quic_interval::{QuicInterval, make_quic_interval};
use super::quic_time::{Delta, QuicTime};

/// Intersects i1 with i2 and i2 with i1: each changes iff its flag says so, and both give `result`.
fn test_intersect(
    i1: &QuicInterval<i64>,
    i2: &QuicInterval<i64>,
    changes_i1: bool,
    changes_i2: bool,
    result: &QuicInterval<i64>,
) {
    let mut i = *i1;
    assert!(i.intersect_with(i2) == changes_i1 && i == *result);
    i = *i2;
    assert!(i.intersect_with(i1) == changes_i2 && i == *result);
}

#[test]
fn constructors_copy_and_clear() {
    let mut empty = QuicInterval::<i32>::default();
    assert!(empty.empty());

    let d2 = QuicInterval::new(0i32, 100);
    assert_eq!(0, *d2.min());
    assert_eq!(100, *d2.max());
    assert_eq!(QuicInterval::new(0, 100), d2);
    assert_ne!(QuicInterval::new(0, 99), d2);

    empty = d2;
    assert_eq!(0, *d2.min());
    assert_eq!(100, *d2.max());
    assert!(empty == d2);
    assert_eq!(empty, d2);
    assert!(d2 == empty);
    assert_eq!(d2, empty);

    let max_less_than_min = QuicInterval::new(40i32, 20);
    assert!(max_less_than_min.empty());
    assert_eq!(40, *max_less_than_min.min());
    assert_eq!(20, *max_less_than_min.max());

    let mut d3 = QuicInterval::new(10i32, 20);
    d3.clear();
    assert!(d3.empty());
}

#[test]
fn make_quic_interval_deduces() {
    let _: QuicInterval<i32> = make_quic_interval(0, 3);
    let _: QuicInterval<f64> = make_quic_interval(0., 3.);
    assert_eq!(make_quic_interval(0., 3.), QuicInterval::new(0., 3.));
}

#[test]
fn getters_setters() {
    let mut d1 = QuicInterval::new(100i32, 200);

    d1.set_min(30);
    assert_eq!(30, *d1.min());
    assert_eq!(200, *d1.max());

    d1.set_max(220);
    assert_eq!(30, *d1.min());
    assert_eq!(220, *d1.max());

    d1.clear();
    d1.set(30, 220);
    assert_eq!(30, *d1.min());
    assert_eq!(220, *d1.max());

    // spanning_union:
    let mut d2 = QuicInterval::<i32>::default();
    assert!(!d1.spanning_union(&d2));
    assert_eq!(30, *d1.min());
    assert_eq!(220, *d1.max());

    assert!(d2.spanning_union(&d1));
    assert_eq!(30, *d2.min());
    assert_eq!(220, *d2.max());

    d2.set_min(40);
    d2.set_max(100);
    assert!(!d1.spanning_union(&d2));
    assert_eq!(30, *d1.min());
    assert_eq!(220, *d1.max());

    d2.set_min(20);
    d2.set_max(100);
    assert!(d1.spanning_union(&d2));
    assert_eq!(20, *d1.min());
    assert_eq!(220, *d1.max());

    d2.set_min(50);
    d2.set_max(300);
    assert!(d1.spanning_union(&d2));
    assert_eq!(20, *d1.min());
    assert_eq!(300, *d1.max());

    d2.set_min(0);
    d2.set_max(500);
    assert!(d1.spanning_union(&d2));
    assert_eq!(0, *d1.min());
    assert_eq!(500, *d1.max());

    d2.set_min(100);
    d2.set_max(0);
    assert!(!d1.spanning_union(&d2));
    assert_eq!(0, *d1.min());
    assert_eq!(500, *d1.max());
    assert!(d2.spanning_union(&d1));
    assert_eq!(0, *d2.min());
    assert_eq!(500, *d2.max());
}

#[test]
fn covering_ops() {
    let empty = QuicInterval::<i64>::default();
    let d = QuicInterval::new(100i64, 200);
    let d1 = QuicInterval::new(0i64, 50);
    let d2 = QuicInterval::new(50i64, 110);
    let d3 = QuicInterval::new(110i64, 180);
    let d4 = QuicInterval::new(180i64, 220);
    let d5 = QuicInterval::new(220i64, 300);
    let d6 = QuicInterval::new(100i64, 150);
    let d7 = QuicInterval::new(150i64, 200);
    let d8 = QuicInterval::new(0i64, 300);

    // Intersection:
    assert!(d.intersects(&d));
    assert!(!empty.intersects(&d) && !d.intersects(&empty));
    assert!(!d.intersects(&d1) && !d1.intersects(&d));
    assert!(d.intersects(&d2) && d2.intersects(&d));
    assert!(d.intersects(&d3) && d3.intersects(&d));
    assert!(d.intersects(&d4) && d4.intersects(&d));
    assert!(!d.intersects(&d5) && !d5.intersects(&d));
    assert!(d.intersects(&d6) && d6.intersects(&d));
    assert!(d.intersects(&d7) && d7.intersects(&d));
    assert!(d.intersects(&d8) && d8.intersects(&d));

    assert_eq!(Some(d), d.intersection(&d));
    assert!(empty.intersection(&d).is_none() && d.intersection(&empty).is_none());
    assert!(d.intersection(&d1).is_none() && d1.intersection(&d).is_none());
    assert_eq!(Some(QuicInterval::new(100, 110)), d.intersection(&d2));
    assert_eq!(Some(QuicInterval::new(100, 110)), d2.intersection(&d));
    assert_eq!(Some(d3), d.intersection(&d3));
    assert_eq!(Some(d3), d3.intersection(&d));
    assert_eq!(Some(QuicInterval::new(180, 200)), d.intersection(&d4));
    assert_eq!(Some(QuicInterval::new(180, 200)), d4.intersection(&d));
    assert!(d.intersection(&d5).is_none() && d5.intersection(&d).is_none());
    assert_eq!(Some(d6), d.intersection(&d6));
    assert_eq!(Some(d6), d6.intersection(&d));
    assert_eq!(Some(d7), d.intersection(&d7));
    assert_eq!(Some(d7), d7.intersection(&d));
    assert_eq!(Some(d), d.intersection(&d8));
    assert_eq!(Some(d), d8.intersection(&d));

    // intersect_with(); test_intersect(i1, i2, changes_i1, changes_i2, result).
    test_intersect(&empty, &d, false, true, &empty);
    test_intersect(&d, &d1, true, true, &empty);
    test_intersect(&d1, &d2, true, true, &empty);
    test_intersect(&d, &d2, true, true, &QuicInterval::new(100, 110));
    test_intersect(&d8, &d, true, false, &d);
    test_intersect(&d8, &d1, true, false, &d1);
    test_intersect(&d8, &d5, true, false, &d5);

    // Contains:
    assert!(!empty.contains_interval(&d) && !d.contains_interval(&empty));
    assert!(d.contains_interval(&d));
    assert!(!d.contains_interval(&d1) && !d1.contains_interval(&d));
    assert!(!d.contains_interval(&d2) && !d2.contains_interval(&d));
    assert!(d.contains_interval(&d3) && !d3.contains_interval(&d));
    assert!(!d.contains_interval(&d4) && !d4.contains_interval(&d));
    assert!(!d.contains_interval(&d5) && !d5.contains_interval(&d));
    assert!(d.contains_interval(&d6) && !d6.contains_interval(&d));
    assert!(d.contains_interval(&d7) && !d7.contains_interval(&d));
    assert!(!d.contains_interval(&d8) && d8.contains_interval(&d));

    assert!(d.contains(&100));
    assert!(!d.contains(&200));
    assert!(d.contains(&150));
    assert!(!d.contains(&99));
    assert!(!d.contains(&201));

    // Difference:
    let mut diff = Vec::new();

    assert!(!d.difference_into(&empty, &mut diff));
    assert_eq!(1, diff.len());
    assert_eq!(100, *diff[0].min());
    assert_eq!(200, *diff[0].max());
    diff.clear();
    assert!(!empty.difference_into(&d, &mut diff) && diff.is_empty());

    assert!(d.difference_into(&d, &mut diff) && diff.is_empty());
    assert!(!d.difference_into(&d1, &mut diff));
    assert_eq!(1, diff.len());
    assert_eq!(100, *diff[0].min());
    assert_eq!(200, *diff[0].max());
    diff.clear();

    let (lo, hi, intersects) = d.difference(&d2);
    assert!(intersects);
    assert!(lo.empty());
    assert_eq!(110, *hi.min());
    assert_eq!(200, *hi.max());
    assert!(d.difference_into(&d2, &mut diff));
    assert_eq!(1, diff.len());
    assert_eq!(110, *diff[0].min());
    assert_eq!(200, *diff[0].max());
    diff.clear();

    let (lo, hi, intersects) = d.difference(&d3);
    assert!(intersects);
    assert_eq!(100, *lo.min());
    assert_eq!(110, *lo.max());
    assert_eq!(180, *hi.min());
    assert_eq!(200, *hi.max());
    assert!(d.difference_into(&d3, &mut diff));
    assert_eq!(2, diff.len());
    assert_eq!(100, *diff[0].min());
    assert_eq!(110, *diff[0].max());
    assert_eq!(180, *diff[1].min());
    assert_eq!(200, *diff[1].max());
    diff.clear();

    let (lo, hi, intersects) = d.difference(&d4);
    assert!(intersects);
    assert_eq!(100, *lo.min());
    assert_eq!(180, *lo.max());
    assert!(hi.empty());
    assert!(d.difference_into(&d4, &mut diff));
    assert_eq!(1, diff.len());
    assert_eq!(100, *diff[0].min());
    assert_eq!(180, *diff[0].max());
    diff.clear();

    let (lo, hi, intersects) = d.difference(&d5);
    assert!(!intersects);
    assert_eq!(100, *lo.min());
    assert_eq!(200, *lo.max());
    assert!(hi.empty());
    assert!(!d.difference_into(&d5, &mut diff));
    assert_eq!(1, diff.len());
    assert_eq!(100, *diff[0].min());
    assert_eq!(200, *diff[0].max());
    diff.clear();

    let (lo, hi, intersects) = d.difference(&d6);
    assert!(intersects);
    assert!(lo.empty());
    assert_eq!(150, *hi.min());
    assert_eq!(200, *hi.max());
    assert!(d.difference_into(&d6, &mut diff));
    assert_eq!(1, diff.len());
    assert_eq!(150, *diff[0].min());
    assert_eq!(200, *diff[0].max());
    diff.clear();

    let (lo, hi, intersects) = d.difference(&d7);
    assert!(intersects);
    assert_eq!(100, *lo.min());
    assert_eq!(150, *lo.max());
    assert!(hi.empty());
    assert!(d.difference_into(&d7, &mut diff));
    assert_eq!(1, diff.len());
    assert_eq!(100, *diff[0].min());
    assert_eq!(150, *diff[0].max());
    diff.clear();

    let (lo, hi, intersects) = d.difference(&d8);
    assert!(intersects);
    assert!(lo.empty());
    assert!(hi.empty());
    assert!(d.difference_into(&d8, &mut diff) && diff.is_empty());
}

#[test]
fn separated() {
    type QI = QuicInterval<i32>;
    assert!(!QI::new(100, 200).separated(&QI::new(100, 200)));
    assert!(!QI::new(100, 200).separated(&QI::new(200, 300)));
    assert!(QI::new(100, 200).separated(&QI::new(201, 300)));
    assert!(!QI::new(100, 200).separated(&QI::new(0, 100)));
    assert!(QI::new(100, 200).separated(&QI::new(0, 99)));
    assert!(!QI::new(100, 200).separated(&QI::new(150, 170)));
    assert!(!QI::new(150, 170).separated(&QI::new(100, 200)));
    assert!(!QI::new(100, 200).separated(&QI::new(150, 250)));
    assert!(!QI::new(150, 250).separated(&QI::new(100, 200)));
}

#[test]
fn length() {
    let empty1 = QuicInterval::<i32>::default();
    let empty2 = QuicInterval::new(1i32, 1);
    let empty3 = QuicInterval::new(1i32, 0);
    let empty4 = QuicInterval::new(QuicTime::zero() + Delta::from_seconds(1), QuicTime::zero());
    let d1 = QuicInterval::new(1i32, 2);
    let d2 = QuicInterval::new(0i32, 50);
    let d3 = QuicInterval::new(QuicTime::zero(), QuicTime::zero() + Delta::from_seconds(1));
    let d4 = QuicInterval::new(
        QuicTime::zero() + Delta::from_seconds(3600),
        QuicTime::zero() + Delta::from_seconds(5400),
    );

    assert_eq!(0, empty1.length());
    assert_eq!(0, empty2.length());
    assert_eq!(0, empty3.length());
    assert_eq!(Delta::zero(), empty4.length());
    assert_eq!(1, d1.length());
    assert_eq!(50, d2.length());
    assert_eq!(Delta::from_seconds(1), d3.length());
    assert_eq!(Delta::from_seconds(1800), d4.length());
}

// An interval of a type with no subtraction works; only length() needs it.
#[test]
fn interval_of_type_with_no_operator_minus() {
    let d1 = QuicInterval::new(String::from("a"), String::from("b"));
    let d2 = QuicInterval::new((1, 2), (4, 3));
    assert_eq!("a", d1.min());
    assert_eq!("b", d1.max());
    assert_eq!((1, 2), *d2.min());
    assert_eq!((4, 3), *d2.max());
}

/// A type whose `==` must not be called: less_than orders intervals by `<` alone.
#[derive(Clone, PartialOrd)]
struct NoEquals {
    value: i32,
}

impl PartialEq for NoEquals {
    fn eq(&self, _: &Self) -> bool {
        unreachable!("QuicInterval's ordering compared with ==")
    }
}

#[test]
fn ordered_comparison_for_type_without_equals() {
    let qi = |a, b| QuicInterval::new(NoEquals { value: a }, NoEquals { value: b });
    let d1 = qi(0, 4);
    let d2 = qi(0, 3);
    let d3 = qi(1, 4);
    let d4 = qi(1, 5);
    let d6 = qi(0, 4);
    assert!(d1.less_than(&d2));
    assert!(d1.less_than(&d3));
    assert!(d1.less_than(&d4));
    assert!(!d1.less_than(&d6));
}

/// A type with no Debug or Display: comparing its intervals needs neither.
#[derive(Clone, PartialEq, PartialOrd)]
struct NotOstreamable;

#[test]
fn interval_of_type_with_no_ostream_support() {
    let v = NotOstreamable;
    let d = QuicInterval::new(v.clone(), v);
    let same = d.clone();
    assert!(d == same);
}
