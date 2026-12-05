//! Chromium's content/browser/bad_message: an engine instance that failed, or whose answer the zone refused as
//! input, is shut down and recorded, and only it ends; the zone and every other instance go on. One rule for
//! every instance, whatever world it runs. The zone's own invariants stay CHECKs: only what an instance answered
//! reaches here.

use apiclient_engine::process::{EngineFailure, EngineProcess};

/// The world the gone instance ran: the chrome's, the person's, or a solving one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum World {
    Chrome,
    Person,
    Solving,
}

impl World {
    fn word(self) -> &'static str {
        match self {
            World::Chrome => "chrome",
            World::Person => "person",
            World::Solving => "solving",
        }
    }
}

/// `p`, which runs `world` as the zone's instance `instance` (None for the chrome's, which the session's
/// registry does not hold), shut down for `why` and recorded (`gone`). Answers the failure it is gone with.
pub fn received_bad_message(
    p: &mut EngineProcess,
    world: World,
    instance: Option<u64>,
    why: EngineFailure,
) -> EngineFailure {
    let f = p.shutdown_for_bad_message(why);
    gone(world, instance, &f);
    f
}

/// The record of an instance that has ended with `f`, as `[host] @INSTANCEGONE <json>`.
pub fn gone(world: World, instance: Option<u64>, f: &EngineFailure) {
    eprintln!(
        "[host] @INSTANCEGONE {}",
        serde_json::json!({"world": world.word(), "instance": instance, "reason": f.0})
    );
}
