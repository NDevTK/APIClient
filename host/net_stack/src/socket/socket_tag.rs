//! Chromium net/socket/socket_tag.h at 159.0.8154.112 on a platform that is not Android: a socket's traffic
//! accounting tag, which has no fields there, so every tag is the default and equals every other.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SocketTag;
