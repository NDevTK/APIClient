// What Temporal says in the languages of people, and the errors, orders and descriptors that a page can see.
const say = f => { try { const v = f(); return typeof v === "string" ? v : JSON.stringify(v); } catch (e) { return e.name; } };
const { Instant, PlainDate, PlainTime, PlainDateTime, PlainYearMonth, PlainMonthDay, ZonedDateTime, Duration, Now } = Temporal;
print("" + Temporal, "" + Now, Object.getOwnPropertyNames(Temporal).sort().join(), Object.getOwnPropertyNames(Now).sort().join());
for (const of of [Instant, PlainDate, PlainTime, PlainDateTime, PlainYearMonth, PlainMonthDay, ZonedDateTime, Duration]) {
  print(of.name, of.length, Object.getOwnPropertyNames(of).sort().join(), Object.getOwnPropertyNames(of.prototype).sort().join());
}
const all = {
  gregorian: PlainDate.from("2026-04-09[u-ca=gregory]"), iso: PlainDate.from("2026-04-09"), time: PlainTime.from("13:05:06.123456"),
  both: PlainDateTime.from("2026-04-09T13:05:06.789"), month: PlainYearMonth.from({ year: 2026, month: 4, calendar: "gregory" }),
  day: PlainMonthDay.from({ monthCode: "M04", day: 9, calendar: "gregory" }), other: PlainYearMonth.from("2026-04"),
  instant: Instant.from("2026-04-09T13:05:06Z"), zoned: ZonedDateTime.from("2026-04-09T13:05:06+02:00[Europe/Berlin]"),
  hebrew: PlainDate.from("2026-04-09[u-ca=hebrew]"),
};
const options = [undefined, { dateStyle: "full" }, { dateStyle: "short" }, { timeStyle: "short" }, { timeStyle: "full" }, { dateStyle: "long", timeStyle: "long" }, { year: "numeric" }, { hour: "numeric" },
  { month: "long" }, { weekday: "long" }, { day: "2-digit", hour: "numeric" }, { era: "short" }, { timeZoneName: "short" }, { hour: "numeric", timeZoneName: "short" }, { timeZone: "America/New_York" },
  { dayPeriod: "long" }, { fractionalSecondDigits: 2 }, { month: "short", day: "numeric", year: "2-digit", hour12: false, hour: "numeric", minute: "2-digit" }, { hourCycle: "h23" }];
for (const language of ["en", "de", "ja"]) for (const [name, of] of Object.entries(all)) for (const option of options) {
  const own = say(() => of.toLocaleString(language, option)), format = say(() => new Intl.DateTimeFormat(language, { timeZone: "UTC", ...option }).format(of));
  print(language, name, JSON.stringify(option ?? 0), own, own === format ? "" : format);
}
for (const calendar of ["buddhist", "chinese", "coptic", "dangi", "ethioaa", "ethiopic", "gregory", "hebrew", "indian", "islamic-civil", "islamic-tbla", "islamic-umalqura", "japanese", "persian", "roc"]) {
  const date = PlainDate.from("2025-07-28").withCalendar(calendar), { era, eraYear, year, month, monthCode, day, daysInMonth, daysInYear, monthsInYear, inLeapYear, dayOfYear } = date;
  print(calendar, say(() => ({ era, eraYear, year, month, monthCode, day, daysInMonth, daysInYear, monthsInYear, inLeapYear, dayOfYear })), `${date.add({ months: 14, days: 3 })}`, `${date.until(`2031-01-01[u-ca=${calendar}]`, { largestUnit: "years" })}`,
    `${date.toPlainYearMonth()}`, `${date.toPlainMonthDay()}`, date.toLocaleString(`en-u-ca-${calendar}`, { dateStyle: "long" }));
}
const format = new Intl.DateTimeFormat("en", { timeZone: "UTC" });
for (const [from, to] of [[], [1], [NaN, 1], [1, NaN], [2, 1], [0, 864e5 * 40], [all.iso, 1], [all.iso, all.time], [all.zoned, all.zoned], [all.iso, PlainDate.from("2026-05-01")], [all.time, PlainTime.from("20:00")], [all.month, PlainYearMonth.from({ year: 2027, month: 1, calendar: "gregory" })]]) {
  print(say(() => format.formatRange(from, to)), say(() => format.formatRangeToParts(from, to)));
}
const long = Duration.from("P1Y2M3W4DT5H6M7.008009001S");
const styles = [undefined, { style: "long" }, { style: "narrow" }, { style: "digital" }, { style: "digital", hoursDisplay: "auto" }, { minutes: "numeric" }, { seconds: "numeric" }, { hours: "2-digit", secondsDisplay: "auto" },
  { milliseconds: "numeric" }, { style: "digital", fractionalDigits: 2 }, { style: "long", fractionalDigits: 3, milliseconds: "numeric" }, { hours: "numeric", minutes: "long" }, { milliseconds: "numeric", millisecondsDisplay: "always" }, { fractionalDigits: 10 }, 1];
for (const style of styles) {
  print(JSON.stringify(style ?? 0), say(() => new Intl.DurationFormat("en", style).resolvedOptions()));
  for (const of of [long, long.negated(), "PT2M", { hours: 1, seconds: 3 }, { seconds: -3 }, { minutes: 5, nanoseconds: 1 }, new Duration(), { days: 1, seconds: 3 }]) {
    print(["en", "de", "ar-EG", "da"].map(language => say(() => new Intl.DurationFormat(language, style).format(of))).join(" | "), say(() => new Intl.DurationFormat("en", style).formatToParts(of)));
  }
}
for (const of of ["x", 1, {}, { hours: 1.5 }, { hours: 1, minutes: -1 }, { hours: "2" }, { hours: 2 ** 53 }]) print(say(() => new Intl.DurationFormat("en").format(of)));
print(say(() => long.toLocaleString()), say(() => long.toLocaleString("fr", { style: "long" })));
