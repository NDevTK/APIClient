//! What other programs drag over the windows on Windows (OLE, "IDropTarget"), as Chromium's ui/base/dragdrop/drop_target_win.cc has it, in place of
//! winit's, which knows files alone. OLE calls on the thread of the loop, which is told what it says as any other thread tells it.

use std::ffi::{OsString, c_void};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use windows_sys::Win32::Foundation::{E_NOINTERFACE, HGLOBAL, HWND, POINT, POINTL, S_OK};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL};
use windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows_sys::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE,
    OleInitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows_sys::Win32::UI::Shell::{CFSTR_INETURLW, DragQueryFileW};
use windows_sys::core::{GUID, HRESULT};

use crate::clipboard::{Blocks, MOST, contents, units};
use crate::drag_over::{self, Carried, Does, Said, Tells, effect};

const IUNKNOWN: GUID = GUID::from_u128(0x0000_0000_0000_0000_c000_0000_0000_0046);
const IDROPTARGET: GUID = GUID::from_u128(0x0000_0122_0000_0000_c000_0000_0000_0046);

/// How many files a drag has, of which nobody drops more.
const FILES: u32 = 1 << 12;

static TELLS: OnceLock<Tells> = OnceLock::new();

/// The loop hears of the drags. It is called on its thread.
pub fn follow(tells: Tells) {
    let is_first = TELLS.set(tells).is_ok();
    debug_assert!(is_first, "a process has one event loop");
    // SAFETY: it takes nothing. OLE is this thread's until the process ends.
    let made = unsafe { OleInitialize(null_mut()) };
    if made < 0 {
        eprintln!("[window] nothing can be dropped here: OLE says {made:#x}");
    }
}

/// `IDropTarget`: the methods of `IUnknown`, and its own.
#[repr(C)]
struct Methods {
    query: unsafe extern "system" fn(*mut Target, *const GUID, *mut *mut c_void) -> HRESULT,
    holds: unsafe extern "system" fn(*mut Target) -> u32,
    lets_go: unsafe extern "system" fn(*mut Target) -> u32,
    enters: unsafe extern "system" fn(
        *mut Target,
        *mut c_void,
        u32,
        POINTL,
        *mut DROPEFFECT,
    ) -> HRESULT,
    moves: unsafe extern "system" fn(*mut Target, u32, POINTL, *mut DROPEFFECT) -> HRESULT,
    leaves: unsafe extern "system" fn(*mut Target) -> HRESULT,
    falls: unsafe extern "system" fn(
        *mut Target,
        *mut c_void,
        u32,
        POINTL,
        *mut DROPEFFECT,
    ) -> HRESULT,
}

static METHODS: Methods = Methods {
    query,
    holds,
    lets_go,
    enters,
    moves,
    leaves,
    falls,
};

#[repr(C)]
struct Target {
    methods: &'static Methods,
    count: AtomicU32,
    window: usize,
}

/// A window that things are dropped on, until this is dropped, which is before the window closes.
pub struct Drops(HWND);

impl Drops {
    pub fn on(window: usize) -> Option<Drops> {
        let target = Box::into_raw(Box::new(Target {
            methods: &METHODS,
            count: AtomicU32::new(1),
            window,
        }));
        let hwnd = window as HWND;
        // SAFETY: the window is this thread's, and the target is as its interface has it. OLE holds it for itself, and what is held here goes.
        let made = unsafe {
            let made = RegisterDragDrop(hwnd, target.cast());
            lets_go(target);
            made
        };
        if made < 0 {
            eprintln!("[window] nothing can be dropped on a window: OLE says {made:#x}");
        }
        (made >= 0).then_some(Drops(hwnd))
    }
}

impl Drop for Drops {
    fn drop(&mut self) {
        // SAFETY: the window is there still, and this thread's.
        unsafe { RevokeDragDrop(self.0) };
    }
}

fn is_one(a: &GUID, b: &GUID) -> bool {
    (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4)
}

/// # Safety
/// As `IUnknown::QueryInterface` has it.
unsafe extern "system" fn query(of: *mut Target, id: *const GUID, to: *mut *mut c_void) -> HRESULT {
    // SAFETY: the caller gives a name and a place for the answer.
    unsafe {
        if !is_one(&*id, &IUNKNOWN) && !is_one(&*id, &IDROPTARGET) {
            *to = null_mut();
            return E_NOINTERFACE;
        }
        holds(of);
        *to = of.cast();
    }
    S_OK
}

/// # Safety
/// The caller holds the target.
unsafe extern "system" fn holds(of: *mut Target) -> u32 {
    // SAFETY: as above.
    unsafe { (*of).count.fetch_add(1, Ordering::Relaxed) + 1 }
}

/// # Safety
/// The caller holds the target, and does so no more.
unsafe extern "system" fn lets_go(of: *mut Target) -> u32 {
    // SAFETY: as above. The last one frees what `Drops::on` made.
    unsafe {
        let left = (*of).count.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 {
            drop(Box::from_raw(of));
        }
        left
    }
}

fn tells(window: usize, does: Does) {
    if let Some(tells) = TELLS.get() {
        tells(Said { window, does });
    }
}

/// OLE's names of the effects.
pub const EFFECTS: [(DROPEFFECT, u32); 3] = [
    (DROPEFFECT_COPY, effect::COPY),
    (DROPEFFECT_LINK, effect::LINK),
    (DROPEFFECT_MOVE, effect::MOVE),
];

/// What the shell said last that it does, of what the source allows.
fn answer(allowed: DROPEFFECT) -> DROPEFFECT {
    let does = drag_over::does();
    let its = EFFECTS.iter().find(|of| of.1 == does);
    its.map_or(DROPEFFECT_NONE, |of| of.0) & allowed
}

/// Where a point of the screen is in the window.
fn place(window: usize, at: POINTL) -> Does {
    let mut at = POINT { x: at.x, y: at.y };
    // SAFETY: the window is this thread's, and `at` is written alone.
    unsafe { ScreenToClient(window as HWND, &mut at) };
    Does::Moves(at.x.into(), at.y.into())
}

/// `IDataObject`, as far as it is asked: `GetData` is the first method behind those of `IUnknown`.
#[repr(C)]
struct DataMethods {
    unknown: [*const c_void; 3],
    data: unsafe extern "system" fn(*mut c_void, *const FORMATETC, *mut STGMEDIUM) -> HRESULT,
}

/// What is dragged, for the time of a call that has it.
struct Object(*mut c_void);

impl Blocks for Object {
    fn read(&self, format: u32, does: &mut dyn FnMut(HGLOBAL)) {
        let asked = FORMATETC {
            // The names of formats have 16 bits.
            cfFormat: format as u16,
            ptd: null_mut(),
            dwAspect: DVASPECT_CONTENT,
            lindex: -1,
            tymed: TYMED_HGLOBAL as u32,
        };
        let mut got = STGMEDIUM::default();
        // SAFETY: the object is the caller's of the method that this is made in, and stands for that. What it answers is this one's to free, and
        // `u` is of the kind that `tymed` names.
        unsafe {
            let methods = *self.0.cast::<*const DataMethods>();
            if ((*methods).data)(self.0, &asked, &mut got) != S_OK {
                return;
            }
            if got.tymed == TYMED_HGLOBAL as u32 && !got.u.hGlobal.is_null() {
                does(got.u.hGlobal);
            }
            ReleaseStgMedium(&mut got);
        }
    }
}

fn files(of: &Object) -> Vec<PathBuf> {
    let mut all = Vec::new();
    of.read(CF_HDROP.into(), &mut |block| {
        // SAFETY: the block of this format is what `DragQueryFileW` reads, which writes no more units than it is told that there is room for.
        unsafe {
            let count = DragQueryFileW(block, u32::MAX, null_mut(), 0).min(FILES);
            for at in 0..count {
                let length = DragQueryFileW(block, at, null_mut(), 0);
                let mut name = vec![0; length as usize + 1];
                let length = DragQueryFileW(block, at, name.as_mut_ptr(), length + 1);
                name.truncate(length as usize);
                all.push(PathBuf::from(OsString::from_wide(&name)));
            }
        }
    });
    all
}

fn carried(of: &Object, allowed: DROPEFFECT) -> Carried {
    // SAFETY: the name is a constant with a NUL.
    let link = unsafe { RegisterClipboardFormatW(CFSTR_INETURLW) };
    let address = units::<u16>(of, link, MOST).map(|units| String::from_utf16_lossy(&units));
    let its = EFFECTS.iter().filter(|of| allowed & of.0 != 0);
    Carried {
        contents: contents(of),
        address: address.filter(|address| !address.is_empty()),
        files: files(of),
        allowed: its.fold(0, |all, of| all | of.1),
    }
}

/// # Safety
/// As `IDropTarget::DragEnter` has it.
unsafe extern "system" fn enters(
    of: *mut Target,
    object: *mut c_void,
    _keys: u32,
    at: POINTL,
    does: *mut DROPEFFECT,
) -> HRESULT {
    // SAFETY: the caller holds the target and the object, and has a place for the effect with what the source allows in it.
    let (window, allowed) = unsafe { ((*of).window, *does) };
    drag_over::begins();
    tells(window, place(window, at));
    tells(window, Does::Comes(carried(&Object(object), allowed)));
    // SAFETY: as above.
    unsafe { *does = answer(allowed) };
    S_OK
}

/// # Safety
/// As `IDropTarget::DragOver` has it.
unsafe extern "system" fn moves(
    of: *mut Target,
    _keys: u32,
    at: POINTL,
    does: *mut DROPEFFECT,
) -> HRESULT {
    // SAFETY: as for `enters`.
    unsafe {
        tells((*of).window, place((*of).window, at));
        *does = answer(*does);
    }
    S_OK
}

/// # Safety
/// As `IDropTarget::DragLeave` has it.
unsafe extern "system" fn leaves(of: *mut Target) -> HRESULT {
    // SAFETY: the caller holds the target.
    tells(unsafe { (*of).window }, Does::Leaves);
    S_OK
}

/// # Safety
/// As `IDropTarget::Drop` has it.
unsafe extern "system" fn falls(
    of: *mut Target,
    _object: *mut c_void,
    _keys: u32,
    at: POINTL,
    does: *mut DROPEFFECT,
) -> HRESULT {
    // SAFETY: as for `enters`.
    unsafe {
        // What it does now: the shell is through with it once it hears of the fall.
        *does = answer(*does);
        tells((*of).window, place((*of).window, at));
        tells((*of).window, Does::Falls);
    }
    S_OK
}
