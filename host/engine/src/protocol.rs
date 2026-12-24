//! The engine process protocol, version 18: the production ABI (engine/host/qjs_abi.h, as abi.rs calls it)
//! carried between the zone and one sandboxed engine process over a unix stream socket. A frame is a u64
//! little-endian payload length and the payload; a payload is the magic `ACEP`, the version as a u16, a kind
//! byte and the kind's fields, an integer little-endian and a byte string its u64 length and its bytes.
//!
//! The zone sends one call at a time and the process answers it with exactly one answer of the call's type,
//! after any number of `Output` events and requests of its own. The process asks the zone for its disk tier alone
//! (spill_js.c's write, read and drop) and for the machine's fonts (font_platform.c's ask and read), each but the
//! drop answered by the zone before the process goes on, a suspend point for that instance alone. Anything another instance must
//! answer is a notice the engine posts at the end of a step (qjs_host_notices) and suspends on, never a
//! request on this channel. The process asserts on the zone's frames, which this codebase computed; the zone
//! refuses the process's frames as input, since the process runs page code.

use apiclient_sandbox::frame::{BadFrame, FrameBuffer};

const MAGIC: &[u8; 4] = b"ACEP";
pub const VERSION: u16 = 27;

/// engine/build.mjs's WASM_ADDRESS_BYTES (the link's -sMAXIMUM_MEMORY).
pub const ENGINE_HEAP_MAX: u64 = 262_144 * 65_536;
/// The most of an engine's own bytes the zone holds at once: an answer, a picture, or one blob for the disk tier, which
/// refuses a larger one.
/// Named residual. Not covered: an answer that is truly larger, as the body of an upload the page made in memory, which
/// ends its instance where Chrome sends it. Next diff builds: the messages of docs/renderer-design.md section 12, whose
/// large bytes travel as shared memory. Its absence shows as an instance that goes with `over the ... its reader takes`.
pub const BYTES_MOST: u64 = 256 << 20;
/// The most of what an instance writes to its stdout or stderr that one record carries.
pub const OUTPUT_MOST: usize = 1 << 20;
/// The most of a question to the machine's fonts.
const FONT_MOST: u64 = 1 << 20;
/// The magic, the version and the kind every payload starts with.
const HEAD: u64 = 7;
/// The head, and the length before a kind's bytes.
const BYTES_HEAD: u64 = HEAD + 8;
/// What a picture states beside its first layer's pixels, and a message of any other kind.
const FACTS_MOST: u64 = 1 << 20;
/// The largest payload the zone reads of any kind.
pub const MAX_FROM_ENGINE: u64 = BYTES_MOST + FACTS_MOST;

/// The most bytes the payload that starts with `head` may have while the zone waits for the answer `owed`. A kind it does
/// not know, and an answer it does not wait for, is refused for what it is where it is short.
fn most_from_engine(head: &[u8], owed: AnswerType) -> u64 {
    match (head.get(HEAD as usize - 1), owed) {
        (Some(&ANSWER_BYTES), AnswerType::Bytes) => BYTES_HEAD + BYTES_MOST,
        (Some(&PICTURE), AnswerType::Picture) => MAX_FROM_ENGINE,
        (Some(&SPILL_WRITE), _) => BYTES_HEAD + BYTES_MOST,
        (Some(&OUTPUT), _) => BYTES_HEAD + 1 + OUTPUT_MOST as u64,
        (Some(&(FONT_ASK | FONT_READ)), _) => BYTES_HEAD + FONT_MOST,
        _ => HEAD + 64,
    }
}

/// The next payload of `frames`, the zone's from an engine it waits on for the answer `owed`.
pub fn take_from_engine(
    frames: &mut FrameBuffer,
    owed: AnswerType,
) -> Option<Result<Vec<u8>, BadFrame>> {
    frames.take_within(HEAD, |head| most_from_engine(head, owed))
}

/// The operands of qjs_init after the document, in the header's order (abi.rs's InitFacts).
pub const INIT_FACTS: usize = 20;

/// A message from the zone to the engine process.
#[derive(Debug, PartialEq)]
pub enum Call {
    /// The compiled module (wasmtime's serialization, made by the zone), empty where the process holds it open
    /// (apiclient_sandbox::CodeFile), and the instance's first grant of the
    /// platform's room and its ceiling (as `Step`'s); answered by `Ready`.
    Module {
        compiled: Vec<u8>,
        room: u64,
        ceiling: u64,
    },
    Init {
        html: Vec<u8>,
        facts: Vec<Vec<u8>>,
    },
    Load,
    SetReferenced(bool),
    SetArrival(Vec<u8>),
    Begin {
        recipes: Vec<u8>,
        writer: Vec<u8>,
    },
    /// qjs_step, with the bytes of the platform's room the zone grants the instance now: what it may still
    /// commit beside what it holds (ram_limit.c's platform room), and `ceiling`, the most its linear memory
    /// may hold, u64::MAX but where a test states one.
    Step {
        room: u64,
        ceiling: u64,
    },
    Pending,
    HostRequests,
    HostNotices,
    Result,
    /// qjs_surface: the result document's surface rows, paged by `ResultNext`.
    Surface,
    ResultNext,
    /// qjs_park_next: the park document's next page, empty after the last.
    ParkNext,
    Teardown,
    SetAttackerSite(Vec<u8>),
    SetBinaryDigest(Vec<u8>),
    ReceiveCookies(Vec<u8>),
    /// qjs_request over a pending line's identity (abi.rs's RequestIdentity, in its order).
    Request([Vec<u8>; IDENTITY]),
    /// qjs_provide: the identity, `how`, the grants its sends relied on, `reach`, the reply record's JSON, and its
    /// body, None for a network error.
    Provide {
        identity: [Vec<u8>; IDENTITY],
        how: Vec<u8>,
        grants: Vec<u8>,
        reach: Vec<u8>,
        reply: Vec<u8>,
        body: Option<Vec<u8>>,
    },
    /// qjs_decline: the pending line, verbatim, and the zone's reason.
    Decline {
        line: Vec<u8>,
        reason: Vec<u8>,
    },
    /// qjs_novelty_learn: a set text of the product's known identities (solver/novelty.h's grammar).
    NoveltyLearn(Vec<u8>),
    /// qjs_novelty_take: one page of the identities the instance filed since the last take, "" after the last.
    NoveltyTake,
    /// qjs_record_take: one page of the surface rows that changed since the last take, "" after the last.
    RecordTake,
    /// qjs_level1_account: the instance's Level 1 account, its novel value and the pulls it was served.
    Level1Account,
    /// qjs_request_park: the frontier is written down from the next step boundary, a quantum a step, each answering
    /// PARKING until the last answers DONE.
    RequestPark,
    /// qjs_park_room: how many bytes the park store can keep of this instance's park, stated before a park begins.
    ParkRoom(u64),
    /// The answer to the process's `SpillWrite`: the blob's key, 0 for a write the zone refused.
    SpillWritten(u64),
    /// The answer to the process's `SpillRead`: the bytes asked for, None for a read the zone refused.
    SpillBytes(Option<Vec<u8>>),
    /// The answer to the process's `RoomWant`: the bytes of the platform's room it may commit from now on, as a step states
    /// its share.
    RoomGrant(u64),
    /// The answer to the process's `FontAsk`: font_platform.h's reply.
    FontAnswer(Vec<u8>),
    /// The answer to the process's `FontRead`: the whole file.
    FontFile(Vec<u8>),
    /// qjs_host_reply: the answer to the rendezvous `req` (a qjs_host_requests id) that is a network send, with
    /// qjs_provide's `how`, grants and `reach`, the reply record's JSON and its body, None for a network error.
    HostReply {
        req: u32,
        how: Vec<u8>,
        grants: Vec<u8>,
        reach: Vec<u8>,
        reply: Vec<u8>,
        body: Option<Vec<u8>>,
    },
    /// qjs_host_answer: the zone's answer to the rendezvous `req` that is no network send, as JSON with its
    /// ECMA-262 completion type (0 normal, 1 throw) and its bytes, None for an answer that carries none.
    HostAnswer {
        req: u32,
        json: Vec<u8>,
        completion: u32,
        body: Option<Vec<u8>>,
    },
    /// qjs_host_decline: the zone's refusal of the rendezvous `req`, for `reason`; answered by whether a parked
    /// flow held it.
    HostDecline {
        req: u32,
        reason: Vec<u8>,
    },
    /// qjs_route: a record another instance's notice names a document of this instance by (a
    /// `windowproxy.post` before its clock), the sender instance's origin as the zone stamps it, and the
    /// record's due point on this instance's reply clocks, negative for one every timeline has passed.
    Route {
        record: Vec<u8>,
        sender_origin: Vec<u8>,
        due: i64,
        /// The sender's own reply clock at the notice.
        sent: u64,
    },
    /// qjs_world_gone: a world another instance finished with (world_serialize's grammar).
    WorldGone(Vec<u8>),
    /// qjs_perform: a cross-agent operation another instance asked of a document of this one, verbatim
    /// (remote_op.h's record), under the zone's rendezvous token, due at `due` on this instance's reply clocks as
    /// a Route is.
    Perform {
        token: Vec<u8>,
        record: Vec<u8>,
        due: i64,
        /// The asker's own reply clock at the ask.
        sent: u64,
    },
    /// qjs_host_answer_remote: a completion a peer's timeline `world` (with its marks) produced for this
    /// instance's rendezvous `req`, in remote_object.c's grammar; answered by whether a flow took it.
    HostAnswerRemote {
        req: u32,
        world: Vec<u8>,
        marks: Vec<u8>,
        /// The answering instance's reply clock at the answer in decimal, or `-` with the zone's own answer.
        sent: Vec<u8>,
        completion: Vec<u8>,
    },
    /// qjs_host_answers_exhausted: no peer timeline will answer this instance's rendezvous `req` again.
    HostAnswersExhausted(u32),
    /// qjs_join: a second document of this instance's agent cluster, its bytes and its INIT_FACTS facts in
    /// qjs_init's order, and its arrival word; answered with qjs_join's return.
    Join {
        html: Vec<u8>,
        facts: Vec<Vec<u8>>,
        arrival: Vec<u8>,
    },
    /// qjs_paint and the registers beside it: the frame the standing world last painted, answered by
    /// `Picture`.
    Paint,
    /// qjs_paint_document: `Paint` for the document of the instance with this name, a child the zone composes
    /// into its embedder's picture.
    PaintDocument(Vec<u8>),
    /// qjs_paint_serial: which frame `PaintDocument` would read, empty for `Paint`'s document, as text.
    PaintSerial(Vec<u8>),
    /// qjs_paint_ahead: the page's document with this many device pixels past the window's edges, main.c's bytes.
    PaintAhead(u64),
    /// qjs_request_paint_every_world: from the next step on, the engine yields at each world's closing edge
    /// with that world standing.
    RequestPaintEveryWorld,
    /// qjs_set_observed_world: this instance runs the person's own world, once and without forking; stated
    /// before Init.
    SetObservedWorld,
    /// qjs_set_presented: a window presents this instance's world to the person, which lives while the window
    /// is open; stated after SetObservedWorld and before Begin.
    SetPresented,
    /// qjs_set_replays_person: this solving instance re-executes the person's presented world; before Begin.
    SetReplaysPerson,
    /// qjs_person_act: the person's act that world stated, relayed as its `person.act` fields; after Begin.
    PersonAct(Vec<u8>),
    /// qjs_person_ended: the person's world this instance re-executes ended; after Begin.
    PersonEnded,
    /// qjs_person_display: the display's next reading the person's window stated with a resize, as PersonResize's
    /// lines, adopted by the instance re-executing that world; answers the record's refusal, empty when adopted;
    /// after Begin.
    PersonDisplay(Vec<u8>),
    /// qjs_set_popups_allowed: the profile's popups content setting allows popups; stated before Init.
    SetPopupsAllowed,
    /// qjs_person_resize: the person resized the presenting window, the display's next reading as one
    /// `viewport-size k` and one `window-rect k` line; answers the record's refusal, empty when adopted; after
    /// Begin.
    PersonResize(Vec<u8>),
    /// qjs_adopt_environment: the environment the instance runs under, `api call value` lines; stated before
    /// Init and answered by the record's refusal, empty when adopted.
    AdoptEnvironment(Vec<u8>),
    /// qjs_person_pointer: the person's mouse acted over the instance's document named `doc`; after Begin.
    PersonPointer {
        doc: Vec<u8>,
        act: PersonPointer,
    },
    /// qjs_person_gathered_waiting: whether a move or a wheel handed waits for its turn; after Begin.
    PersonGatheredWaiting,
    /// qjs_pace_clock: the instance's timers and frames keep real time; after SetObservedWorld, before Begin.
    PaceClock,
    /// qjs_paced_wait: the moment a stalled step waits for real time to reach, as text.
    PacedWait,
    /// qjs_paced_reached: real time has reached that moment of the instance's clock, in milliseconds.
    PacedReached(f64),
    /// qjs_person_wheel: the person turned a mouse wheel over that document; after Begin.
    PersonWheel {
        doc: Vec<u8>,
        wheel: PersonWheel,
    },
    /// qjs_person_traverse: the person's back or forward button, a traversal of the presented traversable by a
    /// non-zero delta to an entry of its active document; after Begin.
    PersonTraverse(i32),
    /// qjs_person_fragment: the person entered an address that differs from the presented document's in its fragment
    /// alone; after Begin.
    PersonFragment(Vec<u8>),
    /// qjs_person_command: the editing command the person chose in the window's own menu; after Begin.
    PersonCommand(Vec<u8>),
    /// qjs_watch_proof: the marker of the proof the person opened in the instance; after Init, before Begin.
    WatchProof(Vec<u8>),
    /// qjs_seat_history_entry: the session history entry the zone seats the root document at.
    SeatHistoryEntry(Vec<u8>),
    /// qjs_set_seen: how the server was seen to tell the root document's load from an attack's open; after Init, before Begin.
    SetSeen(Vec<u8>),
    /// qjs_set_readers: the pages that use what the root document stores; after Init, before Begin.
    SetReaders(Vec<u8>),
    /// qjs_person_key: the person pressed or released a key in the presented window; after Begin.
    PersonKey(PersonKey),
    /// qjs_person_leave: the person navigated the presented traversable to another instance's document, or
    /// closed the window presenting it (`closed`); the last act an instance is handed; after Begin.
    PersonLeave {
        closed: bool,
    },
    /// qjs_person_navigate: the person began a navigation of the presented traversable from the browser UI, whose
    /// check if unloading is canceled the instance runs; after Begin.
    PersonNavigate,
    /// qjs_person_quit: the person asked to close the browser, whose top-level traversables' checks if unloading is
    /// canceled the instance runs; after Begin.
    PersonQuit,
    /// qjs_apply_view_state: the zone's view state for the presented document, core/frame/view_state.h's
    /// records; after Begin.
    ApplyViewState(Vec<u8>),
    /// qjs_person_hit_intent: the `data-intent` the person's newest act hit, empty for none; after Begin.
    PersonHitIntent,
    /// qjs_park_blob: the bytes of the park document's blob `i` (its i-th 'B' record); before Teardown.
    ParkBlob(u32),
    /// qjs_park_blob_put: a blob of the residue Begin takes, by its bytes; before Begin.
    ParkBlobPut(Vec<u8>),
}

/// A key the person pressed or released, in UI Events §3.5.1 Interface KeyboardEvent's terms: the key and code
/// values, the location constant, the §7.3.1 legacy keyCode, the PERSON_KEY_* modifier bits held, and the text
/// the press enters (empty for a release and for a press that enters none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonKey {
    pub pressed: bool,
    pub key: Vec<u8>,
    pub code: Vec<u8>,
    pub text: Vec<u8>,
    pub location: u32,
    pub key_code: u32,
    pub modifiers: u32,
    pub repeat: bool,
}

/// What the person's mouse did, by engine/host/solver/engine.h's EnginePointerKind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerKind {
    Move = 0,
    Press = 1,
    Release = 2,
    /// The pointer left the document.
    Leave = 3,
}

/// An act of the person's mouse, as engine/host/solver/engine.h's EnginePointer states it: its client point in its
/// document's viewport, or outside it during a drag, the same point on the screen, a move's distance from the act
/// before it, UI Events' `button` and the `buttons` held after it, the PERSON_KEY_* modifier bits held, the press's click
/// count, and the zone's number of the act, never 0, which the instance states back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PersonPointer {
    pub kind: PointerKind,
    pub client: (f64, f64),
    pub screen: (f64, f64),
    pub movement: (f64, f64),
    pub button: u32,
    pub buttons: u32,
    pub modifiers: u32,
    pub clicks: u32,
    pub act: u32,
}

/// A wheel the person turned, as engine/host/solver/engine.h's EngineWheel states it: its client point in its
/// document's viewport, the same point on the screen, its delta in CSS pixels, positive rightwards and downwards, and
/// the PERSON_KEY_* modifier bits held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PersonWheel {
    pub client: (f64, f64),
    pub screen: (f64, f64),
    pub delta: (f64, f64),
    pub modifiers: u32,
}

/// PersonKey's modifier bits (engine/host/solver/engine.h's ENGINE_KEY_* values).
pub const PERSON_KEY_SHIFT: u32 = 1;
pub const PERSON_KEY_CONTROL: u32 = 2;
pub const PERSON_KEY_ALT: u32 = 4;
pub const PERSON_KEY_META: u32 = 8;
pub const PERSON_KEY_ALT_GRAPH: u32 = 16;
pub const PERSON_KEY_CAPS_LOCK: u32 = 32;
pub const PERSON_KEY_NUM_LOCK: u32 = 64;

/// The fields of a request's identity on a qjs_pending line (main.c's qjs_request and qjs_provide).
pub const IDENTITY: usize = 8;

/// What a call is answered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerType {
    Ready,
    I32,
    Bytes,
    Unit,
    Picture,
}

impl Call {
    /// What the call is answered with, None for a storage answer, which is itself an answer.
    pub fn answer_type(&self) -> Option<AnswerType> {
        Some(match self {
            Call::Module { .. } => AnswerType::Ready,
            Call::Init { .. }
            | Call::Load
            | Call::Step { .. }
            | Call::HostDecline { .. }
            | Call::HostAnswerRemote { .. }
            | Call::PersonGatheredWaiting
            | Call::Join { .. } => AnswerType::I32,
            Call::Paint | Call::PaintDocument(_) => AnswerType::Picture,
            Call::Pending
            | Call::HostRequests
            | Call::HostNotices
            | Call::Result
            | Call::Surface
            | Call::NoveltyTake
            | Call::RecordTake
            | Call::Level1Account
            | Call::ResultNext
            | Call::ParkNext
            | Call::Request(_)
            | Call::AdoptEnvironment(_)
            | Call::PersonResize(_)
            | Call::PersonAct(_)
            | Call::PersonDisplay(_)
            | Call::PersonHitIntent
            | Call::PacedWait
            | Call::PaintSerial(_)
            | Call::PaintAhead(_)
            | Call::ParkBlob(_) => AnswerType::Bytes,
            Call::SetReferenced(_)
            | Call::SetArrival(_)
            | Call::Begin { .. }
            | Call::Teardown
            | Call::SetAttackerSite(_)
            | Call::SetBinaryDigest(_)
            | Call::ReceiveCookies(_)
            | Call::Provide { .. }
            | Call::Decline { .. }
            | Call::NoveltyLearn(_)
            | Call::HostReply { .. }
            | Call::HostAnswer { .. }
            | Call::Route { .. }
            | Call::WorldGone(_)
            | Call::Perform { .. }
            | Call::HostAnswersExhausted(_)
            | Call::RequestPaintEveryWorld
            | Call::SetObservedWorld
            | Call::SetPresented
            | Call::PaceClock
            | Call::PacedReached(_)
            | Call::SetReplaysPerson
            | Call::PersonEnded
            | Call::SetPopupsAllowed
            | Call::PersonPointer { .. }
            | Call::PersonWheel { .. }
            | Call::PersonTraverse(_)
            | Call::PersonFragment(_)
            | Call::PersonCommand(_)
            | Call::WatchProof(_)
            | Call::SeatHistoryEntry(_)
            | Call::SetSeen(_)
            | Call::SetReaders(_)
            | Call::PersonKey(_)
            | Call::PersonLeave { .. }
            | Call::PersonNavigate
            | Call::PersonQuit
            | Call::ApplyViewState(_)
            | Call::ParkBlobPut(_)
            | Call::RequestPark
            | Call::ParkRoom(_) => AnswerType::Unit,
            Call::SpillWritten(_)
            | Call::SpillBytes(_)
            | Call::RoomGrant(_)
            | Call::FontAnswer(_)
            | Call::FontFile(_) => return None,
        })
    }
}

/// A message from the engine process to the zone.
#[derive(Debug, PartialEq)]
pub enum Event {
    Ready,
    I32(i32),
    Bytes(Vec<u8>),
    Unit,
    /// Bytes the instance wrote to its stdout (1) or stderr (2), check.h's records among them.
    Output {
        stream: u8,
        bytes: Vec<u8>,
    },
    /// The disk tier's write: one blob, answered by `Call::SpillWritten`.
    SpillWrite(Vec<u8>),
    /// The disk tier's read of `len` bytes at `off` of the blob `key`, answered by `Call::SpillBytes`.
    SpillRead {
        key: u64,
        off: u64,
        len: u64,
    },
    /// The disk tier's drop of the blob `key` of `len` bytes; unanswered.
    SpillDrop {
        key: u64,
        len: u64,
    },
    /// The platform refused the instance `bytes` it cannot go on without, answered by `Call::RoomGrant`.
    RoomWant(u64),
    /// A question to the machine's fonts in font_platform.c's form, answered by `Call::FontAnswer`.
    FontAsk(Vec<u8>),
    /// The read of the font file an answer named by this key, answered by `Call::FontFile`.
    FontRead(Vec<u8>),
    /// The answer to `Call::Paint`.
    Picture(Picture),
}

/// What the path that laid a picture's ink stands on (main.c's qjs_paint_forced): the document as no flow
/// wrote it, a path whose arms agreed with their examples, or one that took an arm its example contradicts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    Baseline,
    Unforced,
    Forced,
}

/// An image of an engine instance's document (main.c's qjs_paint and its registers): core/graphics's
/// non-premultiplied RGBA8, row-major. `decode` refuses one whose shape is not a picture's, so a held
/// `Picture` satisfies `Picture::check`: `rgba` is `4 * width * height` bytes, a world no rendering
/// opportunity painted (`framed` false) is zero by zero, and a `complete` walk laid a non-empty region.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// The timeline the ink is of: solver/world.h's `doc:session:serial`, or `baseline`.
    pub world: Vec<u8>,
    pub grade: Grade,
    pub framed: bool,
    /// False for a painter that stopped: a partial picture, never presented as the page.
    pub complete: bool,
    /// Whether the document was completely loaded when the picture was read (HTML §7.5.8 Finishing the loading
    /// process).
    pub loaded: bool,
    /// The red, green and blue of the page's canvas, which a window shows wherever the picture has no pixel.
    pub canvas: [u8; 3],
    pub width: u32,
    pub height: u32,
    /// The first picture layer, the whole picture where no other instance paints a child of it.
    pub rgba: Vec<u8>,
    /// The layers above `rgba`, in paint order (core/paint/display_list_raster.h's DisplayLayer).
    pub layers: Vec<PaintLayer>,
}

/// One layer of a picture above its first: the zone composes them (compositor::flatten).
#[derive(Clone, Debug, PartialEq)]
pub enum PaintLayer {
    /// Ink over the whole picture, `4 * width * height` bytes.
    Picture(Vec<u8>),
    /// The picture of `document`, a child another instance paints: its pixel (0, 0) on device pixel `origin`,
    /// clipped to the device rectangle `clip` (x0, y0, x1, y1) with corner radii `radii` (top-left first, each
    /// horizontal then vertical).
    Surface {
        document: String,
        origin: (i32, i32),
        clip: [f64; 4],
        radii: [f64; 8],
    },
    /// The layers up to the matching end compose into one image blended at this opacity, in [0, 1).
    GroupBegin(f64),
    GroupEnd,
}

impl Picture {
    /// Whether every pixel is one colour and nothing is composed over them, as a document's first frames are before the
    /// parser reaches its content.
    pub fn blank(&self) -> bool {
        self.layers.is_empty() && self.rgba.chunks_exact(4).all(|px| *px == self.rgba[..4])
    }

    /// The shape rules `decode` holds every picture to, which the C side asserts before it sends.
    pub fn check(&self) -> Result<(), Malformed> {
        let area = u64::from(self.width) * u64::from(self.height);
        let bad = |why: String| Err(Malformed(why));
        if area.checked_mul(4) != Some(self.rgba.len() as u64) {
            return bad(format!(
                "a {}x{} picture carrying {} bytes",
                self.width,
                self.height,
                self.rgba.len()
            ));
        }
        if !self.framed && area != 0 {
            return bad(format!(
                "a {}x{} picture of a world no frame was painted in",
                self.width, self.height
            ));
        }
        if self.complete && area == 0 {
            return bad("a complete walk that laid no region".to_owned());
        }
        let mut depth = 0usize;
        for l in &self.layers {
            match l {
                PaintLayer::Picture(px) if px.len() as u64 != area * 4 => {
                    return bad(format!(
                        "a {}-byte layer of a {}x{} picture",
                        px.len(),
                        self.width,
                        self.height
                    ));
                }
                PaintLayer::Picture(_) => {}
                PaintLayer::Surface {
                    document,
                    clip,
                    radii,
                    ..
                } => {
                    let finite = clip.iter().chain(radii.iter()).all(|v| v.is_finite());
                    if document.is_empty() || !finite || clip[2] < clip[0] || clip[3] < clip[1] {
                        return bad(format!(
                            "a surface layer of {document:?} clipped to {clip:?}"
                        ));
                    }
                    if radii.iter().any(|r| *r < 0.0) {
                        return bad(format!("a surface layer with radii {radii:?}"));
                    }
                }
                PaintLayer::GroupBegin(o) if !(0.0..1.0).contains(o) => {
                    return bad(format!("a layer group at opacity {o}"));
                }
                PaintLayer::GroupBegin(_) => depth += 1,
                PaintLayer::GroupEnd if depth == 0 => {
                    return bad("a layer group closed twice".to_owned());
                }
                PaintLayer::GroupEnd => depth -= 1,
            }
        }
        if depth != 0 {
            return bad(format!("{depth} layer group(s) left open"));
        }
        if self.world.is_empty() || (self.grade == Grade::Baseline) != (self.world == b"baseline") {
            return bad(format!(
                "a picture of world {:?} graded {:?}",
                String::from_utf8_lossy(&self.world),
                self.grade
            ));
        }
        Ok(())
    }
}

impl Event {
    pub fn answer_type(&self) -> Option<AnswerType> {
        match self {
            Event::Ready => Some(AnswerType::Ready),
            Event::I32(_) => Some(AnswerType::I32),
            Event::Bytes(_) => Some(AnswerType::Bytes),
            Event::Unit => Some(AnswerType::Unit),
            Event::Output { .. }
            | Event::SpillWrite(_)
            | Event::SpillRead { .. }
            | Event::SpillDrop { .. }
            | Event::RoomWant(_)
            | Event::FontAsk(_)
            | Event::FontRead(_) => None,
            Event::Picture(_) => Some(AnswerType::Picture),
        }
    }
}

const MODULE: u8 = 1;
const INIT: u8 = 2;
const LOAD: u8 = 3;
const SET_REFERENCED: u8 = 4;
const SET_ARRIVAL: u8 = 5;
const BEGIN: u8 = 6;
const STEP: u8 = 7;
const PENDING: u8 = 8;
const HOST_REQUESTS: u8 = 9;
const HOST_NOTICES: u8 = 10;
const RESULT: u8 = 11;
const RESULT_NEXT: u8 = 12;
const TEARDOWN: u8 = 13;
const SET_ATTACKER_SITE: u8 = 14;
const SET_BINARY_DIGEST: u8 = 15;
const RECEIVE_COOKIES: u8 = 16;
const REQUEST: u8 = 17;
const PROVIDE: u8 = 18;
const DECLINE: u8 = 19;
const SURFACE: u8 = 20;
const SPILL_WRITTEN: u8 = 21;
const SPILL_BYTES: u8 = 22;
const HOST_REPLY: u8 = 23;
const HOST_DECLINE: u8 = 24;
const HOST_ANSWER: u8 = 25;
const REQUEST_PARK: u8 = 26;
const PARK_NEXT: u8 = 27;
const ROUTE: u8 = 28;
const WORLD_GONE: u8 = 29;
const PERFORM: u8 = 30;
const HOST_ANSWER_REMOTE: u8 = 31;
const HOST_ANSWERS_EXHAUSTED: u8 = 32;
const JOIN: u8 = 33;
const PAINT: u8 = 34;
const REQUEST_PAINT_EVERY_WORLD: u8 = 35;
const SET_OBSERVED_WORLD: u8 = 36;
const SET_PRESENTED: u8 = 37;
const NOVELTY_LEARN: u8 = 40;
const NOVELTY_TAKE: u8 = 41;
const RECORD_TAKE: u8 = 42;
const LEVEL1_ACCOUNT: u8 = 43;
const SET_POPUPS_ALLOWED: u8 = 44;
const ADOPT_ENVIRONMENT: u8 = 45;
const PERSON_POINTER: u8 = 46;
const APPLY_VIEW_STATE: u8 = 47;
const PERSON_HIT_INTENT: u8 = 48;
const PARK_BLOB: u8 = 49;
const PARK_BLOB_PUT: u8 = 50;
const PERSON_TRAVERSE: u8 = 51;
const PERSON_RESIZE: u8 = 52;
const PAINT_DOCUMENT: u8 = 53;
const PERSON_KEY: u8 = 54;
const PERSON_LEAVE: u8 = 55;
const SET_REPLAYS_PERSON: u8 = 56;
const PERSON_ACT: u8 = 57;
const PERSON_ENDED: u8 = 58;
const PERSON_NAVIGATE: u8 = 59;
const PERSON_DISPLAY: u8 = 60;
const PERSON_QUIT: u8 = 61;
const PACE_CLOCK: u8 = 62;
const PACED_WAIT: u8 = 63;
const PACED_REACHED: u8 = 64;
const PERSON_WHEEL: u8 = 65;
const PAINT_SERIAL: u8 = 66;
const PERSON_FRAGMENT: u8 = 67;
const WATCH_PROOF: u8 = 68;
const PERSON_GATHERED_WAITING: u8 = 69;
const PARK_ROOM: u8 = 70;
const PERSON_COMMAND: u8 = 71;
const SEAT_HISTORY_ENTRY: u8 = 72;
const SET_SEEN: u8 = 73;
const PAINT_AHEAD: u8 = 74;
const SET_READERS: u8 = 75;
const ROOM_GRANT: u8 = 76;
const FONT_ANSWER: u8 = 77;
const FONT_FILE: u8 = 78;
const READY: u8 = 0x81;
const ANSWER_I32: u8 = 0x82;
const ANSWER_BYTES: u8 = 0x83;
const ANSWER_UNIT: u8 = 0x84;
const OUTPUT: u8 = 0x85;
const SPILL_WRITE: u8 = 0x86;
const SPILL_READ: u8 = 0x87;
const SPILL_DROP: u8 = 0x88;
const PICTURE: u8 = 0x89;
const ROOM_WANT: u8 = 0x8a;
const FONT_ASK: u8 = 0x8b;
const FONT_READ: u8 = 0x8c;

struct Writer(Vec<u8>);

impl Writer {
    fn new(kind: u8) -> Writer {
        let mut w = Writer(vec![0; 8]);
        w.0.extend_from_slice(MAGIC);
        w.0.extend_from_slice(&VERSION.to_le_bytes());
        w.0.push(kind);
        w
    }
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn bytes(&mut self, v: &[u8]) {
        self.u64(v.len() as u64);
        self.0.extend_from_slice(v);
    }
    /// The frame: the payload behind its length, which `new` reserved.
    fn frame(self) -> Vec<u8> {
        self.head(0)
    }
    /// The frame's head when `tail` more payload bytes follow it on the stream.
    fn head(mut self, tail: u64) -> Vec<u8> {
        let n = (self.0.len() - 8) as u64 + tail;
        self.0[..8].copy_from_slice(&n.to_le_bytes());
        self.0
    }
}

/// The head of `Event::SpillWrite`'s frame over a blob of `len` bytes, which the sender streams after it: the
/// head and the blob are that event's encoding.
pub fn spill_write_head(len: u64) -> Vec<u8> {
    let mut w = Writer::new(SPILL_WRITE);
    w.u64(len);
    w.head(len)
}

/// The payload bytes of `Call::SpillBytes` before its blob: the header and the answer's tag, then the blob's
/// length where the zone gave one.
pub const SPILL_BYTES_REFUSED: usize = 8;
pub const SPILL_BYTES_HEAD: usize = SPILL_BYTES_REFUSED + 8;

/// The blob length a `Call::SpillBytes` payload states in `head`, its first SPILL_BYTES_REFUSED bytes for a
/// payload of that length and SPILL_BYTES_HEAD bytes for a longer one; None for the zone's refusal. Whatever
/// else the head holds is malformed, as `Call::decode` refuses it.
pub fn spill_bytes_head(head: &[u8], payload: u64) -> Result<Option<u64>, Malformed> {
    let (mut r, kind) = Reader::open(head)?;
    if kind != SPILL_BYTES {
        return Err(Malformed(format!(
            "message kind {kind} where the disk tier's read is answered"
        )));
    }
    match (r.u8()?, payload == SPILL_BYTES_REFUSED as u64) {
        (0, true) => r.end().map(|()| None),
        (1, false) => {
            let n = r.u64()?;
            r.end()?;
            if payload - SPILL_BYTES_HEAD as u64 != n {
                return Err(Malformed(format!(
                    "a {payload}-byte answer stating a {n}-byte blob"
                )));
            }
            Ok(Some(n))
        }
        (t, _) => Err(Malformed(format!(
            "a disk tier answer tagged {t} in a {payload}-byte payload"
        ))),
    }
}

/// Why a frame was refused.
#[derive(Debug, PartialEq, Eq)]
pub struct Malformed(pub String);

struct Reader<'a> {
    b: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: u64) -> Result<&'a [u8], Malformed> {
        if (self.b.len() as u64) < n {
            return Err(Malformed(format!(
                "the payload ends {} bytes short",
                n - self.b.len() as u64
            )));
        }
        let (head, rest) = self.b.split_at(n as usize);
        self.b = rest;
        Ok(head)
    }
    fn u8(&mut self) -> Result<u8, Malformed> {
        Ok(self.take(1)?[0])
    }
    fn u64(&mut self) -> Result<u64, Malformed> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }
    fn bytes(&mut self) -> Result<Vec<u8>, Malformed> {
        let n = self.u64()?;
        Ok(self.take(n)?.to_vec())
    }
    /// A rendezvous id, which the engine mints as a u32.
    fn req(&mut self) -> Result<u32, Malformed> {
        let v = self.u64()?;
        u32::try_from(v).map_err(|_| Malformed(format!("a rendezvous id of {v}")))
    }
    fn identity(&mut self) -> Result<[Vec<u8>; IDENTITY], Malformed> {
        let mut id: [Vec<u8>; IDENTITY] = Default::default();
        for f in &mut id {
            *f = self.bytes()?;
        }
        Ok(id)
    }

    fn open(b: &'a [u8]) -> Result<(Reader<'a>, u8), Malformed> {
        let mut r = Reader { b };
        if r.take(4)? != MAGIC {
            return Err(Malformed("no ACEP magic".to_owned()));
        }
        let v = u16::from_le_bytes(r.take(2)?.try_into().expect("two bytes"));
        if v != VERSION {
            return Err(Malformed(format!(
                "protocol version {v}, where this side speaks {VERSION}"
            )));
        }
        let kind = r.u8()?;
        Ok((r, kind))
    }
    fn end(self) -> Result<(), Malformed> {
        if self.b.is_empty() {
            Ok(())
        } else {
            Err(Malformed(format!(
                "{} bytes follow the message",
                self.b.len()
            )))
        }
    }
}

impl Call {
    pub fn encode(&self) -> Vec<u8> {
        let bare = |k| Writer::new(k).frame();
        let one = |k, b: &[u8]| {
            let mut w = Writer::new(k);
            w.bytes(b);
            w.frame()
        };
        match self {
            Call::Module {
                compiled,
                room,
                ceiling,
            } => {
                let mut w = Writer::new(MODULE);
                w.bytes(compiled);
                w.u64(*room);
                w.u64(*ceiling);
                w.frame()
            }
            Call::Init { html, facts } => {
                assert!(
                    facts.len() == INIT_FACTS,
                    "qjs_init takes {INIT_FACTS} facts after the document, not {}",
                    facts.len()
                );
                let mut w = Writer::new(INIT);
                w.bytes(html);
                for f in facts {
                    w.bytes(f);
                }
                w.frame()
            }
            Call::Load => bare(LOAD),
            Call::SetReferenced(r) => {
                let mut w = Writer::new(SET_REFERENCED);
                w.u8(u8::from(*r));
                w.frame()
            }
            Call::SetArrival(a) => {
                let mut w = Writer::new(SET_ARRIVAL);
                w.bytes(a);
                w.frame()
            }
            Call::Begin { recipes, writer } => {
                let mut w = Writer::new(BEGIN);
                w.bytes(recipes);
                w.bytes(writer);
                w.frame()
            }
            Call::Step { room, ceiling } => {
                let mut w = Writer::new(STEP);
                w.u64(*room);
                w.u64(*ceiling);
                w.frame()
            }
            Call::Pending => bare(PENDING),
            Call::HostRequests => bare(HOST_REQUESTS),
            Call::HostNotices => bare(HOST_NOTICES),
            Call::Result => bare(RESULT),
            Call::Surface => bare(SURFACE),
            Call::NoveltyTake => bare(NOVELTY_TAKE),
            Call::RecordTake => bare(RECORD_TAKE),
            Call::Level1Account => bare(LEVEL1_ACCOUNT),
            Call::ResultNext => bare(RESULT_NEXT),
            Call::ParkNext => bare(PARK_NEXT),
            Call::Teardown => bare(TEARDOWN),
            Call::RequestPark => bare(REQUEST_PARK),
            Call::ParkRoom(bytes) => {
                let mut w = Writer::new(PARK_ROOM);
                w.u64(*bytes);
                w.frame()
            }
            Call::Paint => bare(PAINT),
            Call::PaintDocument(b) => one(PAINT_DOCUMENT, b),
            Call::PaintSerial(b) => one(PAINT_SERIAL, b),
            Call::PaintAhead(margin) => {
                let mut w = Writer::new(PAINT_AHEAD);
                w.u64(*margin);
                w.frame()
            }
            Call::RequestPaintEveryWorld => bare(REQUEST_PAINT_EVERY_WORLD),
            Call::SetObservedWorld => bare(SET_OBSERVED_WORLD),
            Call::SetPresented => bare(SET_PRESENTED),
            Call::SetReplaysPerson => bare(SET_REPLAYS_PERSON),
            Call::PersonAct(b) => one(PERSON_ACT, b),
            Call::PersonEnded => bare(PERSON_ENDED),
            Call::PersonNavigate => bare(PERSON_NAVIGATE),
            Call::PersonQuit => bare(PERSON_QUIT),
            Call::PersonDisplay(b) => one(PERSON_DISPLAY, b),
            Call::SetPopupsAllowed => bare(SET_POPUPS_ALLOWED),
            Call::AdoptEnvironment(b) => one(ADOPT_ENVIRONMENT, b),
            Call::PersonResize(b) => one(PERSON_RESIZE, b),
            Call::PaceClock => bare(PACE_CLOCK),
            Call::PacedWait => bare(PACED_WAIT),
            Call::PacedReached(ms) => {
                let mut w = Writer::new(PACED_REACHED);
                w.u64(ms.to_bits());
                w.frame()
            }
            Call::PersonPointer { doc, act } => {
                let mut w = Writer::new(PERSON_POINTER);
                w.bytes(doc);
                w.u64(act.kind as u64);
                for (a, b) in [act.client, act.screen, act.movement] {
                    w.u64(a.to_bits());
                    w.u64(b.to_bits());
                }
                for v in [act.button, act.buttons, act.modifiers, act.clicks, act.act] {
                    w.u64(u64::from(v));
                }
                w.frame()
            }
            Call::PersonGatheredWaiting => bare(PERSON_GATHERED_WAITING),
            Call::PersonWheel { doc, wheel } => {
                let mut w = Writer::new(PERSON_WHEEL);
                w.bytes(doc);
                for (a, b) in [wheel.client, wheel.screen, wheel.delta] {
                    w.u64(a.to_bits());
                    w.u64(b.to_bits());
                }
                w.u64(u64::from(wheel.modifiers));
                w.frame()
            }
            Call::PersonTraverse(delta) => {
                let mut w = Writer::new(PERSON_TRAVERSE);
                w.u64(i64::from(*delta) as u64);
                w.frame()
            }
            Call::PersonLeave { closed } => {
                let mut w = Writer::new(PERSON_LEAVE);
                w.u64(u64::from(*closed));
                w.frame()
            }
            Call::PersonKey(k) => {
                let mut w = Writer::new(PERSON_KEY);
                w.u8(u8::from(k.pressed));
                w.bytes(&k.key);
                w.bytes(&k.code);
                w.bytes(&k.text);
                w.u64(u64::from(k.location));
                w.u64(u64::from(k.key_code));
                w.u64(u64::from(k.modifiers));
                w.u8(u8::from(k.repeat));
                w.frame()
            }
            Call::ApplyViewState(b) => one(APPLY_VIEW_STATE, b),
            Call::PersonFragment(b) => one(PERSON_FRAGMENT, b),
            Call::PersonCommand(b) => one(PERSON_COMMAND, b),
            Call::WatchProof(b) => one(WATCH_PROOF, b),
            Call::SeatHistoryEntry(b) => one(SEAT_HISTORY_ENTRY, b),
            Call::SetSeen(b) => one(SET_SEEN, b),
            Call::SetReaders(b) => one(SET_READERS, b),
            Call::PersonHitIntent => bare(PERSON_HIT_INTENT),
            Call::ParkBlob(i) => {
                let mut w = Writer::new(PARK_BLOB);
                w.u64(u64::from(*i));
                w.frame()
            }
            Call::ParkBlobPut(b) => one(PARK_BLOB_PUT, b),
            Call::SetAttackerSite(b) => one(SET_ATTACKER_SITE, b),
            Call::SetBinaryDigest(b) => one(SET_BINARY_DIGEST, b),
            Call::ReceiveCookies(b) => one(RECEIVE_COOKIES, b),
            Call::Request(id) => {
                let mut w = Writer::new(REQUEST);
                for f in id {
                    w.bytes(f);
                }
                w.frame()
            }
            Call::Provide {
                identity,
                how,
                grants,
                reach,
                reply,
                body,
            } => {
                let mut w = Writer::new(PROVIDE);
                for f in identity {
                    w.bytes(f);
                }
                w.bytes(how);
                w.bytes(grants);
                w.bytes(reach);
                w.bytes(reply);
                match body {
                    None => w.u8(0),
                    Some(b) => {
                        w.u8(1);
                        w.bytes(b);
                    }
                }
                w.frame()
            }
            Call::Decline { line, reason } => {
                let mut w = Writer::new(DECLINE);
                w.bytes(line);
                w.bytes(reason);
                w.frame()
            }
            Call::NoveltyLearn(text) => {
                let mut w = Writer::new(NOVELTY_LEARN);
                w.bytes(text);
                w.frame()
            }
            Call::RoomGrant(bytes) => {
                let mut w = Writer::new(ROOM_GRANT);
                w.u64(*bytes);
                w.frame()
            }
            Call::SpillWritten(key) => {
                let mut w = Writer::new(SPILL_WRITTEN);
                w.u64(*key);
                w.frame()
            }
            Call::SpillBytes(b) => {
                let mut w = Writer::new(SPILL_BYTES);
                match b {
                    None => w.u8(0),
                    Some(b) => {
                        w.u8(1);
                        w.bytes(b);
                    }
                }
                w.frame()
            }
            Call::FontAnswer(b) => {
                let mut w = Writer::new(FONT_ANSWER);
                w.bytes(b);
                w.frame()
            }
            Call::FontFile(b) => {
                let mut w = Writer::new(FONT_FILE);
                w.bytes(b);
                w.frame()
            }
            Call::HostReply {
                req,
                how,
                grants,
                reach,
                reply,
                body,
            } => {
                let mut w = Writer::new(HOST_REPLY);
                w.u64(u64::from(*req));
                w.bytes(how);
                w.bytes(grants);
                w.bytes(reach);
                w.bytes(reply);
                match body {
                    None => w.u8(0),
                    Some(b) => {
                        w.u8(1);
                        w.bytes(b);
                    }
                }
                w.frame()
            }
            Call::HostAnswer {
                req,
                json,
                completion,
                body,
            } => {
                let mut w = Writer::new(HOST_ANSWER);
                w.u64(u64::from(*req));
                w.bytes(json);
                w.u64(u64::from(*completion));
                match body {
                    None => w.u8(0),
                    Some(b) => {
                        w.u8(1);
                        w.bytes(b);
                    }
                }
                w.frame()
            }
            Call::HostDecline { req, reason } => {
                let mut w = Writer::new(HOST_DECLINE);
                w.u64(u64::from(*req));
                w.bytes(reason);
                w.frame()
            }
            Call::Route {
                record,
                sender_origin,
                due,
                sent,
            } => {
                let mut w = Writer::new(ROUTE);
                w.bytes(record);
                w.bytes(sender_origin);
                w.u64(*due as u64);
                w.u64(*sent);
                w.frame()
            }
            Call::WorldGone(world) => {
                let mut w = Writer::new(WORLD_GONE);
                w.bytes(world);
                w.frame()
            }
            Call::Perform {
                token,
                record,
                due,
                sent,
            } => {
                let mut w = Writer::new(PERFORM);
                w.bytes(token);
                w.bytes(record);
                w.u64(*due as u64);
                w.u64(*sent);
                w.frame()
            }
            Call::HostAnswerRemote {
                req,
                world,
                marks,
                sent,
                completion,
            } => {
                let mut w = Writer::new(HOST_ANSWER_REMOTE);
                w.u64(u64::from(*req));
                w.bytes(world);
                w.bytes(marks);
                w.bytes(sent);
                w.bytes(completion);
                w.frame()
            }
            Call::HostAnswersExhausted(req) => {
                let mut w = Writer::new(HOST_ANSWERS_EXHAUSTED);
                w.u64(u64::from(*req));
                w.frame()
            }
            Call::Join {
                html,
                facts,
                arrival,
            } => {
                assert!(
                    facts.len() == INIT_FACTS,
                    "qjs_join takes {INIT_FACTS} facts after the document, not {}",
                    facts.len()
                );
                let mut w = Writer::new(JOIN);
                w.bytes(html);
                for f in facts {
                    w.bytes(f);
                }
                w.bytes(arrival);
                w.frame()
            }
        }
    }

    pub fn decode(p: &[u8]) -> Result<Call, Malformed> {
        let (mut r, kind) = Reader::open(p)?;
        let c = match kind {
            MODULE => Call::Module {
                compiled: r.bytes()?,
                room: r.u64()?,
                ceiling: r.u64()?,
            },
            INIT => {
                let html = r.bytes()?;
                let facts = (0..INIT_FACTS)
                    .map(|_| r.bytes())
                    .collect::<Result<_, _>>()?;
                Call::Init { html, facts }
            }
            LOAD => Call::Load,
            SET_REFERENCED => match r.u8()? {
                0 => Call::SetReferenced(false),
                1 => Call::SetReferenced(true),
                b => return Err(Malformed(format!("a referenced flag of {b}"))),
            },
            SET_ARRIVAL => Call::SetArrival(r.bytes()?),
            BEGIN => Call::Begin {
                recipes: r.bytes()?,
                writer: r.bytes()?,
            },
            STEP => Call::Step {
                room: r.u64()?,
                ceiling: r.u64()?,
            },
            PENDING => Call::Pending,
            HOST_REQUESTS => Call::HostRequests,
            HOST_NOTICES => Call::HostNotices,
            RESULT => Call::Result,
            SURFACE => Call::Surface,
            NOVELTY_TAKE => Call::NoveltyTake,
            RECORD_TAKE => Call::RecordTake,
            LEVEL1_ACCOUNT => Call::Level1Account,
            RESULT_NEXT => Call::ResultNext,
            PARK_NEXT => Call::ParkNext,
            TEARDOWN => Call::Teardown,
            REQUEST_PARK => Call::RequestPark,
            PARK_ROOM => Call::ParkRoom(r.u64()?),
            PAINT => Call::Paint,
            PAINT_DOCUMENT => Call::PaintDocument(r.bytes()?),
            PAINT_SERIAL => Call::PaintSerial(r.bytes()?),
            PAINT_AHEAD => Call::PaintAhead(r.u64()?),
            REQUEST_PAINT_EVERY_WORLD => Call::RequestPaintEveryWorld,
            SET_OBSERVED_WORLD => Call::SetObservedWorld,
            SET_PRESENTED => Call::SetPresented,
            SET_REPLAYS_PERSON => Call::SetReplaysPerson,
            PERSON_ACT => Call::PersonAct(r.bytes()?),
            PERSON_ENDED => Call::PersonEnded,
            PERSON_NAVIGATE => Call::PersonNavigate,
            PERSON_QUIT => Call::PersonQuit,
            PERSON_DISPLAY => Call::PersonDisplay(r.bytes()?),
            SET_POPUPS_ALLOWED => Call::SetPopupsAllowed,
            ADOPT_ENVIRONMENT => Call::AdoptEnvironment(r.bytes()?),
            PERSON_RESIZE => Call::PersonResize(r.bytes()?),
            PACE_CLOCK => Call::PaceClock,
            PACED_WAIT => Call::PacedWait,
            PACED_REACHED => Call::PacedReached(f64::from_bits(r.u64()?)),
            PERSON_POINTER => {
                let doc = r.bytes()?;
                let kind = match r.u64()? {
                    0 => PointerKind::Move,
                    1 => PointerKind::Press,
                    2 => PointerKind::Release,
                    3 => PointerKind::Leave,
                    k => return Err(Malformed(format!("a person's pointer act of kind {k}"))),
                };
                let mut pair = || -> Result<(f64, f64), Malformed> {
                    Ok((f64::from_bits(r.u64()?), f64::from_bits(r.u64()?)))
                };
                let (client, screen, movement) = (pair()?, pair()?, pair()?);
                let mut small = |what: &str| {
                    let v = r.u64()?;
                    u32::try_from(v)
                        .map_err(|_| Malformed(format!("a person's pointer act's {what} of {v}")))
                };
                Call::PersonPointer {
                    doc,
                    act: PersonPointer {
                        kind,
                        client,
                        screen,
                        movement,
                        button: small("button")?,
                        buttons: small("buttons")?,
                        modifiers: small("modifiers")?,
                        clicks: small("click count")?,
                        act: small("number")?,
                    },
                }
            }
            PERSON_GATHERED_WAITING => Call::PersonGatheredWaiting,
            PERSON_WHEEL => {
                let doc = r.bytes()?;
                let mut pair = || -> Result<(f64, f64), Malformed> {
                    Ok((f64::from_bits(r.u64()?), f64::from_bits(r.u64()?)))
                };
                let (client, screen, delta) = (pair()?, pair()?, pair()?);
                let modifiers = r.u64()?;
                Call::PersonWheel {
                    doc,
                    wheel: PersonWheel {
                        client,
                        screen,
                        delta,
                        modifiers: u32::try_from(modifiers).map_err(|_| {
                            Malformed(format!("a person's wheel's modifiers of {modifiers}"))
                        })?,
                    },
                }
            }
            PERSON_LEAVE => match r.u64()? {
                0 => Call::PersonLeave { closed: false },
                1 => Call::PersonLeave { closed: true },
                v => {
                    return Err(Malformed(format!("a leave whose closed flag is {v}")));
                }
            },
            PERSON_KEY => {
                let flag = |r: &mut Reader<'_>, what: &str| match r.u8()? {
                    0 => Ok(false),
                    1 => Ok(true),
                    t => Err(Malformed(format!("a person's key's {what} flag of {t}"))),
                };
                let small = |r: &mut Reader<'_>, what: &str| {
                    let v = r.u64()?;
                    u32::try_from(v)
                        .map_err(|_| Malformed(format!("a person's key's {what} of {v}")))
                };
                Call::PersonKey(PersonKey {
                    pressed: flag(&mut r, "pressed")?,
                    key: r.bytes()?,
                    code: r.bytes()?,
                    text: r.bytes()?,
                    location: small(&mut r, "location")?,
                    key_code: small(&mut r, "keyCode")?,
                    modifiers: small(&mut r, "modifiers")?,
                    repeat: flag(&mut r, "repeat")?,
                })
            }
            PERSON_TRAVERSE => {
                let delta = r.u64()? as i64;
                match i32::try_from(delta) {
                    Ok(d) if d != 0 => Call::PersonTraverse(d),
                    _ => {
                        return Err(Malformed(format!(
                            "a traversal by {delta}, no non-zero 32-bit delta"
                        )));
                    }
                }
            }
            APPLY_VIEW_STATE => Call::ApplyViewState(r.bytes()?),
            PERSON_FRAGMENT => Call::PersonFragment(r.bytes()?),
            PERSON_COMMAND => Call::PersonCommand(r.bytes()?),
            WATCH_PROOF => Call::WatchProof(r.bytes()?),
            SEAT_HISTORY_ENTRY => Call::SeatHistoryEntry(r.bytes()?),
            SET_SEEN => Call::SetSeen(r.bytes()?),
            SET_READERS => Call::SetReaders(r.bytes()?),
            PERSON_HIT_INTENT => Call::PersonHitIntent,
            PARK_BLOB => Call::ParkBlob(
                u32::try_from(r.u64()?)
                    .map_err(|_| Malformed("a blob ordinal past u32".to_owned()))?,
            ),
            PARK_BLOB_PUT => Call::ParkBlobPut(r.bytes()?),
            SET_ATTACKER_SITE => Call::SetAttackerSite(r.bytes()?),
            SET_BINARY_DIGEST => Call::SetBinaryDigest(r.bytes()?),
            RECEIVE_COOKIES => Call::ReceiveCookies(r.bytes()?),
            REQUEST => Call::Request(r.identity()?),
            PROVIDE => Call::Provide {
                identity: r.identity()?,
                how: r.bytes()?,
                grants: r.bytes()?,
                reach: r.bytes()?,
                reply: r.bytes()?,
                body: match r.u8()? {
                    0 => None,
                    1 => Some(r.bytes()?),
                    b => return Err(Malformed(format!("a body flag of {b}"))),
                },
            },
            DECLINE => Call::Decline {
                line: r.bytes()?,
                reason: r.bytes()?,
            },
            NOVELTY_LEARN => Call::NoveltyLearn(r.bytes()?),
            SPILL_WRITTEN => Call::SpillWritten(r.u64()?),
            ROOM_GRANT => Call::RoomGrant(r.u64()?),
            SPILL_BYTES => match r.u8()? {
                0 => Call::SpillBytes(None),
                1 => Call::SpillBytes(Some(r.bytes()?)),
                b => return Err(Malformed(format!("a read answer's flag of {b}"))),
            },
            FONT_ANSWER => Call::FontAnswer(r.bytes()?),
            FONT_FILE => Call::FontFile(r.bytes()?),
            HOST_REPLY => Call::HostReply {
                req: r.req()?,
                how: r.bytes()?,
                grants: r.bytes()?,
                reach: r.bytes()?,
                reply: r.bytes()?,
                body: match r.u8()? {
                    0 => None,
                    1 => Some(r.bytes()?),
                    b => return Err(Malformed(format!("a body flag of {b}"))),
                },
            },
            HOST_ANSWER => Call::HostAnswer {
                req: r.req()?,
                json: r.bytes()?,
                completion: match r.u64()? {
                    c @ (0 | 1) => c as u32,
                    c => return Err(Malformed(format!("a completion type of {c}"))),
                },
                body: match r.u8()? {
                    0 => None,
                    1 => Some(r.bytes()?),
                    b => return Err(Malformed(format!("a body flag of {b}"))),
                },
            },
            HOST_DECLINE => Call::HostDecline {
                req: r.req()?,
                reason: r.bytes()?,
            },
            ROUTE => Call::Route {
                record: r.bytes()?,
                sender_origin: r.bytes()?,
                due: r.u64()? as i64,
                sent: r.u64()?,
            },
            WORLD_GONE => Call::WorldGone(r.bytes()?),
            PERFORM => Call::Perform {
                token: r.bytes()?,
                record: r.bytes()?,
                due: r.u64()? as i64,
                sent: r.u64()?,
            },
            HOST_ANSWER_REMOTE => Call::HostAnswerRemote {
                req: r.req()?,
                world: r.bytes()?,
                marks: r.bytes()?,
                sent: r.bytes()?,
                completion: r.bytes()?,
            },
            HOST_ANSWERS_EXHAUSTED => Call::HostAnswersExhausted(r.req()?),
            JOIN => {
                let html = r.bytes()?;
                let facts = (0..INIT_FACTS)
                    .map(|_| r.bytes())
                    .collect::<Result<_, _>>()?;
                Call::Join {
                    html,
                    facts,
                    arrival: r.bytes()?,
                }
            }
            k => return Err(Malformed(format!("a call of kind {k:#x}"))),
        };
        r.end()?;
        Ok(c)
    }
}

impl Event {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Event::Ready => Writer::new(READY).frame(),
            Event::I32(v) => {
                let mut w = Writer::new(ANSWER_I32);
                w.0.extend_from_slice(&v.to_le_bytes());
                w.frame()
            }
            Event::Bytes(b) => {
                let mut w = Writer::new(ANSWER_BYTES);
                w.bytes(b);
                w.frame()
            }
            Event::Unit => Writer::new(ANSWER_UNIT).frame(),
            Event::Output { stream, bytes } => {
                let mut w = Writer::new(OUTPUT);
                w.u8(*stream);
                w.bytes(bytes);
                w.frame()
            }
            Event::SpillWrite(b) => {
                let mut w = Writer::new(SPILL_WRITE);
                w.bytes(b);
                w.frame()
            }
            Event::SpillRead { key, off, len } => {
                let mut w = Writer::new(SPILL_READ);
                w.u64(*key);
                w.u64(*off);
                w.u64(*len);
                w.frame()
            }
            Event::RoomWant(bytes) => {
                let mut w = Writer::new(ROOM_WANT);
                w.u64(*bytes);
                w.frame()
            }
            Event::SpillDrop { key, len } => {
                let mut w = Writer::new(SPILL_DROP);
                w.u64(*key);
                w.u64(*len);
                w.frame()
            }
            Event::FontAsk(b) => {
                let mut w = Writer::new(FONT_ASK);
                w.bytes(b);
                w.frame()
            }
            Event::FontRead(b) => {
                let mut w = Writer::new(FONT_READ);
                w.bytes(b);
                w.frame()
            }
            Event::Picture(p) => {
                let mut w = Writer::new(PICTURE);
                w.bytes(&p.world);
                w.u8(match p.grade {
                    Grade::Baseline => 0,
                    Grade::Unforced => 1,
                    Grade::Forced => 2,
                });
                w.u8(u8::from(p.framed));
                w.u8(u8::from(p.complete));
                w.u8(u8::from(p.loaded));
                p.canvas.iter().for_each(|&c| w.u8(c));
                w.u64(u64::from(p.width));
                w.u64(u64::from(p.height));
                w.bytes(&p.rgba);
                w.u64(p.layers.len() as u64);
                for l in &p.layers {
                    match l {
                        PaintLayer::Picture(px) => {
                            w.u8(0);
                            w.bytes(px);
                        }
                        PaintLayer::Surface {
                            document,
                            origin,
                            clip,
                            radii,
                        } => {
                            w.u8(1);
                            w.bytes(document.as_bytes());
                            w.u64(i64::from(origin.0) as u64);
                            w.u64(i64::from(origin.1) as u64);
                            for v in clip.iter().chain(radii.iter()) {
                                w.u64(v.to_bits());
                            }
                        }
                        PaintLayer::GroupBegin(o) => {
                            w.u8(2);
                            w.u64(o.to_bits());
                        }
                        PaintLayer::GroupEnd => w.u8(3),
                    }
                }
                w.frame()
            }
        }
    }

    pub fn decode(p: &[u8]) -> Result<Event, Malformed> {
        let (mut r, kind) = Reader::open(p)?;
        let e = match kind {
            READY => Event::Ready,
            ANSWER_I32 => Event::I32(i32::from_le_bytes(
                r.take(4)?.try_into().expect("four bytes"),
            )),
            ANSWER_BYTES => Event::Bytes(r.bytes()?),
            ANSWER_UNIT => Event::Unit,
            OUTPUT => {
                let stream = r.u8()?;
                if stream != 1 && stream != 2 {
                    return Err(Malformed(format!("output on stream {stream}")));
                }
                Event::Output {
                    stream,
                    bytes: r.bytes()?,
                }
            }
            SPILL_WRITE => Event::SpillWrite(r.bytes()?),
            SPILL_READ => Event::SpillRead {
                key: r.u64()?,
                off: r.u64()?,
                len: r.u64()?,
            },
            ROOM_WANT => Event::RoomWant(r.u64()?),
            SPILL_DROP => Event::SpillDrop {
                key: r.u64()?,
                len: r.u64()?,
            },
            FONT_ASK => Event::FontAsk(r.bytes()?),
            FONT_READ => Event::FontRead(r.bytes()?),
            PICTURE => {
                let world = r.bytes()?;
                let grade = match r.u8()? {
                    0 => Grade::Baseline,
                    1 => Grade::Unforced,
                    2 => Grade::Forced,
                    g => return Err(Malformed(format!("a picture graded {g}"))),
                };
                let flag = |r: &mut Reader<'_>, what: &str| match r.u8()? {
                    0 => Ok(false),
                    1 => Ok(true),
                    b => Err(Malformed(format!("a picture's {what} flag of {b}"))),
                };
                let framed = flag(&mut r, "framed")?;
                let complete = flag(&mut r, "complete")?;
                let loaded = flag(&mut r, "loaded")?;
                let canvas = [r.u8()?, r.u8()?, r.u8()?];
                let side = |r: &mut Reader<'_>| {
                    let v = r.u64()?;
                    u32::try_from(v).map_err(|_| Malformed(format!("a picture side of {v}")))
                };
                let width = side(&mut r)?;
                let height = side(&mut r)?;
                let mut p = Picture {
                    world,
                    grade,
                    framed,
                    complete,
                    loaded,
                    canvas,
                    width,
                    height,
                    rgba: r.bytes()?,
                    layers: Vec::new(),
                };
                let n = r.u64()?;
                for _ in 0..n {
                    let layer = match r.u8()? {
                        0 => PaintLayer::Picture(r.bytes()?),
                        1 => {
                            let document = String::from_utf8(r.bytes()?).map_err(|e| {
                                Malformed(format!(
                                    "a surface layer's document that is not UTF-8: {e}"
                                ))
                            })?;
                            let coord = |r: &mut Reader<'_>| {
                                let v = r.u64()? as i64;
                                i32::try_from(v)
                                    .map_err(|_| Malformed(format!("a surface origin of {v}")))
                            };
                            let origin = (coord(&mut r)?, coord(&mut r)?);
                            let mut v = [0f64; 12];
                            for x in &mut v {
                                *x = f64::from_bits(r.u64()?);
                            }
                            PaintLayer::Surface {
                                document,
                                origin,
                                clip: [v[0], v[1], v[2], v[3]],
                                radii: [v[4], v[5], v[6], v[7], v[8], v[9], v[10], v[11]],
                            }
                        }
                        2 => PaintLayer::GroupBegin(f64::from_bits(r.u64()?)),
                        3 => PaintLayer::GroupEnd,
                        k => return Err(Malformed(format!("a picture layer of kind {k}"))),
                    };
                    p.layers.push(layer);
                }
                p.check()?;
                Event::Picture(p)
            }
            k => return Err(Malformed(format!("an event of kind {k:#x}"))),
        };
        r.end()?;
        Ok(e)
    }
}

/// The framing: a u64 length (apiclient_sandbox::frame).
pub const LEN_BYTES: usize = 8;

/// The zone's reader of the engine's frames as the pump delivers their bytes.
pub fn frames_from_engine() -> FrameBuffer {
    FrameBuffer::new(LEN_BYTES, MAX_FROM_ENGINE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(frame: &[u8]) -> Vec<u8> {
        let mut b = frames_from_engine();
        b.push(frame);
        let p = b.take().expect("a frame").expect("well formed");
        assert_eq!(b.finish(), Ok(()), "one frame");
        p
    }

    #[test]
    fn every_message_round_trips() {
        let calls = [
            Call::Module {
                compiled: vec![1, 2, 3],
                room: 1 << 33,
                ceiling: u64::MAX,
            },
            Call::Init {
                html: b"<p>".to_vec(),
                facts: (0..INIT_FACTS).map(|i| vec![i as u8; i]).collect(),
            },
            Call::Load,
            Call::SetReferenced(true),
            Call::SetArrival(b"navigate".to_vec()),
            Call::Begin {
                recipes: vec![],
                writer: b"w".to_vec(),
            },
            Call::Step {
                room: 7,
                ceiling: 1 << 30,
            },
            Call::Pending,
            Call::HostRequests,
            Call::HostNotices,
            Call::Result,
            Call::ResultNext,
            Call::ParkNext,
            Call::Teardown,
            Call::SetAttackerSite(b"attacker.test".to_vec()),
            Call::SetBinaryDigest(vec![b'a'; 64]),
            Call::ReceiveCookies(b"[]".to_vec()),
            Call::Request(Default::default()),
            Call::Provide {
                identity: Default::default(),
                how: b"sent".to_vec(),
                grants: Vec::new(),
                reach: b"observed".to_vec(),
                reply: b"null".to_vec(),
                body: None,
            },
            Call::Provide {
                identity: Default::default(),
                how: b"sent".to_vec(),
                grants:
                    b"https://a.test actor=tool method=GET\nhttps://b.test actor=drive method=GET"
                        .to_vec(),
                reach: b"observed".to_vec(),
                reply: b"{}".to_vec(),
                body: Some(vec![]),
            },
            Call::Decline {
                line: b"GET".to_vec(),
                reason: b"blocked-signal:provenance=forced".to_vec(),
            },
            Call::Surface,
            Call::NoveltyTake,
            Call::RecordTake,
            Call::Level1Account,
            Call::NoveltyLearn(b"novelty/2\nendpoint 3f3cd10f7581604d87d28e192080bc3b\n".to_vec()),
            Call::RequestPark,
            Call::ParkRoom(1 << 40),
            Call::PaintAhead(900),
            Call::SpillWritten(9),
            Call::RoomGrant(1 << 30),
            Call::SpillBytes(None),
            Call::SpillBytes(Some(b"blob".to_vec())),
            Call::FontAnswer(b"reply".to_vec()),
            Call::FontFile(b"sfnt".to_vec()),
            Call::HostReply {
                req: 7,
                how: b"sent".to_vec(),
                grants: b"https://a.test actor=tool method=GET".to_vec(),
                reach: b"derived".to_vec(),
                reply: b"{}".to_vec(),
                body: Some(b"<p>".to_vec()),
            },
            Call::HostReply {
                req: u32::MAX,
                how: b"unknown".to_vec(),
                grants: Vec::new(),
                reach: b"observed".to_vec(),
                reply: b"{}".to_vec(),
                body: None,
            },
            Call::HostAnswer {
                req: 4,
                json: b"{\"peer\":\"https://b.test\",\"held\":\"h1\"}".to_vec(),
                completion: 0,
                body: None,
            },
            Call::HostDecline {
                req: 3,
                reason: b"blocked-signal:driven=driven".to_vec(),
            },
            Call::Route {
                record: b"windowproxy.post\td1.1-0123456789abcdef".to_vec(),
                sender_origin: b"https://a.test".to_vec(),
                due: -5,
                sent: 9,
            },
            Call::WorldGone(b"d1:3".to_vec()),
            Call::Perform {
                token: b"2#7".to_vec(),
                record: b"windowproxy.get\td2\td1:3\tforced=0\t-\tlength".to_vec(),
                due: -3,
                sent: 11,
            },
            Call::HostAnswerRemote {
                req: 7,
                world: b"d2:1".to_vec(),
                marks: b"undriven,unpinned".to_vec(),
                sent: b"12".to_vec(),
                completion: b"N\tn1".to_vec(),
            },
            Call::HostAnswersExhausted(7),
            Call::Join {
                html: b"<p>".to_vec(),
                facts: (0..INIT_FACTS).map(|i| vec![b'j'; i]).collect(),
                arrival: b"derived,undriven,unpinned".to_vec(),
            },
            Call::Paint,
            Call::RequestPaintEveryWorld,
            Call::SetObservedWorld,
            Call::SetPresented,
            Call::SetReplaysPerson,
            Call::PersonAct(b"click\t\tparse#4\t{}\tnone\tcomplete".to_vec()),
            Call::PersonEnded,
            Call::PersonDisplay(b"viewport-size 1 800,600\nwindow-rect 1 0,0,800,674\n".to_vec()),
            Call::SetPopupsAllowed,
            Call::AdoptEnvironment(b"viewport-size 0 1280,720".to_vec()),
            Call::PersonResize(b"viewport-size 1 800,600\nwindow-rect 1 0,0,800,674\n".to_vec()),
            Call::PersonLeave { closed: false },
            Call::PersonLeave { closed: true },
            Call::PersonNavigate,
            Call::PersonQuit,
            Call::PersonKey(PersonKey {
                pressed: true,
                key: b"q".to_vec(),
                code: b"KeyQ".to_vec(),
                text: b"q".to_vec(),
                location: 0,
                key_code: 81,
                modifiers: PERSON_KEY_SHIFT,
                repeat: false,
            }),
            Call::PersonPointer {
                doc: b"d1.1-00112233aabbccdd".to_vec(),
                act: PersonPointer {
                    kind: PointerKind::Press,
                    client: (12.5, 30.0),
                    screen: (12.5, 92.0),
                    movement: (0.0, 0.0),
                    button: 2,
                    buttons: 2,
                    modifiers: PERSON_KEY_SHIFT,
                    clicks: 1,
                    act: 7,
                },
            },
            Call::PersonGatheredWaiting,
            Call::PaintSerial(Vec::new()),
            Call::PersonWheel {
                doc: b"d1".to_vec(),
                wheel: PersonWheel {
                    client: (12.5, 30.0),
                    screen: (12.5, 92.0),
                    delta: (0.0, -120.0),
                    modifiers: PERSON_KEY_SHIFT,
                },
            },
            Call::ApplyViewState(b"tab-title\t#text\tExample Domain\n".to_vec()),
            Call::PersonTraverse(-1),
            Call::PersonFragment(b"https://a.test/x#y".to_vec()),
            Call::PersonCommand(b"Copy".to_vec()),
            Call::WatchProof(b"123456789012345".to_vec()),
            Call::SeatHistoryEntry(b"3\t1\tauto\t0\t700\tAA==".to_vec()),
            Call::SetSeen(b"[{}]".to_vec()),
            Call::SetReaders(b"R\tk\ta\n".to_vec()),
            Call::PaceClock,
            Call::PacedWait,
            Call::PacedReached(16.5),
            Call::PersonTraverse(2),
            Call::PersonHitIntent,
            Call::ParkBlob(3),
            Call::ParkBlobPut(vec![0, 1, 0xff]),
        ];
        for c in calls {
            assert_eq!(Call::decode(&payload(&c.encode())), Ok(c));
        }
        let events = [
            Event::Ready,
            Event::I32(-3),
            Event::Bytes(b"{}".to_vec()),
            Event::Unit,
            Event::Output {
                stream: 2,
                bytes: b"@GAP".to_vec(),
            },
            Event::SpillWrite(b"cold".to_vec()),
            Event::FontAsk(b"question".to_vec()),
            Event::FontRead(b"key".to_vec()),
            Event::SpillRead {
                key: 3,
                off: 1,
                len: 2,
            },
            Event::SpillDrop { key: 3, len: 4 },
            Event::RoomWant(1 << 20),
            Event::Picture(picture()),
            Event::Picture(Picture {
                world: b"baseline".to_vec(),
                grade: Grade::Baseline,
                framed: false,
                complete: false,
                loaded: false,
                canvas: [255; 3],
                width: 0,
                height: 0,
                rgba: vec![],
                layers: Vec::new(),
            }),
        ];
        for e in events {
            assert_eq!(Event::decode(&payload(&e.encode())), Ok(e));
        }
    }

    /// A 2x1 picture of a forked world.
    fn picture() -> Picture {
        Picture {
            world: b"d1:1:2".to_vec(),
            grade: Grade::Forced,
            framed: true,
            complete: true,
            loaded: true,
            canvas: [18, 1, 0],
            width: 2,
            height: 1,
            rgba: vec![255, 0, 0, 255, 0, 0, 255, 128],
            layers: Vec::new(),
        }
    }

    #[test]
    fn a_blank_picture_is_one_colour_with_nothing_over_it() {
        let blank = Picture {
            rgba: [18, 18, 18, 255].repeat(2),
            ..picture()
        };
        assert!(blank.blank());
        assert!(!picture().blank());
        assert!(
            !Picture {
                layers: vec![PaintLayer::Picture(vec![0; 8])],
                ..blank
            }
            .blank()
        );
    }

    /// Each shape rule `Picture::check` states refuses the picture that breaks it, on the wire.
    #[test]
    fn misshapen_pictures_are_refused() {
        let refused = |p: Picture| {
            let frame = Event::Picture(p).encode();
            assert!(Event::decode(&payload(&frame)).is_err());
        };
        refused(Picture {
            rgba: vec![0; 7],
            layers: Vec::new(),
            ..picture()
        });
        refused(Picture {
            width: 3,
            ..picture()
        });
        refused(Picture {
            framed: false,
            complete: false,
            ..picture()
        });
        refused(Picture {
            width: 0,
            height: 0,
            rgba: vec![],
            layers: Vec::new(),
            ..picture()
        });
        refused(Picture {
            world: b"baseline".to_vec(),
            ..picture()
        });
        refused(Picture {
            grade: Grade::Baseline,
            ..picture()
        });
        refused(Picture {
            world: vec![],
            ..picture()
        });
        // A side past u32 and a grade or flag outside its closed set, which no `Picture` can hold. The grade follows
        // the world's six bytes.
        let good = payload(&Event::Picture(picture()).encode());
        let at = 7 + 8 + 6;
        for (i, b) in [(at, 3u8), (at + 1, 2), (at + 2, 2), (at + 3, 2)] {
            let mut bad = good.clone();
            bad[i] = b;
            assert!(Event::decode(&bad).is_err(), "byte {i} = {b} decoded");
        }
        let mut wide = good.clone();
        wide[at + 4 + 4] = 1;
        assert!(Event::decode(&wide).is_err());
    }

    /// A streamed disk tier write is the event's own encoding, and a streamed read's head states what
    /// `Call::decode` reads from the whole answer.
    #[test]
    fn streamed_spill_frames_are_the_messages_encodings() {
        let mut streamed = spill_write_head(4);
        streamed.extend_from_slice(b"cold");
        assert_eq!(streamed, Event::SpillWrite(b"cold".to_vec()).encode());
        for (answer, stated) in [
            (Call::SpillBytes(None), None),
            (Call::SpillBytes(Some(b"blob".to_vec())), Some(4)),
            (Call::SpillBytes(Some(Vec::new())), Some(0)),
        ] {
            let p = payload(&answer.encode());
            let head = &p[..p.len().min(SPILL_BYTES_HEAD)];
            assert_eq!(spill_bytes_head(head, p.len() as u64), Ok(stated));
        }
        let p = payload(&Call::SpillBytes(Some(b"blob".to_vec())).encode());
        assert!(spill_bytes_head(&p[..SPILL_BYTES_HEAD], p.len() as u64 + 1).is_err());
        let w = payload(&Call::SpillWritten(3).encode());
        assert!(spill_bytes_head(&w[..SPILL_BYTES_REFUSED], SPILL_BYTES_REFUSED as u64).is_err());
    }

    /// What a compromised engine process could send is refused with an error, never a panic.
    #[test]
    fn malformed_events_are_refused() {
        let good = payload(&Event::Bytes(b"abc".to_vec()).encode());
        let mut bad_magic = good.clone();
        bad_magic[0] = b'X';
        let mut bad_version = good.clone();
        bad_version[4] = VERSION as u8 + 1;
        let mut trailing = good.clone();
        trailing.push(0);
        let mut long_string = good.clone();
        long_string[7..15].copy_from_slice(&u64::MAX.to_le_bytes());
        let mut bad_stream = payload(
            &Event::Output {
                stream: 1,
                bytes: vec![],
            }
            .encode(),
        );
        bad_stream[7] = 3;
        let mut bad_kind = good.clone();
        bad_kind[6] = 0x7f;
        for p in [
            &bad_magic,
            &bad_version,
            &trailing,
            &long_string,
            &bad_stream,
            &bad_kind,
            &good[..good.len() - 1].to_vec(),
            &vec![],
        ] {
            assert!(Event::decode(p).is_err(), "{p:?} decoded");
        }
    }

    /// Each kind is refused past its own length at its head, and a large answer only the zone's own call lets in.
    #[test]
    fn a_kind_is_held_to_its_length() {
        let takes = |kind: u8, n: u64, owed| {
            let mut frames = frames_from_engine();
            let mut head = Writer::new(kind).frame();
            head[..8].copy_from_slice(&n.to_le_bytes());
            frames.push(&head);
            // Its payload is waited for, or it is refused.
            take_from_engine(&mut frames, owed).is_none()
        };
        let (bytes, number) = (AnswerType::Bytes, AnswerType::I32);
        assert!(takes(ANSWER_BYTES, BYTES_HEAD + BYTES_MOST, bytes));
        assert!(!takes(ANSWER_BYTES, BYTES_HEAD + BYTES_MOST + 1, bytes));
        assert!(!takes(ANSWER_BYTES, BYTES_MOST, number));
        assert!(!takes(PICTURE, BYTES_MOST, bytes));
        assert!(takes(PICTURE, MAX_FROM_ENGINE, AnswerType::Picture));
        assert!(!takes(PICTURE, MAX_FROM_ENGINE + 1, AnswerType::Picture));
        assert!(takes(SPILL_WRITE, BYTES_HEAD + BYTES_MOST, number));
        assert!(!takes(SPILL_WRITE, BYTES_HEAD + BYTES_MOST + 1, number));
        assert!(takes(OUTPUT, OUTPUT_MOST as u64, number));
        assert!(!takes(OUTPUT, 2 * OUTPUT_MOST as u64, number));
        for kind in [READY, ANSWER_I32, SPILL_READ, SPILL_DROP, ROOM_WANT, 0x7f] {
            assert!(!takes(kind, 1000, number), "{kind:#x}");
        }
    }
}
