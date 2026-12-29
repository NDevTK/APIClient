//! When each part of a request was done, as a page may read it.

use crate::Str;
use crate::field::record;

record! {
    pub struct Span {
        pub start: u32,
        pub end: u32,
    }
}

record! {
    /// Fetch §2.2.6 "fetch timing info" and what Resource Timing §4.3 The PerformanceResourceTiming Interface has beside it. Each time is in
    /// tenths of a millisecond, which is all that a page is told of one (High Resolution Time §8.1), since the request began. A part that
    /// was not done has the time of the one before it, and what is 0 to a page is 0.
    pub struct Timing {
        /// How many redirects there were and when, all 0 where one was of another origin.
        pub redirects: u32,
        pub redirect: Span,
        pub fetch: u32,
        pub lookup: Span,
        pub connect: Span,
        pub secure: u32,
        pub request: u32,
        pub response: u32,
        /// `firstInterimResponseStart` and `finalResponseHeadersStart`.
        pub interim: u32,
        pub head: u32,
        /// `nextHopProtocol`.
        pub protocol: Str<16>,
        /// Whether the HTTP cache had the answer.
        pub is_cached: bool,
        /// The headers `Content-Encoding` and `Server-Timing`, several values with a comma between two.
        pub encoding: Str<64>,
        pub server: Str<8192>,
    }
}

record! {
    /// What Resource Timing §4.3 has of a request that a page made, as far as its page may know that.
    pub struct Load {
        /// None of an answer of another origin that does not allow it: Resource Timing §4.6 "Timing-Allow-Origin".
        pub timing: Option<Timing>,
        /// The type that its headers say, as `mime_sniff::MimeType::minimized` has it, or empty, and its status, or 0.
        pub kind: Str<256>,
        pub status: u32,
        /// How long its body was before its codings, or 0 of one that comes in pieces, whose `Ends` says it.
        pub length: u64,
    }
}

impl Load {
    /// Of one that nothing may be known of.
    pub fn none() -> Load {
        Load {
            timing: None,
            kind: Str::cut(""),
            status: 0,
            length: 0,
        }
    }
}

impl Timing {
    /// Of a document that no request brought.
    pub fn none() -> Timing {
        let none = Span { start: 0, end: 0 };
        Timing {
            redirects: 0,
            redirect: none.clone(),
            fetch: 0,
            lookup: none.clone(),
            connect: none,
            secure: 0,
            request: 0,
            response: 0,
            interim: 0,
            head: 0,
            protocol: Str::cut(""),
            is_cached: false,
            encoding: Str::cut(""),
            server: Str::cut(""),
        }
    }
}
