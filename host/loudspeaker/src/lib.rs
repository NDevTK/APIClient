//! The way out of all sound. Each page's process writes its own by the moments of the page's clock (messages/src/sounds.rs), and a thread here reads that of the moment that the
//! system's device is at, brings it to the pace of that, and gives it the sum.
//!
//! What a process writes is a stranger's: any bits are a sample, and one that is no number, or louder than there is, is made one that is.

mod mix;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(target_os = "linux")]
#[path = "pulse.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use apiclient_sandbox::region::Region;
use mix::Source;

/// The system's device for sound, while it is open. It has samples of 32 bits of two channels.
trait Device {
    /// Samples a second.
    fn rate(&self) -> u32;

    /// Waits until it wants more: how many samples, and when the first of them will be heard. None where another device is the one to be heard now.
    fn wants(&mut self) -> Result<Option<(usize, Instant)>, String>;

    /// What it wanted.
    fn takes(&mut self, samples: &[sound::Pair]) -> Result<(), String>;
}

/// How long it stays open with nothing to be heard.
const QUIET: Duration = Duration::from_secs(3);
/// How long the system is left alone that has no device.
const LATER: Duration = Duration::from_secs(5);

type Sources = Arc<Mutex<Vec<Source>>>;

/// That of the browser. It is silent, and nothing is asked of the system, until something is to be heard.
pub struct Loudspeaker {
    sources: Sources,
    last: u64,
    wakes: Sender<()>,
}

/// The place of a process among those that are heard. It is not heard any more once this has gone.
pub struct Heard {
    id: u64,
    sources: Sources,
    state: Arc<State>,
}

/// What this side and the thread say each other of one.
#[derive(Default)]
struct State {
    is_silent: AtomicBool,
    is_loud: AtomicBool,
}

impl Heard {
    /// Lets nothing of it be heard, or again what there is, whatever the process does.
    pub fn silences(&self, is_silent: bool) {
        self.state.is_silent.store(is_silent, Ordering::Relaxed);
    }

    /// Whether something was heard of it a moment ago.
    pub fn is_loud(&self) -> bool {
        self.state.is_loud.load(Ordering::Relaxed)
    }
}

impl Drop for Heard {
    fn drop(&mut self) {
        locked(&self.sources).retain(|of| of.id() != self.id);
    }
}

impl Loudspeaker {
    /// `tells` is called, on the loudspeaker's own thread, where `Heard::is_loud` becomes another for any.
    pub fn new(tells: impl Fn() + Send + 'static) -> Loudspeaker {
        let sources = Sources::default();
        let (wakes, woken) = channel();
        let own = sources.clone();
        let thread = std::thread::Builder::new().name("loudspeaker".to_owned());
        let plays = move || {
            apiclient_sandbox::platform::goes_first();
            plays(&own, &woken, system::open, &tells);
        };
        thread.spawn(plays).expect("a thread");
        Loudspeaker {
            sources,
            last: 0,
            wakes,
        }
    }

    /// Has the sound of a process in it, whose page's clock began then.
    pub fn hears(&mut self, memory: Arc<Region>, began: Instant) -> Heard {
        self.last += 1;
        let state = Arc::<State>::default();
        let source = Source::new(self.last, memory, began, state.clone());
        locked(&self.sources).push(source);
        Heard {
            id: self.last,
            sources: self.sources.clone(),
            state,
        }
    }

    /// Something may be heard from now on.
    pub fn wakes(&self) {
        let is_there = self.wakes.send(()).is_ok();
        assert!(is_there, "its thread does not end");
    }
}

fn locked(sources: &Sources) -> std::sync::MutexGuard<'_, Vec<Source>> {
    sources.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What follows on a device that was heard.
enum Then {
    Nothing,
    /// The person has chosen another one.
    Another,
}

fn plays<D: Device>(
    sources: &Sources,
    woken: &Receiver<()>,
    open: impl Fn() -> Result<D, String>,
    tells: &dyn Fn(),
) {
    let mut told = String::new();
    while woken.recv().is_ok() {
        while woken.try_recv().is_ok() {}
        loop {
            let then = open().and_then(|mut device| lets_hear(sources, &mut device, tells));
            // Nothing is heard with no device.
            if locked(sources)
                .iter_mut()
                .fold(false, |is, of| of.is_other(None) | is)
            {
                tells();
            }
            match then {
                Ok(Then::Nothing) => break,
                Ok(Then::Another) => continue,
                // Once of each reason: a machine without a device has none for each sound.
                Err(why) if why != told => {
                    eprintln!("[host] @NOSOUND {why}");
                    told = why;
                }
                Err(_) => {}
            }
            std::thread::sleep(LATER);
            let now = Instant::now();
            if !locked(sources).iter().any(|of| of.has_some(now)) {
                break;
            }
        }
    }
}

/// Until nothing is heard for a while.
fn lets_hear(
    sources: &Sources,
    device: &mut impl Device,
    tells: &dyn Fn(),
) -> Result<Then, String> {
    let mut last = Instant::now();
    let mut samples = Vec::new();
    loop {
        let Some((count, at)) = device.wants()? else {
            return Ok(Then::Another);
        };
        samples.clear();
        samples.resize(count, [0.0; 2]);
        let (mut is_heard, mut is_other) = (false, false);
        for source in &mut *locked(sources) {
            is_heard |= source.adds(at, device.rate(), &mut samples);
            is_other |= source.is_other(Some(Instant::now()));
        }
        if is_other {
            tells();
        }
        for sample in &mut samples {
            *sample = sample.map(|of| {
                if of.is_nan() {
                    0.0
                } else {
                    of.clamp(-1.0, 1.0)
                }
            });
        }
        device.takes(&samples)?;
        if is_heard {
            last = Instant::now();
        } else if last.elapsed() > QUIET {
            return Ok(Then::Nothing);
        }
    }
}
