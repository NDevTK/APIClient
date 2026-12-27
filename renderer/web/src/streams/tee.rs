//! Streams §4.9.1 ReadableStreamDefaultTee and ReadableByteStreamTee: one stream read into two.

use super::bytes::seen;
use super::readable::{self, Asker, Readable, Reader, asker, flag, handle};
use super::{Algorithm, Cx, Do};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::object::{ObjectValue, tag};

record! {
    pub struct Tee = 88 {
        is_reading: u16,
        /// 1 for a stream of bytes.
        is_bytes: u32,
        from: Ref<Readable>,
        reader: Ref<Reader>,
        branches: [Ref<Readable>; 2],
        reasons: [Value; 2],
        /// Whether the branch asked while a read was under way, and whether it was canceled.
        reads_again: [u32; 2],
        is_canceled: [u32; 2],
        /// [[cancelPromise]].
        canceled: Value,
    }
}

pub fn at(v: Value) -> Ref<Tee> {
    v.as_handle::<{ tag::STATE }, _>()
        .expect("a stream that is read into two")
}

/// "Set reading to false."
pub fn reads_no_more(mem: &mut Mem, r: Ref<Tee>) {
    mem.edit(r).is_reading = 0;
}

impl Cx<'_, '_, '_> {
    /// The two branches of a stream that is not locked.
    pub fn tee(&mut self, from: Ref<Readable>) -> [Ref<Readable>; 2] {
        let source = self.s.mem.get(from).source;
        let is_bytes = self.s.mem.get(source).flags & flag::BYTES != 0;
        let (canceled, reader) = (self.promise(), self.acquire(from, false));
        let r = self.s.mem.make::<Tee>(0).0;
        let me = handle(r);
        let most = if is_bytes { 0.0 } else { 1.0 };
        let both = [
            [Algorithm::TeePull1, Algorithm::TeeCancel1],
            [Algorithm::TeePull2, Algorithm::TeeCancel2],
        ];
        let branches = both.map(|both| {
            let [pull, cancel] = both.map(Algorithm::value);
            self.create_readable(
                is_bytes,
                most,
                [pull, cancel, me, Value::HOLE],
                Value::UNDEFINED,
            )
        });
        let new = self.s.mem.edit(r);
        (new.is_bytes, new.from, new.reader) = (is_bytes.into(), from, reader);
        (new.branches, new.canceled) = (branches, canceled);
        new.reasons = [Value::UNDEFINED; 2];
        self.watch(r, reader);
        branches
    }

    /// An error of the stream is one of both branches.
    fn watch(&mut self, r: Ref<Tee>, reader: Ref<Reader>) {
        let closed = self.s.mem.get(reader).closed;
        self.upon(closed, Do::TeeRejected, [handle(r), handle(reader)]);
    }

    pub fn tee_rejected(&mut self, r: Ref<Tee>, reader: Value) {
        let (error, true) = self.came else {
            return;
        };
        if self.s.mem.get(r).reader != readable::reader(reader) {
            return;
        }
        for branch in self.s.mem.get(r).branches {
            let source = self.s.mem.get(branch).source;
            self.then(Do::ErrorSource, [handle(source), error]);
        }
        self.tell_canceled(r, [0, 1]);
    }

    /// Resolves [[cancelPromise]], unless both of these were canceled.
    fn tell_canceled(&mut self, r: Ref<Tee>, both: [usize; 2]) {
        let of = self.s.mem.get(r);
        let (canceled, is_done) = (of.canceled, both.iter().all(|i| of.is_canceled[*i] != 0));
        if !is_done {
            self.fulfil(canceled);
        }
    }

    pub fn tee_pull(&mut self, r: Ref<Tee>, branch: usize) {
        let of = self.s.mem.edit(r);
        if of.is_reading != 0 {
            of.reads_again[branch] = 1;
            return;
        }
        of.is_reading = 1;
        let (is_bytes, source) = (of.is_bytes != 0, of.branches[branch]);
        let source = self.s.mem.get(source).source;
        let request = if is_bytes {
            self.request(source)
        } else {
            Value::HOLE
        };
        if request == Value::HOLE {
            let reader = self.reader_for(r, false);
            let ask = asker(self.s.mem, Asker::Tee, [handle(r)]);
            return self.then(Do::Read, [handle(reader), ask]);
        }
        let view = self.view_of(request);
        let reader = self.reader_for(r, true);
        let ask = asker(
            self.s.mem,
            Asker::Tee,
            [handle(r), Value::int(branch as i32)],
        );
        self.then(Do::ReadInto, [handle(reader), view, Value::int(1), ask]);
    }

    /// The reader, of this kind from now on.
    fn reader_for(&mut self, r: Ref<Tee>, is_byob: bool) -> Ref<Reader> {
        let (reader, from) = (self.s.mem.get(r).reader, self.s.mem.get(r).from);
        if (self.s.mem.get(reader).is_byob != 0) == is_byob {
            return reader;
        }
        debug_assert!(
            self.s.mem.get(reader).asks.is_empty(),
            "one read is under way at a time"
        );
        self.release(reader);
        let reader = self.acquire(from, is_byob);
        self.s.mem.edit(r).reader = reader;
        self.watch(r, reader);
        reader
    }

    /// The chunk steps, a microtask behind the chunk. `asked`: the branch whose view was read into, or a hole.
    pub fn tee_chunk(&mut self, r: Ref<Tee>, chunk: Value, asked: Value) {
        let of = self.s.mem.edit(r);
        of.reads_again = [0, 0];
        let (branches, is_canceled, is_bytes) = (
            of.branches,
            of.is_canceled.map(|is| is != 0),
            of.is_bytes != 0,
        );
        let sources = branches.map(|branch| self.s.mem.get(branch).source);
        if !is_bytes {
            for i in 0..2 {
                if !is_canceled[i] {
                    self.then(Do::Enqueue, [handle(sources[i]), chunk]);
                }
            }
            return self.then(Do::TeeAgain, [handle(r)]);
        }
        let clone = |cx: &mut Self| {
            let of = seen(cx.s.mem, chunk).expect("the chunk of a stream of bytes");
            let buffer = cx.copied(Value::object(of.buffer), of.offset, of.length);
            cx.view(
                renderer_js::bytes::Element::Uint8 as u32,
                buffer,
                0,
                of.length,
            )
        };
        match asked.as_int() {
            None => {
                let second = if is_canceled == [false, false] {
                    clone(self)
                } else {
                    chunk
                };
                for (i, chunk) in [chunk, second].into_iter().enumerate() {
                    if !is_canceled[i] {
                        self.then(Do::EnqueueBytes, [handle(sources[i]), chunk]);
                    }
                }
            }
            Some(asked) => {
                let (asked, other) = (asked as usize, 1 - asked as usize);
                let copy = (!is_canceled[other]).then(|| clone(self));
                if !is_canceled[asked] {
                    self.then(Do::RespondNewView, [handle(sources[asked]), chunk]);
                }
                if let Some(copy) = copy {
                    self.then(Do::EnqueueBytes, [handle(sources[other]), copy]);
                }
            }
        }
        self.then(Do::TeeAgain, [handle(r)]);
    }

    pub fn tee_again(&mut self, r: Ref<Tee>) {
        let of = self.s.mem.edit(r);
        of.is_reading = 0;
        if let Some(branch) = of.reads_again.iter().position(|again| *again != 0) {
            self.tee_pull(r, branch);
        }
    }

    /// The close steps. `chunk`: a view without bytes for a read into a view, or a hole.
    pub fn tee_closed(&mut self, r: Ref<Tee>, chunk: Value, asked: Value) {
        reads_no_more(self.s.mem, r);
        let of = self.s.mem.get(r);
        let (branches, is_canceled, is_bytes) = (
            of.branches,
            of.is_canceled.map(|is| is != 0),
            of.is_bytes != 0,
        );
        let sources = branches.map(|branch| self.s.mem.get(branch).source);
        let first = asked.as_int().unwrap_or(0) as usize;
        for i in [first, 1 - first] {
            if !is_canceled[i] {
                let closes = if is_bytes {
                    Do::CloseBytes
                } else {
                    Do::CloseDefault
                };
                self.then(closes, [handle(sources[i])]);
            }
        }
        if is_bytes {
            let view = chunk.as_object().is_some();
            for i in [first, 1 - first] {
                if view && i == first {
                    if !is_canceled[i] {
                        self.then(Do::RespondNewView, [handle(sources[i]), chunk]);
                    }
                } else if (asked == Value::HOLE || view && !is_canceled[i])
                    && self.has_pendings(sources[i])
                {
                    self.then(Do::Respond, [handle(sources[i]), Value::int(0)]);
                }
            }
        }
        self.then(Do::TeeClosed, [handle(r)]);
    }

    pub fn tee_ended(&mut self, r: Ref<Tee>) {
        self.tell_canceled(r, [0, 1]);
    }

    pub fn tee_cancel(&mut self, r: Ref<Tee>, branch: usize, reason: Value) {
        let of = self.s.mem.edit(r);
        (of.is_canceled[branch], of.reasons[branch]) = (1, reason);
        let (canceled, from, reasons) = (of.canceled, of.from, of.reasons);
        if of.is_canceled == [1, 1] {
            let list = List::default().extend(self.s.mem, reasons);
            let both = self.s.array(list);
            self.then(Do::Cancel, [handle(from), both]);
            self.then(Do::ResolveCame, [canceled]);
        }
        self.then(Do::Give, [canceled]);
    }
}
