//! svg-2 §9.3 Path data.

use crate::numeric;
use crate::unit::{is_digit, is_space};

/// A command, by its letter, and its arguments.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Segment {
    pub command: u8,
    pub arguments: [f32; 7],
}

impl Segment {
    /// Those arguments that its command takes.
    pub fn command_arguments(&self) -> &[f32] {
        &self.arguments[..count(self.command).unwrap_or(0)]
    }
}

/// How many arguments a command takes.
fn count(command: u8) -> Option<usize> {
    Some(match command.to_ascii_lowercase() {
        b'z' => 0,
        b'h' | b'v' => 1,
        b'm' | b'l' | b't' => 2,
        b's' | b'q' => 4,
        b'c' => 6,
        b'a' => 7,
        _ => return None,
    })
}

struct Data<'a> {
    units: &'a [u16],
    at: usize,
}

impl Data<'_> {
    fn peek(&self) -> Option<u16> {
        self.units.get(self.at).copied()
    }

    fn spaces(&mut self) {
        while self.peek().is_some_and(is_space) {
            self.at += 1;
        }
    }

    /// White space, and one comma within it.
    fn separator(&mut self) {
        self.spaces();
        if self.peek() == Some(0x2C) {
            self.at += 1;
            self.spaces();
        }
    }

    fn digits(&mut self) -> bool {
        let start = self.at;
        while self.peek().is_some_and(is_digit) {
            self.at += 1;
        }
        self.at > start
    }

    fn number(&mut self) -> Option<f32> {
        let start = self.at;
        self.at += usize::from(matches!(self.peek(), Some(0x2B | 0x2D)));
        let mut any = self.digits();
        if self.peek() == Some(0x2E) {
            self.at += 1;
            any |= self.digits();
        }
        if !any {
            return None;
        }
        let end = self.at;
        if matches!(self.peek(), Some(0x45 | 0x65)) {
            self.at += 1;
            self.at += usize::from(matches!(self.peek(), Some(0x2B | 0x2D)));
            if !self.digits() {
                self.at = end;
            }
        }
        let text: String = self.units[start..self.at]
            .iter()
            .map(|u| char::from(*u as u8))
            .collect();
        text.parse().ok()
    }

    fn is_number(&self) -> bool {
        self.peek()
            .is_some_and(|u| is_digit(u) || matches!(u, 0x2B | 0x2D | 0x2E))
    }
}

/// The segments, or none where a part of the data is in error.
pub fn parse(units: &[u16]) -> Option<Vec<Segment>> {
    let (segments, is_whole) = begun(units);
    is_whole.then_some(segments)
}

/// §9.5.4 Path data error handling: the segments up to the first that is in error, and whether there is none such.
pub fn begun(units: &[u16]) -> (Vec<Segment>, bool) {
    let mut segments = Vec::new();
    let is_whole = read(units, &mut segments).is_some();
    (segments, is_whole)
}

fn read(units: &[u16], segments: &mut Vec<Segment>) -> Option<()> {
    let mut data = Data { units, at: 0 };
    data.spaces();
    while let Some(unit) = data.peek() {
        let mut command = u8::try_from(unit).ok()?;
        let count = count(command)?;
        if segments.is_empty() && !matches!(command, b'm' | b'M') {
            return None;
        }
        data.at += 1;
        data.spaces();
        loop {
            let mut arguments = [0.0; 7];
            for (i, argument) in arguments[..count].iter_mut().enumerate() {
                if i > 0 {
                    data.separator();
                }
                *argument = if count == 7 && matches!(i, 3 | 4) {
                    // A flag is one digit, whatever stands behind it.
                    data.at += 1;
                    match data.units.get(data.at - 1) {
                        Some(0x30) => 0.0,
                        Some(0x31) => 1.0,
                        _ => return None,
                    }
                } else {
                    data.number()?
                };
            }
            segments.push(Segment { command, arguments });
            data.spaces();
            let comma = data.peek() == Some(0x2C);
            data.separator();
            if count == 0 || !data.is_number() {
                if comma {
                    return None;
                }
                break;
            }
            // What follows a move without a command are lines.
            command = match command {
                b'm' => b'l',
                b'M' => b'L',
                command => command,
            };
        }
    }
    Some(())
}

/// The data as the CSSOM writes them.
pub fn write(segments: &[Segment]) -> String {
    let mut text = String::new();
    for segment in segments {
        if !text.is_empty() {
            text.push(' ');
        }
        let command = segment.command;
        text.push(char::from(if command == b'z' { b'Z' } else { command }));
        for argument in &segment.arguments[..count(command).unwrap_or(0)] {
            text.push(' ');
            numeric::write_as_script(f64::from(*argument), &mut text);
        }
    }
    text
}

/// The same path with every place from the origin of the data's own coordinates.
pub fn absolute(segments: &[Segment]) -> Vec<Segment> {
    let (mut at, mut start) = ([0.0f32; 2], [0.0f32; 2]);
    let turned = segments.iter().map(|segment| {
        let mut segment = *segment;
        let is_relative = segment.command.is_ascii_lowercase();
        segment.command = segment.command.to_ascii_uppercase();
        let from = if is_relative { at } else { [0.0; 2] };
        let arguments = &mut segment.arguments;
        match segment.command {
            b'Z' => at = start,
            b'H' => {
                arguments[0] += from[0];
                at[0] = arguments[0];
            }
            b'V' => {
                arguments[0] += from[1];
                at[1] = arguments[0];
            }
            command => {
                // Of an arc only the end is a place.
                let first = if command == b'A' { 5 } else { 0 };
                let last = count(command).unwrap_or(0);
                for place in arguments[first..last].chunks_mut(2) {
                    place[0] += from[0];
                    place[1] += from[1];
                }
                at = [arguments[last - 2], arguments[last - 1]];
                if command == b'M' {
                    start = at;
                }
            }
        }
        segment
    });
    turned.collect()
}
