//! When each part of a send was done, as the network process tells the zone behind its reply's head: what of Chromium's
//! network.mojom.LoadTimingInfo a page may read (Resource Timing §4.3 The PerformanceResourceTiming Interface).

use crate::protocol::{Malformed, Reader, Writer};

/// All in microseconds since the process had the send.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadTiming {
    /// Of the connection, where it was made for this send.
    pub connection: Option<ConnectTiming>,
    pub request_start: u64,
    /// The first byte of the first head, an informational one's included, and of the final one.
    pub response_start: u64,
    pub head_start: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConnectTiming {
    /// None of a connection through a proxy.
    pub lookup: Option<[u64; 2]>,
    /// With its TLS handshake, whose begin is `secure`.
    pub connect: [u64; 2],
    pub secure: Option<u64>,
}

fn write(w: &mut Writer, time: Option<u64>) {
    w.u8(u8::from(time.is_some()));
    w.u64(time.unwrap_or_default());
}

fn read(r: &mut Reader<'_>) -> Result<Option<u64>, Malformed> {
    let is_there = match r.u8()? {
        0 => false,
        1 => true,
        k => return Err(Malformed(format!("a time's flag {k}"))),
    };
    let time = r.u64()?;
    Ok(is_there.then_some(time))
}

impl LoadTiming {
    pub(crate) fn write(&self, w: &mut Writer) {
        let of = self.connection;
        write(w, of.map(|of| of.connect[0]));
        write(w, of.map(|of| of.connect[1]));
        for side in 0..2 {
            write(w, of.and_then(|of| Some(of.lookup?[side])));
        }
        write(w, of.and_then(|of| of.secure));
        for time in [self.request_start, self.response_start, self.head_start] {
            w.u64(time);
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<LoadTiming, Malformed> {
        let both = |a: Option<u64>, b: Option<u64>| Some([a?, b?]);
        let connect = both(read(r)?, read(r)?);
        let lookup = both(read(r)?, read(r)?);
        let secure = read(r)?;
        Ok(LoadTiming {
            connection: connect.map(|connect| ConnectTiming {
                lookup,
                connect,
                secure,
            }),
            request_start: r.u64()?,
            response_start: r.u64()?,
            head_start: r.u64()?,
        })
    }
}
