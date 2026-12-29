//! Bytes that the zone gives to any number of sandboxed processes, once in memory for all of them, and that nobody can change or cut any more, the
//! zone neither: Chromium's base::ReadOnlySharedMemoryRegion. They are handed over the channel as a socket is (socket.rs), in the order of the
//! frames that name them.

use crate::backend;
use crate::socket::{HandOff, Inbox};

/// The zone's hold of them. The memory goes with the last hold and the last process that has it.
pub struct ReadOnlyMemory {
    object: backend::ReadOnly,
    len: usize,
}

impl ReadOnlyMemory {
    /// Err where the system has no memory for them.
    pub fn of(bytes: &[u8]) -> std::io::Result<ReadOnlyMemory> {
        assert!(!bytes.is_empty(), "no system maps nothing");
        let object = backend::ReadOnly::of(bytes)?;
        let len = bytes.len();
        Ok(ReadOnlyMemory { object, len })
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        false
    }
}

impl HandOff {
    /// Prepares the memory for the process whose pid is `target`. Err where the OS could not give it that (it has ended).
    pub fn memory(of: &ReadOnlyMemory, target: u32) -> std::io::Result<HandOff> {
        let (bytes, os) = of.object.hand_off(target)?;
        Ok(HandOff { bytes, os })
    }
}

impl Inbox {
    /// The memory of so many bytes that a frame carrying `bytes` for it was handed. It stands as long as this process, whose sender, the zone, is
    /// trusted to say how many there are.
    pub fn take_memory(&mut self, bytes: &[u8], len: usize) -> &'static [u8] {
        assert!(len > 0, "the zone hands no empty memory");
        let start = backend::map_read_only(&mut self.0, bytes, len);
        // SAFETY: a mapping of at least `len` bytes that is never unmapped and that no process has a way to write (`backend::ReadOnly`).
        unsafe { std::slice::from_raw_parts(start.cast::<u8>(), len) }
    }
}
