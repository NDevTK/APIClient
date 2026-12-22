//! Chromium net/base/chunked_upload_data_stream_unittest.cc at 159.0.8154.112, case for case. A read that waits
//! for data is completed by AppendData, which returns the read's result as Chrome runs the read's callback.

use std::cell::RefCell;
use std::rc::Rc;

use super::chunked_upload_data_stream::{ChunkedUploadDataStream, StreamGone};
use super::io_buffer::IoBuffer;
use super::net_errors::*;
use super::upload_data_stream::UploadDataStream;

const K_TEST_DATA: &[u8] = b"0123456789";
const K_TEST_BUFFER_SIZE: usize = 1 << 14;

/// ReadSync: one read, which must complete at once.
fn read_sync(stream: &mut dyn UploadDataStream, buffer_size: usize) -> Vec<u8> {
    let buf = IoBuffer::new(buffer_size);
    let result = stream.read(&buf, buffer_size);
    let n =
        usize::try_from(result).unwrap_or_else(|_| panic!("a synchronous read answered {result}"));
    buf.span()[..n].to_vec()
}

/// The checks every case makes right after Init.
fn assert_initialized(stream: &ChunkedUploadDataStream) {
    assert!(!stream.is_in_memory());
    assert_eq!(stream.size(), 0, "Content-Length is 0 for chunked data");
    assert_eq!(stream.position(), 0);
    assert!(!stream.is_eof());
}

/// Data appended after the first read.
#[test]
fn append_once() {
    let mut stream = ChunkedUploadDataStream::new(0, false);
    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    let buf = IoBuffer::new(K_TEST_BUFFER_SIZE);
    assert_eq!(stream.read(&buf, K_TEST_BUFFER_SIZE), ERR_IO_PENDING);

    let read = stream
        .append_data(K_TEST_DATA, true)
        .expect("the waiting read completes");
    let read = usize::try_from(read).expect("not an error");
    assert_eq!(&buf.span()[..read], K_TEST_DATA);
    assert_eq!(stream.size(), 0);
    assert_eq!(stream.position(), K_TEST_DATA.len() as u64);
    assert!(stream.is_eof());
}

#[test]
fn append_once_before_read() {
    let mut stream = ChunkedUploadDataStream::new(0, false);
    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    assert_eq!(stream.append_data(K_TEST_DATA, true), None);
    assert_eq!(stream.size(), 0);
    assert_eq!(stream.position(), 0);
    assert!(!stream.is_eof());

    assert_eq!(read_sync(&mut stream, K_TEST_BUFFER_SIZE), K_TEST_DATA);
    assert_eq!(stream.size(), 0);
    assert_eq!(stream.position(), K_TEST_DATA.len() as u64);
    assert!(stream.is_eof());
}

#[test]
fn append_once_before_init() {
    let mut stream = ChunkedUploadDataStream::new(0, false);
    assert_eq!(stream.append_data(K_TEST_DATA, true), None);
    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    assert_eq!(read_sync(&mut stream, K_TEST_BUFFER_SIZE), K_TEST_DATA);
    assert_eq!(stream.size(), 0);
    assert_eq!(stream.position(), K_TEST_DATA.len() as u64);
    assert!(stream.is_eof());
}

#[test]
fn multiple_appends() {
    let mut stream = ChunkedUploadDataStream::new(0, false);
    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    let buf = IoBuffer::new(K_TEST_BUFFER_SIZE);
    for i in 0..K_TEST_DATA.len() {
        assert_eq!(stream.size(), 0);
        assert_eq!(stream.position(), i as u64);
        assert!(!stream.is_eof());
        assert_eq!(stream.read(&buf, K_TEST_BUFFER_SIZE), ERR_IO_PENDING);
        let completion = stream.append_data(&K_TEST_DATA[i..i + 1], i == K_TEST_DATA.len() - 1);
        assert_eq!(completion, Some(1));
        assert_eq!(buf.span()[0], K_TEST_DATA[i]);
    }

    assert_eq!(stream.size(), 0);
    assert_eq!(stream.position(), K_TEST_DATA.len() as u64);
    assert!(stream.is_eof());
}

#[test]
fn multiple_appends_between_reads() {
    let mut stream = ChunkedUploadDataStream::new(0, false);
    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    let buf = IoBuffer::new(K_TEST_BUFFER_SIZE);
    for i in 0..K_TEST_DATA.len() {
        assert_eq!(stream.position(), i as u64);
        assert!(!stream.is_eof());
        assert_eq!(
            stream.append_data(&K_TEST_DATA[i..i + 1], i == K_TEST_DATA.len() - 1),
            None
        );
        assert_eq!(stream.read(&buf, K_TEST_BUFFER_SIZE), 1);
        assert_eq!(buf.span()[0], K_TEST_DATA[i]);
    }

    assert_eq!(stream.position(), K_TEST_DATA.len() as u64);
    assert!(stream.is_eof());
}

/// Appends before Init are read as one.
#[test]
fn multiple_appends_before_init() {
    let mut stream = ChunkedUploadDataStream::new(0, false);
    assert_eq!(stream.append_data(&K_TEST_DATA[..1], false), None);
    assert_eq!(stream.append_data(&K_TEST_DATA[1..2], false), None);
    assert_eq!(stream.append_data(&K_TEST_DATA[2..], true), None);

    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    assert_eq!(read_sync(&mut stream, K_TEST_BUFFER_SIZE), K_TEST_DATA);
    assert_eq!(stream.position(), K_TEST_DATA.len() as u64);
    assert!(stream.is_eof());
}

#[test]
fn multiple_reads() {
    // A read size other than the write size, to test bounds checking.
    let read_size = K_TEST_DATA.len() + 3;

    let mut stream = ChunkedUploadDataStream::new(0, false);
    for last in [false, false, false, true] {
        assert_eq!(stream.append_data(K_TEST_DATA, last), None);
    }

    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    assert_eq!(read_sync(&mut stream, read_size), b"0123456789012");
    assert_eq!(stream.position(), read_size as u64);
    assert!(!stream.is_eof());

    assert_eq!(read_sync(&mut stream, read_size), b"3456789012345");
    assert_eq!(stream.position(), 2 * read_size as u64);
    assert!(!stream.is_eof());

    assert_eq!(read_sync(&mut stream, read_size), b"6789012345678");
    assert_eq!(stream.position(), 3 * read_size as u64);
    assert!(!stream.is_eof());

    assert_eq!(read_sync(&mut stream, read_size), b"9");
    assert_eq!(stream.position(), 4 * K_TEST_DATA.len() as u64);
    assert!(stream.is_eof());
}

#[test]
fn empty_upload() {
    let mut stream = ChunkedUploadDataStream::new(0, false);
    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    let buf = IoBuffer::new(K_TEST_BUFFER_SIZE);
    assert_eq!(stream.read(&buf, K_TEST_BUFFER_SIZE), ERR_IO_PENDING);

    assert_eq!(stream.append_data(&[], true), Some(0));
    assert_eq!(stream.position(), 0);
    assert!(stream.is_eof());
}

#[test]
fn empty_upload_ended_before_init() {
    let mut stream = ChunkedUploadDataStream::new(0, false);
    assert_eq!(stream.append_data(&[], true), None);

    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    assert_eq!(read_sync(&mut stream, K_TEST_BUFFER_SIZE), b"");
    assert_eq!(stream.position(), 0);
    assert!(stream.is_eof());
}

#[test]
fn rewind_after_complete() {
    let mut stream = ChunkedUploadDataStream::new(0, false);
    assert_eq!(stream.append_data(&K_TEST_DATA[..1], false), None);
    assert_eq!(stream.append_data(&K_TEST_DATA[1..], true), None);

    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    assert_eq!(read_sync(&mut stream, K_TEST_BUFFER_SIZE), K_TEST_DATA);
    assert_eq!(stream.position(), K_TEST_DATA.len() as u64);
    assert!(stream.is_eof());

    // Rewind the stream and repeat.
    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    assert_eq!(read_sync(&mut stream, K_TEST_BUFFER_SIZE), K_TEST_DATA);
    assert_eq!(stream.position(), K_TEST_DATA.len() as u64);
    assert!(stream.is_eof());
}

#[test]
fn rewind_while_reading() {
    let mut stream = ChunkedUploadDataStream::new(0, false);
    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    let buf = IoBuffer::new(K_TEST_BUFFER_SIZE);
    assert_eq!(stream.read(&buf, K_TEST_BUFFER_SIZE), ERR_IO_PENDING);

    assert_eq!(stream.init(), OK);
    assert_initialized(&stream);

    // Data added now completes no read: Init cancelled the pending one.
    assert_eq!(stream.append_data(K_TEST_DATA, true), None);

    assert_eq!(read_sync(&mut stream, K_TEST_BUFFER_SIZE), K_TEST_DATA);
    assert_eq!(stream.position(), K_TEST_DATA.len() as u64);
    assert!(stream.is_eof());
}

/// ChunkedUploadDataStream::Writer.
#[test]
fn chunked_upload_data_stream_writer() {
    let stream = Rc::new(RefCell::new(ChunkedUploadDataStream::new(0, false)));
    let writer = ChunkedUploadDataStream::create_writer(&stream);

    // Write before Init.
    assert_eq!(writer.append_data(&K_TEST_DATA[..1], false), Ok(None));
    assert_eq!(stream.borrow_mut().init(), OK);

    // Write after Init.
    assert_eq!(writer.append_data(&K_TEST_DATA[1..], false), Ok(None));

    assert_eq!(
        read_sync(&mut *stream.borrow_mut(), K_TEST_BUFFER_SIZE),
        K_TEST_DATA
    );

    // Appending fails, without crashing, once the stream is gone.
    drop(stream);
    assert_eq!(writer.append_data(K_TEST_DATA, true), Err(StreamGone));
}
