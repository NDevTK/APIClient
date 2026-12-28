//! What the zone reads of a renderer (host/renderer/src/conversation.rs), over any bytes. The first byte says how the stream is
//! cut. Document 1 has all of its bytes, document 2 waits for more, and no other was given.
//!
//! Nothing panics; what is heard are the stream's own bytes, each message written again as it stood there; every message names a
//! document that was given, none once it rests; a request has a number above the last and no more than one may have; and how the stream is cut changes nothing.

#![no_main]

use apiclient_messages::{Bytes, Document, Paths, Request, ToHost, ToRenderer, frame};
use apiclient_renderer::{Broken, Conversation, Heard};
use libfuzzer_sys::fuzz_target;

fn hear(stream: &[u8], cut: usize) -> (Vec<Heard>, Result<(), Broken>) {
    let mut conversation = Conversation::default();
    for number in [1, 2] {
        conversation.say(&ToRenderer::Commit {
            document: Document(number),
            paths: if number == 1 {
                Paths::Visit
            } else {
                Paths::All
            },
            work: 1,
            memory: u64::MAX,
        });
        conversation.say(&ToRenderer::Opens {
            document: Document(number),
            bytes: Bytes::new(*b"").expect("short"),
            last: number == 1,
        });
    }
    conversation.say(&ToRenderer::Body {
        document: Document(1),
        at: 0,
        bytes: Bytes::new(*b"").expect("short"),
        last: true,
        length: 0,
    });
    let mut heard = Vec::new();
    for piece in stream.chunks(cut) {
        let (said, result) = conversation.hear(piece);
        heard.extend(said);
        if result.is_err() {
            return (heard, result);
        }
    }
    (heard, conversation.closed())
}

fuzz_target!(|input: &[u8]| {
    let Some((cut, stream)) = input.split_first() else {
        return;
    };
    let whole = hear(stream, stream.len().max(1));
    assert_eq!(hear(stream, usize::from(*cut).max(1)), whole);
    let (heard, _) = whole;
    let mut rests = false;
    // The messages that every byte so far is of, until a request comes, whose body may be cut anywhere.
    let mut again = Some(Vec::new());
    let mut last = Request(0);
    for heard in &heard {
        let message = match heard {
            Heard::Said(message) => message,
            Heard::Long(document, _) => {
                assert!(matches!(document.0, 1 | 2), "{document:?} was not given");
                again = None;
                continue;
            }
            Heard::Asked(asked) => {
                assert!(asked.request > last, "a number came twice");
                last = asked.request;
                let size = |of: &(String, Vec<u8>)| of.0.len() + of.1.len();
                let headers: usize = asked.headers.iter().map(size).sum();
                assert!(headers <= Request::HEADERS);
                assert!(
                    asked
                        .body
                        .as_ref()
                        .is_none_or(|of| of.len() <= Request::BODY)
                );
                assert!(matches!(asked.document.0, 1 | 2));
                assert!(asked.document.0 == 2 || !rests, "one that rests asks");
                if let Some(again) = again.take() {
                    assert!(stream.starts_with(&again), "a message is read as another");
                }
                continue;
            }
        };
        if let Some(again) = &mut again {
            again.extend(frame(message));
        }
        let document = match message {
            ToHost::Ask { .. } | ToHost::AskHeader { .. } | ToHost::AskBytes { .. } => {
                panic!("a part of a request is heard alone")
            }
            ToHost::Crashed { .. } | ToHost::AskFace { .. } | ToHost::AskFont { .. } => continue,
            ToHost::Part { .. } => panic!("a part of what is longer is heard whole"),
            ToHost::Gap { document, .. } | ToHost::Drawn { document, .. } => {
                assert!(matches!(document.0, 1 | 2), "{document:?} was not given");
                continue;
            }
            ToHost::Resting { document, .. } => {
                assert_eq!(*document, Document(1), "a document rests without its bytes");
                assert!(!std::mem::replace(&mut rests, true), "one rests twice");
                continue;
            }
            ToHost::FrameGone { .. } => {
                panic!("no request of a frame was answered")
            }
            ToHost::Threw { document, .. } => document,
        };
        assert!(matches!(document.0, 1 | 2), "{document:?} was not given");
        assert!(document.0 == 2 || !rests, "one that rests goes on");
    }
    if let Some(again) = again {
        assert!(stream.starts_with(&again), "a message is read as another");
    }
});
