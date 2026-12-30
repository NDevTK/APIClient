//! The device that Windows has for sound, by WASAPI in the mode that shares it with other programs: Core Audio APIs, "Rendering a Stream" and "IAudioClock". Its interfaces stand here
//! as audioclient.h and mmdeviceapi.h have them, each a table of functions behind the three of IUnknown.

use std::ffi::c_void;
use std::marker::PhantomData;
use std::ptr::{NonNull, null, null_mut};
use std::time::{Duration, Instant};

use sound::Pair;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
    WaitForSingleObject,
};
use windows_sys::core::{GUID, HRESULT};

const RATE: u32 = 48_000;
/// How much the device has before it is heard, in the unit of a hundred nanoseconds.
const BEFORE: i64 = 400_000;
const PATIENCE: u32 = 5000;
/// How often is looked whether the person has chosen another device.
const LOOKS: Duration = Duration::from_secs(1);

const ENUMERATOR: GUID = GUID::from_u128(0xBCDE0395_E52F_467C_8E3D_C4579291692E);

/// An interface, by its own functions behind those of IUnknown.
trait Interface {
    const ID: GUID;
    type Own;
}

#[repr(C)]
struct Table<I: Interface> {
    query: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    keeps: unsafe extern "system" fn(*mut c_void) -> u32,
    lets_go: unsafe extern "system" fn(*mut c_void) -> u32,
    own: I::Own,
}

/// A thing of the system's with that interface, which is let go with this.
struct Com<I: Interface>(NonNull<*const Table<I>>, PhantomData<I>);

impl<I: Interface> Drop for Com<I> {
    fn drop(&mut self) {
        // SAFETY: this has one count of it, which `made` gave.
        unsafe { (self.table().lets_go)(self.this()) };
    }
}

impl<I: Interface> Com<I> {
    fn this(&self) -> *mut c_void {
        self.0.as_ptr().cast()
    }

    fn table(&self) -> &Table<I> {
        // SAFETY: the system gave it for the interface of `I::ID`, whose table begins what it points at and lives as long as it does.
        unsafe { &**self.0.as_ptr() }
    }

    /// What a function of the system's makes, which is given the interface and where it is to go.
    fn made(
        what: &str,
        makes: impl FnOnce(*const GUID, *mut *mut c_void) -> HRESULT,
    ) -> Result<Com<I>, String> {
        let mut own = null_mut();
        is_done(what, makes(&I::ID, &mut own))?;
        let own = NonNull::new(own.cast()).ok_or_else(|| format!("{what} gives nothing"))?;
        Ok(Com(own, PhantomData))
    }
}

fn is_done(what: &str, of: HRESULT) -> Result<(), String> {
    if of < 0 {
        return Err(format!("{what} says {of:#010x}"));
    }
    Ok(())
}

/// A function that is not called here.
type Other = *const c_void;
type This = *mut c_void;

struct Enumerator;
#[repr(C)]
struct OfEnumerator {
    enumerates: Other,
    default: unsafe extern "system" fn(This, flow: i32, role: i32, to: *mut *mut c_void) -> HRESULT,
}
impl Interface for Enumerator {
    const ID: GUID = GUID::from_u128(0xA95664D2_9614_4F35_A746_DE8DB63617E6);
    type Own = OfEnumerator;
}

struct Endpoint;
#[repr(C)]
struct OfEndpoint {
    activates: unsafe extern "system" fn(
        This,
        *const GUID,
        context: u32,
        *const c_void,
        to: *mut *mut c_void,
    ) -> HRESULT,
    opens_properties: Other,
    id: unsafe extern "system" fn(This, to: *mut *mut u16) -> HRESULT,
}
impl Interface for Endpoint {
    const ID: GUID = GUID::from_u128(0xD666063F_1587_4E43_81F1_B948E807363F);
    type Own = OfEndpoint;
}

#[repr(C, packed)]
struct Format {
    tag: u16,
    channels: u16,
    rate: u32,
    bytes_a_second: u32,
    bytes_a_frame: u16,
    bits: u16,
    more: u16,
}

struct Client;
#[repr(C)]
struct OfClient {
    begins: unsafe extern "system" fn(
        This,
        mode: i32,
        flags: u32,
        buffer: i64,
        period: i64,
        *const Format,
        session: *const GUID,
    ) -> HRESULT,
    size: unsafe extern "system" fn(This, to: *mut u32) -> HRESULT,
    latency: Other,
    padding: unsafe extern "system" fn(This, to: *mut u32) -> HRESULT,
    supports: Other,
    mix_format: Other,
    period: Other,
    starts: unsafe extern "system" fn(This) -> HRESULT,
    stops: unsafe extern "system" fn(This) -> HRESULT,
    resets: Other,
    has_event: unsafe extern "system" fn(This, HANDLE) -> HRESULT,
    service: unsafe extern "system" fn(This, *const GUID, to: *mut *mut c_void) -> HRESULT,
}
impl Interface for Client {
    const ID: GUID = GUID::from_u128(0x1CB9AD4C_DBFA_4C32_B178_C2F568A703B2);
    type Own = OfClient;
}

struct Render;
#[repr(C)]
struct OfRender {
    buffer: unsafe extern "system" fn(This, frames: u32, to: *mut *mut Pair) -> HRESULT,
    is_full: unsafe extern "system" fn(This, frames: u32, flags: u32) -> HRESULT,
}
impl Interface for Render {
    const ID: GUID = GUID::from_u128(0xF294ACFC_3146_4483_A7BF_ADDCA7C260E2);
    type Own = OfRender;
}

struct Clock;
#[repr(C)]
struct OfClock {
    frequency: unsafe extern "system" fn(This, to: *mut u64) -> HRESULT,
    position: unsafe extern "system" fn(This, to: *mut u64, at: *mut u64) -> HRESULT,
}
impl Interface for Clock {
    const ID: GUID = GUID::from_u128(0xCD63314F_3FBA_4A1B_812C_EF96358728E7);
    type Own = OfClock;
}

/// The thread's use of COM, which ends behind all that it has of it.
struct Apartment;

impl Apartment {
    fn new() -> Result<Apartment, String> {
        // SAFETY: it takes no memory of ours, and this thread uses COM for nothing else.
        let own = unsafe { CoInitializeEx(null(), COINIT_MULTITHREADED as u32) };
        is_done("CoInitializeEx", own).map(|()| Apartment)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: `new` began it on this thread, which has nothing of it any more.
        unsafe { CoUninitialize() };
    }
}

/// What the system signals when it wants more.
struct Event(HANDLE);

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: it is this one's own.
        unsafe { CloseHandle(self.0) };
    }
}

pub struct Wasapi {
    clock: Com<Clock>,
    render: Com<Render>,
    client: Com<Client>,
    enumerator: Com<Enumerator>,
    /// The name of the device that this is of, and when it was looked at whether that is still the one to be heard.
    name: Vec<u16>,
    looked: Instant,
    event: Event,
    /// How many samples it takes, and how many it had.
    size: u32,
    had: u64,
    /// The units of its own clock in a second.
    frequency: u64,
    /// Behind all that is of it, as fields are let go in the order that they stand in.
    _apartment: Apartment,
}

impl Drop for Wasapi {
    fn drop(&mut self) {
        // SAFETY: it is a client that was started. One whose device has gone says so, which changes nothing.
        unsafe { (self.client.table().own.stops)(self.client.this()) };
    }
}

fn default(of: &Com<Enumerator>) -> Result<Com<Endpoint>, String> {
    /// eRender and eConsole of mmdeviceapi.h.
    const RENDER: i32 = 0;
    const CONSOLE: i32 = 0;
    // SAFETY: it writes an endpoint where it is told to.
    let own = |_, to| unsafe { (of.table().own.default)(of.this(), RENDER, CONSOLE, to) };
    Com::made("GetDefaultAudioEndpoint", own)
}

fn name(of: &Com<Endpoint>) -> Result<Vec<u16>, String> {
    let mut own = null_mut();
    // SAFETY: it writes where the name stands, which is this one's to free.
    is_done("IMMDevice::GetId", unsafe {
        (of.table().own.id)(of.this(), &mut own)
    })?;
    let mut name = Vec::new();
    // SAFETY: it ends in a zero, and is read up to that; and is freed as it was made.
    unsafe {
        while *own.add(name.len()) != 0 {
            name.push(*own.add(name.len()));
        }
        CoTaskMemFree(own.cast());
    }
    Ok(name)
}

pub fn open() -> Result<Wasapi, String> {
    // SAFETY: it is this thread, which does nothing but this, and little of that. Where it may not, it goes on as it was.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    let apartment = Apartment::new()?;
    // SAFETY: it writes what it makes where it is told to.
    let enumerator = Com::<Enumerator>::made("MMDeviceEnumerator", |id, to| unsafe {
        CoCreateInstance(&ENUMERATOR, null_mut(), CLSCTX_ALL, id, to)
    })?;
    let endpoint = default(&enumerator)?;
    // SAFETY: as above.
    let client = Com::<Client>::made("IMMDevice::Activate", |id, to| unsafe {
        (endpoint.table().own.activates)(endpoint.this(), id, CLSCTX_ALL, null(), to)
    })?;
    /// WAVE_FORMAT_IEEE_FLOAT of mmreg.h.
    const FLOATS: u16 = 3;
    let format = Format {
        tag: FLOATS,
        channels: 2,
        rate: RATE,
        bytes_a_second: RATE * size_of::<Pair>() as u32,
        bytes_a_frame: size_of::<Pair>() as u16,
        bits: 32,
        more: 0,
    };
    /// AUDCLNT_SHAREMODE_SHARED, and AUDCLNT_STREAMFLAGS_EVENTCALLBACK, _AUTOCONVERTPCM and _SRC_DEFAULT_QUALITY of audiosessiontypes.h.
    const SHARED: i32 = 0;
    const FLAGS: u32 = 0x0004_0000 | 0x8000_0000 | 0x0800_0000;
    // SAFETY: the format is one of WAVEFORMATEX with nothing behind it, and is read before it returns.
    let begun = unsafe {
        (client.table().own.begins)(client.this(), SHARED, FLAGS, BEFORE, 0, &format, null())
    };
    is_done("IAudioClient::Initialize", begun)?;
    // SAFETY: it is an event of nobody else's, which is not set and is unset by who waits for it.
    let event = Event(unsafe { CreateEventW(null(), 0, 0, null()) });
    if event.0.is_null() {
        return Err("CreateEventW gives nothing".to_owned());
    }
    // SAFETY: the event lives as long as the client does, whose field stands before it.
    is_done("IAudioClient::SetEventHandle", unsafe {
        (client.table().own.has_event)(client.this(), event.0)
    })?;
    let mut size = 0;
    // SAFETY: it writes one number.
    is_done("IAudioClient::GetBufferSize", unsafe {
        (client.table().own.size)(client.this(), &mut size)
    })?;
    // SAFETY: it writes the interface where it is told to.
    let service = |id, to| unsafe { (client.table().own.service)(client.this(), id, to) };
    let render = Com::<Render>::made("IAudioRenderClient", service)?;
    let clock = Com::<Clock>::made("IAudioClock", service)?;
    let mut frequency = 0;
    // SAFETY: it writes one number.
    is_done("IAudioClock::GetFrequency", unsafe {
        (clock.table().own.frequency)(clock.this(), &mut frequency)
    })?;
    let own = Wasapi {
        name: name(&endpoint)?,
        looked: Instant::now(),
        clock,
        render,
        client,
        enumerator,
        event,
        size,
        had: 0,
        frequency: frequency.max(1),
        _apartment: apartment,
    };
    // SAFETY: it has its format and its event.
    is_done("IAudioClient::Start", unsafe {
        (own.client.table().own.starts)(own.client.this())
    })?;
    Ok(own)
}

impl Wasapi {
    /// When the next sample will be heard.
    fn when(&self) -> Result<Instant, String> {
        let (mut position, mut at) = (0, 0);
        // SAFETY: it writes two numbers.
        is_done("IAudioClock::GetPosition", unsafe {
            (self.clock.table().own.position)(self.clock.this(), &mut position, &mut at)
        })?;
        let (mut count, mut a_second) = (0, 1);
        // SAFETY: each writes one number.
        unsafe {
            QueryPerformanceCounter(&mut count);
            QueryPerformanceFrequency(&mut a_second);
        }
        let now = Instant::now();
        // The position is one of a little before, which it says in hundreds of nanoseconds of that counter.
        let old = (count as f64 / a_second as f64 - at as f64 / 1e7).clamp(0.0, 0.1);
        let left = self.had as f64 / f64::from(RATE) - position as f64 / self.frequency as f64;
        Ok(now + Duration::from_secs_f64((left - old).clamp(0.0, 10.0)))
    }
}

impl super::Device for Wasapi {
    fn rate(&self) -> u32 {
        RATE
    }

    fn wants(&mut self) -> Result<Option<(usize, Instant)>, String> {
        loop {
            if self.looked.elapsed() > LOOKS {
                self.looked = Instant::now();
                if name(&default(&self.enumerator)?)? != self.name {
                    return Ok(None);
                }
            }
            let mut padding = 0;
            // SAFETY: it writes one number.
            is_done("IAudioClient::GetCurrentPadding", unsafe {
                (self.client.table().own.padding)(self.client.this(), &mut padding)
            })?;
            let count = self.size.saturating_sub(padding);
            if count > 0 {
                return Ok(Some((count as usize, self.when()?)));
            }
            // SAFETY: the event is this one's own.
            if unsafe { WaitForSingleObject(self.event.0, PATIENCE) } != WAIT_OBJECT_0 {
                return Err("the device wants nothing".to_owned());
            }
        }
    }

    fn takes(&mut self, samples: &[Pair]) -> Result<(), String> {
        let count = samples.len() as u32;
        let mut to: *mut Pair = null_mut();
        // SAFETY: it writes where so many samples may stand, which `wants` said that there is room for.
        is_done("IAudioRenderClient::GetBuffer", unsafe {
            (self.render.table().own.buffer)(self.render.this(), count, &mut to)
        })?;
        if to.is_null() {
            return Err("IAudioRenderClient::GetBuffer gives nothing".to_owned());
        }
        // SAFETY: that room is of `count` samples and nobody else's until it is said to be full.
        unsafe { samples.as_ptr().copy_to_nonoverlapping(to, samples.len()) };
        // SAFETY: it had as many.
        is_done("IAudioRenderClient::ReleaseBuffer", unsafe {
            (self.render.table().own.is_full)(self.render.this(), count, 0)
        })?;
        self.had += u64::from(count);
        Ok(())
    }
}
