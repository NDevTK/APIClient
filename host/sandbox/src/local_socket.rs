//! A socket another process of the same person on this machine reaches by its address: a Unix domain socket in a
//! directory only the person enters, a named pipe on Windows that refuses remote clients. Blocking, for a thread
//! of its own.

use std::io::{Read, Write};

use crate::backend;

pub struct Listener(backend::local_socket::Listener);

impl Listener {
    /// A new socket at an address no other has.
    pub fn bind() -> std::io::Result<Listener> {
        backend::local_socket::Listener::bind().map(Listener)
    }

    /// What `connect` takes: one line of text.
    pub fn address(&self) -> &str {
        self.0.address()
    }

    /// The next process that connects.
    pub fn accept(&self) -> std::io::Result<Stream> {
        self.0.accept().map(Stream)
    }
}

pub struct Stream(backend::Stream);

/// The socket at `address`, which another process bound. One whose directory another user made is refused.
pub fn connect(address: &str) -> std::io::Result<Stream> {
    backend::local_socket::connect(address).map(Stream)
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        (&self.0).read(buf)
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        (&self.0).write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        (&self.0).flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_one_end_writes_the_other_reads() {
        let l = Listener::bind().expect("a socket");
        let address = l.address().to_owned();
        let there = std::thread::spawn(move || {
            let mut s = connect(&address).expect("the bound address");
            s.write_all(b"start\n").expect("a write");
            let mut answer = String::new();
            s.read_to_string(&mut answer).expect("a read to the end");
            answer
        });
        let mut s = l.accept().expect("a connection");
        let mut b = [0; 6];
        s.read_exact(&mut b).expect("the whole line");
        assert_eq!(&b, b"start\n");
        s.write_all(b"opened\n").expect("a write");
        drop(s);
        assert_eq!(there.join().expect("the other end"), "opened\n");
    }

    #[test]
    fn an_address_nothing_listens_at_refuses() {
        let l = Listener::bind().expect("a socket");
        let address = l.address().to_owned();
        drop(l);
        assert!(connect(&address).is_err());
    }
}
