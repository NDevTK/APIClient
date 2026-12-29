//! What the host asks of the cookie process, which alone has the cookies of the profile (RFC 6265bis-22), and what that answers. Each question and
//! each answer is one value, which goes over the stream in parts, since a frame is small and a file of cookies is not.
//!
//! The host does not trust what comes back, since servers wrote what it is made of.

use crate::field::{choice, record};
use crate::{Bytes, List, Str};

/// Before the first question the host writes so many bytes and no frame: two keys. The file is sealed with one of them, and from now on with the first.
pub const KEYS: usize = 2 * 32;

/// The most bytes of a part, of one value whole, and of the sealed file, which holds what Chrome keeps at the most: 3,300 cookies of 4 KB, and more of
/// those that are kept by a page as well.
pub const PART: usize = 60 * 1024;
pub const WHOLE: usize = 32 << 20;
pub const FILE: usize = 31 << 20;

/// The most cookies that one request carries, or that a document sees, and the most bytes of all of them in a request.
pub const CARRIED: usize = 1024;
pub const HEADER: usize = 4 << 20;
/// The most bytes of a name with its value: RFC 6265bis-22 §5.6 step 5.
pub const COOKIE: usize = 4096;
/// The most sites that have some.
pub const SITES: usize = 1 << 16;

pub const ALONE: &str = "opaque:";

/// The name of a site: a registrable domain or an address.
pub type SiteName = Str<1024>;

choice! {
    /// The next bytes of a value, and whether they are its last.
    pub enum Part {
        Of { bytes: Bytes<PART>, is_last: bool, } = 1,
    }
}

record! {
    /// Where cookies are set and asked for: §5.1.2 the host as it is canonical, whether that is an address, and by which pages those that are
    /// `Partitioned` are kept too.
    pub struct Place {
        pub is_secure: bool,
        pub is_address: bool,
        pub host: Str<1024>,
        pub path: Str<{ 2 << 20 }>,
        pub partition: Partition,
    }
}

record! {
    pub struct Partition {
        /// One that begins with `ALONE` is of this session alone: the page's origin is no one else's.
        pub site: Str<4096>,
        pub is_within_another: bool,
    }
}

record! {
    /// §5.8.3 step 3, of a request.
    #[derive(Copy)]
    pub struct Sent {
        pub is_same_site: bool,
        pub is_safe_method: bool,
        pub is_top_level_navigation: bool,
    }
}

choice! {
    /// §5.7: who sets one.
    #[derive(Copy)]
    pub enum Source {
        Http { is_same_site: bool, is_top_level_navigation: bool, } = 1,
        Document { is_same_site: bool, } = 2,
    }
}

choice! {
    /// Each has the time in seconds since 1970.
    pub enum Question {
        /// The first. `sealed`: the file, if there is one. A cookie without an expiry is there again where it was set in the `session` of this number,
        /// or where the person has the last session again.
        Begins { sealed: Option<Bytes<FILE>>, session: u64, restores: bool, now: u64, } = 1,
        /// What a request carries. `is_sent`: it leaves, which is a use of them.
        Carries { place: Place, by: Sent, is_sent: bool, now: u64, } = 2,
        /// What a document sees of them.
        Views { place: Place, is_same_site: bool, now: u64, } = 3,
        /// A set-cookie-string, which has no answer. What is asked behind it knows of it.
        Sets { place: Place, source: Source, cookie: Bytes<{ 1 << 20 }>, now: u64, } = 4,
        Lists { now: u64, } = 5,
        /// Those of a site go, or all, those in its frames and those that others have in it with them. `within`: a server of the site has them go, so that
        /// they are those that are not partitioned and those that are by these pages. The answer is the file without them.
        Removes { site: Option<SiteName>, within: Option<Partition>, drawn: [u32; 8], now: u64, } = 6,
        /// The file as it is to be now. `drawn`: numbers that nobody can guess, others each time, by which its keys and nonces are made.
        Seals { drawn: [u32; 8], now: u64, } = 7,
        /// The site is behind a password, and open by this key from now on: what the file has of it is there, and stands in the file by this key alone.
        Opens { site: SiteName, by: [u32; 8], drawn: [u32; 8], now: u64, } = 8,
        /// It is open no more, or, where that is said, behind no password any more. The answer is the file as it is to be then.
        Closes { site: SiteName, is_free: bool, drawn: [u32; 8], now: u64, } = 9,
    }
}

choice! {
    pub enum Answer {
        /// How many there are, and why the file was not read where it was not.
        Began { count: u32, refused: Option<Refused>, } = 1,
        /// `header`: the value of `Cookie`, with the names of those in it in their order, an empty one for one without a name. `has_strict`: a request
        /// of another site's page would carry fewer.
        Carried { header: Bytes<HEADER>, names: List<Bytes<COOKIE>, CARRIED>, has_strict: bool, } = 2,
        /// A set-cookie-string for each that sets the same one again.
        Viewed { all: List<Bytes<{ 1 << 16 }>, CARRIED>, } = 3,
        Listed { sites: List<OfSite, SITES>, } = 4,
        /// None where nothing changed since the last.
        Sealed { bytes: Option<Bytes<FILE>>, } = 5,
        /// Whether the key opened what the file has of the site.
        Opened { is_open: bool, } = 6,
    }
}

choice! {
    #[derive(Copy)]
    pub enum Refused {
        /// It is not of a form that this browser has.
        Form = 1,
        /// It was not sealed with this key, or something of it was changed.
        Seal = 2,
    }
}

record! {
    pub struct OfSite {
        pub site: SiteName,
        pub count: u32,
        /// When a request or a document had the last of them, in seconds since 1970.
        pub used: u64,
        /// They stand in the file, and this browser has not the key to them. Nothing else of them is known.
        pub is_locked: bool,
    }
}
