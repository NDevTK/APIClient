//! What a request's body of Protocol Buffers is made of, read from its bytes alone (protobuf.dev, "Encoding"), and gRPC's length-prefixed
//! messages with it (the gRPC repository's PROTOCOL-HTTP2.md "Length-Prefixed-Message" and PROTOCOL-WEB.md). The bytes say numbers of fields
//! and no names, and of bytes with a length not whether they are a text, a message or neither: that is a reading, except where something in them
//! is unknown and the lengths before it say what it stands in. Each byte is accounted for, so what is written again from what is read is the
//! same, or nothing is read. Nothing here recurses, since the page chooses how deep its messages nest.

use crate::record::{Body, Field, Form, Kept, Kind, Run, Runs, Tag, Wire, Wired};
use crate::structure::{Bit, Made};
use std::ops::Range;

/// How the bytes of a body of this type are to be read.
pub(crate) fn form_of(kind: &str) -> Option<Form> {
    let essence = kind.split(';').next().unwrap_or_default();
    let essence = essence.trim().to_ascii_lowercase();
    let (_, sub) = essence.split_once('/')?;
    let (of, suffix) = sub.split_once('+').unwrap_or((sub, "proto"));
    Some(match (of, suffix) {
        ("grpc-web-text", "proto") => Form::GrpcText,
        ("grpc" | "grpc-web" | "connect", "proto") if sub != "connect" => Form::Grpc,
        (
            "protobuf"
            | "x-protobuf"
            | "x-google-protobuf"
            | "vnd.google.protobuf"
            | "proto"
            | "x-proto",
            "proto",
        )
        | (_, "protobuf") => Form::Protobuf,
        _ if sub.ends_with("+proto") => Form::Protobuf,
        _ => return None,
    })
}

/// A byte that the path has and the run that it is of, or where a run stands that has none.
#[derive(Clone, Copy)]
struct Unit {
    byte: Option<u8>,
    run: usize,
}

/// The body of this type, whose units are its bytes, or none where they are not what the type says. `texts`: those that the path has where a
/// run says that nobody has one, by the places of the runs. They say what the lengths before them are about, and nothing else is said of them.
pub(crate) fn read(kind: &str, runs: &Runs, texts: &[Option<String>]) -> Option<Body> {
    let form = form_of(kind)?;
    let mut units = Vec::new();
    for (i, run) in runs.iter().enumerate() {
        let had = texts.get(i).and_then(Option::as_deref);
        let text = run.text.as_deref().or(had).unwrap_or_default();
        if text.is_empty() && !run.from.is_empty() {
            units.push(Unit { byte: None, run: i });
        }
        for c in text.chars() {
            let byte = Some(u8::try_from(c).ok()?);
            units.push(Unit { byte, run: i });
        }
    }
    if form == Form::GrpcText {
        units = of_base64(&units)?;
    }
    let units = &units;
    let reader = Reader { units, runs };
    let mut fields = match form {
        Form::Protobuf => reader.message()?,
        Form::Grpc | Form::GrpcText => reader.frames()?,
    };
    name(&mut fields);
    let kind = kind.to_owned();
    Some(Body::Wire { kind, form, fields })
}

/// RFC 4648 §4 "Base 64 Encoding". A byte is of the run that its first bits are of.
fn of_base64(units: &[Unit]) -> Option<Vec<Unit>> {
    let mut out = Vec::new();
    let mut four: Vec<(u8, usize)> = Vec::new();
    let mut is_over = false;
    for unit in units {
        let Some(c) = unit.byte else {
            // What nobody has stands between whole groups or it stands nowhere.
            four.is_empty().then(|| out.push(*unit))?;
            continue;
        };
        if is_over {
            // Only the last group may be filled up: what is written again is filled up once.
            return None;
        }
        four.push((c, unit.run));
        if four.len() < 4 {
            continue;
        }
        let ends = four.iter().rev().take_while(|(c, _)| *c == b'=').count();
        let value = |c: u8| match c {
            b'A'..=b'Z' => Some(u32::from(c) - 65),
            b'a'..=b'z' => Some(u32::from(c) - 71),
            b'0'..=b'9' => Some(u32::from(c) + 4),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        };
        let own = &four[..4 - ends];
        let bits = own
            .iter()
            .try_fold(0, |all, (c, _)| Some(all << 6 | value(*c)?))?;
        let bits = bits << (6 * ends);
        if ends > 2 || bits & ((1 << (ends * 8)) - 1) != 0 {
            return None;
        }
        for (i, (_, run)) in four.iter().enumerate().take(3 - ends) {
            let byte = Some((bits >> (16 - 8 * i)) as u8);
            out.push(Unit { byte, run: *run });
        }
        is_over = ends > 0;
        four.clear();
    }
    four.is_empty().then_some(out)
}

/// The text that the bytes are in UTF-8.
pub(crate) fn decoded(bits: &[Bit]) -> Option<Vec<Bit>> {
    let mut out = Vec::with_capacity(bits.len());
    let mut at = 0;
    while let Some(bit) = bits.get(at) {
        let Bit::Is(c, run) = *bit else {
            out.push(*bit);
            at += 1;
            continue;
        };
        let first = u8::try_from(c).ok()?;
        let len = match first {
            0..0x80 => 1,
            0xC0..0xE0 => 2,
            0xE0..0xF0 => 3,
            _ => 4,
        };
        let bytes: Option<Vec<u8>> = bits
            .get(at..at + len)?
            .iter()
            .map(|bit| u8::try_from(bit.is()?).ok())
            .collect();
        let c = str::from_utf8(&bytes?).ok()?.chars().next()?;
        out.push(Bit::Is(c, run));
        at += len;
    }
    Some(out)
}

struct Reader<'r> {
    units: &'r [Unit],
    runs: &'r Runs,
}

/// What stands behind a tag.
enum Behind {
    Number(u64, Range<usize>),
    /// Bytes of a length that the wire type or the bytes before them say.
    Bytes(Range<usize>),
    Begins,
    Ends,
}

/// A message that is read.
struct Open {
    /// Where its bytes end, or for a group those of the message that it is in.
    to: usize,
    is_group: bool,
    field: usize,
}

impl Reader<'_> {
    /// Whether it is a unit of a text from outside.
    fn is_text(&self, unit: &Unit) -> bool {
        let from = &self.runs[unit.run].from;
        unit.byte.is_none() || from.iter().any(|of| of.kept != Kept::Made)
    }

    /// A byte that says something of the structure, which the units of a text from outside do not.
    fn byte(&self, at: &mut usize, to: usize) -> Option<u8> {
        let unit = self.units[..to].get(*at).filter(|of| !self.is_text(of))?;
        *at += 1;
        unit.byte
    }

    /// "Base 128 Varints", in as few bytes as it takes.
    fn varint(&self, at: &mut usize, to: usize) -> Option<u64> {
        let mut all = 0;
        for i in 0..10 {
            let byte = self.byte(at, to)?;
            let part = u64::from(byte & 0x7F);
            if i == 9 && byte > 1 || i > 0 && byte == 0 {
                return None;
            }
            all |= part << (7 * i);
            if byte < 0x80 {
                return Some(all);
            }
        }
        None
    }

    /// So many bytes, with what may stand between them and behind the last.
    fn bytes(&self, at: &mut usize, to: usize, count: u64) -> Option<Range<usize>> {
        let from = *at;
        let mut left = count;
        while let Some(unit) = self.units[..to].get(*at) {
            if unit.byte.is_some() {
                if left == 0 {
                    break;
                }
                left -= 1;
            }
            *at += 1;
        }
        (left == 0).then_some(from..*at)
    }

    /// The next field: "Message Structure".
    fn field(&self, at: &mut usize, to: usize) -> Option<(u32, Wire, Behind)> {
        let tag = u32::try_from(self.varint(at, to)?).ok()?;
        let number = tag >> 3;
        if number == 0 {
            return None;
        }
        let (wire, behind) = match tag & 7 {
            0 => {
                let from = *at;
                let value = self.varint(at, to)?;
                (Wire::Varint, Behind::Number(value, from..*at))
            }
            1 => (Wire::I64, Behind::Bytes(self.bytes(at, to, 8)?)),
            2 => {
                let len = self.varint(at, to)?;
                (Wire::Len, Behind::Bytes(self.bytes(at, to, len)?))
            }
            3 => (Wire::Group, Behind::Begins),
            4 => (Wire::Group, Behind::Ends),
            5 => (Wire::I32, Behind::Bytes(self.bytes(at, to, 4)?)),
            _ => return None,
        };
        Some((number, wire, behind))
    }

    /// Whether the bytes are a message, all of them.
    fn holds(&self, of: &Range<usize>) -> bool {
        let (mut at, mut groups) = (of.start, Vec::new());
        while at < of.end {
            let Some((number, _, behind)) = self.field(&mut at, of.end) else {
                return false;
            };
            match behind {
                Behind::Begins => groups.push(number),
                Behind::Ends if groups.pop() != Some(number) => return false,
                _ => {}
            }
        }
        groups.is_empty()
    }

    /// The bytes as units of runs, where one that nobody has is one place.
    fn bits(&self, of: Range<usize>) -> Vec<Bit> {
        let bit = |unit: &Unit| match (unit.byte, &self.runs[unit.run].text) {
            (Some(byte), Some(_)) => Bit::Is(char::from(byte), unit.run),
            _ => Bit::Hole(unit.run),
        };
        let mut all: Vec<Bit> = self.units[of].iter().map(bit).collect();
        all.dedup_by(|a, b| matches!((a, b), (Bit::Hole(a), Bit::Hole(b)) if a == b));
        all
    }

    fn made(&self, bits: &[Bit]) -> Runs {
        Made(self.runs).of(bits)
    }

    /// The value of bytes with a length, or none where they are a message.
    fn value(&self, of: Range<usize>) -> Option<Wired> {
        let units = &self.units[of.clone()];
        let is_seen = |unit: &Unit| {
            let is_control = unit.byte.is_some_and(|of| of.is_ascii_control());
            !is_control && !self.is_text(unit)
        };
        let text = || {
            let runs = self.made(&decoded(&self.bits(of.clone()))?);
            let kind = Kind::Text;
            Some(Wired::Leaf { kind, runs })
        };
        // A text of the page rarely has the form of a message, and a message rarely has nothing but characters that are seen. Where one from
        // outside stands in a field of its own, the lengths before it say so.
        if units.iter().all(is_seen)
            && let Some(text) = text()
        {
            return Some(text);
        }
        let has_bytes = units.iter().any(|unit| unit.byte.is_some());
        if has_bytes && self.holds(&of) {
            return None;
        }
        Some(text().unwrap_or_else(|| Wired::Bytes(self.made(&self.bits(of)))))
    }

    /// The number that these bytes are, which nobody has where one of them is of a run that nobody has.
    fn number(&self, value: u64, of: Range<usize>) -> Wired {
        let mut from = Vec::new();
        let mut is_known = true;
        let mut last = None;
        for unit in self.units[of]
            .iter()
            .filter(|unit| last.replace(unit.run) != Some(unit.run))
        {
            let run = &self.runs[unit.run];
            is_known &= run.text.is_some();
            for place in &run.from {
                if !from.contains(place) {
                    from.push(place.clone());
                }
            }
        }
        // A negative one has all bits of 64.
        let text = is_known.then(|| value.cast_signed().to_string());
        Wired::Leaf {
            kind: Kind::Number,
            runs: vec![Run { text, from }],
        }
    }

    fn message(&self) -> Option<Vec<Field>> {
        let whole = 0..self.units.len();
        let mut fields = Vec::new();
        self.holds(&whole)
            .then(|| self.reads(Tag::Whole, 0, whole, &mut fields))?;
        Some(fields)
    }

    fn frames(&self) -> Option<Vec<Field>> {
        let whole = self.units.len();
        let mut fields = vec![Field::new(0, Tag::Whole, Wired::Frames(0))];
        let (mut at, mut count) = (0, 0);
        while at < whole {
            let flags = self.byte(&mut at, whole)?;
            let len = (0..4).try_fold(0, |all, _| {
                Some(all << 8 | u64::from(self.byte(&mut at, whole)?))
            })?;
            let of = self.bytes(&mut at, whole, len)?;
            let tag = Tag::Frame { flags };
            // The lowest flag is of a message that is compressed.
            if flags & 1 == 0 && self.holds(&of) {
                self.reads(tag, 1, of, &mut fields);
            } else {
                fields.push(Field::new(1, tag, Wired::Bytes(self.made(&self.bits(of)))));
            }
            count += 1;
        }
        fields[0].value = Wired::Frames(count);
        Some(fields)
    }

    /// The fields of bytes that are a message.
    fn reads(&self, tag: Tag, depth: u32, of: Range<usize>, all: &mut Vec<Field>) {
        const HOLDS: &str = "a message that holds";
        let mut at = of.start;
        let mut open = vec![Open {
            to: of.end,
            is_group: false,
            field: all.len(),
        }];
        all.push(Field::new(depth, tag, Wired::Message(0)));
        while let Some(last) = open.last() {
            if last.to == at && !last.is_group {
                open.pop();
                continue;
            }
            let (holder, to) = (last.field, last.to);
            let (number, wire, behind) = self.field(&mut at, to).expect(HOLDS);
            if let Behind::Ends = behind {
                open.pop();
                continue;
            }
            let Wired::Message(count) = &mut all[holder].value else {
                unreachable!("only a message is open")
            };
            *count += 1;
            let depth = depth + open.len() as u32;
            let mut begins = |to, is_group| {
                let field = all.len();
                open.push(Open {
                    to,
                    is_group,
                    field,
                });
                Wired::Message(0)
            };
            let value = match behind {
                Behind::Number(value, of) => self.number(value, of),
                Behind::Bytes(of) if wire != Wire::Len => Wired::Bytes(self.made(&self.bits(of))),
                Behind::Bytes(of) => {
                    let (from, to) = (of.start, of.end);
                    self.value(of).unwrap_or_else(|| {
                        at = from;
                        begins(to, false)
                    })
                }
                Behind::Begins => begins(to, true),
                Behind::Ends => unreachable!("it is done above"),
            };
            all.push(Field::new(depth, Tag::Field { number, wire }, value));
        }
    }
}

/// Gives a field the name of the member that its value was read from, where that is one place of a value from outside, and a message the name of
/// the one that held those of its fields.
///
/// Residual. Not covered: members of the page's own objects, which are values like any other to the code that writes them. The next diff
/// builds: the object that a function which writes a message is called with, whose members a run with an unknown in its place names. Absence
/// shows as: a field with a number alone, whose value the page wrote itself.
fn name(fields: &mut [Field]) {
    // Of each field the place that its value was read from.
    let mut paths: Vec<Option<String>> = Vec::with_capacity(fields.len());
    for field in &*fields {
        let runs = match &field.value {
            Wired::Leaf { runs, .. } | Wired::Bytes(runs) => &runs[..],
            Wired::Message(_) | Wired::Frames(_) => &[],
        };
        let mut all = runs
            .iter()
            .flat_map(|run| &run.from)
            .map(|of| of.path.as_ref());
        let first = all.next().flatten();
        paths.push(
            first
                .filter(|first| all.all(|of| of == Some(*first)))
                .cloned(),
        );
    }
    // The fields behind a message are read before it.
    let mut above: Vec<(u32, Option<String>)> = Vec::new();
    for (i, field) in fields.iter().enumerate().rev() {
        if let Wired::Message(_) = field.value {
            let mut holds = None;
            while let Some((depth, path)) = above.pop_if(|(depth, _)| *depth > field.depth) {
                debug_assert_eq!(depth, field.depth + 1, "a field of the message");
                holds = path.or(holds);
            }
            paths[i] = holds;
        }
        let holder = paths[i].as_ref().and_then(|path| path.rsplit_once('/'));
        // An element's place in its list is no name.
        let is_place = |of: &str| of.bytes().all(|c| c.is_ascii_digit());
        let holder = holder.map(|(of, _)| match of.rsplit_once('/') {
            Some((list, last)) if is_place(last) => list,
            _ => of,
        });
        above.push((
            field.depth,
            holder.filter(|of| !of.is_empty()).map(str::to_owned),
        ));
    }
    for (field, path) in fields.iter_mut().zip(paths) {
        let is_field = matches!(field.tag, Tag::Field { .. });
        let last = path.filter(|_| is_field).and_then(|path| {
            let mut all = path.rsplit('/');
            all.find(|last| !last.bytes().all(|c| c.is_ascii_digit()))
                .map(str::to_owned)
        });
        field.name = last.map(|of| of.replace("~1", "/").replace("~0", "~"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Place;

    fn place(source: u32, kept: Kept, path: &str) -> Place {
        let path = Some(path.to_owned());
        Place {
            source,
            from: 0,
            to: 0,
            kept,
            path,
        }
    }

    /// Bytes of the page, and between them what came from these places.
    fn runs(all: &[(&[u8], Option<Place>)]) -> Runs {
        let run = |(bytes, from): &(&[u8], Option<Place>)| Run {
            text: (from.is_none() || !bytes.is_empty())
                .then(|| bytes.iter().map(|byte| char::from(*byte)).collect()),
            from: from.iter().cloned().collect(),
        };
        all.iter().map(run).collect()
    }

    fn fields(kind: &str, runs: &Runs) -> Option<Vec<Field>> {
        match read(kind, runs, &[])? {
            Body::Wire { fields, .. } => Some(fields),
            _ => unreachable!("it is of a wire type"),
        }
    }

    fn spelled(of: &Field) -> String {
        let runs = |runs: &Runs| -> String {
            let run = |of: &Run| match (&of.text, of.from.is_empty()) {
                (Some(text), true) => text.clone(),
                (text, _) => format!("<{}>", text.clone().unwrap_or_default()),
            };
            runs.iter().map(run).collect()
        };
        let tag = match of.tag {
            Tag::Whole => "whole".to_owned(),
            Tag::Frame { flags } => format!("frame {flags}"),
            Tag::Field { number, wire } => format!("{number} {wire:?}"),
        };
        let name = of
            .name
            .as_ref()
            .map_or(String::new(), |name| format!(" {name}"));
        let value = match &of.value {
            Wired::Message(count) => format!("message of {count}"),
            Wired::Frames(count) => format!("{count} frames"),
            Wired::Leaf { kind, runs: of } => format!("{kind:?} {}", runs(of)),
            Wired::Bytes(of) => format!("bytes {:?}", runs(of)),
        };
        format!("{} {tag}{name}: {value}", of.depth)
    }

    fn all(kind: &str, runs: &Runs) -> Vec<String> {
        fields(kind, runs).iter().flatten().map(spelled).collect()
    }

    const KIND: &str = "application/x-protobuf";

    #[test]
    fn a_message_is_read_whole() {
        let bytes = b"\x0A\x03ann\x10\x07\x1A\x06\x0A\x04\xE2\x82\xAC!\x22\x02\x01\xFF\x2D\0\0\x80\x3F\x33\x38\x01\x34\x40\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\x01\x4A\0";
        let is = [
            "0 whole: message of 8",
            "1 1 Len: Text ann",
            "1 2 Varint: Number 7",
            "1 3 Len: message of 1",
            "2 1 Len: Text €!",
            "1 4 Len: bytes \"\\u{1}ÿ\"",
            "1 5 I32: bytes \"\\0\\0\\u{80}?\"",
            "1 6 Group: message of 1",
            "2 7 Varint: Number 1",
            "1 8 Varint: Number -1",
            "1 9 Len: Text ",
        ];
        assert_eq!(all(KIND, &runs(&[(bytes, None)])), is);
        assert_eq!(all(KIND, &runs(&[(b"", None)])), ["0 whole: message of 0"]);
    }

    #[test]
    fn bytes_that_are_none_stay_bytes() {
        let wrong: [&[u8]; 9] = [
            // Cut in a value, in a length and in a tag.
            b"\x0A\x03an",
            b"\x0A",
            b"\x80",
            // Numbers in more bytes than it takes, or of more bits than there are.
            b"\x10\x87\x00",
            b"\x88\x00\x01",
            b"\x10\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\x02",
            // No field, no wire type, and a group that another ends.
            b"\x02\x01a",
            b"\x0E",
            b"\x0B\x14",
        ];
        for bytes in wrong {
            assert_eq!(all(KIND, &runs(&[(bytes, None)])), [""; 0], "{bytes:?}");
        }
        assert!(form_of("application/json").is_none() && form_of("text/plain").is_none());
    }

    #[test]
    fn what_came_from_outside_says_what_holds_it() {
        let email = place(0, Kept::Same, "/user/email");
        let team = place(0, Kept::Made, "/user/teams/0/id");
        let nobody = place(0, Kept::Same, "/note~1s");
        let of = runs(&[
            (b"\x0A\x0B\x0A\x05", None),
            (b"\x0A\x03abc", Some(email.clone())),
            (b"\x12\x02\x08", None),
            (b"\x07", Some(team)),
            (b"\x12\0", None),
            (b"", Some(nobody)),
            (b"\x18\x01", None),
        ]);
        let is = [
            "0 whole: message of 3",
            "1 1 Len user: message of 2",
            "2 1 Len email: Text <\n\u{3}abc>",
            "2 2 Len teams: message of 1",
            "3 1 Varint id: Number <7>",
            "1 2 Len note/s: Text <>",
            "1 3 Varint: Number 1",
        ];
        assert_eq!(all(KIND, &of), is);
        // A length that lies inside of a text from outside is none.
        assert!(all(KIND, &runs(&[(b"\x0A", None), (b"\x01a", Some(email))])).is_empty());
    }

    #[test]
    fn messages_with_their_lengths() {
        let frames = b"\0\0\0\0\x02\x08\x05\x01\0\0\0\x03abc\0\0\0\0\0";
        let is = [
            "0 whole: 3 frames",
            "1 frame 0: message of 1",
            "2 1 Varint: Number 5",
            "1 frame 1: bytes \"abc\"",
            "1 frame 0: message of 0",
        ];
        assert_eq!(
            all("application/grpc-web+proto", &runs(&[(frames, None)])),
            is
        );
        assert_eq!(
            all("application/connect+proto", &runs(&[(frames, None)])),
            is
        );
        let text = |of: &'static [u8]| all("application/grpc-web-text", &runs(&[(of, None)]));
        assert_eq!(
            text(b"AAAAAAIIBQ=="),
            [
                "0 whole: 1 frames",
                "1 frame 0: message of 1",
                "2 1 Varint: Number 5"
            ]
        );
        for wrong in [
            &b"AAAAAAIIBR=="[..],
            b"AAAAAAIIBQ=",
            b"AA==AAAAAAA=",
            b"AAAAAAIIBQ=A",
        ] {
            assert!(text(wrong).is_empty(), "{wrong:?}");
        }
        assert!(all("application/grpc", &runs(&[(b"\0\0\0\0\x09\x08", None)])).is_empty());
    }

    /// The bytes of what was read, as the host writes them once a person changed a value.
    fn written(fields: &[Field]) -> Vec<u8> {
        let varint = |mut v: u64| {
            let mut out = Vec::new();
            while v > 0x7F {
                out.push(v as u8 | 0x80);
                v >>= 7;
            }
            out.push(v as u8);
            out
        };
        let text =
            |runs: &Runs| -> String { runs.iter().filter_map(|run| run.text.clone()).collect() };
        // What each open container has so far, from the last field to the first: those of one depth stand behind each other.
        let mut open: Vec<(u32, Vec<u8>)> = Vec::new();
        for field in fields.iter().rev() {
            let own = match &field.value {
                Wired::Leaf {
                    kind: Kind::Number,
                    runs,
                } => varint(text(runs).parse::<i64>().unwrap() as u64),
                Wired::Leaf { runs, .. } => text(runs).into_bytes(),
                Wired::Bytes(runs) => text(runs).chars().map(|c| c as u8).collect(),
                Wired::Message(_) | Wired::Frames(_) => {
                    let mut out = Vec::new();
                    while let Some((_, of)) = open.pop_if(|(depth, _)| *depth > field.depth) {
                        out.extend(of);
                    }
                    out
                }
            };
            let of = match field.tag {
                Tag::Whole => own,
                Tag::Frame { flags } => {
                    [&[flags][..], &(own.len() as u32).to_be_bytes(), &own].concat()
                }
                Tag::Field { number, wire } => {
                    let tag = |kind: u64| varint(u64::from(number) << 3 | kind);
                    match wire {
                        Wire::Varint => [tag(0), own].concat(),
                        Wire::I64 => [tag(1), own].concat(),
                        Wire::Len => [tag(2), varint(own.len() as u64), own].concat(),
                        Wire::Group => [tag(3), own, tag(4)].concat(),
                        Wire::I32 => [tag(5), own].concat(),
                    }
                }
            };
            open.push((field.depth, of));
        }
        open.pop().expect("the whole").1
    }

    #[test]
    fn what_is_read_is_written_the_same() {
        let mut seed = 1u64;
        let mut next = |most: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as usize % most
        };
        let mut read = 0;
        for _ in 0..40_000 {
            // Fields that hold those before them, with a byte that is wrong at times.
            let mut bytes: Vec<u8> = Vec::new();
            for _ in 0..next(6) {
                let number = (1 + next(20)) as u8;
                match next(5) {
                    0 => bytes.extend([number << 3, next(128) as u8]),
                    1 => bytes.extend([number << 3 | 5, 0, 0, next(256) as u8, 63]),
                    2 => bytes = [&[number << 3 | 3][..], &bytes, &[number << 3 | 4]].concat(),
                    _ => bytes = [&[number << 3 | 2, bytes.len() as u8][..], &bytes].concat(),
                }
            }
            if !bytes.is_empty() && next(3) == 0 {
                let at = next(bytes.len());
                bytes[at] = next(256) as u8;
            }
            if let Some(fields) = fields(KIND, &runs(&[(&bytes, None)])) {
                read += 1;
                assert_eq!(written(&fields), bytes);
            }
            let framed = [&[0, 0, 0, 0, bytes.len() as u8][..], &bytes].concat();
            let fields = fields("application/grpc", &runs(&[(&framed, None)])).expect("frames");
            assert_eq!(written(&fields), framed);
        }
        assert!(read > 10_000, "only {read} were messages");
    }

    #[test]
    fn messages_in_messages_take_no_stack() {
        let bytes = [[0x0B; 20_000], [0x0C; 20_000]].concat();
        let of = fields(KIND, &runs(&[(&bytes, None)])).expect("groups in groups");
        assert_eq!((of.len(), of[20_000].depth), (20_001, 20_000));
    }
}
