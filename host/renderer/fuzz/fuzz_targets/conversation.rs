//! What the zone reads of a renderer (host/renderer/src/conversation.rs), over any bytes. The first byte says how the stream is
//! cut. Document 1 has all of its bytes, document 2 waits for more, and no other was given.
//!
//! Nothing panics; what is heard are the stream's own bytes, each message written again as it stood there; every message names a
//! document that was given, none once it rests; and how the stream is cut changes nothing.

#![no_main]

use apiclient_messages::{Bytes, Document, Str, ToHost, ToRenderer, frame};
use apiclient_renderer::{Broken, Conversation};
use libfuzzer_sys::fuzz_target;

fn hear(stream: &[u8], cut: usize) -> (Vec<ToHost>, Result<(), Broken>) {
    let mut conversation = Conversation::default();
    for number in [1, 2] {
        conversation.say(&ToRenderer::Commit {
            document: Document(number),
            address: Str::new("http://a.test/").expect("short"),
            name: Str::new("").expect("short"),
            work: 1,
        });
        conversation.say(&ToRenderer::Body {
            document: Document(number),
            bytes: Bytes::new(*b"").expect("short"),
            last: number == 1,
        });
    }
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
    let mut again = Vec::new();
    for message in &heard {
        again.extend(frame(message));
        let document = match message {
            ToHost::Crashed { .. } => continue,
            ToHost::Resting { document, .. } => {
                assert_eq!(*document, Document(1), "a document rests without its bytes");
                assert!(!std::mem::replace(&mut rests, true), "one rests twice");
                continue;
            }
            ToHost::Found { document, .. }
            | ToHost::Gap { document, .. }
            | ToHost::Threw { document, .. } => document,
        };
        assert!(matches!(document.0, 1 | 2), "{document:?} was not given");
        assert!(document.0 == 2 || !rests, "one that rests goes on");
    }
    assert!(stream.starts_with(&again), "a message is read as another");
});
