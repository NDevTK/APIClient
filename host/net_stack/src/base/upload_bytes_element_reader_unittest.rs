//! Chromium net/base/upload_bytes_element_reader_unittest.cc at 159.0.8154.112, case for case. Every call
//! completes at once, so a callback that runs is a failure.

use super::io_buffer::IoBuffer;
use super::net_errors::*;
use super::upload_bytes_element_reader::UploadBytesElementReader;
use super::upload_element_reader::{CompletionOnceCallback, UploadElementReader};

const BYTES: &[u8] = b"123abc";

fn no_callback() -> CompletionOnceCallback {
    Box::new(|result| panic!("an in-memory reader ran its callback with {result}"))
}

/// SetUp.
fn reader() -> Box<dyn UploadElementReader> {
    let mut reader: Box<dyn UploadElementReader> =
        Box::new(UploadBytesElementReader::new(BYTES.to_vec()));
    assert_eq!(reader.init(no_callback()), OK);
    assert_eq!(reader.get_content_length(), BYTES.len() as u64);
    assert_eq!(reader.bytes_remaining(), BYTES.len() as u64);
    assert!(reader.is_in_memory());
    reader
}

#[test]
fn read_partially() {
    let mut reader = reader();
    let half_size = BYTES.len() / 2;
    let buf = IoBuffer::new(half_size);
    assert_eq!(
        reader.read(&buf, buf.size(), no_callback()),
        buf.size() as NetError
    );
    assert_eq!(reader.bytes_remaining(), (BYTES.len() - buf.size()) as u64);
    assert_eq!(&*buf.span(), &BYTES[..half_size]);
}

#[test]
fn read_all() {
    let mut reader = reader();
    let buf = IoBuffer::new(BYTES.len());
    assert_eq!(
        reader.read(&buf, buf.size(), no_callback()),
        buf.size() as NetError
    );
    assert_eq!(reader.bytes_remaining(), 0);
    assert_eq!(&*buf.span(), BYTES);
    // Read again.
    assert_eq!(reader.read(&buf, buf.size(), no_callback()), 0);
}

#[test]
fn read_too_much() {
    let mut reader = reader();
    let too_large_size = BYTES.len() * 2;
    let buf = IoBuffer::new(too_large_size);
    assert_eq!(
        reader.read(&buf, buf.size(), no_callback()),
        BYTES.len() as NetError
    );
    assert_eq!(reader.bytes_remaining(), 0);
    assert_eq!(&buf.span()[..BYTES.len()], BYTES);
}

#[test]
fn multiple_init() {
    let mut reader = reader();
    let buf = IoBuffer::new(BYTES.len());

    // Read all.
    assert_eq!(
        reader.read(&buf, buf.size(), no_callback()),
        buf.size() as NetError
    );
    assert_eq!(reader.bytes_remaining(), 0);
    assert_eq!(&*buf.span(), BYTES);

    // Init again to reset the state.
    assert_eq!(reader.init(no_callback()), OK);
    assert_eq!(reader.get_content_length(), BYTES.len() as u64);
    assert_eq!(reader.bytes_remaining(), BYTES.len() as u64);

    // Read again.
    assert_eq!(
        reader.read(&buf, buf.size(), no_callback()),
        buf.size() as NetError
    );
    assert_eq!(reader.bytes_remaining(), 0);
    assert_eq!(&*buf.span(), BYTES);
}
