//! Streams §4.5 The ReadableStreamBYOBReader class, §4.7 The ReadableByteStreamController class and §4.8 The ReadableStreamBYOBRequest
//! class: a stream of bytes, which a reader may take into a buffer of its own.

use super::readable::{self, Asker, Readable, Reader, Source, State, asker, flag, handle, is, of};
use super::{Cx, Do, does as doing, task};
use crate::given::Given;
use crate::member::{Act, Built, NEW, does, type_error, web};
use crate::platform;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::bytes::{Bytes, ELEMENTS, Element, Window};
use renderer_js::object::{Class, Object, ObjectValue, Row, tag};
use renderer_js::realm::Intrinsic;

record! {
    /// §4.7.2 "Pull-into descriptor".
    pub struct Into = 83 {
        /// A `Kind`.
        reader: u16,
        /// The number of an `Element`, or `VIEW` for a DataView.
        view: u32,
        buffer: Value,
        /// Its length.
        room: u32,
        offset: u32,
        length: u32,
        filled: u32,
        least: u32,
        size: u32,
    }
}

record! {
    /// §4.8.2: a ReadableStreamBYOBRequest.
    pub struct Request = 84 {
        gap: u16,
        gap2: u32,
        /// None once it was answered.
        source: Ref<Source>,
        view: Value,
    }
}

const VIEW: u32 = ELEMENTS.len() as u32;

/// §4.7.2 "Reader type".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
enum Kind {
    Default = 0,
    Byob,
    None,
}

pub fn into(v: Value) -> Ref<Into> {
    v.as_handle::<{ tag::STATE }, _>()
        .expect("a pull-into descriptor")
}

/// A view as its buffer, where it begins and how many bytes it has, or none where its buffer has no bytes any more.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub buffer: Ref<Object>,
    pub offset: u32,
    pub length: u32,
    /// Elements, and the number of their kind or `VIEW`.
    pub count: u32,
    kind: u32,
    size: u32,
}

pub fn seen(mem: &Mem, v: Value) -> Option<Seen> {
    let r = v.as_object()?;
    let window = Window::of(mem, r);
    let count = window.now(mem)?;
    let size = window.element.size();
    Some(Seen {
        buffer: window.buffer,
        offset: window.offset,
        length: count * size,
        count,
        kind: if mem.get(r).is(Class::DataView) {
            VIEW
        } else {
            window.element as u32
        },
        size,
    })
}

fn room(mem: &Mem, buffer: Ref<Object>) -> u32 {
    mem.get(Bytes::at(mem, buffer)).length()
}

fn is_detached(mem: &Mem, buffer: Ref<Object>) -> bool {
    mem.get(Bytes::at(mem, buffer)).is_detached()
}

/// Streams §8.3 CanTransferArrayBuffer ( O ) fails for the memory of an instance of WebAssembly.
fn is_kept(mem: &Mem, buffer: Ref<Object>) -> bool {
    mem.get(Bytes::at(mem, buffer)).is_memory()
}

const KEPT: &str = "The buffer of a WebAssembly.Memory cannot be transferred";

impl Cx<'_, '_, '_> {
    /// Streams §8.3 TransferArrayBuffer: the bytes in a new buffer, and none in the old one.
    pub fn transferred(&mut self, buffer: Ref<Object>) -> Ref<Object> {
        let from = Bytes::at(self.s.mem, buffer);
        let new = Bytes::take(self.s.mem, from);
        let above = self
            .s
            .interpreter
            .intrinsic(self.s.mem, Intrinsic::BufferPrototype);
        self.s.interpreter.buffer_under(self.s.mem, new, above)
    }

    /// A new view of the realm's own class of that kind.
    pub fn view(&mut self, kind: u32, buffer: Value, offset: u32, length: u32) -> Value {
        let element = ELEMENTS.get(kind as usize).copied();
        let window = Window {
            buffer: buffer.as_object().expect("a buffer"),
            offset,
            length: Some(length / element.map_or(1, Element::size)),
            element: element.unwrap_or(Element::Uint8),
        };
        let r = match element {
            Some(_) => self.s.interpreter.typed_array(self.s.mem, window),
            None => {
                let above = self
                    .s
                    .interpreter
                    .intrinsic(self.s.mem, Intrinsic::DataViewPrototype);
                let cells = window.cells();
                self.s
                    .interpreter
                    .object_of(self.s.mem, Class::DataView, above, &cells)
            }
        };
        Value::object(r)
    }

    /// The bytes of a buffer in one of their own.
    pub fn copied(&mut self, buffer: Value, offset: u32, length: u32) -> Value {
        let new = self.s.interpreter.new_buffer(self.s.mem, length);
        self.copy(buffer, offset, Value::object(new), 0, length);
        Value::object(new)
    }

    fn copy(&mut self, from: Value, at: u32, to: Value, place: u32, length: u32) {
        let [from, to] =
            [from, to].map(|v| Bytes::at(self.s.mem, v.as_object().expect("a buffer")));
        self.s.work.charge(1 + u64::from(length / 8));
        Bytes::copy(self.s.mem, from, at, to, place, length);
    }

    /// §4.9.5 ReadableByteStreamControllerInvalidateBYOBRequest.
    fn invalidate(&mut self, source: Ref<Source>) {
        let request = std::mem::replace(&mut self.s.mem.edit(source).request, Value::HOLE);
        self.s.mem.edit(source).request_object = Value::HOLE;
        if let Some(request) = request.as_handle::<{ tag::STATE }, Request>() {
            let of = self.s.mem.edit(request);
            (of.source, of.view) = (Ref::NONE, Value::NULL);
        }
    }

    /// §4.9.5 ReadableByteStreamControllerClearPendingPullIntos.
    pub fn clear_pendings(&mut self, source: Ref<Source>) {
        if self.s.mem.get(source).flags & flag::BYTES != 0 {
            self.invalidate(source);
            self.s.mem.edit(source).pendings = List::default();
        }
    }

    /// [[ReleaseSteps]].
    pub fn release_bytes(&mut self, source: Ref<Source>) {
        if let Some(first) = self.first(source) {
            self.s.mem.edit(first).reader = Kind::None as u16;
            let one = List::default().push(self.s.mem, handle(first));
            self.s.mem.edit(source).pendings = one;
        }
    }

    fn first(&self, source: Ref<Source>) -> Option<Ref<Into>> {
        self.s.mem.get(source).pendings.get(self.s.mem, 0).map(into)
    }

    fn add_pending(&mut self, source: Ref<Source>, new: Ref<Into>) {
        let pendings = self
            .s
            .mem
            .get(source)
            .pendings
            .push(self.s.mem, handle(new));
        self.s.mem.edit(source).pendings = pendings;
    }

    /// §4.9.5 ReadableByteStreamControllerShiftPendingPullInto.
    fn shift(&mut self, source: Ref<Source>) -> Ref<Into> {
        debug_assert!(
            self.s.mem.get(source).request == Value::HOLE,
            "a request says what is first"
        );
        let pendings = self.s.mem.get(source).pendings;
        let first = pendings.get(self.s.mem, 0).map(into);
        let rest: Vec<Value> = (1..pendings.len())
            .filter_map(|i| pendings.get(self.s.mem, i))
            .collect();
        let rest = List::default().extend(self.s.mem, rest);
        self.s.mem.edit(source).pendings = rest;
        first.expect("a descriptor is there")
    }

    fn has_asks(&self, r: Ref<Readable>, is_byob: bool) -> bool {
        readable::count(self.s.mem, r, is_byob) > 0
    }

    /// Whether the stream is read by a reader of this kind.
    fn is_read(&self, r: Ref<Readable>, is_byob: bool) -> bool {
        let reader = self.s.mem.get(r).reader.some();
        reader.is_some_and(|reader| (self.s.mem.get(reader).is_byob != 0) == is_byob)
    }

    /// §4.9.5 ReadableByteStreamControllerHandleQueueDrain.
    fn drained(&mut self, source: Ref<Source>) {
        let of = self.s.mem.get(source);
        if of.total == 0.0 && of.flags & flag::CLOSES != 0 {
            let r = of.stream;
            self.forget(source);
            self.close_readable(r);
        } else {
            self.call_pull(source);
        }
    }

    /// [[PullSteps]].
    pub fn pull_bytes(&mut self, source: Ref<Source>, ask: Value) -> Result<(), Stop> {
        let of = self.s.mem.get(source);
        let (r, chunk) = (of.stream, of.chunk);
        if of.total > 0.0 {
            self.fill_ask(source, ask);
            return Ok(());
        }
        if chunk != 0 {
            let buffer = self.s.interpreter.new_buffer(self.s.mem, chunk);
            let new = self.s.mem.make::<Into>(0).0;
            let of = self.s.mem.edit(new);
            (of.reader, of.view, of.buffer) = (
                Kind::Default as u16,
                Element::Uint8 as u32,
                Value::object(buffer),
            );
            (of.room, of.length, of.least, of.size) = (chunk, chunk, 1, 1);
            self.add_pending(source, new);
        }
        self.add_ask(r, ask);
        self.call_pull(source);
        Ok(())
    }

    /// §4.9.5 ReadableByteStreamControllerFillReadRequestFromQueue.
    fn fill_ask(&mut self, source: Ref<Source>, ask: Value) {
        let [buffer, offset, length] = self.taken(source);
        let [offset, length] = [offset, length].map(|v| v.as_number().expect("a number") as u32);
        self.s.mem.edit(source).total -= f64::from(length);
        self.drained(source);
        let view = self.view(Element::Uint8 as u32, buffer, offset, length);
        self.then(Do::Chunk, [ask, view]);
    }

    /// §4.9.5 ReadableByteStreamControllerEnqueueChunkToQueue.
    fn queue_bytes(&mut self, source: Ref<Source>, buffer: Value, offset: u32, length: u32) {
        let cells = [
            buffer,
            Value::number(offset.into()),
            Value::number(length.into()),
        ];
        let queue = self.s.mem.get(source).queue.extend(self.s.mem, cells);
        let of = self.s.mem.edit(source);
        (of.queue, of.total) = (queue, of.total + f64::from(length));
    }

    /// §4.9.5 ReadableByteStreamControllerEnqueueDetachedPullIntoToQueue.
    fn queue_detached(&mut self, source: Ref<Source>, from: Ref<Into>) {
        let of = self.s.mem.get(from);
        let (buffer, offset, filled) = (of.buffer, of.offset, of.filled);
        if filled > 0 {
            let copy = self.copied(buffer, offset, filled);
            self.queue_bytes(source, copy, 0, filled);
        }
        self.shift(source);
    }

    /// §4.9.5 ReadableByteStreamControllerFillPullIntoDescriptorFromQueue: whether it has enough.
    fn fill(&mut self, source: Ref<Source>, into: Ref<Into>) -> bool {
        let of = self.s.mem.get(into);
        let (buffer, size, start) = (of.buffer, of.size, of.offset);
        let total = self.s.mem.get(source).total as u32;
        let most = total.min(of.length - of.filled);
        let whole = (of.filled + most) / size * size;
        let is_ready = whole >= of.least;
        let mut left = if is_ready { whole - of.filled } else { most };
        while left > 0 {
            let at = self.s.mem.get(source);
            let (queue, first) = (at.queue, at.first);
            let number = |cx: &Self, i| {
                queue
                    .get(cx.s.mem, first + i)
                    .and_then(|v| v.as_number())
                    .expect("a number") as u32
            };
            let from = queue
                .get(self.s.mem, first)
                .expect("the queue has so many bytes");
            let (offset, length) = (number(self, 1), number(self, 2));
            let count = left.min(length);
            let filled = self.s.mem.get(into).filled;
            self.copy(from, offset, buffer, start + filled, count);
            if count == length {
                self.taken::<3>(source);
            } else {
                queue.set(
                    self.s.mem,
                    first + 1,
                    Value::number((offset + count).into()),
                );
                queue.set(
                    self.s.mem,
                    first + 2,
                    Value::number((length - count).into()),
                );
            }
            self.s.mem.edit(source).total -= f64::from(count);
            self.s.mem.edit(into).filled += count;
            left -= count;
        }
        is_ready
    }

    /// §4.9.5 ReadableByteStreamControllerProcessPullIntoDescriptorsUsingQueue.
    fn process(&mut self, source: Ref<Source>) -> Vec<Ref<Into>> {
        let mut filled = Vec::new();
        while let Some(first) = self.first(source) {
            if self.s.mem.get(source).total == 0.0 {
                break;
            }
            if self.fill(source, first) {
                self.shift(source);
                filled.push(first);
            }
        }
        filled
    }

    /// §4.9.5 ReadableByteStreamControllerCommitPullIntoDescriptor.
    pub fn commit(&mut self, source: Ref<Source>, into: Ref<Into>) {
        let r = self.s.mem.get(source).stream;
        let is_done = is(self.s.mem, r, State::Closed);
        let of = self.s.mem.get(into);
        let (view, buffer, offset, filled, is_byob) = (
            of.view,
            of.buffer,
            of.offset,
            of.filled,
            of.reader == Kind::Byob as u16,
        );
        let buffer = self.transferred(buffer.as_object().expect("a buffer"));
        let view = self.view(view, Value::object(buffer), offset, filled);
        let ask = self.next_ask(r, is_byob);
        self.then(if is_done { Do::Close } else { Do::Chunk }, [ask, view]);
    }

    fn commit_all(&mut self, source: Ref<Source>, all: Vec<Ref<Into>>) {
        for into in all {
            self.then(Do::Commit, [handle(source), handle(into)]);
        }
    }

    /// §4.9.5 ReadableByteStreamControllerEnqueue.
    pub fn enqueue_bytes(&mut self, source: Ref<Source>, chunk: Value) -> Result<(), Stop> {
        if !self.can_enqueue(source) {
            return Ok(());
        }
        let r = self.s.mem.get(source).stream;
        let Some(seen) = seen(self.s.mem, chunk) else {
            let error = self.type_error("Cannot enqueue a chunk whose buffer is detached");
            self.fail(error);
            return Ok(());
        };
        if is_kept(self.s.mem, seen.buffer) {
            let error = self.type_error(KEPT);
            self.throw(error);
            return Ok(());
        }
        let buffer = Value::object(self.transferred(seen.buffer));
        if let Some(first) = self.first(source) {
            let old = self.s.mem.get(first).buffer.as_object().expect("a buffer");
            if is_detached(self.s.mem, old) {
                let error = self.type_error("The BYOB request's buffer has been detached");
                self.fail(error);
                return Ok(());
            }
            self.invalidate(source);
            let new = Value::object(self.transferred(old));
            self.s.mem.edit(first).buffer = new;
            if self.s.mem.get(first).reader == Kind::None as u16 {
                self.queue_detached(source, first);
            }
        }
        if self.is_read(r, false) {
            // §4.9.5 ReadableByteStreamControllerProcessReadRequestsUsingQueue.
            while self.has_asks(r, false) && self.s.mem.get(source).total > 0.0 {
                let ask = self.next_ask(r, false);
                self.fill_ask(source, ask);
            }
            if self.has_asks(r, false) {
                if self.first(source).is_some() {
                    self.shift(source);
                }
                let view = self.view(Element::Uint8 as u32, buffer, seen.offset, seen.length);
                let ask = self.next_ask(r, false);
                self.then(Do::Chunk, [ask, view]);
            } else {
                self.queue_bytes(source, buffer, seen.offset, seen.length);
            }
        } else if self.is_read(r, true) {
            self.queue_bytes(source, buffer, seen.offset, seen.length);
            let filled = self.process(source);
            self.commit_all(source, filled);
        } else {
            self.queue_bytes(source, buffer, seen.offset, seen.length);
        }
        self.then(Do::CallPull, [handle(source)]);
        Ok(())
    }

    /// §4.9.5 ReadableByteStreamControllerClose.
    pub fn close_bytes(&mut self, source: Ref<Source>) {
        if !self.can_enqueue(source) {
            return;
        }
        if self.s.mem.get(source).total > 0.0 {
            self.s.mem.edit(source).flags |= flag::CLOSES;
            return;
        }
        if let Some(first) = self.first(source) {
            let of = self.s.mem.get(first);
            if !of.filled.is_multiple_of(of.size) {
                let error = self.type_error("Failed to execute 'close' on 'ReadableByteStreamController': Cannot close while responding");
                self.error_source(source, error);
                return self.refuse(error);
            }
        }
        self.forget(source);
        let r = self.s.mem.get(source).stream;
        self.close_readable(r);
    }

    /// §4.9.5 ReadableByteStreamControllerPullInto, of the reader of a stream that is no more than closed, and before it §4.9.3
    /// ReadableStreamBYOBReaderRead.
    pub fn read_into(
        &mut self,
        reader: Ref<Reader>,
        view: Value,
        least: Value,
        ask: Value,
    ) -> Result<(), Stop> {
        let r = self.s.mem.get(reader).stream;
        self.s.mem.edit(r).is_disturbed = 1;
        if is(self.s.mem, r, State::Errored) {
            let error = self.s.mem.get(r).error;
            self.error_steps(ask, error);
            return Ok(());
        }
        let source = self.s.mem.get(r).source;
        let seen = seen(self.s.mem, view).expect("checked by who calls");
        if is_kept(self.s.mem, seen.buffer) {
            let error = self.type_error(KEPT);
            self.error_steps(ask, error);
            return Ok(());
        }
        let buffer = Value::object(self.transferred(seen.buffer));
        let new = self.s.mem.make::<Into>(0).0;
        let room = room(self.s.mem, buffer.as_object().expect("a buffer"));
        let of = self.s.mem.edit(new);
        (of.reader, of.view, of.buffer, of.room) = (Kind::Byob as u16, seen.kind, buffer, room);
        (of.offset, of.length, of.size) = (seen.offset, seen.length, seen.size);
        of.least = least.as_number().expect("a number") as u32 * seen.size;
        if self.first(source).is_some() {
            self.add_pending(source, new);
            self.add_ask(r, ask);
            return Ok(());
        }
        if is(self.s.mem, r, State::Closed) {
            let empty = self.view(seen.kind, buffer, seen.offset, 0);
            self.close_steps(ask, empty);
            return Ok(());
        }
        if self.s.mem.get(source).total > 0.0 {
            if self.fill(source, new) {
                let (offset, filled) = (seen.offset, self.s.mem.get(new).filled);
                let buffer = Value::object(self.transferred(buffer.as_object().expect("a buffer")));
                let view = self.view(seen.kind, buffer, offset, filled);
                self.drained(source);
                self.then(Do::Chunk, [ask, view]);
                return Ok(());
            }
            if self.s.mem.get(source).flags & flag::CLOSES != 0 {
                let error = self.type_error(
                    "Cannot fill the view: the stream ends in the middle of an element",
                );
                self.error_source(source, error);
                self.then(Do::Error, [ask, error]);
                return Ok(());
            }
        }
        self.add_pending(source, new);
        self.add_ask(r, ask);
        self.call_pull(source);
        Ok(())
    }

    /// §4.9.5 ReadableByteStreamControllerRespond.
    pub fn respond(&mut self, source: Ref<Source>, count: Value) -> Result<(), Stop> {
        let count = count.as_number().expect("a number");
        let first = self
            .first(source)
            .expect("a request is of the first descriptor");
        let r = self.s.mem.get(source).stream;
        let of = self.s.mem.get(first);
        let (buffer, filled, length) = (of.buffer, of.filled, of.length);
        if is(self.s.mem, r, State::Closed) {
            if count != 0.0 {
                let error = self
                    .type_error("Failed to execute 'respond' on 'ReadableStreamBYOBRequest': bytes written is not 0");
                self.throw(error);
                return Ok(());
            }
        } else if count == 0.0 {
            let error = self.type_error(
                "Failed to execute 'respond' on 'ReadableStreamBYOBRequest': bytes written is 0",
            );
            self.throw(error);
            return Ok(());
        } else if f64::from(filled) + count > f64::from(length) {
            let error = self.range_error("Failed to execute 'respond' on 'ReadableStreamBYOBRequest': available read buffer is too small for specified number of bytes");
            self.throw(error);
            return Ok(());
        }
        let buffer = Value::object(self.transferred(buffer.as_object().expect("a buffer")));
        self.s.mem.edit(first).buffer = buffer;
        self.respond_inside(source, count as u32);
        Ok(())
    }

    /// §4.9.5 ReadableByteStreamControllerRespondWithNewView.
    pub fn respond_new_view(&mut self, source: Ref<Source>, view: Value) -> Result<(), Stop> {
        let first = self
            .first(source)
            .expect("a request is of the first descriptor");
        let r = self.s.mem.get(source).stream;
        let seen = seen(self.s.mem, view).expect("checked by who calls");
        let of = self.s.mem.get(first);
        let is_closed = is(self.s.mem, r, State::Closed);
        let wrong = if is_kept(self.s.mem, seen.buffer) {
            Some((true, KEPT))
        } else if is_closed && seen.length != 0 {
            Some((
                true,
                "Failed to execute 'respondWithNewView' on 'ReadableStreamBYOBRequest': view's byte length is not 0",
            ))
        } else if !is_closed && seen.length == 0 {
            Some((
                true,
                "Failed to execute 'respondWithNewView' on 'ReadableStreamBYOBRequest': view's byte length is 0",
            ))
        } else if of.offset + of.filled != seen.offset {
            Some((
                false,
                "Failed to execute 'respondWithNewView' on 'ReadableStreamBYOBRequest': supplied view's byte offset doesn't match the expected value",
            ))
        } else if of.room != room(self.s.mem, seen.buffer) {
            Some((
                false,
                "Failed to execute 'respondWithNewView' on 'ReadableStreamBYOBRequest': buffer byte lengths are not equal",
            ))
        } else if of.filled + seen.length > of.length {
            Some((
                false,
                "Failed to execute 'respondWithNewView' on 'ReadableStreamBYOBRequest': supplied view's byte length is too large",
            ))
        } else {
            None
        };
        if let Some((is_type, why)) = wrong {
            let error = if is_type {
                self.type_error(why)
            } else {
                self.range_error(why)
            };
            self.throw(error);
            return Ok(());
        }
        let buffer = Value::object(self.transferred(seen.buffer));
        self.s.mem.edit(first).buffer = buffer;
        self.respond_inside(source, seen.length);
        Ok(())
    }

    /// §4.9.5 ReadableByteStreamControllerRespondInternal.
    fn respond_inside(&mut self, source: Ref<Source>, count: u32) {
        let first = self
            .first(source)
            .expect("a request is of the first descriptor");
        self.invalidate(source);
        let r = self.s.mem.get(source).stream;
        if is(self.s.mem, r, State::Closed) {
            if self.s.mem.get(first).reader == Kind::None as u16 {
                self.shift(source);
            }
            if self.is_read(r, true) {
                let count = readable::count(self.s.mem, r, true);
                let filled: Vec<_> = (0..count).map(|_| self.shift(source)).collect();
                self.commit_all(source, filled);
            }
        } else {
            self.respond_readable(source, first, count);
        }
        self.then(Do::CallPull, [handle(source)]);
    }

    /// §4.9.5 ReadableByteStreamControllerRespondInReadableState.
    fn respond_readable(&mut self, source: Ref<Source>, first: Ref<Into>, count: u32) {
        self.s.mem.edit(first).filled += count;
        if self.s.mem.get(first).reader == Kind::None as u16 {
            self.queue_detached(source, first);
            let filled = self.process(source);
            return self.commit_all(source, filled);
        }
        let of = self.s.mem.get(first);
        let (filled, size, buffer, end) = (of.filled, of.size, of.buffer, of.offset + of.filled);
        if filled < of.least {
            return;
        }
        self.shift(source);
        let rest = filled % size;
        if rest > 0 {
            let copy = self.copied(buffer, end - rest, rest);
            self.queue_bytes(source, copy, 0, rest);
        }
        self.s.mem.edit(first).filled = filled - rest;
        let mut all = self.process(source);
        all.insert(0, first);
        self.commit_all(source, all);
    }

    /// §4.9.5 ReadableByteStreamControllerGetBYOBRequest: the state of the request, or a hole for none.
    pub fn request(&mut self, source: Ref<Source>) -> Value {
        if self.s.mem.get(source).request == Value::HOLE
            && let Some(first) = self.first(source)
        {
            let of = self.s.mem.get(first);
            let (buffer, offset, length) =
                (of.buffer, of.offset + of.filled, of.length - of.filled);
            let view = self.view(Element::Uint8 as u32, buffer, offset, length);
            let new = self.s.mem.make::<Request>(0).0;
            let of = self.s.mem.edit(new);
            (of.source, of.view) = (source, view);
            let object = platform::make(
                self.s.interpreter,
                self.s.mem,
                Home::ReadableStreamBYOBRequest,
                handle(new),
            );
            let of = self.s.mem.edit(source);
            (of.request, of.request_object) = (handle(new), Value::object(object));
        }
        self.s.mem.get(source).request
    }

    /// The view of a request.
    pub fn view_of(&self, request: Value) -> Value {
        self.s.mem.get(asked(request)).view
    }

    pub fn has_pendings(&self, source: Ref<Source>) -> bool {
        self.first(source).is_some()
    }
}

fn asked(v: Value) -> Ref<Request> {
    v.as_handle::<{ tag::STATE }, _>()
        .expect("a request of a controller")
}

fn this(call: &Call<'_, '_>) -> Value {
    of(call.mem, call.this)
}

pub const BYOB_READER: &[Built] = &[
    Built {
        name: NEW,
        does: Act::Steps(0, |s| readable::new_reader(s, true)),
        sets: None,
    },
    does("closed", readable::closed),
    does("cancel", readable::cancel_reader),
    Built {
        name: "releaseLock",
        does: Act::Steps(0, readable::release_lock),
        sets: None,
    },
    does("read", |call| {
        let (me, view) = (this(call), call.given(0));
        let least = call.mem.get(Row::at(call.given(1))).cells.get(call.mem, 0);
        let least = least.expect("it has a default");
        let count = least.as_number().expect("a number");
        let Some(seen) = seen(call.mem, view).filter(|seen| seen.length > 0) else {
            let why = "This readable stream reader cannot be used to read as the view has byte length equal to 0";
            return Err(type_error(call, why));
        };
        if count == 0.0 {
            return Err(type_error(call, "min cannot be 0"));
        }
        if count > f64::from(seen.count) {
            let of = web(call.interpreter.store);
            let context = of.context_of(call.interpreter.store, call.mem, call.callee);
            let why = of.refusal(context, "min cannot be larger than view's length");
            return Err(call.range_error(&why));
        }
        if call.mem.get(readable::reader(me)).stream.is_none() {
            return Err(type_error(
                call,
                "This readable stream reader has been released and cannot be used to read from its previous owner stream",
            ));
        }
        let promise = call.interpreter.new_promise(call.mem);
        let ask = asker(call.mem, Asker::Read, [promise]);
        Err(doing(
            call,
            &[
                task(Do::ReadInto, [me, view, least, ask]),
                task(Do::Give, [promise]),
            ],
        ))
    }),
];

/// Why the controller takes nothing any more, as Chrome 159 says it: once its end was asked for, and once it is not to be read.
fn refuses(call: &mut Call<'_, '_>, closes: &str, is_shut: &str) -> Option<Stop> {
    let source = readable::source(this(call));
    let (flags, r) = (call.mem.get(source).flags, call.mem.get(source).stream);
    if flags & flag::CLOSES != 0 {
        return Some(type_error(call, closes));
    }
    (!is(call.mem, r, State::Readable)).then(|| type_error(call, is_shut))
}

pub const BYTE_CONTROLLER: &[Built] = &[
    Built {
        name: "byobRequest",
        does: Act::Steps(0, |s| {
            let source = readable::source(of(s.mem, s.at(renderer_js::machine::B)));
            let request = readable::at_once(s, |cx| cx.request(source)).0;
            let object = s.mem.get(source).request_object;
            renderer_js::machine::Next::Return(if request == Value::HOLE {
                Value::NULL
            } else {
                object
            })
        }),
        sets: None,
    },
    does("desiredSize", |call| {
        let source = readable::source(this(call));
        Ok(readable::desired(call.mem, source))
    }),
    does("close", |call| {
        if let Some(stop) = refuses(
            call,
            "Cannot close a readable stream that has already been requested to be closed",
            "Cannot close a readable stream that is not readable",
        ) {
            return Err(stop);
        }
        let me = this(call);
        Err(doing(call, &[task(Do::CloseBytes, [me])]))
    }),
    does("enqueue", |call| {
        let (me, chunk) = (this(call), call.given(0));
        if !seen(call.mem, chunk).is_some_and(|seen| seen.length > 0) {
            return Err(type_error(call, "chunk is empty"));
        }
        if let Some(stop) = refuses(call, "close requested already", "stream is not readable") {
            return Err(stop);
        }
        Err(doing(call, &[task(Do::EnqueueBytes, [me, chunk])]))
    }),
    does("error", readable::error_controller),
];

pub const BYOB_REQUEST: &[Built] = &[
    does("view", |call| {
        let request = asked(this(call));
        Ok(call.mem.get(request).view)
    }),
    does("respond", |call| {
        let (request, count) = (asked(this(call)), call.given(0));
        let (source, view) = (call.mem.get(request).source, call.mem.get(request).view);
        if source.is_none() {
            return Err(type_error(
                call,
                "Cannot respond to an invalidated ReadableStreamBYOBRequest",
            ));
        }
        if seen(call.mem, view).is_none() {
            return Err(type_error(call, "ArrayBufferView is detached"));
        }
        Err(doing(call, &[task(Do::Respond, [handle(source), count])]))
    }),
    does("respondWithNewView", |call| {
        let (request, view) = (asked(this(call)), call.given(0));
        let source = call.mem.get(request).source;
        if source.is_none() {
            return Err(type_error(
                call,
                "Cannot respond to an invalidated ReadableStreamBYOBRequest",
            ));
        }
        if seen(call.mem, view).is_none() {
            return Err(type_error(call, "ArrayBufferView is detached"));
        }
        Err(doing(
            call,
            &[task(Do::RespondNewView, [handle(source), view])],
        ))
    }),
];
