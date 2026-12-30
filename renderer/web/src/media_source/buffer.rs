//! Media Source Extensions §5 SourceBuffer Object: what is appended goes through §3.5 "segment parser loop" into the track buffers.

use super::coded::{Frame, Group, NONE, Pieces, Stretch, Track};
use super::{Ends, fire, shown};
use crate::encoding;
use crate::exception;
use crate::given::Given;
use crate::media_types::{ALL, Container, Family};
use crate::member::{Built, attribute, does, thread, type_error, web};
use crate::player::{self, Does, Shot};
use crate::{platform, tasks};
use media::isobmff::{self, fragment, movie};
use media::matroska::stream::{self, Cluster, Part};
use media::track::{Codec, micros};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Next, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::text;

record! {
    pub struct Buffer = 187 {
        /// Of `flag`.
        flags: u16,
        /// The number of what it last began to do: a task of something before that does nothing.
        turn: u32,
        /// The number of the next piece of frames.
        pieces: u32,
        /// What `pieces` was as its last initialization segment came: see `Does::Head`.
        first: u32,
        /// The MediaSource that has it, or none once it was removed.
        parent: Ref<Object>,
        /// `timestampOffset`, `appendWindowStart` and `appendWindowEnd`, in seconds.
        offset: f64,
        window: [f64; 2],
        /// "Group start timestamp" and "group end timestamp", in microseconds.
        group: [i64; 2],
        /// "Input buffer": what is left of it, from the first sample on that waits, and how many bytes came before that. The next box begins at `next`.
        rest: List<u8>,
        before: u64,
        next: u64,
        /// The samples that a movie fragment named and whose bytes did not come yet, `WAITS` words for each. Of WebM those that came, from the first on that does not say how
        /// long it is, which the next of its track says.
        waits: List<u64>,
        /// What was in the last movie box, or of WebM the information and the tracks of its segment.
        movie: List<u8>,
        /// Of WebM `Progress`.
        progress: List<u64>,
        /// The codecs that its type names, by their places in `ALL`, and the TrackBuffers of what came.
        kinds: List<u8>,
        tracks: List<Value>,
    }
}

record! {
    /// "Track buffer".
    pub struct TrackBuffer = 188 {
        /// 1 for one of pictures.
        is_video: u16,
        size: [u32; 2],
        gap: u32,
        state: [i64; Track::WORDS],
        /// `Stretch::WORDS` words for each stretch.
        stretches: List<u64>,
        /// The numbers of the pieces that are kept, in their order, and the Pieces.
        numbers: List<u32>,
        pieces: List<Value>,
    }
}

record! {
    /// The frames of one append, which never change: `Frame::WORDS` words for each.
    pub struct Piece = 189 {
        gap: u16,
        gap2: u32,
        frames: List<u64>,
    }
}

record! {
    /// Bytes that wait for the task that takes them.
    pub struct Appended = 190 {
        gap: u16,
        gap2: u32,
        bytes: List<u8>,
    }
}

/// Words of a sample that waits: its track's place, where its bytes end, and its frame.
const WAITS: usize = 2 + Frame::WORDS;

mod flag {
    pub const UPDATING: u16 = 1;
    /// `mode` is "sequence".
    pub const SEQUENCE: u16 = 2;
    /// "First initialization segment received flag".
    pub const BEGUN: u16 = 4;
    /// What it does is a removal.
    pub const REMOVES: u16 = 8;
    /// The next frame begins a group in each of the tracks.
    pub const GROUP: u16 = 16;
    /// Its bytes are WebM, and not MP4.
    pub const WEBM: u16 = 32;
}

/// Of the duration of a frame of WebM that waits: it says none.
const OPEN: i64 = i64::MIN;

/// How far the bytes of WebM are read.
#[derive(Default)]
struct Progress {
    cluster: Option<Cluster>,
    /// Of the frames of sound and of pictures the longest, or 0.
    longest: [i64; 2],
}

impl Progress {
    fn of(words: &[u64]) -> Progress {
        let &[is_in, time, last, end, sound, pictures] = words else {
            return Progress::default();
        };
        let some = |of: u64| Some(of).filter(|of| *of != u64::MAX);
        Progress {
            cluster: (is_in != 0).then_some(Cluster {
                time: some(time).map(|of| of as i64),
                last: last as i64,
                end: some(end),
            }),
            longest: [sound as i64, pictures as i64],
        }
    }

    /// Takes those that say how long they are out of what waits, up to the first that does not. Behind the end of a cluster all do.
    fn whole(
        &mut self,
        tracks: &[stream::Own],
        waits: &mut Vec<(u64, (usize, Frame))>,
    ) -> Vec<(u64, (usize, Frame))> {
        let mut first = i64::MAX;
        for (_, (track, of)) in waits.iter_mut() {
            let is_video = tracks[*track].track.codec.is_video();
            let longest = &mut self.longest[usize::from(is_video)];
            match of.duration {
                OPEN if self.cluster.is_some() => first = first.min(of.decoded),
                // Chrome 159's guess for the last of a cluster (`webm_cluster_parser.h`).
                OPEN if *longest > 0 => of.duration = *longest,
                OPEN => of.duration = if is_video { 63_000 } else { 23_000 },
                own => *longest = own.max(*longest),
            }
        }
        let given = waits.extract_if(.., |(_, (_, of))| of.decoded < first);
        given.collect()
    }

    fn words(&self) -> [u64; 6] {
        let of = self.cluster.unwrap_or(Cluster {
            time: None,
            last: 0,
            end: None,
        });
        [
            self.cluster.is_some().into(),
            of.time.map_or(u64::MAX, |of| of as u64),
            of.last as u64,
            of.end.unwrap_or(u64::MAX),
            self.longest[0] as u64,
            self.longest[1] as u64,
        ]
    }
}

/// What a task of `run` does: with a MediaSource, and with a SourceBuffer.
pub const OPENS: i32 = 0;
const APPENDS: i32 = 1;
const REMOVES: i32 = 2;

/// Chrome 159's limits for the frames of a track, on a desktop: `media/base/demuxer_memory_limit_default.cc`.
const MOST_VIDEO: u64 = 150 << 20;
const MOST_SOUND: u64 = 12 << 20;

/// What Chrome says of bytes that are no container's.
fn unparsed(of: &Buffer) -> String {
    let [start, end] = of.window;
    format!(
        "RunSegmentParserLoop: stream parsing failed. append_window_start={start} append_window_end={end}"
    )
}

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Buffer> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a SourceBuffer has its state")
}

/// A new SourceBuffer of a MediaSource.
pub fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    parent: Ref<Object>,
    (container, kinds): (Container, &[Family]),
) -> Ref<Object> {
    let (r, new) = mem.make::<Buffer>(0);
    (new.flags, new.parent) = (flag::GROUP, parent);
    (new.window, new.group) = ([0.0, f64::INFINITY], [NONE, 0]);
    names(mem, r, container, kinds);
    let state = Value::handle::<{ tag::STATE }, _>(r);
    platform::make(interpreter, mem, Home::SourceBuffer, state)
}

fn names(mem: &mut Mem, r: Ref<Buffer>, container: Container, kinds: &[Family]) {
    let place = |of: &Family| ALL.iter().position(|family| family == of);
    let kinds = kinds.iter().map(|of| place(of).expect("one of them") as u8);
    let kinds = List::default().extend(mem, kinds);
    let own = match container {
        Container::Webm => flag::WEBM,
        Container::Mp4 => 0,
    };
    let of = mem.edit(r);
    of.kinds = kinds;
    if of.flags & flag::WEBM != own {
        of.flags ^= flag::WEBM;
        // What was read of the other says nothing of this one.
        (of.movie, of.progress) = (List::default(), List::default());
    }
}

pub fn is_updating(mem: &Mem, r: Ref<Object>) -> bool {
    mem.get(of(mem, r)).flags & flag::UPDATING != 0
}

pub fn is_begun(mem: &Mem, r: Ref<Object>) -> bool {
    mem.get(of(mem, r)).flags & flag::BEGUN != 0
}

/// Its MediaSource, while that has it.
fn source(mem: &Mem, r: Ref<Buffer>) -> Ref<super::Source> {
    super::of(mem, mem.get(r).parent)
}

fn track_buffers(mem: &Mem, r: Ref<Buffer>) -> Vec<Ref<TrackBuffer>> {
    let all = mem.get(r).tracks.iter(mem);
    let all = all.map(|of| of.as_handle::<{ tag::STATE }, _>());
    all.map(|of| of.expect("a TrackBuffer")).collect()
}

fn track(mem: &Mem, r: Ref<TrackBuffer>) -> Track {
    let of = mem.get(r);
    let words: Vec<u64> = of.stretches.iter(mem).collect();
    let stretches = words.as_chunks::<{ Stretch::WORDS }>().0;
    let stretches = stretches.iter().map(|of| Stretch::of(*of));
    Track::of(of.state, stretches.collect())
}

/// All of them, with whether each has pictures.
fn tracks_of(mem: &Mem, all: &[Ref<TrackBuffer>]) -> Vec<(bool, Track)> {
    let of = |r: &Ref<TrackBuffer>| (mem.get(*r).is_video != 0, track(mem, *r));
    all.iter().map(of).collect()
}

/// Puts a track buffer back, with its new pieces and without those that no stretch has any more.
fn puts(mem: &mut Mem, r: Ref<TrackBuffer>, track: &Track, made: Vec<(u32, Value)>) {
    let mut kept: Vec<u32> = track.stretches.iter().map(|of| of.piece).collect();
    kept.sort_unstable();
    let old = mem.get(r);
    let pairs = old.numbers.iter(mem).zip(old.pieces.iter(mem)).chain(made);
    let pairs = pairs.filter(|(number, _)| kept.binary_search(number).is_ok());
    let (numbers, pieces): (Vec<u32>, Vec<Value>) = pairs.collect();
    let numbers = List::default().extend(mem, numbers);
    let pieces = List::default().extend(mem, pieces);
    let words = track.stretches.iter().flat_map(|of| of.words());
    let stretches = List::default().extend(mem, words);
    let new = mem.edit(r);
    (new.state, new.stretches) = (track.words(), stretches);
    (new.numbers, new.pieces) = (numbers, pieces);
}

/// The frames of a piece that one of these tracks has.
fn frames(mem: &Mem, all: &[Ref<TrackBuffer>], number: u32) -> Vec<Frame> {
    let found = all.iter().find_map(|r| {
        let of = mem.get(*r);
        let numbers: Vec<u32> = of.numbers.iter(mem).collect();
        let place = numbers.binary_search(&number).ok()?;
        of.pieces.get(mem, place as u32)
    });
    let piece = found.and_then(|of| of.as_handle::<{ tag::STATE }, Piece>());
    let piece = mem.get(piece.expect("a stretch has its piece"));
    let words: Vec<u64> = piece.frames.iter(mem).collect();
    let words = words.as_chunks::<{ Frame::WORDS }>().0;
    words.iter().map(|of| Frame::of(*of)).collect()
}

/// The ranges of each of its tracks, in seconds, and whether that has pictures.
pub fn tracks(mem: &Mem, r: Ref<Object>) -> Vec<(bool, Vec<[f64; 2]>)> {
    let all = tracks_of(mem, &track_buffers(mem, of(mem, r)));
    let seconds = |of: [i64; 2]| of.map(|at| at as f64 / 1e6);
    let ranges = |of: Track| of.ranges().into_iter().map(seconds).collect();
    let all = all.into_iter();
    all.map(|(is_video, of)| (is_video, ranges(of))).collect()
}

/// §5.1 "buffered", in seconds.
pub fn ranges(mem: &Mem, r: Ref<Object>) -> Vec<[f64; 2]> {
    let is_ended = mem.get(source(mem, of(mem, r))).state == super::ENDED;
    let all = tracks(mem, r).into_iter().map(|(_, ranges)| ranges);
    super::meet(all.collect(), is_ended)
}

/// When the last of its frames is shown, in seconds: "highest presentation timestamp".
pub fn highest(mem: &Mem, r: Ref<Object>) -> f64 {
    let all = tracks_of(mem, &track_buffers(mem, of(mem, r))).into_iter();
    let highest = all.map(|(_, of)| of.highest()).max();
    highest.unwrap_or(0) as f64 / 1e6
}

/// The size of its pictures.
pub fn size(mem: &Mem, r: Ref<Object>) -> Option<[u32; 2]> {
    let all = track_buffers(mem, of(mem, r)).into_iter();
    let mut all = all.map(|r| mem.get(r)).filter(|of| of.is_video != 0);
    all.next().map(|of| of.size)
}

/// Its MediaSource has it no more.
pub fn leaves(mem: &mut Mem, r: Ref<Object>) {
    let of = mem.edit(of(mem, r));
    of.parent = Ref::NONE;
    of.flags &= !(flag::UPDATING | flag::REMOVES);
    of.turn += 1;
    (of.tracks, of.rest, of.waits) = (List::default(), List::default(), List::default());
}

/// Ends what it does, with the events of that.
pub fn stops(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) {
    let of = mem.edit(of(mem, r));
    if of.flags & flag::UPDATING != 0 {
        of.flags &= !(flag::UPDATING | flag::REMOVES);
        of.turn += 1;
        fire(interpreter, mem, r, "abort");
        fire(interpreter, mem, r, "updateend");
    }
}

/// What the film of its MediaSource is told, where somebody hears that.
struct Tells(Option<Vec<Does>>);

impl Tells {
    fn new(interpreter: &mut Interpreter<'_>) -> Tells {
        Tells(thread(interpreter).notes.then(Vec::new))
    }

    fn has(&mut self, does: impl FnOnce() -> Does) {
        if let Some(all) = &mut self.0 {
            all.push(does());
        }
    }
}

/// The pictures and the sound that it has from now on.
fn tells_line(mem: &Mem, r: Ref<Buffer>, tells: &mut Tells) {
    for (is_video, track) in tracks_of(mem, &track_buffers(mem, r)) {
        let all = track.stretches.iter();
        let all = all.map(|of| [of.piece, of.from, of.to]);
        tells.has(|| Does::Line {
            is_sound: !is_video,
            stretches: all.collect(),
        });
    }
}

/// Whether its pictures are those that are shown, or its sound is that which is heard: it is the first one of its MediaSource that has any.
fn is_heard(mem: &Mem, r: Ref<Object>, is_sound: bool) -> bool {
    let source = super::now(mem, source(mem, of(mem, r)));
    let mut all = super::members(mem, source.all).into_iter();
    let has_one = |r: &Ref<Object>| {
        let mut tracks = track_buffers(mem, of(mem, *r)).into_iter();
        tracks.any(|of| (mem.get(of).is_video == 0) == is_sound)
    };
    all.find(has_one) == Some(r)
}

/// Works on all of its track buffers, with the frames of their pieces.
fn edits(mem: &mut Mem, r: Ref<Buffer>, mut does: impl FnMut(&mut Track, bool, Pieces<'_>)) {
    let all = track_buffers(mem, r);
    for (r, (is_video, mut track)) in all.iter().zip(tracks_of(mem, &all)) {
        does(&mut track, is_video, &|number| frames(mem, &all, number));
        puts(mem, *r, &track, Vec::new());
    }
}

/// A time in seconds as Chrome's `base::Seconds` has it.
fn units(seconds: f64) -> i64 {
    if seconds == f64::INFINITY {
        i64::MAX
    } else {
        (seconds * 1e6) as i64
    }
}

/// What its frames are put together by.
fn group(of: &Buffer) -> Group {
    Group {
        start: of.group[0],
        end: of.group[1],
        offset: units(of.offset),
        window: of.window.map(units),
        is_sequence: of.flags & flag::SEQUENCE != 0,
        begins: of.flags & flag::GROUP != 0,
    }
}

fn puts_group(mem: &mut Mem, r: Ref<Buffer>, group: &Group) {
    let of = mem.edit(r);
    of.group = [group.start, group.end];
    // What a page set stays as it did, to the last digit.
    if group.offset != units(of.offset) {
        of.offset = group.offset as f64 / 1e6;
    }
    of.flags = of.flags & !flag::GROUP | if group.begins { flag::GROUP } else { 0 };
}

/// §3.5.2 Reset Parser State.
fn resets(mem: &mut Mem, r: Ref<Buffer>) {
    let new = mem.edit(r);
    (new.rest, new.waits) = (List::default(), List::default());
    (new.before, new.next) = (0, 0);
    let mut group = group(new);
    let words: Vec<u64> = mem.get(r).progress.iter(mem).collect();
    let mut progress = Progress::of(&words);
    progress.cluster = None;
    puts_progress(mem, r, &progress);
    let all = track_buffers(mem, r);
    let mut tracks = tracks_of(mem, &all);
    group.resets(&mut tracks);
    puts_group(mem, r, &group);
    for (r, (_, track)) in all.iter().zip(&tracks) {
        puts(mem, *r, track, Vec::new());
    }
}

fn puts_progress(mem: &mut Mem, r: Ref<Buffer>, progress: &Progress) {
    let words = List::default().extend(mem, progress.words());
    mem.edit(r).progress = words;
}

fn family(codec: &Codec) -> (Family, &'static str) {
    match codec {
        Codec::Avc(_) => (Family::H264, "h264"),
        Codec::Vp8 => (Family::Vp8, "vp8"),
        Codec::Vp9 => (Family::Vp9, "vp9"),
        Codec::Av1(_) => (Family::Av1, "av1"),
        Codec::Aac(_) => (Family::Aac, "aac"),
        Codec::Mp3 => (Family::Mp3, "mp3"),
        Codec::Opus(_) => (Family::Opus, "opus"),
        Codec::Vorbis(_) => (Family::Vorbis, "vorbis"),
        Codec::Flac(_) => (Family::Flac, "flac"),
        Codec::Pcm(_) => (Family::Pcm, "pcm"),
    }
}

/// §3.5.7 Initialization Segment Received: the track buffers for what is in a movie box, or those that there are go on with what it says.
fn initialized(mem: &mut Mem, r: Ref<Buffer>, all: &[media::track::Track]) -> Result<(), String> {
    let of = mem.get(r);
    let is_first = of.flags & flag::BEGUN == 0;
    let kinds: Vec<Family> = of.kinds.iter(mem).map(|i| ALL[usize::from(i)]).collect();
    let mut missing = kinds.clone();
    for of in all {
        let (family, name) = family(&of.codec);
        if !kinds.contains(&family) {
            let kind = if family.is_video() { "Video" } else { "Audio" };
            return Err(format!(
                "{kind} stream codec {name} doesn't match SourceBuffer codecs."
            ));
        }
        missing.retain(|of| *of != family);
    }
    if !missing.is_empty() {
        return Err("Initialization segment misses an expected track.".to_owned());
    }
    let mut left = track_buffers(mem, r);
    if !is_first && left.len() != all.len() {
        return Err("Got unexpected number of tracks.".to_owned());
    }
    let mut kept = Vec::new();
    for of in all {
        let is_video = of.codec.is_video();
        let place = left
            .iter()
            .position(|r| (mem.get(*r).is_video != 0) == is_video);
        let r = match place {
            Some(place) => left.remove(place),
            None if is_first => {
                let (r, new) = mem.make::<TrackBuffer>(0);
                (new.is_video, new.state) = (is_video.into(), Track::new().words());
                r
            }
            None => return Err("Got unexpected track.".to_owned()),
        };
        mem.edit(r).size = of.coded.unwrap_or_default();
        kept.push(Value::handle::<{ tag::STATE }, _>(r));
    }
    let kept = List::default().extend(mem, kept);
    mem.edit(r).tracks = kept;
    Ok(())
}

/// What came of an append.
#[derive(Default)]
struct Came {
    /// How many seconds the presentation has by an initialization segment.
    begins: Option<f64>,
    has_frames: bool,
}

/// §3.5.1 Segment Parser Loop, over what was left of the input buffer and what came to it.
fn parses(mem: &mut Mem, r: Ref<Buffer>, bytes: &[u8], tells: &mut Tells) -> Result<Came, String> {
    let mut came = Came::default();
    let of = mem.get(r);
    let (before, mut next) = (of.before, of.next);
    let mut movie: Vec<u8> = of.movie.iter(mem).collect();
    let waits: Vec<u64> = of.waits.iter(mem).collect();
    let mut waits = waits.as_chunks::<WAITS>().0.to_vec();
    let end = before + bytes.len() as u64;
    loop {
        let count = waits.iter().take_while(|of| of[1] <= end).count();
        if count > 0 {
            let given = waits.drain(..count).map(|of| (of[1], waited(of)));
            enters(mem, r, given.collect(), (bytes, before), &[], tells)?;
            came.has_frames = true;
        }
        let rest = next
            .checked_sub(before)
            .and_then(|at| bytes.get(at as usize..));
        let Some(isobmff::Head { name, head, size }) = rest.and_then(isobmff::head) else {
            break;
        };
        let rest = rest.expect("a box begins in it");
        // One that says it has all that comes is none for Chrome, nor is one without place for its own head.
        if size < head as u64 {
            return Err(unparsed(mem.get(r)));
        }
        if &name == b"mdat" {
            next = next.saturating_add(size);
            continue;
        }
        if !waits.is_empty() || (rest.len() as u64) < size {
            break;
        }
        let content = &rest[head..size as usize];
        match &name {
            b"moov" => {
                let all: Vec<_> = movie::tracks(content).map(|of| of.track).collect();
                if all.is_empty() {
                    return Err(unparsed(mem.get(r)));
                }
                initialized(mem, r, &all)?;
                begins(mem, r, &all, content, tells);
                came.begins = Some(isobmff::duration(content));
                content.clone_into(&mut movie);
            }
            b"moof" => {
                if movie.is_empty() {
                    return Err(unparsed(mem.get(r)));
                }
                let all: Vec<_> = movie::tracks(&movie).collect();
                let found = fragment::samples(content, next, (&movie, &all));
                waits = named(&all, found.map_err(|_| unparsed(mem.get(r)))?);
            }
            // §3 of the ISO BMFF Byte Stream Format: what else may stand there.
            b"ftyp" | b"styp" | b"sidx" | b"ssix" | b"prft" | b"emsg" | b"free" | b"skip"
            | b"mfra" | b"meta" | b"pssh" | b"uuid" | b"udta" | b"wide" | b"pdin" => {}
            _ => return Err(unparsed(mem.get(r))),
        }
        next += size;
    }
    // The bytes of a sample that is not whole stay as well, for whoever shows it.
    let first = waits.first().map(|of| (of[1], waited(*of).1));
    let first = first.map_or(next, |(end, of)| end.saturating_sub(of.length.into()));
    let kept = first.min(next).saturating_sub(before);
    let kept = kept.min(bytes.len() as u64) as usize;
    let rest = List::default().extend(mem, bytes[kept..].iter().copied());
    let waits = List::default().extend(mem, waits.concat());
    let of = mem.edit(r);
    (of.rest, of.waits) = (rest, waits);
    (of.before, of.next) = (before + kept as u64, next);
    Ok(came)
}

/// What comes from now on goes by this initialization segment. `head`: what is kept of that.
fn begins(
    mem: &mut Mem,
    r: Ref<Buffer>,
    all: &[media::track::Track],
    head: &[u8],
    tells: &mut Tells,
) {
    let new = mem.edit(r);
    new.first = new.pieces;
    let number = new.first;
    for of in all {
        let codec = of.codec.clone();
        tells.has(|| Does::Head {
            head: number,
            codec,
        });
    }
    let kept = List::default().extend(mem, head.iter().copied());
    let new = mem.edit(r);
    (new.movie, new.flags) = (kept, new.flags | flag::BEGUN);
}

/// The same of WebM, whose frames say each for itself where they are. One that does not say how long it is waits for the next of its track, or for the end of its
/// cluster, and what comes behind it waits with it.
fn parses_webm(
    mem: &mut Mem,
    r: Ref<Buffer>,
    bytes: &[u8],
    tells: &mut Tells,
) -> Result<Came, String> {
    let mut came = Came::default();
    let of = mem.get(r);
    let (before, mut next) = (of.before, of.next);
    let head: Vec<u8> = of.movie.iter(mem).collect();
    let mut head = (!head.is_empty()).then(|| stream::head_of(&head));
    let words: Vec<u64> = of.progress.iter(mem).collect();
    let mut progress = Progress::of(&words);
    let waits: Vec<u64> = of.waits.iter(mem).collect();
    let waits = waits.as_chunks::<WAITS>().0.iter();
    let mut waits: Vec<(u64, (usize, Frame))> = waits.map(|of| (of[1], waited(*of))).collect();
    loop {
        let rest = &bytes[(next - before) as usize..];
        let is_open = !rest.is_empty() || progress.cluster.is_some_and(|of| of.end == Some(next));
        let found = match is_open {
            true => stream::next(&mut progress.cluster, head.as_ref(), rest, next),
            false => Ok(None),
        };
        let found = found.map_err(|of| of.0.unwrap_or_else(|| unparsed(mem.get(r))))?;
        let is_over = found.is_none();
        let (part, count) = found.unwrap_or((Part::End, 0));
        match part {
            Part::Other => {}
            Part::Head(of) => {
                let new = stream::head_of(&rest[of.clone()]);
                let all: Vec<_> = new.tracks.iter().map(|of| of.track.clone()).collect();
                if all.is_empty() {
                    return Err(unparsed(mem.get(r)));
                }
                initialized(mem, r, &all)?;
                begins(mem, r, &all, &rest[of], tells);
                came.begins = Some(new.duration);
                (head, progress.longest) = (Some(new), [0; 2]);
            }
            Part::Frame(of) => {
                let last = waits.iter_mut().rev().find(|(_, own)| own.0 == of.track);
                if let Some((_, (_, last))) = last.filter(|(_, own)| own.1.duration == OPEN) {
                    last.duration = of.shown - last.shown;
                }
                let frame = Frame {
                    decoded: of.shown,
                    shown: of.shown,
                    duration: of.duration.unwrap_or(OPEN),
                    length: of.bytes.len() as u32,
                    is_sync: of.is_sync,
                };
                waits.push((next + of.bytes.end as u64, (of.track, frame)));
            }
            Part::End => {
                let known = head.as_ref().map_or(&[][..], |of| &of.tracks);
                let given = progress.whole(known, &mut waits);
                if !given.is_empty() {
                    let delays: Vec<i64> = known.iter().map(|of| of.delay).collect();
                    enters(mem, r, given, (bytes, before), &delays, tells)?;
                    came.has_frames = true;
                }
            }
        }
        if is_over {
            break;
        }
        next += count as u64;
    }
    let first = waits
        .iter()
        .map(|(end, (_, of))| end - u64::from(of.length));
    let kept = first.min().unwrap_or(next).min(next) - before;
    let rest = List::default().extend(mem, bytes[kept as usize..].iter().copied());
    let words = waits.iter().flat_map(|(end, (track, of))| {
        let [a, b, c, d] = of.words();
        [*track as u64, *end, a, b, c, d]
    });
    let waits = List::default().extend(mem, words);
    puts_progress(mem, r, &progress);
    let of = mem.edit(r);
    (of.rest, of.waits) = (rest, waits);
    (of.before, of.next) = (before + kept, next);
    Ok(came)
}

fn waited(words: [u64; WAITS]) -> (usize, Frame) {
    let [at, _, frame @ ..] = words;
    (at as usize, Frame::of(frame))
}

/// The samples of a fragment as they wait for their bytes, in the order of those.
fn named(
    all: &[movie::Trak<'_>],
    found: Vec<(u32, Vec<media::track::Sample>)>,
) -> Vec<[u64; WAITS]> {
    let mut waits = Vec::new();
    for (id, samples) in found {
        let place = all.iter().position(|of| of.track.id == id);
        let place = place.expect("a track of the movie");
        let scale = all[place].track.scale;
        waits.extend(samples.iter().map(|of| {
            let frame = Frame {
                decoded: micros(of.decoded, scale),
                shown: micros(of.shown, scale),
                duration: micros(of.duration.into(), scale),
                length: of.length,
                is_sync: of.is_sync,
            };
            let [a, b, c, d] = frame.words();
            let end = of.at.saturating_add(of.length.into());
            [place as u64, end, a, b, c, d]
        }));
    }
    waits.sort_by_key(|of| of[1]);
    waits
}

/// Gives frames, each with the place of its track, to the track buffers. `delays`: how much earlier than a frame of each track begins what is made of it is heard.
fn enters(
    mem: &mut Mem,
    r: Ref<Buffer>,
    mut given: Vec<(u64, (usize, Frame))>,
    (bytes, before): (&[u8], u64),
    delays: &[i64],
    tells: &mut Tells,
) -> Result<(), String> {
    // Those of several tracks come in the order in which they are decoded.
    given.sort_by_key(|(_, (_, of))| of.decoded);
    let (ends, given): (Vec<u64>, Vec<(usize, Frame)>) = given.into_iter().unzip();
    let all = track_buffers(mem, r);
    let mut tracks = tracks_of(mem, &all);
    let of = mem.get(r);
    let (mut group, next) = (group(of), of.pieces);
    let known = |number| frames(mem, &all, number);
    let made = group.processes(&mut tracks, &given, next, &known)?;
    mem.edit(r).pieces += made.len() as u32;
    puts_group(mem, r, &group);
    let mut pieces: Vec<Vec<(u32, Value)>> = vec![Vec::new(); all.len()];
    let head = mem.get(r).first;
    for (number, made) in (next..).zip(made) {
        {
            let own = made.places.iter().flat_map(|place| {
                let (end, (_, of)) = (ends[*place as usize], &given[*place as usize]);
                let end = (end - before) as usize;
                &bytes[end - of.length as usize..end]
            });
            let shots = made.frames.iter();
            let delay = delays.get(made.track).copied().unwrap_or(0);
            let shots = shots.map(|of| Shot {
                shown: of.shown.saturating_sub(delay),
                duration: of.duration,
                length: of.length,
                is_sync: of.is_sync,
            });
            tells.has(|| Does::Piece {
                is_sound: !tracks[made.track].0,
                piece: number,
                head,
                bytes: own.copied().collect(),
                shots: shots.collect(),
            });
        }
        let words = made.frames.iter().flat_map(|of| of.words());
        let words = List::default().extend(mem, words);
        let (piece, new) = mem.make::<Piece>(0);
        new.frames = words;
        pieces[made.track].push((number, Value::handle::<{ tag::STATE }, _>(piece)));
    }
    for ((r, (_, track)), made) in all.iter().zip(&tracks).zip(pieces) {
        puts(mem, *r, track, made);
    }
    tells_line(mem, r, tells);
    Ok(())
}

/// The machine of the tasks: the object in `A`, what it does in `B`, with what in `C`, and the number of its turn in `D`.
pub fn run(s: &mut Step<'_, '_>) -> Next {
    /// Bytes that are copied for the work of one opcode.
    const COPIED: u64 = 64;
    let (r, what) = (s.object(A), s.at(B).as_int().expect("one of them"));
    if what == OPENS {
        super::opens(s.interpreter, s.mem, r);
        return Next::Return(Value::UNDEFINED);
    }
    let buffer = of(s.mem, r);
    if s.number(D) as u32 != s.mem.get(buffer).turn {
        return Next::Return(Value::UNDEFINED);
    }
    let given = s.at(C);
    let new = s.mem.edit(buffer);
    new.flags &= !(flag::UPDATING | flag::REMOVES);
    let parent = new.parent;
    if what == REMOVES {
        let range = *s.mem.get(Row::at(given)).cells;
        let at = |i| range.get(s.mem, i).and_then(Value::as_number);
        let [from, to] = [0, 1].map(|i| units(at(i).expect("a time")));
        edits(s.mem, buffer, |track, _, pieces| {
            track.remove(from, to, pieces);
        });
        let mut tells = Tells::new(s.interpreter);
        tells_line(s.mem, buffer, &mut tells);
        told(s.interpreter, s.mem, r, tells);
        fire(s.interpreter, s.mem, r, "update");
        fire(s.interpreter, s.mem, r, "updateend");
        let element = s.mem.get(super::of(s.mem, parent)).element;
        player::goes_on(s.interpreter, s.mem, element);
        return Next::Return(Value::UNDEFINED);
    }
    let new = given.as_handle::<{ tag::STATE }, Appended>();
    let new = s.mem.get(new.expect("what was appended"));
    let mut bytes: Vec<u8> = s.mem.get(buffer).rest.iter(s.mem).collect();
    bytes.extend(new.bytes.iter(s.mem));
    s.work.charge(bytes.len() as u64 / COPIED);
    let mut tells = Tells::new(s.interpreter);
    let came = match s.mem.get(buffer).flags & flag::WEBM {
        0 => parses(s.mem, buffer, &bytes, &mut tells),
        _ => parses_webm(s.mem, buffer, &bytes, &mut tells),
    };
    told(s.interpreter, s.mem, r, tells);
    match came {
        Ok(came) => {
            if came.begins.is_some() {
                takes_part(s.interpreter, s.mem, r);
            }
            fire(s.interpreter, s.mem, r, "update");
            fire(s.interpreter, s.mem, r, "updateend");
            if let Some(duration) = came.begins {
                super::begins(s.interpreter, s.mem, parent, duration);
            }
            if came.has_frames {
                let source = super::now(s.mem, super::of(s.mem, parent));
                let end = s.mem.get(buffer).group[1] as f64 / 1e6;
                if source.duration < end {
                    super::lasts(s.interpreter, s.mem, parent, end);
                }
                player::goes_on(s.interpreter, s.mem, source.element);
            }
        }
        // §3.5.3 Append Error.
        Err(why) => {
            resets(s.mem, buffer);
            fire(s.interpreter, s.mem, r, "error");
            fire(s.interpreter, s.mem, r, "updateend");
            super::ends(s.interpreter, s.mem, parent, &Ends::Append(&why));
        }
    }
    Next::Return(Value::UNDEFINED)
}

/// Tells the film what came to its pictures.
fn told(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, all: Tells) {
    let element = mem.get(source(mem, of(mem, r))).element;
    let mut all = all.0.unwrap_or_default();
    let is_its = [false, true].map(|is_sound| is_heard(mem, r, is_sound));
    all.retain(|does| match does {
        Does::Head { codec, .. } => is_its[usize::from(!codec.is_video())],
        Does::Piece { is_sound, .. } | Does::Line { is_sound, .. } => {
            is_its[usize::from(*is_sound)]
        }
        _ => true,
    });
    if !all.is_empty() {
        player::appended(interpreter, mem, element, all);
    }
}

/// It is one of `activeSourceBuffers` from its first initialization segment on.
fn takes_part(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) {
    let source = super::now(mem, source(mem, of(mem, r)));
    let active = super::members(mem, source.active);
    if active.contains(&r) {
        return;
    }
    // §4.1: in the order of `sourceBuffers`.
    let mut all = super::members(mem, source.all);
    all.retain(|of| *of == r || active.contains(of));
    super::has(mem, source.active, &all);
    fire(interpreter, mem, source.active, "addsourcebuffer");
}

type Both = (Ref<Object>, Ref<Buffer>);

/// The object and its state, if its MediaSource has it still.
fn kept(call: &mut Call<'_, '_>) -> Result<Both, Stop> {
    let r = call.this_node();
    let buffer = of(call.mem, r);
    if call.mem.get(buffer).parent.is_none() {
        let why = "This SourceBuffer has been removed from the parent media source.";
        return Err(exception::throw(call, "InvalidStateError", why));
    }
    Ok((r, buffer))
}

/// The same, if it does nothing.
fn still(call: &mut Call<'_, '_>) -> Result<Both, Stop> {
    let (r, buffer) = kept(call)?;
    if call.mem.get(buffer).flags & flag::UPDATING != 0 {
        let why = "This SourceBuffer is still processing an 'appendBuffer' or 'remove' operation.";
        return Err(exception::throw(call, "InvalidStateError", why));
    }
    Ok((r, buffer))
}

/// Its state for `what`, which changes only between two segments.
fn between(call: &mut Call<'_, '_>, what: &str) -> Result<Ref<Buffer>, Stop> {
    let (_, buffer) = still(call)?;
    let parent = call.mem.get(buffer).parent;
    super::opens_again(call.interpreter, call.mem, parent);
    let of = call.mem.get(buffer);
    let is_in = of.flags & flag::WEBM != 0 && of.progress.get(call.mem, 0) == Some(1);
    if is_in || !of.waits.is_empty() {
        let why = format!(
            "The {what} may not be set while the SourceBuffer's append state is 'PARSING_MEDIA_SEGMENT'."
        );
        return Err(exception::throw(call, "InvalidStateError", &why));
    }
    Ok(buffer)
}

/// Begins to do something, for which `what` stands.
fn updates(call: &mut Call<'_, '_>, r: Ref<Object>, what: i32, with: Value) {
    let new = call.mem.edit(of(call.mem, r));
    new.flags |= flag::UPDATING | if what == REMOVES { flag::REMOVES } else { 0 };
    new.turn += 1;
    let turn = Value::number(new.turn.into());
    fire(call.interpreter, call.mem, r, "updatestart");
    let given = [Value::object(r), Value::int(what), with, turn];
    let machine = web(call.interpreter.store).media_source;
    tasks::queue(call.interpreter, call.mem, machine, given);
}

/// §3.5.5 Prepare Append and §3.5.6 Coded Frame Eviction: whether so many bytes more have room.
fn makes_room(call: &mut Call<'_, '_>, buffer: Ref<Buffer>, count: u64) -> bool {
    let most = |is_video| if is_video { MOST_VIDEO } else { MOST_SOUND };
    let all = tracks_of(call.mem, &track_buffers(call.mem, buffer));
    let is_full = |(is_video, of): &(bool, Track)| of.size() + count > most(*is_video);
    if !all.iter().any(is_full) {
        return true;
    }
    let element = call.mem.get(source(call.mem, buffer)).element;
    let now = units(player::position(call.interpreter, call.mem, element));
    let mut has_room = true;
    edits(call.mem, buffer, |track, is_video, pieces| {
        let over = (track.size() + count).saturating_sub(most(is_video));
        if over > 0 {
            track.frees(over, now, pieces);
        }
        has_room &= track.size() + count <= most(is_video);
    });
    has_room
}

fn number(call: &Call<'_, '_>, i: usize) -> f64 {
    call.given(i).as_number().expect("a double")
}

fn get<'a>(call: &'a Call<'_, '_>) -> &'a Buffer {
    call.mem.get(of(call.mem, call.this_node()))
}

pub const MEMBERS: &[Built] = &[
    does("updating", |call| {
        let is_updating = is_updating(call.mem, call.this_node());
        Ok(Value::boolean(is_updating))
    }),
    does("buffered", |call| {
        let (r, _) = kept(call)?;
        let ranges = ranges(call.mem, r);
        Ok(player::ranges_of(call, &ranges))
    }),
    attribute(
        "mode",
        |call| {
            let mode = match get(call).flags & flag::SEQUENCE {
                0 => "segments",
                _ => "sequence",
            };
            Ok(Value::name(call.store().name(mode).0))
        },
        |call| {
            let is_sequence = call.given(0) == Value::name(call.store().name("sequence").0);
            let buffer = between(call, "mode")?;
            let of = call.mem.edit(buffer);
            if is_sequence {
                of.group[0] = of.group[1];
                of.flags |= flag::SEQUENCE;
            } else if of.flags & flag::SEQUENCE != 0 {
                of.flags = of.flags & !flag::SEQUENCE | flag::GROUP;
            }
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "timestampOffset",
        |call| Ok(Value::number(get(call).offset)),
        |call| {
            let offset = number(call, 0);
            let buffer = between(call, "timestamp offset")?;
            let of = call.mem.edit(buffer);
            of.offset = offset;
            if of.flags & flag::SEQUENCE != 0 {
                of.group[0] = units(offset);
            }
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "appendWindowStart",
        |call| Ok(Value::number(get(call).window[0])),
        |call| {
            let start = number(call, 0);
            let (_, buffer) = still(call)?;
            let end = call.mem.get(buffer).window[1];
            if start < 0.0 || start >= end {
                let [start, end] = [start, end].map(|at| shown(call, at));
                let why = format!("The value provided ({start}) is outside the range (0, {end}].");
                return Err(type_error(call, &why));
            }
            call.mem.edit(buffer).window[0] = start;
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "appendWindowEnd",
        |call| Ok(Value::number(get(call).window[1])),
        |call| {
            let end = number(call, 0);
            let (_, buffer) = still(call)?;
            if end.is_nan() {
                return Err(type_error(call, "The provided double value is non-finite."));
            }
            let start = call.mem.get(buffer).window[0];
            if end <= start {
                let [start, end] = [start, end].map(|at| shown(call, at));
                let why = format!(
                    "The value provided ({end}) is less than or equal to the minimum bound ({start})."
                );
                return Err(type_error(call, &why));
            }
            call.mem.edit(buffer).window[1] = end;
            Ok(Value::UNDEFINED)
        },
    ),
    does("appendBuffer", |call| {
        let bytes = encoding::bytes_of(call.mem, call.given(0));
        let (r, buffer) = still(call)?;
        let element = call.mem.get(source(call.mem, buffer)).element;
        if player::is_broken(call.interpreter, call.mem, element) {
            let why = "The HTMLMediaElement.error attribute is not null.";
            return Err(exception::throw(call, "InvalidStateError", why));
        }
        let parent = call.mem.get(buffer).parent;
        super::opens_again(call.interpreter, call.mem, parent);
        if !makes_room(call, buffer, bytes.len() as u64) {
            let why =
                "The SourceBuffer is full, and cannot free space to append additional buffers.";
            return Err(exception::throw(call, "QuotaExceededError", why));
        }
        let bytes = List::default().extend(call.mem, bytes);
        let (new, of) = call.mem.make::<Appended>(0);
        of.bytes = bytes;
        updates(call, r, APPENDS, Value::handle::<{ tag::STATE }, _>(new));
        Ok(Value::UNDEFINED)
    }),
    does("abort", |call| {
        let (r, buffer) = kept(call)?;
        if call.mem.get(source(call.mem, buffer)).state != super::OPEN {
            let why = "The parent media source's readyState is not 'open'.";
            return Err(exception::throw(call, "InvalidStateError", why));
        }
        if call.mem.get(buffer).flags & flag::REMOVES != 0 {
            let why = "Aborting asynchronous remove() operation is disallowed.";
            return Err(exception::throw(call, "InvalidStateError", why));
        }
        stops(call.interpreter, call.mem, r);
        resets(call.mem, buffer);
        call.mem.edit(buffer).window = [0.0, f64::INFINITY];
        Ok(Value::UNDEFINED)
    }),
    does("changeType", |call| {
        let given = text::whole(call.store(), call.mem, call.given(0)).to_string();
        if given.is_empty() {
            return Err(type_error(call, "The type provided is empty"));
        }
        let (_, buffer) = still(call)?;
        let Some((container, kinds)) = super::taken(call, &given) else {
            let why = format!("Changing to the type provided ('{given}') is not supported.");
            return Err(exception::throw(call, "NotSupportedError", &why));
        };
        let parent = call.mem.get(buffer).parent;
        super::opens_again(call.interpreter, call.mem, parent);
        resets(call.mem, buffer);
        names(call.mem, buffer, container, &kinds);
        Ok(Value::UNDEFINED)
    }),
    does("remove", |call| {
        let [from, to] = [number(call, 0), number(call, 1)];
        let (r, buffer) = still(call)?;
        let duration = call.mem.get(source(call.mem, buffer)).duration;
        if from < 0.0 || duration.is_nan() || from > duration {
            let [from, end] = [from, duration].map(|at| shown(call, at));
            let why = format!("The start provided ({from}) is outside the range (0, {end}).");
            return Err(type_error(call, &why));
        }
        if to <= from || to.is_nan() {
            let [from, to] = [from, to].map(|at| shown(call, at));
            let why = format!(
                "The end value provided ({to}) must be greater than the start value provided ({from})."
            );
            return Err(type_error(call, &why));
        }
        let parent = call.mem.get(buffer).parent;
        super::opens_again(call.interpreter, call.mem, parent);
        let range = List::default().extend(call.mem, [from, to].map(Value::number));
        let range = Row::value(Row::of(call.mem, range));
        updates(call, r, REMOVES, range);
        Ok(Value::UNDEFINED)
    }),
];
