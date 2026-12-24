//! Media Capture and Streams §9 Enumerating Local Media Devices and §10 Obtaining local multimedia content, of a machine without a
//! camera and a microphone.
//!
//! Residual. Not covered: the devices of the machine, and a person who lets a page have them. The next diff builds: the message that
//! asks for a stream, and MediaStream. Absence shows as: a call that says there is no device.

use crate::given::Given;
use crate::member::{Built, does, type_error};
use crate::{browser, exception, platform};
use renderer_heap::{List, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::object::ObjectValue;

pub const NAVIGATOR: &[Built] = &[does("mediaDevices", |call| {
    platform::same(call, "mediaDevices", Home::MediaDevices)
})];

/// §4.3.5 MediaTrackSupportedConstraints, as Chrome 159 has them.
const SUPPORTED: [&str; 36] = [
    "aspectRatio",
    "autoGainControl",
    "brightness",
    "channelCount",
    "colorTemperature",
    "contrast",
    "deviceId",
    "displaySurface",
    "echoCancellation",
    "exposureCompensation",
    "exposureMode",
    "exposureTime",
    "facingMode",
    "focusDistance",
    "focusMode",
    "frameRate",
    "groupId",
    "height",
    "iso",
    "latency",
    "noiseSuppression",
    "pan",
    "pointsOfInterest",
    "resizeMode",
    "restrictOwnAudio",
    "sampleRate",
    "sampleSize",
    "saturation",
    "sharpness",
    "suppressLocalAudioPlayback",
    "tilt",
    "torch",
    "voiceIsolation",
    "whiteBalanceMode",
    "width",
    "zoom",
];

/// Whether the member of the constraints asks for a device: true, or constraints of a track.
fn is_asked(constraint: Value) -> bool {
    !matches!(constraint, Value::FALSE | Value::HOLE)
}

pub const DEVICES: &[Built] = &[
    does("enumerateDevices", |call| {
        let none = call.interpreter.array(call.mem, List::default());
        Ok(browser::told(call, none))
    }),
    does("getSupportedConstraints", |call| {
        let all = SUPPORTED.map(|name| (name, Value::TRUE));
        Ok(browser::object(call.interpreter, call.mem, all))
    }),
    does("getUserMedia", |call| {
        // `audio` and `video`.
        let given = [0, 3].map(|i| call.given_field(0, i));
        if !given.into_iter().any(is_asked) {
            let why = "At least one of audio and video must be requested";
            return Err(type_error(call, why));
        }
        no_device(call)
    }),
    does("getDisplayMedia", |call| {
        let why = "Permission denied";
        let error = exception::object(call.interpreter, call.mem, "NotAllowedError", why);
        Err(Stop::Throw(Value::object(error)))
    }),
    does("setCaptureHandleConfig", |_| Ok(Value::UNDEFINED)),
];

fn no_device(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let why = "Requested device not found";
    let error = exception::object(call.interpreter, call.mem, "NotFoundError", why);
    Err(Stop::Throw(Value::object(error)))
}
