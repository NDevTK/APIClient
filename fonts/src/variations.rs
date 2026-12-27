//! Where in its design space a variable font is taken, and what its tables change there: OpenType 1.9.1 "OpenType Font Variations
//! Common Table Formats", with `fvar`, `avar` and `gvar`. Rounded as in FreeType, and skrifa 0.49 after it.

use crate::fixed::{self, ONE, times, times_over};
use crate::table::{Bytes, Tables};

/// A place on each axis, from -1 to 1 with 14 bits behind the point; empty at the default place.
pub type Coords = [i16];

/// The place of the given values, of which the last of a tag counts, on a font's axes.
pub fn place(tables: &Tables, given: &[([u8; 4], f32)]) -> Vec<i16> {
    let axes = axes(tables);
    let mut all = Vec::new();
    for axis in &axes {
        let value = given.iter().rev().find(|(tag, _)| *tag == axis.tag);
        let value = value.map_or(axis.default, |(_, value)| {
            let half = if value.is_sign_negative() { -0.5 } else { 0.5 };
            (f64::from(*value) * f64::from(ONE) + half) as i32
        });
        all.push(axis.normal(value));
    }
    bend(tables.get(b"avar"), &mut all);
    let all: Vec<i16> = all.into_iter().map(short).collect();
    match all.iter().all(|v| *v == 0) {
        true => Vec::new(),
        false => all,
    }
}

/// Where on the axis of a tag these values are, if it has one.
pub fn value(tables: &Tables, given: &[([u8; 4], f32)], tag: [u8; 4]) -> Option<f32> {
    let axis = axes(tables).into_iter().find(|axis| axis.tag == tag)?;
    let of = |v: i32| v as f32 / ONE as f32;
    let given = given.iter().rev().find(|(own, _)| *own == tag);
    let most = axis.most.max(axis.least);
    Some(given.map_or(of(axis.default), |(_, v)| {
        v.max(of(axis.least)).min(of(most))
    }))
}

/// `fvar` "InstanceRecord": the values of the one of this number, from 1 on.
pub fn named(tables: &Tables, number: u32) -> Option<Vec<([u8; 4], f32)>> {
    let fvar = tables.get(b"fvar");
    let of = |at| fvar.u16(at).map(usize::from);
    let (from, axis, instances, size) = (of(4)?, of(10)?, of(12)?, of(14)?);
    let axes = axes(tables);
    let number = usize::try_from(number).ok()?.checked_sub(1)?;
    (number < instances).then_some(())?;
    let at = from + axes.len() * axis + number * size + 4;
    let value = |(i, axis): (usize, &Axis)| {
        let value = fvar.u32(at + 4 * i)?.cast_signed();
        Some((axis.tag, value as f32 / ONE as f32))
    };
    axes.iter().enumerate().map(value).collect()
}

pub fn has(tables: &Tables, tag: [u8; 4]) -> bool {
    axes(tables).iter().any(|axis| axis.tag == tag)
}

fn short(v: i32) -> i16 {
    (v.wrapping_add(2) >> 2) as i16
}

/// One axis of `fvar`.
struct Axis {
    tag: [u8; 4],
    least: i32,
    default: i32,
    most: i32,
}

fn axes(tables: &Tables) -> Vec<Axis> {
    let fvar = tables.get(b"fvar");
    let read = |i: usize| {
        let at = usize::from(fvar.u16(4)?) + i * usize::from(fvar.u16(10)?);
        let number = |at| fvar.u32(at).map(u32::cast_signed);
        Some(Axis {
            tag: *fvar.0.get(at..)?.first_chunk()?,
            least: number(at + 4)?,
            default: number(at + 8)?,
            most: number(at + 12)?,
        })
    };
    let count = usize::from(fvar.u16(8).unwrap_or(0));
    (0..count).map_while(read).collect()
}

impl Axis {
    /// `fvar` "Coordinate scales and normalization".
    fn normal(&self, value: i32) -> i32 {
        let most = self.most.max(self.least);
        let value = value.clamp(self.least, most);
        let part = |of: i32, whole: i32| fixed::over(of, whole);
        let v = match value.cmp(&self.default) {
            std::cmp::Ordering::Less => {
                let whole = self.default.saturating_sub(self.least);
                -part(self.default.saturating_sub(value), whole)
            }
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => {
                let whole = most.saturating_sub(self.default);
                part(value.saturating_sub(self.default), whole)
            }
        };
        v.clamp(-ONE, ONE)
    }
}

/// `avar`: the segment maps of the axes, and in its second version the changes of a variation store.
fn bend(avar: Bytes<'_>, all: &mut [i32]) {
    let Some(version) = avar.u32(0) else {
        return;
    };
    let count = usize::from(avar.u16(6).unwrap_or(0));
    let mut at = 8;
    for v in all.iter_mut().take(count) {
        let Some(pairs) = avar.u16(at).map(usize::from) else {
            return;
        };
        let pair = |i: usize| {
            let read = |at| avar.i16(at).map(|v| i32::from(v) << 2);
            Some((read(at + 2 + 4 * i)?, read(at + 4 + 4 * i)?))
        };
        let Some(map) = (0..pairs).map(pair).collect::<Option<Vec<_>>>() else {
            return;
        };
        *v = mapped(&map, *v);
        at += 2 + 4 * pairs;
    }
    if version < 0x20000 {
        return;
    }
    let (map, store) = (avar.at_u32(at), avar.at_u32(at + 4));
    let Some(store) = store else {
        return;
    };
    let coords: Vec<i16> = all.iter().copied().map(short).collect();
    for (i, v) in (0..).zip(all) {
        let index = match map {
            Some(map) => row_of(map, i),
            None => Some((0, i as u16)),
        };
        let change = index.and_then(|index| change(store, index, &coords));
        let Some(change) = change else {
            continue;
        };
        // The store counts in the coordinate's own unit, which is four of these.
        let change = (change as f64 / 16384.0).round() as i32;
        *v = v.wrapping_add(change).clamp(-ONE, ONE);
    }
}

/// `avar` "Processing": the value between the two it stands between, with HarfBuzz's care for maps that do not hold together.
fn mapped(map: &[(i32, i32)], v: i32) -> i32 {
    let shifted = |(from, to): (i32, i32)| v - from + to;
    let mut map = match map {
        [] => return v,
        [one] => return shifted(*one),
        map => map,
    };
    // Some fonts have an end twice.
    if map[0] == (-ONE, -ONE) && map[1].0 == -ONE {
        map = &map[1..];
    }
    if let [.., before, (ONE, ONE)] = map
        && before.0 == ONE
    {
        map = &map[..map.len() - 1];
    }
    if let Some(first) = map.iter().position(|pair| pair.0 == v) {
        let same = map[first..].iter().take_while(|pair| pair.0 == v).count();
        let last = map[first + same - 1].1;
        let first = map[first].1;
        return match same {
            1 => first,
            3 => map[map.iter().position(|pair| pair.0 == v).expect("just found") + 1].1,
            _ if v < 0 => last,
            _ if v > 0 => first,
            _ if first.abs() < last.abs() => first,
            _ => last,
        };
    }
    match map.iter().position(|pair| v < pair.0) {
        Some(0) => shifted(map[0]),
        None => shifted(*map.last().expect("it has some")),
        Some(i) => {
            let ((from, to), (next, end)) = (map[i - 1], map[i]);
            to + times_over(end - to, v - from, next - from)
        }
    }
}

/// "DeltaSetIndexMap table": the outer and the inner index of an item.
fn row_of(map: Bytes<'_>, item: u32) -> Option<(u16, u16)> {
    let (format, entry) = (map.u8(0)?, map.u8(1)?);
    let (count, start) = match format {
        0 => (u32::from(map.u16(2)?), 4),
        _ => (map.u32(2)?, 6),
    };
    let item = item.min(count.checked_sub(1)?);
    let size = usize::from(entry >> 4 & 3) + 1;
    let at = start + item as usize * size;
    let bytes = map.0.get(at..at + size)?;
    let whole = bytes
        .iter()
        .fold(0_u32, |v, byte| v << 8 | u32::from(*byte));
    let inner = u32::from(entry & 15) + 1;
    Some(((whole >> inner) as u16, (whole & ((1 << inner) - 1)) as u16))
}

/// "ItemVariationStore table": what an item changes by at the place, with 16 bits behind the point.
pub fn change(store: Bytes<'_>, (outer, inner): (u16, u16), coords: &Coords) -> Option<i64> {
    if coords.is_empty() || (outer, inner) == (0xFFFF, 0xFFFF) || outer >= store.u16(6)? {
        return Some(0);
    }
    let regions = store.at_u32(2)?;
    let data = store.at_u32(8 + 4 * usize::from(outer))?;
    let (words, count) = (data.u16(2)?, usize::from(data.u16(4)?));
    let (long, words) = (words & 0x8000 != 0, usize::from(words & 0x7FFF));
    let (wide, narrow) = if long { (4, 2) } else { (2, 1) };
    let row = words * wide + count.saturating_sub(words) * narrow;
    let mut at = 6 + 2 * count + usize::from(inner) * row;
    let mut sum = 0_i64;
    for i in 0..count {
        let size = if i < words { wide } else { narrow };
        let value = match size {
            4 => data.u32(at).map(u32::cast_signed),
            2 => data.i16(at).map(i32::from),
            _ => data.u8(at).map(|v| i32::from(v.cast_signed())),
        };
        // A row that the bytes end in changes by what is there.
        let Some(value) = value else {
            break;
        };
        at += size;
        let region = usize::from(data.u16(6 + 2 * i)?);
        (region < usize::from(regions.u16(2)?)).then_some(())?;
        if value != 0 {
            sum += i64::from(value) * i64::from(weight(regions, region, coords)?);
        }
    }
    Some(sum)
}

/// What each region of a list of the store counts for at the place.
pub fn weights(store: Bytes<'_>, list: u16, coords: &Coords) -> Option<Vec<i32>> {
    (list < store.u16(6)?).then_some(())?;
    let (regions, data) = (store.at_u32(2)?, store.at_u32(8 + 4 * usize::from(list))?);
    let region = |i: usize| {
        let region = usize::from(data.u16(6 + 2 * i)?);
        (region < usize::from(regions.u16(2)?)).then_some(())?;
        weight(regions, region, coords)
    };
    (0..usize::from(data.u16(4)?)).map(region).collect()
}

/// "Algorithm for interpolation of instance values" for a region of the store.
fn weight(regions: Bytes<'_>, region: usize, coords: &Coords) -> Option<i32> {
    let axes = usize::from(regions.u16(0)?);
    let mut weight = ONE;
    for i in 0..axes {
        let at = 4 + 6 * (region * axes + i);
        let [start, peak, end] = [at, at + 2, at + 4].map(|at| regions.i16(at));
        let ends = Some((start?, end?));
        let v = coords.get(i).copied().unwrap_or(0);
        match part(peak?, ends, v, weight) {
            Some(part) => weight = part,
            // Of a region's own ends the peak may be one, and the place is then the peak.
            None => return Some(0),
        }
    }
    Some(weight)
}

/// The weight times what an axis has of it, none where the place is out of the range. Without ends the range is from the default
/// place to the peak.
fn part(peak: i16, ends: Option<(i16, i16)>, v: i16, weight: i32) -> Option<i32> {
    if peak == 0 || v == peak {
        return Some(weight);
    }
    let (start, end) = ends.unwrap_or((peak.min(0), peak.max(0)));
    if start > peak || peak > end || start < 0 && end > 0 {
        return Some(weight);
    }
    if v <= start || v >= end {
        return None;
    }
    let [v, start, peak, end] = [v, start, peak, end].map(|v| i32::from(v) << 2);
    Some(match v < peak {
        true => times_over(weight, v - start, peak - start),
        false => times_over(weight, end - v, end - peak),
    })
}

/// `gvar` of a font, at a place that is not the default one.
pub struct Glyphs<'a> {
    table: Bytes<'a>,
    coords: &'a Coords,
}

/// The changes of one tuple.
struct Tuple<'a> {
    weight: i32,
    /// None where it has one for every point.
    points: Option<Vec<u16>>,
    changes: Packed<'a>,
}

/// "Packed deltas", read once.
#[derive(Clone)]
struct Packed<'a> {
    bytes: Bytes<'a>,
    at: usize,
}

impl Packed<'_> {
    /// Gives each of the next `count` changes to `each` with its number.
    fn read(&mut self, count: usize, mut each: impl FnMut(usize, i32) -> Option<()>) -> Option<()> {
        let mut i = 0;
        while i < count {
            let control = self.bytes.u8(self.at)?;
            self.at += 1;
            for _ in 0..=control & 0x3F {
                let (value, size) = match control >> 6 {
                    0 => (i32::from(self.bytes.u8(self.at)?.cast_signed()), 1),
                    1 => (i32::from(self.bytes.i16(self.at)?), 2),
                    2 => (0, 0),
                    _ => (self.bytes.u32(self.at)?.cast_signed(), 4),
                };
                self.at += size;
                each(i, value)?;
                i += 1;
            }
        }
        Some(())
    }
}

/// "Packed point numbers", none for all, and what stands behind them.
fn points(bytes: Bytes<'_>) -> (Option<Vec<u16>>, Bytes<'_>) {
    let first = bytes.u8(0).unwrap_or(0);
    let (count, mut at) = match first {
        0..=127 => (usize::from(first), 1),
        _ => (usize::from(bytes.u16(0).unwrap_or(0) & 0x7FFF), 2),
    };
    let (mut all, mut seen, mut last) = (Vec::new(), 0, Some(0_u16));
    while seen < count {
        let Some(control) = bytes.u8(at) else {
            break;
        };
        at += 1;
        let size = 1 + usize::from(control >> 7);
        for _ in 0..=control & 0x7F {
            let step = match size {
                1 => bytes.u8(at).map(u16::from),
                _ => bytes.u16(at),
            };
            at += size;
            seen += 1;
            last = last
                .zip(step)
                .and_then(|(last, step)| last.checked_add(step));
            if let Some(last) = last.filter(|_| seen <= count) {
                all.push(last);
            }
        }
    }
    let behind = bytes.from(at).unwrap_or_default();
    ((count > 0).then_some(all), behind)
}

impl<'a> Glyphs<'a> {
    /// None where the font has no `gvar`, or is taken at its default place.
    pub fn new(tables: &'a Tables, coords: &'a Coords) -> Option<Glyphs<'a>> {
        let table = tables.get(b"gvar");
        (!coords.is_empty() && table.0.len() >= 20).then_some(Glyphs { table, coords })
    }

    /// "GlyphVariationData table" of a glyph, none where nothing of it changes.
    fn data(&self, glyph: u16) -> Option<Bytes<'a>> {
        let at = |i: usize| match self.table.u16(14)? & 1 {
            0 => self.table.u16(20 + 2 * i).map(|at| 2 * usize::from(at)),
            _ => self.table.u32(20 + 4 * i).map(|at| at as usize),
        };
        (glyph < self.table.u16(12)?).then_some(())?;
        let start = self.table.u32(16)? as usize;
        let (from, to) = (at(glyph.into())?, at(usize::from(glyph) + 1)?);
        let bytes = self
            .table
            .0
            .get(start.checked_add(from)?..start.checked_add(to)?)?;
        (!bytes.is_empty()).then_some(Bytes(bytes))
    }

    /// The tuples that count at the place.
    fn tuples(&self, glyph: u16) -> Option<Vec<Tuple<'a>>> {
        let data = self.data(glyph)?;
        let axes = usize::from(self.table.u16(4)?);
        let shared = self.table.at_u32(8).unwrap_or_default();
        let count = data.u16(0)?;
        let mut serial = data.from(usize::from(data.u16(2)?))?;
        let shared_points = match count & 0x8000 {
            0 => None,
            _ => {
                let (all, behind) = points(serial);
                serial = behind;
                all
            }
        };
        let mut all = Vec::new();
        let mut at = 4;
        for _ in 0..count & 0xFFF {
            let (Some(size), Some(index)) = (data.u16(at), data.u16(at + 2)) else {
                break;
            };
            at += 4;
            let mut take = || {
                let tuple = data.from(at);
                at += 2 * axes;
                tuple
            };
            let peak = match index & 0x8000 {
                0 => shared.from(2 * axes * usize::from(index & 0xFFF)),
                _ => take(),
            };
            let ends = (index & 0x4000 != 0).then(|| take().zip(take()));
            let own = Bytes(&serial.0[..usize::from(size).min(serial.0.len())]);
            serial = serial.from(size.into()).unwrap_or_default();
            let Some(weight) = self.weight(axes, peak, ends) else {
                continue;
            };
            let (points, bytes) = match index & 0x2000 {
                0 => (shared_points.clone(), own),
                _ => points(own),
            };
            let changes = Packed { bytes, at: 0 };
            all.push(Tuple {
                weight,
                points,
                changes,
            });
        }
        Some(all)
    }

    /// What of a tuple counts at the place, none for nothing.
    fn weight(
        &self,
        axes: usize,
        peak: Option<Bytes<'_>>,
        ends: Option<Option<(Bytes<'_>, Bytes<'_>)>>,
    ) -> Option<i32> {
        let mut weight = ONE;
        for i in 0..axes {
            let ends = match ends {
                Some(ends) => {
                    let (start, end) = ends?;
                    Some((start.i16(2 * i)?, end.i16(2 * i)?))
                }
                None => None,
            };
            let v = self.coords.get(i).copied().unwrap_or(0);
            let peak = peak?.i16(2 * i)?;
            if peak != 0 && v == 0 {
                return None;
            }
            weight = part(peak, ends, v, weight)?;
        }
        (weight != 0).then_some(weight)
    }

    /// What the parts of a composite glyph move by, and behind them the four phantom points: OpenType 1.9.1 `gvar` "Point numbers and
    /// processing for composite glyphs".
    pub fn of_parts(&self, glyph: u16, count: usize) -> Option<Vec<[i32; 2]>> {
        let mut sums = vec![[0; 2]; count + 4];
        for mut tuple in self.tuples(glyph).unwrap_or_default() {
            tuple.add(&mut sums, |_| {})?;
        }
        Some(sums)
    }

    /// What the points of a simple glyph move by, the four phantom points among them. A contour's points that a tuple does not name
    /// go with those it does.
    pub fn of_points(
        &self,
        glyph: u16,
        points: &[[i32; 2]],
        ends: &[usize],
    ) -> Option<Vec<[i32; 2]>> {
        let mut sums = vec![[0; 2]; points.len()];
        for mut tuple in self.tuples(glyph).unwrap_or_default() {
            if tuple.points.is_none() {
                tuple.add(&mut sums, |_| {})?;
                continue;
            }
            let mut moved: Vec<_> = points.iter().map(|p| p.map(fixed::of)).collect();
            let mut named = vec![false; points.len()];
            tuple.add(&mut moved, |i| named[i] = true)?;
            let mut start = 0;
            for end in ends.iter().map(|end| end + 1) {
                if end > start {
                    let range = start..end;
                    let of = points.get(range.clone())?;
                    infer(of, named.get(range.clone())?, &mut moved[range]);
                    start = end;
                }
            }
            for ((sum, moved), point) in sums.iter_mut().zip(&moved).zip(points) {
                for i in 0..2 {
                    let own = moved[i].wrapping_sub(fixed::of(point[i]));
                    sum[i] = sum[i].wrapping_add(own);
                }
            }
        }
        Some(sums)
    }
}

impl Tuple<'_> {
    /// Adds the changes to what is there, and tells which are.
    fn add(&mut self, to: &mut [[i32; 2]], mut named: impl FnMut(usize)) -> Option<()> {
        let count = self.points.as_ref().map_or(to.len(), Vec::len);
        for axis in 0..2 {
            let (weight, points) = (self.weight, &self.points);
            self.changes.read(count, |i, value| {
                let at = match points {
                    Some(points) => points.get(i).map_or(usize::MAX, |at| (*at).into()),
                    None => i,
                };
                match to.get_mut(at) {
                    Some(point) => {
                        let value = match weight {
                            ONE => fixed::of(value),
                            _ => times(fixed::of(value), weight),
                        };
                        point[axis] = point[axis].wrapping_add(value);
                        named(at);
                    }
                    None if points.is_none() => return None,
                    None => {}
                }
                Some(())
            })?;
        }
        Some(())
    }
}

/// `gvar` "Inferred deltas for un-referenced point numbers", of one contour.
fn infer(points: &[[i32; 2]], named: &[bool], moved: &mut [[i32; 2]]) {
    let all: Vec<usize> = (0..named.len()).filter(|i| named[*i]).collect();
    let (Some(&first), Some(&last)) = (all.first(), all.last()) else {
        return;
    };
    if first == last {
        for axis in 0..2 {
            let by = moved[first][axis].wrapping_sub(fixed::of(points[first][axis]));
            for (i, point) in moved.iter_mut().enumerate() {
                if i != first {
                    point[axis] = point[axis].wrapping_add(by);
                }
            }
        }
        return;
    }
    let mut between = |range: std::ops::Range<usize>, a: usize, b: usize| {
        for axis in 0..2 {
            let (low, high) = match points[a][axis] > points[b][axis] {
                true => (b, a),
                false => (a, b),
            };
            let from = [low, high].map(|i| fixed::of(points[i][axis]));
            let to = [low, high].map(|i| moved[i][axis]);
            if from[0] == from[1] && to[0] != to[1] {
                continue;
            }
            let by = [0, 1].map(|i| to[i].wrapping_sub(from[i]));
            let scale = match from[0] == from[1] {
                true => 0,
                false => fixed::over(to[1].wrapping_sub(to[0]), from[1].wrapping_sub(from[0])),
            };
            for i in range.clone() {
                let v = fixed::of(points[i][axis]);
                moved[i][axis] = if v <= from[0] {
                    v.wrapping_add(by[0])
                } else if v >= from[1] {
                    v.wrapping_add(by[1])
                } else {
                    to[0].wrapping_add(times(v.wrapping_sub(from[0]), scale))
                };
            }
        }
    };
    for pair in all.windows(2) {
        between(pair[0] + 1..pair[1], pair[0], pair[1]);
    }
    between(last + 1..points.len(), last, first);
    between(0..first, last, first);
}

/// `MVAR`: what one of a font's measures changes by at the place, in font units.
pub fn measure(tables: &Tables, tag: &[u8; 4], coords: &Coords) -> f32 {
    let mvar = tables.get(b"MVAR");
    let change = || {
        let size = usize::from(mvar.u16(6)?);
        let mut rows = (0..usize::from(mvar.u16(8)?)).map(|i| 12 + i * size);
        let at = rows.find(|at| mvar.0.get(*at..*at + 4).is_some_and(|own| own == tag))?;
        change(
            mvar.at_u16(10)?,
            (mvar.u16(at + 4)?, mvar.u16(at + 6)?),
            coords,
        )
    };
    (change().unwrap_or(0) as f64 / 65536.0) as f32
}

/// `HVAR`: what the width of a glyph changes by at the place, in whole font units. None where the font does not have the table.
pub fn width(tables: &Tables, glyph: u16, coords: &Coords) -> Option<i32> {
    let hvar = tables.get(b"HVAR");
    let store = hvar.at_u32(4)?;
    let row = match hvar.at_u32(8) {
        Some(map) => row_of(map, glyph.into()),
        None => Some((0, glyph)),
    };
    let change = row.and_then(|row| change(store, row, coords));
    Some(((change.unwrap_or(0) + 0x8000) >> 16) as i32)
}
