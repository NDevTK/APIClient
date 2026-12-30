//! What the shell has the person drag, over the windows of other programs on Windows (OLE, "DoDragDrop"). OLE has the pointer until it is let go, and
//! gives the thread that calls it back no sooner, so each drag has a thread of its own whose input is that of the loop's, as Chromium's
//! drag_drop_thread_ of web_contents_drag_win.cc had it. Its data object, its source and the picture under the pointer are the Shell's.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{GlobalFree, S_OK};
use windows_sys::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows_sys::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows_sys::Win32::UI::Shell::{CFSTR_INETURLW, SHCreateDataObject, SHDoDragDrop};
use windows_sys::core::{BOOL, GUID, HRESULT, w};

use crate::clipboard::{block, forms};
use crate::drag_over::{Carried, Does, Said, Tells};
use crate::windows_drops::EFFECTS;

const IDATAOBJECT: GUID = GUID::from_u128(0x0000_010e_0000_0000_c000_0000_0000_0046);

/// The system has what the shell of this window has dragged from here on, and the pointer until it is let go. It is called on the loop's thread, and
/// `Does::Took` follows where it is true.
pub fn begins(window: usize, carried: Carried, tells: Tells) -> bool {
    // SAFETY: it takes nothing.
    let of_loop = unsafe { GetCurrentThreadId() };
    let of = move || {
        let effect = goes(&carried, of_loop).unwrap_or_else(|why| {
            eprintln!("[window] nothing is dragged to another program: {why}");
            0
        });
        let does = Does::Took(effect);
        tells(Said { window, does });
    };
    let thread = std::thread::Builder::new().name("drag".to_owned());
    let made = thread.spawn(of);
    if let Err(why) = &made {
        eprintln!("[window] nothing is dragged to another program: {why}");
    }
    made.is_ok()
}

/// OLE, for as long as this thread has it.
struct Ole;

impl Ole {
    fn new() -> Result<Ole, String> {
        // SAFETY: it takes nothing.
        match unsafe { OleInitialize(null_mut()) } {
            made if made < 0 => Err(format!("OLE says {made:#x}")),
            _ => Ok(Ole),
        }
    }
}

impl Drop for Ole {
    fn drop(&mut self) {
        // SAFETY: this thread initialized it.
        unsafe { OleUninitialize() };
    }
}

/// What became of it, once it is let go.
fn goes(carried: &Carried, of_loop: u32) -> Result<u32, String> {
    let _ole = Ole::new()?;
    let object = Object::of(carried)?;
    let allowed = EFFECTS.iter().filter(|of| carried.allowed & of.1 != 0);
    let allowed = allowed.fold(0, |all, of| all | of.0);
    let mut does = 0;
    // SAFETY: OLE made a window of this thread, which has a queue by that. The object stands for the call, which writes `does` alone. A null window
    // and a null source have the Shell bring its own.
    let went = unsafe {
        let own = GetCurrentThreadId();
        if AttachThreadInput(own, of_loop, 1) == 0 {
            return Err("the button that is down is not this thread's".to_owned());
        }
        let went = SHDoDragDrop(null_mut(), object.0, null_mut(), allowed, &mut does);
        AttachThreadInput(own, of_loop, 0);
        went
    };
    if went < 0 {
        return Err(format!("OLE says {went:#x}"));
    }
    let its = EFFECTS.iter().find(|of| of.0 == does);
    Ok(its.map_or(0, |of| of.1))
}

/// `IDataObject`: the methods of `IUnknown`, and its own as far as they are used.
#[repr(C)]
struct Methods {
    query: *const c_void,
    holds: *const c_void,
    lets_go: unsafe extern "system" fn(*mut c_void) -> u32,
    gets: [*const c_void; 4],
    takes:
        unsafe extern "system" fn(*mut c_void, *const FORMATETC, *const STGMEDIUM, BOOL) -> HRESULT,
}

/// One that this holds.
struct Object(*mut c_void);

impl Object {
    fn of(carried: &Carried) -> Result<Object, String> {
        let mut object = null_mut();
        // SAFETY: it has no files, and nothing within it; `object` is written alone.
        let made =
            unsafe { SHCreateDataObject(null(), 0, null(), null_mut(), &IDATAOBJECT, &mut object) };
        if made < 0 || object.is_null() {
            return Err(format!("the Shell says {made:#x}"));
        }
        let object = Object(object);
        for (format, bytes) in forms(&carried.contents) {
            object.takes(format, &bytes)?;
        }
        if let Some(address) = &carried.address {
            let bytes = |text: &str| -> Vec<u8> {
                let units = text.encode_utf16().chain([0]);
                units.flat_map(u16::to_ne_bytes).collect()
            };
            let title = carried.contents.text.as_deref().unwrap_or(address);
            let title = title.lines().next().unwrap_or_default();
            // SAFETY: the names are constants with a NUL.
            let [link, titled] = unsafe {
                [CFSTR_INETURLW, w!("text/x-moz-url")].map(|name| RegisterClipboardFormatW(name))
            };
            object.takes(link, &bytes(address))?;
            object.takes(titled, &bytes(&format!("{address}\n{title}")))?;
        }
        Ok(object)
    }

    fn methods(&self) -> &Methods {
        // SAFETY: an object begins with where its methods are, and this one is held.
        unsafe { &**self.0.cast::<*const Methods>() }
    }

    fn takes(&self, format: u32, bytes: &[u8]) -> Result<(), String> {
        let of = FORMATETC {
            // The names of formats have 16 bits.
            cfFormat: format as u16,
            ptd: null_mut(),
            dwAspect: DVASPECT_CONTENT,
            lindex: -1,
            tymed: TYMED_HGLOBAL as u32,
        };
        let block = block(bytes)?;
        let medium = STGMEDIUM {
            tymed: TYMED_HGLOBAL as u32,
            u: STGMEDIUM_0 { hGlobal: block },
            pUnkForRelease: null_mut(),
        };
        // SAFETY: the object is held, and has the block from here on where it takes it.
        unsafe {
            let took = (self.methods().takes)(self.0, &of, &medium, 1);
            if took != S_OK {
                GlobalFree(block);
                return Err(format!("the Shell's data says {took:#x}"));
            }
        }
        Ok(())
    }
}

impl Drop for Object {
    fn drop(&mut self) {
        // SAFETY: this holds it, and does so no more.
        unsafe { (self.methods().lets_go)(self.0) };
    }
}
