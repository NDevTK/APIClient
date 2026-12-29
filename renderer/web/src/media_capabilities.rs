//! Media Capabilities §2.4 The MediaCapabilities interface: which files this browser plays, as `canPlayType` has it.
//! Nothing is encoded, so `encodingInfo` says no to each.

use crate::given::Given;
use crate::media_types;
use crate::member::{Built, does, thread, type_error};
use crate::{browser, platform};
use renderer_heap::Value;
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::object::Row;
use renderer_js::text;

pub const NAVIGATOR: &[Built] = &[does("mediaCapabilities", |call| {
    platform::same(call, "mediaCapabilities", Home::MediaCapabilities)
})];

/// The members of a MediaDecodingConfiguration, and of its VideoConfiguration and AudioConfiguration.
const AUDIO: u32 = 0;
const VIDEO: u32 = 1;
const TYPE: u32 = 3;
const SOUND_TYPE: u32 = 2;
const PICTURE_TYPE: u32 = 2;
const RATE: u32 = 3;

/// Whether what a configuration has of sound or of pictures is played: false for the page's own connections, which have no codecs here.
fn plays(call: &mut Call<'_, '_>, of: Value, is_video: bool) -> Result<bool, Stop> {
    let fields = *call.mem.get(Row::at(of)).cells;
    let field = |i| fields.get(call.mem, i).expect("a member it needs");
    let place = if is_video { PICTURE_TYPE } else { SOUND_TYPE };
    let kind = text::whole(call.store(), call.mem, field(place)).to_string();
    let is_rate = !is_video || field(RATE).as_number().is_some_and(|rate| rate > 0.0);
    let decodes = thread(call.interpreter).decodes;
    let plays = media_types::is_played(&kind, is_video, decodes);
    plays.filter(|_| is_rate).ok_or_else(|| {
        let name = if is_video { "video" } else { "audio" };
        let why = format!("The {name} configuration dictionary is not valid.");
        type_error(call, &why)
    })
}

/// Whether all that a configuration has is played, and whether that is sound alone.
fn is_played(call: &mut Call<'_, '_>) -> Result<(bool, bool), Stop> {
    let [audio, video] = [AUDIO, VIDEO].map(|i| call.given_field(0, i));
    if audio == Value::HOLE && video == Value::HOLE {
        let why = "The configuration dictionary has neither |video| nor |audio| specified and needs at least one of them.";
        return Err(type_error(call, why));
    }
    let mut is_played = true;
    for (of, is_video) in [(video, true), (audio, false)] {
        if of != Value::HOLE {
            is_played &= plays(call, of, is_video)?;
        }
    }
    Ok((is_played, video == Value::HOLE))
}

pub const MEMBERS: &[Built] = &[
    does("decodingInfo", |call| {
        let (is_played, is_sound) = is_played(call)?;
        let is_file = call.given_field(0, TYPE) != Value::name(call.store().name("webrtc").0);
        let is_played = is_played && is_file;
        let says = [
            // By the processor alone, which Chrome 159 takes for much in pictures and for little in sound.
            ("powerEfficient", Value::boolean(is_played && is_sound)),
            ("smooth", Value::boolean(is_played)),
            ("supported", Value::boolean(is_played)),
            ("keySystemAccess", Value::NULL),
        ];
        let says = browser::object(call.interpreter, call.mem, says);
        Ok(browser::told(call, says))
    }),
    does("encodingInfo", |call| {
        is_played(call)?;
        let says = ["powerEfficient", "smooth", "supported"].map(|name| (name, Value::FALSE));
        let says = browser::object(call.interpreter, call.mem, says);
        Ok(browser::told(call, says))
    }),
];
