//! Chromium net/base/auth.h at 159.0.8154.112: the challenge an authentication prompt shows the person, and the
//! credentials they answer it with.

use crate::base::scheme_host_port::SchemeHostPort;

/// AuthChallengeInfo: who challenged (a proxy or a server, by its origin), with which scheme and realm, the
/// challenge's bytes as the header held them, and the path it was met on (`/` for a proxy's).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuthChallengeInfo {
    pub is_proxy: bool,
    pub challenger: SchemeHostPort,
    pub scheme: String,
    pub realm: String,
    pub challenge: Vec<u8>,
    pub path: String,
}

impl AuthChallengeInfo {
    /// MatchesExceptPath.
    pub fn matches_except_path(&self, other: &AuthChallengeInfo) -> bool {
        self.is_proxy == other.is_proxy
            && self.challenger == other.challenger
            && self.scheme == other.scheme
            && self.realm == other.realm
            && self.challenge == other.challenge
    }
}

/// AuthCredentials: a username and password. Chrome holds them as UTF-16; the person types them as text, so
/// they are held here as Rust strings, which are what UTF16ToUTF8 makes of them where a scheme encodes them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuthCredentials {
    username: String,
    password: String,
}

impl AuthCredentials {
    pub fn new(username: &str, password: &str) -> Self {
        Self {
            username: username.to_owned(),
            password: password.to_owned(),
        }
    }

    pub fn set(&mut self, username: &str, password: &str) {
        self.username = username.to_owned();
        self.password = password.to_owned();
    }

    /// Equals.
    pub fn equals(&self, other: &AuthCredentials) -> bool {
        self == other
    }

    /// Empty: no username and no password.
    pub fn is_empty(&self) -> bool {
        self.username.is_empty() && self.password.is_empty()
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn password(&self) -> &str {
        &self.password
    }
}
