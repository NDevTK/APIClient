//! quiche/quic/core/frames/quic_frame.cc at ac027f30: QuicFrame, one frame of any kind, and what works on lists
//! of them. quiche's tagged union of inlined frames and owning pointers is an enum here, boxing the frames quiche
//! keeps out of line; a frame owns what it points to, so DeleteFrame and DeleteFrames are its drop, and
//! CopyQuicFrame and CopyQuicFrames its clone. The frames borrow read-path data for `'a`.
//! gQUIC's GOAWAY and STOP_WAITING frames are not ported: under RFCv1 they are neither built nor parsed.

use std::fmt;

use super::quic_ack_frame::QuicAckFrame;
use super::quic_ack_frequency_frame::QuicAckFrequencyFrame;
use super::quic_blocked_frame::QuicBlockedFrame;
use super::quic_connection_close_frame::QuicConnectionCloseFrame;
use super::quic_crypto_frame::QuicCryptoFrame;
use super::quic_datagram_frame::QuicDatagramFrame;
use super::quic_handshake_done_frame::QuicHandshakeDoneFrame;
use super::quic_immediate_ack_frame::QuicImmediateAckFrame;
use super::quic_max_streams_frame::QuicMaxStreamsFrame;
use super::quic_mtu_discovery_frame::QuicMtuDiscoveryFrame;
use super::quic_new_connection_id_frame::QuicNewConnectionIdFrame;
use super::quic_new_token_frame::QuicNewTokenFrame;
use super::quic_padding_frame::QuicPaddingFrame;
use super::quic_path_challenge_frame::QuicPathChallengeFrame;
use super::quic_path_response_frame::QuicPathResponseFrame;
use super::quic_ping_frame::QuicPingFrame;
use super::quic_reset_stream_at_frame::QuicResetStreamAtFrame;
use super::quic_retire_connection_id_frame::QuicRetireConnectionIdFrame;
use super::quic_rst_stream_frame::QuicRstStreamFrame;
use super::quic_stop_sending_frame::QuicStopSendingFrame;
use super::quic_stream_frame::QuicStreamFrame;
use super::quic_streams_blocked_frame::QuicStreamsBlockedFrame;
use super::quic_window_update_frame::QuicWindowUpdateFrame;
use crate::quiche::quic::core::quic_constants::INVALID_CONTROL_FRAME_ID;
use crate::quiche::quic::core::quic_types::{QuicControlFrameId, QuicFrameType, QuicStreamId};

#[derive(Clone, Debug)]
pub enum QuicFrame<'a> {
    Padding(QuicPaddingFrame),
    MtuDiscovery(QuicMtuDiscoveryFrame),
    Ping(QuicPingFrame),
    MaxStreams(QuicMaxStreamsFrame),
    StreamsBlocked(QuicStreamsBlockedFrame),
    Stream(QuicStreamFrame<'a>),
    HandshakeDone(QuicHandshakeDoneFrame),
    WindowUpdate(QuicWindowUpdateFrame),
    Blocked(QuicBlockedFrame),
    StopSending(QuicStopSendingFrame),
    PathChallenge(QuicPathChallengeFrame),
    PathResponse(QuicPathResponseFrame),
    ImmediateAck(QuicImmediateAckFrame),
    Ack(Box<QuicAckFrame>),
    RstStream(Box<QuicRstStreamFrame>),
    ConnectionClose(Box<QuicConnectionCloseFrame>),
    NewConnectionId(Box<QuicNewConnectionIdFrame>),
    RetireConnectionId(Box<QuicRetireConnectionIdFrame>),
    NewToken(Box<QuicNewTokenFrame>),
    Datagram(Box<QuicDatagramFrame<'a>>),
    Crypto(Box<QuicCryptoFrame<'a>>),
    AckFrequency(Box<QuicAckFrequencyFrame>),
    ResetStreamAt(Box<QuicResetStreamAtFrame>),
}

/// A packet's frames, in order.
pub type QuicFrames<'a> = Vec<QuicFrame<'a>>;

impl QuicFrame<'_> {
    /// The frame's type, quiche's QuicFrame::type.
    pub fn frame_type(&self) -> QuicFrameType {
        use QuicFrameType as T;
        match self {
            QuicFrame::Padding(_) => T::PADDING_FRAME,
            QuicFrame::MtuDiscovery(_) => T::MTU_DISCOVERY_FRAME,
            QuicFrame::Ping(_) => T::PING_FRAME,
            QuicFrame::MaxStreams(_) => T::MAX_STREAMS_FRAME,
            QuicFrame::StreamsBlocked(_) => T::STREAMS_BLOCKED_FRAME,
            QuicFrame::Stream(_) => T::STREAM_FRAME,
            QuicFrame::HandshakeDone(_) => T::HANDSHAKE_DONE_FRAME,
            QuicFrame::WindowUpdate(_) => T::WINDOW_UPDATE_FRAME,
            QuicFrame::Blocked(_) => T::BLOCKED_FRAME,
            QuicFrame::StopSending(_) => T::STOP_SENDING_FRAME,
            QuicFrame::PathChallenge(_) => T::PATH_CHALLENGE_FRAME,
            QuicFrame::PathResponse(_) => T::PATH_RESPONSE_FRAME,
            QuicFrame::ImmediateAck(_) => T::IMMEDIATE_ACK_FRAME,
            QuicFrame::Ack(_) => T::ACK_FRAME,
            QuicFrame::RstStream(_) => T::RST_STREAM_FRAME,
            QuicFrame::ConnectionClose(_) => T::CONNECTION_CLOSE_FRAME,
            QuicFrame::NewConnectionId(_) => T::NEW_CONNECTION_ID_FRAME,
            QuicFrame::RetireConnectionId(_) => T::RETIRE_CONNECTION_ID_FRAME,
            QuicFrame::NewToken(_) => T::NEW_TOKEN_FRAME,
            QuicFrame::Datagram(_) => T::DATAGRAM_FRAME,
            QuicFrame::Crypto(_) => T::CRYPTO_FRAME,
            QuicFrame::AckFrequency(_) => T::ACK_FREQUENCY_FRAME,
            QuicFrame::ResetStreamAt(_) => T::RESET_STREAM_AT_FRAME,
        }
    }

    /// The control frame ID of a control frame; None for any other.
    fn control_frame_id_mut(&mut self) -> Option<&mut QuicControlFrameId> {
        match self {
            QuicFrame::RstStream(f) => Some(&mut f.control_frame_id),
            QuicFrame::WindowUpdate(f) => Some(&mut f.control_frame_id),
            QuicFrame::Blocked(f) => Some(&mut f.control_frame_id),
            QuicFrame::StreamsBlocked(f) => Some(&mut f.control_frame_id),
            QuicFrame::MaxStreams(f) => Some(&mut f.control_frame_id),
            QuicFrame::Ping(f) => Some(&mut f.control_frame_id),
            QuicFrame::StopSending(f) => Some(&mut f.control_frame_id),
            QuicFrame::NewConnectionId(f) => Some(&mut f.control_frame_id),
            QuicFrame::RetireConnectionId(f) => Some(&mut f.control_frame_id),
            QuicFrame::HandshakeDone(f) => Some(&mut f.control_frame_id),
            QuicFrame::AckFrequency(f) => Some(&mut f.control_frame_id),
            QuicFrame::NewToken(f) => Some(&mut f.control_frame_id),
            QuicFrame::ResetStreamAt(f) => Some(&mut f.control_frame_id),
            _ => None,
        }
    }
}

/// RemoveFramesForStream: removes the STREAM frames of `stream_id`, keeping the others in order.
pub fn remove_frames_for_stream(frames: &mut QuicFrames<'_>, stream_id: QuicStreamId) {
    frames.retain(|frame| !matches!(frame, QuicFrame::Stream(s) if s.stream_id == stream_id));
}

/// Whether `frames` holds a DATAGRAM frame.
pub fn has_datagram_frame(frames: &QuicFrames<'_>) -> bool {
    frames.iter().any(|f| matches!(f, QuicFrame::Datagram(_)))
}

/// Whether `frames` holds DATAGRAM frames and nothing else.
pub fn has_only_datagram_frame(frames: &QuicFrames<'_>) -> bool {
    !frames.is_empty() && frames.iter().all(|f| matches!(f, QuicFrame::Datagram(_)))
}

/// Whether frames of `type` are retransmittable control frames. GOAWAY_FRAME counts, as in quiche, though RFCv1
/// has none.
pub fn is_control_frame(r#type: QuicFrameType) -> bool {
    use QuicFrameType as T;
    matches!(
        r#type,
        T::RST_STREAM_FRAME
            | T::GOAWAY_FRAME
            | T::WINDOW_UPDATE_FRAME
            | T::BLOCKED_FRAME
            | T::STREAMS_BLOCKED_FRAME
            | T::MAX_STREAMS_FRAME
            | T::PING_FRAME
            | T::STOP_SENDING_FRAME
            | T::NEW_CONNECTION_ID_FRAME
            | T::RETIRE_CONNECTION_ID_FRAME
            | T::HANDSHAKE_DONE_FRAME
            | T::ACK_FREQUENCY_FRAME
            | T::NEW_TOKEN_FRAME
            | T::RESET_STREAM_AT_FRAME
    )
}

/// GetControlFrameId: `frame`'s control frame ID, or INVALID_CONTROL_FRAME_ID when it has none.
pub fn get_control_frame_id(frame: &QuicFrame<'_>) -> QuicControlFrameId {
    match frame {
        QuicFrame::RstStream(f) => f.control_frame_id,
        QuicFrame::WindowUpdate(f) => f.control_frame_id,
        QuicFrame::Blocked(f) => f.control_frame_id,
        QuicFrame::StreamsBlocked(f) => f.control_frame_id,
        QuicFrame::MaxStreams(f) => f.control_frame_id,
        QuicFrame::Ping(f) => f.control_frame_id,
        QuicFrame::StopSending(f) => f.control_frame_id,
        QuicFrame::NewConnectionId(f) => f.control_frame_id,
        QuicFrame::RetireConnectionId(f) => f.control_frame_id,
        QuicFrame::HandshakeDone(f) => f.control_frame_id,
        QuicFrame::AckFrequency(f) => f.control_frame_id,
        QuicFrame::NewToken(f) => f.control_frame_id,
        QuicFrame::ResetStreamAt(f) => f.control_frame_id,
        _ => INVALID_CONTROL_FRAME_ID,
    }
}

/// SetControlFrameId: sets the control frame ID of `frame`, which is a control frame.
pub fn set_control_frame_id(control_frame_id: QuicControlFrameId, frame: &mut QuicFrame<'_>) {
    match frame.control_frame_id_mut() {
        Some(id) => *id = control_frame_id,
        None => apiclient_check::dfail!(
            "Try to set control frame id of a frame without control frame id"
        ),
    }
}

/// CopyRetransmittableControlFrame: a copy of `frame`, which is a retransmittable control frame. Anything else
/// copies as a PING with no control frame ID.
pub fn copy_retransmittable_control_frame<'a>(frame: &QuicFrame<'a>) -> QuicFrame<'a> {
    if is_control_frame(frame.frame_type()) {
        return frame.clone();
    }
    apiclient_check::dfail!(&format!(
        "Try to copy a non-retransmittable control frame: {frame}"
    ));
    QuicFrame::Ping(QuicPingFrame::new(INVALID_CONTROL_FRAME_ID))
}

/// QuicFrameToString.
pub fn quic_frame_to_string(frame: &QuicFrame<'_>) -> String {
    frame.to_string()
}

/// QuicFramesToString: each frame's text, one after another.
pub fn quic_frames_to_string(frames: &QuicFrames<'_>) -> String {
    frames.iter().map(quic_frame_to_string).collect()
}

impl fmt::Display for QuicFrame<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QuicFrame::Padding(x) => write!(f, "type {{ PADDING_FRAME }} {x}"),
            QuicFrame::RstStream(x) => write!(f, "type {{ RST_STREAM_FRAME }} {x}"),
            QuicFrame::ConnectionClose(x) => write!(f, "type {{ CONNECTION_CLOSE_FRAME }} {x}"),
            QuicFrame::WindowUpdate(x) => write!(f, "type {{ WINDOW_UPDATE_FRAME }} {x}"),
            QuicFrame::Blocked(x) => write!(f, "type {{ BLOCKED_FRAME }} {x}"),
            QuicFrame::Stream(x) => write!(f, "type {{ STREAM_FRAME }} {x}"),
            QuicFrame::Ack(x) => write!(f, "type {{ ACK_FRAME }} {x}"),
            QuicFrame::Ping(x) => write!(f, "type {{ PING_FRAME }} {x}"),
            QuicFrame::Crypto(x) => write!(f, "type {{ CRYPTO_FRAME }} {x}"),
            QuicFrame::MtuDiscovery(_) => write!(f, "type {{ MTU_DISCOVERY_FRAME }} "),
            QuicFrame::NewConnectionId(x) => write!(f, "type {{ NEW_CONNECTION_ID }} {x}"),
            QuicFrame::RetireConnectionId(x) => write!(f, "type {{ RETIRE_CONNECTION_ID }} {x}"),
            QuicFrame::MaxStreams(x) => write!(f, "type {{ MAX_STREAMS }} {x}"),
            QuicFrame::StreamsBlocked(x) => write!(f, "type {{ STREAMS_BLOCKED }} {x}"),
            QuicFrame::PathResponse(x) => write!(f, "type {{ PATH_RESPONSE }} {x}"),
            QuicFrame::PathChallenge(x) => write!(f, "type {{ PATH_CHALLENGE }} {x}"),
            QuicFrame::StopSending(x) => write!(f, "type {{ STOP_SENDING }} {x}"),
            QuicFrame::Datagram(x) => write!(f, "type {{ DATAGRAM_FRAME }}{x}"),
            QuicFrame::NewToken(x) => write!(f, "type {{ NEW_TOKEN_FRAME }}{x}"),
            QuicFrame::HandshakeDone(x) => write!(f, "type {{ HANDSHAKE_DONE_FRAME }} {x}"),
            QuicFrame::AckFrequency(x) => write!(f, "type {{ ACK_FREQUENCY_FRAME }} {x}"),
            QuicFrame::ImmediateAck(x) => write!(f, "type {{ IMMEDIATE_ACK_FRAME }} {x}"),
            QuicFrame::ResetStreamAt(x) => write!(f, "type {{ RESET_STREAM_AT_FRAME }} {x}"),
        }
    }
}
