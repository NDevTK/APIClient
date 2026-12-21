//! socket.rs on Windows: the zone duplicates the socket into the process (WSADuplicateSocketW), and the frame
//! carries the WSAPROTOCOL_INFOW the process opens its copy from (WSASocketW with FROM_PROTOCOL_INFO), as
//! Chromium's network::TransferableSocket moves one.

use std::os::windows::io::{FromRawSocket, IntoRawSocket, OwnedSocket};

use windows_sys::Win32::Networking::WinSock::{
    FIONBIO, FROM_PROTOCOL_INFO, INVALID_SOCKET, SOCKET, WSA_FLAG_NO_HANDLE_INHERIT,
    WSA_FLAG_OVERLAPPED, WSADATA, WSADuplicateSocketW, WSAGetLastError, WSAPROTOCOL_INFOW,
    WSASocketW, WSAStartup, ioctlsocket,
};

pub(crate) type RawSocket = std::os::windows::io::RawSocket;

/// Nothing goes beside the bytes: the protocol info is in them.
#[derive(Default)]
pub(crate) struct Attached;

#[derive(Default)]
pub(crate) struct Inbox;

const INFO: usize = std::mem::size_of::<WSAPROTOCOL_INFOW>();

pub(crate) fn hand_off(socket: OwnedSocket, target: u32) -> std::io::Result<(Vec<u8>, Attached)> {
    // The zone's handle closes when `socket` drops at the end of this call; the target holds its own copy.
    let raw = socket.into_raw_socket() as SOCKET;
    // SAFETY: a zeroed WSAPROTOCOL_INFOW is valid output storage.
    let mut info: WSAPROTOCOL_INFOW = unsafe { std::mem::zeroed() };
    // SAFETY: `raw` is a live socket this call owns and `info` is writable.
    let rc = unsafe { WSADuplicateSocketW(raw, target, &mut info) };
    let err = if rc == 0 {
        0
    } else {
        // SAFETY: reads this thread's last Winsock error.
        unsafe { WSAGetLastError() }
    };
    // SAFETY: the zone's own handle, released once its duplicate exists.
    unsafe { windows_sys::Win32::Networking::WinSock::closesocket(raw) };
    if rc != 0 {
        return Err(std::io::Error::from_raw_os_error(err));
    }
    // SAFETY: WSAPROTOCOL_INFOW is plain data of INFO bytes.
    let bytes = unsafe {
        std::slice::from_raw_parts((&info as *const WSAPROTOCOL_INFOW).cast::<u8>(), INFO)
    };
    Ok((bytes.to_vec(), Attached))
}

/// All of `bytes`, which carry the socket's protocol info, on `chan`.
pub(crate) fn write_handing(
    chan: &super::Stream,
    bytes: Vec<u8>,
    Attached: Attached,
) -> std::io::Result<()> {
    use std::io::Write;
    let mut w = chan;
    w.write_all(&bytes)?;
    w.flush()
}

pub(crate) fn read_receiving(
    chan: &super::Stream,
    buf: &mut [u8],
    _inbox: &mut Inbox,
) -> std::io::Result<usize> {
    use std::io::Read;
    let mut r = chan;
    r.read(buf)
}

/// Winsock initialized for this process, version 2.2, once: WSASocketW refuses a process that has not
/// (WSANOTINITIALISED), and a receiver need not link anything else that does. WSAStartup counts its callers,
/// so another library's own startup and cleanup leave this one standing; it is never cleaned up.
fn winsock() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        // SAFETY: a zeroed WSADATA is valid output storage.
        let mut data: WSADATA = unsafe { std::mem::zeroed() };
        // SAFETY: a writable WSADATA.
        let rc = unsafe { WSAStartup(0x0202, &mut data) };
        assert!(rc == 0, "WSAStartup failed: Winsock error {rc}");
    });
}

pub(crate) fn take(_inbox: &mut Inbox, bytes: &[u8]) -> OwnedSocket {
    winsock();
    assert!(
        bytes.len() == INFO,
        "a socket handed to a Windows process carries its {INFO}-byte WSAPROTOCOL_INFOW, and this one {}",
        bytes.len()
    );
    // SAFETY: a zeroed WSAPROTOCOL_INFOW is valid storage, filled from the zone's bytes of its exact size.
    let info: WSAPROTOCOL_INFOW = unsafe {
        let mut info = std::mem::zeroed::<WSAPROTOCOL_INFOW>();
        std::ptr::copy_nonoverlapping(
            bytes.as_ptr(),
            (&mut info as *mut WSAPROTOCOL_INFOW).cast(),
            INFO,
        );
        info
    };
    // SAFETY: `info` describes a socket the zone duplicated into this process.
    let s = unsafe {
        WSASocketW(
            FROM_PROTOCOL_INFO,
            FROM_PROTOCOL_INFO,
            FROM_PROTOCOL_INFO,
            &info,
            0,
            WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT,
        )
    };
    // SAFETY: reads this thread's last Winsock error.
    let err = unsafe { WSAGetLastError() };
    assert!(
        s != INVALID_SOCKET,
        "WSASocketW refused the socket the zone duplicated into this process: Winsock error {err}"
    );
    // SAFETY: `s` is a valid socket this process now owns, which nothing else holds.
    let socket = unsafe { OwnedSocket::from_raw_socket(s as RawSocket) };
    let mut nonblocking = 1;
    // SAFETY: `s` is the live socket `socket` owns, and `nonblocking` is ioctlsocket's in-out argument.
    let rc = unsafe { ioctlsocket(s, FIONBIO, &mut nonblocking) };
    assert!(
        rc == 0,
        "ioctlsocket(FIONBIO) on a socket this process owns failed"
    );
    socket
}
