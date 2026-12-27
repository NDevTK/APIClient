//! Permissions Policy §9.1 Introspection from script, of a page whose replies set no policy.
//!
//! Residual. Not covered: what the header `Permissions-Policy` of the page's reply says. The next diff builds: the parsed header as a
//! source of the visit. Absence shows as: features that the header turns off and that are told to be allowed.

use crate::given::GivenText;
use crate::member::{Built, does};
use crate::{platform, window};
use renderer_heap::{List, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::text;
use url::Url;

/// "Default allowlist": which documents a feature is for where nobody said anything.
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    Own,
    All,
    None,
}

/// The features that Chrome 159 names, in its order for a page without a header.
const FEATURES: [(&str, For); 78] = [
    ("geolocation", For::Own),
    ("ch-ua-full-version-list", For::Own),
    ("cross-origin-isolated", For::Own),
    ("screen-wake-lock", For::Own),
    ("on-device-speech-recognition", For::Own),
    ("translator", For::Own),
    ("publickey-credentials-get", For::Own),
    ("ch-ua-arch", For::Own),
    ("compute-pressure", For::Own),
    ("focus-without-user-activation", For::All),
    ("ch-prefers-reduced-transparency", For::Own),
    ("deferred-fetch", For::Own),
    ("web-app-installation", For::Own),
    ("usb", For::Own),
    ("ch-save-data", For::All),
    ("publickey-credentials-create", For::Own),
    ("deferred-fetch-minimal", For::All),
    ("ch-downlink", For::Own),
    ("ch-ua-form-factors", For::Own),
    ("otp-credentials", For::Own),
    ("payment", For::Own),
    ("ch-ua", For::All),
    ("ch-ua-model", For::Own),
    ("ch-ect", For::Own),
    ("autoplay", For::Own),
    ("camera", For::Own),
    ("language-detector", For::Own),
    ("private-state-token-issuance", For::All),
    ("digital-credentials-get", For::Own),
    ("accelerometer", For::Own),
    ("ch-ua-platform-version", For::Own),
    ("idle-detection", For::Own),
    ("language-model", For::Own),
    ("speaker-selection", For::Own),
    ("ch-viewport-height", For::Own),
    ("captured-surface-control", For::Own),
    ("local-fonts", For::Own),
    ("ch-ua-platform", For::All),
    ("midi", For::Own),
    ("ch-ua-full-version", For::Own),
    ("xr-spatial-tracking", For::Own),
    ("clipboard-read", For::Own),
    ("gamepad", For::All),
    ("display-capture", For::Own),
    ("keyboard-map", For::Own),
    ("aria-notify", For::All),
    ("local-network", For::Own),
    ("ch-ua-high-entropy-values", For::All),
    ("ch-width", For::Own),
    ("ch-prefers-reduced-motion", For::Own),
    ("encrypted-media", For::Own),
    ("local-network-access", For::Own),
    ("gyroscope", For::Own),
    ("serial", For::Own),
    ("ch-rtt", For::Own),
    ("ch-ua-mobile", For::All),
    ("window-management", For::Own),
    ("unload", For::None),
    ("ch-dpr", For::Own),
    ("ch-prefers-color-scheme", For::Own),
    ("ch-ua-wow64", For::Own),
    ("fullscreen", For::Own),
    ("identity-credentials-get", For::Own),
    ("private-state-token-redemption", For::All),
    ("hid", For::Own),
    ("summarizer", For::Own),
    ("ch-ua-bitness", For::Own),
    ("digital-credentials-create", For::Own),
    ("storage-access", For::All),
    ("sync-xhr", For::All),
    ("ch-device-memory", For::Own),
    ("ch-viewport-width", For::Own),
    ("picture-in-picture", For::All),
    ("loopback-network", For::Own),
    ("magnetometer", For::Own),
    ("clipboard-write", For::Own),
    ("media-playback-while-not-visible", For::All),
    ("microphone", For::Own),
];

pub const DOCUMENT: &[Built] = &[does("featurePolicy", |call| {
    platform::same(call, "featurePolicy", Home::PermissionsPolicy)
})];

fn names(call: &mut Call<'_, '_>, all: impl Iterator<Item = &'static str>) -> Result<Value, Stop> {
    let store = call.interpreter.store;
    let all = all.map(|name| Value::name(store.name(name).0));
    let all = List::default().extend(call.mem, all);
    Ok(call.interpreter.array(call.mem, all))
}

fn feature(call: &Call<'_, '_>) -> For {
    let name = call.text_of(0).expect("a DOMString").to_string();
    let found = FEATURES.iter().find(|of| of.0 == name);
    found.map_or(For::None, |of| of.1)
}

pub const MEMBERS: &[Built] = &[
    does("allowsFeature", |call| {
        let feature = feature(call);
        let is_own = match call.text_of(1) {
            None => true,
            Some(origin) => {
                let Some(url) = Url::parse(&origin.to_string(), None) else {
                    return Ok(Value::FALSE);
                };
                let own = window::origin(call.interpreter, call.mem);
                url.origin().to_string() == text::whole(call.store(), call.mem, own).to_string()
            }
        };
        Ok(Value::boolean(
            feature == For::All || feature == For::Own && is_own,
        ))
    }),
    does("features", |call| {
        names(call, FEATURES.iter().map(|of| of.0))
    }),
    does("allowedFeatures", |call| {
        let allowed = FEATURES.iter().filter(|of| of.1 != For::None);
        names(call, allowed.map(|of| of.0))
    }),
    does("getAllowlistForFeature", |call| match feature(call) {
        For::None => names(call, [].into_iter()),
        For::All => names(call, ["*"].into_iter()),
        For::Own => {
            let own = window::origin(call.interpreter, call.mem);
            let own = List::default().push(call.mem, own);
            Ok(call.interpreter.array(call.mem, own))
        }
    }),
];
