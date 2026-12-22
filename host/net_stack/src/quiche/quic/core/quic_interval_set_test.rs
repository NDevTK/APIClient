//! quiche/quic/core/quic_interval_set_test.cc at ac027f30, case for case.
//! - DecrementIterator steps back from end() with iter().next_back(); stepping forward again onto end() has no
//!   counterpart, since a slice iterator is not bidirectional.
//! - OutputReturnsOstreamRef has no counterpart: Display writes through a Formatter and returns fmt::Result.
//! - Swap swaps with std::mem::swap, and the initializer-list cases build from an array through FromIterator and
//!   assign.

use super::quic_interval::QuicInterval;
use super::quic_interval_set::QuicIntervalSet;

fn qi<T: PartialOrd + Clone>(min: T, max: T) -> QuicInterval<T> {
    QuicInterval::new(min, max)
}

fn set<T: PartialOrd + Clone + Default>(intervals: &[(T, T)]) -> QuicIntervalSet<T> {
    intervals
        .iter()
        .map(|(min, max)| qi(min.clone(), max.clone()))
        .collect()
}

/// QuicIntervalSetTest's fixture: `is` and `other` cover each case union, intersection and difference meet.
struct Fixture {
    is: QuicIntervalSet<i32>,
    other: QuicIntervalSet<i32>,
}

impl Fixture {
    fn set_up() -> Self {
        let mut is = QuicIntervalSet::new();
        for (min, max) in [
            (100, 200),
            (300, 400),
            (500, 600),
            (700, 800),
            (900, 1000),
            (1100, 1200),
            (1300, 1400),
            (1500, 1600),
            (1700, 1800),
            (1900, 2000),
            (2100, 2200),
        ] {
            is.add_range(min, max);
        }
        let mut other = QuicIntervalSet::new();
        other.add_range(50, 70); // disjoint, at the beginning
        other.add_range(2250, 2270); // disjoint, at the end
        other.add_range(650, 670); // disjoint, in the middle
        other.add_range(350, 360); // included
        other.add_range(370, 380); // also included (two at once)
        other.add_range(470, 530); // overlaps low end
        other.add_range(770, 830); // overlaps high end
        other.add_range(870, 900); // meets at low end
        other.add_range(1200, 1230); // meets at high end
        other.add_range(1270, 1830); // overlaps multiple ranges
        Self { is, other }
    }
}

impl Drop for Fixture {
    /// TearDown.
    fn drop(&mut self) {
        self.is.clear();
        self.other.clear();
        if !std::thread::panicking() {
            assert!(self.is.empty());
            assert!(self.other.empty());
        }
    }
}

/// Whether `is` holds exactly the intervals `bounds` lists, in order, by both iteration and size.
fn check(is: &QuicIntervalSet<i32>, bounds: &[(i32, i32)]) -> bool {
    let intervals: Vec<_> = is.iter().cloned().collect();
    if intervals.len() != bounds.len() {
        eprintln!(
            "Expected {} intervals, got {}: {is}",
            bounds.len(),
            intervals.len()
        );
        return false;
    }
    if is.size() != bounds.len() {
        eprintln!(
            "Expected {} intervals, got Size {}: {is}",
            bounds.len(),
            is.size()
        );
        return false;
    }
    let mut result = true;
    for (interval, &(min, max)) in intervals.iter().zip(bounds) {
        if min != *interval.min() || max != *interval.max() {
            eprintln!("Expected: [{min}, {max}) got {interval} in {is}");
            result = false;
        }
    }
    result
}

fn test_contains_and_find(is: &QuicIntervalSet<i32>, value: i32) {
    assert!(is.contains(&value), "Set does not contain {value}");
    let it = is.find(&value);
    assert!(it.is_some(), "No iterator to interval containing {value}");
    assert!(
        it.unwrap().contains(&value),
        "Iterator does not contain {value}"
    );
}

fn test_contains_and_find_range(is: &QuicIntervalSet<i32>, min: i32, max: i32) {
    assert!(
        is.contains_range(min, max),
        "Set does not contain [{min}, {max})"
    );
    let it = is.find_range(min, max);
    assert!(it.is_some(), "No iterator to interval [{min}, {max})");
    assert!(
        it.unwrap().contains_interval(&qi(min, max)),
        "Iterator does not contain [{min}, {max})"
    );
}

fn test_not_contains_and_find(is: &QuicIntervalSet<i32>, value: i32) {
    assert!(!is.contains(&value), "Set contains {value}");
    assert!(
        is.find(&value).is_none(),
        "There is iterator to interval containing {value}"
    );
}

fn test_not_contains_and_find_range(is: &QuicIntervalSet<i32>, min: i32, max: i32) {
    assert!(!is.contains_range(min, max), "Set contains [{min}, {max})");
    assert!(
        is.find_range(min, max).is_none(),
        "There is iterator to interval [{min}, {max})"
    );
}

#[test]
fn is_disjoint() {
    let f = Fixture::set_up();
    let is = &f.is;
    assert!(is.is_disjoint(&qi(0, 99)));
    assert!(is.is_disjoint(&qi(0, 100)));
    assert!(is.is_disjoint(&qi(200, 200)));
    assert!(is.is_disjoint(&qi(200, 299)));
    assert!(is.is_disjoint(&qi(400, 407)));
    assert!(is.is_disjoint(&qi(405, 499)));
    assert!(is.is_disjoint(&qi(2300, 2300)));
    assert!(is.is_disjoint(&qi(2300, i32::MAX)));
    assert!(!is.is_disjoint(&qi(100, 105)));
    assert!(!is.is_disjoint(&qi(199, 300)));
    assert!(!is.is_disjoint(&qi(250, 450)));
    assert!(!is.is_disjoint(&qi(299, 400)));
    assert!(!is.is_disjoint(&qi(250, 2000)));
    assert!(!is.is_disjoint(&qi(2199, i32::MAX)));
    // Empty intervals.
    assert!(is.is_disjoint(&qi(90, 90)));
    assert!(is.is_disjoint(&qi(100, 100)));
    assert!(is.is_disjoint(&qi(100, 90)));
    assert!(is.is_disjoint(&qi(150, 150)));
    assert!(is.is_disjoint(&qi(200, 200)));
    assert!(is.is_disjoint(&qi(400, 300)));
}

#[test]
fn add_interval() {
    let _f = Fixture::set_up();
    let mut s = QuicIntervalSet::new();
    s.add(qi(0, 10));
    assert!(check(&s, &[(0, 10)]));
}

#[test]
fn decrement_iterator() {
    let f = Fixture::set_up();
    assert!(!f.is.empty());
    assert_eq!(f.is.iter().next_back(), Some(&qi(2100, 2200)));
}

#[test]
fn add_optimized_for_append() {
    let _f = Fixture::set_up();
    let mut empty_one = QuicIntervalSet::new();
    let mut empty_two = QuicIntervalSet::new();
    empty_one.add_optimized_for_append(qi(0, 99));
    assert!(check(&empty_one, &[(0, 99)]));

    empty_two.add_optimized_for_append_range(1, 50);
    assert!(check(&empty_two, &[(1, 50)]));

    let mut iset = QuicIntervalSet::new();
    iset.add_optimized_for_append_range(100, 150);
    iset.add_optimized_for_append_range(200, 250);
    assert!(check(&iset, &[(100, 150), (200, 250)]));

    iset.add_optimized_for_append_range(199, 200);
    assert!(check(&iset, &[(100, 150), (199, 250)]));

    iset.add_optimized_for_append_range(251, 260);
    assert!(check(&iset, &[(100, 150), (199, 250), (251, 260)]));

    iset.add_optimized_for_append_range(252, 260);
    assert!(check(&iset, &[(100, 150), (199, 250), (251, 260)]));

    iset.add_optimized_for_append_range(252, 300);
    assert!(check(&iset, &[(100, 150), (199, 250), (251, 300)]));

    iset.add_optimized_for_append_range(300, 350);
    assert!(check(&iset, &[(100, 150), (199, 250), (251, 350)]));
}

#[test]
fn pop_front() {
    let _f = Fixture::set_up();
    let mut iset = set(&[(100, 200), (400, 500), (700, 800)]);
    assert!(check(&iset, &[(100, 200), (400, 500), (700, 800)]));

    iset.pop_front();
    assert!(check(&iset, &[(400, 500), (700, 800)]));

    iset.pop_front();
    assert!(check(&iset, &[(700, 800)]));

    iset.pop_front();
    assert!(iset.empty());
}

#[test]
fn trim_less_than() {
    let _f = Fixture::set_up();
    let mut iset = set(&[(100, 200), (400, 500), (700, 800)]);
    assert!(check(&iset, &[(100, 200), (400, 500), (700, 800)]));

    assert!(!iset.trim_less_than(&99));
    assert!(!iset.trim_less_than(&100));
    assert!(check(&iset, &[(100, 200), (400, 500), (700, 800)]));

    assert!(iset.trim_less_than(&101));
    assert!(check(&iset, &[(101, 200), (400, 500), (700, 800)]));

    assert!(iset.trim_less_than(&199));
    assert!(check(&iset, &[(199, 200), (400, 500), (700, 800)]));

    assert!(iset.trim_less_than(&450));
    assert!(check(&iset, &[(450, 500), (700, 800)]));

    assert!(iset.trim_less_than(&500));
    assert!(check(&iset, &[(700, 800)]));

    assert!(iset.trim_less_than(&801));
    assert!(iset.empty());

    assert!(!iset.trim_less_than(&900));
    assert!(iset.empty());
}

#[test]
fn quic_interval_set_basic() {
    let _f = Fixture::set_up();
    // Add, Get, Contains and Find.
    let mut iset = QuicIntervalSet::new();
    assert!(iset.empty());
    assert_eq!(0, iset.size());
    iset.add_range(100, 200);
    assert!(!iset.empty());
    assert_eq!(1, iset.size());
    iset.add_range(100, 150);
    iset.add_range(150, 200);
    iset.add_range(130, 170);
    iset.add_range(90, 150);
    iset.add_range(170, 220);
    iset.add_range(300, 400);
    iset.add_range(250, 450);
    assert!(!iset.empty());
    assert_eq!(2, iset.size());
    assert!(check(&iset, &[(90, 220), (250, 450)]));

    // Two intervals with a.max == b.min join up.
    iset.clear();
    iset.add_range(100, 200);
    iset.add_range(200, 300);
    assert!(!iset.empty());
    assert_eq!(1, iset.size());
    assert!(check(&iset, &[(100, 300)]));

    // Adding two sets together.
    iset.clear();
    let mut iset_add = QuicIntervalSet::new();
    iset.add_range(100, 200);
    iset.add_range(100, 150);
    iset.add_range(150, 200);
    iset.add_range(130, 170);
    iset_add.add_range(90, 150);
    iset_add.add_range(170, 220);
    iset_add.add_range(300, 400);
    iset_add.add_range(250, 450);

    iset.union(&iset_add);
    assert!(!iset.empty());
    assert_eq!(2, iset.size());
    assert!(check(&iset, &[(90, 220), (250, 450)]));

    // Iterating over the intervals forward and backward.
    {
        let expected: Vec<_> = iset.iter().cloned().collect();
        let actual1: Vec<_> = iset.iter().cloned().collect();
        assert_eq!(expected.len(), actual1.len());
        let actual2: Vec<_> = (&iset).into_iter().cloned().collect();
        assert_eq!(expected.len(), actual2.len());
        for i in 0..expected.len() {
            assert_eq!(expected[i].min(), actual1[i].min());
            assert_eq!(expected[i].max(), actual1[i].max());
            assert_eq!(expected[i].min(), actual2[i].min());
            assert_eq!(expected[i].max(), actual2[i].max());
        }
        // rev() yields the intervals in reverse order.
        let reversed: Vec<_> = iset.iter().rev().cloned().collect();
        assert_eq!(reversed, expected.into_iter().rev().collect::<Vec<_>>());
    }

    test_not_contains_and_find(&iset, 89);
    test_contains_and_find(&iset, 90);
    test_contains_and_find(&iset, 120);
    test_contains_and_find(&iset, 219);
    test_not_contains_and_find(&iset, 220);
    test_not_contains_and_find(&iset, 235);
    test_not_contains_and_find(&iset, 249);
    test_contains_and_find(&iset, 250);
    test_contains_and_find(&iset, 300);
    test_contains_and_find(&iset, 449);
    test_not_contains_and_find(&iset, 450);
    test_not_contains_and_find(&iset, 451);

    test_not_contains_and_find_range(&iset, 50, 60);
    test_not_contains_and_find_range(&iset, 50, 90);
    test_not_contains_and_find_range(&iset, 50, 200);
    test_not_contains_and_find_range(&iset, 90, 90);
    test_contains_and_find_range(&iset, 90, 200);
    test_contains_and_find_range(&iset, 100, 200);
    test_contains_and_find_range(&iset, 100, 220);
    test_not_contains_and_find_range(&iset, 100, 221);
    test_not_contains_and_find_range(&iset, 220, 220);
    test_not_contains_and_find_range(&iset, 240, 300);
    test_contains_and_find_range(&iset, 250, 300);
    test_contains_and_find_range(&iset, 260, 300);
    test_contains_and_find_range(&iset, 300, 450);
    test_not_contains_and_find_range(&iset, 300, 451);

    let mut iset_contains = QuicIntervalSet::new();
    iset_contains.add_range(50, 90);
    assert!(!iset.contains_set(&iset_contains));
    iset_contains.clear();

    iset_contains.add_range(90, 200);
    assert!(iset.contains_set(&iset_contains));
    iset_contains.add_range(100, 200);
    assert!(iset.contains_set(&iset_contains));
    iset_contains.add_range(100, 220);
    assert!(iset.contains_set(&iset_contains));
    iset_contains.add_range(250, 300);
    assert!(iset.contains_set(&iset_contains));
    iset_contains.add_range(300, 450);
    assert!(iset.contains_set(&iset_contains));
    iset_contains.add_range(300, 451);
    assert!(!iset.contains_set(&iset_contains));
    assert!(!iset.contains_interval(&QuicInterval::default()));
    assert!(!iset.contains_set(&QuicIntervalSet::new()));

    // The query set is not contained, though the spanning intervals overlap.
    let i2 = set(&[(220, 230)]);
    assert!(!iset.contains_set(&i2));
}

#[test]
fn quic_interval_set_contains_empty() {
    let _f = Fixture::set_up();
    let empty = QuicIntervalSet::<i32>::new();
    let other_empty = QuicIntervalSet::<i32>::new();
    let non_empty = set(&[(10, 20), (40, 50)]);
    assert!(!empty.contains_set(&empty));
    assert!(!empty.contains_set(&other_empty));
    assert!(!empty.contains_set(&non_empty));
    assert!(!non_empty.contains_set(&empty));
}

#[test]
fn equality() {
    let f = Fixture::set_up();
    let is_copy = f.is.clone();
    assert_eq!(f.is, f.is);
    assert_eq!(f.is, is_copy);
    assert_ne!(f.is, f.other);
    assert_ne!(f.is, QuicIntervalSet::new());
    assert_eq!(QuicIntervalSet::<i32>::new(), QuicIntervalSet::new());
}

#[test]
fn lower_and_upper_bound() {
    let _f = Fixture::set_up();
    let mut intervals = QuicIntervalSet::new();
    intervals.add_range(10, 20);
    intervals.add_range(30, 40);

    //   [10, 20)  [30, 40)  end
    //   ^                        LowerBound(5)
    //   ^                        LowerBound(10)
    //   ^                        LowerBound(15)
    //             ^              LowerBound(20)
    //             ^              LowerBound(25)
    //             ^              LowerBound(30)
    //             ^              LowerBound(35)
    //                       ^    LowerBound(40)
    //                       ^    LowerBound(50)
    let lower = |v: i32| intervals.lower_bound(&v).map(|i| *i.min());
    assert_eq!(lower(5), Some(10));
    assert_eq!(lower(10), Some(10));
    assert_eq!(lower(15), Some(10));
    assert_eq!(lower(20), Some(30));
    assert_eq!(lower(25), Some(30));
    assert_eq!(lower(30), Some(30));
    assert_eq!(lower(35), Some(30));
    assert_eq!(lower(40), None);
    assert_eq!(lower(50), None);

    //   [10, 20)  [30, 40)  end
    //   ^                        UpperBound(5)
    //             ^              UpperBound(10)
    //             ^              UpperBound(15)
    //             ^              UpperBound(20)
    //             ^              UpperBound(25)
    //                       ^    UpperBound(30)
    //                       ^    UpperBound(35)
    //                       ^    UpperBound(40)
    //                       ^    UpperBound(50)
    let upper = |v: i32| intervals.upper_bound(&v).map(|i| *i.min());
    assert_eq!(upper(5), Some(10));
    assert_eq!(upper(10), Some(30));
    assert_eq!(upper(15), Some(30));
    assert_eq!(upper(20), Some(30));
    assert_eq!(upper(25), Some(30));
    assert_eq!(upper(30), None);
    assert_eq!(upper(35), None);
    assert_eq!(upper(40), None);
    assert_eq!(upper(50), None);
}

#[test]
fn spanning_interval() {
    let f = Fixture::set_up();
    // The spanning interval of an empty set is empty.
    {
        let iset = QuicIntervalSet::<i32>::new();
        assert!(iset.spanning_interval().empty());
    }
    // The spanning interval of a set with one interval is that interval.
    {
        let mut iset = QuicIntervalSet::new();
        iset.add_range(100, 200);
        let ival = iset.spanning_interval();
        assert_eq!(100, *ival.min());
        assert_eq!(200, *ival.max());
    }
    // The spanning interval of a set with several runs from the first's min to the last's max.
    {
        let ival = f.is.spanning_interval();
        assert_eq!(100, *ival.min());
        assert_eq!(2200, *ival.max());
    }
    {
        let ival = f.other.spanning_interval();
        assert_eq!(50, *ival.min());
        assert_eq!(2270, *ival.max());
    }
}

#[test]
fn quic_interval_set_union() {
    let mut f = Fixture::set_up();
    f.is.union(&f.other);
    assert!(check(
        &f.is,
        &[
            (50, 70),
            (100, 200),
            (300, 400),
            (470, 600),
            (650, 670),
            (700, 830),
            (870, 1000),
            (1100, 1230),
            (1270, 1830),
            (1900, 2000),
            (2100, 2200),
            (2250, 2270)
        ]
    ));
}

#[test]
fn quic_interval_set_intersection() {
    let mut f = Fixture::set_up();
    assert!(f.is.intersects(&f.other));
    assert!(f.other.intersects(&f.is));
    f.is.intersection(&f.other);
    assert!(check(
        &f.is,
        &[
            (350, 360),
            (370, 380),
            (500, 530),
            (770, 800),
            (1300, 1400),
            (1500, 1600),
            (1700, 1800)
        ]
    ));
    assert!(f.is.intersects(&f.other));
    assert!(f.other.intersects(&f.is));
}

/// The intersection cases whose result is empty: neither intersects the other, before or after.
fn expect_empty_intersection<T: PartialOrd + Clone + Default>(
    mut mine: QuicIntervalSet<T>,
    theirs: QuicIntervalSet<T>,
) {
    assert!(!mine.intersects(&theirs));
    assert!(!theirs.intersects(&mine));
    mine.intersection(&theirs);
    assert!(mine.empty());
    assert!(!mine.intersects(&theirs));
    assert!(!theirs.intersects(&mine));
}

fn s(v: &str) -> String {
    v.to_string()
}

#[test]
fn quic_interval_set_intersection_both_empty() {
    let _f = Fixture::set_up();
    expect_empty_intersection(QuicIntervalSet::<String>::new(), QuicIntervalSet::new());
}

#[test]
fn quic_interval_set_intersection_empty_mine() {
    let _f = Fixture::set_up();
    expect_empty_intersection(
        QuicIntervalSet::new(),
        QuicIntervalSet::from_range(s("a"), s("b")),
    );
}

#[test]
fn quic_interval_set_intersection_empty_theirs() {
    let _f = Fixture::set_up();
    expect_empty_intersection(
        QuicIntervalSet::from_range(s("a"), s("b")),
        QuicIntervalSet::new(),
    );
}

#[test]
fn quic_interval_set_intersection_theirs_before_mine() {
    let _f = Fixture::set_up();
    let mut theirs = QuicIntervalSet::new();
    theirs.add_range(s("a"), s("b"));
    theirs.add_range(s("c"), s("d"));
    expect_empty_intersection(QuicIntervalSet::from_range(s("y"), s("z")), theirs);
}

#[test]
fn quic_interval_set_intersection_mine_before_theirs() {
    let _f = Fixture::set_up();
    let mut mine = QuicIntervalSet::new();
    mine.add_range(s("a"), s("b"));
    mine.add_range(s("c"), s("d"));
    expect_empty_intersection(mine, QuicIntervalSet::from_range(s("y"), s("z")));
}

#[test]
fn quic_interval_set_intersection_theirs_before_mine_int64_singletons() {
    let _f = Fixture::set_up();
    expect_empty_intersection(set::<i64>(&[(10, 15)]), set(&[(-20, -5)]));
}

#[test]
fn quic_interval_set_intersection_mine_before_theirs_int_singletons() {
    let _f = Fixture::set_up();
    expect_empty_intersection(set::<i32>(&[(10, 15)]), set(&[(90, 95)]));
}

#[test]
fn quic_interval_set_intersection_theirs_between_mine() {
    let _f = Fixture::set_up();
    expect_empty_intersection(set::<i64>(&[(0, 5), (40, 50)]), set(&[(10, 15)]));
}

#[test]
fn quic_interval_set_intersection_mine_between_theirs() {
    let _f = Fixture::set_up();
    expect_empty_intersection(set::<i32>(&[(20, 25)]), set(&[(10, 15), (30, 32)]));
}

#[test]
fn quic_interval_set_intersection_alternating_intervals() {
    let _f = Fixture::set_up();
    let mut mine = QuicIntervalSet::new();
    let mut theirs = QuicIntervalSet::new();
    mine.add_range(10, 20);
    mine.add_range(40, 50);
    mine.add_range(60, 70);
    theirs.add_range(25, 39);
    theirs.add_range(55, 59);
    theirs.add_range(75, 79);
    expect_empty_intersection(mine, theirs);
}

#[test]
fn quic_interval_set_intersection_adjacent_alternating_non_intersecting_intervals() {
    let _f = Fixture::set_up();
    // The intersection with an adjacent interval set is empty.
    let x1 = set::<i32>(&[(0, 10)]);
    let y1 = set(&[(-50, 0), (10, 95)]);
    let mut result1 = x1.clone();
    result1.intersection(&y1);
    assert!(result1.empty(), "{result1}");

    let x2 = set::<i16>(&[(0, 10), (20, 30), (40, 90)]);
    let y2 = set(&[(-50, -40), (-2, 0), (10, 20), (32, 40), (90, 95)]);
    let mut result2 = x2.clone();
    result2.intersection(&y2);
    assert!(result2.empty(), "{result2}");

    let x3 = set::<i64>(&[(-1, 5), (5, 10)]);
    let y3 = set(&[(-10, -1), (10, 95)]);
    let mut result3 = x3.clone();
    result3.intersection(&y3);
    assert!(result3.empty(), "{result3}");
}

#[test]
fn quic_interval_set_intersection_alternating_intersecting_intervals() {
    let _f = Fixture::set_up();
    let x1 = set::<i32>(&[(0, 10)]);
    let y1 = set(&[(-50, 1), (9, 95)]);
    let expected_result1 = set(&[(0, 1), (9, 10)]);
    let mut result1 = x1.clone();
    result1.intersection(&y1);
    assert_eq!(result1, expected_result1);

    let x2 = set::<i16>(&[(0, 10), (20, 30), (40, 90)]);
    let y2 = set(&[(-50, -40), (-2, 2), (9, 21), (32, 41), (85, 95)]);
    let expected_result2 = set(&[(0, 2), (9, 10), (20, 21), (40, 41), (85, 90)]);
    let mut result2 = x2.clone();
    result2.intersection(&y2);
    assert_eq!(result2, expected_result2);

    let x3 = set::<i64>(&[(-1, 5), (5, 10)]);
    let y3 = set(&[(-10, 3), (4, 95)]);
    let expected_result3 = set(&[(-1, 3), (4, 10)]);
    let mut result3 = x3.clone();
    result3.intersection(&y3);
    assert_eq!(result3, expected_result3);
}

#[test]
fn quic_interval_set_intersection_identical() {
    let mut f = Fixture::set_up();
    let copy = f.is.clone();
    assert!(copy.intersects(&f.is));
    assert!(f.is.intersects(&copy));
    f.is.intersection(&copy);
    assert_eq!(copy, f.is);
}

#[test]
fn quic_interval_set_intersection_superset() {
    let f = Fixture::set_up();
    let mut mine = QuicIntervalSet::from_range(-1, 10000);
    assert!(mine.intersects(&f.is));
    assert!(f.is.intersects(&mine));
    mine.intersection(&f.is);
    assert_eq!(f.is, mine);
}

#[test]
fn quic_interval_set_intersection_subset() {
    let mut f = Fixture::set_up();
    let copy = f.is.clone();
    let theirs = QuicIntervalSet::from_range(-1, 10000);
    assert!(copy.intersects(&theirs));
    assert!(theirs.intersects(&copy));
    f.is.intersection(&theirs);
    assert_eq!(copy, f.is);
}

#[test]
fn quic_interval_set_intersection_large_set() {
    let _f = Fixture::set_up();
    let mut mine = QuicIntervalSet::new();
    let mut theirs = QuicIntervalSet::new();
    // mine: [0, 9), [10, 19), ..., [990, 999)
    for i in (0..1000).step_by(10) {
        mine.add_range(i, i + 9);
    }
    theirs.add_range(500, 520);
    theirs.add_range(535, 545);
    theirs.add_range(801, 809);
    assert!(mine.intersects(&theirs));
    assert!(theirs.intersects(&mine));
    mine.intersection(&theirs);
    assert!(check(
        &mine,
        &[(500, 509), (510, 519), (535, 539), (540, 545), (801, 809)]
    ));
    assert!(mine.intersects(&theirs));
    assert!(theirs.intersects(&mine));
}

/// `is` less `other`, which every difference case of the fixture reaches.
const FIXTURE_DIFFERENCE: [(i32, i32); 10] = [
    (100, 200),
    (300, 350),
    (360, 370),
    (380, 400),
    (530, 600),
    (700, 770),
    (900, 1000),
    (1100, 1200),
    (1900, 2000),
    (2100, 2200),
];

#[test]
fn quic_interval_set_difference() {
    let mut f = Fixture::set_up();
    f.is.difference(&f.other);
    assert!(check(&f.is, &FIXTURE_DIFFERENCE));
    let copy = f.is.clone();
    f.is.difference(&copy);
    assert!(f.is.empty());
}

#[test]
fn quic_interval_set_difference_single_bounds() {
    let mut f = Fixture::set_up();
    let ivals: Vec<_> = f.other.iter().cloned().collect();
    for ival in &ivals {
        f.is.difference_range(*ival.min(), *ival.max());
    }
    assert!(check(&f.is, &FIXTURE_DIFFERENCE));
}

#[test]
fn quic_interval_set_difference_single_interval() {
    let mut f = Fixture::set_up();
    let ivals: Vec<_> = f.other.iter().cloned().collect();
    for ival in &ivals {
        f.is.difference_interval(ival);
    }
    assert!(check(&f.is, &FIXTURE_DIFFERENCE));
}

#[test]
fn quic_interval_set_difference_alternating_intervals() {
    let _f = Fixture::set_up();
    let mut mine = QuicIntervalSet::new();
    let mut theirs = QuicIntervalSet::new();
    mine.add_range(10, 20);
    mine.add_range(40, 50);
    mine.add_range(60, 70);
    theirs.add_range(25, 39);
    theirs.add_range(55, 59);
    theirs.add_range(75, 79);
    mine.difference(&theirs);
    assert!(check(&mine, &[(10, 20), (40, 50), (60, 70)]));
}

#[test]
fn quic_interval_set_difference_empty_mine() {
    let _f = Fixture::set_up();
    let mut mine = QuicIntervalSet::<String>::new();
    let mut theirs = QuicIntervalSet::new();
    theirs.add_range(s("a"), s("b"));
    mine.difference(&theirs);
    assert!(mine.empty());
}

/// The difference cases whose result is `mine`'s one interval, [min, max).
fn expect_difference_keeps(mine: (&str, &str), theirs: Option<(&str, &str)>) {
    let mut m = QuicIntervalSet::new();
    let mut t = QuicIntervalSet::new();
    m.add_range(s(mine.0), s(mine.1));
    if let Some((min, max)) = theirs {
        t.add_range(s(min), s(max));
    }
    m.difference(&t);
    assert_eq!(1, m.size());
    let first = m.iter().next().unwrap();
    assert_eq!(mine.0, first.min());
    assert_eq!(mine.1, first.max());
}

#[test]
fn quic_interval_set_difference_empty_theirs() {
    let _f = Fixture::set_up();
    expect_difference_keeps(("a", "b"), None);
}

#[test]
fn quic_interval_set_difference_theirs_before_mine() {
    let _f = Fixture::set_up();
    expect_difference_keeps(("y", "z"), Some(("a", "b")));
}

#[test]
fn quic_interval_set_difference_mine_before_theirs() {
    let _f = Fixture::set_up();
    expect_difference_keeps(("a", "b"), Some(("y", "z")));
}

#[test]
fn quic_interval_set_difference_identical() {
    let _f = Fixture::set_up();
    let mut mine = QuicIntervalSet::new();
    mine.add_range(s("a"), s("b"));
    mine.add_range(s("c"), s("d"));
    let theirs = mine.clone();
    mine.difference(&theirs);
    assert!(mine.empty());
}

#[test]
fn empty_complement() {
    let _f = Fixture::set_up();
    // The complement of an empty set is the input interval.
    let mut iset = QuicIntervalSet::new();
    iset.complement(100, 200);
    assert!(check(&iset, &[(100, 200)]));
}

/// QuicIntervalSetMultipleCompactionTest's start: four disjoint ranges.
fn four_disjoint_ranges() -> QuicIntervalSet<i32> {
    let mut iset = QuicIntervalSet::new();
    iset.add_range(100, 150);
    iset.add_range(200, 250);
    iset.add_range(300, 350);
    iset.add_range(400, 450);
    assert!(check(
        &iset,
        &[(100, 150), (200, 250), (300, 350), (400, 450)]
    ));
    iset
}

#[test]
fn multiple_compaction_outer_covering() {
    let mut iset = four_disjoint_ranges();
    // A big range covering all of them.
    iset.add_range(0, 500);
    assert!(check(&iset, &[(0, 500)]));
}

#[test]
fn multiple_compaction_inner_covering() {
    let mut iset = four_disjoint_ranges();
    // A big range partly covering the leftmost and the rightmost.
    iset.add_range(125, 425);
    assert!(check(&iset, &[(100, 450)]));
}

#[test]
fn multiple_compaction_left_covering() {
    let mut iset = four_disjoint_ranges();
    // A big range partly covering the leftmost.
    iset.add_range(125, 500);
    assert!(check(&iset, &[(100, 500)]));
}

#[test]
fn multiple_compaction_right_covering() {
    let mut iset = four_disjoint_ranges();
    // A big range partly covering the rightmost.
    iset.add_range(0, 425);
    assert!(check(&iset, &[(0, 450)]));
}

/// The complement within [comp_min, comp_max) of the set holding [add_min, add_max) is `bounds`.
fn check_one_complement(
    add_min: i32,
    add_max: i32,
    comp_min: i32,
    comp_max: i32,
    bounds: &[(i32, i32)],
) -> bool {
    let mut iset = QuicIntervalSet::new();
    iset.add_range(add_min, add_max);
    iset.complement(comp_min, comp_max);
    check(&iset, bounds)
}

#[test]
fn single_interval_complement() {
    let _f = Fixture::set_up();
    //                     |-----   i  -----|
    // |----- args -----|
    assert!(check_one_complement(0, 10, 50, 150, &[(50, 150)]));

    //          |-----   i  -----|
    //    |----- args -----|
    assert!(check_one_complement(50, 150, 0, 100, &[(0, 50)]));

    //    |-----   i  -----|
    //    |----- args -----|
    assert!(check_one_complement(50, 150, 50, 150, &[]));

    //    |----------   i  ----------|
    //        |----- args -----|
    assert!(check_one_complement(50, 500, 100, 300, &[]));

    //        |----- i -----|
    //    |---------- args  ----------|
    assert!(check_one_complement(
        50,
        500,
        0,
        800,
        &[(0, 50), (500, 800)]
    ));

    //    |-----   i  -----|
    //          |----- args -----|
    assert!(check_one_complement(50, 150, 100, 300, &[(150, 300)]));

    //    |-----   i  -----|
    //                        |----- args -----|
    assert!(check_one_complement(50, 150, 200, 300, &[(200, 300)]));
}

/// The complement within [comp_min, comp_max) of a copy of `iset` is `bounds`.
fn check_complement(
    iset: &QuicIntervalSet<i32>,
    comp_min: i32,
    comp_max: i32,
    bounds: &[(i32, i32)],
) -> bool {
    let mut iset_copy = iset.clone();
    iset_copy.complement(comp_min, comp_max);
    check(&iset_copy, bounds)
}

#[test]
fn multi_interval_complement() {
    let _f = Fixture::set_up();
    let mut iset = QuicIntervalSet::new();
    iset.add_range(100, 200);
    iset.add_range(300, 400);
    iset.add_range(500, 600);

    //                     |-----   i  -----|
    // |----- comp -----|
    assert!(check_complement(&iset, 0, 50, &[(0, 50)]));

    //          |-----   i  -----|
    //    |----- comp -----|
    assert!(check_complement(&iset, 0, 200, &[(0, 100)]));
    assert!(check_complement(&iset, 0, 220, &[(0, 100), (200, 220)]));

    //    |-----   i  -----|
    //    |----- comp -----|
    assert!(check_complement(&iset, 100, 600, &[(200, 300), (400, 500)]));

    //    |----------   i  ----------|
    //        |----- comp -----|
    assert!(check_complement(&iset, 300, 400, &[]));
    assert!(check_complement(&iset, 250, 400, &[(250, 300)]));
    assert!(check_complement(&iset, 300, 450, &[(400, 450)]));
    assert!(check_complement(&iset, 250, 450, &[(250, 300), (400, 450)]));

    //        |----- i -----|
    //    |---------- comp  ----------|
    assert!(check_complement(
        &iset,
        0,
        700,
        &[(0, 100), (200, 300), (400, 500), (600, 700)]
    ));

    //    |-----   i  -----|
    //          |----- comp -----|
    assert!(check_complement(&iset, 400, 700, &[(400, 500), (600, 700)]));
    assert!(check_complement(&iset, 350, 700, &[(400, 500), (600, 700)]));

    //    |-----   i  -----|
    //                        |----- comp -----|
    assert!(check_complement(&iset, 700, 800, &[(700, 800)]));
}

#[test]
fn to_string() {
    let _f = Fixture::set_up();
    let mut iset = QuicIntervalSet::new();
    iset.add_range(300, 400);
    iset.add_range(100, 200);
    iset.add_range(500, 600);
    assert!(!iset.to_string().is_empty());
    // The order and format are guaranteed.
    assert_eq!("{ [100, 200) [300, 400) [500, 600) }", iset.to_string());
    assert_eq!("{ [1, 2) }", QuicIntervalSet::from_range(1, 2).to_string());
    assert_eq!("{ }", QuicIntervalSet::<i32>::new().to_string());
}

#[test]
fn construction_discards_empty_interval() {
    let _f = Fixture::set_up();
    assert!(QuicIntervalSet::from_interval(qi(2, 2)).empty());
    assert!(QuicIntervalSet::from_range(2, 2).empty());
    assert!(!QuicIntervalSet::from_interval(qi(2, 3)).empty());
    assert!(!QuicIntervalSet::from_range(2, 3).empty());
}

#[test]
fn swap() {
    let _f = Fixture::set_up();
    let mut a = QuicIntervalSet::new();
    let mut b = QuicIntervalSet::new();
    a.add_range(300, 400);
    b.add_range(100, 200);
    b.add_range(500, 600);
    std::mem::swap(&mut a, &mut b);
    assert!(check(&a, &[(100, 200), (500, 600)]));
    assert!(check(&b, &[(300, 400)]));
    std::mem::swap(&mut a, &mut b);
    assert!(check(&a, &[(300, 400)]));
    assert!(check(&b, &[(100, 200), (500, 600)]));
}

/// A type with no Debug or Display, whose values all compare equal: comparing its sets needs neither.
#[derive(Clone, Default, PartialEq, PartialOrd)]
struct NotOstreamable;

#[test]
fn interval_of_type_with_no_ostream_support() {
    let _f = Fixture::set_up();
    let v = NotOstreamable;
    let d = QuicIntervalSet::from_interval(qi(v.clone(), v));
    assert!(d == d);
}

/// QuicIntervalSetInitTest's intervals_.
fn init_intervals() -> Vec<QuicInterval<i32>> {
    vec![qi(0, 1), qi(2, 4)]
}

fn init_list() -> [QuicInterval<i32>; 3] {
    [qi(0, 1), qi(2, 3), qi(3, 4)]
}

#[test]
fn init_direct_init() {
    let s: QuicIntervalSet<i32> = init_list().into_iter().collect();
    assert_eq!(s.iter().cloned().collect::<Vec<_>>(), init_intervals());
}

#[test]
fn init_copy_init() {
    let s = QuicIntervalSet::from_iter(init_list());
    assert_eq!(s.iter().cloned().collect::<Vec<_>>(), init_intervals());
}

#[test]
fn init_assign_iter_pair() {
    // assign clears what was there.
    let mut s = QuicIntervalSet::from_range(0, 1000);
    s.assign(init_intervals());
    assert_eq!(s.iter().cloned().collect::<Vec<_>>(), init_intervals());
}

#[test]
fn init_assign_init_list() {
    let mut s = QuicIntervalSet::from_range(0, 1000);
    s.assign(init_list());
    assert_eq!(s.iter().cloned().collect::<Vec<_>>(), init_intervals());
}

#[test]
fn init_assignment_init_list() {
    let mut s = QuicIntervalSet::new();
    s.assign(init_list());
    assert_eq!(s.iter().cloned().collect::<Vec<_>>(), init_intervals());
}

#[test]
fn init_braced_init_then_braced_assign() {
    let mut s: QuicIntervalSet<i32> = init_list().into_iter().collect();
    s.assign([qi(0, 1), qi(2, 4)]);
    assert_eq!(s.iter().cloned().collect::<Vec<_>>(), init_intervals());
}
