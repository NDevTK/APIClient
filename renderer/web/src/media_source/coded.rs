//! Media Source Extensions §3.5.8 Coded Frame Processing, §3.5.9 Coded Frame Removal and the ranges of a track buffer, by the rules that Chrome 159
//! has for them (`media/filters/{frame_processor,source_buffer_stream,source_buffer_range}.cc`). Times are in microseconds.
//!
//! The frames of one append lie in a piece that never changes. A track buffer is a row of stretches, each some frames of a piece, so what an append
//! or a removal reads is the pieces that it cuts and no others.
//!
//! Residual. Not covered: a frame of sound that the window or another append cuts through, which goes whole, where Chrome keeps a part of it. The next
//! diff builds: `HandlePartialAppendWindowTrimming` and `TrimSpliceOverlap`, once sound is heard. Absence shows as: ranges that differ by less
//! than a frame of sound at a cut.

use std::ops::{Range, RangeInclusive};

/// Stands for no time.
pub const NONE: i64 = i64::MIN;

/// The times that a frame may have: such numbers a page can say, and sums of a few of them are numbers here.
const IS_TIME: RangeInclusive<i64> = -(1 << 53)..=1 << 53;

/// A picture, or some of a sound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Frame {
    pub decoded: i64,
    pub shown: i64,
    pub duration: i64,
    pub length: u32,
    pub is_sync: bool,
}

impl Frame {
    pub const WORDS: usize = 4;

    pub fn words(self) -> [u64; Self::WORDS] {
        let last = u64::from(self.length) << 1 | u64::from(self.is_sync);
        [
            self.decoded as u64,
            self.shown as u64,
            self.duration as u64,
            last,
        ]
    }

    pub fn of(words: [u64; Self::WORDS]) -> Frame {
        let [decoded, shown, duration, last] = words;
        Frame {
            decoded: decoded as i64,
            shown: shown as i64,
            duration: duration as i64,
            length: (last >> 1) as u32,
            is_sync: last & 1 != 0,
        }
    }

    /// Chrome has a frame of no length last a microsecond.
    fn stop(self) -> i64 {
        self.shown + self.duration.max(1)
    }
}

/// Some frames of a piece, which stand behind those of the stretch before them unless a range `begins` there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stretch {
    pub piece: u32,
    pub from: u32,
    pub to: u32,
    pub begins: bool,
    /// The time from which it covers its range, that of its last frame in the order in which they are shown, and where that one ends.
    pub start: i64,
    pub high: i64,
    pub stop: i64,
    /// How many bytes its frames have.
    pub size: u64,
}

impl Stretch {
    pub const WORDS: usize = 6;

    pub fn words(self) -> [u64; Self::WORDS] {
        [
            u64::from(self.piece) << 1 | u64::from(self.begins),
            u64::from(self.from) << 32 | u64::from(self.to),
            self.start as u64,
            self.high as u64,
            self.stop as u64,
            self.size,
        ]
    }

    pub fn of(words: [u64; Self::WORDS]) -> Stretch {
        let [piece, places, start, high, stop, size] = words;
        Stretch {
            piece: (piece >> 1) as u32,
            from: (places >> 32) as u32,
            to: places as u32,
            begins: piece & 1 != 0,
            start: start as i64,
            high: high as i64,
            stop: stop as i64,
            size,
        }
    }

    /// The same for as many of these frames as it has, of which there is one at least.
    fn over(self, frames: &[Frame]) -> Stretch {
        let own = &frames[self.from as usize..self.to as usize];
        let last = own.iter().max_by_key(|of| of.shown);
        let last = last.expect("a stretch has a frame");
        Stretch {
            high: last.shown,
            stop: last.stop(),
            size: own.iter().map(|of| u64::from(of.length)).sum(),
            ..self
        }
    }
}

/// The frames of a piece, by its number.
pub type Pieces<'a> = &'a dyn Fn(u32) -> Vec<Frame>;

/// A track buffer: what is known of its last frames, and all of its stretches in the order in which they are decoded.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Track {
    /// "Last decode timestamp", "last frame duration" and "highest end timestamp".
    last: i64,
    duration: i64,
    highest: i64,
    /// Of the frames that were put into the buffer: when the last is decoded, and where a group was said to begin that has none yet.
    processed: i64,
    pending: i64,
    /// Where the frames that come next begin a group, or none where they go on with the last.
    group: i64,
    /// Of the last that was appended, if it is still there: the end of the frames in the order in which they are shown, and when it is decoded.
    high: i64,
    decoded: i64,
    /// The longest time between two frames.
    distance: i64,
    /// "Need random access point flag".
    needs_sync: bool,
    pub stretches: Vec<Stretch>,
}

impl Track {
    pub const WORDS: usize = 10;

    pub fn new() -> Track {
        Track {
            last: NONE,
            duration: NONE,
            highest: NONE,
            processed: NONE,
            pending: NONE,
            group: NONE,
            high: NONE,
            decoded: NONE,
            distance: 1000,
            needs_sync: true,
            stretches: Vec::new(),
        }
    }

    pub fn words(&self) -> [i64; Self::WORDS] {
        [
            self.last,
            self.duration,
            self.highest,
            self.processed,
            self.pending,
            self.group,
            self.high,
            self.decoded,
            self.distance,
            self.needs_sync.into(),
        ]
    }

    pub fn of(words: [i64; Self::WORDS], stretches: Vec<Stretch>) -> Track {
        let [
            last,
            duration,
            highest,
            processed,
            pending,
            group,
            high,
            decoded,
            distance,
            needs,
        ] = words;
        Track {
            last,
            duration,
            highest,
            processed,
            pending,
            group,
            high,
            decoded,
            distance,
            needs_sync: needs != 0,
            stretches,
        }
    }

    /// "Unset the last decode timestamp", and what goes with it.
    fn resets(&mut self) {
        (self.last, self.duration, self.highest) = (NONE, NONE, NONE);
        self.needs_sync = true;
    }

    /// Where each of its ranges begins and ends, in their order.
    pub fn ranges(&self) -> Vec<[i64; 2]> {
        let mut all: Vec<[i64; 2]> = Vec::new();
        let mut high = NONE;
        for of in &self.stretches {
            match all.last_mut().filter(|_| !of.begins) {
                None => all.push([of.start, of.stop]),
                Some(range) if of.high > high => range[1] = of.stop,
                Some(_) => continue,
            }
            high = of.high;
        }
        all
    }

    /// Where its last frame in the order in which they are shown begins, or 0 of an empty one.
    pub fn highest(&self) -> i64 {
        self.stretches.iter().map(|of| of.high).max().unwrap_or(0)
    }

    pub fn size(&self) -> u64 {
        self.stretches.iter().map(|of| of.size).sum()
    }

    /// How much later than its last frame another may be in the same range.
    fn room(&self) -> i64 {
        2 * self.distance
    }

    /// The stretches of each range.
    fn runs(&self) -> Vec<Range<usize>> {
        let begins = |i: &usize| *i == 0 || self.stretches[*i].begins;
        let mut all: Vec<Range<usize>> = Vec::new();
        for i in 0..self.stretches.len() {
            match all.last_mut().filter(|_| !begins(&i)) {
                None => all.push(i..i + 1),
                Some(run) => run.end = i + 1,
            }
        }
        all
    }

    fn high_of(&self, run: &Range<usize>) -> i64 {
        let all = self.stretches[run.clone()].iter();
        all.map(|of| of.high).max().expect("a range has a stretch")
    }

    /// `SourceBufferStream::OnStartOfCodedFrameGroup`.
    fn begins(&mut self, start: i64, pieces: Pieces<'_>) {
        (self.processed, self.pending, self.group) = (start, start, start);
        let runs = self.runs();
        let found = runs.iter().find(|run| {
            let high = self.high_of(run);
            start >= self.stretches[run.start].start && start <= high + self.room()
        });
        let goes_on = self.high != NONE && start > self.high && start <= self.high + self.room();
        if found.is_some() && goes_on {
            return;
        }
        (self.high, self.decoded) = (NONE, NONE);
        let Some(run) = found else { return };
        // The group covers its range from behind the last frame before it.
        let mut before = self.stretches[run.start].start;
        for of in &self.stretches[run.clone()] {
            if of.start > start {
                break;
            }
            before = match of.high <= start {
                true => before.max(of.high),
                false => {
                    let frames = pieces(of.piece);
                    let own = &frames[of.from as usize..of.to as usize];
                    let early = own.iter().map(|of| of.shown).filter(|at| *at <= start);
                    early.fold(before, i64::max)
                }
            };
        }
        if before < start {
            self.group = before + 1;
        }
    }

    /// `SourceBufferStream::Append`: the frames of a new piece. Which of them stay is what its stretch says.
    fn append(&mut self, is_video: bool, piece: u32, frames: &[Frame], pieces: Pieces<'_>) {
        let mut before = self.decoded;
        for of in frames {
            let gap = if before == NONE {
                0
            } else {
                of.decoded - before
            };
            self.distance = self.distance.max(gap).max(of.duration);
            before = of.decoded;
        }
        let first = frames.iter().map(|of| of.shown).min();
        let (mut first, end) = (
            first.expect("a piece has a frame"),
            frames.iter().map(|of| of.stop()).max().expect("one"),
        );
        if self.high != NONE && self.high < first {
            self.removes(self.high, first, true, pieces);
        }
        if self.high != NONE && first < self.high {
            first = self.high + 1;
        }
        let is_new = self.group != NONE;
        if is_new {
            first = first.min(self.group);
        }
        if first < end {
            let is_same = self.high == frames[0].shown && is_video;
            self.removes(first, end, is_same, pieces);
        }
        let mut from = 0;
        if self.high == NONE && !is_new {
            // What they depend on was removed.
            let sync = frames.iter().position(|of| of.is_sync);
            self.decoded = frames.last().expect("one").decoded;
            let Some(sync) = sync else { return };
            (from, first) = (sync, frames[sync].shown);
        }
        let new = Stretch {
            piece,
            from: from as u32,
            to: frames.len() as u32,
            begins: self.high == NONE,
            start: first,
            high: 0,
            stop: 0,
            size: 0,
        };
        let new = new.over(frames);
        let at = self.stretches.partition_point(|of| of.start < new.start);
        // What stood in front of this place may have been cut away with the beginning of its range.
        if at < self.stretches.len() && !self.stretches[at].begins {
            self.stretches[at].begins = true;
        }
        self.stretches.insert(at, new);
        self.high = new.high.max(self.high);
        self.decoded = frames.last().expect("one").decoded;
        self.group = NONE;
        self.joins();
    }

    /// `MergeAllAdjacentRanges`.
    fn joins(&mut self) {
        let (room, mut high) = (self.room(), NONE);
        for (i, of) in self.stretches.iter_mut().enumerate() {
            of.begins = i == 0 || of.begins && of.start > high + room;
            high = match of.begins {
                true => of.high,
                false => high.max(of.high),
            };
        }
    }

    /// `SourceBufferStream::RemoveInternal`: the frames from `start` on, or behind it, up to the first behind `end` that needs none of them.
    fn removes(&mut self, start: i64, end: i64, is_behind: bool, pieces: Pieces<'_>) {
        if start >= end {
            return;
        }
        let is_cut = |of: &Frame| of.shown > start || !is_behind && of.shown == start;
        if self.group == NONE && self.high != NONE {
            let covers = start < self.high || !is_behind && start == self.high;
            if covers && end > self.sync_before(self.high, pieces) {
                (self.high, self.decoded) = (NONE, NONE);
            }
        }
        let mut left = Vec::with_capacity(self.stretches.len() + 1);
        for run in self.runs() {
            let run = &self.stretches[run];
            let begin = run[0].start;
            if begin >= end {
                left.extend(run);
                continue;
            }
            // Whether the frames at this place are cut away, and whether some behind them stay, which begin a range.
            let (mut is_gone, mut is_over) = (false, false);
            for of in run {
                let has_cut = !is_gone && !is_over && of.high >= start;
                let may_end = !is_over && of.high >= end;
                if !has_cut && !may_end {
                    if !is_gone || is_over {
                        left.push(*of);
                    }
                    continue;
                }
                let frames = pieces(of.piece);
                let own = of.from as usize..of.to as usize;
                let is_split = |i: &usize| frames[*i].is_sync && frames[*i].shown >= end;
                let split = own.clone().find(|i| may_end && is_split(i));
                let before = own.start..split.unwrap_or(own.end);
                let cut = before.clone().find(|i| is_gone || is_cut(&frames[*i]));
                let stays = before.start..cut.unwrap_or(before.end);
                if !stays.is_empty() {
                    let part = Stretch {
                        to: stays.end as u32,
                        ..*of
                    };
                    left.push(part.over(&frames));
                }
                is_gone |= cut.is_some();
                if let Some(split) = split {
                    let part = Stretch {
                        from: split as u32,
                        begins: true,
                        start: end.max(begin),
                        ..*of
                    };
                    left.push(part.over(&frames));
                    is_over = true;
                }
            }
        }
        self.stretches = left;
        if let Some(first) = self.stretches.first_mut() {
            first.begins = true;
        }
    }

    /// The last frame up to this time that a decoder can begin with.
    fn sync_before(&self, time: i64, pieces: Pieces<'_>) -> i64 {
        for of in self.stretches.iter().rev().filter(|of| of.start <= time) {
            let frames = pieces(of.piece);
            let own = frames[of.from as usize..of.to as usize].iter().rev();
            let mut syncs = own.filter(|of| of.is_sync && of.shown <= time);
            if let Some(found) = syncs.next() {
                return found.shown;
            }
        }
        NONE
    }

    /// The first frame from this time on that a decoder can begin with.
    fn sync_after(&self, time: i64, pieces: Pieces<'_>) -> Option<i64> {
        let mut all = self.stretches.iter().filter(|of| of.high >= time);
        all.find_map(|of| {
            let frames = pieces(of.piece);
            let mut own = frames[of.from as usize..of.to as usize].iter();
            let found = own.find(|of| of.is_sync && of.shown >= time);
            found.map(|of| of.shown)
        })
    }

    /// §3.5.9 Coded Frame Removal, of what is shown between two times.
    pub fn remove(&mut self, start: i64, end: i64, pieces: Pieces<'_>) {
        let end = self.sync_after(end, pieces).unwrap_or(end);
        self.removes(start, end, false, pieces);
    }

    /// Makes room for `count` bytes by what is before the time, in whole groups of frames that need no others: what
    /// `SourceBufferStream::GarbageCollectIfNeeded` frees first.
    pub fn frees(&mut self, count: u64, time: i64, pieces: Pieces<'_>) {
        let (mut freed, mut end) = (0, NONE);
        'all: for of in &self.stretches {
            if of.start >= time {
                break;
            }
            let frames = pieces(of.piece);
            for of in &frames[of.from as usize..of.to as usize] {
                if of.is_sync {
                    if freed >= count || of.shown > time {
                        break 'all;
                    }
                    end = of.shown;
                }
                freed += u64::from(of.length);
            }
        }
        if let (Some(first), true) = (self.stretches.first(), end != NONE) {
            self.removes(first.start, end, false, pieces);
        }
    }
}

/// What a SourceBuffer keeps for all of its tracks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Group {
    /// "Group start timestamp" and "group end timestamp".
    pub start: i64,
    pub end: i64,
    /// `timestampOffset`.
    pub offset: i64,
    /// `appendWindowStart` and `appendWindowEnd`, `i64::MAX` for one without an end.
    pub window: [i64; 2],
    pub is_sequence: bool,
    /// The next frame begins a group in each of the tracks.
    pub begins: bool,
}

impl Group {
    /// A discontinuity, or `abort()`: `FrameProcessor::Reset`.
    pub fn resets(&mut self, tracks: &mut [(bool, Track)]) {
        for (_, track) in tracks {
            track.resets();
        }
        match self.is_sequence {
            true => self.start = self.end,
            false => self.begins = true,
        }
    }

    /// §3.5.8 Coded Frame Processing: each frame with the place of its track, in the order in which they are decoded. A track says first whether it has
    /// pictures. What comes of them are the frames of new pieces, the first of which has the number `next`, each with the place of its track and
    /// with the place that each of its frames had among those that were given.
    pub fn processes(
        &mut self,
        tracks: &mut [(bool, Track)],
        frames: &[(usize, Frame)],
        next: u32,
        pieces: Pieces<'_>,
    ) -> Result<Vec<Made>, &'static str> {
        let mut made: Vec<Made> = Vec::new();
        let mut waits: Vec<Made> = (0..tracks.len()).map(Made::of).collect();
        for (place, (at, given)) in frames.iter().enumerate() {
            let (at, mut frame) = (*at, *given);
            frame.is_sync |= !tracks[at].0;
            if frame.length == 0 {
                continue;
            }
            // Twice at most, since what is told of the frame before is unset by the first.
            loop {
                if self.is_sequence && self.start != NONE {
                    self.offset = self.start.saturating_sub(given.shown);
                    self.end = self.start;
                    self.start = NONE;
                    self.begins = true;
                    for (_, track) in tracks.iter_mut() {
                        track.needs_sync = true;
                    }
                }
                frame.shown = given.shown.saturating_add(self.offset);
                frame.decoded = given.decoded.saturating_add(self.offset);
                if [frame.shown, frame.decoded]
                    .iter()
                    .any(|at| !IS_TIME.contains(at))
                {
                    return Err("a frame's time exceeds the range allowed by implementation");
                }
                let track = &tracks[at].1;
                let gap = frame.decoded.saturating_sub(track.last);
                if track.last == NONE || gap >= 0 && gap <= 2 * track.duration {
                    break;
                }
                if !self.is_sequence {
                    self.end = frame.shown;
                }
                self.resets(tracks);
            }
            let end = frame.shown.saturating_add(frame.duration);
            let track = &mut tracks[at].1;
            if frame.shown < self.window[0] || end > self.window[1] {
                track.needs_sync = true;
                continue;
            }
            if track.needs_sync && !frame.is_sync {
                continue;
            }
            track.needs_sync = false;
            let mut is_new = self.begins
                || track.processed != NONE && track.processed > frame.decoded
                || track.pending != NONE && track.pending > frame.shown;
            if frame.is_sync && track.highest != NONE {
                is_new |= track.highest > frame.shown
                    || track.highest.saturating_add(frame.duration) < frame.shown;
                if track.highest > frame.shown {
                    track.highest = NONE;
                }
            }
            if is_new {
                flush(tracks, &mut waits, &mut made, next, pieces);
                let known = |made: &[Made], number: u32| match number.checked_sub(next) {
                    Some(new) => made[new as usize].frames.clone(),
                    None => pieces(number),
                };
                let known = |number: u32| known(&made, number);
                if std::mem::take(&mut self.begins) {
                    for (_, track) in tracks.iter_mut() {
                        track.begins(frame.shown, &known);
                        track.processed = frame.decoded;
                    }
                } else {
                    let track = &mut tracks[at].1;
                    let mut start = track.pending;
                    if start == NONE && track.highest != NONE && track.highest < frame.shown {
                        start = track.highest;
                    }
                    let start = match start {
                        NONE => frame.shown,
                        start => start.min(frame.shown),
                    };
                    let decoded = track.processed.min(frame.decoded);
                    track.begins(start, &known);
                    track.processed = decoded;
                }
            }
            let track = &mut tracks[at].1;
            track.pending = NONE;
            track.processed = frame.decoded;
            (track.last, track.duration) = (frame.decoded, frame.duration);
            track.highest = track.highest.max(end);
            self.end = self.end.max(end);
            waits[at].frames.push(frame);
            waits[at].places.push(place as u32);
        }
        flush(tracks, &mut waits, &mut made, next, pieces);
        Ok(made)
    }
}

/// The frames of a new piece, which are all of a track.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Made {
    pub track: usize,
    pub frames: Vec<Frame>,
    /// Which each of them was among those that were given.
    pub places: Vec<u32>,
}

impl Made {
    fn of(track: usize) -> Made {
        Made {
            track,
            frames: Vec::new(),
            places: Vec::new(),
        }
    }
}

/// `FrameProcessor::FlushProcessedFrames`: what waits in each track goes into its buffer.
fn flush(
    tracks: &mut [(bool, Track)],
    waits: &mut [Made],
    made: &mut Vec<Made>,
    next: u32,
    pieces: Pieces<'_>,
) {
    for wait in waits.iter_mut().filter(|of| !of.frames.is_empty()) {
        let number = next + made.len() as u32;
        made.push(std::mem::replace(wait, Made::of(wait.track)));
        let new = made.last().expect("the one that was put there");
        let known = |number: u32| match number.checked_sub(next) {
            Some(new) => made[new as usize].frames.clone(),
            None => pieces(number),
        };
        let (is_video, track) = &mut tracks[new.track];
        track.append(*is_video, number, &new.frames, &known);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A SourceBuffer of one track of pictures, ten a second, the third of which is shown before the second.
    struct Buffer {
        group: Group,
        tracks: [(bool, Track); 1],
        pieces: RefCell<Vec<Vec<Frame>>>,
    }

    fn buffer() -> Buffer {
        Buffer {
            group: Group {
                start: NONE,
                end: 0,
                offset: 0,
                window: [0, i64::MAX],
                is_sequence: false,
                begins: true,
            },
            tracks: [(true, Track::new())],
            pieces: RefCell::default(),
        }
    }

    const TENTH: i64 = 100_000;

    /// The pictures of the second that begins there.
    fn second(from: i64) -> Vec<(usize, Frame)> {
        let shown = |i: i64| match i {
            1 => 2,
            2 => 1,
            i => i,
        };
        let frame = |i| Frame {
            decoded: (10 * from + i) * TENTH,
            shown: (10 * from + shown(i) + 2) * TENTH,
            duration: TENTH,
            length: 100,
            is_sync: i == 0,
        };
        (0..10).map(|i| (0, frame(i))).collect()
    }

    impl Buffer {
        fn puts(&mut self, frames: &[(usize, Frame)]) -> &mut Self {
            let next = self.pieces.borrow().len() as u32;
            let known = |i: u32| self.pieces.borrow()[i as usize].clone();
            let made = self
                .group
                .processes(&mut self.tracks, frames, next, &known)
                .expect("times that are ones");
            let made = made.into_iter().map(|of| of.frames);
            self.pieces.borrow_mut().extend(made);
            self
        }

        fn removes(&mut self, start: i64, end: i64) -> &mut Self {
            let known = |i: u32| self.pieces.borrow()[i as usize].clone();
            self.tracks[0].1.remove(start, end, &known);
            self
        }

        /// In tenths of a second.
        fn ranges(&self) -> Vec<[i64; 2]> {
            let all = self.tracks[0].1.ranges().into_iter();
            all.map(|of| of.map(|at| at / TENTH)).collect()
        }
    }

    /// What `renderer/page/tests/cases/mediasource.html` hears of Chrome 159 for the same.
    #[test]
    fn ranges_join_where_they_meet_and_split_where_frames_go() {
        let mut of = buffer();
        assert_eq!(of.puts(&second(0)).ranges(), [[2, 12]]);
        assert_eq!(of.puts(&second(2)).ranges(), [[2, 12], [22, 32]]);
        assert_eq!(of.puts(&second(1)).ranges(), [[2, 32]]);
        assert_eq!(of.puts(&second(3)).ranges(), [[2, 42]]);
        of.removes(15 * TENTH, 22 * TENTH);
        assert_eq!(of.ranges(), [[2, 15], [22, 42]]);
        assert_eq!(of.puts(&second(1)).ranges(), [[2, 42]]);
        of.removes(20 * TENTH, i64::MAX);
        assert_eq!(of.ranges(), [[2, 20]]);
        of.group.offset = 50 * TENTH;
        assert_eq!(of.puts(&second(0)).ranges(), [[2, 20], [52, 62]]);
        assert_eq!(of.tracks[0].1.size(), 28 * 100);
    }

    #[test]
    fn a_removal_goes_on_to_the_next_frame_that_needs_no_other() {
        let mut of = buffer();
        for i in 0..4 {
            of.puts(&second(i));
        }
        of.removes(5 * TENTH, 6 * TENTH);
        assert_eq!(of.ranges(), [[2, 5], [12, 42]]);
        // Frames that go on with some that were removed are none that can be decoded.
        of.removes(30 * TENTH, 99 * TENTH);
        assert_eq!(of.ranges(), [[2, 5], [12, 30]]);
        let mut cut = second(3);
        let rest = cut.split_off(5);
        assert_eq!(of.puts(&cut).ranges(), [[2, 5], [12, 30], [32, 37]]);
        of.removes(34 * TENTH, 99 * TENTH);
        // The one shown at 33 comes behind that of 34, which it needs.
        assert_eq!(of.puts(&rest).ranges(), [[2, 5], [12, 30], [32, 33]]);
        assert_eq!(
            of.puts(&second(4)).ranges(),
            [[2, 5], [12, 30], [32, 33], [42, 52]]
        );
    }

    #[test]
    fn a_sequence_goes_on_where_the_last_ended() {
        let mut of = buffer();
        of.puts(&second(0));
        (of.group.is_sequence, of.group.start) = (true, of.group.end);
        assert_eq!(of.puts(&second(7)).ranges(), [[2, 22]]);
        assert_eq!(of.group.offset, -60 * TENTH);
        of.group.window = [0, 27 * TENTH];
        assert_eq!(of.puts(&second(8)).ranges(), [[2, 27]]);
    }
}
