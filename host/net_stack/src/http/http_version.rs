//! Chromium net/http/http_version.h at 159.0.8154.112: an HTTP version, ordered major first.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HttpVersion {
    major: u16,
    minor: u16,
}

impl HttpVersion {
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    pub const fn major_value(self) -> u16 {
        self.major
    }

    pub const fn minor_value(self) -> u16 {
        self.minor
    }
}
