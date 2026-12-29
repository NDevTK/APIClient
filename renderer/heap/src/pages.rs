//! Memory for all that is no record: blocks of 48 sizes up to 8 KiB, each size in pages of its own, and each thread with pages of its own, whose
//! lists of free blocks no other thread touches. So a block costs no lock, on whatever system. A page that has no block in use goes back for
//! any size and thread, and a region of pages of which none is in use goes back to the system.
//!
//! A block that another thread gives back goes to the mail of the thread whose page it is of, which takes it before it asks for another page,
//! and as it rests. The pages of a thread that ended stay its own: the threads of the renderer end with the process.
//!
//! What a free block says of the next one is coded with a number of its thread, and a block that is no block of its page ends the process, so
//! what was written over leads nowhere of somebody's choice, and so does one that is given back twice in a row, or to a page with none in use. A
//! build with asserts knows which blocks are in use, and ends at any that is given back twice or as another size, at a write behind the end of a
//! block, and at one into a free block. A release does not see one that is given back twice with others of its page between the two, which nothing
//! but `unsafe` code could do.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::ptr::{self, null_mut};
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Mutex, PoisonError};

const PAGE: usize = 1 << 16;
/// How many pages a region has.
const PAGES: u32 = 16;
/// So many regions stay though they are idle, or what comes and goes would have the system asked each time.
const SPARE: usize = 2;
/// The largest block, and how many sizes there are: steps of 16 bytes up to 512, and then four between two powers of two.
const MOST: usize = 8 << 10;
const SIZES: usize = 32 + 16;
const ALIGN: usize = 16;
/// How many bytes of blocks that nobody had yet are put into the list of a page at once.
const CARVED: usize = 2 << 10;

const IS_CHECKED: bool = cfg!(debug_assertions);
/// Bytes behind each block that nobody may write, and what they hold, and what a free block does.
const ZONE: usize = if IS_CHECKED { 16 } else { 0 };
const BEHIND: u8 = 0xFB;
const FREE: u8 = 0xFD;

/// A free block, whose first word is the next one, coded.
struct Block {
    next: usize,
}

/// What stands in a page before its blocks: see `head_of`.
struct Page {
    owner: *const Own,
    region: *mut Region,
    /// The first of its free blocks, but for those from `fresh` on, which nobody had yet. The page itself where it has none.
    free: Cell<*mut Block>,
    fresh: Cell<u32>,
    used: Cell<u32>,
    /// Which size its blocks have.
    of: u32,
    size: u32,
    /// The one before it and the one behind it in the list of those that may have a free block, where it `is_listed`.
    around: [Cell<*mut Page>; 2],
    is_listed: Cell<bool>,
    /// Which blocks are in use, by where they begin, in a build with asserts.
    uses: [Cell<u64>; if IS_CHECKED { PAGE / ALIGN / 64 } else { 0 }],
}

/// The first block of a page is so far behind that.
const HEAD: usize = size_of::<Page>().next_multiple_of(LINE);
/// How many places there are for it, and how far they are apart, a line of the processor's caches. Were it at the same place in all pages, few
/// of them would be in a cache at once.
const PLACES: usize = 32;
const LINE: usize = 64;

/// What a thread has.
struct Own {
    /// Of each size the page that the next block is of.
    first: [Cell<*mut Page>; SIZES],
    /// Which nobody else knows: see `Block`.
    code: usize,
    /// The bytes that it took and did not give back, of the system too: less than none where it had them of others.
    taken: Cell<isize>,
    /// The blocks that other threads gave back.
    mail: AtomicPtr<Block>,
}

thread_local! {
    static OWN: Cell<*const Own> = const { Cell::new(ptr::null()) };
}

/// Pages that were asked for at once.
struct Region {
    pages: *mut Idle,
    count: u32,
    /// The one before it and the one behind it among those with an idle page.
    around: [*mut Region; 2],
    begins: *mut u8,
}

/// A page of no thread.
struct Idle {
    next: *mut Idle,
}

/// The regions with an idle page.
struct Pool {
    first: *mut Region,
    /// How many of them have none that is not idle.
    whole: usize,
}

// SAFETY: what it has is of no thread, and is reached through the lock alone.
unsafe impl Send for Pool {}

static POOL: Mutex<Pool> = Mutex::new(Pool {
    first: null_mut(),
    whole: 0,
});

/// How many regions there are.
#[cfg(test)]
static REGIONS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Whether a block for this is of a page, and which size it has there.
#[inline(always)]
pub fn size_of_block(layout: Layout) -> Option<usize> {
    if layout.size() > MOST - ZONE || layout.align() > LINE {
        return None;
    }
    debug_assert!(layout.size() > 0, "nobody asks for nothing");
    let mut last = layout.size() + ZONE - 1;
    if layout.align() > ALIGN {
        // Those of more than 512 bytes begin at a multiple of `LINE`.
        last = last.max(512);
    }
    Some(if last < 512 {
        last / 16
    } else {
        let power = last.ilog2() as usize;
        32 + (power - 9) * 4 + (last >> (power - 2) & 3)
    })
}

/// How many bytes a block of this size has.
const fn bytes(of: usize) -> usize {
    if of < 32 {
        (of + 1) * 16
    } else {
        (5 + (of - 32) % 4) << (7 + (of - 32) / 4)
    }
}

/// The bytes that this thread took and did not give back.
pub fn taken() -> usize {
    let own = OWN.get();
    let taken = if own.is_null() {
        0
    } else {
        // SAFETY: what a thread has is never let go.
        unsafe { (*own).taken.get() }
    };
    taken.max(0) as usize
}

/// This thread took so many more bytes, of the system.
pub fn counts(bytes: isize) {
    if let Some(own) = own() {
        // SAFETY: as above.
        let taken = unsafe { &(*own).taken };
        taken.set(taken.get() + bytes);
    }
}

/// A block of this size for so many bytes, or null where the system has no more memory.
#[inline(always)]
pub fn take(of: usize, length: usize) -> *mut u8 {
    let own = OWN.get();
    if own.is_null() {
        return take_slowly(of, length);
    }
    // SAFETY: what a thread has is never let go, and its pages are its own. A page that is listed stands.
    let block = unsafe {
        let page = (*own).first[of].get();
        if page.is_null() {
            return take_slowly(of, length);
        }
        Page::pops(page, own, length)
    };
    match block.is_null() {
        true => take_slowly(of, length),
        false => block.cast(),
    }
}

/// Gives a block back that `take` gave.
///
/// # Safety
/// It was given for this size and so many bytes, is in use, and is used no more.
#[inline(always)]
pub unsafe fn give(at: *mut u8, of: usize, length: usize) {
    let page = page_of(at);
    if IS_CHECKED {
        // SAFETY: as promised, or it ends here.
        unsafe { Page::ends(at, of, length) };
    }
    let own = OWN.get();
    // SAFETY: a page with a block in use stands, and its owner was written before any of its blocks was given out. The block is this thread's
    // page's, or goes to its owner.
    unsafe {
        let owner = (*page).owner;
        if owner != own {
            return mails(owner, at.cast(), length);
        }
        (*own).taken.set((*own).taken.get() - length as isize);
        Page::pushes(page, at.cast(), own);
    }
}

/// A block goes on with so many other bytes, of which its size takes both.
///
/// # Safety
/// As for `give`, but for the end.
#[inline(always)]
pub unsafe fn resize(at: *mut u8, of: usize, [from, to]: [usize; 2]) {
    counts(to as isize - from as isize);
    if IS_CHECKED {
        // SAFETY: as promised.
        unsafe {
            Page::ends(at, of, from);
            Page::bounds(at, to);
        }
    }
}

/// This thread has nothing to do for a while: what others gave back of its blocks is free, and no page of it stays that is empty.
pub fn rests() {
    let own = OWN.get();
    if own.is_null() {
        return;
    }
    // SAFETY: it is what this thread has, and its lists have its pages.
    unsafe {
        takes_mail(own);
        for first in &(*own).first {
            let page = first.get();
            if !page.is_null() && (*page).used.get() == 0 {
                Page::unlists(page, own);
                Pool::gives(page);
            }
        }
    }
}

/// The page that a block is of: each begins at a multiple of its length. By the address alone, since who gives a block back may name no more than
/// the block.
#[inline(always)]
fn page_of(at: *mut u8) -> *mut Page {
    let begins = at.expose_provenance() & !(PAGE - 1);
    ptr::with_exposed_provenance_mut(begins + head_of(begins))
}

/// How far behind its beginning a page has its `Page`.
#[inline(always)]
fn head_of(begins: usize) -> usize {
    begins / PAGE % PLACES * LINE
}

#[cold]
#[inline(never)]
fn take_slowly(of: usize, length: usize) -> *mut u8 {
    let Some(own) = own() else {
        return null_mut();
    };
    loop {
        // SAFETY: as in `take`.
        unsafe {
            let page = (*own).first[of].get();
            if page.is_null() {
                if !takes_mail(own) && !opens(own, of) {
                    return null_mut();
                }
                continue;
            }
            let block = Page::pops(page, own, length);
            if !block.is_null() {
                return block.cast();
            }
            if !Page::carves(page, own) {
                Page::unlists(page, own);
            }
        }
    }
}

/// What this thread has, which begins with the first block that it asks for.
fn own() -> Option<*const Own> {
    if OWN.get().is_null() {
        // SAFETY: it has a size.
        let at = unsafe { System.alloc(Layout::new::<Own>()) }.cast::<Own>();
        if at.is_null() {
            return None;
        }
        let new = Own {
            first: [const { Cell::new(null_mut()) }; SIZES],
            code: RandomState::new().build_hasher().finish() as usize,
            taken: Cell::new(0),
            mail: AtomicPtr::new(null_mut()),
        };
        // SAFETY: the memory is for it, and nobody else has it.
        unsafe { at.write(new) };
        OWN.set(at);
    }
    Some(OWN.get())
}

/// # Safety
/// The block is of a page of this owner, had so many bytes, and nobody uses it.
#[cold]
unsafe fn mails(owner: *const Own, block: *mut Block, length: usize) {
    counts(-(length as isize));
    // SAFETY: what a thread has is never let go, and all may write to its mail.
    let (mail, code) = unsafe { (&(*owner).mail, (*owner).code) };
    let mut first = mail.load(Ordering::Relaxed);
    loop {
        let next = first.expose_provenance() ^ code;
        // SAFETY: the block is this thread's until the exchange.
        unsafe { block.write(Block { next }) };
        match mail.compare_exchange_weak(first, block, Ordering::Release, Ordering::Relaxed) {
            Ok(_) => return,
            Err(now) => first = now,
        }
    }
}

/// Puts what came by mail back into its pages. Whether there was any.
///
/// # Safety
/// It is what this thread has.
#[cold]
unsafe fn takes_mail(own: *const Own) -> bool {
    // SAFETY: as above.
    let mut next = unsafe { (*own).mail.swap(null_mut(), Ordering::Acquire) };
    let is_any = !next.is_null();
    while !next.is_null() {
        let (block, page) = (next, page_of(next.cast()));
        // SAFETY: who mailed it wrote its first word, and uses it no more.
        unsafe {
            assert!(
                (*page).owner == own,
                "a block that came by mail is of this thread"
            );
            next = ptr::with_exposed_provenance_mut((*block).next ^ (*own).code);
            let is_used = !IS_CHECKED || Page::uses(page, block) == Some(true);
            assert!(is_used, "a block goes back once");
            Page::pushes(page, block, own);
        }
    }
    is_any
}

/// Has a further page of this size, unless the system has no more memory.
///
/// # Safety
/// It is what this thread has.
#[cold]
unsafe fn opens(own: *const Own, of: usize) -> bool {
    let Some((page, region)) = Pool::takes() else {
        return false;
    };
    let new = Page {
        owner: own,
        region,
        free: Cell::new(page.cast()),
        fresh: Cell::new((page.addr() % PAGE + HEAD) as u32),
        used: Cell::new(0),
        of: of as u32,
        size: bytes(of) as u32,
        around: [const { Cell::new(null_mut()) }; 2],
        is_listed: Cell::new(false),
        uses: [const { Cell::new(0) }; _],
    };
    // SAFETY: a page that the pool gave is nobody else's.
    unsafe {
        page.write(new);
        Page::lists(page, own);
    }
    true
}

impl Region {
    const ROOM: Layout = match Layout::from_size_align(PAGE * PAGES as usize, PAGE) {
        Ok(room) => room,
        Err(_) => panic!("it is no large size"),
    };

    /// One of the system whose pages are all idle, or null.
    fn new() -> *mut Region {
        // SAFETY: both have a size.
        let (at, begins) = unsafe {
            let at = System.alloc(Layout::new::<Region>()).cast::<Region>();
            (at, System.alloc(Region::ROOM))
        };
        if at.is_null() || begins.is_null() {
            // SAFETY: each that is there was just given with this layout.
            unsafe {
                if !at.is_null() {
                    System.dealloc(at.cast(), Layout::new::<Region>());
                }
                if !begins.is_null() {
                    System.dealloc(begins, Region::ROOM);
                }
            }
            return null_mut();
        }
        // `page_of` comes to its pages by an address.
        begins.expose_provenance();
        let mut pages = null_mut();
        for i in 0..PAGES as usize {
            // SAFETY: each lies in what was given, which is nobody's.
            unsafe {
                let page = page_of(begins.add(i * PAGE)).cast::<Idle>();
                page.write(Idle { next: pages });
                pages = page;
            }
        }
        let new = Region {
            pages,
            count: PAGES,
            around: [null_mut(); 2],
            begins,
        };
        // SAFETY: the memory is for it.
        unsafe { at.write(new) };
        #[cfg(test)]
        REGIONS.fetch_add(1, Ordering::Relaxed);
        at
    }
}

impl Pool {
    fn takes() -> Option<(*mut Page, *mut Region)> {
        let mut pool = POOL.lock().unwrap_or_else(PoisonError::into_inner);
        if pool.first.is_null() {
            pool.first = Region::new();
            pool.whole += usize::from(!pool.first.is_null());
        }
        let region = pool.first;
        if region.is_null() {
            return None;
        }
        // SAFETY: each region of the pool stands and has an idle page.
        unsafe {
            let page = (*region).pages;
            (*region).pages = (*page).next;
            pool.whole -= usize::from((*region).count == PAGES);
            (*region).count -= 1;
            if (*region).count == 0 {
                pool.unlists(region);
            }
            Some((page.cast(), region))
        }
    }

    /// # Safety
    /// No block of the page is in use, and no list has it.
    unsafe fn gives(page: *mut Page) {
        let mut pool = POOL.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: the page is nobody's any more, and its region stands as long as one of its pages is not idle.
        unsafe {
            let region = (*page).region;
            let page = page.cast::<Idle>();
            page.write(Idle {
                next: (*region).pages,
            });
            (*region).pages = page;
            (*region).count += 1;
            if (*region).count == 1 {
                (*region).around = [null_mut(), pool.first];
                if !pool.first.is_null() {
                    (*pool.first).around[0] = region;
                }
                pool.first = region;
            }
            if (*region).count < PAGES {
                return;
            }
            pool.whole += 1;
            if pool.whole > SPARE {
                pool.whole -= 1;
                pool.unlists(region);
                System.dealloc((*region).begins, Region::ROOM);
                System.dealloc(region.cast(), Layout::new::<Region>());
                #[cfg(test)]
                REGIONS.fetch_sub(1, Ordering::Relaxed);
            }
        }
    }

    /// # Safety
    /// It is one of these.
    unsafe fn unlists(&mut self, region: *mut Region) {
        // SAFETY: so are those around it.
        unsafe {
            let [before, behind] = std::mem::replace(&mut (*region).around, [null_mut(); 2]);
            match before.is_null() {
                true => self.first = behind,
                false => (*before).around[1] = behind,
            }
            if !behind.is_null() {
                (*behind).around[0] = before;
            }
        }
    }
}

/// The page is named by where it stands and never borrowed: its blocks are of the same memory. All but the first four are for the thread
/// whose page it is, `own`.
impl Page {
    /// The block at this place is in use from now on, for so many bytes.
    ///
    /// # Safety
    /// The page stands, as for all below, and the block is of it and nobody's.
    unsafe fn begins(at: *mut u8, length: usize) {
        let page = page_of(at);
        // SAFETY: as promised.
        unsafe {
            let size = (*page).size as usize;
            let word = size_of::<Block>();
            let is_free = |byte: &u8| *byte == FREE;
            let rest = std::slice::from_raw_parts(at.add(word), size - word);
            assert!(rest.iter().all(is_free), "somebody wrote into a free block");
            Page::bounds(at, length);
        }
    }

    /// It has so many bytes, and what is behind them nobody may write.
    unsafe fn bounds(at: *mut u8, length: usize) {
        // SAFETY: as promised.
        unsafe {
            at.add(length)
                .write_bytes(BEHIND, (*page_of(at)).size as usize - length)
        };
    }

    /// It is in use no more.
    unsafe fn ends(at: *mut u8, of: usize, length: usize) {
        let page = page_of(at);
        // SAFETY: as promised, or it ends at one of these.
        unsafe {
            assert!(
                (*page).of as usize == of,
                "a block goes back as the size that it was asked for"
            );
            let size = (*page).size as usize;
            // Another thread's page says so once it takes it out of the mail.
            let is_used = (*page).owner != OWN.get() || Page::uses(page, at.cast()) == Some(true);
            assert!(is_used, "a block goes back once");
            let is_whole = |byte: &u8| *byte == BEHIND;
            let zone = std::slice::from_raw_parts(at.add(length), size - length);
            assert!(
                zone.iter().all(is_whole),
                "somebody wrote behind the end of a block"
            );
        }
    }

    /// Whether a block is in use, or none where there is no block.
    unsafe fn uses(page: *mut Page, block: *mut Block) -> Option<bool> {
        let (at, first) = (block.addr() % PAGE, page.addr() % PAGE + HEAD);
        // SAFETY: as promised.
        unsafe {
            let (fresh, size) = ((*page).fresh.get() as usize, (*page).size as usize);
            let is_block = (first..fresh).contains(&at) && (at - first).is_multiple_of(size);
            is_block.then(|| (*page).uses[at / ALIGN / 64].get() >> (at / ALIGN % 64) & 1 != 0)
        }
    }

    /// Notes that a block came to be in use, or did before.
    unsafe fn notes(page: *mut Page, block: *mut Block) {
        let at = block.addr() % PAGE / ALIGN;
        // SAFETY: as promised.
        unsafe {
            let word = &(*page).uses[at / 64];
            word.set(word.get() ^ 1 << (at % 64));
        }
    }

    /// A free block, for so many bytes, or null.
    #[inline(always)]
    unsafe fn pops(page: *mut Page, own: *const Own, length: usize) -> *mut Block {
        // SAFETY: as promised. A free block has the next in its first word.
        unsafe {
            let block = (*page).free.get();
            if block.cast() == page {
                return null_mut();
            }
            assert!(
                block.addr() / PAGE == page.addr() / PAGE,
                "a free block is of its page"
            );
            let next = ptr::with_exposed_provenance_mut((*block).next ^ (*own).code);
            (*page).free.set(next);
            (*page).used.set((*page).used.get() + 1);
            if IS_CHECKED {
                assert!(
                    Page::uses(page, block) == Some(false),
                    "a free block is in no use"
                );
                Page::notes(page, block);
                Page::begins(block.cast(), length);
            }
            (*own).taken.set((*own).taken.get() + length as isize);
            block
        }
    }

    /// The block is nobody's.
    #[inline(always)]
    unsafe fn pushes(page: *mut Page, block: *mut Block, own: *const Own) {
        // SAFETY: as promised.
        unsafe {
            if IS_CHECKED {
                Page::notes(page, block);
                block.cast::<u8>().write_bytes(FREE, (*page).size as usize);
            }
            let first = (*page).free.get();
            // One that went back twice in a row, or that is of a page with none in use: the page would be given to two.
            let used = (*page).used.get().checked_sub(1);
            let used = used
                .filter(|_| first != block)
                .expect("a block goes back once");
            let next = first.expose_provenance() ^ (*own).code;
            block.write(Block { next });
            (*page).free.set(block);
            (*page).used.set(used);
            if used == 0 || !(*page).is_listed.get() {
                Page::settles(page, own);
            }
        }
    }

    /// A page that was full may give blocks again, and one that is empty goes, unless it is the last of its size.
    #[cold]
    #[inline(never)]
    unsafe fn settles(page: *mut Page, own: *const Own) {
        // SAFETY: as promised.
        unsafe {
            if !(*page).is_listed.get() {
                Page::lists(page, own);
            }
            let is_last = (*page).around.iter().all(|side| side.get().is_null());
            if (*page).used.get() == 0 && !is_last {
                Page::unlists(page, own);
                Pool::gives(page);
            }
        }
    }

    /// Puts blocks that nobody had yet into its list. Whether it has any.
    unsafe fn carves(page: *mut Page, own: *const Own) -> bool {
        // SAFETY: as promised. Each block lies in the page.
        unsafe {
            let (size, fresh) = ((*page).size as usize, (*page).fresh.get() as usize);
            let begins = page.cast::<u8>().sub(page.addr() % PAGE);
            let count = ((PAGE - fresh) / size).min((CARVED / size).max(1));
            for i in (0..count).rev() {
                let block = begins.add(fresh + i * size).cast::<Block>();
                if IS_CHECKED {
                    block.cast::<u8>().write_bytes(FREE, size);
                }
                let next = (*page).free.get().expose_provenance() ^ (*own).code;
                block.write(Block { next });
                (*page).free.set(block);
            }
            (*page).fresh.set((fresh + count * size) as u32);
            count > 0
        }
    }

    /// Behind the first of its size, which goes on to be the one that gives.
    unsafe fn lists(page: *mut Page, own: *const Own) {
        // SAFETY: as promised.
        unsafe {
            let first = &(*own).first[(*page).of as usize];
            let before = first.get();
            let mut behind = null_mut();
            if before.is_null() {
                first.set(page);
            } else {
                behind = (*before).around[1].replace(page);
            }
            if !behind.is_null() {
                (*behind).around[0].set(page);
            }
            (*page).around[0].set(before);
            (*page).around[1].set(behind);
            (*page).is_listed.set(true);
        }
    }

    unsafe fn unlists(page: *mut Page, own: *const Own) {
        // SAFETY: as promised.
        unsafe {
            let [before, behind] =
                [0, 1].map(|side: usize| (*page).around[side].replace(null_mut()));
            match before.is_null() {
                true => (*own).first[(*page).of as usize].set(behind),
                false => (*before).around[1].set(behind),
            }
            if !behind.is_null() {
                (*behind).around[0].set(before);
            }
            (*page).is_listed.set(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Counting;
    use std::sync::MutexGuard;

    /// The tests are one after the other, since some count the regions.
    #[expect(dead_code, reason = "they are held")]
    struct Alone(Ends, MutexGuard<'static, ()>);

    /// With how many regions there are, of threads that ended with blocks.
    fn alone() -> (Alone, usize) {
        static ONE: Mutex<()> = Mutex::new(());
        let one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        (Alone(Ends, one), regions())
    }

    /// The thread of a test ends, and nothing of it stays unless a block does.
    struct Ends;

    impl Drop for Ends {
        fn drop(&mut self) {
            rests();
            let own = OWN.get();
            // SAFETY: with no page it is nobody's owner.
            unsafe {
                if !own.is_null() && (*own).first.iter().all(|first| first.get().is_null()) {
                    OWN.set(ptr::null());
                    System.dealloc(own.cast_mut().cast(), Layout::new::<Own>());
                }
            }
        }
    }

    fn regions() -> usize {
        REGIONS.load(Ordering::Relaxed)
    }

    fn layout(size: usize) -> Layout {
        Layout::from_size_align(size, 8).expect("no large size")
    }

    /// A block that is filled with a byte of its own, which is still there as it goes.
    struct Filled(*mut u8, usize, u8);

    // SAFETY: a block is one thread's at a time.
    unsafe impl Send for Filled {}

    impl Filled {
        fn new(size: usize, with: u8) -> Filled {
            // SAFETY: it has a size, and all of it is written.
            let at = unsafe { Counting.alloc(layout(size)) };
            assert!(!at.is_null() && at.addr().is_multiple_of(ALIGN));
            // SAFETY: as above.
            unsafe { at.write_bytes(with, size) };
            Filled(at, size, with)
        }

        fn stands(&self) {
            // SAFETY: so many bytes were written.
            let all = unsafe { std::slice::from_raw_parts(self.0, self.1) };
            let is_own = all.iter().all(|byte| *byte == self.2);
            assert!(is_own, "it is nobody else's");
        }

        fn grows(&mut self, size: usize) {
            self.stands();
            // SAFETY: it has the block with that layout.
            self.0 = unsafe { Counting.realloc(self.0, layout(self.1), size) };
            self.1 = self.1.min(size);
            self.stands();
            // SAFETY: the block has so many bytes now.
            unsafe { self.0.write_bytes(self.2, size) };
            self.1 = size;
        }
    }

    impl Drop for Filled {
        fn drop(&mut self) {
            self.stands();
            // SAFETY: it has the block with that layout.
            unsafe { Counting.dealloc(self.0, layout(self.1)) };
        }
    }

    #[test]
    fn each_size_has_the_least_block_that_holds_it() {
        let _alone = alone();
        for size in 1..=MOST - ZONE {
            let of = size_of_block(layout(size)).expect("it is of a page");
            assert!(bytes(of) >= size + ZONE && bytes(of).is_multiple_of(ALIGN));
            assert!(of == 0 || bytes(of - 1) < size + ZONE, "{size}");
        }
        assert_eq!(size_of_block(layout(MOST - ZONE)), Some(SIZES - 1));
        assert_eq!(size_of_block(layout(MOST - ZONE + 1)), None);
        let of = |size, align| Layout::from_size_align(size, align).expect("a layout");
        assert_eq!(size_of_block(of(64, 128)), None);
        for size in [64, 4096] {
            let at: Vec<*mut u8> = (0..40)
                // SAFETY: it has a size.
                .map(|_| unsafe { Counting.alloc(of(size, LINE)) })
                .collect();
            assert!(at.iter().all(|at| at.addr().is_multiple_of(LINE)));
            // SAFETY: each was given with this layout.
            at.iter()
                .for_each(|at| unsafe { Counting.dealloc(*at, of(size, LINE)) });
        }
    }

    #[test]
    fn each_block_is_one_owners() {
        let _alone = alone();
        let count = if cfg!(miri) { 300 } else { 80_000 };
        let mut x = 88172645463325252u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as usize
        };
        let mut all: Vec<Filled> = Vec::new();
        for i in 0..count {
            let size = 1 + next() % [40, 600, 9000][next() % 3];
            match next() % 5 {
                0 | 1 => all.push(Filled::new(size, i as u8)),
                2 if !all.is_empty() => {
                    let at = next() % all.len();
                    all[at].grows(size);
                }
                _ if all.is_empty() => {}
                _ => drop(all.swap_remove(next() % all.len())),
            }
        }
    }

    #[test]
    fn what_is_empty_goes_back() {
        let (_alone, before) = alone();
        const LARGE: usize = MOST - ZONE;
        // Seven of these are in a page. Miri has two pages of each size, or it would be at it for an hour.
        let many = if cfg!(miri) { 9 } else { 2000_usize };
        let one: Vec<Filled> = (0..many).map(|_| Filled::new(LARGE, 1)).collect();
        let most = regions();
        assert!(cfg!(miri) || most > before + 10, "they fill many regions");
        drop(one);
        assert!(regions() <= before + SPARE + 1, "the system has it back");
        // What was of one size is of another then.
        let small = if cfg!(miri) { 60 } else { many * LARGE / 1500 };
        let other: Vec<Filled> = (0..small).map(|_| Filled::new(1000, 2)).collect();
        assert!(regions() <= most);
        drop(other);
        rests();
        assert!(regions() <= before + SPARE);
    }

    #[test]
    fn what_another_thread_gives_back_comes_by_mail() {
        let (_alone, before) = alone();
        let many = if cfg!(miri) { 24 } else { 2000_usize };
        let mut most = 0;
        for turn in 0..4 {
            let mut all: Vec<Filled> = (0..many).map(|_| Filled::new(3000, 3)).collect();
            most = if turn == 0 { regions() } else { most };
            assert!(regions() <= most, "it is taken before more is asked for");
            let other = all.split_off(many / 2);
            let both = [all, other].map(|part| {
                std::thread::spawn(move || {
                    let _ends = Ends;
                    drop(part);
                })
            });
            both.into_iter()
                .for_each(|one| one.join().expect("it ends"));
        }
        rests();
        assert!(
            regions() <= before + SPARE,
            "a thread that rests lets it go"
        );
    }

    #[test]
    fn what_is_asked_for_with_zeros_has_them() {
        let _alone = alone();
        for size in [24, 700, 20_000] {
            drop(Filled::new(size, 0xFF));
            // SAFETY: it has a size.
            let at = unsafe { Counting.alloc_zeroed(layout(size)) };
            drop(Filled(at, size, 0));
        }
    }

    /// Each does what no one may, for which Miri would end them itself.
    #[cfg(not(miri))]
    mod wrong {
        use super::*;

        #[test]
        #[should_panic = "a block goes back once"]
        fn twice() {
            let _alone = alone();
            let own = Filled::new(100, 1);
            let (at, size) = (own.0, own.1);
            drop(own);
            // SAFETY: none: it went.
            unsafe { Counting.dealloc(at, layout(size)) };
        }

        #[test]
        #[should_panic = "a block goes back once"]
        fn twice_beside_another() {
            let _alone = alone();
            let _other = std::mem::ManuallyDrop::new(Filled::new(100, 1));
            let own = Filled::new(100, 1);
            let (at, size) = (own.0, own.1);
            drop(own);
            // SAFETY: none: it went.
            unsafe { Counting.dealloc(at, layout(size)) };
        }

        #[test]
        #[cfg(debug_assertions)]
        #[should_panic = "a block goes back as the size that it was asked for"]
        fn as_another_size() {
            let _alone = alone();
            let own = std::mem::ManuallyDrop::new(Filled::new(100, 1));
            // SAFETY: none: it was asked for as another.
            unsafe { Counting.dealloc(own.0, layout(200)) };
        }

        #[test]
        #[cfg(debug_assertions)]
        #[should_panic = "somebody wrote behind the end of a block"]
        fn behind_the_end() {
            let _alone = alone();
            let own = std::mem::ManuallyDrop::new(Filled::new(100, 1));
            // SAFETY: none: it has 100. What is behind is of no other.
            unsafe {
                own.0.add(100).write(7);
                Counting.dealloc(own.0, layout(100));
            }
        }

        #[test]
        #[cfg(debug_assertions)]
        #[should_panic = "somebody wrote into a free block"]
        fn into_a_free_block() {
            let _alone = alone();
            let own = Filled::new(5000, 1);
            let at = own.0;
            drop(own);
            // SAFETY: none: it went.
            unsafe { at.add(50).write(7) };
            (0..20).for_each(|_| std::mem::forget(Filled::new(5000, 1)));
        }

        #[test]
        #[should_panic = "a free block is of its page"]
        fn over_what_a_free_block_says() {
            let _alone = alone();
            let own = Filled::new(6000, 1);
            let at = own.0;
            drop(own);
            // SAFETY: none: it went.
            unsafe { at.cast::<usize>().write(0x1234_5678) };
            (0..20).for_each(|_| std::mem::forget(Filled::new(6000, 1)));
        }
    }
}
