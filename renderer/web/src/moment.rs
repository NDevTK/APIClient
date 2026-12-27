//! HTML §2.3.5 Dates and times, as the controls for them read and write them: a number of milliseconds since 1970 in UTC, and for a
//! month the months since then.

const DAY: f64 = 86_400_000.0;

/// The last year whose days ECMAScript counts.
const LAST: i64 = 275_760;

/// The days from 1970 to a day of the proleptic Gregorian calendar.
pub fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// The year, the month and the day so many days from 1970.
pub fn date(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let (era, of_era) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = (month + 2) % 12 + 1;
    (year + era * 400 + i64::from(month <= 2), month, day)
}

fn days_of_month(year: i64, month: i64) -> i64 {
    let (next, year_of_next) = if month == 12 {
        (1, year + 1)
    } else {
        (month + 1, year)
    };
    days(year_of_next, next, 1) - days(year, month, 1)
}

/// The Monday of the first week of a year: §2.3.5.8 Weeks.
fn first_monday(year: i64) -> i64 {
    let day = days(year, 1, 4);
    day - (day + 3).rem_euclid(7)
}

fn digits(text: &str, least: usize) -> Option<i64> {
    let is_one = text.len() >= least && text.bytes().all(|byte| byte.is_ascii_digit());
    is_one.then(|| text.parse().ok())?
}

fn month(text: &str) -> Option<(i64, i64)> {
    let (year, month) = text.split_once('-')?;
    let year = digits(year, 4).filter(|year| (1..=LAST).contains(year))?;
    let month = digits(month, 2).filter(|_| month.len() == 2)?;
    (1..=12).contains(&month).then_some((year, month))
}

/// The milliseconds of a "valid date string".
fn day(text: &str) -> Option<f64> {
    let (of_month, day) = text.rsplit_once('-')?;
    let (year, month) = month(of_month)?;
    let day = digits(day, 2).filter(|_| day.len() == 2)?;
    let is_one = (1..=days_of_month(year, month)).contains(&day);
    is_one.then(|| days(year, month, day) as f64 * DAY)
}

/// The milliseconds of a "valid time string".
fn time(text: &str) -> Option<f64> {
    let mut parts = text.split(':');
    let two = |text: &str, most: i64| {
        let number = digits(text, 2).filter(|_| text.len() == 2)?;
        (number <= most).then_some(number)
    };
    let (hour, minute) = (two(parts.next()?, 23)?, two(parts.next()?, 59)?);
    let mut left = 0;
    if let Some(second) = parts.next() {
        let (second, part) = second
            .split_once('.')
            .map_or((second, None), |of| (of.0, Some(of.1)));
        left = two(second, 59)? * 1000;
        if let Some(part) = part {
            let number = digits(part, 1).filter(|_| part.len() <= 3)?;
            left += number * [100, 10, 1][part.len() - 1];
        }
    }
    let whole = (hour * 60 + minute) * 60_000 + left;
    parts.next().is_none().then_some(whole as f64)
}

/// A "valid local date and time string", or one with a space.
fn both(text: &str) -> Option<f64> {
    let (date, of_day) = text.split_once(['T', ' '])?;
    Some(day(date)? + time(of_day)?)
}

/// The number that the text of a control of this type says.
pub fn read(kind: &str, text: &str) -> Option<f64> {
    match kind {
        "date" => day(text),
        "month" => month(text).map(|(year, month)| ((year - 1970) * 12 + month - 1) as f64),
        "week" => {
            let (year, week) = text.split_once("-W")?;
            let year = digits(year, 4).filter(|year| (1..=LAST).contains(year))?;
            let week = digits(week, 2).filter(|_| week.len() == 2)?;
            let monday = first_monday(year) + (week - 1) * 7;
            (week >= 1 && monday < first_monday(year + 1)).then_some(monday as f64 * DAY)
        }
        "time" => time(text),
        "datetime-local" => both(text),
        _ => None,
    }
}

fn written_time(left: i64) -> String {
    let (minutes, rest) = (left / 60_000, left % 60_000);
    let mut out = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    if rest != 0 {
        out.push_str(&format!(":{:02}", rest / 1000));
    }
    if rest % 1000 != 0 {
        out.push_str(&format!(".{:03}", rest % 1000));
    }
    out
}

/// The text of the number for a control of this type, or an empty one where it says none.
pub fn write(kind: &str, number: f64) -> String {
    let whole = number.floor() as i64;
    let (of, left) = (whole.div_euclid(DAY as i64), whole.rem_euclid(DAY as i64));
    let is_day = |days: i64| (days..=100_000_000).contains(&of);
    let said = |(year, month, day): (i64, i64, i64)| format!("{year:04}-{month:02}-{day:02}");
    let first = days(1, 1, 1);
    match kind {
        "month" => {
            let (year, month) = (1970 + whole.div_euclid(12), whole.rem_euclid(12) + 1);
            if !(1..=LAST).contains(&year) || year == LAST && month > 9 {
                return String::new();
            }
            format!("{year:04}-{month:02}")
        }
        "date" if is_day(first) => said(date(of)),
        "week" if is_day(first) => {
            let monday = of - (of + 3).rem_euclid(7);
            let (year, ..) = date(monday + 3);
            let week = (monday - first_monday(year)) / 7 + 1;
            format!("{year:04}-W{week:02}")
        }
        "time" => written_time(left),
        "datetime-local" if is_day(first) => format!("{}T{}", said(date(of)), written_time(left)),
        _ => String::new(),
    }
}

/// "Valid normalized local date and time string" of a text that says one.
pub fn normalized(text: &str) -> Option<String> {
    both(text).map(|number| write("datetime-local", number))
}

/// The milliseconds of the moment that a control of this type names as a Date, and what a Date is as its number.
pub fn to_date(kind: &str, number: f64) -> f64 {
    if kind != "month" {
        return number;
    }
    let (year, month) = (
        (number / 12.0).floor() as i64 + 1970,
        (number as i64).rem_euclid(12) + 1,
    );
    days(year, month, 1) as f64 * DAY
}

pub fn of_date(kind: &str, time: f64) -> f64 {
    if kind != "month" {
        return time;
    }
    let (year, month, _) = date((time / DAY).floor() as i64);
    ((year - 1970) * 12 + month - 1) as f64
}
