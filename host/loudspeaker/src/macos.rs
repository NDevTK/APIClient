//! The device that macOS has for sound, by a queue of Audio Queue Services, which goes to another device by itself where the person chooses one: AudioToolbox/AudioQueue.h and
//! CoreAudioTypes/CoreAudioBaseTypes.h have what is declared here.
//!
//! Residual. Not covered: how long the device itself takes behind the queue. The next diff builds: kAudioDevicePropertyLatency of the queue's device, added to `when`. Absence shows as:
//! sound behind its picture by that much, which a wireless device has most of.

use std::ffi::c_void;
use std::ptr::{NonNull, null, null_mut};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use sound::Pair;

const RATE: u32 = 48_000;
/// How many buffers it has, and how many samples stand in each.
const BUFFERS: usize = 4;
const EACH: usize = RATE as usize / 100;
const PATIENCE: Duration = Duration::from_secs(5);

/// AudioStreamBasicDescription.
#[repr(C)]
struct Format {
    rate: f64,
    id: u32,
    flags: u32,
    bytes_a_packet: u32,
    frames_a_packet: u32,
    bytes_a_frame: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

/// AudioQueueBuffer.
#[repr(C)]
struct Buffer {
    room: u32,
    data: *mut Pair,
    size: u32,
    user: *mut c_void,
    packets: u32,
    descriptions: *mut c_void,
    count: u32,
}

/// AudioTimeStamp.
#[repr(C)]
#[derive(Default)]
struct TimeStamp {
    sample: f64,
    host: u64,
    pace: f64,
    word: u64,
    smpte: [u32; 6],
    flags: u32,
    reserved: u32,
}

type Queue = *mut c_void;
type Status = i32;

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewOutput(
        format: *const Format,
        has_played: unsafe extern "C" fn(user: *mut c_void, Queue, *mut Buffer),
        user: *mut c_void,
        run_loop: *const c_void,
        mode: *const c_void,
        flags: u32,
        to: *mut Queue,
    ) -> Status;
    fn AudioQueueAllocateBuffer(queue: Queue, size: u32, to: *mut *mut Buffer) -> Status;
    fn AudioQueueEnqueueBuffer(
        queue: Queue,
        buffer: *mut Buffer,
        packets: u32,
        descriptions: *const c_void,
    ) -> Status;
    fn AudioQueueStart(queue: Queue, at: *const TimeStamp) -> Status;
    fn AudioQueueGetCurrentTime(
        queue: Queue,
        line: *const c_void,
        to: *mut TimeStamp,
        is_broken: *mut u8,
    ) -> Status;
    fn AudioQueueDispose(queue: Queue, at_once: u8) -> Status;
}

/// A buffer that the queue has played, on its way from the queue's thread to that which fills it.
struct Played(NonNull<Buffer>);

// SAFETY: whoever has it is the only one that does: the queue gives it back when it has played it, and is given it when it is full.
unsafe impl Send for Played {}

unsafe extern "C" fn has_played(user: *mut c_void, _: Queue, buffer: *mut Buffer) {
    // SAFETY: `open` gave the sender, which lives until the queue has been disposed of.
    let sender = unsafe { &*user.cast::<Sender<Played>>() };
    if let Some(buffer) = NonNull::new(buffer) {
        // Nobody listens any more while it is disposed of.
        let _ = sender.send(Played(buffer));
    }
}

pub struct AudioQueue {
    queue: Queue,
    played: Receiver<Played>,
    /// What the queue's thread sends by.
    _sends: Box<Sender<Played>>,
    fills: Option<Played>,
    had: u64,
    has_begun: bool,
}

impl Drop for AudioQueue {
    fn drop(&mut self) {
        // SAFETY: it is this one's own. It plays nothing and calls nobody once this returns, and its buffers go with it.
        unsafe { AudioQueueDispose(self.queue, 1) };
    }
}

fn is_done(what: &str, of: Status) -> Result<(), String> {
    if of != 0 {
        return Err(format!("{what} says {of}"));
    }
    Ok(())
}

pub fn open() -> Result<AudioQueue, String> {
    /// kAudioFormatLinearPCM, and kAudioFormatFlagIsFloat with kAudioFormatFlagIsPacked.
    const PLAIN: u32 = u32::from_be_bytes(*b"lpcm");
    const FLOATS: u32 = 1 | 8;
    let frame = size_of::<Pair>() as u32;
    let format = Format {
        rate: f64::from(RATE),
        id: PLAIN,
        flags: FLOATS,
        bytes_a_packet: frame,
        frames_a_packet: 1,
        bytes_a_frame: frame,
        channels: 2,
        bits: 32,
        reserved: 0,
    };
    let (sender, played) = channel();
    let sends = Box::new(sender);
    let user = (&raw const *sends).cast_mut().cast();
    let mut queue = null_mut();
    // SAFETY: the format is read before it returns; `sends` stands where it is as long as the queue is there; without a run loop it calls from a thread of its own.
    is_done("AudioQueueNewOutput", unsafe {
        AudioQueueNewOutput(&format, has_played, user, null(), null(), 0, &mut queue)
    })?;
    let own = AudioQueue {
        queue,
        played,
        _sends: sends,
        fills: None,
        had: 0,
        has_begun: false,
    };
    for _ in 0..BUFFERS {
        let mut buffer = null_mut();
        // SAFETY: it writes where a buffer of the queue's stands.
        is_done("AudioQueueAllocateBuffer", unsafe {
            AudioQueueAllocateBuffer(own.queue, EACH as u32 * frame, &mut buffer)
        })?;
        let buffer = NonNull::new(buffer).ok_or("AudioQueueAllocateBuffer gives nothing")?;
        // Each is empty, as one is that has been played.
        own._sends.send(Played(buffer)).expect("`own` listens");
    }
    Ok(own)
}

impl AudioQueue {
    /// When the next sample will be heard.
    fn when(&self) -> Instant {
        let mut time = TimeStamp::default();
        // SAFETY: it writes the time and nothing else.
        let of = unsafe { AudioQueueGetCurrentTime(self.queue, null(), &mut time, null_mut()) };
        // It has no time before it has begun.
        let played = if of == 0 { time.sample.max(0.0) } else { 0.0 };
        let left = (self.had as f64 - played) / f64::from(RATE);
        Instant::now() + Duration::from_secs_f64(left.clamp(0.0, 10.0))
    }
}

impl super::Device for AudioQueue {
    fn rate(&self) -> u32 {
        RATE
    }

    fn wants(&mut self) -> Result<Option<(usize, Instant)>, String> {
        let own = self.played.recv_timeout(PATIENCE);
        self.fills = Some(own.map_err(|_| "the device plays nothing".to_owned())?);
        Ok(Some((EACH, self.when())))
    }

    fn takes(&mut self, samples: &[Pair]) -> Result<(), String> {
        let Played(buffer) = self.fills.take().expect("it wanted them");
        assert!(samples.len() <= EACH, "it wanted {EACH}");
        // SAFETY: the buffer is this one's until it is given back, and has room for as many.
        unsafe {
            let buffer = buffer.as_ptr();
            samples
                .as_ptr()
                .copy_to_nonoverlapping((*buffer).data, samples.len());
            (*buffer).size = size_of_val(samples) as u32;
        }
        // SAFETY: it is one of the queue's, is full, and is not touched before it comes back.
        is_done("AudioQueueEnqueueBuffer", unsafe {
            AudioQueueEnqueueBuffer(self.queue, buffer.as_ptr(), 0, null())
        })?;
        self.had += samples.len() as u64;
        if !self.has_begun && self.had >= (BUFFERS * EACH) as u64 {
            // SAFETY: the queue has what it plays first, and begins at once.
            is_done("AudioQueueStart", unsafe {
                AudioQueueStart(self.queue, null())
            })?;
            self.has_begun = true;
        }
        Ok(())
    }
}
