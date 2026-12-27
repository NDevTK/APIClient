// Writes data.bin, which src/data.rs reads: for each locale that Chrome has, what CLDR says of its numbers, dates, units, currencies
// and lists, a text by a name, and under the locale of no name what holds for all.
//
//   node renderer/locale/cldr.mjs <directory> <chrome>
//
// Under the name `version` it says which version of CLDR that is and the SHA-256 of what was read. The directory holds the npm packages
// cldr-core, cldr-bcp47, cldr-numbers-full, cldr-dates-full, cldr-units-full, cldr-misc-full, cldr-localenames-full
// and those of CALENDARS of one version, each unpacked in a directory of its name, and in cldr-root the file common/main/root.xml of the
// same release of github.com/unicode-org/cldr, for what the packages leave out: the calendar of ISO 8601.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const [directory, chrome] = process.argv.slice(2);
const hash = createHash("sha256");
const read = path => {
  const bytes = readFileSync(join(directory, path));
  hash.update(`${path}\0`).update(bytes);
  return JSON.parse(bytes);
};
const supplement = name => read(`cldr-core/supplemental/${name}.json`).supplemental;
const packages = [...read("cldr-core/availableLocales.json").availableLocales.full, ...read("cldr-core/defaultContent.json").defaultContent];
// Chrome has those with a script and a region by their region alone too.
const known = [...new Set([...packages, ...packages.map(tag => tag.replace(/^(\w+)-[A-Z][a-z]{3}-(\w+)$/, "$1-$2"))])];

/** The codes that English has names for in CLDR, of which Chrome has fewer. */
const codesOf = (file, key = file) => Object.keys(read(`cldr-localenames-full/main/en/${file}.json`).main.en.localeDisplayNames[key]).filter(code => !/-(alt|menu)-/.test(code) && code !== "alt");
const codes = { language: codesOf("languages").concat("az-Arab"), region: codesOf("territories"), script: codesOf("scripts"), variant: codesOf("variants"),
  calendar: Object.keys(read("cldr-bcp47/bcp47/calendar.json").keyword.u.ca).filter(code => !code.startsWith("_")).concat("ethiopic-amete-alem") };

/** What the page's function gives in Chrome. */
const ask = (what, ...given) => {
  const at = mkdtempSync(join(tmpdir(), "cldr-"));
  try {
    writeFileSync(join(at, "page.html"), `<!doctype html><meta charset=utf-8><pre></pre><script>document.querySelector("pre").textContent = JSON.stringify((${what})(...${JSON.stringify(given)}))</script>`);
    const page = execFileSync(chrome, ["--headless", "--no-sandbox", "--disable-gpu", `--user-data-dir=${join(at, "profile")}`,
      "--host-resolver-rules=MAP * 127.0.0.1", "--dump-dom", `file://${join(at, "page.html")}`], { encoding: "utf8", maxBuffer: 1 << 28, timeout: 300_000, stdio: ["ignore", "pipe", "ignore"] });
    return JSON.parse(page.match(/<pre>([^]*?)<\/pre>/)[1].replaceAll("&nbsp;", "\u00a0").replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&amp;", "&"));
  } finally {
    rmSync(at, { recursive: true, force: true });
  }
};
const has = ask((known, codes) => ({
  locales: known.filter(tag => Intl.DateTimeFormat.supportedLocalesOf(tag).length && Intl.NumberFormat(tag).resolvedOptions().locale === tag),
  units: Intl.supportedValuesOf("unit"),
  currencies: Intl.supportedValuesOf("currency"),
  systems: Intl.supportedValuesOf("numberingSystem"),
  calendars: Intl.supportedValuesOf("calendar"),
  collations: Intl.supportedValuesOf("collation"),
  zones: Intl.supportedValuesOf("timeZone"),
  // The time zones of each region, and the orders of texts that a locale has where they are not those of the one that its tag begins with.
  regional: [...Array(26 ** 2).keys()].map(i => String.fromCharCode(65 + i / 26, 65 + i % 26)).concat("001").flatMap(region => {
    const all = new Intl.Locale(`und-${region}`).getTimeZones();
    return all.length ? [[region, all]] : [];
  }),
  orders: Object.entries(known.reduce((all, tag) => {
    const say = tag => new Intl.Locale(tag).getCollations().join("|");
    const { language, script } = new Intl.Locale(tag);
    for (const of of ["und", language, ...script ? [`${language}-${script}`] : [], tag]) {
      let above = of.replace(/-?[^-]+$/, "");
      while (above && !(above in all)) above = above.replace(/-?[^-]+$/, "");
      if (all[above || "und"] !== say(of)) all[of] = say(of);
    }
    return all;
  }, {})),
  // Chrome leaves out what some languages say of their numbers or their dates, and has what holds for all in its place.
  numberless: known.filter(tag => Intl.NumberFormat(`${tag}-u-nu-latn`, { notation: "compact", compactDisplay: "long" }).format(1e6) === "1M"),
  dateless: known.filter(tag => Intl.DateTimeFormat(`${tag}-u-nu-latn-ca-gregory`, { month: "long" }).format(0) === "M01"),
  // Whether an hour with a time zone has the letter behind it that the root of CLDR says.
  hours: Object.fromEntries(known.map(tag => [tag, Intl.DateTimeFormat(`${tag}-u-nu-latn-ca-gregory`, { hour: "numeric", hourCycle: "h23", timeZoneName: "short", timeZone: "UTC" }).format(0).includes("h")])),
  halves: Object.fromEntries(known.map(tag => [tag, [0, 432e5].map(time => Intl.DateTimeFormat(`${tag}-u-nu-latn-ca-gregory`, { hour: "numeric", hourCycle: "h12", timeZone: "UTC" }).formatToParts(time).find(part => part.type === "dayPeriod")?.value)])),
  tokyo: Object.fromEntries(known.map(tag => [tag, Intl.DateTimeFormat(`${tag}-u-nu-latn-ca-gregory`, { timeZoneName: "long", timeZone: "Asia/Tokyo" }).formatToParts(0).find(part => part.type === "timeZoneName").value])),
  // The signs that it has beside Arabic digits, which the packages have of few.
  signs: Object.fromEntries(known.map(tag => [tag, Object.fromEntries(["arab", "arabext"].map(system => {
    const format = Intl.NumberFormat(`${tag}-u-nu-${system}`, { notation: "scientific", minimumIntegerDigits: 4, signDisplay: "always" });
    const find = (parts, kind) => parts.find(part => part.type === kind)?.value;
    const before = parts => parts.slice(0, parts.findIndex(part => part.type === "integer")).map(part => part.value).join("");
    const less = format.formatToParts(-1234.5), more = format.formatToParts(1234.5);
    return [system, { minusSign: before(less), plusSign: before(more), decimal: find(less, "decimal"), group: find(less, "group"), exponential: find(less, "exponentSeparator") }];
  }))])),
  // Its names of languages, regions, scripts, variants and calendars, the short ones where they are others, and of a language with a script
  // or a region where that has a name of its own. In the last two are the names of what stands for itself.
  names: Object.fromEntries(known.filter(tag => Intl.NumberFormat(tag).resolvedOptions().locale === tag).map(tag => {
    const all = {}, formats = {};
    const say = (type, style, code, languageDisplay = "standard", fallback = "none") => {
      const format = formats[[type, style, languageDisplay, fallback]] ??= new Intl.DisplayNames(tag, { type, style, languageDisplay, fallback });
      try {
        return format.of(code);
      } catch {}
    };
    for (const type of ["language", "region", "script", "calendar"]) {
      for (const code of codes[type]) {
        const long = say(type, "long", code, "dialect"), short = say(type, "short", code, "dialect");
        const isPutTogether = (name, style) => type === "language" && code.includes("-") && name === say(type, style, code);
        const isNamed = long !== undefined && !isPutTogether(long, "long");
        if (isNamed) all[`${type}/${code}`] = long;
        if (short !== undefined && (isNamed ? short !== long : !isPutTogether(short, "short"))) all[`${type}/${code}/short`] = short;
      }
    }
    for (const variant of codes.variant) {
      const name = say("language", "long", `xx-${variant}`, "standard", "code"), other = say("language", "long", `xx-${variant}`);
      const [before, behind] = say("language", "long", "xx-QN", "standard", "code").split("QN");
      if (other !== undefined || !name.toUpperCase().includes(variant.toUpperCase())) all[`variant/${variant.toLowerCase()}`] = name.slice(before.length, name.length - behind.length);
    }
    all.one = say("language", "long", "xx-QN", "standard", "code").replace("xx", "{0}").replace("QN", "{1}");
    all.two = say("language", "long", "xx-Qabc-QN", "standard", "code").replace("xx", "{0}").replace("Qabc", "{1}").replace("QN", "{2}");
    return [tag, all];
  })),
  days: Object.fromEntries(known.map(tag => [tag, Intl.NumberFormat(`${tag}-u-nu-latn`, { style: "unit", unit: "day", unitDisplay: "long" }).format(5)])),
  dollars: Object.fromEntries(known.map(tag => [tag, Intl.NumberFormat(`${tag}-u-nu-latn`, { style: "currency", currency: "USD", currencyDisplay: "name", maximumFractionDigits: 0 }).format(5)])),
}), known, codes);
const { numberless, dateless, days, dollars, halves, hours, names: displayed, orders, regional, signs, tokyo } = has;
for (const name of ["numberless", "dateless", "days", "dollars", "halves", "hours", "names", "orders", "regional", "signs", "tokyo"]) delete has[name];

/** What the function gives for each locale, of few locales a page: a format costs Chrome half a megabyte. */
const each = what => Array.from({ length: Math.ceil(known.length / 50) }, (_, i) => known.slice(i * 50, i * 50 + 50)).flatMap(tags =>
  ask(`tags => tags.map(${what})`, tags));

// How a locale puts a date before a time, in the Gregorian calendar, in one of the others and in the two that have no part in those, and how
// it writes a time in each.
const shown = each(tag => {
  const format = (calendar, of) => Intl.DateTimeFormat(`${tag}-u-nu-latn-ca-${calendar}`, { timeZone: "UTC", ...of }).format(18367e3);
  const widths = ["full", "long", "medium", "short"];
  return {
    glue: Object.fromEntries(["gregory", "buddhist", "chinese", "dangi", "iso8601"].map(calendar => [calendar, widths.map(dateStyle =>
      format(calendar, { dateStyle, timeStyle: "short" }).replace(format(calendar, { dateStyle }), "{1}").replace(format(calendar, { timeStyle: "short" }), "{0}").replace(/[a-z]+/gi, "'$&'"))])),
    times: Object.fromEntries(["chinese", "dangi", "iso8601", "buddhist", "gregory"].map(calendar => [calendar,
      widths.flatMap(timeStyle => [undefined, "h12", "h23"].map(hourCycle => format(calendar, { timeStyle, hourCycle })))])),
  };
});
const glue = Object.fromEntries(known.map((tag, i) => [tag, shown[i].glue]));
// Whose Chinese and Korean calendars have the times of all languages, which that of ISO 8601 has too, and whose other calendars have other
// times than the Gregorian one, which are those of the locale above.
const timeless = Object.fromEntries(["chinese", "dangi"].map(name => [name, known.filter((_, i) => shown[i].times[name].join() === shown[i].times.iso8601.join())]));
const otherwise = known.filter((_, i) => [0, 3, 6, 9].some(at => shown[i].times.buddhist[at] !== shown[i].times.gregory[at]));

// The time zones as Chrome's own tables have them: the seconds that each is ahead of UTC at first, then each change as the seconds since
// the one before and the new seconds ahead, all in base 36 and with a letter where a name of the summer is used from then on, and where a change comes back each year from 2038 on two rules as the TZ
// variable of POSIX has them: month, week (5 for the last), weekday, the second of the local day, the new seconds ahead, and 1 for a summer.
const zoneNames = Object.values(read("cldr-bcp47/bcp47/timezone.json").keyword.u.tz).flatMap(of => of._alias?.split(" ") ?? []);
const canonical = ask(names => names.flatMap(name => {
  try {
    const of = Intl.DateTimeFormat("en", { timeZone: name }).resolvedOptions().timeZone;
    Temporal.Now.zonedDateTimeISO(of);
    return [[name, of]];
  } catch {
    return [];
  }
}), zoneNames);
const zonesOf = ask(zones => Object.fromEntries(zones.map(zone => {
  const end = Date.UTC(2038, 0), far = Date.UTC(2200, 0), day = 86400;
  let at = Temporal.Instant.fromEpochMilliseconds(-1e14).toZonedDateTimeISO(zone);
  let ahead = at.offsetNanoseconds / 1e9;
  const first = ahead, list = [];
  const names = Intl.DateTimeFormat("en", { timeZone: zone, timeZoneName: "long" });
  const isSummer = second => /Summer|Daylight|Irish/.test(names.format(second * 1000));
  while ((at = at.getTimeZoneTransition("next")) && at.epochMilliseconds < far) {
    const next = at.offsetNanoseconds / 1e9;
    list.push({ at: at.epochMilliseconds / 1000, next, local: at.epochMilliseconds / 1000 + ahead, isSummer: isSummer(at.epochMilliseconds / 1000) });
    ahead = next;
  }
  // Where a zone keeps its clock and has the name of the other half of the year for it from some time on.
  for (let i = 0; i < list.length; i++) {
    const { at, next, isSummer: was } = list[i], until = list[i + 1]?.at ?? Math.min(at + 700 * day, far / 1000);
    if (until - at < 250 * day) continue;
    let from = at, to = at;
    while (to < until - 1 && isSummer(to) === was) [from, to] = [to, Math.min(to + 30 * day, until - 1)];
    if (isSummer(to) === was) continue;
    while (to - from > 1) {
      const middle = Math.floor((from + to) / 2);
      if (isSummer(middle) === was) from = middle;
      else to = middle;
    }
    list.splice(i + 1, 0, { at: to, next, local: to + next, isSummer: !was });
  }
  const rule = all => {
    for (const shift of [0, day, -day]) {
      const dates = all.map(change => new Date((change.local - shift) * 1000));
      const month = dates[0].getUTCMonth(), weekday = dates[0].getUTCDay(), time = (dates[0] / 1000) % day, week = Math.ceil(dates[0].getUTCDate() / 7);
      if (!dates.every(date => date.getUTCMonth() === month && date.getUTCDay() === weekday && (date / 1000) % day === time)) continue;
      if (dates.every(date => new Date(+date + 7 * day * 1000).getUTCMonth() !== month)) return [month + 1, 5, weekday, time + shift, all[0].next, +all[0].isSummer];
      if (dates.every(date => Math.ceil(date.getUTCDate() / 7) === week)) return [month + 1, week, weekday, time + shift, all[0].next, +all[0].isSummer];
    }
  };
  const late = list.filter(change => change.at * 1000 >= end);
  const rules = [...new Set(late.map(change => change.next))].map(next => rule(late.filter(change => change.next === next)));
  const has = rules.length === 2 && rules.every(rule => rule);
  let last = 0;
  const changes = (has ? list.filter(change => change.at * 1000 < end) : list).map(({ at, next, isSummer }) => {
    const text = `${(at - last).toString(36)} ${next.toString(36)}${isSummer ? " s" : ""}`;
    last = at;
    return text;
  });
  return [zone, [first.toString(36), changes.join(","), has ? rules.map(rule => rule.join(" ")).join(",") : ""].join("|")];
})), [...new Set(canonical.map(([, name]) => name))]);


const given = supplement("parentLocales").parentLocales.parentLocale;
const likely = supplement("likelySubtags").likelySubtags;
/** A tag without a script is of the one that its region likely writes, where that is not the usual one of the language: `zh-TW`. */
const written = tag => {
  const [language, region, ...others] = tag.split("-");
  const script = of => (likely[of] ?? "").split("-")[1];
  const own = script(`${language}-${region}`) ?? script(language);
  return others.length || !region || region.length === 4 || own === script(language) ? undefined : `${language}-${own}`;
};
const parent = tag => {
  if (tag === "und") return undefined;
  const above = given[tag] ?? written(tag) ?? (tag.includes("-") ? tag.slice(0, tag.lastIndexOf("-")) : "und");
  return above === "root" ? "und" : above;
};

const leaves = function* (value, path = []) {
  if (value._value !== undefined) yield [path, value._value];
  else if (typeof value === "object") for (const [key, of] of Object.entries(value)) yield* leaves(of, [...path, key]);
  else yield [path, value];
};
const main = (part, file, tag) => {
  try {
    return read(`cldr-${part}-full/main/${tag}/${file}.json`).main[tag];
  } catch (error) {
    if (error.code === "ENOENT") return {};
    throw error;
  }
};
const POWERS = Array.from({ length: 18 }, (_, i) => `1${"0".repeat(i + 3)}`);

/** Patterns of short and long numbers: a name for each plural form, and in it the pattern of each power of ten from 1000 on. */
const powers = (name, of, set) => {
  const forms = {};
  for (const [key, pattern] of Object.entries(of)) {
    const [, power, form, alpha] = key.match(/^(10+)-count-([^-]+)(-alt-alphaNextToNumber)?$/);
    (forms[alpha ? `alpha/${form}` : form] ??= {})[power] = pattern;
  }
  for (const [form, all] of Object.entries(forms)) set(`${name}/${form}`, POWERS.map(power => all[power] ?? "").join("|"));
};

/** What ICU's root says of Arabic digits, which the packages leave out: read from Chrome's Intl.NumberFormat("en-u-nu-arab"). */
const arabic = set => {
  const symbols = {
    arab: { decimal: "٫", group: "٬", percentSign: "٪\u061c", plusSign: "\u061c+", minusSign: "\u061c-", exponential: "اس" },
    arabext: { decimal: "٫", group: "٬", percentSign: "٪", plusSign: "\u200e+\u200e", minusSign: "\u200e-\u200e", exponential: "×۱۰^" },
  };
  for (const [system, all] of Object.entries(symbols)) for (const [name, text] of Object.entries(all)) set(`symbol/${system}/${name}`, text);
  for (const style of ["standard", "accounting"]) set(`number/arab/${style}`, "#,##0.00\u00a0¤");
  set("number/arab/percent", "#,##0%");
};

const numbers = (of, set) => {
  for (const [key, value] of Object.entries(of ?? {})) {
    const [name, system] = key.split("-numberSystem-");
    if (key === "defaultNumberingSystem") set("nu", value);
    else if (key === "otherNumberingSystems") for (const [kind, system] of Object.entries(value)) set(`nu/${kind}`, system);
    else if (key === "minimumGroupingDigits") set("grouping", value);
    else if (name === "symbols") for (const [symbol, text] of Object.entries(value)) set(`symbol/${system}/${symbol}`, text);
    else if (name === "miscPatterns") for (const [misc, text] of Object.entries(value)) set(`number/${system}/${misc}`, text);
    else if (name === "percentFormats" || name === "scientificFormats") set(`number/${system}/${name.slice(0, -7)}`, value.standard);
    else if (name === "decimalFormats") {
      set(`number/${system}/decimal`, value.standard);
      for (const width of ["short", "long"]) powers(`number/${system}/${width}`, value[width].decimalFormat, set);
    } else if (name === "currencyFormats") {
      for (const style of ["standard", "accounting"]) {
        set(`number/${system}/${style}`, value[style]);
        // Some systems of digits have no pattern of their own for these.
        for (const [name, key] of [["alpha", "alphaNextToNumber"], ["bare", "noCurrency"]]) {
          const pattern = value[`${style}-${key}`];
          if (pattern) set(`number/${system}/${style}/${name}`, pattern);
        }
      }
      for (const side of ["before", "after"]) set(`number/${system}/spacing/${side}`, value.currencySpacing[`${side}Currency`].insertBetween);
      for (const [key, pattern] of Object.entries(value)) if (key.startsWith("unitPattern-count-")) set(`number/${system}/name/${key.slice(18)}`, pattern);
      if (value.short) powers(`number/${system}/currency`, value.short.standard, set);
    }
  }
};

const currencies = (of, set) => {
  for (const [code, value] of Object.entries(of ?? {})) {
    for (const [key, text] of Object.entries(value)) {
      const name = { symbol: "symbol", "symbol-alt-narrow": "narrow", displayName: "name" }[key];
      if (name) set(`currency/${code}/${name}`, text);
      else if (key.startsWith("displayName-count-")) set(`currency/${code}/name/${key.slice(18)}`, text);
    }
  }
};

const units = (of, set) => {
  for (const width of ["long", "short", "narrow"]) {
    for (const [key, value] of Object.entries(of?.[width] ?? {})) {
      if (key === "per") set(`unit/${width}/per`, value.compoundUnitPattern);
      const unit = key.slice(key.indexOf("-") + 1);
      if (!has.units.includes(unit) && !["kilometer-per-hour", "mile-per-hour", "meter-per-second", "liter-per-kilometer", "mile-per-gallon"].includes(unit)) continue;
      for (const [name, text] of Object.entries(value)) {
        if (name === "perUnitPattern") set(`unit/${width}/${unit}/per`, text);
        else if (name.startsWith("unitPattern-count-")) set(`unit/${width}/${unit}/${name.slice(18)}`, text);
      }
    }
  }
  for (const [key, value] of Object.entries(of ?? {})) if (key.startsWith("durationUnit-type-")) set(`unit/${key.slice(18)}`, value.durationUnitPattern);
};

const isPlain = key => !["-alt-", "-count-", "-yeartype-"].some(kind => key.includes(kind));
const DAYS = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
const calendar = (of, set) => {
  if (!of) return;
  const widths = (name, table, order) => {
    for (const [context, all] of Object.entries(table)) for (const [width, names] of Object.entries(all)) set(`${name}/${context}/${width}`, order.map(key => names[key]).join("|"));
  };
  const months = Object.keys(of.months.format.wide);
  // The second Adar of a leap year is behind the months of all years.
  widths("months", of.months, [...Array.from({ length: months.filter(isPlain).length }, (_, i) => i + 1), ...months.filter(key => key.endsWith("-yeartype-leap"))]);
  for (const [path, { leap }] of [["numeric", of.monthPatterns?.numeric.all ?? {}], ...["format", "stand-alone"].flatMap(context => Object.entries(of.monthPatterns?.[context] ?? {}).map(([width, all]) => [`${context}/${width}`, all]))]) if (leap) set(`leap/${path}`, leap);
  if (of.cyclicNameSets) set("cycle", Object.values(of.cyclicNameSets.years.format.abbreviated).join("|"));
  for (const [width, { _numbers }] of Object.entries(of.dateFormats)) if (/hani|hebr/.test(_numbers)) set(`numbers/${width}`, _numbers);
  widths("days", of.days, DAYS);
  for (const [[context, width, period], text] of leaves(of.dayPeriods)) if (!period.includes("-alt-")) set(`period/${context}/${width}/${period}`, text);
  for (const [name, key] of [["long", "eraNames"], ["short", "eraAbbr"], ["narrow", "eraNarrow"]]) for (const [era, text] of Object.entries(of.eras?.[key] ?? {})) if (!era.includes("-alt-")) set(`era/${name}/${era}`, text);
  for (const [name, table] of [["date", of.dateFormats], ["time", of.timeFormats], ["both", of.dateTimeFormats], ["at", of["dateTimeFormats-atTime"].standard]]) {
    for (const width of ["full", "long", "medium", "short"]) set(`${name}/${width}`, table[width]._value ?? table[width]);
  }
  for (const [[key], pattern] of leaves(of.dateTimeFormats.availableFormats)) if (isPlain(key)) set(`skeleton/${key}`, pattern);
  for (const [key, pattern] of Object.entries(of.dateTimeFormats.appendItems)) set(`append/${key}`, pattern);
  for (const [path, pattern] of leaves(of.dateTimeFormats.intervalFormats)) if (path.every(isPlain)) set(`interval/${path.join("/")}`, pattern);
};

// The calendars besides the Gregorian one. A name begins with the calendar's own only where its text is another than the one that a
// reader finds without: under `generic`, and then as the Gregorian calendar has it, but for the patterns of skeletons and of intervals.
const CALENDARS = {
  generic: ["dates"], buddhist: ["cal-buddhist"], chinese: ["cal-chinese", "chinese"], coptic: ["cal-coptic"], dangi: ["cal-dangi", "chinese"], ethiopic: ["cal-ethiopic"],
  "ethiopic-amete-alem": ["cal-ethiopic", "ethiopic"], hebrew: ["cal-hebrew"], indian: ["cal-indian"], islamic: ["cal-islamic"], japanese: ["cal-japanese"], persian: ["cal-persian"], roc: ["cal-roc"],
};
const calendars = (tag, all) => {
  const chain = name => {
    for (let of = tag; of; of = parent(of)) {
      const text = (of === tag ? all : said.get(of)).get(name);
      if (text !== undefined) return text;
    }
  };
  for (const [name, [part, like]] of Object.entries(CALENDARS)) {
    const wanted = new Map(), isOfMoon = like === "chinese";
    calendar(main(part, `ca-${name}`, tag).dates?.calendars[name], (key, text) => wanted.set(key, text));
    for (const [key, text] of wanted) {
      const [base] = key.split("/");
      // ICU has the names of the Korean calendar as those of the Chinese one.
      if (base === "at" || name === "dangi" && ["months", "leap", "cycle"].includes(base) || base === "time" && (isOfMoon ? timeless[name].includes(tag) : otherwise.includes(tag))) continue;
      const own = `${name}/${key}`;
      if ((chain(own) ?? (like ? chain(`${like}/${key}`) : undefined) ?? (name === "generic" || isOfMoon ? undefined : chain(`generic/${key}`)) ?? (["skeleton", "interval"].includes(base) ? undefined : chain(key))) !== text) all.set(own, text);
    }
    if (tag === "und" || !all.size) continue;
    const above = isOfMoon ? timeless[name].includes(tag) : name === "generic" && otherwise.includes(tag);
    for (const width of above ? ["full", "long", "medium", "short"] : []) {
      const key = `time/${width}`, find = (tag, name) => { for (let of = tag; of; of = parent(of)) if (said.get(of).has(name)) return said.get(of).get(name); };
      all.set(`${name}/${key}`, isOfMoon ? said.get("und").get(`iso8601/${key}`) : find(parent(tag), `generic/${key}`) ?? find(parent(tag), key));
    }
  }
};

/** The calendar of ISO 8601, which has no other names than the Gregorian one. */
const iso = set => {
  const bytes = readFileSync(join(directory, "cldr-root/root.xml"), "utf8");
  hash.update("cldr-root/root.xml\0").update(bytes);
  const [, of] = bytes.match(/<calendar type="iso8601">([^]*?)<\/calendar>/);
  for (const name of ["date", "time"]) {
    for (const [, width, pattern] of of.matchAll(new RegExp(`<${name}FormatLength type="(\\w+)">\\s*<${name}Format>\\s*<pattern>([^<]*)`, "g"))) set(`iso8601/${name}/${width}`, pattern);
  }
  for (const [, key, pattern] of of.matchAll(/<dateFormatItem id="(\w+)">([^<]*)/g)) set(`iso8601/skeleton/${key}`, pattern);
  for (const [, key, pattern] of of.matchAll(/<appendItem request="([\w-]+)">([^<]*)/g)) set(`iso8601/append/${key}`, pattern);
  for (const [, key, all] of of.matchAll(/<intervalFormatItem id="(\w+)">([^]*?)<\/intervalFormatItem>/g)) {
    for (const [, field, pattern] of all.matchAll(/<greatestDifference id="(\w+)">([^<]*)/g)) set(`iso8601/interval/${key}/${field}`, pattern);
  }
  set("iso8601/interval/intervalFormatFallback", of.match(/<intervalFormatFallback>([^<]*)/)[1]);
};

const fields = (of, set) => {
  for (const [[field, key, count], text] of leaves(of ?? {})) {
    if (count) set(`field/${field}/${key.slice(18)}/${count.slice(26)}`, text);
    else if (key.startsWith("relative-type-")) set(`field/${field}/${key.slice(14)}`, text);
    else if (key === "displayName") set(`field/${field}`, text);
  }
};

const zones = (of, set) => {
  if (!of) return;
  for (const [name, key] of [["gmt", "gmtFormat"], ["gmt/zero", "gmtZeroFormat"], ["hours", "hourFormat"], ["region", "regionFormat"]]) set(`zone/${name}`, of[key]);
  for (const [path, text] of leaves(of.metazone ?? {})) set(`zone/names/${path.join("/")}`, text);
  for (const [path, text] of leaves(of.zone ?? {})) if (!["exemplarCity", "_type"].some(name => path.at(-1).startsWith(name))) set(`zone/of/${path.join("/")}`, text);
};

const lists = (of, set) => {
  for (const [[key, place], text] of leaves(of ?? {})) set(`list/${key.slice(17)}/${place}`, text);
};

const everywhere = set => {
  for (const [name, of] of Object.entries(supplement("numberingSystems").numberingSystems)) if (of._digits) set(`digits/${name}`, of._digits);
  for (const [name, all] of Object.entries(has)) set(`has/${name}`, all.join("|"));
  for (const [name, of] of Object.entries(zonesOf)) set(`zone/at/${name}`, of);
  const { fractions } = supplement("currencyData").currencyData;
  for (const [code, of] of Object.entries(fractions)) set(`fraction/${code}`, of._digits);
  for (const [tag, likely] of Object.entries(supplement("likelySubtags").likelySubtags)) set(`likely/${tag}`, likely);
  for (const [kind, all] of Object.entries(supplement("aliases").metadata.alias)) {
    if (kind !== "zoneAlias") for (const [from, of] of Object.entries(all)) set(`alias/${kind.slice(0, -5)}/${from.toLowerCase()}`, of._replacement);
  }
  for (const [name, key] of [["plurals", "cardinal"], ["ordinals", "ordinal"]]) {
    for (const [tag, rules] of Object.entries(supplement(name)[`plurals-type-${key}`])) {
      const all = Object.entries(rules).map(([count, rule]) => [count.slice(17), rule.split("@")[0].trim()]);
      set(`${key}/${tag}`, all.filter(([, rule]) => rule).map(of => of.join(": ")).join("; "));
    }
  }
  for (const [tag, all] of Object.entries(supplement("pluralRanges").plurals)) {
    for (const [key, form] of Object.entries(all)) {
      const [, start, end] = key.match(/^pluralRange-start-(\w+)-end-(\w+)$/);
      set(`range/${tag}/${start}/${end}`, form);
    }
  }
  for (const [region, of] of Object.entries(supplement("timeData").timeData)) set(`hours/${region}`, `${of._preferred}|${of._allowed}`);
  for (const [key, all] of Object.entries(supplement("weekData").weekData)) {
    if (["minDays", "firstDay", "weekendStart", "weekendEnd"].includes(key)) for (const [region, day] of Object.entries(all)) if (!region.includes("-alt-")) set(`week/${key}/${region}`, day);
  }
  for (const [region, all] of regional) set(`zones/${region}`, all.join("|"));
  for (const [tag, all] of orders) set(`orders/${tag}`, all);
  for (const [script, { rtl }] of Object.entries(read("cldr-core/scriptMetadata.json").scriptMetadata)) if (rtl === "YES") set(`rtl/${script}`, "");
  for (const [region, all] of Object.entries(supplement("calendarPreferenceData").calendarPreferenceData)) set(`calendars/${region}`, all.join("|"));
  for (const [tag, rules] of Object.entries(supplement("dayPeriods").dayPeriodRuleSet)) {
    set(`periods/${tag}`, Object.entries(rules).map(([name, of]) => `${name} ${of._at ?? `${of._from}-${of._before}`}`).join("|"));
  }
  const zone = (of, path) => {
    // Those of the British Isles have in Chrome no name in winter.
    if (Array.isArray(of)) set(`metazones/${path.join("/")}`, of.filter(({ usesMetazone: { _mzone } }) => _mzone !== "GMT" || of.length === 1 || !/^Europe/.test(path.join("/"))).map(({ usesMetazone: { _mzone, _from, _to } }) => [_mzone, ...[_from, _to].map(time => (time ? Date.parse(`${time.replace(" ", "T")}Z`) / 1000 : ""))].join(",")).join("|"));
    else for (const [key, next] of Object.entries(of)) zone(next, [...path, key]);
  };
  set("eras/japanese", Object.values(supplement("calendarData").calendarData.japanese.eras).map(era => era._start).join("|"));
  zone(supplement("metaZones").metaZones.metazoneInfo.timezone, []);
  for (const file of ["calendar", "collation", "number", "segmentation", "variant", "measure", "timezone", "transform", "transform-destination"]) {
    const { u, t } = read(`cldr-bcp47/bcp47/${file}.json`).keyword;
    for (const [key, values] of Object.entries(u ?? t)) {
      for (const [value, of] of Object.entries(values)) {
        if (value.startsWith("_") || typeof of !== "object") continue;
        if (!of._preferred) for (const alias of of._alias?.split(" ") ?? []) set(`alias/${key}/${alias.toLowerCase()}`, value);
        else set(`alias/${key}/${value}`, of._preferred);
      }
    }
  }
  for (const [name, of] of canonical) {
    set(`zone/${name.toLowerCase()}`, of);
    if (name !== of) set(`zone/as/${name.toLowerCase()}`, name);
  }
};

const wanted = new Set([""]);
for (const tag of has.locales) for (let of = tag; of; of = parent(of)) wanted.add(of);
const depth = tag => (tag ? 1 + depth(parent(tag) ?? "") : 0);
const locales = [...wanted].sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)));
/** Whether a million has a word there, or a letter that is not everybody's. */
const saysMillion = tag => Object.values(main("numbers", "numbers", tag).numbers?.["decimalFormats-numberSystem-latn"]?.long.decimalFormat ?? {})
  .length && main("numbers", "numbers", tag).numbers["decimalFormats-numberSystem-latn"].long.decimalFormat["1000000-count-other"] !== "0M";
const english = [];
const said = new Map();
for (const tag of [...locales].sort((a, b) => depth(a) - depth(b))) {
  const all = new Map();
  const set = (name, text) => {
    if (typeof text !== "string") throw new Error(`${tag} ${name} is no text`);
    all.set(name, text);
  };
  if (tag === "") everywhere(set);
  else {
    if (tag === "und" || !numberless.includes(tag) || !saysMillion(tag)) numbers(main("numbers", "numbers", tag).numbers, set);
    if (tag === "und") arabic(set);
    else if (all.size) for (const [system, of] of Object.entries(signs[tag] ?? {})) for (const [name, text] of Object.entries(of)) if (text !== undefined) set(`symbol/${system}/${name}`, text);
    // Where Chrome leaves out a language's names of money or of units it has the English ones, or those of all where it has others of
    // its numbers.
    const others = numberless.includes(tag) && saysMillion(tag) ? "en" : "und";
    const own = (is, part, file) => main(part, file, is ? tag : others);
    const money = main("numbers", "currencies", tag).numbers?.currencies.USD ?? {};
    const isMoney = Object.entries(money).some(([name, text]) => name.startsWith("displayName") && dollars[tag]?.includes(text));
    const day = main("units", "units", tag).units?.long["duration-day"] ?? {};
    const isUnit = Object.entries(day).some(([name, text]) => name.startsWith("unitPattern-count-") && days[tag] === text.replace("{0}", "5"));
    // One of which no package says anything is as the one above it.
    const isIn = tag === "und" || dollars[tag] === undefined || !Object.keys(money).length;
    if (!isIn && !(isMoney && isUnit)) english.push(`${tag}${isMoney ? "" : " money"}${isUnit ? "" : " units"}`);
    currencies(own(isIn || isMoney, "numbers", "currencies").numbers?.currencies, set);
    units(own(isIn || isUnit, "units", "units").units, set);
    if (tag === "und" || !dateless.includes(tag)) {
      calendar(main("dates", "ca-gregorian", tag).dates?.calendars.gregorian, set);
      if (tag !== "und" && all.get("skeleton/Hv") === "HH'h' v" && !hours[tag]) set("skeleton/Hv", "HH v");
      for (const [i, half] of ["am", "pm"].entries()) if (tag !== "und" && all.size && halves[tag]?.[i]) set(`period/format/abbreviated/${half}`, halves[tag][i]);
      if (tag !== "und" && all.size && glue[tag]) for (const [i, width] of ["full", "long", "medium", "short"].entries()) set(`at/${width}`, glue[tag].gregory[i]);
      calendars(tag, all);
      if (tag === "und") iso(set);
      if (tag !== "und" && all.size && glue[tag]) {
        for (const [i, width] of ["full", "long", "medium", "short"].entries()) {
          for (const [name, calendar] of [["generic", "buddhist"], ["chinese", "chinese"], ["dangi", "dangi"], ["iso8601", "iso8601"]]) set(`${name}/at/${width}`, glue[tag][calendar][i]);
        }
      }
    }
    const isDated = tag === "und" || !dateless.includes(tag);
    if (isDated) fields(main("dates", "dateFields", tag).dates?.fields, set);
    const named = main("dates", "timeZoneNames", tag).dates?.timeZoneNames;
    const isNamed = tag === "und" || [undefined, tokyo[tag]].includes(named?.metazone?.Japan?.long.standard);
    zones(isNamed ? named : main("dates", "timeZoneNames", tokyo[tag] === "Japan Standard Time" ? "en" : "und").dates.timeZoneNames, set);
    lists(main("misc", "listPatterns", tag).listPatterns, set);
    for (const [name, text] of Object.entries(displayed[tag] ?? {})) set(`name/${name}`, text);
  }
  said.set(tag, all);
}

console.log("without numbers:", locales.filter(tag => numberless.includes(tag) && saysMillion(tag)).join(" "), "without dates:", locales.filter(tag => dateless.includes(tag)).join(" "));
console.log("with English names:", english.filter(of => has.locales.includes(of.split(" ")[0])).join(", "));
const version = `CLDR ${read("cldr-core/package.json").version}, SHA-256 ${hash.digest("hex")}`;
said.get("").set("version", version);

// A text, or a name, by its number, each once.
const parts = [];
const texts = new Map();
let length = 0;
const starts = [];
const number = text => {
  let at = texts.get(text);
  if (at === undefined) {
    texts.set(text, at = texts.size);
    const bytes = Buffer.from(text);
    starts.push(length);
    parts.push(bytes);
    length += bytes.length;
  }
  return at;
};
const byBytes = (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b));
const names = [...new Set([...said.values()].flatMap(all => [...all.keys()]))].sort(byBytes);
const place = new Map(names.map((name, i) => [name, i]));
if (names.length > 65535) throw new Error("more names than 16 bits count");
const rows = [], keys = [], values = [];
for (const [i, tag] of locales.entries()) {
  const above = said.get(parent(tag) ?? "und");
  // The names of zones, and what Chrome names, that the one above has and it has not are said to be none.
  const isSaid = begin => [...said.get(tag).keys()].some(name => name.startsWith("name/") === (begin === "name/"));
  if (above) for (const begin of ["zone/names/", "zone/of/", "name/"].filter(isSaid)) {
    for (const name of above.keys()) if (name.startsWith(begin) && !said.get(tag).has(name)) said.get(tag).set(name, "");
  }
  const own = [...said.get(tag)].filter(([name, text]) => tag === "" || tag === "und" || above.get(name) !== text);
  own.sort((a, b) => place.get(a[0]) - place.get(b[0]));
  const up = tag === "" || tag === "und" ? 0xffff : locales.indexOf(parent(tag));
  rows.push([number(tag), up, has.locales.includes(tag) ? 1 : 0, keys.length]);
  for (const [name, text] of own) (keys.push(place.get(name)), values.push(number(text)));
}
const nameTexts = names.map(number);
starts.push(length);
const u32 = all => Buffer.from(Uint32Array.from(all).buffer);
const u16 = all => Buffer.concat([Buffer.from(Uint16Array.from(all).buffer), Buffer.alloc(all.length % 2 * 2)]);
const whole = Buffer.concat([
  u32([texts.size, names.length, rows.length, keys.length]),
  u32(starts), u32(nameTexts), u32(rows.flatMap(([tag, up, flag, start]) => [tag, up | flag << 16, start])),
  u16(keys), u32(values), ...parts,
]);
writeFileSync(fileURLToPath(new URL("src/data.bin", import.meta.url)), whole);
console.log(`${version}\n${rows.length} locales, ${names.length} names, ${keys.length} texts, ${texts.size} of them different, ${whole.length} bytes`);
